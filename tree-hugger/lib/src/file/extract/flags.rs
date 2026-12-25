//! The deprecation and test flags (`Capability::Flags`): syntax and
//! file-name heuristics, documented in
//! `docs/symbol-kinds-and-visibility/documentation-flags-and-metrics.md#deprecation-and-test-flags`.

use std::collections::HashMap;
use std::path::Path;

use super::attributes::{
    SyntacticAttribute, first_named_non_comment, rust_attribute, rust_attribute_path_tokens, rust_cfg_attr_payload,
    rust_outer_attribute_nodes,
};
use super::*;
use crate::file::parents::IndexedParent as _;
use crate::analysis::counters::count_shared_context_steps;
use crate::analysis::name_identity::{is_rust_test_attribute, rust_identifier_key};

/// Whether a declaration carries its language's deprecation marker: one of
/// its `attributes` (from [`declaration_attributes`](super::attributes::declaration_attributes),
/// so a C++ name's own declarator attributes count), a `@deprecated` tag in
/// its attached doc block (`doc`, from [`extract_doc_comment`]) or, in Go, a
/// doc paragraph starting `Deprecated:`. Ordinary comments are never read.
pub(crate) fn is_deprecated(
    attributes: &[SyntacticAttribute],
    doc: Option<&str>,
    language: ProgrammingLanguage,
) -> bool {
    match language {
        ProgrammingLanguage::Rust | ProgrammingLanguage::Cpp => {
            attributes.iter().any(|attribute| attribute.name == "deprecated")
        }
        ProgrammingLanguage::Java => {
            attributes
                .iter()
                .any(|attribute| matches!(attribute.name.as_str(), "Deprecated" | "java.lang.Deprecated"))
                || doc.is_some_and(has_deprecated_tag)
        }
        ProgrammingLanguage::CSharp => attributes
            .iter()
            .any(|attribute| csharp_attribute_is(attribute, &["Obsolete"])),
        ProgrammingLanguage::JavaScript | ProgrammingLanguage::TypeScript | ProgrammingLanguage::Php => {
            doc.is_some_and(has_deprecated_tag)
        }
        ProgrammingLanguage::Go => doc.is_some_and(has_deprecated_paragraph),
        ProgrammingLanguage::Swift => attributes
            .iter()
            .any(is_swift_unconditional_deprecation),
        ProgrammingLanguage::Scala => attributes
            .iter()
            .any(|attribute| matches!(attribute.name.as_str(), "deprecated" | "scala.deprecated")),
        ProgrammingLanguage::Python => attributes.iter().any(|attribute| {
            matches!(
                attribute.name.as_str(),
                "deprecated" | "typing_extensions.deprecated" | "warnings.deprecated"
            )
        }),
        ProgrammingLanguage::C
        | ProgrammingLanguage::Perl
        | ProgrammingLanguage::Lua
        | ProgrammingLanguage::Bash
        | ProgrammingLanguage::Zsh => false,
    }
}

/// Whether a declaration's `attributes` hold a test attribute: Rust
/// `#[test]` or `#[<path>::test]`, Java `@Test` (qualified or not), C#
/// `[Test]`, `[Fact]` or `[TestMethod]`.
pub(crate) fn has_test_attribute(attributes: &[SyntacticAttribute], language: ProgrammingLanguage) -> bool {
    match language {
        ProgrammingLanguage::Rust => attributes
            .iter()
            .any(|attribute| is_rust_test_attribute(&attribute.name)),
        ProgrammingLanguage::Java => attributes
            .iter()
            .any(|attribute| attribute.name == "Test" || attribute.name.ends_with(".Test")),
        ProgrammingLanguage::CSharp => attributes
            .iter()
            .any(|attribute| csharp_attribute_is(attribute, &["Test", "Fact", "TestMethod"])),
        _ => false,
    }
}

/// How a Rust test entry point names its runtime tests: one exact name, or
/// an `rstest` family (the name itself and its `::` descendants, since case
/// and value expansion add names below it). A family outranks an exact
/// marker written on the same function.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum RustTestMarker {
    Exact,
    Rstest,
}

/// The test-entry-point marker of a Rust `function_item`, if it is one: a
/// free function at module level (directly in the file or in an inline
/// `mod` chain reaching it) with an outer `#[test]`, `#[tokio::test]`,
/// `#[rstest]` or `#[rstest::rstest]`, arguments allowed, written directly
/// or inside `cfg_attr` at any nesting (its condition is not evaluated).
///
/// Only these literal paths count: a method, a trait item, a nested
/// function or a function in a module inside a block is never an entry
/// point, and neither is another path ending in `::test`. `#[ignore]` does
/// not suppress the marker.
pub(crate) fn rust_test_marker(function: Node<'_>, source: &str) -> Option<RustTestMarker> {
    if function.kind() != "function_item" || !is_at_module_level(function) {
        return None;
    }
    let mut marker = None;
    for attribute in rust_outer_attribute_nodes(function) {
        let Some(path) = first_named_non_comment(attribute) else { continue };
        collect_test_marker(&[path], attribute.child_by_field_name("arguments"), source, &mut marker);
    }
    marker
}

