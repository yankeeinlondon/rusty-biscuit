//! F3/L1: a failed lifecycle action tells its causes apart through typed
//! facts, in the report and to the document's own `failure` handler.

use std::fs;

use crate::common::{CliProcessFixture, strip_ansi};

/// Runs `document` with `claudine compose --goose --yolo` in a repository
/// and returns the exit code with stdout and stderr, unwrapped.
fn run(name: &str, document: &str) -> (Option<i32>, String) {
    let fixture = CliProcessFixture::named(name);
    fixture.seed_user_config();
    // `--yolo` approves no command; the missing program's case needs a rule.
    crate::common::write_shell_permissions(fixture.home(), "exact claudine-no-such-program --x\n");
    fixture.initialize_repository();
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    fs::create_dir_all(fixture.workspace_path().join("o")).unwrap();
    fs::write(fixture.cwd().join("doc.md"), document).unwrap();
    let output = fixture
        .command()
        .args(["compose", "--goose", "--yolo", "doc.md"])
        .env("COLUMNS", "4000")
        .env("PROVIDER_MARKER", fixture.workspace_path().join("provider-launches"))
        .output()
        .expect("spawn claudine");
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    (output.status.code(), strip_ansi(&text))
}

/// A `failure` handler that prints the facts a document author can match.
const HANDLER: &str = "failure:\n  - stderr: \"HANDLER code={{ err.code }} reason={{ err.detail.reason || '-' }} cause={{ err.detail.action_failure || '-' }} rule={{ err.detail.reference_failure || '-' }} reference={{ err.detail.reference || '-' }} name={{ err.detail.name || '-' }} exit={{ err.detail.exit_code || '-' }} msg={{ err.message }}\"\n";

/// The handler's line and the whole output of a run whose `start` event is
/// `action`.
fn failed_start(name: &str, action: &str) -> (String, String) {
    let (code, text) = run(name, &format!("---\nstart:\n{action}{HANDLER}---\nBody.\n"));
    assert_ne!(code, Some(0), "{text}");
    let line = text.lines().find(|line| line.contains("HANDLER code=")).unwrap_or_else(|| panic!("no handler line: {text}")).to_string();
    (line, text)
}

#[test]
fn three_failed_actions_send_three_causes_and_three_sentences() {
    let (escape, escape_text) = failed_start("lfc-escape", "  - ensure_file: \"../o/x.md\"\n");
    assert!(escape.contains("code=lifecycle/failed reason=action_failed cause=file_reference rule=relative_tree_escape reference=../o/x.md"),
        "{escape}");
    assert!(escape.contains("cannot use the file reference `../o/x.md`."), "{escape}");
    // The message's second paragraph follows the handler's line.
    assert!(escape_text.contains("The reference leaves the file tree the run may reach."), "{escape_text}");
    // The resolver's own sentence names the candidate path it tried.
    assert!(!escape_text.contains("through candidate"), "{escape_text}");

    let (reserved, reserved_text) = failed_start("lfc-reserved", "  - set:\n      seq: 1\n");
    assert!(reserved.contains("code=lifecycle/failed reason=action_failed cause=reserved_key rule=- reference=- name=seq"), "{reserved}");
    assert!(reserved.contains("`set` cannot write `seq`: the program owns that name"), "{reserved}");
    assert!(!reserved_text.contains("is reserved and cannot be written"), "{reserved_text}");

    let (command, _) = failed_start("lfc-command", "  - shell: \"claudine-no-such-program --x\"\n");
    assert!(command.contains("code=shell/failed reason=execution_failed"), "{command}");
    // The shell starts and the program does not: POSIX `sh` reports 127,
    // `cmd.exe` reports 1.
    let missing_program_status = if cfg!(windows) { "exit=1 " } else { "exit=127 " };
    assert!(command.contains(missing_program_status), "{command}");
    assert!(command.contains("claudine-no-such-program --x"), "{command}");

    for line in [&escape, &reserved, &command] {
        assert!(!line.contains("could not complete") && !line.contains("could not be prepared"), "{line}");
    }
}
