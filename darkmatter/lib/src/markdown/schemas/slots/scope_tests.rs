//! A schema slot's symbol queries search the validated document's scope,
//! never the defining schema file's.
//!
//! One hermetic checkout: area `a` with sibling packages `a/one` and
//! `a/two`, area-level docs, a document at the checkout root that belongs to
//! no package or area, and a shared schema in package `b/tool` (outside the
//! documented area, so using the schema file's own package would offer
//! `b/tool`'s names). The user's `permissions.file-read` admits the checkout
//! except `a/one/src/secret.rs`. Each command is one [`SlotSession`] over one
//! [`DataRuntime`], whose symbol memo counts the scope indexes it computed.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use serde_json::Value;
use simplified_schema::SchemaError;
use sniff::filesystem::repo::{Package, RepoInfo};

use super::cache::resolution_key;
use super::session::SlotSession;
use crate::config::load::{ConfigLoadMode, ConfigSnapshot};
use crate::markdown::Markdown;
use crate::markdown::compose::DataRuntime;
use crate::markdown::compose::context::repository_scope_catalog;
use crate::markdown::compose::expression::functions::blast_radius::DocumentScope;
use crate::markdown::schemas::DarkmatterSchemas;

const SCHEMA: &str = "b/tool/schemas/symbol.schema.yaml";
const SCHEMA_TEXT: &str = "kind: schema\n$schema:\n    symbol: string(no-coerce; suggest({{ try(get_public_symbols(), []) }}))\n";

struct Fixture {
    _temp: tempfile::TempDir,
    home: PathBuf,
    root: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let home = biscuit_file::canonicalize_simplified(temp.path()).unwrap();
        let root = home.join("repo");
        let fixture = Self { _temp: temp, home, root };
        let manifest = |name: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
        for (path, text) in [
            ("Cargo.toml", "[workspace]\nmembers = [\"a/one\", \"a/two\", \"b/tool\"]\nresolver = \"2\"\n".to_owned()),
            ("a/one/Cargo.toml", manifest("one")),
            ("a/one/src/lib.rs", "pub mod secret;\n\npub fn one_alpha() {}\n\npub struct OneWidget;\n".to_owned()),
            ("a/one/src/secret.rs", "pub fn one_secret() {}\n".to_owned()),
            ("a/two/Cargo.toml", manifest("two")),
            ("a/two/src/lib.rs", "pub fn two_beta() {}\n\npub enum TwoMode {\n    On,\n}\n".to_owned()),
            ("b/tool/Cargo.toml", manifest("tool")),
            ("b/tool/src/lib.rs", "pub fn tool_gamma() {}\n".to_owned()),
            (SCHEMA, SCHEMA_TEXT.to_owned()),
        ] {
            fixture.write(path, &text);
        }
        let schema = |depth: usize| format!("{}{SCHEMA}", "../".repeat(depth));
        for (path, depth) in [("a/one/docs/page.md", 3), ("a/one/docs/second.md", 3), ("a/two/docs/page.md", 3), ("a/docs/guide.md", 2), ("readme.md", 0)] {
            fixture.write(path, &format!("---\n$schema: {}\nsymbol: anything\n---\n\n# Doc\n", schema(depth)));
        }
        git2::Repository::init(&fixture.root).unwrap();
        fixture
    }

    fn path(&self, relative: &str) -> PathBuf {
        relative.split('/').fold(self.root.clone(), |path, part| path.join(part))
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn topology(&self) -> RepoInfo {
        let package = |name: &str, relative: &str, area: &str| Package {
            name: name.to_owned(),
            relative: relative.to_owned(),
            package_area: area.to_owned(),
            path: self.root.join(relative),
            ..Package::default()
        };
        RepoInfo {
            is_monorepo: true,
            root: self.root.clone(),
            packages: Some(vec![package("one", "a/one", "a"), package("two", "a/two", "a"), package("tool", "b/tool", "b")]),
            ..RepoInfo::default()
        }
    }

    /// A symbol database under the fixture.
    fn database(&self) -> String {
        biscuit_file::to_forward_slash_string(&self.home.join("symbols.db"))
    }

    /// The context of the document at `relative` in a command launched at
    /// the checkout root, with `database` as its `TREE_HUGGER_DB`.
    fn context(&self, relative: &str, database: &str) -> FileResolutionContext {
        let document = self.path(relative);
        let env = HashMap::from([("TREE_HUGGER_DB".to_owned(), database.to_owned())]);
        FileResolutionContext::from_snapshot(&self.root, Some(self.home.clone()), env)
            .with_repository_root(&self.root)
            .with_repository_scope_catalog(repository_scope_catalog(&self.topology(), &self.root).unwrap())
            .for_source(&document)
    }

    /// One command's session: the checkout is readable except the secret.
    fn session(&self, data: &DataRuntime) -> Arc<SlotSession> {
        let text = "permissions:\n    file-read:\n        - \"~/repo/**\"\n        - \"!~/repo/a/one/src/secret.rs\"\n";
        std::fs::write(self.home.join(".darkmatter.yaml"), text).unwrap();
        let reading = FileResolutionContext::from_snapshot(&self.root, Some(self.home.clone()), HashMap::new());
        let snapshot = Arc::new(ConfigSnapshot::load(&reading, None, ConfigLoadMode::Passive).unwrap());
        Arc::new(SlotSession::new(data.clone()).with_repository_root(Some(self.root.clone())).with_config_snapshot(snapshot))
    }

    /// Validates the document at `relative` in `session`'s command: the
    /// names its `symbol` property suggests (none when the list was
    /// removed), and whether the document is valid.
    fn validate(&self, session: &Arc<SlotSession>, relative: &str, database: &str) -> (Vec<String>, bool) {
        let schemas = DarkmatterSchemas::new(self.context(relative, database)).with_slot_session(Arc::clone(session));
        let markdown = Markdown::try_from(self.path(relative).as_path()).unwrap();
        let effective = schemas.effective_for(&markdown).unwrap().expect("the document names a schema");
        let report = schemas.validate(&markdown).unwrap();
        (suggestions(&effective.json_schema["properties"]["symbol"]), report.valid && report.problems.is_empty())
    }
}

