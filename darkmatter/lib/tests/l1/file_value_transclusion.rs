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
    ComposeSource,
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
    use darkmatter::markdown::compose::TransclusionError;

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


/// The four `prologue`/`epilogue` shapes, each a direct copy of `spec`.
const SECTION_COPIES: &[&str] = &[
    "prologue: \"{{ spec }}\"",
    "prologue:\n  - \"{{ spec }}\"",
    "epilogue: \"{{ spec }}\"",
    "epilogue:\n  - \"{{ spec }}\"",
];

/// A `prologue` or `epilogue` value that copies a bound value, whole or as
/// a list item, includes the bound file, not the receiver's neighbor.
#[test]
fn file_value_transclusion_section_copies_include_the_bound_file() {
    let checkout = Checkout::new();
    for section in SECTION_COPIES {
        let document = format!("---\n$schema:\n  spec: file(required; eager)\n{section}\n---\nBODY\n");
        let body = checkout.composed(&document, SPEC);
        assert!(body.contains(CALLER), "{section}: {body}");
        assert!(!body.contains(NEIGHBOR), "{section}: {body}");
    }
}

/// A section value that builds new text equal to the spelling is looked up
/// as written, beside the receiver.
#[test]
fn file_value_transclusion_section_built_text_uses_ordinary_lookup() {
    let checkout = Checkout::new();
    for section in ["prologue: \"{{ spec + '' }}\"", "epilogue:\n  - \"{{ spec + '' }}\""] {
        let document = format!("---\n$schema:\n  spec: file(required; eager)\n{section}\n---\nBODY\n");
        let body = checkout.composed(&document, SPEC);
        assert!(body.contains(NEIGHBOR), "{section}: {body}");
        assert!(!body.contains(CALLER), "{section}: {body}");
    }
}

/// The reference check walks a section copy's edge to the bound file: the
/// neighbor's broken link is never reported.
#[test]
fn file_value_transclusion_section_reference_check_selects_the_bound_file() {
    let checkout = Checkout::new();
    checkout.write("docs/sub/mod.md", &format!("{NEIGHBOR}\n\n[broken](./missing.md)\n"));
    let neighbor = checkout.root.join("docs").join("sub").join("mod.md");
    for section in SECTION_COPIES {
        let document = format!("---\n$schema:\n  spec: file(required; eager)\n{section}\n---\nBODY\n");
        let (path, request) = checkout.request(&document, SPEC);
        let options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
        let report = Markdown::try_from(path.as_path()).unwrap().validate_references(options).expect("the check runs");
        assert!(report.issues.is_empty(), "{section}: {:?}", report.issues);
        let included: Vec<_> = report.documents.iter().map(|document| document.source.clone()).collect();
        assert!(included.contains(&ComposeSource::File(checkout.bound())), "{section}: {included:?}");
        assert!(!included.contains(&ComposeSource::File(neighbor.clone())), "{section}: {included:?}");
    }
}

/// A `::map` mapper that returns its item unchanged keeps the item's file;
/// one that builds new text does not.
#[test]
fn file_value_transclusion_a_mapper_copy_keeps_the_item_binding() {
    let checkout = Checkout::new();
    let document = |mapper: &str| {
        format!(
            "---\n$schema:\n  spec: file(required; eager)\n  files: string[]\nfiles: \"{{{{ [spec] }}}}\"\n---\n::map files \"{mapper}\"\n::file {{{{ item }}}}\n::end-map\n"
        )
    };
    let body = checkout.composed(&document("item => item"), SPEC);
    assert!(body.contains(CALLER), "a direct copy: {body}");
    assert!(!body.contains(NEIGHBOR), "a direct copy: {body}");

    let body = checkout.composed(&document("item => item + ''"), SPEC);
    assert!(body.contains(NEIGHBOR), "built text: {body}");
    assert!(!body.contains(CALLER), "built text: {body}");
}

/// A dictionary entry's `value` keeps the file its value bound, read as
/// `i.value` or destructured; the entry's `key` binds nothing.
#[test]
fn file_value_transclusion_a_dictionary_entry_value_keeps_its_binding() {
    let checkout = Checkout::new();
    for (pattern, target) in [("", "i.value"), (" \"{key, value} => {key, value}\"", "value"), (" \"e => e\"", "e.value")] {
        let document = format!(
            "---\n$schema:\n  spec: file(required; eager)\n  table: '{{ a: string(required), b: string(required) }}(required)'\ntable:\n  a: \"{{{{ spec }}}}\"\n  b: sub/mod.md\n---\n::map table{pattern}\n::file {{{{ {target} }}}}\n::end-map\n"
        );
        let body = checkout.composed(&document, SPEC);
        let caller = body.find(CALLER).unwrap_or_else(|| panic!("{pattern}: the bound entry reads the caller's file: {body}"));
        let neighbor = body.find(NEIGHBOR).unwrap_or_else(|| panic!("{pattern}: the plain entry reads the neighbor: {body}"));
        assert!(caller < neighbor, "{pattern}: in entry order: {body}");
    }
}

