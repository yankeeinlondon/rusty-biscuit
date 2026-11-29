//! `ChangedCheckout` preflight and `capture_changed_sources`: which changed
//! paths are eligible on each side, what each side holds, and the I/O the
//! capture performs.
//!
//! Fixture repositories are built with `git2` on an explicit `main` branch,
//! opening a fresh handle per mutation (libgit2 caches one index per
//! handle), as `tree-hugger-cli`'s `changed` tests do.

use std::path::{Path, PathBuf};

use tempfile::TempDir;
use tree_hugger::package::capture::{BaseSide, ChangedSource, CurrentSide, capture_changed_sources};
use tree_hugger::package::checkout::{ChangeRequestError, ChangedBase, ChangedCheckout, StatusPolicy};
use tree_hugger::scanner::SourceSelection;
use tree_hugger::{ProgrammingLanguage, file_identity, work_counters};

const MAIN: &str = "refs/heads/main";

struct Repo {
    dir: TempDir,
}

impl Repo {
    fn committed(files: &[(&str, &str)]) -> Self {
        let dir = TempDir::new().unwrap();
        let mut opts = git2::RepositoryInitOptions::new();
        opts.initial_head(MAIN);
        git2::Repository::init_opts(dir.path(), &opts).unwrap();
        let repo = Self { dir };
        repo.commit(files);
        repo
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, relative: &str, contents: &str) {
        let full = self.path().join(relative);
        std::fs::create_dir_all(full.parent().unwrap()).unwrap();
        std::fs::write(full, contents).unwrap();
    }

    fn remove(&self, relative: &str) {
        std::fs::remove_file(self.path().join(relative)).unwrap();
    }

    fn stage(&self, relative: &str) {
        let repo = git2::Repository::open(self.path()).unwrap();
        let mut index = repo.index().unwrap();
        index.add_path(Path::new(relative)).unwrap();
        index.write().unwrap();
    }

    /// Writes and stages `files`, then commits the index on `main`.
    fn commit(&self, files: &[(&str, &str)]) -> git2::Oid {
        for (path, contents) in files {
            self.write(path, contents);
            self.stage(path);
        }
        self.commit_index()
    }

    fn commit_index(&self) -> git2::Oid {
        let repo = git2::Repository::open(self.path()).unwrap();
        let signature = git2::Signature::now("capture fixture", "fixture@example.com").unwrap();
        let tree = repo.find_tree(repo.index().unwrap().write_tree().unwrap()).unwrap();
        let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
        let parents: Vec<&git2::Commit> = parent.iter().collect();
        repo.commit(Some(MAIN), &signature, &signature, "fixture", &tree, &parents).unwrap()
    }

    /// Adds an index entry of `mode` at `path` naming `id`, without touching
    /// the disk.
    fn stage_entry(&self, path: &[u8], mode: u32, id: git2::Oid) {
        let repo = git2::Repository::open(self.path()).unwrap();
        let mut index = repo.index().unwrap();
        index
            .add(&git2::IndexEntry {
                ctime: git2::IndexTime::new(0, 0),
                mtime: git2::IndexTime::new(0, 0),
                dev: 0,
                ino: 0,
                mode,
                uid: 0,
                gid: 0,
                file_size: 0,
                id,
                flags: 0,
                flags_extended: 0,
                path: path.to_vec(),
            })
            .unwrap();
        index.write().unwrap();
    }

    fn remove_index_entry(&self, path: &Path) {
        let repo = git2::Repository::open(self.path()).unwrap();
        let mut index = repo.index().unwrap();
        index.remove_path(path).unwrap();
        index.write().unwrap();
    }

    fn blob(&self, contents: &[u8]) -> git2::Oid {
        git2::Repository::open(self.path()).unwrap().blob(contents).unwrap()
    }

    fn checkout(&self) -> ChangedCheckout {
        ChangedCheckout::preflight(self.path(), ChangedBase::Omitted, StatusPolicy::Symbols).unwrap()
    }

    fn selection(&self) -> SourceSelection {
        SourceSelection {
            root: self.path().to_path_buf(),
            ..SourceSelection::default()
        }
    }

    fn capture(&self, selection: &SourceSelection) -> Vec<ChangedSource> {
        capture_changed_sources(&self.checkout(), selection).unwrap()
    }

    fn base_path(&self, relative: &str) -> PathBuf {
        file_identity(self.path()).join(relative)
    }
}

fn spelled(sources: &[ChangedSource]) -> Vec<String> {
    sources.iter().map(|source| source.git_path.escaped()).collect()
}

