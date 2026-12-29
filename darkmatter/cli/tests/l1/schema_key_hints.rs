//! The schema hint of a removed or misspelled key through `md`'s published
//! surfaces: `md schema validate` (human `hint:` row and JSON `hint`) and
//! `md compose` (the diagnostic's typed detail and its shipped message, which
//! states the hint). A problem without a proven hint keeps its existing record.

use crate::common;

use common::CliProcessFixture;
use serde_json::Value;

const DOCUMENT: &str = "---\n$schema:\n  name: string\n  setup: \"removed(use a preceding `side_effect:` task)\"\n  $constraints: { closed: true }\nnmae: x\nsetup: true\n---\nBody\n";
/// The advice's placed site in [`ADVICE`]: its link, then the marked key
/// between the frontmatter lines around it.
const ADVICE_SITE: &str =
    "┃ doc.md\n┃\n┃     \"<string>\": unknown\n┃     $advise-unknown-keys: [agent]\n┃ ▶ promt: x\n┃   ^^^^^^^^\n┃   agent: y\n┃   colour: blue\n";
const ADVICE: &str = "---\n$schema:\n  prompt: string\n  \"<string>\": unknown\n  $advise-unknown-keys: [agent]\npromt: x\nagent: y\ncolour: blue\n---\nBody\n";

#[test]
fn schema_validate_json_carries_each_problems_hint() {
    let fixture = CliProcessFixture::named("schema_key_hints_json");
    let document = fixture.write_file("cwd/doc.md", DOCUMENT);
    let output = fixture
        .command()
        .args(["schema", "validate", "--disable", "baseline-schema", "--output", "json"])
        .arg(&document)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!("{error}: {}", String::from_utf8_lossy(&output.stdout))
    });
    let problems = report["files"][0]["problems"].as_array().unwrap_or_else(|| panic!("{report:#}"));
    let hints: Vec<(&str, &str)> = problems
        .iter()
        .map(|problem| (problem["message"].as_str().unwrap(), problem["hint"].as_str().unwrap_or("<none>")))
        .collect();
    assert!(hints.contains(&("key `setup` has been removed", "use a preceding `side_effect:` task")), "{hints:#?}");
    assert!(hints.iter().any(|(message, hint)| message.contains("nmae") && *hint == "did you mean `name`?"), "{hints:#?}");
}

#[test]
fn schema_validate_human_output_shows_the_hint_row() {
    let fixture = CliProcessFixture::named("schema_key_hints_human");
    let document = fixture.write_file("cwd/doc.md", DOCUMENT);
    let output = fixture
        .command()
        .args(["schema", "validate", "--disable", "baseline-schema"])
        .arg(&document)
        .output()
        .unwrap();
    assert!(!output.status.success());
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(text.contains("key `setup` has been removed"), "{text}");
    assert!(text.contains("hint: use a preceding `side_effect:` task"), "{text}");
    assert!(text.contains("hint: did you mean `name`?"), "{text}");
}

