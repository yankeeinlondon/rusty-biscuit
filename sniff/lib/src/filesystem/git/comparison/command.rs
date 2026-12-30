//! Starting Git for a comparison.
//!
//! Every Git child of a comparison goes through [`GitRunner::run`], which
//! fixes the program, the environment and the deadline, and reports the start.

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use super::object_stores;
use super::private::PrivateRepository;
use super::version;
use crate::process::{self, CapturedOutput, ProcessError, TreeConfig, timeouts};
use crate::programs::git_program::{ResolveError, ResolvedGit, resolve_outside};

/// Why a Git child gave no output. An exit status, whatever it is, is output.
#[derive(Debug, thiserror::Error)]
pub(crate) enum GitRunError {
    /// No Git could be chosen. Only [`GitRunError::is_missing`] may be
    /// answered by a comparison that does without Git.
    #[error(transparent)]
    Program(#[from] ResolveError),
    /// The chosen Git did not start, or its process tree could not be owned.
    /// Never evidence that Git is absent.
    #[error("Git could not be started: {0}")]
    Spawn(std::io::Error),
    #[error("Git did not finish within {}s and was stopped", .0.as_secs_f64())]
    Timeout(Duration),
    /// Running this Git in a partial clone could download missing objects.
    #[error("{0}")]
    LazyFetch(String),
}

impl GitRunError {
    pub(crate) fn is_missing(&self) -> bool {
        matches!(self, Self::Program(ResolveError::Missing))
    }
}

/// Which repository a Git child works in.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Checkout<'a> {
    /// The private repository, with an environment built from nothing.
    Private,
    /// The source checkout, with the caller's environment, configuration and
    /// drivers. Object writes are redirected, and grafts and the shallow
    /// boundary come from the private copies. `work_tree` is `None` for a bare
    /// repository.
    Live {
        git_dir: &'a Path,
        work_tree: Option<&'a Path>,
        /// The source's index, given when `git_dir` only stands in for the
        /// source's own directory. The configuration there is then complete.
        index: Option<&'a Path>,
    },
}

/// Where a Git child runs and which objects it can see.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Workspace<'a> {
    /// Receives every object Git writes, in either kind of checkout.
    pub(crate) private: &'a PrivateRepository,
    /// The source's stores, from `object_stores::resolve`; only read.
    pub(crate) source_stores: &'a [PathBuf],
    pub(crate) checkout: Checkout<'a>,
}

/// Runs the Git children of one comparison context.
#[derive(Clone)]
pub(crate) struct GitRunner {
    program: Program,
    deadline: Duration,
    observer: Option<fn(&[&str])>,
    /// Why the program may not run in a partial clone, once it was asked.
    lazy_fetch: Arc<OnceLock<Option<String>>>,
    #[cfg(test)]
    script: Option<Arc<Script>>,
}

/// Answers a command in place of a process, or `None` to let Git run it.
#[cfg(test)]
pub(super) type Script = dyn Fn(&[&str]) -> Option<Result<CapturedOutput, GitRunError>> + Send + Sync;

impl GitRunner {
    /// Finds Git at the first command, outside `untrusted_roots`, and keeps
    /// that program for every later one, clones included.
    pub(crate) fn outside(untrusted_roots: Vec<PathBuf>) -> Self {
        Self {
            program: Program::Resolve { untrusted_roots, resolved: Arc::default() },
            deadline: timeouts::COMPARISON,
            observer: None,
            lazy_fetch: Arc::default(),
            #[cfg(test)]
            script: None,
        }
    }

    pub(crate) fn with_observer(self, observer: fn(&[&str])) -> Self {
        Self { observer: Some(observer), ..self }
    }

    /// Whether both run the same program, chosen now if it was not before.
    pub(crate) fn same_program(&self, other: &Self) -> bool {
        self.program.is(&other.program)
    }

