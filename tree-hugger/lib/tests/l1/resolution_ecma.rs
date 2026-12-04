//! TypeScript/JavaScript package resolution through `blast_radius`.

use crate::resolution_support::*;

const PACKAGE: (&str, &str) = ("package.json", "{\"name\": \"calc\"}\n");
const MATH: &str = "export function add(a: number, b: number): number {\n  return a + b;\n}\n\nexport function sub(a: number, b: number): number {\n  return a - b;\n}\n";
const USE_ADD: &str = "import { add } from './math';\n\nexport function main(): number {\n  return add(1, 2);\n}\n";
const POINT: &str = "export class Point {\n  norm(): number {\n    return 1;\n  }\n\n  twice(): number {\n    return this.norm() * 2;\n  }\n}\n";

/// A package `calc` holding `src/math.ts`, plus `extra`.
fn package(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![PACKAGE, ("src/math.ts", MATH)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_add(repo: &Repo) {
    repo.edit("src/math.ts", "return a + b", "return b + a");
}

fn remove_add(repo: &Repo) {
    repo.edit("src/math.ts", "export function add(a: number, b: number): number {\n  return a + b;\n}\n\n", "");
}

#[test]
fn resolution_ecma_named_import_is_resolved_with_its_route() {
    let repo = package(&[("src/main.ts", USE_ADD)]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved src/main.ts#main — Call add@4:10"]);
    assert_eq!(route(&report, "add", "src/main.ts", "main"), ["Import src/main.ts:1"]);
}

#[test]
fn resolution_ecma_aliases_and_default_imports_are_resolved() {
    let repo = package(&[
        ("src/alias.ts", "import { add as sum } from './math';\n\nexport function viaAlias(): number {\n  return sum(1, 2);\n}\n"),
        ("src/def.ts", "function add(a: number): number {\n  return a;\n}\n\nexport default add;\n"),
        ("src/viadefault.ts", "import plusOne from './def';\n\nexport function viaDefault(): number {\n  return plusOne(1);\n}\n"),
    ]);
    edit_add(&repo);
    repo.edit("src/def.ts", "return a;", "return a + 1;");
    let report = run(repo.path());
    let seeds: Vec<String> = changes(&report);
    assert_eq!(seeds, ["Modified add", "Modified add"], "two changed `add`s");
    let mut found: Vec<String> = report
        .entries
        .iter()
        .filter_map(|entry| match entry {
            tree_hugger::BlastEntry::Symbol(symbol) => symbol.dependents.as_ref(),
            _ => None,
        })
        .flat_map(|found| found.dependents.iter().map(|dependent| format!("{:?} {:?}", dependent.tier, dependent.owner.as_ref().map(|o| &o.name))))
        .collect();
    found.sort();
    // `export default add` is the declaring file's own use.
    assert_eq!(found, ["Established None", "Resolved Some(\"viaAlias\")", "Resolved Some(\"viaDefault\")"]);
}

#[test]
fn resolution_ecma_barrels_and_namespace_imports_follow_reexports() {
    let repo = package(&[
        ("src/index.ts", "export * from './math';\nexport { add as plus } from './math';\n"),
        (
            "src/use.ts",
            "import * as m from './index';\nimport { add } from './index';\n\nexport function viaNamespace(): number {\n  return m.plus(1, 2);\n}\n\nexport function viaGlob(): number {\n  return add(1, 2);\n}\n",
        ),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "add"),
        ["Resolved src/use.ts#viaNamespace — Call m.plus@5:12", "Resolved src/use.ts#viaGlob — Call add@9:10"]
    );
    assert_eq!(route(&report, "add", "src/use.ts", "viaNamespace"), ["Import src/use.ts:1", "Reexport src/index.ts:2"]);
    assert_eq!(route(&report, "add", "src/use.ts", "viaGlob"), ["Import src/use.ts:2", "Glob src/index.ts:1"]);
}

#[test]
fn resolution_ecma_colliding_wildcards_are_ambiguous() {
    let repo = package(&[
        ("src/other.ts", "export function add(a: number): number {\n  return a;\n}\n"),
        ("src/index.ts", "export * from './math';\nexport * from './other';\n"),
        ("src/use.ts", "import { add } from './index';\n\nexport function main(): number {\n  return add(1, 2);\n}\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly src/use.ts#main — Call add@4:10 (ambiguous_binding)"]);
}

#[test]
fn resolution_ecma_literal_require_is_resolved_unless_require_is_shadowed() {
    let repo = Repo::committed(&[
        PACKAGE,
        ("src/lib.js", "function add(a, b) {\n  return a + b;\n}\n\nmodule.exports = { add };\n"),
        ("src/use.js", "const lib = require('./lib');\n\nfunction run() {\n  return lib.add(1, 2);\n}\n"),
        ("src/shadow.js", "function load(require) {\n  const lib = require('./lib');\n  return lib.add(1, 2);\n}\n"),
        ("src/var.js", "var lib = require('./lib');\n\nfunction viaVar() {\n  return lib.add(1, 2);\n}\n"),
        ("src/again.js", "let lib = require('./lib');\n[lib] = [{}];\n\nfunction reassigned() {\n  return lib.add(1, 2);\n}\n"),
    ]);
    repo.edit("src/lib.js", "return a + b", "return b + a");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "add"),
        [
            "Established src/lib.js#[1:6] — Usage add@5:20",
            "Resolved src/use.js#run — Call lib.add@4:14",
            "Resolved src/var.js#viaVar — Call lib.add@4:14",
            "NameOnly src/again.js#reassigned — Call lib.add@5:14 (unmodeled_scope_rule)",
            "NameOnly src/shadow.js#load — Call lib.add@3:14 (dynamic_import)",
        ]
    );
    assert_eq!(route(&report, "add", "src/use.js", "run"), ["Import src/use.js:1"]);
}

#[test]
fn resolution_ecma_commonjs_exports_interoperate_with_esm_named_imports() {
    let repo = Repo::committed(&[
        PACKAGE,
        ("src/lib.js", "function add(a, b) {\n  return a + b;\n}\n\nexports.add = add;\n"),
        ("src/named.ts", "import { add } from './lib.js';\n\nexport function named(): number {\n  return add(1, 2);\n}\n"),
        ("src/whole.ts", "import lib from './lib.js';\n\nexport function whole(): number {\n  return lib.add(1, 2);\n}\n"),
    ]);
    repo.edit("src/lib.js", "return a + b", "return b + a");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "add"),
        [
            "Established src/lib.js#[1:6] — Usage add@5:15",
            "Resolved src/named.ts#named — Call add@4:10",
            "NameOnly src/whole.ts#whole — Call lib.add@4:14 (unsupported_form)",
        ]
    );
}