/// A directive setter that copies a bound value hands the child that file;
/// one that builds new text hands it plain text, looked up beside the child.
#[test]
fn file_value_transclusion_a_directive_setter_copy_carries_the_binding() {
    let checkout = Checkout::new();
    checkout.write("docs/child.md", "COPY_ABS={{ absolute(bound_copy) }}\n");
    let bound = absolute_text(&checkout.bound());
    let neighbor = absolute_text(&checkout.root.join("docs").join("sub").join("mod.md"));
    let parent = |setter: &str| format!("---\n$schema:\n  spec: file(required; eager)\n---\n::file ./child.md {setter}\n");

    for setter in ["set.bound_copy='{{ spec }}'", "set.bound_copy=\"{{ spec }}\"", "set.bound_copy='{{ fm.spec }}'"] {
        let body = checkout.composed(&parent(setter), SPEC);
        assert!(body.contains(&format!("COPY_ABS={bound}")), "{setter}: {body}");
    }
    let body = checkout.composed(&parent("set.bound_copy=\"{{ spec + '' }}\""), SPEC);
    assert!(body.contains(&format!("COPY_ABS={neighbor}")), "built text: {body}");

    // A repeated copy's setter reads its own item; a plain item binds none.
    let document = "---\n$schema:\n  spec: file(required; eager)\n  files: string[]\nfiles: \"{{ [spec, 'sub/mod.md'] }}\"\n---\n::map files\n::file ./child.md set.bound_copy='{{ i }}'\n::end-map\n";
    let body = checkout.composed(document, SPEC);
    let first = body.find(&format!("COPY_ABS={bound}")).unwrap_or_else(|| panic!("the bound item: {body}"));
    let second = body.find(&format!("COPY_ABS={neighbor}")).unwrap_or_else(|| panic!("the plain item: {body}"));
    assert!(first < second, "{body}");
}

/// `as_markdown` content composed while the frontmatter resolves reads a
/// caller's bound file, not the receiver's neighbor.
#[test]
fn file_value_transclusion_frontmatter_as_markdown_reads_the_bound_file() {
    let checkout = Checkout::new();
    let document = "---\n$schema:\n  spec: file(required; eager)\nnested: \"{{ as_markdown('::file ' + spec) }}\"\n---\nNESTED={{ nested }}\n";
    let body = checkout.composed(document, SPEC);
    assert!(body.contains(NEIGHBOR), "built text is looked up beside the receiver: {body}");

    let document = "---\n$schema:\n  spec: file(required; eager)\nnested: \"{{ as_markdown('::file {{ spec }}') }}\"\n---\nNESTED={{ nested }}\n";
    let body = checkout.composed(document, SPEC);
    assert!(body.contains(CALLER), "{body}");
    assert!(!body.contains(NEIGHBOR), "{body}");
}

/// The pre-flight walk selects the file composition includes for a section
/// copy and for a child's target read through a setter copy, so the
/// commands it approves are the ones that run.
#[test]
fn file_value_transclusion_preflight_walks_the_bound_file() {
    let checkout = Checkout::new();
    checkout.write("sub/mod.md", "::shell echo caller\n");
    checkout.write("docs/sub/mod.md", "::shell echo neighbor\n");
    checkout.write("docs/child.md", "::file {{ bound_copy }}\n");
    for document in [
        "---\n$schema:\n  spec: file(required; eager)\nprologue: \"{{ spec }}\"\n---\nBODY\n",
        "---\n$schema:\n  spec: file(required; eager)\nepilogue:\n  - \"{{ spec }}\"\n---\nBODY\n",
        "---\n$schema:\n  spec: file(required; eager)\n---\n::file ./child.md set.bound_copy='{{ spec }}'\n",
    ] {
        let (path, request) = checkout.request(document, SPEC);
        let preflight = Markdown::try_from(path.as_path()).unwrap().compose_preflight(&request).expect("the walk runs");
        assert_eq!(preflight.approval_set(), vec!["echo caller".to_string()], "{document}");
    }
}

