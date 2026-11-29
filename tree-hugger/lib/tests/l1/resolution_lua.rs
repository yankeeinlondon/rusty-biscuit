//! Lua package resolution through `blast_radius`: members of modules a
//! chunk loads with a literal `require`.

use crate::resolution_support::*;

const MOD: &str = "local M = {}\n\nfunction M.f()\n  return 1\nend\n\nfunction M:m()\n  return M.f()\nend\n\nreturn M\n";
const USE: &str = "local b = require(\"a.b\")\n\nlocal function run()\n  return b.f()\nend\n\nreturn run\n";

fn module(extra: &[(&'static str, &'static str)]) -> Repo {
    let mut files = vec![("a/b.lua", MOD)];
    files.extend_from_slice(extra);
    Repo::committed(&files)
}

fn edit_f(repo: &Repo) {
    repo.edit("a/b.lua", "return 1", "return 2");
}

#[test]
fn lua_required_module_member_resolves() {
    let repo = module(&[("use.lua", USE)]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), [
        "Established a/b.lua#M:m — Call M.f@8:12",
        "Resolved use.lua#run — Call b.f@4:12",
    ]);
    assert_eq!(route(&report, "M.f", "use.lua", "run"), ["Import use.lua:1"]);
}

#[test]
fn lua_init_module_string_call_and_method_receiver() {
    let repo = Repo::committed(&[
        ("a/c/init.lua", MOD),
        ("use.lua", "local c = require \"a.c\"\n\nlocal function run()\n  return c:m() + c.f()\nend\n\nreturn run\n"),
    ]);
    repo.edit("a/c/init.lua", "return M.f()", "return M.f() + 1");
    repo.edit("a/c/init.lua", "return 1", "return 2");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M:m"), ["Resolved use.lua#run — Call c:m@4:12"]);
    assert_eq!(dependents(&report, "M.f"), [
        "Established a/c/init.lua#M:m — Call M.f@8:12",
        "Resolved use.lua#run — Call c.f@4:20",
    ]);
}

#[test]
fn lua_conflicting_module_files_are_ambiguous() {
    let repo = Repo::committed(&[("a/b.lua", MOD), ("a/b/init.lua", "local M = {}\nreturn M\n"), ("use.lua", USE)]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), [
        "Established a/b.lua#M:m — Call M.f@8:12",
        "NameOnly use.lua#run — Call b.f@4:12 (ambiguous_module_route)",
    ]);
}

#[test]
fn lua_definite_forwarding_is_followed() {
    let repo = Repo::committed(&[
        ("a/util.lua", "local M = {}\n\nfunction M.add(x, y)\n  return x + y\nend\n\nreturn M\n"),
        ("a/api.lua", "local util = require(\"a.util\")\nlocal M = {}\nM.plus = util.add\nreturn M\n"),
        ("a/whole.lua", "return require(\"a.util\")\n"),
        (
            "use.lua",
            "local api = require(\"a.api\")\nlocal whole = require(\"a.whole\")\n\nlocal function run()\n  return api.plus(1, 2)\nend\n\nlocal function all()\n  return whole.add(1, 2)\nend\n\nreturn { run = run, all = all }\n",
        ),
    ]);
    repo.edit("a/util.lua", "return x + y", "return y + x");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.add"), [
        "Resolved a/api.lua#[1:5] — Usage util.add@3:15",
        "Resolved use.lua#run — Call api.plus@5:14",
        "Resolved use.lua#all — Call whole.add@9:16",
    ]);
    assert_eq!(route(&report, "M.add", "use.lua", "run"), ["Import use.lua:1", "Reexport a/api.lua:3"]);
    assert_eq!(route(&report, "M.add", "use.lua", "all"), ["Import use.lua:2", "Reexport a/whole.lua:1"]);
}

#[test]
fn lua_shadowing_reassignment_and_receiver_chains_are_not_proven() {
    let repo = module(&[
        (
            "shadow.lua",
            "local b = require(\"a.b\")\n\nlocal function run()\n  local b = {}\n  return b.f()\nend\n\nreturn run\n",
        ),
        ("rebound.lua", "local b = require(\"a.b\")\nb = { f = print }\n\nlocal function run()\n  return b.f()\nend\n\nreturn run\n"),
        ("chain.lua", "local b = require(\"a.b\")\n\nlocal function run(t)\n  return b.sub.f() + t.f() + g.f()\nend\n\nreturn run\n"),
    ]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), [
        "Established a/b.lua#M:m — Call M.f@8:12",
        "NameOnly chain.lua#run — Call b.sub.f@4:16 (unwritten_receiver_type), Call t.f@4:24 (unwritten_receiver_type), Call g.f@4:32 (unwritten_receiver_type)",
        "NameOnly rebound.lua#run — Call b.f@5:12 (unmodeled_scope_rule)",
        "NameOnly shadow.lua#run — Call b.f@5:12 (unwritten_receiver_type)",
    ]);
}

#[test]
fn lua_mutation_through_an_alias_limits_every_use() {
    let repo = module(&[("use.lua", USE), ("patch.lua", "local b = require(\"a.b\")\nb.f = function() return 0 end\n")]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), [
        "Established a/b.lua#M:m — Call M.f@8:12",
        "NameOnly use.lua#run — Call b.f@4:12 (unmodeled_scope_rule)",
    ]);
}

