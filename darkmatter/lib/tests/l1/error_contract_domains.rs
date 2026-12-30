//! A detail field whose producer picks from a fixed set of tokens declares
//! exactly that set, read here from the Rust source that picks it.

use std::collections::{BTreeMap, BTreeSet};

use darkmatter::markdown::errors::resolution_failure_name;
use darkmatter::user_events::inspection::{EventTypeCatalog, RecordFacts, TypedEventField};
use simplified_schema::completion::PathStep;
use simplified_schema::{Constraint, GrammarConstruct, GrammarRule, TypeExpr};

/// Every leaf a code declares, as `(code, path)`, with the values it lists.
fn leaves() -> BTreeMap<(String, String), BTreeSet<String>> {
    fn walk<'a>(code: &str, steps: &mut Vec<PathStep<'a>>, path: &str, names: &'a Names, found: &mut BTreeMap<(String, String), BTreeSet<String>>) {
        let index = EventTypeCatalog::builtin("claudine").unwrap();
        let view = index.record_members(steps, &|_| RecordFacts { selectors: vec![("code", code.to_string())], present: false });
        for field in view.fields {
            let at = if path.is_empty() { field.name.clone() } else { format!("{path}.{}", field.name) };
            if let Some(array) = holds_object(&field) {
                steps.push(PathStep::Key(names.keep(&field.name)));
                if array { steps.push(PathStep::Index(0)); }
                walk(code, steps, &at, names, found);
                steps.truncate(steps.len() - 1 - usize::from(array));
            } else {
                found.insert((code.to_string(), at), listed(&field));
            }
        }
    }
    let names = Names::default();
    let mut found = BTreeMap::new();
    for code in darkmatter::user_events::catalog::ACTIVE_CLASSIFICATIONS {
        walk(code, &mut vec![PathStep::Key("detail")], "", &names, &mut found);
    }
    found
}

/// Field names the walk's borrowed path steps outlive.
#[derive(Default)]
struct Names(std::cell::RefCell<BTreeSet<&'static str>>);

impl Names {
    fn keep(&self, name: &str) -> &'static str {
        let known = self.0.borrow().get(name).copied();
        known.unwrap_or_else(|| {
            let kept: &'static str = Box::leak(name.to_string().into_boxed_str());
            self.0.borrow_mut().insert(kept);
            kept
        })
    }
}

fn holds_object(field: &TypedEventField) -> Option<bool> {
    field.arms.iter().find(|arm| matches!(arm.ty, TypeExpr::InlineObject(_))).map(|arm| arm.is_array)
}

/// The members of an enum; empty for any other type.
fn listed(field: &TypedEventField) -> BTreeSet<String> {
    field.arms.iter().flat_map(|arm| &arm.constraints).filter_map(|constraint| match constraint {
        Constraint::Members(values) => Some(values.clone()),
        _ => None,
    }).flatten().collect()
}

/// Every literal `pattern` captures between `start` and the next `end`.
fn literals(source: &str, start: &str, end: &str, pattern: &str) -> BTreeSet<String> {
    let source = source.replace("\r\n", "\n");
    let from = source.find(start).unwrap_or_else(|| panic!("{start}"));
    let body = &source[from..from + source[from..].find(end).unwrap_or_else(|| panic!("{end}"))];
    let found: BTreeSet<String> = regex::Regex::new(pattern).unwrap().captures_iter(body).map(|found| found[1].to_string()).collect();
    assert!(!found.is_empty(), "{start}");
    found
}

const ARMS: &str = r#"=> "([^"]+)""#;
const METHOD: &str = "\n    }\n";
const FUNCTION: &str = "\n}\n";

fn set(values: &[&str]) -> BTreeSet<String> {
    values.iter().map(|value| (*value).to_string()).collect()
}

/// Fail unless every leaf `named` selects lists exactly `expected`.
fn assert_domain(leaves: &BTreeMap<(String, String), BTreeSet<String>>, expected: &BTreeSet<String>, at_least: usize, named: impl Fn(&str, &str) -> bool) {
    let selected: Vec<_> = leaves.iter().filter(|((code, path), _)| named(code, path)).collect();
    let wrong: Vec<String> = selected.iter().filter(|(_, listed)| listed != &expected)
        .map(|((code, path), listed)| format!("{code} {path}: {listed:?}")).collect();
    assert!(wrong.is_empty(), "expected {expected:?}\n{}", wrong.join("\n"));
    assert!(selected.len() >= at_least, "{} fields found", selected.len());
}

/// The codes Claudine's own resolver also reports, in its own spelling of
/// the failure class.
const CLAUDINE_RESOLVER: [&str; 4] = ["parameters/malformed-path", "parameters/missing-file", "sequence/missing-file", "system/file/not-readable"];