    /// Refuses a Git that may download missing objects despite
    /// `GIT_NO_LAZY_FETCH`. Asks for its version once, in `private`, for this
    /// runner and all its clones. A missing Git is accepted, since it cannot
    /// download anything.
    pub(crate) fn require_no_lazy_fetch(&self, private: &PrivateRepository) -> Result<(), GitRunError> {
        let refusal = self.lazy_fetch.get_or_init(|| {
            let workspace = Workspace { private, source_stores: &[], checkout: Checkout::Private };
            match self.run(&workspace, &["version"]) {
                Ok(output) if output.status.success() && version::honors_no_lazy_fetch(&output.stdout_lossy()) => None,
                Ok(output) => Some(format!(
                    "this Git may download missing objects of a partial clone: '{}'",
                    output.stdout_lossy().trim()
                )),
                Err(error) if error.is_missing() => None,
                Err(error) => Some(format!("the Git version is unknown: {error}")),
            }
        });
        refusal.clone().map_or(Ok(()), |reason| Err(GitRunError::LazyFetch(reason)))
    }

    /// Runs `git <args>` in `workspace` and waits for it and everything it
    /// started, returning both streams whatever the exit status.
    pub(crate) fn run<A: AsRef<OsStr>>(
        &self,
        workspace: &Workspace<'_>,
        args: &[A],
    ) -> Result<CapturedOutput, GitRunError> {
        #[cfg(test)]
        if let Some(script) = &self.script {
            let args: Vec<_> = args.iter().map(|arg| arg.as_ref().to_string_lossy()).collect();
            if let Some(answer) = script(&args.iter().map(AsRef::as_ref).collect::<Vec<_>>()) {
                return answer;
            }
        }
        let (mut command, installation) = self.program.command()?;
        workspace.configure(&mut command, installation);
        command.args(args);
        // A session of its own: no child can prompt on the caller's terminal.
        process::run_command_observed(&mut command, self.deadline, TreeConfig::session(), || {
            if let Some(observer) = self.observer {
                let args: Vec<_> = args.iter().map(|arg| arg.as_ref().to_string_lossy()).collect();
                observer(&args.iter().map(AsRef::as_ref).collect::<Vec<_>>());
            }
        })
        .map_err(|error| match error {
            ProcessError::Spawn(error) => GitRunError::Spawn(error),
            ProcessError::Timeout => GitRunError::Timeout(self.deadline),
        })
    }
}

/// A command and the `PATH`-like variables an isolated child of it needs.
type Prepared = (Command, Vec<(&'static str, OsString)>);

#[derive(Clone)]
enum Program {
    Resolve { untrusted_roots: Vec<PathBuf>, resolved: Arc<OnceLock<Choice>> },
    #[cfg(test)]
    Injected(Arc<dyn Fn() -> Result<Command, ResolveError> + Send + Sync>),
}

impl Program {
    fn is(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Resolve { untrusted_roots, resolved },
                Self::Resolve { untrusted_roots: other_roots, resolved: other_resolved },
            ) => chosen(untrusted_roots, resolved) == chosen(other_roots, other_resolved),
            #[cfg(test)]
            (Self::Injected(factory), Self::Injected(other)) => Arc::ptr_eq(factory, other),
            #[cfg(test)]
            _ => false,
        }
    }

    fn command(&self) -> Result<Prepared, ResolveError> {
        match self {
            Self::Resolve { untrusted_roots, resolved } => {
                let git = chosen(untrusted_roots, resolved).as_ref().map_err(Clone::clone)?;
                Ok((git.command(), git.installation_env()))
            }
            #[cfg(test)]
            Self::Injected(factory) => Ok((factory()?, Vec::new())),
        }
    }
}

type Choice = Result<ResolvedGit, ResolveError>;

fn chosen<'a>(untrusted_roots: &[PathBuf], resolved: &'a OnceLock<Choice>) -> &'a Choice {
    resolved.get_or_init(|| resolve_outside(untrusted_roots))
}

#[cfg(test)]
impl GitRunner {
    /// Starts `factory`'s command for every Git child, with `deadline`.
    pub(super) fn injected(
        factory: impl Fn() -> Result<Command, ResolveError> + Send + Sync + 'static,
        deadline: Duration,
    ) -> Self {
        Self { program: Program::Injected(Arc::new(factory)), deadline, ..Self::outside(Vec::new()) }
    }

    pub(super) fn with_script(self, script: Arc<Script>) -> Self {
        Self { script: Some(script), ..self }
    }
}

impl std::fmt::Debug for GitRunner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GitRunner").field("program", &self.program).field("deadline", &self.deadline).finish_non_exhaustive()
    }
}

impl std::fmt::Debug for Program {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Resolve { resolved, .. } => f.debug_tuple("Resolve").field(&resolved.get()).finish(),
            #[cfg(test)]
            Self::Injected(_) => f.write_str("Injected"),
        }
    }
}

