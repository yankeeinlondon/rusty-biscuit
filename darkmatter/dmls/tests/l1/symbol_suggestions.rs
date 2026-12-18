//! Symbol suggestions in the editor: a schema slot that calls
//! `get_public_symbols()` answers from the stored symbol index alone, a
//! scope with files nothing analyzed yet is refreshed on the symbol worker,
//! and the published refresh is what the next resolution serves.
//!
//! Boundary: the LSP protocol (an in-memory `Connection` driving the real
//! server, router, overlay, slot worker, and symbol worker), the filesystem
//! (a Cargo workspace with area `a` holding packages `a/one` and `a/two`,
//! the user `.darkmatter.yaml` and Tree Hugger database under the fixture's
//! own `HOME`). The symbol worker is held by the fixture's symbol gate, so
//! each test decides when a refresh completes. F2, L1: no terminal, no
//! editor process, and no window.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::common::{LspFixture, LspWorkspace};

const SCHEMA_TEXT: &str = "kind: schema\n$schema:\n    symbol: string(no-coerce; suggest({{ try(get_public_symbols(), []) }}))\n";

/// The workspace: `home` is the fixture `HOME`, `repo` the checkout and the
/// workspace folder.
struct Checkout {
    home: PathBuf,
    repo: PathBuf,
}

impl Checkout {
    /// A checkout whose user `permissions.file-read` holds `reads`.
    fn new(workspace: &LspWorkspace, reads: &[&str]) -> Self {
        let home = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
        let repo = home.join("repo");
        let manifest = |name: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n");
        let checkout = Self { home, repo };
        for (path, text) in [
            ("Cargo.toml", "[workspace]\nmembers = [\"a/one\", \"a/two\"]\nresolver = \"2\"\n".to_owned()),
            ("a/one/Cargo.toml", manifest("one")),
            ("a/one/src/lib.rs", "pub fn one_alpha() {}\n\npub struct OneWidget;\n".to_owned()),
            ("a/two/Cargo.toml", manifest("two")),
            ("a/two/src/lib.rs", "pub fn two_beta() {}\n".to_owned()),
            ("a/schemas/symbol.schema.yaml", SCHEMA_TEXT.to_owned()),
        ] {
            checkout.write(path, &text);
        }
        for dir in [".git/objects", ".git/refs/heads"] {
            std::fs::create_dir_all(checkout.repo.join(dir)).unwrap();
        }
        std::fs::write(checkout.repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(checkout.repo.join(".git/config"), "[core]\n\trepositoryformatversion = 0\n\tbare = false\n").unwrap();
        let list: String = reads.iter().map(|entry| format!("        - \"{entry}\"\n")).collect();
        let config = if reads.is_empty() { "permissions:\n    file-read: []\n".to_owned() } else { format!("permissions:\n    file-read:\n{list}") };
        std::fs::write(checkout.home.join(".darkmatter.yaml"), config).unwrap();
        checkout
    }

    fn path(&self, relative: &str) -> PathBuf {
        relative.split('/').fold(self.repo.clone(), |path, part| path.join(part))
    }

    fn write(&self, relative: &str, text: &str) {
        let path = self.path(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    /// The server's snapshot: launched in the checkout, with the fixture
    /// `HOME` (whose `.tree-hugger.db` is the symbol database) and `env`.
    fn snapshot(&self, env: HashMap<String, String>) -> darkmatter::markdown::compose::RequestSnapshot {
        darkmatter::markdown::compose::RequestSnapshot::new(&self.repo).with_home(Some(self.home.clone())).with_env(env)
    }

    fn database(&self) -> PathBuf {
        self.home.join(".tree-hugger.db")
    }
}

/// The document text for a page in `package` naming the shared schema.
fn page(value: &str) -> String {
    format!("---\n$schema: ../../schemas/symbol.schema.yaml\nsymbol: {value}\n---\n\n# Page\n")
}

fn params(root: &Path) -> Value {
    let root_uri = url::Url::from_directory_path(root).unwrap();
    json!({
        "processId": null,
        "capabilities": { "general": { "positionEncodings": ["utf-8"] } },
        "workspaceFolders": [ { "uri": root_uri.as_str(), "name": "symbols" } ]
    })
}

fn uri(path: &Path) -> String {
    url::Url::from_file_path(path).unwrap().to_string()
}

/// Opens `path` with `text` and waits for its first slot job to be
/// installed.
fn open_resolved(fixture: &mut LspFixture<'_>, path: &Path, text: &str) {
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri(path), "languageId": "markdown", "version": 1, "text": text } }),
    );
    assert!(fixture.wait_for_slot_prepared(), "the first job is installed");
}

