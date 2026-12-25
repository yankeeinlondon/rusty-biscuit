//! Report text: the generated branch spec, the pull request comment, the
//! workflow run summary, and the preview artifact files.
//!
//! Rendering is pure: every input arrives in an [`EnvironmentReport`] or a
//! [`RenderContext`], so the same inputs always give the same bytes.
//!
//! Every evidence-supplied string reaches output only through [`inert`]
//! (inline text) or [`sanitize_excerpt`] (diagnostic excerpts), after the
//! context's secret values are redacted. Links are built only from validated
//! identifiers (repository `owner/name`, positive run, attempt, job and
//! artifact IDs, 40-hex commits); a URL that arrived inside evidence text is
//! never emitted as a link, and bucket keys and digests are cited as code.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use super::model::{
    CoverageVerdict, Diagnostic, EnvironmentReport, EvidenceCitation, Finding, FindingKey,
    FindingKind, FindingStatus, ReportEnvironment, RunEvent, ThresholdState, UnverifiedWork,
};
use crate::git_inputs::ObjectId;
use crate::keys::CellKey;

/// Line cap of one diagnostic excerpt, after sanitization.
pub const EXCERPT_MAX_LINES: usize = 20;
/// Byte cap of one diagnostic excerpt, after sanitization.
pub const EXCERPT_MAX_BYTES: usize = 4 * 1024;
/// Byte cap of the pull request comment.
pub const COMMENT_MAX_BYTES: usize = 60 * 1024;
/// How long the workflow retains a preview artifact.
pub const PREVIEW_RETENTION_DAYS: u32 = 30;

/// Byte cap of one inline evidence string (a test name, a reason).
const INLINE_MAX_BYTES: usize = 512;
/// U+2060 WORD JOINER: invisible, and breaks GitHub's mention, issue
/// reference, and bare-URL autolink patterns without changing what a reader
/// sees.
const WORD_JOINER: char = '\u{2060}';
const REDACTED: &str = "[REDACTED]";
const REDACTED_KEY: &str = "[REDACTED PRIVATE KEY]";

/// The preview artifact uploaded by the reporting run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArtifactLink {
    pub run_id: u64,
    pub artifact_id: u64,
    /// The expiration shown beside the link (upload time plus
    /// [`PREVIEW_RETENTION_DAYS`]); rendered as inert text.
    pub expires: String,
}

/// What rendering needs beyond the report itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RenderContext {
    /// `owner/name` of the repository running the workflow; used for the
    /// artifact link and run-event citations.
    pub repository: String,
    /// The report date, `YYYY-MM-DD` (UTC on the first publication attempt).
    /// An invalid date is left out of the spec frontmatter.
    pub date: String,
    /// The reserved episode suffix (`-2`, `-3`, …), when the date collided.
    pub suffix: Option<u32>,
    pub artifact: Option<ArtifactLink>,
    /// Values redacted from every rendered string (workflow secrets).
    pub secrets: Vec<String>,
}

/// A diagnostic excerpt after [`sanitize_excerpt`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Excerpt {
    /// Safe to publish; at most [`EXCERPT_MAX_LINES`] lines and
    /// [`EXCERPT_MAX_BYTES`] bytes. `truncated` says text was cut off.
    Text { text: String, truncated: bool },
    /// Not publishable; the renderer shows the failure class and source.
    Withheld(WithheldReason),
}

/// Why an excerpt was withheld.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WithheldReason {
    /// Nothing printable remained after control characters were stripped.
    Empty,
    /// Redaction removed most of the text, so what remains says nothing
    /// useful and may outline a credential.
    MostlyRedacted,
}

impl WithheldReason {
    fn describe(self) -> &'static str {
        match self {
            Self::Empty => "had no printable text",
            Self::MostlyRedacted => "was mostly credentials and was redacted",
        }
    }
}

/// The hidden marker that identifies the workflow-owned comment for one
/// environment.
pub fn comment_marker(environment: ReportEnvironment) -> String {
    format!("<!-- os-failure-report:v1:{environment} -->")
}

/// The marker opening the generated part of the branch spec.
pub fn generated_begin_marker(environment: ReportEnvironment) -> String {
    format!("<!-- os-failure-report:v1:generated-begin:{environment} -->")
}

/// The marker closing the generated part of the branch spec. Everything after
/// it belongs to people.
pub fn generated_end_marker(environment: ReportEnvironment) -> String {
    format!("<!-- os-failure-report:v1:generated-end:{environment} -->")
}

/// The read-only command that regenerates this report's preview.
pub fn preview_command(report: &EnvironmentReport) -> String {
    let head = if is_object_id(&report.evaluated_head) {
        report.evaluated_head.0.as_str()
    } else {
        "<head>"
    };
    format!(
        "evidence-client failure-report preview --head {head} --environment {} --out <dir>",
        report.environment.environment()
    )
}

