//! Level 2 real-terminal capture for the invalid-file-reference report.
//!
//! Drives `claudine compose` through a real tmux pane against a prompt whose
//! `iteration` frontmatter key references a MISSING file through
//! `frontmatter(spec, 'review_iterations')`. A present-but-unresolvable file
//! reference is authoring-fatal (real-errors ratified decision), so composition
//! aborts before the provider launches and renders the cause-driven report.
//!
//! Checks the classified missing-file heading, receiving `iteration` key, and
//! focused source line and caret. The capture also checks its OSC 8 location,
//! styling, actual nearby file candidates, and that the provider never launches.
//!
//! This mirrors the Darkmatter `md compose` capture
//! (`darkmatter/cli/tests/level2/level2_errors.rs`) so the same failure renders
//! identically through both binaries, per the real-errors spec.

#[allow(deprecated)]
use assert_cmd::cargo::cargo_bin;
use biscuit_test_harness::tmux::TmuxHarness;
use biscuit_test_harness::{CapturedFrame, TerminalHarness};
use serial_test::serial;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use test_toolkit::{Backend, Level, require_level};

use crate::common;
use common::{
    TestWorkspace, assert_row_is_styled, augmented_path, clear_no_color, write_executable,
};

// `iteration` evaluates `frontmatter(spec, …)` against a file that does not
// exist; the present-but-unresolvable reference is authoring-fatal. The excerpt
// marks the receiving `iteration` line and shows its neighbors unmarked.
// Top-level keys (not nested under `$schema`) are used because `$schema` values
// are type specifications, not interpolation expressions.
const INVALID_FILE_REFERENCE_DOC: &str = "\
---
agent: \"codex\"
spec: \"does-not-exist-spec.md\"
iteration: \"{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec, 'review_iterations') : 1 }}\"
---
# Body
";

// Same authoring-fatal reference shape as INVALID_FILE_REFERENCE_DOC, but `spec`
// points at `spec.md` and a near-miss sibling `specs.md` is written on disk next
// to the prompt. The reference (`spec.md`) is one edit from `specs.md`, well
// within the file-suggestion threshold, so the rendered report appends a
// "Did you mean?" section naming the real candidate. This exercises the
// suggestion path at Level 2 — the no-sibling fixture above uses a name with no
// near-miss neighbor, so the live "did you mean" output is not asserted there.
const INVALID_FILE_REFERENCE_WITH_SIBLING_DOC: &str = "\
---
agent: \"codex\"
spec: \"spec.md\"
iteration: \"{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec, 'review_iterations') : 1 }}\"
---
# Body
";

// Real on-disk near-miss sibling for the reference `spec.md` above. Levenshtein
// distance 1 (`spec.md` → `specs.md`), so it is guaranteed to be suggested.
const SIBLING_CANDIDATE_NAME: &str = "specs.md";

// Stale-directory reference fixture (the motivating real-errors case): the
// prompt references `features/2026-06-21-opencode-log-fix/spec.md`, but the
// real sibling under the nearest existing ancestor (`features/`) is
// `features/2026-06-28-real-errors/spec.md`. The render-time suggestion logic
// walks up from the missing parent to `features/`, enumerates sibling
// directories, requires `spec.md` to exist inside a candidate, and ranks by
// directory-name similarity — so the rendered report should append a
// "Did you mean?" section naming the relative path `2026-06-28-real-errors/spec.md`.
const STALE_DIRECTORY_REFERENCE_DOC: &str = "\
---
agent: \"codex\"
spec: \"features/2026-06-21-opencode-log-fix/spec.md\"
iteration: \"{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec, 'review_iterations') : 1 }}\"
---
# Body
";

// Real on-disk sibling (relative to the workspace root) for the stale-directory
// reference above. The dated folder name is dissimilar enough from the missing
// segment that the strict filename gate would reject it; leaf-existence
// (`spec.md` inside the folder) is the quality signal that lets the suggestion
// through.
const STALE_DIRECTORY_FIXTURE_REL: &str = "features/2026-06-28-real-errors/spec.md";

// Rendered form of the suggestion (relative to the nearest existing ancestor).
const STALE_DIRECTORY_SUGGESTION: &str = "2026-06-28-real-errors/spec.md";

// Same top-level failing interpolation (`iteration` referencing `spec`), but the
// document ALSO declares a `$schema:` block typing `spec`/`iteration`. Frontmatter
// interpolation runs BEFORE schema validation in the compose pipeline, so the
// top-level `iteration` reference fails with the file-reference error first — the
// `$schema:` type specs never get a chance to raise a competing schema error.
// The excerpt stays the marked `iteration` line and its neighbors; the
// `$schema:` key, more than two lines above, is not shown.
const INVALID_FILE_REFERENCE_WITH_SCHEMA_DOC: &str = "\
---
agent: \"codex\"
$schema:
    spec: 'string(required)'
    iteration: 'string(required)'
