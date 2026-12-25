//! The repository's internal `prompts/`, read live: their frontmatter, their
//! lifecycle `set` payloads, the implementation plan, and the review
//! router's handoffs to stub providers. Opt-in through `prompt-tests`.

use std::path::{Path, PathBuf};

use crate::common;
use common::lifecycle_set_corpus::mapping_only_set_findings;
use common::prompt_staging::workspace_root;
use common::{CliProcessFixture, write};
#[cfg(unix)]
use common::write_executable;
use darkmatter::markdown::Markdown;

fn collect_markdown_files(dir: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", dir.display()))
    {
        let path = entry.expect("prompt directory entry").path();
        if path.is_dir() {
            collect_markdown_files(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "md") {
            files.push(path);
        }
    }
}

#[test]
fn shipped_prompts_use_mapping_only_set() {
    let (_, defects) = mapping_only_set_findings(&[workspace_root().join("prompts")]);
    assert!(
        defects.is_empty(),
        "prompts with removed or invalid lifecycle `set` syntax:\n{}",
        defects.join("\n")
    );
}

#[test]
fn shipped_prompt_corpus_parses_frontmatter() {
    let prompts = workspace_root().join("prompts");
    let mut files = Vec::new();
    collect_markdown_files(&prompts, &mut files);
    files.sort();

    assert!(!files.is_empty(), "the shipped prompt corpus must not be empty");
    let implement_plan = std::fs::read_to_string(prompts.join("_implement/implement-plan.md"))
        .expect("shipped implementation prompt");
    assert!(
        implement_plan.contains("frontmatter(log, 'message-to-agent')"),
        "the passive corpus must include the shipped handoff reader"
    );
    assert!(
        !implement_plan.contains("set: ["),
        "the shipped implementation prompt must not retain positional lifecycle set syntax"
    );
    let failures = files
        .iter()
        .filter_map(|path| {
            Markdown::try_from(path.as_path())
                .err()
                .map(|error| format!("{}: {error}", path.display()))
        })
        .collect::<Vec<_>>();
    assert!(
        failures.is_empty(),
        "shipped prompts with invalid Markdown/frontmatter:\n{}",
        failures.join("\n")
    );
}

/// Internal drafts whose lifecycle is authored in verbs that do not exist yet
/// (`prompts/fix.md` sketches `prep` and `interview`, and says so in its own
/// comment). Migrating a draft's grammar cannot make it parse, so it is
/// excluded by name rather than left to fail the corpus.
const DRAFT_LIFECYCLE_PROMPTS: &[&str] = &["prompts/fix.md"];

/// Every internal document that carries frontmatter — the root, Claudine, and
/// Darkmatter `prompts/`, the research template, and every research fleet —
/// parses under the current lifecycle grammar, so a retired spelling surfaces
/// here as its `RemovedGrammar` hint rather than at someone's next launch.
///
/// [`DRAFT_LIFECYCLE_PROMPTS`] names the drafts that are excluded on purpose.
#[test]
fn internal_lifecycle_corpus_parses_under_current_grammar() {
    use claudine::composition::lifecycle::parse_lifecycle_config;
    use common::lifecycle_set_corpus::frontmatter_value;

    let root = workspace_root();
    let mut files = Vec::new();
    collect_markdown_files(&root.join("prompts"), &mut files);
    collect_markdown_files(&root.join("claudine/prompts"), &mut files);
    collect_markdown_files(&root.join("darkmatter/prompts"), &mut files);
    files.push(root.join("claudine/docs/research/_TEMPLATE.md"));
    let research = root.join("claudine/docs/research");
    for entry in std::fs::read_dir(&research).expect("research directory") {
        let fleet = entry.expect("research entry").path().join("_fleet.md");
        if fleet.is_file() {
            files.push(fleet);
        }
    }
    files.sort();

    let mut parsed = 0;
    let mut sequences = 0;
    let mut failures = Vec::new();
    for path in &files {
        let text = std::fs::read_to_string(path)
            .unwrap_or_else(|error| panic!("failed to read {}: {error}", path.display()));
        if !text.starts_with("---") {
            continue;
        }
        let relative = path.strip_prefix(&root).unwrap_or(path).display().to_string();
        if DRAFT_LIFECYCLE_PROMPTS.contains(&relative.replace('\\', "/").as_str()) {
            continue;
        }
        match Markdown::try_from(path.as_path()) {
            Ok(markdown) => match parse_lifecycle_config(&frontmatter_value(&markdown), path) {
                Ok(lifecycle) => {
                    parsed += 1;
                    let frontmatter = frontmatter_value(&markdown);
                    // Schema-declared optional caller inputs are ordinary
                    // properties even when the passive read has no caller.
                    let declared_inputs = frontmatter.get("$schema").and_then(serde_json::Value::as_object)
                        .map(|schema| serde_json::Value::Object(schema.keys()
                            .map(|key| (key.clone(), serde_json::Value::Null)).collect()));
                    if let Err(error) = claudine::composition::lifecycle::bindings::reject_removed_sequence_reads(
                        path,
                        claudine::composition::lifecycle::bindings::AuthoredDocument {
                            frontmatter: &frontmatter,
                            body: markdown.content(),
                            body_line_offset: 0,
                        },
                        declared_inputs.as_ref(),
                        Some(&lifecycle),
                    ) {
                        failures.push(format!("{relative}: {error}"));
                    }
                    if markdown.frontmatter().as_map().contains_key("sequence") {
                        let resolution = biscuit_file::FileResolutionContext::new(path.parent().unwrap())
                            .with_repository_root(&root).with_source_path(path);
                        let source = claudine::composition::ResolvedCompositionSource {
                            original_ref: path.display().to_string(),
                            resolved_path: path.clone(),
                            original_text: text.clone(),
                            markdown,
                        };
                        match claudine::composition::resolve_sequence_plan(&source, &resolution) {
                            Ok(Some(_)) => sequences += 1,
                            Ok(None) => failures.push(format!("{relative}: sequence was not recognized")),
                            Err(error) => failures.push(format!("{relative}: {error}")),
                        }
                    }
                },
                Err(error) => failures.push(format!("{relative}: {error}")),
            },
            Err(error) => failures.push(format!("{relative}: frontmatter does not parse: {error}")),
        }
    }

    assert!(parsed > 0, "the internal lifecycle corpus must not be empty");
    assert!(sequences > 0, "the internal corpus must exercise sequence grammar");
    assert!(
        failures.is_empty(),
        "internal documents whose lifecycle does not parse:\n{}",
        failures.join("\n")
    );
}

#[cfg(unix)]
#[test]
fn shipped_implement_plan_reads_persisted_handoff_before_provider_launch() {
    let fixture = CliProcessFixture::named("shipped-implement-handoff");
    fixture.initialize_repository();
    fixture.seed_user_config();

    let (target, plan, _) = stage_implement_plan_case(&fixture, 2, 2);
    let log = plan.with_file_name("implementation-log.md");
    let original_log = "---\nmessage-to-agent: PRIOR-HANDOFF\n---\n# Implementation Log\n";
    write(&log, original_log);

    let capture = fixture.cwd().join("delivered-prompt.txt");
    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
{
  printf '%s\n' "$@"
  cat
} > "$CLAUDINE_PROMPT_CAPTURE"
exit 0
"#,
    );
    let original_prompt = std::fs::read_to_string(&target).unwrap();
    assert!(
        original_prompt.contains("frontmatter(log, 'message-to-agent')"),
        "the regression must execute the shipped persisted handoff reader"
    );

    let output = fixture
        .command()
        .env("CLAUDINE_PROMPT_CAPTURE", &capture)
        .arg("compose")
        .arg(&target)
        .arg(format!("plan={}", plan.display()))
        .arg("phase=2")
        .args(["--goose", "-y"])
        .output()
        .unwrap();
    let rendered = common::strip_ansi(&format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    ));

    assert!(output.status.success(), "the handoff must succeed:\n{rendered}");
    let delivered = std::fs::read_to_string(&capture)
        .unwrap_or_else(|_| panic!("the provider must launch after initialize:\n{rendered}"));
    assert!(delivered.contains("# Implement Phase 2 of 2"), "{delivered}");
    assert!(delivered.contains("PRIOR-HANDOFF"), "{delivered}");
    for rejected in [
        "object value not allowed here",
        "set: {property: value}",
        "unknown root `message-to-agent`",
    ] {
        assert!(
            !rendered.contains(rejected),
            "the shipped handoff failed before provider launch ({rejected}):\n{rendered}"
        );
    }
    assert_eq!(std::fs::read_to_string(&target).unwrap(), original_prompt);
    assert_eq!(std::fs::read_to_string(&log).unwrap(), original_log);
    assert!(!fixture.audio_spool().exists(), "no audio may be published");
}

