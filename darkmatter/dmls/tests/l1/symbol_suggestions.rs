//! Symbol suggestions in the editor: a schema slot that calls
//! `get_public_symbols()` answers from its scope's last publication alone;
//! the scope is captured on the symbol worker when it is first asked about
//! and when one of its files changes, never because a document was edited;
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

use darkmatter::work_counters::{Work, snapshot as work};
use dmls::StartupEvent;
use serde_json::{Value, json};

use crate::common::{LspFixture, LspWorkspace};
use crate::host_registration_watches::{CHANGED, CREATED, DELETED, watching_params};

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

fn did_open(fixture: &mut LspFixture<'_>, path: &Path, text: &str) {
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri(path), "languageId": "markdown", "version": 1, "text": text } }),
    );
}

/// Opens `path` with `text` and waits for its first slot job to be
/// installed.
fn open_resolved(fixture: &mut LspFixture<'_>, path: &Path, text: &str) {
    did_open(fixture, path, text);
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
    fixture.wait_for_event(StartupEvent::SymbolRefreshing);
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

    // The area's refresh already captured package `two`: its page resolves
    // complete, and queues no refresh of its own.
    did_open(&mut fixture, &two, &text);
    let mut events = fixture.startup_events_until(|event| matches!(event, StartupEvent::SlotPrepared { .. }));
    events.extend(fixture.events_until_barrier());
    let diagnostics = published(&mut fixture, &two);
    assert!(problems(&diagnostics).is_empty(), "{diagnostics:#?}");
    let in_one = suggestions(&mut fixture, &one, &text);
    let in_two = suggestions(&mut fixture, &two, &text);
    fixture.shutdown();
    assert!(in_one.iter().any(|label| label == "one_alpha") && !in_one.iter().any(|label| label == "two_beta"), "{in_one:?}");
    assert!(in_two.iter().any(|label| label == "two_beta") && !in_two.iter().any(|label| label == "one_alpha"), "{in_two:?}");
    assert!(!events.contains(&StartupEvent::SymbolRefreshQueued), "{events:?}");
}

/// Package `one`'s page, with the area captured and its names offered.
struct Warm<'workspace> {
    fixture: LspFixture<'workspace>,
    page: PathBuf,
    text: String,
}

impl<'workspace> Warm<'workspace> {
    fn new(workspace: &'workspace LspWorkspace, checkout: &Checkout, initialize: Value) -> Self {
        let (page, text) = (checkout.path("a/one/docs/page.md"), page("anything"));
        checkout.write("a/one/docs/page.md", &text);
        let mut fixture = LspFixture::start_with_symbol_gate(workspace, checkout.snapshot(HashMap::new()));
        fixture.initialize(initialize);
        open_resolved(&mut fixture, &page, &text);
        fixture.release_symbol_refresh();
        assert!(fixture.wait_for_symbols_refreshed());
        resolve_after_publication(&mut fixture);
        // Nothing is queued or held at the gate, so a refresh a test causes
        // is reported as queued.
        let events = fixture.events_until_barrier();
        assert_eq!(count(&events, &StartupEvent::SymbolRefreshQueued), 0, "{events:?}");
        Self { fixture, page, text }
    }

    fn report(&mut self, changes: &[(PathBuf, u32)]) {
        let changes: Vec<Value> = changes.iter().map(|(path, kind)| json!({ "uri": uri(path), "type": kind })).collect();
        self.fixture.notify("workspace/didChangeWatchedFiles", json!({ "changes": changes }));
    }

    /// Reports `changes`, whose one refresh must change the publication, and
    /// returns what the page is offered then.
    fn after(&mut self, changes: &[(PathBuf, u32)]) -> Vec<String> {
        self.report(changes);
        self.fixture.wait_for_event(StartupEvent::SymbolRefreshQueued);
        self.fixture.release_symbol_refresh();
        assert!(self.fixture.wait_for_symbols_refreshed(), "{changes:?} changed the scope");
        resolve_after_publication(&mut self.fixture);
        self.offered()
    }

    fn offered(&mut self) -> Vec<String> {
        suggestions(&mut self.fixture, &self.page, &self.text)
    }
}

fn offers(labels: &[String], name: &str) -> bool {
    labels.iter().any(|label| label == name)
}

