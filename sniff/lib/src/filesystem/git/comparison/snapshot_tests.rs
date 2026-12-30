//! Every input is made by the real Git, or is a file Git reads, edited by
//! hand. Capture is checked through `ComparisonContext`.

use std::fs;

use super::super::test_support::{Change, Repo, capture_at};
use super::super::{ComparisonContext, MergePolicy};
use super::*;

const ABSENT: &str = "1234567890123456789012345678901234567890";

fn capture(repo: &Repo) -> Result<ComparisonContext> {
    repo.capture(MergePolicy::CommittedOnly)
}

fn refusal(repo: &Repo) -> String {
    capture(repo).expect_err("the capture succeeds").to_string()
}

/// Three commits in a row, named by their position.
fn chain() -> (Repo, [ObjectId; 3]) {
    let repo = Repo::new();
    let ids = repo.import(&[
        ("one", &[], &[Change::Write("file", "1\n")]),
        ("two", &["one"], &[Change::Write("file", "2\n")]),
        ("three", &["two"], &[Change::Write("file", "3\n")]),
    ]);
    (repo, ["one", "two", "three"].map(|name| ids[name]))
}

#[test]
fn a_plain_repository_has_no_altered_history() {
    let (repo, ids) = chain();
    let context = capture(&repo).unwrap();
    let snapshot = &context.snapshot;
    assert!(!snapshot.alters_history() && !snapshot.has_promisor);
    assert_eq!((&snapshot.shallow, &snapshot.grafts), (&None, &None));
    assert_eq!(snapshot.work_tree.as_ref(), Some(&repo.root));
    assert_eq!(snapshot.object_stores, [repo.git_dir().join("objects")]);
    assert_eq!(snapshot.commit(&ids[0].to_string()).unwrap(), ids[0]);
}

#[test]
fn only_full_ids_of_commits_are_accepted() {
    let (repo, ids) = chain();
    let blob = repo.object_id("one:file");
    let context = capture(&repo).unwrap();
    let cases = [
        ("one", "not a full commit ID"),
        ("", "not a full commit ID"),
        (&ids[0].to_string()[..39], "not a full commit ID"),
        (&blob.to_string(), "not a commit"),
        (ABSENT, "does not exist"),
    ];
    for (id, reason) in cases {
        let error = context.snapshot.commit(id).unwrap_err().to_string();
        assert!(error.contains(reason), "{id}: {error}");
    }
}

/// Loose and packed refs, a chain, and replaced trees and blobs.
#[test]
fn replacements_are_captured_as_direct_pairs() {
    let (repo, [one, two, three]) = chain();
    let (tree, other_tree) = (repo.object_id("one^{tree}"), repo.object_id("two^{tree}"));
    let (blob, other_blob) = (repo.object_id("one:file"), repo.object_id("two:file"));
    repo.git(&["replace", &one.to_string(), &two.to_string()]);
    repo.git(&["replace", &tree.to_string(), &other_tree.to_string()]);
    repo.git(&["pack-refs", "--all", "--prune"]);
    repo.git(&["replace", &two.to_string(), &three.to_string()]);
    repo.git(&["replace", &blob.to_string(), &other_blob.to_string()]);

    let context = capture(&repo).unwrap();
    let expected = BTreeMap::from([(one, two), (two, three), (tree, other_tree), (blob, other_blob)]);
    assert_eq!(context.snapshot.replacements, expected);
    assert!(context.snapshot.alters_history());

    // A loose ref outranks the packed one of the same name.
    repo.git(&["replace", "--force", &one.to_string(), &three.to_string()]);
    assert_eq!(capture(&repo).unwrap().snapshot.replacements[&one], three);

    repo.configure("[core]\nuseReplaceRefs = false\n");
    assert!(!capture(&repo).unwrap().snapshot.alters_history());
    repo.configure("[core]\nuseReplaceRefs = perhaps\n");
    let error = capture(&repo).unwrap_err();
    assert!(
        matches!(&error, SniffError::InvalidGitConfig { key: "core.useReplaceRefs", value, .. } if value == "'perhaps'"),
        "{error}"
    );
}

