//! One editor generation is prepared from one read of each schema source.
//!
//! DMLS prepares two views of a schema: the ordinary one that diagnostics
//! and completion read, and the compatibility projection hover reads
//! (`simplified_schema::resolve::presentation::with_legacy_sharing`). Each
//! test here saves a new version of a schema source the moment it is opened
//! a second time (`save_at_open`), as an author's save between two reads
//! would. Both views must still describe the version the first read saw,
//! and a later invalidation must advance both together. The tests of a
//! recursive (`%`) import instead create a closer match the moment the
//! selected file is first opened (`create_at_open`): both views must keep
//! the file the first selection chose.

use crate::common;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use common::{LspFixture, LspWorkspace};
use serde_json::{Value, json};
use simplified_schema::resolve::buffers::{SourceBuffers, observe_opens};

use crate::union_item_editor::{Document, hover, initialize_params, open_text, request};

/// A save armed by [`save_at_open`] or [`create_at_open`]: `path` is
/// written when the file at `key` is opened for the armed time.
struct Save {
    key: PathBuf,
    path: PathBuf,
    opens_left: usize,
    text: String,
}

static SAVE: Mutex<Option<Save>> = Mutex::new(None);

/// Writes `text` over `path` when it is opened for the `nth` time from now,
/// between that open and its read, so the read that triggered it sees the
/// new text. Nextest runs each test in its own process, so the process-wide
/// observer serves this test alone.
pub(crate) fn save_at_open(path: &Path, nth: usize, text: &str) {
    create_at_open(path, nth, path, text);
}

/// Writes `text` to `created` when `opened` is opened for the `nth` time
/// from now: a file appearing between two selections of one reference.
pub(crate) fn create_at_open(opened: &Path, nth: usize, created: &Path, text: &str) {
    observe_opens(on_open);
    *SAVE.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = Some(Save {
        key: SourceBuffers::key(opened),
        path: created.to_path_buf(),
        opens_left: nth,
        text: text.to_string(),
    });
}

/// Whether the armed save has not happened yet; disarms it.
pub(crate) fn disarm() -> bool {
    SAVE.lock().unwrap_or_else(std::sync::PoisonError::into_inner).take().is_some()
}

fn on_open(path: &Path) {
    let mut armed = SAVE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let Some(save) = armed.as_mut() else { return };
    if SourceBuffers::key(path) != save.key {
        return;
    }
    save.opens_left -= 1;
    if save.opens_left == 0 {
        let save = armed.take().expect("armed");
        std::fs::write(&save.path, save.text).expect("save between reads");
    }
}

/// The editor's watched-file capability, so a saved schema source is
/// noticed through `workspace/didChangeWatchedFiles`.
pub(crate) fn watching_session(workspace: &LspWorkspace) -> LspFixture<'_> {
    let mut params = initialize_params(workspace.path());
    params["capabilities"]["workspace"] = json!({ "didChangeWatchedFiles": { "dynamicRegistration": true } });
    let mut fixture = LspFixture::start(workspace);
    fixture.initialize(params);
    fixture
}

pub(crate) fn changed(fixture: &mut LspFixture<'_>, path: &Path) {
    let uri = url::Url::from_file_path(path).unwrap().to_string();
    fixture.notify("workspace/didChangeWatchedFiles", json!({ "changes": [{ "uri": uri, "type": 2 }] }));
}

pub(crate) fn instance_paths(diagnostics: &[Value]) -> Vec<&str> {
    diagnostics.iter().filter_map(|diagnostic| diagnostic["data"]["instance_path"].as_str()).collect()
}

/// A named object used at one authored site: ordinary preparation stores
/// it, and hover presents it inline through the compatibility projection.
pub(crate) const BOX_TYPES: &str = "kind: schema\ntypes:\n  box: \"{ width: number -> The box width, depth: number }\"\n";
/// [`BOX_TYPES`] after a save: `width` is now a Boolean, described anew.
pub(crate) const BOX_SAVED: &str = "kind: schema\ntypes:\n  box: \"{ width: boolean -> The saved width, depth: number }\"\n";

pub(crate) const NUMBER_HOVER: &str = "**`width`**\n\nType: **number**\n\n\n\nThe box width";
pub(crate) const SAVED_HOVER: &str = "**`width`**\n\nType: **boolean**\n\n\n\nThe saved width";

/// Both views of a version, asserted together: `width: 1` is valid only
/// under the first.
///
/// Hover at `solo:` shows the single use inline, as only the compatibility
/// projection presents it, so the `width` hover is that view's.
pub(crate) fn assert_views(fixture: &mut LspFixture<'_>, document: &Document, diagnostics: &[Value], first: bool) {
    let at = document.text.rfind("\nsolo:").expect("the data key") + 1;
    let solo = request(fixture, "textDocument/hover", document, at)["contents"]["value"].as_str().unwrap_or_default().to_string();
    assert!(solo.starts_with("**`solo`**\n\nType: **object**"), "hover reads the compatibility projection: {solo}");
    let width = hover(fixture, document, "width:");
    if first {
        assert!(diagnostics.is_empty(), "the first version accepts the number: {diagnostics:#?}");
        assert_eq!(width, NUMBER_HOVER, "hover describes the version diagnostics judged");
    } else {
        assert!(instance_paths(diagnostics).iter().any(|path| path.ends_with("/width")), "{diagnostics:#?}");
        assert_eq!(width, SAVED_HOVER, "hover describes the version diagnostics judged");
    }
}

/// R1-F3.1: a Markdown document importing a disk-backed type. The import is
/// opened once for both views, so a save at a second open never reaches
/// either; the save's notification then advances both.
#[test]
fn markdown_assembly_reads_an_import_once_for_both_views() {
    let workspace = LspWorkspace::new();
    let types = workspace.path().join("types.yaml");
    std::fs::write(&types, BOX_TYPES).unwrap();
    let mut fixture = watching_session(&workspace);

    let before = simplified_schema::work_counters::source_opens(&types);
    save_at_open(&types, 2, BOX_SAVED);
    let text = "---\n$schema:\n  solo: \"box@./types.yaml\"\nsolo:\n  width: 1\n---\n\nBody\n";
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", text);
    assert_views(&mut fixture, &document, &diagnostics, true);
    assert_eq!(simplified_schema::work_counters::source_opens(&types) - before, 1, "one open serves both views");
    assert!(disarm(), "no second open saw a save");

    std::fs::write(&types, BOX_SAVED).unwrap();
    changed(&mut fixture, &types);
    let diagnostics = fixture.wait_for_diagnostics(&document.uri);
    assert_views(&mut fixture, &document, &diagnostics, false);

    fixture.shutdown();
}

/// R1-F3.2: a workspace trigger whose payload imports `../import.yaml`,
/// outside its schema root. The trigger registry scans once for each view;
/// the import is read once for both, and the save's notification installs
/// a registry whose two views agree again.
#[test]
fn trigger_registry_reads_an_out_of_root_import_once_for_both_views() {
    let workspace = LspWorkspace::new();
    let import = workspace.path().join("import.yaml");
    std::fs::create_dir(workspace.path().join("schemas")).unwrap();
    std::fs::write(&import, BOX_TYPES).unwrap();
    std::fs::write(
        workspace.path().join("schemas/box.trigger.yaml"),
        "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema:\n  solo: \"box@../import.yaml\"\n",
    )
    .unwrap();
    let mut fixture = watching_session(&workspace);

    let before = simplified_schema::work_counters::source_opens(&import);
    save_at_open(&import, 2, BOX_SAVED);
    let text = "---\nprompt: x\nsolo:\n  width: 1\n---\n\nBody\n";
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", text);
    assert_views(&mut fixture, &document, &diagnostics, true);
    assert_eq!(simplified_schema::work_counters::source_opens(&import) - before, 1, "one open serves both views");
    assert!(disarm(), "no second open saw a save");

    std::fs::write(&import, BOX_SAVED).unwrap();
    changed(&mut fixture, &import);
    let diagnostics = fixture.wait_for_diagnostics(&document.uri);
    assert_views(&mut fixture, &document, &diagnostics, false);

    fixture.shutdown();
}

