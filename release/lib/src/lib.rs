//! A committed-tree comparison for reviewed version bumps.

pub mod changelog;
pub mod lockfile;
mod git;
mod manifests;

use std::{collections::BTreeSet, path::Path};

use semver::Version;
use serde::Serialize;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct Violation {
    pub path: String,
    pub code: &'static str,
    pub detail: String,
}

impl Violation {
    pub(crate) fn new(path: impl Into<String>, code: &'static str, detail: impl Into<String>) -> Self {
        Self { path: path.into(), code, detail: detail.into() }
    }
}

impl std::fmt::Display for Violation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}: {}", self.path, self.code, self.detail)
    }
}

impl std::error::Error for Violation {}

pub type GuardError = Violation;

#[derive(Clone, Debug, Serialize)]
pub struct Package {
    pub name: String,
    pub manifest: String,
    pub changelog: String,
    pub from: Version,
    pub to: Version,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    Conforming,
    Rejected,
}

#[derive(Debug, Serialize)]
pub struct Verdict {
    pub schema_version: u32,
    pub base: String,
    pub head: String,
    pub base_tree: String,
    pub head_tree: String,
    pub outcome: Outcome,
    pub packages: Vec<Package>,
    pub paths: Vec<String>,
    pub violations: Vec<Violation>,
}

pub fn check(repo: &Path, base: &str, head: &str) -> Result<Verdict, GuardError> {
    if base == head {
        return Err(Violation::new("", "invalid-input", "comparison requires distinct commits"));
    }
    let repo = git::open(repo)?;
    let old_tree = git::commit_tree(&repo, base)?;
    let new_tree = git::commit_tree(&repo, head)?;
    let base_tree = old_tree.id.to_string();
    let head_tree = new_tree.id.to_string();
    let before = git::entries(&old_tree)?;
    let after = git::updated_entries(&old_tree, &new_tree, &before)?;
    let changed: BTreeSet<_> = before.keys().chain(after.keys())
        .filter(|path| before.get(*path) != after.get(*path)).collect();
    let mut verdict = Verdict {
        schema_version: 1, base: base.to_owned(), head: head.to_owned(), base_tree, head_tree,
        outcome: Outcome::Rejected, packages: vec![], paths: changed.iter().map(|path| git::escaped(path)).collect(),
        violations: vec![],
    };
    let check = || -> Result<Vec<Package>, Violation> {
        for path in ["Cargo.toml", "release-plz.toml"] {
            if changed.iter().any(|changed| changed.as_slice() == path.as_bytes()) {
                return Err(Violation::new(path, "manifest-change", "root policy changed"));
            }
        }
        let (packages, mut allowed) = manifests::compare(&repo, &before, &after)?;
        if packages.is_empty() {
            return Err(Violation::new("Cargo.toml", "no-version-bump", "no workspace package version increased"));
        }
        allowed.insert("Cargo.lock".into());
        let lock = |tree: &git::Tree| {
            if !tree.contains_key(b"Cargo.lock".as_slice()) {
                return Err(Violation::new("Cargo.lock", "lockfile-change", "the root lockfile is missing"));
            }
            git::text(&repo, tree, "Cargo.lock")
        };
        lockfile::verify(&lock(&before)?, &lock(&after)?, &packages)?;
        for pkg in &packages {
            let path = &pkg.changelog;
            let old = before.contains_key(path.as_bytes()).then(|| git::text(&repo, &before, path)).transpose()?;
            let new = git::text(&repo, &after, path)?;
            changelog::verify(old.as_deref(), &new, &pkg.to)
                .map_err(|error| Violation::new(path, "changelog-change", error))?;
            allowed.insert(path.clone());
        }
        for raw in changed {
            let path = std::str::from_utf8(raw).map_err(|_| Violation::new(git::escaped(raw), "unsupported-path", "path is not UTF-8"))?;
            if !allowed.contains(path)
                || before.get(raw).is_some_and(|entry| entry.mode != 0o100644)
                || after.get(raw).is_none_or(|entry| entry.mode != 0o100644)
            {
                return Err(Violation::new(git::escaped(raw), "unsupported-path", "edit is outside generated release content"));
            }
        }
        Ok(packages)
    };
    match check() {
        Ok(packages) => {
            verdict.packages = packages;
            verdict.outcome = Outcome::Conforming;
        }
        Err(error) if error.code == "object-unavailable" => return Err(error),
        Err(violation) => verdict.violations.push(violation),
    }
    Ok(verdict)
}

pub fn committed_section(repo: &Path, commit: &str, path: &str, version: &str) -> Result<changelog::Section, GuardError> {
    let repo = git::open(repo)?;
    let tree = git::entries(&git::commit_tree(&repo, commit)?)?;
    let text = git::text(&repo, &tree, path)?;
    let version = version.parse::<Version>().map_err(|error| Violation::new(path, "invalid-version", error.to_string()))?;
    changelog::release_section(&text, &version).map_err(|error| Violation::new(path, "changelog-change", error))
}
