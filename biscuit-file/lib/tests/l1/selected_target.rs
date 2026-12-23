//! `SelectedLocalTarget`: the entry a reference selected, kept apart from its
//! text, with the selecting context's containment rule rechecked on use.

use std::{collections::HashMap, fs, path::Path};

use biscuit_file::{FileReference, FileReferenceError, FileResolutionContext, ProbeDisposition, RootProvenance};

fn reference(text: &str) -> FileReference {
    FileReference::new(text).unwrap()
}

fn write(root: &Path, name: &str) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, name).unwrap();
}

/// A repository at `<temp>/repo` whose documents author from `docs/`; the
/// repository root is the tree boundary of relative references.
fn repo_context(env: &[(&str, &str)]) -> (tempfile::TempDir, std::path::PathBuf, FileResolutionContext) {
    let fixture = tempfile::tempdir().unwrap();
    let repo = biscuit_file::canonicalize_simplified(fixture.path()).unwrap().join("repo");
    fs::create_dir_all(repo.join("docs")).unwrap();
    let env = env.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect::<HashMap<_, _>>();
    let ctx = FileResolutionContext::from_snapshot(repo.join("docs"), None, env).with_repository_root(&repo);
    (fixture, repo, ctx)
}

#[test]
fn a_match_selects_the_winning_candidate_as_written() {
    let (_fixture, repo, ctx) = repo_context(&[]);
    write(&repo, "sub/mod.md");
    write(&repo, "docs/sub/mod.md");

    let selected = reference("sub/mod.md").resolve_detailed(&ctx).selected_local_target().unwrap();
    assert_eq!(selected.path(), repo.join("docs/sub/mod.md"));
    assert_eq!(selected.provenance(), RootProvenance::Source);
    assert_eq!(selected.reference(), "sub/mod.md");

    fs::remove_file(repo.join("docs/sub/mod.md")).unwrap();
    let selected = reference("sub/mod.md").resolve_detailed(&ctx).selected_local_target().unwrap();
    assert_eq!(selected.path(), repo.join("sub/mod.md"));
    assert_eq!(selected.provenance(), RootProvenance::Repository);
    assert_eq!(selected.probe_file().unwrap(), ProbeDisposition::Matched);
}

#[test]
fn no_match_has_no_selected_target() {
    let (_fixture, _repo, ctx) = repo_context(&[]);

    assert!(reference("missing.md").resolve_detailed(&ctx).selected_local_target().is_none());
}

#[test]
fn probing_a_selection_reports_missing_and_wrong_kind_apart_from_a_file() {
    let (_fixture, repo, ctx) = repo_context(&[]);
    write(&repo, "docs/a.md");
    let selected = reference("a.md").resolve_detailed(&ctx).selected_local_target().unwrap();

    assert_eq!(selected.probe_file().unwrap(), ProbeDisposition::Matched);
    fs::remove_file(repo.join("docs/a.md")).unwrap();
    assert_eq!(selected.probe_file().unwrap(), ProbeDisposition::Missing);
    fs::create_dir(repo.join("docs/a.md")).unwrap();
    assert_eq!(selected.probe_file().unwrap(), ProbeDisposition::NonFile);
}

/// The planned entry is the authoring base's candidate even though a later
/// candidate exists; resolution would pick that later file.
#[test]
fn planning_selects_the_authoring_base_without_probing_a_later_shadow() {
    let (_fixture, repo, ctx) = repo_context(&[]);
    write(&repo, "out/new.md");

    let planned = reference("out/new.md").plan_local_target(&ctx).unwrap();
    assert_eq!(planned.path(), repo.join("docs/out/new.md"));
    assert_eq!(planned.provenance(), RootProvenance::Source);
    assert_eq!(planned.probe_file().unwrap(), ProbeDisposition::Missing);
    assert_eq!(reference("out/new.md").resolve_in_context(&ctx).unwrap(), Some(repo.join("out/new.md")));
}

#[test]
fn planning_normalizes_the_selected_path() {
    let (_fixture, repo, ctx) = repo_context(&[]);

    let planned = reference("./a/../b/./new.md").plan_local_target(&ctx).unwrap();
    assert_eq!(planned.path(), repo.join("docs/b/new.md"));
    let planned = reference("&sub/new.md").plan_local_target(&ctx).unwrap();
    assert_eq!(planned.path(), repo.join("sub/new.md"));
    assert_eq!(planned.provenance(), RootProvenance::Repository);
    planned.check_containment().unwrap();
}

