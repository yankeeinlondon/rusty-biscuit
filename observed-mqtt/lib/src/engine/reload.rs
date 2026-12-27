//! Putting another configuration into effect while collecting.
//!
//! ```text
//! read and check everything → retire sessions → one transaction in the archive → new sessions
//! ```
//!
//! One change runs at a time. It is planned completely, with every credential
//! read, before the first session is touched. Sessions whose settings and
//! credentials stay the same are left alone. After a session has begun to end
//! there is no way back: a failure then stops the engine, and a new start reads
//! the file again.

use std::path::PathBuf;
use std::sync::Arc;

use futures_util::future::join_all;
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;
use tracing::{info, warn};

use super::control::Command;
use super::ingest::Op;
use super::{Alarm, Phase, ProfileState, Shared, unavailable};
use crate::broker::Target;
use crate::config::{Config, Limits, Storage};
use crate::config_edit::{Change, EditSnapshot, LockedConfig};
use crate::error::{ConfigError, ConfigMismatch, Error, ErrorCode, Violation};
use crate::model::{Application, ConfigBinding, ReloadResult, RestartSetting};
use crate::profile::ProfileId;
use crate::locations::DefaultDirs;
use crate::store::{Transition, unknown_profile};
use crate::time::Timestamp;

/// Where the configuration is, and what of it only a restart can change.
pub(super) struct Origin {
    path: PathBuf,
    defaults: DefaultDirs,
    pub binding: ConfigBinding,
    data_dir: PathBuf,
    runtime_dir: PathBuf,
    storage: Storage,
    limits: Limits,
}

/// The contents of the file that is in effect. `None` when it was another one
/// than what the engine was started with.
pub(super) type Baseline = Option<Vec<u8>>;

impl Origin {
    pub fn of(config: &Config) -> Result<(Self, Baseline), Error> {
        let snapshot = EditSnapshot::read_with(config.path(), config.defaults())?;
        let is_current = snapshot.config() == Some(config);
        let baseline = snapshot.bytes().filter(|_| is_current).map(<[u8]>::to_vec);
        let origin = Self {
            path: config.path().to_path_buf(),
            defaults: config.defaults().clone(),
            binding: snapshot.binding(),
            data_dir: config.data_dir.clone(),
            runtime_dir: config.runtime_dir.clone(),
            storage: config.storage,
            limits: config.limits,
        };
        Ok((origin, baseline))
    }

    fn lock(&self) -> Result<LockedConfig, Error> {
        LockedConfig::read_with(&self.path, &self.defaults)
    }

    fn differences(&self, config: &Config) -> Vec<RestartSetting> {
        let mut found: Vec<_> = [
            (self.data_dir != config.data_dir, RestartSetting::DataDir),
            (self.runtime_dir != config.runtime_dir, RestartSetting::RuntimeDir),
            (self.storage != config.storage, RestartSetting::Storage),
            (self.limits != config.limits, RestartSetting::Limits),
        ]
        .into_iter()
        .filter_map(|(differs, setting)| differs.then_some(setting))
        .collect();
        found.sort();
        found
    }
}

/// Read the credentials of every profile, also of the disabled ones.
pub(super) fn prepare(config: &Config) -> Result<Vec<Target>, ConfigError> {
    let targets = config.profiles.iter().cloned().map(Target::prepare).enumerate();
    targets
        .map(|(index, target)| {
            target.map_err(|(field, violation)| config.refuse_file(index, field, violation))
        })
        .collect()
}

/// One reading of the file and of every credential it names.
struct Snapshot {
    bytes: Vec<u8>,
    config: Config,
    targets: Vec<Target>,
}

impl Snapshot {
    fn take(locked: &LockedConfig, expected: &ConfigBinding) -> Result<Self, Error> {
        let snapshot = locked.snapshot();
        if snapshot.binding() != *expected {
            return Err(Error::config_mismatch(ConfigMismatch::PathMoved));
        }
        let (Some(config), Some(bytes)) = (snapshot.config(), snapshot.bytes()) else {
            let missing = Violation::NotFound;
            return Err(ConfigError::new(snapshot.target(), None, None, missing).into());
        };
        let targets = prepare(config)?;
        Ok(Self { bytes: bytes.to_vec(), config: config.clone(), targets })
    }
}

