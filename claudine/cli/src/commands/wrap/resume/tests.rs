//! Resume argv assembly against the shipped profiles' [`ResumeSettings`].

use super::*;
use crate::commands::wrap::profile::profile_for_provider;

fn args(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| s.to_string()).collect()
}

fn profile(provider: Provider) -> &'static dyn WrapperProfile {
    profile_for_provider(provider).expect("every provider has a profile")
}

fn assemble(provider: Provider, entry: &[&str], base: &[&str], tail: &[&str]) -> Vec<String> {
    assemble_resume_args(profile(provider), args(entry), &args(base), &args(tail))
        .expect("no unsupported setting")
}

#[test]
fn carries_opencode_structured_stream_flags() {
    assert_eq!(
        assemble(
            Provider::OpenCode,
            &["run", "--session", "ses_123"],
            &["run", "--format", "json", "--print-logs", "--log-level", "info"],
            &[],
        ),
        args(&[
            "run", "--session", "ses_123", "--format", "json", "--print-logs", "--log-level", "info",
        ])
    );
}

/// A resumed Pi run keeps its structured interface and trust decision;
/// without them Pi reads the piped follow-up as a plain-text print run.
#[test]
fn carries_pi_mode_and_trust() {
    assert_eq!(
        assemble(
            Provider::Pi,
            &["--session-id", "abc"],
            &["--extension", "./x.ts", "--no-approve", "--mode", "rpc"],
            &[],
        ),
        args(&["--session-id", "abc", "--no-approve", "--mode", "rpc"])
    );
}

#[test]
fn does_not_duplicate_options_the_entrypoint_already_carries() {
    assert_eq!(
        assemble(
            Provider::Claude,
            &["-r", "s-1", "--print"],
            &["--print", "--verbose", "--output-format", "stream-json", "--print"],
            &[],
        ),
        args(&["-r", "s-1", "--print", "--verbose", "--output-format", "stream-json"])
    );
    assert_eq!(
        assemble(Provider::KimiCode, &["--resume", "s-1", "--wire"], &["--wire", "--yolo"], &[]),
        args(&["--resume", "s-1", "--wire", "--yolo"]),
        "Kimi's entrypoint keeps `--wire` once"
    );
}

/// The tail follows the entrypoint once, with its authored repetitions; only
/// Claudine's own injections are replayed, so a user `--json`/`--format` in
/// the tail is neither dropped nor doubled.
#[test]
fn appends_the_tail_once_and_replays_only_injections() {
    let tail = ["--add-dir", "a", "--add-dir", "a", "--json", "--format", "text"];
    let mut base = vec!["exec"];
    base.extend(tail);
    base.extend(["--output-last-message", "/tmp/last"]);
    assert_eq!(
        assemble(Provider::Codex, &["exec", "resume", "s-1"], &base, &tail),
        args(&[
            "exec", "resume", "s-1", "--add-dir", "a", "--add-dir", "a", "--json", "--format", "text",
            "--output-last-message", "/tmp/last",
        ])
    );
}

/// When Claudine injected the same flag the user also forwarded, the
/// injection is still replayed: both reached the fresh launch.
#[test]
fn an_injection_matching_a_tail_flag_is_still_replayed() {
    assert_eq!(
        assemble(Provider::Codex, &["exec", "resume", "s-1"], &["exec", "--json", "--json"], &["--json"]),
        args(&["exec", "resume", "s-1", "--json", "--json"])
    );
}

/// The tail is preferred at index zero when the caller supplied the
/// entrypoint itself, so an equal run among the injections is not taken.
#[test]
fn a_caller_supplied_entrypoint_puts_the_tail_at_index_zero() {
    assert_eq!(
        assemble(
            Provider::OpenCode,
            &["run", "--session", "s"],
            &["run", "--format", "json", "--format", "json"],
            &["run", "--format", "json"],
        ),
        args(&["run", "--session", "s", "run", "--format", "json", "--format", "json"])
    );
}

#[test]
fn a_tail_missing_from_the_base_reads_the_whole_base() {
    assert_eq!(
        assemble(Provider::Codex, &["resume"], &["--json"], &["-c", "x=y"]),
        args(&["resume", "-c", "x=y", "--json"])
    );
}

/// The defect: a resumed Claude session lost the bypass, permission mode,
/// and write grants its opening launch applied.
#[test]
fn claude_replays_permissions_grants_and_model() {
    assert_eq!(
        assemble(
            Provider::Claude,
            &["-r", "s-1", "--print"],
            &[
                "--dangerously-skip-permissions", "--print", "--permission-mode", "acceptEdits", "--add-dir", "/a",
                "--add-dir", "/b", "--model", "opus", "--print", "--verbose", "--output-format", "stream-json",
            ],
            &[],
        ),
        args(&[
            "-r", "s-1", "--print", "--dangerously-skip-permissions", "--permission-mode", "acceptEdits",
            "--add-dir", "/a", "--add-dir", "/b", "--model", "opus", "--verbose", "--output-format",
            "stream-json",
        ])
    );
}

