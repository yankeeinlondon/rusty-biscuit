//! Saving a change of the configuration, and having the running daemon use it.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use biscuit_file::{PathIdentity, canonicalize_simplified};
use observed_mqtt::config_edit::{Change, EditSnapshot};
use observed_mqtt::ipc::Endpoint;
use observed_mqtt::model::{Application, ConfigBinding, ReloadResult, SetupApplication, SetupResult};
use observed_mqtt::profile::ProfileId;
use observed_mqtt::wire::{ConfigIdentityQuery, Envelope, RequestFrame, RequestOrigin};
use observed_mqtt::{Client, ConfigMismatch, Error, ErrorCode, ErrorDetail, locations};
use uuid::Uuid;

/// The configuration to change and the daemon that uses it.
pub struct Site {
    pub path: PathBuf,
    pub client: Client,
    /// The ID of the one request that this command may send.
    id: Uuid,
    /// What is saved already, for when the user interrupts the rest.
    pub saved: RefCell<Option<(SetupResult, Option<Uuid>)>>,
}

/// The daemon at the configuration's runtime directory.
#[derive(Debug, Clone)]
pub enum Local {
    Running(ConfigBinding),
    Stopped,
}

impl Local {
    pub fn application(&self) -> SetupApplication {
        match self {
            Self::Running(_) => SetupApplication::Applied,
            Self::Stopped => SetupApplication::Stopped,
        }
    }
}

impl Site {
    /// `named` are the runtime directories that the user named, each of which
    /// must be the one in the configuration.
    pub fn new(path: PathBuf, snapshot: &EditSnapshot, named: &[PathBuf], id: Uuid) -> Result<Self, Error> {
        let runtime_dir = snapshot.config().map(|config| config.runtime_dir.clone());
        let runtime_dir = runtime_dir.or_else(locations::runtime_dir).ok_or_else(|| {
            Error::new(ErrorCode::ConfigInvalid, "this system names no home directory; set runtime_dir in the configuration")
        })?;
        if named.iter().any(|named| !is_same_directory(named, &runtime_dir)) {
            return Err(Error::config_mismatch(ConfigMismatch::RuntimeDir));
        }
        let client = Client::new(Endpoint::new(&runtime_dir)?);
        Ok(Self { path, client, id, saved: RefCell::default() })
    }

    /// Find out whether a daemon runs, and that it uses this configuration.
    ///
    /// ## Errors
    ///
    /// Any answer that is neither a yes nor a certain no.
    pub async fn local(&self, snapshot: &EditSnapshot) -> Result<Local, Error> {
        match self.client.config_identity(&ConfigIdentityQuery {}).await {
            Ok(answer) if answer.data.binding == snapshot.binding() => Ok(Local::Running(answer.data.binding)),
            Ok(_) => Err(Error::config_mismatch(ConfigMismatch::OtherFile)),
            Err(error) if matches!(error.detail(), Some(ErrorDetail::NotRunning { .. })) => Ok(Local::Stopped),
            Err(error) => Err(error),
        }
    }

    /// Save `changes`, which concern `affected`, and put them into effect.
    ///
    /// ## Errors
    ///
    /// With [`ErrorDetail::Setup`] the changes are saved, and otherwise nothing
    /// is.
    pub async fn save(
        &self,
        snapshot: EditSnapshot,
        changes: &[Change],
        mut affected: Vec<ProfileId>,
    ) -> Result<SetupResult, Error> {
        affected.sort();
        // It may have started or stopped while the user answered questions.
        let mut local = self.local(&snapshot).await?;
        let binding = snapshot.binding();
        let saved = snapshot.commit(changes)?;
        if !saved.file_changed {
            let application = local.application();
            return Ok(SetupResult { affected: Vec::new(), file_changed: false, application });
        }
        let result = |application| SetupResult { affected: affected.clone(), file_changed: true, application };
        if matches!(local, Local::Stopped) {
            *self.saved.borrow_mut() = Some((result(SetupApplication::Stopped), None));
            // One that has just started may have read the old file.
            let running = self.client.config_identity(&ConfigIdentityQuery {}).await;
            match running {
                Err(error) if matches!(error.detail(), Some(ErrorDetail::NotRunning { .. })) => {}
                _ => local = Local::Running(binding),
            }
        }
        if let Local::Running(binding) = local {
            *self.saved.borrow_mut() = Some((result(SetupApplication::Failed), Some(self.id)));
            self.reload(binding, &result).await?;
            *self.saved.borrow_mut() = Some((result(SetupApplication::Applied), Some(self.id)));
            // A leftover file is as private as the one in use.
            let _ = saved.obsolete.discard();
            return Ok(result(SetupApplication::Applied));
        }
        let _ = saved.obsolete.discard();
        Ok(result(SetupApplication::Stopped))
    }

    async fn reload(
        &self,
        binding: ConfigBinding,
        result: &impl Fn(SetupApplication) -> SetupResult,
    ) -> Result<(), Error> {
        let frame = RequestFrame::reload(binding).from_origin(RequestOrigin::Cli);
        let frame = RequestFrame { request_id: self.id, ..frame };
        let reply: Envelope<ReloadResult> = self.client.request(&frame).await;
        match reply.outcome {
            Ok(ReloadResult { application: Application::Applied, .. }) => Ok(()),
            Ok(ReloadResult { restart, .. }) => {
                let names: Vec<String> = restart.iter().map(ToString::to_string).collect();
                let message = format!(
                    "saved, but not in effect: the configuration also changes {}, which takes a restart of mqttd",
                    names.join(", ")
                );
                let detail = ErrorDetail::Setup {
                    result: result(SetupApplication::RestartRequired),
                    request_id: Some(self.id),
                    cause: None,
                    restart,
                };
                Err(Error::new(ErrorCode::DaemonRestartRequired, message).with_detail(detail))
            }
            Err(error) => Err(unapplied(result(SetupApplication::Failed), Some(self.id), &error)),
        }
    }

    /// The failure to report when the user interrupts.
    pub fn interruption(&self) -> Error {
        let interrupted = Error::new(ErrorCode::RequestCanceled, "interrupted");
        match self.saved.take() {
            Some((result, request_id)) => unapplied(result, request_id, &interrupted),
            None => Error::new(ErrorCode::RequestCanceled, "interrupted; nothing was saved"),
        }
    }
}

/// A saved change that is not known to be in effect because of `error`.
pub fn unapplied(result: SetupResult, request_id: Option<Uuid>, error: &Error) -> Error {
    let message = format!("saved, but perhaps not in effect: {}", error.message());
    let detail = ErrorDetail::Setup { result, request_id, cause: Some(error.code()), restart: Vec::new() };
    Error::new(ErrorCode::SetupApplyFailed, message).with_detail(detail)
}

fn is_same_directory(named: &Path, configured: &Path) -> bool {
    let named = std::path::absolute(named).unwrap_or_else(|_| named.to_path_buf());
    PathIdentity::new(&named) == PathIdentity::new(configured)
        || matches!(
            (canonicalize_simplified(&named), canonicalize_simplified(configured)),
            (Ok(named), Ok(configured)) if named == configured
        )
}
