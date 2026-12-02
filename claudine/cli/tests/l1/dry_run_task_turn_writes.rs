//! Writes a real run makes before a later read that the dry run never makes:
//! a frontmatter verb in the root's `initialize` rewriting the invocation
//! document itself (R5-F1.5) or another existing file (R5-F1.1), an
//! earlier sequence task's file writes, seen at a later task's turn
//! (R5-F3), and the lifecycle events of the root and of every container
//! (R6-F1): the root's `start` before task one, a container's entry events
//! before its children, and all its events before the task after it. A
//! file-dependent `with:` value bound more than once, in one task or in
//! several, is each binding's own late value (R6-F2). A structural
//! field the invocation document rewrites in itself (`prologue`,
//! `epilogue`, an inline `prompt`, `ignore_invalid`, `interactive`) is the
//! reread's; one decided before `initialize` (`agent`, `model`, `$schema`,
//! a root `sequence:`) keeps its old verdict in both runs (R6-F3).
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
    /// Exit 2 with exactly these errors, in report order.
    RefusedEach(&'static [&'static str]),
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
const SEQUENCE: [&str; 2] = ["sequence", "seq.yaml"];
const MARKDOWN_SEQUENCE: [&str; 2] = ["sequence", "seq.md"];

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

/// The fixture holding `files`, with the fake provider installed as
/// `goose`, and as `opencode` too when a file names that agent.
fn staged(name: &str, files: &[(&str, String)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    let opencode = files.iter().any(|(_, text)| text.contains("agent: opencode"));
    for provider in ["goose"].into_iter().chain(opencode.then_some("opencode")) {
        fixture.install_fake_provider(provider);
    }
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
        Dry::RefusedEach(expected) => {
            assert_eq!(code, Some(2), "{rows:#?}");
            assert_eq!(errors, *expected, "{rows:#?}");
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
            ("seq.yaml", format!("kind: sequence\nagent: goose\n{init}sequence:\n  - name: reader\n    prompt: reader.md\n")),
            ("reader.md", FACTS_READY_BLOCK.to_string()),
        ]), SEQUENCE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
}

single! {
    // R5-F1.5: a sequence's root body step is probed by Phase 1c before
    // the rewrite reaches it, so both runs stop there.
    a_root_body_reading_a_value_its_initializer_rewrites_stops_at_the_probe: [
        ("seq.md", "---\nagent: goose\nready: false\ninitialize:\n  - set_frontmatter: [seq.md, ready, true]\nsequence:\n  - name: body\n---\n\n::block when=\"ready\"\nRead.\n::end-block\n".to_string()),
    ], MARKDOWN_SEQUENCE, refuses(EMPTY_BODY);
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
                "seq.yaml",
                format!(
                    "kind: sequence\nagent: goose\nsequence:\n  - name: writer\n    side_effect:\n      {action}: [{target}, {operand}]\n  - name: reader\n    prompt: reader.md\n"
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
                "seq.yaml",
                format!(
                    "kind: sequence\nagent: goose\nsequence:\n  - name: writer\n    side_effect:\n      ensure_file: [{target}, Generated]\n  - name: reader\n    prompt: reader.md\n    with:\n      ready: \"{{{{ file_exists('gen/facts.md') }}}}\"\n"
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
    a_prompts_own_writer_does_not_rescue_its_expression_only_prompt: [
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: reader\n    prompt: reader.md\n".to_string()),
        ("reader.md", format!("---\ninitialize:\n  - ensure_file: [gen/facts.md, Generated]\n---\n\n{EXISTS_BLOCK}")),
    ], SEQUENCE, refuses(EMPTY_BODY);
    // R5-F3.4: a reader before its writer keeps its proven verdict.
    a_reader_before_its_writer_keeps_its_verdict: [
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: reader\n    prompt: reader.md\n  - name: writer\n    side_effect:\n      ensure_file: [gen/facts.md, Generated]\n".to_string()),
        ("reader.md", EXISTS_BLOCK.to_string()),
    ], SEQUENCE, refuses(EMPTY_BODY);
}

/// Where a container sits: an inline list or group on its task, or the
/// file each other route reads it from.
#[derive(Clone, Copy)]
enum Container {
    InlineList,
    SequenceFile,
    TaskSequence,
    InlineGroup,
    GroupFile,
    TaskGroup,
    Catalog,
}

/// A container `box` whose `event` (or, for `loop`, its loop gate) ensures `gen/facts.md` (or, unless
/// `matching`, `gen/other.md`). With `inside`, its one child is the
/// `reader` task running `reader.md`; otherwise its child writes an
/// unrelated file and `reader` is the sibling after it.
fn container_event(container: Container, event: &'static str, inside: bool) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { "gen/facts.md" } else { "gen/other.md" };
        let stack = format!("[{{ ensure_file: [{target}, Generated] }}]");
        // A one-pass loop runs its gate once, after the pass.
        let events = if event == "loop" { format!("loop: {{ until: \"true\", max: 1, gate: {stack} }}") } else { format!("{event}: {stack}") };
        let children = if inside {
            "[{ name: reader, prompt: reader.md }]"
        } else {
            "[{ name: inner, side_effect: { ensure_file: [gen/inner.md, Inner] } }]"
        };
        let (task, file) = match container {
            Container::InlineList => (format!("sequence: {children}\n    {events}"), None),
            Container::SequenceFile => ("sequence: child.yaml".to_string(), Some(("child.yaml", format!("sequence: {children}\n{events}\n")))),
            Container::TaskSequence => {
                ("task: box.yaml".to_string(), Some(("box.yaml", format!("kind: task\nsequence: {children}\n{events}\n"))))
            }
            Container::InlineGroup => (format!("group:\n      tasks: {children}\n      {events}"), None),
            Container::GroupFile => ("group: g.yaml".to_string(), Some(("g.yaml", format!("kind: group\ntasks: {children}\n{events}\n")))),
            Container::TaskGroup => {
                ("task: box.yaml".to_string(), Some(("box.yaml", format!("kind: task\ngroup:\n  tasks: {children}\n  {events}\n"))))
            }
            Container::Catalog => (
                "group: g@catalog.yaml".to_string(),
                Some(("catalog.yaml", format!("kind: group-catalog\ngroups:\n  - name: g\n    tasks: {children}\n    {events}\n"))),
            ),
        };
        let sibling = if inside { "" } else { "  - name: reader\n    prompt: reader.md\n" };
        let mut files = vec![
            ("seq.yaml", format!("kind: sequence\nagent: goose\nsequence:\n  - name: box\n    {task}\n{sibling}")),
            ("reader.md", EXISTS_BLOCK.to_string()),
        ];
        files.extend(file);
        files
    }
}

/// The root's `event` ensures `gen/facts.md` (or `gen/other.md`) before or
/// after the one task, which runs `reader` as `reader.md`.
fn root_event(event: &'static str, reader: &'static str) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { "gen/facts.md" } else { "gen/other.md" };
        vec![
            (
                "seq.yaml",
                format!("kind: sequence\nagent: goose\n{event}: [{{ ensure_file: [{target}, Generated] }}]\nsequence:\n  - name: reader\n    prompt: reader.md\n"),
            ),
            ("reader.md", reader.to_string()),
        ]
    }
}

