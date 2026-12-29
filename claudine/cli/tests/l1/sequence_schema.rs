//! Integration tests for `claudine sequence` schema validation.
//!
//! Split out of `sequence_cli.rs`: covers cross-step required-property
//! aggregation, set-override satisfaction, unsupported-shape typed
//! errors, per-step `step_timeout` override, and post-shell-expansion
//! schema validation.

use predicates::str::contains;
use std::fs;
use crate::common;
use common::{CliProcessFixture, strip_ansi, write_executable};

// ============================================================================
// Phase 5: schema validation
// ============================================================================

#[cfg(unix)]
#[test]
fn sequence_aggregates_missing_required_properties_across_steps() {
    // A non-TTY sequence run with `$schema` declaring an eager required property
    // that no step supplies must abort BEFORE any provider session is
    // launched, surfacing every failing step in a single error.
    let fixture = CliProcessFixture::named("sequence-unsupported-shape");
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("seq.md");
    fs::write(
        &md_file,
        r#"---
$schema:
  topic: 'string(required; eager)'
sequence:
  - alpha
  - beta
---
Step about {{topic}}.
"#,
    )
    .unwrap();

    // Provider stub records every invocation so we can prove it was
    // never called.
    write_executable(
        &fixture.bin_dir().join("goose"),
        &format!(
            "#!/bin/sh\necho touched >> {count}\nexit 0\n",
            count = count_path.display()
        ),
    );

    let assert = fixture
        .command()
        .args(["sequence", "--goose", md_file.to_str().unwrap()])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    // The run returns the typed, per-step aggregate (its message closes the
    // report), and the report names the root's one missing input once,
    // not once per step that inherits it.
    let flat = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("The run stopped at: sequence schema validation failed for 2 step(s) or document(s); missing required properties"),
        "expected the aggregated typed failure; stderr:\n{plain}"
    );
    assert!(
        !plain.contains("MarkdownError"),
        "raw MarkdownError leaked instead of typed Claudine error; stderr:\n{plain}"
    );
    assert_eq!(
        flat.matches("`topic` (string) is required and has no value").count(),
        1,
        "expected the `topic` input once; stderr:\n{plain}"
    );
    assert!(
        !count_path.exists(),
        "no provider session should have been launched; stub recorded a call"
    );
}

#[cfg(unix)]
#[test]
fn sequence_set_override_satisfies_required_schema() {
    // The aggregated path retries cleanly when the user supplies the
    // missing value via `--set` so no error reaches the provider.
    let fixture = CliProcessFixture::named("sequence-set-override");

    let md_file = fixture.cwd().join("seq.md");
    fs::write(
        &md_file,
        r#"---
$schema:
  topic: 'string(required)'
sequence:
  - one
  - two
---
Working on {{topic}} ({{seq}}).
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        "#!/bin/sh\ncat > /dev/null\nexit 0\n",
    );

    fixture
        .command()
        .args([
            "sequence",
            "--goose",
            md_file.to_str().unwrap(),
            "topic=async",
        ])
        .assert()
        .success();
}

#[cfg(unix)]
#[test]
fn sequence_unsupported_shape_surfaces_typed_error_under_tty_pref() {
    // When the run is non-TTY (stdin/stderr are pipes here), the sequence
    // path MUST emit an aggregated `sequence missing properties` report
    // rather than promoting the first unsupported shape to
    // `UnsupportedInteractiveSchema`. This matches the direct `compose`
    // path's behavior in `pre_validate_with_interactive_collection`,
    // which only short-circuits to the unsupported error when interactive
    // collection is actually allowed.
    //
    // Regression target (review-5 medium): we previously promoted the
    // unsupported shape unconditionally, which forced users to see a
    // shape-specific error even when they could have fixed the sequence
    // by editing two files in one pass via the aggregated report.
    let fixture = CliProcessFixture::named("sequence-step-timeout-override");
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("seq.md");
    fs::write(
        &md_file,
        r#"---
$schema:
  config: 'object(required; eager)'
sequence:
  - alpha
  - beta
---
Step about {{config}}.
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        &format!(
            "#!/bin/sh\necho touched >> {count}\nexit 0\n",
            count = count_path.display()
        ),
    );

    let assert = fixture
        .command()
        .args(["sequence", "--goose", md_file.to_str().unwrap()])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    // Non-TTY must report the missing input and return the aggregated
    // sequence failure, NOT the unsupported-shape error.
    let flat = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(
        flat.contains("The run stopped at: sequence schema validation failed for 2 step(s) or document(s); missing required properties"),
        "expected the aggregated typed failure; stderr:\n{plain}"
    );
    assert!(
        !plain.to_lowercase().contains("unsupported interactive schema"),
        "non-TTY must NOT short-circuit to UnsupportedInteractiveSchema; stderr:\n{plain}"
    );
    assert!(
        flat.contains("`config` (object) is required and has no value"),
        "expected the `config` input in the report; stderr:\n{plain}"
    );
    assert!(
        !count_path.exists(),
        "no provider session should have been launched; stub recorded a call"
    );
}

