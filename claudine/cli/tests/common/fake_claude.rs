//! A provider-free `claude` for tests that need Claude's structured stream:
//! the compiled `claudine-fake-goose` in its Claude stream mode.
//!
//! Each launch `n` (1-based, in launch order) replays a scripted
//! `stream-json` file, then follows its step of the exit plan; the binary's
//! module docs define the full contract. This helper owns the two
//! directories that contract names:
//!
//! - `events/launch-<n>.jsonl`, written by [`FakeClaude::script`], is what
//!   launch `n` prints and flushes before its planned exit (no file prints
//!   nothing);
//! - `records/argv-<n>.json` and `records/launch-<n>.txt` are what launch `n`
//!   received: its arguments, and its stdin prompt (the opening prompt, or a
//!   resume's follow-up message).
//!
//! The plan, one step per launch (launches past its end succeed): `ok` exits
//! 0, `fail` exits 7, `hang` holds the session open for a timeout or an
//! interrupt to end, `sleep:<ms>` sleeps and then exits 0. A launch's stream
//! decides the classification; the plan decides only the process status, so a
//! terminal `result` with `is_error: true` under `ok` is Claude's zero-exit
//! failure.

use std::fs;
use std::path::{Path, PathBuf};

use super::CliProcessFixture;

/// `system`/`init` for `session_id`, the header every Claude stream opens with.
pub fn init(session_id: &str) -> String {
    format!(r#"{{"type":"system","subtype":"init","session_id":"{session_id}","model":"claude-test"}}"#)
}

/// A successful terminal `result` whose final text is `text`.
pub fn success(session_id: &str, text: &str) -> String {
    serde_json::json!({"type": "result", "subtype": "success", "result": text,
        "session_id": session_id, "is_error": false}).to_string()
}

/// A Claude `error` frame of `kind` (the API's error `type`, such as
/// `authentication_error`) with the provider's own `message`.
pub fn error(kind: &str, message: &str) -> String {
    serde_json::json!({"type": "error", "error": {"type": kind, "message": message}}).to_string()
}

/// The compiled fake installed as the fixture's `claude`.
pub struct FakeClaude {
    events: PathBuf,
    records: PathBuf,
}

impl FakeClaude {
    pub fn install(fixture: &CliProcessFixture) -> Self {
        fixture.install_fake_provider("claude");
        let root = fixture.home().join("fake-claude");
        let (events, records) = (root.join("events"), root.join("records"));
        fs::create_dir_all(&events).unwrap();
        fs::create_dir_all(&records).unwrap();
        Self { events, records }
    }

    /// Script launch `n`'s stream, one JSON event per line.
    pub fn script(&self, n: usize, lines: &[String]) {
        let mut stream = lines.join("\n");
        stream.push('\n');
        fs::write(self.events.join(format!("launch-{n}.jsonl")), stream).unwrap();
    }

    /// The environment a `claudine` spawn needs for this fake, with `plan`
    /// as its exit plan.
    pub fn env(&self, plan: &str) -> [(&'static str, std::ffi::OsString); 3] {
        [
            ("FAKE_CLAUDE_EVENTS_DIR", self.events.clone().into_os_string()),
            ("FAKE_DIR", self.records.clone().into_os_string()),
            ("FAKE_PLAN", plan.into()),
        ]
    }

    /// How many launches started.
    pub fn launches(&self) -> usize {
        (1..).take_while(|n| self.records.join(format!("launch-{n}.txt")).exists()).count()
    }

    /// Launch `n`'s arguments, without the program name.
    pub fn argv(&self, n: usize) -> Vec<String> {
        serde_json::from_str(&read(&self.records.join(format!("argv-{n}.json")))).unwrap()
    }

    /// Launch `n`'s stdin prompt.
    pub fn prompt(&self, n: usize) -> String {
        read(&self.records.join(format!("launch-{n}.txt")))
    }

    /// Where launch `n` records its process id once it starts.
    pub fn pid_file(&self, n: usize) -> PathBuf {
        self.records.join(format!("pid-{n}.txt"))
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|error| panic!("read {}: {error}", path.display()))
}
