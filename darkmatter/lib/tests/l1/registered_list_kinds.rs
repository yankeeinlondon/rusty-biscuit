//! A format 4 registration's list kinds: a `kind: yaml-schema` member that
//! declares `list-rendering` loads into the registered host's list kinds
//! and the request's index of them, installed or embedded; format 3 refuses
//! the metadata; the checks that need the prepared `$schema` (the rows
//! property is declared with a list arm, exactly one kind is claimed) are
//! located at the metadata; and kind selection decides whether a document's
//! kind is a registered list (a higher-tier definition shadows it).
//! `load_data` renders such a document into rows, reads it as data under a
//! format 3 registration or a schema-root shadow, and refuses it when two
//! registered definitions claim the kind.
//!
//! Field shapes of `list-rendering` are the shared member admission's
//! (`simplified-schema`'s `list_rendering_envelope.rs`); one of them is
//! repeated here to prove a refusal is located in the member file.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::host_fixtures::*;
use darkmatter::config::registration::bundle::VerifiedSnapshot;
use darkmatter::config::registration::{
    HOST_REGISTRATION_CODE, LoadedRegistrations, RegisteredHosts, RegistrationDiagnostic, load_embedded, md_owned_names,
};
use darkmatter::markdown::MarkdownError;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::lists::{ListError, ListErrorCode, ListHosts};
use darkmatter::markdown::schemas::{DarkmatterSchemas, Route, YamlOutcome};
use simplified_schema::member_envelope::ListRendering;
use simplified_schema::yaml_documents::{LoadedYamlDocument, RegisteredSource};

const HOST: &str = "../host/darkmatter-host.yaml";
const CREW_PATH: &str = "schemas/crew.yaml";

/// A list kind: `crew` documents keep their rows under `members`.
const CREW: &str = "\
kind: yaml-schema
$schema:
    kind: literal(crew; required)
    members: \"(string | { name: string(required) })[](required)\"
list-rendering:
    rows-property: members
    execution-keys: [prompt]
    reserved-keys: [run_id]
    execution-only-keys: [run_id]
    reserved-template-keys: [prompt]
";

fn crew_rendering() -> ListRendering {
    ListRendering {
        rows_property: "members".into(),
        execution_keys: vec!["prompt".into()],
        reserved_keys: vec!["run_id".into()],
        execution_only_keys: vec!["run_id".into()],
        reserved_template_keys: vec!["prompt".into()],
    }
}

/// `acme`, published in `format`, with `text` as its `crew` member.
fn bundle(format: u64, text: &str) -> Bundle {
    Bundle::acme().with_format(format).with_file(CREW_PATH, text)
}

fn installed(bundle: &Bundle) -> Fixture {
    let fixture = Fixture::new();
    fixture.install_bundle("host", bundle);
    fixture
}

/// The one refusal of a load that published nothing.
fn refused(loaded: &LoadedRegistrations) -> RegistrationDiagnostic {
    assert!(loaded.profiles.is_empty(), "nothing is published");
    let [diagnostic] = loaded.diagnostics.as_slice() else {
        panic!("one refusal: {:#?}", loaded.diagnostics);
    };
    assert_eq!(diagnostic.code, HOST_REGISTRATION_CODE, "{diagnostic:#?}");
    diagnostic.clone()
}

/// The 1-based line and column of the first `needle` in `text`.
fn position_of(text: &str, needle: &str) -> (usize, usize) {
    let offset = text.find(needle).unwrap_or_else(|| panic!("`{needle}` is in the text"));
    let before = &text[..offset];
    (before.matches('\n').count() + 1, before.len() - before.rfind('\n').map_or(0, |at| at + 1) + 1)
}

/// The refusal of the `crew` member `text` in a format 4 bundle: located in
/// the member at `needle`, with its message.
fn refused_member(text: &str, needle: &str) -> String {
    let fixture = installed(&bundle(4, text));
    let diagnostic = refused(&fixture.load());
    assert_eq!(diagnostic.file, fixture.path(&format!("host/{CREW_PATH}")), "{diagnostic:#?}");
    assert_eq!(diagnostic.line.zip(diagnostic.column), Some(position_of(text, needle)), "{diagnostic:#?}");
    diagnostic.message
}

fn crew_source(fixture: &Fixture) -> RegisteredSource {
    RegisteredSource { host: "acme".into(), path: CREW_PATH.into(), file: fixture.path(&format!("host/{CREW_PATH}")) }
}

