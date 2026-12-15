//! `::file` and `::code` targets bound to a selected file include that file,
//! and reference checks select the same one.
//!
//! Each fixture is a fresh repository (no commit) holding `sub/mod.md`, the
//! caller's file, and `docs/sub/mod.md`, a same-named neighbor of the
//! receiving document `docs/prompt.md`. A caller at the repository root
//! supplies `spec=sub/mod.md`, which the run spells `sub/mod.md`: looked up
//! again from `docs/`, that text would select the neighbor.

use std::fs;
use std::path::{Path, PathBuf};

use darkmatter::markdown::compose::{
    CallerInputRecord, CallerInputRecords, ComposeContext, ComposeOptions, ComposeReport, ComposeRequest,
    ComposeSource, TransclusionError,
};
use darkmatter::markdown::reference::ReferenceGraphOptions;
use darkmatter::markdown::reference::validate::ReferenceValidationOptions;
use darkmatter::markdown::{Markdown, MarkdownError};
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::request_support::{context_at, request_at};

const CALLER: &str = "THE CALLER'S FILE";
const NEIGHBOR: &str = "THE RECEIVER'S NEIGHBOR";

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
        checkout.write("sub/mod.md", &format!("{CALLER}\n"));
        checkout.write("docs/sub/mod.md", &format!("{NEIGHBOR}\n"));
        checkout
    }

    fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }

    fn bound(&self) -> PathBuf {
        self.root.join("sub").join("mod.md")
    }

    /// The request composing `docs/prompt.md` (written as `document`) from
    /// the repository root, with each `supplied` value a caller's there.
    fn request(&self, document: &str, supplied: &[(&str, &str)]) -> (PathBuf, ComposeRequest) {
        let path = self.write("docs/prompt.md", document);
        let origin = context_at(&self.root);
        let overrides: serde_json::Map<String, Value> =
            supplied.iter().map(|(key, raw)| (key.to_string(), json!(raw))).collect();
        let records: CallerInputRecords = supplied
            .iter()
            .map(|(key, raw)| (key.to_string(), CallerInputRecord::new(json!(raw), origin.clone())))
            .collect();
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&self.root, document))
            .with_source_file(&path)
            .with_set_overrides(Value::Object(overrides))
            .with_caller_input_records(records);
        (path, request_at(&self.root, options))
    }

    fn compose(&self, document: &str, supplied: &[(&str, &str)]) -> Result<(Markdown, ComposeReport), MarkdownError> {
        let (path, request) = self.request(document, supplied);
        Markdown::try_from(path.as_path()).unwrap().compose_with(&request)
    }

    fn composed(&self, document: &str, supplied: &[(&str, &str)]) -> String {
        let (composed, _) = self.compose(document, supplied).expect("the document composes");
        composed.content().to_string()
    }
}

const SPEC: &[(&str, &str)] = &[("spec", "sub/mod.md")];

/// What `absolute()` returns for `path`: native text.
fn absolute_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// A whole-value `::file` or `::code` target bound to the caller's file
/// includes that file, not the receiver's same-named neighbor.
#[test]
fn file_value_transclusion_file_and_code_targets_include_the_bound_file() {
    let checkout = Checkout::new();
    for target in ["{{ spec }}", "\"{{ spec }}\"", "{{ fm.spec }}"] {
        let document = format!("---\n$schema:\n  spec: file(required; eager)\n---\nSPEC={{{{ spec }}}}\n\n::file {target}\n\n::code {target}\n");
        let body = checkout.composed(&document, SPEC);
        assert!(body.contains("SPEC=sub/mod.md"), "{target}: the run shows the spelling: {body}");
        assert_eq!(body.matches(CALLER).count(), 2, "{target}: both directives read the bound file: {body}");
        assert!(!body.contains(NEIGHBOR), "{target}: {body}");
    }
}

/// Text a target builds is looked up as written, beside the receiver, even
/// when it equals a bound file's spelling: a literal, a concatenation, and
/// a path template.
#[test]
fn file_value_transclusion_constructed_or_literal_text_uses_ordinary_lookup() {
    let checkout = Checkout::new();
    for target in ["sub/mod.md", "{{ 'sub/' + 'mod.md' }}", "{{ spec + '' }}", "\"{{ 'sub' }}/mod.md\""] {
        let document = format!("---\n$schema:\n  spec: file(required; eager)\n---\n::file {target}\n");
        let body = checkout.composed(&document, SPEC);
        assert!(body.contains(NEIGHBOR), "{target}: {body}");
        assert!(!body.contains(CALLER), "{target}: {body}");
    }
}

/// A transcluded child takes its parent's value with the file it selected:
/// its `absolute(spec)`, its own `::file {{ spec }}`, and a nested child's.
#[test]
fn file_value_transclusion_child_inherits_the_parent_binding() {
    let checkout = Checkout::new();
    checkout.write("docs/child.md", "CHILD_ABS={{ absolute(spec) }}\n\n::file {{ spec }}\n\n::file ./grandchild.md\n");
    checkout.write("docs/grandchild.md", "GRAND_ABS={{ absolute(spec) }}\n");
    let document = "---\n$schema:\n  spec: file(required; eager)\n---\n::file ./child.md\n";
    let body = checkout.composed(document, SPEC);
    let bound = absolute_text(&checkout.bound());
    assert!(body.contains(&format!("CHILD_ABS={bound}")), "{body}");
    assert!(body.contains(&format!("GRAND_ABS={bound}")), "{body}");
    assert!(body.contains(CALLER), "{body}");
    assert!(!body.contains(NEIGHBOR), "{body}");
}

