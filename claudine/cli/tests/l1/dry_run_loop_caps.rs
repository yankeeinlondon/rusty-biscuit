//! Grammar and schema checks agree on the reporting of a sequence loop cap.

use std::fs;

use serde_json::Value;

use crate::common::CliProcessFixture;

const SCHEMA: &str = "parameters/invalid-value";
const PROMPT: &str = "sequence: [{name: child, prompt: ./child.md}]\n";
const BODY: &str = "sequence: [{name: body}]\n";
const MIXED: &str = "sequence: [{name: body}, {name: child, prompt: ./child.md}]\n";

fn document(fields: &str, body: &str) -> String {
    format!("---\nkind: sequence\nagent: goose\n{fields}---\n{body}\n")
}

fn workflow(fields: &str) -> String {
    format!("kind: sequence\n# Executable fixture\nagent: goose\n{fields}")
}

fn report(name: &str, fields: &str, files: &[(&str, String)], exit: i32) -> Value {
    report_document(name, "seq.yaml", &workflow(fields), files, exit)
}

fn report_document(name: &str, filename: &str, root: &str, files: &[(&str, String)], exit: i32) -> Value {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    fs::write(fixture.cwd().join(filename), root).unwrap();
    fs::write(fixture.cwd().join("child.md"), "Run.\n").unwrap();
    for (path, data) in files {
        fs::write(fixture.cwd().join(path), data).unwrap();
    }
    let marker = fixture.cwd().join("launches");
    let output = fixture.command()
        .env("PROVIDER_MARKER", &marker)
        .args(["sequence", filename, "--dry-run", "--json"])
        .output().unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(exit), "{report:#}");
    assert!(!marker.exists(), "{report:#}");
    report
}

fn errors(report: &Value) -> Vec<&Value> {
    report["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect()
}

fn related_source_matches(row: &Value, target: &Value) -> bool {
    let source = &row["related"][0]["source"];
    let file = |point: &Value| biscuit_file::to_forward_slash_string(std::path::Path::new(point["file"].as_str().unwrap()));
    file(source) == file(target) && source["inserted"] == false
        && ["line", "column"].into_iter().all(|key| source[key] == target[key])
}

fn assert_cap(report: &Value, file: &str, line: u64, mode_error: bool) {
    let rows = errors(report);
    assert_eq!(rows.len(), 1 + usize::from(mode_error), "{report:#}");
    let cap = rows.iter().find(|row| row["detail"]["reason"] == "loop_invalid"
            && row["detail"]["rule"].as_str().is_some_and(|rule| rule.starts_with("loop_max_")))
        .unwrap_or_else(|| panic!("{report:#}"));
    assert_eq!(cap["code"], "lifecycle/invalid-value", "{report:#}");
    assert_eq!(cap["location"]["file"].as_str().unwrap().rsplit(['/', '\\']).next(), Some(file), "{report:#}");
    assert_eq!(cap["location"]["line"], line, "{report:#}");
    if mode_error {
        let mode = rows.iter().find(|row| row["code"] == SCHEMA).unwrap();
        let message = mode["message"].as_str().unwrap();
        assert!(message.contains("/mode") && !message.contains("/max"), "{report:#}");
    }
}

#[test]
fn root_zero_cap_keeps_the_independent_mode_error() {
    let fields = format!("mode: true\n{PROMPT}loop:\n  while: 'true'\n  max: 0\n");
    assert_cap(&report("root-zero-cap", &fields, &[], 2), "seq.yaml", 8, true);
}

#[test]
fn root_positive_cap_clears_only_the_cap_error() {
    let fields = format!("mode: true\n{PROMPT}loop:\n  while: 'true'\n  max: 1\n");
    let report = report("root-positive-cap", &fields, &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], SCHEMA, "{report:#}");
    assert!(rows[0]["message"].as_str().unwrap().contains("/mode"), "{report:#}");
}

macro_rules! root_caps {
    ($($name:ident: $cap:literal;)*) => {$(
        #[test]
        fn $name() {
            let fields = format!("mode: true\n{PROMPT}loop:\n  while: 'true'\n  max: {}\n", $cap);
            assert_cap(&report(stringify!($name), &fields, &[], 2), "seq.yaml", 8, true);
        }
    )*};
}

