//! Whole-YAML validation of list documents: the built-in `kind: list` and a
//! registered host's list kind get the shared structural list checks as
//! typed `dm.list.*` findings beside the selected definition's verdict,
//! located in the text as written, without reading or evaluating anything a
//! declaration names; a generic schema problem at a finding's pointer is not
//! repeated, but a removed key outranks the list kind's reservation of it.
//!
//! Every document is written under the fixture's temporary `work/` folder
//! and judged in a context built from it.

use std::sync::Arc;

use crate::host_fixtures::*;
use darkmatter::config::registration::RegisteredHosts;
use darkmatter::markdown::lists::{ListErrorCode, ListReason};
use darkmatter::markdown::schemas::{DarkmatterSchemas, Route, YamlOutcome, YamlValidation};

const HOST: &str = "../host/darkmatter-host.yaml";

/// A registered list kind: `crew` documents keep their rows under
/// `members`, and a row may not author `run_id`.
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

/// `text` written as `work/roster.yaml` and validated in its own context,
/// with `hosts` attached when given.
fn validate_with(fixture: &Fixture, hosts: Option<&Arc<RegisteredHosts>>, text: &str) -> YamlValidation {
    fixture.write("work/roster.yaml", text);
    let path = fixture.path("work/roster.yaml");
    let mut schemas = DarkmatterSchemas::new(fixture.repository(None).for_source(&path));
    if let Some(hosts) = hosts {
        schemas = schemas.with_registered_hosts(Arc::clone(hosts));
    }
    match schemas.validate_yaml_document(text, &path).expect("the document is judged") {
        YamlOutcome::Validated(validation) => validation,
        YamlOutcome::NoSchema => panic!("a list document selects its kind"),
    }
}

fn validate(text: &str) -> YamlValidation {
    validate_with(&Fixture::new(), None, text)
}

/// Each finding as `(code, pointer, reason)`, in report order.
fn findings(validation: &YamlValidation) -> Vec<(ListErrorCode, String, Option<ListReason>)> {
    validation.list_findings.iter().map(|error| (error.code(), error.property().to_string(), error.reason())).collect()
}

/// The 1-based line and column of the first `needle` in `text`.
fn position_of(text: &str, needle: &str) -> (u32, u32) {
    let offset = text.find(needle).unwrap_or_else(|| panic!("`{needle}` is in the text"));
    let before = &text[..offset];
    let line = before.matches('\n').count() + 1;
    let column = offset - before.rfind('\n').map_or(0, |at| at + 1) + 1;
    (u32::try_from(line).unwrap(), u32::try_from(column).unwrap())
}

/// The position of the only finding at `pointer`.
fn finding_position(validation: &YamlValidation, pointer: &str) -> Option<(u32, u32)> {
    let finding = validation.list_findings.iter().find(|error| error.property() == pointer).expect("a finding at the pointer");
    validation.list_finding_position(finding)
}

#[test]
fn a_valid_list_has_no_findings_and_reads_nothing_its_declarations_name() {
    // `$state` names a file that does not exist and a template calls
    // `load_data`: validation is passive, so neither is judged.
    let validation = validate(
        "kind: list\ntitle: Terminals\n$state: ./absent-state.yaml\ntemplate:\n    file: \"{{ load_data('./absent.yaml') }}\"\nlist:\n    - WezTerm\n    - name: Kitty\n      url: null\n",
    );
    assert_eq!(validation.route, Route::Kind("list".into()));
    assert!(validation.report.valid, "{:#?}", validation.report.problems);
    assert!(validation.list_findings.is_empty(), "{:#?}", validation.list_findings);
}

#[test]
fn an_unknown_root_key_is_one_finding_at_its_key_and_the_schema_problem_is_not_repeated() {
    let text = "kind: list\ncolour: red\nlist: [ada]\n";
    let validation = validate(text);
    assert_eq!(findings(&validation), [(ListErrorCode::InvalidRoot, "/colour".into(), Some(ListReason::UnknownKey))]);
    assert!(validation.report.problems.is_empty(), "the closed root's problem is the finding's: {:#?}", validation.report.problems);
    assert!(!validation.report.valid);
    assert_eq!(finding_position(&validation, "/colour"), Some(position_of(text, "colour")));
    let range = validation.list_finding_range(&validation.list_findings[0]).expect("located");
    assert_eq!(&text[range], "colour");
}

