//! Corpus guard: no archive-executed target may resolve a path at compile time.
//!
//! Every hosted L1, L2, browser, and WSL2 cell runs binaries a *different* job
//! compiled, extracted somewhere the producer never wrote, against a checkout at
//! a different absolute path. `env!("CARGO_MANIFEST_DIR")` and
//! `env!("CARGO_BIN_EXE_…")` freeze the producer's directories into the binary,
//! so a test that reads either is green on every machine that builds it and red
//! only on the consumer. `biscuit_test_harness::manifest_dir!` and
//! `biscuit_test_harness::bin_exe!` ask the environment first —
//! `--workspace-remap` and `NEXTEST_BIN_EXE_*` are what the consumer rewrites.
//!
//! [`ALLOWED`] is the complete set of files that may still bake a path in, each
//! with the reason it is not archive-executed; an entry that matches no live
//! site fails too, so the list burns down instead of becoming a grandfather
//! table.
//!
//! ## Token awareness
//!
//! Source is lexed once into identifiers, puncts, and string literals. Line and
//! block comments (nested included) are dropped, and a string literal is one
//! opaque token, so `env!("CARGO_MANIFEST_DIR")` written in prose or held in a
//! fixture corpus is not an invocation and is not reported. A real invocation is
//! matched as the token sequence `env` `!` `(` *string* `)`, which makes
//! whitespace and line breaks inside the call irrelevant.
//!
//! The hosted-root literal check is deliberately the opposite: it runs as its
//! own pass over string-literal tokens, because a baked
//! `"/home/runner/work/…"` path *is* a string literal. No runtime-fallback
//! recognition can suppress it.
//!
//! ## Recognized runtime-first fallback shapes
//!
//! `biscuit_test_harness::manifest_dir!()` / `bin_exe!()` remain the preferred
//! spelling. An inline fallback is *tolerated* when the compile-time value is
//! the fallback of the same runtime-first expression — and only for that one
//! occurrence. This is pattern matching over a closed set of shapes, not data
//! flow analysis; anything outside the set is reported with the shared macro as
//! the remedy rather than granted a file-wide exemption.
//!
//! Two tails are accepted wherever a tail appears below:
//!
//! ```text
//! T1: .map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("<VAR>")))
//! T2: .map_or_else(|| PathBuf::from(env!("<VAR>")), PathBuf::from)
//! ```
//!
//! The manifest shapes, where `<v>` is any single binding used consistently and
//! `var_os` / `PathBuf` may carry any leading path (`std::env::var_os`, …):
//!
//! ```text
//! M1: var_os("CARGO_MANIFEST_DIR").filter(|<v>| !<v>.is_empty()) <T1>
//! M2: var_os("CARGO_MANIFEST_DIR").filter(|<v>| !<v>.is_empty()) <T2>
//! ```
//!
//! The binary shapes, which must name the *same* target in all three places and
//! must try nextest's variable first, matching
//! [`biscuit_test_harness::bin_exe!`]'s resolution order:
//!
//! ```text
//! B1: var_os("NEXTEST_BIN_EXE_<mangled>").filter(|<v>| !<v>.is_empty())
//!         .or_else(|| var_os("CARGO_BIN_EXE_<name>").filter(|<w>| !<w>.is_empty()))
//!         <T1>
//! B2: … the same head, with <T2>
//! ```
//!
//! `<mangled>` is `<name>` with `-` replaced by `_`. The `env!` literal must be
//! `CARGO_BIN_EXE_<name>` verbatim.
//!
//! The empty-value rejection is part of every shape on purpose: an exported but
//! empty variable is how a shell spells "unset", and a shape that accepts it
//! disagrees with the shared helpers.
//!
//! ## Scope
//!
//! Every [`scan`] covers the full eligible tree under the checkout it is
//! given; no caller can narrow it. Selecting *when* the guard runs is the CI
//! planner's job and never changes *what* a run checks.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// A file that may still bake a path in, and the reason it is not
/// archive-executed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AllowEntry {
    /// Repository-relative, `/`-separated.
    pub file: &'static str,
    /// Why this file is never run from an archive. Must not be empty.
    pub reason: &'static str,
}

/// The complete exemption list. See [`allowlist_problems`] for what keeps it
/// honest.
pub const ALLOWED: &[AllowEntry] = &[
    AllowEntry {
        file: "biscuit-test-harness/src/bin_exe.rs",
        reason: "defines the runtime lookups; the compile-time value is their documented fallback",
    },
    AllowEntry {
        file: "darkmatter/cli/src/commands/schema/about.rs",
        reason: "`include_str!` embeds the bytes at compile time, so the archived binary carries \
                 the document and opens no path at run time",
    },
    AllowEntry {
        file: "biscuit-icon/lib/src/bin/populate_assets.rs",
        reason: "dev-only `just populate-assets` bin with no test module; it regenerates \
                 committed assets from the checkout it is run in",
    },
    AllowEntry {
        file: "unchained-ai/gen/src/main.rs",
        reason: "`default_output_dir` for the manually-run `gen-models` bin; unreachable from \
                 that bin's own test module and from every test target",
    },
    AllowEntry {
        file: "unchained-ai/gen/src/bin/emit_catalog.rs",
        reason: "same, for the manually-run `emit-catalog` bin: it writes generated source back \
                 into the checkout it was launched from",
    },
    AllowEntry {
        file: "biscuit-visualized/bench/src/baseline.rs",
        reason: "non-member `biscuit-visualized-bench` crate (its own `[workspace]`), built and \
                 run only by `just bench` from the checkout, never archived or run in CI",
    },
    AllowEntry {
        file: "biscuit-visualized/bench/src/corpus.rs",
        reason: "non-member `biscuit-visualized-bench` crate (its own `[workspace]`), built and \
                 run only by `just bench` from the checkout, never archived or run in CI",
    },
    AllowEntry {
        file: "biscuit-visualized/bench/src/main.rs",
        reason: "non-member `biscuit-visualized-bench` crate (its own `[workspace]`), built and \
                 run only by `just bench` from the checkout, never archived or run in CI",
    },
    AllowEntry {
        file: "biscuit-visualized/bench/tests/wiring.rs",
        reason: "non-member `biscuit-visualized-bench` crate (its own `[workspace]`), built and \
                 run only by `just bench` from the checkout, never archived or run in CI",
    },
];

/// Directories that are never archive-executed, and why.
///
/// Matched against any path component, so `examples` excludes every package's.
pub const SKIPPED_DIRS: &[(&str, &str)] = &[
    ("target", "build output"),
    (".git", "not source"),
    ("node_modules", "not Rust"),
    (".gitnexus", "index, not source"),
    (
        "scripts",
        "`repo-deps` runs from an archive like every other member, but its baked \
         `CARGO_MANIFEST_DIR` sites resolve on every hosted native consumer because those \
         share the producer's checkout path; `ci-rollup-tests.rs::repo_root` already falls \
         back to the run-time checkout, and the rest are the WSL2 leg's problem, not a \
         pull request's",
    ),
    (
        "examples",
        "examples are not test targets and nextest does not archive them",
    ),
    (
        "fuzz",
        "fuzz targets run on nightly from the checkout that built them",
    ),
    (
        "features",
        "feature specs; their spike crates are not workspace members and are never archived",
    ),
    (
        "fixes",
        "fix specs; their spike crates are not workspace members and are never archived",
    ),
];

