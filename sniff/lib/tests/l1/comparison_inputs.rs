//! What a comparison and a conflict prediction answer for every shape of the
//! files they read besides the commits: Git configuration, `shallow`,
//! `info/grafts`, replacement refs and `info/alternates`.
//!
//! Each test edits one file of a repository whose unedited answer is asserted
//! first. By default a malformed file is an error that says where it is, with
//! no answer and no process started. The one exception is a setting that only
//! a merge reads: the counts remain and the merge is unknown.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use git2::{Oid, Repository, RepositoryInitOptions, Signature};
use sniff::filesystem::git::{
    Comparison, ComparisonContext, GitRepo, MergeDirection, MergePolicy, Prediction, merge_conflicts_with_branch_at,
};
use sniff::performance::{PerformanceCollector, counters, with_current_collector};
use tempfile::TempDir;

/// The files of one commit.
type Files<'a> = &'a [(&'a str, &'a str)];

/// `ours` (checked out) and `theirs`, each one commit after `base`.
struct Fixture {
    _dir: TempDir,
    /// The checkout, spelled as in error messages.
    root: PathBuf,
    repo: Repository,
    base: Oid,
    ours: Oid,
    theirs: Oid,
}

/// The two public answers, and the processes both took together.
#[derive(Debug)]
struct Answers {
    comparison: Result<Comparison, String>,
    paths: Result<Vec<PathBuf>, String>,
    processes: u64,
}

impl Fixture {
    fn new(base: Files<'_>, ours: Files<'_>, theirs: Files<'_>) -> Self {
        let dir = TempDir::new().expect("temp directory");
        let root = biscuit_file::canonicalize_simplified(dir.path()).expect("the real path").join("repo");
        let mut options = RepositoryInitOptions::new();
        let repo = Repository::init_opts(&root, options.initial_head("ours")).expect("repository");
        let base = commit(&repo, None, base, &[]);
        let ours = commit(&repo, Some("ours"), ours, &[base]);
        let theirs = commit(&repo, Some("theirs"), theirs, &[base]);
        Self { _dir: dir, root, repo, base, ours, theirs }
    }

    /// Both sides change `file`.
    fn conflicting() -> Self {
        Self::with_attributes("")
    }

    fn with_attributes(attributes: &str) -> Self {
        let files = |text| [(".gitattributes", attributes), ("file", text)];
        Self::new(&files("0\n"), &files("1\n"), &files("2\n"))
    }

    /// `ours` renames and slightly changes two files that `theirs` edits.
    /// Clean when Git compares all of them, which takes a limit above 1.
    fn renaming() -> Self {
        let text = |name: &str, first: &str, last: &str| {
            let middle: String = (0..20).map(|line| format!("{name} {line}\n")).collect();
            format!("{first}\n{middle}{last}\n")
        };
        let sides = [("0", "0"), ("1", "0"), ("0", "1")].map(|(first, last)| ["a", "b"].map(|n| text(n, first, last)));
        let [base, ours, theirs] = &sides;
        Self::new(
            &[("old-a", &base[0]), ("old-b", &base[1])],
            &[("new-a", &ours[0]), ("new-b", &ours[1])],
            &[("old-a", &theirs[0]), ("old-b", &theirs[1])],
        )
    }

    /// `ours` renames the directory `old` into which `theirs` adds a file.
    fn renaming_a_directory() -> Self {
        Self::new(
            &[("old/a", "a\n"), ("old/b", "b\n")],
            &[("new/a", "a\n"), ("new/b", "b\n")],
            &[("old/a", "a\n"), ("old/b", "b\n"), ("old/c", "c\n")],
        )
    }

    fn git_file(&self, path: &str) -> PathBuf {
        path.split('/').fold(self.root.join(".git"), |path, part| path.join(part))
    }

    fn write(&self, path: &str, content: impl AsRef<[u8]>) {
        let path = self.git_file(path);
        fs::create_dir_all(path.parent().expect("a parent")).expect("create directories");
        fs::write(path, content).expect("write a Git file");
    }

