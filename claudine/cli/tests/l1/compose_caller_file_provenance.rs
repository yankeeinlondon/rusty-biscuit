//! Level 1 coverage for immutable caller file origins across a proxy handoff.

use crate::common;

use common::provenance::{install_goose, run_compose};
use common::{CliProcessFixture, strip_ansi, write};
// Consumed only inside the `#[cfg(unix)]` statements below; ungated, the
// Windows check (`just check-windows`) reports it unused.
#[cfg(unix)]
use common::write_executable;

#[cfg(unix)]
fn install_retrying_goose(fixture: &CliProcessFixture) {
    write_executable(
        &fixture.bin_dir().join("goose"),
        "#!/bin/sh\nif [ ! -f \"$HOME/provider-attempted\" ]; then\n  : > \"$HOME/provider-attempted\"\n  exit 1\nfi\nprintf 'provider reached\\n'\n",
    );
}

#[cfg(unix)]
fn install_resumable_claude(fixture: &CliProcessFixture) {
    write_executable(
        &fixture.bin_dir().join("claude"),
        r#"#!/bin/sh
prompt=$(cat)
printf 'provider-ran\n' >> "$HOME/provider-events"
case " $* " in
  *" -r caller-origin-session "*)
    printf 'resume-session-ok\n' >> "$HOME/provider-events"
    printf '%s\n' '{"type":"init","session_id":"caller-origin-session","model":"claude-test"}'
    printf '%s\n' '{"type":"assistant","content":[{"type":"text","text":"resumed"}]}'
    exit 0
    ;;
  *)
    printf '%s\n' "$prompt" >> "$HOME/provider-prompts"
    printf '%s\n' '{"type":"init","session_id":"caller-origin-session","model":"claude-test"}'
    exit 99
    ;;
esac
"#,
    );
}

// `CLAUDINE_TEST_DIAGNOSTIC_SNAPSHOT` is compiled into the binary only by
// `test-fixtures` builds, so this helper and its callers are too. It retains
// the native snapshot's persistence format; human entries use event codes.
#[cfg(feature = "test-fixtures")]
fn run_compose_failure(
    fixture: &CliProcessFixture,
    cwd: &std::path::Path,
    document: &std::path::Path,
    setters: &[&str],
) -> (String, serde_json::Value) {
    let snapshot = fixture.cwd().join(format!(
        "diagnostic-{}.json",
        document.file_stem().unwrap().to_string_lossy()
    ));
    // Escape: caller-relative references must resolve from this fixture directory.
    let mut command = fixture.command_builder().ambient_context(cwd).build();
    let audio_spool = fixture.cwd().join("provenance-audio-spool");
    // Shipped templates retain their lifecycle actions; provenance tests must not play them.
    command
        .env("PLAYA_DRY_RUN", "1")
        .env("PLAYA_SPOOL_DIR", &audio_spool)
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("CLAUDINE_TEST_DIAGNOSTIC_SNAPSHOT", &snapshot)
        .args(["compose", "--goose", document.to_str().unwrap()]);
    command.args(setters);
    let assertion = command.assert().failure();
    assert!(!audio_spool.exists(), "provenance tests must not publish audio");
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    let stderr = crate::common::report_words(&stderr);
    let diagnostic =
        serde_json::from_str(&std::fs::read_to_string(&snapshot).unwrap_or_else(|error| {
            panic!(
                "failed to read {}: {error}\nstderr:\n{stderr}",
                snapshot.display()
            )
        }))
        .unwrap_or_else(|error| panic!("invalid diagnostic snapshot: {error}\nstderr:\n{stderr}"));
    (stderr, diagnostic)
}

/// A caller launched from a package subdirectory passes a package-relative
/// file through a router whose target lives in a different directory. The
/// target derives sibling paths from that file lazily, in its own frontmatter,
/// so every derived path must anchor at the caller's file rather than at either
/// prompt's directory or the repository root.
#[test]
fn a_proxy_target_derives_sibling_paths_from_the_callers_package_relative_file() {
    let fixture = CliProcessFixture::named("caller-file-provenance");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    let package = fixture.cwd().join("packages/example");
    let spec = package.join("fixes/case/spec.md");
    write(&spec, "---\nreview_iterations: 4\n---\nCase.\n");
    // `design` is probed through the file-typed `review`, which only yields a
    // directory when the review exists; without it the design never renders.
    write(&package.join("fixes/case/review-4.md"), "# Review 4\n");

    let router = fixture.cwd().join("prompts/router.md");
    write(
        &router,
        "---\n$schema:\n  spec: 'file(required;eager)'\ninitialize:\n    - {proxy: './_derive/target.md'}\n---\nRouter.\n",
    );
    write(
        &fixture.cwd().join("prompts/_derive/target.md"),
        "---\n\
         $schema:\n  spec: 'file(required)'\n  review: file\n  design: file\n  log: file\n  iteration: number\n\
         iteration: \"{{ frontmatter(spec, 'review_iterations') || 1 }}\"\n\
         review: \"{{ dirname(spec) + '/review-' + iteration + '.md' }}\"\n\
         log: \"{{ dirname(spec) + '/log.md' }}\"\n\
         design: \"{{ file_exists(dirname(review) + '/design.md') ? dirname(review) + '/design.md' : null }}\"\n\
         ---\n\
         # Derived Paths\n\n\
         - **Specification:** @{{spec}}\n\
         - **Iteration:** {{iteration}}\n\
         - **Review:** @{{review}}\n\
         - **Log File:** {{log}}\n\
         ::block when=\"design\"\n\
         - **Design:** @{{design}}\n\
         ::end-block\n",
    );

    let _ = run_compose(&fixture, &package, &router, &["spec=fixes/case/spec.md"]);
    let absent_design_prompt =
        std::fs::read_to_string(fixture.home().join("provider-prompt")).unwrap();
    // A caller file renders its repository-relative spelling, with `/`
    // separators on every OS.
    let specification = absent_design_prompt
        .lines()
        .find_map(|line| line.trim().strip_prefix("- **Specification:** @"))
        .unwrap_or_else(|| {
            panic!("the target omitted the specification mention; prompt:\n{absent_design_prompt}")
        });
    assert_eq!(
        specification.trim(),
        "packages/example/fixes/case/spec.md",
        "the specification mention must identify the caller's spec; prompt:\n{absent_design_prompt}"
    );
    assert!(
        absent_design_prompt.contains("**Iteration:** 4"),
        "the target omitted the iteration; prompt:\n{absent_design_prompt}"
    );
    // `dirname` of the caller file's spelling keeps its repository-relative
    // anchor, so the derived siblings are spelled beside the caller's spec.
    let derived = |prompt: &str, label: &str| -> String {
        let line = prompt
            .lines()
            .find_map(|line| line.trim().strip_prefix(label))
            .unwrap_or_else(|| panic!("the target omitted {label:?}; prompt:\n{prompt}"));
        line.trim().to_string()
    };
    assert_eq!(
        derived(&absent_design_prompt, "- **Review:** @"),
        "packages/example/fixes/case/review-4.md",
    );
    assert_eq!(
        derived(&absent_design_prompt, "- **Log File:** "),
        "packages/example/fixes/case/log.md",
    );
    assert!(
        !absent_design_prompt.contains("**Design:**"),
        "an absent optional design must not render; prompt:\n{absent_design_prompt}"
    );

    write(&package.join("fixes/case/design.md"), "# Design\n");
    let _ = run_compose(&fixture, &package, &router, &["spec=fixes/case/spec.md"]);
    let present_design_prompt =
        std::fs::read_to_string(fixture.home().join("provider-prompt")).unwrap();
    assert_eq!(
        derived(&present_design_prompt, "- **Design:** @"),
        "packages/example/fixes/case/design.md",
        "the target must derive a present design beside the caller's spec",
    );
}