#[test]
fn a_format_4_list_kind_loads_into_the_profile_and_the_request_index() {
    let fixture = installed(&bundle(4, CREW));
    let loaded = fixture.load();
    assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
    let profile = &loaded.profiles[0];
    assert_eq!(profile.snapshot().format_version(), 4);
    let [list] = profile.list_kinds() else { panic!("one list kind: {:#?}", profile.list_kinds()) };
    assert_eq!((list.kind.as_str(), list.source.clone(), list.rendering.as_ref()), ("crew", crew_source(&fixture), &crew_rendering()));
    // The definition is still an ordinary registered YAML kind.
    assert!(profile.yaml_kinds().iter().any(|definition| definition.definition().kinds() == ["crew"]));

    let hosts = fixture.hosts(&[HOST]);
    assert_eq!(hosts.list_kind_names(), &BTreeSet::from(["crew".to_string()]));
    assert_eq!(hosts.list_kind(&crew_source(&fixture)).map(|list| list.kind.as_str()), Some("crew"));
}

#[test]
fn an_ordinary_kind_in_format_4_and_every_kind_in_format_3_declare_no_list() {
    let ordinary = "kind: yaml-schema\n$schema:\n    kind: literal(crew; required)\n    members: string[](required)\n";
    for format in [3, 4] {
        let fixture = installed(&bundle(format, ordinary));
        let loaded = fixture.load();
        assert!(loaded.diagnostics.is_empty(), "{format}: {:#?}", loaded.diagnostics);
        assert!(loaded.profiles[0].list_kinds().is_empty(), "{format}");
        assert!(fixture.hosts(&[HOST]).list_kind_names().is_empty(), "{format}");
    }
}

/// A refusal of `list-rendering` itself is located at its value, as every
/// member field refusal is.
#[test]
fn format_3_refuses_list_rendering_at_its_value() {
    let fixture = installed(&bundle(3, CREW));
    let diagnostic = refused(&fixture.load());
    assert_eq!(diagnostic.file, fixture.path(&format!("host/{CREW_PATH}")));
    assert_eq!(diagnostic.line.zip(diagnostic.column), Some(position_of(CREW, "rows-property:")));
    assert!(diagnostic.message.contains("needs registration format 4"), "{}", diagnostic.message);
}

#[test]
fn list_rendering_on_another_member_kind_is_refused_at_its_value() {
    let library = "kind: schema\ntypes:\n    id: string\nlist-rendering: {}\n";
    let fixture = installed(&Bundle::acme().with_format(4).with_file("schemas/extra.yaml", library));
    let diagnostic = refused(&fixture.load());
    assert_eq!(diagnostic.file, fixture.path("host/schemas/extra.yaml"));
    assert_eq!(diagnostic.line.zip(diagnostic.column), Some(position_of(library, "{}")));
    assert!(diagnostic.message.contains("only a `yaml-schema` declares list metadata"), "{}", diagnostic.message);
}

#[test]
fn a_metadata_refusal_is_located_at_the_field_below_list_rendering() {
    let text = CREW.replace("execution-keys: [prompt]", "execution-keys: [prompt, prompt]");
    let message = refused_member(&text, "prompt]");
    assert!(message.contains("lists `prompt` twice"), "{message}");
    // A missing field is located at the mapping that lacks it.
    let text = CREW.replace("    rows-property: members\n", "");
    let message = refused_member(&text, "execution-keys:");
    assert!(message.contains("declares `rows-property`"), "{message}");
}

#[test]
fn the_rows_property_must_be_declared_with_a_list_arm() {
    let undeclared = CREW.replace("rows-property: members", "rows-property: crew");
    let message = refused_member(&undeclared, "crew\n    execution-keys");
    assert!(message.contains("names `crew`, which the definition's `$schema` does not declare"), "{message}");

    let scalar = CREW.replace("    members: \"(string | { name: string(required) })[](required)\"", "    members: string(required)");
    let message = refused_member(&scalar, "members\n    execution-keys");
    assert!(message.contains("does not declare as a list"), "{message}");

    // A list arm beside a scalar arm is a list declaration.
    let union = CREW.replace("    members: \"(string | { name: string(required) })[](required)\"", "    members: \"string | string[]\"");
    assert!(installed(&bundle(4, &union)).load().diagnostics.is_empty());
}