paired! {
    // R6-F1.1: the root's `start` fires before task one, and its
    // `initialize` before every read.
    a_root_start_write_leaves_the_first_reader_unchecked: root_event("start", EXISTS_BLOCK), SEQUENCE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
    a_root_initialize_write_leaves_the_first_reader_unchecked: root_event("initialize", EXISTS_BLOCK), SEQUENCE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
}

single! {
    // R6-F1.1: the root's completion events fire after its tasks.
    a_root_success_write_does_not_reach_its_reader: root_event("success", EXISTS_BLOCK)(true), SEQUENCE, refuses(EMPTY_BODY);
    a_root_finalize_write_does_not_reach_its_reader: root_event("finalize", EXISTS_BLOCK)(true), SEQUENCE, refuses(EMPTY_BODY);
    // R6-F1.1: the sequence pre-flight resolves a static inclusion before
    // the root's `start`.
    a_root_start_write_does_not_create_an_inclusion_before_preflight:
        root_event("start", "::file ./gen/facts.md\n")(true), SEQUENCE, refuses(MISSING_INCLUSION);
}

/// R6-F1.2/.3: each event of each container, read by the sibling after it.
macro_rules! following_sibling {
    ($($name:ident: $container:expr;)*) => {$(
        mod $name {
            use super::*;

            paired! {
                initialize: container_event($container, "initialize", false), SEQUENCE,
                    matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
                start: container_event($container, "start", false), SEQUENCE,
                    matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
                success: container_event($container, "success", false), SEQUENCE,
                    matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
                finalize: container_event($container, "finalize", false), SEQUENCE,
                    matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
            }
        }
    )*};
}

/// A looping container's gate fires after its pass, before the sibling.
macro_rules! loop_gate {
    ($($name:ident: $container:expr;)*) => {$(
        mod $name {
            use super::*;

            paired! {
                gate: container_event($container, "loop", false), SEQUENCE,
                    matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
            }
        }
    )*};
}

following_sibling! {
    an_inline_list_s_events_reach_the_following_sibling: Container::InlineList;
    a_sequence_file_s_events_reach_the_following_sibling: Container::SequenceFile;
    a_task_file_sequence_s_events_reach_the_following_sibling: Container::TaskSequence;
    an_inline_group_s_events_reach_the_following_sibling: Container::InlineGroup;
    a_group_file_s_events_reach_the_following_sibling: Container::GroupFile;
    a_task_file_group_s_events_reach_the_following_sibling: Container::TaskGroup;
    a_catalog_entry_s_events_reach_the_following_sibling: Container::Catalog;
}

loop_gate! {
    an_inline_list_s_loop_gate_reaches_the_following_sibling: Container::InlineList;
    an_inline_group_s_loop_gate_reaches_the_following_sibling: Container::InlineGroup;
}

/// R6-F1.4: a child reads its container's entry events, never its
/// completion events.
macro_rules! child_turn {
    ($($name:ident: $container:expr;)*) => {$(
        mod $name {
            use super::*;

            paired! {
                initialize: container_event($container, "initialize", true), SEQUENCE,
                    matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
                start: container_event($container, "start", true), SEQUENCE,
                    matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
            }

            single! {
                success: container_event($container, "success", true)(true), SEQUENCE, refuses(EMPTY_BODY);
                finalize: container_event($container, "finalize", true)(true), SEQUENCE, refuses(EMPTY_BODY);
            }
        }
    )*};
}