fn present(identity: PathBuf, bytes: &str) -> CurrentSide {
    CurrentSide::Present {
        identity,
        bytes: bytes.as_bytes().to_vec(),
    }
}

#[cfg(unix)]
fn symlink(target: &Path, alias: &Path) {
    std::os::unix::fs::symlink(target, alias).unwrap();
}

#[test]
fn capture_reads_both_sides_of_a_modified_source_once() {
    let repo = Repo::committed(&[("src/lib.rs", "fn old() {}\n"), ("README.md", "old\n")]);
    repo.write("src/lib.rs", "fn new() {}\n");
    repo.write("README.md", "new\n");
    let checkout = repo.checkout();

    let before = work_counters();
    let sources = capture_changed_sources(&checkout, &repo.selection()).unwrap();
    let work = work_counters().since(before);

    assert_eq!(
        sources,
        vec![ChangedSource {
            git_path: checkout.changed_paths()[1].clone(),
            current: present(repo.base_path("src/lib.rs"), "fn new() {}\n"),
            base: BaseSide::Blob {
                path: repo.base_path("src/lib.rs"),
                bytes: b"fn old() {}\n".to_vec(),
            },
        }],
        "README.md is no source file"
    );
    assert_eq!(work.base_source_reads, 1, "only the candidate blob is read");
    assert_eq!(work.current_comparison_captures, 1);
    assert_eq!(work.base_inventory_walks, 0);
}

#[test]
fn capture_keeps_a_deleted_source_and_an_added_one_with_absent_sides() {
    let repo = Repo::committed(&[("src/old.rs", "fn old() {}\n")]);
    repo.remove("src/old.rs");
    repo.write("src/new.rs", "fn new() {}\n");
    let sources = repo.capture(&repo.selection());
    assert_eq!(spelled(&sources), ["src/new.rs", "src/old.rs"], "Git byte order");
    assert_eq!(sources[0].base, BaseSide::Absent);
    assert_eq!(sources[0].current, present(repo.base_path("src/new.rs"), "fn new() {}\n"));
    assert_eq!(sources[1].current, CurrentSide::Absent);
    assert!(matches!(&sources[1].base, BaseSide::Blob { bytes, .. } if bytes == b"fn old() {}\n"));
}

/// The base tree's `.gitignore` decides a deleted path even when that file
/// is gone from disk; a deleted path the base did not ignore is kept even
/// when today's `.gitignore` ignores it.
#[test]
fn capture_judges_deleted_paths_by_the_base_trees_ignore_files() {
    let repo = Repo::committed(&[
        (".gitignore", "gen/\n"),
        ("gen/out.rs", "fn generated() {}\n"),
        ("legacy/a.rs", "fn legacy() {}\n"),
    ]);
    repo.remove(".gitignore");
    repo.remove("gen/out.rs");
    repo.remove("legacy/a.rs");
    repo.write(".gitignore", "legacy/\n");
    assert_eq!(spelled(&repo.capture(&repo.selection())), ["legacy/a.rs"]);
}

#[test]
fn capture_judges_a_nested_base_ignore_file_with_its_negations() {
    let repo = Repo::committed(&[
        ("src/.gitignore", "*.rs\n!keep.rs\n"),
        ("src/drop.rs", "fn drop() {}\n"),
        ("src/keep.rs", "fn keep() {}\n"),
    ]);
    repo.remove("src/drop.rs");
    repo.remove("src/keep.rs");
    assert_eq!(spelled(&repo.capture(&repo.selection())), ["src/keep.rs"]);
}

#[test]
fn capture_applies_language_inputs_and_excludes_to_deleted_paths() {
    let repo = Repo::committed(&[
        ("src/a.rs", "fn a() {}\n"),
        ("src/b.py", "def b():\n    pass\n"),
        ("src/gen.rs", "fn g() {}\n"),
        ("tests/fixtures/f.rs", "fn f() {}\n"),
    ]);
    for path in ["src/a.rs", "src/b.py", "src/gen.rs", "tests/fixtures/f.rs"] {
        repo.remove(path);
    }
    assert_eq!(
        spelled(&repo.capture(&repo.selection())),
        ["src/a.rs", "src/b.py", "src/gen.rs"],
        "default fixture exclusion"
    );
    let rust = SourceSelection {
        language: Some(ProgrammingLanguage::Rust),
        excluded_files: vec!["**/gen.rs".to_string()],
        ..repo.selection()
    };
    assert_eq!(spelled(&repo.capture(&rust)), ["src/a.rs"]);
    let glob = SourceSelection {
        inputs: vec!["src/*.py".to_string()],
        ..repo.selection()
    };
    assert_eq!(spelled(&repo.capture(&glob)), ["src/b.py"]);
}

