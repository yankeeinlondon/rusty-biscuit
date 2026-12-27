//! Starting and stopping `mqttd` in a private directory.

use std::fs::{self, File};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::time::{Duration, Instant};

use observed_mqtt::Client;
use observed_mqtt::ipc::Endpoint;
use observed_mqtt::model::Status;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tempfile::TempDir;

use crate::private_temp::private_temp;

/// Long enough for a debug binary on a busy machine.
pub const PATIENCE: Duration = Duration::from_secs(20);

pub fn args<T: DeserializeOwned>(arguments: Value) -> T {
    serde_json::from_value(arguments).unwrap()
}

/// `mqttd` with none of the caller's settings.
pub fn mqttd(arguments: &[&str]) -> Command {
    let mut command = Command::new(biscuit_test_harness::bin_exe!("mqttd"));
    command.args(arguments).env_remove("MQTT_RUNTIME_DIR").stdin(Stdio::null());
    command
}

/// One daemon's directories and configuration. Several can share a data or a
/// runtime directory.
pub struct Site {
    root: std::sync::Arc<TempDir>,
    name: &'static str,
    run: &'static str,
}

impl Site {
    pub fn new(broker: &str) -> Self {
        let site = Self { root: std::sync::Arc::new(private_temp()), name: "one", run: "run" };
        site.configure("data", broker);
        site
    }

    /// Another configuration in the same place.
    pub fn sibling(&self, data: &str, run: &'static str, broker: &str) -> Self {
        let site = Self { root: self.root.clone(), name: "two", run };
        site.configure(data, broker);
        site
    }

    fn configure(&self, data: &str, broker: &str) {
        let text = format!(
            "version = 1\ndata_dir = '{data}'\nruntime_dir = '{}'\n\
             [storage]\nmin_free_bytes = 1048576\n[limits]\nmessage_bytes = 64\n\
             [[profiles]]\nid = 'venice'\nurl = '{broker}'\nprotocol = '3.1.1'\n\
             client_id = 'rb-venice-{}'\nsubscriptions = [{{ filter = '#', qos = 1 }}]\n",
            self.run, self.name
        );
        fs::write(self.config(), text).unwrap();
    }

    pub fn config(&self) -> PathBuf {
        self.path(&format!("{}.toml", self.name))
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    pub fn client(&self) -> Client {
        Client::new(Endpoint::new(&self.path(self.run)).unwrap())
    }

    pub fn health(&self, more: &[&str]) -> Output {
        let run = self.path(self.run);
        mqttd(&["health", "--runtime-dir", run.to_str().unwrap()]).args(more).output().unwrap()
    }

    /// `mqttd reload` on this daemon.
    pub fn reload(&self) -> Output {
        let run = self.path(self.run);
        mqttd(&["reload", "--runtime-dir", run.to_str().unwrap()]).output().unwrap()
    }

    /// Replace `from`, which must be there, in the configuration.
    pub fn edit(&self, from: &str, to: &str) {
        let text = fs::read_to_string(self.config()).unwrap();
        assert!(text.contains(from), "{from:?} is not in {text}");
        fs::write(self.config(), text.replacen(from, to, 1)).unwrap();
    }

    pub fn start(&self, more: &[&str]) -> Daemon {
        let log = self.path(&format!("{}.log", self.name));
        let mut command = mqttd(&["run", "--config", self.config().to_str().unwrap()]);
        command.args(more);
        Daemon::spawn(command, log)
    }

    /// Wait until the daemon's status is as expected.
    pub async fn until(&self, daemon: &mut Daemon, expected: impl Fn(&Status) -> bool) -> Status {
        let started = Instant::now();
        loop {
            let status = self.client().status(&args(json!({}))).await;
            match status {
                Ok(status) if expected(&status.data) => return status.data,
                other => {
                    assert!(daemon.is_running(), "it stopped: {}", daemon.log());
                    assert!(started.elapsed() < PATIENCE, "still {other:?}: {}", daemon.log());
                }
            }
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    pub async fn until_ready(&self, daemon: &mut Daemon) -> Status {
        self.until(daemon, |status| status.ready).await
    }
}

/// A running `mqttd`, killed when dropped.
pub struct Daemon {
    child: Child,
    log: PathBuf,
}

impl Daemon {
    pub fn spawn(mut command: Command, log: PathBuf) -> Self {
        command.stdout(Stdio::piped()).stderr(File::create(&log).unwrap());
        // Its own process group, so that a stop sent to it reaches only it.
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x200);
        Self { child: command.spawn().unwrap(), log }
    }

    pub fn log(&self) -> String {
        fs::read_to_string(&self.log).unwrap()
    }

    pub fn is_running(&mut self) -> bool {
        self.child.try_wait().unwrap().is_none()
    }

    /// Ask it to stop, as a service manager or a terminal would.
    #[cfg(unix)]
    pub fn ask_to_stop(&self) {
        let id = self.child.id().to_string();
        assert!(Command::new("kill").args(["-TERM", &id]).status().unwrap().success());
    }

    #[cfg(windows)]
    pub fn ask_to_stop(&self) {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
        }
        const CTRL_BREAK_EVENT: u32 = 1;
        // SAFETY: plain integers; the group is that of a child of this test.
        let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, self.child.id()) };
        assert_ne!(sent, 0, "{}", std::io::Error::last_os_error());
    }

    pub async fn exit(&mut self) -> ExitStatus {
        let started = Instant::now();
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status;
            }
            assert!(started.elapsed() < PATIENCE, "it did not exit: {}", self.log());
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// Stop it without warning.
    pub fn kill(mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }

    pub fn stdout(&mut self) -> String {
        std::io::read_to_string(self.child.stdout.take().unwrap()).unwrap()
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
