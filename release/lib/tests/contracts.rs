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

/// A local `dep` beside a same-name registry `dep`, each reached through a
/// version-qualified edge.
const SAME_NAME: &str = r#"version = 4

[[package]]
name = "app"
version = "1.0.0"
dependencies = ["dep 0.1.0", "dep 2.1.0 (registry+https://example.invalid)"]

[[package]]
name = "dep"
version = "0.1.0"

[[package]]
name = "dep"
version = "2.1.0"
source = "registry+https://example.invalid"
checksum = "unchanged"
"#;

fn local_dep() -> Package {
    Package { name: "dep".into(), manifest: "dep/Cargo.toml".into(), changelog: "dep/CHANGELOG.md".into(), ..bump() }
}

#[test]
fn version_qualified_edges_follow_only_the_local_same_name_entry() {
    let updated = SAME_NAME.replace("0.1.0", "0.1.1");
    verify(SAME_NAME, &updated, &[local_dep()]).expect("the local entry and its qualified edge moved together");
    let mutations = [
        // The registry entry moved too, together with its edge.
        updated.replace("2.1.0", "2.2.0"),
        // The edge still names the old local version.
        updated.replace("\"dep 0.1.1\"", "\"dep 0.1.0\""),
        // An unqualified edge cannot choose between the two entries.
        updated.replace("\"dep 0.1.1\"", "\"dep\""),
        // The registry entry's source changed.
        updated.replace("source = \"registry+https://example.invalid\"", "source = \"registry+https://other.invalid\""),
    ];
    for mutated in mutations {
        assert_ne!(updated, mutated, "the fixture must contain the field being changed");
        let violation = verify(SAME_NAME, &mutated, &[local_dep()]).expect_err("only the local substitution may change");
        assert_eq!((violation.path.as_str(), violation.code), ("Cargo.lock", "lockfile-change"), "{mutated}");
    }
}

#[test]
fn bump_needs_its_exact_local_entry_in_both_lockfiles() {
    let updated = SAME_NAME.replace("0.1.0", "0.1.1");
    let absent_before = Package { from: "0.0.9".parse().unwrap(), ..local_dep() };
    let absent_after = Package { to: "0.1.2".parse().unwrap(), ..local_dep() };
    for package in [absent_before, absent_after] {
        let violation = verify(SAME_NAME, &updated, &[package]).expect_err("an unmatched bump cannot qualify");
        assert_eq!(violation.code, "lockfile-change");
    }
}

#[test]
fn release_heading_must_name_the_new_version() {
    let override_notes = "# Changelog\n\n## [0.2.0] - 2026-11-23\n\nOverride.\n\n## [0.1.0]\n\nHistory.\n";
    let section = release_section(override_notes, &"0.2.0".parse().unwrap()).expect("author override");
    assert_eq!(override_notes[section.body_start..section.body_end].trim(), "Override.");
    for (notes, version) in [
        (override_notes, "0.1.1"),
        ("## [v0.1.1]\n\nPrefixed.\n", "0.1.1"),
        ("### [0.1.1]\n\nWrong level.\n", "0.1.1"),
        ("```md\n## [0.1.1]\n```\n\n## [0.1.0]\n\nFenced.\n", "0.1.1"),
        ("## [0.1.1]\n\nOnce.\n\n## [0.1.1]\n\nTwice.\n", "0.1.1"),
        ("No headings at all.\n", "0.1.1"),
    ] {
        assert!(release_section(notes, &version.parse().unwrap()).is_err(), "{notes:?} must not yield {version}");
    }
}
