//! Level-1 process coverage for the staged boot of a document that authors
//! `initialize` (fix `2026-09-15-initialize-after-proxy`).
//!
//! `initialize` may create a file the document's own body includes, so no body
//! dependency may be dereferenced before it runs. Each entry path — direct
//! `compose`, `inline-compose`, an adopted proxy target, a loop-owning target's
//! first iteration, and a target a sequence task adopts inside the provider
//! harness — must run `initialize` exactly once, before body
//! discovery and before the provider launches, and must deliver a prompt that
//! includes what `initialize` created.
//!
//! The negative rows pin the boundaries that must not move: a file still
//! missing after `initialize` fails once through the document's own
//! `blocked`/`finalize`; a document without `initialize` fails eagerly exactly
//! as before; a dry run fires no lifecycle event; a `skip` ends the run before
//! any body read; and every `initialize` shell command is refused
//! before it can run.
//!
//! The provider is a fake `claude` that records the prompt it received and its
//! launch in the fixture workspace. Lifecycle markers use `append_line`, which
//! creates a missing relative target beside the document (here, the fixture
//! repository root).

use crate::common;

use common::{CliProcessFixture, InlineAgentStub, sh_quote, strip_ansi, write, write_executable};
use std::fs;
use std::path::PathBuf;

const GENERATED: &str = "generated/notes.md";
const GENERATED_MARKER: &str = "GENERATED-BY-INITIALIZE";
const BODY_MARKER: &str = "STAGED-BODY";

/// The `initialize` stack that creates the included file with content.
const CREATING_INITIALIZE: &str = "initialize:\n    \
     - {append_line: ['events.log', 'initialize']}\n    \
     - {ensure_file: 'generated/notes.md'}\n    \
     - {append_line: ['generated/notes.md', 'GENERATED-BY-INITIALIZE']}\n";

/// `blocked`/`finalize` markers, so a test can count the catch events.
const CATCH_MARKERS: &str = "blocked:\n    \
     - {append_line: ['events.log', 'blocked']}\n\
     finalize:\n    \
     - {append_line: ['events.log', 'finalize']}\n";

struct Staged {
    fixture: CliProcessFixture,
    events: PathBuf,
    prompt: PathBuf,
}

impl Staged {
    fn new(name: &str) -> Self {
        let fixture = CliProcessFixture::named(name);
        fixture.initialize_repository();
        fixture.seed_user_config();
        let events = fixture.cwd().join("events.log");
        let prompt = fixture.workspace_path().join("prompt.txt");
        Self {
            fixture,
            events,
            prompt,
        }
    }

    /// A compose provider that appends the prompt it received (argv and stdin)
    /// and a launch marker.
    fn install_compose_provider(&self) {
        write_executable(
            &self.fixture.bin_dir().join("claude"),
            &format!(
                "#!/bin/sh\n{{ printf '%s\\n' \"$@\"; cat; }} >> {prompt}\n\
                 printf 'provider-ran\\n' >> {events}\nexit 0\n",
                prompt = sh_quote(&self.prompt.display().to_string()),
                events = sh_quote(&self.events.display().to_string()),
            ),
        );
    }

    fn write_doc(&self, name: &str, text: &str) -> PathBuf {
        let path = self.fixture.cwd().join(name);
        write(&path, text);
        path
    }

    fn run(&self, args: &[&str]) -> (bool, String) {
        let output = self.fixture.command().args(args).output().unwrap();
        let text = format!(
            "{}{}",
            strip_ansi(&String::from_utf8_lossy(&output.stdout)),
            strip_ansi(&String::from_utf8_lossy(&output.stderr)),
        );
        (output.status.success(), text)
    }

    fn events(&self) -> Vec<String> {
        fs::read_to_string(&self.events)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    }

    fn prompt(&self) -> String {
        fs::read_to_string(&self.prompt).unwrap_or_default()
    }

    fn generated_exists(&self) -> bool {
        self.fixture.cwd().join(GENERATED).is_file()
    }
}

/// A document whose `initialize` creates the file its body includes.
fn creating_doc(extra_frontmatter: &str) -> String {
    format!(
        "---\ntitle: staged\n{extra_frontmatter}{CREATING_INITIALIZE}---\n\
         {BODY_MARKER} phase {{{{phase}}}}.\n\n::file {GENERATED}\n"
    )
}

