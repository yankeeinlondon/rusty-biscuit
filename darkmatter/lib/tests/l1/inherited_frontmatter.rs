//! `ComposeOptions::with_inherited_frontmatter`: a caller's live state merges
//! beneath the document's own frontmatter. The document wins, a gap takes the
//! inherited value as data, and each value taken keeps the source that wrote
//! it, which the report exports and file references resolve from.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{
    CallerInputRecord, ComposeContext, ComposeOptions, ComposeReport, SourceTier, Supplier, ValuePathSegment, ValueSource,
    ValueSources,
};
use serde_json::{Value, json};
use tempfile::TempDir;

struct Repo {
    _temp: TempDir,
    root: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let temp = TempDir::new().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(temp.path()).expect("canonical temp dir");
        std::fs::create_dir_all(root.join(".git")).expect("git marker");
        Self { _temp: temp, root }
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.root.join(name);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("folder");
        std::fs::write(&path, text).expect("write");
        path
    }

    fn origin(&self, folder: &str) -> FileResolutionContext {
        FileResolutionContext::new(self.root.join(folder)).with_repository_root(&self.root)
    }

    /// A sender in `folder`: every value is its own unless `deeper` names
    /// another folder for a path.
    fn sources(&self, folder: &str, deeper: &[(&[&str], &str)]) -> Arc<ValueSources> {
        let mut sources = ValueSources::new();
        sources.record(Vec::new(), ValueSource::new(SourceTier::Document, sender(folder), self.origin(folder)));
        for (path, folder) in deeper {
            sources.record(keys(path), ValueSource::new(SourceTier::Inherited, sender(folder), self.origin(folder)));
        }
        Arc::new(sources)
    }

    fn options(&self, path: &Path) -> ComposeOptions {
        ComposeOptions::new_with_context(ComposeContext::capture_for_content(&self.root, "")).with_source_file(path)
    }

    fn compose(&self, path: &Path, options: ComposeOptions) -> darkmatter::markdown::MarkdownResult<(Markdown, ComposeReport)> {
        let request = crate::request_support::request(options);
        Markdown::try_from(path).expect("document loads").compose_with(&request)
    }
}

fn sender(folder: &str) -> Supplier {
    Supplier::new(format!("the document in `{folder}`"))
}

fn keys(path: &[&str]) -> Vec<ValuePathSegment> {
    path.iter().map(|key| ValuePathSegment::Key((*key).to_string())).collect()
}

fn inherited(values: Value) -> Arc<serde_json::Map<String, Value>> {
    Arc::new(values.as_object().expect("an object").clone())
}

fn native(path: PathBuf) -> Value {
    json!(path.to_string_lossy())
}

fn tier(report: &ComposeReport, path: &[&str]) -> Option<SourceTier> {
    report.value_winners().source_at(&keys(path)).map(ValueSource::tier)
}

