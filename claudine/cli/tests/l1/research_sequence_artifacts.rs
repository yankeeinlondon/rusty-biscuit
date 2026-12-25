//! Shipped research and documentation sequences retain lexical row bindings.

use crate::common::{CliProcessFixture, strip_ansi};

#[test]
fn shipped_research_sequence_corpus_uses_lexical_row_bindings() {
    let artifacts = [
        ("claudine/docs/research/providers/acp/_fleet.md", include_str!("../../../../claudine/docs/research/providers/acp/_fleet.md")),
        ("claudine/docs/research/providers/agent-cli/_fleet.md", include_str!("../../../../claudine/docs/research/providers/agent-cli/_fleet.md")),
        ("claudine/docs/research/providers/agent-errors/_fleet.md", include_str!("../../../../claudine/docs/research/providers/agent-errors/_fleet.md")),
        ("claudine/docs/research/providers/agent-logging/_fleet.md", include_str!("../../../../claudine/docs/research/providers/agent-logging/_fleet.md")),
        ("claudine/docs/research/providers/agent-models/_fleet.md", include_str!("../../../../claudine/docs/research/providers/agent-models/_fleet.md")),
        ("claudine/docs/research/providers/agent-permissions/_fleet.md", include_str!("../../../../claudine/docs/research/providers/agent-permissions/_fleet.md")),
        ("claudine/docs/research/hooks/_fleet.md", include_str!("../../../../claudine/docs/research/hooks/_fleet.md")),
        ("claudine/docs/research/local-ai/local_runners/_fleet.md", include_str!("../../../../claudine/docs/research/local-ai/local_runners/_fleet.md")),
        ("claudine/docs/research/providers/mcp/_fleet.md", include_str!("../../../../claudine/docs/research/providers/mcp/_fleet.md")),
        ("claudine/docs/research/providers/memory/_fleet.md", include_str!("../../../../claudine/docs/research/providers/memory/_fleet.md")),
        ("claudine/docs/research/providers/model-config/_fleet.md", include_str!("../../../../claudine/docs/research/providers/model-config/_fleet.md")),
        ("claudine/docs/research/providers/non-interactive-sessions/_fleet.md", include_str!("../../../../claudine/docs/research/providers/non-interactive-sessions/_fleet.md")),
        ("claudine/docs/research/providers/plugins/_fleet.md", include_str!("../../../../claudine/docs/research/providers/plugins/_fleet.md")),
        ("claudine/docs/research/providers/reasoning-level/_fleet.md", include_str!("../../../../claudine/docs/research/providers/reasoning-level/_fleet.md")),
        ("claudine/docs/research/providers/resume/_fleet.md", include_str!("../../../../claudine/docs/research/providers/resume/_fleet.md")),
        ("claudine/docs/research/providers/signals/_fleet.md", include_str!("../../../../claudine/docs/research/providers/signals/_fleet.md")),
        ("claudine/docs/research/providers/skills/_fleet.md", include_str!("../../../../claudine/docs/research/providers/skills/_fleet.md")),
        ("claudine/docs/research/providers/slash-commands/_fleet.md", include_str!("../../../../claudine/docs/research/providers/slash-commands/_fleet.md")),
        ("claudine/docs/research/providers/steering/_fleet.md", include_str!("../../../../claudine/docs/research/providers/steering/_fleet.md")),
        ("claudine/docs/research/providers/subagents/_fleet.md", include_str!("../../../../claudine/docs/research/providers/subagents/_fleet.md")),
        ("claudine/docs/research/providers/system-prompt/_fleet.md", include_str!("../../../../claudine/docs/research/providers/system-prompt/_fleet.md")),
        ("claudine/docs/research/providers/usage/_fleet.md", include_str!("../../../../claudine/docs/research/providers/usage/_fleet.md")),
        ("claudine/docs/research/providers/acp/_research.md", include_str!("../../../../claudine/docs/research/providers/acp/_research.md")),
        ("claudine/docs/research/providers/agent-cli/_research.md", include_str!("../../../../claudine/docs/research/providers/agent-cli/_research.md")),
        ("claudine/docs/research/providers/agent-errors/_research.md", include_str!("../../../../claudine/docs/research/providers/agent-errors/_research.md")),
        ("claudine/docs/research/providers/agent-logging/_research.md", include_str!("../../../../claudine/docs/research/providers/agent-logging/_research.md")),
        ("claudine/docs/research/providers/agent-models/_research.md", include_str!("../../../../claudine/docs/research/providers/agent-models/_research.md")),
        ("claudine/docs/research/providers/agent-permissions/_research.md", include_str!("../../../../claudine/docs/research/providers/agent-permissions/_research.md")),
        ("claudine/docs/research/hooks/_research.md", include_str!("../../../../claudine/docs/research/hooks/_research.md")),
        ("claudine/docs/research/local-ai/local_runners/_research.md", include_str!("../../../../claudine/docs/research/local-ai/local_runners/_research.md")),
        ("claudine/docs/research/providers/mcp/_research.md", include_str!("../../../../claudine/docs/research/providers/mcp/_research.md")),
        ("claudine/docs/research/providers/memory/_research.md", include_str!("../../../../claudine/docs/research/providers/memory/_research.md")),
        ("claudine/docs/research/providers/model-config/_research.md", include_str!("../../../../claudine/docs/research/providers/model-config/_research.md")),
        ("claudine/docs/research/providers/non-interactive-sessions/_research.md", include_str!("../../../../claudine/docs/research/providers/non-interactive-sessions/_research.md")),
        ("claudine/docs/research/providers/plugins/_research.md", include_str!("../../../../claudine/docs/research/providers/plugins/_research.md")),
        ("claudine/docs/research/providers/reasoning-level/_research.md", include_str!("../../../../claudine/docs/research/providers/reasoning-level/_research.md")),
        ("claudine/docs/research/providers/resume/_research.md", include_str!("../../../../claudine/docs/research/providers/resume/_research.md")),
        ("claudine/docs/research/providers/signals/_research.md", include_str!("../../../../claudine/docs/research/providers/signals/_research.md")),
        ("claudine/docs/research/providers/skills/_research.md", include_str!("../../../../claudine/docs/research/providers/skills/_research.md")),
        ("claudine/docs/research/providers/slash-commands/_research.md", include_str!("../../../../claudine/docs/research/providers/slash-commands/_research.md")),
        ("claudine/docs/research/providers/steering/_research.md", include_str!("../../../../claudine/docs/research/providers/steering/_research.md")),
        ("claudine/docs/research/providers/subagents/_research.md", include_str!("../../../../claudine/docs/research/providers/subagents/_research.md")),
        ("claudine/docs/research/providers/system-prompt/_research.md", include_str!("../../../../claudine/docs/research/providers/system-prompt/_research.md")),
        ("claudine/docs/research/providers/usage/_research.md", include_str!("../../../../claudine/docs/research/providers/usage/_research.md")),
        ("claudine/docs/research/summary/acp.md", include_str!("../../../../claudine/docs/research/summary/acp.md")),
        ("claudine/docs/research/summary/agent-cli.md", include_str!("../../../../claudine/docs/research/summary/agent-cli.md")),
        ("claudine/docs/research/summary/agent-logging.md", include_str!("../../../../claudine/docs/research/summary/agent-logging.md")),
        ("claudine/docs/research/summary/agent-models.md", include_str!("../../../../claudine/docs/research/summary/agent-models.md")),
        ("claudine/docs/research/summary/agent-permissions.md", include_str!("../../../../claudine/docs/research/summary/agent-permissions.md")),
        ("claudine/docs/research/summary/agent-plugins.md", include_str!("../../../../claudine/docs/research/summary/agent-plugins.md")),
        ("claudine/docs/research/summary/agent-skills.md", include_str!("../../../../claudine/docs/research/summary/agent-skills.md")),
        ("claudine/docs/research/summary/hooks.md", include_str!("../../../../claudine/docs/research/summary/hooks.md")),
        ("claudine/docs/research/summary/local-runners.md", include_str!("../../../../claudine/docs/research/summary/local-runners.md")),
        ("claudine/docs/research/summary/mcp.md", include_str!("../../../../claudine/docs/research/summary/mcp.md")),
        ("claudine/docs/research/summary/model-config.md", include_str!("../../../../claudine/docs/research/summary/model-config.md")),
        ("claudine/docs/research/summary/non-interactive-sessions.md", include_str!("../../../../claudine/docs/research/summary/non-interactive-sessions.md")),
        ("claudine/docs/research/summary/plugins.md", include_str!("../../../../claudine/docs/research/summary/plugins.md")),
        ("claudine/docs/research/summary/session-resumption.md", include_str!("../../../../claudine/docs/research/summary/session-resumption.md")),
        ("claudine/docs/research/summary/slash-commands.md", include_str!("../../../../claudine/docs/research/summary/slash-commands.md")),
        ("claudine/docs/research/summary/steering.md", include_str!("../../../../claudine/docs/research/summary/steering.md")),
        ("claudine/docs/research/summary/subagents.md", include_str!("../../../../claudine/docs/research/summary/subagents.md")),
        ("claudine/docs/research/summary/system-prompt.md", include_str!("../../../../claudine/docs/research/summary/system-prompt.md")),
        ("claudine/docs/research/_TEMPLATE.md", include_str!("../../../../claudine/docs/research/_TEMPLATE.md")),
        ("claudine/docs/research/model-serving-api-standards/_research.md", include_str!("../../../../claudine/docs/research/model-serving-api-standards/_research.md")),
        ("schematic/docs/research/project-mgmt/canonical.md", include_str!("../../../../schematic/docs/research/project-mgmt/canonical.md")),
        ("biscuit-tui/docs/components/_build.md", include_str!("../../../../biscuit-tui/docs/components/_build.md")),
        ("biscuit-tui/docs/style-guide/_style-guide.md", include_str!("../../../../biscuit-tui/docs/style-guide/_style-guide.md")),
        ("reaper/docs/research/schemas.md", include_str!("../../../../reaper/docs/research/schemas.md")),
        ("darkmatter/docs/research/parsing/overview.md", include_str!("../../../../darkmatter/docs/research/parsing/overview.md")),
        ("darkmatter/docs/inline/preflight-checks.md", include_str!("../../../../darkmatter/docs/inline/preflight-checks.md")),
    ];
    let listed: std::collections::BTreeSet<_> = artifacts.iter().map(|(path, _)| *path).collect();
    let research = biscuit_test_harness::manifest_dir!().join("../../claudine/docs/research");
    // A topic is a folder of the research tree or of one of its subject
    // areas (`providers/`, `local-ai/`).
    let folders = |dir: &std::path::Path| -> Vec<std::path::PathBuf> {
        std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path()).filter(|path| path.is_dir()).collect()
    };
    let mut seen = 0;
    for area in folders(&research) {
        for path in std::iter::once(area.clone()).chain(folders(&area)) {
            let name = path.strip_prefix(&research).unwrap().to_string_lossy().replace('\\', "/");
            for file in ["_fleet.md", "_research.md"] {
                if path.join(file).is_file() {
                    seen += 1;
                    let relative = format!("claudine/docs/research/{name}/{file}");
                    assert!(listed.contains(relative.as_str()), "uncovered research artifact: {relative}");
                }
            }
        }
    }
    assert!(seen > 0, "the walk found no research artifact under {}", research.display());
    for entry in std::fs::read_dir(research.join("summary")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|extension| extension == "md") {
            let relative = format!("claudine/docs/research/summary/{}", path.file_name().unwrap().to_string_lossy());
            assert!(listed.contains(relative.as_str()), "uncovered summary artifact: {relative}");
        }
    }
    for (path, text) in artifacts {
        let markdown = darkmatter::markdown::Markdown::try_from_content(text.to_owned())
            .unwrap_or_else(|error| panic!("{path}: {error}"));
        let frontmatter = serde_json::Value::Object(markdown.frontmatter().as_map().iter()
            .map(|(key, value)| (key.clone(), value.clone())).collect());
        let lifecycle = claudine::composition::lifecycle::parse_lifecycle_config(
            &frontmatter, std::path::Path::new(path),
        ).unwrap_or_else(|error| panic!("{path}: {error}"));
        let body = format!("{}\n{}", markdown.content(), frontmatter.get("prompt").and_then(serde_json::Value::as_str).unwrap_or(""));
        claudine::composition::lifecycle::bindings::reject_removed_sequence_reads(
            std::path::Path::new(path),
            claudine::composition::lifecycle::bindings::AuthoredDocument {
                frontmatter: &frontmatter, body: &body, body_line_offset: 0,
            }, None, Some(&lifecycle),
        ).unwrap_or_else(|error| panic!("{path}: {error}"));
    }
}

