use std::collections::{BTreeMap, BTreeSet};

use globset::GlobBuilder;
use semver::{Version, VersionReq};
use toml::{Table, Value};

use crate::{Package, Violation, git::{self, Tree}};

const ROOT: &str = "Cargo.toml";
const CONFIG: &str = "release-plz.toml";
const DEPENDENCIES: &[&str] = &["dependencies", "build-dependencies", "dev-dependencies",
    "build_dependencies", "dev_dependencies"];

pub(crate) fn compare(
    repo: &gix::Repository, before: &Tree, after: &Tree,
) -> Result<(Vec<Package>, BTreeSet<String>), Violation> {
    let root = parse(repo, before, ROOT)?;
    let config = parse(repo, before, CONFIG)?;
    let workspace = table(&root, "workspace", ROOT)?.ok_or_else(|| invalid(ROOT, "missing workspace"))?;
    let inherited = table(workspace, "package", ROOT)?.and_then(|table| table.get("version"));
    let shared_deps = table(workspace, "dependencies", ROOT)?;
    let members = discover(repo, before, &root, workspace, shared_deps)?;
    let settings = table(&config, "workspace", CONFIG)?;
    let default_release = settings.map_or(Ok(None), |table| flag(table, "release", CONFIG))?.unwrap_or(true);
    let mut overrides = BTreeMap::new();
    if let Some(overrides_value) = config.get("package") {
        let declarations = overrides_value.as_array().ok_or_else(|| invalid(CONFIG, "package must be an array of tables"))?;
        for entry in declarations {
            let entry = entry.as_table().ok_or_else(|| invalid(CONFIG, "package entry must be a table"))?;
            let name = required(entry, "name", CONFIG)?;
            let release = flag(entry, "release", CONFIG)?.unwrap_or(default_release);
            let changelog = optional_text(entry, "changelog_path", CONFIG)?;
            if let Some(path) = changelog
                && (relative("", path).as_deref() != Some(path) || !path.ends_with(".md"))
            {
                return Err(invalid(CONFIG, format!("invalid changelog path {path:?}")));
            }
            if overrides.insert(name, (release, changelog)).is_some() {
                return Err(invalid(CONFIG, format!("duplicate package override {name}")));
            }
        }
    }
    let mut packages = Vec::new();
    let mut original = BTreeMap::new();
    let mut updated = BTreeMap::new();
    let mut names = BTreeMap::new();
    let mut edited = BTreeSet::new();
    let mut changelogs = BTreeSet::new();
    for path in members {
        let mut old = parse(repo, before, &path)?;
        let old_package = old.get_mut("package").and_then(Value::as_table_mut)
            .ok_or_else(|| invalid(&path, "missing package table"))?;
        let name = required(old_package, "name", &path)?.to_owned();
        if names.insert(path.clone(), name.clone()).is_some() || names.values().filter(|other| **other == name).count() > 1 {
            return Err(invalid(&path, format!("ambiguous member {name}")));
        }
        let old_version = version(old_package.get("version"), inherited, &path)?;
        let mut new = parse(repo, after, &path)?;
        let new_package = new.get_mut("package").and_then(Value::as_table_mut)
            .ok_or_else(|| invalid(&path, "missing package table"))?;
        if old_package.get("version") != new_package.get("version") {
            let new_version = version(new_package.get("version"), inherited, &path)?;
            let (eligible, changelog) = overrides.get(name.as_str()).copied().unwrap_or((default_release, None));
            if !eligible || path == ROOT {
                return Err(Violation::new(&path, "ineligible-package", &name));
            }
            if !matches!(old_package.get("version"), Some(Value::String(_)))
                || !matches!(new_package.get("version"), Some(Value::String(_)))
                || !new_version.cmp_precedence(&old_version).is_gt()
            {
                return Err(Violation::new(&path, "invalid-version", "expected a strictly increasing literal package.version"));
            }
            let changelog = changelog.map_or_else(|| join(parent(&path), "CHANGELOG.md"), str::to_owned);
            if !changelogs.insert(changelog.clone()) {
                return Err(Violation::new(&changelog, "changelog-change", "selected packages share a changelog"));
            }
            packages.push(Package { name, manifest: path.clone(), changelog, from: old_version, to: new_version });
            old_package.remove("version");
            new_package.remove("version");
            edited.insert(path.clone());
        }
        original.insert(path.clone(), old);
        updated.insert(path, new);
    }
    packages.sort_by(|a, b| a.name.cmp(&b.name));
    let bumps: BTreeMap<_, _> = packages.iter().map(|pkg| (pkg.manifest.as_str(), pkg)).collect();

    for (path, mut old) in original {
        let mut new = updated.remove(&path).expect("each original has a candidate");
        for (section, alias, dependency) in dependencies(&old, &path)? {
            let Some(spec) = dependency.as_table() else {
                if dependency.as_str().is_none() {
                    return Err(invalid(&path, format!("{}.{alias} must be a string or table", section.join("."))));
                }
                continue;
            };
            let inherited = flag(spec, "workspace", &path)?.unwrap_or(false);
            let (owner, spec) = if inherited {
                let spec = shared_deps.and_then(|deps| deps.get(&alias))
                    .ok_or_else(|| invalid(&path, format!("missing workspace dependency {alias}")))?;
                let Some(spec) = spec.as_table() else { continue; };
                (ROOT, spec)
            } else {
                (path.as_str(), spec)
            };
            let Some(target) = dependency_path(owner, spec, before)? else { continue; };
            let Some(bump) = bumps.get(target.as_str()) else { continue; };
            if optional_text(spec, "package", owner)?.unwrap_or(&alias) != names[&target] {
                return Err(invalid(&path, format!("{}.{alias} does not name {}", section.join("."), names[&target])));
            }
            let Some(old_requirement) = optional_text(spec, "version", owner)? else { continue; };
            if inherited {
                check_requirement(old_requirement, bump, ROOT, &alias)?;
                continue;
            }
            let Some(new_spec) = dependency_at(&mut new, &section, &alias) else {
                return Err(invalid(&path, format!("missing {}.{alias} table", section.join("."))));
            };
            let Some(new_requirement) = optional_text(new_spec, "version", &path)? else {
                return Err(requirement_error(&path, &alias, "version requirement was removed"));
            };
            check_requirement(new_requirement, bump, &path, &alias)?;
            if old_requirement != new_requirement {
                edited.insert(path.clone());
                new_spec.remove("version");
                dependency_at(&mut old, &section, &alias).expect("original dependency").remove("version");
            }
        }
        if old != new {
            return Err(invalid(&path, "manifest fields outside the release substitution changed"));
        }
        if !edited.contains(&path) && before.get(path.as_bytes()) != after.get(path.as_bytes()) {
            return Err(invalid(&path, "a format-only manifest edit without a release substitution is an ordinary change"));
        }
    }
    if let Some(shared_deps) = shared_deps {
        for (alias, value) in shared_deps {
            let Some(spec) = value.as_table() else { continue; };
            let Some(target) = dependency_path(ROOT, spec, before)? else { continue; };
            if let Some(bump) = bumps.get(target.as_str())
                && let Some(requirement) = optional_text(spec, "version", ROOT)?
            {
                check_requirement(requirement, bump, ROOT, alias)?;
            }
        }
    }
    Ok((packages, edited))
}

