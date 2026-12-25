use super::*;
use crate::report::{ConfigChangeKind as K, DiagnosticCode as D, ValueType as T};

const SECRET: &str = "s3cr3t-sentinel-value";

fn compare(format: ConfigFormat, old: Option<&str>, new: Option<&str>) -> (Vec<ConfigChange>, Findings) {
    let path = GitPath::from("conf/file");
    let cache = ParseCache::new();
    let mut findings = Findings::default();
    let compared = compare_file(
        old.map(|text| (&path, text.as_bytes())),
        new.map(|text| (&path, text.as_bytes())),
        format,
        &cache,
        &mut findings,
    );
    (compared.changes, findings)
}

fn keyed(changes: &[ConfigChange]) -> Vec<(Vec<&str>, K)> {
    let mut out: Vec<_> = changes
        .iter()
        .map(|change| (change.key.iter().map(String::as_str).collect(), change.change))
        .collect();
    out.sort();
    out
}

fn codes(findings: &Findings) -> Vec<D> {
    let mut codes: Vec<D> = findings.diagnostics.iter().map(|diagnostic| diagnostic.code).collect();
    codes.sort();
    codes
}

fn assert_no_secret(changes: &[ConfigChange], findings: &Findings) {
    let text = format!(
        "{}{}{}",
        serde_json::to_string(changes).expect("serialize changes"),
        serde_json::to_string(&findings.limits).expect("serialize limits"),
        serde_json::to_string(&findings.diagnostics).expect("serialize diagnostics"),
    );
    assert!(!text.contains(SECRET), "sentinel leaked: {text}");
}

/// The file is malformed on one side: located diagnostic, one limit, no changes.
fn assert_malformed(format: ConfigFormat, bad: &str, code: D) {
    let valid = if format == ConfigFormat::Toml { "a = 1\n" } else { "{}" };
    let (changes, findings) = compare(format, Some(valid), Some(bad));
    assert!(changes.is_empty(), "{changes:?}");
    assert!(codes(&findings).contains(&code), "{:?} lacks {code:?}", findings.diagnostics);
    assert!(findings.diagnostics.iter().all(|d| d.operation == Analysis::Config && d.side == Some(SideOrBoth::New)));
    assert_eq!(findings.limits.len(), 1);
    assert_eq!(findings.limits[0].code, LimitCode::StructuredComparisonUnavailable);
    assert_eq!(findings.limits[0].side, Some(SideOrBoth::New));
    assert_no_secret(&changes, &findings);
}

#[test]
fn config_format_for_matches_suffixes_case_insensitively() {
    assert_eq!(format_for(b"a/b.TOML"), Some(ConfigFormat::Toml));
    assert_eq!(format_for(b"Cargo.lock"), Some(ConfigFormat::Toml));
    assert_eq!(format_for(b"x/Cargo.lock"), Some(ConfigFormat::Toml));
    assert_eq!(format_for(b"cargo.lock"), None);
    assert_eq!(format_for(b"p.Json"), Some(ConfigFormat::Json));
    assert_eq!(format_for(b"p.yml"), Some(ConfigFormat::Yaml));
    assert_eq!(format_for(b"p.YAML"), Some(ConfigFormat::Yaml));
    assert_eq!(format_for(b".yml"), None);
    assert_eq!(format_for(b"dir.toml/readme.md"), None);
    assert_eq!(format_for(b"x.json5"), None);
}

#[test]
fn config_toml_literal_dotted_keys_differ_from_nested_keys() {
    let (changes, _) = compare(ConfigFormat::Toml, Some("\"service.timeout\" = 1\n"), Some("service.timeout = 1\n"));
    assert_eq!(
        keyed(&changes),
        vec![(vec!["service"], K::Added), (vec!["service.timeout"], K::Removed)]
    );
}