/// The reference check hands a child the file a setter copied: the child's
/// target edge reaches the bound file, and the neighbor's broken link is
/// never reported.
#[test]
fn file_value_transclusion_setter_reference_check_selects_the_bound_file() {
    let checkout = Checkout::new();
    checkout.write("docs/sub/mod.md", &format!("{NEIGHBOR}\n\n[broken](./missing.md)\n"));
    checkout.write("docs/child.md", "::file {{ bound_copy }}\n");
    let document = "---\n$schema:\n  spec: file(required; eager)\n---\n::file ./child.md set.bound_copy='{{ spec }}'\n";
    let body = checkout.composed(document, SPEC);
    assert!(body.contains(CALLER) && !body.contains(NEIGHBOR), "{body}");
    let (path, request) = checkout.request(document, SPEC);
    let options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
    let report = Markdown::try_from(path.as_path()).unwrap().validate_references(options).expect("the check runs");
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    let included: Vec<_> = report.documents.iter().map(|document| document.source.clone()).collect();
    assert!(included.contains(&ComposeSource::File(checkout.bound())), "{included:?}");
}

/// A filter predicate and a sort callback read each item with its own file,
/// and the retained, reordered items keep them.
#[test]
fn file_value_transclusion_filter_and_sort_callbacks_keep_item_bindings() {
    let checkout = Checkout::new();
    // The literal reads the receiver's neighbor; only the bound item differs.
    let document = "---\n$schema:\n  spec: file(required; eager)\n  files: string[]\nfiles: \"{{ ['sub/mod.md', spec] }}\"\n---\n::map files filter=\"i => absolute(i) != absolute('sub/mod.md')\" sort=\"i => absolute(i)\"\n::file {{ i }}\n::end-map\n";
    let body = checkout.composed(document, SPEC);
    assert!(body.contains(CALLER), "{body}");
    assert!(!body.contains(NEIGHBOR), "{body}");
}

/// R1-F2.33: the object form `set='{ … }'` hands the child the file a
/// whole-value copy selected, at any depth, as `set.NAME` does; a member that
/// builds new text hands plain text, and a later `set.NAME` replaces a
/// member's file.
#[test]
fn file_value_transclusion_an_object_setter_copy_carries_the_binding() {
    let checkout = Checkout::new();
    checkout.write("docs/child.md", "COPY_ABS={{ absolute(bound_copy) }}\nDEEP_ABS={{ absolute(meta.deep) }}\n");
    let bound = absolute_text(&checkout.bound());
    let neighbor = absolute_text(&checkout.root.join("docs").join("sub").join("mod.md"));
    let parent = |setter: &str| format!("---\n$schema:\n  spec: file(required; eager)\n---\n::file ./child.md {setter}\n");

    for setter in [
        "set='{ bound_copy: \"{{ spec }}\", meta: { deep: \"{{ fm.spec }}\" } }'",
        "set=\"{ bound_copy: '{{ spec }}', meta: { deep: '{{ spec }}' } }\"",
    ] {
        let body = checkout.composed(&parent(setter), SPEC);
        assert!(body.contains(&format!("COPY_ABS={bound}")), "{setter}: {body}");
        assert!(body.contains(&format!("DEEP_ABS={bound}")), "{setter}: {body}");
    }
    let body = checkout.composed(&parent("set='{ bound_copy: \"{{ trim(spec) }}\", meta: { deep: \"{{ spec }}\" } }'"), SPEC);
    assert!(body.contains(&format!("COPY_ABS={neighbor}")), "built text: {body}");
    assert!(body.contains(&format!("DEEP_ABS={bound}")), "{body}");
    let body = checkout.composed(
        &parent("set='{ bound_copy: \"{{ spec }}\", meta: { deep: \"{{ spec }}\" } }' set.bound_copy='sub/mod.md'"),
        SPEC,
    );
    assert!(body.contains(&format!("COPY_ABS={neighbor}")), "a plain set.NAME replaces the member: {body}");
    assert!(body.contains(&format!("DEEP_ABS={bound}")), "{body}");

    // The pre-flight walk and the reference check hand the child the same file.
    checkout.write("sub/mod.md", "::shell echo caller\n");
    checkout.write("docs/sub/mod.md", "::shell echo neighbor\n\n[broken](./missing.md)\n");
    checkout.write("docs/child.md", "::file {{ bound_copy }}\n");
    let document = parent("set='{ bound_copy: \"{{ spec }}\" }'");
    let (path, request) = checkout.request(&document, SPEC);
    let preflight = Markdown::try_from(path.as_path()).unwrap().compose_preflight(&request).expect("the walk runs");
    assert_eq!(preflight.approval_set(), vec!["echo caller".to_string()]);
    checkout.write("sub/mod.md", &format!("{CALLER}\n"));
    let options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
    let report = Markdown::try_from(path.as_path()).unwrap().validate_references(options).expect("the check runs");
    assert!(report.issues.is_empty(), "{:?}", report.issues);
    let included: Vec<_> = report.documents.iter().map(|document| document.source.clone()).collect();
    assert!(included.contains(&ComposeSource::File(checkout.bound())), "{included:?}");
}

