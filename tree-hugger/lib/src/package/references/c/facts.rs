//! Package-only syntax facts of one C or C++ file, read once from a parse
//! with the file's own grammar (a `.h` header is always C).
//!
//! Nothing here is persisted: the facts are derived per run from the
//! [`SourceFile`](crate::file::source_file::SourceFile) bytes.

use std::collections::{HashMap, HashSet};

use tree_sitter::{Node, Parser, Tree};

use crate::file::extract::classify::text_span_for_node;
use crate::shared::{ProgrammingLanguage, TextSpan};

/// How an `#include` names its header.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum IncludeForm {
    /// `#include "a/b.h"`.
    Quoted(String),
    /// `#include <a/b.h>`.
    Angle(String),
    /// `#include MACRO`: the header is computed by the preprocessor.
    Computed,
}

#[derive(Debug, Clone)]
pub(crate) struct Include {
    pub form: IncludeForm,
    pub span: TextSpan,
    /// Inside a preprocessor conditional other than the file's include guard.
    pub conditional: bool,
}

/// A receiver or field type as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WrittenType {
    /// `struct S`, `union S`, `class S` (C++ only), with pointer depth.
    Tag { name: String, pointers: u8 },
    /// A type name or path (`T`, `ns::T`): a C typedef, a C++ class.
    Named { path: Vec<String>, global: bool, pointers: u8 },
    /// Anything else (a primitive, an array or function declarator, a
    /// template type, `auto`).
    Other,
}

impl WrittenType {
    pub fn pointers(&self) -> Option<u8> {
        match self {
            Self::Tag { pointers, .. } | Self::Named { pointers, .. } => Some(*pointers),
            Self::Other => None,
        }
    }

    pub fn deref(self) -> Self {
        match self {
            Self::Tag { name, pointers } if pointers > 0 => Self::Tag { name, pointers: pointers - 1 },
            Self::Named { path, global, pointers } if pointers > 0 => Self::Named { path, global, pointers: pointers - 1 },
            _ => Self::Other,
        }
    }
}

type Range = (usize, usize);

#[derive(Debug, Default)]
pub(crate) struct Facts {
    pub includes: Vec<Include>,
    /// Preprocessor conditional regions, the include guard excluded.
    pub conditional: Vec<Range>,
    /// `extern` declarations without an initializer.
    pub extern_only: Vec<Range>,
    /// `template` declarations (C++).
    pub templates: Vec<Range>,
    /// The written type of each declarator (variable, parameter, field),
    /// by its name token's start byte.
    pub types: HashMap<usize, WrittenType>,
    /// The parameter types of each function declarator, by its name token's
    /// start byte; parameter names are left out.
    pub signatures: HashMap<usize, String>,
    /// Class and struct names (by name start byte) written with a base
    /// clause.
    pub bases: HashSet<usize>,
    /// Function-like macros this file defines.
    pub fn_macros: HashSet<String>,
    /// A macro body uses token pasting (`##`).
    pub pasting: bool,
    /// Names this file `#undef`s.
    pub undefs: HashSet<String>,
    /// `namespace a = b;` names (C++).
    pub namespace_aliases: HashSet<String>,
    pub has_error: bool,
}

impl Facts {
    pub fn in_conditional(&self, at: usize) -> bool {
        inside(&self.conditional, at)
    }

    pub fn is_extern_only(&self, at: usize) -> bool {
        inside(&self.extern_only, at)
    }

    pub fn in_template(&self, at: usize) -> bool {
        inside(&self.templates, at)
    }
}

fn inside(ranges: &[Range], at: usize) -> bool {
    ranges.iter().any(|(start, end)| *start <= at && at < *end)
}

pub(crate) fn parse(language: ProgrammingLanguage, source: &str) -> Option<Tree> {
    let mut parser = Parser::new();
    parser.set_language(&language.tree_sitter_language().ok()?).ok()?;
    parser.parse(source, None)
}

pub(crate) fn text<'s>(node: Node<'_>, source: &'s str) -> &'s str {
    node.utf8_text(source.as_bytes()).unwrap_or_default()
}

/// Text with all whitespace removed (`a :: b` is `a::b`).
pub(crate) fn compact(node: Node<'_>, source: &str) -> String {
    text(node, source).split_whitespace().collect()
}

pub(crate) fn read(tree: &Tree, source: &str) -> Facts {
    let root = tree.root_node();
    let mut facts = Facts { has_error: root.has_error(), ..Facts::default() };
    let guard = include_guard(root, source);
    walk(root, source, guard, &mut facts);
    facts
}

