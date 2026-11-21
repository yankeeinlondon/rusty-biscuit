//! Exercise the release-sensitive tests against a disposable copy at new versions.

use std::{collections::BTreeMap, error::Error, fs, path::{Path, PathBuf}, process::{Command, Output}};

use release::Package;
use semver::{Version, VersionReq};
use toml::{Table, Value};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn main() -> Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize()?;
    let scratch = tempfile::tempdir()?;
    let copy = scratch.path();
    let listed = run(Command::new("git").current_dir(&root).args([
        "ls-files", "-z", "--cached", "--others", "--exclude-standard",
    ]))?;
    for raw in listed.stdout.split(|byte| *byte == 0).filter(|path| !path.is_empty()) {
        let path = std::str::from_utf8(raw)?;
        let from = root.join(path);
        let to = copy.join(path);
        let metadata = match fs::symlink_metadata(&from) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.into()),
        };
        if !metadata.is_file() && !metadata.is_symlink() { continue; }
        fs::create_dir_all(to.parent().expect("copied path has a parent"))?;
        if metadata.is_symlink() {
            if !to.is_symlink() { copy_link(&from, &to)?; }
        } else {
            fs::copy(&from, &to)?;
        }
    }
    run(Command::new("git").current_dir(copy).args(["init", "-q"]))?;
    let mut bumps = Vec::new();
    let mut targets = BTreeMap::new();
    for directory in ["queue/cli", "unchained-ai/cli", "sniff/cli", "tree-hugger/lib", "tree-hugger/cli"] {
        let path = format!("{directory}/Cargo.toml");
        let mut data = fs::read_to_string(copy.join(&path))?.parse::<Table>()?;
        let package = data["package"].as_table_mut().ok_or("missing package table")?;
        let name = package["name"].as_str().ok_or("missing package name")?.to_owned();
        let from: Version = package["version"].as_str().ok_or("missing package version")?.parse()?;
        let to = Version::new(from.major, from.minor, from.patch.checked_add(1).ok_or("patch version overflow")?);
        targets.insert(copy.join(directory).canonicalize()?, to.clone());
        package.insert("version".into(), Value::String(to.to_string()));
        fs::write(copy.join(&path), toml::to_string(&data)?)?;
        bumps.push(Package { name, manifest: path, changelog: String::new(), from, to });
    }
    let workspace = fs::read_to_string(copy.join("Cargo.toml"))?.parse::<Table>()?;
    let members = workspace["workspace"]["members"].as_array().ok_or("missing workspace members")?;
    let mut manifests = vec![copy.join("Cargo.toml")];
    for member in members {
        let member = member.as_str().ok_or("expected a workspace member path")?;
        manifests.push(copy.join(member).join("Cargo.toml"));
    }
    for manifest in manifests {
        let mut data = fs::read_to_string(&manifest)?.parse::<Table>()?;
        let owner = manifest.parent().expect("manifest directory");
        let mut changed = adjust(&mut data, owner, &targets)?;
        if let Some(Value::Table(workspace)) = data.get_mut("workspace") {
            changed |= adjust(workspace, owner, &targets)?;
        }
        if let Some(Value::Table(targets_table)) = data.get_mut("target") {
            for target in targets_table.iter_mut().filter_map(|(_, value)| value.as_table_mut()) {
                changed |= adjust(target, owner, &targets)?;
            }
        }
        if changed { fs::write(&manifest, toml::to_string(&data)?)?; }
    }
    let target = std::env::var_os("CARGO_TARGET_DIR").map(PathBuf::from)
        .map_or_else(|| root.join("target"), |path| std::env::current_dir().expect("current directory").join(path));
    let lock = copy.join("Cargo.lock");
    let before = fs::read_to_string(&lock)?;
    run(Command::new("cargo").current_dir(copy).env("CARGO_TARGET_DIR", &target)
        .args(["update", "--workspace", "--offline"]))?;
    release::lockfile::verify(&before, &fs::read_to_string(lock)?, &bumps)?;
    for (area, filters) in [
        ("queue", &["cli_shows_version", "cli_short_version_works"][..]),
        ("unchained-ai", &["test_version"][..]),
        ("sniff", &["snapshots::help_output_snapshot"][..]),
        ("tree-hugger", &["golden::json_symbols_over_multi_match_the_golden", "golden::jsonl_symbols_over_multi_match_the_golden"][..]),
    ] {
        let status = Command::new("just").current_dir(copy.join(area))
            .env("CARGO_TARGET_DIR", &target).env("CARGO_NET_OFFLINE", "true")
            .env("GIT_TERMINAL_PROMPT", "0").args(["test", "--locked", "--offline"])
            .args(filters).status()?;
        if !status.success() { return Err(format!("{area} bumped-version test failed: {status}").into()); }
    }
    Ok(())
}

fn adjust(table: &mut Table, root: &Path, targets: &BTreeMap<PathBuf, Version>) -> Result<bool> {
    let mut changed = false;
    for key in ["dependencies", "dev-dependencies", "build-dependencies", "dev_dependencies", "build_dependencies"] {
        let Some(Value::Table(dependencies)) = table.get_mut(key) else { continue; };
        for dependency in dependencies.iter_mut().filter_map(|(_, value)| value.as_table_mut()) {
            let (Some(path), Some(requirement)) = (
                dependency.get("path").and_then(Value::as_str),
                dependency.get("version").and_then(Value::as_str),
            ) else { continue; };
            let Ok(path) = root.join(path).canonicalize() else { continue; };
            if let Some(version) = targets.get(&path)
                && !VersionReq::parse(requirement)?.matches(version)
            {
                dependency.insert("version".into(), Value::String(version.to_string()));
                changed = true;
            }
        }
    }
    Ok(changed)
}

fn run(command: &mut Command) -> Result<Output> {
    let output = command.env("GIT_TERMINAL_PROMPT", "0").output()?;
    if !output.status.success() {
        return Err(format!("{command:?}: {}", String::from_utf8_lossy(&output.stderr)).into());
    }
    Ok(output)
}

#[cfg(unix)]
fn copy_link(from: &Path, to: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(from)?, to)
}

#[cfg(windows)]
fn copy_link(from: &Path, to: &Path) -> std::io::Result<()> {
    use std::os::windows::fs::FileTypeExt;
    let target = fs::read_link(from)?;
    if fs::symlink_metadata(from)?.file_type().is_symlink_dir() {
        std::os::windows::fs::symlink_dir(target, to)
    } else {
        std::os::windows::fs::symlink_file(target, to)
    }
}
