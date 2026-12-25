//! The human `claudine blast-radius` report: the pinned base, changed
//! packages, and coverage first, then the three brackets in workflow order,
//! then documents and findings.
//!
//! Selector filters are data. Each is shown as one code span beside the
//! directory to run `just test-slice` from, never spliced into a shell
//! command line, so no quoting of it is implied.

use std::collections::BTreeMap;
use std::path::Path;

use biscuit_terminal::components::list::UnorderedList;
use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::{RenderableTerminalContent, TerminalRenderable};
use biscuit_terminal::terminal::Terminal;
use darkmatter::blast_radius::{
    Bracket, BracketEntry, BlastRadiusReport, CoverageScope, CoverageStatus, DocumentReason, PackageRef, Selector,
    SourceRange, TestCandidate, Witness,
};
use darkmatter::markdown::compose::expression::Diagnostic;
use serde::Serialize;

/// `checkout` is the root the report's paths are relative to; a finding's
/// document path is shown relative to it, as every other path is.
pub(super) fn render(report: &BlastRadiusReport, checkout: Option<&Path>, term: &Terminal) -> String {
    let mut out = String::new();
    let commit = report.base.commit.as_deref().map_or_else(
        || "the empty tree (unborn HEAD)".to_owned(),
        |commit| format!("commit {}", code(commit)),
    );
    paragraph(&mut out, term, &format!("<b>Blast radius</b> against {} at {commit}", code(&report.base.requested)));

    heading(&mut out, term, "Changed packages");
    list(&mut out, term, packages(report), "No changed file belongs to a package.");

    heading(&mut out, term, "Coverage");
    list(&mut out, term, coverage(report), "Every stage searched its whole scope.");

    for (bracket, title) in [
        (Bracket::ChangedSymbols, "Bracket 1: tests of the changed symbols"),
        (Bracket::ChangedPackages, "Bracket 2: changed packages"),
        (Bracket::Dependents, "Bracket 3: dependents"),
    ] {
        heading(&mut out, term, title);
        let entries: Vec<&BracketEntry> = report.brackets.iter().filter(|entry| entry.bracket == bracket).collect();
        if entries.is_empty() {
            paragraph(&mut out, term, "No entries.");
        }
        for entry in entries {
            nested(&mut out, term, entry_head(entry), entry_lines(entry));
        }
    }

    heading(&mut out, term, "Documents");
    if report.documents.is_empty() {
        paragraph(&mut out, term, "No affected documents.");
    }
    for document in &report.documents {
        nested(&mut out, term, code(&document.path), document.reasons.iter().map(reason).collect());
    }

    heading(&mut out, term, "Findings");
    list(&mut out, term, report.diagnostics.iter().map(|diagnostic| finding(diagnostic, checkout)).collect(), "No findings.");
    out
}

/// `text` as one code span that shows it verbatim, whatever backticks it
/// holds (CommonMark: a longer fence, padded when the text touches one).
fn code(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    let pad = if text.starts_with('`') || text.ends_with('`') { " " } else { "" };
    format!("{fence}{pad}{text}{pad}{fence}")
}

/// A snake_case report token (`needs_review`) as written in the JSON.
fn token(value: &impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(text)) => text.replace('_', " "),
        Ok(other) => other.to_string(),
        Err(_) => String::new(),
    }
}

/// `dir/` for a launch directory; `./` for the checkout root.
fn directory(path: &str) -> String {
    if path.is_empty() { code("./") } else { code(&format!("{path}/")) }
}

fn package(package: &PackageRef) -> String {
    let area = package.area.as_deref().map_or_else(String::new, |area| format!(", area {}", code(area)));
    format!("{} ({}{area})", code(&package.name), code(&package.manifest))
}

