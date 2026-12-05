//! Configuration diagnostics: the codes, the located problems, and the error
//! a load or a setting accessor returns.

use std::fmt;
use std::path::{Path, PathBuf};

/// A configuration file could not be loaded, or one of its settings is
/// invalid.
pub const CONFIG_INVALID_CODE: &str = "dm.config.invalid";
/// A `permissions` file reference is malformed, remote, or (once followed)
/// names a missing or invalid target.
pub const CONFIG_REFERENCE_CODE: &str = "dm.config.reference";
/// An approval could not be saved to configuration.
pub const CONFIG_NOT_SAVED_CODE: &str = "dm.config.not_saved";
/// A temporary conversion of a legacy policy or configuration file.
pub const CONFIG_MIGRATION_CODE: &str = "dm.config.migration";
/// The user configuration file does not exist, and was not created; defaults
/// apply.
pub const CONFIG_MISSING_CODE: &str = "dm.config.missing";
/// A writing CLI's startup load created the missing user configuration file
/// with every setting at its default.
pub const CONFIG_CREATED_CODE: &str = "dm.config.created";

/// Which observation of a configuration file a problem was found in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigRevision {
    /// `~/.darkmatter.yaml`.
    User,
    /// `{repo-root}/.darkmatter.yaml` as committed at the captured `HEAD`.
    RepositoryHead,
    /// `{repo-root}/.darkmatter.yaml` in the working copy.
    RepositoryWorktree,
}

impl fmt::Display for ConfigRevision {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::User => "user configuration",
            Self::RepositoryHead => "repository configuration at HEAD",
            Self::RepositoryWorktree => "repository configuration",
        })
    }
}

/// One located finding in a configuration file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigProblem {
    /// The file the problem is in. For [`ConfigRevision::RepositoryHead`] it
    /// is the working-copy path of the committed file.
    pub file: PathBuf,
    /// Which observation of `file`.
    pub revision: ConfigRevision,
    /// The JSON pointer of the offending value (`/permissions/file-read/2`);
    /// empty for the whole document.
    pub pointer: String,
    /// 1-based line, when the problem has a position in the text.
    pub line: Option<usize>,
    /// 1-based column in characters, when `line` is known.
    pub column: Option<usize>,
    /// What is wrong, worded for a reader of the native error.
    pub message: String,
    /// Which check failed and what it refused: the facts a classified event
    /// carries in place of [`Self::message`].
    pub reason: ConfigReason,
    /// For a problem with a `permissions` reference that names a file, that
    /// file, as resolved (or as written when it could not be resolved): a
    /// host that reports that file's own problems can tell this one follows
    /// from them. `None` for every other problem.
    pub reference_target: Option<PathBuf>,
}

/// Which configuration check refused a value, with the facts that identify
/// what it refused. A classified event sends [`Self::token`] as
/// `detail.reason` and [`Self::facts`] beside it; its template writes the
/// explanation, so no native sentence reaches the event.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum ConfigReason {
    /// The file is not UTF-8 text.
    NotUtf8,
    /// The YAML parser refused the text; its own message is quoted.
    YamlSyntax { parser_message: String },
    /// The document is empty.
    EmptyDocument,
    /// The document is not a mapping.
    NotAMapping,
    /// A top-level key the scope's schema does not declare.
    UnknownSetting { name: String },
    /// A nested key the schema does not declare.
    UnknownNestedSetting { name: String },
    /// The schema validator refused a value; its own message is quoted.
    SchemaViolation { validator_message: String },
    /// `permissions` is neither a mapping nor a file reference.
    PermissionsNotMappingOrReference,
    /// A `permissions` reference is blank.
    BlankReference,
    /// A `file-read` entry has no pattern.
    EmptyPattern,
    /// A `file-read` entry is not a glob.
    InvalidGlob { value: String },
    /// An entry is not a file reference.
    NotAFileReference { value: String },
    /// A `file-read` pattern is absolute, so it is not portable.
    AbsolutePattern { value: String },
    /// A `file-read` pattern names a search or remote root.
    SearchOrRemoteRoot { value: String },
    /// A repository `file-read` pattern reads from the home directory.
    HomeInRepository { value: String },
    /// A `{{VAR}}` names no declared portable variable.
    UndeclaredPortableVariable { name: String },
    /// A repository pattern climbs out of the repository with `..`.
    LeavesRepository { value: String },
    /// A repository pattern's variables cannot be expanded.
    ExpansionFailed { value: String },
    /// A repository pattern expands outside the repository.
    ExpandsOutsideRepository { value: String, expanded: String },
    /// A `shell-commands` entry has no rule.
    EmptyShellRule,
    /// A `shell-commands` rule does not parse.
    InvalidShellRule { value: String },
    /// A `shell-commands` rule names no command.
    NoCommand { value: String },
    /// A `permissions` reference names a URL.
    RemoteReference { value: String },
    /// A `permissions` reference is a recursive search.
    RecursiveReference { value: String },
    /// A repository `permissions` reference names a file outside it.
    ReferenceOutsideRepository { value: String },
    /// A `register` entry names a URL.
    RemoteRegistration { value: String },
    /// The `file-read` entries, each valid alone, do not combine.
    CombinedPatternsInvalid,
    /// A scope's default `permissions` is a reference, not a block.
    DefaultIsReference,
    /// Following the `permissions` reference written `reference` failed.
    Target { reference: String, failure: TargetFailure },
    /// The file cannot be read; the operating system's message is quoted.
    Unreadable { os_error: String },
    /// There is no home directory to hold the user file.
    NoHomeDirectory,
    /// The launch directory is in no repository.
    NotInRepository,
    /// The context names a repository but no committed tree was captured.
    SnapshotRequired,
    /// The committed tree cannot be read.
    CommittedTreeUnreadable,
    /// The repository file is committed as something other than a file.
    CommittedEntryNotAFile,
    /// A legacy policy file could not be migrated.
    LegacyMigration,
    /// Setup cannot register the manifest `value` names.
    UnregistrableManifest { value: String },
    /// Setup cannot add to `register`, which is not a list.
    RegisterNotAList,
    /// Setup cannot address a setting to edit it.
    UneditablePath,
}

