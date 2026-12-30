//! F2/L1 acceptance coverage through the shipped CLI and isolated fake provider.
//! Every corpus input keeps its baseline verdict, preview, and launch behavior
//! while real and dry reports share the coded entry and preserve JSON facts.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Output;

use serde_json::Value;
use crate::common::CliProcessFixture;

fn spellings(path: &Path) -> Vec<PathBuf> {
    let mut all = vec![path.to_path_buf()];
    if let Ok(canonical) = biscuit_file::canonicalize_simplified(path)
        && canonical != path
    {
        all.push(canonical);
    }
    all
}

/// Match the launch directory and home before their shared workspace root.
fn aliases(fixture: &CliProcessFixture) -> Vec<(String, &'static str)> {
    let root = fixture.workspace_path();
    let mut pairs = Vec::new();
    for (path, placeholder) in [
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
    let replaced = crate::common::stable_entry_times(&replace_aliases(&stderr.replace("\r\n", "\n"), &aliases(fixture)));
    join_aliased_paragraphs(&replaced)
        .replace("[ROOT]/cwd\\\\", "[ROOT]/cwd/")
        .replace("[ROOT]/cwd\\", "[ROOT]/cwd/")
}

/// A JSON string field with the fixture's temporary paths as placeholders.
fn normalize_field(text: &str, fixture: &CliProcessFixture) -> String {
    replace_aliases(text, &aliases(fixture))
        .replace("[ROOT]/cwd\\\\", "[ROOT]/cwd/")
        .replace("[ROOT]/cwd\\", "[ROOT]/cwd/")
}


fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap().replace("\r\n", "\n")
}

fn fixture(files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named("error-renderer-corpus");
    fixture.seed_user_config();
    fixture.install_fake_provider("goose");
    for (name, source) in files {
        fs::write(fixture.cwd().join(name), source.replace("\r\n", "\n")).unwrap();
    }
    fixture
}

fn invoke(fixture: &CliProcessFixture, command: &str, file: &str, extra: &[&str]) -> Output {
    fixture.command()
        .env("TERM_WIDTH", "80")
        .env("LC_ALL", "en_US.UTF-8")
        .env("FAKE_DIR", fixture.cwd().join("launches"))
        .env("CLAUDINE_TEST_DIAGNOSTIC_SNAPSHOT", fixture.cwd().join("typed.json"))
        .args([command, file])
        .args(extra)
        .output().unwrap()
}

fn launches(fixture: &CliProcessFixture) -> usize {
    let dir = fixture.cwd().join("launches");
    fs::read_dir(dir).map(|files| files.filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("launch-")).count()).unwrap_or(0)
}

fn visible_entries(stderr: &str) -> String {
    let mut lines = Vec::new();
    let mut inside = false;
    for line in stderr.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("■ Error") || trimmed.starts_with("■ Warning") || trimmed.starts_with("■ Info") {
            inside = true;
            lines.push(line);
        } else if inside && (trimmed.starts_with('┃') || trimmed.is_empty() || crate::common::stable_entry_times(trimmed) == "[TIME]") {
            lines.push(line);
        } else {
            inside = false;
        }
    }
    lines.join("\n").trim_end().to_string()
}

fn compact(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace() && *c != '┃').collect()
}

