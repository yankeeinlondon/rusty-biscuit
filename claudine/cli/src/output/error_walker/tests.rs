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
    assert!(plain.contains("Shell Command Is Not Approved (shell/not-approved/non-interactive)"), "got:\n{plain}");
    assert!(plain.contains("The shell command `gh repo list` needs approval"), "got:\n{plain}");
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
    assert!(plain.contains("parameters/missing-file"), "got:\n{plain}");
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
    // One message across `err.message` and the snapshot.
    assert_eq!(info.msg, snapshot.message);
    let term = width80();
    let report: Report = eyre!(invalid_file_reference());
    let rendered = strip_escape_codes(try_render_block_report(&report, &term).expect("classified entry"));
    let event = info.user_event().unwrap();
    assert!(rendered.contains(event.title()), "{rendered}");
    assert!(rendered.contains(event.facts().classification.as_str()), "{rendered}");
    assert_eq!(info.to_value(), serde_json::to_value(&*event).unwrap());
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
    assert!(plain.contains("(transclude/cycle)"), "got:\n{plain}");
    assert!(plain.contains("- a.md\n┃ - b.md\n┃ - a.md"), "the chain is listed in inclusion order:\n{plain}");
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
    assert!(plain.contains("expression/not-allowed") && plain.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ").contains("sits inside the quoted string `'at {{area}}'`, where it is literal text"), "got:\n{plain}");
    let rows: Vec<_> = plain.lines().map(str::trim).collect();
    assert!(!rows.contains(&"yaml"), "{plain}");
    assert!(!plain.contains("- info: before"), "{plain}");
}

#[test]
fn withholds_frontmatter_yaml_block_when_not_tty() {
    let report: Report = eyre!(leak_with_frontmatter(false));
    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);
    assert!(plain.contains("expression/not-allowed") && plain.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ").contains("sits inside the quoted string `'at {{area}}'`, where it is literal text"), "got:\n{plain}");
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
    assert!(plain.starts_with("■ Error:") && plain.contains("(command/invalid-value)"), "{plain}");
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
        authored: None,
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
        cause: Box::new(darkmatter::markdown::compose::expression::ExpressionError::Parse("Expected ')'".into())),
    });
    let records = failure_diagnostics(document_failure(&err).expect("a document failure"), &ReportContext::default());
    assert_eq!(records[0].code, "dm.expression.parse_failure");
    let info = LifecycleErrorInfo::from_composition_error(&err);
    let handler_code = info.snapshot.as_ref().map(|snapshot| snapshot.code.clone());
    assert_ne!(handler_code.as_deref(), Some("dm.expression.parse_failure"), "the persisted snapshot retains its identity");
    assert_eq!(info.to_value()["code"], "expression/malformed");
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
            source_path: tempfile::tempdir().unwrap().path().join("review.md"),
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
    assert!(plain.contains("schema/malformed"), "header missing:\n{plain}");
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
    assert!(plain.contains("schema/malformed"), "header missing:\n{plain}");
    // Non-TTY output must not expose the frontmatter body.
    assert!(
        !plain.contains("file(required, match"),
        "frontmatter excerpt leaked to non-tty:\n{plain}"
    );
}

#[test]
fn renders_lifecycle_evaluation_error_for_success_when() {
    // An evaluation failure reports the authored guard and its raised reason.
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

    assert!(plain.contains("expression/invalid-type"), "header missing:\n{plain}");
    assert!(plain.contains("success"), "event name missing:\n{plain}");
    assert!(plain.contains("success.when"), "surface label missing:\n{plain}");
    // Producer prose is not rendered; without a typed cause the template
    // gives its fallback guidance.
    assert!(plain.contains("could not be evaluated"), "fallback missing:\n{plain}");
    assert!(plain.starts_with("■ Error:"), "an evaluation failure is an error entry:\n{plain}");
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

    assert!(plain.contains("expression/invalid-type"), "header missing:\n{plain}");
    assert!(plain.contains("finalize"), "event name missing:\n{plain}");
    assert!(plain.contains("finalize.interpolation"), "surface label missing:\n{plain}");
    // Producer prose is not rendered; without a typed cause the template
    // gives its fallback guidance.
    assert!(plain.contains("could not be evaluated"), "fallback missing:\n{plain}");
}