#[test]
fn resolution_ecma_probes_extensions_substitutions_and_index_files() {
    let repo = Repo::committed(&[
        PACKAGE,
        ("src/util/index.ts", MATH),
        ("src/a.ts", "import { add } from './util';\n\nexport function viaIndex(): number {\n  return add(1, 2);\n}\n"),
        ("src/b.ts", "import { add } from './util/index.js';\n\nexport function viaSubstitution(): number {\n  return add(1, 2);\n}\n"),
        ("src/c.ts", "import { add } from './util/index.ts';\n\nexport function viaExact(): number {\n  return add(1, 2);\n}\n"),
    ]);
    repo.edit("src/util/index.ts", "return a + b", "return b + a");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "add"),
        [
            "Resolved src/a.ts#viaIndex — Call add@4:10",
            "Resolved src/b.ts#viaSubstitution — Call add@4:10",
            "Resolved src/c.ts#viaExact — Call add@4:10",
        ]
    );
}

#[test]
fn resolution_ecma_several_files_in_one_probe_tier_are_ambiguous() {
    let repo = package(&[
        ("src/math.tsx", "export function add(a: number): number {\n  return a;\n}\n"),
        ("src/main.ts", USE_ADD),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly src/main.ts#main — Call add@4:10 (ambiguous_module_route)"]);
}

#[test]
fn resolution_ecma_javascript_importers_see_only_javascript_files() {
    let repo = package(&[
        ("src/math.js", "export function add(a, b) {\n  return a + b;\n}\n"),
        ("src/use.js", "import { add } from './math';\n\nexport function fromJs() {\n  return add(1, 2);\n}\n"),
        ("src/use.ts", "import { add } from './math.js';\n\nexport function exactJs(): number {\n  return add(1, 2);\n}\n"),
        ("src/both.ts", "import { add } from './math';\n\nexport function eitherFile(): number {\n  return add(1, 2);\n}\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    // `fromJs` and `exactJs` bind `src/math.js` (an exact file wins), so they
    // are excluded; a TypeScript importer sees both files in one tier.
    assert_eq!(dependents(&report, "add"), ["NameOnly src/both.ts#eitherFile — Call add@4:10 (ambiguous_module_route)"]);
}

#[test]
fn resolution_ecma_tsconfig_paths_and_base_url_alias_modules() {
    let repo = package(&[
        (
            "tsconfig.json",
            "{\n  // aliases\n  \"compilerOptions\": {\n    \"baseUrl\": \".\",\n    \"paths\": { \"@calc/*\": [\"missing/*\", \"src/*\"], },\n  },\n}\n",
        ),
        ("src/alias.ts", "import { add } from '@calc/math';\n\nexport function viaPaths(): number {\n  return add(1, 2);\n}\n"),
        ("src/base.ts", "import { add } from 'src/math';\n\nexport function viaBaseUrl(): number {\n  return add(1, 2);\n}\n"),
        ("src/npm.ts", "import { add } from 'lodash';\n\nexport function elsewhere(): number {\n  return add(1, 2);\n}\n"),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "add"),
        ["Resolved src/alias.ts#viaPaths — Call add@4:10", "Resolved src/base.ts#viaBaseUrl — Call add@4:10"]
    );
    assert!(report_config_limits(&report).is_empty());
}

#[test]
fn resolution_ecma_package_self_name_follows_exports_conditions() {
    let repo = Repo::committed(&[
        (
            "package.json",
            "{\n  \"name\": \"calc\",\n  \"exports\": {\n    \".\": { \"require\": \"./src/other.ts\", \"import\": \"./src/math.ts\" },\n    \"./math\": \"./src/math.ts\",\n    \"./internal/*\": null,\n    \"./*\": \"./src/*.ts\"\n  }\n}\n",
        ),
        ("src/math.ts", MATH),
        ("src/other.ts", "export function add(a: number): number {\n  return a;\n}\n"),
        ("src/internal/math.ts", "export { add } from '../math';\n"),
        (
            "src/use.ts",
            "import { add } from 'calc';\nimport { add as subpath } from 'calc/math';\nimport { add as pattern } from 'calc/math';\nimport { add as hidden } from 'calc/internal/math';\n\nexport function viaRoot(): number {\n  return add(1, 2) + subpath(1, 2) + pattern(1, 2);\n}\n\nexport function viaBlocked(): number {\n  return hidden(1, 2);\n}\n",
        ),
    ]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "add"),
        ["Resolved src/use.ts#viaRoot — Call add@7:10, Call subpath@7:22, Call pattern@7:38"]
    );
}

#[test]
fn resolution_ecma_config_is_read_on_every_run() {
    let repo = package(&[
        ("src/other.ts", "export function add(a: number): number {\n  return a;\n}\n"),
        ("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@m\": [\"./src/math\"] } } }\n"),
        ("src/use.ts", "import { add } from '@m';\n\nexport function main(): number {\n  return add(1, 2);\n}\n"),
    ]);
    edit_add(&repo);
    assert_eq!(dependents(&run(repo.path()), "add"), ["Resolved src/use.ts#main — Call add@4:10"]);
    repo.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@m\": [\"./src/other\"] } } }\n");
    assert_eq!(dependents(&run(repo.path()), "add"), Vec::<String>::new());
    repo.write("tsconfig.json", "{ \"compilerOptions\": { \"paths\": { \"@m\": [] } } }\n");
    let limited = run(repo.path());
    assert_eq!(dependents(&limited, "add"), ["NameOnly src/use.ts#main — Call add@4:10 (unsupported_config)"]);
    assert_eq!(report_config_limits(&limited), ["tsconfig.json /compilerOptions/paths/@m 1:41 must list at least one target path"]);
}

#[test]
fn resolution_ecma_invalid_tsconfig_keeps_relative_proofs() {
    let repo = package(&[("tsconfig.json", "{ \"extends\": \"./base.json\" }\n"), ("src/main.ts", USE_ADD)]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved src/main.ts#main — Call add@4:10"]);
    assert_eq!(
        report_config_limits(&report),
        ["tsconfig.json /extends 1:14 extends another configuration, which is not supported"]
    );
}

#[test]
fn resolution_ecma_escaping_the_scope_is_rejected() {
    let repo = Repo::committed(&[
        ("pkg/package.json", "{\"name\": \"calc\"}\n"),
        ("pkg/src/math.ts", MATH),
        ("pkg/src/use.ts", "import { add } from '../../math';\n\nexport function main(): number {\n  return add(1, 2);\n}\n"),
        ("math.ts", MATH),
    ]);
    repo.edit("pkg/src/math.ts", "return a + b", "return b + a");
    let report = run(&repo.path().join("pkg"));
    assert_eq!(dependents(&report, "add"), ["NameOnly pkg/src/use.ts#main — Call add@4:10 (outside_scope)"]);
}

#[test]
fn resolution_ecma_dynamic_import_is_limited() {
    let repo = package(&[(
        "src/lazy.ts",
        "export async function lazy(): Promise<number> {\n  const m = await import('./math');\n  return m.add(1, 2);\n}\n",
    )]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly src/lazy.ts#lazy — Call m.add@3:12 (dynamic_import)"]);
}

#[test]
fn resolution_ecma_members_resolve_from_written_types_this_and_construction() {
    let repo = Repo::committed(&[
        PACKAGE,
        ("src/point.ts", POINT),
        (
            "src/use.ts",
            "import { Point } from './point';\n\nexport function typed(p: Point): number {\n  return p.norm();\n}\n\nexport function built(): number {\n  const q = new Point();\n  return q.norm();\n}\n\nexport function untyped(x) {\n  return x.norm();\n}\n",
        ),
    ]);
    repo.edit("src/point.ts", "return 1;", "return 2;");
    let report = run(repo.path());
    assert_eq!(
        dependents(&report, "Point.norm"),
        [
            "Established src/point.ts#Point.twice — Call this.norm@7:17",
            "Resolved src/use.ts#typed — Call p.norm@4:12",
            "Resolved src/use.ts#built — Call q.norm@9:12",
            "NameOnly src/use.ts#untyped — Call x.norm@13:12 (unwritten_receiver_type)",
        ]
    );
}

#[test]
fn resolution_ecma_relations_resolve_through_imports() {
    let repo = Repo::committed(&[
        PACKAGE,
        ("src/point.ts", POINT),
        ("src/shape.ts", "import { Point } from './point';\n\nexport class Shape extends Point {}\n"),
    ]);
    repo.edit("src/point.ts", "export class Point {", "/** A point. */\nexport class Point {");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "Point"), ["Resolved src/shape.ts#Shape — Extends Point@3:28"]);
}

#[test]
fn resolution_ecma_local_shadowing_is_excluded() {
    let repo = package(&[(
        "src/shadow.ts",
        "import { add } from './math';\n\nexport function shadow(): number {\n  const add = (a: number) => a;\n  return add(1);\n}\n",
    )]);
    edit_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), Vec::<String>::new());
}

#[test]
fn resolution_ecma_removed_export_still_imported_is_dangling() {
    let repo = package(&[("src/main.ts", USE_ADD)]);
    remove_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved dangling src/main.ts#main — Call add@4:10"]);
}

#[test]
fn resolution_ecma_deleted_declaring_file_is_dangling() {
    let repo = package(&[("src/main.ts", USE_ADD)]);
    repo.remove("src/math.ts");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved dangling src/main.ts#main — Call add@4:10"]);
}

#[test]
fn resolution_ecma_edited_move_leaves_stale_imports_dangling() {
    let repo = package(&[("src/main.ts", USE_ADD)]);
    remove_add(&repo);
    repo.write("src/ops.ts", "export function add(a: number, b: number): number {\n  return b + a;\n}\n");
    let report = run(repo.path());
    let dangling: Vec<String> = report
        .entries
        .iter()
        .filter_map(|entry| match entry {
            tree_hugger::BlastEntry::Symbol(symbol) if symbol.change.name == "add" => symbol.dependents.as_ref(),
            _ => None,
        })
        .flat_map(|found| found.dependents.iter().filter(|dependent| dependent.dangling))
        .map(|dependent| format!("{:?}", dependent.owner.as_ref().map(|owner| &owner.name)))
        .collect();
    assert_eq!(dangling, ["Some(\"main\")"], "{:?}", changes(&report));
}

#[test]
fn resolution_ecma_removed_barrel_reexport_is_dangling() {
    let repo = package(&[
        ("src/index.ts", "export { add } from './math';\nexport { sub } from './math';\n"),
        ("src/use.ts", "import { add } from './index';\n\nexport function main(): number {\n  return add(1, 2);\n}\n"),
    ]);
    remove_add(&repo);
    repo.write("src/index.ts", "export { sub } from './math';\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["Resolved dangling src/use.ts#main — Call add@4:10"]);
    assert_eq!(route(&report, "add", "src/use.ts", "main"), ["Import src/use.ts:1", "Reexport src/index.ts:1"]);
}

#[test]
fn resolution_ecma_surviving_replacement_is_not_dangling() {
    let repo = package(&[
        ("src/ops.ts", "export function add(a: number, b: number): number {\n  return a - b;\n}\n"),
        ("src/index.ts", "export { add } from './math';\n"),
        ("src/use.ts", "import { add } from './index';\n\nexport function main(): number {\n  return add(1, 2);\n}\n"),
    ]);
    remove_add(&repo);
    repo.write("src/index.ts", "export { add } from './ops';\n");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), Vec::<String>::new());
}

