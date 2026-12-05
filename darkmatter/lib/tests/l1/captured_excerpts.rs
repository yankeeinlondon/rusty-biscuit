//! Captured sites and the excerpts cut from them (`user_events::source`):
//! a site is anchored by a property path or the text as written, its region
//! bounds every context line, and an excerpt never reads a file.

use std::path::PathBuf;
use std::sync::Arc;

use darkmatter::markdown::compose::expression::DiagnosticExcerpt;
use darkmatter::user_events::source::{CapturedSite, EventAnchor, excerpt};
use simplified_schema::PropertyPath;

fn path(text: &str) -> PropertyPath {
    PropertyPath::parse(text).expect("a property path")
}

fn frontmatter(source: &str, property: &str) -> CapturedSite {
    CapturedSite::frontmatter_property(Some(PathBuf::from("doc.md")), Arc::from(source), &path(property))
        .unwrap_or_else(|| panic!("{property} is authored in {source:?}"))
}

/// `(text, marked, caret)` of each excerpt line.
fn rows(site: &CapturedSite, context: usize) -> Vec<(String, bool, Option<usize>)> {
    excerpt(site, context).lines.into_iter().map(|line| (line.text, line.marked, line.caret)).collect()
}

fn row(text: &str, marked: bool) -> (String, bool, Option<usize>) {
    (text.to_string(), marked, None)
}

#[test]
fn a_removed_key_shows_its_whole_value_between_the_fences() {
    let source = "---\npre_checks:\n  - command: test\n---\nbody\n";
    let site = frontmatter(source, "pre_checks");
    assert_eq!(site.anchor(), &EventAnchor::Property(path("pre_checks")));
    assert_eq!(site.line(), 2);
    assert_eq!(site.value_text(), Some("- command: test"));
    assert_eq!(rows(&site, 2), vec![row("---", false), row("pre_checks:", true), row("  - command: test", true), row("---", false)]);
    assert_eq!(excerpt(&site, 2).link_line, 2);
}

#[test]
fn an_exact_nested_path_marks_only_its_key_and_value() {
    let source = "---\nsequence:\n  - prompt: one\n  - prompt: two\nafter: 1\n---\n";
    let site = frontmatter(source, "sequence.1.prompt");
    assert_eq!(site.value_text(), Some("two"));
    assert_eq!(site.line(), 4);
    assert_eq!(
        rows(&site, 1),
        vec![row("  - prompt: one", false), row("  - prompt: two", true), row("after: 1", false)],
    );
}

#[test]
fn a_multi_line_value_marks_every_line() {
    let source = "---\ntitle: x\nprompt: |\n  first\n  second\nend: 1\n---\n";
    let site = frontmatter(source, "prompt");
    let shown = rows(&site, 0);
    assert_eq!(shown, vec![row("prompt: |", true), row("  first", true), row("  second", true)]);
}

#[test]
fn an_alias_is_located_but_what_it_expands_to_is_not() {
    let source = "---\nbase: &b\n  x: 1\nother: *b\n---\n";
    assert_eq!(frontmatter(source, "other").value_text(), Some("*b"));
    assert!(CapturedSite::frontmatter_property(None, Arc::from(source), &path("other.x")).is_none());
    assert!(CapturedSite::frontmatter_property(None, Arc::from(source), &path("missing")).is_none());
}

#[test]
fn a_one_line_frontmatter_block_keeps_both_fences() {
    let source = "---\nshell: true\n---\n";
    assert_eq!(rows(&frontmatter(source, "shell"), 5), vec![row("---", false), row("shell: true", true), row("---", false)]);
}

#[test]
fn plain_yaml_has_no_fences_and_its_first_and_last_lines_bound_the_context() {
    let source: Arc<str> = Arc::from("first: 1\nmiddle: 2\nlast: 3\n");
    let first = CapturedSite::data_property(None, Arc::clone(&source), &path("first")).expect("first");
    assert_eq!(rows(&first, 3), vec![row("first: 1", true), row("middle: 2", false), row("last: 3", false)]);
    let last = CapturedSite::data_property(None, source, &path("last")).expect("last");
    assert_eq!(rows(&last, 1), vec![row("middle: 2", false), row("last: 3", true)]);
}

