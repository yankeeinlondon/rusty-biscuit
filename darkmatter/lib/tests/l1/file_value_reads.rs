//! A file operand bound to a selected file reads that file, whatever a
//! same-named neighbor of the receiving document or an equal plain string
//! would select.
//!
//! Each fixture is a fresh repository (no commit) whose receiving document is
//! `docs/prompt.md`. The caller's files live under `sub/`, and `docs/sub/`
//! holds a same-named neighbor of each, which ordinary lookup from the
//! receiving document selects first.

use std::fs;
use std::path::{Path, PathBuf};

use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::{CallerInputRecord, CallerInputRecords, ComposeContext, ComposeOptions};
use gix::bstr::ByteSlice;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::request_support::{context_at, request_at};

struct Checkout {
    _dir: TempDir,
    root: PathBuf,
}

impl Checkout {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("checkout root");
        let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical checkout root");
        gix::init(&root).expect("initialize repository");
        let checkout = Self { _dir: dir, root };
        checkout.write("sub/mod.md", "---\ntitle: caller\n---\n# Caller\n");
        checkout.write("docs/sub/mod.md", "---\ntitle: neighbor\n---\n# Neighbor\n");
        checkout.write("sub/data.json", "{\"who\": \"caller\"}\n");
        checkout.write("docs/sub/data.json", "{\"who\": \"neighbor\"}\n");
        checkout.stage(&["sub/mod.md"]);
        checkout
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    /// Adds `paths` to the index, which with no commit makes each one staged.
    fn stage(&self, paths: &[&str]) {
        let mut state = gix::index::State::new(gix::hash::Kind::Sha1);
        for path in paths {
            state.dangerously_push_entry(
                gix::index::entry::Stat::default(),
                gix::ObjectId::empty_blob(gix::hash::Kind::Sha1),
                gix::index::entry::Flags::empty(),
                gix::index::entry::Mode::FILE,
                path.as_bytes().as_bstr(),
            );
        }
        state.sort_entries();
        let mut index = gix::index::File::from_state(state, self.root.join(".git/index"));
        index.write(gix::index::write::Options::default()).expect("write fixture index");
    }

    /// Composes `document` (written at `docs/prompt.md`) launched from
    /// `launch`, with each `supplied` value given there.
    fn try_compose(&self, document: &str, launch: &Path, supplied: &[(&str, &str)]) -> Result<Markdown, String> {
        let path = self.write("docs/prompt.md", document);
        let origin = context_at(launch);
        let overrides: serde_json::Map<String, Value> =
            supplied.iter().map(|(key, raw)| (key.to_string(), json!(raw))).collect();
        let records: CallerInputRecords = supplied
            .iter()
            .map(|(key, raw)| (key.to_string(), CallerInputRecord::new(json!(raw), origin.clone())))
            .collect();
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(launch, document))
            .with_source_file(&path)
            .with_set_overrides(Value::Object(overrides))
            .with_caller_input_records(records);
        let request = request_at(launch, options);
        Markdown::try_from(path.as_path())
            .unwrap()
            .compose_with(&request)
            .map(|(composed, _)| composed)
            .map_err(|error| format!("{error:?}"))
    }

    fn compose(&self, document: &str, launch: &Path, supplied: &[(&str, &str)]) -> Markdown {
        self.try_compose(document, launch, supplied).expect("the document composes")
    }

    fn native(&self, relative: &str) -> String {
        relative.split('/').fold(self.root.clone(), |path, part| path.join(part)).to_string_lossy().into_owned()
    }
}

fn frontmatter(composed: &Markdown, key: &str) -> Value {
    composed.frontmatter().as_map().get(key).cloned().unwrap_or(Value::Null)
}

/// The body line starting `name=`, without the prefix.
fn line<'a>(body: &'a str, name: &str) -> &'a str {
    let prefix = format!("{name}=");
    body.lines()
        .find_map(|line| line.strip_prefix(prefix.as_str()))
        .unwrap_or_else(|| panic!("no `{name}=` line in:\n{body}"))
}

const SHADOWED: &str = "---
$schema:
  spec: file(required; eager)
title: \"{{ frontmatter(spec, 'title') }}\"
dirty: \"{{ contains(ctx.dirty_files, spec) }}\"
---
SPEC={{ spec }}

ABS={{ absolute(spec) }}

REL={{ relative(spec) }}

EXISTS={{ file_exists(spec) }}

TITLE={{ markdown_title(spec) }}

TRY={{ try_frontmatter(spec).value.title }}

LINK={{ link(spec) }}

CODE={{ code_link(spec) }}

LINK2={{ link(spec, 'see') }}

PLAIN={{ frontmatter('sub/mod.md', 'title') }}
";