/// A value is consumed with its option, so a model name or instruction text
/// that looks like a flag is never read as one.
#[test]
fn option_values_that_look_like_flags_stay_values() {
    let resumed = assemble(
        Provider::Claude,
        &["-r", "s-1", "--print"],
        &[
            "--system-prompt-snapshot", "off", "--model", "--dangerously-skip-permissions",
            "--append-system-prompt", "--print",
        ],
        &["--system-prompt-snapshot", "off"],
    );
    assert_eq!(
        resumed,
        args(&[
            "-r", "s-1", "--print", "--system-prompt-snapshot", "off", "--model",
            "--dangerously-skip-permissions", "--append-system-prompt", "--print",
        ])
    );
}

#[test]
fn attached_values_are_one_group() {
    assert_eq!(
        assemble(
            Provider::Gemini,
            &["--resume", "s-1"],
            &["--approval-mode=yolo", "--include-directories", "/d", "--output-format", "stream-json"],
            &[],
        ),
        args(&[
            "--resume", "s-1", "--approval-mode=yolo", "--include-directories", "/d", "--output-format",
            "stream-json",
        ])
    );
}

/// Claude records the system prompt with the conversation unless the caller
/// turns that off, explicitly or through `--bare`.
#[test]
fn claude_replays_its_system_prompt_only_when_unrecorded() {
    let base = ["--append-system-prompt-file", "/tmp/sp.md"];
    let entry = ["-r", "s-1", "--print"];
    let replays = |tail: &[&str]| {
        assemble(Provider::Claude, &entry, &[tail, &base[..]].concat(), tail)
            .iter()
            .any(|arg| arg == "--append-system-prompt-file")
    };
    assert!(!replays(&[]), "recorded by default");
    assert!(replays(&["--system-prompt-snapshot", "off"]));
    assert!(replays(&["--system-prompt-snapshot=off"]));
    assert!(replays(&["--bare"]));
    assert!(!replays(&["--bare", "--system-prompt-snapshot", "on"]));
}

/// Codex reads `--sandbox` and `--add-dir` ahead of `resume`, the rest after
/// the session selector and tail.
#[test]
fn codex_places_sandbox_and_grants_before_the_selector() {
    assert_eq!(
        assemble(
            Provider::Codex,
            &["exec", "resume", "s-1"],
            &[
                "exec", "--tail", "--dangerously-bypass-approvals-and-sandbox", "--sandbox", "workspace-write",
                "--add-dir", "/d", "--add-dir", "/e", "--model", "m", "-c", "developer_instructions=be brief",
                "--json", "--output-last-message", "/l",
            ],
            &["--tail"],
        ),
        args(&[
            "exec", "--sandbox", "workspace-write", "--add-dir", "/d", "--add-dir", "/e", "resume", "s-1",
            "--tail", "--dangerously-bypass-approvals-and-sandbox", "--model", "m", "-c",
            "developer_instructions=be brief", "--json", "--output-last-message", "/l",
        ])
    );
}

#[test]
fn goose_keeps_its_session_model_and_replays_append_instructions() {
    assert_eq!(
        assemble(
            Provider::Goose,
            &["run", "--resume", "--session-id", "s-1"],
            &["run", "--model", "gpt", "--system", "be brief"],
            &[],
        ),
        args(&["run", "--resume", "--session-id", "s-1", "--system", "be brief"])
    );
}

#[test]
fn kilo_replays_auto_without_bypass() {
    assert_eq!(
        assemble(
            Provider::Kilo,
            &["run", "--session", "s-1"],
            &["run", "--model", "m", "--auto", "--format", "json"],
            &[],
        ),
        args(&["run", "--session", "s-1", "--model", "m", "--auto", "--format", "json"])
    );
}

/// OpenCode's resume command cannot replace the system prompt; the refusal
/// names the setting and never its file.
#[test]
fn opencode_refuses_a_replacement_system_prompt_by_name() {
    let error = assemble_resume_args(
        profile(Provider::OpenCode),
        args(&["run", "--session", "s-1"]),
        &args(&["run", "--system", "/tmp/SENTINEL-prompt.md", "--format", "json"]),
        &[],
    )
    .unwrap_err();
    assert_eq!(error.provider, Provider::OpenCode);
    assert_eq!(error.settings, ["system_prompt"]);
    assert!(!error.to_string().contains("SENTINEL"), "{error}");
}
