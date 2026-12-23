//! What a `proxy` or `prep` target reads of the document that called it,
//! observed through the CLI: the caller's state beneath the target's own
//! frontmatter, the call's `with:` above it, and the invocation's setters
//! above both.
//!
//! Each document launches a recording stub provider, so the recorded prompts
//! are what each one read, in launch order.

use std::fs;

use crate::common::{CliProcessFixture, launch_recorder, strip_ansi};

struct Run {
    code: Option<i32>,
    prompts: Vec<String>,
    launches: Vec<Vec<String>>,
    /// The lines the documents appended to `trace.log`.
    trace: Vec<String>,
    /// The names in the fixture directory once the run ended.
    left: Vec<String>,
    stdout: String,
    stderr: String,
}

/// Run the command `build` makes with `files` written into the fixture and
/// `claude` and `codex` stubs whose behavior after recording is `behavior`
/// (shell). The stubs share one launch order.
fn run_command(files: &[(&str, &str)], behavior: &str, build: impl FnOnce(&CliProcessFixture) -> assert_cmd::Command) -> Run {
    let fixture = CliProcessFixture::named("lifecycle-handoff-state");
    fixture.seed_user_config();
    for (name, text) in files {
        let path = fixture.cwd().join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    launch_recorder::install(&fixture, "codex", behavior);
    let recordings = launch_recorder::install(&fixture, "claude", behavior);
    let output = build(&fixture).output().unwrap();
    let mut left: Vec<String> = fs::read_dir(fixture.cwd()).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    left.sort();
    Run {
        code: output.status.code(),
        prompts: launch_recorder::prompts(&recordings).iter().map(|prompt| prompt.trim().to_string()).collect(),
        launches: launch_recorder::launches(&recordings),
        trace: fs::read_to_string(fixture.cwd().join("trace.log")).unwrap_or_default().lines().map(str::to_string).collect(),
        left,
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: strip_ansi(&String::from_utf8_lossy(&output.stderr)),
    }
}

/// Run `claudine <args> <entry>` with `files` written into the fixture and
/// stubs whose behavior after recording is `behavior` (shell).
fn run_with(args: &[&str], files: &[(&str, &str)], entry: &str, setters: &[&str], behavior: &str) -> Run {
    run_command(files, behavior, |fixture| {
        let mut command = fixture.command();
        command.args(args).arg(fixture.cwd().join(entry)).args(setters);
        command
    })
}

/// Run `claudine <args>` from the fixture directory. No flag names a
/// provider, so each document launches the agent its own state selects.
fn run_unflagged(files: &[(&str, &str)], args: &[&str], behavior: &str) -> Run {
    run_command(files, behavior, |fixture| {
        let mut command = fixture.command();
        command.args(args);
        command
    })
}

const OK: &str = "printf 'ok\\n'";

/// Each launch as the provider's binary, its `--model`, and the prompt it
/// read, in launch order.
fn launched(run: &Run) -> Vec<(&str, &str, &str)> {
    run.launches
        .iter()
        .zip(&run.prompts)
        .map(|(argv, prompt)| {
            let model = argv.iter().position(|arg| arg == "--model").and_then(|at| argv.get(at + 1)).map_or("", String::as_str);
            (argv[0].as_str(), model, prompt.as_str())
        })
        .collect()
}

fn assert_launched(run: &Run, expected: &[(&str, &str, &str)]) {
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(launched(run), expected, "stderr:\n{}", run.stderr);
}

/// `claudine compose --claude --yolo <entry>`.
fn compose(files: &[(&str, &str)], entry: &str) -> Run {
    run_with(&["compose", "--claude", "--yolo"], files, entry, &[], "printf 'ok\\n'")
}

fn assert_prompts(run: &Run, expected: &[&str]) {
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert_eq!(run.prompts, expected, "stderr:\n{}", run.stderr);
}

/// A router whose `event` makes `call` (a `proxy` or `prep` item).
fn router(state: &str, event: &str, call: &str) -> String {
    format!("---\n{state}{event}:\n  - {call}\n---\nRouter body\n")
}

const READS_TOPIC: &str = "Review {{ topic }}.\n";

/// The spec's two-file reproduction: the target authors nothing and no flag
/// names a provider, so it launches at all only by inheriting the router's
/// agent, and reads the router's model and topic.
#[test]
fn a_target_that_authors_nothing_runs_on_its_routers_agent_model_and_topic() {
    let state = "agent: claude\nmodel: claude-test-model\ntopic: auth\n";
    for (call, expected) in [
        ("proxy: \"./target.md\"", vec!["Review auth."]),
        ("prep: \"./target.md\"", vec!["Review auth.", "Router body"]),
    ] {
        let files = [("router.md", router(state, "initialize", call)), ("target.md", READS_TOPIC.to_string())];
        let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
        let run = run_with(&["compose", "--yolo"], &files, "router.md", &[], "printf 'ok\\n'");
        assert_prompts(&run, &expected);
        assert!(
            launch_recorder::occurrences(&run.launches[0], &["--model", "claude-test-model"]) == 1,
            "{call}: the target launches with the router's model: {:?}",
            run.launches[0]
        );
    }
}

/// The handoff captures the same state from every event that can fire it.
#[test]
fn every_dispatch_path_hands_the_sources_state_to_its_target() {
    let target = ("target.md", "Target {{ topic }}\n");
    for (event, expected) in [
        ("initialize", vec!["Target auth"]),
        ("start", vec!["Target auth"]),
        ("success", vec!["Router body", "Target auth"]),
    ] {
        let source = router("topic: auth\n", event, "proxy: \"./target.md\"");
        let run = compose(&[("router.md", &source), target], "router.md");
        assert_prompts(&run, &expected);
    }

    let looping = "---\nn: 0\ntopic: auth\nloop:\n  while: \"n < 2\"\n  action: \"increment(n)\"\nstart:\n  - proxy: \"./target.md\"\n---\nLoop body\n";
    let run = compose(&[("router.md", looping), target], "router.md");
    assert_prompts(&run, &["Target auth"]);
}

/// A `with:` that is omitted and one that is empty hand over the same inputs.
#[test]
fn an_omitted_and_an_empty_with_agree() {
    let target = ("target.md", "---\nowner: target\n---\n{{ topic }} {{ owner }}\n");
    for verb in ["proxy", "prep"] {
        let mut seen = Vec::new();
        for call in [format!("{verb}: \"./target.md\""), format!("{verb}: {{ target: \"./target.md\", with: {{}} }}")] {
            let source = router("topic: auth\nowner: router\n", "initialize", &call);
            let run = compose(&[("router.md", &source), target], "router.md");
            assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
            seen.push(run.prompts[0].clone());
        }
        assert_eq!(seen, ["auth target", "auth target"], "{verb}");
    }
}

/// Lowest to highest: the router's state, the target's own frontmatter, the
/// call's `with:`, and the invocation's setter.
#[test]
fn each_input_outranks_the_one_beneath_it() {
    let target = ("target.md", "---\nowner: target\n---\n{{ topic }} {{ owner }}\n");
    let state = "topic: auth\nowner: router\n";
    for verb in ["proxy", "prep"] {
        let plain = router(state, "initialize", &format!("{verb}: \"./target.md\""));
        let with = router(state, "initialize", &format!("{verb}: {{ target: \"./target.md\", with: {{ owner: handed }} }}"));

        let run = compose(&[("router.md", &plain), target], "router.md");
        assert_eq!(run.prompts.first().map(String::as_str), Some("auth target"), "{verb}: stderr:\n{}", run.stderr);

        let run = compose(&[("router.md", &with), target], "router.md");
        assert_eq!(run.prompts.first().map(String::as_str), Some("auth handed"), "{verb}: stderr:\n{}", run.stderr);

        let run = run_with(&["compose", "--claude", "--yolo"], &[("router.md", &with), target], "router.md", &["owner=typed"], "printf 'ok\\n'");
        assert_eq!(run.prompts.first().map(String::as_str), Some("auth typed"), "{verb}: stderr:\n{}", run.stderr);
    }
}

/// A null `with:` value masks both the router's value and the target's own,
/// and the target's fallback is still consulted.
#[test]
fn a_null_with_value_clears_the_key_and_leaves_the_fallback() {
    let call = "proxy: { target: \"./target.md\", with: { topic: null, owner: null } }";
    let source = router("topic: auth\nowner: router\n", "initialize", call);
    let target = "---\nowner: target\ndefault-values:\n  topic: fallback\n---\n[{{ topic }}] [{{ owner }}]\n";
    let run = compose(&[("router.md", &source), ("target.md", target)], "router.md");
    assert_prompts(&run, &["[fallback] []"]);
}

/// Three documents: the first's state and its `with:` reach the last at
/// inherited priority, the middle one's runtime write travels with them, and
/// the last one's own value wins over all of it.
#[test]
fn a_chain_passes_earlier_state_and_writes_beneath_the_last_documents_own() {
    let first = router("origin: first\n", "initialize", "proxy: { target: \"./middle.md\", with: { handed: by-first, owned: by-first } }");
    let middle = "---\ninitialize:\n  - set: { written: by-middle }\n  - proxy: \"./last.md\"\n---\nMiddle body\n";
    let last = "---\nowned: by-last\n---\n{{ origin }} {{ handed }} {{ owned }} {{ written }}\n";
    let run = compose(&[("router.md", &first), ("middle.md", middle), ("last.md", last)], "router.md");
    assert_prompts(&run, &["first by-first by-last by-middle"]);
}

/// A `retry.with` value belongs to the retried attempt alone: a handoff that
/// attempt makes passes the document's own value.
#[test]
fn a_retry_overlay_is_not_part_of_the_state_a_handoff_passes() {
    let source = "---\nreason: authored\nfailure:\n  - retry: { max_attempts: 2, with: { reason: flaky } }\nstart:\n  - when: \"reason == 'flaky'\"\n    then:\n      - proxy: \"./target.md\"\n---\nSource {{ reason }}\n";
    let target = "Target {{ reason }}\n";
    // The first launch fails; the retried attempt hands off at `start`.
    let run = run_with(
        &["compose", "--claude", "--yolo"],
        &[("router.md", source), ("target.md", target)],
        "router.md",
        &[],
        "if [ \"$n\" = 0 ]; then exit 1; fi\nprintf 'ok\\n'",
    );
    assert_prompts(&run, &["Source authored", "Target authored"]);
}

/// A `prep` target reads its caller's state, with what the same stack wrote
/// before the call, and nothing it writes comes back: the caller's next item
/// reads the caller's own values.
#[test]
fn a_prep_target_reads_its_callers_state_and_keeps_its_own_writes() {
    let caller = "---\nnote: caller\narea: billing\nstart:\n  - set: { stage: written }\n  - prep: \"./helper.md\"\n  - append_line: [trace.log, \"caller {{ note }} [{{ added }}]\"]\n---\nCaller body\n";
    let helper = "---\ninitialize:\n  - append_line: [trace.log, \"helper {{ note }} {{ area }} {{ stage }}\"]\n  - set: { note: helper, added: by-helper }\n  - append_line: [trace.log, \"helper wrote {{ note }} [{{ added }}]\"]\n---\nHelper {{ area }}\n";
    let run = compose(&[("caller.md", caller), ("helper.md", helper)], "caller.md");
    assert_prompts(&run, &["Helper billing", "Caller body"]);
    assert_eq!(run.trace, ["helper caller billing written", "helper wrote helper [by-helper]", "caller caller []"], "stderr:\n{}", run.stderr);
}

/// A `prep` whose target is a sequence passes the same state: the sequence's
/// rows read the caller's values beneath the sequence's own.
#[test]
fn a_prep_to_a_sequence_passes_the_callers_state_to_its_rows() {
    let caller = "---\narea: billing\nowner: caller\nstart:\n  - prep: { target: \"./helper.yaml\", with: { stage: prepared } }\n---\nCaller body\n";
    let helper = "kind: sequence\nowner: helper\nsequence:\n  - name: row\n    prompt: \"./row.md\"\n";
    let row = "Row {{ area }} {{ owner }} {{ stage }}\n";
    let run = compose(&[("caller.md", caller), ("helper.yaml", helper), ("row.md", row)], "caller.md");
    assert_prompts(&run, &["Row billing helper prepared", "Caller body"]);
}

/// A root sequence's `proxy` hands its state, with what its events wrote, to
/// the document it names.
#[test]
fn a_root_sequence_handoff_passes_its_state_and_writes() {
    let sequence = "kind: sequence\ntopic: auth\ninitialize:\n  - set: { written: by-root }\n  - proxy: \"./target.md\"\nsequence:\n  - name: never\n    prompt: \"./never.md\"\n";
    let target = "Target {{ topic }} {{ written }}\n";
    let run = run_with(
        &["sequence", "--claude", "--yolo"],
        &[("seq.yaml", sequence), ("target.md", target), ("never.md", "Never\n")],
        "seq.yaml",
        &[],
        "printf 'ok\\n'",
    );
    assert_prompts(&run, &["Target auth by-root"]);
}

/// A step's document that hands off passes its own state, which already
/// holds what the sequence passed the step.
#[test]
fn a_step_handoff_passes_the_steps_state_with_what_the_sequence_gave_it() {
    let sequence = "kind: sequence\narea: billing\nsequence:\n  - name: one\n    prompt: \"./step.md\"\n    with: { handed: by-task }\n";
    let step = "---\ntopic: auth\nstart:\n  - proxy: \"./target.md\"\n---\nStep body\n";
    let target = "---\ntopic: target\n---\nTarget {{ area }} {{ handed }} {{ topic }}\n";
    let run = run_with(
        &["sequence", "--claude", "--yolo"],
        &[("seq.yaml", sequence), ("step.md", step), ("target.md", target)],
        "seq.yaml",
        &[],
        "printf 'ok\\n'",
    );
    assert_prompts(&run, &["Target billing by-task target"]);
}

/// A handoff rewrites neither document.
#[test]
fn a_handoff_leaves_both_documents_as_authored() {
    let source = router("topic: auth\n", "initialize", "proxy: { target: \"./target.md\", with: { owner: handed } }");
    let target = "---\nowner: target\n---\n{{ topic }} {{ owner }}\n";
    let fixture = CliProcessFixture::named("lifecycle-handoff-bytes");
    fixture.seed_user_config();
    fs::write(fixture.cwd().join("router.md"), &source).unwrap();
    fs::write(fixture.cwd().join("target.md"), target).unwrap();
    let recordings = launch_recorder::install(&fixture, "claude", "printf 'ok\\n'");
    let output = fixture.command().args(["compose", "--claude", "--yolo"]).arg(fixture.cwd().join("router.md")).output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(launch_recorder::prompts(&recordings).len(), 1);
    assert_eq!(fs::read_to_string(fixture.cwd().join("router.md")).unwrap(), source);
    assert_eq!(fs::read_to_string(fixture.cwd().join("target.md")).unwrap(), target);
}

/// The state the spec's router authors: every target below authors nothing,
/// so the provider and model it launches with are the ones it inherited.
const CODEX_ROUTER: &str = "agent: codex\nmodel: gpt-6.2-sol\ntopic: auth\n";
const ON_CODEX: (&str, &str) = ("codex", "gpt-6.2-sol");

fn on_codex(prompt: &str) -> (&str, &str, &str) {
    (ON_CODEX.0, ON_CODEX.1, prompt)
}

/// One test per way a document reaches another: `claudine <command> <entry>`
/// over `files`, then every launch as provider, model, and prompt.
macro_rules! inherited_launch {
    ($($(#[$doc:meta])* $name:ident: $command:literal $entry:literal, [$(($file:literal, $text:expr)),+ $(,)?] => [$($expected:expr),+ $(,)?];)+) => {$(
        $(#[$doc])*
        #[test]
        fn $name() {
            let files = [$(($file, String::from($text))),+];
            let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
            let run = run_unflagged(&files, &[$command, $entry], OK);
            assert_launched(&run, &[$($expected),+]);
        }
    )+};
}

inherited_launch! {
    /// The spec's reproduction, as written: `claudine compose ./router.md`.
    the_specs_router_launches_its_target_on_codex_with_its_model_and_topic: "compose" "./router.md", [
        ("router.md", "---\nagent: codex\nmodel: gpt-6.2-sol\ntopic: auth\ninitialize:\n    - proxy: \"./target.md\"\n---\n"),
        ("target.md", READS_TOPIC),
    ] => [on_codex("Review auth.")];

    a_terminal_proxy_launches_its_target_on_the_routers_provider_and_model: "compose" "./router.md", [
        ("router.md", router(CODEX_ROUTER, "success", "proxy: \"./target.md\"")),
        ("target.md", READS_TOPIC),
    ] => [on_codex("Router body"), on_codex("Review auth.")];

    a_looping_documents_proxy_launches_its_target_on_its_provider_and_model: "compose" "./router.md", [
        ("router.md", format!("---\n{CODEX_ROUTER}n: 0\nloop:\n  while: \"n < 2\"\n  action: \"increment(n)\"\nstart:\n  - proxy: \"./target.md\"\n---\nLoop body\n")),
        ("target.md", READS_TOPIC),
    ] => [on_codex("Review auth.")];

    a_root_sequence_handoff_launches_its_target_on_the_sequences_provider_and_model: "sequence" "./seq.yaml", [
        ("seq.yaml", format!("kind: sequence\n{CODEX_ROUTER}initialize:\n  - proxy: \"./target.md\"\nsequence:\n  - name: never\n    prompt: \"./never.md\"\n")),
        ("target.md", READS_TOPIC),
        ("never.md", "Never\n"),
    ] => [on_codex("Review auth.")];

    a_step_handoff_launches_its_target_on_the_provider_and_model_the_step_inherited: "sequence" "./seq.yaml", [
        ("seq.yaml", format!("kind: sequence\n{CODEX_ROUTER}sequence:\n  - name: one\n    prompt: \"./step.md\"\n")),
        ("step.md", "---\nstart:\n  - proxy: \"./target.md\"\n---\nStep body\n"),
        ("target.md", READS_TOPIC),
    ] => [on_codex("Review auth.")];

    /// The spec's `prep` reproduction: the router has a body, and runs it
    /// after the target returns.
    a_returning_prep_launches_its_target_and_then_its_caller_on_the_callers_provider: "compose" "./router.md", [
        ("router.md", router(CODEX_ROUTER, "initialize", "prep: \"./target.md\"")),
        ("target.md", READS_TOPIC),
    ] => [on_codex("Review auth."), on_codex("Router body")];

    a_prep_to_a_sequence_launches_its_rows_on_the_callers_provider_and_model: "compose" "./router.md", [
        ("router.md", router(CODEX_ROUTER, "initialize", "prep: \"./helper.yaml\"")),
        ("helper.yaml", "kind: sequence\nsequence:\n  - name: row\n    prompt: \"./target.md\"\n"),
        ("target.md", READS_TOPIC),
    ] => [on_codex("Review auth."), on_codex("Router body")];

    /// A model passes on its own: the target's authored agent wins, and the
    /// model it left unset is the router's.
    a_target_that_authors_its_agent_still_inherits_the_routers_model: "compose" "./router.md", [
        ("router.md", router("agent: claude\nmodel: opus\ntopic: auth\n", "initialize", "proxy: \"./target.md\"")),
        ("target.md", "---\nagent: codex\n---\nReview {{ topic }}.\n"),
    ] => [("codex", "opus", "Review auth.")];
}

/// A `prep` target that is an inline document (a frontmatter `prompt:`)
/// inherits what a direct one does, and returns to its caller.
#[test]
fn an_inline_prep_target_launches_on_the_callers_provider_with_its_state() {
    let caller = router(CODEX_ROUTER, "initialize", "prep: \"./inline.md\"");
    let inline = "---\nprompt: \"Inline {{ topic }}.\"\n---\nPrevious result\n";
    // An inline document must be changed by its agent to succeed.
    let behavior = "if [ \"$n\" = 0 ]; then printf '\\nUpdated body\\n' >> inline.md; fi\nprintf 'ok\\n'";
    let run = run_unflagged(&[("router.md", &caller), ("inline.md", inline)], &["compose", "./router.md"], behavior);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    let launches = launched(&run);
    assert_eq!(launches.len(), 2, "{launches:?}");
    assert_eq!((launches[0].0, launches[0].1), ON_CODEX);
    assert!(launches[0].2.contains("Inline auth."), "{}", launches[0].2);
    assert_eq!(launches[1], on_codex("Router body"));
}

/// The last document of a route: it authors its own agent and owner, and
/// declares `notes` as a file whose `marker` it prints.
const LAST: &str = "---\n$schema:\n  notes: file\nagent: claude\nowner: by-last\nmarker: \"{{ frontmatter(notes, 'marker') }}\"\n---\nLast {{ owner }} {{ marker }}\n";

/// The first document hands the middle one a provider, a model, an owner,
/// and a file, each explicit for the middle document alone. The last one
/// authors its own agent and owner and declares the file.
fn route(middle_start: &str) -> Run {
    let first = router(
        "agent: claude\nowner: by-router\n",
        "initialize",
        "proxy: { target: \"./mid/middle.md\", with: { agent: codex, model: gpt-6.2-sol, owner: by-first, notes: \"./notes.md\" } }",
    );
    let middle = format!("---\n{middle_start}---\nMiddle body\n");
    run_unflagged(
        &[
            ("router.md", &first),
            ("mid/middle.md", &middle),
            ("last/last.md", LAST),
            ("notes.md", "---\nmarker: first\n---\n"),
            ("mid/notes.md", "---\nmarker: middle\n---\n"),
            ("last/notes.md", "---\nmarker: last\n---\n"),
        ],
        &["compose", "./router.md"],
        OK,
    )
}

/// What the first hop made explicit reaches the last document as inherited
/// state: its own agent and owner win, the model it left unset arrives, and
/// the file still resolves beside the document that wrote it.
#[test]
fn a_first_hops_with_reaches_the_last_document_beneath_its_own_values() {
    let run = route("start:\n  - proxy: \"../last/last.md\"\n");
    assert_launched(&run, &[("claude", "gpt-6.2-sol", "Last by-last first")]);
}

/// The middle document itself runs on what it was handed, and a returning
/// call passes the same inherited state on.
#[test]
fn a_first_hops_with_is_explicit_for_the_middle_document_and_inherited_by_its_prep_target() {
    let run = route("start:\n  - prep: \"../last/last.md\"\n");
    assert_launched(&run, &[("claude", "gpt-6.2-sol", "Last by-last first"), on_codex("Middle body")]);
}

/// Only a new `with:` at the second call puts the values above the last
/// document's own again.
#[test]
fn the_last_document_loses_only_what_the_middle_document_passes_again() {
    let run = route("start:\n  - proxy: { target: \"../last/last.md\", with: { agent: \"{{ agent }}\", owner: \"{{ owner }}\" } }\n");
    assert_launched(&run, &[on_codex("Last by-first first")]);
}

/// A runtime write belongs to the document that made it, even when it
/// writes the value already held: the file now resolves beside the middle
/// document.
#[test]
fn a_same_value_rewrite_in_another_directory_moves_where_the_value_resolves() {
    let run = route("start:\n  - set: { notes: \"./notes.md\" }\n  - proxy: \"../last/last.md\"\n");
    assert_launched(&run, &[("claude", "gpt-6.2-sol", "Last by-last middle")]);
}

const REWRITES_NOTES: &str = "  - set: { notes: \"./notes.md\" }\n";
const LAST_READS_THE_MIDDLE_FILE: (&str, &str, &str) = ("claude", "gpt-6.2-sol", "Last by-last middle");

/// The same holds for a write made in `initialize`, where the document's
/// writes last only as long as the event.
#[test]
fn a_same_value_rewrite_in_initialize_moves_where_the_value_resolves() {
    let run = route(&format!("initialize:\n{REWRITES_NOTES}  - proxy: \"../last/last.md\"\n"));
    assert_launched(&run, &[LAST_READS_THE_MIDDLE_FILE]);
}

#[test]
fn a_same_value_rewrite_in_initialize_moves_where_a_prep_target_resolves_it() {
    let run = route(&format!("initialize:\n{REWRITES_NOTES}  - prep: \"../last/last.md\"\n"));
    assert_launched(&run, &[LAST_READS_THE_MIDDLE_FILE, on_codex("Middle body")]);
}

#[test]
fn a_same_value_rewrite_in_a_looping_documents_initialize_moves_where_the_value_resolves() {
    let run = route(&format!(
        "n: 0\nloop:\n  while: \"n < 1\"\n  action: \"increment(n)\"\ninitialize:\n{REWRITES_NOTES}  - proxy: \"../last/last.md\"\n"
    ));
    assert_launched(&run, &[LAST_READS_THE_MIDDLE_FILE]);
}

/// A sequence in `mid/` that is handed the first document's `notes` and
/// provider, with `middle` as its own content.
fn route_through_a_sequence(middle: &str, more: &[(&str, &str)]) -> Run {
    let first = router(
        "agent: claude\nowner: by-router\n",
        "start",
        "prep: { target: \"./mid/seq.yaml\", with: { agent: codex, model: gpt-6.2-sol, notes: \"./notes.md\" } }",
    );
    let sequence = format!("kind: sequence\n{middle}");
    let mut files = vec![
        ("router.md", first.as_str()),
        ("mid/seq.yaml", sequence.as_str()),
        ("last/last.md", LAST),
        ("notes.md", "---\nmarker: first\n---\n"),
        ("mid/notes.md", "---\nmarker: middle\n---\n"),
        ("last/notes.md", "---\nmarker: last\n---\n"),
    ];
    files.extend_from_slice(more);
    run_unflagged(&files, &["compose", "./router.md"], OK)
}

#[test]
fn a_same_value_rewrite_in_a_sequences_initialize_moves_where_its_rows_resolve_it() {
    let run = route_through_a_sequence(
        &format!("initialize:\n{REWRITES_NOTES}sequence:\n  - name: row\n    prompt: \"../last/last.md\"\n"),
        &[],
    );
    assert_launched(&run, &[LAST_READS_THE_MIDDLE_FILE, ("claude", "", "Router body")]);
}

#[test]
fn a_same_value_rewrite_in_a_step_documents_initialize_moves_where_the_value_resolves() {
    let step = format!("---\ninitialize:\n{REWRITES_NOTES}  - proxy: \"../../last/last.md\"\n---\nStep body\n");
    let run = route_through_a_sequence("sequence:\n  - name: row\n    prompt: \"./step/step.md\"\n", &[("mid/step/step.md", &step), ("mid/step/notes.md", "---\nmarker: step\n---\n")]);
    assert_launched(&run, &[("claude", "gpt-6.2-sol", "Last by-last step"), ("claude", "", "Router body")]);
}

/// A router that hands its state, and `handed` explicitly, to `target` by
/// `verb`; the stubs run `behavior`.
fn handed_to(verb: &str, target: &str, behavior: &str) -> Run {
    let source = router(CODEX_ROUTER, "initialize", &format!("{verb}: {{ target: \"./target.md\", with: {{ handed: by-router }} }}"));
    run_unflagged(&[("router.md", &source), ("target.md", target)], &["compose", "./router.md"], behavior)
}

/// The target's launches, followed by the caller's own when the call returns.
fn then_the_caller<'a>(verb: &str, mut target: Vec<(&'a str, &'a str, &'a str)>) -> Vec<(&'a str, &'a str, &'a str)> {
    if verb == "prep" {
        target.push(on_codex("Router body"));
    }
    target
}

const FAILS_ONCE: &str = "if [ \"$n\" = 0 ]; then exit 1; fi\nprintf 'ok\\n'";

/// One test per verb: the inputs captured at the call are what every later
/// read of the target sees.
macro_rules! retained_inputs {
    ($($verb:literal: $reread:ident, $retry:ident, $pass:ident;)+) => {$(
        /// The read before `initialize`, the reread after it, and the events
        /// that follow all see the same inherited and handed values.
        #[test]
        fn $reread() {
            let target = "---\ninitialize:\n  - append_line: [trace.log, \"initialize {{ topic }} {{ handed }}\"]\n  - set: { stage: ready }\nstart:\n  - append_line: [trace.log, \"start {{ topic }} {{ handed }}\"]\n---\nReview {{ topic }} {{ handed }}.\n";
            let run = handed_to($verb, target, OK);
            assert_launched(&run, &then_the_caller($verb, vec![on_codex("Review auth by-router.")]));
            assert_eq!(run.trace, ["initialize auth by-router", "start auth by-router"]);
        }

        #[test]
        fn $retry() {
            let run = handed_to($verb, "---\nfailure:\n  - retry: 1\n---\nReview {{ topic }} {{ handed }}.\n", FAILS_ONCE);
            let attempt = on_codex("Review auth by-router.");
            assert_launched(&run, &then_the_caller($verb, vec![attempt, attempt]));
        }

        #[test]
        fn $pass() {
            let target = "---\nn: 0\nloop:\n  while: \"n < 1\"\n  action: \"increment(n)\"\n---\nPass {{ n }} {{ topic }} {{ handed }}\n";
            let run = handed_to($verb, target, OK);
            assert_launched(&run, &then_the_caller($verb, vec![on_codex("Pass 0 auth by-router"), on_codex("Pass 1 auth by-router")]));
        }
    )+};
}

retained_inputs! {
    "proxy": a_proxy_targets_reread_after_initialize_keeps_its_captured_inputs,
        a_proxy_targets_retry_reads_its_captured_inputs_again,
        a_proxy_targets_later_loop_passes_read_its_captured_inputs;
    "prep": a_prep_targets_reread_after_initialize_keeps_its_captured_inputs,
        a_prep_targets_retry_reads_its_captured_inputs_again,
        a_prep_targets_later_loop_passes_read_its_captured_inputs;
}

/// A resumed target still holds its captured inputs: the events around the
/// resume read the router's topic and the handed value.
#[test]
fn a_resumed_target_keeps_its_captured_inputs() {
    let launches = resumed("proxy");
    assert_eq!(launches, 2);
}

#[test]
fn a_resumed_prep_target_keeps_its_captured_inputs() {
    let launches = resumed("prep");
    assert_eq!(launches, 3, "the caller runs once its target returns");
}

/// Reach a target by `verb` whose first launch fails and is resumed, and
/// return how many launches the run made.
fn resumed(verb: &str) -> usize {
    let source = router(
        "agent: claude\nmodel: claude-test-model\ntopic: auth\n",
        "initialize",
        &format!("{verb}: {{ target: \"./target.md\", with: {{ handed: by-router }} }}"),
    );
    let target = "---\nfailure:\n  - append_line: [trace.log, \"failure {{ topic }} {{ handed }}\"]\n  - resume: \"continue\"\nsuccess:\n  - append_line: [trace.log, \"resumed {{ topic }} {{ handed }}\"]\n---\nReview {{ topic }} {{ handed }}.\n";
    // The first launch reports a session and fails; every later one succeeds.
    let init = r#"printf '%s\n' '{"type":"init","session_id":"handoff-session","model":"claude-test"}'"#;
    let behavior = format!("{init}\nif [ \"$n\" = 0 ]; then exit 99; fi");
    let run = run_unflagged(&[("router.md", &source), ("target.md", target)], &["compose", "--yolo", "./router.md"], &behavior);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    let launches = launched(&run);
    assert_eq!(launches[0], ("claude", "claude-test-model", "Review auth by-router."), "{launches:?}");
    assert_eq!(launch_recorder::occurrences(&run.launches[1], &["-r", "handoff-session"]), 1, "{:?}", run.launches[1]);
    assert_eq!(run.trace, ["failure auth by-router", "resumed auth by-router"]);
    launches.len()
}

/// A `prep` made by a retried attempt passes the document's own value too,
/// while the attempt itself reads its overlay.
#[test]
fn a_retry_overlay_is_not_part_of_the_state_a_prep_passes() {
    let source = "---\nreason: authored\nfailure:\n  - retry: { max_attempts: 2, with: { reason: flaky } }\nstart:\n  - when: \"reason == 'flaky'\"\n    then:\n      - prep: \"./target.md\"\n---\nSource {{ reason }}\n";
    let run = run_with(&["compose", "--claude", "--yolo"], &[("router.md", source), ("target.md", "Target {{ reason }}\n")], "router.md", &[], FAILS_ONCE);
    assert_prompts(&run, &["Source authored", "Target authored", "Source flaky"]);
}

/// A sequence's `retry.with` writes the container's state: on the retried
/// attempt its steps read the value, and so does the target one of them
/// hands off to.
#[test]
fn a_containers_retry_overlay_is_state_its_steps_and_their_targets_inherit() {
    let sequence = format!(
        "kind: sequence\n{CODEX_ROUTER}reason: authored\nready: false\nfailure: [{{ retry: {{ max_attempts: 1, with: {{ reason: flaky, ready: true }} }} }}]\nsequence:\n  - name: read\n    prompt: \"./read.md\"\n  - name: handoff\n    prompt: \"./step.md\"\n  - name: gate\n    sequence: []\n    start: [{{ when: \"!ready\", then: [{{ error: not-ready }}] }}]\n"
    );
    let run = run_unflagged(
        &[
            ("seq.yaml", &sequence),
            ("read.md", "Read {{ reason }}\n"),
            ("step.md", "---\nstart:\n  - proxy: \"./target.md\"\n---\nStep body\n"),
            ("target.md", "Target {{ reason }}\n"),
        ],
        &["sequence", "./seq.yaml"],
        OK,
    );
    assert_launched(&run, &[on_codex("Read authored"), on_codex("Target authored"), on_codex("Read flaky"), on_codex("Target flaky")]);
}

/// A group's `retry.with` writes state the same way: on the retried attempt
/// its legs read the value, and so does the target one of them hands off to.
#[test]
fn a_groups_retry_overlay_is_state_its_legs_and_their_targets_inherit() {
    let sequence = format!("kind: sequence\n{CODEX_ROUTER}reason: authored\nready: false\nsequence:\n  - name: box\n    group: \"./box.yaml\"\n");
    let group = "kind: group\nname: box\nmax_parallel: 1\nfailure: [{ retry: { max_attempts: 1, with: { reason: flaky, ready: true } } }]\ntasks:\n  - name: read\n    prompt: \"./read.md\"\n  - name: handoff\n    prompt: \"./step.md\"\n  - name: gate\n    sequence: []\n    start: [{ when: \"!ready\", then: [{ error: not-ready }] }]\n";
    let run = run_unflagged(
        &[
            ("seq.yaml", &sequence),
            ("box.yaml", group),
            ("read.md", "Read {{ reason }}\n"),
            ("step.md", "---\nstart:\n  - proxy: \"./target.md\"\n---\nStep body\n"),
            ("target.md", "Target {{ reason }}\n"),
        ],
        &["sequence", "./seq.yaml"],
        OK,
    );
    assert_launched(&run, &[on_codex("Read authored"), on_codex("Target authored"), on_codex("Read flaky"), on_codex("Target flaky")]);
}

/// A router whose state holds `value` (an expression that builds the text,
/// so the router never authors it as syntax) under `note`, written by a
/// runtime `set` or handed in `with:`.
fn hands_text(value: &str, explicit: bool) -> Run {
    let source = if explicit {
        format!("---\nstart:\n  - proxy: {{ target: \"./target.md\", with: {{ note: \"{{{{ {value} }}}}\" }} }}\n---\nRouter body\n")
    } else {
        format!("---\nstart:\n  - set: {{ note: \"{{{{ {value} }}}}\" }}\n  - proxy: \"./target.md\"\n---\nRouter body\n")
    };
    run_with(&["compose", "--claude", "--yolo"], &[("router.md", &source), ("target.md", READS_NOTE)], "router.md", &[], OK)
}

fn assert_no_marker(run: &Run) {
    assert!(!run.left.iter().any(|name| name == "marker"), "{:?}", run.left);
}

/// Inherited text that looks like an interpolation is not evaluated again
/// by the target, in its body or in a lifecycle item.
#[test]
fn inherited_text_shaped_like_an_interpolation_stays_text() {
    let run = hands_text("'{' + '{ ctx.cwd }' + '}'", false);
    assert_prompts(&run, &["{{ ctx.cwd }}"]);
    assert_eq!(run.trace, ["{{ ctx.cwd }}"]);
}

/// Inherited text that looks like a shell directive runs nothing and asks for
/// no approval: the run succeeds without a rule for the command.
#[test]
fn inherited_text_shaped_like_a_shell_directive_stays_text_and_runs_nothing() {
    let run = hands_text("':' + ':shell touch marker'", false);
    assert_prompts(&run, &["::shell touch marker"]);
    assert_eq!(run.trace, ["::shell touch marker"]);
    assert_no_marker(&run);
}

/// A `$( … )` value handed in `with:` is text in the target and runs nothing.
#[test]
fn a_command_substitution_handed_in_with_stays_text_and_runs_nothing() {
    let run = hands_text(SUBSTITUTION, true);
    assert_arrived_as_text(&run, &[]);
}

/// An inherited `$( … )` value is text in the target as well: its body and
/// its lifecycle item read it, and the command never runs.
#[test]
fn an_inherited_command_substitution_stays_text_and_runs_nothing() {
    let run = hands_text(SUBSTITUTION, false);
    assert_arrived_as_text(&run, &[]);
}

const SUBSTITUTION: &str = "'$' + '(touch marker)'";
const SETS_SUBSTITUTION: &str = "set: { note: \"{{ '$' + '(touch marker)' }}\" }";
/// Reads `note` in its body and in a lifecycle item.
const READS_NOTE: &str = "---\nstart:\n  - append_line: [trace.log, \"{{ note }}\"]\n---\n{{ note }}\n";

/// The target read the value as text in its body and its lifecycle item,
/// `then` ran after it, and the command never ran.
fn assert_arrived_as_text(run: &Run, then: &[&str]) {
    let mut prompts = vec!["$(touch marker)"];
    prompts.extend_from_slice(then);
    assert_prompts(run, &prompts);
    assert_eq!(run.trace, ["$(touch marker)"]);
    assert_no_marker(run);
}

#[test]
fn an_inherited_command_substitution_stays_text_in_a_prep_target() {
    let caller = format!("---\nstart:\n  - {SETS_SUBSTITUTION}\n  - prep: \"./target.md\"\n---\nRouter body\n");
    let run = compose(&[("router.md", &caller), ("target.md", READS_NOTE)], "router.md");
    assert_arrived_as_text(&run, &["Router body"]);
}

#[test]
fn an_inherited_command_substitution_stays_text_in_a_sequences_prompt_task() {
    let sequence = format!("kind: sequence\ninitialize:\n  - {SETS_SUBSTITUTION}\nsequence:\n  - name: row\n    prompt: \"./target.md\"\n");
    let run = run_with(&["sequence", "--claude", "--yolo"], &[("seq.yaml", &sequence), ("target.md", READS_NOTE)], "seq.yaml", &[], OK);
    assert_arrived_as_text(&run, &[]);
}

/// The value a first hop handed in `with:` is inherited state on the second.
#[test]
fn a_command_substitution_handed_in_with_stays_text_on_a_second_hop() {
    let first = format!("---\nstart:\n  - proxy: {{ target: \"./middle.md\", with: {{ note: \"{{{{ {SUBSTITUTION} }}}}\" }} }}\n---\nRouter body\n");
    let middle = "---\nstart:\n  - proxy: \"./target.md\"\n---\nMiddle body\n";
    let run = compose(&[("router.md", &first), ("middle.md", middle), ("target.md", READS_NOTE)], "router.md");
    assert_arrived_as_text(&run, &[]);
}

/// The provider and model a `--dry-run --json` of `entry` names for each task.
fn previewed(files: &[(&str, &str)], command: &str, entry: &str) -> Vec<(String, String)> {
    let run = run_unflagged(files, &[command, "--dry-run", "--json", entry], OK);
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    assert!(run.launches.is_empty(), "a dry run launches nothing: {:?}", run.launches);
    let report: serde_json::Value = serde_json::from_str(&run.stdout).unwrap_or_else(|error| panic!("{error}:\n{}", run.stdout));
    report["models"]
        .as_array()
        .unwrap_or_else(|| panic!("{report}"))
        .iter()
        .map(|model| (model["provider"].as_str().unwrap().to_string(), model["model"].as_str().unwrap().to_string()))
        .collect()
}

/// A dry run follows no handoff, so it previews the routing document: the
/// provider and model it names are the ones the target inherits at launch.
#[test]
fn a_routers_dry_run_names_the_provider_and_model_its_target_launches_with() {
    let source = router(CODEX_ROUTER, "initialize", "proxy: \"./target.md\"");
    let files = [("router.md", source.as_str()), ("target.md", READS_TOPIC)];
    assert_eq!(previewed(&files, "compose", "./router.md"), [(ON_CODEX.0.to_string(), ON_CODEX.1.to_string())]);
    let run = run_unflagged(&files, &["compose", "./router.md"], OK);
    assert_launched(&run, &[on_codex("Review auth.")]);
}

/// The sequence preview names, for a step that hands off, the provider and
/// model the step's target launches with.
#[test]
fn a_sequence_preview_names_the_provider_and_model_a_steps_target_launches_with() {
    let sequence = format!("kind: sequence\n{CODEX_ROUTER}sequence:\n  - name: one\n    prompt: \"./step.md\"\n");
    let files = [
        ("seq.yaml", sequence.as_str()),
        ("step.md", "---\nstart:\n  - proxy: \"./target.md\"\n---\nStep body\n"),
        ("target.md", READS_TOPIC),
    ];
    assert_eq!(previewed(&files, "sequence", "./seq.yaml"), [(ON_CODEX.0.to_string(), ON_CODEX.1.to_string())]);
    let run = run_unflagged(&files, &["sequence", "./seq.yaml"], OK);
    assert_launched(&run, &[on_codex("Review auth.")]);
}

/// A target whose winning `model` names no model (`''`, `[]`, `['']`): the
/// value it authored still replaced the router's, so the router's model
/// never reaches it and the ordinary fallback tiers decide.
const EMPTY_MODEL_TARGET: &str = "---\nmodel: ''\n---\nReview {{ topic }}.\n";

/// Every launch whose prompt is `target` (the target's), with the `--model`
/// it was given (`""` when none).
fn target_models<'a>(run: &'a Run, target: &str) -> Vec<(&'a str, &'a str)> {
    assert_eq!(run.code, Some(0), "stderr:\n{}", run.stderr);
    let targets: Vec<(&str, &str)> =
        launched(run).into_iter().filter(|(_, _, prompt)| *prompt == target).map(|(agent, model, _)| (agent, model)).collect();
    assert!(!targets.is_empty(), "the target launched: {:?}\nstderr:\n{}", run.launches, run.stderr);
    targets
}

