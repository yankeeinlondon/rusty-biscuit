//! Bash and Zsh package resolution through `blast_radius`: functions a
//! script brings in with `source`/`.`.

use crate::resolution_support::*;

const LIB: &str = "lib_fn() {\n  echo lib\n}\n";
const USE: &str = "run() {\n  lib_fn arg\n}\n";

/// `path` as written into a script: forward slashes, so a Windows drive
/// path is one shell word.
fn written(path: &std::path::Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// Rewrites `relative` with every `@ROOT@` replaced by the repository root
/// as the temporary directory spells it (which may not be its canonical
/// spelling, and may hold a `~` on Windows, so it is only written quoted),
/// and every `@ID@` by its file identity (safe in an unquoted word).
fn rooted(repo: &Repo, relative: &str, contents: &str) {
    let identity = written(&tree_hugger::file_identity(repo.path()));
    repo.write(relative, contents.replace("@ROOT@", &written(repo.path())).replace("@ID@", &identity));
}

/// Commits the working tree on top of `main`, so scripts holding the
/// absolute root are unchanged against the base.
fn recommit(repo: &Repo) {
    let git = git2::Repository::open(repo.path()).unwrap();
    let mut index = git.index().unwrap();
    index.add_all(["*"], git2::IndexAddOption::DEFAULT, None).unwrap();
    index.write().unwrap();
    let signature = git2::Signature::now("resolution fixture", "fixture@example.com").unwrap();
    let tree = git.find_tree(index.write_tree().unwrap()).unwrap();
    let parent = git.head().unwrap().peel_to_commit().unwrap();
    git.commit(Some("HEAD"), &signature, &signature, "rooted", &tree, &[&parent]).unwrap();
}

/// A repository holding `lib.sh` plus `scripts`, whose `@ROOT@` is the
/// repository root, committed.
fn scripts(lib: (&str, &str), scripts: &[(&str, &str)]) -> Repo {
    let mut files = vec![lib];
    files.extend(scripts.iter().map(|(path, _)| (*path, "")));
    let repo = Repo::committed(&files);
    for (path, contents) in scripts {
        rooted(&repo, path, contents);
    }
    recommit(&repo);
    repo
}

fn edit_lib(repo: &Repo, path: &str) {
    repo.edit(path, "echo lib", "echo changed");
}

#[test]
fn bash_absolute_source_resolves_commands() {
    let repo = scripts(("lib.sh", LIB), &[("main.sh", &format!("#!/bin/bash\nsource \"@ROOT@/lib.sh\"\n{USE}lib_fn\n"))]);
    edit_lib(&repo, "lib.sh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), [
        "Resolved main.sh#[1:7] — Call lib_fn@6:1",
        "Resolved main.sh#run — Call lib_fn@4:3",
    ]);
    assert_eq!(route(&report, "lib_fn", "main.sh", "run"), ["Import main.sh:2"]);
}

#[test]
fn bash_dot_and_transitive_sources_resolve() {
    let repo = scripts(("lib.sh", LIB), &[
        ("api.sh", ". '@ROOT@/lib.sh'\n"),
        ("main.sh", &format!(". @ID@/api.sh\n{USE}")),
    ]);
    edit_lib(&repo, "lib.sh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), ["Resolved main.sh#run — Call lib_fn@3:3"]);
    assert_eq!(route(&report, "lib_fn", "main.sh", "run"), ["Import main.sh:1", "Import api.sh:1"]);
}

#[test]
fn bash_script_anchor_needs_an_absolute_entry() {
    let anchored = format!("source \"${{BASH_SOURCE[0]%/*}}/lib.sh\"\n{USE}");
    let repo = scripts(("bin/lib.sh", LIB), &[
        ("entry.sh", "source \"@ROOT@/bin/tool.sh\"\n"),
        ("bin/tool.sh", &anchored),
        ("bin/other.sh", &anchored),
    ]);
    edit_lib(&repo, "bin/lib.sh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), [
        "Resolved bin/tool.sh#run — Call lib_fn@3:3",
        "NameOnly bin/other.sh#run — Call lib_fn@3:3 (dynamic_import)",
    ]);
    assert_eq!(route(&report, "lib_fn", "bin/tool.sh", "run"), ["Import bin/tool.sh:1"]);
}

