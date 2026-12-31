//! Which workspace code reads a given repository file, derived from source.
//!
//! Ported from the retired Python test-input scanner, function for function: `normalize`,
//! `transcluded`, `transcluding_documents`, `_l1_features`,
//! `targets_from_metadata`, `Target`, `Reference`, `_module_dir`, `_is_l1`,
//! `_unit`, `_depth`, `_rooted_base`, `_bindings`, `_Matcher`, `_scan_file`,
//! `_module_lines`, `_literal_tails`, `_names_a_root`, `_declarations`,
//! `scan`, and `_has_l1_test`. The reference's memoization (`lru_cache` on a
//! file's text) is a cache only and is not ported.
//!
//! The scanner must decide exactly what the Python decides on the same texts,
//! including the minimized texts the reference corpus stores, so it reads the
//! same files and nothing else. Three reference patterns use features the
//! `regex` crate lacks and are matched by hand: the tokenizer (`_TOKEN`, a
//! backreference for raw-string hashes), `_CFG_TEST` (a negative lookahead),
//! and `_ANY_ROOT` (a one-character lookahead). Every other pattern is the
//! reference's text with `$` written `\z` (each is preceded by `\s*`, which
//! absorbs the trailing newline Python's `$` would allow) and `\s` widened to
//! Python's whitespace set (`py_regex`).
//!
//! It departs from the reference where a macro writes tests: a function in a
//! `macro_rules!` body names no test, and a binary without a visible L1 test
//! is asked what its macros may write ([`super::written`]).
//!
//! Offsets are byte offsets, but the reference's 2,000-character header
//! windows count code points (`window_start`).
//!
//! See `docs/cicd/test-inputs.md` for what the two reference forms mean.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

use evidence_client::plan_contract::selectors::Selector;
use regex::{Captures, Regex};

use super::InputReader;
use super::written::{BinarySources, Holds};
use crate::doc::{Json, Object, ObjectExt};
use crate::error::{PlanError, Result};
use crate::policy::truthy;

/// Test-name markers the L1 tier excludes (`just _tier_filter L1`).
pub const NON_L1_MARKERS: &[&str] = &["level2_", "level3_", "browser_", "real_", "slow_"];

/// Helper names that return the repository root wherever this workspace
/// defines them (`REPOSITORY_ROOTS`).
pub const REPOSITORY_ROOTS: &[&str] = &["repo_root", "repository_root", "workspace_root"];

/// How much header text before a `{` or `;` the attribute and item patterns
/// read, in characters (`_HEADER_TAIL`).
const HEADER_TAIL: usize = 2000;

/// A substring every root `names_a_root` accepts contains (`_ROOT_SPELLINGS`).
const ROOT_SPELLINGS: &[&str] = &[
    "manifest_dir!",
    "CARGO_MANIFEST_DIR",
    "repo_root",
    "repository_root",
    "workspace_root",
];

/// Compiles a reference pattern with Python's `\s`: Rust's `\s` is Unicode
/// `White_Space`, which lacks the separators U+001C..U+001F that `str.isspace`
/// (and so Python's `re`) counts as whitespace.
fn py_regex(pattern: &str) -> Regex {
    let mut out = String::with_capacity(pattern.len() + 32);
    let mut chars = pattern.chars();
    let mut in_class = false;
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                let Some(next) = chars.next() else {
                    out.push('\\');
                    break;
                };
                if next == 's' {
                    out.push_str(if in_class { r"\s\x1C-\x1F" } else { r"[\s\x1C-\x1F]" });
                } else {
                    out.push('\\');
                    out.push(next);
                }
            }
            '[' if !in_class => {
                in_class = true;
                out.push(c);
            }
            ']' if in_class => {
                in_class = false;
                out.push(c);
            }
            _ => out.push(c),
        }
    }
    Regex::new(&out).unwrap_or_else(|error| panic!("reference pattern {pattern:?}: {error}"))
}

macro_rules! pattern {
    ($name:ident, $text:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| py_regex(&$text));
    };
}

const HEAD: &str = concat!(
    r#"(?P<manifest>(?:\w+::)*manifest_dir!\s*\(\s*\)"#,
    r#"|(?:std::path::)?(?:Path::new|PathBuf::from)\s*\(\s*env!\s*\(\s*"CARGO_MANIFEST_DIR"\s*\)\s*\)"#,
    r#"|env!\s*\(\s*"CARGO_MANIFEST_DIR"\s*\))"#,
    r#"|(?P<dot>\.\s*)?(?:\w+::)*(?P<name>[A-Za-z_]\w*)(?P<call>\s*\(\s*\))?"#,
);
const STEPS: &str = concat!(
    r#"(?P<steps>(?:\s*\.\s*(?:"#,
    r#"parent\s*\(\s*\)(?:\s*\.\s*(?:unwrap\s*\(\s*\)|expect\s*\(\s*"[^"]*"\s*\)))?"#,
    r#"|join\s*\(\s*"[^"]*"\s*\)"#,
    r#"|to_path_buf\s*\(\s*\)"#,
    r#"))*)"#,
);

