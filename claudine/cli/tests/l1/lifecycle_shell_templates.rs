//! Shell commands approved by their typed shape in a single document, through
//! `claudine compose`: a body `::shell` across loop iterations, and lifecycle
//! `shell` actions and `set` values.
//!
//! Every command is the `claudine-argv-recorder` fixture copied into the
//! fixture `bin` as `argv-recorder`, so "what ran" is the argument vectors the
//! program itself recorded, on every platform. There is no terminal, so a
//! command no policy rule covers fails approval rather than prompting.

use crate::common::{CliProcessFixture, strip_ansi};
use std::path::PathBuf;
use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};

struct Document {
    fixture: CliProcessFixture,
    records: PathBuf,
}

struct Outcome {
    success: bool,
    stdout: String,
    /// stderr with ANSI, box gutters, and wrapping removed.
    stderr: String,
}

impl Outcome {
    /// Whether stderr names `text`, ignoring whitespace on both sides: the
    /// renderer may wrap a command at a hyphen as well as at a space.
    fn names(&self, text: &str) -> bool {
        let squeeze = |text: &str| text.split_whitespace().collect::<String>();
        squeeze(&self.stderr).contains(&squeeze(text))
    }
}

impl Document {
    fn new(document: &str) -> Self {
        let fixture = CliProcessFixture::named("lifecycle-shell-templates");
        let suffix = std::env::consts::EXE_SUFFIX;
        std::fs::copy(
            biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
            fixture.bin_dir().join(format!("argv-recorder{suffix}")),
        )
        .expect("the recorder fixture binary is built with `test-fixtures`");
        std::fs::copy(
            biscuit_test_harness::bin_exe!("claudine-fake-goose"),
            fixture.bin_dir().join(format!("goose{suffix}")),
        )
        .expect("the fake provider is built with `test-fixtures`");
        std::fs::write(fixture.cwd().join("doc.md"), document).unwrap();
        let records = fixture.cwd().join("argv.bin");
        Self { fixture, records }
    }

    /// The user's `permissions.shell-commands`, one rule per line (`!` for an
    /// exclusion).
    fn whitelist(&self, rules: &str) -> &Self {
        crate::common::write_shell_permissions(self.fixture.home(), rules);
        self
    }

    fn run(&self, setters: &[&str]) -> Outcome {
        let mut args = vec!["compose", "--goose", "doc.md"];
        args.extend_from_slice(setters);
        self.run_args(&args, None)
    }

    fn run_args(&self, args: &[&str], provider_plan: Option<&str>) -> Outcome {
        self.run_env(args, provider_plan, &[])
    }

    fn run_env(&self, args: &[&str], provider_plan: Option<&str>, environment: &[(&str, &str)]) -> Outcome {
        let mut command = self.fixture.command();
        command.env(ARGV_RECORDER_FILE, &self.records).envs(environment.iter().copied());
        if let Some(plan) = provider_plan {
            command.env("FAKE_DIR", self.fixture.cwd().join("provider"));
            command.env("FAKE_PLAN", plan);
        } else {
            command.env("PROVIDER_MARKER", self.fixture.cwd().join("launches.txt"));
        }
        let output = command.args(args).output().expect("claudine runs");
        let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
        Outcome {
            success: output.status.success(),
            stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
            stderr: stderr.replace(['┃', '│'], " ").split_whitespace().collect::<Vec<_>>().join(" "),
        }
    }

    /// Every argument vector the recorder received, in order.
    fn runs(&self) -> Vec<Vec<String>> {
        if !self.records.exists() {
            return Vec::new();
        }
        read_argv_records(&self.records).expect("the recorder writes whole records")
    }
}

fn argv(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_string()).collect()
}

const LOOP_DOCUMENT: &str = r#"---
counter: 0
loop:
    until: "loop.count >= 3"
    action: increment(counter)
---
::shell argv-recorder run-{{ loop.count }}

Counter is {{ counter }}
"#;

/// A body command approved by its shape runs on every iteration of a
/// single-document loop: each iteration's bytes are new, and the shape covers
/// them without asking. Each value arrives as one argument.
#[test]
fn a_shape_approval_covers_every_loop_iteration() {
    let document = Document::new(LOOP_DOCUMENT);
    document.whitelist("template argv-recorder run-{{ string }}\n");

    let outcome = document.run(&[]);

    assert!(outcome.success, "{}", outcome.stderr);
    assert_eq!(document.runs(), vec![argv(&["run-1"]), argv(&["run-2"]), argv(&["run-3"])]);
}