#[test]
fn a_list_definition_claims_exactly_one_kind() {
    let text = CREW.replace("kind: literal(crew; required)", "kind: enum(crew, team; required)");
    let message = refused_member(&text, "rows-property:");
    assert!(message.contains("claims exactly one kind; this one claims `crew`, `team`"), "{message}");
}

#[test]
fn kind_selection_decides_whether_a_document_is_a_registered_list() {
    let fixture = installed(&bundle(4, CREW));
    let hosts = fixture.hosts(&[HOST]);
    let list_of = |hosts: &Arc<RegisteredHosts>, text: &str| {
        let path = fixture.path("work/team.yaml");
        fixture.write("work/team.yaml", text);
        let document = LoadedYamlDocument::load(text, &path).unwrap();
        let contract = DarkmatterSchemas::new(fixture.repository(None).for_source(&path))
            .with_registered_hosts(Arc::clone(hosts))
            .prepare_yaml_contract(&document)
            .unwrap()
            .expect("a contract");
        contract.registered().and_then(|source| hosts.list_kind(source)).map(|list| list.kind.clone())
    };
    assert_eq!(list_of(&hosts, "kind: crew\nmembers: [ada]\n").as_deref(), Some("crew"));
    // The registered definition still judges the whole document.
    let path = fixture.path("work/team.yaml");
    let outcome = DarkmatterSchemas::new(fixture.repository(None).for_source(&path))
        .with_registered_hosts(Arc::clone(&hosts))
        .validate_yaml_document("kind: crew\nmembers: 3\n", &path)
        .unwrap();
    let YamlOutcome::Validated(validation) = outcome else { panic!("validated: {outcome:?}") };
    assert_eq!(validation.route, Route::Kind("crew".into()));
    assert!(!validation.report.valid);

    // A schema-root definition of the same kind shadows the registered list.
    fixture.write("work/schemas/crew.yaml", "kind: yaml-schema\n$schema:\n    kind: literal(crew; required)\n    members: string[]\n");
    assert_eq!(list_of(&hosts, "kind: crew\nmembers: [ada]\n"), None);
}

#[test]
fn an_embedded_format_4_bundle_carries_the_same_list_kind() {
    let bundle = bundle(4, CREW);
    let members: BTreeMap<String, Arc<[u8]>> =
        bundle.members.iter().map(|(path, text)| (path.clone(), Arc::from(text.as_bytes()))).collect();
    let snapshot = VerifiedSnapshot::from_embedded("acme", MANIFEST_NAME, bundle.manifest().as_bytes(), &members).expect("verifies");
    assert_eq!(snapshot.format_version(), 4);
    let profile = load_embedded(snapshot, md_owned_names(), &|_| None).expect("loads");
    let [list] = profile.list_kinds() else { panic!("one list kind") };
    assert_eq!((list.kind.as_str(), list.source.path.as_str(), list.rendering.as_ref()), ("crew", CREW_PATH, &crew_rendering()));

    // Format 3 bytes are refused the same way in memory.
    let three = self::bundle(3, CREW);
    let members: BTreeMap<String, Arc<[u8]>> =
        three.members.iter().map(|(path, text)| (path.clone(), Arc::from(text.as_bytes()))).collect();
    let snapshot = VerifiedSnapshot::from_embedded("acme", MANIFEST_NAME, three.manifest().as_bytes(), &members).expect("verifies");
    let refusals = load_embedded(snapshot, md_owned_names(), &|_| None).expect_err("refused");
    assert!(refusals.iter().any(|refusal| refusal.message.contains("needs registration format 4")), "{refusals:#?}");
}

/// What `{{ as_json([load_data('./team.yaml')]) }}` in `work/read.md` returns
/// when `work/team.yaml` holds `team`, composed in the repository `work/`
/// with `hosts` registered.
fn load_data_of(fixture: &Fixture, hosts: &Arc<RegisteredHosts>, team: &str) -> Result<serde_json::Value, MarkdownError> {
    load_data_with(fixture, team, |options| options.with_registered_hosts(Arc::clone(hosts)))
}

