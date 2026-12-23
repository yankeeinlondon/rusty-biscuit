//! The symbol calls and `blast_radius()` through the one dispatch entry:
//! argument validation, document scope, read-gate admission before any
//! probe, request-local memoization that re-admits on every use, and the
//! passive deferral. `publication` holds what a scope's publication serves.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use sniff::filesystem::repo::{Package, RepoInfo};

use super::super::call_function;
use super::report_options;
use crate::markdown::compose::context::repository_scope_catalog;
use crate::markdown::compose::expression::data::ObservationKind;
use crate::markdown::compose::expression::read_gate::{GateRefusal, ReadGate, ReadLocation, ReadTarget};
use crate::markdown::compose::expression::{ExpressionError, ResolutionContext};

#[cfg(feature = "work-counters")]
#[path = "blast_radius_publication_tests.rs"]
mod publication;

const LIB: &str = "pub fn alpha() {}\n\npub struct Widget;\n\nfn private_helper() {}\n";
const SECRET: &str = "pub fn hidden_secret() {}\n";
const OTHER: &str = "pub struct Widget;\n\npub fn beta() {}\n";

struct Fixture {
    _temp: tempfile::TempDir,
    root: PathBuf,
}

impl Fixture {
    /// A checkout with one area `a` holding packages `a/lib` and `a/other`.
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(temp.path()).unwrap().join("repo");
        for (path, text) in [
            ("a/lib/src/lib.rs", LIB),
            ("a/lib/src/secret.rs", SECRET),
            ("a/other/src/lib.rs", OTHER),
            ("a/lib/docs/page.md", "# Page\n"),
            ("a/docs/guide.md", "# Guide\n"),
            ("notes/readme.md", "# Notes\n"),
        ] {
            let full = root.join(path);
            std::fs::create_dir_all(full.parent().unwrap()).unwrap();
            std::fs::write(full, text).unwrap();
        }
        Self { _temp: temp, root }
    }

    fn topology(&self) -> RepoInfo {
        let package = |name: &str, relative: &str| Package {
            name: name.to_owned(),
            relative: relative.to_owned(),
            package_area: "a".to_owned(),
            path: self.root.join(relative),
            ..Package::default()
        };
        RepoInfo {
            is_monorepo: true,
            root: self.root.clone(),
            packages: Some(vec![package("a-lib", "a/lib"), package("a-other", "a/other")]),
            ..RepoInfo::default()
        }
    }

    /// The context of a document in `directory` (relative to the checkout),
    /// its database under the fixture.
    fn context(&self, directory: &str) -> ResolutionContext {
        self.context_with_env(directory, HashMap::from([(
            "TREE_HUGGER_DB".to_owned(),
            biscuit_file::to_forward_slash_string(&self.database()),
        )]))
    }

    fn database(&self) -> PathBuf {
        self._temp.path().join("th.db")
    }

    fn context_with_env(&self, directory: &str, env: HashMap<String, String>) -> ResolutionContext {
        let cwd = self.root.join(directory);
        let file = biscuit_file::FileResolutionContext::from_snapshot(&cwd, Some(self._temp.path().join("home")), env)
            .with_repository_root(&self.root)
            .with_repository_scope_catalog(repository_scope_catalog(&self.topology(), &self.root).unwrap());
        let mut context = ResolutionContext::new(file).with_repository_root(&self.root);
        context.cwd = cwd;
        context
    }
}

fn call(name: &str, args: Vec<Value>, context: &ResolutionContext) -> Result<Value, ExpressionError> {
    call_function(name, &args, Some(context)).expect("registered")
}

fn qualified_names(value: &Value) -> Vec<String> {
    value.as_array().unwrap().iter().map(|record| record["qualified_name"].as_str().unwrap().to_owned()).collect()
}

/// The registered code and detail of a failed call.
fn coded(result: Result<Value, ExpressionError>) -> (&'static str, Value) {
    match result {
        Err(ExpressionError::BlastRadius { code, detail, .. }) => (code, *detail),
        other => panic!("expected a blast-radius failure, got {other:?}"),
    }
}

#[test]
fn a_name_alone_searches_the_document_package_else_its_area_else_nothing() {
    let fixture = Fixture::new();
    let package = call("get_symbols", vec![json!("*")], &fixture.context("a/lib/docs")).unwrap();
    assert_eq!(qualified_names(&package), ["Widget", "alpha", "hidden_secret", "private_helper"]);
    let record = &package[0];
    assert_eq!(record["path"], "a/lib/src/lib.rs");
    assert_eq!(record["span"]["line"], 3);
    assert_eq!(record["kind"].as_str().map(str::is_empty), Some(false));

    let area = call("get_symbols", vec![json!("beta")], &fixture.context("a/docs")).unwrap();
    assert_eq!(qualified_names(&area), ["beta"]);
    let outside = call("get_symbols", vec![json!("alpha")], &fixture.context("notes")).unwrap();
    assert_eq!(outside, json!([]));
}

