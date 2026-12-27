//! A tmux pane that runs `mqtt` against a scripted daemon.

use std::path::Path;
use std::time::{Duration, Instant};

use biscuit_test_harness::TerminalHarness as _;
use biscuit_test_harness::tmux::TmuxHarness;
use serde_json::Value;
use tokio::runtime::Runtime;
use unicode_width::UnicodeWidthStr as _;

use crate::fake::{Fake, Reply};

/// Tall enough for every result, so that a capture is the whole result.
const ROWS: u32 = 120;

pub struct Pane {
    harness: TmuxHarness,
    columns: u32,
    runs: u32,
    pub fake: Fake,
    runtime: Runtime,
}

/// What the terminal shows between the start and the end of a command.
pub struct Screen {
    pub rows: Vec<String>,
    /// The same with the styles, as the terminal understood them.
    pub raw: String,
    /// The whole pane, with what was there before.
    pub pane: String,
    columns: usize,
}

pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', r"'\''"))
}

impl Pane {
    /// A session of its own, so that its size disturbs nobody.
    pub fn new(columns: u32, answer: impl FnMut(&Value) -> Reply + Send + 'static) -> Self {
        let runtime = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
        let fake = runtime.block_on(Fake::new(answer));
        let mut harness = TmuxHarness::new();
        harness.spawn_shell().expect("a tmux session");
        let mut pane = Self { harness, columns: 0, runs: 0, fake, runtime };
        pane.resize(columns);
        pane
    }

    pub fn resize(&mut self, columns: u32) {
        self.harness.resize(columns, ROWS).unwrap();
        assert_eq!(self.harness.pane_cols().unwrap(), columns);
        self.columns = columns;
    }

    pub fn tmux(&self, format: &str) -> String {
        let mut query = biscuit_test_harness::tmux::tmux_command();
        query.args(["display-message", "-p", "-t", self.harness.session_name(), format]);
        String::from_utf8(query.output().unwrap().stdout).unwrap().trim().to_string()
    }

    /// Run `mqtt`, which finds the width of the pane by itself.
    pub fn run(&mut self, arguments: &[&str]) -> Screen {
        self.runs += 1;
        let marker = |edge: &str| format!("[{edge} {}]", self.runs);
        let program = biscuit_test_harness::bin_exe!("mqtt");
        let words: Vec<String> = arguments.iter().map(|word| quoted(word)).collect();
        let quoted_path = |path: &Path| quoted(path.to_str().unwrap());
        // A script, so that the pane shows neither its text nor the markers
        // before they are printed. tmux passes a new size on with a delay.
        let script = self.fake.files().join(format!("run-{}", self.runs));
        let text = format!(
            "until [ \"$(stty size | cut -d' ' -f2)\" = {} ]; do sleep 0.01; done\n\
             printf '%s\\n' '{}'\n\
             unset NO_COLOR FORCE_COLOR CLICOLOR CLICOLOR_FORCE OUTPUT_COLUMNS COLUMNS CI\n\
             TERM=tmux-256color COLORTERM=truecolor MQTT_RUNTIME_DIR={} {} {} </dev/null\n\
             printf '%s\\n' '{}'\n",
            self.columns,
            marker("begin"),
            quoted_path(&self.fake.runtime_dir()),
            quoted_path(&program),
            words.join(" "),
            marker("end"),
        );
        std::fs::write(&script, text).unwrap();
        self.harness.send_text(format!("sh {}\n", quoted_path(&script)).as_bytes()).unwrap();

        let started = Instant::now();
        loop {
            let frame = self.harness.capture().unwrap();
            let shown: Vec<&str> = frame.plain.lines().map(str::trim_end).collect();
            let begin = shown.iter().position(|row| *row == marker("begin"));
            let end = shown.iter().position(|row| *row == marker("end"));
            if let (Some(begin), Some(end)) = (begin, end) {
                let raw: Vec<&str> = frame.raw.lines().collect();
                return Screen {
                    rows: shown[begin + 1..end].iter().map(ToString::to_string).collect(),
                    raw: raw[begin + 1..end].join("\n"),
                    pane: frame.plain,
                    columns: self.columns as usize,
                };
            }
            assert!(started.elapsed() < Duration::from_secs(20), "no end in:\n{}", frame.plain);
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

impl Drop for Pane {
    fn drop(&mut self) {
        // The fake's server is stopped by its own drop, inside the runtime.
        let _entered = self.runtime.enter();
    }
}

impl Screen {
    /// Words may continue on the next row, so compare without the breaks.
    pub fn joined(&self) -> String {
        self.rows.iter().map(|row| row.trim()).collect::<Vec<_>>().join(" ")
    }

    pub fn assert_shows(&self, wanted: &[&str]) {
        let joined = self.joined();
        for text in wanted {
            assert!(joined.contains(text), "{text:?} is not in\n{}", self.rows.join("\n"));
        }
    }

    /// A value that has to be usable as it is copied from the terminal: whole,
    /// on rows that only the edge of the terminal ends.
    pub fn assert_exact(&self, value: &str) {
        let copied: String = self
            .rows
            .iter()
            .map(|row| if row.width() >= self.columns - 1 { row.clone() } else { format!("{row}\n") })
            .collect();
        assert!(copied.contains(value), "{value:?} is not whole in\n{}", self.rows.join("\n"));
    }

    pub fn assert_styled(&self) {
        assert!(self.raw.contains("\u{1b}[1m") || self.raw.contains(";1m"), "nothing is bold in {:?}", self.raw);
    }

    /// Every row of every table starts and ends in the same columns, with its
    /// inner borders below each other.
    pub fn assert_tables(&self, expected: usize) {
        let is_border = |c: char| ('\u{2500}'..='\u{257f}').contains(&c);
        let mut tables: Vec<Vec<&String>> = Vec::new();
        let mut inside = false;
        for row in &self.rows {
            let is_table = row.trim_start().starts_with(is_border);
            match (is_table, inside) {
                (true, true) => tables.last_mut().unwrap().push(row),
                (true, false) => tables.push(vec![row]),
                _ => {}
            }
            inside = is_table;
        }
        assert_eq!(tables.len(), expected, "tables in\n{}", self.rows.join("\n"));
        for table in tables {
            let borders = |row: &str| -> Vec<usize> {
                row.char_indices().filter(|(_, c)| is_border(*c) && *c != '─').map(|(at, _)| row[..at].width()).collect()
            };
            let first = borders(table[0]);
            for row in &table {
                assert_eq!(borders(row), first, "borders in\n{}", self.rows.join("\n"));
                assert!(row.width() <= self.columns, "{row}");
            }
        }
    }
}
