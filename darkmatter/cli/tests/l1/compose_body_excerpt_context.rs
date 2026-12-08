//! A body finding's placed excerpt shows the authored lines around the
//! offending one, cut from the file that wrote it: never the frontmatter,
//! and never the including document for text a transcluded child wrote.

use serde_json::Value;

use crate::common::CliProcessFixture;

/// One offending body line between two neighbors on each side.
struct BodySite {
    name: &'static str,
    offending: &'static str,
    code: &'static str,
    /// The location link above the excerpt.
    location: &'static str,
    /// Whether the producer proved the byte the caret marks.
    caret: bool,
    status: i32,
}

const EXPRESSION_PARSE: BodySite =
    BodySite { name: "expression-parse", offending: "{{ 1 + }}", code: "expression/malformed", location: "doc.md:6:1", caret: true, status: 1 };
const SUBSTITUTION_WARNING: BodySite = BodySite {
    name: "substitution-warning",
    offending: "{{ missing }}",
    code: "interpolate/undefined-untyped",
    location: "doc.md:6",
    caret: false,
    status: 0,
};
const DIRECTIVE_PARSE: BodySite =
    BodySite { name: "directive-parse", offending: "::toc-linking", code: "directive/malformed", location: "doc.md:6:1", caret: true, status: 1 };
const TRANSCLUSION: BodySite = BodySite {
    name: "transclusion",
    offending: "::file ./missing.md",
    code: "transclude/missing-file",
    location: "doc.md:6:1",
    caret: true,
    status: 1,
};
const HYPERLINK: BodySite =
    BodySite { name: "hyperlink", offending: "[read](./missing.md)", code: "link/missing-file", location: "doc.md:6:1", caret: true, status: 1 };
const IMAGE: BodySite =
    BodySite { name: "image", offending: "![show](./missing.png)", code: "image/missing-file", location: "doc.md:6:1", caret: true, status: 1 };
const TRANSCLUSION_CONDITION: BodySite = BodySite {
    name: "transclusion-condition",
    offending: "::file ./other.md when=\"1 +\"",
    code: "expression/malformed",
    location: "doc.md:6:1",
    caret: true,
    status: 1,
};
const UNCLOSED_BLOCK: BodySite = BodySite {
    name: "unclosed-block",
    offending: "::block when=\"true\"",
    code: "directive/unclosed",
    location: "doc.md:6:1",
    caret: true,
    status: 1,
};
const FILE_LINKS_OPTION: BodySite = BodySite {
    name: "file-links-option",
    offending: "::file-links --depth x ./",
    code: "directive/invalid-option",
    location: "doc.md:6:1",
    caret: true,
    status: 1,
};
const TOC_LINKING_OPTION: BodySite = BodySite {
    name: "toc-linking-option",
    offending: "::toc-linking ./doc.md level=9",
    code: "directive/invalid-option",
    location: "doc.md:6:1",
    caret: true,
    status: 1,
};
const DATA_CALL: BodySite = BodySite {
    name: "data-call",
    offending: "{{ load_data('./missing.yaml') }}",
    code: "transclude/missing-file",
    location: "doc.md:6:1",
    caret: true,
    status: 1,
};
const LINK_TITLE: BodySite = BodySite {
    name: "link-title",
    offending: "[a](./doc.md \"k=v\")",
    code: "link/deprecated",
    location: "doc.md:6:1",
    caret: true,
    status: 0,
};
const CODE_DIRECTIVE: BodySite = BodySite {
    name: "code-directive",
    offending: "::code ./missing.rs",
    code: "transclude/missing-file",
    location: "doc.md:6:1",
    caret: true,
    status: 1,
};
const REFUSED_SHELL: BodySite = BodySite {
    name: "refused-shell",
    offending: "::shell rm -rf /",
    code: "shell/not-approved/rejected",
    location: "doc.md:6:1",
    caret: true,
    status: 1,
};

struct Run {
    stdout: String,
    stderr: String,
}

fn compose(fixture: &CliProcessFixture, document: &str, extra: &[&str], status: i32) -> Run {
    let run = fixture.command().args(["compose", document]).args(extra).output().expect("md runs");
    let stdout = String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n");
    let stderr = String::from_utf8_lossy(&run.stderr).replace("\r\n", "\n");
    assert_eq!(run.status.code(), Some(status), "stdout:\n{stdout}\nstderr:\n{stderr}");
    Run { stdout, stderr }
}

