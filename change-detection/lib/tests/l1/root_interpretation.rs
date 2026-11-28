//! The comparison identity binds how documentation analysis interpreted a
//! rooted `blast_radius` entry, the one result that depends on where the
//! repository is: an absolute path under the original root names a file
//! there, but not in a relocated or bare copy of the same objects. Relative
//! entries keep one identity in every location.

use std::path::{Path, PathBuf};

use change_detection::Comparison;
use change_detection::report::{
    Declaration, DiagnosticCode, Digest, FileChange, Origin, Report, Side, SideOrBoth,
};
use sniff::filesystem::git::GitRepo;

use crate::common::{Repo, assert_schema_valid};

/// One `blast_radius` element.
#[derive(Clone, Copy)]
enum Entry {
    /// `src/lib.rs` under the original checkout's captured root.
    Absolute,
    /// `src/unchanged.rs` under the original checkout's captured root.
    AbsoluteUnchanged,
    Relative(&'static str),
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Committed,
    Staged,
    Worktree,
}

/// What one analysis said about the document and its root-independent facts.
#[derive(Debug, PartialEq)]
struct Run {
    id: Digest,
    base_inventory_id: Digest,
    head_inventory_id: Digest,
    files: Vec<FileChange>,
    declarations: Vec<Declaration>,
    effects: Vec<Side>,
    invalid: Vec<Option<SideOrBoth>>,
}

/// The original checkout, a copy of it at another path, and (committed mode
/// only) a bare clone of the same objects, all in one temporary directory.
struct Copies {
    repo: Repo,
    captured_root: String,
    relocated: PathBuf,
    bare: Option<PathBuf>,
    mode: Mode,
}

impl Copies {
    /// `src/lib.rs` changes between the sides; `src/unchanged.rs` stays
    /// identical; `docs/guide.md` declares `old` on the old side and `new` on
    /// the new side.
    fn new(mode: Mode, old: &[Entry], new: &[Entry]) -> Self {
        let repo = Repo::new();
        let root = GitRepo::discover(&repo.root).expect("discover").expect("repository").repo_root().to_path_buf();
        let captured_root = root.to_str().expect("UTF-8 temp path").to_owned();
        let absolute = root.join("src").join("lib.rs").to_str().expect("UTF-8 temp path").to_owned();
        let absolute_unchanged = root.join("src").join("unchanged.rs").to_str().expect("UTF-8 temp path").to_owned();
        let doc = |entries: &[Entry]| {
            let mut doc = String::from("---\nblast_radius:\n");
            for entry in entries {
                let spelled = match entry {
                    Entry::Absolute => absolute.as_str(),
                    Entry::AbsoluteUnchanged => absolute_unchanged.as_str(),
                    Entry::Relative(path) => path,
                };
                // Single-quoted: Windows separators stay literal.
                doc.push_str(&format!("  - '{spelled}'\n"));
            }
            doc + "---\n"
        };
        repo.write("src/lib.rs", "pub fn f() -> u8 {\n    1\n}\n");
        repo.write("src/unchanged.rs", "pub fn steady() -> u8 {\n    0\n}\n");
        repo.write("docs/guide.md", &doc(old));
        repo.commit_all("base");
        repo.write("src/lib.rs", "pub fn f() -> u8 {\n    2\n}\n");
        repo.write("docs/guide.md", &doc(new));
        match mode {
            Mode::Committed => {
                repo.commit_all("head");
            }
            Mode::Staged => {
                repo.git(&["add", "-A"]);
            }
            Mode::Worktree => {}
        }

        let parent = repo.root.parent().expect("temp parent").to_path_buf();
        let relocated = parent.join("relocated");
        copy_dir(&repo.root, &relocated);
        let bare = (mode == Mode::Committed).then(|| {
            let bare = parent.join("bare.git");
            repo.git(&["clone", "-q", "--bare", path_arg(&repo.root), path_arg(&bare)]);
            bare
        });
        Self {
            repo,
            captured_root,
            relocated,
            bare,
            mode,
        }
    }

    fn comparison(&self) -> Comparison {
        match self.mode {
            Mode::Committed => Comparison::Commits {
                base: "main~1".into(),
                head: "main".into(),
            },
            Mode::Staged => Comparison::Staged,
            Mode::Worktree => Comparison::Worktree,
        }
    }

