//! The shared finding model: the additive `Diagnostic` fields and their data
//! form, the ordered collector, the human report, the missing-document
//! builder over biscuit-file's resolution, and the empty-body cause.

use std::path::Path;

use biscuit_file::{FileReference, FileResolutionContext};
use biscuit_terminal::terminal::Terminal;
use darkmatter::findings::reference::{DocumentConstruct, ListingMemo, missing_document};
use darkmatter::findings::{
    Diagnostic, DiagnosticSource, EMPTY_BODY_CODE, EmptyBodyCause, FINDING_CODES, FindingSink, MISSING_DOCUMENT_CODE,
    NOT_CHECKED_CODE, Severity, Subject, Trail, TrailFrame,
};
use darkmatter::findings::HumanLayout;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{CacheAccessMode, ComposeOptions, ComposeReport};
use serde_json::json;
use tempfile::TempDir;

/// The construct a host's `prompt:` field is.
const PROMPT: darkmatter::findings::HostConstruct =
    darkmatter::findings::HostConstruct { property: "prompt:", noun: "prompt file" };

fn plain() -> Terminal {
    let mut term = Terminal::new_optimistic(80);
    term.color_depth = biscuit_terminal::discovery::detection::ColorDepth::None;
    term.osc_link_support = false;
    term
}

fn warning(message: &str) -> Diagnostic {
    Diagnostic::actionable("composition.selection_key_as_data", Severity::Warning, message, "move it under `with:`")
}

const FALSE_BLOCK: &str = "::block when=\"review\"\nReview.\n::end-block\n";
const MAP: &str = "::map rows\n{{ blank }}\n::end-map\n";

fn compose_body(path: &Path, options: ComposeOptions) -> (Option<EmptyBodyCause>, ComposeReport) {
    let doc = Markdown::try_from(path).unwrap();
    let request = crate::request_support::request_at(path.parent().unwrap(), options.with_source_file(path));
    let (composed, report) = doc.compose_with(&request).unwrap();
    (EmptyBodyCause::classify_composed(doc.content(), composed.content(), &report), report)
}

#[test]
fn a_false_block_does_not_explain_other_empty_content() {
    let dir = TempDir::new().unwrap();
    let doc = dir.path().join("doc.md");
    for other in [
        "::block when=\"true\"\n{{ blank }}\n::end-block\n",
        "{{ blank }}\n",
        MAP,
        "::map none\nThis row never renders.\n::end-map\n",
        "ERASE_ME\n",
    ] {
        std::fs::write(&doc, format!(
            "---\n$schema: {{ rows: 'string[](required)', none: 'string[](required)' }}\nreview: false\nblank: ''\nrows: [row]\nnone: []\nreplace: {{ ERASE_ME: '' }}\n---\n{FALSE_BLOCK}{other}"
        )).unwrap();
        let (cause, report) = compose_body(&doc, ComposeOptions::new());
        assert_eq!(cause, Some(EmptyBodyCause::EmptyRendered), "{other}");
        assert_eq!(report.excluded_blocks.len(), 1, "{other}");
    }
}

#[test]
fn complete_exclusion_keeps_the_first_authored_position() {
    let dir = TempDir::new().unwrap();
    let doc = dir.path().join("doc.md");
    for suppressed in ["Review.", MAP, "ERASE_ME"] {
        std::fs::write(&doc, format!(
            "---\n$schema: {{ rows: 'string[](required)' }}\nreview: false\nrows: [row]\nreplace: {{ ERASE_ME: '' }}\n---\n  ::block when=\"review\"\n{suppressed}\n  ::end-block\n"
        )).unwrap();
        let (cause, report) = compose_body(&doc, ComposeOptions::new());
        let cause = cause.unwrap();
        assert!(matches!(&cause, EmptyBodyCause::ExcludedBlocks { blocks } if blocks.len() == 1 && blocks[0].condition == "review"),
            "{suppressed}: {cause:?}");
        assert_eq!(cause.authored_position(), Some((7, 3)), "{suppressed}");
        assert_eq!(report.excluded_blocks.len(), 1, "{suppressed}");
    }
}

#[test]
fn nested_exclusions_do_not_hide_enabled_content() {
    let dir = TempDir::new().unwrap();
    let doc = dir.path().join("doc.md");
    let nested = format!("::block when=\"true\"\n{FALSE_BLOCK}::end-block\n");
    std::fs::write(&doc, format!("---\nreview: false\n---\n{nested}")).unwrap();
    let (cause, report) = compose_body(&doc, ComposeOptions::new());
    assert_eq!(cause, Some(EmptyBodyCause::EmptyRendered));
    assert!(report.excluded_blocks.is_empty());

    std::fs::write(&doc, format!(
        "---\n$schema: {{ rows: 'string[](required)' }}\nreview: false\nblank: visible\nrows: [row]\n---\n{FALSE_BLOCK}{MAP}"
    )).unwrap();
    let (cause, report) = compose_body(&doc, ComposeOptions::new());
    assert_eq!(cause, None);
    assert_eq!(report.excluded_blocks.len(), 1);
}

#[test]
fn a_section_that_renders_to_nothing_participates_in_the_cause() {
    let dir = TempDir::new().unwrap();
    let doc = dir.path().join("doc.md");
    let section = dir.path().join("section.md");
    for body in ["", FALSE_BLOCK] {
        std::fs::write(&doc, format!("---\nreview: false\nblank: ''\nprologue: ./section.md\n---\n{body}")).unwrap();
        std::fs::write(&section, "{{ blank }}\n").unwrap();
        let (cause, _) = compose_body(&doc, ComposeOptions::new());
        assert_eq!(cause, Some(EmptyBodyCause::EmptyRendered), "{body}");

        std::fs::write(&section, "Visible prologue.\n").unwrap();
        assert_eq!(compose_body(&doc, ComposeOptions::new()).0, None, "{body}");
    }
}

