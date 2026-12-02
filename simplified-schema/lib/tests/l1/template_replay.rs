//! `PendingSchema::replay` of a template whose returned definitions read
//! files: the replay makes exactly the reads the recorded resolution's host
//! admitted, from the files it selected and the texts recorded then, so the
//! editor's compatibility projection (`with_legacy_sharing`) presents the
//! same resolution. A `with_reads_retained` scope keeps selections the same
//! way for two static passes of one operation.
//!
//! Boundary: the crate's public API, in-process. Each test builds its
//! fixtures in a temporary directory, resolves a template with
//! `resolve_recording` through a stub host that admits every read, changes
//! the disk, and replays.
#![cfg(feature = "file")]

use std::path::Path;
use std::rc::Rc;

use biscuit_file::FileResolutionContext;
use serde_json::{Value, json};
use simplified_schema::embedded::ShippedSources;
use simplified_schema::resolve::presentation::with_legacy_sharing;
use simplified_schema::resolve::{ResolvedSchema, resolve_yaml_schema};
use simplified_schema::slots::{
    PendingSchema, SchemaRead, SchemaReadOutcome, SlotAdmissionError, SlotFailure, SlotHost, SlotRequest, SlotRunRequest,
    SlotValues, TemplateReads,
};
use simplified_schema::{SchemaError, Slot};

/// Admits every read a returned definition asks for.
struct AdmitAll;

impl TemplateReads for AdmitAll {
    fn admit(&self, _: &Slot, _: &SchemaRead<'_>) -> Result<(), SlotAdmissionError> {
        Ok(())
    }

    fn observe(&self, _: &Slot, _: &SchemaReadOutcome<'_>) {}
}

/// Answers each slot by its expression.
struct Host(Vec<(&'static str, &'static str)>);

impl SlotHost for Host {
    fn admit(&self, _: &Slot) -> Result<(), SlotAdmissionError> {
        Ok(())
    }

    fn resolve(&self, request: &SlotRequest<'_>) -> Result<Value, SlotFailure> {
        let (_, value) = self.0.iter().find(|(slot, _)| *slot == request.slot.expression).expect("an answer");
        Ok(json!(value))
    }

    fn template_reads(&self) -> Rc<dyn TemplateReads> {
        Rc::new(AdmitAll)
    }
}

fn write(dir: &Path, name: &str, text: &str) {
    std::fs::write(dir.join(name), text).expect("write fixture");
}

fn pending(dir: &Path, schema: &str) -> PendingSchema {
    let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(schema).expect("test YAML parses");
    match resolve_yaml_schema(&yaml, dir, &FileResolutionContext::new(dir), ShippedSources::NONE) {
        Err(SchemaError::UnresolvedSlots(unresolved)) => unresolved.pending.expect("a pending schema"),
        other => panic!("expected a template, got {other:?}"),
    }
}

fn record(dir: &Path, pending: &PendingSchema, host: &Host) -> (ResolvedSchema, SlotValues) {
    pending
        .resolve_recording(host, &SlotRunRequest { context: FileResolutionContext::new(dir) })
        .expect("the template resolves")
}

fn property<'a>(resolved: &'a ResolvedSchema, name: &str) -> &'a Value {
    &resolved.json_schema["properties"][name]
}

const TYPES: &str = "kind: schema\ntypes:\n  box:\n    width: number\n  Status: enum(on, off)\n";

#[test]
fn a_replay_presents_a_returned_import_inline_from_the_recorded_text() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", TYPES);
    let pending = pending(dir.path(), "solo: \"{{ t }}\"\n");
    let (resolved, values) = record(dir.path(), &pending, &Host(vec![("t", "box@./types.yaml")]));
    assert!(property(&resolved, "solo").to_string().contains("#/$defs/box"), "{}", resolved.json_schema);

    // Later edits on disk never reach the replay: it serves what the
    // recorded resolution read.
    write(dir.path(), "types.yaml", "kind: schema\ntypes:\n  box:\n    height: string\n");
    let projected = with_legacy_sharing(|| pending.replay(&values)).expect("the replay uses the recorded read");

    let solo = property(&projected, "solo").to_string();
    assert!(projected.json_schema.get("$defs").is_none(), "the single use is inline: {}", projected.json_schema);
    assert!(solo.contains("width"), "the recorded text: {solo}");
    assert!(!solo.contains("height"), "never the edited file: {solo}");
}