macro_rules! empty_model_launch {
    ($($(#[$doc:meta])* $name:ident: $command:literal $entry:literal, [$(($file:literal, $text:expr)),+ $(,)?];)+) => {$(
        $(#[$doc])*
        #[test]
        fn $name() {
            let files = [$(($file, String::from($text))),+];
            let files: Vec<(&str, &str)> = files.iter().map(|(name, text)| (*name, text.as_str())).collect();
            let run = run_unflagged(&files, &[$command, $entry], OK);
            for (agent, model) in target_models(&run, "Review auth.") {
                assert_eq!(agent, ON_CODEX.0, "stderr:\n{}", run.stderr);
                assert_ne!(model, ON_CODEX.1, "the displaced router model reached the target\nstderr:\n{}", run.stderr);
            }
        }
    )+};
}

empty_model_launch! {
    /// R1-F5.1: a sequence prompt task.
    an_empty_model_on_a_sequence_prompt_task_replaces_the_sequences_model: "sequence" "./seq.yaml", [
        ("seq.yaml", format!("kind: sequence\n{CODEX_ROUTER}sequence:\n  - name: one\n    prompt: \"./target.md\"\n")),
        ("target.md", EMPTY_MODEL_TARGET),
    ];
    /// R1-F5.5: an empty list.
    an_empty_model_list_on_a_sequence_prompt_task_replaces_the_sequences_model: "sequence" "./seq.yaml", [
        ("seq.yaml", format!("kind: sequence\n{CODEX_ROUTER}sequence:\n  - name: one\n    prompt: \"./target.md\"\n")),
        ("target.md", "---\nmodel: []\n---\nReview {{ topic }}.\n"),
    ];
    /// R1-F5.5: a list holding only empty strings.
    a_list_of_empty_models_on_a_sequence_prompt_task_replaces_the_sequences_model: "sequence" "./seq.yaml", [
        ("seq.yaml", format!("kind: sequence\n{CODEX_ROUTER}sequence:\n  - name: one\n    prompt: \"./target.md\"\n")),
        ("target.md", "---\nmodel: ['']\n---\nReview {{ topic }}.\n"),
    ];
    /// R1-F5.2: a `proxy` target.
    an_empty_model_on_a_proxy_target_replaces_the_routers_model: "compose" "./router.md", [
        ("router.md", router(CODEX_ROUTER, "initialize", "proxy: \"./target.md\"")),
        ("target.md", EMPTY_MODEL_TARGET),
    ];
    /// R1-F5.3: a `prep` target.
    an_empty_model_on_a_prep_target_replaces_the_routers_model: "compose" "./router.md", [
        ("router.md", router(CODEX_ROUTER, "initialize", "prep: \"./target.md\"")),
        ("target.md", EMPTY_MODEL_TARGET),
    ];
}

/// R1-F5.4: the passive preview names the same selection the launch makes,
/// never the sequence's displaced model.
#[test]
fn a_sequence_preview_of_an_empty_task_model_names_what_the_task_launches_with() {
    let sequence = format!("kind: sequence\n{CODEX_ROUTER}sequence:\n  - name: one\n    prompt: \"./target.md\"\n");
    let files = [("seq.yaml", sequence.as_str()), ("target.md", EMPTY_MODEL_TARGET)];
    let preview = previewed(&files, "sequence", "./seq.yaml");
    let run = run_unflagged(&files, &["sequence", "./seq.yaml"], OK);
    // The report names no model as `default`; the launch passes no `--model`.
    assert_eq!(preview, [(ON_CODEX.0.to_string(), "default".to_string())]);
    assert_eq!(target_models(&run, "Review auth."), [(ON_CODEX.0, "")], "stderr:\n{}", run.stderr);
}

/// R1-F5.10: a retried attempt rebuilds its launch from the first attempt's
/// planned model, which an empty task model left without the sequence's, so
/// no attempt receives the displaced model.
#[test]
fn a_retried_task_with_an_empty_model_never_receives_the_sequences_model() {
    let sequence = format!("kind: sequence\n{CODEX_ROUTER}sequence:\n  - name: one\n    prompt: \"./target.md\"\n");
    let target = "---\nmodel: ''\nfailure:\n  - retry: { max_attempts: 1 }\n---\nReview {{ topic }}.\n";
    let fails_once = "if [ -e tried ]; then printf 'ok\\n'; else : > tried; exit 1; fi";
    let run = run_unflagged(&[("seq.yaml", sequence.as_str()), ("target.md", target)], &["sequence", "./seq.yaml"], fails_once);
    assert_eq!(target_models(&run, "Review auth."), [(ON_CODEX.0, ""), (ON_CODEX.0, "")], "stderr:\n{}", run.stderr);
}