root_caps! {
    root_negative: "-1";
    root_empty_string: "''";
    root_plain_string: "banana";
    root_fraction: "1.5";
    root_negative_fraction: "-1.5";
    root_array: "[]";
    root_null: "null";
}

#[test]
fn root_flow_cap() {
    let fields = format!("mode: true\n{PROMPT}loop: {{while: 'true', max: 0}}\n");
    let report = report("root-flow-cap", &fields, &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 2, "{report:#}");
    assert!(rows[0]["message"].as_str().unwrap().contains("`max`"), "{report:#}");
    assert!(rows[1]["message"].as_str().unwrap().contains("/mode"), "{report:#}");
    assert!(!rows[1]["message"].as_str().unwrap().contains("/max"), "{report:#}");
}

#[test]
fn root_interpolated_cap_clears_only_the_cap_error() {
    let fields = format!("mode: true\ncount: 1\n{PROMPT}loop:\n  while: 'true'\n  max: '{{{{ count }}}}'\n");
    let report = report("root-template-cap", &fields, &[], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 1, "{report:#}");
    assert_eq!(rows[0]["code"], SCHEMA, "{report:#}");
    assert!(!rows[0]["message"].as_str().unwrap().contains("/max"), "{report:#}");
}

#[test]
fn root_body_cap_only_blocks_preview_on_the_grammar_row() {
    let fields = format!("{BODY}loop:\n  while: 'true'\n  max: 0\n");
    let report = report_document("root-body-cap", "seq.md", &document(&fields, "Invocation."), &[], 2);
    assert_cap(&report, "seq.md", 7, false);
    let cap = errors(&report)[0];
    assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| {
        row["message"].as_str().is_some_and(|message| message.contains("not checked: preview"))
            && related_source_matches(row, &cap["location"])
    }), "{report:#}");
}

#[test]
fn mixed_root_cap_links_the_body_and_explicit_probe_to_one_refusal() {
    let fields = "sequence: ./tasks.yaml\nloop:\n  while: 'true'\n  max: 0\n";
    let report = report_document(
        "mixed-root-cap", "seq.md", &document(fields, "Invocation."), &[("tasks.yaml", workflow(MIXED))], 2,
    );
    assert_cap(&report, "seq.md", 7, false);
    let cap = errors(&report)[0];
    for decision in ["preview", "composition"] {
        assert!(report["diagnostics"].as_array().unwrap().iter().any(|row| {
            row["message"].as_str().is_some_and(|message| message.contains(&format!("not checked: {decision}")))
                && related_source_matches(row, &cap["location"])
        }), "{report:#}");
    }
}

macro_rules! referenced_caps {
    ($($name:ident: $kind:literal, $cap:literal, $valid:literal;)*) => {$(
        #[test]
        fn $name() {
            let owner = workflow(&format!("mode: true\n{PROMPT}loop:\n  while: 'true'\n  max: {}\n", $cap));
            let report = report(stringify!($name), $kind, &[("owner.yaml", owner)], 2);
            if $valid {
                assert_eq!(errors(&report).len(), 1, "{report:#}");
                assert!(errors(&report)[0]["message"].as_str().unwrap().contains("/mode"), "{report:#}");
            } else {
                assert_cap(&report, "owner.yaml", 8, true);
            }
        }
    )*};
}

referenced_caps! {
    whole_zero: "sequence: ./owner.yaml\n", "0", false;
    whole_array: "sequence: ./owner.yaml\n", "[]", false;
    whole_fraction: "sequence: ./owner.yaml\n", "1.5", false;
    whole_positive: "sequence: ./owner.yaml\n", "1", true;
    nested_zero: "sequence: [{name: nested, sequence: ./owner.yaml}]\n", "0", false;
    nested_array: "sequence: [{name: nested, sequence: ./owner.yaml}]\n", "[]", false;
    nested_fraction: "sequence: [{name: nested, sequence: ./owner.yaml}]\n", "1.5", false;
    nested_positive: "sequence: [{name: nested, sequence: ./owner.yaml}]\n", "1", true;
}

