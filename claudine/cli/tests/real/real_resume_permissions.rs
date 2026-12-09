//! Opt-in real-provider checks that a resumed session keeps the permission
//! bypass its opener applied.
//!
//! The opening turn states a number and writes nothing. The document's
//! `success` check finds the result file missing and raises `error`, and the
//! `failure` handler resumes the same session once, asking for the number to be
//! written to a directory outside the launch workspace. Only a resumed launch
//! that still carries the bypass can perform that write.
//!
//! The session banner shows the first 12 characters of the session ID, so the
//! full ID comes from the provider's own transcript store: the one transcript
//! that holds this run's unique marker. See
//! `claudine/docs/research/providers/resume/{claude,codex}.md` for the stores.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tempfile::tempdir;

use crate::common;
use common::{init_git_repo, strip_ansi};

fn real_enabled() -> bool {
    std::env::var("CLAUDINE_CONTRACT_REAL").as_deref() == Ok("1")
}

struct Provider {
    agent: &'static str,
    binary: &'static str,
    /// Banner label, as `format_session_start` capitalizes the provider.
    label: &'static str,
    model: Option<&'static str>,
}

const CLAUDE: Provider = Provider { agent: "claude", binary: "claude", label: "Claude", model: Some("haiku") };
const CODEX: Provider = Provider { agent: "codex", binary: "codex", label: "Codex", model: None };

/// YAML single-quoted scalar: backslashes stay literal, so Windows paths survive.
fn yaml_single(value: &str) -> String {
    format!("'{}'", value.replace('\'', "''"))
}

fn document(provider: &Provider, out_file: &Path, marker: &str) -> String {
    let model = provider.model.map(|m| format!("model: {m}\n")).unwrap_or_default();
    format!(
        "---\n\
         agent: {agent}\n\
         {model}\
         yolo: true\n\
         out_file: {out_file}\n\
         success:\n\
         \x20 - when: \"!file_exists(out_file)\"\n\
         \x20   error: \"the number was not written\"\n\
         failure:\n\
         \x20 - when: \"err.code == 'lifecycle/failed' && err.detail.reason == 'authored_error'\"\n\
         \x20   then:\n\
         \x20     - resume:\n\
         \x20         message: \"Now write only the digits of the number you chose, with no newline or other text, to the file {{{{ out_file }}}}. Use a file-writing tool. Do not reply until the file exists.\"\n\
         \x20         max_attempts: 1\n\
         ---\n\
         Run marker {marker}. Choose a random 5-digit number and reply with exactly one line of the form `NUMBER: <digits>`. Do not use any tools and do not write any files in this turn.\n",
        agent = provider.agent,
        out_file = yaml_single(&out_file.to_string_lossy()),
    )
}

/// The first `NUMBER: ddddd` the agent printed.
fn stated_number(stdout: &str) -> Option<String> {
    stdout.match_indices("NUMBER:").find_map(|(at, tag)| {
        let digits: String =
            stdout[at + tag.len()..].trim_start().chars().take_while(char::is_ascii_digit).collect();
        (digits.len() == 5).then_some(digits)
    })
}

/// The short session IDs of every `<Label> session ID <id>` banner, in order.
fn banner_ids(output: &str, label: &str) -> Vec<String> {
    let needle = format!("{label} session ID ");
    output
        .lines()
        .filter_map(|line| line.split_once(&needle).map(|(_, rest)| rest))
        .filter_map(|rest| rest.split_whitespace().next().map(str::to_owned))
        .collect()
}

fn transcript_root(provider: &Provider) -> PathBuf {
    let home = dirs::home_dir().expect("home directory");
    match provider.agent {
        "claude" => std::env::var_os("CLAUDE_CONFIG_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.join(".claude"))
            .join("projects"),
        _ => std::env::var_os("CODEX_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".codex")).join("sessions"),
    }
}

fn jsonl_files_named(root: &Path, prefix: &str, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(root) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            jsonl_files_named(&path, prefix, found);
        } else if path.extension().is_some_and(|ext| ext == "jsonl")
            && path.file_name().is_some_and(|name| name.to_string_lossy().contains(prefix))
        {
            found.push(path);
        }
    }
}

