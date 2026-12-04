//! Written names in Rust macro arguments. The tokens are available before
//! expansion, including contextual identifiers and comment trivia.

use std::{collections::HashMap, ops::Range};

use tree_sitter::Node;

use crate::file::extract::{find_ancestor_by_kinds, next_syntax_sibling, prev_syntax_sibling};
use crate::file::parents::IndexedParent as _;

fn contextual_identifier(node: Node<'_>) -> bool {
    matches!(node.kind(), "default" | "union" | "gen")
}

fn path_segment(node: Node<'_>) -> bool {
    contextual_identifier(node) || matches!(node.kind(), "identifier" | "crate" | "self" | "super")
}

fn in_arguments(node: Node<'_>) -> bool {
    let Some(mut tree) = node.indexed_parent().filter(|parent| parent.kind() == "token_tree") else {
        return false;
    };
    while let Some(parent) = tree.indexed_parent() {
        if parent.kind() != "token_tree" {
            return parent.kind() == "macro_invocation";
        }
        tree = parent;
    }
    false
}

/// A contextual token can also introduce syntax, such as `union U {…}`
/// or `gen {…}`. A separator, operand boundary, or call delimiter supplies
/// evidence of an identifier use.
pub(crate) fn contextual_reference(node: Node<'_>, source: &str) -> bool {
    if !contextual_identifier(node) || !in_arguments(node)
        || find_ancestor_by_kinds(node, &["attribute_item", "inner_attribute_item"]).is_some()
    {
        return false;
    }
    match prev_syntax_sibling(node).map(|token| token.kind()) {
        Some("::" | ".") => return true,
        Some("$" | "'") => return false,
        _ => {}
    }
    next_syntax_sibling(node).is_some_and(|next| match next.kind() {
        "token_tree" => node.kind() != "gen" || source.as_bytes().get(next.start_byte()) != Some(&b'{'),
        "as" | "if" => true,
        kind => kind.bytes().all(|byte| byte.is_ascii_punctuation()),
    })
}

pub(crate) fn is_qualified(node: Node<'_>) -> bool {
    in_arguments(node)
        && prev_syntax_sibling(node).is_some_and(|previous| matches!(previous.kind(), "::" | "."))
}

/// Delimiter regions that can change a binding before macro expansion.
/// Both reference passes collect these during their existing tree walk.
#[derive(Debug, Clone, Default)]
pub(crate) struct ArgumentScopes {
    scopes: HashMap<usize, ArgumentScope>,
    pattern_aliases: HashMap<String, Vec<Range<usize>>>,
}

#[derive(Debug, Clone, Default)]
struct ArgumentScope {
    values_from: Option<usize>,
    argument_tail: Option<usize>,
    types: bool,
    macros: bool,
    module: bool,
    receiver: bool,
    template: bool,
}

impl ArgumentScopes {
    pub(crate) fn record_alias(&mut self, clause: Node<'_>, source: &str) {
        let Some(path) = clause.child_by_field_name("path") else { return };
        let name = path.child_by_field_name("name").unwrap_or(path);
        if !matches!(name.utf8_text(source.as_bytes()), Ok("matches" | "r#matches")) {
            return;
        }
        let Some(alias) = clause.child_by_field_name("alias").and_then(|alias| alias.utf8_text(source.as_bytes()).ok())
        else { return };
        let Some(scope) = find_ancestor_by_kinds(clause, &["block", "declaration_list", "source_file"]) else { return };
        self.pattern_aliases.entry(alias.strip_prefix("r#").unwrap_or(alias).to_owned()).or_default().push(scope.byte_range());
    }

