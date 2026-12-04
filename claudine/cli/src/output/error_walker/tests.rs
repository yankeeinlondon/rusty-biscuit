use claudine::diagnostics::DiagnosticSnapshotExt;
use claudine::composition::LifecycleErrorInfoExt;
use super::*;
use claudine::composition::FrontmatterExcerpt;
use biscuit_terminal::utils::escape_codes::strip_escape_codes;
use color_eyre::eyre::eyre;
use darkmatter::markdown::MarkdownError;
use darkmatter::markdown::compose::{ShellCommandOrigin, ShellExpansionError};
use std::path::PathBuf;

fn width80() -> Terminal {
    Terminal::new_optimistic(80)
}

#[test]
fn walks_past_wrapper_error_to_typed_inner() {
    let ctx = biscuit_terminal::errors::SourceContext::new(
        PathBuf::from("<test>"),
        PathBuf::from("<test>"),
        "gh repo list".to_string(),
    );
    let shell = ShellExpansionError::ApprovalRequired {
        ctx: Box::new(ctx),
        command: "gh repo list".into(),
        save_target: Some(Box::new(PathBuf::from("/tmp/home/.darkmatter.yaml"))),
        exclusion: None,
        origin: ShellCommandOrigin::Body { line: 7 },
        suggested_rules: Box::default(),
    };
    let md: MarkdownError = shell.into();
    let cli_err = claudine::error::ClaudineError::SystemPromptComposition(md);
    let report: Report = eyre!(cli_err);

    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);
    assert!(plain.contains("approval required"), "got:\n{plain}");
    assert!(plain.contains("/tmp/home/.darkmatter.yaml"), "got:\n{plain}");
}

#[test]
fn returns_none_for_untyped_error() {
    let report: Report = eyre!("bare non-block error");
    assert!(try_render_block_report(&report, &width80()).is_none());
}

/// A `HarnessError` was invisible to the walker before Phase 5: it implemented
/// `Diagnostic`, but the walker's own downcast list only knew
/// `CompositionError`, so it could never render a block. This is spec §"Failure
/// Pattern 2" and the class of the motivating incident.
#[test]
fn renders_harness_error_block() {
    let err = claudine::harness::HarnessError::PathResolutionFailed {
        raw: "no/such/target.md".to_string(),
        failure: claudine::harness::PathResolutionFailure::TargetMissing,
        source_path: Some(PathBuf::from("route.md")),
        resolved: Some(PathBuf::from("/repo/no/such/target.md")),
        resolution: None,
    };
    let report: Report = eyre!(err);

    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);
    assert!(plain.contains("composition.invalid_file_reference"), "got:\n{plain}");
    assert!(plain.contains("no/such/target.md"), "got:\n{plain}");
}

/// Selection is role-based, not deepest-wins: a `Semantic` Claudine wrapper
/// stops the walk even though a renderable lower-layer cause sits below it.
///
/// The wrapper is what knows *which authored value* asked and *where*, so the
/// pre-Phase-5 deepest-wins rule would have discarded exactly the context the
/// operator needs.
#[test]
fn semantic_wrapper_wins_over_deeper_lower_layer_cause() {
    let report: Report = eyre!(invalid_file_reference());

    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);
    // The wrapper's authoring context, which the inner `HarnessError` lacks.
    assert!(plain.contains("route.md"), "source path missing:\n{plain}");
    assert!(plain.contains("initialize"), "event missing:\n{plain}");
    // The typed source's own detail still reaches the block through it.
    assert!(plain.contains("no/such/target.md"), "reference missing:\n{plain}");
}

