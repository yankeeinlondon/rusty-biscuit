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

#[test]
fn inbox_git_creation_is_create_only_and_fetch_leaves_tracking_refs_alone() {
    let root = tempfile::tempdir().unwrap();
    let source = root.path().join("source");
    let remote = root.path().join("remote");
    let reader = root.path().join("reader");
    for (dir, mode) in [(&source, "--quiet"), (&remote, "--bare"), (&reader, "--quiet")] {
        std::fs::create_dir(dir).unwrap();
        git(dir, &["init", mode]);
    }
    for dir in [&source, &reader] {
        git(dir, &["remote", "add", "origin", remote.to_str().unwrap()]);
    }
    let commit = |message| {
        git(&source, &["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid",
            "-c", "commit.gpgsign=false", "commit", "--allow-empty", "-qm", message]);
        ObjectId(git(&source, &["rev-parse", "HEAD"]))
    };
    let first = commit("one");
    let second = commit("two");
    let reference = format!("refs/heads/evidence/inbox/{}", "a".repeat(64));
    let sender = GitInboxTransport::new(&source, "origin").unwrap();
    assert_eq!(ready(sender.tip(&reference)).unwrap(), None);
    ready(sender.create(&reference, &first)).unwrap();
    assert!(ready(sender.create(&reference, &second)).is_err());
    assert!(ready(sender.create("refs/heads/main", &second)).is_err());
    let receiver = GitInboxTransport::new(&reader, "origin").unwrap();
    assert_eq!(ready(receiver.tip(&reference)).unwrap(), Some(first.clone()));
    assert_eq!(git(&reader, &["cat-file", "-t", &first.0]), "commit");
    assert_eq!(git(&reader, &["for-each-ref", "--format=%(refname)"]), "");
    assert!(!reader.join(".git").join("FETCH_HEAD").exists());
    assert_eq!(git(&remote, &["rev-parse", &reference]), first.0);
    git(&source, &["push", "origin", &format!("{}:{reference}", second.0)]);
    assert!(receiver.delete_exact(&reference, &first, None).is_err());
    assert_eq!(git(&remote, &["rev-parse", &reference]), second.0);
    receiver.delete_exact(&reference, &second, None).unwrap();
    assert_eq!(ready(receiver.tip(&reference)).unwrap(), None);
}