#[test]
fn direct_and_proxy_targets_agree_and_caller_values_outrank_proxy_with() {
    let fixture = CliProcessFixture::named("caller-file-direct-proxy-equivalence");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    write(
        &fixture.cwd().join("cases/original/spec.md"),
        "---\nmarker: original\n---\n",
    );
    write(
        &fixture.cwd().join("cases/decoy/spec.md"),
        "---\nmarker: decoy\n---\n",
    );
    let target = fixture.cwd().join("prompts/target.md");
    write(
        &target,
        "---\n$schema:\n  spec: 'file(required)'\n  choice: 'string(required)'\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\n---\nROUTE={{ marker }}/{{ choice }}\n",
    );
    let router = fixture.cwd().join("prompts/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: './target.md', with: {spec: 'cases/decoy/spec.md', choice: overlay}}}\n---\nRouter.\n",
    );
    let setters = ["spec=cases/original/spec.md", "choice=caller"];

    let direct = run_compose(&fixture, fixture.cwd(), &target, &setters);
    let proxied = run_compose(&fixture, fixture.cwd(), &router, &setters);

    for output in [&direct, &proxied] {
        assert!(
            output.contains("ROUTE=original/caller"),
            "caller values must produce the same prepared target and outrank proxy.with; stderr:\n{output}"
        );
        assert!(!output.contains("ROUTE=decoy/overlay"), "{output}");
    }
}

/// Setters after a provider switch are reclaimed as caller overrides through
/// the same call as setters before it: a file reference among them anchors at
/// the caller's directory (not the repository root or a prompt's directory),
/// outranks `proxy.with`, and never reaches the provider's argv.
#[test]
fn setters_after_a_provider_switch_keep_caller_file_provenance() {
    let fixture = CliProcessFixture::named("caller-file-after-switch");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    let caller_dir = fixture.cwd().join("pkg");
    write(&caller_dir.join("cases/original/spec.md"), "---\nmarker: original\n---\n");
    write(&fixture.cwd().join("cases/original/spec.md"), "---\nmarker: root-decoy\n---\n");
    write(&fixture.cwd().join("cases/decoy/spec.md"), "---\nmarker: decoy\n---\n");
    let target = fixture.cwd().join("prompts/target.md");
    write(
        &target,
        "---\n$schema:\n  spec: 'file(required)'\n  choice: 'string(required)'\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\n---\nROUTE={{ marker }}/{{ choice }}\n",
    );
    let router = fixture.cwd().join("prompts/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: './target.md', with: {spec: 'cases/decoy/spec.md', choice: overlay}}}\n---\nRouter.\n",
    );
    // `--fixture-flag` is no researched Goose switch, so it never takes a setter.
    let arguments = ["--fixture-flag", "spec=cases/original/spec.md", "choice=caller"];

    for document in [&target, &router] {
        let output = run_compose(&fixture, &caller_dir, document, &arguments);
        assert!(output.contains("ROUTE=original/caller"), "{}: stderr:\n{output}", document.display());
        let provider_args = std::fs::read_to_string(fixture.home().join("provider-prompt")).unwrap();
        assert!(provider_args.contains("--fixture-flag"), "{provider_args}");
        assert!(
            !provider_args.contains("spec=") && !provider_args.contains("choice="),
            "reclaimed setters are not provider data: {provider_args}"
        );
    }
}

/// A value the first hop handed the middle document is part of that
/// document's state, so the final target inherits it where it authors none;
/// the caller's setters still win at every hop, from the launch directory.
#[test]
fn a_second_proxy_hop_inherits_the_first_hops_input_and_keeps_caller_records() {
    let fixture = CliProcessFixture::named("caller-file-multi-hop");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    write(
        &fixture.cwd().join("cases/original/spec.md"),
        "---\nmarker: original\n---\n",
    );
    write(
        &fixture.cwd().join("cases/decoy/spec.md"),
        "---\nmarker: decoy\n---\n",
    );
    let first = fixture.cwd().join("prompts/first.md");
    write(
        &first,
        "---\ninitialize:\n    - {proxy: {target: './middle.md', with: {spec: 'cases/decoy/spec.md', ephemeral: first-hop}}}\n---\nFirst.\n",
    );
    write(
        &fixture.cwd().join("prompts/middle.md"),
        "---\ninitialize:\n    - {proxy: './final.md'}\n---\nMiddle.\n",
    );
    write(
        &fixture.cwd().join("prompts/final.md"),
        "---\n$schema:\n  spec: 'file(required)'\n  stable: 'string(required)'\n  ephemeral: 'string(default(unset))'\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\n---\nMULTIHOP={{ marker }}/{{ stable }}/{{ ephemeral }}\n",
    );

    let output = run_compose(
        &fixture,
        fixture.cwd(),
        &first,
        &["spec=cases/original/spec.md", "stable=caller"],
    );

    assert!(
        output.contains("MULTIHOP=original/caller/first-hop"),
        "the caller's records and the first hop's input both reach the final target; stderr:\n{output}"
    );
}

#[cfg(unix)]
#[test]
fn a_proxied_retry_rematerializes_from_the_original_caller_record() {
    let fixture = CliProcessFixture::named("caller-file-proxy-retry");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_retrying_goose(&fixture);

    write(
        &fixture.cwd().join("cases/original/spec.md"),
        "---\nmarker: original\n---\n",
    );
    let router = fixture.cwd().join("prompts/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: './retry-target.md'}\n---\nRouter.\n",
    );
    write(
        &fixture.cwd().join("prompts/retry-target.md"),
        "---\n$schema:\n  spec: 'file(required)'\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\nstart:\n    - {append_line: ['events.log', 'retry={{ marker }}']}\nfailure:\n    - {retry: 1}\n---\nRETRY={{ marker }}\n",
    );

    let output = run_compose(
        &fixture,
        fixture.cwd(),
        &router,
        &["spec=cases/original/spec.md"],
    );
    // A missing relative `events.log` is created beside the document that authors the action.
    let events = std::fs::read_to_string(fixture.cwd().join("prompts/events.log")).unwrap();

    assert_eq!(
        events
            .lines()
            .filter(|line| *line == "retry=original")
            .count(),
        2,
        "the original attempt and fresh retry must both materialize the caller file; events:\n{events}\nstderr:\n{output}"
    );
}

