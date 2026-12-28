//! The planner the review runs in process: `ci_planner` over the reviewed
//! committed tree, with every external tool it consults run as an owned,
//! cancellable child.
//!
//! A request is built from the planner's legacy argument vector
//! (`ci_planner::request::parse_legacy_argv`), so the planning tuple, the
//! `--arguments-file` tail, and the generation flag mean what they mean on
//! the `ci-planner select` command line. The selection call itself is a [`super::PushSession`]
//! method, the seam the decision tests fake.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use chrono::{Datelike, NaiveDate};
use ci_planner::error::PlanError;
use ci_planner::host::{Output, ProcessTools, Revision, SourceTree, Tools};
use ci_planner::request::{FsInputs, Request, SelectRequest, Surface, parse_legacy_argv};
use evidence_client::git_inputs::routes::{GitTreeView, Refinement};
use evidence_client::plan_contract::PolicyDate;

use super::process::{ChildCommand, FIXED_VARIABLES, REPOSITORY_PINNING_VARIABLES, Termination};

/// The policy date of a calendar date.
pub(super) fn policy_date(today: NaiveDate) -> PolicyDate {
    u16::try_from(today.year())
        .ok()
        .and_then(|year| PolicyDate::new(year, today.month() as u8, today.day() as u8))
        .expect("the host's calendar date is a valid policy date")
}

/// The selection request of one context: `argv` in the legacy form, every
/// file it names read from disk.
pub(super) fn select_request(argv: &[String], today: PolicyDate) -> Result<SelectRequest, PlanError> {
    match parse_legacy_argv(argv, Surface::Select, today, &FsInputs)?.request {
        Request::Select(request) => Ok(request),
        Request::Apply(_) => Err(PlanError::runtime("the review's planner arguments ask for an evidence application")),
    }
}

/// `root` spelled as Cargo spells its `workspace_root` (links resolved,
/// without a Windows verbatim prefix), which the planner strips from every
/// manifest path; the reference resolved its own location the same way.
pub(super) fn planned_root(root: &Path) -> PathBuf {
    biscuit_file::canonicalize_simplified(root).unwrap_or_else(|_| root.to_path_buf())
}

/// The planner's tools for a reviewed tree: each runs where the tree is,
/// with no Git variable pinning it to the hook's repository, under the
/// hook's ownership and cancellation.
#[derive(Debug, Clone, Copy, Default)]
pub struct HookTools;

impl HookTools {
    fn run_child(program: &str, args: &[&str], cwd: &Path) -> Result<Output, PlanError> {
        let completed = ChildCommand::new(program)
            .args(args)
            .current_dir(cwd)
            .repository_independent()
            .run()
            .map_err(|error| PlanError::runtime(format!("could not run {program}: {error}")))?;
        let status = match completed.termination {
            Termination::Exited(status) => status.code().unwrap_or(-1),
            Termination::TimedOut => return Err(PlanError::runtime(format!("{program} timed out"))),
            Termination::Cancelled(_) => return Err(PlanError::runtime(format!("{program} was interrupted"))),
        };
        Ok(Output { status, stdout: completed.stdout, stderr: completed.stderr })
    }

    /// A Git read fed on stdin (`cat-file --batch`), which the supervised
    /// child cannot write to; it reads local objects only and ends with its
    /// input.
    fn run_with_input(args: &[&str], cwd: &Path, input: &[u8]) -> Result<Output, PlanError> {
        let failed = |error: std::io::Error| PlanError::runtime(format!("could not run git: {error}"));
        let mut command = Command::new("git");
        command.args(args).current_dir(cwd).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        for name in REPOSITORY_PINNING_VARIABLES {
            command.env_remove(name);
        }
        for (name, value) in FIXED_VARIABLES {
            command.env(name, value);
        }
        let mut child = command.spawn().map_err(failed)?;
        let mut stdin = child.stdin.take().expect("stdin is piped");
        let writer = {
            let input = input.to_vec();
            std::thread::spawn(move || stdin.write_all(&input))
        };
        let output = child.wait_with_output().map_err(failed)?;
        writer.join().map_err(|_| PlanError::runtime("could not write to git"))?.map_err(failed)?;
        Ok(Output { status: output.status.code().unwrap_or(-1), stdout: output.stdout, stderr: output.stderr })
    }
}

impl Tools for HookTools {
    fn cargo_metadata(&self, root: &Path) -> Result<Output, PlanError> {
        Self::run_child("cargo", &["metadata", "--no-deps", "--offline", "--format-version", "1"], root)
    }

    fn git_name_status(&self, root: &Path, base: &str, head: &str) -> Result<Output, PlanError> {
        Self::run_child("git", &["diff", "--name-status", "-z", base, head], root)
    }

    fn git(&self, root: &Path, args: &[&str], stdin: &[u8]) -> Result<Output, PlanError> {
        if stdin.is_empty() {
            Self::run_child("git", args, root)
        } else {
            Self::run_with_input(args, root, stdin)
        }
    }

    fn run(&self, root: &Path, program: &str, args: &[String]) -> Result<Output, PlanError> {
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        Self::run_child(program, &args, root)
    }

    // These read Git objects in this process, so there is no child to
    // supervise; without them the hook would plan and submit another
    // selection than CI calculates.
    fn refined_inputs(
        &self,
        root: &Path,
        commit: &str,
        package: &str,
        input_paths: &[String],
    ) -> Result<Option<Refinement>, PlanError> {
        ProcessTools.refined_inputs(root, commit, package, input_paths)
    }

    fn source_tree(&self, root: &Path, revision: Revision<'_>) -> Result<Option<SourceTree>, PlanError> {
        ProcessTools.source_tree(root, revision)
    }

    fn files(&self, root: &Path, revision: Revision<'_>) -> Result<Option<GitTreeView<'static>>, PlanError> {
        ProcessTools.files(root, revision)
    }

    fn env(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}

/// The argument vector's spelling of a staging path.
pub(super) fn path_argument(path: &Path) -> String {
    OsString::from(path).to_string_lossy().into_owned()
}