#[test]
fn the_document_wins_and_a_gap_takes_the_inherited_value_in_child_first_order() {
    let repo = Repo::new();
    let path = repo.write(
        "tasks/child.md",
        "---\na: child\nmap:\n  x: 1\n  z: null\nlist: [1]\nnulled: null\nempty: {}\nscalar: 7\n---\nBody.\n",
    );
    let values = inherited(json!({
        "parent_only": "p", "a": "parent", "map": {"y": 2, "x": 9, "z": 3}, "list": [9, 9], "nulled": "n",
        "empty": {"k": 1}, "scalar": {"deep": true}, "late": [],
    }));
    let options = repo.options(&path).with_inherited_frontmatter(values, repo.sources("router", &[]));
    let (composed, report) = repo.compose(&path, options).expect("composes");

    let frontmatter = composed.frontmatter().as_map();
    let order: Vec<&str> = frontmatter.keys().map(String::as_str).collect();
    assert_eq!(order, ["a", "map", "list", "nulled", "empty", "scalar", "parent_only", "late"]);
    assert_eq!(frontmatter["a"], json!("child"));
    assert_eq!(frontmatter["map"], json!({"x": 1, "z": 3, "y": 2}));
    assert_eq!(frontmatter["map"].as_object().unwrap().keys().collect::<Vec<_>>(), ["x", "z", "y"]);
    assert_eq!(frontmatter["list"], json!([1]), "a list is replaced whole");
    assert_eq!(frontmatter["nulled"], json!("n"), "an authored null yields");
    assert_eq!(frontmatter["empty"], json!({"k": 1}));
    assert_eq!(frontmatter["scalar"], json!(7), "a scalar owns the whole subtree");
    assert_eq!(frontmatter["late"], json!([]));

    for taken in [&["parent_only"][..], &["map", "y"], &["map", "z"], &["nulled"], &["empty", "k"], &["late"]] {
        assert_eq!(tier(&report, taken), Some(SourceTier::Inherited), "{taken:?}");
    }
    for own in [&["a"][..], &["map", "x"], &["map"], &["list"], &["scalar"], &["empty"]] {
        assert_eq!(tier(&report, own), None, "{own:?} is the document's");
    }
    let winner = report.value_winners().source_at(&keys(&["map", "y"])).unwrap();
    assert_eq!(winner.supplier(), &sender("router"), "the sender's supplier is carried unchanged");
    assert_eq!(winner.context().cwd(), repo.root.join("router"));
}

#[test]
fn an_inherited_value_is_never_scanned() {
    let repo = Repo::new();
    let path = repo.write("tasks/child.md", "---\nown: \"{{ 1 + 1 }}\"\n---\n{{ note }}|{{ command }}|{{ own }}\n");
    let values = inherited(json!({ "note": "{{ 1 + 1 }} and {{{ raw }}}", "command": "$(echo ran)" }));
    let options = repo.options(&path).with_inherited_frontmatter(values, repo.sources("router", &[]));
    let (composed, report) = repo.compose(&path, options).expect("composes");

    let frontmatter = composed.frontmatter().as_map();
    assert_eq!(frontmatter["note"], json!("{{ 1 + 1 }} and {{{ raw }}}"));
    assert_eq!(frontmatter["command"], json!("$(echo ran)"));
    assert_eq!(frontmatter["own"], json!(2), "the document's own template still evaluates");
    assert!(composed.content().contains("{{ 1 + 1 }} and {{{ raw }}}|$(echo ran)|2"), "{}", composed.content());
    assert_eq!(report.frontmatter_shell_expansions_applied, 0);
}

#[test]
fn each_leaf_of_a_merged_mapping_resolves_from_the_file_that_wrote_it() {
    let repo = Repo::new();
    for folder in ["router", "tasks", "far"] {
        repo.write(&format!("{folder}/spec.md"), folder);
        repo.write(&format!("{folder}/notes.md"), folder);
    }
    let path = repo.write(
        "tasks/child.md",
        "---\n$schema:\n  plan: file\n  inputs:\n    spec: file\n    notes: file\n    deep: file\ninputs:\n  notes: ./notes.md\n---\nBody.\n",
    );
    let values = inherited(json!({
        "plan": "./spec.md",
        "inputs": {"spec": "./spec.md", "notes": "./spec.md", "deep": "./notes.md"},
    }));
    let sources = repo.sources("router", &[(&["inputs", "deep"], "far")]);
    let options = repo.options(&path).with_inherited_frontmatter(values, sources);
    let (composed, report) = repo.compose(&path, options).expect("composes");

    let frontmatter = composed.frontmatter().as_map();
    assert_eq!(frontmatter["plan"], native(repo.root.join("router/spec.md")));
    assert_eq!(frontmatter["inputs"]["spec"], native(repo.root.join("router/spec.md")));
    assert_eq!(frontmatter["inputs"]["deep"], native(repo.root.join("far/notes.md")), "a forwarded leaf keeps its first supplier");
    let notes = frontmatter["inputs"]["notes"].as_str().expect("a path");
    assert_eq!(
        biscuit_file::canonicalize_simplified(&repo.root.join("tasks").join(notes)).unwrap(),
        repo.root.join("tasks/notes.md"),
        "the document's own leaf resolves beside the document",
    );
    assert_eq!(frontmatter["inputs"].as_object().unwrap().keys().collect::<Vec<_>>(), ["notes", "spec", "deep"]);

    let winners = report.value_winners();
    assert_eq!(winners.source_at(&keys(&["inputs", "spec"])).unwrap().context().cwd(), repo.root.join("router"));
    assert_eq!(winners.source_at(&keys(&["inputs", "deep"])).unwrap().context().cwd(), repo.root.join("far"));
    assert_eq!(winners.source_at(&keys(&["inputs", "deep"])).unwrap().supplier(), &sender("far"));
    assert_eq!(tier(&report, &["inputs", "deep"]), Some(SourceTier::Inherited));
    assert_eq!(tier(&report, &["inputs", "notes"]), None);
}