/// `load_data('./team.yaml')` of `team`, composed with the hosts `attach`
/// gives the options.
fn load_data_with(
    fixture: &Fixture,
    team: &str,
    attach: impl FnOnce(ComposeOptions) -> ComposeOptions,
) -> Result<serde_json::Value, MarkdownError> {
    fixture.write("work/team.yaml", team);
    let (markdown, context) =
        fixture.document(&fixture.repository(None), "work/read.md", "{{ as_json([load_data('./team.yaml')]) }}\n");
    let options = attach(
        ComposeOptions::new_with_context(ComposeContext::capture_for_content(&fixture.path("work"), ""))
            .with_source_file(fixture.path("work/read.md")),
    );
    let request = crate::request_support::request_in(options, context);
    let (composed, _) = markdown.compose_with(&request)?;
    let read: serde_json::Value = serde_json::from_str(composed.content().trim()).expect("JSON");
    Ok(read[0].clone())
}

const TEAM: &str = "kind: crew\nmembers:\n    - ada\n    - { name: Grace Hopper }\n";

#[test]
fn load_data_renders_a_registered_list_kind_into_rows() {
    let fixture = installed(&bundle(4, CREW));
    let rows = load_data_of(&fixture, &fixture.hosts(&[HOST]), TEAM).unwrap_or_else(|error| panic!("{error}"));
    let ids: Vec<&str> = rows.as_array().expect("rows").iter().map(|row| row["id"].as_str().expect("an id")).collect();
    assert_eq!(ids, ["ada", "grace-hopper"], "{rows}");
}

/// A registered list written with the built-in `list:` rows key (Claudine's
/// retired `kind: sequence` form) is refused at that key with both edits.
#[test]
fn load_data_advises_the_kinds_rows_property_for_rows_under_list() {
    let fixture = installed(&bundle(4, CREW));
    let error = load_data_of(&fixture, &fixture.hosts(&[HOST]), "kind: crew\nlist: [ada]\n").expect_err("refused");
    let list = ListError::find_in(&error).unwrap_or_else(|| panic!("a list error: {error:?}"));
    assert_eq!(
        (list.code(), list.property(), list.reason()),
        (ListErrorCode::InvalidRoot, "/list", Some(darkmatter::markdown::lists::ListReason::WrongRowsKey)),
    );
    assert_eq!(list.detail()["reason"], serde_json::json!("wrong_rows_key"));
    let message = list.to_string();
    assert!(message.contains("Rename `list:` to `members:`") && message.contains("set `kind: list`"), "{message}");
    // Control: the same mapping under a format 3 registration is data.
    let ordinary = CREW.split("list-rendering:").next().unwrap().to_string();
    let three = installed(&bundle(3, &ordinary));
    let read = load_data_of(&three, &three.hosts(&[HOST]), "kind: crew\nlist: [ada]\n").unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(read["list"][0], serde_json::json!("ada"), "{read}");
}

/// A registered list's `$state` slot resolves in the request that reads it.
#[test]
fn a_registered_list_state_slot_resolves_in_the_request() {
    let fixture = installed(&bundle(4, CREW));
    let team = "kind: crew\n$state:\n    name: \"enum({{ ['ada'] }})\"\nmembers:\n    - ada\n";
    let rows = load_data_of(&fixture, &fixture.hosts(&[HOST]), team).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(rows[0]["name"], serde_json::json!("ada"), "{rows}");
    let refused = load_data_of(&fixture, &fixture.hosts(&[HOST]), &team.replace("    - ada\n", "    - grace\n"))
        .expect_err("the resolved enum refuses grace");
    let list = ListError::find_in(&refused).unwrap_or_else(|| panic!("{refused}"));
    assert_eq!(list.code(), ListErrorCode::State, "{refused}");
}

/// Hosts attached for their list kinds alone render the same rows, and a
/// deferred handle loads them only for a read that meets a candidate kind:
/// a plain YAML read and a built-in list never do.
#[test]
fn deferred_list_hosts_load_only_when_a_read_meets_a_host_list_kind() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let fixture = installed(&bundle(4, CREW));
    let hosts = fixture.hosts(&[HOST]);
    let loads = Arc::new(AtomicUsize::new(0));
    let deferred = || {
        let (loads, hosts) = (Arc::clone(&loads), Arc::clone(&hosts));
        ListHosts::deferred("test:crew", move || {
            loads.fetch_add(1, Ordering::SeqCst);
            hosts
        })
    };

    let plain = load_data_with(&fixture, "members: [ada]\n", |options| options.with_list_hosts(deferred()))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(plain["members"][0], serde_json::json!("ada"), "{plain}");
    let builtin = load_data_with(&fixture, "kind: list\nlist: [ada]\n", |options| options.with_list_hosts(deferred()))
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(builtin[0]["id"], serde_json::json!("ada"), "{builtin}");
    assert_eq!(loads.load(Ordering::SeqCst), 0, "no read met a host list kind");

    let rows = load_data_with(&fixture, TEAM, |options| options.with_list_hosts(deferred()))
        .unwrap_or_else(|error| panic!("{error}"));
    let ids: Vec<&str> = rows.as_array().expect("rows").iter().map(|row| row["id"].as_str().expect("an id")).collect();
    assert_eq!(ids, ["ada", "grace-hopper"], "{rows}");
    assert_eq!(loads.load(Ordering::SeqCst), 1);
}