/// The guard's own sources, excluded by exact repository-relative path.
///
/// Exclusion by basename suffix would also drop an unrelated package's file of
/// the same name. Each entry is here because it must be free to *spell* the
/// forbidden forms; the token-aware matcher already ignores the ones that live
/// in comments and string literals, so this is defense in depth for a future
/// edit that writes one as real code.
pub const GUARD_OWN_SOURCES: &[(&str, &str)] = &[
    (
        "tools/test-toolkit/src/archive_guard.rs",
        "the matcher: its constants and documentation name every form it hunts",
    ),
    (
        "tools/test-toolkit/src/archive_guard/matcher_tests.rs",
        "the matcher's fixture corpus is built out of the forbidden forms",
    ),
    (
        "tools/test-toolkit/tests/archive_path_guard.rs",
        "the driver, which quotes the forms in its failure diagnostics",
    ),
];

/// A hosted runner's workspace root, which names the producer and nothing else.
///
/// Deliberately the only absolute-path form checked. `"/Users/…"` and
/// `"/Volumes/…"` are overwhelmingly synthetic *inputs* to pure path functions
/// (`document_within_workspace("/Users/ken/repo/x.md", …)`) rather than lookups,
/// and no textual rule separates the two; a check that flagged them would be
/// suppressed rather than obeyed. A baked producer path that survives this
/// guard is caught instead by the relocation fixtures in
/// `scripts/ci-build-archive-tests.rs`, which run with that path deleted.
pub const HOSTED_ROOT: &str = "/home/runner/work/";

const MANIFEST_VAR: &str = "CARGO_MANIFEST_DIR";
const BIN_EXE_PREFIX: &str = "CARGO_BIN_EXE_";
const NEXTEST_BIN_EXE_PREFIX: &str = "NEXTEST_BIN_EXE_";

const MANIFEST_REMEDY: &str = "use `biscuit_test_harness::manifest_dir!()`";
const BIN_EXE_REMEDY: &str = "use `biscuit_test_harness::bin_exe!(\"<bin>\")`";
const HOSTED_ROOT_REMEDY: &str = "an absolute path to this host's checkout resolves nowhere else; \
                                  build it from a runtime-resolved root";

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Anything that stops the guard from answering its question.
///
/// Every variant is a hard failure: a scan that could not read its inputs is
/// never reported as a pass.
#[derive(Debug)]
pub enum GuardError {
    /// A directory that exists could not be listed.
    ReadDir {
        /// The directory, as the scan reached it.
        path: PathBuf,
        /// The underlying failure.
        source: io::Error,
    },
    /// A file that exists could not be read.
    ReadFile {
        /// The file, as the scan reached it.
        path: PathBuf,
        /// The underlying failure.
        source: io::Error,
    },
    /// A path could not be inspected, so the scan cannot say what it is.
    ///
    /// Distinct from a path that is simply absent: discovery skips a vanished
    /// entry, and every other stat failure lands here.
    Inspect {
        /// The path, as the scan reached it.
        path: PathBuf,
        /// The underlying failure.
        source: io::Error,
    },
}

impl fmt::Display for GuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ReadDir { path, source } => write!(
                f,
                "archive-path guard could not list `{}`: {source}. \
                 Fix the permissions or remove the directory; the guard will not \
                 report a pass it could not verify.",
                path.display()
            ),
            Self::ReadFile { path, source } => write!(
                f,
                "archive-path guard could not read `{}`: {source}. \
                 Fix the permissions or remove the file; the guard will not \
                 report a pass it could not verify.",
                path.display()
            ),
            Self::Inspect { path, source } => write!(
                f,
                "archive-path guard could not inspect `{}`: {source}. \
                 Fix the permissions or remove the entry; the guard will not \
                 report a pass it could not verify.",
                path.display()
            ),
        }
    }
}

impl std::error::Error for GuardError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::ReadDir { source, .. }
            | Self::ReadFile { source, .. }
            | Self::Inspect { source, .. } => Some(source),
        }
    }
}

// ---------------------------------------------------------------------------
// Results
// ---------------------------------------------------------------------------

/// One compile-time path form that does not survive relocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// Repository-relative, `/`-separated.
    pub file: String,
    /// 1-based line of the offending token.
    pub line: usize,
    /// What to write instead.
    pub remedy: &'static str,
}

impl fmt::Display for Violation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "  {}:{} — {}", self.file, self.line, self.remedy)
    }
}

/// What a scan looked at and what it found.
#[derive(Debug, Clone)]
pub struct ScanReport {
    /// Eligible files the scan covered, including those the tokenization
    /// prefilter or Git's needle search rejected unread by the matcher: this
    /// measures coverage, not tokenized files. Zero is a valid result for an
    /// empty tree; the real-checkout driver is what refuses it.
    pub files_checked: usize,
    /// Every violation, ordered by file then line.
    pub violations: Vec<Violation>,
}

impl ScanReport {
    /// The one-line summary the driver prints; nextest hides a passing test's
    /// output, so this is the only place a run's coverage is visible.
    #[must_use]
    pub fn summary(&self) -> String {
        format!(
            "archive-path guard: mode=full-tree files-checked={} violations={}",
            self.files_checked,
            self.violations.len(),
        )
    }
}

// ---------------------------------------------------------------------------
// Lexer
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
enum Kind {
    Ident(String),
    Punct(char),
    /// The inner text of a string literal, verbatim — escapes are *not*
    /// resolved, which is enough for the fixed variable names and the hosted
    /// root prefix this guard matches.
    Str(String),
    /// Numbers, char literals, lifetimes: matched by nothing, kept so a
    /// pattern cannot accidentally step over one.
    Other,
}

#[derive(Debug, Clone)]
struct Tok {
    kind: Kind,
    line: usize,
}

const fn is_ident_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte >= 0x80
}