/// The `acme` library after a publish: the single-use `widget` object's
/// `size` is now a Boolean, described anew.
const SAVED_LIBRARY: &str = "\
kind: schema
types:
    widget:
        size: \"boolean -> The saved size.\"
    gadget: \"string -> The gadget's name.\"
";

/// R1-F3.3, the seam: the compatibility view of a host load is prepared
/// from the verified snapshots the ordinary load holds, so a release
/// published after the load never reaches it, and both views keep the
/// ordinary load's dependencies. Loading again, the control, reads the new
/// release.
#[test]
fn host_presentation_reuses_the_ordinary_loads_verified_release() {
    use darkmatter::config::registration::{RegisteredHosts, md_owned_names};
    use simplified_schema::resolve::presentation::with_legacy_sharing;

    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let fixture = crate::host_fixtures::Fixture::new();
    let context = fixture.context();
    let ordinary = fixture.load();
    assert_eq!(ordinary.profiles.len(), 1, "{:#?}", ordinary.diagnostics);
    fixture.write_member("host", "schemas/library.yaml", SAVED_LIBRARY);

    let presentation = with_legacy_sharing(|| ordinary.reprepared(&context, md_owned_names()));
    let (first, projected) = (&ordinary.profiles[0], &presentation.profiles[0]);
    assert_eq!(projected.revision(), first.revision(), "the same release");
    assert_eq!(projected.dependencies(), first.dependencies(), "the same invalidation dependencies");
    assert_eq!(projected.candidates(), first.candidates());
    assert_eq!(projected.entries(), first.entries());
    let library = projected.snapshot().member_bytes("schemas/library.yaml").expect("a member");
    assert_eq!(&**library, crate::host_fixtures::LIBRARY.as_bytes(), "the first release's bytes");
    let hosts = RegisteredHosts::new(std::sync::Arc::new(presentation));
    assert!(hosts.diagnostics().is_empty(), "{:#?}", hosts.diagnostics());

    let reloaded = fixture.load();
    assert_ne!(reloaded.profiles[0].revision(), first.revision(), "a second load reads the new release");
}

/// R1-F3.3, through the editor: a registered host's single-use `widget`
/// object is judged and hovered from one release, and republishing the
/// library advances both views together.
#[test]
fn a_registered_hosts_views_advance_together_on_a_publish() {
    use crate::registered_host_views::{repository, with_code};

    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let root = workspace.path();
    repository(root, &[".acme"]);
    crate::host_fixtures::Bundle::acme().write_to(&root.join("home/.acme"));
    let mut fixture = watching_session(&workspace);
    let text = "---\nwidget:\n  size: 1\n---\n\nBody\n";
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "notes/widget.md", text);
    assert!(with_code(&diagnostics, "parameters/invalid-type").is_empty(), "{diagnostics:#?}");
    let widget = request(&mut fixture, "textDocument/hover", &document, document.text.find("widget:").unwrap())["contents"]["value"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    assert!(widget.starts_with("**`widget`**\n\nType: **object**"), "hover reads the compatibility projection: {widget}");
    let size = hover(&mut fixture, &document, "size:");
    assert!(size.contains("Type: **number**") && size.contains("The widget's size."), "{size}");

    let library = root.join("home/.acme/schemas/library.yaml");
    let republished = crate::host_fixtures::Bundle::acme().with_file("schemas/library.yaml", SAVED_LIBRARY);
    republished.write_to(&root.join("home/.acme"));
    changed(&mut fixture, &library);
    changed(&mut fixture, &root.join("home/.acme/darkmatter-host.yaml"));
    fixture.flush_server_with("textDocument/documentSymbol", json!({ "textDocument": { "uri": document.uri } }));
    let diagnostics = fixture.take_latest_diagnostics_ending(&document.uri).expect("the document was refreshed");
    assert!(instance_paths(&diagnostics).contains(&"/widget/size"), "{diagnostics:#?}");
    let size = hover(&mut fixture, &document, "size:");
    assert!(size.contains("Type: **boolean**") && size.contains("The saved size."), "{size}");

    fixture.shutdown();
}

/// Opens `text` as the YAML document `name` and returns it with its first
/// diagnostics.
fn open_yaml(fixture: &mut LspFixture<'_>, workspace: &LspWorkspace, name: &str, text: &str) -> (Document, Vec<Value>) {
    let path = workspace.path().join(name);
    std::fs::write(&path, text).unwrap();
    let uri = url::Url::from_file_path(&path).unwrap().to_string();
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri, "languageId": "yaml", "version": 1, "text": text } }),
    );
    let diagnostics = fixture.wait_for_diagnostics(&uri);
    (Document { uri, text: text.to_string() }, diagnostics)
}

/// Saves [`BOX_SAVED`] over `types` at its second open while `name`
/// (`text`) is opened, then asserts both views of the first version, one
/// open, and that the save's notification advances both.
fn assert_yaml_generation(workspace: &LspWorkspace, types: &Path, name: &str, text: &str) {
    let mut fixture = watching_session(workspace);
    let before = simplified_schema::work_counters::source_opens(types);
    save_at_open(types, 2, BOX_SAVED);
    let (document, diagnostics) = open_yaml(&mut fixture, workspace, name, text);
    assert_views(&mut fixture, &document, &diagnostics, true);
    assert_eq!(simplified_schema::work_counters::source_opens(types) - before, 1, "one open serves both views");
    assert!(disarm(), "no second open saw a save");

    std::fs::write(types, BOX_SAVED).unwrap();
    changed(&mut fixture, types);
    let diagnostics = fixture.wait_for_diagnostics(&document.uri);
    assert_views(&mut fixture, &document, &diagnostics, false);
    fixture.shutdown();
}

/// R1-F3.5: a whole YAML document whose root `$schema` imports the type.
#[test]
fn a_yaml_root_schema_contract_reads_an_import_once_for_both_views() {
    let workspace = LspWorkspace::new();
    let types = workspace.path().join("types.yaml");
    std::fs::write(&types, BOX_TYPES).unwrap();
    let text = "$schema:\n  solo: \"box@./types.yaml\"\nsolo:\n  width: 1\n";
    assert_yaml_generation(&workspace, &types, "service.yaml", text);
}

/// R1-F3.6: a whole YAML document selected by a workspace kind whose
/// definition imports the type from outside its schema root.
#[test]
fn a_workspace_kind_registry_reads_an_import_once_for_both_views() {
    let workspace = LspWorkspace::new();
    let types = workspace.path().join("types.yaml");
    std::fs::write(&types, BOX_TYPES).unwrap();
    std::fs::create_dir(workspace.path().join("schemas")).unwrap();
    std::fs::write(
        workspace.path().join("schemas/boxes.yaml"),
        "kind: yaml-schema\n$schema:\n  kind: literal(boxes; required)\n  solo: \"box@../types.yaml\"\n",
    )
    .unwrap();
    assert_yaml_generation(&workspace, &types, "data.yaml", "kind: boxes\nsolo:\n  width: 1\n");
}