#[test]
fn resolution_ecma_new_file_is_not_dangling() {
    let repo = package(&[]);
    remove_add(&repo);
    repo.write("src/fresh.ts", USE_ADD);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly src/fresh.ts#main — Call add@4:10 (module_not_in_tree)"]);
}

/// Each configuration limit as `file pointer line:column reason`.
fn report_config_limits(report: &tree_hugger::BlastRadiusReport) -> Vec<String> {
    report
        .coverage
        .config_limits
        .iter()
        .map(|limit| {
            let at = limit.location.map(|at| format!("{}:{}", at.line, at.column)).unwrap_or_default();
            format!(
                "{} {} {at} {}",
                limit.path.file_name().unwrap().to_string_lossy(),
                limit.pointer,
                limit.reason
            )
        })
        .collect()
}

/// A package where `caller` reaches `gone` in `api` through the forwarding
/// module `entry`, all with extension `ext`, and `api` then deleted.
fn forwarded(ext: &str) -> Repo {
    let api = format!("src/api.{ext}");
    let entry = format!("src/entry.{ext}");
    let caller = format!("src/caller.{ext}");
    let repo = Repo::committed(&[
        PACKAGE,
        (&api, "export function gone() {\n  return 1;\n}\n"),
        (&entry, "export { gone } from './api';\n"),
        (&caller, "import { gone } from './entry';\n\nexport function main() {\n  return gone();\n}\n"),
    ]);
    repo.remove(&api);
    repo
}