spec: \"does-not-exist-spec.md\"
iteration: \"{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec, 'review_iterations') : 1 }}\"
---
# Body
";

struct Staged {
    workspace: TestWorkspace,
    bin_dir: PathBuf,
    doc: PathBuf,
    launch_count: PathBuf,
}

/// Stage a workspace whose prompt holds `doc_body`, named `doc_name`.
///
/// When `sibling` is `Some((name, body))`, that file is also written next to the
/// prompt so the render-time "Did you mean?" similarity search (which scans the
/// prompt's directory) can find the near-miss candidate.
fn stage_with(
    name: &str,
    doc_name: &str,
    doc_body: &str,
    sibling: Option<(&str, &str)>,
) -> Staged {
    let workspace = TestWorkspace::named(name);
    let bin_dir = workspace.path().join("bin");
    fs::create_dir_all(&bin_dir).unwrap();

    let claudine_dir = workspace.path().join(".claudine");
    fs::create_dir_all(&claudine_dir).unwrap();
    fs::write(claudine_dir.join("config.yaml"), "{}").unwrap();

    let launch_count = workspace.path().join("provider-launched.txt");
    write_provider_stub(&bin_dir);

    let doc = workspace.path().join(doc_name);
    fs::write(&doc, doc_body).unwrap();

    if let Some((sibling_name, sibling_body)) = sibling {
        fs::write(workspace.path().join(sibling_name), sibling_body).unwrap();
    }

    Staged {
        workspace,
        bin_dir,
        doc,
        launch_count,
    }
}

fn stage(name: &str) -> Staged {
    stage_with(name, "plan.md", INVALID_FILE_REFERENCE_DOC, None)
}

/// Like [`stage_with`] but stages multiple sibling files at arbitrary paths
/// relative to the workspace root (creating parent directories as needed) and
/// no top-level sibling. Used to exercise the stale-directory "Did you mean?"
/// suggestion path, which walks up from a missing parent directory to the
/// nearest existing ancestor — so nested sibling fixtures must exist on disk
/// during the capture.
fn stage_with_nested_siblings(
    name: &str,
    doc_name: &str,
    doc_body: &str,
    siblings: &[(&str, &str)],
) -> Staged {
    let staged = stage_with(name, doc_name, doc_body, None);
    for (rel, body) in siblings {
        let target = staged.workspace.path().join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&target, body).unwrap();
    }
    staged
}

fn write_provider_stub(bin_dir: &Path) {
    let script = "#!/bin/sh\nprintf launched >> \"$CLAUDINE_PROVIDER_LAUNCH_COUNT\"\nexit 0\n";
    write_executable(&bin_dir.join("goose"), script);
}

fn wait_for_pane_marker(
    harness: &mut TmuxHarness,
    marker: &str,
    deadline: Duration,
) -> CapturedFrame {
    let stop = Instant::now() + deadline;
    loop {
        let frame = harness.capture().expect("capture pane");
        if frame.plain.contains(marker) {
            return frame;
        }
        if Instant::now() >= stop {
            panic!(
                "marker {marker:?} did not appear within {deadline:?}.\nplain:\n{}",
                frame.plain
            );
        }
        harness.settle();
    }
}

fn capture_command(harness: &mut TmuxHarness, staged: &Staged) -> CapturedFrame {
    // This fixture runs under `FORCE_COLOR=1`, which an ambient `NO_COLOR` would
    // out-vote — see `common::clear_no_color`.
    clear_no_color(harness);

    let claudine = cargo_bin("claudine").display().to_string();
    let home = staged.workspace.path().to_string_lossy().into_owned();
    let path = augmented_path(&staged.bin_dir);
    let path = path.to_string_lossy().into_owned();
    let launch_count = staged.launch_count.to_string_lossy().into_owned();

    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(harness);

    harness
        .send_text(format!("cd {}\n", staged.workspace.path().display()).as_bytes())
        .expect("cd into workspace");
    let _ = biscuit_test_harness::wait_for_prompt(harness);

    let cmd = format!("{claudine} compose --goose {}", staged.doc.display());
    harness
        .send_command_with_env(
            &cmd,
            &[
                ("HOME", home.as_str()),
                ("PATH", path.as_str()),
                ("FORCE_COLOR", "1"),
                ("COLUMNS", "100"),
                ("CLAUDINE_PROVIDER_LAUNCH_COUNT", launch_count.as_str()),
            ],
        )
        .expect("send claudine command");

    wait_for_pane_marker(harness, "No file exists at", Duration::from_secs(15));
    let frame = biscuit_test_harness::capture_settled(harness).expect("settled reference report");
    assert!(frame.plain.contains("(transclude/missing-file)"), "{}", frame.plain);
    frame
}

