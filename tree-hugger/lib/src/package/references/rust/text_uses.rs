//! Names of code that a source writes where the reference search reads none:
//! in the arguments of an attribute (`#[serde(default = "helper")]`,
//! `#[case(helper(1))]`) and in a format string (`"{LIMIT}"`).
//!
//! They are matched by name alone and never bound to a declaration, so a
//! match says that a search may be incomplete, not that a use exists. An
//! attribute macro this module does not know is read in full. See "Deciding
//! whether to trust a test list" in `tree-hugger/docs/blast-radius.md`.

use std::collections::{BTreeSet, HashMap};

use tree_sitter::Node;

use super::RustResolver;
use super::facts::{UseKind, is_identifier, name_key, path_segments, text};
use super::listing::{BUILT_IN, TOOLS};
use crate::file::extract::attributes::{first_named_non_comment, rust_attribute_node, rust_attribute_path_tokens, rust_cfg_attr_payload};
use crate::package::references::ReferenceSeed;
use crate::package::references::resolver::TextUseSite;
use crate::shared::SymbolKindV2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    /// The last segment of a path.
    Name,
    /// An earlier segment, which can name only a type or a module.
    Qualifier,
    /// The last segment of the value of a `with` key. It may be a module or
    /// type whose functions the macro calls (`#[serde(with = "codec")]`).
    With,
    /// Captured by a format string, which reaches only a constant or a
    /// static outside the function.
    Capture,
}

/// One name written in an attribute or a format string.
#[derive(Debug, Clone)]
pub(super) struct TextUse {
    pub name: String,
    pub form: Form,
    /// 1-based; a string's first line.
    pub line: u32,
}

/// Attributes beside [`BUILT_IN`] whose arguments name no code.
const WITHOUT_CODE: &[&str] = &[
    "cfg", "crate_name", "crate_type", "default", "derive", "feature", "file_parallel", "file_serial", "global_allocator", "ignore",
    "link", "link_name", "macro_export", "macro_use", "no_main", "no_std", "non_exhaustive", "parallel", "path", "proc_macro",
    "proc_macro_attribute", "proc_macro_derive", "recursion_limit", "repr", "serial", "test", "type_length_limit",
];

/// Keys whose string is text in every attribute macro.
const TEXT_KEYS: &[&str] = &["rename", "rename_all", "rename_all_fields"];

const SERDE_TEXT_KEYS: &[&str] = &["alias", "content", "description", "expecting", "tag", "title"];

const CLAP_TEXT_KEYS: &[&str] = &[
    "about", "after_help", "after_long_help", "alias", "aliases", "author", "before_help", "before_long_help", "bin_name",
    "conflicts_with", "conflicts_with_all", "default_missing_value", "default_value", "display_name", "env", "group", "groups",
    "help", "help_heading", "help_template", "id", "long", "long_about", "long_help", "long_version", "name",
    "next_help_heading", "override_help", "override_usage", "overrides_with", "overrides_with_all", "requires", "requires_all",
    "required_unless_present", "required_unless_present_all", "required_unless_present_any", "short", "subcommand_help_heading",
    "subcommand_value_name", "value_name", "value_names", "version", "visible_alias", "visible_aliases",
];

const STRUM_TEXT_KEYS: &[&str] =
    &["detailed_message", "message", "prefix", "props", "serialize", "serialize_all", "suffix", "to_string"];

const INSTRUMENT_TEXT_KEYS: &[&str] = &["level", "name", "parent", "target"];

/// How one attribute's arguments are read.
#[derive(Clone, Copy)]
struct Reading {
    text_keys: &'static [&'static str],
    /// A bare word at the top level is an option of the macro (`long`).
    options: bool,
}