#[test]
fn the_rows_property_must_be_a_written_array() {
    let missing = validate("kind: list\ntitle: none\n");
    assert_eq!(findings(&missing), [(ListErrorCode::InvalidRoot, "/list".into(), Some(ListReason::Missing))]);
    assert!(missing.report.problems.is_empty(), "{:#?}", missing.report.problems);
    // A missing value is located at the mapping that lacks it.
    assert_eq!(finding_position(&missing, "/list"), Some((1, 1)));

    let null = validate("kind: list\nlist:\n");
    assert_eq!(findings(&null), [(ListErrorCode::InvalidRoot, "/list".into(), Some(ListReason::Null))]);
    assert!(null.report.problems.is_empty(), "{:#?}", null.report.problems);

    let text = "kind: list\nlist: 3\n";
    let wrong = validate(text);
    assert_eq!(findings(&wrong), [(ListErrorCode::InvalidRoot, "/list".into(), Some(ListReason::WrongType))]);
    assert_eq!(finding_position(&wrong, "/list"), Some(position_of(text, "3")));
}

#[test]
fn bad_rows_among_good_ones_are_each_located() {
    let text = "kind: list\nlist:\n    - ada\n    - null\n    - 5\n    - name: bo\n";
    let validation = validate(text);
    assert_eq!(
        findings(&validation),
        [
            (ListErrorCode::InvalidRow, "/list/1".into(), Some(ListReason::Null)),
            (ListErrorCode::InvalidRow, "/list/2".into(), Some(ListReason::WrongType)),
        ]
    );
    assert_eq!(validation.list_findings[0].row(), Some(2));
    assert_eq!(finding_position(&validation, "/list/1"), Some(position_of(text, "null")));
    assert_eq!(finding_position(&validation, "/list/2"), Some(position_of(text, "5")));
    assert!(!validation.report.valid);
}

#[test]
fn a_row_name_must_be_a_nonblank_string() {
    let text = "kind: list\nlist:\n    - \"  \"\n    - name: 3\n    - name: null\n";
    let validation = validate(text);
    assert_eq!(
        findings(&validation),
        [
            (ListErrorCode::InvalidName, "/list/0".into(), Some(ListReason::Blank)),
            (ListErrorCode::InvalidName, "/list/1/name".into(), Some(ListReason::WrongType)),
            (ListErrorCode::InvalidName, "/list/2/name".into(), Some(ListReason::Null)),
        ]
    );
    assert_eq!(finding_position(&validation, "/list/1/name"), Some(position_of(text, "3")));
}

#[test]
fn a_missing_name_is_a_finding_only_when_no_template_supplies_one() {
    let text = "kind: list\nlist:\n    - url: https://example.com\n";
    let validation = validate(text);
    assert_eq!(findings(&validation), [(ListErrorCode::InvalidName, "/list/0/name".into(), Some(ListReason::Missing))]);
    // At the row mapping that lacks it.
    assert_eq!(finding_position(&validation, "/list/0/name"), Some(position_of(text, "url")));

    let templated = validate("kind: list\ntemplate:\n    name: \"{{ url }}\"\nlist:\n    - url: https://example.com\n");
    assert!(templated.list_findings.is_empty(), "{:#?}", templated.list_findings);
    assert!(templated.report.valid);
}

#[test]
fn a_reserved_key_is_refused_in_a_row_and_in_the_template_even_when_null() {
    let text = "kind: list\ntemplate:\n    index: null\nlist:\n    - name: ada\n      id: custom\n";
    let validation = validate(text);
    assert_eq!(
        findings(&validation),
        [
            (ListErrorCode::ReservedField, "/template/index".into(), Some(ListReason::Generated)),
            (ListErrorCode::ReservedField, "/list/0/id".into(), Some(ListReason::Generated)),
        ]
    );
    // A refused key is located at the key itself.
    let range = validation.list_finding_range(&validation.list_findings[1]).expect("located");
    assert_eq!(&text[range], "id");
    assert_eq!(finding_position(&validation, "/template/index"), Some(position_of(text, "index")));
}

