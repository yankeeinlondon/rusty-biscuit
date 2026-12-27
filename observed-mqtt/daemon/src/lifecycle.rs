//! `mqttd run`: starting, collecting, and stopping.
//!
//! The order matters. Nothing is created until the configuration is known to
//! be good, and no broker is contacted until this process owns both the
//! endpoint and the archive.

use std::io;
use std::time::{Duration, Instant};

use observed_mqtt::engine::{Engine, Handle};
use observed_mqtt::ipc::Endpoint;
use observed_mqtt::model::ConnectionState;
use observed_mqtt::wire::{ConnectionsQuery, StatusQuery};
use observed_mqtt::{Config, Error, ErrorCode};
use tokio::sync::watch;
use tokio::time::MissedTickBehavior;
use tracing::{error, info};

use crate::Outcome;
use observed_mqtt_daemon::server::{Limits, serve};

const REPORT_INTERVAL: Duration = Duration::from_secs(60);

/// Collect until asked to stop. `false` means that the stop was not clean.
pub async fn run(config: Config, stop_timeout: Duration) -> Outcome {
    // First, so that a request to stop during a slow start is not lost.
    let mut stop_requested = StopRequest::listen().map_err(|_| {
        Error::new(ErrorCode::DaemonUnavailable, "cannot receive stop signals on this system")
    })?;
    config.prepare_directories()?;
    let claim = Endpoint::new(&config.runtime_dir)?.claim()?;
    let listener = claim.listen()?;
    let profiles = config.profiles.len();
    let mut engine = Engine::start(config).await?;
    let handle = engine.handle();

    let (stopping, stopped) = watch::channel(false);
    let mut server = tokio::spawn(serve(listener, handle.clone(), Limits::default(), stopped));
    info!(profiles, version = env!("CARGO_PKG_VERSION"), "collecting");
    let mut healthy = true;
    let mut fail = |part: &str| {
        error!("the {part} failed; stopping");
        healthy = false;
    };
    tokio::select! {
        reason = stop_requested.wait() => info!(reason, "stopping"),
        () = engine.failed() => fail("collector"),
        _ = &mut server => fail("listener"),
        () = report(&handle) => {}
    }

    // Refuse new clients first. Those already being served get their answer,
    // or are told that collection has stopped.
    stopping.send_replace(true);
    let result = engine.shutdown(Instant::now() + stop_timeout).await;
    if !server.is_finished() {
        let _ = server.await;
    }
    let activity = handle.activity();
    let report = result?;
    info!(
        clean = report.clean,
        unsaved = report.unsaved,
        stored = activity.stored,
        oversize = activity.oversize,
        "stopped"
    );
    drop(claim);
    Ok(healthy && report.clean)
}

/// Log a summary now and then. Counts and codes only.
async fn report(handle: &Handle) {
    let mut ticks = tokio::time::interval(REPORT_INTERVAL);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    ticks.tick().await;
    loop {
        ticks.tick().await;
        let connections = handle.connections(&ConnectionsQuery { limit: None, cursor: None }).await;
        let status = handle.status(&StatusQuery { request_id: None }).await;
        let (Ok(connections), Ok(status)) = (connections, status) else { continue };
        let (connections, status) = (connections.data.items, status.data);
        let ready = connections.iter().filter(|found| found.state == ConnectionState::Ready).count();
        let activity = handle.activity();
        info!(
            ready = status.ready,
            profiles_ready = ready,
            queued_messages = status.queue.messages,
            queued_bytes = status.queue.bytes,
            stored = activity.stored,
            oversize = activity.oversize,
            commit_ms = activity.commit_time.as_millis() as u64,
            open_gaps = status.active_gaps,
            "summary"
        );
    }
}

/// The ways an operating system asks a program to stop.
#[cfg(unix)]
struct StopRequest {
    terminate: tokio::signal::unix::Signal,
    interrupt: tokio::signal::unix::Signal,
}

#[cfg(unix)]
impl StopRequest {
    fn listen() -> io::Result<Self> {
        use tokio::signal::unix::{SignalKind, signal};
        Ok(Self {
            terminate: signal(SignalKind::terminate())?,
            interrupt: signal(SignalKind::interrupt())?,
        })
    }

    async fn wait(&mut self) -> &'static str {
        tokio::select! {
            _ = self.terminate.recv() => "SIGTERM",
            _ = self.interrupt.recv() => "SIGINT",
        }
    }
}

/// Windows ends the process a few seconds after a close, logoff, or shutdown
/// event, whatever the stop timeout says.
#[cfg(windows)]
struct StopRequest {
    ctrl_c: tokio::signal::windows::CtrlC,
    ctrl_break: tokio::signal::windows::CtrlBreak,
    close: tokio::signal::windows::CtrlClose,
    logoff: tokio::signal::windows::CtrlLogoff,
    shutdown: tokio::signal::windows::CtrlShutdown,
}

#[cfg(windows)]
impl StopRequest {
    fn listen() -> io::Result<Self> {
        use tokio::signal::windows;
        Ok(Self {
            ctrl_c: windows::ctrl_c()?,
            ctrl_break: windows::ctrl_break()?,
            close: windows::ctrl_close()?,
            logoff: windows::ctrl_logoff()?,
            shutdown: windows::ctrl_shutdown()?,
        })
    }

    async fn wait(&mut self) -> &'static str {
        tokio::select! {
            _ = self.ctrl_c.recv() => "Ctrl-C",
            _ = self.ctrl_break.recv() => "Ctrl-Break",
            _ = self.close.recv() => "console closed",
            _ = self.logoff.recv() => "logoff",
            _ = self.shutdown.recv() => "system shutdown",
        }
    }
}
