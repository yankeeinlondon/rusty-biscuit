//! Exercise the release-sensitive tests against a disposable copy at new versions.
//!
//! `just -f release/justfile test-version-bumps` runs this; `release/docs/guard.md`
//! describes what it proves. Every write lands in a temporary copy or the
//! invocation's Cargo target directory.

use std::{collections::BTreeMap, error::Error, fs, path::{Path, PathBuf}, process::{Command, Output}};

use release::Package;
use semver::{Version, VersionReq};
use toml::{Table, Value};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

/// Package directories whose version moves by one patch.
const BUMPED: [&str; 5] = ["queue/cli", "unchained-ai/cli", "sniff/cli", "tree-hugger/lib", "tree-hugger/cli"];

/// The version-pinned test groups: area, exact Nextest expression, and the
/// number of tests it must run, so a filter that matches nothing cannot pass.
const GROUPS: [(&str, &str, usize); 4] = [
    ("queue", "test(=cli_shows_version) | test(=cli_short_version_works)", 2),
    ("unchained-ai", "test(=test_version) & package(unchained-ai-cli)", 1),
    ("sniff", "test(=snapshots::help_output_snapshot) & package(sniff-detection-cli)", 1),
    ("tree-hugger", "test(=golden::json_symbols_over_multi_match_the_golden) | test(=golden::jsonl_symbols_over_multi_match_the_golden)", 2),
];

fn main() -> Result<()> {
    let root = PathBuf::from(text(git(Path::new(env!("CARGO_MANIFEST_DIR"))).args(["rev-parse", "--show-toplevel"]))?.trim());
    let target = target_directory(&root)?;
    let scratch = tempfile::tempdir()?;
    let copy = scratch.path();
    copy_checkout(&root, copy)?;
    run(git(copy).args(["init", "-q"]))?;
    let base = commit(copy, "rehearsal base")?;

    let bumps = bump(copy)?;
    let lock = copy.join("Cargo.lock");
    let before = fs::read_to_string(&lock)?;
    run(Command::new("cargo").current_dir(copy).env("CARGO_TARGET_DIR", &target)
        .args(["update", "--workspace", "--offline"]))?;
    release::lockfile::verify(&before, &fs::read_to_string(&lock)?, &bumps)?;
    println!("lockfile: only the {} bumped local entries and their edges changed", bumps.len());

    // The bump includes packages that release-plz.toml does not enable, so a
    // guard that reads the real workspace and release configuration rejects
    // it for exactly that reason, stopping at `queue-cli`, instead of failing
    // to parse them. `sniff-detection-cli` is eligible on its own.
    let head = commit(copy, "rehearsal bump")?;
    let verdict = release::check(copy, &base, &head)?;
    let codes: Vec<_> = verdict.violations.iter().map(|violation| violation.code).collect();
    if codes != ["ineligible-package"] {
        return Err(format!("unexpected guard verdict over the real workspace: {:?}", verdict.violations).into());
    }
    println!("guard: {} ({})", verdict.violations[0], verdict.paths.len());

    for (area, filter, expected) in GROUPS {
        let output = Command::new("just").current_dir(copy.join(area))
            .env("CARGO_TARGET_DIR", &target).env("CARGO_NET_OFFLINE", "true")
            .env("GIT_TERMINAL_PROMPT", "0").env("BISCUIT_SLOW_TESTS", "off")
            .env("BISCUIT_TEST_NARROW", filter)
            .args(["test", "--locked", "--offline"]).output()?;
        let log = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
        let summary = format!("{expected} test{} run: {expected} passed", if expected == 1 { "" } else { "s" });
        if !output.status.success() || !log.contains(&summary) {
            return Err(format!("{area} bumped-version tests did not report \"{summary}\":\n{log}").into());
        }
        println!("{area}: {summary} at the bumped versions");
    }
    Ok(())
}

/// Copies tracked and untracked, nonignored files. Links are recreated, never
/// followed, and `fs::copy` keeps permission bits.
fn copy_checkout(root: &Path, copy: &Path) -> Result<()> {
    let listed = run(git(root).args(["ls-files", "-z", "--cached", "--others", "--exclude-standard"]))?;
    for raw in listed.stdout.split(|byte| *byte == 0).filter(|path| !path.is_empty()) {
        let path = std::str::from_utf8(raw)?;
        let from = root.join(path);
        let to = copy.join(path);
        let metadata = match fs::symlink_metadata(&from) {
            Ok(metadata) => metadata,
            // Deleted in the checkout but still in the index.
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
    Ok(())
}

fn bump(copy: &Path) -> Result<Vec<Package>> {
    let mut bumps = Vec::new();
    let mut targets = BTreeMap::new();
    for directory in BUMPED {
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
    Ok(bumps)
}

/// Raises an internal path requirement only when the bump would fall outside it.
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

/// The directory Cargo itself would build into, wherever configuration puts it.
fn target_directory(root: &Path) -> Result<PathBuf> {
    let metadata = text(Command::new("cargo").current_dir(root)
        .args(["metadata", "--no-deps", "--format-version", "1", "--offline"]))?;
    let metadata: serde_json::Value = serde_json::from_str(&metadata)?;
    Ok(PathBuf::from(metadata["target_directory"].as_str().ok_or("cargo metadata reported no target directory")?))
}

fn git(directory: &Path) -> Command {
    let mut command = Command::new("git");
    command.current_dir(directory).args([
        "-c", "user.name=Rehearsal", "-c", "user.email=rehearsal@example.invalid",
        "-c", "commit.gpgsign=false", "-c", "core.hooksPath=.git/no-hooks",
    ]);
    command
}

fn commit(copy: &Path, message: &str) -> Result<String> {
    run(git(copy).args(["add", "-A"]))?;
    run(git(copy).args(["commit", "-qm", message]))?;
    Ok(text(git(copy).args(["rev-parse", "HEAD"]))?.trim().to_owned())
}

fn text(command: &mut Command) -> Result<String> {
    Ok(String::from_utf8(run(command)?.stdout)?)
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