/// The diagnostics published for `path` once the server is idle. Consumes
/// the startup events reported meanwhile.
fn published(fixture: &mut LspFixture<'_>, path: &Path) -> Vec<Value> {
    fixture.flush_server();
    fixture.wait_for_diagnostics(&uri(path))
}

/// [`open_resolved`], then [`published`].
fn open_and_resolve(fixture: &mut LspFixture<'_>, path: &Path, text: &str) -> Vec<Value> {
    open_resolved(fixture, path, text);
    published(fixture, path)
}

/// The completion labels at the start of the `symbol:` value in `text`.
fn suggestions(fixture: &mut LspFixture<'_>, path: &Path, text: &str) -> Vec<String> {
    let line = text.lines().position(|line| line.starts_with("symbol:")).unwrap();
    let character = "symbol: ".len();
    let response = fixture.request(
        "textDocument/completion",
        json!({ "textDocument": { "uri": uri(path) }, "position": { "line": line, "character": character } }),
    );
    let result = response.result.expect("completion response");
    let items = result.get("items").unwrap_or(&result).as_array().cloned().unwrap_or_default();
    items.iter().filter_map(|item| item["label"].as_str().map(str::to_owned)).collect()
}

/// The diagnostics a document's author would act on: errors and warnings.
fn problems(diagnostics: &[Value]) -> Vec<&Value> {
    diagnostics.iter().filter(|diagnostic| diagnostic["severity"].as_u64().is_some_and(|severity| severity <= 2)).collect()
}

/// After a published refresh, the documents it reaches resolve again: the
/// barrier publishes their diagnostics, which demands the job.
fn resolve_after_publication(fixture: &mut LspFixture<'_>) {
    fixture.barrier();
    assert!(fixture.wait_for_slot_prepared(), "the refreshed document's job is installed");
}

