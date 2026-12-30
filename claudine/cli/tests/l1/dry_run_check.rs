//! The passive document check (`commands/document_check.rs`) on `sequence`,
//! `compose`, and `inline-compose`: it reports every problem it finds on
//! stderr, previews what composed on stdout, runs no command, side effect, or
//! provider, writes nothing, and exits 2 when any finding is an error or a
//! warning. The JSON report replaces both outputs with one envelope on stdout.

use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::common::{CliProcessFixture, marks_in, strip_ansi};

struct Run {
    status: std::process::ExitStatus,
    stdout: String,
    stderr: String,
}

fn run(fixture: &CliProcessFixture, args: &[&str]) -> Run {
    let output = fixture.command().env("NO_COLOR", "1").args(args).output().unwrap();
    assert!(!fixture.audio_spool().exists());
    Run {
        status: output.status,
        stdout: strip_ansi(&String::from_utf8_lossy(&output.stdout)),
        stderr: crate::common::stable_entry_times(&strip_ansi(&String::from_utf8_lossy(&output.stderr))),
    }
}

/// The report's words on one line, without the entry gutter (`┃`), so an
/// expectation reads across wrapped and evidence lines alike.
fn prose(text: &str) -> String {
    crate::common::without_excerpts(text).split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A fixture holding `tests/fixtures/check/<name>/` in its launch directory.
fn check_fixture(name: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named("dry-run-check");
    copy_tree(&biscuit_test_harness::manifest_dir!().join("tests/fixtures/check").join(name), fixture.cwd());
    fixture
}

/// An executable named `binary` on the fixture's `PATH`, which the check
/// only looks up and never runs.
fn install_provider_binary(fixture: &CliProcessFixture, binary: &str) {
    let path = fixture.bin_dir().join(format!("{binary}{}", std::env::consts::EXE_SUFFIX));
    fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// `value` with the launch directory spelled `/work` and `/` separators, so a
/// JSON snapshot is the same on every host.
fn portable(value: &mut Value, launch: &[String]) {
    match value {
        Value::String(text) => {
            let mut normalized = text.clone();
            for prefix in launch {
                for spelling in [prefix.replace('/', "\\\\"), prefix.replace('/', "\\"), prefix.clone()] {
                    normalized = normalized.replace(&spelling, "/work");
                }
            }
            *text = normalized.replace("/work\\\\", "/work/").replace("/work\\", "/work/");
        }
        Value::Array(items) => items.iter_mut().for_each(|item| portable(item, launch)),
        Value::Object(map) => {
            if map.contains_key("at") { map.insert("at".into(), Value::String("[TIME]".into())); }
            map.values_mut().for_each(|item| portable(item, launch));
            if let Some(Value::String(path)) = map.get_mut("path")
                && path.starts_with("/work/")
            {
                *path = path.replace("\\\\", "/").replace('\\', "/");
            }
        },
        _ => {}
    }
}

#[test]
fn portable_snapshot_retains_all_fixture_path_components() {
    let mut detail = serde_json::json!({
        "path": r"C:\fixture\.claude\settings.json",
        "related": {"path": r"C:/fixture/.goose\config.yaml"},
        "reason": r"the value used a literal backslash: \name",
    });
    portable(&mut detail, &["C:/fixture".into()]);
    assert_eq!(detail["path"], "/work/.claude/settings.json");
    assert_eq!(detail["related"]["path"], "/work/.goose/config.yaml");
    assert_eq!(detail["reason"], r"the value used a literal backslash: \name");
}

fn launch_spellings(fixture: &CliProcessFixture) -> Vec<String> {
    let mut spellings = vec![fixture.cwd().to_string_lossy().replace('\\', "/")];
    if let Ok(canonical) = fixture.cwd().canonicalize() {
        let canonical = canonical.to_string_lossy().replace('\\', "/");
        spellings.push(canonical.trim_start_matches("//?/").to_string());
        spellings.push(canonical);
    }
    spellings.sort_by_key(|spelling| std::cmp::Reverse(spelling.len()));
    spellings
}

/// Run 1 of the motivating session: two misplaced selection keys and a
/// missing provider on `find`, and a task with no executable over a YAML
/// file. Every problem is reported, `find` is still previewed, and the run
/// exits 2.
#[test]
fn fleet_run1_reports_every_problem_and_previews_the_composable_task() {
    let fixture = check_fixture("fleet-run1");
    let run = run(&fixture, &["sequence", "renderers/_fleet.yaml", "--dry-run"]);
    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    insta::assert_snapshot!(run.stderr);
    assert!(run.stdout.contains("write a short overview to ./overview.md"), "stdout:\n{}", run.stdout);
    assert!(!has_standard_report(&run.stderr), "a dry run never prints the standard error report:\n{}", run.stderr);
}

/// Run 2: the missing prompt file no longer hides `find`'s findings, and the
/// JSON envelope carries the same findings as data.
#[test]
fn fleet_run2_names_the_missing_prompt_file_and_keeps_checking() {
    let fixture = check_fixture("fleet-run2");
    let human = run(&fixture, &["sequence", "renderers/_fleet.yaml", "--dry-run"]);
    assert_eq!(human.status.code(), Some(2), "stderr:\n{}", human.stderr);
    insta::assert_snapshot!("fleet_run2_human", human.stderr);

    let json = run(&fixture, &["sequence", "renderers/_fleet.yaml", "--dry-run", "--json"]);
    assert_eq!(json.status.code(), Some(2), "stderr:\n{}", json.stderr);
    assert!(json.stderr.is_empty(), "JSON mode prints nothing on stderr:\n{}", json.stderr);
    let mut envelope: Value = serde_json::from_str(&json.stdout).unwrap();
    assert_eq!(envelope["summary"], serde_json::json!({ "errors": 2, "warnings": 2, "info": 3 }));
    portable(&mut envelope, &launch_spellings(&fixture));
    insta::assert_json_snapshot!("fleet_run2_json", envelope);
}

/// The check continues past a task that fails: the third task is previewed
/// after the second names a missing file, and an unknown provider is an
/// error distinct from no provider at all.
#[test]
fn a_failed_task_does_not_stop_the_tasks_after_it() {
    let fixture = CliProcessFixture::named("dry-run-continue");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("one.md"), "first prompt\n").unwrap();
    fs::write(fixture.cwd().join("three.md"), "third prompt\n").unwrap();
    fs::write(
        fixture.cwd().join("seq.yaml"),
        "sequence:\n  - name: one\n    prompt: ./one.md\n    with: { agent: nosuch }\n  - name: two\n    prompt: ./two.md\n  - name: three\n    prompt: ./three.md\n    with: { agent: claude }\n",
    )
    .unwrap();
    let run = run(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("`nosuch` is not a provider Claudine knows"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("reference `./two.md` names no document"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("Previewed 2 of 3 tasks."), "stderr:\n{}", run.stderr);
    assert!(run.stdout.contains("first prompt") && run.stdout.contains("third prompt"), "stdout:\n{}", run.stdout);
}

/// A `shell:` task, a `side_effect:` task, and a prompt's frontmatter
/// command are shown as not checked and never run; with nothing else to
/// report the dry run exits 0.
#[test]
fn commands_and_side_effects_never_run() {
    let fixture = CliProcessFixture::named("dry-run-effects");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("prompt.md"), "---\nagent: claude\nstamp: $(touch shell-marker)\n---\nstamp {{ stamp }}\n")
        .unwrap();
    fs::write(
        fixture.cwd().join("seq.yaml"),
        "kind: sequence\nsequence:\n  - name: run\n    shell: \"touch task-marker\"\n  - name: write\n    side_effect: { append_line: [effect-marker, a] }\n  - name: ask\n    prompt: ./prompt.md\n",
    )
    .unwrap();
    let run = run(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
    assert_eq!(run.status.code(), Some(0), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("not checked: command (a dry run runs no commands)"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("not checked: side effect (a dry run dispatches no side effects)"), "stderr:\n{}", run.stderr);
    let report = prose(&run.stderr);
    assert!(
        report.contains("not checked: frontmatter value (needs the output of `touch shell-marker`, which a dry run does not run)"),
        "stderr:\n{}",
        run.stderr
    );
    assert!(report.contains("not checked: interpolation (reads `stamp`, which is not known until the document runs)"), "stderr:\n{}", run.stderr);
    assert!(run.stderr.contains("Previewed 1 of 3 tasks."), "stderr:\n{}", run.stderr);
    assert_eq!(run.stdout.trim(), "stamp {{ stamp }} [not evaluated in a dry run]");
    for marker in ["shell-marker", "task-marker", "effect-marker"] {
        assert!(!fixture.cwd().join(marker).exists(), "{marker} was created");
    }
}

/// A dry run with no configuration creates none: no `~/.darkmatter.yaml`,
/// no `~/.claudine/`, and nothing in the launch directory.
#[test]
fn a_dry_run_creates_no_configuration() {
    let fixture = check_fixture("fleet-run1").without_darkmatter_config();
    let before: Vec<_> = fs::read_dir(fixture.cwd()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    let run = run(&fixture, &["sequence", "renderers/_fleet.yaml", "--dry-run"]);
    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    assert_eq!(fs::read_dir(fixture.home()).unwrap().count(), 0, "the home directory is untouched");
    let after: Vec<_> = fs::read_dir(fixture.cwd()).unwrap().map(|entry| entry.unwrap().file_name()).collect();
    assert_eq!(before, after);
}

/// `compose` checks one document: an installed provider and a composable
/// body exit 0 with the preview on stdout; a provider not on `PATH` and
/// OpenCode without a model are errors.
mod compose_checks_the_provider_and_its_model_requirement {
    use super::*;

    fn fixture(name: &str) -> CliProcessFixture {
        let fixture = CliProcessFixture::named(name);
        fs::write(fixture.cwd().join("doc.md"), "---\nagent: claude\n---\nHello {{ who }}\n").unwrap();
        fixture
    }

    #[test]
    fn a_provider_not_on_path_is_an_error() {
        let fixture = fixture("dry-run-compose-missing");
        let missing = run(&fixture, &["compose", "doc.md", "who=world", "--dry-run"]);
        assert_eq!(missing.status.code(), Some(2), "stderr:\n{}", missing.stderr);
        assert!(prose(&missing.stderr).contains("provider is not installed: `claude` is not on `PATH`"), "stderr:\n{}", missing.stderr);
    }

    #[test]
    fn an_installed_provider_previews_the_body() {
        let fixture = fixture("dry-run-compose-clean");
        install_provider_binary(&fixture, "claude");
        let clean = run(&fixture, &["compose", "doc.md", "who=world", "--dry-run"]);
        assert_eq!(clean.status.code(), Some(0), "stderr:\n{}", clean.stderr);
        assert_eq!(clean.stdout.trim(), "Hello world");
        assert!(clean.stderr.contains("Dry run found 0 errors and 0 warnings; 0 checks not run. Previewed 1 of 1 task."));
    }

    #[test]
    fn opencode_without_a_model_is_an_error() {
        let fixture = fixture("dry-run-compose-model");
        install_provider_binary(&fixture, "claude");
        install_provider_binary(&fixture, "opencode");
        let model = fixture
            .command()
            .env("NO_COLOR", "1")
            .env_remove("OPENCODE_MODEL")
            .env_remove("MODEL")
            .args(["compose", "doc.md", "who=world", "--dry-run", "--provider", "opencode"])
            .output()
            .unwrap();
        let stderr = strip_ansi(&String::from_utf8_lossy(&model.stderr));
        assert_eq!(model.status.code(), Some(2), "stderr:\n{stderr}");
        assert!(prose(&stderr).contains("(agent/missing)") && prose(&stderr).contains("OpenCode needs a model in a non-interactive run"), "stderr:\n{stderr}");
    }
}

/// A transcluded file whose frontmatter does not parse stops a real run at
/// its approval discovery, before composition could replace it with a
/// notice and warn, so the dry run reports that one refusal, at the part,
/// and no composition warning beside it; the same document with a valid
/// part is the control ([`a_valid_transcluded_part_is_a_clean_report`]).
#[test]
fn a_transcluded_part_that_does_not_parse_stops_the_run_before_it_composes() {
    let fixture = transclusion_fixture("dry-run-unparsed-transclusion");
    fs::write(fixture.cwd().join("part.md"), "---\ntitle: [unclosed\n---\npart text\n").unwrap();
    let human = run(&fixture, &["compose", "doc.md", "--dry-run"]);
    assert_eq!(human.status.code(), Some(2), "stderr:\n{}", human.stderr);
    assert!(prose(&human.stderr).contains("(frontmatter/malformed)") && human.stderr.contains("part.md"), "stderr:\n{}", human.stderr);
    assert!(human.stderr.contains("Dry run found 1 error and 0 warnings"), "stderr:\n{}", human.stderr);

    let json = run(&fixture, &["compose", "doc.md", "--dry-run", "--json"]);
    assert_eq!(json.status.code(), Some(2), "stdout:\n{}", json.stdout);
    let envelope: Value = serde_json::from_str(&json.stdout).unwrap();
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{}", json.stdout);
    assert_eq!(diagnostics[0]["severity"], "error", "{}", json.stdout);
    assert_eq!(diagnostics[0]["code"], "frontmatter/malformed", "{}", json.stdout);
    assert!(diagnostics[0]["location"]["file"].as_str().unwrap().ends_with("part.md"), "{}", json.stdout);
    assert_eq!((&diagnostics[0]["location"]["line"], &diagnostics[0]["location"]["column"]), (&Value::from(3), &Value::from(1)), "{}", json.stdout);

    let real = run(&fixture, &["compose", "doc.md"]);
    assert_eq!(real.status.code(), Some(1), "stderr:\n{}", real.stderr);
    assert!(real.stderr.contains("■ Error:") && real.stderr.contains("(frontmatter/malformed)"), "stderr:\n{}", real.stderr);
}

/// The control of [`a_transcluded_part_that_does_not_parse_stops_the_run_before_it_composes`]: a
/// part that parses is transcluded and the report is clean.
#[test]
fn a_valid_transcluded_part_is_a_clean_report() {
    let fixture = transclusion_fixture("dry-run-tolerated-transclusion-control");
    fs::write(fixture.cwd().join("part.md"), "part text\n").unwrap();
    let control = run(&fixture, &["compose", "doc.md", "--dry-run"]);
    assert_eq!(control.status.code(), Some(0), "stderr:\n{}", control.stderr);
    assert!(control.stdout.contains("part text"), "stdout:\n{}", control.stdout);
    assert!(control.stderr.contains("Dry run found 0 errors and 0 warnings"), "stderr:\n{}", control.stderr);
}

/// A fixture whose `doc.md` transcludes `part.md`, which the caller writes.
fn transclusion_fixture(name: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("doc.md"), "---\nagent: claude\n---\n# Doc\n\n::file part.md\n\nbody\n").unwrap();
    fixture
}

/// `inline-compose --dry-run` leaves the input file byte-for-byte intact.
#[test]
fn inline_compose_dry_run_leaves_the_file_intact() {
    let fixture = CliProcessFixture::named("dry-run-inline");
    install_provider_binary(&fixture, "claude");
    let text = "---\nagent: claude\nprompt: Summarize this\n---\nBody\n";
    fs::write(fixture.cwd().join("doc.md"), text).unwrap();
    let run = run(&fixture, &["inline-compose", "doc.md", "--dry-run"]);
    assert_eq!(run.status.code(), Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(fs::read_to_string(fixture.cwd().join("doc.md")).unwrap(), text);
}

/// A root document that does not exist is a finding in the report, not the
/// standard error report.
#[test]
fn a_missing_root_document_is_a_finding() {
    let fixture = CliProcessFixture::named("dry-run-missing-root");
    let run = run(&fixture, &["sequence", "nope.md", "--dry-run", "--json"]);
    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    let envelope: Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(envelope["diagnostics"][0]["code"], "parameters/missing-file");
    assert_eq!(envelope["outcome"], "failure");
    assert_eq!(unchecked_rows(&envelope).len(), 1, "{envelope:#}");
    assert!(unchecked_rows(&envelope)[0]["message"].as_str().unwrap().starts_with("not checked: tasks ("));
}

/// `--dry-run-shell` is refused by the passive check in every position on
/// every document command, with no report and nothing run.
#[test]
fn dry_run_shell_is_refused_by_the_passive_check() {
    let fixture = CliProcessFixture::named("dry-run-shell-removed");
    fs::write(fixture.cwd().join("seq.yaml"), "kind: sequence\nsequence:\n  - name: a\n    shell: \"touch marker\"\n").unwrap();
    for command in ["sequence", "compose", "inline-compose"] {
        for args in [
            vec![command, "--dry-run-shell", "--dry-run", "seq.yaml"],
            vec![command, "seq.yaml", "--dry-run", "--dry-run-shell"],
        ] {
            let run = run(&fixture, &args);
            assert_eq!(run.status.code(), Some(2), "{args:?}: stderr:\n{}", run.stderr);
            assert!(run.stderr.contains("`--dry-run-shell` was removed"), "{args:?}: stderr:\n{}", run.stderr);
            assert!(run.stdout.is_empty(), "{args:?}: stdout:\n{}", run.stdout);
            assert!(!run.stderr.contains("Dry run of"), "{args:?}");
        }
    }
    assert!(!fixture.cwd().join("marker").exists());
}

/// The shipped schemas' key findings on the root as authored: a removed key
/// on the root, a group, or a leg is an error with its replacement, once per
/// key; a misspelled group key gets its did-you-mean; a near-miss step key
/// is a warning; `agent` (reported on its own) and `group.fail_fast` (legal)
/// get no schema finding.
#[test]
fn removed_unknown_and_near_miss_keys_are_findings_with_their_hints() {
    let fixture = CliProcessFixture::named("dry-run-schema-keys");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("ask.md"), "ask\n").unwrap();
    fs::write(
        fixture.cwd().join("seq.yaml"),
        "kind: sequence\nfail_fast: null\nsequence:\n  - name: ask\n    promt: ./other.md\n    prompt: ./ask.md\n    wth: {}\n    agent: claude\n  - name: checks\n    group:\n      fail_fast: false\n      execution: parallel\n      max_paralel: 2\n      tasks:\n        - name: lint\n          shell: just lint\n          teardown: ./clean.md\n",
    )
    .unwrap();
    let run = run(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
    let stderr = prose(&run.stderr);
    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    for expected in [
        "`/fail_fast` has been removed from this schema",
        "set fail_fast on a group object",
        "omit execution; use a nested sequence for ordered work",
        "use a group's `finalize:`; wrap a single task in a group of one",
        "Did you mean: - `max_parallel`",
        "`/sequence/0/wth` is not a declared key, so its value is kept as plain data",
        "Did you mean: - `with`",
    ] {
        assert!(stderr.contains(expected), "{expected:?} in stderr:\n{}", run.stderr);
    }
    assert_eq!(stderr.matches("`/fail_fast` has been removed from this schema").count(), 1, "stderr:\n{}", run.stderr);
    assert!(!stderr.contains("key `agent`"), "`agent` has its own finding: {}", run.stderr);
    assert!(!stderr.contains("key `promt`"), "the prompt slot is occupied: {}", run.stderr);
}

/// A formal YAML sequence file is judged by its kind's definition.
#[test]
fn a_formal_sequence_files_removed_root_key_is_a_finding() {
    let fixture = CliProcessFixture::named("dry-run-schema-keys-yaml");
    fs::write(fixture.cwd().join("seq.yaml"), "kind: sequence\nfail_fast: true\nsequence:\n  - name: run\n    shell: just test\n")
        .unwrap();
    let run = run(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
    let stderr = prose(&run.stderr);
    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    assert!(stderr.contains("`/fail_fast` has been removed from this schema"), "stderr:\n{}", run.stderr);
    assert!(stderr.contains("set fail_fast on a group object"), "stderr:\n{}", run.stderr);
}

fn malformed_sequence_sources() -> CliProcessFixture {
    let fixture = CliProcessFixture::named("dry-run-loaders");
    install_provider_binary(&fixture, "claude");
    let files = [
        ("child.yaml", "kind: sequence\nsequence:\n  - name: a\n    name: b\n    prompt: ./ok.md\n"),
        ("rows.json5", "[{name: 'a'}] xx\n"),
        ("rows.jsonl", "{\"name\": \"a\"}\n\n{\"name\": \"b\", \"name\": \"c\"}\n"),
        ("child.md", "---\nkind: sequence\nsequence:\n  - name: a\n    name: b\n---\n"),
        ("ok.md", "the control prompt\n"),
    ];
    for (name, text) in files {
        fs::write(fixture.cwd().join(name), text).unwrap();
    }
    fs::write(
        fixture.cwd().join("seq.yaml"),
        "kind: sequence\nagent: claude\nsequence:\n  - name: yaml\n    sequence: ./child.yaml\n  - name: json5\n    sequence: ./rows.json5\n  - name: jsonl\n    sequence: ./rows.jsonl\n  - name: markdown\n    sequence: ./child.md\n  - name: mark\n    shell: touch marker\n  - name: tail\n    prompt: ./ok.md\n",
    )
    .unwrap();
    fixture
}

/// Each parse failure identifies its source, and the healthy tail still previews.
#[test]
fn malformed_sources_leave_the_healthy_task_previewable() {
    let fixture = malformed_sequence_sources();
    let human = run(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
    let stderr = prose(&human.stderr);
    assert_eq!(human.status.code(), Some(2), "stderr:\n{}", human.stderr);
    assert_eq!(stderr.matches("(frontmatter/malformed)").count(), 4, "{}", human.stderr);
    assert!(!stderr.contains("(internal/bug)"), "{}", human.stderr);
    for expected in [
        "The file is not valid YAML",
        "duplicate entry with key \"name\"",
        "child.yaml",
        "The file is not valid JSON or JSON5",
        "rows.json5",
        "The key `name` appears twice in the top-level object",
        "rows.jsonl",
        "child.md",
        "Previewed 1 of 2 tasks.",
    ] {
        assert!(stderr.contains(expected), "{expected:?} in stderr:\n{}", human.stderr);
    }
    assert!(!stderr.contains(" column ") && !stderr.contains("(char "), "{}", human.stderr);
    // Each parser's coordinate is marked in the file's own frame (`child.md`'s
    // frontmatter starts on line 2).
    for at in ["child.yaml:3:5", "rows.json5:1:15", "rows.jsonl:3:23", "child.md:4:5"] {
        assert!(marks_in(fixture.cwd(), &human.stderr, at), "`{at}` is marked:\n{}", human.stderr);
    }
    assert!(human.stdout.contains("the control prompt"), "stdout:\n{}", human.stdout);
    assert!(!fixture.cwd().join("marker").exists(), "a dry run runs no command");
}

#[test]
fn malformed_sources_keep_their_loader_coordinates_in_json() {
    let fixture = malformed_sequence_sources();
    let json = run(&fixture, &["sequence", "seq.yaml", "--dry-run", "--json"]);
    assert_eq!(json.status.code(), Some(2), "{}", json.stdout);
    let envelope: Value = serde_json::from_str(&json.stdout).unwrap();
    let located: Vec<(String, Value, Value)> = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| diagnostic["severity"] == "error")
        .map(|diagnostic| {
            let source = &diagnostic["location"];
            let file = source["file"].as_str().unwrap().rsplit(['/', '\\']).next().unwrap().to_string();
            (file, source["line"].clone(), source["column"].clone())
        })
        .collect();
    let expected: Vec<(String, Value, Value)> =
        [("child.yaml", 3, 5), ("rows.json5", 1, 15), ("rows.jsonl", 3, 23), ("child.md", 4, 5)]
            .into_iter()
            .map(|(file, line, column)| (file.to_string(), Value::from(line), Value::from(column)))
            .collect();
    assert_eq!(located, expected, "{}", json.stdout);
    assert!(!fixture.cwd().join("marker").exists(), "a dry run runs no command");
}

/// R1-F10.3: an executable reference that is not a non-empty file reference
/// (a number, an empty string) is located at the value the task wrote, for
/// each executable; the valid control is still previewed.
#[test]
fn a_malformed_executable_reference_is_located_at_its_value() {
    let fixture = CliProcessFixture::named("dry-run-reference-values");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("ok.md"), "the control prompt\n").unwrap();
    fs::write(
        fixture.cwd().join("seq.yaml"),
        "kind: sequence\nagent: claude\nsequence:\n  - name: number\n    prompt: 42\n  - name: empty\n    prompt: \"\"\n  - name: task\n    task: \"\"\n  - name: group\n    group: 3\n  - name: sequence\n    sequence: \"\"\n  - name: tail\n    prompt: ./ok.md\n",
    )
    .unwrap();
    let json = run(&fixture, &["sequence", "seq.yaml", "--dry-run", "--json"]);
    assert_eq!(json.status.code(), Some(2), "{}", json.stdout);
    let envelope: Value = serde_json::from_str(&json.stdout).unwrap();
    let located: Vec<(Value, Value)> = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|diagnostic| diagnostic["severity"] == "error")
        .map(|diagnostic| (diagnostic["location"]["line"].clone(), diagnostic["location"]["column"].clone()))
        .collect();
    let expected: Vec<(Value, Value)> =
        [(5, 13), (7, 13), (9, 11), (11, 12), (13, 15)].into_iter().map(|(line, column)| (line.into(), column.into())).collect();
    assert_eq!(located, expected, "{}", json.stdout);
}

/// A root list read from a referenced formal document, a referenced data
/// file, or a `{{ … }}` value: its middle row declares two executables and
/// is reported at its own place, and both siblings are still previewed.
mod a_bad_row_in_a_root_source_leaves_its_siblings_previewed {
    use super::*;

    const ROWS: &str = "- name: one\n  prompt: ./one.md\n- name: two\n  shell: touch marker\n  prompt: ./one.md\n- name: three\n  prompt: ./three.md\n";

    /// `ROWS` as the list under `key`.
    fn under(key: &str) -> String {
        format!("{key}:\n{}", ROWS.lines().map(|line| format!("  {line}\n")).collect::<String>())
    }

    #[test]
    fn formal() {
        assert_route("formal", "sequence: ./child.yaml\n", "sequence[1]", Some("child.yaml:5:5"));
    }

    // A selected data row resolves from the root, and is located in the
    // data file that wrote it.
    #[test]
    fn data() {
        assert_route("data", "sequence: ./rows.yaml\n", "[1]", Some("rows.yaml:3:3"));
    }

    // Rows an expression computed have no proven place of their own.
    #[test]
    fn expression() {
        assert_route("expression", &format!("sequence: \"{{{{ rows }}}}\"\n{}", under("rows")), "sequence", None);
    }

    fn assert_route(route: &str, root: &str, property: &str, at: Option<&str>) {
        let fixture = CliProcessFixture::named(&format!("dry-run-root-sources-{route}"));
        install_provider_binary(&fixture, "claude");
        fs::write(fixture.cwd().join("one.md"), "first prompt\n").unwrap();
        fs::write(fixture.cwd().join("three.md"), "third prompt\n").unwrap();
        fs::write(fixture.cwd().join("child.yaml"), format!("kind: sequence\n{}", under("sequence"))).unwrap();
        fs::write(fixture.cwd().join("rows.yaml"), ROWS).unwrap();
        fs::write(fixture.cwd().join("seq.yaml"), format!("agent: claude\n{root}")).unwrap();
        let run = run(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
        let stderr = prose(&run.stderr);
        assert_eq!(run.status.code(), Some(2), "{route} stderr:\n{}", run.stderr);
        for expected in [
            format!("task two ({property})"),
            "This task declares more than one executable: shell, prompt.".to_string(),
            "Keep one, and move each of the others into a task of its own.".to_string(),
            "Previewed 2 of 3 tasks.".to_string(),
        ] {
            assert!(stderr.contains(&expected), "{route}: {expected:?} in stderr:\n{}", run.stderr);
        }
        match at {
            Some(at) => assert!(marks_in(fixture.cwd(), &run.stderr, at), "{route}: `{at}` is marked:\n{}", run.stderr),
            None => assert!(stderr.contains("seq.yaml") && !run.stderr.contains('▶'), "{route} invented a position:\n{}", run.stderr),
        }
        assert!(run.stdout.contains("first prompt") && run.stdout.contains("third prompt"), "{route} stdout:\n{}", run.stdout);
        assert!(!fixture.cwd().join("marker").exists(), "a dry run runs no command");
    }
}

/// Each occurrence of a referenced sequence is its own subject, labeled by
/// the task that references it, and a missing eager input is one
/// `parameters/missing` row under its task.
#[test]
fn nested_occurrences_and_missing_inputs_are_reported_under_their_task() {
    let fixture = CliProcessFixture::named("dry-run-occurrences");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("needs.md"), "---\n$schema:\n  topic: \"string(required; eager)\"\n---\nAbout {{ topic }}\n").unwrap();
    fs::write(fixture.cwd().join("child.yaml"), "kind: sequence\nsequence:\n  - name: inner\n    prompt: ./gone.md\n").unwrap();
    fs::write(
        fixture.cwd().join("seq.yaml"),
        "kind: sequence\nagent: claude\nsequence:\n  - name: first\n    sequence: ./child.yaml\n  - name: again\n    sequence: ./child.yaml\n  - name: need\n    prompt: ./needs.md\n",
    )
    .unwrap();
    let run = run(&fixture, &["sequence", "seq.yaml", "--dry-run", "--json"]);
    assert_eq!(run.status.code(), Some(2), "stdout:\n{}", run.stdout);
    let report: Value = serde_json::from_str(&run.stdout).unwrap();
    let diagnostics = report["diagnostics"].as_array().unwrap();
    let trail = |diagnostic: &Value| -> Vec<String> {
        diagnostic["trail"].as_array().unwrap().iter().map(|frame| format!("{} {}", frame["frame"].as_str().unwrap(), frame["label"].as_str().unwrap())).collect()
    };
    let missing: Vec<_> = diagnostics.iter().filter(|diagnostic| diagnostic["code"] == "sequence/missing-file").map(trail).collect();
    assert_eq!(missing, [["sequence first", "task inner"], ["sequence again", "task inner"]], "one finding per occurrence:\n{}", run.stdout);
    let inputs: Vec<_> = diagnostics.iter().filter(|diagnostic| diagnostic["code"] == "parameters/missing").map(trail).collect();
    assert_eq!(inputs, [["task need"]], "{}", run.stdout);
}

/// A single-pass lifecycle literal that nests a span is refused before any
/// provider starts: for a sequence's referenced prompt at its task, and for
/// the document `compose` runs.
#[test]
fn a_nested_lifecycle_literal_is_a_finding() {
    let fixture = CliProcessFixture::named("dry-run-nested-literal");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("ok.md"), "---\nagent: claude\n---\nfine\n").unwrap();
    fs::write(fixture.cwd().join("bad.md"), "---\nagent: claude\nsuccess:\n    say: \"{{ ok ? 'done in {{area}}' : 'failed' }}\"\n---\nBody\n").unwrap();
    fs::write(fixture.cwd().join("seq.yaml"), "kind: sequence\nsequence:\n  - name: fine\n    prompt: ./ok.md\n  - name: nested\n    prompt: ./bad.md\n").unwrap();
    for args in [&["sequence", "seq.yaml", "--dry-run"][..], &["compose", "bad.md", "--dry-run"][..]] {
        let run = run(&fixture, args);
        let stderr = prose(&run.stderr);
        assert_eq!(run.status.code(), Some(2), "{args:?}; stderr:\n{}", run.stderr);
        assert!(stderr.contains("Expression Not Allowed Here: success.say.text"), "{args:?}; stderr:\n{}", run.stderr);
        assert!(stderr.contains("`{{area}}` sits inside the quoted string `'done in {{area}}'`, where it is literal text"), "{args:?}; stderr:\n{}", run.stderr);
    }
}

/// A renamed lifecycle event in the document `compose` runs is refused, as
/// its preparation refuses it.
#[test]
fn compose_reports_a_renamed_lifecycle_event() {
    let fixture = CliProcessFixture::named("dry-run-renamed-event");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("doc.md"), "---\nagent: claude\ncomposed:\n    - info: \"ready\"\n---\nBody.\n").unwrap();
    let run = run(&fixture, &["compose", "doc.md", "--dry-run"]);
    let stderr = prose(&run.stderr);
    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    assert!(stderr.contains("This host names the `composed` event `start`. Write `start:` instead."), "stderr:\n{}", run.stderr);
}

/// A setter naming a sequence declaration is refused before the list is
/// read, as a real run refuses it.
#[test]
fn a_setter_naming_a_declaration_is_a_finding() {
    let fixture = CliProcessFixture::named("dry-run-declaration-setter");
    fs::write(fixture.cwd().join("seq.yaml"), "sequence:\n  - name: run\n    shell: just test\n").unwrap();
    let run = run(&fixture, &["sequence", "seq.yaml", "--dry-run", "template={}"]);
    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    assert!(prose(&run.stderr).contains("template"), "stderr:\n{}", run.stderr);
}

/// Arguments the check cannot read leave every document check `not checked`
/// rather than skipping them silently.
#[test]
fn unreadable_arguments_leave_the_document_not_checked() {
    let fixture = CliProcessFixture::named("dry-run-unreadable-arguments");
    fs::write(fixture.cwd().join("seq.yaml"), "sequence:\n  - name: run\n    shell: touch marker\n").unwrap();
    let run = run(&fixture, &["sequence", "seq.yaml", "--dry-run", "--json", "--set", "[1]"]);
    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    let envelope: Value = serde_json::from_str(&run.stdout).unwrap();
    let rows = envelope["diagnostics"].as_array().unwrap();
    let codes: Vec<&str> = rows.iter().map(|row| row["code"].as_str().unwrap()).collect();
    assert_eq!(codes, ["command/invalid-type", "dm.check.not_checked"], "{envelope:#}");
    assert_eq!(rows[0]["origin"], "caller", "{envelope:#}");
    assert_eq!(rows[0]["detail"]["option"], "--set", "{envelope:#}");
    assert_eq!(rows[0]["detail"]["expected_type"], "object", "{envelope:#}");
    assert_eq!(rows[0]["detail"]["actual_type"], "array", "{envelope:#}");
    assert_eq!(rows[1]["message"], "not checked: document (the caller's arguments could not be read)", "{envelope:#}");
    assert!(!fixture.cwd().join("marker").exists(), "unreadable arguments must not launch a task");

    let control = self::run(&fixture, &["sequence", "seq.yaml", "--dry-run", "--json", "--set", "{\"x\": 1}"]);
    assert_eq!(control.status.code(), Some(0), "stderr:\n{}", control.stderr);
    assert!(control.stderr.is_empty(), "stderr:\n{}", control.stderr);
    let envelope: Value = serde_json::from_str(&control.stdout).unwrap();
    let [row] = envelope["diagnostics"].as_array().unwrap().as_slice() else { panic!("{envelope:#}") };
    assert_eq!(row["code"], "dm.check.not_checked", "{envelope:#}");
    assert_eq!(row["message"], "not checked: command (a dry run runs no commands)", "{envelope:#}");
    assert!(!fixture.cwd().join("marker").exists(), "a dry run runs no command");
}

/// Every file under `dir`, relative to it, sorted.
fn files_under(dir: &Path) -> Vec<String> {
    fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(root, &path, out);
            } else {
                out.push(path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

/// The preview composes what it can and leaves what needs an effect as
/// written and marked: a command value and the spans that read it, a body
/// `::shell`, a `::block` whose condition reads it, and a function that
/// starts the login shell. Each is its own `not checked` row; independent
/// parts compose; nothing runs and nothing is written.
#[test]
fn a_preview_leaves_what_needs_an_effect_as_written_and_marks_it() {
    let fixture = CliProcessFixture::named("dry-run-passive-preview");
    install_provider_binary(&fixture, "claude");
    fs::write(
        fixture.cwd().join("doc.md"),
        "---\nagent: claude\nbranch: $(touch fm-marker && echo main)\ntitle: Release\n---\n# {{ title }}\nOn {{ branch }}.\n::shell touch body-marker\n::block when=\"branch == 'main'\"\nmain only\n::end-block\nAlias {{ has_alias(\"ll\") }}.\n",
    )
    .unwrap();
    let home_before = files_under(fixture.home());

    let run = run(&fixture, &["compose", "doc.md", "--dry-run"]);

    assert_eq!(run.status.code(), Some(0), "stderr:\n{}", run.stderr);
    let mark = "[not evaluated in a dry run]";
    assert!(run.stdout.contains("# Release\n"), "stdout:\n{}", run.stdout);
    assert!(run.stdout.contains(&format!("On {{{{ branch }}}} {mark}.")), "stdout:\n{}", run.stdout);
    assert!(run.stdout.contains(&format!("::shell touch body-marker {mark}")), "stdout:\n{}", run.stdout);
    assert!(run.stdout.contains(&format!("::block when=\"branch == 'main'\" {mark}\nmain only\n::end-block")), "stdout:\n{}", run.stdout);
    assert!(run.stdout.contains(&format!("Alias {{{{ has_alias(\"ll\") }}}} {mark}.")), "stdout:\n{}", run.stdout);
    let report = prose(&run.stderr);
    for row in [
        "not checked: frontmatter value (needs the output of `touch fm-marker && echo main`, which a dry run does not run)",
        // Rows that share a reason are listed together.
        "not checked: `::block` condition, interpolation (reads `branch`, which is not known until the document runs)",
        "not checked: `::shell` directive (needs the output of `touch body-marker`, which a dry run does not run)",
        "not checked: interpolation (`has_alias()` starts the login shell, which a dry run does not do)",
    ] {
        assert!(report.contains(row), "missing `{row}` in:\n{}", run.stderr);
    }
    assert!(!report.contains("Release"), "an independent value is not a row:\n{}", run.stderr);
    for marker in ["fm-marker", "body-marker"] {
        assert!(!fixture.cwd().join(marker).exists(), "{marker} was created");
    }
    assert_eq!(files_under(fixture.home()), home_before, "the dry run wrote under the home directory");
}

/// A nested task's `with:` value known at launch reaches its preview as the
/// task's turn would pass it. With the sequence's input missing, the input
/// is reported once, by its owner, and the task is still previewed: what
/// reads the input, or a `with:` value derived from it, stays as written and
/// marked, and the rest composes.
#[test]
fn a_nested_task_previews_with_values_known_at_launch_and_marks_a_missing_input() {
    let fixture = CliProcessFixture::named("dry-run-passive-with");
    install_provider_binary(&fixture, "claude");
    fs::write(
        fixture.cwd().join("seq.yaml"),
        "kind: sequence\nagent: claude\n$schema:\n    spec: string(required)\nplan: \"{{ spec + '-plan' }}\"\nsequence:\n    - name: outer\n      sequence:\n          - name: plan\n            prompt: ./plan.md\n            with: { plan: \"{{ plan }}\" }\n",
    )
    .unwrap();
    fs::write(
        fixture.cwd().join("plan.md"),
        "---\n$schema:\n    spec: string(required)\n    plan: string(required)\n---\nPlan [{{ plan }}] from [{{ spec }}]\n",
    )
    .unwrap();

    let given = run(&fixture, &["sequence", "seq.yaml", "spec=work", "--dry-run"]);
    assert_eq!(given.status.code(), Some(0), "stderr:\n{}", given.stderr);
    assert_eq!(given.stdout.trim(), "Plan [work-plan] from [work]", "stderr:\n{}", given.stderr);

    let missing = run(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
    assert_eq!(missing.status.code(), Some(2), "stdout:\n{}", missing.stdout);
    let report = prose(&missing.stderr);
    assert_eq!(report.matches("(parameters/missing)").count(), 1, "{report}");
    assert_eq!(report.matches("`spec` (string) is required and has no value").count(), 1, "{report}");
    assert!(report.contains("Pass `spec=<value>` after the file, or give it a default"), "{report}");
    assert!(report.contains("not checked: input `plan` (a `with:` value is known only when the task runs)"), "{report}");
    assert_eq!(
        missing.stdout.trim(),
        "Plan [{{ plan }} [not evaluated in a dry run]] from [{{ spec }} [missing input]]",
        "stderr:\n{}",
        missing.stderr
    );
}

/// A body whose every block was left out is an empty-prompt error that names
/// each block's condition and line, and claims nothing it did not observe.
#[test]
fn an_empty_body_names_the_blocks_that_were_left_out() {
    let fixture = CliProcessFixture::named("dry-run-passive-empty");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("doc.md"), "---\nagent: claude\nreview: false\n---\n::block when=\"review\"\nReview it.\n::end-block\n")
        .unwrap();

    let run = run(&fixture, &["compose", "doc.md", "--dry-run"]);

    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    let report = prose(&run.stderr);
    assert!(report.contains("Empty Document Body (body/empty)"), "{report}");
    // A passive check predicts the emptiness; it does not claim to have seen it.
    assert!(report.contains("The body would be empty"), "{report}");
    assert!(
        report.contains("Every block was left out because its condition was false: - `review` Supply"),
        "{report}"
    );
    assert!(report.contains("Supply values that make a condition true"), "{report}");
    assert!(run.stdout.trim().is_empty(), "stdout:\n{}", run.stdout);
}

/// The inline preview runs the real command's baseline rehearsal: an
/// indented frontmatter root, which the run could not edit safely, is
/// refused, and the file is untouched.
#[test]
fn an_inline_preview_refuses_a_baseline_the_run_could_not_edit() {
    let fixture = CliProcessFixture::named("dry-run-passive-inline-baseline");
    install_provider_binary(&fixture, "claude");
    let text = "---\n  agent: claude\n  prompt: Summarize.\n---\nNotes.\n";
    fs::write(fixture.cwd().join("notes.md"), text).unwrap();

    let run = run(&fixture, &["inline-compose", "notes.md", "--dry-run"]);

    assert_eq!(run.status.code(), Some(2), "stderr:\n{}", run.stderr);
    assert!(prose(&run.stderr).contains("The frontmatter's top-level keys are indented by 2 spaces, so it could not be edited safely in place"), "stderr:\n{}", run.stderr);
    assert_eq!(fs::read_to_string(fixture.cwd().join("notes.md")).unwrap(), text);
}

/// `args` run with the model variables a host might export removed, so a
/// provider's model requirement reads only what the fixture wrote.
fn run_without_model_env(fixture: &CliProcessFixture, args: &[&str]) -> Run {
    let mut command = fixture.command();
    command.env("NO_COLOR", "1").env_remove("OPENCODE_MODEL").env_remove("MODEL");
    // A fixture that is graded on a terminal names the streams the check
    // treats as terminals; no terminal is opened.
    if let Ok(streams) = fs::read_to_string(fixture.cwd().join("terminal.txt")) {
        command.env("CLAUDINE_TEST_DRY_RUN_TERMINAL", streams.trim());
    }
    let output = command.args(args).output().unwrap();
    Run {
        status: output.status,
        stdout: strip_ansi(&String::from_utf8_lossy(&output.stdout)),
        stderr: crate::common::stable_entry_times(&strip_ansi(&String::from_utf8_lossy(&output.stderr))),
    }
}

/// Whether `stderr` holds the standard error report, which a dry run never
/// prints: its `┃` gutter starts a line, where the check's entries indent
/// theirs under the subject.
fn has_standard_report(stderr: &str) -> bool {
    stderr.lines().any(|line| line.starts_with('┃'))
}

/// The check's own code `composition.<code>` is in the report of
/// `tests/fixtures/check/codes/<code>/finding/` and absent from the clean
/// report of the `control/` beside it, so a check cannot pass by firing on
/// everything. Each directory's `args.txt` holds the command line, and an
/// optional `terminal.txt` the streams the check grades as terminals. The
/// finding's report is pinned in both forms, plain text and JSON, as
/// `code_<code>_human` and `code_<code>_json`.
/// The `kind` (`finding` or `control`) fixture of `code`: the finding's
/// report carries the code and matches its JSON and human snapshots; the
/// control's carries no such row and exits 0.
fn assert_code_fixture(code: &str, kind: &str) {
    let root = biscuit_test_harness::manifest_dir!().join("tests/fixtures/check/codes").join(code);
    let full = if code.contains('.') { code.to_string() } else { format!("composition.{code}") };
    let expected = kind == "finding";
    let fixture = CliProcessFixture::named("dry-run-code");
    copy_tree(&root.join(kind), fixture.cwd());
    install_provider_binary(&fixture, "claude");
    install_provider_binary(&fixture, "opencode");
    let line = fs::read_to_string(fixture.cwd().join("args.txt")).unwrap();
    let mut args: Vec<&str> = line.split_whitespace().collect();
    args.extend(["--dry-run", "--json"]);
    let run = run_without_model_env(&fixture, &args);
    let envelope: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|_| panic!("{full} {kind}: {}", run.stdout));
    let replacement = darkmatter::user_events::migration::replacement(&full);
    let found = envelope["diagnostics"].as_array().unwrap().iter().any(|diagnostic| {
        diagnostic["code"] == full.as_str() || replacement.is_some_and(|mapping| mapping.classifications.iter().any(|code| diagnostic["code"] == *code))
    });
    assert_eq!(found, expected, "{full} {kind}:\n{}", run.stdout);
    if !expected {
        assert_eq!(run.status.code(), Some(0), "{full} control is clean:\n{}", run.stdout);
        return;
    }
    let mut envelope = envelope;
    portable(&mut envelope, &launch_spellings(&fixture));
    insta::assert_json_snapshot!(format!("code_{code}_json"), envelope);
    let human = run_without_model_env(&fixture, &line.split_whitespace().chain(["--dry-run"]).collect::<Vec<_>>());
    insta::assert_snapshot!(format!("code_{code}_human"), portable_text(&fixture, &human.stderr));
}

/// An explicit `compose:` checks its target's class through the real
/// binary: an inline-compose document is one located error row and exit 2,
/// and the same row written `inline-compose:` previews cleanly.
#[test]
fn a_compose_task_names_an_inline_compose_document_as_an_error() {
    let fixture = CliProcessFixture::named("dry-run-operation-mismatch");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("notes.md"), "---\nprompt: Rewrite the notes.\n---\nNotes\n").unwrap();
    let sequence = |executable: &str| {
        format!("kind: sequence\nsequence:\n  - name: review\n    {executable}: ./notes.md\n    with: {{ agent: claude }}\n")
    };
    fs::write(fixture.cwd().join("seq.yaml"), sequence("compose")).unwrap();
    let refused = run(&fixture, &["sequence", "seq.yaml", "--dry-run", "--json"]);
    assert_eq!(refused.status.code(), Some(2), "{}", refused.stdout);
    let envelope: Value = serde_json::from_str(&refused.stdout).unwrap();
    let rows: Vec<&Value> = envelope["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == "sequence/invalid-type").collect();
    assert_eq!(rows.len(), 1, "{}", refused.stdout);
    assert_eq!(rows[0]["severity"], "error");
    assert!(rows[0]["message"].as_str().unwrap().contains("a document of the inline-compose class"), "{}", rows[0]);

    fs::write(fixture.cwd().join("seq.yaml"), sequence("inline-compose")).unwrap();
    let accepted = run(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
    assert_eq!(accepted.status.code(), Some(0), "{}", accepted.stderr);
    assert!(!accepted.stderr.contains("operation_mismatch"), "{}", accepted.stderr);
}

/// Two tests per code the registry marks `dry_run_report`, its finding and
/// its control, plus guards that the list equals the registry's scope and
/// that every fixture directory and snapshot has its code.
mod codes {
    /// Pinned reports publish active events or explicitly retained routine rows.
    /// Each actionable event carries its input-specific guidance into the human report.
    #[test]
    fn every_pinned_row_uses_the_active_or_routine_contract() {
        let dir = biscuit_test_harness::manifest_dir!().join("tests/l1/snapshots");
        let mut rows = 0;
        let mut actionable = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            let name = path.file_name().unwrap().to_string_lossy().to_string();
            if !(name.starts_with("l1__dry_run") && name.contains("json") && name.ends_with(".snap")) { continue; }
            let text = std::fs::read_to_string(&path).unwrap();
            let body = text.splitn(3, "---").nth(2).unwrap_or_else(|| panic!("{name}: no snapshot body"));
            let report: serde_json::Value = serde_json::from_str(body).unwrap_or_else(|error| panic!("{name}: {error}"));
            // The malformed YAML test asserts the same guidance on its live human output.
            let human = (name != "l1__dry_run_check__seq_site_yaml_json.snap").then(|| {
                let human_path = path.with_file_name(name.replace("_json.snap", "_human.snap"));
                let text = std::fs::read_to_string(&human_path).unwrap_or_else(|error| panic!("{}: {error}", human_path.display()));
                let body = text.splitn(3, "---").nth(2).unwrap_or_else(|| panic!("{name}: no human snapshot body"));
                super::prose(body).replace(' ', "")
            });
            for row in report["diagnostics"].as_array().into_iter().flatten() {
                rows += 1;
                let code = row["code"].as_str().unwrap();
                if code.parse::<darkmatter::user_events::Classification>().is_ok() {
                    assert!(row["title"].as_str().is_some_and(|text| !text.is_empty()), "{name}: {row:#}");
                    assert!(row["message"].as_str().is_some_and(|text| !text.is_empty()), "{name}: {row:#}");
                    assert!(row["at"].is_string(), "{name}: {row:#}");
                    assert!(row.get("hint").is_none(), "{name}: retired field: {row:#}");
                    assert!(row["detail"].get("context").is_none(), "{name}: undeclared detail context: {row:#}");
                    let severity = row["severity"].as_str().unwrap();
                    assert!(matches!(severity, "error" | "warn" | "info" | "debug"), "{name}: {row:#}");
                    if matches!(severity, "error" | "warn") {
                        actionable += 1;
                        // A template that declares no `hint` writes its own remedy from typed facts.
                        if !declares_hint(code) {
                            assert!(row["detail"].get("hint").is_none(), "{name}: undeclared hint: {row:#}");
                            continue;
                        }
                        let hint = row["detail"]["hint"].as_str().filter(|hint| !hint.trim().is_empty())
                            .unwrap_or_else(|| panic!("{name}: no input-specific guidance: {row:#}"));
                        if let Some(human) = &human {
                            // Some terminals wrap mid-word (for example, `--provider`).
                            let words: String = hint.chars().filter(|c| !c.is_whitespace()).collect();
                            assert!(human.contains(&words), "{name}: human report omitted {hint:?}");
                        }
                    }
                } else {
                    assert!(darkmatter::user_events::migration::replacement(code).is_some_and(|mapping| mapping.routine.is_some()),
                        "{name}: classified diagnostic leaked its retired contract: {row:#}");
                }
            }
        }
        assert!(rows > 0, "no pinned rows were read from {}", dir.display());
        assert!(actionable > 0, "no actionable rows were read from {}", dir.display());
    }

    /// Whether `code`'s template admits the producer's `hint`.
    fn declares_hint(code: &str) -> bool {
        let template = darkmatter::user_events::catalog::embedded_catalog().unwrap().select(code.parse().unwrap()).unwrap();
        let mut facts = template.example().clone();
        facts["detail"]["hint"] = "guidance".into();
        template.validate_facts(&facts).is_ok()
    }

    macro_rules! code_fixtures {
        ($($code:ident),* $(,)?) => {
            $(#[test] fn $code() { super::assert_code_fixture(stringify!($code), "finding"); })*
            mod control {
                $(#[test] fn $code() { super::super::assert_code_fixture(stringify!($code), "control"); })*
            }
            const CODES: &[&str] = &[$(stringify!($code)),*];
        };
    }
    code_fixtures!(
        selection_key_as_data,
        no_executable,
        multiple_executables,
        sequence_shape,
        sequence_undefined,
        markdown_row_action,
        markdown_sequence_without_action,
        list_not_runnable,
        provider_unresolved,
        provider_unknown,
        provider_not_installed,
        model_required,
        provider_tail_mismatch,
        shell_approval,
        inline_interactive_unsupported,
        interactive_timeout_conflict,
        invalid_arguments,
        missing_properties,
        file_choice_pending,
        optional_dropped,
        inline_sequence_mismatch,
        operation_mismatch,
        task_option_invalid,
        default_values_invalid,
        task_with_reserved,
        task_target_invalid,
        agent_conditional_set,
        agent_unverifiable_target,
    );

    #[test]
    fn provider_default_unreadable() { super::assert_code_fixture("config.provider_default_unreadable", "finding"); }

    #[test]
    fn provider_default_readable() { super::assert_code_fixture("config.provider_default_unreadable", "control"); }

    /// The scope comes from the registry: every code it marks
    /// `dry_run_report` has its two tests here, so a new scoped declaration
    /// without its fixture fails.
    #[test]
    fn every_scoped_registry_code_has_its_tests() {
        let mut scoped: Vec<String> = claudine::diagnostics::CODES
            .iter()
            .filter(|spec| spec.dry_run_report)
            .map(|spec| spec.code.strip_prefix("composition.").unwrap_or(spec.code).to_string())
            .collect();
        scoped.sort();
        let mut declared: Vec<String> = CODES.iter().copied().chain(["config.provider_default_unreadable"]).map(str::to_string).collect();
        declared.sort();
        assert_eq!(declared, scoped);
    }

    #[test]
    fn every_fixture_directory_has_its_test() {
        let root = biscuit_test_harness::manifest_dir!().join("tests/fixtures/check/codes");
        let mut found: Vec<String> = std::fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        found.sort();
        let mut declared: Vec<String> = CODES.iter().copied().chain(["config.provider_default_unreadable"]).map(str::to_string).collect();
        declared.sort();
        assert_eq!(found, declared);
    }

    /// The catalog snapshot guard: each code has its plain and JSON report
    /// snapshots, and every code snapshot belongs to a code with a fixture.
    #[test]
    fn every_code_has_its_snapshots_and_every_snapshot_its_code() {
        let dir = biscuit_test_harness::manifest_dir!().join("tests/l1/snapshots");
        let prefix = "l1__dry_run_check__code_";
        let mut snapshots: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|entry| {
                let name = entry.unwrap().file_name().to_string_lossy().into_owned();
                name.strip_prefix(prefix)?.strip_suffix(".snap").map(str::to_string)
            })
            .collect();
        snapshots.sort();
        let mut expected: Vec<String> =
            CODES.iter().copied().chain(["config.provider_default_unreadable"]).flat_map(|code| [format!("{code}_human"), format!("{code}_json")]).collect();
        expected.sort();
        assert_eq!(snapshots, expected);
    }
}

/// A usage error is clap's, before any dry run starts: `--json` without
/// `--dry-run` prints the usage message and no report. Help still wins over
/// every other argument, the removed `--dry-run-shell` included.
#[test]
fn a_usage_error_prints_no_report_and_help_wins() {
    let fixture = CliProcessFixture::named("dry-run-usage");
    fs::write(fixture.cwd().join("doc.md"), "---\nagent: claude\n---\nHello\n").unwrap();
    for command in ["sequence", "compose", "inline-compose"] {
        let refused = run(&fixture, &[command, "doc.md", "--json"]);
        assert_eq!(refused.status.code(), Some(2), "{command}: {}", refused.stderr);
        assert!(refused.stderr.contains("--dry-run"), "{command}: {}", refused.stderr);
        assert!(!refused.stderr.contains("Dry run"), "{command}: {}", refused.stderr);
        assert!(refused.stdout.is_empty(), "{command}: {}", refused.stdout);

        let help = run(&fixture, &[command, "doc.md", "--dry-run", "--dry-run-shell", "--help"]);
        assert_eq!(help.status.code(), Some(0), "{command}: {}", help.stderr);
        assert!(help.stdout.contains("Usage"), "{command}: {}", help.stdout);
        assert!(!help.stderr.contains("Dry run"), "{command}: {}", help.stderr);
    }
}

/// Claudine's options are its own wherever they sit before the first `--`:
/// `--json` after the file selects the JSON report. After `--` the same
/// token is the provider's, and the human report runs.
#[test]
fn json_after_the_file_is_claudines_and_after_double_dash_is_the_providers() {
    let fixture = CliProcessFixture::named("dry-run-boundary");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("doc.md"), "---\nagent: claude\n---\nHello\n").unwrap();

    let json = run(&fixture, &["compose", "doc.md", "--dry-run", "--json"]);
    assert_eq!(json.status.code(), Some(0), "{}", json.stdout);
    assert!(json.stderr.is_empty(), "{}", json.stderr);
    let envelope: Value = serde_json::from_str(&json.stdout).unwrap();
    assert_eq!(envelope["outcome"], "success");

    let forwarded = run(&fixture, &["compose", "doc.md", "--dry-run", "--", "--json"]);
    assert_eq!(forwarded.status.code(), Some(0), "{}", forwarded.stderr);
    assert_eq!(forwarded.stdout.trim(), "Hello");
    assert!(forwarded.stderr.starts_with("Dry run of doc.md"), "{}", forwarded.stderr);
}

/// A warning alone exits 1.
#[test]
fn a_warning_alone_exits_one() {
    let fixture = check_fixture("codes/selection_key_as_data/finding");
    install_provider_binary(&fixture, "claude");
    let run = run(&fixture, &["sequence", "seq.yaml", "--dry-run", "--json"]);
    assert_eq!(run.status.code(), Some(1), "{}", run.stdout);
    let envelope: Value = serde_json::from_str(&run.stdout).unwrap();
    assert_eq!(envelope["summary"]["errors"], 0, "{}", run.stdout);
    assert_eq!(envelope["summary"]["warnings"], 1, "{}", run.stdout);
}

/// A fixture for the outcome `name`, the command that checks it, and its
/// exit status.
fn outcome_fixture(name: &str) -> (CliProcessFixture, Vec<&'static str>, i32) {
    let doc = "---\nagent: claude\n---\nHello\n";
    let (fixture, args, code) = match name {
        "clean" => {
            let fixture = CliProcessFixture::named("dry-run-streams-clean");
            fs::write(fixture.cwd().join("doc.md"), doc).unwrap();
            (fixture, vec!["compose", "doc.md"], 0)
        }
        "problems" => (check_fixture("fleet-run1"), vec!["sequence", "renderers/_fleet.yaml"], 2),
        "missing_root" => (CliProcessFixture::named("dry-run-streams-missing"), vec!["sequence", "nope.md"], 2),
        "unreadable_root" => {
            let fixture = CliProcessFixture::named("dry-run-streams-unreadable");
            fs::create_dir_all(fixture.cwd().join("dir.md")).unwrap();
            (fixture, vec!["compose", "dir.md"], 2)
        }
        "invalid_configuration" => {
            let fixture = CliProcessFixture::named("dry-run-streams-config");
            fs::write(fixture.cwd().join("doc.md"), doc).unwrap();
            fs::create_dir_all(fixture.home().join(".claudine")).unwrap();
            fs::write(fixture.home().join(".claudine/config.yaml"), "not_a_setting: 1\n").unwrap();
            (fixture, vec!["compose", "doc.md"], 2)
        }
        other => panic!("no outcome fixture `{other}`"),
    };
    install_provider_binary(&fixture, "claude");
    (fixture, args, code)
}

/// The outcome `name` keeps its streams apart: the human report is all of
/// stderr and never the standard error report; stdout holds only previews;
/// with `--json`, stdout is one JSON value, stderr is empty, and the exit
/// status is the same.
fn assert_streams_apart(name: &str) {
    let (fixture, args, code) = outcome_fixture(name);
    let mut human_args = args.clone();
    human_args.push("--dry-run");
    let human = run(&fixture, &human_args);
    assert_eq!(human.status.code(), Some(code), "{name}: {}", human.stderr);
    assert!(human.stderr.starts_with("Dry run"), "{name}: {}", human.stderr);
    assert!(human.stderr.trim_end().lines().last().unwrap().starts_with("Dry run found"), "{name}: {}", human.stderr);
    assert!(!has_standard_report(&human.stderr), "{name} printed the standard error report: {}", human.stderr);
    assert!(!human.stdout.contains("Dry run"), "{name}: {}", human.stdout);

    let mut json_args = human_args.clone();
    json_args.push("--json");
    let json = run(&fixture, &json_args);
    assert_eq!(json.status.code(), Some(code), "{name}: {}", json.stdout);
    assert!(json.stderr.is_empty(), "{name}: {}", json.stderr);
    let envelope: Value = serde_json::from_str(&json.stdout).unwrap_or_else(|error| panic!("{name}: {error}: {}", json.stdout));
    assert_eq!(envelope["outcome"], if code == 0 { "success" } else { "failure" }, "{name}");
}

mod streams {
    #[test]
    fn clean() {
        super::assert_streams_apart("clean");
    }
    #[test]
    fn problems() {
        super::assert_streams_apart("problems");
    }
    #[test]
    fn missing_root() {
        super::assert_streams_apart("missing_root");
    }
    #[test]
    fn unreadable_root() {
        super::assert_streams_apart("unreadable_root");
    }
    #[test]
    fn invalid_configuration() {
        super::assert_streams_apart("invalid_configuration");
    }
}

/// An invalid configuration file is a finding, located in the file; the
/// check goes on with the defaults, so the document is still previewed, and
/// the file is left as it was.
#[test]
fn an_invalid_configuration_is_reported_and_the_check_goes_on() {
    let fixture = CliProcessFixture::named("dry-run-invalid-config");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("doc.md"), "---\nagent: claude\n---\nHello\n").unwrap();
    let config = fixture.home().join(".claudine/config.yaml");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "not_a_setting: 1\n").unwrap();

    let human = run(&fixture, &["compose", "doc.md", "--dry-run"]);
    assert_eq!(human.status.code(), Some(2), "{}", human.stderr);
    assert_eq!(human.stdout.trim(), "Hello", "the document is still previewed");

    let json = run(&fixture, &["compose", "doc.md", "--dry-run", "--json"]);
    let envelope: Value = serde_json::from_str(&json.stdout).unwrap();
    let finding = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|diagnostic| diagnostic["code"].as_str().is_some_and(|code| code.starts_with("config/")))
        .unwrap_or_else(|| panic!("no configuration finding: {}", json.stdout));
    assert_eq!(finding["severity"], "error");
    assert!(finding["location"]["file"].as_str().unwrap().ends_with("config.yaml"), "{finding}");
    assert_eq!(fs::read_to_string(&config).unwrap(), "not_a_setting: 1\n");
}

