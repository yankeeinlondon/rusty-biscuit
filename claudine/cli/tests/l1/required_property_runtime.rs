//! F3/L1: the per-attempt required-property admission check through the
//! real `compose` and `inline-compose` entry points, against the compiled fake
//! Goose provider.

use std::fs;
use std::path::PathBuf;

use crate::common::{CliProcessFixture, marks_in, strip_ansi};

/// Every lifecycle event a test observes appends one line here.
const EVENTS: &str = "events.log";

struct Run {
    success: bool,
    stderr: String,
}

struct Stage {
    fixture: CliProcessFixture,
}

impl Stage {
    /// A fixture with the compiled fake installed as `goose` and `files`
    /// written into its launch directory.
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let fixture = CliProcessFixture::named(name);
        fixture.install_fake_provider("goose");
        for (name, text) in files {
            fs::write(fixture.cwd().join(name), text).unwrap();
        }
        Self { fixture }
    }

    fn path(&self, name: &str) -> PathBuf {
        self.fixture.cwd().join(name)
    }

    /// `args` with the fake in plan mode: each launch records its prompt
    /// under `launches/`.
    fn run(&self, args: &[&str]) -> Run {
        let output =
            self.fixture.command().env("FAKE_DIR", self.path("launches")).args(args).output().unwrap();
        Run { success: output.status.success(), stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)) }
    }

    fn launches(&self) -> usize {
        (1..).take_while(|n| self.path(&format!("launches/launch-{n}.txt")).exists()).count()
    }

    fn prompt(&self, n: usize) -> String {
        fs::read_to_string(self.path(&format!("launches/launch-{n}.txt"))).unwrap()
    }

    fn events(&self) -> Vec<String> {
        fs::read_to_string(self.path(EVENTS)).map(|text| text.lines().map(str::to_owned).collect()).unwrap_or_default()
    }
}

/// `append_line` handlers recording each terminal event, the error code
/// where the event has one, each line led by `who`.
fn recorders(who: &str) -> String {
    format!(
        concat!(
            "success:\n",
            "    - append_line: [\"./events.log\", \"{who} success\"]\n",
            "failure:\n",
            "    - append_line: [\"./events.log\", \"{who} failure code={{{{ err.code }}}}\"]\n",
            "blocked:\n",
            "    - append_line: [\"./events.log\", \"{who} blocked code={{{{ err.code }}}} property={{{{ err.detail.property }}}} problem={{{{ err.detail.problem }}}} certainty={{{{ err.detail.certainty }}}}\"]\n",
            "finalize:\n",
            "    - append_line: [\"./events.log\", \"{who} finalize\"]\n",
        ),
        who = who
    )
}

/// A direct prompt declaring `revision: string(required)`, with `extra`
/// frontmatter (its `start`, …) and the recorders.
fn revision_doc(extra: &str) -> String {
    format!(
        "---\nagent: goose\n$schema:\n    revision: string(required)\n{extra}{}---\nRevision: {{{{ revision || '(pending)' }}}}\n",
        recorders("doc")
    )
}

/// Whether a warning (not a refusal) names `property`.
fn warns_about(stderr: &str, property: &str) -> bool {
    stderr.contains("Warning: Required Prompt Property") && warned_properties(stderr, &[property]) == [property]
}

#[test]
fn required_property_written_by_start_launches_and_passes_completion() {
    let stage = Stage::new(
        "required-property-start-writer",
        &[("doc.md", &revision_doc("start:\n    - set: {revision: \"ready\"}\n"))],
    );

    let run = stage.run(&["compose", "doc.md"]);

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert!(stage.prompt(1).contains("Revision: (pending)"), "the body composes before `start`: {}", stage.prompt(1));
    assert_eq!(stage.events(), ["doc success", "doc finalize"], "{}", run.stderr);
    assert!(!run.stderr.contains("Required Prompt Property"), "a certain writer is no finding: {}", run.stderr);
}

