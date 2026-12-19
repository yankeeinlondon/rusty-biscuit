//! File-watch handling: client-side dynamic registration plus the server-side
//! rescan fallback.
//!
//! Clients that support dynamic `workspace/didChangeWatchedFiles` registration
//! get watchers registered for the configured include globs (R-7). Clients
//! whose watching is absent or unreliable — notably Neovim on Linux — fall
//! back to a server-side rescan-and-rehash pass. Either way, bursts of events
//! for the same path are coalesced to one change so a single save doesn't
//! trigger repeated re-indexing.
//!
//! A schema-location registration ([`SCHEMA_WATCH_REGISTRATION_ID`]) watches
//! the folders trigger registries and host registrations read, wherever they
//! live: schema roots, payloads, both configuration files (present or not),
//! host manifests, members, imports, and artifacts, whatever their
//! extension. A path-level registration ([`SLOT_WATCH_REGISTRATION_ID`])
//! watches exactly the paths schema-slot resolutions read (plus a
//! repository's `.git/index` and `HEAD`) and each repository `HEAD` and
//! branch ref the host registrations depend on, so a change to one
//! refreshes the documents that read it, and the source files below each
//! folder a symbol query searched, one recursive pattern per folder. A
//! repository whose root no workspace folder holds (the workspace is one
//! package inside it) gets its discovery inputs watched by
//! [`DISCOVERY_WATCH_REGISTRATION_ID`].

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use lsp_types::{
    DidChangeWatchedFilesRegistrationOptions, FileChangeType, FileSystemWatcher, GlobPattern, OneOf,
    Registration, RelativePattern, WatchKind,
};

use crate::capabilities::ClientProfile;
use crate::config::WorkspaceConfig;

/// How DMLS learns about on-disk changes for a workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchMode {
    /// The client watches and sends `workspace/didChangeWatchedFiles`.
    ClientWatched,
    /// DMLS rescans and re-hashes on demand (no reliable client watcher).
    ServerRescan,
}

impl WatchMode {
    /// Selects the mode from the client profile.
    pub fn for_profile(profile: &ClientProfile) -> Self {
        if profile.client_watches_files && !profile.needs_watch_fallback {
            WatchMode::ClientWatched
        } else {
            WatchMode::ServerRescan
        }
    }
}

/// The registration id DMLS uses for its watcher registration.
pub const WATCH_REGISTRATION_ID: &str = "dmls-watch-workspace";

/// The watched-file glob of `.yaml` files, in any ASCII letter case.
pub const YAML_GLOB: &str = "**/*.[yY][aA][mM][lL]";

/// The watched-file glob of `.yml` files, in any ASCII letter case.
pub const YML_GLOB: &str = "**/*.[yY][mM][lL]";

/// The watched-file glob of `.json` files, in any ASCII letter case.
pub const JSON_GLOB: &str = "**/*.[jJ][sS][oO][nN]";

/// Builds the dynamic watcher registration for the workspace: the configured
/// include globs, every YAML file, the file-list inputs, and the files a
/// repository's context is built from. An empty `include` drops only the Markdown globs.
///
/// ## Returns
///
/// `None` when the registration cannot be serialized.
pub fn watch_registration(config: &WorkspaceConfig) -> Option<Registration> {
    let mut watchers: Vec<_> = config
        .include
        .iter()
        .map(|pattern| FileSystemWatcher {
            glob_pattern: GlobPattern::String(pattern.clone()),
            // Create/change/delete all matter for the graph.
            kind: Some(WatchKind::Create | WatchKind::Change | WatchKind::Delete),
        })
        .collect();
    // YAML is listed whatever `include` says, and schema-root files, which
    // shape every document, are YAML. A YAML extension routes in any letter
    // case (`crate::overlay::is_yaml_path`), so its globs do too. Of the
    // file-list inputs, the ignore files are discovery inputs too.
    let globs = [YAML_GLOB.to_string(), YML_GLOB.to_string()]
        .into_iter()
        .chain(FILE_LIST_INPUT_NAMES.iter().map(|name| format!("**/{name}")))
        .chain(sniff::filesystem::repo::discovery_input_globs())
        // Decides whether repository discovery succeeds.
        .chain(std::iter::once("**/.git/config".to_string()))
        .collect::<BTreeSet<_>>()
        .into_iter();
    watchers.extend(globs.map(|pattern| FileSystemWatcher {
        glob_pattern: GlobPattern::String(pattern),
        kind: Some(WatchKind::Create | WatchKind::Change | WatchKind::Delete),
    }));
    let options = DidChangeWatchedFilesRegistrationOptions { watchers };
    Some(Registration {
        id: WATCH_REGISTRATION_ID.to_string(),
        method: "workspace/didChangeWatchedFiles".to_string(),
        register_options: Some(serde_json::to_value(options).ok()?),
    })
}