fn assert_no_early_discovery(output: &str) {
    assert!(
        !output.contains("File not found") && !output.contains("TransclusionError"),
        "body discovery dereferenced the generated include before initialize ran:\n{output}"
    );
}

#[test]
fn compose_initialize_creates_a_file_the_body_includes() {
    let staged = Staged::new("staged-boot-direct");
    staged.install_compose_provider();
    let doc = staged.write_doc("doc.md", &creating_doc("phase: 1\n"));

    let (success, output) = staged.run(&["compose", doc.to_str().unwrap(), "-y", "--claude"]);

    assert_no_early_discovery(&output);
    assert!(success, "the staged compose run failed:\n{output}");
    assert_eq!(
        staged.events(),
        ["initialize", "provider-ran"],
        "initialize must run exactly once, before the provider:\n{output}"
    );
    let prompt = staged.prompt();
    assert!(prompt.contains(&format!("{BODY_MARKER} phase 1.")), "{prompt}");
    assert!(
        prompt.contains(GENERATED_MARKER),
        "the prompt must include the file initialize created:\n{prompt}"
    );
    assert!(
        !output.contains("approval"),
        "a staged document without a shell command asks for no approval:\n{output}"
    );
    assert!(!staged.fixture.audio_spool().exists());
}

#[test]
fn inline_compose_initialize_creates_a_file_the_prompt_includes() {
    let staged = Staged::new("staged-boot-inline");
    let doc_text = format!(
        "---\ntitle: staged inline\nprompt: |\n  Summarize the notes.\n\n  ::file {GENERATED}\n\
         {CREATING_INITIALIZE}---\noriginal body\n"
    );
    let doc = staged.write_doc("doc.md", &doc_text);
    let prelude = format!(
        "{{ printf '%s\\n' \"$@\"; cat; }} >> {prompt}\nprintf 'provider-ran\\n' >> {events}\n",
        prompt = sh_quote(&staged.prompt.display().to_string()),
        events = sh_quote(&staged.events.display().to_string()),
    );
    InlineAgentStub::new(&doc)
        .prelude(&prelude)
        .body("Agent-written body.\n")
        .install(staged.fixture.bin_dir(), "claude");

    let (success, output) =
        staged.run(&["inline-compose", doc.to_str().unwrap(), "-y", "--claude"]);

    assert_no_early_discovery(&output);
    assert!(success, "the staged inline-compose run failed:\n{output}");
    assert_eq!(staged.events(), ["initialize", "provider-ran"], "{output}");
    assert!(
        staged.prompt().contains(GENERATED_MARKER),
        "the inline prompt must include the file initialize created:\n{}",
        staged.prompt()
    );
    let written = fs::read_to_string(&doc).unwrap();
    assert!(written.contains("Agent-written body."), "{written}");
    assert!(
        written.contains("initialize:"),
        "the inline closure must keep the authored lifecycle:\n{written}"
    );
}

#[test]
fn a_proxied_target_initialize_creates_a_file_the_target_body_includes() {
    let staged = Staged::new("staged-boot-proxy");
    staged.install_compose_provider();
    staged.write_doc("target.md", &creating_doc("phase: 2\n"));
    let router = staged.write_doc(
        "router.md",
        "---\ntitle: router\ninitialize:\n    \
         - {append_line: ['events.log', 'router-initialize']}\n    \
         - {proxy: 'target.md'}\n---\nROUTER-BODY\n",
    );

    let (success, output) = staged.run(&["compose", router.to_str().unwrap(), "-y", "--claude"]);

    assert_no_early_discovery(&output);
    assert!(success, "the proxied staged run failed:\n{output}");
    assert_eq!(
        staged.events(),
        ["router-initialize", "initialize", "provider-ran"],
        "each document's initialize runs once, before the provider:\n{output}"
    );
    let prompt = staged.prompt();
    assert!(prompt.contains(&format!("{BODY_MARKER} phase 2.")), "{prompt}");
    assert!(prompt.contains(GENERATED_MARKER), "{prompt}");
    assert!(!prompt.contains("ROUTER-BODY"), "{prompt}");
}