#[test]
fn an_empty_list_still_has_its_declarations_checked() {
    let text = "kind: list\ntemplate: 3\n$state: \"  \"\n$schema: [ada]\nlist: []\n";
    let validation = validate(text);
    assert_eq!(
        findings(&validation),
        [
            (ListErrorCode::InvalidDeclaration, "/template".into(), Some(ListReason::WrongType)),
            (ListErrorCode::InvalidDeclaration, "/$state".into(), Some(ListReason::Blank)),
            (ListErrorCode::InvalidDeclaration, "/$schema".into(), Some(ListReason::WrongType)),
        ]
    );
    assert!(validation.report.problems.is_empty(), "each generic problem is a finding's: {:#?}", validation.report.problems);
    assert_eq!(finding_position(&validation, "/template"), Some(position_of(text, "3")));

    let shapes = validate("kind: list\ntemplate: null\n$state: []\nlist: []\n");
    assert_eq!(
        findings(&shapes),
        [
            (ListErrorCode::InvalidDeclaration, "/template".into(), Some(ListReason::Null)),
            (ListErrorCode::InvalidDeclaration, "/$state".into(), Some(ListReason::Missing)),
        ]
    );
    // An empty union is located at its value, not its parent.
    assert_eq!(finding_position(&shapes, "/$state"), Some((3, 9)));

    let shell = validate("kind: list\ntemplate:\n    when: \"$(date)\"\nlist: []\n");
    assert_eq!(findings(&shell), [(ListErrorCode::TemplateShell, "/template/when".into(), Some(ListReason::Invalid))]);
}

#[test]
fn a_schema_problem_at_another_pointer_is_kept() {
    // Validation is soft, so a scalar `title` would convert; `metadata`
    // cannot.
    let text = "kind: list\nmetadata: 5\ncolour: red\nlist: [ada]\n";
    let validation = validate(text);
    assert_eq!(findings(&validation), [(ListErrorCode::InvalidRoot, "/colour".into(), Some(ListReason::UnknownKey))]);
    let paths: Vec<&str> = validation.report.problems.iter().map(|problem| problem.path.as_str()).collect();
    assert_eq!(paths, ["/metadata"], "{:#?}", validation.report.problems);
}

#[test]
fn a_registered_list_kind_gets_the_row_checks_beside_its_definition() {
    let fixture = Fixture::new();
    fixture.install_bundle("host", &Bundle::acme().with_format(4).with_file("schemas/crew.yaml", CREW));
    let hosts = fixture.hosts(&[HOST]);
    let text = "kind: crew\nmembers:\n    - ada\n    - null\n    - name: bo\n      run_id: 7\n";
    let validation = validate_with(&fixture, Some(&hosts), text);
    assert_eq!(validation.route, Route::Kind("crew".into()));
    assert_eq!(
        findings(&validation),
        [
            (ListErrorCode::InvalidRow, "/members/1".into(), Some(ListReason::Null)),
            (ListErrorCode::ReservedField, "/members/2/run_id".into(), Some(ListReason::Reserved)),
        ]
    );
    assert!(
        validation.report.problems.iter().all(|problem| problem.path != "/members/1"),
        "the definition's problem at the null row is the finding's: {:#?}",
        validation.report.problems
    );
    assert!(!validation.report.valid);

    // The definition's own verdict stands where the list checks say nothing.
    let schema_only = validate_with(&fixture, Some(&hosts), "kind: crew\nmembers: [ada]\nextra: 1\n");
    assert!(schema_only.list_findings.is_empty(), "{:#?}", schema_only.list_findings);

    // A schema-root definition of the same kind shadows the registered list.
    fixture.write("work/schemas/crew.yaml", "kind: yaml-schema\n$schema:\n    kind: literal(crew; required)\n    members: unknown[]\n");
    let shadowed = validate_with(&fixture, Some(&hosts), text);
    assert!(shadowed.list_findings.is_empty(), "{:#?}", shadowed.list_findings);
}

#[test]
fn rows_under_the_builtin_list_key_advise_the_kinds_rows_property_at_that_key() {
    // A host list written as `list:` (Claudine's retired `kind: sequence`
    // form): one finding at the authored key with both edits, and the
    // definition's missing-`members` problem is that finding's.
    let fixture = Fixture::new();
    fixture.install_bundle("host", &Bundle::acme().with_format(4).with_file("schemas/crew.yaml", CREW));
    let hosts = fixture.hosts(&[HOST]);
    let text = "kind: crew\nlist: [ada]\n";
    let validation = validate_with(&fixture, Some(&hosts), text);
    assert_eq!(findings(&validation), [(ListErrorCode::InvalidRoot, "/list".into(), Some(ListReason::WrongRowsKey))]);
    let message = validation.list_findings[0].to_string();
    assert!(message.contains("Rename `list:` to `members:`") && message.contains("set `kind: list`"), "{message}");
    assert_eq!(finding_position(&validation, "/list"), Some(position_of(text, "list:")));
    assert!(validation.report.problems.is_empty(), "{:#?}", validation.report.problems);
    assert!(!validation.report.valid);

    // Control: the kind's own rows property written beside `list:` is not
    // the retired form.
    let both = validate_with(&fixture, Some(&hosts), "kind: crew\nmembers: [ada]\nlist: [bo]\n");
    assert!(both.list_findings.is_empty(), "{:#?}", both.list_findings);
}