/// File names whose change rebuilds the workspace file list: the ignore
/// files the walk honors and the DMLS config file. (`.git/info/exclude` sits
/// inside `.git`, which is never watched as a document; a change to it takes
/// effect on the next rescan or restart.)
pub const FILE_LIST_INPUT_NAMES: &[&str] = &[".gitignore", ".ignore", crate::config::CONFIG_FILE_NAME];

/// Whether `path` is an ignore file the walk honors.
pub fn is_ignore_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| matches!(name, ".gitignore" | ".ignore"))
}

/// Whether `path` is a DMLS config file.
pub fn is_config_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name == crate::config::CONFIG_FILE_NAME)
}

/// The registration id DMLS uses for its schema-location watchers.
pub const SCHEMA_WATCH_REGISTRATION_ID: &str = "dmls-watch-schema-inputs";

/// A folder a schema-location watch covers.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WatchedFolder {
    /// The folder whose entries are watched.
    pub folder: PathBuf,
    /// The folder's nearest existing ancestor when the folder was absent at
    /// preparation; `None` when it existed (or is not known to be absent).
    /// Recorded during preparation, so building a registration reads nothing,
    /// and a folder that appears changes this value and so the registration.
    pub absent_base: Option<PathBuf>,
}

impl WatchedFolder {
    /// A folder watched as existing.
    pub fn present(folder: PathBuf) -> Self {
        Self { folder, absent_base: None }
    }
}

/// Builds the watcher registration rooted at the folders trigger registries
/// read: schema-root folders (present or absent), the folders holding
/// payload, import, and example files, and the folders of every candidate
/// location resolution searched, wherever they live (one watch per folder,
/// not per file).
///
/// An existing folder is watched from its parent with the pattern
/// `<folder>/*`. An absent folder is watched from its nearest existing
/// ancestor with both `<relative>` and `<relative>/*`, so its creation is
/// seen whether the client reports the folder or only the file created in
/// it. Requires the client's `relativePatternSupport`.
///
/// Each of `search_roots`, the folders recursive (`%`) references searched,
/// is watched for schema files at any depth. One below another is covered by
/// it, and a filesystem root (`%/abs/x.yaml` at the top) is never watched.
///
/// ## Returns
///
/// `None` when there is no folder to watch.
pub fn schema_watch_registration<'a>(
    folders: impl IntoIterator<Item = &'a WatchedFolder>,
    search_roots: &BTreeSet<PathBuf>,
) -> Option<Registration> {
    let watchers: Vec<FileSystemWatcher> = folders
        .into_iter()
        .filter_map(folder_patterns)
        .chain(outermost(search_roots).filter_map(|root| recursive_patterns(root, &[YAML_GLOB, YML_GLOB, JSON_GLOB])))
        .flat_map(|(base_uri, patterns)| patterns.into_iter().map(move |pattern| relative_watcher(base_uri.clone(), pattern)))
        .collect();
    if watchers.is_empty() {
        return None;
    }
    let options = DidChangeWatchedFilesRegistrationOptions { watchers };
    Some(Registration {
        id: SCHEMA_WATCH_REGISTRATION_ID.to_string(),
        method: "workspace/didChangeWatchedFiles".to_string(),
        register_options: Some(serde_json::to_value(options).ok()?),
    })
}

/// The registration id of the schema-slot watches.
pub const SLOT_WATCH_REGISTRATION_ID: &str = "dmls-schema-slot-watchers";

/// One watcher per path a schema-slot resolution depended on (a data file,
/// a missing probe, a listed folder, a repository's index and `HEAD`) or a
/// host registration's repository `HEAD` and branch ref, by path and
/// whatever its extension. A path whose folder does not exist yet is
/// watched from its nearest existing ancestor, so its creation is seen.
/// Requires the client's `relativePatternSupport`.
///
/// Each of `symbol_roots`, the folders symbol queries searched, is watched
/// for source files at any depth by one pattern
/// ([`symbol_inputs`](darkmatter::blast_radius::symbol_inputs)), in any
/// letter case of the extension. One below another is covered by it.
///
/// ## Returns
///
/// `None` when there is nothing to watch.
pub fn slot_watch_registration<'a>(
    paths: impl IntoIterator<Item = &'a PathBuf>,
    symbol_roots: &BTreeSet<PathBuf>,
) -> Option<Registration> {
    let source_glob = source_glob();
    let sources = outermost(symbol_roots)
        .filter_map(|root| recursive_patterns(root, &[&source_glob]))
        .flat_map(|(base_uri, patterns)| patterns.into_iter().map(move |pattern| relative_watcher(base_uri.clone(), pattern)));
    let watchers: Vec<FileSystemWatcher> = paths
        .into_iter()
        .filter_map(|path| {
            let mut base = path.parent()?;
            while !base.is_dir() {
                base = base.parent()?;
            }
            let relative = path.strip_prefix(base).ok()?;
            let segments: Option<Vec<String>> =
                relative.components().map(|component| component.as_os_str().to_str().map(escape_glob)).collect();
            Some(relative_watcher(crate::workspace::file_path_to_uri(base)?, segments?.join("/")))
        })
        .chain(sources)
        .collect();
    if watchers.is_empty() {
        return None;
    }
    let options = DidChangeWatchedFilesRegistrationOptions { watchers };
    Some(Registration {
        id: SLOT_WATCH_REGISTRATION_ID.to_string(),
        method: "workspace/didChangeWatchedFiles".to_string(),
        register_options: Some(serde_json::to_value(options).ok()?),
    })
}

