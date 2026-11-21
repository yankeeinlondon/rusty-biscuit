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
            "push", "--no-follow-tags", "--recurse-submodules=no",
            &format!("--force-with-lease={reference}:"),
            "--", &self.remote, &format!("{}:{reference}", commit.0),
        ]).output().map_err(|error| io_error("push", error))?;
        status("push", &result)
    }
}

/// Submit validated proof saved in the pending store. The local attempt
/// marker keeps an absent, previously used ref indeterminate until a
/// durable lifetime acknowledgment can establish its disposition. The
/// bundle is never removed here, so an error leaves it for a retry, which
/// prepares the same bytes and therefore the same ref and commit.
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
    let marker = bundle.path().join("inbox-create-attempt");
    let attempted = match std::fs::read_to_string(&marker) {
        Ok(previous) if previous != submission.reference() => {
            return Err(EvidenceError::Integrity("saved inbox proof changed after its first create attempt".to_owned()));
        }
        Ok(_) => true,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => false,
        Err(error) => return Err(io_error("read local attempt marker", error)),
    };
    let mut allow_recreate = false;
    if attempted && let Some(recovery) = recovery
        && transport.tip(submission.reference()).await?.is_none()
    {
        use crate::provenance::{ClosedDisposition, closed_disposition};
        match closed_disposition(recovery.store, recovery.context, recovery.forge, submission.reference()).await? {
            ClosedDisposition::Ingested(commit) => {
                return Ok(SubmitReceipt { reference: submission.reference().to_owned(), commit, state: SubmissionState::Stored });
            }
            ClosedDisposition::Refused => allow_recreate = true,
        }
    }
    let transport = Once { transport, marker, allow_recreate };
    let commit = crate::inbox::submit(&transport, &git, &submission).await?;
    Ok(SubmitReceipt { reference: submission.reference().to_owned(), commit, state: SubmissionState::Submitted })
}

struct Once {
    transport: GitInboxTransport,
    marker: PathBuf,
    allow_recreate: bool,
}

#[async_trait]
impl InboxTransport for Once {
    async fn tip(&self, reference: &str) -> Result<Option<ObjectId>, EvidenceError> {
        self.transport.tip(reference).await
    }

    async fn create(&self, reference: &str, commit: &ObjectId) -> Result<(), EvidenceError> {
        use std::io::Write as _;
        let mut marker = match std::fs::OpenOptions::new().write(true).create_new(true).open(&self.marker) {
            Ok(marker) => marker,
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists && self.allow_recreate => {
                return self.transport.create(reference, commit).await;
            }
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                return Err(EvidenceError::Unavailable("an absent previously submitted ref needs its durable lifetime acknowledgment".to_owned()));
            }
            Err(error) => return Err(io_error("create local attempt marker", error)),
        };
        marker.write_all(reference.as_bytes()).and_then(|()| marker.sync_all())
            .map_err(|error| io_error("write local attempt marker", error))?;
        self.transport.create(reference, commit).await
    }
}
