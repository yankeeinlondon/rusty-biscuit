//! Directory scanning for source files.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use ignore::gitignore::{Gitignore, GitignoreBuilder};
use ignore::overrides::{Override, OverrideBuilder};
use ignore::{Match, WalkBuilder};

use crate::package::checkout::{ChangeRequestError, CommittedEntry, CommittedTreeSnapshot, GitPath};
use crate::{ProgrammingLanguage, TreeHuggerError, file_identity};

/// Directories that hold test *data* rather than compiled source. Diagnostics on
/// these are meaningless (a fixture's unused import is the point), so a default
/// whole-package scan skips them. An explicit path/glob argument re-includes a
/// targeted fixture file via last-match-wins.
pub const DEFAULT_EXCLUDE_GLOBS: &[&str] = &[
    "**/fixtures/**",
    "**/__fixtures__/**",
    "**/snapshots/**",
    "**/testdata/**",
];

/// Resolves a positional input token to a concrete existing file, relative to
/// the process working directory.
///
/// ## Returns
/// Returns the path when `input` names an existing file and is not a glob;
/// returns `None` for glob patterns or non-files so they flow to the scanner.
pub fn resolve_explicit_file(input: &str) -> Option<PathBuf> {
    if input.contains(['*', '?', '[']) {
        return None;
    }

    let candidate = PathBuf::from(input);
    candidate.is_file().then_some(candidate)
}

/// Collect all supported source files under `root` matching the given filters.
///
/// * `inputs` – positional file/glob filters; empty means scan the whole tree.
/// * `excluded_files` – glob patterns to exclude.
/// * `language` – when `Some`, only files of that language are returned; when
///   `None`, any supported programming language is eligible.
///
/// Honors `.gitignore`, excludes fixture directories by default, and sorts the
/// result deterministically. Every file is returned as its [`file_identity`],
/// so a file named explicitly and also found by the walk, or named twice
/// under different spellings, is listed once.
pub fn collect_files(
    root: &Path,
    inputs: &[String],
    excluded_files: &[String],
    language: Option<ProgrammingLanguage>,
) -> Result<Vec<PathBuf>, TreeHuggerError> {
    collect_selected_files(root, inputs, &[], excluded_files, language)
}

/// [`collect_files`] plus `explicit_files`: existing files the caller already
/// resolved (such as `hug --file`). They are listed whatever their extension,
/// `.gitignore` or the default fixture exclusions say, but `excluded_files`
/// still removes them, and they never widen the scan: with no `inputs`, only
/// they are listed.
pub fn collect_selected_files(
    root: &Path,
    inputs: &[String],
    explicit_files: &[PathBuf],
    excluded_files: &[String],
    language: Option<ProgrammingLanguage>,
) -> Result<Vec<PathBuf>, TreeHuggerError> {
    SourceSelection {
        root: root.to_path_buf(),
        inputs: inputs.to_vec(),
        explicit_files: explicit_files.to_vec(),
        excluded_files: excluded_files.to_vec(),
        language,
    }
    .collect()
}

/// One source selection: the scan root and the filters
/// [`collect_selected_files`] takes, kept together so the files present
/// today ([`Self::collect`]) and a path that exists only in a base commit
/// ([`Self::admits_deleted`]) are judged by the same rules.
#[derive(Debug, Clone, Default)]
pub struct SourceSelection {
    /// The directory the walk starts from.
    pub root: PathBuf,
    /// Positional file/glob filters; empty means scan the whole tree.
    pub inputs: Vec<String>,
    /// Existing files the caller already resolved; see
    /// [`collect_selected_files`].
    pub explicit_files: Vec<PathBuf>,
    /// Glob patterns to exclude.
    pub excluded_files: Vec<String>,
    /// When `Some`, only files of that language are walked; explicit files
    /// are listed whatever their language.
    pub language: Option<ProgrammingLanguage>,
}

/// How a [`SourceSelection`] splits its inputs: files named explicitly, and
/// the glob patterns (with whether a walk runs at all).
struct SelectionPlan {
    explicit: Vec<PathBuf>,
    glob_inputs: Vec<String>,
    walks: bool,
}