/// A real run of the shipped component sequence, on a Goose stub that
/// records the prompt it receives, renders the row's `seq.name`.
#[test]
fn shipped_component_sequence_renders_rows_through_the_normal_cli() {
    let fixture = CliProcessFixture::named("shipped-component-sequence");
    crate::common::provenance::install_goose(&fixture);
    let document = include_str!("../../../../biscuit-tui/docs/components/_build.md");
    let source = fixture.cwd().join("components.md");
    std::fs::write(&source, document.replace("@biscuit-tui/components.yaml", "components.yaml")).unwrap();
    std::fs::write(fixture.cwd().join("components.yaml"), "- name: contract-component\n").unwrap();
    let output = fixture.command()
        .args(["sequence", "--goose", "--yolo", "--silent"])
        .arg(&source).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{stderr}");
    let prompt = std::fs::read_to_string(fixture.home().join("provider-prompt")).unwrap_or_default();
    assert!(prompt.contains("documenting the \"contract-component\" component"), "{prompt}\n{stderr}");
    assert!(prompt.contains("biscuit-tui/docs/components/contract-component"), "{prompt}");
    assert!(!prompt.contains("seq.name"), "{prompt}");
    assert!(!fixture.audio_spool().exists());
}

#[test]
fn research_task_rosters_preserve_canonical_rows_and_templates() {
    let rosters = [
        (include_str!("../../../../claudine/docs/providers.yaml"), include_str!("../../../../claudine/docs/research/_provider-tasks.yaml")),
        (include_str!("../../../../claudine/docs/local-runners.yaml"), include_str!("../../../../claudine/docs/research/_local-runner-tasks.yaml")),
    ];
    for (canonical, projection) in rosters {
        let canonical: serde_json::Value = yaml_value(canonical);
        let mut projection: serde_json::Value = yaml_value(projection);
        let prompt = projection["template"].as_object_mut().unwrap().remove("prompt").unwrap();
        assert_eq!(prompt, "{{ research_prompt }}");
        assert_eq!(canonical, projection, "research roster changed canonical row fields, order, or defaults");
    }
}