/// A document's own eager value passes to a child with its file. The
/// including directive's explicit value replaces it and its file, even with
/// the same text, so the child looks it up beside itself. An `isolated`
/// value stays with the parent, so only an explicit value reaches the child.
#[test]
fn file_value_transclusion_explicit_replacement_and_isolation_drop_the_binding() {
    let checkout = Checkout::new();
    checkout.write("docs/child.md", "CHILD_ABS={{ absolute(spec) }}\n");
    let bound = absolute_text(&checkout.bound());
    let neighbor = absolute_text(&checkout.root.join("docs").join("sub").join("mod.md"));
    let parent = |schema: &str, inclusion: &str| {
        format!("---\n$schema:\n  spec: {schema}\nspec: ../sub/mod.md\n---\nSPEC={{{{ spec }}}}\n\n{inclusion}\n")
    };

    let body = checkout.composed(&parent("file(required; eager)", "::file ./child.md"), &[]);
    assert!(body.contains("SPEC=sub/mod.md"), "{body}");
    assert!(body.contains(&format!("CHILD_ABS={bound}")), "inherited: {body}");

    for schema in ["file(required; eager)", "file(required; eager; isolated)"] {
        let body = checkout.composed(&parent(schema, "::file ./child.md set.spec='\"sub/mod.md\"'"), &[]);
        assert!(body.contains(&format!("CHILD_ABS={neighbor}")), "{schema}: {body}");
    }

    // Isolated and not supplied, the child holds no value to bind.
    checkout.write("docs/child.md", "---\n$schema:\n  spec: string\n---\nHELD={{ spec == null }}\n");
    let body = checkout.composed(&parent("file(required; eager; isolated)", "::file ./child.md"), &[]);
    assert!(body.contains("HELD=true"), "{body}");
}

/// Two copies of a collection body whose items have the same text, one
/// bound to the caller's file and one a plain string, each select their own
/// file: no target cache answers one with the other's.
#[test]
fn file_value_transclusion_equal_text_items_in_a_collection_select_their_own_files() {
    let checkout = Checkout::new();
    for files in ["[spec, 'sub/mod.md']", "['sub/mod.md', spec]"] {
        let document = format!(
            "---\n$schema:\n  spec: file(required; eager)\n  files: string[]\nfiles: \"{{{{ {files} }}}}\"\n---\n::map files\n::file {{{{ i }}}}\n::end-map\n"
        );
        let body = checkout.composed(&document, SPEC);
        let caller = body.find(CALLER).unwrap_or_else(|| panic!("{files}: the bound item reads the caller's file: {body}"));
        let neighbor = body.find(NEIGHBOR).unwrap_or_else(|| panic!("{files}: the plain item reads the neighbor: {body}"));
        assert_eq!(caller < neighbor, files.starts_with("[spec"), "{files}: in item order: {body}");
    }
}

/// The reference check walks the edge to the file composition includes: the
/// bound file, never the neighbor, and the plain string's neighbor beside it.
#[test]
fn file_value_transclusion_reference_check_selects_the_bound_file() {
    let checkout = Checkout::new();
    let document = "---\n$schema:\n  spec: file(required; eager)\n---\n::file {{ spec }}\n\n::code {{ spec }}\n";
    let (path, request) = checkout.request(document, SPEC);
    let options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
    let report = Markdown::try_from(path.as_path()).unwrap().validate_references(options).expect("the check runs");
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    let included: Vec<_> = report.documents.iter().map(|document| document.source.clone()).collect();
    assert!(included.contains(&ComposeSource::File(checkout.bound())), "{included:?}");
    let neighbor = checkout.root.join("docs").join("sub").join("mod.md");
    assert!(!included.contains(&ComposeSource::File(neighbor)), "{included:?}");
}

/// A bound target is still held to the boundary of the reference that
/// selected it: a caller's lazy file whose entry is a link out of the
/// repository fails as an escape at the directive, and nothing is read.
#[cfg(unix)]
#[test]
fn file_value_transclusion_bound_target_escaping_its_boundary_is_refused() {
    let checkout = Checkout::new();
    let outside = tempfile::tempdir().unwrap();
    let secret = outside.path().join("secret.md");
    fs::write(&secret, "OUTSIDE\n").unwrap();
    std::os::unix::fs::symlink(&secret, checkout.root.join("sub").join("link.md")).unwrap();
    let document = "---\n$schema:\n  spec: file\n---\nintro\n\n::file {{ spec }}\n";
    let error = checkout.compose(document, &[("spec", "sub/link.md")]).expect_err("the link escapes");
    let MarkdownError::Transclusion(inner) = &error else { panic!("a transclusion failure: {error:?}") };
    let TransclusionError::FileReference(source) = inner.without_site() else { panic!("a reference failure: {inner:?}") };
    assert!(
        matches!(
            source,
            biscuit_file::FileReferenceError::RepositoryEscape { .. }
                | biscuit_file::FileReferenceError::RelativeTreeEscape { .. }
        ),
        "{source:?}"
    );
    assert!(!error.to_string().contains("OUTSIDE"), "{error}");
    // The failure names the target's place in the receiving document.
    let site = inner.inclusion_site().expect("the failure names its site");
    assert_eq!(site.file(), checkout.root.join("docs").join("prompt.md"));
    assert_eq!(site.authored().map(|span| span.line()), Some(7), "{site:?}");
}

