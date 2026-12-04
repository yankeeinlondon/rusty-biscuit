//! Go module (`go.mod`) parsing and `go.work` workspace detection helpers.

use std::path::Path;

use crate::Result;
use crate::package::{DependencyEntry, DependencyKind};
use crate::performance;
use crate::performance::counters;

use super::detection::{DetectorOutcome, probe_exists};
use super::seed::{PackageSeed, merge_seeds};
use super::standard::{MonorepoStandard, PackageProvenance};

pub(super) fn detect_go_workspace(root: &Path) -> Result<Option<DetectorOutcome>> {
    let go_work = root.join("go.work");
    if !probe_exists(&go_work) {
        return Ok(None);
    }

    performance::increment_counter(counters::FS_FILE_OPENS, 1);
    let content = std::fs::read_to_string(&go_work)?;
    performance::increment_counter(counters::FS_BYTES_READ, content.len() as u64);
    performance::increment_counter(counters::REPO_MANIFEST_PARSES, 1);
    let uses = parse_go_work_uses(&content);
    if uses.is_empty() {
        return Ok(None);
    }

    let mut seeds = Vec::new();
    for member in uses {
        let member_path = root.join(&member);
        if !probe_exists(&member_path) {
            continue;
        }
        seeds.push(PackageSeed::new(
            &member_path,
            root,
            MonorepoStandard::GoWorkspace,
            PackageProvenance::Explicit,
        ));
    }

    if seeds.is_empty() {
        return Ok(None);
    }

    Ok(Some(DetectorOutcome {
        standard: MonorepoStandard::GoWorkspace,
        root: root.to_path_buf(),
        seeds: merge_seeds(seeds),
        incomplete: false,
    }))
}

/// Parse the relative module paths from a `go.work` file's `use` directives.
///
/// Handles both the single-line form (`use ./svc-a`) and the parenthesized
/// block form (`use (\n\t./svc-a\n\t./svc-b\n)`). Leading `./` and surrounding
/// quotes are stripped so each entry is a clean repo-relative path.
pub(super) fn parse_go_work_uses(content: &str) -> Vec<String> {
    let mut uses = Vec::new();
    let mut in_block = false;

    for line in content.lines() {
        let trimmed = line.split("//").next().unwrap_or("").trim();
        if trimmed.is_empty() {
            continue;
        }

        if in_block {
            if trimmed.starts_with(')') {
                in_block = false;
                continue;
            }
            if let Some(path) = clean_use_path(trimmed) {
                uses.push(path);
            }
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("use") {
            let rest = rest.trim();
            if let Some(after_paren) = rest.strip_prefix('(') {
                in_block = true;
                // Tolerate `use ( ./a` on the opening line, though gofmt splits it.
                if let Some(path) = clean_use_path(after_paren.trim()) {
                    uses.push(path);
                }
                continue;
            }
            if let Some(path) = clean_use_path(rest) {
                uses.push(path);
            }
        }
    }

    uses
}

/// Normalize a single `use` entry to a repo-relative path, or `None` when blank.
fn clean_use_path(raw: &str) -> Option<String> {
    let unquoted = raw.trim().trim_matches('"');
    let relative = unquoted.trim_start_matches("./").trim_end_matches('/');
    if relative.is_empty() {
        None
    } else {
        Some(relative.to_string())
    }
}

/// Parses go.mod `require` entries from cached file contents.
pub(super) fn go_mod_dependencies_from_content(content: &str) -> Option<Vec<DependencyEntry>> {
    let mut deps = Vec::new();
    let mut in_require_block = false;

    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }

        if in_require_block {
            if trimmed.starts_with(')') {
                in_require_block = false;
                continue;
            }

            let line_without_comment = trimmed.split("//").next().unwrap_or(trimmed).trim();
            let mut parts = line_without_comment.split_whitespace();
            let Some(name) = parts.next() else {
                continue;
            };
            let Some(version) = parts.next() else {
                continue;
            };

            deps.push(DependencyEntry {
                name: name.to_string(),
                kind: DependencyKind::Normal,
                targeted_version: version.to_string(),
                actual_version: None,
                package_manager: Some("go".to_string()),
                latest_version: None,
                target: None,
                optional: false,
                features: Vec::new(),
                is_updatable: false,
                has_major_update: false,
            });

            continue;
        }

        if trimmed.starts_with("require (") {
            in_require_block = true;
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("require ") {
            let line_without_comment = rest.split("//").next().unwrap_or(rest).trim();
            let mut parts = line_without_comment.split_whitespace();
            let Some(name) = parts.next() else {
                continue;
            };
            let Some(version) = parts.next() else {
                continue;
            };

            deps.push(DependencyEntry {
                name: name.to_string(),
                kind: DependencyKind::Normal,
                targeted_version: version.to_string(),
                actual_version: None,
                package_manager: Some("go".to_string()),
                latest_version: None,
                target: None,
                optional: false,
                features: Vec::new(),
                is_updatable: false,
                has_major_update: false,
            });
        }
    }

    if deps.is_empty() { None } else { Some(deps) }
}

/// Read a unique module directive from a lexically well-formed go.mod.
///
/// The document must pass [`parse_go_mod`]: versions are checked for their
/// form but never resolved. Quoted tokens are decoded before returning the
/// declared identity; malformed documents have no name.
pub(super) fn go_module_name_from_content(content: &str) -> Option<String> {
    parse_go_mod(content.as_bytes()).ok().map(|manifest| manifest.module)
}

/// The identity a `go.mod` declares, from [`parse_go_mod`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoModManifest {
    /// The decoded `module` path.
    pub module: String,
    /// The 1-based line of the `module` directive (of its entry, in a
    /// `module (` block).
    pub module_line: usize,
    /// The module paths `replace` directives redirect, in document order.
    pub replaced: Vec<GoReplaced>,
}

/// What a `go.work` declares, from [`parse_go_work`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoWorkManifest {
    /// The decoded `use` directory paths, as written, in document order.
    pub uses: Vec<String>,
    /// The module paths `replace` directives redirect, in document order.
    pub replaced: Vec<GoReplaced>,
}

/// The left-hand side of one `replace` entry (its version dropped).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoReplaced {
    pub path: String,
    /// The 1-based line and column (in characters) of the replaced path.
    pub line: usize,
    pub column: usize,
}

/// Which Go document a [`GoModError`] is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoDocument {
    /// `go.mod`
    Mod,
    /// `go.work`
    Work,
}