    /// The configuration as created, followed by `text`.
    fn configure(&self, text: &str) {
        let original = self.git_file("config.original");
        if !original.exists() {
            fs::copy(self.git_file("config"), &original).expect("keep the configuration");
        }
        let original = fs::read_to_string(original).expect("the original configuration");
        self.write("config", original + text);
    }

    fn answers(&self) -> Answers {
        self.answers_at(&self.root)
    }

    fn answers_at(&self, checkout: &Path) -> Answers {
        let collector = PerformanceCollector::new_shared();
        let (comparison, paths) = with_current_collector(Some(collector.clone()), || {
            let compare = || {
                let repo = GitRepo::discover(checkout)?.expect("a repository");
                ComparisonContext::capture(&repo, MergePolicy::CommittedOnly)?.compare(
                    &self.ours.to_string(),
                    &self.theirs.to_string(),
                    MergeDirection::IntoBranch,
                    Prediction::Requested,
                )
            };
            let comparison: sniff::Result<Comparison> = compare();
            (comparison, merge_conflicts_with_branch_at(checkout, "theirs"))
        });
        let report = collector.snapshot(Duration::ZERO);
        Answers {
            comparison: comparison.map_err(|error| error.to_string()),
            paths: paths.map_err(|error| error.to_string()),
            processes: report.counters.get(counters::PROC_SPAWNS).copied().unwrap_or(0),
        }
    }

    /// One commit on each side, and a merge that conflicts at `paths`.
    #[track_caller]
    fn assert_predicts(&self, paths: &[&str], case: &str) {
        assert_counts_and_paths(&self.answers(), (1, 1), paths, case);
    }

    /// The counts stay, and both the reason and the location are reported.
    #[track_caller]
    fn assert_merge_unknown(&self, reason: &str, case: &str) {
        let answers = self.answers();
        assert_eq!(answers.comparison, Ok(Comparison { ahead: 1, behind: 1, is_clean: None }), "{case}");
        let error = answers.paths.expect_err(case);
        assert!(error.contains(reason), "{case}: {error}");
        assert_eq!(answers.processes, 0, "{case}");
    }

    /// Neither request has an answer, and each error contains all of `parts`.
    #[track_caller]
    fn assert_refused(&self, parts: &[&str], case: &str) {
        let answers = self.answers();
        for error in [answers.comparison.map(drop).expect_err(case), answers.paths.map(drop).expect_err(case)] {
            assert!(parts.iter().all(|part| error.contains(part)), "{case}: {error}, not {parts:?}");
        }
        assert_eq!(answers.processes, 0, "{case}");
    }
}

#[track_caller]
fn assert_counts_and_paths(answers: &Answers, (ahead, behind): (usize, usize), paths: &[&str], case: &str) {
    let expected = Comparison { ahead, behind, is_clean: Some(paths.is_empty()) };
    assert_eq!(answers.comparison, Ok(expected), "{case}");
    assert_eq!(answers.paths, Ok(paths.iter().map(PathBuf::from).collect()), "{case}");
}

fn commit(repo: &Repository, branch: Option<&str>, files: Files<'_>, parents: &[Oid]) -> Oid {
    let mut index = git2::Index::new().expect("an index in memory");
    for (path, content) in files {
        let entry = git2::IndexEntry {
            ctime: git2::IndexTime::new(0, 0),
            mtime: git2::IndexTime::new(0, 0),
            dev: 0,
            ino: 0,
            mode: 0o100644,
            uid: 0,
            gid: 0,
            file_size: 0,
            id: repo.blob(content.as_bytes()).expect("a blob"),
            flags: 0,
            flags_extended: 0,
            path: path.as_bytes().to_vec(),
        };
        index.add(&entry).expect("an index entry");
    }
    let tree = repo.find_tree(index.write_tree_to(repo).expect("a tree")).expect("the tree");
    let parents: Vec<_> = parents.iter().map(|id| repo.find_commit(*id).expect("a parent")).collect();
    let author = Signature::new("Test", "test@example.com", &git2::Time::new(1_700_000_000, 0)).expect("an author");
    let reference = branch.map(|name| format!("refs/heads/{name}"));
    repo.commit(reference.as_deref(), &author, &author, "commit", &tree, &parents.iter().collect::<Vec<_>>())
        .expect("a commit")
}