/// Each shipped fleet gets a full preflight graph test and bounded,
/// hermetic CLI previews of its rows. Each case names
/// its repository files as literals inside its own `#[test]` body, so an edit
/// to one fleet schedules only its case in CI.
mod shipped_fleet_graphs_resolve_per_row_prompt_lifecycles {
    use super::*;

    const LOCAL_FLEET: &str = "claudine/docs/research/local-ai/local_runners/_fleet.md";

    const PREVIEW_BATCH_SIZE: usize = 3;
    const PROVIDER_BATCHES: [usize; 4] = [0, 1, 2, 3];
    const LOCAL_BATCHES: [usize; 2] = [0, 1];

    macro_rules! fleet_graph_tests {
        ($(#[test] fn $name:ident() { $fleet:literal, $research:literal, $roster:literal, $style:literal $(,)? })*) => {
            $(#[test]
            fn $name() {
                let (fixture, source) = stage_shipped_fleet($fleet, $research, $roster, $style);
                assert_fleet_graph(&fixture, &source);
            })*

            mod previews {
                use super::*;

                $(#[rstest::rstest]
                #[case::first(PROVIDER_BATCHES[0])]
                #[case::second(PROVIDER_BATCHES[1])]
                #[case::third(PROVIDER_BATCHES[2])]
                #[case::fourth(PROVIDER_BATCHES[3])]
                fn $name(#[case] batch: usize) {
                    let (fixture, source) = stage_shipped_fleet($fleet, $research, $roster, $style);
                    let expected = stage_roster_batch(&fixture, $roster, batch);
                    assert_fleet_preview(&fixture, &source, &expected);
                })*
            }

            /// The fleet of every graph case, checked against the shipped set.
            const CASES: &[&str] = &[$($fleet,)* LOCAL_FLEET];
        };
    }

    fn stage_shipped_fleet(
        fleet: &str,
        research: &str,
        roster: &str,
        style: &str,
    ) -> (CliProcessFixture, std::path::PathBuf) {
        let root = biscuit_test_harness::manifest_dir!().join("../..");
        let coordinator = std::fs::read_to_string(root.join(fleet)).unwrap();
        stage_fleet(fleet, &coordinator, Some(research), roster, style)
    }

    fn stage_fleet(
        fleet: &str,
        coordinator: &str,
        research: Option<&str>,
        roster: &str,
        style: &str,
    ) -> (CliProcessFixture, std::path::PathBuf) {
        let root = biscuit_test_harness::manifest_dir!().join("../..");
        let fixture = CliProcessFixture::named("research-corpus-context");
        fixture.initialize_repository();
        let source = fixture.cwd().join(fleet);
        crate::common::write(&source, coordinator);
        for name in research.into_iter().chain([roster]) {
            let destination = fixture.cwd().join(name);
            std::fs::create_dir_all(destination.parent().unwrap()).unwrap();
            std::fs::copy(root.join(name), destination).unwrap();
        }
        // The internal output-style prompt is frozen for repository tests.
        let output_style = std::fs::read_to_string(biscuit_test_harness::manifest_dir!().join(style)).unwrap();
        crate::common::write(&fixture.cwd().join("prompts/make-it-markdown.md"), &output_style);
        (fixture, source)
    }

    fn assert_fleet_graph(fixture: &CliProcessFixture, path: &std::path::Path) {
        let context = darkmatter::markdown::compose::ComposeContext::capture_for_dir(fixture.cwd());
        let resolution = biscuit_file::FileResolutionContext::new(fixture.cwd());
        let markdown = darkmatter::markdown::Markdown::try_from(path).unwrap();
        // Preflight does not run the initialize hook that selects the row prompt.
        let initialize = markdown.frontmatter().as_map().get("initialize").cloned();
        let writes = initialize.as_ref().and_then(|stack| stack.as_array()).and_then(|stack| match stack.as_slice() {
            [only] => only.get("set").filter(|writes| writes.as_object().is_some_and(|map| map.len() == 1 && map.contains_key("research_prompt"))).cloned(),
            _ => None,
        });
        let writes = writes.unwrap_or_else(|| panic!("{}: `initialize` must be one `set` of `research_prompt`: {initialize:?}", path.display()));
        let layers = claudine::composition::CallerInputLayers::from_caller_overrides(Some(writes), resolution.clone());
        let source = claudine::composition::ResolvedCompositionSource {
            original_ref: path.display().to_string(), resolved_path: path.to_path_buf(),
            original_text: markdown.as_string(), markdown,
        };
        let plan = claudine::composition::resolve_sequence_plan_with(
            &source, claudine::composition::SequenceSourceOptions::new(&resolution).with_caller_layers(&layers),
        ).unwrap().unwrap();
        let graph = claudine::composition::sequence::preflight::build_preflight_graph_with_context(
            &plan, &source, context, &resolution,
        ).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        assert_eq!(graph.prompt_documents.len(), 1, "{}", path.display());
        assert!(graph.prompt_documents[0].path.ends_with("_research.md"));
        assert_eq!(graph.steps.len(), plan.steps.len());
        assert!(graph.steps.iter().all(|step| step.task.is_some()), "every roster row must be executable");
        assert!(!graph.prompt_references.is_empty());
    }

    fn assert_fleet_preview(fixture: &CliProcessFixture, source: &std::path::Path, expected_rows: &[String]) {
        let markdown = darkmatter::markdown::Markdown::try_from(source).unwrap();
        let fm = markdown.frontmatter().as_map();
        let research = fm.get("initialize").and_then(|stack| stack[0]["set"]["research_prompt"].as_str());
        let topic = source.parent().unwrap().file_name().unwrap().to_str().unwrap();
        let rotation = matches!(topic, "agent-cli" | "reasoning-level");
        let expected = match topic {
            "agent-cli" | "reasoning-level" => ("opencode", "zai-coding-plan/glm-5.3"),
            "providers" => ("codex", "gpt-6.1-sol"),
            "agent-logging" => ("opencode", "zai-coding-plan/glm-5.2"),
            "non-interactive-sessions" | "steering" => ("codex", "gpt-5.6-sol"),
            _ => ("opencode", "kimi-for-coding/k2p7"),
        };
        let (provider, model) = expected;
        if !rotation && research.is_some() {
            assert!(!fm.contains_key("agent") && !fm.contains_key("model"), "{}", source.display());
            assert_eq!(fm["default-values"], serde_json::json!({ "agent": provider, "model": model }));
        }

        fixture.seed_user_config();
        #[cfg(feature = "test-fixtures")]
        fixture.install_fake_provider(provider);
        #[cfg(not(feature = "test-fixtures"))]
        crate::common::write_dry_run_provider_stub(fixture.bin_dir(), provider);
        let marker = fixture.cwd().join("provider-launched");
        let mut command = fixture.command();
        command.env("PROVIDER_MARKER", &marker)
            .args(["sequence", "--dry-run", "--json", "--silent", "--yolo"])
            .arg(source);
        if rotation {
            // The rotation recipe pins one researcher per invocation.
            // Discovery precedes the row binding used to compute `assigned`.
            command.args(["--opencode", "--model", model, "assigned=opencode"]);
        }
        if let Some(research) = research {
            command.arg(format!("research_prompt={research}"));
        }
        let output = command.output().unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(output.status.code(), Some(0), "{}\n{stdout}\n{}", source.display(),
            String::from_utf8_lossy(&output.stderr));

        let report: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
        let models = report["models"].as_array().unwrap();
        assert_eq!(models.len(), expected_rows.len(), "{report:#}");
        let (provider, selection) = expected;
        for (model, name) in models.iter().zip(expected_rows) {
            assert_eq!(model["task"], name.as_str(), "{model:#}");
            let provider = if provider == "opencode" { "open_code" } else { provider };
            assert_eq!(model["provider"], provider, "{model:#}");
            assert_eq!(model["model"], selection, "{model:#}");
        }
        assert!(!marker.exists(), "dry run launched a provider");
        assert!(!fixture.audio_spool().exists(), "dry run published audio");
    }

    #[rstest::rstest]
    #[case::first(PROVIDER_BATCHES[0])]
    #[case::second(PROVIDER_BATCHES[1])]
    #[case::third(PROVIDER_BATCHES[2])]
    #[case::fourth(PROVIDER_BATCHES[3])]
    fn coordinator_example_previews_the_model_config_roster(#[case] batch: usize) {
        let template = include_str!("../../../../claudine/docs/research/_TEMPLATE.md");
        let coordinator = template.split_once("```yaml\n").unwrap().1.split_once("```").unwrap().0
            .replace("<topic>", "providers/model-config");
        let roster = "claudine/docs/research/_provider-tasks.yaml";
        let (fixture, source) = stage_fleet(
            "claudine/docs/research/providers/model-config/example.md",
            &coordinator,
            Some("claudine/docs/research/providers/model-config/_research.md"),
            roster,
            "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
        );
        let expected = stage_roster_batch(&fixture, roster, batch);
        assert_fleet_preview(&fixture, &source, &expected);
    }

    #[test]
    fn local_runners() {
        let coordinator = include_str!("../../../../claudine/docs/research/local-ai/local_runners/_fleet.md");
        let roster = "claudine/docs/research/_local-runner-tasks.yaml";
        let (fixture, source) = stage_fleet(
            LOCAL_FLEET,
            coordinator,
            Some("claudine/docs/research/local-ai/local_runners/_research.md"),
            roster,
            "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
        );
        assert_fleet_graph(&fixture, &source);
    }

    #[rstest::rstest]
    #[case::first(LOCAL_BATCHES[0])]
    #[case::second(LOCAL_BATCHES[1])]
    fn local_runners_preview(#[case] batch: usize) {
        let coordinator = include_str!("../../../../claudine/docs/research/local-ai/local_runners/_fleet.md");
        let roster = "claudine/docs/research/_local-runner-tasks.yaml";
        let (fixture, source) = stage_fleet(
            LOCAL_FLEET,
            coordinator,
            Some("claudine/docs/research/local-ai/local_runners/_research.md"),
            roster,
            "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
        );
        let expected = stage_roster_batch(&fixture, roster, batch);
        assert_fleet_preview(&fixture, &source, &expected);
    }

    fn roster_batch(batch: usize) -> std::ops::Range<usize> {
        let first = batch * PREVIEW_BATCH_SIZE;
        first..first + PREVIEW_BATCH_SIZE
    }

    fn stage_roster_batch(fixture: &CliProcessFixture, roster: &str, batch: usize) -> Vec<String> {
        let path = fixture.cwd().join(roster);
        let mut data = yaml_value(&std::fs::read_to_string(&path).unwrap());
        let rows = data["sequence"].as_array_mut().unwrap();
        let range = roster_batch(batch);
        let expected: Vec<_> = rows.iter().skip(range.start).take(range.len())
            .map(|row| row["name"].as_str().unwrap().to_owned()).collect();
        assert!(!expected.is_empty(), "{roster} has no rows in preview batch {batch}");
        let mut index = 0;
        rows.retain(|_| {
            let keep = range.contains(&index);
            index += 1;
            keep
        });
        std::fs::write(&path, serde_json::to_string_pretty(&data).unwrap()).unwrap();
        expected
    }

    #[test]
    fn preview_batches_cover_every_roster_row_exactly_once() {
        for (text, batches) in [
            (include_str!("../../../../claudine/docs/research/_provider-tasks.yaml"), PROVIDER_BATCHES.as_slice()),
            (include_str!("../../../../claudine/docs/research/_local-runner-tasks.yaml"), LOCAL_BATCHES.as_slice()),
            (include_str!("../../../../claudine/docs/providers.yaml"), PROVIDER_BATCHES.as_slice()),
        ] {
            let roster = yaml_value(text);
            let row_count = roster["sequence"].as_array().unwrap().len();
            let covered: Vec<_> = batches.iter().flat_map(|batch| {
                let range = roster_batch(*batch);
                assert!(range.start < row_count, "preview batch {batch} is empty");
                range.filter(|index| *index < row_count)
            }).collect();
            assert_eq!(covered, (0..row_count).collect::<Vec<_>>());
        }
    }

    #[rstest::rstest]
    #[case::first(PROVIDER_BATCHES[0])]
    #[case::second(PROVIDER_BATCHES[1])]
    #[case::third(PROVIDER_BATCHES[2])]
    #[case::fourth(PROVIDER_BATCHES[3])]
    fn sandboxing_coordinator_previews_its_own_body(#[case] batch: usize) {
        let fleet = "claudine/docs/research/providers/sandboxing/providers/_fleet.md";
        let coordinator = include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/_fleet.md");
        let roster = "claudine/docs/providers.yaml";
        let (fixture, source) = stage_fleet(
            fleet,
            coordinator,
            None,
            roster,
            "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
        );
        let expected = stage_roster_batch(&fixture, roster, batch);
        assert_fleet_preview(&fixture, &source, &expected);
    }

    fleet_graph_tests! {
    #[test] fn hooks() {
        "claudine/docs/research/hooks/_fleet.md",
        "claudine/docs/research/hooks/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn acp() {
        "claudine/docs/research/providers/acp/_fleet.md",
        "claudine/docs/research/providers/acp/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn agent_cli() {
        "claudine/docs/research/providers/agent-cli/_fleet.md",
        "claudine/docs/research/providers/agent-cli/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn agent_errors() {
        "claudine/docs/research/providers/agent-errors/_fleet.md",
        "claudine/docs/research/providers/agent-errors/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn agent_logging() {
        "claudine/docs/research/providers/agent-logging/_fleet.md",
        "claudine/docs/research/providers/agent-logging/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn agent_models() {
        "claudine/docs/research/providers/agent-models/_fleet.md",
        "claudine/docs/research/providers/agent-models/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn agent_permissions() {
        "claudine/docs/research/providers/agent-permissions/_fleet.md",
        "claudine/docs/research/providers/agent-permissions/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn mcp() {
        "claudine/docs/research/providers/mcp/_fleet.md",
        "claudine/docs/research/providers/mcp/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn memory() {
        "claudine/docs/research/providers/memory/_fleet.md",
        "claudine/docs/research/providers/memory/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn model_config() {
        "claudine/docs/research/providers/model-config/_fleet.md",
        "claudine/docs/research/providers/model-config/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn non_interactive_sessions() {
        "claudine/docs/research/providers/non-interactive-sessions/_fleet.md",
        "claudine/docs/research/providers/non-interactive-sessions/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn plugins() {
        "claudine/docs/research/providers/plugins/_fleet.md",
        "claudine/docs/research/providers/plugins/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn reasoning_level() {
        "claudine/docs/research/providers/reasoning-level/_fleet.md",
        "claudine/docs/research/providers/reasoning-level/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn resume() {
        "claudine/docs/research/providers/resume/_fleet.md",
        "claudine/docs/research/providers/resume/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn signals() {
        "claudine/docs/research/providers/signals/_fleet.md",
        "claudine/docs/research/providers/signals/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn skills() {
        "claudine/docs/research/providers/skills/_fleet.md",
        "claudine/docs/research/providers/skills/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn slash_commands() {
        "claudine/docs/research/providers/slash-commands/_fleet.md",
        "claudine/docs/research/providers/slash-commands/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn steering() {
        "claudine/docs/research/providers/steering/_fleet.md",
        "claudine/docs/research/providers/steering/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn subagents() {
        "claudine/docs/research/providers/subagents/_fleet.md",
        "claudine/docs/research/providers/subagents/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn system_prompt() {
        "claudine/docs/research/providers/system-prompt/_fleet.md",
        "claudine/docs/research/providers/system-prompt/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    #[test] fn usage() {
        "claudine/docs/research/providers/usage/_fleet.md",
        "claudine/docs/research/providers/usage/_research.md",
        "claudine/docs/research/_provider-tasks.yaml",
        "tests/fixtures/frozen_prompts/prompts/make-it-markdown.md",
    }
    }