#[test]
fn resolution_ecma_deleted_forwarder_route_is_dangling() {
    for ext in ["ts", "js"] {
        let repo = forwarded(ext);
        repo.remove(&format!("src/entry.{ext}"));
        let report = run(repo.path());
        assert_eq!(dependents(&report, "gone"), [format!("Resolved dangling src/caller.{ext}#main — Call gone@4:10")], "{ext}");
        assert_eq!(route(&report, "gone", &format!("src/caller.{ext}"), "main"), [
            format!("Import src/caller.{ext}:1"),
            format!("Reexport src/entry.{ext}:1"),
        ]);
    }
}

#[test]
fn resolution_ecma_unreadable_forwarder_proves_no_dangling_use() {
    for ext in ["ts", "js"] {
        let repo = forwarded(ext);
        repo.unreadable(&format!("src/entry.{ext}"));
        let report = run(repo.path());
        assert_eq!(dependents(&report, "gone"), [format!("NameOnly src/caller.{ext}#main — Call gone@4:10 (incomplete_sources)")], "{ext}");
        assert_eq!(inaccessible(&report), [format!("src/entry.{ext}")]);
    }
}

#[test]
fn resolution_ecma_recovered_forwarder_proves_no_dangling_use() {
    for ext in ["ts", "js"] {
        let repo = forwarded(ext);
        repo.write(&format!("src/entry.{ext}"), "export { gone } from './api';\n\nexport function broken(\n");
        let report = run(repo.path());
        let found = dependents(&report, "gone");
        assert!(found.iter().all(|line| !line.contains("dangling")), "{ext}: {found:?}");
        assert!(found.contains(&format!("NameOnly src/caller.{ext}#main — Call gone@4:10 (incomplete_sources)")), "{ext}: {found:?}");
        assert_eq!(limited_files(&report), [format!("src/entry.{ext}")]);
    }
}

#[test]
fn resolution_ecma_valid_replacement_forwarder_is_not_a_dependent() {
    for ext in ["ts", "js"] {
        let repo = forwarded(ext);
        repo.write(&format!("src/ops.{ext}"), "export function gone() {\n  return 2;\n}\n");
        repo.write(&format!("src/entry.{ext}"), "export { gone } from './ops';\n");
        let report = run(repo.path());
        assert_eq!(removed_dependents(&report, "gone"), Vec::<String>::new(), "{ext}");
    }
}

/// An unreadable source might declare or forward a competing binding, so a
/// target in another file is not proven beside it; the file's own
/// declarations still are.
#[test]
fn resolution_ecma_unreadable_sibling_withholds_cross_file_targets() {
    let repo = package(&[("src/main.ts", USE_ADD), ("src/other.ts", "export const other = 1;\n")]);
    edit_add(&repo);
    repo.unreadable("src/other.ts");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly src/main.ts#main — Call add@4:10 (incomplete_sources)"]);
    assert_eq!(inaccessible(&report), ["src/other.ts"]);
}

/// A base source that cannot be read leaves the base package's binding
/// unproven, so a surviving use is not dangling.
#[test]
fn resolution_ecma_unreadable_base_source_proves_no_dangling_use() {
    let repo = package(&[("src/main.ts", USE_ADD), ("src/other.ts", "export const other = 1;\n")]);
    repo.unreadable("src/other.ts");
    repo.recommit();
    repo.write("src/other.ts", "export const other = 1;\n");
    remove_add(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "add"), ["NameOnly src/main.ts#main — Call add@4:10 (incomplete_sources)"]);
}

