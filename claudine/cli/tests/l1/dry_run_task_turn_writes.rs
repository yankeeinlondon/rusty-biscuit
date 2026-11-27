//! Writes a real run makes before a later read that the dry run never makes:
//! a frontmatter verb in the root's `initialize` rewriting the invocation
//! document itself (R5-F1.5) or another existing file (R5-F1.1), and an
//! earlier sequence task's file writes, seen at a later task's turn
//! (R5-F3).
//!
//! Each case pairs a dry run with the real run of an independent copy of the
//! fixture: where the write reaches what the reader reads, the dry run
//! leaves the dependent check unchecked and the real run launches; where it
//! writes an unrelated file, both refuse. A reader the real run judges
//! before the write (the sequence pre-flight, Phase 1c, a reader before its
//! writer) keeps its verdict in both.
//!
//! The real runs use the compiled `claudine-fake-goose`, which appends one
//! line per launch to `PROVIDER_MARKER`; no dry run launches it.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

/// What the dry run concludes.
enum Dry {
    /// Exit 0 and no error, with a `not checked` row naming each check.
    Unchecked(&'static [&'static str]),
    /// Exit 2 with exactly this error.
    Refused(&'static str),
}

/// The dry run's conclusion and the real run's exit code and launches.
struct Side {
    dry: Dry,
    real: i32,
    launched: usize,
}

const EMPTY_BODY: &str = "dm.compose.empty_body";
const MISSING_INCLUSION: &str = "dm.reference.missing_transclusion";
const BLOCK: &[&str] = &["`::block` condition"];
const COMPOSE: [&str; 2] = ["compose", "doc.md"];
const INLINE_COMPOSE: [&str; 2] = ["inline-compose", "doc.md"];
const SEQUENCE: [&str; 2] = ["sequence", "seq.md"];

fn reads(checks: &'static [&'static str]) -> Side {
    Side { dry: Dry::Unchecked(checks), real: 0, launched: 1 }
}

/// An inline prompt launches, then stops at its artifact's completion
/// check, which the fake provider does not satisfy.
fn reads_inline(checks: &'static [&'static str]) -> Side {
    Side { dry: Dry::Unchecked(checks), real: 1, launched: 1 }
}

fn refuses(code: &'static str) -> Side {
    Side { dry: Dry::Refused(code), real: 1, launched: 0 }
}

fn staged(name: &str, files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    for (path, text) in files {
        let path = fixture.cwd().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fixture
}

fn marker(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("provider-launched.txt")
}

fn launches(fixture: &CliProcessFixture) -> usize {
    fs::read_to_string(marker(fixture)).map_or(0, |log| log.lines().count())
}

fn assert_dry(code: Option<i32>, envelope: &Value, expected: &Dry) {
    let rows: Vec<(String, String, String)> = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            let text = |key: &str| row[key].as_str().unwrap_or_default().to_string();
            (text("code"), text("severity"), text("message"))
        })
        .collect();
    let errors: Vec<&str> = rows.iter().filter(|(_, severity, _)| severity == "error").map(|(code, _, _)| code.as_str()).collect();
    match expected {
        Dry::Unchecked(checks) => {
            assert_eq!(code, Some(0), "{rows:#?}");
            assert!(errors.is_empty(), "{rows:#?}");
            for check in *checks {
                assert!(
                    rows.iter().any(|(code, _, message)| code == "dm.check.not_checked" && message.contains(&format!("not checked: {check}"))),
                    "`{check}` must be unchecked: {rows:#?}"
                );
            }
        }
        Dry::Refused(expected) => {
            assert_eq!(code, Some(2), "{rows:#?}");
            assert_eq!(errors, [*expected], "{rows:#?}");
        }
    }
}