fn discover(
    repo: &gix::Repository, tree: &Tree, root: &Table, workspace: &Table, shared: Option<&Table>,
) -> Result<BTreeSet<String>, Violation> {
    let manifest_paths: Vec<_> = tree.iter().filter_map(|(path, entry)| {
        let path = std::str::from_utf8(path).ok()?;
        (entry.mode == 0o100644 && (path == ROOT || path.ends_with("/Cargo.toml"))).then_some(path)
    }).collect();
    let patterns = |key: &str| -> Result<Vec<globset::GlobMatcher>, Violation> {
        let Some(value) = workspace.get(key) else { return Ok(vec![]); };
        value.as_array().ok_or_else(|| invalid(ROOT, format!("workspace.{key} must be an array")))?
            .iter().map(|value| {
                let text = value.as_str().filter(|s| !s.is_empty())
                    .ok_or_else(|| invalid(ROOT, format!("workspace.{key} requires nonempty strings")))?;
                GlobBuilder::new(text.trim_end_matches('/')).literal_separator(true).backslash_escape(false)
                    .build().map(|glob| glob.compile_matcher()).map_err(|err| invalid(ROOT, err.to_string()))
            }).collect()
    };
    let excluded = patterns("exclude")?;
    let is_excluded = |path: &str| excluded.iter().any(|glob| glob.is_match(parent(path)));
    let mut pending = Vec::new();
    for pattern in patterns("members")? {
        let matches: Vec<_> = manifest_paths.iter().filter(|path| pattern.is_match(parent(path))).collect();
        if matches.is_empty() {
            return Err(invalid(ROOT, format!("workspace member pattern {:?} matched no tracked manifest", pattern.glob().glob())));
        }
        pending.extend(matches.into_iter().filter(|path| !is_excluded(path)).map(|path| (*path).to_owned()));
    }
    if root.contains_key("package") {
        pending.push(ROOT.to_owned());
    }
    let mut members = BTreeSet::new();
    while let Some(path) = pending.pop() {
        if !members.insert(path.clone()) { continue; }
        let manifest = parse(repo, tree, &path)?;
        let package = table(&manifest, "package", &path)?.ok_or_else(|| invalid(&path, "missing package table"))?;
        if let Some(owner) = optional_text(package, "workspace", &path)?
            && relative(parent(&path), owner).as_deref() != Some("")
        {
            return Err(invalid(&path, "package.workspace identifies another workspace"));
        }
        for (_, alias, dependency) in dependencies(&manifest, &path)? {
            let Some(mut spec) = dependency.as_table() else { continue; };
            let mut owner = path.as_str();
            if flag(spec, "workspace", &path)?.unwrap_or(false) {
                let Some(shared_spec) = shared.and_then(|deps| deps.get(&alias)).and_then(Value::as_table) else { continue; };
                owner = ROOT;
                spec = shared_spec;
            }
            if let Some(target) = dependency_path(owner, spec, tree)?
                && !is_excluded(&target) && manifest_paths.contains(&target.as_str())
                && !members.contains(&target)
            {
                let dependency = parse(repo, tree, &target)?;
                let package = table(&dependency, "package", &target)?.ok_or_else(|| invalid(&target, "missing package table"))?;
                let owned = match optional_text(package, "workspace", &target)? {
                    Some(owner) => relative(parent(&target), owner).as_deref() == Some(""),
                    None => !dependency.contains_key("workspace"),
                };
                if owned { pending.push(target); }
            }
        }
    }
    Ok(members)
}

