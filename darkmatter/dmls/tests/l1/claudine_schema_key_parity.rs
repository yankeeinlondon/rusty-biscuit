//! DMLS's half of the schema-key parity fixture
//! (`claudine/lib/tests/fixtures/schema_keys/`): Claudine's registered host
//! publishes each finding `expected.json` lists, the one Claudine's embedded
//! bundle reports at run time (`claudine/lib/tests/l1/schema_key_parity.rs`):
//! the same code, severity, message, hint, and instance path, with a range
//! starting at the same authored key under UTF-8 and UTF-16 position
//! encodings, for LF and CRLF line endings.

use crate::claudine_schema_discovery::{Fixture, open, uri_of};
use crate::common;

use common::{LspFixture, LspWorkspace};
use serde_json::{Value, json};

const DOCUMENT: &str = include_str!("../../../../claudine/lib/tests/fixtures/schema_keys/sequence.md");
const EXPECTED: &str = include_str!("../../../../claudine/lib/tests/fixtures/schema_keys/expected.json");

/// The schema diagnostics DMLS publishes for `text`, negotiating `encoding`.
fn published(text: &str, encoding: &str) -> Vec<Value> {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    let mut session = LspFixture::start_with_snapshot(&workspace, fixture.snapshot());
    session.initialize(json!({
        "processId": null,
        "capabilities": { "general": { "positionEncodings": [encoding] }, "textDocument": {} },
        "workspaceFolders": [ { "uri": url::Url::from_directory_path(fixture.repo()).unwrap().as_str(), "name": "repo" } ]
    }));
    let uri = uri_of(&fixture.document("sequence.md", text));
    open(&session, &uri, text);
    let diagnostics = session.wait_for_diagnostics(&uri);
    session.shutdown();
    diagnostics
        .into_iter()
        .filter(|diagnostic| diagnostic["code"].as_str().is_some_and(|code| code.starts_with("dm.schema.")))
        .collect()
}

/// `expected`'s one-based line and UTF-8 byte column as an LSP start
/// position in `encoding`.
fn start(expected: &Value, encoding: &str) -> Value {
    let line = expected["line"].as_u64().unwrap() as usize - 1;
    let byte = expected["column"].as_u64().unwrap() as usize - 1;
    let text = DOCUMENT.lines().nth(line).unwrap();
    let character = match encoding {
        "utf-16" => text[..byte].encode_utf16().count(),
        _ => byte,
    };
    json!({ "line": line, "character": character })
}

fn assert_parity(encoding: &str, line_ending: &str) {
    let expected: Vec<Value> = serde_json::from_str(EXPECTED).unwrap();
    let text = DOCUMENT.replace('\n', line_ending);
    let published = published(&text, encoding);
    assert_eq!(published.len(), expected.len(), "{encoding} {line_ending:?}: {published:#?}");
    for finding in &expected {
        let diagnostic = published
            .iter()
            .find(|diagnostic| {
                diagnostic["code"] == finding["code"]
                    && diagnostic["data"]["hint"] == finding["hint"]
                    && diagnostic["data"]["instance_path"] == finding["instance_path"]
            })
            .unwrap_or_else(|| panic!("{encoding} {line_ending:?}: {finding:#} in {published:#?}"));
        // The editor keeps its own grade for an unknown frontmatter key (a
        // warning outside strict mode); every other finding has the runtime's.
        let severity = if finding["severity"] == "warning" || finding["code"] == "dm.schema.unknown_key" { 2 } else { 1 };
        assert_eq!(diagnostic["severity"], severity, "{diagnostic:#}");
        let message = format!("{}; {}", finding["message"].as_str().unwrap(), finding["hint"].as_str().unwrap());
        assert_eq!(diagnostic["message"], message.as_str(), "{diagnostic:#}");
        assert_eq!(diagnostic["range"]["start"], start(finding, encoding), "{encoding} {line_ending:?}: {diagnostic:#}");
    }
}

#[test]
fn utf8_lf_publishes_the_runtime_findings() {
    assert_parity("utf-8", "\n");
}

#[test]
fn utf8_crlf_publishes_the_runtime_findings() {
    assert_parity("utf-8", "\r\n");
}