#[test]
fn a_cold_editor_answers_empty_while_indexing_and_serves_the_published_refresh() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/**"]);
    let doc = checkout.path("a/one/docs/page.md");
    let text = page("anything");
    checkout.write("a/one/docs/page.md", &text);
    let mut fixture = LspFixture::start_with_symbol_gate(&workspace, checkout.snapshot(HashMap::new()));
    fixture.initialize(params(&checkout.repo));

    // Cold: the slot resolved from an empty index, and the refresh the cold
    // answer asked for is running and held. The document is judged as an
    // ordinary string field meanwhile.
    open_resolved(&mut fixture, &doc, &text);
    fixture.wait_for_event(dmls::StartupEvent::SymbolRefreshing);
    let diagnostics = published(&mut fixture, &doc);
    assert!(problems(&diagnostics).is_empty(), "{diagnostics:#?}");
    let cold = suggestions(&mut fixture, &doc, &text);
    assert!(!cold.iter().any(|label| label == "one_alpha"), "nothing is analyzed on the request path: {cold:?}");

    fixture.release_symbol_refresh();
    assert!(fixture.wait_for_symbols_refreshed(), "the refresh stored new analyses and was published");
    assert!(checkout.database().is_file(), "the refresh stored into the configured database");
    resolve_after_publication(&mut fixture);
    let warm = suggestions(&mut fixture, &doc, &text);
    fixture.shutdown();
    assert!(warm.iter().any(|label| label == "one_alpha"), "{warm:?}");
    assert!(warm.iter().any(|label| label == "OneWidget"), "{warm:?}");
    assert!(!warm.iter().any(|label| label == "two_beta"), "a package's page suggests its own names: {warm:?}");
}

#[test]
fn documents_in_different_packages_are_suggested_their_own_scope_and_one_refresh_serves_the_area() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/**"]);
    let (one, two) = (checkout.path("a/one/docs/page.md"), checkout.path("a/two/docs/page.md"));
    let text = page("anything");
    checkout.write("a/one/docs/page.md", &text);
    checkout.write("a/two/docs/page.md", &text);
    let mut fixture = LspFixture::start_with_symbol_gate(&workspace, checkout.snapshot(HashMap::new()));
    fixture.initialize(params(&checkout.repo));

    open_resolved(&mut fixture, &one, &text);
    fixture.release_symbol_refresh();
    assert!(fixture.wait_for_symbols_refreshed());
    resolve_after_publication(&mut fixture);

    // The area's refresh already stored package `two`: its page resolves
    // complete, and asks for no refresh of its own.
    let diagnostics = open_and_resolve(&mut fixture, &two, &text);
    assert!(problems(&diagnostics).is_empty(), "{diagnostics:#?}");
    let in_one = suggestions(&mut fixture, &one, &text);
    let in_two = suggestions(&mut fixture, &two, &text);
    let events = fixture.events_until_barrier();
    fixture.shutdown();
    assert!(in_one.iter().any(|label| label == "one_alpha") && !in_one.iter().any(|label| label == "two_beta"), "{in_one:?}");
    assert!(in_two.iter().any(|label| label == "two_beta") && !in_two.iter().any(|label| label == "one_alpha"), "{in_two:?}");
    assert!(!events.contains(&dmls::StartupEvent::SymbolRefreshQueued), "{events:?}");
}

/// A refused listing and an index that cannot be opened both leave the
/// field an ordinary string with no suggestions, publish no problem, and
/// queue no refresh.
/// An installed host's additive `blast-radius` member (Claudine's shape):
/// a pass that cannot resolve its template layers it with no suggestions,
/// and that withheld layer alone demands the slot job that resolves it and
/// asks for the refresh.
const ADDITIVE_MEMBER: &str = "\
kind: schema-trigger
registration-mode: additive
match:
    - blast-radius: unknown(required)
    - none:
          - blast-radius: null(required)
types:
    symbol: \"string(no-coerce; suggest({{ try(get_public_symbols(), []) }}))\"
$schema:
    blast-radius: symbol[](isolated)
";

#[test]
fn an_installed_additive_member_is_refreshed_and_then_suggests_the_package_names() {
    use crate::host_fixtures::Bundle;

    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/**"]);
    Bundle::acme().with_file("schemas/blast-radius.yaml", ADDITIVE_MEMBER).write_to(&checkout.home.join(".acme"));
    let config = std::fs::read_to_string(checkout.home.join(".darkmatter.yaml")).unwrap();
    std::fs::write(checkout.home.join(".darkmatter.yaml"), format!("register:\n  - ./.acme/darkmatter-host.yaml\n{config}")).unwrap();
    let doc = checkout.path("a/one/docs/radius.md");
    let text = "---\nblast-radius:\n  - anything\n---\n\n# Radius\n";
    checkout.write("a/one/docs/radius.md", text);
    let mut fixture = LspFixture::start_with_symbol_gate(&workspace, checkout.snapshot(HashMap::new()));
    fixture.initialize(params(&checkout.repo));
    let entry = |fixture: &mut LspFixture<'_>| {
        let response = fixture.request(
            "textDocument/completion",
            json!({ "textDocument": { "uri": uri(&doc) }, "position": { "line": 2, "character": "  - ".len() } }),
        );
        let result = response.result.expect("completion response");
        let items = result.get("items").unwrap_or(&result).as_array().cloned().unwrap_or_default();
        items.iter().filter_map(|item| item["label"].as_str().map(str::to_owned)).collect::<Vec<_>>()
    };

    open_resolved(&mut fixture, &doc, text);
    fixture.wait_for_event(dmls::StartupEvent::SymbolRefreshing);
    let diagnostics = published(&mut fixture, &doc);
    assert!(problems(&diagnostics).is_empty(), "{diagnostics:#?}");
    let cold = entry(&mut fixture);
    assert!(!cold.iter().any(|label| label == "one_alpha"), "{cold:?}");

    fixture.release_symbol_refresh();
    assert!(fixture.wait_for_symbols_refreshed());
    resolve_after_publication(&mut fixture);
    let warm = entry(&mut fixture);
    fixture.shutdown();
    assert!(warm.iter().any(|label| label == "one_alpha"), "{warm:?}");
    assert!(!warm.iter().any(|label| label == "two_beta"), "{warm:?}");
}

#[test]
fn a_denied_or_failed_lookup_keeps_an_ordinary_validation_result() {
    for (reads, env) in [
        // Nothing is admitted: the scope is never listed.
        (Vec::new(), HashMap::new()),
        // Everything is admitted, but no database can be located.
        (vec!["~/repo/**"], HashMap::from([("TREE_HUGGER_DB".to_owned(), String::new())])),
    ] {
        let workspace = LspWorkspace::new();
        let checkout = Checkout::new(&workspace, &reads);
        let doc = checkout.path("a/one/docs/page.md");
        let text = page("not_a_declared_name");
        checkout.write("a/one/docs/page.md", &text);
        let mut fixture = LspFixture::start_with_symbol_gate(&workspace, checkout.snapshot(env.clone()));
        fixture.initialize(params(&checkout.repo));

        let diagnostics = open_and_resolve(&mut fixture, &doc, &text);
        let offered = suggestions(&mut fixture, &doc, &text);
        let events = fixture.events_until_barrier();
        fixture.shutdown();
        assert!(problems(&diagnostics).is_empty(), "{reads:?} {env:?}: {diagnostics:#?}");
        assert!(!offered.iter().any(|label| label == "one_alpha"), "{offered:?}");
        assert!(!events.contains(&dmls::StartupEvent::SymbolRefreshQueued), "{reads:?} {env:?}: {events:?}");
        assert!(!checkout.database().exists(), "nothing was analyzed or stored");
    }
}

/// An `md` repository with no registered host, for the expression surface.
fn md_session(workspace: &LspWorkspace) -> LspFixture<'_> {
    let root = workspace.path();
    for dir in [".git/objects", ".git/refs/heads"] {
        std::fs::create_dir_all(root.join(dir)).unwrap();
    }
    std::fs::write(root.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    let mut fixture = LspFixture::start(workspace);
    fixture.initialize(crate::union_item_editor::initialize_params(root));
    fixture
}

/// A `failed` handler guarded by `guard` whose action reads `read`.
fn handler(guard: &str, read: &str) -> String {
    format!("---\nfailed:\n  - when: \"{guard}\"\n    then:\n      - info: \"{{{{ {read} }}}}\"\n---\n\nBody\n")
}

/// The diagnostics of `kind` (`unknown_error_code`, `undeclared_event_member`).
fn flagged<'d>(diagnostics: &'d [Value], kind: &str) -> Vec<&'d Value> {
    diagnostics.iter().filter(|diagnostic| diagnostic["data"]["user_event"]["detail"]["reason"].as_str() == Some(kind)).collect()
}

#[test]
fn the_symbol_functions_complete_with_their_signatures() {
    use crate::union_item_editor::{completion, open_text};
    let workspace = LspWorkspace::new();
    let mut fixture = md_session(&workspace);
    let text = "---\ntitle: x\n---\n\n{{ get_ }} {{ find_sym }}\n";
    let (document, _) = open_text(&mut fixture, &workspace, "calls.md", text);
    let get = completion(&mut fixture, &document, "{{ get_");
    let find = completion(&mut fixture, &document, "{{ find_sym");
    fixture.shutdown();
    let detail = |items: &[(String, u64, Option<String>)], label: &str| {
        items.iter().find(|(item, _, _)| item == label).and_then(|(_, _, detail)| detail.clone())
    };
    assert_eq!(
        detail(&get, "get_symbols(query)").as_deref(),
        Some("get_symbols(query: string(min(1)) | {name: string(min(1))}) -> symbol-record[] | error"),
        "{get:?}"
    );
    assert_eq!(detail(&get, "get_public_symbols()").as_deref(), Some("get_public_symbols() -> string[] | error"), "{get:?}");
    assert_eq!(
        detail(&find, "find_symbol(query)").as_deref(),
        Some("find_symbol(query: string(min(1)) | {name: string(min(1))}) -> symbol-record | null | error"),
        "{find:?}"
    );
}

#[test]
fn a_blast_radius_code_completes_and_its_guard_narrows_detail_to_the_registered_fields() {
    use crate::union_item_editor::{completion, open_text};
    let workspace = LspWorkspace::new();
    let mut fixture = md_session(&workspace);
    let codes = handler("err.code == 'blast-radius/missing-s'", "err.message");
    let (codes_document, _) = open_text(&mut fixture, &workspace, "codes.md", &codes);
    let offered = completion(&mut fixture, &codes_document, "'blast-radius/missing-s");
    let guard = "err.code == 'blast-radius/invalid-symbol-query'";
    let declared = handler(guard, "err.detail.reason");
    let (declared_document, declared_diagnostics) = open_text(&mut fixture, &workspace, "declared.md", &declared);
    let fields = completion(&mut fixture, &declared_document, "{{ err.detail.");
    let (_, undeclared) = open_text(&mut fixture, &workspace, "undeclared.md", &handler(guard, "err.detail.not_a_field"));
    let (_, unknown) = open_text(&mut fixture, &workspace, "unknown.md", &handler("err.code == 'blast-radius/no-such-code'", "err.message"));
    fixture.shutdown();

    assert!(offered.iter().any(|(label, _, _)| label == "blast-radius/missing-symbol"), "{offered:?}");
    assert!(flagged(&declared_diagnostics, "unknown_error_code").is_empty(), "{declared_diagnostics:#?}");
    assert!(flagged(&declared_diagnostics, "undeclared_event_member").is_empty(), "{declared_diagnostics:#?}");
    let reason = fields.iter().find(|(label, _, _)| label == "err.detail.reason").unwrap_or_else(|| panic!("{fields:?}"));
    let detail = reason.2.as_deref().unwrap_or_default();
    assert!(detail.contains("invalid_name_glob") && detail.contains("blast-radius/invalid-symbol-query"), "{detail}");
    assert!(fields.iter().any(|(label, _, _)| label == "err.detail.query"), "{fields:?}");
    assert_eq!(flagged(&undeclared, "undeclared_event_member").len(), 1, "{undeclared:#?}");
    assert_eq!(flagged(&unknown, "unknown_error_code").len(), 1, "{unknown:#?}");
}