/// Why a configuration was not put into effect.
pub(super) enum Failed {
    /// The previous settings are still in use.
    Refused(Error),
    /// The engine cannot go on, so what is in effect is open.
    Broken(Error),
}

impl<E: Into<Error>> From<E> for Failed {
    fn from(error: E) -> Self {
        Failed::Refused(error.into())
    }
}

/// Read the file again and apply all of it, or nothing.
pub(super) async fn reload(
    shared: &Arc<Shared>,
    ops: &mpsc::UnboundedSender<Op>,
) -> Result<ReloadResult, Failed> {
    let mut baseline = shared.baseline.lock().await;
    let reading = Arc::clone(shared);
    let read = tokio::task::spawn_blocking(move || {
        let origin = &reading.origin;
        Snapshot::take(&origin.lock()?, &origin.binding)
    });
    let snapshot = read.await.map_err(|_| unavailable())??;
    let mut result = compare(&shared.profiles(), &snapshot.targets);
    result.restart = shared.origin.differences(&snapshot.config);
    if !result.restart.is_empty() {
        result.application = Application::RestartRequired;
        return Ok(result);
    }
    if !(result.added.is_empty() && result.changed.is_empty() && result.removed.is_empty()) {
        Plan::new(shared, snapshot.targets).carry_out(shared, ops).await?;
    }
    *baseline = Some(snapshot.bytes);
    Ok(result)
}

/// Enable or disable one profile, in the file and in effect. Does nothing else:
/// other edits that are not in effect yet make it fail.
pub(super) async fn set_enabled(
    shared: &Arc<Shared>,
    ops: &mpsc::UnboundedSender<Op>,
    profile: &ProfileId,
    enabled: bool,
) -> Result<(), Failed> {
    let mut baseline = shared.baseline.lock().await;
    let (editing, id, current) = (Arc::clone(shared), profile.clone(), baseline.clone());
    let edit = tokio::task::spawn_blocking(move || edit(&editing, &id, enabled, &current));
    match edit.await.map_err(|_| unavailable())?? {
        Some(snapshot) => {
            Plan::new(shared, snapshot.targets).carry_out(shared, ops).await?;
            *baseline = Some(snapshot.bytes);
        }
        None if enabled => {
            let state = shared.profile(profile)?;
            // It has ended only if the engine is stopping.
            state.commands.send(Command::Retry).await.map_err(|_| unavailable())?;
        }
        None => {}
    }
    Ok(())
}

/// Save the change under the lock that also covered the comparison. `None` when
/// the file says so already.
fn edit(
    shared: &Shared,
    profile: &ProfileId,
    enabled: bool,
    baseline: &Baseline,
) -> Result<Option<Snapshot>, Error> {
    let mut locked = shared.origin.lock()?;
    let mut snapshot = Snapshot::take(&locked, &shared.origin.binding)?;
    let in_use = shared.profiles();
    let same_credentials = snapshot.targets.iter().all(|target| {
        let state = in_use.iter().find(|state| state.id() == &target.profile.id);
        state.is_some_and(|state| state.target.has_credentials_of(target))
    });
    if baseline.as_ref() != Some(&snapshot.bytes) || !same_credentials {
        let message = "the configuration has changes that are not in use yet; run `mqttd reload` first";
        return Err(Error::new(ErrorCode::ConfigStaleEdit, message));
    }
    let target = snapshot.targets.iter_mut().find(|target| target.profile.id == *profile);
    let target = target.ok_or_else(|| unknown_profile(profile))?;
    if target.profile.enabled == enabled {
        return Ok(None);
    }
    let saved = locked.commit(&[Change::SetEnabled(profile.clone(), enabled)])?;
    if !saved.durable {
        warn!(%profile, "the operating system did not confirm that the configuration is on disk");
    }
    target.profile.enabled = enabled;
    snapshot.bytes = locked.snapshot().bytes().unwrap_or_default().to_vec();
    snapshot.config = saved.config;
    Ok(Some(snapshot))
}

