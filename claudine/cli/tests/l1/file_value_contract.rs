//! `claudine compose` end to end for a resolved `file` value a caller
//! supplies, with the same fixture shape as Darkmatter's `md compose`
//! contract (`darkmatter/cli/tests/l1/file_value_cli.rs`): one checkout
//! holding `sub/mod.md` (committed, then changed, so dirty), the receiving
//! document `docs/prompt.md`, and `docs/sub/mod.md`, the neighbor ordinary
//! lookup of the text `sub/mod.md` from `docs/` would select.
//!
//! Every way a caller can name the file, from the launch root and from below
//! it, must give the receiving document one spelling, `sub/mod.md`, which is
//! a member of the Git list it belongs to.

use crate::common;

use common::provenance::install_goose;
use common::{CliProcessFixture, strip_ansi, write};
use std::path::Path;

const DIRTY_PROMPT: &str = "---\n$schema:\n  spec: file(required;eager)\ndirty: \"{{ contains(ctx.dirty_files, spec) }}\"\nread: \"{{ frontmatter(spec, 'title') }}\"\n---\nspec={{ spec }} dirty={{ dirty }} read={{ read }}\n";

fn git(fixture: &CliProcessFixture, args: &[&str]) {
    let output = common::helper_command("git")
        .arg("-C")
        .arg(fixture.cwd())
        .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .output()
        .expect("run git in the fixture");
    assert!(output.status.success(), "git {args:?}: {output:?}");
}

/// The checkout, with `prompt` as `docs/prompt.md`.
fn checkout(name: &str, prompt: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    write(&fixture.cwd().join("sub/mod.md"), "---\ntitle: before\n---\n");
    git(&fixture, &["add", "-A"]);
    git(&fixture, &["commit", "-q", "-m", "fixture"]);
    write(&fixture.cwd().join("sub/mod.md"), "---\ntitle: root\n---\nROOT-FILE\n");
    write(&fixture.cwd().join("docs/sub/mod.md"), "---\ntitle: shadow\n---\nSHADOW-FILE\n");
    write(&fixture.cwd().join("docs/prompt.md"), prompt);
    fixture
}

/// Runs `claudine compose --goose docs/prompt.md` from `launch` (relative to
/// the checkout) with `args`; returns the prompt the provider received.
fn launched_prompt(fixture: &CliProcessFixture, launch: &str, args: &[String]) -> String {
    let output = fixture
        .command_builder()
        // Escape: a caller's relative reference resolves from this launch directory.
        .ambient_context(&fixture.cwd().join(launch))
        .build()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .arg("compose")
        .arg("--goose")
        .arg(fixture.cwd().join("docs/prompt.md"))
        .args(args)
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{args:?}: stderr:\n{stderr}");
    std::fs::read_to_string(fixture.home().join("provider-prompt"))
        .unwrap_or_else(|error| panic!("the provider did not launch ({error}); stderr:\n{stderr}"))
}

/// The reference a row's caller writes for `sub/mod.md` from `launch`.
fn reference_for(root: &Path, launch: &str, form: &str) -> String {
    match (launch, form) {
        ("", "implicit") => "sub/mod.md".to_string(),
        ("", "explicit") => "./sub/mod.md".to_string(),
        ("sub", "implicit") => "mod.md".to_string(),
        ("sub", "explicit") => "./mod.md".to_string(),
        (_, "absolute") => root.join("sub").join("mod.md").to_string_lossy().into_owned(),
        row => panic!("no reference for {row:?}"),
    }
}

fn assert_one_spelling(launch: &str, form: &str) {
    let fixture = checkout(&format!("file-value-form-{form}-{}", if launch.is_empty() { "root" } else { launch }), DIRTY_PROMPT);
    let setter = format!("spec={}", reference_for(fixture.cwd(), launch, form));

    let prompt = launched_prompt(&fixture, launch, std::slice::from_ref(&setter));

    assert!(prompt.contains("spec=sub/mod.md dirty=true read=root"), "{setter}: prompt:\n{prompt}");
}

macro_rules! one_spelling_rows {
    ($($name:ident => ($launch:literal, $form:literal),)*) => {
        $(
            #[test]
            fn $name() {
                assert_one_spelling($launch, $form);
            }
        )*
    };
}

one_spelling_rows! {
    file_value_root_implicit_reference_is_spelled_from_the_checkout => ("", "implicit"),
    file_value_root_explicit_reference_is_spelled_from_the_checkout => ("", "explicit"),
    file_value_root_absolute_reference_is_spelled_from_the_checkout => ("", "absolute"),
    file_value_subdirectory_implicit_reference_is_spelled_from_the_checkout => ("sub", "implicit"),
    file_value_subdirectory_explicit_reference_is_spelled_from_the_checkout => ("sub", "explicit"),
    file_value_subdirectory_absolute_reference_is_spelled_from_the_checkout => ("sub", "absolute"),
}

