//! `TransclusionError` variant snapshots.

use std::io;
use std::path::PathBuf;

use darkmatter::markdown::compose::TransclusionError;

use darkmatter::markdown::compose::expression::ExpressionError;

use super::helpers::{assert_contains_all, assert_rows_on_own_lines, render, test_ctx_lines};

#[test]
fn parse_directive_has_syntax_hint() {
    let err = TransclusionError::ParseDirective { failure: darkmatter::markdown::compose::directive_failure::DirectiveFailure::of(darkmatter::markdown::compose::directive_failure::DirectiveRule::Expected),
        ctx: Box::new(test_ctx_lines(8, "doc.md")),
        line: 3,
        message: "unexpected token".into(),
        caret_col: Some(8),
        authored: None,
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "directive parse failed",
            "3",
            "unexpected token",
            "::file",
        ],
    );
    insta::assert_snapshot!("parse_directive", out);
}

#[test]
fn invalid_reference_shows_reference() {
    use darkmatter::markdown::compose::transclusion::DirectiveKind;
    let err = TransclusionError::InvalidReference {
        ctx: Box::new(test_ctx_lines(5, "doc.md")),
        reference: "//weird".into(),
        line: 2,
        directive_kind: DirectiveKind::File,
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "could not be resolved",
            "//weird",
            "2",
            "doc.md",
        ],
    );
    insta::assert_snapshot!("invalid_reference", out);
}

#[test]
fn missing_source_context_has_hint() {
    let err = TransclusionError::MissingSourceContext {
        reference: "./sibling.md".into(),
        line: 4,
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "missing source context",
            "./sibling.md",
            "4",
        ],
    );
    insta::assert_snapshot!("missing_source_context", out);
}

#[test]
fn unsupported_reference_type_shows_value() {
    let err = TransclusionError::UnsupportedReferenceType {
        reference: "ftp://host/file".into(),
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "unsupported reference type",
            "ftp://host/file",
        ],
    );
    insta::assert_snapshot!("unsupported_reference_type", out);
}

#[test]
fn unsupported_file_type_shows_path() {
    let err = TransclusionError::UnsupportedFileType {
        path: PathBuf::from("./thing.xyz"),
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &["TransclusionError", "unsupported file type", "./thing.xyz"],
    );
    insta::assert_snapshot!("unsupported_file_type", out);
}

#[test]
fn non_text_code_source_shows_path() {
    let err = TransclusionError::NonTextCodeSource {
        path: PathBuf::from("./binary.bin"),
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &["TransclusionError", "binary code source", "./binary.bin"],
    );
    insta::assert_snapshot!("non_text_code_source", out);
}

#[test]
fn cycle_detected_lists_chain() {
    let err = TransclusionError::CycleDetected {
        chain: vec![
            (PathBuf::from("a.md"), 3),
            (PathBuf::from("b.md"), 7),
            (PathBuf::from("a.md"), 3),
        ],
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "cycle detected",
            "a.md",
            "b.md",
            ":line 3",
            ":line 7",
        ],
    );
    insta::assert_snapshot!("cycle_detected", out);
}

#[test]
fn max_depth_exceeded_shows_limit() {
    let err = TransclusionError::MaxDepthExceeded { max_depth: 8 };
    let out = render(&err);
    assert_contains_all(&out, &["TransclusionError", "recursion limit hit", "8"]);
    insta::assert_snapshot!("max_depth_exceeded", out);
}

#[test]
fn condition_eval_shows_expr_and_state_hint() {
    let err = TransclusionError::ConditionEval {
        ctx: Box::new(test_ctx_lines(15, "doc.md")),
        expr: "length(items) > 0".into(),
        line: 10,
        authored: None,
        cause: Box::new(ExpressionError::Other {
            function: "length".into(),
            message: "items not found".into(),
            fault: None,
        }),
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "condition evaluation failed",
            "length(items) > 0",
            "10",
            "items not found",
        ],
    );
    insta::assert_snapshot!("condition_eval", out);
}

#[test]
fn condition_parse_lists_operators_and_helpers() {
    let err = TransclusionError::ConditionParse { failure: darkmatter::markdown::compose::expression::SyntaxFailure::of(darkmatter::markdown::compose::expression::SyntaxRule::UnexpectedToken),
        ctx: Box::new(test_ctx_lines(8, "doc.md")),
        expr: "a &&& b".into(),
        line: 4,
        message: "unexpected token".into(),
        authored: None,
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "condition parse failed",
            "a &&& b",
            "4",
            "unexpected token",
        ],
    );
    insta::assert_snapshot!("condition_parse", out);
}

#[test]
fn relevel_shows_message() {
    let err = TransclusionError::Relevel("would push past H6".into());
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "re-leveling failed",
            "would push past H6",
        ],
    );
    insta::assert_snapshot!("relevel", out);
}

#[test]
fn url_execution_disabled_shows_url() {
    let err = TransclusionError::UrlExecutionDisabled {
        url: "https://example.com/doc.md".into(),
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "remote transclusion disabled",
            "https://example.com/doc.md",
        ],
    );
    insta::assert_snapshot!("url_execution_disabled", out);
}

#[test]
fn invalid_frontmatter_assignment_shows_cta() {
    let err = TransclusionError::InvalidFrontmatterAssignment {
        ctx: Box::new(test_ctx_lines(8, "doc.md")),
        line: 5,
        raw: "bogus".into(),
        reason: darkmatter::markdown::compose::transclusion::AssignmentProblem::NotAnObject,
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "invalid frontmatter assignment",
            "bogus",
            "expected JSON5 object",
        ],
    );
    insta::assert_snapshot!("invalid_frontmatter_assignment", out);
}