fn parity(records: &[Value], stderr: &str) {
    let entries = visible_entries(stderr);
    let records: Vec<_> = records.iter().filter(|row| row["code"] != "dm.check.not_checked").collect();
    assert_eq!(entries.lines().filter(|line| line.trim_start().starts_with("■ ")).count(), records.len(), "{stderr}");
    let body = compact(&entries);
    let mut rest = entries.as_str();
    for row in records {
        let code = row["code"].as_str().unwrap();
        let severity = row["severity"].as_str().unwrap();
        let label = match severity { "warn" | "warning" => "Warning", "error" => "Error", "info" => "Info", _ => panic!("{row:#}") };
        let heading = match row["title"].as_str() {
            Some(title) => format!("■ {label}: {title} ({code})"),
            None => format!("■ {label} ({code})"),
        };
        let at = rest.find(&heading).unwrap_or_else(|| panic!("missing {heading}: {stderr}"));
        rest = &rest[at + heading.len()..];
        let mut message = darkmatter::markdown::Markdown::from(row["message"].as_str().unwrap())
            .as_terminal(darkmatter::markdown::output::TerminalOptions::default().with_output_options(
                &renderable::OutputOptions::new(renderable::Width::Unlimited, renderable::TerminalProfile::plain()),
            )).expect("finished event Markdown renders passively");
        // A person reads the parser's words without its line and column.
        if let Some(words) = row["detail"]["parser_message"].as_str() {
            message = message.replace(words, &darkmatter::findings::without_positions(words));
        }
        assert!(body.contains(&compact(&message)), "{row:#}\n{stderr}");
        assert!(row.get("display").is_none(), "display metadata never enters JSON");
        let source = row.get("location").unwrap_or(&row["source"]);
        if let Some(file) = source["file"].as_str() {
            let filename = file.rsplit(['/', '\\']).next().unwrap();
            assert!(body.contains(&compact(filename)), "{row:#}\n{stderr}");
            if let Some(line) = source["line"].as_u64() {
                assert!(!body.contains(&compact(&format!("{filename}:{line}"))), "an entry names the file alone: {row:#}\n{stderr}");
            }
        }
        if let Some(hint) = row["hint"].as_str() {
            assert!(body.contains(&compact(hint)), "{row:#}\n{stderr}");
        }
    }
}

fn normalized_value(value: &Value, fixture: &CliProcessFixture) -> Value {
    match value {
        Value::String(value) => Value::String(normalize_field(value, fixture)),
        Value::Array(values) => Value::Array(values.iter().map(|value| normalized_value(value, fixture)).collect()),
        Value::Object(values) => Value::Object(values.iter().map(|(key, value)| (key.clone(), if key == "at" { Value::String("[TIME]".into()) } else { normalized_value(value, fixture) })).collect()),
        value => value.clone(),
    }
}

