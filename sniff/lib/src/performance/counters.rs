//! Stable work-counter names.
//!
//! Each name identifies one Sniff-owned unit of work at a boundary Sniff
//! controls — not every standard-library call it transitively causes. A
//! counter is only added where one increment corresponds to something a
//! reviewer would recognize as work: an entry the walker yielded, a manifest
//! Sniff chose to parse, a process Sniff chose to spawn.
//!
//! ## Notes
//!
//! These names are the comparison keys between phase baselines, so treat them
//! as a contract: renaming one silently invalidates every archived baseline
//! that used it. Counters absent from a report mean zero — recording never
//! writes a zero.

// ---------------------------------------------------------------------------
// Filesystem walking and classification
// ---------------------------------------------------------------------------

/// Directory entries the shared walker yielded, of any file type.
pub const FS_WALK_ENTRIES: &str = "filesystem.walk.entries_visited";

/// Shared descendant walks started for a request.
pub const FS_WALK_STARTS: &str = "filesystem.walk.walks_started";

/// Files accepted into the inventory and classified.
pub const FS_INVENTORY_ACCEPTED: &str = "filesystem.file_inventory.files_accepted";

/// Entries rejected because the accepted-classification cap was already met.
///
/// A nonzero value means the inventory is truncated.
pub const FS_INVENTORY_SATURATED: &str = "filesystem.file_inventory.entries_over_cap";

/// Markdown documents parsed for metadata during a walk.
pub const FS_DOCS_PARSED: &str = "filesystem.docs.documents_parsed";

// ---------------------------------------------------------------------------
// Filesystem primitives Sniff controls
// ---------------------------------------------------------------------------

/// Files Sniff opened or read whole.
pub const FS_FILE_OPENS: &str = "filesystem.io.file_opens";

/// Bytes read by Sniff-initiated file reads.
pub const FS_BYTES_READ: &str = "filesystem.io.bytes_read";

/// Metadata probes: `metadata`, `symlink_metadata`, and `exists` checks.
pub const FS_METADATA_PROBES: &str = "filesystem.io.metadata_probes";

/// Directories enumerated outside the shared walker (`read_dir`).
pub const FS_READ_DIRS: &str = "filesystem.io.read_dirs";

/// `canonicalize` calls.
pub const FS_CANONICALIZATIONS: &str = "filesystem.io.canonicalizations";

/// Native available-space readings taken by `filesystem::space`.
pub const FS_SPACE_READINGS: &str = "filesystem.space.readings";

// ---------------------------------------------------------------------------
// Filesystem usage queries (`filesystem::query`)
// ---------------------------------------------------------------------------

/// Target-tree identity walks started by a usage query.
///
/// One per directory query regardless of how many processes are inspected;
/// a value above one for a single query means a per-process walk.
pub const QUERY_TREE_WALKS: &str = "filesystem.query.tree_walks";

/// Descendant identity reads attempted during a usage query's tree walk,
/// including entries whose identity could not be read.
pub const QUERY_TREE_IDENTITY_READS: &str = "filesystem.query.tree_identity_reads";

/// Process enumeration passes started by a usage query.
pub const QUERY_PROCESS_ENUMERATIONS: &str = "filesystem.query.process_enumerations";

/// Per-process inspections attempted by a usage query, including denied and
/// vanished processes.
pub const QUERY_PROCESS_INSPECTIONS: &str = "filesystem.query.process_inspections";

/// Individual descriptors or handles inspected by a usage-query backend,
/// including failed inspections.
pub const QUERY_DESCRIPTOR_INSPECTIONS: &str = "filesystem.query.descriptor_inspections";

/// Watch-registration records read by a usage-query backend (for example one
/// inotify `fdinfo` read), including failed reads.
pub const QUERY_WATCH_REGISTRATION_READS: &str = "filesystem.query.watch_registration_reads";

/// Loaded modules read by the Windows usage-query backend, including failed
/// reads.
pub const QUERY_MODULE_INSPECTIONS: &str = "filesystem.query.module_inspections";

/// File-side Windows handle-owner queries, excluding native buffer retries.
pub const QUERY_PATH_HOLDER_INSPECTIONS: &str = "filesystem.query.path_holder_inspections";

/// Process identity enrichments attempted for matching processes.
pub const QUERY_IDENTITY_ENRICHMENTS: &str = "filesystem.query.identity_enrichments";

/// Identity lookups of a backend-observed path that carried no identity.
pub const QUERY_PATH_LOOKUPS: &str = "filesystem.query.path_lookups";

/// Per-PID process-context reads: one for each matching process's own parent
/// and app name, and one per ancestor read. A backend that does not read
/// parents records none.
pub const QUERY_PARENT_LOOKUPS: &str = "filesystem.query.parent_lookups";

// ---------------------------------------------------------------------------
// Indentation resolution (`filesystem::indentation`)
// ---------------------------------------------------------------------------

/// EditorConfig and formatter configuration files parsed for an indentation
/// lookup: one per distinct file read, however many rows share it.
pub const INDENT_CONFIG_PARSES: &str = "filesystem.indentation.config_parses";

// ---------------------------------------------------------------------------
// Repository structure
// ---------------------------------------------------------------------------