/// The entry rows of `stderr`, without a report's indentation.
fn rows(stderr: &str) -> Vec<&str> {
    stderr.lines().map(str::trim_start).collect()
}

/// Asserts `expected` appears in `stderr` as consecutive entry rows.
fn assert_block(stderr: &str, expected: &[String]) {
    let rows = rows(stderr);
    assert!(
        rows.windows(expected.len()).any(|window| window.iter().zip(expected).all(|(row, want)| row.trim_end() == want)),
        "no block {expected:#?} in:\n{stderr}"
    );
}

impl BodySite {
    fn document(&self) -> String {
        format!("---\ntitle: Top\n---\nBefore one.\nBefore two.\n{}\nAfter one.\nAfter two.\n", self.offending)
    }

    fn assert_neighbors_on_the_terminal(&self) {
        let fixture = CliProcessFixture::named(&format!("body-excerpt-{}", self.name));
        fixture.write_file("cwd/doc.md", &self.document());
        // The one target a case may name that exists.
        fixture.write_file("cwd/other.md", "Other.\n");
        let run = compose(&fixture, "doc.md", &[], self.status);

        assert!(run.stderr.contains(&format!("({})", self.code)), "{}", run.stderr);
        let mut block = vec![
            format!("┃ {}", self.location),
            "┃   Before one.".to_string(),
            "┃   Before two.".to_string(),
            format!("┃ ▶ {}", self.offending),
        ];
        if self.caret {
            block.push("┃   ^".to_string());
        }
        block.extend(["┃   After one.".to_string(), "┃   After two.".to_string()]);
        assert_block(&run.stderr, &block);
        assert!(
            !run.stderr.contains("title: Top") && !rows(&run.stderr).contains(&"┃   ---"),
            "a body finding pulled frontmatter into its context:\n{}",
            run.stderr
        );
    }

    fn assert_json_message_has_no_excerpt(&self) {
        let fixture = CliProcessFixture::named(&format!("body-excerpt-json-{}", self.name));
        fixture.write_file("cwd/doc.md", &self.document());
        let run = compose(&fixture, "doc.md", &["--output", "json"], self.status);

        assert_eq!(run.stderr, "", "a data output keeps stderr empty");
        let envelope: Value = serde_json::from_str(&run.stdout).expect("one JSON envelope");
        let records = envelope["diagnostics"].as_array().expect("diagnostics");
        let record = records.iter().find(|record| record["code"] == self.code).unwrap_or_else(|| panic!("no {}: {envelope:#}", self.code));
        let message = record["message"].as_str().expect("a prepared message");
        assert!(!message.contains("Before two.") && !message.contains("After one.") && !message.contains('▶'), "{record:#}");
    }
}

#[test]
fn a_body_expression_parse_failure_shows_both_neighbors_on_each_side() {
    EXPRESSION_PARSE.assert_neighbors_on_the_terminal();
}

#[test]
fn a_body_substitution_warning_shows_both_neighbors_on_each_side() {
    SUBSTITUTION_WARNING.assert_neighbors_on_the_terminal();
}

#[test]
fn a_body_directive_parse_failure_shows_the_directive_and_its_neighbors() {
    DIRECTIVE_PARSE.assert_neighbors_on_the_terminal();
}

#[test]
fn a_missing_transclusion_target_shows_both_neighbors_on_each_side() {
    TRANSCLUSION.assert_neighbors_on_the_terminal();
}

#[test]
fn a_missing_hyperlink_target_shows_both_neighbors_on_each_side() {
    HYPERLINK.assert_neighbors_on_the_terminal();
}

#[test]
fn a_missing_image_target_shows_both_neighbors_on_each_side() {
    IMAGE.assert_neighbors_on_the_terminal();
}

#[test]
fn a_transclusion_condition_parse_failure_shows_both_neighbors_on_each_side() {
    TRANSCLUSION_CONDITION.assert_neighbors_on_the_terminal();
}

#[test]
fn an_unclosed_block_shows_both_neighbors_on_each_side() {
    UNCLOSED_BLOCK.assert_neighbors_on_the_terminal();
}

