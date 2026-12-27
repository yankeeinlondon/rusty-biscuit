//! Which package owns a changed path, and which tests read it.
//!
//! Ported from the retired Python planner: `normalized_path`, `is_package_source_path`,
//! `source_paths_by_package`, `suite_owner_paths`, `package_has_tests`
//! (with `_TEST_MARKER`), `change_bucket`, `change_inventory`,
//! `normalized_paths`, `archive_guard_eligible`, `archive_guard_triggered`,
//! `archive_guard_selection_reason`, `worktree_reader`, `committed_reader`,
//! `declared_source_inputs`, `test_input_references`, and
//! `markdown_documents`. The retired Python test-input scanner is
//! [`scan`].
//!
//! The reference passes a test-input "reader" around as a callable
//! `path -> str | None`. Here that is [`InputReader`], with two
//! implementations: [`WorktreeReader`] over the checkout ([`Workspace`]) and
//! [`CommittedReader`] over one commit's tree ([`Tools::git`]). Closures
//! implement it too.

pub mod recipes;
pub mod scan;
pub mod written;

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::discovery::{manifest_directory, package_directories};
use crate::doc::{Json, Object, ObjectExt, key_text, strings};
use crate::error::{PlanError, Result};
use crate::host::{EntryKind, Tools, Workspace};
use crate::tables;

pub use recipes::RecipeChanges;
pub use scan::{Reference, Target};

/// The change-inventory buckets, in the order `schema.CHANGE_BUCKETS` lists
/// them (the order of the inventory's `paths` and `counts` members).
pub const CHANGE_BUCKETS: &[&str] = &["configuration", "documentation", "source", "other"];

/// A test the harness would run (`_TEST_MARKER`): `#[test]` and its
/// path-qualified forms, the attribute macros of `rstest`, `test-case`, and
/// `wasm-bindgen-test`, and `proptest!` blocks.
static TEST_MARKER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"#\[[\s\x1C-\x1F]*(?:[A-Za-z_][\w]*::)*(?:test|rstest|test_case|wasm_bindgen_test)\b",
        r"|\bproptest!",
    ))
    .expect("the test-marker pattern compiles")
});

/// Whether a package-owned path can change compiled or executed behavior
/// (`is_package_source_path`): a `build.rs`, or a file whose lowercased
/// suffix is in [`crate::tables::SOURCE_SUFFIXES`]. That is the table's
/// second definition (line 5977 of the retired Python planner): the module rebinds the
/// name, so the first, shorter list is never read.
///
/// The name is `PurePosixPath(path).name`: trailing slashes and `.`
/// components are not names.
pub fn is_package_source_path(path: &str) -> bool {
    let name = pure_name(path);
    if name == "build.rs" {
        return true;
    }
    suffix(name).is_some_and(|suffix| crate::tables::SOURCE_SUFFIXES.contains(&suffix.to_lowercase().as_str()))
}

/// `PurePosixPath(name).suffix`: the final `.ext` of a name that is not only
/// a leading dot, including the dot.
pub fn suffix(name: &str) -> Option<&str> {
    let index = name.rfind('.')?;
    (index > 0 && index + 1 < name.len()).then(|| &name[index..])
}

/// `PurePosixPath(path).name`: the last component other than empty and `.`.
fn pure_name(path: &str) -> &str {
    path.rsplit('/').find(|part| !part.is_empty() && *part != ".").unwrap_or("")
}

/// `str(PurePosixPath(path))`: slashes collapsed, `.` components dropped,
/// and POSIX's two-slash root kept; `.` for an empty relative path.
fn pure_posix(path: &str) -> String {
    let root = if path.starts_with("//") && !path.starts_with("///") {
        "//"
    } else if path.starts_with('/') {
        "/"
    } else {
        ""
    };
    let parts: Vec<&str> = path.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    if parts.is_empty() && root.is_empty() {
        ".".to_owned()
    } else {
        format!("{root}{}", parts.join("/"))
    }
}

