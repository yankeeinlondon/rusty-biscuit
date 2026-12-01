//! A format 4 registration's list kinds: a `kind: yaml-schema` member that
//! declares `list-rendering` loads into the registered host's list kinds
//! and the request's index of them, installed or embedded; format 3 refuses
//! the metadata; the checks that need the prepared `$schema` (the rows
//! property is declared with a list arm, exactly one kind is claimed) are
//! located at the metadata; and kind selection decides whether a document's
//! kind is a registered list (a higher-tier definition shadows it).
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
