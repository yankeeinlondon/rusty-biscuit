//! Each case runs in ordinary history, where gix reads trees and attributes,
//! and again beside an unrelated replacement, where Git does.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::super::history::Ancestry;
use super::super::test_support::{Change, Repo};
use super::super::{ComparisonContext, MergePolicy};
use super::*;
use Change::{Delete, Link, Pin, Write};

struct Merge {
    repo: Repo,
    ids: BTreeMap<String, ObjectId>,
}

impl Merge {
    /// `base` and one commit on each side of it.
    fn new(altered: bool, base: &[Change<'_>], ours: &[Change<'_>], theirs: &[Change<'_>]) -> Self {
        let repo = Repo::new();
        let ids = repo.import(&[
            ("base", &[], base),
            ("ours", &["base"], ours),
            ("theirs", &["base"], theirs),
            ("x", &[], &[]),
            ("y", &[], &[]),
        ]);
        if altered {
            repo.git(&["replace", "x", "y"]);
        }
        Self { repo, ids }
    }

    fn configure(self, text: &str) -> Self {
        self.repo.configure(text);
        self
    }

    fn context(&self) -> ComparisonContext {
        self.repo.capture(MergePolicy::CommittedOnly).unwrap()
    }

    /// The paths Git reports, once the inputs were accepted.
    fn predict(&self) -> Result<Vec<String>> {
        self.predict_with(&self.context())
    }

    fn predict_with(&self, context: &ComparisonContext) -> Result<Vec<String>> {
        let (ours, theirs) = (self.ids["ours"], self.ids["theirs"]);
        let history = context.history(ours, theirs)?;
        let Ancestry::Shared(bases) = history.ancestry()? else { panic!("the fixture has a base") };
        let session = history.into_session()?;
        session.prepare_merge(ours, theirs, &bases)?;
        let args = ["merge-tree", "--write-tree", "--name-only", "--no-messages", "-z", "HEAD", "MERGE_HEAD"];
        let output = session.run(&args).unwrap();
        assert!(matches!(output.status.code(), Some(0 | 1)), "{}", String::from_utf8_lossy(&output.stderr));
        let paths = output.stdout.split(|byte| *byte == 0).skip(1).filter(|path| !path.is_empty());
        Ok(paths.map(|path| String::from_utf8(path.to_vec()).unwrap()).collect())
    }

    #[track_caller]
    fn assert_rejected(&self, setting: &str, path: &str) {
        match self.predict() {
            Err(SniffError::UnsupportedMergeConfiguration { setting: actual, path: actual_path }) => {
                assert_eq!((actual.as_str(), actual_path.as_path()), (setting, Path::new(path)));
            }
            other => panic!("{setting}: {other:?}"),
        }
    }
}

/// Both sides change the same line of each of these files.
fn conflicting(altered: bool, extra: &[Change<'_>], files: &[&str]) -> Merge {
    let edit = |text| files.iter().map(|path| Write(path, text)).collect::<Vec<_>>();
    Merge::new(altered, &[&edit("0\n"), extra].concat(), &edit("1\n"), &edit("2\n"))
}

/// A command that would leave `marker` behind if anything ran it.
fn marking(marker: &Path) -> String {
    format!("echo ran > '{}'", marker.to_string_lossy().replace('\\', "/"))
}

/// Runs each case as a test of its own in both kinds of history. A case left
/// out of the list is an unused function, which the lint rejects.
macro_rules! in_both_histories {
    ($($case:ident,)*) => {
        mod ordinary {
            $(#[test] fn $case() { super::$case(false) })*
        }
        mod altered {
            $(#[test] fn $case() { super::$case(true) })*
        }
    };
}

in_both_histories! {
    the_default_driver_applies_where_no_attribute_does,
    settings_that_reach_no_participating_path_are_inert,
    renormalization_is_rejected_and_an_invalid_setting_named,
    committed_attributes_decide_at_every_depth,
    attributes_outside_the_destination_commit_do_not_count,
    only_regular_files_of_the_destination_supply_attributes,
    rename_settings_reach_the_isolated_git,
    a_missing_attribute_file_is_an_error,
    only_divergent_submodule_updates_need_their_history,
    a_live_merge_runs_the_drivers_of_its_checkout,
}

macro_rules! rejected_programs {
    ($($name:ident: $attribute:literal, $setting:literal;)*) => {
        mod rejected {
            $(mod $name {
                #[test] fn ordinary() { super::super::a_program_that_applies(false, $attribute, $setting) }
                #[test] fn altered() { super::super::a_program_that_applies(true, $attribute, $setting) }
            })*
        }
    };
}

rejected_programs! {
    custom_driver: "merge=custom", "merge.custom.driver";
    // Configured, so Git would run it in place of the built-in one.
    union_driver: "merge=union", "merge.union.driver";
    text_driver: "merge=text", "merge.text.driver";
    binary_driver: "merge=binary", "merge.binary.driver";
    filter_process: "filter=f", "filter.f.process";
    filter_clean: "filter=f", "filter.f.clean";
    filter_smudge: "filter=f", "filter.f.smudge";
}

/// It is rejected, by name, and never run.
fn a_program_that_applies(altered: bool, attribute: &str, setting: &str) {
    let attributes = format!("a.txt {attribute}\n");
    // Clean as a built-in merge, which must not excuse it.
    let merge = Merge::new(
        altered,
        &[Write(".gitattributes", &attributes), Write("a.txt", "0\n"), Write("b.txt", "0\n")],
        &[Write("a.txt", "1\n")],
        &[Write("b.txt", "1\n")],
    );
    assert!(merge.predict().unwrap().is_empty(), "{attribute} is harmless until {setting} exists");
    let marker = merge.repo.root.join("marker");
    let (section, key) = setting.rsplit_once('.').unwrap();
    let (section, name) = section.split_once('.').unwrap();
    merge.repo.configure(&format!("[{section} \"{name}\"]\n{key} = \"{}\"\n", marking(&marker)));
    merge.assert_rejected(setting, "a.txt");
    assert!(!marker.exists(), "{setting} ran");
}

fn the_default_driver_applies_where_no_attribute_does(altered: bool) {
    let attributes = Write(".gitattributes", "set.txt merge\nunset.txt -merge\nnamed.txt merge=text\n");
    let merge = conflicting(altered, &[attributes], &["set.txt", "unset.txt", "named.txt"])
        .configure("[merge]\ndefault = custom\n[merge \"custom\"]\ndriver = false\n");
    assert_eq!(merge.predict().unwrap(), ["named.txt", "set.txt", "unset.txt"]);

    let merge = conflicting(altered, &[], &["plain.txt"]).configure("[merge]\ndefault = custom\n");
    assert_eq!(merge.predict().unwrap(), ["plain.txt"], "nothing defines the driver");
    merge.repo.configure("[merge \"custom\"]\ndriver = false\n");
    merge.assert_rejected("merge.custom.driver", "plain.txt");

    // A built-in default reaches the isolated Git.
    let merge = conflicting(altered, &[], &["plain.txt"]).configure("[merge]\ndefault = union\n");
    assert!(merge.predict().unwrap().is_empty());
}

/// Programs of the source that this merge does not select: other paths'
/// drivers and filters, hooks, and the file system monitor.
fn settings_that_reach_no_participating_path_are_inert(altered: bool) {
    let extra = [Write(".gitattributes", "other.txt merge=custom filter=f\n"), Write("other.txt", "0\n")];
    let merge = conflicting(altered, &extra, &["a.txt"]);
    let marker = merge.repo.root.join("marker");
    let mark = marking(&marker);
    for hook in ["reference-transaction", "post-index-change", "pre-merge-commit", "post-checkout", "fsmonitor"] {
        merge.repo.write_git_file(&format!("hooks/{hook}"), format!("#!/bin/sh\n{mark}\n"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let hook = merge.repo.git_dir().join("hooks").join(hook);
            fs::set_permissions(hook, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    merge.repo.git(&["update-ref", "refs/heads/probe", "x"]);
    assert!(marker.exists(), "the hooks work in the source itself");
    fs::remove_file(&marker).unwrap();

    let merge = merge.configure(&format!(
        "[core]\nfsmonitor = .git/hooks/fsmonitor\n[merge \"custom\"]\ndriver = \"{mark}\"\n\
         [filter \"f\"]\nclean = \"{mark}\"\n[merge \"union\"]\ndriver = \"{mark}\"\n"
    ));
    assert_eq!(merge.predict().unwrap(), ["a.txt"]);
    assert!(!marker.exists());
}

fn renormalization_is_rejected_and_an_invalid_setting_named(altered: bool) {
    let merge = conflicting(altered, &[], &["a.txt"]).configure("[merge]\nrenormalize\n");
    merge.assert_rejected("merge.renormalize", "a.txt");
    merge.repo.configure("[merge]\nrenormalize = false\nrenames = unclear\n");
    let error = merge.predict().unwrap_err();
    assert!(matches!(error, SniffError::InvalidGitConfig { key: "merge.renames", .. }), "{error}");
    // The history stays readable.
    let context = merge.context();
    assert_eq!(context.history(merge.ids["ours"], merge.ids["theirs"]).unwrap().counts().unwrap(), (1, 1));
}

/// `merge=union` keeps both lines, so an empty result shows that Git read the
/// committed rule at its own depth.
fn committed_attributes_decide_at_every_depth(altered: bool) {
    let files = ["top.txt", "deep/er/kept.txt", "deep/er/other.txt"];
    let extra = [
        Write(".gitattributes", "*.txt -merge\n"),
        Write("deep/er/.gitattributes", "*.txt merge=union\nother.txt !merge\n"),
    ];
    let merge = conflicting(altered, &extra, &files);
    assert_eq!(merge.predict().unwrap(), ["deep/er/other.txt", "top.txt"], "altered={altered}");
    merge.repo.configure("[merge \"union\"]\ndriver = false\n");
    merge.assert_rejected("merge.union.driver", "deep/er/kept.txt");
}

/// Git fails on some of these, and none of them is the built-in behavior.
#[test]
fn a_command_without_a_value_still_counts() {
    let attributes = "a.txt merge=custom filter=f\n";
    for command in [" =", ""] {
        for (section, setting) in [("merge \"custom", "merge.custom.driver"), ("filter \"f", "filter.f.clean")] {
            let key = setting.rsplit('.').next().unwrap();
            conflicting(false, &[Write(".gitattributes", attributes)], &["a.txt"])
                .configure(&format!("[{section}\"]\n{key}{command}\n"))
                .assert_rejected(setting, "a.txt");
        }
    }
}

/// Neither for the check nor for the merge.
fn attributes_outside_the_destination_commit_do_not_count(altered: bool) {
    let merge = conflicting(altered, &[Write(".gitattributes", "b.txt merge=union\n")], &["a.txt", "b.txt"]);
    let repo = &merge.repo;
    repo.git(&["checkout", "--quiet", "ours"]);
    let outside = "a.txt merge=union\nb.txt merge=custom filter=f\n";
    let personal = repo.root.with_file_name("personal-attributes");
    fs::write(&personal, outside).unwrap();
    repo.configure(&format!(
        "[merge \"custom\"]\ndriver = false\n[filter \"f\"]\nclean = cat\n[core]\nattributesFile = '{}'\n",
        personal.to_string_lossy().replace('\\', "/")
    ));
    assert_eq!(merge.predict().unwrap(), ["a.txt"], "personal attributes");
    repo.write_git_file("info/attributes", outside);
    assert_eq!(merge.predict().unwrap(), ["a.txt"], "info/attributes");
    fs::write(repo.root.join(".gitattributes"), outside).unwrap();
    assert_eq!(merge.predict().unwrap(), ["a.txt"], "an unstaged change");
    repo.git(&["add", ".gitattributes"]);
    assert_eq!(merge.predict().unwrap(), ["a.txt"], "a staged change");
}

/// The incoming side's rules, and a rule reached through a symbolic link,
/// are not the destination's.
fn only_regular_files_of_the_destination_supply_attributes(altered: bool) {
    let merge = Merge::new(
        altered,
        &[Write("a.txt", "0\n"), Write("d/a.txt", "0\n"), Write("rules", "* merge=union\n")],
        &[Write("a.txt", "1\n"), Write("d/a.txt", "1\n"), Link("d/.gitattributes", "../rules")],
        &[Write("a.txt", "2\n"), Write("d/a.txt", "2\n"), Write(".gitattributes", "* merge=union\n")],
    );
    assert_eq!(merge.predict().unwrap(), ["a.txt", "d/a.txt"]);
}

fn rename_settings_reach_the_isolated_git(altered: bool) {
    let text = "1\n2\n3\n4\n5\n6\n7\n8\n";
    let edited = "1\n2\n3\n4\n5\n6\n7\nx\n";
    let merge = || {
        Merge::new(
            altered,
            &[Write("old", text)],
            &[Delete("old"), Write("new", text)],
            &[Write("old", edited)],
        )
    };
    assert!(merge().predict().unwrap().is_empty(), "the edit follows the rename");
    for off in ["[merge]\nrenames = false\n", "[diff]\nrenames = false\n"] {
        assert_eq!(merge().configure(off).predict().unwrap(), ["old"], "{off}");
    }
}

fn a_missing_attribute_file_is_an_error(altered: bool) {
    let merge = conflicting(altered, &[Write("d/.gitattributes", "* merge=union\n")], &["a.txt"]);
    let blob = merge.repo.object_id("ours:d/.gitattributes").to_string();
    fs::remove_file(merge.repo.git_dir().join("objects").join(&blob[..2]).join(&blob[2..])).unwrap();
    assert!(merge.predict().is_err());
}

fn only_divergent_submodule_updates_need_their_history(altered: bool) {
    let [one, two, three] = ["1", "2", "3"].map(|digit| digit.repeat(40));
    let pin = |id| Pin("sub", id);
    let (kept, bumped, other) = (pin(&one), pin(&two), pin(&three));
    let file = Write("file", "0\n");
    let cases = [
        ("one side adds it", vec![file], vec![bumped], vec![Write("file", "1\n")], Some(vec![])),
        ("both add another commit", vec![file], vec![bumped], vec![other], Some(vec!["sub"])),
        ("one side moves it", vec![kept, file], vec![bumped], vec![Write("file", "1\n")], Some(vec![])),
        ("both make the same move", vec![kept, file], vec![bumped], vec![bumped, Write("file", "1\n")], Some(vec![])),
        ("one moves, one deletes", vec![kept, file], vec![bumped], vec![Delete("sub")], Some(vec!["sub"])),
        ("both move it differently", vec![kept, file], vec![bumped], vec![other], None),
    ];
    for (name, base, ours, theirs, expected) in &cases {
        let actual = Merge::new(altered, base, ours, theirs).predict();
        match expected {
            Some(paths) => assert_eq!(&actual.unwrap(), paths, "{name}"),
            None => {
                let error = actual.unwrap_err().to_string();
                assert!(error.contains("submodule 'sub'"), "{name}: {error}");
            }
        }
    }
}

/// Bases that disagree are merged first, which can need the history that the
/// tips alone would not.
#[test]
fn submodules_are_checked_against_every_base() {
    let [one, two] = [1, 2].map(|digit| ObjectId::from_hex(digit.to_string().repeat(40).as_bytes()).unwrap());
    let side = |base, tip| {
        let mut side = SideChanges::default();
        if base != tip {
            side.submodules.insert("sub".into(), SubmoduleChange { base, tip });
        }
        side
    };
    let sides = |bases: [Option<ObjectId>; 2], ours, theirs| bases.map(|base| (side(base, ours), side(base, theirs)));
    let (one, two) = (Some(one), Some(two));
    assert_eq!(divergent_submodule(&sides([one, two], two, one)), Some("sub".into()));
    assert_eq!(divergent_submodule(&sides([one, two], None, one)), Some("sub".into()));
    assert_eq!(divergent_submodule(&sides([one, one], two, one)), None, "one side moved it");
    assert_eq!(divergent_submodule(&sides([one, one], two, two)), None, "both agree");
}

/// More paths than one command line holds, in the order they were asked.
#[test]
fn attributes_of_many_paths_are_read_in_batches() {
    let names: Vec<_> = (0..1200).map(|index| format!("{}/file-{index:04}.txt", "directory".repeat(12))).collect();
    let files: Vec<_> = names.iter().map(|name| Write(name, "0\n")).collect();
    let rule = [Write(".gitattributes", "file-1199.txt merge=custom\n")];
    let merge = Merge::new(true, &rule, &files, &[Write("other", "0\n")])
        .configure("[merge \"custom\"]\ndriver = false\n");
    merge.assert_rejected("merge.custom.driver", names.last().unwrap());
}

/// Live Git reads everything itself, drivers included.
fn a_live_merge_runs_the_drivers_of_its_checkout(altered: bool) {
    let merge = conflicting(altered, &[], &["a.txt", "b.txt", "c.txt"]);
    let repo = &merge.repo;
    repo.git(&["checkout", "--quiet", "ours"]);
    let marker = repo.root.join("marker");
    // An included file, whose path only the source directory can resolve.
    repo.write_git_file("drivers", format!("[merge \"custom\"]\ndriver = \"{}\"\n", marking(&marker)));
    repo.configure("[include]\npath = drivers\n");
    repo.write_git_file("info/attributes", "a.txt merge=custom\n");
    fs::write(repo.root.join(".gitattributes"), "b.txt merge=union\n").unwrap();
    repo.git(&["add", ".gitattributes"]);
    let index = fs::read(repo.git_dir().join("index")).unwrap();

    let opened = gix::open(&repo.root).unwrap();
    let context = ComparisonContext::capture_from(&opened, MergePolicy::LiveDrivers).unwrap();
    let (ours, theirs) = (merge.ids["ours"], merge.ids["theirs"]);
    let session = context.session(ours, theirs).unwrap();
    assert!(session.prepare_merge(ours, theirs, &[merge.ids["base"]]).unwrap().is_none());
    let (ours, theirs) = (ours.to_string(), theirs.to_string());
    let args = ["merge-tree", "--write-tree", "--name-only", "--no-messages", "-z", &ours, &theirs];
    let output = session.run(&args).unwrap();
    let paths: Vec<_> = output.stdout.split(|byte| *byte == 0).skip(1).collect();
    assert_eq!(paths, [&b"c.txt"[..], b""], "{altered}: {}", String::from_utf8_lossy(&output.stderr));
    assert!(marker.exists(), "altered={altered}");
    assert_eq!(fs::read(repo.git_dir().join("index")).unwrap(), index);
}

#[test]
fn unterminated_output_is_refused() {
    assert_eq!(records("test", b"").unwrap().count(), 0);
    assert_eq!(records("test", b"a\0\0b c\0").unwrap().collect::<Vec<_>>(), ["a", "", "b c"]);
    assert!(records("test", b"a\0b").is_err());
}