pattern!(TEST_ATTRIBUTE, r"#\[\s*(?:[A-Za-z_][\w]*::)*(?:test|rstest|test_case|test_log::test)\b");
pattern!(CFG_OPEN, r"#\[\s*cfg\s*\(");
pattern!(CFG_NOT_TEST, r"^[^\]]*\bnot\s*\(\s*test\b");
pattern!(CFG_TEST_WORD, r"^[^\]]*\btest\b");
pattern!(FN, r"\bfn\s+(r#)?([A-Za-z_]\w*)");
// `_MOD_BLOCK` and `_MOD_DECL` are the same pattern in the reference.
pattern!(MOD_ITEM, r"\bmod\s+(r#)?([A-Za-z_]\w*)\s*\z");
pattern!(MACRO_RULES, r"\bmacro_rules\s*!\s*[A-Za-z_]\w*\s*\z");
pattern!(PATH_ATTRIBUTE, r#"#\[\s*path\s*=\s*"([^"]+)"\s*\]"#);
pattern!(INCLUDE, r"\binclude_(?:str|bytes)\s*!\s*\(\s*\z");
pattern!(INCLUDE_CONCAT, r"\binclude_(?:str|bytes)\s*!\s*\(\s*concat\s*!\s*\(\s*env\s*!\s*\(\s*\z");
pattern!(LITERAL, r#""([^"\\\n]{1,300})""#);
pattern!(
    MOD_LINE,
    r"(?m)^(?P<indent>[ \t]*)(?:pub(?:\s*\([^)]*\))?\s+)?mod\s+(?:r#)?(?P<name>[A-Za-z_]\w*)\s*;"
);
pattern!(PLAUSIBLE, r"^(?:[A-Za-z0-9_.@+\-][A-Za-z0-9_./@+\-]*)\z");
pattern!(STEP, r#"(?P<parent>parent)\s*\(|join\s*\(\s*"(?P<join>[^"]*)""#);
// `_ANY_ROOT` without its `(?=[.;)])`, which `names_a_root` checks by hand.
pattern!(ANY_ROOT_HEAD, format!(r"^(?:{HEAD})\s*"));
pattern!(JOINED, format!(r"(?:{HEAD}){STEPS}\s*\.\s*join\s*\(\s*\z"));
pattern!(
    LET_BINDING,
    format!(r"\blet\s+(?:mut\s+)?(?P<bound>[A-Za-z_]\w*)\s*(?::[^=;]+)?=\s*(?:{HEAD}){STEPS}\s*;")
);
pattern!(
    FN_BINDING,
    format!(
        r"\bfn\s+(?P<bound>[A-Za-z_]\w*)\s*\(\s*\)\s*->\s*(?:std::path::)?PathBuf\s*\{{\s*(?:{HEAD}){STEPS}\s*\}}"
    )
);
pattern!(PATH_CONSTRUCTOR, r"(?:Path::new|PathBuf::from)\s*\(\s*\z");
pattern!(
    TRANSCLUSION,
    r#"(?m)^[ \t]*::file[ \t]+(?:"(?P<quoted>[^"\n]+)"|(?P<bare>[^\s"]+))"#
);

/// One Cargo target whose `mod` tree is walked (`Target`).
///
/// `built_for_l1` is false when the target's `required-features` are not all
/// enabled by the package's CI feature contract, so the L1 cell never
/// compiles it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Target {
    pub package: String,
    /// `lib`, `bin`, or `test`.
    pub kind: String,
    pub name: String,
    /// The crate root, repository-relative.
    pub root: String,
    pub manifest_dir: String,
    pub built_for_l1: bool,
}

impl Target {
    /// nextest's identity for the target's test binary: `<package>` for a
    /// library, `<package>::bin/<name>` for a binary, `<package>::<name>`
    /// for an integration test.
    pub fn binary_id(&self) -> String {
        match self.kind.as_str() {
            "lib" => self.package.clone(),
            "bin" => format!("{}::bin/{}", self.package, self.name),
            _ => format!("{}::{}", self.package, self.name),
        }
    }
}

/// One place in compiled code that names a repository path (`Reference`).
///
/// `path` is the resolved repository path the literal names: the changed
/// path itself, or a directory containing it. `unit` selects the L1 tests
/// that may read it (one test, or a whole binary for a helper); `None` when no L1 cell can run a reader: the
/// reference is `product` (an embed outside test code), its test is not L1,
/// its target needs features CI does not enable, or it is a helper in a
/// binary with no L1 test. `whole_tier` says that only a macro may write the
/// unit's L1 tests: a filter naming the binary could match nothing, which
/// fails its cell, so the package's whole L1 tier runs instead. `line` is
/// 1-based.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Reference {
    pub path: String,
    pub package: String,
    pub source: String,
    pub line: usize,
    pub embedded: bool,
    pub product: bool,
    pub unit: Option<Selector>,
    pub whole_tier: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ScopeKind {
    Block,
    Mod,
    Fn,
    TestFn,
    /// The body of a `macro_rules!`, whose functions run under names only
    /// its callers know.
    Macro,
}

#[derive(Debug, Clone)]
struct Scope {
    kind: ScopeKind,
    name: String,
    test: bool,
}

/// A `mod name;` declaration: its name, the module path it sits in, whether
/// it is test context, and its `#[path]`.
#[derive(Debug, Clone)]
struct Child {
    name: String,
    module: Vec<String>,
    test: bool,
    path_attribute: Option<String>,
}

#[derive(Debug, Clone)]
struct FileUnit {
    path: String,
    module: Vec<String>,
    test: bool,
    /// Where this file's own child modules live: the file's directory for a
    /// crate root or a `mod.rs`, otherwise `<dir>/<stem>`.
    module_dir: String,
    children: Vec<Child>,
}

/// `normalize`: a repository-relative path with `.` and `..` folded and
/// backslashes read as separators, or `None` when it escapes the root or is
/// empty.
pub fn normalize(path: &str) -> Option<String> {
    let replaced = path.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for component in replaced.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(component),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// `posixpath.join(a, b)`.
pub(crate) fn posix_join(base: &str, part: &str) -> String {
    if part.starts_with('/') {
        part.to_owned()
    } else if base.is_empty() || base.ends_with('/') {
        format!("{base}{part}")
    } else {
        format!("{base}/{part}")
    }
}

/// `posixpath.split(path)`.
pub(crate) fn posix_split(path: &str) -> (&str, &str) {
    let index = path.rfind('/').map_or(0, |index| index + 1);
    let (head, tail) = path.split_at(index);
    let trimmed = head.trim_end_matches('/');
    (if trimmed.is_empty() { head } else { trimmed }, tail)
}

/// `posixpath.dirname(path)`.
pub(crate) fn posix_dirname(path: &str) -> &str {
    posix_split(path).0
}

/// Python's `str.isspace` for one character.
pub(crate) fn py_space(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

/// `str.strip()`.
pub(crate) fn py_strip(text: &str) -> &str {
    text.trim_matches(py_space)
}

/// `str.rstrip()`.
fn py_rstrip(text: &str) -> &str {
    text.trim_end_matches(py_space)
}

/// The last component of `literal` once trailing slashes are dropped
/// (`literal.rstrip("/").rsplit("/", 1)[-1]`).
fn last_component(literal: &str) -> &str {
    let trimmed = literal.trim_end_matches('/');
    trimmed.rsplit('/').next().unwrap_or(trimmed)
}

/// `transcluded`: the repository paths a Markdown document pulls in with
/// `::file`. A target is relative to the document's directory, or to the
/// repository root when spelled `@…`; one holding an expression (`{{…}}`)
/// names nothing until a run supplies values and is skipped.
pub fn transcluded(document: &str, text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for captures in TRANSCLUSION.captures_iter(text) {
        let target = captures
            .name("quoted")
            .or_else(|| captures.name("bare"))
            .map_or("", |group| group.as_str());
        if target.contains("{{") {
            continue;
        }
        let path = match target.strip_prefix('@') {
            Some(anchored) => normalize(anchored),
            None => normalize(&posix_join(posix_dirname(document), target)),
        };
        if let Some(path) = path {
            found.insert(path);
        }
    }
    found
}

/// `transcluding_documents`: each document that transcludes one of `paths`,
/// directly or through other documents, mapped to the paths it reaches.
///
/// Every document is read once, in the order given; one that is absent or
/// holds no `::file` contributes nothing.
///
/// # Errors
///
/// A reader failure.
pub fn transcluding_documents(
    paths: &[String],
    documents: &[String],
    reader: &dyn InputReader,
) -> Result<BTreeMap<String, BTreeSet<String>>> {
    let mut includers: HashMap<String, BTreeSet<String>> = HashMap::new();
    for document in documents {
        let Some(text) = reader.read(document)? else {
            continue;
        };
        if !text.contains("::file") {
            continue;
        }
        for target in transcluded(document, &text) {
            includers.entry(target).or_default().insert(document.clone());
        }
    }
    let mut reached: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let unique: BTreeSet<&String> = paths.iter().collect();
    for path in unique {
        let mut pending = vec![path.clone()];
        let mut seen: HashSet<String> = HashSet::from([path.clone()]);
        while let Some(current) = pending.pop() {
            for document in includers.get(&current).into_iter().flatten() {
                if seen.insert(document.clone()) {
                    pending.push(document.clone());
                    reached.entry(document.clone()).or_default().insert(path.clone());
                }
            }
        }
    }
    Ok(reached)
}

/// Python's `x or {}` for a metadata table: a falsy value reads as empty.
fn table_or_empty<'a>(value: Option<&'a Json>, what: &str) -> Result<Option<&'a Object>> {
    match value {
        None => Ok(None),
        Some(value) if !truthy(value) => Ok(None),
        Some(Json::Object(object)) => Ok(Some(object)),
        Some(_) => Err(PlanError::runtime(format!("{what} must be a table"))),
    }
}

/// A metadata member that must be a list of strings, absent reading as empty.
fn string_list(value: Option<&Json>, what: &str) -> Result<Vec<String>> {
    match value {
        None => Ok(Vec::new()),
        Some(Json::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| PlanError::runtime(format!("{what} must hold only strings")))
            })
            .collect(),
        Some(_) => Err(PlanError::runtime(format!("{what} must be a list of strings"))),
    }
}