/// Rendering, `err.*`, and the serialized snapshot must resolve through the
/// *same* selection — a route that classifies one cause while rendering another
/// is the defect D2/D5 exist to prevent.
#[test]
fn rendering_lifecycle_err_and_snapshot_agree_on_one_diagnostic() {
    use claudine::composition::LifecycleErrorInfo;
    use claudine::diagnostics::{DiagnosticSnapshot, select_effective_diagnostic};

    let err = invalid_file_reference();
    let selected = select_effective_diagnostic(&err)
        .and_then(|s| s.diagnostic())
        .expect("a diagnostic is selected");
    let snapshot = DiagnosticSnapshot::from_diagnostic(selected);
    let info = LifecycleErrorInfo::from_composition_error(&err);
    let embedded = info.snapshot.as_ref().expect("typed error projects a snapshot");

    // One code across all three surfaces.
    assert_eq!(embedded.code, selected.code());
    assert_eq!(snapshot.code, selected.code());
    // `err.*` embeds exactly the snapshot the selection produced — one
    // projection, not a parallel rebuild that could drift.
    assert_eq!(**embedded, snapshot);
    // One message across `err.msg` and the snapshot.
    assert_eq!(info.msg, snapshot.message);
    // And the terminal rendering is that same diagnostic's own block — not a
    // wrapper's flattened `Display`, and not a deeper cause's block.
    let term = width80();
    let report: Report = eyre!(invalid_file_reference());
    assert_eq!(
        try_render_block_report(&report, &term).expect("block"),
        selected.report_block_error(&term),
    );
}

/// The motivating incident's error shape: a composition semantic wrapper over a
/// typed `HarnessError` resolution failure.
fn invalid_file_reference() -> CompositionError {
    CompositionError::InvalidFileReference {
        context: Box::new(claudine::composition::FileReferenceContext {
            source_path: PathBuf::from("route.md"),
            event: Some("initialize".to_string()),
            property: "initialize.stack[0].proxy".to_string(),
            reference: "no/such/target.md".to_string(),
            hint: "A `proxy` target must name an existing Markdown document."
                .to_string(),
        }),
        source: claudine::harness::HarnessError::PathResolutionFailed {
            raw: "no/such/target.md".to_string(),
            failure: claudine::harness::PathResolutionFailure::TargetMissing,
            source_path: Some(PathBuf::from("route.md")),
            resolved: Some(PathBuf::from("/repo/no/such/target.md")),
            resolution: None,
        },
    }
}

#[test]
fn renders_transclusion_cycle_chain() {
    use darkmatter::markdown::compose::TransclusionError;
    let inner = TransclusionError::CycleDetected {
        chain: vec![
            (PathBuf::from("a.md"), 3),
            (PathBuf::from("b.md"), 7),
            (PathBuf::from("a.md"), 3),
        ],
    };
    let md: MarkdownError = MarkdownError::Transclusion(Box::new(inner));
    let report: Report = eyre!(claudine::composition::CompositionError::ComposeFailed(md));

    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);
    assert!(plain.contains("a.md"), "got:\n{plain}");
    assert!(plain.contains("b.md"), "got:\n{plain}");
    assert!(plain.contains("cycle detected"), "got:\n{plain}");
}

const LEAK_DOC: &str = concat!(
    "---\nreview_file: computed.md\nsuccess:\n",
    "    - info: omitted\n    - info: omitted\n",
    "    - info: before\n    - info: before\n    - info: before\n",
    "    - message: \"{{ ok ? 'at {{area}}' : 'x' }}\"\n---\nbody\n",
);

fn leak_with_frontmatter(stderr_is_tty: bool) -> CompositionError {
    let excerpt = FrontmatterExcerpt::capture(LEAK_DOC, "success[5].message", stderr_is_tty)
        .expect("frontmatter block");
    CompositionError::WithFrontmatter {
        inner: Box::new(CompositionError::LifecycleNestedSpanInLiteral {
            source_path: PathBuf::from("review.md"),
            property: "success[5].message".to_string(),
            literal: "'at {{area}}'".to_string(),
            nested: "{{area}}".to_string(),
            suggestion: None,
        }),
        excerpt,
    }
}