/// The generated `kind: fix` spec for the report branch.
pub fn fix_spec(report: &EnvironmentReport, ctx: &RenderContext) -> String {
    let writer = Writer::new(report, ctx);
    let environment = report.environment;
    let mut out = String::new();

    out.push_str("---\nkind: fix\n");
    let _ = writeln!(
        out,
        "name: {}-failures{}",
        environment.slug(),
        suffix(ctx.suffix)
    );
    if is_date(&ctx.date) {
        let _ = writeln!(out, "date: {}", ctx.date);
    }
    out.push_str("status: draft-spec\nrelated:\n  - 2026-11-06-os-failure-reports\n---\n\n");

    out.push_str(&generated_begin_marker(environment));
    out.push_str(
        "\n<!-- Generated once from verified CI evidence; later status is posted in the pull request \
         comment. Write notes in the section after the generated-end marker. -->\n\n",
    );
    let _ = writeln!(out, "# {} failures on `main`\n", environment.title());
    let _ = writeln!(
        out,
        "This fix collects the test and build failures, slow tests, and unverified work that \
         verified CI evidence shows for {} at the evaluated `main` head. Native Windows and WSL2 \
         are reported separately and never merged.\n",
        environment_label(environment)
    );

    out.push_str("## Summary\n\n");
    writer.overview(&mut out, true);
    let active: Vec<&Finding> = report.active().collect();
    if !active.is_empty() {
        out.push_str("\nActive work:\n\n");
        for finding in active {
            let _ = writeln!(out, "- {}", writer.one_line(finding));
        }
    }
    out.push('\n');
    writer.sections(&mut out, 2);
    out.push_str(&generated_end_marker(environment));
    out.push_str(
        "\n\n## Human implementation notes\n\n\
         <!-- Human-owned: automation never writes to this section. -->\n",
    );
    out
}

/// The single workflow-owned pull request comment, at most
/// [`COMMENT_MAX_BYTES`]. When the complete view does not fit, finding
/// details are dropped with a visible note; counts, coverage status, the
/// artifact link and the preview command are always kept.
pub fn comment_body(report: &EnvironmentReport, ctx: &RenderContext) -> String {
    let writer = Writer::new(report, ctx);
    let mut head = String::new();
    head.push_str(&comment_marker(report.environment));
    let _ = writeln!(
        head,
        "\n## OS failure report: {}\n",
        environment_label(report.environment)
    );
    writer.overview(&mut head, false);
    head.push_str(&artifact_line(ctx));
    head.push_str("\nRegenerate the report locally (read-only):\n\n");
    head.push_str(&fenced("sh", &preview_command(report)));

    let mut details = String::from("\n");
    writer.sections(&mut details, 3);

    if head.len() + details.len() <= COMMENT_MAX_BYTES {
        head.push_str(&details);
        return head;
    }
    head.push_str(
        "\n**Finding details are omitted:** the complete report is larger than the 60 KiB comment \
         limit. Download the preview artifact for every finding.\n",
    );
    // Only an absurd artifact label could push the header itself past the cap.
    let end = floor_char_boundary(&head, COMMENT_MAX_BYTES);
    head.truncate(end);
    head
}

/// The workflow run summary: one section per environment, then run events
/// (attribution of the waking ingestion, run events without a plan,
/// enumeration problems).
pub fn job_summary(
    reports: &[EnvironmentReport],
    events: &[RunEvent],
    ctx: &RenderContext,
) -> String {
    let mut out = String::from("# OS failure reports\n");
    for report in reports {
        let writer = Writer::new(report, ctx);
        let _ = writeln!(out, "\n## {}\n", environment_label(report.environment));
        writer.overview(&mut out, false);
        let active: Vec<&Finding> = report.active().collect();
        if !active.is_empty() {
            out.push_str("\nActive findings:\n\n");
            for finding in active {
                let _ = writeln!(out, "- {}", writer.one_line(finding));
            }
        }
        if !report.unverified.is_empty() {
            out.push_str("\nUnverified work:\n\n");
            for work in &report.unverified {
                writer.unverified_work(&mut out, work);
            }
        }
        out.push_str("\nRegenerate:\n\n");
        out.push_str(&fenced("sh", &preview_command(report)));
    }
    out.push_str("\n## Run events\n\n");
    if events.is_empty() {
        out.push_str("No run events.\n");
    }
    let links = Links::new(&ctx.repository, &ctx.secrets);
    for event in events {
        let _ = write!(
            out,
            "- **{}:** {}",
            links.text(&event.subject),
            links.text(&event.detail)
        );
        if let Some(source) = &event.source {
            let _ = write!(out, " ({})", links.citation(source));
        }
        out.push('\n');
    }
    out
}

/// The preview artifact's files for one environment, as
/// `(relative path, contents)`.
pub fn preview_files(report: &EnvironmentReport, ctx: &RenderContext) -> Vec<(String, String)> {
    let directory = report.environment.environment();
    vec![
        (format!("{directory}/spec.md"), fix_spec(report, ctx)),
        (format!("{directory}/comment.md"), comment_body(report, ctx)),
        (
            format!("{directory}/summary.md"),
            job_summary(std::slice::from_ref(report), &[], ctx),
        ),
    ]
}

