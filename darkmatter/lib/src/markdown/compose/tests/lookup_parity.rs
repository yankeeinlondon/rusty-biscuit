//! Lookup parity inventory (R3): no `EvaluationLookup` resolves a bare
//! missing name from `ctx`.
//!
//! [`INVENTORY`] lists every implementation in this crate's sources. The scan
//! test fails when an implementation is added or removed without updating it,
//! so a new lookup is classified before it ships. Each production lookup is
//! then probed: a bare `today` is an absent document property even though
//! `ctx.today` resolves, and `env` is the namespace even when the document
//! holds an `env` key. Test fixtures answer from a fixed map and have no
//! namespace logic to fall back through, so they are listed but not probed.
//! The restricted event-facts lookup is checked through the public template API,
//! where schema admission and a full AST walk prohibit ambient roots.

use std::path::Path;

use serde_json::{Value, json};

use crate::markdown::compose::conditions::ShortcutLookup;
use crate::markdown::compose::context::effective_state::ResolvingLookup;
use crate::markdown::compose::expression::{
    BindingView, CtxLookup, EvaluationLookup, EvaluationSession, LexicalScope, ResolutionContext,
    ResolvedBinding, ScopeId, ScopedLookup,
};
use crate::markdown::compose::frontmatter_interpolation::FrontmatterSeedState;
use crate::markdown::compose::inline::interpolation::deferrable_lookup_for_tests;
use crate::markdown::compose::{ComposeContext, EffectiveState, EffectiveStateBuilder};

/// How an implementation is covered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Coverage {
    /// Probed by [`every_production_lookup_keeps_bare_names_out_of_ctx`].
    Probed,
    /// A test fixture over a fixed map.
    Fixture,
    /// The editor's property observation, which binds no `ctx` at all: a
    /// bare name it cannot find in the document and every `ctx`, `current`,
    /// or unbound `local` read is pending, never a context value. Probed
    /// through the public observation API in the `editor_observation` L1
    /// tests (`a_selected_ctx_arm_is_pending`,
    /// `a_selected_absent_property_is_pending`).
    Observation,
    /// Resolves only schema-declared event facts. Public template tests reject
    /// ambient roots and unknown members before the evaluator can use it.
    EventFacts,
    /// Answers nothing at all (a standalone list's caller), so it has no
    /// namespace logic to fall back through.
    Empty,
}

/// `(type, file relative to src/, coverage)`.
const INVENTORY: &[(&str, &str, Coverage)] = &[
    ("EffectiveState", "markdown/compose/context/effective_state.rs", Coverage::Probed),
    ("ResolvingLookup", "markdown/compose/context/effective_state.rs", Coverage::Probed),
    ("FrontmatterSeedState", "markdown/compose/frontmatter_interpolation.rs", Coverage::Probed),
    ("ShortcutLookup", "markdown/compose/conditions.rs", Coverage::Probed),
    ("CtxLookup", "markdown/compose/expression/ctx.rs", Coverage::Probed),
    ("EvaluationSession", "markdown/compose/expression/binding.rs", Coverage::Probed),
    ("DeferrableLookup", "markdown/compose/inline/interpolation.rs", Coverage::Probed),
    ("ScopedLookup", "markdown/compose/expression/binding.rs", Coverage::Probed),
    ("SiteLookup", "markdown/compose/site_scope.rs", Coverage::Probed),
    ("RowLookup", "markdown/lists/render.rs", Coverage::Probed),
    ("PassLookup", "markdown/schemas/slots/observe.rs", Coverage::Observation),
    ("FactsLookup", "user_events/template/mod.rs", Coverage::EventFacts),
    ("NoValues", "markdown/lists/render.rs", Coverage::Empty),
    ("Doc", "markdown/compose/expression/binding.rs", Coverage::Fixture),
    ("TestLookup", "markdown/compose/expression/mod.rs", Coverage::Fixture),
    ("Nothing", "markdown/compose/expression/absence.rs", Coverage::Fixture),
    ("Json", "markdown/compose/expression/absence.rs", Coverage::Fixture),
    ("FixtureLookup", "markdown/compose/expression/semantics.rs", Coverage::Fixture),
    ("FixtureLookup", "markdown/compose/expression/catalog/tests.rs", Coverage::Fixture),
    ("BoundLookup", "markdown/compose/directive_targets.rs", Coverage::Fixture),
    ("BoundLookup", "markdown/compose/expression/tracked_tests.rs", Coverage::Fixture),
    ("LateLookup", "markdown/compose/directive_targets.rs", Coverage::Fixture),
];

