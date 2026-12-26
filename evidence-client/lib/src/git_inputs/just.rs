//! Which Just recipes a gate executes.
//!
//! [`JustGraph`] and [`resolve`] interpret Just files the way `just` does and
//! are not used by the gate-input identity yet. The identity still uses the
//! matcher below: a port of the retired Python planner's
//! `affected_scope.py::{parse_just_recipes, just_recipe_closure}`.
//!
//! The Python is regular-expression based; this is a hand-written matcher for
//! the same three patterns (`JUST_HEADER`, the header-dependency pattern, and
//! `JUST_CALL`), with Python's `str` semantics for `strip`, `splitlines`, and
//! `\s`. Python's `\w` is approximated by [`char::is_alphanumeric`] plus `_`,
//! which agrees on ASCII; Just itself only accepts ASCII recipe names.

mod closure;
mod graph;
mod lexer;
mod model;
mod parse;
mod shell;

use std::collections::{BTreeMap, BTreeSet};

pub use closure::{Closure, resolve};
pub use graph::{JustGraph, Module};
pub use model::{
    Alias, Assignment, Attribute, Dependency, Fragment, Function, Inclusion, Item, Line, Parameter, ParameterKind,
    Problem, Recipe, References, Setting, Unexport,
};
pub use parse::parse;

/// One recipe: its attribute, header, and body lines (stripped, comments and
/// blank lines dropped), the recipe names in its header dependencies, and
/// those it invokes as `just <name>` at command position.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JustRecipe {
    pub lines: Vec<String>,
    pub deps: Vec<String>,
    pub calls: Vec<String>,
}

/// Split a justfile into recipes and the remaining non-comment lines
/// (settings, imports, assignments), in order. A recipe defined twice keeps
/// its last definition.
pub fn parse_just_recipes(text: &str) -> (BTreeMap<String, JustRecipe>, Vec<String>) {
    let mut recipes: BTreeMap<String, JustRecipe> = BTreeMap::new();
    let mut other = Vec::new();
    let mut pending_attributes: Vec<String> = Vec::new();
    let mut current: Option<String> = None;

    for raw in py_splitlines(text) {
        let stripped = py_strip(raw);
        if stripped.is_empty() || stripped.starts_with('#') {
            continue;
        }
        if raw.starts_with([' ', '\t']) {
            match current.as_ref().and_then(|name| recipes.get_mut(name)) {
                Some(recipe) => {
                    recipe.lines.push(stripped.to_owned());
                    recipe.calls.extend(just_calls(stripped));
                }
                None => other.push(stripped.to_owned()),
            }
            continue;
        }

        current = None;
        if stripped.starts_with('[') {
            pending_attributes.push(stripped.to_owned());
            continue;
        }
        let Some((name, deps)) = match_header(stripped.trim_start_matches('@')) else {
            other.append(&mut pending_attributes);
            other.push(stripped.to_owned());
            continue;
        };
        let mut lines = std::mem::take(&mut pending_attributes);
        lines.push(stripped.to_owned());
        recipes.insert(
            name.to_owned(),
            JustRecipe { lines, deps: header_deps(deps), calls: Vec::new() },
        );
        current = Some(name.to_owned());
    }

    other.append(&mut pending_attributes);
    (recipes, other)
}

/// Every recipe name reachable from `entries` through dependencies and calls,
/// entries included even when no recipe defines them.
pub fn just_recipe_closure(
    recipes: &BTreeMap<String, JustRecipe>,
    entries: &[String],
) -> BTreeSet<String> {
    let mut reachable = BTreeSet::new();
    let mut queue: Vec<String> = entries.to_vec();
    while let Some(name) = queue.pop() {
        if !reachable.insert(name.clone()) {
            continue;
        }
        if let Some(recipe) = recipes.get(&name) {
            queue.extend(recipe.deps.iter().cloned());
            queue.extend(recipe.calls.iter().cloned());
        }
    }
    reachable
}