/// Writes [`BOX_TYPES`] at `nested` (creating its folder) and arms the
/// creation of a closer `types.yaml` holding [`BOX_SAVED`] at `closer` when
/// `nested` is first opened, after the ordinary view selected it.
fn closer_match_at_first_open(nested: &Path, closer: &Path) {
    std::fs::create_dir_all(nested.parent().expect("a folder")).unwrap();
    std::fs::write(nested, BOX_TYPES).unwrap();
    create_at_open(nested, 1, closer, BOX_SAVED);
}

/// Asserts both views describe the nested file, and that the closer match
/// was created while the document was prepared.
fn assert_first_selection(fixture: &mut LspFixture<'_>, document: &Document, diagnostics: &[Value], closer: &Path) {
    assert!(!disarm(), "the closer match was created during preparation");
    assert!(closer.is_file());
    assert_views(fixture, document, diagnostics, true);
}

/// R3-F1.1: a Markdown document's recursive import selects the nested file;
/// a closer match created between the two views never reaches hover.
#[test]
fn markdown_assembly_keeps_a_recursive_imports_selection_for_both_views() {
    let workspace = LspWorkspace::new();
    let closer = workspace.path().join("types.yaml");
    closer_match_at_first_open(&workspace.path().join("lib/types.yaml"), &closer);
    let mut fixture = watching_session(&workspace);

    let text = "---\n$schema:\n  solo: \"box@%types.yaml\"\nsolo:\n  width: 1\n---\n\nBody\n";
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", text);
    assert_first_selection(&mut fixture, &document, &diagnostics, &closer);

    fixture.shutdown();
}

/// R3-F1.2: a workspace trigger whose payload's recursive import selects
/// the nested file; both scans keep that selection.
#[test]
fn trigger_registry_keeps_a_recursive_imports_selection_for_both_views() {
    let workspace = LspWorkspace::new();
    let schemas = workspace.path().join("schemas");
    let closer = schemas.join("lib/types.yaml");
    let nested = schemas.join("lib/deep/types.yaml");
    std::fs::create_dir_all(nested.parent().unwrap()).unwrap();
    std::fs::write(&nested, BOX_TYPES).unwrap();
    std::fs::write(
        schemas.join("box.trigger.yaml"),
        "kind: schema-trigger\nmatch:\n  prompt: string(required)\n$schema:\n  solo: \"box@%types.yaml\"\n",
    )
    .unwrap();
    let mut fixture = watching_session(&workspace);
    // After startup, whose own registry searched already: the document's
    // registry searches again.
    closer_match_at_first_open(&nested, &closer);

    let text = "---\nprompt: x\nsolo:\n  width: 1\n---\n\nBody\n";
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", text);
    assert_first_selection(&mut fixture, &document, &diagnostics, &closer);

    fixture.shutdown();
}

/// R3-F1.3: a workspace kind whose definition's recursive import selects
/// the nested file; both registry builds keep that selection.
#[test]
fn a_workspace_kind_registry_keeps_a_recursive_imports_selection_for_both_views() {
    let workspace = LspWorkspace::new();
    let schemas = workspace.path().join("schemas");
    let closer = schemas.join("lib/types.yaml");
    closer_match_at_first_open(&schemas.join("lib/deep/types.yaml"), &closer);
    std::fs::write(
        schemas.join("boxes.yaml"),
        "kind: yaml-schema\n$schema:\n  kind: literal(boxes; required)\n  solo: \"box@%types.yaml\"\n",
    )
    .unwrap();
    let mut fixture = watching_session(&workspace);

    let (document, diagnostics) = open_yaml(&mut fixture, &workspace, "data.yaml", "kind: boxes\nsolo:\n  width: 1\n");
    assert_first_selection(&mut fixture, &document, &diagnostics, &closer);

    fixture.shutdown();
}

/// R3-F1.4: a whole YAML document whose inline root `$schema` imports the
/// type recursively; both contract preparations keep the selection.
#[test]
fn a_yaml_root_schema_contract_keeps_a_recursive_imports_selection_for_both_views() {
    let workspace = LspWorkspace::new();
    let closer = workspace.path().join("types.yaml");
    closer_match_at_first_open(&workspace.path().join("lib/types.yaml"), &closer);
    let mut fixture = watching_session(&workspace);

    let text = "$schema:\n  solo: \"box@%types.yaml\"\nsolo:\n  width: 1\n";
    let (document, diagnostics) = open_yaml(&mut fixture, &workspace, "service.yaml", text);
    assert_first_selection(&mut fixture, &document, &diagnostics, &closer);

    fixture.shutdown();
}

/// R3-F1.4, the root-reference variant: the document's `$schema` names a
/// schema file recursively, and that file imports the type recursively.
#[test]
fn a_yaml_root_reference_keeps_its_recursive_selections_for_both_views() {
    let workspace = LspWorkspace::new();
    // The file's own import searches below `lib/`, where it is written.
    let closer = workspace.path().join("lib/types.yaml");
    closer_match_at_first_open(&workspace.path().join("lib/deep/types.yaml"), &closer);
    std::fs::write(workspace.path().join("lib/service.schema.yaml"), "kind: schema\n$schema:\n  solo: \"box@%types.yaml\"\n").unwrap();
    let mut fixture = watching_session(&workspace);

    let text = "$schema: \"%service.schema.yaml\"\nsolo:\n  width: 1\n";
    let (document, diagnostics) = open_yaml(&mut fixture, &workspace, "service.yaml", text);
    assert_first_selection(&mut fixture, &document, &diagnostics, &closer);

    fixture.shutdown();
}

/// R3-F1.4, the referenced-file variant: the document's `$schema` names a
/// schema file by an explicit path, and that file imports the type
/// recursively; both contract preparations keep the import's selection.
#[test]
fn a_yaml_referenced_schema_file_keeps_its_imports_selection_for_both_views() {
    let workspace = LspWorkspace::new();
    // The file's own import searches from the folder it is written in.
    let closer = workspace.path().join("types.yaml");
    closer_match_at_first_open(&workspace.path().join("lib/types.yaml"), &closer);
    std::fs::write(workspace.path().join("schema.yaml"), "kind: schema\n$schema:\n  solo: \"box@%types.yaml\"\n").unwrap();
    let mut fixture = watching_session(&workspace);

    let text = "$schema: ./schema.yaml\nsolo:\n  width: 1\n";
    let (document, diagnostics) = open_yaml(&mut fixture, &workspace, "service.yaml", text);
    assert_first_selection(&mut fixture, &document, &diagnostics, &closer);

    fixture.shutdown();
}

// R4-F1: the editor's authoring help for a document (the `$schema`
// reference preview and links, the named-type catalog behind definition,
// hover, and completion, and the suggestion lint) is built from the same
// selections as the validation it accompanies. Each test creates a closer
// recursive match the moment the selected file is first opened, as the
// generation tests above do, and its `stable` control runs the same
// requests with no closer match created.

/// The numeric schema the first selection finds below `lib/`.
const NUMERIC_SERVICE: &str = "kind: schema\ndescription: The numeric service.\n$schema:\n  width: \"number -> The box width\"\n";
/// The closer match created at the first open: `width` is a Boolean.
const BOOLEAN_SERVICE: &str = "kind: schema\ndescription: The Boolean service.\n$schema:\n  width: \"boolean -> The saved width\"\n";
/// A second root-union arm.
const NAMED_SERVICE: &str = "kind: schema\n$schema:\n  name: string(required)\n";

/// The type library the first selection finds below `lib/`.
const NUMERIC_BOX: &str = "kind: schema\ntypes:\n  box: \"{ width: number } -> The numeric box\"\n";
/// A closer library redefining `box` as a Boolean.
const BOOLEAN_BOX: &str = "kind: schema\ntypes:\n  box: \"boolean -> The Boolean box\"\n";
/// A closer library that exports only `boxOther`.
const OTHER_BOX: &str = "kind: schema\ntypes:\n  boxOther: \"{ width: boolean } -> The other box\"\n";