    /// Every shipped fleet has one full graph test, including newly added fleets.
    #[test]
    fn every_shipped_fleet_has_a_case() {
        let research = biscuit_test_harness::manifest_dir!().join("../../claudine/docs/research");
        // A topic is a folder of the research tree or of one of its subject
        // areas (`providers/`, `local-ai/`).
        let folders = |dir: &std::path::Path| -> Vec<std::path::PathBuf> {
            std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().path()).filter(|path| path.is_dir()).collect()
        };
        let mut shipped = Vec::new();
        for area in folders(&research) {
            for topic in std::iter::once(area.clone()).chain(folders(&area)) {
                if topic.join("_fleet.md").is_file() {
                    let name = topic.strip_prefix(&research).unwrap().to_string_lossy().replace('\\', "/");
                    shipped.push(format!("claudine/docs/research/{name}/_fleet.md"));
                }
            }
        }
        shipped.sort();
        let mut cases: Vec<String> = CASES.iter().map(ToString::to_string).collect();
        cases.sort();
        assert_eq!(cases, shipped, "add or remove a `fleet_graph_tests!` case");
        assert_eq!(cases.len(), 22);
    }
}

/// A shipped fleet over two roster rows: the fresh first row skips, and the
/// stale second row launches and must leave a validated research document.
/// Re-running it skips both, including the row just validated.
#[cfg(unix)]
mod shipped_research_fleet_runs_row_freshness_and_success_through_normal_cli {
    use super::*;