#[test]
fn a_looping_target_first_iteration_includes_what_initialize_created() {
    let staged = Staged::new("staged-boot-loop");
    staged.install_compose_provider();
    staged.write_doc(
        "target.md",
        &creating_doc(
            "phase: 1\nloop:\n  until: \"phase > 1\"\n  action: \"increment(phase)\"\n  max: 5\n",
        ),
    );
    let router = staged.write_doc(
        "router.md",
        "---\ntitle: router\ninitialize:\n    \
         - {proxy: 'target.md'}\n---\nROUTER-BODY\n",
    );

    let (success, output) = staged.run(&["compose", router.to_str().unwrap(), "-y", "--claude"]);

    assert_no_early_discovery(&output);
    assert!(success, "the looping staged run failed:\n{output}");
    let events = staged.events();
    assert_eq!(
        events.iter().filter(|event| *event == "initialize").count(),
        1,
        "a loop emits initialize once across its iterations: {events:?}\n{output}"
    );
    assert_eq!(events.first().map(String::as_str), Some("initialize"), "{events:?}");
    assert_eq!(
        events.iter().filter(|event| *event == "provider-ran").count(),
        2,
        "the loop runs phase 1 and phase 2: {events:?}\n{output}"
    );
    let prompt = staged.prompt();
    assert!(prompt.contains(&format!("{BODY_MARKER} phase 1.")), "{prompt}");
    assert!(prompt.contains(&format!("{BODY_MARKER} phase 2.")), "{prompt}");
    assert_eq!(
        prompt.matches(GENERATED_MARKER).count(),
        2,
        "both iterations include the file initialize created:\n{prompt}"
    );
}

/// A sequence prompt task carries its own task ledger, so its prompt's
/// `initialize` proxy surfaces to the command-level coordinator, which adopts
/// the target as it does for `compose`. The adopted target's boot must read
/// only its lifecycle surface before its own `initialize`.
#[test]
fn a_sequence_task_proxy_target_initialize_creates_a_file_its_body_includes() {
    let staged = Staged::new("staged-boot-sequence-task");
    staged.install_compose_provider();
    staged.write_doc("target.md", &creating_doc("phase: 3\n"));
    staged.write_doc(
        "router.md",
        "---\ntitle: router\ninitialize:\n    \
         - {append_line: ['events.log', 'router-initialize']}\n    \
         - {proxy: 'target.md'}\n---\nROUTER-BODY\n",
    );
    let sequence = staged.write_doc(
        "seq.yaml",
        "kind: sequence\nsequence:\n    - name: one\n      prompt: router.md\n",
    );

    let (success, output) =
        staged.run(&["sequence", sequence.to_str().unwrap(), "-y", "--claude"]);

    assert_no_early_discovery(&output);
    assert!(success, "the sequence task's staged target failed:\n{output}");
    assert_eq!(
        staged.events(),
        ["router-initialize", "initialize", "provider-ran"],
        "{output}"
    );
    let prompt = staged.prompt();
    assert!(prompt.contains(&format!("{BODY_MARKER} phase 3.")), "{prompt}");
    assert!(prompt.contains(GENERATED_MARKER), "{prompt}");
}

/// AC8: a file still missing after `initialize` fails through its typed
/// diagnostic once, via the document's own `blocked`/`finalize`, and the
/// provider never launches.
#[test]
fn a_file_still_missing_after_initialize_blocks_once_without_launching() {
    let staged = Staged::new("staged-boot-still-missing");
    staged.install_compose_provider();
    let doc = staged.write_doc(
        "doc.md",
        &format!(
            "---\ntitle: never creates\ninitialize:\n    \
             - {{append_line: ['events.log', 'initialize']}}\n\
             {CATCH_MARKERS}---\n{BODY_MARKER}\n\n::file {GENERATED}\n"
        ),
    );

    let (success, output) = staged.run(&["compose", doc.to_str().unwrap(), "-y", "--claude"]);

    assert!(!success, "a missing include after initialize must fail:\n{output}");
    assert_eq!(
        output.matches("(transclude/missing-file)").count(),
        1,
        "the typed missing-file diagnostic renders exactly once:\n{output}"
    );
    assert!(output.contains(GENERATED), "{output}");
    assert_eq!(
        staged.events(),
        ["initialize", "blocked", "finalize"],
        "the stabilized-reread failure routes through blocked/finalize once:\n{output}"
    );
    assert!(!staged.prompt.exists(), "the provider must not launch:\n{output}");
}

