//! macOS: a launch agent of the user.

use std::path::{Path, PathBuf};

use observed_mqtt::{Error, ServiceProblem};
use plist::{Dictionary, Value};

use super::{Contents, Definition, Found, Manager, command, read, restore, write};

pub const LABEL: &str = "com.rusty-biscuit.observed-mqtt";

pub struct Launchd {
    pub launchctl: PathBuf,
    /// The home directory of the user.
    pub home: PathBuf,
    /// The number of the user, whose graphical session runs the agent.
    pub user: u32,
}

impl Launchd {
    #[cfg(target_os = "macos")]
    pub fn of_this_user() -> Result<Self, Error> {
        let unavailable = || Error::service(ServiceProblem::Unavailable);
        let home = std::env::home_dir().filter(|home| home.is_absolute()).ok_or_else(unavailable)?;
        let Ok(sniff::os::StableUserId::UnixUid(user)) = sniff::os::current_user_id() else {
            return Err(unavailable());
        };
        Ok(Self { launchctl: "/bin/launchctl".into(), home, user })
    }

    fn file(&self) -> PathBuf {
        self.home.join("Library/LaunchAgents").join(format!("{LABEL}.plist"))
    }

    fn log(&self) -> PathBuf {
        self.home.join("Library/Logs/observed-mqtt.log")
    }

    fn session(&self) -> String {
        format!("gui/{}", self.user)
    }

    fn agent(&self) -> String {
        format!("gui/{}/{LABEL}", self.user)
    }

    async fn require(&self, arguments: &[&str]) -> Result<(), Error> {
        // The last argument can be a path in the user's home directory.
        let shown = format!("launchctl {}", arguments[0]);
        command::require(&self.launchctl, arguments, &shown).await
    }

    /// What launchd says about `target`, or `None` when it does not know it.
    async fn print(&self, target: &str) -> Option<String> {
        let answer = command::run(&self.launchctl, &["print", target]).await?;
        answer.succeeded().then_some(answer.stdout)
    }

    /// The contents of the file for `definition`.
    pub fn render(&self, definition: &Definition) -> Option<Value> {
        let program = definition.program.to_str()?.to_string();
        // Nothing limits the size of the log file, so only problems go there.
        let arguments = std::iter::once(program).chain(definition.arguments("warn"));
        let mut restart = Dictionary::new();
        restart.insert("SuccessfulExit".into(), false.into());
        let mut agent = Dictionary::new();
        agent.insert("Label".into(), LABEL.into());
        agent.insert("ProgramArguments".into(), Value::Array(arguments.map(Value::from).collect()));
        agent.insert("WorkingDirectory".into(), definition.directory().to_str()?.into());
        agent.insert("RunAtLoad".into(), true.into());
        agent.insert("KeepAlive".into(), restart.into());
        agent.insert("ExitTimeOut".into(), 30.into());
        agent.insert("ProcessType".into(), "Background".into());
        agent.insert("StandardErrorPath".into(), self.log().to_str()?.into());
        Some(agent.into())
    }

    /// The definition in a file that is exactly what [`render`](Self::render)
    /// makes of it.
    pub fn recognize(&self, file: &[u8]) -> Option<Definition> {
        let agent = Value::from_reader(std::io::Cursor::new(file)).ok()?;
        let arguments = agent.as_dictionary()?.get("ProgramArguments")?.as_array()?;
        let arguments: Vec<&str> = arguments.iter().map(Value::as_string).collect::<Option<_>>()?;
        let [program, _, _, _, _, _, config, _, data_dir, _, runtime_dir] = arguments[..] else {
            return None;
        };
        let definition = Definition {
            program: program.into(),
            config: config.into(),
            data_dir: data_dir.into(),
            runtime_dir: runtime_dir.into(),
        };
        (definition.is_expressible() && self.render(&definition)? == agent).then_some(definition)
    }
}

impl Manager for Launchd {
    async fn find(&self) -> Result<Found, Error> {
        // There is no such session for someone who is logged in only remotely.
        if self.print(&self.session()).await.is_none() {
            return Ok(Found::Unavailable);
        }
        let loaded = self.print(&self.agent()).await;
        let running = loaded.as_deref().is_some_and(is_running);
        Ok(match read(&self.file()) {
            // Loaded from elsewhere.
            Contents::Nothing if loaded.is_some() => Found::Foreign,
            Contents::Nothing => Found::Absent,
            Contents::Unusable => Found::Foreign,
            Contents::Bytes(file) => match self.recognize(&file) {
                Some(definition) => Found::Installed { definition, running },
                None => Found::Foreign,
            },
        })
    }

    async fn register(&self, definition: &Definition) -> Result<(), Error> {
        let file = self.file();
        let agent = self.render(definition).ok_or_else(|| Error::service(ServiceProblem::InvalidPath))?;
        let mut contents = Vec::new();
        let unwritten = || Error::service_with(ServiceProblem::Refused, "the launch agent cannot be written");
        agent.to_writer_xml(&mut contents).map_err(|_| unwritten())?;
        let before = read(&file);
        if self.print(&self.agent()).await.is_some() {
            // What is loaded would otherwise stay as it was.
            self.stop(&definition.runtime_dir).await?;
        }
        write(&file, &contents).map_err(|_| unwritten())?;
        // The user may have disabled an earlier one by hand.
        let enabled = self.require(&["enable", &self.agent()]).await;
        if enabled.is_err() {
            restore(&file, &before);
        }
        enabled
    }

    async fn start(&self) -> Result<(), Error> {
        if self.print(&self.agent()).await.is_some() {
            return self.require(&["kickstart", &self.agent()]).await;
        }
        let file = self.file();
        let file = file.to_str().ok_or_else(|| Error::service(ServiceProblem::InvalidPath))?;
        self.require(&["bootstrap", &self.session(), file]).await
    }

    async fn stop(&self, _: &Path) -> Result<(), Error> {
        let asked = self.require(&["bootout", &self.agent()]).await;
        // It also reports a failure when the agent only takes a while to end.
        // Whoever called finds out whether it does.
        if asked.is_err() && self.print(&self.agent()).await.is_none() { Ok(()) } else { asked }
    }

    async fn remove(&self) -> Result<(), Error> {
        if self.print(&self.agent()).await.is_some() {
            self.stop(Path::new("")).await?;
        }
        std::fs::remove_file(self.file())
            .map_err(|_| Error::service_with(ServiceProblem::Refused, "the launch agent cannot be deleted"))
    }

    fn log_advice(&self) -> String {
        "its log is ~/Library/Logs/observed-mqtt.log".to_string()
    }

    fn start_advice(&self) -> &str {
        "It starts when you log in, and ends when you log out;"
    }
}

/// Whether the agent that `launchctl print` describes has, or will soon have, a
/// process.
fn is_running(description: &str) -> bool {
    let state = description.lines().find_map(|line| line.trim().strip_prefix("state = "));
    !matches!(state, None | Some("not running" | "exited" | "waiting"))
}
