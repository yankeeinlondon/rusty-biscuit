//! A sequence step launches its planned model when the document it runs names
//! none.
//!
//! The sequence plans one target per step before any step runs: from the
//! review screen, or, as here, from the sequence document's own `agent` and
//! `default-values.model`. Each launch then rebuilds its identity from the document it runs,
//! with `--model` first, the launched document's own `model:` next, and the
//! planned model as the fallback for a document that names none. These tests
//! run the shipped binary against a recording `claude` stub and read the
//! model each step's launch received.
//!
//! The review screen's own choices reach the same fallback; they are asserted
//! in a real terminal by `level2_sequence_review_screen`.

use std::fs;

use crate::common::{CliProcessFixture, write, write_executable};

/// Records each launch's `--model` argument, `MODEL`, and stdin, one
/// directory per launch.
fn install_recording_claude(fixture: &CliProcessFixture) {
    let record = fixture.workspace_path().join("record");
    fs::create_dir_all(&record).unwrap();
    write_executable(
        &fixture.bin_dir().join("claude"),
        &format!(
            "#!/bin/sh\n\
             d=$(/usr/bin/mktemp -d '{record}/launch.XXXXXX')\n\
             if [ -n \"${{MODEL+x}}\" ]; then printf '%s' \"$MODEL\" > \"$d/model_env\"; fi\n\
             prev=''\n\
             for arg in \"$@\"; do\n\
             \x20 if [ \"$prev\" = '--model' ]; then printf '%s' \"$arg\" > \"$d/model_arg\"; fi\n\
             \x20 prev=\"$arg\"\n\
             done\n\
             /bin/cat > \"$d/stdin\"\n\
             printf '%s\\n' '{{\"type\":\"result\",\"subtype\":\"success\",\"is_error\":false,\"result\":\"done\",\"session_id\":\"s\"}}'\n\
             exit 0\n",
            record = record.display(),
        ),
    );
}

/// `(step token, --model, MODEL)` for every launch, sorted by token.
fn launches(fixture: &CliProcessFixture) -> Vec<(String, Option<String>, Option<String>)> {
    let mut launches: Vec<_> = fs::read_dir(fixture.workspace_path().join("record"))
        .expect("record dir")
        .map(|entry| {
            let dir = entry.expect("record entry").path();
            let read = |name: &str| fs::read_to_string(dir.join(name)).ok();
            let stdin = read("stdin").unwrap_or_default();
            let token = ["BODY-STEP", "OWN-MODEL-STEP", "NO-MODEL-STEP"]
                .into_iter()
                .find(|token| stdin.contains(token))
                .unwrap_or_else(|| panic!("a launch carried no step token: {stdin}"))
                .to_string();
            (token, read("model_arg"), read("model_env"))
        })
        .collect();
    launches.sort();
    launches
}

fn stage(name: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.seed_user_config();
    install_recording_claude(&fixture);
    let cwd = fixture.cwd();
    write(&cwd.join("body.md"), "Token BODY-STEP.\n");
    write(&cwd.join("no-model.md"), "Token NO-MODEL-STEP.\n");
    write(
        &cwd.join("own-model.md"),
        "---\nmodel: own-model\n---\nToken OWN-MODEL-STEP.\n",
    );
    write(
        &cwd.join("seq.yaml"),
        "kind: sequence\n\
         agent: claude\n\
         default-values: {model: planned-model}\n\
         sequence:\n\
         \x20   - name: no-model\n\
         \x20     prompt: \"./no-model.md\"\n\
         \x20   - name: own-model\n\
         \x20     prompt: \"./own-model.md\"\n\
         \x20   - name: body\n\
         \x20     prompt: \"./body.md\"\n",
    );
    fixture
}

fn some(value: &str) -> Option<String> {
    Some(value.to_string())
}

#[test]
fn a_prompt_step_without_a_model_launches_the_planned_model() {
    let fixture = stage("sequence-planned-model");
    let output = fixture.command().args(["sequence", "seq.yaml"]).output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert_eq!(
        launches(&fixture),
        vec![
            ("BODY-STEP".into(), some("planned-model"), some("planned-model")),
            ("NO-MODEL-STEP".into(), some("planned-model"), some("planned-model")),
            ("OWN-MODEL-STEP".into(), some("own-model"), some("own-model")),
        ],
        "{text}"
    );
    assert!(!fixture.audio_spool().exists(), "lifecycle audio was published");
}