#[test]
fn lifecycle_evaluation_error_is_plain_without_color() {
    // Piped error entries contain no terminal styling escapes.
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
    assert!(rendered.contains("expression/invalid-type"), "got:\n{rendered}");
}

#[test]
fn renders_frontmatter_parse_block_through_composition_error() {
    let yaml_err: biscuit_file::YamlParseError =
        biscuit_file::serde_yaml_ng::from_str::<biscuit_file::serde_yaml_ng::Value>(
            "prompt: |-\n    four spaces\n   three spaces\n",
        )
        .expect_err("malformed YAML should fail to parse");
    let ctx = biscuit_terminal::errors::SourceContext::new(
        tempfile::tempdir().unwrap().path().join("metadata.md"),
        PathBuf::from("metadata.md"),
        "prompt: |-\n    four spaces\n   three spaces\n".to_string(),
    );
    let md = MarkdownError::FrontmatterParse {
        ctx,
        source: yaml_err,
        fault: None,
    };
    let report: Report = eyre!(claudine::composition::CompositionError::FrontmatterParse(md));

    let rendered = try_render_block_report(&report, &width80()).expect("block error found");
    let plain = strip_escape_codes(&rendered);
    assert!(plain.contains("frontmatter/malformed") && plain.contains("did not find expected key"), "got:\n{plain}");
    assert!(!plain.contains("column"), "got:\n{plain}");
    assert!(plain.contains("metadata.md"), "got:\n{plain}");
}

