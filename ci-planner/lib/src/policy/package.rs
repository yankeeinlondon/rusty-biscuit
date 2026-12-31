//! Each package's `[package.metadata.ci]` declaration, as `cargo metadata`
//! reports it, and the closed vocabularies it is checked against.
//!
//! Ported from the retired Python planner: `validate_native_map`,
//! `validate_package_ci`, `load_sidecars`, `validate_archive_includes`,
//! `validate_sidecars`, `validate_source_inputs`, `package_ci_policy`,
//! `missing_tier_sidecars`, and `just_sources`; plus the retired Python test-input scanner's
//! `normalize`.

use std::collections::BTreeSet;

use evidence_client::canonical::load_strict;
use evidence_client::plan_contract::PolicyDate;
use regex::Regex;

use super::pyfmt::{equals_int, no_such_file, repr_list, repr_str, str_of};
use super::{display_path, truthy, validate_expiry};
use crate::doc::{Json, Object, ObjectExt, key_text, strings};
use crate::error::{PlanError, Result};
use crate::host::{EntryKind, Workspace};
use crate::inputs::recipes::declaration_problems;
use crate::tables::{
    CI_FIELDS, CI_HOSTABLE_L2_BACKEND, CI_TEST_FIELDS, EXCLUSION_CLASSES, EXCLUSION_FIELDS, HOSTABLE_L2_SIDECARS,
    INCLUDE_PLACEHOLDERS, KNOWN_L2_BACKENDS, KNOWN_RUNNER_TOOLS, KNOWN_TIERS, SIDECAR_SCHEMA_VERSION, SIDECAR_TABLE,
    suite_registry,
};

fn runtime(message: impl Into<String>) -> PlanError {
    PlanError::runtime(message)
}

fn non_empty_str(value: Option<&Json>) -> bool {
    value.and_then(Json::as_str).is_some_and(|text| !text.trim().is_empty())
}

/// The value's strings when it is a list holding only strings.
fn string_list(value: &Json) -> Option<Vec<&str>> {
    value.as_array()?.iter().map(Json::as_str).collect()
}

fn sorted_unknown(object: &Object, allowed: &[&str]) -> Vec<String> {
    let mut unknown: Vec<String> = object
        .keys()
        .map(key_text)
        .filter(|key| !allowed.contains(&key.as_str()))
        .collect();
    unknown.sort();
    unknown
}

/// Validates a `native` OS-to-system-packages map (`validate_native_map`):
/// every key a runner label, every value a list of package names.
///
/// # Errors
///
/// A runtime error naming the offending declaration.
pub fn validate_native_map(label: &str, native: &Json, runner_labels: &BTreeSet<String>) -> Result<()> {
    let Some(native) = native.as_object() else {
        return Err(runtime(format!("{label} field 'native' must be an OS->packages map")));
    };
    for (os_name, packages) in native.iter() {
        let os_name = key_text(os_name);
        if !runner_labels.contains(&os_name) {
            return Err(runtime(format!(
                "{label} field 'native' names unsupported OS '{os_name}'; runner labels: {}",
                repr_list(runner_labels)
            )));
        }
        if string_list(packages).is_none() {
            return Err(runtime(format!(
                "{label} field 'native.{os_name}' must be a list of package names"
            )));
        }
    }
    Ok(())
}