#[test]
fn required_property_certainly_missing_is_refused_through_blocked_before_launch() {
    let stage = Stage::new("required-property-certain-refusal", &[("doc.md", &revision_doc(""))]);

    let run = stage.run(&["compose", "doc.md"]);

    assert!(!run.success, "{}", run.stderr);
    assert!(run.stderr.contains("Error: Required Prompt Property"), "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "{}", run.stderr);
    assert_eq!(
        stage.events(),
        [
            "doc blocked code=output/required-property property=revision problem=missing certainty=certain",
            "doc finalize"
        ],
        "{}",
        run.stderr
    );
}

/// A union prompt whose `mode: a` arm demands `revision`, with `extra`
/// frontmatter and the recorders.
fn union_doc(extra: &str) -> String {
    format!(
        concat!(
            "---\nagent: goose\n$schema:\n",
            "    - mode: literal(a)\n      revision: string(required)\n",
            "    - mode: literal(b)\n      note: string\n",
            "mode: a\n{extra}{recorders}---\nMode: {{{{ mode }}}}\n",
        ),
        extra = extra,
        recorders = recorders("doc")
    )
}

#[test]
fn required_property_of_an_arm_start_moves_away_from_launches_and_passes_completion() {
    let stage = Stage::new("required-property-union-start-writer", &[("doc.md", &union_doc("start:\n    - set: {mode: b}\n"))]);

    let run = stage.run(&["compose", "doc.md"]);

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert_eq!(stage.events(), ["doc success", "doc finalize"], "{}", run.stderr);
    assert!(!run.stderr.contains("Required Prompt Property"), "arm b stays viable: {}", run.stderr);
}

/// The control: without the write, arm a alone applies and refuses.
#[test]
fn required_property_of_an_arm_nothing_moves_away_from_is_refused_before_launch() {
    let control = Stage::new("required-property-union-no-writer", &[("doc.md", &union_doc(""))]);
    let run = control.run(&["compose", "doc.md"]);
    assert!(!run.success, "{}", run.stderr);
    assert_eq!(control.launches(), 0, "without the write arm a alone applies: {}", run.stderr);
    assert!(run.stderr.contains("Error: Required Prompt Property"), "{}", run.stderr);
}

#[test]
fn required_property_placeholder_an_arm_start_moves_to_accepts_launches_and_passes_completion() {
    let doc = format!(
        concat!(
            "---\nagent: goose\n$schema:\n",
            "    - mode: literal(a)\n      revision: string(required)\n",
            "    - mode: literal(b)\n      revision: unknown(required)\n",
            "mode: a\nrevision: null\nstart:\n    - set: {{mode: b}}\n{recorders}---\nMode: {{{{ mode }}}}\n",
        ),
        recorders = recorders("doc")
    );
    let stage = Stage::new("required-property-union-placeholder", &[("doc.md", &doc)]);

    let run = stage.run(&["compose", "doc.md"]);

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert_eq!(stage.events(), ["doc success", "doc finalize"], "{}", run.stderr);
    assert!(!run.stderr.contains("Required Prompt Property"), "arm b accepts the null: {}", run.stderr);
}

/// A writer behind a guard that is false at run time leaves the property
/// possibly missing: the run warns, launches, and the completion check fails.
#[test]
fn required_property_behind_a_false_guard_warns_launches_and_fails_completion() {
    let start = "start:\n    - when: \"write_it\"\n      then:\n          - set: {revision: \"ready\"}\n";
    let stage = Stage::new("required-property-conditional-writer", &[("doc.md", &revision_doc(start))]);

    let run = stage.run(&["compose", "doc.md"]);

    assert!(!run.success, "{}", run.stderr);
    assert!(warns_about(&run.stderr, "revision"), "{}", run.stderr);
    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert_eq!(stage.events(), ["doc failure code=output/invalid-value", "doc finalize"], "{}", run.stderr);
}

/// A `start` action that removes or replaces a valid authored value cannot
/// be refused (removal through an unproven target, a wrong type that is
/// invalid rather than missing): the run warns, launches, and fails
/// completion.
#[test]
fn required_property_deleted_or_overwritten_in_start_warns_and_fails_completion() {
    let deleted = revision_doc("revision: authored\nstart:\n    - delete_frontmatter: [\"./deleted.md\", \"revision\"]\n");
    let overwritten = revision_doc("revision: authored\nstart:\n    - set: {revision: 42}\n");
    let stage = Stage::new(
        "required-property-runtime-removal",
        &[("deleted.md", &deleted), ("overwritten.md", &overwritten)],
    );

    for (document, launches) in [("deleted.md", 1), ("overwritten.md", 2)] {
        let run = stage.run(&["compose", document]);
        assert!(!run.success, "{document}: {}", run.stderr);
        assert!(warns_about(&run.stderr, "revision"), "{document}: {}", run.stderr);
        assert_eq!(stage.launches(), launches, "{document}: {}", run.stderr);
    }
    assert_eq!(
        stage.events(),
        [
            "doc failure code=output/invalid-value",
            "doc finalize",
            "doc failure code=output/invalid-value",
            "doc finalize"
        ]
    );
    assert!(
        fs::read_to_string(stage.path("deleted.md")).unwrap().lines().all(|line| line != "revision: authored"),
        "the delete reached the file"
    );
}

/// A frontmatter mutation whose target is an unresolved template may be
/// this document: no refusal, and the write it makes at run time counts.
#[test]
fn required_property_written_through_a_template_target_is_not_refused() {
    let start = "target: ./doc.md\nstart:\n    - set_frontmatter: [\"{{ target }}\", \"revision\", \"ready\"]\n";
    let stage = Stage::new("required-property-template-target", &[("doc.md", &revision_doc(start))]);

    let run = stage.run(&["compose", "doc.md"]);

    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert!(!run.stderr.contains("Error: Required Prompt Property"), "{}", run.stderr);
    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.events(), ["doc success", "doc finalize"], "{}", run.stderr);
}