/// A task that fails to compose is a finding for that task; the report and
/// previews of the tasks after it are kept.
#[test]
fn a_task_that_fails_to_compose_keeps_the_output_after_it() {
    let fixture = CliProcessFixture::named("dry-run-compose-failure");
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("one.md"), "first prompt\n").unwrap();
    fs::write(fixture.cwd().join("two.md"), "::file ./gone.md\n").unwrap();
    fs::write(fixture.cwd().join("three.md"), "third prompt\n").unwrap();
    fs::write(
        fixture.cwd().join("seq.yaml"),
        "agent: claude\nsequence:\n  - name: one\n    prompt: ./one.md\n  - name: two\n    prompt: ./two.md\n  - name: three\n    prompt: ./three.md\n",
    )
    .unwrap();
    let run = run(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
    assert_eq!(run.status.code(), Some(2), "{}", run.stderr);
    assert!(run.stderr.contains("gone.md"), "{}", run.stderr);
    assert!(run.stderr.contains("Previewed 2 of 3 tasks."), "{}", run.stderr);
    assert!(run.stdout.contains("first prompt") && run.stdout.contains("third prompt"), "{}", run.stdout);
}

/// Every file under `dir` with its bytes, and every directory, keyed by its
/// path relative to `dir`.
fn tree(dir: &Path) -> std::collections::BTreeMap<String, Option<Vec<u8>>> {
    fn walk(root: &Path, dir: &Path, out: &mut std::collections::BTreeMap<String, Option<Vec<u8>>>) {
        for entry in fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            let key = path.strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/");
            if path.is_dir() {
                out.insert(key, None);
                walk(root, &path, out);
            } else {
                out.insert(key, Some(fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = std::collections::BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

/// A dry run of a document that would migrate a legacy configuration, set up
/// Darkmatter, publish the host registration, run commands, lifecycle
/// events, and side effects, and fill caches writes nothing: the fixture's
/// home (configuration, registration, caches), launch directory, and `PATH`
/// directory are byte-for-byte the same afterwards. One test per command
/// route, each on its own fixture.
mod a_dry_run_writes_nothing_anywhere {
    use super::*;

    macro_rules! no_write_routes {
        ($($name:ident => [$($arg:literal),+ $(,)?]),+ $(,)?) => {
            $(#[test]
            fn $name() {
                assert_writes_nothing(stringify!($name), &[$($arg),+]);
            })+
        };
    }

    no_write_routes! {
        sequence => ["sequence", "seq.yaml", "--dry-run"],
        sequence_json_yolo => ["sequence", "seq.yaml", "--dry-run", "--json", "--yolo"],
        compose_yolo => ["compose", "prompt.md", "--dry-run", "--yolo"],
        inline_compose => ["inline-compose", "prompt.md", "--dry-run"],
    }

    fn assert_writes_nothing(route: &str, args: &[&str]) {
        let fixture = CliProcessFixture::named(&format!("dry-run-no-write-{route}")).without_darkmatter_config();
        install_provider_binary(&fixture, "claude");
        fs::create_dir_all(fixture.home().join(".claudine")).unwrap();
        fs::write(fixture.home().join(".claudine/config.json"), "{ \"preferred_agent\": \"claude\" }").unwrap();
        fs::write(
            fixture.cwd().join("prompt.md"),
            "---\nagent: claude\nstamp: $(touch frontmatter-marker)\ninitialize:\n  - append_line: [initialize-marker, a]\n  - say: hello\n---\nstamp {{ stamp }}\n::shell touch body-marker\n",
        )
        .unwrap();
        fs::write(
            fixture.cwd().join("seq.yaml"),
            "kind: sequence\nagent: claude\ninitialize:\n  - append_line: [sequence-marker, a]\nsequence:\n  - name: run\n    shell: \"touch task-marker\"\n  - name: write\n    side_effect: { append_line: [effect-marker, a] }\n  - name: ask\n    prompt: ./prompt.md\n",
        )
        .unwrap();
        let workspace = fixture.cwd().parent().unwrap().to_path_buf();
        let before = tree(&workspace);
        let run = run(&fixture, args);
        assert!(matches!(run.status.code(), Some(0 | 2)), "{args:?}: {}", run.stderr);
        assert_eq!(tree(&workspace), before, "{args:?} wrote to the fixture");
    }
}

// A step's preview reads `seq.*` as the real run binds it at the step's turn.
#[test]
fn a_step_preview_reads_its_seq_binding() {
    let fixture = CliProcessFixture::named("dry-run-seq-binding");
    install_provider_binary(&fixture, "goose");
    fs::write(fixture.cwd().join("s.md"), "---\nsequence:\n  - name: alpha\n  - name: beta\n---\nDo {{ seq.name }} at {{ seq.index }}\n").unwrap();
    let run = run(&fixture, &["sequence", "s.md", "--dry-run", "--goose"]);
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert!(run.stdout.contains("Do alpha at 1") && run.stdout.contains("Do beta at 2"), "{}", run.stdout);
}

// A YAML sequence with a document-level `prompt:` composes that prompt
// inline at each step, as the real run does; it is not bodyless.
#[test]
fn a_yaml_sequence_with_a_prompt_composes_it_inline() {
    let fixture = CliProcessFixture::named("dry-run-yaml-prompt");
    install_provider_binary(&fixture, "goose");
    fs::write(fixture.cwd().join("y.yaml"), "kind: sequence\ntopic: docs\nprompt: \"Step {{ seq.name }}/{{ topic }}.\"\nsequence:\n  - alpha\n").unwrap();
    let run = run(&fixture, &["sequence", "y.yaml", "--dry-run", "--goose"]);
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert!(prose(&run.stderr).contains("composes the `prompt` of y.yaml"), "{}", run.stderr);
    assert!(run.stdout.contains("Step alpha/docs."), "{}", run.stdout);
}

// An inline container's `$schema` judges values at its turn: not checked.
#[test]
fn an_inline_containers_schema_is_not_checked() {
    let fixture = CliProcessFixture::named("dry-run-container-schema");
    fs::write(
        fixture.cwd().join("c.yaml"),
        "kind: sequence\nsequence:\n  - name: review\n    $schema: { reviewer: string(required) }\n    sequence: [{ name: sign, side_effect: { set: { done: true } } }]\n",
    ).unwrap();
    let run = run(&fixture, &["sequence", "c.yaml", "--dry-run"]);
    assert_eq!(run.status.code(), Some(0), "{}", run.stderr);
    assert!(prose(&run.stderr).contains("not checked: `$schema` (an inline container's schema judges the values at its turn)"), "{}", run.stderr);
}

/// A fixture named `name` with a `goose` provider on `PATH` and each
/// `(path, text)` file written into its launch directory.
fn sequence_fixture(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    install_provider_binary(&fixture, "goose");
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    fixture
}

/// The passive check of `seq.yaml`: the human report, and the JSON envelope
/// with the launch directory made portable.
fn sequence_reports(fixture: &CliProcessFixture) -> (Run, Value) {
    let human = run(fixture, &["sequence", "seq.yaml", "--dry-run"]);
    let json = run(fixture, &["sequence", "seq.yaml", "--dry-run", "--json"]);
    let mut envelope: Value = serde_json::from_str(&json.stdout).unwrap_or_else(|error| panic!("{error}: {}", json.stdout));
    portable(&mut envelope, &launch_spellings(fixture));
    (human, envelope)
}

/// The JSON envelope of the passive check of `seq.yaml`, for a control that
/// needs only its rows.
fn sequence_json(fixture: &CliProcessFixture) -> (Run, Value) {
    let json = run(fixture, &["sequence", "seq.yaml", "--dry-run", "--json"]);
    let envelope: Value = serde_json::from_str(&json.stdout).unwrap_or_else(|error| panic!("{error}: {}", json.stdout));
    (json, envelope)
}

/// `text` with the launch directory spelled `/work`, so a plain snapshot is
/// the same on every host.
fn portable_text(fixture: &CliProcessFixture, text: &str) -> String {
    let mut value = Value::String(text.to_string());
    portable(&mut value, &launch_spellings(fixture));
    value.as_str().unwrap().to_string()
}

/// The error rows as `(code, retained reason, hint)`, with routine text as a fallback.
fn error_rows(envelope: &Value) -> Vec<(String, String, Option<String>)> {
    envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["severity"] == "error")
        .map(|row| {
            (
                row["code"].as_str().unwrap().to_string(),
                row["detail"]["reason"].as_str().or_else(|| row["message"].as_str()).unwrap().to_string(),
                row["detail"]["hint"].as_str().or_else(|| row["hint"].as_str()).map(ToString::to_string),
            )
        })
        .collect()
}

fn unchecked_rows(envelope: &Value) -> Vec<&Value> {
    envelope["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == "dm.check.not_checked")
        .collect()
}

fn linked_unchecked(envelope: &Value, occurrence: &str, check: &str) {
    let rows: Vec<_> = unchecked_rows(envelope).into_iter().filter(|row| {
        row["trail"].as_array().and_then(|frames| frames.last())
            .and_then(|frame| frame["label"].as_str()).unwrap_or("") == occurrence
            && row["message"].as_str().unwrap().starts_with(&format!("not checked: {check} ("))
    }).collect();
    assert_eq!(rows.len(), 1, "{occurrence} {check}: {envelope:#}");
    let related = rows[0]["related"].as_array().unwrap();
    assert_eq!(related.len(), 1, "{occurrence} {check}: {envelope:#}");
    let blocker = &related[0];
    assert!(envelope["diagnostics"].as_array().unwrap().iter().any(|row| {
        row["severity"] == "error"
            && ["file", "line", "column"].into_iter().all(|key| row["location"][key] == blocker["source"][key])
            // A migrated event links by its template's opening paragraph, not its reason token.
            && (row["detail"]["reason"] == blocker["message"]
                || blocker["message"].as_str().is_some_and(|message| row["message"].as_str().is_some_and(|text| text.starts_with(message))))
    }), "{occurrence} {check}: {envelope:#}");
}

#[test]
fn unavailable_work_keeps_prompt_checks_at_the_task_occurrence() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - { name: first, prompt: ./ok.md }\n  - { name: direct, prompt: ./missing.md }\n  - { name: moved, task: ./task.yaml }\n  - { name: last, prompt: ./ok.md }\n";
    let fixture = sequence_fixture("dry-run-moved-missing", &[
        ("seq.yaml", seq), ("task.yaml", "kind: task\nprompt: ./missing.md\n"), ("ok.md", "available prompt\n"),
    ]);
    let (human, envelope) = sequence_reports(&fixture);
    assert_eq!(human.status.code(), Some(2), "{}", human.stderr);
    assert_eq!(human.stdout.matches("available prompt").count(), 2, "{}", human.stdout);
    assert_eq!(error_rows(&envelope).len(), 2, "{envelope:#}");
    assert_eq!(unchecked_rows(&envelope).len(), 4, "{envelope:#}");
    for occurrence in ["direct", "moved"] {
        for check in ["provider", "inputs"] {
            linked_unchecked(&envelope, occurrence, check);
        }
    }
}

#[test]
fn unavailable_work_uses_only_proven_task_executables() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - { name: missing, task: ./missing.yaml }\n  - { name: malformed, task: ./malformed.yaml }\n  - { name: unknown, task: ./unknown.yaml }\n  - { name: ambiguous, shell: echo no, side_effect: { set: { a: 3 } } }\n  - { name: admitted, task: ./admitted.yaml }\n";
    let fixture = sequence_fixture("dry-run-refused-task", &[
        ("seq.yaml", seq), ("ok.md", "available prompt\n"),
        ("malformed.yaml", "kind: task\nprompt: ./ok.md\nwith: 3\n"),
        ("unknown.yaml", "kind: task\nprompt: ./ok.md\nunknown: true\n"),
        ("admitted.yaml", "kind: task\nprompt: ./ok.md\nwith: {}\n"),
    ]);
    let (json, envelope) = sequence_json(&fixture);
    assert_eq!(json.status.code(), Some(2), "{}", json.stdout);
    assert_eq!(error_rows(&envelope).len(), 4, "{envelope:#}");
    assert_eq!(unchecked_rows(&envelope).len(), 6, "{envelope:#}");
    for occurrence in ["missing", "ambiguous"] {
        linked_unchecked(&envelope, occurrence, "task");
    }
    for occurrence in ["malformed", "unknown"] {
        for check in ["provider", "inputs"] {
            linked_unchecked(&envelope, occurrence, check);
        }
    }
}

#[test]
fn unavailable_work_reports_one_status_per_unread_container() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - { name: missing-group, group: ./missing-group.yaml }\n  - { name: missing-sequence, sequence: ./missing-sequence.yaml }\n  - { name: missing-catalog, group: lint@./missing-catalog.yaml }\n  - { name: missing-entry, group: lint@./catalog.yaml }\n  - { name: inline, group: { tasks: 3 } }\n  - { name: referenced, group: ./group.yaml }\n  - { name: moved-group, task: ./group-task.yaml }\n  - { name: moved-sequence, task: ./sequence-task.yaml }\n  - { name: empty, sequence: [] }\n  - { name: admitted, group: { tasks: [{ name: child, shell: touch marker }] } }\n";
    let fixture = sequence_fixture("dry-run-unread-containers", &[
        ("seq.yaml", seq), ("ok.md", "available child\n"),
        ("catalog.yaml", "kind: group-catalog\ngroups: [{ name: other, tasks: [{ name: child, prompt: ./ok.md }] }]\n"),
        ("group.yaml", "kind: group\ntasks: 3\n"),
        ("group-task.yaml", "kind: task\ngroup: ./missing-group.yaml\n"),
        ("sequence-task.yaml", "kind: task\nsequence: ./missing-sequence.yaml\n"),
    ]);
    let (json, envelope) = sequence_json(&fixture);
    assert_eq!(json.status.code(), Some(2), "{}", json.stdout);
    assert_eq!(error_rows(&envelope).len(), 8, "{envelope:#}");
    let unchecked = unchecked_rows(&envelope);
    assert_eq!(unchecked.len(), 9, "{envelope:#}");
    assert_eq!(unchecked[8]["message"], "not checked: command (a dry run runs no commands)");
    assert_eq!(unchecked[8]["trail"][1]["label"], "child");
    assert!(!fixture.cwd().join("marker").exists());
    for occurrence in ["missing-group", "missing-sequence", "missing-catalog", "missing-entry", "inline", "referenced", "moved-group", "moved-sequence"] {
        linked_unchecked(&envelope, occurrence, "tasks");
    }
}

#[test]
fn unavailable_work_keeps_the_sibling_of_a_refused_task_file_child() {
    let seq = "kind: sequence\nagent: goose\nsequence: [{ name: moved, task: ./task.yaml }]\n";
    let fixture = sequence_fixture("dry-run-task-file-siblings", &[
        ("seq.yaml", seq), ("ok.md", "independent child prompt\n"),
        ("task.yaml", "kind: task\nsequence:\n  - { name: malformed, prompt: ./ok.md, when: 3 }\n  - { name: admitted, prompt: ./ok.md }\n"),
    ]);
    let (human, envelope) = sequence_reports(&fixture);
    assert_eq!(human.status.code(), Some(2), "{}", human.stderr);
    assert_eq!(human.stdout.matches("independent child prompt").count(), 1, "{}", human.stdout);
    assert_eq!(error_rows(&envelope).len(), 1, "{envelope:#}");
    assert_eq!(unchecked_rows(&envelope).len(), 2, "{envelope:#}");
    linked_unchecked(&envelope, "malformed", "provider");
    linked_unchecked(&envelope, "malformed", "inputs");
    assert!(human.stderr.contains("Previewed 1 of 2 tasks."), "{}", human.stderr);
}

#[test]
fn unavailable_work_links_root_parse_failure_to_the_task_walk() {
    let fixture = sequence_fixture("dry-run-root-read", &[("seq.yaml", "sequence: [\n")]);
    let (json, envelope) = sequence_json(&fixture);
    assert_eq!(json.status.code(), Some(2), "{}", json.stdout);
    assert_eq!(error_rows(&envelope).len(), 1, "{envelope:#}");
    assert_eq!(unchecked_rows(&envelope).len(), 1, "{envelope:#}");
    linked_unchecked(&envelope, "", "tasks");
}

#[test]
fn unavailable_work_leaves_an_empty_root_list_clean() {
    let fixture = sequence_fixture("dry-run-root-empty", &[("seq.yaml", "kind: sequence\nsequence: []\n")]);
    let (json, envelope) = sequence_json(&fixture);
    assert_eq!(json.status.code(), Some(0), "{}", json.stdout);
    assert!(envelope["diagnostics"].as_array().unwrap().is_empty(), "{envelope:#}");
}

#[test]
fn unavailable_work_links_the_refused_command_backed_root_list() {
    let fixture = sequence_fixture("dry-run-refused-source", &[
        ("seq.yaml", "sequence: $(dd if=seq.yaml of=marker)\n"),
    ]);
    let (json, envelope) = sequence_json(&fixture);
    assert_eq!(json.status.code(), Some(2), "{}", json.stdout);
    assert_eq!(error_rows(&envelope).len(), 1, "{envelope:#}");
    assert_eq!(unchecked_rows(&envelope).len(), 1, "{envelope:#}");
    linked_unchecked(&envelope, "", "tasks");
    assert!(!fixture.cwd().join("marker").exists());
}

#[test]
fn unavailable_work_links_refused_direct_and_referenced_commands() {
    let seq = "kind: sequence\nsequence:\n  - { name: direct, shell: dd if=seq.yaml of=marker }\n  - { name: moved, task: ./task.yaml }\n";
    let fixture = sequence_fixture("dry-run-refused-command", &[
        ("seq.yaml", seq), ("task.yaml", "kind: task\nshell: dd if=seq.yaml of=marker\n"),
    ]);
    let (json, envelope) = sequence_json(&fixture);
    assert_eq!(json.status.code(), Some(2), "{}", json.stdout);
    assert_eq!(error_rows(&envelope).len(), 2, "{envelope:#}");
    assert_eq!(unchecked_rows(&envelope).len(), 2, "{envelope:#}");
    linked_unchecked(&envelope, "direct", "command");
    linked_unchecked(&envelope, "moved", "command");
    assert!(!fixture.cwd().join("marker").exists());
}

#[test]
fn unavailable_work_describes_referenced_shells_and_effects_without_dispatch() {
    let seq = "kind: sequence\nsequence:\n  - { name: command, task: ./command.yaml }\n  - { name: action, task: ./action.yaml }\n";
    let fixture = sequence_fixture("dry-run-moved-effects", &[
        ("seq.yaml", seq), ("command.yaml", "kind: task\nshell: touch task-marker\n"),
        ("action.yaml", "kind: task\nside_effect: { append_line: [effect-marker, a] }\n"),
    ]);
    let (human, envelope) = sequence_reports(&fixture);
    assert_eq!(human.status.code(), Some(0), "{}", human.stderr);
    let checks: Vec<_> = unchecked_rows(&envelope).iter().map(|row| row["message"].as_str().unwrap()).collect();
    assert_eq!(checks, [
        "not checked: command (a dry run runs no commands)",
        "not checked: side effect (a dry run dispatches no side effects)",
    ]);
    for marker in ["task-marker", "effect-marker"] {
        assert!(!fixture.cwd().join(marker).exists(), "{marker} was created");
    }
}

#[test]
fn unavailable_work_retains_group_scope_through_a_task_file() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: direct\n    group:\n      variables: { topic: review }\n      operation: review\n      tasks:\n        - { name: direct-body, sequence: ./nested.md }\n        - { name: direct-loop, prompt: ./loop.md }\n  - { name: moved, task: ./task.yaml }\n";
    let task = "kind: task\ngroup:\n  variables: { topic: review }\n  operation: review\n  tasks:\n    - { name: moved-body, sequence: ./nested.md }\n    - { name: moved-loop, prompt: ./loop.md }\n";
    let nested = "---\nkind: sequence\nsequence: [{ name: body }]\n---\n::block when=\"group.topic == 'review'\"\nAvailable at launch.\n::end-block\n";
    let looping = "---\nloop: { max: 1, until: 'loop.count >= 1' }\n---\n::block when=\"env.OPERATION == 'review'\"\nAvailable at launch.\n::end-block\n";
    let fixture = sequence_fixture("dry-run-task-file-group-scope", &[
        ("seq.yaml", seq), ("task.yaml", task), ("nested.md", nested), ("loop.md", looping),
    ]);
    let (json, envelope) = sequence_json(&fixture);
    assert_eq!(json.status.code(), Some(0), "{}", json.stdout);
    assert!(error_rows(&envelope).is_empty(), "{envelope:#}");
    let unchecked = unchecked_rows(&envelope);
    for (group, reader, variable) in [
        ("direct", "body", "group"), ("moved", "body", "group"),
        ("direct", "direct-loop", "env.OPERATION"), ("moved", "moved-loop", "env.OPERATION"),
    ] {
        assert!(unchecked.iter().any(|row| {
            let Some(trail) = row["trail"].as_array() else { return false };
            trail.first().is_some_and(|frame| frame["label"] == group)
                && trail.last().is_some_and(|frame| frame["label"] == reader)
                && row["message"].as_str().is_some_and(|message| message.contains(variable))
        }), "{group}: {reader} did not leave {variable} unchecked: {envelope:#}");
    }
}

#[test]
fn unavailable_work_uses_terminal_prompt_operation_before_group_default() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: group\n    group:\n      operation: review\n      tasks:\n        - { name: direct, prompt: ./loop.md, operation: override }\n        - { name: moved, task: ./task.yaml }\n";
    let task = "kind: task\nprompt: ./loop.md\noperation: override\n";
    let looping = "---\nloop: { max: 1, until: 'loop.count >= 1' }\n---\n::block when=\"env.OPERATION == 'override'\"\nThe explicitly selected operation.\n::end-block\n";
    let fixture = sequence_fixture("dry-run-task-file-operation", &[
        ("seq.yaml", seq), ("task.yaml", task), ("loop.md", looping),
    ]);
    let (json, envelope) = sequence_json(&fixture);
    assert_eq!(json.status.code(), Some(0), "{}", json.stdout);
    assert!(error_rows(&envelope).is_empty() && unchecked_rows(&envelope).is_empty(), "{envelope:#}");
}