#[test]
fn planning_rejects_a_search_a_url_and_a_lexical_escape() {
    let (_fixture, _repo, ctx) = repo_context(&[]);

    assert!(matches!(reference("%mod.md").plan_local_target(&ctx), Err(FileReferenceError::InvalidSyntax(_))));
    assert!(matches!(
        reference("https://example.com/x.md").plan_local_target(&ctx),
        Err(FileReferenceError::RemoteNotLocal(_))
    ));
    assert!(matches!(
        reference("../../outside.md").plan_local_target(&ctx),
        Err(FileReferenceError::RelativeTreeEscape { .. })
    ));
    assert!(matches!(
        reference("&../outside.md").plan_local_target(&ctx),
        Err(FileReferenceError::RepositoryEscape { .. })
    ));
}

/// The boundary is decided after `{{VAR}}` expansion: a relative expansion
/// keeps the tree boundary, an absolute one has none.
#[test]
fn an_interpolated_reference_keeps_the_boundary_of_its_expansion() {
    let (fixture, _repo, ctx) = repo_context(&[("DIR", "../../escape"), ("ABS", "")]);
    assert!(matches!(
        reference("{{DIR}}/x.md").plan_local_target(&ctx),
        Err(FileReferenceError::RelativeTreeEscape { .. })
    ));

    let outside = biscuit_file::canonicalize_simplified(fixture.path()).unwrap().join("elsewhere");
    let ctx = ctx.with_env(HashMap::from([("ABS".to_string(), outside.to_string_lossy().into_owned())]));
    let planned = reference("{{ABS}}/x.md").plan_local_target(&ctx).unwrap();
    assert_eq!(planned.path(), outside.join("x.md"));
    assert_eq!(planned.provenance(), RootProvenance::Absolute);
    planned.check_containment().unwrap();
}

#[test]
fn a_recursive_match_takes_its_search_roots_provenance_and_boundary() {
    let (_fixture, repo, ctx) = repo_context(&[]);
    write(&repo, "a/b/deep.md");

    let detailed = reference("%deep.md").resolve_detailed(&ctx);
    let selected = detailed.selected_local_target().unwrap();
    assert_eq!(selected.path(), repo.join("a/b/deep.md"));
    assert_eq!(selected.provenance(), RootProvenance::Repository);
    assert_eq!(selected.reference(), "%deep.md");
    selected.check_containment().unwrap();
}

/// A tracked link keeps its own name, and the selecting rule is checked
/// again where the link leads now.
#[cfg(unix)]
#[test]
fn a_selection_through_a_link_keeps_its_name_and_rechecks_where_it_leads() {
    use std::os::unix::fs::symlink;

    let (fixture, repo, ctx) = repo_context(&[("LINK", "linked")]);
    let outside = biscuit_file::canonicalize_simplified(fixture.path()).unwrap().join("outside");
    write(&repo, "docs/inside/x.md");
    write(&outside, "x.md");
    write(&repo, "docs/real.md");
    symlink(repo.join("docs/real.md"), repo.join("docs/alias.md")).unwrap();
    symlink(repo.join("docs/inside"), repo.join("docs/linked")).unwrap();

    let alias = reference("alias.md").resolve_detailed(&ctx).selected_local_target().unwrap();
    assert_eq!(alias.path(), repo.join("docs/alias.md"));

    let selected = reference("{{LINK}}/x.md").resolve_detailed(&ctx).selected_local_target().unwrap();
    assert_eq!(selected.path(), repo.join("docs/linked/x.md"));
    selected.check_containment().unwrap();

    fs::remove_file(repo.join("docs/linked")).unwrap();
    symlink(&outside, repo.join("docs/linked")).unwrap();
    assert!(matches!(selected.check_containment(), Err(FileReferenceError::RelativeTreeEscape { .. })));
    assert!(matches!(selected.probe_file(), Err(FileReferenceError::RelativeTreeEscape { .. })));

    // Planning checks the text only; the link is caught when the target is used.
    let planned = reference("linked/new.md").plan_local_target(&ctx).unwrap();
    assert_eq!(planned.path(), repo.join("docs/linked/new.md"));
    assert!(matches!(planned.check_containment(), Err(FileReferenceError::RelativeTreeEscape { .. })));
}
