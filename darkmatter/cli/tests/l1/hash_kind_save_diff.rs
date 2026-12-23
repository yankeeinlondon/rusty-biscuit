use crate::common;

use common::CliProcessFixture;
use predicates::prelude::*;

// =============================================================================
//                     HASH KIND / SAVE / DIFF TESTS
// =============================================================================

#[test]
fn test_hash_kind_structured_outputs_four_parts() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-kind-structured-outputs-four-parts",
    );
    fixture
        .command()
        .args(["hash", "--kind", "structured", "-"])
        .write_stdin("---\ntitle: Test\n---\n# Hello\n\nWorld")
        .assert()
        .success()
        .stdout(
            predicate::str::is_match(r"^[0-9a-f]{16}-[0-9a-f]{16}-[0-9a-f]{16}-[0-9a-f]{16}\n$")
                .unwrap(),
        );
}

#[test]
fn test_hash_kind_structured_strict_outputs_four_parts() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-kind-structured-strict-outputs-four-parts",
    );
    fixture
        .command()
        .args(["hash", "--kind", "structured", "--strict", "-"])
        .write_stdin("---\nbeta: 1\nalpha: 2\n---\n# Hello\n\nWorld")
        .assert()
        .success()
        .stdout(
            predicate::str::is_match(r"^[0-9a-f]{16}-[0-9a-f]{16}-[0-9a-f]{16}-[0-9a-f]{16}\n$")
                .unwrap(),
        );
}

#[test]
fn test_hash_kind_structured_strict_respects_key_order() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-kind-structured-strict-respects-key-order",
    );
    let reordered = |args: &[&str]| {
        let beta_first = fixture
            .command()
            .args(args)
            .write_stdin("---\nbeta: 1\nalpha: 2\n---\n# H\n\nBody.")
            .output()
            .unwrap()
            .stdout;
        let alpha_first = fixture
            .command()
            .args(args)
            .write_stdin("---\nalpha: 2\nbeta: 1\n---\n# H\n\nBody.")
            .output()
            .unwrap()
            .stdout;
        (beta_first, alpha_first)
    };

    // Strict preserves key order, so reordering keys changes the hash.
    let (strict_beta, strict_alpha) = reordered(&["hash", "--kind", "structured", "--strict", "-"]);
    assert_ne!(strict_beta, strict_alpha, "strict must not reorder keys");

    // Non-strict sorts keys, so reordering is a no-op.
    let (ns_beta, ns_alpha) = reordered(&["hash", "--kind", "structured", "-"]);
    assert_eq!(ns_beta, ns_alpha, "non-strict sorts keys");
}

#[test]
fn test_hash_diff_malformed_stored_hash_exits_one() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-diff-malformed-stored-hash-exits-one",
    );
    // A corrupt stored hash is an operational error, never a content
    // difference.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    std::fs::write(
        &file,
        "---\ntitle: T\nhash: not-a-real-hash-but-two-parts\n---\n# H\n\nBody.\n",
    )
    .unwrap();

    fixture
        .command()
        .arg("hash")
        .arg("--diff")
        .arg(&file)
        .assert()
        .code(1)
        .stderr(predicate::str::is_match(r"(?m)^■ Error: [^\n]+ \(parameters/invalid-value\)$").unwrap())
        .stderr(predicate::str::contains("A hash of kind `simple` has 2 parts joined by `-`, and 7 are stored."));
}

#[test]
fn test_hash_diff_detailed_bad_section_level_exits_one() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-diff-detailed-bad-section-level-exits-one",
    );
    // A stored detailed hash whose section level is outside 1-6 is a malformed
    // baseline (operational error), never a content difference.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    std::fs::write(
        &file,
        concat!(
            "---\n",
            "title: T\n",
            "hash:\n",
            "  kind: detailed\n",
            "  value:\n",
            "    frontmatter:\n",
            "      fm: \"0000000000000001\"\n",
            "      keys: \"0000000000000002\"\n",
            "    preamble: null\n",
            "    sections:\n",
            "      - [9, \"Bad\", \"0000000000000004\"]\n",
            "---\n",
            "# H\n\nBody.\n",
        ),
    )
    .unwrap();

    fixture
        .command()
        .arg("hash")
        .arg("--diff")
        .arg(&file)
        .assert()
        .code(1)
        .stderr(predicate::str::is_match(r"(?m)^■ Error: [^\n]+ \(parameters/invalid-value\)$").unwrap())
        .stderr(predicate::str::contains("`sections[0].level` is 9, and a heading level runs from 1 to 6."));
}