/// Every name a `x-darkmatter-suggest` list under `schema` holds.
fn suggestions(schema: &Value) -> Vec<String> {
    match schema {
        Value::Object(map) => map
            .iter()
            .flat_map(|(key, value)| match (key.as_str(), value) {
                ("x-darkmatter-suggest", Value::Array(names)) => names.iter().filter_map(Value::as_str).map(str::to_owned).collect(),
                _ => suggestions(value),
            })
            .collect(),
        Value::Array(items) => items.iter().flat_map(suggestions).collect(),
        _ => Vec::new(),
    }
}

#[test]
fn a_slot_suggests_the_validated_documents_scope_and_one_command_indexes_it_once() {
    let fixture = Fixture::new();
    let data = DataRuntime::new();
    let session = fixture.session(&data);
    let database = fixture.database();

    let (one, valid) = fixture.validate(&session, "a/one/docs/page.md", &database);
    assert!(valid);
    assert!(one.contains(&"one_alpha".to_owned()) && one.contains(&"OneWidget".to_owned()), "{one:?}");
    assert!(!one.iter().any(|name| name.starts_with("two") || name.starts_with("Two") || name == "tool_gamma"), "{one:?}");
    assert!(!one.contains(&"one_secret".to_owned()), "a file the policy denies is never offered: {one:?}");

    let (two, _) = fixture.validate(&session, "a/two/docs/page.md", &database);
    assert!(two.contains(&"two_beta".to_owned()) && two.contains(&"TwoMode".to_owned()), "{two:?}");
    assert!(!two.iter().any(|name| name.starts_with("one") || name == "OneWidget" || name == "tool_gamma"), "{two:?}");

    let (area, valid) = fixture.validate(&session, "a/docs/guide.md", &database);
    assert!(valid);
    for name in ["one_alpha", "OneWidget", "two_beta", "TwoMode"] {
        assert!(area.contains(&name.to_owned()), "the area doc is offered `{name}`: {area:?}");
    }
    assert!(!area.contains(&"tool_gamma".to_owned()) && !area.contains(&"one_secret".to_owned()), "{area:?}");

    let (second, _) = fixture.validate(&session, "a/one/docs/second.md", &database);
    assert_eq!(second, one, "a document in the same scope is offered the same names");
    assert_eq!(data.symbol_memo().computed(), 1, "every document of area `a` shares the one area index");

    let (unowned, valid) = fixture.validate(&session, "readme.md", &database);
    assert!(unowned.is_empty(), "a document outside every package and area is offered nothing: {unowned:?}");
    assert!(valid, "an empty list leaves an ordinary string");
    assert_eq!(data.symbol_memo().computed(), 1, "a document with no scope queries nothing");

    let reads = data.read_set();
    let read = |relative: &str| reads.iter().any(|entry| entry.ends_with(relative));
    assert!(read("a/one/src/lib.rs") && read("a/two/src/lib.rs"), "{reads:?}");
    assert!(!read("a/one/src/secret.rs") && !read("b/tool/src/lib.rs"), "{reads:?}");
}