/// The first-pass removal controls with JavaScript importers: the separate
/// JavaScript module probe reaches the same proofs.
#[test]
fn resolution_ecma_javascript_importers_of_removed_declarations_are_dangling() {
    const JS_MATH: &str = "export function add(a, b) {\n  return a + b;\n}\n\nexport function sub(a, b) {\n  return a - b;\n}\n";
    const JS_USE: &str = "import { add } from './math';\n\nexport function main() {\n  return add(1, 2);\n}\n";
    let js = |extra: &[(&str, &str)]| {
        let mut files = vec![PACKAGE, ("src/math.js", JS_MATH), ("src/main.js", JS_USE)];
        files.extend_from_slice(extra);
        Repo::committed(&files)
    };
    let remove = |repo: &Repo| repo.edit("src/math.js", "export function add(a, b) {\n  return a + b;\n}\n\n", "");
    let expected = ["Resolved dangling src/main.js#main — Call add@4:10"];

    let removed = js(&[]);
    remove(&removed);
    assert_eq!(dependents(&run(removed.path()), "add"), expected, "declaration removal");

    let deleted = js(&[]);
    deleted.remove("src/math.js");
    assert_eq!(dependents(&run(deleted.path()), "add"), expected, "file deletion");

    let moved = js(&[]);
    remove(&moved);
    moved.write("src/ops.js", "export function add(a, b) {\n  return b + a;\n}\n");
    assert_eq!(removed_dependents(&run(moved.path()), "add"), expected, "file move");

    let barrel = js(&[("src/index.js", "export { add } from './math';\nexport { sub } from './math';\n")]);
    barrel.write("src/main.js", "import { add } from './index';\n\nexport function main() {\n  return add(1, 2);\n}\n");
    barrel.recommit();
    remove(&barrel);
    barrel.write("src/index.js", "export { sub } from './math';\n");
    let report = run(barrel.path());
    assert_eq!(dependents(&report, "add"), expected, "removed forwarder");
    assert_eq!(route(&report, "add", "src/main.js", "main"), ["Import src/main.js:1", "Reexport src/index.js:1"]);
}

/// `package_targets` of `src/caller.ts` in `repo`.
fn caller_targets(repo: &Repo) -> tree_hugger::package::references::PackageTargets {
    use tree_hugger::package::references::{PackageInventory, PackageScope, package_targets};
    let root = tree_hugger::file_identity(repo.path());
    let scope = PackageScope::discover(&root, &root).unwrap();
    let inventory = PackageInventory::capture(scope, std::collections::HashMap::new()).unwrap();
    package_targets(&inventory, &root.join("src/caller.ts"), tree_hugger::change::CachePolicy::Disabled)
}

const ALIAS_CALLER: &str = "import { add } from '@calc';\nexport function main() { return add(1, 2); }\n";

/// The outgoing lookup carries the coverage the incoming search reports: a
/// valid `paths` alias proves the call with no gap, a `null` one proves
/// nothing and is a located limit with `ResolverConfigLimited`, and a
/// damaged or unreadable source of the package is listed.
#[test]
fn resolution_ecma_package_targets_carry_coverage() {
    use tree_hugger::package::references::DependentLimit;
    let valid = package(&[
        ("tsconfig.json", "{\"compilerOptions\":{\"baseUrl\":\".\",\"paths\":{\"@calc\":[\"src/math\"]}}}\n"),
        ("src/caller.ts", ALIAS_CALLER),
    ]);
    let found = caller_targets(&valid);
    let targets: Vec<&str> = found.targets.iter().map(|(_, target)| target.qualified_name.as_str()).collect();
    assert_eq!(targets, ["add"]);
    assert!(found.config_limits.is_empty() && found.limits.is_empty(), "{found:?}");
    assert!(found.limited_files.is_empty() && found.inaccessible.is_empty(), "{found:?}");
    assert_eq!(found.files_searched, 2);

    let null = package(&[
        ("tsconfig.json", "{\"compilerOptions\":{\"baseUrl\":\".\",\"paths\":null}}\n"),
        ("src/caller.ts", ALIAS_CALLER),
    ]);
    let found = caller_targets(&null);
    assert!(found.targets.is_empty(), "{found:?}");
    assert_eq!(found.limits, [DependentLimit::ResolverConfigLimited]);
    let limits: Vec<String> = found
        .config_limits
        .iter()
        .map(|limit| {
            let at = limit.location.map(|at| format!("{}:{}", at.line, at.column)).unwrap_or_default();
            format!("{} {} {at} {}", tree_hugger::portable_relative(&limit.path, &tree_hugger::file_identity(null.path())), limit.pointer, limit.reason)
        })
        .collect();
    assert_eq!(limits, ["tsconfig.json /compilerOptions/paths 1:43 must be an object"]);

    null.write("src/broken.ts", "import { a, from './x';\nexport const z = 1;\n");
    null.unreadable("src/bad.ts");
    let root = tree_hugger::file_identity(null.path());
    let found = caller_targets(&null);
    let limited: Vec<String> = found.limited_files.iter().map(|file| tree_hugger::portable_relative(&file.path, &root)).collect();
    let inaccessible: Vec<String> = found.inaccessible.iter().map(|file| tree_hugger::portable_relative(&file.path, &root)).collect();
    assert_eq!(limited, ["src/broken.ts"]);
    assert_eq!(inaccessible, ["src/bad.ts"]);
}

const API: &str = "function read() {\n  return 1;\n}\n\nmodule.exports = { read };\n";