/// `_l1_features`: the features a package's L1 cell compiles with (the
/// requested `[package.metadata.ci.tests]` `features` plus `default`, closed
/// over the package's feature table), or `None` for all of them
/// (`all-features`). Mirrors the retired Python planner's `feature_args`.
///
/// # Errors
///
/// A metadata table or feature list of the wrong shape.
pub fn l1_features(package: &Object) -> Result<Option<BTreeSet<String>>> {
    let metadata = table_or_empty(package.get("metadata"), "package.metadata")?;
    let ci = match metadata {
        Some(metadata) => table_or_empty(metadata.get("ci"), "package.metadata.ci")?,
        None => None,
    };
    let tests = match ci {
        Some(ci) => table_or_empty(ci.get("tests"), "package.metadata.ci.tests")?,
        None => None,
    };
    if tests.and_then(|tests| tests.get("all-features")).is_some_and(truthy) {
        return Ok(None);
    }
    let table = table_or_empty(package.get("features"), "package.features")?;
    let mut enabled = BTreeSet::new();
    let mut pending = vec!["default".to_owned()];
    pending.extend(string_list(
        tests.and_then(|tests| tests.get("features")),
        "package.metadata.ci.tests.features",
    )?);
    while let Some(feature) = pending.pop() {
        if enabled.contains(&feature) || feature.starts_with("dep:") {
            continue;
        }
        // `dep/feature` enables the optional dependency's implicit feature
        // `dep`; `dep?/feature` does not.
        let name = feature.split('/').next().unwrap_or(&feature).to_owned();
        if feature.contains('/') && name.ends_with('?') {
            continue;
        }
        if enabled.contains(&name) {
            continue;
        }
        let implied = string_list(
            table.and_then(|table| table.get(&name)),
            &format!("package.features.{name}"),
        )?;
        enabled.insert(name);
        pending.extend(implied);
    }
    Ok(Some(enabled))
}

/// `targets_from_metadata`: the lib, bin, and test targets of workspace
/// packages, in metadata order, whose crate roots lie under `root` (an
/// absolute path, `/`-separated).
///
/// Benches and examples are left out on purpose: no L1 cell runs them. A
/// target whose `required-features` the L1 cell does not enable is kept with
/// `built_for_l1` false, since its embeds are still product source.
///
/// # Errors
///
/// A package without `name` or `manifest_path`, a target without `name`, or
/// a malformed feature contract.
pub fn targets_from_metadata<'a>(
    packages: impl IntoIterator<Item = &'a Object>,
    root: &str,
) -> Result<Vec<Target>> {
    let prefix = format!("{}/", root.replace('\\', "/").trim_end_matches('/'));
    let mut targets = Vec::new();
    for package in packages {
        let manifest = package.require_str("manifest_path")?.replace('\\', "/");
        let directory = posix_dirname(&manifest);
        let manifest_dir = directory.strip_prefix(&prefix).unwrap_or(directory).to_owned();
        let name = package.require_str("name")?;
        let features = l1_features(package)?;
        for target in package.array_of("targets").unwrap_or(&[]) {
            let Some(target) = target.as_object() else {
                return Err(PlanError::runtime(format!("{name}: a target must be an object")));
            };
            let kinds = string_list(target.get("kind"), "target.kind")?;
            let has = |wanted: &[&str]| kinds.iter().any(|kind| wanted.contains(&kind.as_str()));
            let kind = if has(&["lib", "rlib", "proc-macro", "dylib", "cdylib", "staticlib"]) {
                "lib"
            } else if has(&["bin"]) {
                "bin"
            } else if has(&["test"]) {
                "test"
            } else {
                continue;
            };
            let source = target.str_of("src_path").unwrap_or("").replace('\\', "/");
            let Some(relative) = source.strip_prefix(&prefix) else {
                continue;
            };
            let required = match target.get("required-features") {
                Some(value) if truthy(value) => string_list(Some(value), "target.required-features")?,
                _ => Vec::new(),
            };
            targets.push(Target {
                package: name.to_owned(),
                kind: kind.to_owned(),
                name: target.require_str("name")?.to_owned(),
                root: relative.to_owned(),
                manifest_dir: manifest_dir.clone(),
                built_for_l1: features
                    .as_ref()
                    .is_none_or(|features| required.iter().all(|feature| features.contains(feature))),
            });
        }
    }
    Ok(targets)
}

/// `_module_dir`.
fn module_dir(path: &str, is_root: bool) -> String {
    let (directory, name) = posix_split(path);
    if is_root || name == "mod.rs" {
        directory.to_owned()
    } else {
        posix_join(directory, name.strip_suffix(".rs").unwrap_or(name))
    }
}

/// `_is_l1`: whether no `::` segment of a test path carries a marker the L1
/// tier excludes (`slow_` is kept where `include_slow`).
fn is_l1(name: &str, include_slow: bool) -> bool {
    let markers: Vec<&str> = NON_L1_MARKERS
        .iter()
        .copied()
        .filter(|marker| !(include_slow && *marker == "slow_"))
        .collect();
    !name
        .split("::")
        .any(|segment| markers.iter().any(|marker| segment.starts_with(marker)))
}

/// `_unit`: the L1 tests behind a reference at `module`, inside
/// `test_fn` when it is in one. Outside a test function the unit is the
/// whole binary, since a helper's callers may live in any of its modules.
fn unit(target: &Target, module: &[String], test_fn: Option<&str>, include_slow: bool) -> Option<Selector> {
    if !target.built_for_l1 {
        return None;
    }
    let Some(test_fn) = test_fn else {
        return Some(Selector::binary(target.binary_id()));
    };
    let mut parts: Vec<&str> = module.iter().map(String::as_str).collect();
    parts.push(test_fn);
    let name = parts.join("::");
    if !is_l1(&name, include_slow) {
        return None;
    }
    Some(Selector::exact(target.binary_id(), name))
}

/// `_depth`: the literal's components other than empty, `.`, and `..`.
fn depth(literal: &str) -> usize {
    literal
        .split('/')
        .filter(|part| !matches!(*part, "" | "." | ".."))
        .count()
}

/// `_rooted_base`: the repository path a rooted expression evaluates to, `""`
/// being the root; `None` when the head is not a root the scanner knows (a
/// method call, an unbound name) or the steps climb out of the tree.
fn rooted_base(captures: &Captures<'_>, manifest_dir: &str, bound: &HashMap<String, String>) -> Option<String> {
    let group = |name: &str| captures.name(name).map(|group| group.as_str());
    let mut base = if group("manifest").is_some() {
        manifest_dir.to_owned()
    } else if group("dot").is_some() {
        return None;
    } else {
        let name = group("name").unwrap_or("");
        let call = group("call").is_some();
        if call && REPOSITORY_ROOTS.contains(&name) {
            String::new()
        } else {
            let key = format!("{name}{}", if call { "()" } else { "" });
            bound.get(&key)?.clone()
        }
    };
    for step in STEP.captures_iter(group("steps").unwrap_or("")) {
        if step.name("parent").is_some() {
            if base.is_empty() {
                return None;
            }
            base = posix_dirname(&base).to_owned();
        } else {
            let joined = step.name("join").map_or("", |join| join.as_str());
            base = normalize(&posix_join(&base, joined))?;
        }
    }
    Some(base)
}

