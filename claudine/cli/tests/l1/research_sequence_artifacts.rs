//! Documentation examples and CLI behavior over a frozen two-row research fleet.

use crate::common::{CliProcessFixture, strip_ansi};

#[test]
fn documentation_sequences_use_lexical_row_bindings() {
    crate::common::sequence_bindings::assert_bindings([
        ("schematic/docs/research/project-mgmt/canonical.md", include_str!("../../../../schematic/docs/research/project-mgmt/canonical.md")),
        ("biscuit-tui/docs/components/_build.md", include_str!("../../../../biscuit-tui/docs/components/_build.md")),
        ("biscuit-tui/docs/style-guide/_style-guide.md", include_str!("../../../../biscuit-tui/docs/style-guide/_style-guide.md")),
        ("reaper/docs/research/schemas.md", include_str!("../../../../reaper/docs/research/schemas.md")),
        ("darkmatter/docs/research/parsing/overview.md", include_str!("../../../../darkmatter/docs/research/parsing/overview.md")),
        ("darkmatter/docs/inline/preflight-checks.md", include_str!("../../../../darkmatter/docs/inline/preflight-checks.md")),
    ]);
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

/// A frozen fleet over two roster rows: the fresh first row skips, and the
/// stale second row launches and must leave a validated research document.
/// Re-running it skips both, including the row just validated.
#[cfg(unix)]
mod frozen_research_fleet_runs_row_freshness_and_success_through_normal_cli {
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
        std::fs::write(directory.join("_research.md"), prompt).unwrap();
        let mut roster: serde_json::Value = yaml_value(roster);
        roster["sequence"].as_array_mut().unwrap().truncate(2);
        std::fs::write(directory.parent().unwrap().join("_provider-tasks.yaml"), serde_json::to_string_pretty(&roster).unwrap()).unwrap();
        let today = chrono::Local::now().format("%Y-%m-%d").to_string();
        std::fs::write(directory.join("claude.md"), format!("---\nlast_updated: '{today}'\n---\nCurrent research.\n")).unwrap();
        (fixture, source, directory, today)
    }

    #[test]
    fn the_stale_row_launches_and_is_validated() {
        let coordinator = include_str!("../fixtures/frozen_prompts/claudine/docs/research/hooks/_fleet.md");
        let prompt = include_str!("../fixtures/frozen_prompts/claudine/docs/research/hooks/_research.md");
        let roster = include_str!("../fixtures/frozen_prompts/claudine/docs/research/_provider-tasks.yaml");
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
        let coordinator = include_str!("../fixtures/frozen_prompts/claudine/docs/research/hooks/_fleet.md");
        let prompt = include_str!("../fixtures/frozen_prompts/claudine/docs/research/hooks/_research.md");
        let roster = include_str!("../fixtures/frozen_prompts/claudine/docs/research/_provider-tasks.yaml");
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
fn frozen_research_fleet_refuses_zero_exit_without_a_research_document() {
    let coordinator = include_str!("../fixtures/frozen_prompts/claudine/docs/research/hooks/_fleet.md");
    let prompt = include_str!("../fixtures/frozen_prompts/claudine/docs/research/hooks/_research.md");
    let roster = include_str!("../fixtures/frozen_prompts/claudine/docs/research/_provider-tasks.yaml");
    let fixture = CliProcessFixture::named("shipped-research-fleet-missing-output");
    fixture.initialize_repository();
    let directory = fixture.cwd().join("claudine/docs/research/hooks");
    std::fs::create_dir_all(&directory).unwrap();
    let source = directory.join("_fleet.md");
    std::fs::write(&source, coordinator).unwrap();
    std::fs::write(directory.join("_research.md"), prompt).unwrap();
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

#[cfg(unix)]
fn yaml_value(source: &str) -> serde_json::Value {
    let markdown = darkmatter::markdown::Markdown::try_from_content(format!("---\n{source}\n---\n")).unwrap();
    serde_json::Value::Object(markdown.frontmatter().as_map().iter()
        .map(|(key, value)| (key.clone(), value.clone())).collect())
}