#[test]
fn test_hash_kind_detailed_outputs_nested_yaml() {
    let fixture =
        CliProcessFixture::named("hash-kind-save-diff-test-hash-kind-detailed-outputs-nested-yaml");
    fixture
        .command()
        .args(["hash", "--kind", "detailed", "-"])
        .write_stdin("---\ntitle: Test\n---\n# Hello\n\nWorld")
        .assert()
        .success()
        .stdout(predicate::str::contains("frontmatter:"))
        .stdout(predicate::str::contains("sections:"));
}

#[test]
fn test_hash_kind_detailed_nests_four_spaces() {
    let fixture = CliProcessFixture::named("hash-kind-save-diff-test-hash-kind-detailed-nests-four-spaces");
    let output = fixture
        .command()
        .args(["hash", "--kind", "detailed", "-"])
        .write_stdin("---\ntitle: Test\n---\n# Hello\n\nWorld")
        .output()
        .unwrap();
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap().replace("\r\n", "\n");
    assert!(stdout.contains("\nsections:\n    - "), "{stdout}");
    let parsed: serde_json::Value = biscuit_file::serde_yaml_ng::from_str(&stdout).unwrap();
    let section = &parsed["sections"][0];
    assert_eq!((section[0].as_u64(), section[1].as_str()), (Some(1), Some("Hello")), "{parsed}");
}

#[test]
fn test_hash_kind_fm_matches_frontmatter_flag() {
    let fixture =
        CliProcessFixture::named("hash-kind-save-diff-test-hash-kind-fm-matches-frontmatter-flag");
    let input = "---\ntitle: Hello\n---\n# Content";
    let by_kind = fixture
        .command()
        .args(["hash", "--kind", "fm", "-"])
        .write_stdin(input)
        .output()
        .unwrap();
    let by_flag = fixture
        .command()
        .args(["hash", "--frontmatter", "-"])
        .write_stdin(input)
        .output()
        .unwrap();
    assert_eq!(by_kind.stdout, by_flag.stdout);
}

#[test]
fn test_hash_kind_conflicts_with_body() {
    let fixture =
        CliProcessFixture::named("hash-kind-save-diff-test-hash-kind-conflicts-with-body");
    fixture
        .command()
        .args(["hash", "--kind", "fm", "--body", "-"])
        .write_stdin("# H")
        .assert()
        .failure();
}

#[test]
fn test_hash_save_and_diff_conflict() {
    let fixture = CliProcessFixture::named("hash-kind-save-diff-test-hash-save-and-diff-conflict");
    fixture
        .command()
        .args(["hash", "--save", "--diff", "-"])
        .write_stdin("# H")
        .assert()
        .failure();
}

#[test]
fn test_hash_env_property_override() {
    let fixture = CliProcessFixture::named("hash-kind-save-diff-test-hash-env-property-override");
    // HASH_PROPERTY changes which frontmatter key the hash is written to.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    std::fs::write(&file, "---\ntitle: T\n---\n# H\n\nBody.\n").unwrap();

    fixture
        .command_builder()
        .application_input("HASH_PROPERTY", "fingerprint")
        .build()
        .arg("hash")
        .arg("--save")
        .arg(&file)
        .assert()
        .success();

    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("fingerprint:"), "got:\n{written}");
    assert!(!written.contains("\nhash:"), "got:\n{written}");
}