/// Make diagnostic text publishable: strip terminal control sequences and
/// other control characters (keeping newline and tab), normalize line
/// endings, redact `secrets` and recognized credentials, then cap at
/// [`EXCERPT_MAX_LINES`] lines and [`EXCERPT_MAX_BYTES`] bytes on a character
/// boundary. Redaction runs before bounding so a cut never exposes part of a
/// credential the full text would have matched.
///
/// The result is still raw text; renderers place it in a code fence.
pub fn sanitize_excerpt(text: &str, secrets: &[String]) -> Excerpt {
    let clean = strip_controls(&normalize_newlines(text));
    let (redacted, removed) = redact(&clean, secrets);
    let trimmed = redacted.trim_matches(|c: char| c == '\n').trim_end();
    if trimmed.trim().is_empty() {
        return Excerpt::Withheld(WithheldReason::Empty);
    }
    let printable: usize = clean
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(char::len_utf8)
        .sum();
    if removed * 2 > printable {
        return Excerpt::Withheld(WithheldReason::MostlyRedacted);
    }
    let mut end = trimmed.len();
    let mut truncated = false;
    if let Some((index, _)) = trimmed.match_indices('\n').nth(EXCERPT_MAX_LINES - 1) {
        end = index;
        truncated = true;
    }
    if end > EXCERPT_MAX_BYTES {
        end = floor_char_boundary(trimmed, EXCERPT_MAX_BYTES);
        truncated = true;
    }
    Excerpt::Text {
        text: trimmed[..end].to_string(),
        truncated,
    }
}

