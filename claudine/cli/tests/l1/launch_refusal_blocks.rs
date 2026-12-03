//! The block a real run prints when it refuses to launch the provider:
//! an interactive inline composition the provider cannot close
//! (`composition.inline_interactive_unsupported`), an interactive session
//! given a timeout (`composition.interactive_timeout_conflict`), a forwarded
//! argument the resolved provider types differently
//! (`composition.provider_tail_mismatch`), and a provider that needs a model
//! (`composition.model_required`).
//!
//! Each refusal has a heading of its own, names who supplied the setting it
//! refuses (the document's key at its line and column, or the caller), and
//! ends with the remedy the dry run's row gives; none is the generic
//! "composition failed" block. Each is paired with a control that launches.
//! The providers are the compiled `claudine-fake-goose`, installed under
//! each name, which appends one line per launch to `PROVIDER_MARKER`.

use std::fs;
use std::path::PathBuf;

use crate::common::CliProcessFixture;

fn staged(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    for provider in ["goose", "claude", "opencode"] {
        fs::copy(
            biscuit_test_harness::bin_exe!("claudine-fake-goose"),
            fixture.bin_dir().join(format!("{provider}{}", std::env::consts::EXE_SUFFIX)),
        )
        .expect("the fake provider is built with `test-fixtures`");
    }
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    fixture
}

fn marker(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("provider-launched.txt")
}

/// The exit status, the launch count, and stderr with the block's border
/// and line wrapping removed, so a phrase reads as one line whatever the
/// width.
fn run(name: &str, files: &[(&str, &str)], args: &[&str], env: &[(&str, &str)]) -> (Option<i32>, usize, String) {
    let fixture = staged(name, files);
    let mut command = fixture.command();
    for var in ["OPENCODE_MODEL", "MODEL", "CLAUDINE_TIMEOUT", "CLAUDINE_STEP_TIMEOUT"] {
        command.env_remove(var);
    }
    let output = command.envs(env.iter().copied()).env("PROVIDER_MARKER", marker(&fixture)).args(args).output().unwrap();
    let launches = fs::read_to_string(marker(&fixture)).map_or(0, |log| log.lines().count());
    let stderr = String::from_utf8_lossy(&output.stderr);
    let flat = stderr.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ");
    (output.status.code(), launches, flat)
}

/// A refusal: exit 1, no launch, and a block with `heading`, each of
/// `facts`, and `hint`, never the generic block.
fn refused(name: &str, files: &[(&str, &str)], args: &[&str], env: &[(&str, &str)], heading: &str, facts: &[&str], hint: &str) {
    let (status, launches, stderr) = run(name, files, args, env);
    assert_eq!((status, launches), (Some(1), 0), "{stderr}");
    assert!(stderr.contains(&format!("CompositionError: {heading}")), "heading `{heading}`:\n{stderr}");
    for fact in facts {
        assert!(stderr.contains(fact), "`{fact}`:\n{stderr}");
    }
    assert!(stderr.contains(hint), "hint `{hint}`:\n{stderr}");
    assert!(!stderr.contains("composition failed"), "{stderr}");
}

/// A control: the provider launches once.
fn launches(name: &str, files: &[(&str, &str)], args: &[&str]) {
    let (_, launches, stderr) = run(name, files, args, &[]);
    assert_eq!(launches, 1, "{stderr}");
}

const INLINE: &[(&str, &str)] = &[("doc.md", "---\nagent: goose\ninteractive: true\nprompt: Say hi.\n---\n")];
const INLINE_PLAIN: &[(&str, &str)] = &[("doc.md", "---\nagent: goose\nprompt: Say hi.\n---\n")];
const NON_INTERACTIVE: &str = "run it non-interactively (`--no-interactive`, or `interactive: false`)";

#[test]
fn an_interactive_inline_refusal_names_the_documents_key() {
    refused(
        "inline-key",
        INLINE,
        &["inline-compose", "doc.md"],
        &[],
        "Goose cannot run an interactive inline composition",
        &["interactive: from `interactive` at", "doc.md:3:1"],
        &format!("{NON_INTERACTIVE}, or choose another provider"),
    );
    launches("inline-key-control", INLINE, &["inline-compose", "doc.md", "--no-interactive"]);
}