/// A removed key through the real `md compose`, as a plain 80-column
/// terminal and as `--output json`: the shipped template's title and prose,
/// its typed detail, and the authored line where the template places it.
#[test]
fn compose_reports_a_removed_key_from_its_shipped_template_in_plain_and_json() {
    const REMEDY: &str = "`/setup` has been removed from this schema. Remove it from the document.";
    const REPLACEMENT: &str = "use a preceding `side_effect:` task";
    let fixture = CliProcessFixture::named("schema_key_hints_compose");
    let document = fixture.write_file("cwd/doc.md", DOCUMENT);
    let output = fixture
        .command()
        .args(["compose", "--disable", "baseline-schema", "--output", "json"])
        .arg(&document)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!("{error}: {}", String::from_utf8_lossy(&output.stdout))
    });
    let diagnostics = report["diagnostics"].as_array().unwrap_or_else(|| panic!("{report:#}"));
    let removed = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["code"] == "parameters/removed")
        .unwrap_or_else(|| panic!("{diagnostics:#?}"));
    assert_eq!(removed["title"], "Removed Parameter: /setup", "{removed:#}");
    assert_eq!(removed["severity"], "error", "{removed:#}");
    assert_eq!((&removed["location"]["line"], &removed["location"]["column"]), (&serde_json::json!(7), &serde_json::json!(1)), "{removed:#}");
    let mut detail = removed["detail"].as_object().unwrap_or_else(|| panic!("{removed:#}")).clone();
    let problems = detail.remove("validation_problems").unwrap_or_else(|| panic!("{removed:#}"));
    assert_eq!(
        Value::Object(detail),
        serde_json::json!({"reason": "removed_key", "property": "/setup", "via": "frontmatter", "schema_path": "/properties/setup",
            "replacement": REPLACEMENT, "certain": true}),
        "{removed:#}"
    );
    let problems: Vec<_> = problems.as_array().unwrap().iter()
        .map(|problem| (problem["code"].as_str().unwrap(), problem["property"].as_str().unwrap(), problem["location"]["line"].as_u64().unwrap()))
        .collect();
    assert_eq!(problems, [("parameters/removed", "/setup", 7), ("parameters/unknown", "/nmae", 6)], "{removed:#}");
    // A JSON message is Markdown, so a backtick inside a quoted value is escaped.
    let message = removed["message"].as_str().unwrap_or_else(|| panic!("{removed:#}"));
    assert!(message.starts_with(&format!("{REMEDY}\n\nThe schema says to use instead: {}\n\n", REPLACEMENT.replace('`', "\\`"))), "{message}");
    for absent in ["setup: true", "::code", "▶", "could not be prepared"] {
        assert!(!message.contains(absent), "{absent:?} in {message}");
    }
    let unknown = diagnostics
        .iter()
        .find(|diagnostic| diagnostic["code"] == "parameters/unknown")
        .unwrap_or_else(|| panic!("{diagnostics:#?}"));
    assert_eq!(unknown["detail"]["suggestions"], serde_json::json!(["name"]));
    for record in [removed, unknown] {
        for retired in ["hint", "notes", "explanation", "reference_details"] {
            assert!(record["detail"].get(retired).is_none() && record.get(retired).is_none(), "{retired}: {record:#}");
        }
    }

    let plain = fixture.command_builder().plain_terminal(80, 40).build()
        .args(["compose", "--disable", "baseline-schema"]).arg(&document).output().unwrap();
    let stderr = String::from_utf8_lossy(&plain.stderr).replace("\r\n", "\n");
    assert_eq!(plain.status.code(), Some(1), "{stderr}");
    assert!(plain.stdout.is_empty(), "{plain:?}");
    assert!(!stderr.contains('\x1b'), "{stderr:?}");
    assert_eq!(stderr.matches("■ Error: Removed Parameter: /setup (parameters/removed)\n").count(), 1, "{stderr}");
    assert_eq!(stderr.matches(&format!("┃ {REMEDY}\n")).count(), 1, "{stderr}");
    assert_eq!(stderr.matches(&format!("┃ The schema says to use instead: {REPLACEMENT}\n")).count(), 1, "{stderr}");
    assert_eq!(stderr.matches("┃ doc.md\n").count(), stderr.matches("■ ").count(), "{stderr}");
    assert_eq!(stderr.matches("┃ ▶ setup: true\n").count(), 1, "{stderr}");
    let (location, line) = (stderr.find("┃ doc.md\n").unwrap(), stderr.find("┃ ▶ setup: true\n").unwrap());
    assert!(stderr.find(REMEDY).unwrap() < location && location < line, "{stderr}");
    assert!(!stderr.contains('│'), "no line-number gutter: {stderr}");
    assert!(!stderr.contains("could not be prepared") && !stderr.contains("::code"), "{stderr}");
}

#[test]
fn compose_reports_near_miss_advice_as_a_warning_and_still_succeeds() {
    let fixture = CliProcessFixture::named("schema_key_hints_advice");
    let document = fixture.write_file("cwd/doc.md", ADVICE);
    let output = fixture
        .command()
        .args(["compose", "--disable", "baseline-schema", "--output", "json"])
        .arg(&document)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let report: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
        panic!("{error}: {}", String::from_utf8_lossy(&output.stdout))
    });
    let diagnostics = report["diagnostics"].as_array().unwrap_or_else(|| panic!("{report:#}"));
    let advised: Vec<&Value> =
        diagnostics.iter().filter(|diagnostic| diagnostic["code"] == "parameters/unknown").collect();
    let [advice] = advised.as_slice() else { panic!("one advice for `promt` only: {diagnostics:#?}") };
    assert_eq!(advice["severity"], "warn");
    assert_eq!(advice["detail"]["suggestions"], serde_json::json!(["prompt"]));
    assert_eq!(advice["detail"]["reason"], "near_miss_key");
    assert_eq!((&advice["location"]["line"], &advice["location"]["column"]), (&serde_json::json!(6), &serde_json::json!(1)), "{advice:#}");
    // The authored line is placed by the terminal entry alone.
    let message = advice["message"].as_str().unwrap_or_else(|| panic!("{advice:#}"));
    for absent in ["promt: x", "agent: y", "::code", "▶"] {
        assert!(!message.contains(absent), "{absent:?} in {message}");
    }
}

