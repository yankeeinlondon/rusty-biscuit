//! Repository files a Rust source reads by a path it spells: the
//! [`InputReadFact`]s of one file, read from its syntax tree.
//!
//! The recognized spellings and the deliberate omissions are the ones
//! `docs/cicd/test-inputs.md` describes for the CI planner, implemented
//! independently over tokens rather than text: a macro's token tree is never
//! parsed as expressions, so `assert!(manifest_dir!().join("x").exists())`
//! must read the same as the statement outside the macro. User contract:
//! `tree-hugger/docs/input-reads.md`.

use std::collections::HashMap;

use tree_sitter::Node;

use super::RustResolver;
use crate::blast_radius::UnplacedReason;
use crate::file::extract::classify::text_span_for_node;
use crate::file::extract::flags::{is_in_rust_cfg_test, rust_test_marker};
use crate::package::manifest::CargoTargetKind;
use crate::package::references::input_reads::{InputReadFact, ReadAnchor, ReadKind};
use crate::package::references::resolver::{PlacementKey, UseSite};

/// Helper names that return the repository root wherever they are defined.
/// Any other name must be bound in the same file to count as a root.
pub(crate) const REPOSITORY_ROOTS: [&str; 3] = ["repo_root", "repository_root", "workspace_root"];

/// Whether `source` can hold a read this module recognizes: every one
/// spells an embed macro, a manifest-root anchor or a repository root
/// function. A source without any of them is not analyzed for reads.
pub(crate) fn may_read(source: &str) -> bool {
    ["include_str", "include_bytes", "manifest_dir", "CARGO_MANIFEST_DIR"]
        .iter()
        .chain(REPOSITORY_ROOTS.iter())
        .any(|token| source.contains(token))
}

/// Longer literals are data, not paths.
const MAX_LITERAL: usize = 300;

/// The input reads `source` spells, in source order.
pub(crate) fn extract(root: Node<'_>, source: &str) -> Vec<InputReadFact> {
    let tokens = tokens(root, source);
    let mut scan = Scan { tokens: &tokens, source, lets: Vec::new(), fns: HashMap::new(), consumed: vec![false; tokens.len()], facts: Vec::new() };
    scan.bindings();
    scan.reads();
    scan.listed();
    scan.facts.sort_by_key(|fact| (fact.span.start_byte, fact.span.end_byte));
    scan.facts
}

/// One leaf token. `literal` is set for a string literal: `Some(text)` for
/// a plain string without escapes, `None` for a byte string or one with
/// escapes, which never names a path here.
struct Token<'t> {
    text: &'t str,
    literal: Option<Option<String>>,
    node: Node<'t>,
}

impl Token<'_> {
    fn is(&self, text: &str) -> bool {
        self.literal.is_none() && self.text == text
    }

    fn value(&self) -> Option<&str> {
        self.literal.as_ref()?.as_deref()
    }
}

/// Every leaf of the file in order, a string literal as one token, without
/// comments and attributes (an attribute's literal configures the item; it
/// is not a read).
fn tokens<'t>(root: Node<'t>, source: &'t str) -> Vec<Token<'t>> {
    let mut out = Vec::new();
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        match node.kind() {
            "line_comment" | "block_comment" | "attribute_item" | "inner_attribute_item" => continue,
            "string_literal" | "raw_string_literal" => {
                let text = &source[node.byte_range()];
                out.push(Token { text, literal: Some(literal_value(text)), node });
                continue;
            }
            _ => {}
        }
        if node.child_count() == 0 {
            out.push(Token { text: &source[node.byte_range()], literal: None, node });
            continue;
        }
        let mut cursor = node.walk();
        let children: Vec<Node<'t>> = node.children(&mut cursor).collect();
        stack.extend(children.into_iter().rev());
    }
    out
}

