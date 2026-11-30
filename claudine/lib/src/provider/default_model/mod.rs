//! A provider's configured default model, read passively from its own files.
//!
//! This is the last tier of model selection: when no caller, environment
//! variable, document, or fallback names a model, the provider's own
//! configuration may. [`get_default_model`] reads the files the provider
//! itself would read, in the provider's precedence order, and stops at the
//! first that names a model.
//!
//! The lookup is passive. It runs nothing, uses no network, never lists a
//! directory, and reads no ambient process state: the home, environment,
//! working directory, repository root, and platform all arrive in
//! [`DefaultModelContext`]. Every file is checked before it is opened and
//! read only up to [`MAX_CONFIG_FILE_BYTES`].
//!
//! A configuration that cannot be read is never fatal. It is listed on
//! [`DefaultModelLookup::unreadable`] (reported as the informational
//! `config.provider_default_unreadable`), and the lookup continues with the
//! next candidate, so a broken third-party file never stops a run.
//!
//! Each provider's file matrix is a [`DefaultModelSpec`], reached through
//! [`ProviderBehavior::default_model_spec`](super::ProviderBehavior::default_model_spec).
//! An invocation shares one result per distinct input through
//! [`DefaultModelCache`] on the invocation context.

use std::fmt;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::invocation_context::{DocumentEnvironment, HomeBaseline};

use super::{Provider, SwitchLookup, lookup_switch, provider_info};

mod cache;
mod plan;
mod read;

#[cfg(test)]
mod tests;

pub use cache::DefaultModelCache;
pub use plan::DefaultModelSpec;
pub(crate) use plan::specs;

/// The largest configuration file or inline configuration variable read.
/// A larger one is reported as [`UnreadableConfigKind::TooLarge`] unread.
pub const MAX_CONFIG_FILE_BYTES: u64 = 1024 * 1024;

/// How many directories, the working directory included, a provider that
/// searches upward for project configuration is followed through.
pub const MAX_ANCESTOR_DEPTH: usize = 32;

/// The diagnostic code an [`UnreadableConfig`] is reported under.
pub const PROVIDER_DEFAULT_UNREADABLE: &str = "config.provider_default_unreadable";

/// The operating-system family whose path and environment rules a lookup
/// follows. WSL2 runs Linux binaries, so it is [`ConfigPlatform::Linux`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConfigPlatform {
    MacOs,
    Linux,
    Windows,
}

impl ConfigPlatform {
    /// The platform this binary was built for.
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(windows) {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// Whether `raw` is an absolute path under this platform's rules,
    /// decided on the text so that every platform can be judged on any host:
    /// a leading `/` on Unix; a drive (`C:\`, `C:/`) or UNC (`\\server`)
    /// prefix on Windows.
    pub fn is_absolute(self, raw: &str) -> bool {
        match self {
            Self::MacOs | Self::Linux => raw.starts_with('/'),
            Self::Windows => {
                let bytes = raw.as_bytes();
                let drive = bytes.len() >= 3
                    && bytes[0].is_ascii_alphabetic()
                    && bytes[1] == b':'
                    && matches!(bytes[2], b'\\' | b'/');
                let unc = bytes.len() >= 3
                    && matches!(bytes[0], b'\\' | b'/')
                    && bytes[1] == bytes[0]
                    && !matches!(bytes[2], b'\\' | b'/');
                drive || unc
            }
        }
    }

    /// The separator of a path-list variable (`GOOSE_ADDITIONAL_CONFIG_FILES`).
    pub fn list_separator(self) -> char {
        match self {
            Self::MacOs | Self::Linux => ':',
            Self::Windows => ';',
        }
    }
}

/// Everything a lookup reads, stated explicitly.
#[derive(Debug, Clone, Copy)]
pub struct DefaultModelContext<'a> {
    /// The resolved user home ([`HomeBaseline::resolved`]); never discovered here.
    pub home: Option<&'a Path>,
    pub env: &'a DocumentEnvironment,
    /// The directory a project configuration search starts from.
    pub cwd: Option<&'a Path>,
    /// The repository root, which bounds a project configuration search.
    pub repo_root: Option<&'a Path>,
    pub platform: ConfigPlatform,
    /// `false` when the launch makes the provider ignore project-local files
    /// (see [`project_config_included`]); no project candidate is read then.
    pub include_project_config: bool,
}

impl<'a> DefaultModelContext<'a> {
    /// A context for this platform with the invocation's home, no project
    /// directory, and project configuration included.
    pub fn new(home: &'a HomeBaseline, env: &'a DocumentEnvironment) -> Self {
        Self {
            home: home.resolved(),
            env,
            cwd: None,
            repo_root: None,
            platform: ConfigPlatform::current(),
            include_project_config: true,
        }
    }

    /// The same context searching for project configuration from `cwd`,
    /// bounded by `repo_root`.
    pub fn with_project(mut self, cwd: Option<&'a Path>, repo_root: Option<&'a Path>) -> Self {
        self.cwd = cwd;
        self.repo_root = repo_root;
        self
    }

    pub fn with_project_config(mut self, include: bool) -> Self {
        self.include_project_config = include;
        self
    }

    pub fn with_platform(mut self, platform: ConfigPlatform) -> Self {
        self.platform = platform;
        self
    }

    /// One environment variable as the platform resolves its name: exactly on
    /// Unix, ignoring ASCII case on Windows ([`DocumentEnvironment::get_ignoring_ascii_case`]).
    pub(crate) fn var(&self, name: &str) -> Option<&'a str> {
        match self.platform {
            ConfigPlatform::Windows => self.env.get_ignoring_ascii_case(name),
            ConfigPlatform::MacOs | ConfigPlatform::Linux => self.env.get(name),
        }
    }
}

