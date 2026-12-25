//! Which `darkmatter-host` format Claudine installs, over isolated homes:
//! setup writes format 3 into a fresh home and keeps the format of an
//! installed manifest, refusing one from a newer Claudine; only `claudine registrations publish` (the publisher
//! with [`RegistrationInventory::claudine_lists`]) installs format 4, whose
//! `kind: sequence` definition Darkmatter loads as the `sequence` list kind.
//! A reader that knows only format 3 refuses a format 4 bundle whole; this
//! is simulated with the two refusals that reader is made of (see
//! [`registration_formats_a_format_3_only_reader_refuses_the_format_4_bundle`]).
//! Files of the published root that no inventory has are never removed.
//! Both formats validate an ordinary `kind: sequence` file; only format 4
//! makes `load_data` render it into rows.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::{FileResolutionContext, canonicalize_simplified};
use claudine::composition::registration::{
    FRESH_FORMAT_VERSION, LIST_FORMAT_VERSION, MANIFEST_REFERENCE, PublishError, PublishOutcome, RegistrationInventory, SEQUENCE_KIND_MEMBER, manifest_path,
    output_root, publish, sequence_list_rendering,
};
use claudine::config::claudine_config::ClaudineConfig;
use claudine::config::persist::{SaveOutcome, initialize_config};
use claudine::config::schema::ConfigScope;
use claudine::config::setup::{ClaudineSetup, SetupError, setup_claudine};
use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
use darkmatter::config::registration::RegisteredHosts;
use darkmatter::config::registration::bundle::load_snapshot;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, RequestSnapshot};
use darkmatter::markdown::schemas::{DarkmatterSchemas, Route, YamlOutcome};

/// A temporary root holding `home/` and `work/`; nothing is read from the
/// process environment or the checkout.
struct Fixture {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = canonicalize_simplified(dir.path()).unwrap();
        for name in ["home", "work"] {
            std::fs::create_dir_all(root.join(name)).unwrap();
        }
        Self { _dir: dir, root }
    }

    fn home(&self) -> PathBuf {
        self.root.join("home")
    }

    fn context(&self) -> FileResolutionContext {
        FileResolutionContext::from_snapshot(self.root.join("work"), Some(self.home()), HashMap::new())
    }

    fn setup(&self) -> ClaudineSetup {
        setup_claudine(&self.context(), ConfigScope::User, write_default).expect("setup succeeds")
    }

    /// The `format_version` the installed manifest declares.
    fn installed_format(&self) -> u64 {
        let manifest: serde_yaml_ng::Value =
            serde_yaml_ng::from_slice(&std::fs::read(manifest_path(&self.home())).unwrap()).unwrap();
        manifest["format_version"].as_u64().expect("an integer format")
    }

    /// The registrations Darkmatter loads for this home, as `md` and DMLS
    /// load them.
    fn hosts(&self) -> Arc<RegisteredHosts> {
        let context = self.context();
        let snapshot = ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).unwrap();
        Arc::new(RegisteredHosts::load(&snapshot, &context))
    }

    /// Requires the installed registration to load as Claudine's one
    /// profile, in `format`, with no diagnostics.
    fn assert_loads_in(&self, format: u64) -> Arc<RegisteredHosts> {
        let hosts = self.hosts();
        assert!(hosts.diagnostics().is_empty(), "{:#?}", hosts.diagnostics());
        let profiles = &hosts.loaded().profiles;
        assert_eq!(profiles.len(), 1, "one profile");
        assert_eq!(profiles[0].host(), "claudine");
        assert_eq!(profiles[0].snapshot().format_version(), format);
        hosts
    }

    /// Every installed file of the output root, with its bytes.
    fn installed(&self) -> BTreeMap<PathBuf, Vec<u8>> {
        let mut files = BTreeMap::new();
        let mut pending = vec![output_root(&self.home())];
        while let Some(dir) = pending.pop() {
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    files.insert(path.clone(), std::fs::read(&path).unwrap());
                }
            }
        }
        files
    }

    /// Requires every installed inventory file to hold `inventory`'s bytes.
    fn assert_installed(&self, inventory: &RegistrationInventory) {
        for file in inventory.files() {
            let installed = std::fs::read(output_root(&self.home()).join(file.path())).unwrap();
            assert!(installed == file.bytes(), "{} holds the format {} bytes", file.path(), inventory.format_version());
        }
    }
}