/// A package holding `src/api.js` (exporting `read` through
/// `module.exports`) and `src/use.<ext>` written as `head` followed by a
/// `run` that returns `call`; the body of `read` is edited.
fn require_package(ext: &str, head: &str, call: &str) -> Repo {
    let use_file = format!("src/use.{ext}");
    let body = format!("{head}\nfunction run() {{\n  return {call};\n}}\n");
    let repo = Repo::committed(&[PACKAGE, ("src/api.js", API), (&use_file, &body)]);
    repo.edit("src/api.js", "return 1", "return 2");
    repo
}

/// The dependents of `read` other than its export list in `api.js`.
fn read_callers(report: &tree_hugger::BlastRadiusReport) -> Vec<String> {
    dependents(report, "read").into_iter().filter(|line| !line.contains("src/api.js")).collect()
}

/// One row per written form: the head of `use`, the call in `run`, and the
/// expected caller lines (`{ext}` stands for the file's extension).
macro_rules! require_forms {
    ($($test:ident: $head:expr, $call:expr => $expected:expr;)+) => {
        $(
            #[test]
            fn $test() {
                for ext in ["js", "ts"] {
                    let repo = require_package(ext, $head, $call);
                    let report = run(repo.path());
                    let expected: Vec<String> = $expected.iter().map(|line: &&str| line.replace("{ext}", ext)).collect();
                    assert_eq!(read_callers(&report), expected, "src/use.{ext}");
                }
            }
        )+
    };
}

require_forms! {
    required_destructured_member_is_resolved:
        "const { read } = require(\"./api\");\n", "read()" => ["Resolved src/use.{ext}#run — Call read@4:10"];
    required_renamed_member_is_resolved_by_its_exported_name:
        "const { read: parse } = require(\"./api\");\n", "parse()" => ["Resolved src/use.{ext}#run — Call parse@4:10"];
    required_static_member_is_resolved:
        "const parse = require(\"./api\").read;\n", "parse()" => ["Resolved src/use.{ext}#run — Call parse@4:10"];
    required_string_member_is_resolved:
        "const parse = require(\"./api\")[\"read\"];\n", "parse()" => ["Resolved src/use.{ext}#run — Call parse@4:10"];
    required_namespace_member_stays_resolved:
        "const api = require(\"./api\");\n", "api.read()" => ["Resolved src/use.{ext}#run — Call api.read@4:14"];
    required_member_with_single_quotes_is_resolved:
        "let { read } = require('./api');\n", "read()" => ["Resolved src/use.{ext}#run — Call read@4:10"];
    required_member_through_a_plain_template_is_resolved:
        "var { read: parse } = require(`./api`);\n", "parse()" => ["Resolved src/use.{ext}#run — Call parse@4:10"];
    esm_renamed_import_of_the_commonjs_member_is_resolved:
        "import { read as parse } from \"./api\";\n", "parse()" => ["Resolved src/use.{ext}#run — Call parse@4:10"];
    esm_namespace_import_of_the_commonjs_module_is_resolved:
        "import * as api from \"./api\";\n", "api.read()" => ["Resolved src/use.{ext}#run — Call api.read@4:14"];
    required_member_with_a_default_is_limited:
        "const fallback = () => 0;\nconst { read = fallback } = require(\"./api\");\n", "read()"
        => ["NameOnly src/use.{ext}#run — Call read@5:10 (unsupported_form)"];
    reassigned_required_member_is_limited:
        "let { read: parse } = require(\"./api\");\nparse = () => 0;\n", "parse()"
        => [
            // The write is a use of the local too, as unproven.
            "NameOnly src/use.{ext}#[1:7] — Usage parse@2:1 (unmodeled_scope_rule)",
            "NameOnly src/use.{ext}#run — Call parse@5:10 (unmodeled_scope_rule)",
        ];
    required_member_through_a_computed_specifier_is_limited:
        "const where = \"./api\";\nconst { read } = require(where);\n", "read()"
        => ["NameOnly src/use.{ext}#run — Call read@5:10 (dynamic_import)"];
}

/// The same rows, written only in TypeScript (type annotations, casts and
/// non-null assertions).
macro_rules! ts_require_forms {
    ($($test:ident: $head:expr, $call:expr => $expected:expr;)+) => {
        $(
            #[test]
            fn $test() {
                let repo = require_package("ts", $head, $call);
                assert_eq!(read_callers(&run(repo.path())), $expected, "src/use.ts");
            }
        )+
    };
}