#[test]
fn a_path_glob_searches_the_files_it_selects_and_no_match_is_empty_or_null() {
    let fixture = Fixture::new();
    let context = fixture.context("notes");
    let found = call("get_symbols", vec![json!("a/other/**#*")], &context).unwrap();
    assert_eq!(qualified_names(&found), ["Widget", "beta"]);
    let explicit = call("get_symbols", vec![json!("../a/lib/src/lib.rs#alp*")], &context).unwrap();
    assert_eq!(qualified_names(&explicit), ["alpha"]);
    let object = call("find_symbol", vec![json!({ "name": "a/**#beta" })], &context).unwrap();
    assert_eq!(object["path"], "a/other/src/lib.rs");
    assert_eq!(call("get_symbols", vec![json!("a/**#Nothing*")], &context).unwrap(), json!([]));
    assert_eq!(call("find_symbol", vec![json!("a/**#Nothing*")], &context).unwrap(), Value::Null);
}

#[test]
fn every_invalid_query_is_an_invalid_symbol_query_with_its_reason() {
    let fixture = Fixture::new();
    let context = fixture.context("a/lib/docs");
    for (argument, query, reason) in [
        (json!(""), "", "empty"),
        (json!({}), "{}", "missing_name"),
        (json!({ "name": "x", "extra": 1 }), "{\"name\":\"x\",\"extra\":1}", "unknown_key"),
        (json!({ "name": [] }), "{\"name\":[]}", "not_a_query"),
        (json!(["alpha"]), "[\"alpha\"]", "not_a_query"),
        (json!("#alpha"), "#alpha", "empty_path"),
        (json!("src/**#"), "src/**#", "empty_name"),
        (json!("[a"), "[a", "invalid_name_glob"),
    ] {
        for function in ["get_symbols", "find_symbol"] {
            let (code, detail) = coded(call(function, vec![argument.clone()], &context));
            assert_eq!(code, "blast-radius/invalid-symbol-query", "{function}({argument})");
            assert_eq!(detail, json!({ "query": query, "reason": reason }), "{function}({argument})");
        }
    }
}

#[test]
fn public_symbols_are_unique_spellings_of_exported_declarations_in_scope() {
    let fixture = Fixture::new();
    // `Widget` is declared in both packages of the area, so an entry naming
    // it is ambiguous; the private helper is not exported.
    let package = call("get_public_symbols", vec![], &fixture.context("a/lib/docs")).unwrap();
    assert_eq!(package, json!(["alpha", "hidden_secret"]));
    let area = call("get_public_symbols", vec![], &fixture.context("a/docs")).unwrap();
    assert_eq!(area, json!(["alpha", "beta", "hidden_secret"]));
    assert_eq!(call("get_public_symbols", vec![], &fixture.context("notes")).unwrap(), json!([]));
}

#[test]
fn an_index_that_cannot_be_opened_is_a_recoverable_typed_failure() {
    let fixture = Fixture::new();
    let context = fixture.context_with_env("a/lib/docs", HashMap::from([("TREE_HUGGER_DB".to_owned(), String::new())]));
    let error = call("get_public_symbols", vec![], &context).unwrap_err();
    assert!(error.is_recoverable_read_failure(), "`try(get_public_symbols(), [])` recovers it");
    assert_eq!(coded(Err(error)), ("blast-radius/symbol-index-unavailable", json!({ "reason": "no_database_path" })));
}

#[test]
fn one_request_indexes_each_scope_once_and_records_its_reads_on_every_use() {
    let fixture = Fixture::new();
    let context = fixture.context("a/lib/docs");
    let mark = context.data.read_mark();
    call("get_symbols", vec![json!("alpha")], &context).unwrap();
    let first = context.data.observations_since(mark);
    let mark = context.data.read_mark();
    call("find_symbol", vec![json!("Widget")], &context).unwrap();
    let second = context.data.observations_since(mark);
    assert_eq!(context.data.symbol_memo().computed(), 1, "both calls share one index of the package");
    assert_eq!(first, second, "a memoized answer records the same inputs as the first use");
    let lib = biscuit_file::to_forward_slash_string(&fixture.root.join("a/lib/src/lib.rs"));
    assert!(
        first.iter().any(|observation| observation.kind == ObservationKind::File && observation.entry == lib && observation.hash.is_some()),
        "{first:?}"
    );
    assert!(first.iter().any(|observation| observation.kind == ObservationKind::Listing), "{first:?}");
}

/// A gate refusing one file, which records every target it is asked about.
#[derive(Debug)]
struct DenyingGate {
    denied: PathBuf,
    deny: AtomicBool,
    asked: Mutex<Vec<ReadTarget>>,
}