child_turn! {
    a_child_of_an_inline_list_reads_its_entry_events: Container::InlineList;
    a_child_of_a_sequence_file_reads_its_entry_events: Container::SequenceFile;
    a_child_of_a_task_file_sequence_reads_its_entry_events: Container::TaskSequence;
    a_leg_of_an_inline_group_reads_its_entry_events: Container::InlineGroup;
    a_leg_of_a_group_file_reads_its_entry_events: Container::GroupFile;
    a_leg_of_a_task_file_group_reads_its_entry_events: Container::TaskGroup;
    a_leg_of_a_catalog_entry_reads_its_entry_events: Container::Catalog;
}

/// [`container_event`]'s matching files with the child's `reader.md`
/// including `gen/facts.md` statically.
fn entry_write_then_static_inclusion(container: Container, event: &'static str) -> Vec<(&'static str, String)> {
    let mut files = container_event(container, event, true)(true);
    for (path, text) in &mut files {
        if *path == "reader.md" {
            *text = "::file ./gen/facts.md\n".to_string();
        }
    }
    files
}

single! {
    // R6-F1.5: the sequence pre-flight resolves a child's static inclusion
    // before its container's entry events run.
    a_nested_lists_start_write_does_not_create_an_inclusion_before_preflight:
        entry_write_then_static_inclusion(Container::InlineList, "start"), SEQUENCE, refuses(MISSING_INCLUSION);
    a_groups_initialize_write_does_not_create_an_inclusion_before_preflight:
        entry_write_then_static_inclusion(Container::InlineGroup, "initialize"), SEQUENCE, refuses(MISSING_INCLUSION);
}

/// R6-F1.5: a writer task inside a container, or a prompt's own `success`,
/// reaches the reader after it.
fn inner_writer(container: &'static str) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { "gen/facts.md" } else { "gen/other.md" };
        let writer = format!("[{{ name: writer, side_effect: {{ ensure_file: [{target}, Generated] }} }}]");
        let task = match container {
            "group" => format!("group:\n      tasks: {writer}"),
            _ => format!("sequence: {writer}"),
        };
        vec![
            ("seq.yaml", format!("kind: sequence\nagent: goose\nsequence:\n  - name: box\n    {task}\n  - name: reader\n    prompt: reader.md\n")),
            ("reader.md", EXISTS_BLOCK.to_string()),
        ]
    }
}

fn prompt_success_writer(matching: bool) -> Vec<(&'static str, String)> {
    let target = if matching { "gen/facts.md" } else { "gen/other.md" };
    vec![
        ("seq.yaml", "kind: sequence\nagent: goose\nsequence:\n  - name: writer\n    prompt: writer.md\n  - name: reader\n    prompt: reader.md\n".to_string()),
        ("writer.md", format!("---\nsuccess: [{{ ensure_file: [{target}, Generated] }}]\n---\nWrite.\n")),
        ("reader.md", EXISTS_BLOCK.to_string()),
    ]
}

paired! {
    a_writer_inside_a_nested_sequence_reaches_the_following_sibling: inner_writer("sequence"), SEQUENCE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
    a_writer_inside_a_group_reaches_the_following_sibling: inner_writer("group"), SEQUENCE,
        matching: reads(BLOCK), unrelated: refuses(EMPTY_BODY);
    a_prompts_success_write_reaches_the_following_sibling: prompt_success_writer, SEQUENCE,
        matching: Side { dry: Dry::Unchecked(BLOCK), real: 0, launched: 2 },
        unrelated: Side { dry: Dry::Refused(EMPTY_BODY), real: 1, launched: 1 };
}

/// R6-F1.4: a child's `with:` binding is evaluated at its turn, after its
/// container's `start`.
fn container_start_then_with(matching: bool) -> Vec<(&'static str, String)> {
    let target = if matching { "gen/facts.md" } else { "gen/other.md" };
    vec![
        (
            "seq.yaml",
            format!(
                "kind: sequence\nagent: goose\nsequence:\n  - name: box\n    sequence:\n      - name: reader\n        prompt: reader.md\n        with:\n          ready: \"{{{{ file_exists('gen/facts.md') }}}}\"\n    start: [{{ ensure_file: [{target}, Generated] }}]\n"
            ),
        ),
        ("reader.md", READY_BLOCK.to_string()),
    ]
}

paired! {
    a_containers_start_write_leaves_a_childs_with_value_unchecked: container_start_then_with, SEQUENCE,
        matching: reads(&[]), unrelated: refuses(EMPTY_BODY);
}

/// What writes `gen/facts.md` (or, unless matching, `gen/other.md`) before
/// the readers of [`repeated`]: an earlier task, or the root's `initialize`.
#[derive(Clone, Copy, PartialEq)]
enum Writer {
    Task,
    RootInitialize,
}