/// The library a suggestion is judged against: `xy` fits.
const WIDE_LABEL: &str = "kind: schema\ntypes:\n  box: string(max(3))\n";
/// A closer library under which `xy` would not fit.
const NARROW_LABEL: &str = "kind: schema\ntypes:\n  box: string(max(1))\n";

/// Writes `selected` at `lib/{name}` and, unless `stable`, arms the creation
/// of `closer` at `{name}` (closer to the workspace root) on its first open.
/// Returns the selected path.
fn nested_with_closer(workspace: &LspWorkspace, name: &str, selected: &str, closer: &str, stable: bool) -> PathBuf {
    let nested = workspace.path().join("lib").join(name);
    std::fs::create_dir_all(nested.parent().expect("a folder")).unwrap();
    std::fs::write(&nested, selected).unwrap();
    if !stable {
        create_at_open(&nested, 1, &workspace.path().join(name), closer);
    }
    nested
}

/// Asserts the closer match was created during preparation unless `stable`.
fn assert_created(workspace: &LspWorkspace, name: &str, stable: bool) {
    if stable {
        assert!(!workspace.path().join(name).exists(), "the control creates nothing");
    } else {
        assert!(!disarm(), "the closer match was created during preparation");
        assert!(workspace.path().join(name).is_file());
    }
}

fn uri_path(uri: &str) -> PathBuf {
    url::Url::parse(uri).unwrap().to_file_path().unwrap()
}

/// Every file Go to Definition at `offset` names.
fn definition_paths(fixture: &mut LspFixture<'_>, document: &Document, offset: usize) -> Vec<PathBuf> {
    let result = request(fixture, "textDocument/definition", document, offset);
    let locations = match &result {
        Value::Array(locations) => locations.clone(),
        Value::Object(_) => vec![result.clone()],
        _ => Vec::new(),
    };
    locations
        .iter()
        .filter_map(|location| location["uri"].as_str().or(location["targetUri"].as_str()).map(uri_path))
        .collect()
}

/// Every document link target of `document`.
fn link_paths(fixture: &mut LspFixture<'_>, document: &Document) -> Vec<PathBuf> {
    let links = fixture.request("textDocument/documentLink", json!({ "textDocument": { "uri": document.uri } }));
    links
        .result
        .unwrap_or(Value::Null)
        .as_array()
        .cloned()
        .unwrap_or_default()
        .iter()
        .filter_map(|link| link["target"].as_str().map(uri_path))
        .collect()
}

/// Whether `paths` names `expected` (compared canonically).
fn names(paths: &[PathBuf], expected: &Path) -> bool {
    let expected = SourceBuffers::key(expected);
    paths.iter().any(|path| SourceBuffers::key(path) == expected)
}

/// The hover Markdown at `offset`.
fn hover_at(fixture: &mut LspFixture<'_>, document: &Document, offset: usize) -> String {
    request(fixture, "textDocument/hover", document, offset)["contents"]["value"].as_str().unwrap_or_default().to_string()
}

/// The completion labels at `offset`.
fn completion_labels(fixture: &mut LspFixture<'_>, document: &Document, offset: usize) -> Vec<String> {
    let items = request(fixture, "textDocument/completion", document, offset);
    let items = items.as_array().cloned().unwrap_or_else(|| items["items"].as_array().cloned().unwrap_or_default());
    items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect()
}

/// Asserts the `$schema` reference `%service.schema.yaml` in `document`
/// previews, links, and navigates to `selected`, the file validation used.
fn assert_reference_uses(fixture: &mut LspFixture<'_>, document: &Document, diagnostics: &[Value], selected: &Path) {
    assert!(diagnostics.is_empty(), "the numeric schema accepts `width: 1`: {diagnostics:#?}");
    let at = document.text.find("%service.schema.yaml").expect("the reference") + 2;
    let preview = hover_at(fixture, document, at);
    assert!(preview.contains("The numeric service."), "the preview reads the selected file: {preview}");
    assert!(!preview.contains("Boolean"), "{preview}");
    let definition = definition_paths(fixture, document, at);
    assert_eq!(definition.len(), 1, "{definition:?}");
    assert!(names(&definition, selected), "Go to Definition opens the selected file: {definition:?}");
    let links = link_paths(fixture, document);
    assert!(names(&links, selected), "the document link targets the selected file: {links:?}");
    let closer = selected.parent().and_then(Path::parent).expect("lib's parent").join("service.schema.yaml");
    assert!(!names(&links, &closer) && !names(&definition, &closer), "{links:?} {definition:?}");
}

const SCALAR_REFERENCE: &str = "$schema: \"%service.schema.yaml\"\nwidth: 1\n";
const UNION_REFERENCE: &str = "$schema:\n  - \"%service.schema.yaml\"\n  - ./named.schema.yaml\nwidth: 1\n";

/// R4-F1.1: a Markdown document's `$schema` reference, as a scalar and as
/// a root-union item.
fn markdown_reference(frontmatter: &str, stable: bool) {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("named.schema.yaml"), NAMED_SERVICE).unwrap();
    let selected = nested_with_closer(&workspace, "service.schema.yaml", NUMERIC_SERVICE, BOOLEAN_SERVICE, stable);
    let mut fixture = watching_session(&workspace);

    let text = format!("---\n{frontmatter}---\n\nBody\n");
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", &text);
    assert_created(&workspace, "service.schema.yaml", stable);
    assert_reference_uses(&mut fixture, &document, &diagnostics, &selected);

    fixture.shutdown();
}

#[test]
fn a_markdown_schema_reference_previews_and_links_the_file_validation_selected() {
    markdown_reference(SCALAR_REFERENCE, false);
}

#[test]
fn a_markdown_union_item_reference_previews_and_links_the_file_validation_selected() {
    markdown_reference(UNION_REFERENCE, false);
}

#[test]
fn a_markdown_schema_reference_previews_and_links_its_file_when_files_are_stable() {
    markdown_reference(SCALAR_REFERENCE, true);
    markdown_reference(UNION_REFERENCE, true);
}

/// R4-F1.2: the same references as a whole YAML document's contract.
fn yaml_reference(document: &str, stable: bool) {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("named.schema.yaml"), NAMED_SERVICE).unwrap();
    let selected = nested_with_closer(&workspace, "service.schema.yaml", NUMERIC_SERVICE, BOOLEAN_SERVICE, stable);
    let mut fixture = watching_session(&workspace);

    let (document, diagnostics) = open_yaml(&mut fixture, &workspace, "data.yaml", document);
    assert_created(&workspace, "service.schema.yaml", stable);
    assert_reference_uses(&mut fixture, &document, &diagnostics, &selected);

    fixture.shutdown();
}

#[test]
fn a_yaml_schema_reference_previews_and_links_the_file_validation_selected() {
    yaml_reference(SCALAR_REFERENCE, false);
}

#[test]
fn a_yaml_union_item_reference_previews_and_links_the_file_validation_selected() {
    yaml_reference(UNION_REFERENCE, false);
}

#[test]
fn a_yaml_schema_reference_previews_and_links_its_file_when_files_are_stable() {
    yaml_reference(SCALAR_REFERENCE, true);
    yaml_reference(UNION_REFERENCE, true);
}