/// An exact approval of the first iteration's bytes does not cover the next
/// iteration's: after the first launch the prompt is frozen, so iteration 2
/// is refused naming its command, and nothing of it runs.
#[test]
fn an_exact_approval_of_the_first_iteration_refuses_the_second() {
    let document = Document::new(LOOP_DOCUMENT);
    document.whitelist("exact argv-recorder run-1\n");

    let outcome = document.run(&[]);

    assert!(!outcome.success, "{}", outcome.stderr);
    assert!(outcome.names("argv-recorder run-2"), "{}", outcome.stderr);
    assert_eq!(document.runs(), vec![argv(&["run-1"])]);
}

/// A lifecycle `shell` action approved by its shape passes each value as
/// exactly one argument: whitespace, `;`, `$( … )`, and backticks are data,
/// never shell syntax.
#[test]
fn a_lifecycle_shell_template_passes_each_value_as_one_argument() {
    let document = Document::new(
        r#"---
spaced: "a b"
chained: "x; rm -rf ~"
ticked: "`id`"
substituted: "x$(id)"
start:
    - shell: "argv-recorder {{ spaced }} {{ chained }} {{ ticked }} {{ substituted }}"
---
Body.
"#,
    );
    document.whitelist("template argv-recorder {{ string }} {{ string }} {{ string }} {{ string }}\n");

    let outcome = document.run(&[]);

    assert!(outcome.success, "{}", outcome.stderr);
    assert_eq!(document.runs(), vec![argv(&["a b", "x; rm -rf ~", "`id`", "x$(id)"])]);
}

/// A template-mode `shell` reads the state current when it runs, so a `set`
/// earlier in the same event is visible; a `set` value's own command reads
/// the snapshot taken before that `set` writes anything.
#[test]
fn a_shell_reads_the_current_state_and_a_set_value_its_pre_write_snapshot() {
    let document = Document::new(
        r#"---
word: before
start:
    - set:
          word: after
          seen: "$( argv-recorder set {{ word }} )"
    - shell: "argv-recorder shell {{ word }}"
---
Body.
"#,
    );
    document.whitelist("template argv-recorder set {{ string }}\ntemplate argv-recorder shell {{ string }}\n");

    let outcome = document.run(&[]);

    assert!(outcome.success, "{}", outcome.stderr);
    assert_eq!(document.runs(), vec![argv(&["set", "before"]), argv(&["shell", "after"])]);
}

/// A value its declaration refuses, and a value an earlier `set` made
/// missing, stop the event before anything starts, even under `no_error`;
/// the error names the placeholder and never the value.
fn assert_refused_value(write: &str, reason: &str) {
        let document = Document::new(&format!(
            r#"---
$schema:
    word: "string(min(3))"
word: long-enough
start:
    - set:
          word: {write}
    - shell:
          command: "argv-recorder {{{{ word }}}}"
          no_error: true
---
Body.
"#
        ));
        document.whitelist("template argv-recorder {{ string }}\n");

        let outcome = document.run(&[]);

        assert!(!outcome.success, "{reason}: {}", outcome.stderr);
        assert!(outcome.names("argv-recorder {{ word }}"), "{reason}: {}", outcome.stderr);
        assert!(outcome.stderr.contains(if reason == "missing" { "parameters/missing" } else { "parameters/invalid-type" }), "{reason}: {}", outcome.stderr);
        assert!(!outcome.stderr.contains("Q7"), "{reason}: the value is never shown: {}", outcome.stderr);
        assert!(document.runs().is_empty(), "{reason}: nothing may run");
}

macro_rules! refused_values {
    ($( $name:ident: $write:literal => $reason:literal ),+ $(,)?) => {
        $(#[test]
        fn $name() {
            assert_refused_value($write, $reason);
        })+
    };
}

refused_values! {
    a_rejected_value_fails_the_event_whatever_no_error_says: "Q7" => "rejected",
    a_missing_value_fails_the_event_whatever_no_error_says: "null" => "missing",
}

const LIFECYCLE_LOOP_DOCUMENT: &str = r#"---
counter: 0
loop:
    until: "loop.count >= 3"
    action: increment(counter)
start:
    - shell: "argv-recorder start-{{ loop.count }}"
---
Counter is {{ counter }}
"#;