/// A missing prompt file: the passive check names it, and the real run's
/// stop line names the prompt file and the proven cause. Control: the file
/// present, nothing is reported.
#[test]
fn a_missing_prompt_file_is_named_by_its_noun_and_cause() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: find\n    prompt: ./missing.md\n";
    let fixture = sequence_fixture("seq-site-missing-prompt", &[("seq.yaml", seq)]);
    let (human, envelope) = sequence_reports(&fixture);
    assert_eq!(human.status.code(), Some(2), "{}", human.stderr);
    insta::assert_snapshot!("seq_site_missing_prompt_human", portable_text(&fixture, &human.stderr));
    insta::assert_json_snapshot!("seq_site_missing_prompt_json", envelope);
}

/// The real run of [`a_missing_prompt_file_is_named_by_its_noun_and_cause`]:
/// its stop line names the prompt file and the proven cause.
#[test]
fn a_real_run_stops_at_the_missing_prompt_file() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: find\n    prompt: ./missing.md\n";
    let fixture = sequence_fixture("seq-site-missing-prompt-real", &[("seq.yaml", seq)]);
    let real = run(&fixture, &["sequence", "seq.yaml"]);
    assert_eq!(real.status.code(), Some(1), "{}", real.stderr);
    assert!(!real.stderr.contains("not checked"), "{}", real.stderr);
    assert!(
        prose(&real.stderr).contains("The run stopped at: prompt file `./missing.md` could not be resolved: file not found"),
        "{}",
        real.stderr
    );
}