/// AC11: a document without `initialize` keeps its eager discovery — the
/// missing include fails before any lifecycle event, as it always has.
#[test]
fn a_document_without_initialize_still_fails_eagerly_on_a_missing_include() {
    let staged = Staged::new("staged-boot-eager");
    staged.install_compose_provider();
    let doc = staged.write_doc(
        "doc.md",
        &format!("---\ntitle: eager\n{CATCH_MARKERS}---\n{BODY_MARKER}\n\n::file {GENERATED}\n"),
    );

    let (success, output) = staged.run(&["compose", doc.to_str().unwrap(), "-y", "--claude"]);

    assert!(!success, "{output}");
    assert!(
        output.contains("(transclude/missing-file)") && output.contains(GENERATED),
        "the eager boundary keeps its typed diagnostic:\n{output}"
    );
    assert!(
        staged.events().is_empty(),
        "eager discovery fails before any lifecycle event:\n{output}"
    );
    assert!(!staged.prompt.exists(), "{output}");
}

/// A dry run has no `initialize` side effect, and the include only
/// `initialize` creates is not checked as known only at launch, never
/// reported missing.
#[test]
fn a_dry_run_never_runs_initialize_and_leaves_the_initialized_include_unchecked() {
    let staged = Staged::new("staged-boot-dry-run");
    staged.install_compose_provider();
    let doc = staged.write_doc("doc.md", &creating_doc("phase: 1\n"));

    let (success, output) =
        staged.run(&["compose", doc.to_str().unwrap(), "--dry-run", "--claude"]);

    assert!(success, "{output}");
    assert!(!output.contains("file not found in `::file`"), "{output}");
    assert!(output.contains("not checked: transclusion"), "{output}");
    assert!(staged.events().is_empty(), "dry run fires no lifecycle event:\n{output}");
    assert!(!staged.generated_exists(), "dry run must not create the file:\n{output}");
    assert!(!staged.prompt.exists(), "{output}");
}

/// A `skip` in `initialize` ends the run cleanly before any body read, so an
/// include nothing will ever create is never dereferenced.
#[test]
fn an_initialize_skip_ends_the_run_before_the_body_is_discovered() {
    let staged = Staged::new("staged-boot-skip");
    staged.install_compose_provider();
    let doc = staged.write_doc(
        "doc.md",
        &format!(
            "---\ntitle: skipped\ninitialize:\n    \
             - {{append_line: ['events.log', 'initialize']}}\n    \
             - skip\n{CATCH_MARKERS}---\n{BODY_MARKER}\n\n::file {GENERATED}\n"
        ),
    );

    let (success, output) = staged.run(&["compose", doc.to_str().unwrap(), "-y", "--claude"]);

    assert_no_early_discovery(&output);
    assert!(success, "a skip ends the run successfully:\n{output}");
    assert_eq!(staged.events(), ["initialize"], "{output}");
    assert!(!staged.prompt.exists(), "{output}");
}