fn compare(current: &[Arc<ProfileState>], wanted: &[Target]) -> ReloadResult {
    let mut result = ReloadResult {
        application: Application::Applied,
        added: Vec::new(),
        changed: Vec::new(),
        removed: Vec::new(),
        unchanged: Vec::new(),
        restart: Vec::new(),
    };
    for target in wanted {
        let id = &target.profile.id;
        let list = match current.iter().find(|state| state.id() == id) {
            None => &mut result.added,
            Some(state) if state.target.is_equivalent(target) => &mut result.unchanged,
            Some(_) => &mut result.changed,
        };
        list.push(id.clone());
    }
    let is_wanted = |id: &ProfileId| wanted.iter().any(|target| target.profile.id == *id);
    let removed = current.iter().map(|state| state.id()).filter(|id| !is_wanted(id));
    result.removed = removed.cloned().collect();
    for list in [&mut result.added, &mut result.changed, &mut result.removed, &mut result.unchanged] {
        list.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    }
    result
}

/// The way from the sessions in use to others.
struct Plan {
    /// Every configured profile afterwards, in the order of the file.
    registry: Vec<Arc<ProfileState>>,
    retiring: Vec<Arc<ProfileState>>,
    starting: Vec<(Arc<ProfileState>, mpsc::Receiver<Command>)>,
    /// Which profiles begin or end to be collected.
    collects: Vec<(ProfileId, bool)>,
}

impl Plan {
    fn new(shared: &Shared, targets: Vec<Target>) -> Self {
        let mut current = shared.profiles();
        let mut plan =
            Self { registry: Vec::new(), retiring: Vec::new(), starting: Vec::new(), collects: Vec::new() };
        for target in targets {
            let id = target.profile.id.clone();
            let known = current.iter().position(|state| *state.id() == id);
            let known = known.map(|index| current.remove(index));
            if let Some(state) = known.as_ref().filter(|state| state.target.is_equivalent(&target)) {
                plan.registry.push(Arc::clone(state));
                continue;
            }
            let was_enabled = known.as_ref().map(|state| state.is_enabled());
            let enabled = target.profile.enabled;
            plan.retiring.extend(known.filter(|state| state.is_enabled()));
            // A disabled profile that stays disabled changes nothing in the
            // archive.
            if enabled || was_enabled != Some(false) {
                plan.collects.push((id, enabled));
            }
            let (state, inbox) = ProfileState::new(target, &shared.queue);
            plan.registry.push(Arc::clone(&state));
            plan.starting.extend(inbox.map(|inbox| (state, inbox)));
        }
        for removed in current.into_iter().filter(|state| state.is_enabled()) {
            plan.collects.push((removed.id().clone(), false));
            plan.retiring.push(removed);
        }
        plan
    }

    async fn carry_out(
        self,
        shared: &Arc<Shared>,
        ops: &mpsc::UnboundedSender<Op>,
    ) -> Result<(), Failed> {
        let alarm = Alarm::arm(shared);
        let retiring = join_all(self.retiring.iter().map(|state| retire(shared, state)));
        let ended = timeout(shared.tuning.retire_timeout, retiring).await.map_err(|_| {
            let slow = || Error::new(ErrorCode::StorageBusy, "a session did not finish in time");
            Failed::Broken(shared.fault().unwrap_or_else(slow))
        })?;

        let now = (shared.clock)();
        let changes = self.collects.into_iter().map(|(profile, collects)| {
            let retired = self.retiring.iter().position(|state| *state.id() == profile);
            Transition { at: retired.map_or(now, |index| ended[index]), profile, collects }
        });
        let changes: Vec<Transition> = changes.collect();
        if !changes.is_empty() {
            let (reply, recorded) = oneshot::channel();
            let _ = ops.send(Op::Transition { changes, reply });
            let recorded = recorded.await.unwrap_or_else(|_| Err(unavailable()));
            recorded.map_err(Failed::Broken)?;
        }

        shared.publish_registry(self.registry);
        for (state, inbox) in self.starting {
            shared.start_session(state, inbox, ops.clone());
        }
        alarm.disarm();
        info!("the configuration was applied");
        Ok(())
    }
}

/// End a session after it finished what it accepted. Returns when it stopped
/// collecting.
async fn retire(shared: &Shared, state: &ProfileState) -> Timestamp {
    let Some(lane) = state.lane else { return (shared.clock)() };
    let at = shared.queue.close_lane(lane);
    // This also ends the watches.
    state.phase.send_replace(Phase::Retiring);
    let _ = state.publishing.subscribe().wait_for(|count| *count == 0).await;
    // Stored, and the acknowledgements handed to the connection.
    shared.queue.remove_lane(lane).await;
    state.phase.send_replace(Phase::Retired);
    // The supervisor drops its end last, after everything it had to report.
    state.commands.closed().await;
    at
}
