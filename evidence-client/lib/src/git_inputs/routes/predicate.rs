//! What a `cfg` predicate is on a build target, from the source text alone.

use super::cfg::{closes_last, split};
use super::tokens::{Kind, Token, string_value, tokenize};

/// Options that depend on the build and never on its target, so they are the
/// same on every target when Cargo is run the same way.
const BUILD_FLAGS: &[&str] = &["clippy", "debug_assertions", "doc", "doctest", "miri", "proc_macro", "rustfmt", "test"];

/// Atomic widths every target of [`TargetFacts::of`] has. Others differ
/// between Rust releases as well as between targets.
const ATOMICS: &[&str] = &["8", "16", "32", "64", "ptr"];

/// A `cfg` predicate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Predicate {
    /// `true` or `false`.
    Literal(bool),
    /// `unix`
    Flag(String),
    /// `target_os = "linux"`
    Value(String, String),
    All(Vec<Predicate>),
    Any(Vec<Predicate>),
    Not(Box<Predicate>),
}

/// What a predicate comes to once its target is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolved {
    Always(bool),
    /// It still depends on the build: what is left, as text. Two targets
    /// with the same text agree in every build.
    Depends(String),
}

/// The `cfg` options rustc sets for one target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetFacts {
    triple: &'static str,
    os: &'static str,
    family: &'static str,
    arch: &'static str,
    env: &'static str,
    vendor: &'static str,
}

const TARGETS: &[TargetFacts] = &[
    TargetFacts {
        triple: "x86_64-unknown-linux-gnu",
        os: "linux",
        family: "unix",
        arch: "x86_64",
        env: "gnu",
        vendor: "unknown",
    },
    TargetFacts {
        triple: "aarch64-apple-darwin",
        os: "macos",
        family: "unix",
        arch: "aarch64",
        env: "",
        vendor: "apple",
    },
    TargetFacts {
        triple: "x86_64-pc-windows-msvc",
        os: "windows",
        family: "windows",
        arch: "x86_64",
        env: "msvc",
        vendor: "pc",
    },
];

impl TargetFacts {
    /// The facts of `triple`, if it is one CI builds natively.
    pub fn of(triple: &str) -> Option<&'static Self> {
        TARGETS.iter().find(|target| target.triple == triple)
    }

    /// Whether a manifest's `[target.KEY]` table applies: a `cfg(…)`, or a
    /// target triple.
    ///
    /// # Errors
    ///
    /// The part of the key that is not understood.
    pub fn applies(&self, key: &str) -> Result<Resolved, String> {
        let Some(rest) = key.trim().strip_prefix("cfg(") else {
            return Ok(Resolved::Always(key == self.triple));
        };
        let predicate = rest.strip_suffix(')').and_then(Predicate::parse).ok_or_else(|| key.to_owned())?;
        predicate.on(self)
    }

    fn flag(&self, name: &str) -> Result<Resolved, String> {
        match name {
            "unix" | "windows" => Ok(Resolved::Always(self.family == name)),
            _ if BUILD_FLAGS.contains(&name) => Ok(Resolved::Depends(name.to_owned())),
            _ => Err(name.to_owned()),
        }
    }

    fn value(&self, name: &str, value: &str) -> Result<Resolved, String> {
        let known = match name {
            "target_os" => self.os,
            "target_family" => self.family,
            "target_arch" => self.arch,
            "target_env" => self.env,
            "target_vendor" => self.vendor,
            "target_abi" => "",
            "target_endian" => "little",
            "target_pointer_width" => "64",
            "target_has_atomic" if ATOMICS.contains(&value) => value,
            "feature" | "panic" => return Ok(Resolved::Depends(format!("{name} = {value:?}"))),
            _ => return Err(format!("{name} = {value:?}")),
        };
        Ok(Resolved::Always(known == value))
    }
}

impl Predicate {
    /// Parse the text inside `cfg(…)`.
    pub fn parse(text: &str) -> Option<Self> {
        Self::of_tokens(&tokenize(text).ok()?)
    }