/// Where a default model, or a configuration that could not be read, came from.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum DefaultModelSource {
    /// A configuration file, spelled as the lookup built it (never canonicalized).
    File(PathBuf),
    /// An environment variable: inline configuration (`OPENCODE_CONFIG_CONTENT`)
    /// or a path variable whose value is not a usable path.
    Env(&'static str),
}

impl DefaultModelSource {
    /// The location as reports show it: the path, or `$NAME`.
    pub fn display_location(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for DefaultModelSource {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(path) => write!(f, "{}", path.display()),
            Self::Env(name) => write!(f, "${name}"),
        }
    }
}

/// Why a candidate configuration was passed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum UnreadableConfigKind {
    /// A path variable whose value is empty after trimming is unset; one that
    /// is not absolute for the platform is this.
    InvalidPath,
    /// The path names a directory, FIFO, socket, or device.
    NotAFile,
    /// Reading failed for a reason other than absence.
    Io,
    /// Larger than [`MAX_CONFIG_FILE_BYTES`].
    TooLarge,
    /// Not valid text in the file's format, or a key repeated in one object.
    Parse,
    /// The document or the model field has the wrong type.
    InvalidType,
}

impl UnreadableConfigKind {
    /// The `kind` field of the diagnostic's detail.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidPath => "invalid_path",
            Self::NotAFile => "not_a_file",
            Self::Io => "io",
            Self::TooLarge => "too_large",
            Self::Parse => "parse",
            Self::InvalidType => "invalid_type",
        }
    }
}

/// A candidate configuration the lookup could not use.
///
/// `reason` names what went wrong and where (a line and column, an I/O error
/// kind) but never quotes the configuration: a provider file or inline
/// variable can hold credentials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadableConfig {
    pub provider: Provider,
    pub source: DefaultModelSource,
    pub kind: UnreadableConfigKind,
    pub reason: String,
}

impl UnreadableConfig {
    /// The structured detail of the `config.provider_default_unreadable`
    /// finding: `provider`, `path` (a path or `$NAME`), `kind`, `reason`.
    pub fn detail(&self) -> Value {
        json!({
            "provider": self.provider.to_string(),
            "path": self.source.display_location(),
            "kind": self.kind.as_str(),
            "reason": self.reason,
        })
    }

    /// One line for a report: what was skipped and why.
    pub fn message(&self) -> String {
        format!(
            "{} default model: skipped {} ({})",
            self.provider,
            self.source.display_location(),
            self.reason
        )
    }
}

/// What a lookup concluded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DefaultModelOutcome {
    Found { model: String, source: DefaultModelSource },
    /// Nothing that could be read names a model.
    NotConfigured,
    /// Nothing names a model and something could not be read: the first
    /// such candidate in precedence order. Every one is on
    /// [`DefaultModelLookup::unreadable`].
    Unreadable { source: DefaultModelSource, kind: UnreadableConfigKind, reason: String },
}

/// A lookup's outcome and every candidate it passed over as unreadable,
/// including those above a lower-precedence file that did name a model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DefaultModelLookup {
    pub outcome: DefaultModelOutcome,
    pub unreadable: Vec<UnreadableConfig>,
}

impl DefaultModelLookup {
    /// The configured default model, when one was found.
    pub fn model(&self) -> Option<&str> {
        match &self.outcome {
            DefaultModelOutcome::Found { model, .. } => Some(model),
            DefaultModelOutcome::NotConfigured | DefaultModelOutcome::Unreadable { .. } => None,
        }
    }

    /// Where the model was found.
    pub fn source(&self) -> Option<&DefaultModelSource> {
        match &self.outcome {
            DefaultModelOutcome::Found { source, .. } => Some(source),
            DefaultModelOutcome::NotConfigured | DefaultModelOutcome::Unreadable { .. } => None,
        }
    }
}

/// The configured default model of `provider`, read passively.
///
/// Uncached; an invocation reads through [`DefaultModelCache`] instead.
pub fn get_default_model(provider: Provider, ctx: &DefaultModelContext<'_>) -> DefaultModelLookup {
    let spec = provider_info(provider).behavior.default_model_spec();
    read::resolve(provider, spec, plan::plan(spec, ctx))
}

/// Whether a launch of `provider` with `args` reads project-local
/// configuration.
///
/// False when `args` holds the provider's switch for ignoring project files
/// (Pi's `--no-approve`, by any of its spellings), which Claudine adds to a
/// structured Pi launch. Prediction and execution both ask this with the
/// argument list the launch passes, so they read the same candidates.
pub fn project_config_included<S: AsRef<str>>(provider: Provider, args: &[S]) -> bool {
    let Some(flag) = provider_info(provider).behavior.default_model_spec().project_config_off else {
        return true;
    };
    !args.iter().any(|arg| {
        matches!(lookup_switch(provider, &[], arg.as_ref()), SwitchLookup::Known(switch) if switch.flag == flag)
    })
}

/// [`project_config_included`] for a launch in `format`, whose companion
/// flags are the arguments Claudine adds for it.
pub fn project_config_included_in_format(provider: Provider, format: super::OutputFormat) -> bool {
    provider_info(provider)
        .output_formats
        .iter()
        .find(|support| support.format == format)
        .is_none_or(|support| project_config_included(provider, support.companion_flags))
}