fn literal_value(text: &str) -> Option<String> {
    if text.starts_with('b') || text.starts_with('c') {
        return None;
    }
    if let Some(raw) = text.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        let body = raw.get(hashes..raw.len().checked_sub(hashes)?)?;
        return body.strip_prefix('"')?.strip_suffix('"').map(str::to_string);
    }
    let body = text.strip_prefix('"')?.strip_suffix('"')?;
    (!body.contains('\\')).then(|| body.to_string())
}

/// A literal that can be a relative path: no leading `/`, no spaces,
/// braces, colons or other characters a path written here never holds.
fn plausible(literal: &str) -> bool {
    let mut chars = literal.chars();
    let Some(first) = chars.next() else { return false };
    let allowed = |ch: char| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '.' | '@' | '+' | '-');
    literal.len() <= MAX_LITERAL && allowed(first) && chars.all(|ch| allowed(ch) || ch == '/')
}

/// A path relative to its anchor: normal components, after any leading
/// `..` (only a manifest root or a declaring file can be climbed above).
#[derive(Debug, Clone, PartialEq, Eq)]
struct Base {
    anchor: ReadAnchor,
    parts: Vec<String>,
}

impl Base {
    fn root(anchor: ReadAnchor) -> Self {
        Self { anchor, parts: Vec::new() }
    }

    /// One component up; `None` above the repository root.
    fn parent(mut self) -> Option<Self> {
        match self.parts.last().map(String::as_str) {
            Some("..") | None if self.anchor == ReadAnchor::RepositoryRoot => None,
            Some("..") | None => {
                self.parts.push("..".to_string());
                Some(self)
            }
            Some(_) => {
                self.parts.pop();
                Some(self)
            }
        }
    }

    fn join(mut self, literal: &str) -> Option<Self> {
        for component in literal.split('/') {
            match component {
                "" | "." => {}
                ".." => self = self.parent()?,
                other => self.parts.push(other.to_string()),
            }
        }
        Some(self)
    }

    fn path(&self) -> String {
        self.parts.join("/")
    }

    fn depth(&self) -> usize {
        self.parts.iter().filter(|part| *part != "..").count()
    }
}

/// A `let` binding of one name, visible from the end of its statement to
/// the end of the enclosing block; `None` when the name is bound to
/// something other than a root, which shadows an outer root binding.
struct LetBinding {
    name: String,
    visible: (usize, usize),
    base: Option<Base>,
}

struct Scan<'a, 't> {
    tokens: &'a [Token<'t>],
    source: &'t str,
    lets: Vec<LetBinding>,
    /// Zero-argument `fn name() -> PathBuf { <root expression> }`, file-wide.
    fns: HashMap<String, Base>,
    /// Literals already read as an embed or a join.
    consumed: Vec<bool>,
    facts: Vec<InputReadFact>,
}

impl Scan<'_, '_> {
    fn at(&self, index: usize, text: &str) -> bool {
        self.tokens.get(index).is_some_and(|token| token.is(text))
    }

    fn sequence(&self, index: usize, texts: &[&str]) -> bool {
        texts.iter().enumerate().all(|(offset, text)| self.at(index + offset, text))
    }

    fn identifier(&self, index: usize) -> Option<&str> {
        let token = self.tokens.get(index)?;
        (token.literal.is_none() && token.node.kind() == "identifier").then_some(token.text)
    }

    /// A path segment that can start a path: a name, `crate`, `self` or
    /// `super`.
    fn segment(&self, index: usize) -> bool {
        self.identifier(index).is_some() || ["crate", "self", "super"].iter().any(|text| self.at(index, text))
    }

    fn string(&self, index: usize) -> Option<&str> {
        self.tokens.get(index)?.value()
    }

    fn byte(&self, index: usize) -> usize {
        self.tokens.get(index).map_or(self.source.len(), |token| token.node.start_byte())
    }

    /// The root binding of `name` visible at token `index`.
    fn bound(&self, name: &str, index: usize) -> Option<Base> {
        let byte = self.byte(index);
        self.lets
            .iter()
            .filter(|binding| binding.name == name && binding.visible.0 <= byte && byte < binding.visible.1)
            .max_by_key(|binding| binding.visible.0)
            .and_then(|binding| binding.base.clone())
    }