// ============================================================================
// Per-step step_timeout override
// ============================================================================

/// Verifies that a step-level `step_timeout` (declared in a sequence step's
/// raw state object) overrides the document-level `step_timeout`. The step
/// binding exposes authored properties under `seq`, so
/// per-step `step_timeout` is surfaced via `{{ seq.step_timeout || ... }}`
/// interpolation in the document frontmatter.
///
/// Test shape:
/// - Document `step_timeout` falls back to `30s` when the step does not
///   declare one, but uses `seq.step_timeout` when the step does.
/// - Step 1 has no `step_timeout`, so the effective deadline is `30s`. The
///   fake provider completes quickly and the step succeeds.
/// - Step 2 declares `step_timeout: 0.5s` at the step level. The fake
///   provider emits a start event and then stalls, so the step is killed with
///   a `step_timeout` error well before the 30s document fallback would.
#[cfg(unix)]
#[test]
fn sequence_per_step_step_timeout_override() {
    let fixture = CliProcessFixture::named("sequence-missing-required");
    let count_path = fixture.cwd().join("call-count.txt");

    // Document-level step_timeout defaults to 30s; a step may override by
    // setting `step_timeout` at the step level, which the overlay exposes
    // via `seq.step_timeout`. Step 2 sets it to 0.5s: the stall below is
    // unconditional, so the budget only has to outlast the gap between the
    // fixture's two `printf` lines (back-to-back, no sleep) — 0.5s is two
    // orders of magnitude above that even under WSL2 contention, and it
    // costs 0.5s + one 0.1s tick instead of a whole second.
    let md_file = fixture.cwd().join("seq.md");
    fs::write(
        &md_file,
        r#"---
step_timeout: '{{ seq.step_timeout || "30s" }}'
sequence:
  - name: fast
  - name: slow
    step_timeout: 0.5s
---
Run step {{ seq.name }}
"#,
    )
    .unwrap();

    // Fake opencode tracks invocation count. Step 1 emits a structured
    // session quickly and exits; step 2 emits a start event only and then
    // sleeps well past the step-level 0.5s deadline. The wait loop must
    // terminate the silent child without letting the test block for the
    // document-level 30s fallback.
    write_executable(
        &fixture.bin_dir().join("opencode"),
        r#"#!/bin/sh
if [ "$1" = "models" ]; then
    echo '[]'
    exit 0
fi
count=0
if [ -f "$CLAUDINE_COUNT_FILE" ]; then
  IFS= read -r count < "$CLAUDINE_COUNT_FILE"
fi
count=$((count + 1))
printf '%s' "$count" > "$CLAUDINE_COUNT_FILE"

if [ "$count" = "1" ]; then
  printf '%s\n' '{"type":"step_start","sessionID":"ses_step1"}'
  printf '%s\n' '{"type":"text","text":"fast step done"}'
  printf '%s\n' '{"type":"step_complete","usage":{"input_tokens":1,"output_tokens":1,"total_tokens":2},"duration_ms":10}'
  exit 0
fi

# Step 2: emit start + finish so both `last_event_at` and
# `provider_status` are populated, then stall so the step-silence
# deadline fires. The OpenCode `provider_status` grace requires at
# least one observed `step_finish` boundary before allowing
# `step_timeout` to fire.
printf '%s\n' '{"type":"step_start","sessionID":"ses_step2"}'
printf '%s\n' '{"type":"step_finish","sessionID":"ses_step2","part":{"reason":"tool-calls","tokens":{"input":1,"output":1,"total":2}}}'
sleep 30
exit 0
"#,
    );

    // The 10s command timeout keeps the run well short of the 30s document
    // fallback; which budget fired is proven from the diagnostic below, not
    // from wall time, which a loaded runner stretches.
    let assert = fixture
        .command()
        .env("CLAUDINE_WATCHDOG_INTERVAL", "0.1s")
        .env("OPENCODE_MODEL", "test-model")
        .env("CLAUDINE_COUNT_FILE", &count_path)
        .timeout(std::time::Duration::from_secs(10))
        .args(["sequence", "--opencode", md_file.to_str().unwrap()])
        .assert()
        .failure();

    let calls = fs::read_to_string(&count_path).unwrap();
    assert_eq!(
        calls.trim(),
        "2",
        "both steps should be launched before the stall on step 2 is detected"
    );

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    assert!(
        plain.contains("1 succeeded") && plain.contains("1 failed"),
        "summary should record step 1 success and step 2 failure; stderr: {plain}"
    );
    // The silence budget is rendered in whole seconds, so the step's 0.5s
    // budget reads `0s`; the 30s fallback, or the budget reverting to a
    // whole-second value, would name `30s` or `1s`.
    assert!(
        plain.contains("no stream activity for 0") && plain.contains("terminating due to step_timeout"),
        "the step-level sub-second step_timeout should fire; stderr: {plain}"
    );
}

