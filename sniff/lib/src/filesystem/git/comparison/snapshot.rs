//! The inputs of a comparison besides the two commits.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use gix::ObjectId;
use gix::bstr::ByteSlice as _;
use gix::objs::Kind;

use super::object_stores;
use super::settings::{InvalidSetting, MergeSettings, boolean};
use crate::{Result, SniffError};

/// Variables that make Git read another history, object store or ref store
/// than the repository's own. None of them can be captured, so a comparison
/// under one is refused rather than made from other inputs than Git's.
const UNSUPPORTED_OVERRIDES: [&str; 7] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_GRAFT_FILE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_OBJECT_DIRECTORY",
    "GIT_REFERENCE_BACKEND",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
];

/// Replacements Git follows from one object before it gives up
/// (`MAXREPLACEDEPTH` in `replace-object.c`, whose last lookup must find none).
const MAX_REPLACEMENT_CHAIN: usize = 4;

/// What one repository contributes to a comparison, read once before any
/// count and never read again.
///
/// Every field was read completely: a ref store or object format the reader
/// cannot handle, or a malformed record, is an error and not an absent value.
/// The exception is `merge_settings`, which only a prediction needs. Paths are
/// absolute.
#[derive(Debug)]
pub(crate) struct RepositorySnapshot {
    repository: gix::ThreadSafeRepository,
    /// The selected checkout's Git directory; equal to `common_dir` outside a
    /// linked worktree.
    pub(crate) git_dir: PathBuf,
    pub(crate) common_dir: PathBuf,
    /// `None` for a bare repository.
    pub(crate) work_tree: Option<PathBuf>,
    /// The repository's own store first, then every alternate, as
    /// `object_stores::resolve` returns them.
    pub(crate) object_stores: Vec<PathBuf>,
    /// The selected worktree's effective configuration, includes resolved.
    pub(crate) config: gix::config::File,
    merge_settings: std::result::Result<MergeSettings, InvalidSetting>,
    /// Active replacements, original to direct replacement. Empty when
    /// `core.useReplaceRefs` disables them. Chains are kept as they are; each
    /// ends in an object that exists.
    pub(crate) replacements: BTreeMap<ObjectId, ObjectId>,
    /// The common directory's `shallow` file; `None` when there is none.
    pub(crate) shallow: Option<Vec<u8>>,
    /// The common directory's `info/grafts` file; `None` when there is none.
    pub(crate) grafts: Option<Vec<u8>>,
    /// Whether missing objects could be fetched from a promisor remote.
    pub(crate) has_promisor: bool,
}

impl RepositorySnapshot {
    pub(crate) fn capture(repo: &gix::Repository) -> Result<Self> {
        Self::capture_with(repo, |name| std::env::var_os(name))
    }

    fn capture_with(repo: &gix::Repository, env: impl Fn(&str) -> Option<OsString>) -> Result<Self> {
        if let Some(name) = UNSUPPORTED_OVERRIDES.into_iter().find(|name| env(name).is_some()) {
            return Err(unsupported(format!("{name} is set, which branch comparisons do not support")));
        }
        let config = repo.config_snapshot().plumbing().clone();
        check_format(repo.object_hash(), &config)?;

        let absolute = |path: &Path| {
            biscuit_file::canonicalize_simplified(path).map_err(|error| SniffError::git("comparison inputs", error))
        };
        let common_dir = absolute(repo.common_dir())?;
        let root = repo.workdir().unwrap_or(repo.git_dir());
        let object_stores = object_stores::resolve(&common_dir.join("objects"))?;
        check_stores_readable(&object_stores)?;

        let mut raw = repo.clone();
        raw.objects.ignore_replacements = true;
        raw.clear_namespace();
        // Git refuses to run with an invalid value here, counts included.
        let use_replacements = boolean(&config, "core.useReplaceRefs").map_err(|bad| invalid_setting(&bad, root))?;
        let replacements = if use_replacements.unwrap_or(true) { read_replacements(&raw)? } else { BTreeMap::new() };
        let shallow = read_optional(&common_dir.join("shallow"), check_shallow)?;
        let grafts = read_optional(&common_dir.join("info").join("grafts"), |content| {
            check_grafts(content, |id| kind(&raw, &replacements, id))
        })?;

        let has_promisor = has_promisor(&config, &object_stores, env("GIT_CONFIG_PARAMETERS"))?;
        Ok(Self {
            git_dir: absolute(repo.git_dir())?,
            work_tree: repo.workdir().map(absolute).transpose()?,
            merge_settings: MergeSettings::read(&config),
            repository: raw.into_sync(),
            common_dir,
            object_stores,
            config,
            replacements,
            shallow,
            grafts,
            has_promisor,
        })
    }

