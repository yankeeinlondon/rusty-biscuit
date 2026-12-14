use super::*;
use std::path::Path;

use sniff::filesystem::blast_radius;
use sniff::filesystem::repo::Package;

use super::datetime::string_array;
use super::snapshot::ContextCapture;

pub(super) const KEYS: &[&str] = &[
    "dirty_files", "dirty_source_code_files", "staged_files", "untracked_files",
    "dirty_packages", "dirty_package_areas", "staged_packages", "staged_package_areas",
    "current_package_has_staged_files", "current_package_area_has_staged_files",
    "current_package_has_dirty_files", "current_package_area_has_dirty_files",
];

pub(super) fn populate_file_changes(cap: &ContextCapture, values: &mut Map<String, Value>) {
    let source_code: Vec<&std::path::PathBuf> =
        cap.dirty_paths.iter().filter(|path| blast_radius::is_source_code_path(path)).collect();

    values.insert("dirty_files".into(), git_list(&cap.dirty_paths));
    values.insert("dirty_source_code_files".into(), git_list(source_code));
    values.insert("staged_files".into(), git_list(&cap.staged_paths));
    values.insert("untracked_files".into(), git_list(&cap.untracked_paths));
}

/// Checkout-relative paths as a sorted list, spelled as a selected file in
/// the launch checkout is ([`faithful_path_text`](biscuit_file::faithful_path_text):
/// `/` separators, each name as Git reported it), so a file value compares
/// equal to its entry. A name that is not valid Unicode keeps the lossy
/// rendering it always had.
fn git_list<'p>(paths: impl IntoIterator<Item = &'p std::path::PathBuf>) -> Value {
    let mut texts: Vec<String> = paths
        .into_iter()
        .map(|path| {
            biscuit_file::faithful_path_text(path).unwrap_or_else(|| {
                let lossy = path.to_string_lossy();
                if cfg!(windows) { lossy.replace('\\', "/") } else { lossy.into_owned() }
            })
        })
        .collect();
    texts.sort();
    string_array(texts)
}

// ── Package/area dirty/staged context ─────────────────────────────

pub(super) fn populate_package_changes(cap: &ContextCapture, values: &mut Map<String, Value>) {
    let repo = cap.repo_info.as_ref();
    let packages = repo.and_then(|r| r.packages.as_ref());
    let is_mono = repo.is_some_and(|r| r.is_monorepo);

    if !is_mono || packages.is_none() {
        // No packages: empty arrays (the variables are required, so not null).
        values.insert("dirty_packages".into(), string_array(Vec::new()));
        values.insert("dirty_package_areas".into(), string_array(Vec::new()));
        values.insert("staged_packages".into(), string_array(Vec::new()));
        values.insert("staged_package_areas".into(), string_array(Vec::new()));
        values.insert(
            "current_package_has_staged_files".into(),
            Value::Bool(false),
        );
        values.insert(
            "current_package_area_has_staged_files".into(),
            Value::Bool(false),
        );
        values.insert("current_package_has_dirty_files".into(), Value::Bool(false));
        values.insert(
            "current_package_area_has_dirty_files".into(),
            Value::Bool(false),
        );
        return;
    }

    let pkgs = packages.unwrap();

    // Compared by path component: a change under `app-extra/` is not one under `app/`.
    let path_in_package =
        |path: &Path, pkg: &Package| -> bool { path.starts_with(&pkg.relative) };

    // Dirty packages
    let mut dirty_pkg_names: Vec<String> = pkgs
        .iter()
        .filter(|pkg| cap.dirty_paths.iter().any(|p| path_in_package(p, pkg)))
        .map(|p| p.name.clone())
        .collect();
    dirty_pkg_names.sort();
    dirty_pkg_names.dedup();

    let mut dirty_area_names: Vec<String> = pkgs
        .iter()
        .filter(|pkg| cap.dirty_paths.iter().any(|p| path_in_package(p, pkg)))
        .map(|p| p.package_area.clone())
        .collect();
    dirty_area_names.sort();
    dirty_area_names.dedup();

    values.insert("dirty_packages".into(), string_array(dirty_pkg_names.clone()));
    values.insert(
        "dirty_package_areas".into(),
        string_array(dirty_area_names.clone()),
    );

    // Staged packages
    let mut staged_pkg_names: Vec<String> = pkgs
        .iter()
        .filter(|pkg| cap.staged_paths.iter().any(|p| path_in_package(p, pkg)))
        .map(|p| p.name.clone())
        .collect();
    staged_pkg_names.sort();
    staged_pkg_names.dedup();

    let mut staged_area_names: Vec<String> = pkgs
        .iter()
        .filter(|pkg| cap.staged_paths.iter().any(|p| path_in_package(p, pkg)))
        .map(|p| p.package_area.clone())
        .collect();
    staged_area_names.sort();
    staged_area_names.dedup();

    values.insert(
        "staged_packages".into(),
        string_array(staged_pkg_names.clone()),
    );
    values.insert(
        "staged_package_areas".into(),
        string_array(staged_area_names.clone()),
    );

    // Current package/area boolean flags
    let cur_pkg_name = cap.current_package.as_ref().map(|p| &p.name);
    let cur_area = cap.current_package_area.as_deref();

    values.insert(
        "current_package_has_staged_files".into(),
        Value::Bool(cur_pkg_name.is_some_and(|name| staged_pkg_names.contains(name))),
    );
    values.insert(
        "current_package_area_has_staged_files".into(),
        Value::Bool(cur_area.is_some_and(|area| staged_area_names.iter().any(|a| a == area))),
    );
    values.insert(
        "current_package_has_dirty_files".into(),
        Value::Bool(cur_pkg_name.is_some_and(|name| dirty_pkg_names.contains(name))),
    );
    values.insert(
        "current_package_area_has_dirty_files".into(),
        Value::Bool(cur_area.is_some_and(|area| dirty_area_names.iter().any(|a| a == area))),
    );
}