#[test]
fn an_unavailable_index_leaves_an_ordinary_string_and_validation_passing() {
    let fixture = Fixture::new();
    fixture.write("blocked", "a file, so no database opens beneath it\n");
    let database = biscuit_file::to_forward_slash_string(&fixture.path("blocked").join("symbols.db"));
    let session = fixture.session(&DataRuntime::new());
    let (names, valid) = fixture.validate(&session, "a/one/docs/page.md", &database);
    assert!(names.is_empty(), "{names:?}");
    assert!(valid);
}

/// A suggested name is advisory: the next command may take it from the
/// scope's publication, until that was last verified more than an hour ago.
#[test]
fn a_changed_source_is_offered_to_the_first_command_past_the_bound() {
    let fixture = Fixture::new();
    let database = fixture.database();
    let (before, _) = fixture.validate(&fixture.session(&DataRuntime::new()), "a/two/docs/page.md", &database);
    assert!(!before.contains(&"two_delta".to_owned()));
    fixture.write("a/two/src/lib.rs", "pub fn two_beta() {}\n\npub fn two_delta() {}\n");
    let next = || fixture.validate(&fixture.session(&DataRuntime::new()), "a/two/docs/page.md", &database).0;
    let age = |seconds: i64| {
        let sql = format!("UPDATE package SET last_used = last_used - {seconds}");
        tree_hugger::cache::testing::execute(&fixture.home.join("symbols.db"), &sql);
    };
    age(3_540);
    assert_eq!(next(), before, "59 minutes old");
    age(61);
    let after = next();
    assert!(after.contains(&"two_delta".to_owned()), "{after:?}");
}

#[test]
fn a_resolution_key_holds_the_documents_scope() {
    let fixture = Fixture::new();
    let context = fixture.context("a/one/docs/page.md", &fixture.database());
    let reference = serde_yaml_ng::Value::String(biscuit_file::to_forward_slash_string(&fixture.path(SCHEMA)));
    let pending = match simplified_schema::resolve::resolve_yaml_schema(
        &reference,
        &fixture.root,
        &context,
        crate::markdown::schemas::embedded::SHIPPED_SOURCES,
    ) {
        Err(SchemaError::UnresolvedSlots(unresolved)) => unresolved.pending.expect("a pending handle"),
        other => panic!("expected a template, got {other:?}"),
    };
    let scope_of = |relative: &str| DocumentScope::of_document(&fixture.context(relative, ""), None);
    let (one, two, area) = (scope_of("a/one/docs/page.md"), scope_of("a/two/docs/page.md"), scope_of("a/docs/guide.md"));
    assert_eq!((one.package.as_deref(), one.area.as_deref()), (Some("a/one"), Some("a")));
    assert_eq!((area.package.as_deref(), area.area.as_deref()), (None, Some("a")));
    assert_eq!(scope_of("readme.md").package.or(scope_of("readme.md").area), None);
    let key = |scope: &DocumentScope| resolution_key(&pending, "t", &context, Some(&fixture.root), scope, Default::default());
    assert_eq!(key(&one), key(&scope_of("a/one/docs/second.md")));
    assert_ne!(key(&one), key(&two));
    assert_ne!(key(&one), key(&area));
}

/// An installed host's member lies under the home, outside the checkout the
/// document's request names: its slots read from the trusted external
/// derivation, so the user's `~/repo/**` grant still admits the checkout.
#[test]
fn a_slot_defined_outside_the_checkout_reads_from_a_valid_context() {
    let fixture = Fixture::new();
    let member = fixture.home.join(".acme/schemas/blast-radius.yaml");
    std::fs::create_dir_all(member.parent().unwrap()).unwrap();
    std::fs::write(&member, SCHEMA_TEXT).unwrap();
    let request = fixture.context("a/one/docs/page.md", &fixture.database());
    assert!(request.for_source(&member).validate().is_err(), "the ordinary derivation leaves the tree");

    let reading = super::evaluator::slot_context(&request, Some(&member));
    assert!(reading.validate().is_ok(), "{:?}", reading.validate());
    assert_eq!(reading.cwd(), member.parent().unwrap());
    assert_eq!(super::evaluator::slot_context(&request, Some(&fixture.path(SCHEMA))).cwd(), fixture.path("b/tool/schemas"));
}