fn assert_case(case: &str, files: &[(&str, &str)], expected_code: &str, succeeds: bool) {
    let fixture = fixture(files);
    let (file, _) = files[0];
    let command = if file == "seq.yaml" { "sequence" } else { "compose" };
    let live = (command != "sequence").then(|| invoke(&fixture, command, file, &[]));
    if let Some(live) = &live {
        assert_eq!(live.status.code(), Some(if succeeds { 0 } else { 1 }), "{}", text(&live.stderr));
        assert_eq!(launches(&fixture), usize::from(succeeds), "provider launch contract");
        assert!(live.stdout.is_empty(), "the fake provider writes no result: {}", text(&live.stdout));
    }
    let typed = fs::read_to_string(fixture.cwd().join("typed.json")).ok();
    let human = invoke(&fixture, command, file, &["--dry-run"]);
    assert_eq!(human.status.code(), Some(if succeeds { 1 } else { 2 }), "{}", text(&human.stderr));
    let machine = invoke(&fixture, command, file, &["--dry-run", "--json"]);
    assert_eq!(machine.status.code(), Some(if succeeds { 1 } else { 2 }), "{}", text(&machine.stderr));
    assert!(machine.stderr.is_empty(), "{}", text(&machine.stderr));
    assert_eq!(launches(&fixture), usize::from(succeeds), "dry routes never launch");
    if succeeds {
        let sent = fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap();
        let preview = text(&human.stdout);
        assert!(!preview.trim().is_empty());
        assert!(sent.contains(preview.trim()), "the launched provider receives the previewed body: {sent}");
    }
    assert!(!fixture.audio_spool().exists());
    for output in [&human, &machine] {
        assert!(!output.stderr.contains(&0x1b), "plain stderr: {}", text(&output.stderr));
        assert!(!output.stdout.contains(&0x1b), "plain stdout: {}", text(&output.stdout));
    }
    let envelope: Value = serde_json::from_slice(&machine.stdout).unwrap();
    let records = envelope["diagnostics"].as_array().unwrap();
    assert!(records.iter().any(|row| row["code"] == expected_code || darkmatter::user_events::migration::replacement(expected_code)
        .is_some_and(|mapping| mapping.classifications.iter().any(|code| row["code"] == *code))), "{envelope:#}");
    parity(records, &text(&human.stderr));
    let live_entries = live.as_ref().map(|output| visible_entries(&text(&output.stderr))).unwrap_or_default();
    assert!(!live_entries.contains('\x1b'), "plain document entries: {live_entries}");
    if live.is_some() { assert!(live_entries.contains("■ ")); }
    let dry = format!("dry report:\n{}\n\ndry preview:\n{}\n\ndry JSON:\n{}",
        normalize(&text(&human.stderr), &fixture), normalize(&text(&human.stdout), &fixture),
        serde_json::to_string_pretty(&normalized_value(&envelope, &fixture)).unwrap());
    let report = if live.is_some() { format!("real entries:\n{}\n\n{dry}", normalize(&live_entries, &fixture)) } else { dry };
    if case == "02-expression-parse-error" {
        let typed: Value = serde_json::from_str(typed.as_deref().expect("typed failure snapshot")).unwrap();
        assert_eq!(typed["code"], "composition.expression_invalid", "the lifecycle selector retains its existing code");
        assert_eq!(records[0]["code"], "expression/malformed");
        let real_entry = normalize(&live_entries, &fixture);
        let dry_entry = normalize(&visible_entries(&text(&human.stderr)), &fixture);
        // The dry entry is indented, so a paragraph may wrap at a different word; compare the text, not the breaks.
        assert_eq!(real_entry.lines().map(compact).collect::<String>(),
            dry_entry.lines().map(compact).collect::<String>(), "same facts draw the same entry");
        insta::assert_snapshot!("shared_fact_typed_snapshot", serde_json::to_string_pretty(&normalized_value(&typed, &fixture)).unwrap());
    }
    if case == "10-sequence-missing-prompt" {
        assert!(text(&human.stderr).contains("not checked: provider, inputs"));
    }
    insta::assert_snapshot!(case, report);
}

fn assert_sequence_live(case: &str, files: &[(&str, &str)], expected_code: &str) {
    let fixture = fixture(files);
    let output = invoke(&fixture, "sequence", "seq.yaml", &[]);
    let stderr = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(output.stdout.is_empty());
    assert_eq!(launches(&fixture), 0);
    assert!(!fixture.audio_spool().exists());
    let entries = visible_entries(&stderr);
    assert!(!entries.contains('\x1b'));
    assert_eq!(entries.matches("■ Error").count(), 1, "{stderr}");
    let replacements = darkmatter::user_events::migration::replacement(expected_code).unwrap();
    assert!(replacements.classifications.iter().any(|code| entries.contains(&format!("({code})"))), "{stderr}");
    if case == "10-sequence-missing-prompt" {
        assert!(stderr.contains("task build (sequence[1])"), "{stderr}");
        assert!(!stderr.contains("not checked:"), "real preflight retains only errors and warnings: {stderr}");
        assert!(compact(&stderr).contains("Therunstoppedat:promptfile`./missing-step.md`couldnotberesolved"), "{stderr}");
    }
    insta::assert_snapshot!(format!("{case}-live"), normalize(&stderr, &fixture));
}

#[test]
fn corpus_01_undeclared_property() {
    assert_case("01-undeclared-property", &[
        ("doc.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/01-undeclared-property/doc.md")),
    ], "dm.expression.undeclared_property", true);
}