#[cfg(feature = "work-counters")]
#[test]
fn a_replay_opens_no_file_a_returned_definition_names() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", TYPES);
    let pending = pending(dir.path(), "solo: \"{{ t }}\"\n");
    let (_, values) = record(dir.path(), &pending, &Host(vec![("t", "box@./types.yaml")]));
    std::fs::remove_file(dir.path().join("types.yaml")).expect("remove the import");

    let (projected, observed) =
        simplified_schema::resolve::observed::collect(|| with_legacy_sharing(|| pending.replay(&values)));

    let projected = projected.expect("the recorded text is served although the file is gone");
    assert!(!property(&projected, "solo").to_string().contains("$ref"), "{}", projected.json_schema);
    assert!(observed.opened.is_empty(), "nothing opened: {:?}", observed.opened);
}

#[test]
fn a_returned_scalar_import_leaves_a_direct_import_inline() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", TYPES);
    let pending = pending(dir.path(), "status: \"{{ s }}\"\nsolo: box@./types.yaml\n");
    let (resolved, values) = record(dir.path(), &pending, &Host(vec![("s", "Status@./types.yaml")]));
    assert!(resolved.json_schema.to_string().contains("\"on\""), "{}", resolved.json_schema);

    let projected = with_legacy_sharing(|| pending.replay(&values)).expect("the scalar import replays");

    assert!(projected.json_schema.to_string().contains("\"on\""), "{}", projected.json_schema);
    assert!(!property(&projected, "solo").to_string().contains("$ref"), "{}", projected.json_schema);
}

#[test]
fn values_recorded_by_no_resolution_refuse_every_returned_read() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", TYPES);
    let pending = pending(dir.path(), "solo: \"{{ t }}\"\n");
    let mut values = SlotValues::default();
    values.insert(&pending.slots()[0], json!("box@./types.yaml"));

    let replayed = pending.replay(&values);

    assert!(matches!(replayed, Err(SchemaError::SlotReadRefused { .. })), "{replayed:?}");
}

#[test]
fn a_replay_refuses_a_read_the_recorded_resolution_never_made() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", TYPES);
    write(dir.path(), "other.yaml", TYPES);
    let pending = pending(dir.path(), "solo: \"{{ t }}\"\n");
    let (_, recorded) = record(dir.path(), &pending, &Host(vec![("t", "box@./types.yaml")]));
    // The recorded reads with a value that names another file.
    let (_, elsewhere) = record(dir.path(), &pending, &Host(vec![("t", "box@./other.yaml")]));
    assert_ne!(recorded, elsewhere);
    let mut swapped = recorded.clone();
    swapped.insert(&pending.slots()[0], json!("box@./other.yaml"));

    let replayed = pending.replay(&swapped);

    assert!(matches!(replayed, Err(SchemaError::SlotReadRefused { .. })), "{replayed:?}");
}

// The file a reference selects is part of what a retaining scope and a
// replay keep: the same reference selects the same file again, whatever the
// disk holds by then, and its recorded text is served.

const WIDTH: &str = "kind: schema\ntypes:\n  box:\n    width: number\n";
const HEIGHT: &str = "kind: schema\ntypes:\n  box:\n    height: string\n";

fn resolve_static(dir: &Path, schema: &str) -> Result<ResolvedSchema, SchemaError> {
    let yaml: serde_yaml_ng::Value = serde_yaml_ng::from_str(schema).expect("test YAML parses");
    resolve_yaml_schema(&yaml, dir, &FileResolutionContext::new(dir), ShippedSources::NONE)
}

fn describes(resolved: &ResolvedSchema, field: &str) -> bool {
    resolved.json_schema.to_string().contains(field)
}

/// `dir/nested/types.yaml` declaring `box` with `width`, the only match of
/// `%types.yaml` from `dir`.
fn nested_types(dir: &Path) {
    std::fs::create_dir(dir.join("nested")).expect("nested folder");
    write(&dir.join("nested"), "types.yaml", WIDTH);
}