#[test]
fn a_block_condition_parse_failure_shows_the_lines_around_its_opener() {
    let fixture = CliProcessFixture::named("body-excerpt-block-condition");
    fixture.write_file("cwd/doc.md", "---\ntitle: Top\n---\nBefore one.\nBefore two.\n::block when=\"1 +\"\nrow\n::end-block\nAfter.\n");
    let run = compose(&fixture, "doc.md", &[], 1);

    assert!(run.stderr.contains("(expression/malformed)"), "{}", run.stderr);
    let block = ["┃ doc.md:6:1", "┃   Before one.", "┃   Before two.", "┃ ▶ ::block when=\"1 +\"", "┃   ^", "┃   row", "┃   ::end-block"];
    assert_block(&run.stderr, &block.map(str::to_string));
    assert!(!run.stderr.contains("title: Top"), "{}", run.stderr);
}

#[test]
fn a_file_links_option_failure_shows_both_neighbors_on_each_side() {
    FILE_LINKS_OPTION.assert_neighbors_on_the_terminal();
}

#[test]
fn a_toc_linking_option_failure_shows_both_neighbors_on_each_side() {
    TOC_LINKING_OPTION.assert_neighbors_on_the_terminal();
}

#[test]
fn a_body_data_call_failure_shows_both_neighbors_on_each_side() {
    DATA_CALL.assert_neighbors_on_the_terminal();
}

#[test]
fn a_link_title_warning_shows_both_neighbors_on_each_side() {
    LINK_TITLE.assert_neighbors_on_the_terminal();
}

#[test]
fn a_missing_code_target_shows_both_neighbors_on_each_side() {
    CODE_DIRECTIVE.assert_neighbors_on_the_terminal();
}

/// A command refused before anything runs is still placed in the file that
/// wrote it, not in the body the pre-flight scan read.
#[test]
fn a_refused_shell_command_shows_both_neighbors_on_each_side() {
    REFUSED_SHELL.assert_neighbors_on_the_terminal();
}

#[test]
fn json_messages_stay_free_of_the_excerpt() {
    for site in [&EXPRESSION_PARSE, &SUBSTITUTION_WARNING, &DIRECTIVE_PARSE, &TRANSCLUSION, &HYPERLINK, &IMAGE] {
        site.assert_json_message_has_no_excerpt();
    }
}

#[test]
fn a_map_region_header_failure_shows_the_lines_around_its_opener() {
    let fixture = CliProcessFixture::named("body-excerpt-map-header");
    fixture.write_file("cwd/doc.md", "---\ntitle: Top\n---\nBefore one.\nBefore two.\n::map [1,2] as\nrow\n::end-map\nAfter.\n");
    let run = compose(&fixture, "doc.md", &[], 1);

    assert!(run.stderr.contains("(directive/malformed)"), "{}", run.stderr);
    let block = ["┃ doc.md:6:7", "┃   Before one.", "┃   Before two.", "┃ ▶ ::map [1,2] as", "┃         ^", "┃   row", "┃   ::end-map"];
    assert_block(&run.stderr, &block.map(str::to_string));
    assert!(!run.stderr.contains("title: Top"), "{}", run.stderr);
}

#[test]
fn blank_lines_at_the_edges_of_the_context_are_trimmed() {
    let fixture = CliProcessFixture::named("body-excerpt-blank-edges");
    fixture.write_file("cwd/doc.md", "---\ntitle: Top\n---\n\n{{ 1 + }}\n\n");
    let run = compose(&fixture, "doc.md", &[], 1);

    let rows = rows(&run.stderr);
    let location = rows.iter().position(|row| *row == "┃ doc.md:5:1").unwrap_or_else(|| panic!("no location:\n{}", run.stderr));
    assert_eq!(rows[location + 1..], ["┃ ▶ {{ 1 + }}", "┃   ^"], "{}", run.stderr);
}

#[test]
fn a_finding_in_a_transcluded_child_takes_its_neighbors_from_the_child() {
    let fixture = CliProcessFixture::named("body-excerpt-child");
    fixture.write_file("cwd/doc.md", "---\ntitle: Top\n---\nRoot before.\n\n::file ./child.md\n\nRoot after.\n");
    fixture.write_file("cwd/child.md", "Child one.\nChild two.\n{{ missing }}\nChild three.\nChild four.\n");
    let run = compose(&fixture, "doc.md", &[], 0);

    let block = ["┃ child.md:3", "┃   Child one.", "┃   Child two.", "┃ ▶ {{ missing }}", "┃   Child three.", "┃   Child four."];
    assert_block(&run.stderr, &block.map(str::to_string));
    assert!(!run.stderr.contains("Root before.") && !run.stderr.contains("Root after."), "{}", run.stderr);
}