#[test]
fn a_mapping_taken_whole_keeps_the_sources_recorded_below_it() {
    let repo = Repo::new();
    for folder in ["router", "tasks", "far"] {
        repo.write(&format!("{folder}/spec.md"), folder);
    }
    let path = repo.write("tasks/child.md", "---\n$schema:\n  inputs:\n    spec: file\n    deep: file\n---\nBody.\n");
    let values = inherited(json!({ "inputs": {"spec": "./spec.md", "deep": "./spec.md"} }));
    let sources = repo.sources("router", &[(&["inputs", "deep"], "far")]);
    let (composed, report) =
        repo.compose(&path, repo.options(&path).with_inherited_frontmatter(values, sources)).expect("composes");

    let inputs = &composed.frontmatter().as_map()["inputs"];
    assert_eq!(inputs["spec"], native(repo.root.join("router/spec.md")));
    assert_eq!(inputs["deep"], native(repo.root.join("far/spec.md")));
    assert_eq!(report.value_winners().source_of("inputs").unwrap().context().cwd(), repo.root.join("router"));
    assert_eq!(
        report.value_winners().source_at(&keys(&["inputs", "deep"])).unwrap().context().cwd(),
        repo.root.join("far"),
    );
}

#[test]
fn equal_values_from_two_senders_keep_their_own_sources() {
    let repo = Repo::new();
    repo.write("one/spec.md", "one");
    repo.write("two/spec.md", "two");
    let path = repo.write("tasks/child.md", "---\n$schema:\n  spec: file\n---\nBody.\n");
    let from = |folder: &str| {
        let options = repo
            .options(&path)
            .with_inherited_frontmatter(inherited(json!({ "spec": "./spec.md" })), repo.sources(folder, &[]));
        repo.compose(&path, options).expect("composes")
    };
    let (one, one_report) = from("one");
    let (two, two_report) = from("two");
    assert_eq!(one.frontmatter().as_map()["spec"], native(repo.root.join("one/spec.md")));
    assert_eq!(two.frontmatter().as_map()["spec"], native(repo.root.join("two/spec.md")));
    assert_ne!(one_report.value_winners(), two_report.value_winners());
}

#[test]
fn a_missing_inherited_file_is_reported_from_its_supplier() {
    let repo = Repo::new();
    repo.write("tasks/absent.md", "a decoy beside the receiving document");
    let path = repo.write("tasks/child.md", "---\n$schema:\n  spec: file(eager)\n---\nBody.\n");
    let options = repo
        .options(&path)
        .with_inherited_frontmatter(inherited(json!({ "spec": "./absent.md" })), repo.sources("router", &[]));
    let error = repo.compose(&path, options).expect_err("the supplier's folder has no such file");
    let diagnostics = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(&error);
    let rendered = format!("{diagnostics:?}");
    let codes: Vec<&str> = diagnostics.iter().map(|diagnostic| diagnostic.code.as_str()).collect();
    assert_eq!(codes, ["dm.schema.invalid_file_reference"], "the registered code is unchanged");
    assert!(
        rendered.contains(&repo.root.join("router").to_string_lossy().to_string()),
        "the failure names the supplier's folder: {rendered}",
    );
    assert!(rendered.contains("the document in `router`"), "the failure names the supplier: {rendered}");
}

