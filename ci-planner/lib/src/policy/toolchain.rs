//! The build key's repository inputs, the package area rule, and release
//! eligibility.
//!
//! Ported from the retired Python planner: `rust_channel`, `lockfile_digest`,
//! `package_area`, and `release_eligible_packages`, with the part of
//! `scripts/ci/release_path.py::load_release_config` eligibility reads.

use std::collections::BTreeSet;
use std::sync::OnceLock;

use regex::Regex;

use super::display_path;
use super::pyfmt::{no_such_file, repr_list, repr_str, toml_error, toml_type};
use crate::error::{PlanError, Result};
use crate::host::Workspace;
use crate::tables::ROOT_AREA;

/// `_TOOLCHAIN_CHANNEL`.
fn toolchain_channel() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| Regex::new(r#"(?m)^\s*channel\s*=\s*"([^"]+)""#).expect("a valid pattern"))
}

/// `LOCKFILE_PATH`, read by the reference from `gate-input-policy.json`.
const LOCKFILE_PATH: &str = "Cargo.lock";

/// The pinned toolchain channel from `rust-toolchain.toml`, the repository's
/// single toolchain authority (`rust_channel`). Read by pattern, as the
/// reference does, not by a TOML parse.
///
/// # Errors
///
/// A runtime error when the file is missing or names no channel.
pub fn rust_channel(workspace: &dyn Workspace) -> Result<String> {
    let path = "rust-toolchain.toml";
    let shown = display_path(workspace, path);
    let text = workspace.read_text(path)?.ok_or_else(|| {
        PlanError::runtime(format!(
            "cannot read the pinned toolchain from {shown}: {}",
            no_such_file(&shown)
        ))
    })?;
    toolchain_channel()
        .captures(&text)
        .and_then(|found| found.get(1))
        .map(|channel| channel.as_str().to_owned())
        .ok_or_else(|| PlanError::runtime(format!("{shown} declares no [toolchain] channel")))
}

/// The build key's stand-in for the resolved dependency graph: the planned
/// build key of `Cargo.lock`'s text (`lockfile_digest`), the same digest
/// `ci-build key` answers for it.
///
/// # Errors
///
/// A runtime error when the lockfile is absent.
pub fn lockfile_digest(workspace: &dyn Workspace) -> Result<String> {
    let text = workspace
        .read_text(LOCKFILE_PATH)?
        .ok_or_else(|| PlanError::runtime(no_such_file(&display_path(workspace, LOCKFILE_PATH))))?;
    Ok(biscuit_hash::planned_build_key(&text))
}

/// The package area of a manifest directory relative to the root
/// (`package_area`): its parent directory, or [`ROOT_AREA`] for a package
/// directly under the root, through `sniff`'s rule.
///
/// # Errors
///
/// A runtime error when the parent directory is itself named `root`, which
/// would share one area with the repository root.
pub fn package_area(relative_manifest_directory: &str) -> Result<String> {
    let area = sniff::filesystem::repo::package_area_from_manifest_dir(relative_manifest_directory);
    if area.is_empty() || area == "." {
        return Ok(ROOT_AREA.to_owned());
    }
    if area == ROOT_AREA {
        // The reference formats the `PurePosixPath` it was handed with `!r`.
        return Err(PlanError::runtime(format!(
            "PurePosixPath({}) sits in a directory named {}, the planner's name for the repository-root area; the \
             two would share one area",
            repr_str(relative_manifest_directory),
            repr_str(ROOT_AREA)
        )));
    }
    Ok(area)
}

/// `release_path.APPROVED_RELEASE_SET`, sorted.
const APPROVED_RELEASE_SET: &[&str] = &["ci-planner-cli", "evidence-client-cli", "git-wt-cli", "sniff-detection-cli"];
/// `release_path.PR_BRANCH_PREFIX`.
const PR_BRANCH_PREFIX: &str = "release-plz-";
/// `release_path.TAG_TEMPLATE`.
const TAG_TEMPLATE: &str = "{{ package }}-v{{ version }}";
/// `release_path._CARRIED_SETTINGS`.
const CARRIED_SETTINGS: &[&str] = &[
    "git_release_enable",
    "git_release_draft",
    "git_release_type",
    "git_release_latest",
    "git_release_name",
    "git_release_body",
    "git_tag_enable",
    "semver_check",
];

/// A `ReleasePathError`, which renders as `{path}: {message}`.
fn located(path: &str, message: impl std::fmt::Display) -> PlanError {
    PlanError::runtime(format!("{path}: {message}"))
}