impl GoDocument {
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Mod => "go.mod",
            Self::Work => "go.work",
        }
    }
}

/// Why [`parse_go_mod`] or [`parse_go_work`] rejected a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoModError {
    pub document: GoDocument,
    /// The 1-based line and column (in characters) of the offending token;
    /// `None` when the defect is an absence (no `module` directive, an
    /// unclosed block at the end of the document).
    pub location: Option<(usize, usize)>,
    /// The directive the defect belongs to (a block entry's is its block's);
    /// `None` for a defect before a directive is known.
    pub directive: Option<String>,
    pub reason: GoModErrorReason,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoModErrorReason {
    NotUtf8,
    /// An unterminated string, an invalid escape, or a quote inside a token.
    Lexical,
    UnknownDirective,
    /// A block of a directive that takes none, a stray parenthesis, or an
    /// unclosed block.
    Block,
    /// A directive without its argument.
    MissingArgument,
    /// A `module`, `go` or `toolchain` directive followed by more than one
    /// token that is not a comment.
    TrailingToken,
    /// An entry without its directive's shape: a `require` or `exclude`
    /// without exactly a path and a version, a `replace` without
    /// `old [version] => new [version]`, a `retract` without one version or
    /// one `[low, high]` interval, a `use`, `tool` or `ignore` without
    /// exactly one path, or a `godebug` without exactly one `key=value`.
    MalformedEntry,
    MissingModule,
    DuplicateModule,
    /// A second `go` or `toolchain` directive (Go's "repeated statement").
    DuplicateDirective,
    /// A version token outside its directive's grammar, as Go's `modfile`
    /// checks a main module: a `go` version not of the form `1.23`,
    /// `1.21.0` or `1.21rc1`; a `toolchain` other than `default` or a
    /// `go1`/`go1.…` name; a `require`, `exclude`, `retract` or `replace`
    /// version that is not canonical semver (`v1.2.3`, an optional
    /// prerelease such as a pseudo-version, and no build suffix but
    /// `+incompatible`); or a version on a `replace` whose replacement is a
    /// directory.
    InvalidVersion,
    /// A `replace` whose replacement is a module path without a version
    /// (only a directory replacement may omit it).
    MissingReplacementVersion,
    /// An empty module path, or one holding whitespace, a control character
    /// or one of `[]{}"\` and the backquote.
    InvalidModulePath,
}

impl std::fmt::Display for GoModError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let file = self.document.file_name();
        let reason = match self.reason {
            GoModErrorReason::NotUtf8 => "is not UTF-8",
            GoModErrorReason::Lexical => "has a malformed token",
            GoModErrorReason::UnknownDirective => "has an unknown directive",
            GoModErrorReason::Block => "has an unbalanced or unexpected directive block",
            GoModErrorReason::MissingArgument => "has a directive without an argument",
            GoModErrorReason::TrailingToken => "has a trailing token after a single-argument directive",
            GoModErrorReason::MalformedEntry => "has an entry without its directive's arguments",
            GoModErrorReason::MissingModule => "has no `module` directive",
            GoModErrorReason::DuplicateModule => "repeats the `module` directive",
            GoModErrorReason::DuplicateDirective => "repeats a single-use directive",
            GoModErrorReason::InvalidVersion => "has an invalid version",
            GoModErrorReason::MissingReplacementVersion => "has a module replacement without a version",
            GoModErrorReason::InvalidModulePath => "has an invalid module path",
        };
        match (self.location, &self.directive) {
            (Some((line, column)), Some(directive)) if self.reason == GoModErrorReason::MalformedEntry => {
                write!(f, "{file} has a malformed `{directive}` entry at {line}:{column}")
            }
            (Some((line, column)), Some(directive)) if self.reason == GoModErrorReason::DuplicateDirective => {
                write!(f, "{file} repeats the `{directive}` directive at {line}:{column}")
            }
            (Some((line, column)), Some(directive)) if self.reason == GoModErrorReason::InvalidVersion => {
                write!(f, "{file} has an invalid `{directive}` version at {line}:{column}")
            }
            (Some((line, column)), Some(directive)) if self.reason == GoModErrorReason::MissingReplacementVersion => {
                write!(f, "{file} has a `{directive}` of a module path without a version at {line}:{column}")
            }
            (Some((line, column)), _) => write!(f, "{file} {reason} at {line}:{column}"),
            (None, _) => write!(f, "{file} {reason}"),
        }
    }
}

impl std::error::Error for GoModError {}

/// Parses a `go.mod` document for its unique `module` directive and the
/// paths its `replace` directives cover.
///
/// The document must hold exactly one `module` directive whose single
/// argument is a nonempty path, quoted or not; Go `//` comments may follow
/// any line. As in Go's lexer, `(`, `)`, `[`, `]`, `,` are tokens however
/// spaced: `(` ending a directive's line opens a block (`require(` too),
/// `()` there is an empty one, and `)` alone on its line closes it. Every other known directive, inline or in a block, must have
/// its entry shape (see [`GoModErrorReason::MalformedEntry`]), `go` and
/// `toolchain` may each appear once ([`GoModErrorReason::DuplicateDirective`]),
/// and every version token must have its directive's grammar
/// ([`GoModErrorReason::InvalidVersion`]); no version is resolved or
/// compared. This is the reader behind every Sniff Go module identity, so a
/// document it rejects names no module anywhere.
///
/// # Errors
///
/// A [`GoModError`] locating the first defect.
pub fn parse_go_mod(bytes: &[u8]) -> std::result::Result<GoModManifest, GoModError> {
    let parsed = parse_go_document(GoDocument::Mod, bytes)?;
    let (module, module_line) = parsed.module.ok_or(GoModError {
        document: GoDocument::Mod,
        location: None,
        directive: Some("module".to_string()),
        reason: GoModErrorReason::MissingModule,
    })?;
    Ok(GoModManifest { module, module_line, replaced: parsed.replaced })
}

/// Parses a `go.work` document for its `use` directories and the paths its
/// `replace` directives cover, with the same lexical and entry-shape rules
/// as [`parse_go_mod`] over the directives a workspace file allows (`go`,
/// `toolchain`, `use`, `replace`, `godebug`), singleton and version rules
/// included.
///
/// # Errors
///
/// A [`GoModError`] locating the first defect.
pub fn parse_go_work(bytes: &[u8]) -> std::result::Result<GoWorkManifest, GoModError> {
    let parsed = parse_go_document(GoDocument::Work, bytes)?;
    Ok(GoWorkManifest { uses: parsed.uses, replaced: parsed.replaced })
}

