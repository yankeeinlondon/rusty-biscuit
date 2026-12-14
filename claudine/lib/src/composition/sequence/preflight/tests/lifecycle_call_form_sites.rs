//! A lifecycle call the parser refuses in a sequence's or group's own
//! events is reported in the file that wrote it: its action's property as
//! that file writes it, with a caret inside the call scalar where the
//! file's text proves one.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::container_calls_tests::{OK, graph, placements};
use super::*;
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};

/// The file, 1-based line and column, and caret byte of `error`'s report.
fn reported(error: &CompositionError) -> (String, Option<usize>, Option<usize>, Option<usize>) {
    let record = failure_diagnostics(error, &ReportContext::default()).remove(0);
    let source = record.source.as_ref().expect("the record names its file");
    let file = source.file.as_deref().and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    (file, source.line, source.column, record.display.captured.as_ref().and_then(|site| site.caret()))
}

/// The 1-based line and column of byte `offset` of `text`.
fn position(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset];
    (before.matches('\n').count() + 1, before.rsplit('\n').next().unwrap().chars().count() + 1)
}

#[test]
fn a_container_call_refusal_is_located_in_the_file_that_wrote_it() {
    let events = "failure:\n  - \"proxy('./ok.md', 1)\"\n";
    for (files, file, owner) in placements(events) {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(OK.0), OK.1).unwrap();
        for (name, text) in &files {
            fs::write(dir.path().join(name), text).unwrap();
        }
        // As `claudine sequence` reports a refusal: located in the root
        // document's text unless the walk located it in its own file.
        let root = super::runtime_fixture::load_sequence_fixture(&dir.path().join(files[0].0).display().to_string()).unwrap();
        let error = graph(dir.path(), files[0].0).expect_err("refused").locate_sequence_refusal(&root, &Default::default(), false);
        let CompositionError::LifecycleCall(failure) = error.presented() else { panic!("{files:?}: {error:?}") };
        assert_eq!(failure.source_path.file_name().unwrap(), file, "{files:?}");
        assert_eq!(failure.property, format!("{owner}failure[0]"), "{files:?}");
        let text = &files.iter().find(|(name, _)| *name == file).unwrap().1;
        let operand = text.find("1)\"").unwrap();
        let (line, column) = position(text, operand);
        assert_eq!(reported(&error), (file.to_string(), Some(line), Some(column), Some(operand)), "{files:?}");
    }
}

/// A call written as a block scalar spanning lines keeps its caret on the
/// operand's own line in the file that wrote it.
#[test]
fn a_block_scalar_container_call_is_located_at_its_operand() {
    let events = "failure:\n  - |-\n    proxy(\n      './ok.md',\n      1)\n";
    let placements = placements(events);
    // A referenced group file and an inline group in the root.
    for (files, file, owner) in [placements[1].clone(), placements[4].clone()] {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join(OK.0), OK.1).unwrap();
        for (name, text) in &files {
            fs::write(dir.path().join(name), text).unwrap();
        }
        let root = super::runtime_fixture::load_sequence_fixture(&dir.path().join(files[0].0).display().to_string()).unwrap();
        let error = graph(dir.path(), files[0].0).expect_err("refused").locate_sequence_refusal(&root, &Default::default(), false);
        let text = &files.iter().find(|(name, _)| *name == file).unwrap().1;
        let operand = text.rfind("1)").unwrap();
        let (line, column) = position(text, operand);
        assert_eq!(reported(&error), (file.to_string(), Some(line), Some(column), Some(operand)), "{files:?}");
        let CompositionError::LifecycleCall(failure) = error.presented() else { unreachable!() };
        assert_eq!(failure.property, format!("{owner}failure[0]"));
    }
}

/// The root document's text never locates a call another file wrote, even
/// where that file writes the same property.
#[test]
fn a_call_in_another_file_is_not_located_in_the_root_text() {
    let root_text = "kind: sequence\nfailure:\n  - \"proxy('./ok.md', 1)\"\nsequence: [{name: leg, prompt: ./ok.md}]\n";
    let dir = TempDir::new().unwrap();
    let root_path = dir.path().join("seq.yaml");
    fs::write(&root_path, root_text).unwrap();
    let root = super::runtime_fixture::load_sequence_fixture(&root_path.display().to_string()).unwrap();
    let frontmatter = serde_json::json!({"failure": ["proxy('./ok.md', 1)"]});
    let error = crate::composition::lifecycle::parse_lifecycle_config(&frontmatter, &dir.path().join("g.yaml")).expect_err("refused");
    assert!(matches!(error, CompositionError::LifecycleCall(_)), "{error:?}");
    let located = error.locate_sequence_refusal(&root, &Default::default(), false);
    assert!(located.frontmatter_excerpt().is_none(), "{located:?}");
    let enriched = located.enrich_supplied_frontmatter_from_source(&root, &Default::default(), false);
    assert!(enriched.frontmatter_excerpt().is_none(), "{enriched:?}");
}