#[test]
fn config_key_reordering_is_bytes_only() {
    for (format, old, new) in [
        (ConfigFormat::Toml, "a = 1\nb = 2\n", "b = 2\na = 1\n"),
        (ConfigFormat::Json, r#"{"a":1,"b":{"c":2,"d":3}}"#, r#"{"b":{"d":3,"c":2},"a":1}"#),
        (ConfigFormat::Yaml, "a: 1\nb: 2\n", "b: 2\na: 1\n"),
    ] {
        let (changes, findings) = compare(format, Some(old), Some(new));
        assert_eq!(keyed(&changes), vec![(vec![], K::BytesOnly)], "{format:?}");
        assert!(findings.diagnostics.is_empty() && findings.limits.is_empty());
    }
}

#[test]
fn config_identical_bytes_report_nothing() {
    let (changes, findings) = compare(ConfigFormat::Json, Some("{\"a\":1}"), Some("{\"a\":1}"));
    assert!(changes.is_empty() && findings.limits.is_empty());
}

#[test]
fn config_array_order_change_is_whole_array_value_change() {
    let (changes, _) = compare(ConfigFormat::Json, Some(r#"{"list":[1,2]}"#), Some(r#"{"list":[2,1]}"#));
    assert_eq!(keyed(&changes), vec![(vec!["list"], K::ValueChanged)]);
    assert_eq!(changes[0].old_type, Some(T::Array));
    let (changes, _) = compare(ConfigFormat::Yaml, Some("l:\n  - {a: 1}\n"), Some("l:\n  - {a: 2}\n"));
    assert_eq!(keyed(&changes), vec![(vec!["l"], K::ValueChanged)]);
}

#[test]
fn config_integer_float_and_string_types_are_exact() {
    let (changes, _) = compare(ConfigFormat::Toml, Some("a = 1\nb = 1\nc = 1.0\n"), Some("a = 1.0\nb = \"1\"\nc = 1.00\n"));
    let types: Vec<_> = changes.iter().map(|c| (c.key[0].as_str(), c.change, c.old_type, c.new_type)).collect();
    assert_eq!(
        types,
        vec![
            ("a", K::TypeChanged, Some(T::Integer), Some(T::Float)),
            ("b", K::TypeChanged, Some(T::Integer), Some(T::String)),
        ]
    );
    let (changes, _) = compare(ConfigFormat::Json, Some(r#"{"a":1,"b":2}"#), Some(r#"{"a":1.0,"b":3}"#));
    assert_eq!(keyed(&changes), vec![(vec!["a"], K::TypeChanged), (vec!["b"], K::ValueChanged)]);
    let (changes, _) = compare(ConfigFormat::Yaml, Some("a: 1\nb: '1'\n"), Some("a: 1.0\nb: 1\n"));
    assert_eq!(keyed(&changes), vec![(vec!["a"], K::TypeChanged), (vec!["b"], K::TypeChanged)]);
}

#[test]
fn config_toml_dates_have_their_own_types() {
    let old = "a = 1979-05-27T07:32:00Z\nb = 1979-05-27T07:32:00\nc = 1979-05-27\nd = 07:32:00\ne = 1979-05-27\n";
    let new = "a = \"x\"\nb = \"x\"\nc = \"x\"\nd = \"x\"\ne = 1979-05-28\n";
    let (changes, _) = compare(ConfigFormat::Toml, Some(old), Some(new));
    let types: Vec<_> = changes.iter().map(|c| (c.key[0].as_str(), c.change, c.old_type)).collect();
    assert_eq!(
        types,
        vec![
            ("a", K::TypeChanged, Some(T::OffsetDatetime)),
            ("b", K::TypeChanged, Some(T::LocalDatetime)),
            ("c", K::TypeChanged, Some(T::LocalDate)),
            ("d", K::TypeChanged, Some(T::LocalTime)),
            ("e", K::ValueChanged, Some(T::LocalDate)),
        ]
    );
}

#[test]
fn config_yaml_aliases_compare_resolved_values() {
    let old = "base: &b\n  x: 1\nuse: *b\n";
    let new = "base:\n  x: 1\nuse:\n  x: 1\n";
    let (changes, _) = compare(ConfigFormat::Yaml, Some(old), Some(new));
    assert_eq!(keyed(&changes), vec![(vec![], K::BytesOnly)]);
    let (changes, _) = compare(ConfigFormat::Yaml, Some(old), Some("base: &b\n  x: 2\nuse: *b\n"));
    assert_eq!(keyed(&changes), vec![(vec!["base", "x"], K::ValueChanged), (vec!["use", "x"], K::ValueChanged)]);
}

#[test]
fn config_yaml_explicit_empty_values_are_distinct_types() {
    let (changes, _) = compare(ConfigFormat::Yaml, Some("a:\nb: ''\nc: []\nd: {}\n"), Some("a: ''\nb: []\nc: {}\nd:\n"));
    let types: Vec<_> = changes.iter().map(|c| (c.key[0].as_str(), c.old_type, c.new_type)).collect();
    assert_eq!(
        types,
        vec![
            ("a", Some(T::Null), Some(T::String)),
            ("b", Some(T::String), Some(T::Array)),
            ("c", Some(T::Array), Some(T::Mapping)),
            ("d", Some(T::Mapping), Some(T::Null)),
        ]
    );
}

#[test]
fn config_added_removed_and_nested_changes_carry_locations() {
    let old = "[server]\nport = 1\nhost = \"a\"\n";
    let new = "[server]\nport = 2\n[client]\nretries = 3\n";
    let (changes, _) = compare(ConfigFormat::Toml, Some(old), Some(new));
    assert_eq!(
        keyed(&changes),
        vec![
            (vec!["client"], K::Added),
            (vec!["server", "host"], K::Removed),
            (vec!["server", "port"], K::ValueChanged),
        ]
    );
    let port = changes.iter().find(|c| c.key == ["server", "port"]).expect("port");
    let location = port.new_location.expect("toml key span");
    assert_eq!((location.start.line, location.start.column), (2, 1));
    let host = changes.iter().find(|c| c.key == ["server", "host"]).expect("host");
    assert!(host.new_location.is_none() && host.old_location.is_some());

    let (changes, _) = compare(ConfigFormat::Json, Some("{\n  \"a\": 1\n}"), Some("{\n  \"a\": 2\n}"));
    let location = changes[0].new_location.expect("json start");
    assert_eq!((location.start.line, location.start.column, location.end), (2, 8, None));

    let (changes, _) = compare(ConfigFormat::Yaml, Some("top:\n  k: 1\n"), Some("top:\n  k: 2\n"));
    let location = changes[0].new_location.expect("yaml key span");
    assert_eq!((location.start.line, location.start.column), (2, 3));
}

#[test]
fn config_json_pointer_escapes_segments_but_keys_stay_literal() {
    assert_eq!(json_pointer(&["a/b".into(), "c~d".into()]), "/a~1b/c~0d");
    let (changes, _) = compare(ConfigFormat::Json, Some(r#"{"a/b":{"c~d":1}}"#), Some(r#"{"a/b":{"c~d":2}}"#));
    assert_eq!(changes[0].key, vec!["a/b".to_owned(), "c~d".to_owned()]);
    assert!(changes[0].new_location.is_some());
}

#[test]
fn config_whole_file_added_or_removed_is_the_root_key() {
    let (changes, _) = compare(ConfigFormat::Json, None, Some("[1]"));
    assert_eq!(keyed(&changes), vec![(vec![], K::Added)]);
    assert_eq!(changes[0].new_type, Some(T::Array));
    assert!(changes[0].old_path.is_none());
    let (changes, _) = compare(ConfigFormat::Yaml, Some("a: 1"), None);
    assert_eq!(keyed(&changes), vec![(vec![], K::Removed)]);
}

#[test]
fn config_root_type_change() {
    let (changes, _) = compare(ConfigFormat::Json, Some("{}"), Some("[]"));
    assert_eq!(keyed(&changes), vec![(vec![], K::TypeChanged)]);
}

#[test]
fn config_toml_document_shapes_are_rejected() {
    assert_malformed(ConfigFormat::Toml, &format!("a = \"{SECRET}\"\na = 2\n"), D::DuplicateKey);
    assert_malformed(ConfigFormat::Toml, &format!("[t]\nx = \"{SECRET}\"\n[t]\ny = 2\n"), D::DuplicateKey);
    assert_malformed(ConfigFormat::Toml, &format!("a = \"{SECRET}\" trailing\n"), D::MalformedDocument);
}

#[test]
fn config_json_document_shapes_are_rejected() {
    assert_malformed(ConfigFormat::Json, &format!(r#"{{"o":{{"k":"{SECRET}","k":2}}}}"#), D::DuplicateKey);
    assert_malformed(ConfigFormat::Json, &format!(r#"{{"k":"{SECRET}","\u006b":2}}"#), D::DuplicateKey);
    assert_malformed(ConfigFormat::Json, &format!(r#"{{"k":"{SECRET}"}} {{}}"#), D::TrailingContent);
    assert_malformed(ConfigFormat::Json, &format!(r#"{{"k":"{SECRET}""#), D::MalformedDocument);
}

#[test]
fn config_yaml_document_shapes_are_rejected() {
    assert_malformed(ConfigFormat::Yaml, &format!("k: {SECRET}\nk: 2\n"), D::DuplicateKey);
    assert_malformed(ConfigFormat::Yaml, &format!("k: {SECRET}\n---\nk: 2\n"), D::MultipleDocuments);
    assert_malformed(ConfigFormat::Yaml, &format!("k: !custom {SECRET}\n"), D::UnsupportedTag);
    assert_malformed(ConfigFormat::Yaml, &format!("list:\n  - !custom {SECRET}\n"), D::UnsupportedTag);
    assert_malformed(ConfigFormat::Yaml, &format!("1: {SECRET}\n"), D::UnsupportedKeyType);
    assert_malformed(ConfigFormat::Yaml, &format!("k: \"{SECRET}\"\n  bad: [\n"), D::MalformedDocument);
}

#[test]
fn config_malformed_side_diagnostic_is_located() {
    let (_, findings) = compare(ConfigFormat::Toml, Some("a = 1\n"), Some("a = 1\na = 2\n"));
    let location = findings.diagnostics[0].location.expect("toml error span");
    assert_eq!(location.start.line, 2);
    let (_, findings) = compare(ConfigFormat::Yaml, Some("a: 1\n"), Some("a: 1\nb: !t x\n"));
    let location = findings.diagnostics[0].location.expect("yaml key location");
    assert_eq!(location.start.line, 2);
}

#[test]
fn config_both_sides_malformed_share_one_limit() {
    let (changes, findings) = compare(ConfigFormat::Json, Some("{"), Some("}"));
    assert!(changes.is_empty());
    assert_eq!(findings.limits.len(), 1);
    assert_eq!(findings.limits[0].side, Some(SideOrBoth::Both));
    assert_eq!(findings.diagnostics.len(), 2);
}

#[test]
fn config_non_utf8_side_is_malformed_without_location() {
    let path = GitPath::from("x.json");
    let mut findings = Findings::default();
    let compared = compare_file(Some((&path, b"{}")), Some((&path, b"{\"\xff\":1}")), ConfigFormat::Json, &ParseCache::new(), &mut findings);
    assert!(compared.changes.is_empty());
    assert!(!compared.analyzed);
    assert_eq!(codes(&findings), vec![D::MalformedDocument]);
    assert!(findings.diagnostics[0].location.is_none());
}

#[test]
fn config_valid_values_never_appear_in_records() {
    let old = format!("token = \"{SECRET}\"\nnested = {{ key = \"{SECRET}\" }}\n");
    let new = format!("token = \"{SECRET}-2\"\nnested = {{ key = 1 }}\n");
    let (changes, findings) = compare(ConfigFormat::Toml, Some(&old), Some(&new));
    assert_eq!(changes.len(), 2);
    assert_no_secret(&changes, &findings);
}

#[test]
fn config_cache_shares_one_parse_per_content() {
    let cache = ParseCache::new();
    let first = cache.parse(ConfigFormat::Toml, b"a = 1");
    let second = cache.parse(ConfigFormat::Toml, b"a = 1");
    assert!(Rc::ptr_eq(&first, &second));
    let other_format = cache.parse(ConfigFormat::Json, b"a = 1");
    assert!(!Rc::ptr_eq(&first, &other_format));
}

#[test]
fn config_float_equality_is_exact_but_nan_is_one_value() {
    let (changes, _) = compare(ConfigFormat::Toml, Some("a = nan\nb = 0.0\n"), Some("a = nan\nb = -0.0\n"));
    assert_eq!(keyed(&changes), vec![(vec!["b"], K::ValueChanged)]);
    let (changes, _) = compare(ConfigFormat::Toml, Some("a = 0x10\n"), Some("a = 16\n"));
    assert_eq!(keyed(&changes), vec![(vec![], K::BytesOnly)]);
}