/// Validates one package's `[package.metadata.ci]` block
/// (`validate_package_ci`).
///
/// An absent field takes its default (`gates = true`, `tiers = ["L1"]`,
/// empty lists, `false` flags); an explicit `null` is a value and is judged
/// as one, so `gates = null` is refused where an absent `gates` is not.
/// Companion suites must be registered, and every Just recipe the registry
/// names for them must be defined (a definition, not a substring) in that
/// directory's justfile, or for `.` in the root justfile or `just/*.just`.
///
/// # Errors
///
/// A runtime error on an unknown field, an invalid tier or tool name,
/// conflicting `features`/`all-features`, an expired or unowned exclusion, an
/// L2 tier without backends, or a companion suite that is unregistered or
/// missing its registered recipe.
pub fn validate_package_ci(
    name: &str,
    ci: &Object,
    runner_labels: &BTreeSet<String>,
    workspace: &dyn Workspace,
    today: PolicyDate,
) -> Result<()> {
    let label = format!("package '{name}' [package.metadata.ci]");
    let unknown = sorted_unknown(ci, CI_FIELDS);
    if !unknown.is_empty() {
        return Err(runtime(format!(
            "{label} has unknown field(s): {}; allowed: {}",
            repr_list(&unknown),
            repr_list(CI_FIELDS)
        )));
    }

    let gates = match ci.get("gates") {
        None => true,
        Some(Json::Bool(gates)) => *gates,
        Some(_) => return Err(runtime(format!("{label} field 'gates' must be a boolean"))),
    };

    let declared_exclusion: Vec<&str> = EXCLUSION_FIELDS.iter().copied().filter(|field| ci.contains(field)).collect();
    if gates && !declared_exclusion.is_empty() {
        return Err(runtime(format!(
            "{label} sets exclusion field(s) {} while 'gates' is true; exclusion governance only exists for a \
             non-gating package",
            repr_list(declared_exclusion)
        )));
    }
    if !gates {
        for field in ["reason", "owner"] {
            if !non_empty_str(ci.get(field)) {
                return Err(runtime(format!(
                    "{label} sets 'gates = false' and must give a non-empty '{field}'"
                )));
            }
        }
        let exclusion_class = match ci.get("exclusion-class") {
            None => Some(""),
            Some(value) => value.as_str(),
        }
        .filter(|class| EXCLUSION_CLASSES.contains(class));
        let Some(exclusion_class) = exclusion_class else {
            return Err(runtime(format!(
                "{label} sets 'gates = false' and must give an 'exclusion-class' from {}",
                repr_list(EXCLUSION_CLASSES)
            )));
        };
        // Only a `time-bounded` exclusion is about a date: a deadline on a
        // package nobody is touching only breaks every plan when it lapses.
        if matches!(exclusion_class, "capability" | "promotion-pending") {
            if ci.contains("expiry") {
                return Err(runtime(format!(
                    "{label} is excluded as '{exclusion_class}', which has no end date; drop 'expiry' or choose \
                     exclusion-class 'time-bounded'"
                )));
            }
        } else if !ci.contains("expiry") {
            return Err(runtime(format!(
                "{label} sets 'gates = false' with exclusion-class '{exclusion_class}' and must give an 'expiry' date"
            )));
        }
    }
    if let Some(expiry) = ci.get("expiry") {
        validate_expiry(&label, "expiry", expiry, today)?;
    }

    let empty_map = Json::Object(Object::new());
    validate_native_map(&label, ci.get("native").unwrap_or(&empty_map), runner_labels)?;

    let empty_tests = Object::new();
    let tests = match ci.get("tests") {
        None => &empty_tests,
        Some(Json::Object(tests)) => tests,
        Some(_) => return Err(runtime(format!("{label} field 'tests' must be an object"))),
    };
    let unknown_tests = sorted_unknown(tests, CI_TEST_FIELDS);
    if !unknown_tests.is_empty() {
        return Err(runtime(format!(
            "{label}.tests has unknown field(s): {}; allowed: {}",
            repr_list(&unknown_tests),
            repr_list(CI_TEST_FIELDS)
        )));
    }

    match tests.get("unimplemented") {
        None | Some(Json::Null) => {}
        Some(reason) if non_empty_str(Some(reason)) => {}
        Some(_) => {
            return Err(runtime(format!(
                "{label}.tests field 'unimplemented' must be a non-empty reason"
            )));
        }
    }

    let default_tiers = strings(["L1"]);
    let empty_list = Json::Array(Vec::new());
    let tiers = string_list(tests.get("tiers").unwrap_or(&default_tiers))
        .ok_or_else(|| runtime(format!("{label}.tests field 'tiers' must be a list of tier names")))?;
    let invalid_tiers: Vec<&str> = tiers.iter().copied().filter(|tier| !KNOWN_TIERS.contains(tier)).collect();
    if !invalid_tiers.is_empty() {
        return Err(runtime(format!(
            "{label}.tests names unknown tier(s) {}; known: {}. L3 and 'real' are opt-in local tiers, not CI \
             tiers.",
            repr_list(invalid_tiers),
            repr_list(KNOWN_TIERS)
        )));
    }
    if tiers.iter().collect::<BTreeSet<_>>().len() != tiers.len() {
        return Err(runtime(format!(
            "{label}.tests field 'tiers' has duplicates: {}",
            repr_list(&tiers)
        )));
    }
    if !tiers.contains(&"L1") {
        return Err(runtime(format!(
            "{label}.tests declares {} without L1; a gating package always runs L1 — 'gates = false' is how a \
             package opts out",
            repr_list(&tiers)
        )));
    }

    let backends = string_list(tests.get("l2-backends").unwrap_or(&empty_list))
        .ok_or_else(|| runtime(format!("{label}.tests field 'l2-backends' must be a list of backend names")))?;
    let invalid_backends: Vec<&str> = backends
        .iter()
        .copied()
        .filter(|backend| !KNOWN_L2_BACKENDS.contains(backend))
        .collect();
    if !invalid_backends.is_empty() {
        return Err(runtime(format!(
            "{label}.tests requires unknown L2 backend(s) {}; known: {}",
            repr_list(invalid_backends),
            repr_list(KNOWN_L2_BACKENDS)
        )));
    }
    let has_l2 = tiers.contains(&"L2");
    if has_l2 && backends.is_empty() {
        return Err(runtime(format!(
            "{label}.tests declares the L2 tier without 'l2-backends'; name the terminal backends its tests require"
        )));
    }
    if !has_l2 && !backends.is_empty() {
        return Err(runtime(format!("{label}.tests declares 'l2-backends' without the L2 tier")));
    }

    let features = tests.get("features").unwrap_or(&empty_list);
    let local_features = tests.get("local-features").unwrap_or(features);
    let features = string_list(features)
        .ok_or_else(|| runtime(format!("{label}.tests field 'features' must be a list of feature names")))?;
    if string_list(local_features).is_none() {
        return Err(runtime(format!(
            "{label}.tests field 'local-features' must be a list of feature names"
        )));
    }
    let all_features = match tests.get("all-features") {
        None => false,
        Some(Json::Bool(flag)) => *flag,
        Some(_) => return Err(runtime(format!("{label}.tests field 'all-features' must be a boolean"))),
    };
    if !features.is_empty() && all_features {
        return Err(runtime(format!(
            "{label}.tests sets both 'features' and 'all-features'; they conflict — pick one feature contract for \
             check, archive, and test"
        )));
    }
    for field in ["l1-include-slow", "requires-toolchain"] {
        if !matches!(tests.get(field), None | Some(Json::Bool(_))) {
            return Err(runtime(format!("{label}.tests field '{field}' must be a boolean")));
        }
    }

    let tools = string_list(tests.get("runner-tools").unwrap_or(&empty_list))
        .ok_or_else(|| runtime(format!("{label}.tests field 'runner-tools' must be a list of tool names")))?;
    let invalid_tools: Vec<&str> = tools.iter().copied().filter(|tool| !KNOWN_RUNNER_TOOLS.contains(tool)).collect();
    if !invalid_tools.is_empty() {
        return Err(runtime(format!(
            "{label}.tests names unknown runner tool(s) {}; the vocabulary is closed: {}",
            repr_list(invalid_tools),
            repr_list(KNOWN_RUNNER_TOOLS)
        )));
    }

    let serial_reason = tests.get("l2-serial-reason").filter(|reason| !reason.is_null());
    if tools.contains(&"l2-serial") {
        if !has_l2 {
            return Err(runtime(format!(
                "{label}.tests names the 'l2-serial' runner tool without the L2 tier"
            )));
        }
        if !non_empty_str(serial_reason) {
            return Err(runtime(format!(
                "{label}.tests names the 'l2-serial' runner tool without 'l2-serial-reason'; L2 runs in parallel \
                 unless the package states why it cannot"
            )));
        }
    } else if serial_reason.is_some() {
        return Err(runtime(format!(
            "{label}.tests sets 'l2-serial-reason' without the 'l2-serial' runner tool"
        )));
    }

    validate_archive_includes(&label, tests.get("archive-includes").unwrap_or(&empty_list))?;
    validate_sidecars(&label, tests.get("sidecars").unwrap_or(&empty_list), workspace)?;
    validate_source_inputs(&label, tests.get("source-inputs").unwrap_or(&empty_list), workspace)?;
    if let Some(declared) = tests.get("just-recipes") {
        validate_just_recipes(&label, declared)?;
    }

    let suites = string_list(tests.get("companion-suites").unwrap_or(&empty_list))
        .ok_or_else(|| runtime(format!("{label}.tests field 'companion-suites' must be a list of suite names")))?;
    let companions: Vec<(String, &Object)> = suite_registry()
        .iter()
        .filter_map(|(suite, entry)| Some((key_text(suite), entry.as_object()?)))
        .filter(|(_, entry)| matches!(entry.str_of("kind"), Some("companion" | crate::maintenance::MAINTENANCE_KIND)))
        .collect();
    // Registration and recipe existence only: whether the declarer is the
    // registered owner is a property of the whole declaration set, which
    // `validate_suite_registry` judges.
    for suite in suites {
        let Some((_, registered)) = companions.iter().find(|(name, _)| name == suite) else {
            let mut registered: Vec<&str> = companions.iter().map(|(name, _)| name.as_str()).collect();
            registered.sort_unstable();
            return Err(runtime(format!(
                "{label}.tests names unknown companion suite '{suite}'; registered: {}",
                repr_list(registered)
            )));
        };
        for pair in registered.array_of("just").unwrap_or(&[]) {
            let (Some(directory), Some(recipe)) = (
                pair.as_array().and_then(|pair| pair.first()).and_then(Json::as_str),
                pair.as_array().and_then(|pair| pair.get(1)).and_then(Json::as_str),
            ) else {
                return Err(runtime(format!("companion suite '{suite}' declares a malformed 'just' entry")));
            };
            let texts: Vec<String> = if directory == "." {
                just_sources(workspace)?.into_iter().map(|(_, text)| text).collect()
            } else {
                workspace.read_text(&format!("{directory}/justfile"))?.into_iter().collect()
            };
            // A recipe definition, not a substring: `test-frontend-watch:`
            // must not satisfy the check for `test-frontend`.
            let definition = Regex::new(&format!(r"(?m)^{}(?::|\s)", regex::escape(recipe)))
                .map_err(|error| runtime(error.to_string()))?;
            if !texts.iter().any(|text| definition.is_match(text)) {
                return Err(runtime(format!(
                    "companion suite '{suite}' expects the canonical recipe '{recipe}' in {directory}/justfile, \
                     which does not exist"
                )));
            }
        }
    }
    Ok(())
}

