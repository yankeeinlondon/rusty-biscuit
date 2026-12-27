//! The real `mqttd`, with a service manager that exists only in the directory
//! of this program, so that no test touches the services of whoever runs it.
//!
//! Tests copy it there as `mqttd`, beside a copy of `mqtt`. The file
//! `unmanaged` makes it a system without a service manager, and `seen` records
//! what it was given.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use observed_mqtt::error::ServiceProblem;
use observed_mqtt::ipc::Endpoint;
use observed_mqtt::{Error, ErrorCode};
use observed_mqtt_daemon::service::{Definition, Found, Manager};
use serde_json::{Value, json};

struct Simulated {
    directory: PathBuf,
}

impl Simulated {
    fn definition(&self) -> Option<Definition> {
        let text = fs::read(self.directory.join("service.json")).ok()?;
        let fields: Value = serde_json::from_slice(&text).unwrap();
        let path = |name: &str| PathBuf::from(fields[name].as_str().unwrap());
        Some(Definition {
            program: path("program"),
            config: path("config"),
            data_dir: path("data_dir"),
            runtime_dir: path("runtime_dir"),
        })
    }
}

fn runtime_dir(definition: &Definition) -> PathBuf {
    observed_mqtt::Config::load_with(
        &definition.config,
        &observed_mqtt::locations::DefaultDirs {
            data_dir: Some(definition.data_dir.clone()),
            runtime_dir: Some(definition.runtime_dir.clone()),
        },
    )
    .map_or_else(|_| definition.runtime_dir.clone(), |config| config.runtime_dir)
}

/// Whether a daemon holds the endpoint.
fn is_served(runtime_dir: &Path) -> bool {
    let claimed = Endpoint::new(runtime_dir).and_then(|endpoint| endpoint.claim());
    matches!(claimed, Err(error) if error.code() == ErrorCode::EndpointOwned)
}

impl Manager for Simulated {
    async fn find(&self) -> Result<Found, Error> {
        if self.directory.join("unmanaged").exists() {
            return Ok(Found::Unavailable);
        }
        Ok(self.definition().map_or(Found::Absent, |definition| {
            let running = is_served(&runtime_dir(&definition));
            Found::Installed { definition, running }
        }))
    }

    async fn register(&self, definition: &Definition) -> Result<(), Error> {
        let fields = json!({
            "program": definition.program, "config": definition.config,
            "data_dir": definition.data_dir, "runtime_dir": definition.runtime_dir,
        });
        fs::write(self.directory.join("service.json"), fields.to_string()).unwrap();
        Ok(())
    }

    async fn start(&self) -> Result<(), Error> {
        let definition = self.definition().unwrap();
        let log = fs::File::create(self.directory.join("service.log")).unwrap();
        let mut command = Command::new(&definition.program);
        command.args(definition.arguments("info")).stdin(Stdio::null()).stdout(Stdio::null()).stderr(log);
        let child = command.spawn().map_err(|_| Error::service(ServiceProblem::Refused))?;
        fs::write(self.directory.join("service.pid"), child.id().to_string()).unwrap();
        Ok(())
    }

    async fn stop(&self, runtime_dir: &Path) -> Result<(), Error> {
        #[cfg(windows)]
        let _ = observed_mqtt::ipc::StopSignal::send(runtime_dir);
        #[cfg(unix)]
        {
            let _ = runtime_dir;
            let id = fs::read_to_string(self.directory.join("service.pid")).unwrap();
            let _ = Command::new("kill").args(["-TERM", &id]).status();
        }
        Ok(())
    }

    async fn remove(&self) -> Result<(), Error> {
        fs::remove_file(self.directory.join("service.json")).unwrap();
        Ok(())
    }

    fn log_advice(&self) -> String {
        "its log is beside the program".into()
    }

    fn start_advice(&self) -> &str {
        "It starts with the test;"
    }
}

fn main() -> ExitCode {
    let directory = env::current_exe().unwrap().parent().unwrap().to_path_buf();
    let seen = fs::OpenOptions::new().create(true).append(true).open(directory.join("seen"));
    let (arguments, variables): (Vec<_>, Vec<_>) = (env::args_os().collect(), env::vars_os().collect());
    writeln!(seen.unwrap(), "{arguments:?} {variables:?}").unwrap();
    observed_mqtt_daemon::command::main_managing_with(|| Ok(Simulated { directory }))
}