// ============================================================================
// Post-shell-expansion schema validation in sequence (review-6 high finding)
// ============================================================================

#[cfg(unix)]
fn allow_shell_prefixes(home: &std::path::Path, prefixes: &[&str]) {
    let body: String = prefixes.iter().map(|p| format!("prefix {p}\n")).collect();
    crate::common::write_shell_permissions(home, &body);
}

#[cfg(unix)]
#[test]
fn sequence_shell_expanded_value_violating_schema_aborts_step() {
    // A sequence step whose post-shell effective frontmatter violates the
    // schema must surface a SchemaValidation error and not launch the
    // provider for that step.
    let fixture = CliProcessFixture::named("sequence-shell-schema-violation");
    allow_shell_prefixes(fixture.home(), &["echo"]);
    let count_path = fixture.cwd().join("call-count.txt");

    let md_file = fixture.cwd().join("seq.md");
    fs::write(
        &md_file,
        r#"---
$schema:
  tier: 'enum(small, medium, large; required)'
sequence:
  - alpha
tier: $(echo huge)
---
Step {{seq}} with tier {{tier}}.
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        &format!(
            "#!/bin/sh\necho touched >> {count}\nexit 0\n",
            count = count_path.display()
        ),
    );

    let assert = fixture
        .command()
        .args(["sequence", "--goose", md_file.to_str().unwrap()])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    assert!(
        plain.contains("parameters/invalid-value"),
        "expected SchemaValidation surface for shell-expanded sequence step; stderr:\n{plain}"
    );
    assert!(
        !count_path.exists(),
        "no provider launch should occur on post-shell invalid value"
    );
    // Silence unused linter for the predicates import that other tests use.
    let _ = contains("");
}

