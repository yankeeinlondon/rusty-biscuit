//! Level 2 real-terminal capture of the styled `claudine blast-radius`
//! report: with stdout on a terminal the report keeps its styling (the
//! redirected, plain form is frozen at L1 in `blast_radius_command.rs`).
//!
//! The fixture is a committed one-package workspace whose library edit
//! leaves a test unseen at depth 1 (a limited search) and whose document
//! names a declaration the library lacks (a typed finding). The command runs
//! in the shared tmux pane, which never takes focus.

#[allow(deprecated)]
use assert_cmd::cargo::cargo_bin;
use biscuit_test_harness::TerminalHarness;
use biscuit_test_harness::tmux::TmuxHarness;
use serial_test::serial;
use std::path::Path;
use std::time::Duration;
use test_toolkit::{Backend, Level, require_level};

use crate::common;
use common::{TestWorkspace, assert_row_is_styled, augmented_path, clear_no_color, strip_ansi};

const LIB: &str = "pub fn api(value: u32) -> u32 {\n    value + 1\n}\n\n\
pub fn helper(value: u32) -> u32 {\n    api(value) * 2\n}\n\n\
#[cfg(test)]\nmod tests {\n    #[test]\n    fn api_works() {\n        assert_eq!(super::api(1), 2);\n    }\n\n\
    #[test]\n    fn helper_works() {\n        assert_eq!(super::helper(1), 4);\n    }\n}\n";

fn git(root: &Path, args: &[&str]) {
    let status = common::helper_command("git")
        .arg("-C")
        .arg(root)
        .args(["-c", "user.name=fixture", "-c", "user.email=fixture@example.com", "-c", "commit.gpgsign=false"])
        .args(["-c", "init.defaultBranch=main"])
        .args(args)
        .status()
        .expect("git runs");
    assert!(status.success(), "git {args:?} failed in {}", root.display());
}

/// The committed `kit` workspace in `checkout/`, with `api` edited.
fn checkout(workspace: &TestWorkspace) -> std::path::PathBuf {
    let root = workspace.path().join("checkout");
    for (path, text) in [
        ("Cargo.toml", "[workspace]\nmembers = [\"kit/lib\"]\nresolver = \"2\"\n"),
        ("kit/lib/Cargo.toml", "[package]\nname = \"kit\"\nversion = \"0.1.0\"\nedition = \"2021\"\n"),
        ("kit/lib/src/lib.rs", LIB),
        ("kit/justfile", "test:\n    @just _test_local_all kit\n"),
        ("docs/kit.md", "---\nblast-radius:\n  - kit/lib/src/lib.rs#gone\n---\n# Kit\n"),
    ] {
        common::write(&root.join(path), text);
    }
    git(&root, &["init", "--quiet"]);
    git(&root, &["add", "--all"]);
    git(&root, &["commit", "--quiet", "--no-verify", "-m", "fixture"]);
    common::write(&root.join("kit/lib/src/lib.rs"), &LIB.replace("value + 1", "value + 2 - 1"));
    root
}

#[test]
#[serial(level2_terminal)]
fn level2_blast_radius_report_is_styled_in_tmux() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);

    let workspace = TestWorkspace::named("claudine-blast-radius-l2");
    let root = checkout(&workspace);
    let bin_dir = workspace.path().join("bin");
    std::fs::create_dir_all(&bin_dir).unwrap();

    let mut harness = TmuxHarness::shared_or_spawn().expect("tmux harness");
    // `FORCE_COLOR=1` below; an inherited `NO_COLOR` would out-vote it.
    clear_no_color(&mut harness);
    harness.send_text(b"clear\n").expect("clear pane");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);
    harness.send_text(format!("cd {}\n", common::sh_quote(&root.to_string_lossy())).as_bytes()).expect("cd");
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);

    let marker = format!("BLAST_{}", std::process::id());
    let claudine = cargo_bin("claudine").display().to_string();
    // `%s` keeps the echoed command line from reading as the finished marker.
    let script = format!(
        "{} blast-radius --base head --depth 1 && printf '\\n%s:ok\\n' {marker} || printf '\\n%s:failed\\n' {marker}",
        common::sh_quote(&claudine)
    );
    let home = workspace.path().to_string_lossy().into_owned();
    let path = augmented_path(&bin_dir).to_string_lossy().into_owned();
    let database = workspace.path().join("tree-hugger.db").to_string_lossy().into_owned();
    // The report wraps at the pane's width, never mid-word.
    let columns = harness.pane_cols().expect("pane width").to_string();
    harness
        .send_command_with_env(
            &format!("/bin/sh -c {}", common::sh_quote(&script)),
            &[
                ("HOME", home.as_str()),
                ("PATH", path.as_str()),
                ("TREE_HUGGER_DB", database.as_str()),
                ("FORCE_COLOR", "1"),
                ("COLUMNS", columns.as_str()),
            ],
        )
        .expect("send blast-radius");
    let frame = common::wait_for_pane_text(&mut harness, &format!("{marker}:"), Duration::from_secs(30));
    let _ = biscuit_test_harness::wait_for_prompt(&mut harness);

    assert!(frame.plain.contains(&format!("{marker}:ok")), "the report exits 0:\n{}", frame.plain);
    // One line, so a wrapped row reads as the report wrote it; the echoed
    // command line before the report is left out. A styled code span shows
    // no backticks; the path the finding's template quotes is literal text.
    let text = strip_ansi(&frame.raw).split_whitespace().collect::<Vec<_>>().join(" ");
    let start = text.find("Blast radius against").unwrap_or_else(|| panic!("no report:\n{text}"));
    let end = text.rfind(&format!("{marker}:ok")).expect("the marker");
    let report = &text[start..end];
    for needle in [
        "Blast radius against head at commit",
        "limited references search of kit/lib/Cargo.toml: depth truncated",
        "test(=tests::api_works)",
        "blast-radius/missing-symbol:",
        "names no declaration in `kit/lib/src/lib.rs`",
    ] {
        assert!(report.contains(needle), "missing {needle:?}:\n{report}");
    }
    let order: Vec<usize> = ["Changed packages", "Coverage", "Bracket 1:", "Bracket 2:", "Bracket 3:", "Documents", "Findings"]
        .iter()
        .map(|heading| report.find(heading).unwrap_or_else(|| panic!("no {heading:?}:\n{report}")))
        .collect();
    assert!(order.windows(2).all(|pair| pair[0] < pair[1]), "sections in workflow order:\n{report}");
    assert!(!report.contains('\\'), "a prepared finding's message shows no escapes:\n{report}");
    assert_row_is_styled(&frame.raw, "Blast radius against", "the title");
    assert_row_is_styled(&frame.raw, "Findings", "a section heading");
    assert_row_is_styled(&frame.raw, "blast-radius/missing-symbol", "the finding's code span");
}
