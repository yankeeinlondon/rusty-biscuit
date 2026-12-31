//! The one output adapter: a [`Report`] as JSON, plain text, or terminal text.
//!
//! Text output is built from `Prose` markup in which every value that came
//! from the repository or the library (paths, package and declaration names,
//! revisions) is first made control-free with [`GitPath::display_escaped`]
//! and then escaped as Prose text, so it can neither open a markup style nor
//! carry a terminal control sequence. Diagnostics are rendered from fixed
//! messages per code plus typed fields only.

use std::io::IsTerminal as _;

use biscuit_terminal::components::list::UnorderedList;
use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::TerminalRenderable as _;
use biscuit_terminal::output::{
    OutputTarget, resolve_stderr_width, stderr_terminal_columns, terminal_target_options,
};
use biscuit_terminal::terminal::Terminal;
use change_detection::Report;
use change_detection::report::{
    ComparisonMode, DeclarationChangeKind, Diagnostic, DiagnosticCode, Endpoint, FileChange,
    FileKind, GitPath, Limit, Outcome, Relationship, Severity, Side, SideOrBoth, Span,
};
use renderable::{OutputOptions, TerminalProfile, Width};
use serde::Serialize;

use crate::args::Output;

/// What one invocation writes to each stream.
#[derive(Debug, PartialEq, Eq)]
pub struct Rendered {
    pub stdout: String,
    pub stderr: String,
}

pub fn render(report: &Report, output: Output) -> Rendered {
    match output {
        // The data contract: stdout is the one report and stderr stays empty.
        Output::Json => Rendered {
            stdout: json(report),
            stderr: String::new(),
        },
        Output::Plain => {
            let terminal = plain_terminal();
            text(report, &terminal, &terminal)
        }
        Output::Terminal => {
            let (stdout, stderr) = detected_terminals();
            text(report, &stdout, &stderr)
        }
    }
}

/// Pretty-printed, newline-terminated.
fn json(report: &Report) -> String {
    // Every report field is a string-keyed struct, enum or scalar.
    let mut out = serde_json::to_string_pretty(report).expect("a report always serializes");
    out.push('\n');
    out
}

/// A terminal that states no capability, so nothing it renders can hold an
/// escape sequence. Nothing is detected from the host.
fn plain_terminal() -> Terminal {
    Terminal::from_output_options(&OutputOptions::new(Width::Unlimited, TerminalProfile::plain()))
}

/// Stdout and stderr terminals, each degraded to plain unless its own stream
/// is a color terminal.
fn detected_terminals() -> (Terminal, Terminal) {
    let detected = Terminal::new();
    let profile = detected.output_profile();
    let stdout_width = detected.detected_columns().map_or(Width::Unlimited, Width::Columns);
    let stdout = terminal_target_options(OutputTarget::Terminal, &OutputOptions::new(stdout_width, profile.clone()));

    let stderr_profile = TerminalProfile {
        is_tty: std::io::stderr().is_terminal(),
        ..profile
    };
    let stderr = terminal_target_options(
        OutputTarget::Terminal,
        &OutputOptions::new(resolve_stderr_width(stderr_terminal_columns()), stderr_profile),
    );
    (Terminal::from_output_options(&stdout), Terminal::from_output_options(&stderr))
}

fn text(report: &Report, out: &Terminal, err: &Terminal) -> Rendered {
    // A failed comparison has no result to summarize; an empty summary would
    // read as "nothing changed".
    let stdout = if report.outcome == Outcome::Failed {
        String::new()
    } else {
        summary(report, out)
    };
    Rendered {
        stdout,
        stderr: diagnostics(report, err),
    }
}

// ---------------------------------------------------------------------------
// Summary, limits, effects (stdout)