#[cfg(unix)]
#[test]
fn sequence_malformed_step_document_preserves_frontmatter_mismatch() {
    let fixture = CliProcessFixture::named("sequence-malformed-step-doc");
    let count_path = fixture.cwd().join("call-count.txt");

    let valid_doc = fixture.cwd().join("valid.md");
    fs::write(&valid_doc, "---\ntitle: Valid\n---\n# Valid\n").unwrap();

    let malformed_doc = fixture.cwd().join("bad.md");
    fs::write(
        &malformed_doc,
        "----\ntitle: Bad step document\n----\n# Should not compose\n",
    )
    .unwrap();

    let md_file = fixture.cwd().join("seq.md");
    fs::write(
        &md_file,
        format!(
            r#"---
sequence:
  - name: valid
    doc: {}
  - name: malformed
    doc: {}
loaded_title: "{{{{ frontmatter(seq.doc, 'title') }}}}"
---
Step {{{{ seq.name }}}}: {{{{ loaded_title }}}}
"#,
            valid_doc.display(),
            malformed_doc.display()
        ),
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        &format!(
            "#!/bin/sh\necho touched >> {count}\nexit 0\n",
            count = count_path.display()
        ),
    );

    let assert = fixture
        .command()
        .args(["sequence", "--goose", md_file.to_str().unwrap()])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    // The prose renderer hard-wraps the error inside a box at the terminal
    // width, so the message can be split across rows. Drop the box borders and
    // collapse whitespace runs before matching — the assertion is that the
    // typed parse refusal reaches the operator, not that it fits on one line.
    let collapsed = plain
        .replace('┃', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        collapsed.contains("(expression/arguments/invalid-value)") && collapsed.contains("as Markdown. Correct that file."),
        "expected the typed Markdown-parse refusal of the step document; stderr:\n{plain}"
    );
    assert!(
        collapsed.contains("bad.md"),
        "expected the malformed step document path in the error; stderr:\n{plain}"
    );
    assert!(
        !plain.contains("missing properties")
            && !plain.contains("(agent/missing)"),
        "malformed step document must not degrade to a generic sequence/provider error; stderr:\n{plain}"
    );
    assert!(
        !count_path.exists(),
        "no provider session should launch when a step document is malformed"
    );
}

/// A sequence step's proxied target is prepared with a denied interactive
/// policy, so a caller-supplied partial the target declares as an eager
/// `file(match)` is never completed through this entry. What that must produce
/// is the typed schema diagnostic, raised while preparing the adopted target
/// and naming the target's own `/spec` property — **not** the lifecycle
/// evaluation error `frontmatter(spec, ...)` raises when it dereferences an
/// unresolved partial. That lifecycle error is the defect
/// `fixes/2026-09-10-no-interactive-completion` removed, and seeing it here
/// would mean the supplied-file pass never ran for the target that
/// `run_step_proxy_loop` adopts.
///
/// The denied policy itself is not observable from L1: with no TTY the chooser
/// could not run even if the policy allowed it, so both settings land on the
/// same typed diagnostic. The outcome above is the contract worth pinning; the
/// spec rules new sequence interaction modes out of scope.
#[cfg(unix)]
#[test]
fn sequence_proxy_target_partial_fails_typed_before_the_target_initialize() {
    let fixture = CliProcessFixture::named("sequence-proxy-supplied-partial");
    let count_path = fixture.cwd().join("call-count.txt");

    fixture.initialize_repository();
    fixture.seed_user_config();

    // A real candidate for the substring, so the partial is genuinely
    // completable and only the denied policy stops it.
    let spec = fixture.cwd().join("fixes/2026-09-10-local-affected-scope/spec.md");
    fs::create_dir_all(spec.parent().unwrap()).unwrap();
    fs::write(&spec, "---\nreviewed: true\n---\nSpecification.\n").unwrap();

    // The shipped router is the proxy target: it is the first document to
    // classify `spec` as a file input, and its own `initialize` guard reads
    // that value through `frontmatter()`.
    // A frozen copy, intentionally not kept in step with `prompts/review.md`.
    let target = fixture.cwd().join("review.md");
    fs::write(&target, include_str!("../fixtures/frozen_prompts/prompts/review.md")).unwrap();

    let md_file = fixture.cwd().join("seq.md");
    fs::write(
        &md_file,
        r#"---
sequence:
  - alpha
initialize:
  - proxy: "./review.md"
---
Step {{ seq }}.
"#,
    )
    .unwrap();

    write_executable(
        &fixture.bin_dir().join("goose"),
        &format!(
            "#!/bin/sh\necho touched >> {count}\nexit 0\n",
            count = count_path.display()
        ),
    );

    let assert = fixture
        .command()
        .args([
            "sequence",
            "--goose",
            md_file.to_str().unwrap(),
            "spec=fixes/2026-09-10-local",
        ])
        .assert()
        .failure();

    let stderr = String::from_utf8_lossy(&assert.get_output().stderr);
    let plain = strip_ansi(&stderr);
    let collapsed = plain
        .replace('┃', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        collapsed.contains("parameters/missing-file"),
        "expected the typed schema surface; stderr:\n{plain}"
    );
    assert!(
        collapsed.contains("review.md"),
        "the diagnostic must name the adopted proxy target; stderr:\n{plain}"
    );
    assert!(
        collapsed.contains("/spec"),
        "the diagnostic must name the target's own property; stderr:\n{plain}"
    );
    assert!(
        collapsed.contains("no file exists there"),
        "expected the actionable unresolved-file reason; stderr:\n{plain}"
    );
    assert!(
        collapsed.contains("fixes/2026-09-10-local"),
        "the diagnostic must name the caller's partial; stderr:\n{plain}"
    );
    // The discriminator: the guard must never have read the partial. If the
    // supplied-file pass is skipped for the adopted target, `frontmatter()`
    // raises and these two appear instead of the diagnostic above.
    assert!(
        !collapsed.contains("lifecycle evaluation error"),
        "the partial reached the target's initialize; stderr:\n{plain}"
    );
    assert!(
        !collapsed.contains("invalid file path"),
        "the partial was dereferenced as a path; stderr:\n{plain}"
    );
    assert!(
        !count_path.exists(),
        "no provider session may launch for an unresolved supplied partial"
    );
}

