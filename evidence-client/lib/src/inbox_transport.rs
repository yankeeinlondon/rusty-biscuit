//! Explicit Git transport for immutable inbox refs.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use async_trait::async_trait;

use crate::error::EvidenceError;
use crate::git_inputs::ObjectId;
use crate::inbox::{InboxTransport, REF_PREFIX, SubmissionState, SubmitReceipt};

pub struct GitInboxTransport {
    repo: PathBuf,
    remote: String,
}

impl GitInboxTransport {
    pub fn new(repo: &Path, remote: &str) -> Result<Self, EvidenceError> {
        if remote.is_empty() || remote.starts_with('-') || remote.chars().any(char::is_control) {
            return Err(EvidenceError::InvalidInput("invalid inbox remote".to_owned()));
        }
        Ok(Self { repo: repo.to_path_buf(), remote: remote.to_owned() })
    }

    /// Fetch one exact submitted commit by SHA, outside all tracking refs.
    pub fn fetch(&self, commit: &ObjectId) -> Result<(), EvidenceError> {
        if commit.to_raw().is_none() {
            return Err(EvidenceError::InvalidInput("inbox fetch needs a full commit ID".to_owned()));
        }
        let result = self.git().args([
            "fetch", "--no-tags", "--no-write-fetch-head", "--no-recurse-submodules",
            "--refmap=", "--", &self.remote, &commit.0,
        ]).output().map_err(|error| io_error("fetch", error))?;
        status("fetch", &result)
    }

    /// Delete one exact ref using a protected credential. Git checks the
    /// expected commit at the server, including a move after the forge read.
    pub fn delete_exact(
        &self, reference: &str, commit: &ObjectId, github_token: Option<&str>,
    ) -> Result<(), EvidenceError> {
        use base64::Engine as _;

        exact_ref(reference)?;
        if commit.to_raw().is_none() || commit.0.bytes().all(|byte| byte == b'0') {
            return Err(EvidenceError::InvalidInput("inbox deletion needs a full nonzero commit ID".to_owned()));
        }
        let hooks = tempfile::tempdir().map_err(|error| io_error("delete", error))?;
        let mut config = std::ffi::OsString::from("core.hooksPath=");
        config.push(hooks.path());
        let mut command = self.git();
        if let Some(token) = github_token {
            if self.remote != "https://github.com/yankeeinlondon/rusty-biscuit.git" || token.is_empty() {
                return Err(EvidenceError::InvalidInput("inbox acknowledgment requires the canonical HTTPS remote and a token".to_owned()));
            }
            let encoded = base64::engine::general_purpose::STANDARD.encode(format!("x-access-token:{token}"));
            command.env("GIT_CONFIG_COUNT", "2")
                .env("GIT_CONFIG_KEY_0", "http.https://github.com/.extraheader")
                .env("GIT_CONFIG_VALUE_0", format!("Authorization: Basic {encoded}"))
                .env("GIT_CONFIG_KEY_1", "http.followRedirects")
                .env("GIT_CONFIG_VALUE_1", "false");
        }
        let result = command.arg("-c").arg(config).args([
            "-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=15",
            "push", "--no-follow-tags", "--recurse-submodules=no",
            &format!("--force-with-lease={reference}:{}", commit.0),
            "--", &self.remote, &format!(":{reference}"),
        ]).output().map_err(|error| io_error("delete", error))?;
        status("delete", &result)
    }

    fn git(&self) -> Command {
        let mut command = Command::new("git");
        command.current_dir(&self.repo).stdin(Stdio::null())
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GCM_INTERACTIVE", "Never")
            .env("GIT_SSH_COMMAND", "ssh -o BatchMode=yes -o ConnectTimeout=10")
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE");
        command
    }
}

fn io_error(operation: &str, error: std::io::Error) -> EvidenceError {
    EvidenceError::Unavailable(format!("inbox git {operation}: {error}"))
}

