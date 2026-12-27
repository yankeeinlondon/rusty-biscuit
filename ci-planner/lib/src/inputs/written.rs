//! The tests a binary may hold that no listing of its source shows.
//!
//! A macro can write a test, and a search that does not expand macros sees
//! only the call. [`BinarySources`] reads every file of one test binary for
//! the traces such a test leaves: item macros and what defines them, the
//! names given to them, and test functions wherever they are written. It
//! answers what the binary *may* hold; `docs/cicd/test-inputs.md` gives the
//! rules with examples.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use evidence_client::git_inputs::routes::{Token, TokenKind, tokenize};

use super::scan::NON_L1_MARKERS;

/// Item macros that write no test, whatever they are given.
const SILENT: &[&str] = &["compile_error", "lazy_static", "thread_local"];

/// Item macros that compile the items written in their arguments and add no
/// test of their own.
const TRANSPARENT: &[&str] = &["cfg_if", "paste", "proptest"];

/// How sure it is that a binary holds an L1 test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Holds {
    No,
    Maybe,
    Yes,
}

/// What a macro's expansion adds to its binary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Writes {
    Nothing,
    Tests,
    /// Anything: the macro is defined somewhere else, or it compiles a file
    /// whose path only its call decides.
    Unknown,
}

/// An item macro call.
#[derive(Debug, Clone)]
struct Call {
    /// The last segment of its path; empty for `$name!`.
    name: String,
    module: Vec<String>,
    /// Its arguments hold a test attribute, or a name of one.
    tests: bool,
    /// The names in its arguments: one may be a macro for it to call.
    names: BTreeSet<String>,
    markers: BTreeSet<&'static str>,
    /// It is certain to be compiled, and has arguments.
    plain: bool,
}

/// One rule of a `macro_rules!`.
#[derive(Debug, Clone)]
struct Rule {
    tests: bool,
    /// The test it writes has no `cfg` or `#[ignore]`, and no tier marker.
    plain: bool,
    /// It declares a file module, or includes a file.
    loads: bool,
    calls: Vec<Call>,
}

/// Every Rust file of one test binary, added one by one.
#[derive(Debug, Clone, Default)]
pub struct BinarySources {
    macros: BTreeMap<String, Vec<Vec<Rule>>>,
    calls: Vec<Call>,
    tests: Vec<String>,
    markers: BTreeSet<&'static str>,
    /// A file, or part of the binary, is not known.
    open: bool,
    /// The files that `include!` names are added too.
    follows_includes: bool,
}

impl BinarySources {
    pub fn new(follows_includes: bool) -> Self {
        Self { follows_includes, ..Self::default() }
    }

    /// Something the binary compiles cannot be read.
    pub fn add_unknown(&mut self) {
        self.open = true;
    }

    /// Add the file `text`, compiled as module `module` (empty in the crate
    /// root).
    pub fn add(&mut self, module: &[String], text: &str) {
        let Ok(tokens) = tokenize(text) else {
            self.add_unknown();
            return;
        };
        let source = Source { tokens: &tokens };
        let mut found = Found::default();
        source.items(0..tokens.len(), &Place { module: module.to_vec(), conditional: false }, &mut found);
        self.calls.extend(found.calls);
        self.tests.extend(found.tests);
        for at in 0..tokens.len() {
            if source.is(at, "mod") {
                self.markers.extend(source.markers(at + 1..at + 2));
            }
            if let Some((name, body)) = source.definition(at) {
                self.markers.extend(source.markers(body.clone()));
                self.macros.entry(name).or_default().push(source.rules(body));
            }
        }
    }

    /// The tests written out in the source, by full name; a segment a macro
    /// fills in is `$`.
    pub fn tests(&self) -> &[String] {
        &self.tests
    }

    /// Whether a test whose name has a segment starting with `marker` may be
    /// written by a macro, or be in a module named for it.
    pub fn may_write_marked(&self, marker: &str) -> bool {
        self.open
            || self.markers.contains(marker)
            || self.calls.iter().any(|call| {
                let writes = self.writes(call, &mut Vec::new());
                writes == Writes::Unknown || (call.markers.contains(marker) && !SILENT.contains(&call.name.as_str()))
            })
    }