/// R1-F2.34: one document included under two parents whose state has the
/// same text but different files composes its own child for each: a parent
/// whose `spec` is bound to the root's `sub/mod.md` hands that file on, while
/// one whose `spec` is plain text is looked up beside the child, with the
/// composed-child cache on or off.
#[test]
fn file_value_transclusion_equal_state_text_with_different_files_is_not_shared() {
    use darkmatter::markdown::compose::CacheAccessMode;
    let checkout = Checkout::new();
    // `g1` writes a file the run spells `sub/mod.md`; `g2` writes that text
    // as a plain string. Both include `p.md`, which includes `c.md`.
    checkout.write("docs/g1.md", "---\n$schema:\n  spec: file(required; eager)\nspec: ../sub/mod.md\n---\n::file ./p.md\n");
    checkout.write("docs/g2.md", "---\nspec: sub/mod.md\n---\n::file ./p.md\n");
    checkout.write("docs/p.md", "::file ./c.md\n");
    checkout.write("docs/c.md", "C_ABS={{ absolute(spec) }}\n");
    let bound = absolute_text(&checkout.bound());
    let neighbor = absolute_text(&checkout.root.join("docs").join("sub").join("mod.md"));
    for mode in [CacheAccessMode::Off, CacheAccessMode::ReadWrite] {
        for (order, document) in [("g1 first", "::file ./g1.md\n\n::file ./g2.md\n"), ("g2 first", "::file ./g2.md\n\n::file ./g1.md\n")] {
            let path = checkout.write("docs/prompt.md", document);
            let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&checkout.root, document))
                .with_source_file(&path)
                .with_cache_access_mode(mode);
            let request = request_at(&checkout.root, options);
            let (composed, _) = Markdown::try_from(path.as_path()).unwrap().compose_with(&request).expect("the document composes");
            let body = composed.content();
            let case = format!("{mode:?}, {order}");
            let shown: Vec<&str> = body.lines().filter(|line| line.starts_with("C_ABS=")).collect();
            let expected = if order == "g1 first" {
                [format!("C_ABS={bound}"), format!("C_ABS={neighbor}")]
            } else {
                [format!("C_ABS={neighbor}"), format!("C_ABS={bound}")]
            };
            assert_eq!(shown, expected, "{case}: {body}");
        }
    }
}

/// The parent state every setter-selector case reads: `spec` is bound to the
/// caller's file and reached directly, through a list, a dictionary, a
/// nested dictionary, a condition, and `||`.
const SELECTOR_STATE: &str = "$schema:\n  spec: file(required; eager)\nfiles: \"{{ [spec] }}\"\nindex: 0\ndict: \"{{ {main: spec} }}\"\nnested: \"{{ {main: {x: spec} } }}\"\nchosen: main\nok: true\nother: x\nempty: \"\"\n";

/// The two ways a directive can set `bound_copy` to `{{ expr }}`: the dot
/// form and a member of the object form. `expr` quotes strings with `"`,
/// which the object form's member writes as `'`.
fn setter_forms(expr: &str) -> [(&'static str, String); 2] {
    [
        ("dot", format!("set.bound_copy='{{{{ {expr} }}}}'")),
        ("object", format!("set='{{ bound_copy: \"{{{{ {} }}}}\" }}'", expr.replace('"', "'"))),
    ]
}

/// Whether a setter hands the child the caller's file or plain text the
/// child looks up beside itself (the neighbor).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Selects {
    Bound,
    Neighbor,
}

/// Composes a parent whose setter is `expr`, in both forms, and checks the
/// file the child's `absolute({read})` names.
fn setter_selector_case(expr: &str, read: &str, selects: Selects) {
    assert_setters_select(&setter_forms(expr), read, selects);
}