impl DenyingGate {
    fn new(denied: PathBuf, deny: bool) -> Arc<Self> {
        Arc::new(Self { denied, deny: AtomicBool::new(deny), asked: Mutex::new(Vec::new()) })
    }

    fn refuses(&self, target: &ReadTarget) -> bool {
        self.deny.load(Ordering::SeqCst) && target.location == ReadLocation::Local(self.denied.clone())
    }
}

impl ReadGate for DenyingGate {
    fn check(&self, target: &ReadTarget) -> Result<(), GateRefusal> {
        self.asked.lock().unwrap().push(target.clone());
        if self.refuses(target) { Err(GateRefusal::Denied) } else { Ok(()) }
    }

    fn admits_listed(&self, target: &ReadTarget) -> bool {
        self.asked.lock().unwrap().push(target.clone());
        !self.refuses(target)
    }
}

fn gated(context: &ResolutionContext, gate: &Arc<DenyingGate>) -> ResolutionContext {
    let mut gated = context.clone();
    gated.slot_gate = Some(Arc::clone(gate) as Arc<dyn ReadGate>);
    gated
}

#[test]
fn a_refused_file_is_never_read_and_a_warm_memo_or_cache_does_not_reveal_it() {
    let fixture = Fixture::new();
    let secret = fixture.root.join("a/lib/src/secret.rs");
    let secret_entry = biscuit_file::to_forward_slash_string(&secret);
    let context = fixture.context("a/lib/docs");
    // Warm the request memo and the database with an ungated read of it.
    let open = call("get_symbols", vec![json!("hidden*")], &context).unwrap();
    assert_eq!(qualified_names(&open), ["hidden_secret"]);

    let gate = DenyingGate::new(secret.clone(), true);
    let slot = gated(&context, &gate);
    let mark = context.data.read_mark();
    assert_eq!(call("get_symbols", vec![json!("hidden*")], &slot).unwrap(), json!([]));
    assert_eq!(call("get_public_symbols", vec![], &slot).unwrap(), json!(["alpha"]));
    let observed = context.data.observations_since(mark);
    assert!(observed.iter().all(|observation| observation.entry != secret_entry), "{observed:?}");
    let asked = gate.asked.lock().unwrap().clone();
    assert!(asked.iter().any(|target| target.location == ReadLocation::Local(secret.clone())), "the gate decided it");

    // The same gate's memoized answer is admitted again on each use: a file
    // allowed when it was computed and refused since is no longer served.
    let gate = DenyingGate::new(secret.clone(), false);
    let slot = gated(&context, &gate);
    assert_eq!(qualified_names(&call("get_symbols", vec![json!("hidden*")], &slot).unwrap()), ["hidden_secret"]);
    gate.deny.store(true, Ordering::SeqCst);
    assert_eq!(call("get_symbols", vec![json!("hidden*")], &slot).unwrap(), json!([]));
}

/// `context` reading stored rows alone at `generation`, as an editor's slot
/// resolution does.
fn stored_only(context: &ResolutionContext, generation: u64) -> ResolutionContext {
    let mut stored = context.clone();
    stored.symbol_reading = crate::blast_radius::SymbolReading::stored_only(generation);
    stored
}

#[test]
fn a_cold_stored_only_query_answers_empty_and_asks_for_one_refresh_that_then_serves() {
    let fixture = Fixture::new();
    let context = stored_only(&fixture.context("a/lib/docs"), 0);
    // Cold: nothing is stored, nothing is analyzed, and the answer is an
    // ordinary empty value.
    assert_eq!(call("get_public_symbols", vec![], &context).unwrap(), json!([]));
    assert_eq!(call("get_symbols", vec![json!("alpha")], &context).unwrap(), json!([]));
    let refreshes = context.data.take_symbol_refreshes();
    assert_eq!(refreshes.len(), 2, "one per selection: the area and the package {refreshes:?}");
    assert!(context.data.take_symbol_refreshes().is_empty(), "taken once");

    let area = refreshes
        .iter()
        .find(|refresh| refresh.key().selection == crate::blast_radius::FileSelection::Directory("a".into()))
        .expect("the area refresh");
    let outcome = area.run(&AtomicBool::new(false)).unwrap();
    assert!(outcome.analyzed >= 3 && !outcome.canceled && outcome.published, "{outcome:?}");
    assert_eq!(outcome.roots, [fixture.root.join("a")]);
    let again = area.run(&AtomicBool::new(false)).unwrap();
    assert_eq!((again.analyzed, again.published), (0, false), "a second run confirms the publication");

    // The same request at the same generation keeps its memoized answer; the
    // published generation serves what the refresh stored.
    assert_eq!(call("get_public_symbols", vec![], &context).unwrap(), json!([]));
    let published = stored_only(&context, 1);
    assert_eq!(call("get_public_symbols", vec![], &published).unwrap(), json!(["alpha", "hidden_secret"]));
    let requested: Vec<_> = published.data.take_symbol_refreshes().iter().map(|refresh| refresh.key().clone()).collect();
    assert_eq!(requested, [area.key().clone()], "a published answer asks for its scope to be verified");
}