/// Every file operand of a caller's eager `spec` reads the caller's
/// `sub/mod.md`, not the receiving document's `docs/sub/mod.md` that its
/// spelling would select from there; text consumers see the spelling.
#[test]
fn file_value_shadowed_caller_spec_reads_the_bound_file() {
    let checkout = Checkout::new();
    let sub = checkout.root.join("sub");
    for (launch, raw) in [(checkout.root.as_path(), "sub/mod.md"), (sub.as_path(), "mod.md")] {
        let case = format!("`{raw}` from {}", launch.display());
        let composed = checkout.compose(SHADOWED, launch, &[("spec", raw)]);
        let body = composed.content();
        assert_eq!(frontmatter(&composed, "title"), json!("caller"), "{case}");
        assert_eq!(frontmatter(&composed, "dirty"), json!(true), "{case}");
        assert_eq!(line(body, "SPEC"), "sub/mod.md", "{case}");
        assert_eq!(line(body, "ABS"), checkout.native("sub/mod.md"), "{case}");
        assert_eq!(line(body, "REL"), "sub/mod.md", "{case}");
        assert_eq!(line(body, "EXISTS"), "true", "{case}");
        assert_eq!(line(body, "TITLE"), "caller", "{case}");
        assert_eq!(line(body, "TRY"), "caller", "{case}");
        // The label is the repository-relative projection, which the
        // neighbor's document-relative one shares; the destination, rewritten
        // relative to the composed document, tells them apart.
        assert_eq!(line(body, "LINK"), "[sub/mod.md](../sub/mod.md)", "{case}");
        assert_eq!(line(body, "CODE"), "[`sub/mod.md`](../sub/mod.md)", "{case}");
        assert_eq!(line(body, "LINK2"), "[see](../sub/mod.md)", "{case}");
        // The same text, bound to nothing, is ordinary lookup from `docs/`.
        assert_eq!(line(body, "PLAIN"), "neighbor", "{case}");
    }
}

/// `load_data` reads the bound data file and detects its format from it.
#[test]
fn file_value_load_data_reads_the_bound_file() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  data: file(required; eager)
who: \"{{ load_data(data).who }}\"
---
PLAIN={{ load_data('sub/data.json').who }}
";
    let composed = checkout.compose(document, &checkout.root, &[("data", "sub/data.json")]);
    assert_eq!(frontmatter(&composed, "who"), json!("caller"));
    assert_eq!(line(composed.content(), "PLAIN"), "neighbor");
}

/// A string property equal to a file's spelling is a plain string: every
/// file operand looks it up from the receiving document.
#[test]
fn file_value_plain_string_with_the_same_text_uses_ordinary_lookup() {
    let checkout = Checkout::new();
    let document = "---
$schema:
  label: string
  data: string
---
TITLE={{ frontmatter(label, 'title') }}

ABS={{ absolute(label) }}

EXISTS={{ file_exists(label) }}

WHO={{ load_data(data).who }}
";
    let composed =
        checkout.compose(document, &checkout.root, &[("label", "sub/mod.md"), ("data", "sub/data.json")]);
    let body = composed.content();
    assert_eq!(line(body, "TITLE"), "neighbor");
    assert_eq!(line(body, "ABS"), checkout.native("docs/sub/mod.md"));
    assert_eq!(line(body, "EXISTS"), "true");
    assert_eq!(line(body, "WHO"), "neighbor");
}

/// A document's own eager value, written `./target.md` in `docs/` and spelled
/// `docs/target.md`, reads its file although `docs/docs/target.md` is what
/// that spelling would select from the document.
#[test]
fn file_value_document_eager_value_reads_the_file_it_selected() {
    let checkout = Checkout::new();
    checkout.write("docs/target.md", "---\ntitle: target\n---\n");
    checkout.write("docs/docs/target.md", "---\ntitle: shadow\n---\n");
    let document = "---
$schema:
  spec: file(required; eager)
spec: ./target.md
---
SPEC={{ spec }}

ABS={{ absolute(spec) }}

TITLE={{ frontmatter(spec, 'title') }}

PLAIN={{ frontmatter('docs/target.md', 'title') }}
";
    let composed = checkout.compose(document, &checkout.root, &[]);
    let body = composed.content();
    assert_eq!(line(body, "SPEC"), "docs/target.md");
    assert_eq!(line(body, "ABS"), checkout.native("docs/target.md"));
    assert_eq!(line(body, "TITLE"), "target");
    assert_eq!(line(body, "PLAIN"), "shadow");
}

/// A caller's lazy value whose planned file is missing does not exist, even
/// though the receiving document's neighbor of the same text does, and
/// `absolute` gives the planned path.
#[test]
fn file_value_missing_lazy_value_never_reads_the_neighbor() {
    let checkout = Checkout::new();
    checkout.write("docs/sub/later.md", "---\ntitle: neighbor\n---\n");
    let document = "---
$schema:
  out: file
---
OUT={{ out }}

EXISTS={{ file_exists(out) }}

ABS={{ absolute(out) }}

TRY={{ try_frontmatter(out).ok }}

PLAIN={{ file_exists('sub/later.md') }}
";
    let composed = checkout.compose(document, &checkout.root.join("sub"), &[("out", "later.md")]);
    let body = composed.content();
    assert_eq!(line(body, "OUT"), "sub/later.md");
    assert_eq!(line(body, "EXISTS"), "false");
    assert_eq!(line(body, "ABS"), checkout.native("sub/later.md"));
    assert_eq!(line(body, "TRY"), "false");
    assert_eq!(line(body, "PLAIN"), "true");
}

/// A read of a missing bound file fails as not found, naming the reference
/// the caller wrote, not the spelling or the neighbor.
#[test]
fn file_value_missing_bound_read_names_the_callers_reference() {
    let checkout = Checkout::new();
    checkout.write("docs/sub/later.md", "---\ntitle: neighbor\n---\n");
    checkout.write("docs/sub/later.json", "{}\n");
    for (operation, raw) in
        [("frontmatter(out)", "./later.md"), ("relative(out)", "./later.md"), ("load_data(out)", "./later.json")]
    {
        let document = format!("---\n$schema:\n  out: file\n---\n{{{{ {operation} }}}}\n");
        let error = checkout.try_compose(&document, &checkout.root.join("sub"), &[("out", raw)]).expect_err(operation);
        assert!(error.contains(&format!("reference: \"{raw}\"")), "{operation}: {error}");
        assert!(error.contains("kind: NotFound"), "{operation}: {error}");
        assert!(error.contains("caller: Some"), "{operation}: a caller supplied it: {error}");
    }
}