#[test]
fn lua_dynamic_and_shadowed_require_are_dynamic() {
    let repo = module(&[
        ("computed.lua", "local name = \"a.b\"\nlocal b = require(name)\n\nlocal function run()\n  return b.f()\nend\n\nreturn run\n"),
        ("protected.lua", "local ok, b = pcall(require, \"a.b\")\n\nlocal function run()\n  return b.f()\nend\n\nreturn run\n"),
        (
            "shadowed.lua",
            "local require = function(name) return {} end\nlocal b = require(\"a.b\")\n\nlocal function run()\n  return b.f()\nend\n\nreturn run\n",
        ),
    ]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), [
        "Established a/b.lua#M:m — Call M.f@8:12",
        "NameOnly computed.lua#run — Call b.f@5:12 (dynamic_import)",
        "NameOnly protected.lua#run — Call b.f@4:12 (dynamic_import)",
        "NameOnly shadowed.lua#run — Call b.f@5:12 (dynamic_import)",
    ]);
}

#[test]
fn lua_loader_state_edits_are_dynamic() {
    let repo = module(&[("use.lua", USE), ("main.lua", "package.path = \"./vendor/?.lua;\" .. package.path\n")]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), [
        "Established a/b.lua#M:m — Call M.f@8:12",
        "NameOnly use.lua#run — Call b.f@4:12 (dynamic_import)",
    ]);
}

#[test]
fn lua_conditional_require_is_conditional() {
    let repo = module(&[
        ("guarded.lua", "local b = USE_B and require(\"a.b\")\n\nlocal function run()\n  return b.f()\nend\n\nreturn run\n"),
        ("late.lua", "local b\nif USE_B then\n  b = require(\"a.b\")\nend\n\nlocal function run()\n  return b.f()\nend\n\nreturn run\n"),
    ]);
    edit_f(&repo);
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), [
        "Established a/b.lua#M:m — Call M.f@8:12",
        "NameOnly guarded.lua#run — Call b.f@4:12 (conditional_declaration)",
        "NameOnly late.lua#run — Call b.f@7:12 (unmodeled_scope_rule)",
    ]);
}

#[test]
fn lua_module_tables_that_escape_or_change_are_limited() {
    let repo = Repo::committed(&[
        ("a/meta.lua", "local Meta = {}\n\nfunction Meta.f()\n  return 1\nend\n\nsetmetatable(Meta, { __index = _G })\nreturn Meta\n"),
        ("a/late.lua", "local Late = {}\n\nfunction Late.f()\n  return 1\nend\n\nfunction Late.init()\n  Late.f = print\nend\n\nreturn Late\n"),
        ("a/fn.lua", "local Fn = {}\nfunction Fn.f()\n  return 1\nend\n\nreturn function() return Fn end\n"),
        (
            "use.lua",
            "local meta = require(\"a.meta\")\nlocal late = require(\"a.late\")\nlocal fn = require(\"a.fn\")\n\nlocal function run()\n  return meta.f() + late.f() + fn.f()\nend\n\nreturn run\n",
        ),
    ]);
    for path in ["a/meta.lua", "a/late.lua", "a/fn.lua"] {
        repo.edit(path, "return 1", "return 2");
    }
    let report = run(repo.path());
    // A table handed to `setmetatable` and a field written in a function are
    // the re-export report's own limits; a chunk returning anything but its
    // table proves no member. Each seed is named `f`, so each lists all three.
    let sites = "NameOnly use.lua#run — Call meta.f@6:15 (dynamic_import), Call late.f@6:26 (unmodeled_scope_rule), Call fn.f@6:35 (unsupported_form)";
    for seed in ["Meta.f", "Late.f", "Fn.f"] {
        assert_eq!(dependents(&report, seed), [sites], "{seed}");
    }
}

#[test]
fn lua_removed_member_still_required_is_dangling() {
    let repo = module(&[("use.lua", USE)]);
    repo.edit("a/b.lua", "function M.f()\n  return 1\nend\n", "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), [
        "Established dangling a/b.lua#M:m — Call M.f@5:12",
        "Resolved dangling use.lua#run — Call b.f@4:12",
    ]);
}

#[test]
fn lua_deleted_module_is_dangling() {
    let repo = module(&[("use.lua", USE)]);
    repo.remove("a/b.lua");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), ["Resolved dangling use.lua#run — Call b.f@4:12"]);
}

/// `use.lua` reaches `M.f` through the returned-module forwarder
/// `a/fwd.lua`; `a/b.lua` is deleted.
fn forwarded() -> Repo {
    let repo = module(&[
        ("a/fwd.lua", "return require(\"a.b\")\n"),
        ("use.lua", "local b = require(\"a.fwd\")\n\nlocal function run()\n  return b.f()\nend\n\nreturn run\n"),
    ]);
    repo.remove("a/b.lua");
    repo
}

#[test]
fn lua_deleted_forwarder_route_is_dangling() {
    let repo = forwarded();
    repo.remove("a/fwd.lua");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), ["Resolved dangling use.lua#run — Call b.f@4:12"]);
}

#[test]
fn lua_unreadable_forwarder_proves_no_dangling_use() {
    let repo = forwarded();
    repo.unreadable("a/fwd.lua");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "M.f"), ["NameOnly use.lua#run — Call b.f@4:12 (incomplete_sources)"]);
    assert_eq!(inaccessible(&report), ["a/fwd.lua"]);
}