/// Every `impl … EvaluationLookup for <Type>` outside a comment, as
/// `(type, file relative to src/)`.
fn scanned_implementations() -> Vec<(String, String)> {
    let src = biscuit_test_harness::manifest_dir!().join("src");
    let mut found = Vec::new();
    let mut pending = vec![src.clone()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for line in text.lines() {
                let line = line.trim_start();
                if line.starts_with("//") || !line.starts_with("impl") {
                    continue;
                }
                let Some((_, rest)) = line.split_once("EvaluationLookup for ") else {
                    continue;
                };
                let name: String =
                    rest.chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
                let relative = path.strip_prefix(&src).unwrap().to_string_lossy().replace('\\', "/");
                found.push((name, relative));
            }
        }
    }
    found.sort();
    found
}

#[test]
fn the_inventory_lists_every_lookup_implementation() {
    let mut listed: Vec<(String, String)> = INVENTORY
        .iter()
        .map(|(name, file, _)| ((*name).to_string(), (*file).to_string()))
        .collect();
    listed.sort();
    assert_eq!(
        scanned_implementations(),
        listed,
        "an EvaluationLookup was added or removed: classify it in INVENTORY and, if it \
         resolves names itself, probe it below"
    );
}

const DOCUMENT_ENV: &str = "from-the-document";

fn context() -> ComposeContext {
    ComposeContext::fixed_for_testing()
}

fn state() -> EffectiveState {
    EffectiveStateBuilder::new()
        .with_frontmatter(
            [("env".to_string(), json!(DOCUMENT_ENV)), ("local".to_string(), json!(DOCUMENT_ENV))]
                .into_iter()
                .collect(),
        )
        .with_context(context())
        .build()
        .unwrap()
}

/// A bare name is never `ctx`; `ctx.<name>` is.
#[track_caller]
fn assert_bare_name_is_a_document_property(name: &str, lookup: &dyn EvaluationLookup) {
    assert_eq!(
        lookup.resolve("today").unwrap(),
        ResolvedBinding::Document { value: None },
        "{name}: a bare `today` must not read ctx.today"
    );
    assert!(
        matches!(lookup.resolve("ctx.today").unwrap(), ResolvedBinding::Namespace { value: Some(_) }),
        "{name}: ctx.today still resolves"
    );
}

/// `env` is the namespace, never the document's `env` key; `fm.env` is.
#[track_caller]
fn assert_reserved_roots_win(name: &str, lookup: &dyn EvaluationLookup) {
    let env = lookup.resolve("env").unwrap();
    assert!(
        matches!(&env, ResolvedBinding::Namespace { value } if *value != Some(json!(DOCUMENT_ENV))),
        "{name}: bare env read the document: {env:?}"
    );
    assert_eq!(
        lookup.resolve("fm.env").unwrap().into_value(),
        Some(json!(DOCUMENT_ENV)),
        "{name}: fm.env reads the document"
    );
}

/// `local` is the lexical namespace: with no scope it has no bindings and
/// never reads the document's `local` key; `fm.local` does.
#[track_caller]
fn assert_local_root_is_not_the_document(name: &str, lookup: &dyn EvaluationLookup) {
    for path in ["local", "local.x", "local.local"] {
        let binding = lookup.resolve(path).unwrap();
        assert!(
            matches!(&binding, ResolvedBinding::Namespace { value: None }),
            "{name}: `{path}` must be absent, got {binding:?}"
        );
    }
    assert_eq!(
        lookup.resolve("fm.local").unwrap().into_value(),
        Some(json!(DOCUMENT_ENV)),
        "{name}: fm.local reads the document"
    );
}

