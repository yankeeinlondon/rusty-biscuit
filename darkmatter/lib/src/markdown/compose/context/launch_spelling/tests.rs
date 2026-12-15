use std::fs;
use std::path::{Path, PathBuf};

use super::*;
use crate::markdown::compose::context::options::ComposeOptions;
use crate::markdown::compose::context::request::{ComposeRequest, RequestSnapshot};

/// A temp directory spelled canonically, so expectations compare lexically.
fn base() -> (tempfile::TempDir, PathBuf) {
    let temp = tempfile::tempdir().unwrap();
    let base = biscuit_file::canonicalize_simplified(temp.path()).unwrap();
    (temp, base)
}

fn checkout(dir: &Path) -> PathBuf {
    fs::create_dir_all(dir).unwrap();
    gix::init(dir).unwrap();
    dir.to_path_buf()
}

fn request_at(dir: &Path, home: &Path) -> ComposeRequest {
    fs::create_dir_all(dir).unwrap();
    let snapshot = RequestSnapshot::new(dir).with_home(Some(home.to_path_buf()));
    ComposeRequest::prepare(ComposeOptions::new(), &snapshot).unwrap()
}

fn spell(request: &ComposeRequest, selected: &Path) -> SelectedSpelling {
    request.spell_selected_path(None, selected, LaunchRootAliases::Known).unwrap()
}

fn relative(text: &str) -> SelectedSpelling {
    SelectedSpelling::CheckoutRelative(text.to_string())
}

fn absolute(path: &Path) -> SelectedSpelling {
    SelectedSpelling::Absolute(biscuit_file::faithful_path_text(path).unwrap())
}

/// Launched at the root or below it, an entry in the checkout shows its
/// checkout path; one outside shows its absolute path.
#[test]
fn an_entry_in_the_launch_checkout_shows_its_checkout_path_from_any_launch_directory() {
    let (_temp, base) = base();
    let repo = checkout(&base.join("repo"));
    let outside = base.join("outside/x.md");

    for launch in [repo.clone(), repo.join("sub")] {
        let request = request_at(&launch, &base);
        assert_eq!(request.resolution_context().launch_scope().repository_root(), Some(repo.as_path()));
        assert_eq!(spell(&request, &repo.join("sub/mod.md")), relative("sub/mod.md"));
        assert_eq!(spell(&request, &repo.join("docs/a/../x.md")), relative("docs/x.md"));
        assert_eq!(spell(&request, &outside), absolute(&outside));
        assert_eq!(spell(&request, &outside).as_str(), biscuit_file::faithful_path_text(&outside).unwrap());
    }
}

#[test]
fn without_a_launch_checkout_every_entry_is_absolute() {
    let (_temp, base) = base();
    let request = request_at(&base.join("loose"), &base);
    let selected = base.join("loose/sub/mod.md");

    assert_eq!(request.resolution_context().launch_scope().repository_root(), None);
    assert_eq!(spell(&request, &selected), absolute(&selected));
}

/// A linked worktree is its own checkout: entries in it are relative to its
/// root, and the main checkout's entries are elsewhere.
#[test]
fn a_linked_worktree_uses_its_own_root() {
    let (_temp, base) = base();
    let main = checkout(&base.join("main"));
    let linked = base.join("linked");
    let metadata = main.join(".git/worktrees/linked");
    fs::create_dir_all(&metadata).unwrap();
    fs::create_dir_all(&linked).unwrap();
    fs::write(linked.join(".git"), format!("gitdir: {}\n", metadata.display())).unwrap();
    fs::write(metadata.join("gitdir"), format!("{}\n", linked.join(".git").display())).unwrap();
    fs::write(metadata.join("commondir"), "../..\n").unwrap();
    fs::write(metadata.join("HEAD"), "ref: refs/heads/fixture\n").unwrap();

    let request = request_at(&linked.join("docs"), &base);

    assert_eq!(request.resolution_context().launch_scope().repository_root(), Some(linked.as_path()));
    assert_eq!(spell(&request, &linked.join("docs/spec.md")), relative("docs/spec.md"));
    assert_eq!(spell(&request, &main.join("docs/spec.md")), absolute(&main.join("docs/spec.md")));
}

/// A checkout nested in the launch checkout owns its entries once the
/// request knows it, through an admitted source or the selecting context;
/// no checkout is looked up to find out.
#[test]
fn a_known_nested_checkout_owns_its_entries() {
    let (_temp, base) = base();
    let app = checkout(&base.join("app"));
    let vendor = checkout(&app.join("vendor"));
    let sibling = checkout(&base.join("sibling"));
    let selected = vendor.join("lib/x.md");
    let request = request_at(&app, &base);

    assert_eq!(spell(&request, &selected), relative("vendor/lib/x.md"), "not yet known to the request");

    assert_eq!(request.spell_selected_path(Some(&vendor), &selected, LaunchRootAliases::Known), Ok(absolute(&selected)));
    assert_eq!(
        request.spell_selected_path(Some(&sibling), &selected, LaunchRootAliases::Known),
        Ok(relative("vendor/lib/x.md")),
        "an origin checkout that does not hold the entry is not its owner"
    );

    let admitted = request.clone().with_accepted_source_file(vendor.join("child.md"), None);
    assert_eq!(admitted.source_file_resolution_context().repository_root(), Some(vendor.as_path()));
    assert_eq!(spell(&request, &selected), absolute(&selected), "known after admission");
    assert_eq!(spell(&request, &app.join("x.md")), relative("x.md"));
    assert_eq!(spell(&request, &sibling.join("x.md")), absolute(&sibling.join("x.md")));
}

