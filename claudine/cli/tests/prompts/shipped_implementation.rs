//! Opt-in checks of the spec-driven implementation workflow.

use crate::common;

use common::prompt_staging::{stage_shipped_prompts, workspace_root};
use common::provenance::install_goose;
use common::{CliProcessFixture, strip_ansi, write};

#[test]
fn shipped_implement_plan_dependencies_cross_categories_within_the_specs_area() {
    let fixture = CliProcessFixture::named("implement-plan-dependencies");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    let prompt = "prompts/_implement/implement-plan.md";
    stage_shipped_prompts(&workspace_root(), &fixture.cwd().join("prompts"), &[prompt]);
    // An open ruling stops the successful dependency case at the very next
    // guard, before the prompt can create a log or run any phase actions.
    for (own, other, input) in [("fixes", "features", "spec"), ("features", "fixes", "plan")] {
        let area = fixture.cwd().join("packages").join(input);
        let case = area.join(own).join("case");
        write(&case.join("plan.md"), "---\ntotal-phases: 1\n---\n# Plan\n");
        write(
            &case.join("spec.md"),
            "---\nneeds-rulings: true\ndepends-on: [local, prior, ready, pending, archived]\n---\n# Spec\n",
        );
        let ready = "---\nimplemented: true\n---\n";
        write(&area.join(own).join("local/spec.md"), ready);
        write(&area.join(own).join("_completed/prior/spec.md"), ready);
        write(&area.join(other).join("ready/spec.md"), ready);
        write(&fixture.cwd().join(other).join("pending/spec.md"), ready);
        let pending = area.join(other).join("pending/spec.md");
        let archived = area.join(other).join("_completed/archived/spec.md");
        write(&pending, "---\nimplemented: false\n---\n");
        write(&archived, "---\nreviewed: true\n---\n");

        let run = || {
            let output = fixture
                .command()
                .args(["compose", "--goose", "-y", prompt])
                .arg(format!("{input}=packages/{input}/{own}/case/{input}.md"))
                .output()
                .unwrap();
            let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
            assert!(!output.status.success(), "{stderr}");
            assert!(!fixture.home().join("provider-prompt").exists(), "{stderr}");
            assert!(!case.join("implementation-log.md").exists(), "{stderr}");
            stderr
        };
        let blocked = run();
        assert!(blocked.contains("pending") && blocked.contains("archived"), "{blocked}");
        write(&pending, ready);
        write(&archived, ready);
        let passed = run();
        assert!(passed.contains("needs-rulings"), "{passed}");
    }
}

#[test]
fn missing_implementation_plan_stops_before_recording_progress() {
    let fixture = CliProcessFixture::named("missing-implementation-plan");
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    let prompt = "prompts/_implement/implement-plan.md";
    stage_shipped_prompts(&workspace_root(), &fixture.cwd().join("prompts"), &[prompt]);
    let case = fixture.cwd().join("fixes/case");
    write(&case.join("spec.md"), "---\nimplemented: false\n---\n# Spec\n");
    let output = fixture
        .command()
        .args(["compose", "--goose", "-y", prompt, "spec=fixes/case/spec.md"])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(!output.status.success(), "{stderr}");
    assert!(stderr.contains("The implementation plan") && stderr.contains("plan.md"), "{stderr}");
    assert!(!case.join("implementation-log.md").exists());
    assert!(!fixture.home().join("provider-prompt").exists());
}

/// A reviewed spec can resume at its pending repair without a plan or a second
/// review loop. Record the actual prompts delivered by the nested sequences.
#[cfg(unix)]
#[test]
fn complete_resumes_implemented_spec_at_repair_and_summarizes_once() {
    let fixture = CliProcessFixture::named("complete-resume-repair");
    fixture.initialize_repository();
    fixture.seed_user_config();
    let prompts = fixture.cwd().join("prompts");
    stage_shipped_prompts(
        &workspace_root(),
        &prompts,
        &[
            "prompts/complete.yaml",
            "prompts/implement.yaml",
            "prompts/fix.yaml",
            "prompts/_fix/cycle.yaml",
        ],
    );
    // Only the YAML controls the order. Substitute short, inert task prompts
    // so this regression cannot run a phase's commit or play lifecycle audio.
    for (path, body) in [
        ("plan.md", "plan"),
        ("_implement/implement-plan.md", "implement"),
        ("_implement/summarize.md", "summary"),
        ("_fix/handler.md", "verdict"),
        ("_reviews/human-rulings.md", "rulings"),
        ("_implement/implement-suggestions.md", "repair"),
        ("_reviews/feature-review.md", "review"),
    ] {
        write(&prompts.join(path), &format!("Stage {body} for {{{{ spec }}}}\n"));
    }
    let case = fixture.cwd().join("fixes/case");
    write(
        &case.join("spec.md"),
        "---\nreviewed: true\nimplemented: true\nready: false\nreview-iterations: 1\n---\n# Spec\n",
    );
    write(&case.join("review-1.md"), "---\nready: false\nimplemented: false\n---\n# Finding\n");
    common::write_executable(
        &fixture.bin_dir().join("goose"),
        r#"#!/bin/sh
set -eu
cd "$CASE_DIR"
case "$*" in
    *"Stage repair for "*)
        echo repair >> trail
        printf '%s\n' --- 'ready: false' 'implemented: true' --- > review-1.md ;;
    *"Stage review for "*)
        echo review >> trail
        printf '%s\n' --- 'ready: true' --- > review-2.md
        printf '%s\n' --- 'implemented: true' 'ready: true' --- > spec.md ;;
    *"Stage summary for "*)
        echo summary >> trail
        echo Done > summary.md ;;
    *) echo unexpected >> trail ;;
esac
"#,
    );
    let output = fixture
        .command()
        .env("CASE_DIR", &case)
        .args([
            "sequence", "prompts/complete.yaml", "spec=./fixes/case/spec.md",
            "agent=goose", "--silent", "-y",
        ])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{stderr}");
    assert_eq!(std::fs::read_to_string(case.join("trail")).unwrap(), "repair\nreview\nsummary\n");
    assert!(!case.join("implementation-log.md").exists());
}