#[test]
fn test_hash_ignore_properties_excludes_key() {
    let fixture =
        CliProcessFixture::named("hash-kind-save-diff-test-hash-ignore-properties-excludes-key");
    // A document differing only in an ignored property hashes identically.
    let with_draft = fixture
        .command_builder()
        .application_input("HASH_IGNORE_PROPERTIES", "draft")
        .build()
        .args(["hash", "--frontmatter", "-"])
        .write_stdin("---\ntitle: T\ndraft: true\n---\n# H")
        .output()
        .unwrap();
    let without_draft = fixture
        .command_builder()
        .application_input("HASH_IGNORE_PROPERTIES", "draft")
        .build()
        .args(["hash", "--frontmatter", "-"])
        .write_stdin("---\ntitle: T\n---\n# H")
        .output()
        .unwrap();
    assert_eq!(with_draft.stdout, without_draft.stdout);
}

#[test]
fn test_hash_save_writes_baseline_and_exits_zero() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-writes-baseline-and-exits-zero",
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    std::fs::write(&file, "---\ntitle: T\n---\n# H\n\nBody.\n").unwrap();

    fixture
        .command()
        .arg("hash")
        .arg("--save")
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::contains("baseline"));

    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("hash:"), "got:\n{written}");
}

#[test]
fn test_hash_save_preserves_raw_frontmatter_and_is_idempotent() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-preserves-raw-frontmatter-and-is-idempotent",
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    let source = concat!(
        "---\r\n",
        "title: T # keep\r\n",
        "prompt: |-\r\n",
        "    Keep trailing space  \r\n",
        "\r\n",
        "    Keep indentation.\r\n",
        "---\r\n",
        "# H\r\n\r\nBody.\r\n"
    );
    std::fs::write(&file, source).unwrap();

    fixture
        .command()
        .arg("hash")
        .arg("--save")
        .arg(&file)
        .assert()
        .success();
    let first = std::fs::read_to_string(&file).unwrap();
    assert!(first.contains("title: T # keep\r\nprompt: |-\r\n    Keep trailing space  \r\n"));
    assert!(first.ends_with("---\r\n# H\r\n\r\nBody.\r\n"));

    fixture
        .command()
        .arg("hash")
        .arg("--save")
        .arg(&file)
        .assert()
        .success();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), first);
    fixture
        .command()
        .arg("hash")
        .arg("--diff")
        .arg(&file)
        .assert()
        .success();
}

#[test]
fn test_hash_save_failure_does_not_modify_flow_mapping() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-failure-does-not-modify-flow-mapping",
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    let source = "---\n{title: T}\n---\nBody.\n";
    std::fs::write(&file, source).unwrap();

    fixture
        .command()
        .arg("hash")
        .arg("--save")
        .arg(&file)
        .assert()
        .failure();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
}

#[test]
fn test_hash_save_refuses_anchored_last_updated_without_writing() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-refuses-anchored-last-updated-without-writing",
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    // The stale stored hash makes the save bump `last_updated`.
    let source = concat!(
        "---\n",
        "hash: aaaa111111111111-bbbb222222222222\n",
        "last_updated: &lu 2026-01-01\n",
        "reviewed: *lu\n",
        "---\n",
        "Changed body.\n"
    );
    std::fs::write(&file, source).unwrap();

    fixture
        .command()
        .arg("hash")
        .arg("--save")
        .arg(&file)
        .assert()
        .failure()
        .stderr(predicate::str::contains("last_updated"));
    assert_eq!(std::fs::read(&file).unwrap(), source.as_bytes());
}

