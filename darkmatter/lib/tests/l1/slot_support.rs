//! Shared fixtures for schema-slot tests: the configuration whose
//! `permissions.file-read` decides which reads a slot may make without
//! asking, written into a temp home (never the developer's), and `git` with
//! a fixture identity.

use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};

/// A `permissions` block pre-approving no read.
pub(crate) const NO_READS: &str = "permissions:\n    file-read: []\n";

/// The `.darkmatter.yaml` text whose `permissions.file-read` lists `entries`.
pub(crate) fn file_read_config(entries: &[&str]) -> String {
    if entries.is_empty() {
        return NO_READS.to_string();
    }
    let list: String = entries.iter().map(|entry| format!("        - \"{entry}\"\n")).collect();
    format!("permissions:\n    file-read:\n{list}")
}

/// Writes `home/.darkmatter.yaml` pre-approving exactly `entries`.
pub(crate) fn write_user_permissions(home: &Path, entries: &[&str]) {
    std::fs::create_dir_all(home).expect("home");
    std::fs::write(home.join(".darkmatter.yaml"), file_read_config(entries)).expect("user configuration");
}

/// The user configuration of `home` (no repository), captured after
/// writing `entries` as its `permissions.file-read`.
pub(crate) fn user_permissions(home: &Path, entries: &[&str]) -> Arc<ConfigSnapshot> {
    write_user_permissions(home, entries);
    let context = biscuit_file::FileResolutionContext::from_snapshot(home, Some(home.to_path_buf()), HashMap::new());
    Arc::new(ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).expect("the configuration loads"))
}

/// Runs Git in `root` with a fixture identity and no host configuration.
pub(crate) fn git(root: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=fixture", "-c", "user.email=fixture@example.com", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
        .status()
        .expect("git must be runnable");
    assert!(status.success(), "git {args:?} failed in {}", root.display());
}

/// `node` with every local `$ref` into `root` replaced by its target (and the
/// ref's sibling keywords kept beside it), recursively, so a test can read a
/// structured named type at its use site although the schema stores it once
/// in the root `$defs`. A ref back into a target already being opened stays
/// a ref.
pub(crate) fn open_refs(root: &serde_json::Value, node: &serde_json::Value) -> serde_json::Value {
    open_refs_within(root, node, &mut Vec::new())
}

fn open_refs_within(root: &serde_json::Value, node: &serde_json::Value, opening: &mut Vec<String>) -> serde_json::Value {
    use serde_json::Value;
    match node {
        Value::Object(map) => {
            if let Some(target) = map.get("$ref").and_then(Value::as_str)
                && let Some(pointer) = target.strip_prefix('#')
                && !opening.iter().any(|open| open == target)
            {
                let referenced = root.pointer(pointer).unwrap_or_else(|| panic!("dangling $ref {target}"));
                opening.push(target.to_string());
                let mut opened = open_refs_within(root, referenced, opening);
                opening.pop();
                if let Value::Object(opened_map) = &mut opened {
                    for (key, value) in map.iter().filter(|(key, _)| key.as_str() != "$ref") {
                        opened_map.insert(key.clone(), open_refs_within(root, value, opening));
                    }
                }
                return opened;
            }
            Value::Object(map.iter().map(|(key, value)| (key.clone(), open_refs_within(root, value, opening))).collect())
        }
        Value::Array(items) => Value::Array(items.iter().map(|item| open_refs_within(root, item, opening)).collect()),
        other => other.clone(),
    }
}