/// Render text as inert, single-line Markdown: control sequences are
/// stripped and line breaks become spaces; Markdown punctuation and table
/// pipes are backslash-escaped; `<`, `>` and `&` become HTML entities;
/// `$`, `{` and `}` are escaped so neither a workflow expression (`${{`) nor
/// Darkmatter interpolation (`{{`, `$(`) survives; a leading `:` is escaped
/// so no `::` directive can start; and a word joiner follows `@` and `#`
/// before an identifier and splits `://` and `www.`, so GitHub creates no
/// mention, issue reference, or autolink.
///
/// The result is meant for the middle of a line, never its start.
pub fn inert(text: &str) -> String {
    let clean = strip_controls(&normalize_newlines(text));
    let chars: Vec<char> = clean
        .chars()
        .map(|c| if c == '\n' || c == '\t' { ' ' } else { c })
        .collect();
    let mut out = String::with_capacity(clean.len() + clean.len() / 4);
    for (index, &c) in chars.iter().enumerate() {
        let next = chars.get(index + 1).copied();
        let identifier_follows = next.is_some_and(|n| n.is_alphanumeric() || n == '_' || n == '-');
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\\' | '`' | '*' | '_' | '[' | ']' | '(' | ')' | '{' | '}' | '|' | '!' | '~' | '$' => {
                out.push('\\');
                out.push(c);
            }
            '#' => {
                out.push_str("\\#");
                if identifier_follows {
                    out.push(WORD_JOINER);
                }
            }
            '@' => {
                out.push('@');
                if identifier_follows {
                    out.push(WORD_JOINER);
                }
            }
            ':' => {
                out.push_str(if index == 0 { "\\:" } else { ":" });
                if next == Some('/') && chars.get(index + 2) == Some(&'/') {
                    out.push(WORD_JOINER);
                }
            }
            '.' => {
                let www = index >= 3
                    && chars[index - 3..index]
                        .iter()
                        .all(|w| w.eq_ignore_ascii_case(&'w'));
                if www {
                    out.push(WORD_JOINER);
                }
                out.push('.');
            }
            _ => out.push(c),
        }
    }
    out
}

/// The effective claim. Defends the green statement independently of the
/// reconciler: green needs fully proven required coverage, no accepted gap,
/// no active or unverified finding, no unverified work and a known slow
/// threshold; anything less that was read completely is only scope-clear.
fn claim(report: &EnvironmentReport) -> CoverageVerdict {
    let active = report.active().count();
    match report.verdict {
        CoverageVerdict::Incomplete => CoverageVerdict::Incomplete,
        _ if active > 0 => CoverageVerdict::Active,
        CoverageVerdict::Active => CoverageVerdict::Active,
        CoverageVerdict::Green if fully_proven(report) => CoverageVerdict::Green,
        CoverageVerdict::Green | CoverageVerdict::ScopeClear => CoverageVerdict::ScopeClear,
    }
}

fn fully_proven(report: &EnvironmentReport) -> bool {
    report.accepted_gaps == 0
        && report.proven_cells >= report.required_cells
        && report.unverified.is_empty()
        && report
            .findings
            .iter()
            .all(|finding| finding.status != FindingStatus::Unverified)
        && matches!(report.threshold, ThresholdState::Known(_))
}

#[derive(Default)]
struct Counts {
    failing: usize,
    conflicting: usize,
    slow: usize,
    resolved: usize,
    removed: usize,
    unverified: usize,
}

impl Counts {
    fn of(report: &EnvironmentReport) -> Self {
        let mut counts = Self::default();
        for finding in &report.findings {
            let slot = match finding.status {
                FindingStatus::Failing => &mut counts.failing,
                FindingStatus::Conflicting => &mut counts.conflicting,
                FindingStatus::Slow => &mut counts.slow,
                FindingStatus::Resolved => &mut counts.resolved,
                FindingStatus::NoLongerApplicable => &mut counts.removed,
                FindingStatus::Unverified => &mut counts.unverified,
            };
            *slot += 1;
        }
        counts
    }

    fn active(&self) -> usize {
        self.failing + self.conflicting + self.slow
    }
}

/// Link and inline-text helpers bound to one repository and secret list.
struct Links<'a> {
    repository: Option<&'a str>,
    secrets: &'a [String],
}

impl<'a> Links<'a> {
    fn new(repository: &'a str, secrets: &'a [String]) -> Self {
        Self {
            repository: valid_repository(repository).then_some(repository),
            secrets,
        }
    }

    /// Evidence text as bounded inert inline text.
    fn text(&self, text: &str) -> String {
        let (redacted, _) = redact(&strip_controls(&normalize_newlines(text)), self.secrets);
        if redacted.len() > INLINE_MAX_BYTES {
            let end = floor_char_boundary(&redacted, INLINE_MAX_BYTES);
            return format!("{} … (truncated)", inert(&redacted[..end]));
        }
        inert(&redacted)
    }

    /// An identifier as a code span when every character is inert inside
    /// one; otherwise as inert text.
    fn code(&self, text: &str) -> String {
        let safe = !text.is_empty()
            && text.len() <= INLINE_MAX_BYTES
            && text
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "/._:=%+-, ".contains(c))
            && !text.starts_with(' ')
            && !text.ends_with(' ')
            && redact(text, self.secrets).1 == 0;
        if safe {
            format!("`{text}`")
        } else {
            self.text(text)
        }
    }

    fn url(&self, path: &str) -> Option<String> {
        self.repository
            .map(|repository| format!("https://github.com/{repository}/{path}"))
    }

    fn commit(&self, commit: &ObjectId) -> String {
        if !is_object_id(commit) {
            return format!("commit {} (not a valid object ID)", self.text(&commit.0));
        }
        let short = &commit.0[..12];
        match self.url(&format!("commit/{}", commit.0)) {
            Some(url) => format!("commit [`{short}`]({url})"),
            None => format!("commit `{short}`"),
        }
    }

    fn citation(&self, citation: &EvidenceCitation) -> String {
        let mut parts = Vec::new();
        let run = citation.run_id.filter(|id| *id > 0);
        let attempt = citation.attempt.filter(|id| *id > 0);
        match (run, attempt) {
            (Some(run), Some(attempt)) => parts.push(linked(
                format!("run {run} attempt {attempt}"),
                self.url(&format!("actions/runs/{run}/attempts/{attempt}")),
            )),
            (Some(run), None) => parts.push(linked(
                format!("run {run}"),
                self.url(&format!("actions/runs/{run}")),
            )),
            _ => {}
        }
        if let Some(job) = citation.job_id.filter(|id| *id > 0) {
            let url = run.and_then(|run| self.url(&format!("actions/runs/{run}/job/{job}")));
            parts.push(linked(format!("job {job}"), url));
        }
        if let Some(commit) = &citation.commit {
            parts.push(self.commit(commit));
        }
        if let Some(observation) = &citation.observation {
            parts.push(format!("observation {}", self.code(observation)));
        }
        if let Some(key) = &citation.key {
            parts.push(format!("key {}", self.code(key)));
        }
        if let Some(digest) = &citation.digest {
            parts.push(format!("digest {}", self.code(digest)));
        }
        if parts.is_empty() {
            "no recorded location".to_string()
        } else {
            parts.join(", ")
        }
    }

    fn cell(&self, cell: &CellKey) -> String {
        format!(
            "{} / {} / {}",
            self.code(&cell.package),
            self.code(&cell.environment),
            self.code(&cell.gate)
        )
    }
}

fn linked(label: String, url: Option<String>) -> String {
    match url {
        Some(url) => format!("[{label}]({url})"),
        None => label,
    }
}

/// Rendering of one report; `diagnostics` lives in the section pass.
struct Writer<'a> {
    report: &'a EnvironmentReport,
    links: Links<'a>,
}

impl<'a> Writer<'a> {
    fn new(report: &'a EnvironmentReport, ctx: &'a RenderContext) -> Self {
        Self {
            report,
            links: Links::new(&report.repository, &ctx.secrets),
        }
    }

    fn overview(&self, out: &mut String, full: bool) {
        let report = self.report;
        let counts = Counts::of(report);
        let label = environment_label(report.environment);
        let coverage = self.coverage_text();
        match claim(report) {
            CoverageVerdict::Green => {
                let _ = writeln!(
                    out,
                    "**{label} is green:** canonical required coverage is fully proven and no findings are active.\n"
                );
            }
            CoverageVerdict::ScopeClear => {
                let _ = writeln!(
                    out,
                    "**There are no active findings in the evaluated scope.** Required coverage is not \
                     fully proven: {coverage}.\n"
                );
            }
            CoverageVerdict::Active => {
                let _ = writeln!(
                    out,
                    "**{} active finding{} on {label}:** {} failing, {} conflicting, {} slow.\n",
                    counts.active(),
                    plural(counts.active()),
                    counts.failing,
                    counts.conflicting,
                    counts.slow
                );
            }
            CoverageVerdict::Incomplete => {
                let _ = write!(
                    out,
                    "**Coverage was not read completely,** so this report makes no claim that {label} is clean."
                );
                if counts.active() > 0 {
                    let _ = write!(
                        out,
                        " {} active finding{} in what could be read.",
                        counts.active(),
                        plural(counts.active())
                    );
                }
                out.push_str(" What could not be read, and every conclusion that still lacks evidence, is listed as unverified.\n\n");
            }
        }
        let _ = writeln!(
            out,
            "- Active: {} (failing {}, conflicting {}, slow {})",
            counts.active(),
            counts.failing,
            counts.conflicting,
            counts.slow
        );
        let _ = writeln!(out, "- Resolved: {}", counts.resolved);
        let _ = writeln!(out, "- No longer applicable: {}", counts.removed);
        let _ = writeln!(
            out,
            "- Unverified: {} finding{}, {} work item{}",
            counts.unverified,
            plural(counts.unverified),
            report.unverified.len(),
            plural(report.unverified.len())
        );
        let _ = writeln!(out, "- Required coverage: {coverage}");
        let _ = writeln!(
            out,
            "- Evaluated `main` head: {}",
            self.links.commit(&report.evaluated_head)
        );
        if let Some(boundary) = &report.boundary {
            let _ = writeln!(out, "- Coverage boundary: {}", self.links.commit(boundary));
        }
        match &report.threshold {
            ThresholdState::Known(threshold) => {
                let _ = writeln!(
                    out,
                    "- Slow threshold: {} s from `.config/nextest.toml` blob {} at {}",
                    seconds(threshold.seconds),
                    self.links.code(&threshold.config_blob.0),
                    self.links.commit(&threshold.commit)
                );
            }
            ThresholdState::Unavailable { location, reason } => {
                let _ = writeln!(
                    out,
                    "- Slow threshold: unavailable at {} ({}); slow findings are unverified",
                    self.links.text(location),
                    self.links.text(reason)
                );
            }
        }
        if full && !report.plan_digests.is_empty() {
            let digests: Vec<String> = report
                .plan_digests
                .iter()
                .map(|digest| self.links.code(digest))
                .collect();
            let _ = writeln!(out, "- Plans consulted: {}", digests.join(", "));
        }
    }

    fn coverage_text(&self) -> String {
        let report = self.report;
        let mut text = format!(
            "{} of {} required cell{} proven by verified evidence",
            report.proven_cells,
            report.required_cells,
            plural(report.required_cells)
        );
        if report.accepted_gaps > 0 {
            let _ = write!(
                text,
                ", {} covered only by accepted capability gap{}",
                report.accepted_gaps,
                plural(report.accepted_gaps)
            );
        }
        text
    }

    /// The four finding sections. `level` is the heading depth of a section.
    fn sections(&self, out: &mut String, level: usize) {
        let section = "#".repeat(level);
        let mut diagnostics = BTreeMap::new();
        use FindingStatus::{Conflicting, Failing, NoLongerApplicable, Resolved, Slow, Unverified};
        let groups: [(&str, &[FindingStatus]); 4] = [
            ("Active", &[Failing, Conflicting, Slow]),
            ("Resolved", &[Resolved]),
            ("No longer applicable", &[NoLongerApplicable]),
            ("Unverified", &[Unverified]),
        ];
        for (title, member) in groups {
            let _ = writeln!(out, "{section} {title}\n");
            let findings: Vec<&Finding> = self
                .report
                .findings
                .iter()
                .filter(|f| member.contains(&f.status))
                .collect();
            let work = if title == "Unverified" {
                self.report.unverified.as_slice()
            } else {
                &[]
            };
            if findings.is_empty() && work.is_empty() {
                out.push_str("None.\n\n");
            }
            for finding in findings {
                self.finding(out, level + 1, finding, &mut diagnostics);
            }
            if !work.is_empty() {
                out.push_str("Unverified work (outcome unknown; not a test defect):\n\n");
                for item in work {
                    self.unverified_work(out, item);
                }
                out.push('\n');
            }
        }
    }

    fn finding(
        &self,
        out: &mut String,
        level: usize,
        finding: &Finding,
        diagnostics: &mut BTreeMap<String, (FindingKind, Diagnostic)>,
    ) {
        let links = &self.links;
        let _ = writeln!(
            out,
            "{} {}\n",
            "#".repeat(level),
            self.heading(&finding.key)
        );
        let _ = writeln!(out, "- **Identity:** {}", self.identity(&finding.key));
        let impacted_listed =
            matches!(finding.key, FindingKey::Build(_)) || finding.impacted_cells.len() > 1;
        if impacted_listed && !finding.impacted_cells.is_empty() {
            let cells: Vec<String> = finding
                .impacted_cells
                .iter()
                .map(|cell| links.cell(cell))
                .collect();
            let _ = write!(out, "- **Impacted cells:** {}", cells.join("; "));
            if finding.impacted_cells_omitted > 0 {
                let _ = write!(out, "; {} more not retained", finding.impacted_cells_omitted);
            }
            out.push('\n');
        }
        let _ = writeln!(
            out,
            "- **Status:** {} — {}",
            finding.status.as_str(),
            links.text(&finding.reason)
        );
        out.push_str("- **First observed:**");
        if finding.first_observed.is_empty() {
            out.push_str(" no retained observation");
        }
        out.push('\n');
        for citation in &finding.first_observed {
            let _ = writeln!(out, "  - {}", links.citation(citation));
        }
        if let Some(gap) = &finding.first_observed_gap {
            let _ = writeln!(out, "  - **History gap:** {}", links.text(gap));
        }
        if let Some(latest) = &finding.latest {
            let _ = writeln!(
                out,
                "- **Latest evidence:** {}; coverage {}; verifier decision: {}",
                links.citation(&latest.citation),
                links.text(&latest.coverage),
                links.text(&latest.decision)
            );
        }
        if let Some(duration) = &finding.duration {
            let _ = write!(
                out,
                "- **Duration:** measured {} s, threshold {} s, outcome {}; threshold from `.config/nextest.toml` blob {} at {}",
                seconds(duration.seconds),
                seconds(duration.threshold.seconds),
                links.text(&duration.outcome),
                links.code(&duration.threshold.config_blob.0),
                links.commit(&duration.threshold.commit)
            );
            if let Some(reason) = &duration.reclassified {
                let _ = write!(out, "; reclassified: {}", links.text(reason));
            }
            out.push('\n');
        }
        if !finding.resolved_by.is_empty() {
            let resolved: Vec<String> = finding
                .resolved_by
                .iter()
                .map(|id| links.code(id))
                .collect();
            let _ = write!(out, "- **Resolved by:** {}", resolved.join(", "));
            if finding.resolved_by_omitted > 0 {
                let _ = write!(out, "; {} more not retained", finding.resolved_by_omitted);
            }
            out.push('\n');
        }
        out.push('\n');
        if let Some(diagnostic) = &finding.diagnostic {
            // Failure and slowness on one test are two findings; the shared
            // diagnostic is shown once, under whichever comes first.
            let shared = test_identity(&finding.key);
            if let Some(identity) = &shared
                && let Some((kind, shown)) = diagnostics.get(identity)
                && shown == diagnostic
            {
                let _ = writeln!(
                    out,
                    "**Diagnostic:** shown under the {} finding for the same test.\n",
                    kind_label(*kind).to_lowercase()
                );
                return;
            }
            self.diagnostic(out, diagnostic);
            if let Some(identity) = shared {
                diagnostics.insert(identity, (finding.key.kind(), diagnostic.clone()));
            }
        }
    }

    fn diagnostic(&self, out: &mut String, diagnostic: &Diagnostic) {
        let links = &self.links;
        let class = diagnostic
            .failure_class
            .as_deref()
            .map(|class| links.code(class));
        let mut facts = Vec::new();
        if let Some(class) = &class {
            facts.push(format!("class {class}"));
        }
        if let Some(code) = &diagnostic.compiler_code {
            facts.push(format!("compiler code {}", links.code(code)));
        }
        let source = diagnostic
            .source
            .as_ref()
            .map(|source| links.citation(source));
        out.push_str("**Diagnostic**");
        if !facts.is_empty() {
            let _ = write!(out, " ({})", facts.join(", "));
        }
        let full = source.as_deref().unwrap_or("no recorded location");
        let _ = writeln!(out, "; full diagnostic: {full}\n");
        let Some(text) = &diagnostic.text else {
            out.push_str("No diagnostic text was recorded.\n\n");
            return;
        };
        match sanitize_excerpt(text, links.secrets) {
            Excerpt::Text { text, truncated } => {
                out.push_str(&fenced("text", &text));
                if truncated {
                    let _ = writeln!(
                        out,
                        "\n_Excerpt truncated to {EXCERPT_MAX_LINES} lines and 4 KiB; the full diagnostic is at the source above._"
                    );
                }
                out.push('\n');
            }
            Excerpt::Withheld(reason) => {
                let class = class.unwrap_or_else(|| "unclassified".to_string());
                let _ = writeln!(
                    out,
                    "Excerpt withheld: the text {}. Failure class {class}; see the source above.\n",
                    reason.describe()
                );
            }
        }
    }

    fn heading(&self, key: &FindingKey) -> String {
        let links = &self.links;
        let subject = match key {
            FindingKey::Test { test, .. } => links.code(test),
            FindingKey::Cell { cell } => {
                format!("{} {}", links.code(&cell.package), links.code(&cell.gate))
            }
            FindingKey::Build(build) => format!(
                "{} {}",
                links.code(&build.package),
                links.code(&build.target)
            ),
        };
        format!("{}: {subject}", kind_label(key.kind()))
    }

    fn identity(&self, key: &FindingKey) -> String {
        let links = &self.links;
        let kind = key.kind().as_str();
        match key {
            FindingKey::Test {
                cell, binary, test, ..
            } => format!(
                "{kind} in package {}, environment {}, gate {}; test binary {}, test {}",
                links.code(&cell.package),
                links.code(&cell.environment),
                links.code(&cell.gate),
                links.code(binary),
                links.code(test)
            ),
            FindingKey::Cell { cell } => format!(
                "{kind} in package {}, environment {}, gate {}; the evidence names no test",
                links.code(&cell.package),
                links.code(&cell.environment),
                links.code(&cell.gate)
            ),
            FindingKey::Build(build) => format!(
                "{kind}: producer {}, package {}, target {}, profile {}, stage {}",
                links.code(&build.producer),
                links.code(&build.package),
                links.code(&build.target),
                links.code(&build.profile),
                links.code(&build.stage)
            ),
        }
    }

    fn one_line(&self, finding: &Finding) -> String {
        format!(
            "{} ({}): {}",
            self.heading(&finding.key),
            finding.status.as_str(),
            self.links.text(&finding.reason)
        )
    }

    fn unverified_work(&self, out: &mut String, work: &UnverifiedWork) {
        let links = &self.links;
        let _ = write!(
            out,
            "- **{}:** {}",
            links.text(&work.subject),
            links.text(&work.reason)
        );
        if !work.cells.is_empty() {
            let cells: Vec<String> = work.cells.iter().map(|cell| links.cell(cell)).collect();
            let _ = write!(out, "; cells {}", cells.join("; "));
        }
        if let Some(source) = &work.source {
            let _ = write!(out, "; source {}", links.citation(source));
        }
        out.push('\n');
    }
}

/// The comment's preview line for `ctx.artifact`, newline included; it
/// does not depend on the report.
pub(crate) fn artifact_line(ctx: &RenderContext) -> String {
    let links = Links::new(&ctx.repository, &ctx.secrets);
    let url = ctx
        .artifact
        .as_ref()
        .filter(|artifact| artifact.run_id > 0 && artifact.artifact_id > 0)
        .and_then(|artifact| {
            links.url(&format!(
                "actions/runs/{}/artifacts/{}",
                artifact.run_id, artifact.artifact_id
            ))
        });
    match (url, &ctx.artifact) {
        (Some(url), Some(artifact)) => format!(
            "- Preview artifact: [download the complete report]({url}) (expires {}; retained {PREVIEW_RETENTION_DAYS} days)\n",
            links.text(&artifact.expires)
        ),
        _ => "- Preview artifact: no link for this evaluation\n".to_string(),
    }
}

/// `text` in a code fence longer than any backtick run inside it. GitHub and
/// Darkmatter both leave fenced content literal, but a word joiner still
/// splits `{{`, `$(` and a leading `::`, which a composing tool configured to
/// interpolate code blocks would evaluate, and `<!--`, so evidence text can
/// never forge a report marker.
fn fenced(info: &str, text: &str) -> String {
    let mut neutral = String::with_capacity(text.len());
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            neutral.push('\n');
        }
        let indent = line.len() - line.trim_start().len();
        let mut line = line.to_string();
        if line[indent..].starts_with("::") {
            line.insert(indent + 1, WORD_JOINER);
        }
        while line.contains("{{") {
            line = line.replace("{{", "{\u{2060}{");
        }
        neutral.push_str(
            &line
                .replace("$(", "$\u{2060}(")
                .replace("<!--", "<\u{2060}!--"),
        );
    }
    let longest = neutral.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{info}\n{neutral}\n{fence}\n")
}

fn normalize_newlines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Remove ANSI CSI and string (OSC, DCS, SOS, PM, APC) sequences, their C1
/// forms, other control characters except newline and tab, and bidirectional
/// overrides that could disguise text.
fn strip_controls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\n' | '\t' => out.push(c),
            '\u{1b}' => match chars.next() {
                Some('[') => skip_csi(&mut chars),
                Some(']' | 'P' | 'X' | '^' | '_') => skip_string(&mut chars),
                Some('\u{20}'..='\u{2f}') => {
                    while chars
                        .next_if(|c| ('\u{20}'..='\u{2f}').contains(c))
                        .is_some()
                    {}
                    chars.next();
                }
                _ => {}
            },
            '\u{9b}' => skip_csi(&mut chars),
            '\u{90}' | '\u{98}' | '\u{9d}' | '\u{9e}' | '\u{9f}' => skip_string(&mut chars),
            '\u{200e}'
            | '\u{200f}'
            | '\u{061c}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2066}'..='\u{2069}' => {}
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn skip_csi(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    while chars
        .next_if(|c| ('\u{20}'..='\u{3f}').contains(c))
        .is_some()
    {}
    chars.next_if(|c| ('\u{40}'..='\u{7e}').contains(c));
}

/// Skip to the string terminator: BEL, ST (`ESC \`), or C1 ST. An
/// unterminated string runs to the end of the text.
fn skip_string(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) {
    while let Some(c) = chars.next() {
        match c {
            '\u{07}' | '\u{9c}' => return,
            '\u{1b}' => {
                chars.next_if_eq(&'\\');
                return;
            }
            _ => {}
        }
    }
}

/// Redact secrets and recognized credentials. Returns the text and the
/// number of original bytes removed.
fn redact(text: &str, secrets: &[String]) -> (String, usize) {
    let lower = text.to_ascii_lowercase();
    let mut spans: Vec<(usize, usize, &'static str)> = Vec::new();

    for secret in secrets {
        let mut candidates = vec![secret.as_str()];
        if secret.contains('\n') {
            candidates.extend(
                secret
                    .lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty()),
            );
        }
        for candidate in candidates
            .into_iter()
            .filter(|candidate| !candidate.is_empty())
        {
            spans.extend(
                text.match_indices(candidate)
                    .map(|(start, found)| (start, start + found.len(), REDACTED)),
            );
        }
    }

    for (start, _) in lower.match_indices("-----begin ") {
        let header_end = lower[start + 11..].find("-----").map(|at| start + 11 + at);
        if !header_end.is_some_and(|end| lower[start..end].contains("private key")) {
            continue;
        }
        let end = lower[start..]
            .find("-----end ")
            .and_then(|at| {
                lower[start + at + 9..]
                    .find("-----")
                    .map(|close| start + at + 9 + close + 5)
            })
            .unwrap_or(text.len());
        spans.push((start, end, REDACTED_KEY));
    }

    for (start, _) in lower.match_indices("authorization:") {
        let value = start + "authorization:".len();
        let end = lower[value..]
            .find('\n')
            .map_or(text.len(), |at| value + at);
        let value = value + (text[value..end].len() - text[value..end].trim_start().len());
        if value < end {
            spans.push((value, end, REDACTED));
        }
    }

    for (start, _) in lower.match_indices("bearer ") {
        let value = start + "bearer ".len();
        let end = scan(text, value, |b| {
            b.is_ascii_alphanumeric() || b"._~+/=-".contains(&b)
        });
        if end - value >= 8 {
            spans.push((value, end, REDACTED));
        }
    }

    for (start, _) in lower.match_indices("x-amz-") {
        let name_end = scan(text, start, |b| b.is_ascii_alphanumeric() || b == b'-');
        if text.as_bytes().get(name_end) == Some(&b'=') {
            let end = scan(text, name_end + 1, |b| {
                !b.is_ascii_whitespace() && !b"&\"'<>`".contains(&b)
            });
            spans.push((name_end + 1, end, REDACTED));
        }
    }

    for (separator, _) in text.match_indices("://") {
        let start = text[..separator]
            .char_indices()
            .rev()
            .find(|(_, c)| !(c.is_ascii_alphanumeric() || "+.-".contains(*c)))
            .map_or(0, |(at, c)| at + c.len_utf8());
        if start == separator {
            continue;
        }
        let end = scan(text, separator + 3, |b| {
            !b.is_ascii_whitespace() && !b"\"'<>`".contains(&b)
        });
        let authority_end = text[separator + 3..end]
            .find(['/', '?', '#'])
            .map_or(end, |at| separator + 3 + at);
        if let Some(at) = text[separator + 3..authority_end].rfind('@') {
            spans.push((separator + 3, separator + 3 + at, REDACTED));
        }
        if let Some(query) = text[separator + 3..end].find('?') {
            let query = separator + 3 + query + 1;
            let fragment = text[query..end].find('#').map_or(end, |at| query + at);
            if query < fragment {
                spans.push((query, fragment, REDACTED));
            }
        }
    }

    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        if !is_token_byte(bytes[index]) {
            index += 1;
            continue;
        }
        let end = scan(text, index, is_token_byte);
        if is_credential(&text[index..end]) {
            spans.push((index, end, REDACTED));
        }
        index = end;
    }

    spans.sort_by_key(|&(start, end, _)| (start, std::cmp::Reverse(end)));
    let mut out = String::with_capacity(text.len());
    let mut removed = 0;
    let mut cursor = 0;
    let mut spans = spans.into_iter().peekable();
    while let Some((start, mut end, mut replacement)) = spans.next() {
        if end <= cursor {
            continue;
        }
        let start = start.max(cursor);
        while let Some(&(next_start, next_end, next_replacement)) = spans.peek() {
            if next_start > end {
                break;
            }
            if next_replacement == REDACTED_KEY {
                replacement = REDACTED_KEY;
            }
            end = end.max(next_end);
            spans.next();
        }
        out.push_str(&text[cursor..start]);
        out.push_str(replacement);
        removed += end - start;
        cursor = end;
    }
    out.push_str(&text[cursor..]);
    (out, removed)
}

