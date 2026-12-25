//! A format 4 `yaml-schema` member's `list-rendering` through the shared
//! member admission (`member_envelope::admit_member_text_in`): the control,
//! each field shape once per validator (the key-list validator once, then a
//! control and one bad case per field that shares it), the cross-field
//! rules, the format gate, and other member kinds.
//!
//! Whether the rows property is declared with a list arm, and whether the
//! member claims exactly one kind, need the prepared schema; Darkmatter's
//! registration tests cover them.
//!
//! Boundary: the crate's public API in-process; no files are read.

use simplified_schema::member_envelope::{
    LIST_RENDERING_FORMAT, ListRendering, MemberKind, MemberRefusal, admit_member_text, admit_member_text_in,
};

/// A valid format 4 list kind: every field written, one key in each list.
const LIST_KIND: &str = "\
kind: yaml-schema
$schema:
    kind: literal(crew; required)
    members: string[](required)
list-rendering:
    rows-property: members
    execution-keys: [prompt]
    reserved-keys: [run_id]
    execution-only-keys: [run_id]
    reserved-template-keys: [prompt]
";

/// `LIST_KIND` with its `list-rendering` block replaced by `block` (the
/// lines below the key, or a scalar after it).
fn listing(block: &str) -> String {
    let head = LIST_KIND.split("list-rendering:").next().expect("the control writes the key");
    format!("{head}list-rendering:{block}\n")
}

/// `LIST_KIND` with its `field` line replaced by `field: value`, or removed
/// when `value` is `None`.
fn field(field: &str, value: Option<&str>) -> String {
    LIST_KIND
        .lines()
        .filter_map(|line| match line.trim_start().strip_prefix(&format!("{field}:")) {
            Some(_) => value.map(|value| format!("    {field}: {value}")),
            None => Some(line.to_string()),
        })
        .collect::<Vec<_>>()
        .join("\n")
        + "\n"
}

fn admitted(text: &str) -> Option<ListRendering> {
    admit_member_text_in(text, LIST_RENDERING_FORMAT).unwrap_or_else(|refusal| panic!("{text}\n{refusal:?}")).list_rendering
}

fn refused(text: &str) -> MemberRefusal {
    let refusal = admit_member_text_in(text, LIST_RENDERING_FORMAT).expect_err(text);
    assert_eq!((refusal.kind, refusal.field.as_deref()), (Some(MemberKind::YamlSchema), Some("list-rendering")), "{refusal:?}");
    refusal
}

/// The refusal's location below `list-rendering`, whether the last segment
/// is missing, and its message.
fn located(text: &str) -> (Vec<String>, bool, String) {
    let refusal = refused(text);
    (refusal.below, refusal.absent, refusal.message)
}

#[test]
fn a_valid_list_rendering_is_admitted_with_every_field() {
    assert_eq!(
        admitted(LIST_KIND),
        Some(ListRendering {
            rows_property: "members".into(),
            execution_keys: vec!["prompt".into()],
            reserved_keys: vec!["run_id".into()],
            execution_only_keys: vec!["run_id".into()],
            reserved_template_keys: vec!["prompt".into()],
        })
    );
    // Absent on an ordinary kind, in either format.
    let ordinary = "kind: yaml-schema\n$schema:\n    kind: literal(thing; required)\n";
    assert_eq!(admitted(ordinary), None);
    assert_eq!(admit_member_text(ordinary).expect("format 3").list_rendering, None);
}

#[test]
fn the_block_itself_is_a_nonempty_mapping() {
    for (block, why) in [(" null", "got null"), ("", "got null"), (" [members]", "got sequence"), (" members", "got string")] {
        let (below, absent, message) = located(&listing(block));
        assert_eq!((below.as_slice(), absent), (&[] as &[String], false), "{block:?}");
        assert!(message.contains("must be a mapping") && message.contains(why), "{block:?}: {message}");
    }
    // An empty mapping lacks its first required field.
    let (below, absent, message) = located(&listing(" {}"));
    assert_eq!((below, absent), (vec!["rows-property".to_string()], true));
    assert!(message.contains("declares `rows-property`"), "{message}");
    // An unknown field is refused at its key.
    let (below, absent, message) = located(&format!("{LIST_KIND}    rows: members\n"));
    assert_eq!((below, absent), (vec!["rows".to_string()], false));
    assert!(message.contains("`rows` is not a field of `list-rendering`"), "{message}");
}

#[test]
fn every_field_is_required() {
    for name in ["rows-property", "execution-keys", "reserved-keys", "execution-only-keys", "reserved-template-keys"] {
        let (below, absent, message) = located(&field(name, None));
        assert_eq!((below, absent), (vec![name.to_string()], true), "{name}");
        assert!(message.contains(&format!("declares `{name}`")), "{name}: {message}");
    }
}

