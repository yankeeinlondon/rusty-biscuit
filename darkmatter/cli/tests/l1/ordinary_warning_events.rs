use crate::common::{CliProcessFixture, MockHttpResponse, mock_http_server};
use serde_json::Value;

fn compose_json(fixture: &CliProcessFixture, body: &str) -> Value {
    compose_json_with_args(fixture, body, &[])
}

fn compose_json_with_args(fixture: &CliProcessFixture, body: &str, args: &[&str]) -> Value {
    let doc = fixture.write_file("cwd/root.md", body);
    let output = fixture.command().args(["compose", "--output", "json"]).arg(doc).args(args).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}{}", String::from_utf8_lossy(&output.stderr), String::from_utf8_lossy(&output.stdout));
    assert!(output.stderr.is_empty());
    serde_json::from_slice(&output.stdout).unwrap()
}

fn warning(report: &Value, code: &str) -> Value {
    let warnings = report["diagnostics"].as_array().unwrap();
    assert_eq!(warnings.len(), 1, "{report}");
    let warning = &warnings[0];
    assert_eq!(warning["code"], code, "{report}");
    assert_eq!(warning["severity"], "warn");
    assert_ne!(warning["origin"], "internal");
    warning.clone()
}

#[test]
fn ctx_key_collision_remains_a_routine_warning() {
    let fixture = CliProcessFixture::named("ctx-key-collision");
    let report = compose_json_with_args(&fixture, "---\nctx:\n  today: author\n---\nToday is {{ ctx.today }}.\n", &["--disable", "baseline-schema"]);
    let diagnostics = report["diagnostics"].as_array().unwrap();
    assert_eq!(diagnostics.len(), 1, "{report}");
    let notice = &diagnostics[0];
    assert_eq!(notice["severity"], "warning");
    assert!(notice["message"].as_str().unwrap().contains("today"));
    assert!(notice.get("at").is_none());
    assert!(notice.get("type").is_none());
    assert!(!report["document"].as_str().unwrap().contains("Today is author"));
}

#[test]
fn scalar_ctx_replacement_remains_classified() {
    let fixture = CliProcessFixture::named("scalar-ctx-replacement");
    let report = compose_json_with_args(&fixture, "---\nctx: 5\n---\nBody\n", &[
        "--disable", "baseline-schema", "--deny", "all", "--allow", "ctx-override",
    ]);
    let event = warning(&report, "parameters/invalid-type");
    assert_eq!(event["detail"]["property"], "ctx");
    assert_eq!(event["detail"]["consequence"], "replaced");
    assert!(event["at"].is_string());
}

#[test]
fn unapproved_ping_keeps_its_null_result_and_remedy() {
    let fixture = CliProcessFixture::named("unapproved-ping-warning");
    let report = compose_json(&fixture, "Before[{{ ping(\"10.99.1.5\") }}]After\n");
    let event = warning(&report, "expression/not-allowed");
    assert_eq!(event["detail"]["reason"], "icmp_not_granted");
    assert_eq!(event["detail"]["name"], "ping");
    assert_eq!(event["detail"]["reference"], "10.99.1.5");
    assert_eq!(event["detail"]["consequence"], "null");
    let message = event["message"].as_str().unwrap();
    assert!(message.contains("--allow host="), "{event}");
    assert!(!message.contains("<inverse>"), "{event}");
    assert_eq!(report["document"].as_str().unwrap().trim(), "Before[]After");
}

#[test]
fn unapproved_ping_under_reports_the_called_function() {
    let fixture = CliProcessFixture::named("unapproved-ping-under-warning");
    let report = compose_json(&fixture, "Before[{{ ping_under(\"127.0.0.1\", 50) }}]After\n");
    let event = warning(&report, "expression/not-allowed");
    assert_eq!(event["detail"]["name"], "ping_under");
    assert_eq!(event["detail"]["permission"], "icmp");
    assert_eq!(event["detail"]["consequence"], "null");
    assert_eq!(report["document"].as_str().unwrap().trim(), "Before[]After");
}

#[test]
fn unknown_block_option_keeps_its_body() {
    let fixture = CliProcessFixture::named("unknown-block-option-warning");
    let report = compose_json(&fixture, "::block mystery=true\nKept.\n::end-block\n");
    let event = warning(&report, "directive/invalid-option");
    assert_eq!(event["detail"]["option"], "mystery");
    assert_eq!(event["detail"]["directive"], "block");
    assert_eq!(report["document"].as_str().unwrap().trim(), "Kept.");
}

#[test]
fn unknown_block_option_in_a_collection_is_reported_once() {
    let fixture = CliProcessFixture::named("collection-block-option-warning");
    let report = compose_json(
        &fixture,
        "---\n$schema:\n  items: string[]\nitems: [one, two]\n---\n::map items \"item => item\"\n::block mystery=true\n{{ item }}\n::end-block\n::end-map\n",
    );
    let event = warning(&report, "directive/invalid-option");
    assert_eq!(event["detail"]["option"], "mystery");
    assert_eq!(event["detail"]["directive"], "block");
    assert_eq!(report["document"].as_str().unwrap().split_whitespace().collect::<Vec<_>>(), ["one", "two"]);
}