#[test]
fn every_production_lookup_keeps_bare_names_out_of_ctx() {
    let state = state();
    let file_context = biscuit_file::FileResolutionContext::new(std::env::temp_dir());
    let resolution = ResolutionContext::new(file_context.clone());
    let environment = std::collections::HashMap::new();
    let data = json!({ "env": DOCUMENT_ENV, "local": DOCUMENT_ENV });
    let view = std::sync::Arc::new(BindingView::builder(ScopeId::new("parity")).build().unwrap());

    for (name, _, coverage) in INVENTORY {
        if *coverage != Coverage::Probed {
            continue;
        }
        match *name {
            "EffectiveState" => {
                assert_bare_name_is_a_document_property(name, &state);
                assert_reserved_roots_win(name, &state);
                assert_local_root_is_not_the_document(name, &state);
            }
            "ResolvingLookup" => {
                let lookup = ResolvingLookup::new(&state, resolution.clone());
                assert_bare_name_is_a_document_property(name, &lookup);
                assert_reserved_roots_win(name, &lookup);
                assert_local_root_is_not_the_document(name, &lookup);
            }
            "DeferrableLookup" => {
                let lookup = deferrable_lookup_for_tests(&state, resolution.clone());
                assert_bare_name_is_a_document_property(name, &lookup);
                assert_reserved_roots_win(name, &lookup);
                assert_local_root_is_not_the_document(name, &lookup);
            }
            "EvaluationSession" => {
                let session = EvaluationSession::associate(view.clone(), &state, []).unwrap();
                assert_bare_name_is_a_document_property(name, &session);
                assert_reserved_roots_win(name, &session);
                assert_local_root_is_not_the_document(name, &session);
            }
            "ScopedLookup" => {
                // A local named like a reserved root must not shadow it.
                let scope = LexicalScope::new(vec![("env".to_string(), json!("local-env"))]);
                let lookup = ScopedLookup::new(&state, scope);
                assert_bare_name_is_a_document_property(name, &lookup);
                assert_reserved_roots_win(name, &lookup);
                assert_local_root_is_not_the_document(name, &lookup);
            }
            "SiteLookup" => {
                let ranges = crate::markdown::compose::body_origin::ScopeRanges::default();
                let lookup = crate::markdown::compose::site_scope::SiteLookup::new(&state, &ranges, None);
                assert_bare_name_is_a_document_property(name, &lookup);
                assert_reserved_roots_win(name, &lookup);
                assert_local_root_is_not_the_document(name, &lookup);
            }
            "FrontmatterSeedState" => {
                let seed = FrontmatterSeedState::new(
                    serde_json::Map::from_iter([
                        ("env".to_string(), json!(DOCUMENT_ENV)),
                        ("local".to_string(), json!(DOCUMENT_ENV)),
                    ]),
                    context(),
                );
                assert_bare_name_is_a_document_property(name, &seed);
                assert_reserved_roots_win(name, &seed);
                assert_local_root_is_not_the_document(name, &seed);
            }
            "ShortcutLookup" => {
                let lookup = ShortcutLookup::new(&data, &file_context);
                assert_bare_name_is_a_document_property(name, &lookup);
                assert_reserved_roots_win(name, &lookup);
                assert_local_root_is_not_the_document(name, &lookup);
            }
            "CtxLookup" => {
                // Context-only: there is no document to read, so only the
                // fallback half applies.
                let lookup = CtxLookup::new(Path::new("."), &environment);
                assert_bare_name_is_a_document_property(name, &lookup);
                assert_eq!(lookup.resolve("local.x").unwrap().into_value(), None);
            }
            "RowLookup" => {
                // The row authors `env` and `local`; neither shadows the
                // reserved root, and `fm.` reads the row.
                let row = serde_json::Map::from_iter([
                    ("env".to_string(), json!(DOCUMENT_ENV)),
                    ("local".to_string(), json!(DOCUMENT_ENV)),
                ]);
                crate::markdown::lists::render::with_row_lookup_for_tests(&state, &row, &resolution, |lookup| {
                    assert_bare_name_is_a_document_property(name, lookup);
                    assert_reserved_roots_win(name, lookup);
                    assert_local_root_is_not_the_document(name, lookup);
                });
            }
            other => panic!("{other} is marked Probed but has no probe"),
        }
    }
}

/// The probes above would pass vacuously if `today` were not a context key.
#[test]
fn the_probe_name_is_a_captured_context_key() {
    assert_eq!(context().get("today"), Some(&Value::String("2024-06-15".to_string())));
}