/// The multiline frontmatter appendix is gone: a document run reports the
/// wrapped failure as a log entry with its one authored line, and a block
/// (any other route) shows the inner diagnostic alone.
#[test]
fn a_frontmatter_wrapper_appends_no_yaml_block() {
    let report: Report = eyre!(leak_with_frontmatter(true));
    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);
    // The primary diagnostic still renders from the inner leak error.
    assert!(plain.contains("nested interpolation inside a string literal"), "got:\n{plain}");
    let rows: Vec<_> = plain.lines().map(str::trim).collect();
    assert!(!rows.contains(&"yaml"), "{plain}");
    assert!(!plain.contains("- info: before"), "{plain}");
}

#[test]
fn withholds_frontmatter_yaml_block_when_not_tty() {
    let report: Report = eyre!(leak_with_frontmatter(false));
    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);
    assert!(plain.contains("nested interpolation inside a string literal"), "got:\n{plain}");
    // Non-TTY output must not expose the frontmatter body.
    assert!(!plain.contains("- info: before"), "yaml leaked to non-tty:\n{plain}");
}

/// A wrapped document failure is reported by the failure it presents, as a
/// log entry, and the outer renderer is told it was reported; the original
/// error stays the cause the snapshot and handlers read.
#[test]
fn a_document_failure_is_one_entry_and_marked_reported() {
    let doc = "---\nprompt: Do it\nsequence:\n  - name: Hello\n---\nbody\n";
    let excerpt = FrontmatterExcerpt::capture_properties(doc, &["prompt", "sequence"], true)
        .expect("both keys are authored");
    let err = CompositionError::WithFrontmatter {
        inner: Box::new(CompositionError::InlineComposeSequenceMismatch {
            source_path: PathBuf::from("greeting.md"),
        }),
        excerpt,
    };
    let report: Report = eyre!(err);
    let failure = document_failure(report.as_ref()).expect("a document failure");
    let records = failure_diagnostics(failure, &ReportContext::default());
    let [record] = records.as_slice() else { panic!("one record: {records:?}") };
    assert_eq!(record.code, "composition.inline_sequence_mismatch");
    let plain = document_entries_text(&records, &crate::log::stderr_terminal());
    assert!(plain.starts_with("■ Error (composition.inline_sequence_mismatch)"), "{plain}");
    assert!(plain.contains("claudine sequence"), "the hint survives: {plain}");
    assert!(!plain.contains('\x1b'), "a piped stderr is plain: {plain:?}");

    let expected = claudine::diagnostics::DiagnosticSnapshot::select(report.as_ref()).expect("a snapshot");
    let emitted = emit_document_failure(report);
    assert!(document_diagnostic_emitted(&emitted));
    let snapshot = claudine::diagnostics::DiagnosticSnapshot::select(emitted.as_ref()).expect("the original error still speaks");
    assert_eq!(snapshot.code, expected.code);
    assert!(emitted.downcast_ref::<CompositionError>().is_some(), "the typed error is still the cause");
}

/// A provider or runtime failure keeps its block, even when it names a
/// prompt; so does an unregistered error.
#[test]
fn a_runtime_failure_naming_a_prompt_is_not_a_document_failure() {
    let err = claudine::harness::HarnessError::PathResolutionFailed {
        raw: "no/such/target.md".to_string(),
        failure: claudine::harness::PathResolutionFailure::TargetMissing,
        source_path: Some(PathBuf::from("route.md")),
        resolved: Some(PathBuf::from("/repo/no/such/target.md")),
        resolution: None,
    };
    let report: Report = eyre!(err);
    assert!(document_failure(report.as_ref()).is_none());
    let report = emit_document_failure(report);
    assert!(!document_diagnostic_emitted(&report), "the outer renderer keeps it");

    let approval = CompositionError::ShellApprovalUnavailable {
        command: "make".into(),
        source_file: PathBuf::from("doc.md"),
        line: 3,
        property: None,
        failure: claudine::composition::ShellApprovalFailure::NoHandler,
    };
    assert!(document_failure(&approval).is_none(), "an approval decision is not a document problem");
    let untyped: Report = eyre!("bare error");
    assert!(document_failure(untyped.as_ref()).is_none());
}