fn collect_test_marker(path: &[Node<'_>], arguments: Option<Node<'_>>, source: &str, marker: &mut Option<RustTestMarker>) {
    let tokens = rust_attribute_path_tokens(path, source);
    let found = match tokens.iter().map(AsRef::as_ref).collect::<Vec<&str>>().as_slice() {
        ["test"] | ["tokio", "::", "test"] => RustTestMarker::Exact,
        ["rstest"] | ["rstest", "::", "rstest"] => RustTestMarker::Rstest,
        ["cfg_attr"] => {
            for payload in arguments.map(rust_cfg_attr_payload).unwrap_or_default() {
                let split = payload
                    .iter()
                    .position(|token| matches!(token.kind(), "token_tree" | "="))
                    .unwrap_or(payload.len());
                let arguments = payload.get(split).filter(|token| token.kind() == "token_tree").copied();
                collect_test_marker(&payload[..split], arguments, source, marker);
            }
            return;
        }
        _ => return,
    };
    *marker = (*marker).max(Some(found));
}

/// Whether a declaration sits directly in the file or in an inline `mod`
/// whose ancestors are all inline `mod`s up to the file.
fn is_at_module_level(declaration: Node<'_>) -> bool {
    let mut node = declaration;
    loop {
        let Some(parent) = node.indexed_parent() else { return false };
        match parent.kind() {
            "source_file" => return true,
            "declaration_list" => match parent.indexed_parent() {
                Some(module) if module.kind() == "mod_item" => node = module,
                _ => return false,
            },
            _ => return false,
        }
    }
}

/// Whether a Rust declaration is, or is inside, an item marked
/// `#[cfg(test)]`, or a module or file whose inner attributes say
/// `#![cfg(test)]`. `cfg(any(test, …))` and other compound predicates do not
/// count.
///
/// `inner_cfg_test` remembers each file root's and module body's inner
/// attribute answer by node id; pass one map for every declaration of a
/// file, so each root or module body has its children read at most once.
pub(crate) fn is_in_rust_cfg_test(
    declaration: Node<'_>,
    source: &str,
    inner_cfg_test: &mut HashMap<usize, bool>,
) -> bool {
    let mut current = Some(declaration);
    while let Some(node) = current {
        let mut outer = Vec::new();
        super::attributes::rust_outer_attributes(node, source, &mut outer);
        if outer.iter().any(is_cfg_test) {
            return true;
        }
        // A module's inner attributes sit in its body.
        let inner_host = match node.kind() {
            "source_file" => Some(node),
            "mod_item" => node.child_by_field_name("body"),
            _ => None,
        };
        if let Some(host) = inner_host {
            count_shared_context_steps(1);
            let has_inner = *inner_cfg_test
                .entry(host.id())
                .or_insert_with(|| has_inner_cfg_test(host, source));
            if has_inner {
                return true;
            }
        }
        current = node.indexed_parent();
    }
    false
}

fn has_inner_cfg_test(host: Node<'_>, source: &str) -> bool {
    let mut cursor = host.walk();
    let mut steps = 0;
    let found = host
        .children(&mut cursor)
        .inspect(|_| steps += 1)
        .filter(|child| child.kind() == "inner_attribute_item")
        .filter_map(|item| find_child_by_kind(item, "attribute"))
        .any(|attribute| is_cfg_test(&rust_attribute(attribute, source)));
    count_shared_context_steps(steps);
    found
}

/// `cfg(test)`: the one argument is the `test` identifier. Raw spellings
/// and intervening comments have the same meaning as ordinary spellings.
pub(crate) fn is_cfg_test(attribute: &SyntacticAttribute) -> bool {
    rust_identifier_key(&attribute.name) == "cfg"
        && attribute
            .arguments
            .as_deref()
            .is_some_and(|arguments| matches!(arguments, [test] if rust_identifier_key(test) == "test"))
}

/// Whether every declaration of the file at `path` is test-only code by its
/// name: Go `*_test.go`; Python `test_*.py`, `*_test.py` and `conftest.py`;
/// JavaScript and TypeScript `*.test.*` and `*.spec.*`; Rust files below the
/// `tests/` directory of the nearest enclosing Cargo package.
///
/// `holds_cargo_manifest(dir)` answers whether `dir` holds a `Cargo.toml` in
/// the tree the file's bytes come from: today's checkout for a file read
/// from disk, the pinned base tree for a historical one. It is asked only
/// for Rust. The answer is captured once, when a [`SourceFile`] is built,
/// and applied after cache lookup (`SymbolQueryResult::finish`); it never
/// enters a stored record.
///
/// [`SourceFile`]: crate::SourceFile
pub(crate) fn is_test_file(
    path: &Path,
    language: ProgrammingLanguage,
    holds_cargo_manifest: impl FnMut(&Path) -> bool,
) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    match language {
        ProgrammingLanguage::Go => name.ends_with("_test.go"),
        ProgrammingLanguage::Python => {
            name == "conftest.py"
                || (name.starts_with("test_") && name.ends_with(".py"))
                || name.ends_with("_test.py")
        }
        ProgrammingLanguage::JavaScript | ProgrammingLanguage::TypeScript => {
            let segments: Vec<&str> = name.split('.').collect();
            segments.len() >= 3
                && segments[1..segments.len() - 1]
                    .iter()
                    .any(|segment| matches!(*segment, "test" | "spec"))
        }
        ProgrammingLanguage::Rust => is_in_cargo_tests_dir(path, holds_cargo_manifest),
        _ => false,
    }
}

