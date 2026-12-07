//! The `md compose` half of the one-error-renderer acceptance corpus: the
//! nine document mistakes frozen under `lib/tests/fixtures/error_renderer_corpus`, each composed in
//! its own fixture as `doc.md`, once for the terminal (plain, stderr pinned
//! to 80 columns) and once with `--output json`. Additional checks cover
//! input failures before the command can compose or render the document.
//!
//! The human route's stderr is compared with a snapshot under
//! `tests/fixtures/error_renderer/`, named `md-compose-<case>.stderr.txt`.
//! The JSON route checks the envelope's machine fields and then that every
//! record appears, in record order, as one entry of the terminal report of
//! the same fixture (code, title, severity, message, location, advice; wrapping
//! aside). Set `BLESS_ERROR_RENDERER_CORPUS=1` to rewrite the snapshots after
//! a reviewed change.
//!
//! Each test spells its corpus input and snapshot with `include_str!` so the
//! CI test-input index schedules exactly that test when the file changes.

use crate::common;

use common::CliProcessFixture;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Output;

const BLESS: &str = "BLESS_ERROR_RENDERER_CORPUS";

/// One finding as its JSON record states it. `message` names the fixture
/// workspace `[ROOT]`, with `/` separators.
struct Record {
    code: &'static str,
    severity: &'static str,
    message: &'static str,
    line: u64,
    column: Option<u64>,
    hint: Option<&'static str>,
}

/// A corpus case's fixture: `input` written as `cwd/doc.md`.
fn fixture_with(prefix: &str, input: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(prefix);
    // A Windows checkout may carry CRLF; the recorded columns count LF.
    fixture.write_file("cwd/doc.md", &input.replace("\r\n", "\n"));
    fixture
}

/// `md compose doc.md` on a plain terminal, stderr a pipe whose width is
/// `stderr_columns` (unlimited when `None`).
fn compose_human(fixture: &CliProcessFixture, stderr_columns: Option<&str>) -> Output {
    let builder = fixture.command_builder().plain_terminal(80, 40);
    let builder = match stderr_columns {
        Some(columns) => builder.rendering_input("MD_TEST_STDERR_COLUMNS", columns),
        None => builder.rendering_input_removed("MD_TEST_STDERR_COLUMNS"),
    };
    builder.build().args(["compose", "doc.md"]).output().expect("md runs")
}

fn compose_json(fixture: &CliProcessFixture) -> Output {
    fixture
        .command_builder()
        .plain_terminal(80, 40)
        .rendering_input("MD_TEST_STDERR_COLUMNS", "80")
        .build()
        .args(["compose", "doc.md", "--output", "json"])
        .output()
        .expect("md runs")
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).expect("UTF-8 output").replace("\r\n", "\n")
}

#[track_caller]
fn assert_plain(output: &Output) {
    assert!(!output.stdout.contains(&0x1b), "ESC on stdout: {:?}", text_of(&output.stdout));
    assert!(!output.stderr.contains(&0x1b), "ESC on stderr: {:?}", text_of(&output.stderr));
}

// ── Normalization ──────────────────────────────────────────────────────────

/// Every spelling of `path` a report may print: as given and canonical.
fn spellings(path: &Path) -> Vec<PathBuf> {
    let mut all = vec![path.to_path_buf()];
    if let Ok(canonical) = biscuit_file::canonicalize_simplified(path)
        && canonical != path
    {
        all.push(canonical);
    }
    all
}

/// The `(needle, placeholder)` pairs, most specific first: the document, the
/// launch directory, the home, then the workspace root.
fn aliases(fixture: &CliProcessFixture) -> Vec<(String, &'static str)> {
    let root = fixture.workspace_path();
    let mut pairs = Vec::new();
    for (path, placeholder) in [
        (root.join("cwd").join("doc.md"), "[ROOT]/cwd/doc.md"),
        (root.join("cwd"), "[ROOT]/cwd"),
        (fixture.home().to_path_buf(), "[HOME]"),
        (root.to_path_buf(), "[ROOT]"),
    ] {
        for spelling in spellings(&path) {
            let spelling = spelling.display().to_string();
            let escaped = biscuit_terminal::components::prose::Prose::escape_text(&spelling);
            if escaped != spelling {
                pairs.push((escaped, placeholder));
            }
            pairs.push((spelling, placeholder));
        }
    }
    pairs
}

fn is_separator(c: char) -> bool {
    c == '/' || c == '\\'
}