/// Asserts definition, hover, and completion at the `box@%types.yaml`
/// reference describe `selected`'s `box`.
fn assert_box_from(fixture: &mut LspFixture<'_>, document: &Document, diagnostics: &[Value], selected: &Path) {
    assert!(diagnostics.is_empty(), "the numeric box accepts `width: 1`: {diagnostics:#?}");
    let at = document.text.find("box@%types.yaml").expect("the reference");
    let definition = definition_paths(fixture, document, at + 1);
    assert!(names(&definition, selected), "Go to Definition opens the selected library: {definition:?}");
    let hover = hover_at(fixture, document, at + 1);
    assert!(hover.contains("Declares: **object**"), "hover describes the selected `box`: {hover}");
    let labels = completion_labels(fixture, document, at);
    assert!(labels.iter().any(|label| label == "box@%types.yaml"), "{labels:?}");
    assert!(labels.iter().all(|label| !label.starts_with("boxOther")), "{labels:?}");
}

const BOX_PROPERTY: &str = "$schema:\n  solo: \"box@%types.yaml\"\nsolo:\n  width: 1\n";
const BOX_EXTENDS: &str = "$schema:\n  solo:\n    $extends: \"box@%types.yaml\"\n    depth: number\nsolo:\n  width: 1\n";

/// R4-F1.3: a Markdown document's named-type import.
fn markdown_box(frontmatter: &str, closer: &str, stable: bool) {
    let workspace = LspWorkspace::new();
    let selected = nested_with_closer(&workspace, "types.yaml", NUMERIC_BOX, closer, stable);
    let mut fixture = watching_session(&workspace);

    let text = format!("---\n{frontmatter}---\n\nBody\n");
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", &text);
    assert_created(&workspace, "types.yaml", stable);
    assert_box_from(&mut fixture, &document, &diagnostics, &selected);

    fixture.shutdown();
}

#[test]
fn a_markdown_import_keeps_its_selected_definition_when_a_closer_library_redefines_it() {
    markdown_box(BOX_PROPERTY, BOOLEAN_BOX, false);
}

#[test]
fn a_markdown_import_keeps_its_selected_definition_when_a_closer_library_lacks_it() {
    markdown_box(BOX_PROPERTY, OTHER_BOX, false);
}

#[test]
fn a_markdown_extends_keeps_its_selected_definition_when_a_closer_library_redefines_it() {
    markdown_box(BOX_EXTENDS, BOOLEAN_BOX, false);
}

#[test]
fn a_markdown_extends_keeps_its_selected_definition_when_a_closer_library_lacks_it() {
    markdown_box(BOX_EXTENDS, OTHER_BOX, false);
}

#[test]
fn a_markdown_import_describes_its_library_when_files_are_stable() {
    markdown_box(BOX_PROPERTY, OTHER_BOX, true);
    markdown_box(BOX_EXTENDS, OTHER_BOX, true);
}

/// R4-F1.3: the same import as a whole YAML document's contract.
fn yaml_box(document: &str, closer: &str, stable: bool) {
    let workspace = LspWorkspace::new();
    let selected = nested_with_closer(&workspace, "types.yaml", NUMERIC_BOX, closer, stable);
    let mut fixture = watching_session(&workspace);

    let (document, diagnostics) = open_yaml(&mut fixture, &workspace, "data.yaml", document);
    assert_created(&workspace, "types.yaml", stable);
    assert_box_from(&mut fixture, &document, &diagnostics, &selected);

    fixture.shutdown();
}

#[test]
fn a_yaml_import_keeps_its_selected_definition_when_a_closer_library_lacks_it() {
    yaml_box(BOX_PROPERTY, OTHER_BOX, false);
}

#[test]
fn a_yaml_extends_keeps_its_selected_definition_when_a_closer_library_redefines_it() {
    yaml_box(BOX_EXTENDS, BOOLEAN_BOX, false);
}

#[test]
fn a_yaml_import_describes_its_library_when_files_are_stable() {
    yaml_box(BOX_PROPERTY, OTHER_BOX, true);
    yaml_box(BOX_EXTENDS, OTHER_BOX, true);
}

fn with_code<'a>(diagnostics: &'a [Value], code: &str) -> Vec<&'a Value> {
    diagnostics.iter().filter(|diagnostic| crate::common::matches_event_code(diagnostic, code)).collect()
}

/// R4-F1.4: a suggestion on an import is judged against the library the
/// document's own resolution selected, in a Markdown `$schema` (`markdown`)
/// or a standalone YAML schema document.
fn suggestion(text: &str, markdown: bool, stable: bool) {
    let workspace = LspWorkspace::new();
    nested_with_closer(&workspace, "types.yaml", WIDE_LABEL, NARROW_LABEL, stable);
    let mut fixture = watching_session(&workspace);

    let diagnostics = if markdown {
        open_text(&mut fixture, &workspace, "doc.md", &format!("---\n{text}---\n\nBody\n")).1
    } else {
        open_yaml(&mut fixture, &workspace, "shapes.yaml", text).1
    };
    assert_created(&workspace, "types.yaml", stable);
    assert!(with_code(&diagnostics, "schema/malformed").is_empty(), "`xy` fits the selected type: {diagnostics:#?}");

    fixture.shutdown();
}

const SUGGESTED_PROPERTY: &str = "$schema:\n  label: \"box(suggest(xy))@%types.yaml\"\n";
const SUGGESTED_STANDALONE: &str = "kind: schema\n$schema:\n  label: \"box(suggest(xy))@%types.yaml\"\n";
const SUGGESTED_TYPE: &str = "kind: schema\ntypes:\n  label: \"box(suggest(xy))@%types.yaml\"\n";

#[test]
fn a_markdown_suggestion_is_judged_against_the_selected_library() {
    suggestion(SUGGESTED_PROPERTY, true, false);
}

#[test]
fn a_standalone_schema_suggestion_is_judged_against_the_selected_library() {
    suggestion(SUGGESTED_STANDALONE, false, false);
}

#[test]
fn a_standalone_types_suggestion_is_judged_against_the_selected_library() {
    suggestion(SUGGESTED_TYPE, false, false);
}

#[test]
fn a_suggestion_is_judged_against_its_library_when_files_are_stable() {
    suggestion(SUGGESTED_PROPERTY, true, true);
    suggestion(SUGGESTED_STANDALONE, false, true);
    suggestion(SUGGESTED_TYPE, false, true);
}

/// R4-F1.8: a standalone `kind: schema` YAML document's import keeps the
/// library its check selected for its diagnostics and navigation.
fn standalone_box(text: &str, stable: bool) {
    let workspace = LspWorkspace::new();
    let selected = nested_with_closer(&workspace, "types.yaml", NUMERIC_BOX, OTHER_BOX, stable);
    let mut fixture = watching_session(&workspace);

    let (document, diagnostics) = open_yaml(&mut fixture, &workspace, "shapes.yaml", text);
    assert_created(&workspace, "types.yaml", stable);
    assert!(diagnostics.is_empty(), "the selected library defines `box`: {diagnostics:#?}");
    let at = document.text.find("box@%types.yaml").expect("the reference") + 1;
    let definition = definition_paths(&mut fixture, &document, at);
    assert!(names(&definition, &selected), "Go to Definition opens the selected library: {definition:?}");

    fixture.shutdown();
}

const STANDALONE_PROPERTY: &str = "kind: schema\n$schema:\n  solo: \"box@%types.yaml\"\n";
const STANDALONE_EXTENDS: &str = "kind: schema\n$schema:\n  solo:\n    $extends: \"box@%types.yaml\"\n    depth: number\n";

#[test]
fn a_standalone_schema_import_keeps_its_selected_library() {
    standalone_box(STANDALONE_PROPERTY, false);
}

#[test]
fn a_standalone_schema_extends_keeps_its_selected_library() {
    standalone_box(STANDALONE_EXTENDS, false);
}