impl SourceSelection {
    /// The selected files: [`collect_selected_files`] for these filters.
    ///
    /// ## Errors
    ///
    /// [`TreeHuggerError::NoSourceFiles`] when nothing is selected, and any
    /// glob or walk error.
    pub fn collect(&self) -> Result<Vec<PathBuf>, TreeHuggerError> {
        let files = self.collect_identities()?;
        if files.is_empty() {
            return Err(TreeHuggerError::NoSourceFiles {
                path: self.root.clone(),
            });
        }
        Ok(files)
    }

    /// [`Self::collect`] without the empty-selection error: the sorted,
    /// deduplicated [`file_identity`] of every selected file.
    ///
    /// ## Errors
    ///
    /// Any glob or walk error.
    pub fn collect_identities(&self) -> Result<Vec<PathBuf>, TreeHuggerError> {
        let root = self.root.as_path();
        let plan = self.plan();
        let mut files = plan.explicit;

        // Apply `--exclude-files` to explicitly resolved files so exclusion is
        // consistent with the directory/glob scan below.
        if !files.is_empty()
            && let Some(exclude_matcher) = self.explicit_exclusions()?
        {
            let cwd = std::env::current_dir().ok();
            files.retain(|file| !excludes_explicit(&exclude_matcher, cwd.as_deref(), file));
        }

        if plan.walks {
            let overrides = walk_overrides(root, &plan.glob_inputs, &self.excluded_files)?;
            let mut builder = WalkBuilder::new(root);
            builder.standard_filters(true).hidden(false).overrides(overrides);
            // The walker still decides every entry it reaches; literal targets
            // only stop it entering directories no target lies under.
            if let Some(targets) = literal_targets(&plan.glob_inputs) {
                let root = root.to_path_buf();
                builder.filter_entry(move |entry| match entry.path().strip_prefix(&root) {
                    Ok(relative) => targets.iter().any(|target| target.starts_with(relative)),
                    Err(_) => true,
                });
            }
            let walker = builder.build();

            for entry in walker {
                let entry = entry.map_err(TreeHuggerError::Ignore)?;

                let is_file = entry
                    .file_type()
                    .map(|file| file.is_file())
                    .unwrap_or(false);

                if !is_file || !language_admits(self.language, entry.path()) {
                    continue;
                }

                files.push(entry.into_path());
            }
        }

        let mut files: Vec<PathBuf> = files.iter().map(|file| file_identity(file)).collect();
        files.sort();
        files.dedup();
        Ok(files)
    }

