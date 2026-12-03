//! A list in another Git checkout, read by a document in the launch
//! checkout, resolves the references it writes (its template's reads, its
//! `$state` and `$schema` declarations) in its own source context: `^` is its
//! own checkout's root and `./` its own directory, and every read lands in
//! the caller's read set. The same holds for a built-in `kind: list` and a
//! registered list kind, and for a list outside every checkout.
//!
//! Each checkout is the smallest layout Git discovery accepts (no `git`
//! process), in a temporary home; nothing reads the process directory.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeReport};
use darkmatter::markdown::{Markdown, MarkdownError};
use serde_json::Value;
use tempfile::TempDir;

/// `a`, where the request is launched, and `b`, which holds the list; each
/// has a `values.yaml` and a `state.yaml` of its own.
struct TwoCheckouts {
    _temp: TempDir,
    home: PathBuf,
}

/// A `$schema` that every row and caller of these fixtures fails: chosen in
/// the launch checkout, the list would not render.
const LAUNCH_STATE: &str = "$schema:\n    launch_only: string(required)\n";
/// A `$schema` every row and caller meets.
const LIST_STATE: &str = "$schema:\n    name: string\n";

impl TwoCheckouts {
    fn new() -> Self {
        let temp = TempDir::new().expect("temp dir");
        let home = biscuit_file::canonicalize_simplified(temp.path()).expect("canonical temp dir").join("home");
        let fixture = Self { _temp: temp, home };
        for (checkout, marker, state) in [(fixture.a(), "A", LAUNCH_STATE), (fixture.b(), "B", LIST_STATE)] {
            std::fs::create_dir_all(checkout.join(".git/objects")).unwrap();
            std::fs::create_dir_all(checkout.join(".git/refs/heads")).unwrap();
            std::fs::write(checkout.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
            std::fs::write(checkout.join(".git/config"), "[core]\n\trepositoryformatversion = 0\n\tbare = false\n")
                .unwrap();
            std::fs::write(checkout.join("values.yaml"), format!("home: {marker}\n")).unwrap();
            std::fs::write(checkout.join("state.yaml"), state).unwrap();
        }
        fixture
    }

    fn a(&self) -> PathBuf {
        self.home.join("a")
    }

    fn b(&self) -> PathBuf {
        self.home.join("b")
    }

    /// A directory in no checkout, with the same two files as `b`.
    fn plain(&self) -> PathBuf {
        let plain = self.home.join("plain");
        std::fs::create_dir_all(&plain).unwrap();
        std::fs::write(plain.join("values.yaml"), "home: plain\n").unwrap();
        std::fs::write(plain.join("state.yaml"), LIST_STATE).unwrap();
        plain
    }

    /// Writes `text` as `roster.yaml` in `dir` and composes, in checkout
    /// `a`, a document returning `load_data` of its absolute path.
    fn read(&self, dir: &Path, text: &str, attach: impl FnOnce(ComposeOptions) -> ComposeOptions) -> Read {
        let roster = dir.join("roster.yaml");
        std::fs::write(&roster, text).unwrap();
        let document = self.a().join("doc.md");
        let body = format!(
            "{{{{ as_json([load_data('{}')]) }}}}\n",
            biscuit_file::to_forward_slash_string(&roster)
        );
        std::fs::write(&document, &body).unwrap();
        let context = FileResolutionContext::from_snapshot(self.a(), Some(self.home.clone()), Default::default())
            .with_repository_root(self.a());
        let options = attach(
            ComposeOptions::new_with_context(ComposeContext::capture_for_content(&self.a(), ""))
                .with_source_file(&document),
        );
        let request = crate::request_support::request_in(options, context);
        let markdown = Markdown::try_from(document.as_path()).expect("document loads");
        Read(markdown.compose_with(&request))
    }
}

struct Read(Result<(Markdown, ComposeReport), MarkdownError>);

impl Read {
    /// The rows, or the failure as a panic.
    fn rows(&self) -> Value {
        match &self.0 {
            Ok((composed, _)) => {
                let wrapped: Value = serde_json::from_str(composed.content().trim()).expect("JSON");
                wrapped[0].clone()
            }
            Err(error) => panic!("the list did not render: {error}"),
        }
    }