#[cfg(unix)]
#[test]
fn a_proxied_resume_rematerializes_from_the_original_caller_record() {
    let fixture = CliProcessFixture::named("caller-file-proxy-resume");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_resumable_claude(&fixture);

    write(
        &fixture.cwd().join("cases/original/spec.md"),
        "---\nmarker: original\n---\n",
    );
    let router = fixture.cwd().join("prompts/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: './resume-target.md'}\n---\nRouter.\n",
    );
    write(
        &fixture.cwd().join("prompts/resume-target.md"),
        "---\n$schema:\n  spec: 'file(required)'\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\nstart:\n    - {append_line: ['events.log', 'resume={{ marker }}']}\nfailure:\n    - {resume: 'continue'}\n---\nRESUME={{ marker }}\n",
    );

    let assertion = fixture
        .command()
        .args([
            "compose",
            "--claude",
            router.to_str().unwrap(),
            "spec=cases/original/spec.md",
        ])
        .assert()
        .success();
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    // A missing relative `events.log` is created beside the document that authors the action.
    let events = std::fs::read_to_string(fixture.cwd().join("prompts/events.log")).unwrap();
    let provider_events = std::fs::read_to_string(fixture.home().join("provider-events")).unwrap();

    assert_eq!(
        events
            .lines()
            .filter(|line| *line == "resume=original")
            .count(),
        2,
        "both the opening and resumed attempts must materialize the original caller file; events:\n{events}\nstderr:\n{stderr}"
    );
    assert!(
        provider_events.contains("resume-session-ok"),
        "{provider_events}"
    );
}

/// A resumed attempt reads the file the caller selected, not a lookup of its
/// spelling from the receiving document's folder, where a shadow waits.
#[cfg(unix)]
#[test]
fn file_value_a_resume_keeps_the_identity() {
    let fixture = CliProcessFixture::named("file-value-resume-shadow");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_resumable_claude(&fixture);

    write(&fixture.cwd().join("cases/original/spec.md"), "---\nmarker: original\n---\n");
    write(&fixture.cwd().join("prompts/cases/original/spec.md"), "---\nmarker: shadow\n---\n");
    let document = fixture.cwd().join("prompts/resume.md");
    write(
        &document,
        "---\n$schema:\n  spec: 'file(required)'\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\nstart:\n    - {append_line: ['events.log', 'resume={{ marker }} spec={{ spec }}']}\nfailure:\n    - {resume: 'continue'}\n---\nRESUME={{ marker }}\n",
    );

    let assertion = fixture
        .command()
        .args(["compose", "--claude", document.to_str().unwrap(), "spec=cases/original/spec.md"])
        .assert()
        .success();
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    let events = std::fs::read_to_string(fixture.cwd().join("prompts/events.log")).unwrap();
    let provider_events = std::fs::read_to_string(fixture.home().join("provider-events")).unwrap();

    assert_eq!(
        events.lines().filter(|line| *line == "resume=original spec=cases/original/spec.md").count(),
        2,
        "events:\n{events}\nstderr:\n{stderr}"
    );
    assert!(provider_events.contains("resume-session-ok"), "{provider_events}");
}

#[test]
fn a_proxied_loop_reuses_the_same_materialized_caller_identity() {
    let fixture = CliProcessFixture::named("caller-file-proxy-loop");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    write(
        &fixture.cwd().join("cases/original/spec.md"),
        "---\nmarker: original\n---\n",
    );
    let router = fixture.cwd().join("prompts/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: './loop-target.md'}\n---\nRouter.\n",
    );
    write(
        &fixture.cwd().join("prompts/loop-target.md"),
        "---\n$schema:\n  spec: 'file(required)'\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\nphase: 1\nloop:\n  until: 'phase > 2'\n  action: 'increment(phase)'\n  max: 5\nfinalize:\n    - {append_line: ['events.log', 'loop={{ marker }}:{{ phase }}']}\n---\nLOOP={{ marker }}\n",
    );

    let stderr = run_compose(
        &fixture,
        fixture.cwd(),
        &router,
        &["spec=cases/original/spec.md"],
    );
    // A missing relative `events.log` is created beside the document that authors the action.
    let events = std::fs::read_to_string(fixture.cwd().join("prompts/events.log")).unwrap();
    assert_eq!(
        events
            .lines()
            .filter(|line| line.starts_with("loop=original:"))
            .count(),
        3,
        "every reused loop plan must retain the caller file identity; events:\n{events}\nstderr:\n{stderr}"
    );
}

#[test]
fn a_sequence_prompt_task_proxy_reads_the_invocation_wide_caller_file() {
    let fixture = CliProcessFixture::named("caller-file-sequence-proxy");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    let package = fixture.cwd().join("packages/example");
    write(
        &package.join("cases/original/spec.md"),
        "---\nmarker: caller\n---\n",
    );
    let sequence = package.join("sequence.yaml");
    write(
        &sequence,
        "kind: sequence\nsequence:\n  - name: routed\n    prompt: task-router.md\n",
    );
    write(
        &package.join("task-router.md"),
        "---\ninitialize:\n    - {proxy: './task-target.md'}\n---\nRouter.\n",
    );
    write(
        &package.join("task-target.md"),
        "---\n$schema:\n  spec: 'file(required)'\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\nstart:\n    - {append_line: ['events.log', 'sequence={{ marker }}']}\n---\nTARGET={{ marker }}\n",
    );

    // Escape: exercise invocation from the fixture's package directory.
    let assertion = fixture
        .command_builder()
        .ambient_context(&package)
        .build()
        .args([
            "sequence",
            "--goose",
            sequence.to_str().unwrap(),
            "spec=cases/original/spec.md",
        ])
        .assert()
        .success();
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    // A missing relative `events.log` is created beside the document that authors the action.
    let events = std::fs::read_to_string(package.join("events.log")).unwrap();
    assert!(
        events.contains("sequence=caller"),
        "events:\n{events}\nstderr:\n{stderr}"
    );
}

#[test]
fn sequence_task_with_and_cli_file_inputs_keep_distinct_authoring_origins() {
    let fixture = CliProcessFixture::named("caller-file-sequence-layer-origins");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    let package = fixture.cwd().join("packages/example");
    write(
        &package.join("caller/spec.md"),
        "---\nmarker: caller\n---\n",
    );
    write(&package.join("task/spec.md"), "---\nmarker: task\n---\n");
    let sequence = package.join("sequence.yaml");
    write(
        &sequence,
        "kind: sequence\nsequence:\n  - name: mixed\n    prompt: prompts/router.md\n    with:\n      task_spec: task/spec.md\n",
    );
    write(
        &package.join("prompts/router.md"),
        "---\ninitialize:\n    - {proxy: './target.md'}\n---\nRouter.\n",
    );
    write(
        &package.join("prompts/target.md"),
        "---\n$schema:\n  caller_spec: 'file(required)'\n  task_spec: 'file(required)'\ncaller_marker: \"{{ frontmatter(caller_spec, 'marker') }}\"\ntask_marker: \"{{ frontmatter(task_spec, 'marker') }}\"\nstart:\n    - {append_line: ['events.log', 'mixed={{ caller_marker }}:{{ task_marker }}']}\n---\nMIXED.\n",
    );

    // Escape: exercise invocation from the fixture's package directory.
    let assertion = fixture
        .command_builder()
        .ambient_context(&package)
        .build()
        .args([
            "sequence",
            "--goose",
            sequence.to_str().unwrap(),
            "caller_spec=caller/spec.md",
        ])
        .assert()
        .success();
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    // A missing relative `events.log` is created beside the document that authors the action.
    let events = std::fs::read_to_string(package.join("prompts/events.log")).unwrap();
    assert!(
        events.contains("mixed=caller:task"),
        "events:\n{events}\nstderr:\n{stderr}"
    );
}