const fn is_ident_continue(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

fn line_starts(source: &str) -> Vec<usize> {
    let mut starts = vec![0usize];
    starts.extend(
        source
            .bytes()
            .enumerate()
            .filter(|(_, byte)| *byte == b'\n')
            .map(|(at, _)| at + 1),
    );
    starts
}

fn line_of(starts: &[usize], offset: usize) -> usize {
    match starts.binary_search(&offset) {
        Ok(index) => index + 1,
        Err(index) => index,
    }
}

/// Index just past the closing quote of a `"`-delimited literal whose body
/// starts at `from`, plus that body.
fn scan_quoted(bytes: &[u8], from: usize) -> (usize, String) {
    let mut at = from;
    while at < bytes.len() {
        match bytes[at] {
            b'\\' => at += 2,
            b'"' => {
                let body = String::from_utf8_lossy(&bytes[from..at]).into_owned();
                return (at + 1, body);
            }
            _ => at += 1,
        }
    }
    (bytes.len(), String::from_utf8_lossy(&bytes[from..]).into_owned())
}

/// Index just past a raw string whose hash run (or opening quote) starts at
/// `from`, plus its body.
fn scan_raw(bytes: &[u8], from: usize) -> (usize, String) {
    let mut at = from;
    let mut hashes = 0usize;
    while bytes.get(at) == Some(&b'#') {
        hashes += 1;
        at += 1;
    }
    if bytes.get(at) != Some(&b'"') {
        // Not a raw string after all (`r` used as an identifier).
        return (from, String::new());
    }
    at += 1;
    let body_start = at;
    while at < bytes.len() {
        if bytes[at] == b'"' && bytes[at + 1..].iter().take(hashes).all(|b| *b == b'#') {
            let closes = bytes.len() - (at + 1) >= hashes;
            if closes {
                let body = String::from_utf8_lossy(&bytes[body_start..at]).into_owned();
                return (at + 1 + hashes, body);
            }
        }
        at += 1;
    }
    (
        bytes.len(),
        String::from_utf8_lossy(&bytes[body_start..]).into_owned(),
    )
}

/// Index just past a `/* … */` comment starting at `from`, honoring nesting.
fn scan_block_comment(bytes: &[u8], from: usize) -> usize {
    let mut at = from + 2;
    let mut depth = 1usize;
    while at < bytes.len() {
        if bytes[at] == b'/' && bytes.get(at + 1) == Some(&b'*') {
            depth += 1;
            at += 2;
        } else if bytes[at] == b'*' && bytes.get(at + 1) == Some(&b'/') {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += 1;
        }
    }
    bytes.len()
}

/// Index just past a char literal or lifetime whose `'` sits at `from`.
fn scan_char_or_lifetime(bytes: &[u8], from: usize) -> usize {
    let mut at = from + 1;
    if bytes.get(at) == Some(&b'\\') {
        at += 1;
        while at < bytes.len() && bytes[at] != b'\'' {
            at += 1;
        }
        return (at + 1).min(bytes.len());
    }
    // A char literal is one scalar value followed by `'`; anything else is a
    // lifetime, whose name is an ordinary identifier.
    let width = match bytes.get(at) {
        None => return at,
        Some(byte) if *byte < 0x80 => 1,
        Some(byte) if *byte < 0xE0 => 2,
        Some(byte) if *byte < 0xF0 => 3,
        Some(_) => 4,
    };
    if bytes.get(at + width) == Some(&b'\'') {
        return at + width + 1;
    }
    while at < bytes.len() && is_ident_continue(bytes[at]) {
        at += 1;
    }
    at
}

fn tokenize(source: &str) -> Vec<Tok> {
    let bytes = source.as_bytes();
    let starts = line_starts(source);
    let mut toks = Vec::new();
    let mut at = 0usize;

    while at < bytes.len() {
        let byte = bytes[at];
        let start = at;
        match byte {
            b' ' | b'\t' | b'\r' | b'\n' => {
                at += 1;
            }
            b'/' if bytes.get(at + 1) == Some(&b'/') => {
                while at < bytes.len() && bytes[at] != b'\n' {
                    at += 1;
                }
            }
            b'/' if bytes.get(at + 1) == Some(&b'*') => {
                at = scan_block_comment(bytes, at);
            }
            b'"' => {
                let (next, body) = scan_quoted(bytes, at + 1);
                at = next;
                toks.push(Tok {
                    kind: Kind::Str(body),
                    line: line_of(&starts, start),
                });
            }
            b'\'' => {
                at = scan_char_or_lifetime(bytes, at);
                toks.push(Tok {
                    kind: Kind::Other,
                    line: line_of(&starts, start),
                });
            }
            b'0'..=b'9' => {
                at += 1;
                while at < bytes.len()
                    && (is_ident_continue(bytes[at])
                        || (bytes[at] == b'.'
                            && bytes.get(at + 1).is_some_and(u8::is_ascii_digit)))
                {
                    at += 1;
                }
                toks.push(Tok {
                    kind: Kind::Other,
                    line: line_of(&starts, start),
                });
            }
            _ if is_ident_start(byte) => {
                while at < bytes.len() && is_ident_continue(bytes[at]) {
                    at += 1;
                }
                let name = &source[start..at];
                let line = line_of(&starts, start);
                let next = bytes.get(at).copied();
                if matches!(name, "r" | "br" | "cr" | "rb") && matches!(next, Some(b'#' | b'"')) {
                    let (end, body) = scan_raw(bytes, at);
                    if end > at {
                        at = end;
                        toks.push(Tok {
                            kind: Kind::Str(body),
                            line,
                        });
                        continue;
                    }
                }
                if matches!(name, "b" | "c") && next == Some(b'"') {
                    let (end, body) = scan_quoted(bytes, at + 1);
                    at = end;
                    toks.push(Tok {
                        kind: Kind::Str(body),
                        line,
                    });
                    continue;
                }
                if name == "b" && next == Some(b'\'') {
                    at = scan_char_or_lifetime(bytes, at);
                    toks.push(Tok {
                        kind: Kind::Other,
                        line,
                    });
                    continue;
                }
                toks.push(Tok {
                    kind: Kind::Ident(name.to_owned()),
                    line,
                });
            }
            _ => {
                at += 1;
                toks.push(Tok {
                    kind: Kind::Punct(byte as char),
                    line: line_of(&starts, start),
                });
            }
        }
    }

    toks
}

// ---------------------------------------------------------------------------
// Matcher
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FormKind {
    ManifestDir,
    BinExe,
}

impl FormKind {
    const fn remedy(self) -> &'static str {
        match self {
            Self::ManifestDir => MANIFEST_REMEDY,
            Self::BinExe => BIN_EXE_REMEDY,
        }
    }
}

#[derive(Debug, Clone)]
struct Occurrence {
    /// Index of the `env` identifier token, which is how a recognized fallback
    /// shape names the occurrence it exempts.
    token: usize,
    line: usize,
    kind: FormKind,
}

struct Cur<'a> {
    toks: &'a [Tok],
    at: usize,
}

impl<'a> Cur<'a> {
    fn new(toks: &'a [Tok], at: usize) -> Self {
        Self { toks, at }
    }

    fn punct(&mut self, ch: char) -> Option<()> {
        match self.toks.get(self.at)?.kind {
            Kind::Punct(found) if found == ch => {
                self.at += 1;
                Some(())
            }
            _ => None,
        }
    }

    fn ident(&mut self, name: &str) -> Option<()> {
        match &self.toks.get(self.at)?.kind {
            Kind::Ident(found) if found == name => {
                self.at += 1;
                Some(())
            }
            _ => None,
        }
    }

    fn any_ident(&mut self) -> Option<&'a str> {
        let toks = self.toks;
        match &toks.get(self.at)?.kind {
            Kind::Ident(found) => {
                self.at += 1;
                Some(found.as_str())
            }
            _ => None,
        }
    }

    fn str_lit(&mut self) -> Option<&'a str> {
        let toks = self.toks;
        match &toks.get(self.at)?.kind {
            Kind::Str(body) => {
                self.at += 1;
                Some(body.as_str())
            }
            _ => None,
        }
    }

    /// A `::`-joined path whose trailing segments are exactly `tail`.
    ///
    /// Lets the recognized shapes accept `std::env::var_os`, `env::var_os`, and
    /// a bare imported `var_os` without enumerating them.
    fn path_ending(&mut self, tail: &[&str]) -> Option<()> {
        let save = self.at;
        if self.punct(':').is_none() || self.punct(':').is_none() {
            self.at = save;
        }
        let Some(first) = self.any_ident() else {
            self.at = save;
            return None;
        };
        let mut segments = vec![first];
        loop {
            let mark = self.at;
            let joined = self.punct(':').and_then(|()| self.punct(':'));
            match joined.and_then(|()| self.any_ident()) {
                Some(segment) => segments.push(segment),
                None => {
                    self.at = mark;
                    break;
                }
            }
        }
        if segments.len() >= tail.len() && segments[segments.len() - tail.len()..] == *tail {
            Some(())
        } else {
            self.at = save;
            None
        }
    }

    /// `env!("…")`, yielding the `env` token index and the literal.
    fn env_macro(&mut self) -> Option<(usize, &'a str)> {
        let token = self.at;
        self.ident("env")?;
        self.punct('!')?;
        self.punct('(')?;
        let literal = self.str_lit()?;
        self.punct(')')?;
        Some((token, literal))
    }

    /// `[path::]var_os("…")`, yielding the variable name.
    fn var_os_read(&mut self) -> Option<&'a str> {
        self.path_ending(&["var_os"])?;
        self.punct('(')?;
        let name = self.str_lit()?;
        self.punct(')')?;
        Some(name)
    }

    /// `.filter(|v| !v.is_empty())` — the empty-value rejection every
    /// recognized shape requires, with the binding used consistently.
    fn nonempty_filter(&mut self) -> Option<()> {
        self.punct('.')?;
        self.ident("filter")?;
        self.punct('(')?;
        self.punct('|')?;
        let binding = self.any_ident()?;
        self.punct('|')?;
        self.punct('!')?;
        let used = self.any_ident()?;
        if used != binding {
            return None;
        }
        self.punct('.')?;
        self.ident("is_empty")?;
        self.punct('(')?;
        self.punct(')')?;
        self.punct(')')
    }
}

