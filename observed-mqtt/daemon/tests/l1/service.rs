//! `mqttd service` with a service manager that exists only in the test, but
//! starts the real program.

use std::cell::{Cell, RefCell};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use biscuit_test_harness::bin_exe;
use observed_mqtt::error::{ErrorDetail, ServiceProblem};
use observed_mqtt::ipc::Endpoint;
use observed_mqtt::service::{ServiceAction, ServiceReport, ServiceState};
use observed_mqtt::wire::ConfigIdentityQuery;
use observed_mqtt::{Client, Error, ErrorCode};
use observed_mqtt_daemon::service::{Definition, Found, Manager, Patience, Services};
use tempfile::TempDir;

use crate::private_temp::private_temp;
use crate::process::{Daemon, PATIENCE, mqttd};

const CHANGES: [ServiceAction; 4] =
    [ServiceAction::Install, ServiceAction::Uninstall, ServiceAction::Start, ServiceAction::Stop];

/// How the manager misbehaves.
#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Normal,
    Unavailable,
    Foreign,
    /// Registers nothing more.
    Full,
    /// Starts nothing, without saying so.
    Idle,
    /// Does not stop anything.
    Stuck,
}

struct Simulated {
    log: PathBuf,
    mode: Cell<Mode>,
    definition: RefCell<Option<Definition>>,
    daemon: RefCell<Option<Daemon>>,
    /// What it was told to do, without repeated stops.
    calls: RefCell<Vec<&'static str>>,
}

impl Simulated {
    fn note(&self, call: &'static str) {
        let mut calls = self.calls.borrow_mut();
        if calls.last() != Some(&call) {
            calls.push(call);
        }
    }

    fn is_running(&self) -> bool {
        self.daemon.borrow_mut().as_mut().is_some_and(Daemon::is_running)
    }
}

/// `definition` as a process, started as this system would.
fn command_of(definition: &Definition) -> Command {
    let mut command = Command::new(&definition.program);
    #[cfg(not(windows))]
    command.args(definition.arguments("info"));
    // Windows hands the program one string.
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        let task = observed_mqtt_daemon::service::task::render(definition, "S-1-5-21-1-2-3-1001").unwrap();
        let task = roxmltree::Document::parse(&task).unwrap();
        let arguments = task.descendants().find(|node| node.tag_name().name() == "Arguments");
        command.raw_arg(arguments.unwrap().text().unwrap());
    }
    command.env_remove("MQTT_RUNTIME_DIR").stdin(Stdio::null());
    command
}

impl Manager for Simulated {
    async fn find(&self) -> Result<Found, Error> {
        let running = self.is_running();
        Ok(match (self.mode.get(), &*self.definition.borrow()) {
            (Mode::Unavailable, _) => Found::Unavailable,
            (Mode::Foreign, _) => Found::Foreign,
            (_, None) => Found::Absent,
            (_, Some(definition)) => Found::Installed { definition: definition.clone(), running },
        })
    }

    async fn register(&self, definition: &Definition) -> Result<(), Error> {
        self.note("register");
        if self.mode.get() == Mode::Full {
            return Err(Error::service(ServiceProblem::Refused));
        }
        *self.definition.borrow_mut() = Some(definition.clone());
        Ok(())
    }

    async fn start(&self) -> Result<(), Error> {
        self.note("start");
        if self.mode.get() != Mode::Idle {
            let command = command_of(self.definition.borrow().as_ref().unwrap());
            *self.daemon.borrow_mut() = Some(Daemon::spawn(command, self.log.clone()));
        }
        Ok(())
    }

    async fn stop(&self, runtime_dir: &Path) -> Result<(), Error> {
        self.note("stop");
        if self.mode.get() == Mode::Stuck {
            return Ok(());
        }
        #[cfg(windows)]
        match observed_mqtt::ipc::StopSignal::send(runtime_dir) {
            Err(error) if error.code() != ErrorCode::DaemonUnavailable => return Err(error),
            _ => {}
        }
        #[cfg(not(windows))]
        {
            let _ = runtime_dir;
            if self.is_running() {
                self.daemon.borrow().as_ref().unwrap().ask_to_stop();
            }
        }
        Ok(())
    }

