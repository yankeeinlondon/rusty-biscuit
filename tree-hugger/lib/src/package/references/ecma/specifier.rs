//! Module-specifier mechanics: lexical paths, file probing, `paths`
//! pattern matching and package `exports` matching. Nothing here reads the
//! file system; `exists` answers from the captured inventory.

use std::path::{Component, Path, PathBuf};

use crate::package::manifest::{ExportCondition, ExportTarget};

/// `path` with `.` and `..` components folded away, lexically.
pub(crate) fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// `dir` joined with a `/`-separated specifier, normalized.
pub(crate) fn join(dir: &Path, relative: &str) -> PathBuf {
    let mut out = dir.to_path_buf();
    for segment in relative.split('/') {
        out.push(segment);
    }
    normalize(&out)
}

/// What probing one candidate path found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Probe {
    Found(PathBuf),
    NotFound,
    /// Several files are eligible in the first tier that has any.
    Ambiguous,
}

const JS: &[&str] = &[".js", ".jsx", ".mjs", ".cjs"];
const TS: &[&str] = &[".js", ".jsx", ".mjs", ".cjs", ".ts", ".tsx", ".mts", ".cts", ".d.ts"];

/// The compatible TypeScript sources of a missing explicit JavaScript file.
fn substitutions(extension: &str) -> &'static [&'static str] {
    match extension {
        ".js" => &[".ts", ".tsx", ".d.ts"],
        ".jsx" => &[".tsx"],
        ".mjs" => &[".mts"],
        ".cjs" => &[".cts"],
        _ => &[],
    }
}

fn written_extension(path: &Path) -> Option<&'static str> {
    let name = path.file_name()?.to_str()?;
    TS.iter().copied().filter(|extension| name.ends_with(extension)).max_by_key(|extension| extension.len())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut text = path.as_os_str().to_os_string();
    text.push(suffix);
    PathBuf::from(text)
}

fn one_of(candidates: Vec<PathBuf>, exists: &impl Fn(&Path) -> bool) -> Option<Probe> {
    let found: Vec<PathBuf> = candidates.into_iter().filter(|candidate| exists(candidate)).collect();
    match found.len() {
        0 => None,
        1 => found.into_iter().next().map(Probe::Found),
        _ => Some(Probe::Ambiguous),
    }
}

/// Probes `base` for an importer: the exact compatible file, then (for a
/// TypeScript importer) the TypeScript substitutes of a missing JavaScript
/// file, then extensionless source suffixes, then directory `index` files.
/// A written source extension is never probed further, and with
/// `exact_only` (package `exports` targets) nor is an extensionless path.
pub(crate) fn probe(base: &Path, typescript: bool, exact_only: bool, exists: impl Fn(&Path) -> bool) -> Probe {
    let extensions = if typescript { TS } else { JS };
    if let Some(extension) = written_extension(base) {
        if !extensions.contains(&extension) {
            return Probe::NotFound;
        }
        if exists(base) {
            return Probe::Found(base.to_path_buf());
        }
        if typescript && let Some(stem) = base.to_str().and_then(|text| text.strip_suffix(extension)) {
            let candidates = substitutions(extension).iter().map(|substitute| PathBuf::from(format!("{stem}{substitute}"))).collect();
            if let Some(found) = one_of(candidates, &exists) {
                return found;
            }
        }
        return Probe::NotFound;
    }
    if exact_only {
        return Probe::NotFound;
    }
    let suffixed = extensions.iter().map(|extension| with_suffix(base, extension)).collect();
    if let Some(found) = one_of(suffixed, &exists) {
        return found;
    }
    let index = extensions.iter().map(|extension| base.join(format!("index{extension}"))).collect();
    one_of(index, &exists).unwrap_or(Probe::NotFound)
}

/// The targets of the `paths` entry matching `specifier`, `*` substituted:
/// an exact key first, else the single-`*` pattern with the longest literal
/// prefix (the first written on a tie).
pub(crate) fn match_paths(paths: &[(String, Vec<String>)], specifier: &str) -> Option<Vec<String>> {
    if let Some((_, targets)) = paths.iter().find(|(key, _)| !key.contains('*') && key == specifier) {
        return Some(targets.clone());
    }
    let mut best: Option<(usize, &str, &[String])> = None;
    for (key, targets) in paths {
        let Some((prefix, suffix)) = key.split_once('*') else { continue };
        if specifier.len() >= prefix.len() + suffix.len() && specifier.starts_with(prefix) && specifier.ends_with(suffix) {
            let captured = &specifier[prefix.len()..specifier.len() - suffix.len()];
            if best.is_none_or(|(length, _, _)| prefix.len() > length) {
                best = Some((prefix.len(), captured, targets));
            }
        }
    }
    best.map(|(_, captured, targets)| targets.iter().map(|target| target.replacen('*', captured, 1)).collect())
}

/// What a package `exports` map gives one subpath.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ExportMatch {
    /// A package-relative target, `*` substituted.
    Target(String),
    /// `null`, or no condition the use proves: nothing is reachable.
    Blocked,
    /// No subpath key matches.
    Unlisted,
}