fn run_side(name: &str, files: &[(&str, String)], command: &[&str], side: &Side) {
    let dry = staged(&format!("{name}-dry"), files);
    let output = dry.command().env("PROVIDER_MARKER", marker(&dry)).args(command).args(["--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    assert_eq!(launches(&dry), 0, "a dry run launched a provider");
    assert_dry(output.status.code(), &envelope, &side.dry);

    let real = staged(&format!("{name}-real"), files);
    let output = real.command().env("PROVIDER_MARKER", marker(&real)).args(command).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(side.real), "{stderr}");
    assert_eq!(launches(&real), side.launched, "{stderr}");
}

/// One module per case, with a `#[test]` for the write that reaches the
/// reader and one for the write to an unrelated file.
macro_rules! paired {
    ($($name:ident: $files:expr, $command:expr, matching: $matching:expr, unrelated: $unrelated:expr;)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn matching() {
                run_side(concat!("turn-writes-", stringify!($name)), &$files(true), &$command, &$matching);
            }

            #[test]
            fn unrelated() {
                run_side(concat!("turn-writes-unrelated-", stringify!($name)), &$files(false), &$command, &$unrelated);
            }
        }
    )*};
}

/// A case whose verdict is the same in both runs whatever is written.
macro_rules! single {
    ($($name:ident: $files:expr, $command:expr, $side:expr;)*) => {$(
        #[test]
        fn $name() {
            run_side(concat!("turn-writes-", stringify!($name)), &$files, &$command, &$side);
        }
    )*};
}

const READY_BLOCK: &str = "::block when=\"ready\"\nRead.\n::end-block\n";
const INLINE_READY: &str = "prompt: \"::block when=\\\"ready\\\"\\nRead.\\n::end-block\\n\"\n";
const FACTS_READY_BLOCK: &str = "::block when=\"frontmatter('gen/facts.md').ready\"\nRead.\n::end-block\n";
const INLINE_FACTS_READY: &str = "prompt: \"::block when=\\\"frontmatter('gen/facts.md').ready\\\"\\nRead.\\n::end-block\\n\"\n";
const FACTS: &str = "---\nready: false\n---\nFacts.\n";

/// The invocation document `doc.md` (`own` frontmatter, then `body`),
/// whose `initialize` sets `ready` in itself, or in `other.md`.
fn self_ready(own: &'static str, body: &'static str) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { "doc.md" } else { "other.md" };
        vec![
            ("doc.md", format!("---\nagent: goose\nready: false\n{own}initialize:\n  - set_frontmatter: [{target}, ready, true]\n---\n\n{body}")),
            ("other.md", "---\nready: false\n---\n".to_string()),
        ]
    }
}

/// [`self_ready`] with `ready` merged into the document by `operand`.
fn self_merge(operand: &'static str) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { "doc.md" } else { "other.md" };
        vec![
            (
                "doc.md",
                format!(
                    "---\nagent: goose\nready: false\npatch:\n  ready: true\ninitialize:\n  - merge_frontmatter: [{target}, \"{operand}\"]\n---\n\n{READY_BLOCK}"
                ),
            ),
            ("other.md", "---\nready: false\n---\n".to_string()),
        ]
    }
}

/// The invocation document's `initialize` writes the destination `dest`
/// into itself (or into `other.md`), then ensures `{{ dest }}`; the body
/// includes `gen/facts.md`.
fn self_destination(matching: bool) -> Vec<(&'static str, String)> {
    let target = if matching { "doc.md" } else { "other.md" };
    vec![
        (
            "doc.md",
            format!(
                "---\nagent: goose\ndest: elsewhere/facts.md\ninitialize:\n  - set_frontmatter: [{target}, dest, gen/facts.md]\n  - ensure_file: [\"{{{{ dest }}}}\", \"Facts.\"]\n---\n\n::file ./gen/facts.md\n"
            ),
        ),
        ("other.md", "---\ndest: elsewhere/facts.md\n---\n".to_string()),
    ]
}

/// The root's `initialize` sets `ready` in the existing `gen/facts.md` (or
/// in `gen/other.md`), which the `reader` composition reads.
fn facts_ready(document: impl Fn(&str) -> Vec<(&'static str, String)>) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { "gen/facts.md" } else { "gen/other.md" };
        let mut files = document(&format!("initialize:\n  - set_frontmatter: [{target}, ready, true]\n"));
        files.push(("gen/facts.md", FACTS.to_string()));
        files.push(("gen/other.md", FACTS.to_string()));
        files
    }
}

