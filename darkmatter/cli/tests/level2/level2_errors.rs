//! Level-2 tests for darkmatter error rendering (OSC 8, source excerpts, etc.).
//!
//! Uses a completion marker before capturing the pane so parallel tests
//! leave WezTerm client slots available while their commands run.

use crate::common;

use biscuit_test_harness::shared::SharedHarness;
use biscuit_test_harness::wezterm::WezTermHarness;
use biscuit_test_harness::{CapturedFrame, shell_path, strip_ansi};
use common::level2::{TTY_COLOR_ENV, md_shim_word, run_with_sentinel_env};
use serial_test::serial;
use std::fs;
use tempfile::tempdir;
use test_toolkit::{Backend, Level, LevelDecision, decide_harness};

static SHARED_HARNESS: SharedHarness<WezTermHarness> = SharedHarness::new();

fn run_with_sentinel(harness: &mut WezTermHarness, cmd: &str) -> CapturedFrame {
    run_with_sentinel_env(harness, &format!("DARKMATTER_NO_BASELINE_SCHEMA=1 {cmd}"), TTY_COLOR_ENV)
}

/// Acquires the shared harness, spawning a pane on first use. Returns `None`
/// when WezTerm is unavailable so callers can skip cleanly.
fn run_md_compose(file_body: &str) -> Option<(CapturedFrame, std::path::PathBuf)> {
    run_md_compose_named("unterminated.md", file_body)
}

fn run_md_compose_named(
    file_name: &str,
    file_body: &str,
) -> Option<(CapturedFrame, std::path::PathBuf)> {
    run_md_named("compose", file_name, file_body)
}

fn run_md_named(command: &str, file_name: &str, file_body: &str) -> Option<(CapturedFrame, std::path::PathBuf)> {
    match decide_harness!(Level::L2, WezTermHarness::available(), Backend::WezTerm) {
        LevelDecision::Run => {}
        LevelDecision::Skip(msg) => {
            eprintln!("{msg}");
            return None;
        }
        LevelDecision::Panic(msg) => panic!("{msg}"),
    }

    let dir = tempdir().unwrap();
    let file_path = dir.path().join(file_name);
    fs::write(&file_path, file_body).unwrap();
    let canonical = file_path.canonicalize().expect("canonicalize failed");

    let mut guard = SHARED_HARNESS
        .get_or_init(|| WezTermHarness::shared_or_spawn().expect("attach/spawn WezTerm"));
    let harness = guard.as_mut().unwrap();

    // Reset the visible region so a previous test's output does not bleed
    // into this capture.
    run_with_sentinel(harness, "clear");

    let cmd = format!("{} {command} {}", md_shim_word(), shell_path(&file_path));
    let frame = run_with_sentinel(harness, &cmd);
    // Keep tempdir alive past capture by returning canonical path to caller.
    drop(dir);
    Some((frame, canonical))
}

/// Like [`run_md_compose_named`], but also writes a sibling file next to the
/// prompt before composing. Used to exercise the "Did you mean?" suggestion
/// path, which gathers candidates from the prompt's directory at render time —
/// so the near-miss sibling must exist on disk during the capture.
fn run_md_compose_with_sibling(
    file_name: &str,
    file_body: &str,
    sibling_name: &str,
) -> Option<(CapturedFrame, std::path::PathBuf)> {
    match decide_harness!(Level::L2, WezTermHarness::available(), Backend::WezTerm) {
        LevelDecision::Run => {}
        LevelDecision::Skip(msg) => {
            eprintln!("{msg}");
            return None;
        }
        LevelDecision::Panic(msg) => panic!("{msg}"),
    }

    let dir = tempdir().unwrap();
    let file_path = dir.path().join(file_name);
    fs::write(&file_path, file_body).unwrap();
    fs::write(dir.path().join(sibling_name), "siblings: []\n").unwrap();
    let canonical = file_path.canonicalize().expect("canonicalize failed");

    let mut guard = SHARED_HARNESS
        .get_or_init(|| WezTermHarness::shared_or_spawn().expect("attach/spawn WezTerm"));
    let harness = guard.as_mut().unwrap();

    run_with_sentinel(harness, "clear");

    let cmd = format!("{} compose {}", md_shim_word(), shell_path(&file_path));
    let frame = run_with_sentinel(harness, &cmd);
    // Keep tempdir (and the on-disk sibling) alive past capture.
    drop(dir);
    Some((frame, canonical))
}