/// The control of [`a_missing_prompt_file_is_named_by_its_noun_and_cause`]:
/// the file present, nothing is reported.
#[test]
fn a_present_prompt_file_is_not_reported() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: find\n    prompt: ./missing.md\n";
    let control = sequence_fixture("seq-site-missing-prompt-control", &[("seq.yaml", seq), ("missing.md", "find it\n")]);
    let (json, envelope) = sequence_json(&control);
    assert_eq!(json.status.code(), Some(0), "{}", json.stdout);
    assert!(error_rows(&envelope).is_empty(), "{envelope:#}");
}

/// A task file that is not valid YAML: one row names the task file and the
/// parse failure, located in that file, with the parser's report and the remedy.
/// Control: valid YAML reports nothing.
#[test]
fn a_task_file_yaml_error_names_the_file_and_the_parse_stage() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: t\n    task: ./bad.yaml\n";
    let fixture = sequence_fixture("seq-site-yaml", &[("seq.yaml", seq), ("bad.yaml", "kind: task\nprompt: [unclosed\n")]);
    let (human, envelope) = sequence_reports(&fixture);
    assert_eq!(human.status.code(), Some(2), "{}", human.stderr);
    // The row holds the absolute path, so its wrapping varies by host: the
    // JSON snapshot pins the text, and the human report its shape.
    let stderr = prose(&human.stderr);
    assert!(stderr.contains("task t (sequence[0])") && stderr.contains("(frontmatter/malformed)") && stderr.contains("The file is not valid YAML"), "{}", human.stderr);
    assert!(stderr.contains("bad.yaml") && stderr.contains("The YAML parser reported:") && stderr.contains("must be quoted"), "{}", human.stderr);
    insta::assert_json_snapshot!("seq_site_yaml_json", envelope);
    let rows = error_rows(&envelope);
    assert_eq!(rows.len(), 1, "{rows:?}");
    assert_eq!(rows[0].1, "source_yaml_syntax", "{rows:?}");
}