#[test]
fn a_sequence_cli_setter_outranks_the_same_named_task_file_input() {
    let fixture = CliProcessFixture::named("caller-file-sequence-cli-winner");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    write(
        &fixture.cwd().join("task/spec.md"),
        "---\nmarker: task\n---\n",
    );
    write(
        &fixture.cwd().join("cli/spec.md"),
        "---\nmarker: cli\n---\n",
    );
    let sequence = fixture.cwd().join("sequence.yaml");
    write(
        &sequence,
        "kind: sequence\nsequence:\n  - name: consume\n    prompt: router.md\n    with:\n      spec: task/spec.md\n",
    );
    write(
        &fixture.cwd().join("router.md"),
        "---\ninitialize:\n    - {proxy: './target.md'}\n---\nRouter.\n",
    );
    write(
        &fixture.cwd().join("target.md"),
        "---\n$schema:\n  spec: file(required)\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\nstart:\n    - {append_line: ['events.log', 'winner={{ marker }}']}\n---\nTarget.\n",
    );

    let assertion = fixture
        .command()
        .args([
            "sequence",
            "--goose",
            sequence.to_str().unwrap(),
            "spec=cli/spec.md",
        ])
        .assert()
        .success();
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    let events = std::fs::read_to_string(fixture.cwd().join("events.log")).unwrap();
    assert!(
        events.contains("winner=cli") && !events.contains("winner=task"),
        "events:\n{events}\nstderr:\n{stderr}"
    );
}

#[test]
fn a_task_file_input_shadows_the_same_named_runtime_write() {
    let fixture = CliProcessFixture::named("caller-file-sequence-runtime-winner");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    write(
        &fixture.cwd().join("task/spec.md"),
        "---\nmarker: task\n---\n",
    );
    write(
        &fixture.cwd().join("runtime/spec.md"),
        "---\nmarker: runtime\n---\n",
    );
    let sequence = fixture.cwd().join("sequence.yaml");
    write(
        &sequence,
        "kind: sequence\nsequence:\n  - name: mutate\n    prompt: mutator.md\n  - name: consume\n    prompt: router.md\n    with:\n      spec: task/spec.md\n",
    );
    write(
        &fixture.cwd().join("mutator.md"),
        "---\nsuccess:\n    - {set: {spec: runtime/spec.md}}\n---\nMutator.\n",
    );
    write(
        &fixture.cwd().join("router.md"),
        "---\ninitialize:\n    - {proxy: './target.md'}\n---\nRouter.\n",
    );
    write(
        &fixture.cwd().join("target.md"),
        "---\n$schema:\n  spec: file(required)\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\nstart:\n    - {append_line: ['events.log', 'winner={{ marker }}']}\n---\nTarget.\n",
    );

    let assertion = fixture
        .command()
        .args(["sequence", "--goose", sequence.to_str().unwrap()])
        .assert()
        .success();
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    let events = std::fs::read_to_string(fixture.cwd().join("events.log")).unwrap();
    assert!(
        events.contains("winner=task"),
        "events:\n{events}\nstderr:\n{stderr}"
    );
}

#[test]
fn a_sequence_reserved_overlay_shadows_a_same_named_caller_file_input() {
    let fixture = CliProcessFixture::named("caller-file-sequence-overlay-winner");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    write(
        &fixture.cwd().join("task/spec.md"),
        "---\nmarker: task\n---\n",
    );
    let sequence = fixture.cwd().join("sequence.yaml");
    write(
        &sequence,
        "kind: sequence\nsequence:\n  - name: consume\n    prompt: router.md\n",
    );
    write(
        &fixture.cwd().join("router.md"),
        "---\ninitialize:\n    - {proxy: './target.md'}\n---\nRouter.\n",
    );
    write(
        &fixture.cwd().join("target.md"),
        "---\n$schema:\n  state:\n    - file(required)\n    - object(required)\nreserved_name: \"{{ seq.name }}\"\nstart:\n    - {append_line: ['events.log', 'winner={{ reserved_name }}']}\n---\nTarget.\n",
    );

    let assertion = fixture
        .command()
        .args([
            "sequence",
            "--goose",
            sequence.to_str().unwrap(),
            "state=task/spec.md",
        ])
        .assert()
        .success();
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    let events = std::fs::read_to_string(fixture.cwd().join("events.log")).unwrap();
    assert!(
        events.contains("winner=consume"),
        "events:\n{events}\nstderr:\n{stderr}"
    );
}

#[test]
fn inline_compose_proxy_uses_the_caller_origin_and_closes_over_the_target() {
    let fixture = CliProcessFixture::named("caller-file-inline-proxy");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    write(
        &fixture.cwd().join("cases/original/spec.md"),
        "---\nmarker: original\n---\n",
    );
    let router = fixture.cwd().join("prompts/inline-router.md");
    write(
        &router,
        "---\nprompt: Router.\ninitialize:\n    - {proxy: './inline-target.md'}\n---\nRouter body.\n",
    );
    let target = fixture.cwd().join("prompts/inline-target.md");
    write(
        &target,
        "---\n$schema:\n  spec: 'file(required)'\nmarker: \"{{ frontmatter(spec, 'marker') }}\"\nprompt: 'INLINE={{ marker }}'\n---\nOld body.\n",
    );

    let assertion = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        // The adopted target is the document the agent must edit.
        .env("CLAUDINE_INLINE_TARGET", &target)
        .args([
            "inline-compose",
            "--goose",
            router.to_str().unwrap(),
            "spec=cases/original/spec.md",
        ])
        .assert()
        .success();
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    let rewritten = std::fs::read_to_string(&target).unwrap();

    assert!(
        stderr.contains("INLINE=original"),
        "the inline target must compose its prompt from the caller's file origin; stderr:\n{stderr}"
    );
    assert!(
        rewritten.contains("provider reached"),
        "the inline closure must rewrite the adopted target, not the router; target:\n{rewritten}"
    );
    assert!(
        std::fs::read_to_string(&router)
            .unwrap()
            .contains("Router body."),
        "the router must remain unchanged after handing off"
    );
}