/// A lifecycle command approved by its shape runs on every iteration; one
/// approved as the first iteration's exact bytes is refused at the second,
/// because an exact approval never covers a template and the reverse.
#[test]
fn a_lifecycle_shape_approval_covers_three_iterations() {
    let shaped = Document::new(LIFECYCLE_LOOP_DOCUMENT);
    shaped.whitelist("template argv-recorder start-{{ string }}\n");
    let outcome = shaped.run(&[]);
    assert!(outcome.success, "{}", outcome.stderr);
    assert_eq!(shaped.runs(), vec![argv(&["start-1"]), argv(&["start-2"]), argv(&["start-3"])]);
}

#[test]
fn a_lifecycle_exact_approval_refuses_iteration_two() {
    let exact = Document::new(LIFECYCLE_LOOP_DOCUMENT);
    exact.whitelist("exact argv-recorder start-1\n");
    let outcome = exact.run(&[]);
    assert!(!outcome.success, "{}", outcome.stderr);
    assert!(outcome.names("argv-recorder start-2"), "{}", outcome.stderr);
    assert_eq!(exact.runs(), vec![argv(&["start-1"])]);
}

/// The filled command meets the built-in blacklist and the user's exclusions
/// after its approval is found: pre-flight approved the bytes the document
/// started with, then a `set` changed the value, and the `template` rule
/// cannot authorize the new fill the built-in blacklist refuses, nor one a
/// `!exact` entry names.
#[test]
fn the_builtin_blacklist_judges_the_filled_command_after_approval() {
    let builtin = Document::new(
        "---\nsub: status\nstart:\n    - set: { sub: reset }\n    - shell: { command: \"git {{ sub }}\", no_error: true }\n---\nBody.\n",
    );
    builtin.whitelist("template git {{ string }}\n");
    let outcome = builtin.run(&[]);
    assert!(!outcome.success, "{}", outcome.stderr);
    assert!(outcome.names("git {{ sub }}") && outcome.stderr.contains("shell/not-approved/rejected"), "{}", outcome.stderr);
}

#[test]
fn an_exclusion_judges_the_filled_command_after_approval() {
    let user = Document::new(
        "---\nword: allowed\nstart:\n    - set: { word: forbidden }\n    - shell: { command: \"argv-recorder {{ word }}\", no_error: true }\n---\nBody.\n",
    );
    user.whitelist("template argv-recorder {{ string }}\n!exact argv-recorder forbidden\n");
    let outcome = user.run(&[]);
    assert!(!outcome.success, "{}", outcome.stderr);
    assert!(outcome.names("argv-recorder {{ word }}") && outcome.stderr.contains("shell/not-approved/non-interactive"), "{}", outcome.stderr);
    assert!(user.runs().is_empty(), "an excluded fill never starts");
}

/// A program an interpreter would re-parse the arguments for is refused
/// before it starts, never run through a shell: a script without `#!` on
/// Unix, a batch file on Windows.
#[test]
fn an_interpreter_target_is_refused_before_it_starts() {
    let document = Document::new(
        "---\nword: value\nstart:\n    - shell: { command: \"interpreted {{ word }}\", no_error: true }\n---\nBody.\n",
    );
    let marker = document.fixture.cwd().join("interpreted-ran");
    #[cfg(unix)]
    crate::common::write_executable(
        &document.fixture.bin_dir().join("interpreted"),
        &format!("touch '{}'\n", marker.display()),
    );
    #[cfg(windows)]
    std::fs::write(
        document.fixture.bin_dir().join("interpreted.cmd"),
        format!("@echo off\r\ntype nul > \"{}\"\r\n", marker.display()),
    )
    .unwrap();
    document.whitelist("template interpreted {{ string }}\n");

    let outcome = document.run(&[]);

    assert!(!outcome.success, "{}", outcome.stderr);
    assert!(outcome.stderr.contains("shell/malformed"), "{}", outcome.stderr);
    assert!(!marker.exists(), "the interpreter target never ran");
}

#[test]
fn a_retry_reaudits_the_shape_and_reads_its_one_attempt_overlay() {
    let document = Document::new(
        r#"---
word: before
start:
    - shell: "argv-recorder {{ word }}"
failure:
    - retry:
          max_attempts: 1
          with:
              word: after
---
Body.
"#,
    );
    document.whitelist("template argv-recorder {{ string }}\n");

    let outcome = document.run_args(&["compose", "--goose", "doc.md"], Some("fail,ok"));

    assert!(outcome.success, "{}", outcome.stderr);
    assert_eq!(document.runs(), vec![argv(&["before"]), argv(&["after"])]);
    assert!(document.fixture.cwd().join("provider/launch-2.txt").exists());
    assert!(!document.fixture.cwd().join("provider/launch-3.txt").exists());
}