#[test]
fn an_inline_section_that_renders_to_nothing_participates_in_the_cause() {
    let dir = TempDir::new().unwrap();
    let doc = dir.path().join("doc.md");
    std::fs::write(&doc, format!(
        "---\nreview: false\nblank: ''\nepilogue: '{{{{ blank }}}}'\n---\n{FALSE_BLOCK}"
    )).unwrap();
    let (cause, _) = compose_body(&doc, ComposeOptions::new());
    assert_eq!(cause, Some(EmptyBodyCause::EmptyRendered));
}

#[test]
fn an_inline_section_list_entry_that_renders_to_nothing_participates_in_the_cause() {
    let dir = TempDir::new().unwrap();
    let doc = dir.path().join("doc.md");
    let source = format!(
        "---\nreview: false\nblank: ''\nprologue: ['', '{{{{ blank }}}}']\n---\n{FALSE_BLOCK}"
    );
    std::fs::write(&doc, source).unwrap();

    let (cause, _) = compose_body(&doc, ComposeOptions::new());
    assert_eq!(cause, Some(EmptyBodyCause::EmptyRendered));
}

#[test]
fn explicitly_blank_sections_keep_the_complete_exclusion_cause() {
    let dir = TempDir::new().unwrap();
    let doc = dir.path().join("doc.md");
    let source = format!(
        "---\nreview: false\nprologue: ['', '  ']\nepilogue: ['  ', '']\n---\n{FALSE_BLOCK}"
    );
    std::fs::write(&doc, source).unwrap();

    let (cause, _) = compose_body(&doc, ComposeOptions::new());
    let cause = cause.unwrap();
    assert!(matches!(&cause, EmptyBodyCause::ExcludedBlocks { blocks } if blocks.len() == 1));
    assert_eq!(cause.authored_position(), Some((6, 1)));
}

#[test]
fn an_unfiled_block_keeps_its_body_line_without_guessing_file_coordinates() {
    let dir = TempDir::new().unwrap();
    let doc = Markdown::try_from_content(format!("---\nreview: false\n---\n{FALSE_BLOCK}")).unwrap();
    let request = crate::request_support::request_at(dir.path(), ComposeOptions::new());
    let (composed, report) = doc.compose_with(&request).unwrap();
    let cause = EmptyBodyCause::classify_composed(doc.content(), composed.content(), &report).unwrap();
    assert_eq!(cause.authored_position(), None);
    assert!(matches!(cause, EmptyBodyCause::ExcludedBlocks { blocks } if blocks[0].line == 1));
}

#[test]
fn an_included_childs_exclusion_evidence_stays_child_local() {
    let dir = TempDir::new().unwrap();
    let child = dir.path().join("child.md");
    std::fs::write(&child, format!("---\nreview: false\n---\n{FALSE_BLOCK}")).unwrap();
    let (child_cause, _) = compose_body(&child, ComposeOptions::new());
    let child_cause = child_cause.unwrap();
    assert!(matches!(&child_cause, EmptyBodyCause::ExcludedBlocks { .. }));
    assert_eq!(child_cause.authored_position(), Some((4, 1)));

    let root = dir.path().join("root.md");
    std::fs::write(&root, format!(
        "---\nreview: false\n---\n{FALSE_BLOCK}\n::file ./child.md\n\n::file ./child.md\n"
    )).unwrap();
    for mode in [CacheAccessMode::Off, CacheAccessMode::ReadWrite] {
        let (cause, report) = compose_body(&root, ComposeOptions::new().with_cache_access_mode(mode));
        assert_eq!(cause, Some(EmptyBodyCause::EmptyRendered), "{mode:?}");
        assert_eq!(report.excluded_blocks.len(), 1, "{mode:?}");
        assert_eq!(report.excluded_blocks[0].line, 4, "{mode:?}");
        assert_eq!(report.cache_stats.unwrap().hits > 0, matches!(mode, CacheAccessMode::ReadWrite));
    }
}

#[test]
fn a_new_actionable_finding_serializes_its_hint_and_host_trail_beside_the_existing_fields() {
    let finding = warning("`agent: opencode` is step data")
        .with_source(DiagnosticSource::at(Some("/work/_fleet.yaml".into()), 5, 7))
        .with_trail(Trail::host("task", "find", "sequence[0].agent"));
    let value = serde_json::to_value(&finding).unwrap();
    assert_eq!(value["hint"], "move it under `with:`");
    assert_eq!(value["trail"], json!([{ "kind": "host", "host": "task", "label": "find", "property": "sequence[0].agent" }]));
    // The existing fields keep their names and their null/empty forms.
    assert_eq!(value["iteration_path"], json!([]));
    assert_eq!(value["span"], json!(null));
    assert_eq!(value["expected_type"], json!(null));
    assert!(value.get("notes").is_none(), "an empty notes list is omitted");
    assert!(value.get("related").is_none());
}

#[test]
fn a_projected_finding_without_a_hint_or_trail_serializes_exactly_as_before() {
    let finding = Diagnostic::projected("dm.expression.uncertain_call", Severity::Warning, "might not bind", None);
    let value = serde_json::to_value(&finding).unwrap();
    let keys: Vec<&str> = value.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(
        keys,
        ["code", "severity", "message", "source", "expected_type", "actual_type", "span", "iteration_path"]
    );
}

