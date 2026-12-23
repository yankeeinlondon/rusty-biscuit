//! `PositionMap::exact_range`: the authored byte range of a key or a whole
//! value, read from the one projected tree. Missing and alias-expanded
//! descendants stay absent.

use simplified_schema::positions::build_position_map;

fn segments(path: &[&str]) -> Vec<String> {
    path.iter().map(|segment| (*segment).to_string()).collect()
}

#[test]
fn a_key_and_its_whole_block_value_come_from_one_tree() {
    let yaml = "title: x\npre_checks:\n  - command: test\n  - command: other\nlast: 1\n";
    let map = build_position_map(yaml);
    let key = map.exact_range(&[], Some("pre_checks")).expect("key located");
    let value = map.exact_range(&segments(&["pre_checks"]), None).expect("value located");
    assert_eq!(&yaml[key.clone()], "pre_checks");
    let text = &yaml[value.clone()];
    assert!(text.starts_with("- command: test") || text.starts_with("command: test"), "{text:?}");
    assert!(text.trim_end().ends_with("command: other"), "{text:?}");
    assert!(key.end <= value.start);
    assert_eq!(map.exact_offset(&segments(&["pre_checks"]), None), Some(value.start));
}

#[test]
fn nested_keys_and_indexed_values_are_exact() {
    let yaml = "sequence:\n  - prompt: one\n  - prompt: |\n      two\n      lines\n";
    let map = build_position_map(yaml);
    let key = map.exact_range(&segments(&["sequence", "1"]), Some("prompt")).expect("key");
    assert_eq!(&yaml[key], "prompt");
    let value = map.exact_range(&segments(&["sequence", "1", "prompt"]), None).expect("value");
    let text = &yaml[value];
    assert!(text.starts_with('|') && text.contains("lines"), "{text:?}");
}

#[test]
fn an_alias_token_is_located_but_not_what_it_expands_to() {
    let yaml = "original: &value {prompt: wrong}\ncopy: *value\n";
    let map = build_position_map(yaml);
    assert_eq!(map.exact_range(&segments(&["copy"]), None).map(|range| &yaml[range]), Some("*value"));
    assert_eq!(map.exact_range(&segments(&["copy", "prompt"]), None), None);
    assert_eq!(map.exact_range(&segments(&["copy"]), Some("prompt")), None);
    assert_eq!(map.exact_range(&segments(&["original", "prompt"]), None).map(|range| &yaml[range]), Some("wrong"));
}

#[test]
fn absent_keys_and_values_stay_absent() {
    let yaml = "a:\n  b: 1\n";
    let map = build_position_map(yaml);
    assert_eq!(map.exact_range(&segments(&["a"]), Some("missing")), None);
    assert_eq!(map.exact_range(&segments(&["a", "b", "c"]), None), None);
    assert_eq!(map.exact_range(&segments(&["z"]), None), None);
    assert_eq!(simplified_schema::PositionMap::new().exact_range(&[], Some("a")), None);
}
