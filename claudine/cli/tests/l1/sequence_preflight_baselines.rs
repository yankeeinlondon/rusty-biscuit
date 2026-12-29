//! Baselines of how a real `claudine sequence` run fails before its first
//! task, captured before the preflight walker gained its recovering mode.
//!
//! The passive dry run walks the same tree with recovery, collecting every
//! failure; a real run must keep stopping at its first one, with the same
//! typed failure reaching the root's lifecycle. Each case pins the exit
//! status, the `err.*` facets the root's `finalize` reads (written to
//! `events.log`, the run's only persisted record of the failure), and that no
//! provider launched. The last case is the one where the dry run's grouped
//! display order (task by task) differs from the order a real run meets the
//! failures in: the graph refusal of the second task wins over the first
//! task's missing input.
//!
//! Error prose is deliberately not pinned here; only the facets a lifecycle
//! handler matches on are.
//!
//! Since the real run reports every preflight problem together, each case
//! also pins the report it prints in place of the error block: its rows, and
//! that the failure it returns (`err.message`, the "stopped at" line) is still
//! the one the baseline recorded, whichever row the report shows first.

use std::fs;

use crate::common::{CliProcessFixture, strip_ansi};

struct Outcome {
    code: Option<i32>,
    /// `finalize`'s record of `err.code err.type err.disposition
    /// err.origin`, one line per run.
    facets: Vec<String>,
    stderr: String,
    /// How many times a provider launched.
    launches: usize,
    launched: bool,
}

const FINALIZE: &str = "finalize:\n  - append_line: [\"events.log\", \"{{ err.code }} {{ err.type }} {{ err.disposition }} {{ err.origin }}\"]\n  - append_line: [\"events.log\", \"msg: {{ err.message }}\"]\n";

/// The heading of the report a real run prints when preflight stops it.
const REPORT_HEADING: &str = "Sequence preflight found";
/// Whether `stderr` holds an error block: its `┃` gutter starts a line,
/// where the report's entries indent theirs under the subject.
fn has_error_block(stderr: &str) -> bool {
    stderr.lines().any(|line| line.starts_with('┃'))
}

/// Runs the sequence entry in `files` with a recording `goose`
/// provider on `PATH`.
fn run(files: &[(&str, &str)]) -> Outcome {
    let fixture = CliProcessFixture::named("sequence-preflight-baseline");
    fixture.seed_user_config();
    for (name, text) in files {
        let path = fixture.cwd().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let entry = files.iter().find_map(|(name, _)| matches!(*name, "seq.md" | "seq.yaml").then_some(*name))
        .expect("sequence entry");
    let marker = fixture.cwd().join("launched.log");
    let goose = fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX));
    fs::copy(biscuit_test_harness::bin_exe!("claudine-fake-goose"), &goose).unwrap();
    let output = fixture
        .command()
        .env("NO_COLOR", "1")
        .env("PROVIDER_MARKER", &marker)
        .args(["sequence", entry])
        .output()
        .unwrap();
    let facets = fs::read_to_string(fixture.cwd().join("events.log"))
        .map(|text| match text.split_once("\nmsg: ") {
            Some((records, message)) => records.lines().map(str::to_string)
                .chain(std::iter::once(format!("msg: {}", message.trim_end_matches('\n')))).collect(),
            None => text.lines().map(str::to_string).collect(),
        })
        .unwrap_or_default();
    let launches = fs::read_to_string(&marker).map(|text| text.lines().count()).unwrap_or(0);
    Outcome {
        code: output.status.code(),
        facets,
        stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)),
        launches,
        launched: marker.exists(),
    }
}