#[test]
fn bash_working_directory_and_path_sources_are_dynamic() {
    let repo = scripts(("lib.sh", LIB), &[
        ("cwd.sh", &format!("source ./lib.sh\n{USE}")),
        ("path.sh", &format!(". lib.sh\n{USE}")),
        ("expanded.sh", &format!("source \"$LIB_DIR/lib.sh\"\n{USE}")),
    ]);
    edit_lib(&repo, "lib.sh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), [
        "NameOnly cwd.sh#run — Call lib_fn@3:3 (dynamic_import)",
        "NameOnly expanded.sh#run — Call lib_fn@3:3 (dynamic_import)",
        "NameOnly path.sh#run — Call lib_fn@3:3 (dynamic_import)",
    ]);
}

#[test]
fn bash_order_shadowing_and_redefinition_are_not_proven() {
    let repo = scripts(("lib.sh", LIB), &[
        ("early.sh", &format!("{USE}source \"@ROOT@/lib.sh\"\n")),
        ("shadow.sh", "source \"@ROOT@/lib.sh\"\nlib_fn() {\n  echo mine\n}\nrun() {\n  lib_fn arg\n}\n"),
        ("twice.sh", &format!("source \"@ROOT@/lib.sh\"\nsource \"@ROOT@/other.sh\"\n{USE}")),
        ("other.sh", "lib_fn() {\n  echo other\n}\n"),
    ]);
    edit_lib(&repo, "lib.sh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), [
        "NameOnly early.sh#run — Call lib_fn@2:3 (unsupported_form)",
        "NameOnly shadow.sh#run — Call lib_fn@6:3 (ambiguous_binding)",
        "NameOnly twice.sh#run — Call lib_fn@4:3 (ambiguous_binding)",
    ]);
}

#[test]
fn bash_local_function_is_established_in_its_own_script() {
    let repo = Repo::committed(&[("main.sh", "helper() {\n  echo lib\n}\nrun() {\n  helper\n}\n")]);
    repo.edit("main.sh", "echo lib", "echo changed");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "helper"), ["Established main.sh#run — Call helper@5:3"]);
}

#[test]
fn bash_conditional_sources_are_conditional() {
    let repo = scripts(("lib.sh", LIB), &[
        ("guarded.sh", &format!("if [ -n \"$X\" ]; then\n  source \"@ROOT@/lib.sh\"\nfi\n{USE}")),
        ("listed.sh", &format!("[ -f \"@ROOT@/lib.sh\" ] && source \"@ROOT@/lib.sh\"\n{USE}")),
    ]);
    edit_lib(&repo, "lib.sh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), [
        "NameOnly guarded.sh#run — Call lib_fn@5:3 (conditional_declaration)",
        "NameOnly listed.sh#run — Call lib_fn@3:3 (conditional_declaration)",
    ]);
}

#[test]
fn bash_eval_alias_unset_and_outside_paths_are_limited() {
    let repo = scripts(("lib.sh", LIB), &[
        ("evaled.sh", &format!("source \"@ROOT@/lib.sh\"\neval \"$CODE\"\n{USE}")),
        ("aliased.sh", &format!("source \"@ROOT@/lib.sh\"\nalias lib_fn=true\n{USE}")),
        ("unset.sh", &format!("source \"@ROOT@/lib.sh\"\nunset -f lib_fn\n{USE}")),
        ("outside.sh", &format!("source \"@ROOT@/../elsewhere/lib.sh\"\n{USE}")),
    ]);
    edit_lib(&repo, "lib.sh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), [
        "NameOnly aliased.sh#run — Call lib_fn@4:3 (unsupported_form)",
        "NameOnly evaled.sh#run — Call lib_fn@4:3 (unsupported_form)",
        "NameOnly outside.sh#run — Call lib_fn@3:3 (outside_scope)",
        "NameOnly unset.sh#run — Call lib_fn@4:3 (unmodeled_scope_rule)",
    ]);
}