#[test]
fn a_retaining_scope_selects_a_recursive_reference_once() {
    let dir = tempfile::tempdir().expect("tempdir");
    nested_types(dir.path());
    let schema = "solo: box@%types.yaml\n";

    let (first, second) = simplified_schema::resolve::buffers::with_reads_retained(|| {
        let first = resolve_static(dir.path(), schema).expect("the nested file resolves");
        // A closer match appears between the two passes of one operation.
        write(dir.path(), "types.yaml", HEIGHT);
        let second = with_legacy_sharing(|| resolve_static(dir.path(), schema)).expect("the same file resolves");
        (first, second)
    });

    assert!(describes(&first, "width"), "{}", first.json_schema);
    assert!(describes(&second, "width") && !describes(&second, "height"), "{}", second.json_schema);
    // The next operation selects afresh and finds the closer match.
    let fresh = resolve_static(dir.path(), schema).expect("the closer file resolves");
    assert!(describes(&fresh, "height"), "{}", fresh.json_schema);
}

#[test]
fn a_retaining_scope_keeps_a_selected_file_that_is_removed() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", WIDTH);
    let schema = "solo: box@./types.yaml\n";

    let second = simplified_schema::resolve::buffers::with_reads_retained(|| {
        resolve_static(dir.path(), schema).expect("the file resolves");
        std::fs::remove_file(dir.path().join("types.yaml")).expect("remove the file");
        std::fs::create_dir(dir.path().join("types.yaml")).expect("a folder in its place");
        resolve_static(dir.path(), schema)
    });

    let second = second.expect("the selected file's retained text");
    assert!(describes(&second, "width"), "{}", second.json_schema);
    // Outside the scope the folder is what the disk holds.
    assert!(resolve_static(dir.path(), schema).is_err());
}

#[test]
fn a_fresh_operation_reads_an_edited_or_removed_selected_file() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", WIDTH);
    let schema = "solo: box@./types.yaml\n";
    let first = simplified_schema::resolve::buffers::with_reads_retained(|| resolve_static(dir.path(), schema));
    assert!(describes(&first.expect("resolves"), "width"));

    write(dir.path(), "types.yaml", HEIGHT);
    let edited = simplified_schema::resolve::buffers::with_reads_retained(|| resolve_static(dir.path(), schema));
    assert!(describes(&edited.expect("resolves"), "height"));

    std::fs::remove_file(dir.path().join("types.yaml")).expect("remove the file");
    let removed = simplified_schema::resolve::buffers::with_reads_retained(|| resolve_static(dir.path(), schema));
    assert!(matches!(removed, Err(SchemaError::NoMatch { .. })), "{removed:?}");
}

#[test]
fn a_same_named_file_the_reference_cannot_reach_changes_no_selection() {
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::create_dir(dir.path().join("schemas")).expect("schemas folder");
    write(&dir.path().join("schemas"), "types.yaml", WIDTH);
    let schema = "solo: box@./types.yaml\n";
    let base = dir.path().join("schemas");

    let second = simplified_schema::resolve::buffers::with_reads_retained(|| {
        resolve_static(&base, schema).expect("resolves");
        // A sibling folder: never a candidate of `./types.yaml` from `schemas`.
        std::fs::create_dir(dir.path().join("other")).expect("other folder");
        write(&dir.path().join("other"), "types.yaml", HEIGHT);
        resolve_static(&base, schema)
    });

    assert!(describes(&second.expect("resolves"), "width"));
    assert!(describes(&resolve_static(&base, schema).expect("resolves"), "width"));
}

#[test]
fn a_replay_serves_the_recursive_match_it_recorded_after_a_closer_one_appears() {
    let dir = tempfile::tempdir().expect("tempdir");
    nested_types(dir.path());
    let pending = pending(dir.path(), "solo: \"{{ t }}\"\n");
    let (resolved, values) = record(dir.path(), &pending, &Host(vec![("t", "box@%types.yaml")]));
    assert!(describes(&resolved, "width"), "{}", resolved.json_schema);

    write(dir.path(), "types.yaml", HEIGHT);
    let projected = with_legacy_sharing(|| pending.replay(&values)).expect("the recorded selection replays");

    let solo = property(&projected, "solo").to_string();
    assert!(solo.contains("width") && !solo.contains("height"), "{solo}");
}