    /// A trailing comma is allowed, as rustc does.
    fn of_tokens(tokens: &[Token<'_>]) -> Option<Self> {
        let tokens = match tokens {
            [rest @ .., comma] if comma.is(",") => rest,
            tokens => tokens,
        };
        match tokens {
            [word] if word.kind == Kind::Ident => Some(match word.text {
                "true" => Self::Literal(true),
                "false" => Self::Literal(false),
                name => Self::Flag(name.to_owned()),
            }),
            [name, equals, value] if name.kind == Kind::Ident && equals.is("=") && value.kind == Kind::Str => {
                Some(Self::Value(name.text.to_owned(), string_value(value.text)?))
            }
            [name, open, inner @ .., _] if open.is("(") && closes_last(&tokens[1..]) => {
                let mut members = split(inner).map(Self::of_tokens).collect::<Option<Vec<_>>>()?;
                match name.text {
                    "all" => Some(Self::All(members)),
                    "any" => Some(Self::Any(members)),
                    "not" if members.len() == 1 => Some(Self::Not(Box::new(members.remove(0)))),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// What the predicate is on `target`.
    ///
    /// # Errors
    ///
    /// The first option in it that is neither a fact of the target nor known
    /// to be independent of it, such as a custom `cfg`, even where the rest
    /// of the predicate would decide the result.
    pub fn on(&self, target: &TargetFacts) -> Result<Resolved, String> {
        match self {
            Self::Literal(value) => Ok(Resolved::Always(*value)),
            Self::Flag(name) => target.flag(name),
            Self::Value(name, value) => target.value(name, value),
            Self::All(members) => fold(members, target, "all", true),
            Self::Any(members) => fold(members, target, "any", false),
            Self::Not(member) => Ok(match member.on(target)? {
                Resolved::Always(value) => Resolved::Always(!value),
                Resolved::Depends(rest) => Resolved::Depends(format!("not({rest})")),
            }),
        }
    }
}

/// `all` or `any` of `members`, where `neutral` is the member value that
/// leaves the result to the others.
fn fold(members: &[Predicate], target: &TargetFacts, name: &str, neutral: bool) -> Result<Resolved, String> {
    let members = members.iter().map(|member| member.on(target)).collect::<Result<Vec<_>, _>>()?;
    if members.contains(&Resolved::Always(!neutral)) {
        return Ok(Resolved::Always(!neutral));
    }
    let mut rest: Vec<String> = members
        .into_iter()
        .filter_map(|member| if let Resolved::Depends(rest) = member { Some(rest) } else { None })
        .collect();
    Ok(match rest.len() {
        0 => Resolved::Always(neutral),
        1 => Resolved::Depends(rest.remove(0)),
        _ => Resolved::Depends(format!("{name}({})", rest.join(", "))),
    })
}

/// One place where source is compiled conditionally.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CfgUse {
    /// 1-based.
    pub line: usize,
    /// What is written there, for a message: `cfg(unix)`, `cfg!(unix)`, or
    /// `cfg_attr(unix, ..)`.
    pub text: String,
    /// `None` when the condition cannot be read.
    pub predicate: Option<Predicate>,
}

/// Every condition in a Rust source text, in order: `cfg` and `cfg_attr`
/// attributes and `cfg!` calls, wherever they are written, macro bodies
/// included. A form that is not understood is listed without a predicate.
///
/// # Errors
///
/// The line at which the source stops being balanced Rust tokens.
pub fn cfg_uses(source: &str) -> Result<Vec<CfgUse>, usize> {
    let tokens = tokenize(source)?;
    let is = |at: usize, text: &str| tokens.get(at).is_some_and(|token| token.is(text));
    let mut uses = Vec::new();
    // Where the attribute around the current token ends.
    let mut attribute_end = 0;
    for (at, token) in tokens.iter().enumerate() {
        if token.is("#") {
            let open = if is(at + 1, "!") { at + 2 } else { at + 1 };
            if is(open, "[") {
                attribute_end = attribute_end.max(tokens[open].partner);
            }
        }
        if token.kind != Kind::Ident {
            continue;
        }
        let name = token.text.strip_prefix("r#").unwrap_or(token.text);
        let called = is(at + 1, "!");
        let mut found = |text: String, predicate| uses.push(CfgUse { line: token.line, text, predicate });
        if !matches!(name, "cfg" | "cfg_attr") {
            // `cfg_select!` and its like. What `cfg_if!` holds are attributes.
            if called && name.starts_with("cfg_") && name != "cfg_if" {
                found(format!("{name}!"), None);
            }
            continue;
        }
        let spelled = if called { format!("{name}!") } else { name.to_owned() };
        let open = if called { at + 2 } else { at + 1 };
        let Some(delimiter) = tokens.get(open).filter(|token| token.kind == Kind::Open) else {
            // `#[cfg $condition]` in a macro, or `use core::cfg as other`.
            if ((called || at < attribute_end) && is(open, "$")) || is(open, "as") {
                found(spelled, None);
            }
            continue;
        };
        let inside = &tokens[open + 1..delimiter.partner];
        let (condition, more) = match split(inside).next() {
            Some(first) if name == "cfg_attr" => (first, ", .."),
            _ => (inside, ""),
        };
        let predicate = Predicate::of_tokens(condition);
        // Elsewhere `cfg(…)` is a function's name, unless a macro is given
        // the attribute as an argument.
        let argument = delimiter.is("(") && predicate.is_some() && !(at > 0 && is(at - 1, "."));
        if called || at < attribute_end || argument {
            found(format!("{spelled}({}{more})", text_of(condition)), predicate);
        }
    }
    Ok(uses)
}

fn text_of(tokens: &[Token<'_>]) -> String {
    let mut text = String::new();
    for token in tokens {
        match token.text {
            "=" => text.push_str(" = "),
            "," => text.push_str(", "),
            other => text.push_str(other),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{Predicate, Resolved, TargetFacts, cfg_uses};

    const LINUX: &str = "x86_64-unknown-linux-gnu";
    const MACOS: &str = "aarch64-apple-darwin";
    const WINDOWS: &str = "x86_64-pc-windows-msvc";

    fn on(predicate: &str, triple: &str) -> Result<Resolved, String> {
        Predicate::parse(predicate).expect("a predicate").on(TargetFacts::of(triple).expect("a target"))
    }

    #[test]
    fn a_predicate_has_a_value_on_each_target() {
        for (predicate, linux, macos, windows) in [
            ("unix", true, true, false),
            ("windows", false, false, true),
            ("not(windows)", true, true, false),
            ("target_os = \"linux\"", true, false, false),
            ("target_os = r\"macos\"", false, true, false),
            ("target_family = \"unix\"", true, true, false),
            ("target_arch = \"x86_64\"", true, false, true),
            ("target_env = \"\"", false, true, false),
            ("target_vendor = \"pc\"", false, false, true),
            ("target_abi = \"eabi\"", false, false, false),
            ("target_endian = \"little\"", true, true, true),
            ("target_pointer_width = \"64\"", true, true, true),
            ("target_has_atomic = \"ptr\"", true, true, true),
            ("any(target_os = \"linux\", target_os = \"macos\",)", true, true, false),
            ("any()", false, false, false),
            ("all()", true, true, true),
            ("all(true, not(false))", true, true, true),
            // The target alone decides, whatever the build is.
            ("all(test, target_os = \"wasi\")", false, false, false),
            ("any(test, target_pointer_width = \"64\")", true, true, true),
        ] {
            for (triple, expected) in [(LINUX, linux), (MACOS, macos), (WINDOWS, windows)] {
                assert_eq!(on(predicate, triple), Ok(Resolved::Always(expected)), "{predicate} on {triple}");
            }
        }
    }

    #[test]
    fn what_the_build_decides_is_left_over() {
        for (predicate, left) in [
            ("test", "test"),
            ("not(debug_assertions)", "not(debug_assertions)"),
            ("all(feature = \"x\", unix)", "feature = \"x\""),
            ("any(test, windows, all(panic = \"unwind\", doc))", "any(test, all(panic = \"unwind\", doc))"),
        ] {
            assert_eq!(on(predicate, LINUX), Ok(Resolved::Depends(left.to_owned())), "{predicate}");
        }
    }

    #[test]
    fn an_unknown_option_is_never_given_a_value() {
        for (predicate, unknown) in [
            ("tokio_unstable", "tokio_unstable"),
            ("any(unix, custom)", "custom"),
            ("all(windows, not(custom = \"x\"))", "custom = \"x\""),
            ("target_feature = \"avx2\"", "target_feature = \"avx2\""),
            ("target_has_atomic = \"128\"", "target_has_atomic = \"128\""),
            ("target_has_atomic", "target_has_atomic"),
            ("unix = \"x\"", "unix = \"x\""),
            ("feature", "feature"),
        ] {
            assert_eq!(on(predicate, LINUX), Err(unknown.to_owned()), "{predicate}");
        }
        for text in ["", "unix, test", "not()", "not(unix, test)", "version(\"1.0\")", "$os", "target_os = linux", "a b"] {
            assert_eq!(Predicate::parse(text), None, "{text}");
        }
        assert_eq!(TargetFacts::of("wasm32-unknown-unknown"), None);
    }

    #[test]
    fn a_manifest_key_is_a_cfg_or_a_triple() {
        let linux = TargetFacts::of(LINUX).expect("a target");
        for (key, expected) in [
            ("cfg(unix)", Ok(Resolved::Always(true))),
            ("cfg(windows)", Ok(Resolved::Always(false))),
            ("cfg(all(unix, not(target_os = 'macos')))", Err("cfg(all(unix, not(target_os = 'macos')))".to_owned())),
            (LINUX, Ok(Resolved::Always(true))),
            (MACOS, Ok(Resolved::Always(false))),
            ("cfg(custom)", Err("custom".to_owned())),
            ("cfg(unix", Err("cfg(unix".to_owned())),
        ] {
            assert_eq!(linux.applies(key), expected, "{key}");
        }
    }

    #[test]
    fn every_condition_is_listed_with_its_line() {
        let source = r##"#![cfg(unix)]
#![cfg_attr(windows, allow(dead_code), cfg(test))]
// #[cfg(comment)]
const TEXT: &str = "#[cfg(text)]";
#[cfg(target_os = "linux")]
fn a() { if cfg!(target_os = "macos") {} }
macro_rules! m {
    ($c:meta, $os:literal) => {
        #[cfg(target_os = $os)] mod x {}
        #[cfg $c] mod y {}
        #[r#cfg(all(unix,
            test))] mod z {}
    };
}
m!(cfg(windows), "linux");
cfg_if::cfg_if! { if #[cfg(doc)] {} }
cfg_select! { unix => {} }
use core::cfg as other;
fn cfg(mode: u8) {}
fn b() { cfg(mode, false); self.cfg(mode); cfg(); }
"##;
        let listed: Vec<(usize, String, bool)> = cfg_uses(source)
            .expect("balanced source")
            .into_iter()
            .map(|found| (found.line, found.text, found.predicate.is_some()))
            .collect();
        let expected = [
            (1, "cfg(unix)", true),
            (2, "cfg_attr(windows, ..)", true),
            (2, "cfg(test)", true),
            (5, "cfg(target_os = \"linux\")", true),
            (6, "cfg!(target_os = \"macos\")", true),
            (9, "cfg(target_os = $os)", false),
            (10, "cfg", false),
            (11, "cfg(all(unix, test))", true),
            (15, "cfg(windows)", true),
            (16, "cfg(doc)", true),
            (17, "cfg_select!", false),
            (18, "cfg", false),
        ];
        let expected: Vec<_> = expected.map(|(line, text, read)| (line, text.to_owned(), read)).into();
        assert_eq!(listed, expected);
        assert_eq!(cfg_uses("fn a() {\n    (\n}"), Err(3));
    }
}