#[test]
fn test_hash_save_stamps_a_date_above_an_indented_comment_byte_for_byte() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-stamps-a-date-above-an-indented-comment",
    );
    const STALE: &str = "aaaa111111111111-bbbb222222222222";
    // `{date}` is the authored date slot; the stale stored hash makes the
    // save bump it.
    let shapes = [
        ("scalar", "last_updated: 2026-01-01", "last_updated: {date}"),
        ("empty", "last_updated:", "last_updated: {date}"),
    ];
    let document = |date_line: &str, hash: &str, newline: &str| {
        [
            "---",
            &format!("hash: {hash}"),
            date_line,
            "  # set this when the body changes",
            "author: A",
            "---",
            "Changed body",
            "",
        ]
        .join(newline)
    };

    for newline in ["\n", "\r\n", "\r"] {
        for (name, authored, stamped) in shapes {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join("doc.md");
            let source = document(authored, STALE, newline);
            std::fs::write(&file, &source).unwrap();

            let before = chrono::Utc::now().format("%Y-%m-%d").to_string();
            fixture
                .command()
                .arg("hash")
                .arg("--save")
                .arg(&file)
                .assert()
                .success();
            let after = chrono::Utc::now().format("%Y-%m-%d").to_string();

            let written = std::fs::read_to_string(&file).unwrap();
            let hash = written
                .split(newline)
                .find_map(|line| line.strip_prefix("hash: "))
                .unwrap_or_else(|| panic!("{name} {newline:?}: no hash line in {written:?}"));
            assert_ne!(hash, STALE, "{name} {newline:?}");
            let expected: Vec<String> = [&before, &after]
                .into_iter()
                .map(|today| document(&stamped.replace("{date}", today), hash, newline))
                .collect();
            assert!(
                expected.contains(&written),
                "{name} {newline:?}: wrote {written:?}, expected {:?}",
                expected[0]
            );
            fixture
                .command()
                .arg("hash")
                .arg("--diff")
                .arg(&file)
                .assert()
                .success();
        }
    }
}

#[test]
fn test_hash_save_keeps_the_comment_after_a_quote_inside_a_plain_date() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-keeps-the-comment-after-a-quote-inside-a-plain-date",
    );
    const STALE: &str = "aaaa111111111111-bbbb222222222222";
    // `{date}` is the value placeholder; the stale stored hash makes the save bump it.
    let layouts: [&[&str]; 2] = [
        &["last_updated: {date}   # keep this explanation"],
        &["last_updated:", "  {date}   # keep this explanation"],
    ];
    let document = |date_lines: &[&str], date: &str, hash: &str, newline: &str| {
        let mut lines = vec!["---".to_string(), format!("hash: {hash}")];
        lines.extend(date_lines.iter().map(|line| line.replace("{date}", date)));
        lines.extend(["author: A", "---", "Changed body", ""].map(String::from));
        lines.join(newline)
    };

    for newline in ["\n", "\r\n", "\r"] {
        for authored in ["yesterday's date", "unknown \"date"] {
            for date_lines in layouts {
                let dir = tempfile::tempdir().unwrap();
                let file = dir.path().join("doc.md");
                std::fs::write(&file, document(date_lines, authored, STALE, newline)).unwrap();

                let before = chrono::Utc::now().format("%Y-%m-%d").to_string();
                fixture
                    .command()
                    .arg("hash")
                    .arg("--save")
                    .arg(&file)
                    .assert()
                    .success();
                let after = chrono::Utc::now().format("%Y-%m-%d").to_string();

                let written = std::fs::read_to_string(&file).unwrap();
                let hash = written
                    .split(newline)
                    .find_map(|line| line.strip_prefix("hash: "))
                    .unwrap_or_else(|| panic!("{authored:?} {newline:?}: no hash in {written:?}"));
                assert_ne!(hash, STALE, "{authored:?} {newline:?}");
                let expected: Vec<String> = [&before, &after]
                    .into_iter()
                    .map(|today| document(date_lines, today, hash, newline))
                    .collect();
                assert!(
                    expected.contains(&written),
                    "{authored:?} {date_lines:?} {newline:?}: wrote {written:?}, expected {:?}",
                    expected[0]
                );
            }
        }
    }
}

/// A `:` inside a plain top-level key (`a:b`, `hash:x`) is part of the key,
/// so it neither duplicates `a` nor shadows the managed `hash`, and a quote
/// after a content colon in a flow value stays content.
#[test]
fn test_hash_save_reads_a_content_colon_as_part_of_a_plain_key() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-reads-a-content-colon-as-part-of-a-plain-key",
    );
    const STALE: &str = "aaaa111111111111-bbbb222222222222";
    let document = |date: &str, hash: &str, newline: &str| {
        [
            "---",
            "a:b: one",
            "a: two",
            "a:'c: [a:'b, c:\"d, 'v']",
            "hash:x: keep",
            &format!("hash: {hash}"),
            &format!("last_updated: {date}"),
            "---",
            "Changed body",
            "",
        ]
        .join(newline)
    };

    for newline in ["\n", "\r\n"] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("doc.md");
        std::fs::write(&file, document("2020-01-01", STALE, newline)).unwrap();

        let before = chrono::Utc::now().format("%Y-%m-%d").to_string();
        fixture.command().arg("hash").arg("--save").arg(&file).assert().success();
        let after = chrono::Utc::now().format("%Y-%m-%d").to_string();

        let written = std::fs::read_to_string(&file).unwrap();
        let hash = written
            .split(newline)
            .find_map(|line| line.strip_prefix("hash: "))
            .unwrap_or_else(|| panic!("{newline:?}: no hash in {written:?}"));
        assert_ne!(hash, STALE, "{newline:?}");
        let expected: Vec<String> =
            [&before, &after].into_iter().map(|today| document(today, hash, newline)).collect();
        assert!(expected.contains(&written), "{newline:?}: wrote {written:?}");

        fixture.command().arg("hash").arg("--save").arg(&file).assert().success();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), written, "{newline:?}: second save");
    }
}