/// The `#ifndef X` / `#define X` node wrapping the whole file, if any.
fn include_guard(root: Node<'_>, source: &str) -> Option<usize> {
    let mut cursor = root.walk();
    let items: Vec<Node<'_>> = root.named_children(&mut cursor).filter(|child| child.kind() != "comment").collect();
    let [only] = items.as_slice() else { return None };
    if only.kind() != "preproc_ifdef" || only.child_by_field_name("alternative").is_some() {
        return None;
    }
    let keyword = only.child(0).map(|token| text(token, source).trim().to_string())?;
    if keyword != "#ifndef" {
        return None;
    }
    let name = text(only.child_by_field_name("name")?, source);
    let mut cursor = only.walk();
    let define = only.named_children(&mut cursor).filter(|child| child.kind() != "comment").nth(1)?;
    let defines = define.kind() == "preproc_def"
        && define.child_by_field_name("value").is_none()
        && define.child_by_field_name("name").is_some_and(|defined| text(defined, source) == name);
    defines.then_some(only.id())
}

fn walk(node: Node<'_>, source: &str, guard: Option<usize>, facts: &mut Facts) {
    let range = (node.start_byte(), node.end_byte());
    match node.kind() {
        "preproc_if" | "preproc_ifdef" | "preproc_elif" | "preproc_elifdef" | "preproc_else" => {
            if Some(node.id()) != guard {
                facts.conditional.push(range);
            }
        }
        "preproc_include" => {
            let form = match node.child_by_field_name("path") {
                Some(path) if path.kind() == "string_literal" => {
                    IncludeForm::Quoted(text(path, source).trim_matches('"').to_string())
                }
                Some(path) if path.kind() == "system_lib_string" => {
                    IncludeForm::Angle(text(path, source).trim_start_matches('<').trim_end_matches('>').to_string())
                }
                _ => IncludeForm::Computed,
            };
            let conditional = facts.in_conditional(node.start_byte());
            facts.includes.push(Include { form, span: text_span_for_node(node), conditional });
        }
        "preproc_function_def" | "preproc_def" => {
            if node.kind() == "preproc_function_def"
                && let Some(name) = node.child_by_field_name("name")
            {
                facts.fn_macros.insert(text(name, source).to_string());
            }
            if node.child_by_field_name("value").is_some_and(|value| text(value, source).contains("##")) {
                facts.pasting = true;
            }
        }
        "preproc_call" => {
            let directive = node.child_by_field_name("directive").map(|directive| text(directive, source).trim());
            if directive == Some("#undef")
                && let Some(argument) = node.child_by_field_name("argument")
            {
                facts.undefs.insert(text(argument, source).trim().to_string());
            }
        }
        "template_declaration" => facts.templates.push(range),
        "namespace_alias_definition" => {
            if let Some(name) = node.child_by_field_name("name") {
                facts.namespace_aliases.insert(text(name, source).to_string());
            }
        }
        "class_specifier" | "struct_specifier" | "union_specifier" => {
            let mut cursor = node.walk();
            let based = node.children(&mut cursor).any(|child| child.kind() == "base_class_clause");
            if based && let Some(name) = node.child_by_field_name("name") {
                facts.bases.insert(name.start_byte());
            }
        }
        "declaration" | "field_declaration" | "parameter_declaration" | "optional_parameter_declaration" => {
            if node.kind() == "declaration" && is_extern_only(node, source) {
                facts.extern_only.push(range);
            }
            for (name, written) in declared(node, source) {
                facts.types.insert(name.start_byte(), written);
            }
        }
        "function_declarator" => {
            if let Some(name) = node.child_by_field_name("declarator").map(name_leaf) {
                facts.signatures.insert(name.start_byte(), signature(node, source));
            }
        }
        _ => {}
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        walk(child, source, guard, facts);
    }
}

fn is_extern_only(node: Node<'_>, source: &str) -> bool {
    let mut cursor = node.walk();
    let children: Vec<Node<'_>> = node.children(&mut cursor).collect();
    children.iter().any(|child| child.kind() == "storage_class_specifier" && text(*child, source) == "extern")
        && !children.iter().any(|child| child.kind() == "init_declarator")
}