fn status(operation: &str, result: &Output) -> Result<(), EvidenceError> {
    if result.status.success() {
        Ok(())
    } else {
        Err(EvidenceError::Unavailable(format!("inbox git {operation} exited {}", result.status)))
    }
}

fn exact_ref(reference: &str) -> Result<(), EvidenceError> {
    let valid = reference.strip_prefix(REF_PREFIX).is_some_and(|suffix| {
        suffix.len() == 64 && suffix.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    });
    if valid { Ok(()) } else { Err(EvidenceError::InvalidInput("invalid full inbox ref".to_owned())) }
}

#[async_trait]
impl InboxTransport for GitInboxTransport {
    async fn tip(&self, reference: &str) -> Result<Option<ObjectId>, EvidenceError> {
        exact_ref(reference)?;
        let result = self.git().args([
            "ls-remote", "--refs", "--exit-code", "--", &self.remote, reference,
        ]).output().map_err(|error| io_error("ls-remote", error))?;
        if result.status.code() == Some(2) && result.stdout.is_empty() {
            return Ok(None);
        }
        status("ls-remote", &result)?;
        let invalid = || EvidenceError::Unavailable("git ls-remote did not return the exact inbox ref and full commit".to_owned());
        let text = std::str::from_utf8(&result.stdout).map_err(|_| invalid())?;
        let entry = text.strip_suffix('\n').ok_or_else(invalid)?;
        let (commit, found) = entry.trim_end_matches('\r').split_once('\t').ok_or_else(invalid)?;
        let commit = ObjectId(commit.to_owned());
        if found != reference || commit.to_raw().is_none() {
            return Err(invalid());
        }
        self.fetch(&commit)?;
        Ok(Some(commit))
    }

    async fn create(&self, reference: &str, commit: &ObjectId) -> Result<(), EvidenceError> {
        self.push_create(reference, commit)?.1
    }
}

/// What a create push's own report establishes about the remote ref.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PushReport {
    /// The remote reported the ref created, or already at this commit.
    Created,
    /// Git did not send the update, or the remote refused it: this push
    /// cannot have created the ref.
    Rejected,
    /// No report for the ref (a lost connection, a crash, or a
    /// `[remote failure]`): the ref may exist.
    Unknown,
}

impl GitInboxTransport {
    fn push_create(
        &self, reference: &str, commit: &ObjectId,
    ) -> Result<(PushReport, Result<(), EvidenceError>), EvidenceError> {
        exact_ref(reference)?;
        if commit.to_raw().is_none() {
            return Err(EvidenceError::InvalidInput("inbox push needs a full commit ID".to_owned()));
        }
        // This invocation has one validated inbox refspec and cannot invoke
        // the ordinary hook recursively.
        let hooks = tempfile::tempdir().map_err(|error| io_error("push", error))?;
        let mut config = std::ffi::OsString::from("core.hooksPath=");
        config.push(hooks.path());
        let result = self.git().arg("-c").arg(config).args([
            "-c", "http.lowSpeedLimit=1", "-c", "http.lowSpeedTime=15",
            "push", "--porcelain", "--no-follow-tags", "--recurse-submodules=no",
            &format!("--force-with-lease={reference}:"),
            "--", &self.remote, &format!("{}:{reference}", commit.0),
        ]).output().map_err(|error| io_error("push", error))?;
        let (report, summary) = push_report(&result.stdout, reference);
        let outcome = match (report, summary) {
            (PushReport::Created, _) => Ok(()),
            (_, Some(summary)) => Err(EvidenceError::Unavailable(format!("inbox git push {summary}"))),
            (_, None) => status("push", &result).and(Err(EvidenceError::Unavailable(
                "inbox git push reported no status for the inbox ref".to_owned(),
            ))),
        };
        Ok((report, outcome))
    }
}