    fn run_at(&self, start: &Path) -> Run {
        let report = change_detection::analyze(&change_detection::AnalysisRequest::new(start, self.comparison()));
        assert_schema_valid(&report);
        let json = serde_json::to_string(&report).expect("serialize report");
        let escaped_root = serde_json::to_string(&self.captured_root).expect("escape root");
        let escaped_root = escaped_root.trim_matches('"');
        let portable_root = self.captured_root.replace('\\', "/");
        assert!(
            !json.contains(&self.captured_root) && !json.contains(escaped_root) && !json.contains(&portable_root),
            "absolute checkout path leaked into report JSON"
        );
        summarize(&report)
    }

    fn original(&self) -> Run {
        self.run_at(&self.repo.root)
    }

    fn relocated(&self) -> Run {
        self.run_at(&self.relocated)
    }

    fn bare(&self) -> Run {
        self.run_at(self.bare.as_deref().expect("committed mode has a bare copy"))
    }
}

fn path_arg(path: &Path) -> &str {
    path.to_str().expect("UTF-8 temp path")
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            std::fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn summarize(report: &Report) -> Run {
    let mut effects: Vec<Side> =
        report.relationships.iter().filter(|rel| rel.origin == Origin::DocumentationDeclared).map(|rel| rel.side).collect();
    effects.sort();
    let mut invalid: Vec<Option<SideOrBoth>> = report
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code == DiagnosticCode::BlastRadiusInvalidEntry)
        .map(|diagnostic| diagnostic.side)
        .collect();
    invalid.sort();
    Run {
        id: report.comparison.comparison_id.clone().expect("a completed comparison has an identity"),
        base_inventory_id: report
            .comparison
            .base
            .as_ref()
            .and_then(|side| side.inventory_id.clone())
            .expect("base side inventory_id"),
        head_inventory_id: report
            .comparison
            .head
            .as_ref()
            .and_then(|side| side.inventory_id.clone())
            .expect("head side inventory_id"),
        files: report.files.clone(),
        declarations: report.declarations.clone(),
        effects,
        invalid,
    }
}

/// Side identities and root-independent file/declaration results match across
/// locations even when rooted documentation interpretation differs.
fn assert_root_independent_facts_equal(a: &Run, b: &Run) {
    assert_eq!(a.base_inventory_id, b.base_inventory_id, "base side identity stays capture-bound");
    assert_eq!(a.head_inventory_id, b.head_inventory_id, "head side identity stays capture-bound");
    assert_eq!(a.files, b.files, "file rows are root-independent");
    assert_eq!(a.declarations, b.declarations, "Rust declarations are root-independent");
}

/// The absolute entry names `src/lib.rs` in the original checkout only.
fn assert_absolute_on_both_sides(copies: &Copies) -> (Run, Run) {
    let original = copies.original();
    let relocated = copies.relocated();
    assert_root_independent_facts_equal(&original, &relocated);
    assert_eq!((original.effects.as_slice(), original.invalid.as_slice()), (&[Side::Old, Side::New][..], &[][..]));
    assert_eq!((relocated.effects.as_slice(), relocated.invalid.as_slice()), (&[][..], &[Some(SideOrBoth::Both)][..]));
    assert_ne!(original.id, relocated.id, "different interpretations need different identities");
    (original, relocated)
}

#[test]
fn root_interpretation_committed_absolute_entry_distinguishes_relocated_and_bare_copies() {
    let copies = Copies::new(Mode::Committed, &[Entry::Absolute], &[Entry::Absolute]);

    let (original, relocated) = assert_absolute_on_both_sides(&copies);
    let bare = copies.bare();

    assert_root_independent_facts_equal(&original, &bare);
    assert_eq!((bare.effects.as_slice(), bare.invalid.as_slice()), (&[][..], &[Some(SideOrBoth::Both)][..]));
    assert_ne!(original.id, bare.id);
    // Neither copy can strip the original root, so their reports, and
    // therefore their identities, agree.
    assert_eq!(relocated.id, bare.id);
}

#[test]
fn root_interpretation_staged_absolute_entry_distinguishes_a_relocated_copy() {
    assert_absolute_on_both_sides(&Copies::new(Mode::Staged, &[Entry::Absolute], &[Entry::Absolute]));
}

#[test]
fn root_interpretation_worktree_absolute_entry_distinguishes_a_relocated_copy() {
    assert_absolute_on_both_sides(&Copies::new(Mode::Worktree, &[Entry::Absolute], &[Entry::Absolute]));
}

#[test]
fn root_interpretation_old_side_absolute_entry_distinguishes_a_relocated_copy() {
    let copies = Copies::new(Mode::Committed, &[Entry::Absolute], &[Entry::Relative("src/lib.rs")]);

    let original = copies.original();
    let relocated = copies.relocated();

    assert_root_independent_facts_equal(&original, &relocated);
    assert_eq!((original.effects.as_slice(), original.invalid.as_slice()), (&[Side::Old, Side::New][..], &[][..]));
    assert_eq!((relocated.effects.as_slice(), relocated.invalid.as_slice()), (&[Side::New][..], &[Some(SideOrBoth::Old)][..]));
    assert_ne!(original.id, relocated.id);
}

#[test]
fn root_interpretation_new_side_absolute_entry_distinguishes_a_relocated_copy() {
    let copies = Copies::new(Mode::Committed, &[Entry::Relative("src/lib.rs")], &[Entry::Absolute]);

    let original = copies.original();
    let relocated = copies.relocated();

    assert_root_independent_facts_equal(&original, &relocated);
    assert_eq!((original.effects.as_slice(), original.invalid.as_slice()), (&[Side::Old, Side::New][..], &[][..]));
    assert_eq!((relocated.effects.as_slice(), relocated.invalid.as_slice()), (&[Side::Old][..], &[Some(SideOrBoth::New)][..]));
    assert_ne!(original.id, relocated.id);
}

#[test]
fn root_interpretation_unchanged_target_absolute_entry_distinguishes_diagnostic_on_relocation() {
    let copies = Copies::new(Mode::Committed, &[Entry::AbsoluteUnchanged], &[Entry::AbsoluteUnchanged]);

    let original = copies.original();
    let relocated = copies.relocated();
    let bare = copies.bare();

    assert_root_independent_facts_equal(&original, &relocated);
    assert_root_independent_facts_equal(&original, &bare);
    assert_eq!((original.effects.as_slice(), original.invalid.as_slice()), (&[][..], &[][..]));
    assert_eq!((relocated.effects.as_slice(), relocated.invalid.as_slice()), (&[][..], &[Some(SideOrBoth::Both)][..]));
    assert_eq!((bare.effects.as_slice(), bare.invalid.as_slice()), (&[][..], &[Some(SideOrBoth::Both)][..]));
    assert_ne!(original.id, relocated.id);
    assert_ne!(original.id, bare.id);
    assert_eq!(relocated.id, bare.id);
}

const RELATIVE: &[Entry] = &[Entry::Relative("src/lib.rs"), Entry::Relative("./src/./lib.rs")];

#[test]
fn root_interpretation_relative_entries_keep_one_committed_identity_everywhere() {
    let copies = Copies::new(Mode::Committed, RELATIVE, RELATIVE);

    let original = copies.original();

    assert_eq!((original.effects.as_slice(), original.invalid.as_slice()), (&[Side::Old, Side::Old, Side::New, Side::New][..], &[][..]));
    assert_eq!(copies.relocated(), original);
    assert_eq!(copies.bare(), original);
}

#[test]
fn root_interpretation_relative_entries_keep_one_staged_identity_when_relocated() {
    let copies = Copies::new(Mode::Staged, RELATIVE, RELATIVE);

    let original = copies.original();

    assert_eq!(original.effects.len(), 4);
    assert_eq!(copies.relocated(), original);
}

#[test]
fn root_interpretation_relative_entries_keep_one_worktree_identity_when_relocated() {
    let copies = Copies::new(Mode::Worktree, RELATIVE, RELATIVE);

    let original = copies.original();

    assert_eq!(original.effects.len(), 4);
    assert_eq!(copies.relocated(), original);
}

#[test]
fn root_interpretation_identity_still_binds_supplied_test_input_facts() {
    let copies = Copies::new(Mode::Committed, &[Entry::Absolute], &[Entry::Absolute]);
    let without = copies.original();
    let mut request = change_detection::AnalysisRequest::new(&copies.repo.root, copies.comparison());
    request.test_input_facts = Some(change_detection::TestInputFacts { sides: Vec::new() });

    let report = change_detection::analyze(&request);
    assert_schema_valid(&report);
    let with = summarize(&report);

    assert_eq!(with.effects, without.effects);
    assert_ne!(with.id, without.id, "facts stay part of the identity beside the root interpretation");
}