#[test]
fn a_replay_serves_the_recursive_match_it_recorded_after_its_removal() {
    let dir = tempfile::tempdir().expect("tempdir");
    nested_types(dir.path());
    let pending = pending(dir.path(), "solo: \"{{ t }}\"\n");
    let (_, values) = record(dir.path(), &pending, &Host(vec![("t", "box@%types.yaml")]));

    std::fs::remove_file(dir.path().join("nested").join("types.yaml")).expect("remove the match");
    let projected = with_legacy_sharing(|| pending.replay(&values)).expect("the recorded selection replays");

    assert!(property(&projected, "solo").to_string().contains("width"), "{}", projected.json_schema);
}

#[test]
fn a_replay_serves_an_explicit_file_replaced_by_a_folder() {
    let dir = tempfile::tempdir().expect("tempdir");
    write(dir.path(), "types.yaml", WIDTH);
    let pending = pending(dir.path(), "solo: \"{{ t }}\"\n");
    let (_, values) = record(dir.path(), &pending, &Host(vec![("t", "box@./types.yaml")]));

    std::fs::remove_file(dir.path().join("types.yaml")).expect("remove the file");
    std::fs::create_dir(dir.path().join("types.yaml")).expect("a folder in its place");
    let projected = with_legacy_sharing(|| pending.replay(&values)).expect("the recorded selection replays");

    assert!(property(&projected, "solo").to_string().contains("width"), "{}", projected.json_schema);
}

#[test]
fn a_replay_refuses_a_recursive_reference_the_recorded_resolution_never_selected() {
    let dir = tempfile::tempdir().expect("tempdir");
    nested_types(dir.path());
    write(&dir.path().join("nested"), "more.yaml", WIDTH);
    let pending = pending(dir.path(), "solo: \"{{ t }}\"\n");
    let (_, recorded) = record(dir.path(), &pending, &Host(vec![("t", "box@%types.yaml")]));
    let mut swapped = recorded.clone();
    swapped.insert(&pending.slots()[0], json!("box@%more.yaml"));

    let replayed = pending.replay(&swapped);

    assert!(matches!(replayed, Err(SchemaError::SlotReadRefused { .. })), "{replayed:?}");
}

/// A creation armed by [`create_at_first_open`].
static CREATE: std::sync::Mutex<Option<(std::path::PathBuf, std::path::PathBuf, String)>> = std::sync::Mutex::new(None);

/// Writes `text` to `created` the moment `opened` is first opened, between
/// that open and its read: a closer match appearing after the first
/// selection of one operation. Nextest runs each test in its own process,
/// so the process-wide observer serves this test alone.
pub(crate) fn create_at_first_open(opened: &Path, created: &Path, text: &str) {
    fn on_open(path: &Path) {
        let mut armed = CREATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        let key = simplified_schema::resolve::buffers::SourceBuffers::key(path);
        if armed.as_ref().is_some_and(|(opened, _, _)| *opened == key) {
            let (_, created, text) = armed.take().expect("armed");
            std::fs::write(created, text).expect("create the closer match");
        }
    }
    simplified_schema::resolve::buffers::observe_opens(on_open);
    *CREATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) =
        Some((simplified_schema::resolve::buffers::SourceBuffers::key(opened), created.to_path_buf(), text.to_string()));
}

/// Whether the armed creation has happened.
pub(crate) fn created() -> bool {
    CREATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).is_none()
}

/// Answers `os_list` and admits no template read: the template's only file
/// read is its static import.
struct OsList;

impl SlotHost for OsList {
    fn admit(&self, _: &Slot) -> Result<(), SlotAdmissionError> {
        Ok(())
    }

    fn resolve(&self, _: &SlotRequest<'_>) -> Result<Value, SlotFailure> {
        Ok(json!(["macOS", "Linux"]))
    }