    async fn remove(&self) -> Result<(), Error> {
        self.note("remove");
        *self.definition.borrow_mut() = None;
        Ok(())
    }

    fn log_advice(&self) -> String {
        "its log is in the test".into()
    }

    fn start_advice(&self) -> &str {
        "It starts with the test;"
    }
}

struct Site {
    services: Services<Simulated>,
    wanted: Definition,
    // Last, so that the daemon is gone before its directory.
    root: TempDir,
}

impl Site {
    fn new() -> Self {
        let root = private_temp();
        let path = |name: &str| root.path().join(name);
        let home = path("Zoë's 100% $HOME & co");
        fs::create_dir(&home).unwrap();
        let config = home.join("my config.toml");
        // It names no directory, so the definition has to.
        let text = "version = 1\n[storage]\nmin_free_bytes = 1048576\n\
                    [[profiles]]\nid = 'venice'\nurl = 'mqtt://127.0.0.1:1'\nprotocol = '3.1.1'\n\
                    client_id = 'rb-venice'\nsubscriptions = [{ filter = '#', qos = 1 }]\n";
        fs::write(&config, text).unwrap();
        let program = if cfg!(windows) { bin_exe!("mqttd-service") } else { bin_exe!("mqttd") };
        let manager = Simulated {
            log: path("service.log"),
            mode: Cell::new(Mode::Normal),
            definition: RefCell::default(),
            daemon: RefCell::default(),
            calls: RefCell::default(),
        };
        let patience = Patience { turn: Duration::from_millis(50), start: PATIENCE, stop: PATIENCE };
        Self {
            services: Services { manager, lock_dir: path("lock"), patience },
            wanted: Definition {
                program,
                config,
                data_dir: path("data"),
                runtime_dir: path("run"),
            },
            root,
        }
    }

    async fn act(&self, action: ServiceAction) -> Result<ServiceReport, Error> {
        self.services.act(action, Some(&self.wanted)).await
    }

    async fn state(&self, action: ServiceAction) -> ServiceState {
        self.act(action).await.unwrap().state
    }

    async fn problem(&self, action: ServiceAction) -> ServiceProblem {
        let error = self.act(action).await.unwrap_err();
        assert_eq!(error.code(), ErrorCode::ServiceFailed, "{error}");
        match error.detail() {
            Some(ErrorDetail::Service { problem }) => *problem,
            other => panic!("{other:?}"),
        }
    }

    fn be(&self, mode: Mode) {
        self.services.manager.mode.set(mode);
    }

    /// What the manager was told since the last time.
    fn calls(&self) -> Vec<&'static str> {
        self.services.manager.calls.take()
    }

    fn client(&self) -> Client {
        Client::new(Endpoint::new(&self.wanted.runtime_dir).unwrap())
    }

    /// The same configuration, started by hand.
    async fn foreground(&self) -> Daemon {
        let text = |path: &Path| path.to_str().unwrap().to_string();
        let mut command = mqttd(&["run", "--config", &text(&self.wanted.config)]);
        command.args(["--default-data-dir", &text(&self.wanted.data_dir)]);
        command.args(["--default-runtime-dir", &text(&self.wanted.runtime_dir)]);
        let mut daemon = Daemon::spawn(command, self.root.path().join("foreground.log"));
        while self.client().live().await.is_err() {
            assert!(daemon.is_running(), "{}", daemon.log());
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        daemon
    }
}