enum Wanted {
    Bool(bool),
    Str(&'static str),
}

/// The packages `release-plz.toml` enables (`release_eligible_packages`),
/// through the validation `release_path.load_release_config` applies: the
/// workspace settings publication relies on, each `[[package]]` entry's
/// shape, and an enabled set equal to the approved first-release allowlist.
///
/// # Errors
///
/// A runtime error located as `release_path.ReleasePathError` locates it.
pub fn release_eligible_packages(workspace: &dyn Workspace) -> Result<BTreeSet<String>> {
    let source = "release-plz.toml";
    let text = workspace
        .read_text(source)?
        .ok_or_else(|| PlanError::runtime(no_such_file(&display_path(workspace, source))))?;
    let document: toml::Table =
        toml::from_str(&text).map_err(|error| located(source, format!("invalid TOML: {}", toml_error(&error, &text))))?;

    let workspace_table = match document.get("workspace") {
        None => return Err(located("workspace", "is absent")),
        Some(toml::Value::Table(table)) => table,
        Some(other) => return Err(located("workspace", format!("must be an object, found {}", toml_type(other)))),
    };
    let expected = [
        ("release", Wanted::Bool(false)),
        ("git_only", Wanted::Bool(true)),
        ("publish", Wanted::Bool(false)),
        ("release_always", Wanted::Bool(false)),
        ("pr_branch_prefix", Wanted::Str(PR_BRANCH_PREFIX)),
        ("git_tag_name", Wanted::Str(TAG_TEMPLATE)),
    ];
    for (key, wanted) in expected {
        let path = format!("{source}:workspace.{key}");
        let Some(value) = workspace_table.get(key) else {
            return Err(located(&path, "is absent"));
        };
        match (wanted, value) {
            (Wanted::Bool(wanted), toml::Value::Boolean(found)) => {
                if *found != wanted {
                    let shown = |flag: bool| if flag { "True" } else { "False" };
                    return Err(located(&path, format!("must be {}, found {}", shown(wanted), shown(*found))));
                }
            }
            (Wanted::Bool(_), other) => {
                return Err(located(&path, format!("must be a boolean, found {}", toml_type(other))));
            }
            (Wanted::Str(wanted), toml::Value::String(found)) => {
                if found.is_empty() {
                    return Err(located(&path, "must not be empty"));
                }
                if found != wanted {
                    return Err(located(
                        &path,
                        format!("must be {}, found {}", repr_str(wanted), repr_str(found)),
                    ));
                }
            }
            (Wanted::Str(_), other) => {
                return Err(located(&path, format!("must be a string, found {}", toml_type(other))));
            }
        }
    }
    for key in CARRIED_SETTINGS {
        if let Some(value) = workspace_table.get(*key)
            && !matches!(value, toml::Value::String(_) | toml::Value::Boolean(_))
        {
            return Err(located(
                &format!("{source}:workspace.{key}"),
                format!("must be a string or boolean, found {}", toml_type(value)),
            ));
        }
    }
    if !matches!(workspace_table.get("git_release_draft"), None | Some(toml::Value::Boolean(false))) {
        return Err(located(
            &format!("{source}:workspace.git_release_draft"),
            "must be false; publication refuses draft Releases",
        ));
    }

    let raw_packages = match document.get("package") {
        None => return Err(located("package", "is absent")),
        Some(toml::Value::Array(items)) => items,
        Some(other) => {
            return Err(located(
                &format!("{source}:package"),
                format!("must be a list of tables, found {}", toml_type(other)),
            ));
        }
    };
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut enabled: BTreeSet<String> = BTreeSet::new();
    for (index, entry) in raw_packages.iter().enumerate() {
        let place = format!("{source}:package[{index}]");
        let Some(entry) = entry.as_table() else {
            return Err(located(&place, format!("must be a table, found {}", toml_type(entry))));
        };
        let name = required_str(entry, "name").map_err(|(path, message)| located(&format!("{place}.{path}"), message))?;
        if !names.insert(name.to_owned()) {
            return Err(located(&format!("{place}.name"), format!("duplicate package {}", repr_str(name))));
        }
        match entry.get("release") {
            None => {}
            Some(toml::Value::Boolean(true)) => {
                enabled.insert(name.to_owned());
            }
            Some(toml::Value::Boolean(false)) => {}
            Some(other) => {
                return Err(located(
                    &format!("{place}.release"),
                    format!("must be a boolean, found {}", toml_type(other)),
                ));
            }
        }
        if entry.contains_key("changelog_path") {
            required_str(entry, "changelog_path").map_err(|(path, message)| located(&format!("{place}.{path}"), message))?;
        }
    }

    if !enabled.iter().map(String::as_str).eq(APPROVED_RELEASE_SET.iter().copied()) {
        return Err(located(
            &format!("{source}:package"),
            format!(
                "release-eligible packages must be exactly {}, found {}",
                repr_list(APPROVED_RELEASE_SET),
                repr_list(&enabled)
            ),
        ));
    }
    Ok(enabled)
}

/// `release_path.req_str`: a present, non-empty string; the error is
/// `(path, message)` for the caller to locate.
fn required_str<'a>(table: &'a toml::Table, key: &str) -> std::result::Result<&'a str, (String, String)> {
    match table.get(key) {
        None => Err((key.to_owned(), "is absent".to_owned())),
        Some(toml::Value::String(text)) if text.is_empty() => Err((key.to_owned(), "must not be empty".to_owned())),
        Some(toml::Value::String(text)) => Ok(text),
        Some(other) => Err((
            key.to_owned(),
            format!("must be a string, found {}", toml_type(other)),
        )),
    }
}