#[test]
fn compose_near_miss_advice_shows_the_authored_key_and_edit_once() {
    let fixture = CliProcessFixture::named("schema_key_hints_advice_human");
    let document = fixture.write_file("cwd/doc.md", ADVICE);
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args(["compose", "--disable", "baseline-schema"]).arg(&document).output().unwrap();

    assert!(output.status.success(), "{output:?}");
    assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "Body");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.matches("`/promt` is not a declared key").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("┃ doc.md\n").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("┃ Did you mean:\n┃\n┃ - `prompt`\n").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("`prompt`").count(), 1, "{stderr}");
    assert_eq!(stderr.replace("\r\n", "\n").matches(ADVICE_SITE).count(), 1, "{stderr}");
}

#[test]
fn denied_near_miss_advice_shows_the_authored_key_and_edit_once() {
    let fixture = CliProcessFixture::named("schema_key_hints_advice_denied");
    let document = fixture.write_file("cwd/doc.md", ADVICE);
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args(["compose", "--disable", "baseline-schema", "--deny", "parameters/unknown"])
        .arg(&document).output().unwrap();

    let stderr = common::unwrapped(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty(), "{output:?}");
    assert_eq!(stderr.matches("`/promt` is not a declared key").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("(parameters/unknown)").count(), 1, "{stderr}");
    assert_eq!(common::shown_sites(&String::from_utf8_lossy(&output.stderr), "doc.md", ADVICE), [(6, 1)], "{stderr}");
    assert_eq!(stderr.matches("Did you mean:- `prompt`").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("`prompt`").count(), 1, "{stderr}");
    let framed = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");
    assert_eq!(framed.matches(ADVICE_SITE).count(), 1, "the blocking warning keeps its authored key: {framed}");
}

/// The same key supplied by a setter was never written in the document: the
/// advice names the setter and the file, and shows no line of it.
#[test]
fn near_miss_advice_on_a_setter_value_shows_no_authored_line() {
    let fixture = CliProcessFixture::named("schema_key_hints_advice_setter");
    let document = fixture.write_file("cwd/doc.md", &ADVICE.replace("promt: x\n", ""));
    let output = fixture.command_builder().plain_terminal(80, 40).build()
        .args(["compose", "--disable", "baseline-schema", "--set", r#"{"promt":"x"}"#]).arg(&document).output().unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");
    assert!(output.status.success(), "{stderr}");
    assert_eq!(stderr.matches("`/promt` is not a declared key").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("┃ The value comes from a setter.\n").count(), 1, "{stderr}");
    assert_eq!(stderr.lines().filter(|line| line.trim_end() == "┃ doc.md").count(), 1, "a file-only link: {stderr}");
    for absent in ["doc.md:", "▶", "agent: y", "colour: blue"] {
        assert!(!stderr.contains(absent), "{absent:?} in {stderr}");
    }
}

/// Unknown and removed keys below a declared object keep their own marked
/// line and its neighbors.
#[test]
fn nested_unknown_and_removed_keys_mark_their_own_lines() {
    const NESTED: &str = "---\n$schema:\n  meta:\n    name: string\n    old: \"removed(use name)\"\n    $constraints: { closed: true }\nmeta:\n  nmae: x\n  old: 1\ntail: y\n---\nBody\n";
    let fixture = CliProcessFixture::named("schema_key_hints_nested_sites");
    let document = fixture.write_file("cwd/doc.md", NESTED);
    let output = fixture.command_builder().plain_terminal(80, 60).build()
        .args(["compose", "--disable", "baseline-schema"]).arg(&document).output().unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr).replace("\r\n", "\n");
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_eq!(stderr.matches("┃ doc.md\n┃\n┃       $constraints: { closed: true }\n┃   meta:\n┃ ▶   nmae: x\n┃     ^^^^^^^\n┃     old: 1\n┃   tail: y\n").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("┃ doc.md\n┃\n┃   meta:\n┃     nmae: x\n┃ ▶   old: 1\n┃     ^^^^^^\n┃   tail: y\n┃   ---\n").count(), 1, "{stderr}");
    // Each record names the key itself with the schema's advice, never `meta`.
    for kept in [
        "■ Error: Removed Parameter: /meta/old (parameters/removed)\n", "┃ `/meta/old` has been removed from this schema.",
        "┃ The schema says to use instead: use name\n", "/meta/nmae", "┃ - `name`\n",
    ] {
        assert!(stderr.contains(kept), "{kept:?} in {stderr}");
    }
    assert!(!stderr.contains("`/meta` has been removed") && !stderr.contains("`/meta` is not a key"), "{stderr}");
}
