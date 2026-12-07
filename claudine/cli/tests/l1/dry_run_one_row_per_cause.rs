//! A dry run reports one row for one authored cause, however many of its
//! passes meet it.
//!
//! The check reaches a prompt through several passes (the condition-blind
//! reference walk, the input check, the preview and its retry, a sequence
//! document's own preparation), and each can meet the same typed cause. Each
//! case below names the cause, the route that reaches it, and the exact rows
//! the dry run prints: code, the noun its message names, and the authored
//! position. Its fixed control (the file created, the slot legal) checks
//! clean. Distinct authored sections, and repeated task occurrences of one
//! file, stay distinct rows. When a schema cannot be prepared, its one
//! error stays separate from the launch checks that need its values.
//!
//! - an inline prompt's `prologue:`/`epilogue:` is the section's, at the
//!   frontmatter value, though its generated body is composed apart from the
//!   file;
//! - a `$schema` slot that reads a bare document key is the slot's own typed
//!   row, at the slot, reused by the launch check;
//! - a `$schema` that cannot be loaded or parsed reports `schema/missing-file`
//!   or `schema/malformed` once, at the `$schema` value;
//! - a sequence's own failed verdict is not met again by a body step that
//!   composes that document.

use std::fs;

use serde_json::Value;

use crate::common::CliProcessFixture;

const REFERENCE: &str = "transclude/missing-file";
const REPEATED_MAP: &str = "items: [clip, clip-long, clip]\n$schema:\n  items: string[]\n";
const MAP_BODY: &str = "::map items \"i => i\"\n::file ./{{ i }}.md\n::end-map\n";
const FORBIDDEN_BINDING: &str = "expression/not-allowed";
const SCHEMA_LOAD: &str = "schema/missing-file";
const SCHEMA_PARSE: &str = "schema/malformed";
const SCHEMA_VALIDATION: &str = "parameters/invalid-value";
const NO_EXECUTABLE: &str = "composition.no_executable";
const NOT_CHECKED: &str = "dm.check.not_checked";
const LAUNCH_UNCHECKED: &str = "not checked: launch controls (the launch schema could not be prepared)";
const TIMEOUTS_UNCHECKED: &str = "not checked: timeouts (the launch schema could not establish the effective value)";
const INLINE_UNCHECKED: &str = "not checked: interactive inline composition (the launch schema could not establish the effective value)";
const INTERACTIVE_TIMEOUT_UNCHECKED: &str = "not checked: interactive timeout (the launch schema could not establish the effective value)";