/// A router in `folder` that hands its target a plain `brief` string. The
/// target leaves the value untyped and includes a leaf, the first document
/// whose schema reads it as a file. Every folder holds its own `brief.md`.
fn router_passing_a_plain_file_string(fixture: &CliProcessFixture, folder: &str, brief: &str, leaf_type: &str) -> std::path::PathBuf {
    for holder in ["one", "two", "tasks", "leaf"] {
        write(&fixture.cwd().join(holder).join("brief.md"), &format!("BRIEF-FROM-{holder}\n"));
    }
    write(
        &fixture.cwd().join("leaf/leaf.md"),
        &format!("---\n$schema:\n  brief: '{leaf_type}'\n  own: file\nown: ./brief.md\n---\n::file {{{{ brief }}}}\n\n::file {{{{ own }}}}\n"),
    );
    write(&fixture.cwd().join("tasks/target.md"), "TARGET={{ brief }}\n\n::file ../leaf/leaf.md\n");
    let router = fixture.cwd().join(folder).join("router.md");
    write(&router, &format!("---\nbrief: {brief}\ninitialize:\n    - {{proxy: '../tasks/target.md'}}\n---\nRouter.\n"));
    router
}

/// The same string from two routers selects each router's own file, one call
/// and one local inclusion later.
fn assert_an_included_leaf_reads_the_routers_file(folder: &str) {
    let fixture = CliProcessFixture::named(&format!("inherited-file-through-inclusion-{folder}"));
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    let router = router_passing_a_plain_file_string(&fixture, folder, "./brief.md", "file");

    let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

    let prompt = std::fs::read_to_string(fixture.home().join("provider-prompt"))
        .unwrap_or_else(|error| panic!("no provider launch ({error}); stderr:\n{output}"));
    assert!(prompt.contains("TARGET=./brief.md"), "untyped in the target, the string is carried as written:\n{prompt}");
    assert!(prompt.contains(&format!("BRIEF-FROM-{folder}")), "the leaf reads the router's file:\n{prompt}");
    assert!(prompt.contains("BRIEF-FROM-leaf"), "the leaf's own value resolves beside the leaf:\n{prompt}");
    let other = if folder == "one" { "two" } else { "one" };
    for stranger in [other, "tasks"] {
        assert!(!prompt.contains(&format!("BRIEF-FROM-{stranger}")), "{stranger}:\n{prompt}");
    }
}

#[test]
fn an_included_leaf_reads_an_inherited_file_beside_the_router_in_one() {
    assert_an_included_leaf_reads_the_routers_file("one");
}

#[test]
fn an_included_leaf_reads_an_inherited_file_beside_the_router_in_two() {
    assert_an_included_leaf_reads_the_routers_file("two");
}

/// The target's own schema is the first to read the router's string as a
/// file, and the router's folder has none: the refusal keeps the registered
/// file-reference code and names that folder, not the target's, which holds
/// a decoy of the same name.
#[cfg(feature = "test-fixtures")]
#[test]
fn a_missing_inherited_file_is_refused_with_the_routers_folder_as_its_base() {
    let fixture = CliProcessFixture::named("inherited-file-missing");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    let router = router_passing_a_plain_file_string(&fixture, "one", "./absent.md", "file");
    write(&fixture.cwd().join("tasks/absent.md"), "a decoy beside the target\n");
    write(
        &fixture.cwd().join("tasks/target.md"),
        "---\n$schema:\n  brief: 'file(eager; required)'\n---\nTARGET={{ brief }}\n",
    );

    let (stderr, diagnostic) = run_compose_failure(&fixture, fixture.cwd(), &router, &[]);

    assert!(!fixture.home().join("provider-prompt").exists(), "no provider launches: {stderr}");
    assert!(stderr.contains("(parameters/missing-file)"), "{stderr}");
    assert_eq!(diagnostic["code"], serde_json::json!("composition.invalid_file_reference"), "{diagnostic}");
    let detail = &diagnostic["detail"];
    assert_eq!(detail["reference"], "./absent.md", "{diagnostic}");
    assert_eq!(detail["property"], "brief", "{diagnostic}");
    assert_eq!(detail["failure"], "no_match", "{diagnostic}");
    let canonical = |path: &std::path::Path| biscuit_file::canonicalize_simplified(path).unwrap();
    let named = |field: &str| {
        let path = detail[field].as_str().unwrap_or_else(|| panic!("`{field}`: {diagnostic}"));
        canonical(std::path::Path::new(path))
    };
    assert_eq!(named("base_dir"), canonical(&fixture.cwd().join("one")), "{diagnostic}");
    assert_eq!(named("source_path"), canonical(&router), "{diagnostic}");
}

#[cfg(feature = "test-fixtures")]
fn assert_direct_and_proxy_file_failure_agree(case: &str, schema: &str, expression: &str, raw: &str) {
    let fixture = CliProcessFixture::named(&format!("caller-file-{case}"));
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    let target = fixture.cwd().join("prompts/target.md");
    write(
        &target,
        &format!("---\n$schema:\n  spec: '{schema}'\n{expression}---\nTarget.\n"),
    );
    let router = fixture.cwd().join("prompts/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: './target.md'}\n---\nRouter.\n",
    );
    let setter = format!("spec={raw}");

    let (direct, direct_diagnostic) =
        run_compose_failure(&fixture, fixture.cwd(), &target, &[&setter]);
    let (proxied, proxied_diagnostic) =
        run_compose_failure(&fixture, fixture.cwd(), &router, &[&setter]);
    let diagnostic_code = match case {
        "lazy-read-missing" => "transclude/missing-file",
        "eager-missing" => "parameters/missing-file",
        "malformed" => "parameters/malformed-path",
        other => panic!("no public file-failure classification for {other}"),
    };
    let diagnostic_headline = format!("({diagnostic_code})");

    for (route, output) in [("direct", &direct), ("proxy", &proxied)] {
        assert!(
            output.contains(&diagnostic_headline),
            "{case} {route} lost the expected typed diagnostic: {output}"
        );
        assert!(
            output.contains(raw),
            "{case} {route} diagnostic lost the raw caller spelling; stderr:\n{output}"
        );
        assert!(
            output.contains("target.md"),
            "{case} {route} diagnostic must retain the target error locus: {output}"
        );
    }
    assert_eq!(
        direct_diagnostic["code"], proxied_diagnostic["code"],
        "{case} changed diagnostic code across proxy: direct={direct_diagnostic} proxy={proxied_diagnostic}"
    );
    assert_eq!(
        direct_diagnostic["code"],
        serde_json::json!("composition.invalid_file_reference"),
        "{case} lost its typed file-reference identity: {direct_diagnostic}"
    );
    for (route, diagnostic) in [
        ("direct", &direct_diagnostic),
        ("proxy", &proxied_diagnostic),
    ] {
        assert_eq!(diagnostic["detail"]["reference"], raw, "{case} {route}");
        assert_eq!(diagnostic["detail"]["property"], "spec", "{case} {route}");
        assert!(
            diagnostic["detail"]["base_dir"].as_str().is_some(),
            "{case} {route} lost the caller base: {diagnostic}"
        );
    }
    assert_eq!(
        direct_diagnostic["detail"]["base_dir"], proxied_diagnostic["detail"]["base_dir"],
        "{case} changed caller base across proxy"
    );
    assert_eq!(
        direct_diagnostic["detail"]["repository_root"],
        proxied_diagnostic["detail"]["repository_root"],
        "{case} changed caller origin across proxy"
    );
    assert_eq!(
        direct_diagnostic["detail"]["candidates"], proxied_diagnostic["detail"]["candidates"],
        "{case} changed selected candidate evidence across proxy"
    );
    if case == "malformed" {
        assert!(direct_diagnostic["detail"]["candidates"].is_null());
    } else {
        let expected_candidate =
            std::path::Path::new(direct_diagnostic["detail"]["base_dir"].as_str().unwrap())
                .join(raw);
        assert_eq!(
            direct_diagnostic["detail"]["candidates"][0]["path"],
            biscuit_file::to_forward_slash_string(&expected_candidate),
            "{case} retained the wrong selected candidate: {direct_diagnostic}"
        );
    }
    if case == "lazy-read-missing" {
        let projected = fixture.cwd().join(raw).to_string_lossy().into_owned();
        for output in [&direct, &proxied] {
            assert!(
                !output.contains(&format!("{projected} Check the reference and inclusion options")),
                "lazy diagnostic exposed only the projected candidate instead of caller evidence: {output}"
            );
        }
    }
}