/// The real run of [`a_task_file_yaml_error_names_the_file_and_the_parse_stage`]
/// stops on the same parse failure.
#[test]
fn a_real_run_stops_at_the_task_file_yaml_error() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: t\n    task: ./bad.yaml\n";
    let fixture = sequence_fixture("seq-site-yaml-real", &[("seq.yaml", seq), ("bad.yaml", "kind: task\nprompt: [unclosed\n")]);
    let real = run(&fixture, &["sequence", "seq.yaml"]);
    assert!(prose(&real.stderr).contains("is not valid YAML"), "{}", real.stderr);
}

/// The control of [`a_task_file_yaml_error_names_the_file_and_the_parse_stage`]:
/// valid YAML reports nothing.
#[test]
fn a_valid_task_file_is_not_reported() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: t\n    task: ./bad.yaml\n";
    let control = sequence_fixture(
        "seq-site-yaml-control",
        &[("seq.yaml", seq), ("bad.yaml", "kind: task\nprompt: ./p.md\n"), ("p.md", "do it\n")],
    );
    let (json, envelope) = sequence_json(&control);
    assert_eq!(json.status.code(), Some(0), "{}", json.stdout);
    assert!(error_rows(&envelope).is_empty(), "{envelope:#}");
}

/// A step naming two executables: the real run stops at a one-based step
/// that lists every executable a step may declare. Control: one executable.
#[test]
fn an_exclusive_executable_names_the_one_based_step_and_the_choices() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: both\n    prompt: ./x.md\n    sequence: ./y.md\n";
    let fixture = sequence_fixture("seq-site-exclusive", &[("seq.yaml", seq), ("x.md", "x\n")]);
    let (human, envelope) = sequence_reports(&fixture);
    assert_eq!(human.status.code(), Some(2), "{}", human.stderr);
    insta::assert_snapshot!("seq_site_exclusive_human", portable_text(&fixture, &human.stderr));
    insta::assert_json_snapshot!("seq_site_exclusive_json", envelope);
}