// ============================================================================
// Declaration shapes at each admission route
// ============================================================================
//
// One sequence writes every accepted special shape (an empty
// `default-values`, a null fallback entry, an empty `with`, a null `with`
// entry, an action with no `with`, and an empty typed list) and runs. Each
// refusal is that sequence with one declaration changed: the run names the
// registered code and where the declaration was written, and launches
// nothing. The full matrix of shapes is proven in-process by
// `composition::sequence::preflight::declaration_shapes_tests`.

#[cfg(feature = "test-fixtures")]
mod declaration_shapes {
    use super::*;

    const SEQUENCE: &str = "kind: sequence\ndefault-values: {}\nstart: [{ append_line: [events.log, started] }]\nsequence:\n  - name: typed\n    prompt: ./typed.md\n    with: { ranks: [] }\n  - name: cleared\n    prompt: ./leaf.md\n    default-values: { region: null }\n    with: { topic: null }\n  - name: empty\n    prompt: ./leaf.md\n    with: {}\n  - name: routed\n    prompt: ./router.md\n";
    const LEAF: &str = "---\nagent: goose\n$schema: { topic: string }\ntopic: own\n---\nLeaf [{{ topic }}].\n";
    const TYPED: &str = "---\nagent: goose\n$schema:\n  ranks: 'number[]'\n---\nRanks {{ ranks }}.\n";
    const ROUTER: &str = "---\nagent: goose\ninitialize:\n  - proxy: { target: ./leaf.md }\n---\nRouter.\n";

    struct Run {
        code: Option<i32>,
        /// Stderr without color, frame, or wrapping.
        report: String,
        stderr: String,
        /// The fixture's files by name, as the run left them.
        sources: Vec<(String, String)>,
        prompts: Vec<String>,
        started: bool,
    }

    /// Runs [`SEQUENCE`] with `from` replaced by `to` in `file`.
    fn run(file: &str, from: &str, to: &str) -> Run {
        let fixture = CliProcessFixture::named("sequence-declaration-shapes");
        for (name, text) in [("seq.yaml", SEQUENCE), ("leaf.md", LEAF), ("typed.md", TYPED), ("router.md", ROUTER)] {
            let text = if name == file { assert!(text.contains(from), "{name} has no `{from}`"); text.replace(from, to) } else { text.to_string() };
            fs::write(fixture.cwd().join(name), text).unwrap();
        }
        spawn(&fixture, "sequence", "seq.yaml")
    }

    /// Runs `claudine <command> --yolo <entry>` over the fixture's files.
    fn spawn(fixture: &CliProcessFixture, command: &str, entry: &str) -> Run {
        fixture.install_fake_provider("goose");
        let launches = fixture.cwd().join("launches");
        let output = fixture.command().env("FAKE_DIR", &launches)
            .args([command, "--yolo"]).arg(fixture.cwd().join(entry)).output().unwrap();
        assert!(!fixture.audio_spool().exists());
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
        let report = stderr.replace('\u{2503}', " ").split_whitespace().collect::<Vec<_>>().join(" ");
        Run {
            code: output.status.code(),
            report,
            stderr,
            sources: fs::read_dir(fixture.cwd()).unwrap().map(|entry| entry.unwrap().path())
                .filter(|path| path.is_file())
                .map(|path| (path.file_name().unwrap().to_string_lossy().into_owned(), fs::read_to_string(path).unwrap()))
                .collect(),
            prompts: (1..).map_while(|n| fs::read_to_string(launches.join(format!("launch-{n}.txt"))).ok()).collect(),
            started: fixture.cwd().join("events.log").exists(),
        }
    }

