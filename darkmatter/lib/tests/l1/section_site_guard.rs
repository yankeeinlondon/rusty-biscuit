//! Every finding about a `prologue:`/`epilogue:` value reads where the value
//! came from through one accessor (`compose/transclusion/section_site.rs`),
//! which asks who supplied the value before it locates anything. The text
//! locator that answers "where is key K in this text" is private to that
//! module, so no route can place a supplied value at the document's
//! displaced one by looking the key up by name.
//!
//! Any other finding about a frontmatter value takes its key's line from
//! `authored_key_line`, which gives none for a key holding a supplied value. A direct
//! `frontmatter_key_line` call must remove a supplied key's line some other
//! way.
//!
//! This guard pins the callers: a new reader of a value's origin adds an
//! entry here, with its reason, or uses an existing caller.

use std::collections::BTreeMap;
use std::path::Path;

/// `(file under src/, pattern, count, reason)`: every occurrence, in code,
/// of each of [`PATTERNS`].
const ALLOWED: &[(&str, &str, usize, &str)] = &[
    (SITE, "frontmatter_value_range(", 3, "the private locator: its definition, its one caller, and its fallback"),
    ("markdown/hash/write.rs", "frontmatter_value_range(", 1, "the fallback locator's definition"),
    (SITE, ".value_supplier(", 2, "the accessor reads the winners"),
    (SITE, "of_section_value(", 1, "the site accessor"),
    (SITE, "section_origin(", 1, "the site accessor reads the origin accessor"),
    ("markdown/compose/transclusion/engine.rs", "of_section_value(", 1, "composition's section failures and recovery warnings"),
    ("markdown/compose/preflight/collect.rs", "of_section_value(", 2, "the approval walk and the pending-section refusal"),
    ("markdown/reference/graph.rs", "of_section_value(", 3, "the graph's two section sites and an unmapped body's value location"),
    ("markdown/reference/graph.rs", "section_origin(", 1, "the graph's authored-locator path"),
    ("markdown/reference/mod.rs", "of_section_value(", 2, "the local inclusion query"),
    (TYPES, "frontmatter_key_line(", 7, "the key locator's definition, its supplier-aware caller, and its unit tests"),
    (TYPES, "authored_key_line(", 1, "the supplier-aware key line"),
    (TYPES, ".holds_supplied_value(", 1, "the supplier-aware key line"),
    (SHELL, "frontmatter_key_line(", 3, "scan candidates and shell failures, unplaced for a supplied key by `unplace_supplied`"),
    (COLLECT, "frontmatter_key_line(", 1, "a dynamic command shape, unplaced for a supplied key by its caller"),
    (COLLECT, "authored_key_line(", 1, "an unevaluated dependency shape"),
    ("markdown/compose/transclusion/parser.rs", "frontmatter_key_line(", 1, "a section shape refusal the document wrote"),
    ("markdown/compose/transclusion/parser.rs", "authored_key_line(", 1, "a rewritten section's deferral"),
    ("markdown/compose/call_precheck.rs", "authored_key_line(", 1, "a call check's key line"),
    ("markdown/compose/unknown_identifiers.rs", "authored_key_line(", 1, "an undeclared read in a frontmatter value"),
    ("markdown/compose/schema_validation.rs", ".value_supplier(", 1, "a prompt launch placeholder must be a value the document itself wrote"),
    ("markdown/compose/schema_validation.rs", ".value_supplier_at(", 3,"schema problems drop displaced positions and retain the winning supplier for event facts"),
    ("markdown/compose/pipeline/mod.rs", ".value_supplier(", 1, "an interpolation failure names its supplier"),
    ("markdown/compose/util.rs", ".value_supplier(", 1, "a caller's null over the document's keeps the nearer underlay's supplier"),
    ("markdown/compose/pipeline/mod.rs", ".value_supplier_at(", 1, "an interpolation failure below a written mapping"),
];

const TYPES: &str = "markdown/compose/shell_expansion/types.rs";
const SHELL: &str = "markdown/compose/frontmatter_shell_expansion.rs";
const COLLECT: &str = "markdown/compose/preflight/collect.rs";

const SITE: &str = "markdown/compose/transclusion/section_site.rs";

/// Every reader of a value's origin, or of a text locator by key.
const PATTERNS: &[&str] = &[
    "frontmatter_value_range(",
    ".value_supplier(",
    ".value_supplier_at(",
    ".holds_supplied_value(",
    "of_section_value(",
    "section_origin(",
    "of_frontmatter_value(",
    "frontmatter_key_line(",
    "authored_key_line(",
];

fn sources(root: &Path, dir: &Path, out: &mut BTreeMap<String, String>) {
    for entry in std::fs::read_dir(dir).expect("source directory") {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            sources(root, &path, out);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            let relative = path.strip_prefix(root).expect("under src").to_string_lossy().replace('\\', "/");
            out.insert(relative, std::fs::read_to_string(&path).expect("read source"));
        }
    }
}

/// Code only: `//` comments name these functions too.
fn code_of(text: &str) -> String {
    text.lines().map(|line| line.split("//").next().unwrap_or_default()).collect::<Vec<_>>().join("\n")
}

#[test]
fn section_value_origins_are_read_only_through_the_accessor() {
    let src = biscuit_test_harness::manifest_dir!().join("src");
    let mut files = BTreeMap::new();
    sources(&src, &src, &mut files);
    assert!(files.len() > 100, "the scan read only {} source files", files.len());

    let mut problems = Vec::new();
    for (file, text) in &files {
        let code = code_of(text);
        for pattern in PATTERNS {
            let found = code.matches(pattern).count();
            let allowed: usize =
                ALLOWED.iter().filter(|(path, allowed, _, _)| path == file && allowed == pattern).map(|entry| entry.2).sum();
            if found != allowed {
                problems.push(format!("{file}: `{pattern}` appears {found} time(s) in code, {allowed} allowed"));
            }
        }
    }
    for (file, _, _, reason) in ALLOWED {
        if !files.contains_key(*file) {
            problems.push(format!("stale allowance for a missing file: {file} ({reason})"));
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