#[test]
fn a_removed_key_the_list_kind_also_reserves_keeps_its_removal() {
    // A host reserves its retired row keys and its definition declares them
    // `removed(…)`: the removal names the replacement, so it is the one
    // report, and the reservation of the same key adds nothing.
    let crew = "\
kind: yaml-schema
$schema:
    kind: literal(crew; required)
    members: \"member[](required)@./member.yaml\"
list-rendering:
    rows-property: members
    execution-keys: []
    reserved-keys: [run_id, setup]
    execution-only-keys: [run_id]
    reserved-template-keys: []
";
    let fixture = Fixture::new();
    let member = "kind: schema\ntypes:\n    member:\n        name: string(required)\n        setup: \"removed(use a side effect)\"\n";
    let bundle = Bundle::acme().with_format(4).with_file("schemas/crew.yaml", crew).with_file("schemas/member.yaml", member);
    fixture.install_bundle("host", &bundle);
    let hosts = fixture.hosts(&[HOST]);
    assert!(hosts.diagnostics().is_empty(), "{:#?}", hosts.diagnostics());
    let text = "kind: crew\nmembers:\n    - name: ada\n      setup: null\n    - name: bo\n      run_id: 7\n";
    let validation = validate_with(&fixture, Some(&hosts), text);
    assert_eq!(validation.route, Route::Kind("crew".into()));
    assert_eq!(findings(&validation), [(ListErrorCode::ReservedField, "/members/1/run_id".into(), Some(ListReason::Reserved))]);
    let removed: Vec<_> = validation
        .report
        .problems
        .iter()
        .filter(|problem| problem.code == simplified_schema::ValidationProblemCode::RemovedKey)
        .map(|problem| (problem.path.as_str(), problem.offending_properties.clone()))
        .collect();
    assert_eq!(removed, [("/members/0", vec!["setup".to_string()])], "{:#?}", validation.report.problems);
    assert!(!validation.report.valid);
}

/// Control: whole-YAML validation judges a declaration's slot as written and
/// never evaluates it; the file its slot names is not read.
#[test]
fn a_slot_in_a_declaration_is_never_evaluated() {
    let fixture = Fixture::new();
    let text = "kind: list\n$state:\n    name: \"enum({{ load_data('./names.json') }})\"\n$schema:\n    app: \"enum({{ ['WezTerm'] }})\"\nlist:\n    - WezTerm\n";
    let validation = validate_with(&fixture, None, text);
    assert!(validation.list_findings.is_empty(), "{:#?}", validation.list_findings);
    assert!(validation.report.valid, "{:#?}", validation.report);
}

/// A malformed field of an inline `$state` or `$schema` is one typed finding
/// at that field, even with no rows, and the definition's generic problem
/// on the carrier is not repeated beside it.
#[test]
fn a_malformed_inline_declaration_field_is_one_finding_at_the_field() {
    let text = "kind: list\n$state:\n    title: string\n    name: \"number(min(\"\n$schema:\n    topic: \"string(\"\nlist: []\n";
    let validation = validate(text);
    assert_eq!(
        findings(&validation),
        [
            (ListErrorCode::InvalidDeclaration, "/$state/name".into(), Some(ListReason::Invalid)),
            (ListErrorCode::InvalidDeclaration, "/$schema/topic".into(), Some(ListReason::Invalid)),
        ]
    );
    assert!(validation.report.problems.is_empty(), "{:#?}", validation.report.problems);
    assert!(!validation.report.valid);
    assert_eq!(finding_position(&validation, "/$state/name"), Some(position_of(text, "\"number")));
    assert_eq!(finding_position(&validation, "/$schema/topic"), Some(position_of(text, "\"string(")));

    // Control: well-formed declarations, one of them open, have no finding.
    let valid = validate("kind: list\n$state:\n    name: string(required)\n$schema: {}\nlist: []\n");
    assert!(valid.list_findings.is_empty() && valid.report.valid, "{:#?}", valid.report);
}