    /// What the codex row's provider stub writes on `today`.
    fn written_research(today: &str) -> String {
        format!("---\nlast_updated: '{today}'\n---\nUpdated research.\n")
    }

    /// The fleet, its row prompt, and a two-row roster under the fixture's
    /// repository, with a current `claude.md`; returns the fixture, the fleet
    /// source, the research directory, and `today`.
    fn staged(
        coordinator: &str,
        prompt: &str,
        roster: &str,
    ) -> (CliProcessFixture, std::path::PathBuf, std::path::PathBuf, String) {
        let fixture = CliProcessFixture::named("shipped-research-fleet");
        fixture.initialize_repository();
        let directory = fixture.cwd().join("claudine/docs/research/hooks");
        std::fs::create_dir_all(&directory).unwrap();
        let source = directory.join("_fleet.md");
        std::fs::write(&source, coordinator).unwrap();
        // The output style dependency is unrelated to lifecycle behavior and is an internal draft.
        std::fs::write(directory.join("_research.md"), prompt.replace("::file @prompts/make-it-markdown.md", "Write clear Markdown.")).unwrap();
        let mut roster: serde_json::Value = yaml_value(roster);
        roster["sequence"].as_array_mut().unwrap().truncate(2);
        std::fs::write(directory.parent().unwrap().join("_provider-tasks.yaml"), serde_json::to_string_pretty(&roster).unwrap()).unwrap();
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        std::fs::write(directory.join("claude.md"), format!("---\nlast_updated: '{today}'\n---\nCurrent research.\n")).unwrap();
        (fixture, source, directory, today)
    }

