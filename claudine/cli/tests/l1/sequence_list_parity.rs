//! Sequence parity for authored lists through the real `claudine sequence`
//! invocation path (`2026-11-26-list-documents`, Phase 4 "Verify sequence
//! parity"): a Markdown sequence reading a whole `kind: list` file renders
//! its rows with the caller's setter and its root `initialize` writes, as
//! the library renders them (`claudine/lib/tests/l1/sequence_list_parity.rs`),
//! and a list's typed requirement failure reaches the document's `blocked`
//! handler with its original code and detail.
//!
//! Every run uses the compiled `claudine-fake-goose`, which records each
//! launch's prompt; no real provider starts.

// The fake provider is a `test-fixtures` binary.
#![cfg(feature = "test-fixtures")]

use std::fs;
use std::path::{Path, PathBuf};

use crate::common;
use common::{CliProcessFixture, strip_ansi};

/// The compiled fake Goose as the fixture's `goose`.
fn install_goose(workspace: &CliProcessFixture) {
    let goose = workspace.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX));
    if !goose.exists() {
        fs::copy(biscuit_test_harness::bin_exe!("claudine-fake-goose"), &goose)
            .expect("the fake provider is built with `test-fixtures`");
    }
}

fn write(workspace: &CliProcessFixture, name: &str, body: &str) -> PathBuf {
    let path = workspace.cwd().join(name);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(&path, body).unwrap();
    path
}

/// A real run of `claudine sequence --goose` on `file` with `extra_args`:
/// whether it succeeded, its stderr, and each launch's prompt in order.
fn run(workspace: &CliProcessFixture, file: &Path, extra_args: &[&str]) -> (bool, String, Vec<String>) {
    install_goose(workspace);
    let launches = workspace.home().join("fake-goose");
    let output = workspace
        .command()
        .env("FAKE_DIR", &launches)
        .args(["sequence", "--goose", "--yolo", "--silent"])
        .args(extra_args)
        .arg(file)
        .output()
        .unwrap();
    assert!(!workspace.audio_spool().exists());
    let prompts = (1..).map_while(|n| fs::read_to_string(launches.join(format!("launch-{n}.txt"))).ok()).collect();
    (output.status.success(), strip_ansi(&String::from_utf8_lossy(&output.stderr)), prompts)
}

/// The `Step …` line of each launch's prompt, `Step ` and the final `.`
/// removed.
fn step_lines(prompts: &[String]) -> Vec<String> {
    prompts
        .iter()
        .flat_map(|prompt| prompt.lines())
        .map(str::trim)
        .filter(|line| line.starts_with("Step "))
        .map(|line| line.trim_start_matches("Step ").trim_end_matches('.').to_string())
        .collect()
}

/// A Markdown sequence reading a whole `kind: list` file: each row's
/// template defaults read the caller's setter (`team`, over the authored
/// value) and what the root's `initialize` wrote (`shift`, over the
/// authored `day`; the default is named `on_shift` because a default that
/// names itself reads itself as unset), ordered
/// defaults build on one another, an explicit `null` stays, and IDs avoid
/// collisions, exactly as the library's parity tests render the same
/// roster.
#[test]
fn a_whole_list_renders_with_the_callers_setter_and_initialize_writes() {
    let workspace = CliProcessFixture::named("sequence-list-parity");
    write(
        &workspace,
        "lists/roster.yaml",
        "kind: list\ntemplate:\n    slug: \"{{ kebab_case(name) }}\"\n    file: \"{{ slug }}.md\"\n    note: filled\n    crew: \"{{ team }}\"\n    on_shift: \"{{ shift }}\"\nlist:\n    - Alpha One\n    - name: a\n      note: null\n    - name: a-2\n      slug: own\n    - a\n",
    );
    let root = write(
        &workspace,
        "flow.md",
        "---\nteam: nobody\nshift: day\ninitialize:\n  - set:\n      shift: night\nsequence: ./lists/roster.yaml\n---\nStep {{ seq.name }}|{{ seq.id }}|{{ seq.index }}/{{ seq.count }}|{{ seq.slug }}|{{ seq.file }}|{{ seq.note == null ? 'null' : seq.note }}|{{ seq.crew }}|{{ seq.on_shift }}.\n",
    );

    let (success, stderr, prompts) = run(&workspace, &root, &["team=core"]);

    assert!(success, "stderr:\n{stderr}");
    assert_eq!(
        step_lines(&prompts),
        [
            "Alpha One|alpha-one|1/4|alpha-one|alpha-one.md|filled|core|night",
            "a|a|2/4|a|a.md|null|core|night",
            "a-2|a-2|3/4|own|own.md|filled|core|night",
            "a|a-3|4/4|a|a.md|filled|core|night",
        ],
        "stderr:\n{stderr}"
    );
}

/// A list's caller requirement the run does not supply is the typed
/// `dm.list.requirement`. The list is rendered before any task starts, so
/// the root's `blocked` handler, the reachable failure event there, selects
/// it by code and reads its original detail (the property, the reason, the
/// calling document, and the list source); `failure` does not run and no
/// step launches.
#[test]
fn a_list_requirement_reaches_the_blocked_handler_with_its_code_and_detail() {
    let workspace = CliProcessFixture::named("sequence-list-parity");
    write(&workspace, "lists/roster.yaml", "kind: list\n$schema:\n    research_prompt: string(required)\nlist: [a]\n");
    let root = write(
        &workspace,
        "flow.md",
        "---\nsequence: ./lists/roster.yaml\nblocked:\n  - when: \"err.code == 'dm.list.requirement'\"\n    then:\n      - append_line: [handled.txt, \"{{ err.code }}|{{ err.detail.key }}|{{ err.detail.property }}|{{ err.detail.reason }}|{{ err.detail.document }}|{{ err.detail.source }}\"]\nfailure:\n  - append_line: [handled.txt, \"failure ran\"]\n---\nStep {{ seq.name }}.\n",
    );

    let (success, stderr, prompts) = run(&workspace, &root, &[]);

    assert!(!success, "the requirement fails the run");
    assert!(prompts.is_empty(), "no step launched: {prompts:?}");
    let handled = fs::read_to_string(workspace.cwd().join("handled.txt"))
        .unwrap_or_else(|error| panic!("the handler ran ({error}); stderr:\n{stderr}"));
    let lines: Vec<&str> = handled.lines().collect();
    let [line] = lines.as_slice() else { panic!("one handler line: {handled}") };
    let fields: Vec<&str> = line.split('|').collect();
    assert_eq!(fields[..4], ["dm.list.requirement", "research_prompt", "/$schema/research_prompt", "missing"], "{handled}");
    assert_eq!(Path::new(fields[4]).file_name().and_then(|name| name.to_str()), Some("flow.md"), "{handled}");
    let source = Path::new(fields[5]);
    assert_eq!(source.file_name().and_then(|name| name.to_str()), Some("roster.yaml"), "{handled}");
    assert_eq!(source.parent().and_then(Path::file_name).and_then(|name| name.to_str()), Some("lists"), "{handled}");
}