/// Each bad arm of a `$state` union is one finding at that arm, for the
/// built-in and a registered list kind; a malformed field of a mapping arm
/// is its own finding beside a bad arm.
#[test]
fn each_bad_union_arm_is_one_finding_at_the_arm() {
    let fixture = Fixture::new();
    fixture.install_bundle("host", &Bundle::acme().with_format(4).with_file("schemas/crew.yaml", CREW));
    let hosts = fixture.hosts(&[HOST]);
    for (hosts, prefix) in [(None, "kind: list\nlist: [ada]\n"), (Some(&hosts), "kind: crew\nmembers: [ada]\n")] {
        for (state, expected) in [
            ("[{name: string}, 12]", vec![("/$state/1", ListReason::WrongType)]),
            ("[null, 12]", vec![("/$state/0", ListReason::Null), ("/$state/1", ListReason::WrongType)]),
            ("[{name: \"string(\"}, 12]", vec![("/$state/0/name", ListReason::Invalid), ("/$state/1", ListReason::WrongType)]),
        ] {
            let text = format!("{prefix}$state: {state}\n");
            let validation = validate_with(&fixture, hosts, &text);
            let expected: Vec<_> = expected
                .into_iter()
                .map(|(pointer, reason)| (ListErrorCode::InvalidDeclaration, pointer.to_string(), Some(reason)))
                .collect();
            assert_eq!(findings(&validation), expected, "{text}");
            assert!(
                validation.report.problems.iter().all(|problem| !problem.path.starts_with("/$state")),
                "{text}: the carrier's generic problem is the findings': {:#?}",
                validation.report.problems
            );
            assert!(!validation.report.valid);
        }
    }
}

/// Passive validation never follows a `$schema` reference: a list naming a
/// root-union file is not refused here; composition refuses it.
#[test]
fn a_referenced_requirement_union_is_left_to_composition() {
    let fixture = Fixture::new();
    fixture.write("work/union.yaml", "kind: schema\n$schema:\n    - topic: string(required)\n    - subject: string(required)\n");
    let validation = validate_with(&fixture, None, "kind: list\n$schema: ./union.yaml\nlist: []\n");
    assert!(validation.list_findings.is_empty(), "{:#?}", validation.list_findings);
    assert!(validation.report.valid, "{:#?}", validation.report);
}

#[test]
fn the_builtin_list_loader_admits_one_yaml_document_and_preserves_null() {
    let fixture = Fixture::new();
    let path = fixture.path("work/roster.yaml");
    let schemas = DarkmatterSchemas::new(fixture.repository(None).for_source(&path));
    let valid = "kind: list\nlist: []\n";
    assert!(matches!(schemas.validate_yaml_document(valid, &path).unwrap(), YamlOutcome::Validated(value) if value.report.valid));
    for text in [
        "kind: list\nlist: []\nlist: [one]\n",
        "kind: list\nlist: []\n]\n",
        "kind: list\nlist: []\n---\nkind: list\nlist: [one]\n",
    ] {
        assert!(matches!(schemas.validate_yaml_document(text, &path), Err(simplified_schema::SchemaError::SchemaDocument { .. })), "{text}");
    }
    let YamlOutcome::Validated(null) = schemas.validate_yaml_document("kind: list\nlist:\n", &path).unwrap() else {
        panic!("built-in list selected");
    };
    assert_eq!(findings(&null), [(ListErrorCode::InvalidRoot, "/list".into(), Some(ListReason::Null))]);
}

#[test]
fn list_declarations_keep_absent_and_empty_mappings_distinct_from_null() {
    let fixture = Fixture::new();
    let path = fixture.path("work/roster.yaml");
    let schemas = DarkmatterSchemas::new(fixture.repository(None).for_source(&path));
    for (declaration, expected) in [("", None), ("{}", None), ("null", Some(ListReason::Null)), ("true", Some(ListReason::WrongType))] {
        for key in ["template", "$state", "$schema"] {
            let prefix = if declaration.is_empty() { String::new() } else { format!("{key}: {declaration}\n") };
            let content = format!("kind: list\n{prefix}list: []\n");
            let YamlOutcome::Validated(validation) = schemas.validate_yaml_document(&content, &path).unwrap() else {
                panic!("list selected");
            };
            if let Some(reason) = expected {
                assert_eq!(findings(&validation), [(ListErrorCode::InvalidDeclaration, format!("/{key}"), Some(reason))], "{content}");
                assert!(finding_position(&validation, &format!("/{key}")).is_some());
            } else {
                assert!(validation.report.valid, "{content}: {:?}", validation.report);
            }
        }
    }
}