#[test]
fn an_editor_observation_reads_the_publication_alone_and_a_canceled_refresh_publishes_nothing() {
    let fixture = Fixture::new();
    let mut context = fixture.context("a/docs");
    let remote = crate::markdown::compose::remote_fetch::RemoteFetchRuntime::cache_only(
        biscuit_file::file_reference::fetch::FetchPolicy::deny_all(),
        crate::config::network::NetworkPermission::Deny,
        None,
    );
    context.editor = Some(Arc::new(crate::markdown::compose::expression::editor_reads::EditorReads::new(
        remote,
        std::time::SystemTime::now(),
        None,
    )));
    assert_eq!(call("get_public_symbols", vec![], &context).unwrap(), json!([]), "never analyzed on the request path");
    let refreshes = context.data.take_symbol_refreshes();
    assert_eq!(refreshes.len(), 1, "{refreshes:?}");
    let outcome = refreshes[0].run(&AtomicBool::new(true)).unwrap();
    assert_eq!((outcome.analyzed, outcome.canceled, outcome.published), (0, true, false), "{outcome:?}");
    assert!(!fixture.database().exists(), "a canceled first refresh creates no database");
}

#[test]
fn report_options_default_and_refuse_explicit_null() {
    let defaults = report_options(None).unwrap();
    assert_eq!(defaults, crate::blast_radius::BlastRadiusOptions::default());
    assert_eq!(report_options(Some(&json!({}))).unwrap(), defaults);
    let explicit = report_options(Some(&json!({ "base": "head", "depth": 3, "document_roots": [] }))).unwrap();
    assert_eq!(explicit.base, sniff::filesystem::git::ChangedBase::Head);
    assert_eq!(explicit.depth.get(), 3);
    assert_eq!(explicit.document_roots, Some(Vec::new()));
    for null in [json!({ "base": null }), json!({ "depth": null }), json!({ "document_roots": null })] {
        assert!(matches!(report_options(Some(&null)), Err(ExpressionError::ContractViolation { .. })), "{null}");
    }
}

#[test]
fn the_report_call_binds_only_its_three_options() {
    let fixture = Fixture::new();
    let context = fixture.context("notes");
    let mut outside = context.clone();
    outside.repository_root = None;
    outside.file_resolution_context = biscuit_file::FileResolutionContext::from_snapshot(&outside.cwd, None, HashMap::new());
    // Accepted shapes reach the comparison, which finds no checkout here.
    for accepted in [vec![], vec![json!({})], vec![json!({ "document_roots": [] })], vec![json!({ "base": "upstream", "depth": 1 })]] {
        let (code, _) = coded(call("blast_radius", accepted.clone(), &outside));
        assert_eq!(code, "blast-radius/no-checkout", "{accepted:?}");
    }
    for refused in [
        json!({ "bases": "head" }),
        json!({ "base": "" }),
        json!({ "depth": 0 }),
        json!({ "depth": -1 }),
        json!({ "depth": 1.5 }),
        // A number element converts to text like any string argument, so a
        // mixed list is one with an element no conversion admits.
        json!({ "document_roots": ["docs", {}] }),
        json!({ "document_roots": ["docs", null] }),
        json!({ "document_roots": [["docs"]] }),
        json!({ "document_roots": [""] }),
        json!({ "document_roots": "docs" }),
        json!(null),
        json!("head"),
    ] {
        let error = call("blast_radius", vec![refused.clone()], &outside).unwrap_err();
        assert!(matches!(error, ExpressionError::Call(_)), "{refused}: {error:?}");
    }
    assert!(matches!(
        call("blast_radius", vec![json!({ "base": null })], &outside),
        Err(ExpressionError::ContractViolation { .. })
    ));
}

#[test]
fn a_passive_evaluation_defers_the_report_without_comparing() {
    let fixture = Fixture::new();
    let mut context = fixture.context("notes");
    context.passive = Some(crate::markdown::compose::passive::PassiveSession::new());
    match call("blast_radius", vec![], &context) {
        Err(ExpressionError::Unavailable(reason)) => assert_eq!(
            *reason,
            crate::markdown::compose::passive::DeferralReason::RepositoryComparison { function: "blast_radius".into() }
        ),
        other => panic!("expected a deferral, got {other:?}"),
    }
    // The symbol calls make no comparison and still answer.
    assert_eq!(qualified_names(&call("get_symbols", vec![json!("a/**#beta")], &context).unwrap()), ["beta"]);
}

#[allow(dead_code)]
fn unused(_: &Path) {}