/// `file_exists('gen/facts.md')` as a `with:` value, in a YAML
/// double-quoted string.
const EXISTS_VALUE: &str = "\"{{ file_exists('gen/facts.md') }}\"";
/// The same test in parentheses.
const EXISTS_IN_PARENTHESES: &str = "\"{{ (file_exists('gen/facts.md')) }}\"";
/// A test of a path no writer writes.
const OTHER_EXISTS_VALUE: &str = "\"{{ file_exists('gen/other.md') }}\"";
/// `yes` when `gen/facts.md` exists, else `no`.
const YES_IF_FACTS: &str = "\"{{ file_exists('gen/facts.md') ? 'yes' : 'no' }}\"";
/// `goose` when `gen/facts.md` exists, else a provider no one ships.
const GOOSE_IF_FACTS: &str = "\"{{ file_exists('gen/facts.md') ? 'goose' : 'nope' }}\"";

// `== true`: a value the dry run leaves as written is its authored text,
// which a bare truth test would read as true.
const TRUE_BLOCK: &str = "::block when=\"ready == true\"\nRead.\n::end-block\n";
const DONE_BLOCK: &str = "::block when=\"done == true\"\nRead.\n::end-block\n";
const YES_BLOCK: &str = "::block when=\"ready == 'yes'\"\nRead.\n::end-block\n";
const INLINE_YES: &str = "---\nprompt: \"::block when=\\\"ready == 'yes'\\\"\\nRead.\\n::end-block\\n\"\n---\n";
const ONLY_YES: &str = "---\n$schema:\n  ready: enum(yes)\n---\nRead {{ ready }}.\n";

/// One reader task: its name, its prompt file, and its `with:` entries.
type Reader = (&'static str, &'static str, &'static [(&'static str, &'static str)]);

/// R6-F2: `writer` writes `gen/facts.md` (or, unless `matching`,
/// `gen/other.md`), then each of `tasks` runs; `prompts` are the prompt
/// files. The root names `agent: goose` unless `root_agent` is false.
fn repeated(
    writer: Writer,
    root_agent: bool,
    tasks: &'static [Reader],
    prompts: &'static [(&'static str, &'static str)],
) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { "gen/facts.md" } else { "gen/other.md" };
        let mut root = String::from("kind: sequence\n");
        if root_agent {
            root.push_str("agent: goose\n");
        }
        if writer == Writer::RootInitialize {
            root.push_str(&format!("initialize: [{{ ensure_file: [{target}, Generated] }}]\n"));
        }
        root.push_str("sequence:\n");
        if writer == Writer::Task {
            root.push_str(&format!("  - name: writer\n    side_effect:\n      ensure_file: [{target}, Generated]\n"));
        }
        for (name, prompt, with) in tasks {
            let with: Vec<String> = with.iter().map(|(key, value)| format!("{key}: {value}")).collect();
            root.push_str(&format!("  - name: {name}\n    prompt: {prompt}\n    with: {{ {} }}\n", with.join(", ")));
        }
        let mut files = vec![("seq.yaml", root)];
        files.extend(prompts.iter().map(|(path, text)| (*path, (*text).to_string())));
        files
    }
}

/// Every reader bound alike: the dry run leaves each unchecked and the real
/// run launches each.
fn each_reads(checks: &'static [&'static str], launched: usize) -> Side {
    Side { dry: Dry::Unchecked(checks), real: 0, launched }
}

/// Written elsewhere: the dry run refuses each reader, and the real run
/// stops at the first.
fn each_refuses(codes: &'static [&'static str]) -> Side {
    Side { dry: Dry::RefusedEach(codes), real: 1, launched: 0 }
}

const TWO_EMPTY: &[&str] = &[EMPTY_BODY, EMPTY_BODY];
const READY: &[(&str, &str)] = &[("ready", EXISTS_VALUE)];
const READY_YES: &[(&str, &str)] = &[("ready", YES_IF_FACTS)];
const SAME_PROMPT: &[Reader] = &[("first", "reader.md", READY), ("second", "reader.md", READY)];
const OTHER_PROMPT: &[Reader] = &[("first", "reader.md", READY), ("second", "reader2.md", READY)];
const RENAMED_FIELD: &[Reader] = &[("first", "reader.md", READY), ("second", "done.md", &[("done", EXISTS_VALUE)])];
const IN_PARENTHESES: &[Reader] = &[("first", "reader.md", READY), ("second", "reader.md", &[("ready", EXISTS_IN_PARENTHESES)])];
const UNRELATED_SECOND: &[Reader] = &[("first", "reader.md", READY), ("second", "reader.md", &[("ready", OTHER_EXISTS_VALUE)])];
const TWO_BINDINGS: &[Reader] = &[("both", "reader.md", &[("other", EXISTS_VALUE), ("ready", EXISTS_VALUE)])];
const READERS: &[(&str, &str)] = &[("reader.md", TRUE_BLOCK), ("reader2.md", TRUE_BLOCK), ("done.md", DONE_BLOCK)];
const ENUM_READERS: &[Reader] = &[("first", "only_yes.md", READY_YES), ("second", "only_yes.md", READY_YES)];
const YES_READERS: &[Reader] = &[("first", "yes.md", READY_YES), ("second", "yes.md", READY_YES)];
const INLINE_YES_READERS: &[Reader] = &[("first", "inline_yes.md", READY_YES), ("second", "inline_yes.md", READY_YES)];
const YES_PROMPTS: &[(&str, &str)] = &[("only_yes.md", ONLY_YES), ("yes.md", YES_BLOCK), ("inline_yes.md", INLINE_YES)];
const AGENT_READERS: &[Reader] =
    &[("first", "reader.md", &[("agent", GOOSE_IF_FACTS)]), ("second", "reader.md", &[("agent", GOOSE_IF_FACTS)])];