/// `_bindings`: names this file binds to a rooted expression, in declaration
/// order. A `let` binds `name` and a zero-argument `fn … -> PathBuf` binds
/// `name()`. Scoping is ignored: a name bound anywhere counts everywhere.
fn bindings(text: &str, manifest_dir: &str) -> HashMap<String, String> {
    let mut found: Vec<(usize, &str, Captures<'_>)> = LET_BINDING
        .captures_iter(text)
        .map(|captures| (captures.get(0).map_or(0, |whole| whole.start()), "", captures))
        .collect();
    found.extend(
        FN_BINDING
            .captures_iter(text)
            .map(|captures| (captures.get(0).map_or(0, |whole| whole.start()), "()", captures)),
    );
    found.sort_by_key(|entry| entry.0);
    let mut bound = HashMap::new();
    for (_, suffix, captures) in &found {
        if let Some(base) = rooted_base(captures, manifest_dir, &bound) {
            let name = captures.name("bound").map_or("", |group| group.as_str());
            bound.insert(format!("{name}{suffix}"), base);
        }
    }
    bound
}

/// `_names_a_root`: whether `text` spells a root expression.
///
/// Walks `_ANY_ROOT`'s `finditer` exactly, because which positions are tried
/// depends on where the previous match ended: `foo.repo_root()` matches
/// `foo` and then the method call `.repo_root()`, which is not a root.
fn names_a_root(text: &str) -> bool {
    if !ROOT_SPELLINGS.iter().any(|spelling| text.contains(spelling)) {
        return false;
    }
    let mut position = 0;
    while let Some(c) = text[position..].chars().next() {
        // Every `_HEAD` alternative begins with `.` or a word character.
        let candidate = !c.is_ascii() || c == '.' || c == '_' || c.is_ascii_alphanumeric();
        let end = if candidate {
            ANY_ROOT_HEAD.find(&text[position..]).map(|found| position + found.end())
        } else {
            None
        };
        let Some(end) = end else {
            position += c.len_utf8();
            continue;
        };
        if matches!(text[end..].chars().next(), Some('.' | ';' | ')')) {
            let captures = ANY_ROOT_HEAD
                .captures(&text[position..])
                .expect("the pattern that found a match captures it");
            let qualifies = captures.name("manifest").is_some()
                || (captures.name("call").is_some()
                    && captures
                        .name("name")
                        .is_some_and(|name| REPOSITORY_ROOTS.contains(&name.as_str()))
                    && captures.name("dot").is_none());
            if qualifies {
                return true;
            }
            position = end;
            continue;
        }
        // A word-run start whose identifier chain failed the lookahead fails
        // it from every later position of the run too: the chain parsed from
        // inside the run ends where this one did. Only a run spelling a
        // manifest-root alternative can match differently from inside.
        let region = &text[position..end];
        if c != '.' && !["manifest_dir", "Path", "env"].iter().any(|spelling| region.contains(spelling)) {
            position += text[position..]
                .bytes()
                .take_while(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
                .count()
                .max(c.len_utf8());
            continue;
        }
        position += c.len_utf8();
    }
    false
}

/// `_CFG_TEST.search(header)`: a `#[cfg(…)]` whose bracket names `test`
/// and does not name `not(test`.
fn cfg_test(header: &str) -> bool {
    header.contains("cfg")
        && CFG_OPEN.find_iter(header).any(|open| {
        // The opening match ends in `(`, a non-word character, so `\b` at the
        // start of the slice agrees with `\b` in the whole header.
        let rest = &header[open.end()..];
        !CFG_NOT_TEST.is_match(rest) && CFG_TEST_WORD.is_match(rest)
    })
}

/// `_MOD_BLOCK.search(header)` (the same pattern as `_MOD_DECL`), skipping
/// the search for a header that cannot match.
fn mod_item(header: &str) -> Option<Captures<'_>> {
    header.contains("mod").then(|| MOD_ITEM.captures(header)).flatten()
}

/// `_module_lines`: every line-level `mod name;` declaration.
fn module_lines(text: &str) -> Vec<Captures<'_>> {
    MOD_LINE.captures_iter(text).collect()
}

/// Whether `_literal_tails(text)` meets `needles`: some literal's last path
/// component is one.
fn literal_tail_in(text: &str, needles: &HashSet<String>) -> bool {
    LITERAL.find_iter(text).any(|found| {
        let quoted = found.as_str();
        needles.contains(last_component(&quoted[1..quoted.len() - 1]))
    })
}

/// Membership tests for one candidate set (`_Matcher`).
struct Matcher {
    exact: BTreeSet<String>,
    directories: HashMap<String, BTreeSet<String>>,
    /// The last component any matching literal must end with: a candidate's
    /// file name, or a directory containing one.
    needles: HashSet<String>,
    /// Every path a literal resolves to matches, whatever the candidates.
    every: bool,
}

impl Matcher {
    fn every() -> Self {
        Self { every: true, ..Self::new(std::iter::empty()) }
    }

    fn new<'a>(candidates: impl IntoIterator<Item = &'a String>) -> Self {
        let exact: BTreeSet<String> = candidates.into_iter().filter_map(|entry| normalize(entry)).collect();
        let mut directories: HashMap<String, BTreeSet<String>> = HashMap::new();
        for path in &exact {
            let parts: Vec<&str> = path.split('/').collect();
            // A single top-level directory is too coarse to be a reference.
            for depth in 2..parts.len() {
                directories.entry(parts[..depth].join("/")).or_default().insert(path.clone());
            }
        }
        let mut needles: HashSet<String> = exact.iter().map(|path| last_component(path).to_owned()).collect();
        needles.extend(directories.keys().map(|directory| last_component(directory).to_owned()));
        Self {
            exact,
            directories,
            needles,
            every: false,
        }
    }

    fn may_match(&self, literal: &str) -> bool {
        self.every || self.needles.contains(last_component(literal))
    }

    /// The candidate paths `resolved` names, as a file or (for a
    /// root-anchored join only) as a containing directory that is not where
    /// the package itself lives.
    fn matches(&self, resolved: &str, manifest_dir: &str, directories: bool) -> Vec<String> {
        if self.every {
            return vec![resolved.to_owned()];
        }
        let mut hits = Vec::new();
        if self.exact.contains(resolved) {
            hits.push(resolved.to_owned());
        }
        let contained = if directories { self.directories.get(resolved) } else { None };
        if let Some(contained) = contained {
            let houses_package = manifest_dir == resolved || manifest_dir.starts_with(&format!("{resolved}/"));
            if !contained.is_empty() && !houses_package {
                hits.extend(contained.iter().cloned());
            }
        }
        hits
    }
}

/// The start of `text[max(boundary, offset - HEADER_TAIL):offset]` with
/// the subtraction counted in characters, as Python's slice counts them.
fn window_start(text: &str, boundary: usize, offset: usize) -> usize {
    // A window no longer than the tail in bytes is no longer in characters.
    if offset - boundary <= HEADER_TAIL {
        return boundary;
    }
    let start = text[..offset]
        .char_indices()
        .rev()
        .nth(HEADER_TAIL - 1)
        .map_or(0, |(index, _)| index);
    start.max(boundary)
}