paired! {
    // R5-F1.5: a frontmatter write to the invocation document itself.
    a_compose_reading_a_value_its_initializer_rewrites_is_not_checked: self_ready("", READY_BLOCK), COMPOSE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
    an_inline_compose_reading_a_value_its_initializer_rewrites_is_not_checked: self_ready(INLINE_READY, ""), INLINE_COMPOSE,
        matching: reads_inline(&[]), unrelated: refuses(EMPTY_BODY);
    a_literal_merge_into_the_document_itself_leaves_its_keys_unchecked: self_merge("{{ {ready: true} }}"), COMPOSE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
    // A merged value names its keys only when it runs: any value the
    // document reads may change, so neither its inputs nor its preview is
    // judged.
    a_merge_of_a_value_into_the_document_itself_leaves_it_unchecked: self_merge("{{ patch }}"), COMPOSE,
        matching: reads(&["inputs", "preview"]), unrelated: refuses(EMPTY_BODY);
    a_destination_written_into_the_document_itself_is_not_resolved_from_its_old_value: self_destination, COMPOSE,
        matching: reads(&["transclusion"]), unrelated: refuses(MISSING_INCLUSION);
    // R5-F1.1: a frontmatter rewrite of another existing file, read through
    // a page block on each route.
    a_compose_reading_a_rewritten_document_is_not_checked:
        facts_ready(|init| vec![("doc.md", format!("---\nagent: goose\n{init}---\n\n{FACTS_READY_BLOCK}"))]), COMPOSE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
    an_inline_compose_reading_a_rewritten_document_is_not_checked:
        facts_ready(|init| vec![("doc.md", format!("---\nagent: goose\n{init}{INLINE_FACTS_READY}---\n"))]), INLINE_COMPOSE,
        matching: reads_inline(BLOCK), unrelated: refuses(EMPTY_BODY);
    a_sequence_prompt_reading_a_rewritten_document_is_not_checked:
        facts_ready(|init| vec![
            ("seq.md", format!("---\nagent: goose\n{init}sequence:\n  - name: reader\n    prompt: reader.md\n---\n")),
            ("reader.md", FACTS_READY_BLOCK.to_string()),
        ]), SEQUENCE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
}

single! {
    // R5-F1.5: a sequence's root body step is probed by Phase 1c before
    // the rewrite reaches it, so both runs stop there.
    a_root_body_reading_a_value_its_initializer_rewrites_stops_at_the_probe: vec![
        ("seq.md", "---\nagent: goose\nready: false\ninitialize:\n  - set_frontmatter: [seq.md, ready, true]\nsequence:\n  - name: body\n---\n\n::block when=\"ready\"\nRead.\n::end-block\n".to_string()),
    ], SEQUENCE, refuses(EMPTY_BODY);
}

/// A sequence whose `writer` task runs `side_effect` (writing `file` when
/// `matching`, else `gen/other.md`) before a `reader` task running
/// `reader.md`; `extra` files sit beside it.
fn writer_then_reader(
    action: &'static str,
    operand: &'static str,
    file: &'static str,
    reader: &'static str,
    extra: &'static [(&'static str, &'static str)],
) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { file } else { "gen/other.md" };
        let mut files = vec![
            (
                "seq.md",
                format!(
                    "---\nagent: goose\nsequence:\n  - name: writer\n    side_effect:\n      {action}: [{target}, {operand}]\n  - name: reader\n    prompt: reader.md\n---\n"
                ),
            ),
            ("reader.md", reader.to_string()),
        ];
        files.extend(extra.iter().map(|(path, text)| (*path, (*text).to_string())));
        files
    }
}

const EXISTS_BLOCK: &str = "::block when=\"file_exists('gen/facts.md')\"\nRead.\n::end-block\n";
const BODY_BLOCK: &str = "::block when=\"!markdown_body_empty('gen/facts.md')\"\nRead.\n::end-block\n";
const ROWS_BLOCK: &str = "::block when=\"length(load_data('gen/rows.jsonl')) > 0\"\nRead.\n::end-block\n";
const BLANK: &[(&str, &str)] = &[("gen/facts.md", ""), ("gen/other.md", "")];
const BLANK_ROWS: &[(&str, &str)] = &[("gen/rows.jsonl", ""), ("gen/other.md", "")];
const FACTS_FILES: &[(&str, &str)] = &[("gen/facts.md", FACTS), ("gen/other.md", FACTS)];