#[tokio::test]
async fn every_action_can_be_repeated() {
    let site = Site::new();
    for _ in 0..2 {
        assert_eq!(site.state(ServiceAction::Uninstall).await, ServiceState::Absent);
        assert_eq!(site.state(ServiceAction::Stop).await, ServiceState::Absent);
    }
    assert!(site.calls().is_empty());

    let report = site.act(ServiceAction::Install).await.unwrap();
    assert_eq!(report.state, ServiceState::Running);
    assert_eq!(report.config.as_ref(), Some(&site.wanted.config));
    assert_eq!(report.hint.as_deref(), Some("It starts with the test; its log is in the test."));
    // The broker does not exist, which is no reason to fail.
    let identity = site.client().config_identity(&ConfigIdentityQuery {}).await.unwrap();
    assert!(identity.data.managed);
    assert_eq!(site.state(ServiceAction::Install).await, ServiceState::Running);
    assert_eq!(site.state(ServiceAction::Start).await, ServiceState::Running);
    assert_eq!(site.calls(), ["register", "start"]);

    for _ in 0..2 {
        assert_eq!(site.state(ServiceAction::Stop).await, ServiceState::Stopped);
        assert_eq!(site.state(ServiceAction::Status).await, ServiceState::Stopped);
    }
    assert_eq!(site.calls(), ["stop"]);
    assert_eq!(site.state(ServiceAction::Start).await, ServiceState::Running);
    assert_eq!(site.state(ServiceAction::Uninstall).await, ServiceState::Absent);
    assert_eq!(site.calls(), ["start", "stop", "remove"]);
    assert!(site.wanted.config.exists());
    assert!(fs::read_dir(&site.wanted.data_dir).unwrap().count() > 0);
    #[cfg(windows)]
    assert!(site.root.path().join("service.log").exists());
}

#[tokio::test]
async fn installing_again_follows_a_moved_directory() {
    let mut site = Site::new();
    site.act(ServiceAction::Install).await.unwrap();
    site.wanted.data_dir = site.root.path().join("moved");
    site.calls();
    // The old one goes on when the new one cannot be registered.
    site.be(Mode::Full);
    assert_eq!(site.problem(ServiceAction::Install).await, ServiceProblem::Refused);
    assert_eq!(site.calls(), ["stop", "register", "start"]);
    site.be(Mode::Normal);
    assert_eq!(site.state(ServiceAction::Install).await, ServiceState::Running);
    assert_eq!(site.calls(), ["stop", "register", "start"]);
    assert!(site.wanted.data_dir.exists());
}

#[tokio::test]
async fn an_installed_service_is_not_given_to_another_configuration() {
    let mut site = Site::new();
    site.act(ServiceAction::Install).await.unwrap();
    let first = site.wanted.config.clone();
    site.wanted.config = site.root.path().join("other.toml");
    fs::copy(&first, &site.wanted.config).unwrap();
    site.calls();
    assert_eq!(site.problem(ServiceAction::Install).await, ServiceProblem::OtherConfig);
    assert!(site.calls().is_empty());
    assert_eq!(site.act(ServiceAction::Status).await.unwrap().config, Some(first));
}

#[tokio::test]
async fn a_foreign_service_is_left_alone() {
    let site = Site::new();
    site.be(Mode::Foreign);
    for action in CHANGES.into_iter().chain([ServiceAction::Status]) {
        assert_eq!(site.problem(action).await, ServiceProblem::Foreign, "{action:?}");
    }
    assert!(site.calls().is_empty());
}

#[tokio::test]
async fn without_a_manager_it_says_what_to_run() {
    let site = Site::new();
    site.be(Mode::Unavailable);
    for action in CHANGES {
        assert_eq!(site.problem(action).await, ServiceProblem::Unavailable, "{action:?}");
    }
    let error = site.act(ServiceAction::Install).await.unwrap_err();
    assert!(error.to_string().contains("mqttd run --config"), "{error}");
    let report = site.act(ServiceAction::Status).await.unwrap();
    assert_eq!(report.state, ServiceState::Unavailable);
    assert!(report.hint.unwrap().contains("mqttd run --config"));
    assert!(!site.services.lock_dir.exists());
}

#[tokio::test]
async fn there_is_never_a_second_daemon() {
    let site = Site::new();
    let mut foreground = site.foreground().await;
    assert_eq!(site.problem(ServiceAction::Install).await, ServiceProblem::AlreadyRunning);
    assert!(site.calls().is_empty());
    assert_eq!(site.state(ServiceAction::Status).await, ServiceState::Absent);

    // Installed, but someone starts it by hand.
    *site.services.manager.definition.borrow_mut() = Some(site.wanted.clone());
    assert_eq!(site.problem(ServiceAction::Start).await, ServiceProblem::AlreadyRunning);
    assert_eq!(site.state(ServiceAction::Stop).await, ServiceState::Stopped);
    assert!(site.calls().is_empty());
    assert!(foreground.is_running());
}

