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