/// `initialize: [skip]` ends the run before any attempt: nothing is
/// refused, nothing launches, and no cleanup fires.
#[test]
fn required_property_missing_in_a_skipped_document_is_not_refused() {
    let stage = Stage::new("required-property-skip", &[("doc.md", &revision_doc("initialize:\n    - skip\n"))]);

    let run = stage.run(&["compose", "doc.md"]);

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "{}", run.stderr);
    assert!(stage.events().is_empty(), "{:?}\n{}", stage.events(), run.stderr);
    assert!(!run.stderr.contains("Required Prompt Property"), "{}", run.stderr);
}

/// A `start` handoff leaves before the source's completion check, so the
/// source is not refused and the target runs.
#[test]
fn required_property_missing_in_a_source_that_hands_off_from_start_is_not_refused() {
    let target = format!("---\nagent: goose\n{}---\nTarget body.\n", recorders("target"));
    let stage = Stage::new(
        "required-property-start-proxy",
        &[("doc.md", &revision_doc("start:\n    - proxy: ./target.md\n")), ("target.md", &target)],
    );

    let run = stage.run(&["compose", "doc.md"]);

    assert!(!run.stderr.contains("Error: Required Prompt Property"), "{}", run.stderr);
    assert_eq!(stage.launches(), 1, "{}", run.stderr);
    assert!(stage.prompt(1).contains("Target body."), "{}", stage.prompt(1));
    assert!(run.success, "{}", run.stderr);
    assert!(stage.events().contains(&"target success".to_string()), "{:?}\n{}", stage.events(), run.stderr);
}

/// A `prep` target is its own launch: its certain refusal runs through its
/// own `blocked`, and the caller sees an ordinary failed `prep`.
#[test]
fn required_property_missing_in_a_prep_target_is_refused_through_the_targets_blocked() {
    let caller = format!("---\nagent: goose\nstart:\n    - prep: ./helper.md\n{}---\nCaller body.\n", recorders("caller"));
    let helper = revision_doc("").replace("doc ", "helper ");
    let stage = Stage::new("required-property-prep", &[("caller.md", &caller), ("helper.md", &helper)]);

    let run = stage.run(&["compose", "caller.md"]);

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 0, "{}", run.stderr);
    let events = stage.events();
    assert_eq!(
        events[..2],
        [
            "helper blocked code=output/required-property property=revision problem=missing certainty=certain",
            "helper finalize"
        ],
        "{events:?}\n{}",
        run.stderr
    );
    assert_eq!(events[2..], ["caller failure code=output/required-property", "caller finalize"], "{events:?}\n{}", run.stderr);
}