    /// The directories whose contents the compared repository controls.
    pub(crate) fn repository_roots(&self) -> Vec<PathBuf> {
        let mut roots = vec![self.git_dir.clone(), self.common_dir.clone()];
        roots.extend(self.work_tree.clone());
        roots
    }

    /// Reads objects exactly as they are stored, without replacements. Not
    /// valid for history or trees while [`Self::alters_history`].
    pub(crate) fn repository(&self) -> gix::Repository {
        let mut repo = self.repository.to_thread_local();
        repo.objects.ignore_replacements = true;
        repo
    }

    /// Whether Git sees another history, or other objects, than the stored
    /// ones. Only Git itself then answers questions about either.
    pub(crate) fn alters_history(&self) -> bool {
        !self.replacements.is_empty()
            || self.has_shallow_boundary()
            || self.grafts.as_ref().is_some_and(|grafts| graft_lines(grafts).next().is_some())
    }

    /// Whether history ends early somewhere, so that a common ancestor may
    /// exist without being visible.
    pub(crate) fn has_shallow_boundary(&self) -> bool {
        self.shallow.as_ref().is_some_and(|shallow| !shallow.is_empty())
    }

    /// ## Errors
    ///
    /// [`SniffError::InvalidGitConfig`] for a value Git would reject.
    pub(crate) fn merge_settings(&self) -> Result<&MergeSettings> {
        let root = self.work_tree.as_deref().unwrap_or(&self.git_dir);
        self.merge_settings.as_ref().map_err(|invalid| invalid_setting(invalid, root))
    }

    /// The commit that the full hex ID `hex` names.
    pub(crate) fn commit(&self, hex: &str) -> Result<ObjectId> {
        let refuse = |reason: &str| SniffError::git("comparison commit", Error::other(format!("'{hex}' {reason}")));
        let id = ObjectId::from_hex(hex.as_bytes()).map_err(|_| refuse("is not a full commit ID"))?;
        match kind(&self.repository(), &self.replacements, id)? {
            Some(Kind::Commit) => Ok(id),
            Some(_) => Err(refuse("is not a commit")),
            None => Err(refuse("does not exist")),
        }
    }

    /// Whether both snapshots hold the same inputs, so that equal commits
    /// compare equally.
    pub(crate) fn same_inputs(&self, other: &Self) -> bool {
        // Without `..`, so that a new field cannot be forgotten.
        let Self {
            repository: _,
            git_dir,
            common_dir,
            work_tree,
            object_stores,
            config,
            merge_settings: _,
            replacements,
            shallow,
            grafts,
            has_promisor,
        } = self;
        *git_dir == other.git_dir
            && *common_dir == other.common_dir
            && *work_tree == other.work_tree
            && *object_stores == other.object_stores
            && config.to_bstring() == other.config.to_bstring()
            && *replacements == other.replacements
            && *shallow == other.shallow
            && *grafts == other.grafts
            && *has_promisor == other.has_promisor
    }
}

fn invalid_setting(invalid: &InvalidSetting, root: &Path) -> SniffError {
    SniffError::InvalidGitConfig { key: invalid.key, value: invalid.value.clone(), path: root.to_path_buf() }
}

fn unsupported(reason: String) -> SniffError {
    SniffError::git("comparison inputs", Error::new(ErrorKind::Unsupported, reason))
}

fn malformed(place: impl std::fmt::Display, reason: &str) -> SniffError {
    SniffError::git("comparison inputs", Error::new(ErrorKind::InvalidData, format!("{place}: {reason}")))
}

