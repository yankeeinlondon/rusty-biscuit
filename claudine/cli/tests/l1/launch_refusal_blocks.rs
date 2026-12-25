//! The block a real run prints when it refuses to launch the provider:
//! an interactive inline composition the provider cannot close
//! (`agent/unsupported`), an interactive session
//! given a timeout (`session/conflict`), a forwarded
//! argument the resolved provider types differently
//! (`agent/unsupported`), and a provider that needs a model
//! (`agent/missing`).
//!
//! Each refusal has a heading of its own, names who supplied the setting it
//! refuses (the document's key at its line and column, or the caller), and
//! ends with the remedy the dry run's row gives; none is the generic
//! "composition failed" block. The launch controls run as separate tests
//! because each invocation has its own native process startup cost. Most use
//! the compiled `claudine-fake-goose` to mark a launch. The sequence tail
//! control uses an argv recorder to check the arguments Claude receives.

use std::fs;
use std::path::PathBuf;

use crate::common::CliProcessFixture;

fn staged(name: &str, files: &[(&str, &str)]) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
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
    for provider in ["goose", "claude", "opencode"] {
        fixture.install_fake_provider(provider);
    }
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

/// A refusal: exit 1, no launch, and one classified entry with each of
/// `facts`, and the template's remedy `hint`, never the generic block.
fn refused(name: &str, files: &[(&str, &str)], args: &[&str], env: &[(&str, &str)], code: &str, facts: &[&str], hint: &str) {
    let (status, launches, stderr) = run(name, files, args, env);
    assert_eq!((status, launches), (Some(1), 0), "{stderr}");
    assert_eq!(stderr.matches(&format!("({code})")).count(), 1, "one `{code}` entry:\n{stderr}");
    for fact in facts {
        assert!(stderr.contains(fact), "`{fact}`:\n{stderr}");
    }
    assert!(stderr.contains(hint), "hint `{hint}`:\n{stderr}");
    assert!(!stderr.contains("composition failed"), "{stderr}");
    assert!(!stderr.contains("CompositionError:"), "retired native block:\n{stderr}");
}

/// A control: the provider launches once.
fn launches(name: &str, files: &[(&str, &str)], args: &[&str]) {
    let (_, launches, stderr) = run(name, files, args, &[]);
    assert_eq!(launches, 1, "{stderr}");
}

const INLINE: &[(&str, &str)] = &[("doc.md", "---\nagent: goose\ninteractive: true\nprompt: Say hi.\n---\n")];
const INLINE_PLAIN: &[(&str, &str)] = &[("doc.md", "---\nagent: goose\nprompt: Say hi.\n---\n")];
const NON_INTERACTIVE: &str = "un it non-interactively (`--no-interactive`, or `interactive: false`)";

#[test]
fn an_interactive_inline_refusal_names_the_documents_key() {
    refused(
        "inline-key",
        INLINE,
        &["inline-compose", "doc.md"],
        &[],
        "agent/unsupported",
        &["doc.md:3:1: interactive: from `interactive`", "doc.md:3:1"],
        &format!("R{NON_INTERACTIVE}, or choose another provider"),
    );
}

#[test]
fn an_inline_document_launches_with_no_interactive() {
    launches("inline-key-control", INLINE, &["inline-compose", "doc.md", "--no-interactive"]);
}

#[test]
fn an_interactive_inline_refusal_from_the_flag_is_the_callers() {
    refused(
        "inline-flag",
        INLINE_PLAIN,
        &["inline-compose", "doc.md", "-i"],
        &[],
        "agent/unsupported",
        &["The interactive setting was supplied by the command line (`-i`/"],
        "Run it without `--interactive`, or choose another provider",
    );
}

#[test]
fn an_interactive_inline_refusal_from_a_setter_is_the_callers() {
    refused(
        "inline-setter",
        INLINE_PLAIN,
        &["inline-compose", "doc.md", "interactive=true"],
        &[],
        "agent/unsupported",
        &["The interactive setting was supplied by the caller (`interactive=…`)"],
        &format!("R{NON_INTERACTIVE}, or choose another provider"),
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
        "session/conflict",
        &["doc.md:3:1: interactive: from `interactive`", "doc.md:3:1", "doc.md:4:1: timeout: from `timeout`", "doc.md:4:1"],
        &format!("Drop the timeout, or r{NON_INTERACTIVE}"),
    );
}

#[test]
fn an_interactive_document_launches_without_a_timeout() {
    launches("timeout-key-control", INTERACTIVE, &["compose", "doc.md"]);
}

#[test]
fn an_interactive_timeout_from_the_environment_names_the_variable() {
    refused(
        "timeout-env",
        INTERACTIVE,
        &["compose", "doc.md"],
        &[("CLAUDINE_STEP_TIMEOUT", "5m")],
        "session/conflict",
        &["The timeout was supplied by the environment variable `CLAUDINE_STEP_TIMEOUT`"],
        "Drop the timeout",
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
        "agent/unsupported",
        &["The forwarded argument `-c x=y`, supplied on the command line before `--`"],
        "Pass the provider arguments after `--` to forward them as written",
    );
}

#[test]
fn a_document_launches_with_provider_arguments_after_the_separator() {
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
        "agent/missing",
        &["OpenCode needs a model in a non-interactive run", "`OPENCODE_MODEL`", "doc.md:2:1: provider: from `agent`", "doc.md:2:1"],
        "Pass `-m <model>`, add `model:` to the prompt's frontmatter",
    );
}