/// A `failure` that persists the property and retries is a recovery the
/// first attempt can still take: it launches, fails completion, and the
/// retried attempt reads the written value and passes.
#[test]
fn required_property_persisted_by_failure_before_a_retry_is_read_by_the_next_attempt() {
    let doc = concat!(
        "---\n",
        "agent: goose\n",
        "$schema:\n",
        "    revision: string(required)\n",
        "success:\n",
        "    - append_line: [\"./events.log\", \"success\"]\n",
        "failure:\n",
        "    - append_line: [\"./events.log\", \"failure code={{ err.code }}\"]\n",
        "    - set_frontmatter: [\"./doc.md\", \"revision\", \"fixed\"]\n",
        "    - retry: 1\n",
        "finalize:\n",
        "    - append_line: [\"./events.log\", \"finalize\"]\n",
        "---\n",
        "Revision: {{ revision || '(pending)' }}\n",
    );
    let stage = Stage::new("required-property-failure-retry", &[("doc.md", doc)]);

    let run = stage.run(&["compose", "doc.md"]);

    assert!(run.success, "{}", run.stderr);
    assert_eq!(stage.launches(), 2, "{}", run.stderr);
    assert!(stage.prompt(1).contains("Revision: (pending)"), "{}", stage.prompt(1));
    assert!(stage.prompt(2).contains("Revision: fixed"), "the retry rereads the file: {}", stage.prompt(2));
    assert_eq!(stage.events(), ["failure code=output/invalid-value", "success", "finalize"], "{}", run.stderr);
}

impl Stage {
    /// `args` with the fake in marker mode: each launch appends to
    /// `provider.log` and edits `document`, replacing it with `replacement`
    /// when one is named, or else appending a body line.
    fn run_editing(&self, args: &[&str], document: &str, replacement: Option<&str>) -> Run {
        let mut command = self.fixture.command();
        command
            .env("PROVIDER_MARKER", self.path("provider.log"))
            .env("FAKE_INLINE_DOCUMENT", self.path(document))
            .args(args);
        if let Some(replacement) = replacement {
            command.env("FAKE_INLINE_REPLACEMENT", self.path(replacement));
        }
        let output = command.output().unwrap();
        Run { success: output.status.success(), stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)) }
    }

    fn marked_launches(&self) -> usize {
        fs::read_to_string(self.path("provider.log")).map_or(0, |log| log.lines().count())
    }
}

/// The `candidates` a required-property warning names, sorted: each
/// warning's first message line, after the empty bar row, reads "The required
/// property `<name>` …".
fn warned_properties(stderr: &str, candidates: &[&str]) -> Vec<String> {
    let mut lines = stderr.lines();
    let mut found = Vec::new();
    while let Some(line) = lines.next() {
        if !line.contains("Warning: Required Prompt Property") {
            continue;
        }
        let message = lines.nth(1).unwrap_or_default();
        found.extend(
            candidates
                .iter()
                .filter(|candidate| message.contains(&format!("property `{candidate}`")))
                .map(|candidate| (*candidate).to_string()),
        );
    }
    found.sort();
    found
}