#[test]
fn every_trail_frame_kind_is_tagged_and_the_trail_displays_on_one_line() {
    let trail = Trail::host("task", "metadata", "sequence[1]")
        .pushed(TrailFrame::Included {
            file: darkmatter::markdown::compose::ComposeSource::File("_frontmatter.md".into()),
            line: Some(4),
        })
        .pushed(TrailFrame::Iteration {
            collection: "teams".into(),
            position: darkmatter::markdown::compose::expression::iteration::IterationPosition::Index(2),
        });
    assert_eq!(trail.to_string(), "task metadata (sequence[1]) → _frontmatter.md:4 → teams[2]");
    let kinds: Vec<String> = serde_json::to_value(&trail).unwrap().as_array().unwrap().iter().map(|frame| frame["kind"].as_str().unwrap().to_string()).collect();
    assert_eq!(kinds, ["host", "included", "iteration"]);
}

#[test]
fn equivalent_findings_for_one_subject_collapse_and_distinct_occurrences_stay_apart() {
    let mut sink = FindingSink::new();
    // Two occurrences of tasks that share a file and a label.
    let first = sink.register_subject(Subject::construct("task", "same", "sequence[0]", None));
    let second = sink.register_subject(Subject::construct("task", "same", "sequence[1]", None));
    let original = sink.push(first, warning("one"));
    assert_eq!(sink.push(first, warning("one")), original, "a repeated push returns the original id");
    let other = sink.push(second, warning("one"));
    assert_ne!(other, original);
    // A different location is a different finding.
    sink.push(first, warning("one").with_source(DiagnosticSource::at(None, 2, 1)));
    let report = sink.finish();
    assert_eq!(report.diagnostics().len(), 3);
    assert_eq!(report.counts().warnings, 3);
}

/// A key for the `index`-th entry of `doc.md`'s `prologue:` naming `./clip.md`.
fn section_key(section: darkmatter::findings::SectionKey) -> darkmatter::findings::FindingKey {
    use darkmatter::findings::{Cause, FindingKey, Slot};
    use darkmatter::markdown::compose::ComposeSource;
    FindingKey::new(
        ComposeSource::File("/work/doc.md".into()),
        Slot::Section(section),
        Vec::new(),
        Cause::Reference { code: "dm.reference.missing_transclusion".to_string(), reference: Some("./clip.md".to_string()) },
    )
}

fn reference_row(severity: Severity, message: &str, hint: Option<&str>) -> Diagnostic {
    Diagnostic::projected("dm.reference.missing_transclusion", severity, message, hint.map(str::to_string))
        .with_source(DiagnosticSource::file_only(Some("/work/doc.md".into())))
}

#[test]
fn one_identity_pushed_in_either_order_is_one_finding_that_keeps_the_first_grade_and_fills_the_hint() {
    use darkmatter::findings::SectionKey::Prologue;
    let graph = || reference_row(Severity::Error, "file not found in prologue:", Some("create clip.md")).with_identity(section_key(Prologue));
    let compose = || reference_row(Severity::Warning, "transclusion target not found: ./clip.md", None).with_identity(section_key(Prologue));
    for (first, second, grade) in [(graph(), compose(), Severity::Error), (compose(), graph(), Severity::Warning)] {
        let mut sink = FindingSink::new();
        let subject = sink.register_subject(Subject::document("doc.md", None));
        let id = sink.push(subject, first);
        assert_eq!(sink.push(subject, second), id, "the same identity is the held finding");
        let report = sink.finish();
        let [held] = report.diagnostics()[..] else { panic!("{:#?}", report.diagnostics()) };
        assert_eq!(held.severity, grade, "the first stage keeps its grade");
        // The hint is filled when the first stage had none, never replaced.
        assert_eq!(held.hint.as_deref(), Some("create clip.md"));
    }
}

#[test]
fn a_held_hint_and_location_are_never_replaced_but_a_missing_line_is_filled() {
    use darkmatter::findings::SectionKey::Prologue;
    let located = reference_row(Severity::Error, "first", Some("first hint"))
        .with_source(DiagnosticSource::at(Some("/work/doc.md".into()), 2, 11))
        .with_identity(section_key(Prologue));
    let other = reference_row(Severity::Error, "second", Some("second hint"))
        .with_source(DiagnosticSource::at(Some("/work/doc.md".into()), 9, 1))
        .with_identity(section_key(Prologue));
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    sink.push(subject, located);
    sink.push(subject, other);
    let report = sink.finish();
    let held = report.diagnostics()[0];
    assert_eq!((held.message.as_str(), held.hint.as_deref()), ("first", Some("first hint")));
    assert_eq!(held.source.as_ref().and_then(|source| source.line), Some(2));

    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    sink.push(subject, reference_row(Severity::Error, "first", None).with_identity(section_key(Prologue)));
    sink.push(subject, reference_row(Severity::Error, "second", None)
        .with_source(DiagnosticSource::at(Some("/work/doc.md".into()), 2, 11))
        .with_identity(section_key(Prologue)));
    let report = sink.finish();
    assert_eq!(report.diagnostics()[0].source.as_ref().and_then(|source| source.line), Some(2));
}

#[test]
fn identical_renderings_under_different_identities_stay_two_findings() {
    use darkmatter::findings::SectionKey::{Epilogue, Prologue};
    let row = || reference_row(Severity::Error, "file not found in prologue:", Some("create clip.md"));
    // The same target in both section keys.
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    sink.push(subject, row().with_identity(section_key(Prologue)));
    sink.push(subject, row().with_identity(section_key(Epilogue)));
    assert_eq!(sink.finish().diagnostics().len(), 2);
    // Two entries of one list: one traversal numbers them apart, and a second
    // traversal numbered the same way merges entry for entry.
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("doc.md", None));
    let first = sink.push_all(subject, vec![row().with_identity(section_key(Prologue)), row().with_identity(section_key(Prologue))]);
    let again = sink.push_all(subject, vec![row().with_identity(section_key(Prologue)), row().with_identity(section_key(Prologue))]);
    assert_eq!(first.len(), 2);
    assert_ne!(first[0], first[1]);
    assert_eq!(first, again);
    // Reducing the second traversal to one entry still matches the first.
    let one = sink.push_all(subject, vec![row().with_identity(section_key(Prologue))]);
    assert_eq!(one, first[..1]);
    assert_eq!(sink.finish().diagnostics().len(), 2);
}

