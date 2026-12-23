//! Byte-for-byte baselines of the reference report as `md validate refs` and
//! `md graph --validate` print it: every output target that renders it (plain,
//! Markdown, JSON), the reference listing, a clean and an empty document, and a
//! missing input (JSON only: its error block wraps with the path's length),
//! with each run's exit status and both streams.
//!
//! The report's renderer is shared with other reports; these baselines pin
//! what its two original callers print, so a change to the shared renderer
//! that moves a byte of their output fails here. A baseline is a file under
//! `tests/fixtures/reference_baselines/`, with the fixture workspace written
//! `<WS>`. Set `BLESS_REFERENCE_BASELINES=1` to rewrite one after a reviewed
//! change.

use crate::common;

use common::CliProcessFixture;
use std::path::{Path, PathBuf};

const CHILD: &str = "# Child\n\n[gone](./child-gone.md)\n";
const ROOT: &str = "# Root\n\n[gone](./gone.md)\n\n::file child.md\n\n![image](./image.png)\n[mail](mailto:a@example.com)\n";
const CLEAN: &str = "# Clean\n\n[ok](https://example.com) and [child](./child.md)\n";
const EMPTY: &str = "# Nothing to check\n\nPlain prose only.\n";

/// Runs `md` with `args` (`{root}`, `{clean}`, `{empty}`, `{missing}` name
/// the fixture documents) on a plain 80-column terminal, and the run as one
/// normalized text: exit status, stdout, stderr.
fn observe(name: &str, args: &[&str]) -> String {
    let fixture = CliProcessFixture::named(name);
    assert!(fixture.initialize_repository());
    fixture.write_file("cwd/docs/child.md", CHILD);
    let root = fixture.write_file("cwd/docs/root.md", ROOT);
    let clean = fixture.write_file("cwd/docs/clean.md", CLEAN);
    let empty = fixture.write_file("cwd/docs/empty.md", EMPTY);
    let missing = fixture.cwd().join("docs").join("missing.md");
    let resolved: Vec<String> = args
        .iter()
        .map(|arg| match *arg {
            "{root}" => root.display().to_string(),
            "{clean}" => clean.display().to_string(),
            "{empty}" => empty.display().to_string(),
            "{missing}" => missing.display().to_string(),
            other => other.to_string(),
        })
        .collect();
    let output = fixture.command_builder().plain_terminal(80, 40).build().args(&resolved).output().unwrap();
    let spellings = workspace_spellings(fixture.workspace_path());
    format!(
        "exit: {}\n--- stdout\n{}--- stderr\n{}",
        output.status.code().map_or_else(|| "signal".to_string(), |code| code.to_string()),
        normalize(&String::from_utf8_lossy(&output.stdout), &spellings),
        normalize(&String::from_utf8_lossy(&output.stderr), &spellings),
    )
}

/// Public event clocks vary per observation; native reference data is retained.
fn normalize(text: &str, spellings: &[PathBuf]) -> String {
    if let Ok(mut value) = serde_json::from_str::<serde_json::Value>(text) {
        normalize_json(&mut value, spellings);
        let mut normalized = serde_json::to_string_pretty(&value).unwrap();
        if text.ends_with('\n') { normalized.push('\n'); }
        return normalized;
    }
    normalize_text(text, spellings)
}

fn normalize_json(value: &mut serde_json::Value, spellings: &[PathBuf]) {
    match value {
        serde_json::Value::Object(object) => {
            if object.contains_key("subtype") && object.contains_key("title") && object.contains_key("message") {
                let at = object.get_mut("at").expect("a classified event has an observation time");
                let parsed = chrono::DateTime::parse_from_rfc3339(at.as_str().unwrap()).unwrap();
                assert_eq!(parsed.offset().local_minus_utc(), 0);
                *at = "<at>".into();
            }
            for (key, value) in object {
                if key == "id"
                    && let Some(id) = value.as_str()
                    && id.len() > 16 && id.as_bytes()[..16].iter().all(u8::is_ascii_hexdigit)
                    && id[16..].starts_with(':')
                {
                    *value = format!("<HASH>{}", &id[16..]).into();
                }
                normalize_json(value, spellings);
            }
        }
        serde_json::Value::Array(values) => {
            for value in values { normalize_json(value, spellings); }
        }
        serde_json::Value::String(text) => *text = normalize_text(text, spellings),
        _ => {}
    }
}