#[test]
fn capture_admits_a_deleted_explicit_target_unless_excluded() {
    let repo = Repo::committed(&[("tests/fixtures/old.rs", "fn old() {}\n"), ("src/lib.rs", "")]);
    repo.remove("tests/fixtures/old.rs");
    let explicit = SourceSelection {
        explicit_files: vec![repo.path().join("tests/fixtures/old.rs")],
        ..repo.selection()
    };
    assert_eq!(spelled(&repo.capture(&explicit)), ["tests/fixtures/old.rs"]);
    let excluded = SourceSelection {
        excluded_files: vec!["**/old.rs".to_string()],
        ..explicit
    };
    assert!(repo.capture(&excluded).is_empty());
}

/// A present path the scanner excludes is dropped, never captured as a
/// deletion of its base blob.
#[test]
fn capture_drops_a_present_path_the_scanner_excludes() {
    let repo = Repo::committed(&[("tests/fixtures/sample.rs", "fn a() {}\n"), ("vendor/x.rs", "fn x() {}\n")]);
    repo.write("tests/fixtures/sample.rs", "fn b() {}\n");
    repo.write("vendor/x.rs", "fn y() {}\n");
    repo.write(".gitignore", "vendor/\n");
    let before = work_counters();
    assert!(repo.capture(&repo.selection()).is_empty());
    assert_eq!(work_counters().since(before).base_source_reads, 0);
}

#[test]
fn capture_drops_nested_repositories_and_gitlinks() {
    let repo = Repo::committed(&[("src/lib.rs", "")]);
    let first = git2::Repository::open(repo.path()).unwrap().head().unwrap().target().unwrap();
    repo.stage_entry(b"sub.rs", 0o160000, first);
    let second = repo.commit_index();
    let inner = repo.path().join("vendor/inner");
    std::fs::create_dir_all(&inner).unwrap();
    git2::Repository::init(&inner).unwrap();
    std::fs::write(inner.join("lib.rs"), "fn inner() {}\n").unwrap();
    // The gitlink changes in the index; the disk holds nothing there.
    repo.stage_entry(b"sub.rs", 0o160000, second);
    let checkout = repo.checkout();
    assert!(!checkout.changed_paths().is_empty(), "the fixture must change something");
    assert!(capture_changed_sources(&checkout, &repo.selection()).unwrap().is_empty());
}

#[cfg(unix)]
#[test]
fn capture_reports_an_unreadable_current_side_and_continues() {
    use std::os::unix::fs::PermissionsExt;
    let repo = Repo::committed(&[("src/a.rs", "fn a() {}\n"), ("src/b.rs", "fn b() {}\n")]);
    repo.write("src/a.rs", "fn a2() {}\n");
    repo.write("src/b.rs", "fn b2() {}\n");
    let locked = repo.path().join("src/a.rs");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    if std::fs::read(&locked).is_ok() {
        // Running as root: permissions cannot make the file unreadable.
        return;
    }
    let sources = repo.capture(&repo.selection());
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(spelled(&sources), ["src/a.rs", "src/b.rs"]);
    assert!(matches!(&sources[0].current, CurrentSide::Error { path, .. } if path.ends_with("src/a.rs")));
    assert!(matches!(&sources[0].base, BaseSide::Blob { .. }));
    assert!(matches!(&sources[1].current, CurrentSide::Present { .. }));
}

/// A committed link is an error on the side that should have supplied
/// source, and a link replacing an eligible file is one on the disk side.
#[cfg(unix)]
#[test]
fn capture_reports_symbolic_links_replacing_or_replaced_by_sources() {
    let repo = Repo::committed(&[("src/real.rs", "fn real() {}\n"), ("src/was_file.rs", "fn f() {}\n")]);
    symlink(Path::new("real.rs"), &repo.path().join("src/was_link.rs"));
    repo.stage("src/was_link.rs");
    repo.commit_index();
    std::fs::remove_file(repo.path().join("src/was_link.rs")).unwrap();
    repo.write("src/was_link.rs", "fn now_a_file() {}\n");
    repo.remove("src/was_file.rs");
    symlink(Path::new("real.rs"), &repo.path().join("src/was_file.rs"));

    let sources = repo.capture(&repo.selection());
    assert_eq!(spelled(&sources), ["src/was_file.rs", "src/was_link.rs"]);
    assert!(matches!(&sources[0].current, CurrentSide::Error { message, .. } if message.contains("symbolic link")));
    assert!(matches!(&sources[0].base, BaseSide::Blob { .. }));
    assert!(matches!(&sources[1].current, CurrentSide::Present { .. }));
    assert!(matches!(&sources[1].base, BaseSide::Error { message } if message.contains("src/was_link.rs")));
}