#[test]
fn retaining_severities_keeps_order_and_drops_emptied_subjects() {
    let mut sink = FindingSink::new();
    let first = sink.register_subject(Subject::construct("task", "a", "sequence[0]", None));
    let second = sink.register_subject(Subject::construct("task", "b", "sequence[1]", None));
    let third = sink.register_subject(Subject::construct("task", "c", "sequence[2]", None));
    sink.push(first, warning("one"));
    sink.not_checked(second, "preview", "because", None);
    sink.push(third, warning("two"));
    sink.push(third, warning("two"));
    let report = sink.finish().retaining_severities(&[Severity::Warning]);
    let labels: Vec<_> = report.subjects().iter().map(|subject| subject.label.as_str()).collect();
    assert_eq!(labels, ["a", "c"]);
    let messages: Vec<_> = report.diagnostics().iter().map(|finding| finding.message.as_str()).collect();
    assert_eq!(messages, ["one", "two"]);
    assert_eq!(report.subject(report.entries()[1].subject()).map(|subject| subject.label.as_str()), Some("c"));
}

#[test]
fn a_file_only_copy_of_a_finding_located_in_that_file_is_that_finding() {
    let file = || Some(std::path::PathBuf::from("/work/notes.md"));
    let at_line = || warning("one").with_source(DiagnosticSource::at(file(), 4, 16));
    let file_only = || warning("one").with_source(DiagnosticSource::file_only(file()));

    // Located first: the file-only copy is held once, at the line.
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("notes.md", None));
    let original = sink.push(subject, at_line());
    assert_eq!(sink.push(subject, file_only()), original);
    // File-only first: the located copy takes its place, keeping its order.
    let mut reversed = FindingSink::new();
    let other = reversed.register_subject(Subject::document("notes.md", None));
    let first = reversed.push(other, file_only());
    reversed.push(other, warning("two"));
    assert_eq!(reversed.push(other, at_line()), first);
    for report in [sink.finish(), reversed.finish()] {
        let held = &report.diagnostics()[0];
        assert_eq!(held.source.as_ref().and_then(|source| source.line), Some(4));
    }

    // Controls: another file, another line, or another message stays apart.
    let mut sink = FindingSink::new();
    let subject = sink.register_subject(Subject::document("notes.md", None));
    sink.push(subject, at_line());
    sink.push(subject, warning("one").with_source(DiagnosticSource::file_only(Some("/work/other.md".into()))));
    sink.push(subject, warning("one").with_source(DiagnosticSource::at(file(), 5, 1)));
    sink.push(subject, warning("two").with_source(DiagnosticSource::file_only(file())));
    assert_eq!(sink.finish().diagnostics().len(), 4);
}

#[test]
fn report_order_is_subject_registration_then_push_order_whatever_the_push_order() {
    let mut sink = FindingSink::new();
    let root = sink.register_subject(Subject::document("root", None));
    let task = sink.register_subject(Subject::construct("task", "a", "sequence[0]", None));
    sink.push(task, warning("task first"));
    sink.push(root, warning("root second"));
    sink.push(task, warning("task third"));
    let messages: Vec<String> = sink.finish().diagnostics().iter().map(|finding| finding.message.clone()).collect();
    assert_eq!(messages, ["root second", "task first", "task third"]);
}

#[test]
fn a_skipped_check_is_one_info_record_per_check_linked_to_the_located_blocker() {
    let mut sink = FindingSink::new();
    let task = sink.register_subject(Subject::construct("task", "metadata", "sequence[1]", None));
    let blocker = sink.push(
        task,
        Diagnostic::actionable(MISSING_DOCUMENT_CODE, Severity::Error, "the prompt file does not exist", "create it")
            .with_source(DiagnosticSource::at(Some("/w/_fleet.yaml".into()), 12, 15))
            .identified_by_reference(),
    );
    sink.not_checked(task, "provider", "the prompt file could not be read", Some(blocker));
    sink.not_checked(task, "inputs", "the prompt file could not be read", Some(blocker));
    // An unlocated blocker gives no related location.
    let unlocated = sink.push(task, warning("unlocated"));
    sink.not_checked(task, "model requirement", "no provider", Some(unlocated));
    assert!(sink.has_errors());
    let report = sink.finish();
    let skipped: Vec<&Diagnostic> = report.diagnostics().into_iter().filter(|finding| finding.code == NOT_CHECKED_CODE).collect();
    assert_eq!(skipped.len(), 3);
    assert!(skipped.iter().all(|finding| finding.severity == Severity::Info));
    assert_eq!(skipped[0].related.len(), 1);
    assert_eq!(skipped[0].related[0].source.line, Some(12));
    assert!(skipped[2].related.is_empty());
    assert_eq!(report.counts().info, 3);
}