fn summary(report: &Report, term: &Terminal) -> String {
    let mut blocks = vec![prose(&comparison_line(report), term)];
    if report.outcome == Outcome::Partial {
        blocks.push(prose(
            "<yellow>Partial report:</yellow> some inputs could not be captured reliably; \
             see the diagnostics on stderr.",
            term,
        ));
    }

    blocks.push(prose(&changes_line(report), term));
    if !report.files.is_empty() {
        blocks.push(list(report.files.iter().map(file_item), term));
    }
    if let Some(also) = also_changed_line(report) {
        blocks.push(prose(&also, term));
    }

    blocks.push(prose("<bold>Limits</bold>", term));
    if report.limits.is_empty() {
        blocks.push(prose("No limits were recorded.", term));
    } else {
        blocks.push(list(report.limits.iter().map(limit_item), term));
    }

    blocks.push(prose("<bold>Effects</bold>", term));
    if report.relationships.is_empty() {
        blocks.push(prose(
            "No possible effects were found. This does not mean nothing else is affected; \
             read the limits above.",
            term,
        ));
    } else {
        blocks.push(list(report.relationships.iter().map(effect_item), term));
    }

    join(blocks)
}

fn comparison_line(report: &Report) -> String {
    let comparison = &report.comparison;
    let revision = |side: &Option<change_detection::report::CapturedSide>| {
        side.as_ref()
            .and_then(|side| side.revision.as_deref())
            .map(text_value)
    };
    let compared = match comparison.mode {
        ComparisonMode::Worktree => "HEAD with the working tree".to_owned(),
        ComparisonMode::Staged => "HEAD with the index".to_owned(),
        ComparisonMode::Commits => match (revision(&comparison.base), revision(&comparison.head)) {
            (Some(base), Some(head)) => format!("commit {base} with commit {head}"),
            _ => "two commits".to_owned(),
        },
    };
    format!("<bold>Changes</bold> comparing {compared}")
}

fn changes_line(report: &Report) -> String {
    let mut changed = 0usize;
    let mut unchanged = 0usize;
    let mut kinds: Vec<(FileKind, usize)> = Vec::new();
    for file in &report.files {
        if file.kind == FileKind::UnchangedOnDisk {
            unchanged += 1;
            continue;
        }
        changed += 1;
        match kinds.iter_mut().find(|(kind, _)| *kind == file.kind) {
            Some((_, count)) => *count += 1,
            None => kinds.push((file.kind, 1)),
        }
    }
    kinds.sort();
    let by_kind: Vec<String> = kinds
        .iter()
        .map(|(kind, count)| format!("{count} {}", file_kind(*kind)))
        .collect();
    match (changed, unchanged) {
        (0, 0) => "No changed files.".to_owned(),
        (0, count) => format!("No changed files ({count} {}).", file_kind(FileKind::UnchangedOnDisk)),
        (count, 0) => format!("{count} {}: {}.", plural(count, "changed file", "changed files"), by_kind.join(", ")),
        (count, rest) => format!(
            "{count} {}: {} ({rest} {}).",
            plural(count, "changed file", "changed files"),
            by_kind.join(", "),
            file_kind(FileKind::UnchangedOnDisk),
        ),
    }
}

fn also_changed_line(report: &Report) -> Option<String> {
    let declarations = report
        .declarations
        .iter()
        .filter(|declaration| declaration.change != DeclarationChangeKind::Unchanged)
        .count();
    let counts = [
        (report.config_changes.len(), "configuration key", "configuration keys"),
        (declarations, "declaration", "declarations"),
        (report.dependency_changes.len(), "dependency change", "dependency changes"),
        (report.test_changes.len(), "test change", "test changes"),
    ];
    let parts: Vec<String> = counts
        .iter()
        .filter(|(count, ..)| *count > 0)
        .map(|(count, one, many)| format!("{count} {}", plural(*count, one, many)))
        .collect();
    (!parts.is_empty()).then(|| format!("Within them: {}.", parts.join(", ")))
}

fn file_item(file: &FileChange) -> String {
    let path = match (&file.old_path, &file.new_path) {
        (Some(old), Some(new)) if old != new => format!("{} -> {}", path_text(old), path_text(new)),
        (_, Some(path)) | (Some(path), None) => path_text(path),
        (None, None) => "(no path)".to_owned(),
    };
    let mut notes = Vec::new();
    if file.mode_changed && file.kind != FileKind::Added && file.kind != FileKind::Deleted {
        notes.push("mode changed");
    }
    if file.type_changed && file.kind != FileKind::TypeChanged {
        notes.push("type changed");
    }
    if let Some(staging) = &file.staging {
        if staging.untracked {
            notes.push("untracked");
        } else if staging.staged {
            notes.push("staged");
        }
    }
    let notes = if notes.is_empty() {
        String::new()
    } else {
        format!(" ({})", notes.join(", "))
    };
    format!("{} {path}{notes}", file_kind(file.kind))
}