/// Whether a directory holds a `Cargo.toml` in today's checkout.
pub(crate) fn live_cargo_manifest(dir: &Path) -> bool {
    dir.join("Cargo.toml").is_file()
}

/// Whether `path`, relative to the nearest ancestor directory holding a
/// `Cargo.toml`, starts with a `tests` component. A file with no such
/// ancestor is not in a package's `tests/`.
fn is_in_cargo_tests_dir(path: &Path, mut holds_cargo_manifest: impl FnMut(&Path) -> bool) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    for root in parent.ancestors() {
        if holds_cargo_manifest(root) {
            return path
                .strip_prefix(root)
                .ok()
                .and_then(|relative| relative.components().next())
                .is_some_and(|first| first.as_os_str() == "tests");
        }
    }
    false
}

/// A C# attribute by its last name segment, with or without the
/// `Attribute` suffix C# lets a use omit (`[System.ObsoleteAttribute]` is
/// `Obsolete`).
fn csharp_attribute_is(attribute: &SyntacticAttribute, names: &[&str]) -> bool {
    let last = attribute.name.rsplit('.').next().unwrap_or(&attribute.name);
    let last = last.strip_suffix("Attribute").unwrap_or(last);
    names.contains(&last)
}

/// `@available(*, deprecated…)`: deprecated on every platform. Only a
/// top-level argument that is `deprecated` or `deprecated: …` counts, never
/// the word inside a `message:` string.
fn is_swift_unconditional_deprecation(attribute: &SyntacticAttribute) -> bool {
    if attribute.name != "available" {
        return false;
    }
    let Some(arguments) = attribute.arguments.as_deref() else {
        return false;
    };
    arguments.first().is_some_and(|first| first == "*")
        && arguments[1..].iter().any(|argument| {
            argument
                .strip_prefix("deprecated")
                .is_some_and(|rest| rest.is_empty() || rest.starts_with(':'))
        })
}

/// A doc line (after the comment delimiters) that is a `@deprecated` tag.
/// Lines inside a fenced code block are example text, not tags (see
/// [`lines_outside_fences`]).
fn has_deprecated_tag(doc: &str) -> bool {
    lines_outside_fences(doc).any(|line| {
        line.strip_prefix("@deprecated")
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(char::is_whitespace))
    })
}

/// The trimmed lines of `doc` outside every CommonMark fenced code block
/// (the fence lines themselves are inside).
///
/// A fence opens on a run of three or more backticks or tildes (a backtick
/// fence's info string cannot contain a backtick) and closes only on a line
/// holding a run of the same character at least as long, followed by nothing
/// but whitespace. Any other line, including a shorter run, the other
/// character or a run followed by text, is content. An unclosed fence runs to
/// the end of `doc`. Indentation is not read: the doc cleanup has already
/// removed the comment's leading `*` and spaces.
fn lines_outside_fences(doc: &str) -> impl Iterator<Item = &str> {
    let mut open: Option<Fence> = None;
    doc.lines().map(str::trim).filter(move |line| match open {
        Some(fence) => {
            if fence.closed_by(line) {
                open = None;
            }
            false
        }
        None => {
            open = Fence::opened_by(line);
            open.is_none()
        }
    })
}

#[derive(Clone, Copy)]
struct Fence {
    marker: char,
    length: usize,
}