#[derive(Default)]
struct ParsedGoDocument {
    module: Option<(String, usize)>,
    uses: Vec<String>,
    replaced: Vec<GoReplaced>,
}

fn parse_go_document(document: GoDocument, bytes: &[u8]) -> std::result::Result<ParsedGoDocument, GoModError> {
    let content = std::str::from_utf8(bytes).map_err(|error| {
        let before = &bytes[..error.valid_up_to()];
        let line = before.iter().filter(|byte| **byte == b'\n').count() + 1;
        let column = before.iter().rev().take_while(|byte| **byte != b'\n').count() + 1;
        GoModError { document, location: Some((line, column)), directive: None, reason: GoModErrorReason::NotUtf8 }
    })?;
    let known: &[&str] = match document {
        GoDocument::Mod => &["module", "go", "toolchain", "require", "exclude", "replace", "retract", "tool", "godebug", "ignore"],
        GoDocument::Work => &["go", "toolchain", "use", "replace", "godebug"],
    };
    let mut parsed = ParsedGoDocument::default();
    let mut singletons: Vec<&str> = Vec::new();
    // The directive of the open block.
    let mut block: Option<&str> = None;
    for (index, line) in content.lines().enumerate() {
        let number = index + 1;
        let column_of = |byte: usize| line[..byte].chars().count() + 1;
        let at = |byte: usize, directive: Option<&str>, reason| GoModError {
            document,
            location: Some((number, column_of(byte))),
            directive: directive.map(str::to_string),
            reason,
        };
        let tokens = go_manifest_tokens(line).ok_or_else(|| at(0, block, GoModErrorReason::Lexical))?;
        let Some((first, rest)) = tokens.split_first() else { continue };
        let first_column = first.column;
        let (directive, entry) = if let Some(directive) = block {
            if first.is(")") && rest.is_empty() {
                block = None;
                continue;
            }
            (directive, tokens.as_slice())
        } else {
            let Some(directive) = known.iter().copied().find(|known| first.is(known)) else {
                return Err(at(first_column, None, GoModErrorReason::UnknownDirective));
            };
            // As in Go's modfile, `(` opens a block only as the line's last
            // token, and `()` there is an empty block.
            let opens = match rest {
                [open] if open.is("(") => Some((open.column, true)),
                [open, close] if open.is("(") && close.is(")") => Some((open.column, false)),
                _ => None,
            };
            if let Some((column, unclosed)) = opens {
                if matches!(directive, "go" | "toolchain") {
                    return Err(at(column, Some(directive), GoModErrorReason::Block));
                }
                if unclosed {
                    block = Some(directive);
                }
                continue;
            }
            if rest.is_empty() {
                return Err(at(first_column, Some(directive), GoModErrorReason::MissingArgument));
            }
            (directive, rest)
        };
        if let Some(token) = tokens.iter().find(|token| token.is("(") || token.is(")")) {
            return Err(at(token.column, Some(directive), GoModErrorReason::Block));
        }
        if let Err(byte) = check_entry_shape(directive, entry) {
            let reason = if matches!(directive, "module" | "go" | "toolchain") {
                GoModErrorReason::TrailingToken
            } else {
                GoModErrorReason::MalformedEntry
            };
            return Err(at(byte.unwrap_or(entry[0].column), Some(directive), reason));
        }
        if matches!(directive, "go" | "toolchain") {
            if singletons.contains(&directive) {
                return Err(at(first_column, Some(directive), GoModErrorReason::DuplicateDirective));
            }
            singletons.push(directive);
        }
        if let Err((byte, reason)) = check_entry_versions(directive, entry) {
            return Err(at(byte, Some(directive), reason));
        }
        let GoToken { column: argument_column, text: argument, .. } = &entry[0];
        match directive {
            "module" => {
                if parsed.module.is_some() {
                    return Err(at(first_column, Some(directive), GoModErrorReason::DuplicateModule));
                }
                let invalid = argument.is_empty()
                    || argument.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '[' | ']' | '{' | '}' | '"' | '`' | '\\'));
                if invalid {
                    return Err(at(*argument_column, Some(directive), GoModErrorReason::InvalidModulePath));
                }
                parsed.module = Some((argument.clone(), number));
            }
            "replace" => parsed.replaced.push(GoReplaced { path: argument.clone(), line: number, column: column_of(*argument_column) }),
            "use" => parsed.uses.push(argument.clone()),
            _ => {}
        }
    }
    if let Some(directive) = block {
        return Err(GoModError { document, location: None, directive: Some(directive.to_string()), reason: GoModErrorReason::Block });
    }
    Ok(parsed)
}

/// Whether one entry's arguments (inline: after the directive; in a block:
/// the whole line) have `directive`'s shape. On failure, the byte column of
/// the first token past the shape, or `None` when a token is missing.
fn check_entry_shape(directive: &str, entry: &[GoToken]) -> std::result::Result<(), Option<usize>> {
    let extra = |count: usize| match entry.get(count) {
        Some(token) => Err(Some(token.column)),
        None if entry.len() < count => Err(None),
        None => Ok(()),
    };
    if directive != "retract"
        && let Some(token) = entry.iter().find(|token| token.is_punctuation())
    {
        return Err(Some(token.column));
    }
    match directive {
        "require" | "exclude" => extra(2),
        "replace" => {
            let arrow = entry.iter().position(|token| token.is("=>"));
            match arrow {
                Some(arrow @ 1..=2) if (arrow + 2..=arrow + 3).contains(&entry.len()) => {
                    entry.iter().skip(arrow + 1).find(|token| token.is("=>")).map_or(Ok(()), |token| Err(Some(token.column)))
                }
                Some(arrow) if arrow > 2 => Err(Some(entry[2].column)),
                Some(arrow) if entry.len() > arrow + 3 => Err(Some(entry[arrow + 3].column)),
                _ => Err(None),
            }
        }
        "retract" => {
            let [first, ..] = entry else { return Err(None) };
            if !first.is("[") {
                return if first.is_punctuation() { Err(Some(first.column)) } else { extra(1) };
            }
            // `[low, high]`: the brackets and the comma are tokens of their own.
            for (index, punctuation) in [(1, None), (2, Some(",")), (3, None), (4, Some("]"))] {
                let Some(token) = entry.get(index) else { return Err(None) };
                let fits = punctuation.map_or(!token.is_punctuation(), |punctuation| token.is(punctuation));
                if !fits {
                    return Err(Some(token.column));
                }
            }
            extra(5)
        }
        "godebug" => {
            extra(1)?;
            if entry[0].text.split_once('=').is_some_and(|(key, _)| !key.is_empty()) { Ok(()) } else { Err(Some(entry[0].column)) }
        }
        // module, go, toolchain, use, tool, ignore
        _ => extra(1),
    }
}