    #[test]
    fn every_accepted_shape_runs() {
        let run = run("seq.yaml", "kind: sequence\n", "kind: sequence\n");
        assert_eq!(run.code, Some(0), "{}", run.report);
        let bodies: Vec<&str> = run.prompts.iter().flat_map(|prompt| prompt.lines())
            .filter(|line| line.starts_with("Leaf") || line.starts_with("Ranks")).collect();
        assert_eq!(bodies, ["Ranks [].", "Leaf [].", "Leaf [own].", "Leaf [own]."], "{}", run.report);
    }

    /// The run failed with `code`, its report containing `text`, before any
    /// provider launched.
    fn assert_refused(run: &Run, code: &str, text: &str) {
        assert_ne!(run.code, Some(0), "{}", run.report);
        assert!(run.prompts.is_empty(), "launched {:?}: {}", run.prompts, run.report);
        assert!(run.report.contains(&format!("({code})")), "{}", run.report);
        assert!(run.report.contains(text), "no `{text}`: {}", run.report);
    }

    /// [`assert_refused`], with the token at `at` marked in its own file.
    fn assert_refused_at(run: &Run, code: &str, at: &str) {
        let file = at.split(':').next().unwrap();
        assert_refused(run, code, file);
        let source = &run.sources.iter().find(|(name, _)| name == file).unwrap().1;
        assert!(common::marks(&run.stderr, at, source) > 0, "`{at}` is marked: {}", run.stderr);
    }

    #[test]
    fn a_null_root_default_values_is_refused_where_it_is_written() {
        let run = run("seq.yaml", "default-values: {}\n", "default-values: null\n");
        assert_refused_at(&run, "sequence/invalid-type", "seq.yaml:2:17");
        assert!(!run.started, "{}", run.report);
    }

    #[test]
    fn a_list_task_default_values_is_refused_where_it_is_written() {
        let run = run("seq.yaml", "default-values: { region: null }\n", "default-values: [west]\n");
        assert_refused_at(&run, "sequence/invalid-type", "seq.yaml:10:21");
        assert!(!run.started, "{}", run.report);
    }

    #[test]
    fn a_null_task_with_is_refused_at_its_property() {
        let run = run("seq.yaml", "    with: {}\n", "    with: null\n");
        assert_refused(&run, "lifecycle/invalid-type", "Invalid Lifecycle Shape: sequence[2].with");
        assert!(run.report.contains("seq.yaml"), "{}", run.report);
        assert!(!run.started, "{}", run.report);
    }

    #[test]
    fn a_null_action_with_is_refused_where_it_is_written() {
        let run = run("router.md", "target: ./leaf.md }", "target: ./leaf.md, with: null }");
        assert_refused_at(&run, "lifecycle/invalid-type", "router.md:4:39");
        assert!(!run.started, "{}", run.report);
    }

    /// A prompt document's own `default-values` is judged by the contract
    /// every document shares, on each route that admits the document:
    /// `entry.md` composed directly, and `target.md` when `handoff` names
    /// the directive (`proxy` or `prep`) that hands off to it from
    /// `initialize`, with the target's declaration.
    fn compose(own: &str, handoff: Option<(&str, &str)>) -> Run {
        let fixture = CliProcessFixture::named("prompt-declaration-shapes");
        let directive = handoff.map_or(String::new(), |(directive, _)| format!("initialize:\n  - {directive}: ./target.md\n"));
        fs::write(fixture.cwd().join("entry.md"), format!("---\nagent: goose\ndefault-values: {own}\n{directive}---\nEntry [{{{{ region }}}}].\n")).unwrap();
        if let Some((_, target)) = handoff {
            fs::write(fixture.cwd().join("target.md"), format!("---\nagent: goose\ndefault-values: {target}\n---\nTarget [{{{{ region }}}}].\n")).unwrap();
        }
        spawn(&fixture, "compose", "entry.md")
    }