/// The base URI and patterns watching one folder (see
/// [`schema_watch_registration`]).
fn folder_patterns(watched: &WatchedFolder) -> Option<(lsp_types::Uri, Vec<String>)> {
    let absent = watched
        .absent_base
        .as_deref()
        .and_then(|base| Some((base, watched.folder.strip_prefix(base).ok()?)))
        .filter(|(_, relative)| relative.components().next().is_some());
    if let Some((base, relative)) = absent {
        let segments: Option<Vec<String>> = relative
            .components()
            .map(|component| component.as_os_str().to_str().map(escape_glob))
            .collect();
        let relative = segments?.join("/");
        let base_uri = crate::workspace::file_path_to_uri(base)?;
        return Some((base_uri, vec![relative.clone(), format!("{relative}/*")]));
    }
    let parent = watched.folder.parent()?;
    let name = watched.folder.file_name()?.to_str()?;
    let base_uri = crate::workspace::file_path_to_uri(parent)?;
    Some((base_uri, vec![format!("{}/*", escape_glob(name))]))
}

/// A watcher of every change to the files `pattern` matches below `base_uri`.
fn relative_watcher(base_uri: lsp_types::Uri, pattern: String) -> FileSystemWatcher {
    FileSystemWatcher {
        glob_pattern: GlobPattern::Relative(RelativePattern { base_uri: OneOf::Right(base_uri), pattern }),
        kind: Some(WatchKind::Create | WatchKind::Change | WatchKind::Delete),
    }
}

/// The folders of `roots` that no other one holds. A filesystem root is left
/// out: it is never watched recursively.
fn outermost(roots: &BTreeSet<PathBuf>) -> impl Iterator<Item = &Path> {
    let watchable = move || roots.iter().map(PathBuf::as_path).filter(|root| root.parent().is_some());
    watchable().filter(move |root| !watchable().any(|other| other != *root && root.starts_with(other)))
}

/// The one glob matching every file a symbol query's scope depends on.
fn source_glob() -> String {
    let (extensions, names) = darkmatter::blast_radius::symbol_inputs();
    let any_case = |extension: &str| -> String {
        extension
            .chars()
            .map(|character| match character.to_ascii_uppercase() {
                upper if upper == character => character.to_string(),
                upper => format!("[{character}{upper}]"),
            })
            .collect()
    };
    let patterns = extensions.into_iter().map(|extension| format!("*.{}", any_case(extension)));
    let patterns: Vec<String> = patterns.chain(names.iter().map(|name| name.to_string())).collect();
    format!("**/{{{}}}", patterns.join(","))
}

/// The base URI and patterns watching the files `globs` match below `root`,
/// from its nearest existing ancestor while it is absent. The patterns name
/// it there, so they still apply once it exists.
fn recursive_patterns(root: &Path, globs: &[&str]) -> Option<(lsp_types::Uri, Vec<String>)> {
    let base = root.ancestors().find(|ancestor| ancestor.is_dir()).filter(|base| base.parent().is_some())?;
    let segments: Option<Vec<String>> = root
        .strip_prefix(base)
        .ok()?
        .components()
        .map(|component| component.as_os_str().to_str().map(escape_glob))
        .collect();
    let segments = segments?;
    let mut patterns: Vec<String> = globs
        .iter()
        .map(|glob| segments.iter().map(String::as_str).chain([*glob]).collect::<Vec<_>>().join("/"))
        .collect();
    if !segments.is_empty() {
        patterns.push(segments.join("/"));
    }
    Some((crate::workspace::file_path_to_uri(base)?, patterns))
}