    #[test]
    fn the_stale_row_launches_and_is_validated() {
        let coordinator = include_str!("../../../../claudine/docs/research/hooks/_fleet.md");
        let prompt = include_str!("../../../../claudine/docs/research/hooks/_research.md");
        let roster = include_str!("../../../../claudine/docs/research/_provider-tasks.yaml");
        let (fixture, source, directory, today) = staged(coordinator, prompt, roster);
        let recordings = crate::common::launch_recorder::install(&fixture, "claude", &format!(
            "printf '%s\n' '---' \"last_updated: '{today}'\" '---' 'Updated research.' > '{}'\nprintf 'research complete\n'", directory.join("codex.md").display(),
        ));
        fixture.command().args(["sequence", "--claude", "--yolo", "--silent"])
            .arg(&source).assert().success();
        let prompts = crate::common::launch_recorder::prompts(&recordings);
        assert_eq!(prompts.len(), 1, "the fresh row must skip");
        assert!(prompts[0].contains("Hooks Research on Codex CLI"), "{}", prompts[0]);
        assert!(!prompts[0].contains("{{seq."));
        let written = std::fs::read_to_string(directory.join("codex.md")).unwrap();
        assert_eq!(written, written_research(&today), "the stub's write is the row's whole state");
        assert!(!fixture.audio_spool().exists());
    }