/// The plan fixture preserves the shipped prompt without the audio and
/// commit actions that would require an interactive terminal.
#[cfg(unix)]
fn stage_implement_plan_case(fixture: &CliProcessFixture, phase: u32, total_phases: u32) -> (PathBuf, PathBuf, PathBuf) {
    let prompts = fixture.cwd().join("prompts");
    common::prompt_staging::stage_shipped_prompts(
        &workspace_root(),
        &prompts,
        &["prompts/_implement/implement-plan.md"],
    );
    let target = prompts.join("_implement/implement-plan.md");
    write(&target, include_str!("../fixtures/shipped_implement_route/_implement/implement-plan.md"));

    let case = fixture.cwd().join("fixes/case");
    std::fs::create_dir_all(&case).unwrap();
    let spec = case.join("spec.md");
    let plan = case.join("plan.md");
    write(&spec, "---\nimplemented: false\n---\n# Spec\n");
    write(&plan, &format!("---\ntotal-phases: {total_phases}\nphase: {phase}\n---\n# Plan\n"));
    (target, plan, spec)
}

#[cfg(unix)]
fn run_implement_plan(fixture: &CliProcessFixture, target: &Path, plan: &Path, phase: u32) -> (std::process::Output, String) {
    let output = fixture
        .command()
        .arg("compose")
        .arg(target)
        .arg(format!("plan={}", plan.display()))
        .arg(format!("phase={phase}"))
        .args(["--goose", "-y"])
        .output()
        .unwrap();
    let rendered = common::strip_ansi(&format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    ));
    (output, rendered)
}