#[test]
fn an_inline_proxy_target_audits_its_shape_and_reads_the_overlay() {
    let document = Document::new(
        "---\nprompt: Router\nstart:\n    - proxy: { target: './target.md', with: { word: 'a b; c' } }\n---\nRouter.\n",
    );
    std::fs::write(
        document.fixture.cwd().join("target.md"),
        "---\nprompt: Target\nword: default\nstart:\n    - shell: \"argv-recorder {{ word }}\"\n---\nTarget.\n",
    )
    .unwrap();
    document.whitelist("template argv-recorder {{ string }}\n");

    let target = document.fixture.cwd().join("target.md");
    let output = document.fixture.command()
        .env(ARGV_RECORDER_FILE, &document.records)
        .env("PROVIDER_MARKER", document.fixture.cwd().join("launches.txt"))
        .env("FAKE_INLINE_DOCUMENT", &target)
        .args(["inline-compose", "--goose", "doc.md"])
        .output()
        .unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(document.runs(), vec![argv(&["a b; c"])]);
    assert!(std::fs::read_to_string(target).unwrap().contains("Agent-written body."));
}

const BROAD_SHAPE_WHITELIST: &str = "template argv-recorder {{ string }}\n";

fn broad_shape_source(minimum: u32) -> String {
    format!(
        "---\n$schema:\n    word: 'string(min({minimum}))'\nword: long-enough\nstart:\n    - set: {{ word: four }}\n    - shell: {{ command: \"argv-recorder {{{{ word }}}}\", no_error: true }}\n---\nBody.\n"
    )
}

#[test]
fn a_persisted_broad_shape_runs_while_the_owner_constraints_hold() {
    let document = Document::new(&broad_shape_source(3));
    document.whitelist(BROAD_SHAPE_WHITELIST);
    let first = document.run(&[]);
    assert!(first.success, "{}", first.stderr);
    assert_eq!(document.runs(), vec![argv(&["four"])]);
}

#[test]
fn a_persisted_broad_shape_keeps_the_current_owner_constraints() {
    let document = Document::new(&broad_shape_source(5));
    document.whitelist(BROAD_SHAPE_WHITELIST);
    let second = document.run(&[]);
    assert!(!second.success, "{}", second.stderr);
    assert!(second.stderr.contains("parameters/invalid-type"), "{}", second.stderr);
    assert!(document.runs().is_empty(), "the changed constraint blocks the spawn");
    // Claudine's first-run setup moved the inline block into its own file
    // and pointed `~/.darkmatter.yaml` at it.
    let reference = std::fs::read_to_string(document.fixture.home().join(".darkmatter.yaml")).unwrap();
    assert!(reference.contains("permissions: ~/.claudine/config.yaml"), "{reference}");
    let saved = std::fs::read_to_string(document.fixture.home().join(".claudine/config.yaml")).unwrap();
    assert!(saved.contains(BROAD_SHAPE_WHITELIST.trim()), "the rule is unchanged: {saved}");
}

