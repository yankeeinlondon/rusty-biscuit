//! Fake `goose` provider for `tests/sequence_budget.rs`.
//!
//! A built target rather than a script or a test-time compile: a `.cmd` shim
//! cannot carry Claudine's prompt argument on Windows, and an archived CI run
//! has no compiler.
//!
//! Behaviors, one per launch (1-based), separated by commas; launches past
//! the end of the plan succeed:
//!
//! - `ok` exits 0;
//! - `fail` exits 7;
//! - `FAKE_STDERR`, when set, is written before the planned exit;
//! - `sleep:<ms>` sleeps, then exits 0;
//! - `hang` sleeps for ten minutes.
//!
//! Marker mode can append a body update to `FAKE_INLINE_DOCUMENT` for inline
//! composition tests that require the provider to edit its target, or, with
//! `FAKE_INLINE_REPLACEMENT` naming a file, overwrite the target with that
//! file's bytes.
//!
//! `FAKE_GOOSE_MODE_LOG`, when set, names a file to which every launch, in
//! either mode, appends one line holding the `GOOSE_MODE` it was started
//! with (an empty line when unset), so a test can see whether Claudine
//! requested the provider's permission bypass.
//!
//! Each launch writes `launch-<n>.txt` (its prompt) and `pid-<n>.txt` into
//! `FAKE_DIR`, and `done-<n>.txt` only when it exits on its own.
//!
//! With both `FAKE_FIRST_REWRITE_PATH` and `FAKE_FIRST_REWRITE_FROM` set,
//! launch 1 copies the `FROM` file's bytes over the `PATH` file after
//! recording its prompt, so a test can rewrite a document while its first
//! provider session runs. `FAKE_SECOND_REWRITE_PATH` and
//! `FAKE_SECOND_REWRITE_FROM` do the same on launch 2.
//!
//! # Claude stream mode
//!
//! Installed as `claude` with `FAKE_CLAUDE_EVENTS_DIR` set, launch `n` speaks
//! Claude's `stream-json` contract instead of Goose's:
//!
//! - its prompt (the opening prompt, or a resume's follow-up message) is read
//!   from stdin, where Claudine sends it to Claude, and written to
//!   `FAKE_DIR/launch-<n>.txt`;
//! - its arguments are written to `FAKE_DIR/argv-<n>.json` as a JSON array of
//!   strings, without the program name, so a test can assert `--resume <id>`;
//! - `FAKE_CLAUDE_EVENTS_DIR/launch-<n>.jsonl`, when present, is copied to
//!   stdout verbatim and flushed (one JSON event per line, typically a
//!   `system`/`init` header carrying `session_id`, then any `assistant`,
//!   `error`, or `result` frames); a missing file emits nothing;
//! - the launch then follows `FAKE_PLAN` exactly as above, so `hang` holds the
//!   session open after its header for a timeout to end, and a terminal
//!   `result` with `is_error: true` can still exit 0 under `ok`.

use std::io::{Read as _, Write as _};
use std::{env, fs, thread, time::Duration};

fn main() {
    if let Some(mode_log) = env::var_os("FAKE_GOOSE_MODE_LOG") {
        let mut log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(mode_log)
            .expect("open FAKE_GOOSE_MODE_LOG");
        writeln!(log, "{}", env::var("GOOSE_MODE").unwrap_or_default()).expect("record GOOSE_MODE");
    }
    // Marker mode, for callers that only need to count launches
    // (`wrap_compose_validation`, `loop_gate_ambient`). It shares this binary because the reason a
    // compiled fixture exists at all is the same one: Rust refuses to pass
    // arguments it cannot safely escape to a `.bat`/`.cmd` file, so a batch
    // shim carrying Claudine's prompt fails with "batch file arguments are
    // invalid" before the provider ever runs.
    if let Some(marker) = env::var_os("PROVIDER_MARKER") {
        let mut log = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(marker)
            .expect("open PROVIDER_MARKER");
        writeln!(log, "run").expect("record the launch");
        if let Some(document) = env::var_os("FAKE_INLINE_DOCUMENT") {
            if let Some(replacement) = env::var_os("FAKE_INLINE_REPLACEMENT") {
                fs::copy(replacement, document).expect("replace inline document");
                println!("done");
                return;
            }
            let mut file = fs::OpenOptions::new().append(true).open(document).expect("open inline document");
            writeln!(file, "Agent-written body.").expect("update inline document");
        }
        println!("done");
        return;
    }

    let dir = std::path::PathBuf::from(env::var_os("FAKE_DIR").expect("FAKE_DIR"));
    fs::create_dir_all(&dir).unwrap();
    let mut n = 1;
    while fs::OpenOptions::new().write(true).create_new(true).open(dir.join(format!("pid-{n}.txt"))).is_err() {
        n += 1;
    }
    fs::write(dir.join(format!("pid-{n}.txt")), std::process::id().to_string()).unwrap();
    let claude_events = env::var_os("FAKE_CLAUDE_EVENTS_DIR").map(std::path::PathBuf::from);
    let mut prompt = String::new();
    if claude_events.is_some() {
        std::io::stdin().read_to_string(&mut prompt).expect("read Claude's prompt from stdin");
    } else {
        let mut previous = None;
        for argument in env::args().skip(1) {
            if previous.as_deref() == Some("-t") {
                prompt = argument.clone();
            }
            if previous.as_deref() == Some("--instructions") && argument == "-" {
                std::io::stdin().read_to_string(&mut prompt).expect("read Goose's prompt from stdin");
            }
            previous = Some(argument);
        }
    }
    fs::write(dir.join(format!("launch-{n}.txt")), &prompt).unwrap();
    if let Some(events) = &claude_events {
        let argv: Vec<String> = env::args().skip(1).collect();
        fs::write(dir.join(format!("argv-{n}.json")), serde_json::to_string(&argv).unwrap()).unwrap();
        if let Ok(stream) = fs::read(events.join(format!("launch-{n}.jsonl"))) {
            let mut stdout = std::io::stdout().lock();
            stdout.write_all(&stream).expect("emit the scripted Claude stream");
            stdout.flush().expect("flush the scripted Claude stream");
        }
    }
    let rewrite = match n {
        1 => Some(("FAKE_FIRST_REWRITE_PATH", "FAKE_FIRST_REWRITE_FROM")),
        2 => Some(("FAKE_SECOND_REWRITE_PATH", "FAKE_SECOND_REWRITE_FROM")),
        _ => None,
    };
    if let Some((path, from)) = rewrite
        && let (Some(target), Some(source)) = (env::var_os(path), env::var_os(from))
    {
        fs::copy(source, target).expect("rewrite the file during this launch");
    }
    let plan = env::var("FAKE_PLAN").unwrap_or_default();
    let step = plan.split(',').nth(n - 1).unwrap_or("ok").trim().to_string();
    let code = if step == "fail" {
        7
    } else if step == "hang" {
        thread::sleep(Duration::from_secs(600));
        0
    } else if let Some(ms) = step.strip_prefix("sleep:") {
        thread::sleep(Duration::from_millis(ms.parse().unwrap()));
        0
    } else {
        0
    };
    if let Ok(line) = env::var("FAKE_STDERR") { eprintln!("{line}"); }
    fs::write(dir.join(format!("done-{n}.txt")), code.to_string()).unwrap();
    std::process::exit(code);
}