/// The full session ID of the one transcript holding `marker`, and its text.
/// Claude names the file `<id>.jsonl`; Codex names it
/// `rollout-<timestamp>-<id>.jsonl`, with the UUID last.
fn transcript_for(provider: &Provider, short_id: &str, marker: &str) -> (String, String) {
    let mut candidates = Vec::new();
    jsonl_files_named(&transcript_root(provider), short_id, &mut candidates);
    let matching: Vec<(PathBuf, String)> = candidates
        .into_iter()
        .filter_map(|path| fs::read_to_string(&path).ok().map(|text| (path, text)))
        .filter(|(_, text)| text.contains(marker))
        .collect();
    assert_eq!(
        matching.len(),
        1,
        "expected exactly one {} transcript holding marker {marker} for session {short_id}: {:?}",
        provider.label,
        matching.iter().map(|(path, _)| path).collect::<Vec<_>>()
    );
    let (path, text) = matching.into_iter().next().unwrap();
    let stem = path.file_stem().unwrap().to_string_lossy().into_owned();
    let start = stem.find(short_id).expect("transcript name holds the short ID");
    (stem[start..].to_owned(), text)
}

fn run_resume_keeps_bypass(provider: &Provider) {
    if !real_enabled() {
        eprintln!("skipping real resume permissions (set CLAUDINE_CONTRACT_REAL=1 to run)");
        return;
    }
    if which::which(provider.binary).is_err() {
        eprintln!("skipping real resume permissions (`{}` is not on PATH)", provider.binary);
        return;
    }

    let root = tempdir().unwrap();
    let repo = root.path().join("repo");
    let out_dir = root.path().join("out");
    fs::create_dir_all(&repo).unwrap();
    fs::create_dir_all(&out_dir).unwrap();
    fs::write(repo.join("README.md"), "# Resume permission check\n").unwrap();
    if !init_git_repo(&repo) {
        eprintln!("skipping real resume permissions (`git init` unavailable)");
        return;
    }
    let out_file = out_dir.join("number.txt");
    let marker = format!(
        "resume-check-{}",
        root.path().file_name().unwrap().to_string_lossy().trim_start_matches('.').to_ascii_lowercase()
    );
    fs::write(repo.join("resume.md"), document(provider, &out_file, &marker)).unwrap();

    let version = std::process::Command::new(provider.binary)
        .arg("--version")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default();
    eprintln!("{} version: {version}", provider.binary);

    let output = assert_cmd::Command::cargo_bin("claudine")
        .unwrap()
        .current_dir(&repo)
        .env("NO_COLOR", "1")
        // An ambient `MODEL` (agent sessions often set one) outranks the
        // provider's own default; Codex refuses a Claude model name.
        .env_remove("MODEL")
        .args(["compose", "--no-interactive", "--yolo", "--timeout", "4m", "resume.md"])
        .timeout(Duration::from_secs(10 * 60))
        .output()
        .unwrap();
    let stdout = strip_ansi(&String::from_utf8_lossy(&output.stdout));
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    let context = format!("stdout:\n{stdout}\nstderr:\n{stderr}");

    assert!(output.status.success(), "{} run failed: {:?}\n{context}", provider.agent, output.status);
    let number = stated_number(&stdout).unwrap_or_else(|| panic!("no `NUMBER:` reply\n{context}"));
    let written = fs::read_to_string(&out_file)
        .unwrap_or_else(|error| panic!("{} did not write {}: {error}\n{context}", provider.agent, out_file.display()));
    assert_eq!(written.trim(), number, "the resumed turn wrote another number\n{context}");

    let banners = banner_ids(&format!("{stdout}\n{stderr}"), provider.label);
    assert_eq!(banners.len(), 2, "expected an opening and a resumed session banner\n{context}");
    assert_eq!(banners[0], banners[1], "the resume opened another session\n{context}");

    let (session_id, transcript) = transcript_for(provider, &banners[0], &marker);
    eprintln!("{} session {session_id} resumed and wrote {number}", provider.agent);
    assert!(session_id.len() > banners[0].len(), "the transcript names only the short ID {session_id}");
    assert!(transcript.contains(&format!("NUMBER: {number}")), "the transcript lacks the opening reply");
    assert!(transcript.contains("Now write only the digits"), "the transcript lacks the resumed turn");
}

#[test]
#[serial_test::serial]
fn real_claude_resume_keeps_permission_bypass() {
    run_resume_keeps_bypass(&CLAUDE);
}

#[test]
#[serial_test::serial]
fn real_codex_resume_keeps_permission_bypass() {
    run_resume_keeps_bypass(&CODEX);
}