#[test]
fn the_rows_property_is_a_nonblank_string() {
    for (value, why) in [("null", "got null"), ("3", "got number"), ("[members]", "got sequence"), ("\"\"", "blank"), ("\"  \"", "blank")] {
        let (below, absent, message) = located(&field("rows-property", Some(value)));
        assert_eq!((below, absent), (vec!["rows-property".to_string()], false), "{value}");
        assert!(message.contains(why), "{value}: {message}");
    }
}

/// The shared key-list validator, every shape once, through
/// `execution-keys`.
#[test]
fn a_key_list_holds_unique_nonblank_strings_and_may_be_empty() {
    let at = |segments: &[&str]| segments.iter().map(|segment| (*segment).to_string()).collect::<Vec<_>>();
    assert_eq!(admitted(&field("execution-keys", Some("[]"))).expect("listed").execution_keys, Vec::<String>::new());
    for (value, below, why) in [
        ("null", at(&["execution-keys"]), "got null"),
        ("prompt", at(&["execution-keys"]), "got string"),
        ("{ prompt: 1 }", at(&["execution-keys"]), "got mapping"),
        ("[prompt, 3]", at(&["execution-keys", "1"]), "`execution-keys[1]` must be a string key, got number"),
        ("[3, true]", at(&["execution-keys", "0"]), "`execution-keys[0]` must be a string key, got number"),
        ("[prompt, \" \"]", at(&["execution-keys", "1"]), "`execution-keys[1]` must not be blank"),
        ("[prompt, model, prompt]", at(&["execution-keys", "2"]), "lists `prompt` twice"),
    ] {
        let (found, absent, message) = located(&field("execution-keys", Some(value)));
        assert_eq!((found, absent), (below, false), "{value}");
        assert!(message.contains(why), "{value}: {message}");
    }
}

/// Every other key list is wired to the same validator: a control (`[]`)
/// and one bad shape each.
#[test]
fn every_key_list_uses_the_shared_validator() {
    for name in ["reserved-keys", "execution-only-keys", "reserved-template-keys"] {
        let empty = if name == "reserved-keys" {
            // An execution-only key must stay reserved.
            field("execution-only-keys", Some("[]")).replace("reserved-keys: [run_id]", "reserved-keys: []")
        } else {
            field(name, Some("[]"))
        };
        assert!(admitted(&empty).is_some(), "{name}: `[]` is admitted");
        let (below, _, message) = located(&field(name, Some("[3]")));
        assert_eq!(below, vec![name.to_string(), "0".to_string()], "{name}");
        assert!(message.contains("must be a string key"), "{name}: {message}");
    }
}

#[test]
fn execution_only_keys_are_reserved_and_execution_keys_are_not() {
    let (below, _, message) = located(&field("execution-only-keys", Some("[run_id, sequence_id]")));
    assert_eq!(below, ["execution-only-keys", "1"]);
    assert!(message.contains("`sequence_id` is an execution-only key"), "{message}");

    let (below, _, message) = located(&field("execution-keys", Some("[prompt, run_id]")));
    assert_eq!(below, ["execution-keys", "1"]);
    assert!(message.contains("`run_id` is both an execution key and a reserved key"), "{message}");

    // A key may be an execution key and a reserved template key at once.
    let both = field("reserved-template-keys", Some("[prompt, $state]"));
    assert_eq!(admitted(&both).expect("admitted").reserved_template_keys, ["prompt", "$state"]);
}

#[test]
fn list_rendering_needs_format_4_and_a_yaml_schema_member() {
    // Format 3, through the default admission and an explicit format.
    for refusal in [admit_member_text(LIST_KIND).expect_err("format 3"), admit_member_text_in(LIST_KIND, 3).expect_err("format 3")] {
        assert_eq!(refusal.field.as_deref(), Some("list-rendering"));
        assert!(refusal.message.contains("needs registration format 4"), "{}", refusal.message);
    }
    // Any other member kind, in format 4.
    for text in [
        "kind: schema-trigger\nmatch:\n    team: string(required)\nlist-rendering: {}\n",
        "kind: schema\ntypes:\n    id: string\nlist-rendering: {}\n",
        "kind: namespace-schema\nnamespace: crew\n$schema: {}\nlist-rendering: {}\n",
    ] {
        let refusal = admit_member_text_in(text, LIST_RENDERING_FORMAT).expect_err(text);
        assert_eq!(refusal.field.as_deref(), Some("list-rendering"), "{text}");
        assert!(refusal.message.contains("only a `yaml-schema` declares list metadata"), "{text}: {}", refusal.message);
    }
}