    /// Whether a macro writes an L1 test. A macro called inside a module
    /// marked for another tier writes only that tier's tests.
    pub fn writes_l1(&self, include_slow: bool) -> Holds {
        let excluded = |segment: &String| {
            NON_L1_MARKERS.iter().any(|marker| segment.starts_with(marker) && !(include_slow && *marker == "slow_"))
        };
        let calls = self.calls.iter().filter(|call| !call.module.iter().any(excluded));
        let held = calls.map(|call| match self.writes(call, &mut Vec::new()) {
            Writes::Nothing => Holds::No,
            Writes::Tests if self.certain(call) => Holds::Yes,
            Writes::Tests | Writes::Unknown => Holds::Maybe,
        });
        held.chain(self.open.then_some(Holds::Maybe)).max().unwrap_or(Holds::No)
    }

    /// `open` holds the macros being expanded, so one that calls itself ends.
    fn writes(&self, call: &Call, open: &mut Vec<String>) -> Writes {
        let name = call.name.as_str();
        if SILENT.contains(&name) || TRANSPARENT.contains(&name) || (name == "include" && self.follows_includes) {
            return Writes::Nothing;
        }
        let Some(definitions) = self.macros.get(name) else { return Writes::Unknown };
        let given = if call.tests { Writes::Tests } else { Writes::Nothing };
        if open.iter().any(|outer| outer == name) {
            return given;
        }
        open.push(name.to_owned());
        let rules = definitions.iter().flatten();
        let writes = rules.fold(given, |writes, rule| {
            let own = match (rule.loads, rule.tests) {
                (true, _) => Writes::Unknown,
                (false, true) => Writes::Tests,
                (false, false) => Writes::Nothing,
            };
            rule.calls.iter().fold(writes.max(own), |writes, inner| writes.max(self.called(call, inner, open)))
        });
        open.pop();
        writes
    }

    /// What `inner`, written in a rule of the macro `outer` calls, writes. A
    /// `$name!` is whichever macro `outer` was given.
    fn called(&self, outer: &Call, inner: &Call, open: &mut Vec<String>) -> Writes {
        if !inner.name.is_empty() {
            return self.writes(inner, open);
        }
        let given = outer.names.iter().filter(|name| self.macros.contains_key(*name));
        let writes = given.map(|name| self.writes(&Call { name: name.clone(), ..inner.clone() }, open));
        writes.max().unwrap_or(Writes::Unknown)
    }

    /// Whether `call` writes an L1 test in every build: whichever rule of
    /// its one definition applies writes a plain test.
    fn certain(&self, call: &Call) -> bool {
        let Some([rules]) = self.macros.get(&call.name).map(Vec::as_slice) else { return false };
        call.plain && call.markers.is_empty() && !rules.is_empty() && rules.iter().all(|rule| rule.tests && rule.plain)
    }
}

/// Where items are written.
#[derive(Debug, Clone)]
struct Place {
    module: Vec<String>,
    /// Some builds leave them out.
    conditional: bool,
}

#[derive(Default)]
struct Found {
    calls: Vec<Call>,
    tests: Vec<String>,
}

struct Source<'t, 's> {
    tokens: &'t [Token<'s>],
}