const NOWHERE: &str = "1234567890123456789012345678901234567890";

// Git configuration, as a file. `merge.default = union` keeps both sides'
// lines, so a clean answer proves that the value was read.

#[test]
fn configuration_syntax_is_read_as_git_does() {
    let fixture = Fixture::conflicting();
    fixture.assert_predicts(&["file"], "control");
    fixture.write("more", "[merge]\ndefault = union\n");
    for (text, clean) in [
        ("[merge]\ndefault = union\n", true),
        ("[merge]\ndefault = text\ndefault = union\n", true),
        ("[merge]\ndefault = union\n[merge]\ndefault = text\n", false),
        ("[merge] default = \"union\" ; quoted\n", true),
        ("[MERGE]\nDefault = un\\\nion\n", true),
        ("[merge]\r\ndefault = union\r\n", true),
        ("[merge]\ndefault = union", true),
        ("[include]\npath = more\n", true),
        ("[include]\npath = more\n[merge]\ndefault = text\n", false),
        ("[merge]\ndefault = text\n[include]\npath = more\n", true),
        ("[include]\npath = absent\n", false),
        // Not a driver Git knows, so its own text merge applies.
        ("[merge]\ndefault = null\n", false),
        ("[merge]\ndefault =\n", false),
    ] {
        fixture.configure(text);
        fixture.assert_predicts(if clean { &[] } else { &["file"] }, text);
    }
}

#[test]
fn malformed_configuration_is_refused_with_its_place() {
    let fixture = Fixture::conflicting();
    fixture.assert_predicts(&["file"], "control");
    let config = fixture.git_file("config");
    let line = fs::read_to_string(&config).expect("configuration").lines().count() + 2;
    for text in ["[merge]\n]\n", "[merge]\n= union\n", "[merge]\n[merge\n", "[merge]\ndefault = \"union\n"] {
        fixture.configure(text);
        fixture.assert_refused(&[&format!("{}:{line}: ", config.display())], text);
    }
    fixture.write("more", "[merge]\ndefault = text\n]\n");
    fixture.configure("[include]\npath = more\n");
    fixture.assert_refused(&[&format!("{}:3: ", fixture.git_file("more").display())], "an included file");
}

#[test]
fn a_worktree_has_the_last_word_on_a_setting() {
    let fixture = Fixture::conflicting();
    let linked = fixture.root.with_file_name("linked");
    fixture.repo.worktree("linked", &linked, None).expect("a linked worktree");
    let linked_repo = Repository::open(&linked).expect("the linked worktree");
    commit(&linked_repo, Some("linked"), &[(".gitattributes", ""), ("file", "1\n")], &[fixture.ours]);
    fixture.configure("[extensions]\nworktreeConfig = true\n[merge]\ndefault = text\n");
    assert_eq!(fixture.answers_at(&linked).comparison.map(|answer| answer.is_clean), Ok(Some(false)), "control");

    fixture.write("worktrees/linked/config.worktree", "[merge]\ndefault = union\n");
    let answers = fixture.answers_at(&linked);
    assert_eq!(answers.comparison.map(|answer| answer.is_clean), Ok(Some(true)));
    assert_eq!(answers.paths, Ok(vec![]));
    fixture.assert_predicts(&["file"], "the main checkout keeps its own");
}

// Each kind of value, once through every shape.

#[test]
fn a_boolean_has_gits_spellings() {
    let fixture = Fixture::conflicting();
    for (value, on) in [
        ("", true),
        (" =", false),
        (" = no", false),
        (" = OFF", false),
        (" = 0", false),
        (" = Yes", true),
        (" = on", true),
        (" = 1", true),
        (" = -2", true),
    ] {
        fixture.configure(&format!("[merge]\nrenormalize{value}\n"));
        match on {
            true => fixture.assert_merge_unknown("merge.renormalize", value),
            false => fixture.assert_predicts(&["file"], value),
        }
    }
    for value in ["null", "maybe", "true x", "1.5"] {
        fixture.configure(&format!("[merge]\nrenormalize = {value}\n"));
        fixture.assert_merge_unknown(&format!("invalid value '{value}' for 'merge.renormalize'"), value);
    }
}

