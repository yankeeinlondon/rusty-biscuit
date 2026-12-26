//! Committed diffs and the NUL argument tail.
//!
//! Ports of `diff_scope.parse_name_status` and `diff_scope.arguments`,
//! the retired Python planner's `git_changes` and `expand_arguments_file`, and
//! argparse's reading of the `--deleted … --renamed-from … -- <path>…` tail;
//! [`committed_changes`] is the gix diff of `scripts/ci-push/git.rs`.
//!
//! Paths are `String`s. Where the reference decodes a path with
//! `os.fsdecode` (on POSIX, undecodable bytes become lone surrogates), the
//! planner refuses a path that is not UTF-8: a surrogate-escaped name cannot
//! cross into the plan's JSON or onto Windows unchanged, so passing it on
//! would only move the failure.

use std::path::Path;

use gix::bstr::{BStr, ByteSlice};
use gix::object::tree::diff::ChangeDetached;

use crate::discovery::python::repr_str;
use crate::error::{PlanError, Result};
use crate::host::Tools;

/// The path lists the planner takes for one comparison, in the order
/// `git diff --name-status` reports them.
///
/// `deleted` is a subset of `changed`; `renamed_from` (a rename's source) is
/// disjoint from it. A copy contributes its destination only. Nothing is
/// sorted or deduplicated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ChangedPaths {
    pub changed: Vec<String>,
    pub deleted: Vec<String>,
    pub renamed_from: Vec<String>,
}

impl ChangedPaths {
    /// The planner's NUL-delimited argument tail, byte-identical to
    /// `diff_scope.arguments`: `--deleted` and `--renamed-from` pairs, then
    /// `--`, then the changed paths, each NUL-terminated. An empty diff is
    /// `--` alone.
    pub fn arguments_file(&self) -> Vec<u8> {
        let mut out = Vec::new();
        let mut push = |part: &str| {
            out.extend_from_slice(part.as_bytes());
            out.push(0);
        };
        for path in &self.deleted {
            push("--deleted");
            push(path);
        }
        for path in &self.renamed_from {
            push("--renamed-from");
            push(path);
        }
        push("--");
        for path in &self.changed {
            push(path);
        }
        out
    }
}

/// The changed, deleted, and renamed-away paths of one
/// `git diff --name-status -z` stream (`diff_scope.parse_name_status`).
///
/// A status and each of its paths are separate NUL-terminated records; a
/// rename (`R…`) or copy (`C…`) carries source then destination, and the
/// destination is the changed path. One trailing terminator is allowed.
///
/// # Errors
///
/// A runtime error (the reference's `ValueError` text) when a status has no
/// path or a rename or copy has no destination: a truncated diff is a broken
/// boundary, not an empty change set. Also when a path is not UTF-8.
pub fn parse_name_status(stream: &[u8]) -> Result<ChangedPaths> {
    let mut records: Vec<&[u8]> = stream.split(|byte| *byte == 0).collect();
    if records.last() == Some(&&b""[..]) {
        records.pop();
    }
    let lossy = |bytes: &[u8]| repr_str(&String::from_utf8_lossy(bytes));
    let mut paths = ChangedPaths::default();
    let mut index = 0;
    while index < records.len() {
        let status = records[index];
        index += 1;
        let Some(&first) = records.get(index) else {
            return Err(PlanError::runtime(format!(
                "status {} has no path; the diff stream is truncated",
                lossy(status)
            )));
        };
        let mut path = first;
        index += 1;
        let code = status.first().copied();
        if matches!(code, Some(b'R' | b'C')) {
            let Some(&destination) = records.get(index) else {
                return Err(PlanError::runtime(format!(
                    "status {} names {} but has no destination",
                    lossy(status),
                    lossy(path)
                )));
            };
            if code == Some(b'R') {
                paths.renamed_from.push(utf8(path)?);
            }
            path = destination;
            index += 1;
        }
        let path = utf8(path)?;
        if code == Some(b'D') {
            paths.deleted.push(path.clone());
        }
        paths.changed.push(path);
    }
    Ok(paths)
}

fn utf8(bytes: &[u8]) -> Result<String> {
    String::from_utf8(bytes.to_vec()).map_err(|_| {
        PlanError::runtime(format!(
            "the changed path {} is not valid UTF-8",
            repr_str(&String::from_utf8_lossy(bytes))
        ))
    })
}

/// The first `count` characters, as Python's `text[:count]`.
fn prefix(text: &str, count: usize) -> &str {
    text.char_indices().nth(count).map_or(text, |(end, _)| &text[..end])
}