    /// A root expression's head at `index`: the base it names and the index
    /// after it. A head written after `.` or `::` is a method or a path
    /// segment, never a root.
    fn head(&self, index: usize) -> Option<(Base, usize)> {
        if index > 0 && (self.at(index - 1, ".") || self.at(index - 1, "::")) {
            return None;
        }
        let mut at = index;
        while self.segment(at) && self.at(at + 1, "::") && self.identifier(at + 2).is_some() {
            at += 2;
        }
        let name = self.identifier(at)?;
        if let Some(after) = self.manifest_macro(at) {
            return Some((Base::root(ReadAnchor::ManifestRoot), after));
        }
        if matches!(name, "new" | "from")
            && at >= index + 2
            && matches!(self.identifier(at - 2), Some("Path" | "PathBuf"))
            && self.at(at + 1, "(")
            && let Some(after) = self.manifest_macro(at + 2)
            && self.at(after, ")")
        {
            return Some((Base::root(ReadAnchor::ManifestRoot), after + 1));
        }
        let call = self.sequence(at + 1, &["(", ")"]);
        if call && REPOSITORY_ROOTS.contains(&name) {
            return Some((Base::root(ReadAnchor::RepositoryRoot), at + 3));
        }
        if call {
            return self.fns.get(name).map(|base| (base.clone(), at + 3));
        }
        if at == index && !["!", "::", "("].iter().any(|text| self.at(at + 1, text)) {
            return self.bound(name, index).map(|base| (base, at + 1));
        }
        None
    }

    /// `manifest_dir!()` or `env!("CARGO_MANIFEST_DIR")` at `index`, giving
    /// the index after it.
    fn manifest_macro(&self, index: usize) -> Option<usize> {
        match self.identifier(index)? {
            "manifest_dir" if self.sequence(index + 1, &["!", "(", ")"]) => Some(index + 4),
            "env" if self.sequence(index + 1, &["!", "("])
                && self.string(index + 3) == Some("CARGO_MANIFEST_DIR")
                && self.at(index + 4, ")") =>
            {
                Some(index + 5)
            }
            _ => None,
        }
    }

    /// The `.parent()`, `.join("…")` and `.to_path_buf()` steps after a
    /// head: the base they reach, the last joined literal and the index
    /// after them. `None` when a step leaves the repository or joins a
    /// literal that cannot be a relative path.
    fn steps(&self, mut base: Base, mut at: usize) -> Option<(Base, Option<usize>, usize)> {
        let mut joined = None;
        loop {
            if self.sequence(at, &[".", "parent", "(", ")"]) {
                base = base.parent()?;
                at += 4;
                if self.sequence(at, &[".", "unwrap", "(", ")"]) {
                    at += 4;
                } else if self.sequence(at, &[".", "expect", "("]) && self.string(at + 3).is_some() && self.at(at + 4, ")") {
                    at += 5;
                }
            } else if self.sequence(at, &[".", "join", "("]) && self.tokens.get(at + 3).is_some_and(|token| token.literal.is_some()) && self.at(at + 4, ")") {
                let literal = self.string(at + 3).filter(|literal| plausible(literal))?;
                base = base.join(literal)?;
                joined = Some(at + 3);
                at += 5;
            } else if self.sequence(at, &[".", "to_path_buf", "(", ")"]) {
                at += 4;
            } else {
                return Some((base, joined, at));
            }
        }
    }

    fn rooted(&self, index: usize) -> Option<(Base, Option<usize>, usize)> {
        let (base, at) = self.head(index)?;
        self.steps(base, at)
    }

    /// Collects `let` and zero-argument `fn` bindings in source order, each
    /// resolved against those before it.
    fn bindings(&mut self) {
        for index in 0..self.tokens.len() {
            if self.at(index, "let") {
                self.let_binding(index);
            } else if self.at(index, "fn") {
                self.fn_binding(index);
            }
        }
    }