    /// Whether this selection would list `checkout_relative`, a path the
    /// pinned `base` commit holds but the disk no longer does, had it still
    /// existed.
    ///
    /// The rules are [`Self::collect`]'s: an explicit file naming the path
    /// is admitted unless `excluded_files` removes it; otherwise the path
    /// must lie under [`Self::root`], survive the default exclusions, inputs
    /// and excludes, have a selected language, and not be ignored. Ignore
    /// rules are the base tree's own `.gitignore` and `.ignore` files on the
    /// path's ancestry (read from `base`, never from disk) plus the
    /// repository and global settings `ignores` captured.
    ///
    /// ## Errors
    ///
    /// An invalid glob, an unreadable base ignore file, or one that does not
    /// compile.
    pub fn admits_deleted(
        &self,
        checkout_relative: &GitPath,
        base: &CommittedTreeSnapshot,
        ignores: &mut HistoricalIgnores,
    ) -> Result<bool, ChangeRequestError> {
        let native = matching_path(checkout_relative);
        let absolute = ignores.checkout_root.join(&native);
        let plan = self.plan();
        let key = lexical_key(&absolute);
        if plan.explicit.iter().any(|file| lexical_key(file) == key) {
            return Ok(match self.explicit_exclusions()? {
                Some(matcher) => !excludes_explicit(&matcher, None, &absolute),
                None => true,
            });
        }
        if !plan.walks || !language_admits(self.language, &native) {
            return Ok(false);
        }
        let scan_root = file_identity(&self.root);
        let Ok(under_scan) = absolute.strip_prefix(&scan_root) else {
            return Ok(false);
        };
        let overrides = walk_overrides(&scan_root, &plan.glob_inputs, &self.excluded_files)?;
        // The walker tests every directory below its root on the way down,
        // then the file; an override match decides an entry outright, and
        // only an unmatched entry consults the ignore files.
        let components: Vec<&std::ffi::OsStr> = under_scan.iter().collect();
        let mut current = scan_root.clone();
        for (position, name) in components.iter().enumerate() {
            current.push(name);
            let is_dir = position + 1 < components.len();
            match overrides.matched(&current, is_dir) {
                Match::Ignore(_) => return Ok(false),
                Match::Whitelist(_) => continue,
                Match::None => {}
            }
            let relative = current.strip_prefix(&ignores.checkout_root).unwrap_or(&current).to_path_buf();
            if ignores.ignored(base, &relative, is_dir)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Whether a file filter (inputs, explicit files or exclusions) narrows
    /// this selection below its root's whole tree.
    pub(crate) fn narrows_files(&self) -> bool {
        !self.inputs.is_empty() || !self.explicit_files.is_empty() || !self.excluded_files.is_empty()
    }

    /// This selection without its file filters: the whole tree under the
    /// root, of the selected language.
    pub(crate) fn without_file_filters(&self) -> Self {
        Self { root: self.root.clone(), language: self.language, ..Self::default() }
    }

    /// The [`lexical_key`] of every file this selection names explicitly.
    pub(crate) fn explicit_keys(&self) -> std::collections::HashSet<PathBuf> {
        self.plan().explicit.iter().map(|file| lexical_key(file)).collect()
    }

    fn plan(&self) -> SelectionPlan {
        let mut explicit = self.explicit_files.clone();
        let mut glob_inputs = Vec::new();
        // A forced `--language` lets us parse an explicitly named file regardless of
        // its extension (extensionless scripts, ambiguous names, or extensions that
        // map to a different language). Such files are honored verbatim and bypass
        // the extension-based scan filter.
        for input in &self.inputs {
            if self.language.is_some()
                && let Some(path) = resolve_explicit_file(input)
            {
                explicit.push(path);
            } else {
                glob_inputs.push(input.clone());
            }
        }
        // Walk the tree when scanning the whole package (no inputs and no
        // explicit files) or when some inputs were glob patterns rather than
        // concrete files.
        let walks = (self.inputs.is_empty() && self.explicit_files.is_empty()) || !glob_inputs.is_empty();
        SelectionPlan {
            explicit,
            glob_inputs,
            walks,
        }
    }

    /// The `excluded_files` matcher for explicit files, or `None` when there
    /// are no exclusions.
    fn explicit_exclusions(&self) -> Result<Option<Override>, TreeHuggerError> {
        if self.excluded_files.is_empty() {
            return Ok(None);
        }
        let mut exclude_builder = OverrideBuilder::new(&self.root);
        for excluded_file in &self.excluded_files {
            exclude_builder.add(excluded_file)?;
        }
        Ok(Some(exclude_builder.build()?))
    }
}

/// Whether `excluded_files` (built by `explicit_exclusions`) removes the
/// explicit `file`, resolved against `cwd` when relative.
fn excludes_explicit(matcher: &Override, cwd: Option<&Path>, file: &Path) -> bool {
    let absolute = match (cwd, file.is_absolute()) {
        (Some(cwd), false) => cwd.join(file),
        _ => file.to_path_buf(),
    };
    matcher.matched(&absolute, false).is_whitelist()
}

/// The walk's override set: default excludes go first so a later explicit
/// glob/path re-includes a targeted fixture file (gitignore last-match-wins).
fn walk_overrides(root: &Path, glob_inputs: &[String], excluded_files: &[String]) -> Result<Override, TreeHuggerError> {
    let mut overrides = OverrideBuilder::new(root);
    for pattern in DEFAULT_EXCLUDE_GLOBS {
        overrides.add(&format!("!{pattern}"))?;
    }
    for input in glob_inputs {
        overrides.add(input)?;
    }
    for excluded_file in excluded_files {
        overrides.add(&format!("!{excluded_file}"))?;
    }
    Ok(overrides.build()?)
}

/// Whether a walked file of `path`'s name is a selected source file: of the
/// forced language, or of any supported language.
fn language_admits(language: Option<ProgrammingLanguage>, path: &Path) -> bool {
    match language {
        Some(language) => ProgrammingLanguage::from_path(path) == Some(language),
        None => ProgrammingLanguage::from_path(path).is_some(),
    }
}

/// The native relative path globs and ignore rules are matched against. A
/// name this host cannot spell is matched by its lossy text; it can never be
/// read, so it only decides whether the base side reports an error.
fn matching_path(path: &GitPath) -> PathBuf {
    path.to_native_path()
        .unwrap_or_else(|_| PathBuf::from(String::from_utf8_lossy(path.as_bytes()).into_owned()))
}

/// A spelling of `path` that two names of the same file share, without
/// resolving `path`'s own final component: the nearest existing ancestor is
/// canonicalized and the rest kept. An explicit alias therefore matches its
/// own changed path, never the file it links to, and a deleted file still
/// has a key.
pub(crate) fn lexical_key(path: &Path) -> PathBuf {
    let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut rest = Vec::new();
    let mut cursor = absolute.as_path();
    loop {
        let (Some(name), Some(parent)) = (cursor.file_name(), cursor.parent()) else {
            return absolute;
        };
        rest.push(name);
        if let Ok(mut key) = biscuit_file::canonicalize_simplified(parent) {
            key.extend(rest.iter().rev());
            return key;
        }
        cursor = parent;
    }
}

/// Ignore settings for judging paths of a pinned base commit: the
/// repository's `info/exclude` and the global excludes file, captured once,
/// plus each directory's `.ignore` and `.gitignore` compiled from the base
/// tree's own blobs the first time a path below that directory is judged.
///
/// Precedence is the walker's: for each kind the deepest matching file wins,
/// and `.ignore` outranks `.gitignore`, which outranks `info/exclude`, which
/// outranks the global file.
#[derive(Debug)]
pub struct HistoricalIgnores {
    checkout_root: PathBuf,
    exclude: Gitignore,
    global: Gitignore,
    /// Keyed by the directory's Git path bytes (empty for the root).
    directories: HashMap<Vec<u8>, DirectoryIgnores>,
}

#[derive(Debug)]
struct DirectoryIgnores {
    ignore: Option<Gitignore>,
    gitignore: Option<Gitignore>,
}

impl HistoricalIgnores {
    /// Captures the repository and global settings for the checkout rooted
    /// at `checkout_root` (a [`file_identity`]) whose common Git directory is
    /// `common_dir`. Global patterns anchor at `scan_root`, as the walker's do.
    ///
    /// ## Errors
    ///
    /// [`ChangeRequestError::IgnoreRules`] when `info/exclude` exists but
    /// cannot be read or compiled. An unreadable global excludes file is
    /// ignored, as the walker ignores it.
    pub fn capture(checkout_root: &Path, common_dir: &Path, scan_root: &Path) -> Result<Self, ChangeRequestError> {
        let exclude_path = common_dir.join("info").join("exclude");
        let exclude = match std::fs::read(&exclude_path) {
            Ok(bytes) => compile_ignore(checkout_root, &exclude_path, &bytes)
                .map_err(|message| ChangeRequestError::IgnoreRules {
                    path: exclude_path.display().to_string(),
                    message,
                })?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Gitignore::empty(),
            Err(error) => {
                return Err(ChangeRequestError::IgnoreRules {
                    path: exclude_path.display().to_string(),
                    message: error.to_string(),
                });
            }
        };
        // The walker only logs a global excludes failure; so does this.
        let (global, _) = GitignoreBuilder::new(scan_root).build_global();
        Ok(Self {
            checkout_root: checkout_root.to_path_buf(),
            exclude,
            global,
            directories: HashMap::new(),
        })
    }

    /// Whether the ignore rules exclude `relative`, a checkout-relative
    /// native path, given every ancestor directory was already admitted.
    fn ignored(&mut self, base: &CommittedTreeSnapshot, relative: &Path, is_dir: bool) -> Result<bool, ChangeRequestError> {
        let absolute = self.checkout_root.join(relative);
        let mut directories: Vec<Vec<u8>> = vec![Vec::new()];
        let mut prefix = Vec::new();
        let names: Vec<_> = relative.iter().collect();
        for name in &names[..names.len().saturating_sub(1)] {
            if !prefix.is_empty() {
                prefix.push(b'/');
            }
            prefix.extend_from_slice(&os_bytes(name));
            directories.push(prefix.clone());
        }
        let (mut by_ignore, mut by_gitignore) = (Match::None, Match::None);
        for directory in directories.iter().rev() {
            let rules = self.directory(base, directory)?;
            if by_ignore.is_none()
                && let Some(rules) = &rules.ignore
            {
                by_ignore = rules.matched(&absolute, is_dir).map(|_| ());
            }
            if by_gitignore.is_none()
                && let Some(rules) = &rules.gitignore
            {
                by_gitignore = rules.matched(&absolute, is_dir).map(|_| ());
            }
        }
        let decided = by_ignore
            .or(by_gitignore)
            .or(self.exclude.matched(&absolute, is_dir).map(|_| ()))
            .or(self.global.matched(&absolute, is_dir).map(|_| ()));
        Ok(decided.is_ignore())
    }

    fn directory(&mut self, base: &CommittedTreeSnapshot, directory: &[u8]) -> Result<&DirectoryIgnores, ChangeRequestError> {
        if !self.directories.contains_key(directory) {
            let root = if directory.is_empty() {
                self.checkout_root.clone()
            } else {
                self.checkout_root.join(matching_path(&git_path(directory, None)?))
            };
            let rules = DirectoryIgnores {
                ignore: read_ignore_file(base, &root, directory, ".ignore")?,
                gitignore: read_ignore_file(base, &root, directory, ".gitignore")?,
            };
            self.directories.insert(directory.to_vec(), rules);
        }
        Ok(&self.directories[directory])
    }
}

/// `directory` (Git bytes, empty for the root) joined with `name`.
fn git_path(directory: &[u8], name: Option<&str>) -> Result<GitPath, ChangeRequestError> {
    let mut bytes = directory.to_vec();
    if let Some(name) = name {
        if !bytes.is_empty() {
            bytes.push(b'/');
        }
        bytes.extend_from_slice(name.as_bytes());
    }
    GitPath::new(bytes).map_err(|source| ChangeRequestError::Repository { source })
}

/// The base tree's ignore file `name` in `directory`, compiled relative to
/// `root` (that directory on disk). Only a regular blob counts: Git does not
/// follow a symbolic-link `.gitignore`.
fn read_ignore_file(
    base: &CommittedTreeSnapshot,
    root: &Path,
    directory: &[u8],
    name: &str,
) -> Result<Option<Gitignore>, ChangeRequestError> {
    let path = git_path(directory, Some(name))?;
    let entry = base.read_git_path(&path).map_err(|source| ChangeRequestError::BaseRead {
        path: path.escaped(),
        source: Box::new(source),
    })?;
    match entry {
        CommittedEntry::Blob { bytes, .. } => {
            compile_ignore(root, &root.join(name), &bytes)
                .map(Some)
                .map_err(|message| ChangeRequestError::IgnoreRules {
                    path: path.escaped(),
                    message,
                })
        }
        _ => Ok(None),
    }
}

/// Compiles ignore-file `bytes` the way the walker reads a file: line by
/// line, a leading BOM dropped, and invalid UTF-8 or an invalid glob an
/// error.
fn compile_ignore(root: &Path, source: &Path, bytes: &[u8]) -> Result<Gitignore, String> {
    let text = std::str::from_utf8(bytes).map_err(|error| format!("is not UTF-8: {error}"))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut builder = GitignoreBuilder::new(root);
    for line in text.lines() {
        builder
            .add_line(Some(source.to_path_buf()), line)
            .map_err(|error| error.to_string())?;
    }
    builder.build().map_err(|error| error.to_string())
}

fn os_bytes(name: &std::ffi::OsStr) -> Vec<u8> {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        name.as_bytes().to_vec()
    }
    #[cfg(not(unix))]
    {
        name.to_string_lossy().into_owned().into_bytes()
    }
}

/// The root-relative paths `patterns` can whitelist, when every pattern is a
/// literal one: such a pattern matches exactly the one path it spells, so no
/// file the walker would select lies outside these paths.
///
/// `None` (walk everything) for no patterns, and for any pattern whose
/// override meaning is wider or uncertain: glob syntax or escapes, negation,
/// comments, anchoring, trailing slashes or whitespace, `.`/`..`/empty
/// components, a drive colon, and a bare name (which matches at any depth).
fn literal_targets(patterns: &[String]) -> Option<Vec<PathBuf>> {
    if patterns.is_empty() {
        return None;
    }
    patterns
        .iter()
        .map(|pattern| {
            let literal = pattern.contains('/')
                && !pattern.contains(['*', '?', '[', ']', '{', '}', '\\', ':'])
                && !pattern.starts_with(['!', '#', '/'])
                && pattern.trim() == pattern
                && pattern.split('/').all(|part| !matches!(part, "" | "." | ".."));
            literal.then(|| pattern.split('/').collect())
        })
        .collect()
}