/// SHA-256 is refused by name even where another crate's features let gix
/// read it, and a reftable store because gix sees it as one without refs.
fn check_format(object_hash: gix::hash::Kind, config: &gix::config::File) -> Result<()> {
    if object_hash != gix::hash::Kind::Sha1 {
        return Err(unsupported(format!("the object format {object_hash} is not supported")));
    }
    match config.string_implicit("extensions.refStorage") {
        None => Ok(()),
        Some(Some(format)) if format == "files" => Ok(()),
        Some(format) => {
            let format = format.unwrap_or_default();
            Err(unsupported(format!("extensions.refStorage: the ref format '{format}' is not supported")))
        }
    }
}

/// gix looks for a nested relative alternate beside the first store instead of
/// the one that lists it, and would report objects as missing that Git finds.
/// Stores that borrow from each other never get here: gix does not open them.
fn check_stores_readable(stores: &[PathBuf]) -> Result<()> {
    let refuse = |reason: String| {
        let alternates = stores[0].join("info").join("alternates");
        unsupported(format!("{}: {reason}", alternates.display()))
    };
    let seen = gix::odb::alternate::resolve(stores[0].clone(), &stores[0])
        .map_err(|error| refuse(format!("these alternates are not supported: {error}")))?;
    let seen: Vec<_> = seen.iter().filter_map(|store| biscuit_file::canonicalize_simplified(store).ok()).collect();
    match stores[1..].iter().find(|store| !seen.contains(store)) {
        None => Ok(()),
        Some(store) => Err(refuse(format!(
            "{} is reached through a relative path in another store's alternates, which is not supported; \
             list it by its absolute path there",
            store.display()
        ))),
    }
}

fn read_replacements(raw: &gix::Repository) -> Result<BTreeMap<ObjectId, ObjectId>> {
    const PREFIX: &str = "refs/replace/";
    let unreadable = |error: gix::Error| SniffError::git("replace refs", error);
    let platform = raw.references().map_err(unreadable)?;
    let mut replacements = BTreeMap::new();
    for reference in platform.prefixed(PREFIX).map_err(unreadable)? {
        let reference = reference.map_err(|error| SniffError::git("replace refs", error))?;
        let name = reference.name().as_bstr();
        let original = name.strip_prefix(PREFIX.as_bytes()).and_then(|hex| ObjectId::from_hex(hex).ok());
        let Some(original) = original else {
            return Err(malformed(name, "the name does not end in a full object ID"));
        };
        let Some(replacement) = reference.target().try_id().map(ToOwned::to_owned) else {
            return Err(malformed(name, "a symbolic replacement is not supported"));
        };
        replacements.insert(original, replacement);
    }
    for original in replacements.keys() {
        let place = format!("{PREFIX}{original}");
        let Some(last) = follow(&replacements, *original) else {
            return Err(malformed(place, "the chain of replacements is circular or longer than Git follows"));
        };
        let stored = |id| kind(raw, &BTreeMap::new(), id);
        let Some(replacement) = stored(last)? else {
            return Err(malformed(place, &format!("the replacement {last} does not exist")));
        };
        if stored(*original)?.is_some_and(|original| original != replacement) {
            return Err(malformed(place, &format!("the replacement {last} is an object of another type")));
        }
    }
    Ok(replacements)
}

/// The object Git reads for `id`, or `None` when it would give up.
fn follow(replacements: &BTreeMap<ObjectId, ObjectId>, id: ObjectId) -> Option<ObjectId> {
    let mut last = id;
    for _ in 0..=MAX_REPLACEMENT_CHAIN {
        match replacements.get(&last) {
            Some(next) => last = *next,
            None => return Some(last),
        }
    }
    None
}

/// The type of the object Git reads for `id`; `None` when it is not there.
fn kind(raw: &gix::Repository, replacements: &BTreeMap<ObjectId, ObjectId>, id: ObjectId) -> Result<Option<Kind>> {
    let id = follow(replacements, id).unwrap_or(id);
    let header = raw.try_find_header(id).map_err(|error| SniffError::git("comparison object", error))?;
    Ok(header.map(|header| header.kind()))
}