#[test]
fn a_data_model_flag_only_replaces_the_root_fallback() {
    let fixture = stage("sequence-planned-model-cli");
    let output = fixture
        .command()
        .args(["sequence", "--claude", "--model", "cli-model", "seq.yaml"])
        .output()
        .unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(output.status.code(), Some(0), "{text}");
    assert_eq!(
        launches(&fixture),
        vec![
            ("BODY-STEP".into(), some("cli-model"), some("cli-model")),
            ("NO-MODEL-STEP".into(), some("cli-model"), some("cli-model")),
            ("OWN-MODEL-STEP".into(), some("own-model"), some("own-model")),
        ],
        "{text}"
    );
}

#[rstest::rstest]
#[case::json("seq.json", r#"{"sequence":[{"name":"fallback","prompt":"no-model.md"},{"name":"own","prompt":"own-model.md"}]}"#)]
#[case::json5_list("seq.json5", "[{name: 'fallback', prompt: 'no-model.md'}, {name: 'own', prompt: 'own-model.md'},]")]
fn data_flags_project_into_json_roots_without_writing_them(
    #[case] file: &str,
    #[case] contents: &str,
) {
    let fixture = stage("sequence-data-flag-formats");
    let path = fixture.cwd().join(file);
    write(&path, contents);

    let output = fixture.command()
        .args(["sequence", file, "--claude", "--model", "cli-fallback"])
        .output().unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(launches(&fixture), vec![
        ("NO-MODEL-STEP".into(), some("cli-fallback"), some("cli-fallback")),
        ("OWN-MODEL-STEP".into(), some("own-model"), some("own-model")),
    ]);
    assert_eq!(fs::read_to_string(path).unwrap(), contents);
}

#[test]
fn sequence_proxy_targets_keep_the_data_fallback_and_their_own_model() {
    let fixture = stage("sequence-proxy-data-fallback");
    write(&fixture.cwd().join("seq.yaml"), "kind: sequence\nsequence:\n  - {name: fallback, prompt: fallback-router.md}\n  - {name: own, prompt: own-router.md}\n");
    write(&fixture.cwd().join("fallback-router.md"), "---\ninitialize:\n  - {proxy: './no-model.md'}\n---\nRouter.\n");
    write(&fixture.cwd().join("own-router.md"), "---\ninitialize:\n  - {proxy: './own-model.md'}\n---\nRouter.\n");

    let output = fixture.command()
        .args(["sequence", "--claude", "--model", "cli-fallback", "seq.yaml"])
        .output().unwrap();

    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(launches(&fixture), vec![
        ("NO-MODEL-STEP".into(), some("cli-fallback"), some("cli-fallback")),
        ("OWN-MODEL-STEP".into(), some("own-model"), some("own-model")),
    ]);
}

/// A Markdown root whose `initialize` rewrites `model`, calling a task with
/// no `with.model`, one with its own, and one that clears it.
fn stage_markdown_root_with_task_models(name: &str) -> CliProcessFixture {
    let fixture = stage(name);
    write(&fixture.cwd().join("seq.md"), "---\nagent: claude\ninitialize:\n  - set: {model: runtime-model}\nsequence: ./inner.yaml\n---\nBody.\n");
    write(&fixture.cwd().join("inner.yaml"), "kind: sequence\nsequence:\n  - name: body\n    prompt: body.md\n  - name: own\n    prompt: own-model.md\n    with: {model: with-model}\n  - name: cleared\n    prompt: no-model.md\n    with: {model: null}\n");
    fixture
}

/// A model flag on a Markdown root is an invocation setter: it outranks the
/// root's runtime write, a task's `with.model`, and a `with: {model: null}`.
#[test]
fn a_markdown_model_flag_survives_runtime_writes_and_outranks_task_inputs() {
    let fixture = stage_markdown_root_with_task_models("markdown-pinned-model");
    let output = fixture.command().args(["sequence", "seq.md", "--model", "cli-model"])
        .env("CLAUDE_MODEL", "env-model").output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(launches(&fixture), vec![
        ("BODY-STEP".into(), some("cli-model"), some("cli-model")),
        ("NO-MODEL-STEP".into(), some("cli-model"), some("cli-model")),
        ("OWN-MODEL-STEP".into(), some("cli-model"), some("cli-model")),
    ]);
}