/// Package manifests parsed (`Cargo.toml`, `package.json`, `pyproject.toml`,
/// `go.mod`, and peers).
pub const REPO_MANIFEST_PARSES: &str = "filesystem.repo.manifest_parses";

/// Unique lockfile paths whose presence was probed (one metadata probe each).
///
/// Probes run even when the request declines corroboration: each layer's
/// candidates in precedence order until one is present, plus `composer.lock`,
/// `pdm.lock`, and `poetry.lock` at the repository root and every unique
/// package root.
pub const REPO_LOCKFILE_PROBES: &str = "filesystem.repo.lockfile_probes";

/// Lockfile content-read attempts.
///
/// Only a lockfile probed as present is opened, so an absent lockfile counts
/// no read; a present file that fails to read (a directory, or one removed
/// after the probe) still counts one attempt. Zero proves that detection read
/// no lockfile content.
pub const REPO_LOCKFILE_READS: &str = "filesystem.repo.lockfile_reads";

/// Lockfiles parsed (`Cargo.lock`, `pnpm-lock.yaml`, and peers).
pub const REPO_LOCKFILE_PARSES: &str = "filesystem.repo.lockfile_parses";

/// Root-scoped configuration inputs parsed (test-runner and tool config).
pub const REPO_CONFIG_PARSES: &str = "filesystem.repo.config_parses";
/// Unique workspace-root test-runner configuration paths observed.
pub const REPO_ROOT_CONFIG_PROBES: &str = "filesystem.repo.root_config_probes";

/// Package boundaries enriched with languages, dependencies, and frameworks.
pub const REPO_PACKAGE_ENRICHMENTS: &str = "filesystem.repo.package_enrichments";

/// Nested-workspace-marker fallback walks started.
///
/// Nonzero means repo detection enumerated the tree for marker evidence the
/// request-scoped observation index did not supply — the structure-only path,
/// or a root the index deliberately was not built for.
pub const REPO_NESTED_MARKER_WALKS: &str = "filesystem.repo.nested_marker_walks";

/// Membership-glob fallback subtree walks started.
///
/// Nonzero means glob expansion enumerated a pattern's literal-prefix subtree
/// because no observed manifest-directory evidence was supplied. Counted
/// separately from [`FS_READ_DIRS`], which several unrelated detectors share.
pub const REPO_MEMBERSHIP_GLOB_WALKS: &str = "filesystem.repo.membership_glob_walks";

// ---------------------------------------------------------------------------
// Git
// ---------------------------------------------------------------------------

/// Upward repository discoveries.
pub const GIT_DISCOVERIES: &str = "git.repository_discoveries";

/// Repository opens at a known path (no upward search).
pub const GIT_OPENS: &str = "git.repository_opens";

/// Working-tree status walks.
pub const GIT_STATUS_WALKS: &str = "git.status_walks";

/// Blobs or worktree file sides loaded for diffing.
pub const GIT_BLOB_LOADS: &str = "git.blob_loads";

/// Per-file content diffs computed.
pub const GIT_FILE_DIFFS: &str = "git.file_diffs";

/// Reference enumerations (ref globs and peels over the ref store).
pub const GIT_REF_WALKS: &str = "git.ref_walks";

/// Commits visited by a revision or ancestry walk.
pub const GIT_COMMIT_VISITS: &str = "git.commit_visits";

/// Linked worktrees opened as repositories to obtain details unavailable from
/// their administrative metadata or the current repository handle.
pub const GIT_WORKTREE_OPENS: &str = "git.worktree_opens";

/// Merges asked of Git to predict conflicts, whatever came of them; none
/// where there is no Git to ask.
pub const GIT_MERGE_TREE_ATTEMPTS: &str = "git.merge_tree_attempts";

/// Merges run in memory by `gix`, because Git could not be asked.
pub const GIT_GIX_MERGES: &str = "git.gix_merges";

/// Changed paths read from disk to fingerprint a working tree
/// (`GitRepo::working_state`), one per path whatever its kind.
pub const GIT_WORKING_STATE_PATHS_HASHED: &str = "git.working_state.paths_hashed";

// ---------------------------------------------------------------------------
// Subprocesses
// ---------------------------------------------------------------------------

/// Child processes spawned.
pub const PROC_SPAWNS: &str = "process.spawns";

/// Child processes killed for exceeding their deadline.
pub const PROC_TIMEOUTS: &str = "process.timeouts";

// ---------------------------------------------------------------------------
// Remote and network
// ---------------------------------------------------------------------------

/// Remote provider API requests, counted per logical operation.
///
/// Paired with [`remote_operation`] so a report distinguishes a duplicated
/// root-tree request from a correctness-preserving continuation request.
pub const REMOTE_REQUESTS: &str = "remote.api_requests";

/// Per-operation remote request counter name, e.g. `remote.api_requests.tree`.
pub fn remote_operation(operation: &str) -> String {
    format!("{REMOTE_REQUESTS}.{operation}")
}

/// WAN IP endpoint attempts.
pub const NETWORK_WAN_ATTEMPTS: &str = "network.wan_ip.endpoint_attempts";