#[test]
fn a_limit_is_a_nonnegative_integer() {
    let fixture = Fixture::renaming();
    fixture.assert_predicts(&[], "control");
    for (value, clean) in [("1", false), ("0", true), ("2k", true), ("2147483647", true)] {
        fixture.configure(&format!("[merge]\nrenameLimit = {value}\n"));
        fixture.assert_predicts(if clean { &[] } else { &["old-a", "old-b"] }, value);
    }
    for (text, shown) in [
        ("", "(no value)"),
        (" =", "''"),
        (" = null", "'null'"),
        (" = -1", "'-1'"),
        (" = 2147483648", "'2147483648'"),
        (" = 2g", "'2g'"),
        (" = 1 2", "'1 2'"),
    ] {
        fixture.configure(&format!("[merge]\nrenameLimit{text}\n"));
        fixture.assert_merge_unknown(&format!("invalid value {shown} for 'merge.renameLimit'"), text);
    }
}

#[test]
fn directory_renames_have_three_modes() {
    let fixture = Fixture::renaming_a_directory();
    fixture.assert_predicts(&["new/c"], "control");
    for (value, paths) in [
        ("", &[][..]),
        (" = true", &[]),
        (" = Conflict", &["new/c"]),
    ] {
        fixture.configure(&format!("[merge]\ndirectoryRenames{value}\n"));
        fixture.assert_predicts(paths, value);
    }
    for value in ["null", "some"] {
        fixture.configure(&format!("[merge]\ndirectoryRenames = {value}\n"));
        fixture.assert_merge_unknown(&format!("invalid value '{value}' for 'merge.directoryRenames'"), value);
    }
}

// Each remaining key, once for its effect and once for a value Git rejects.

#[test]
fn rename_detection_is_decided_by_both_sections() {
    let fixture = Fixture::renaming();
    let both = &["old-a", "old-b"][..];
    for (text, paths) in [
        ("[merge]\nrenames = false\n", both),
        ("[diff]\nrenames = false\n", both),
        ("[diff]\nrenames = false\n[merge]\nrenames = Copies\n", &[]),
        ("[diff]\nrenames = copy\n", &[]),
        ("[diff]\nrenameLimit = 1\n", both),
        ("[diff]\nrenameLimit = 1\n[merge]\nrenameLimit = 0\n", &[]),
    ] {
        fixture.configure(text);
        fixture.assert_predicts(paths, text);
    }
    for (key, text) in [
        ("merge.renames", "[merge]\nrenames = moves\n"),
        ("diff.renames", "[diff]\nrenames = moves\n"),
        ("diff.renameLimit", "[diff]\nrenameLimit = few\n"),
    ] {
        fixture.configure(text);
        fixture.assert_merge_unknown(&format!("for '{key}'"), text);
    }
}

#[test]
fn settings_that_leave_this_merge_alone_are_still_checked() {
    let fixture = Fixture::conflicting();
    for (text, key) in [
        ("[merge]\nconflictStyle = zdiff3\n", None),
        ("[merge]\nconflictStyle = diff4\n", Some("merge.conflictStyle")),
        ("[core]\nignoreCase = false\n", None),
        ("[core]\nignoreCase = null\n", Some("core.ignoreCase")),
        ("[merge]\ndefault\n", Some("merge.default")),
    ] {
        fixture.configure(text);
        match key {
            None => fixture.assert_predicts(&["file"], text),
            Some(key) => fixture.assert_merge_unknown(&format!("for '{key}'"), text),
        }
    }
}