/// Composes a parent with each `(form, setter)` and checks the file the
/// child's `absolute({read})` names.
fn assert_setters_select(setters: &[(&str, String)], read: &str, selects: Selects) {
    let checkout = Checkout::new();
    checkout.write("docs/child.md", &format!("COPY_ABS={{{{ absolute({read}) }}}}\n"));
    let expected = match selects {
        Selects::Bound => absolute_text(&checkout.bound()),
        Selects::Neighbor => absolute_text(&checkout.root.join("docs").join("sub").join("mod.md")),
    };
    for (form, setter) in setters {
        let document = format!("---\n{SELECTOR_STATE}---\n::file ./child.md {setter}\n");
        let body = checkout.composed(&document, SPEC);
        assert!(body.contains(&format!("COPY_ABS={expected}")), "{form} `{setter}` should select {selects:?}: {body}");
    }
}

/// One `#[test]` per setter expression; each runs the dot and object forms.
macro_rules! setter_selector_cases {
    ($($name:ident: $expr:literal reads $read:literal => $selects:ident;)*) => {$(
        #[test]
        fn $name() {
            setter_selector_case($expr, $read, Selects::$selects);
        }
    )*};
}

// A setter copies a bound value however the evaluator selects it (a call in
// the index, a condition that calls a function, a branch or fallback whose
// call never runs, a `ctx` read), and the child reads the caller's file.
// Text the setter builds hands plain text, looked up beside the child.
setter_selector_cases! {
    file_value_transclusion_setter_scalar_copy: "spec" reads "bound_copy" => Bound;
    file_value_transclusion_setter_literal_index: "files[0]" reads "bound_copy" => Bound;
    file_value_transclusion_setter_literal_key: "dict[\"main\"]" reads "bound_copy" => Bound;
    file_value_transclusion_setter_variable_index: "files[index]" reads "bound_copy" => Bound;
    file_value_transclusion_setter_negative_index: "files[-1]" reads "bound_copy" => Bound;
    file_value_transclusion_setter_computed_key: "dict[chosen]" reads "bound_copy" => Bound;
    file_value_transclusion_setter_computed_key_then_member: "nested[chosen].x" reads "bound_copy" => Bound;
    file_value_transclusion_setter_parenthesized_base_index: "(files)[index]" reads "bound_copy" => Bound;
    file_value_transclusion_setter_ternary_arm: "ok ? spec : other" reads "bound_copy" => Bound;
    file_value_transclusion_setter_or_left: "spec || other" reads "bound_copy" => Bound;
    file_value_transclusion_setter_or_right: "empty || spec" reads "bound_copy" => Bound;
    file_value_transclusion_setter_concatenation_is_plain_text: "spec + \"\"" reads "bound_copy" => Neighbor;
    file_value_transclusion_setter_with_a_call_in_the_index: "files[length(files) - 1]" reads "bound_copy" => Bound;
    file_value_transclusion_setter_condition_calling_a_function: "file_exists(spec) ? spec : other" reads "bound_copy" => Bound;
    file_value_transclusion_setter_unused_arm_with_a_call: "ok ? spec : absolute(other)" reads "bound_copy" => Bound;
    file_value_transclusion_setter_unused_fallback_with_a_call: "spec || absolute(other)" reads "bound_copy" => Bound;
    file_value_transclusion_setter_condition_reading_ctx: "ctx.repo_root != null ? spec : other" reads "bound_copy" => Bound;
    file_value_transclusion_setter_ctx_condition_selecting_an_item: "ctx.repo_root != null ? files[index] : other" reads "bound_copy" => Bound;
}

/// One `#[test]` per setter expression; each runs the dot and object forms
/// through every consumer.
macro_rules! setter_consumer_cases {
    ($($name:ident: $expr:literal;)*) => {$(
        #[test]
        fn $name() {
            for (form, setter) in setter_forms($expr) {
                assert_setter_reaches_every_consumer(&format!("{form} `{}`", $expr), &setter);
            }
        }
    )*};
}

// Each copy that needs the whole expression context reaches the caller's
// file in the child's `::file`, the reference check, and the pre-flight walk.
setter_consumer_cases! {
    file_value_transclusion_consumers_of_a_call_in_the_index: "files[length(files) - 1]";
    file_value_transclusion_consumers_of_a_condition_calling_a_function: "file_exists(spec) ? spec : other";
    file_value_transclusion_consumers_of_an_unused_arm_with_a_call: "ok ? spec : absolute(other)";
    file_value_transclusion_consumers_of_an_unused_fallback_with_a_call: "spec || absolute(other)";
    file_value_transclusion_consumers_of_a_condition_reading_ctx: "ctx.repo_root != null ? spec : other";
    file_value_transclusion_consumers_of_a_ctx_condition_selecting_an_item: "ctx.repo_root != null ? files[index] : other";
}