/// `normalized_path`: one spelling for a changed path, whatever the caller's
/// OS produced: backslashes read as `/`, and one leading `./` dropped. Every
/// path comparison of the planner is defined over this form.
pub fn normalized_path(raw_file: &str) -> String {
    let replaced = raw_file.replace('\\', "/");
    match replaced.strip_prefix("./") {
        Some(rest) => rest.to_owned(),
        None => replaced,
    }
}

/// `normalized_paths`: one normalized, stripped, sorted, de-duplicated
/// spelling per non-empty path.
pub fn normalized_paths(raw_files: &[String]) -> Vec<String> {
    raw_files
        .iter()
        .map(|raw| scan::py_strip(&normalized_path(raw)).to_owned())
        .filter(|path| !path.is_empty())
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect()
}

/// `source_paths_by_package`: the changed source paths each package owns,
/// keyed by package ID in first-owned order, each list in the order given.
///
/// `packages` is package ID to metadata record, in metadata order. A path is
/// owned by the deepest package directory containing it.
///
/// # Errors
///
/// As [`package_directories`].
pub fn source_paths_by_package(
    files: &[String],
    root: &Path,
    packages: &[(String, &Object)],
) -> Result<Vec<(String, Vec<String>)>> {
    let directories = package_directories(root, packages)?;
    let mut owned: Vec<(String, Vec<String>)> = Vec::new();
    for raw_file in files {
        let normalized = normalized_path(raw_file);
        if !is_package_source_path(&normalized) {
            continue;
        }
        let changed = pure_posix(&normalized);
        let relative = !changed.starts_with('/');
        for (directory, package_id) in &directories {
            let contains = if directory == "." {
                relative
            } else {
                changed == *directory || changed.starts_with(&format!("{directory}/"))
            };
            if contains {
                push_owned(&mut owned, package_id, normalized.clone());
                break;
            }
        }
    }
    Ok(owned)
}

fn push_owned(owned: &mut Vec<(String, Vec<String>)>, package_id: &str, path: String) {
    match owned.iter_mut().find(|(id, _)| id == package_id) {
        Some((_, paths)) => paths.push(path),
        None => owned.push((package_id.to_owned(), vec![path])),
    }
}

/// `suite_owner_paths`: the changed suite inputs each package owns, keyed by
/// package ID in first-owned order, each list in the order given.
///
/// [`tables::SUITE_OWNER_PATHS`] (exact) outranks
/// [`tables::SUITE_OWNER_PREFIXES`] (first matching prefix). An owner the
/// workspace does not contain selects nothing, and neither does a path in
/// `settled` ([`recipes::RecipeChanges::settled_owners`]).
///
/// # Errors
///
/// A package record without a `name`.
pub fn suite_owner_paths(
    files: &[String],
    packages: &[(String, &Object)],
    settled: &BTreeSet<String>,
) -> Result<Vec<(String, Vec<String>)>> {
    let mut ids_by_name: HashMap<&str, &str> = HashMap::new();
    for (package_id, entry) in packages {
        ids_by_name.insert(entry.require_str("name")?, package_id);
    }
    let mut owned: Vec<(String, Vec<String>)> = Vec::new();
    for raw_file in files {
        let normalized = normalized_path(raw_file);
        if settled.contains(&normalized) {
            continue;
        }
        let mut owners: &[&str] = tables::SUITE_OWNER_PATHS
            .iter()
            .find(|(path, _)| *path == normalized)
            .map_or(&[], |(_, owners)| owners);
        if owners.is_empty() {
            owners = tables::SUITE_OWNER_PREFIXES
                .iter()
                .find(|(prefix, _)| normalized.starts_with(prefix))
                .map_or(&[], |(_, owners)| owners);
        }
        for owner in owners {
            if let Some(package_id) = ids_by_name.get(owner) {
                push_owned(&mut owned, package_id, normalized.clone());
            }
        }
    }
    Ok(owned)
}