type Dependency = (Vec<String>, String, Value);

fn dependencies(manifest: &Table, path: &str) -> Result<Vec<Dependency>, Violation> {
    let mut result = Vec::new();
    let mut add = |parent: &Table, prefix: &[String]| -> Result<(), Violation> {
        for section in DEPENDENCIES {
            if let Some(entries) = table(parent, section, path)? {
                let keys = [prefix, &[section.to_string()]].concat();
                result.extend(entries.iter().map(|(alias, value)| (keys.clone(), alias.clone(), value.clone())));
            }
        }
        Ok(())
    };
    add(manifest, &[])?;
    if let Some(targets) = table(manifest, "target", path)? {
        for (target, value) in targets {
            let target_table = value.as_table().ok_or_else(|| invalid(path, format!("target.{target} must be a table")))?;
            add(target_table, &["target".to_owned(), target.clone()])?;
        }
    }
    Ok(result)
}

fn dependency_at<'a>(manifest: &'a mut Table, path: &[String], alias: &str) -> Option<&'a mut Table> {
    let mut table = manifest;
    for segment in path {
        table = table.get_mut(segment)?.as_table_mut()?;
    }
    table.get_mut(alias)?.as_table_mut()
}

fn dependency_path(owner: &str, spec: &Table, tree: &Tree) -> Result<Option<String>, Violation> {
    let Some(path) = optional_text(spec, "path", owner)? else { return Ok(None); };
    let base = parent(owner);
    let mut prefix = String::new();
    for part in path.split('/') {
        prefix = join(&prefix, part);
        if let Some(resolved) = relative(base, &prefix)
            && tree.get(resolved.as_bytes()).is_some_and(|entry| entry.mode == 0o120000)
        {
            return Err(invalid(owner, format!("dependency path {path:?} traverses tracked link {resolved:?}")));
        }
    }
    Ok(relative(base, path).map(|path| join(&path, ROOT)))
}