#[test]
fn every_explicit_input_outranks_inherited_state_and_reports_its_tier() {
    let repo = Repo::new();
    let path = repo.write(
        "tasks/child.md",
        "---\n$schema:\n  filled: string(default(\"schema\"))\nkept: child\n---\nBody.\n",
    );
    let values = inherited(json!({
        "set": "parent", "data": "parent", "runtime": "parent", "cleared": "parent", "nulled": null, "kept": "parent",
        "plain": "parent",
    }));
    let defaults = [
        ("cleared".to_string(), CallerInputRecord::new(json!("fallback"), repo.origin("defaults"))),
        ("nulled".to_string(), CallerInputRecord::new(json!("fallback"), repo.origin("defaults"))),
        ("plain".to_string(), CallerInputRecord::new(json!("unused"), repo.origin("defaults"))),
    ]
    .into_iter()
    .collect();
    let options = repo
        .options(&path)
        .with_inherited_frontmatter(values, repo.sources("router", &[]))
        .with_set_overrides(json!({ "set": "invocation" }))
        .with_data_overrides(json!({ "data": "input", "runtime": "written", "cleared": null }))
        .with_value_tiers([("runtime".to_string(), SourceTier::Runtime)])
        .with_data_defaults(defaults);
    let (composed, report) = repo.compose(&path, options).expect("composes");

    let frontmatter = composed.frontmatter().as_map();
    let expected = [
        ("set", "invocation", Some(SourceTier::Invocation)),
        ("data", "input", Some(SourceTier::Input)),
        ("runtime", "written", Some(SourceTier::Runtime)),
        ("cleared", "fallback", Some(SourceTier::DataDefault)),
        ("nulled", "fallback", Some(SourceTier::DataDefault)),
        ("plain", "parent", Some(SourceTier::Inherited)),
        ("kept", "child", None),
        ("filled", "schema", Some(SourceTier::SchemaDefault)),
    ];
    for (key, value, winner) in expected {
        assert_eq!(frontmatter[key], json!(value), "{key}");
        assert_eq!(tier(&report, &[key]), winner, "{key}");
    }
    assert_eq!(
        report.value_winners().source_of("cleared").unwrap().context().cwd(),
        repo.root.join("defaults"),
        "an explicit null clears the inherited value and the fallback fills it",
    );
}

#[test]
fn an_included_child_takes_the_composed_state_less_the_isolated_keys() {
    let repo = Repo::new();
    repo.write("tasks/child.md", "[{{ topic }}] [{{ guarded }}]\n");
    let path = repo.write(
        "tasks/parent.md",
        "---\n$schema:\n  guarded: string(isolated)\n---\nparent={{ guarded }}\n\n::file ./child.md\n",
    );
    let values = inherited(json!({ "topic": "auth", "guarded": "secret" }));
    let options = repo.options(&path).with_inherited_frontmatter(values, repo.sources("router", &[]));
    let (composed, report) = repo.compose(&path, options).expect("composes");

    let body = composed.content();
    assert!(body.contains("parent=secret"), "the receiving document reads the key: {body}");
    assert!(body.contains("[auth]"), "its child inherits the rest: {body}");
    assert!(!body.contains("[secret]"), "its child never inherits the isolated key: {body}");
    assert!(report.isolated_keys().expect("a root report").contains("guarded"));
}

#[test]
fn a_frontmatter_only_preparation_reports_winners_and_isolation() {
    let repo = Repo::new();
    let path = repo.write("tasks/child.md", "---\n$schema:\n  guarded: string(isolated)\n---\n{{ untouched }}\n");
    let options = repo
        .options(&path)
        .only_frontmatter_surface()
        .with_inherited_frontmatter(inherited(json!({ "topic": "auth" })), repo.sources("router", &[]));
    let (composed, report) = repo.compose(&path, options).expect("prepares");

    assert_eq!(composed.frontmatter().as_map()["topic"], json!("auth"));
    assert_eq!(tier(&report, &["topic"]), Some(SourceTier::Inherited));
    assert!(report.isolated_keys().expect("a root report").contains("guarded"));
}