/// `PathBuf::from(env!("…"))`.
fn path_buf_from_env(cur: &mut Cur<'_>) -> Option<(usize, String)> {
    cur.path_ending(&["PathBuf", "from"])?;
    cur.punct('(')?;
    let (token, literal) = cur.env_macro()?;
    let literal = literal.to_owned();
    cur.punct(')')?;
    Some((token, literal))
}

/// Tail T1: `.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("…")))`.
fn unwrap_or_else_tail(cur: &mut Cur<'_>) -> Option<(usize, String)> {
    cur.punct('.')?;
    cur.ident("map")?;
    cur.punct('(')?;
    cur.path_ending(&["PathBuf", "from"])?;
    cur.punct(')')?;
    cur.punct('.')?;
    cur.ident("unwrap_or_else")?;
    cur.punct('(')?;
    cur.punct('|')?;
    cur.punct('|')?;
    let found = path_buf_from_env(cur)?;
    cur.punct(')')?;
    Some(found)
}

/// Tail T2: `.map_or_else(|| PathBuf::from(env!("…")), PathBuf::from)`.
fn map_or_else_tail(cur: &mut Cur<'_>) -> Option<(usize, String)> {
    cur.punct('.')?;
    cur.ident("map_or_else")?;
    cur.punct('(')?;
    cur.punct('|')?;
    cur.punct('|')?;
    let found = path_buf_from_env(cur)?;
    cur.punct(',')?;
    cur.path_ending(&["PathBuf", "from"])?;
    cur.punct(')')?;
    Some(found)
}

fn compile_time_tail(cur: &mut Cur<'_>) -> Option<(usize, String)> {
    let save = cur.at;
    if let Some(found) = unwrap_or_else_tail(cur) {
        return Some(found);
    }
    cur.at = save;
    if let Some(found) = map_or_else_tail(cur) {
        return Some(found);
    }
    cur.at = save;
    None
}

/// Shapes M1/M2 starting at `at`, yielding the `env` token they exempt.
fn manifest_fallback(toks: &[Tok], at: usize) -> Option<usize> {
    let mut cur = Cur::new(toks, at);
    if cur.var_os_read()? != MANIFEST_VAR {
        return None;
    }
    cur.nonempty_filter()?;
    let (token, literal) = compile_time_tail(&mut cur)?;
    (literal == MANIFEST_VAR).then_some(token)
}

/// Shapes B1/B2 starting at `at`, yielding the `env` token they exempt.
fn bin_exe_fallback(toks: &[Tok], at: usize) -> Option<usize> {
    let mut cur = Cur::new(toks, at);
    let mangled = cur
        .var_os_read()?
        .strip_prefix(NEXTEST_BIN_EXE_PREFIX)?
        .to_owned();
    cur.nonempty_filter()?;

    cur.punct('.')?;
    cur.ident("or_else")?;
    cur.punct('(')?;
    cur.punct('|')?;
    cur.punct('|')?;
    let name = cur.var_os_read()?.strip_prefix(BIN_EXE_PREFIX)?.to_owned();
    cur.nonempty_filter()?;
    cur.punct(')')?;

    // The nextest variable is the same target with hyphens made underscores;
    // a mismatch means this expression proves nothing about the baked path.
    if name.replace('-', "_") != mangled {
        return None;
    }

    let (token, literal) = compile_time_tail(&mut cur)?;
    (literal == format!("{BIN_EXE_PREFIX}{name}")).then_some(token)
}

fn occurrences(toks: &[Tok]) -> Vec<Occurrence> {
    let mut found = Vec::new();
    for at in 0..toks.len() {
        let mut cur = Cur::new(toks, at);
        let Some((token, literal)) = cur.env_macro() else {
            continue;
        };
        let kind = if literal == MANIFEST_VAR {
            FormKind::ManifestDir
        } else if literal.starts_with(BIN_EXE_PREFIX) {
            FormKind::BinExe
        } else {
            continue;
        };
        found.push(Occurrence {
            token,
            line: toks[token].line,
            kind,
        });
    }
    found
}

fn exempted(toks: &[Tok]) -> BTreeSet<usize> {
    let mut exempt = BTreeSet::new();
    for at in 0..toks.len() {
        if let Some(token) = manifest_fallback(toks, at) {
            exempt.insert(token);
        }
        if let Some(token) = bin_exe_fallback(toks, at) {
            exempt.insert(token);
        }
    }
    exempt
}

/// Whether `source` contains a variable name some form's `env!` literal needs.
///
/// A [`Kind::Str`] body is the literal's raw source text (escapes are not
/// decoded), so a form whose literal is [`MANIFEST_VAR`] or starts with
/// [`BIN_EXE_PREFIX`] — and a literal starting with [`HOSTED_ROOT`] — can only
/// occur in a file containing that text verbatim. Most eligible files contain
/// none, and skipping their tokenization is most of a full-tree scan's cost.
fn spells_a_form_variable(source: &str) -> bool {
    source.contains(MANIFEST_VAR) || source.contains(BIN_EXE_PREFIX)
}

/// Every compile-time path form in `source`, whether or not it sits in a
/// recognized runtime-first expression.
///
/// This is the input to exemption maintenance: a file whose only occurrence is
/// a *safe* fallback still has a live form, so validating [`ALLOWED`] against
/// the filtered violation list would declare the harness's own implementation
/// stale.
fn raw_forms(source: &str) -> Vec<(usize, FormKind)> {
    if !spells_a_form_variable(source) {
        return Vec::new();
    }
    occurrences(&tokenize(source))
        .into_iter()
        .map(|found| (found.line, found.kind))
        .collect()
}

