use release::{Package, changelog::release_section, lockfile::verify};

const LOCKFILE: &str = r#"version = 4

[[package]]
name = "app"
version = "0.1.0"
dependencies = ["dep 2.1.0 (registry+https://example.invalid)"]

[[package]]
name = "dep"
version = "2.1.0"
source = "registry+https://example.invalid"
checksum = "unchanged"

[[package]]
name = "dep"
version = "2.1.0"
source = "git+https://example.invalid/dep.git#01234"
"#;

fn bump() -> Package {
    Package {
        name: "app".into(),
        manifest: "app/Cargo.toml".into(),
        changelog: "app/CHANGELOG.md".into(),
        from: "0.1.0".parse().unwrap(),
        to: "0.1.1".parse().unwrap(),
    }
}

#[test]
fn lockfile_preserves_source_qualified_edges_and_other_fields() {
    let updated = LOCKFILE.replace("version = \"0.1.0\"", "version = \"0.1.1\"");
    verify(LOCKFILE, &updated, &[bump()]).expect("only local package version changed");
    let equivalent = format!("# Generated lockfile\n{}", updated.replace('"', "'"));
    verify(LOCKFILE, &equivalent, &[bump()]).expect("comments and literal strings keep the graph");
    let edge = "dep 2.1.0 (registry+https://example.invalid)";
    let mutations = [
        updated.replace("version = 4", "version = \"4\""),
        updated.replace("version = 4", "version = 0"),
        updated.replace("version = 4", "version = 4\nversion = 4"),
        updated.replace("version = 4\n", ""),
        "version = 4".into(),
        "version = 4\npackage = []".into(),
        "version = 4\npackage = [1]".into(),
        "version = 4\npackage = false".into(),
        updated.replace("name = \"app\"\n", ""),
        updated.replace("name = \"app\"", "name = false"),
        updated.replace("name = \"app\"", "name = \"\""),
        updated.replace("version = \"0.1.1\"", "version = \"invalid\""),
        updated.replace("source = \"registry+https://example.invalid\"", "source = \"\""),
        updated.replace("checksum = \"unchanged\"", "checksum = \"changed\""),
        updated.replace(edge, "dep 2.1.0"),
        updated.replace(edge, "unknown"),
        updated.replace(edge, ""),
        updated.replace(&format!("\"{edge}\""), &format!("\"{edge}\", \"{edge}\"")),
        updated.replace("dependencies = [", "dependencies = [7, "),
        updated.replace(&format!("dependencies = [\"{edge}\"]"), "dependencies = []"),
        updated.replace(&format!("dependencies = [\"{edge}\"]"), "dependencies = [7]"),
        updated.replace(&format!("dependencies = [\"{edge}\"]"), "dependencies = true"),
        format!("{updated}\nnot valid toml"),
    ];
    for mutated in mutations {
        assert_ne!(updated, mutated, "the fixture must contain the field being changed");
        let verdict = verify(LOCKFILE, &mutated, &[bump()]).expect_err("a malformed or changed graph cannot qualify");
        assert_eq!(verdict.path, "Cargo.lock");
        assert_eq!(verdict.code, "lockfile-change");
    }
}

#[test]
fn changelog_section_offsets_survive_crlf_and_multibyte_notes() {
    let notes = "# Changelog\r\n\r\n## [Unreleased]\r\n\r\nPending\r\n\r\n## [0.1.1] - 2026-11-20\r\n\r\nRésumé.\r\n\r\n## [0.1.0]\r\n\r\nHistory.\r\n";
    let section = release_section(notes, &bump().to).expect("section");
    assert_eq!(notes[section.heading_start..section.heading_end].trim(), "## [0.1.1] - 2026-11-20");
    assert_eq!(notes[section.body_start..section.body_end].trim(), "Résumé.");
}
