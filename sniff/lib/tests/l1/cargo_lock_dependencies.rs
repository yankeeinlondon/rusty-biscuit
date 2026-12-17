//! `parse_cargo_lock_dependencies`: the strict dependency projection of a
//! real Cargo 1.98.1 lockfile, and one located error per invalid shape.
//!
//! Each invalid case alters one field or document shape of the control.

use std::path::Path;

use sniff::filesystem::repo::{
    CargoLockDependencyRef, CargoLockError, CargoLockPackageId, parse_cargo_lock_dependencies,
};

const CONTROL: &str = include_str!("../fixtures/lockfiles/cargo-1.98.1/workspace/Cargo.lock");
const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";

fn parse(text: &str) -> Result<sniff::filesystem::repo::CargoLockDependencies, CargoLockError> {
    parse_cargo_lock_dependencies(Path::new("Cargo.lock"), text.as_bytes())
}

fn id(name: &str, version: &str, source: Option<&str>) -> CargoLockPackageId {
    CargoLockPackageId { name: name.into(), version: version.into(), source: source.map(Into::into) }
}

/// The control with `from` replaced once by `to`.
fn altered(from: &str, to: &str) -> String {
    assert!(CONTROL.contains(from), "the control holds {from:?}");
    CONTROL.replacen(from, to, 1)
}

/// The location key and line of an error that must carry both.
fn located(error: &CargoLockError) -> (&str, usize) {
    let location = match error {
        CargoLockError::Syntax { location, .. }
        | CargoLockError::WrongType { location, .. }
        | CargoLockError::MissingField { location, .. }
        | CargoLockError::MalformedDependency { location, .. }
        | CargoLockError::DuplicateRecord { location, .. } => location,
        other => panic!("not a located shape error: {other:?}"),
    };
    (location.key.as_str(), location.line.expect("a line"))
}

#[test]
fn the_control_keeps_exact_identities_and_dependency_spellings() {
    let lock = parse(CONTROL).unwrap();

    let ids: Vec<_> = lock.records.iter().map(|record| record.id.clone()).collect();
    assert_eq!(
        ids,
        [
            id("alpha", "0.3.0", None),
            id("fixture-root", "0.1.0", None),
            id("hidden-tool", "0.1.0", None),
            id("itoa", "0.1.0", None),
            id("itoa", "1.0.18", Some(REGISTRY)),
            id("local-lib", "0.1.0", None),
        ]
    );
    let alpha = lock.record(&id("alpha", "0.3.0", None)).unwrap();
    let registry_itoa = CargoLockDependencyRef { name: "itoa".into(), version: Some("1.0.18".into()), source: None };
    assert_eq!(alpha.dependencies[1], registry_itoa);
    assert_eq!(lock.resolve(&registry_itoa), Some(&id("itoa", "1.0.18", Some(REGISTRY))));
    // A bare name is ambiguous between the two `itoa` records.
    let bare = CargoLockDependencyRef { name: "itoa".into(), version: None, source: None };
    assert_eq!(lock.resolve(&bare), None);
    // An omitted `dependencies` list is empty.
    assert!(lock.record(&id("hidden-tool", "0.1.0", None)).unwrap().dependencies.is_empty());
    assert_eq!(alpha.location.key, "package[0]");
}

#[test]
fn a_source_spelling_in_a_dependency_is_kept() {
    let text = altered("\"itoa 1.0.18\",", &format!("\"itoa 1.0.18 ({REGISTRY})\","));
    let lock = parse(&text).unwrap();
    let alpha = lock.record(&id("alpha", "0.3.0", None)).unwrap();
    assert_eq!(alpha.dependencies[1].source.as_deref(), Some(REGISTRY));
}

#[test]
fn an_omitted_package_array_has_no_records() {
    assert!(parse("version = 4\n").unwrap().records.is_empty());
}

#[test]
fn duplicate_keys_are_a_located_syntax_error() {
    let error = parse(&altered("name = \"hidden-tool\"\n", "name = \"hidden-tool\"\nname = \"again\"\n")).unwrap_err();
    assert!(matches!(error, CargoLockError::Syntax { .. }), "{error:?}");
    assert_eq!(located(&error).0, "");
}

