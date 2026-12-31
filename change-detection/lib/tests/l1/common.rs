//! Shared fixtures: a hermetic Git repository and the v1 schema check.

use std::path::PathBuf;
use std::process::Command;

use change_detection::report::Report;
use change_detection::{AnalysisRequest, Comparison};

const SCHEMA: &str = include_str!("../../../docs/change-report-v1.schema.json");

/// Every serialized report must satisfy the published schema.
pub fn assert_schema_valid(report: &Report) -> serde_json::Value {
    // Compiled once per test process; many tests validate several reports.
    static VALIDATOR: std::sync::OnceLock<jsonschema::Validator> = std::sync::OnceLock::new();
    let validator = VALIDATOR.get_or_init(|| {
        let schema: serde_json::Value = serde_json::from_str(SCHEMA).expect("schema parses");
        jsonschema::draft202012::new(&schema).expect("schema compiles")
    });
    let instance = serde_json::to_value(report).expect("report serializes");
    let errors: Vec<String> = validator.iter_errors(&instance).map(|error| format!("{error} at {}", error.instance_path())).collect();
    assert!(errors.is_empty(), "report violates the v1 schema:\n{}\n{instance:#}", errors.join("\n"));
    instance
}

/// A Git repository under a temp dir, driven with a hermetic environment.
pub struct Repo {
    pub _dir: tempfile::TempDir,
    pub root: PathBuf,
    pub home: PathBuf,
}

impl Repo {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().join("repo");
        let home = dir.path().join("home");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&home).unwrap();
        std::fs::write(home.join(".gitconfig"), "").unwrap();
        let repo = Self { _dir: dir, root, home };
        repo.git(&["init", "-q", "-b", "main"]);
        repo
    }

    /// An independent copy of this fixture, worktree and `.git` included,
    /// made with file copies instead of the Git processes that built it.
    /// Symbolic links are copied as the files they point at, so use it only
    /// for fixtures without links.
    pub fn duplicate(&self) -> Self {
        fn copy_tree(from: &std::path::Path, to: &std::path::Path) {
            std::fs::create_dir_all(to).unwrap();
            for entry in std::fs::read_dir(from).unwrap() {
                let entry = entry.unwrap();
                let target = to.join(entry.file_name());
                if entry.file_type().unwrap().is_dir() {
                    copy_tree(&entry.path(), &target);
                } else {
                    std::fs::copy(entry.path(), &target).unwrap();
                }
            }
        }
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().join("repo");
        let home = dir.path().join("home");
        copy_tree(&self.root, &root);
        copy_tree(&self.home, &home);
        Self { _dir: dir, root, home }
    }

    pub fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args(["-c", "user.name=Fixture", "-c", "user.email=fixture@example.invalid", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(&self.root)
            .env("HOME", &self.home)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", self.home.join(".gitconfig"))
            .env("GIT_AUTHOR_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_COMMITTER_DATE", "2026-01-01T00:00:00Z")
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .expect("run git");
        assert!(output.status.success(), "git {args:?} failed: {}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }

    pub fn write(&self, path: &str, content: &str) {
        let path = self.root.join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, content).unwrap();
    }

    pub fn commit_all(&self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.commit_staged(message)
    }

    /// Commit what is already staged, without another `git add`.
    pub fn commit_staged(&self, message: &str) -> String {
        self.git(&["commit", "-q", "-m", message]);
        self.head_commit()
    }

    /// The commit `HEAD` names, read from the loose ref a fresh fixture
    /// writes. A Git process costs about 40 ms on an idle Windows host and
    /// several times that in a package run, so this avoids one per commit.
    pub fn head_commit(&self) -> String {
        let git_dir = self.root.join(".git");
        let head = std::fs::read_to_string(git_dir.join("HEAD")).expect("read HEAD");
        let head = head.trim();
        match head.strip_prefix("ref: ") {
            Some(name) => match std::fs::read_to_string(git_dir.join(name)) {
                Ok(id) => id.trim().to_owned(),
                // A packed ref has no loose file.
                Err(_) => self.git(&["rev-parse", "HEAD"]),
            },
            None => head.to_owned(),
        }
    }

    pub fn analyze(&self, comparison: Comparison) -> Report {
        change_detection::analyze(&AnalysisRequest::new(&self.root, comparison))
    }
}

/// How [`Repo::damage_object`] makes a loose object unavailable.
#[derive(Debug, Clone, Copy)]
pub enum Damage {
    Remove,
    Corrupt,
}

impl Repo {
    /// Make the loose object `id` unreadable: removed, or replaced by bytes
    /// that are not a zlib stream.
    pub fn damage_object(&self, id: &str, damage: Damage) {
        let path = self.root.join(".git").join("objects").join(&id[..2]).join(&id[2..]);
        let mut permissions = std::fs::metadata(&path).expect("loose object exists").permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        permissions.set_readonly(false);
        std::fs::set_permissions(&path, permissions).unwrap();
        match damage {
            Damage::Remove => std::fs::remove_file(path).unwrap(),
            Damage::Corrupt => std::fs::write(path, b"not a zlib stream").unwrap(),
        }
    }
}
