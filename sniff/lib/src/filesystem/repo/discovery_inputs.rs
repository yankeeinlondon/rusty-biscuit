//! The files whose appearance, change, or removal can change which packages a
//! repository has, or where they are.
//!
//! A caller that keeps a detected [`RepoInfo`](super::RepoInfo) (a language
//! server, for example) uses this to learn when to detect again: by watching
//! [`discovery_input_globs`], by testing a reported path with
//! [`is_discovery_input`], or by comparing two [`discovery_inputs`] walks.
//!
//! Lockfiles are not discovery inputs. They choose the label of a JavaScript
//! package manager and never a package's root or membership.

use std::path::{Component, Path, PathBuf};

use crate::filesystem::file_types::should_skip_directory_name;

use super::nested::marker_name_matches;
use super::polyglot::package_walk;

/// The exact names of discovery inputs: package manifests, workspace and
/// build-system markers, and the ignore files that bound the detection walk.
///
/// [`PACKAGE_MANIFEST_FILE_NAMES`](super::PACKAGE_MANIFEST_FILE_NAMES) is the
/// subset that makes a directory a package.
pub const DISCOVERY_INPUT_FILE_NAMES: &[&str] = &[
    "Cargo.toml",
    "package.json",
    "pyproject.toml",
    "go.mod",
    "pnpm-workspace.yaml",
    "go.work",
    "settings.gradle",
    "settings.gradle.kts",
    "pom.xml",
    "rush.json",
    "nx.json",
    "project.json",
    "turbo.json",
    "lerna.json",
    "WORKSPACE",
    "WORKSPACE.bazel",
    "MODULE.bazel",
    "BUILD",
    "BUILD.bazel",
    "pants.toml",
    "BUILD.pants",
    ".buckconfig",
    "BUCK",
    "TARGETS",
    ".gitignore",
    ".ignore",
];

/// The file-name endings of discovery inputs with arbitrary names: .NET
/// solutions.
pub const DISCOVERY_INPUT_SUFFIXES: &[&str] = &[".sln", ".slnx"];

/// Whether a change at `path` can change the packages detected at
/// `repo_root`: it is named as a discovery input, lies under `repo_root`, and
/// is in no directory detection always skips (`node_modules`, `target`, ...).
///
/// Judged by spelling alone, so it answers for a deleted file too, and the
/// two paths must be spelled alike. A file Git ignores is accepted, although
/// detection does not see it.
#[must_use]
pub fn is_discovery_input(repo_root: &Path, path: &Path) -> bool {
    let Ok(relative) = path.strip_prefix(repo_root) else {
        return false;
    };
    has_discovery_input_name(path)
        && !relative.parent().is_some_and(|directories| {
            directories.components().any(|component| match component {
                Component::Normal(name) => name.to_str().is_some_and(should_skip_directory_name),
                _ => false,
            })
        })
}

fn has_discovery_input_name(path: &Path) -> bool {
    path.file_name().and_then(|name| name.to_str()).is_some_and(|name| {
        DISCOVERY_INPUT_FILE_NAMES.iter().any(|input| marker_name_matches(name, input))
            || DISCOVERY_INPUT_SUFFIXES.iter().any(|suffix| name.ends_with(suffix))
    })
}

/// File-watcher globs matching every discovery input, and the same names in
/// skipped directories; test what they report with [`is_discovery_input`].
#[must_use]
pub fn discovery_input_globs() -> Vec<String> {
    let names = DISCOVERY_INPUT_FILE_NAMES.iter().map(|name| format!("**/{name}"));
    let suffixes = DISCOVERY_INPUT_SUFFIXES.iter().map(|suffix| format!("**/*{suffix}"));
    names.chain(suffixes).collect()
}