/// Key advice on a transcluded child's frontmatter shows the child's key,
/// between the child's own frontmatter lines.
#[test]
fn key_advice_in_a_transcluded_child_takes_its_neighbors_from_the_child() {
    let fixture = CliProcessFixture::named("body-excerpt-child-key-advice");
    fixture.write_file("cwd/doc.md", "---\ntitle: Top\nagent: root\n---\nRoot before.\n\n::file ./child.md\n\nRoot after.\n");
    fixture.write_file(
        "cwd/child.md",
        "---\n$schema:\n  prompt: string\n  \"<string>\": unknown\n  $advise-unknown-keys: [agent]\npromt: x\nagent: goose\ncolour: blue\n---\nChild body.\n",
    );
    let run = compose(&fixture, "doc.md", &["--disable", "baseline-schema"], 0);

    assert!(run.stderr.contains("(parameters/unknown)"), "{}", run.stderr);
    let block =
        ["┃ child.md:6:1", "┃     \"<string>\": unknown", "┃     $advise-unknown-keys: [agent]", "┃ ▶ promt: x", "┃   agent: goose", "┃   colour: blue"];
    assert_block(&run.stderr, &block.map(str::to_string));
    for absent in ["title: Top", "agent: root", "Root before.", "Child body."] {
        assert!(!run.stderr.contains(absent), "{absent:?} in:\n{}", run.stderr);
    }
}

/// A recovered untyped `::map` source is marked where its file wrote it,
/// root or transcluded child, and its JSON message carries no excerpt.
#[test]
fn a_recovered_untyped_collection_source_shows_its_opener_and_neighbors() {
    let fixture = CliProcessFixture::named("body-excerpt-untyped-source");
    let body = "Map before.\n\n::map unknown\n- {{i}}\n::end-map\n\nMap after.\n";
    fixture.write_file("cwd/doc.md", &format!("---\nunknown: [a, b]\n---\n{body}"));
    fixture.write_file("cwd/parent.md", "---\ntitle: Top\n---\nRoot before.\n\n::file ./doc.md\n\nRoot after.\n");

    for document in ["doc.md", "parent.md"] {
        let run = compose(&fixture, document, &["--allow", "untyped-map-variables"], 0);

        assert!(run.stderr.contains("(collection/untyped-source)"), "{}", run.stderr);
        let block = ["┃ doc.md:6:7", "┃   Map before.", "┃", "┃ ▶ ::map unknown", "┃         ^", "┃   - {{i}}", "┃   ::end-map"];
        assert_block(&run.stderr, &block.map(str::to_string));
        assert!(!run.stderr.contains("unknown: [a, b]") && !run.stderr.contains("Root before."), "{}", run.stderr);
    }

    let run = compose(&fixture, "doc.md", &["--allow", "untyped-map-variables", "--output", "json"], 0);
    let envelope: Value = serde_json::from_str(&run.stdout).expect("one JSON envelope");
    let record = &envelope["diagnostics"][0];
    assert_eq!(record["code"], "collection/untyped-source", "{envelope:#}");
    assert_eq!((&record["location"]["line"], &record["location"]["column"]), (&serde_json::json!(6), &serde_json::json!(7)), "{record:#}");
    let message = record["message"].as_str().expect("a prepared message");
    assert!(!message.contains("Map before.") && !message.contains("::map unknown") && !message.contains('▶'), "{record:#}");
}

/// A shell block whose command cannot be read is marked at that command,
/// inside the file that wrote the block.
#[test]
fn a_malformed_shell_block_command_shows_its_marked_line_and_neighbors() {
    let fixture = CliProcessFixture::named("body-excerpt-shell-block-parse");
    let block = "Block before.\n::shell-block\nls | wc\n::end-block\nBlock after.\n";
    fixture.write_file("cwd/doc.md", &format!("---\ntitle: Top\n---\n{block}"));
    fixture.write_file("cwd/parent.md", "---\ntitle: Top\n---\nRoot before.\n\n::file ./child.md\n\nRoot after.\n");
    fixture.write_file("cwd/child.md", block);

    for (document, location) in [("doc.md", "doc.md:6:1"), ("parent.md", "child.md:3:1")] {
        let run = compose(&fixture, document, &[], 1);

        assert!(run.stderr.contains("(shell/malformed)"), "{}", run.stderr);
        let expected = [&format!("┃ {location}"), "┃   Block before.", "┃   ::shell-block", "┃ ▶ ls | wc", "┃   ^", "┃   ::end-block", "┃   Block after."];
        assert_block(&run.stderr, &expected.map(str::to_string));
        assert!(!run.stderr.contains("title: Top") && !run.stderr.contains("Root before."), "{}", run.stderr);
    }
}