/// A provider's disk edit is not live state for `compose`, whose check
/// fails; the same edit accepted by `inline-compose` satisfies it, and the
/// inline stamps the closure produces are never warned about.
#[test]
fn required_property_written_by_the_agent_counts_only_for_inline_compose() {
    let direct = revision_doc("start:\n    - when: \"write_it\"\n      then:\n          - set: {revision: \"ready\"}\n");
    let direct_edited = direct.replace("agent: goose\n", "agent: goose\nrevision: ready\n");
    let inline = format!(
        concat!(
            "---\n",
            "agent: goose\n",
            "$schema:\n",
            "    revision: string(required)\n",
            "    hash: string(required)\n",
            "    last_updated: string(required)\n",
            "prompt: \"Update the page.\"\n",
            "{}",
            "---\n",
            "Original body.\n",
        ),
        recorders("inline")
    );
    let inline_edited = inline.replace("agent: goose\n", "agent: goose\nrevision: ready\n").replace("Original body.", "Agent body.");
    let stage = Stage::new(
        "required-property-agent-edit",
        &[
            ("direct.md", &direct),
            ("direct-edited.txt", &direct_edited),
            ("inline.md", &inline),
            ("inline-edited.txt", &inline_edited),
        ],
    );

    let compose = stage.run_editing(&["compose", "direct.md"], "direct.md", Some("direct-edited.txt"));
    let inline_run = stage.run_editing(&["inline-compose", "inline.md"], "inline.md", Some("inline-edited.txt"));

    assert!(!compose.success, "{}", compose.stderr);
    assert!(warns_about(&compose.stderr, "revision"), "{}", compose.stderr);
    assert!(inline_run.success, "{}", inline_run.stderr);
    assert_eq!(stage.marked_launches(), 2);
    assert_eq!(
        stage.events(),
        ["doc failure code=output/invalid-value", "doc finalize", "inline success", "inline finalize"],
        "{}\n{}",
        compose.stderr,
        inline_run.stderr
    );
    assert_eq!(
        warned_properties(&inline_run.stderr, &["revision", "hash", "last_updated"]),
        ["revision"],
        "{}",
        inline_run.stderr
    );
}

/// An inline prompt that names a property as a whole token is not warned
/// about it; one that names it only inside a longer token is. Neither
/// refuses, and the completion check still requires every value.
#[test]
fn required_property_inline_warnings_skip_only_properties_the_prompt_names() {
    let doc = format!(
        concat!(
            "---\n",
            "agent: goose\n",
            "$schema:\n",
            "    summary: string(required)\n",
            "    score: number(required)\n",
            "    id: string(required)\n",
            "prompt: \"Review the page and set `summary` and `release-id` in its frontmatter.\"\n",
            "{}",
            "---\n",
            "Original body.\n",
        ),
        recorders("inline")
    );
    let stage = Stage::new("required-property-inline-mentions", &[("doc.md", &doc)]);

    let run = stage.run_editing(&["inline-compose", "doc.md"], "doc.md", None);

    assert!(!run.success, "{}", run.stderr);
    assert_eq!(stage.marked_launches(), 1, "{}", run.stderr);
    assert_eq!(warned_properties(&run.stderr, &["summary", "score", "id"]), ["id", "score"], "{}", run.stderr);
    assert!(!run.stderr.contains("Error: Required Prompt Property"), "inline never refuses: {}", run.stderr);
    assert_eq!(stage.events(), ["inline failure code=output/invalid-value", "inline finalize"], "{}", run.stderr);
}

