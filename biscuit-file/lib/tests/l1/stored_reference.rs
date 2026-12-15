//! `reference_for_stored_file`: the text stored at a destination reads back
//! from there as the entry the value selected.

use std::{
    collections::HashMap,
    fs,
    path::{Path, PathBuf},
};

use biscuit_file::{
    FileReference, FileResolutionContext, SelectedLocalTarget, StoredReferenceError, faithful_path_text,
    reference_for_stored_file,
};

fn write(root: &Path, name: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, name).unwrap();
}

/// A repository at `<temp>/repo` with a `docs/` folder.
fn repo() -> (tempfile::TempDir, PathBuf) {
    let fixture = tempfile::tempdir().unwrap();
    let repo = biscuit_file::canonicalize_simplified(fixture.path()).unwrap().join("repo");
    fs::create_dir_all(repo.join("docs")).unwrap();
    (fixture, repo)
}

fn context(cwd: &Path, repository_root: Option<&Path>) -> FileResolutionContext {
    let ctx = FileResolutionContext::from_snapshot(cwd, None, HashMap::new());
    match repository_root {
        Some(root) => ctx.with_repository_root(root),
        None => ctx,
    }
}

/// The entry `text` selects from the repository root.
fn select(repo: &Path, text: &str) -> SelectedLocalTarget {
    FileReference::new(text)
        .unwrap()
        .resolve_detailed(&context(repo, Some(repo)))
        .selected_local_target()
        .unwrap()
}

/// What `stored` selects when read back from `destination`.
fn reread(stored: &str, destination: &FileResolutionContext) -> Option<PathBuf> {
    FileReference::new(stored).unwrap().resolve_in_context(destination).unwrap()
}

fn absolute_text(path: &Path) -> String {
    faithful_path_text(path).unwrap()
}

#[test]
fn stored_reference_unshadowed_entry_keeps_repository_relative_text() {
    let (_fixture, repo) = repo();
    write(&repo, "sub/mod.md");
    let destination = context(&repo.join("docs"), Some(&repo));

    let stored = reference_for_stored_file(&select(&repo, "sub/mod.md"), &destination, false).unwrap();

    assert_eq!(stored, "sub/mod.md");
    assert_eq!(reread(&stored, &destination), Some(repo.join("sub/mod.md")));
}

#[test]
fn stored_reference_shadowed_entry_takes_repository_root_form() {
    let (_fixture, repo) = repo();
    write(&repo, "sub/mod.md");
    write(&repo, "docs/sub/mod.md");
    let destination = context(&repo.join("docs"), Some(&repo));

    let stored = reference_for_stored_file(&select(&repo, "sub/mod.md"), &destination, false).unwrap();

    assert_eq!(stored, "&/sub/mod.md");
    assert_eq!(reread(&stored, &destination), Some(repo.join("sub/mod.md")));
}

/// Plain `sub/new.md` read from `docs/` would plan `docs/sub/new.md`.
#[test]
fn stored_reference_missing_lazy_entry_planned_elsewhere_takes_repository_root_form() {
    let (_fixture, repo) = repo();
    let selected = FileReference::new("sub/new.md").unwrap().plan_local_target(&context(&repo, Some(&repo))).unwrap();
    assert_eq!(selected.path(), repo.join("sub/new.md"));
    let destination = context(&repo.join("docs"), Some(&repo));

    let stored = reference_for_stored_file(&selected, &destination, true).unwrap();

    assert_eq!(stored, "&/sub/new.md");
    let planned = FileReference::new(&stored).unwrap().plan_local_target(&destination).unwrap();
    assert_eq!(planned.path(), repo.join("sub/new.md"));
}

#[test]
fn stored_reference_missing_lazy_entry_planned_in_place_keeps_relative_text() {
    let (_fixture, repo) = repo();
    let selected = FileReference::new("docs/new.md").unwrap().plan_local_target(&context(&repo, Some(&repo))).unwrap();

    let stored = reference_for_stored_file(&selected, &context(&repo, Some(&repo)), true).unwrap();

    assert_eq!(stored, "docs/new.md");
}

#[test]
fn stored_reference_destination_in_nested_checkout_takes_absolute_text() {
    let (_fixture, repo) = repo();
    write(&repo, "sub/mod.md");
    let nested = repo.join("nested");
    fs::create_dir_all(nested.join("docs")).unwrap();
    let destination = context(&nested.join("docs"), Some(&nested));

    let stored = reference_for_stored_file(&select(&repo, "sub/mod.md"), &destination, false).unwrap();

    assert_eq!(stored, absolute_text(&repo.join("sub/mod.md")));
    assert_eq!(reread(&stored, &destination), Some(repo.join("sub/mod.md")));
}

#[test]
fn stored_reference_destination_without_checkout_takes_absolute_text() {
    let (_fixture, repo) = repo();
    write(&repo, "sub/mod.md");
    let destination = context(&repo.join("docs"), None);

    let stored = reference_for_stored_file(&select(&repo, "sub/mod.md"), &destination, false).unwrap();

    assert_eq!(stored, absolute_text(&repo.join("sub/mod.md")));
}

#[cfg(unix)]
#[test]
fn stored_reference_keeps_the_symlink_entry_name() {
    let (_fixture, repo) = repo();
    write(&repo, "sub/mod.md");
    std::os::unix::fs::symlink(repo.join("sub/mod.md"), repo.join("link.md")).unwrap();
    let destination = context(&repo.join("docs"), Some(&repo));

    let stored = reference_for_stored_file(&select(&repo, "link.md"), &destination, false).unwrap();

    assert_eq!(stored, "link.md");
}

/// Every candidate carries the literal `{{UNDECLARED_FILE_ROOT}}` folder,
/// which a reference reads as an expansion of an absent variable.
#[test]
fn stored_reference_literal_expansion_component_is_unrepresentable() {
    let (_fixture, repo) = repo();
    write(&repo, "{{UNDECLARED_FILE_ROOT}}/deep.md");
    let selected = select(&repo, "%deep.md");
    assert_eq!(selected.path(), repo.join("{{UNDECLARED_FILE_ROOT}}/deep.md"));

    let error = reference_for_stored_file(&selected, &context(&repo.join("docs"), Some(&repo)), false).unwrap_err();

    match error {
        StoredReferenceError::Unrepresentable { reference, path } => {
            assert_eq!(reference, "%deep.md");
            assert_eq!(path, repo.join("{{UNDECLARED_FILE_ROOT}}/deep.md"));
        }
        other => panic!("expected an unrepresentable reference, got {other:?}"),
    }
}