/// The closed build-sidecar vocabulary, `.github/ci/sidecars.json`, by name
/// (`load_sidecars`).
///
/// # Errors
///
/// A runtime error when the table is absent, unparseable, or of another
/// schema version.
pub fn load_sidecars(workspace: &dyn Workspace) -> Result<Object> {
    let shown = display_path(workspace, SIDECAR_TABLE);
    let unreadable = |detail: String| runtime(format!("cannot read the build-sidecar table {shown}: {detail}"));
    let bytes = workspace
        .read(SIDECAR_TABLE)?
        .ok_or_else(|| unreadable(no_such_file(&shown)))?;
    let document = load_strict(&bytes, 1 << 24).map_err(|problem| unreadable(problem.to_string()))?;
    let document = document.as_object();
    let version = document.and_then(|document| document.get("schema_version"));
    if !equals_int(version, SIDECAR_SCHEMA_VERSION) {
        let shown_version = version.map_or_else(|| "None".to_owned(), str_of);
        return Err(runtime(format!(
            "{shown} is sidecar schema version {shown_version}, this planner reads {SIDECAR_SCHEMA_VERSION}"
        )));
    }
    document
        .and_then(|document| document.object_of("sidecars"))
        .cloned()
        .ok_or_else(|| runtime(format!("{shown} field 'sidecars' must be an object")))
}