/// The excerpt marks exactly the `iteration` line, puts its one caret under the
/// proven column (the expression's `{{`), and carries no line-number gutter.
fn assert_only_the_proven_line_is_marked(plain: &str) {
    let body: Vec<&str> = plain.lines().filter_map(|line| line.trim_start().strip_prefix("┃")).collect();
    let marked: Vec<&str> = body.iter().copied().filter(|line| line.trim_start().starts_with('▶')).collect();
    let [marked] = marked.as_slice() else { panic!("exactly one marked line, got {marked:?}:\n{plain}") };
    assert!(marked.trim_start().starts_with("▶ iteration:"), "the proven receiving line is the marked one:\n{plain}");
    let carets: Vec<&str> = body.iter().copied().filter(|line| line.trim() == "^").collect();
    let [caret] = carets.as_slice() else { panic!("exactly one caret, got {carets:?}:\n{plain}") };
    let column = |line: &str, needle: &str| line.find(needle).map(|byte| line[..byte].chars().count());
    assert_eq!(column(caret, "^"), column(marked, "{{"), "the caret sits under the proven column:\n{plain}");
    assert!(!plain.contains('│'), "an excerpt has no line-number gutter:\n{plain}");
}

#[test]
#[serial(level2_terminal)]
fn level2_invalid_file_reference_renders_headline_excerpt_and_osc8_link_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage("claudine-invalid-file-ref-l2");
    let frame = capture_command(&mut harness, &staged);

    // The body states the missing file.
    assert!(
        frame.plain.contains("No file exists at"),
        "expected the missing-file sentence in the entry body. plain:\n{}",
        frame.plain
    );

    // Names the receiving frontmatter key (the bare key appears in the scope
    // sentence, e.g. "The iteration frontmatter property").
    assert!(
        frame.plain.contains("iteration"),
        "invalid-file-reference report missing the receiving key 'iteration'.\nplain:\n{}",
        frame.plain
    );

    assert!(frame.plain.contains("■ Error: Missing File for Transclusion: does-not-exist-spec.md (transclude/missing-file)"), "{}", frame.plain);
    assert!(frame.plain.contains("plan.md:4:13"), "the proven receiving line and column: {}", frame.plain);
    assert_only_the_proven_line_is_marked(&frame.plain);
    assert!(frame.plain.contains("┃   spec: \"does-not-exist-spec.md\""), "the neighboring line is context: {}", frame.plain);

    // OSC8 hyperlink to the prompt file. macOS aliases `/var` to `/private/var`;
    // the binary embeds whichever spelling reaches it, so accept either form.
    let canonical = staged.doc.canonicalize().expect("canonicalize prompt path");
    let canonical_url = format!("file://{}", canonical.to_string_lossy());
    let aliased_url = canonical_url.replacen("file:///private", "file://", 1);
    let osc8_canonical = format!("\x1b]8;;{}", canonical_url);
    let osc8_aliased = format!("\x1b]8;;{}", aliased_url);
    assert!(
        frame.raw.contains(&osc8_canonical) || frame.raw.contains(&osc8_aliased),
        "expected OSC8 hyperlink for {canonical_url} (or aliased {aliased_url}).\nraw:\n{}",
        frame.raw
    );
    assert!(
        frame.plain.contains("plan.md"),
        "expected the linked prompt filename in plain text.\nplain:\n{}",
        frame.plain
    );

    assert_row_is_styled(
        &frame.raw,
        "■ Error",
        "invalid-file-reference report",
    );
    assert!(
        !staged.launch_count.exists(),
        "invalid file reference should fail before provider launch"
    );
}