/// The workspace as given and canonicalized, in the order `normalize_text`
/// must replace them.
fn workspace_spellings(workspace: &Path) -> Vec<PathBuf> {
    let mut spellings = vec![workspace.to_path_buf()];
    if let Ok(canonical) = biscuit_file::canonicalize_simplified(workspace) {
        spellings.push(canonical);
    }
    longest_first(spellings)
}

/// One spelling can contain another (macOS's `/var/...` inside
/// `/private/var/...`); replacing the shorter first would leave
/// `/private<WS>`.
fn longest_first(mut spellings: Vec<PathBuf>) -> Vec<PathBuf> {
    spellings.sort_by(|a, b| b.as_os_str().len().cmp(&a.as_os_str().len()).then_with(|| a.cmp(b)));
    spellings.dedup();
    spellings
}

/// Fixture-qualified paths become portable without changing Markdown escapes.
/// `spellings` come from `workspace_spellings`, longest first.
fn normalize_text(text: &str, spellings: &[PathBuf]) -> String {
    let mut normalized = text.to_string();
    let escape_counts: std::collections::BTreeSet<_> = text.split(|character| character != '\\')
        .map(str::len).filter(|count| *count > 0).collect();
    for spelling in spellings {
        let forward = biscuit_file::to_forward_slash_string(spelling);
        if let Ok(uri) = url::Url::from_file_path(spelling) {
            normalized = normalized.replace(uri.as_str(), "file://<WS>");
        }
        normalized = normalized.replace(&spelling.display().to_string(), "<WS>").replace(&forward, "<WS>");
        // Markdown can add an odd number of escapes to Debug-quoted paths.
        let display = spelling.display().to_string();
        for count in &escape_counts {
            normalized = normalized.replace(&display.replace('\\', &"\\".repeat(*count)), "<WS>");
        }
    }
    let mut portable = String::with_capacity(normalized.len());
    let mut rest = normalized.as_str();
    while let Some(at) = rest.find("<WS>") {
        portable.push_str(&rest[..at]);
        rest = &rest[at..];
        let suffix = &rest["<WS>".len()..];
        let end = "<WS>".len() + suffix.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | '`' | '<' | '>'))
            .unwrap_or(suffix.len());
        let mut path = rest[..end].to_string();
        while path.contains("\\\\") { path = path.replace("\\\\", "\\"); }
        portable.push_str(&path.replace('\\', "/"));
        rest = &rest[end..];
    }
    portable.push_str(rest);
    let normalized = portable;
    // A reference id starts with a hash of its document's path.
    const ID: &str = "\"id\": \"";
    let mut out = String::with_capacity(normalized.len());
    let mut rest = normalized.as_str();
    while let Some(at) = rest.find(ID) {
        let (before, after) = rest.split_at(at + ID.len());
        out.push_str(before);
        let hash = after.get(..16).filter(|hash| hash.bytes().all(|byte| byte.is_ascii_hexdigit()));
        match hash {
            Some(_) if after[16..].starts_with(':') => {
                out.push_str("<HASH>");
                rest = &after[16..];
            }
            _ => rest = after,
        }
    }
    out.push_str(rest);
    out
}

#[test]
fn quoted_windows_fixture_paths_normalize_each_escape_layer_without_touching_other_text() {
    let workspace = Path::new(r"C:\Users\ken\AppData\Local\Temp\validate_refs_missing_input_json-18012-1796402178009615600-0-Z377Ce");
    for count in [1, 2, 3, 4, 8, 16] {
        let separator = "\\".repeat(count);
        let prefix = workspace.display().to_string().replace('\\', &separator);
        let message = format!("Failed to load file: \"{prefix}{separator}cwd{separator}docs{separator}missing.md\"; keep \\_literal\\* and C:\\outside\\file.md");
        assert_eq!(normalize_text(&message, &workspace_spellings(workspace)), "Failed to load file: \"<WS>/cwd/docs/missing.md\"; keep \\_literal\\* and C:\\outside\\file.md", "{count} backslashes per separator");
    }
}