/// Like [`run_md_compose_named`], but stages an arbitrary set of sibling files
/// at paths relative to the prompt's directory (creating parent directories as
/// needed) before composing. Used to exercise the stale-directory "Did you
/// mean?" suggestion path, which walks up from a missing parent directory to
/// the nearest existing ancestor — so nested sibling fixtures must exist on
/// disk during the capture.
fn run_md_compose_with_nested_siblings(
    file_name: &str,
    file_body: &str,
    siblings: &[(&str, &str)],
) -> Option<(CapturedFrame, std::path::PathBuf)> {
    match decide_harness!(Level::L2, WezTermHarness::available(), Backend::WezTerm) {
        LevelDecision::Run => {}
        LevelDecision::Skip(msg) => {
            eprintln!("{msg}");
            return None;
        }
        LevelDecision::Panic(msg) => panic!("{msg}"),
    }

    let dir = tempdir().unwrap();
    let file_path = dir.path().join(file_name);
    fs::write(&file_path, file_body).unwrap();
    for (rel, body) in siblings {
        let target = dir.path().join(rel);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(&target, body).unwrap();
    }
    let canonical = file_path.canonicalize().expect("canonicalize failed");

    let mut guard = SHARED_HARNESS
        .get_or_init(|| WezTermHarness::shared_or_spawn().expect("attach/spawn WezTerm"));
    let harness = guard.as_mut().unwrap();

    run_with_sentinel(harness, "clear");

    let cmd = format!("{} compose {}", md_shim_word(), shell_path(&file_path));
    let frame = run_with_sentinel(harness, &cmd);
    drop(dir);
    Some((frame, canonical))
}

// Unterminated page block to trigger PageBlockError::UnterminatedBlock.
const UNTERMINATED_BLOCK: &str = "::block when=\"true\"\nbody\n";

// A supplied value fails a length constraint. Only the document describes
// this problem, so the rendered description can be attributed independently.
const MISSING_REQUIRED_SCHEMA: &str = "---\n$schema:\n  spec: 'string(min(1); required)'\nspec: \"\"\ndescription: Planner prompt schema\n---\nBody\n";

// Only the property declares a description.
const MISSING_DESCRIBED_PROPERTY: &str = "---\n$schema:\n  title: 'string(required) -> The headline shown in listing pages'\n---\nBody\n";

/// The entry's file row: `name` with no position, linked to the bare file URI.
fn assert_source_link(frame: &CapturedFrame, canonical: &std::path::Path, name: &str) {
    let canonical_url = String::from(url::Url::from_file_path(canonical).expect("absolute file URL"));
    let aliased_url = canonical_url.replacen("file:///private", "file://", 1);
    let row = frame.raw.lines().find(|line| strip_ansi(line).trim_start_matches('┃').trim().ends_with(&format!("/{name}")))
        .unwrap_or_else(|| panic!("no row names {name} alone; plain:\n{}", frame.plain));
    let targets: Vec<&str> = row.split("\x1b]8;").skip(1)
        .filter_map(|link| link.split(['\x1b', '\x07']).next()?.split_once(';').map(|(_, uri)| uri))
        .filter(|uri| !uri.is_empty())
        .collect();
    assert!(!targets.is_empty(), "{name} is linked: {row:?}");
    assert!(targets.iter().all(|uri| *uri == canonical_url || *uri == aliased_url), "the bare file URI: {targets:?}");
}

/// Skip arguments of extended colors so the truecolor selector cannot count as dimming.
fn row_has_sgr(row: &str, wanted: &str) -> bool {
    row.split("\x1b[").skip(1).any(|sequence| {
        let Some((parameters, _)) = sequence.split_once('m') else { return false; };
        let mut parameters = parameters.split(';');
        while let Some(code) = parameters.next() {
            match code {
                "38" | "48" | "58" => match parameters.next() {
                    Some("2") => { parameters.nth(2); }
                    Some("5") => { parameters.next(); }
                    _ => {}
                },
                other if other == wanted => return true,
                _ => {}
            }
        }
        false
    })
}

/// An excerpt has no line-number gutter.
fn assert_no_numbered_gutter(frame: &CapturedFrame) {
    assert!(!frame.plain.contains('│'), "an excerpt must not draw a numbered gutter: {}", frame.plain);
}