/// Variables that point Git at a repository, or change the one it finds. The
/// caller's own `git -c` settings (`GIT_CONFIG_*`) are not among them.
const REPOSITORY_REDIRECTS: [&str; 16] = [
    "GIT_ALTERNATE_OBJECT_DIRECTORIES",
    "GIT_CEILING_DIRECTORIES",
    "GIT_COMMON_DIR",
    "GIT_DIR",
    "GIT_DISCOVERY_ACROSS_FILESYSTEM",
    "GIT_GRAFT_FILE",
    "GIT_IMPLICIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_NAMESPACE",
    "GIT_NO_REPLACE_OBJECTS",
    "GIT_OBJECT_DIRECTORY",
    "GIT_PREFIX",
    "GIT_REFERENCE_BACKEND",
    "GIT_REPLACE_REF_BASE",
    "GIT_SHALLOW_FILE",
    "GIT_WORK_TREE",
];

impl Workspace<'_> {
    fn configure(&self, command: &mut Command, installation: Vec<(&'static str, OsString)>) {
        match self.checkout {
            Checkout::Private => self.isolate(command, installation),
            Checkout::Live { git_dir, work_tree, index } => {
                for name in REPOSITORY_REDIRECTS {
                    command.env_remove(name);
                }
                command.current_dir(work_tree.unwrap_or(git_dir)).env("GIT_DIR", git_dir);
                if let Some(work_tree) = work_tree {
                    command.env("GIT_WORK_TREE", work_tree);
                }
                command
                    .env("GIT_SHALLOW_FILE", self.private.shallow_file())
                    .env("GIT_GRAFT_FILE", self.private.graft_file());
                if let Some(index) = index {
                    command
                        .env("GIT_INDEX_FILE", index)
                        .env("GIT_CONFIG_NOSYSTEM", "1")
                        .env("GIT_CONFIG_SYSTEM", self.private.empty_file())
                        .env("GIT_CONFIG_GLOBAL", self.private.empty_file());
                }
            }
        }
        command
            .env("GIT_OBJECT_DIRECTORY", self.private.objects())
            .env("GIT_ALTERNATE_OBJECT_DIRECTORIES", object_stores::alternates_value(self.source_stores))
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_TERMINAL_PROMPT", "0")
            // Set and empty, it also stops Git from trying `core.askPass` and
            // `SSH_ASKPASS`.
            .env("GIT_ASKPASS", "")
            .env("GCM_INTERACTIVE", "never");
    }

    fn isolate(&self, command: &mut Command, installation: Vec<(&'static str, OsString)>) {
        let private = self.private;
        command.env_clear().envs(installation);
        // Without these, Windows programs and Apple's `/usr/bin/git` shim,
        // which starts the selected developer tools, do not run.
        #[cfg(windows)]
        let kept = "SystemRoot";
        #[cfg(not(windows))]
        let kept = "DEVELOPER_DIR";
        if let Some(value) = std::env::var_os(kept) {
            command.env(kept, value);
        }
        command
            .current_dir(private.work_tree())
            .env("LC_ALL", "C")
            .env("HOME", private.home())
            .env("USERPROFILE", private.home())
            .env("XDG_CONFIG_HOME", private.home())
            .env("TMPDIR", private.temp())
            .env("TMP", private.temp())
            .env("TEMP", private.temp())
            .env("GIT_DIR", private.git_dir())
            .env("GIT_WORK_TREE", private.work_tree())
            .env("GIT_INDEX_FILE", private.git_dir().join("index"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_SYSTEM", private.empty_file())
            .env("GIT_CONFIG_GLOBAL", private.empty_file())
            .env("GIT_ATTR_NOSYSTEM", "1")
            // Through the environment these outrank any configuration file,
            // and the paths need no quoting.
            .env("GIT_CONFIG_COUNT", "2")
            .env("GIT_CONFIG_KEY_0", "core.hooksPath")
            .env("GIT_CONFIG_VALUE_0", private.hooks())
            .env("GIT_CONFIG_KEY_1", "core.attributesFile")
            .env("GIT_CONFIG_VALUE_1", private.empty_file());
    }
}

#[cfg(test)]
#[path = "command_tests.rs"]
pub(super) mod tests;