/// Every owner of a changed path on either side, once, then the count of
/// unowned changes.
fn packages(report: &BlastRadiusReport) -> Vec<String> {
    let mut owners: BTreeMap<&str, &PackageRef> = BTreeMap::new();
    let mut unowned = 0;
    for change in &report.changes {
        let sides = [change.current.as_ref(), change.base.as_ref()];
        let mut owned = false;
        for owner in sides.into_iter().flatten().filter_map(|side| side.owner.as_ref()) {
            owners.insert(&owner.manifest, owner);
            owned = true;
        }
        unowned += usize::from(!owned);
    }
    let mut rows: Vec<String> = owners.values().map(|owner| package(owner)).collect();
    if unowned > 0 {
        let noun = if unowned == 1 { "change" } else { "changes" };
        rows.push(format!("{unowned} {noun} outside any package"));
    }
    rows
}

/// Each scope a stage skipped or limited; a fully searched scope says
/// nothing beyond the summary line.
fn coverage(report: &BlastRadiusReport) -> Vec<String> {
    report
        .coverage
        .iter()
        .filter(|record| record.status != CoverageStatus::Searched)
        .map(|record| {
            let scope = match &record.scope {
                CoverageScope::Repository => "the repository".to_owned(),
                CoverageScope::Package { manifest } => code(manifest),
                CoverageScope::Path { path } => code(path),
                CoverageScope::DocumentRoot { path } => format!("document root {}", code(path)),
            };
            let reason = record.reason.as_ref().map_or_else(String::new, |reason| format!(": {}", token(reason)));
            format!("{} {} search of {scope}{reason}", token(&record.status), token(&record.stage))
        })
        .collect()
}

fn entry_head(entry: &BracketEntry) -> String {
    let reason = entry.reason.as_ref().map_or_else(String::new, |reason| format!(" ({})", token(reason)));
    format!("{}: {}, {}{reason}", package(&entry.package), token(&entry.status), token(&entry.run))
}

fn entry_lines(entry: &BracketEntry) -> Vec<String> {
    let mut lines = Vec::new();
    match entry.launch_directory.as_deref() {
        Some(launch) => lines.push(format!("launch directory {}", directory(launch))),
        None => lines.push("no launch directory runs this package's tests".to_owned()),
    }
    if let Some(seam) = &entry.seam {
        lines.push(format!("shared interface {}", token(&seam.state)));
    }
    lines.extend(entry.candidates.iter().map(|candidate| candidate_line(entry, candidate)));
    // The report leaves out the uses its candidates already cover, so each
    // one here has no test to run.
    lines.extend(entry.uses.iter().filter_map(use_line));
    lines
}

/// The place in this package that a use's evidence ends at.
fn use_line(used: &Witness) -> Option<String> {
    let site = used.steps.last()?;
    let owner = site.owner.as_deref().map_or_else(String::new, |owner| format!(" in {}", code(owner)));
    let line = site.location.range.as_ref().map_or_else(String::new, |range| format!(" line {}", range.line));
    let dangling = if site.dangling { ", names something that is gone" } else { "" };
    Some(format!("use{owner} ({}{line}){dangling}", code(&site.location.path)))
}

fn candidate_line(entry: &BracketEntry, candidate: &TestCandidate) -> String {
    // A test with no distance was reached only by reading a changed file,
    // which its proof already says.
    let evidence = candidate.distance.map_or_else(
        || token(&candidate.proof),
        |distance| format!("distance {distance}, {}", token(&candidate.proof)),
    );
    let source = code(&candidate.source.path);
    match &candidate.selector {
        Selector::Nextest(selector) => match (selector.filter.as_deref(), entry.launch_directory.as_deref()) {
            (Some(filter), Some(launch)) => {
                format!("{evidence} ({source}): {} from {}: {}", code("just test-slice"), directory(launch), code(filter))
            }
            (Some(filter), None) => format!("{evidence} ({source}): nextest filter {}", code(filter)),
            (None, _) => format!("{evidence} ({source}): no filter"),
        },
        Selector::Unplaced { reason, nextest } => {
            let name = nextest.as_ref().and_then(|selector| selector.test_name.as_deref());
            let name = name.map_or_else(String::new, |name| format!(" {}", code(name)));
            format!("{evidence} ({source}):{name} not runnable ({})", token(reason))
        }
    }
}