/// Validates a package's archive includes (`validate_archive_includes`):
/// each a non-empty, unpadded, forward-slashed path relative to the profile
/// output directory, using only [`INCLUDE_PLACEHOLDERS`], never escaping it
/// or naming the profile directory itself.
///
/// # Errors
///
/// A runtime error naming the offending entry.
pub fn validate_archive_includes(label: &str, entries: &Json) -> Result<()> {
    let entries = string_list(entries)
        .ok_or_else(|| runtime(format!("{label}.tests field 'archive-includes' must be a list of paths")))?;
    for entry in entries {
        let shown = repr_str(entry);
        let residue = INCLUDE_PLACEHOLDERS
            .iter()
            .fold(entry.to_owned(), |residue, placeholder| residue.replace(placeholder, ""));
        if entry.is_empty() || entry != entry.trim() {
            return Err(runtime(format!(
                "{label}.tests archive include {shown} is empty or padded with whitespace"
            )));
        }
        if residue.contains('{') || residue.contains('}') {
            return Err(runtime(format!(
                "{label}.tests archive include {shown} uses an unknown placeholder; known: {}",
                repr_list(INCLUDE_PLACEHOLDERS)
            )));
        }
        if entry.contains('\\') {
            return Err(runtime(format!(
                "{label}.tests archive include {shown} must use forward slashes; one spelling has to travel \
                 between a Windows producer and its consumer"
            )));
        }
        if entry.starts_with('/') || entry.chars().nth(1) == Some(':') {
            return Err(runtime(format!(
                "{label}.tests archive include {shown} must be relative to the profile output directory, not \
                 absolute"
            )));
        }
        if entry.split('/').any(|part| part == "..") {
            return Err(runtime(format!(
                "{label}.tests archive include {shown} escapes the target directory"
            )));
        }
        if matches!(entry.split('/').next(), Some("debug" | "release" | "target")) {
            return Err(runtime(format!(
                "{label}.tests archive include {shown} names its own profile directory; entries are relative to \
                 it, and the producer supplies the <triple>/<profile> prefix its invocation created"
            )));
        }
    }
    Ok(())
}