/// `rows` in order as one highlighted excerpt: `▶` marks the authored line,
/// whose marked range is painted apart from its neighbors, and no caret row
/// is drawn.
fn assert_highlighted_excerpt(frame: &CapturedFrame, rows: &[&str]) {
    let shown: Vec<String> = frame.plain.lines().map(|line| line.trim_end().to_string()).collect();
    let expected: Vec<String> = rows.iter().map(|row| format!("┃  {row}")).collect();
    assert!(shown.windows(expected.len()).any(|window| window == expected.as_slice()), "missing {expected:#?}:\n{}", frame.plain);
    assert!(!shown.iter().any(|row| row.starts_with('┃') && row.contains('^')), "no caret row: {}", frame.plain);
    let backgrounds = |needle: &str| {
        let row = frame.raw.lines().find(|line| strip_ansi(line).trim_end() == format!("┃  {needle}")).expect("the row's cells");
        row.split("\x1b[").filter_map(|sequence| sequence.split_once('m')).flat_map(|(codes, _)| {
            let start = codes.find("48:").or_else(|| codes.find("48;"));
            start.map(|at| codes[at..].to_string())
        }).collect::<std::collections::BTreeSet<_>>()
    };
    let marked = rows.iter().find(|row| row.starts_with('▶')).expect("a marked row");
    let painted = backgrounds(marked);
    assert!(!painted.is_empty(), "the marked row is painted: {}", frame.raw);
    // A wrapped line carries its mark onto the next row, so only the outer
    // neighbor is sure to be unmarked.
    let neighbor = if rows[0].starts_with('▶') { rows[rows.len() - 1] } else { rows[0] };
    assert!(painted.iter().any(|background| !backgrounds(neighbor).contains(background)), "the mark stands out from {neighbor:?}: {}", frame.raw);
}

/// The description must own its row: the excerpt can show the same words on the line that declares them.
fn assert_styled_description(frame: &CapturedFrame, expected: &str) {
    let row = frame.raw.lines().find(|line| strip_ansi(line).trim_start_matches('┃').trim() == expected)
        .unwrap_or_else(|| panic!("the description is missing: {expected}\nplain:\n{}", frame.plain));
    assert!(
        row_has_sgr(row, "2") && row_has_sgr(row, "3"),
        "expected a dimmed italic description row: {row:?}"
    );
}

#[test]
#[serial(level2_terminal)]
fn level2_error_header_contains_osc8_hyperlink() {
    let Some((frame, canonical)) = run_md_compose(UNTERMINATED_BLOCK) else {
        return;
    };

    assert!(frame.plain.contains("(directive/unclosed)"), "{}", frame.plain);
    assert_source_link(&frame, &canonical, "unterminated.md");
}

#[test]
#[serial(level2_terminal)]
fn level2_schema_validation_block_renders_styled_link_and_bullet() {
    let Some((frame, canonical)) = run_md_compose_named("planner-schema.md", MISSING_REQUIRED_SCHEMA) else {
        return;
    };

    assert_source_link(&frame, &canonical, "planner-schema.md");
    for text in [
        "■ Error: Invalid Value for Parameter: /spec",
        "(parameters/invalid-value)",
        "is shorter than 1 character",
    ] {
        assert!(frame.plain.contains(text), "missing {text:?}: {}", frame.plain);
    }
    assert_highlighted_excerpt(&frame, &["    spec: 'string(min(1); required)'", "▶ spec: \"\"", "  description: Planner prompt schema", "  ---"]);
    assert_no_numbered_gutter(&frame);
    assert_styled_description(&frame, "Planner prompt schema");
}

#[test]
#[serial(level2_terminal)]
fn level2_schema_validation_block_renders_per_problem_description() {
    let Some((frame, canonical)) = run_md_compose_named("post-schema.md", MISSING_DESCRIBED_PROPERTY) else {
        return;
    };

    assert_source_link(&frame, &canonical, "post-schema.md");
    for text in [
        "■ Error: Missing Parameter: /title (parameters/missing)",
        "The schema requires /title, but no value was given for it.",
    ] {
        assert!(frame.plain.contains(text), "missing {text:?}: {}", frame.plain);
    }
    assert_highlighted_excerpt(&frame, &["  $schema:", "▶   title: 'string(required) -> The headline shown in listing pages'", "  ---"]);
    assert_no_numbered_gutter(&frame);
    assert_styled_description(&frame, "The headline shown in listing pages");
}

// A missing reference in a frontmatter expression points back to the author's
// receiving key, marked among its neighboring frontmatter lines.
const INVALID_FILE_REFERENCE: &str = "---\nagent: \"codex\"\nspec: \"does-not-exist-spec.md\"\niteration: \"{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec, 'review_iterations') : 1 }}\"\n---\n# Body\n";

