use std::collections::BTreeMap;

use super::*;

fn private() -> PrivateRepository {
    let id = ObjectId::null(gix::hash::Kind::Sha1);
    PrivateRepository::create(id, id).unwrap()
}

fn write(private: &PrivateRepository, paths: &[&str]) -> Result<()> {
    private.write_work_files(paths.iter().map(|path| (BString::from(*path), path.as_bytes().to_vec())))
}

/// Every file of the work tree with its content.
fn work_files(private: &PrivateRepository) -> BTreeMap<String, String> {
    let root = private.work_tree();
    let files = walkdir::WalkDir::new(&root).into_iter().map(std::result::Result::unwrap);
    files
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| {
            let path = entry.path().strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            (path, fs::read_to_string(entry.path()).unwrap())
        })
        .collect()
}

#[test]
fn files_keep_their_paths_and_bytes() {
    let private = private();
    let paths = [".gitattributes", "a/.gitattributes", "a/b c/.gitattributes", "a/d/.gitattributes", "é/.gitattributes"];
    write(&private, &paths).unwrap();
    assert_eq!(work_files(&private), paths.map(|path| (path.to_string(), path.to_string())).into());
}

#[test]
fn unsafe_paths_are_refused() {
    let mut refused = vec![
        "/.gitattributes", "../.gitattributes", "a/../.gitattributes", "./.gitattributes", "a//.gitattributes", "",
        "nul\0/.gitattributes", ".git/.gitattributes", "a/.GIT/.gitattributes", ".g\u{200c}it/.gitattributes",
    ];
    if cfg!(windows) {
        refused.extend([
            "C:/.gitattributes", "a:stream/.gitattributes", "a\\b/.gitattributes", "aux/.gitattributes",
            "git~1/.gitattributes", ".git./.gitattributes", "a /.gitattributes",
        ]);
    }
    for path in refused {
        let private = private();
        assert!(write(&private, &[path]).is_err(), "{path:?}");
        assert!(work_files(&private).is_empty(), "{path:?}");
    }
    // Unlike the names above, these only look similar.
    write(&private(), &[".github/.gitattributes", ".git-x/.gitattributes"]).unwrap();
}

/// The file is ours, so Git itself has to read back what was meant.
#[test]
fn git_reads_the_written_settings() {
    use super::super::test_support::{Repo, git_command};
    let read = |config: &str| {
        let source = Repo::new();
        source.configure(config);
        let snapshot = source.capture(super::super::MergePolicy::CommittedOnly).unwrap().snapshot;
        let private = private();
        private.write_settings(snapshot.merge_settings().unwrap()).unwrap();
        let file = private.git_dir().join("config");
        let args = ["config", "--list", "--file", file.to_str().unwrap()];
        let output = git_command(private.temp().as_path(), &args).output().unwrap();
        assert!(output.status.success());
        let text = String::from_utf8(output.stdout).unwrap();
        text.lines().filter(|line| line.starts_with("merge.")).map(str::to_string).collect::<Vec<_>>()
    };
    assert!(read("").is_empty());
    let all = "[diff]\nrenames = false\nrenameLimit = 9\n[merge]\ndefault = union\nrenameLimit = 1k\n\
               directoryRenames = conflict\nconflictStyle = diff3\n[merge \"union\"]\ndriver = false\n";
    assert_eq!(
        read(all),
        [
            "merge.default=union",
            "merge.renames=false",
            "merge.renamelimit=1024",
            "merge.directoryrenames=conflict",
            "merge.conflictstyle=diff3",
        ]
    );
    assert!(read("[merge]\ndefault = nobody\n").is_empty());
}

/// Two names that the file system takes for one must not share attributes.
#[test]
fn names_that_collide_on_this_file_system_are_refused() {
    let probe = private();
    fs::write(probe.temp().join("case"), "").unwrap();
    let ignores_case = probe.temp().join("CASE").exists();
    fs::write(probe.temp().join("\u{e9}"), "").unwrap();
    let normalizes = probe.temp().join("e\u{301}").exists();

    for (paths, collides) in [
        (["dir/.gitattributes", "Dir/.gitattributes"], ignores_case),
        (["\u{e9}/.gitattributes", "e\u{301}/.gitattributes"], normalizes),
        (["same/.gitattributes", "same/.gitattributes"], true),
        (["file", "file/.gitattributes"], true),
    ] {
        assert_eq!(write(&private(), &paths).is_err(), collides, "{paths:?}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf8_is_kept_where_the_host_can() {
    let private = private();
    private.write_work_files([(BString::from(&b"\xff/.gitattributes"[..]), Vec::new())]).unwrap();
    use std::os::unix::ffi::OsStrExt as _;
    assert!(private.work_tree().join(std::ffi::OsStr::from_bytes(b"\xff")).join(".gitattributes").exists());
}