/// R6-F2.1–.4: each binding of a file-dependent expression, under each
/// writer, is the task's own late value.
macro_rules! repeated_bindings {
    ($($name:ident: $writer:expr;)*) => {$(
        mod $name {
            use super::*;

            paired! {
                same_prompt: repeated($writer, true, SAME_PROMPT, READERS), SEQUENCE,
                    matching: each_reads(&[], 2), unrelated: each_refuses(TWO_EMPTY);
                other_prompt: repeated($writer, true, OTHER_PROMPT, READERS), SEQUENCE,
                    matching: each_reads(&[], 2), unrelated: each_refuses(TWO_EMPTY);
                renamed_field: repeated($writer, true, RENAMED_FIELD, READERS), SEQUENCE,
                    matching: each_reads(&[], 2), unrelated: each_refuses(TWO_EMPTY);
                in_parentheses: repeated($writer, true, IN_PARENTHESES, READERS), SEQUENCE,
                    matching: each_reads(&[], 2), unrelated: each_refuses(TWO_EMPTY);
                two_bindings_in_one_task: repeated($writer, true, TWO_BINDINGS, READERS), SEQUENCE,
                    matching: each_reads(&[], 1), unrelated: each_refuses(&[EMPTY_BODY]);
                enum_input: repeated($writer, true, ENUM_READERS, YES_PROMPTS), SEQUENCE,
                    matching: each_reads(&[], 2), unrelated: each_refuses(&[CONSTRAINT, CONSTRAINT]);
                chained_block: repeated($writer, true, YES_READERS, YES_PROMPTS), SEQUENCE,
                    matching: each_reads(&[], 2), unrelated: each_refuses(TWO_EMPTY);
                inline_block: repeated($writer, true, INLINE_YES_READERS, YES_PROMPTS), SEQUENCE,
                    matching: INLINE_SIDE, unrelated: each_refuses(TWO_EMPTY);
            }

            single! {
                // A second binding of a path no writer writes keeps its
                // settled false value: the first task launches, the second
                // refuses.
                unrelated_second_path: repeated($writer, true, UNRELATED_SECOND, READERS)(true), SEQUENCE,
                    Side { dry: Dry::Refused(EMPTY_BODY), real: 1, launched: 1 };
            }
        }
    )*};
}

const CONSTRAINT: &str = "dm.schema.constraint";
const INLINE_SIDE: Side = Side { dry: Dry::Unchecked(&[]), real: 1, launched: 1 };

repeated_bindings! {
    after_a_task_write: Writer::Task;
    after_a_root_initialize_write: Writer::RootInitialize;
}

const PLAIN: &[(&str, &str)] = &[("reader.md", "Read.\n")];
const TWO_UNKNOWN: &[&str] = &["composition.provider_unknown", "composition.provider_unknown"];

/// `GOOSE_IF_FACTS` in parentheses.
const GOOSE_IF_FACTS_IN_PARENTHESES: &str = "\"{{ (file_exists('gen/facts.md') ? 'goose' : 'nope') }}\"";
/// The expression first bound to an ordinary input, then to `agent`.
const AGENT_AFTER_INPUT: &[Reader] =
    &[("first", "reader.md", &[("choice", GOOSE_IF_FACTS)]), ("second", "reader.md", &[("agent", GOOSE_IF_FACTS)])];
/// The same, its second binding in parentheses.
const AGENT_IN_PARENTHESES_AFTER_INPUT: &[Reader] = &[
    ("first", "reader.md", &[("choice", GOOSE_IF_FACTS)]),
    ("second", "reader.md", &[("agent", GOOSE_IF_FACTS_IN_PARENTHESES)]),
];
/// The expression bound to an input, then to `agent`, in one task.
const AGENT_AFTER_INPUT_IN_ONE_TASK: &[Reader] =
    &[("both", "reader.md", &[("choice", GOOSE_IF_FACTS), ("agent", GOOSE_IF_FACTS)])];

paired! {
    // R6-F2.5: an `agent` the root's `initialize` makes readable is decided
    // at launch at each occurrence, and so is the model check that depends
    // on it.
    a_repeated_agent_after_a_root_initialize_write_is_decided_at_launch:
        repeated(Writer::RootInitialize, false, AGENT_READERS, PLAIN), SEQUENCE,
        matching: each_reads(&["provider", "model"], 2), unrelated: each_refuses(TWO_UNKNOWN);
    // R6-F2.5: the same expression bound first to an ordinary input, then
    // to `with.agent`, plain or in parentheses, in another task or the same
    // one: the `agent` binding is the launch's to decide wherever the
    // expression was evaluated before.
    an_agent_after_the_same_input_after_a_root_initialize_write_is_decided_at_launch:
        repeated(Writer::RootInitialize, true, AGENT_AFTER_INPUT, PLAIN), SEQUENCE,
        matching: each_reads(&["provider", "model"], 2), unrelated: each_refuses(&["composition.provider_unknown"]);
    an_agent_in_parentheses_after_the_same_input_is_decided_at_launch_alike:
        repeated(Writer::RootInitialize, true, AGENT_IN_PARENTHESES_AFTER_INPUT, PLAIN), SEQUENCE,
        matching: each_reads(&["provider", "model"], 2), unrelated: each_refuses(&["composition.provider_unknown"]);
    an_agent_after_the_same_input_in_one_task_is_decided_at_launch:
        repeated(Writer::RootInitialize, true, AGENT_AFTER_INPUT_IN_ONE_TASK, PLAIN), SEQUENCE,
        matching: each_reads(&["provider", "model"], 1), unrelated: each_refuses(&["composition.provider_unknown"]);
}

