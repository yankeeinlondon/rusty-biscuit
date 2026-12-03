//! Standard-library-only structural checks shared by Cargo and the catalog tests.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[path = "classification_table.rs"]
mod classification_table;

macro_rules! prefixes {
    ($($ty:ident => $type_name:literal {
        leaves { $($leaf:ident => $leaf_name:literal,)* }
        optional { $($optional:ident($kind_ty:ident) => $optional_name:literal {
            $($kind:ident => $kind_name:literal,)*
        })* }
        groups { $($group:ident($group_ty:ident) => $group_name:literal {
            $($member:ident => $member_name:literal,)*
        })* }
    })*) => {
        const PREFIXES: &[&str] = &[
            $($type_name,
                $(concat!($type_name, "/", $leaf_name),)*
                $(concat!($type_name, "/", $optional_name),
                    $(concat!($type_name, "/", $optional_name, "/", $kind_name),)*)*
                $(concat!($type_name, "/", $group_name),
                    $(concat!($type_name, "/", $group_name, "/", $member_name),)*)*
            )*
        ];
    };
}
classification_table::classification_table!(prefixes);

const REGENERATE: &str = "run `just user-event-catalog --write` from darkmatter";
const INCLUDE_ROOT: &str = "../../../user-events/";

fn segment_is_valid(segment: &str) -> bool {
    !segment.is_empty()
        && !segment.starts_with('-')
        && !segment.ends_with('-')
        && !segment.contains("--")
        && segment.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

fn prefix_is_valid(prefix: &str) -> bool {
    prefix.split('/').all(segment_is_valid)
}

fn inventory_entries(inventory: &str) -> Result<Vec<String>, String> {
    let mut entries = Vec::new();
    let mut previous: Option<String> = None;
    for (index, line) in inventory.lines().enumerate() {
        let line = line.trim();
        if line.starts_with("//") || line.is_empty()
            || line == "pub(super) const EMBEDDED_TEMPLATES: &[(&str, &str)] = &["
            || line == "];" {
            continue;
        }
        let (prefix, included) = line.strip_prefix("(\"")
            .and_then(|line| line.strip_suffix("\")),"))
            .and_then(|line| line.split_once("\", include_str!(\""))
            .ok_or_else(|| format!("embedded_templates.rs:{}: invalid inventory entry; {REGENERATE}", index + 1))?;
        if !prefix_is_valid(prefix) || !PREFIXES.contains(&prefix) {
            return Err(format!("embedded_templates.rs:{}: unregistered template prefix `{prefix}`; {REGENERATE}", index + 1));
        }
        if let Some(previous) = &previous && previous.as_str() >= prefix {
            return Err(format!("embedded_templates.rs:{}: duplicate or unsorted template prefix `{prefix}`; {REGENERATE}", index + 1));
        }
        let expected = format!("{INCLUDE_ROOT}{prefix}/event.md");
        if included != expected {
            return Err(format!("embedded_templates.rs:{}: template include must be `{expected}`, found `{included}`; {REGENERATE}", index + 1));
        }
        entries.push(prefix.to_owned());
        previous = Some(prefix.to_owned());
    }
    if entries.is_empty() {
        return Err(format!("embedded_templates.rs: empty template inventory; {REGENERATE}"));
    }
    Ok(entries)
}

fn visit(tree: &Path, directory: &Path, found: &mut BTreeSet<String>, watched: &mut Vec<PathBuf>) -> Result<(), String> {
    let metadata = std::fs::symlink_metadata(directory).map_err(|error| format!("{}: {error}", directory.display()))?;
    if metadata.file_type().is_symlink() || !metadata.is_dir() {
        return Err(format!("{}: template directories must be directories, never symlinks", directory.display()));
    }
    watched.push(directory.to_path_buf());
    let mut entries = std::fs::read_dir(directory)
        .map_err(|error| format!("{}: {error}", directory.display()))?
        .collect::<Result<Vec<_>, _>>().map_err(|error| format!("{}: {error}", directory.display()))?;
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        let path = entry.path();
        let kind = entry.file_type().map_err(|error| format!("{}: {error}", path.display()))?;
        if kind.is_symlink() {
            return Err(format!("{}: symlinks are not permitted in the template inventory", path.display()));
        }
        let name = entry.file_name();
        let name = name.to_str().ok_or_else(|| format!("{}: template paths must be UTF-8", path.display()))?;
        if kind.is_dir() {
            if !segment_is_valid(name) {
                return Err(format!("{}: template path segments must be kebab-case", path.display()));
            }
            visit(tree, &path, found, watched)?;
        } else if kind.is_file() && name == "event.md" {
            let relative = directory.strip_prefix(tree).map_err(|_| format!("{}: template is outside the inventory tree", path.display()))?;
            let prefix = relative.iter().map(|segment| segment.to_str().expect("validated UTF-8 directory")).collect::<Vec<_>>().join("/");
            if !prefix_is_valid(&prefix) || !PREFIXES.contains(&prefix.as_str()) {
                return Err(format!("{}: unregistered template prefix `{prefix}`", path.display()));
            }
            found.insert(prefix);
            watched.push(path);
        } else {
            return Err(format!("{}: only <classification>/event.md assets are permitted", path.display()));
        }
    }
    Ok(())
}

/// Checks the generated literal includes against a deterministic, no-follow tree scan.
/// The returned paths include every directory so Cargo observes new nested assets.
pub fn check(tree: &Path, inventory: &str) -> Result<Vec<PathBuf>, String> {
    let expected: BTreeSet<_> = inventory_entries(inventory)?.into_iter().collect();
    let mut found = BTreeSet::new();
    let mut watched = Vec::new();
    visit(tree, tree, &mut found, &mut watched).map_err(|error| format!("{error}; {REGENERATE}"))?;
    if expected != found {
        let missing = expected.difference(&found).cloned().collect::<Vec<_>>();
        let unlisted = found.difference(&expected).cloned().collect::<Vec<_>>();
        return Err(format!("user-event inventory differs from its assets: missing {missing:?}, unlisted {unlisted:?}; {REGENERATE}"));
    }
    Ok(watched)
}