/// A staged, an untracked, and a dirty source file are members of their
/// lists by their spelling; a clean file (the control) is a member of none.
#[test]
fn file_value_git_lists_and_a_clean_control_use_the_spelling() {
    let prompt = "---\n$schema:\n  staged: file(required;eager)\n  fresh: file(required;eager)\n  code: file(required;eager)\n  clean: file(required;eager)\n\
                  in_staged: \"{{ contains(ctx.staged_files, staged) }}\"\n\
                  in_untracked: \"{{ contains(ctx.untracked_files, fresh) }}\"\n\
                  in_source: \"{{ contains(ctx.dirty_source_code_files, code) }}\"\n\
                  clean_dirty: \"{{ contains(ctx.dirty_files, clean) }}\"\n---\n\
                  LISTS {{ staged }}={{ in_staged }} {{ fresh }}={{ in_untracked }} {{ code }}={{ in_source }} {{ clean }}={{ clean_dirty }}\n";
    let fixture = checkout("file-value-git-lists", prompt);
    write(&fixture.cwd().join("sub/staged.md"), "before\n");
    write(&fixture.cwd().join("sub/lib.rs"), "fn before() {}\n");
    write(&fixture.cwd().join("sub/clean.md"), "clean\n");
    git(&fixture, &["add", "-A"]);
    git(&fixture, &["commit", "-q", "-m", "lists"]);
    write(&fixture.cwd().join("sub/staged.md"), "after\n");
    git(&fixture, &["add", "--", "sub/staged.md"]);
    write(&fixture.cwd().join("sub/lib.rs"), "fn after() {}\n");
    write(&fixture.cwd().join("sub/new.md"), "untracked\n");

    let setters = ["staged=staged.md", "fresh=new.md", "code=lib.rs", "clean=./clean.md"].map(String::from);
    let prompt = launched_prompt(&fixture, "sub", &setters);

    assert!(
        prompt.contains("LISTS sub/staged.md=true sub/new.md=true sub/lib.rs=true sub/clean.md=false"),
        "prompt:\n{prompt}"
    );
}

/// A command receives the spelling, and `absolute(spec)` the selected
/// entry, from the launch root and from below it; the approval pass and the
/// run see the same bytes.
fn assert_shell_arguments(launch: &str, reference: &str) {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    let prompt = "---\n$schema:\n  spec: file(required;eager)\nspelled: \"$(argv-recorder {{ spec }})\"\nselected: \"$(argv-recorder {{ absolute(spec) }})\"\n---\nARGV\n";
    let fixture = checkout(&format!("file-value-argv-{}", if launch.is_empty() { "root" } else { launch }), prompt);
    // The spelling is approved exactly; an approval of the typed text would
    // not cover it.
    common::write_shell_permissions(fixture.home(), "exact argv-recorder sub/mod.md\ntemplate argv-recorder {{ string }}\n");
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
        fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    let records = fixture.home().join("argv.bin");

    let output = fixture
        .command_builder()
        // Escape: the caller's reference resolves from this launch directory.
        .ambient_context(&fixture.cwd().join(launch))
        .build()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .env(ARGV_RECORDER_FILE, &records)
        .arg("compose")
        .arg("--goose")
        .arg(fixture.cwd().join("docs/prompt.md"))
        .arg(format!("spec={reference}"))
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "stderr:\n{stderr}");

    let runs = read_argv_records(&records).unwrap_or_else(|error| panic!("{error}; stderr:\n{stderr}"));
    assert!(runs.contains(&vec!["sub/mod.md".to_string()]), "{runs:?}");
    let selected = runs
        .iter()
        .find(|run| run.as_slice() != ["sub/mod.md"])
        .and_then(|run| run.first())
        .unwrap_or_else(|| panic!("no selected argument: {runs:?}"));
    assert_eq!(
        biscuit_file::canonicalize_simplified(Path::new(selected)).unwrap(),
        biscuit_file::canonicalize_simplified(&fixture.cwd().join("sub/mod.md")).unwrap(),
        "{runs:?}"
    );
}

#[test]
fn file_value_shell_at_the_launch_root_receives_the_spelling() {
    assert_shell_arguments("", "sub/mod.md");
}

#[test]
fn file_value_shell_below_the_launch_root_receives_the_spelling_and_absolute_entry() {
    assert_shell_arguments("sub", "mod.md");
}

/// A lifecycle `shell` action receives the spelling and `absolute(spec)` the
/// selected entry; its pre-flight approval reads the same bytes it runs.
/// A `start` shell approved by its resolved bytes (`prefix`) runs what
/// pre-flight stamped; one approved by its shape (`template`) fills its
/// placeholders when the event fires. Both must read the bound file.
#[test]
fn file_value_lifecycle_shell_receives_the_spelling_and_absolute_entry() {
    lifecycle_shell_receives_the_spelling("file-value-lifecycle-bytes", "prefix argv-recorder\n");
}

#[test]
fn file_value_lifecycle_template_shell_receives_the_spelling_and_absolute_entry() {
    lifecycle_shell_receives_the_spelling(
        "file-value-lifecycle-template",
        "template argv-recorder {{ file }} {{ string }}\n",
    );
}

fn lifecycle_shell_receives_the_spelling(name: &str, rules: &str) {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    let prompt = "---\n$schema:\n  spec: file(required;eager)\nstart:\n    - shell: \"argv-recorder {{ spec }} {{ absolute(spec) }}\"\n---\nLIFECYCLE\n";
    let fixture = checkout(name, prompt);
    common::write_shell_permissions(fixture.home(), rules);
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
        fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    let records = fixture.home().join("argv.bin");

    let output = fixture
        .command_builder()
        // Escape: the caller's `mod.md` resolves from this launch directory.
        .ambient_context(&fixture.cwd().join("sub"))
        .build()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env("PLAYA_DRY_RUN", "1")
        .env(ARGV_RECORDER_FILE, &records)
        .arg("compose")
        .arg("--goose")
        .arg(fixture.cwd().join("docs/prompt.md"))
        .arg("spec=mod.md")
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "stderr:\n{stderr}");

    let recorded = read_argv_records(&records).unwrap_or_else(|error| panic!("{error}; stderr:\n{stderr}"));
    assert_eq!(recorded.len(), 1, "{recorded:?}");
    assert_eq!(recorded[0][0], "sub/mod.md", "{recorded:?}");
    assert_eq!(
        biscuit_file::canonicalize_simplified(Path::new(&recorded[0][1])).unwrap(),
        biscuit_file::canonicalize_simplified(&fixture.cwd().join("sub/mod.md")).unwrap(),
        "{recorded:?}"
    );
}