fn count(events: &[StartupEvent], wanted: &StartupEvent) -> usize {
    events.iter().filter(|event| *event == wanted).count()
}

#[test]
fn a_created_edited_renamed_and_deleted_source_changes_the_suggestions() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/**"]);
    let mut warm = Warm::new(&workspace, &checkout, watching_params(&checkout.repo));
    let (extra, renamed) = (checkout.path("a/one/src/extra.rs"), checkout.path("a/one/src/renamed.rs"));

    checkout.write("a/one/src/extra.rs", "pub fn created() {}\n");
    let created = warm.after(&[(extra.clone(), CREATED)]);
    assert!(offers(&created, "created") && offers(&created, "one_alpha"), "{created:?}");

    checkout.write("a/one/src/extra.rs", "pub fn edited() {}\n");
    let edited = warm.after(&[(extra.clone(), CHANGED)]);
    assert!(offers(&edited, "edited") && !offers(&edited, "created"), "{edited:?}");

    std::fs::rename(&extra, &renamed).unwrap();
    std::fs::write(&renamed, "pub fn renamed() {}\n").unwrap();
    let moved = warm.after(&[(extra, DELETED), (renamed.clone(), CREATED)]);
    assert!(offers(&moved, "renamed") && !offers(&moved, "edited"), "{moved:?}");

    // Nothing is analyzed for a deletion, and the publication still changes.
    std::fs::remove_file(&renamed).unwrap();
    let deleted = warm.after(&[(renamed, DELETED)]);
    assert!(!offers(&deleted, "renamed") && offers(&deleted, "one_alpha"), "{deleted:?}");
    warm.fixture.shutdown();
}

/// Each edit changes the document's inline schema, so each runs a slot job
/// whose query is answered again.
#[test]
fn typing_captures_nothing_once_the_scope_is_verified() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/**"]);
    let mut warm = Warm::new(&workspace, &checkout, watching_params(&checkout.repo));
    let inline = |description: &str| {
        format!(
            "---\n$schema:\n  symbol: \"string(suggest({{{{ try(get_public_symbols(), []) }}}})) -> {description}\"\nsymbol: anything\n---\n"
        )
    };
    let mut text = String::new();
    for version in 2..6 {
        text = inline(&"typed ".repeat(version));
        warm.fixture.notify(
            "textDocument/didChange",
            json!({ "textDocument": { "uri": uri(&warm.page), "version": version }, "contentChanges": [{ "text": text }] }),
        );
        warm.fixture.barrier();
        assert!(warm.fixture.wait_for_slot_prepared());
        let events = warm.fixture.events_until_barrier();
        assert_eq!(count(&events, &StartupEvent::SymbolRefreshQueued), 0, "edit {version}: {events:?}");
    }
    let offered = suggestions(&mut warm.fixture, &warm.page.clone(), &text);
    warm.fixture.shutdown();
    assert!(offers(&offered, "one_alpha"), "{offered:?}");
}

#[test]
fn changes_during_a_running_refresh_run_exactly_one_more() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/**"]);
    let mut warm = Warm::new(&workspace, &checkout, watching_params(&checkout.repo));
    let source = checkout.path("a/one/src/lib.rs");
    checkout.write("a/one/src/lib.rs", "pub fn first() {}\n");
    warm.report(&[(source.clone(), CHANGED)]);
    // The worker can report the job it took before the dispatch thread
    // reports having queued it, so the refresh is counted over both spans.
    let mut meanwhile = warm.fixture.startup_events_until(|event| *event == StartupEvent::SymbolRefreshing);
    for text in ["pub fn second() {}\n", "pub fn third() {}\n"] {
        checkout.write("a/one/src/lib.rs", text);
        warm.report(&[(source.clone(), CHANGED)]);
    }
    meanwhile.extend(warm.fixture.events_until_barrier());
    assert_eq!(count(&meanwhile, &StartupEvent::SymbolRefreshQueued), 1, "{meanwhile:?}");

    warm.fixture.release_symbol_refresh();
    assert!(warm.fixture.wait_for_symbols_refreshed());
    warm.fixture.wait_for_event(StartupEvent::SymbolRefreshQueued);
    resolve_after_publication(&mut warm.fixture);
    warm.fixture.release_symbol_refresh();
    // The first capture read the last text already, so the second confirms it.
    assert!(!warm.fixture.wait_for_symbols_refreshed());
    let after = warm.fixture.events_until_barrier();
    let offered = warm.offered();
    warm.fixture.shutdown();
    assert_eq!(count(&after, &StartupEvent::SymbolRefreshQueued), 0, "{after:?}");
    assert!(offers(&offered, "third"), "{offered:?}");
}

#[test]
fn an_unrelated_change_captures_nothing_and_an_unchanged_scope_resolves_no_document() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/**"]);
    checkout.write("a/one/notes.md", "# Notes\n");
    checkout.write("b/src/lib.rs", "pub fn outside() {}\n");
    let mut warm = Warm::new(&workspace, &checkout, watching_params(&checkout.repo));

    checkout.write("a/one/notes.md", "# Edited\n");
    warm.report(&[(checkout.path("a/one/notes.md"), CHANGED), (checkout.path("b/src/lib.rs"), CHANGED)]);
    let unrelated = warm.fixture.events_until_barrier();
    assert_eq!(count(&unrelated, &StartupEvent::SymbolRefreshQueued), 0, "{unrelated:?}");

    warm.report(&[(checkout.path("a/one/src/lib.rs"), CHANGED)]);
    warm.fixture.wait_for_event(StartupEvent::SymbolRefreshQueued);
    warm.fixture.release_symbol_refresh();
    assert!(!warm.fixture.wait_for_symbols_refreshed(), "the file holds what it held");
    let unchanged = warm.fixture.events_until_barrier();
    warm.fixture.shutdown();
    assert_eq!(count(&unchanged, &StartupEvent::SlotJobQueued), 0, "{unchanged:?}");
}

#[test]
fn a_permission_change_captures_the_scope_again() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/a/two/**"]);
    let mut warm = Warm::new(&workspace, &checkout, watching_params(&checkout.repo));
    let refused = warm.offered();
    assert!(!offers(&refused, "one_alpha"), "{refused:?}");

    let config = checkout.home.join(".darkmatter.yaml");
    std::fs::write(&config, "permissions:\n    file-read:\n        - \"~/repo/**\"\n").unwrap();
    let admitted = warm.after(&[(config, CHANGED)]);
    warm.fixture.shutdown();
    assert!(offers(&admitted, "one_alpha"), "{admitted:?}");
}

/// Each package's page names a schema file of its own package, and the one
/// permission is relative to the schema file that reads: package `one`'s
/// slots may read only package `one`, and package `two`'s only `two`.
#[test]
fn a_document_that_may_read_files_another_was_refused_gets_its_own_refresh() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["../src/*.rs"]);
    let text = "---\n$schema: ../schemas/symbol.schema.yaml\nsymbol: anything\n---\n\n# Page\n";
    for package in ["one", "two"] {
        checkout.write(&format!("a/{package}/schemas/symbol.schema.yaml"), SCHEMA_TEXT);
        checkout.write(&format!("a/{package}/docs/page.md"), text);
    }
    let (one, two) = (checkout.path("a/one/docs/page.md"), checkout.path("a/two/docs/page.md"));
    let mut fixture = LspFixture::start_with_symbol_gate(&workspace, checkout.snapshot(HashMap::new()));
    fixture.initialize(watching_params(&checkout.repo));
    for (others, page, name) in [(0, &one, "one_alpha"), (1, &two, "two_beta")] {
        open_resolved(&mut fixture, page, text);
        fixture.release_symbol_refresh();
        assert!(fixture.wait_for_symbols_refreshed(), "{name}");
        // Both pages share the area's scope, so every open one resolves again.
        resolve_after_publication(&mut fixture);
        for _ in 0..others {
            assert!(fixture.wait_for_slot_prepared());
        }
        let offered = suggestions(&mut fixture, page, text);
        assert!(offers(&offered, name), "{name}: {offered:?}");
    }
    fixture.shutdown();
}

/// The source-file patterns of the last slot registration in force, by base
/// folder; empty once it was withdrawn.
fn source_watches(fixture: &LspFixture<'_>) -> Vec<(String, String)> {
    let id = json!("dmls-schema-slot-watchers");
    let last = fixture.buffered_server_requests().iter().rev().find(|request| {
        request.params["registrations"][0]["id"] == id || request.params["unregisterations"][0]["id"] == id
    });
    let watchers = last.map(|request| request.params["registrations"][0]["registerOptions"]["watchers"].clone());
    let watchers = watchers.and_then(|watchers| watchers.as_array().cloned()).unwrap_or_default();
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    watchers
        .iter()
        .map(|watcher| (text(&watcher["globPattern"]["baseUri"]), text(&watcher["globPattern"]["pattern"])))
        .filter(|(_, pattern)| pattern.contains("*.[rR][sS]"))
        .collect()
}

#[test]
fn a_searched_scope_is_watched_by_one_pattern_until_no_document_asks_about_it() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/**"]);
    let (one, two) = (checkout.path("a/one/docs/page.md"), checkout.path("a/two/docs/page.md"));
    let plain = checkout.path("plain.md");
    let text = page("anything");
    for path in ["a/one/docs/page.md", "a/two/docs/page.md"] {
        checkout.write(path, &text);
    }
    let mut fixture = LspFixture::start_with_symbol_gate(&workspace, checkout.snapshot(HashMap::new()));
    fixture.initialize(watching_params(&checkout.repo));
    did_open(&mut fixture, &plain, "# Plain\n");
    fixture.barrier();
    assert_eq!(source_watches(&fixture), [], "no symbol query ran");

    for page in [&one, &two] {
        open_resolved(&mut fixture, page, &text);
        fixture.barrier();
        let watched = source_watches(&fixture);
        let [(base, pattern)] = watched.as_slice() else { panic!("{watched:?}") };
        assert!(base.trim_end_matches('/').ends_with("/repo/a"), "{base}");
        assert!(pattern.starts_with("**/{") && pattern.contains("Cargo.toml"), "{pattern}");
    }
    for (page, left) in [(&one, 1), (&two, 0)] {
        fixture.notify("textDocument/didClose", json!({ "textDocument": { "uri": uri(page) } }));
        fixture.barrier();
        assert_eq!(source_watches(&fixture).len(), left, "{}", page.display());
    }
    fixture.release_symbol_refresh();
    fixture.shutdown();
}