/// A prompt whose static inclusion is missing whatever any task writes.
const MISSING_INCLUDE: &str = "::block when=\"ready == true\"\nRead.\n::end-block\n\n::file ./missing.md\n";
const INCLUDE_READERS: &[Reader] = &[("first", "include.md", READY), ("second", "include.md", READY)];
const INCLUDE_PROMPTS: &[(&str, &str)] = &[("include.md", MISSING_INCLUDE)];

single! {
    // R6-F2.6: approval reads the bindings as they are before any task,
    // so a missing static inclusion still stops the run at pre-flight,
    // whichever task writes the file the bindings test.
    a_missing_static_inclusion_beside_repeated_bindings_refuses_before_any_task:
        repeated(Writer::Task, true, INCLUDE_READERS, INCLUDE_PROMPTS)(true), SEQUENCE,
        each_refuses(&[MISSING_INCLUSION, MISSING_INCLUSION]);
}

single! {
    // R6-F2.5: an earlier task's write comes after pre-flight, whose
    // provider selection refuses the value it reads before any task runs.
    a_repeated_agent_after_a_task_write_is_refused_before_any_task:
        repeated(Writer::Task, false, AGENT_READERS, PLAIN)(true), SEQUENCE, each_refuses(TWO_UNKNOWN);
}

/// The invocation document `doc.md`, whose missing `prologue:` or
/// `epilogue:` (`key`) its `initialize` replaces with `exists.md`, writing
/// to itself as `spelling` (or to `other.md`). An inline document's
/// `prompt` is `Read.`; `body` is the chained document's.
fn self_section(key: &'static str, spelling: &'static str, inline: bool, body: &'static str) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { spelling } else { "other.md" };
        let prompt = if inline { "prompt: Read.\n" } else { "" };
        vec![
            ("doc.md", format!("---\nagent: goose\n{key}: ./missing.md\n{prompt}initialize:\n  - set_frontmatter: [{target}, {key}, ./exists.md]\n---\n\n{body}")),
            ("exists.md", "Exists.\n".to_string()),
            ("other.md", format!("---\n{key}: ./missing.md\n---\n")),
        ]
    }
}

/// The inline invocation document `doc.md`, whose empty `prompt` its
/// `initialize` replaces with `Read.`, writing to itself as `spelling` (or
/// to `other.md`).
fn self_prompt(spelling: &'static str) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { spelling } else { "other.md" };
        vec![
            ("doc.md", format!("---\nagent: goose\nprompt: \"\"\ninitialize:\n  - set_frontmatter: [{target}, prompt, Read.]\n---\n")),
            ("other.md", "---\nprompt: \"\"\n---\n".to_string()),
        ]
    }
}

/// The invocation document `doc.md` (`own` frontmatter, then `body`),
/// whose `initialize` merges the value `patch` into itself (or into
/// `other.md`): its keys are known only when it runs.
fn self_merge_value(own: &'static str, patch: &'static str, body: &'static str) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { "doc.md" } else { "other.md" };
        vec![
            ("doc.md", format!("---\nagent: goose\n{own}patch: {patch}\ninitialize:\n  - merge_frontmatter: [{target}, \"{{{{ patch }}}}\"]\n---\n\n{body}")),
            ("exists.md", "Exists.\n".to_string()),
            ("other.md", "---\nready: false\n---\n".to_string()),
        ]
    }
}

/// The invocation document's `initialize` rewrites its own `ignore_invalid`
/// (or `other.md`'s), which decides whether its missing inclusion stops
/// the run.
fn self_ignore_invalid(matching: bool) -> Vec<(&'static str, String)> {
    let target = if matching { "doc.md" } else { "other.md" };
    vec![
        ("doc.md", format!("---\nagent: goose\nignore_invalid: false\ninitialize:\n  - set_frontmatter: [{target}, ignore_invalid, true]\n---\n\nBody.\n\n::file ./absent.md\n")),
        ("other.md", "---\nignore_invalid: false\n---\n".to_string()),
    ]
}

/// The invocation document `doc.md` for OpenCode, which needs a model when
/// it runs non-interactively and has none here: its `initialize` makes it
/// interactive, writing to itself as `spelling` (or to `other.md`). Only
/// `compose`: `inline-compose` refuses an interactive OpenCode run.
fn self_interactive(spelling: &'static str) -> impl Fn(bool) -> Vec<(&'static str, String)> {
    move |matching| {
        let target = if matching { spelling } else { "other.md" };
        vec![
            ("doc.md", format!("---\nagent: opencode\ninteractive: false\ninitialize:\n  - set_frontmatter: [{target}, interactive, true]\n---\n\nBody.\n")),
            ("other.md", "---\ninteractive: false\n---\n".to_string()),
        ]
    }
}