fn write_default(path: &Path) -> claudine::error::Result<SaveOutcome> {
    initialize_config(path, ConfigScope::User, &ClaudineConfig::default(), &ClaudineConfig::default())
}

#[test]
fn registration_formats_setup_in_a_fresh_home_writes_format_3_and_keeps_it() {
    let fixture = Fixture::new();

    fixture.setup();

    assert_eq!(fixture.installed_format(), FRESH_FORMAT_VERSION);
    fixture.assert_installed(RegistrationInventory::claudine());
    let hosts = fixture.assert_loads_in(FRESH_FORMAT_VERSION);
    assert!(hosts.list_kind_names().is_empty(), "format 3 declares no list kind");
    assert!(hosts.loaded().profiles[0].markdown_sequence_states().is_none());

    let before = fixture.installed();
    let again = fixture.setup();
    assert!(matches!(again.publication, PublishOutcome::Current { .. }), "{:?}", again.publication);
    assert_eq!(fixture.installed(), before, "a retained format 3 installation is left byte for byte");
}

#[test]
fn registration_formats_explicit_publication_installs_format_4_with_the_sequence_list_kind() {
    let fixture = Fixture::new();
    fixture.setup();
    let inventory = RegistrationInventory::claudine_lists();

    let outcome = publish(&fixture.home(), inventory).unwrap();

    let written = &outcome.changes().expect("format 4 replaces format 3").written;
    assert_eq!(written, &[SEQUENCE_KIND_MEMBER.to_string(), "manifest.yaml".to_string()], "only the member and the manifest");
    assert_eq!(fixture.installed_format(), LIST_FORMAT_VERSION);
    fixture.assert_installed(inventory);
    let hosts = fixture.assert_loads_in(LIST_FORMAT_VERSION);
    let states = hosts.loaded().profiles[0].markdown_sequence_states().expect("format 4 publishes the state contract");
    assert_eq!(states.action_keys, claudine::composition::sequence::reserved::EXECUTABLE_KEYS);
    assert!(!states.task_option_keys.iter().any(|key| key == "name"));
    let row = &states.errors["composition.markdown_row_action"]["row"];
    assert!(row.optional);
    assert_eq!(row.value_type, darkmatter::config::registration::SequenceDetailType::Number);
    for (code, fields) in &states.errors {
        let declared = claudine::diagnostics::code_spec(code).unwrap();
        assert_eq!(fields.len(), declared.detail.len());
        assert!(declared.detail.iter().all(|&field| fields.contains_key(field)));
    }
    let [list] = hosts.loaded().profiles[0].list_kinds() else {
        panic!("one list kind: {:#?}", hosts.loaded().profiles[0].list_kinds())
    };
    assert_eq!(list.kind, "sequence");
    assert_eq!(list.source.path, SEQUENCE_KIND_MEMBER);
    assert_eq!(*list.rendering, sequence_list_rendering());
    assert!(hosts.list_kind_names().contains("sequence"));
    assert_eq!(hosts.list_kind(&list.source).map(|found| found.kind.as_str()), Some("sequence"));
}

#[test]
fn registration_formats_setup_after_format_4_keeps_it_and_repairs_a_member_in_it() {
    let fixture = Fixture::new();
    fixture.setup();
    publish(&fixture.home(), RegistrationInventory::claudine_lists()).unwrap();
    let before = fixture.installed();

    let again = fixture.setup();
    assert!(matches!(again.publication, PublishOutcome::Current { .. }), "{:?}", again.publication);
    assert_eq!(fixture.installed(), before, "setup leaves format 4 byte for byte");

    // A damaged member is rewritten from the format 4 inventory; the
    // manifest already lists its format 4 digest.
    let member = output_root(&fixture.home()).join(SEQUENCE_KIND_MEMBER);
    std::fs::write(&member, "kind: yaml-schema\n").unwrap();
    let repaired = fixture.setup();
    let written = &repaired.publication.changes().expect("the member is repaired").written;
    assert_eq!(written, &[SEQUENCE_KIND_MEMBER.to_string()]);
    assert_eq!(fixture.installed(), before);
    fixture.assert_loads_in(LIST_FORMAT_VERSION);
}