/// Entries of one delivery and entries of two deliveries read the same: one
/// blank line above each, and never two.
#[test]
fn entries_are_one_blank_line_apart_within_and_across_deliveries() {
    let records: Vec<Diagnostic> = ["first", "second"].iter().map(|message| {
        Diagnostic::projected("body/empty", darkmatter::findings::Severity::Error, *message, None)
    }).collect();
    let term = Terminal::builder().width(80).color_depth(biscuit_terminal::discovery::detection::ColorDepth::None).build();
    let written = |batches: &[&[Diagnostic]]| batches.iter()
        .filter_map(|records| delivered_text(&document_entries_text(records, &term)))
        .map(|message| message + "\n")
        .collect::<String>();

    let text = written(&[&records]);
    assert_eq!(text, written(&[&records[..1], &records[1..]]));
    let lines: Vec<&str> = text.lines().collect();
    let headers: Vec<usize> = (0..lines.len()).filter(|&at| lines[at].starts_with("■ ")).collect();
    assert_eq!(headers.len(), 2, "{text}");
    for at in headers {
        assert!(lines[at - 1].is_empty() && (at == 1 || !lines[at - 2].is_empty()), "{text}");
    }
    assert!(delivered_text("").is_none() && delivered_text("\n").is_none(), "nothing is written for no entries");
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
    let source_dir = tempfile::tempdir().unwrap();
    let ctx = biscuit_terminal::errors::SourceContext::new(
        source_dir.path().join("metadata.md"),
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
    // The diagnostic text and the template's remedy still reach the user.
    assert!(
        rendered.contains("frontmatter/malformed"),
        "missing diagnostic: {rendered}"
    );
    // A paragraph may wrap inside the remedy, so compare it without layout.
    let words: String = rendered.chars().filter(|c| !c.is_whitespace() && *c != '┃').collect();
    assert!(
        words.contains("Thedocumentopenswith`----`,butafrontmatterfencemustbeexactly`---`.Changethefencelinesto`---`."),
        "missing remedy: {rendered}"
    );
    // The captured authored line remains visible without a terminal or file reread.
    let lines: Vec<&str> = rendered.lines().map(str::trim_end).collect();
    let placed = lines.iter().position(|line| *line == "┃ ▶ ----").unwrap_or_else(|| panic!("missing placed fence line: {rendered}"));
    assert_eq!(lines[placed - 2..placed], ["┃ metadata.md", "┃"], "{rendered}");
    assert_eq!(lines[placed + 1], "┃   ^", "{rendered}");
    assert!(!rendered.contains('│'), "a placed excerpt has no gutter: {rendered}");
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
        let active = match code { "provider.overlay_unsupported" => "agent/unsupported", "provider.overlay_failed" => "agent/launch-failed", _ => unreachable!() };
        assert!(plain.contains(active), "{active} missing:\n{plain}");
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

#[test]
fn non_utf8_argument_position_is_a_declared_numeric_fact() {
    let error = crate::argv::PartitionError::NonUtf8Argument { position: 3 };
    let event = selected_occurrence(&error).unwrap().finished();
    assert_eq!(event.facts().classification.as_str(), "command/invalid-value");
    assert_eq!(event.facts().detail()["position"], 3);
    assert!(event.facts().detail().get("context").is_none());
    assert!(event.message().contains("Argument 3 after the composition file"), "{}", event.message());
}

#[test]
fn early_argument_refusals_are_caller_events_without_a_request_snapshot() {
    use crate::argv::PartitionError;
    for (error, expected) in [
        (PartitionError::SwitchBeforeFile { subcommand:"sequence".into(), switch:"--budget-ledger".into() }, "command/invalid-value"),
        (PartitionError::SeparatorBeforeFile { subcommand:"compose".into() }, "command/invalid-value"),
        (PartitionError::NonUtf8Argument { position:3 }, "command/invalid-value"),
        (PartitionError::RemovedSequenceFailFast, "parameters/removed"),
    ] {
        let event = selected_occurrence(&error).unwrap().finished();
        let value = serde_json::to_value(event.as_ref()).unwrap();
        assert_eq!(value["code"], expected);
        assert_eq!(value["origin"], "caller");
        assert_eq!(value["disposition"], "correctable");
        assert!(value.get("location").is_none());
        assert!(!event.message().contains("The message for this event could not be prepared."));
    }
    let missing = crate::argv::MissingWrapperOptionValue { option:"--model".into() };
    let value = serde_json::to_value(selected_occurrence(&missing).unwrap().finished()).unwrap();
    assert_eq!(value["code"], "parameters/missing");
    assert_eq!(value["detail"]["option"], "--model");
    let secret = PartitionError::SwitchBeforeFile { subcommand:"compose".into(), switch:"--password=hunter2222".into() };
    assert!(!serde_json::to_string(selected_occurrence(&secret).unwrap().finished().as_ref()).unwrap().contains("hunter2222"));
}

/// F1/L1: CLI ownership errors retain caller identity before a request exists.
#[test]
fn ownership_refusals_preserve_typed_caller_fields_without_source_guesses() {
    use claudine::composition::ownership::{AmbiguousSwitch, MismatchKind, OwnershipError, TailMismatch};
    let cases = [
        (OwnershipError::ReservedArgv, Some("argv"), None),
        (OwnershipError::Ambiguous(AmbiguousSwitch { switch: "--mode".into(), readings: vec![] }), None, Some("--mode")),
        (OwnershipError::ContestedSetter { switch: "--mode".into(), key: "topic".into() }, Some("topic"), Some("--mode")),
        (OwnershipError::Mismatch(TailMismatch { provider: claudine::provider::Provider::Codex, command_path: vec![], switch: "--model".into(), kind: MismatchKind::MissingValue, value: None, declared_setter: None }), None, Some("--model")),
    ];
    for (error, property, option) in cases {
        let value = serde_json::to_value(selected_occurrence(&error).unwrap().finished()).unwrap();
        assert_eq!(value["code"], "command/invalid-value");
        assert_eq!(value["origin"], "caller");
        assert_eq!(value["disposition"], "correctable");
        assert_eq!(value["detail"]["property"].as_str(), property);
        assert_eq!(value["detail"]["option"].as_str(), option);
        assert!(!value["message"].as_str().unwrap().contains(&error.to_string()), "{value:#}");
        assert!(value.get("location").is_none());
    }
}

/// F1/L1: duration and retired-option refusals retain caller facts, with no file.
#[test]
fn duration_and_retired_flags_are_caller_entries_at_the_parse_boundary() {
    for (option, allow_zero) in [("--timeout", false), ("--step-timeout", false), ("--stall-timeout", true)] {
        let error = crate::commands::compose::parse_duration_flag("abc", option, allow_zero).unwrap_err();
        let value = serde_json::to_value(selected_occurrence(&error).unwrap().finished()).unwrap();
        assert_eq!(value["code"], "command/invalid-value");
        assert_eq!(value["origin"], "caller");
        assert_eq!(value["detail"]["option"], option);
        assert_eq!(value["detail"]["value"], "abc");
        assert!(value.get("location").is_none());
        assert!(value["detail"].get("file").is_none());
        assert!(crate::commands::compose::parse_duration_flag("1s", option, allow_zero).is_ok());
        assert_eq!(crate::commands::compose::parse_duration_flag("0s", option, allow_zero).is_ok(), allow_zero);
    }
    for flag in ["--compose", "--frontmatter-prompt", "--prompt-file"] {
        let report = crate::commands::wrap::reject_retired_composition_flags(&[flag.to_string()]).unwrap_err();
        let value = serde_json::to_value(selected_occurrence(report.as_ref()).unwrap().finished()).unwrap();
        assert_eq!(value["code"], "parameters/removed");
        assert_eq!(value["origin"], "caller");
        assert_eq!(value["detail"]["option"], flag);
        assert_eq!(value["detail"]["reason"], "removed_option");
        assert!(value["message"].as_str().unwrap().contains("has been removed"));
        assert!(value.get("location").is_none());
    }
}

mod parameters_proofs {
    use darkmatter::user_events::producer_contracts::check_occurrence;

    use super::*;

    /// The walker's occurrence for `error`: its token, its producer claim,
    /// and a message from its template rather than the native sentence.
    fn proven(error: &(dyn StdError + 'static), code: &str, reason: &str) -> serde_json::Value {
        let occurrence = selected_occurrence(error).expect("a classified CLI argument failure");
        assert_eq!(occurrence.facts().classification.as_str(), code, "{error}");
        assert_eq!(occurrence.facts().detail()["reason"], reason, "{error}");
        check_occurrence("claudine.cli_arguments", &occurrence).unwrap_or_else(|mismatch| panic!("{error}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code");
        assert_ne!(event.message(), "The message for this event could not be prepared.", "{:#?}", event.facts());
        assert!(!event.message().contains(&error.to_string()), "the native message is not quoted: {}", event.message());
        occurrence.facts().detail().clone()
    }

    #[test]
    fn a_removed_fail_fast_switch_names_the_option() {
        let detail = proven(&crate::argv::PartitionError::RemovedSequenceFailFast, "parameters/removed", "removed_option");
        assert_eq!(detail["option"], "--fail-fast");
    }

    #[test]
    fn a_retired_composition_flag_names_the_flag() {
        let error = crate::commands::wrap::flags::RetiredCompositionFlag { flag: "--compose", replacement: "pass the file as the first argument" };
        let detail = proven(&error, "parameters/removed", "removed_option");
        assert_eq!(detail["option"], "--compose");
    }

    #[test]
    fn an_option_without_its_value_names_the_option() {
        let error = crate::argv::MissingWrapperOptionValue { option: "-m".into() };
        let detail = proven(&error, "parameters/missing", "missing_option_value");
        assert_eq!(detail["option"], "-m");
    }
}

/// F2/L1: the CLI's own `command/*` refusals send a token and typed operands,
/// and their templates, not the native sentences, write the message.
mod results_proofs {
    use darkmatter::user_events::producer_contracts::check_occurrence;

    use super::*;

    fn proven_by(producer: &str, occurrence: &darkmatter::user_events::catalog::EventOccurrence, native: &str, code: &str, reason: &str)
        -> (serde_json::Value, String) {
        assert_eq!(occurrence.facts().classification.as_str(), code, "{native}");
        assert_eq!(occurrence.facts().detail()["reason"], reason, "{native}: {:#?}", occurrence.facts().detail());
        check_occurrence(producer, occurrence).unwrap_or_else(|mismatch| panic!("{native}: {mismatch}"));
        let event = occurrence.finished();
        assert_ne!(event.title(), code, "the title fell back to the bare code");
        assert_ne!(event.message(), "The message for this event could not be prepared.", "{:#?}", event.facts());
        assert!(!event.message().contains(native), "the native message is quoted: {}", event.message());
        (occurrence.facts().detail().clone(), event.message().to_string())
    }

    fn proven(error: &(dyn StdError + 'static), code: &str, reason: &str) -> (serde_json::Value, String) {
        let occurrence = selected_occurrence(error).expect("a classified CLI argument failure");
        proven_by("claudine_cli.cli_arguments", &occurrence, &error.to_string(), code, reason)
    }

    #[test]
    fn argument_order_refusals_name_the_command_and_switch() {
        use crate::argv::PartitionError;
        let (detail, message) = proven(&PartitionError::SwitchBeforeFile { subcommand: "compose".into(), switch: "--model=opus".into() },
            "command/invalid-value", "switch_before_file");
        assert_eq!((detail["command"].as_str(), detail["option"].as_str()), (Some("compose"), Some("--model")));
        assert!(message.contains("claudine compose <file>"), "{message}");
        proven(&PartitionError::SeparatorBeforeFile { subcommand: "sequence".into() }, "command/invalid-value", "separator_before_file");
        let (detail, _) = proven(&PartitionError::NonUtf8Argument { position: 2 }, "command/invalid-value", "non_utf8_argument");
        assert_eq!(detail["position"], 2);
    }

    #[test]
    fn mode_scope_and_duration_refusals_send_their_operands() {
        use crate::commands::wrap::wrapper_stages::TimeoutModeRefusal;
        proven(&crate::commands::mcp::RepoScopeRequired { command: "mcp list", option: "--repo" }, "command/invalid-value", "repo_scope_required");
        proven(&TimeoutModeRefusal::Interactive { option: "--timeout" }, "command/invalid-value", "timeout_with_interactive");
        proven(&TimeoutModeRefusal::NonInteractiveRequired { option: "--timeout" }, "command/invalid-value", "timeout_needs_non_interactive");
        let error = crate::commands::compose::parse_duration_flag("abc", "--timeout", false).unwrap_err();
        let (detail, _) = proven(&error, "command/invalid-value", "invalid_duration");
        assert_eq!((&detail["duration_fault"], detail.get("unit"), detail.get("parser_message")), (&serde_json::json!("no_number"), None, None), "{detail:#}");
        let error = crate::commands::compose::parse_duration_flag("5x", "--timeout", false).unwrap_err();
        let (detail, message) = proven(&error, "command/invalid-value", "invalid_duration");
        assert_eq!((&detail["duration_fault"], &detail["unit"]), (&serde_json::json!("unknown_unit"), &serde_json::json!("x")), "{detail:#}");
        assert!(message.contains("Its unit (x) is not seconds, minutes, or hours.") && !message.contains("expected one of"), "{message}");
        let error = crate::commands::compose::parse_duration_flag("0s", "--timeout", false).unwrap_err();
        let (detail, message) = proven(&error, "command/invalid-value", "zero_duration");
        assert_eq!(detail["value"], "0s");
        assert!(message.contains("it must be greater than zero"), "{message}");
    }

    #[test]
    fn setter_refusals_select_their_own_command_codes() {
        use crate::commands::compose::CallerSetterError;
        let malformed = crate::commands::compose::merge_set_overrides(Some("{name:"), serde_json::Map::new(), Vec::new()).unwrap_err();
        let (detail, _) = proven(malformed.as_ref(), "command/malformed", "set_malformed");
        assert!(detail["parser_message"].as_str().is_some_and(|text| !text.is_empty() && !text.starts_with("JSON5 parse error")), "{detail:#}");
        let (detail, message) = proven(&CallerSetterError::WrongSetType("array"), "command/invalid-type", "set_not_object");
        assert_eq!((detail["expected_type"].as_str(), detail["actual_type"].as_str()), (Some("object"), Some("array")));
        assert!(message.contains("but it received an array"), "{message}");
        proven(&CallerSetterError::EmptyKey, "command/invalid-value", "empty_setter_key");
        proven(&CallerSetterError::MissingFile, "command/invalid-value", "missing_file");
    }

    #[test]
    fn wrapper_switch_refusals_send_their_operands() {
        use crate::commands::wrap::flags::WrapperArgumentError;
        use claudine::provider::Provider;
        for (error, reason) in [
            (WrapperArgumentError::InteractiveTerminalRequired { option: "--edit" }, "interactive_terminal_required"),
            (WrapperArgumentError::DirectYolo { provider: Provider::Codex, argument: "--full-auto".into() }, "direct_yolo"),
            (WrapperArgumentError::InteractivePromptConflict { provider: Provider::Gemini, option: "-i" }, "interactive_prompt_conflict"),
            (WrapperArgumentError::ApprovalModeConflict { provider: Provider::Gemini, value: "plan".into() }, "approval_mode_conflict"),
        ] {
            let occurrence = selected_occurrence(&error).expect("a captured wrapper refusal");
            proven_by("claudine_cli.wrapper_arguments", &occurrence, &error.to_string(), "command/invalid-value", reason);
        }
    }

    #[test]
    fn ownership_refusals_list_each_providers_reading() {
        use claudine::composition::ownership::{AmbiguousSwitch, MismatchKind, OwnershipError, SwitchReading, TailMismatch};
        use claudine::provider::Provider;
        let reading = |provider, takes_word| SwitchReading { provider, value: claudine::provider::SwitchValue::None, takes_word };
        let error = OwnershipError::Ambiguous(AmbiguousSwitch { switch: "--mode".into(),
            readings: vec![reading(Provider::Codex, true), reading(Provider::Claude, false)] });
        let (detail, message) = proven(&error, "command/invalid-value", "ambiguous_switch");
        assert_eq!(detail["readings"], serde_json::json!([{"provider":"codex", "accepts":"none", "takes_word":true}, {"provider":"claude", "accepts":"none", "takes_word":false}]));
        let codex = message.find("codex takes no value, so it takes the word as the switch's value").unwrap_or_else(|| panic!("{message}"));
        let claude = message.find("claude takes no value, so it leaves the word to Claudine").unwrap_or_else(|| panic!("{message}"));
        assert!(codex < claude, "{message}");
        proven(&OwnershipError::ReservedArgv, "command/invalid-value", "reserved_argv");
        proven(&OwnershipError::ContestedSetter { switch: "--mode".into(), key: "topic".into() }, "command/invalid-value", "contested_setter");
        let (detail, _) = proven(&OwnershipError::Mismatch(TailMismatch { provider: Provider::Codex, command_path: vec![], switch: "--model".into(),
            kind: MismatchKind::AttachedOnly, value: Some("x".into()), declared_setter: None }), "command/invalid-value", "tail_mismatch");
        assert_eq!((detail["provider"].as_str(), detail["failure"].as_str(), detail["value"].as_str()), (Some("codex"), Some("attached_only"), Some("x")));
        let (detail, message) = proven(&OwnershipError::Mismatch(TailMismatch { provider: Provider::Codex, command_path: vec!["exec".into()],
            switch: "--image".into(), kind: MismatchKind::TooFewValues { min: 2, given: 1 }, value: None, declared_setter: None }),
            "command/invalid-value", "tail_mismatch");
        assert_eq!((detail["minimum"].as_u64(), detail["count"].as_u64(), detail["provider_command"].as_str()), (Some(2), Some(1), Some("exec")));
        assert!(message.contains("needs at least 2 values, and 1 were forwarded"), "{message}");
        let (detail, message) = proven(&OwnershipError::Mismatch(TailMismatch { provider: Provider::Codex, command_path: vec![], switch: "-c".into(),
            kind: MismatchKind::MissingValue, value: None, declared_setter: Some("phase".into()) }), "command/invalid-value", "tail_mismatch");
        assert_eq!(detail["property"], "phase");
        assert!(message.contains("The `phase` setter after it is a parameter the document declares"), "{message}");
    }
}