#[test]
fn a_standalone_schema_import_finds_its_library_when_files_are_stable() {
    standalone_box(STANDALONE_PROPERTY, true);
    standalone_box(STANDALONE_EXTENDS, true);
}

/// R4-F1.6: the next preparation selects afresh. The closer match's watcher
/// notification reselects, so validation and every authoring fact move to
/// the closer file together.
#[test]
fn a_reported_closer_match_moves_validation_and_the_reference_facts_together() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("named.schema.yaml"), NAMED_SERVICE).unwrap();
    let selected = nested_with_closer(&workspace, "service.schema.yaml", NUMERIC_SERVICE, BOOLEAN_SERVICE, false);
    let mut fixture = watching_session(&workspace);
    let text = format!("---\n{SCALAR_REFERENCE}---\n\nBody\n");
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", &text);
    assert_created(&workspace, "service.schema.yaml", false);
    assert_reference_uses(&mut fixture, &document, &diagnostics, &selected);

    let closer = workspace.path().join("service.schema.yaml");
    let contexts = dmls::context::context_build_count();
    changed(&mut fixture, &closer);
    let diagnostics = fixture.wait_for_diagnostics(&document.uri);
    assert_eq!(dmls::context::context_build_count(), contexts, "a schema shapes no context");
    assert!(instance_paths(&diagnostics).contains(&"/width"), "the closer Boolean schema now judges: {diagnostics:#?}");
    let at = document.text.find("%service.schema.yaml").expect("the reference") + 2;
    assert!(hover_at(&mut fixture, &document, at).contains("The Boolean service."));
    assert!(names(&definition_paths(&mut fixture, &document, at), &closer));
    assert!(names(&link_paths(&mut fixture, &document), &closer));

    fixture.shutdown();
}

/// R4-F1.6, whole YAML: the closer match's notification re-prepares the
/// contract and its reference facts together.
#[test]
fn a_reported_closer_match_moves_a_yaml_contract_and_its_reference_facts_together() {
    let workspace = LspWorkspace::new();
    std::fs::write(workspace.path().join("named.schema.yaml"), NAMED_SERVICE).unwrap();
    let selected = nested_with_closer(&workspace, "service.schema.yaml", NUMERIC_SERVICE, BOOLEAN_SERVICE, false);
    let mut fixture = watching_session(&workspace);
    let (document, diagnostics) = open_yaml(&mut fixture, &workspace, "data.yaml", SCALAR_REFERENCE);
    assert_created(&workspace, "service.schema.yaml", false);
    assert_reference_uses(&mut fixture, &document, &diagnostics, &selected);

    let closer = workspace.path().join("service.schema.yaml");
    let contexts = dmls::context::context_build_count();
    changed(&mut fixture, &closer);
    let diagnostics = fixture.wait_for_diagnostics(&document.uri);
    assert_eq!(dmls::context::context_build_count(), contexts, "a schema shapes no context");
    assert!(instance_paths(&diagnostics).contains(&"/width"), "the closer Boolean schema now judges: {diagnostics:#?}");
    let at = document.text.find("%service.schema.yaml").expect("the reference") + 2;
    assert!(hover_at(&mut fixture, &document, at).contains("The Boolean service."));
    assert!(names(&definition_paths(&mut fixture, &document, at), &closer));

    fixture.shutdown();
}

/// Deletes the file validation selected, reports it, and asserts the
/// document falls back to `selected` with no context rebuilt.
fn assert_deletion_falls_back(
    fixture: &mut LspFixture<'_>,
    document: &Document,
    diagnostics: &[Value],
    closer: &Path,
    selected: &Path,
) {
    assert!(instance_paths(diagnostics).contains(&"/width"), "the closer Boolean schema judges: {diagnostics:#?}");
    let contexts = dmls::context::context_build_count();
    std::fs::remove_file(closer).unwrap();
    let uri = url::Url::from_file_path(closer).unwrap().to_string();
    fixture.notify("workspace/didChangeWatchedFiles", json!({ "changes": [{ "uri": uri, "type": 3 }] }));
    let diagnostics = fixture.wait_for_diagnostics(&document.uri);
    assert_reference_uses(fixture, document, &diagnostics, selected);
    assert_eq!(dmls::context::context_build_count(), contexts, "a schema shapes no context");
}

/// Both files from the start: the selected one is at the workspace root.
fn both_services(workspace: &LspWorkspace) -> (PathBuf, PathBuf) {
    let selected = nested_with_closer(workspace, "service.schema.yaml", NUMERIC_SERVICE, BOOLEAN_SERVICE, true);
    let closer = workspace.path().join("service.schema.yaml");
    std::fs::write(&closer, BOOLEAN_SERVICE).unwrap();
    (closer, selected)
}

#[test]
fn a_deleted_winning_match_moves_validation_and_the_reference_facts_back() {
    let workspace = LspWorkspace::new();
    let (closer, selected) = both_services(&workspace);
    let mut fixture = watching_session(&workspace);
    let text = format!("---\n{SCALAR_REFERENCE}---\n\nBody\n");
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", &text);
    assert_deletion_falls_back(&mut fixture, &document, &diagnostics, &closer, &selected);
    fixture.shutdown();
}

#[test]
fn a_deleted_winning_match_moves_a_yaml_contract_and_its_reference_facts_back() {
    let workspace = LspWorkspace::new();
    let (closer, selected) = both_services(&workspace);
    let mut fixture = watching_session(&workspace);
    let (document, diagnostics) = open_yaml(&mut fixture, &workspace, "data.yaml", SCALAR_REFERENCE);
    assert_deletion_falls_back(&mut fixture, &document, &diagnostics, &closer, &selected);
    fixture.shutdown();
}

// A recursive search's result is selected again after any report that could
// move it: a nearer file, or a folder holding one. Every fixture selects
// `deep/types.yaml` below a library folder until `types.yaml` appears in the
// library folder itself.

/// What selects `box@%types.yaml`.
#[derive(Clone, Copy, PartialEq)]
enum Selector {
    MarkdownInline,
    YamlInline,
    YamlReferenced,
    Standalone,
    Trigger,
    Kind,
}

/// An open document whose `box` a recursive search selected.
struct Selected<'w> {
    fixture: LspFixture<'w>,
    document: Document,
    selector: Selector,
    deep: PathBuf,
    nearer: PathBuf,
}

impl<'w> Selected<'w> {
    /// Opens a document that selects through `selector`, with [`BOX_TYPES`]
    /// in `deep/` below the `library` folder.
    fn open(workspace: &'w LspWorkspace, selector: Selector, library: &str) -> Self {
        Self::open_in(workspace, selector, library, watching_session)
    }