    #[test]
    fn a_composed_prompts_own_fallback_reaches_it() {
        let run = compose("{ region: west, other: null }", None);
        assert_eq!(run.code, Some(0), "{}", run.report);
        assert_eq!(run.prompts.len(), 1, "{}", run.report);
        assert!(run.prompts[0].contains("Entry [west]."), "{:?}", run.prompts);
    }

    #[test]
    fn a_handoff_targets_own_fallback_reaches_it() {
        let run = compose("{}", Some(("proxy", "{ region: west }")));
        assert_eq!(run.code, Some(0), "{}", run.report);
        assert_eq!(run.prompts.len(), 1, "{}", run.report);
        assert!(run.prompts[0].contains("Target [west]."), "{:?}", run.prompts);
    }

    #[test]
    fn a_list_default_values_in_a_composed_prompt_is_refused_where_it_is_written() {
        let run = compose("[west]", None);
        assert_refused_at(&run, "parameters/invalid-type", "entry.md:3");
        assert!(run.report.contains("Wrong Type for Parameter: /default-values"), "{}", run.report);
    }

    /// A handoff target's preparation judges its declaration before the
    /// launch's schema verdict reads it.
    #[test]
    fn a_scalar_default_values_in_a_handoff_target_is_refused_where_it_is_written() {
        let run = compose("{}", Some(("proxy", "west")));
        assert_refused_at(&run, "sequence/invalid-type", "target.md:3:17");
    }

    #[test]
    fn a_null_default_values_in_a_composed_prompt_is_refused_where_it_is_written() {
        let run = compose("null", None);
        assert_refused_at(&run, "sequence/invalid-type", "entry.md:3:17");
    }

    #[test]
    fn a_reserved_default_values_entry_in_a_composed_prompt_is_refused_where_it_is_written() {
        let run = compose("{ seq: 1 }", None);
        assert_refused_at(&run, "sequence/not-allowed", "entry.md:3:19");
    }

    #[test]
    fn a_null_default_values_in_a_proxy_target_is_refused_before_it_launches() {
        let run = compose("{}", Some(("proxy", "null")));
        assert_refused_at(&run, "sequence/invalid-type", "target.md:3:17");
    }

    /// The caller's own prompt never launches after the refused `prep`. A
    /// failed `prep` is placed at the directive, as for any target failure.
    #[test]
    fn a_null_default_values_in_a_prep_target_is_refused_before_it_launches() {
        let run = compose("{}", Some(("prep", "null")));
        assert_refused(&run, "sequence/invalid-type", "`prep` of `./target.md` failed");
    }

    /// A task's prompt is judged by the sequence's pre-flight, so no task
    /// runs.
    #[test]
    fn a_scalar_default_values_in_a_task_prompt_is_refused_before_any_task() {
        let run = run("leaf.md", "topic: own\n", "topic: own\ndefault-values: west\n");
        assert_refused_at(&run, "sequence/invalid-type", "leaf.md:5:17");
        assert!(!run.started, "{}", run.report);
    }

    #[test]
    fn a_null_default_values_in_a_task_prompt_is_refused_before_any_task() {
        let run = run("leaf.md", "topic: own\n", "topic: own\ndefault-values: null\n");
        assert_refused_at(&run, "sequence/invalid-type", "leaf.md:5:17");
        assert!(!run.started, "{}", run.report);
    }

    /// The receiving document's `$schema` judges the list at the task's
    /// turn: the report names the element, the document, and the `with:`
    /// that supplied it.
    #[test]
    fn an_invalid_typed_list_element_is_refused_by_the_receiving_schema() {
        let run = run("seq.yaml", "ranks: []", "ranks: [1, x]");
        assert_refused(&run, "parameters/invalid-type", "Wrong Type for Parameter: /ranks/1");
        assert!(run.report.contains("The value comes from the task's `with.ranks`."), "{}", run.report);
        assert!(run.report.contains("typed.md"), "{}", run.report);
    }
}