#[test]
fn a_configured_program_blocks_only_the_paths_that_select_it() {
    let fixture = Fixture::with_attributes("file merge=custom filter=custom\n");
    fixture.assert_predicts(&["file"], "control");
    for (section, key) in [("merge", "driver"), ("filter", "process"), ("filter", "clean"), ("filter", "smudge")] {
        for command in [" = false", " =", ""] {
            let text = format!("[{section} \"custom\"]\n{key}{command}\n");
            fixture.configure(&text);
            fixture.assert_merge_unknown(&format!("{section}.custom.{key}"), &text);
        }
        fixture.configure(&format!("[{section} \"other\"]\n{key} = false\n"));
        fixture.assert_predicts(&["file"], section);
    }
}

/// Both decide what the history is, so nothing is counted without them.
#[test]
fn settings_that_decide_the_history_refuse_the_comparison() {
    let fixture = Fixture::conflicting();
    let replacement = commit(&fixture.repo, None, &[(".gitattributes", ""), ("file", "0\n")], &[fixture.base]);
    fixture.write(&format!("refs/replace/{}", fixture.theirs), format!("{replacement}\n"));
    fixture.assert_predicts(&[], "control: the replacement changes nothing");
    fixture.configure("[core]\nuseReplaceRefs = false\n");
    fixture.assert_predicts(&["file"], "replacements disabled");
    fixture.configure("[core]\nuseReplaceRefs = perhaps\n");
    fixture.assert_refused(&["invalid value 'perhaps' for 'core.useReplaceRefs'"], "core.useReplaceRefs");

    let version = "[core]\nrepositoryFormatVersion = 1\n[extensions]\nrefStorage";
    fixture.configure(&format!("{version} = files\n"));
    fixture.assert_predicts(&[], "extensions.refStorage = files");
    fixture.configure(&format!("{version} = null\n"));
    fixture.assert_refused(&["extensions.refStorage", "'null'"], "extensions.refStorage");
}

// The files that change the history or the objects.

#[test]
fn a_shallow_file_is_a_list_of_commits() {
    let fixture = Fixture::conflicting();
    let base = fixture.base;
    for content in ["".to_owned(), format!("{base}\n"), format!("{base}"), format!("{base}\r\n"), format!("{base}\n{base}\n")]
    {
        fixture.write("shallow", &content);
        fixture.assert_predicts(&["file"], &content);
    }
    let place = fixture.git_file("shallow").display().to_string();
    for (bad, line) in [
        (format!("{base}\n{}\n", &NOWHERE[..39]), 2),
        (format!("{base} x\n"), 1),
        (format!("{base}\n\n{base}\n"), 2),
        (format!("{base}{}\n", &NOWHERE[..24]), 1),
        ("null\n".to_owned(), 1),
    ] {
        fixture.write("shallow", &bad);
        fixture.assert_refused(&[&format!("{place}:{line}: ")], &bad);
    }
}

#[test]
fn a_graft_file_gives_commits_other_parents() {
    let fixture = Fixture::conflicting();
    let (base, ours, theirs) = (fixture.base, fixture.ours, fixture.theirs);
    for content in ["".to_owned(), "# only a comment\n\n".to_owned(), format!("{theirs} {base}\r\n# end")] {
        fixture.write("info/grafts", &content);
        fixture.assert_predicts(&["file"], &content);
    }
    fixture.write("info/grafts", format!("{theirs} {ours}"));
    assert_counts_and_paths(&fixture.answers(), (0, 1), &[], "theirs follows ours");
    fixture.write("info/grafts", format!("{theirs}\n"));
    let answers = fixture.answers();
    assert_eq!(answers.comparison, Ok(Comparison { ahead: 2, behind: 1, is_clean: Some(false) }), "a new root");
    assert!(answers.paths.expect_err("unrelated").contains("no common ancestor"));

    let place = fixture.git_file("info/grafts").display().to_string();
    for (bad, line, reason) in [
        (format!("{theirs} {base}\n{theirs} {base}\n"), 2, "a second graft"),
        (format!("#\n{theirs} {}\n", &NOWHERE[..39]), 2, "full commit IDs"),
        (format!("{theirs} {base} x\n"), 1, "full commit IDs"),
        (format!("{theirs} {NOWHERE}\n"), 1, "not a commit"),
        ("null\n".to_owned(), 1, "full commit IDs"),
    ] {
        fixture.write("info/grafts", &bad);
        fixture.assert_refused(&[&format!("{place}:{line}: "), reason], &bad);
    }
}