/// The real run of [`an_exclusive_executable_names_the_one_based_step_and_the_choices`]:
/// its stop line names the one-based step and the choices.
#[test]
fn a_real_run_stops_at_the_exclusive_executable_step() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: both\n    prompt: ./x.md\n    sequence: ./y.md\n";
    let fixture = sequence_fixture("seq-site-exclusive-real", &[("seq.yaml", seq), ("x.md", "x\n")]);
    let real = run(&fixture, &["sequence", "seq.yaml"]);
    assert!(
        prose(&real.stderr).contains(
            "The run stopped at: step 1 declares more than one executable field (prompt, sequence); \
             a step declares at most one of compose, inline-compose, prompt, shell, side_effect, group, task, sequence"
        ),
        "{}",
        real.stderr
    );
}

/// The control of [`an_exclusive_executable_names_the_one_based_step_and_the_choices`]:
/// one executable reports nothing.
#[test]
fn a_single_executable_is_not_reported() {
    let control = sequence_fixture(
        "seq-site-exclusive-control",
        &[("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: both\n    prompt: ./x.md\n"), ("x.md", "x\n")],
    );
    let (json, envelope) = sequence_json(&control);
    assert_eq!(json.status.code(), Some(0), "{}", json.stdout);
    assert!(error_rows(&envelope).is_empty(), "{envelope:#}");
}