fn reason(reason: &DocumentReason) -> String {
    let at = reason.location.as_ref().map_or_else(String::new, |range| format!(" at {}", position(range)));
    let matched = reason
        .matched_declaration
        .as_deref()
        .or(reason.matched_path.as_deref())
        .map_or_else(String::new, |matched| format!(", matches {}", code(matched)));
    format!("{} {}{at}{matched}", token(&reason.kind), code(&reason.target))
}

fn position(range: &SourceRange) -> String {
    format!("line {} column {}", range.line, range.column)
}

fn finding(diagnostic: &Diagnostic, checkout: Option<&Path>) -> String {
    let source = diagnostic.source.as_ref();
    let file = source.and_then(|source| source.file.as_deref()).map(|file| {
        let relative = checkout.and_then(|checkout| file.strip_prefix(checkout).ok()).unwrap_or(file);
        biscuit_file::to_forward_slash_string(relative)
    });
    let place = match (file, source.and_then(|source| source.line)) {
        (Some(file), Some(line)) => format!(" ({} line {line})", code(&file)),
        (Some(file), None) => format!(" ({})", code(&file)),
        (None, _) => String::new(),
    };
    format!("{}: {}{place}", code(&diagnostic.code), message_markup(diagnostic))
}

/// A finding's message as Prose markup. A message its event template
/// prepared is already Markdown, its interpolated values escaped (a path
/// the template quotes in an expression arrives as `` \`path\` ``), so it is
/// used as it is; escaping it again would show those backslashes. Any other
/// message is literal text.
pub(super) fn message_markup(diagnostic: &Diagnostic) -> String {
    let prepared = diagnostic.user_event().is_some_and(|event| event.plan().is_some() && event.message() == diagnostic.message);
    if prepared { diagnostic.message.clone() } else { Prose::escape_text_outside_code_spans(&diagnostic.message) }
}

fn paragraph(out: &mut String, term: &Terminal, prose: &str) {
    push_block(out, &Prose::new(prose).render(term));
}

fn heading(out: &mut String, term: &Terminal, title: &str) {
    out.push('\n');
    paragraph(out, term, &format!("<b>{title}</b>"));
}

/// One bullet per row, or `empty` as a sentence when there is none.
fn list(out: &mut String, term: &Terminal, rows: Vec<String>, empty: &str) {
    if rows.is_empty() {
        paragraph(out, term, empty);
        return;
    }
    let items: Vec<RenderableTerminalContent> =
        rows.into_iter().map(|row| RenderableTerminalContent::from(Prose::new(row))).collect();
    push_block(out, &UnorderedList::from(items).with_bullet("• ").render(term));
}

fn nested(out: &mut String, term: &Terminal, head: String, lines: Vec<String>) {
    list(out, term, vec![head], "");
    if lines.is_empty() {
        return;
    }
    let items: Vec<RenderableTerminalContent> =
        lines.into_iter().map(|line| RenderableTerminalContent::from(Prose::new(line))).collect();
    push_block(out, &UnorderedList::from(items).with_bullet("    - ").render(term));
}

fn push_block(out: &mut String, block: &str) {
    out.push_str(block.trim_end_matches('\n'));
    out.push('\n');
}

#[cfg(test)]
mod tests {
    use darkmatter::blast_radius::{
        ChangeRow, ChangeSide, CoverageReason, CoverageRecord, DocumentReasonKind, DocumentRow, FileAnalysis,
        EntryReason, FileChangeStatus, NameMatch, NextestSelector, Proof, ReportBase, RunKind, RunStatus,
        SourceLocation, Stage, UnplacedReason, WitnessKind, WitnessStep,
    };

    use super::*;