/// `package_has_tests`: whether a package's own source declares any test.
///
/// Walks `<package dir>/**/*.rs` in the order Python 3.12's `Path.rglob`
/// visits (the directory itself, then each walked directory's children, a
/// pre-order walk), with each directory's entries in name order where
/// `rglob` uses the filesystem's. Any `.rs` under `tests/` counts as a test,
/// a path with a `target` component is skipped, and an unreadable match is
/// assumed to hold tests (the safe direction schedules the cell).
///
/// # Errors
///
/// As [`manifest_directory`], or a workspace failure.
pub fn package_has_tests(workspace: &dyn Workspace, package: &Object) -> Result<bool> {
    let directory = manifest_directory(workspace.root(), package)?;
    let child = |base: &str, name: &str| {
        if base == "." {
            name.to_owned()
        } else {
            format!("{base}/{name}")
        }
    };
    let examine = |path: &str, relative: &[String]| -> Result<bool> {
        let Some(entries) = workspace.list(path)? else {
            return Ok(false);
        };
        for entry in entries {
            if !entry.name.ends_with(".rs") {
                continue;
            }
            let mut parts = relative.to_vec();
            parts.push(entry.name.clone());
            if parts.iter().any(|part| part == "target") {
                continue;
            }
            if parts[0] == "tests" {
                return Ok(true);
            }
            match workspace.read(&child(path, &entry.name))? {
                None => return Ok(true),
                Some(bytes) => {
                    if TEST_MARKER.is_match(&String::from_utf8_lossy(&bytes)) {
                        return Ok(true);
                    }
                }
            }
        }
        Ok(false)
    };
    if examine(&directory, &[])? {
        return Ok(true);
    }
    let mut stack: Vec<(String, Vec<String>)> = vec![(directory, Vec::new())];
    while let Some((path, relative)) = stack.pop() {
        let Some(entries) = workspace.list(&path)? else {
            continue;
        };
        let directories: Vec<(String, Vec<String>)> = entries
            .iter()
            .filter(|entry| entry.kind == EntryKind::Dir && !entry.link)
            .map(|entry| {
                let mut parts = relative.clone();
                parts.push(entry.name.clone());
                (child(&path, &entry.name), parts)
            })
            .collect();
        for (directory, parts) in &directories {
            if examine(directory, parts)? {
                return Ok(true);
            }
        }
        stack.extend(directories.into_iter().rev());
    }
    Ok(false)
}

/// `change_bucket`: the one inventory bucket a normalized `path` belongs to.
/// What a file is outranks where it sits; `other` is a deliberate answer
/// (an extension-less `LICENSE`).
pub fn change_bucket(path: &str) -> &'static str {
    let name = path.rsplit('/').next().unwrap_or(path);
    let suffix = suffix(pure_name(name)).map(str::to_lowercase).unwrap_or_default();
    let suffix = suffix.as_str();
    if tables::SOURCE_SUFFIXES.contains(&suffix) {
        return "source";
    }
    if tables::DOCUMENTATION_SUFFIXES.contains(&suffix) {
        return "documentation";
    }
    if tables::CONFIGURATION_SUFFIXES.contains(&suffix)
        || tables::CONFIGURATION_NAMES.contains(&name.to_lowercase().as_str())
    {
        return "configuration";
    }
    let parts: Vec<&str> = path.split('/').collect();
    if parts[..parts.len() - 1].contains(&"docs") {
        return "documentation";
    }
    if path.starts_with(".github/") {
        return "configuration";
    }
    "other"
}