/// The end of the run of ASCII bytes accepted by `accept` from `start`.
/// Every stop is at an ASCII byte or the end, so it is a char boundary.
fn scan(text: &str, start: usize, accept: impl Fn(u8) -> bool) -> usize {
    let bytes = text.as_bytes();
    let mut end = start;
    while end < bytes.len() && bytes[end].is_ascii() && accept(bytes[end]) {
        end += 1;
    }
    end
}

fn is_token_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

fn is_credential(token: &str) -> bool {
    let github = ["ghp_", "gho_", "ghs_", "ghu_", "ghr_"]
        .iter()
        .any(|prefix| token.starts_with(prefix) && token.len() >= prefix.len() + 20)
        || (token.starts_with("github_pat_") && token.len() >= "github_pat_".len() + 20);
    let aws = token.len() == 20
        && (token.starts_with("AKIA") || token.starts_with("ASIA"))
        && token
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
    github || aws
}

fn floor_char_boundary(text: &str, index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    (0..=index)
        .rev()
        .find(|&at| text.is_char_boundary(at))
        .unwrap_or(0)
}

fn valid_repository(repository: &str) -> bool {
    let mut parts = repository.split('/');
    let (Some(owner), Some(name), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    [owner, name].iter().all(|part| {
        !part.is_empty()
            && *part != "."
            && *part != ".."
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.-".contains(&b))
    })
}

fn is_object_id(id: &ObjectId) -> bool {
    id.0.len() == 40
        && id
            .0
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

fn is_date(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() == 10
        && bytes.iter().enumerate().all(|(index, b)| {
            if index == 4 || index == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        })
}

fn test_identity(key: &FindingKey) -> Option<String> {
    match key {
        FindingKey::Test {
            cell, binary, test, ..
        } => Some(format!(
            "{}\u{0}{}\u{0}{}\u{0}{binary}\u{0}{test}",
            cell.package, cell.environment, cell.gate
        )),
        _ => None,
    }
}

fn kind_label(kind: FindingKind) -> &'static str {
    match kind {
        FindingKind::TestFailure => "Test failure",
        FindingKind::SlowTest => "Slow test",
        FindingKind::CellFailure => "Cell failure",
        FindingKind::BuildFailure => "Build failure",
    }
}

fn environment_label(environment: ReportEnvironment) -> String {
    format!("{} (`{}`)", environment.title(), environment.environment())
}

fn suffix(suffix: Option<u32>) -> String {
    suffix
        .filter(|n| *n >= 2)
        .map(|n| format!("-{n}"))
        .unwrap_or_default()
}

fn plural(count: usize) -> &'static str {
    if count == 1 { "" } else { "s" }
}

fn seconds(value: f64) -> String {
    if !value.is_finite() {
        return "unknown".to_string();
    }
    let text = format!("{value:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}