/// A skipped check of one occurrence among several carries that
/// occurrence's trail, so two occurrences of one file stay apart as data.
#[test]
fn a_skipped_check_within_an_occurrence_carries_its_trail() {
    let mut sink = FindingSink::new();
    let host = |label: &str, property: &str| {
        Trail::new(vec![TrailFrame::Host { host: "task", label: label.into(), property: property.into(), source: None }])
    };
    let first = sink.register_subject(Subject::construct("task", "a → s", "sequence[0]", None));
    let second = sink.register_subject(Subject::construct("task", "b → s", "sequence[0]", None));
    sink.not_checked_within(first, "provider", "no executable", None, host("a", "sequence[0]"));
    sink.not_checked_within(second, "provider", "no executable", None, host("b", "sequence[1]"));
    let report = sink.finish();
    let trails: Vec<serde_json::Value> =
        report.diagnostics().iter().map(|finding| serde_json::to_value(finding).unwrap()["trail"].clone()).collect();
    assert_eq!(trails[0][0]["label"], "a");
    assert_eq!(trails[1][0]["label"], "b");
    assert_eq!(report.counts().info, 2);
}

#[test]
fn the_human_report_groups_skipped_checks_under_their_subject_and_shows_where_and_how() {
    let mut sink = FindingSink::new();
    let launch = Path::new("/work");
    let find = sink.register_subject(Subject::construct("task", "find", "sequence[0]", None));
    let quiet = sink.register_subject(Subject::construct("task", "quiet", "sequence[1]", None));
    let _ = quiet;
    let blocker = sink.push(
        find,
        Diagnostic::actionable("composition.no_executable", Severity::Error, "this task has no executable", "add `prompt: ./metadata.md`")
            .with_source(DiagnosticSource::at(Some("/work/renderers/_fleet.yaml".into()), 10, 7))
            .with_note("1. --provider flag  not given"),
    );
    sink.not_checked(find, "provider", "no executable", Some(blocker));
    sink.not_checked(find, "inputs", "no executable", Some(blocker));
    let rendered = sink.finish().render_human(&plain(), &HumanLayout { width: Some(80), launch_dir: Some(launch.into()) });
    assert_eq!(
        rendered,
        "task find (sequence[0])\n\n  ■ Error (composition.no_executable)\n  ┃\n  ┃ this task has no executable\n  ┃\n  ┃ 1. --provider flag  not given\n  ┃\n  ┃ renderers/_fleet.yaml\n  ┃\n  ┃ hint: add `prompt: ./metadata.md`\n\n  ℹ not checked: provider, inputs (no executable)",
        "a subject without findings is not shown"
    );
}

#[test]
fn a_long_message_wraps_under_its_text_at_the_layout_width() {
    let mut sink = FindingSink::new();
    let task = sink.register_subject(Subject::construct("task", "metadata", "sequence[1]", None));
    sink.push(task, warning("this task has no executable, so it would compose the body of renderers/_fleet.yaml, and a YAML file has no body"));
    let rendered = sink.finish().render_human(&plain(), &HumanLayout { width: Some(80), launch_dir: None });
    let lines: Vec<&str> = rendered.lines().collect();
    assert!(lines.iter().all(|line| line.chars().count() <= 80), "{rendered}");
    assert_eq!(lines[2], "  ■ Warning (composition.selection_key_as_data)");
    assert!(lines[4].starts_with("  ┃ this task has no executable"), "{rendered}");
    assert!(lines[5].starts_with("  ┃ ") && lines[5].len() > 6, "the message continues beside the bar: {rendered}");
}

#[test]
fn a_confirmed_no_match_is_a_missing_document_finding_with_its_resolution_evidence() {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("_frontmatter.yaml"), "").unwrap();
    let context = FileResolutionContext::new(dir.path());
    let resolution = FileReference::new("./_frontmatter.md").unwrap().resolve_detailed(&context);
    let mut memo = ListingMemo::new();
    let finding = missing_document(DocumentConstruct { host: PROMPT, launch_dir: None }, &resolution, &mut memo)
        .expect("a no-match builds the finding")
        .identified_by_reference();
    assert_eq!(finding.code, MISSING_DOCUMENT_CODE);
    assert_eq!(finding.severity, Severity::Error);
    assert_eq!(finding.message, "the prompt file does not exist");
    let details = finding.reference_details.as_ref().unwrap();
    assert_eq!(details.construct.as_deref(), Some("prompt:"));
    assert_eq!(details.reference.as_deref(), Some("./_frontmatter.md"));
    assert_eq!(details.failure.as_deref(), Some("no-match"));
    let expected = biscuit_file::to_forward_slash_string(&dir.path().join("_frontmatter.md"));
    assert_eq!(details.resolved.as_deref(), Some(expected.as_str()));
    assert!(finding.hint.as_deref().unwrap().starts_with(&format!("create {expected}")));
    // The near name is suggested.
    let suggestions = details.suggestions.clone().unwrap();
    assert_eq!(suggestions, [biscuit_file::to_forward_slash_string(&dir.path().join("_frontmatter.yaml"))]);
    assert_eq!(memo.listed(), 1);
    // A second reference into the same directory reuses its listing.
    let again = FileReference::new("./_frontmater.md").unwrap().resolve_detailed(&context);
    missing_document(DocumentConstruct { host: PROMPT, launch_dir: None }, &again, &mut memo).unwrap();
    assert_eq!(memo.listed(), 1);
}

#[test]
fn a_match_or_any_other_failure_is_not_a_missing_document() {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("here.md"), "").unwrap();
    let context = FileResolutionContext::new(dir.path());
    let construct = DocumentConstruct { host: PROMPT, launch_dir: None };
    let matched = FileReference::new("./here.md").unwrap().resolve_detailed(&context);
    assert!(missing_document(construct, &matched, &mut ListingMemo::new()).is_none());
    // A directory where a file is required is not a no-match.
    std::fs::create_dir(dir.path().join("folder.md")).unwrap();
    let wrong_kind = FileReference::new("./folder.md").unwrap().resolve_detailed(&context);
    if !matches!(wrong_kind.outcome(), biscuit_file::DetailedOutcome::Failed(biscuit_file::ResolutionFailure::NoMatch)) {
        assert!(missing_document(construct, &wrong_kind, &mut ListingMemo::new()).is_none());
    }
}