/// Text a setter builds is plain in every consumer: the child includes the
/// neighbor, the reference check reports the neighbor's broken link, and
/// the pre-flight walk approves the neighbor's command.
#[test]
fn file_value_transclusion_built_text_setter_selects_the_neighbor_in_every_consumer() {
    for (form, setter) in setter_forms("spec + \"\"") {
        assert_setter_consumers(&format!("{form} built text"), &setter, Selects::Neighbor);
    }
}

/// Inside a `::map`, a setter's computed index reads the item frame: the
/// item that selects the bound list entry hands the caller's file, the one
/// that selects the plain entry hands plain text.
#[test]
fn file_value_transclusion_setter_computed_index_in_a_map_reads_the_item() {
    let checkout = Checkout::new();
    checkout.write("docs/child.md", "COPY_ABS={{ absolute(bound_copy) }}\n");
    let bound = absolute_text(&checkout.bound());
    let neighbor = absolute_text(&checkout.root.join("docs").join("sub").join("mod.md"));
    for (form, setter) in setter_forms("files[i]") {
        let document = format!(
            "---\n$schema:\n  spec: file(required; eager)\n  picks: number[]\nfiles: \"{{{{ [spec, 'sub/mod.md'] }}}}\"\npicks: [1, 0]\n---\n::map picks\n::file ./child.md {setter}\n::end-map\n"
        );
        let body = checkout.composed(&document, SPEC);
        let plain = body.find(&format!("COPY_ABS={neighbor}")).unwrap_or_else(|| panic!("{form}: the plain entry: {body}"));
        let selected = body.find(&format!("COPY_ABS={bound}")).unwrap_or_else(|| panic!("{form}: the bound entry: {body}"));
        assert!(plain < selected, "{form}: in item order: {body}");
    }
}

/// Inside a `::map` over files, a setter that reads `ctx` to choose the
/// item hands each item's own file: the bound item the caller's, the plain
/// one plain text.
#[test]
fn file_value_transclusion_setter_ctx_condition_in_a_map_reads_the_item() {
    let checkout = Checkout::new();
    checkout.write("docs/child.md", "COPY_ABS={{ absolute(bound_copy) }}\n");
    let bound = absolute_text(&checkout.bound());
    let neighbor = absolute_text(&checkout.root.join("docs").join("sub").join("mod.md"));
    for (form, setter) in setter_forms("ctx.repo_root != null ? i : other") {
        let document = format!(
            "---\n$schema:\n  spec: file(required; eager)\n  files: string[]\nfiles: \"{{{{ [spec, 'sub/mod.md'] }}}}\"\nother: x\n---\n::map files\n::file ./child.md {setter}\n::end-map\n"
        );
        let body = checkout.composed(&document, SPEC);
        let selected = body.find(&format!("COPY_ABS={bound}")).unwrap_or_else(|| panic!("{form}: the bound item: {body}"));
        let plain = body.find(&format!("COPY_ABS={neighbor}")).unwrap_or_else(|| panic!("{form}: the plain item: {body}"));
        assert!(selected < plain, "{form}: in item order: {body}");
    }
}

/// A setter evaluated only after a command runs (a file read below a
/// `::shell`) carries the file of that evaluation. The condition reads a
/// file the command creates, so it selects the copy only when evaluated
/// after the command.
#[test]
fn file_value_transclusion_setter_evaluated_after_a_command_carries_the_binding() {
    use darkmatter::markdown::compose::shell_expansion::{
        ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest, ShellExpansionOptions,
    };
    struct AllowAll;
    impl ShellApprovalHandler for AllowAll {
        fn approve(
            &self,
            _request: ShellApprovalRequest,
        ) -> Result<ShellApprovalDecision, darkmatter::markdown::compose::ShellExpansionError> {
            Ok(ShellApprovalDecision::AllowOnce)
        }
    }
    let checkout = Checkout::new();
    checkout.write("docs/child.md", "COPY_ABS={{ absolute(bound_copy) }}\n");
    let bound = absolute_text(&checkout.bound());
    for (form, setter) in setter_forms("file_exists('./made/.git/HEAD') ? spec : other") {
        let _ = fs::remove_dir_all(checkout.root.join("docs").join("made"));
        let document = format!("---\n{SELECTOR_STATE}---\n::shell git init made\n\n::file ./child.md {setter}\n");
        let (path, request) = checkout.request(&document, SPEC);
        let options = request
            .options()
            .clone()
            .with_config_snapshot(crate::request_support::shell_config(&checkout.root, &[]))
            .with_shell(ShellExpansionOptions::default())
            .with_shell_working_directory(checkout.root.join("docs"))
            .with_shell_approval_handler(std::sync::Arc::new(AllowAll));
        let request = request_at(&checkout.root, options);
        let (composed, _) = Markdown::try_from(path.as_path()).unwrap().compose_with(&request).expect("the document composes");
        let body = composed.content();
        assert!(body.contains(&format!("COPY_ABS={bound}")), "{form}: {body}");
    }
}