#[test]
fn registration_formats_a_format_3_only_reader_refuses_the_format_4_bundle() {
    let fixture = Fixture::new();
    fixture.setup();
    let inventory = RegistrationInventory::claudine_lists();

    // A format 3 reader cannot read a member's `list-rendering`: the same
    // members under a format 3 manifest are refused, located in that member,
    // and no Claudine profile loads.
    publish(&fixture.home(), &inventory.clone().with_format_version(FRESH_FORMAT_VERSION)).unwrap();
    let hosts = fixture.hosts();
    assert!(hosts.loaded().profiles.is_empty(), "nothing of the host loads");
    let diagnostics = hosts.diagnostics();
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic.file.ends_with(SEQUENCE_KIND_MEMBER)
            && diagnostic.message.contains("list-rendering")),
        "{diagnostics:#?}"
    );

    // A reader refuses a format it does not support before judging any
    // member, with its typed version: this Darkmatter for a future format,
    // as a format 3 only reader does for format 4.
    publish(&fixture.home(), &inventory.clone().with_format_version(LIST_FORMAT_VERSION + 1)).unwrap();
    let refusal = load_snapshot(&manifest_path(&fixture.home()), &fixture.context()).expect_err("an unsupported format is refused");
    assert_eq!(refusal.unsupported_format, Some(i128::from(LIST_FORMAT_VERSION + 1)), "{refusal:#?}");
    assert!(fixture.hosts().loaded().profiles.is_empty(), "nothing of the host loads");

}

#[test]
fn registration_formats_setup_refuses_a_newer_claudines_manifest_and_explicit_publication_replaces_it() {
    let fixture = Fixture::new();
    let newer = LIST_FORMAT_VERSION + 1;
    publish(&fixture.home(), &RegistrationInventory::claudine_lists().clone().with_format_version(newer)).unwrap();
    let before = fixture.installed();
    let config = fixture.home().join(".claudine/config.yaml");

    let refused = setup_claudine(&fixture.context(), ConfigScope::User, write_default);

    match refused {
        Err(SetupError::Publish { error: PublishError::NewerFormat { manifest, version }, changes }) => {
            assert_eq!((manifest, version), (manifest_path(&fixture.home()), i128::from(newer)));
            assert!(changes.describe(&fixture.home()).is_empty(), "{changes:?}");
        }
        other => panic!("setup refuses a newer format: {other:#?}"),
    }
    assert_eq!(fixture.installed(), before, "the manifest and every member are kept byte for byte");
    assert!(!config.exists(), "setup stopped before Claudine's configuration");

    // The user-requested publisher remains the replacement route.
    publish(&fixture.home(), RegistrationInventory::claudine_lists()).unwrap();
    assert_eq!(fixture.installed_format(), LIST_FORMAT_VERSION);
    fixture.assert_installed(RegistrationInventory::claudine_lists());
}

#[test]
fn registration_formats_setup_writes_format_3_over_an_older_unsupported_manifest() {
    let fixture = Fixture::new();
    publish(&fixture.home(), &RegistrationInventory::claudine().clone().with_format_version(2)).unwrap();

    fixture.setup();

    assert_eq!(fixture.installed_format(), FRESH_FORMAT_VERSION);
    fixture.assert_installed(RegistrationInventory::claudine());
    fixture.assert_loads_in(FRESH_FORMAT_VERSION);
}