/// The two cause fragments describe the selected lifecycle message and the
/// optional native stopping footer. The footer can retain enclosing scope
/// while `err.message` contains the original leaf. Rows stay in report order.
fn assert_baseline(outcome: &Outcome, code: i32, facets: &str, cause: (&str, &str), rows: &[&str]) {
    assert_eq!(outcome.code, Some(code), "stderr:\n{}", outcome.stderr);
    assert_eq!(outcome.facets.first().map(String::as_str), Some(facets), "stderr:\n{}", outcome.stderr);
    assert_eq!(outcome.facets.len(), 2, "finalize ran once; stderr:\n{}", outcome.stderr);
    let msg = message_words(&outcome.facets[1]);
    assert!(msg.contains(cause.0), "`err.message` is the recorded failure {:?}: {msg}", cause.0);
    let stderr = flat(&outcome.stderr);
    // The closing line names the failure unless one of the rows already does.
    if let Some(stopped) = stderr.split("The run stopped at:").nth(1) {
        assert!(stopped.contains(cause.1), "the report names the failure that stopped the run, {:?}; stderr:\n{}", cause.1, outcome.stderr);
    }
    assert_eq!(outcome.stderr.matches(REPORT_HEADING).count(), 1, "the report renders once; stderr:\n{}", outcome.stderr);
    assert!(!has_error_block(&outcome.stderr), "the report replaces the error block; stderr:\n{}", outcome.stderr);
    let mut rest = stderr.as_str();
    for row in rows {
        let at = rest.find(row).unwrap_or_else(|| panic!("the report shows `{row}` after the rows before it; stderr:\n{}", outcome.stderr));
        rest = &rest[at + row.len()..];
    }
    assert!(!outcome.launched, "no provider launches before preflight passes; stderr:\n{}", outcome.stderr);
}

fn message_words(text: &str) -> String {
    use biscuit_terminal::components::{prose::Prose, renderable::TerminalRenderable};
    let terminal = biscuit_terminal::terminal::Terminal::builder()
        .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None).width(2048).build();
    flat(&Prose::new(text).render(&terminal))
}

/// `text` with its whitespace runs collapsed to single spaces.
fn flat(text: &str) -> String {
    text.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ")
}

/// One case per preflight boundary a real run can stop at, each pinning the
/// typed failure the boundary returns (its `finalize` facets and `err.message`)
/// and the report's rows, so a report never changes which failure a
/// lifecycle handler sees. [`BOUNDARIES`](boundaries::BOUNDARIES) is the list
/// of boundaries; a guard keeps it equal to the cases.
mod boundaries {
    use super::*;