#[test]
fn bash_environment_functions_are_not_proven() {
    let repo = Repo::committed(&[
        ("main.sh", "helper() {\n  echo lib\n}\nexport -f helper\nbash child.sh\n"),
        ("child.sh", "run() {\n  helper\n}\n"),
    ]);
    repo.edit("main.sh", "echo lib", "echo changed");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "helper"), ["NameOnly child.sh#run — Call helper@2:3 (unsupported_form)"]);
}

#[test]
fn bash_removed_function_still_sourced_is_dangling() {
    let repo = scripts(("lib.sh", LIB), &[("main.sh", &format!("source \"@ROOT@/lib.sh\"\n{USE}"))]);
    repo.edit("lib.sh", LIB, "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), ["Resolved dangling main.sh#run — Call lib_fn@3:3"]);
}

#[test]
fn bash_deleted_sourced_script_is_dangling() {
    let repo = scripts(("lib.sh", LIB), &[("main.sh", &format!("source \"@ROOT@/lib.sh\"\n{USE}"))]);
    repo.remove("lib.sh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), ["Resolved dangling main.sh#run — Call lib_fn@3:3"]);
}

#[test]
fn zsh_absolute_and_anchored_sources_resolve() {
    let repo = scripts(("lib/lib.zsh", LIB), &[
        ("main.zsh", &format!("source \"@ROOT@/lib/lib.zsh\"\n{USE}")),
        ("lib/tool.zsh", &format!("source \"${{${{(%):-%N}}:A:h}}/lib.zsh\"\n{USE}")),
        ("lib/bare.zsh", &format!(". ${{${{(%):-%N}}:A:h}}/lib.zsh\n{USE}")),
    ]);
    edit_lib(&repo, "lib/lib.zsh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), [
        "Resolved lib/bare.zsh#run — Call lib_fn@3:3",
        "Resolved lib/tool.zsh#run — Call lib_fn@3:3",
        "Resolved main.zsh#run — Call lib_fn@3:3",
    ]);
    assert_eq!(route(&report, "lib_fn", "lib/tool.zsh", "run"), ["Import lib/tool.zsh:1"]);
    assert_eq!(route(&report, "lib_fn", "main.zsh", "run"), ["Import main.zsh:1"]);
}

#[test]
fn zsh_sources_a_bash_library() {
    let repo = scripts(("lib.sh", LIB), &[("main.zsh", &format!("source @ID@/lib.sh\n{USE}"))]);
    edit_lib(&repo, "lib.sh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), ["Resolved main.zsh#run — Call lib_fn@3:3"]);
}

#[test]
fn zsh_loaders_and_foreign_anchors_are_dynamic() {
    let repo = scripts(("lib.zsh", LIB), &[
        ("autoload.zsh", &format!("source \"@ROOT@/lib.zsh\"\nautoload -Uz lib_fn\n{USE}")),
        ("fpath.zsh", &format!("fpath+=(@ID@/functions)\nsource \"@ROOT@/lib.zsh\"\n{USE}")),
        ("bash_anchor.zsh", &format!("source \"${{BASH_SOURCE[0]%/*}}/lib.zsh\"\n{USE}")),
        ("cwd.zsh", &format!("source lib.zsh\n{USE}")),
    ]);
    edit_lib(&repo, "lib.zsh");
    let report = run(repo.path());
    // The `autoload` operand is a word, never a proven command.
    assert_eq!(dependents(&report, "lib_fn"), [
        "NameOnly autoload.zsh#[1:6] — Usage lib_fn@2:14 (unsupported_form)",
        "NameOnly autoload.zsh#run — Call lib_fn@4:3 (dynamic_import)",
        "NameOnly bash_anchor.zsh#run — Call lib_fn@3:3 (dynamic_import)",
        "NameOnly cwd.zsh#run — Call lib_fn@3:3 (dynamic_import)",
        "NameOnly fpath.zsh#run — Call lib_fn@4:3 (dynamic_import)",
    ]);
}

#[test]
fn zsh_conditional_eval_and_shadowing_are_limited() {
    let repo = scripts(("lib.zsh", LIB), &[
        ("guarded.zsh", &format!("if [[ -n $X ]]; then\n  . \"@ROOT@/lib.zsh\"\nfi\n{USE}")),
        ("evaled.zsh", &format!("source \"@ROOT@/lib.zsh\"\neval \"$CODE\"\n{USE}")),
        ("shadow.zsh", "source \"@ROOT@/lib.zsh\"\nfunction lib_fn {\n  echo mine\n}\nrun() {\n  lib_fn arg\n}\n"),
        ("early.zsh", &format!("{USE}source \"@ROOT@/lib.zsh\"\n")),
    ]);
    edit_lib(&repo, "lib.zsh");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), [
        "NameOnly early.zsh#run — Call lib_fn@2:3 (unsupported_form)",
        "NameOnly evaled.zsh#run — Call lib_fn@4:3 (unsupported_form)",
        "NameOnly guarded.zsh#run — Call lib_fn@5:3 (conditional_declaration)",
        "NameOnly shadow.zsh#run — Call lib_fn@6:3 (ambiguous_binding)",
    ]);
}