#[test]
fn a_resume_reaudits_the_shape_after_the_document_changes() {
    let document = Document::new(
        r#"---
word: before
start:
    - shell: "argv-recorder {{ word }}"
success:
    - when: "word == 'before'"
      then:
          - set_frontmatter: ["doc.md", "word", "after"]
          - resume: continue
---
Body.
"#,
    );
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-codex"),
        document.fixture.bin_dir().join(format!("codex{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    document.whitelist("template argv-recorder {{ string }}\n");
    let provider = document.fixture.cwd().join("codex");

    let output = document.fixture.command()
        .env(ARGV_RECORDER_FILE, &document.records)
        .env("FAKE_CODEX_DIR", &provider)
        .args(["compose", "--codex", "doc.md"])
        .output()
        .unwrap();

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert_eq!(document.runs(), vec![argv(&["before"]), argv(&["after"])]);
    let resumed: Vec<String> = serde_json::from_str(
        &std::fs::read_to_string(provider.join("argv-2.json")).unwrap(),
    )
    .unwrap();
    assert!(resumed.iter().any(|arg| arg == "resume"), "{resumed:?}");
    assert!(!provider.join("argv-3.json").exists());
}

/// A resumed session is a new attempt: the failed first launch's `failure`
/// reads its own child, the resumed attempt's `start` reads no child yet, and
/// its `success` and `finalize` read the second child, each as the fake Codex
/// recorded its own process ID.
#[test]
fn a_resume_after_failure_reads_a_fresh_child() {
    let reads = |label: &str| format!("\"{label} agent={{{{ current.agent_pid }}}} none={{{{ current.agent_pid == null }}}}\"");
    let document = Document::new(&format!(
        "---\n\
start:\n    - append_line: [events.log, {}]\n\
failure:\n    - append_line: [events.log, {}]\n    - resume: continue\n\
success:\n    - append_line: [events.log, {}]\n\
finalize:\n    - append_line: [events.log, {}]\n\
---\n\
Body.\n",
        reads("start"),
        reads("failure"),
        reads("success"),
        reads("finalize"),
    ));
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-codex"),
        document.fixture.bin_dir().join(format!("codex{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    let provider = document.fixture.cwd().join("codex");

    let output = document.fixture.command()
        .env("FAKE_CODEX_DIR", &provider)
        .env("FAKE_CODEX_EXEC_PLAN", "fail,ok")
        .args(["compose", "--codex", "doc.md"])
        .output()
        .unwrap();

    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let resumed: Vec<String> = serde_json::from_str(&std::fs::read_to_string(provider.join("argv-2.json")).unwrap()).unwrap();
    assert!(resumed.iter().any(|arg| arg == "resume"), "{resumed:?}");
    let pid = |n: u32| std::fs::read_to_string(provider.join(format!("pid-{n}.txt"))).unwrap();
    let (first, second) = (pid(1), pid(2));
    assert_ne!(first, second);
    let events = std::fs::read_to_string(document.fixture.cwd().join("events.log")).unwrap();
    assert_eq!(
        events.lines().collect::<Vec<_>>(),
        [
            "start agent= none=true".to_string(),
            format!("failure agent={first} none=false"),
            "start agent= none=true".to_string(),
            format!("success agent={second} none=false"),
            format!("finalize agent={second} none=false"),
        ],
        "{stderr}"
    );
}


macro_rules! native_lifecycle_redirect_case {
    ($name:ident, $redirect:literal, $out:literal, $err:literal) => {
        #[test]
        fn $name() {
            let command = format!("argv-recorder {{{{ word }}}} {}", $redirect);
            let document = Document::new(&format!("---\nword: a b\nstart:\n  - shell: {}\n---\nPrompt.\n", serde_json::to_string(&command).unwrap()));
            document.whitelist(&format!("template argv-recorder {{{{ string }}}} {}\n", $redirect));
            let outcome = document.run_env(&["compose", "--goose", "doc.md"], None,
                &[("ARGV_RECORDER_STDOUT", "stdout-probe"), ("ARGV_RECORDER_STDERR", "stderr-probe")]);
            assert!(outcome.success, "{}", outcome.stderr);
            assert_eq!(outcome.stdout.contains("stderr-probe"), $out, "{} / {}", outcome.stdout, outcome.stderr);
            assert_eq!(outcome.stderr.contains("stdout-probe"), $err, "{} / {}", outcome.stdout, outcome.stderr);
            assert!(!outcome.stdout.contains("stdout-probe"));
            assert!(!outcome.stderr.contains("stderr-probe"));
            assert_eq!(document.runs(), vec![argv(&["a b"])]);
            assert!(!document.fixture.audio_spool().exists());
        }
    };
}

native_lifecycle_redirect_case!(native_lifecycle_merge_then_null_keeps_the_original_stdout_destination, "2>&1 > /dev/null", true, false);
native_lifecycle_redirect_case!(native_lifecycle_route_then_null_keeps_the_original_stderr_destination, ">&2 2> /dev/null", false, true);

/// The document both quoted-empty tests run. Its authored empty word is the
/// host shell's: exact bytes run through `sh -c` on Unix but `cmd.exe` on
/// native Windows, which has no single quotes and would pass `''` through
/// as two characters. Both spellings share the exact key `""`.
fn quoted_empty_lifecycle() -> String {
    // YAML double-quoted: `\"\"` is the command text `""`.
    let empty = if cfg!(windows) { r#"\"\""# } else { "''" };
    r#"---
commit_message: ""
start:
    - shell: "argv-recorder -m \"{{ commit_message }}\" -s EMPTY"
---
Body.
"#
    .replace("EMPTY", empty)
}

/// A lifecycle `shell` with a quoted empty word, authored or a quoted hole
/// filled with an empty string, runs as resolved bytes with each one an
/// empty argument, approved by the key that spells them `""`.
#[test]
fn a_lifecycle_exact_key_keeps_a_quoted_empty_argument() {
    let document = Document::new(&quoted_empty_lifecycle());
    document.whitelist("exact argv-recorder -m \"\" -s \"\"\n");

    let outcome = document.run(&[]);

    assert!(outcome.success, "{}", outcome.stderr);
    assert_eq!(document.runs(), vec![argv(&["-m", "", "-s", ""])]);
}

/// The key without the empty arguments names other bytes: pre-flight refuses,
/// showing the exact command with its empty arguments, and nothing runs.
#[test]
fn a_lifecycle_exact_key_without_the_empty_argument_approves_nothing() {
    let document = Document::new(&quoted_empty_lifecycle());
    document.whitelist("exact argv-recorder -m -s\n");

    let outcome = document.run(&[]);

    assert!(!outcome.success, "{}", outcome.stderr);
    assert!(outcome.names(r#"argv-recorder -m "" -s """#), "{}", outcome.stderr);
    assert!(document.runs().is_empty());
}

// ============================================================================
// A `yolo: true` source passes its provider bypass request, never a shell grant
// ============================================================================

/// A source that requests the provider bypass and hands off to a target that
/// says nothing about it. The target alone authors a shell command, and its
/// body composes only when its launch binds `YOLO=true`.
const YOLO_PROXY_SOURCE: &str = "---\nyolo: true\nstart:\n    - proxy: ./target.md\n---\nSource.\n";
const YOLO_PROXY_TARGET: &str =
    "---\nstart:\n    - shell: argv-recorder target-only\n---\n::block when=\"env.YOLO == 'true'\"\nTarget.\n::end-block\n";

impl Document {
    /// [`YOLO_PROXY_SOURCE`] as `doc.md` beside [`YOLO_PROXY_TARGET`].
    fn yolo_proxy() -> Self {
        let document = Self::new(YOLO_PROXY_SOURCE);
        std::fs::write(document.fixture.cwd().join("target.md"), YOLO_PROXY_TARGET).unwrap();
        document
    }

    /// Runs `compose --goose doc.md`, recording each launch's `GOOSE_MODE`.
    fn run_recording_modes(&self) -> Outcome {
        let log = self.mode_log().display().to_string();
        self.run_env(&["compose", "--goose", "doc.md"], None, &[("FAKE_GOOSE_MODE_LOG", log.as_str())])
    }

    fn mode_log(&self) -> PathBuf {
        self.fixture.cwd().join("goose-modes.log")
    }

    /// The `GOOSE_MODE` of every fake Goose launch, in order.
    fn modes(&self) -> Vec<String> {
        std::fs::read_to_string(self.mode_log()).unwrap_or_default().lines().map(str::to_owned).collect()
    }

    /// Installs the fake Codex and returns the directory it records into.
    fn with_codex(&self) -> PathBuf {
        std::fs::copy(
            biscuit_test_harness::bin_exe!("claudine-fake-codex"),
            self.fixture.bin_dir().join(format!("codex{}", std::env::consts::EXE_SUFFIX)),
        )
        .expect("the fake Codex is built with `test-fixtures`");
        self.fixture.cwd().join("codex")
    }

    /// Runs `compose --codex doc.md`.
    fn run_codex(&self, provider: &std::path::Path) -> std::process::Output {
        self.fixture.command().env("FAKE_CODEX_DIR", provider).args(["compose", "--codex", "doc.md"]).output().unwrap()
    }
}

/// What the fake Codex recorded of its `n`th launch (1-based): its argv and,
/// for a managed app-server launch, the JSON-RPC messages it read.
fn codex_launch(provider: &std::path::Path, n: u32) -> Option<String> {
    let argv = std::fs::read_to_string(provider.join(format!("argv-{n}.json"))).ok()?;
    let messages = std::fs::read_to_string(provider.join(format!("messages-{n}.jsonl"))).unwrap_or_default();
    Some(format!("{argv}\n{messages}"))
}

/// Whether a recorded launch requested the bypass. Outside a Git repository
/// only the bypass moves a structured run from `codex exec` onto the managed
/// app-server, which carries it as the thread's `danger-full-access` sandbox.
fn codex_bypassed(launch: &str) -> bool {
    launch.contains("--dangerously-bypass-approvals-and-sandbox") || launch.contains("danger-full-access")
}

/// Whether a recorded launch resumed a session (`exec resume` or
/// `thread/resume`) rather than opening one.
fn codex_resumed(launch: &str) -> bool {
    launch.contains("\"resume\"") || launch.contains("thread/resume")
}

/// The proxy target inherits the source's bypass request (its launch runs in
/// Goose's `auto` mode and composes `YOLO=true`), and its own shell command
/// runs because a saved rule approves it, not because of the request.
#[test]
fn a_yolo_source_passes_the_bypass_to_a_proxy_target_whose_shell_a_rule_approves() {
    let document = Document::yolo_proxy();
    document.whitelist("exact argv-recorder target-only\n");

    let outcome = document.run_recording_modes();

    assert!(outcome.success, "{}", outcome.stderr);
    assert_eq!(document.runs(), vec![argv(&["target-only"])]);
    assert_eq!(document.modes(), ["auto"], "one launch, the target's, with the bypass applied");
}

/// The same handoff without the saved rule: the inherited bypass request
/// approves nothing, so the target's command and its launch never happen.
#[test]
fn a_yolo_source_does_not_approve_a_proxy_targets_shell() {
    let document = Document::yolo_proxy();

    let outcome = document.run_recording_modes();

    assert!(!outcome.success, "{}", outcome.stderr);
    assert!(outcome.stderr.contains("shell/not-approved"), "{}", outcome.stderr);
    assert!(outcome.names("argv-recorder target-only"), "{}", outcome.stderr);
    assert!(document.runs().is_empty(), "the refused command never ran");
    assert!(document.modes().is_empty(), "no provider launched: {:?}", document.modes());
}

/// The errors and `not checked` rows of a `--dry-run --json` envelope.
fn dry_errors(output: &std::process::Output) -> (Option<i32>, Vec<String>) {
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: serde_json::Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    let codes = envelope["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["severity"] == "error" || row["code"] == "dm.check.not_checked")
        .map(|row| row["code"].as_str().unwrap_or_default().to_owned())
        .collect();
    (output.status.code(), codes)
}

/// A dry run never follows the runtime handoff, so each active document is
/// previewed directly: the source with its own `yolo: true`, and the target
/// with the value it inherits supplied as a setter. Both predict the live
/// `YOLO=true`; the target without the value predicts the empty body the
/// live run would refuse. Nothing runs or launches.
#[test]
fn previewing_each_proxy_document_directly_predicts_the_inherited_bypass() {
    let document = Document::yolo_proxy();
    document.whitelist("exact argv-recorder target-only\n");
    let preview = |args: &[&str]| {
        let output = document
            .fixture
            .command()
            .env(ARGV_RECORDER_FILE, &document.records)
            .env("FAKE_GOOSE_MODE_LOG", document.mode_log())
            .args(args)
            .args(["--dry-run", "--json"])
            .output()
            .unwrap();
        dry_errors(&output)
    };

    assert_eq!(preview(&["compose", "--goose", "doc.md"]), (Some(0), vec![]));
    assert_eq!(preview(&["compose", "--goose", "target.md", "yolo=true"]), (Some(0), vec![]));
    assert_eq!(preview(&["compose", "--goose", "target.md"]), (Some(2), vec!["body/empty".to_owned()]));
    assert!(document.runs().is_empty() && document.modes().is_empty(), "a dry run has no effects");
}

/// A retry rereads the document, so an edited `yolo:` decides the next
/// launch: the first launch requested the bypass, the retried one does not.
#[test]
fn a_retry_rereads_an_edited_yolo_setting() {
    let document = Document::new(
        "---\nyolo: true\npass: first\nsuccess:\n    - when: \"pass == 'first'\"\n      then:\n          - set_frontmatter: [\"doc.md\", \"pass\", \"second\"]\n          - set_frontmatter: [\"doc.md\", \"yolo\", false]\n          - retry:\n                max_attempts: 1\n---\nBody.\n",
    );
    let provider = document.with_codex();

    let output = document.run_codex(&provider);

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let (first, retried) = (codex_launch(&provider, 1).unwrap(), codex_launch(&provider, 2).unwrap());
    assert!(codex_bypassed(&first), "{first}");
    assert!(!codex_bypassed(&retried), "{retried}");
    assert!(!codex_resumed(&retried), "a retry opens a fresh session: {retried}");
    assert!(codex_launch(&provider, 3).is_none());
}

/// A proxy target that authors no `yolo:` resumes its session with the
/// bypass it inherited: the resume reads the target's effective setting,
/// which matches the opener, not its absent authored one.
#[test]
fn a_compatible_resume_keeps_an_inherited_bypass() {
    let document = Document::new(YOLO_PROXY_SOURCE);
    std::fs::write(document.fixture.cwd().join("target.md"), resuming_target("")).unwrap();
    let provider = document.with_codex();

    let output = document.run_codex(&provider);

    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let (opener, resumed) = (codex_launch(&provider, 1).unwrap(), codex_launch(&provider, 2).unwrap());
    assert!(codex_bypassed(&opener) && !codex_resumed(&opener), "{opener}");
    assert!(codex_bypassed(&resumed) && codex_resumed(&resumed), "{resumed}");
    assert!(codex_launch(&provider, 3).is_none());
}

/// A proxy target whose first `success` edits itself (and with `edit`, more)
/// and then resumes once.
fn resuming_target(edit: &str) -> String {
    format!(
        "---\npass: first\nsuccess:\n    - when: \"pass == 'first'\"\n      then:\n          - set_frontmatter: [\"target.md\", \"pass\", \"second\"]\n{edit}          - resume: continue\n---\nTarget.\n"
    )
}

/// The target authoring `yolo: false` before its resume outranks the value it
/// inherited, which changes the session's effective permission: the resume
/// is refused before a second provider starts.
#[test]
fn a_resume_whose_effective_bypass_changed_is_refused_before_a_second_launch() {
    let document = Document::new(YOLO_PROXY_SOURCE);
    let edit = "          - set_frontmatter: [\"target.md\", \"yolo\", false]\n";
    let failure = "failure:\n    - append_line: [failures.log, \"{{ err.code }} {{ as_json(err.detail.changed) }}\"]\n---";
    let target = resuming_target(edit).replacen("---\nTarget.", &format!("{failure}\nTarget."), 1);
    std::fs::write(document.fixture.cwd().join("target.md"), target).unwrap();
    let provider = document.with_codex();

    let output = document.run_codex(&provider);

    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(!output.status.success(), "{stderr}");
    let failures = std::fs::read_to_string(document.fixture.cwd().join("failures.log")).unwrap_or_default();
    let refusal = failures.lines().find(|line| line.starts_with("lifecycle/not-allowed/resume "));
    assert!(refusal.is_some_and(|line| line.contains("\"permission_mode\"")), "{failures}\n{stderr}");
    assert!(codex_bypassed(&codex_launch(&provider, 1).unwrap()));
    assert!(codex_launch(&provider, 2).is_none(), "the refused resume launched nothing: {stderr}");
}

// ============================================================================
// A lifecycle `shell` call runs its approval-time bytes, approved exactly
// ============================================================================

const SHELL_CALL_DOCUMENT: &str = r#"---
x: hello
start:
    - "shell('argv-recorder call ' + x)"
---
Body.
"#;

/// A `shell` call resolves once, at approval, to bytes an exact rule
/// approves, and those bytes run.
#[test]
fn lifecycle_call_form_a_shell_call_runs_its_exactly_approved_bytes() {
    let document = Document::new(SHELL_CALL_DOCUMENT);
    document.whitelist("exact argv-recorder call hello\n");

    let outcome = document.run(&[]);

    assert!(outcome.success, "{}", outcome.stderr);
    assert_eq!(document.runs(), vec![argv(&["call", "hello"])]);
}

/// A shape covering the call's text never approves a call: pre-flight
/// refuses naming its bytes, and nothing runs.
#[test]
fn lifecycle_call_form_a_shape_rule_does_not_approve_a_shell_call() {
    let document = Document::new(SHELL_CALL_DOCUMENT);
    document.whitelist("template argv-recorder call {{ string }}\n");

    let outcome = document.run(&[]);

    assert!(!outcome.success, "{}", outcome.stderr);
    assert!(outcome.names("argv-recorder call hello"), "{}", outcome.stderr);
    assert!(document.runs().is_empty());
}