/// The 1-based line of `offset` (`bisect_right` over line starts).
fn line_of(text: &str, offset: usize) -> usize {
    text.as_bytes()[..offset].iter().filter(|&&byte| byte == b'\n').count() + 1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TokenKind {
    Comment,
    Raw,
    Str,
    Char,
    Open,
    Close,
    Semi,
}

#[derive(Debug, Clone, Copy)]
struct Token {
    kind: TokenKind,
    start: usize,
    end: usize,
    /// The literal's body, for a string or raw string.
    body: (usize, usize),
    /// Whether the literal is a byte string (`b"…"`, `br"…"`).
    bytes: bool,
}

fn char_len(text: &str, offset: usize) -> Option<usize> {
    text.get(offset..)?.chars().next().map(char::len_utf8)
}

/// `b?r(\#*)"(.*?)"\1` at `start`.
fn raw_at(text: &str, start: usize) -> Option<Token> {
    let b = text.as_bytes();
    let (r, bytes) = match b.get(start) {
        Some(b'b') if b.get(start + 1) == Some(&b'r') => (start + 1, true),
        Some(b'r') => (start, false),
        _ => return None,
    };
    if !matches!(b.get(r + 1), Some(b'#' | b'"')) {
        return None;
    }
    let hashes = b[r + 1..].iter().take_while(|&&c| c == b'#').count();
    let quote = r + 1 + hashes;
    if b.get(quote) != Some(&b'"') {
        return None;
    }
    let body_start = quote + 1;
    let mut index = body_start;
    while index < b.len() {
        let close = index + b[index..].iter().position(|&c| c == b'"')?;
        let tail = &b[close + 1..];
        if tail.len() >= hashes && tail[..hashes].iter().all(|&c| c == b'#') {
            return Some(Token {
                kind: TokenKind::Raw,
                start,
                end: close + 1 + hashes,
                body: (body_start, close),
                bytes,
            });
        }
        index = close + 1;
    }
    None
}

/// `b?"((?:[^"\\]|\\.)*)"` at `start`.
fn string_at(text: &str, start: usize) -> Option<Token> {
    let b = text.as_bytes();
    let (quote, bytes) = match b.get(start) {
        Some(b'b') if b.get(start + 1) == Some(&b'"') => (start + 1, true),
        Some(b'"') => (start, false),
        _ => return None,
    };
    let mut index = quote + 1;
    loop {
        match b.get(index)? {
            b'"' => {
                return Some(Token {
                    kind: TokenKind::Str,
                    start,
                    end: index + 1,
                    body: (quote + 1, index),
                    bytes,
                });
            }
            b'\\' => index += 1 + char_len(text, index + 1)?,
            _ => index += 1,
        }
    }
}

/// `b?'(?:\\(?:u\{[0-9a-fA-F]{1,6}\}|x[0-9a-fA-F]{2}|.)|[^'\\\n])'` at `start`.
fn char_at(text: &str, start: usize) -> Option<Token> {
    let b = text.as_bytes();
    let quote = match b.get(start) {
        Some(b'b') if b.get(start + 1) == Some(&b'\'') => start + 1,
        Some(b'\'') => start,
        _ => return None,
    };
    let inner = quote + 1;
    let closes = |at: usize| (b.get(at) == Some(&b'\'')).then_some(at + 1);
    let end = if b.get(inner) == Some(&b'\\') {
        let escape = inner + 1;
        let unicode = (b.get(escape) == Some(&b'u') && b.get(escape + 1) == Some(&b'{'))
            .then(|| {
                let digits = b[escape + 2..]
                    .iter()
                    .take(6)
                    .take_while(|c| c.is_ascii_hexdigit())
                    .count();
                let brace = escape + 2 + digits;
                (digits >= 1 && b.get(brace) == Some(&b'}')).then(|| closes(brace + 1)).flatten()
            })
            .flatten();
        let hex = || {
            (b.get(escape) == Some(&b'x')
                && b.get(escape + 1).is_some_and(u8::is_ascii_hexdigit)
                && b.get(escape + 2).is_some_and(u8::is_ascii_hexdigit))
            .then(|| closes(escape + 3))
            .flatten()
        };
        let any = || char_len(text, escape).and_then(|length| closes(escape + length));
        unicode.or_else(hex).or_else(any)?
    } else {
        match b.get(inner)? {
            b'\'' | b'\\' | b'\n' => return None,
            _ => closes(inner + char_len(text, inner)?)?,
        }
    };
    Some(Token {
        kind: TokenKind::Char,
        start,
        end,
        body: (0, 0),
        bytes: false,
    })
}

/// The bytes a `_TOKEN` alternative can begin with; a `b` prefix (`b"`,
/// `b'`, `br"`) sits one byte before one of them.
const TOKEN_START: [bool; 256] = {
    let mut table = [false; 256];
    let mut index = 0;
    let starts = b"/r\"'{};";
    while index < starts.len() {
        table[starts[index] as usize] = true;
        index += 1;
    }
    table
};

/// The `_TOKEN` alternative matching at `start`, trying them in the
/// reference's order.
fn token_at(text: &str, start: usize) -> Option<Token> {
    let b = text.as_bytes();
    let simple = |kind, end| Token {
        kind,
        start,
        end,
        body: (0, 0),
        bytes: false,
    };
    match b[start] {
        b'/' => match b.get(start + 1) {
            Some(b'/') => {
                let end = text[start..].find('\n').map_or(b.len(), |index| start + index);
                Some(simple(TokenKind::Comment, end))
            }
            Some(b'*') => text[start + 2..]
                .find("*/")
                .map(|index| simple(TokenKind::Comment, start + 2 + index + 2)),
            _ => None,
        },
        b'b' => raw_at(text, start)
            .or_else(|| string_at(text, start))
            .or_else(|| char_at(text, start)),
        b'r' => raw_at(text, start),
        b'"' => string_at(text, start),
        b'\'' => char_at(text, start),
        b'{' => Some(simple(TokenKind::Open, start + 1)),
        b'}' => Some(simple(TokenKind::Close, start + 1)),
        b';' => Some(simple(TokenKind::Semi, start + 1)),
        _ => None,
    }
}

/// `_TOKEN.finditer` over one text.
///
/// Every token starts at a [`TOKEN_START`] byte or at the `b` just before
/// one, so trying those positions in order finds the same leftmost match as
/// trying every position.
struct Tokens<'a> {
    text: &'a str,
}

impl<'a> Tokens<'a> {
    fn new(text: &'a str) -> Self {
        Self { text }
    }

    /// The next match at or after `from`.
    fn next_from(&mut self, from: usize) -> Option<Token> {
        let b = self.text.as_bytes();
        let mut found = from;
        loop {
            while found < b.len() && !TOKEN_START[b[found] as usize] {
                found += 1;
            }
            if found >= b.len() {
                return None;
            }
            let prefixed = found > from && b[found - 1] == b'b' && matches!(b[found], b'"' | b'\'' | b'r');
            if prefixed && let Some(token) = token_at(self.text, found - 1) {
                return Some(token);
            }
            if let Some(token) = token_at(self.text, found) {
                return Some(token);
            }
            found += 1;
        }
    }
}

/// The test context at the current stack: whether it is test code, the
/// module path, and the outermost enclosing test function.
fn context(unit: &FileUnit, stack: &[Scope]) -> (bool, Vec<String>, Option<String>) {
    let mut in_test = unit.test;
    let mut module = unit.module.clone();
    let mut test_fn = None;
    for scope in stack {
        if scope.test {
            in_test = true;
        }
        if scope.kind == ScopeKind::Mod {
            module.push(scope.name.clone());
        } else if scope.kind == ScopeKind::TestFn && test_fn.is_none() {
            test_fn = Some(scope.name.clone());
        }
    }
    (in_test, module, test_fn)
}