fn limit_item(limit: &Limit) -> String {
    let mut item = format!("{} in {}", wire(&limit.code), wire(&limit.analysis));
    if let Some(side) = limit.side {
        item.push_str(&format!(", {}", side_or_both(side)));
    }
    if let Some(path) = &limit.path {
        item.push_str(&format!(": {}", located(path, limit.location.as_ref())));
    } else if let Some(location) = &limit.location {
        item.push_str(&format!(" at {}", line_column(location)));
    }
    if let Some(origin) = &limit.origin {
        item.push_str(&format!(" (from {})", endpoint(origin)));
    }
    item
}

fn effect_item(relationship: &Relationship) -> String {
    let reexport = relationship.evidence.as_ref().filter(|evidence| evidence.reexport == Some(true));
    let to = match reexport.and(relationship.to.kind.as_deref()) {
        Some(kind) => endpoint_with_kind(&relationship.to, &text_value(kind)),
        None => endpoint(&relationship.to),
    };
    let mut item = format!(
        "{} -> {} ({}, {})",
        endpoint(&relationship.from),
        to,
        wire(&relationship.origin),
        side(relationship.side),
    );
    if let Some(confidence) = reexport.and_then(|evidence| evidence.confidence) {
        item.push_str(&format!(" [re-export, {}]", wire(&confidence)));
    }
    if !relationship.via.is_empty() {
        let via: Vec<String> = relationship.via.iter().map(endpoint).collect();
        item.push_str(&format!(" via {}", via.join(", ")));
    }
    item
}

fn endpoint(endpoint: &Endpoint) -> String {
    endpoint_with_kind(endpoint, &wire(&endpoint.kind_of))
}

fn endpoint_with_kind(endpoint: &Endpoint, kind: &str) -> String {
    let name = endpoint
        .package
        .as_deref()
        .or(endpoint.name.as_deref())
        .map(text_value);
    let path = endpoint
        .path
        .as_ref()
        .or(endpoint.manifest.as_ref())
        .map(|path| located(path, endpoint.location.as_ref()));
    match (name, path) {
        (Some(name), Some(path)) => format!("{kind} {name} ({path})"),
        (Some(name), None) => format!("{kind} {name}"),
        (None, Some(path)) => format!("{kind} {path}"),
        (None, None) => kind.to_owned(),
    }
}

// ---------------------------------------------------------------------------
// Diagnostics (stderr)

fn diagnostics(report: &Report, term: &Terminal) -> String {
    let headline = match report.outcome {
        Outcome::Failed => Some("<red>error:</red> the comparison could not be performed."),
        Outcome::Partial => Some("<yellow>warning:</yellow> the report is partial; some inputs could not be captured reliably."),
        Outcome::Completed => None,
    };
    let mut blocks = Vec::new();
    if let Some(headline) = headline {
        blocks.push(prose(headline, term));
    } else if !report.diagnostics.is_empty() {
        blocks.push(prose("<bold>Diagnostics</bold>", term));
    }
    if !report.diagnostics.is_empty() {
        blocks.push(list(report.diagnostics.iter().map(diagnostic_item), term));
    }
    if blocks.is_empty() {
        String::new()
    } else {
        join(blocks)
    }
}

fn diagnostic_item(diagnostic: &Diagnostic) -> String {
    let severity = match diagnostic.severity {
        Severity::Error => "<red>error</red>",
        Severity::Warning => "<yellow>warning</yellow>",
    };
    let mut item = format!("{severity}: {} [{}]", diagnostic_message(diagnostic.code), wire(&diagnostic.code));
    if let Some(side) = diagnostic.side {
        item.push_str(&format!(", {}", side_or_both(side)));
    }
    if let Some(path) = &diagnostic.path {
        item.push_str(&format!(": {}", located(path, diagnostic.location.as_ref())));
    } else if let Some(location) = &diagnostic.location {
        item.push_str(&format!(" at {}", line_column(location)));
    }
    item
}