#[test]
fn undeclared_property_dry_run_json_preserves_the_published_escapes() {
    let fixture = fixture(&[("doc_under.md", "---\nagent: goose\nname_key: \"{{ nmae }}\"\n---\nOkay.\n")]);
    let machine = invoke(&fixture, "compose", "doc_under.md", &["--dry-run", "--json"]);
    assert_eq!(machine.status.code(), Some(1), "{}", text(&machine.stderr));
    assert!(machine.stderr.is_empty(), "{}", text(&machine.stderr));
    assert_eq!(launches(&fixture), 0);
    let envelope: Value = serde_json::from_slice(&machine.stdout).unwrap();
    let diagnostics = envelope["diagnostics"].as_array().unwrap();
    let [warning] = diagnostics.as_slice() else { panic!("{envelope:#}") };
    assert_eq!(warning["code"], "interpolate/undefined-untyped", "{warning:#}");
    let message = warning["message"].as_str().unwrap();
    assert!(message.contains("no value at run time"), "{message}");
    assert_eq!(warning["detail"]["name"], "nmae");
    assert_eq!(warning["location"]["line"], 3);
    assert_eq!(warning["detail"]["site"], "interpolation");
}

#[test]
fn corpus_02_expression_parse_error() {
    assert_case("02-expression-parse-error", &[
        ("doc.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/02-expression-parse-error/doc.md")),
    ], "dm.expression.parse_failure", false);
}

#[test]
fn inline_warning_keeps_the_entry_launch_and_preview_contract() {
    let source = include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/13-inline-undeclared-property/doc.md");
    let fixture = fixture(&[("doc.md", source)]);
    let live = invoke(&fixture, "inline-compose", "doc.md", &[]);
    let stderr = text(&live.stderr);
    assert_eq!(live.status.code(), Some(1), "the fake provider leaves the body unchanged: {stderr}");
    assert_eq!(launches(&fixture), 1, "the warning permits dispatch");
    assert_eq!(stderr.matches("■ Warning: Undefined Variable: nmae (interpolate/undefined-untyped)").count(), 1, "{stderr}");
    assert_eq!(crate::common::marks(&stderr, "doc.md:4", source), 1, "{stderr}");
    assert_eq!(fs::read_to_string(fixture.cwd().join("doc.md")).unwrap(), source);

    let human = invoke(&fixture, "inline-compose", "doc.md", &["--dry-run"]);
    let machine = invoke(&fixture, "inline-compose", "doc.md", &["--dry-run", "--json"]);
    assert_eq!(human.status.code(), Some(1), "{}", text(&human.stderr));
    assert_eq!(machine.status.code(), Some(1), "{}", text(&machine.stderr));
    assert!(machine.stderr.is_empty(), "{}", text(&machine.stderr));
    let envelope: Value = serde_json::from_slice(&machine.stdout).unwrap();
    let records = envelope["diagnostics"].as_array().unwrap();
    let [warning] = records.as_slice() else { panic!("{envelope:#}") };
    assert_eq!(warning["code"], "interpolate/undefined-untyped");
    assert_eq!(warning["severity"], "warn");
    assert_eq!(warning["location"]["line"], 4);
    parity(records, &text(&human.stderr));
    let preview = text(&human.stdout);
    let sent = fs::read_to_string(fixture.cwd().join("launches/launch-1.txt")).unwrap();
    assert!(!preview.trim().is_empty());
    assert!(sent.contains(preview.trim()), "{sent}");
    assert_eq!(launches(&fixture), 1, "passive routes never dispatch");
    assert_eq!(fs::read_to_string(fixture.cwd().join("doc.md")).unwrap(), source);
    assert!(!fixture.audio_spool().exists());
}

#[test]
fn corpus_03_missing_file_transclusion() {
    assert_case("03-missing-file-transclusion", &[
        ("doc.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/03-missing-file-transclusion/doc.md")),
    ], "dm.reference.missing_transclusion", false);
}

#[test]
fn corpus_04_missing_prologue() {
    assert_case("04-missing-prologue", &[
        ("doc.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/04-missing-prologue/doc.md")),
    ], "dm.reference.missing_transclusion", false);
}

#[test]
fn corpus_05_frontmatter_yaml_syntax() {
    assert_case("05-frontmatter-yaml-syntax", &[
        ("doc.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/05-frontmatter-yaml-syntax/doc.md")),
    ], "dm.frontmatter.yaml_parse", false);
}

#[test]
fn corpus_06_unterminated_block() {
    assert_case("06-unterminated-block", &[
        ("doc.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/06-unterminated-block/doc.md")),
    ], "dm.directive.parse_failure", false);
}