/// Validates a package's build sidecars against the closed table
/// (`validate_sidecars`). The table is read only when a name is declared,
/// so a workspace that declares none never needs the file.
///
/// # Errors
///
/// A runtime error naming the unknown or duplicated sidecar.
pub fn validate_sidecars(label: &str, names: &Json, workspace: &dyn Workspace) -> Result<()> {
    let names = string_list(names)
        .ok_or_else(|| runtime(format!("{label}.tests field 'sidecars' must be a list of sidecar names")))?;
    if names.iter().collect::<BTreeSet<_>>().len() != names.len() {
        return Err(runtime(format!(
            "{label}.tests field 'sidecars' has duplicates: {}",
            repr_list(&names)
        )));
    }
    if names.is_empty() {
        return Ok(());
    }
    let known = load_sidecars(workspace)?;
    let unknown: Vec<&str> = names.into_iter().filter(|name| !known.contains(name)).collect();
    if !unknown.is_empty() {
        let mut vocabulary: Vec<String> = known.keys().map(key_text).collect();
        vocabulary.sort();
        return Err(runtime(format!(
            "{label}.tests names unknown build sidecar(s) {}; the vocabulary is closed by {SIDECAR_TABLE}: {}",
            repr_list(unknown),
            repr_list(&vocabulary)
        )));
    }
    Ok(())
}

/// The [`HOSTABLE_L2_SIDECARS`] a package's CI-hostable L2 tier needs and
/// does not declare, in table order (`missing_tier_sidecars`). `record` is
/// one [`package_ci_policy`] record.
///
/// `just _test_l2` spawns the harness broker and runs the backend proof; an
/// archive consumer has no Cargo to build either, so a package that
/// executes L2 on a runner must have the producer build them.
///
/// Only an L2 tier declaring [`CI_HOSTABLE_L2_BACKEND`] owes them: one that
/// declares GUI emulators alone renders a governed capability gap and never
/// executes on a runner, and declaring sidecars there would compile two
/// binaries for no reader and change its build key for nothing.
///
/// Answered rather than enforced by [`validate_package_ci`]: it is a property
/// of the real workspace, and a synthetic L2 fixture that models scheduling
/// must not be made to carry a declaration it has no use for.
pub fn missing_tier_sidecars(record: &Object) -> Vec<&'static str> {
    let listed = |key: &str, name: &str| {
        record
            .get(key)
            .and_then(string_list)
            .is_some_and(|names| names.contains(&name))
    };
    if !listed("tiers", "L2") || !listed("l2_backends", CI_HOSTABLE_L2_BACKEND) {
        return Vec::new();
    }
    HOSTABLE_L2_SIDECARS
        .iter()
        .copied()
        .filter(|name| !listed("sidecars", name))
        .collect()
}