/// A computed-index setter copy reaches the caller's file in every consumer
/// of the setter: the child's own `::file` includes it, the pre-flight walk
/// approves its command, and the reference check walks it instead of the
/// neighbor (whose broken link is never reported).
#[test]
fn file_value_transclusion_computed_index_setter_reaches_every_consumer() {
    for expr in ["files[index]", "files[-1]", "dict[chosen]"] {
        for (form, setter) in setter_forms(expr) {
            assert_setter_reaches_every_consumer(&format!("{form} `{expr}`"), &setter);
        }
    }
}

/// Composes, reference-checks, and pre-flights a parent whose `setter`
/// hands `bound_copy` to a child that includes it, and checks that each
/// reaches the caller's file.
fn assert_setter_reaches_every_consumer(case: &str, setter: &str) {
    assert_setter_consumers(case, setter, Selects::Bound);
}

/// Composes, reference-checks, and pre-flights a parent whose `setter`
/// hands `bound_copy` to a child that includes it, and checks that each
/// reaches the file `selects` names; only the neighbor has a broken link.
fn assert_setter_consumers(case: &str, setter: &str, selects: Selects) {
    let checkout = Checkout::new();
    checkout.write("docs/child.md", "::file {{ bound_copy }}\n");
    let document = format!("---\n{SELECTOR_STATE}---\n::file ./child.md {setter}\n");
    let (reached, missed, selected, command) = match selects {
        Selects::Bound => (CALLER, NEIGHBOR, checkout.bound(), "echo caller"),
        Selects::Neighbor => (NEIGHBOR, CALLER, checkout.root.join("docs").join("sub").join("mod.md"), "echo neighbor"),
    };

    checkout.write("docs/sub/mod.md", &format!("{NEIGHBOR}\n\n[broken](./missing.md)\n"));
    let body = checkout.composed(&document, SPEC);
    assert!(body.contains(reached) && !body.contains(missed), "{case}: {body}");
    let (path, request) = checkout.request(&document, SPEC);
    let options = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
    let report = Markdown::try_from(path.as_path()).unwrap().validate_references(options).expect("the check runs");
    assert_eq!(report.issues.is_empty(), selects == Selects::Bound, "{case}: {:?}", report.issues);
    let included: Vec<_> = report.documents.iter().map(|document| document.source.clone()).collect();
    assert!(included.contains(&ComposeSource::File(selected)), "{case}: {included:?}");

    checkout.write("sub/mod.md", "::shell echo caller\n");
    checkout.write("docs/sub/mod.md", "::shell echo neighbor\n");
    let preflight = Markdown::try_from(path.as_path()).unwrap().compose_preflight(&request).expect("the walk runs");
    assert_eq!(preflight.approval_set(), vec![command.to_string()], "{case}");
}

/// A template may hold the quote that delimits its option: composition
/// interpolates before it reads options, so the setter still copies the
/// bound value, in either quote style, in the dot and object forms, beside
/// other templates and a `{{{ … }}}` literal on the same line.
#[test]
fn file_value_transclusion_setter_template_holding_the_option_quote_carries_the_binding() {
    assert_setters_select(&option_quote_setters("spec || 'x'", "spec || \"x\""), "bound_copy", Selects::Bound);
}

/// Text built with the option's own quote inside the template stays plain.
#[test]
fn file_value_transclusion_setter_built_text_holding_the_option_quote_is_plain_text() {
    assert_setters_select(&option_quote_setters("spec + ''", "spec + \"\""), "bound_copy", Selects::Neighbor);
}

/// Every consumer of a setter reads past a template holding its option's quote.
#[test]
fn file_value_transclusion_setter_template_holding_the_option_quote_reaches_every_consumer() {
    for (form, setter) in option_quote_setters("spec || 'x'", "spec || \"x\"") {
        assert_setter_reaches_every_consumer(form, &setter);
    }
}

