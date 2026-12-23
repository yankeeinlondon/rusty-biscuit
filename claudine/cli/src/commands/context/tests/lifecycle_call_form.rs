//! Every example the side-effect report prints is a call an author can paste
//! into a Claudine `start` list: it decodes to its invocation, passes the
//! same parse and passive checks Claudine preparation runs, and binds the
//! overload its row describes. The `shell` row resolves to exact bytes under
//! byte approval. Nothing reported here runs.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex};

use claudine::composition::lifecycle::actions::{
    LifecycleAction, LifecycleActionKind, LifecycleNode, side_effect_signature,
};
use claudine::composition::lifecycle::{
    LifecycleConfig, LifecycleSignal, parse_lifecycle_config, reject_incompatible_calls,
    validate_no_err_in_no_error_events, validate_no_nested_spans_in_literals,
};
use darkmatter::effects::{effect_descriptors, engine_build_count};
use darkmatter::lifecycle::preflight::collect_lifecycle_shell_audit;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::shell_expansion::types::{
    ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest, ShellExpansionError,
};
use darkmatter::markdown::compose::{ComposeContext, ContextCaptureEvidence, ContextRequirements};
use darkmatter::markdown::schemas::DarkmatterSchemas;

use super::super::effects::{CapabilityRow, RowSafety, capability_rows};
use super::super::format::format_effect_example;

/// The verb a placeholder signature names: `ensure_file` for
/// `ensure_file(file, content)`.
fn verb_of(signature: &str) -> &str {
    signature.split_once('(').map_or(signature, |(verb, _)| verb)
}

fn shell_row() -> CapabilityRow {
    let rows: Vec<CapabilityRow> =
        capability_rows().into_iter().filter(|row| row.safety == RowSafety::ShellCommand).collect();
    let [row] = rows.as_slice() else { panic!("the report prints one shell row: {rows:?}") };
    *row
}

/// `row`'s example as the only item of a document's `start` list.
fn start_document(row: &CapabilityRow) -> String {
    let item = format_effect_example(row.invocation);
    assert!(!item.is_empty(), "`{}` prints no example", row.signature);
    format!("---\nstart:\n{item}\n---\nbody\n")
}

fn frontmatter_of(text: &str) -> serde_json::Value {
    let markdown = Markdown::from(text);
    serde_json::Value::Object(markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect())
}

/// The one action `lifecycle`'s `start` list holds.
fn only_start_action(lifecycle: &LifecycleConfig) -> &LifecycleAction {
    let [LifecycleNode::Action(action)] = lifecycle.stack(LifecycleSignal::Start) else {
        panic!("expected one action in `start`: {:?}", lifecycle.stack(LifecycleSignal::Start));
    };
    action
}

/// Parses `text` with Claudine's profile and runs the passive checks
/// Claudine preparation runs before any event; returns the parsed lifecycle.
fn admitted(text: &str, source: &Path, schema_dir: &Path) -> LifecycleConfig {
    let frontmatter = frontmatter_of(text);
    let lifecycle = parse_lifecycle_config(&frontmatter, source).unwrap_or_else(|error| panic!("{text}\n{error}"));
    let schema = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(schema_dir))
        .effective_for(&Markdown::from(text))
        .unwrap();
    validate_no_nested_spans_in_literals(&frontmatter, &lifecycle, source).unwrap_or_else(|error| panic!("{text}\n{error}"));
    validate_no_err_in_no_error_events(&frontmatter, &lifecycle, source).unwrap_or_else(|error| panic!("{text}\n{error}"));
    let warnings = reject_incompatible_calls(&frontmatter, &lifecycle, source, Some(text), schema.as_ref())
        .unwrap_or_else(|error| panic!("{text}\n{error}"));
    assert!(warnings.is_empty(), "{text}\n{warnings:?}");
    lifecycle
}

#[test]
fn lifecycle_call_form_every_row_prints_a_call_example() {
    let rows = capability_rows();

    let missing: Vec<&str> = rows.iter().filter(|row| row.invocation.is_none()).map(|row| row.signature).collect();
    assert!(missing.is_empty(), "rows without a call example: {missing:?}");
    for row in &rows {
        let invocation = row.invocation.unwrap();
        assert_eq!(verb_of(invocation), verb_of(row.signature), "`{invocation}` calls another verb than its row");
    }
    let signatures: Vec<&str> = rows.iter().map(|row| row.signature).collect();
    let mut expected: Vec<&str> = effect_descriptors().iter().map(|descriptor| descriptor.signature).collect();
    expected.push("shell(command)");
    assert_eq!(signatures, expected, "one row per descriptor, then the shell row");
}

#[test]
fn lifecycle_call_form_example_items_decode_to_their_invocation() {
    for row in capability_rows() {
        let invocation = row.invocation.expect("every row has an example");
        let item = format_effect_example(Some(invocation));

        let block = invocation.contains(": ") || invocation.contains(" #");
        let expected_item =
            if block { format!("- |-\n    {invocation}") } else { format!("- {invocation}") };
        assert_eq!(item, expected_item);
        assert_eq!(
            frontmatter_of(&start_document(&row))["start"],
            serde_json::json!([invocation]),
            "{item}"
        );
    }
    assert!(
        format_effect_example(Some("merge_frontmatter(\"d.md\", {\"owner\": \"ken\"})")).starts_with("- |-\n"),
        "an invocation with `: ` is a block scalar"
    );
}