#[test]
fn zsh_removed_function_still_sourced_is_dangling() {
    let repo = scripts(("lib.zsh", LIB), &[("main.zsh", &format!("source \"${{${{(%):-%N}}:A:h}}/lib.zsh\"\n{USE}"))]);
    repo.edit("lib.zsh", LIB, "");
    let report = run(repo.path());
    assert_eq!(dependents(&report, "lib_fn"), ["Resolved dangling main.zsh#run — Call lib_fn@3:3"]);
}

/// `main` sources `mid`, which sources the deleted library; `mid` cannot be
/// read, so no source route is proven.
#[test]
fn unreadable_intermediate_scripts_prove_no_dangling_use() {
    for ext in ["sh", "zsh"] {
        let lib = format!("lib.{ext}");
        let mid = format!("mid.{ext}");
        let main = format!("main.{ext}");
        let repo = scripts((&lib, LIB), &[
            (&mid, &format!("source \"@ROOT@/{lib}\"\n")),
            (&main, &format!("source \"@ROOT@/{mid}\"\n{USE}")),
        ]);
        repo.remove(&lib);
        repo.unreadable(&mid);
        let report = run(repo.path());
        assert_eq!(dependents(&report, "lib_fn"), [format!("NameOnly {main}#run — Call lib_fn@3:3 (incomplete_sources)")], "{ext}");
        assert_eq!(inaccessible(&report), [mid]);
    }
}

#[test]
fn deleted_intermediate_scripts_leave_the_use_dangling() {
    for ext in ["sh", "zsh"] {
        let lib = format!("lib.{ext}");
        let mid = format!("mid.{ext}");
        let main = format!("main.{ext}");
        let repo = scripts((&lib, LIB), &[
            (&mid, &format!("source \"@ROOT@/{lib}\"\n")),
            (&main, &format!("source \"@ROOT@/{mid}\"\n{USE}")),
        ]);
        repo.remove(&lib);
        repo.remove(&mid);
        let report = run(repo.path());
        assert_eq!(dependents(&report, "lib_fn"), [format!("Resolved dangling {main}#run — Call lib_fn@3:3")], "{ext}");
    }
}

/// R4-F1.6, Bash and Zsh: the intermediate script keeps its `source` but
/// parsed with recovery, on either side.
#[test]
fn recovered_intermediate_scripts_prove_no_dangling_use() {
    for ext in ["sh", "zsh"] {
        let lib = format!("lib.{ext}");
        let mid = format!("mid.{ext}");
        let main = format!("main.{ext}");
        assert_damage_withholds_dangling(
            || {
                scripts((&lib, LIB), &[
                    (&mid, &format!("source \"@ROOT@/{lib}\"\n")),
                    (&main, &format!("source \"@ROOT@/{mid}\"\n{USE}")),
                ])
            },
            &mid,
            "writing() {\n",
            |repo| repo.remove(&lib),
            "lib_fn",
            &[format!("NameOnly {main}#run — Call lib_fn@3:3 (incomplete_sources)")],
        );
    }
}