/// Every prompt that ends by writing completion frontmatter transcludes the
/// rule that a non-interactive agent must not end its turn while background
/// work is pending: ending the turn exits the session, which is how final
/// phases lost their `implemented` flags.
#[test]
fn shipped_implement_prompts_transclude_finish_before_exit() {
    let prompts = workspace_root().join("prompts");
    let snippet = std::fs::read_to_string(prompts.join("_finish-before-exit.md")).expect("shipped snippet");
    assert!(snippet.contains("never end your turn with work pending"), "{snippet}");
    for prompt in [
        "implement-plan.md",
        "implement-review-findings-plan.md",
        "implement-suggestions.md",
    ] {
        let body = std::fs::read_to_string(prompts.join("_implement").join(prompt)).unwrap();
        assert!(
            body.contains("::file \"../_finish-before-exit.md\""),
            "{prompt} must transclude the finish-before-exit rule"
        );
    }
}

/// Only the final phase asks the agent to set `implemented: true` on the plan,
/// log and spec.
#[cfg(unix)]
#[test]
fn shipped_implement_plan_final_phase_delivers_completion_flags() {
    let fixture = CliProcessFixture::named("shipped-implement-final-phase");
    fixture.initialize_repository();
    fixture.seed_user_config();
    let (target, plan, _) = stage_implement_plan_case(&fixture, 1, 2);
    write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
phase=1
if [ -f "$HOME/phase-1" ]; then phase=2; fi
printf '%s\n' "$@" > "$HOME/phase-$phase"
"#,
    );
    let (output, rendered) = run_implement_plan(&fixture, &target, &plan, 1);
    assert!(output.status.success(), "{rendered}");
    for (phase, is_final) in [(1, false), (2, true)] {
        let delivered = std::fs::read_to_string(fixture.home().join(format!("phase-{phase}")))
            .unwrap_or_else(|_| panic!("the provider must launch for phase {phase}:\n{rendered}"));
        assert!(delivered.contains(&format!("# Implement Phase {phase} of 2")), "{delivered}");
        assert_eq!(
            delivered.contains("### Final Phase: Mark the Implementation Complete"),
            is_final,
            "phase {phase}:\n{delivered}"
        );
        if is_final {
            assert!(
                delivered.lines().any(|line| line.contains("on the spec (") && line.contains("spec.md)")),
                "the spec must be named:\n{delivered}"
            );
            assert!(delivered.contains("`completed-phase`: `2`"), "{delivered}");
            assert_eq!(delivered.matches("`implemented`: `true`").count(), 2, "plan/log and spec:\n{delivered}");
        } else {
            assert!(!delivered.contains("`implemented`: `true`"), "a non-final phase must not mark completion:\n{delivered}");
        }
    }
}