/// The length of the line wrap at `at` (a newline, the gutter's indentation,
/// the bar, and the one space after it), or zero.
fn wrap_at(text: &str, at: usize) -> usize {
    let rest = &text[at..];
    let Some(after_newline) = rest.strip_prefix('\n') else { return 0 };
    let Some(after_bar) = after_newline.trim_start_matches(' ').strip_prefix('┃') else { return 0 };
    let after_space = after_bar.strip_prefix(' ').unwrap_or(after_bar);
    rest.len() - after_space.len()
}

/// Where `needle` ends when it is spelled at `start`, a line wrap allowed
/// between any two of its characters, followed by the `:line` suffix it
/// carries (also unwrapped) and that suffix.
fn match_wrapped(text: &str, start: usize, needle: &str) -> Option<(usize, String)> {
    let mut at = start;
    for (index, expected) in needle.chars().enumerate() {
        if index > 0 {
            at += wrap_at(text, at);
        }
        let actual = text[at..].chars().next()?;
        let same = actual.eq_ignore_ascii_case(&expected) || (is_separator(actual) && is_separator(expected));
        if !same {
            return None;
        }
        at += actual.len_utf8();
    }
    let mut suffix = String::new();
    loop {
        let next = at + wrap_at(text, at);
        match text[next..].chars().next() {
            Some(c) if c == ':' || c.is_ascii_digit() => {
                suffix.push(c);
                at = next + 1;
            }
            _ => break,
        }
    }
    Some((at, suffix))
}