/// One expected row: its code, its reference construct or reason phrase, where it is
/// (`file`, line, column), and the property of the task it is under.
struct Row {
    code: &'static str,
    noun: &'static str,
    at: Option<(&'static str, u64, u64)>,
    task: Option<&'static str>,
}

const fn row(code: &'static str, noun: &'static str, at: Option<(&'static str, u64, u64)>, task: Option<&'static str>) -> Row {
    Row { code, noun, at, task }
}

/// An inline prompt with a missing `prologue:` (line 4) beside `prompt:`.
const INLINE_PROLOGUE: &str = "---\ntitle: x\nagent: claude\nprologue: ./pro.md\nprompt: \"Hello.\"\n---\n";
/// An inline prompt whose second `epilogue:` item (line 6) is missing.
const INLINE_EPILOGUE: &str = "---\ntitle: x\nagent: claude\nepilogue:\n  - ./ok.md\n  - ./epi.md\nprompt: \"Hello.\"\n---\n";
/// Both sections missing: two authored causes.
const INLINE_BOTH: &str =
    "---\ntitle: x\nagent: claude\nprologue: ./pro.md\nepilogue:\n  - ./ok.md\n  - ./epi.md\nprompt: \"Hello.\"\n---\n";
/// A chained prompt with a missing `prologue:` (line 4).
const DIRECT_PROLOGUE: &str = "---\ntitle: x\nagent: claude\nprologue: ./pro.md\n---\nBody.\n";
/// A sequence whose body step composes the root, with its missing
/// `prologue:` (line 3).
const BODY_PROLOGUE: &str = "---\nagent: claude\nprologue: ./pro.md\nsequence:\n  - name: body\n---\nBody.\n";

/// A schema whose slot reads a bare document key (line 3, column 20).
const BAD_SLOT: &str = "kind: schema\n$schema:\n  choice: \"enum({{ choices }})\"\n";
/// The same slot reading a data file, which a dry run may read.
const LEGAL_SLOT: &str = "kind: schema\n$schema:\n  choice: \"enum({{ load_data(\\\"./choices.yaml\\\", \\\"string[]\\\") }})\"\n";
const SLOT_DIRECT: &str = "---\n$schema: ./s.yaml\nagent: claude\nchoice: a\n---\nBody.\n";
const SLOT_INLINE: &str = "---\n$schema: ./s.yaml\nagent: claude\nchoice: a\nprompt: \"Hello.\"\n---\n";
const SLOT_ROOT: &str = "kind: sequence\n$schema: ./s.yaml\nagent: claude\nchoice: a\nsequence:\n  - name: one\n    prompt: ./ok.md\n";
const SLOT_BODY: &str = "---\n$schema: ./s.yaml\nagent: claude\nchoice: a\nsequence:\n  - name: body\n---\nBody.\n";

/// A `$schema` (line 2, column 10) naming no file.
const MISSING_SCHEMA: &str = "---\n$schema: ./nope.yaml\nagent: claude\n---\nBody.\n";
const MISSING_SCHEMA_INLINE: &str = "---\n$schema: ./nope.yaml\nagent: claude\nprompt: \"Hello.\"\n---\n";
/// An inline `$schema` whose `count` (line 3, column 10) does not parse.
const UNPARSED_SCHEMA: &str = "---\n$schema:\n  count: \"nmber(min(0)\"\nagent: claude\ncount: 1\n---\nBody.\n";
/// A sequence whose own required value (line 3, column 8) fails its schema,
/// and whose body step composes it.
const ROOT_INVALID_BODY: &str =
    "---\nagent: claude\ntopic: missing\n$schema:\n  topic: enum(a; required)\nsequence:\n  - name: body\n---\nBody {{ topic }}.\n";
/// A sequence whose own `$schema` (line 3, column 10) names no file, and
/// whose body step composes it.
const ROOT_MISSING_SCHEMA_BODY: &str = "---\nagent: claude\n$schema: ./nope.yaml\nsequence:\n  - name: body\n---\nBody.\n";

const OK: &str = "---\ntitle: ok\n---\nOK.\n";

fn single(name: &'static str, text: &str) -> Vec<(&'static str, String)> {
    vec![(name, text.to_string())]
}

/// `files`, plus `ok.md`.
fn with_ok(mut files: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    files.push(("ok.md", OK.to_string()));
    files
}

/// `files`, plus the created targets `pro.md` and `epi.md`.
fn created(files: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    let mut files = with_ok(files);
    files.push(("pro.md", "Prologue.\n".to_string()));
    files.push(("epi.md", "Epilogue.\n".to_string()));
    files
}

/// A sequence of tasks, each running `prompt: <file>`.
fn tasks(prompts: &[&str], doc: &'static str, text: &str) -> Vec<(&'static str, String)> {
    let mut seq = "kind: sequence\nagent: claude\nsequence:\n".to_string();
    for (index, prompt) in prompts.iter().enumerate() {
        seq.push_str(&format!("  - name: t{index}\n    prompt: ./{prompt}\n"));
    }
    vec![("seq.yaml", seq), (doc, text.to_string())]
}

/// `files` beside the bad slot's schema.
fn bad_slot(mut files: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    files.push(("s.yaml", BAD_SLOT.to_string()));
    with_ok(files)
}

/// `files` beside the legal slot's schema and its data.
fn legal_slot(mut files: Vec<(&'static str, String)>) -> Vec<(&'static str, String)> {
    files.push(("s.yaml", LEGAL_SLOT.to_string()));
    files.push(("choices.yaml", "- a\n- b\n".to_string()));
    with_ok(files)
}

/// A fixture holding `files`, with a `claude` on its `PATH` that the check
/// only looks up.
fn staged(name: &str, files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    let path = fixture.bin_dir().join(format!("claude{}", std::env::consts::EXE_SUFFIX));
    fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    for (file, text) in files {
        fs::write(fixture.cwd().join(file), text).unwrap();
    }
    fixture
}

macro_rules! repeated_inclusions {
    ($($name:ident($shape:literal, $tolerates:literal)),+ $(,)?) => {$(
        #[test]
        fn $name() {
            check_repeated_inclusions($shape, $tolerates);
        }
    )+};
}

repeated_inclusions!(
    reference_walk_preserves_collection_occurrences("map", false),
    reference_walk_preserves_repeated_child_occurrences("children", false),
    recovery_warnings_preserve_collection_occurrences("map", true),
    recovery_warnings_preserve_repeated_child_occurrences("children", true),
    recovery_warnings_preserve_repeated_unsupported_inclusions("unsupported", true),
    recovery_warnings_preserve_repeated_child_failures("expression", true),
);

fn check_repeated_inclusions(shape: &str, tolerates: bool) {
    let policy = if tolerates { "ignore_invalid: true\n" } else { "" };
    let (frontmatter, body, child, names): (&str, &str, &str, &[_]) = match shape {
        "map" => (REPEATED_MAP, MAP_BODY, "", &["./clip.md", "./clip-long.md", "./clip.md"]),
        "children" => ("prologue: [./child.md, ./child.md]\n", "", "::file ./clip.md\n", &["./clip.md", "./clip.md"]),
        "unsupported" => ("", "::file ./child.md\n\n::file ./child.md\n", "::file ./wrong.txt\n", &["wrong.txt", "wrong.txt"]),
        "expression" => ("", "::file ./child.md\n\n::file ./child.md\n", "{{ 1 / 0 }}\n", &["divides by zero", "divides by zero"]),
        _ => unreachable!(),
    };
    let text = format!("---\nagent: claude\n{policy}{frontmatter}---\nVisible.\n\n{body}");
    // `ignore_invalid` is isolated: a child whose own inclusion fails
    // tolerates it only by writing the key itself.
    let child = match shape {
        "children" | "unsupported" if tolerates => format!("---\n{policy}---\n{child}"),
        _ => child.to_string(),
    };
    let fixture = staged("repeated-inclusion-occurrences", &[
        ("doc.md", text), ("child.md", child), ("wrong.txt", "Text.\n".to_string()),
    ]);
    let check = || {
        let output = fixture.command().args(["compose", "doc.md", "--dry-run", "--json"]).output().unwrap();
        let report: Value = serde_json::from_slice(&output.stdout).unwrap();
        (output.status.code(), report)
    };
    let code = match shape {
        "unsupported" => "transclude/invalid-option",
        "expression" => "expression/arguments/invalid-value",
        _ => REFERENCE,
    };
    let (exit, report) = check();
    assert_eq!(exit, Some(if tolerates { 1 } else { 2 }), "{report:#?}");
    let rows = report["diagnostics"].as_array().unwrap();
    let cases: Vec<_> = rows.iter().filter(|row| row["code"] == code).collect();
    assert_eq!(cases.len(), names.len(), "{report:#?}");
    for (row, name) in cases.into_iter().zip(names) {
        assert_eq!(row["severity"], if tolerates { "warn" } else { "error" }, "{row:#?}");
        // A tolerated miss is the failure's own record at warning grade:
        // the reference row's wording and evidence, its fix included.
        if tolerates && code != REFERENCE {
            assert!(row["message"].as_str().unwrap().contains(name), "{row:#?}");
        } else {
            assert_eq!(row["detail"]["reference"], *name, "{row:#?}");
        }
        let file = row["location"]["file"].as_str().unwrap();
        assert!(file.ends_with(if matches!(shape, "map" | "expression") { "doc.md" } else { "child.md" }), "{row:#?}");
        if matches!(shape, "children" | "unsupported") {
            assert_eq!(row["trail"][0]["frame"], "included", "{row:#?}");
        }
    }
    fs::write(fixture.cwd().join("clip.md"), "Clip.\n").unwrap();
    fs::write(fixture.cwd().join("clip-long.md"), "Long clip.\n").unwrap();
    if matches!(shape, "unsupported" | "expression") {
        fs::write(fixture.cwd().join("child.md"), "::file ./clip.md\n").unwrap();
    }
    let (exit, fixed) = check();
    assert_eq!(exit, Some(0), "{fixed:#?}");
    assert!(fixed["diagnostics"].as_array().unwrap().iter().all(|row| row["code"] != code), "{fixed:#?}");
}

#[test]
fn root_body_positions_and_live_preflight_keep_the_same_reference_occurrences() {
    let doc = format!("---\nagent: claude\nsequence: [{{name: one}}, {{name: two}}]\n{REPEATED_MAP}---\nVisible.\n\n{MAP_BODY}");
    let fixture = staged("root-body-repeated-inclusions", &[("seq.md", doc)]);
    let dry = fixture.command().args(["sequence", "seq.md", "--dry-run", "--json"]).output().unwrap();
    let report: Value = serde_json::from_slice(&dry.stdout).unwrap();
    let targets: Vec<_> = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == REFERENCE).map(|row| row["detail"]["reference"].as_str().unwrap()).collect();
    assert_eq!(dry.status.code(), Some(2), "{report:#?}");
    assert_eq!(targets, ["./clip.md", "./clip-long.md", "./clip.md"], "{report:#?}");
    let live = fixture.command().args(["sequence", "seq.md"]).output().unwrap();
    assert_eq!(live.status.code(), Some(1), "{live:?}");
    let stderr = String::from_utf8_lossy(&live.stderr);
    assert_eq!(stderr.matches("(transclude/missing-file)").count(), 3, "{stderr}");
    assert!(stderr.contains("::file") && stderr.contains("./clip.md") && stderr.contains("./clip-long.md"), "{stderr}");
}

/// Asserts that `actual` is exactly `expected`, row for row.
fn assert_rows(actual: &[Value], expected: &[Row]) {
    assert_eq!(actual.len(), expected.len(), "{actual:#?}");
    for (actual, expected) in actual.iter().zip(expected) {
        assert_eq!(actual["code"], expected.code, "{actual:#?}");
        if expected.code == NOT_CHECKED {
            assert_eq!(actual["severity"], "info", "{actual:#?}");
        }
        let message = match expected.code {
            NOT_CHECKED | NO_EXECUTABLE => actual["message"].as_str().unwrap(),
            _ => {
                let reason = actual["detail"]["reason"].as_str().expect("the classified problem retains its typed reason");
                // A migrated template names its verdict with a token and writes the sentence itself.
                if reason.chars().all(|c| c.is_ascii_lowercase() || c == '_') { actual["message"].as_str().unwrap() } else { reason }
            }
        };
        if expected.code == REFERENCE {
            assert_eq!(actual["detail"]["construct"], expected.noun, "{actual:#?}");
            assert!(message.starts_with("No file exists at "), "{actual:#?}");
        } else {
            assert!(message.contains(expected.noun), "`{}` names `{}`: {actual:#?}", expected.code, expected.noun);
        }
        match expected.at {
            Some((file, line, column)) => {
                let source = &actual["location"];
                let named = source["file"].as_str().unwrap().replace('\\', "/");
                assert!(named.ends_with(&format!("/{file}")), "at {file}: {actual:#?}");
                assert_eq!((source["line"].as_u64(), source["column"].as_u64()), (Some(line), Some(column)), "{actual:#?}");
            }
            None => assert!(actual["location"]["line"].is_null(), "{actual:#?}"),
        }
        let property = actual["trail"].as_array().and_then(|frames| frames.last()).map(|frame| frame["property"].clone());
        assert_eq!(property, expected.task.map(Value::from), "{actual:#?}");
    }
}

/// One `#[test]` per case: the dry run's exit status and its exact rows.
macro_rules! one_row_per_cause {
    ($($name:ident: $files:expr, [$($arg:expr),+] => $exit:expr, [$($row:expr),* $(,)?];)*) => {$(
        #[test]
        fn $name() {
            let fixture = staged(concat!("one-row-", stringify!($name)), &$files);
            let output = fixture.command().args([$($arg),+]).args(["--dry-run", "--json"]).output().unwrap();
            assert!(!fixture.audio_spool().exists());
            let stdout = String::from_utf8_lossy(&output.stdout);
            let report: Value = serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("not JSON:\n{stdout}"));
            let rows = report["diagnostics"].as_array().unwrap();
            assert_eq!(output.status.code(), Some($exit), "{rows:#?}");
            assert_rows(rows, &[$($row),*]);
        }
    )*};
}

one_row_per_cause! {
    // R2-F3.1: standalone inline compose, each section alone, then both.
    inline_prologue_is_one_row_at_its_value: single("notes.md", INLINE_PROLOGUE), ["inline-compose", "notes.md"] => 2,
        [row(REFERENCE, "prologue:", Some(("notes.md", 4, 11)), None)];
    inline_epilogue_item_is_one_row_at_its_value: with_ok(single("notes.md", INLINE_EPILOGUE)), ["inline-compose", "notes.md"] => 2,
        [row(REFERENCE, "epilogue:", Some(("notes.md", 6, 5)), None)];
    inline_sections_are_one_row_each: with_ok(single("notes.md", INLINE_BOTH)), ["inline-compose", "notes.md"] => 2, [
        row(REFERENCE, "prologue:", Some(("notes.md", 4, 11)), None),
        row(REFERENCE, "epilogue:", Some(("notes.md", 7, 5)), None),
    ];
    inline_sections_created_check_clean: created(single("notes.md", INLINE_BOTH)), ["inline-compose", "notes.md"] => 0, [];

    // R2-F3.2: a sequence's inline prompt file, once per task occurrence.
    inline_prompt_task_sections_are_one_row_per_occurrence: with_ok(tasks(&["notes.md", "notes.md"], "notes.md", INLINE_BOTH)),
        ["sequence", "seq.yaml"] => 2, [
        row(REFERENCE, "prologue:", Some(("notes.md", 4, 11)), Some("sequence[0]")),
        row(REFERENCE, "epilogue:", Some(("notes.md", 7, 5)), Some("sequence[0]")),
        row(REFERENCE, "prologue:", Some(("notes.md", 4, 11)), Some("sequence[1]")),
        row(REFERENCE, "epilogue:", Some(("notes.md", 7, 5)), Some("sequence[1]")),
    ];
    inline_prompt_task_sections_created_check_clean: created(tasks(&["notes.md", "notes.md"], "notes.md", INLINE_BOTH)),
        ["sequence", "seq.yaml"] => 0, [];

    // R2-F3.3: the chained controls keep their one located row.
    direct_prologue_is_one_row_at_its_value: single("doc.md", DIRECT_PROLOGUE), ["compose", "doc.md"] => 2,
        [row(REFERENCE, "prologue:", Some(("doc.md", 4, 11)), None)];
    direct_prologue_created_checks_clean: created(single("doc.md", DIRECT_PROLOGUE)), ["compose", "doc.md"] => 0, [];
    chained_prompt_task_prologue_is_one_row: tasks(&["doc.md"], "doc.md", DIRECT_PROLOGUE), ["sequence", "seq.yaml"] => 2,
        [row(REFERENCE, "prologue:", Some(("doc.md", 4, 11)), Some("sequence[0]"))];
    chained_prompt_task_prologue_created_checks_clean: created(tasks(&["doc.md"], "doc.md", DIRECT_PROLOGUE)),
        ["sequence", "seq.yaml"] => 0, [];
    body_step_prologue_is_one_row: single("seq.md", BODY_PROLOGUE), ["sequence", "seq.md"] => 2, [
        row(NO_EXECUTABLE, "composes the body", None, Some("sequence[0]")),
        row(REFERENCE, "prologue:", Some(("seq.md", 3, 11)), Some("sequence[0]")),
    ];
    body_step_prologue_created_checks_clean: created(single("seq.md", BODY_PROLOGUE)), ["sequence", "seq.md"] => 0,
        [row(NO_EXECUTABLE, "composes the body", None, Some("sequence[0]"))];

    // R2-F3.5: an illegal slot is the slot's own row, once per occurrence.
    direct_slot_is_one_typed_row: bad_slot(single("doc.md", SLOT_DIRECT)), ["compose", "doc.md"] => 2, [
        row(FORBIDDEN_BINDING, "reads a value that a schema slot may not use", Some(("s.yaml", 3, 20)), None),
        row(NOT_CHECKED, LAUNCH_UNCHECKED, None, None),
        row(NOT_CHECKED, TIMEOUTS_UNCHECKED, None, None),
        row(NOT_CHECKED, INTERACTIVE_TIMEOUT_UNCHECKED, None, None),
    ];
    inline_slot_is_one_typed_row: bad_slot(single("notes.md", SLOT_INLINE)), ["inline-compose", "notes.md"] => 2, [
        row(FORBIDDEN_BINDING, "reads a value that a schema slot may not use", Some(("s.yaml", 3, 20)), None),
        row(NOT_CHECKED, LAUNCH_UNCHECKED, None, None),
        row(NOT_CHECKED, TIMEOUTS_UNCHECKED, None, None),
        row(NOT_CHECKED, INLINE_UNCHECKED, None, None),
        row(NOT_CHECKED, INTERACTIVE_TIMEOUT_UNCHECKED, None, None),
    ];
    prompt_task_slot_is_one_typed_row_per_occurrence: bad_slot(tasks(&["doc.md", "doc.md"], "doc.md", SLOT_DIRECT)),
        ["sequence", "seq.yaml"] => 2, [
        row(FORBIDDEN_BINDING, "reads a value that a schema slot may not use", Some(("s.yaml", 3, 20)), Some("sequence[0]")),
        row(NOT_CHECKED, LAUNCH_UNCHECKED, None, Some("sequence[0]")),
        row(NOT_CHECKED, TIMEOUTS_UNCHECKED, None, Some("sequence[0]")),
        row(NOT_CHECKED, INTERACTIVE_TIMEOUT_UNCHECKED, None, Some("sequence[0]")),
        row(FORBIDDEN_BINDING, "reads a value that a schema slot may not use", Some(("s.yaml", 3, 20)), Some("sequence[1]")),
        row(NOT_CHECKED, LAUNCH_UNCHECKED, None, Some("sequence[1]")),
        row(NOT_CHECKED, TIMEOUTS_UNCHECKED, None, Some("sequence[1]")),
        row(NOT_CHECKED, INTERACTIVE_TIMEOUT_UNCHECKED, None, Some("sequence[1]")),
    ];
    sequence_root_slot_is_one_typed_row: bad_slot(single("seq.yaml", SLOT_ROOT)), ["sequence", "seq.yaml"] => 2, [
        row(FORBIDDEN_BINDING, "reads a value that a schema slot may not use", Some(("s.yaml", 3, 20)), None),
        // Phase 1c composes the root against that verdict (R7-F1.2).
        row(NOT_CHECKED, "composition (seq.yaml failed its own checks)", None, None),
        row(NOT_CHECKED, "inputs and preview", None, Some("sequence[0]")),
    ];
    direct_legal_slot_checks_clean: legal_slot(single("doc.md", SLOT_DIRECT)), ["compose", "doc.md"] => 0, [];
    inline_legal_slot_checks_clean: legal_slot(single("notes.md", SLOT_INLINE)), ["inline-compose", "notes.md"] => 0, [];
    prompt_task_legal_slot_checks_clean: legal_slot(tasks(&["doc.md", "doc.md"], "doc.md", SLOT_DIRECT)),
        ["sequence", "seq.yaml"] => 0, [];

    // R2-F3.6: a `$schema` that cannot be prepared is the launch check's
    // class, at the `$schema` value.
    direct_missing_schema_is_one_row: single("doc.md", MISSING_SCHEMA), ["compose", "doc.md"] => 2, [
        row(SCHEMA_LOAD, "No file matches the schema reference", Some(("doc.md", 2, 10)), None),
        row(NOT_CHECKED, LAUNCH_UNCHECKED, None, None),
        row(NOT_CHECKED, TIMEOUTS_UNCHECKED, None, None),
        row(NOT_CHECKED, INTERACTIVE_TIMEOUT_UNCHECKED, None, None),
    ];
    inline_missing_schema_is_one_row: single("notes.md", MISSING_SCHEMA_INLINE), ["inline-compose", "notes.md"] => 2, [
        row(SCHEMA_LOAD, "No file matches the schema reference", Some(("notes.md", 2, 10)), None),
        row(NOT_CHECKED, LAUNCH_UNCHECKED, None, None),
        row(NOT_CHECKED, TIMEOUTS_UNCHECKED, None, None),
        row(NOT_CHECKED, INLINE_UNCHECKED, None, None),
        row(NOT_CHECKED, INTERACTIVE_TIMEOUT_UNCHECKED, None, None),
    ];
    prompt_task_missing_schema_is_one_row: tasks(&["doc.md"], "doc.md", MISSING_SCHEMA), ["sequence", "seq.yaml"] => 2, [
        row(SCHEMA_LOAD, "No file matches the schema reference", Some(("doc.md", 2, 10)), Some("sequence[0]")),
        row(NOT_CHECKED, LAUNCH_UNCHECKED, None, Some("sequence[0]")),
        row(NOT_CHECKED, TIMEOUTS_UNCHECKED, None, Some("sequence[0]")),
        row(NOT_CHECKED, INTERACTIVE_TIMEOUT_UNCHECKED, None, Some("sequence[0]")),
    ];
    direct_unparsed_schema_is_one_row: single("doc.md", UNPARSED_SCHEMA), ["compose", "doc.md"] => 2, [
        row(SCHEMA_PARSE, "The failure is in a constraint list.", Some(("doc.md", 3, 10)), None),
        row(NOT_CHECKED, LAUNCH_UNCHECKED, None, None),
        row(NOT_CHECKED, TIMEOUTS_UNCHECKED, None, None),
        row(NOT_CHECKED, INTERACTIVE_TIMEOUT_UNCHECKED, None, None),
    ];

    // R2-F3.7: a body step does not meet its own document's failed verdict
    // again.
    body_step_of_a_root_with_a_bad_slot_is_not_previewed: bad_slot(single("seq.md", SLOT_BODY)), ["sequence", "seq.md"] => 2, [
        row(FORBIDDEN_BINDING, "reads a value that a schema slot may not use", Some(("s.yaml", 3, 20)), None),
        row(NO_EXECUTABLE, "composes the body", None, Some("sequence[0]")),
        row(NOT_CHECKED, "preview (seq.md failed its own checks)", None, Some("sequence[0]")),
        row(NOT_CHECKED, LAUNCH_UNCHECKED, None, Some("sequence[0]")),
        row(NOT_CHECKED, TIMEOUTS_UNCHECKED, None, Some("sequence[0]")),
        row(NOT_CHECKED, INTERACTIVE_TIMEOUT_UNCHECKED, None, Some("sequence[0]")),
    ];
    body_step_of_a_root_with_an_invalid_value_is_not_previewed: single("seq.md", ROOT_INVALID_BODY), ["sequence", "seq.md"] => 2, [
        row(SCHEMA_VALIDATION, "is not one of", Some(("seq.md", 3, 8)), None),
        row(NO_EXECUTABLE, "composes the body", None, Some("sequence[0]")),
        row(NOT_CHECKED, "preview (seq.md failed its own checks)", None, Some("sequence[0]")),
    ];
    body_step_of_a_root_with_a_missing_schema_is_not_previewed: single("seq.md", ROOT_MISSING_SCHEMA_BODY), ["sequence", "seq.md"] => 2, [
        row(SCHEMA_LOAD, "No file matches the schema reference", Some(("seq.md", 3, 10)), None),
        row(NO_EXECUTABLE, "composes the body", None, Some("sequence[0]")),
        row(NOT_CHECKED, "preview (seq.md failed its own checks)", None, Some("sequence[0]")),
        row(NOT_CHECKED, LAUNCH_UNCHECKED, None, Some("sequence[0]")),
        row(NOT_CHECKED, TIMEOUTS_UNCHECKED, None, Some("sequence[0]")),
        row(NOT_CHECKED, INTERACTIVE_TIMEOUT_UNCHECKED, None, Some("sequence[0]")),
    ];
}