/// Whether every version token of one well-shaped entry has its directive's
/// grammar (see [`GoModErrorReason::InvalidVersion`]). On failure, the byte
/// column of the offending token and the reason.
fn check_entry_versions(directive: &str, entry: &[GoToken]) -> std::result::Result<(), (usize, GoModErrorReason)> {
    let check = |token: &GoToken, valid: fn(&str) -> bool| {
        if valid(&token.text) { Ok(()) } else { Err((token.column, GoModErrorReason::InvalidVersion)) }
    };
    match directive {
        "go" => check(&entry[0], is_go_version),
        "toolchain" => check(&entry[0], is_toolchain_name),
        "require" | "exclude" => check(&entry[1], is_canonical_semver),
        // A single version, or `[ low , high ]`.
        "retract" if entry.len() == 1 => check(&entry[0], is_canonical_semver),
        "retract" => check(&entry[1], is_canonical_semver).and_then(|()| check(&entry[3], is_canonical_semver)),
        "replace" => {
            let arrow = entry.iter().position(|token| token.is("=>")).unwrap_or(1);
            if arrow == 2 {
                check(&entry[1], is_canonical_semver)?;
            }
            let new = &entry[arrow + 1];
            match (entry.get(arrow + 2), is_directory_path(&new.text)) {
                (Some(version), true) => Err((version.column, GoModErrorReason::InvalidVersion)),
                (Some(version), false) => check(version, is_canonical_semver),
                (None, true) => Ok(()),
                (None, false) => Err((new.column, GoModErrorReason::MissingReplacementVersion)),
            }
        }
        _ => Ok(()),
    }
}

/// Go's `modfile.GoVersionRE`:
/// `^([1-9][0-9]*)\.(0|[1-9][0-9]*)(\.(0|[1-9][0-9]*))?([a-z]+[0-9]+)?$`.
fn is_go_version(version: &str) -> bool {
    let numeric_end = version.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(version.len());
    let (numbers, suffix) = version.split_at(numeric_end);
    let parts: Vec<&str> = numbers.split('.').collect();
    let number = |part: &&str| !part.is_empty() && (*part == "0" || !part.starts_with('0'));
    let letters = suffix.find(|c: char| !c.is_ascii_lowercase()).unwrap_or(suffix.len());
    let suffix_ok = suffix.is_empty() || (letters > 0 && suffix.len() > letters && suffix[letters..].bytes().all(|b| b.is_ascii_digit()));
    matches!(parts.len(), 2 | 3) && parts.iter().all(number) && parts[0] != "0" && suffix_ok
}

/// Go's `modfile.ToolchainRE`, `^default$|^go1($|\.)`, deliberately looser
/// than a released toolchain name for forward compatibility (`go1.21.0`,
/// `go1.22rc1`, `go1.21.0-custom`).
fn is_toolchain_name(name: &str) -> bool {
    name == "default" || name.strip_prefix("go1").is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

/// Whether `version` is a canonical semantic version as `golang.org/x/mod`
/// requires in a main module: `vMAJOR.MINOR.PATCH` without leading zeros,
/// an optional `-prerelease` (pseudo-versions are prereleases), and no
/// build metadata except `+incompatible`.
fn is_canonical_semver(version: &str) -> bool {
    let Some(rest) = version.strip_prefix('v') else { return false };
    let (rest, build) = match rest.split_once('+') {
        Some((rest, build)) => (rest, Some(build)),
        None => (rest, None),
    };
    if build.is_some_and(|build| build != "incompatible") {
        return false;
    }
    let (core, prerelease) = match rest.split_once('-') {
        Some((core, prerelease)) => (core, Some(prerelease)),
        None => (rest, None),
    };
    let numeric = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit()) && (part == "0" || !part.starts_with('0'));
    let parts: Vec<&str> = core.split('.').collect();
    let prerelease_ok = prerelease.is_none_or(|prerelease| {
        prerelease.split('.').all(|ident| {
            !ident.is_empty()
                && ident.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
                && (!ident.bytes().all(|b| b.is_ascii_digit()) || numeric(ident))
        })
    });
    parts.len() == 3 && parts.iter().all(|part| numeric(part)) && prerelease_ok
}

/// Go's `modfile.IsDirectoryPath`, which checks Unix and Windows spellings
/// on every host because a `go.mod` moves between systems.
fn is_directory_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    path == "."
        || path == ".."
        || ["./", ".\\", "../", "..\\", "/", "\\"].iter().any(|prefix| path.starts_with(prefix))
        || bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

/// One token of a manifest line.
struct GoToken {
    /// The 0-based byte column.
    column: usize,
    /// The text, a quoted string decoded.
    text: String,
    /// A quoted `"("` or `"=>"` is a string, never punctuation or an arrow.
    quoted: bool,
}

impl GoToken {
    fn is(&self, bare: &str) -> bool {
        !self.quoted && self.text == bare
    }

    fn is_punctuation(&self) -> bool {
        let mut chars = self.text.chars();
        !self.quoted && matches!((chars.next(), chars.next()), (Some(ch), None) if is_go_punctuation(ch))
    }
}

/// The characters Go's modfile lexer makes tokens of their own, so `require(`
/// is a directive then a parenthesis and `[v1,v2]` five tokens.
fn is_go_punctuation(ch: char) -> bool {
    matches!(ch, '(' | ')' | '[' | ']' | '{' | '}' | ',')
}