    fn let_binding(&mut self, index: usize) {
        let mut at = index + 1;
        if self.at(at, "mut") {
            at += 1;
        }
        let Some(name) = self.identifier(at).map(str::to_string) else { return };
        at += 1;
        if self.at(at, ":") {
            while at < self.tokens.len() && !self.at(at, "=") && !self.at(at, ";") {
                at += 1;
            }
        }
        if !self.at(at, "=") {
            return;
        }
        let base = self.rooted(at + 1).filter(|(_, _, end)| self.at(*end, ";")).map(|(base, _, _)| base);
        // Visible after the statement, so `let root = root.join("x");`
        // reads the outer `root`.
        let statement_end = (at..self.tokens.len())
            .find(|&token| self.at(token, ";"))
            .map_or(self.byte(at + 1), |token| self.tokens[token].node.end_byte());
        let block_end = enclosing_block(self.tokens[index].node).map_or(self.source.len(), |block| block.end_byte());
        self.lets.push(LetBinding { name, visible: (statement_end, block_end), base });
    }

    fn fn_binding(&mut self, index: usize) {
        let Some(name) = self.identifier(index + 1).map(str::to_string) else { return };
        let mut at = index + 2;
        if !self.sequence(at, &["(", ")", "->"]) {
            return;
        }
        at += 3;
        if self.sequence(at, &["std", "::", "path", "::"]) {
            at += 4;
        }
        if !self.sequence(at, &["PathBuf", "{"]) {
            return;
        }
        if let Some((base, _, end)) = self.rooted(at + 2)
            && self.at(end, "}")
        {
            self.fns.insert(name, base);
        }
    }

    /// Embeds and root joins.
    fn reads(&mut self) {
        let mut index = 0;
        while index < self.tokens.len() {
            if let Some(next) = self.embed(index) {
                index = next;
                continue;
            }
            if let Some((base, joined, end)) = self.rooted(index) {
                if let Some(literal) = joined
                    && base.depth() > 0
                {
                    self.consumed[literal] = true;
                    self.push(literal, literal, base, ReadKind::Read, true);
                }
                index = end.max(index + 1);
                continue;
            }
            index += 1;
        }
    }

    /// `include_str!("…")` / `include_bytes!("…")`, beside the declaring
    /// file, or `include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/…"))`
    /// under the manifest root.
    fn embed(&mut self, index: usize) -> Option<usize> {
        if !matches!(self.identifier(index)?, "include_str" | "include_bytes") || !self.at(index + 1, "!") {
            return None;
        }
        if !matches!(self.tokens.get(index + 2)?.text, "(" | "[" | "{") {
            return None;
        }
        let first = index + 3;
        if self.tokens.get(first)?.literal.is_some() {
            if let Some(literal) = self.string(first).filter(|literal| plausible(literal))
                && let Some(base) = Base::root(ReadAnchor::DeclaringFile).join(literal)
                && base.depth() > 0
            {
                self.consumed[first] = true;
                self.push(first, first, base, ReadKind::Embed, false);
            }
            return Some(first + 1);
        }
        if !self.sequence(first, &["concat", "!", "("]) {
            return None;
        }
        let after = self.manifest_macro(first + 3)?;
        let mut at = after;
        let mut spelled = String::new();
        let mut literals = Vec::new();
        while self.at(at, ",") && self.tokens.get(at + 1).is_some_and(|token| token.literal.is_some()) {
            spelled.push_str(self.string(at + 1)?);
            literals.push(at + 1);
            at += 2;
        }
        if self.at(at, ",") {
            at += 1;
        }
        let (Some(&start), Some(&end)) = (literals.first(), literals.last()) else { return Some(at) };
        if self.at(at, ")")
            && let Some(relative) = spelled.strip_prefix('/')
            && plausible(relative)
            && let Some(base) = Base::root(ReadAnchor::ManifestRoot).join(relative)
            && base.depth() > 0
        {
            for literal in &literals {
                self.consumed[*literal] = true;
            }
            self.push(start, end, base, ReadKind::Embed, false);
        }
        Some(at)
    }