const MODEL_REQUIRED: &str = "composition.model_required";
const MODEL_REQUIREMENT: &[&str] = &["model requirement"];
const TRANSCLUSION: &[&str] = &["transclusion"];
const INPUTS_AND_PREVIEW: &[&str] = &["inputs", "preview"];

paired! {
    // R6-F3.1: a structural field the document rewrites in itself is the
    // run's to read, with either spelling of the document.
    a_prologue_rewritten_in_the_document_itself_is_not_checked: self_section("prologue", "doc.md", false, "Body.\n"), COMPOSE,
        matching: reads(TRANSCLUSION), unrelated: refuses(MISSING_INCLUSION);
    a_prologue_rewritten_through_a_dot_spelling_is_not_checked: self_section("prologue", "./doc.md", false, "Body.\n"), COMPOSE,
        matching: reads(TRANSCLUSION), unrelated: refuses(MISSING_INCLUSION);
    an_epilogue_rewritten_in_the_document_itself_is_not_checked: self_section("epilogue", "doc.md", false, "Body.\n"), COMPOSE,
        matching: reads(TRANSCLUSION), unrelated: refuses(MISSING_INCLUSION);
    an_inline_prologue_rewritten_in_the_document_itself_is_not_checked: self_section("prologue", "doc.md", true, ""), INLINE_COMPOSE,
        matching: reads_inline(TRANSCLUSION), unrelated: refuses(MISSING_INCLUSION);
    an_inline_epilogue_rewritten_through_a_dot_spelling_is_not_checked: self_section("epilogue", "./doc.md", true, ""), INLINE_COMPOSE,
        matching: reads_inline(TRANSCLUSION), unrelated: refuses(MISSING_INCLUSION);
    an_epilogue_rewritten_through_a_dot_spelling_is_not_checked: self_section("epilogue", "./doc.md", false, "Body.\n"), COMPOSE,
        matching: reads(TRANSCLUSION), unrelated: refuses(MISSING_INCLUSION);
    an_inline_prologue_rewritten_through_a_dot_spelling_is_not_checked: self_section("prologue", "./doc.md", true, ""), INLINE_COMPOSE,
        matching: reads_inline(TRANSCLUSION), unrelated: refuses(MISSING_INCLUSION);
    an_inline_epilogue_rewritten_in_the_document_itself_is_not_checked: self_section("epilogue", "doc.md", true, ""), INLINE_COMPOSE,
        matching: reads_inline(TRANSCLUSION), unrelated: refuses(MISSING_INCLUSION);
    // R6-F3.2: the inline prompt itself, with either spelling.
    an_inline_prompt_rewritten_in_the_document_itself_is_not_checked: self_prompt("doc.md"), INLINE_COMPOSE,
        matching: reads_inline(&["frontmatter value"]), unrelated: refuses(EMPTY_BODY);
    an_inline_prompt_rewritten_through_a_dot_spelling_is_not_checked: self_prompt("./doc.md"), INLINE_COMPOSE,
        matching: reads_inline(&["frontmatter value"]), unrelated: refuses(EMPTY_BODY);
    // A merged value may replace any structural field: none is judged on
    // its old value, before or apart from the unchecked preview.
    a_merge_of_a_value_leaves_the_old_prologue_unchecked:
        self_merge_value("prologue: ./missing.md\n", "{ prologue: ./exists.md }", "Body.\n"), COMPOSE,
        matching: reads(INPUTS_AND_PREVIEW), unrelated: refuses(MISSING_INCLUSION);
    a_merge_of_a_value_leaves_the_old_epilogue_unchecked:
        self_merge_value("epilogue: ./missing.md\n", "{ epilogue: ./exists.md }", "Body.\n"), COMPOSE,
        matching: reads(INPUTS_AND_PREVIEW), unrelated: refuses(MISSING_INCLUSION);
    a_merge_of_a_value_leaves_the_old_inline_prompt_unchecked:
        self_merge_value("prompt: \"\"\n", "{ prompt: Read. }", ""), INLINE_COMPOSE,
        matching: reads_inline(INPUTS_AND_PREVIEW), unrelated: refuses(EMPTY_BODY);
    // The run reads `interactive` from the document its `initialize` left
    // behind, so whether OpenCode needs a model is decided at launch.
    an_interactive_rewritten_in_the_document_itself_leaves_the_model_requirement_unchecked:
        self_interactive("doc.md"), COMPOSE,
        matching: reads(MODEL_REQUIREMENT), unrelated: refuses(MODEL_REQUIRED);
    an_interactive_rewritten_through_a_dot_spelling_leaves_the_model_requirement_unchecked:
        self_interactive("./doc.md"), COMPOSE,
        matching: reads(MODEL_REQUIREMENT), unrelated: refuses(MODEL_REQUIRED);
    // The document's `ignore_invalid` decides, as the run rereads it,
    // whether its missing inclusion stops the run.
    an_ignore_invalid_rewritten_in_the_document_itself_leaves_its_inclusions_unchecked: self_ignore_invalid, COMPOSE,
        matching: reads(TRANSCLUSION), unrelated: refuses(MISSING_INCLUSION);
}