#[test]
fn unknown_file_option_keeps_its_included_text() {
    let fixture = CliProcessFixture::named("unknown-file-option-warning");
    fixture.write_file("cwd/child.md", "Included.\n");
    let report = compose_json(&fixture, "::file ./child.md mystery=true\n");
    let event = warning(&report, "directive/invalid-option");
    assert_eq!(event["detail"]["option"], "mystery");
    assert_eq!(event["detail"]["directive"], "file");
    assert_eq!(report["document"].as_str().unwrap().trim(), "Included.");
}

#[test]
fn unknown_code_option_keeps_its_code_block() {
    let fixture = CliProcessFixture::named("unknown-code-option-warning");
    fixture.write_file("cwd/child.txt", "Included code.\n");
    let report = compose_json(&fixture, "::code ./child.txt mystery=true\n");
    let event = warning(&report, "directive/invalid-option");
    assert_eq!(event["detail"]["option"], "mystery");
    assert_eq!(event["detail"]["directive"], "code");
    assert!(report["document"].as_str().unwrap().contains("Included code."));
}

#[test]
fn unknown_url_option_keeps_its_fetched_document() {
    let fixture = CliProcessFixture::named("unknown-url-option-warning");
    let server = mock_http_server(vec![MockHttpResponse {
        status: 200,
        body: "Included remote.\n",
        cache_control: None,
    }]);
    let source = format!("::url {} mystery=true\n", server.url("/child.md"));
    let report = compose_json_with_args(&fixture, &source, &["--allow", "host=127.0.0.1"]);
    let event = warning(&report, "directive/invalid-option");
    assert_eq!(event["detail"]["option"], "mystery");
    assert_eq!(event["detail"]["directive"], "url");
    assert_eq!(report["document"].as_str().unwrap().trim(), "Included remote.");
    assert_eq!(server.request_count(), 1);
}

macro_rules! absent_targets {
    ($($name:ident: $directive:literal, $value:literal, $failure:literal),+ $(,)?) => {$(
        #[test]
        fn $name() {
            let fixture = CliProcessFixture::named(stringify!($name));
            let text = format!("---\n$schema:\n  target: string\ntarget: {}\n---\nBefore\n\n::{} {{{{ target }}}}\n\nAfter\n", $value, $directive);
            let report = compose_json(&fixture, &text);
            let event = warning(&report, "transclude/missing");
            assert_eq!(event["detail"]["reason"], "absent_target");
            assert_eq!(event["detail"]["directive"], $directive);
            assert_eq!(event["detail"]["name"], "target");
            assert_eq!(event["detail"]["failure"], $failure);
            assert!(event["message"].as_str().is_some_and(|message| message.contains("skipped")), "{event:#}");
            assert!(!report["document"].as_str().unwrap().contains("::"));
            assert_eq!(report["document"].as_str().unwrap().split_whitespace().collect::<Vec<_>>(), ["Before", "After"]);
        }
    )+};
}

absent_targets! {
    null_file_target: "file", "null", "null_target",
    null_code_target: "code", "null", "null_target",
    null_url_target: "url", "null", "null_target",
    empty_file_target: "file", "\"\"", "empty_target",
}

macro_rules! empty_listings {
    ($($name:ident: $source:literal, $reference:literal),+ $(,)?) => {$(
        #[test]
        fn $name() {
            let fixture = CliProcessFixture::named(stringify!($name));
            fixture.write_file("cwd/empty/not-a-document.bin", "no eligible file");
            let report = compose_json(&fixture, concat!("Before\n\n::file-links ", $source, "\n\nAfter\n"));
            let event = warning(&report, "transclude/missing");
            assert_eq!(event["detail"]["directive"], "file-links");
            assert_eq!(event["detail"]["reference"], $reference);
            assert_eq!(event["detail"]["reason"], "no_matches");
            assert!(event["message"].as_str().is_some_and(|message| message.contains("produced no links")), "{event:#}");
            assert_eq!(report["document"].as_str().unwrap().split_whitespace().collect::<Vec<_>>(), ["Before", "After"]);
        }
    )+};
}

empty_listings! {
    no_files_match_the_glob: "./none-*.md", "./none-*.md",
    no_eligible_files_in_the_directory: "--dir ./empty", "./empty",
}

#[test]
fn exact_deny_reaches_the_same_classified_warning_and_handler() {
    deny_reaches_the_classified_warning_and_handler("directive/invalid-option");
}

#[test]
fn deny_all_dispatches_the_specific_classification() {
    deny_reaches_the_classified_warning_and_handler("all");
}

fn deny_reaches_the_classified_warning_and_handler(selector: &str) {
    let fixture = CliProcessFixture::named("deny-unknown-option");
    fixture.write_file("cwd/child.md", "Included.\n");
    let doc = fixture.write_file(
        "cwd/root.md",
        "---\nfailed:\n  - when: \"err.code == 'directive/invalid-option'\"\n    then:\n      - info: 'handled {{ err.detail.option }}'\n---\n::file ./child.md mystery=true\n",
    );
    let output = fixture.command().args(["compose", "--deny", selector, "--output", "json"]).arg(doc).output().unwrap();
    assert_eq!(output.status.code(), Some(1), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty());
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(warning(&report, "directive/invalid-option")["detail"]["option"], "mystery");
    assert!(report["document"].is_null());
    assert!(report["lifecycle_output"].to_string().contains("handled mystery"), "{report}");
}