/// The limit is Git's own: it refuses exactly the chain this refuses.
#[test]
fn a_chain_is_followed_as_far_as_git_does() {
    let repo = Repo::new();
    let names = ["a", "b", "c", "d", "e", "f"];
    let commits = names.map(|name| (name, &[][..], &[][..]));
    let ids = repo.import(&commits);
    for (accepted, pair) in [true, true, true, true, false].into_iter().zip(names.windows(2)) {
        repo.write_git_file(&format!("refs/replace/{}", ids[pair[0]]), format!("{}\n", ids[pair[1]]));
        let first = ids["a"].to_string();
        assert_eq!(repo.try_git(&["cat-file", "commit", &first]).status.success(), accepted, "Git at {pair:?}");
        assert_eq!(capture(&repo).is_ok(), accepted, "capture at {pair:?}");
    }
    assert!(refusal(&repo).contains("longer than Git follows"));
}

#[test]
fn a_replacement_that_cannot_be_followed_is_named() {
    let (repo, [one, two, _]) = chain();
    let blob = repo.object_id("one:file");
    let cases = [
        (one.to_string(), format!("{two}\n{ABSENT}"), None),
        (one.to_string(), format!("{ABSENT}\n"), Some("does not exist")),
        (one.to_string(), format!("{one}\n"), Some("circular")),
        (one.to_string(), format!("{blob}\n"), Some("another type")),
        (one.to_string(), "ref: refs/heads/two\n".to_string(), Some("symbolic")),
        (one.to_string(), "garbage\n".to_string(), Some("replace")),
        (one.to_string(), String::new(), Some("replace")),
        ("short".to_string(), format!("{two}\n"), Some("refs/replace/short: the name")),
        (format!("nested/{one}"), format!("{two}\n"), Some("the name")),
    ];
    for (name, content, reason) in cases {
        // The control row: Git, too, reads only the first line.
        repo.write_git_file(&format!("refs/replace/{name}"), &content);
        match reason {
            None => assert_eq!(capture(&repo).unwrap().snapshot.replacements[&one], two),
            Some(reason) => {
                let error = refusal(&repo);
                assert!(error.contains(reason), "{name} {content:?}: {error}");
            }
        }
        fs::remove_dir_all(repo.git_dir().join("refs/replace")).unwrap();
    }
    // One bad entry rejects the good ones with it.
    repo.write_git_file(&format!("refs/replace/{one}"), format!("{two}\n"));
    repo.write_git_file(&format!("refs/replace/{two}"), format!("{ABSENT}\n"));
    assert!(refusal(&repo).contains(ABSENT));
}

#[test]
fn a_linked_worktree_has_its_own_configuration_and_shares_the_rest() {
    let (repo, [one, two, _]) = chain();
    repo.configure("[extensions]\nworktreeConfig = true\n[merge]\ndefault = binary\n");
    let linked = repo.root.with_file_name("linked");
    repo.git(&["worktree", "add", "--quiet", "--detach", &linked.to_string_lossy(), "two"]);
    let git_dir = repo.git_dir().join("worktrees").join("linked");
    fs::write(git_dir.join("config.worktree"), "[merge]\ndefault = union\n").unwrap();
    repo.git(&["replace", &one.to_string(), &two.to_string()]);

    let main = capture(&repo).unwrap();
    let context = capture_at(&linked, MergePolicy::CommittedOnly).unwrap();
    let default = |context: &ComparisonContext| {
        context.snapshot.merge_settings().unwrap().default_driver.as_ref().unwrap().to_string()
    };
    assert_eq!((default(&main), default(&context)), ("binary".to_string(), "union".to_string()));
    let snapshot = &context.snapshot;
    assert_eq!((&snapshot.git_dir, &snapshot.common_dir), (&git_dir, &repo.git_dir()));
    assert_eq!(snapshot.work_tree.as_ref(), Some(&linked));
    assert_eq!(snapshot.replacements, main.snapshot.replacements);
    assert_eq!(snapshot.object_stores, main.snapshot.object_stores);
    assert!(!main.same_inputs(&context));
}

#[test]
fn an_included_file_counts_as_configuration() {
    let (repo, _) = chain();
    repo.write_git_file("more", "[merge]\nrenameLimit = 12\n");
    repo.configure("[merge]\nrenameLimit = 7\n[include]\npath = more\n");
    let opened = gix::open(&repo.root).unwrap();
    let context = ComparisonContext::capture_from(&opened, MergePolicy::CommittedOnly).unwrap();
    assert_eq!(context.snapshot.merge_settings().unwrap().rename_limit, Some(12));
}