    /// [`Self::open`] in the session `start` begins.
    fn open_in(
        workspace: &'w LspWorkspace,
        selector: Selector,
        library: &str,
        start: impl FnOnce(&'w LspWorkspace) -> LspFixture<'w>,
    ) -> Self {
        let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        let base = if matches!(selector, Selector::Trigger | Selector::Kind) { root.join("schemas") } else { root.clone() };
        let nearer = base.join(library).join("types.yaml");
        let deep = base.join(library).join("deep/types.yaml");
        std::fs::create_dir_all(deep.parent().unwrap()).unwrap();
        std::fs::write(&deep, BOX_TYPES).unwrap();
        let import = "$schema:\n  solo: \"box@%types.yaml\"\n";
        let schema = match selector {
            Selector::YamlReferenced => Some(("schema.yaml", format!("kind: schema\n{import}"))),
            Selector::Trigger => {
                Some(("box.trigger.yaml", format!("kind: schema-trigger\nmatch:\n  prompt: string(required)\n{import}")))
            }
            Selector::Kind => Some(("boxes.yaml", format!("kind: yaml-schema\n{import}  kind: literal(boxes; required)\n"))),
            _ => None,
        };
        if let Some((name, text)) = schema {
            std::fs::write(base.join(name), text).unwrap();
        }
        let mut fixture = start(workspace);
        let data = "solo:\n  width: 1\n";
        let (document, diagnostics) = match selector {
            Selector::MarkdownInline => open_text(&mut fixture, workspace, "doc.md", &format!("---\n{import}{data}---\n\nBody\n")),
            Selector::YamlInline => open_yaml(&mut fixture, workspace, "data.yaml", &format!("{import}{data}")),
            Selector::YamlReferenced => open_yaml(&mut fixture, workspace, "data.yaml", &format!("$schema: ./schema.yaml\n{data}")),
            Selector::Standalone => open_yaml(&mut fixture, workspace, "shapes.yaml", STANDALONE_PROPERTY),
            Selector::Trigger => open_text(&mut fixture, workspace, "doc.md", &format!("---\nprompt: x\n{data}---\n\nBody\n")),
            Selector::Kind => open_yaml(&mut fixture, workspace, "data.yaml", &format!("kind: boxes\n{data}")),
        };
        let mut selected = Self { fixture, document, selector, deep, nearer };
        selected.assert_first(&diagnostics);
        selected
    }

    fn add_nearer(&self) {
        std::fs::write(&self.nearer, BOX_SAVED).unwrap();
    }

    /// Reports `path` with `kind` (1 created, 2 changed, 3 deleted) and
    /// waits for what that causes.
    fn report(&mut self, path: &Path, kind: u8) -> Vec<Value> {
        self.report_all(&[path], kind)
    }

    fn report_all(&mut self, paths: &[&Path], kind: u8) -> Vec<Value> {
        self.fixture.discard_diagnostics();
        let changes: Vec<Value> =
            paths.iter().map(|path| json!({ "uri": url::Url::from_file_path(path).unwrap().as_str(), "type": kind })).collect();
        self.fixture.notify("workspace/didChangeWatchedFiles", json!({ "changes": changes }));
        self.settle()
    }

    /// Saves `path` in the editor and waits for what that causes.
    fn save(&mut self, path: &Path) -> Vec<Value> {
        self.fixture.discard_diagnostics();
        let uri = url::Url::from_file_path(path).unwrap().to_string();
        self.fixture.notify("textDocument/didSave", json!({ "textDocument": { "uri": uri } }));
        self.settle()
    }

    /// The diagnostics published since they were last discarded.
    fn settle(&mut self) -> Vec<Value> {
        self.fixture.flush_server_with("textDocument/documentSymbol", json!({ "textDocument": { "uri": self.document.uri } }));
        self.fixture.take_latest_diagnostics_ending(&self.document.uri).unwrap_or_else(|| vec![json!("nothing was published")])
    }

    fn assert_first(&mut self, diagnostics: &[Value]) {
        if self.selector == Selector::Standalone {
            self.assert_definition(&self.deep.clone());
        } else {
            assert_views(&mut self.fixture, &self.document, diagnostics, true);
        }
    }

    /// Asserts everything the editor shows comes from the nearer file.
    fn assert_moved(&mut self, diagnostics: &[Value]) {
        if self.selector == Selector::Standalone {
            self.assert_definition(&self.nearer.clone());
        } else {
            assert_views(&mut self.fixture, &self.document, diagnostics, false);
        }
    }

    fn assert_definition(&mut self, expected: &Path) {
        let at = self.document.text.find("box@%types.yaml").expect("the reference") + 1;
        let definition = definition_paths(&mut self.fixture, &self.document, at);
        assert!(names(&definition, expected), "{definition:?} names {}", expected.display());
    }
}

fn a_reported_nearer_file_is_selected(selector: Selector) {
    let workspace = LspWorkspace::new();
    let mut selected = Selected::open(&workspace, selector, "lib");
    selected.add_nearer();
    let diagnostics = selected.report(&selected.nearer.clone(), 1);
    selected.assert_moved(&diagnostics);
    selected.fixture.shutdown();
}

/// Reports the folder `up` levels above the `library` folder that gains the
/// nearer file.
fn a_reported_folders_nearer_file_is_selected(selector: Selector, library: &str, up: usize) {
    let workspace = LspWorkspace::new();
    let mut selected = Selected::open(&workspace, selector, library);
    selected.add_nearer();
    let folder = selected.nearer.ancestors().nth(1 + up).unwrap().to_path_buf();
    let diagnostics = selected.report(&folder, 2);
    selected.assert_moved(&diagnostics);
    selected.fixture.shutdown();
}

/// The folder holding the selected file is deleted, and only the folder is
/// reported.
fn a_reported_deleted_folder_is_searched_again(selector: Selector) {
    let workspace = LspWorkspace::new();
    let mut selected = Selected::open(&workspace, selector, "lib");
    let folder = selected.deep.parent().unwrap().to_path_buf();
    let other = folder.with_file_name("other").join("types.yaml");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::write(&other, BOX_SAVED).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    selected.nearer = other;
    let diagnostics = selected.report(&folder, 3);
    selected.assert_moved(&diagnostics);
    selected.fixture.shutdown();
}

macro_rules! recursive_selection {
    ($($name:ident: $selector:ident),* $(,)?) => {$(
        mod $name {
            use super::{Selector::$selector as SELECTOR, *};

            #[test]
            fn a_reported_nearer_file() {
                a_reported_nearer_file_is_selected(SELECTOR);
            }

            #[test]
            fn a_reported_folder() {
                a_reported_folders_nearer_file_is_selected(SELECTOR, "lib", 0);
            }

            #[test]
            fn a_reported_folder_far_below_the_search() {
                a_reported_folders_nearer_file_is_selected(SELECTOR, "a/b/lib", 0);
            }

            #[test]
            fn a_reported_folder_above_the_search() {
                a_reported_folders_nearer_file_is_selected(SELECTOR, "lib", 2);
            }

            #[test]
            fn a_deleted_folder() {
                a_reported_deleted_folder_is_searched_again(SELECTOR);
            }
        }
    )*};
}

recursive_selection! {
    markdown_inline: MarkdownInline,
    yaml_inline: YamlInline,
    yaml_referenced: YamlReferenced,
    standalone: Standalone,
    trigger: Trigger,
    kind: Kind,
}

/// Starts a client whose one workspace folder is a subfolder of
/// `workspace`, so a document beside it has no trigger registry whose
/// reload would select its schemas again.
fn outside_session<'w>(workspace: &'w LspWorkspace, client: &str, watches: Value) -> LspFixture<'w> {
    let folder = workspace.path().join("folder");
    std::fs::create_dir_all(&folder).unwrap();
    let mut params = initialize_params(&folder);
    params["clientInfo"]["name"] = json!(client);
    params["capabilities"]["workspace"] = watches;
    let mut fixture = LspFixture::start(workspace);
    fixture.initialize(params);
    fixture
}

/// A client that watches files, but not outside its workspace folder: each
/// save re-checks what it cannot report.
fn unwatched_outside_session(workspace: &LspWorkspace) -> LspFixture<'_> {
    outside_session(workspace, "Outside", json!({ "didChangeWatchedFiles": { "dynamicRegistration": true } }))
}

/// A client with no file watcher: each save rescans.
fn rescanning_outside_session(workspace: &LspWorkspace) -> LspFixture<'_> {
    outside_session(workspace, "Neovim", json!({}))
}

/// A client whose watches cover every schema folder: a save is taken for
/// the saved file alone.
fn watched_outside_session(workspace: &LspWorkspace) -> LspFixture<'_> {
    let watches = json!({ "didChangeWatchedFiles": { "dynamicRegistration": true, "relativePatternSupport": true } });
    outside_session(workspace, "Outside", watches)
}