/// Where a file's references and test names go (`_scan_file`'s `out`,
/// `wide`, and `tests`).
struct Sinks<'a> {
    out: &'a mut Vec<Reference>,
    wide: Option<&'a mut Vec<Reference>>,
    tests: Option<&'a mut Vec<String>>,
}

/// Per-file facts `record` computes at most once.
struct FileFacts<'a> {
    text: &'a str,
    manifest_dir: &'a str,
    bound: Option<HashMap<String, String>>,
    anchored: Option<bool>,
}

impl FileFacts<'_> {
    fn roots(&mut self) -> &HashMap<String, String> {
        let (text, manifest_dir) = (self.text, self.manifest_dir);
        self.bound.get_or_insert_with(|| bindings(text, manifest_dir))
    }

    /// Whether the file reads through a root anywhere: in such a file a
    /// multi-component literal not itself joined onto a root still names a
    /// repository file (a table of paths walked by `root.join(entry)`).
    fn anchored(&mut self) -> bool {
        if let Some(anchored) = self.anchored {
            return anchored;
        }
        let anchored = !self.roots().is_empty() || names_a_root(self.text);
        self.anchored = Some(anchored);
        anchored
    }
}

/// `_scan_file`: records every reference in one file and its `mod`
/// declarations (into `unit.children`). A reference whose unit is
/// binary-wide is also added to `sinks.wide`; `sinks.tests` collects the
/// full name of every test function not nested in another or in the body of a
/// `macro_rules!`.
fn scan_file(text: &str, unit: &mut FileUnit, target: &Target, matcher: &Matcher, include_slow: bool, sinks: &mut Sinks<'_>) {
    let mut stack: Vec<Scope> = Vec::new();
    let mut boundary = 0usize;
    let mut facts = FileFacts {
        text,
        manifest_dir: &target.manifest_dir,
        bound: None,
        anchored: None,
    };
    let mut tokens = Tokens::new(text);
    let mut position = 0;
    while let Some(token) = tokens.next_from(position) {
        position = token.end;
        let start = token.start;
        match token.kind {
            TokenKind::Comment | TokenKind::Char => continue,
            TokenKind::Str | TokenKind::Raw => {
                if !token.bytes {
                    let tail = &text[window_start(text, boundary, start)..start];
                    let literal = &text[token.body.0..token.body.1];
                    record(literal, start, tail, unit, &stack, target, matcher, include_slow, &mut facts, sinks);
                }
                continue;
            }
            _ => {}
        }
        let header = &text[window_start(text, boundary, start)..start];
        match token.kind {
            TokenKind::Open => {
                let mut scope = Scope {
                    kind: ScopeKind::Block,
                    name: String::new(),
                    test: false,
                };
                if let Some(module) = mod_item(header) {
                    scope = Scope {
                        kind: ScopeKind::Mod,
                        name: module[2].to_owned(),
                        test: false,
                    };
                } else if header.contains("macro_rules") && MACRO_RULES.is_match(header) {
                    scope.kind = ScopeKind::Macro;
                } else if let Some(function) = header.contains("fn").then(|| FN.captures(header)).flatten() {
                    let is_test = header.contains("#[") && TEST_ATTRIBUTE.is_match(header);
                    let name = function[2].to_owned();
                    let named = is_test && !stack.iter().any(|scope| scope.kind == ScopeKind::Macro);
                    if named && let Some(tests) = sinks.tests.as_deref_mut() {
                        let (_, mut module, enclosing) = context(unit, &stack);
                        if enclosing.is_none() {
                            module.push(name.clone());
                            tests.push(module.join("::"));
                        }
                    }
                    scope = Scope {
                        kind: if named { ScopeKind::TestFn } else { ScopeKind::Fn },
                        name,
                        test: is_test,
                    };
                }
                if cfg_test(header) {
                    scope.test = true;
                }
                stack.push(scope);
            }
            TokenKind::Close => {
                stack.pop();
            }
            TokenKind::Semi => {
                if let Some(declaration) = mod_item(header) {
                    let (in_test, module, _) = context(unit, &stack);
                    let path_attribute = PATH_ATTRIBUTE.captures(header).map(|path| path[1].to_owned());
                    unit.children.push(Child {
                        name: declaration[2].to_owned(),
                        module,
                        test: in_test || cfg_test(header),
                        path_attribute,
                    });
                }
            }
            _ => {}
        }
        boundary = token.end;
    }
}

/// `_scan_file`'s `record`: one string literal whose token starts at byte
/// `start`, with `tail` the header text before it (at most [`HEADER_TAIL`]
/// characters).
#[allow(clippy::too_many_arguments)]
fn record(
    literal: &str,
    start: usize,
    tail: &str,
    unit: &FileUnit,
    stack: &[Scope],
    target: &Target,
    matcher: &Matcher,
    include_slow: bool,
    facts: &mut FileFacts<'_>,
    sinks: &mut Sinks<'_>,
) {
    if (literal.len() > 300 && literal.chars().count() > 300) || !matcher.may_match(literal) {
        return;
    }
    if !PLAUSIBLE.is_match(literal) {
        return;
    }
    let includes = tail.contains("include_");
    let concat = includes && INCLUDE_CONCAT.is_match(tail);
    let embedded = concat || (includes && INCLUDE.is_match(tail));
    let (in_test, module, test_fn) = context(unit, stack);
    if !embedded && !in_test {
        return;
    }
    let free = |facts: &mut FileFacts<'_>| -> BTreeSet<Option<String>> {
        if depth(literal) < 2 || !facts.anchored() {
            return BTreeSet::new();
        }
        BTreeSet::from([normalize(literal), normalize(&posix_join(&target.manifest_dir, literal))])
    };
    let mut directories = false;
    let resolved: BTreeSet<Option<String>> = if concat {
        BTreeSet::from([normalize(&posix_join(&target.manifest_dir, literal))])
    } else if embedded {
        BTreeSet::from([normalize(&posix_join(posix_dirname(&unit.path), literal))])
    } else if py_rstrip(tail).ends_with('(') {
        if let Some(joined) = JOINED.captures(tail) {
            let Some(base) = rooted_base(&joined, &target.manifest_dir, facts.roots()) else {
                return;
            };
            directories = true;
            BTreeSet::from([normalize(&posix_join(&base, literal))])
        } else if PATH_CONSTRUCTOR.is_match(tail) || py_rstrip(tail).ends_with(".join(") {
            return;
        } else {
            free(facts)
        }
    } else {
        free(facts)
    };
    let product = embedded && !in_test;
    for path in resolved.into_iter().flatten() {
        for hit in matcher.matches(&path, &target.manifest_dir, directories) {
            let reference = Reference {
                path: hit,
                package: target.package.clone(),
                source: unit.path.clone(),
                line: line_of(facts.text, start),
                embedded,
                product,
                unit: if product {
                    None
                } else {
                    self::unit(target, &module, test_fn.as_deref(), include_slow)
                },
                whole_tier: false,
            };
            if test_fn.is_none()
                && reference.unit.is_some()
                && let Some(wide) = sinks.wide.as_deref_mut()
            {
                wide.push(reference.clone());
            }
            sinks.out.push(reference);
        }
    }
}