/// A capture that succeeds has every object Git has; the rest is refused.
#[test]
fn alternates_are_readable_or_refuse_the_capture() {
    let (far, near, repo) = (Repo::new(), Repo::new(), Repo::new());
    let ids = far.import(&[("only", &[], &[])]);
    let id = ids["only"].to_string();
    let stores = [&repo, &near, &far].map(|repo| repo.git_dir().join("objects"));
    let borrow = |repo: &Repo, entries: &str| repo.write_git_file("objects/info/alternates", entries);
    borrow(&repo, &format!("{}\n", stores[1].display()));
    borrow(&near, &format!("{}\n", stores[2].display()));
    let snapshot = capture(&repo).unwrap().snapshot;
    assert_eq!(snapshot.object_stores, stores);
    assert!(snapshot.commit(&id).is_ok());

    fs::rename(&stores[2], near.root.join("far")).unwrap();
    borrow(&near, "../../far\n");
    assert_eq!(repo.git(&["cat-file", "-t", &id]), "commit");
    let error = refusal(&repo);
    assert!(error.contains("relative path in another store's alternates"), "{error}");

    borrow(&near, "../../far\n../../nowhere\n");
    assert!(refusal(&repo).contains("alternates:2: "), "{}", refusal(&repo));
}

#[test]
fn other_storage_formats_are_refused() {
    let (repo, _) = chain();
    repo.configure("[core]\nrepositoryFormatVersion = 1\n[extensions]\nrefStorage = files\n");
    capture(&repo).unwrap();
    for format in ["reftable", "reftable:///elsewhere", ""] {
        repo.configure(&format!("[extensions]\nrefStorage = {format}\n"));
        let error = refusal(&repo);
        assert!(error.contains(&format!("extensions.refStorage: the ref format '{format}'")), "{error}");
    }

    let sha256 = Repo::init(&["--object-format=sha256"]);
    // gix refuses to open it, unless another crate enables its support.
    if let Ok(opened) = gix::open_opts(&sha256.root, gix::open::Options::isolated()) {
        let error = ComparisonContext::capture_from(&opened, MergePolicy::CommittedOnly).unwrap_err().to_string();
        assert!(error.contains("sha256"), "{error}");
    }
}

#[test]
fn environment_overrides_are_refused_by_name() {
    let (repo, _) = chain();
    let opened = gix::open_opts(&repo.root, gix::open::Options::isolated()).unwrap();
    assert!(RepositorySnapshot::capture_with(&opened, |_| None).is_ok());
    for name in UNSUPPORTED_OVERRIDES {
        // Set and empty still changes what Git does for some of them.
        let error = RepositorySnapshot::capture_with(&opened, |asked| (asked == name).then(OsString::new));
        let error = error.unwrap_err().to_string();
        assert!(error.contains(&format!("{name} is set")), "{error}");
    }
}

#[test]
fn shallow_files_are_kept_as_they_are_or_refused_with_the_line() {
    let (repo, [one, two, _]) = chain();
    for (content, boundary) in [
        (String::new(), false),
        (format!("{two}\n"), true),
        (format!("{two}\r\n{one}"), true),
        (format!("{two}\n{two}\n"), true),
        // Harmless to Git as well.
        (format!("{ABSENT}\n"), true),
    ] {
        repo.write_git_file("shallow", &content);
        let context = capture(&repo).unwrap();
        assert_eq!(context.snapshot.shallow.as_deref(), Some(content.as_bytes()));
        assert_eq!(context.snapshot.alters_history(), boundary, "{content:?}");
    }
    for (bad, line) in [
        (format!("{two}\n{}\n", &one.to_string()[..39]), 2),
        (format!("{two} \n"), 1),
        (format!("{two}\n\n{one}\n"), 2),
        (format!("{two}{}\n", &one.to_string()[..24]), 1),
        ("null\n".to_string(), 1),
    ] {
        repo.write_git_file("shallow", &bad);
        let place = format!("{}:{line}: ", repo.git_dir().join("shallow").display());
        assert!(refusal(&repo).contains(&place), "{bad:?}: {}", refusal(&repo));
    }
}