#[test]
fn repeated_referenced_owners_keep_one_cap_each() {
    let owner = workflow(&format!("mode: true\n{PROMPT}loop:\n  while: 'true'\n  max: 0\n"));
    let fields = "sequence:\n  - {name: one, sequence: ./owner.yaml}\n  - {name: two, sequence: ./owner.yaml}\n";
    let report = report("repeat-loop-owner", fields, &[("owner.yaml", owner)], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 4, "{report:#}");
    for name in ["one", "two"] {
        let occurrence: Vec<_> = rows.iter().copied().filter(|row| row["trail"][0]["label"] == name).collect();
        assert_eq!(occurrence.len(), 2, "{report:#}");
        assert!(occurrence.iter().any(|row| row["location"]["line"] == 8 && row["message"].as_str().unwrap().contains("`max`")), "{report:#}");
        assert!(occurrence.iter().any(|row| row["location"]["line"] == 4 && row["message"].as_str().unwrap().contains("/mode")), "{report:#}");
    }
}

fn inline_cap_fields(group: bool, cap: &str) -> (String, u64) {
    let (owner, key, indent, line) = if group { ("    group:\n", "tasks", "      ", 11) } else { ("", "sequence", "    ", 10) };
    (format!("mode: true\nsequence:\n  - name: nested\n{owner}{indent}{key}: [{{name: child, prompt: ./child.md}}]\n{indent}loop:\n{indent}  while: 'true'\n{indent}  max: {cap}\n"), line)
}

macro_rules! inline_caps {
    ($($name:ident: $group:literal, $cap:literal, $valid:literal;)*) => {$(
        #[test]
        fn $name() {
            let (fields, line) = inline_cap_fields($group, $cap);
            let report = report(stringify!($name), &fields, &[], 2);
            if $valid {
                assert_eq!(errors(&report).len(), 1, "{report:#}");
                assert!(errors(&report)[0]["message"].as_str().unwrap().contains("/mode"), "{report:#}");
            } else {
                assert_cap(&report, "seq.yaml", line, true);
            }
        }
    )*};
}

inline_caps! {
    inline_sequence_zero: false, "0", false;
    inline_sequence_negative: false, "-1", false;
    inline_sequence_fraction: false, "1.5", false;
    inline_sequence_empty: false, "''", false;
    inline_sequence_plain_string: false, "banana", false;
    inline_sequence_array: false, "[]", false;
    inline_sequence_null: false, "null", false;
    inline_sequence_numeric_string: false, "'1'", false;
    inline_sequence_positive: false, "1", true;
    inline_sequence_template: false, "'{{ 1 }}'", true;
    inline_group_zero: true, "0", false;
    inline_group_negative: true, "-1", false;
    inline_group_fraction: true, "1.5", false;
    inline_group_empty: true, "''", false;
    inline_group_plain_string: true, "banana", false;
    inline_group_array: true, "[]", false;
    inline_group_null: true, "null", false;
    inline_group_numeric_string: true, "'1'", false;
    inline_group_positive: true, "1", true;
    inline_group_template: true, "'{{ 1 }}'", true;
}

macro_rules! group_caps {
    ($($name:ident: $catalog:literal, $cap:literal;)*) => {$(
        #[test]
        fn $name() {
            let (reference, file, group, line) = if $catalog {
                ("selected@./catalog.yaml", "catalog.yaml", format!("kind: group-catalog\ngroups:\n  - name: selected\n    tasks: [{{name: child, prompt: ./child.md}}]\n    loop:\n      while: 'true'\n      max: {}\n", $cap), 7)
            } else {
                ("./group.yaml", "group.yaml", format!("kind: group\ntasks: [{{name: child, prompt: ./child.md}}]\nloop:\n  while: 'true'\n  max: {}\n", $cap), 5)
            };
            let fields = format!("mode: true\nsequence: [{{name: fan, group: {reference}}}]\n");
            assert_cap(&report(stringify!($name), &fields, &[(file, group)], 2), file, line, true);
        }
    )*};
}

group_caps! {
    external_group_zero: false, "0";
    external_group_array: false, "[]";
    external_group_fraction: false, "1.5";
    catalog_group_zero: true, "0";
    catalog_group_array: true, "[]";
    catalog_group_fraction: true, "1.5";
}

macro_rules! prompt_caps {
    ($($name:ident: $cap:literal, $exit:literal;)*) => {$(
        #[test]
        fn $name() {
            let child = format!("---\nloop:\n  while: 'true'\n  max: {}\n---\nPrompt.\n", $cap);
            let report = report(stringify!($name), PROMPT, &[("child.md", child)], $exit);
            let rows = errors(&report);
            if $exit == 2 {
                assert_eq!(rows.len(), 1, "{report:#}");
                assert_eq!(rows[0]["code"], SCHEMA, "{report:#}");
                assert_eq!(rows[0]["detail"]["property"], "/loop/max", "{report:#}");
            } else {
                assert!(rows.is_empty(), "{report:#}");
            }
        }
    )*};
}