/// The fixed human message for each code. A message never includes text
/// from the library or the repository.
fn diagnostic_message(code: DiagnosticCode) -> &'static str {
    use DiagnosticCode as C;
    match code {
        C::NotARepository => "not inside a Git repository",
        C::WorktreeRequired => "this comparison needs a working tree, but the repository has none",
        C::RevisionNotFound => "the revision did not resolve",
        C::RevisionNotCommit => "the revision does not name a commit",
        C::IndexConflicted => "the index has unresolved conflicts",
        C::IndexUnreadable => "the index could not be read",
        C::ObjectMissing => "a required Git object is missing",
        C::ObjectUnreadable => "a required Git object could not be read",
        C::CaptureFailed => "a required input could not be captured",
        C::CaptureChanged => "the input changed while it was being read",
        C::PinChanged => "a pinned revision changed during capture",
        C::PathNotMaterializable => "the path cannot exist on this filesystem",
        C::PathAmbiguous => "the path is ambiguous on this filesystem",
        C::GitlinkUnreadable => "the submodule pointer could not be read",
        C::MalformedDocument => "the document could not be parsed",
        C::DuplicateKey => "the document repeats a key",
        C::TrailingContent => "the document has content after its value",
        C::UnsupportedTag => "the document uses an unsupported YAML tag",
        C::UnsupportedKeyType => "the document uses a key that is not a string",
        C::MultipleDocuments => "the file holds more than one YAML document",
        C::InvalidField => "a field has an invalid value",
        C::InvalidElement => "a list element has an invalid value",
        C::LocatorOmitted => "a dependency locator was omitted from the report",
        C::MembershipInvalid => "the workspace membership is invalid",
        C::MemberMissing => "a declared workspace member is missing",
        C::MemberGlobUnmatched => "a workspace member pattern matched nothing",
        C::DuplicatePackage => "two packages share a name",
        C::ConflictingWorkspaceClaims => "more than one workspace claims the package",
        C::BlastRadiusInvalidEntry => "a blast_radius entry is invalid",
        C::KindInvalid => "the document kind is invalid",
    }
}

// ---------------------------------------------------------------------------
// Shared spellings

/// One block of Prose markup rendered for `term`, without trailing newlines.
fn prose(markup: &str, term: &Terminal) -> String {
    Prose::new(markup).render(term).trim_end_matches('\n').to_owned()
}

fn list(items: impl Iterator<Item = String>, term: &Terminal) -> String {
    let mut list = UnorderedList::empty();
    for item in items {
        list.add(Prose::new(item));
    }
    list.render(term).trim_end_matches('\n').to_owned()
}

fn join(blocks: Vec<String>) -> String {
    let mut out = blocks.join("\n\n");
    out.push('\n');
    out
}

/// A repository or library value as inert Prose text: control characters
/// and invalid UTF-8 escaped first, then markup characters.
fn path_text(path: &GitPath) -> String {
    Prose::escape_text(&path.display_escaped())
}

fn text_value(value: &str) -> String {
    path_text(&GitPath::from(value))
}

/// The wire spelling of a fixed enum value (`cargo_declared`).
fn wire(value: &impl Serialize) -> String {
    let spelling = serde_json::to_value(value)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default();
    text_value(&spelling)
}

fn located(path: &GitPath, location: Option<&Span>) -> String {
    match location {
        Some(span) => format!("{}:{}", path_text(path), line_column(span)),
        None => path_text(path),
    }
}

fn line_column(span: &Span) -> String {
    format!("{}:{}", span.start.line, span.start.column)
}

fn side(side: Side) -> &'static str {
    match side {
        Side::Old => "old side",
        Side::New => "new side",
    }
}

fn side_or_both(side: SideOrBoth) -> &'static str {
    match side {
        SideOrBoth::Old => "old side",
        SideOrBoth::New => "new side",
        SideOrBoth::Both => "both sides",
    }
}

fn file_kind(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Added => "added",
        FileKind::Deleted => "deleted",
        FileKind::Modified => "modified",
        FileKind::Renamed => "renamed",
        FileKind::TypeChanged => "type changed",
        FileKind::UnchangedOnDisk => "unchanged on disk",
    }
}