/// `text` with each alias replaced, wherever the renderer wrapped it.
fn replace_aliases(text: &str, aliases: &[(String, &'static str)]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    'scan: while at < text.len() {
        for (needle, placeholder) in aliases {
            if let Some((end, suffix)) = match_wrapped(text, at, needle) {
                out.push_str(placeholder);
                out.push_str(&suffix);
                at = end;
                continue 'scan;
            }
        }
        let c = text[at..].chars().next().expect("a char boundary");
        out.push(c);
        at += c.len_utf8();
    }
    out
}

/// The gutter of an entry body line (`┃ ` after any indentation) and the
/// text after it, or `None` for a header, a blank gutter row, or an excerpt.
fn gutter_text(line: &str) -> Option<(&str, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = line[indent..].strip_prefix("┃ ")?;
    let first = rest.split_whitespace().next()?;
    let is_excerpt = rest.trim_start().starts_with('│') || (first.bytes().all(|b| b.is_ascii_digit()) && rest.contains(" │"));
    if is_excerpt || rest.trim().is_empty() {
        return None;
    }
    Some((&line[..line.len() - rest.len()], rest))
}

/// `text` with each wrapped paragraph that names a temporary path joined into
/// one line. Where such a paragraph breaks depends on the temporary
/// directory's length on the host, so its wrapping is not part of the
/// snapshot; every other paragraph keeps its 80-column wrapping.
fn join_aliased_paragraphs(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out: Vec<String> = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        let Some((gutter, _)) = gutter_text(lines[index]) else {
            out.push(lines[index].to_string());
            index += 1;
            continue;
        };
        let mut end = index + 1;
        while end < lines.len() && gutter_text(lines[end]).is_some_and(|(next, _)| next == gutter) {
            end += 1;
        }
        let paragraph = &lines[index..end];
        if paragraph.iter().any(|line| line.contains("[ROOT]") || line.contains("[HOME]")) {
            let words: Vec<&str> = paragraph.iter().filter_map(|line| gutter_text(line)).map(|(_, text)| text).collect();
            out.push(format!("{gutter}{}", words.join(" ")));
        } else {
            out.extend(paragraph.iter().map(|line| line.to_string()));
        }
        index = end;
    }
    out.join("\n")
}

/// `stderr` as a snapshot holds it: LF line endings, the fixture's temporary
/// paths written as placeholders with `/` separators.
fn normalize(stderr: &str, fixture: &CliProcessFixture) -> String {
    let replaced = replace_aliases(&stderr.replace("\r\n", "\n"), &aliases(fixture));
    join_aliased_paragraphs(&replaced)
}

/// A JSON string field with the fixture's temporary paths as placeholders.
fn normalize_field(text: &str, fixture: &CliProcessFixture) -> String {
    replace_aliases(text, &aliases(fixture))
}

/// The snapshots rely on this: a temporary path is found wherever a longer
/// host temp directory makes the renderer break it (mid-path, Windows
/// separators included), and only its paragraph is joined.
#[test]
fn normalization_finds_a_wrapped_temporary_path_and_joins_only_its_paragraph() {
    let aliases = vec![("C:\\Temp\\erc-123\\cwd\\doc.md".to_string(), "[ROOT]/cwd/doc.md")];
    let wrapped = "■ Warning (dm.x)\n┃ `nmae` at C:\\Temp\\er\n┃ c-123\\cwd\\doc.md:\n┃ 5 is undeclared\n┃\n┃ hint: keep this\n┃ wrap\n";
    let normalized = join_aliased_paragraphs(&replace_aliases(wrapped, &aliases));
    assert_eq!(normalized, "■ Warning (dm.x)\n┃ `nmae` at [ROOT]/cwd/doc.md:5 is undeclared\n┃\n┃ hint: keep this\n┃ wrap\n");
}

#[track_caller]
fn assert_snapshot(actual: &str, expected: &str, file: &str) {
    if std::env::var_os(BLESS).is_some() {
        let path = biscuit_test_harness::manifest_dir!().join("tests/fixtures/error_renderer").join(file);
        std::fs::write(path, actual).expect("the snapshot is writable");
        return;
    }
    assert_eq!(actual, expected.replace("\r\n", "\n"), "snapshot {file} changed (set {BLESS}=1 to rewrite it after review)");
}

// ── Assertions ─────────────────────────────────────────────────────────────

/// The human route: the exit status, the composed document (or nothing) on
/// stdout, no escape bytes, and stderr equal to its snapshot.
#[track_caller]
fn assert_human(prefix: &str, input: &str, status: i32, stdout: &str, snapshot: &str, file: &str) {
    let fixture = fixture_with(prefix, input);
    let output = compose_human(&fixture, Some("80"));
    let stderr = text_of(&output.stderr);
    assert_eq!(output.status.code(), Some(status), "{stderr}");
    assert_eq!(text_of(&output.stdout), stdout, "{stderr}");
    assert_plain(&output);
    assert_snapshot(&normalize(&stderr, &fixture), snapshot, file);
}

/// Exactly one JSON value on stdout.
fn one_value(stdout: &str) -> Value {
    let mut stream = serde_json::Deserializer::from_str(stdout).into_iter::<Value>();
    let value = stream.next().expect("a value").unwrap_or_else(|error| panic!("{error}: {stdout}"));
    assert!(stream.next().is_none(), "one value only: {stdout}");
    value
}

/// An input failure reaches stderr once and keeps the published diagnostic
/// in a data output. The input has no proven line or column.
#[track_caller]
fn assert_input_failure(
    fixture: &CliProcessFixture,
    args: &[&str],
    input: &[u8],
    code: &str,
    message: &str,
    source: Value,
) -> String {
    let run = |output_args: &[&str]| {
        fixture.command_builder().plain_terminal(80, 40).build()
            .args(args).args(output_args).write_stdin(input).output().expect("md runs")
    };
    let human = run(&["--output", "markdown"]);
    let stderr = text_of(&human.stderr);
    assert_eq!(human.status.code(), Some(1), "{stderr}");
    assert!(human.stdout.is_empty(), "{human:?}");
    assert_plain(&human);
    assert_eq!(stderr.matches("■ ").count(), 1, "{stderr}");
    assert!(stderr.contains("■ Error:") && stderr.contains(&format!("({code})")), "{stderr}");
    assert!(!stderr.lines().any(|line| line.starts_with("Error:")), "{stderr}");
    assert!(squashed(&stderr).contains(&squashed(message)), "{stderr}");

    let data = run(&["--output", "json"]);
    assert_eq!(data.status.code(), Some(1), "{data:?}");
    assert!(data.stderr.is_empty(), "{data:?}");
    let envelope = one_value(&text_of(&data.stdout));
    assert_eq!(envelope["outcome"], "failure", "{envelope:#}");
    let records = envelope["diagnostics"].as_array().expect("diagnostics");
    assert_eq!(records.len(), 1, "{envelope:#}");
    let record = &records[0];
    assert_eq!(record["code"], code, "{record:#}");
    assert_eq!(record["severity"], "error", "{record:#}");
    assert!(squashed(&message_plain(record["message"].as_str().unwrap())).contains(&squashed(message)), "{record:#}");
    let expected_location = source.as_object().map(|fields| {
        fields.iter().filter(|(key, value)| key.as_str() != "inserted" && !value.is_null())
            .map(|(key, value)| (key.clone(), value.clone())).collect::<serde_json::Map<_, _>>()
    });
    match expected_location {
        Some(location) => assert_eq!(record["location"], Value::Object(location), "{record:#}"),
        None => assert!(record.get("location").is_none(), "{record:#}"),
    }
    assert!(record.get("source").is_none() && record.get("iteration_path").is_none(), "{record:#}");
    stderr
}

/// Runs a compose with `baseline` as its baseline schema, asserts the one
/// failure, and proves its event against the CLI producer's index claim.
fn assert_compose_baseline_failure(baseline: &[u8], code: &str, reason: &str, message: &str) -> String {
    use darkmatter::user_events::producer_contracts::{PRODUCER_CONTRACTS, observed_paths};
    let fixture = fixture_with("ercbaseline", "---\nname: World\n---\nHello {{ nmae }}.\n");
    let path = fixture.cwd().join("baseline.yaml");
    std::fs::write(&path, baseline).unwrap();
    let path = biscuit_file::canonicalize_simplified(&path).unwrap();
    let args = ["compose", "doc.md", "--baseline-schema", "baseline.yaml"];
    let data = fixture.command_builder().plain_terminal(80, 40).build()
        .args(args).args(["--output", "json"]).output().expect("md runs");
    let record = one_value(&text_of(&data.stdout))["diagnostics"][0].clone();
    assert_eq!(record["detail"]["reason"], reason, "{record:#}");
    let contract = PRODUCER_CONTRACTS.iter().find(|contract| contract.id == "darkmatter_cli.baseline_schema").unwrap();
    assert!(contract.codes.contains(&code), "{record:#}");
    for leaf in observed_paths(&record["detail"]) {
        assert!(contract.supplies.contains(&leaf.as_str()), "unclaimed `{leaf}`: {record:#}");
    }
    assert!(!record["message"].as_str().unwrap().contains("could not be prepared"), "{record:#}");
    assert_input_failure(
        &fixture,
        &args,
        b"",
        code,
        message,
        serde_json::json!({
            "file": biscuit_file::to_forward_slash_string(&path),
            "line": (code == "schema/malformed").then_some(3),
            "column": (code == "schema/malformed").then_some(1),
            "inserted": false,
        }),
    )
}

#[test]
fn malformed_compose_baseline_is_a_document_failure() {
    let stderr = assert_compose_baseline_failure(
        b"$schema:\n  name: [\n",
        "schema/malformed",
        "baseline_yaml",
        "The baseline schema file is not valid YAML.",
    );
    assert!(stderr.contains("baseline.yaml:3:1"), "{stderr}");
}

#[test]
fn unreadable_compose_baseline_is_a_document_failure() {
    assert_compose_baseline_failure(b"\xff", "schema/not-readable", "baseline_unreadable", "The baseline schema file cannot be read.");
}

#[test]
fn unreadable_clean_file_is_a_document_failure() {
    let fixture = CliProcessFixture::named("ercclean");
    let path = fixture.cwd().join("doc.md");
    std::fs::write(&path, b"\xff").unwrap();
    let path = biscuit_file::canonicalize_simplified(&path).unwrap();
    assert_input_failure(
        &fixture,
        &["clean", "doc.md"],
        b"",
        "system/file/not-readable",
        &format!("`{}` could not be read.", biscuit_file::to_forward_slash_string(&path)),
        Value::Null,
    );
}

#[test]
fn unreadable_hash_save_file_is_a_document_failure() {
    let fixture = CliProcessFixture::named("erchash");
    let path = fixture.cwd().join("doc.md");
    std::fs::write(&path, b"\xff").unwrap();
    let path = biscuit_file::canonicalize_simplified(&path).unwrap();
    assert_input_failure(
        &fixture,
        &["hash", "doc.md", "--save"],
        b"",
        "system/file/not-readable",
        &format!("`{}` could not be read.", biscuit_file::to_forward_slash_string(&path)),
        Value::Null,
    );
}

fn assert_unreadable_stdin(args: &[&str]) {
    let fixture = CliProcessFixture::named("ercstdin");
    assert_input_failure(
        &fixture,
        args,
        b"\xff",
        "system/file/not-readable",
        "The document could not be read from stdin.",
        Value::Null,
    );
}

#[test]
fn unreadable_compose_stdin_is_a_document_failure() {
    assert_unreadable_stdin(&["compose", "-"]);
}

#[test]
fn unreadable_render_stdin_is_a_document_failure() {
    assert_unreadable_stdin(&["render", "-"]);
}

#[test]
fn unreadable_clean_stdin_is_a_document_failure() {
    assert_unreadable_stdin(&["clean", "-"]);
}

#[test]
fn unreadable_toc_stdin_is_a_document_failure() {
    assert_unreadable_stdin(&["toc", "-"]);
}

#[test]
fn unreadable_hash_stdin_is_a_document_failure() {
    assert_unreadable_stdin(&["hash", "-"]);
}

#[test]
fn unreadable_get_stdin_is_a_document_failure() {
    assert_unreadable_stdin(&["get", "-", "name"]);
}

#[test]
fn unreadable_set_stdin_is_a_document_failure() {
    assert_unreadable_stdin(&["set", "-", "name", "world"]);
}

#[test]
fn unreadable_delta_stdin_is_a_document_failure() {
    let fixture = fixture_with("ercdelta", "# Updated\n");
    assert_input_failure(
        &fixture,
        &["delta", "-", "doc.md"],
        b"\xff",
        "system/file/not-readable",
        "The document could not be read from stdin.",
        Value::Null,
    );
}

#[test]
fn unreadable_delta_updated_stdin_is_a_document_failure() {
    let fixture = fixture_with("ercdelta", "# Base\n");
    assert_input_failure(
        &fixture,
        &["delta", "doc.md", "-"],
        b"\xff",
        "system/file/not-readable",
        "The document could not be read from stdin.",
        Value::Null,
    );
}

/// `text` without whitespace or the entry's bar, so a wrapped phrase
/// compares with the record that holds it on one line.
fn squashed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace() && *c != '┃').collect()
}