/// Escapes LSP glob metacharacters in a literal path segment.
fn escape_glob(segment: &str) -> String {
    let mut out = String::with_capacity(segment.len());
    for character in segment.chars() {
        if matches!(character, '*' | '?' | '[' | ']' | '{' | '}') {
            out.push('[');
            out.push(character);
            out.push(']');
        } else {
            out.push(character);
        }
    }
    out
}

/// The registration id of the discovery-input watches of repositories rooted
/// outside every workspace folder.
pub const DISCOVERY_WATCH_REGISTRATION_ID: &str = "dmls-repository-discovery-watchers";

/// One watcher per repository in `roots`, for the files whose change can
/// change its packages. Requires the client's `relativePatternSupport`.
///
/// ## Returns
///
/// `None` when there is no repository to watch.
pub fn discovery_watch_registration<'a>(roots: impl IntoIterator<Item = &'a PathBuf>) -> Option<Registration> {
    let names = sniff::filesystem::repo::DISCOVERY_INPUT_FILE_NAMES.iter().map(|name| name.to_string());
    let suffixes = sniff::filesystem::repo::DISCOVERY_INPUT_SUFFIXES.iter().map(|suffix| format!("*{suffix}"));
    let pattern = format!("**/{{{}}}", names.chain(suffixes).collect::<Vec<_>>().join(","));
    let watchers: Vec<FileSystemWatcher> = roots
        .into_iter()
        .filter_map(|root| {
            Some(FileSystemWatcher {
                glob_pattern: GlobPattern::Relative(RelativePattern {
                    base_uri: OneOf::Right(crate::workspace::file_path_to_uri(root)?),
                    pattern: pattern.clone(),
                }),
                kind: Some(WatchKind::Create | WatchKind::Change | WatchKind::Delete),
            })
        })
        .collect();
    if watchers.is_empty() {
        return None;
    }
    let options = DidChangeWatchedFilesRegistrationOptions { watchers };
    Some(Registration {
        id: DISCOVERY_WATCH_REGISTRATION_ID.to_string(),
        method: "workspace/didChangeWatchedFiles".to_string(),
        register_options: Some(serde_json::to_value(options).ok()?),
    })
}

/// Whether `path` is a `.git` entry or lies in one.
pub fn is_git_metadata(path: &Path) -> bool {
    path.components().any(|component| component.as_os_str() == ".git")
}

/// Content hashes of every file under `root` whose change can change its
/// packages (sniff's discovery inputs), to detect a change no client
/// reported.
pub fn scan_discovery_inputs(root: &Path) -> HashMap<PathBuf, u64> {
    sniff::filesystem::repo::discovery_inputs(root)
        .into_iter()
        .filter_map(|path| {
            let bytes = crate::work_counters::read(&path).ok()?;
            let hash = crate::work_counters::hash_bytes(&bytes);
            Some((path, hash))
        })
        .collect()
}

/// The inputs that were created, changed, or deleted between two
/// [`scan_discovery_inputs`] results.
pub fn changed_discovery_inputs(
    before: &HashMap<PathBuf, u64>,
    after: &HashMap<PathBuf, u64>,
) -> Vec<PathBuf> {
    let mut changed: Vec<PathBuf> = after
        .iter()
        .filter(|(path, hash)| before.get(*path) != Some(*hash))
        .map(|(path, _)| path.clone())
        .chain(before.keys().filter(|path| !after.contains_key(*path)).cloned())
        .collect();
    changed.sort();
    changed
}

/// A coalesced filesystem change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalescedChange {
    /// The affected path.
    pub path: PathBuf,
    /// The net change type after coalescing a burst.
    pub kind: FileChangeType,
}

/// Coalesces a burst of `(path, change type)` events into one change per path.
///
/// The last event for a path wins, with two corrections that keep the graph
/// consistent: a path that is created and then deleted in the same burst
/// collapses to nothing, and a create-then-change collapses to a create.
pub fn coalesce_changes(
    events: impl IntoIterator<Item = (PathBuf, FileChangeType)>,
) -> Vec<CoalescedChange> {
    // Preserve first-seen order for determinism while letting later events
    // update the net kind. `None` in the map means "cancelled out".
    let mut order: Vec<PathBuf> = Vec::new();
    let mut net: std::collections::HashMap<PathBuf, Option<FileChangeType>> =
        std::collections::HashMap::new();

    for (path, kind) in events {
        match net.get(&path).copied() {
            None => {
                order.push(path.clone());
                net.insert(path, Some(kind));
            }
            Some(previous) => {
                net.insert(path, coalesce_pair(previous, kind));
            }
        }
    }

    order
        .into_iter()
        .filter_map(|path| {
            net.get(&path)
                .copied()
                .flatten()
                .map(|kind| CoalescedChange { path, kind })
        })
        .collect()
}