require_forms! {
    required_renamed_member_with_a_default_is_limited_under_its_exported_name:
        "const { read: parse = () => 0 } = require(\"./api\");\n", "parse()"
        => ["NameOnly src/use.{ext}#run — Call parse@4:10 (unsupported_form)"];
    required_nested_member_is_limited_under_its_exported_name:
        "const { read: { name } } = require(\"./api\");\n", "name"
        => ["NameOnly src/use.{ext}#run — Usage name@4:10 (unsupported_form)"];
    required_member_of_a_parenthesized_require_is_resolved:
        "const { read: parse } = (require(\"./api\"));\n", "parse()" => ["Resolved src/use.{ext}#run — Call parse@4:10"];
    required_static_member_of_a_parenthesized_require_is_resolved:
        "const parse = (require(\"./api\")).read;\n", "parse()" => ["Resolved src/use.{ext}#run — Call parse@4:10"];
    required_namespace_in_parentheses_is_resolved:
        "const api = (require(\"./api\"));\n", "api.read()" => ["Resolved src/use.{ext}#run — Call api.read@4:14"];
    required_member_in_a_later_declarator_is_resolved:
        "const other = 1, { read: parse } = require(\"./api\");\n", "parse()" => ["Resolved src/use.{ext}#run — Call parse@4:10"];
    required_rest_member_is_not_proven:
        "const { ...api } = require(\"./api\");\n", "api.read()"
        => ["NameOnly src/use.{ext}#run — Call api.read@4:14 (unwritten_receiver_type)"];
    // An array pattern names no member: the file never spells `read`.
    required_array_pattern_is_not_proven:
        "const [parse] = require(\"./api\");\n", "parse()" => [] as [&str; 0];
    dynamically_imported_member_is_limited:
        "async function load() {\n  const { read: parse } = await import(\"./api\");\n  return parse();\n}\n", "load()"
        => ["NameOnly src/use.{ext}#load — Call parse@3:10 (dynamic_import)"];
    dynamically_imported_same_name_member_is_limited:
        "async function load() {\n  const { read } = await import(\"./api\");\n  return read();\n}\n", "load()"
        => ["NameOnly src/use.{ext}#load — Call read@3:10 (dynamic_import)"];
    // The fallback is the value when the module value is falsy, and may
    // supply a member of its own.
    required_member_with_an_or_fallback_is_limited:
        "const { read: parse } = require(\"./api\") || {};\n", "parse()"
        => ["NameOnly src/use.{ext}#run — Call parse@4:10 (unsupported_form)"];
    required_member_with_a_nullish_fallback_is_limited:
        "const { read } = require(\"./api\") ?? {};\n", "read()"
        => ["NameOnly src/use.{ext}#run — Call read@4:10 (unsupported_form)"];
    required_static_member_of_a_fallback_is_limited:
        "const parse = (require(\"./api\") || {}).read;\n", "parse()"
        => ["NameOnly src/use.{ext}#run — Call parse@4:10 (unsupported_form)"];
    required_member_by_a_literal_computed_key_is_resolved:
        "const { [\"read\"]: parse } = require(\"./api\");\n", "parse()" => ["Resolved src/use.{ext}#run — Call parse@4:10"];
    required_member_by_a_plain_template_key_is_resolved:
        "const { [`read`]: parse } = require(\"./api\");\n", "parse()" => ["Resolved src/use.{ext}#run — Call parse@4:10"];
    required_member_by_a_computed_key_is_limited:
        "const key = \"read\";\nconst { [key]: parse } = require(\"./api\");\n", "parse()"
        => ["NameOnly src/use.{ext}#run — Call parse@5:10 (unsupported_form)"];
    required_member_by_a_computed_subscript_is_limited:
        "const key = \"read\";\nconst parse = require(\"./api\")[key];\n", "parse()"
        => ["NameOnly src/use.{ext}#run — Call parse@5:10 (unsupported_form)"];
    dynamically_imported_callback_member_is_limited:
        "function load() {\n  return import(\"./api\").then(({ read }) => read());\n}\n", "load()"
        => ["NameOnly src/use.{ext}#[2:2] — Call read@2:45 (dynamic_import)"];
    dynamically_imported_renamed_callback_member_is_limited:
        "function load() {\n  return import(\"./api\").then(({ read: parse }) => parse());\n}\n", "load()"
        => ["NameOnly src/use.{ext}#[2:2] — Call parse@2:52 (dynamic_import)"];
    dynamically_imported_function_callback_member_is_limited:
        "function load() {\n  return import(\"./api\").then(function ({ read: parse }) { return parse(); });\n}\n", "load()"
        => ["NameOnly src/use.{ext}#[2:2] — Call parse@2:67 (dynamic_import)"];
}

ts_require_forms! {
    required_member_of_an_annotated_declarator_is_resolved:
        "const { read: parse }: { read: () => number } = require(\"./api\");\n", "parse()"
        => ["Resolved src/use.ts#run — Call parse@4:10"];
    required_shorthand_member_of_an_annotated_declarator_is_resolved:
        "const { read }: { read: () => number } = require(\"./api\");\n", "read()"
        => ["Resolved src/use.ts#run — Call read@4:10"];
    required_static_member_of_an_annotated_declarator_is_resolved:
        "const parse: () => number = require(\"./api\").read;\n", "parse()"
        => ["Resolved src/use.ts#run — Call parse@4:10"];
    required_annotated_renamed_member_with_a_default_is_limited:
        "const { read: parse = () => 0 }: { read?: () => number } = require(\"./api\");\n", "parse()"
        => ["NameOnly src/use.ts#run — Call parse@4:10 (unsupported_form)"];
    required_member_of_a_cast_require_is_resolved:
        "const { read: parse } = require(\"./api\") as { read: () => number };\n", "parse()"
        => ["Resolved src/use.ts#run — Call parse@4:10"];
    required_member_of_a_satisfies_require_is_resolved:
        "const { read: parse } = require(\"./api\") satisfies object;\n", "parse()"
        => ["Resolved src/use.ts#run — Call parse@4:10"];
    required_member_of_a_non_null_require_is_resolved:
        "const parse = require(\"./api\")!.read!;\n", "parse()"
        => ["Resolved src/use.ts#run — Call parse@4:10"];
    required_annotated_namespace_is_resolved:
        "const api: any = require(\"./api\");\n", "api.read()" => ["Resolved src/use.ts#run — Call api.read@4:14"];
    exported_required_member_is_resolved:
        "export const { read: parse } = require(\"./api\");\n", "parse()"
        => ["Resolved src/use.ts#run — Call parse@4:10"];
    required_annotated_same_name_default_is_limited:
        "const fallback = () => 0;\nconst { read = fallback }: { read?: () => number } = require(\"./api\");\n", "read()"
        => ["NameOnly src/use.ts#run — Call read@5:10 (unsupported_form)"];
    reassigned_annotated_required_member_is_limited:
        "let { read: parse }: { read: () => number } = require(\"./api\");\nparse = () => 0;\n", "parse()"
        => [
            "NameOnly src/use.ts#[1:7] — Usage parse@2:1 (unmodeled_scope_rule)",
            "NameOnly src/use.ts#run — Call parse@5:10 (unmodeled_scope_rule)",
        ];
    required_annotated_member_with_a_cast_fallback_is_limited:
        "const { read: parse }: { read: () => number } = (require(\"./api\") as any) || {};\n", "parse()"
        => ["NameOnly src/use.ts#run — Call parse@4:10 (unsupported_form)"];
    dynamically_imported_annotated_callback_member_is_limited:
        "function load() {\n  return import(\"./api\").then(({ read: parse }: { read: () => number }) => parse());\n}\n", "load()"
        => ["NameOnly src/use.ts#[2:2] — Call parse@2:76 (dynamic_import)"];
    import_equals_require_is_resolved:
        "import api = require(\"./api\");\n", "api.read()" => ["Resolved src/use.ts#run — Call api.read@4:14"];
}