/// A Darkmatter failure under Claudine's typed wrapper is reported by
/// Darkmatter's specific record, while the handler's selection still names
/// the wrapper's own code.
#[test]
fn a_wrapped_parse_failure_reports_darkmatters_record() {
    let err = CompositionError::ComposeFailed(MarkdownError::Interpolation {
        key: None,
        expression: "upper(name".to_string(),
        source: Box::new(darkmatter::markdown::SourceRef::Effective { rendered: "upper(name".to_string(), origin_key: None }),
        cause: Box::new(darkmatter::markdown::compose::expression::ExpressionError::Parse("Expected ')'".to_string())),
    });
    let records = failure_diagnostics(document_failure(&err).expect("a document failure"), &ReportContext::default());
    assert_eq!(records[0].code, "dm.expression.parse_failure");
    let info = LifecycleErrorInfo::from_composition_error(&err);
    let handler_code = info.snapshot.as_ref().map(|snapshot| snapshot.code.clone());
    assert_ne!(handler_code.as_deref(), Some("dm.expression.parse_failure"), "`err.code` keeps its existing contract");
}

const SCHEMA_DOC: &str =
    "---\n$schema:\n    spec: file(required, match(**/*spec*.md))\nspec: \"x\"\n---\nbody\n";

fn schema_parse_with_frontmatter(stderr_is_tty: bool) -> CompositionError {
    let excerpt = FrontmatterExcerpt::capture_schema_span(
        SCHEMA_DOC,
        Some("$schema.spec"),
        14,
        stderr_is_tty,
    )
    .expect("frontmatter block");
    CompositionError::WithFrontmatter {
        inner: Box::new(CompositionError::SchemaParse {
            diagnostics: Vec::new(),
            source_path: PathBuf::from("review.md"),
            property: Some("spec".to_string()),
            message: "expected `;` between constraints".to_string(),
            span: Some(14..15),
        }),
        excerpt,
    }
}

#[test]
fn schema_parse_block_links_its_file_without_an_appendix() {
    let report: Report = eyre!(schema_parse_with_frontmatter(true));
    let term = width80();
    let rendered = try_render_block_report(&report, &term).expect("block error found");
    let plain = strip_escape_codes(&rendered);

    // The primary diagnostic still renders from the inner SchemaParse error.
    assert!(plain.contains("invalid schema"), "header missing:\n{plain}");
    assert!(plain.contains("spec"), "property name missing:\n{plain}");
    assert!(!plain.contains("```yaml"), "no frontmatter appendix:\n{plain}");
    // The OSC8 link to the prompt file survives at optimistic color depth.
    assert!(
        rendered.contains("\u{1b}]8;;"),
        "expected an OSC8 link to the prompt file; raw:\n{rendered}"
    );
}

#[test]
fn schema_parse_withholds_frontmatter_block_when_not_tty() {
    let report: Report = eyre!(schema_parse_with_frontmatter(false));
    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);
    assert!(plain.contains("invalid schema"), "header missing:\n{plain}");
    // Non-TTY output must not expose the frontmatter body.
    assert!(
        !plain.contains("file(required, match"),
        "frontmatter excerpt leaked to non-tty:\n{plain}"
    );
}

#[test]
fn renders_lifecycle_evaluation_error_for_success_when() {
    // A `success.when` guard that *raised* (vs. cleanly evaluating to
    // `false`) renders the styled lifecycle-evaluation block: the event
    // name, the offending surface, the raised reason, and — critically —
    // text that distinguishes a crashed guard from a clean false guard.
    let err = CompositionError::LifecycleEvaluationError {
        source_path: PathBuf::from("review.md"),
        event: "success".to_string(),
        surface: "when".to_string(),
        message: "frontmatter(review_file,'ready') raised: path did not resolve".to_string(),
        property: None,
        reason: Default::default(),
        cause: None,
    };
    let report: Report = eyre!(err);
    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);

    assert!(plain.contains("lifecycle evaluation error"), "header missing:\n{plain}");
    assert!(plain.contains("success"), "event name missing:\n{plain}");
    assert!(plain.contains("when:"), "surface label missing:\n{plain}");
    assert!(plain.contains("did not resolve"), "reason missing:\n{plain}");
    // Distinguish a crashed guard from a clean false guard.
    assert!(
        plain.contains("crashed expression") && plain.contains("false"),
        "crashed-vs-false distinction missing:\n{plain}"
    );
}