#[cfg(feature = "test-fixtures")]
#[test]
fn direct_and_proxy_file_failures_keep_equivalent_caller_diagnostics_malformed() {
    assert_direct_and_proxy_file_failure_agree(
        "malformed",
        "file(eager; required)",
        "",
        "@//invalid",
    );
}

#[cfg(feature = "test-fixtures")]
#[test]
fn direct_and_proxy_file_failures_keep_equivalent_caller_diagnostics_eager_missing() {
    assert_direct_and_proxy_file_failure_agree(
        "eager-missing",
        "file(eager; required)",
        "",
        "cases/missing/spec.md",
    );
}

#[cfg(feature = "test-fixtures")]
#[test]
fn direct_and_proxy_file_failures_keep_equivalent_caller_diagnostics_lazy_read_missing() {
    assert_direct_and_proxy_file_failure_agree(
        "lazy-read-missing",
        "file(required)",
        "value: \"{{ frontmatter(spec, 'value') }}\"\n",
        "cases/missing/spec.md",
    );
}

#[cfg(feature = "test-fixtures")]
#[test]
fn dynamic_array_selection_keeps_complete_direct_and_proxy_diagnostics() {
    let fixture = CliProcessFixture::named("caller-file-dynamic-array-diagnostic");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);

    let target = fixture.cwd().join("prompts/target.md");
    let router = fixture.cwd().join("prompts/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: './target.md'}\n---\nRouter.\n",
    );
    let files = r#"files=["missing.md","./missing.md"]"#;
    let caller_root = std::fs::canonicalize(fixture.cwd()).unwrap();
    let mut selected_candidates = Vec::new();

    for (index, raw) in [(0, "missing.md"), (1, "./missing.md")] {
        write(
            &target,
            &format!(
                "---\n$schema:\n  files: 'file(required)[]'\nindex: {index}\nvalue: \"{{{{ frontmatter(files[index], 'value') }}}}\"\n---\nTarget.\n"
            ),
        );

        let (direct, direct_diagnostic) =
            run_compose_failure(&fixture, fixture.cwd(), &target, &[files]);
        let (proxied, proxied_diagnostic) =
            run_compose_failure(&fixture, fixture.cwd(), &router, &[files]);

        for (route, stderr, diagnostic) in [
            ("direct", &direct, &direct_diagnostic),
            ("proxy", &proxied, &proxied_diagnostic),
        ] {
            assert!(
                stderr.contains("(transclude/missing-file)"),
                "{index} {route}: {stderr}"
            );
            assert!(stderr.contains(raw), "{index} {route}: {stderr}");
            assert_eq!(diagnostic["code"], "composition.invalid_file_reference");
            assert_eq!(diagnostic["detail"]["reference"], raw, "{index} {route}");
            assert_eq!(diagnostic["detail"]["property"], "files", "{index} {route}");
            // Compare spellings canonically: a Windows CI runner launches from an
            // 8.3 temp path and the diagnostic keeps the launch spelling.
            let canonical_root = canonical_portable(&caller_root);
            assert_eq!(
                canonical_portable(std::path::Path::new(
                    diagnostic["detail"]["base_dir"]
                        .as_str()
                        .unwrap_or_default()
                )),
                canonical_root,
                "{index} {route} lost the caller base"
            );
            assert_eq!(
                canonical_portable(std::path::Path::new(
                    diagnostic["detail"]["repository_root"]
                        .as_str()
                        .unwrap_or_default()
                )),
                canonical_root,
                "{index} {route} lost the caller repository root"
            );
            // A bound lazy candidate is lexically normalized, so `./missing.md`
            // selects `<root>/missing.md`.
            let selected = std::path::PathBuf::from_iter(caller_root.join(raw).components());
            assert_eq!(
                canonical_portable(std::path::Path::new(
                    diagnostic["detail"]["candidates"][0]["path"]
                        .as_str()
                        .unwrap_or_default()
                )),
                canonical_portable(&selected),
                "{index} {route} lost the selected candidate"
            );
        }
        assert_eq!(
            direct_diagnostic, proxied_diagnostic,
            "dynamic array diagnostic changed across proxy for index {index}"
        );
        selected_candidates.push(std::path::PathBuf::from(
            direct_diagnostic["detail"]["candidates"][0]["path"]
                .as_str()
                .unwrap(),
        ));
    }

    assert_eq!(
        selected_candidates[0], selected_candidates[1],
        "aliased raw spellings must retain distinct references for one semantic candidate"
    );
}

/// Portable spelling of a path after canonicalizing its longest existing
/// ancestor, so a GitHub Windows runner's 8.3 `RUNNER~1` temp spelling and the
/// long `runneradmin` spelling compare equal without requiring the leaf to exist.
#[cfg(feature = "test-fixtures")]
fn canonical_portable(path: &std::path::Path) -> String {
    let mut existing = path;
    let mut tail = Vec::new();
    while !existing.exists() {
        let Some(parent) = existing.parent() else {
            break;
        };
        if let Some(name) = existing.file_name() {
            tail.push(name.to_os_string());
        }
        existing = parent;
    }
    let mut out =
        biscuit_file::canonicalize_simplified(existing).unwrap_or_else(|_| existing.to_path_buf());
    for name in tail.into_iter().rev() {
        out.push(name);
    }
    biscuit_file::to_forward_slash_string(&out)
}

