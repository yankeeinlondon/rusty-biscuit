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
//! - phase result modes record the disk attempt and exit 0, with a current,
//!   blocked, missing, stale, or malformed receipt.
//!
//! Marker mode can append a body update to `FAKE_INLINE_DOCUMENT` for inline
//! composition tests that require the provider to edit its target, or, with
//! `FAKE_INLINE_REPLACEMENT` naming a file, overwrite the target with that
//! file's bytes.
//!
//! Each launch writes `launch-<n>.txt` (its prompt) and `pid-<n>.txt` into
//! `FAKE_DIR`, and `done-<n>.txt` only when it exits on its own.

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
    let log_fields = log_doc.frontmatter().as_map();
    let plan_fields = plan_doc.frontmatter().as_map();
    let attempt = &log_fields["phase_attempt"];
    assert!(!log_fields.contains_key("phase_result"), "begin must archive the previous result");
    fs::write(
        dir.join(format!("phase-{launch}.json")),
        json!({
            "attempt": attempt,
            "plan_phase": plan_fields["phase"],
            "last_completed_attempt": plan_fields.get("last_completed_attempt"),
        }).to_string(),
    ).unwrap();

    let mut result = attempt.clone();
    result["status"] = json!("complete");
    result["checks"] = json!([{"command": "fixture check", "outcome": "passed", "evidence": "fixture evidence"}]);
    match step {
        "missing" => return,
        "blocked" => result = json!({
            "phase": attempt["phase"],
            "id": attempt["id"],
            "status": "blocked",
            "reason": "Fixture verification could not run",
            "prerequisite": "Restore the fixture test host",
            "completed_work": [],
        }),
        "stale" => result["id"] = json!("00000000-0000-4000-8000-000000000000"),
        "malformed" => result["phase"] = Value::String(attempt["phase"].to_string()),
        "complete" => {}
        _ => unreachable!(),
    }
    let updated = log_source.replacen("\n---\n", &format!("\nphase_result: {result}\n---\n"), 1);
    assert_ne!(updated, log_source, "runner opened log frontmatter");
    fs::write(log, updated).unwrap();
}