/// R2/AC5: an initialization shell is an authoring error before body discovery,
/// so the refusal names the forbidden action rather than the missing include.
#[test]
fn an_unapproved_initialize_shell_is_refused_before_the_body_is_discovered() {
    let staged = Staged::new("staged-boot-gate");
    staged.install_compose_provider();
    let effect = staged.fixture.workspace_path().join("initialize-effect.txt");
    let doc = staged.write_doc(
        "doc.md",
        &format!(
            "---\ntitle: gated\ninitialize:\n    \
             - {{shell: \"touch {effect}\"}}\n\
             {CATCH_MARKERS}---\n{BODY_MARKER}\n\n::file {GENERATED}\n",
            effect = effect.display(),
        ),
    );

    let (success, output) = staged.run(&["compose", doc.to_str().unwrap(), "--claude"]);

    assert!(!success, "{output}");
    const EXPLANATION: &str = "The `shell` action at `initialize[0].shell` runs in the `initialize` event. Initialization is shell-free: it runs before the shell preflight approves any command, so no approval or whitelist can let a command run there.";
    const REMEDY: &str = "Move the command to `start` or a later event.";
    const OVERLAY: &str = "If a `proxy` overlay installed the action, change the overlay in the document that wrote it; the location below names that document.";
    const UNPREPARED: &str = "The message for this event could not be prepared.";
    let entry = output.find("■ Error: Shell Not Allowed in Initialize").map(|at| &output[at..]).unwrap_or_else(|| panic!("{output}"));
    let words = common::report_words(entry);
    assert!(words.starts_with("■ Error: Shell Not Allowed in Initialize: initialize[0].shell (lifecycle/not-allowed/shell)"), "{output}");
    assert!(words.contains(&format!("{EXPLANATION} {REMEDY} {OVERLAY} doc.md")), "{output}");
    assert_eq!(output.matches("(lifecycle/not-allowed/shell)").count(), 1, "{output}");
    assert!(!output.contains(UNPREPARED), "{output}");
    // The producer captures no source site, so the entry ends at its one location link.
    let rows: Vec<&str> = entry.lines().map(str::trim_end).filter(|row| !row.is_empty()).collect();
    assert_eq!(rows.iter().filter(|row| **row == "┃ doc.md").count(), 1, "{output}");
    assert_eq!(rows.last(), Some(&"┃ doc.md"), "{output}");
    assert!(!entry.contains('▶') && !entry.contains('│') && !entry.contains("touch"), "{output}");
    assert_no_early_discovery(&output);
    assert!(!effect.exists(), "the unapproved command ran:\n{output}");
    assert!(
        staged.events().is_empty(),
        "a refused gate precedes the document's lifecycle, so nothing is caught:\n{output}"
    );
    assert!(!staged.prompt.exists(), "{output}");

    // The refusal precedes the document's lifecycle, so no handler reads it: the
    // passive check's envelope is its machine view.
    let checked = staged.fixture.command().args(["compose", doc.to_str().unwrap(), "--claude", "--dry-run", "--json"]).output().unwrap();
    let envelope: serde_json::Value = serde_json::from_slice(&checked.stdout)
        .unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&checked.stderr)));
    let rows: Vec<&serde_json::Value> = envelope["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"] == "lifecycle/not-allowed/shell").collect();
    let [row] = rows.as_slice() else { panic!("{envelope:#}") };
    assert_eq!(row["title"], "Shell Not Allowed in Initialize: initialize[0].shell", "{row:#}");
    // Closed detail: the members the template declares, and no prose member.
    assert_eq!(
        row["detail"],
        serde_json::json!({
            "reason": "initialize_shell",
            "property": "initialize[0].shell",
            "action": "shell",
            "event": "initialize",
            "certain": true,
        }),
        "{row:#}"
    );
    let message = row["message"].as_str().unwrap();
    assert_eq!(message, format!("{EXPLANATION}\n\n{REMEDY}\n\n{OVERLAY}"), "the message is the template's prose alone");
    assert!(!message.contains("::code") && !message.contains("touch"), "{message}");
    assert!(row.get("hint").is_none() && row.get("notes").is_none(), "{row:#}");
    assert!(!effect.exists() && staged.events().is_empty() && !staged.prompt.exists(), "the check ran or launched something: {envelope:#}");
}

#[test]
fn initialize_shells_are_forbidden_even_with_yolo_across_entry_paths() {
    for (command, proxy, looping) in [
        ("compose", false, false),
        ("inline-compose", false, false),
        ("compose", true, false),
        ("inline-compose", true, false),
        ("compose", false, true),
        ("sequence", true, false),
    ] {
        let staged = Staged::new("initialize-shell-prohibited");
        staged.install_compose_provider();
        let effect = staged.fixture.workspace_path().join("forbidden.txt");
        staged.write_doc("target.md", &format!(
            "---\nprompt: Do the task\n{}initialize:\n    - when: 'false'\n      then: {{shell: \"touch {}\"}}\n---\nBody\n",
            if looping { "loop:\n  until: 'true'\n  max: 2\n" } else { "" }, effect.display(),
        ));
        staged.write_doc("router.md", "---\nprompt: Route the task\ninitialize:\n    - {proxy: './target.md'}\n---\nRouter\n");
        staged.write_doc("seq.yaml", "kind: sequence\nsequence:\n  - name: one\n    prompt: router.md\n");
        common::write_shell_permissions(staged.fixture.home(), "prefix touch\n");
        let entry = if command == "sequence" { "seq.yaml" } else if proxy { "router.md" } else { "target.md" };
        let (success, output) = staged.run(&[command, entry, "--claude", "-y"]);
        assert!(!success, "{command}, proxy={proxy}, looping={looping}: {output}");
        let words = common::report_words(&output);
        assert!(words.contains("(lifecycle/not-allowed/shell)") && words.contains("Initialization is shell-free"), "{output}");
        assert!(!effect.exists(), "{output}");
        assert!(!staged.prompt.exists(), "provider launched: {output}");
    }
}