/// A `required; eager` property is due at launch in both modes: supplied, the
/// run launches; absent and unattended, it fails with the missing-input
/// error before any launch.
#[test]
fn required_property_eager_is_due_at_launch_in_compose() {
    let doc = "---\nagent: goose\n$schema:\n    topic: string(required; eager)\n---\nTopic: {{ topic }}\n";
    let stage = Stage::new("required-property-eager-compose", &[("doc.md", doc)]);

    let supplied = stage.run(&["compose", "--set", r#"{"topic":"cats"}"#, "doc.md"]);
    assert!(supplied.success, "{}", supplied.stderr);
    assert_eq!(stage.launches(), 1, "{}", supplied.stderr);
    assert!(stage.prompt(1).contains("Topic: cats"), "{}", stage.prompt(1));

    let absent = stage.run(&["compose", "doc.md"]);
    assert!(!absent.success, "{}", absent.stderr);
    assert!(absent.stderr.contains("parameters/missing"), "{}", absent.stderr);
    assert_eq!(stage.launches(), 1, "no second launch: {}", absent.stderr);
}

#[test]
fn required_property_eager_is_due_at_launch_in_inline_compose() {
    let doc = "---\nagent: goose\n$schema:\n    topic: string(required; eager)\nprompt: \"Write about {{ topic }}.\"\n---\nOriginal body.\n";
    let stage = Stage::new("required-property-eager-inline", &[("doc.md", doc)]);

    let supplied = stage.run_editing(&["inline-compose", "--set", r#"{"topic":"cats"}"#, "doc.md"], "doc.md", None);
    assert!(supplied.success, "{}", supplied.stderr);
    assert_eq!(stage.marked_launches(), 1, "{}", supplied.stderr);

    fs::write(stage.path("doc.md"), doc).unwrap();
    let absent = stage.run_editing(&["inline-compose", "doc.md"], "doc.md", None);
    assert!(!absent.success, "{}", absent.stderr);
    assert!(absent.stderr.contains("parameters/missing"), "{}", absent.stderr);
    assert_eq!(stage.marked_launches(), 1, "no second launch: {}", absent.stderr);
}

/// A refusal of `document` is placed at its property's authored declaration
/// (`doc.md:{line}`), shown with the `marked` line.
fn assert_refusal_placed_at(case: &str, document: &str, line: usize, marked: &str) {
    let stage = Stage::new(
        "required-property-located-refusal",
        &[
            ("doc.md", document),
            ("a.yaml", "$schema:\n  mode: literal(a)\n"),
            ("schema.yaml", "$schema:\n  mode: literal(b)\n  revision: string(required)\n"),
        ],
    );

    let run = stage.run(&["compose", "doc.md"]);

    assert!(!run.success, "{case}: {}", run.stderr);
    assert_eq!(stage.launches(), 0, "{case}: {}", run.stderr);
    assert!(run.stderr.contains("Error: Required Prompt Property"), "{case}: {}", run.stderr);
    assert!(marks_in(stage.fixture.cwd(), &run.stderr, &format!("doc.md:{line}")), "{case}: at the declaration: {}", run.stderr);
    assert!(run.stderr.lines().any(|shown| shown.trim_end().ends_with(marked.trim())), "{case}: the declaration is shown: {}", run.stderr);
}

#[test]
fn required_property_refusal_is_placed_at_its_object_declaration() {
    assert_refusal_placed_at("object", &revision_doc(""), 4, "    revision: string(required)");
}

#[test]
fn required_property_refusal_is_placed_at_its_root_union_declaration() {
    assert_refusal_placed_at("root union", &union_doc(""), 5, "      revision: string(required)");
}

#[test]
fn required_property_refusal_is_placed_at_its_referenced_schema() {
    let referenced = format!(
        "---\nagent: goose\n$schema: ./schema.yaml\n{}---\nRevision: {{{{ revision || '(pending)' }}}}\n",
        recorders("doc")
    );
    assert_refusal_placed_at("referenced schema", &referenced, 3, "$schema: ./schema.yaml");
}

#[test]
fn required_property_refusal_is_placed_at_its_reference_in_a_sequence_of_references() {
    let references = format!(
        "---\nagent: goose\nmode: b\n$schema:\n    - ./a.yaml\n    - ./schema.yaml\n{}---\nRevision: {{{{ revision || '(pending)' }}}}\n",
        recorders("doc")
    );
    assert_refusal_placed_at("sequence of references", &references, 6, "    - ./schema.yaml");
}

/// A warning is placed at the declaration a refusal of it would be.
#[test]
fn required_property_warning_is_placed_at_its_declaration() {
    let stage = Stage::new(
        "required-property-located-warning",
        &[("doc.md", &revision_doc("start:\n    - when: \"write_it\"\n      then:\n          - set: {revision: \"ready\"}\n"))],
    );

    let run = stage.run(&["compose", "doc.md"]);

    assert!(warns_about(&run.stderr, "revision"), "{}", run.stderr);
    assert!(marks_in(stage.fixture.cwd(), &run.stderr, "doc.md:4"), "at the declaration: {}", run.stderr);
    assert!(run.stderr.lines().any(|shown| shown.trim_end().ends_with("revision: string(required)")), "{}", run.stderr);
}