    const FILTER: &str = "package(=kit) & kind(lib) & test(=tests::it's_`quoted`)";

    fn kit() -> PackageRef {
        PackageRef { manifest: "kit/lib/Cargo.toml".into(), name: "kit".into(), area: Some("kit".into()) }
    }

    fn candidate(selector: Selector) -> TestCandidate {
        TestCandidate {
            distance: Some(1),
            proof: Proof::Resolved,
            selector,
            source: SourceLocation { path: "kit/lib/src/lib.rs".into(), range: None },
            evidence: Vec::new(),
        }
    }

    fn report() -> BlastRadiusReport {
        let mut report = BlastRadiusReport::new(ReportBase {
            requested: "main".into(),
            commit: Some("0123456789abcdef0123456789abcdef01234567".into()),
        });
        report.changes = vec![
            ChangeRow {
                status: FileChangeStatus::Modified,
                current: Some(ChangeSide { path: "kit/lib/src/lib.rs".into(), owner: Some(kit()) }),
                base: Some(ChangeSide { path: "kit/lib/src/lib.rs".into(), owner: Some(kit()) }),
                language: Some("rust".into()),
                analysis: FileAnalysis::Compared,
                declarations: Vec::new(),
            },
            ChangeRow {
                status: FileChangeStatus::Added,
                current: Some(ChangeSide { path: "notes.md".into(), owner: None }),
                base: None,
                language: None,
                analysis: FileAnalysis::NotSource,
                declarations: Vec::new(),
            },
        ];
        report.brackets = vec![BracketEntry {
            bracket: Bracket::ChangedSymbols,
            run: RunKind::Narrowed,
            status: RunStatus::Proposed,
            package: kit(),
            launch_directory: Some("kit".into()),
            seam: None,
            candidates: vec![
                candidate(Selector::Nextest(NextestSelector {
                    package: Some("kit".into()),
                    target_kind: Some("lib".into()),
                    target_name: Some("kit".into()),
                    test_name: Some("tests::it's_`quoted`".into()),
                    name_match: Some(NameMatch::Exact),
                    filter: Some(FILTER.into()),
                })),
                candidate(Selector::Unplaced { reason: UnplacedReason::CustomHarness, nextest: None }),
            ],
            uses: Vec::new(),
            reason: None,
        }];
        report.documents = vec![DocumentRow {
            path: "kit/docs/guide.md".into(),
            reasons: vec![DocumentReason {
                kind: DocumentReasonKind::Link,
                target: "../lib/src/lib.rs".into(),
                matched_path: Some("kit/lib/src/lib.rs".into()),
                matched_declaration: None,
                location: Some(SourceRange { line: 3, column: 5, end_line: 3, end_column: 30 }),
            }],
        }];
        report.coverage = vec![
            CoverageRecord { stage: Stage::Changes, scope: CoverageScope::Repository, status: CoverageStatus::Searched, reason: None },
            CoverageRecord {
                stage: Stage::References,
                scope: CoverageScope::Package { manifest: "kit/lib/Cargo.toml".into() },
                status: CoverageStatus::Limited,
                reason: Some(CoverageReason::DepthTruncated),
            },
        ];
        report
    }

    fn plain() -> Terminal {
        crate::log::set_plain(true);
        crate::log::optimistic_terminal(Some(400))
    }

    fn order(text: &str, needles: &[&str]) {
        let mut from = 0;
        for needle in needles {
            let at = text[from..].find(needle).unwrap_or_else(|| panic!("`{needle}` after byte {from} in:\n{text}"));
            from += at + needle.len();
        }
    }