    fn read_set(&self) -> &[String] {
        &self.0.as_ref().expect("composes").1.read_set
    }
}

/// The read-set spelling of `path`.
fn entry(path: &Path) -> String {
    biscuit_file::to_forward_slash_string(path)
}

/// A built-in list whose template reads `reference` and whose rows carry
/// `state`.
fn builtin(reference: &str, state: &str) -> String {
    format!(
        "kind: list\n{state}template:\n    repo: \"{{{{ load_data('{reference}').home }}}}\"\nlist:\n    - name: one\n"
    )
}

// ── Template reads ─────────────────────────────────────────────────────────

/// `^` in the template of a list in another checkout is that checkout's root.
#[test]
fn a_template_caret_read_uses_the_lists_checkout() {
    let fixture = TwoCheckouts::new();
    let read = fixture.read(&fixture.b(), &builtin("^values.yaml", ""), |options| options);
    assert_eq!(read.rows()[0]["repo"], "B");
    assert!(read.read_set().contains(&entry(&fixture.b().join("values.yaml"))), "{:?}", read.read_set());
}

/// `./` in the template is the list's own directory.
#[test]
fn a_template_relative_read_uses_the_lists_directory() {
    let fixture = TwoCheckouts::new();
    let read = fixture.read(&fixture.b(), &builtin("./values.yaml", ""), |options| options);
    assert_eq!(read.rows()[0]["repo"], "B");
}

// ── Declarations ───────────────────────────────────────────────────────────

/// `$state: ^state.yaml` and `$schema: ^state.yaml` resolve in the list's
/// checkout (the launch checkout's file would refuse every row and caller),
/// and the declaration is in the read set.
#[test]
fn caret_declarations_resolve_in_the_lists_checkout() {
    let fixture = TwoCheckouts::new();
    let read = fixture.read(
        &fixture.b(),
        &builtin("^values.yaml", "$state: ^state.yaml\n$schema: ^state.yaml\n"),
        |options| options,
    );
    assert_eq!(read.rows()[0]["repo"], "B");
    assert!(read.read_set().contains(&entry(&fixture.b().join("state.yaml"))), "{:?}", read.read_set());
    assert!(!read.read_set().contains(&entry(&fixture.a().join("state.yaml"))), "{:?}", read.read_set());
}

/// `$state: ./state.yaml` is the list's sibling, inside its own checkout's
/// boundary rather than the caller's.
#[test]
fn a_relative_state_declaration_is_the_lists_sibling() {
    let fixture = TwoCheckouts::new();
    let read = fixture.read(&fixture.b(), &builtin("./values.yaml", "$state: ./state.yaml\n"), |options| options);
    assert_eq!(read.rows()[0]["name"], "one");
    assert!(read.read_set().contains(&entry(&fixture.b().join("state.yaml"))), "{:?}", read.read_set());
}

/// A list in no checkout is admitted as a trusted external source: its
/// `./` template and state references are its siblings.
#[test]
fn a_list_outside_every_checkout_reads_its_siblings() {
    let fixture = TwoCheckouts::new();
    let plain = fixture.plain();
    let read = fixture.read(&plain, &builtin("./values.yaml", "$state: ./state.yaml\n"), |options| options);
    assert_eq!(read.rows()[0]["repo"], "plain");
    assert!(read.read_set().contains(&entry(&plain.join("state.yaml"))), "{:?}", read.read_set());
}

// ── Registered list kinds ──────────────────────────────────────────────────

/// A list kind: `crew` documents keep their rows under `members`.
const CREW: &str = "\
kind: yaml-schema
$schema:
    kind: literal(crew; required)
    members: \"(string | { name: string(required) })[](required)\"
list-rendering:
    rows-property: members
    execution-keys: [prompt]
    reserved-keys: [run_id]
    execution-only-keys: [run_id]
    reserved-template-keys: [prompt]
";

/// A registered list kind shares the template context: its `^` read and
/// `^` state declaration use the list's checkout.
#[test]
fn a_registered_list_kind_uses_the_lists_checkout() {
    let hosts = crate::host_fixtures::Fixture::new();
    hosts.install_bundle("host", &crate::host_fixtures::Bundle::acme().with_format(4).with_file("schemas/crew.yaml", CREW));
    let registered = hosts.hosts(&["../host/darkmatter-host.yaml"]);
    let fixture = TwoCheckouts::new();
    let crew = "kind: crew\n$state: ^state.yaml\ntemplate:\n    repo: \"{{ load_data('^values.yaml').home }}\"\nmembers:\n    - one\n";
    let read = fixture.read(&fixture.b(), crew, |options| options.with_registered_hosts(Arc::clone(&registered)));
    assert_eq!(read.rows()[0]["repo"], "B");
    assert!(read.read_set().contains(&entry(&fixture.b().join("state.yaml"))), "{:?}", read.read_set());
}