#[tokio::test]
async fn a_daemon_that_does_not_answer_stays_installed_for_a_repair() {
    let mut site = Site::new();
    site.services.patience.start = Duration::from_millis(50);
    site.be(Mode::Idle);
    let error = site.act(ServiceAction::Install).await.unwrap_err();
    assert!(error.to_string().contains("its log is in the test"), "{error}");
    assert_eq!(site.problem(ServiceAction::Start).await, ServiceProblem::NoAnswer);
    assert_eq!(site.state(ServiceAction::Status).await, ServiceState::Stopped);
}

#[tokio::test]
async fn a_daemon_that_does_not_stop_is_reported() {
    let mut site = Site::new();
    site.act(ServiceAction::Install).await.unwrap();
    site.services.patience.stop = Duration::from_millis(50);
    site.be(Mode::Stuck);
    site.calls();
    assert_eq!(site.problem(ServiceAction::Uninstall).await, ServiceProblem::StillRunning);
    assert_eq!(site.calls(), ["stop"]);
    assert_eq!(site.state(ServiceAction::Status).await, ServiceState::Running);
}

#[tokio::test]
async fn only_one_program_changes_the_service_at_a_time() {
    let site = Site::new();
    let other = Endpoint::new(&site.services.lock_dir).unwrap().claim().unwrap();
    for action in CHANGES {
        assert_eq!(site.problem(action).await, ServiceProblem::Busy, "{action:?}");
    }
    // Looking changes nothing.
    assert_eq!(site.state(ServiceAction::Status).await, ServiceState::Absent);
    drop(other);
    assert_eq!(site.state(ServiceAction::Stop).await, ServiceState::Absent);
}

#[tokio::test]
async fn an_unusable_configuration_is_not_installed() {
    let site = Site::new();
    fs::write(&site.wanted.config, "version = 1\n[control]\n").unwrap();
    let error = site.act(ServiceAction::Install).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::ConfigInvalid);
    assert!(site.calls().is_empty());
}

/// The directories of a definition are only for a configuration without any.
#[tokio::test]
async fn the_directories_in_the_configuration_win() {
    let site = Site::new();
    let text = fs::read_to_string(&site.wanted.config).unwrap();
    let named = site.root.path().join("named");
    let text = text.replacen("version = 1\n", &format!("version = 1\nruntime_dir = '{}'\n", named.display()), 1);
    fs::write(&site.wanted.config, text).unwrap();
    assert_eq!(site.state(ServiceAction::Install).await, ServiceState::Running);
    assert!(Client::new(Endpoint::new(&named).unwrap()).live().await.is_ok());
    assert!(!site.wanted.runtime_dir.exists());
    assert_eq!(site.state(ServiceAction::Stop).await, ServiceState::Stopped);
}

/// `systemctl` cannot find the user's manager here, so this is what WSL without
/// systemd and most containers show.
#[cfg(target_os = "linux")]
#[test]
fn the_command_answers_people_and_programs() {
    let home = private_temp();
    let run = |arguments: &[&str]| {
        let mut command = mqttd(&["service"]);
        command.args(arguments).env_clear().env("HOME", home.path()).env("XDG_RUNTIME_DIR", home.path());
        command.output().unwrap()
    };
    let shown = run(&["status"]);
    assert!(shown.status.success() && shown.stdout.is_empty());
    let text = String::from_utf8(shown.stderr).unwrap();
    assert!(text.contains("no service manager") && text.contains("mqttd run --config"), "{text}");
    assert!(!run(&["start"]).status.success());

    let answered = run(&["start", "--json"]);
    assert!(answered.status.success());
    let envelope = observed_mqtt::wire::Envelope::<ServiceReport>::decode(&answered.stdout).unwrap();
    assert_eq!(envelope.outcome.unwrap_err().code(), ErrorCode::ServiceFailed);
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
}

#[cfg(not(windows))]
#[test]
fn the_windows_program_explains_itself_elsewhere() {
    let output = Command::new(bin_exe!("mqttd-service")).arg("run").output().unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8(output.stderr).unwrap().contains("use mqttd"));
}
