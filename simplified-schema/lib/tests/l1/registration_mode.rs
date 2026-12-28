//! A trigger's `registration-mode` and the additive payload rules, through
//! the semantic loader (`parse_trigger_envelope_from_str`), the structural
//! member admission (`member_envelope::admit_member_text`), and the matcher.
//! One edit of the control text per cell.
//!
//! The control mirrors Claudine's shipped `blast-radius` member: an
//! additive, open, type-only layer whose match holds for any non-null
//! `blast-radius` value.
//!
//! F1: in-memory text only.

use serde_json::{Value, json};
use simplified_schema::member_envelope::{MemberKind, admit_member_text};
use simplified_schema::triggers::{PathSubject, RegistrationMode, TriggerEnvelope, matches, parse_trigger_envelope_from_str};
use simplified_schema::{AdditiveFault, SchemaError, TriggerMatchRule};

const CONTROL: &str = "\
kind: schema-trigger
name: blast-radius
registration-mode: additive
match:
    - blast-radius: unknown(required)
    - none:
          - blast-radius: null(required)
types:
    symbol: string(no-coerce; suggest({{ try(get_public_symbols(), []) }}))
$schema:
    blast-radius: symbol[](isolated) -> the code this document describes
";

/// `CONTROL` with `from` replaced by `to` (exactly once).
#[track_caller]
fn edited(from: &str, to: &str) -> String {
    assert_eq!(CONTROL.matches(from).count(), 1, "`{from}` occurs once in the control");
    CONTROL.replacen(from, to, 1)
}

#[track_caller]
fn envelope(text: &str) -> TriggerEnvelope {
    parse_trigger_envelope_from_str(text).unwrap_or_else(|error| panic!("{error}")).expect("claimed")
}

/// The loader's refusal as `(field, rule)`.
#[track_caller]
fn refusal(text: &str) -> (Option<String>, TriggerMatchRule) {
    match parse_trigger_envelope_from_str(text) {
        Err(SchemaError::TriggerMatch { field, rule, .. }) => (field, *rule),
        other => panic!("expected a trigger refusal for {text:?}, got {other:?}"),
    }
}

/// The structural admission's refused field.
#[track_caller]
fn member_refusal(text: &str) -> String {
    let refusal = admit_member_text(text).expect_err("refused");
    assert_eq!(refusal.kind, Some(MemberKind::Trigger), "{}", refusal.message);
    refusal.field.unwrap_or_else(|| panic!("a field: {}", refusal.message))
}

#[test]
fn the_control_is_an_additive_open_layer() {
    let envelope = envelope(CONTROL);
    assert_eq!(envelope.registration_mode, RegistrationMode::Additive);
    assert!(envelope.payload.as_ref().is_some_and(serde_yaml_ng::Value::is_mapping));
    let admitted = admit_member_text(CONTROL).expect("admitted");
    assert!(admitted.additive);
    assert_eq!(admitted.name.as_deref(), Some("blast-radius"));
}

#[test]
fn an_omitted_mode_identifies() {
    let text = edited("registration-mode: additive\n", "");
    assert_eq!(envelope(&text).registration_mode, RegistrationMode::Identifying);
    assert!(!admit_member_text(&text).expect("admitted").additive);
}

macro_rules! mode_cells {
    ($($name:ident: $written:expr => $rule:pat),* $(,)?) => {$(
        #[test]
        fn $name() {
            let text = edited("registration-mode: additive", $written);
            let (field, rule) = refusal(&text);
            assert_eq!(field.as_deref(), Some("registration-mode"), "{rule:?}");
            assert!(matches!(rule, $rule), "{rule:?}");
            assert_eq!(member_refusal(&text), "registration-mode");
        }
    )*};
}

mode_cells! {
    an_explicit_null_mode_is_refused: "registration-mode: null" => TriggerMatchRule::NullValue,
    a_wrong_typed_mode_is_refused: "registration-mode: true" => TriggerMatchRule::WrongShape { expected: "string", actual: "boolean" },
    an_empty_mode_is_refused: "registration-mode: ''" => TriggerMatchRule::Empty,
    an_unknown_mode_is_refused: "registration-mode: identifying" => TriggerMatchRule::InvalidValue { .. },
}

#[test]
fn an_unknown_mode_names_the_written_value_and_the_allowed_one() {
    let (_, rule) = refusal(&edited("registration-mode: additive", "registration-mode: Additive"));
    assert_eq!(rule, TriggerMatchRule::InvalidValue { value: "Additive".into(), allowed: &["additive"] });
    assert_eq!(rule.token(), "invalid_value");
}

/// The control's whole payload block, replaced per cell.
const PAYLOAD: &str = "$schema:\n    blast-radius: symbol[](isolated) -> the code this document describes\n";

macro_rules! payload_cells {
    ($($name:ident: $payload:expr => $rule:pat, member: $member:expr;)*) => {$(
        #[test]
        fn $name() {
            let text = edited(PAYLOAD, $payload);
            let (field, rule) = refusal(&text);
            assert_eq!(field.as_deref(), Some("$schema"), "{rule:?}");
            assert!(matches!(rule, $rule), "{rule:?}");
            match $member {
                Some(field) => assert_eq!(member_refusal(&text), field),
                None => assert!(admit_member_text(&text).is_ok(), "only the semantic loader parses the payload"),
            }
        }
    )*};
}