#[test]
fn renders_lifecycle_evaluation_error_for_finalize() {
    // An evaluation error raised *inside* `finalize` itself is still
    // surfaced (visible, not swallowed). Non-recursion is enforced in the
    // orchestrator (see `loop_control` L1 tests); here we prove the
    // user-facing render is produced.
    let err = CompositionError::LifecycleEvaluationError {
        source_path: PathBuf::from("review.md"),
        event: "finalize".to_string(),
        surface: "interpolation".to_string(),
        message: "unknown root `missing_root`".to_string(),
        property: None,
        reason: Default::default(),
        cause: None,
    };
    let report: Report = eyre!(err);
    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);

    assert!(plain.contains("lifecycle evaluation error"), "header missing:\n{plain}");
    assert!(plain.contains("finalize"), "event name missing:\n{plain}");
    assert!(plain.contains("interpolated string"), "surface label missing:\n{plain}");
    assert!(plain.contains("missing_root"), "reason missing:\n{plain}");
}

#[test]
fn lifecycle_evaluation_error_is_plain_without_color() {
    // Non-TTY / NO_COLOR follows the existing CLI error rendering
    // convention: `report_block_error` strips escapes at `ColorDepth::None`.
    let err = CompositionError::LifecycleEvaluationError {
        source_path: PathBuf::from("review.md"),
        event: "success".to_string(),
        surface: "when".to_string(),
        message: "boom".to_string(),
        property: None,
        reason: Default::default(),
        cause: None,
    };
    let report: Report = eyre!(err);
    let mut term = Terminal::new_optimistic(80);
    term.color_depth = biscuit_terminal::discovery::detection::ColorDepth::None;
    let rendered = try_render_block_report(&report, &term).expect("block error found");
    assert!(
        !rendered.contains('\u{1b}'),
        "ANSI escapes leaked into NO_COLOR output:\n{rendered}"
    );
    assert!(rendered.contains("lifecycle evaluation error"), "got:\n{rendered}");
}

#[test]
fn renders_frontmatter_parse_block_through_composition_error() {
    let yaml_err: biscuit_file::YamlParseError =
        biscuit_file::serde_yaml_ng::from_str::<biscuit_file::serde_yaml_ng::Value>(
            "prompt: |-\n    four spaces\n   three spaces\n",
        )
        .expect_err("malformed YAML should fail to parse");
    let ctx = biscuit_terminal::errors::SourceContext::new(
        PathBuf::from("metadata.md"),
        PathBuf::from("metadata.md"),
        "prompt: |-\n    four spaces\n   three spaces\n".to_string(),
    );
    let md = MarkdownError::FrontmatterParse {
        ctx,
        source: yaml_err,
    };
    let report: Report = eyre!(claudine::composition::CompositionError::FrontmatterParse(md));

    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);
    assert!(plain.contains("frontmatter parse failed"), "got:\n{plain}");
    assert!(plain.contains("metadata.md"), "got:\n{plain}");
}