#[test]
fn without_watches_a_save_in_the_checkout_verifies_its_scopes() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/**"]);
    let mut warm = Warm::new(&workspace, &checkout, params(&checkout.repo));
    checkout.write("a/one/src/lib.rs", "pub fn by_another_program() {}\n");
    warm.fixture.notify("textDocument/didSave", json!({ "textDocument": { "uri": uri(&warm.page) } }));
    warm.fixture.wait_for_event(StartupEvent::SymbolRefreshQueued);
    warm.fixture.release_symbol_refresh();
    assert!(warm.fixture.wait_for_symbols_refreshed());
    resolve_after_publication(&mut warm.fixture);
    let offered = warm.offered();
    warm.fixture.shutdown();
    assert!(offers(&offered, "by_another_program"), "{offered:?}");
}

/// The sources are gone and no change was reported, so every name offered
/// can only come from the publication.
#[test]
fn a_warm_completion_lists_no_folder_and_reads_no_source() {
    let workspace = LspWorkspace::new();
    let checkout = Checkout::new(&workspace, &["~/repo/**"]);
    let mut warm = Warm::new(&workspace, &checkout, watching_params(&checkout.repo));
    let (two, text) = (checkout.path("a/two/docs/page.md"), page("anything"));
    checkout.write("a/two/docs/page.md", &text);
    for package in ["one", "two"] {
        std::fs::remove_dir_all(checkout.path(&format!("a/{package}/src"))).unwrap();
    }
    let before = work();
    open_and_resolve(&mut warm.fixture, &two, &text);
    let (in_one, in_two) = (warm.offered(), suggestions(&mut warm.fixture, &two, &text));
    let done = work().since(&before);
    warm.fixture.shutdown();
    assert!(offers(&in_one, "one_alpha"), "{in_one:?}");
    assert!(offers(&in_two, "two_beta"), "{in_two:?}");
    assert_eq!((done.get(Work::SymbolScopeListing), done.get(Work::SymbolSourceRead)), (0, 0));
}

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
    fixture.wait_for_event(StartupEvent::SymbolRefreshing);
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

/// A refused listing and an index that cannot be opened both leave the
/// field an ordinary string with no suggestions, publish no problem, and
/// queue no refresh.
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
        assert!(!events.contains(&StartupEvent::SymbolRefreshQueued), "{reads:?} {env:?}: {events:?}");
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