/// The innermost name token of a declarator-like node.
fn name_leaf(node: Node<'_>) -> Node<'_> {
    let mut current = node;
    loop {
        let next = current
            .child_by_field_name("declarator")
            .or_else(|| current.child_by_field_name("name"))
            .or_else(|| match current.kind() {
                "reference_declarator" | "parenthesized_declarator" | "attributed_declarator" => current.named_child(0),
                _ => None,
            });
        match next {
            Some(next) => current = next,
            None => return current,
        }
    }
}

/// Parameter types without their names: `(int,char*)`.
fn signature(declarator: Node<'_>, source: &str) -> String {
    let Some(parameters) = declarator.child_by_field_name("parameters") else { return String::new() };
    let mut out = Vec::new();
    let mut cursor = parameters.walk();
    for parameter in parameters.named_children(&mut cursor) {
        let mut tokens = String::new();
        let name = parameter.child_by_field_name("declarator").map(|declarator| name_leaf(declarator).id());
        leaves(parameter, &mut |leaf| {
            if Some(leaf.id()) != name && parameter.child_by_field_name("default_value").is_none_or(|value| !contains(value, leaf)) {
                tokens.push_str(text(leaf, source));
            }
        });
        out.push(tokens);
    }
    format!("({})", out.join(","))
}

fn contains(outer: Node<'_>, inner: Node<'_>) -> bool {
    outer.start_byte() <= inner.start_byte() && inner.end_byte() <= outer.end_byte()
}

fn leaves<'t>(node: Node<'t>, visit: &mut impl FnMut(Node<'t>)) {
    if node.child_count() == 0 {
        visit(node);
        return;
    }
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        leaves(child, visit);
    }
}

/// The names a declaration, parameter or field declares, each with its
/// written type.
pub(crate) fn declared<'t>(node: Node<'t>, source: &str) -> Vec<(Node<'t>, WrittenType)> {
    let base = node.child_by_field_name("type");
    let mut out = Vec::new();
    let mut cursor = node.walk();
    for declarator in node.children_by_field_name("declarator", &mut cursor) {
        let mut names = Vec::new();
        declarator_names(declarator, 0, false, &mut names);
        for (name, pointers, special) in names {
            let written = match (base, special) {
                (Some(base), false) => written_type(base, pointers, source),
                _ => WrittenType::Other,
            };
            out.push((name, written));
        }
    }
    out
}

/// The name tokens of a declarator with their pointer depth; `special` marks
/// an array or function declarator.
pub(crate) fn declarator_names<'t>(node: Node<'t>, pointers: u8, special: bool, out: &mut Vec<(Node<'t>, u8, bool)>) {
    match node.kind() {
        "identifier" | "field_identifier" | "type_identifier" => out.push((node, pointers, special)),
        "pointer_declarator" => {
            if let Some(inner) = node.child_by_field_name("declarator") {
                declarator_names(inner, pointers.saturating_add(1), special, out);
            }
        }
        "init_declarator" => {
            if let Some(inner) = node.child_by_field_name("declarator") {
                declarator_names(inner, pointers, special, out);
            }
        }
        "array_declarator" | "function_declarator" => {
            if let Some(inner) = node.child_by_field_name("declarator") {
                declarator_names(inner, pointers, true, out);
            }
        }
        "reference_declarator" | "parenthesized_declarator" | "attributed_declarator" => {
            if let Some(inner) = node.named_child(0) {
                declarator_names(inner, pointers, special, out);
            }
        }
        _ => {}
    }
}

fn written_type(node: Node<'_>, pointers: u8, source: &str) -> WrittenType {
    match node.kind() {
        "struct_specifier" | "union_specifier" | "class_specifier" => match node.child_by_field_name("name") {
            Some(name) if name.kind() == "type_identifier" => WrittenType::Tag { name: text(name, source).to_string(), pointers },
            Some(name) if name.kind() == "qualified_identifier" => qualified_type(name, pointers, source),
            _ => WrittenType::Other,
        },
        "type_identifier" => WrittenType::Named { path: vec![text(node, source).to_string()], global: false, pointers },
        "qualified_identifier" => qualified_type(node, pointers, source),
        _ => WrittenType::Other,
    }
}

fn qualified_type(node: Node<'_>, pointers: u8, source: &str) -> WrittenType {
    let written = compact(node, source);
    if written.contains('<') {
        return WrittenType::Other;
    }
    let global = written.starts_with("::");
    let path: Vec<String> = written.trim_start_matches("::").split("::").map(str::to_string).collect();
    WrittenType::Named { path, global, pointers }
}
