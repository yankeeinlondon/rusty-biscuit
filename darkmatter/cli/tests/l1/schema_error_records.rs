//! `md schema validate` judges an error record in frontmatter by the
//! contract its code selects.

use crate::common;

use common::CliProcessFixture;

const CONTROL: &str = "\
---
$schema:
    event: user_event(required)@darkmatter:user-event
event:
    code: shell/failed
    type: shell
    subtype: failed
    severity: error
    app: md
    at: '2026-12-05T00:00:00Z'
    title: Command failed
    message: Command exited.
    origin: environment
    disposition: correctable
    trail: []
    related: []
    detail:
        reason: execution_failed
        exit_code: 1
---
Body
";

#[test]
fn schema_validate_rejects_a_record_that_breaks_its_codes_contract() {
    let fixture = CliProcessFixture::named("schema_validate_rejects_a_record_that_breaks_its_codes_contract");
    let cells = [
        ("control", "", "", None),
        ("subtype", "subtype: failed", "subtype: not-allowed", Some("/event/subtype")),
        ("fraction", "exit_code: 1\n", "exit_code: 1.5\n", Some("/event/detail/exit_code")),
    ];
    for (name, from, to, problem) in cells {
        let text = if from.is_empty() { CONTROL.to_string() } else { CONTROL.replacen(from, to, 1) };
        assert_eq!(text == CONTROL, problem.is_none(), "{name}: the cell edits the control");
        let document = fixture.write_file(format!("cwd/{name}.md"), &text);
        let output = fixture.command().args(["schema", "validate", "--output", "json"]).arg(&document).output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let report: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{name}: {error}: {stdout}"));
        assert_eq!(output.status.code(), Some(i32::from(problem.is_some())), "{name}: {report:#}");
        if let Some(path) = problem {
            let problems = report.to_string();
            assert!(problems.contains(path), "{name}: {report:#}");
            let line = 1 + text[..text.find(to).unwrap()].matches('\n').count();
            assert!(problems.contains(&format!("\"line\":{line}")), "{name}: line {line}: {report:#}");
        }
        assert_eq!(std::fs::read_to_string(&document).unwrap(), text, "{name}: validation changes nothing");
    }
}