/// `change_inventory`: what changed, classified once.
///
/// A full-scope run consulted no diff, so it records `diff_available: false`
/// with a reason instead of empty buckets. Otherwise `paths` (each bucket
/// sorted and de-duplicated), `counts` (per bucket, then `total`), and
/// `deleted` ([`normalized_paths`] of `deleted`, a subset of `files`).
pub fn change_inventory(files: &[String], full_scope: bool, deleted: &[String]) -> Object {
    if full_scope {
        return crate::obj! {
            "diff_available" => false,
            "reason" => "explicit full-scope request selects every package; no diff was consulted",
        };
    }
    let mut buckets: BTreeMap<&str, BTreeSet<String>> =
        CHANGE_BUCKETS.iter().map(|bucket| (*bucket, BTreeSet::new())).collect();
    for raw_file in files {
        let path = scan::py_strip(&normalized_path(raw_file)).to_owned();
        if !path.is_empty() {
            buckets.entry(change_bucket(&path)).or_default().insert(path);
        }
    }
    let mut paths = Object::new();
    let mut counts = Object::new();
    let mut total = 0usize;
    for bucket in CHANGE_BUCKETS {
        let entries = &buckets[bucket];
        paths.insert(bucket, strings(entries));
        counts.insert(bucket, Json::from(entries.len()));
        total += entries.len();
    }
    counts.insert("total", Json::from(total));
    crate::obj! {
        "diff_available" => true,
        "paths" => paths,
        "counts" => counts,
        "deleted" => strings(normalized_paths(deleted)),
    }
}

/// `archive_guard_eligible`: whether a normalized path is in the
/// archive-path guard's scan domain (`test_toolkit::archive_guard::is_eligible`):
/// a `.rs` file that is not a `build.rs` and has no component in
/// [`tables::ARCHIVE_GUARD_SKIPPED_DIRS`].
pub fn archive_guard_eligible(path: &str) -> bool {
    if !path.ends_with(".rs") {
        return false;
    }
    if path.rsplit('/').next() == Some("build.rs") {
        return false;
    }
    !path.split('/').any(|part| tables::ARCHIVE_GUARD_SKIPPED_DIRS.contains(&part))
}

/// `archive_guard_triggered`: source the guard scans, or one of its own
/// declared inputs ([`tables::ARCHIVE_GUARD_OWN_INPUTS`]).
pub fn archive_guard_triggered(path: &str) -> bool {
    archive_guard_eligible(path) || tables::ARCHIVE_GUARD_OWN_INPUTS.contains(&path)
}

/// `archive_guard_selection_reason`: why this run selects the archive-path
/// guard, or `None`.
///
/// Never when `scheduled` omits [`tables::LINT_ENVIRONMENT`]; otherwise a
/// full-scope request, or the first changed or deleted path in sorted
/// normalized order that [`archive_guard_triggered`] admits.
pub fn archive_guard_selection_reason(
    files: &[String],
    full_scope: bool,
    deleted: &[String],
    scheduled: &BTreeSet<String>,
) -> Option<String> {
    if !scheduled.contains(tables::LINT_ENVIRONMENT) {
        return None;
    }
    if full_scope {
        return Some("full-scope request".to_owned());
    }
    let mut all = files.to_vec();
    all.extend(deleted.iter().cloned());
    normalized_paths(&all)
        .into_iter()
        .find(|path| archive_guard_triggered(path))
        .map(|trigger| format!("changed path {trigger}"))
}

/// A test-input reader: a repository file's text, or `None` when it is
/// absent or not UTF-8 text (the reference's `Callable[[str], str | None]`).
///
/// An `Err` is a failure the reference would raise (a committed blob Git
/// cannot read) or a host refusal (a corpus replay refusing an unrecorded
/// read); either aborts the plan.
pub trait InputReader {
    fn read(&self, path: &str) -> Result<Option<String>>;
}

impl<F> InputReader for F
where
    F: Fn(&str) -> Result<Option<String>>,
{
    fn read(&self, path: &str) -> Result<Option<String>> {
        self(path)
    }
}