#[test]
fn registration_formats_publication_in_either_format_keeps_unrelated_files() {
    let fixture = Fixture::new();
    fixture.setup();
    let root = output_root(&fixture.home());
    let unrelated = [(root.join("notes.txt"), "mine\n"), (root.join("schemas/extra.yaml"), "kind: schema\ntypes:\n    x: string\n")];
    for (path, text) in &unrelated {
        std::fs::write(path, text).unwrap();
    }

    publish(&fixture.home(), RegistrationInventory::claudine_lists()).unwrap();
    fixture.setup();
    assert_eq!(fixture.installed_format(), LIST_FORMAT_VERSION);
    publish(&fixture.home(), RegistrationInventory::claudine()).unwrap();
    assert_eq!(fixture.installed_format(), FRESH_FORMAT_VERSION);

    for (path, text) in &unrelated {
        assert_eq!(std::fs::read_to_string(path).unwrap(), *text, "{} is kept", path.display());
    }
}

/// An ordinary `kind: sequence` file, which every installed format validates
/// as Claudine's kind.
const STEPS: &str = "kind: sequence\nsequence:\n    - name: Alpha One\n    - name: Beta\n";

impl Fixture {
    /// Writes [`STEPS`] to `work/steps.yaml` and returns `md schema validate`'s
    /// verdict on it and what `{{ load_data('./steps.yaml') }}` in
    /// `work/read.md` returns, both with `hosts`, this home's registrations.
    fn judge_steps(&self, hosts: Arc<RegisteredHosts>) -> (bool, serde_json::Value) {
        let work = self.root.join("work");
        let steps = work.join("steps.yaml");
        std::fs::write(&steps, STEPS).unwrap();
        let outcome = DarkmatterSchemas::new(self.context().for_source(&steps))
            .with_registered_hosts(Arc::clone(&hosts))
            .validate_yaml_document(STEPS, &steps)
            .unwrap();
        let YamlOutcome::Validated(validation) = outcome else { panic!("validated: {outcome:?}") };
        assert_eq!(validation.route, Route::Kind("sequence".into()));

        let document = work.join("read.md");
        std::fs::write(&document, "{{ as_json([load_data('./steps.yaml')]) }}\n").unwrap();
        let options = ComposeOptions::new().with_source_file(&document).with_registered_hosts(hosts);
        let snapshot = RequestSnapshot::new(&work).with_home(Some(self.home())).with_env(HashMap::new());
        let request = ComposeRequest::prepare(options, &snapshot).expect("a request");
        let (composed, _) = Markdown::try_from(document.as_path()).unwrap().compose_with(&request).unwrap_or_else(|error| panic!("{error}"));
        let read: serde_json::Value = serde_json::from_str(composed.content().trim()).expect("JSON");
        (validation.report.valid, read[0].clone())
    }
}

/// An installed format 3 registration validates an ordinary `kind: sequence`
/// file, and `load_data` reads it as its authored mapping; format 4 also
/// renders it into rows.
#[test]
fn registration_formats_only_format_4_renders_a_sequence_file_in_load_data() {
    let fixture = Fixture::new();
    publish(&fixture.home(), RegistrationInventory::claudine()).unwrap();
    std::fs::write(fixture.home().join(".darkmatter.yaml"), format!("register:\n  - {MANIFEST_REFERENCE}\n")).unwrap();
    let hosts = fixture.assert_loads_in(FRESH_FORMAT_VERSION);

    let (valid, read) = fixture.judge_steps(hosts);
    assert!(valid, "format 3 validates the whole document");
    assert_eq!(read["kind"], serde_json::json!("sequence"), "the authored mapping: {read}");
    assert_eq!(read["sequence"][0]["name"], serde_json::json!("Alpha One"), "{read}");

    publish(&fixture.home(), RegistrationInventory::claudine_lists()).unwrap();
    let hosts = fixture.assert_loads_in(LIST_FORMAT_VERSION);

    let (valid, read) = fixture.judge_steps(hosts);
    assert!(valid, "format 4 validates the whole document too");
    let ids: Vec<&str> = read.as_array().expect("rows").iter().map(|row| row["id"].as_str().expect("an id")).collect();
    assert_eq!(ids, ["alpha-one", "beta"], "{read}");
}