/// Level 2 capture for the file-reference "Did you mean?" suggestion path: drives
/// `claudine compose` against a fixture that references a missing `spec.md` while a
/// real near-miss sibling (`specs.md`) sits next to the prompt, captures the live
/// pane, and verifies the rendered report appends the suggestions section naming
/// the candidate. Mirrors the Darkmatter
/// `level2_invalid_file_reference_renders_did_you_mean_suggestion` capture so the
/// suggestion text is proven identical through both binaries.
#[test]
#[serial(level2_terminal)]
fn level2_invalid_file_reference_renders_did_you_mean_suggestion_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage_with(
        "claudine-invalid-file-ref-suggest-l2",
        "plan.md",
        INVALID_FILE_REFERENCE_WITH_SIBLING_DOC,
        Some((SIBLING_CANDIDATE_NAME, "siblings: []\n")),
    );
    let frame = capture_command(&mut harness, &staged);

    // The suggestion accompanies the same root-cause verdict.
    assert!(
        frame.plain.contains("No file exists at"),
        "expected the missing-file sentence in the entry body.\nplain:\n{}",
        frame.plain
    );

    assert!(
        frame.plain.contains(&format!("did you mean: {SIBLING_CANDIDATE_NAME}")),
        "expected the candidate filename {SIBLING_CANDIDATE_NAME:?} in the suggestions.\nplain:\n{}",
        frame.plain
    );

    assert_row_is_styled(&frame.raw, "■ Error", "suggestion report");
    assert!(
        !staged.launch_count.exists(),
        "invalid file reference should fail before provider launch"
    );
}

/// Level 2 capture for the file-reference "Did you mean?" suggestion on the
/// STALE-DIRECTORY shape: drives `claudine compose` against a fixture whose
/// `spec:` references `features/2026-06-21-opencode-log-fix/spec.md` (a stale
/// dated directory) while the real sibling `features/2026-06-28-real-errors/spec.md`
/// lives under the nearest existing ancestor (`features/`). Captures the live
/// tmux pane and verifies the rendered report appends a "Did you mean?" section
/// naming the suggested relative path `2026-06-28-real-errors/spec.md`. Mirrors
/// the Darkmatter `level2_stale_directory_reference_renders_did_you_mean_suggestion`
/// capture so the suggestion is proven identical through both binaries
/// (real-errors spec requirement).
#[test]
#[serial(level2_terminal)]
fn level2_stale_directory_reference_renders_did_you_mean_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage_with_nested_siblings(
        "claudine-stale-dir-ref-l2",
        "plan.md",
        STALE_DIRECTORY_REFERENCE_DOC,
        &[(STALE_DIRECTORY_FIXTURE_REL, "siblings: []\n")],
    );
    let frame = capture_command(&mut harness, &staged);

    // The suggestion accompanies the same root-cause verdict.
    assert!(
        frame.plain.contains("No file exists at"),
        "expected the missing-file sentence in the entry body.\nplain:\n{}",
        frame.plain
    );

    assert!(
        frame.plain.contains(&format!("did you mean: {STALE_DIRECTORY_SUGGESTION}")),
        "expected the candidate relative path {STALE_DIRECTORY_SUGGESTION:?} in the suggestions.\nplain:\n{}",
        frame.plain
    );

    assert_row_is_styled(&frame.raw, "■ Error", "suggestion report");
    assert!(
        !staged.launch_count.exists(),
        "invalid file reference should fail before provider launch"
    );
}

/// Level 2 capture proving the entry marks only the proven receiving line
/// when the document also declares a schema: drives
/// `claudine compose` against a fixture whose top-level `iteration` interpolation
/// fails (file reference) AND whose `$schema:` block types `spec`/`iteration`.
/// Frontmatter interpolation fails before schema validation. The excerpt marks
/// the receiving expression with its caret and shows at most two neighbors on
/// each side.
#[test]
#[serial(level2_terminal)]
fn level2_invalid_file_reference_excerpt_keeps_only_proven_line_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    let staged = stage_with(
        "claudine-invalid-file-ref-schema-l2",
        "plan.md",
        INVALID_FILE_REFERENCE_WITH_SCHEMA_DOC,
        None,
    );
    let frame = capture_command(&mut harness, &staged);

    // Root cause still wins over the `$schema` type specs (interpolation runs
    // before schema validation in the compose pipeline).
    assert!(
        frame.plain.contains("No file exists at"),
        "expected the missing-file sentence in the entry body.\nplain:\n{}",
        frame.plain
    );

    assert!(frame.plain.contains("plan.md:7:13"), "{}", frame.plain);
    assert_only_the_proven_line_is_marked(&frame.plain);
    assert!(frame.plain.contains("┃   spec: \"does-not-exist-spec.md\""), "the neighboring line is context: {}", frame.plain);
    assert!(!frame.plain.contains("$schema:"), "no line beyond two neighbors, and no frontmatter appendix: {}", frame.plain);

    assert_row_is_styled(&frame.raw, "■ Error", "schema-parent report");
    assert!(
        !staged.launch_count.exists(),
        "invalid file reference should fail before provider launch"
    );
}