#[test]
fn corpus_07_invalid_block_condition() {
    assert_case("07-invalid-block-condition", &[
        ("doc.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/07-invalid-block-condition/doc.md")),
    ], "dm.expression.parse_failure", false);
}

/// The shared corpus declares `topic: string(required)` for `md compose`. A
/// Claudine prompt collects a missing required property at launch only when it
/// is also `eager`, so these cases declare it eager to keep the launch verdict
/// they render.
fn eager_topic(document: &str) -> String {
    let eager = document.replace("topic: string(required)", "topic: string(required; eager)");
    assert_ne!(eager, document, "the corpus document declares `topic: string(required)`");
    eager
}

#[test]
fn corpus_08_required_input_missing() {
    let doc = eager_topic(include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/08-required-input-missing/doc.md"));
    assert_case("08-required-input-missing", &[("doc.md", doc.as_str())], "composition.missing_properties", false);
}

#[test]
fn corpus_09_schema_type_mismatch() {
    assert_case("09-schema-type-mismatch", &[
        ("doc.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/09-schema-type-mismatch/doc.md")),
    ], "composition.optional_dropped", true);
}

#[test]
fn corpus_10_sequence_missing_prompt() {
    assert_case("10-sequence-missing-prompt", &[
        ("seq.yaml", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/10-sequence-missing-prompt/seq.yaml")),
        ("plan.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/10-sequence-missing-prompt/plan.md")),
    ], "dm.reference.missing_document", false);
}

#[test]
fn corpus_11_sequence_with_key_typo() {
    let write = eager_topic(include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/11-sequence-with-key-typo/write.md"));
    assert_case("11-sequence-with-key-typo", &[
        ("seq.yaml", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/11-sequence-with-key-typo/seq.yaml")),
        ("write.md", write.as_str()),
    ], "composition.missing_properties", false);
}

#[test]
fn corpus_12_sequence_step_missing_name() {
    assert_case("12-sequence-step-missing-name", &[
        ("seq.yaml", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/12-sequence-step-missing-name/seq.yaml")),
        ("plan.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/12-sequence-step-missing-name/plan.md")),
    ], "composition.failed", false);
}

#[test]
fn normalization_joins_wrapped_paths_without_changing_source_lines() {
    let aliases = vec![(r"C:\Temp\corpus\cwd".to_string(), "[ROOT]/cwd")];
    let rendered = "■ Warning (dm.x)\n┃ at C:\\Temp\\cor\n┃ pus\\cwd\\doc.md:5 is undeclared\n┃\n┃ 5 │ Hello {{ nmae }}.\n┃   │       ^\n";
    assert_eq!(join_aliased_paragraphs(&replace_aliases(rendered, &aliases)),
        "■ Warning (dm.x)\n┃ at [ROOT]/cwd\\doc.md:5 is undeclared\n┃\n┃ 5 │ Hello {{ nmae }}.\n┃   │       ^\n");
}

#[test]
fn corpus_10_sequence_missing_prompt_live() {
    assert_sequence_live("10-sequence-missing-prompt", &[
        ("seq.yaml", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/10-sequence-missing-prompt/seq.yaml")),
        ("plan.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/10-sequence-missing-prompt/plan.md")),
    ], "dm.reference.missing_document");
}

#[test]
fn corpus_11_sequence_with_key_typo_live() {
    let write = eager_topic(include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/11-sequence-with-key-typo/write.md"));
    assert_sequence_live("11-sequence-with-key-typo", &[
        ("seq.yaml", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/11-sequence-with-key-typo/seq.yaml")),
        ("write.md", write.as_str()),
    ], "dm.schema.missing_required");
}

#[test]
fn corpus_12_sequence_step_missing_name_live() {
    assert_sequence_live("12-sequence-step-missing-name", &[
        ("seq.yaml", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/12-sequence-step-missing-name/seq.yaml")),
        ("plan.md", include_str!("../../../../darkmatter/lib/tests/fixtures/error_renderer_corpus/12-sequence-step-missing-name/plan.md")),
    ], "composition.failed");
}