mod early_catch_shells_cannot_run_or_enable_another_catch_shell {
    use super::*;

    const TRIGGERS: [&str; 7] = ["missing", "error", "proxy", "evaluation", "schema", "audit", "adopted"];

    macro_rules! trigger_tests {
        ($($test:ident => $trigger:literal),* $(,)?) => {
            $(#[test] fn $test() { assert_catch_shells_refused($trigger); })*

            #[test]
            fn every_row_has_a_listed_test() {
                assert_eq!(TRIGGERS, [$($trigger),*]);
            }
        };
    }

    trigger_tests! {
        a_missing_include => "missing",
        an_initialize_error => "error",
        a_failed_proxy => "proxy",
        an_evaluation_error => "evaluation",
        a_schema_failure => "schema",
        a_refused_audit => "audit",
        an_adopted_proxy_target => "adopted",
    }

    fn assert_catch_shells_refused(trigger: &str) {
        for yolo in [false, true] {
            let staged = Staged::new("early-catch-shell-prohibited");
            staged.install_compose_provider();
            let action = match trigger {
                "error" => "{error: 'INITIALIZE-ERROR'}",
                "proxy" => "{proxy: './missing-target.md'}",
                _ => "{ensure_file: 'initialized.md'}",
            };
            let body = match trigger {
                "schema" => "Body",
                "audit" => "::shell rm forbidden.txt",
                _ => "::file ./missing.md",
            };
            let schema = if trigger == "schema" { "$schema:\n  required_value: string(required)\n" } else { "" };
            let mut catches = String::new();
            for event in ["blocked", "failure", "finalize"] {
                let marker = staged.fixture.workspace_path().join(format!("{event}-shell"));
                catches.push_str(&format!(
                    "{event}:\n    - {{append_line: ['events.log', '{event}']}}\n",
                ));
                if trigger == "evaluation" && event == "blocked" {
                    catches.push_str("    - {info: '{{ definitely_missing_value }}'}\n");
                }
                catches.push_str(&format!(
                    "    - shell:\n        command: \"touch {}\"\n        no_error: true\n", marker.display(),
                ));
            }
            staged.write_doc("doc.md", &format!(
                "---\n{schema}initialize:\n    - {action}\n{catches}---\n{body}\n",
            ));
            staged.write_doc("router.md", "---\ninitialize:\n    - {proxy: './doc.md'}\n---\nRouter\n");
            staged.write_doc("seq.yaml", "kind: sequence\nsequence:\n  - name: one\n    prompt: router.md\n");
            let mut args = if trigger == "adopted" {
                vec!["sequence", "seq.yaml", "--claude"]
            } else {
                vec!["compose", "doc.md", "--claude"]
            };
            if yolo { args.push("-y"); }
            let (success, output) = staged.run(&args);
            assert!(!success, "{trigger}, yolo={yolo}: {output}");
            assert!(common::report_words(&output).contains("before the shell preflight approved any command"), "{trigger}: {output}");
            for event in ["blocked", "failure", "finalize"] {
                assert!(!staged.fixture.workspace_path().join(format!("{event}-shell")).exists(), "{trigger}: {output}");
                assert!(staged.events().iter().filter(|value| *value == event).count() <= 1, "catch repeated: {output}");
            }
            let expected = if trigger == "error" {
                vec!["failure", "finalize"]
            } else {
                vec!["blocked", "failure", "finalize"]
            };
            assert_eq!(staged.events(), expected, "{trigger}: {output}");
            assert!(!staged.prompt.exists(), "provider launched: {output}");
        }
    }
}

/// Review 1's reproduction: a non-shell `initialize`, a still-missing body
/// include, and plain shell actions in `blocked`/`finalize`. It once ran both
/// shells before any approval. Each entry that reaches the shared staged boot —
/// direct, an adopted proxy target, and a loop-owning target — must refuse
/// both, route each catch once, and never launch the provider.
fn the_reviewed_early_catch_shell_trigger_is_refused(entry: &str, looping: bool, yolo: bool) {
    const LOOP: &str = "phase: 1\nloop:\n  until: 'phase > 1'\n  action: 'increment(phase)'\n  max: 5\n";
    let staged = Staged::new("reviewed-early-catch-shell");
    staged.install_compose_provider();
    let blocked = staged.fixture.workspace_path().join("unapproved-blocked");
    let finalize = staged.fixture.workspace_path().join("unapproved-finalize");
    staged.write_doc("doc.md", &format!(
        "---\n{}initialize:\n    - {{ensure_file: marker.md}}\n\
         blocked:\n    - {{append_line: ['events.log', 'blocked']}}\n    \
         - {{shell: \"touch {}\"}}\n\
         finalize:\n    - {{append_line: ['events.log', 'finalize']}}\n    \
         - {{shell: \"touch {}\"}}\n---\n::file ./missing.md\n",
        if looping { LOOP } else { "" }, blocked.display(), finalize.display(),
    ));
    staged.write_doc("router.md", "---\ninitialize:\n    - {proxy: './doc.md'}\n---\nRouter\n");
    let mut args = vec!["compose", entry, "--claude"];
    if yolo {
        args.push("-y");
    }

    let (success, output) = staged.run(&args);

    assert!(!success, "{output}");
    assert_eq!(common::report_words(&output).matches("before the shell preflight approved any command").count(), 2, "{output}");
    assert!(!blocked.exists() && !finalize.exists(), "a catch shell ran:\n{output}");
    assert_eq!(staged.events(), ["blocked", "finalize"], "{output}");
    assert!(!staged.prompt.exists(), "provider launched:\n{output}");
}

// One test per entry path: each spawns the CLI, and eight spawns in one test
// pass 5 s on a loaded runner.
macro_rules! early_catch_shell_entries {
    ($($name:ident: ($entry:literal, $looping:literal, $yolo:literal),)+) => {
        mod the_reviewed_early_catch_shell_trigger_is_refused_on_every_entry_path {
            $(#[test] fn $name() { super::the_reviewed_early_catch_shell_trigger_is_refused($entry, $looping, $yolo); })+

            #[test]
            fn every_entry_path_has_a_test() {
                let mut expected = Vec::new();
                for entry in ["doc.md", "router.md"] {
                    for looping in [false, true] {
                        for yolo in [false, true] {
                            expected.push((entry, looping, yolo));
                        }
                    }
                }
                assert_eq!(vec![$(($entry, $looping, $yolo)),+], expected);
            }
        }
    };
}
early_catch_shell_entries! {
    direct: ("doc.md", false, false),
    direct_yolo: ("doc.md", false, true),
    direct_looping: ("doc.md", true, false),
    direct_looping_yolo: ("doc.md", true, true),
    proxied: ("router.md", false, false),
    proxied_yolo: ("router.md", false, true),
    proxied_looping: ("router.md", true, false),
    proxied_looping_yolo: ("router.md", true, true),
}

#[test]
fn approved_start_shell_runs_once_after_shell_free_initialization() {
    let staged = Staged::new("post-preflight-shell");
    staged.install_compose_provider();
    let effect = staged.fixture.workspace_path().join("start-shell.txt");
    staged.write_doc("doc.md", &format!(
        "---\n{CREATING_INITIALIZE}start:\n    - {{shell: \"printf 'ran\\n' >> {}\"}}\n---\n::file {GENERATED}\n",
        effect.display(),
    ));
    // The rule's command holds a newline, which `write_shell_permissions`
    // would read as two rules.
    let rule = format!("exact printf 'ran\n' >> {}", effect.display());
    common::write(
        &staged.fixture.home().join(".darkmatter.yaml"),
        &format!("permissions:\n  shell-commands: [{}]\n", serde_json::to_string(&rule).unwrap()),
    );
    let (success, output) = staged.run(&["compose", "doc.md", "--claude", "-y"]);
    assert!(success, "{output}");
    assert_eq!(fs::read_to_string(effect).unwrap(), "ran\n", "{output}");
    assert_eq!(staged.events(), ["initialize", "provider-ran"], "{output}");
}