    macro_rules! boundary_cases {
        ($($(#[$doc:meta])* $name:ident: files = $files:expr, facets = $facets:expr, cause = $cause:expr, rows = $rows:expr;)*) => {
            $($(#[$doc])* #[test] fn $name() {
                let outcome = run($files);
                assert_baseline(&outcome, 1, $facets, $cause, $rows);
            })*
            pub(super) const CASES: &[&str] = &[$(stringify!($name)),*];
        };
    }

    /// The boundaries a real sequence run stops at before its first task.
    pub(super) const BOUNDARIES: &[&str] =
        &["graph", "inputs", "prompt_load", "provider", "sequence_resolution", "transclusion"];

    boundary_cases! {
        /// The task graph refuses a group whose `tasks` list is empty.
        graph: files = &[(
            "seq.yaml",
            &format!("agent: goose\nsequence:\n  - name: fan\n    group:\n      tasks: []\n{FINALIZE}"),
        )],
        facets = "sequence/invalid-type sequence correctable author",
        cause = ("The group declares no tasks", "The group declares no tasks"),
        rows = &["task fan (sequence[0])", "The group declares no tasks"];

        /// A `prompt:` names a file that does not exist.
        prompt_load: files = &[(
            "seq.yaml",
            &format!("kind: sequence\nagent: goose\nsequence:\n  - name: find\n    prompt: ./missing.md\n{FINALIZE}"),
        )],
        facets = "sequence/missing-file sequence correctable author",
        cause = ("The `prompt:` reference `./missing.md` names no file", "prompt file `./missing.md` could not be resolved: file not found"),
        rows = &["task find (sequence[0])", "The `prompt:` reference `./missing.md` names no document", "Create the document before a real run", "seq.yaml", "▶ prompt: ./missing.md ^"];

        /// A `sequence:` task names a sequence document that does not exist.
        sequence_resolution: files = &[(
            "seq.yaml",
            &format!("kind: sequence\nagent: goose\nsequence:\n  - name: nested\n    sequence: ./child.md\n{FINALIZE}"),
        )],
        facets = "sequence/missing-file sequence correctable author",
        cause = ("The `sequence:` reference `./child.md` names no file", "sequence `./child.md` could not be resolved: file not found"),
        rows = &["task nested (sequence[0])", "The `sequence:` reference `./child.md` names no document", "seq.yaml", "▶ sequence: ./child.md ^"];

        /// A prompt document includes a file that does not exist.
        transclusion: files = &[
            ("ask.md", "Context:\n\n::file ./absent.md\n"),
            ("seq.yaml", &format!("kind: sequence\nagent: goose\nsequence:\n  - name: ask\n    prompt: ./ask.md\n{FINALIZE}")),
        ],
        facets = "transclude/missing-file transclude correctable author",
        cause = ("No file exists at `./absent.md`, which `::file` names.", "File not found: ./absent.md"),
        rows = &["task ask (sequence[0])", "No file exists at `./absent.md`", "ask.md", "▶ ::file ./absent.md ^"];

        /// A task's `with.agent` names no provider.
        provider: files = &[
            ("ask.md", "ask\n"),
            ("seq.yaml", &format!("kind: sequence\nsequence:\n  - name: ask\n    prompt: ./ask.md\n    with:\n      agent: nosuch\n{FINALIZE}")),
        ],
        facets = "agent/unknown agent correctable author",
        cause = ("`nosuch`, set by `tasks[0].with.agent`", "cannot select a provider from `tasks[0].with.agent`"),
        rows = &["task ask (sequence[0])", "`nosuch` is not a provider Claudine knows"];

        /// The root's eager required input, missing in a non-interactive run.
        inputs: files = &[(
            "seq.md",
            &format!("---\nagent: goose\n$schema:\n  topic: string(required; eager)\nsequence:\n  - name: one\n{FINALIZE}---\nWrite about {{{{ topic }}}}.\n"),
        )],
        facets = "parameters/missing parameters correctable author",
        cause = ("`topic` (string) is required and has no value", "sequence schema validation failed for 1 step(s) or document(s); missing required properties"),
        rows = &["seq.md", "`topic` (string) is required and has no value. A non-interactive run fails here."];
    }

    /// The root's missing input is reported once: its body is not also
    /// previewed without it.
    #[test]
    fn a_missing_root_input_is_reported_once() {
        let outcome = run(&[(
            "seq.md",
            &format!("---\nagent: goose\n$schema:\n  topic: string(required; eager)\nsequence:\n  - name: one\n{FINALIZE}---\nWrite about {{{{ topic }}}}.\n"),
        )]);
        assert!(!outcome.stderr.contains("is a required property"), "stderr:\n{}", outcome.stderr);
        assert!(outcome.stderr.contains("Sequence preflight found 1 error and 0 warnings"), "stderr:\n{}", outcome.stderr);
    }

    #[test]
    fn every_preflight_boundary_has_its_case() {
        let mut cases = CASES.to_vec();
        cases.sort_unstable();
        assert_eq!(cases, BOUNDARIES);
    }
}

/// A missing root document is no preflight stop: nothing is walked, no
/// lifecycle runs, and the error renders as it always has, with no report.
#[test]
fn a_missing_root_document_is_reported_as_before() {
    let fixture = CliProcessFixture::named("sequence-preflight-baseline");
    fixture.seed_user_config();
    let output = fixture.command().env("NO_COLOR", "1").args(["sequence", "./absent.md"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "stderr:\n{stderr}");
    assert!(!stderr.contains(REPORT_HEADING), "stderr:\n{stderr}");
    assert!(stderr.contains("absent.md"), "stderr:\n{stderr}");
}

/// The first task misses an input and the second names a missing file. A
/// dry run lists the first task's finding first; a real run stops at the
/// second task's graph refusal, which comes before input collection.
#[test]
fn a_later_graph_refusal_wins_over_an_earlier_missing_input() {
    let outcome = run(&[
        ("needs.md", "---\n$schema:\n  topic: string(required; eager)\n---\nWrite about {{ topic }}.\n"),
        (
            "seq.yaml",
            &format!(
                "kind: sequence\nagent: goose\nsequence:\n  - name: one\n    prompt: ./needs.md\n  - name: two\n    prompt: ./missing.md\n{FINALIZE}"
            ),
        ),
    ]);
    assert_baseline(&outcome, 1, "sequence/missing-file sequence correctable author",
        ("The `prompt:` reference `./missing.md` names no file", "prompt file `./missing.md` could not be resolved: file not found"),
        &["task one (sequence[0])", "`topic` (string) is required and has no value", "task two (sequence[1])", "The `prompt:` reference `./missing.md` names no document"]);
    // No row says the failure in its own words, so the closing line names it.
    assert!(flat(&outcome.stderr).contains("The run stopped at: prompt file `./missing.md` could not be resolved"), "stderr:\n{}", outcome.stderr);
}

/// A task fails and the root's `failure` retries; between the attempts an
/// earlier task broke a sequence file the root names, so the retry's
/// preflight, reread under the first attempt's closed approvals, stops.
/// `blocked` and `finalize` each run once, for that failure, and the report
/// is printed once.
#[test]
fn a_retry_that_stops_at_preflight_reports_once() {
    let outcome = run(&[
        ("child.yaml", "kind: sequence\nsequence:\n  - { name: original, side_effect: { append_line: [events.log, child] } }\n"),
        (
            "seq.yaml",
            &format!(
                "kind: sequence\nagent: goose\nready: false\nfailure: [{{ retry: {{ max_attempts: 1, with: {{ ready: true }} }} }}]\nblocked: [{{ append_line: [events.log, blocked] }}]\nsequence:\n  - {{ name: nested, sequence: child.yaml }}\n  - name: rewrite\n    side_effect: {{ append_line: [child.yaml, '  - {{ name: broken'] }}\n  - name: gate\n    sequence: []\n    start: [{{ when: \"!ready\", then: [{{ error: not-ready }}] }}]\n{FINALIZE}"
            ),
        ),
    ]);
    assert_eq!(outcome.code, Some(1), "stderr:\n{}", outcome.stderr);
    let [first, blocked, facets, msg] = outcome.facets.as_slice() else {
        panic!("the first attempt's task, `blocked` once, then `finalize` once: {:?}", outcome.facets);
    };
    assert_eq!([first.as_str(), blocked.as_str(), facets.as_str()], ["child", "blocked", "frontmatter/malformed frontmatter correctable author"]);
    assert!(message_words(msg).contains("The file is not valid YAML") && msg.contains("The YAML parser reported:"), "{msg}");
    assert_eq!(outcome.stderr.matches(REPORT_HEADING).count(), 1, "stderr:\n{}", outcome.stderr);
    let stderr = flat(&outcome.stderr);
    assert!(stderr.contains("task nested (sequence[0])"), "stderr:\n{}", outcome.stderr);
    assert_eq!(outcome.stderr.matches("(lifecycle/failed)").count(), 1, "the first attempt's failure is delivered once: {}", outcome.stderr);
    assert_eq!(outcome.stderr.matches("(frontmatter/malformed)").count(), 1, "the retry's preflight failure is delivered once: {}", outcome.stderr);
    assert!(!outcome.launched);
}

/// A root input the root's `initialize` writes is no problem in the report:
/// the report reads the state the run stopped in.
#[test]
fn an_input_initialize_writes_is_not_reported_missing() {
    let outcome = run(&[(
        "seq.yaml",
        &format!(
            "kind: sequence\nagent: goose\n$schema:\n  topic: string(required)\ninitialize:\n  - set: {{ topic: tides }}\nsequence:\n  - name: find\n    prompt: ./missing.md\n{FINALIZE}"
        ),
    )]);
    assert_baseline(&outcome, 1, "sequence/missing-file sequence correctable author",
        ("The `prompt:` reference `./missing.md` names no file", "prompt file `./missing.md` could not be resolved: file not found"), &[]);
    assert!(!outcome.stderr.contains("topic"), "`topic` was written by `initialize`; stderr:\n{}", outcome.stderr);
}

/// A real run's preflight passes and an earlier task makes the file a later
/// task's prompt reads: nothing is reported, and both tasks run. A problem a
/// task meets only at its turn is never moved to preflight.
#[test]
fn a_file_an_earlier_task_writes_is_not_a_preflight_problem() {
    let outcome = run(&[
        ("later.md", "::block when=\"file_exists('./made.txt')\"\nWrite the summary.\n::end-block\n"),
        (
            "seq.yaml",
            "kind: sequence\nagent: goose\nsequence:\n  - name: make\n    side_effect: { append_line: [made.txt, ready] }\n  - name: later\n    prompt: ./later.md\n",
        ),
    ]);
    assert_eq!(outcome.code, Some(0), "stderr:\n{}", outcome.stderr);
    assert!(!outcome.stderr.contains(REPORT_HEADING), "stderr:\n{}", outcome.stderr);
    assert_eq!(outcome.launches, 1, "the later task launched; stderr:\n{}", outcome.stderr);
}

/// A warning no stage of a real run shows (a step's `agent:`, which the task
/// reads as data) is printed once, before the first task, and the run goes
/// on.
#[test]
fn an_advisory_warning_is_printed_once_before_the_first_task() {
    let outcome = run(&[
        ("ask.md", "ask\n"),
        (
            "seq.yaml",
            "kind: sequence\nagent: goose\nsequence:\n  - name: ask\n    agent: claude\n    prompt: ./ask.md\n  - name: again\n    prompt: ./ask.md\n",
        ),
    ]);
    assert_eq!(outcome.code, Some(0), "stderr:\n{}", outcome.stderr);
    assert_eq!(outcome.stderr.matches(REPORT_HEADING).count(), 1, "stderr:\n{}", outcome.stderr);
    let stderr = flat(&outcome.stderr);
    assert!(stderr.contains("Sequence preflight found 0 errors and 1 warning; the sequence runs"), "stderr:\n{}", outcome.stderr);
    assert!(stderr.contains("`agent: claude` is step data (read as `seq.agent`), not the task's provider"), "stderr:\n{}", outcome.stderr);
    let warned = outcome.stderr.find(REPORT_HEADING).unwrap();
    let first_task = outcome.stderr.find("[1/2] starting ask").expect("the first task starts");
    assert!(warned < first_task, "printed before the first task; stderr:\n{}", outcome.stderr);
    assert_eq!(outcome.launches, 2, "both tasks ran; stderr:\n{}", outcome.stderr);
}

/// A root list read from a referenced formal document or data file, whose
/// middle row names two executables: a real run still stops at that row's
/// typed failure before any task, and its report names the row.
#[test]
fn a_bad_row_in_a_root_reference_keeps_its_typed_failure() {
    let rows = "  - name: one\n    prompt: ./ask.md\n  - name: two\n    shell: echo hi\n    prompt: ./ask.md\n  - name: three\n    prompt: ./ask.md\n";
    for (child, text, heading) in [
        ("child.yaml", format!("kind: sequence\nsequence:\n{rows}"), "task two (sequence[1])"),
        ("rows.yaml", rows.lines().map(|line| format!("{}\n", &line[2..])).collect(), "task two ([1])"),
    ] {
        let outcome = run(&[
            ("ask.md", "ask\n"),
            (child, &text),
            ("seq.yaml", &format!("agent: goose\nsequence: ./{child}\n{FINALIZE}")),
        ]);
        assert_baseline(&outcome, 1, "sequence/conflict sequence correctable author",
            ("Step 2 declares more than one executable: shell, prompt", "step 2 declares more than one executable field (shell, prompt)"),
            &[heading, "This task declares more than one executable: shell, prompt"]);
    }
}

#[test]
fn an_all_invalid_list_keeps_its_primary_failure_and_each_authored_item() {
    let source = format!("kind: sequence\nagent: goose\nmode: true\nsequence:\n  - null\n  - null\n{FINALIZE}");
    let outcome = run(&[("seq.yaml", &source)]);
    assert_baseline(&outcome, 1, "sequence/invalid-type sequence correctable author",
        ("Sequence item 1 is `null`", "sequence item 1 is null"),
        &["`/mode` breaks a rule", "▶ mode: true ^", "Sequence item 1 is `null`", "▶ - null ^", "Sequence item 2 is `null`", "▶ - null ^"]);
    let stderr = flat(&outcome.stderr);
    assert!(stderr.contains("Sequence preflight found 3 errors and 0 warnings; no task ran"), "{stderr}");
    assert!(!stderr.contains("/sequence/"), "{stderr}");
}