/// A container's `success` holding a `shell` call that reads `seq.index`,
/// which has no value when commands are approved.
const LATE_SHELL_READ: &str = "success:\n  - \"shell('echo ' + seq.index)\"\n";

/// A container's `failure` holding a `proxy` call with a surplus operand.
const SURPLUS_OPERAND: &str = "failure:\n  - \"proxy('./ok.md', 1)\"\n";

/// The placement `index` of `events` (`None`: the root sequence's own
/// events), checked as `claudine sequence` and its dry run check it: the
/// one lifecycle call failure the recovering walk records is reported in
/// the file that wrote it, at `marker` there.
fn assert_checked_at(events: &str, index: Option<usize>, marker: &str) {
    let (files, file) = match index {
        None => (vec![("seq.yaml", format!("kind: sequence\n{events}sequence: [{{name: leg, prompt: ./ok.md}}]\n"))], "seq.yaml"),
        Some(index) => {
            let (files, file, _) = placements(events).remove(index);
            (files, file)
        }
    };
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join(OK.0), OK.1).unwrap();
    for (name, text) in &files {
        fs::write(dir.path().join(name), text).unwrap();
    }
    let check = super::check_tree_tests::check(dir.path(), files[0].0);
    let failures: Vec<_> = check.root_failures.iter()
        .chain(check.tasks.iter().flat_map(|task| task.failures.iter()))
        .map(|failure| &failure.error)
        .filter(|error| matches!(error.presented(), CompositionError::LifecycleCall(_)))
        .collect();
    let [error] = failures.as_slice() else { panic!("{files:?}: one call failure: {failures:#?}") };
    let text = &files.iter().find(|(name, _)| *name == file).unwrap().1;
    let at = text.find(marker).unwrap();
    let (line, column) = position(text, at);
    assert_eq!(reported(error), (file.to_string(), Some(line), Some(column), Some(at)), "{files:?}");
}

macro_rules! checked_call_sites {
    ($($test:ident: $events:expr, $index:expr => $marker:expr;)*) => {$(
        #[test]
        fn $test() {
            assert_checked_at($events, $index, $marker);
        }
    )*};
}

checked_call_sites! {
    lifecycle_call_form_checked_root_events_late_read: LATE_SHELL_READ, None => "seq.index";
    lifecycle_call_form_checked_root_events_surplus: SURPLUS_OPERAND, None => "1)";
    lifecycle_call_form_checked_referenced_sequence_late_read: LATE_SHELL_READ, Some(0) => "seq.index";
    lifecycle_call_form_checked_referenced_sequence_surplus: SURPLUS_OPERAND, Some(0) => "1)";
    lifecycle_call_form_checked_referenced_group_late_read: LATE_SHELL_READ, Some(1) => "seq.index";
    lifecycle_call_form_checked_referenced_group_surplus: SURPLUS_OPERAND, Some(1) => "1)";
    lifecycle_call_form_checked_catalog_entry_late_read: LATE_SHELL_READ, Some(2) => "seq.index";
    lifecycle_call_form_checked_catalog_entry_surplus: SURPLUS_OPERAND, Some(2) => "1)";
    lifecycle_call_form_checked_inline_sequence_late_read: LATE_SHELL_READ, Some(3) => "seq.index";
    lifecycle_call_form_checked_inline_sequence_surplus: SURPLUS_OPERAND, Some(3) => "1)";
    lifecycle_call_form_checked_inline_group_late_read: LATE_SHELL_READ, Some(4) => "seq.index";
    lifecycle_call_form_checked_inline_group_surplus: SURPLUS_OPERAND, Some(4) => "1)";
    lifecycle_call_form_checked_leg_sequence_late_read: LATE_SHELL_READ, Some(5) => "seq.index";
    lifecycle_call_form_checked_leg_sequence_surplus: SURPLUS_OPERAND, Some(5) => "1)";
    lifecycle_call_form_checked_referenced_task_late_read: LATE_SHELL_READ, Some(6) => "seq.index";
    lifecycle_call_form_checked_referenced_task_surplus: SURPLUS_OPERAND, Some(6) => "1)";
    lifecycle_call_form_checked_markdown_sequence_late_read: LATE_SHELL_READ, Some(7) => "seq.index";
    lifecycle_call_form_checked_markdown_sequence_surplus: SURPLUS_OPERAND, Some(7) => "1)";
}