/// The content of `path` once `check` accepts it, where `check` names the
/// line and the reason it does not.
fn read_optional(
    path: &Path,
    check: impl Fn(&[u8]) -> std::result::Result<(), (usize, String)>,
) -> Result<Option<Vec<u8>>> {
    let content = match std::fs::read(path) {
        Ok(content) => content,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(malformed(path.display(), &error.to_string())),
    };
    check(&content).map_err(|(line, reason)| malformed(format!("{}:{line}", path.display()), &reason))?;
    Ok(Some(content))
}

/// Git itself ignores text after an ID; here it is an error like any other
/// line that is not one ID.
fn check_shallow(content: &[u8]) -> std::result::Result<(), (usize, String)> {
    for (index, line) in content.lines().enumerate() {
        ObjectId::from_hex(line).map_err(|_| (index + 1, "expected one full commit ID".to_owned()))?;
    }
    Ok(())
}

/// The lines of a graft file that define a graft, with their numbers.
fn graft_lines(content: &[u8]) -> impl Iterator<Item = (usize, &[u8])> {
    let lines = content.lines().enumerate().map(|(index, line)| (index + 1, line.trim_end()));
    lines.filter(|(_, line)| !line.is_empty() && line[0] != b'#')
}

/// Each line is a commit and its new parents, none for a new root. Git skips
/// a line it cannot parse, which would leave another history than intended.
fn check_grafts(
    content: &[u8],
    kind: impl Fn(ObjectId) -> Result<Option<Kind>>,
) -> std::result::Result<(), (usize, String)> {
    let mut grafted = BTreeSet::new();
    for (number, line) in graft_lines(content) {
        let ids: std::result::Result<Vec<_>, _> =
            line.split(u8::is_ascii_whitespace).map(ObjectId::from_hex).collect();
        let Ok(ids) = ids else {
            return Err((number, "expected full commit IDs separated by single spaces".to_owned()));
        };
        let (commit, parents) = (ids[0], &ids[1..]);
        if !grafted.insert(commit) {
            return Err((number, format!("a second graft for {commit}")));
        }
        let kind = |id| kind(id).map_err(|error| (number, error.to_string()));
        // A graft for a commit that is not here changes nothing.
        if kind(commit)?.is_none() {
            continue;
        }
        for parent in parents {
            if kind(*parent)? != Some(Kind::Commit) {
                return Err((number, format!("the parent {parent} is not a commit in this repository")));
            }
        }
    }
    Ok(())
}

/// Whether Git could consider this a partial clone. `inherited` is the
/// caller's `GIT_CONFIG_PARAMETERS` (`git -c`), which gix does not read.
fn has_promisor(config: &gix::config::File, stores: &[PathBuf], inherited: Option<OsString>) -> Result<bool> {
    if config.string_implicit("extensions.partialClone").is_some() {
        return Ok(true);
    }
    for remote in config.sections_by_name("remote").into_iter().flatten() {
        // An invalid flag counts as set.
        let promisor = remote.value_implicit("promisor").is_some_and(|value| {
            value.is_none_or(|value| gix::config::Boolean::try_from(value).map_or(true, |flag| flag.is_true()))
        });
        if promisor || remote.contains_value_name("partialCloneFilter") {
            return Ok(true);
        }
    }
    if let Some(inherited) = inherited {
        let inherited = inherited.to_string_lossy().to_ascii_lowercase();
        if inherited.contains("promisor") || inherited.contains("partialclone") {
            return Ok(true);
        }
    }
    for store in stores {
        let packs = store.join("pack");
        let entries = match std::fs::read_dir(&packs) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(malformed(packs.display(), &error.to_string())),
        };
        for entry in entries {
            let entry = entry.map_err(|error| malformed(packs.display(), &error.to_string()))?;
            if Path::new(&entry.file_name()).extension().is_some_and(|extension| extension == "promisor") {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

#[cfg(test)]
#[path = "snapshot_tests.rs"]
mod tests;