/// A final phase whose agent exits cleanly without writing the completion
/// flags is surfaced by the success stack; one that wrote them is not.
#[cfg(unix)]
#[test]
fn shipped_implement_plan_warns_when_final_phase_exits_without_flags() {
    const WARNING: &str = "finished without setting `implemented: true`";
    for writes_flags in [false, true] {
        let fixture = CliProcessFixture::named(&format!("shipped-implement-missing-flags-{writes_flags}"));
        fixture.initialize_repository();
        fixture.seed_user_config();
        let (target, plan, spec) = stage_implement_plan_case(&fixture, 2, 2);
        let script = if writes_flags {
            format!(
                "#!/bin/sh\ncat > /dev/null\nprintf -- '---\\ntotal-phases: 2\\nphase: 2\\nimplemented: true\\n---\\n# Plan\\n' > '{}'\nprintf -- '---\\nimplemented: true\\n---\\n# Spec\\n' > '{}'\nexit 0\n",
                plan.display(),
                spec.display()
            )
        } else {
            "#!/bin/sh\ncat > /dev/null\nexit 0\n".to_string()
        };
        write_executable(&fixture.bin_dir().join("goose"), &script);

        let (_, rendered) = run_implement_plan(&fixture, &target, &plan, 2);

        assert!(rendered.contains("phase **2**") || rendered.contains("phase 2"), "the phase must run:\n{rendered}");
        assert_eq!(
            rendered.contains(WARNING),
            !writes_flags,
            "writes_flags={writes_flags}:\n{rendered}"
        );
    }
}

/// One provider launch a [`record_codex_launches`] stub captured.
#[cfg(unix)]
#[derive(Debug)]
struct CodexLaunch {
    argv: Vec<String>,
    /// The `YOLO` value Claudine exports to the provider it launches.
    yolo: String,
    /// The prompt delivered on stdin; empty for an `app-server` launch.
    prompt: String,
}

/// Install a `codex` stub that records each launch's argv, the `YOLO` value
/// Claudine exports, and the prompt, then exits. A managed `app-server` launch
/// (which Claudine selects for a bypass run) exits at once instead of serving
/// the protocol, so Claudine falls back to `codex exec` without waiting out
/// the app-server handshake.
#[cfg(unix)]
fn record_codex_launches(fixture: &CliProcessFixture) -> PathBuf {
    let dir = fixture.home().join("codex-launches");
    std::fs::create_dir_all(&dir).unwrap();
    write_executable(
        &fixture.bin_dir().join("codex"),
        &format!(
            "#!/bin/sh\n\
             dir={dir}\n\
             n=0\n\
             while ! mkdir \"$dir/claim-$n\" 2>/dev/null; do n=$((n + 1)); done\n\
             for arg in \"$@\"; do printf '%s\\037' \"$arg\"; done > \"$dir/argv-$n\"\n\
             printf '%s' \"$YOLO\" > \"$dir/yolo-$n\"\n\
             if [ \"$1\" = app-server ]; then exit 1; fi\n\
             cat > \"$dir/prompt-$n\"\n\
             exit 0\n",
            dir = common::sh_quote(&dir.display().to_string())
        ),
    );
    dir
}

#[cfg(unix)]
fn codex_launches(dir: &Path) -> Vec<CodexLaunch> {
    (0..)
        .map_while(|n| {
            let argv = std::fs::read_to_string(dir.join(format!("argv-{n}"))).ok()?;
            Some(CodexLaunch {
                argv: argv.split('\u{1f}').filter(|arg| !arg.is_empty()).map(str::to_owned).collect(),
                yolo: std::fs::read_to_string(dir.join(format!("yolo-{n}"))).unwrap_or_default(),
                prompt: std::fs::read_to_string(dir.join(format!("prompt-{n}"))).unwrap_or_default(),
            })
        })
        .collect()
}