/// An explicit alias keeps its own changed path, takes the target's bytes
/// and identity, and shares one read with the target; an alias escaping the
/// checkout is an error; an unnamed alias is skipped like the walk skips it.
#[cfg(unix)]
#[test]
fn capture_honors_explicit_aliases_only_inside_the_checkout() {
    let repo = Repo::committed(&[("src/real.rs", "fn old() {}\n")]);
    repo.write("src/real.rs", "fn new() {}\n");
    let outside = TempDir::new().unwrap();
    std::fs::write(outside.path().join("far.rs"), "fn far() {}\n").unwrap();
    symlink(Path::new("real.rs"), &repo.path().join("src/alias.rs"));
    symlink(&outside.path().join("far.rs"), &repo.path().join("src/escape.rs"));
    symlink(Path::new("real.rs"), &repo.path().join("src/unnamed.rs"));
    let selection = SourceSelection {
        inputs: vec!["src/*.rs".to_string()],
        explicit_files: vec![repo.path().join("src/alias.rs"), repo.path().join("src/escape.rs")],
        ..repo.selection()
    };

    let before = work_counters();
    let sources = repo.capture(&selection);
    let work = work_counters().since(before);

    assert_eq!(spelled(&sources), ["src/alias.rs", "src/escape.rs", "src/real.rs"]);
    let real = repo.base_path("src/real.rs");
    assert_eq!(sources[0].current, present(real.clone(), "fn new() {}\n"));
    assert_eq!(sources[0].base, BaseSide::Absent);
    assert!(matches!(&sources[1].current, CurrentSide::Error { message, .. } if message.contains("outside the checkout")));
    assert_eq!(sources[2].current, present(real, "fn new() {}\n"));
    assert_eq!(work.current_comparison_captures, 1, "the alias and its target share one read");
}

#[cfg(unix)]
#[test]
fn capture_keeps_non_utf8_names_byte_exact() {
    use std::os::unix::ffi::OsStrExt;
    let repo = Repo::committed(&[("src/lib.rs", "")]);
    let name = b"src/caf\xe9.rs";
    // APFS rejects this name in the worktree, but both Git trees can be built through the index.
    repo.stage_entry(name, 0o100644, repo.blob(b"fn x() {}\n"));
    let base = repo.commit_index();
    repo.remove_index_entry(Path::new(std::ffi::OsStr::from_bytes(name)));
    repo.commit_index();
    let checkout =
        ChangedCheckout::preflight(repo.path(), ChangedBase::Reference(base.to_string()), StatusPolicy::Symbols)
            .unwrap();
    let sources = capture_changed_sources(&checkout, &repo.selection()).unwrap();
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].git_path.as_bytes(), name);
    assert!(matches!(&sources[0].base, BaseSide::Blob { bytes, .. } if bytes == b"fn x() {}\n"));
}

/// A name Windows cannot spell is a base-side error there and an ordinary
/// blob elsewhere.
#[test]
fn capture_reports_a_name_this_host_cannot_spell() {
    let repo = Repo::committed(&[("src/lib.rs", "")]);
    repo.stage_entry(b"src/a:b.rs", 0o100644, repo.blob(b"fn x() {}\n"));
    let base = repo.commit_index();
    repo.remove_index_entry(Path::new("src/a:b.rs"));
    repo.commit_index();
    let checkout =
        ChangedCheckout::preflight(repo.path(), ChangedBase::Reference(base.to_string()), StatusPolicy::Symbols)
            .unwrap();
    let sources = capture_changed_sources(&checkout, &repo.selection()).unwrap();
    assert_eq!(spelled(&sources), ["src/a:b.rs"]);
    assert_eq!(sources[0].current, CurrentSide::Absent);
    if cfg!(windows) {
        assert!(matches!(&sources[0].base, BaseSide::Error { .. }), "{:?}", sources[0].base);
    } else {
        assert!(matches!(&sources[0].base, BaseSide::Blob { .. }));
    }
}