#[test]
fn a_document_launches_opencode_with_a_model() {
    launches("model-control", OPENCODE, &["compose", "doc.md", "-m", "some/model"]);
}

#[test]
fn an_interactive_document_launches_opencode_without_a_model() {
    launches("model-interactive-control", OPENCODE, &["compose", "doc.md", "-i"]);
}

/// The same refusals raised by a sequence task: the step's failure line,
/// then the refusal's block naming the task, its place under the root, and
/// the prompt document whose keys the origin rows locate.
mod sequence_tasks {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};

    use super::{launches, refused, staged};

    const STEP_FAILED: &str = "step 1/1 failed";
    const INLINE_PROMPT: &str = "---\nagent: goose\nprompt: Say hi.\n---\n";

    fn sequence(task: &str, prompt: &'static str) -> Vec<(&'static str, String)> {
        vec![
            ("seq.yaml", format!("kind: sequence\nsequence:\n  - name: child\n    prompt: child.md\n{task}")),
            ("child.md", prompt.to_string()),
        ]
    }

    fn files<'a>(owned: &'a [(&'static str, String)]) -> Vec<(&'static str, &'a str)> {
        owned.iter().map(|(path, text)| (*path, text.as_str())).collect()
    }

    const IN_TASK: &str = "task child (sequence[0])";

    #[test]
    fn a_required_model_names_the_task_and_its_prompts_agent() {
        let owned = sequence("", "---\nagent: opencode\n---\nDo it.\n");
        refused(
            "seq-model",
            &files(&owned),
            &["sequence", "seq.yaml"],
            &[],
            "agent/missing",
            &[STEP_FAILED, "`OPENCODE_MODEL`", "child.md:2:1: provider: from `agent`", "child.md:2:1", IN_TASK, "child.md"],
            "Pass `-m <model>`, add `model:` to the prompt's frontmatter",
        );
    }

    #[test]
    fn a_task_launches_opencode_with_a_model() {
        let control = sequence("", "---\nagent: opencode\nmodel: some/model\n---\nDo it.\n");
        launches("seq-model-control", &files(&control), &["sequence", "seq.yaml"]);
    }

    #[test]
    fn an_interactive_inline_refusal_names_the_sequence_that_set_it() {
        let owned = sequence("    with: { interactive: true }\n", INLINE_PROMPT);
        refused(
            "seq-inline",
            &files(&owned),
            &["sequence", "seq.yaml"],
            &[],
            "agent/unsupported",
            &[STEP_FAILED, "The interactive setting was supplied by the sequence that runs this task", IN_TASK],
            "or choose another provider",
        );
    }

    #[test]
    fn an_inline_task_launches_without_a_sequence_interactive_override() {
        let control = sequence("", INLINE_PROMPT);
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
            "session/conflict",
            &[STEP_FAILED, "child.md:3:1: interactive: from `interactive`", "child.md:3:1", "child.md:4:1: timeout: from `timeout`", "child.md:4:1", IN_TASK],
            "Drop the timeout",
        );
    }

    #[test]
    fn an_interactive_task_launches_without_a_timeout() {
        let control = sequence("", "---\nagent: goose\ninteractive: true\n---\nDo it.\n");
        launches("seq-timeout-control", &files(&control), &["sequence", "seq.yaml"]);
    }

    const LAUNCH_SELECTED_PROVIDER: &[(&str, &str)] = &[
        (
            "seq.yaml",
            "kind: sequence\npick: codex\nstart:\n  - set: { pick: claude }\nsequence:\n  - name: child\n    prompt: child.md\n    with: { pick: \"{{ pick }}\" }\n",
        ),
        ("child.md", "---\nagent: \"{{ pick }}\"\npick: codex\n---\nDo it.\n"),
    ];

    /// A task whose provider is decided at launch (its `agent` reads a value
    /// the root's `start` writes) is checked against the forwarded tail
    /// before its spawn, not in pre-flight.
    #[test]
    fn a_provider_tail_mismatch_decided_at_launch_names_the_task() {
        refused(
            "seq-tail",
            LAUNCH_SELECTED_PROVIDER,
            &["sequence", "seq.yaml", "-c", "x=y"],
            &[],
            "agent/unsupported",
            &[STEP_FAILED, "The forwarded argument `-c x=y`, supplied on the command line before `--`", IN_TASK],
            "Pass the provider arguments after `--` to forward them as written",
        );
    }

    #[test]
    fn the_provider_selected_at_launch_receives_the_literal_tail_after_the_separator() {
        let fixture = staged("seq-tail-control", LAUNCH_SELECTED_PROVIDER);
        fixture.install_argv_recorder("claude");
        let recorded_args = fixture.cwd().join("provider-args.bin");

        fixture.command()
            .env(ARGV_RECORDER_FILE, &recorded_args)
            .args(["sequence", "seq.yaml", "--", "-c", "x=y"])
            .assert()
            .success();

        let launches = read_argv_records(&recorded_args).expect("Claude records its launch arguments");
        let [args] = launches.as_slice() else {
            panic!("expected one launch of Claude, got {launches:?}");
        };
        assert!(args.windows(2).any(|pair| pair == ["-c", "x=y"]), "{args:?}");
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
            "agent/missing",
            &["step 1/1 failed:", "seq.md:2:1: provider: from `agent`", "seq.md:2:1", "in: task one (sequence[0])"],
            "Pass `-m <model>`",
        );
    }
}