#[test]
fn a_broken_link_in_a_transcluded_child_takes_its_neighbors_from_the_child() {
    let fixture = CliProcessFixture::named("body-excerpt-child-link");
    fixture.write_file("cwd/doc.md", "---\ntitle: Top\n---\nRoot before.\n\n::file ./child.md\n\nRoot after.\n");
    fixture.write_file("cwd/child.md", "Child one.\nChild two.\n[x](./gone.md)\nChild three.\nChild four.\n");
    let run = compose(&fixture, "doc.md", &[], 1);

    let block = ["┃ child.md:3:1", "┃   Child one.", "┃   Child two.", "┃ ▶ [x](./gone.md)", "┃   ^", "┃   Child three.", "┃   Child four."];
    assert_block(&run.stderr, &block.map(str::to_string));
    assert!(!run.stderr.contains("Root before.") && !run.stderr.contains("Root after."), "{}", run.stderr);
}

#[test]
fn a_refused_shell_command_in_a_transcluded_child_takes_its_neighbors_from_the_child() {
    let fixture = CliProcessFixture::named("body-excerpt-child-shell");
    fixture.write_file("cwd/doc.md", "---\ntitle: Top\n---\nRoot before.\n\n::file ./child.md\n\nRoot after.\n");
    fixture.write_file("cwd/child.md", "Child one.\nChild two.\n::shell rm -rf /\nChild three.\nChild four.\n");
    let run = compose(&fixture, "doc.md", &[], 1);

    assert!(run.stderr.contains("(shell/not-approved/rejected)"), "{}", run.stderr);
    let block = ["┃ child.md:3:1", "┃   Child one.", "┃   Child two.", "┃ ▶ ::shell rm -rf /", "┃   ^", "┃   Child three.", "┃   Child four."];
    assert_block(&run.stderr, &block.map(str::to_string));
    assert!(!run.stderr.contains("Root before.") && !run.stderr.contains("Root after."), "{}", run.stderr);
}

/// A refused shell-block command is placed like a refused `::shell` line:
/// at its own line of the file that wrote it, root or transcluded child.
#[test]
fn a_refused_shell_block_command_shows_its_marked_line_and_neighbors() {
    let fixture = CliProcessFixture::named("body-excerpt-shell-block");
    let block = "Block before.\n::shell-block\necho safe\nrm -rf /\n::end-block\nBlock after.\n";
    fixture.write_file("cwd/doc.md", &format!("---\ntitle: Top\n---\n{block}"));
    fixture.write_file("cwd/parent.md", "---\ntitle: Top\n---\nRoot before.\n\n::file ./child.md\n\nRoot after.\n");
    fixture.write_file("cwd/child.md", block);

    for (document, location) in [("doc.md", "doc.md:7:1"), ("parent.md", "child.md:4:1")] {
        let run = compose(&fixture, document, &[], 1);

        assert!(run.stderr.contains("(shell/not-approved/rejected)"), "{}", run.stderr);
        let expected =
            [&format!("┃ {location}"), "┃   ::shell-block", "┃   echo safe", "┃ ▶ rm -rf /", "┃   ^", "┃   ::end-block", "┃   Block after."];
        assert_block(&run.stderr, &expected.map(str::to_string));
        assert!(!run.stderr.contains("title: Top") && !run.stderr.contains("Root before."), "{}", run.stderr);
    }
}