impl Reading {
    /// `None` for an attribute whose arguments name no code.
    fn of(path: &[&str]) -> Option<Self> {
        let known = |text_keys| Some(Self { text_keys, options: true });
        match path {
            // `#[case::test(…)]` is a described case, whatever its description.
            ["case", ..] => Some(Self { text_keys: &[], options: false }),
            [name] if BUILT_IN.contains(name) || WITHOUT_CODE.contains(name) => None,
            ["serial_test", ..] | ["tokio" | "async_std" | "test_log", "::", "test"] | ["tokio", "::", "main"] => None,
            [tool, "::", ..] if TOOLS.contains(tool) => None,
            ["serde" | "schemars"] => known(SERDE_TEXT_KEYS),
            ["arg" | "clap" | "command" | "group" | "structopt" | "value"] => known(CLAP_TEXT_KEYS),
            ["strum"] => known(STRUM_TEXT_KEYS),
            ["instrument"] | ["tracing", "::", "instrument"] => known(INSTRUMENT_TEXT_KEYS),
            _ => Some(Self { text_keys: &[], options: false }),
        }
    }

    fn is_text(self, key: &str) -> bool {
        TEXT_KEYS.contains(&key) || self.text_keys.contains(&key)
    }

    fn nested(self) -> Self {
        Self { options: false, ..self }
    }
}

/// Collects the [`TextUse`]s of one source as its nodes are visited.
struct Reader<'s, 'o> {
    source: &'s str,
    /// Whether the identifiers are occurrences already, as in the arguments
    /// of a macro call, which leaves the strings to read.
    strings_only: bool,
    out: &'o mut Vec<TextUse>,
}

/// Records what `node` alone writes; its descendants are visited on their own.
pub(super) fn record(node: Node<'_>, source: &str, out: &mut Vec<TextUse>) {
    match node.kind() {
        "attribute_item" | "inner_attribute_item" => {
            let Some(attribute) = rust_attribute_node(node) else { return };
            let Some(path) = first_named_non_comment(attribute) else { return };
            let mut rest = Vec::new();
            let mut cursor = attribute.walk();
            for child in attribute.children(&mut cursor).filter(|child| child.start_byte() >= path.end_byte()) {
                flatten(child, &mut rest);
            }
            Reader { source, strings_only: false, out }.attribute(&[path], &rest);
        }
        "token_tree" => {
            let tokens = children(node);
            for (at, &token) in tokens.iter().enumerate() {
                if is_string(token) {
                    let line = line(token);
                    captures(text(token, source), &mut |name| {
                        out.push(TextUse { name: name_key(name).into_owned(), form: Form::Capture, line });
                    });
                }
                let after = &tokens[at + 1..];
                let after = if after.first().is_some_and(|next| next.kind() == "!") { &after[1..] } else { after };
                if token.kind() == "#"
                    && let Some(written) = after.first().filter(|next| next.kind() == "token_tree")
                    && text(*written, source).starts_with('[')
                {
                    Reader { source, strings_only: true, out }.attribute_tokens(&contents(*written));
                }
            }
        }
        _ => {}
    }
}

fn line(node: Node<'_>) -> u32 {
    node.start_position().row as u32 + 1
}

fn is_string(node: Node<'_>) -> bool {
    matches!(node.kind(), "string_literal" | "raw_string_literal")
}

fn children<'t>(node: Node<'t>) -> Vec<Node<'t>> {
    let mut cursor = node.walk();
    node.children(&mut cursor).filter(|child| !matches!(child.kind(), "line_comment" | "block_comment")).collect()
}

/// The tokens between the delimiters of a token tree.
fn contents<'t>(tree: Node<'t>) -> Vec<Node<'t>> {
    let mut tokens = children(tree);
    tokens.pop();
    tokens.drain(..tokens.len().min(1));
    tokens
}

/// The tokens of a parsed expression in the shape a token tree gives them.
fn flatten<'t>(node: Node<'t>, tokens: &mut Vec<Node<'t>>) {
    if node.child_count() == 0 || node.kind() == "token_tree" || is_string(node) {
        tokens.push(node);
    } else {
        children(node).into_iter().for_each(|child| flatten(child, tokens));
    }
}