    pub(crate) fn record(&mut self, tree: Node<'_>, source: &str) {
        let mut cursor = tree.walk();
        let mut previous = None;
        let mut argument = tree.start_byte();
        let mut scope = ArgumentScope::default();
        let mut item = None;
        for token in tree.children(&mut cursor).filter(|token| !token.is_extra()) {
            match token.kind() {
                "let" | "for" | "match" | "static" => {
                    scope.values_from = Some(tree.start_byte());
                }
                "enum" | "struct" | "type" => {
                    scope.types = true;
                    scope.values_from = Some(tree.start_byte());
                }
                "const" | "union" if next_syntax_sibling(token).is_some_and(path_segment) => {
                    scope.values_from = Some(tree.start_byte());
                    scope.types |= token.kind() == "union";
                }
                "use" => {
                    scope.values_from = Some(tree.start_byte());
                    scope.types = true;
                    scope.macros = true;
                }
                "identifier" => {
                    let declared = match token.utf8_text(source.as_bytes()) {
                        Ok("extern") if next_syntax_sibling(token).is_some_and(|next| next.kind() == "crate") => {
                            scope.types = true;
                            true
                        }
                        Ok("macro_rules") if next_syntax_sibling(token).is_some_and(|next| {
                            next.kind() == "!" && next_syntax_sibling(next).is_some_and(path_segment)
                        }) => {
                            item = Some("macro_rules");
                            true
                        }
                        _ => false,
                    };
                    if declared {
                        scope.values_from = Some(tree.start_byte());
                        scope.macros = true;
                    }
                }
                "mod" | "trait" | "impl" | "fn"
                    if token.kind() != "fn" || next_syntax_sibling(token).is_some_and(path_segment) =>
                {
                    scope.values_from = Some(tree.start_byte());
                    scope.types = true;
                    item = Some(token.kind());
                }
                "token_tree" if source.as_bytes().get(token.start_byte()) == Some(&b'{') => {
                    if let Some(kind) = item.take() {
                        let body = self.scopes.entry(token.id()).or_default();
                        body.module = kind == "mod";
                        body.template = kind == "macro_rules";
                        body.receiver = !body.module && !body.template;
                    }
                }
                ";" => item = None,
                "," => {
                    argument = token.end_byte();
                    scope.argument_tail.get_or_insert(argument);
                }
                "if" | "=>" if previous.is_some_and(|before: Node<'_>| {
                    path_segment(before) || before.kind() == "token_tree"
                }) => {
                    // A pattern and its guard can be separate tokens in
                    // the same macro argument.
                    scope.values_from.get_or_insert(argument);
                }
                "|" if previous.is_some_and(|before| {
                    matches!(before.kind(), "(" | "[" | "{" | "," | "=" | ";" | "=>" | "return")
                        || before.utf8_text(source.as_bytes()).is_ok_and(|text| matches!(text, "move" | "async"))
                }) => {
                    scope.values_from.get_or_insert(argument);
                }
                _ => {}
            }
            previous = Some(token);
        }
        if scope.argument_tail.is_some() && macro_name(tree).is_none() {
            scope.argument_tail = None;
        }
        if scope.values_from.is_some() || scope.argument_tail.is_some() {
            let body = self.scopes.entry(tree.id()).or_default();
            scope.module = body.module;
            scope.receiver = body.receiver;
            scope.template = body.template;
            *body = scope;
        }
    }

    /// Token trees do not distinguish a binding from a use. If an argument
    /// can bind a name, the surrounding syntax cannot prove that name's
    /// target there. Explicit roots only depend on their own context.
    pub(crate) fn possibly_shadowed(&self, node: Node<'_>, source: &str) -> bool {
        if self.scopes.is_empty() || !in_arguments(node) {
            return false;
        }
        let Ok(start) = path_start(node, |_| {}) else { return false };
        let head = start.unwrap_or(node);
        let written = head.utf8_text(source.as_bytes()).unwrap_or_default();
        let anchored = matches!(written, "crate" | "::");
        let self_member = prev_syntax_sibling(head).is_some_and(|dot| {
            dot.kind() == "." && prev_syntax_sibling(dot).is_some_and(|receiver| receiver.kind() == "self")
        });
        let next = next_syntax_sibling(node).map(|token| token.kind());
        let qualified = start.is_some() || next == Some("::");
        let mut parent = node.indexed_parent();
        while let Some(tree) = parent.filter(|tree| tree.kind() == "token_tree") {
            if self.scopes.get(&tree.id()).is_some_and(|scope| {
                if scope.template {
                    true
                } else if anchored {
                    false
                } else if self_member || written == "Self" {
                    scope.module || scope.receiver
                } else if matches!(written, "self" | "super") {
                    scope.module
                } else if next == Some("!") {
                    scope.module || scope.macros
                } else if qualified {
                    scope.module || scope.types
                } else {
                    scope.module || scope.types || scope.values_from.is_some_and(|from| from <= node.start_byte())
                        || scope.argument_tail.is_some_and(|from| from <= node.start_byte() && self.invokes_matches(tree, source))
                }
            }) {
                return true;
            }
            parent = tree.indexed_parent();
        }
        false
    }

    /// `matches!` accepts a pattern after its first comma, even with no
    /// guard. An authored rename in an enclosing scope can name it too.
    fn invokes_matches(&self, tree: Node<'_>, source: &str) -> bool {
        let Some(name) = macro_name(tree).and_then(|name| name.utf8_text(source.as_bytes()).ok()) else { return false };
        let key = name.strip_prefix("r#").unwrap_or(name);
        key == "matches" || self.pattern_aliases.get(key).is_some_and(|scopes| {
            scopes.iter().any(|scope| scope.contains(&tree.start_byte()))
        })
    }
}

fn macro_name(tree: Node<'_>) -> Option<Node<'_>> {
    let parent = tree.indexed_parent()?;
    if parent.kind() == "macro_invocation" {
        parent.child_by_field_name("macro").map(|path| path.child_by_field_name("name").unwrap_or(path))
    } else {
        prev_syntax_sibling(tree).filter(|token| token.kind() == "!").and_then(prev_syntax_sibling)
    }
}

/// Visit preceding path segments from right to left and return the first
/// written token. A leading `::` is that token for an absolute path. A
/// preceding expression, such as a turbofish, leaves the form unsupported.
pub(crate) fn path_start(
    node: Node<'_>,
    mut qualifier: impl FnMut(Node<'_>),
) -> Result<Option<Node<'_>>, ()> {
    let mut start = node;
    while let Some(separator) = prev_syntax_sibling(start).filter(|token| token.kind() == "::") {
        match prev_syntax_sibling(separator) {
            Some(segment) if path_segment(segment) => {
                qualifier(segment);
                start = segment;
            }
            None => return Ok(Some(separator)),
            Some(token) if matches!(token.kind(),
                "," | "(" | "[" | "{" | ";" | ":" | "=" | "=>" | "->"
                | "&&" | "||" | "&" | "|" | "^" | "!" | "+" | "-" | "*" | "/" | "%"
                | "==" | "!=" | "<" | "<=" | ">=" | ".." | "..=" | "return" | "break" | "yield" | "if" | "while" | "in"
            ) => {
                return Ok(Some(separator));
            }
            Some(_) => return Err(()),
        }
    }
    Ok((start != node).then_some(start))
}

fn written_start(node: Node<'_>) -> Option<Node<'_>> {
    if !is_qualified(node) {
        return None;
    }
    path_start(node, |_| {}).ok()?
}

pub(crate) fn written_path<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    let start = written_start(node)?;
    source.get(start.start_byte()..node.end_byte())
}

pub(crate) fn written_qualifier<'s>(node: Node<'_>, source: &'s str) -> Option<&'s str> {
    let start = written_start(node)?;
    let separator = prev_syntax_sibling(node)?;
    source.get(start.start_byte()..separator.start_byte()).map(str::trim_end)
}