#[test]
fn a_replacement_ref_holds_one_object_id() {
    let fixture = Fixture::conflicting();
    let theirs = fixture.theirs;
    let harmless = commit(&fixture.repo, None, &[(".gitattributes", ""), ("file", "0\n")], &[fixture.base]);
    let conflicting = commit(&fixture.repo, None, &[(".gitattributes", ""), ("file", "3\n")], &[fixture.base]);
    let blob = fixture.repo.blob(b"text").expect("a blob");
    let name = format!("refs/replace/{theirs}");

    fixture.write("packed-refs", format!("# pack-refs with: peeled fully-peeled sorted \n{harmless} {name}\n"));
    fixture.assert_predicts(&[], "packed");
    fixture.write(&name, format!("{conflicting}\n"));
    fixture.assert_predicts(&["file"], "a loose ref outranks the packed one");
    for content in [format!("{harmless}"), format!("{harmless}\r\n")] {
        fixture.write(&name, &content);
        fixture.assert_predicts(&[], &content);
    }

    for (bad, reason) in [
        ("".to_owned(), ""),
        ("null\n".to_owned(), ""),
        (format!("{}\n", &NOWHERE[..39]), ""),
        ("ref: refs/heads/ours\n".to_owned(), "symbolic"),
        (format!("{NOWHERE}\n"), "does not exist"),
        (format!("{blob}\n"), "another type"),
        (format!("{theirs}\n"), "circular"),
    ] {
        fixture.write(&name, &bad);
        fixture.assert_refused(&[&theirs.to_string(), reason], &bad);
    }
    fs::remove_file(fixture.git_file(&name)).expect("remove the loose ref");

    // One bad entry, loose or packed, spoils the good one.
    fixture.write("refs/replace/short", format!("{harmless}\n"));
    fixture.assert_refused(&["refs/replace/short"], "a name that is no object ID");
    fs::remove_file(fixture.git_file("refs/replace/short")).expect("remove the bad ref");
    fixture.write("packed-refs", format!("{} {name}\n", &NOWHERE[..39]));
    fixture.assert_refused(&["Invalid packed reference", &name, "line=1"], "a truncated packed ref");
}

#[test]
fn an_alternates_file_is_a_list_of_directories() {
    let fixture = Fixture::conflicting();
    let theirs = fixture.theirs.to_string();
    let store = fixture.git_file("objects");
    let borrowed = fixture.root.join("borrowed");
    fs::create_dir_all(borrowed.join(&theirs[..2])).expect("another store");
    let object = Path::new(&theirs[..2]).join(&theirs[2..]);
    fs::rename(store.join(&object), borrowed.join(&object)).expect("move the commit");
    let alternates = "objects/info/alternates";
    let path = borrowed.to_str().expect("a UTF-8 path").replace('\\', "/");

    for content in [
        format!("{path}\n"),
        format!("# borrowed\n\n{path}"),
        format!("\"{path}\"\n"),
        format!("{path}\n{path}\n"),
        "../../borrowed\n".to_owned(),
    ] {
        fixture.write(alternates, &content);
        fixture.assert_predicts(&["file"], &content);
    }
    fixture.write(alternates, "");
    fixture.assert_refused(&[&theirs], "an empty file lends nothing");

    let place = fixture.git_file(alternates).display().to_string();
    for bad in ["../../nowhere\n", "\"../../borrowed\n", "\"../../borrowed\"x\n", "null\n"] {
        fixture.write(alternates, format!("{path}\n{bad}"));
        fixture.assert_refused(&[&format!("{place}:2: ")], bad);
    }
    // On Unix gix does not open a repository with this one. Its error names the
    // store, without the line.
    fixture.write(alternates, format!("{path}\n../config\n"));
    fixture.assert_refused(&["../config"], "a file");
}