#[test]
fn an_interactive_inline_refusal_from_the_flag_is_the_callers() {
    refused(
        "inline-flag",
        INLINE_PLAIN,
        &["inline-compose", "doc.md", "-i"],
        &[],
        "Goose cannot run an interactive inline composition",
        &["interactive: supplied by the command line (`-i`/`--interactive`)"],
        "run it without `--interactive`, or choose another provider",
    );
}

#[test]
fn an_interactive_inline_refusal_from_a_setter_is_the_callers() {
    refused(
        "inline-setter",
        INLINE_PLAIN,
        &["inline-compose", "doc.md", "interactive=true"],
        &[],
        "Goose cannot run an interactive inline composition",
        &["interactive: supplied by the caller (`interactive=…`)"],
        &format!("{NON_INTERACTIVE}, or choose another provider"),
    );
}

const TIMED: &[(&str, &str)] = &[("doc.md", "---\nagent: goose\ninteractive: true\ntimeout: 5m\n---\nDo it.\n")];
const INTERACTIVE: &[(&str, &str)] = &[("doc.md", "---\nagent: goose\ninteractive: true\n---\nDo it.\n")];

#[test]
fn an_interactive_timeout_names_the_documents_keys() {
    refused(
        "timeout-key",
        TIMED,
        &["compose", "doc.md"],
        &[],
        "interactive session given a timeout",
        &["interactive: from `interactive` at", "doc.md:3:1", "timeout: from `timeout` at", "doc.md:4:1"],
        &format!("drop the timeout, or {NON_INTERACTIVE}"),
    );
    launches("timeout-key-control", INTERACTIVE, &["compose", "doc.md"]);
}

#[test]
fn an_interactive_timeout_from_the_environment_names_the_variable() {
    refused(
        "timeout-env",
        INTERACTIVE,
        &["compose", "doc.md"],
        &[("CLAUDINE_STEP_TIMEOUT", "5m")],
        "interactive session given a timeout",
        &["timeout: supplied by the environment variable `CLAUDINE_STEP_TIMEOUT`"],
        "drop the timeout",
    );
}

const EITHER: &[(&str, &str)] = &[("doc.md", "---\nagent: [claude, codex]\n---\nDo it.\n")];

#[test]
fn a_provider_tail_mismatch_names_the_forwarded_argument() {
    refused(
        "tail",
        EITHER,
        &["compose", "doc.md", "-c", "x=y"],
        &[],
        "provider argument does not fit Claude",
        &["argument: `-c x=y` supplied by the command line, before `--`"],
        "pass the provider arguments after `--` to forward them as written",
    );
    launches("tail-control", EITHER, &["compose", "doc.md", "--", "-c", "x=y"]);
}

const OPENCODE: &[(&str, &str)] = &[("doc.md", "---\nagent: opencode\n---\nDo it.\n")];

#[test]
fn a_required_model_names_the_documents_agent() {
    refused(
        "model",
        OPENCODE,
        &["compose", "doc.md"],
        &[],
        "OpenCode needs a model",
        &["No model specified!", "provider: from `agent` at", "doc.md:2:1"],
        "pass `-m <model>`, set `OPENCODE_MODEL`, or add `model:` to the prompt's frontmatter",
    );
    launches("model-control", OPENCODE, &["compose", "doc.md", "-m", "some/model"]);
    launches("model-interactive-control", OPENCODE, &["compose", "doc.md", "-i"]);
}

/// The same refusals raised by a sequence task: the step's failure line,
/// then the refusal's block naming the task, its place under the root, and
/// the prompt document whose keys the origin rows locate.
mod sequence_tasks {
    use super::{launches, refused};

    const STEP_FAILED: &str = "step 1/1 failed: task";

    fn sequence(task: &str, prompt: &'static str) -> Vec<(&'static str, String)> {
        vec![
            ("seq.yaml", format!("kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n{task}")),
            ("child.md", prompt.to_string()),
        ]
    }