#[test]
fn utf16_lf_publishes_the_runtime_findings() {
    assert_parity("utf-16", "\n");
}

#[test]
fn utf16_crlf_publishes_the_runtime_findings() {
    assert_parity("utf-16", "\r\n");
}

fn assert_referenced_role_parity(
    yaml: &str,
    expected: &[(&str, u64, u64, &str)],
) {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    let mut session = LspFixture::start_with_snapshot(&workspace, fixture.snapshot());
    session.initialize(crate::claudine_schema_discovery::initialize_params(&fixture.repo()));
    let markdown = format!("---\n{yaml}---\nDocumentation.\n");
    for (file, text, extra_line) in [("role.md", markdown.as_str(), 1), ("role.yaml", yaml, 0)] {
        let uri = uri_of(&fixture.document(file, text));
        if extra_line == 1 {
            open(&session, &uri, text);
        } else {
            crate::yaml_document_session::open(&session, &uri, text);
        }
        let diagnostics = session.wait_for_diagnostics(&uri);
        let schema: Vec<_> = diagnostics.iter()
            .filter(|row| row["code"].as_str().is_some_and(|code| code.starts_with("dm.schema.")))
            .collect();
        assert_eq!(schema.len(), expected.len(), "{file}: {schema:#?}");
        for &(code, line, column, message) in expected {
            assert!(schema.iter().any(|row| {
                row["code"] == code && row["message"].as_str().is_some_and(|found| found.contains(message))
                    && row["range"]["start"] == json!({"line": line + extra_line, "character": column})
            }), "{file}: {code} at {line}:{column} with {message:?} in {schema:#?}");
        }
    }
    session.shutdown();
}

#[test]
fn referenced_markdown_task_and_yaml_use_the_same_closed_role() {
    assert_referenced_role_parity(
        "kind: task\nname: leg\nprompt: ./x.md\nwhem: 'true'\nwth: {}\n",
        &[("dm.schema.unknown_key", 3, 0, "'whem', 'wth'")],
    );
}

#[test]
fn a_task_containers_schema_does_not_declare_task_file_keys() {
    assert_referenced_role_parity(
        "kind: task\nname: child\n$schema:\n  wth: object\nsequence: [{name: ask, prompt: ./x.md}]\nwth: {}\n",
        &[("dm.schema.unknown_key", 5, 0, "wth")],
    );
}

#[test]
fn a_group_schema_cannot_declare_closed_group_keys() {
    assert_referenced_role_parity(
        "kind: group\nmax_paralel: 2\n$schema: {max_paralel: number}\ntasks: [{name: leg, prompt: ./x.md}]\n",
        &[("dm.schema.unknown_key", 1, 0, "'max_paralel', '$schema'")],
    );
}

#[test]
fn a_catalog_root_keeps_its_open_data() {
    assert_referenced_role_parity(
        "kind: group-catalog\nowner: docs\n$schema: {owner: number}\ngroups: [{name: picked, tasks: [{name: leg, prompt: ./x.md}]}]\n",
        &[],
    );
}

#[test]
fn referenced_markdown_group_and_yaml_publish_group_and_leg_keys() {
    assert_referenced_role_parity(
        "kind: group\nmax_paralel: 2\ntasks:\n  - name: leg\n    prompt: ./x.md\n    whem: 'true'\n    wth: {}\n",
        &[
            ("dm.schema.unknown_key", 1, 0, "max_paralel"),
            ("dm.schema.unknown_key", 5, 4, "'whem', 'wth'"),
        ],
    );
}

#[test]
fn referenced_markdown_catalog_and_yaml_publish_keys_from_each_entry() {
    assert_referenced_role_parity(
        "kind: group-catalog\ngroups:\n  - name: unused\n    execution: null\n    tasks: [{name: other, prompt: ./x.md}]\n  - name: picked\n    max_paralel: 2\n    tasks: [{name: leg, prompt: ./x.md, whem: 'true', wth: {}}]\n",
        &[
            ("dm.schema.removed_key", 3, 4, "execution"),
            ("dm.schema.unknown_key", 6, 4, "max_paralel"),
            ("dm.schema.unknown_key", 7, 40, "'whem', 'wth'"),
        ],
    );
}