/// `(changed, deleted, renamed_from)` between two revisions, as the
/// workflow's diff yields them (`git_changes`), from
/// [`Tools::git_name_status`].
///
/// # Errors
///
/// A runtime error when Git cannot produce the diff. An unreadable anchor
/// must stop planning: the caller never substitutes an empty change list,
/// which would claim nothing changed.
pub fn git_changes(anchor: &str, head: &str, root: &Path, tools: &dyn Tools) -> Result<ChangedPaths> {
    let output = tools.git_name_status(root, anchor, head)?;
    if output.status != 0 {
        return Err(PlanError::runtime(format!(
            "git diff {}..{} failed: {}",
            prefix(anchor, 9),
            prefix(head, 9),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    parse_name_status(&output.stdout)
}

/// The tokens of an `--arguments-file` (`expand_arguments_file`'s split):
/// NUL-delimited, with one trailing terminator allowed (so `a\0\0` is `a`
/// and an empty path).
///
/// # Errors
///
/// A runtime error when a token is not UTF-8 (where the reference's
/// `os.fsdecode` would carry surrogates on POSIX; see the module docs).
pub fn split_argument_tail(bytes: &[u8]) -> Result<Vec<String>> {
    let mut tokens: Vec<&[u8]> = bytes.split(|byte| *byte == 0).collect();
    if tokens.last() == Some(&&b""[..]) {
        tokens.pop();
    }
    tokens
        .into_iter()
        .enumerate()
        .map(|(index, token)| {
            String::from_utf8(token.to_vec()).map_err(|_| {
                PlanError::runtime(format!(
                    "affected_scope: --arguments-file token {} is not valid UTF-8: {}",
                    index + 1,
                    repr_str(&String::from_utf8_lossy(token))
                ))
            })
        })
        .collect()
}

/// `argv` with `--arguments-file FILE` replaced by FILE's tokens, appended
/// after every other argument (`expand_arguments_file`).
///
/// Only the exact token `--arguments-file` is expanded, at its first
/// occurrence, as the reference matches it; `read` returns the file's bytes.
///
/// # Errors
///
/// A runtime error when the flag has no operand, `read` fails, or a token is
/// not UTF-8.
pub fn expand_arguments_file(
    argv: &[String],
    read: impl FnOnce(&str) -> std::io::Result<Vec<u8>>,
) -> Result<Vec<String>> {
    let Some(index) = argv.iter().position(|argument| argument == "--arguments-file") else {
        return Ok(argv.to_vec());
    };
    let Some(source) = argv.get(index + 1) else {
        return Err(PlanError::runtime("affected_scope: --arguments-file needs a path"));
    };
    let bytes = read(source)
        .map_err(|error| PlanError::runtime(format!("affected_scope: cannot read --arguments-file {source}: {error}")))?;
    let mut arguments: Vec<String> = argv[..index].to_vec();
    arguments.extend_from_slice(&argv[index + 2..]);
    arguments.extend(split_argument_tail(&bytes)?);
    Ok(arguments)
}

/// The flags of the argument tail.
const TAIL_FLAGS: [&str; 2] = ["--deleted", "--renamed-from"];

/// Reads the diff's argument tail as the reference's argparse parser does
/// for `--deleted PATH` and `--renamed-from PATH` (each repeatable, also as
/// `--flag=PATH`) and the `files` positional (`nargs="*"`).
///
/// argparse rules kept: a token starting with `-` (other than `-` alone, a
/// negative number, or one containing a space) is an option, so it cannot be
/// a flag's operand; the first `--` makes every later token positional and
/// is itself dropped; the positional is consumed once, at its first run of
/// positional tokens, so positionals after an option that follows that run
/// are unrecognized. Not kept: abbreviated flags (argparse would expand a
/// unique prefix of any planner option; this reader sees only the tail).
///
/// # Errors
///
/// A usage error with argparse's message for a flag without an operand, or
/// for unrecognized tokens.
pub fn parse_argument_tail(tokens: &[String]) -> Result<ChangedPaths> {
    let separator = tokens.iter().position(|token| token == "--");
    let is_option = |index: usize| separator.is_none_or(|separator| index < separator) && looks_like_option(&tokens[index]);
    let mut paths = ChangedPaths::default();
    let mut extras: Vec<String> = Vec::new();
    let mut files_consumed = false;
    let mut index = 0;
    while index < tokens.len() {
        let token = &tokens[index];
        if Some(index) != separator && is_option(index) {
            let (flag, inline) = match token.split_once('=') {
                Some((flag, value)) if TAIL_FLAGS.contains(&flag) => (flag, Some(value.to_owned())),
                _ => (token.as_str(), None),
            };
            let list = match flag {
                "--deleted" => Some(&mut paths.deleted),
                "--renamed-from" => Some(&mut paths.renamed_from),
                _ => None,
            };
            let Some(list) = list else {
                extras.push(token.clone());
                index += 1;
                continue;
            };
            index += 1;
            let value = match inline {
                Some(value) => value,
                None if index < tokens.len() && Some(index) != separator && !is_option(index) => {
                    index += 1;
                    tokens[index - 1].clone()
                }
                None => return Err(PlanError::usage(format!("argument {flag}: expected one argument"))),
            };
            list.push(value);
            continue;
        }
        let start = index;
        while index < tokens.len() && (Some(index) == separator || !is_option(index)) {
            index += 1;
        }
        let mut run: Vec<String> = tokens[start..index].to_vec();
        if files_consumed {
            extras.append(&mut run);
            continue;
        }
        if let Some(position) = run.iter().position(|token| token == "--") {
            run.remove(position);
        }
        paths.changed = run;
        files_consumed = true;
    }
    if !extras.is_empty() {
        return Err(PlanError::usage(format!("unrecognized arguments: {}", extras.join(" "))));
    }
    Ok(paths)
}

/// Whether argparse would read `token` as an option string (`_parse_optional`
/// for a parser with no option that looks like a negative number).
fn looks_like_option(token: &str) -> bool {
    if !token.starts_with('-') || token.len() == 1 {
        return false;
    }
    let flag = token.split_once('=').map_or(token, |(flag, _)| flag);
    if TAIL_FLAGS.contains(&flag) {
        return true;
    }
    let negative_number = {
        let digits = &token[1..];
        let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
        let all_digits = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
        if digits.contains('.') {
            all_digits(whole) && !fraction.is_empty() && all_digits(fraction)
        } else {
            !whole.is_empty() && all_digits(whole)
        }
    };
    !negative_number && !token.contains(' ')
}

/// The committed comparison `git diff --name-status -z BASE HEAD` makes,
/// read from the object database with gix (moved from
/// `scripts/ci-push/git.rs`).
///
/// Uses Git's default rename detection regardless of the user's
/// `diff.renames`: renames at 50% similarity, empty files included, no
/// copies, rename limit 1000, so the plan is the one hosted CI computes.
/// Similarity is gix's estimate, not Git's, so the two can disagree on a
/// pair near the threshold, or on which of several identical deleted files
/// fewer identical additions pair with.
///
/// # Errors
///
/// A runtime error, prefixed as [`git_changes`]'s, when the repository
/// cannot be opened, a revision does not name a commit, the trees cannot be
/// diffed, or a changed path is not UTF-8.
pub fn committed_changes(repository: &Path, base: &str, head: &str) -> Result<ChangedPaths> {
    let failed = |error: &dyn std::fmt::Display| {
        PlanError::runtime(format!("git diff {}..{} failed: {error}", prefix(base, 9), prefix(head, 9)))
    };
    let repository = gix::open(repository).map_err(|error| failed(&error))?;
    let tree_of = |revision: &str| -> Result<gix::Tree<'_>> {
        let id = repository
            .rev_parse_single(revision)
            .map_err(|error| failed(&error))?;
        let commit = id
            .object()
            .map_err(|error| failed(&error))?
            .peel_to_commit()
            .map_err(|error| failed(&error))?;
        commit.tree().map_err(|error| failed(&error))
    };
    let old = tree_of(base)?;
    let new = tree_of(head)?;
    let rewrites = gix::diff::Rewrites {
        // Git pairs an empty deletion with an empty addition (`R100`).
        track_empty: true,
        ..gix::diff::Rewrites::default()
    };
    let options = gix::diff::Options::default().with_rewrites(Some(rewrites));
    let changes = repository
        .diff_tree_to_tree(&old, &new, options)
        .map_err(|error| failed(&error))?;
    classify(&changes)
}

enum RecordKind<'a> {
    Changed,
    Deleted,
    Renamed { source: &'a BStr },
}

fn classify(changes: &[ChangeDetached]) -> Result<ChangedPaths> {
    let mut records: Vec<(&BStr, RecordKind<'_>)> = Vec::with_capacity(changes.len());
    for change in changes {
        // Directories are not paths `--name-status` prints; their files are
        // reported one by one.
        let record = match change {
            ChangeDetached::Addition { location, entry_mode, .. }
            | ChangeDetached::Modification { location, entry_mode, .. } => {
                (!entry_mode.is_tree()).then_some((location.as_bstr(), RecordKind::Changed))
            }
            ChangeDetached::Deletion { location, entry_mode, .. } => {
                (!entry_mode.is_tree()).then_some((location.as_bstr(), RecordKind::Deleted))
            }
            ChangeDetached::Rewrite { source_location, location, entry_mode, copy, .. } => {
                (!entry_mode.is_tree()).then_some((
                    location.as_bstr(),
                    if *copy {
                        RecordKind::Changed
                    } else {
                        RecordKind::Renamed { source: source_location.as_bstr() }
                    },
                ))
            }
        };
        records.extend(record);
    }
    // Git orders the queue by path, a rename at its destination; a stable
    // sort by bytes reproduces that order.
    records.sort_by(|left, right| left.0.cmp(right.0));

    let mut paths = ChangedPaths::default();
    for (destination, kind) in records {
        let destination = utf8(destination)?;
        match kind {
            RecordKind::Changed => {}
            RecordKind::Deleted => paths.deleted.push(destination.clone()),
            RecordKind::Renamed { source } => paths.renamed_from.push(utf8(source)?),
        }
        paths.changed.push(destination);
    }
    Ok(paths)
}