    #[test]
    fn sections_come_in_workflow_order_without_ansi() {
        let text = render(&report(), None, &plain());
        assert!(!text.contains('\u{1b}'), "{text}");
        order(&text, &[
            "Blast radius against `main` at commit `0123456789abcdef0123456789abcdef01234567`",
            "Changed packages",
            "`kit` (`kit/lib/Cargo.toml`, area `kit`)",
            "1 change outside any package",
            "Coverage",
            "limited references search of `kit/lib/Cargo.toml`: depth truncated",
            "Bracket 1",
            "`kit` (`kit/lib/Cargo.toml`, area `kit`): proposed, narrowed",
            "launch directory `kit/`",
            "distance 1, resolved (`kit/lib/src/lib.rs`): not runnable (custom harness)",
            "Bracket 2",
            "No entries.",
            "Bracket 3",
            "No entries.",
            "Documents",
            "`kit/docs/guide.md`",
            "link `../lib/src/lib.rs` at line 3 column 5, matches `kit/lib/src/lib.rs`",
            "Findings",
            "No findings.",
        ]);
    }

    #[test]
    fn a_filter_is_one_verbatim_code_span_beside_its_launch_directory() {
        let text = render(&report(), None, &plain());
        assert_eq!(code(FILTER), format!("``{FILTER}``"));
        assert_eq!(code("`edge"), "`` `edge ``");
        let line = text.lines().find(|line| line.contains("`just test-slice` from `kit/`: ")).expect(&text);
        assert!(line.contains(FILTER), "the filter is shown verbatim: {line}");
        assert!(!text.contains(&format!("'{FILTER}'")), "the filter is never shell-quoted: {text}");
    }

    #[test]
    fn a_test_reached_only_by_a_file_read_names_its_proof_once() {
        let mut report = report();
        let mut reader = candidate(Selector::Unplaced { reason: UnplacedReason::CustomHarness, nextest: None });
        reader.distance = None;
        reader.proof = Proof::FileRead;
        report.brackets[0].candidates = vec![reader];
        let text = render(&report, None, &plain());
        assert!(text.contains("- file read (`kit/lib/src/lib.rs`): not runnable (custom harness)"), "{text}");
        assert!(!text.contains("file read, file read"), "{text}");
    }

    fn used_at(line: usize, owner: Option<&str>, dangling: bool) -> Witness {
        let range = SourceRange { line, column: 5, end_line: line, end_column: 13 };
        Witness {
            kind: WitnessKind::Reference,
            steps: vec![
                WitnessStep {
                    location: SourceLocation { path: "kit/lib/src/lib.rs".into(), range: None },
                    owner: Some("helper".into()),
                    dangling: false,
                },
                WitnessStep {
                    location: SourceLocation { path: "app/src/lib.rs".into(), range: Some(range) },
                    owner: owner.map(str::to_owned),
                    dangling,
                },
            ],
        }
    }

    #[test]
    fn an_entry_shows_each_use_no_candidate_covers_after_its_candidates() {
        let mut report = report();
        let entry = &mut report.brackets[0];
        entry.bracket = Bracket::Dependents;
        entry.status = RunStatus::NeedsReview;
        entry.reason = Some(EntryReason::NoTrustedSelector);
        entry.uses = vec![used_at(12, Some("start"), false), used_at(30, None, true)];
        let with_tests = render(&report, None, &plain());
        order(&with_tests, &["`just test-slice`", "- use in `start` (`app/src/lib.rs` line 12)\n", "Documents"]);

        report.brackets[0].candidates.clear();
        let text = render(&report, None, &plain());
        order(&text, &[
            "needs review, narrowed (no trusted selector)",
            "- use in `start` (`app/src/lib.rs` line 12)\n",
            "- use (`app/src/lib.rs` line 30), names something that is gone\n",
            "Documents",
        ]);
        assert!(!text.contains("`helper`"), "{text}");
    }

    #[test]
    fn a_fully_searched_report_says_so() {
        let mut report = report();
        report.coverage.retain(|record| record.status == CoverageStatus::Searched);
        report.base.commit = None;
        let text = render(&report, None, &plain());
        assert!(text.contains("Every stage searched its whole scope."), "{text}");
        assert!(text.contains("the empty tree (unborn HEAD)"), "{text}");
    }
}