    fn files<'a>(owned: &'a [(&'static str, String)]) -> Vec<(&'static str, &'a str)> {
        owned.iter().map(|(path, text)| (*path, text.as_str())).collect()
    }

    const IN_TASK: &str = "in: task child (sequence[0])";

    #[test]
    fn a_required_model_names_the_task_and_its_prompts_agent() {
        let owned = sequence("", "---\nagent: opencode\n---\nDo it.\n");
        refused(
            "seq-model",
            &files(&owned),
            &["sequence", "seq.yaml"],
            &[],
            "OpenCode needs a model",
            &[STEP_FAILED, "provider: from `agent` at", "child.md:2:1", IN_TASK, "prompt:"],
            "pass `-m <model>`, set `OPENCODE_MODEL`, or add `model:` to the prompt's frontmatter",
        );
        let control = sequence("", "---\nagent: opencode\nmodel: some/model\n---\nDo it.\n");
        launches("seq-model-control", &files(&control), &["sequence", "seq.yaml"]);
    }

    #[test]
    fn an_interactive_inline_refusal_names_the_sequence_that_set_it() {
        let inline = "---\nagent: goose\nprompt: Say hi.\n---\n";
        let owned = sequence("    with: { interactive: true }\n", inline);
        refused(
            "seq-inline",
            &files(&owned),
            &["sequence", "seq.yaml"],
            &[],
            "Goose cannot run an interactive inline composition",
            &[STEP_FAILED, "interactive: supplied by the sequence that runs this task", IN_TASK],
            "or choose another provider",
        );
        let control = sequence("", inline);
        launches("seq-inline-control", &files(&control), &["sequence", "seq.yaml"]);
    }

    #[test]
    fn an_interactive_timeout_names_the_prompts_keys() {
        let owned = sequence("", "---\nagent: goose\ninteractive: true\ntimeout: 5m\n---\nDo it.\n");
        refused(
            "seq-timeout",
            &files(&owned),
            &["sequence", "seq.yaml"],
            &[],
            "interactive session given a timeout",
            &[STEP_FAILED, "interactive: from `interactive` at", "child.md:3:1", "timeout: from `timeout` at", "child.md:4:1", IN_TASK],
            "drop the timeout",
        );
        let control = sequence("", "---\nagent: goose\ninteractive: true\n---\nDo it.\n");
        launches("seq-timeout-control", &files(&control), &["sequence", "seq.yaml"]);
    }

    /// A task whose provider is decided at launch (its `agent` reads a value
    /// the root's `start` writes) is checked against the forwarded tail
    /// before its spawn, not in pre-flight.
    #[test]
    fn a_provider_tail_mismatch_decided_at_launch_names_the_task() {
        let owned = vec![
            (
                "seq.yaml",
                "kind: sequence\npick: codex\nstart:\n  - set: { pick: claude }\nsequence:\n  - name: child\n    prompt: child.md\n    with: { pick: \"{{ pick }}\" }\n".to_string(),
            ),
            ("child.md", "---\nagent: \"{{ pick }}\"\npick: codex\n---\nDo it.\n".to_string()),
        ];
        refused(
            "seq-tail",
            &files(&owned),
            &["sequence", "seq.yaml", "-c", "x=y"],
            &[],
            "provider argument does not fit Claude",
            &[STEP_FAILED, "argument: `-c x=y` supplied by the command line, before `--`", IN_TASK],
            "pass the provider arguments after `--` to forward them as written",
        );
        launches("seq-tail-control", &files(&owned), &["sequence", "seq.yaml", "--", "-c", "x=y"]);
    }

    /// A root step that composes the document's own body is its own task.
    #[test]
    fn a_root_body_step_names_its_step() {
        let owned = [("seq.md", "---\nagent: opencode\nsequence:\n  - name: one\n---\nDo it.\n")];
        refused(
            "seq-body",
            &owned,
            &["sequence", "seq.md"],
            &[],
            "OpenCode needs a model",
            &["step 1/1 failed:", "provider: from `agent` at", "seq.md:2:1", "in: task one (sequence[0])"],
            "pass `-m <model>`",
        );
    }
}