#[test]
fn a_body_excerpt_never_pulls_in_frontmatter() {
    let source = "---\ntitle: x\n---\nfirst {{ bad( }}\nsecond\n";
    let start = source.find("{{").unwrap();
    let span = start..start + "{{ bad( }}".len();
    let site = CapturedSite::body_text(None, Arc::from(source), span.clone()).expect("body site");
    assert_eq!(site.anchor(), &EventAnchor::Text { written: "{{ bad( }}".into(), span });
    assert_eq!(rows(&site, 5), vec![("first {{ bad( }}".to_string(), true, Some(6)), row("second", false)]);
    assert!(CapturedSite::body_text(None, Arc::from(source), 4..9).is_none(), "frontmatter text is not body text");
}

#[test]
fn crlf_endings_are_stripped_from_every_line() {
    let source = "---\r\na: 1\r\nb: two\r\n---\r\n";
    assert_eq!(rows(&frontmatter(source, "b"), 1), vec![row("a: 1", false), row("b: two", true), row("---", false)]);
}

#[test]
fn tabs_and_wide_characters_stay_as_authored_with_a_byte_caret() {
    let source = "---\nname: x\n---\n\tcafé {{ é( }}\n";
    let start = source.find("{{").unwrap();
    let site = CapturedSite::body_text(None, Arc::from(source), start..start + 2).unwrap();
    let shown = rows(&site, 0);
    assert_eq!(shown, vec![("\tcafé {{ é( }}".to_string(), true, Some("\tcafé ".len()))]);
}

#[test]
fn a_blank_marked_line_stays_and_blank_context_is_trimmed() {
    let source: Arc<str> = Arc::from("a: 1\n\nkey: |\n  x\n\n  y\n\nz: 2\n");
    let site = CapturedSite::data_property(None, source, &path("key")).expect("key");
    assert_eq!(
        rows(&site, 1),
        vec![row("key: |", true), row("  x", true), row("", true), row("  y", true)],
        "the blank context above and below is dropped, the blank value line kept",
    );
}

#[test]
fn zero_context_shows_only_the_marked_lines() {
    let source = "---\na: 1\nb: 2\nc: 3\n---\n";
    assert_eq!(rows(&frontmatter(source, "b"), 0), vec![row("b: 2", true)]);
}

#[test]
fn a_huge_context_is_bounded_by_the_region() {
    let source = "---\na: 1\n---\nbody\n";
    assert_eq!(rows(&frontmatter(source, "a"), usize::MAX), vec![row("---", false), row("a: 1", true), row("---", false)]);
}

#[test]
fn a_legacy_one_line_capture_has_no_neighbors() {
    let line = DiagnosticExcerpt::of_line(Some(PathBuf::from("doc.md")), "count: hello", 7, Some(8), Some(7));
    let site = CapturedSite::from_excerpt(&line);
    assert_eq!(site.line(), 7);
    assert!(site.proves(Some(std::path::Path::new("doc.md")), Some(7)));
    assert_eq!(rows(&site, 3), vec![("count: hello".to_string(), true, Some(7))]);
}

#[test]
fn a_site_without_a_caret_shows_none() {
    let site = frontmatter("---\nkey: value\n---\n", "key");
    assert_eq!(site.caret(), None);
    assert!(excerpt(&site, 2).lines.iter().all(|line| line.caret.is_none()));
}

#[test]
fn a_site_proves_only_the_lines_it_spans_in_its_own_file() {
    let site = frontmatter("---\nlist:\n  - one\nnext: 1\n---\n", "list");
    let file = Some(std::path::Path::new("doc.md"));
    assert!(site.proves(file, Some(2)) && site.proves(file, Some(3)));
    assert!(!site.proves(file, Some(4)));
    assert!(!site.proves(Some(std::path::Path::new("other.md")), Some(2)));
    assert!(!site.proves(file, None));
}

#[test]
fn sites_cut_from_different_captures_keep_their_own_text() {
    let parent = frontmatter("---\ncount: 1\nshared: parent\n---\n", "shared");
    let child = CapturedSite::frontmatter_property(Some(PathBuf::from("child.md")), Arc::from("---\nshared: child\n---\n"), &path("shared"))
        .unwrap();
    assert_eq!(rows(&parent, 1), vec![row("count: 1", false), row("shared: parent", true), row("---", false)]);
    assert_eq!(rows(&child, 1), vec![row("---", false), row("shared: child", true), row("---", false)]);
}