/// Why following a `permissions` reference to its target failed.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[allow(missing_docs)]
pub enum TargetFailure {
    /// The reference resolves to no candidate file.
    Unresolvable,
    /// The target does not exist.
    Missing,
    /// The target lies, or a link leads, outside the repository.
    OutsideRepository,
    /// The target is a directory, a submodule, the repository root, or an
    /// entry this version cannot read.
    NotAFile,
    /// Committed symbolic links form a cycle, exceed the limit, or are not
    /// UTF-8.
    CommittedLinksRefused,
    /// The committed tree cannot be read at the target.
    CommittedUnreadable,
    /// The target cannot be read; the operating system's message is quoted.
    Unreadable { os_error: String },
    /// The target is not UTF-8 text.
    NotUtf8,
    /// The YAML parser refused the target; its own message is quoted.
    YamlSyntax { parser_message: String },
    /// The target's `permissions` is another reference (`next`).
    ChainedReference { next: String },
    /// The target has no `permissions` mapping.
    WithoutBlock,
    /// The target's `permissions` block is invalid; its own problems precede
    /// this one.
    InvalidBlock,
    /// A repository reference was followed outside any repository.
    NeedsRepository,
}

impl ConfigReason {
    /// The snake_case token naming the check, sent as `detail.reason`.
    #[must_use]
    pub const fn token(&self) -> &'static str {
        match self {
            Self::NotUtf8 => "not_utf8",
            Self::YamlSyntax { .. } => "yaml_syntax",
            Self::EmptyDocument => "empty_document",
            Self::NotAMapping => "not_a_mapping",
            Self::UnknownSetting { .. } => "unknown_setting",
            Self::UnknownNestedSetting { .. } => "unknown_nested_setting",
            Self::SchemaViolation { .. } => "schema_violation",
            Self::PermissionsNotMappingOrReference => "permissions_not_mapping_or_reference",
            Self::BlankReference => "blank_reference",
            Self::EmptyPattern => "empty_pattern",
            Self::InvalidGlob { .. } => "invalid_glob",
            Self::NotAFileReference { .. } => "not_a_file_reference",
            Self::AbsolutePattern { .. } => "absolute_pattern",
            Self::SearchOrRemoteRoot { .. } => "search_or_remote_root",
            Self::HomeInRepository { .. } => "home_in_repository",
            Self::UndeclaredPortableVariable { .. } => "undeclared_portable_variable",
            Self::LeavesRepository { .. } => "leaves_repository",
            Self::ExpansionFailed { .. } => "expansion_failed",
            Self::ExpandsOutsideRepository { .. } => "expands_outside_repository",
            Self::EmptyShellRule => "empty_shell_rule",
            Self::InvalidShellRule { .. } => "invalid_shell_rule",
            Self::NoCommand { .. } => "no_command",
            Self::RemoteReference { .. } => "remote_reference",
            Self::RecursiveReference { .. } => "recursive_reference",
            Self::ReferenceOutsideRepository { .. } => "reference_outside_repository",
            Self::RemoteRegistration { .. } => "remote_registration",
            Self::CombinedPatternsInvalid => "combined_patterns_invalid",
            Self::DefaultIsReference => "default_is_reference",
            Self::Target { failure, .. } => failure.token(),
            Self::Unreadable { .. } => "unreadable",
            Self::NoHomeDirectory => "no_home_directory",
            Self::NotInRepository => "not_in_repository",
            Self::SnapshotRequired => "snapshot_required",
            Self::CommittedTreeUnreadable => "committed_tree_unreadable",
            Self::CommittedEntryNotAFile => "committed_entry_not_a_file",
            Self::LegacyMigration => "legacy_migration",
            Self::UnregistrableManifest { .. } => "unregistrable_manifest",
            Self::RegisterNotAList => "register_not_a_list",
            Self::UneditablePath => "uneditable_path",
        }
    }

    /// The typed operands beside the token, by detail field name.
    #[must_use]
    pub fn facts(&self) -> Vec<(&'static str, String)> {
        match self {
            Self::YamlSyntax { parser_message } => vec![("parser_message", parser_message.clone())],
            Self::UnknownSetting { name } | Self::UnknownNestedSetting { name } | Self::UndeclaredPortableVariable { name } => {
                vec![("name", name.clone())]
            }
            Self::SchemaViolation { validator_message } => vec![("validator_message", validator_message.clone())],
            Self::InvalidGlob { value }
            | Self::NotAFileReference { value }
            | Self::AbsolutePattern { value }
            | Self::SearchOrRemoteRoot { value }
            | Self::HomeInRepository { value }
            | Self::LeavesRepository { value }
            | Self::ExpansionFailed { value }
            | Self::InvalidShellRule { value }
            | Self::NoCommand { value }
            | Self::RemoteReference { value }
            | Self::RecursiveReference { value }
            | Self::ReferenceOutsideRepository { value }
            | Self::RemoteRegistration { value }
            | Self::UnregistrableManifest { value } => vec![("value", value.clone())],
            Self::ExpandsOutsideRepository { value, expanded } => vec![("value", value.clone()), ("expanded", expanded.clone())],
            Self::Target { reference, failure } => {
                let mut facts = vec![("reference", reference.clone())];
                match failure {
                    TargetFailure::Unreadable { os_error } => facts.push(("os_error", os_error.clone())),
                    TargetFailure::YamlSyntax { parser_message } => facts.push(("parser_message", parser_message.clone())),
                    TargetFailure::ChainedReference { next } => facts.push(("next", next.clone())),
                    _ => {}
                }
                facts
            }
            Self::Unreadable { os_error } => vec![("os_error", os_error.clone())],
            _ => Vec::new(),
        }
    }
}