/// A format 3 registration of the same kind validates the whole document but
/// declares no list, so `load_data` returns the authored mapping.
#[test]
fn load_data_returns_the_mapping_of_a_kind_a_format_3_registration_declares() {
    let ordinary = CREW.split("list-rendering:").next().unwrap().to_string();
    let fixture = installed(&bundle(3, &ordinary));
    let hosts = fixture.hosts(&[HOST]);
    let read = load_data_of(&fixture, &hosts, TEAM).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(read["kind"], serde_json::json!("crew"), "{read}");
    assert_eq!(read["members"][0], serde_json::json!("ada"), "{read}");
}

/// A schema-root definition of the kind shadows the registered list, so
/// `load_data` reads the document as data.
#[test]
fn load_data_reads_a_kind_a_schema_root_shadows_as_data() {
    let fixture = installed(&bundle(4, CREW));
    fixture.write("work/schemas/crew.yaml", "kind: yaml-schema\n$schema:\n    kind: literal(crew; required)\n    members: unknown[]\n");
    let read = load_data_of(&fixture, &fixture.hosts(&[HOST]), TEAM).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(read["kind"], serde_json::json!("crew"), "the authored mapping: {read}");
}

/// Two registered hosts defining the list kind differently: the read is
/// refused at `/kind`, naming both definitions.
#[test]
fn load_data_refuses_a_list_kind_two_registered_definitions_claim() {
    let fixture = installed(&bundle(4, CREW));
    let mut beta = Bundle::acme_named("beta").with_format(4).with_file(CREW_PATH, &CREW.replace("[prompt]\n    reserved-keys", "[]\n    reserved-keys"));
    beta.version = "0.1.0".into();
    fixture.install_bundle("beta", &beta);
    let hosts = fixture.hosts(&[HOST, "../beta/darkmatter-host.yaml"]);
    assert!(hosts.diagnostics().is_empty(), "{:#?}", hosts.diagnostics());

    let error = load_data_of(&fixture, &hosts, TEAM).expect_err("competing definitions");

    let list = ListError::find_in(&error).unwrap_or_else(|| panic!("a list failure: {error}"));
    assert_eq!(list.code(), ListErrorCode::InvalidRoot, "{list:?}");
    let message = list.to_string();
    for definition in [fixture.path(&format!("host/{CREW_PATH}")), fixture.path(&format!("beta/{CREW_PATH}"))] {
        assert!(message.contains(&definition.display().to_string()), "{} is named: {message}", definition.display());
    }
}

// ── Kind precedence and its dependencies ───────────────────────────────────

/// A one-row `crew` roster: its rendered rows have one item, its authored
/// mapping two keys.
const ONE_ROW: &str = "kind: crew\nmembers: [ada]\n";

/// A schema-root definition of `crew` without list metadata.
const SHADOW: &str = "kind: yaml-schema\n$schema:\n    kind: literal(crew; required)\n    members: unknown[]\n";

fn entry(fixture: &Fixture, relative: &str) -> String {
    biscuit_file::to_forward_slash_string(&fixture.path(relative))
}

/// The read set of `load_data('./team.yaml')` over `team`, with the value.
fn read_with_read_set(fixture: &Fixture, team: &str) -> (serde_json::Value, Vec<String>) {
    let runtime = darkmatter::markdown::compose::expression::data::DataRuntime::new();
    let hosts = fixture.hosts(&[HOST]);
    let read = load_data_with(fixture, team, |options| {
        options.with_registered_hosts(Arc::clone(&hosts)).with_data_runtime(runtime.clone())
    })
    .unwrap_or_else(|error| panic!("{error}"));
    (read, runtime.read_set())
}