    /// Full repository paths written as literals elsewhere in a file that
    /// reads through a root: an entry of a table of documents a test
    /// walks. Never a literal the file passes to a path constructor, a join
    /// that is not rooted or a process launch: those are relative to the
    /// working directory, a scratch directory or the program.
    fn listed(&mut self) {
        if !self.anchored() {
            return;
        }
        for index in 0..self.tokens.len() {
            if self.consumed[index] {
                continue;
            }
            let Some(literal) = self.string(index).filter(|literal| plausible(literal)) else { continue };
            let Some(base) = Base::root(ReadAnchor::Listed).join(literal) else { continue };
            if base.depth() < 2 || base.parts.first().is_some_and(|part| part == "..") || self.excluded_argument(index) {
                continue;
            }
            self.push(index, index, base, ReadKind::Read, false);
        }
    }

    /// Whether the literal at `index` is the first argument of
    /// `Path::new(`, `PathBuf::from(`, `Command::new(`, `.join(` or `.arg(`.
    fn excluded_argument(&self, index: usize) -> bool {
        if index < 2 || !self.at(index - 1, "(") {
            return false;
        }
        let callee = index - 2;
        if self.at(callee, "join") || self.at(callee, "arg") {
            return callee > 0 && self.at(callee - 1, ".");
        }
        let owner = callee.checked_sub(2).and_then(|owner| self.identifier(owner));
        self.at(callee.saturating_sub(1), "::")
            && matches!((owner, self.identifier(callee)), (Some("Path"), Some("new")) | (Some("PathBuf"), Some("from")) | (Some("Command"), Some("new")))
    }

    /// Whether the file reads through a root anywhere: a root binding, or a
    /// root expression followed by `.`, `;` or `)`. A root passed on as an
    /// argument (`stage(&repo_root(), "docs/x.md")`) does not count.
    fn anchored(&self) -> bool {
        if !self.fns.is_empty() || self.lets.iter().any(|binding| binding.base.is_some()) {
            return true;
        }
        (0..self.tokens.len()).any(|index| {
            let Some((base, after)) = self.head(index) else { return false };
            base.parts.is_empty() && [".", ";", ")"].iter().any(|text| self.at(after, text))
        })
    }

    fn push(&mut self, first: usize, last: usize, base: Base, kind: ReadKind, directory: bool) {
        let start = self.tokens[first].node;
        let end = self.tokens[last].node;
        let mut span = text_span_for_node(start);
        let tail = text_span_for_node(end);
        span.end = tail.end;
        span.end_byte = tail.end_byte;
        self.facts.push(InputReadFact {
            span,
            path: base.path(),
            anchor: base.anchor,
            kind,
            directory_prefix: directory,
            test_context: in_test_context(start, self.source),
            owner_name_start: owner_name_start(start),
        });
    }
}

/// The name start of the innermost named item around `node`.
fn owner_name_start(node: Node<'_>) -> Option<u32> {
    let mut current = node.parent();
    while let Some(at) = current {
        if matches!(
            at.kind(),
            "function_item"
                | "function_signature_item"
                | "const_item"
                | "static_item"
                | "mod_item"
                | "struct_item"
                | "enum_item"
                | "union_item"
                | "trait_item"
                | "type_item"
                | "macro_definition"
        ) && let Some(name) = at.child_by_field_name("name")
        {
            return Some(name.start_byte() as u32);
        }
        current = at.parent();
    }
    None
}

