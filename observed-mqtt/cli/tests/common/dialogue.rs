//! Questions of `mqtt connect` and answers to them, in a real terminal.

use std::fs;
use std::time::{Duration, Instant};

use biscuit_test_harness::TerminalHarness;
use tokio::runtime::Runtime;

use crate::site::Site;

const PATIENCE: Duration = Duration::from_secs(20);
pub const ESCAPE: &str = "\u{1b}";
pub const ENTER: &str = "\r";

pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

/// The settings of one broker, to append to [`SETTINGS`](crate::site::SETTINGS).
pub fn profile(id: &str, url: &str, enabled: bool) -> String {
    format!(
        "[[profiles]]\nid = '{id}'\nurl = '{url}'\nprotocol = '3.1.1'\nclient_id = 'rb-{id}'\nenabled = {enabled}\n\
         subscriptions = [{{ filter = 'home/#', qos = 1 }}]\n"
    )
}

/// A terminal in which one command after the other runs.
pub struct Dialogue<H> {
    pub harness: H,
    /// `None` when the terminal set the variable for its shell itself.
    term: Option<&'static str>,
    runs: u32,
    /// What the terminal showed when the last question was answered.
    answered: String,
    // After the harness, whose shell may still run a command here.
    pub site: Site,
    pub runtime: Runtime,
}

impl<H: TerminalHarness> Dialogue<H> {
    /// `harness` has a shell that waits for a command.
    pub fn new(harness: H, site: Site, term: Option<&'static str>) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap();
        Self { harness, term, runs: 0, answered: String::new(), site, runtime }
    }

    /// Start `mqtt` with this site's configuration.
    pub fn start(&mut self, arguments: &str) {
        self.runs += 1;
        let variables = self.site.variables();
        let variables = variables.iter().map(|(name, value)| format!("{name}={}", quoted(value.to_str().unwrap())));
        let term = self.term.map(|term| format!("TERM={term}"));
        let script = self.site.path(&format!("run-{}", self.runs));
        let text = format!(
            "clear\nunset NO_COLOR FORCE_COLOR CLICOLOR CLICOLOR_FORCE OUTPUT_COLUMNS COLUMNS MQTT_RUNTIME_DIR\n\
             env {} {} --config {} {arguments}\nprintf '[ended %s of %s]\\n' {} \"$?\"\n",
            variables.chain(term).collect::<Vec<_>>().join(" "),
            quoted(self.site.program("mqtt").to_str().unwrap()),
            quoted(self.site.config().to_str().unwrap()),
            self.runs,
        );
        fs::write(&script, text).unwrap();
        self.answered = "\0".into();
        self.harness.send_text(format!("sh {}\n", quoted(script.to_str().unwrap())).as_bytes()).unwrap();
    }

    pub fn screen(&mut self) -> String {
        self.harness.capture().unwrap().plain.trim_end().to_string()
    }

    pub fn until(&mut self, what: &str, expected: impl Fn(&str) -> bool) -> String {
        let started = Instant::now();
        loop {
            let screen = self.screen();
            if expected(&screen) {
                return screen;
            }
            assert!(started.elapsed() < PATIENCE, "no {what} in:\n{screen}\nmqttd: {}", self.log());
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn log(&self) -> String {
        fs::read_to_string(self.site.beside_programs("service.log")).unwrap_or_default()
    }

    /// Wait for the question `name`, which is at the bottom of the screen with
    /// the keys for it, and answer it.
    pub fn answer(&mut self, name: &str, keys: &str) -> String {
        let answered = std::mem::take(&mut self.answered);
        let screen = self.until(name, |screen| {
            let mut rows = screen.lines().rev().take(3);
            screen != answered && rows.any(|row| row.trim_start().starts_with(name))
        });
        self.harness.send_text(keys.as_bytes()).unwrap();
        if !keys.ends_with(ENTER) && !keys.ends_with(ESCAPE) {
            self.harness.send_text(ENTER.as_bytes()).unwrap();
        }
        self.answered.clone_from(&screen);
        screen
    }

    /// Wait for the end, and return the whole screen without line breaks.
    pub fn end(&mut self, code: i32) -> String {
        let end = format!("[ended {} of ", self.runs);
        let screen = self.until(&end, |screen| screen.contains(&end));
        let ended = format!("{end}{code}]");
        assert!(screen.contains(&ended), "{screen}");
        screen.lines().map(str::trim).collect::<Vec<_>>().join(" ")
    }
}