/// A shadowed kind is read as data, and the read set names what decided
/// it: the shadowing definition and the schema roots discovery listed,
/// an absent one included, so creating a definition there is a change.
#[test]
fn a_shadowed_read_records_the_definitions_and_roots_it_consulted() {
    let fixture = installed(&bundle(4, CREW));
    fixture.write("work/schemas/crew.yaml", SHADOW);
    let (read, read_set) = read_with_read_set(&fixture, ONE_ROW);
    assert_eq!(read["kind"], serde_json::json!("crew"), "the authored mapping: {read}");
    for expected in ["work/team.yaml", "work/schemas/crew.yaml", "work/schemas", "home/schemas"] {
        assert!(read_set.contains(&entry(&fixture, expected)), "{expected} in {read_set:?}");
    }
}

/// An unshadowed host list kind renders, and its read set still names the
/// roots its kind was decided over; a plain mapping with no candidate kind
/// discovers nothing.
#[test]
fn an_unshadowed_read_records_its_roots_and_a_plain_read_discovers_nothing() {
    let fixture = installed(&bundle(4, CREW));
    let (rows, read_set) = read_with_read_set(&fixture, ONE_ROW);
    assert_eq!(rows[0]["id"], serde_json::json!("ada"), "{rows}");
    assert!(read_set.contains(&entry(&fixture, "work/schemas")), "{read_set:?}");

    let (plain, read_set) = read_with_read_set(&fixture, "kind: other\nmembers: [ada]\n");
    assert_eq!(plain["kind"], serde_json::json!("other"), "{plain}");
    assert_eq!(read_set, vec![entry(&fixture, "work/team.yaml")], "no kind discovery");
}

/// `count`'s minimum length is the length of what the slot's
/// `load_data('./team.yaml')` returns: one rendered row, or the two keys of
/// the authored mapping. `count` is one character long, and `granted`
/// (relative to `work/`) are the reads the user's permissions allow.
fn slot_outcome(fixture: &Fixture, granted: &[&str]) -> Result<(), MarkdownError> {
    crate::slot_support::write_user_permissions(&fixture.path("home"), granted);
    fixture.write("work/team.yaml", ONE_ROW);
    let (markdown, context) = fixture.document(
        &fixture.repository(None),
        "work/slot.md",
        "---\n$schema:\n    count: \"string(min({{ length(load_data('./team.yaml')) }}))\"\ncount: a\n---\n\nBody.\n",
    );
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&fixture.path("work"), ""))
        .with_source_file(fixture.path("work/slot.md"))
        .with_registered_hosts(fixture.hosts(&[HOST]));
    markdown.compose_with(&crate::request_support::request_in(options, context)).map(|_| ())
}

fn error_codes(error: &MarkdownError) -> Vec<String> {
    darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error).into_iter().map(|record| record.code).collect()
}

/// A schema slot decides the kind over every tier, as composition does: an
/// unshadowed roster renders one row (minimum length one), a granted shadow
/// keeps the two-key mapping (minimum length two), and a shadow the slot
/// may not read refuses the read instead of rendering.
#[test]
fn a_slot_read_honors_a_shadow_or_refuses_without_its_grant() {
    let fixture = installed(&bundle(4, CREW));
    slot_outcome(&fixture, &["./team.yaml"]).unwrap_or_else(|error| panic!("one row: {error}"));

    fixture.write("work/schemas/crew.yaml", SHADOW);
    let error = slot_outcome(&fixture, &["./team.yaml", "./schemas/crew.yaml"]).expect_err("two keys");
    assert!(error.to_string().contains("did not satisfy the schema"), "{error} {:?}", error_codes(&error));

    let error = slot_outcome(&fixture, &["./team.yaml"]).expect_err("the shadow is not granted");
    assert_eq!(error_codes(&error), ["dm.schema.slot_approval_required"], "{error}");
}

/// A built-in `kind: list` is decided before any host or schema root is
/// consulted: its read set names the list alone.
#[test]
fn a_builtin_list_is_decided_before_discovery() {
    let fixture = installed(&bundle(4, CREW));
    fixture.write("work/schemas/crew.yaml", SHADOW);
    let (rows, read_set) = read_with_read_set(&fixture, "kind: list\nlist: [ada]\n");
    assert_eq!(rows[0]["id"], serde_json::json!("ada"), "{rows}");
    assert_eq!(read_set, vec![entry(&fixture, "work/team.yaml")], "{read_set:?}");
}