    /// The re-run's starting state is exactly what the run above leaves: the
    /// provider's write is the only change it makes that freshness reads.
    #[test]
    fn a_rerun_skips_every_fresh_row_including_the_one_just_validated() {
        let coordinator = include_str!("../../../../claudine/docs/research/hooks/_fleet.md");
        let prompt = include_str!("../../../../claudine/docs/research/hooks/_research.md");
        let roster = include_str!("../../../../claudine/docs/research/_provider-tasks.yaml");
        let (fixture, source, directory, today) = staged(coordinator, prompt, roster);
        std::fs::write(directory.join("codex.md"), written_research(&today)).unwrap();
        let recordings = crate::common::launch_recorder::install(&fixture, "claude", "exit 0");
        fixture.command().args(["sequence", "--claude", "--yolo", "--silent"])
            .arg(&source).assert().success();
        assert!(
            crate::common::launch_recorder::prompts(&recordings).is_empty(),
            "fresh rows must skip, including the just-validated row on reread"
        );
        assert!(!fixture.audio_spool().exists());
    }
}

#[cfg(unix)]
#[test]
fn shipped_research_fleet_refuses_zero_exit_without_a_research_document() {
    let coordinator = include_str!("../../../../claudine/docs/research/hooks/_fleet.md");
    let prompt = include_str!("../../../../claudine/docs/research/hooks/_research.md");
    let roster = include_str!("../../../../claudine/docs/research/_provider-tasks.yaml");
    let fixture = CliProcessFixture::named("shipped-research-fleet-missing-output");
    fixture.initialize_repository();
    let directory = fixture.cwd().join("claudine/docs/research/hooks");
    std::fs::create_dir_all(&directory).unwrap();
    let source = directory.join("_fleet.md");
    std::fs::write(&source, coordinator).unwrap();
    // Freeze the style dependency; the subject is the shipped row lifecycle.
    std::fs::write(directory.join("_research.md"), prompt.replace("::file @prompts/make-it-markdown.md", "Write clear Markdown.")).unwrap();
    let mut roster: serde_json::Value = yaml_value(roster);
    roster["sequence"].as_array_mut().unwrap().truncate(1);
    std::fs::write(directory.parent().unwrap().join("_provider-tasks.yaml"), serde_json::to_string_pretty(&roster).unwrap()).unwrap();
    let recordings = crate::common::launch_recorder::install(&fixture, "claude", "printf 'claimed success\\n'");
    let rejected = fixture.command().args(["sequence", "--claude", "--yolo", "--silent"])
        .arg(&source).assert().failure().get_output().clone();
    let errors = strip_ansi(&String::from_utf8_lossy(&rejected.stderr));
    assert!(errors.contains("(transclude/missing-file)") && errors.contains("No file exists at"), "{errors}");
    assert!(!directory.join("claude.md").exists(), "a provider exit zero must not manufacture research");
    assert_eq!(crate::common::launch_recorder::prompts(&recordings).len(), 1);
    assert!(!fixture.audio_spool().exists());
}

fn yaml_value(source: &str) -> serde_json::Value {
    let markdown = darkmatter::markdown::Markdown::try_from_content(format!("---\n{source}\n---\n")).unwrap();
    serde_json::Value::Object(markdown.frontmatter().as_map().iter()
        .map(|(key, value)| (key.clone(), value.clone())).collect())
}