    fn template_reads(&self) -> Rc<dyn TemplateReads> {
        Rc::new(simplified_schema::slots::RefuseTemplateReads)
    }
}

/// R3-F1.12: `SimplifiedSchema::resolve_slots` rebuilds a template layer
/// with the file each of its static references selected at the first build,
/// so a closer recursive match created since never reaches the resolved
/// schema.
#[test]
fn a_template_rebuild_keeps_the_recursive_match_its_first_build_selected() {
    use simplified_schema::{SchemaSource, SimplifiedSchema};

    let dir = tempfile::tempdir().expect("tempdir");
    let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical root");
    nested_types(&root);
    write(&root, "doc.yaml", "$schema:\n  solo: box@%types.yaml\n  os: enum(none, {{ os_list }})\n");
    let template = SimplifiedSchema::try_from_yaml(SchemaSource::from(root.join("doc.yaml")).bound(FileResolutionContext::new(&root)))
        .expect("a template is admitted");
    assert!(!template.is_resolved());

    write(&root, "types.yaml", HEIGHT);
    let resolved = template.resolve_slots(&OsList).expect("the template resolves");

    let lowered = resolved.to_json_schema().expect("the resolved schema lowers").to_string();
    assert!(lowered.contains("width") && !lowered.contains("height"), "{lowered}");
    // A fresh build selects afresh and finds the closer match.
    let fresh = SimplifiedSchema::try_from_yaml(SchemaSource::from(root.join("doc.yaml")).bound(FileResolutionContext::new(&root)))
        .expect("a template is admitted")
        .resolve_slots(&OsList)
        .expect("the template resolves");
    assert!(fresh.to_json_schema().expect("lowers").to_string().contains("height"));
}

use simplified_schema::resolve::buffers::{ReadSources, Selections, SourceBuffers, recording_with_selections};

/// Records a resolution of `box@%types.yaml` from `dir`, creates a closer
/// match, and resolves again under a snapshot of the recorded texts and
/// selections: the replay a host runs later (R4-F1.5).
fn replay_after_closer_match(dir: &Path, record: impl FnOnce() -> (Result<ResolvedSchema, SchemaError>, ReadSources, Selections)) -> ResolvedSchema {
    let (first, texts, selections) = record();
    assert!(describes(&first.expect("the nested file resolves"), "width"));
    assert!(!selections.is_empty(), "the recording holds the selection it served");

    write(dir, "types.yaml", HEIGHT);
    let mut snapshot = SourceBuffers::default();
    for (path, text) in texts {
        snapshot.insert(&path, text);
    }
    snapshot.insert_selections(&selections);
    simplified_schema::resolve::buffers::with(&snapshot, || resolve_static(dir, "solo: box@%types.yaml\n"))
        .expect("the recorded selection replays")
}

/// R4-F1.5, cold: a recording that makes the selection itself keeps it.
#[test]
fn a_cold_recording_replays_the_file_it_selected() {
    let dir = tempfile::tempdir().expect("tempdir");
    nested_types(dir.path());

    let replayed = replay_after_closer_match(dir.path(), || {
        recording_with_selections(|| resolve_static(dir.path(), "solo: box@%types.yaml\n"))
    });

    assert!(describes(&replayed, "width") && !describes(&replayed, "height"), "{}", replayed.json_schema);
}

/// R4-F1.5, warm: a recording inside a retaining scope whose earlier
/// resolution already selected the file is served that selection without a
/// probe, and keeps it as it keeps the served text.
#[test]
fn a_warm_recording_replays_the_selection_its_scope_served() {
    let dir = tempfile::tempdir().expect("tempdir");
    nested_types(dir.path());

    let replayed = replay_after_closer_match(dir.path(), || {
        simplified_schema::resolve::buffers::with_reads_retained(|| {
            resolve_static(dir.path(), "solo: box@%types.yaml\n").expect("the first pass selects the nested file");
            recording_with_selections(|| resolve_static(dir.path(), "solo: box@%types.yaml\n"))
        })
    });

    assert!(describes(&replayed, "width") && !describes(&replayed, "height"), "{}", replayed.json_schema);
}