#[test]
fn shipped_review_router_non_tty_partial_fails_before_initialize() {
    let fixture = CliProcessFixture::named("review-router-non-tty-partial");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    let package = fixture.cwd().join("packages/example");
    write(
        &package.join("fixes/2026-09-10-local-affected-scope/spec.md"),
        "---\nreviewed: true\n---\nSpecification.\n",
    );
    // A frozen copy of the review router, intentionally not kept in step with
    // `prompts/review.md`.
    let router = fixture.cwd().join("prompts/review.md");
    write(&router, include_str!("../fixtures/frozen_prompts/prompts/review.md"));

    // The fixture package is the caller's launch origin, separate from the router.
    let mut command = fixture.command_builder().ambient_context(&package).build();
    let output = command
        .args(["compose", "--goose", "-y"])
        .arg(&router)
        .arg("spec=fixes/2026-09-10-local")
        .assert()
        .failure()
        .get_output()
        .stderr
        .clone();
    let stderr = crate::common::report_words(&String::from_utf8_lossy(&output));
    assert!(stderr.contains("(parameters/missing-file)") && stderr.contains("no file exists there"), "{stderr}");
    assert!(stderr.contains("fixes/2026-09-10-local"), "{stderr}");
    assert!(!stderr.contains("lifecycle evaluation error"), "{stderr}");
    assert!(!fixture.home().join("provider-prompt").exists(), "{stderr}");
}

/// The caller's document declares no schema, so the proxy target is the first
/// document that can classify `spec` as a file input. The target's own
/// `initialize` reads that value, so the resolution pass has to run again for
/// the adopted document — skipping it there returns the lifecycle evaluation
/// error this fix removed instead of the typed schema diagnostic.
#[test]
fn proxy_target_partial_is_resolved_before_the_target_initialize() {
    let fixture = CliProcessFixture::named("review-router-proxy-target-partial");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    let package = fixture.cwd().join("packages/example");
    write(
        &package.join("fixes/2026-09-10-local-affected-scope/spec.md"),
        "---\nreviewed: true\n---\nSpecification.\n",
    );
    write(
        &fixture.cwd().join("prompts/review.md"),
        include_str!("../fixtures/frozen_prompts/prompts/review.md"),
    );
    let entry = fixture.cwd().join("prompts/entry.md");
    write(
        &entry,
        "---\ninitialize:\n    - proxy: ./review.md\n---\nEntry without a schema.\n",
    );

    let mut command = fixture.command_builder().ambient_context(&package).build();
    let output = command
        .args(["compose", "--goose", "-y"])
        .arg(&entry)
        .arg("spec=fixes/2026-09-10-local")
        .assert()
        .failure()
        .get_output()
        .stderr
        .clone();
    let stderr = crate::common::report_words(&String::from_utf8_lossy(&output));
    assert!(stderr.contains("(parameters/missing-file)") && stderr.contains("no file exists there"), "{stderr}");
    assert!(stderr.contains("fixes/2026-09-10-local"), "{stderr}");
    assert!(!stderr.contains("lifecycle evaluation error"), "{stderr}");
    assert!(!fixture.home().join("provider-prompt").exists(), "{stderr}");
}

#[test]
fn shipped_review_router_literal_does_not_collect_absent_route_inputs() {
    let fixture = CliProcessFixture::named("review-router-literal-route");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    let package = fixture.cwd().join("packages/example");
    write(
        &package.join("fixes/case/spec.md"),
        "---\nreviewed: true\nmarker: caller-spec\n---\nSpecification.\n",
    );
    let router = fixture.cwd().join("prompts/review.md");
    write(&router, include_str!("../fixtures/frozen_prompts/prompts/review.md"));
    write(
        &fixture.cwd().join("prompts/_reviews/feature-review.md"),
        "---\n$schema:\n  spec: file(required;eager;match(**/*spec*.md))\nselected: \"{{ frontmatter(spec, 'marker') }}\"\n---\nSELECTED={{ selected }}\n",
    );
    let stderr = run_compose(&fixture, &package, &router, &["spec=fixes/case/spec.md"]);
    let prompt = std::fs::read_to_string(fixture.home().join("provider-prompt")).unwrap();
    assert!(prompt.contains("SELECTED=caller-spec"), "{prompt}");
    assert!(!stderr.contains("Use this file"), "{stderr}");
    assert!(!stderr.contains("did not match a file directly"), "{stderr}");
}

/// The review router's `review` entry point sits below two guards that test
/// inputs this route never supplies. Those guards must evaluate falsy and fall
/// through rather than raising on an optional input nobody passed.
#[test]
fn shipped_review_router_reaches_the_review_route_past_the_absent_spec_guard() {
    let fixture = CliProcessFixture::named("review-router-review-route");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    let package = fixture.cwd().join("packages/example");
    write(
        &package.join("fixes/case/review-1.md"),
        "---\nimplemented: true\nmarker: caller-review\n---\n# Review 1\n",
    );
    let router = fixture.cwd().join("prompts/review.md");
    write(&router, include_str!("../fixtures/frozen_prompts/prompts/review.md"));
    write(
        &fixture.cwd().join("prompts/_reviews/suggestion-review.md"),
        "---\n$schema:\n  review: file(required;eager;match(**/*review*.md))\nselected: \"{{ frontmatter(review, 'marker') }}\"\n---\nSELECTED={{ selected }}\n",
    );

    let stderr = run_compose(&fixture, &package, &router, &["review=fixes/case/review-1.md"]);

    let prompt = std::fs::read_to_string(fixture.home().join("provider-prompt")).unwrap();
    assert!(
        prompt.contains("SELECTED=caller-review"),
        "the review route must reach suggestion-review; prompt:\n{prompt}"
    );
    assert!(
        !stderr.contains("references undefined variable"),
        "an unsupplied optional input must not crash a routing guard; stderr:\n{stderr}"
    );
}

/// A file value inside a whole object a caller supplied: launch pre-validation
/// and composition judge it from the launch directory, as they do a top-level
/// one, while a document sits in a folder of its own.
mod nested_supplied_file {
    use super::*;

    const UNION_SCHEMA: &str = "kind: schema\n\
        types:\n  node:\n    avatar: file(eager; match(./assets/*.png))\n    children: node[]\n\
        $schema:\n  - kind: literal(image)\n    author: node\n  - kind: literal(other)\n    title: string(required)\n";

    struct Launch {
        fixture: CliProcessFixture,
        directory: std::path::PathBuf,
        document: std::path::PathBuf,
    }

    impl Launch {
        fn new(name: &str, relative_launch: &str, document: &str) -> Self {
            let fixture = CliProcessFixture::named(name);
            fixture.initialize_repository();
            fixture.seed_user_config();
            install_goose(&fixture);
            let directory = fixture.cwd().join(relative_launch);
            let document_path = directory.join("sub/doc.md");
            write(&document_path, document);
            write(&directory.join("assets/avatar.png"), "launch");
            Self { fixture, directory, document: document_path }
        }

        fn run(&self, setter: &str) -> assert_cmd::assert::Assert {
            // Escape: a caller's relative file resolves from this launch directory.
            self.fixture
                .command_builder()
                .ambient_context(&self.directory)
                .build()
                .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
                .args(["compose", "--goose", self.document.to_str().unwrap(), setter])
                .assert()
        }