#[test]
fn invalid_reassigned_frontmatter_property_shows_cta() {
    let err = TransclusionError::InvalidReassignedFrontmatterProperty {
        ctx: Box::new(test_ctx_lines(8, "doc.md")),
        line: 6,
        name: "title".into(),
    };
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "duplicate frontmatter property",
            "title",
        ],
    );
    insta::assert_snapshot!("invalid_reassigned_frontmatter_property", out);
}

#[test]
fn io_error_shows_kind() {
    let err = TransclusionError::Io(io::Error::new(io::ErrorKind::NotFound, "file gone"));
    let out = render(&err);
    assert_contains_all(&out, &["TransclusionError", "I/O failure", "file gone"]);
    insta::assert_snapshot!("io_error", out);
}

#[test]
fn url_parse_error_has_scheme_hint() {
    let parse_error = url::Url::parse("not a url").unwrap_err();
    let err = TransclusionError::UrlParse(parse_error);
    let out = render(&err);
    assert_contains_all(
        &out,
        &["TransclusionError", "URL parse failure", "https://"],
    );
    insta::assert_snapshot!("url_parse_error", out);
}

#[test]
fn json_error_includes_position() {
    let parse_error = serde_json::from_str::<serde_json::Value>("{ bogus }").unwrap_err();
    let err = TransclusionError::Json(parse_error);
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "JSON5 parse failure in options",
            "line",
            "column",
        ],
    );
    insta::assert_snapshot!("json_error", out);
}

#[test]
fn file_reference_shows_hint() {
    let err = TransclusionError::FileReference(biscuit_file::FileReferenceError::InvalidSyntax(
        "unclosed brace".into(),
    ));
    let out = render(&err);
    assert_contains_all(
        &out,
        &[
            "TransclusionError",
            "file reference failure",
            "unclosed brace",
            "@",
            "&",
            "^",
        ],
    );
    insta::assert_snapshot!("file_reference", out);
}

/// A target failure at an inclusion site leads its own block with the
/// site's `File:` row, and no `Line:` row when the position is not proven.
#[test]
fn located_file_reference_leads_with_its_file() {
    use darkmatter::markdown::compose::InclusionSite;
    let err = TransclusionError::Located {
        site: Box::new(InclusionSite::new(PathBuf::from("docs/child.md"), None)),
        source: Box::new(TransclusionError::FileReference(biscuit_file::FileReferenceError::InvalidSyntax(
            "unclosed brace".into(),
        ))),
    };
    let out = render(&err);
    assert_contains_all(&out, &["file reference failure", "File: docs/child.md", "unclosed brace"]);
    assert!(!out.contains("Line:"), "an unproven position has no line row:\n{out}");
    insta::assert_snapshot!("located_file_reference", out);
}

/// A composed `::file @` fails at its directive: the block names the file
/// that wrote it and the directive's authored line, each on its own row.
#[test]
fn located_composition_failure_names_the_file_and_line() {
    use biscuit_terminal::errors::BlockError;
    use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
    use darkmatter::markdown::{Markdown, MarkdownError};
    let dir = tempfile::TempDir::new().unwrap();
    let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
    let file = root.join("doc.md");
    std::fs::write(&file, "---\ntitle: x\n---\n# Doc\n\n::file @\n").unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(&root, ""))
        .with_source_file(&file)
        .with_fail_fast(true);
    let error = Markdown::try_from(file.as_path())
        .unwrap()
        .compose_with(&crate::request_support::request_at(&root, options))
        .expect_err("`@` is no file reference");
    let MarkdownError::Transclusion(located) = &error else { panic!("{error:?}") };
    assert!(located.inclusion_site().is_some(), "{located:?}");
    let out = render(located.as_ref());
    assert_rows_on_own_lines(&out, &["File:", "Line: 6", "file reference syntax is invalid"]);
    // Wide enough that a long temp path (macOS `/private/var/folders/…`)
    // is not wrapped inside the file row.
    let wide = super::helpers::strip_ansi(&located.report_block_error_optimistic(Some(400)));
    assert!(wide.contains(&file.display().to_string()), "{wide}");
}

#[test]
fn unsupported_reference_type_escapes_markup() {
    // Adversarial: reference string contains Prose-significant characters.
    let err = TransclusionError::UnsupportedReferenceType {
        reference: "ftp://host/<script>alert(1)</script>".into(),
    };
    let out = render(&err);
    // The literal angle brackets must appear in the plain-text output,
    // not be swallowed by the Prose parser as malformed tags.
    assert_contains_all(
        &out,
        &["TransclusionError", "<script>", "alert(1)", "</script>"],
    );
    insta::assert_snapshot!("unsupported_reference_type_markup", out);
}

#[test]
fn missing_source_context_escapes_markup() {
    // Adversarial: path contains characters that look like Prose tokens.
    let err = TransclusionError::MissingSourceContext {
        reference: "./{{bold}}evil.md".into(),
        line: 1,
    };
    let out = render(&err);
    // The literal {{bold}} must appear, not be interpreted as a styling token.
    assert_contains_all(&out, &["TransclusionError", "{{bold}}", "evil.md"]);
    insta::assert_snapshot!("missing_source_context_markup", out);
}