/// A report that also carries another repository's Git metadata still
/// reaches what a search selected.
fn a_nearer_file_reported_with_git_metadata_is_selected(selector: Selector) {
    let workspace = LspWorkspace::new();
    let mut selected = Selected::open_in(&workspace, selector, "lib", watched_outside_session);
    selected.add_nearer();
    let elsewhere = tempfile::tempdir().unwrap();
    let git = elsewhere.path().join(".git/index");
    let diagnostics = selected.report_all(&[&git, &selected.nearer.clone()], 2);
    selected.assert_moved(&diagnostics);
    selected.fixture.shutdown();
}

/// Nothing reports the nearer file; an unrelated document is saved.
fn an_unrelated_save_searches_again(selector: Selector, start: for<'w> fn(&'w LspWorkspace) -> LspFixture<'w>) {
    let workspace = LspWorkspace::new();
    let mut selected = Selected::open_in(&workspace, selector, "lib", start);
    selected.add_nearer();
    let other = workspace.path().join("other.md");
    std::fs::write(&other, "# Other\n").unwrap();
    let diagnostics = selected.save(&other);
    selected.assert_moved(&diagnostics);
    selected.fixture.shutdown();
}

macro_rules! selection_without_its_own_report {
    ($($name:ident: $selector:ident),* $(,)?) => {
        mod reported_with_git_metadata {
            use super::*;
            $(#[test] fn $name() { a_nearer_file_reported_with_git_metadata_is_selected(Selector::$selector); })*
        }
        mod saved_without_folder_watches {
            use super::*;
            $(#[test] fn $name() { an_unrelated_save_searches_again(Selector::$selector, unwatched_outside_session); })*
        }
        mod saved_without_watches {
            use super::*;
            $(#[test] fn $name() { an_unrelated_save_searches_again(Selector::$selector, rescanning_outside_session); })*
        }
    };
}

selection_without_its_own_report! {
    markdown_inline: MarkdownInline,
    yaml_inline: YamlInline,
    standalone: Standalone,
}

/// The client is asked to watch the folders a document's search walked.
#[test]
fn a_searched_folder_is_watched_at_any_depth() {
    let workspace = LspWorkspace::new();
    let mut selected = Selected::open_in(&workspace, Selector::MarkdownInline, "lib", watched_outside_session);
    selected.fixture.flush_server();
    let watched = selected.fixture.buffered_server_requests().iter().any(|request| {
        let watchers = &request.params["registrations"][0]["registerOptions"]["watchers"];
        watchers.as_array().into_iter().flatten().any(|watcher| watcher["globPattern"]["pattern"] == json!("**/*.[jJ][sS][oO][nN]"))
    });
    assert!(watched, "{:#?}", selected.fixture.buffered_server_requests());
    selected.fixture.shutdown();
}

/// A search reads the disk, so an unsaved buffer never changes its result.
#[test]
fn an_unsaved_nearer_buffer_is_not_selected() {
    let workspace = LspWorkspace::new();
    let mut selected = Selected::open(&workspace, Selector::MarkdownInline, "lib");
    selected.fixture.discard_diagnostics();
    let uri = url::Url::from_file_path(&selected.nearer).unwrap().to_string();
    selected.fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri, "languageId": "yaml", "version": 1, "text": BOX_SAVED } }),
    );
    let diagnostics = selected.settle();
    selected.assert_first(&diagnostics);
    selected.fixture.shutdown();
}

/// A `$schema` reference links to its file while the schema as a whole does
/// not assemble, and a nearer file moves that too.
#[test]
fn a_reported_nearer_file_moves_a_reference_of_a_schema_that_does_not_assemble() {
    let workspace = LspWorkspace::new();
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    let (deep, nearer) = (root.join("lib/deep/box.yaml"), root.join("lib/box.yaml"));
    std::fs::create_dir_all(deep.parent().unwrap()).unwrap();
    let schema = "kind: schema\n$schema:\n  width: number\n";
    std::fs::write(&deep, schema).unwrap();
    let mut fixture = watching_session(&workspace);
    let text = "---\n$schema:\n  - ./absent.yaml\n  - \"%box.yaml\"\n---\n\nBody\n";
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", text);
    assert!(!diagnostics.is_empty(), "the schema does not assemble");
    assert!(names(&link_paths(&mut fixture, &document), &deep));

    std::fs::write(&nearer, schema).unwrap();
    let mut selected = Selected { fixture, document, selector: Selector::MarkdownInline, deep, nearer };
    selected.report(&selected.nearer.clone(), 1);
    let links = link_paths(&mut selected.fixture, &selected.document);
    assert!(names(&links, &selected.nearer), "{links:?}");
    selected.fixture.shutdown();
}

/// A nearer JSON Schema is a nearer schema file, reported or only saved.
fn a_nearer_json_schema_is_selected(start: for<'w> fn(&'w LspWorkspace) -> LspFixture<'w>, tell: fn(&mut Selected<'_>) -> Vec<Value>) {
    let json_schema = |width: &str| {
        json!({
            "$schema": "https://json-schema.org/draft/2020-12/schema",
            "type": "object",
            "properties": { "width": { "type": width } }
        })
        .to_string()
    };
    let workspace = LspWorkspace::new();
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    let (deep, nearer) = (root.join("lib/deep/box.schema.json"), root.join("lib/box.schema.json"));
    std::fs::create_dir_all(deep.parent().unwrap()).unwrap();
    std::fs::write(&deep, json_schema("number")).unwrap();
    let mut fixture = start(&workspace);
    let text = "---\n$schema: \"%box.schema.json\"\nwidth: 1\n---\n\nBody\n";
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", text);
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");

    std::fs::write(&nearer, json_schema("boolean")).unwrap();
    let mut selected = Selected { fixture, document, selector: Selector::MarkdownInline, deep, nearer };
    let diagnostics = tell(&mut selected);
    assert_eq!(instance_paths(&diagnostics), ["/width"], "{diagnostics:#?}");
    selected.fixture.shutdown();
}

#[test]
fn a_reported_nearer_json_schema_is_selected() {
    a_nearer_json_schema_is_selected(watching_session, |selected| selected.report(&selected.nearer.clone(), 1));
}

#[test]
fn a_saved_nearer_json_schema_is_selected() {
    a_nearer_json_schema_is_selected(watched_outside_session, |selected| selected.save(&selected.nearer.clone()));
}

/// A recursive link or inclusion is judged again when only the folder that
/// gained its target is reported.
fn a_reported_folder_clears_a_missing_target(reference: &str) {
    let workspace = LspWorkspace::new();
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    let folder = root.join("lib/deep");
    std::fs::create_dir_all(&folder).unwrap();
    let mut fixture = watching_session(&workspace);
    let (document, diagnostics) = open_text(&mut fixture, &workspace, "doc.md", reference);
    assert!(!diagnostics.is_empty(), "the target is missing");

    std::fs::write(folder.join("target.md"), "# Target\n").unwrap();
    let mut selected = Selected { fixture, document, selector: Selector::MarkdownInline, deep: folder.clone(), nearer: folder.clone() };
    let diagnostics = selected.report(&folder, 2);
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    selected.fixture.shutdown();
}

#[test]
fn a_reported_folder_clears_a_missing_link_target() {
    a_reported_folder_clears_a_missing_target("# Doc\n\n[x](%target.md)\n");
}

#[test]
fn a_reported_folder_clears_a_missing_inclusion_target() {
    a_reported_folder_clears_a_missing_target("# Doc\n\n::file %target.md\n");
}