/// Matches `subpath` (`.` or `./x`) against `exports`: an exact key before
/// single-`*` patterns (longest literal prefix first), then the first
/// condition in written order that `active` holds.
pub(crate) fn match_exports(exports: &[(String, ExportTarget)], subpath: &str, active: &[ExportCondition]) -> ExportMatch {
    if let Some((_, target)) = exports.iter().find(|(key, _)| !key.contains('*') && key == subpath) {
        return select(target, None, active);
    }
    let mut best: Option<(usize, &str, &ExportTarget)> = None;
    for (key, target) in exports {
        let Some((prefix, suffix)) = key.split_once('*') else { continue };
        if suffix.contains('*') {
            continue;
        }
        if subpath.len() >= prefix.len() + suffix.len() && subpath.starts_with(prefix) && subpath.ends_with(suffix) {
            let captured = &subpath[prefix.len()..subpath.len() - suffix.len()];
            if best.is_none_or(|(length, _, _)| prefix.len() > length) {
                best = Some((prefix.len(), captured, target));
            }
        }
    }
    match best {
        Some((_, captured, target)) => select(target, Some(captured), active),
        None => ExportMatch::Unlisted,
    }
}

fn select(target: &ExportTarget, captured: Option<&str>, active: &[ExportCondition]) -> ExportMatch {
    match target {
        ExportTarget::Path(path) => ExportMatch::Target(match captured {
            Some(captured) => path.replace('*', captured),
            None => path.clone(),
        }),
        ExportTarget::Excluded => ExportMatch::Blocked,
        ExportTarget::Conditions(conditions) => conditions
            .iter()
            .find(|(condition, _)| active.contains(condition))
            .map_or(ExportMatch::Blocked, |(_, target)| select(target, captured, active)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn paths(entries: &[(&str, &[&str])]) -> Vec<(String, Vec<String>)> {
        entries.iter().map(|(key, targets)| (key.to_string(), targets.iter().map(|t| t.to_string()).collect())).collect()
    }

    #[test]
    fn resolution_ecma_paths_prefer_exact_then_the_longest_prefix() {
        let table = paths(&[("@a/*", &["a/*"]), ("@a/deep/*", &["deep/*", "fallback/*"]), ("@a/x", &["exact"])]);
        assert_eq!(match_paths(&table, "@a/x"), Some(vec!["exact".to_string()]));
        assert_eq!(match_paths(&table, "@a/deep/y"), Some(vec!["deep/y".to_string(), "fallback/y".to_string()]));
        assert_eq!(match_paths(&table, "@a/y"), Some(vec!["a/y".to_string()]));
        assert_eq!(match_paths(&table, "other"), None);
    }

    #[test]
    fn resolution_ecma_exports_select_the_first_proven_condition() {
        let exports = vec![
            (
                ".".to_string(),
                ExportTarget::Conditions(vec![
                    (ExportCondition::Types, ExportTarget::Path("./a.d.ts".into())),
                    (ExportCondition::Require, ExportTarget::Path("./a.cjs".into())),
                    (ExportCondition::Default, ExportTarget::Path("./a.js".into())),
                ]),
            ),
            ("./feature/*".to_string(), ExportTarget::Path("./src/*.js".into())),
            ("./feature/private/*".to_string(), ExportTarget::Excluded),
        ];
        let import = [ExportCondition::Import, ExportCondition::Default];
        let typed = [ExportCondition::Import, ExportCondition::Default, ExportCondition::Types];
        let require = [ExportCondition::Require, ExportCondition::Default];
        assert_eq!(match_exports(&exports, ".", &import), ExportMatch::Target("./a.js".into()));
        assert_eq!(match_exports(&exports, ".", &typed), ExportMatch::Target("./a.d.ts".into()));
        assert_eq!(match_exports(&exports, ".", &require), ExportMatch::Target("./a.cjs".into()));
        assert_eq!(match_exports(&exports, "./feature/x", &import), ExportMatch::Target("./src/x.js".into()));
        assert_eq!(match_exports(&exports, "./feature/private/x", &import), ExportMatch::Blocked);
        assert_eq!(match_exports(&exports, "./other", &import), ExportMatch::Unlisted);
    }

    #[test]
    fn resolution_ecma_probe_tiers() {
        let files = [Path::new("/p/a.ts"), Path::new("/p/a.d.ts"), Path::new("/p/b.js"), Path::new("/p/c/index.tsx")];
        let exists = |path: &Path| files.contains(&path);
        assert_eq!(probe(Path::new("/p/a"), true, false, exists), Probe::Ambiguous);
        assert_eq!(probe(Path::new("/p/a.js"), true, false, exists), Probe::Ambiguous);
        assert_eq!(probe(Path::new("/p/a"), false, false, exists), Probe::NotFound);
        assert_eq!(probe(Path::new("/p/b"), false, false, exists), Probe::Found(PathBuf::from("/p/b.js")));
        assert_eq!(probe(Path::new("/p/b"), true, true, exists), Probe::NotFound);
        assert_eq!(probe(Path::new("/p/c"), true, false, exists), Probe::Found(PathBuf::from("/p/c/index.tsx")));
        assert_eq!(probe(Path::new("/p/c"), false, false, exists), Probe::NotFound);
        assert_eq!(normalize(Path::new("/p/x/../../..")), PathBuf::from("/.."));
    }
}
