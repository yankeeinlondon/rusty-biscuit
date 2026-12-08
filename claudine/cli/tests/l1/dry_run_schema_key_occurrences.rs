//! Schema-key findings of a sequence's passive check belong to task
//! occurrences: each loaded document is judged once, and each verdict is
//! reported under every occurrence that uses the object it names, with that
//! occurrence's trail, located at the authored key. The parser's refusal of
//! the same key, and a formal file's aggregate refusal made of such keys, are
//! not second rows; a catalog entry no step selects reports nothing. The
//! parity case runs the schema-key fixture shared with DMLS and the embedded
//! validator through the shipped CLI.

use std::fs;

use serde_json::Value;

use crate::common::CliProcessFixture;

const PARITY_DOCUMENT: &str = include_str!("../../../lib/tests/fixtures/schema_keys/sequence.yaml");
const PARITY_EXPECTED: &str = include_str!("../../../lib/tests/fixtures/schema_keys/expected.json");

/// A fixture holding `files`, with a `goose` the check only looks up.
fn fixture(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    for binary in ["goose", "claude"] {
        let path = fixture.bin_dir().join(format!("{binary}{}", std::env::consts::EXE_SUFFIX));
        fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    fixture
}

/// The exit code and JSON envelope of `claudine sequence <root> --dry-run --json`.
fn check_json(fixture: &CliProcessFixture, root: &str) -> (Option<i32>, Value) {
    let output = fixture.command().args(["sequence", root, "--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    (output.status.code(), envelope)
}

/// One row, reduced to what an occurrence check compares.
#[derive(Debug, PartialEq)]
struct Row {
    code: String,
    severity: String,
    /// A parameters row's reason token and the keys it names, as
    /// `token (key, …)`; any other row's reason or message.
    reason: String,
    /// A parameters row's typed remedy: the schema's replacement for a
    /// removed key, or the declared keys an unknown key may mean.
    hint: Option<String>,
    /// The file name, line, and column of the row's source.
    at: Option<(String, Option<u64>, Option<u64>)>,
    /// Each trail frame as `label@property`.
    trail: Vec<String>,
}

fn rows(envelope: &Value) -> Vec<Row> {
    envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| Row {
            code: row["code"].as_str().unwrap().to_string(),
            severity: row["severity"].as_str().unwrap().to_string(),
            // A `sequence/*` template writes its message from typed facts.
            reason: if row["code"] == "dm.check.not_checked" || row["code"] == "composition.no_executable" {
                assert_eq!(row["severity"], "info", "{row:#}");
                row["message"].as_str().unwrap().to_string()
            } else if is_parameters(row) {
                parameter_reason(row)
            } else if row["code"].as_str().is_some_and(|code| code.starts_with("sequence/")) {
                row["message"].as_str().unwrap().replace("\\`", "`")
            } else if row["code"] == "lifecycle/removed" {
                format!("{} ({})", row["detail"]["reason"].as_str().unwrap(), row["detail"]["name"].as_str().unwrap())
            } else { row["detail"]["reason"].as_str().unwrap_or_else(|| panic!("a typed key finding reason: {row:#}")).to_string() },
            hint: if is_parameters(row) { parameter_remedy(&row["detail"]) } else { row["detail"]["hint"].as_str().map(ToString::to_string) },
            at: row["location"]["file"].as_str().map(|file| {
                let name = file.replace('\\', "/").rsplit('/').next().unwrap().to_string();
                (name, row["location"]["line"].as_u64(), row["location"]["column"].as_u64())
            }),
            trail: row["trail"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|frame| format!("{}@{}", frame["label"].as_str().unwrap(), frame["property"].as_str().unwrap()))
                .collect(),
        })
        .collect()
}

fn is_parameters(row: &Value) -> bool {
    row["code"].as_str().is_some_and(|code| code.starts_with("parameters/"))
}

/// `token (key, …)`: the undeclared keys an unknown-key row lists, or else
/// the last segment of the property it names.
fn parameter_reason(row: &Value) -> String {
    let detail = &row["detail"];
    let token = detail["reason"].as_str().unwrap_or_else(|| panic!("a typed key finding reason: {row:#}"));
    let keys: Vec<&str> = match detail["offending_properties"].as_array() {
        Some(keys) => keys.iter().filter_map(Value::as_str).collect(),
        None => detail["property"].as_str().and_then(|property| property.rsplit('/').next()).into_iter().collect(),
    };
    format!("{token} ({})", keys.join(", "))
}

fn parameter_remedy(detail: &Value) -> Option<String> {
    detail["replacement"].as_str().map(ToString::to_string).or_else(|| {
        detail["suggestions"].as_array().map(|keys| keys.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "))
    })
}

/// The rows of `envelope` that are errors or warnings.
fn findings(envelope: &Value) -> Vec<Row> {
    rows(envelope).into_iter().filter(|row| row.severity != "info").collect()
}

fn at(file: &str, line: u64, column: u64) -> Option<(String, Option<u64>, Option<u64>)> {
    Some((file.to_string(), Some(line), Some(column)))
}

const WHEM_MESSAGE: &str = "unknown_key (whem)";
const WHEM_HINT: &str = "when";
const WTH_MESSAGE: &str = "near_miss_key (wth)";
const WTH_HINT: &str = "with";
/// The near-miss advisory as a report renders it.
const WTH_TEXT: &str = "wth` is not a declared key, so its value is kept";

fn whem(at: Option<(String, Option<u64>, Option<u64>)>, trail: &[&str]) -> Row {
    Row {
        code: "parameters/unknown".into(),
        severity: "error".into(),
        reason: WHEM_MESSAGE.into(),
        hint: Some(WHEM_HINT.into()),
        at,
        trail: trail.iter().map(ToString::to_string).collect(),
    }
}

fn wth(at: Option<(String, Option<u64>, Option<u64>)>, trail: &[&str]) -> Row {
    Row {
        code: "parameters/unknown".into(),
        severity: "warn".into(),
        reason: WTH_MESSAGE.into(),
        hint: Some(WTH_HINT.into()),
        at,
        trail: trail.iter().map(ToString::to_string).collect(),
    }
}

/// R1-F7.1: a standalone `kind: task` file's typo is one located row at the
/// task occurrence, not a schema row plus the parser's.
#[test]
fn a_task_files_typo_is_one_row_at_the_task() {
    let fixture = fixture(
        "keys-task-file",
        &[
            ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: t\n    task: ./t.yaml\n"),
            ("t.yaml", "kind: task\nprompt: ./x.md\nwhem: \"true\"\n"),
            ("x.md", "x\n"),
        ],
    );
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    assert_eq!(findings(&envelope), vec![whem(at("t.yaml", 3, 1), &["t@sequence[0]"])]);
}

/// R1-F7.2: an inline group leg in a formal YAML sequence: one verdict under
/// the leg, with no aggregate `kind: sequence` refusal or parser row.
#[test]
fn a_formal_files_inline_leg_typo_is_one_row_under_the_leg() {
    let fixture = fixture(
        "keys-formal-leg",
        &[
            (
                "seq.yaml",
                "kind: sequence\nagent: goose\nsequence:\n  - name: g\n    group:\n      tasks:\n        - name: leg\n          prompt: ./x.md\n          whem: \"true\"\n",
            ),
            ("x.md", "x\n"),
        ],
    );
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    assert_eq!(
        findings(&envelope),
        vec![whem(at("seq.yaml", 9, 11), &["g@sequence[0]", "leg@sequence[0].group.tasks[0].whem"])]
    );
}

/// R1-F7.3: a referenced group file's leg: one verdict under the leg.
#[test]
fn a_group_files_leg_typo_is_one_row_under_the_leg() {
    let fixture = fixture(
        "keys-group-file",
        &[
            ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: g\n    group: ./g.yaml\n"),
            ("g.yaml", "kind: group\ntasks:\n  - name: leg\n    prompt: ./x.md\n    whem: \"true\"\n"),
            ("x.md", "x\n"),
        ],
    );
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    assert_eq!(findings(&envelope), vec![whem(at("g.yaml", 5, 5), &["g@sequence[0]", "leg@tasks[0].whem"])]);
}

/// The advice of a root that runs the step `s` (with `wth` beside its
/// `prompt`) twice, the child list written by `child`: one row per
/// occurrence, each with its trail.
fn twice(name: &str, child: Option<(&str, &str)>) -> Vec<Row> {
    let step = "  - name: s\n    prompt: ./x.md\n    wth: {}\n";
    let root = match child {
        Some((file, _)) => format!("kind: sequence\nagent: goose\nsequence:\n  - name: a\n    sequence: ./{file}\n  - name: b\n    sequence: ./{file}\n"),
        None => {
            let nested = step.lines().map(|line| format!("    {line}\n")).collect::<String>();
            format!("kind: sequence\nagent: goose\nsequence:\n  - name: a\n    sequence:\n{nested}  - name: b\n    sequence:\n{nested}")
        }
    };
    let mut files = vec![("seq.yaml", root.as_str()), ("x.md", "x\n")];
    let child_text = child.map(|(file, wrap)| (file, wrap.replace("STEP", step)));
    if let Some((file, text)) = &child_text {
        files.push((file, text.as_str()));
    }
    let fixture = fixture(name, &files);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(1), "{envelope:#}");
    findings(&envelope)
}

/// R1-F7.4: a referenced formal YAML sequence used twice: one advisory per
/// occurrence, located at the key, each with its occurrence's trail.
#[test]
fn a_yaml_sequence_used_twice_advises_each_occurrence() {
    let rows = twice("keys-yaml-twice", Some(("child.yaml", "kind: sequence\nsequence:\nSTEP")));
    assert_eq!(
        rows,
        vec![
            wth(at("child.yaml", 5, 5), &["a@sequence[0]", "s@sequence[0].wth"]),
            wth(at("child.yaml", 5, 5), &["b@sequence[1]", "s@sequence[0].wth"]),
        ]
    );
}

/// Inline YAML children give the same advice as referenced YAML children,
/// with a separate authored trail for each occurrence.
#[test]
fn inline_yaml_sequences_advise_as_their_referenced_equivalents() {
    let yaml = twice("keys-yaml-twice", Some(("child.yaml", "kind: sequence\nsequence:\nSTEP")));
    let inline = twice("keys-inline-twice", None);
    let advice = |rows: &[Row]| rows.iter().map(|row| (row.code.clone(), row.reason.clone(), row.hint.clone())).collect::<Vec<_>>();
    assert_eq!(advice(&inline), advice(&yaml));
    assert_eq!(
        inline.iter().map(|row| row.trail.clone()).collect::<Vec<_>>(),
        vec![
            vec!["a@sequence[0]".to_string(), "s@sequence[0].sequence[0].wth".to_string()],
            vec!["b@sequence[1]".to_string(), "s@sequence[1].sequence[0].wth".to_string()],
        ]
    );
}

#[test]
fn a_called_markdown_sequence_locates_the_action_and_marks_both_calls_unchecked() {
    let fixture = fixture("keys-markdown-state-refusal", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - {name: a, sequence: ./child.md}\n  - {name: b, sequence: ./child.md}\n"),
        ("child.md", "---\nkind: sequence\nsequence:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n---\nStep body.\n"),
        ("x.md", "A refused row must not preview this prompt.\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let errors = findings(&envelope);
    let [refusal] = errors.as_slice() else { panic!("{envelope:#}") };
    assert_eq!(refusal.code, "sequence/not-allowed");
    assert_eq!(refusal.at, at("child.md", 5, 5));
    let paths = rows(&envelope);
    for outer in ["a@sequence[0]", "b@sequence[1]"] {
        assert!(paths.iter().any(|row| row.code == "dm.check.not_checked"
            && row.trail.first().map(String::as_str) == Some(outer)), "{envelope:#}");
    }
    assert!(!envelope.to_string().contains("A refused row must not preview this prompt"));
}

/// R1-F7.6: a root open step's near miss is one advisory under the
/// authored step; `when` on a step, a closed leg, and a task file is legal
/// and reported by nothing.
#[test]
fn a_root_steps_near_miss_is_advised_and_legal_when_is_not() {
    let fixture = fixture(
        "keys-root-when",
        &[
            (
                "seq.yaml",
                "kind: sequence\nagent: goose\nsequence:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n    when: \"true\"\n  - name: g\n    group:\n      tasks:\n        - name: leg\n          prompt: ./x.md\n          when: \"true\"\n  - name: t\n    task: ./t.yaml\n",
            ),
            ("t.yaml", "kind: task\nprompt: ./x.md\nwhen: \"true\"\n"),
            ("x.md", "x\n"),
        ],
    );
    let (_, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(findings(&envelope), vec![wth(at("seq.yaml", 6, 5), &["s@sequence[0].wth"])]);
}

const CATALOG_ROOT: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: g\n    group: second@./cat.yaml\n";

/// R1-F7.7: a typo in a catalog entry no step selects is not reported, and
/// the run's exit reflects the selected entry only.
#[test]
fn an_unselected_catalog_entry_reports_nothing() {
    let fixture = fixture(
        "keys-catalog-unselected",
        &[
            ("seq.yaml", CATALOG_ROOT),
            (
                "cat.yaml",
                "kind: group-catalog\ngroups:\n  - name: first\n    tasks:\n      - name: a\n        prompt: ./x.md\n        whem: \"true\"\n  - name: second\n    tasks:\n      - name: b\n        prompt: ./x.md\n",
            ),
            ("x.md", "x\n"),
        ],
    );
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(0), "{envelope:#}");
    assert_eq!(findings(&envelope), Vec::new());
}

/// The control of [`an_unselected_catalog_entry_reports_nothing`]: the
/// selected entry's own keys are reported, a leg's under the leg, and the
/// entry's under the task that selects it.
#[test]
fn a_selected_catalog_entrys_keys_are_reported_at_their_occurrence() {
    let catalog = |second: &str| {
        format!(
            "kind: group-catalog\ngroups:\n  - name: first\n    tasks:\n      - name: a\n        prompt: ./x.md\n  - name: second\n{second}    tasks:\n      - name: b\n        prompt: ./x.md\n        whem: \"true\"\n"
        )
    };
    let leg = fixture("keys-catalog-leg", &[("seq.yaml", CATALOG_ROOT), ("cat.yaml", &catalog("")), ("x.md", "x\n")]);
    let (code, envelope) = check_json(&leg, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    assert_eq!(findings(&envelope), vec![whem(at("cat.yaml", 11, 9), &["g@sequence[0]", "b@groups[1].tasks[0].whem"])]);

    // The parser stops at the entry's removed key before reading its legs,
    // so both verdicts are the selecting task's.
    let entry = fixture(
        "keys-catalog-entry",
        &[("seq.yaml", CATALOG_ROOT), ("cat.yaml", &catalog("    execution: parallel\n")), ("x.md", "x\n")],
    );
    let (code, envelope) = check_json(&entry, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let rows = findings(&envelope);
    assert_eq!(rows.len(), 2, "{rows:#?}");
    assert_eq!(rows[0].code, "parameters/removed");
    assert_eq!(rows[0].at, at("cat.yaml", 8, 5));
    assert_eq!(rows[0].trail, vec!["g@sequence[0]".to_string()]);
    assert_eq!(rows[1], whem(at("cat.yaml", 12, 9), &["g@sequence[0]"]));
}

/// R1-F7.8 and R1-F7.9: two occurrences of one child file whose prompt is
/// missing keep their missing-document rows apart, and every `not checked`
/// row carries its occurrence's trail.
#[test]
fn repeated_occurrences_keep_their_trails_on_unchecked_rows() {
    let fixture = fixture(
        "keys-unchecked-twice",
        &[
            ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: a\n    sequence: ./child.yaml\n  - name: b\n    sequence: ./child.yaml\n"),
            ("child.yaml", "kind: sequence\nsequence:\n  - name: s\n    prompt: ./missing.md\n"),
        ],
    );
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let rows = rows(&envelope);
    let missing: Vec<_> = rows.iter().filter(|row| row.code == "sequence/missing-file").map(|row| row.trail.clone()).collect();
    assert_eq!(
        missing,
        vec![
            vec!["a@sequence[0]".to_string(), "s@sequence[0].prompt".to_string()],
            vec!["b@sequence[1]".to_string(), "s@sequence[0].prompt".to_string()],
        ]
    );
    let unchecked: Vec<_> = rows.iter().filter(|row| row.code == "dm.check.not_checked").map(|row| (row.reason.clone(), row.trail.clone())).collect();
    let trail = |outer: &str| vec![outer.to_string(), "s@sequence[0]".to_string()];
    assert_eq!(
        unchecked,
        vec![
            ("not checked: provider (the prompt file could not be read)".to_string(), trail("a@sequence[0]")),
            ("not checked: inputs (the prompt file could not be read)".to_string(), trail("a@sequence[0]")),
            ("not checked: provider (the prompt file could not be read)".to_string(), trail("b@sequence[1]")),
            ("not checked: inputs (the prompt file could not be read)".to_string(), trail("b@sequence[1]")),
        ]
    );
}

/// A child file whose first occurrence fails to load is still read by the
/// second, not refused as a cycle: each occurrence reports the removed key,
/// and the real run still stops at the parser's own typed error.
#[test]
fn a_failed_occurrence_does_not_make_the_next_one_a_cycle() {
    let fixture = fixture(
        "keys-failed-twice",
        &[
            ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: a\n    sequence: ./child.yaml\n  - name: b\n    sequence: ./child.yaml\n"),
            ("child.yaml", "kind: sequence\nfail_fast: true\nsequence:\n  - name: s\n    prompt: ./x.md\n"),
            ("x.md", "x\n"),
        ],
    );
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let rows = findings(&envelope);
    assert_eq!(
        rows.iter().map(|row| (row.code.as_str(), row.at.clone(), row.trail.clone())).collect::<Vec<_>>(),
        vec![
            ("parameters/removed", at("child.yaml", 2, 1), vec!["a@sequence[0]".to_string()]),
            ("parameters/removed", at("child.yaml", 2, 1), vec!["b@sequence[1]".to_string()]),
        ]
    );

    let real = fixture.command().args(["sequence", "seq.yaml"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&real.stderr);
    assert_eq!(real.status.code(), Some(1), "{stderr}");
    assert!(stderr.contains("The run stopped at: `fail_fast` uses the removed `fail_fast` grammar"), "{stderr}");
}

/// The parity document is the same file the embedded validator and DMLS
/// check, whether the CLI runs it directly or reaches it through a reference.
fn parity_fixture() -> CliProcessFixture {
    fixture("keys-parity", &[
        ("sequence.yaml", PARITY_DOCUMENT),
        ("ask.md", "ask\n"),
        ("ref.md", "---\nagent: goose\nsequence: ./sequence.yaml\n---\n"),
        ("outer.yaml", "sequence:\n  - name: parity\n    sequence: ./sequence.yaml\n"),
    ])
}

#[test]
fn the_cli_reports_the_direct_parity_fixture_findings() {
    assert_parity_rows(&parity_fixture(), "sequence.yaml");
}

#[test]
fn the_cli_reports_the_nested_parity_fixture_findings() {
    assert_parity_rows(&parity_fixture(), "outer.yaml");
}

#[test]
fn the_cli_reports_the_referenced_parity_fixture_findings() {
    assert_parity_rows(&parity_fixture(), "ref.md");
}

/// A native key finding in the `token (key)` shape of [`parameter_reason`].
fn native_reason(finding: &Value) -> String {
    let code = finding["code"].as_str().unwrap();
    let message = finding["message"].as_str().unwrap();
    let keys: Vec<&str> = if code == "dm.schema.unknown_key" {
        message.split('\'').skip(1).step_by(2).collect()
    } else {
        message.split('`').nth(1).into_iter().collect()
    };
    format!("{} ({})", code.trim_start_matches("dm.schema."), keys.join(", "))
}

/// The typed remedy a native hint becomes: a removed key's replacement, or
/// the one key a "did you mean" hint names.
fn native_remedy(finding: &Value) -> Option<String> {
    let hint = finding["hint"].as_str()?;
    if finding["code"] == "dm.schema.removed_key" {
        return Some(hint.to_string());
    }
    hint.strip_prefix("did you mean `").and_then(|rest| rest.strip_suffix("`?")).map(ToString::to_string)
}

fn assert_parity_rows(fixture: &CliProcessFixture, root: &str) {
    let (_, envelope) = check_json(fixture, root);
    let expected: Vec<Value> = serde_json::from_str(PARITY_EXPECTED).unwrap();
    let key_rows: Vec<Row> = rows(&envelope).into_iter().filter(|row| matches!(row.code.as_str(), "parameters/unknown" | "parameters/removed")).collect();
    let mut expected_rows: Vec<_> = expected
        .iter()
        .map(|finding| {
            (
                match finding["code"].as_str().unwrap() {
                    "dm.schema.unknown_key" | "dm.schema.near_miss_key" => "parameters/unknown",
                    "dm.schema.removed_key" => "parameters/removed",
                    other => panic!("unexpected native key fixture code: {other}"),
                }.to_string(),
                match finding["severity"].as_str().unwrap() { "warning" => "warn", value => value }.to_string(),
                native_reason(finding),
                native_remedy(finding),
                at("sequence.yaml", finding["line"].as_u64().unwrap(), finding["column"].as_u64().unwrap()),
            )
        })
        .collect();
    let mut published: Vec<_> = key_rows
        .into_iter()
        .map(|row| (row.code, row.severity, row.reason, row.hint, row.at))
        .collect();
    expected_rows.sort();
    published.sort();
    assert_eq!(published, expected_rows, "{root}: {envelope:#}");
}

#[test]
fn an_already_authored_group_option_is_never_a_rename_target() {
    let sequence = |limit: &str| format!(
        "kind: sequence\nagent: goose\nsequence:\n  - name: group\n    group:\n{limit}      max_paralel: 2\n      tasks: [{{name: leg, prompt: ./x.md}}]\n",
    );
    let fixture = fixture("keys-already-authored-group-option", &[
        ("seq.yaml", &sequence("      max_parallel: 1\n")),
        ("x.md", "x\n"),
    ]);
    let (_, envelope) = check_json(&fixture, "seq.yaml");
    let findings = findings(&envelope);
    assert_eq!(findings.len(), 1, "{envelope:#}");
    assert_eq!(findings[0].code, "parameters/unknown");
    assert_eq!(findings[0].reason, "unknown_key (max_paralel)");
    assert_eq!(findings[0].hint, None, "an authored key is never offered as the rename");

    fs::write(fixture.cwd().join("seq.yaml"), sequence("")).unwrap();
    let (_, control) = check_json(&fixture, "seq.yaml");
    let control = rows(&control);
    assert_eq!(control.iter().find(|row| row.code == "parameters/unknown").unwrap().hint.as_deref(), Some("max_parallel"));
}

#[test]
fn a_template_supplied_prompt_accepts_the_overlay_key_advice() {
    let source = |overlay: &str| format!(
        "kind: sequence\nagent: goose\ntemplate: {{prompt: ./ask.md}}\nsequence:\n  - name: ask\n    {overlay}: {{}}\n",
    );
    let fixture = fixture("keys-template-prompt", &[
        ("sequence.yaml", &source("wth")),
        ("ask.md", "ask\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "sequence.yaml");
    assert_eq!(code, Some(1), "{envelope:#}");
    assert_eq!(findings(&envelope), vec![wth(at("sequence.yaml", 6, 5), &["ask@sequence[0].wth"])]);

    fs::write(fixture.cwd().join("sequence.yaml"), source("with")).unwrap();
    let (code, envelope) = check_json(&fixture, "sequence.yaml");
    assert_eq!(code, Some(0), "{envelope:#}");
    assert!(findings(&envelope).is_empty(), "{envelope:#}");
}

#[test]
fn a_template_supplied_shell_suppresses_a_competing_prompt_rename() {
    let source = |executable: &str| format!(
        "kind: sequence\ntemplate: {{shell: echo ok}}\nsequence:\n  - name: shell\n    {executable}: ./ask.md\n",
    );
    let fixture = fixture("keys-template-executable", &[
        ("sequence.yaml", &source("promt")),
        ("ask.md", "ask\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "sequence.yaml");
    assert_eq!(code, Some(0), "{envelope:#}");
    assert!(findings(&envelope).is_empty(), "{envelope:#}");

    fs::write(fixture.cwd().join("sequence.yaml"), source("prompt")).unwrap();
    let (code, envelope) = check_json(&fixture, "sequence.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let rows = findings(&envelope);
    assert_eq!(rows.len(), 1, "{envelope:#}");
    assert_eq!(rows[0].code, "sequence/conflict", "{envelope:#}");
    assert!(rows[0].reason.contains("declares more than one executable: prompt, shell"), "{envelope:#}");
}

#[test]
fn an_existing_companion_option_suppresses_an_incompatible_executable_rename() {
    let source = |overlay: &str| format!(
        "kind: sequence\nagent: goose\nprologue: ./draft.md\nsequence:\n  - name: draft\n    shel: echo ok\n{overlay}",
    );
    let fixture = fixture("keys-companion-option", &[
        ("sequence.yaml", &source("    with: {}\n")),
        ("draft.md", "Draft body.\n"),
    ]);
    let (_, envelope) = check_json(&fixture, "sequence.yaml");
    assert!(rows(&envelope).iter().all(|row| row.code != "parameters/unknown"), "{envelope:#}");

    fs::write(fixture.cwd().join("sequence.yaml"), source("")).unwrap();
    let (code, envelope) = check_json(&fixture, "sequence.yaml");
    assert_eq!(code, Some(1), "{envelope:#}");
    let rows = findings(&envelope);
    assert_eq!(rows.len(), 1, "{envelope:#}");
    assert_eq!(rows[0].code, "parameters/unknown");
    assert_eq!(rows[0].hint.as_deref(), Some("shell"));
}

fn root_reference(reference: &str) -> String {
    format!("agent: goose\nsequence: '{reference}'\n")
}

fn legacy_markdown_reference(reference: &str) -> String {
    format!("---\nagent: goose\nsequence: '{reference}'\n---\n")
}

fn nested_reference(reference: &str) -> String {
    format!("kind: sequence\nagent: goose\nsequence:\n  - name: outer\n    sequence: '{reference}'\n")
}

macro_rules! referenced_key_case {
    ($name:ident, $file:literal, $source:literal, $reference:literal, $root:ident, $line:literal, $column:literal, $trail:expr) => {
        mod $name {
            use super::*;

            fn check(key: &str) -> (Option<i32>, Value) {
                let root = $root($reference);
                let source = $source.replace("wth", key);
                let entry = if root.starts_with("---\n") { "seq.md" } else { "seq.yaml" };
                let fixture = fixture(stringify!($name), &[(entry, &root), ($file, &source), ("x.md", "x\n")]);
                check_json(&fixture, entry)
            }

            #[test]
            fn typo_at_its_authored_key() {
                let (code, envelope) = check("wth");
                assert_eq!(code, Some(1), "{envelope:#}");
                assert_eq!(findings(&envelope), vec![wth(at($file, $line, $column), $trail)]);
            }

            #[test]
            fn corrected_key_is_clean() {
                let (code, envelope) = check("with");
                assert_eq!(code, Some(0), "{envelope:#}");
                assert!(findings(&envelope).is_empty(), "{envelope:#}");
            }

            #[test]
            fn unrelated_data_key_is_clean() {
                let (code, envelope) = check("project");
                assert_eq!(code, Some(0), "{envelope:#}");
                assert!(findings(&envelope).is_empty(), "{envelope:#}");
            }
        }
    };
}

referenced_key_case!(whole_yaml_at_invocation, "steps.yaml",
    "kind: sequence\nsequence:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n",
    "./steps.yaml", root_reference, 5, 5, &["s@sequence[0].wth"]);
referenced_key_case!(whole_yaml_from_markdown_invocation, "steps.yaml",
    "kind: sequence\nsequence:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n",
    "./steps.yaml", legacy_markdown_reference, 5, 5, &["s@sequence[0].wth"]);
referenced_key_case!(whole_yaml_template_at_invocation, "steps.yaml",
    "kind: sequence\ntemplate: {prompt: ./x.md}\nsequence:\n  - name: s\n    wth: {}\n",
    "./steps.yaml", root_reference, 5, 5, &["s@sequence[0].wth"]);
referenced_key_case!(whole_yaml_template_from_markdown_invocation, "steps.yaml",
    "kind: sequence\ntemplate: {prompt: ./x.md}\nsequence:\n  - name: s\n    wth: {}\n",
    "./steps.yaml", legacy_markdown_reference, 5, 5, &["s@sequence[0].wth"]);
referenced_key_case!(whole_json_at_invocation, "steps.json",
    "{\n  \"kind\": \"sequence\",\n  \"sequence\": [{\"name\": \"s\", \"prompt\": \"./x.md\",\n    \"wth\": {}}]\n}",
    "./steps.json", root_reference, 4, 5, &["s@sequence[0].wth"]);
referenced_key_case!(whole_json_at_nested_task, "steps.json",
    "{\n  \"kind\": \"sequence\",\n  \"sequence\": [{\"name\": \"s\", \"prompt\": \"./x.md\",\n    \"wth\": {}}]\n}",
    "./steps.json", nested_reference, 4, 5, &["outer@sequence[0]", "s@sequence[0].wth"]);
referenced_key_case!(whole_json5_at_invocation, "steps.json5",
    "{\n  kind: 'sequence',\n  sequence: [{name: 's', prompt: './x.md',\n    wth /* keep this */: {},}],\n}",
    "./steps.json5", root_reference, 4, 5, &["s@sequence[0].wth"]);
referenced_key_case!(whole_json5_at_nested_task, "steps.json5",
    "{\n  kind: 'sequence',\n  sequence: [{name: 's', prompt: './x.md',\n    wth /* keep this */: {},}],\n}",
    "./steps.json5", nested_reference, 4, 5, &["outer@sequence[0]", "s@sequence[0].wth"]);

referenced_key_case!(raw_yaml_rows, "steps.yaml",
    "- name: s\n  prompt: ./x.md\n  wth: {}\n",
    "./steps.yaml", root_reference, 3, 3, &["s@[0].wth"]);
referenced_key_case!(nested_raw_yaml_rows, "steps.yaml",
    "- name: s\n  prompt: ./x.md\n  wth: {}\n",
    "./steps.yaml", nested_reference, 3, 3, &["outer@sequence[0]", "s@[0].wth"]);
referenced_key_case!(raw_json_rows, "steps.json",
    "[{\"name\": \"s\", \"prompt\": \"./x.md\",\n  \"wth\": {}}]\n",
    "./steps.json", root_reference, 2, 3, &["s@[0].wth"]);
referenced_key_case!(raw_json5_rows, "steps.json5",
    "[{name: 's', prompt: './x.md',\n  wth: {},}]\n",
    "./steps.json5", root_reference, 2, 3, &["s@[0].wth"]);
referenced_key_case!(raw_jsonl_rows, "steps.jsonl",
    "\n  {\"wth\": {}, \"name\": \"s\", \"prompt\": \"./x.md\"}\n",
    "./steps.jsonl", root_reference, 2, 4, &["s@[0].wth"]);
referenced_key_case!(raw_ndjson_rows, "steps.ndjson",
    "\n  {\"wth\": {}, \"name\": \"s\", \"prompt\": \"./x.md\"}\n",
    "./steps.ndjson", root_reference, 2, 4, &["s@[0].wth"]);
referenced_key_case!(offset_yaml_rows, "steps.yaml",
    "rows:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n",
    "./steps.yaml -> rows", root_reference, 4, 5, &["s@rows[0].wth"]);
referenced_key_case!(nested_offset_yaml_rows, "steps.yaml",
    "rows:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n",
    "./steps.yaml -> rows", nested_reference, 4, 5, &["outer@sequence[0]", "s@rows[0].wth"]);
referenced_key_case!(offset_json_rows, "steps.json",
    "{\"rows\": [{\"name\": \"s\", \"prompt\": \"./x.md\",\n  \"wth\": {}}]}\n",
    "./steps.json -> rows", root_reference, 2, 3, &["s@rows[0].wth"]);
referenced_key_case!(offset_json5_rows, "steps.json5",
    "{rows: [{name: 's', prompt: './x.md',\n  wth: {},}]}\n",
    "./steps.json5 -> rows", root_reference, 2, 3, &["s@rows[0].wth"]);
referenced_key_case!(offset_markdown_rows, "steps.md",
    "---\nrows:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n---\n",
    "./steps.md -> rows", root_reference, 5, 5, &["s@rows[0].wth"]);

referenced_key_case!(operator_preserves_an_unrelated_authored_key, "steps.yaml",
    "kind: sequence\nsequence:\n  - label: s\n    prompt: ./x.md\n    wth: {}\n",
    "./steps.yaml -> sequence::name(label)", nested_reference, 5, 5, &["outer@sequence[0]", "s@sequence[0].wth"]);
referenced_key_case!(expression_operator_preserves_an_independent_authored_key, "steps.yaml",
    "kind: sequence\nsequence:\n  - label: s\n    prompt: ./x.md\n    wth: {}\n",
    "./steps.yaml -> sequence::template(label)", root_reference, 5, 5, &["s@sequence[0].wth"]);
referenced_key_case!(operator_only_on_root_rows, "steps.yaml",
    "- label: s\n  prompt: ./x.md\n  wth: {}\n",
    "./steps.yaml::name(label)", nested_reference, 3, 3, &["outer@sequence[0]", "s@[0].wth"]);

#[test]
fn selecting_rows_excludes_the_formal_list_at_the_same_ordinal() {
    let root = "./steps.yaml -> rows";
    let fixture = fixture("key-selected-list", &[
        ("root.yaml", &root_reference(root)),
        ("nested.yaml", &nested_reference(root)),
        ("steps.yaml", "kind: sequence\nsequence:\n  - {name: excluded, prompt: ./x.md, wth: {}, setup: null}\nrows:\n  - {name: selected, prompt: ./x.md}\n"),
        ("x.md", "x\n"),
    ]);
    for invocation in ["root.yaml", "nested.yaml"] {
        let (code, envelope) = check_json(&fixture, invocation);
        assert_eq!(code, Some(0), "{envelope:#}");
        assert!(findings(&envelope).is_empty(), "{envelope:#}");
    }
}

#[test]
fn selecting_the_formal_list_as_data_ignores_its_owner_template() {
    let fixture = fixture("keys-formal-as-data", &[
        ("seq.yaml", &nested_reference("./steps.md -> sequence")),
        ("steps.md", "---\nkind: sequence\ntemplate: {prompt: ./x.md}\nsequence:\n  - {name: selected, wth: {}}\n---\nSelected data body.\n"),
        ("x.md", "Template prompt body.\n"),
    ]);
    let output = fixture.command().args(["sequence", "seq.yaml", "--dry-run"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(stdout.contains("Selected data body."), "{stdout}");
    assert!(!stdout.contains("Template prompt body."), "{stdout}");
    assert!(!stderr.contains(WTH_TEXT), "{stderr}");
}

macro_rules! operator_key_case {
    ($name:ident, $operator:literal, $hint:expr) => {
        #[test]
        fn $name() {
            let reference = concat!("./steps.yaml -> sequence::", $operator);
            let fixture = fixture(stringify!($name), &[
                ("root.yaml", &root_reference(reference)),
                ("nested.yaml", &nested_reference(reference)),
                ("x.md", "x\n"),
                ("steps.yaml", "kind: sequence\nsequence:\n  - {nmae: selected, prompt: ./x.md, wth: {}, alt: {}}\n"),
            ]);
            for root in ["root.yaml", "nested.yaml"] {
                let (code, envelope) = check_json(&fixture, root);
                assert_eq!(code, Some(1), "{envelope:#}");
                let key_rows = findings(&envelope);
                assert_eq!(key_rows.len(), 1, "{envelope:#}");
                assert_eq!(key_rows[0].code, "parameters/unknown");
                assert_eq!(key_rows[0].hint.as_deref(), Some($hint));
            }
        }
    };
}

operator_key_case!(map_consumes_the_source_key, "map(wth, with)", "name");
operator_key_case!(map_supplies_the_destination_key, "map(alt, with)", "name");
operator_key_case!(name_reads_the_source_key, "name(nmae)", WTH_HINT);
operator_key_case!(template_reads_the_source_key, "template(nmae)", WTH_HINT);

#[test]
fn a_computed_list_has_no_authored_key_to_rename() {
    let fixture = fixture("keys-expression-list", &[
        ("seq.yaml", "agent: goose\nitems: [{name: selected, prompt: ./x.md, wth: {}}]\nsequence: '{{ items }}'\n"),
        ("x.md", "x\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(0), "{envelope:#}");
    assert!(findings(&envelope).is_empty(), "{envelope:#}");
}

macro_rules! referenced_removed_case {
    ($name:ident, $file:literal, $root:ident, $source:literal, $line:literal, $column:literal) => {
        #[test]
        fn $name() {
            let root = $root(concat!("./", $file));
            let fixture = fixture(stringify!($name), &[("seq.yaml", &root), ("x.md", "x\n")]);
            let path = fixture.cwd().join($file);
            for key in ["setup", "project"] {
                fs::write(&path, $source.replace("FIELD", key)).unwrap();
                let (code, envelope) = check_json(&fixture, "seq.yaml");
                let findings = findings(&envelope);
                if key == "setup" {
                    assert_eq!(code, Some(2), "{envelope:#}");
                    assert_eq!(findings.len(), 1, "{envelope:#}");
                    assert_eq!(findings[0].code, "parameters/removed");
                    assert_eq!(findings[0].at, at($file, $line, $column));
                    assert!(findings[0].hint.as_deref().unwrap().contains("side_effect:"));
                } else {
                    assert_eq!(code, Some(0), "{envelope:#}");
                    assert!(findings.is_empty(), "{envelope:#}");
                }
            }
        }
    };
}

referenced_removed_case!(explicit_null_removal_in_formal_yaml, "steps.yaml", root_reference,
    "kind: sequence\nsequence:\n  - name: s\n    prompt: ./x.md\n    FIELD: null\n", 5, 5);
referenced_removed_case!(populated_removal_in_formal_yaml, "steps.yaml", root_reference,
    "kind: sequence\nsequence:\n  - name: s\n    prompt: ./x.md\n    FIELD: {}\n", 5, 5);
referenced_removed_case!(explicit_null_removal_in_formal_json, "steps.json", root_reference,
    "{\"kind\": \"sequence\", \"sequence\": [{\"name\": \"s\", \"prompt\": \"./x.md\",\n \"FIELD\": null}]}\n", 2, 2);
referenced_removed_case!(populated_removal_in_nested_formal_json, "steps.json", nested_reference,
    "{\"kind\": \"sequence\", \"sequence\": [{\"name\": \"s\", \"prompt\": \"./x.md\",\n \"FIELD\": {}}]}\n", 2, 2);
referenced_removed_case!(populated_removal_in_formal_json5, "steps.json5", root_reference,
    "{kind: 'sequence', sequence: [{name: 's', prompt: './x.md',\n FIELD: {},}],}\n", 2, 2);
referenced_removed_case!(explicit_null_removal_in_nested_formal_json5, "steps.json5", nested_reference,
    "{kind: 'sequence', sequence: [{name: 's', prompt: './x.md',\n FIELD: null,}],}\n", 2, 2);
referenced_removed_case!(explicit_null_removal_in_nested_raw_rows, "steps.yaml", nested_reference,
    "- name: s\n  prompt: ./x.md\n  FIELD: null\n", 3, 3);

macro_rules! closed_reference_case {
    ($name:ident, $file:literal, $executable:literal, $reference:literal, $source:literal, $line:literal, $column:literal) => {
        #[test]
        fn $name() {
            let root = format!("kind: sequence\nagent: goose\nsequence:\n  - name: outer\n    {}: {}\n", $executable, $reference);
            let fixture = fixture(stringify!($name), &[("seq.yaml", &root), ("x.md", "x\n"), ($file, $source)]);
            let (code, envelope) = check_json(&fixture, "seq.yaml");
            let key_rows = findings(&envelope);
            assert_eq!(code, Some(2), "{envelope:#}");
            assert_eq!(key_rows.len(), 1, "{envelope:#}");
            assert_eq!(key_rows[0].code, "parameters/unknown");
            assert_eq!(key_rows[0].at, at($file, $line, $column));
            assert_eq!(key_rows[0].hint.as_deref(), Some(WTH_HINT));

            fs::write(fixture.cwd().join($file), $source.replace("wth", "with")).unwrap();
            let (code, envelope) = check_json(&fixture, "seq.yaml");
            assert_eq!(code, Some(0), "{envelope:#}");
            assert!(findings(&envelope).is_empty(), "{envelope:#}");
        }
    };
}

closed_reference_case!(closed_json_task, "task.json", "task", "./task.json",
    "{\"kind\": \"task\", \"prompt\": \"./x.md\",\n \"wth\": {}}\n", 2, 2);
closed_reference_case!(closed_json5_task, "task.json5", "task", "./task.json5",
    "{kind: 'task', prompt: './x.md',\n wth: {},}\n", 2, 2);
closed_reference_case!(closed_json_group_leg, "group.json", "group", "./group.json",
    "{\"kind\": \"group\", \"tasks\": [{\"name\": \"leg\", \"prompt\": \"./x.md\",\n \"wth\": {}}]}\n", 2, 2);
closed_reference_case!(closed_json5_group_leg, "group.json5", "group", "./group.json5",
    "{kind: 'group', tasks: [{name: 'leg', prompt: './x.md',\n wth: {},}],}\n", 2, 2);
closed_reference_case!(closed_json_catalog_leg, "catalog.json", "group", "selected@./catalog.json",
    "{\"kind\": \"group-catalog\", \"groups\": [\n{\"name\": \"skipped\", \"execution\": \"serial\", \"tasks\": []},\n{\"name\": \"selected\", \"tasks\": [{\"name\": \"leg\", \"prompt\": \"./x.md\",\n \"wth\": {}}]}]}\n", 4, 2);
closed_reference_case!(closed_json5_catalog_leg, "catalog.json5", "group", "selected@./catalog.json5",
    "{kind: 'group-catalog', groups: [\n{name: 'skipped', execution: 'serial', tasks: []},\n{name: 'selected', tasks: [{name: 'leg', prompt: './x.md',\n wth: {},}],},],}\n", 4, 2);

const MARKDOWN_TASK_KEYS: &str = "---\nkind: task\nname: leg\nprompt: ./x.md\nwhem: 'true'\nwth: {}\n---\n";
const MARKDOWN_GROUP_KEYS: &str = "---\nkind: group\ntasks:\n  - name: leg\n    prompt: ./x.md\n    whem: 'true'\n    wth: {}\n---\n";
const MARKDOWN_CATALOG_KEYS: &str = "---\nkind: group-catalog\ngroups:\n  - name: unused\n    execution: null\n    tasks: [{name: other, prompt: ./x.md}]\n  - name: picked\n    tasks:\n      - name: leg\n        prompt: ./x.md\n        whem: 'true'\n        wth: {}\n---\n";

macro_rules! markdown_closed_reference {
    ($role:ident, $root:literal, $source:ident, $line:literal, $column:literal, $trail:expr) => {
        mod $role {
            use super::*;

            fn setup(source: &str) -> CliProcessFixture {
                fixture(stringify!($role), &[("seq.yaml", $root), ("x.md", "x\n"), ("child.md", source)])
            }

            #[test]
            fn aggregates_independent_typos() {
                let fixture = setup($source);
                let (code, envelope) = check_json(&fixture, "seq.yaml");
                let key_rows = findings(&envelope);
                assert_eq!(code, Some(2), "{envelope:#}");
                assert_eq!(key_rows.len(), 1, "{envelope:#}");
                assert_eq!(key_rows[0].code, "parameters/unknown");
                assert_eq!(key_rows[0].reason, "unknown_key (whem, wth)");
                assert_eq!(key_rows[0].at, at("child.md", $line, $column));
                assert_eq!(key_rows[0].trail, $trail);
                // A typed suggestion names one key; two typos send none.
                assert_eq!(key_rows[0].hint, None, "{envelope:#}");
            }

            #[test]
            fn one_correction_clears_only_its_key() {
                let fixture = setup(&$source.replace("whem", "when"));
                let (code, envelope) = check_json(&fixture, "seq.yaml");
                let key_rows = findings(&envelope);
                assert_eq!(code, Some(2), "{envelope:#}");
                assert_eq!(key_rows.len(), 1, "{envelope:#}");
                assert_eq!(key_rows[0].code, "parameters/unknown");
                assert_eq!(key_rows[0].reason, "unknown_key (wth)");
                assert_eq!(key_rows[0].hint.as_deref(), Some(WTH_HINT));
                assert_eq!(key_rows[0].at, at("child.md", $line + 1, $column));
            }

            #[test]
            fn corrected_keys_are_clean() {
                let fixture = setup(&$source.replace("whem", "when").replace("wth", "with"));
                let (code, envelope) = check_json(&fixture, "seq.yaml");
                assert_eq!(code, Some(0), "{envelope:#}");
                assert!(findings(&envelope).is_empty(), "{envelope:#}");
            }

            #[cfg(feature = "test-fixtures")]
            #[test]
            fn live_keeps_shared_keys_and_original_refusal() {
                let fixture = setup($source);
                fixture.seed_user_config();
                let goose = fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX));
                fs::copy(biscuit_test_harness::bin_exe!("claudine-fake-goose"), goose).unwrap();
                let marker = fixture.cwd().join("launched.log");
                let run = || {
                    fixture.command().env("NO_COLOR", "1").env("PROVIDER_MARKER", &marker)
                        .args(["sequence", "seq.yaml"]).output().unwrap()
                };

                let stopped = run();
                let stderr = String::from_utf8_lossy(&stopped.stderr);
                assert_eq!(stopped.status.code(), Some(1), "{stderr}");
                let shared = stderr.find("The schema does not declare").unwrap_or_else(|| panic!("{stderr}"));
                let cause = stderr.find("is not a field of a").unwrap_or_else(|| panic!("{stderr}"));
                assert!(shared < cause && stderr[shared..cause].contains("wth"), "{stderr}");
                assert!(!marker.exists());

                fs::write(fixture.cwd().join("child.md"), $source.replace("whem", "when").replace("wth", "with")).unwrap();
                let live = run();
                let stderr = String::from_utf8_lossy(&live.stderr);
                assert!(live.status.success(), "{stderr}");
                assert!(!stderr.contains("The schema does not declare"), "{stderr}");
                assert_eq!(fs::read_to_string(&marker).unwrap().lines().count(), 1);
            }
        }
    };
}

markdown_closed_reference!(
    markdown_task_keys,
    "kind: sequence\nagent: goose\nsequence: [{name: outer, task: ./child.md}]\n",
    MARKDOWN_TASK_KEYS, 5, 1, ["outer@sequence[0]"]
);
markdown_closed_reference!(
    markdown_group_keys,
    "kind: sequence\nagent: goose\nsequence: [{name: outer, group: ./child.md}]\n",
    MARKDOWN_GROUP_KEYS, 6, 5, ["outer@sequence[0]", "leg@tasks[0].whem"]
);
markdown_closed_reference!(
    markdown_catalog_keys,
    "kind: sequence\nagent: goose\nsequence: [{name: outer, group: picked@./child.md}]\n",
    MARKDOWN_CATALOG_KEYS, 11, 9, ["outer@sequence[0]", "leg@groups[1].tasks[0].whem"]
);

#[test]
fn markdown_task_removal_uses_the_shared_replacement_at_its_key() {
    let child = "---\nkind: task\nprompt: ./x.md\nsetup: null\n---\n";
    let fixture = fixture("markdown-task-removal", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: outer, task: ./child.md}]\n"),
        ("child.md", child),
        ("x.md", "x\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    let key_rows = findings(&envelope);
    assert_eq!(code, Some(2), "{envelope:#}");
    assert_eq!(key_rows.len(), 1, "{envelope:#}");
    assert_eq!(key_rows[0].code, "parameters/removed");
    assert_eq!(key_rows[0].at, at("child.md", 4, 1));
    assert_eq!(key_rows[0].hint.as_deref(), Some("use a preceding `side_effect:` task for an action or `shell:` task for a command"));
}

macro_rules! markdown_group_capacity {
    ($role:ident, $reference:literal, $child:literal, $line:literal, $column:literal) => {
        mod $role {
            use super::*;

            fn check(child: &str) -> (Option<i32>, Vec<Row>) {
                let root = format!("kind: sequence\nagent: goose\nsequence: [{{name: outer, group: {}}}]\n", $reference);
                let fixture = fixture(stringify!($role), &[("seq.yaml", &root), ("x.md", "x\n"), ("child.md", child)]);
                let (code, envelope) = check_json(&fixture, "seq.yaml");
                (code, findings(&envelope))
            }

            fn assert_mixed(child: &str) {
                let (code, rows) = check(child);
                assert_eq!(code, Some(2), "{rows:#?}");
                assert_eq!(rows.len(), 2, "{rows:#?}");
                let typo = rows.iter().find(|row| row.code == "parameters/unknown").unwrap();
                assert_eq!(typo.at, at("child.md", $line, $column));
                assert_eq!(typo.hint.as_deref(), Some("max_parallel"));
                let removed = rows.iter().find(|row| row.code == "parameters/removed").unwrap();
                assert_eq!(removed.at, at("child.md", $line + 1, $column));
                assert_eq!(removed.hint.as_deref(), Some("omit execution; use a nested sequence for ordered work"));
            }

            #[test]
            fn retains_typo_and_null_removal() {
                assert_mixed($child);
            }

            #[test]
            fn retains_typo_and_populated_removal() {
                assert_mixed(&$child.replace("execution: null", "execution: serial"));
            }

            fn without_selected_removal() -> String {
                let (before, after) = $child.split_once("execution: null\n").unwrap();
                format!("{}{}", before.trim_end_matches(' '), after)
            }

            #[test]
            fn capacity_typo_without_removal_is_still_an_error() {
                let (code, rows) = check(&without_selected_removal());
                assert_eq!(code, Some(2), "{rows:#?}");
                assert_eq!(rows.len(), 1, "{rows:#?}");
                assert_eq!(rows[0].code, "parameters/unknown");
                assert_eq!(rows[0].at, at("child.md", $line, $column));
            }

            #[test]
            fn corrected_group_is_clean() {
                let (code, rows) = check(&without_selected_removal().replace("max_paralel", "max_parallel"));
                assert_eq!(code, Some(0), "{rows:#?}");
                assert!(rows.is_empty(), "{rows:#?}");
            }
        }
    };
}

markdown_group_capacity!(
    markdown_group_keeps_capacity_typo_and_removal, "./child.md",
    "---\nkind: group\nmax_paralel: 2\nexecution: null\ntasks: [{name: leg, prompt: ./x.md}]\n---\n", 3, 1
);
markdown_group_capacity!(
    markdown_catalog_scopes_capacity_typo_and_removal, "picked@./child.md",
    "---\nkind: group-catalog\ngroups:\n  - name: picked\n    max_paralel: 2\n    execution: null\n    tasks: [{name: leg, prompt: ./x.md}]\n  - name: unused\n    execution: serial\n    tasks: [{name: other, prompt: ./x.md}]\n---\n", 5, 5
);

#[test]
fn markdown_task_container_schema_cannot_admit_a_task_key() {
    let fixture = fixture("markdown-task-container-schema", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: outer, task: ./child.md}]\n"),
        ("child.md", "---\nkind: task\nname: child\n$schema:\n    wth: object\nsequence:\n    - name: ask\n      prompt: ./x.md\nwth: {}\n---\n"),
        ("x.md", "x\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    let key_rows = findings(&envelope);
    assert_eq!(code, Some(2), "{envelope:#}");
    assert_eq!(key_rows.len(), 1, "{envelope:#}");
    assert_eq!(key_rows[0].code, "parameters/unknown");
    assert_eq!(key_rows[0].reason, "unknown_key (wth)");
    assert_eq!(key_rows[0].at, at("child.md", 9, 1));
}

#[test]
fn markdown_task_container_schema_remains_a_legal_task_field() {
    let fixture = fixture("markdown-task-container-schema-control", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: outer, task: ./child.md}]\n"),
        ("child.md", "---\nkind: task\nname: child\n$schema: {wth: object}\nsequence: [{name: ask, prompt: ./x.md}]\n---\n"),
        ("x.md", "x\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(0), "{envelope:#}");
    assert!(findings(&envelope).is_empty(), "{envelope:#}");
}

#[test]
fn markdown_group_schema_cannot_admit_a_group_key() {
    let fixture = fixture("markdown-group-schema", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: outer, group: ./child.md}]\n"),
        ("child.md", "---\nkind: group\nmax_paralel: 2\n$schema:\n    max_paralel: number\ntasks: [{name: leg, prompt: ./x.md}]\n---\n"),
        ("x.md", "x\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    let key_rows = findings(&envelope);
    assert_eq!(code, Some(2), "{envelope:#}");
    assert_eq!(key_rows.len(), 2, "{envelope:#}");
    let unknown = key_rows.iter().find(|row| row.code == "parameters/unknown").unwrap();
    assert_eq!(unknown.reason, "unknown_key (max_paralel, $schema)");
    assert_eq!(unknown.at, at("child.md", 3, 1));
    assert!(
        key_rows.iter().any(|row| row.code == "sequence/not-allowed" && row.reason.contains("A group object takes no `$schema`.")),
        "{envelope:#}"
    );
}

#[test]
fn markdown_catalog_schema_key_does_not_close_open_root_data() {
    let fixture = fixture("markdown-catalog-schema", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: outer, group: picked@./child.md}]\n"),
        ("child.md", "---\nkind: group-catalog\nowner: docs\n$schema: {owner: number}\ngroups: [{name: picked, tasks: [{name: leg, prompt: ./x.md}]}]\n---\n"),
        ("x.md", "x\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(0), "{envelope:#}");
    assert!(findings(&envelope).is_empty(), "{envelope:#}");
}

#[test]
fn a_closed_json5_group_uses_the_shared_removal_replacement() {
    let fixture = fixture("keys-removed-group", &[
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence: [{name: outer, group: ./group.json5}]\n"),
        ("group.json5", "{kind: 'group',\n execution: 'serial', tasks: [{name: 'leg', prompt: './x.md',}],}\n"),
        ("x.md", "x\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let key_rows = findings(&envelope);
    assert_eq!(key_rows.len(), 1, "{envelope:#}");
    assert_eq!(key_rows[0].at, at("group.json5", 2, 2));
    assert_eq!(key_rows[0].code, "parameters/removed");
    assert_eq!(key_rows[0].hint.as_deref(), Some("omit execution; use a nested sequence for ordered work"));

    fs::write(fixture.cwd().join("group.json5"),
        "{kind: 'group', max_parallel: 1, tasks: [{name: 'leg', prompt: './x.md',}],}\n").unwrap();
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(0), "{envelope:#}");
    assert!(findings(&envelope).is_empty(), "{envelope:#}");
}

#[cfg(feature = "test-fixtures")]
#[test]
fn whole_file_root_advice_reaches_human_dry_run_and_live_reports() {
    let fixture = fixture("keys-live-reference", &[
        ("seq.yaml", &root_reference("./steps.yaml")),
        ("steps.yaml", "kind: sequence\nsequence:\n  - {name: ask, prompt: ./x.md, wth: {}}\n"),
        ("x.md", "x\n"),
    ]);
    fixture.seed_user_config();
    let goose = fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX));
    fs::copy(biscuit_test_harness::bin_exe!("claudine-fake-goose"), goose).unwrap();
    let marker = fixture.cwd().join("launched.log");
    let run = |args: &[&str]| {
        fixture.command().env("NO_COLOR", "1").env("PROVIDER_MARKER", &marker)
            .args(["sequence", "seq.yaml"]).args(args).output().unwrap()
    };
    let dry = run(&["--dry-run"]);
    let dry_text = String::from_utf8_lossy(&dry.stderr);
    assert_eq!(dry.status.code(), Some(1), "{dry_text}");
    assert!(dry_text.contains(WTH_TEXT), "{dry_text}");
    assert!(!marker.exists());

    let live = run(&[]);
    let live_text = String::from_utf8_lossy(&live.stderr);
    assert!(live.status.success(), "{live_text}");
    assert!(live_text.contains(WTH_TEXT), "{live_text}");
    assert_eq!(fs::read_to_string(&marker).unwrap().lines().count(), 1);
    fs::remove_file(&marker).unwrap();

    fs::write(fixture.cwd().join("steps.yaml"),
        "kind: sequence\nsequence:\n  - {name: ask, prompt: ./x.md, wth: {}}\n  - {name: missing, prompt: ./missing.md}\n",
    ).unwrap();
    let stopped = run(&[]);
    let stopped_text = String::from_utf8_lossy(&stopped.stderr);
    assert_eq!(stopped.status.code(), Some(1), "{stopped_text}");
    assert!(stopped_text.contains(WTH_TEXT) && stopped_text.contains("missing.md"), "{stopped_text}");
    assert!(!marker.exists());
}

#[test]
fn an_unresolved_catalog_reference_does_not_own_other_entries() {
    let fixture = fixture("keys-missing-catalog-entry", &[
        ("seq.yaml", "kind: sequence\nsequence: [{name: outer, group: missing@./catalog.json5}]\n"),
        ("catalog.json5", "{kind: 'group-catalog', groups: [{name: 'other', execution: 'serial', tasks: [{name: 'leg', prompt: './x.md', wth: {}}]}]}"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let key_rows = findings(&envelope);
    assert_eq!(key_rows.len(), 1, "{envelope:#}");
    assert!(key_rows[0].reason.contains("missing") && !matches!(key_rows[0].code.as_str(), "parameters/unknown" | "parameters/removed"), "{envelope:#}");
}

#[test]
fn an_unresolved_markdown_catalog_reference_does_not_own_other_entries() {
    let fixture = fixture("markdown-missing-catalog-entry", &[
        ("seq.yaml", "kind: sequence\nsequence: [{name: outer, group: missing@./child.md}]\n"),
        ("child.md", MARKDOWN_CATALOG_KEYS),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let key_rows = findings(&envelope);
    assert_eq!(key_rows.len(), 1, "{envelope:#}");
    assert!(key_rows[0].reason.contains("missing") && !matches!(key_rows[0].code.as_str(), "parameters/unknown" | "parameters/removed"), "{envelope:#}");
}

#[test]
fn a_schema_key_only_covers_a_parser_refusal_at_the_same_authored_path() {
    let fixture = fixture("keys-parser-dedup-scope", &[
        ("seq.yaml", "kind: sequence\nsequence:\n  - {name: first, sequence: './steps.yaml -> first'}\n  - {name: second, sequence: './steps.yaml -> second::map(retired, setup)'}\n"),
        ("steps.yaml", "first: [{name: real, setup: {}}]\nsecond: [{name: mapped, retired: {}}]\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let key_rows = findings(&envelope);
    assert_eq!(key_rows.len(), 2, "{envelope:#}");
    assert_eq!(key_rows[0].code, "parameters/removed");
    assert!(key_rows[0].trail.first().unwrap().starts_with("first"));
    assert!(key_rows[1].trail.first().unwrap().starts_with("second"));
    assert!(key_rows[1].reason.contains("setup"), "{envelope:#}");
}

referenced_key_case!(offset_brackets_are_literal_mapping_keys, "steps.yaml",
    "rows[1]:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n",
    "./steps.yaml -> rows[1]", root_reference, 4, 5, &["s@rows[1][0].wth"]);

#[test]
fn an_independent_root_refusal_keeps_authored_key_advice_without_a_preview() {
    let fixture = fixture("keys-root-refusal", &[
        ("seq.yaml", &root_reference("./steps.yaml")),
        ("steps.yaml", "kind: sequence\nwhen: 'true'\nsequence:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n"),
        ("x.md", "A prompt the unread plan cannot preview.\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let key_rows = findings(&envelope);
    assert!(key_rows.iter().any(|row| row.code == "lifecycle/not-allowed" && row.reason == "misplaced_when"), "{envelope:#}");
    assert!(key_rows.contains(&wth(at("steps.yaml", 6, 5), &[])), "{envelope:#}");
    assert!(!envelope.to_string().contains("A prompt the unread plan cannot preview"), "{envelope:#}");
}

#[cfg(feature = "test-fixtures")]
#[test]
fn a_consumed_authored_key_supplies_the_prompt_without_unsafe_advice() {
    let fixture = fixture("keys-map-live", &[
        ("seq.yaml", &nested_reference("./steps.yaml -> sequence::map(wth, with)")),
        ("steps.yaml", "kind: sequence\nsequence:\n  - {name: ask, prompt: ./x.md, wth: {topic: safe}}\n"),
        ("x.md", "---\n$schema:\n  topic: string(required)\n---\nTopic is {{ topic }}.\n"),
    ]);
    fixture.seed_user_config();
    let goose = fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX));
    fs::copy(biscuit_test_harness::bin_exe!("claudine-fake-goose"), goose).unwrap();
    let marker = fixture.cwd().join("launched.log");
    let command = |args: &[&str]| fixture.command().env("NO_COLOR", "1").env("PROVIDER_MARKER", &marker)
        .args(["sequence", "seq.yaml"]).args(args).output().unwrap();

    let dry = command(&["--dry-run"]);
    assert!(dry.status.success(), "{}", String::from_utf8_lossy(&dry.stderr));
    assert!(String::from_utf8_lossy(&dry.stdout).contains("Topic is safe."));
    assert!(!String::from_utf8_lossy(&dry.stderr).contains(WTH_TEXT));
    assert!(!marker.exists());

    let live = command(&[]);
    assert!(live.status.success(), "{}", String::from_utf8_lossy(&live.stderr));
    assert!(!String::from_utf8_lossy(&live.stderr).contains(WTH_TEXT));
    assert_eq!(fs::read_to_string(&marker).unwrap().lines().count(), 1);
}

#[test]
fn a_command_backed_list_remains_unchecked_and_passive() {
    let fixture = fixture("keys-command-list", &[
        ("seq.md", "---\nsequence: '$(echo unexpected > marker)'\n---\nStep {{ seq.name }}.\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.md");
    assert_eq!(code, Some(0), "{envelope:#}");
    assert!(findings(&envelope).is_empty(), "{envelope:#}");
    assert!(rows(&envelope).iter().any(|row| row.code == "dm.check.not_checked" && row.reason.contains("command")), "{envelope:#}");
    assert!(!fixture.cwd().join("marker").exists());
}

#[test]
fn a_closed_leg_inside_a_selected_row_keeps_its_authored_path() {
    let fixture = fixture("keys-selected-leg", &[
        ("seq.yaml", &root_reference("./steps.yaml -> rows[1]")),
        ("steps.yaml", "rows[1]:\n  - name: group\n    group:\n      tasks:\n        - name: leg\n          prompt: ./x.md\n          whem: 'true'\n"),
        ("x.md", "x\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    assert_eq!(findings(&envelope), vec![
        whem(at("steps.yaml", 7, 11), &["group@rows[1][0]", "leg@rows[1][0].group.tasks[0].whem"]),
    ]);
}

#[test]
fn a_parser_refusal_is_not_covered_by_another_use_of_the_same_authored_row() {
    let fixture = fixture("keys-parser-dedup-occurrence", &[
        ("seq.yaml", "kind: sequence\nsequence:\n  - {name: first, sequence: './steps.yaml -> rows'}\n  - {name: second, sequence: './steps.yaml -> rows::map(retired, setup)'}\n"),
        ("steps.yaml", "rows: [{name: selected, setup: {}, retired: {source: replacement}}]\n"),
    ]);
    let (code, envelope) = check_json(&fixture, "seq.yaml");
    assert_eq!(code, Some(2), "{envelope:#}");
    let key_rows = findings(&envelope);
    assert_eq!(key_rows.len(), 2, "{envelope:#}");
    assert_eq!(key_rows[0].code, "parameters/removed");
    assert!(key_rows[0].trail.first().unwrap().starts_with("first"));
    assert!(key_rows[1].trail.first().unwrap().starts_with("second"));
    assert!(key_rows[1].reason.contains("setup"), "{envelope:#}");
}

referenced_key_case!(offset_numeric_segments_are_mapping_keys, "steps.yaml",
    "rows:\n  '1':\n    - name: s\n      prompt: ./x.md\n      wth: {}\n",
    "./steps.yaml -> rows.1", root_reference, 5, 7, &["s@rows.1[0].wth"]);

referenced_key_case!(expression_operator_may_read_an_existing_step_option, "steps.yaml",
    "kind: sequence\nsequence:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n",
    "./steps.yaml -> sequence::template(name)", root_reference, 5, 5, &["s@sequence[0].wth"]);

#[cfg(feature = "test-fixtures")]
fn indexed_report(fixture: &CliProcessFixture, expected_exit: i32) -> (Vec<Row>, Vec<String>) {
    let preparations = fixture.cwd().join("position-preparations");
    let output = fixture.command()
        .env("CLAUDINE_TEST_POSITION_PREPARATIONS", &preparations)
        .args(["sequence", "seq.yaml", "--dry-run", "--json"])
        .output().unwrap();
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(expected_exit), "{envelope:#}");
    let prepared = fs::read_to_string(preparations).unwrap().lines().map(|path| {
        std::path::Path::new(path).file_name().unwrap().to_string_lossy().into_owned()
    }).collect();
    (findings(&envelope), prepared)
}

#[cfg(feature = "test-fixtures")]
#[test]
fn selected_json5_reuses_a_position_index_across_rows_and_occurrences() {
    let root = "kind: sequence\nagent: goose\nsequence:\n  - {name: first, sequence: './rows.json5'}\n  - {name: again, sequence: './rows.json5'}\n  - {name: other, sequence: './other.json5'}\n";
    let files = [
        ("seq.yaml", root),
        ("rows.json5", "// file comment\r\n[\r\n  {name: 'one', prompt: './x.md', wth: {}},\r\n  {name: 'two', prompt: './x.md', wth: {}},\r\n  {name: 'clean', prompt: './x.md', project: {}},\r\n]\r\n"),
        ("other.json5", "[\n  {name: 'three', prompt: './x.md', wth: {}},\n]\n"),
        ("x.md", "x\n"),
    ];
    let fixture = fixture("batched-json5-diagnostic-positions", &files);
    let (rows, prepared) = indexed_report(&fixture, 1);
    assert_eq!(rows, [
        wth(at("rows.json5", 3, 35), &["first@sequence[0]", "one@[0].wth"]),
        wth(at("rows.json5", 4, 35), &["first@sequence[0]", "two@[1].wth"]),
        wth(at("rows.json5", 3, 35), &["again@sequence[1]", "one@[0].wth"]),
        wth(at("rows.json5", 4, 35), &["again@sequence[1]", "two@[1].wth"]),
        wth(at("other.json5", 2, 37), &["other@sequence[2]", "three@[0].wth"]),
    ]);
    for source in ["rows.json5", "other.json5"] {
        assert_eq!(prepared.iter().filter(|file| *file == source).count(), 1, "{prepared:?}");
    }
}

#[cfg(feature = "test-fixtures")]
#[test]
fn formal_and_selected_yaml_share_authored_positions() {
    let root = "kind: sequence\nagent: goose\nsequence:\n  - {name: formal, sequence: './child.yaml'}\n  - {name: selected, sequence: './child.yaml -> rows'}\n";
    let child = "kind: sequence\nsequence:\n  - name: one\n    prompt: ./x.md\n    wth: {}\nrows:\n  - name: two\n    prompt: ./x.md\n    wth: {}\n";
    let fixture = fixture("batched-yaml-diagnostic-positions", &[("seq.yaml", root), ("child.yaml", child), ("x.md", "x\n")]);
    let (rows, prepared) = indexed_report(&fixture, 1);
    assert_eq!(rows, [
        wth(at("child.yaml", 5, 5), &["formal@sequence[0]", "one@sequence[0].wth"]),
        wth(at("child.yaml", 9, 5), &["selected@sequence[1]", "two@rows[0].wth"]),
    ]);
    assert_eq!(prepared.iter().filter(|file| *file == "child.yaml").count(), 1, "{prepared:?}");
}

referenced_key_case!(line_delimited_uses_the_readers_admitted_records, "steps.ndjson",
    "\u{00a0}\r\n\r\n\u{00a0}{\"wth\": {}, \"name\": \"s\", \"prompt\": \"./x.md\"}\u{00a0}\r\n",
    "./steps.ndjson", root_reference, 3, 3, &["s@[0].wth"]);

#[cfg(feature = "test-fixtures")]
#[test]
fn state_and_selected_markdown_share_authored_positions() {
    let root = "kind: sequence\nagent: goose\nsequence:\n  - {name: formal, sequence: './child.md'}\n  - {name: selected, sequence: './child.md -> rows'}\n";
    let child = "---\nkind: sequence\nsequence:\n  - name: one\n    prompt: ./x.md\n    wth: {}\nrows:\n  - name: two\n    prompt: ./x.md\n    wth: {}\n---\nState body.\n";
    let fixture = fixture("batched-markdown-diagnostic-positions", &[("seq.yaml", root), ("child.md", child), ("x.md", "x\n")]);
    let (rows, prepared) = indexed_report(&fixture, 2);
    assert_eq!(rows.len(), 2, "{rows:#?}");
    assert_eq!(rows[0].code, "sequence/not-allowed");
    assert_eq!(rows[0].at, at("child.md", 5, 5));
    assert_eq!(rows[1], wth(at("child.md", 10, 5), &["selected@sequence[1]", "two@rows[0].wth"]));
    assert_eq!(prepared.iter().filter(|file| *file == "child.md").count(), 1, "{prepared:?}");
}

#[cfg(feature = "test-fixtures")]
#[test]
fn direct_yaml_uses_one_observation_for_its_root_and_positions() {
    let root = "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./x.md\n    wth: {}\n";
    let fixture = fixture("direct-yaml-observation", &[("seq.yaml", root), ("x.md", "x\n")]);
    let log = fixture.cwd().join("source-opens");
    let output = fixture.command().env("CLAUDINE_TEST_SOURCE_OPENS", &log)
        .args(["sequence", "seq.yaml", "--dry-run", "--json"]).output().unwrap();
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(1), "{envelope:#}");
    assert_eq!(findings(&envelope), [wth(at("seq.yaml", 6, 5), &["one@sequence[0].wth"])]);
    let opens = fs::read_to_string(log).unwrap();
    assert_eq!(opens.lines().filter(|path| std::path::Path::new(path).ends_with("seq.yaml")).count(), 1, "{opens}");
}

#[rstest::rstest]
#[case("steps.yaml", "batch[0]: [{name: leg, prompt: ./ok.md, candidate: ./missing.md}]", 1, 52)]
#[case("steps", "batch[0]:\n  - name: leg\n    prompt: ./ok.md\n    candidate: ./missing.md", 4, 16)]
#[case("steps.json5", "{'batch[0]': [{name: 'leg', prompt: './ok.md', candidate: './missing.md'}]}", 1, 59)]
fn selected_reference_locates_its_operand(
    #[case] file: &str, #[case] data: &str, #[case] line: u64, #[case] column: u64,
) {
    let root = root_reference(&format!("./{file} -> batch[0]::map(candidate, prompt)"));
    let fixture = fixture("selected-operand", &[("root.yaml", &root), ("ok.md", "---\nagent: goose\n---\nOkay."), (file, data)]);
    let errors = |document: &str| {
        let (_, report) = check_json(&fixture, document);
        rows(&report).into_iter().filter(|row| row.severity == "error").collect::<Vec<_>>()
    };
    let before = errors("root.yaml");
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(before[0].at, at(file, line, column));
    fs::write(fixture.cwd().join(file), data.replace("./missing.md", "./ok.md")).unwrap();
    assert!(errors("root.yaml").is_empty());
}

#[rstest::rstest]
#[case("[invalid]", "42", &[2, 3])]
#[case("valid", "42", &[3])]
#[case("[invalid]", "./ok.md", &[2])]
#[case("42", "./ok.md", &[2])]
#[case("valid", "./ok.md", &[])]
fn direct_formal_yaml_reports_each_independent_refusal(
    #[case] description: &str, #[case] prompt: &str, #[case] expected_lines: &[u64],
) {
    let root = format!("kind: sequence\ndescription: {description}\nsequence: [{{name: leg, prompt: {prompt}}}]\n");
    let fixture = fixture("formal-refusals", &[("root.yaml", &root), ("ok.md", "---\nagent: goose\n---\nOkay.")]);
    let (status, report) = check_json(&fixture, "root.yaml");
    let errors: Vec<_> = rows(&report).into_iter().filter(|row| row.severity == "error").collect();
    assert_eq!(errors.len(), expected_lines.len(), "{errors:?}");
    for (error, &line) in errors.iter().zip(expected_lines) {
        assert_eq!(error.at, at("root.yaml", line, if line == 2 { 14 } else { 32 }), "{error:?}");
    }
    assert_eq!(status, Some(if expected_lines.is_empty() { 0 } else { 2 }));
}

#[rstest::rstest]
#[case("incoming", "::map(incoming, sequence)")]
#[case("sequence", "")]
#[case("sequence", "::map(sequence, sequence)")]
#[case("sequence", "::map(alias, copy)")]
fn selected_sequence_child_keeps_its_authored_advice(#[case] field: &str, #[case] operator: &str) {
    let reference = format!("./rows{operator}");
    let source = format!("- name: outer\n  alias: label\n  {field}:\n    - name: leg\n      prompt: ./ok.md\n      wth: {{}}\n");
    let fixture = fixture("selected-sequence-child", &[
        ("root.yaml", &root_reference(&reference)), ("rows", &source), ("ok.md", "Okay."),
    ]);
    let trail = format!("leg@[0].{field}[0].wth");
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(1), "{report:#}");
    assert_eq!(findings(&report), [wth(at("rows", 6, 7), &["outer@[0]", &trail])]);

    fs::write(fixture.cwd().join("rows"), source.replace("wth", "with")).unwrap();
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(0), "{report:#}");
    assert!(findings(&report).is_empty(), "{report:#}");
}

#[rstest::rstest]
#[case("incoming", "::map(incoming, group)")]
#[case("group", "")]
fn selected_group_leg_keeps_its_authored_refusal(#[case] field: &str, #[case] operator: &str) {
    let reference = format!("./rows{operator}");
    let source = format!("- name: outer\n  {field}:\n    tasks:\n      - name: leg\n        prompt: ./ok.md\n        wth: {{}}\n");
    let fixture = fixture("selected-group-leg", &[
        ("root.yaml", &root_reference(&reference)), ("rows", &source), ("ok.md", "Okay."),
    ]);
    let trail = format!("leg@[0].{field}.tasks[0].wth");
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(2), "{report:#}");
    assert_eq!(findings(&report), [Row {
        code: "parameters/unknown".into(),
        severity: "error".into(),
        reason: "unknown_key (wth)".into(),
        hint: Some(WTH_HINT.into()),
        at: at("rows", 6, 9),
        trail: vec!["outer@[0]".into(), trail],
    }]);

    fs::write(fixture.cwd().join("rows"), source.replace("wth", "with")).unwrap();
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(0), "{report:#}");
    assert!(findings(&report).is_empty(), "{report:#}");
}

#[rstest::rstest]
#[case("sequence", "", "  sequence:\n    - name: leg\n      prompt: ./ok.md\n      setup: null\n", 5, 7, "leg@[0].sequence[0].setup")]
#[case("sequence", "::map(incoming, sequence)", "  incoming:\n    - name: leg\n      prompt: ./ok.md\n      setup: null\n", 5, 7, "leg@[0].incoming[0].setup")]
#[case("group", "", "  group:\n    tasks:\n      - name: leg\n        prompt: ./ok.md\n        setup: null\n", 6, 9, "leg@[0].group.tasks[0].setup")]
#[case("group", "::map(incoming, group)", "  incoming:\n    tasks:\n      - name: leg\n        prompt: ./ok.md\n        setup: null\n", 6, 9, "leg@[0].incoming.tasks[0].setup")]
fn selected_child_removal_names_the_authored_key(
    #[case] container: &str, #[case] operator: &str, #[case] row: &str,
    #[case] line: u64, #[case] column: u64, #[case] trail: &str,
) {
    let reference = format!("./rows{operator}");
    let source = format!("- name: {container}\n{row}");
    let fixture = fixture("selected-child-removal", &[
        ("root.yaml", &root_reference(&reference)), ("rows", &source), ("ok.md", "Okay."),
    ]);
    let (code, report) = check_json(&fixture, "root.yaml");
    let found = findings(&report);
    assert_eq!(code, Some(2), "{report:#}");
    assert_eq!(found.len(), 1, "{report:#}");
    assert_eq!(found[0].code, "parameters/removed");
    assert_eq!(found[0].severity, "error");
    assert_eq!(found[0].at, at("rows", line, column));
    assert_eq!(found[0].trail, [format!("{container}@[0]"), trail.into()]);

    let corrected = source.lines().filter(|line| !line.contains("setup: null")).collect::<Vec<_>>().join("\n");
    fs::write(fixture.cwd().join("rows"), corrected).unwrap();
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(0), "{report:#}");
    assert!(findings(&report).is_empty(), "{report:#}");
}

#[cfg(feature = "test-fixtures")]
#[test]
fn live_selected_group_removal_reports_the_authored_key_and_typed_stop() {
    let fixture = CliProcessFixture::named("selected-group-live-removal");
    fs::write(fixture.cwd().join("root.yaml"), root_reference("./rows::map(incoming, group)")).unwrap();
    fs::write(fixture.cwd().join("rows"), "- name: outer\n  incoming:\n    tasks:\n      - name: leg\n        prompt: ./ok.md\n        setup: null\n").unwrap();
    fs::write(fixture.cwd().join("ok.md"), "Okay.").unwrap();
    fixture.seed_user_config();
    fixture.install_fake_provider("goose");
    let marker = fixture.cwd().join("launched.log");
    let snapshot = fixture.cwd().join("failure.json");
    let output = fixture.command()
        .env("NO_COLOR", "1").env("PROVIDER_MARKER", &marker)
        .env("CLAUDINE_TEST_DIAGNOSTIC_SNAPSHOT", &snapshot)
        .args(["sequence", "root.yaml"]).output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    let (report, cause) = stderr.split_once("The run stopped at:").unwrap_or_else(|| panic!("{stderr}"));
    assert!(report.contains("rows:6:9"), "{stderr}");
    assert!(report.contains("/setup` has been removed"), "{stderr}");
    assert!(cause.contains("rows") && cause.contains("uses the removed `setup` grammar"), "{stderr}");
    let selected: Value = serde_json::from_slice(&fs::read(snapshot).unwrap()).unwrap();
    assert_eq!(selected["code"], "composition.lifecycle_invalid", "{selected:#}");
    assert!(!marker.exists());
}

#[test]
fn missing_reference_in_mapped_group_still_points_to_its_supplier() {
    let source = "\"01\":\r\n  - {name: outer, tag: élève, incoming: {tasks: [{name: leg, prompt: ./oks.md}]}}\r\n";
    let fixture = fixture("mapped-group-missing-reference", &[
        ("root.yaml", &root_reference("./rows -> 01::map(incoming, group)")), ("rows", source), ("ok.md", "Okay."),
    ]);
    let (code, report) = check_json(&fixture, "root.yaml");
    let found = findings(&report);
    assert_eq!(code, Some(2), "{report:#}");
    assert_eq!(found.len(), 1, "{report:#}");
    assert_eq!(found[0].code, "sequence/missing-file");
    assert_eq!(found[0].at, at("rows", 2, 70));
    assert!(found[0].reason.contains("Create the document before a real run, or correct the reference"), "{report:#}");
    assert!(report["diagnostics"][0]["detail"]["suggestions"].as_array().is_some_and(|paths| {
        paths.iter().any(|path| path.as_str().is_some_and(|path| path.ends_with("/ok.md")))
    }), "{report:#}");

    fs::write(fixture.cwd().join("rows"), source.replace("oks.md", "ok.md")).unwrap();
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(0), "{report:#}");
    assert!(findings(&report).is_empty(), "{report:#}");
}

#[rstest::rstest]
#[case("name(alias)", "parent", true, 0)]
#[case("template(alias)", "parent", true, 0)]
#[case("template(sequence[0].name)", "leg", true, 0)]
#[case("template(fm[\"sequence\"][-1][\"name\"])", "leg", true, 0)]
#[case("template(sequence[pick].name)", "leg", true, 0)]
#[case("template(sequence[0].wth.label)", "parent", false, 2)]
#[case("template(sequence[0].with.label || alias)", "parent", false, 0)]
#[case("template(sequence[pick].wth.label)", "parent", false, 2)]
#[case("template(sequence[0])", "", false, 0)]
#[case("template(fm)", "", false, 0)]
fn selected_template_advice_depends_on_which_key_is_read(
    #[case] operator: &str, #[case] name: &str, #[case] warn: bool, #[case] corrected_exit: i32,
) {
    let reference = format!("./rows::{operator}");
    let source = "- alias: parent\n  pick: 0\n  sequence:\n    - name: leg\n      prompt: ./ok.md\n      wth: {label: parent}\n";
    let fixture = fixture("selected-template-child", &[
        ("root.yaml", &root_reference(&reference)), ("rows", source), ("ok.md", "Okay."),
    ]);
    let (code, report) = check_json(&fixture, "root.yaml");
    if warn {
        let parent = format!("{name}@[0]");
        assert_eq!(code, Some(1), "{report:#}");
        assert_eq!(findings(&report), [wth(at("rows", 6, 7), &[&parent, "leg@[0].sequence[0].wth"])]);
    } else {
        assert_eq!(code, Some(0), "{report:#}");
        assert!(findings(&report).is_empty(), "{report:#}");
    }

    fs::write(fixture.cwd().join("rows"), source.replace("wth", "with")).unwrap();
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(corrected_exit), "{report:#}");
    let found = findings(&report);
    if corrected_exit == 0 {
        assert!(found.is_empty(), "{report:#}");
    } else {
        assert_eq!(found.len(), 1, "{report:#}");
        assert!(found[0].reason.contains("empty name"), "{report:#}");
    }
}

#[test]
fn a_template_may_read_an_unrelated_absent_reserved_field() {
    let source = "- alias: parent\n  prompt: ./ok.md\n  wth: {}\n";
    let fixture = fixture("selected-template-unrelated-absent", &[
        ("root.yaml", &root_reference("./rows::template(when || alias)")), ("rows", source), ("ok.md", "Okay."),
    ]);
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(1), "{report:#}");
    assert_eq!(findings(&report), [wth(at("rows", 3, 3), &["parent@[0].wth"])]);

    fs::write(fixture.cwd().join("rows"), source.replace("wth", "with")).unwrap();
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(0), "{report:#}");
    assert!(findings(&report).is_empty(), "{report:#}");
}

#[test]
fn a_mapped_group_key_covers_its_containers_parser_refusal() {
    let source = "- name: outer\n  incoming:\n    execution: serial\n    tasks: [{name: leg, prompt: ./ok.md}]\n";
    let fixture = fixture("selected-group-key", &[
        ("root.yaml", &root_reference("./rows::map(incoming, group)")), ("rows", source), ("ok.md", "Okay."),
    ]);
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(2), "{report:#}");
    assert_eq!(findings(&report), [Row {
        code: "parameters/removed".into(),
        severity: "error".into(),
        reason: "removed_key (execution)".into(),
        hint: Some("omit execution; use a nested sequence for ordered work".into()),
        at: at("rows", 3, 5),
        trail: vec!["outer@[0].incoming.execution".into()],
    }]);

    fs::write(fixture.cwd().join("rows"), source.replace("    execution: serial\n", "")).unwrap();
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(0), "{report:#}");
    assert!(findings(&report).is_empty(), "{report:#}");
}

#[test]
fn selected_key_advice_cannot_replace_the_consumed_map_operand() {
    let source = "- name: outer\n  prompt: ./ok.md\n  with: {}\n  wth: {}\n";
    let fixture = fixture("selected-replacement-collision", &[
        ("root.yaml", &root_reference("./rows::map(with, alias)")), ("rows", source), ("ok.md", "Okay."),
    ]);
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(0), "{report:#}");
    assert!(findings(&report).is_empty(), "{report:#}");

    fs::write(fixture.cwd().join("root.yaml"), root_reference("./rows::map(alternate, alias)")).unwrap();
    fs::write(fixture.cwd().join("rows"), source.replace("  with:", "  alternate:")).unwrap();
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(1), "{report:#}");
    assert_eq!(findings(&report), [wth(at("rows", 4, 3), &["outer@[0].wth"])]);
}

#[test]
fn selected_numeric_supplier_keys_preserve_the_authored_path_per_occurrence() {
    let root = "kind: sequence\nagent: goose\nsequence:\n  - {name: first, sequence: './rows -> rows[1]::map(01, sequence)'}\n  - {name: again, sequence: './rows -> rows[1]::map(01, sequence)'}\n";
    let source = "rows[1]:\n  - name: outer\n    '01':\n      - name: leg\n        prompt: ./ok.md\n        wth: {}\n";
    let fixture = fixture("selected-numeric-supplier-key", &[("root.yaml", root), ("rows", source), ("ok.md", "Okay.")]);
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(1), "{report:#}");
    assert_eq!(findings(&report), [
        wth(at("rows", 6, 9), &["first@sequence[0]", "outer@rows[1][0]", "leg@rows[1][0].01[0].wth"]),
        wth(at("rows", 6, 9), &["again@sequence[1]", "outer@rows[1][0]", "leg@rows[1][0].01[0].wth"]),
    ]);

    fs::write(fixture.cwd().join("rows"), source.replace("wth", "with")).unwrap();
    let (code, report) = check_json(&fixture, "root.yaml");
    assert_eq!(code, Some(0), "{report:#}");
    assert!(findings(&report).is_empty(), "{report:#}");
}

/// The excerpt rows the terminal report places under the location link
/// `link`, without the caret row.
fn placed(stderr: &str, link: &str) -> Vec<String> {
    let rows: Vec<String> = stderr
        .lines()
        .map(|line| match line.trim_start().strip_prefix('┃') {
            Some(row) => row.strip_prefix(' ').unwrap_or(row).trim_end().to_string(),
            None => String::new(),
        })
        .collect();
    let at = rows.iter().position(|row| row == link).unwrap_or_else(|| panic!("no `{link}` link:\n{stderr}"));
    rows[at + 1..].iter().take_while(|row| !row.is_empty()).filter(|row| row.trim() != "^").cloned().collect()
}

/// The terminal report of `claudine <args>`, which runs no provider.
fn report_text(fixture: &CliProcessFixture, args: &[&str]) -> String {
    let output = fixture.command().args(args).output().unwrap();
    crate::common::strip_ansi(&String::from_utf8_lossy(&output.stderr))
}

/// One `#[test]` per row: a key finding's terminal entry shows the key as
/// its own file wrote it, between that file's lines, whichever suggestion
/// the key earned. `$source` is the file holding the key, spelled `wth`.
macro_rules! key_site_case {
    ($($name:ident: $key:literal => $suggestion:literal, $root:expr, $file:literal, $source:expr, $link:literal, $rows:expr;)*) => {$(
        #[test]
        fn $name() {
            let root: Option<String> = $root;
            let source = $source.replace("wth", $key);
            let mut files = vec![($file, source.as_str()), ("x.md", "x\n")];
            if let Some(root) = &root {
                files.push(("seq.yaml", root.as_str()));
            }
            let fixture = fixture(stringify!($name), &files);
            let stderr = report_text(&fixture, &["sequence", "seq.yaml", "--dry-run"]);
            let expected: Vec<String> = $rows.iter().map(|row: &&str| row.replace("wth", $key)).collect();
            assert_eq!(placed(&stderr, $link), expected, "{stderr}");
            assert!(stderr.contains(concat!("- `", $suggestion, "`")), "the suggestion is kept: {stderr}");
        }
    )*};
}

const INLINE_STEP: &str = "kind: sequence\nagent: goose\nsequence:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n  - name: after\n    prompt: ./x.md\n";
const INLINE_ROWS: [&str; 5] = ["    - name: s", "      prompt: ./x.md", "▶     wth: {}", "    - name: after", "      prompt: ./x.md"];
const REFERENCED_STEP: &str = "kind: sequence\nsequence:\n  - name: s\n    prompt: ./x.md\n    wth: {}\n";
const REFERENCED_ROWS: [&str; 3] = ["    - name: s", "      prompt: ./x.md", "▶     wth: {}"];

key_site_case! {
    an_inline_near_miss_key_shows_its_line_between_its_neighbors: "wth" => "with", None, "seq.yaml", INLINE_STEP, "seq.yaml:6:5", INLINE_ROWS;
    an_inline_key_near_another_declared_key_shows_the_same_site: "whem" => "when", None, "seq.yaml", INLINE_STEP, "seq.yaml:6:5", INLINE_ROWS;
    a_referenced_near_miss_key_shows_the_lines_of_its_own_file: "wth" => "with", Some(root_reference("./steps.yaml")), "steps.yaml",
        REFERENCED_STEP, "steps.yaml:5:5", REFERENCED_ROWS;
    a_referenced_key_near_another_declared_key_shows_the_same_site: "whem" => "when", Some(root_reference("./steps.yaml")), "steps.yaml",
        REFERENCED_STEP, "steps.yaml:5:5", REFERENCED_ROWS;
    a_yaml_rows_near_miss_key_shows_the_lines_of_the_row_file: "wth" => "with", Some(root_reference("./steps.yaml")), "steps.yaml",
        "- name: s\n  prompt: ./x.md\n  wth: {}\n", "steps.yaml:3:3", ["  - name: s", "    prompt: ./x.md", "▶   wth: {}"];
    a_json_rows_near_miss_key_shows_the_lines_of_the_row_file: "wth" => "with", Some(root_reference("./steps.json")), "steps.json",
        "[{\"name\": \"s\", \"prompt\": \"./x.md\",\n  \"wth\": {}}]\n", "steps.json:2:3",
        ["  [{\"name\": \"s\", \"prompt\": \"./x.md\",", "▶   \"wth\": {}}]"];
    a_json5_rows_near_miss_key_shows_the_lines_of_the_row_file: "wth" => "with", Some(root_reference("./steps.json5")), "steps.json5",
        "[{name: 's', prompt: './x.md',\n  wth: {},}]\n", "steps.json5:2:3", ["  [{name: 's', prompt: './x.md',", "▶   wth: {},}]"];
    a_jsonl_rows_near_miss_key_shows_the_line_of_the_row_file: "wth" => "with", Some(root_reference("./steps.jsonl")), "steps.jsonl",
        "{\"name\": \"first\", \"prompt\": \"./x.md\"}\n{\"wth\": {}, \"name\": \"s\", \"prompt\": \"./x.md\"}\n", "steps.jsonl:2:2",
        ["  {\"name\": \"first\", \"prompt\": \"./x.md\"}", "▶ {\"wth\": {}, \"name\": \"s\", \"prompt\": \"./x.md\"}"];
}

const ADVICE: &str = "---\n$schema:\n  prompt: string\n  \"<string>\": unknown\n  $advise-unknown-keys: [agent]\npromt: x\nagent: goose\ncolour: blue\n---\nBody\n";
const ADVICE_ROWS: [&str; 5] = ["    \"<string>\": unknown", "    $advise-unknown-keys: [agent]", "▶ promt: x", "  agent: goose", "  colour: blue"];

/// A document's own passive advice keeps the site Darkmatter captured.
#[test]
fn a_dry_run_root_advice_shows_its_key_between_its_neighbors() {
    let fixture = fixture("key-advice-dry", &[("advice.md", ADVICE)]);
    let stderr = report_text(&fixture, &["compose", "--goose", "--dry-run", "advice.md"]);
    assert!(stderr.contains("(parameters/unknown)") && stderr.contains("- `prompt`"), "{stderr}");
    assert_eq!(placed(&stderr, "advice.md:6:1"), ADVICE_ROWS, "{stderr}");
    let output = fixture.command().args(["compose", "--goose", "--dry-run", "--json", "advice.md"]).output().unwrap();
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stdout)));
    let advice: Vec<_> = envelope["diagnostics"].as_array().unwrap().iter().filter(|row| row["code"] == "parameters/unknown").collect();
    let [row] = advice.as_slice() else { panic!("one advice row: {envelope:#}") };
    assert!(!row["message"].as_str().unwrap().contains("promt: x"), "the message carries no source: {row:#}");
}

#[cfg(feature = "test-fixtures")]
#[test]
fn a_live_root_advice_shows_its_key_between_its_neighbors() {
    let fixture = CliProcessFixture::named("key-advice-live");
    fixture.install_fake_provider("goose");
    fs::write(fixture.cwd().join("advice.md"), ADVICE.replace("  \"<string>\": unknown\n", "")).unwrap();
    let marker = fixture.cwd().join("provider-launched.txt");
    let output = fixture.command().env("PROVIDER_MARKER", &marker).args(["compose", "--goose", "advice.md"]).output().unwrap();
    let stderr = crate::common::strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success() && marker.exists(), "the advice stops nothing: {stderr}");
    assert!(stderr.contains("(parameters/unknown)") && stderr.contains("- `prompt`"), "{stderr}");
    assert_eq!(placed(&stderr, "advice.md:5:1"), ["    prompt: string", "    $advise-unknown-keys: [agent]", "▶ promt: x", "  agent: goose", "  colour: blue"], "{stderr}");
}
