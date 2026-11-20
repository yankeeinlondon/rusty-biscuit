//! Disk-backed phase attempts for the implementation lifecycle.
//!
//! The per-worktree journal records intent before any runner-owned edit.
//! An atomic plan replacement publishes a worktree advance. A verified
//! signed HEAD publishes a commit-mode advance.

mod document;
mod git;
mod journal;
#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    str::FromStr,
};

use biscuit_file::{PathIdentity, canonicalize_simplified, to_portable_string};
use clap::{Args, Subcommand, ValueEnum};
use color_eyre::eyre::{Report, Result, WrapErr, bail, eyre};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::{Value, json};
use uuid::{Uuid, Version};

use document::{Document, Field, Plan, check_active, open_attempt, verify_result};
use git::{Git, Head};
use journal::{Advance, Files, Journal, Outcome, Signing, State, admit_partial, matches_fields};

type Phase = u32;

#[derive(Debug, Args)]
pub(crate) struct ImplementationPhaseArgs {
    #[command(subcommand)]
    operation: Operation,
}

#[derive(Debug, Subcommand)]
enum Operation {
    Begin {
        #[command(flatten)]
        target: Target,
        #[arg(long, value_parser = clap::value_parser!(Phase).range(1..))]
        expected_phase: Phase,
    },
    Finish {
        #[command(flatten)]
        target: Target,
        #[arg(long, value_parser = clap::value_parser!(Phase).range(1..))]
        phase: Phase,
        #[arg(long)]
        attempt: AttemptId,
        #[arg(long, value_parser = parse_author)]
        implemented_by: String,
        #[arg(long, allow_hyphen_values = true)]
        commit_message: Option<String>,
    },
}

#[derive(Debug, Args)]
struct Target {
    #[arg(long)]
    plan: PathBuf,
    #[arg(long)]
    log: PathBuf,
    /// The specification to complete with the plan. Defaults to a sibling spec.md when present.
    #[arg(long)]
    spec: Option<PathBuf>,
    #[arg(long)]
    mode: Mode,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize, ValueEnum)]
#[serde(rename_all = "snake_case")]
enum Mode {
    Worktree,
    Commit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct AttemptId(Uuid);

impl AttemptId {
    fn new() -> Self {
        Self(Uuid::new_v4())
    }

    fn from_value(value: &Value) -> Option<Self> {
        value.as_str()?.parse().ok()
    }
}

impl fmt::Display for AttemptId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for AttemptId {
    type Err = &'static str;

