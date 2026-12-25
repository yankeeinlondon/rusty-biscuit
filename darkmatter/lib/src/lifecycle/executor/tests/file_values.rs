//! Files bound to the live state reach lifecycle actions: a whole-value copy
//! keeps its file, a file operand addresses it under the same boundary
//! checks, and a write to the active document mirrors the value with its
//! file while any other write replaces the binding.

use super::*;
use crate::markdown::compose::{FileValue, FileValueMode};

/// The workspace's `prompts/doc.md` state with `spec` spelled `shadow.md`,
/// the file an ordinary lookup from the document selects, but bound to
/// `bound`.
fn state_binding_spec(workspace: &Workspace, bound: &Path) -> SharedFrontmatter {
    std::fs::write(workspace.ws.join("prompts/shadow.md"), DOC_TEXT).unwrap();
    let context = &workspace.fixture.files;
    let target = FileReference::new(&bound.to_string_lossy()).unwrap().plan_local_target(context).unwrap();
    let file = FileValue::new(target, context.clone(), vec![ValuePathSegment::Key("spec".into())], None, FileValueMode::Eager);
    let mut fm: SharedFrontmatter = json!({ "count": 1 }).as_object().cloned().unwrap().into();
    fm.insert_evaluated("spec".into(), EvaluatedValue::file("shadow.md", file));
    fm
}

/// Runs `document`'s `success` stack over `fm` and returns the outcome with
/// the live state it left.
fn run_over(workspace: &Workspace, fm: &SharedFrontmatter, document: Value) -> (LifecycleEventOutcome, SharedFrontmatter) {
    let config = parse(document);
    let live = Mutex::new(fm.clone());
    let inputs = StackInputs {
        source_path: &workspace.doc,
        live_frontmatter: Some(&live),
        ..workspace.fixture.inputs(LifecycleSignal::Success, fm)
    };
    let outcome = StackExecutor::with_services(inputs, &workspace.fixture.effects, &NoCodes).execute_event(&config);
    (outcome, live.into_inner().unwrap())
}

fn bound_path(state: &SharedFrontmatter, path: &[ValuePathSegment]) -> Option<PathBuf> {
    state.bindings().get(path).map(|file| file.path().to_path_buf())
}

fn key(name: &str) -> ValuePathSegment {
    ValuePathSegment::Key(name.to_string())
}

#[test]
fn file_value_bound_operand_writes_the_selected_file_not_its_spelling() {
    let workspace = Workspace::new();
    let real = workspace.ws.join("real.md");
    std::fs::write(&real, DOC_TEXT).unwrap();
    let fm = state_binding_spec(&workspace, &real);

    let (outcome, _) = run_over(&workspace, &fm, json!({ "success": [{ "set_frontmatter": ["{{ spec }}", "count", 5] }] }));

    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert!(std::fs::read_to_string(&real).unwrap().contains("count: 5"));
    assert_eq!(std::fs::read_to_string(workspace.ws.join("prompts/shadow.md")).unwrap(), DOC_TEXT);
}

#[test]
fn file_value_bound_operand_outside_the_mutation_root_is_refused_before_writing() {
    let workspace = Workspace::new();
    let outside = workspace.outside.join("x.md");
    std::fs::write(&outside, DOC_TEXT).unwrap();
    let fm = state_binding_spec(&workspace, &outside);

    let (outcome, _) = run_over(&workspace, &fm, json!({ "success": [{ "set_frontmatter": ["{{ spec }}", "count", 5] }] }));

    assert!(action_message(&outcome).contains("outside the mutation root"), "{}", action_message(&outcome));
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), DOC_TEXT);
    assert_eq!(std::fs::read_to_string(workspace.ws.join("prompts/shadow.md")).unwrap(), DOC_TEXT);
}

#[test]
fn file_value_set_copy_keeps_the_file_and_new_or_plain_text_does_not() {
    let workspace = Workspace::new();
    let real = workspace.ws.join("real.md");
    let fm = state_binding_spec(&workspace, &real);

    let (outcome, live) = run_over(
        &workspace,
        &fm,
        json!({ "success": [
            { "set": { "copy": "{{ spec }}", "nested": { "list": ["{{ spec }}"] }, "mixed": "{{ spec }}!", "plain": "shadow.md" } },
            { "set": { "spec": "shadow.md" } },
        ] }),
    );

    assert_eq!(outcome, LifecycleEventOutcome::default());
    assert_eq!(bound_path(&live, &[key("copy")]), Some(real.clone()));
    assert_eq!(bound_path(&live, &[key("nested"), key("list"), ValuePathSegment::Index(0)]), Some(real));
    assert_eq!(bound_path(&live, &[key("mixed")]), None);
    assert_eq!(bound_path(&live, &[key("plain")]), None);
    assert_eq!(bound_path(&live, &[key("spec")]), None, "an equal-text write replaces the file");
    assert_eq!(live.get("spec"), Some(&json!("shadow.md")));
}

#[test]
fn file_value_active_document_writes_mirror_the_value_with_its_file() {
    let workspace = Workspace::new();
    let real = workspace.ws.join("real.md");
    std::fs::write(&real, DOC_TEXT).unwrap();
    let fm = state_binding_spec(&workspace, &real);

    let (outcome, live) = run_over(
        &workspace,
        &fm,
        json!({ "success": [
            { "set_frontmatter": ["doc.md", "copy", "{{ spec }}"] },
            { "append_frontmatter": ["doc.md", "list", "{{ spec }}"] },
            { "prepend_frontmatter": ["doc.md", "list", "first"] },
        ] }),
    );

    assert_eq!(outcome, LifecycleEventOutcome::default());
    // Disk holds the reference the document reads back to the same file.
    let text = std::fs::read_to_string(&workspace.doc).unwrap();
    assert!(text.contains("copy: real.md"), "{text}");
    // The live state holds the value as read, with its file at its index.
    assert_eq!(live.get("copy"), Some(&json!("shadow.md")));
    assert_eq!(bound_path(&live, &[key("copy")]), Some(real.clone()));
    assert_eq!(live.get("list"), Some(&json!(["first", "shadow.md"])));
    assert_eq!(bound_path(&live, &[key("list"), ValuePathSegment::Index(1)]), Some(real));
    assert_eq!(bound_path(&live, &[key("list"), ValuePathSegment::Index(0)]), None);

    let (_, live) = run_over(&workspace, &live, json!({ "success": [{ "delete_frontmatter": ["doc.md", "copy"] }] }));
    assert_eq!(live.get("copy"), None);
    assert_eq!(bound_path(&live, &[key("copy")]), None);
}