/// Python's `str.isspace`: Unicode `White_Space` plus the four information
/// separators U+001C..U+001F.
pub(crate) fn py_isspace(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

pub(crate) fn py_strip(text: &str) -> &str {
    text.trim_matches(py_isspace)
}

/// Python's `str.splitlines()` (no line ends kept).
pub(crate) fn py_splitlines(text: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        let breaks = matches!(
            c,
            '\n' | '\r' | '\u{0b}' | '\u{0c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}' | '\u{2029}'
        );
        if !breaks {
            continue;
        }
        lines.push(&text[start..index]);
        start = index + c.len_utf8();
        if c == '\r' && chars.peek().map(|&(_, next)| next) == Some('\n') {
            chars.next();
            start += 1;
        }
    }
    if start < text.len() {
        lines.push(&text[start..]);
    }
    lines
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_name_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

/// The length in bytes of `[A-Za-z_][\w-]*` at the start of `text`.
fn name_len(text: &str) -> Option<usize> {
    let mut chars = text.char_indices();
    let (_, first) = chars.next()?;
    if !is_name_start(first) {
        return None;
    }
    Some(chars.find(|&(_, c)| !(is_word(c) || c == '-')).map_or(text.len(), |(index, _)| index))
}

/// `JUST_HEADER`, `^(?P<name>[A-Za-z_][\w-]*)(?:\s+[^:]*?)?\s*:(?!=)(?P<deps>.*)$`:
/// the name, then either `:` directly or whitespace and anything up to the
/// first `:`, which must not start `:=`.
fn match_header(line: &str) -> Option<(&str, &str)> {
    let end = name_len(line)?;
    let rest = &line[end..];
    let colon = if rest.starts_with(':') {
        0
    } else if rest.starts_with(py_isspace) {
        rest.find(':')?
    } else {
        return None;
    };
    let deps = &rest[colon + 1..];
    (!deps.starts_with('=')).then_some((&line[..end], deps))
}

/// The header-dependency pattern, `(?:^|[\s(])([A-Za-z_][\w-]*)`, applied
/// with `finditer`.
fn header_deps(deps: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < deps.len() {
        let at = &deps[index..];
        if index == 0
            && let Some(len) = name_len(at)
        {
            found.push(at[..len].to_owned());
            index = len;
            continue;
        }
        let c = at.chars().next().unwrap_or_default();
        let after = &at[c.len_utf8()..];
        if (py_isspace(c) || c == '(')
            && let Some(len) = name_len(after)
        {
            found.push(after[..len].to_owned());
            index += c.len_utf8() + len;
            continue;
        }
        index += c.len_utf8();
    }
    found
}

/// `JUST_CALL` applied with `finditer`: `just <name>` after the start of the
/// line, a shell operator, a backtick, `(`, `!`, `--`, or one of the keywords
/// `if`, `then`, `else`, `do`, with optional whitespace and `@`/`-` before
/// `just`.
fn just_calls(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut index = 0;
    while index <= line.len() {
        if let Some((end, name)) = call_at(line, index) {
            found.push(name);
            index = end;
            continue;
        }
        match line[index..].chars().next() {
            Some(c) => index += c.len_utf8(),
            None => break,
        }
    }
    found
}

fn call_at(line: &str, index: usize) -> Option<(usize, String)> {
    let at = &line[index..];
    let before = line[..index].chars().next_back();
    let keyword = |word: &str| {
        let boundary_before = before.is_none_or(|c| !is_word(c));
        let boundary_after = at.get(word.len()..).and_then(|rest| rest.chars().next()).is_none_or(|c| !is_word(c));
        (boundary_before && at.starts_with(word) && boundary_after).then_some(word.len())
    };
    let literal = |token: &str| at.starts_with(token).then_some(token.len());
    // The alternation, in the pattern's order; the first one whose remainder
    // also matches wins.
    let prefixes = [
        (index == 0).then_some(0),
        literal("&&"),
        literal("||"),
        literal(";"),
        literal("|"),
        literal("("),
        literal("`"),
        keyword("if"),
        keyword("then"),
        keyword("else"),
        keyword("do"),
        literal("!"),
        literal("--"),
    ];
    prefixes.into_iter().flatten().find_map(|prefix| call_rest(line, index + prefix))
}

/// `\s*[@-]*just\s+(?P<name>[A-Za-z_][\w-]*)` at `index`.
fn call_rest(line: &str, index: usize) -> Option<(usize, String)> {
    let rest = line[index..].trim_start_matches(py_isspace).trim_start_matches(['@', '-']);
    let rest = rest.strip_prefix("just")?;
    let name_at = rest.trim_start_matches(py_isspace);
    if name_at.len() == rest.len() {
        return None;
    }
    let len = name_len(name_at)?;
    let end = line.len() - name_at.len() + len;
    Some((end, name_at[..len].to_owned()))
}