prompt_caps! {
    prompt_zero: "0", 2;
    prompt_fraction: "1.5", 2;
    prompt_array: "[]", 2;
    prompt_non_template: "banana", 2;
    prompt_positive: "1", 0;
}

macro_rules! adjacent_loops {
    ($($name:ident: $raw:literal, $exit:literal, $count:literal, $authority:literal;)*) => {$(
        #[test]
        fn $name() {
            let report = report(stringify!($name), &format!("{PROMPT}loop: {}\n", $raw), &[], $exit);
            let rows = errors(&report);
            assert_eq!(rows.len(), $count, "{report:#}");
            if $count > 0 {
                assert!(rows.iter().any(|row| row["message"].as_str().unwrap().contains($authority)), "{report:#}");
            }
        }
    )*};
}

adjacent_loops! {
    wrong_guard: "{while: []}", 2, 1, "A loop condition is an expression written as a string";
    wrong_action: "{while: 'true', action: 5}", 2, 1, "action";
    empty_actions: "{while: 'true', actions: []}", 0, 0, "";
    valid_policy_misplaced: "{while: 'true', on_rate_limit: abort}", 2, 1, "on_rate_limit";
    invalid_policy_misplaced: "{while: 'true', on_rate_limit: banana}", 2, 2, "/loop/on_rate_limit";
}

#[test]
fn the_authored_stronger_cap_union_keeps_its_own_bound() {
    let fields = format!("$schema:\n  loop: loop(required)@./strong.yaml\n{PROMPT}loop:\n  while: 'true'\n  max: 0\n");
    let schema = "kind: schema\nname: authored-loop\ntypes:\n  loop:\n    while: string\n    max:\n      - 'number(integer; min(5))'\n      - 'string(no-coerce)'\n";
    let report = report("authored-cap-minimum", &fields, &[("strong.yaml", schema.into())], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 2, "{report:#}");
    assert!(rows.iter().any(|row| row["code"] == SCHEMA && row["message"].as_str().unwrap().contains("/loop/max")), "{report:#}");
    assert!(rows.iter().any(|row| row["message"].as_str().unwrap().contains("a loop runs at least one pass")), "{report:#}");
}

#[test]
fn the_authored_cap_union_keeps_its_distinct_string_constraint() {
    let fields = format!("$schema:\n  loop: loop(required)@./strong.yaml\n{PROMPT}loop:\n  while: 'true'\n  max: banana\n");
    let schema = "kind: schema\nname: authored-loop\ntypes:\n  loop:\n    while: string\n    max:\n      - 'number(integer; min(1))'\n      - 'string(pattern(^prefixed))'\n";
    let report = report("authored-cap-pattern", &fields, &[("strong.yaml", schema.into())], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 2, "{report:#}");
    assert!(rows.iter().any(|row| row["code"] == SCHEMA && row["message"].as_str().unwrap().contains("/loop/max")), "{report:#}");
    assert!(rows.iter().any(|row| row["message"].as_str().unwrap().contains("a whole number of at least 1")), "{report:#}");
}

#[test]
fn a_child_cap_only_is_reconciled_in_body_and_explicit_root_probes() {
    let (fields, _) = inline_cap_fields(false, "0");
    let fields = fields.replace("mode: true\n", "") + "  - {name: body}\n  - {name: explicit, prompt: ./child.md}\n";
    let root = document("sequence: ./tasks.yaml\n", "{{ seq.name == 'explicit' ? 1 / 0 : 'Invocation.' }}");
    let report = report_document("child-cap-only", "seq.md", &root, &[("tasks.yaml", workflow(&fields))], 2);
    let rows = errors(&report);
    assert_eq!(rows.len(), 2, "{report:#}");
    let cap = rows.iter().find(|row| row["location"]["line"] == 9).unwrap();
    assert_eq!(cap["detail"]["property"], "sequence[0].loop.max", "{report:#}");
    let probe = rows.iter().find(|row| row["code"] == "expression/arguments/invalid-value").unwrap();
    assert!(probe["related"][0]["note"].as_str().unwrap().contains("step `explicit`"), "{report:#}");
}