#[test]
fn trailing_garbage_is_a_located_syntax_error() {
    let error = parse(&format!("{CONTROL}\nnot toml at all ]]\n")).unwrap_err();
    assert!(matches!(error, CargoLockError::Syntax { .. }), "{error:?}");
    assert!(located(&error).1 > CONTROL.lines().count(), "{error}");
}

#[test]
fn invalid_utf8_names_its_offset() {
    let mut bytes = CONTROL.as_bytes().to_vec();
    let at = CONTROL.find("alpha").unwrap();
    bytes[at] = 0xff;
    let error = parse_cargo_lock_dependencies(Path::new("Cargo.lock"), &bytes).unwrap_err();
    assert_eq!(error, CargoLockError::InvalidUtf8 { path: "Cargo.lock".into(), offset: at });
}

#[test]
fn a_package_value_of_the_wrong_kind_is_rejected() {
    let error = parse("version = 4\npackage = \"alpha\"\n").unwrap_err();
    assert!(matches!(error, CargoLockError::WrongType { found: "string", .. }), "{error:?}");
    let error = parse("version = 4\npackage = [\"alpha\"]\n").unwrap_err();
    assert!(matches!(&error, CargoLockError::WrongType { found: "string", expected: "a table", .. }), "{error:?}");
    assert_eq!(located(&error), ("package[0]", 2));
}

#[test]
fn a_missing_name_or_version_is_rejected_at_its_entry() {
    let error = parse(&altered("name = \"hidden-tool\"\n", "")).unwrap_err();
    assert!(matches!(error, CargoLockError::MissingField { .. }), "{error:?}");
    assert_eq!(located(&error).0, "package[2].name");
    let error = parse(&altered("version = \"0.3.0\"\n", "")).unwrap_err();
    assert_eq!(located(&error).0, "package[0].version");
}

#[test]
fn every_scalar_field_of_the_wrong_kind_is_rejected() {
    for (from, to, key) in [
        ("name = \"hidden-tool\"", "name = 7", "package[2].name"),
        ("version = \"0.3.0\"", "version = [\"0.3.0\"]", "package[0].version"),
        (&format!("source = \"{REGISTRY}\"") as &str, "source = true", "package[4].source"),
    ] {
        let error = parse(&altered(from, to)).unwrap_err();
        assert!(matches!(error, CargoLockError::WrongType { expected: "a string", .. }), "{to}: {error:?}");
        let (found_key, line) = located(&error);
        assert_eq!(found_key, key);
        assert!(line > 1);
    }
}

#[test]
fn a_dependencies_list_of_the_wrong_kind_is_rejected_whole_and_per_element() {
    let whole = parse(&altered("dependencies = [\n \"local-lib\",\n]", "dependencies = \"local-lib\"")).unwrap_err();
    assert!(matches!(whole, CargoLockError::WrongType { found: "string", .. }), "{whole:?}");
    assert_eq!(located(&whole).0, "package[1].dependencies");

    let element = parse(&altered("\"itoa 0.1.0\",", "7,")).unwrap_err();
    assert!(matches!(element, CargoLockError::WrongType { found: "integer", .. }), "{element:?}");
    assert_eq!(located(&element).0, "package[0].dependencies[0]");

    let malformed = parse(&altered("\"itoa 0.1.0\",", "\"itoa 0.1.0 registry\",")).unwrap_err();
    assert!(matches!(malformed, CargoLockError::MalformedDependency { .. }), "{malformed:?}");
    assert_eq!(located(&malformed).0, "package[0].dependencies[0]");
}

#[test]
fn a_record_written_twice_is_rejected() {
    let text = format!("{CONTROL}\n[[package]]\nname = \"local-lib\"\nversion = \"0.1.0\"\n");
    let error = parse(&text).unwrap_err();
    assert!(
        matches!(&error, CargoLockError::DuplicateRecord { id: dup, .. } if **dup == id("local-lib", "0.1.0", None)),
        "{error:?}"
    );
}