/// The block (or macro token tree) a `let` statement is scoped to.
fn enclosing_block(node: Node<'_>) -> Option<Node<'_>> {
    let mut current = node.parent();
    while let Some(at) = current {
        if matches!(at.kind(), "block" | "token_tree" | "source_file") {
            return Some(at);
        }
        current = at.parent();
    }
    None
}

/// Whether `node` is test code by its own file: inside an item gated by
/// `#[cfg(test)]` (or a module whose inner attributes say so), or inside a
/// function marked as a test.
fn in_test_context(node: Node<'_>, source: &str) -> bool {
    let mut inner = HashMap::new();
    if is_in_rust_cfg_test(node, source, &mut inner) {
        return true;
    }
    let mut current = node.parent();
    while let Some(at) = current {
        if at.kind() == "function_item" && rust_test_marker(at, source).is_some() {
            return true;
        }
        current = at.parent();
    }
    false
}

impl RustResolver {
    /// Whether the module route of `key` passes through a `mod` declaration
    /// gated by exactly `#[cfg(test)]`, so its code compiles only into the
    /// unit-test build of its target.
    pub(super) fn rust_placement_test_gated(&self, key: PlacementKey) -> bool {
        self.module_test_gated(key.module)
    }

    /// See [`PackageResolver::may_ship_unproven`](crate::package::references::resolver::PackageResolver::may_ship_unproven).
    pub(super) fn rust_may_ship_unproven(&self, site: &UseSite<'_>) -> bool {
        let Some(&file) = self.by_path.get(site.path) else { return false };
        let ships = |krate: usize| {
            self.graph.crates[krate]
                .targets
                .iter()
                .any(|&target| matches!(self.graph.targets[target].kind, CargoTargetKind::Lib | CargoTargetKind::ProcMacro | CargoTargetKind::Bin))
        };
        let conditional =
            self.graph.mods.iter().enumerate().any(|(module, node)| node.possible && node.file == file && ships(node.krate) && !self.module_test_gated(module));
        let competing =
            self.graph.limited_mounts.iter().any(|mount| mount.file == file && mount.reason == UnplacedReason::AmbiguousModuleRoute && ships(mount.krate));
        // One item macro anywhere in the package could generate a `mod` of any
        // file, so it counts only for a file nothing else mounts.
        let generated = self.graph.may_reach_unmounted && !self.graph.at.keys().any(|&(at, _)| at == file);
        conditional || competing || generated || self.graph.incomplete
    }

    /// See [`PackageResolver::used_implicitly`](crate::package::references::resolver::PackageResolver::used_implicitly).
    pub(super) fn rust_used_implicitly(&self, site: &UseSite<'_>, byte: u32) -> bool {
        let Some(syntax) = self.site_syntax(site) else { return false };
        let name = syntax.tree.root_node().descendant_for_byte_range(byte as usize, byte as usize);
        let Some(declaration) = name.and_then(|name| name.parent()) else { return false };
        match declaration.kind() {
            "mod_item" => true,
            "macro_definition" => {
                let mut before = declaration.prev_named_sibling();
                while let Some(node) = before.filter(|node| matches!(node.kind(), "attribute_item" | "line_comment" | "block_comment")) {
                    if node.kind() == "attribute_item" && super::facts::text(node, site.source.source()).contains("macro_export") {
                        return true;
                    }
                    before = node.prev_named_sibling();
                }
                false
            }
            _ => declaration
                .parent()
                .and_then(|body| body.parent())
                .is_some_and(|block| block.kind() == "impl_item" && block.child_by_field_name("trait").is_some()),
        }
    }

    fn module_test_gated(&self, mut module: usize) -> bool {
        loop {
            let node = &self.graph.mods[module];
            let Some(parent) = node.parent else { return false };
            if let Some((file, name_start)) = node.decl {
                let gated = self.facts[file]
                    .modules
                    .iter()
                    .flat_map(|facts| &facts.mods)
                    .filter(|declaration| declaration.name_start == name_start)
                    .any(|declaration| declaration.attributes.lines().any(is_cfg_test_attribute));
                if gated {
                    return true;
                }
            }
            module = parent;
        }
    }
}

/// `#[cfg(test)]` as written, ignoring whitespace.
fn is_cfg_test_attribute(written: &str) -> bool {
    written.chars().filter(|ch| !ch.is_whitespace()).collect::<String>() == "cfg(test)"
}