/// An unknown field on a task file: one row, the shipped schema's, located
/// at the key and attached to the task occurrence, with the near miss in its
/// suggestion list; the parser's refusal of the same key is not a second row. Control:
/// a key near nothing gets the schema's row with no did-you-mean.
#[test]
fn an_unknown_task_field_offers_its_near_miss() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: t\n    task: ./t.yaml\n";
    let fixture = sequence_fixture(
        "seq-site-unknown-field",
        &[("seq.yaml", seq), ("t.yaml", "kind: task\nprompt: ./x.md\nwhem: \"true\"\n"), ("x.md", "x\n")],
    );
    let (human, envelope) = sequence_reports(&fixture);
    assert_eq!(human.status.code(), Some(2), "{}", human.stderr);
    insta::assert_snapshot!("seq_site_unknown_field_human", portable_text(&fixture, &human.stderr));
    insta::assert_json_snapshot!("seq_site_unknown_field_json", envelope);
    let rows = error_rows(&envelope);
    assert_eq!(rows.len(), 1, "{envelope:#}");
    assert_eq!(rows[0].0, "parameters/unknown");
    assert_eq!(rows[0].1, "unknown_key");
    assert!(prose(&human.stderr).contains("Did you mean: - `when`"), "{}", human.stderr);
}

/// A key with no close candidate still produces one row with a removal hint.
#[test]
fn an_unknown_task_field_near_nothing_is_one_row() {
    let seq = "kind: sequence\nagent: goose\nsequence:\n  - name: t\n    task: ./t.yaml\n";
    let control = sequence_fixture(
        "seq-site-unknown-field-control",
        &[("seq.yaml", seq), ("t.yaml", "kind: task\nprompt: ./x.md\nzzzzzz: \"true\"\n"), ("x.md", "x\n")],
    );
    let (_, envelope) = sequence_json(&control);
    let rows = error_rows(&envelope);
    assert_eq!(rows.len(), 1, "{envelope:#}");
    assert_eq!(rows[0].0, "parameters/unknown", "{envelope:#}");
    assert_eq!(rows[0].1, "unknown_key", "{envelope:#}");
    let row = envelope["diagnostics"].as_array().unwrap().iter().find(|row| row["severity"] == "error").unwrap();
    assert_eq!(row["detail"]["offending_properties"], serde_json::json!(["zzzzzz"]), "{envelope:#}");
    assert!(row["message"].as_str().unwrap().contains("zzzzzz"), "{envelope:#}");
}

/// `agent: []` in a prompt document: one row, the provider selection's.
const EMPTY_AGENT_SEQ: &str = "kind: sequence\ndefault-values: {agent: goose}\nsequence:\n  - name: one\n    prompt: ./task.md\n";

/// `args` over a document whose `agent: []` is reported once, by the provider
/// selection row, and not again as a schema row.
fn assert_empty_agent_reported_once(name: &str, args: &[&str]) {
    let fixture = sequence_fixture(name, &[("seq.yaml", EMPTY_AGENT_SEQ), ("task.md", "---\nagent: []\n---\nTask body\n")]);
    let run = run(&fixture, args);
    let stderr = prose(&run.stderr);
    assert!(stderr.contains("an `agent` list needs at least one entry"), "{args:?}: {}", run.stderr);
    assert!(!stderr.contains("schema validation failed"), "{args:?}: one row per problem:\n{}", run.stderr);
    assert!(stderr.contains("found 1 error"), "{args:?}: {}", run.stderr);
}

#[test]
fn an_empty_agent_list_is_reported_once_in_a_dry_run() {
    assert_empty_agent_reported_once("seq-agent-empty-dry", &["sequence", "seq.yaml", "--dry-run"]);
}

#[test]
fn an_empty_agent_list_is_reported_once_when_a_real_run_stops() {
    assert_empty_agent_reported_once("seq-agent-empty-real", &["sequence", "seq.yaml"]);
}

/// The same value supplied by a task's `with:` is one row too.
#[test]
fn an_empty_agent_list_from_with_is_reported_once() {
    let inline = sequence_fixture(
        "seq-agent-empty-with",
        &[("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./p.md\n    with: { agent: [] }\n"), ("p.md", "hi\n")],
    );
    let inline_run = run(&inline, &["sequence", "seq.yaml", "--dry-run"]);
    assert!(prose(&inline_run.stderr).contains("found 1 error"), "{}", inline_run.stderr);
}

/// Control: a second schema problem in the same file keeps its schema row,
/// the task barrier's verdict, which refuses the literal `yolo` before the
/// hint is read.
#[test]
fn another_schema_problem_beside_an_empty_agent_list_keeps_its_row() {
    let control = sequence_fixture(
        "seq-agent-empty-control",
        &[("seq.yaml", EMPTY_AGENT_SEQ), ("task.md", "---\nagent: []\nyolo: maybe\n---\nTask body\n")],
    );
    let control_run = run(&control, &["sequence", "seq.yaml", "--dry-run"]);
    let stderr = prose(&control_run.stderr);
    assert!(stderr.contains("an `agent` list needs at least one entry"), "{}", control_run.stderr);
    assert!(stderr.contains("`/yolo` has the wrong type") && stderr.contains("\"maybe\" is not of type \"boolean\""), "{}", control_run.stderr);
    assert!(stderr.contains("found 2 errors"), "{}", control_run.stderr);
}

/// A directory holding the retired `kind: sequence` + `list:` form.
fn retired_list_fixture(name: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    install_provider_binary(&fixture, "claude");
    fs::write(fixture.cwd().join("roster.yaml"), "kind: sequence\nlist: [WezTerm]\n").unwrap();
    fixture
}

/// The migration advice (rename to `sequence:`, or set `kind: list`), never
/// "not a sequence document".
#[track_caller]
fn assert_retired_list_advice(text: &str) {
    let text = prose(text);
    assert!(text.contains("Rename `list:` to `sequence:`") && text.contains("set `kind: list`"), "{text}");
    assert!(!text.contains("not a sequence document"), "{text}");
}

/// The retired form run directly is refused at `list:` with its migration.
#[test]
fn the_retired_list_key_run_directly_is_refused_with_its_migration() {
    let fixture = retired_list_fixture("retired-list-run");
    let strict = run(&fixture, &["sequence", "roster.yaml", "--claude", "--yolo"]);
    assert!(!strict.status.success(), "{}", strict.stderr);
    assert_retired_list_advice(&strict.stderr);
}

/// The dry run of the same file agrees: one `list/unknown` and the
/// same advice.
#[test]
fn the_retired_list_key_dry_run_reports_its_migration() {
    let fixture = retired_list_fixture("retired-list-dry-run");
    let checked = run(&fixture, &["sequence", "roster.yaml", "--dry-run", "--json"]);
    let envelope: Value = serde_json::from_str(&checked.stdout).unwrap_or_else(|_| panic!("{}", checked.stdout));
    let codes: Vec<&str> =
        envelope["diagnostics"].as_array().unwrap().iter().filter_map(|diagnostic| diagnostic["code"].as_str()).collect();
    // Beside it, only the tasks the refused root leaves not checked.
    assert_eq!(codes, ["list/unknown", "dm.check.not_checked"], "{envelope:#}");
    let human = run(&fixture, &["sequence", "roster.yaml", "--dry-run"]);
    assert_retired_list_advice(&human.stderr);
}