/// With no invocation model, a task's `with.model` is explicit for its
/// document and `with: {model: null}` clears the key, leaving the
/// environment's model; so does the inherited runtime write, which the
/// environment outranks.
#[test]
fn task_model_inputs_decide_without_an_invocation_model() {
    let fixture = stage_markdown_root_with_task_models("markdown-task-model-inputs");
    let output = fixture.command().args(["sequence", "seq.md"])
        .env("CLAUDE_MODEL", "env-model").output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(launches(&fixture), vec![
        ("BODY-STEP".into(), some("env-model"), some("env-model")),
        ("NO-MODEL-STEP".into(), some("env-model"), some("env-model")),
        ("OWN-MODEL-STEP".into(), some("with-model"), some("with-model")),
    ]);
}

#[test]
fn a_configured_default_reaches_context_without_a_native_model_switch() {
    let fixture = stage("configured-model-context");
    write(&fixture.home().join(".claude/settings.json"), r#"{"model":"native-default"}"#);
    write(&fixture.cwd().join("body.md"), "---\nagent: claude\n---\nBODY-STEP {{ ctx.model }}.\n");
    let output = fixture.command().args(["compose", "body.md"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(stderr.contains("native-default") && stderr.contains("Tier 6"), "{stderr}");
    assert_eq!(launches(&fixture), vec![("BODY-STEP".into(), None, None)]);
    let launch = fs::read_dir(fixture.workspace_path().join("record")).unwrap().next().unwrap().unwrap();
    assert!(fs::read_to_string(launch.path().join("stdin")).unwrap().contains("BODY-STEP native-default"));
}

#[test]
fn a_native_model_tail_owns_child_argv_and_model_env() {
    let fixture = stage("native-model-tail");
    let args = ["compose", "--claude", "body.md", "--model", "caller-model", "--", "--model", "tail-model"];
    let output = fixture.command().args(args).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert_eq!(launches(&fixture), vec![("BODY-STEP".into(), some("tail-model"), some("tail-model"))]);
    assert!(stderr.contains("provider tail supplies its own model"), "{stderr}");
}

/// `--model` per task as the passive preview names it, sorted.
fn previewed_models(fixture: &CliProcessFixture, args: &[&str]) -> Vec<String> {
    let output = fixture.command().args(["sequence", "--dry-run", "--json"]).args(args).output().unwrap();
    let envelope: serde_json::Value = serde_json::from_slice(&output.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
    let mut models: Vec<String> = envelope["models"].as_array().unwrap().iter()
        .map(|row| row["model"].as_str().unwrap().to_string()).collect();
    models.sort();
    models
}

fn launched_models(fixture: &CliProcessFixture) -> Vec<String> {
    let mut models: Vec<String> = launches(fixture).into_iter().filter_map(|(_, model, _)| model).collect();
    models.sort();
    models
}

/// The preview names the model each task then launches with: a data
/// sequence's flag as the fallback beneath a document's own model, and a
/// Markdown root's flag as the invocation setter above every task input.
#[rstest::rstest]
#[case::data_flag(&["seq.yaml", "--claude", "--model", "cli-model"], &["cli-model", "cli-model", "own-model"])]
#[case::markdown_flag(&["seq.md", "--model", "cli-model"], &["cli-model", "cli-model", "cli-model"])]
fn the_preview_names_the_model_each_task_launches_with(#[case] args: &[&str], #[case] expected: &[&str]) {
    let fixture = stage_markdown_root_with_task_models("planned-model-preview");
    assert_eq!(previewed_models(&fixture, args), expected, "the preview");
    assert!(!fixture.workspace_path().join("record").read_dir().unwrap().any(|_| true), "the preview launched a provider");
    let output = fixture.command().arg("sequence").args(args).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(launched_models(&fixture), expected, "the launches");
}