/// The tokens of one line; `None` for a lexically malformed line.
fn go_manifest_tokens(line: &str) -> Option<Vec<GoToken>> {
    let mut tokens = Vec::new();
    let mut chars = line.char_indices().peekable();
    while let Some((start, ch)) = chars.next() {
        if ch.is_whitespace() {
            continue;
        }
        if ch == '/' && chars.peek().is_some_and(|(_, next)| *next == '/') {
            break;
        }
        if is_go_punctuation(ch) {
            tokens.push(GoToken { column: start, text: ch.to_string(), quoted: false });
        } else if ch == '"' || ch == '`' {
            let mut end = None;
            while let Some((index, next)) = chars.next() {
                if next == ch {
                    end = Some(index);
                    break;
                }
                if ch == '"' && next == '\\' {
                    chars.next()?;
                }
            }
            let end = end?;
            let text = if ch == '`' {
                line[start + 1..end].to_string()
            } else {
                go_quoted_token(&line[start + 1..end])?
            };
            // Like Go's lexer, a string ends its token: `"a"v1` is two.
            tokens.push(GoToken { column: start, text, quoted: true });
        } else {
            let mut end = line.len();
            while let Some((index, next)) = chars.peek() {
                if next.is_whitespace() || is_go_punctuation(*next) || *next == '/' && line[*index..].starts_with("//") {
                    end = *index;
                    break;
                }
                if *next == '"' || *next == '`' {
                    return None;
                }
                chars.next();
            }
            tokens.push(GoToken { column: start, text: line[start..end].to_string(), quoted: false });
        }
    }
    Some(tokens)
}