/// Reads the `--porcelain` line for `reference`. Its documented summaries
/// are untranslated: `[rejected]` means Git never sent the update and
/// `[remote rejected]` that the remote refused it; `[remote failure]` and
/// a missing line leave the outcome unknown.
fn push_report(stdout: &[u8], reference: &str) -> (PushReport, Option<String>) {
    let text = String::from_utf8_lossy(stdout);
    for line in text.lines() {
        let mut fields = line.trim_end_matches('\r').splitn(3, '\t');
        let (Some(flag), Some(spec), Some(summary)) = (fields.next(), fields.next(), fields.next()) else { continue };
        if spec.rsplit_once(':').is_none_or(|(_, destination)| destination != reference) {
            continue;
        }
        let report = match flag {
            "*" | "=" => PushReport::Created,
            "!" if summary.starts_with("[rejected]") || summary.starts_with("[remote rejected]") => PushReport::Rejected,
            _ => PushReport::Unknown,
        };
        return (report, Some(summary.to_owned()));
    }
    (PushReport::Unknown, None)
}

/// Local transport state saved in a bundle. `ATTEMPT` is written before a
/// push and removed only when that push's report proves it created nothing;
/// `CREATED` once the ref was seen at the submission's commit. Each holds the
/// ref, so a changed submission is detected.
const ATTEMPT: &str = "inbox-create-attempt";
const CREATED: &str = "inbox-created";

/// What this bundle's earlier submissions establish about its ref.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Prior {
    Never,
    /// A push started and its outcome is unknown.
    Uncertain,
    /// The ref existed at this submission's commit.
    Created,
}

/// Submit validated proof saved in the pending store. An absent ref that an
/// earlier submission of this bundle created, or may have created, stays
/// indeterminate until a durable lifetime acknowledgment can establish its
/// disposition; a push the remote rejected leaves no such state. The bundle
/// is never removed here, so an error leaves it for a retry, which prepares
/// the same bytes and therefore the same ref and commit.
pub async fn submit_saved(
    repo: &Path, remote: &str, bundle: &crate::pending::PendingBundle,
) -> Result<SubmitReceipt, EvidenceError> {
    submit_saved_with_recovery(repo, remote, bundle, None).await
}

pub struct InboxRecovery<'a> {
    pub context: &'a crate::RepositoryContext,
    pub forge: &'a dyn crate::provenance::InboxForge,
    pub store: &'a dyn crate::ObjectStore,
}

/// As `submit_saved`, with optional durable reads for a known closed ref. A
/// closed ref whose ingestion the durable store records is
/// [`SubmissionState::Stored`].
pub async fn submit_saved_with_recovery(
    repo: &Path, remote: &str, bundle: &crate::pending::PendingBundle, recovery: Option<InboxRecovery<'_>>,
) -> Result<SubmitReceipt, EvidenceError> {
    let git = crate::git_inputs::GixObjects::open(repo)?;
    let transport = GitInboxTransport::new(repo, remote)?;
    let listings = crate::recording::public_staging::load_listings(bundle)?;
    let submission = crate::inbox::prepare_with_listings(&git, bundle, &listings).await?;
    let reference = submission.reference();
    let prior = if read_state(&bundle.path().join(CREATED), reference)? {
        Prior::Created
    } else if read_state(&bundle.path().join(ATTEMPT), reference)? {
        Prior::Uncertain
    } else {
        Prior::Never
    };
    let mut allow_recreate = false;
    if prior != Prior::Never && let Some(recovery) = recovery
        && transport.tip(reference).await?.is_none()
    {
        use crate::provenance::{ClosedDisposition, closed_disposition};
        match closed_disposition(recovery.store, recovery.context, recovery.forge, reference).await {
            Ok(ClosedDisposition::Ingested(commit)) => {
                return Ok(SubmitReceipt { reference: reference.to_owned(), commit, state: SubmissionState::Stored });
            }
            Ok(ClosedDisposition::Refused) => allow_recreate = true,
            Err(error) if prior == Prior::Uncertain => {
                return Err(EvidenceError::Unavailable(format!("{}; {error}", uncertain(reference))));
            }
            Err(error) => return Err(error),
        }
    }
    let once = Once { transport, directory: bundle.path().to_path_buf(), prior, allow_recreate };
    let commit = crate::inbox::submit(&once, &git, &submission).await?;
    write_state(&bundle.path().join(CREATED), reference)?;
    Ok(SubmitReceipt { reference: reference.to_owned(), commit, state: SubmissionState::Submitted })
}