/// Rule 14 of `2026-12-06-one-state-passing-rule`: the shipped review router
/// (`agent: codex`, `model: gpt-6.2-sol`, `yolo: true`) hands its Codex
/// identity to the unpinned `review-implementation.md` (plan route) and
/// `suggestion-review.md` (review route), and its isolated `yolo` does not
/// cross the proxy, since neither route passes `with.yolo`. The pinned
/// `feature-review.md` keeps its own model and authored bypass.
///
/// The live corpus is copied into a fixture that is not a Git repository, so
/// a Codex run without the bypass stays on `codex exec` (Codex's own trust
/// check) and its argv carries the model. The stub provider runs no agent and
/// writes nothing, and no `-y` is passed: an invocation `yolo` would mask the
/// property under test.
#[cfg(unix)]
#[test]
fn shipped_review_router_inputs() {
    const BYPASS: &str = "--dangerously-bypass-approvals-and-sandbox";
    let router_source = std::fs::read_to_string(workspace_root().join("prompts/review.md")).unwrap();
    for premise in ["\nagent: codex\n", "\nmodel: gpt-6.2-sol\n", "\nyolo: true\n"] {
        assert!(router_source.contains(premise), "the router must still author `{}`", premise.trim());
    }

    struct Route {
        name: &'static str,
        files: &'static [(&'static str, &'static str)],
        input: &'static str,
        heading: &'static str,
        model: &'static str,
        bypass: bool,
    }
    let routes = [
        Route {
            name: "plan",
            files: &[
                ("fixes/plan-case/plan.md", "---\nphase: 1\n---\n# Plan\n"),
                ("fixes/plan-case/review.md", "---\nready: false\n---\n# Review\n"),
            ],
            input: "plan=fixes/plan-case/plan.md",
            heading: "# Review the Implementation of Review Findings",
            model: "gpt-6.2-sol",
            bypass: false,
        },
        Route {
            name: "review",
            files: &[("fixes/review-case/review-1.md", "---\nready: false\n---\n# Review 1\n")],
            input: "review=fixes/review-case/review-1.md",
            heading: "# Review of the Implementation of Suggestions",
            model: "gpt-6.2-sol",
            bypass: false,
        },
        Route {
            name: "pinned-spec",
            files: &[("fixes/spec-case/spec.md", "---\nimplemented: true\n---\n# Spec\n")],
            input: "spec=fixes/spec-case/spec.md",
            heading: "# Review of Spec Case",
            model: "gpt-6.1-sol",
            bypass: true,
        },
    ];

    // Each spawn composes the full review prompt; the routes are independent
    // fixtures, so they run side by side to keep the test under 5 s.
    std::thread::scope(|scope| {
        for route in &routes {
            scope.spawn(move || {
                let fixture = CliProcessFixture::named(&format!("shipped-review-router-{}", route.name));
                let source_prompts = workspace_root().join("prompts");
                let mut shipped = Vec::new();
                collect_markdown_files(&source_prompts, &mut shipped);
                for source in shipped {
                    let destination = fixture.cwd().join("prompts").join(source.strip_prefix(&source_prompts).unwrap());
                    std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
                    std::fs::copy(&source, &destination).unwrap();
                }
                for (relative, content) in route.files {
                    write(&fixture.cwd().join(relative), content);
                }
                let records = record_codex_launches(&fixture);

                let output = fixture
                    .command()
                    .args(["compose", "prompts/review.md", route.input])
                    .output()
                    .unwrap();
                let rendered = common::strip_ansi(&format!(
                    "{}{}",
                    String::from_utf8_lossy(&output.stdout),
                    String::from_utf8_lossy(&output.stderr),
                ));

                let launches = codex_launches(&records);
                // A bypass run first tries the managed app-server, which the stub
                // refuses, and Claudine then falls back to `codex exec`.
                let launch = launches
                    .iter()
                    .find(|launch| launch.argv.first().is_some_and(|arg| arg == "exec"))
                    .unwrap_or_else(|| panic!("{} route: `codex exec` must launch: {launches:?}\n{rendered}", route.name));
                let argv = &launch.argv;
                assert!(
                    launch.prompt.contains(route.heading),
                    "{} route must deliver its target prompt:\n{}",
                    route.name,
                    launch.prompt
                );
                assert!(
                    argv.windows(2).any(|pair| matches!(pair[0].as_str(), "-m" | "--model") && pair[1] == route.model),
                    "{} route must launch {}: {argv:?}\n{rendered}",
                    route.name,
                    route.model
                );
                let expected_yolo = if route.bypass { "true" } else { "false" };
                assert_eq!(launch.yolo, expected_yolo, "{} route: {argv:?}\n{rendered}", route.name);
                assert_eq!(
                    argv.iter().any(|arg| arg == BYPASS || arg == "--yolo"),
                    route.bypass,
                    "{} route: {argv:?}\n{rendered}",
                    route.name
                );
                if !route.bypass {
                    assert_eq!(launches.len(), 1, "{} route: no app-server attempt without a bypass: {launches:?}", route.name);
                }
            });
        }
    });
}
