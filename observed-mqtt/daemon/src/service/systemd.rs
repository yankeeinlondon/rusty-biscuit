//! Linux: a unit of the user's own systemd.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use observed_mqtt::{Error, ServiceProblem, locations};

use super::{Contents, Definition, Found, Manager, command, read, restore, write};

pub const UNIT: &str = "observed-mqtt.service";

/// Starts the line that holds the [`Definition`]. systemd ignores sections whose
/// name begins with `X-`.
const MARKER: &str = "\n[X-Observed-Mqtt]\nDefinition=";

pub struct Systemd {
    pub systemctl: PathBuf,
    /// Where the units of this user are.
    pub directory: PathBuf,
}

impl Systemd {
    pub fn of_this_user() -> Result<Self, Error> {
        // Not through `PATH`, in which anything may be called systemctl.
        let known = ["/usr/bin/systemctl", "/bin/systemctl", "/run/current-system/sw/bin/systemctl"];
        let systemctl = known.iter().map(PathBuf::from).find(|path| path.is_file());
        let config = locations::config_file();
        let home = config.as_deref().and_then(Path::parent).and_then(Path::parent);
        let home = home.ok_or_else(|| Error::service(ServiceProblem::Unavailable))?;
        Ok(Self {
            systemctl: systemctl.unwrap_or_else(|| known[0].into()),
            directory: home.join("systemd").join("user"),
        })
    }

    fn file(&self) -> PathBuf {
        self.directory.join(UNIT)
    }

    async fn require(&self, arguments: &[&str]) -> Result<(), Error> {
        let shown = format!("systemctl --user {}", arguments.join(" "));
        command::require(&self.systemctl, &[&["--user"], arguments].concat(), &shown).await
    }

    /// Ignores a failure, for a step that does not have to succeed.
    async fn attempt(&self, arguments: &[&str]) {
        let _ = command::run(&self.systemctl, &[&["--user"], arguments].concat()).await;
    }
}

impl Manager for Systemd {
    async fn find(&self) -> Result<Found, Error> {
        let question = [
            "--user", "show", UNIT, "--property=LoadState", "--property=ActiveState",
            "--property=FragmentPath",
        ];
        // Fails where systemd is not running, or not for this user.
        let Some(answer) = command::run(&self.systemctl, &question).await.filter(command::Output::succeeded)
        else {
            return Ok(Found::Unavailable);
        };
        let property = |name: &str| {
            let line = answer.stdout.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('='));
            line.unwrap_or_default()
        };
        let file = self.file();
        let loaded_from = Path::new(property("FragmentPath"));
        let is_elsewhere = !loaded_from.as_os_str().is_empty() && loaded_from != file;
        if is_elsewhere || property("LoadState") == "masked" {
            return Ok(Found::Foreign);
        }
        let running = !matches!(property("ActiveState"), "" | "inactive" | "failed");
        Ok(match read(&file) {
            Contents::Nothing => Found::Absent,
            Contents::Unusable => Found::Foreign,
            Contents::Bytes(unit) => match recognize(&unit) {
                Some(definition) => Found::Installed { definition, running },
                None => Found::Foreign,
            },
        })
    }

    async fn register(&self, definition: &Definition) -> Result<(), Error> {
        let file = self.file();
        let unit = render(definition).ok_or_else(|| Error::service(ServiceProblem::InvalidPath))?;
        let before = read(&file);
        let written = write(&file, unit.as_bytes());
        written.map_err(|_| Error::service_with(ServiceProblem::Refused, "the unit file cannot be written"))?;
        let registered = async {
            self.require(&["daemon-reload"]).await?;
            self.require(&["enable", UNIT]).await
        };
        let outcome = registered.await;
        if outcome.is_err() {
            if !matches!(before, Contents::Bytes(_)) {
                self.attempt(&["disable", UNIT]).await;
            }
            restore(&file, &before);
            self.attempt(&["daemon-reload"]).await;
        }
        outcome
    }

    async fn start(&self) -> Result<(), Error> {
        // Otherwise systemd may refuse a service that failed too often.
        self.attempt(&["reset-failed", UNIT]).await;
        self.require(&["start", UNIT]).await
    }

    async fn stop(&self, _: &Path) -> Result<(), Error> {
        self.require(&["stop", UNIT]).await
    }

    async fn remove(&self) -> Result<(), Error> {
        self.require(&["disable", UNIT]).await?;
        std::fs::remove_file(self.file())
            .map_err(|_| Error::service_with(ServiceProblem::Refused, "the unit file cannot be deleted"))?;
        self.attempt(&["reset-failed", UNIT]).await;
        self.require(&["daemon-reload"]).await
    }

    fn log_advice(&self) -> String {
        format!("`journalctl --user --unit {UNIT}` shows its log")
    }

    fn start_advice(&self) -> &str {
        "It starts when you log in, and ends when you log out. If your account is allowed to linger \
         (`loginctl enable-linger`), it starts with the system instead and keeps running."
    }
}

/// The unit file for `definition`. `None` when systemd has no way to write one
/// of its paths.
pub fn render(definition: &Definition) -> Option<String> {
    let directory = definition.directory().to_str()?;
    // This setting has no quotes, so an end that systemd trims or reads as a
    // continued line cannot be expressed.
    if directory.ends_with(|end: char| end.is_whitespace() || end == '\\') {
        return None;
    }
    let program = definition.program.to_str()?;
    // systemd takes these in the path of a program for a mistake or a pattern,
    // even when they are escaped.
    if program.contains(['\'', '"', '\\', '*', '?', '[']) {
        return None;
    }
    let mut command = quoted(program);
    for argument in definition.arguments("info") {
        // Only arguments have variables replaced, not the program.
        let _ = write!(command, " {}", quoted(&argument).replace('$', "$$"));
    }
    Some(format!(
        "# Written by `mqttd service install`. Do not edit this file: mqttd would no longer\n\
         # recognize it. `systemctl --user edit {UNIT}` adds settings beside it.\n\
         [Unit]\n\
         Description=MQTT history collector (mqttd)\n\
         \n\
         [Service]\n\
         Type=exec\n\
         ExecStart={command}\n\
         WorkingDirectory={}\n\
         Restart=on-failure\n\
         RestartSec=5\n\
         RestartPreventExitStatus=2\n\
         TimeoutStopSec=30\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n\
         {MARKER}{}\n",
        directory.replace('%', "%%"),
        serde_json::to_string(definition).ok()?,
    ))
}

/// The definition in a unit that is exactly what [`render`] makes of it.
pub fn recognize(unit: &[u8]) -> Option<Definition> {
    let unit = std::str::from_utf8(unit).ok()?;
    let (_, marker) = unit.rsplit_once(MARKER)?;
    let definition: Definition = serde_json::from_str(marker.trim_end()).ok()?;
    (definition.is_expressible() && render(&definition)? == unit).then_some(definition)
}

fn quoted(text: &str) -> String {
    let text = text.replace('\\', r"\\").replace('"', r#"\""#).replace('%', "%%");
    format!("\"{text}\"")
}