single! {
    // R6-F3.1: a templated destination that may name the document counts,
    // as it does for a value it rewrites.
    a_prologue_rewritten_through_a_templated_destination_is_not_checked: [
        ("doc.md", "---\nagent: goose\nself: doc.md\nprologue: ./missing.md\ninitialize:\n  - set_frontmatter: [\"{{ self }}\", prologue, ./exists.md]\n---\n\nBody.\n".to_string()),
        ("exists.md", "Exists.\n".to_string()),
    ], COMPOSE, reads(TRANSCLUSION);
    an_inline_prompt_rewritten_through_a_templated_destination_is_not_checked: [
        ("doc.md", "---\nagent: goose\nself: doc.md\nprompt: \"\"\ninitialize:\n  - set_frontmatter: [\"{{ self }}\", prompt, Read.]\n---\n".to_string()),
    ], INLINE_COMPOSE, reads_inline(&["frontmatter value"]);
    // A sequence plans and probes its root from the copy it loaded before
    // `initialize`, so a rewritten root `prologue:` is refused in both runs.
    a_sequence_root_prologue_rewritten_in_the_document_itself_is_refused_on_its_old_value: [
        ("seq.md", "---\nagent: goose\nprologue: ./missing.md\ninitialize:\n  - set_frontmatter: [seq.md, prologue, ./exists.md]\nsequence:\n  - name: body\n---\n\nBody.\n".to_string()),
        ("exists.md", "Exists.\n".to_string()),
    ], MARKDOWN_SEQUENCE, refuses(MISSING_INCLUSION);
    // R6-F3.1: another reference of the same document stays checked.
    an_independent_inclusion_beside_a_rewritten_epilogue_is_still_refused: [
        ("doc.md", "---\nagent: goose\nepilogue: ./missing.md\ninitialize:\n  - set_frontmatter: [doc.md, epilogue, ./exists.md]\n---\n\n::file ./absent.md\n".to_string()),
        ("exists.md", "Exists.\n".to_string()),
    ], COMPOSE, refuses(MISSING_INCLUSION);
    // R6-F3.3: decisions the run makes on the loaded document, before its
    // `initialize`, refuse the original value in both runs.
    an_agent_rewritten_in_the_document_itself_is_refused_on_its_old_value: [
        ("doc.md", "---\nagent: nope\ninitialize:\n  - set_frontmatter: [doc.md, agent, goose]\n---\n\nBody.\n".to_string()),
    ], COMPOSE, refuses("composition.provider_unknown");
    a_schema_rewritten_in_the_document_itself_is_refused_on_its_old_value: [
        ("doc.md", "---\nagent: goose\n$schema: ./missing-schema.yaml\ninitialize:\n  - set_frontmatter: [doc.md, $schema, ./s.yaml]\n---\n\nBody.\n".to_string()),
        ("s.yaml", "name: string\n".to_string()),
    ], COMPOSE, refuses("composition.schema_load");
    an_agent_rewritten_through_a_dot_spelling_is_refused_on_its_old_value: [
        ("doc.md", "---\nagent: nope\ninitialize:\n  - set_frontmatter: [./doc.md, agent, goose]\n---\n\nBody.\n".to_string()),
    ], COMPOSE, refuses("composition.provider_unknown");
    a_model_rewritten_in_the_document_itself_is_refused_on_its_old_value: [
        ("doc.md", "---\nagent: opencode\ninitialize:\n  - set_frontmatter: [doc.md, model, openai/gpt]\n---\n\nBody.\n".to_string()),
    ], COMPOSE, refuses(MODEL_REQUIRED);
    a_schema_rewritten_through_a_dot_spelling_is_refused_on_its_old_value: [
        ("doc.md", "---\nagent: goose\n$schema: ./missing-schema.yaml\ninitialize:\n  - set_frontmatter: [./doc.md, $schema, ./s.yaml]\n---\n\nBody.\n".to_string()),
        ("s.yaml", "name: string\n".to_string()),
    ], COMPOSE, refuses("composition.schema_load");
    a_root_sequence_rewritten_through_a_dot_spelling_is_refused_on_its_old_value: [
        ("seq.md", "---\nagent: goose\nsequence: ./missing.yaml\ninitialize:\n  - set_frontmatter: [./seq.md, sequence, ./exists.yaml]\n---\n".to_string()),
        ("exists.yaml", "sequence:\n  - name: body\n    side_effect: { ensure_file: [x.md, X] }\n".to_string()),
    ], MARKDOWN_SEQUENCE, refuses("dm.reference.missing_document");
    a_root_sequence_rewritten_in_the_document_itself_is_refused_on_its_old_value: [
        ("seq.md", "---\nagent: goose\nsequence: ./missing.yaml\ninitialize:\n  - set_frontmatter: [seq.md, sequence, ./exists.yaml]\n---\n".to_string()),
        ("exists.yaml", "sequence:\n  - name: body\n    side_effect: { ensure_file: [x.md, X] }\n".to_string()),
    ], MARKDOWN_SEQUENCE, refuses("dm.reference.missing_document");
}