fn plural<'a>(count: usize, one: &'a str, many: &'a str) -> &'a str {
    if count == 1 { one } else { many }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The contract's "old-side-only effect" example
    /// (`change-detection/docs/report.md`), trimmed to what rendering reads.
    const OLD_SIDE_EFFECT: &str = r#"{
      "schema_version": 1, "analyzer_version": 1, "outcome": "completed",
      "comparison": {
        "mode": "commits", "identity_generation": 1,
        "base": {"kind": "commit", "revision": "v1", "complete": true},
        "head": {"kind": "commit", "revision": "v2", "complete": true}
      },
      "files": [
        {"old_path": {"utf8": "app/Cargo.toml"}, "new_path": {"utf8": "app/Cargo.toml"},
         "kind": "modified", "content_changed": true, "mode_changed": false, "type_changed": false,
         "analysis": "toml"},
        {"old_path": {"utf8": "parser/src/lib.rs"}, "new_path": {"utf8": "parser/src/lib.rs"},
         "kind": "modified", "content_changed": true, "mode_changed": false, "type_changed": false,
         "analysis": "rust"}
      ],
      "config_changes": [
        {"old_path": {"utf8": "app/Cargo.toml"}, "new_path": {"utf8": "app/Cargo.toml"}, "format": "toml",
         "key": ["dependencies", "parser"], "change": "removed", "old_type": "mapping"}
      ],
      "declarations": [],
      "dependency_changes": [],
      "test_changes": [],
      "relationships": [
        {"origin": "cargo_declared", "side": "old",
         "from": {"type": "package", "package": "parser", "manifest": {"utf8": "parser/Cargo.toml"}},
         "to": {"type": "package", "package": "app", "manifest": {"utf8": "app/Cargo.toml"}},
         "via": [{"type": "package", "package": "mid", "manifest": {"utf8": "mid/Cargo.toml"}}],
         "conditional": {"table": "normal", "optional": false}}
      ],
      "limits": [
        {"code": "cross_file_reference", "analysis": "source", "side": "both", "path": {"utf8": "parser/src/lib.rs"}},
        {"code": "test_input_facts_missing", "analysis": "test_input", "side": "both"}
      ],
      "diagnostics": []
    }"#;

    fn report(json: &str) -> Report {
        serde_json::from_str(json).expect("a valid report")
    }

    /// A completed worktree report whose only file is `path`.
    fn with_path(path: serde_json::Value) -> Report {
        report(
            &serde_json::json!({
                "schema_version": 1, "analyzer_version": 1, "outcome": "completed",
                "comparison": {"mode": "worktree", "identity_generation": 1},
                "files": [{"new_path": path, "kind": "added", "content_changed": true,
                           "mode_changed": false, "type_changed": false, "analysis": "file_level",
                           "staging": {"staged": false, "unstaged": false, "untracked": true}}],
                "config_changes": [], "declarations": [], "dependency_changes": [],
                "test_changes": [], "relationships": [],
                "limits": [{"code": "unsupported_format", "analysis": "config", "side": "new", "path": path}],
                "diagnostics": []
            })
            .to_string(),
        )
    }

    fn failed(diagnostics: serde_json::Value, outcome: &str) -> Report {
        report(
            &serde_json::json!({
                "schema_version": 1, "analyzer_version": 1, "outcome": outcome,
                "comparison": {"mode": "commits", "identity_generation": 1},
                "files": [], "config_changes": [], "declarations": [], "dependency_changes": [],
                "test_changes": [], "relationships": [], "limits": [],
                "diagnostics": diagnostics
            })
            .to_string(),
        )
    }

    fn plain(report: &Report) -> Rendered {
        render(report, Output::Plain)
    }

    fn assert_no_escape(rendered: &Rendered) {
        for (stream, text) in [("stdout", &rendered.stdout), ("stderr", &rendered.stderr)] {
            assert!(!text.contains('\u{1b}'), "{stream} holds an ESC byte: {text:?}");
        }
    }

    #[test]
    fn plain_output_orders_summary_limits_then_effects_without_escapes() {
        let rendered = plain(&report(OLD_SIDE_EFFECT));
        assert_no_escape(&rendered);
        let out = &rendered.stdout;

        let summary = out.find("2 changed files: 2 modified.").expect(out);
        let limits = out.find("Limits").expect(out);
        let effects = out.find("Effects").expect(out);
        assert!(summary < limits && limits < effects, "{out}");

        for expected in [
            "commit v1 with commit v2",
            "modified app/Cargo.toml",
            "modified parser/src/lib.rs",
            "Within them: 1 configuration key.",
            "cross_file_reference in source, both sides: parser/src/lib.rs",
            "test_input_facts_missing in test_input, both sides",
            "package parser (parser/Cargo.toml) -> package app (app/Cargo.toml) (cargo_declared, old side) \
             via package mid (mid/Cargo.toml)",
        ] {
            assert!(out.contains(expected), "missing {expected:?} in:\n{out}");
        }
        assert_eq!(rendered.stderr, "", "a completed report without diagnostics writes nothing to stderr");
    }

    #[test]
    fn non_utf8_path_renders_escaped() {
        // `notes/caf\x80.txt`, from the contract's non-UTF-8 example.
        let rendered = plain(&with_path(serde_json::json!({"hex": "6e6f7465732f636166802e747874"})));
        assert_no_escape(&rendered);
        assert!(rendered.stdout.contains(r"added notes/caf\x80.txt (untracked)"), "{}", rendered.stdout);
        assert!(rendered.stdout.contains(r"unsupported_format in config, new side: notes/caf\x80.txt"));
    }

    #[test]
    fn control_characters_and_markup_in_a_path_render_as_inert_text() {
        let rendered = plain(&with_path(serde_json::json!({"utf8": "a\u{1b}[31mred_<b>x</b>_\u{7}.rs"})));
        assert_no_escape(&rendered);
        assert!(
            rendered.stdout.contains(r"added a\u{1b}[31mred_<b>x</b>_\u{7}.rs"),
            "{}",
            rendered.stdout
        );
    }

    #[test]
    fn terminal_rendering_keeps_path_escape_sequences_inert() {
        let term = Terminal::new_optimistic(200);
        let report = with_path(serde_json::json!({"utf8": "x\u{1b}]8;;https://e.io\u{7}y"}));
        let out = text(&report, &term, &term).stdout;
        assert!(!out.contains("\u{1b}]8;;https://e.io"), "{out:?}");
        assert!(out.contains(r"x\u{1b}]8;;https://e.io\u{7}y"), "{out:?}");
    }

    #[test]
    fn empty_completed_report_says_effects_are_not_proved_absent() {
        let out = plain(&failed(serde_json::json!([]), "completed")).stdout;
        assert!(out.contains("No changed files."), "{out}");
        assert!(out.contains("No limits were recorded."), "{out}");
        assert!(out.contains("does not mean nothing else is affected"), "{out}");
    }

    #[test]
    fn unchanged_on_disk_rows_are_labeled_separately_from_changed_files() {
        let staging_only = report(
            &serde_json::json!({
                "schema_version": 1, "analyzer_version": 1, "outcome": "completed",
                "comparison": {"mode": "worktree", "identity_generation": 1},
                "files": [
                    {"old_path": {"utf8": "a.rs"}, "new_path": {"utf8": "a.rs"},
                     "kind": "unchanged_on_disk", "content_changed": false,
                     "mode_changed": false, "type_changed": false, "analysis": "file_level",
                     "staging": {"staged": true, "unstaged": true, "untracked": false}},
                    {"old_path": {"utf8": "b.rs"}, "new_path": {"utf8": "b.rs"},
                     "kind": "unchanged_on_disk", "content_changed": false,
                     "mode_changed": false, "type_changed": false, "analysis": "file_level",
                     "staging": {"staged": true, "unstaged": true, "untracked": false}}
                ],
                "config_changes": [], "declarations": [], "dependency_changes": [],
                "test_changes": [], "relationships": [], "limits": [], "diagnostics": []
            })
            .to_string(),
        );
        let out = plain(&staging_only).stdout;
        assert!(out.contains("No changed files (2 unchanged on disk)."), "{out}");
        assert!(out.contains("unchanged on disk a.rs (staged)"), "{out}");
        assert!(out.contains("No possible effects were found."), "{out}");

        let mixed = report(
            &serde_json::json!({
                "schema_version": 1, "analyzer_version": 1, "outcome": "completed",
                "comparison": {"mode": "worktree", "identity_generation": 1},
                "files": [
                    {"old_path": {"utf8": "a.rs"}, "new_path": {"utf8": "a.rs"},
                     "kind": "modified", "content_changed": true,
                     "mode_changed": false, "type_changed": false, "analysis": "rust"},
                    {"old_path": {"utf8": "b.rs"}, "new_path": {"utf8": "b.rs"},
                     "kind": "unchanged_on_disk", "content_changed": false,
                     "mode_changed": false, "type_changed": false, "analysis": "file_level",
                     "staging": {"staged": true, "unstaged": true, "untracked": false}}
                ],
                "config_changes": [], "declarations": [], "dependency_changes": [],
                "test_changes": [], "relationships": [], "limits": [], "diagnostics": []
            })
            .to_string(),
        );
        let out = plain(&mixed).stdout;
        assert!(out.contains("1 changed file: 1 modified (1 unchanged on disk)."), "{out}");
    }

    #[test]
    fn failed_report_writes_only_fixed_diagnostics_to_stderr() {
        let report = failed(
            serde_json::json!([{"code": "revision_not_found", "severity": "error", "operation": "capture", "side": "old"}]),
            "failed",
        );
        let rendered = plain(&report);
        assert_no_escape(&rendered);
        assert_eq!(rendered.stdout, "", "a failed comparison has no summary");
        assert_eq!(
            rendered.stderr,
            "error: the comparison could not be performed.\n\n\
             - error: the revision did not resolve [revision_not_found], old side\n"
        );
        assert_eq!(report.exit_code(), 1);
    }

    #[test]
    fn outside_a_repository_is_a_failed_report_with_a_fixed_message() {
        let report = failed(
            serde_json::json!([{"code": "not_a_repository", "severity": "error", "operation": "capture"}]),
            "failed",
        );
        let rendered = plain(&report);
        assert!(rendered.stderr.contains("not inside a Git repository [not_a_repository]"), "{}", rendered.stderr);
        assert_eq!(report.exit_code(), 1);
    }

    #[test]
    fn partial_report_keeps_its_summary_and_locates_diagnostics() {
        let report = failed(
            serde_json::json!([{"code": "capture_changed", "severity": "error", "operation": "capture",
                                "side": "new", "path": {"utf8": "lib/src/parser.rs"},
                                "location": {"start": {"line": 3, "column": 7, "byte": 40}}}]),
            "partial",
        );
        let rendered = plain(&report);
        assert_no_escape(&rendered);
        assert!(rendered.stdout.contains("Partial report:"), "{}", rendered.stdout);
        assert!(rendered.stdout.contains("Limits"), "{}", rendered.stdout);
        assert!(
            rendered.stderr.contains(
                "error: the input changed while it was being read [capture_changed], new side: lib/src/parser.rs:3:7"
            ),
            "{}",
            rendered.stderr
        );
        assert_eq!(report.exit_code(), 1);
    }

    #[test]
    fn completed_report_with_limits_exits_zero() {
        let report = report(OLD_SIDE_EFFECT);
        assert!(!report.limits.is_empty());
        assert_eq!(report.exit_code(), 0);
    }

    #[test]
    fn json_is_one_document_and_leaves_stderr_empty() {
        let report = failed(
            serde_json::json!([{"code": "revision_not_found", "severity": "error", "operation": "capture", "side": "old"}]),
            "failed",
        );
        let rendered = render(&report, Output::Json);
        assert_eq!(rendered.stderr, "");
        let parsed: Report = serde_json::from_str(&rendered.stdout).expect("stdout is one report");
        assert_eq!(parsed, report);
    }

    #[test]
    fn every_diagnostic_code_has_a_message() {
        // Exhaustive by construction (the match has no wildcard); this pins
        // that no message is empty or carries markup.
        let codes: Vec<DiagnosticCode> = serde_json::from_value(serde_json::json!([
            "not_a_repository", "worktree_required", "revision_not_found", "revision_not_commit",
            "index_conflicted", "index_unreadable", "object_missing", "object_unreadable",
            "capture_failed", "capture_changed", "pin_changed", "path_not_materializable",
            "path_ambiguous", "gitlink_unreadable", "malformed_document", "duplicate_key",
            "trailing_content", "unsupported_tag", "unsupported_key_type", "multiple_documents",
            "invalid_field", "invalid_element", "locator_omitted", "membership_invalid",
            "member_missing", "member_glob_unmatched", "duplicate_package",
            "conflicting_workspace_claims", "blast_radius_invalid_entry", "kind_invalid"
        ]))
        .expect("known codes");
        for code in codes {
            let message = diagnostic_message(code);
            assert!(!message.is_empty() && !message.contains('<'), "{code:?}: {message:?}");
        }
    }
}