fn uncertain(reference: &str) -> String {
    format!(
        "an earlier push of {reference} ended without a status from the remote, so it may have created the ref \
         and the ref may have been ingested and deleted since; this absent previously submitted ref needs its \
         durable lifetime acknowledgment"
    )
}

/// Whether the state file at `path` exists; it must name `reference`.
fn read_state(path: &Path, reference: &str) -> Result<bool, EvidenceError> {
    match std::fs::read_to_string(path) {
        Ok(previous) if previous != reference => {
            Err(EvidenceError::Integrity("saved inbox proof changed after its first create attempt".to_owned()))
        }
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(io_error("read local submission state", error)),
    }
}

/// Records `reference` at `path`, keeping an existing identical record.
fn write_state(path: &Path, reference: &str) -> Result<(), EvidenceError> {
    if read_state(path, reference)? {
        return Ok(());
    }
    use std::io::Write as _;
    let unavailable = |error| io_error("write local submission state", error);
    let mut staged = tempfile::NamedTempFile::new_in(path.parent().unwrap_or(path)).map_err(unavailable)?;
    staged.write_all(reference.as_bytes()).and_then(|()| staged.as_file().sync_all()).map_err(unavailable)?;
    match staged.persist_noclobber(path) {
        Ok(_) => Ok(()),
        // A concurrent submission recorded it first; it must agree.
        Err(error) if error.error.kind() == std::io::ErrorKind::AlreadyExists => read_state(path, reference).map(|_| ()),
        Err(error) => Err(unavailable(error.error)),
    }
}

struct Once {
    transport: GitInboxTransport,
    directory: PathBuf,
    prior: Prior,
    allow_recreate: bool,
}

#[async_trait]
impl InboxTransport for Once {
    async fn tip(&self, reference: &str) -> Result<Option<ObjectId>, EvidenceError> {
        self.transport.tip(reference).await
    }

    async fn create(&self, reference: &str, commit: &ObjectId) -> Result<(), EvidenceError> {
        use std::io::Write as _;
        let attempt = self.directory.join(ATTEMPT);
        let refuse = |prior| match prior {
            Prior::Created => EvidenceError::Unavailable(format!(
                "{reference} was created by an earlier submission and is now absent; this absent previously \
                 submitted ref needs its durable lifetime acknowledgment"
            )),
            _ => EvidenceError::Unavailable(uncertain(reference)),
        };
        if self.prior != Prior::Never && !self.allow_recreate {
            return Err(refuse(self.prior));
        }
        // `create_new` claims the attempt, so a concurrent submission of the
        // same bundle cannot push behind this one's back.
        let claimed = match std::fs::OpenOptions::new().write(true).create_new(true).open(&attempt) {
            Ok(mut marker) => {
                marker.write_all(reference.as_bytes()).and_then(|()| marker.sync_all())
                    .map_err(|error| io_error("write local attempt marker", error))?;
                true
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && self.allow_recreate => false,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Err(refuse(Prior::Uncertain)),
            Err(error) => return Err(io_error("create local attempt marker", error)),
        };
        let (report, outcome) = self.transport.push_create(reference, commit)?;
        match report {
            PushReport::Created => write_state(&self.directory.join(CREATED), reference)?,
            // Only this push's own claim is withdrawn: a marker that predates
            // it still records an earlier, possibly successful, push.
            PushReport::Rejected if claimed => {
                std::fs::remove_file(&attempt).map_err(|error| io_error("remove local attempt marker", error))?;
            }
            PushReport::Rejected | PushReport::Unknown => {}
        }
        outcome
    }
}