// The receiving `iteration` expression still provides the source position
// when the document also declares a schema. Interpolation fails before schema
// validation, so no schema error competes with the reference failure.
const INVALID_FILE_REFERENCE_WITH_SCHEMA: &str = "---\nagent: \"codex\"\n$schema:\n    spec: 'string(required)'\n    iteration: 'string(required)'\nspec: \"does-not-exist-spec.md\"\niteration: \"{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec, 'review_iterations') : 1 }}\"\n---\n# Body\n";

// The fixture puts `specs.md` one edit away from the authored `spec.md`.
// Its suggestion must therefore name a file that exists beside the prompt.
const INVALID_FILE_REFERENCE_WITH_SIBLING: &str = "---\nagent: \"codex\"\nspec: \"spec.md\"\niteration: \"{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec, 'review_iterations') : 1 }}\"\n---\n# Body\n";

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
const STALE_DIRECTORY_REFERENCE: &str = "---\nagent: \"codex\"\nspec: \"features/2026-06-21-opencode-log-fix/spec.md\"\niteration: \"{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec, 'review_iterations') : 1 }}\"\n---\n# Body\n";

// Real on-disk sibling for the stale-directory reference above. The dated
// folder name is dissimilar enough from the missing segment that the strict
// filename gate would reject it; leaf-existence (`spec.md` inside the folder)
// is the quality signal that lets the suggestion through.
const STALE_DIRECTORY_FIXTURE_REL: &str = "features/2026-06-28-real-errors/spec.md";

// Rendered form of the suggestion (relative to the nearest existing ancestor).
const STALE_DIRECTORY_SUGGESTION: &str = "2026-06-28-real-errors/spec.md";

/// Level-2 capture for the invalid-file-reference report (the real-errors
/// reference failure): drives `md compose` against a fixture whose `iteration`
/// key references a missing file through `frontmatter(spec, …)`, captures the
/// live pane, and verifies the user-visible report — the root-cause headline,
/// the receiving key, the focused excerpt, and an OSC8 link to the prompt file —
/// survives the real binary + terminal path. Semantic SGR/OSC8 checks (no byte
/// equality) per the rust-testing L2 guidance.
#[test]
#[serial(level2_terminal)]
fn level2_invalid_file_reference_renders_headline_excerpt_and_osc8_link() {
    let Some((frame, canonical)) = run_md_compose_named("invalid-ref.md", INVALID_FILE_REFERENCE)
    else {
        return;
    };

    assert_invalid_path_excerpt(&frame, &canonical, "invalid-ref.md");
}

/// Level-2 capture proving a document with both a `$schema:` block and a
/// top-level invalid file reference still reports the interpolation/file-path
/// problem instead of a competing schema error. Frontmatter interpolation runs
/// before schema validation in the compose pipeline, so the file-reference
/// error wins and the report names the failing `iteration` expression.
#[test]
#[serial(level2_terminal)]
fn level2_invalid_file_reference_with_schema_reports_file_path() {
    let Some((frame, canonical)) =
        run_md_compose_named("schema-ref.md", INVALID_FILE_REFERENCE_WITH_SCHEMA)
    else {
        return;
    };

    assert_invalid_path_excerpt(&frame, &canonical, "schema-ref.md");
    // The excerpt may show schema lines as neighbors, so a competing schema
    // error is recognized by its classification.
    for family in ["(parameters/", "(schema/"] {
        assert!(!frame.plain.contains(family), "unexpected {family:?}: {}", frame.plain);
    }
}

fn assert_invalid_path_excerpt(frame: &CapturedFrame, canonical: &std::path::Path, location: &str) {
    for expected in [
        "(transclude/missing-file)",
        "No file exists at",
        "does-not-exist-spec.md",
    ] {
        assert!(frame.plain.contains(expected), "missing {expected:?}: {}", frame.plain);
    }
    // The long marked line wraps inside its painted block.
    assert_highlighted_excerpt(
        frame,
        &["  spec: \"does-not-exist-spec.md\"", "▶ iteration: \"{{ frontmatter(spec, 'review_iterations') ? frontmatter(spec,", "  'review_iterations') : 1 }}\"", "  ---"],
    );
    assert_no_numbered_gutter(frame);
    assert_source_link(frame, canonical, location);
}