payload_cells! {
    a_missing_payload_is_refused: "" => TriggerMatchRule::MissingKey { key: "$schema" }, member: Some("$schema");
    a_null_payload_is_refused: "$schema: null\n" => TriggerMatchRule::NullValue, member: Some("$schema");
    a_reference_payload_is_refused: "$schema: ./types.yaml\n" => TriggerMatchRule::WrongShape { expected: "mapping", actual: "string" }, member: Some("$schema");
    a_root_union_payload_is_refused: "$schema:\n    - a: string\n    - b: string\n" => TriggerMatchRule::WrongShape { expected: "mapping", actual: "sequence" }, member: Some("$schema");
    a_wrong_typed_payload_is_refused: "$schema: 3\n" => TriggerMatchRule::WrongShape { .. }, member: Some("$schema");
    an_empty_payload_is_refused: "$schema: {}\n" => TriggerMatchRule::Empty, member: Some("$schema");
    a_closed_root_is_refused: "$schema:\n    blast-radius: symbol[]\n    $constraints: { closed: true }\n" => TriggerMatchRule::AdditivePayload { fault: AdditiveFault::Closed, property: None }, member: None::<&str>;
    a_required_key_is_refused: "$schema:\n    blast-radius: symbol[](required)\n" => TriggerMatchRule::AdditivePayload { fault: AdditiveFault::Required, .. }, member: None::<&str>;
    a_default_is_refused: "$schema:\n    blast-radius: string(default(x))\n" => TriggerMatchRule::AdditivePayload { fault: AdditiveFault::Default, .. }, member: None::<&str>;
    an_eager_value_is_refused: "$schema:\n    blast-radius: file(eager)\n" => TriggerMatchRule::AdditivePayload { fault: AdditiveFault::Mutation, .. }, member: None::<&str>;
    a_generated_key_is_refused: "$schema:\n    blast-radius: string(generated)\n" => TriggerMatchRule::AdditivePayload { fault: AdditiveFault::Mutation, .. }, member: None::<&str>;
}

#[test]
fn a_payload_refusal_names_the_property() {
    let (_, rule) = refusal(&edited(PAYLOAD, "$schema:\n    other: string\n    blast-radius: symbol[](required)\n"));
    assert_eq!(rule, TriggerMatchRule::AdditivePayload { fault: AdditiveFault::Required, property: Some("blast-radius".into()) });
    assert_eq!(rule.token(), "additive_payload");
}

/// The same payload rules never apply to an identifying trigger.
#[test]
fn an_identifying_trigger_keeps_its_payload_rules() {
    let text = edited("registration-mode: additive\n", "").replacen(PAYLOAD, "$schema:\n    blast-radius: symbol[](required)\n    $constraints: { closed: true }\n", 1);
    assert_eq!(envelope(&text).registration_mode, RegistrationMode::Identifying);
}

#[test]
fn a_positive_open_layer_admits_other_keys_and_types_its_own() {
    let text = edited(PAYLOAD, "$schema:\n    blast-radius: string[] -> typed\n    note: string -> a second key the layer also types\n");
    let envelope = envelope(&text);
    assert_eq!(envelope.registration_mode, RegistrationMode::Additive);
    assert!(admit_member_text(&text).expect("admitted").additive);
}

/// The match holds for every non-null `blast-radius` value, a wrongly typed
/// one included, so the layer's type reports it; `null` alone, and an absent
/// key, do not match.
#[test]
fn a_non_null_value_of_any_type_matches_and_null_alone_does_not() {
    let conditions = envelope(CONTROL).conditions;
    let holds = |frontmatter: Value| conditions.0.iter().all(|condition| matches(condition, &frontmatter, &PathSubject::detached()));
    for value in [json!(["UserEvent"]), json!([]), json!(3), json!("UserEvent"), json!({"a": 1})] {
        assert!(holds(json!({ "blast-radius": value.clone() })), "{value}");
    }
    assert!(!holds(json!({ "blast-radius": null })));
    assert!(!holds(json!({ "title": "x" })));
}

/// The shared strict loader refuses a malformed member once, whatever its
/// mode: the cells reach `parse_trigger_envelope_from_str`, not a
/// mode-specific reader.
mod shared_loader {
    use super::*;

    macro_rules! loader_cells {
        ($($name:ident: $text:expr;)*) => {$(
            #[test]
            fn $name() {
                let text: String = $text;
                match parse_trigger_envelope_from_str(&text) {
                    Err(SchemaError::TriggerEnvelopeYaml { .. }) => {}
                    other => panic!("expected the YAML loader's refusal, got {other:?}"),
                }
            }
        )*};
    }

    loader_cells! {
        a_duplicate_mode_key_is_refused: edited("registration-mode: additive\n", "registration-mode: additive\nregistration-mode: additive\n");
        trailing_invalid_text_is_refused: format!("{CONTROL}]\n");
        a_second_document_is_refused: format!("{CONTROL}---\nkind: schema-trigger\n");
    }

    #[test]
    fn an_empty_yaml_value_reads_as_null() {
        let (field, rule) = refusal(&edited("registration-mode: additive", "registration-mode:"));
        assert_eq!((field.as_deref(), rule), (Some("registration-mode"), TriggerMatchRule::NullValue));
    }
}