/// The retired Python scanner's `normalize`: a repository-relative path with `.` and `..`
/// folded and `\` read as `/`, or `None` when it escapes or is empty.
fn normalize(path: &str) -> Option<String> {
    let replaced = path.replace('\\', "/");
    let mut parts: Vec<&str> = Vec::new();
    for component in replaced.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            other => parts.push(other),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Validates a package's `source-inputs` (`validate_source_inputs`): each a
/// normalized repository path to an existing source file, without repeats.
/// That the path lies outside the declaring package is checked by
/// [`package_ci_policy`], which knows the manifest directory.
///
/// # Errors
///
/// A runtime error naming the malformed, duplicated, non-source, or missing
/// entry.
pub fn validate_source_inputs(label: &str, paths: &Json, workspace: &dyn Workspace) -> Result<()> {
    let paths = string_list(paths)
        .ok_or_else(|| runtime(format!("{label}.tests field 'source-inputs' must be a list of repository paths")))?;
    if paths.iter().collect::<BTreeSet<_>>().len() != paths.len() {
        return Err(runtime(format!(
            "{label}.tests field 'source-inputs' has duplicates: {}",
            repr_list(&paths)
        )));
    }
    for path in paths {
        let shown = repr_str(path);
        if normalize(path).as_deref() != Some(path) {
            return Err(runtime(format!(
                "{label}.tests source input {shown} must be a repository-relative path spelled with '/' and no '.' \
                 or '..' components"
            )));
        }
        if !crate::inputs::is_package_source_path(path) {
            return Err(runtime(format!(
                "{label}.tests source input {shown} is not source; a non-source file a test reads is found without \
                 a declaration"
            )));
        }
        if workspace.kind(path)? != EntryKind::File {
            return Err(runtime(format!(
                "{label}.tests source input {shown} does not exist; drop or rename the stale declaration"
            )));
        }
    }
    Ok(())
}

/// Validates a package's `just-recipes`: a list of tables, each with exactly
/// [`crate::inputs::recipes::DECLARATION_FIELDS`]. Whether the file, test, and recipes exist is not
/// judged: an entry naming one that does not is stale, and selects as if it
/// were not there ([`crate::inputs::recipes::compare`]).
///
/// # Errors
///
/// A runtime error naming every defect and its entry.
pub fn validate_just_recipes(label: &str, value: &Json) -> Result<()> {
    let problems = declaration_problems(value);
    if problems.is_empty() {
        return Ok(());
    }
    Err(runtime(format!("{label}.tests field 'just-recipes' {}", problems.join("; "))))
}

/// Every workspace package's CI policy record, keyed by package name in
/// `packages` order (`package_ci_policy`).
///
/// A package with no (or an empty) `[package.metadata.ci]` gates on L1.
/// Each record carries `package`, `gates`, `tiers`, `l2_backends`,
/// `features`, `all_features`, `l1_include_slow`, `companion_suites`,
/// `requires_toolchain`, `native`, `archive_includes`, `sidecars`,
/// `source_inputs`, `unimplemented` (`null` when undeclared), the sorted
/// `runner_tools`, `just_recipes` when declared, and for a non-gating package
/// its `exclusion`. Member
/// order is the reference's, which the plan's package records inherit.
///
/// # Errors
///
/// As [`validate_package_ci`], and a runtime error for a `source-inputs`
/// entry inside the declaring package.
pub fn package_ci_policy<'a>(
    packages: impl IntoIterator<Item = &'a Object>,
    runner_labels: &BTreeSet<String>,
    workspace: &dyn Workspace,
    today: PolicyDate,
) -> Result<Object> {
    let empty = Object::new();
    let mut policy = Object::new();
    for package in packages {
        let name = package.require_str("name")?;
        let metadata = package.get("metadata").filter(|metadata| truthy(metadata));
        let ci = match metadata {
            None => None,
            Some(Json::Object(metadata)) => metadata.get("ci").filter(|ci| truthy(ci)),
            Some(_) => return Err(runtime(format!("package '{name}' metadata must be an object"))),
        };
        let ci = match ci {
            None => &empty,
            Some(Json::Object(ci)) => ci,
            Some(_) => return Err(runtime(format!("package '{name}' [package.metadata.ci] must be an object"))),
        };
        validate_package_ci(name, ci, runner_labels, workspace, today)?;

        let tests = ci.object_of("tests").unwrap_or(&empty);
        let field = |key: &str, default: Json| tests.get(key).cloned().unwrap_or(default);
        let mut record = Object::new();
        record.insert("package", name);
        record.insert("gates", ci.get("gates").cloned().unwrap_or(Json::Bool(true)));
        record.insert("tiers", field("tiers", strings(["L1"])));
        record.insert("l2_backends", field("l2-backends", Json::Array(Vec::new())));
        record.insert("features", field("features", Json::Array(Vec::new())));
        record.insert("all_features", field("all-features", Json::Bool(false)));
        record.insert("l1_include_slow", field("l1-include-slow", Json::Bool(false)));
        record.insert("companion_suites", field("companion-suites", Json::Array(Vec::new())));
        record.insert("requires_toolchain", field("requires-toolchain", Json::Bool(false)));
        record.insert("native", ci.get("native").cloned().unwrap_or(Json::Object(Object::new())));
        record.insert("archive_includes", field("archive-includes", Json::Array(Vec::new())));
        record.insert("sidecars", field("sidecars", Json::Array(Vec::new())));
        record.insert("source_inputs", field("source-inputs", Json::Array(Vec::new())));
        record.insert("unimplemented", field("unimplemented", Json::Null));

        let source_inputs = tests.get("source-inputs").and_then(string_list).unwrap_or_default();
        for path in source_inputs {
            let own = crate::discovery::manifest_directory(workspace.root(), package)?;
            if own == "." || own.is_empty() || path.starts_with(&format!("{own}/")) {
                return Err(runtime(format!(
                    "package '{name}' [package.metadata.ci].tests source input {} is its own source, which already \
                     selects its tests",
                    repr_str(path)
                )));
            }
        }
        let mut runner_tools = tests.get("runner-tools").and_then(string_list).unwrap_or_default();
        runner_tools.sort_unstable();
        record.insert("runner_tools", strings(runner_tools));
        if let Some(declared) = tests.get("just-recipes") {
            record.insert("just_recipes", declared.clone());
        }
        if ci.get("gates") == Some(&Json::Bool(false)) {
            let mut exclusion = Object::new();
            exclusion.insert("exclusion_class", ci.get("exclusion-class").cloned().unwrap_or(Json::Null));
            exclusion.insert("owner", ci.get("owner").cloned().unwrap_or(Json::Null));
            exclusion.insert("reason", ci.get("reason").cloned().unwrap_or(Json::Null));
            exclusion.insert("expiry", ci.get("expiry").cloned().unwrap_or(Json::Null));
            record.insert("exclusion", exclusion);
        }
        policy.insert(name, record);
    }
    Ok(policy)
}