#[test]
fn test_hash_save_first_baseline_leaves_an_empty_date_above_an_indented_comment() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-first-baseline-leaves-an-empty-date",
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    let source = "---\r\nlast_updated:\r\n  # set this when the body changes\r\nauthor: A\r\n---\r\nBody\r\n";
    std::fs::write(&file, source).unwrap();

    fixture
        .command()
        .arg("hash")
        .arg("--save")
        .arg(&file)
        .assert()
        .success();
    let written = std::fs::read_to_string(&file).unwrap();
    let (frontmatter, hash_line) = written
        .rsplit_once("hash: ")
        .unwrap_or_else(|| panic!("no hash line in {written:?}"));
    assert_eq!(
        frontmatter,
        "---\r\nlast_updated:\r\n  # set this when the body changes\r\nauthor: A\r\n"
    );
    assert!(hash_line.ends_with("\r\n---\r\nBody\r\n"), "{written:?}");
}

#[test]
fn test_hash_save_refuses_a_hash_edit_that_repoints_a_reused_anchor_without_writing() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-refuses-a-hash-edit-that-repoints-a-reused-anchor",
    );
    // `mirror` resolves to the anchor on the managed hash; replacing that node
    // would leave it resolving to `earlier`'s declaration instead.
    let cases: [(&str, Option<&str>, &str); 3] = [
        (
            "simple",
            None,
            concat!(
                "---\n",
                "earlier: &h before\n",
                "hash: &h aaaa111111111111-bbbb222222222222\n",
                "mirror: *h\n",
                "last_updated: 2026-01-01\n",
                "---\n",
                "Changed body.\n"
            ),
        ),
        (
            "structured",
            None,
            concat!(
                "---\n",
                "earlier: &h before\n",
                "hash:\n",
                "  kind: structured\n",
                "  value: &h a000000000000000-b000000000000000-c000000000000000-d000000000000000\n",
                "mirror: *h\n",
                "---\n",
                "Changed body.\n"
            ),
        ),
        (
            "quoted custom property",
            Some("fingerprint"),
            concat!(
                "---\n",
                "earlier: &h before\n",
                "'fingerprint': &h aaaa111111111111-bbbb222222222222\n",
                "mirror: *h\n",
                "---\n",
                "Changed body.\n"
            ),
        ),
    ];

    for (name, property, source) in cases {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("doc.md");
        std::fs::write(&file, source).unwrap();

        let mut builder = fixture.command_builder();
        if let Some(property) = property {
            builder = builder.application_input("HASH_PROPERTY", property);
        }
        builder
            .build()
            .arg("hash")
            .arg("--save")
            .arg(&file)
            .assert()
            .failure()
            .stderr(predicate::str::contains("mirror"));
        assert_eq!(
            std::fs::read(&file).unwrap(),
            source.as_bytes(),
            "{name}: the refused save changed the file"
        );
    }
}