/// [`worktree_reader`]'s reader.
pub struct WorktreeReader<'a> {
    workspace: &'a dyn Workspace,
}

/// `worktree_reader`: a test-input reader over the checkout. Every selection
/// boundary plans from a checkout that is the head tree, so the checkout is
/// the source the plan describes.
pub fn worktree_reader(workspace: &dyn Workspace) -> WorktreeReader<'_> {
    WorktreeReader { workspace }
}

impl InputReader for WorktreeReader<'_> {
    /// `Path.read_text(encoding="utf-8")`, which decodes with universal
    /// newlines: `\r\n` and a lone `\r` read as `\n`. Line numbers and every
    /// scanner pattern see that text, so the translation is part of parity.
    fn read(&self, path: &str) -> Result<Option<String>> {
        let Some(bytes) = self.workspace.read(path)? else {
            return Ok(None);
        };
        Ok(String::from_utf8(bytes).ok().map(|text| universal_newlines(&text)))
    }
}

fn universal_newlines(text: &str) -> String {
    if !text.contains('\r') {
        return text.to_owned();
    }
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// One committed blob as `git cat-file --batch` answered it.
#[derive(Debug, Clone)]
enum Blob {
    /// A UTF-8 blob's text.
    Text(String),
    /// Not a blob, or not UTF-8: reads as absent.
    Absent,
    /// Git did not answer with an object (`missing`, `ambiguous`).
    Unreadable,
}

/// [`committed_reader`]'s reader.
///
/// The reference streams one `git cat-file --batch` process; [`Tools::git`]
/// takes one stdin, so the first read asks for every tracked `.rs` and `.md`
/// blob (the only files the test-input search reads) in one batch and keeps
/// the answers. A path outside that batch is asked for alone.
pub struct CommittedReader<'a> {
    tools: &'a dyn Tools,
    root: PathBuf,
    commit: String,
    tracked: BTreeSet<String>,
    blobs: RefCell<Option<HashMap<String, Blob>>>,
}

/// `committed_reader`: a test-input reader over `commit`'s tree. A path
/// outside `tracked` (or holding a newline), or a blob that is not UTF-8,
/// reads as absent, exactly as [`worktree_reader`] treats a missing or
/// undecodable file; no newline translation is applied, as `bytes.decode`
/// applies none.
pub fn committed_reader<'a>(
    tools: &'a dyn Tools,
    root: &Path,
    commit: &str,
    tracked: BTreeSet<String>,
) -> CommittedReader<'a> {
    CommittedReader {
        tools,
        root: root.to_owned(),
        commit: commit.to_owned(),
        tracked,
        blobs: RefCell::new(None),
    }
}

impl CommittedReader<'_> {
    fn batch(&self, paths: &[&str]) -> Result<HashMap<String, Blob>> {
        let mut request = Vec::new();
        for path in paths {
            request.extend_from_slice(format!("{}:{path}\n", self.commit).as_bytes());
        }
        let output = self.tools.git(&self.root, &["cat-file", "--batch"], &request)?;
        Ok(parse_batch(&output.stdout, paths))
    }
}

/// Pairs each requested path with its answer in `git cat-file --batch`
/// output: `<oid> <type> <size>\n<content>\n` for an object, one line naming
/// the request for anything else. An answer that is cut short leaves the
/// remaining paths unreadable.
fn parse_batch(stdout: &[u8], paths: &[&str]) -> HashMap<String, Blob> {
    let mut blobs = HashMap::new();
    let mut offset = 0usize;
    for path in paths {
        let line_end = stdout[offset.min(stdout.len())..]
            .iter()
            .position(|&c| c == b'\n')
            .map(|index| offset + index);
        let Some(line_end) = line_end else {
            blobs.insert((*path).to_owned(), Blob::Unreadable);
            offset = stdout.len();
            continue;
        };
        let header: Vec<&[u8]> = stdout[offset..line_end]
            .split(u8::is_ascii_whitespace)
            .filter(|field| !field.is_empty())
            .collect();
        offset = line_end + 1;
        let size = (header.len() == 3)
            .then(|| std::str::from_utf8(header[2]).ok()?.parse::<usize>().ok())
            .flatten();
        let Some(size) = size else {
            blobs.insert((*path).to_owned(), Blob::Unreadable);
            continue;
        };
        let end = (offset + size).min(stdout.len());
        let data = &stdout[offset..end];
        offset = (end + 1).min(stdout.len());
        let blob = if header[1] != b"blob" {
            Blob::Absent
        } else {
            std::str::from_utf8(data).map_or(Blob::Absent, |text| Blob::Text(text.to_owned()))
        };
        blobs.insert((*path).to_owned(), blob);
    }
    blobs
}