/// A refused frontmatter command is shown in the file whose frontmatter
/// holds its key, and its context never leaves that frontmatter.
#[test]
fn a_refused_frontmatter_command_stays_within_its_own_frontmatter() {
    let fixture = CliProcessFixture::named("body-excerpt-frontmatter-shell");
    fixture.write_file("cwd/doc.md", "---\ntitle: Top\nver: $(rm -rf /)\nother: 1\n---\nBody one.\nBody two.\n");
    fixture.write_file("cwd/parent.md", "---\nname: Root\n---\nRoot before.\n\n::file ./doc.md\n\nRoot after.\n");

    for document in ["doc.md", "parent.md"] {
        let run = compose(&fixture, document, &[], 1);

        assert!(run.stderr.contains("(shell/not-approved/rejected)"), "{}", run.stderr);
        let block = ["┃ doc.md:3", "┃   ---", "┃   title: Top", "┃ ▶ ver: $(rm -rf /)", "┃   other: 1", "┃   ---"];
        assert_block(&run.stderr, &block.map(str::to_string));
        assert!(
            !run.stderr.contains("Body one.") && !run.stderr.contains("Root before.") && !run.stderr.contains("name: Root"),
            "{}",
            run.stderr
        );
    }
}

#[test]
fn a_tolerated_child_failure_shows_the_inclusion_it_is_reported_at() {
    let fixture = CliProcessFixture::named("body-excerpt-tolerated-child");
    fixture.write_file("cwd/doc.md", "---\ntitle: Top\n---\nRoot before.\nRoot second.\n::file ./child.md\nRoot third.\nRoot after.\n");
    fixture.write_file("cwd/child.md", "Child one.\n{{ 1 + }}\nChild two.\n");
    let run = compose(&fixture, "doc.md", &[], 0);

    assert!(run.stderr.contains("(expression/malformed)"), "{}", run.stderr);
    let block =
        ["┃ doc.md:6:1", "┃   Root before.", "┃   Root second.", "┃ ▶ ::file ./child.md", "┃   ^", "┃   Root third.", "┃   Root after."];
    assert_block(&run.stderr, &block.map(str::to_string));
    assert!(!run.stderr.contains("title: Top") && !run.stderr.contains("Child one."), "{}", run.stderr);
}

#[test]
fn an_empty_body_shows_the_lines_around_the_block_that_was_left_out() {
    let fixture = CliProcessFixture::named("body-excerpt-empty-body");
    fixture.write_file("cwd/doc.md", "---\ndraft: false\n---\n\n::block when=\"draft\"\nOnly in a draft.\nStill a draft.\n::end-block\n");
    let run = compose(&fixture, "doc.md", &[], 0);

    assert!(run.stderr.contains("(body/empty)"), "{}", run.stderr);
    let block = ["┃ doc.md:5:1", "┃ ▶ ::block when=\"draft\"", "┃   ^", "┃   Only in a draft.", "┃   Still a draft."];
    assert_block(&run.stderr, &block.map(str::to_string));
    assert!(!run.stderr.contains("draft: false"), "{}", run.stderr);
}

#[test]
fn a_frontmatter_finding_keeps_its_fences_bounds_and_marked_value() {
    let fixture = CliProcessFixture::named("body-excerpt-frontmatter-control");
    fixture.write_file("cwd/doc.md", "---\n$schema:\n  count: number\ncount: abc\n---\nBody one.\nBody two.\n");
    let run = compose(&fixture, "doc.md", &[], 1);

    assert!(run.stderr.contains("(parameters/invalid-type)"), "{}", run.stderr);
    let block = ["┃ doc.md:4:8", "┃   $schema:", "┃     count: number", "┃ ▶ count: abc", "┃   ---"];
    assert_block(&run.stderr, &block.map(str::to_string));
    assert!(!run.stderr.contains("Body one."), "a frontmatter finding pulled the body into its context:\n{}", run.stderr);
}

#[test]
fn a_lifecycle_handler_reads_a_message_without_the_excerpt() {
    let fixture = CliProcessFixture::named("body-excerpt-lifecycle-message");
    fixture.write_file(
        "cwd/doc.md",
        "---\nfailed:\n  - info: \"seen<{{ err.message }}>\"\n---\nBefore one.\nBefore two.\n{{ 1 + }}\nAfter one.\nAfter two.\n",
    );
    let run = compose(&fixture, "doc.md", &[], 1);

    let start = run.stderr.find("seen<").unwrap_or_else(|| panic!("the handler did not run:\n{}", run.stderr));
    let end = start + run.stderr[start..].find('>').expect("the message ends");
    let message = &run.stderr[start..end];
    assert!(message.contains("is not valid expression syntax"), "{message}");
    assert!(!message.contains("Before two.") && !message.contains("After one.") && !message.contains('▶'), "{message}");
}
