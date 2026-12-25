//! A value refused by one of the crate's own JSON Schema keywords carries
//! the typed reason as `ValidationEvidence::Keyword`, beside the native
//! message.

use serde_json::{Value, json};
use simplified_schema::{DeclarationFault, DeclarationSubject, GrammarRule, KeywordFault, SimplifiedSchema, ValidationEvidence};

/// The keyword reason and native message of the one problem `value` has
/// under `schema`.
fn refused(schema: &str, value: Value) -> (KeywordFault, String) {
    let schema = SimplifiedSchema::try_from(schema).expect("the schema parses");
    let failure = schema.validate_strict(&value).expect_err("the value is refused");
    let [problem] = failure.problems() else { panic!("one problem: {:#?}", failure.problems()) };
    match &problem.evidence {
        Some(ValidationEvidence::Keyword(fault)) => (fault.clone(), problem.message.clone()),
        other => panic!("no keyword reason on `{}`: {other:?}", problem.message),
    }
}

#[test]
fn a_url_outside_the_allowed_schemes_names_them() {
    let (fault, message) = refused("$schema:\n  site: url(scheme(http, https))\n", json!({"site": "ftp://example.com/x"}));
    assert_eq!(fault, KeywordFault::UrlScheme { allowed: vec!["http".into(), "https".into()] });
    assert!(message.contains("does not use an allowed URL scheme"), "{message}");
}

#[test]
fn an_integer_of_excessive_magnitude_is_its_own_rule() {
    let (fault, _) = refused("$schema:\n  count: number(integer)\n", json!({"count": 1e30}));
    assert_eq!(fault, KeywordFault::IntegerMagnitude);
}

#[test]
fn a_type_definition_the_grammar_refuses_carries_the_grammar_verdict() {
    let (fault, message) = refused("$schema:\n  field: type-definition\n", json!({"field": "string(bogus)"}));
    let KeywordFault::Declaration(DeclarationFault::Grammar(grammar)) = fault else { panic!("{fault:?}") };
    assert_eq!(grammar.rule, GrammarRule::UnknownOption, "{message}");
    assert_eq!(grammar.option.as_deref(), Some("bogus"));
}

#[test]
fn declaration_options_name_the_rule_and_the_declaration_judged() {
    let (form, _) = refused("$schema:\n  field: type-definition(forms(literal, enum))\n", json!({"field": "string"}));
    assert_eq!(form, KeywordFault::Declaration(DeclarationFault::Form {
        subject: DeclarationSubject::default(), expected: vec!["literal", "enum"], found: None,
    }));

    let (optional, _) = refused("$schema:\n  field: type-definition(declared-required)\n", json!({"field": "string"}));
    assert_eq!(optional, KeywordFault::Declaration(DeclarationFault::NotRequired { subject: DeclarationSubject::default() }));

    let (scalar, _) = refused("$schema:\n  field: type-definition(container)\n", json!({"field": "string"}));
    assert_eq!(scalar, KeywordFault::Declaration(DeclarationFault::NotContainer { subject: DeclarationSubject::default(), found: "string".into() }));

    let (list, _) = refused("$schema:\n  types: schema(mapping)\n", json!({"types": ["a"]}));
    assert_eq!(list, KeywordFault::Declaration(DeclarationFault::NotMapping { carrier: "list" }));

    let contract = "$schema:\n  contract: schema(property(kind, type-definition(declared-required)))\n";
    let (missing, _) = refused(contract, json!({"contract": {"title": "string"}}));
    assert_eq!(missing, KeywordFault::Declaration(DeclarationFault::MissingProperty { name: "kind".into(), arm: None }));
    let (optional_kind, message) = refused(contract, json!({"contract": {"kind": "string"}}));
    assert_eq!(optional_kind, KeywordFault::Declaration(DeclarationFault::NotRequired {
        subject: DeclarationSubject { property: Some("kind".into()), arm: None },
    }));
    assert!(message.contains("`kind` must be declared `required`"), "{message}");
}

#[test]
fn a_datetime_and_a_time_that_are_not_iso_8601_are_told_apart() {
    let (fault, message) = refused("$schema:\n  at: datetime\n", json!({"at": "next tuesday"}));
    assert_eq!(fault, KeywordFault::IsoFormat { time_only: false });
    assert!(message.contains("is not an ISO-8601 datetime"), "{message}");
    let (fault, _) = refused("$schema:\n  at: time\n", json!({"at": "noonish"}));
    assert_eq!(fault, KeywordFault::IsoFormat { time_only: true });
}