impl InputReader for CommittedReader<'_> {
    fn read(&self, path: &str) -> Result<Option<String>> {
        if !self.tracked.contains(path) || path.contains('\n') {
            return Ok(None);
        }
        if self.blobs.borrow().is_none() {
            let wanted: Vec<&str> = self
                .tracked
                .iter()
                .map(String::as_str)
                .filter(|tracked| !tracked.contains('\n') && (tracked.ends_with(".rs") || tracked.ends_with(".md")))
                .collect();
            let blobs = self.batch(&wanted)?;
            *self.blobs.borrow_mut() = Some(blobs);
        }
        let known = self.blobs.borrow().as_ref().and_then(|blobs| blobs.get(path).cloned());
        let blob = match known {
            Some(blob) => blob,
            None => self.batch(&[path])?.remove(path).unwrap_or(Blob::Unreadable),
        };
        match blob {
            Blob::Text(text) => Ok(Some(text)),
            Blob::Absent => Ok(None),
            Blob::Unreadable => {
                let short: String = self.commit.chars().take(9).collect();
                Err(PlanError::runtime(format!(
                    "git cat-file cannot read tracked {} at {short}",
                    py_repr(path)
                )))
            }
        }
    }
}

/// Python's `repr` of a string, for messages that quote one with `!r`.
fn py_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') { '"' } else { '\'' };
    let mut out = String::new();
    out.push(quote);
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            c if (c as u32) < 0x20 || c as u32 == 0x7f => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// `declared_source_inputs`: each declared `source_inputs` path mapped to
/// the packages that declared it. `policy` is package name to its CI policy
/// record (`package_ci_policy`).
///
/// # Errors
///
/// A record that is not an object, or `source_inputs` that is not a list of
/// strings.
pub fn declared_source_inputs(policy: &Object) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let mut declared: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (name, record) in policy.iter() {
        let name = key_text(name);
        let record = record
            .as_object()
            .ok_or_else(|| PlanError::runtime(format!("{name}: a CI policy record must be an object")))?;
        let paths = match record.get("source_inputs") {
            None => Vec::new(),
            Some(_) => record
                .strings_of("source_inputs")
                .ok_or_else(|| PlanError::runtime(format!("{name}: source_inputs must be a list of strings")))?,
        };
        for path in paths {
            declared.entry(path).or_default().insert(name.clone());
        }
    }
    Ok(declared)
}