/// A tracked link is an entry under its own name, wherever it leads.
#[cfg(unix)]
#[test]
fn a_link_entry_keeps_its_own_name() {
    let (_temp, base) = base();
    let repo = checkout(&base.join("repo"));
    fs::create_dir_all(base.join("outside")).unwrap();
    fs::write(base.join("outside/real.md"), "real").unwrap();
    std::os::unix::fs::symlink(base.join("outside/real.md"), repo.join("alias.md")).unwrap();
    let request = request_at(&repo, &base);

    assert_eq!(spell(&request, &repo.join("alias.md")), relative("alias.md"));
    assert_eq!(
        request.spell_selected_path(None, &repo.join("alias.md"), LaunchRootAliases::Discover),
        Ok(relative("alias.md"))
    );
}

/// A path through another spelling of the launch root matches only after an
/// eager projection discovered that spelling; a passive one touches nothing.
#[cfg(unix)]
#[test]
fn another_spelling_of_the_launch_root_is_matched_once_discovered() {
    let (_temp, base) = base();
    let repo = checkout(&base.join("repo"));
    std::os::unix::fs::symlink(&repo, base.join("alias")).unwrap();
    let request = request_at(&repo, &base);
    let through_alias = base.join("alias/sub/mod.md");

    assert_eq!(spell(&request, &through_alias), absolute(&through_alias), "passive: alias unknown");
    assert_eq!(
        request.spell_selected_path(None, &through_alias, LaunchRootAliases::Discover),
        Ok(relative("sub/mod.md"))
    );
    assert_eq!(spell(&request, &through_alias), relative("sub/mod.md"), "the alias is remembered");
    assert_eq!(spell(&request, &base.join("aliased/x.md")), absolute(&base.join("aliased/x.md")));
}

/// A value another request selected names its checkout through an alias
/// this request never admitted. A passive projection matches it through the
/// selecting checkout's root alone; an origin that is another checkout, or
/// that does not contain the entry, does not count.
#[cfg(unix)]
#[test]
fn a_passive_projection_matches_the_launch_root_through_the_selecting_checkouts_alias() {
    let (_temp, base) = base();
    let repo = checkout(&base.join("repo"));
    let other = checkout(&base.join("other"));
    std::os::unix::fs::symlink(&repo, base.join("alias")).unwrap();
    let request = request_at(&repo, &base);
    let alias = base.join("alias");
    let through_alias = alias.join("sub/mod.md");

    assert_eq!(
        request.spell_selected_path(Some(&other), &through_alias, LaunchRootAliases::Known),
        Ok(absolute(&through_alias)),
        "another checkout is not an alias"
    );
    assert_eq!(
        request.spell_selected_path(Some(&alias.join("elsewhere")), &through_alias, LaunchRootAliases::Known),
        Ok(absolute(&through_alias)),
        "an origin must contain the entry"
    );
    assert_eq!(
        request.spell_selected_path(Some(&alias), &through_alias, LaunchRootAliases::Known),
        Ok(relative("sub/mod.md"))
    );
}

/// Launched through an alias, the launch root keeps that spelling; a path
/// spelled canonically matches once the canonical root is computed.
#[cfg(unix)]
#[test]
fn a_canonically_spelled_entry_matches_a_root_launched_through_an_alias() {
    let (_temp, base) = base();
    let repo = checkout(&base.join("repo"));
    std::os::unix::fs::symlink(&repo, base.join("alias")).unwrap();
    let request = request_at(&base.join("alias"), &base);
    let launch_root = request.resolution_context().launch_scope().repository_root().unwrap().to_path_buf();
    let canonical_entry = repo.join("sub/mod.md");

    if launch_root == repo {
        // Discovery already spelled the root canonically; nothing to alias.
        assert_eq!(spell(&request, &canonical_entry), relative("sub/mod.md"));
        return;
    }
    assert_eq!(spell(&request, &canonical_entry), absolute(&canonical_entry));
    assert_eq!(
        request.spell_selected_path(None, &canonical_entry, LaunchRootAliases::Discover),
        Ok(relative("sub/mod.md"))
    );
}

#[cfg(unix)]
#[test]
fn a_name_that_is_not_unicode_is_refused() {
    use std::os::unix::ffi::OsStrExt;

    let (_temp, base) = base();
    let repo = checkout(&base.join("repo"));
    let request = request_at(&repo, &base);
    let selected = repo.join(std::ffi::OsStr::from_bytes(b"bad\xFF.md"));

    assert_eq!(
        request.spell_selected_path(None, &selected, LaunchRootAliases::Known),
        Err(UnrepresentableSelectedPath(selected.clone()))
    );
}

/// `\` is a filename character on Unix and survives in the spelling.
#[cfg(unix)]
#[test]
fn a_unix_backslash_name_is_kept() {
    let (_temp, base) = base();
    let repo = checkout(&base.join("repo"));
    let request = request_at(&repo, &base);

    assert_eq!(spell(&request, &repo.join(r"docs/my\report.md")), relative(r"docs/my\report.md"));
}

/// The drive letter's case and a verbatim prefix name the same root; the
/// spelling uses `/`.
#[cfg(windows)]
#[test]
fn a_windows_entry_is_spelled_with_forward_slashes_whatever_its_root_spelling() {
    let (_temp, base) = base();
    let repo = checkout(&base.join("repo"));
    let request = request_at(&repo, &base);
    let native = repo.join(r"docs\sub\mod.md");
    let text = native.to_string_lossy().into_owned();
    let lower = format!("{}{}", text[..1].to_ascii_lowercase(), &text[1..]);

    for selected in [native.clone(), PathBuf::from(lower), PathBuf::from(format!(r"\\?\{text}"))] {
        assert_eq!(spell(&request, &selected), relative("docs/sub/mod.md"), "{}", selected.display());
    }
}
