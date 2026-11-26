use std::path::Path;
use std::process::Command;

use evidence_client::git_inputs::ObjectId;
use evidence_client::inbox::InboxTransport;
use evidence_client::inbox_transport::GitInboxTransport;

use crate::common::ready;

fn git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git").current_dir(repo).args(args).output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// A source holding two commits, a bare remote, and a reader, each
/// repository's `origin` the remote, and the inbox ref already on the
/// remote at `seeded` when given.
struct Repositories {
    _root: tempfile::TempDir,
    source: std::path::PathBuf,
    remote: std::path::PathBuf,
    reader: std::path::PathBuf,
    first: ObjectId,
    second: ObjectId,
}

#[derive(Clone, Copy)]
enum Seeded {
    First,
    Second,
}

/// A `git` start costs tens of milliseconds on Windows, so the remotes are
/// written into each `.git/config` directly, the commits come from one
/// `fast-import` (no author or date from the host), and a seeded inbox ref
/// is imported into the remote rather than pushed.
fn repositories(seeded: Option<Seeded>) -> Repositories {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let remote = root.path().join("remote");
    let reader = root.path().join("reader");
    for (dir, mode) in [(&source, "--quiet"), (&remote, "--bare"), (&reader, "--quiet")] {
        std::fs::create_dir(dir).unwrap();
        git(dir, &["init", mode]);
    }
    let origin = format!(
        "[remote \"origin\"]\n\turl = {}\n\tfetch = +refs/heads/*:refs/remotes/origin/*\n",
        remote.to_str().unwrap().replace('\\', "\\\\")
    );
    for dir in [&source, &reader] {
        let mut config = std::fs::OpenOptions::new().append(true).open(dir.join(".git").join("config")).unwrap();
        std::io::Write::write_all(&mut config, origin.as_bytes()).unwrap();
    }
    let commits = "commit refs/heads/main\nmark :1\ncommitter Fixture <fixture@example.invalid> 0 +0000\ndata 3\none\n\n\
        commit refs/heads/main\nmark :2\ncommitter Fixture <fixture@example.invalid> 0 +0000\ndata 3\ntwo\nfrom :1\n\n";
    let marks = root.path().join("marks");
    fast_import(&source, commits, Some(&marks));
    let ids: Vec<ObjectId> = std::fs::read_to_string(&marks)
        .unwrap()
        .lines()
        .map(|line| ObjectId(line.split_once(' ').unwrap().1.to_owned()))
        .collect();
    let [first, second] = <[ObjectId; 2]>::try_from(ids).unwrap();
    if let Some(seeded) = seeded {
        // The same stream reproduces the same commits, here on the inbox ref.
        let mut stream = commits.replace("refs/heads/main", &inbox_reference());
        if let Seeded::First = seeded {
            stream.push_str(&format!("reset {}\nfrom :1\n\n", inbox_reference()));
        }
        fast_import(&remote, &stream, None);
    }
    Repositories { _root: root, source, remote, reader, first, second }
}

fn fast_import(repo: &Path, stream: &str, marks: Option<&Path>) {
    let mut command = Command::new("git");
    command.current_dir(repo).args(["fast-import", "--quiet"]);
    if let Some(marks) = marks {
        command.arg(format!("--export-marks={}", marks.display()));
    }
    let mut child = command.stdin(std::process::Stdio::piped()).spawn().unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), stream.as_bytes()).unwrap();
    assert!(child.wait().unwrap().success(), "fast-import");
}

fn inbox_reference() -> String {
    format!("refs/heads/evidence/inbox/{}", "a".repeat(64))
}

#[test]
fn inbox_git_creation_is_create_only() {
    let Repositories { source, remote, first, second, .. } = &repositories(None);
    let reference = inbox_reference();
    let sender = GitInboxTransport::new(source, "origin").unwrap();
    assert_eq!(ready(sender.tip(&reference)).unwrap(), None);
    ready(sender.create(&reference, first)).unwrap();
    assert!(ready(sender.create(&reference, second)).is_err());
    assert!(ready(sender.create("refs/heads/main", second)).is_err());
    assert_eq!(git(remote, &["rev-parse", &reference]), first.0);
}

#[test]
fn inbox_git_fetch_of_a_tip_leaves_tracking_refs_alone() {
    let Repositories { reader, first, .. } = &repositories(Some(Seeded::First));
    let reference = inbox_reference();
    let receiver = GitInboxTransport::new(reader, "origin").unwrap();
    assert_eq!(ready(receiver.tip(&reference)).unwrap(), Some(first.clone()));
    assert_eq!(git(reader, &["cat-file", "-t", &first.0]), "commit");
    assert_eq!(git(reader, &["for-each-ref", "--format=%(refname)"]), "");
    assert!(!reader.join(".git").join("FETCH_HEAD").exists());
}

#[test]
fn inbox_git_deletion_removes_only_the_exact_tip() {
    let Repositories { remote, reader, first, second, .. } = &repositories(Some(Seeded::Second));
    let reference = inbox_reference();
    let receiver = GitInboxTransport::new(reader, "origin").unwrap();
    assert!(receiver.delete_exact(&reference, first, None).is_err());
    assert_eq!(git(remote, &["rev-parse", &reference]), second.0);
    receiver.delete_exact(&reference, second, None).unwrap();
    assert_eq!(ready(receiver.tip(&reference)).unwrap(), None);
}