#[test]
fn markdown_state_actions_each_report_once_and_keep_the_valid_sibling_preview() {
    let fixture = CliProcessFixture::named("dry-run-state-actions");
    install_provider_binary(&fixture, "goose");
    fs::write(fixture.cwd().join("run.md"), "---\nagent: goose\ninitialize: [{append_line: [effects.log, initialized]}]\nsequence:
  - name: refused
    prompt: null
    shell: []
  - name: kept
---\nReview {{ seq.name }}.\n").unwrap();

    let dry = run(&fixture, &["sequence", "run.md", "--dry-run", "--json"]);
    assert_eq!(dry.status.code(), Some(2), "{}", dry.stderr);
    let report: serde_json::Value = serde_json::from_str(&dry.stdout).unwrap();
    let diagnostics = report["diagnostics"].as_array().unwrap();
    let actions: Vec<_> = diagnostics.iter().filter(|d| d["code"] == "sequence/not-allowed").collect();
    assert_eq!(actions.len(), 2, "{report}");
    for (action, (property, line)) in actions.iter().zip([("prompt", 6), ("shell", 7)]) {
        assert_eq!(action["detail"]["property"], property);
        assert!(action["trail"].as_array().unwrap().iter().any(|frame| frame["property"] == format!("sequence[0].{property}")), "{action:#}");
        assert_eq!(action["detail"]["row"], 1);
        assert!(action["detail"].get("context").is_none());
        assert_eq!(action["location"]["line"], line);
        assert_eq!(action["location"]["column"], 5);
    }
    assert!(diagnostics.iter().any(|d| d["code"] == "composition.no_executable" && d["trail"][0]["label"] == "kept"));
    assert!(!fixture.cwd().join("effects.log").exists());
}

#[test]
fn whole_list_state_actions_keep_their_typed_sites_in_the_passive_report() {
    let fixture = CliProcessFixture::named("dry-run-list-state-actions");
    install_provider_binary(&fixture, "goose");
    let list = fixture.cwd().join("rows.yaml");
    fs::write(&list, include_str!("../fixtures/sequence-states/forbidden-actions.yaml")).unwrap();
    let owner = fixture.cwd().join("run.md");
    fs::write(&owner, "---\nagent: goose\nsequence: ./rows.yaml\ninitialize: [{append_line: [effects.log, initialized]}]\n---\nReview {{ seq.name }}.\n").unwrap();

    let dry = run(&fixture, &["sequence", "run.md", "--dry-run", "--json"]);
    assert_eq!(dry.status.code(), Some(2), "{}", dry.stderr);
    let report: Value = serde_json::from_str(&dry.stdout).unwrap();
    let diagnostics = report["diagnostics"].as_array().unwrap();
    let actions: Vec<_> = diagnostics.iter().filter(|d| d["code"] == "sequence/not-allowed").collect();
    assert_eq!(actions.len(), 4, "{report:#}");
    let owner_file = biscuit_file::canonicalize_simplified(&owner).unwrap();
    let list_file = biscuit_file::canonicalize_simplified(&list).unwrap();
    for (property, line, column, row, name) in [
        ("shell", 3, 3, Value::Null, Value::Null),
        ("prompt", 4, 3, Value::Null, Value::Null),
        ("task", 7, 5, Value::from(1), Value::from("draft")),
        ("group", 8, 5, Value::from(1), Value::from("draft")),
    ] {
        let action = actions.iter().find(|action| action["detail"]["property"] == property).unwrap();
        assert_eq!(action["location"]["line"], line, "{action:#}");
        assert_eq!(action["location"]["column"], column, "{action:#}");
        let detail = &action["detail"];
        assert!(detail.get("context").is_none());
        assert_eq!(detail["document"], biscuit_file::to_forward_slash_string(&owner_file), "{action:#}");
        assert_eq!(detail["source"], biscuit_file::to_forward_slash_string(&list_file), "{action:#}");
        assert_eq!(detail["property"], property, "{action:#}");
        assert_eq!(detail["row"], row, "{action:#}");
        assert_eq!(detail["name"], name, "{action:#}");
        assert_eq!(action["related"][0]["line"], 3, "{action:#}");
        assert_eq!(action["related"][0]["column"], 1, "{action:#}");
    }
    assert_eq!(diagnostics.iter().filter(|diagnostic| diagnostic["severity"] == "error").count(), actions.len(), "no duplicate or generic error accompanies the typed actions: {report:#}");
    assert!(!fixture.cwd().join("effects.log").exists());
}

macro_rules! selection_conflict {
    ($name:ident, $mode:literal, $file:literal, $body:literal, $($arg:literal),+) => {
        #[test]
        fn $name() {
            let fixture = CliProcessFixture::named(stringify!($name));
            fs::write(fixture.cwd().join($file), $body).unwrap();
            let result = run(&fixture, &[$mode, $file, $($arg),+, "--dry-run", "--json"]);
            assert_eq!(result.status.code(), Some(2), "{}", result.stdout);
            let envelope: Value = serde_json::from_str(&result.stdout).unwrap();
            assert_eq!(envelope["diagnostics"][0]["code"], "command/invalid-value", "{envelope:#}");
            let real = run(&fixture, &[$mode, $file, $($arg),+]);
            assert_eq!(real.status.code(), Some(2), "{}", real.stderr);
            assert!(!fixture.cwd().join("started").exists());
        }
    };
}

selection_conflict!(caller_shorthand_agent_conflicts_with_shorthand_flag,
    "compose", "doc.md", "Hello", "--claude", "agent=null");
selection_conflict!(caller_json_agent_conflicts_with_shorthand_flag,
    "inline-compose", "doc.md", "---\nprompt: Hello\n---\n", "--set", "{agent:null}", "--claude");
selection_conflict!(caller_shorthand_agent_conflicts_with_named_flag,
    "sequence", "seq.yaml", "kind: sequence\nsequence: []\n", "agent=goose", "--provider", "claude");
selection_conflict!(caller_json_agent_conflicts_with_named_flag,
    "compose", "doc.md", "Hello", "--provider=claude", "--set", "{agent:'goose'}");
selection_conflict!(caller_shorthand_model_conflicts_with_model_flag,
    "inline-compose", "doc.md", "---\nprompt: Hello\n---\n", "model=null", "-m", "sonnet");
selection_conflict!(caller_json_model_conflicts_with_model_flag,
    "sequence", "seq.yaml", "kind: sequence\nsequence: []\n", "--model", "sonnet", "--set", "{model:null}");

#[test]
fn configured_model_info_is_deduplicated_without_affecting_exit_status() {
    let fixture = CliProcessFixture::named("dry-run-model-info");
    install_provider_binary(&fixture, "claude");
    crate::common::write(&fixture.cwd().join(".claude/settings.json"), r#"{"model":12,"secret":"hidden-token"}"#);
    crate::common::write(&fixture.home().join(".claude/settings.json"), r#"{"model":"configured-model"}"#);
    fs::write(fixture.cwd().join("ask.md"), "Use {{ ctx.model }}.\n").unwrap();
    fs::write(fixture.cwd().join("seq.yaml"), "kind: sequence\nagent: claude\nsequence:\n  - {name: first, prompt: ask.md}\n  - {name: second, prompt: ask.md}\n").unwrap();
    let args = ["sequence", "seq.yaml", "--dry-run", "--json"];
    let result = run(&fixture, &args);
    assert_eq!(result.status.code(), Some(0), "{}", result.stdout);
    assert!(!result.stdout.contains("hidden-token"), "{}", result.stdout);
    let envelope: Value = serde_json::from_str(&result.stdout).unwrap();
    let rows: Vec<_> = envelope["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == "config.provider_default_unreadable").collect();
    assert_eq!(rows.len(), 1, "{envelope:#}");
    assert_eq!(rows[0]["detail"]["kind"], "invalid_type", "{envelope:#}");
    let models = envelope["models"].as_array().unwrap();
    assert_eq!(models.len(), 2, "{envelope:#}");
    assert!(models.iter().all(|row| row["model"] == "configured-model"
        && row["source"].as_str().unwrap().starts_with("Tier 6,")), "{envelope:#}");
    let result = run(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
    assert_eq!(result.status.code(), Some(0), "{}", result.stderr);
    assert_eq!(result.stdout.matches("Use configured-model.").count(), 2, "{}", result.stdout);
}

#[test]
fn null_data_defaults_are_refused_even_with_a_provider_flag() {
    let fixture = CliProcessFixture::named("dry-run-null-default-values");
    install_provider_binary(&fixture, "goose");
    fs::write(fixture.cwd().join("ask.md"), "Control prompt.\n").unwrap();
    let source = fixture.cwd().join("seq.yaml");
    let text = "kind: sequence\ndefault-values: {}\nsequence:\n  - {name: first, prompt: ./ask.md}\n";
    fs::write(&source, text).unwrap();
    let args = ["sequence", "seq.yaml", "--goose", "--dry-run", "--json"];
    let control = run(&fixture, &args);
    assert_eq!(control.status.code(), Some(0), "{}\n{}", control.stdout, control.stderr);

    let invalid = text.replace("default-values: {}", "default-values: null");
    fs::write(&source, &invalid).unwrap();
    let preview = run(&fixture, &args);
    assert_eq!(preview.status.code(), Some(2), "{}\n{}", preview.stdout, preview.stderr);
    let envelope: Value = serde_json::from_str(&preview.stdout).unwrap();
    let diagnostic = envelope["diagnostics"].as_array().unwrap().iter()
        .find(|row| row["code"] == "sequence/invalid-type").unwrap_or_else(|| panic!("{envelope:#}"));
    assert!(diagnostic["location"]["file"].as_str().unwrap().ends_with("seq.yaml"), "{diagnostic:#}");
    assert_eq!(diagnostic["location"]["line"], 2, "{diagnostic:#}");
    assert_eq!(diagnostic["detail"]["property"], "default-values", "{diagnostic:#}");
    assert_eq!(diagnostic["detail"]["key"], Value::Null, "{diagnostic:#}");
    assert_eq!(fs::read_to_string(&source).unwrap(), invalid);
}

#[test]
fn a_reserved_task_input_blocks_a_live_sequence_before_initialize() {
    let fixture = CliProcessFixture::named("live-reserved-task-input");
    install_provider_binary(&fixture, "claude");
    let source = include_str!("../fixtures/check/codes/task_with_reserved/finding/seq.yaml");
    fs::write(fixture.cwd().join("seq.yaml"), source).unwrap();
    fs::write(fixture.cwd().join("ask.md"), "Control prompt.\n").unwrap();
    let live = run(&fixture, &["sequence", "seq.yaml", "--silent"]);
    assert_eq!(live.status.code(), Some(1), "{}\n{}", live.stdout, live.stderr);
    assert!(prose(&live.stderr).contains("sequence/not-allowed"), "{}", live.stderr);
    assert!(!fixture.cwd().join("started.log").exists());
    assert_eq!(fs::read_to_string(fixture.cwd().join("seq.yaml")).unwrap(), source);
}

#[test]
fn a_schema_model_default_is_a_tier_five_input() {
    let fixture = CliProcessFixture::named("dry-run-schema-model");
    install_provider_binary(&fixture, "opencode");
    fs::write(fixture.cwd().join("doc.md"), "---\nagent: opencode\n$schema:\n  model: string(default('fixture/model'))\n---\nUse {{ ctx.model }}.\n").unwrap();
    let result = run(&fixture, &["compose", "doc.md", "--dry-run", "--json"]);
    assert_eq!(result.status.code(), Some(0), "{}", result.stdout);
    let envelope: Value = serde_json::from_str(&result.stdout).unwrap();
    assert_eq!(envelope["models"][0]["model"], "fixture/model", "{envelope:#}");
    assert!(envelope["models"][0]["source"].as_str().unwrap().starts_with("Tier 5"), "{envelope:#}");
}

#[test]
fn silent_dry_run_refuses_a_missing_agent_even_when_stderr_is_a_terminal() {
    let fixture = CliProcessFixture::named("dry-run-silent-no-agent");
    fs::write(fixture.cwd().join("doc.md"), "Hello.\n").unwrap();
    let result = fixture.command().env("CLAUDINE_TEST_DRY_RUN_TERMINAL", "stderr")
        .args(["compose", "doc.md", "--silent", "--dry-run", "--json"]).output().unwrap();
    assert_eq!(result.status.code(), Some(2), "{}", String::from_utf8_lossy(&result.stdout));
    let envelope: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(envelope["diagnostics"][0]["code"], "agent/missing", "{envelope:#}");
    assert_eq!(envelope["diagnostics"][0]["severity"], "error", "{envelope:#}");
}

/// The passive check's own task findings send a reason token and only the
/// facts `claudine_cli.document_check_sequence` claims, and render from their
/// template rather than the check's own sentence.
#[test]
fn document_check_task_findings_send_tokens_their_producer_claims() {
    let contract = darkmatter::user_events::producer_contracts::PRODUCER_CONTRACTS.iter()
        .find(|contract| contract.id == "claudine_cli.document_check_sequence").unwrap();
    for (code, classification, reason, sentence) in [
        ("multiple_executables", "sequence/conflict", "exclusive_executable", "This task declares more than one executable: shell, prompt"),
        ("no_executable", "sequence/missing", "no_executable", "compose the body of `seq.yaml`, and a YAML file has no body"),
    ] {
        let root = biscuit_test_harness::manifest_dir!().join("tests/fixtures/check/codes").join(code).join("finding");
        let fixture = CliProcessFixture::named("dry-run-task-producer");
        copy_tree(&root, fixture.cwd());
        install_provider_binary(&fixture, "claude");
        let line = fs::read_to_string(fixture.cwd().join("args.txt")).unwrap();
        let args: Vec<&str> = line.split_whitespace().chain(["--dry-run", "--json"]).collect();
        let run = run_without_model_env(&fixture, &args);
        let envelope: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|_| panic!("{code}: {}", run.stdout));
        let row = envelope["diagnostics"].as_array().unwrap().iter().find(|row| row["code"] == classification)
            .unwrap_or_else(|| panic!("{code}: no {classification} row:\n{}", run.stdout));
        assert_eq!(row["detail"]["reason"], reason, "{row:#}");
        assert!(contract.codes.contains(&classification));
        for path in darkmatter::user_events::producer_contracts::observed_paths(&row["detail"]) {
            assert!(contract.supplies.contains(&path.as_str()), "{code}: unclaimed {path}: {row:#}");
        }
        assert_ne!(row["title"], classification, "{row:#}");
        assert_ne!(row["message"], "The message for this event could not be prepared.", "{row:#}");
        assert!(row["message"].as_str().unwrap().contains(sentence), "{code}: {row:#}");
        assert!(!row["message"].as_str().unwrap().contains("this task"), "the check's own sentence is not quoted: {row:#}");
    }
}

/// The passive check's parameter findings send a reason token and only the
/// facts `claudine.document_check` claims, and render from their template.
#[test]
fn document_check_parameter_findings_send_tokens_their_producer_claims() {
    let contract = darkmatter::user_events::producer_contracts::PRODUCER_CONTRACTS.iter()
        .find(|contract| contract.id == "claudine.document_check").unwrap();
    for (code, classification, reason) in [
        ("file_choice_pending", "parameters/ambiguous", "file_choice_pending"),
        ("selection_key_as_data", "parameters/invalid-value", "selection_key_as_data"),
    ] {
        let root = biscuit_test_harness::manifest_dir!().join("tests/fixtures/check/codes").join(code).join("finding");
        let fixture = CliProcessFixture::named("dry-run-parameter-producer");
        copy_tree(&root, fixture.cwd());
        install_provider_binary(&fixture, "claude");
        let line = fs::read_to_string(fixture.cwd().join("args.txt")).unwrap();
        let args: Vec<&str> = line.split_whitespace().chain(["--dry-run", "--json"]).collect();
        let run = run_without_model_env(&fixture, &args);
        let envelope: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|_| panic!("{code}: {}", run.stdout));
        let row = envelope["diagnostics"].as_array().unwrap().iter().find(|row| row["code"] == classification)
            .unwrap_or_else(|| panic!("{code}: no {classification} row:\n{}", run.stdout));
        assert_eq!(row["detail"]["reason"], reason, "{row:#}");
        assert!(contract.codes.contains(&classification));
        for path in darkmatter::user_events::producer_contracts::observed_paths(&row["detail"]) {
            assert!(contract.supplies.contains(&path.as_str()), "{code}: unclaimed {path}: {row:#}");
        }
        assert_ne!(row["title"], classification, "{row:#}");
        assert_ne!(row["message"], "The message for this event could not be prepared.", "{row:#}");
    }
}