#[test]
fn test_hash_save_honors_quoted_custom_property() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-honors-quoted-custom-property",
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    let source = concat!(
        "---\n",
        "title: T # keep\n",
        "'fingerprint': aaaa111111111111-bbbb222222222222\n",
        "---\n",
        "Changed body.\n"
    );
    std::fs::write(&file, source).unwrap();

    fixture
        .command_builder()
        .application_input("HASH_PROPERTY", "fingerprint")
        .build()
        .arg("hash")
        .arg("--save")
        .arg(&file)
        .assert()
        .success();
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("title: T # keep\n'fingerprint': "));
    assert!(!written.contains("\nhash:"));
    fixture
        .command_builder()
        .application_input("HASH_PROPERTY", "fingerprint")
        .build()
        .arg("hash")
        .arg("--diff")
        .arg(&file)
        .assert()
        .success();
}

#[test]
fn test_hash_save_detailed_value_preserves_authored_neighbors() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-detailed-value-preserves-authored-neighbors",
    );
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    let source = "---\ntitle: T # keep\n---\n# Heading\n\nBody.\n";
    std::fs::write(&file, source).unwrap();

    fixture
        .command()
        .args(["hash", "--kind", "detailed", "--save"])
        .arg(&file)
        .assert()
        .success();
    let written = std::fs::read_to_string(&file).unwrap();
    assert!(written.contains("title: T # keep\nhash:\n    kind: detailed\n"));
    assert!(written.ends_with("---\n# Heading\n\nBody.\n"));
    fixture
        .command()
        .arg("hash")
        .arg("--diff")
        .arg(&file)
        .assert()
        .success();
}

#[test]
fn test_hash_save_requires_file_not_stdin() {
    let fixture =
        CliProcessFixture::named("hash-kind-save-diff-test-hash-save-requires-file-not-stdin");
    fixture
        .command()
        .args(["hash", "--save", "-"])
        .write_stdin("# H")
        .assert()
        .failure();
}

#[test]
fn test_hash_diff_no_stored_hash_exits_one() {
    let fixture =
        CliProcessFixture::named("hash-kind-save-diff-test-hash-diff-no-stored-hash-exits-two");
    fixture
        .command()
        .args(["hash", "--diff", "-"])
        .write_stdin("---\ntitle: T\n---\n# H\n\nBody.")
        .assert()
        .code(1)
        .stdout(predicate::str::contains(
            "No stored hash to compare against",
        ));
}

#[test]
fn test_hash_diff_unchanged_exits_zero() {
    let fixture =
        CliProcessFixture::named("hash-kind-save-diff-test-hash-diff-unchanged-exits-zero");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    std::fs::write(&file, "---\ntitle: T\n---\n# H\n\nBody.\n").unwrap();

    // Establish a baseline, then diff against it without any edit.
    fixture
        .command()
        .arg("hash")
        .arg("--save")
        .arg(&file)
        .assert()
        .success();

    fixture
        .command()
        .arg("hash")
        .arg("--diff")
        .arg(&file)
        .assert()
        .success()
        .stdout(predicate::str::contains("No semantic changes detected"));
}

#[test]
fn test_hash_diff_changed_exits_one() {
    let fixture = CliProcessFixture::named("hash-kind-save-diff-test-hash-diff-changed-exits-two");
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    std::fs::write(&file, "---\ntitle: T\n---\n# H\n\nBody.\n").unwrap();

    fixture
        .command()
        .arg("hash")
        .arg("--save")
        .arg(&file)
        .assert()
        .success();

    // Edit the body, leaving the stored hash in place.
    let stored = std::fs::read_to_string(&file).unwrap();
    let edited = stored.replace("Body.", "Different body.");
    std::fs::write(&file, edited).unwrap();

    fixture
        .command()
        .arg("hash")
        .arg("--diff")
        .arg(&file)
        .assert()
        .code(1);
}