        fn assert_accepts_the_launch_file(&self, setter: &str) {
            self.run(setter).success();
            self.assert_prompt_holds_the_launch_file();
        }

        fn assert_prompt_holds_the_launch_file(&self) {
            let prompt = std::fs::read_to_string(self.fixture.home().join("provider-prompt")).unwrap();
            // The stub records its whole argument list: the prompt, then `--system`.
            let rendered = prompt
                .split_once("AVATAR=")
                .and_then(|(_, rest)| rest.split_once(" --system"))
                .map(|(value, _)| value)
                .unwrap_or_else(|| panic!("no avatar rendered; prompt:\n{prompt}"));
            // A selected file renders its repository-relative spelling.
            let expected = self.directory.join("assets/avatar.png");
            let expected = expected.strip_prefix(self.fixture.cwd()).unwrap();
            assert_eq!(rendered, biscuit_file::to_forward_slash_string(expected), "prompt:\n{prompt}");
        }

        fn refusal(&self, setter: &str) -> String {
            let output = self.run(setter).failure();
            assert!(!self.fixture.home().join("provider-prompt").exists());
            strip_ansi(&String::from_utf8_lossy(&output.get_output().stderr))
        }
    }

    const BODY: &str = "AVATAR={{ author.avatar }}\n";
    const OBJECT: &str = r#"author={"avatar":"assets/avatar.png"}"#;
    const OBJECT_WITH_CHILDREN: &str = r#"author={"avatar":"assets/avatar.png","children":[]}"#;

    #[test]
    fn under_an_optional_inline_property() {
        let launch = Launch::new(
            "nested-file-optional",
            "launch",
            &format!("---\n$schema:\n  author:\n    avatar: file(eager)\n---\n{BODY}"),
        );
        launch.assert_accepts_the_launch_file(OBJECT);
    }

    #[test]
    fn under_a_required_inline_property() {
        let launch = Launch::new(
            "nested-file-required",
            "launch",
            &format!("---\n$schema:\n  author:\n    avatar: file(required; eager)\n---\n{BODY}"),
        );
        launch.assert_accepts_the_launch_file(OBJECT);
    }

    #[test]
    fn under_a_root_union_with_a_named_type() {
        let launch = Launch::new(
            "nested-file-union",
            "launch",
            &format!("---\n$schema: ../s.yaml\nkind: image\n---\n{BODY}"),
        );
        write(&launch.directory.join("s.yaml"), UNION_SCHEMA);
        launch.assert_accepts_the_launch_file(OBJECT_WITH_CHILDREN);
    }

    /// Launching at the repository root, a document's bare reference also finds
    /// the file through the repository tier, so the verdict that would differ is
    /// `match` rather than existence.
    #[test]
    fn under_a_named_type_when_the_repository_also_finds_it() {
        let launch = Launch::new(
            "nested-file-repository-tier",
            ".",
            &format!("---\n$schema: ../s.yaml\nkind: image\n---\n{BODY}"),
        );
        write(&launch.directory.join("s.yaml"), UNION_SCHEMA);
        launch.assert_accepts_the_launch_file(OBJECT_WITH_CHILDREN);
    }

    #[test]
    fn only_in_the_documents_folder_is_refused() {
        let launch = Launch::new(
            "nested-file-document-only",
            "launch",
            &format!("---\n$schema:\n  author:\n    avatar: file(eager)\n---\n{BODY}"),
        );
        write(&launch.directory.join("sub/doc-only.png"), "document");
        let stderr = launch.refusal(r#"author={"avatar":"doc-only.png"}"#);
        assert!(stderr.contains("doc-only.png"), "{stderr}");
    }

    #[test]
    fn only_in_the_documents_folder_is_refused_under_a_required_property() {
        let launch = Launch::new(
            "nested-file-document-only-required",
            "launch",
            &format!("---\n$schema:\n  author:\n    avatar: file(required; eager)\n---\n{BODY}"),
        );
        write(&launch.directory.join("sub/doc-only.png"), "document");
        let stderr = launch.refusal(r#"author={"avatar":"doc-only.png"}"#);
        assert!(stderr.contains("doc-only.png"), "{stderr}");
    }

    #[test]
    fn outside_the_glob_is_refused() {
        let launch = Launch::new(
            "nested-file-outside-glob",
            "launch",
            &format!("---\n$schema: ../s.yaml\nkind: image\n---\n{BODY}"),
        );
        write(&launch.directory.join("s.yaml"), UNION_SCHEMA);
        write(&launch.directory.join("other/outside.png"), "launch");
        let stderr = launch.refusal(r#"author={"avatar":"other/outside.png","children":[]}"#);
        assert!(stderr.contains("other/outside.png"), "{stderr}");
    }

    #[test]
    fn missing_everywhere_is_refused_under_an_optional_property() {
        let launch = Launch::new(
            "nested-file-missing",
            "launch",
            &format!("---\n$schema:\n  author:\n    avatar: file(eager)\n---\n{BODY}"),
        );
        let stderr = launch.refusal(r#"author={"avatar":"nowhere.png"}"#);
        assert!(stderr.contains("nowhere.png"), "{stderr}");
    }

    #[test]
    fn through_a_sequence_prompt_task() {
        let launch = Launch::new(
            "nested-file-sequence",
            "launch",
            &format!("---\n$schema:\n  author:\n    avatar: file(eager)\n---\n{BODY}"),
        );
        let sequence = launch.directory.join("sub/sequence.yaml");
        write(&sequence, "kind: sequence\nsequence:\n  - name: step\n    prompt: doc.md\n");
        // Escape: a caller's relative file resolves from this launch directory.
        launch
            .fixture
            .command_builder()
            .ambient_context(&launch.directory)
            .build()
            .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
            .args(["sequence", "--goose", sequence.to_str().unwrap(), OBJECT])
            .assert()
            .success();
        launch.assert_prompt_holds_the_launch_file();
    }

    #[cfg(feature = "test-fixtures")]
    #[test]
    fn a_refusal_names_the_launch_directory() {
        let launch = Launch::new(
            "nested-file-refusal-base",
            "launch",
            &format!("---\n$schema:\n  author:\n    avatar: file(eager)\n---\n{BODY}"),
        );
        let (stderr, diagnostic) = run_compose_failure(
            &launch.fixture,
            &launch.directory,
            &launch.document,
            &[r#"author={"avatar":"nowhere.png"}"#],
        );
        assert_eq!(diagnostic["code"], "composition.invalid_file_reference", "{stderr}");
        assert_eq!(
            canonical_portable(std::path::Path::new(diagnostic["detail"]["base_dir"].as_str().unwrap_or_default())),
            canonical_portable(&launch.directory),
            "{stderr}"
        );
    }

    #[test]
    fn a_top_level_file_is_the_control() {
        let launch = Launch::new(
            "nested-file-top-level-control",
            "launch",
            "---\n$schema:\n  avatar: file(eager)\n---\nAVATAR={{ avatar }}\n",
        );
        launch.assert_accepts_the_launch_file("avatar=assets/avatar.png");
    }
}