#[test]
fn a_canonical_spelling_that_contains_the_workspace_normalizes_without_its_prefix() {
    let workspace = std::env::temp_dir().join("dm-alias-probe").join("ws");
    let canonical = Path::new("/private").join(workspace.strip_prefix("/").unwrap_or(&workspace));
    let child = |root: &Path| root.join("cwd").join("docs").join("child.md");
    let uri = |root: &Path| url::Url::from_file_path(child(root)).map(String::from).unwrap_or_default();
    let text = format!(
        "{} {} {} {}",
        child(&workspace).display(),
        child(&canonical).display(),
        uri(&workspace),
        uri(&canonical),
    );
    for spellings in [vec![workspace.clone(), canonical.clone()], vec![canonical.clone(), workspace.clone()]] {
        let normalized = normalize_text(&text, &longest_first(spellings));
        assert!(!normalized.contains("/private"), "{normalized}");
        assert_eq!(normalized.matches("<WS>/cwd/docs/child.md").count(), 4, "{normalized}");
    }
}

fn assert_baseline(actual: &str, expected: &str, file: &str) {
    if std::env::var_os("BLESS_REFERENCE_BASELINES").is_some() {
        let path = biscuit_test_harness::manifest_dir!().join("tests/fixtures/reference_baselines").join(file);
        std::fs::write(path, actual).unwrap();
        return;
    }
    // Normalized line endings only: a Windows checkout may carry CRLF.
    assert_eq!(actual, expected.replace("\r\n", "\n"), "reference report baseline {file} changed");
}

macro_rules! baselines {
    ($($name:ident: [$($arg:literal),+ $(,)?] => $file:literal;)+) => {$(
        #[test]
        fn $name() {
            let actual = observe(stringify!($name), &[$($arg),+]);
            assert_baseline(
                &actual,
                include_str!(concat!("../fixtures/reference_baselines/", $file)),
                $file,
            );
        }
    )+};
}

baselines! {
    validate_refs_broken_plain: ["validate", "refs", "{root}", "--output", "plain"] => "validate_refs_broken_plain.txt";
    validate_refs_broken_markdown: ["validate", "refs", "{root}", "--output", "markdown"] => "validate_refs_broken_markdown.txt";
    validate_refs_broken_json: ["validate", "refs", "{root}", "--output", "json"] => "validate_refs_broken_json.txt";
    validate_refs_listing_plain: ["validate", "refs", "{root}", "--show-all", "--output", "plain"] => "validate_refs_listing_plain.txt";
    validate_refs_listing_json: ["validate", "refs", "{root}", "--show-all", "--output", "json"] => "validate_refs_listing_json.txt";
    validate_refs_clean_plain: ["validate", "refs", "{clean}", "--output", "plain"] => "validate_refs_clean_plain.txt";
    validate_refs_clean_json: ["validate", "refs", "{clean}", "--output", "json"] => "validate_refs_clean_json.txt";
    validate_refs_empty_plain: ["validate", "refs", "{empty}", "--output", "plain"] => "validate_refs_empty_plain.txt";
    validate_refs_empty_json: ["validate", "refs", "{empty}", "--output", "json"] => "validate_refs_empty_json.txt";
    validate_refs_missing_input_json: ["validate", "refs", "{missing}", "--output", "json"] => "validate_refs_missing_input_json.txt";
    graph_validate_broken_plain: ["graph", "{root}", "--validate", "--output", "plain"] => "graph_validate_broken_plain.txt";
    graph_validate_broken_markdown: ["graph", "{root}", "--validate", "--output", "markdown"] => "graph_validate_broken_markdown.txt";
    graph_validate_broken_json: ["graph", "{root}", "--validate", "--output", "json"] => "graph_validate_broken_json.txt";
    graph_validate_clean_plain: ["graph", "{clean}", "--validate", "--output", "plain"] => "graph_validate_clean_plain.txt";
}
