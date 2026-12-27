//! `mqtt` and `mqttd` in a directory of their own, with a configuration to set up.

use std::fs;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use observed_mqtt::ipc::Endpoint;
use observed_mqtt::{Client, Config};
use tempfile::TempDir;

use crate::private_temp::private_temp;

const PATIENCE: Duration = Duration::from_secs(20);

/// The settings of a configuration that leaves the user's own directories
/// alone. Its brokers follow.
pub const SETTINGS: &str = "# Kept by hand.\nversion = 1\ndata_dir = 'data' # on the big disk\n\
                            runtime_dir = 'run'\nstorage = { min_free_bytes = 1048576 }\n";

/// The same without a broker.
pub const EMPTY: &str = "# Kept by hand.\nversion = 1\ndata_dir = 'data' # on the big disk\n\
                         runtime_dir = 'run'\nstorage = { min_free_bytes = 1048576 }\nprofiles = []\n";

pub struct Site {
    /// Beside the build, so that the programs can be linked and not copied.
    programs: TempDir,
    pub files: Arc<TempDir>,
    daemon: Option<Child>,
}

impl Site {
    /// Without a configuration.
    pub fn new() -> Self {
        let mqtt = biscuit_test_harness::bin_exe!("mqtt");
        let mqttd = biscuit_test_harness::bin_exe!("observed-mqtt-fake-mqttd");
        let programs = tempfile::tempdir_in(mqtt.parent().unwrap()).unwrap();
        for (program, name) in [(&mqtt, "mqtt"), (&mqttd, "mqttd")] {
            let place = programs.path().join(name).with_extension(std::env::consts::EXE_EXTENSION);
            fs::hard_link(program, &place).or_else(|_| fs::copy(program, &place).map(|_| ())).unwrap();
        }
        let files = Arc::new(private_temp());
        // Windows finds the standard directories below `USERPROFILE`, if they exist.
        for directory in ["Local", "Roaming"] {
            fs::create_dir_all(files.path().join("home/AppData").join(directory)).unwrap();
        }
        Self { programs, files, daemon: None }
    }

    pub fn with(config: &str) -> Self {
        let site = Self::new();
        fs::write(site.config(), config).unwrap();
        site
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.files.path().join(name)
    }

    pub fn program(&self, name: &str) -> PathBuf {
        self.programs.path().join(name).with_extension(std::env::consts::EXE_EXTENSION)
    }

    /// A file that only the programs of this site see.
    pub fn beside_programs(&self, name: &str) -> PathBuf {
        self.programs.path().join(name)
    }

    pub fn config(&self) -> PathBuf {
        self.path("mqtt.toml")
    }

    pub fn text(&self) -> String {
        fs::read_to_string(self.config()).unwrap()
    }

    pub fn loaded(&self) -> Config {
        let config = Config::load(&self.config()).unwrap();
        config.check_files().unwrap();
        config
    }

    /// The variables that keep the programs away from the user's own files.
    pub fn variables(&self) -> [(&'static str, PathBuf); 6] {
        let home = self.path("home");
        [
            ("HOME", home.clone()),
            ("USERPROFILE", home.clone()),
            ("XDG_CONFIG_HOME", home.join("config")),
            ("XDG_DATA_HOME", home.join("data")),
            ("APPDATA", home.join("config")),
            // No other `mqttd` than the one beside `mqtt`.
            ("PATH", home),
        ]
    }

    /// `mqtt` with this site's configuration selected.
    pub fn command(&self, arguments: &[&str]) -> Command {
        let mut command = Command::new(self.program("mqtt"));
        command.arg("--config").arg(self.config()).args(arguments);
        command.stdin(Stdio::null()).current_dir(self.files.path()).envs(self.variables());
        for name in ["MQTT_RUNTIME_DIR", "OUTPUT_COLUMNS", "COLUMNS", "FORCE_COLOR", "CLICOLOR_FORCE"] {
            command.env_remove(name);
        }
        command
    }

    /// Everything that the `mqttd` of this site was given.
    pub fn seen(&self) -> String {
        fs::read_to_string(self.beside_programs("seen")).unwrap_or_default()
    }

    /// The names of the password files.
    pub fn secrets(&self) -> Vec<String> {
        let Ok(entries) = fs::read_dir(self.path("secrets")) else { return Vec::new() };
        let names = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap());
        names.filter(|name| name != ".gitignore").collect()
    }

    pub fn client(&self) -> Client {
        Client::new(Endpoint::new(&self.loaded().runtime_dir).unwrap())
    }

    /// Run the real daemon with this configuration until it answers.
    pub async fn start(&mut self) {
        let mut command = Command::new(self.program("mqttd"));
        command.args(["run", "--config"]).arg(self.config()).envs(self.variables());
        command.env_remove("MQTT_RUNTIME_DIR").stdin(Stdio::null()).stdout(Stdio::null());
        let log = self.path("mqttd.log");
        self.daemon = Some(command.stderr(fs::File::create(&log).unwrap()).spawn().unwrap());
        let started = Instant::now();
        while self.client().live().await.is_err() {
            assert!(started.elapsed() < PATIENCE, "{}", fs::read_to_string(&log).unwrap());
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }

    /// Stop the daemon that [`start`](Self::start) started.
    pub fn stop(&mut self) {
        if let Some(mut daemon) = self.daemon.take() {
            daemon.kill().unwrap();
            daemon.wait().unwrap();
        }
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        self.stop();
        // The simulated service is nobody's child.
        if self.beside_programs("service.json").exists() {
            let mut stop = Command::new(self.program("mqttd"));
            let path = std::env::var_os("PATH").unwrap_or_default();
            let _ = stop.args(["service", "uninstall"]).envs(self.variables()).env("PATH", path).output();
        }
    }
}