#[test]
fn a_fixed_set_of_tokens_is_declared_as_exactly_that_set() {
    let leaves = leaves();
    let ends = |path: &str, name: &str| path == name || path.ends_with(&format!(".{name}"));

    use biscuit_file::ResolutionFailure as F;
    let failure: BTreeSet<String> = literals(include_str!("../../src/markdown/errors/mod.rs"), "pub fn resolution_failure_name(", FUNCTION, ARMS);
    for class in [F::InvalidReference, F::MissingContext, F::NoMatch, F::Io, F::UnsupportedRemote] {
        assert!(failure.contains(resolution_failure_name(class)));
    }
    let resolver = |path: &str| ends(path, "failure");
    let class = |code: &str| code.starts_with("image/") || code.starts_with("link/") || code.starts_with("transclude/") && code != "transclude/missing";
    assert_domain(&leaves, &failure, 11, |code, path| path == "failure" && class(code));
    assert_domain(&leaves, &failure, 9, |_, path| path == "validation_problems.failure");
    for code in CLAUDINE_RESOLVER {
        assert!(leaves[&(code.to_string(), "failure".to_string())].is_superset(&failure), "{code}");
    }
    let open: Vec<_> = leaves.iter().filter(|((_, path), listed)| resolver(path) && listed.is_empty()).map(|(at, _)| at).collect();
    assert!(open.is_empty(), "{open:?}");

    let type_grammar = |code: &str| matches!(code, "integration/malformed" | "schema/malformed");
    let grammar: BTreeSet<String> = GrammarRule::ALL.iter().map(|rule| rule.token().to_string()).collect();
    let construct: BTreeSet<String> = GrammarConstruct::ALL.iter().map(|construct| construct.token().to_string()).collect();
    let position = literals(include_str!("../../../../simplified-schema/lib/src/simplified/grammar.rs"),
        "a [`GrammarFault`] carries as its `position`", METHOD, ARMS);
    for (name, expected) in [("grammar", &grammar), ("construct", &construct), ("inner", &construct), ("position", &position)] {
        assert_domain(&leaves, expected, 18, |code, path| ends(path, &format!("keyword.{name}")) || path == name && type_grammar(code));
    }

    // These name who supplied a value; the rest name where an expression sits.
    let supplied = |code: &str| ["parameters/", "schema/", "system/", "command/"].iter().any(|family| code.starts_with(family));
    let mut via = literals(include_str!("../../src/markdown/compose/value_origin.rs"), "pub fn as_str(self)", METHOD, ARMS);
    // Producers that name where a value came from without a supply site.
    via.extend(set(&["schema-default", "frontmatter", "body", "condition", "composition", "environment", "config"]));
    // A style check reports these too, and its value can come from a style file.
    let styled = |code: &str, path: &str| path == "via" && matches!(code.strip_prefix("parameters/"),
        Some("invalid-type" | "invalid-value" | "malformed-path" | "missing" | "removed" | "unknown"));
    assert_domain(&leaves, &via, 12, |code, path| ends(path, "via") && supplied(code) && !styled(code, path));
    via.insert("file".to_string());
    assert_domain(&leaves, &via, 6, styled);
    assert_domain(&leaves, &set(&["body", "frontmatter", "condition"]), 20, |code, path| path == "via" && !supplied(code) && !code.starts_with("style/"));

    let mut reference: BTreeSet<String> = literals(include_str!("../../src/markdown/reference/types.rs"), "pub fn construct_phrase(", METHOD, r#"=> "in ([^"]+)""#);
    reference.extend(set(&["wiki link", "wiki path"]));
    assert_domain(&leaves, &reference, 9, |code, path| path == "construct" && (code.starts_with("link/") || code.starts_with("image/")));

    let problem = literals(include_str!("../../src/user_events/document_schema.rs"), "fn validation_detail(", "let reason", r#""([a-z]+(?:/[a-z-]+)+)""#);
    assert_domain(&leaves, &problem, 9, |_, path| path == "validation_problems.code");

    let revision = literals(include_str!("../../src/config/load/error.rs"), "impl fmt::Display for ConfigRevision", FUNCTION, ARMS);
    assert_domain(&leaves, &revision, 1, |_, path| path == "exclusion.revision");

    let grant = literals(include_str!("../../src/markdown/schemas/slots/grants/mod.rs"), "pub fn kind_word(", METHOD, ARMS);
    assert_domain(&leaves, &grant, 1, |_, path| path == "grants_needed.kind");
    let scope = literals(include_str!("../../src/markdown/compose/expression/diagnostics.rs"), "scope: match grant.scope", "}", ARMS);
    assert_domain(&leaves, &scope, 1, |_, path| path == "grants_needed.scope");
}

#[test]
fn blast_radius_reasons_are_the_rust_tokens() {
    let leaves = leaves();
    let blast_radius = include_str!("../../src/blast_radius/mod.rs");
    let findings = include_str!("../../src/blast_radius/findings.rs");
    for (code, source, start, end) in [
        ("blast-radius/invalid-base", blast_radius, "reason_tokens!(InvalidBaseReason {", "});"),
        ("blast-radius/git-observation-failed", blast_radius, "reason_tokens!(GitObservationReason {", "});"),
        ("blast-radius/invalid-document-root", blast_radius, "reason_tokens!(DocumentRootReason {", "});"),
        ("blast-radius/malformed-entry", findings, "impl MalformedReason", "\n}\n"),
        ("blast-radius/uncheckable-entry", findings, "impl UncheckableReason", "\n}\n"),
    ] {
        let tokens = literals(source, start, end, ARMS);
        assert_eq!(leaves[&(code.to_string(), "reason".to_string())], tokens, "{code}");
    }
    let side = literals(findings, "pub enum EntrySide", "\n}\n", r"\n    ([A-Z][a-z]+),");
    let side: BTreeSet<String> = side.iter().map(|variant| variant.to_lowercase()).collect();
    assert_eq!(leaves[&("blast-radius/ambiguous-symbol".to_string(), "side".to_string())], side);
}