impl<'s> Source<'_, 's> {
    fn is(&self, at: usize, text: &str) -> bool {
        self.tokens.get(at).is_some_and(|token| token.is(text))
    }

    fn opens(&self, at: usize) -> bool {
        self.tokens.get(at).is_some_and(|token| token.kind == TokenKind::Open)
    }

    fn identifier(&self, at: usize) -> Option<&'s str> {
        let token = self.tokens.get(at).filter(|token| token.kind == TokenKind::Ident)?;
        Some(token.text.strip_prefix("r#").unwrap_or(token.text))
    }

    /// Read the items of `range`: a file, a module, or what a macro compiles
    /// as items. An item ends at its `;` or `{ … }`; only the ones that can
    /// hold or write a test are looked into.
    fn items(&self, range: Range<usize>, place: &Place, found: &mut Found) {
        let mut place = place.clone();
        let mut at = range.start;
        while at < range.end {
            let mut attributes = Vec::new();
            let mut conditional = place.conditional;
            while self.is(at, "#") {
                let inner = self.is(at + 1, "!");
                let open = if inner { at + 2 } else { at + 1 };
                if !self.is(open, "[") {
                    break;
                }
                let close = self.tokens[open].partner;
                self.attributes(open + 1..close, &mut attributes);
                conditional |= self.is(open + 1, "cfg_attr")
                    || (self.is(open + 1, "cfg") && !(self.is(open + 3, "test") && self.tokens[open + 2].partner == open + 4));
                place.conditional |= inner && conditional;
                at = close + 1;
            }
            if self.is(at, "pub") {
                at += 1;
                if self.is(at, "(") {
                    at = self.tokens[at].partner + 1;
                }
            }
            if at >= range.end {
                return;
            }
            let here = Place { module: place.module.clone(), conditional };
            let within = Place { conditional: true, ..here.clone() };
            if self.is(at, "$") && self.is(at + 1, "(") {
                // `$( … )*`, with an optional separator.
                let close = self.tokens[at + 1].partner;
                self.items(at + 2..close, &within, found);
                let end = (close + 1..range.end.min(close + 3)).find(|at| ["*", "+", "?"].iter().any(|sign| self.is(*at, sign)));
                at = end.map_or(close + 1, |end| end + 1);
            } else if self.is(at, "if") || self.is(at, "else") {
                // `cfg_if!`
                let Some(open) = (at..range.end).find(|at| self.is(*at, "{")) else { return };
                self.items(open + 1..self.tokens[open].partner, &within, found);
                at = self.tokens[open].partner + 1;
            } else if let Some((_, body)) = self.definition(at) {
                at = body.end + 1;
            } else if let Some((name, arguments)) = self.call(at) {
                at = arguments.end + 1;
                if TRANSPARENT.contains(&name) {
                    self.items(arguments.clone(), &here, found);
                }
                found.calls.push(Call {
                    name: name.to_owned(),
                    module: here.module,
                    tests: self.names_a_test(arguments.clone()),
                    names: arguments.clone().filter_map(|at| self.identifier(at)).map(str::to_owned).collect(),
                    markers: self.markers(arguments.clone()),
                    plain: !conditional && !arguments.is_empty(),
                });
            } else if self.is(at, "mod") {
                let open = if self.is(at + 1, "$") { at + 3 } else { at + 2 };
                if self.is(open, "{") {
                    let mut inside = here;
                    inside.module.push(self.identifier(at + 1).unwrap_or("$").to_owned());
                    self.items(open + 1..self.tokens[open].partner, &inside, found);
                    at = self.tokens[open].partner + 1;
                } else {
                    at = open + 1;
                }
            } else {
                at = self.other(at..range.end, &attributes, &here, found);
            }
        }
    }

    /// Read any other item from its first token; returns the index after it.
    fn other(&self, range: Range<usize>, attributes: &[&str], place: &Place, found: &mut Found) -> usize {
        let at = range.start;
        let function = ["async", "extern", "fn", "unsafe"].iter().any(|word| self.is(at + 1, word));
        let to_semicolon = ["static", "type", "use"].iter().any(|word| self.is(at, word)) || (self.is(at, "const") && !function);
        let mut end = at;
        while end < range.end {
            if self.is(end, "fn") && attributes.iter().any(|name| is_test_attribute(name)) {
                let mut name = place.module.clone();
                name.push(self.identifier(end + 1).unwrap_or("$").to_owned());
                found.tests.push(name.join("::"));
            }
            if self.is(end, ";") {
                return end + 1;
            }
            if self.opens(end) {
                let close = self.tokens[end].partner;
                if self.is(end, "{") && !to_semicolon {
                    return close + 1;
                }
                end = close;
            }
            end += 1;
        }
        range.end
    }

    /// The name and body of the `macro_rules!` at `at`.
    fn definition(&self, at: usize) -> Option<(String, Range<usize>)> {
        let written = self.is(at, "macro_rules") && self.is(at + 1, "!");
        let open = if self.is(at + 2, "$") { at + 4 } else { at + 3 };
        (written && self.opens(open))
            .then(|| (self.identifier(at + 2).unwrap_or_default().to_owned(), open + 1..self.tokens[open].partner))
    }

    /// The name and arguments of the macro call at `at`, however its path is
    /// written.
    fn call(&self, at: usize) -> Option<(&'s str, Range<usize>)> {
        let mut bang = at;
        while self.identifier(bang).is_some() || ["$", ":"].iter().any(|sign| self.is(bang, sign)) {
            bang += 1;
        }
        // Two names in a row are not a path.
        let path = (at..bang).all(|at| self.identifier(at).is_none() || self.identifier(at + 1).is_none());
        if bang == at || !path || !self.is(bang, "!") || !self.opens(bang + 1) {
            return None;
        }
        let parameter = bang == at + 2 && self.is(at, "$");
        let name = if parameter { "" } else { self.identifier(bang - 1)? };
        Some((name, bang + 2..self.tokens[bang + 1].partner))
    }

    /// The rules of a macro whose body is `body`.
    fn rules(&self, body: Range<usize>) -> Vec<Rule> {
        let mut rules = Vec::new();
        let mut at = body.start;
        while at < body.end {
            if !self.opens(at) {
                at += 1;
                continue;
            }
            let close = self.tokens[at].partner;
            // The pattern before `=>` compiles nothing.
            if at >= 2 && self.is(at - 1, ">") && self.is(at - 2, "=") {
                let written = at + 1..close;
                let mut found = Found::default();
                self.items(written.clone(), &Place { module: Vec::new(), conditional: false }, &mut found);
                rules.push(Rule {
                    tests: self.writes_a_test(written.clone()),
                    plain: self.markers(written.clone()).is_empty()
                        && !written.clone().any(|at| ["cfg", "cfg_attr", "ignore"].iter().any(|word| self.is(at, word))),
                    loads: found.calls.iter().any(|call| call.name == "include")
                        || written.clone().any(|at| self.is(at, "mod") && (self.is(at + 2, ";") || self.is(at + 3, ";"))),
                    calls: found.calls,
                });
            }
            at = close + 1;
        }
        rules
    }

    /// Whether a test attribute is written anywhere in `range`.
    fn writes_a_test(&self, range: Range<usize>) -> bool {
        range.into_iter().any(|at| {
            let mut names = Vec::new();
            if self.is(at, "#") && self.is(at + 1, "[") {
                self.attributes(at + 2..self.tokens[at + 1].partner, &mut names);
            }
            names.iter().any(|name| is_test_attribute(name))
        })
    }

    /// Whether arguments hold a test attribute, or the name of one that the
    /// macro may write as `#[$name]`.
    fn names_a_test(&self, range: Range<usize>) -> bool {
        let bare = |at: usize| ["test", "rstest", "test_case"].iter().any(|name| self.is(at, name));
        self.writes_a_test(range.clone()) || range.into_iter().any(|at| bare(at) && !(at >= 2 && self.is(at - 2, "cfg")))
    }

    /// The last path segment of the attribute whose tokens are `range`, or of
    /// each one a `cfg_attr` applies.
    fn attributes(&self, range: Range<usize>, names: &mut Vec<&'s str>) {
        let mut end = range.start;
        while end < range.end && (self.is(end, ":") || self.identifier(end).is_some()) {
            end += 1;
        }
        let Some(name) = end.checked_sub(1).filter(|at| range.contains(at)).and_then(|at| self.identifier(at)) else { return };
        if name != "cfg_attr" || !self.opens(end) {
            names.push(name);
            return;
        }
        let close = self.tokens[end].partner;
        let mut at = end + 1;
        while at < close {
            if self.opens(at) {
                at = self.tokens[at].partner;
            } else if self.is(at, ",") {
                self.attributes(at + 1..close, names);
            }
            at += 1;
        }
    }

    /// The tier markers that a name or string in `range` starts with. `paste!`
    /// also joins one written in two parts, `[<level2 _ $name>]`.
    fn markers(&self, range: Range<usize>) -> BTreeSet<&'static str> {
        let mut found = BTreeSet::new();
        for at in range.start..range.end.min(self.tokens.len()) {
            let token = &self.tokens[at];
            let text = match token.kind {
                TokenKind::Ident => self.identifier(at).unwrap_or_default(),
                TokenKind::Str => token.text.split_once('"').map_or("", |(_, text)| text),
                _ => continue,
            };
            let split = |marker: &str| {
                text == marker.trim_end_matches('_') && self.identifier(at + 1).is_some_and(|next| next.starts_with('_'))
            };
            found.extend(NON_L1_MARKERS.iter().filter(|marker| text.starts_with(**marker) || split(marker)));
        }
        found
    }
}

/// Whether an attribute whose path ends in `name` may make a function a test:
/// `test`, `rstest`, `test_case`, `wasm_bindgen_test`, and their like.
fn is_test_attribute(name: &str) -> bool {
    name.contains("test") || name == "quickcheck"
}