/// A `require` the enclosing function binds is not the loader: the call
/// proves nothing either way.
#[test]
fn required_member_under_a_shadowed_require_is_limited() {
    for ext in ["js", "ts"] {
        let body = "function run(require) {\n  const { read: parse } = require(\"./api\");\n  return parse();\n}\n";
        let repo = Repo::committed(&[PACKAGE, ("src/api.js", API), (&format!("src/use.{ext}"), body)]);
        repo.edit("src/api.js", "return 1", "return 2");
        let expected = format!("NameOnly src/use.{ext}#run — Call parse@3:10 (dynamic_import)");
        assert_eq!(read_callers(&run(repo.path())), [expected], "src/use.{ext}");
    }
    let annotated = "function run(require: any) {\n  const { read: parse }: { read: () => number } = require(\"./api\");\n  return parse();\n}\n";
    let repo = Repo::committed(&[PACKAGE, ("src/api.js", API), ("src/use.ts", annotated)]);
    repo.edit("src/api.js", "return 1", "return 2");
    assert_eq!(read_callers(&run(repo.path())), ["NameOnly src/use.ts#run — Call parse@3:10 (dynamic_import)"]);
}

/// A local of the member's name declared again (here an inner function)
/// is that declaration's, and a renamed local declared twice is unproven.
#[test]
fn a_redeclared_required_member_local_is_excluded_or_limited() {
    let repo = require_package(
        "js",
        "const { read } = require(\"./api\");\nconst { read: parse } = require(\"./api\");\nfunction other(parse) {\n  return parse;\n}\n",
        "(function () { function read() { return 0; } return read(); })() + parse()",
    );
    let report = run(repo.path());
    assert_eq!(read_callers(&report), ["NameOnly src/use.js#run — Call parse@8:77 (unmodeled_scope_rule)"]);
}

/// A renamed local is found by the member's name from a warm store, the
/// same as uncached: proven, or limited for a default, a fallback or a
/// dynamic `import()`. One test per row (`warm_form!`), so the rows spread
/// across nextest workers.
const WARM_FORMS: [(&str, &str, &str, &str); 8] = [
    ("js", "const { read: parse } = require(\"./api\");\n", "parse()", "Resolved src/use.js#run — Call parse@4:10"),
    ("js", "const { read: parse = () => 0 } = require(\"./api\");\n", "parse()", "NameOnly src/use.js#run — Call parse@4:10 (unsupported_form)"),
    ("ts", "const { read: parse = () => 0 } = require(\"./api\");\n", "parse()", "NameOnly src/use.ts#run — Call parse@4:10 (unsupported_form)"),
    ("ts", "const { read: parse }: { read: () => number } = require(\"./api\");\n", "parse()", "Resolved src/use.ts#run — Call parse@4:10"),
    (
        "js",
        "async function load() {\n  const { read: parse } = await import(\"./api\");\n  return parse();\n}\n",
        "load()",
        "NameOnly src/use.js#load — Call parse@3:10 (dynamic_import)",
    ),
    ("js", "const { read: parse } = require(\"./api\") || {};\n", "parse()", "NameOnly src/use.js#run — Call parse@4:10 (unsupported_form)"),
    ("ts", "const { [\"read\"]: parse } = require(\"./api\");\n", "parse()", "Resolved src/use.ts#run — Call parse@4:10"),
    (
        "js",
        "function load() {\n  return import(\"./api\").then(({ read: parse }) => parse());\n}\n",
        "load()",
        "NameOnly src/use.js#[2:2] — Call parse@2:52 (dynamic_import)",
    ),
];

fn assert_warm_form(index: usize) {
    let (ext, head, call, expected) = WARM_FORMS[index];
    let repo = require_package(ext, head, call);
    let db = tempfile::TempDir::new().unwrap();
    let cache = tree_hugger::cache::SymbolCache::open(db.path().join("cache.db"));
    for _ in 0..2 {
        let mut request = request(repo.path(), 1);
        request.cache = tree_hugger::change::CachePolicy::Use(&cache);
        let report = tree_hugger::blast_radius(request).unwrap();
        assert_eq!(read_callers(&report), [expected], "{head}");
        if expected.starts_with("Resolved") {
            assert_eq!(route(&report, "read", &format!("src/use.{ext}"), "run"), [format!("Import src/use.{ext}:1")]);
        }
    }
}

macro_rules! warm_forms {
    ($($name:ident = $index:expr),+ $(,)?) => {
        mod required_renamed_member_is_found_on_a_warm_cache {
            $(
                #[test]
                fn $name() {
                    super::assert_warm_form($index);
                }
            )+

            /// Every row of `WARM_FORMS` has a generated test.
            #[test]
            fn every_row_is_scheduled() {
                let mut indexes = vec![$($index),+];
                indexes.sort_unstable();
                assert_eq!(indexes, (0..super::WARM_FORMS.len()).collect::<Vec<_>>());
            }
        }
    };
}

warm_forms! {
    js_renamed = 0,
    js_renamed_default = 1,
    ts_renamed_default = 2,
    ts_annotated = 3,
    js_dynamic_import = 4,
    js_fallback = 5,
    ts_literal_computed_key = 6,
    js_dynamic_import_callback = 7,
}