#[test]
fn test_hash_save_preservation_matrix_covers_representations_and_newlines() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-preservation-matrix-covers-representations-and-newlines",
    );
    struct Case {
        name: &'static str,
        kind: Option<&'static str>,
        property: &'static str,
        authored_key: &'static str,
        old_node: &'static str,
    }

    let cases = [
        Case {
            name: "simple",
            kind: None,
            property: "hash",
            authored_key: "hash",
            old_node: "hash: 0000000000000000-0000000000000000",
        },
        Case {
            name: "structured",
            kind: Some("structured"),
            property: "hash",
            authored_key: "hash",
            old_node: concat!(
                "hash:\n",
                "  kind: structured\n",
                "  value: 0000000000000000-0000000000000000-0000000000000000-0000000000000000"
            ),
        },
        Case {
            name: "detailed",
            kind: Some("detailed"),
            property: "hash",
            authored_key: "hash",
            old_node: concat!(
                "hash:\n",
                "  kind: detailed\n",
                "  value:\n",
                "    frontmatter:\n",
                "      fm: '0000000000000000'\n",
                "      keys: '0000000000000000'\n",
                "    preamble: null\n",
                "    sections:\n",
                "      - [1, Heading, '0000000000000000']"
            ),
        },
        Case {
            name: "custom-property",
            kind: None,
            property: "fingerprint",
            authored_key: "fingerprint",
            old_node: "fingerprint: 0000000000000000-0000000000000000",
        },
        Case {
            name: "quoted-key",
            kind: None,
            property: "hash",
            authored_key: "'hash'",
            old_node: "'hash': 0000000000000000-0000000000000000",
        },
    ];

    for newline in ["\n", "\r\n"] {
        for case in &cases {
            let dir = tempfile::tempdir().unwrap();
            let file = dir.path().join(format!("{}-doc.md", case.name));
            let prefix = [
                "---",
                "title: Kept # authored",
                "prompt: |-",
                "    First line  ",
                "",
                "    Second line.",
            ]
            .join(newline)
                + newline;
            let old_node = case.old_node.replace('\n', newline);
            let suffix = [
                "# boundary comment",
                "author: A",
                "---",
                "# Heading",
                "",
                "Body with trailing spaces.  ",
                "",
            ]
            .join(newline);
            let source = format!(
                "{prefix}{old_node}{newline}last_updated: '2026-01-01' # managed{newline}{suffix}"
            );
            std::fs::write(&file, source).unwrap();

            let mut save_builder = fixture.command_builder();
            if case.property != "hash" {
                save_builder = save_builder.application_input("HASH_PROPERTY", case.property);
            }
            let mut save = save_builder.build();
            save.arg("hash");
            if let Some(kind) = case.kind {
                save.args(["--kind", kind]);
            }
            save.arg("--save").arg(&file).assert().success();

            let written = std::fs::read_to_string(&file).unwrap();
            assert!(
                written.starts_with(&prefix),
                "{} {newline:?} changed the authored prefix:\n{written}",
                case.name
            );
            assert!(
                written.ends_with(&suffix),
                "{} {newline:?} changed the authored suffix:\n{written}",
                case.name
            );
            assert!(
                written.contains(&format!("{}:", case.authored_key)),
                "{} {newline:?} did not preserve the managed key spelling:\n{written}",
                case.name
            );
            if let Some(kind) = case.kind {
                assert!(
                    written.contains(&format!("kind: {kind}")),
                    "{} {newline:?} did not use longhand output:\n{written}",
                    case.name
                );
            }
            if newline == "\r\n" {
                assert!(
                    !written.replace("\r\n", "").contains('\n'),
                    "{} introduced a bare LF into CRLF output:\n{written}",
                    case.name
                );
            }

            let mut diff_builder = fixture.command_builder();
            if case.property != "hash" {
                diff_builder = diff_builder.application_input("HASH_PROPERTY", case.property);
            }
            let mut diff = diff_builder.build();
            diff.arg("hash").arg("--diff").arg(&file).assert().success();
        }
    }
}

#[test]
fn test_hash_save_flow_root_no_write_matrix_covers_newlines() {
    let fixture = CliProcessFixture::named(
        "hash-kind-save-diff-test-hash-save-flow-root-no-write-matrix-covers-newlines",
    );
    for newline in ["\n", "\r\n"] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("flow.md");
        let source = [
            "---",
            "{title: Kept, prompt: \"First line  ",
            "  Second line\", hash: 0000000000000000-0000000000000000}",
            "---",
            "First body line.  ",
            "Second body line.",
            "",
        ]
        .join(newline);
        std::fs::write(&file, &source).unwrap();

        fixture
            .command()
            .arg("hash")
            .arg("--save")
            .arg(&file)
            .assert()
            .failure();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), source);
    }
}