impl TargetFailure {
    const fn token(&self) -> &'static str {
        match self {
            Self::Unresolvable => "target_unresolvable",
            Self::Missing => "target_missing",
            Self::OutsideRepository => "target_outside_repository",
            Self::NotAFile => "target_not_a_file",
            Self::CommittedLinksRefused => "target_links_refused",
            Self::CommittedUnreadable => "target_committed_unreadable",
            Self::Unreadable { .. } => "target_unreadable",
            Self::NotUtf8 => "target_not_utf8",
            Self::YamlSyntax { .. } => "target_yaml_syntax",
            Self::ChainedReference { .. } => "target_chained_reference",
            Self::WithoutBlock => "target_without_block",
            Self::InvalidBlock => "target_invalid_block",
            Self::NeedsRepository => "target_needs_repository",
        }
    }
}

impl ConfigRevision {
    /// The snake_case token a classified event sends as `detail.revision`.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::RepositoryHead => "repository_head",
            Self::RepositoryWorktree => "repository_worktree",
        }
    }
}

impl fmt::Display for ConfigProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.file.display())?;
        if self.revision == ConfigRevision::RepositoryHead {
            f.write_str(" (HEAD)")?;
        }
        if let (Some(line), Some(column)) = (self.line, self.column) {
            write!(f, ":{line}:{column}")?;
        }
        if !self.pointer.is_empty() {
            write!(f, " at `{}`", self.pointer)?;
        }
        write!(f, ": {}", self.message)
    }
}

/// What kind of failure a [`ConfigError`] is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ConfigErrorKind {
    /// The text is not one admissible YAML document (malformed, duplicate or
    /// non-string keys, several documents, an inadmissible number, invalid
    /// UTF-8). Stops every consumer of the file.
    Syntax,
    /// The document is not a mapping (an empty file included). Stops every
    /// consumer of the file.
    NotAMapping,
    /// The document has a key the schema does not declare. Stops every
    /// consumer of the file.
    UnknownKey,
    /// One setting's value is invalid; only consumers of that setting stop.
    InvalidSetting,
    /// A `permissions` file reference is blank, malformed, remote, or leaves
    /// the repository.
    InvalidReference,
    /// The context names a repository but no committed-tree snapshot was
    /// supplied, so the repository's committed policy cannot be read.
    RepositorySnapshotRequired,
    /// A file or the committed tree could not be read.
    Read,
    /// A legacy policy file could not be migrated (an unreadable file, a line
    /// its grammar rejects, an unfinishable migration receipt); nothing was
    /// written and every legacy file is kept.
    Migration,
}