fn message_plain(message: &str) -> String {
    let document = darkmatter::markdown::Markdown::from(message).as_document().unwrap();
    let options = biscuit_terminal::render_tree::TerminalRenderOptions::from_output_options(
        &renderable::OutputOptions::new(renderable::Width::Unlimited, renderable::TerminalProfile::plain()),
        renderable::tree::RenderStrictness::default(),
    );
    biscuit_terminal::render_tree::render_terminal_node(&document.root, &options).unwrap().output
}

fn capitalized(severity: &str) -> String {
    let mut chars = severity.chars();
    chars.next().map(|first| first.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// The terminal entries of `stderr`, each from its `■` header to the next.
fn entries(stderr: &str) -> Vec<Vec<&str>> {
    let mut entries: Vec<Vec<&str>> = Vec::new();
    for line in stderr.lines() {
        if line.trim_start().starts_with("■ ") {
            entries.push(vec![line]);
        } else if let Some(entry) = entries.last_mut() {
            entry.push(line);
        }
    }
    entries
}

/// `location.file` as the terminal displays it: relative to the launch
/// directory, with `/` separators.
fn display_path(fixture: &CliProcessFixture, file: &str) -> String {
    let file = file.replace('\\', "/");
    for cwd in spellings(fixture.cwd()) {
        let prefix = format!("{}/", biscuit_file::to_forward_slash_string(&cwd));
        if let Some(relative) = file.strip_prefix(&prefix) {
            return relative.to_string();
        }
    }
    panic!("{file} is not under the launch directory {}", fixture.cwd().display());
}

/// Every record of `envelope` is the entry at its index in `stderr`, which
/// has one entry per record: its header, message, location row, and hint.
#[track_caller]
fn assert_parity(envelope: &Value, stderr: &str, fixture: &CliProcessFixture) {
    let records = envelope["diagnostics"].as_array().expect("diagnostics");
    let entries = entries(stderr);
    assert_eq!(entries.len(), records.len(), "one entry per record:\n{stderr}\n{envelope:#}");
    for (record, entry) in records.iter().zip(&entries) {
        let code = record["code"].as_str().expect("a code");
        let severity = record["severity"].as_str().expect("a severity");
        assert_eq!(entry[0].trim_start(), format!("■ {}: {} ({code})", if severity == "warn" { "Warning".to_string() } else { capitalized(severity) }, record["title"].as_str().unwrap()), "{stderr}");
        let body = squashed(&entry[1..].join("\n"));
        let message = record["message"].as_str().expect("a message");
        assert!(body.contains(&squashed(&message_plain(message))), "message {message:?} in:\n{stderr}");
        let source = &record["location"];
        let mut location = format!(
            "{}:{}",
            display_path(fixture, source["file"].as_str().expect("a source file")),
            source["line"].as_u64().expect("a line")
        );
        if let Some(column) = source["column"].as_u64() {
            location.push_str(&format!(":{column}"));
        }
        let row = format!("┃ {location}");
        assert!(entry.iter().any(|line| line.trim_start() == row), "location row {location} in:\n{stderr}");
        let reference = &record["detail"]["reference_details"];
        if let Some(written) = reference["reference"].as_str() {
            assert!(body.contains(&squashed(written)), "written reference {written}: {stderr}");
        }
        if let Some(resolved) = reference["resolved"].as_str() {
            let resolved = display_path(fixture, resolved);
            assert!(body.contains(&squashed(&format!("resolved to {resolved}"))), "resolved candidate {resolved}: {stderr}");
        }
        if let Some(failure) = reference["failure"].as_str() {
            assert!(body.contains(&squashed(&format!("failure: {failure}"))), "failure class {failure}: {stderr}");
        }
        if let Some(hint) = record.get("hint").and_then(Value::as_str) {
            assert!(body.contains(&squashed(&format!("hint: {hint}"))), "hint {hint:?} in:\n{stderr}");
        }
    }
}

/// The JSON route: the exit status, one envelope and nothing on stderr, the
/// envelope's outcome and records; then parity with the terminal report of
/// the same fixture.
#[track_caller]
fn assert_json(prefix: &str, input: &str, status: i32, document: Option<&str>, expected: &[Record]) {
    let fixture = fixture_with(prefix, input);
    let output = compose_json(&fixture);
    let stdout = text_of(&output.stdout);
    assert_eq!(output.status.code(), Some(status), "{stdout}");
    assert_eq!(text_of(&output.stderr), "", "a data run keeps stderr empty");
    assert_plain(&output);
    let envelope = one_value(&stdout);
    assert_eq!(envelope["outcome"], if status == 0 { "success" } else { "failure" }, "{envelope:#}");
    assert_eq!(envelope["document"].as_str(), document, "{envelope:#}");

    let records = envelope["diagnostics"].as_array().expect("diagnostics");
    assert_eq!(records.len(), expected.len(), "{envelope:#}");
    for (record, expected) in records.iter().zip(expected) {
        assert_eq!(record["code"], expected.code, "{record:#}");
        assert_eq!(record["severity"], expected.severity, "{record:#}");
        assert_eq!(normalize_field(record["message"].as_str().expect("a message"), &fixture), expected.message, "{record:#}");
        assert_eq!(record["location"]["line"].as_u64(), Some(expected.line), "{record:#}");
        assert_eq!(record["location"]["column"].as_u64(), expected.column, "{record:#}");
        assert!(record.get("source").is_none(), "{record:#}");
        assert!(record.get("span").is_none(), "{record:#}");
        assert!(record["detail"].is_object(), "{record:#}");
        assert!(record["trail"].is_array() && record["related"].is_array(), "{record:#}");
        assert!(chrono::DateTime::parse_from_rfc3339(record["at"].as_str().unwrap()).is_ok(), "{record:#}");
    }

    let human = compose_human(&fixture, Some("80"));
    assert_eq!(human.status.code(), Some(status), "the terminal run agrees on the verdict");
    assert_plain(&human);
    let stderr = text_of(&human.stderr);
    assert_parity(&envelope, &stderr, &fixture);
    for expected in expected {
        if let Some(hint) = expected.hint {
            assert!(squashed(&stderr).contains(&squashed(hint)), "{hint}: {stderr}");
        }
    }
}

// ── 01 undeclared property (a warning; the run succeeds) ───────────────────

#[test]
fn md_compose_01_undeclared_property_human() {
    assert_human(
        "erc01h",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/01-undeclared-property/doc.md"),
        0,
        "Hello .\n",
        include_str!("../fixtures/error_renderer/md-compose-01-undeclared-property.stderr.txt"),
        "md-compose-01-undeclared-property.stderr.txt",
    );
}

#[test]
fn md_compose_01_undeclared_property_json() {
    assert_json(
        "erc01j",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/01-undeclared-property/doc.md"),
        0,
        Some("Hello ."),
        &[Record {
            code: "interpolate/undefined-untyped",
            severity: "warn",
            message: "A substitution reads `nmae`, which has no value at run time and no type in the document's `$schema`.\n\nCheck the spelling. If the value is optional, declare it in the document's `$schema` so an empty value is expected.\n\nThe read produced `null`, so the substitution rendered as empty text.",
            line: 5,
            column: None,
            hint: None,
        }],
    );
}

// ── 02 expression parse error ──────────────────────────────────────────────

#[test]
fn md_compose_02_expression_parse_error_human() {
    assert_human(
        "erc02h",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/02-expression-parse-error/doc.md"),
        1,
        "",
        include_str!("../fixtures/error_renderer/md-compose-02-expression-parse-error.stderr.txt"),
        "md-compose-02-expression-parse-error.stderr.txt",
    );
}

#[test]
fn md_compose_02_expression_parse_error_json() {
    assert_json(
        "erc02j",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/02-expression-parse-error/doc.md"),
        1,
        None,
        &[Record {
            code: "expression/malformed",
            severity: "error",
            message: "The expression \\`upper(name\\` is not valid expression syntax, so it cannot be evaluated. Check for an unbalanced bracket or quote, a missing operand, or a stray pair of double braces inside the expression.\n\nThe expression parser reported: `Expected ')', found '<EOF>' at position 10`",
            line: 5,
            column: Some(7),
            hint: Some("Check for an unbalanced bracket or quote, a missing operand, or a stray pair of double braces inside the expression."),
        }],
    );
}

/// The control for the width pin: with no `MD_TEST_STDERR_COLUMNS`, a piped
/// stderr never wraps, so the message (wider than 80 columns) stays on one
/// line, which the pinned run wraps.
#[test]
fn md_compose_02_expression_parse_error_unlimited_pipe() {
    let input = include_str!("../../../lib/tests/fixtures/error_renderer_corpus/02-expression-parse-error/doc.md");
    let message = "┃ The expression `upper(name` is not valid expression syntax, so it cannot be evaluated. Check for an unbalanced bracket or quote, a missing operand, or a stray pair of double braces inside the expression.";
    assert!(message.chars().count() > 80);

    let fixture = fixture_with("erc02u", input);
    let output = compose_human(&fixture, None);
    let stderr = text_of(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert_plain(&output);
    assert!(stderr.lines().any(|line| line == message), "whole on one line:\n{stderr}");

    let pinned = text_of(&compose_human(&fixture, Some("80")).stderr);
    assert!(!pinned.lines().any(|line| line == message), "the pinned run wraps it:\n{pinned}");
    assert!(pinned.lines().all(|line| line.chars().count() <= 80), "{pinned}");
}

// ── 03 missing `::file` target ─────────────────────────────────────────────

#[test]
fn md_compose_03_missing_file_transclusion_human() {
    assert_human(
        "erc03h",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/03-missing-file-transclusion/doc.md"),
        1,
        "",
        include_str!("../fixtures/error_renderer/md-compose-03-missing-file-transclusion.stderr.txt"),
        "md-compose-03-missing-file-transclusion.stderr.txt",
    );
}

#[test]
fn md_compose_03_missing_file_transclusion_json() {
    assert_json(
        "erc03j",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/03-missing-file-transclusion/doc.md"),
        1,
        None,
        &[Record {
            code: "transclude/missing-file",
            severity: "error",
            message: "No file exists at `./missing.md`, which `::file` names. Create the file, or correct the reference.",
            line: 6,
            column: Some(1),
            hint: Some("Create the file, or correct the reference."),
        }],
    );
}

// ── 04 missing `prologue:` target ──────────────────────────────────────────

#[test]
fn md_compose_04_missing_prologue_human() {
    assert_human(
        "erc04h",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/04-missing-prologue/doc.md"),
        1,
        "",
        include_str!("../fixtures/error_renderer/md-compose-04-missing-prologue.stderr.txt"),
        "md-compose-04-missing-prologue.stderr.txt",
    );
}

#[test]
fn md_compose_04_missing_prologue_json() {
    assert_json(
        "erc04j",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/04-missing-prologue/doc.md"),
        1,
        None,
        &[Record {
            code: "transclude/missing-file",
            severity: "error",
            message: "No file exists at `./intro.md`, which `prologue:` names. Create the file, or correct the reference.",
            line: 3,
            column: Some(11),
            hint: Some("Create the file, or correct the reference."),
        }],
    );
}

// ── 05 frontmatter YAML syntax ─────────────────────────────────────────────

#[test]
fn md_compose_05_frontmatter_yaml_syntax_human() {
    assert_human(
        "erc05h",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/05-frontmatter-yaml-syntax/doc.md"),
        1,
        "",
        include_str!("../fixtures/error_renderer/md-compose-05-frontmatter-yaml-syntax.stderr.txt"),
        "md-compose-05-frontmatter-yaml-syntax.stderr.txt",
    );
}

#[test]
fn md_compose_05_frontmatter_yaml_syntax_json() {
    assert_json(
        "erc05j",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/05-frontmatter-yaml-syntax/doc.md"),
        1,
        None,
        &[Record {
            code: "frontmatter/malformed",
            severity: "error",
            message: "The frontmatter is not valid YAML, so none of its properties could be read. The YAML parser reported: `did not find expected ',' or ']' at line 3 column 1, while parsing a flow sequence at line 2 column 8`\n\nA plain value that contains `: ` or ` #`, or starts with a character such as `@` or `*`, must be quoted.",
            line: 4,
            column: Some(1),
            hint: Some("A plain value that contains `: ` or ` #`, or starts with a character such as `@` or `*`, must be quoted."),
        }],
    );
}

// ── 06 unterminated `::block` ──────────────────────────────────────────────

#[test]
fn md_compose_06_unterminated_block_human() {
    assert_human(
        "erc06h",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/06-unterminated-block/doc.md"),
        1,
        "",
        include_str!("../fixtures/error_renderer/md-compose-06-unterminated-block.stderr.txt"),
        "md-compose-06-unterminated-block.stderr.txt",
    );
}

#[test]
fn md_compose_06_unterminated_block_json() {
    assert_json(
        "erc06j",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/06-unterminated-block/doc.md"),
        1,
        None,
        &[Record {
            code: "directive/unclosed",
            severity: "error",
            message: "The region opened by `::block when=\"name == 'World'\"` is never closed, so the document ends inside it. Add `::end-block` where the block should end.",
            line: 5,
            column: Some(1),
            hint: None,
        }],
    );
}

// ── 07 invalid `when=` condition ───────────────────────────────────────────

#[test]
fn md_compose_07_invalid_block_condition_human() {
    assert_human(
        "erc07h",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/07-invalid-block-condition/doc.md"),
        1,
        "",
        include_str!("../fixtures/error_renderer/md-compose-07-invalid-block-condition.stderr.txt"),
        "md-compose-07-invalid-block-condition.stderr.txt",
    );
}

#[test]
fn md_compose_07_invalid_block_condition_json() {
    assert_json(
        "erc07j",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/07-invalid-block-condition/doc.md"),
        1,
        None,
        &[Record {
            code: "expression/malformed",
            severity: "error",
            message: "The expression \\`name \\== \\` is not valid expression syntax, so it cannot be evaluated. Check for an unbalanced bracket or quote, a missing operand, or a stray pair of double braces inside the expression.\n\nThe expression is the condition of a `when=` option.\n\nThe expression parser reported: `Expected expression, found '<EOF>'`",
            line: 5,
            column: Some(1),
            hint: Some("The expression is the condition of a `when=` option."),
        }],
    );
}

// ── 08 required `$schema` input missing ────────────────────────────────────

#[test]
fn md_compose_08_required_input_missing_human() {
    assert_human(
        "erc08h",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/08-required-input-missing/doc.md"),
        1,
        "",
        include_str!("../fixtures/error_renderer/md-compose-08-required-input-missing.stderr.txt"),
        "md-compose-08-required-input-missing.stderr.txt",
    );
}

#[test]
fn md_compose_08_required_input_missing_json() {
    assert_json(
        "erc08j",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/08-required-input-missing/doc.md"),
        1,
        None,
        &[Record {
            code: "parameters/missing",
            severity: "error",
            message: "The schema requires `/topic`, but no value was given for it. Supply a value, or give its declaration a default.\n\nThe value was expected from the document's frontmatter.",
            line: 2,
            column: Some(1),
            hint: Some("Supply a value, or give its declaration a default."),
        }],
    );
}

// ── 09 `$schema` type mismatch (an error for `md`) ─────────────────────────

#[test]
fn md_compose_09_schema_type_mismatch_human() {
    assert_human(
        "erc09h",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/09-schema-type-mismatch/doc.md"),
        1,
        "",
        include_str!("../fixtures/error_renderer/md-compose-09-schema-type-mismatch.stderr.txt"),
        "md-compose-09-schema-type-mismatch.stderr.txt",
    );
}

#[test]
fn md_compose_09_schema_type_mismatch_json() {
    assert_json(
        "erc09j",
        include_str!("../../../lib/tests/fixtures/error_renderer_corpus/09-schema-type-mismatch/doc.md"),
        1,
        None,
        &[Record {
            code: "parameters/invalid-type",
            severity: "error",
            message: "`/count` has the wrong type for its declaration. Change the value to the declared type.\n\nThe validator reported: `\"abc\" is not of type \"number\"`\n\nThe value comes from the document's frontmatter.",
            line: 5,
            column: Some(8),
            hint: Some("Change the value to the declared type."),
        }],
    );
}
