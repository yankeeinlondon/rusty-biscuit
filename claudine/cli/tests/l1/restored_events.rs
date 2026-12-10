use crate::common::{CliProcessFixture, stable_entry_times, strip_ansi, write};
use rstest::rstest;

#[rstest]
#[case("compose", "--model", "one", "model=two", "model")]
#[case("compose", "--provider", "goose", "agent=codex", "agent")]
#[case("inline-compose", "--model", "first", "model=second", "model")]
#[case("inline-compose", "--provider", "goose", "agent=codex", "agent")]
#[case("sequence", "--model", "first", "model=second", "model")]
#[case("sequence", "--provider", "goose", "agent=codex", "agent")]
fn selection_conflict_uses_the_active_entry(
    #[case] route: &str,
    #[case] option: &str,
    #[case] value: &str,
    #[case] setter: &str,
    #[case] property: &str,
    #[values(false, true)] dry_run: bool,
) {
    let fixture = CliProcessFixture::named("restored-selection-conflict");
    #[cfg(feature = "test-fixtures")]
    fixture.install_fake_provider("goose");
    // Goose is the prompt's own agent, so only the conflict stops a launch.
    write(&fixture.cwd().join("doc.md"), "---\nagent: goose\nprompt: Hello.\n---\nHello.\n");
    write(&fixture.cwd().join("flow.yaml"), "kind: sequence\nsequence:\n  - name: hello\n    prompt: ./doc.md\n");
    let file = if route == "sequence" { "flow.yaml" } else { "doc.md" };
    let marker = fixture.cwd().join("launches.txt");
    let mut command = fixture.command();
    command.env("PROVIDER_MARKER", &marker).args([route, file]);
    if dry_run {
        command.args(["--dry-run", "--json"]);
    }
    let output = command.args([option, value, setter]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));

    assert_eq!(output.status.code(), Some(2), "{stderr}");
    assert!(!marker.exists());
    if dry_run {
        assert!(stderr.is_empty(), "{stderr}");
        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let records = report["diagnostics"].as_array().unwrap();
        assert_eq!(records.len(), 2, "{report}");
        assert_eq!(records[1]["code"], "dm.check.not_checked", "{report}");
        let event = &records[0];
        assert_eq!(event["code"], "command/invalid-value", "{event}");
        assert_eq!(event["origin"], "caller", "{event}");
        assert_eq!(event["detail"]["option"], option, "{event}");
        assert_eq!(event["detail"]["property"], property, "{event}");
        assert_eq!(event["detail"]["reason"], "flag_setter_conflict", "{event}");
        return;
    }
    assert!(output.stdout.is_empty(), "{}", String::from_utf8_lossy(&output.stdout));
    assert_eq!(stderr.lines().filter(|line| line.trim_start().starts_with('■')).count(), 1, "one classified entry: {stderr}");
    assert_eq!(stderr.matches(&format!("■ Error: Invalid Command Argument: {option} (command/invalid-value)")).count(), 1, "{stderr}");
    assert!(stderr.contains(&format!("`{option}` and the `{property}` setter both choose the same input")), "{stderr}");
    assert_ne!(stable_entry_times(&stderr), stderr, "{stderr}");
    assert!(!stderr.contains("usage.invalid_argument"), "{stderr}");

    // The same prompt and flag without the conflicting setter reach the fake
    // provider, so the absent marker above is the conflict's doing.
    #[cfg(feature = "test-fixtures")]
    if (route, option) == ("compose", "--model") {
        let launched = fixture.command().env("PROVIDER_MARKER", &marker).args([route, file, option, value]).output().unwrap();
        assert_eq!(launched.status.code(), Some(0), "{}", strip_ansi(&String::from_utf8_lossy(&launched.stderr)));
        assert_eq!(std::fs::read_to_string(&marker).unwrap().lines().count(), 1, "one launch");
    }
}

#[cfg(feature = "test-fixtures")]
#[test]
fn wrapper_repo_refusal_keeps_the_discovery_failure() {
    let fixture = CliProcessFixture::named("restored-wrapper-repository-discovery");
    fixture.install_fake_provider("goose");
    std::fs::create_dir_all(fixture.cwd().join(".git/objects")).unwrap();
    std::fs::create_dir_all(fixture.cwd().join(".git/refs/heads")).unwrap();
    write(&fixture.cwd().join(".git/HEAD"), "ref: refs/heads/main\n");
    write(&fixture.cwd().join(".git/config"), "[core\n");
    let marker = fixture.cwd().join("launches.txt");

    let output = fixture.command().env("PROVIDER_MARKER", &marker)
        .args(["goose", "--repo", "hello"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(stderr.matches("(system/file/not-readable)").count(), 1, "{stderr}");
    assert!(stderr.contains("--repo requires startup repo detection"), "{stderr}");
    assert!(stderr.contains("config"), "{stderr}");
    assert!(!stderr.contains("internal.bug"), "{stderr}");
    assert!(!marker.exists());
}