/// R5-F3.3: the reader's `ready` is a `with:` value reading the file.
fn writer_then_with(inline: bool) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { "gen/facts.md" } else { "gen/other.md" };
        let reader = if inline { format!("---\n{INLINE_READY}---\n") } else { READY_BLOCK.to_string() };
        vec![
            (
                "seq.md",
                format!(
                    "---\nagent: goose\nsequence:\n  - name: writer\n    side_effect:\n      ensure_file: [{target}, Generated]\n  - name: reader\n    prompt: reader.md\n    with:\n      ready: \"{{{{ file_exists('gen/facts.md') }}}}\"\n---\n"
                ),
            ),
            ("reader.md", reader),
        ]
    }
}

paired! {
    // R5-F3.1: each writer before the reader that reads what it writes.
    an_earlier_ensured_file_leaves_a_later_existence_check_unchecked:
        writer_then_reader("ensure_file", "Generated", "gen/facts.md", EXISTS_BLOCK, &[]), SEQUENCE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
    an_earlier_append_leaves_a_later_body_check_unchecked:
        writer_then_reader("append_line", "Generated", "gen/facts.md", BODY_BLOCK, BLANK), SEQUENCE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
    an_earlier_record_leaves_a_later_data_check_unchecked:
        writer_then_reader("append_jsonl", "\"{{ {name: 'x'} }}\"", "gen/rows.jsonl", ROWS_BLOCK, BLANK_ROWS), SEQUENCE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
    an_earlier_frontmatter_rewrite_leaves_a_later_frontmatter_check_unchecked:
        writer_then_reader("set_frontmatter", "ready, true", "gen/facts.md", FACTS_READY_BLOCK, FACTS_FILES), SEQUENCE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
    // R5-F3.3: the later input binding and both preview modes.
    an_earlier_write_leaves_a_later_with_value_unchecked: writer_then_with(false), SEQUENCE,
        matching: reads(&[]), unrelated: refuses(EMPTY_BODY);
    an_earlier_write_leaves_a_later_inline_prompt_unchecked: writer_then_with(true), SEQUENCE,
        matching: reads_inline(&[]), unrelated: refuses(EMPTY_BODY);
    // R5-F3.5: the file exists before the run, so pre-flight finds it; its
    // content is the reader's turn's.
    an_earlier_append_leaves_a_later_inclusion_unchecked:
        writer_then_reader("append_line", "Generated", "gen/facts.md", "::file ./gen/facts.md\n", BLANK), SEQUENCE,
        matching: reads(&["transclusion"]), unrelated: refuses(EMPTY_BODY);
}

single! {
    // R5-F3.2: the sequence pre-flight resolves a static inclusion before
    // any task runs.
    an_earlier_write_does_not_create_an_inclusion_before_preflight:
        writer_then_reader("ensure_file", "Generated", "gen/facts.md", "::file ./gen/facts.md\n", &[])(true), SEQUENCE,
        refuses(MISSING_INCLUSION);
    // R5-F3.2: a prompt's own `initialize` does not rescue its own
    // expression-only prompt.
    a_prompts_own_writer_does_not_rescue_its_expression_only_prompt: vec![
        ("seq.md", "---\nagent: goose\nsequence:\n  - name: reader\n    prompt: reader.md\n---\n".to_string()),
        ("reader.md", format!("---\ninitialize:\n  - ensure_file: [gen/facts.md, Generated]\n---\n\n{EXISTS_BLOCK}")),
    ], SEQUENCE, refuses(EMPTY_BODY);
    // R5-F3.4: a reader before its writer keeps its proven verdict.
    a_reader_before_its_writer_keeps_its_verdict: vec![
        ("seq.md", "---\nagent: goose\nsequence:\n  - name: reader\n    prompt: reader.md\n  - name: writer\n    side_effect:\n      ensure_file: [gen/facts.md, Generated]\n---\n".to_string()),
        ("reader.md", EXISTS_BLOCK.to_string()),
    ], SEQUENCE, refuses(EMPTY_BODY);
}