/// `test_input_references`: every place compiled code names one of the
/// changed `paths`.
///
/// Source paths are left out unless a package declared the path in its
/// `source-inputs`, and then only that package's references count. Paths
/// under [`tables::INTERNAL_PROMPT_PREFIXES`] are never test inputs. A
/// Markdown document that transcludes a changed path (directly or through
/// other documents) is searched too, and a test reference to it is reported
/// against the changed path; a product embed is not, since it holds the
/// document's text, not what it transcludes.
///
/// A declared test's own read of a Just file whose recipes run the same is
/// left out, and one whose recipes changed is reported even where its source
/// does not name the changed file (`recipes`).
///
/// `documents` replaces [`markdown_documents`]' search when given (the
/// committed-tree caller lists them from Git). The result keeps the scan's
/// order with duplicates removed.
///
/// # Errors
///
/// A reader or workspace failure, or malformed package metadata.
#[allow(clippy::too_many_arguments)]
pub fn test_input_references(
    paths: &[String],
    workspace: &dyn Workspace,
    packages: &[(String, &Object)],
    reader: &dyn InputReader,
    include_slow: &BTreeSet<String>,
    source_inputs: &BTreeMap<String, BTreeSet<String>>,
    documents: Option<&[String]>,
    recipes: &RecipeChanges,
) -> Result<Vec<Reference>> {
    let none = BTreeMap::new();
    let found = input_references(paths, workspace, packages, reader, include_slow, source_inputs, &none, documents, recipes)?;
    Ok(found.references)
}

/// What [`input_references`] found.
#[derive(Debug, Clone, Default)]
pub struct InputReferences {
    pub references: Vec<Reference>,
    /// Every embed of a changed path the search saw, those a declared recipe
    /// test then settled included.
    pub embeds: Vec<Reference>,
}

/// [`test_input_references`], where a changed source path also counts for
/// the packages `embeds` lists under it, whose tests compile its text in.
///
/// # Errors
///
/// As [`test_input_references`].
#[allow(clippy::too_many_arguments)]
pub fn input_references(
    paths: &[String],
    workspace: &dyn Workspace,
    packages: &[(String, &Object)],
    reader: &dyn InputReader,
    include_slow: &BTreeSet<String>,
    source_inputs: &BTreeMap<String, BTreeSet<String>>,
    embeds: &BTreeMap<String, BTreeSet<String>>,
    documents: Option<&[String]>,
    recipes: &RecipeChanges,
) -> Result<InputReferences> {
    let candidates: Vec<String> = normalized_paths(paths)
        .into_iter()
        .filter(|path| {
            !tables::INTERNAL_PROMPT_PREFIXES.iter().any(|prefix| path.starts_with(prefix))
                && (!is_package_source_path(path) || source_inputs.contains_key(path) || embeds.contains_key(path))
        })
        .collect();
    if candidates.is_empty() {
        return Ok(InputReferences::default());
    }
    let searched;
    let documents = match documents {
        Some(documents) => documents,
        None => {
            searched = markdown_documents(workspace, &candidates)?;
            &searched
        }
    };
    let reached = scan::transcluding_documents(&candidates, documents, reader)?;
    let root = workspace.root().to_string_lossy().replace('\\', "/");
    let targets = scan::targets_from_metadata(packages.iter().map(|(_, package)| *package), &root)?;
    let mut scanned = candidates.clone();
    scanned.extend(reached.keys().cloned());
    let mut references: Vec<Reference> = Vec::new();
    let mut embedded: Vec<Reference> = Vec::new();
    for reference in scan::scan(&targets, reader, &scanned, include_slow)? {
        let named = reference.path.clone();
        // Built once: this runs for every changed path of every reference.
        let below = format!("{named}/");
        let inside = |path: &str| path == named || path.starts_with(&below);
        if reference.embedded {
            embedded.push(reference.clone());
        }
        let settled = !reference.product
            && reference.unit.as_ref().is_some_and(|unit| {
                recipes.settled_reads.contains(&(named.clone(), reference.package.clone(), unit.clone()))
            });
        if !settled && candidates.iter().any(|path| inside(path)) {
            references.push(reference.clone());
        }
        if reference.product {
            continue;
        }
        let transcluded: BTreeSet<&String> = reached
            .iter()
            .filter(|(document, _)| inside(document))
            .flat_map(|(_, paths)| paths)
            .collect();
        for path in transcluded {
            references.push(Reference {
                path: path.clone(),
                ..reference.clone()
            });
        }
    }
    references.extend(recipes.readers.iter().cloned());
    let mut seen = std::collections::HashSet::new();
    let references = references
        .into_iter()
        .filter(|reference| seen.insert(reference.clone()))
        .filter(|reference| {
            !is_package_source_path(&reference.path)
                || source_inputs
                    .get(&reference.path)
                    .is_some_and(|packages| packages.contains(&reference.package))
                || reference.embedded
                    && embeds.get(&reference.path).is_some_and(|packages| packages.contains(&reference.package))
        })
        .collect();
    Ok(InputReferences { references, embeds: embedded })
}