/// `_declarations`: the top-level `mod name;` declarations of a file whose
/// declarations all sit at column zero, with the attribute lines above each.
fn declarations(text: &str, unit: &mut FileUnit, mod_lines: &[Captures<'_>]) {
    for declaration in mod_lines {
        let mut attributes: Vec<&str> = Vec::new();
        let mut cursor = declaration.get(0).map_or(0, |whole| whole.start());
        while cursor > 0 {
            // `text.rfind("\n", 0, cursor - 1) + 1`: the byte before `cursor`
            // is the newline ending the previous line.
            let line_start = text[..cursor - 1].rfind('\n').map_or(0, |index| index + 1);
            let line = py_strip(&text[line_start..cursor]);
            if !line.starts_with("#[") {
                break;
            }
            attributes.push(line);
            cursor = line_start;
        }
        let header = attributes.join("\n");
        let path_attribute = PATH_ATTRIBUTE.captures(&header).map(|path| path[1].to_owned());
        unit.children.push(Child {
            name: declaration["name"].to_owned(),
            module: unit.module.clone(),
            test: unit.test || cfg_test(&header),
            path_attribute,
        });
    }
}

/// `scan`: every reference, in compiled code, to one of `candidates`, sorted
/// by `(path, package, source, line, unit)`.
///
/// `include_slow` names the packages whose L1 contract keeps `slow_` tests.
/// A file reached from several targets is reported once per target. A
/// reference outside any test function names its whole binary. It gets no
/// unit when that binary holds no L1 test, and stands for the whole tier when
/// only a macro may write one.
///
/// # Errors
///
/// A reader failure.
pub fn scan(
    targets: &[Target],
    reader: &dyn InputReader,
    candidates: &[String],
    include_slow: &BTreeSet<String>,
) -> Result<Vec<Reference>> {
    let matcher = Matcher::new(candidates);
    if matcher.exact.is_empty() {
        return Ok(Vec::new());
    }
    scan_for(targets, reader, &matcher, include_slow)
}

/// [`scan`] for every path a literal names, present in the repository or
/// not. A `path` may be a directory.
///
/// # Errors
///
/// A reader failure.
pub fn named_paths(targets: &[Target], reader: &dyn InputReader, include_slow: &BTreeSet<String>) -> Result<Vec<Reference>> {
    scan_for(targets, reader, &Matcher::every(), include_slow)
}

fn scan_for(
    targets: &[Target],
    reader: &dyn InputReader,
    matcher: &Matcher,
    include_slow: &BTreeSet<String>,
) -> Result<Vec<Reference>> {
    let mut references: Vec<Reference> = Vec::new();
    let mut cache: HashMap<String, Option<std::rc::Rc<str>>> = HashMap::new();
    let mut cached = |path: &str| -> Result<Option<std::rc::Rc<str>>> {
        if let Some(text) = cache.get(path) {
            return Ok(text.clone());
        }
        let text: Option<std::rc::Rc<str>> = reader.read(path)?.map(Into::into);
        cache.insert(path.to_owned(), text.clone());
        Ok(text)
    };
    let mut hot: HashMap<String, bool> = HashMap::new();
    let mut wide: Vec<Vec<Reference>> = vec![Vec::new(); targets.len()];
    let mut walked: Vec<Vec<FileUnit>> = vec![Vec::new(); targets.len()];

    for (index, target) in targets.iter().enumerate() {
        let slow = include_slow.contains(&target.package);
        let mut pending = vec![root_unit(target)];
        let mut visited: HashSet<String> = HashSet::new();
        while let Some(mut unit) = pending.pop() {
            if !visited.insert(unit.path.clone()) {
                continue;
            }
            let Some(text) = cached(&unit.path)? else {
                continue;
            };
            let mod_lines = module_lines(&text);
            // Whether the file needs the full scanner rather than its
            // declarations alone: a literal that could name a candidate, or
            // a module declared inside an inline module.
            let needs_tokens = *hot.entry(unit.path.clone()).or_insert_with(|| {
                matcher.every
                    || literal_tail_in(&text, &matcher.needles)
                    || mod_lines.iter().any(|line| !line["indent"].is_empty())
            });
            if needs_tokens {
                let mut sinks = Sinks {
                    out: &mut references,
                    wide: Some(&mut wide[index]),
                    tests: None,
                };
                scan_file(&text, &mut unit, target, matcher, slow, &mut sinks);
            } else {
                declarations(&text, &mut unit, &mod_lines);
            }
            pending.extend(child_units(&unit, &mut cached)?);
            walked[index].push(unit);
        }
    }

    let mut unproven: HashMap<Reference, Holds> = HashMap::new();
    for (index, entries) in wide.iter().enumerate() {
        if entries.is_empty() {
            continue;
        }
        let mut tests = L1Tests::new(include_slow.contains(&targets[index].package), false);
        for unit in &walked[index] {
            // One visible test settles it, and most binaries have one early.
            if !tests.names().is_empty() {
                break;
            }
            let text = cached(&unit.path)?.unwrap_or_else(|| "".into());
            tests.read(&text, &mut FileUnit { children: Vec::new(), ..unit.clone() });
        }
        let holds = tests.holds();
        if holds != Holds::Yes {
            unproven.extend(entries.iter().map(|entry| (entry.clone(), holds)));
        }
    }
    let unique: HashSet<Reference> = references
        .into_iter()
        .map(|mut entry| {
            match unproven.get(&entry) {
                Some(Holds::No) => entry.unit = None,
                Some(_) => entry.whole_tier = true,
                None => {}
            }
            entry
        })
        .collect();
    let mut sorted: Vec<Reference> = unique.into_iter().collect();
    // The reference sorts a set by this key; equal keys (an embed and a plain
    // literal on one line) would come out in hash order there, so the full
    // value breaks the tie here.
    sorted.sort_by(|left, right| {
        let key = |entry: &Reference| {
            (
                entry.path.clone(),
                entry.package.clone(),
                entry.source.clone(),
                entry.line,
                entry.unit.clone(),
            )
        };
        key(left).cmp(&key(right)).then_with(|| left.cmp(right))
    });
    Ok(sorted)
}

fn root_unit(target: &Target) -> FileUnit {
    FileUnit {
        path: target.root.clone(),
        module: Vec::new(),
        test: target.kind == "test",
        module_dir: module_dir(&target.root, true),
        children: Vec::new(),
    }
}

/// The files `unit`'s `mod` declarations name, in declaration order; one
/// that does not exist is left out.
fn child_units(
    unit: &FileUnit,
    cached: &mut dyn FnMut(&str) -> Result<Option<std::rc::Rc<str>>>,
) -> Result<Vec<FileUnit>> {
    let mut found = Vec::new();
    for child in &unit.children {
        let options = match &child.path_attribute {
            Some(attribute) => vec![normalize(&posix_join(posix_dirname(&unit.path), attribute))],
            None => {
                let base = child.module[unit.module.len().min(child.module.len())..]
                    .iter()
                    .fold(unit.module_dir.clone(), |base, part| posix_join(&base, part));
                vec![
                    normalize(&posix_join(&base, &format!("{}.rs", child.name))),
                    normalize(&posix_join(&posix_join(&base, &child.name), "mod.rs")),
                ]
            }
        };
        for path in options.into_iter().flatten() {
            if cached(&path)?.is_some() {
                let mut module = child.module.clone();
                module.push(child.name.clone());
                found.push(FileUnit {
                    module_dir: module_dir(&path, false),
                    path,
                    module,
                    test: child.test,
                    children: Vec::new(),
                });
                break;
            }
        }
    }
    Ok(found)
}

/// The L1 tests of one test binary, read from its files one by one.
pub struct L1Tests {
    include_slow: bool,
    names: BTreeSet<String>,
    sources: BinarySources,
}

impl L1Tests {
    /// `follows_includes` says that a file named by `include!` is read too.
    pub fn new(include_slow: bool, follows_includes: bool) -> Self {
        Self { include_slow, names: BTreeSet::new(), sources: BinarySources::new(follows_includes) }
    }

    /// Read the file `text`, compiled as module `module` (`a::b`, empty in
    /// the crate root).
    pub fn read_module(&mut self, text: &str, module: &str) {
        let module = module.split("::").filter(|part| !part.is_empty()).map(str::to_owned).collect();
        self.read(text, &mut FileUnit { path: String::new(), module, test: true, module_dir: String::new(), children: Vec::new() });
    }

    /// Something the binary compiles cannot be read.
    pub fn read_unknown(&mut self) {
        self.sources.add_unknown();
    }

    fn read(&mut self, text: &str, unit: &mut FileUnit) {
        // Names and `mod` declarations do not depend on the target, and
        // nothing is searched for.
        let target = Target {
            package: String::new(),
            kind: "test".to_owned(),
            name: String::new(),
            root: String::new(),
            manifest_dir: String::new(),
            built_for_l1: true,
        };
        let (mut discard, mut names) = (Vec::new(), Vec::new());
        let mut sinks = Sinks { out: &mut discard, wide: None, tests: Some(&mut names) };
        scan_file(text, unit, &target, &Matcher::new(std::iter::empty()), false, &mut sinks);
        self.names.extend(names.into_iter().filter(|name| is_l1(name, self.include_slow)));
        self.sources.add(&unit.module, text);
    }

    /// The names of the tests written out in the source, as nextest spells
    /// them.
    pub fn names(&self) -> &BTreeSet<String> {
        &self.names
    }

    /// Whether a macro writes tests, or may, that [`Self::names`] lacks.
    pub fn may_hold_unnamed(&self) -> bool {
        self.sources.writes_l1(self.include_slow) != Holds::No
            || self.sources.tests().iter().any(|name| is_l1(name, self.include_slow) && !self.names.contains(name))
    }

    /// Whether the binary holds a test of the L1 tier. Only a `Yes` allows a
    /// cell to name the binary: a filter that matches nothing fails.
    pub fn holds(&self) -> Holds {
        if !self.names.is_empty() {
            return Holds::Yes;
        }
        self.sources.writes_l1(self.include_slow).max(if self.may_hold_unnamed() { Holds::Maybe } else { Holds::No })
    }
}

/// The L1 tests of `target`.
///
/// # Errors
///
/// A reader failure.
pub fn l1_tests(target: &Target, reader: &dyn InputReader, include_slow: bool) -> Result<L1Tests> {
    let mut read = |path: &str| Ok(reader.read(path)?.map(std::rc::Rc::from));
    let mut tests = L1Tests::new(include_slow, false);
    let mut pending = vec![root_unit(target)];
    let mut visited: HashSet<String> = HashSet::new();
    while let Some(mut unit) = pending.pop() {
        if !visited.insert(unit.path.clone()) {
            continue;
        }
        let Some(text) = read(&unit.path)? else { continue };
        tests.read(&text, &mut unit);
        pending.extend(child_units(&unit, &mut read)?);
    }
    Ok(tests)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(text: &str) -> Vec<(TokenKind, String)> {
        let mut tokens = Tokens::new(text);
        let mut position = 0;
        let mut found = Vec::new();
        while let Some(token) = tokens.next_from(position) {
            found.push((token.kind, text[token.start..token.end].to_owned()));
            position = token.end;
        }
        found
    }

    #[test]
    fn raw_strings_close_on_their_own_hash_count() {
        let tokens = kinds(r###"let a = r#"x"y"#; let b = br"z";"###);
        assert_eq!(tokens[0], (TokenKind::Raw, r###"r#"x"y"#"###.to_owned()));
        assert_eq!(tokens[1], (TokenKind::Semi, ";".to_owned()));
        assert_eq!(tokens[2], (TokenKind::Raw, r#"br"z""#.to_owned()));
    }

    #[test]
    fn a_raw_prefix_inside_an_identifier_still_starts_a_raw_string() {
        // `_TOKEN` has no word boundary: `bar"…"` tokenizes from its `r`.
        let tokens = kinds(r#"bar"x""#);
        assert_eq!(tokens, vec![(TokenKind::Raw, r#"r"x""#.to_owned())]);
    }

    #[test]
    fn escapes_and_char_literals_do_not_end_or_open_strings() {
        let tokens = kinds(r#"'"' "a\"b" '\u{7b}' '{' 'x"#);
        let kinds_only: Vec<TokenKind> = tokens.iter().map(|token| token.0).collect();
        assert_eq!(
            kinds_only,
            vec![TokenKind::Char, TokenKind::Str, TokenKind::Char, TokenKind::Char]
        );
    }

    #[test]
    fn an_unterminated_block_comment_is_not_a_comment() {
        let tokens = kinds("/* open { ;");
        assert_eq!(tokens, vec![(TokenKind::Open, "{".to_owned()), (TokenKind::Semi, ";".to_owned())]);
    }

    #[test]
    fn cfg_test_refuses_not_test() {
        assert!(cfg_test("#[cfg(test)]"));
        assert!(cfg_test("#[cfg(all(test, unix))]"));
        assert!(!cfg_test("#[cfg(not(test))]"));
        assert!(!cfg_test("#[cfg(feature = \"testing\")]"));
        assert!(cfg_test("#[cfg(not(test))]\n#[cfg(test)]"));
    }

    #[test]
    fn a_method_call_is_not_a_root() {
        assert!(names_a_root("let x = repo_root();"));
        assert!(!names_a_root("let x = fixture.repo_root();"));
        assert!(names_a_root("let x = biscuit_test_harness::manifest_dir!().join(\"a\");"));
        assert!(!names_a_root("repo_root() + 1"));
    }

    #[test]
    fn python_whitespace_includes_the_information_separators() {
        assert!(MOD_ITEM.is_match("mod docs\u{1f}"));
        assert_eq!(py_strip("\u{1c} x \u{85}"), "x");
    }

    #[test]
    fn header_windows_count_characters_not_bytes() {
        let text = "é".repeat(HEADER_TAIL) + "ab";
        assert_eq!(window_start(&text, 0, text.len()), 4);
        assert_eq!(window_start(&text, 10, text.len()), 10);
        let ascii = "a".repeat(HEADER_TAIL + 5);
        assert_eq!(window_start(&ascii, 0, ascii.len()), 5);
        assert_eq!(window_start(&ascii, 3, 10), 3);
    }

    #[test]
    fn lines_are_one_based() {
        assert_eq!(line_of("a\nb\nc", 0), 1);
        assert_eq!(line_of("a\nb\nc", 2), 2);
        assert_eq!(line_of("a\nb\nc", 4), 3);
    }

    #[test]
    fn posix_path_helpers_match_posixpath() {
        assert_eq!(posix_split("a/b"), ("a", "b"));
        assert_eq!(posix_split("/a"), ("/", "a"));
        assert_eq!(posix_split("a//b"), ("a", "b"));
        assert_eq!(posix_dirname("name"), "");
        assert_eq!(posix_join("", "x"), "x");
        assert_eq!(posix_join("a", "/x"), "/x");
        assert_eq!(posix_join("a/", "x"), "a/x");
    }
}