/// Every discovery input now under `repo_root`, sorted. Skips what detection
/// skips, including files Git ignores.
#[must_use]
pub fn discovery_inputs(repo_root: &Path) -> Vec<PathBuf> {
    let mut inputs: Vec<PathBuf> = package_walk(repo_root)
        .filter_map(Result::ok)
        .filter(|entry| !entry.file_type().is_some_and(|kind| kind.is_dir()))
        .map(ignore::DirEntry::into_path)
        .filter(|path| has_discovery_input_name(path))
        .collect();
    inputs.sort();
    inputs
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::filesystem::repo::{PACKAGE_MANIFEST_FILE_NAMES, detection, nested, polyglot};

    fn touch(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }

    #[test]
    fn every_file_detection_reads_membership_from_is_a_discovery_input() {
        let detected = PACKAGE_MANIFEST_FILE_NAMES
            .iter()
            .copied()
            .chain(nested::nested_marker_names())
            .chain(detection::WORKSPACE_MARKERS)
            .chain(polyglot::BAZEL_ROOT_MARKERS)
            .chain(polyglot::BAZEL_LEAF_FILES)
            .chain(polyglot::PANTS_LEAF_FILES)
            .chain(polyglot::BUCK2_LEAF_FILES);
        for name in detected {
            // A lockfile: it picks a package manager's label only.
            if name == "yarn.lock" {
                continue;
            }
            assert!(DISCOVERY_INPUT_FILE_NAMES.contains(&name), "{name}");
        }
    }

    #[test]
    fn inputs_are_recognized_by_name_anywhere_detection_looks() {
        let root = Path::new("/w/repo");
        for relative in DISCOVERY_INPUT_FILE_NAMES.iter().chain(&[
            "packages/app/package.json",
            ".hidden/Cargo.toml",
            "src/App.sln",
            "src/App.slnx",
        ]) {
            assert!(is_discovery_input(root, &root.join(relative)), "{relative}");
        }
        for relative in ["docs/a.md", "schemas/s.yaml", "yarn.lock", "Cargo.toml.bak", "go.work/notes.md"] {
            assert!(!is_discovery_input(root, &root.join(relative)), "{relative}");
        }
        assert_eq!(is_discovery_input(root, &root.join("cargo.TOML")), cfg!(windows));
    }

    #[test]
    fn inputs_in_skipped_directories_or_outside_the_root_are_not() {
        let root = Path::new("/w/repo");
        for relative in ["node_modules/a/package.json", "pkg/target/x/Cargo.toml", ".git/.gitignore"] {
            assert!(!is_discovery_input(root, &root.join(relative)), "{relative}");
        }
        for path in ["/w/Cargo.toml", "/w/repo-two/Cargo.toml", "/elsewhere/go.work"] {
            assert!(!is_discovery_input(root, Path::new(path)), "{path}");
        }
        // Only directories below the root are skipped, not the root's own.
        let nested = Path::new("/w/build/repo");
        assert!(is_discovery_input(nested, &nested.join("Cargo.toml")));
    }

    #[test]
    fn a_walk_finds_exactly_the_inputs_the_predicate_accepts() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        // Git must look like it owns the tree for its ignore rules to apply.
        std::fs::create_dir_all(root.join(".git")).unwrap();
        let files = [
            "Cargo.toml", "go.work", "a/go.mod", "a/notes.md", ".hidden/package.json", "b/App.slnx",
            "node_modules/x/package.json", "b/target/Cargo.toml", "ignored/Cargo.toml",
        ];
        for file in files {
            touch(&root.join(file));
        }
        std::fs::create_dir_all(root.join("pom.xml")).unwrap();
        std::fs::write(root.join(".gitignore"), "ignored/\n").unwrap();

        let found = discovery_inputs(root);
        let mut expected: Vec<PathBuf> = files
            .iter()
            .chain(&[".gitignore"])
            .map(|file| root.join(file))
            .filter(|path| is_discovery_input(root, path) && !path.starts_with(root.join("ignored")))
            .collect();
        expected.sort();
        assert_eq!(found, expected);
        assert_eq!(found.len(), 6, "{found:?}");
    }

    #[test]
    fn the_globs_match_every_input() {
        let globs = discovery_input_globs()
            .iter()
            .fold(globset::GlobSetBuilder::new(), |mut set, glob| {
                set.add(globset::Glob::new(glob).unwrap());
                set
            })
            .build()
            .unwrap();
        for name in DISCOVERY_INPUT_FILE_NAMES.iter().chain(&["App.sln", "App.slnx"]) {
            assert!(globs.is_match(name) && globs.is_match(Path::new("a").join(name)), "{name}");
        }
        assert!(!globs.is_match("a/notes.md"));
    }
}