/// `markdown_documents`: the Markdown files that could transclude one of
/// `paths`, found under each path's top-level directory (a path at the
/// repository root has none).
///
/// `os.walk` order with sorted names: each directory's `.md` files, then its
/// subdirectories depth first; `.git`, `target`, and `node_modules` are not
/// entered.
///
/// # Errors
///
/// A workspace failure.
pub fn markdown_documents(workspace: &dyn Workspace, paths: &[String]) -> Result<Vec<String>> {
    const SKIPPED: &[&str] = &[".git", "target", "node_modules"];
    let tops: BTreeSet<&str> = paths
        .iter()
        .filter(|path| path.contains('/'))
        .map(|path| path.split('/').next().unwrap_or(""))
        .collect();
    let mut documents = Vec::new();
    for top in tops {
        // `root / ""` and `root / "."` are the root itself, whose relative
        // spelling is `.`; its subdirectories are spelled without the dot.
        let start = if top.is_empty() { "." } else { top };
        let mut stack = vec![start.to_owned()];
        while let Some(directory) = stack.pop() {
            let Some(entries) = workspace.list(&directory)? else {
                continue;
            };
            for entry in &entries {
                if entry.kind != EntryKind::Dir && entry.name.ends_with(".md") {
                    documents.push(format!("{directory}/{}", entry.name));
                }
            }
            let children: Vec<String> = entries
                .iter()
                .filter(|entry| {
                    entry.kind == EntryKind::Dir && !entry.link && !SKIPPED.contains(&entry.name.as_str())
                })
                .map(|entry| {
                    if directory == "." {
                        entry.name.clone()
                    } else {
                        format!("{directory}/{}", entry.name)
                    }
                })
                .collect();
            stack.extend(children.into_iter().rev());
        }
    }
    Ok(documents)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_posix_matches_pure_posix_path() {
        assert_eq!(pure_posix("a//b/./c/"), "a/b/c");
        assert_eq!(pure_posix(""), ".");
        assert_eq!(pure_posix("//x"), "//x");
        assert_eq!(pure_posix("///x"), "/x");
        assert_eq!(pure_name("a/b.rs/"), "b.rs");
        assert_eq!(pure_name("a/."), "a");
    }

    #[test]
    fn batch_answers_pair_with_their_requests() {
        let stdout = b"aaaa blob 2\nhi\nc:x missing\nbbbb tree 0\n\ncccc blob 1\n\xff\n";
        let blobs = parse_batch(stdout, &["a.md", "x", "dir", "bad.rs"]);
        assert!(matches!(&blobs["a.md"], Blob::Text(text) if text == "hi"));
        assert!(matches!(blobs["x"], Blob::Unreadable));
        assert!(matches!(blobs["dir"], Blob::Absent));
        assert!(matches!(blobs["bad.rs"], Blob::Absent));
    }

    #[test]
    fn a_truncated_batch_leaves_the_rest_unreadable() {
        let blobs = parse_batch(b"aaaa blob 2\nhi\n", &["a.md", "b.md"]);
        assert!(matches!(blobs["b.md"], Blob::Unreadable));
    }

    #[test]
    fn repr_quotes_like_python() {
        assert_eq!(py_repr("a/b.rs"), "'a/b.rs'");
        assert_eq!(py_repr("it's"), "\"it's\"");
        assert_eq!(py_repr("a\tb"), "'a\\tb'");
    }
}