/// Every violation in `source`: raw forms minus the recognized safe fallbacks,
/// plus the independent hosted-root literal check.
fn violations_in(source: &str) -> Vec<(usize, &'static str)> {
    if !spells_a_form_variable(source) && !source.contains(HOSTED_ROOT) {
        return Vec::new();
    }
    let toks = tokenize(source);
    let exempt = exempted(&toks);

    let mut found: Vec<(usize, &'static str)> = occurrences(&toks)
        .into_iter()
        .filter(|occurrence| !exempt.contains(&occurrence.token))
        .map(|occurrence| (occurrence.line, occurrence.kind.remedy()))
        .collect();

    // Independent pass: a baked hosted-root path is a string literal, so no
    // runtime-fallback recognition may suppress it.
    found.extend(toks.iter().filter_map(|tok| match &tok.kind {
        Kind::Str(body) if body.starts_with(HOSTED_ROOT) => Some((tok.line, HOSTED_ROOT_REMEDY)),
        _ => None,
    }));

    found.sort_by_key(|(line, _)| *line);
    found
}

// ---------------------------------------------------------------------------
// Scanner
// ---------------------------------------------------------------------------

/// The repository root, found by walking up from the calling crate's manifest.
///
/// ## Panics
///
/// Panics when no ancestor holds `just/devops.just`, which means the guard is
/// running somewhere that is not a checkout of this repository.
#[must_use]
pub fn repo_root() -> PathBuf {
    biscuit_test_harness::manifest_dir!()
        .ancestors()
        .find(|dir| dir.join("just").join("devops.just").is_file())
        .map(Path::to_path_buf)
        .expect("could not locate the repo root")
}

/// Whether a repository-relative path is in the guard's scan domain.
///
/// The one policy shared by discovery and (by contract) the CI planner's
/// selection rule.
#[must_use]
pub fn is_eligible(relative: &str) -> bool {
    if !relative.ends_with(".rs") {
        return false;
    }
    // A build script runs on the producer, where the compile-time value is the
    // only correct answer.
    if relative.rsplit('/').next() == Some("build.rs") {
        return false;
    }
    if GUARD_OWN_SOURCES.iter().any(|(own, _)| *own == relative) {
        return false;
    }
    !relative
        .split('/')
        .any(|component| SKIPPED_DIRS.iter().any(|(skip, _)| *skip == component))
}

fn relative(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Every eligible `.rs` file under `root`, sorted.
///
/// Directory symlinks that leave the checkout are not followed and symlink
/// cycles terminate: both are decided on *canonicalized* paths, never on the
/// spelling, because macOS's `/tmp` is itself a symlink and Windows
/// canonicalization yields `\\?\` prefixes.
///
/// ## Errors
///
/// Returns [`GuardError::ReadDir`] naming the directory when one that exists
/// cannot be listed, and [`GuardError::Inspect`] when a listed entry's type or
/// a symlink's target cannot be read, or `root` itself cannot be resolved. A
/// listed file is not opened here; [`scan`] reports one it cannot read. A
/// scan that could not read its inputs is never a pass.
pub fn collect_rust_files(root: &Path) -> Result<Vec<PathBuf>, GuardError> {
    Ok(eligible_files(root)?
        .into_iter()
        .map(|(path, _)| path)
        .collect())
}

/// [`collect_rust_files`], each path paired with whether its working-tree
/// entry is itself a symlink. The flag comes from the directory listing the
/// walk already made, so it costs no extra stat.
fn eligible_files(root: &Path) -> Result<Vec<(PathBuf, bool)>, GuardError> {
    let boundary = canonical_root(root)?;
    let mut visited = BTreeSet::new();
    let mut out = Vec::new();
    walk(root, boundary.clone(), root, &boundary, &mut visited, &mut out)?;
    out.sort();
    Ok(out)
}

/// The checkout boundary every containment decision is made against.
///
/// Canonicalized, and a failure to canonicalize is fatal: a boundary that fell
/// back to the spelling would compare unequal to every canonical path under it
/// on macOS, where `/tmp` is a symlink, and on Windows, where canonicalization
/// yields a `\\?\` prefix — which silently turns containment into a check that
/// nothing can pass or, worse, one that admits a path from outside.
fn canonical_root(root: &Path) -> Result<PathBuf, GuardError> {
    fs::canonicalize(root).map_err(|source| GuardError::Inspect {
        path: root.to_path_buf(),
        source,
    })
}

/// `canonical` is `dir`'s canonical path. Only a symlink (on Windows, any
/// name-surrogate reparse point, junctions included) is canonicalized and
/// stat'd through: a real directory's canonical path is its parent's plus its
/// name, and the entry's own type comes from the directory listing. A stat or
/// canonicalization per entry made a full-tree scan several seconds slower on
/// native Windows, where each one opens a handle.
fn walk(
    dir: &Path,
    canonical: PathBuf,
    root: &Path,
    boundary: &Path,
    visited: &mut BTreeSet<PathBuf>,
    out: &mut Vec<(PathBuf, bool)>,
) -> Result<(), GuardError> {
    if !canonical.starts_with(boundary) || !visited.insert(canonical.clone()) {
        return Ok(());
    }

    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        // A directory that vanished between listing and descent is not a
        // readable directory the guard is refusing to check. Every other
        // failure is one, and a permission error is not an empty directory.
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(source) => {
            return Err(GuardError::ReadDir {
                path: dir.to_path_buf(),
                source,
            });
        }
    };

    for entry in entries {
        let entry = entry.map_err(|source| GuardError::ReadDir {
            path: dir.to_path_buf(),
            source,
        })?;
        let path = entry.path();
        let name = entry.file_name();
        let listed = entry.file_type().map_err(|source| GuardError::Inspect {
            path: path.clone(),
            source,
        })?;

        let (is_dir, child_canonical) = if listed.is_symlink() {
            let kind = match fs::metadata(&path) {
                Ok(kind) => kind,
                // A broken symlink names nothing that could be scanned.
                Err(source) if source.kind() == io::ErrorKind::NotFound => continue,
                Err(source) => return Err(GuardError::Inspect { path, source }),
            };
            if kind.is_dir() {
                match fs::canonicalize(&path) {
                    Ok(resolved) => (true, Some(resolved)),
                    Err(source) if source.kind() == io::ErrorKind::NotFound => continue,
                    Err(source) => return Err(GuardError::Inspect { path, source }),
                }
            } else {
                (false, None)
            }
        } else {
            (listed.is_dir(), None)
        };

        if is_dir {
            if SKIPPED_DIRS
                .iter()
                .any(|(skip, _)| *skip == name.to_string_lossy())
            {
                continue;
            }
            let child_canonical = child_canonical.unwrap_or_else(|| canonical.join(&name));
            walk(&path, child_canonical, root, boundary, visited, out)?;
        } else if is_eligible(&relative(root, &path)) {
            out.push((path, listed.is_symlink()));
        }
    }

    Ok(())
}

fn read_source(path: &Path) -> Result<String, GuardError> {
    fs::read_to_string(path).map_err(|source| GuardError::ReadFile {
        path: path.to_path_buf(),
        source,
    })
}

/// Scan the full eligible tree under `root` and report what was checked and
/// what was found.
///
/// A regular, non-symlink file that `files_git_clears` reports free of every
/// needle counts as checked without being opened: Git grepped exactly its
/// working bytes, so it cannot hold a form or a hosted-root literal. Every
/// other file, symlinks included, is read.
///
/// ## Errors
///
/// Returns [`GuardError::ReadDir`], [`GuardError::ReadFile`], or
/// [`GuardError::Inspect`] naming the path when an existing directory or file
/// cannot be read or stat'd, or `root` itself cannot be resolved.
pub fn scan(root: &Path) -> Result<ScanReport, GuardError> {
    let cleared = files_git_clears(root);
    let mut report = ScanReport {
        files_checked: 0,
        violations: Vec::new(),
    };

    for (path, symlink) in eligible_files(root)? {
        let file = relative(root, &path);
        if !symlink && cleared.contains(&file) {
            report.files_checked += 1;
            continue;
        }
        let source = read_source(&path)?;
        // Counted before `violations_in`'s prefilter, which rejects most files
        // without tokenizing them; they were still checked.
        report.files_checked += 1;
        report
            .violations
            .extend(violations_in(&source).into_iter().map(|(line, remedy)| {
                Violation {
                    file: file.clone(),
                    line,
                    remedy,
                }
            }));
    }

    report.violations.sort_by(|left, right| {
        (&left.file, left.line, left.remedy).cmp(&(&right.file, right.line, right.remedy))
    });
    Ok(report)
}

/// Repository-relative paths of `.rs` files the index records as regular files
/// (mode `100644` or `100755`) and whose working-tree bytes `git grep` reports
/// free of every needle [`violations_in`] looks for; empty when Git cannot
/// answer (no repository, as in an extracted CI archive), which makes the scan
/// read every file.
///
/// The set says nothing about a path whose working-tree entry is a symlink,
/// even one the index records as regular (an unstaged typechange): `git grep`
/// does not read the pointed-to bytes. Callers must read such a path
/// themselves.
///
/// A test process's first open of each file costs about 0.8 ms on the native
/// Windows rig, which over this repository's ~6,000 eligible files was most of
/// the scan; one single-threaded `git grep` reads the same bytes faster. Only
/// entries `ls-files -v` tags `H` qualify: for assume-unchanged and
/// skip-worktree entries Git greps the index blob, not the working file. A
/// symlink (`120000`) or gitlink (`160000`) entry is never grepped at all, so
/// its absence from the matches proves nothing.
fn files_git_clears(root: &Path) -> BTreeSet<String> {
    const PATHSPECS: [&str; 1] = [":(glob)**/*.rs"];
    let paths = |output: Vec<u8>| -> Vec<String> {
        output
            .split(|&byte| byte == 0)
            .filter(|path| !path.is_empty())
            .map(|path| String::from_utf8_lossy(path).into_owned())
            .collect()
    };
    // `-v -s` prints `<tag> <mode> <object> <stage>\t<path>`.
    let Some(listed) = git_in(root, &["ls-files", "-z", "-v", "-s", "--"], &PATHSPECS) else {
        return BTreeSet::new();
    };
    // `grep.fullName` would print paths from the top of the repository
    // rather than relative to `root`, as `ls-files` does.
    let mut grep = vec![
        "-c",
        "grep.fullName=false",
        "grep",
        "--threads",
        "1",
        "--no-color",
        "--no-textconv",
        "-a",
        "-l",
        "-z",
        "-F",
    ];
    for needle in [MANIFEST_VAR, BIN_EXE_PREFIX, HOSTED_ROOT] {
        grep.extend(["-e", needle]);
    }
    grep.push("--");
    let Some(matching) = git_in(root, &grep, &PATHSPECS) else {
        return BTreeSet::new();
    };
    let matching: BTreeSet<String> = paths(matching).into_iter().collect();
    paths(listed)
        .into_iter()
        .filter_map(|entry| {
            let (stat, path) = entry.split_once('\t')?;
            let mut fields = stat.split(' ');
            let regular = fields.next() == Some("H")
                && matches!(fields.next(), Some("100644" | "100755"))
                && fields.nth(1) == Some("0");
            regular.then(|| path.to_owned())
        })
        .filter(|path| !matching.contains(path))
        .collect()
}

/// Stdout of `git <args> <pathspecs>` run in `root`, or `None` unless it exits
/// 0 or, for `grep`, 1 (no match). Inherited repository variables are dropped
/// so a hook's `GIT_DIR` cannot point the command elsewhere.
fn git_in(root: &Path, args: &[&str], pathspecs: &[&str]) -> Option<Vec<u8>> {
    let output = std::process::Command::new("git")
        .args(args)
        .args(pathspecs)
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("GIT_COMMON_DIR")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    match output.status.code() {
        Some(0) => Some(output.stdout),
        Some(1) if args.contains(&"grep") => Some(Vec::new()),
        _ => None,
    }
}

/// Files in the full eligible tree that spell a compile-time path form at all,
/// safe fallback or not.
///
/// Exemption maintenance runs against this rather than against [`scan`]'s
/// filtered violations: a valid runtime-first fallback is a live site that
/// produces no violation.
///
/// ## Errors
///
/// As [`scan`].
pub fn raw_live_form_files(root: &Path) -> Result<BTreeSet<String>, GuardError> {
    // A regular file Git clears holds none of the form variables `raw_forms`
    // needs, so skipping it changes no result; symlinks are always read. The
    // domain is still the full tree.
    let cleared = files_git_clears(root);
    let mut live = BTreeSet::new();
    for (path, symlink) in eligible_files(root)? {
        let file = relative(root, &path);
        if !symlink && cleared.contains(&file) {
            continue;
        }
        if !raw_forms(&read_source(&path)?).is_empty() {
            live.insert(file);
        }
    }
    Ok(live)
}

/// Everything wrong with an exemption list, one actionable line each.
///
/// Catches duplicates, empty reasons, entries whose file no longer exists
/// (deleted or renamed), and entries that match no live form.
#[must_use]
pub fn allowlist_problems(
    entries: &[AllowEntry],
    live: &BTreeSet<String>,
    root: &Path,
) -> Vec<String> {
    let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
    for entry in entries {
        *seen.entry(entry.file).or_default() += 1;
    }

    let mut problems = Vec::new();
    for (file, count) in &seen {
        if *count > 1 {
            problems.push(format!(
                "  {file} — listed {count} times; keep exactly one entry with one reason"
            ));
        }
    }

    for entry in entries {
        if entry.reason.trim().is_empty() {
            problems.push(format!(
                "  {} — has no reason; say why it is never archive-executed",
                entry.file
            ));
        }
        if !root.join(entry.file).is_file() {
            problems.push(format!(
                "  {} — names a file that no longer exists; if it was renamed, point the entry \
                 at the new path, and if it was deleted, delete the entry",
                entry.file
            ));
        } else if !live.contains(entry.file) {
            problems.push(format!(
                "  {} — no longer spells a compile-time path form and must be deleted",
                entry.file
            ));
        }
    }

    problems.sort();
    problems.dedup();
    problems
}

#[cfg(test)]
mod matcher_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    const SAFE_SITE: &str = r#"
use std::path::PathBuf;
fn fixture_root() -> PathBuf {
    std::env::var_os("CARGO_MANIFEST_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
}
"#;

    const UNSAFE_SITE: &str = r#"
use std::path::PathBuf;
fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}
"#;

    fn write(root: &Path, relative: &str, body: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("a relative path has a parent"))
            .expect("create fixture directory");
        fs::write(path, body).expect("write fixture");
    }

    #[test]
    fn one_scan_reports_every_violation_and_counts_every_eligible_file() {
        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "alpha/src/lib.rs", UNSAFE_SITE);
        write(
            tree.path(),
            "beta/tests/fixture.rs",
            "const ROOT: &str = \"/home/runner/work/repo\";\n",
        );
        // Holds no needle, so the prefilter rejects it untokenized; still checked.
        write(tree.path(), "clean/src/lib.rs", "fn main() {}\n");
        // Ineligible: neither is checked nor reported.
        write(tree.path(), "alpha/build.rs", UNSAFE_SITE);
        write(tree.path(), "alpha/examples/demo.rs", UNSAFE_SITE);

        let report = scan(tree.path()).expect("scan");

        let found: Vec<(&str, usize, &str)> = report
            .violations
            .iter()
            .map(|violation| (violation.file.as_str(), violation.line, violation.remedy))
            .collect();
        assert_eq!(
            found,
            [
                ("alpha/src/lib.rs", 4, MANIFEST_REMEDY),
                ("beta/tests/fixture.rs", 1, HOSTED_ROOT_REMEDY),
            ]
        );
        assert_eq!(report.files_checked, 3);
        assert_eq!(
            report.summary(),
            "archive-path guard: mode=full-tree files-checked=3 violations=2"
        );
    }

    #[test]
    fn an_empty_tree_is_a_successful_scan_of_zero_files() {
        let tree = TempDir::new().expect("temp tree");

        let report = scan(tree.path()).expect("an empty tree is not an error");

        assert_eq!(report.files_checked, 0);
        assert!(report.violations.is_empty());
        assert_eq!(
            report.summary(),
            "archive-path guard: mode=full-tree files-checked=0 violations=0"
        );
    }

    // `std::os::windows::fs::symlink_dir` needs Developer Mode or an elevated
    // process, which no CI runner here guarantees, so the two symlink fixtures
    // are built only where they can be built. The boundary decision they cover
    // is platform-independent: both compare canonicalized paths.
    #[test]
    #[cfg(unix)]
    fn a_directory_symlink_leaving_the_tree_is_not_followed() {
        let tree = TempDir::new().expect("temp tree");
        let outside = TempDir::new().expect("outside tree");
        write(tree.path(), "src/lib.rs", SAFE_SITE);
        write(outside.path(), "src/lib.rs", UNSAFE_SITE);
        std::os::unix::fs::symlink(outside.path(), tree.path().join("escape"))
            .expect("create escaping symlink");

        let report = scan(tree.path()).expect("scan");

        assert_eq!(report.files_checked, 1);
        assert!(report.violations.is_empty());
    }

    #[test]
    #[cfg(unix)]
    fn a_directory_symlink_cycle_terminates() {
        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "src/lib.rs", UNSAFE_SITE);
        std::os::unix::fs::symlink(tree.path(), tree.path().join("src/loop"))
            .expect("create cycle");

        let report = scan(tree.path()).expect("scan");

        assert_eq!(report.files_checked, 1);
    }

    #[test]
    #[cfg(unix)]
    fn an_unreadable_existing_file_is_an_error_naming_its_path() {
        use std::os::unix::fs::PermissionsExt;

        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "src/lib.rs", SAFE_SITE);
        let path = tree.path().join("src/lib.rs");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o000))
            .expect("drop read permission");

        let outcome = scan(tree.path());

        // Restore before asserting so the TempDir can always clean itself up.
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644))
            .expect("restore read permission");

        let err = outcome.expect_err("an unreadable file must not be silently skipped");
        assert!(matches!(err, GuardError::ReadFile { .. }));
        assert!(err.to_string().contains("src/lib.rs"));
    }

    #[test]
    #[cfg(unix)]
    fn an_unreadable_existing_directory_is_an_error_naming_its_path() {
        use std::os::unix::fs::PermissionsExt;

        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "locked/src/lib.rs", SAFE_SITE);
        let locked = tree.path().join("locked");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000))
            .expect("drop directory permission");

        let outcome = collect_rust_files(tree.path());

        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755))
            .expect("restore directory permission");

        let err = outcome.expect_err("an unlistable directory must not be silently skipped");
        assert!(matches!(err, GuardError::ReadDir { .. }));
        assert!(err.to_string().contains("locked"));
    }

    // Readable-but-not-searchable (`0o444`) is the one directory mode that
    // lets `read_dir` yield a name that cannot then be opened or stat'd. The
    // walk takes entry types from the listing, so the denial surfaces when the
    // scan reads the file (or, where the listing carries no type, when the
    // walk stats it). Windows has no mode bit separating list from traverse,
    // so this fixture is Unix-only by construction rather than for
    // convenience; the guarantee it covers is platform-independent.
    #[test]
    #[cfg(unix)]
    fn an_entry_that_cannot_be_inspected_is_an_error_naming_its_path() {
        use std::os::unix::fs::PermissionsExt;

        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "listable/hidden.rs", UNSAFE_SITE);
        let listable = tree.path().join("listable");
        fs::set_permissions(&listable, fs::Permissions::from_mode(0o444))
            .expect("drop search permission");

        // Root — and any filesystem that ignores the mode — can still stat the
        // child, so probe before asserting rather than claiming a denial the
        // host never produced.
        let denied = fs::metadata(listable.join("hidden.rs")).is_err();
        let outcome = denied.then(|| scan(tree.path()));

        fs::set_permissions(&listable, fs::Permissions::from_mode(0o755))
            .expect("restore search permission");

        let Some(outcome) = outcome else { return };
        let err = outcome.expect_err("an entry that cannot be inspected must not be skipped");
        assert!(
            matches!(err, GuardError::ReadFile { .. } | GuardError::Inspect { .. }),
            "{err}"
        );
        assert!(err.to_string().contains("hidden.rs"), "{err}");
    }

    #[test]
    #[cfg(unix)]
    fn a_broken_symlink_is_the_one_stat_failure_the_full_tree_scan_skips() {
        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "src/lib.rs", UNSAFE_SITE);
        std::os::unix::fs::symlink(
            tree.path().join("src/gone.rs"),
            tree.path().join("src/dangling.rs"),
        )
        .expect("create broken symlink");

        let report =
            scan(tree.path()).expect("a broken symlink is not a failure");

        assert_eq!(report.files_checked, 1);
        assert_eq!(report.violations.len(), 1);
    }

    #[test]
    fn a_root_that_cannot_be_resolved_is_an_error_rather_than_an_unbounded_scan() {
        let tree = TempDir::new().expect("temp tree");
        let absent = tree.path().join("no-such-checkout");

        let err =
            collect_rust_files(&absent).expect_err("a root with no canonical form bounds nothing");

        assert!(matches!(err, GuardError::Inspect { .. }), "{err}");
        assert!(err.to_string().contains("no-such-checkout"), "{err}");
    }

    #[test]
    fn exemption_maintenance_sees_the_raw_form_a_safe_fallback_hides() {
        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "harness/src/lib.rs", SAFE_SITE);

        let report = scan(tree.path()).expect("scan");
        let live = raw_live_form_files(tree.path()).expect("raw scan");

        assert!(report.violations.is_empty());
        assert!(live.contains("harness/src/lib.rs"));
    }

    /// The empty blob's object name, which `empty.txt` puts in a fixture's
    /// object store so an index entry may point at it.
    const EMPTY_BLOB: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";

    fn git(root: &Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@invalid"])
            .args(["-c", "core.autocrlf=false", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(root)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .expect("run git");
        assert!(status.success(), "git {args:?}: {status}");
    }

    /// Commit everything under `root` into a fresh repository.
    fn commit_all(root: &Path) {
        git(root, &["init", "-q", "--object-format=sha1"]);
        git(root, &["add", "-A"]);
        git(root, &["commit", "-q", "--no-verify", "-m", "fixture"]);
    }

    fn sorted<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<&'a str> {
        paths.into_iter().collect::<BTreeSet<_>>().into_iter().collect()
    }

    /// Git clears only regular tracked files whose working bytes hold no
    /// needle: a needle added after the commit, an untracked file, an
    /// assume-unchanged or skip-worktree entry, and a regular file the index
    /// records as a symlink are all still read.
    #[test]
    fn the_git_prefilter_skips_only_clean_tracked_files_without_a_form() {
        let tree = TempDir::new().expect("temp tree");
        let root = tree.path();
        write(root, "empty.txt", "");
        write(root, "clean/src/lib.rs", "fn main() {}\n");
        write(root, "tracked/src/lib.rs", UNSAFE_SITE);
        for edited in ["edited", "skipped", "assumed", "linkmode"] {
            write(root, &format!("{edited}/src/lib.rs"), "fn main() {}\n");
        }
        commit_all(root);
        git(
            root,
            &[
                "update-index",
                "--skip-worktree",
                "skipped/src/lib.rs",
                "--assume-unchanged",
                "assumed/src/lib.rs",
                "--cacheinfo",
                &format!("120000,{EMPTY_BLOB},linkmode/src/lib.rs"),
            ],
        );
        for edited in ["edited", "skipped", "assumed", "linkmode", "untracked"] {
            write(root, &format!("{edited}/src/lib.rs"), UNSAFE_SITE);
        }
        let expected = [
            "assumed/src/lib.rs",
            "edited/src/lib.rs",
            "linkmode/src/lib.rs",
            "skipped/src/lib.rs",
            "tracked/src/lib.rs",
            "untracked/src/lib.rs",
        ];

        let cleared = files_git_clears(root);
        let report = scan(root).expect("scan");
        let live = raw_live_form_files(root).expect("raw scan");

        assert_eq!(sorted(cleared.iter().map(String::as_str)), ["clean/src/lib.rs"]);
        assert_eq!(report.files_checked, 7, "a cleared file still counts as checked");
        assert_eq!(
            sorted(report.violations.iter().map(|v| v.file.as_str())),
            expected
        );
        // Exemption maintenance skips the same cleared files and still finds
        // every live form in the full tree.
        assert_eq!(sorted(live.iter().map(String::as_str)), expected);
    }

    /// `git grep` never reads through a symlink, tracked or not, so a Rust
    /// file symlink is read like any uncleared file. `std::os::windows::fs::
    /// symlink_file` needs Developer Mode or elevation, which no CI runner
    /// here guarantees; the mode filter it relies on is covered on every OS by
    /// the `linkmode` entry above.
    #[test]
    #[cfg(unix)]
    fn a_rust_file_symlink_is_read_whether_or_not_git_tracks_it() {
        let tree = TempDir::new().expect("temp tree");
        let root = tree.path();
        let link = |dir: &str| {
            std::os::unix::fs::symlink("lib.txt", root.join(dir).join("src/lib.rs"))
                .expect("create file symlink");
        };
        for (dir, target) in [
            ("unsafe-link", UNSAFE_SITE),
            ("safe-link", SAFE_SITE),
            ("retyped", UNSAFE_SITE),
        ] {
            write(root, &format!("{dir}/src/lib.txt"), target);
        }
        link("unsafe-link");
        link("safe-link");
        // Tracked as a regular file, then replaced by a symlink in the
        // working tree only: an unstaged typechange Git still lists `100644`.
        write(root, "retyped/src/lib.rs", "fn main() {}\n");
        commit_all(root);
        fs::remove_file(root.join("retyped/src/lib.rs")).expect("remove regular file");
        link("retyped");
        for (dir, target) in [("untracked-unsafe", UNSAFE_SITE), ("untracked-safe", SAFE_SITE)] {
            write(root, &format!("{dir}/src/lib.txt"), target);
            link(dir);
        }
        let exemptions = [
            AllowEntry {
                file: "safe-link/src/lib.rs",
                reason: "never archive-executed",
            },
            AllowEntry {
                file: "untracked-safe/src/lib.rs",
                reason: "never archive-executed",
            },
        ];

        let report = scan(root).expect("scan");
        let live = raw_live_form_files(root).expect("raw scan");
        let problems = allowlist_problems(&exemptions, &live, root);

        assert_eq!(report.files_checked, 5);
        assert_eq!(
            sorted(report.violations.iter().map(|v| v.file.as_str())),
            [
                "retyped/src/lib.rs",
                "unsafe-link/src/lib.rs",
                "untracked-unsafe/src/lib.rs"
            ]
        );
        assert_eq!(
            sorted(live.iter().map(String::as_str)),
            [
                "retyped/src/lib.rs",
                "safe-link/src/lib.rs",
                "unsafe-link/src/lib.rs",
                "untracked-safe/src/lib.rs",
                "untracked-unsafe/src/lib.rs"
            ]
        );
        assert!(problems.is_empty(), "{problems:?}");
    }

    #[test]
    fn a_live_allowlist_entry_passes_and_a_stale_one_fails() {
        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "live/src/lib.rs", UNSAFE_SITE);
        write(tree.path(), "clean/src/lib.rs", "fn main() {}\n");
        let live = raw_live_form_files(tree.path()).expect("raw scan");

        let ok = allowlist_problems(
            &[AllowEntry {
                file: "live/src/lib.rs",
                reason: "never archive-executed",
            }],
            &live,
            tree.path(),
        );
        assert!(ok.is_empty(), "{ok:?}");

        let stale = allowlist_problems(
            &[AllowEntry {
                file: "clean/src/lib.rs",
                reason: "never archive-executed",
            }],
            &live,
            tree.path(),
        );
        assert_eq!(stale.len(), 1);
        assert!(stale[0].contains("must be deleted"));
    }

    #[test]
    fn a_renamed_exempted_file_fails_with_a_message_pointing_at_the_rename() {
        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "after/src/lib.rs", UNSAFE_SITE);
        let live = raw_live_form_files(tree.path()).expect("raw scan");

        let problems = allowlist_problems(
            &[AllowEntry {
                file: "before/src/lib.rs",
                reason: "never archive-executed",
            }],
            &live,
            tree.path(),
        );

        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("renamed"));
    }

    #[test]
    fn a_duplicate_allowlist_entry_fails() {
        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "live/src/lib.rs", UNSAFE_SITE);
        let live = raw_live_form_files(tree.path()).expect("raw scan");
        let entry = AllowEntry {
            file: "live/src/lib.rs",
            reason: "never archive-executed",
        };

        let problems = allowlist_problems(&[entry, entry], &live, tree.path());

        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("listed 2 times"));
    }

    #[test]
    fn an_allowlist_entry_without_a_reason_fails() {
        let tree = TempDir::new().expect("temp tree");
        write(tree.path(), "live/src/lib.rs", UNSAFE_SITE);
        let live = raw_live_form_files(tree.path()).expect("raw scan");

        let problems = allowlist_problems(
            &[AllowEntry {
                file: "live/src/lib.rs",
                reason: "   ",
            }],
            &live,
            tree.path(),
        );

        assert_eq!(problems.len(), 1);
        assert!(problems[0].contains("no reason"));
    }

    #[test]
    fn the_guards_own_sources_are_excluded_by_exact_path_not_by_basename() {
        assert!(!is_eligible("tools/test-toolkit/src/archive_guard.rs"));
        assert!(!is_eligible(
            "tools/test-toolkit/src/archive_guard/matcher_tests.rs"
        ));
        assert!(!is_eligible("tools/test-toolkit/tests/archive_path_guard.rs"));
        // A different package's file of the same name is still scanned.
        assert!(is_eligible("elsewhere/tests/archive_path_guard.rs"));
    }
}