/// Nets two successive change types for the same path. `previous` of `None`
/// means the pair cancelled earlier; `None` result means it cancels now.
fn coalesce_pair(previous: Option<FileChangeType>, next: FileChangeType) -> Option<FileChangeType> {
    let Some(previous) = previous else {
        return Some(next);
    };
    match (previous, next) {
        // Created then deleted within the burst → no net change.
        (FileChangeType::CREATED, FileChangeType::DELETED) => None,
        // Created then changed is still a creation from our perspective.
        (FileChangeType::CREATED, FileChangeType::CHANGED) => Some(FileChangeType::CREATED),
        // Deleted then created is a net change.
        (FileChangeType::DELETED, FileChangeType::CREATED) => Some(FileChangeType::CHANGED),
        (_, next) => Some(next),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_watch_mode_selection() {
        let mut profile = profile_with(true, false);
        assert_eq!(WatchMode::for_profile(&profile), WatchMode::ClientWatched);
        profile.needs_watch_fallback = true; // Neovim-on-Linux shape
        assert_eq!(WatchMode::for_profile(&profile), WatchMode::ServerRescan);
        let no_watch = profile_with(false, true);
        assert_eq!(WatchMode::for_profile(&no_watch), WatchMode::ServerRescan);
    }

    /// The YAML watch globs match exactly the paths
    /// [`crate::overlay::is_yaml_path`] routes as YAML, in any letter case.
    #[test]
    fn yaml_watch_globs_match_every_letter_case_the_router_accepts() {
        let globs = [YAML_GLOB, YML_GLOB]
            .iter()
            .fold(globset::GlobSetBuilder::new(), |mut builder, glob| {
                builder.add(globset::Glob::new(glob).unwrap());
                builder
            })
            .build()
            .unwrap();
        for path in ["a/b.yaml", "a/b.YAML", "b.Yaml", "a/b.yml", "a/b.YML", "b.yMl", "a.md", "a.yaml.md", "a.json"] {
            let path = std::path::Path::new(path);
            assert_eq!(globs.is_match(path), crate::overlay::is_yaml_path(path), "{}", path.display());
        }
    }

    /// A searched folder is watched for schema files at any depth, once,
    /// from an existing folder, and never from a filesystem root.
    #[test]
    fn searched_folders_are_watched_at_any_depth() {
        let temp = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(temp.path()).unwrap();
        let filesystem_root = root.ancestors().last().unwrap().to_path_buf();
        let library = root.join("library");
        std::fs::create_dir(&library).unwrap();
        let patterns = |roots: &[PathBuf]| {
            let registration = schema_watch_registration(std::iter::empty(), &roots.iter().cloned().collect())?;
            Some(relative_patterns(&serde_json::from_value(registration.register_options.unwrap()).unwrap()))
        };
        let below = |base: &Path, prefix: &str| -> Vec<(String, String)> {
            let base = crate::workspace::file_path_to_uri(base).unwrap().as_str().to_string();
            [YAML_GLOB, YML_GLOB, JSON_GLOB].iter().map(|glob| (base.clone(), format!("{prefix}{glob}"))).collect()
        };

        assert_eq!(patterns(&[library.join("nested"), library.clone()]), Some(below(&library, "")));
        assert_eq!(patterns(&[filesystem_root.clone(), library.clone()]), Some(below(&library, "")), "no nested root");
        assert_eq!(patterns(&[filesystem_root]), None);

        let mut absent = below(&library, "new[[]x[]]/deep/");
        absent.push((absent[0].0.clone(), "new[[]x[]]/deep".to_string()));
        assert_eq!(patterns(&[library.join("new[x]/deep")]), Some(absent));
    }

    /// The JSON glob and the YAML ones match exactly the schema files a save
    /// counts as ([`crate::overlay::is_schema_source_path`]).
    #[test]
    fn symbol_roots_are_watched_for_exactly_the_files_a_scope_depends_on() {
        let temp = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(temp.path()).unwrap();
        std::fs::create_dir_all(root.join("a/one")).unwrap();
        // `a/one` is covered by `a`, and `later` does not exist yet.
        let roots = BTreeSet::from([root.join("a"), root.join("a/one"), root.join("later")]);
        let registration = slot_watch_registration([], &roots).unwrap();
        let options: DidChangeWatchedFilesRegistrationOptions =
            serde_json::from_value(registration.register_options.unwrap()).unwrap();
        let patterns = relative_patterns(&options);
        let uri = |path: &Path| crate::workspace::file_path_to_uri(path).unwrap().as_str().to_string();
        let glob = source_glob();
        assert_eq!(
            patterns.iter().cloned().collect::<BTreeSet<_>>(),
            BTreeSet::from([(uri(&root.join("a")), glob.clone()), (uri(&root), format!("later/{glob}")), (uri(&root), "later".into())])
        );
        let matcher = globset::GlobBuilder::new(&glob).literal_separator(true).build().unwrap().compile_matcher();
        for path in ["lib.rs", "src/deep/LIB.Rs", "x/y.php5", "x/Cargo.toml", "x/.gitignore", "x/y.md", "x/rs", "x/cargo.lock"] {
            let path = Path::new(path);
            assert_eq!(matcher.is_match(path), darkmatter::blast_radius::is_symbol_input(path), "{}", path.display());
        }
        assert!(slot_watch_registration([], &BTreeSet::new()).is_none());
    }

    #[test]
    fn the_json_watch_glob_matches_every_letter_case() {
        let glob = globset::Glob::new(JSON_GLOB).unwrap().compile_matcher();
        for path in ["a/b.json", "b.JSON", "b.jSoN", "b.json5", "a.json.md"] {
            let path = std::path::Path::new(path);
            assert_eq!(glob.is_match(path), crate::overlay::is_schema_source_path(path), "{}", path.display());
        }
    }

    #[test]
    fn test_registration_covers_include_globs() {
        let config = WorkspaceConfig::default();
        let registration = watch_registration(&config).unwrap();
        assert_eq!(registration.method, "workspace/didChangeWatchedFiles");
        let options: DidChangeWatchedFilesRegistrationOptions =
            serde_json::from_value(registration.register_options.unwrap()).unwrap();
        // Markdown (2), YAML (2), the config file, `.git/config`, and sniff's
        // discovery inputs, which include the ignore files.
        let discovery = sniff::filesystem::repo::discovery_input_globs();
        assert_eq!(options.watchers.len(), 6 + discovery.len());
        let globs: Vec<String> = options
            .watchers
            .iter()
            .map(|watcher| match &watcher.glob_pattern {
                GlobPattern::String(glob) => glob.clone(),
                GlobPattern::Relative(_) => String::new(),
            })
            .collect();
        for glob in discovery {
            assert!(globs.contains(&glob), "{glob} watched: {globs:?}");
        }
        assert!(globs.contains(&"**/.git/config".to_string()), "{globs:?}");
        for glob in [YAML_GLOB, YML_GLOB, "**/.gitignore", "**/.ignore", "**/.dmls.toml"] {
            assert!(globs.contains(&glob.to_string()), "{glob} watched: {globs:?}");
        }
    }

    #[test]
    fn test_empty_include_keeps_yaml_and_schema_watches() {
        let config = WorkspaceConfig {
            include: Vec::new(),
            ..WorkspaceConfig::default()
        };
        let registration = watch_registration(&config).unwrap();
        let options: DidChangeWatchedFilesRegistrationOptions =
            serde_json::from_value(registration.register_options.unwrap()).unwrap();
        assert_eq!(options.watchers.len(), 4 + sniff::filesystem::repo::discovery_input_globs().len());
        assert!(options.watchers.iter().any(|watcher| {
            matches!(&watcher.glob_pattern, GlobPattern::String(glob) if glob == YAML_GLOB)
        }));
    }

    #[test]
    fn test_schema_watch_registration_roots_each_folder_at_its_parent() {
        let temp = tempfile::tempdir().unwrap();
        let schemas = temp.path().join("schemas");
        let payloads = temp.path().join("odd[name]");
        let folders = [WatchedFolder::present(schemas), WatchedFolder::present(payloads)];
        let registration = schema_watch_registration(&folders, &BTreeSet::new()).unwrap();
        assert_eq!(registration.id, SCHEMA_WATCH_REGISTRATION_ID);
        let options: DidChangeWatchedFilesRegistrationOptions =
            serde_json::from_value(registration.register_options.unwrap()).unwrap();
        let base = crate::workspace::file_path_to_uri(temp.path()).unwrap().as_str().to_string();
        assert_eq!(
            relative_patterns(&options),
            vec![(base.clone(), "schemas/*".to_string()), (base, "odd[[]name[]]/*".to_string())]
        );
        assert!(schema_watch_registration(std::iter::empty(), &BTreeSet::new()).is_none());
    }

    #[test]
    fn test_an_absent_folder_is_watched_from_its_nearest_existing_ancestor() {
        let temp = tempfile::tempdir().unwrap();
        let schemas = temp.path().join("schemas");
        std::fs::create_dir_all(&schemas).unwrap();
        // `schemas/shared/deep/` is absent; `schemas/` is its nearest
        // existing ancestor. Both the folder itself (a client may report only
        // the directory) and its entries are watched.
        let folders = [WatchedFolder {
            folder: schemas.join("shared").join("de*p"),
            absent_base: Some(schemas.clone()),
        }];
        let registration = schema_watch_registration(&folders, &BTreeSet::new()).unwrap();
        let options: DidChangeWatchedFilesRegistrationOptions =
            serde_json::from_value(registration.register_options.unwrap()).unwrap();
        let base = crate::workspace::file_path_to_uri(&schemas).unwrap().as_str().to_string();
        assert_eq!(
            relative_patterns(&options),
            vec![(base.clone(), "shared/de[*]p".to_string()), (base.clone(), "shared/de[*]p/*".to_string())]
        );

        // Once present, the folder is watched from its parent like any other.
        let present = [WatchedFolder::present(schemas.join("shared"))];
        let options: DidChangeWatchedFilesRegistrationOptions = serde_json::from_value(
            schema_watch_registration(&present, &BTreeSet::new()).unwrap().register_options.unwrap(),
        )
        .unwrap();
        assert_eq!(relative_patterns(&options), vec![(base, "shared/*".to_string())]);
    }

    /// A host registration's inputs, from a home with no configuration and
    /// a repository with an unborn branch: the absent configuration files
    /// are watched through their folders' entries, and `HEAD` and the
    /// branch ref it names (absent until the first commit) by path, from
    /// their nearest existing folders.
    #[test]
    fn host_registrations_watch_missing_configurations_and_the_repository_head() {
        let temp = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(temp.path()).unwrap();
        let (home, repo) = (root.join("home"), root.join("repo"));
        std::fs::create_dir_all(&home).unwrap();
        std::fs::create_dir_all(repo.join(".git/refs/heads")).unwrap();
        std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let context = biscuit_file::FileResolutionContext::from_snapshot(&repo, Some(home.clone()), HashMap::new())
            .with_repository_root(&repo);
        let mut registrations = crate::overlay::hosts::HostRegistrations::default();
        registrations.prepare(&context, std::time::Instant::now());

        let folders = registrations.watch_folders();
        let options: DidChangeWatchedFilesRegistrationOptions =
            serde_json::from_value(schema_watch_registration(&folders, &BTreeSet::new()).unwrap().register_options.unwrap()).unwrap();
        let base = crate::workspace::file_path_to_uri(&root).unwrap().as_str().to_string();
        let patterns = relative_patterns(&options);
        for folder in ["home/*", "repo/*"] {
            assert!(patterns.contains(&(base.clone(), folder.to_string())), "{folder}: {patterns:?}");
        }

        let heads = registrations.head_paths();
        let options: DidChangeWatchedFilesRegistrationOptions =
            serde_json::from_value(slot_watch_registration(&heads, &BTreeSet::new()).unwrap().register_options.unwrap()).unwrap();
        let uri = |path: &Path| crate::workspace::file_path_to_uri(path).unwrap().as_str().to_string();
        assert_eq!(
            relative_patterns(&options),
            vec![(uri(&repo.join(".git")), "HEAD".to_string()), (uri(&repo.join(".git/refs/heads")), "main".to_string())]
        );
    }

    /// A folder watch names no extension, so a host's JSON artifacts beside
    /// its YAML members are seen like them.
    #[test]
    fn a_folder_watch_covers_json_artifacts() {
        let temp = tempfile::tempdir().unwrap();
        let folders = [WatchedFolder::present(temp.path().join("schemas"))];
        let options: DidChangeWatchedFilesRegistrationOptions =
            serde_json::from_value(schema_watch_registration(&folders, &BTreeSet::new()).unwrap().register_options.unwrap()).unwrap();
        let (_, pattern) = relative_patterns(&options).remove(0);
        let glob = globset::Glob::new(&pattern).unwrap().compile_matcher();
        for name in ["schemas/globals.lifecycle.json", "schemas/functions.facts.json", "schemas/globals.yaml"] {
            assert!(glob.is_match(name), "{name} against {pattern}");
        }
    }

    fn relative_patterns(options: &DidChangeWatchedFilesRegistrationOptions) -> Vec<(String, String)> {
        options
            .watchers
            .iter()
            .map(|watcher| match &watcher.glob_pattern {
                GlobPattern::Relative(relative) => match &relative.base_uri {
                    OneOf::Right(uri) => (uri.as_str().to_string(), relative.pattern.clone()),
                    OneOf::Left(folder) => (folder.uri.as_str().to_string(), relative.pattern.clone()),
                },
                GlobPattern::String(glob) => (String::new(), glob.clone()),
            })
            .collect()
    }

    #[test]
    fn test_file_list_inputs_are_ignore_and_config_files() {
        assert!(is_ignore_file(Path::new("/w/.gitignore")));
        assert!(is_ignore_file(Path::new("/w/docs/.ignore")));
        assert!(!is_ignore_file(Path::new("/w/.gitignore.md")));
        assert!(is_config_file(Path::new("/w/.dmls.toml")));
        assert!(!is_config_file(Path::new("/w/dmls.toml")));
    }

    #[test]
    fn git_metadata_is_a_git_entry_or_anything_in_one() {
        assert!(is_git_metadata(Path::new("/w/.git/config")));
        assert!(is_git_metadata(Path::new("/w/.git")));
        assert!(!is_git_metadata(Path::new("/w/.gitignore")));
    }

    #[test]
    fn a_repository_outside_the_workspace_is_watched_by_one_pattern_for_every_discovery_input() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_path_buf();
        let registration = discovery_watch_registration(std::iter::once(&root)).unwrap();
        assert_eq!(registration.id, DISCOVERY_WATCH_REGISTRATION_ID);
        let options: DidChangeWatchedFilesRegistrationOptions =
            serde_json::from_value(registration.register_options.unwrap()).unwrap();
        let patterns = relative_patterns(&options);
        let [(base, pattern)] = patterns.as_slice() else { panic!("{patterns:?}") };
        assert_eq!(base, crate::workspace::file_path_to_uri(&root).unwrap().as_str());
        let glob = globset::Glob::new(pattern).unwrap().compile_matcher();
        for name in sniff::filesystem::repo::DISCOVERY_INPUT_FILE_NAMES.iter().chain(&["App.sln", "App.slnx"]) {
            assert!(glob.is_match(name) && glob.is_match(Path::new("a").join(name)), "{name} against {pattern}");
        }
        assert!(!glob.is_match("a/notes.md"));
        assert!(discovery_watch_registration(std::iter::empty()).is_none());
    }

    #[test]
    fn test_discovery_scan_reports_created_changed_and_deleted() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().to_path_buf();
        std::fs::create_dir_all(root.join("a")).unwrap();
        std::fs::write(root.join("a/Cargo.toml"), "[package]\n").unwrap();
        std::fs::write(root.join("a/notes.md"), "# notes\n").unwrap();
        let before = scan_discovery_inputs(&root);
        assert_eq!(before.len(), 1);

        std::fs::write(root.join("a/Cargo.toml"), "[package]\nname = \"a\"\n").unwrap();
        std::fs::create_dir_all(root.join("b")).unwrap();
        std::fs::write(root.join("b/package.json"), "{}").unwrap();
        let after = scan_discovery_inputs(&root);
        assert_eq!(
            changed_discovery_inputs(&before, &after),
            vec![root.join("a/Cargo.toml"), root.join("b/package.json")]
        );
        assert_eq!(changed_discovery_inputs(&after, &before), changed_discovery_inputs(&before, &after));
        assert!(changed_discovery_inputs(&after, &after).is_empty());
    }

    #[test]
    fn test_coalesce_dedupes_last_wins() {
        let events = vec![
            (PathBuf::from("a.md"), FileChangeType::CHANGED),
            (PathBuf::from("a.md"), FileChangeType::CHANGED),
            (PathBuf::from("b.md"), FileChangeType::CREATED),
        ];
        let coalesced = coalesce_changes(events);
        assert_eq!(coalesced.len(), 2);
        assert_eq!(coalesced[0].path, PathBuf::from("a.md"));
        assert_eq!(coalesced[0].kind, FileChangeType::CHANGED);
        assert_eq!(coalesced[1].kind, FileChangeType::CREATED);
    }

    #[test]
    fn test_coalesce_create_then_delete_cancels() {
        let events = vec![
            (PathBuf::from("t.md"), FileChangeType::CREATED),
            (PathBuf::from("t.md"), FileChangeType::DELETED),
        ];
        assert!(coalesce_changes(events).is_empty());
    }

    #[test]
    fn test_coalesce_create_then_change_is_create() {
        let events = vec![
            (PathBuf::from("t.md"), FileChangeType::CREATED),
            (PathBuf::from("t.md"), FileChangeType::CHANGED),
        ];
        let coalesced = coalesce_changes(events);
        assert_eq!(coalesced[0].kind, FileChangeType::CREATED);
    }

    fn profile_with(watches: bool, fallback: bool) -> ClientProfile {
        use crate::source_map::PositionEncoding;
        let params: lsp_types::InitializeParams =
            serde_json::from_value(serde_json::json!({ "capabilities": {} })).unwrap();
        let mut profile = ClientProfile::from_initialize(&params, PositionEncoding::Utf16);
        profile.client_watches_files = watches;
        profile.needs_watch_fallback = fallback;
        profile
    }
}