#[test]
fn a_literal_glob_reference_gets_the_resolver_glob_hint() {
    let dir = TempDir::new().unwrap();
    let context = FileResolutionContext::new(dir.path());
    let resolution = FileReference::new("./*.md").unwrap().resolve_detailed(&context);
    if let Some(finding) = missing_document(DocumentConstruct { host: PROMPT, launch_dir: None }, &resolution, &mut ListingMemo::new()) {
        assert_eq!(finding.record().hint.as_deref(), resolution.glob_hint());
    }
}

#[test]
fn the_empty_body_cause_names_only_what_is_proven() {
    assert_eq!(EmptyBodyCause::classify("", ""), Some(EmptyBodyCause::AuthoredEmpty));
    assert_eq!(EmptyBodyCause::classify("  \n\t", "\n"), Some(EmptyBodyCause::Whitespace));
    assert_eq!(EmptyBodyCause::classify("{{ x }}", "  "), Some(EmptyBodyCause::EmptyRendered));
    assert_eq!(EmptyBodyCause::classify("", "text"), None);
}

#[test]
fn every_finding_code_is_declared_once_across_the_two_catalogs() {
    use darkmatter::markdown::compose::policy::COMPOSE_DIAGNOSTIC_CODES;
    let catalog: Vec<&str> = COMPOSE_DIAGNOSTIC_CODES.iter().map(|(code, _)| *code).collect();
    // The codes `md compose` emits are listed once, in its catalog; the
    // host-only codes stay out of it.
    assert!(catalog.contains(&EMPTY_BODY_CODE) && catalog.contains(&NOT_CHECKED_CODE));
    let codes: Vec<&str> = FINDING_CODES.iter().map(|(code, _)| *code).collect();
    assert_eq!(codes, [MISSING_DOCUMENT_CODE]);
    assert!(codes.iter().all(|code| code.starts_with("dm.") && !catalog.contains(code)));
}

#[test]
fn the_generic_presentation_groups_a_subjects_findings_and_escapes_authored_text() {
    let mut sink = FindingSink::new();
    let task = sink.register_subject(Subject::construct("task", "<b>bold</b>", "sequence[0]", None));
    let blocker = sink.push(
        task,
        Diagnostic::actionable("composition.no_executable", Severity::Error, "no executable for <b>x</b>", "add `prompt: ./a.md`")
            .with_source(DiagnosticSource::at(Some("/work/fleet.yaml".into()), 10, 7)),
    );
    sink.not_checked(task, "inputs", "no executable", Some(blocker));
    let report = sink.finish();

    let options = renderable::output::OutputOptions::new(
        renderable::output::Width::Unlimited,
        renderable::output::TerminalProfile::plain(),
    );
    let rendered = report.presentation().with_launch_dir("/work").render_terminal(&options).unwrap();
    assert_eq!(
        rendered,
        "task <b>bold</b> (sequence[0])\n\n  ■ Error (composition.no_executable)\n  ┃\n  ┃ no executable for <b>x</b>\n  ┃\n  ┃ fleet.yaml\n  ┃\n  ┃ hint: add `prompt: ./a.md`\n\n  ℹ not checked: inputs (no executable)"
    );
}

/// The report contract of every code in [`REPORTED_FINDING_CODES`]: each has
/// a fixture under `tests/fixtures/findings/<code>/` whose `finding` case
/// produces that code and whose `control` produces no finding at all, and
/// the finding's report is pinned as plain text (width 80, no color) and as
/// JSON.
///
/// A case holds `doc.md`, composed in a work folder beside a hermetic home,
/// and optionally: `network` (the home's `permissions.network`), `dry-run`
/// (compose passively; each deferral is a `not checked` row), `reference` (a
/// `prompt:` reference resolved through the missing-document builder), and
/// `preflight` (run the public approval-discovery check first),
/// and `warning` (an uncoded warning projected through `warning_diagnostic`:
/// the seam for the fallback no authored input reaches). The empty body is
/// classified from the composition that ran, as a host does.
mod reported_codes {
    use std::path::{Path, PathBuf};