#[test]
fn graft_files_are_kept_as_they_are_or_refused_with_the_line() {
    let (repo, [one, two, three]) = chain();
    let blob = repo.object_id("one:file");
    for (content, grafts) in [
        (String::new(), false),
        ("# only a comment\n\n".to_string(), false),
        (format!("# new root\n{three}\n\n{two} {one}"), true),
        (format!("{three} {one} {two}\r\n"), true),
        (format!("{ABSENT} {blob}\n"), true),
    ] {
        repo.write_git_file("info/grafts", &content);
        let context = capture(&repo).unwrap();
        assert_eq!(context.snapshot.grafts.as_deref(), Some(content.as_bytes()));
        assert_eq!(context.snapshot.alters_history(), grafts, "{content:?}");
    }
    for (bad, line, reason) in [
        (format!("{three} {one}\n{three} {two}\n"), 2, "second graft"),
        (format!("#\n{three} {}\n", &one.to_string()[..39]), 2, "full commit IDs"),
        (format!("{three}  {one}\n"), 1, "full commit IDs"),
        (format!("{three} {one} x\n"), 1, "full commit IDs"),
        (format!("{three} {ABSENT}\n"), 1, "not a commit"),
        (format!("{three} {blob}\n"), 1, "not a commit"),
    ] {
        repo.write_git_file("info/grafts", &bad);
        let place = format!("{}:{line}: ", repo.git_dir().join("info").join("grafts").display());
        let error = refusal(&repo);
        assert!(error.contains(&place) && error.contains(reason), "{bad:?}: {error}");
    }
}

#[test]
fn every_sign_of_a_partial_clone_is_recognized() {
    let (repo, _) = chain();
    let original = fs::read(repo.git_dir().join("config")).unwrap();
    for (config, expected) in [
        ("[remote \"origin\"]\nurl = x\n", false),
        ("[remote \"origin\"]\npromisor = false\n", false),
        ("[remote \"origin\"]\npromisor = true\n", true),
        ("[remote \"origin\"]\npromisor\n", true),
        ("[remote \"origin\"]\npromisor = unclear\n", true),
        ("[remote \"origin\"]\npartialclonefilter = blob:none\n", true),
        ("[extensions]\npartialClone = origin\n", true),
    ] {
        repo.write_git_file("config", &original);
        repo.configure(config);
        assert_eq!(capture(&repo).unwrap().snapshot.has_promisor, expected, "{config}");
    }
    repo.write_git_file("config", &original);
    let opened = gix::open_opts(&repo.root, gix::open::Options::isolated()).unwrap();
    for (inherited, expected) in [("'user.name'='x'", false), ("'remote.o.Promisor'='true'", true)] {
        let env = |name: &str| (name == "GIT_CONFIG_PARAMETERS").then(|| inherited.into());
        assert_eq!(RepositorySnapshot::capture_with(&opened, env).unwrap().has_promisor, expected);
    }
    repo.write_git_file("objects/pack/pack-1.promisor", "");
    assert!(capture(&repo).unwrap().snapshot.has_promisor);
}

/// A setting only a merge reads must not cost the caller the counts.
#[test]
fn an_invalid_merge_setting_is_kept_for_the_prediction() {
    let (repo, _) = chain();
    repo.configure("[merge]\nrenameLimit = many\n");
    let error = capture(&repo).unwrap().snapshot.merge_settings().unwrap_err();
    assert!(
        matches!(&error, SniffError::InvalidGitConfig { key: "merge.renameLimit", value, path }
            if value == "'many'" && *path == repo.root),
        "{error}"
    );
}

#[test]
fn any_changed_input_makes_another_capture() {
    let (repo, [one, two, three]) = chain();
    let mut before = capture(&repo).unwrap();
    assert!(before.same_inputs(&before.clone()));
    assert!(before.same_inputs(&capture(&repo).unwrap()));
    assert!(!before.same_inputs(&repo.capture(MergePolicy::LiveDrivers).unwrap()));

    // A moved branch is no input: the commits are named with each request.
    repo.git(&["update-ref", "refs/heads/one", &three.to_string()]);
    assert!(before.same_inputs(&capture(&repo).unwrap()));

    let other = Repo::new();
    let changes: [(&str, &dyn Fn()); 6] = [
        ("configuration", &|| repo.configure("[merge]\nrenames = false\n")),
        ("replacement", &|| drop(repo.git(&["replace", &one.to_string(), &two.to_string()]))),
        ("shallow", &|| repo.write_git_file("shallow", "")),
        ("grafts", &|| repo.write_git_file("info/grafts", format!("{three}\n"))),
        ("promisor", &|| repo.write_git_file("objects/pack/pack-1.promisor", "")),
        ("alternates", &|| {
            repo.write_git_file("objects/info/alternates", other.git_dir().join("objects").to_str().unwrap())
        }),
    ];
    for (name, change) in changes {
        change();
        let after = capture(&repo).unwrap();
        assert!(!before.same_inputs(&after) && !after.same_inputs(&before), "{name}");
        before = after;
    }
}