/// Level-2 capture for the file-reference "Did you mean?" suggestion path: drives
/// `md compose` against a fixture that references a missing `spec.md` while a real
/// near-miss sibling (`specs.md`) sits next to the prompt, captures the live pane,
/// and verifies the rendered report names the real candidate.
#[test]
#[serial(level2_terminal)]
fn level2_invalid_file_reference_renders_did_you_mean_suggestion() {
    let Some((frame, _)) = run_md_compose_with_sibling(
        "suggest-ref.md",
        INVALID_FILE_REFERENCE_WITH_SIBLING,
        SIBLING_CANDIDATE_NAME,
    ) else {
        return;
    };

    assert!(frame.plain.contains("(transclude/missing-file)"), "{}", frame.plain);
    assert!(frame.plain.contains("No file exists at spec.md,"), "{}", frame.plain);
    assert!(frame.plain.contains(&format!("did you mean: {SIBLING_CANDIDATE_NAME}")), "{}", frame.plain);

    assert!(
        frame.raw.contains('\u{1b}'),
        "suggestion report should carry styling through the real terminal. raw:\n{}",
        frame.raw
    );
}

/// Level-2 capture for the file-reference "Did you mean?" suggestion on the
/// STALE-DIRECTORY shape: drives `md compose` against a fixture whose `spec:`
/// references `features/2026-06-21-opencode-log-fix/spec.md` (a stale dated
/// directory) while the real sibling `features/2026-06-28-real-errors/spec.md`
/// lives under the nearest existing ancestor (`features/`). Captures the live
/// pane and verifies the rendered report appends a "Did you mean?" section
/// naming the suggested relative path `2026-06-28-real-errors/spec.md`. Mirrors
/// the Claudine CLI `level2_stale_directory_reference_renders_did_you_mean_in_tmux`
/// test so the suggestion is proven identical through both binaries (real-errors
/// spec requirement).
#[test]
#[serial(level2_terminal)]
fn level2_stale_directory_reference_renders_did_you_mean_suggestion() {
    let Some((frame, _)) = run_md_compose_with_nested_siblings(
        "stale-dir-ref.md",
        STALE_DIRECTORY_REFERENCE,
        &[(STALE_DIRECTORY_FIXTURE_REL, "siblings: []\n")],
    ) else {
        return;
    };

    assert!(frame.plain.contains("(transclude/missing-file)"), "{}", frame.plain);
    assert!(frame.plain.contains("No file exists at"), "{}", frame.plain);
    assert!(frame.plain.contains(&format!("did you mean: {STALE_DIRECTORY_SUGGESTION}")), "{}", frame.plain);

    assert!(
        frame.raw.contains('\u{1b}'),
        "suggestion report should carry styling through the real terminal. raw:\n{}",
        frame.raw
    );
}

#[test]
#[serial(level2_terminal)]
fn level2_error_excerpt_marks_authored_line_without_gutter() {
    let Some((frame, _)) = run_md_compose(UNTERMINATED_BLOCK) else {
        return;
    };

    assert!(frame.plain.contains("(directive/unclosed)"), "{}", frame.plain);
    assert!(common::unwrapped(&frame.plain).contains("Add ::end-block where the block should end."), "{}", frame.plain);
    assert_highlighted_excerpt(&frame, &["▶ ::block when=\"true\"", "  body"]);
    assert_no_numbered_gutter(&frame);

    let raw_row = |needle: &str| {
        frame.raw.lines().find(|line| line.contains(needle)).unwrap_or_else(|| panic!("missing {needle:?}: {}", frame.raw))
    };
    let marked = raw_row("▶");
    assert!(!row_has_sgr(marked, "2"), "expected the authored line at full intensity: {marked:?}");
}

/// `md render`'s own warning and a composition error are the same entry, and
/// each command separates it from the command line with one blank row.
#[test]
#[serial(level2_terminal)]
fn level2_render_style_warning_links_the_bare_file_and_highlights_the_key() {
    let Some((frame, canonical)) = run_md_named("render", "styled.md", "---\nstyle:\n  magin: 3\n---\nBody\n") else {
        return;
    };

    assert!(frame.plain.contains("■ Warning: Unknown Style Key: style.magin (style/unknown)"), "{}", frame.plain);
    assert_source_link(&frame, &canonical, "styled.md");
    assert_highlighted_excerpt(&frame, &["  style:", "▶   magin: 3", "  ---"]);
    let rows: Vec<&str> = frame.plain.lines().map(str::trim_end).collect();
    let header = rows.iter().position(|row| row.starts_with("■ ")).expect("the entry");
    assert!(rows[header - 1].is_empty() && !rows[header - 2].is_empty(), "one blank row before the entry: {}", frame.plain);
}