impl Reader<'_, '_> {
    fn attribute_tokens(&mut self, tokens: &[Node<'_>]) {
        let split = tokens.iter().position(|token| matches!(token.kind(), "token_tree" | "=")).unwrap_or(tokens.len());
        self.attribute(&tokens[..split], &tokens[split..]);
    }

    /// One attribute: its path, then `(…)`, `= value` or nothing.
    fn attribute(&mut self, path: &[Node<'_>], rest: &[Node<'_>]) {
        let written = rust_attribute_path_tokens(path, self.source);
        let written: Vec<&str> = written.iter().map(AsRef::as_ref).collect();
        let [first, value @ ..] = rest else { return };
        if written == ["cfg_attr"] {
            for payload in rust_cfg_attr_payload(*first) {
                self.attribute_tokens(&payload);
            }
            return;
        }
        let Some(reading) = Reading::of(&written) else { return };
        if first.kind() == "token_tree" {
            self.arguments(&contents(*first), reading, false);
        } else {
            let key = written.last().copied().unwrap_or_default();
            self.value(key, value, reading, reading.is_text(key));
        }
    }

    /// A comma-separated list. `quoted` says a key around it holds text.
    fn arguments(&mut self, tokens: &[Node<'_>], reading: Reading, quoted: bool) {
        for argument in tokens.split(|token| matches!(token.kind(), "," | ";")) {
            match argument {
                [key, equals, value @ ..] if equals.kind() == "=" => {
                    let key = name_key(text(*key, self.source));
                    self.value(&key, value, reading, quoted || reading.is_text(&key));
                }
                [word] if reading.options && word.kind() != "token_tree" => {}
                // `default(helper)`: the macro's own option, with arguments.
                [key, list] if reading.options && list.kind() == "token_tree" => {
                    let key = name_key(text(*key, self.source));
                    self.arguments(&contents(*list), reading.nested(), quoted || reading.is_text(&key));
                }
                _ => self.expression(argument, false, reading, quoted),
            }
        }
    }

    fn value(&mut self, key: &str, value: &[Node<'_>], reading: Reading, quoted: bool) {
        match value {
            [string] if is_string(*string) => {
                if !quoted {
                    let line = line(*string);
                    let code = unquoted(text(*string, self.source));
                    for (name, last) in code_names(&code) {
                        self.push(name, last, key == "with", line);
                    }
                }
            }
            _ => self.expression(value, key == "with", reading, quoted),
        }
    }

    fn expression(&mut self, tokens: &[Node<'_>], with: bool, reading: Reading, quoted: bool) {
        for (at, token) in tokens.iter().enumerate() {
            if token.kind() == "token_tree" {
                self.arguments(&contents(*token), reading.nested(), quoted);
                continue;
            }
            let word = text(*token, self.source);
            if self.strings_only || is_string(*token) || !is_identifier(word) || at > 0 && tokens[at - 1].kind() == "'" {
                continue;
            }
            let next = |after: usize| tokens.get(at + after).map(|token| token.kind());
            self.push(word, next(1) != Some("::") || next(2) == Some("<"), with, line(*token));
        }
    }

    fn push(&mut self, name: &str, last: bool, with: bool, line: u32) {
        let form = match (last, with) {
            (false, _) => Form::Qualifier,
            (true, true) => Form::With,
            (true, false) => Form::Name,
        };
        self.out.push(TextUse { name: name_key(name).into_owned(), form, line });
    }
}

/// The code a string literal spells, without its quotes.
fn unquoted(literal: &str) -> String {
    let inner = literal.find('"').zip(literal.rfind('"')).and_then(|(start, end)| literal.get(start + 1..end)).unwrap_or_default();
    if literal.starts_with('r') { inner.to_owned() } else { inner.replace("\\\"", "\"") }
}

/// Words that stand beside an identifier in Rust code.
const KEYWORDS: &[&str] = &[
    "as", "break", "const", "dyn", "else", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "move", "mut", "ref",
    "return", "static", "true", "unsafe", "where", "while",
];

/// The identifiers of `code`, each with whether it ends its path. Two words
/// side by side are prose, which holds none.
fn code_names(code: &str) -> Vec<(&str, bool)> {
    let mut names: Vec<(&str, bool)> = Vec::new();
    let mut rest = code;
    let mut beside = false;
    while let Some(first) = rest.chars().next() {
        let length = match first {
            '"' => rest[1..].find('"').map_or(rest.len(), |end| end + 2),
            _ if first.is_alphanumeric() || first == '_' => {
                rest.find(|c: char| !(c.is_alphanumeric() || c == '_' || c == '#')).unwrap_or(rest.len())
            }
            // A lifetime is no name of code.
            '\'' => 1 + rest[1..].find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len() - 1),
            _ => first.len_utf8(),
        };
        let (token, after) = rest.split_at(length);
        rest = after;
        if token.trim().is_empty() {
            continue;
        }
        let word = is_identifier(token) && !KEYWORDS.contains(&token);
        if word && beside {
            return Vec::new();
        }
        beside = word;
        if word {
            let next = rest.trim_start();
            let ends = next.strip_prefix("::").is_none_or(|next| next.trim_start().starts_with('<'));
            names.push((token, ends));
        }
    }
    names
}

/// The names a string literal captures if it is a format string: `{LIMIT}`,
/// `{LIMIT:?}`, and a width or precision (`{:>WIDTH$.PLACES$}`).
fn captures(literal: &str, emit: &mut dyn FnMut(&str)) {
    let raw = literal.starts_with('r');
    let mut rest = literal;
    while let Some(at) = rest.find(['{', '\\']) {
        let (escape, after) = (rest.as_bytes()[at] == b'\\', &rest[at + 1..]);
        if escape {
            // `\u{FACE}` is a character.
            let unicode = after.strip_prefix("u{").filter(|_| !raw);
            rest = unicode.unwrap_or(if raw { after } else { after.get(1..).unwrap_or_default() });
            continue;
        }
        if let Some(after) = after.strip_prefix('{') {
            rest = after;
            continue;
        }
        let end = after.find(['{', '}']).unwrap_or(after.len());
        let (argument, spec) = after[..end].split_once(':').unwrap_or((&after[..end], ""));
        if is_identifier(argument.trim()) {
            emit(argument.trim());
        }
        let mut counts: Vec<&str> = spec.split('$').collect();
        counts.pop();
        for count in counts {
            let start = count.char_indices().rev().take_while(|(_, c)| c.is_alphanumeric() || *c == '_').last().map_or(count.len(), |(at, _)| at);
            // `0>WIDTH$` and `0WIDTH$`: a leading zero is a flag.
            let name = count[start..].trim_start_matches(|c: char| c.is_ascii_digit());
            if is_identifier(name) {
                emit(name);
            }
        }
        rest = &after[end..];
    }
}

/// A `type Alias = Aliased;` anywhere in the source, as (aliased, alias).
pub(super) fn type_alias(node: Node<'_>, source: &str) -> Option<(String, String)> {
    let aliased = path_segments(node.child_by_field_name("type")?, source).pop()?;
    Some((aliased, name_key(text(node.child_by_field_name("name")?, source)).into_owned()))
}

/// Every [`TextUse`] of a package, and the other names its items go by.
#[derive(Default)]
pub(super) struct TextUses {
    /// By name, each with its input.
    uses: HashMap<String, Vec<(usize, TextUse)>>,
    /// Whether a [`Form::With`] is among them.
    has_with: bool,
    /// `use` renames and type aliases: by the last segment of what is
    /// renamed, the new names.
    renamed: HashMap<String, BTreeSet<String>>,
}

impl TextUses {
    fn with_aliases(&self, names: BTreeSet<String>) -> BTreeSet<String> {
        let mut found = names;
        let mut pending: Vec<String> = found.iter().cloned().collect();
        while let Some(name) = pending.pop() {
            for alias in self.renamed.get(&name).into_iter().flatten() {
                if found.insert(alias.clone()) {
                    pending.push(alias.clone());
                }
            }
        }
        found
    }
}

impl RustResolver {
    fn text_uses(&self) -> &TextUses {
        self.text_uses.get_or_init(|| {
            let mut all = TextUses::default();
            for (file, facts) in self.facts.iter().enumerate() {
                for written in &facts.text_uses {
                    all.has_with |= written.form == Form::With;
                    all.uses.entry(written.name.clone()).or_default().push((file, written.clone()));
                }
                let entries = facts.modules.iter().flat_map(|module| &module.uses);
                let imports = entries.filter_map(|entry| match &entry.kind {
                    UseKind::Named { name } => entry.path.last().filter(|last| *last != name).map(|last| (last, name)),
                    _ => None,
                });
                for (from, to) in imports.chain(facts.type_aliases.iter().map(|(from, to)| (from, to))) {
                    all.renamed.entry(from.clone()).or_default().insert(to.clone());
                }
            }
            all
        })
    }

    /// See [`PackageResolver::text_use`](crate::package::references::resolver::PackageResolver::text_use).
    pub(super) fn rust_text_use(&self, declaration: &ReferenceSeed) -> Option<TextUseSite> {
        let all = self.text_uses();
        if all.uses.is_empty() {
            return None;
        }
        let single = |name: &str| BTreeSet::from([name_key(name).into_owned()]);
        let names = all.with_aliases(single(&declaration.name));
        let is_type = matches!(
            declaration.kind,
            SymbolKindV2::Type | SymbolKindV2::Class | SymbolKindV2::Interface | SymbolKindV2::Enum | SymbolKindV2::Trait
                | SymbolKindV2::TypeAlias | SymbolKindV2::Module | SymbolKindV2::Namespace
        );
        let is_value = matches!(declaration.kind, SymbolKindV2::Constant | SymbolKindV2::Variable);
        let mut best = self.first_text_use(&names, |form| match form {
            Form::Name | Form::With => true,
            Form::Qualifier => is_type,
            Form::Capture => is_value,
        });
        // Text that names a type may use any of its fields and variants. A
        // field of a variant belongs to both.
        let parents = declaration.qualified_name.rsplit("::").skip(1);
        let owners = match declaration.kind {
            SymbolKindV2::EnumVariant => parents.take(1),
            SymbolKindV2::Field => parents.take(2),
            _ => parents.take(0),
        };
        for (at, owner) in owners.enumerate() {
            let names = all.with_aliases(single(owner));
            let found = self.first_text_use(&names, |form| form != Form::Capture && (at == 0 || form != Form::Qualifier));
            best = best.into_iter().chain(found).min();
        }
        if all.has_with {
            let holders = self.holders(declaration, &names);
            best = best.into_iter().chain(self.first_text_use(&holders, |form| form == Form::With)).min();
        }
        best.map(|(path, line)| TextUseSite { name: declaration.name.clone(), path, line })
    }

    fn first_text_use(&self, names: &BTreeSet<String>, admits: impl Fn(Form) -> bool) -> Option<(std::path::PathBuf, u32)> {
        let uses = names.iter().filter_map(|name| self.text_uses().uses.get(name)).flatten();
        uses.filter(|(_, written)| admits(written.form)).map(|(file, written)| (&self.paths[*file], written.line)).min()
            .map(|(path, line)| (path.clone(), line))
    }

    /// The modules and types a macro can name to call `declaration`, known
    /// by `names`: the one that declares it, and each module that re-exports
    /// it or everything beside it.
    fn holders(&self, declaration: &ReferenceSeed, names: &BTreeSet<String>) -> BTreeSet<String> {
        let mut around = declaration.qualified_name.rsplit("::").skip(1).peekable();
        let mut holders = BTreeSet::new();
        match around.next() {
            // `S<T>::made` is declared by `S`.
            Some(holder) => drop(holders.insert(name_key(holder.split('<').next().unwrap_or(holder).trim()).into_owned())),
            None => holders.extend(self.file_modules(&declaration.file)),
        }
        loop {
            holders = self.text_uses().with_aliases(holders);
            let mut more = BTreeSet::new();
            for (file, facts) in self.facts.iter().enumerate() {
                for module in &facts.modules {
                    let forwards = module.uses.iter().any(|entry| {
                        entry.path.last().is_some_and(|last| match &entry.kind {
                            UseKind::Named { name } => names.contains(name),
                            UseKind::Glob => holders.contains(last),
                            UseKind::Anonymous => false,
                        })
                    });
                    if forwards {
                        match module.inline.last() {
                            Some(name) => drop(more.insert(name.clone())),
                            None => more.extend(self.file_modules(&self.paths[file])),
                        }
                    }
                }
            }
            let before = holders.len();
            holders.extend(more);
            if holders.len() == before {
                return holders;
            }
        }
    }

    /// The names the module of a whole file goes by: those its `mod` items
    /// give it, and the one its path does, all there is for a file that is
    /// gone or mounted nowhere.
    fn file_modules(&self, path: &std::path::Path) -> BTreeSet<String> {
        let stem = path.file_stem().filter(|stem| *stem != "mod").or_else(|| path.parent()?.file_name());
        let mut found: BTreeSet<String> = stem.map(|stem| stem.to_string_lossy().into_owned()).into_iter().collect();
        let Some(&file) = self.by_path.get(path) else { return found };
        for &module in self.graph.at.get(&(file, 0)).into_iter().flatten() {
            let Some((holder, start)) = self.graph.mods[module].decl else { continue };
            let mut declared = self.facts[holder].modules.iter().flat_map(|module| &module.mods);
            found.extend(declared.find(|decl| decl.name_start == start).map(|decl| decl.name.clone()));
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn captured(literal: &str) -> Vec<String> {
        let mut found = Vec::new();
        captures(literal, &mut |name| found.push(name.to_owned()));
        found
    }

    #[test]
    fn a_format_string_captures_its_arguments_widths_and_precisions() {
        for (literal, expected) in [
            (r#""{LIMIT}""#, vec!["LIMIT"]),
            (r#""{LIMIT:?} { SPACED }""#, vec!["LIMIT", "SPACED"]),
            (r#""{:LIMIT$}""#, vec!["LIMIT"]),
            (r#""{:>0WIDTH$.PLACES$}""#, vec!["WIDTH", "PLACES"]),
            (r#""{value:*^WIDTH$}""#, vec!["value", "WIDTH"]),
            (r#""{{{LIMIT}}}""#, vec!["LIMIT"]),
            (r##"r#"\{LIMIT}"#"##, vec!["LIMIT"]),
            (r#""\n{LIMIT}""#, vec!["LIMIT"]),
            (r#""{{LIMIT}} \u{FACE} {} {0} {0:?} {:1$}""#, vec![]),
            (r#""{\"key\": 1}""#, vec![]),
        ] {
            assert_eq!(captured(literal), expected, "{literal}");
        }
    }

    #[test]
    fn code_in_a_string_is_told_from_prose() {
        for (code, expected) in [
            ("helper", vec!["helper"]),
            ("crate::codec::r#move", vec!["crate:", "codec:", "r#move"]),
            ("Option::is_none", vec!["Option:", "is_none"]),
            ("Wrap<'a, Inner<u8>>::made", vec!["Wrap", "Inner", "u8", "made"]),
            ("Vec::<Inner>::new", vec!["Vec", "Inner", "new"]),
            ("helper(\"some words\", 1) as usize", vec!["helper", "usize"]),
            ("T: Helper + 'static", vec!["T", "Helper"]),
            ("how many to keep", vec![]),
            ("", vec![]),
        ] {
            let names: Vec<String> =
                code_names(code).into_iter().map(|(name, ends)| if ends { name.to_owned() } else { format!("{name}:") }).collect();
            assert_eq!(names, expected, "{code}");
        }
    }
}