/// Acceptance criterion #7: the fence-mismatch path still reports the typed
/// error and actionable hint in non-TTY / no-color output, but withholds
/// the TTY-only frontmatter appendix and emits no ANSI escape bytes.
#[test]
fn fence_mismatch_non_tty_has_no_ansi_and_no_appendix() {
    const FENCE_DOC: &str =
        "----\nname: cross-platform\ndescription: near-miss fence\n----\n# Body\n";
    let excerpt = FrontmatterExcerpt::capture_line(FENCE_DOC, 1, false)
        .expect("near-miss frontmatter block");
    let ctx = biscuit_terminal::errors::SourceContext::new(
        PathBuf::from("metadata.md"),
        PathBuf::from("metadata.md"),
        FENCE_DOC.to_string(),
    );
    let md = MarkdownError::FrontmatterFenceMismatch {
        ctx: Box::new(ctx),
        found: "----".to_string(),
        line: 1,
    };
    let err = CompositionError::WithFrontmatter {
        inner: Box::new(CompositionError::FrontmatterParse(md)),
        excerpt,
    };
    let report: Report = eyre!(err);

    let mut term = Terminal::builder()
        .width(80)
        .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
        .build();
    term.is_nerd_font = Some(false);

    let rendered = try_render_block_report(&report, &term).expect("block error found");
    assert!(
        !rendered.contains('\x1b'),
        "plain render must contain no escape byte; got: {rendered:?}"
    );
    // The diagnostic text and actionable hint still reach the user.
    assert!(
        rendered.contains("frontmatter fence mismatch"),
        "missing diagnostic: {rendered}"
    );
    assert!(
        rendered.contains("Use exactly three dashes"),
        "missing fix hint: {rendered}"
    );
    // The captured excerpt block (rendered as part of the MarkdownError
    // status block, not the TTY-only Claudine appendix) still pinpoints the
    // offending fence line so the user can act on it.
    assert!(rendered.contains("> 1 │ ----"), "missing fence highlight: {rendered}");
}

/// Both pre-spawn overlay diagnostics render as their own block through the
/// effective-diagnostic walk, even under an eyre context the wrapper adds. The
/// selection and the snapshot agree on the code. Nothing in the block reads as
/// a credential verdict.
#[test]
fn provider_overlay_diagnostics_render_through_the_effective_walk() {
    use claudine::diagnostics::{DiagnosticSnapshot, select_effective_diagnostic};
    use claudine::error::ClaudineError;
    use claudine::provider::Provider;
    use claudine::provider_overlay::{OverlayReason, OverlayStage};

    let unsupported = || ClaudineError::ProviderOverlayUnsupported {
        provider: Provider::Antigravity,
        reason: OverlayReason::RepoResources,
        selector: None,
        next_action: "run Antigravity without --repo".to_string(),
    };
    let failed = || ClaudineError::ProviderOverlayFailed {
        provider: Provider::Claude,
        reason: OverlayReason::RepoResources,
        stage: OverlayStage::StorageRoot,
        source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "permission denied"),
    };

    for (code, make) in [
        ("provider.overlay_unsupported", &unsupported as &dyn Fn() -> ClaudineError),
        ("provider.overlay_failed", &failed),
    ] {
        let err = make();
        let selected = select_effective_diagnostic(&err)
            .and_then(|s| s.diagnostic())
            .expect("a diagnostic is selected");
        assert_eq!(selected.code(), code);
        assert_eq!(DiagnosticSnapshot::from_diagnostic(selected).code, code);

        let report: Report = eyre!(make()).wrap_err("failed to prepare the child environment");
        let rendered = try_render_block_report(&report, &width80()).expect("block error found");
        let plain = strip_escape_codes(&rendered);
        assert!(plain.contains(code), "{code} missing:\n{plain}");
        let lower = plain.to_lowercase();
        for misleading in ["credential", "authenticat", "login", "invalid token", "shadow"] {
            assert!(!lower.contains(misleading), "{misleading:?} in:\n{plain}");
        }
    }
}

#[test]
fn a_step_does_not_repeat_an_early_evaluation_entry() {
    let error = CompositionError::LifecycleEvaluationError {
        source_path: PathBuf::from("early.md"), event: "initialize".into(),
        surface: "when".into(), message: "unknown function".into(),
        property: None, reason: Default::default(), cause: None,
    }.already_emitted();
    assert_eq!(document_failure_entries(&error).as_deref(), Some(""));
}