/// Setters for `bound_copy` whose template holds the quote delimiting its
/// option: `single` inside `'…'` options, `double` inside `"…"` options.
fn option_quote_setters(single: &str, double: &str) -> [(&'static str, String); 5] {
    [
        ("single-quoted dot", format!("set.bound_copy='{{{{ {single} }}}}'")),
        ("single-quoted object", format!("set='{{ bound_copy: \"{{{{ {single} }}}}\" }}'")),
        ("double-quoted dot", format!("set.bound_copy=\"{{{{ {double} }}}}\"")),
        ("double-quoted object", format!("set=\"{{ bound_copy: '{{{{ {double} }}}}' }}\"")),
        (
            "beside other templates",
            format!("set.note='{{{{{{ note }}}}}}' set.label='{{{{ 'a' + 'b' }}}}' set='{{ bound_copy: \"{{{{ {single} }}}}\", other: \"{{{{ 'y' }}}}\" }}'"),
        ),
    ]
}

/// A constructed list or object hands each copied leaf its file: written as
/// a dot-form `{{ [spec] }}` / `{{ {a: spec} }}`, or as the object form's own
/// list or object around a `{{ spec }}` member (an object-form member is a
/// string, so a constructor inside one would be inserted as text).
#[test]
fn file_value_transclusion_setter_constructors_carry_each_leaf() {
    assert_setters_select(
        &[
            ("dot", "set.bound_copy='{{ [spec] }}'".to_string()),
            ("object", "set='{ bound_copy: [\"{{ spec }}\"] }'".to_string()),
        ],
        "bound_copy[0]",
        Selects::Bound,
    );
    assert_setters_select(
        &[
            ("dot", "set.bound_copy='{{ {a: spec} }}'".to_string()),
            ("object", "set='{ bound_copy: { a: \"{{ spec }}\" } }'".to_string()),
        ],
        "bound_copy.a",
        Selects::Bound,
    );
}

/// A copy whose index calls a function, inside a constructor or a nested
/// object-form member, hands the copied leaf its file.
#[test]
fn file_value_transclusion_setter_constructors_with_a_call_carry_each_leaf() {
    let pick = "files[length(files) - 1]";
    assert_setters_select(
        &[
            ("dot list", format!("set.bound_copy='{{{{ [{pick}] }}}}'")),
            ("object-form list", format!("set='{{ bound_copy: [\"{{{{ {pick} }}}}\"] }}'")),
        ],
        "bound_copy[0]",
        Selects::Bound,
    );
    assert_setters_select(
        &[
            ("dot object", format!("set.bound_copy='{{{{ {{a: {pick}}} }}}}'")),
            ("object-form mapping", format!("set='{{ bound_copy: {{ a: \"{{{{ {pick} }}}}\" }} }}'")),
        ],
        "bound_copy.a",
        Selects::Bound,
    );
}

/// An object-form value that is one template, or a member whose value is a
/// bare template writing a list, carries the files of the value it wrote.
#[test]
fn file_value_transclusion_object_form_whole_templates_carry_their_files() {
    assert_setters_select(&[("whole object", "set='{{ {bound_copy: spec} }}'".to_string())], "bound_copy", Selects::Bound);
    assert_setters_select(&[("bare list member", "set='{ bound_copy: {{ [spec] }} }'".to_string())], "bound_copy[0]", Selects::Bound);
}

/// A `{{{ … }}}` literal writes template text, never a copied file.
#[test]
fn file_value_transclusion_setter_literal_template_carries_nothing() {
    let checkout = Checkout::new();
    checkout.write("docs/child.md", "COPY={{ bound_copy }}\n");
    for setter in ["set.bound_copy='{{{ spec }}}'", "set='{ bound_copy: \"{{{ spec }}}\" }'"] {
        let document = format!("---\n{SELECTOR_STATE}---\n::file ./child.md {setter}\n");
        let body = checkout.composed(&document, SPEC);
        assert!(body.contains("COPY={{ spec }}"), "`{setter}`: {body}");
    }
}

/// A computed index selects the bound file outside setters too: a
/// frontmatter copy read through `absolute()`, and a direct `::file` target.
#[test]
fn file_value_transclusion_computed_index_frontmatter_and_target_select_the_bound_file() {
    let checkout = Checkout::new();
    let document = format!("---\n{SELECTOR_STATE}copy: \"{{{{ files[index] }}}}\"\n---\nCOPY_ABS={{{{ absolute(copy) }}}}\n\n::file {{{{ files[index] }}}}\n");
    let body = checkout.composed(&document, SPEC);
    assert!(body.contains(&format!("COPY_ABS={}", absolute_text(&checkout.bound()))), "{body}");
    assert!(body.contains(CALLER) && !body.contains(NEIGHBOR), "{body}");
}