    use biscuit_file::{FileReference, FileResolutionContext};
    use darkmatter::findings::reference::{DocumentConstruct, ListingMemo, missing_document};
    use darkmatter::findings::{
        Diagnostic, DiagnosticSource, EMPTY_BODY_CODE, EmptyBodyCause, FindingReport, FindingSink, HumanLayout,
        REPORTED_FINDING_CODES, Severity, Subject,
    };
    use darkmatter::markdown::Markdown;
    use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, warning_diagnostic};
    use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, ComposeWarning, RequestSnapshot};

    fn fixtures() -> PathBuf {
        biscuit_test_harness::manifest_dir!().join("tests/fixtures/findings")
    }

    fn copy_dir(from: &Path, to: &Path) {
        for entry in std::fs::read_dir(from).unwrap() {
            let entry = entry.unwrap();
            std::fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }

    /// The case's report and the temporary root it ran under.
    fn report_for(case: &Path) -> (FindingReport, tempfile::TempDir, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let (home, work) = (root.join("home"), root.join("work"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(&work).unwrap();
        copy_dir(case, &work);
        let read = |name: &str| std::fs::read_to_string(work.join(name)).ok().map(|text| text.trim().to_string());
        if let Some(network) = read("network") {
            std::fs::write(home.join(".darkmatter.yaml"), format!("permissions:\n  network: {network}\n")).unwrap();
        }

        let doc = work.join("doc.md");
        let mut sink = Sink { sink: FindingSink::new(), root: root.clone() };
        let subject = sink.sink.register_subject(Subject::document("doc.md", Some(doc.clone())));
        if let Some(reference) = read("reference") {
            let resolution = FileReference::new(&reference).unwrap().resolve_detailed(&FileResolutionContext::new(&work));
            let construct = DocumentConstruct { host: super::PROMPT, launch_dir: Some(&work) };
            if let Some(finding) = missing_document(construct, &resolution, &mut ListingMemo::new()) {
                sink.push(subject, finding.identified_by_reference());
            }
        }
        if let Some(message) = read("warning") {
            sink.push(subject, warning_diagnostic(&ComposeWarning::new("fixture", message)));
        }

        let snapshot = RequestSnapshot::new(&work).with_home(Some(home));
        let options = ComposeOptions::new().with_source_file(&doc).with_allow_remote_transclusion(true).with_cache_root(root.join("cache"));
        let options = if work.join("dry-run").exists() { options.with_dry_run() } else { options };
        let request = ComposeRequest::prepare(options, &snapshot).unwrap();
        let session = request.options().passive_session().cloned();
        let markdown = Markdown::try_from(doc.as_path()).unwrap();
        if work.join("preflight").exists() {
            if let Err(error) = markdown.compose_preflight(&request) {
                for diagnostic in error_diagnostics(&error) {
                    sink.push(subject, diagnostic);
                }
            }
            return (sink.sink.finish(), dir, root);
        }
        match markdown.compose_with_warnings(&request) {
            Ok((composed, report)) => {
                for warning in &report.warnings {
                    sink.push(subject, warning_diagnostic(warning));
                }
                if let Some(cause) = EmptyBodyCause::classify_composed(markdown.content(), composed.content(), &report) {
                    sink.push(
                        subject,
                        Diagnostic::actionable(EMPTY_BODY_CODE, Severity::Warning, format!("the document {}", cause.phrase()), cause.hint(darkmatter::findings::AuthoredConstruct::Body))
                            .with_source(DiagnosticSource::file_only(Some(doc.clone()))),
                    );
                }
            }
            Err(failure) => {
                for warning in &failure.warnings {
                    sink.push(subject, warning_diagnostic(warning));
                }
                for diagnostic in error_diagnostics(&failure.error) {
                    sink.push(subject, diagnostic);
                }
            }
        }
        for deferral in session.map(|session| session.deferrals()).unwrap_or_default() {
            sink.sink.not_checked(subject, &deferral.authored, &deferral.reason.describe(), None);
        }
        (sink.sink.finish(), dir, root)
    }

    /// A sink that writes the temporary root portably in the text the plain
    /// report wraps (messages, notes, suggestions), so a wrap point never
    /// depends on the host's temporary directory. Paths the report shows
    /// relative to the launch directory stay real.
    struct Sink {
        sink: FindingSink,
        root: PathBuf,
    }

    impl Sink {
        fn push(&mut self, subject: darkmatter::findings::SubjectId, mut finding: Diagnostic) {
            finding.message = portable(&finding.message, &self.root);
            for note in &mut finding.notes {
                *note = portable(note, &self.root);
            }
            if let Some(suggestions) = finding.reference_details.as_mut().and_then(|details| details.suggestions.as_mut()) {
                for suggestion in suggestions {
                    *suggestion = portable(suggestion, &self.root);
                }
            }
            self.sink.push(subject, finding);
        }
    }

    /// `text` with the temporary root spelled `[ROOT]` and the path after it
    /// written with `/`, so a snapshot is the same on every OS.
    fn portable(text: &str, root: &Path) -> String {
        let mut text = text.to_string();
        let native = root.to_string_lossy();
        for spelling in [native.replace(r"\.", r"\\."), native.into_owned(), biscuit_file::to_forward_slash_string(root)] {
            text = text.replace(&spelling, "[ROOT]");
        }
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(at) = rest.find("[ROOT]") {
            out.push_str(&rest[..at]);
            rest = &rest[at..];
            let end = rest.find(|c: char| c.is_whitespace() || matches!(c, '"' | '`' | ':' | ',')).unwrap_or(rest.len());
            out.push_str(&rest[..end].replace("\\\\", "/").replace('\\', "/"));
            rest = &rest[end..];
        }
        out.push_str(rest);
        out
    }

    fn portable_json(value: &mut serde_json::Value, root: &Path) {
        use serde_json::Value;
        match value {
            Value::String(text) => *text = portable(text, root),
            Value::Array(items) => items.iter_mut().for_each(|item| portable_json(item, root)),
            Value::Object(fields) => fields.values_mut().for_each(|field| portable_json(field, root)),
            _ => {}
        }
    }

    #[test]
    fn portable_snapshot_keeps_line_breaks_after_escaped_windows_paths() {
        let root = Path::new(r"C:\Temp\.tmp");
        let message = "C:\\Temp\\\\.tmp\\work\\doc.md:3:1\n\nInspect the reference.";
        let mut value = serde_json::json!({"message": message});
        portable_json(&mut value, root);
        assert_eq!(value["message"], "[ROOT]/work/doc.md:3:1\n\nInspect the reference.");
    }

    fn snapshot_name(code: &str) -> String {
        code.replace('.', "_")
    }

    fn assert_case(code: &str, kind: &str) {
        let (report, _dir, root) = report_for(&fixtures().join(code).join(kind));
        let codes: Vec<&str> = report.diagnostics().iter().map(|finding| finding.code.as_str()).collect();
        if kind == "control" {
            assert!(codes.is_empty(), "{code} control produces no finding: {codes:?}");
            return;
        }
        assert_eq!(codes, [code], "{code} produces exactly its finding");
        let mut term = biscuit_terminal::terminal::Terminal::new_optimistic(80);
        term.color_depth = biscuit_terminal::discovery::detection::ColorDepth::None;
        term.osc_link_support = false;
        // Unwrapped: the temporary root is replaced after rendering, and its
        // length differs by OS, so a wrapped row would break differently.
        let plain = report.render_human(&term, &HumanLayout { width: None, launch_dir: Some(root.join("work")) });
        insta::assert_snapshot!(format!("reported_{}_plain", snapshot_name(code)), portable(&plain, &root));
        let mut value = serde_json::json!({
            "diagnostics": report.diagnostics(),
            "counts": report.counts(),
        });
        for record in value["diagnostics"].as_array_mut().unwrap() {
            if let Some(at) = record.get_mut("at") {
                let parsed = chrono::DateTime::parse_from_rfc3339(at.as_str().unwrap()).unwrap();
                assert_eq!(parsed.offset().local_minus_utc(), 0);
                *at = "<at>".into();
            }
        }
        portable_json(&mut value, &root);
        let json = serde_json::to_string_pretty(&value).unwrap();
        insta::assert_snapshot!(format!("reported_{}_json", snapshot_name(code)), json);
    }

    macro_rules! reported {
        ($($name:ident => $code:literal),* $(,)?) => {
            $(#[test] fn $name() { assert_case($code, "finding"); })*
            mod control {
                $(#[test] fn $name() { super::assert_case($code, "control"); })*
            }
            const TESTED: &[&str] = &[$($code),*];
        };
    }

    reported!(
        missing_document_reference => "dm.reference.missing_document",
        unknown_key => "dm.schema.unknown_key",
        removed_key => "dm.schema.removed_key",
        near_miss_key => "dm.schema.near_miss_key",
        empty_body => "dm.compose.empty_body",
        not_checked => "dm.check.not_checked",
        uncoded_warning => "dm.compose.warning",
        slot_network_denied => "dm.schema.slot_network_denied",
        transclusion_failure => "dm.transclusion.failure",
        remote_needs_approval => "dm.transclusion.remote_needs_approval",
        pending_section_target => "dm.transclusion.pending_section_target",
    );

    fn sorted(items: impl IntoIterator<Item = String>) -> Vec<String> {
        let mut items: Vec<String> = items.into_iter().collect();
        items.sort();
        items
    }

    /// The guard: the scoped codes come from the production declaration, and
    /// each has its tests, its fixture pair, and both snapshots; every
    /// fixture and snapshot names a scoped code.
    #[test]
    fn every_reported_code_has_its_fixture_pair_and_both_snapshots() {
        let scoped = sorted(REPORTED_FINDING_CODES.iter().map(|code| code.to_string()));
        assert_eq!(sorted(TESTED.iter().map(|code| code.to_string())), scoped, "every scoped code has its two tests");

        let fixtures = sorted(std::fs::read_dir(fixtures()).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()));
        assert_eq!(fixtures, scoped, "one fixture directory per scoped code");
        for code in &scoped {
            for kind in ["finding", "control"] {
                assert!(fixtures_case(code, kind).join("doc.md").is_file(), "{code} has a `{kind}` case");
            }
        }

        let prefix = "l1__findings__reported_codes__reported_";
        let snapshots = sorted(
            std::fs::read_dir(biscuit_test_harness::manifest_dir!().join("tests/l1/snapshots"))
                .unwrap()
                .filter_map(|entry| {
                    let name = entry.unwrap().file_name().to_string_lossy().into_owned();
                    name.strip_prefix(prefix)?.strip_suffix(".snap").map(str::to_string)
                }),
        );
        let expected = sorted(scoped.iter().flat_map(|code| {
            let name = snapshot_name(code);
            [format!("{name}_plain"), format!("{name}_json")]
        }));
        assert_eq!(snapshots, expected, "a plain and a JSON snapshot per scoped code, and no other");
    }

    fn fixtures_case(code: &str, kind: &str) -> PathBuf {
        fixtures().join(code).join(kind)
    }
}

#[test]
fn a_skipped_check_retains_its_classified_blockers_original_reason() {
    let dir = TempDir::new().unwrap();
    let file = dir.path().join("sequence.yaml");
    let legacy = "sequence shell source requires approval";
    for reason in ["denied", "blacklisted"] {
        let mut sink = FindingSink::new();
        let task = sink.register_subject(Subject::construct("task", "review", "sequence[0]", None));
        let mut blocker = Diagnostic::projected("composition.shell_not_approved", Severity::Error, legacy, None)
            .with_source(DiagnosticSource::at(Some(file.clone()), 4, 9));
        let detail = json!({"command": "printf denied", "reason": reason});
        darkmatter::user_events::document::attach(&mut blocker, "shell/not-approved/rejected", detail, true);
        let blocker = sink.push(task, blocker);
        sink.not_checked(task, "provider", "shell refused", Some(blocker));
        let report = sink.finish();
        let skipped = report.diagnostics().into_iter().find(|record| record.code == NOT_CHECKED_CODE).unwrap();
        let value = serde_json::to_value(skipped).unwrap();
        assert_eq!(value["code"], NOT_CHECKED_CODE);
        let quoted = value["related"][0]["message"].as_str().unwrap();
        assert!(quoted.contains("printf denied") && quoted != reason && quoted != legacy, "the blocker's rendered explanation is quoted: {quoted}");
        assert_eq!(skipped.related[0].source.file.as_ref(), Some(&file));
        assert_eq!(skipped.related[0].source.line, Some(4));
        assert_eq!(skipped.related[0].source.column, Some(9));
        assert_eq!(report.counts().info, 1);
    }
}