fn relative(base: &str, path: &str) -> Option<String> {
    if path.starts_with('/') || path.contains(['\\', ':', '\0']) { return None; }
    let mut components: Vec<_> = base.split('/').filter(|part| !part.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => (),
            ".." => { components.pop()?; }
            part => components.push(part),
        }
    }
    Some(components.join("/"))
}

fn join(base: &str, leaf: &str) -> String {
    if base.is_empty() { leaf.to_owned() } else { format!("{base}/{leaf}") }
}

fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(parent, _)| parent)
}

fn parse(repo: &gix::Repository, tree: &Tree, path: &str) -> Result<Table, Violation> {
    git::text(repo, tree, path)?.parse().map_err(|err: toml::de::Error| invalid(path, err.to_string()))
}

fn table<'a>(document: &'a Table, key: &str, path: &str) -> Result<Option<&'a Table>, Violation> {
    document.get(key).map(|value| value.as_table().ok_or_else(|| invalid(path, format!("{key} must be a table")))).transpose()
}

fn optional_text<'a>(document: &'a Table, key: &str, path: &str) -> Result<Option<&'a str>, Violation> {
    document.get(key).map(|value| value.as_str().filter(|s| !s.is_empty())
        .ok_or_else(|| invalid(path, format!("{key} must be a nonempty string")))).transpose()
}

fn required<'a>(document: &'a Table, key: &str, path: &str) -> Result<&'a str, Violation> {
    optional_text(document, key, path)?.ok_or_else(|| invalid(path, format!("missing {key}")))
}

fn flag(document: &Table, key: &str, path: &str) -> Result<Option<bool>, Violation> {
    document.get(key).map(|value| value.as_bool().ok_or_else(|| invalid(path, format!("{key} must be a boolean")))).transpose()
}

fn version(value: Option<&Value>, inherited: Option<&Value>, path: &str) -> Result<Version, Violation> {
    let value = match value {
        Some(Value::Table(fields)) if fields.len() == 1 && fields.get("workspace").and_then(Value::as_bool) == Some(true) => inherited,
        other => other,
    };
    value.and_then(Value::as_str).and_then(|value| value.parse().ok()).ok_or_else(|| {
        Violation::new(path, "invalid-version", "package.version must be a valid SemVer")
    })
}

fn check_requirement(requirement: &str, bump: &Package, path: &str, alias: &str) -> Result<(), Violation> {
    let requirement = VersionReq::parse(requirement).map_err(|err| requirement_error(path, alias, err.to_string()))?;
    if !requirement.matches(&bump.to) {
        return Err(requirement_error(path, alias, format!("{requirement} excludes {} {}", bump.name, bump.to)));
    }
    Ok(())
}

fn requirement_error(path: &str, alias: &str, detail: impl std::fmt::Display) -> Violation {
    Violation::new(path, "dependency-requirement", format!("{alias}: {detail}"))
}

fn invalid(path: &str, detail: impl Into<String>) -> Violation {
    Violation::new(path, "manifest-change", detail)
}