#[test]
fn lifecycle_call_form_every_example_is_admitted_in_start_and_binds_its_row_overload() {
    let builds_before = engine_build_count();

    for row in capability_rows() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("doc.md");
        let text = start_document(&row);

        let lifecycle = admitted(&text, &source, dir.path());

        let action = only_start_action(&lifecycle);
        let call = action.call.as_deref().unwrap_or_else(|| panic!("`{text}` is not read as a call"));
        assert_eq!(call.verb, verb_of(row.signature));
        match (&action.kind, row.safety) {
            (LifecycleActionKind::Shell(_), RowSafety::ShellCommand) => {}
            (LifecycleActionKind::RuntimeSet(_), RowSafety::Effect(_)) if call.verb == "set" => {}
            (LifecycleActionKind::SideEffect(effect), RowSafety::Effect(_)) => {
                assert_eq!((effect.verb.as_str(), effect.args.len()), (call.verb.as_str(), call.operands.len()));
            }
            (kind, _) => panic!("`{}` built {kind:?}", row.signature),
        }
        if let RowSafety::Effect(_) = row.safety {
            let signature = side_effect_signature(&call.verb).expect("an effect verb");
            let bound: Vec<&str> = signature
                .overloads()
                .iter()
                .filter(|overload| overload.accepts_count(call.operands.len()))
                .map(|overload| overload.display())
                .collect();
            assert_eq!(bound, [row.signature], "`{}` binds another overload", row.invocation.unwrap());
        }

        let entries: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
        assert!(entries.is_empty(), "checking `{}` wrote {entries:?}", row.signature);
    }
    assert_eq!(engine_build_count(), builds_before, "admission constructs no effect engine");
}

#[test]
fn lifecycle_call_form_the_two_ensure_file_rows_bind_different_overloads() {
    let rows: Vec<CapabilityRow> =
        capability_rows().into_iter().filter(|row| verb_of(row.signature) == "ensure_file").collect();
    let signatures: Vec<&str> = rows.iter().map(|row| row.signature).collect();
    assert_eq!(signatures, ["ensure_file(file)", "ensure_file(file, content)"]);

    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("doc.md");
    let operand_counts: Vec<usize> = rows
        .iter()
        .map(|row| only_start_action(&admitted(&start_document(row), &source, dir.path())).call.as_ref().unwrap().operands.len())
        .collect();
    assert_eq!(operand_counts, [1, 2]);
    assert!(!dir.path().join("new.txt").exists(), "no example ran");
}

/// A launch context inside package area `area` of a monorepo at `root`,
/// built from supplied evidence: nothing is discovered on disk.
fn context_in_area(root: &Path, area: &str) -> ComposeContext {
    let launch = root.join(area).join("cli");
    let package = sniff::filesystem::repo::Package {
        path: launch.clone(),
        relative: format!("{area}/cli"),
        package_area: area.to_string(),
        name: format!("{area}-cli"),
        ..Default::default()
    };
    let repo = sniff::filesystem::repo::RepoInfo {
        is_monorepo: true,
        root: root.to_path_buf(),
        packages: Some(vec![package]),
        ..Default::default()
    };
    let evidence = ContextCaptureEvidence::new(HashMap::new())
        .with_invocation_cwd(Some(launch.clone()))
        .with_repository(Some(root.to_path_buf()), Some(repo));
    ComposeContext::capture_with_evidence(
        &launch,
        &ContextRequirements::for_content("{{ ctx.current_package_area }}"),
        &evidence,
    )
}

/// Approves every request and keeps it.
#[derive(Default)]
struct RecordingApproval {
    requests: Mutex<Vec<ShellApprovalRequest>>,
}

impl ShellApprovalHandler for RecordingApproval {
    fn approve(&self, request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
        self.requests.lock().unwrap().push(request);
        Ok(ShellApprovalDecision::AllowOnce)
    }
}

#[test]
fn lifecycle_call_form_the_shell_example_is_approved_as_its_exact_bytes() {
    let row = shell_row();
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("doc.md");
    let text = start_document(&row);
    let context = context_in_area(dir.path(), "claudine");
    assert_eq!(context.get("current_package_area"), Some(&serde_json::json!("claudine")));

    let mut lifecycle = admitted(&text, &source, dir.path());
    claudine::composition::preflight::resolve_lifecycle_shell_commands(
        &mut lifecycle,
        &frontmatter_of(&text),
        &context,
        &source,
        &biscuit_file::FileResolutionContext::new(dir.path()),
        None,
        claudine::composition::lifecycle::bindings::EnclosingLoop::Outside,
        None,
    )
    .expect("the command resolves at approval");

    let audit = collect_lifecycle_shell_audit(&lifecycle, &[LifecycleSignal::Start], &source);
    assert_eq!(audit.exact_calls, [("echo claudine".to_string(), "start[0]".to_string())]);
    assert!(audit.commands.is_empty() && audit.candidates.is_empty(), "a call has no shape to approve: {audit:?}");

    let handler = Arc::new(RecordingApproval::default());
    let options = claudine::harness::ShellApprovalOptions {
        approval_handler: Some(handler.clone()),
        ..Default::default()
    };
    let approved = claudine::composition::resolve_lifecycle_shell_approvals(
        &lifecycle,
        &source,
        &[LifecycleSignal::Start],
        &options,
    )
    .expect("the fake approval allows the bytes");

    let requests = handler.requests.lock().unwrap();
    let asked: Vec<(&str, bool)> =
        requests.iter().map(|request| (request.normalized_exact.as_str(), request.template.is_some())).collect();
    assert_eq!(asked, [("echo claudine", false)], "approval sees only the exact bytes");
    assert!(approved.approved_commands.contains_exact("echo claudine"));
    assert_eq!(approved.approved_commands.templates().count(), 0);
    let entries: Vec<_> = std::fs::read_dir(dir.path()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert!(entries.is_empty(), "nothing ran: {entries:?}");
}