// ── Programming language and package manager ──────────────────────

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use serde_json::{Map, json};

    use super::*;

    fn file_changes(cap: &ContextCapture) -> Map<String, Value> {
        let mut values = Map::new();
        populate_file_changes(cap, &mut values);
        values
    }

    #[test]
    fn git_lists_are_sorted_and_source_code_is_chosen_by_path() {
        let mut cap = ContextCapture::for_test_monorepo_with_packages(&[("app", "app")]);
        cap.dirty_paths = ["docs/z.md", "app/src/lib.rs", "Cargo.toml", "app/README.md"].map(PathBuf::from).to_vec();
        cap.staged_paths = ["b.md", "a.md"].map(PathBuf::from).to_vec();
        cap.untracked_paths = vec![PathBuf::from("new/file.rs")];

        let values = file_changes(&cap);

        assert_eq!(values["dirty_files"], json!(["Cargo.toml", "app/README.md", "app/src/lib.rs", "docs/z.md"]));
        assert_eq!(values["dirty_source_code_files"], json!(["app/src/lib.rs"]));
        assert_eq!(values["staged_files"], json!(["a.md", "b.md"]));
        assert_eq!(values["untracked_files"], json!(["new/file.rs"]));
    }

    /// `\` is an ordinary filename character on Unix: the list keeps it, as
    /// a selected file's spelling does, rather than inventing a directory.
    #[test]
    #[cfg(unix)]
    fn a_unix_backslash_name_is_listed_as_git_reports_it() {
        let mut cap = ContextCapture::for_test_monorepo_with_packages(&[]);
        cap.dirty_paths = vec![PathBuf::from(r"docs/my\report.md")];

        assert_eq!(file_changes(&cap)["dirty_files"], json!([r"docs/my\report.md"]));
    }

    #[test]
    #[cfg(unix)]
    fn a_non_unicode_name_keeps_its_lossy_rendering() {
        use std::os::unix::ffi::OsStrExt;

        let mut cap = ContextCapture::for_test_monorepo_with_packages(&[]);
        cap.untracked_paths = vec![PathBuf::from(std::ffi::OsStr::from_bytes(b"bad\xFF.md"))];

        assert_eq!(file_changes(&cap)["untracked_files"], json!(["bad\u{FFFD}.md"]));
    }

    #[test]
    #[cfg(windows)]
    fn windows_native_separators_are_listed_with_forward_slashes() {
        let mut cap = ContextCapture::for_test_monorepo_with_packages(&[]);
        cap.dirty_paths = vec![PathBuf::from(r"docs\sub\x.md"), PathBuf::from(r"src\lib.rs")];

        let values = file_changes(&cap);

        assert_eq!(values["dirty_files"], json!(["docs/sub/x.md", "src/lib.rs"]));
        assert_eq!(values["dirty_source_code_files"], json!(["src/lib.rs"]));
    }

    #[test]
    fn a_change_is_not_attributed_to_a_package_whose_path_is_only_a_name_prefix() {
        let mut cap = ContextCapture::for_test_monorepo_with_packages(&[
            ("app", "app"),
            ("app-extra", "app-extra"),
        ]);
        cap.dirty_paths = vec![PathBuf::from("app-extra/src/lib.rs")];
        cap.staged_paths = cap.dirty_paths.clone();

        let mut values = Map::new();
        populate_package_changes(&cap, &mut values);

        assert_eq!(values["dirty_packages"], json!(["app-extra"]));
        assert_eq!(values["staged_packages"], json!(["app-extra"]));
    }
}
