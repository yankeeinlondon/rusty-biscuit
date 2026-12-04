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
//! - `sleep:<ms>` sleeps, then exits 0;
//! - `hang` sleeps for ten minutes.
//! - `complete`, `blocked`, `missing`, `stale`, and `malformed` write that
//!   kind of `phase-result` for the plan's current phase into
//!   `FAKE_PHASE_LOG`, then exit 0.
//!
//! Marker mode can append a body update to `FAKE_INLINE_DOCUMENT` for inline
//! composition tests that require the provider to edit its target, or, with
//! `FAKE_INLINE_REPLACEMENT` naming a file, overwrite the target with that
//! file's bytes.
//!
//! Each launch writes `launch-<n>.txt` (its prompt) and `pid-<n>.txt` into
//! `FAKE_DIR`, and `done-<n>.txt` only when it exits on its own.
//!
//! With both `FAKE_FIRST_REWRITE_PATH` and `FAKE_FIRST_REWRITE_FROM` set,
//! launch 1 copies the `FROM` file's bytes over the `PATH` file after
//! recording its prompt, so a test can rewrite a document while its first
//! provider session runs. `FAKE_SECOND_REWRITE_PATH` and
//! `FAKE_SECOND_REWRITE_FROM` do the same on launch 2.

use std::{env, fs, thread, time::Duration};

fn main() {
    // Marker mode, for callers that only need to count launches
    // (`wrap_compose_validation`, `loop_gate_ambient`). It shares this binary because the reason a
    // compiled fixture exists at all is the same one: Rust refuses to pass
    // arguments it cannot safely escape to a `.bat`/`.cmd` file, so a batch
    // shim carrying Claudine's prompt fails with "batch file arguments are
    // invalid" before the provider ever runs.
    if let Some(marker) = env::var_os("PROVIDER_MARKER") {
        use std::io::Write as _;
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
    let mut prompt = String::new();
    let mut previous = None;
    for argument in env::args().skip(1) {
        if previous.as_deref() == Some("-t") {
            prompt = argument.clone();
        }
        if previous.as_deref() == Some("--instructions") && argument == "-" {
            use std::io::Read as _;
            std::io::stdin().read_to_string(&mut prompt).unwrap();
        }
        previous = Some(argument);
    }
    fs::write(dir.join(format!("launch-{n}.txt")), &prompt).unwrap();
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
    let code = if matches!(step.as_str(), "complete" | "blocked" | "missing" | "stale" | "malformed") {
        record_phase_result(&dir, n, &step);
        0
    } else if step == "fail" {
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
    fs::write(dir.join(format!("done-{n}.txt")), code.to_string()).unwrap();
    std::process::exit(code);
}


fn record_phase_result(dir: &std::path::Path, launch: usize, step: &str) {
    use darkmatter::markdown::Markdown;
    use serde_json::{Value, json};

    let log = env::var_os("FAKE_PHASE_LOG").expect("FAKE_PHASE_LOG");
    let plan = env::var_os("FAKE_PHASE_PLAN").expect("FAKE_PHASE_PLAN");
    let log_source = fs::read_to_string(&log).unwrap();
    let log_doc = Markdown::try_from_content(&log_source).unwrap();
    let plan_doc = Markdown::try_from_content(&fs::read_to_string(plan).unwrap()).unwrap();
    let phase = plan_doc.frontmatter().as_map()["phase"].clone();
    let stale_result = log_doc.frontmatter().as_map().get("phase-result").cloned();
    fs::write(
        dir.join(format!("phase-{launch}.json")),
        json!({ "plan_phase": phase, "result_at_launch": stale_result }).to_string(),
    ).unwrap();

    let checks = json!([{"command": "fixture check", "outcome": "passed", "evidence": "fixture evidence"}]);
    let result = match step {
        "missing" => return,
        "complete" => json!({ "phase": phase, "status": "complete", "checks": checks }),
        "blocked" => json!({
            "phase": phase,
            "status": "blocked",
            "reason": "Fixture verification could not run.",
            "prerequisite": "Restore the fixture test host.",
            "completed_work": [],
        }),
        "stale" => json!({ "phase": phase.as_i64().unwrap() - 1, "status": "complete", "checks": checks }),
        "malformed" => json!({ "phase": Value::String(phase.to_string()), "status": "complete", "checks": checks }),
        _ => unreachable!(),
    };
    let entry = format!("phase-result: {result}\n");
    let updated = match log_source.strip_prefix("---\n") {
        Some(rest) => format!("---\n{entry}{rest}"),
        None => format!("---\n{entry}---\n{log_source}"),
    };
    fs::write(log, updated).unwrap();
}