impl Fence {
    fn opened_by(line: &str) -> Option<Self> {
        let marker = line.chars().next().filter(|first| matches!(first, '`' | '~'))?;
        // Both markers are one byte, so the run length is a byte offset.
        let length = line.chars().take_while(|&character| character == marker).count();
        let info = &line[length..];
        (length >= 3 && !(marker == '`' && info.contains('`'))).then_some(Self { marker, length })
    }

    fn closed_by(self, line: &str) -> bool {
        let length = line.chars().take_while(|&character| character == self.marker).count();
        length >= self.length && line[length..].trim().is_empty()
    }
}

/// A Go doc paragraph (the first line, or a line after a blank one or after
/// a code block) that starts with `Deprecated:`.
///
/// `doc` is the group's text as Go reads it (`go_comment_group_text`):
/// directive lines are already gone without leaving a blank line, so a
/// directive neither starts nor ends a paragraph, and the text is
/// unindented by its common prefix (as `go/doc/comment` does), so a line
/// that is still indented belongs to a code block, never to a paragraph.
fn has_deprecated_paragraph(doc: &str) -> bool {
    let mut paragraph_start = true;
    for line in doc.lines() {
        if line.trim().is_empty() || line.starts_with([' ', '\t']) {
            paragraph_start = true;
            continue;
        }
        if paragraph_start && line.starts_with("Deprecated:") {
            return true;
        }
        paragraph_start = false;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marker_of(source: &str, name: &str) -> Option<RustTestMarker> {
        let mut parser = tree_sitter::Parser::new();
        parser.set_language(&tree_sitter_rust::LANGUAGE.into()).expect("rust grammar");
        let tree = parser.parse(source, None).expect("parse");
        let mut stack = vec![tree.root_node()];
        while let Some(node) = stack.pop() {
            if node.kind() == "function_item"
                && node.child_by_field_name("name").and_then(|n| n.utf8_text(source.as_bytes()).ok()) == Some(name)
            {
                return rust_test_marker(node, source);
            }
            let mut cursor = node.walk();
            stack.extend(node.children(&mut cursor));
        }
        panic!("no function `{name}`");
    }

    #[test]
    fn test_markers_distinguish_exact_names_from_rstest_families() {
        let cases = [
            ("#[test]\nfn f() {}\n", Some(RustTestMarker::Exact)),
            ("#[tokio::test(flavor = \"multi_thread\")]\nasync fn f() {}\n", Some(RustTestMarker::Exact)),
            ("#[r#test]\nfn f() {}\n", Some(RustTestMarker::Exact)),
            ("#[tokio /* c */ :: test]\nasync fn f() {}\n", Some(RustTestMarker::Exact)),
            ("#[rstest]\nfn f() {}\n", Some(RustTestMarker::Rstest)),
            ("#[rstest::rstest]\n#[case(1)]\nfn f(#[case] n: u8) {}\n", Some(RustTestMarker::Rstest)),
            // A family marker outranks an exact one, written or conditional.
            ("#[test]\n#[cfg_attr(test, rstest)]\nfn f() {}\n", Some(RustTestMarker::Rstest)),
            ("#[cfg_attr(unix, rstest::rstest)]\n#[test]\nfn f() {}\n", Some(RustTestMarker::Rstest)),
            ("#[cfg_attr(a, cfg_attr(b, tokio::test, ))]\nasync fn f() {}\n", Some(RustTestMarker::Exact)),
            ("#[cfg_attr(test /* why */, ignore, test)]\nfn f() {}\n", Some(RustTestMarker::Exact)),
            ("#[cfg_attr(test)]\nfn f() {}\n", None),
            ("#[cfg_attr(test, path = \"test\")]\nfn f() {}\n", None),
            ("#[cfg_attr(test, test_log::test)]\nfn f() {}\n", None),
            ("#[::tokio::test]\nasync fn f() {}\n", None),
            ("#[tokio::main]\nasync fn f() {}\n", None),
            ("#[rstest::fixture]\nfn f() {}\n", None),
            ("fn f() {}\n", None),
        ];
        for (source, expected) in cases {
            assert_eq!(marker_of(source, "f"), expected, "{source}");
        }
    }

    #[test]
    fn test_markers_need_a_module_level_free_function() {
        let source = "mod a { mod b { #[test] fn deep() {} } }\nimpl S { #[test] fn method() {} }\ntrait T { #[test] fn item() {} }\nextern \"C\" { #[test] fn foreign(); }\nfn host() { #[test] fn nested() {} mod local { #[test] fn local() {} } }\n";
        assert_eq!(marker_of(source, "deep"), Some(RustTestMarker::Exact));
        for name in ["method", "item", "nested", "local"] {
            assert_eq!(marker_of(source, name), None, "{name}");
        }
    }
}