/// The root justfile and every `just/*.just` file, as `(path, text)` in the
/// reference's order: `Path` sorting compares components, so `just/…`
/// precedes `justfile` (`just_sources`).
///
/// # Errors
///
/// A runtime error when a listed file cannot be read.
pub fn just_sources(workspace: &dyn Workspace) -> Result<Vec<(String, String)>> {
    let mut candidates = vec!["justfile".to_owned()];
    if let Some(entries) = workspace.list("just")? {
        candidates.extend(
            entries
                .into_iter()
                .filter(|entry| entry.name.ends_with(".just"))
                .map(|entry| format!("just/{}", entry.name)),
        );
    }
    candidates.sort_by(|left, right| left.split('/').cmp(right.split('/')));
    let mut sources = Vec::new();
    for candidate in candidates {
        if workspace.kind(&candidate)? == EntryKind::File
            && let Some(text) = workspace.read_text(&candidate)?
        {
            sources.push((candidate, text));
        }
    }
    Ok(sources)
}

#[cfg(test)]
mod tests {
    use super::normalize;

    #[test]
    fn normalize_folds_dots_and_refuses_escapes() {
        assert_eq!(normalize("a/./b/../c").as_deref(), Some("a/c"));
        assert_eq!(normalize("a\\b").as_deref(), Some("a/b"));
        assert_eq!(normalize("../a"), None);
        assert_eq!(normalize(""), None);
        assert_eq!(normalize("a//b").as_deref(), Some("a/b"));
    }
}