fn go_quoted_token(value: &str) -> Option<String> {
    let mut bytes = Vec::new();
    let mut chars = value.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            let mut encoded = [0; 4];
            bytes.extend_from_slice(ch.encode_utf8(&mut encoded).as_bytes());
            continue;
        }
        let escape = chars.next()?;
        match escape {
            'a' => bytes.push(7), 'b' => bytes.push(8), 'f' => bytes.push(12),
            'n' => bytes.push(10), 'r' => bytes.push(13), 't' => bytes.push(9),
            'v' => bytes.push(11), '\\' => bytes.push(b'\\'), '"' => bytes.push(b'"'),
            'x' | 'u' | 'U' => {
                let digits = match escape { 'x' => 2, 'u' => 4, _ => 8 };
                let mut code = 0_u32;
                for _ in 0..digits {
                    code = code.checked_mul(16)?.checked_add(chars.next()?.to_digit(16)?)?;
                }
                if escape == 'x' {
                    bytes.push(u8::try_from(code).ok()?);
                } else {
                    let mut encoded = [0; 4];
                    bytes.extend_from_slice(char::from_u32(code)?.encode_utf8(&mut encoded).as_bytes());
                }
            }
            '0'..='7' => {
                let mut code = escape.to_digit(8)?;
                for _ in 0..2 { code = code * 8 + chars.next()?.to_digit(8)?; }
                bytes.push(u8::try_from(code).ok()?);
            }
            _ => return None,
        }
    }
    String::from_utf8(bytes).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_uses_reads_block_form() {
        let content = "go 1.21\n\nuse (\n\t./svc-a\n\t./svc-b\n)\n";
        assert_eq!(parse_go_work_uses(content), vec!["svc-a", "svc-b"]);
    }

    #[test]
    fn parse_uses_reads_single_line_form() {
        let content = "go 1.21\n\nuse ./only\n";
        assert_eq!(parse_go_work_uses(content), vec!["only"]);
    }

    #[test]
    fn parse_uses_empty_block_yields_nothing() {
        let content = "go 1.21\n\nuse (\n)\n";
        assert!(parse_go_work_uses(content).is_empty());
    }

    #[test]
    fn parse_uses_strips_comments_and_nested_paths() {
        let content = "use (\n\t./svc-a // primary\n\t./group/svc-b\n)\n";
        assert_eq!(parse_go_work_uses(content), vec!["svc-a", "group/svc-b"]);
    }

    fn reason(content: &str) -> (Option<(usize, usize)>, GoModErrorReason) {
        let error = parse_go_mod(content.as_bytes()).expect_err("rejected");
        (error.location, error.reason)
    }

    #[test]
    fn go_mod_control_names_the_module() {
        let manifest = parse_go_mod(b"module example.com/demo\n\ngo 1.22\n").unwrap();
        assert_eq!(manifest.module, "example.com/demo");
        assert_eq!(manifest.module_line, 1);
        assert!(manifest.replaced.is_empty());
        assert_eq!(go_module_name_from_content("module example.com/demo\n").as_deref(), Some("example.com/demo"));
    }

    #[test]
    fn go_mod_missing_directive_is_rejected() {
        assert_eq!(reason("go 1.22\n"), (None, GoModErrorReason::MissingModule));
        assert_eq!(go_module_name_from_content("go 1.22\n"), None);
    }

    #[test]
    fn go_mod_empty_path_is_rejected() {
        assert_eq!(reason("module \"\"\n"), (Some((1, 8)), GoModErrorReason::InvalidModulePath));
        assert_eq!(reason("module\n"), (Some((1, 1)), GoModErrorReason::MissingArgument));
    }

    #[test]
    fn go_mod_quoted_path_is_decoded() {
        assert_eq!(parse_go_mod(b"module \"example.com/demo\"\n").unwrap().module, "example.com/demo");
        assert_eq!(parse_go_mod(b"module `example.com/raw`\n").unwrap().module, "example.com/raw");
    }

    #[test]
    fn go_mod_inline_comment_is_ignored() {
        let manifest = parse_go_mod(b"// header\nmodule example.com/demo // the module\n").unwrap();
        assert_eq!((manifest.module.as_str(), manifest.module_line), ("example.com/demo", 2));
    }

    #[test]
    fn go_mod_duplicate_directive_is_rejected() {
        assert_eq!(reason("module a.com/x\nmodule a.com/y\n"), (Some((2, 1)), GoModErrorReason::DuplicateModule));
        assert_eq!(go_module_name_from_content("module a.com/x\nmodule a.com/y\n"), None);
    }

    #[test]
    fn go_mod_trailing_noncomment_is_rejected() {
        assert_eq!(reason("module a.com/x extra\n"), (Some((1, 16)), GoModErrorReason::TrailingToken));
        assert_eq!(go_module_name_from_content("module a.com/x extra\n"), None);
    }

    #[test]
    fn go_mod_malformed_documents_are_located() {
        assert_eq!(reason("module \"a.com/x\n"), (Some((1, 1)), GoModErrorReason::Lexical));
        assert_eq!(reason("module a.com/x\nbogus thing\n"), (Some((2, 1)), GoModErrorReason::UnknownDirective));
        assert_eq!(reason("module a.com/x\nrequire (\n"), (None, GoModErrorReason::Block));
        assert_eq!(reason("module (\n"), (None, GoModErrorReason::Block));
        assert_eq!(parse_go_mod(b"module a.com/\xff\n").unwrap_err().reason, GoModErrorReason::NotUtf8);
    }

    #[test]
    fn go_mod_replace_directives_are_listed() {
        let manifest =
            parse_go_mod(b"module a.com/x\nreplace b.com/y v1.0.0 => ../y\nreplace (\n\ta.com/x/sub => ./other\n)\n").unwrap();
        let replaced: Vec<_> = manifest.replaced.iter().map(|entry| (entry.path.as_str(), entry.line, entry.column)).collect();
        assert_eq!(replaced, [("b.com/y", 2, 9), ("a.com/x/sub", 4, 2)]);
    }

    fn entry_error(content: &str) -> (Option<(usize, usize)>, Option<String>, GoModErrorReason) {
        let error = parse_go_mod(content.as_bytes()).expect_err("rejected");
        (error.location, error.directive, error.reason)
    }

    /// Every directive with arguments, inline and in a block: a control
    /// that parses, then each shape without the directive's arguments,
    /// located at the entry or at the first token past its shape.
    #[test]
    fn go_mod_entries_without_their_shape_are_rejected() {
        let valid = [
            "require b.com/y v1.0.0",
            "require b.com/y v1.0.0 // indirect",
            "require \"b.com/y\" `v1.0.0`",
            "exclude b.com/y v1.0.0",
            "replace b.com/y => ../y",
            "replace b.com/y v1.0.0 => c.com/z v1.2.0",
            "retract v1.0.0",
            "retract [v1.0.0, v1.9.9] // broken",
            "retract [v1.0.0,v1.9.9]",
            "tool b.com/y/cmd",
            "ignore ./third_party",
            "godebug default=go1.21",
            "go 1.22",
            "toolchain go1.22.1",
        ];
        for line in valid {
            assert!(parse_go_mod(format!("module a.com/x\n{line}\n").as_bytes()).is_ok(), "{line}");
            let (directive, entry) = line.split_once(' ').unwrap();
            if !matches!(directive, "go" | "toolchain") {
                assert!(parse_go_mod(format!("module a.com/x\n{directive} (\n\t{entry}\n)\n").as_bytes()).is_ok(), "block {line}");
            }
        }
        let malformed: &[(&str, (usize, usize), &str)] = &[
            ("require b.com/y", (2, 9), "require"),
            ("require b.com/y v1.0.0 extra", (2, 24), "require"),
            ("exclude b.com/y", (2, 9), "exclude"),
            ("replace b.com/y", (2, 9), "replace"),
            ("replace b.com/y ../y", (2, 9), "replace"),
            ("replace b.com/y =>", (2, 9), "replace"),
            ("replace b.com/y v1 v2 => ../y", (2, 20), "replace"),
            ("replace b.com/y => ../y v1 v2", (2, 28), "replace"),
            ("replace b.com/y => => ../y", (2, 20), "replace"),
            ("retract v1.0.0 v1.1.0", (2, 16), "retract"),
            ("retract [v1.0.0, v1.9.9", (2, 9), "retract"),
            ("tool b.com/y/cmd extra", (2, 18), "tool"),
            ("ignore ./a ./b", (2, 12), "ignore"),
            ("godebug default", (2, 9), "godebug"),
            ("godebug =1", (2, 9), "godebug"),
            ("godebug a=1 b=2", (2, 13), "godebug"),
        ];
        for (line, at, directive) in malformed {
            let content = format!("module a.com/x\n{line}\n");
            assert_eq!(entry_error(&content), (Some(*at), Some(directive.to_string()), GoModErrorReason::MalformedEntry), "{line}");
            assert_eq!(go_module_name_from_content(&content), None, "{line}");
            let (_, entry) = line.split_once(' ').unwrap();
            let block = format!("module a.com/x\n{directive} (\n\t{entry}\n)\n");
            let (location, found, reason) = entry_error(&block);
            assert_eq!((location.map(|(line, _)| line), found.as_deref(), reason), (Some(3), Some(*directive), GoModErrorReason::MalformedEntry), "block {line}");
        }
        assert_eq!(
            parse_go_mod(b"module a.com/x\nreplace b.com/y\n").unwrap_err().to_string(),
            "go.mod has a malformed `replace` entry at 2:9"
        );
    }

    /// The single-argument directives keep their own reasons.
    #[test]
    fn go_mod_single_argument_directives_reject_trailing_tokens() {
        assert_eq!(entry_error("module a.com/x\ngo 1.22 extra\n"), (Some((2, 9)), Some("go".into()), GoModErrorReason::TrailingToken));
        assert_eq!(entry_error("module a.com/x\ntoolchain\n"), (Some((2, 1)), Some("toolchain".into()), GoModErrorReason::MissingArgument));
        assert_eq!(entry_error("module a.com/x\nrequire\n"), (Some((2, 1)), Some("require".into()), GoModErrorReason::MissingArgument));
        assert_eq!(entry_error("module a.com/x\ngo (\n"), (Some((2, 4)), Some("go".into()), GoModErrorReason::Block));
        assert_eq!(entry_error("module a.com/x\nrequire (\n\tb.com/y v1 (\n)\n"), (Some((3, 13)), Some("require".into()), GoModErrorReason::Block));
    }

    /// Go's lexer makes `(`, `)`, `[`, `]` and `,` tokens of their own, so
    /// every spacing of a block opener, an empty block, a closer with a
    /// comment, and a retract interval is valid; the first entry is the
    /// spaced control.
    #[test]
    fn go_mod_accepts_every_valid_block_spelling() {
        let accepted = [
            "module a.com/x\nrequire (\n\tb.com/y v1.0.0\n)\n",
            "module a.com/x\nrequire(\n\tb.com/y v1.0.0\n)\n",
            "module a.com/x\nreplace(\n\tb.com/y => ../y\n)\n",
            "module a.com/x\nexclude(\n\tb.com/y v1.0.0\n)\n",
            "module a.com/x\nretract(\n\tv1.0.0\n)\n",
            "module a.com/x\ntool(\n\tb.com/y/cmd\n)\n",
            "module a.com/x\nignore(\n\t./third_party\n)\n",
            "module a.com/x\ngodebug(\n\tdefault=go1.21\n)\n",
            "module a.com/x\nrequire( // deps\n\tb.com/y v1.0.0\n) // end\n",
            "module a.com/x\nrequire ()\n",
            "module a.com/x\nrequire()\n",
            "module a.com/x\nrequire ( ) // none\n",
            "module a.com/x\nrequire \"b.com/y\"v1.0.0\n",
            "module a.com/x\nretract [ v1.0.0 , v1.9.9 ]\n",
            "module a.com/x\nretract [v1.0.0 , v1.9.9]\n",
            "module a.com/x\nretract [v1.0.0,v1.9.9] // broken\n",
        ];
        for content in accepted {
            let manifest = parse_go_mod(content.as_bytes()).unwrap_or_else(|error| panic!("{content:?}: {error}"));
            assert_eq!(manifest.module, "a.com/x", "{content:?}");
        }
        let replaced = parse_go_mod(b"module a.com/x\nreplace(\n\tb.com/y => ../y\n)\n").unwrap().replaced;
        assert_eq!((replaced[0].path.as_str(), replaced[0].line, replaced[0].column), ("b.com/y", 3, 2));
        for content in ["module(\n\ta.com/x\n)\n", "module (\n\t\"a.com/x\" // the module\n)\n"] {
            let manifest = parse_go_mod(content.as_bytes()).unwrap_or_else(|error| panic!("{content:?}: {error}"));
            assert_eq!((manifest.module.as_str(), manifest.module_line), ("a.com/x", 2), "{content:?}");
        }
    }

    /// What Go rejects stays rejected, located: a closer sharing its line,
    /// `(` mid-line, an unclosed spaceless block, a block of a directive that
    /// takes none, a quoted parenthesis, and a broken interval.
    #[test]
    fn go_mod_block_spellings_go_rejects_stay_located() {
        for (content, at, expected) in [
            ("module a.com/x\nrequire(\n\tb.com/y v1.0.0)\n)\n", Some((3, 16)), GoModErrorReason::Block),
            ("module a.com/x\nrequire(\n\tb.com/y v1.0.0\n) b.com/z v1\n", Some((4, 1)), GoModErrorReason::Block),
            ("module a.com/x\nrequire(b.com/y v1.0.0\n)\n", Some((2, 8)), GoModErrorReason::Block),
            ("module a.com/x\nrequire () b.com/y v1.0.0\n", Some((2, 9)), GoModErrorReason::Block),
            ("module a.com/x\nrequire(\n", None, GoModErrorReason::Block),
            ("module a.com/x\ngo()\n", Some((2, 3)), GoModErrorReason::Block),
            ("module a.com/x\ntoolchain(\n", Some((2, 10)), GoModErrorReason::Block),
            ("module a.com/x\nrequire \"(\"\n", Some((2, 9)), GoModErrorReason::MalformedEntry),
            ("module a.com/x\nretract [v1.0.0 v1.9.9]\n", Some((2, 17)), GoModErrorReason::MalformedEntry),
            ("module a.com/x\nretract [v1.0.0, v1.9.9] v2\n", Some((2, 26)), GoModErrorReason::MalformedEntry),
            ("module a.com/x\nrequire b.com/y,v1.0.0\n", Some((2, 16)), GoModErrorReason::MalformedEntry),
            ("module a.com/x\nreplace b.com/y \"=>\" ../y\n", Some((2, 9)), GoModErrorReason::MalformedEntry),
        ] {
            assert_eq!(reason(content), (at, expected), "{content:?}");
        }
    }

    /// `go` and `toolchain` are single-use, in either document: the
    /// repeat is located at its directive.
    #[test]
    fn go_documents_reject_repeated_single_use_directives() {
        for (body, at, directive) in [
            ("go 1.22\ngo 1.23\n", (3, 1), "go"),
            ("toolchain go1.22.1\ntoolchain go1.22.1\n", (3, 1), "toolchain"),
            ("go 1.22\ntoolchain go1.22.1\n\ngo 1.22 // again\n", (5, 1), "go"),
        ] {
            let error = parse_go_mod(format!("module a.com/x\n{body}").as_bytes()).expect_err(body);
            assert_eq!((error.location, error.directive.as_deref(), error.reason), (Some(at), Some(directive), GoModErrorReason::DuplicateDirective), "{body}");
            let work = parse_go_work(format!("use .\n{body}").as_bytes()).expect_err(body);
            assert_eq!((work.location, work.reason), (Some(at), GoModErrorReason::DuplicateDirective), "work {body}");
        }
        assert_eq!(
            parse_go_mod(b"module a.com/x\ngo 1.22\ngo 1.23\n").unwrap_err().to_string(),
            "go.mod repeats the `go` directive at 3:1"
        );
        // One of each is the control.
        assert!(parse_go_mod(b"module a.com/x\ngo 1.22\ntoolchain go1.22.1\n").is_ok());
        assert!(parse_go_work(b"go 1.22\ntoolchain go1.22.1\nuse .\n").is_ok());
    }

    /// Every version token against its directive's grammar, inline and in
    /// a block: accepted spellings first, then each rejected token located.
    #[test]
    fn go_documents_reject_invalid_version_tokens() {
        let accepted = [
            "go 1.23", "go 1.21.0", "go 1.21rc1", "go 1.0", "go 10.0.0",
            "toolchain go1.21.0", "toolchain go1.22rc1", "toolchain go1.21.0-custom", "toolchain default", "toolchain go1",
            "require b.com/y v1.2.3", "require b.com/y v0.0.0-20230101000000-abcdef123456",
            "require b.com/y v1.2.4-0.20230101000000-abcdef123456", "require b.com/y v2.0.0+incompatible",
            "require b.com/y v1.0.0-rc.1", "exclude b.com/y v1.0.0",
            "retract v1.0.0", "retract [v1.0.0, v1.9.9]",
            "replace b.com/y v1.0.0 => c.com/z v1.2.0", "replace b.com/y => ../y", "replace b.com/y => .\\y",
            "replace b.com/y => C:\\y", "replace b.com/y => /abs/y", "replace b.com/y => .",
        ];
        for line in accepted {
            assert!(parse_go_mod(format!("module a.com/x\n{line}\n").as_bytes()).is_ok(), "{line}");
        }
        let rejected: &[(&str, (usize, usize), &str, GoModErrorReason)] = &[
            ("go sometime", (2, 4), "go", GoModErrorReason::InvalidVersion),
            ("go 1", (2, 4), "go", GoModErrorReason::InvalidVersion),
            ("go 1.022", (2, 4), "go", GoModErrorReason::InvalidVersion),
            ("go 0.1", (2, 4), "go", GoModErrorReason::InvalidVersion),
            ("go v1.22", (2, 4), "go", GoModErrorReason::InvalidVersion),
            ("go 1.21-rc1", (2, 4), "go", GoModErrorReason::InvalidVersion),
            ("toolchain stable", (2, 11), "toolchain", GoModErrorReason::InvalidVersion),
            ("toolchain go1x", (2, 11), "toolchain", GoModErrorReason::InvalidVersion),
            ("toolchain 1.22", (2, 11), "toolchain", GoModErrorReason::InvalidVersion),
            ("require b.com/y banana", (2, 17), "require", GoModErrorReason::InvalidVersion),
            ("require b.com/y v1", (2, 17), "require", GoModErrorReason::InvalidVersion),
            ("require b.com/y v1.2.3+meta", (2, 17), "require", GoModErrorReason::InvalidVersion),
            ("require b.com/y v01.2.3", (2, 17), "require", GoModErrorReason::InvalidVersion),
            ("require b.com/y v1.2.3-01", (2, 17), "require", GoModErrorReason::InvalidVersion),
            ("require b.com/y latest", (2, 17), "require", GoModErrorReason::InvalidVersion),
            ("exclude b.com/y 1.0.0", (2, 17), "exclude", GoModErrorReason::InvalidVersion),
            ("retract banana", (2, 9), "retract", GoModErrorReason::InvalidVersion),
            ("retract [v1.0.0, banana]", (2, 18), "retract", GoModErrorReason::InvalidVersion),
            ("replace b.com/y banana => ../y", (2, 17), "replace", GoModErrorReason::InvalidVersion),
            ("replace b.com/y => c.com/z banana", (2, 28), "replace", GoModErrorReason::InvalidVersion),
            ("replace b.com/y => ../y v1.0.0", (2, 25), "replace", GoModErrorReason::InvalidVersion),
            ("replace b.com/y => c.com/z", (2, 20), "replace", GoModErrorReason::MissingReplacementVersion),
        ];
        for (line, at, directive, reason) in rejected {
            let content = format!("module a.com/x\n{line}\n");
            assert_eq!(entry_error(&content), (Some(*at), Some(directive.to_string()), *reason), "{line}");
            assert_eq!(go_module_name_from_content(&content), None, "{line}");
            if !matches!(*directive, "go" | "toolchain") {
                let (_, entry) = line.split_once(' ').unwrap();
                let (location, found, block_reason) = entry_error(&format!("module a.com/x\n{directive} (\n\t{entry}\n)\n"));
                assert_eq!((location.map(|(line, _)| line), found.as_deref(), block_reason), (Some(3), Some(*directive), *reason), "block {line}");
            }
        }
        assert_eq!(
            parse_go_mod(b"module a.com/x\nrequire b.com/y banana\n").unwrap_err().to_string(),
            "go.mod has an invalid `require` version at 2:17"
        );
        // Missing arguments keep their own reason.
        assert_eq!(entry_error("module a.com/x\nrequire b.com/y\n").2, GoModErrorReason::MalformedEntry);
        assert_eq!(entry_error("module a.com/x\ngo\n").2, GoModErrorReason::MissingArgument);
    }

    #[test]
    fn go_work_rejects_invalid_version_tokens() {
        for (content, at) in [
            ("go sometime\nuse .\n", (1, 4)),
            ("toolchain stable\nuse .\n", (1, 11)),
            ("use .\nreplace b.com/y => c.com/z banana\n", (2, 28)),
            ("use .\nreplace (\n\tb.com/y banana => ./y\n)\n", (3, 10)),
        ] {
            let error = parse_go_work(content.as_bytes()).expect_err(content);
            assert_eq!((error.document, error.location, error.reason), (GoDocument::Work, Some(at), GoModErrorReason::InvalidVersion), "{content}");
        }
        assert!(parse_go_work(b"go 1.21rc1\ntoolchain default\nuse .\nreplace b.com/y v1.0.0 => ./y\n").is_ok());
    }

    #[test]
    fn go_work_accepts_every_valid_block_spelling() {
        let manifest = parse_go_work(b"go 1.22\nuse(\n\t./a\n) // end\nuse()\nreplace(\n\tb.com/y => ./y\n)\ngodebug(\n\tdefault=go1.21\n)\n").unwrap();
        assert_eq!(manifest.uses, ["./a"]);
        assert_eq!(manifest.replaced.iter().map(|entry| (entry.path.as_str(), entry.line)).collect::<Vec<_>>(), [("b.com/y", 7)]);
        for (content, at, reason) in [
            ("use(\n\t./a)\n)\n", Some((2, 5)), GoModErrorReason::Block),
            ("use(\n", None, GoModErrorReason::Block),
            ("go(\n", Some((1, 3)), GoModErrorReason::Block),
            ("toolchain()\n", Some((1, 10)), GoModErrorReason::Block),
        ] {
            let error = parse_go_work(content.as_bytes()).expect_err(content);
            assert_eq!((error.location, error.reason), (at, reason), "{content:?}");
        }
    }

    #[test]
    fn go_work_control_lists_uses_and_replacements() {
        let manifest =
            parse_go_work(b"go 1.22\n\nuse (\n\t.\n\t\"./svc\" // quoted\n)\nuse ./other\nreplace b.com/y => ./y\n").unwrap();
        assert_eq!(manifest.uses, [".", "./svc", "./other"]);
        let replaced: Vec<_> = manifest.replaced.iter().map(|entry| (entry.path.as_str(), entry.line, entry.column)).collect();
        assert_eq!(replaced, [("b.com/y", 8, 9)]);
        assert_eq!(parse_go_work(b"").unwrap(), GoWorkManifest { uses: Vec::new(), replaced: Vec::new() });
    }

    #[test]
    fn go_work_malformed_documents_are_located() {
        for (content, at, reason) in [
            ("use\n", Some((1, 1)), GoModErrorReason::MissingArgument),
            ("use ./a ./b\n", Some((1, 9)), GoModErrorReason::MalformedEntry),
            ("replace b.com/y\n", Some((1, 9)), GoModErrorReason::MalformedEntry),
            ("replace (\n\tb.com/y\n)\n", Some((2, 2)), GoModErrorReason::MalformedEntry),
            ("module a.com/x\n", Some((1, 1)), GoModErrorReason::UnknownDirective),
            ("require b.com/y v1.0.0\n", Some((1, 1)), GoModErrorReason::UnknownDirective),
            ("use \"./a\n", Some((1, 1)), GoModErrorReason::Lexical),
            ("use (\n", None, GoModErrorReason::Block),
        ] {
            let error = parse_go_work(content.as_bytes()).expect_err(content);
            assert_eq!((error.document, error.location, error.reason), (GoDocument::Work, at, reason), "{content}");
        }
        assert_eq!(parse_go_work(b"use ./a ./b\n").unwrap_err().to_string(), "go.work has a malformed `use` entry at 1:9");
    }
}
