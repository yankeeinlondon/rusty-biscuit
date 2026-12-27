//! What one Rust file includes, independent of where it is compiled.
//!
//! A pure function of the file's bytes, so the index computes it once per
//! blob. [`super::index`] resolves the names against a target.

use std::collections::HashSet;

use super::cfg::requires_test;
use super::tokens::{Kind, Token, string_value, tokenize};

/// The token nesting a walk follows. Deeper source exists only as generated
/// data, and the walk recurses.
const MAX_NESTING: usize = 200;

/// Items whose commas do not end them, unlike a field's or a match arm's.
const ITEM_KEYWORDS: &[&str] = &[
    "async", "const", "enum", "extern", "fn", "impl", "macro_rules", "mod", "static", "struct", "trait", "type",
    "union", "unsafe", "use",
];

/// Something that keeps a file's routes from being known.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Obstacle {
    pub line: usize,
    pub reason: String,
    /// The predicate that limits what it hides to test builds.
    pub test: Option<String>,
    /// What it hides is only a file embedded as text, and the written path
    /// proves that `/` and the file's path end with this (`""` when it proves
    /// nothing). `None` when it may hide source.
    pub embeds: Option<String>,
    /// Written in a macro's arguments or body.
    pub in_macro: bool,
}

/// An inline `mod name { … }` around a declaration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Inline {
    pub name: String,
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum What {
    /// `mod name;`
    Module { name: String, path: Option<String> },
    /// `include!`, whose target is Rust source compiled in place.
    Source(Place),
    /// `include_str!` or `include_bytes!`.
    Data(Place),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Place {
    /// Relative to the file that names it.
    Beside(String),
    /// Relative to the compiled package's directory.
    Package(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Declaration {
    pub line: usize,
    pub what: What,
    pub inside: Vec<Inline>,
    /// The `cfg` predicate that limits it to test builds.
    pub test: Option<String>,
    /// Written in a `macro_rules!` that only this file calls. rustc resolves
    /// an include beside the file of the outermost call, so the path is only
    /// right while the file itself is not included into another.
    pub from_macro: bool,
    /// Written in a macro's arguments or body.
    pub in_macro: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct FileFacts {
    /// The predicate of a `#![cfg(…)]` that limits the whole file to test
    /// builds.
    pub test: Option<String>,
    pub declarations: Vec<Declaration>,
    pub obstacles: Vec<Obstacle>,
}

/// Read one file.
pub(super) fn read(bytes: &[u8]) -> FileFacts {
    let mut facts = FileFacts::default();
    let Ok(source) = std::str::from_utf8(bytes) else {
        facts.obstacles.push(Obstacle { line: 1, reason: "not UTF-8".to_owned(), test: None, embeds: None, in_macro: false });
        return facts;
    };
    match tokenize(source) {
        Ok(tokens) => {
            let mut reader = Reader { tokens: &tokens, facts: &mut facts, inside: Vec::new() };
            reader.group(0, tokens.len(), Context { test: None, place: Site::Code }, 0);
        }
        Err(line) => {
            facts.obstacles.push(Obstacle {
                line,
                reason: "unbalanced or unterminated source".to_owned(),
                test: None,
                embeds: None,
                in_macro: false,
            });
        }
    }
    facts
}

/// Where tokens are written, which decides what they mean.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Site {
    Code,
    /// The arguments of a macro call, which the macro may rearrange.
    Arguments,
    /// The body of a `macro_rules!`, which compiles wherever it is used.
    Definition,
}

#[derive(Debug, Clone)]
struct Context {
    test: Option<String>,
    place: Site,
}

/// The attributes written before an item, and how far they reach.
#[derive(Default)]
struct Attributes {
    test: Option<String>,
    path: Option<String>,
    conditional_path: bool,
    /// The item starts with one of [`ITEM_KEYWORDS`].
    item: Option<bool>,
}

struct Reader<'t, 's, 'f> {
    tokens: &'t [Token<'s>],
    facts: &'f mut FileFacts,
    inside: Vec<Inline>,
}

impl<'t, 's> Reader<'t, 's, '_> {
    fn obstacle(&mut self, at: usize, context: &Context, reason: impl Into<String>) {
        self.hidden(at, context, reason.into(), None);
    }

    fn hidden(&mut self, at: usize, context: &Context, reason: String, embeds: Option<String>) {
        let line = self.tokens.get(at).map_or(1, |token| token.line);
        self.facts.obstacles.push(Obstacle { line, reason, test: context.test.clone(), embeds, in_macro: context.place != Site::Code });
    }

    fn is(&self, at: usize, text: &str) -> bool {
        self.tokens.get(at).is_some_and(|token| token.is(text))
    }

    fn kind(&self, at: usize) -> Option<Kind> {
        self.tokens.get(at).map(|token| token.kind)
    }

    /// Read the tokens `start..end`, the inside of one delimiter group.
    ///
    /// An attribute applies up to the `;`, the `{ … }`, or (for something
    /// that is not an item) the `,` that ends what follows it. That may be
    /// short of the real end but never past it, so a `cfg(test)` is never
    /// credited to code outside its item.
    fn group(&mut self, start: usize, end: usize, mut context: Context, depth: usize) {
        if depth > MAX_NESTING {
            self.obstacle(start, &context, "source nested too deeply to follow");
            return;
        }
        let mut attributes = Attributes::default();
        let mut at = start;
        while at < end {
            let token = self.tokens[at];
            if token.is("#") && self.is(at + 1, "[") {
                let close = self.tokens[at + 1].partner;
                if attributes.item.is_some() {
                    // An attribute inside an item, such as on a parameter.
                    attributes = Attributes::default();
                }
                self.attribute(at + 2, close, &mut attributes, &context);
                at = close + 1;
                continue;
            }
            if token.is("#") && self.is(at + 1, "!") && self.is(at + 2, "[") {
                let close = self.tokens[at + 2].partner;
                let mut inner = Attributes::default();
                self.attribute(at + 3, close, &mut inner, &context);
                context.test = context.test.or(inner.test);
                if depth == 0 {
                    self.facts.test.clone_from(&context.test);
                }
                at = close + 1;
                continue;
            }
            if attributes.item.is_none() {
                attributes.item = Some(self.starts_item(at));
            }
            let here = Context {
                test: context.test.clone().or_else(|| attributes.test.clone()),
                place: context.place,
            };
            match token.kind {
                Kind::Ident if token.is("mod") => {
                    at = self.module(at, &attributes, &here, depth);
                    if self.tokens.get(at - 1).is_some_and(|last| last.is(";") || last.is("}")) {
                        attributes = Attributes::default();
                    }
                }
                Kind::Ident if self.is(at + 1, "!") => {
                    let open = if self.kind(at + 2) == Some(Kind::Ident) { at + 3 } else { at + 2 };
                    if self.kind(open) != Some(Kind::Open) {
                        at += 2;
                        continue;
                    }
                    let close = self.tokens[open].partner;
                    match token.text {
                        "include" | "include_str" | "include_bytes" => self.include(at, open, close, &here),
                        name => {
                            let place = match (name, here.place) {
                                ("macro_rules", _) | (_, Site::Definition) => Site::Definition,
                                _ => Site::Arguments,
                            };
                            self.group(open + 1, close, Context { place, ..here }, depth + 1);
                        }
                    }
                    if self.is(open, "{") {
                        attributes = Attributes::default();
                    }
                    at = close + 1;
                }
                Kind::Open => {
                    self.group(at + 1, token.partner, here, depth + 1);
                    if token.is("{") {
                        attributes = Attributes::default();
                    }
                    at = token.partner + 1;
                }
                _ => {
                    if token.is(";") || (token.is(",") && attributes.item == Some(false)) {
                        attributes = Attributes::default();
                    }
                    at += 1;
                }
            }
        }
    }

    /// Whether what starts at `at` is an item, past a visibility.
    fn starts_item(&self, mut at: usize) -> bool {
        if self.is(at, "pub") {
            at += 1;
            if self.is(at, "(") {
                at = self.tokens[at].partner + 1;
            }
        }
        // `union` is also an ordinary field name.
        self.tokens.get(at).is_some_and(|token| token.kind == Kind::Ident && ITEM_KEYWORDS.contains(&token.text))
            && !(self.is(at, "union") && self.kind(at + 1) != Some(Kind::Ident))
    }

    /// Read the attribute whose tokens are `start..close`.
    fn attribute(&mut self, start: usize, close: usize, attributes: &mut Attributes, context: &Context) {
        let tokens = &self.tokens[start..close];
        match tokens {
            [name, open, predicate @ .., _] if name.is("cfg") && open.is("(") && requires_test(predicate) => {
                attributes.test.get_or_insert_with(|| predicate.iter().map(|token| token.text).collect());
            }
            [name, equals, value] if name.is("path") && equals.is("=") => match string_value(value.text) {
                Some(path) if value.kind == Kind::Str => attributes.path = Some(path),
                _ => self.obstacle(start, context, "`#[path]` is not a plain string"),
            },
            [name, ..] if name.is("cfg_attr") => {
                attributes.conditional_path |=
                    tokens.windows(2).any(|pair| pair[0].is("path") && pair[1].is("="));
            }
            _ => {}
        }
        // `#[doc = include_str!("…")]`
        for at in start..close {
            if matches!(self.tokens[at].text, "include" | "include_str" | "include_bytes")
                && self.tokens[at].kind == Kind::Ident
                && self.is(at + 1, "!")
                && self.kind(at + 2) == Some(Kind::Open)
            {
                self.include(at, at + 2, self.tokens[at + 2].partner, context);
            }
        }
    }

    /// Read the module whose `mod` is at `at`; returns the index after it.
    fn module(&mut self, at: usize, attributes: &Attributes, context: &Context, depth: usize) -> usize {
        let generated = context.place != Site::Code;
        let Some(name) = self.tokens.get(at + 1).filter(|token| token.kind == Kind::Ident) else {
            // `mod $name { … }` needs no file, and what is inside is read.
            if generated && self.is(at + 1, "$") && self.is(at + 3, ";") {
                self.obstacle(at, context, "a macro names a module");
            }
            return at + 1;
        };
        let name = name.text.strip_prefix("r#").unwrap_or(name.text).to_owned();
        let path = attributes.path.clone();
        if attributes.conditional_path {
            self.obstacle(at, context, format!("the path of module `{name}` is conditional"));
        }
        if self.is(at + 2, "{") {
            let close = self.tokens[at + 2].partner;
            self.inside.push(Inline { name, path });
            self.group(at + 3, close, context.clone(), depth + 1);
            self.inside.pop();
            return close + 1;
        }
        if !self.is(at + 2, ";") {
            return at + 2;
        }
        if generated {
            self.obstacle(at, context, format!("a macro declares module `{name}`"));
        }
        if context.place != Site::Definition {
            self.declare(at, What::Module { name, path }, context);
        }
        at + 3
    }

    fn include(&mut self, at: usize, open: usize, close: usize, context: &Context) {
        let name = self.tokens[at].text;
        let embeds = (name != "include").then(|| self.path_ending(open + 1, close));
        let Some(place) = self.included_path(open + 1, close) else {
            self.hidden(at, context, format!("`{name}!` has a computed path"), embeds);
            return;
        };
        if context.place == Site::Definition && !self.macros_stay_here(at) {
            self.hidden(at, context, format!("`{name}!` in a macro resolves where the macro is called"), embeds);
            return;
        }
        let what = if name == "include" { What::Source(place) } else { What::Data(place) };
        self.declare(at, what, context);
    }

    fn declare(&mut self, at: usize, what: What, context: &Context) {
        self.facts.declarations.push(Declaration {
            line: self.tokens[at].line,
            what,
            inside: self.inside.clone(),
            test: context.test.clone(),
            from_macro: context.place == Site::Definition,
            in_macro: context.place != Site::Code,
        });
    }

    /// Whether every call of a macro defined at or before `at` is written in
    /// this file: none is exported or imported by name, and no other file is
    /// loaded within its textual scope.
    fn macros_stay_here(&self, at: usize) -> bool {
        let names: HashSet<&str> = self
            .tokens
            .windows(3)
            .filter(|window| window[0].is("macro_rules") && window[1].is("!"))
            .map(|window| window[2].text)
            .collect();
        let mut importing = false;
        !self.tokens.iter().enumerate().any(|(index, token)| match token.text {
            "use" => {
                importing = true;
                false
            }
            ";" => {
                importing = false;
                false
            }
            "macro_export" | "macro_use" => true,
            "include" => self.is(index + 1, "!"),
            "mod" => index > at && self.is(index + 2, ";"),
            name => importing && names.contains(name),
        })
    }

    /// The text `/` and any path the include's argument spells must end with:
    /// the last component when a string literal ends the argument with one,
    /// else that literal itself. `""` when the argument ends in anything but
    /// a string, whose value nothing here knows.
    fn path_ending(&self, start: usize, end: usize) -> String {
        let tokens = without_comma(&self.tokens[start..end]);
        let (literal, whole) = match tokens {
            [literal] => (Some(literal), true),
            [concat, bang, open, parts @ .., _]
                if concat.is("concat") && bang.is("!") && open.partner == start + tokens.len() - 1 =>
            {
                let parts = without_comma(parts);
                let last = parts.split(|token| token.is(",")).next_back();
                (last.and_then(|part| if let [literal] = part { Some(literal) } else { None }), false)
            }
            _ => (None, false),
        };
        let Some(text) = literal.filter(|token| token.kind == Kind::Str).and_then(|token| string_value(token.text)) else {
            return String::new();
        };
        let ending = match text.rsplit_once('/') {
            Some((_, name)) => format!("/{name}"),
            None if whole => format!("/{text}"),
            None => text,
        };
        // A final `.` or `..` names a directory above, not a file.
        if matches!(ending.as_str(), "/" | "/." | "/..") { String::new() } else { ending }
    }

    /// `"…"`, or `concat!(…)` of strings, the first of which may be
    /// `env!("CARGO_MANIFEST_DIR")`.
    fn included_path(&self, start: usize, end: usize) -> Option<Place> {
        let tokens = without_comma(&self.tokens[start..end]);
        let [concat, bang, _, parts @ .., _] = tokens else {
            let [literal] = tokens else { return None };
            return relative(string_value(literal.text).filter(|_| literal.kind == Kind::Str)?);
        };
        if !(concat.is("concat") && bang.is("!") && self.tokens[start + 2].partner == start + tokens.len() - 1) {
            return None;
        }
        let parts = without_comma(parts);
        let (package, parts) = match parts {
            [env, bang, open, variable, _, comma, rest @ ..]
                if env.is("env")
                    && bang.is("!")
                    && open.is("(")
                    && variable.text == "\"CARGO_MANIFEST_DIR\""
                    && comma.is(",") =>
            {
                (true, rest)
            }
            parts => (false, parts),
        };
        let mut path = String::new();
        for part in parts.split(|token| token.is(",")) {
            let [literal] = part else { return None };
            path.push_str(&string_value(literal.text).filter(|_| literal.kind == Kind::Str)?);
        }
        if package { Some(Place::Package(path.strip_prefix('/')?.to_owned())) } else { relative(path) }
    }
}

fn relative(path: String) -> Option<Place> {
    (!path.starts_with('/')).then_some(Place::Beside(path))
}

fn without_comma<'t, 's>(tokens: &'t [Token<'s>]) -> &'t [Token<'s>] {
    match tokens {
        [rest @ .., last] if last.is(",") => rest,
        tokens => tokens,
    }
}