    fn from_str(text: &str) -> std::result::Result<Self, Self::Err> {
        let problem = "expected a canonical lowercase UUIDv4";
        let id = Uuid::parse_str(text).map_err(|_| problem)?;
        if id.get_version() != Some(Version::Random)
            || id.get_variant() != uuid::Variant::RFC4122
            || id.hyphenated().to_string() != text
        {
            return Err(problem);
        }
        Ok(Self(id))
    }
}

impl Serialize for AttemptId {
    fn serialize<S: Serializer>(&self, out: S) -> std::result::Result<S::Ok, S::Error> {
        out.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for AttemptId {
    fn deserialize<D: Deserializer<'de>>(input: D) -> std::result::Result<Self, D::Error> {
        String::deserialize(input)?.parse().map_err(serde::de::Error::custom)
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
struct Attempt {
    phase: Phase,
    id: AttemptId,
}

impl Attempt {
    fn value(&self) -> Value {
        json!(self)
    }
}

#[derive(Debug, Eq, PartialEq)]
enum Begin {
    Attempt(AttemptId),
    Recompose,
    Complete,
}

pub(crate) fn run(args: ImplementationPhaseArgs, cwd: &Path, env: &HashMap<String, String>) -> i32 {
    match run_operation(args, cwd) {
        Ok(()) => 0,
        Err(report) => {
            display_failure(&report, env);
            1
        }
    }
}

fn display_failure(report: &Report, env: &HashMap<String, String>) {
    let text = report.to_string();
    let secrets = env.iter().filter(|(name, _)| claudine::secrets::is_sensitive_key_name(name))
        .map(|(_, value)| value.clone());
    let redactor = claudine::secrets::Redactor::for_message(&text).with_known_values(secrets);
    crate::log::error(redactor.redact(&text).as_str());
}

fn run_operation(args: ImplementationPhaseArgs, cwd: &Path) -> Result<()> {
    match args.operation {
        Operation::Begin { target, expected_phase } => {
            let session = Session::open(cwd, &target)?;
            let result = session.begin(expected_phase)?;
            match result {
                Begin::Attempt(id) => println!("{id}"),
                Begin::Recompose => println!("recompose"),
                Begin::Complete => println!("complete"),
            }
        }
        Operation::Finish { target, phase, attempt, implemented_by, commit_message } => {
            Session::open(cwd, &target)?.finish(
                Attempt { phase, id: attempt }, implemented_by, commit_message.as_deref(),
            )?;
        }
    }
    Ok(())
}

struct Session {
    git: Git,
    files: Files,
    journal: PathBuf,
    mode: Mode,
    _lock: File,
}

impl Session {
    fn open(cwd: &Path, target: &Target) -> Result<Self> {
        let git = Git::discover(cwd)?;
        let plan = source_path(&git, cwd, &target.plan, false)?;
        let log = source_path(&git, cwd, &target.log, true)?;
        let default_spec = git.root.join(&plan).with_file_name("spec.md");
        let spec = match &target.spec {
            Some(path) => Some(source_path(&git, cwd, path, false)?),
            None if default_spec.try_exists()? => Some(source_path(&git, cwd, &default_spec, false)?),
            None => None,
        };
        if plan == log || spec.as_ref().is_some_and(|spec| spec == &plan || spec == &log) {
            bail!("plan, log and spec must name distinct files in the worktree");
        }
        let private = git.dir.join("rusty-biscuit").join("implementation-phases");
        let journal = private.join(format!("{plan}.json"));
        let parent = journal.parent().expect("journal is under the private Git directory");
        fs::create_dir_all(parent)?;
        let lock_path = journal.with_extension("lock");
        let lock = OpenOptions::new().read(true).write(true).create(true).truncate(false).open(&lock_path)?;
        lock.try_lock().wrap_err_with(|| format!("{}: cannot acquire implementation phase lock", lock_path.display()))?;
        Ok(Self { git, files: Files { plan, log, spec }, journal, mode: target.mode, _lock: lock })
    }

    fn plan_path(&self) -> PathBuf {
        self.git.root.join(&self.files.plan)
    }

    fn log_path(&self) -> PathBuf {
        self.git.root.join(&self.files.log)
    }

    fn spec_path(&self) -> Option<PathBuf> {
        self.files.spec.as_ref().map(|spec| self.git.root.join(spec))
    }

    fn begin(&self, expected: Phase) -> Result<Begin> {
        let mut prior = Journal::load(&self.journal, &self.files)?;
        if let Some(journal) = &mut prior {
            self.reconcile(journal)?;
        }
        let path = self.plan_path();
        let plan = Plan::read(&Document::read(&path)?, &path)?;
        let log_path = self.log_path();
        let log = Document::read_log(&log_path)?;
        let head = self.git.head()?;
        let outcome = match prior.as_ref() {
            Some(journal) => self.admit_begin(journal, &plan, &log, &head)?,
            None => Outcome::Replaced,
        };
        if plan.current == plan.total + 1 {
            return Ok(Begin::Complete);
        }
        if plan.current != expected {
            return Ok(Begin::Recompose);
        }
        if let Some(spec) = self.spec_path() {
            Document::read(&spec)?;
        }
        if self.mode == Mode::Commit {
            self.admit_commit(prior.as_ref(), &head)?;
        }
        let attempt = Attempt { phase: plan.current, id: AttemptId::new() };
        let mut journal = Journal {
            version: 1,
            files: self.files.clone(),
            head,
            mode: self.mode,
            attempt,
            total: plan.total,
            state: State::Opening { previous: Field::read(&log, "phase_attempt"), outcome },
        };
        // Verify the edit before intent becomes durable. A refused edit has
        // no attempt to recover.
        log.edit(&log_path, &[("phase_attempt", Field::set(attempt.value())), ("phase_result", Field::Absent)])?;
        journal.save(&self.journal)?;
        self.finish_opening(&mut journal)?;
        Ok(Begin::Attempt(attempt.id))
    }

    fn admit_begin(&self, journal: &Journal, plan: &Plan, log: &Document, head: &Head) -> Result<Outcome> {
        let (expected, expected_head, outcome) = match &journal.state {
            State::Advanced { head } => (journal.attempt.phase + 1, head, Outcome::Advanced),
            State::Open { .. } => (journal.attempt.phase, &journal.head, Outcome::Replaced),
            State::RolledBack { outcome, .. } => (journal.attempt.phase, &journal.head, *outcome),
            _ => unreachable!("begin reconciles unfinished journal changes first"),
        };
        let plan_path = self.plan_path();
        if plan.current != expected || plan.total != journal.total {
            bail!("{}: phase or total_phases changed independently of the journal", plan_path.display());
        }
        if expected_head != head {
            bail!("{}: Git branch or HEAD changed since the journal's last known state", self.journal.display());
        }
        check_active(log, &self.log_path(), &journal.attempt)?;
        if matches!(journal.state, State::Advanced { .. })
            && Document::read(&plan_path)?.fields.get("last_completed_attempt") != Some(&journal.attempt.value())
        {
            bail!("{}: last_completed_attempt does not match the journal", plan_path.display());
        }
        Ok(outcome)
    }

    fn admit_commit(&self, prior: Option<&Journal>, head: &Head) -> Result<()> {
        if head.branch.is_none() {
            bail!("{}: commit mode requires a named Git branch", self.git.root.display());
        }
        self.git.clean_index(None)?;
        let actual = self.git.snapshot()?;
        let allowed = prior.and_then(|journal| match &journal.state {
            State::Open { baseline } => baseline.as_ref(),
            State::RolledBack { retained, .. } => retained.as_ref(),
            _ => None,
        });
        if let Some(snapshot) = allowed {
            if snapshot != &actual {
                bail!("{}: retained phase work changed since the last recorded snapshot. Prerequisite: restore those bytes or retry in worktree mode", self.git.root.display());
            }
        } else if !actual.dirty.is_empty() {
            bail!("{}: a fresh commit-mode attempt requires a clean Git worktree", self.git.root.display());
        }
        Ok(())
    }

    fn finish(&self, attempt: Attempt, author: String, message: Option<&str>) -> Result<()> {
        if !provider_model(&author) {
            bail!("implemented_by must name a provider/model");
        }
        let mut journal = Journal::load(&self.journal, &self.files)?
            .ok_or_else(|| eyre!("{}: no active phase attempt", self.journal.display()))?;
        if journal.attempt != attempt || journal.mode != self.mode {
            bail!("{}: phase, attempt id or mode does not match the active journal", self.journal.display());
        }
        self.reconcile(&mut journal)?;
        let State::Open { baseline } = &journal.state else {
            bail!("{}: phase attempt is already closed", self.journal.display());
        };
        let plan_path = self.plan_path();
        let plan = Document::read(&plan_path)?;
        let phase = Plan::read(&plan, &plan_path)?;
        if phase.current != attempt.phase || phase.total != journal.total {
            bail!("{}: phase or total_phases changed during the attempt", plan_path.display());
        }
        let log_path = self.log_path();
        let log = Document::read(&log_path)?;
        check_active(&log, &log_path, &attempt)?;
        verify_result(&log, &log_path, &attempt)?;
        self.require_head(&journal.head)?;
        let spec_path = self.spec_path().filter(|_| attempt.phase == journal.total);
        let spec = spec_path.as_deref().map(Document::read).transpose()?;
        let advance = Advance::new(&plan, &log, spec.as_ref(), attempt.phase + 1, author);
        let signing = if let Some(baseline) = baseline {
            self.git.clean_index(Some(&baseline.index))?;
            Signing::Pending { index: baseline.index.clone() }
        } else {
            Signing::Worktree
        };
        let log_next = log.edit(&log_path, &advance.log_fields(&journal, true))?;
        let plan_next = plan.edit(&plan_path, &advance.plan_fields(&journal, true))?;
        let spec_next = spec_path.as_ref().zip(spec.as_ref()).map(|(path, spec)| {
            spec.edit(path, &advance.spec_fields(true).expect("final spec fields recorded"))
        }).transpose()?;
        journal.state = State::Prepared { advance: Box::new(advance), signing: signing.clone() };
        journal.save(&self.journal)?;
        atomic_write(&log_path, log_next.as_bytes())?;
        if let Some((path, text)) = spec_path.as_ref().zip(spec_next.as_ref()) {
            atomic_write(path, text.as_bytes())?;
        }
        self.require_head(&journal.head)?;
        atomic_write(&plan_path, plan_next.as_bytes())?;
        if let Signing::Pending { index } = signing {
            self.sign(&mut journal, index, message)?;
        }
        self.reconcile(&mut journal)?;
        if !matches!(journal.state, State::Advanced { .. }) {
            bail!("{}: phase did not reach its commit point. Prerequisite: restart the phase", self.journal.display());
        }
        Ok(())
    }

    fn sign(&self, journal: &mut Journal, original_index: String, message: Option<&str>) -> Result<()> {
        let private = tempfile::tempdir_in(self.journal.parent().expect("journal has a parent"))?;
        let index = private.path().join("index");
        let stage = (|| {
            let staged = self.git.stage(&index)?;
            self.verify_tree(journal, None, Some(&index))?;
            self.require_head(&journal.head)?;
            self.git.clean_index(Some(&original_index))?;
            Ok::<_, color_eyre::eyre::Report>(staged)
        })();
        let staged = match stage {
            Ok(staged) => staged,
            Err(error) => {
                self.reconcile(journal)?;
                return Err(error);
            }
        };
        let State::Prepared { signing, .. } = &mut journal.state else {
            unreachable!("signed commit must have a prepared journal");
        };
        *signing = Signing::Staged { index: original_index, staged };
        journal.save(&self.journal)?;
        let default_message = format!(
            "Implement {} phase {}",
            self.plan_path().parent().and_then(Path::file_name)
                .and_then(|name| name.to_str()).unwrap_or("plan"),
            journal.attempt.phase,
        );
        let signed = self.git.sign(&index, message.unwrap_or(&default_message));
        if matches!(signed, Ok(true)) {
            return Ok(());
        }
        self.require_head(&journal.head)?;
        self.rollback(journal, Outcome::SigningFailed)?;
        let failure = format!("{}: {}", self.journal.display(), Outcome::SigningFailed.label());
        signed.wrap_err_with(|| failure.clone())?;
        Err(eyre!(failure))
    }

    fn reconcile(&self, journal: &mut Journal) -> Result<()> {
        match &journal.state {
            State::Opening { .. } | State::Prepared { .. } if journal.mode != self.mode => {
                bail!("{}: recovery requires the journal's original mode", self.journal.display());
            }
            State::Opening { .. } => return self.finish_opening(journal),
            State::Prepared { .. } => {}
            _ => return Ok(()),
        }
        let head = self.git.head()?;
        if head.branch != journal.head.branch {
            bail!("{}: Git branch changed during the advance. Prerequisite: return to the original branch", self.journal.display());
        }
        let State::Prepared { advance, signing } = &journal.state else {
            unreachable!();
        };
        match signing {
            Signing::Worktree if head == journal.head => {
                let path = self.plan_path();
                let plan = Document::read(&path)?;
                if matches_fields(&plan, &advance.plan_fields(journal, true)) {
                    self.verify_tree(journal, None, None)?;
                } else if advance.prior_phase_matches(&plan, &path, journal)? {
                    return self.rollback(journal, Outcome::Interrupted);
                } else {
                    bail!("{}: unexplained phase or completion pointer. Prerequisite: restore the recorded plan state", path.display());
                }
            }
            Signing::Pending { .. } | Signing::Staged { .. } if head == journal.head => {
                return self.rollback(journal, Outcome::Interrupted);
            }
            Signing::Staged { index, staged } => {
                self.git.prove_commit(&head, &journal.head, staged)?;
                self.verify_tree(journal, Some(&head), None)?;
                self.restore_fields(journal, true)?;
                self.git.publish_index(index, staged, &head)?;
            }
            _ => bail!("{}: Git HEAD changed outside the prepared commit. Prerequisite: restore the recorded Git state", self.journal.display()),
        }
        journal.state = State::Advanced { head };
        journal.save(&self.journal)
    }

    fn finish_opening(&self, journal: &mut Journal) -> Result<()> {
        self.require_head(&journal.head)?;
        let State::Opening { previous, outcome } = &journal.state else {
            unreachable!();
        };
        let plan_path = self.plan_path();
        let plan = Plan::read(&Document::read(&plan_path)?, &plan_path)?;
        if plan.current != journal.attempt.phase || plan.total != journal.total {
            bail!("{}: phase changed while opening an attempt", plan_path.display());
        }
        let path = self.log_path();
        let log = Document::read_log(&path)?;
        let active = Field::read(&log, "phase_attempt");
        if active == *previous {
            open_attempt(&log, &path, &journal.attempt, outcome.label())?;
        } else {
            check_active(&log, &path, &journal.attempt)?;
        }
        let baseline = if journal.mode == Mode::Commit {
            self.git.clean_index(None)?;
            Some(self.git.snapshot()?)
        } else {
            None
        };
        journal.state = State::Open { baseline };
        journal.save(&self.journal)
    }

    fn verify_tree(&self, journal: &Journal, head: Option<&Head>, index: Option<&Path>) -> Result<()> {
        let State::Prepared { advance, .. } = &journal.state else {
            unreachable!();
        };
        let read = |relative: &str| match (head, index) {
            (Some(head), _) => self.git.committed_document(head, relative),
            (_, Some(index)) => self.git.staged_document(index, relative),
            _ => Document::read(&self.git.root.join(relative)),
        };
        let plan_path = self.plan_path();
        let plan = read(&self.files.plan)?;
        if !matches_fields(&plan, &advance.plan_fields(journal, true))
            || Plan::read(&plan, &plan_path)?.total != journal.total
        {
            bail!("{}: phase or last_completed_attempt does not match the verified advance", plan_path.display());
        }
        let log_path = self.log_path();
        let log = read(&self.files.log)?;
        check_active(&log, &log_path, &journal.attempt)?;
        verify_result(&log, &log_path, &journal.attempt)?;
        if !matches_fields(&log, &advance.log_fields(journal, true)) {
            bail!("{}: completed_phase does not match the verified advance", log_path.display());
        }
        if let Some(fields) = advance.spec_fields(true) {
            let spec = self.files.spec.as_deref().expect("journal validated spec identity");
            if !matches_fields(&read(spec)?, &fields) {
                bail!("{}: implementation flags do not match the verified advance", self.git.root.join(spec).display());
            }
        }
        Ok(())
    }

    fn rollback(&self, journal: &mut Journal, outcome: Outcome) -> Result<()> {
        self.require_head(&journal.head)?;
        let State::Prepared { signing, .. } = &journal.state else {
            unreachable!();
        };
        let index = match signing {
            Signing::Pending { index } | Signing::Staged { index, .. } => Some(index),
            Signing::Worktree => None,
        };
        if let Some(index) = index {
            self.git.clean_index(Some(index))?;
        }
        self.restore_fields(journal, false)?;
        let retained = index.map(|_| self.git.snapshot()).transpose()?;
        journal.state = State::RolledBack { retained, outcome };
        journal.save(&self.journal)
    }

    fn restore_fields(&self, journal: &Journal, forward: bool) -> Result<()> {
        let State::Prepared { advance, .. } = &journal.state else {
            unreachable!();
        };
        let plan_path = self.plan_path();
        let plan = Document::read(&plan_path)?;
        let current = Plan::read(&plan, &plan_path)?;
        if current.total != journal.total
            || (!advance.prior_phase_matches(&plan, &plan_path, journal)?
                && !matches_fields(&plan, &advance.plan_fields(journal, true)))
        {
            bail!("{}: unexplained phase or completion pointer. Prerequisite: restore the recorded plan state", plan_path.display());
        }
        let log_path = self.log_path();
        let log = Document::read(&log_path)?;
        check_active(&log, &log_path, &journal.attempt)?;
        admit_partial(&log_path, &log, &advance.log_fields(journal, false), &advance.log_fields(journal, true))?;
        if let Some(before) = advance.spec_fields(false) {
            let path = self.spec_path().expect("journal validated spec identity");
            let spec = Document::read(&path)?;
            let after = advance.spec_fields(true).expect("spec intended values");
            admit_partial(&path, &spec, &before, &after)?;
            spec.write(&path, if forward { &after } else { &before })?;
        }
        log.write(&log_path, &advance.log_fields(journal, forward))?;
        plan.write(&plan_path, &advance.plan_fields(journal, forward))
    }

    fn require_head(&self, expected: &Head) -> Result<()> {
        if &self.git.head()? != expected {
            bail!("{}: Git branch or HEAD changed during the attempt. Prerequisite: restore the original Git state", self.journal.display());
        }
        Ok(())
    }
}

/// The typed CLI inputs are native paths. Resolve existing ancestors even
/// for a new log, so an alias cannot escape the worktree or target Git data.
fn source_path(git: &Git, cwd: &Path, input: &Path, allow_missing: bool) -> Result<String> {
    let input = cwd.join(input);
    let invalid = |reason: &str| eyre!("{}: {reason}", input.display());
    let path = match fs::symlink_metadata(&input) {
        Ok(_) => {
            let path = canonicalize_simplified(&input)?;
            if !path.is_file() {
                return Err(invalid("expected a regular Markdown file"));
            }
            path
        }
        Err(e) if allow_missing && e.kind() == io::ErrorKind::NotFound => {
            let parent = input.parent().ok_or_else(|| invalid("log path has no parent"))?;
            let name = input.file_name().ok_or_else(|| invalid("log path has no filename"))?;
            canonicalize_simplified(parent)?.join(name)
        }
        Err(e) => return Err(Report::new(e).wrap_err(format!("{}: cannot open Markdown path", input.display()))),
    };
    let identity = PathIdentity::new(&path);
    let root = PathIdentity::new(&git.root);
    let relative = identity.strip_prefix(&root)
        .filter(|parts| !parts.is_empty())
        .ok_or_else(|| invalid("file must be inside the active Git worktree"))?;
    if identity.starts_with(&PathIdentity::new(&git.dir))
        || identity.starts_with(&PathIdentity::new(&git.common_dir))
        || relative.iter().any(|part| part.eq_ignore_ascii_case(".git"))
    {
        return Err(invalid("file must be outside Git metadata"));
    }
    let spelling = path.components().skip(path.components().count() - relative.len()).collect::<PathBuf>();
    if relative.iter().any(|part| part.to_str().is_none_or(|part| part.contains('\\'))) {
        return Err(invalid("file must have a portable UTF-8 worktree path"));
    }
    Ok(to_portable_string(&spelling))
}

fn atomic_write(path: &Path, bytes: &[u8]) -> Result<()> {
    let write = || -> io::Result<()> {
        let parent = path.parent().ok_or_else(|| io::Error::other("no parent directory"))?;
        let mut temp = tempfile::NamedTempFile::new_in(parent)?;
        match fs::metadata(path) {
            Ok(metadata) => temp.as_file().set_permissions(metadata.permissions())?,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
        }
        temp.write_all(bytes)?;
        temp.as_file().sync_all()?;
        temp.persist(path).map_err(|e| e.error)?;
        #[cfg(unix)]
        File::open(parent)?.sync_all()?;
        Ok(())
    };
    write().wrap_err_with(|| format!("{}: atomic replacement failed", path.display()))
}

fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    input: D,
) -> std::result::Result<Option<T>, D::Error> {
    Option::<T>::deserialize(input)
}

fn provider_model(value: &str) -> bool {
    value.split_once('/').is_some_and(|(provider, model)| {
        !provider.is_empty() && !model.is_empty() && !value.chars().any(char::is_whitespace)
    })
}

fn parse_author(value: &str) -> std::result::Result<String, &'static str> {
    if provider_model(value) { Ok(value.to_owned()) } else { Err("expected a provider/model") }
}

fn diagnostic(input: &str) -> String {
    let redactor = claudine::secrets::Redactor::for_message(input);
    redactor.redact(input).as_str().chars().take(500)
        .map(|c| if c.is_control() { ' ' } else { c }).collect()
}