#[test]
fn checkout_in_a_linked_worktree_uses_its_own_root_and_index() {
    let repo = Repo::committed(&[("src/lib.rs", "fn main_tree() {}\n")]);
    let holder = TempDir::new().unwrap();
    let worktree = holder.path().join("linked");
    git2::Repository::open(repo.path()).unwrap().worktree("linked", &worktree, None).unwrap();
    std::fs::write(worktree.join("src/lib.rs"), "fn linked() {}\n").unwrap();
    repo.write("src/main_only.rs", "fn untracked_in_main() {}\n");

    let checkout = ChangedCheckout::preflight(&worktree, ChangedBase::Omitted, StatusPolicy::Symbols).unwrap();
    assert_eq!(checkout.root(), file_identity(&worktree));
    let selection = SourceSelection {
        root: worktree.clone(),
        ..SourceSelection::default()
    };
    let sources = capture_changed_sources(&checkout, &selection).unwrap();
    assert_eq!(spelled(&sources), ["src/lib.rs"]);
    assert_eq!(sources[0].current, present(file_identity(&worktree).join("src/lib.rs"), "fn linked() {}\n"));
}

/// File-only selection pins no base and reads no base object; capture
/// refuses its observation.
#[test]
fn checkout_file_only_mode_reads_no_base_source() {
    let repo = Repo::committed(&[("src/lib.rs", "fn a() {}\n"), ("src/gone.rs", "")]);
    repo.write("src/lib.rs", "fn b() {}\n");
    repo.remove("src/gone.rs");
    let before = work_counters();
    let checkout = ChangedCheckout::preflight(repo.path(), ChangedBase::Omitted, StatusPolicy::FileOnly).unwrap();
    let files = checkout.present_owned_files().unwrap();
    let work = work_counters().since(before);
    assert_eq!(files.into_iter().collect::<Vec<_>>(), [repo.base_path("src/lib.rs")]);
    assert!(checkout.base().is_none());
    assert_eq!((work.base_source_reads, work.current_comparison_captures), (0, 0));
    assert!(matches!(
        capture_changed_sources(&checkout, &repo.selection()),
        Err(ChangeRequestError::BaseNotPinned)
    ));
}

#[test]
fn checkout_preflight_outside_a_repository_names_the_start() {
    let dir = TempDir::new().unwrap();
    if git2::Repository::discover(dir.path()).is_ok() {
        return;
    }
    let error = ChangedCheckout::preflight(dir.path(), ChangedBase::Omitted, StatusPolicy::Symbols).unwrap_err();
    assert!(matches!(&error, ChangeRequestError::NotARepository { start } if start == dir.path()), "{error:?}");
}

#[test]
fn checkout_on_an_unborn_branch_has_an_empty_base() {
    let dir = TempDir::new().unwrap();
    let mut opts = git2::RepositoryInitOptions::new();
    opts.initial_head(MAIN);
    git2::Repository::init_opts(dir.path(), &opts).unwrap();
    std::fs::create_dir_all(dir.path().join("src")).unwrap();
    std::fs::write(dir.path().join("src/lib.rs"), "fn a() {}\n").unwrap();
    let checkout = ChangedCheckout::preflight(dir.path(), ChangedBase::Omitted, StatusPolicy::Symbols).unwrap();
    assert_eq!(checkout.base().unwrap().commit_id, None);
    let selection = SourceSelection {
        root: dir.path().to_path_buf(),
        ..SourceSelection::default()
    };
    let before = work_counters();
    let sources = capture_changed_sources(&checkout, &selection).unwrap();
    assert_eq!(work_counters().since(before).base_source_reads, 0, "the empty tree has nothing to read");
    assert_eq!(spelled(&sources), ["src/lib.rs"]);
    assert_eq!(sources[0].base, BaseSide::Absent);
}

#[test]
fn scanner_selection_collect_matches_collect_selected_files() {
    let repo = Repo::committed(&[("src/a.rs", ""), ("src/b.py", ""), ("tests/fixtures/f.rs", "")]);
    let selection = SourceSelection {
        inputs: vec!["src/**".to_string()],
        excluded_files: vec!["**/b.py".to_string()],
        ..repo.selection()
    };
    let legacy = tree_hugger::scanner::collect_selected_files(
        &selection.root,
        &selection.inputs,
        &selection.explicit_files,
        &selection.excluded_files,
        selection.language,
    )
    .unwrap();
    assert_eq!(selection.collect().unwrap(), legacy);
    assert_eq!(legacy, [repo.base_path("src/a.rs")]);
}