/// A configuration failure: what kind it is and every located problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    kind: ConfigErrorKind,
    problems: Vec<ConfigProblem>,
    event_classification: Option<&'static str>,
    problem_classifications: Vec<&'static str>,
}

impl ConfigError {
    pub(crate) fn new(kind: ConfigErrorKind, problems: Vec<ConfigProblem>) -> Self {
        Self { kind, problems, event_classification: None, problem_classifications: Vec::new() }
    }

    /// The operation's precise classification, captured before its cause becomes prose.
    pub(crate) fn event_classification(&self, problem: usize) -> &'static str {
        if let Some(code) = self.problem_classifications.get(problem) { return code; }
        if self.problems.get(problem).is_some_and(|problem| problem.pointer == "/permissions/shell-commands"
            || problem.pointer.starts_with("/permissions/shell-commands/"))
            && matches!(self.kind, ConfigErrorKind::InvalidSetting | ConfigErrorKind::UnknownKey | ConfigErrorKind::InvalidReference)
        { return "shell/allowlist/malformed"; }
        self.event_classification.unwrap_or(match self.kind {
            ConfigErrorKind::Syntax | ConfigErrorKind::NotAMapping => "config/malformed",
            ConfigErrorKind::InvalidReference => "config/malformed-path",
            ConfigErrorKind::Read => "system/file/not-readable",
            ConfigErrorKind::UnknownKey | ConfigErrorKind::InvalidSetting | ConfigErrorKind::Migration => "config/invalid-value",
            ConfigErrorKind::RepositorySnapshotRequired => "internal/bug",
        })
    }

    pub(crate) fn combined(errors: &[&Self]) -> Option<Self> {
        let first = errors.first()?;
        let problems = errors.iter().flat_map(|error| error.problems().iter().cloned()).collect();
        let mut combined = Self::new(first.kind(), problems);
        combined.problem_classifications = errors.iter().flat_map(|error| {
            (0..error.problems().len()).map(move |index| error.event_classification(index))
        }).collect();
        Some(combined)
    }

    pub(crate) fn with_event_classification(mut self, code: &'static str) -> Self {
        self.event_classification = Some(code);
        self
    }

    /// This error, its problems naming `target` as the file their
    /// `permissions` reference names.
    pub(crate) fn with_reference_target(mut self, target: &Path) -> Self {
        for problem in &mut self.problems {
            problem.reference_target = Some(target.to_path_buf());
        }
        self
    }

    pub(crate) fn one(kind: ConfigErrorKind, problem: ConfigProblem) -> Self {
        Self::new(kind, vec![problem])
    }

    pub(crate) fn unlocated(kind: ConfigErrorKind, file: &Path, revision: ConfigRevision, reason: ConfigReason, message: String) -> Self {
        Self::one(
            kind,
            ConfigProblem {
                file: file.to_path_buf(),
                revision,
                pointer: String::new(),
                line: None,
                column: None,
                message,
                reason,
                reference_target: None,
            },
        )
    }

    #[allow(missing_docs)]
    #[must_use]
    pub const fn kind(&self) -> ConfigErrorKind {
        self.kind
    }

    /// The diagnostic code: [`CONFIG_REFERENCE_CODE`] for a reference,
    /// [`CONFIG_MIGRATION_CODE`] for a migration, otherwise
    /// [`CONFIG_INVALID_CODE`].
    #[must_use]
    pub const fn code(&self) -> &'static str {
        match self.kind {
            ConfigErrorKind::InvalidReference => CONFIG_REFERENCE_CODE,
            ConfigErrorKind::Migration => CONFIG_MIGRATION_CODE,
            _ => CONFIG_INVALID_CODE,
        }
    }

    /// Every problem, in document order; never empty.
    #[must_use]
    pub fn problems(&self) -> &[ConfigProblem] {
        &self.problems
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut problems = self.problems.iter();
        if let Some(first) = problems.next() {
            write!(f, "{first}")?;
        }
        for problem in problems {
            write!(f, "; {problem}")?;
        }
        Ok(())
    }
}

impl std::error::Error for ConfigError {}

/// A finding a load records without failing: the snapshot carries it for
/// callers to report through their own result channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigDiagnostic {
    /// The diagnostic code (`dm.config.missing`, `dm.config.invalid`, …).
    pub code: &'static str,
    /// The file it concerns.
    pub file: PathBuf,
    /// What happened, for a reader.
    pub message: String,
    /// The located problems behind it; empty for a file-level notice.
    pub problems: Vec<ConfigProblem>,
}
