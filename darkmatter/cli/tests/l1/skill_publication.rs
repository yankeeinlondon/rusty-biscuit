//! The real `_publish_use_skills` recipe, publishing outside the checkout it
//! reads: a link to a file installed with the skill must reach the installed
//! copy, because the repository root composition spells it from is not there.

// The recipe runs the same Bash on Windows, but only with Git Bash's tools on
// `PATH`, which a native fixture cannot assume.
#![cfg(unix)]

use crate::common::CliProcessFixture;

use std::process::Command;

#[test]
fn a_published_skills_links_reach_the_files_installed_beside_it() {
    let fixture = CliProcessFixture::named("a_published_skills_links_reach_the_files_installed_beside_it");
    assert!(fixture.initialize_repository(), "git is available");

    // The recipe calls `just`, `git`, and `python3`; `just` is a Cargo or Homebrew
    // install on most hosts, hence the host `PATH`. Its home is the fixture's,
    // so nothing can reach this host's installed skills.
    let md = fixture.command_builder().host_path().build_std();
    let recipes = biscuit_test_harness::manifest_dir!().parent().unwrap().parent().unwrap().join("just/skills.just");
    let links = biscuit_test_harness::manifest_dir!().parent().unwrap().parent().unwrap().join("scripts/skill_links.py");
    assert!(links.is_file(), "the recipe runs {}", links.display());
    let justfile = fixture.write_file(
        "cwd/area/justfile",
        &format!(
            "set positional-arguments\nset allow-duplicate-recipes\nimport '{}'\nGREEN := ''\nRESET := ''\n\
             _repo_md:\n    @echo '{}'\n",
            recipes.display(),
            md.get_program().display(),
        ),
    );

    let skills = "cwd/area/docs/use-skills";
    let passage = "See [the part](../use-skills/use-a/ref.md#part).\n";
    fixture.write_file("cwd/area/docs/topics/passage.md", passage);
    fixture.write_file(
        format!("{skills}/use-a/SKILL.md"),
        "---\nname: use-a\n---\n# A\n\n[ref](ref.md#part) [spaced](<a b.md>) <a href=\"ref.md\">html</a>\n\n\
         ```md\n[example](ref.md#part)\n```\n\n::file ../../topics/passage.md\n",
    );
    for name in ["ref.md", "a b.md"] {
        fixture.write_file(format!("{skills}/use-a/{name}"), "# Ref\n\n## Part\n");
    }
    fixture.write_file(format!("{skills}/use-a/sub/deep/page.md"), "[up](../../ref.md#part) [beside](next.md)\n");
    fixture.write_file(format!("{skills}/use-a/sub/deep/next.md"), "# Next\n");
    fixture.write_file(
        format!("{skills}/use-b/SKILL.md"),
        "---\nname: use-b\n---\n[ref](ref.md) [repository](../../topics/passage.md)\n",
    );
    fixture.write_file(format!("{skills}/use-b/ref.md"), "# Ref\n");

    let dest = fixture.workspace_path().join("installed");
    let mut publish = Command::new("just");
    for (name, value) in md.get_envs() {
        match value {
            Some(value) => publish.env(name, value),
            None => publish.env_remove(name),
        };
    }
    let output = publish
        .arg("--justfile")
        .arg(&justfile)
        .arg("_publish_use_skills")
        .arg(&dest)
        .output()
        .expect("just is available");
    assert!(output.status.success(), "publication: {}", String::from_utf8_lossy(&output.stderr));

    let published = |path: &str| std::fs::read_to_string(dest.join(path)).expect(path);
    let entry = published("use-a/SKILL.md");
    for expected in [
        "[ref](ref.md#part)",
        "[spaced](<a b.md>)",
        "<a href=\"ref.md\">",
        // A code example, and a link that arrived from an included passage.
        "```md\n[example](ref.md#part)\n```",
        "[the part](ref.md#part)",
    ] {
        assert!(entry.contains(expected), "{expected} in {entry}");
    }
    assert_eq!(published("use-a/sub/deep/page.md").trim_end(), "[up](../../ref.md#part) [beside](next.md)");
    let second = published("use-b/SKILL.md");
    let repository = "https://github.com/yankeeinlondon/rusty-biscuit/blob/main/area/docs/topics/passage.md";
    assert!(second.contains(&format!("[ref](ref.md) [repository]({repository})")), "{second}");

    for page in ["use-a/SKILL.md", "use-a/sub/deep/page.md"] {
        // Launched from the installation: the fixture repository would
        // resolve a repository-root spelling and hide a broken link.
        let output = fixture
            .command_builder()
            .ambient_context(&dest)
            .build()
            .args(["validate", "refs", page])
            .output()
            .unwrap();
        assert!(output.status.success(), "{page}: {}", String::from_utf8_lossy(&output.stdout));
    }
}
