//! Tests for composition errors.

use crate::diagnostics::DiagnosticSnapshotExt;
use super::*;

fn source_from(text: &str) -> ResolvedCompositionSource {
    ResolvedCompositionSource {
        original_ref: "review.md".to_string(),
        resolved_path: PathBuf::from("review.md"),
        original_text: text.to_string(),
        markdown: text.to_string().into(),
    }
}

#[test]
fn visible_error_paths_use_portable_spelling() {
    let err = CompositionError::SchemaLoad {
        diagnostics: Vec::new(),
        source_path: PathBuf::from(r"C:\repo\prompts\review.md"),
        message: "did not resolve".to_string(),
    };

    assert!(err.to_string().contains("C:/repo/prompts/review.md"));
    assert_eq!(
        err.detail()["source_path"],
        serde_json::json!("C:/repo/prompts/review.md")
    );
}

#[test]
fn file_link_uses_encoded_url_and_portable_label() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("a b#%.md");
    let link = super::render::render_file_link(&path);

    assert!(link.contains("a%20b%23%25.md"), "expected encoded URL: {link}");
    assert!(
        link.contains(&biscuit_terminal::components::prose::Prose::escape_text(
            &biscuit_file::to_forward_slash_string(&path)
        )),
        "expected escaped portable label: {link}"
    );
}

#[test]
fn file_link_absolutizes_a_missing_relative_path() {
    let link = super::render::render_file_link(Path::new("missing-relative-prompt.md"));

    assert!(link.contains("<a href=\"file://"), "expected file URL: {link}");
    assert!(link.contains("missing-relative-prompt.md"), "expected label: {link}");
}

#[test]
fn enrich_wraps_lifecycle_nested_span_with_excerpt() {
    let source = source_from(
        "---\nreview_file: x\nsuccess:\n    message: \"{{ ok ? 'at {{review_file}}' : 'x' }}\"\n---\nbody\n",
    );
    let err = CompositionError::LifecycleNestedSpanInLiteral {
        source_path: PathBuf::from("review.md"),
        property: "success.message".to_string(),
        literal: "'at {{review_file}}'".to_string(),
        nested: "{{review_file}}".to_string(),
        suggestion: Some("ok ? 'at ' + review_file : 'x'".to_string()),
    }
    .enrich_frontmatter(&source, true);

    assert!(matches!(err, CompositionError::WithFrontmatter { .. }));
    assert!(err.frontmatter_excerpt().is_some());
    // Display still delegates to the inner nested-span diagnostic.
    assert!(err.to_string().contains("nests `{{review_file}}`"), "got: {err}");
}

#[test]
fn enrich_is_noop_for_unrelated_error() {
    let source = source_from("---\ntitle: x\n---\nbody\n");
    let err = CompositionError::NoRunnableProviders.enrich_frontmatter(&source, true);
    assert!(matches!(err, CompositionError::NoRunnableProviders));
}

#[test]
fn already_emitted_wraps_once_and_delegates_display() {
    let err = CompositionError::LifecycleEvaluationError {
        source_path: PathBuf::from("review.md"),
        event: "success".to_string(),
        surface: "when".to_string(),
        message: "boom".to_string(),
        property: None,
        reason: Default::default(),
        cause: None,
    };
    let display = err.to_string();
    let marked = err.already_emitted();
    assert!(marked.is_already_emitted());
    // Display still delegates to the inner evaluation error.
    assert_eq!(marked.to_string(), display);
    // Idempotent: re-marking does not double-wrap.
    let again = marked.already_emitted();
    match &again {
        CompositionError::LifecycleEvaluationAlreadyEmitted { inner } => {
            assert!(
                !inner.is_already_emitted(),
                "must not nest the already-emitted wrapper"
            );
        }
        other => panic!("expected LifecycleEvaluationAlreadyEmitted, got {other:?}"),
    }
}

#[test]
fn a_break_outside_a_loop_renders_as_its_own_error_not_as_a_crashed_expression() {
    use biscuit_terminal::prelude::TerminalRenderable;
    use biscuit_terminal::terminal::Terminal;
    let unowned = CompositionError::LifecycleBreakWithoutLoop {
        source_path: PathBuf::from("review.md"),
        property: "start[0].break".to_string(),
    };
    let err = CompositionError::LifecycleEvaluationError {
        source_path: PathBuf::from("review.md"),
        event: "start".to_string(),
        surface: "break".to_string(),
        message: unowned.to_string(),
        property: Some("start[0].break".to_string()),
        reason: LifecycleEvaluationReason::BreakWithoutLoop,
        cause: None,
    };
    // A pinned terminal: at `ColorDepth::None` inline code keeps its literal
    // backticks, so an ambient `Terminal::default()` failed on Windows runners.
    let term = Terminal::new_optimistic(80);
    let rendered = strip_escape_codes(err.status_block(&term).render(&term));
    let prose = rendered.replace('┃', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(prose.contains("lifecycle break outside a loop"), "{prose}");
    assert!(prose.contains("fired outside any loop"), "{prose}");
    assert!(!prose.contains("crashed expression"), "{prose}");
}

#[test]
fn enrich_is_idempotent() {
    let source = source_from("---\ntitle: x\nprompt: 42\n---\nbody\n");
    let err = CompositionError::PromptPropertyWrongType("number".to_string())
        .enrich_frontmatter(&source, true)
        .enrich_frontmatter(&source, true);
    // Wrapped exactly once — the inner is the bare wrong-type error.
    match err {
        CompositionError::WithFrontmatter { inner, .. } => {
            assert!(matches!(*inner, CompositionError::PromptPropertyWrongType(_)));
        }
        other => panic!("expected WithFrontmatter, got: {other:?}"),
    }
}

#[test]
fn enrich_omits_the_excerpt_when_nothing_is_locatable() {
    // `prompt` is absent by definition, so there is no line to focus.
    let source = source_from("---\ntitle: x\n---\nbody\n");
    let err = CompositionError::PromptPropertyMissing.enrich_frontmatter(&source, true);
    assert!(matches!(err, CompositionError::PromptPropertyMissing), "got: {err:?}");

    // A body-rooted compose failure points into the body, not the frontmatter.
    let err = CompositionError::ComposeFailed(MarkdownError::Interpolation {
        key: None,
        expression: "nope".to_string(),
        source: Box::new(darkmatter::markdown::SourceRef::Effective {
            rendered: "nope".to_string(),
            origin_key: None,
        }),
        cause: Box::new(darkmatter::markdown::compose::expression::ExpressionError::Parse(
            "boom".into(),
        )),
    })
    .enrich_frontmatter(&source, true);
    assert!(err.frontmatter_excerpt().is_none(), "got: {err:?}");

    // A schema problem on an undeclared, unset property.
    let err = CompositionError::SchemaValidation {
        source_path: PathBuf::from("review.md"),
        message: "invalid".to_string(),
        problems: vec!["/nope".to_string()],
        violations: Vec::new(),
        failures: Vec::new(),
    }
    .enrich_frontmatter(&source, true);
    assert!(err.frontmatter_excerpt().is_none(), "got: {err:?}");
}

#[test]
fn enrich_frontmatter_fence_mismatch_attaches_excerpt() {
    let source = source_from(
        "----\nname: cross-platform\ndescription: near-miss fence\n----\n# Body\n",
    );
    let ctx = biscuit_terminal::errors::SourceContext::new(
        PathBuf::from("review.md"),
        PathBuf::from("review.md"),
        source.original_text.clone(),
    );
    let md_err = MarkdownError::FrontmatterFenceMismatch {
        ctx: Box::new(ctx),
        found: "----".to_string(),
        line: 1,
    };
    let err = CompositionError::FrontmatterParse(md_err).enrich_frontmatter(&source, true);

    assert!(
        matches!(err, CompositionError::WithFrontmatter { .. }),
        "expected WithFrontmatter wrapper, got: {err:?}"
    );
    assert!(err.frontmatter_excerpt().is_some(), "expected excerpt attached");
}

#[test]
fn enrich_frontmatter_fence_mismatch_highlights_line_one() {
    let source = source_from(
        "----\nname: cross-platform\ndescription: near-miss fence\n----\n# Body\n",
    );
    let ctx = biscuit_terminal::errors::SourceContext::new(
        PathBuf::from("review.md"),
        PathBuf::from("review.md"),
        source.original_text.clone(),
    );
    let md_err = MarkdownError::FrontmatterFenceMismatch {
        ctx: Box::new(ctx),
        found: "----".to_string(),
        line: 1,
    };
    let err = CompositionError::FrontmatterParse(md_err).enrich_frontmatter(&source, true);
    let excerpt = err.frontmatter_excerpt().expect("excerpt attached");
    assert_eq!(
        excerpt.highlight_line(),
        Some(1),
        "line 1 should be highlighted"
    );
}

#[test]
fn enrich_frontmatter_parse_error_windows_the_reported_line() {
    let source = source_from("---\nprompt: |-\n    four spaces\n   three spaces\n---\nbody\n");
    let yaml_err: biscuit_file::YamlParseError =
        biscuit_file::serde_yaml_ng::from_str::<biscuit_file::serde_yaml_ng::Value>(
            "prompt: |-\n    four spaces\n   three spaces\n",
        )
        .expect_err("malformed YAML should fail to parse");
    let ctx = biscuit_terminal::errors::SourceContext::new(
        PathBuf::from("review.md"),
        PathBuf::from("review.md"),
        source.original_text.clone(),
    );
    let md_err = MarkdownError::FrontmatterParse {
        ctx,
        source: yaml_err,
        fault: None,
    };
    let err = CompositionError::FrontmatterParse(md_err).enrich_frontmatter(&source, true);

    let excerpt = err.frontmatter_excerpt().expect("a located parse error is excerpted");
    // The parser reports YAML line 3 (`   three spaces`), which is source line 4.
    assert_eq!(excerpt.highlighted_lines(), vec![4]);
}

#[test]
fn enrich_frontmatter_interpolation_focuses_on_receiving_key() {
    use darkmatter::markdown::SourceRef;
    use darkmatter::markdown::compose::expression::ExpressionError;

    // A whole-value interpolation failure naming a receiving key must focus
    // the excerpt on that key's line, not dump the whole frontmatter block.
    let source = source_from(
        "---\n$schema:\n    spec: file(match(**/*spec*.md))\niteration: \"{{ frontmatter(spec, 'x') }}\"\n---\nbody\n",
    );
    let md_err = MarkdownError::Interpolation {
        key: Some("iteration".to_string()),
        expression: "frontmatter(spec, 'x')".to_string(),
        source: Box::new(SourceRef::Effective {
            rendered: "frontmatter(spec, 'x')".to_string(),
            origin_key: Some("iteration".to_string()),
        }),
        cause: Box::new(ExpressionError::Parse("boom".into())),
    };
    let err = CompositionError::ComposeFailed(md_err);
    assert!(
        matches!(
            err.frontmatter_block_spec(),
            Some(FrontmatterHighlight::Property(ref p)) if p == "iteration"
        ),
        "interpolation error must focus the excerpt on its receiving key"
    );

    let enriched = err.enrich_frontmatter(&source, true);
    assert!(
        enriched.frontmatter_excerpt().is_some(),
        "a focused excerpt must be attached"
    );
}

#[test]
fn enrich_schema_parse_highlights_offending_property_line() {
    // A grammar failure attributed to `spec` (bad `,` separator) must focus
    // the excerpt on the `$schema.spec` type-string line (line 3), not the
    // top-level `spec` value on line 4 and not the whole block.
    let source = source_from(
        "---\n$schema:\n    spec: file(required, match(**/*spec*.md))\nspec: \"x\"\n---\nbody\n",
    );
    let err = CompositionError::SchemaParse {
        diagnostics: Vec::new(),
        source_path: PathBuf::from("review.md"),
        property: Some("spec".to_string()),
        message: "expected `;` between constraints".to_string(),
        span: Some(14..15),
    }
    .enrich_frontmatter(&source, true);

    let excerpt = err.frontmatter_excerpt().expect("excerpt must attach");
    assert_eq!(
        excerpt.highlight_line(),
        Some(3),
        "must highlight the `$schema.spec` type-string line"
    );
    assert_ne!(
        excerpt.highlight_line(),
        Some(4),
        "must not highlight the unrelated top-level `spec` value line"
    );
}

#[test]
fn enrich_schema_parse_shape_falls_back_to_schema_parent_line() {
    // A whole-shape failure (no property, no span) highlights the `$schema`
    // parent line (line 2).
    let source = source_from("---\n$schema: 42\n---\nbody\n");
    let err = CompositionError::SchemaParse {
        diagnostics: Vec::new(),
        source_path: PathBuf::from("review.md"),
        property: None,
        message: "expected mapping, got integer".to_string(),
        span: None,
    }
    .enrich_frontmatter(&source, true);

    let excerpt = err.frontmatter_excerpt().expect("excerpt must attach");
    assert_eq!(excerpt.highlight_line(), Some(2));
}

#[test]
fn schema_parse_block_links_prompt_file_and_strips_when_no_color() {
    // The rendered body OSC8-links the prompt file when color is available,
    // and strips all escapes (no raw OSC8) at `ColorDepth::None`.
    let source_path = std::env::temp_dir().join("review.md");
    let err = CompositionError::SchemaParse {
        diagnostics: Vec::new(),
        source_path,
        property: Some("spec".to_string()),
        message: "expected `;` between constraints".to_string(),
        span: Some(14..15),
    };

    let color_term = Terminal::new_optimistic(80);
    let linked = err.report_block_error(&color_term);
    assert!(
        linked.contains("\x1b]8;;"),
        "color render must carry an OSC8 link; got: {linked:?}"
    );

    let plain_term = Terminal::builder()
        .width(80)
        .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
        .build();
    let plain = err.report_block_error(&plain_term);
    assert!(
        !plain.contains('\x1b'),
        "no-color render must strip escapes; got: {plain:?}"
    );
    assert!(
        plain.contains("review.md"),
        "plain render must still name the prompt file; got: {plain}"
    );
}

#[test]
fn loop_iteration_failed_display_surfaces_reason_and_iteration() {
    let err = CompositionError::LoopIterationFailed {
        event: Default::default(),
        iteration: 2,
        prompt_path: PathBuf::from("fixes/plan.md"),
        exit_code: 1,
        reason: "step_timeout after 30m of stream silence".to_string(),
        exit_reason: Some("step_timeout".to_string()),
        snapshot: None,
    };
    let rendered = err.to_string();
    assert!(
        rendered.contains("loop iteration 2 of fixes/plan.md"),
        "got: {rendered}"
    );
    assert!(
        rendered.contains("step_timeout after 30m of stream silence"),
        "got: {rendered}"
    );
    assert!(
        !rendered.contains("invalid loop definition"),
        "got: {rendered}"
    );
}

#[test]
fn loop_rate_limited_display_includes_reset_time_when_present() {
    let reset = DateTime::parse_from_rfc3339("2026-05-12T18:00:00Z")
        .unwrap()
        .with_timezone(&Utc);
    let err = CompositionError::LoopRateLimited {
        iteration: 1,
        prompt_path: PathBuf::from("plan.md"),
        provider: Some("k2p6".to_string()),
        model: Some("kimi-for-coding".to_string()),
        reset_at: Some(reset),
        message: Some("Usage limit reached for k2p6".to_string()),
    };
    let rendered = err.to_string();
    assert!(rendered.contains("k2p6"), "got: {rendered}");
    assert!(rendered.contains("resets at"), "got: {rendered}");
    assert!(rendered.contains("Usage limit reached"), "got: {rendered}");
}

#[test]
fn loop_rate_limited_display_omits_optional_fields_when_absent() {
    let err = CompositionError::LoopRateLimited {
        iteration: 3,
        prompt_path: PathBuf::from("plan.md"),
        provider: None,
        model: None,
        reset_at: None,
        message: None,
    };
    let rendered = err.to_string();
    assert!(
        rendered.starts_with("loop halted at iteration 3 of plan.md"),
        "got: {rendered}"
    );
    assert!(
        rendered.contains("provider rate limited"),
        "got: {rendered}"
    );
    // No reset clause when reset_at is absent
    assert!(!rendered.contains("resets at"), "got: {rendered}");
}

#[test]
fn loop_iteration_failed_falls_back_when_no_exit_reason() {
    let err = CompositionError::LoopIterationFailed {
        event: Default::default(),
        iteration: 4,
        prompt_path: PathBuf::from("plan.md"),
        exit_code: 1,
        reason: "provider exited non-zero".to_string(),
        exit_reason: None,
        snapshot: None,
    };
    let rendered = err.to_string();
    assert!(
        rendered.contains("provider exited non-zero"),
        "got: {rendered}"
    );
}

#[test]
fn loop_invalid_names_its_file_and_key() {
    // A loop configuration error names the file and the offending key, and
    // renders distinctly from the runtime-fault variants above.
    let err = CompositionError::LoopInvalid { fault: crate::composition::Fault::of(crate::composition::LoopRule::ConditionMissing),
        source_path: PathBuf::from("prompts/count.md"),
        property: "loop.max".to_string(),
        message: "`loop.max` must be greater than zero".to_string(),
    };
    assert_eq!(
        err.to_string(),
        "invalid loop definition (prompts/count.md): `loop.max` must be greater than zero"
    );
}

// -------------------------------------------------------------------------
// Schema errors
// -------------------------------------------------------------------------

#[test]
fn schema_load_display_includes_path_and_message() {
    let err = CompositionError::SchemaLoad {
        diagnostics: Vec::new(),
        source_path: PathBuf::from("prompts/plan.md"),
        message: "unsupported `http://` schema reference".to_string(),
    };
    let rendered = err.to_string();
    assert!(
        rendered.contains("prompts/plan.md"),
        "expected path in display: {rendered}"
    );
    assert!(
        rendered.contains("unsupported `http://`"),
        "expected message in display: {rendered}"
    );
}

#[test]
fn schema_validation_display_includes_message() {
    let err = CompositionError::SchemaValidation {
        source_path: PathBuf::from("prompts/plan.md"),
        message: "expected number, got string".to_string(),
        problems: vec!["/properties/count".to_string()],
        violations: Vec::new(),
        failures: Vec::new(),
    };
    let rendered = err.to_string();
    assert!(
        rendered.contains("expected number, got string"),
        "got: {rendered}"
    );
}

#[test]
fn missing_properties_display_lists_names_in_order() {
    let err = CompositionError::MissingProperties {
        source_path: PathBuf::from("prompts/plan.md"),
        missing: vec![
            MissingProperty {
                name: "target".to_string(),
                type_label: Some("string".to_string()),
                description: None,
                interactive_shape: None,
            },
            MissingProperty {
                name: "count".to_string(),
                type_label: Some("number".to_string()),
                description: None,
                interactive_shape: None,
            },
        ],
        frontmatter_description: None,
        pointer_paths: Vec::new(),
    };
    let rendered = err.to_string();
    assert!(
        rendered.contains("target, count"),
        "expected declaration-order names: {rendered}"
    );
    assert!(
        rendered.contains("properties"),
        "expected plural form for >1 missing: {rendered}"
    );
}

#[test]
fn missing_properties_display_uses_singular_for_one() {
    let err = CompositionError::MissingProperties {
        source_path: PathBuf::from("prompts/plan.md"),
        missing: vec![MissingProperty {
            name: "target".to_string(),
            type_label: Some("string".to_string()),
            description: None,
            interactive_shape: None,
        }],
        frontmatter_description: None,
        pointer_paths: Vec::new(),
    };
    let rendered = err.to_string();
    assert!(
        rendered.contains("property") && !rendered.contains("properties"),
        "expected singular form: {rendered}"
    );
}

#[test]
fn unsupported_interactive_schema_display_mentions_shape() {
    let err = CompositionError::UnsupportedInteractiveSchema {
        source_path: PathBuf::from("prompts/plan.md"),
        property: "config".to_string(),
        shape: "object".to_string(),
    };
    let rendered = err.to_string();
    assert!(rendered.contains("`config`"), "got: {rendered}");
    assert!(rendered.contains("object"), "got: {rendered}");
}

#[test]
fn missing_properties_status_block_includes_remediation_hint() {
    use biscuit_terminal::prelude::TerminalRenderable;
    use biscuit_terminal::terminal::Terminal;
    let err = CompositionError::MissingProperties {
        source_path: PathBuf::from("prompts/plan.md"),
        missing: vec![MissingProperty {
            name: "target".to_string(),
            type_label: Some("string".to_string()),
            description: Some("the target to act on".to_string()),
            interactive_shape: None,
        }],
        frontmatter_description: Some("Plan a feature".to_string()),
        pointer_paths: Vec::new(),
    };
    let block = err.status_block(&Terminal::default());
    let rendered = block.render(&Terminal::default());
    assert!(
        rendered.contains("Pass key=value")
            || rendered.contains("prompt_for_missing"),
        "expected remediation hint in rendered output: {rendered}"
    );
}

#[test]
fn sequence_missing_properties_status_block_lists_each_step() {
    use biscuit_terminal::prelude::TerminalRenderable;
    use biscuit_terminal::terminal::Terminal;
    let err = CompositionError::SequenceMissingProperties {
        failure_count: 2,
        failures: vec![
            SequenceMissingPropertiesEntry {
                subject: SequenceMissingSubject::Step { number: 1, name: "research".to_string() },
                source_path: PathBuf::from("prompts/seq.md"),
                missing: vec![MissingProperty {
                    name: "topic".to_string(),
                    type_label: Some("string".to_string()),
                    description: None,
                    interactive_shape: None,
                }],
                frontmatter_description: None,
                pointer_paths: Vec::new(),
            },
            SequenceMissingPropertiesEntry {
                subject: SequenceMissingSubject::Step { number: 2, name: "summarize".to_string() },
                source_path: PathBuf::from("prompts/seq.md"),
                missing: vec![MissingProperty {
                    name: "tone".to_string(),
                    type_label: Some("enum(formal|casual)".to_string()),
                    description: Some("the desired tone".to_string()),
                    interactive_shape: None,
                }],
                frontmatter_description: None,
                pointer_paths: Vec::new(),
            },
        ],
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };
    let block = err.status_block(&Terminal::default());
    let rendered = block.render(&Terminal::default());
    assert!(rendered.contains("Step 1"), "got: {rendered}");
    assert!(rendered.contains("Step 2"), "got: {rendered}");
    assert!(rendered.contains("topic"), "got: {rendered}");
    assert!(rendered.contains("tone"), "got: {rendered}");
    assert!(
        rendered.contains("research") && rendered.contains("summarize"),
        "got: {rendered}"
    );
}

#[test]
fn sequence_missing_properties_display_includes_failure_count() {
    let err = CompositionError::SequenceMissingProperties {
        failure_count: 3,
        failures: Vec::new(),
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };
    let rendered = err.to_string();
    assert!(rendered.contains("3 step(s) or document(s)"), "got: {rendered}");
}

// -------------------------------------------------------------------------
// Agent-resolution no-TTY abort body parity with the dry-run / TTY message
// -------------------------------------------------------------------------

use super::super::agent_message::{agent_state_breakdown, invalid_agent_message};
use super::super::types::AgentResolutionState;

const FILE_LINK: &str = "<a href=\"file:///doc.md\">doc.md</a>";

#[test]
fn no_tty_no_agent_body_matches_canonical_breakdown() {
    let state = AgentResolutionState::NoAgent;
    let body = render_agent_resolution_failed_body(&state, &[], FILE_LINK);
    assert_eq!(body, agent_state_breakdown(&state));
}

#[test]
fn no_tty_not_installed_body_matches_canonical_breakdown() {
    let state = AgentResolutionState::SingleNotInstalled {
        provider: Provider::Gemini,
    };
    let body = render_agent_resolution_failed_body(&state, &[Provider::Claude], FILE_LINK);
    assert_eq!(body, agent_state_breakdown(&state));
}

#[test]
fn no_tty_list_multiple_body_matches_canonical_breakdown() {
    // Regression: the old body used "the interactive picker would ask …",
    // which drifted from the dry-run cell wording.
    let state = AgentResolutionState::ListMultipleInstalled {
        installed: vec![Provider::Claude, Provider::Codex],
        not_installed: vec![Provider::Gemini],
        invalid: vec!["bad".into()],
    };
    let body = render_agent_resolution_failed_body(&state, &[Provider::Claude], FILE_LINK);
    assert_eq!(body, agent_state_breakdown(&state));
    assert!(
        body.contains("choose interactively between suggested Agents"),
        "got: {body}"
    );
    assert!(!body.contains("the interactive picker would ask"), "got: {body}");
}

#[test]
fn no_tty_zero_installed_body_matches_canonical_breakdown() {
    // Regression: the old body appended "the current session is not
    // interactive", which the TTY/dry-run message never showed.
    let state = AgentResolutionState::ZeroInstalledList {
        not_installed: vec![Provider::Gemini],
        invalid: vec!["bad".into()],
    };
    let body = render_agent_resolution_failed_body(&state, &[Provider::Claude], FILE_LINK);
    assert_eq!(body, agent_state_breakdown(&state));
    assert!(!body.contains("not interactive"), "got: {body}");
}

#[test]
fn no_tty_single_invalid_body_is_imperative_message_plus_installed_list() {
    let state = AgentResolutionState::SingleInvalid {
        hint: "nope".into(),
    };
    let body = render_agent_resolution_failed_body(&state, &[Provider::Claude], FILE_LINK);
    assert!(body.starts_with(&invalid_agent_message("nope", FILE_LINK)), "got: {body}");
    assert!(body.contains(&format!("- {}", Provider::Claude)), "got: {body}");
}

#[test]
fn no_tty_single_invalid_body_notes_no_agents_when_none_installed() {
    let state = AgentResolutionState::SingleInvalid {
        hint: "nope".into(),
    };
    let body = render_agent_resolution_failed_body(&state, &[], FILE_LINK);
    assert!(body.contains("no agents are installed"), "got: {body}");
}

#[test]
fn missing_properties_status_block_lists_pointer_paths_when_no_typed_metadata() {
    use biscuit_terminal::prelude::TerminalRenderable;
    use biscuit_terminal::terminal::Terminal;
    let err = CompositionError::MissingProperties {
        source_path: PathBuf::from("prompts/plan.md"),
        missing: Vec::new(),
        frontmatter_description: None,
        pointer_paths: vec!["/properties/target".to_string()],
    };
    let block = err.status_block(&Terminal::default());
    let rendered = block.render(&Terminal::default());
    assert!(
        rendered.contains("/properties/target"),
        "expected JSON pointer in rendered output: {rendered}"
    );
}

// -------------------------------------------------------------------------
// Inline-compose / sequence mismatch diagnostic (spec criteria 11-16)
// -------------------------------------------------------------------------

use biscuit_terminal::utils::escape_codes::strip_escape_codes;

fn mismatch_err() -> CompositionError {
    CompositionError::InlineComposeSequenceMismatch {
        source_path: PathBuf::from("prompts/greeting.md"),
    }
}

#[test]
fn mismatch_render_includes_diagnostic() {
    // The diagnostic names the document, both properties, and the `claudine
    // sequence` directive, without the retired `sections` advice. The
    // authored YAML block is appended separately by the CLI walker.
    let err = mismatch_err();
    let rendered = strip_escape_codes(err.report_block_error_optimistic(Some(80)));
    assert!(rendered.contains("greeting.md"), "document name: {rendered}");
    assert!(rendered.contains("prompt"), "names prompt: {rendered}");
    assert!(rendered.contains("sequence"), "names sequence: {rendered}");
    assert!(
        rendered.contains("claudine sequence"),
        "sequence directive: {rendered}"
    );
    assert!(!rendered.contains("sections"), "no sections advice: {rendered}");
}

#[test]
fn mismatch_plain_terminal_render_has_no_escape_bytes() {
    // A terminal with no color depth cannot display SGR styling or OSC 8
    // hyperlinks, so the rendered diagnostic must contain no escape byte at
    // all — otherwise redirected / `NO_COLOR` output is polluted.
    let mut term = Terminal::builder()
        .width(80)
        .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
        .build();
    term.is_nerd_font = Some(false);
    let err = mismatch_err();
    let rendered = err.report_block_error(&term);
    assert!(
        !rendered.contains('\x1b'),
        "plain render must contain no escape byte; got: {rendered:?}"
    );
    assert!(rendered.contains("greeting.md"), "got: {rendered}");
    assert!(rendered.contains("claudine sequence"), "got: {rendered}");
}

#[test]
fn mismatch_display_message_is_plain() {
    // The `#[error(...)]` summary is plain text with no rendering markup.
    let err = mismatch_err();
    let rendered = err.to_string();
    assert!(
        rendered.contains("cannot run a document configured as a sequence"),
        "got: {rendered}"
    );
    assert!(!rendered.contains('<'), "no markup in Display: {rendered}");
}

// -------------------------------------------------------------------------
// Phase 4: regression — hint inside block quote for composition errors
// -------------------------------------------------------------------------

#[test]
fn unsupported_interactive_schema_hint_appears_inside_block_quote_border() {
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let err = CompositionError::UnsupportedInteractiveSchema {
        source_path: PathBuf::from("prompts/review.md"),
        property: "spec".to_string(),
        shape: "(unknown)".to_string(),
    };
    let term = Terminal::new_optimistic(80);
    let rendered = strip_escape_codes(err.report_block_error(&term));

    let hint_token = "Pass the value with key=value";
    let hint_lines: Vec<&str> = rendered
        .lines()
        .filter(|l| l.contains(hint_token))
        .collect();
    assert!(
        !hint_lines.is_empty(),
        "hint text must appear in rendered output: {rendered}"
    );
    for hint_line in &hint_lines {
        assert!(
            hint_line.contains('┃'),
            "regression: hint must appear inside block quote border, got: {hint_line:?}\nfull output:\n{rendered}"
        );
    }

    let body_token = "cannot be collected interactively";
    assert!(
        rendered.contains(body_token),
        "body text must appear: {rendered}"
    );
}

#[test]
fn missing_properties_hint_appears_inside_block_quote_border() {
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let err = CompositionError::MissingProperties {
        source_path: PathBuf::from("prompts/plan.md"),
        missing: vec![MissingProperty {
            name: "target".to_string(),
            type_label: Some("string".to_string()),
            description: None,
            interactive_shape: None,
        }],
        frontmatter_description: None,
        pointer_paths: Vec::new(),
    };
    let term = Terminal::new_optimistic(80);
    let rendered = strip_escape_codes(err.report_block_error(&term));

    let hint_token = "Pass key=value";
    let hint_lines: Vec<&str> = rendered
        .lines()
        .filter(|l| l.contains(hint_token))
        .collect();
    assert!(
        !hint_lines.is_empty(),
        "hint text must appear in rendered output: {rendered}"
    );
    for hint_line in &hint_lines {
        assert!(
            hint_line.contains('┃'),
            "regression: hint must appear inside block quote border, got: {hint_line:?}\nfull output:\n{rendered}"
        );
    }
}

#[test]
fn resume_incompatible_status_block_names_each_changed_facet() {
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    use crate::composition::{SessionCompatibilityChange, SessionCompatibilityProperty};

    let err = CompositionError::LifecycleResumeIncompatible {
        source_path: PathBuf::from("prompts/deploy.md"),
        changed: vec![
            SessionCompatibilityChange {
                property: SessionCompatibilityProperty::Model,
                before: Some(serde_json::json!("opus")),
                after: None,
            },
            SessionCompatibilityChange {
                property: SessionCompatibilityProperty::WorkspaceCwd,
                before: Some(serde_json::json!("/repo")),
                after: Some(serde_json::json!("/elsewhere")),
            },
        ],
    };
    let term = Terminal::new_optimistic(80);
    let rendered = strip_escape_codes(err.report_block_error(&term));

    assert!(
        rendered.contains("model") && rendered.contains("workspace CWD"),
        "the diagnostic must name every changed facet: {rendered}"
    );
    assert!(
        rendered.to_lowercase().contains("retry"),
        "the diagnostic must recommend retry: {rendered}"
    );
    // `Display` (the log/JSON surface) names the properties by token.
    assert!(
        err.to_string().contains("(model, workspace_cwd)"),
        "{err}"
    );
}

#[test]
fn schema_load_hint_appears_inside_block_quote_border() {
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let err = CompositionError::SchemaLoad {
        diagnostics: Vec::new(),
        source_path: PathBuf::from("prompts/deploy.md"),
        message: "unsupported protocol".to_string(),
    };
    let term = Terminal::new_optimistic(80);
    let rendered = strip_escape_codes(err.report_block_error(&term));

    let hint_token = "Verify the $schema path";
    let hint_lines: Vec<&str> = rendered
        .lines()
        .filter(|l| l.contains(hint_token))
        .collect();
    assert!(
        !hint_lines.is_empty(),
        "hint text must appear in rendered output: {rendered}"
    );
    for hint_line in &hint_lines {
        assert!(
            hint_line.contains('┃'),
            "regression: hint must appear inside block quote border, got: {hint_line:?}\nfull output:\n{rendered}"
        );
    }
}

// -------------------------------------------------------------------------
// Phase 4: shell-expansion failure boundary fidelity
// -------------------------------------------------------------------------

fn shell_expansion_failed_err() -> CompositionError {
    use darkmatter::markdown::compose::ShellCommandOrigin;

    let content = "---\ntitle: Test\n---\n# Body\n\n::shell \"cmd-that-fails\"\n";
    let ctx = biscuit_terminal::errors::SourceContext::new(
        PathBuf::from("/repo/prompts/test.md"),
        PathBuf::from("prompts/test.md"),
        content,
    );
    let shell = ShellExpansionError::ExecutionFailed {
        ctx: Box::new(ctx),
        command: "cmd-that-fails".to_string(),
        code: 2,
        stdout: "".to_string(),
        stderr: "this command failed\nunknown flag --whatever".to_string(),
        origin: ShellCommandOrigin::Body { line: 6 },
    };
    CompositionError::ShellExpansionFailed {
        source_path: PathBuf::from("prompts/test.md"),
        error: Box::new(shell),
    }
}

#[test]
fn shell_expansion_failed_status_block_delegates_to_shell_error() {
    use biscuit_terminal::prelude::TerminalRenderable;

    let err = shell_expansion_failed_err();
    let term = Terminal::new_optimistic(80);
    let rendered = err.status_block(&term).render(&term);
    assert!(
        rendered.contains("ShellExpansionError"),
        "expected delegated shell-expansion header: {rendered}"
    );
    assert!(
        !rendered.contains("CompositionError"),
        "must not use the generic composition header: {rendered}"
    );
}

#[test]
fn shell_expansion_failed_preserves_rich_diagnostic() {
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let err = shell_expansion_failed_err();
    let term = Terminal::new_optimistic(80);
    let rendered = strip_escape_codes(err.report_block_error(&term));

    assert!(
        rendered.contains("line 6"),
        "expected file-relative line in diagnostic: {rendered}"
    );
    assert!(
        rendered.contains("this command failed"),
        "expected stderr text in diagnostic: {rendered}"
    );
    assert!(
        rendered.contains("::shell"),
        "expected source excerpt in diagnostic: {rendered}"
    );
    assert!(
        rendered.contains("cmd-that-fails"),
        "expected command name in diagnostic: {rendered}"
    );
}

#[test]
fn shell_expansion_failed_plain_terminal_has_no_escape_bytes() {
    let mut term = Terminal::builder()
        .width(80)
        .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
        .build();
    term.is_nerd_font = Some(false);

    let err = shell_expansion_failed_err();
    let rendered = err.report_block_error(&term);

    assert!(
        !rendered.contains('\x1b'),
        "plain render must contain no escape byte; got: {rendered:?}"
    );
    assert!(rendered.contains("line 6"), "got: {rendered}");
    assert!(rendered.contains("this command failed"), "got: {rendered}");
    assert!(rendered.contains("::shell"), "got: {rendered}");
}

/// Exercise the full Markdown → `map_compose_error` → `report_block_error`
/// path with a real failing `::shell` directive.
///
/// This complements the hand-built `shell_expansion_failed_err` tests by
/// proving that a captured `ExecutionFailed` from an actual subprocess
/// survives through `prepare_direct` and renders with file-relative line
/// numbers, the command's stderr, a source excerpt, and the composed
/// frontmatter block.
#[test]
fn shell_expansion_failed_via_real_markdown_preserves_rich_diagnostic() {
    use std::collections::{BTreeMap, HashSet};

    use biscuit_terminal::terminal::Terminal;
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    use super::super::prepare::{PrepareOptions, prepare_direct};
    use super::super::resolve::resolve_composition_source;

    let temp_dir = tempfile::TempDir::new().unwrap();
    let file_path = temp_dir.path().join("test.md");
    let executable = std::env::current_exe().expect("test executable path should be available");
    let executable = biscuit_file::to_forward_slash_string(&executable);
    let command = format!("\"{executable}\" --definitely-invalid-libtest-option");
    let approved_command = format!("{executable} --definitely-invalid-libtest-option");
    let content = format!(
        "---\ntitle: Shell demo\n---\n\nPre.\n\n::shell {command}\n\nPost.\n"
    );
    std::fs::write(&file_path, content).unwrap();

    let source = resolve_composition_source(file_path.to_str().unwrap(), &crate::test_support::snapshot()).unwrap();

    let mut approved = HashSet::new();
    approved.insert(approved_command);
    let options = PrepareOptions {
        lifecycle_group: None,
        defer_schema_verdict: false,
        set_overrides: None,
        data_override_keys: Default::default(),
        value_suppliers: Default::default(),
        sequence_binding: None,
        retry_overlay: Default::default(),
        data_defaults: Default::default(),
        caller_input_records: Default::default(),
        inherited: None,
        value_tiers: Default::default(),
        pre_approved_commands: Some(approved.into()),
        deferred_shell_roots: Default::default(),
        validate_deferred_shell_values: false,
        document_shell_values: None,
        env_overrides: BTreeMap::new(),
        perf_enabled: false,
        source_repo_root: None,
        shell_working_directory: None,
        prepared_context: Some(
            darkmatter::markdown::compose::ComposeContext::capture_for_content(
                temp_dir.path(),
                "",
            ),
        ),
        file_ref_fallback_dir: None,
        file_resolution_context: crate::test_support::context(),
        config_snapshot: None,
        name_coercion_keys: Vec::new(),
        allow_empty_body: false,
        passive: None,
        allow_missing_transclusions: false,
        invocation_context: None,
        document_epoch: None,
        attempt_pid: None,
        loop_values: None,
        slot_session: None,
    };

    let err = prepare_direct(&source, options).unwrap_err();
    let term = Terminal::new_optimistic(80);
    let rendered = strip_escape_codes(err.report_block_error(&term));

    assert!(
        rendered.contains("line 7"),
        "expected file-relative line in diagnostic: {rendered}"
    );
    assert!(
        rendered.contains("error:"),
        "expected captured rustc stderr text in diagnostic: {rendered}"
    );
    assert!(
        rendered.contains("::shell"),
        "expected source excerpt in diagnostic: {rendered}"
    );
    assert!(
        rendered.contains("title:") || rendered.contains("---"),
        "expected frontmatter block in diagnostic: {rendered}"
    );
}

#[test]
fn shell_expansion_detail_command_is_the_failed_command_not_source_path() {
    // `composition.shell_expansion` declares `command`. A handler reading
    // `detail["command"]` must get the authored shell command, never the
    // Markdown source path. `shell_expansion_failed_err` carries
    // `command: "cmd-that-fails"` and `source_path: "prompts/test.md"`.
    let detail = shell_expansion_failed_err().detail();
    assert_eq!(
        detail["command"],
        json!("cmd-that-fails"),
        "command must project the failed command, got: {detail}"
    );
}

#[test]
fn shell_expansion_detail_command_is_null_for_command_less_variant() {
    // `ParseDirective` carries no command, so `command` stays the seeded
    // JSON null rather than falling back to the source path.
    use darkmatter::markdown::compose::ShellCommandOrigin;

    let ctx = biscuit_terminal::errors::SourceContext::new(
        PathBuf::from("/repo/prompts/test.md"),
        PathBuf::from("prompts/test.md"),
        "---\ntitle: Test\n---\n",
    );
    let err = CompositionError::ShellExpansionFailed {
        source_path: PathBuf::from("prompts/test.md"),
        error: Box::new(ShellExpansionError::ParseDirective {
            ctx: Box::new(ctx),
            origin: ShellCommandOrigin::Body { line: 1 },
            message: "bad directive".to_string(),
            syntax: darkmatter::markdown::compose::shell_expansion::ShellSyntax::of(darkmatter::markdown::compose::shell_expansion::ShellSyntaxRule::Unparsed),
        }),
    };
    let detail = err.detail();
    assert_eq!(
        detail["command"],
        Value::Null,
        "command-less variant must leave `command` as JSON null, got: {detail}"
    );
}

// -------------------------------------------------------------------------
// New lifecycle action form errors (Phase 2)
// -------------------------------------------------------------------------

#[test]
fn lifecycle_short_form_removed_display_includes_rewrite() {
    let err = CompositionError::LifecycleShortFormRemoved {
        source_path: PathBuf::from("prompts/plan.md"),
        property: "success".to_string(),
        raw: "success(\"x\")".to_string(),
        rewrite: "success: \"x\"".to_string(),
    };
    let rendered = err.to_string();
    assert!(rendered.contains("short-form lifecycle action"), "got: {rendered}");
    assert!(rendered.contains("success(\"x\")"), "got: {rendered}");
    assert!(rendered.contains("success: \"x\""), "got: {rendered}");
    assert!(rendered.contains("prompts/plan.md"), "got: {rendered}");
}

#[test]
fn lifecycle_short_form_removed_status_block_is_escape_free_at_none() {
    use biscuit_terminal::discovery::detection::ColorDepth;
    use biscuit_terminal::terminal::Terminal;
    let err = CompositionError::LifecycleShortFormRemoved {
        source_path: PathBuf::from("prompts/plan.md"),
        property: "success".to_string(),
        raw: "success(\"x\")".to_string(),
        rewrite: "success: \"x\"".to_string(),
    };
    let term = Terminal {
        color_depth: ColorDepth::None,
        ..Terminal::new_optimistic(80)
    };
    let rendered = err.report_block_error(&term);
    assert!(
        !rendered.contains('\x1b'),
        "expected no escape codes at ColorDepth::None: {rendered}"
    );
    assert!(rendered.contains("short-form action removed"), "got: {rendered}");
    assert!(
        rendered.contains("Rewrite to positional form:"),
        "got: {rendered}"
    );
    assert!(rendered.contains("success:"), "got: {rendered}");
    assert!(rendered.contains("success: \"x\""), "got: {rendered}");
    assert!(!rendered.contains('\\'), "no escape backslash may leak: {rendered}");
}

#[test]
fn phase_1_plain_composition_error_block_snapshots() {
    use biscuit_terminal::discovery::detection::ColorDepth;

    let term = Terminal {
        color_depth: ColorDepth::None,
        ..Terminal::new_optimistic(80)
    };
    let short_form = CompositionError::LifecycleShortFormRemoved {
        source_path: PathBuf::from("prompts/plan.md"),
        property: "success".to_string(),
        raw: "success(\"x\")".to_string(),
        rewrite: "success: \"x\"".to_string(),
    }
    .report_block_error(&term);
    let selection = CompositionError::NoRunnableProviders.report_block_error(&term);

    assert_eq!(
        short_form,
        "⤫ CompositionError: short-form action removed\n\
┃ \n\
┃ Short-form lifecycle action `success(\"x\")` in `success` in\n\
┃ prompts/plan.md has been removed.\n\
┃ \n\
┃ Rewrite to positional form: `success: \"x\"`\n\
┃ \n\
┃ Use short form (`verb: value`) or long form (`verb: { param: value }`).\n\
┃ `verb(args)` is no longer accepted."
    );
    assert_eq!(
        selection,
        "⤫ CompositionError: composition failed\n\
┃ \n\
┃ no runnable providers available (all excluded or uninstalled)"
    );
}

#[test]
fn lifecycle_unknown_verb_display_includes_rewrite() {
    let err = CompositionError::LifecycleUnknownVerb {
        source_path: PathBuf::from("prompts/plan.md"),
        property: "success".to_string(),
        verb: "sucess".to_string(),
        rewrite: "did you mean `success`?".to_string(),
    };
    let rendered = err.to_string();
    assert!(rendered.contains("unknown lifecycle action"), "got: {rendered}");
    assert!(rendered.contains("sucess"), "got: {rendered}");
    assert!(rendered.contains("did you mean `success`?"), "got: {rendered}");
}

#[test]
fn lifecycle_wrong_arity_display_includes_message() {
    let err = CompositionError::LifecycleWrongArity { fault: darkmatter::lifecycle::error::ShapeFault::of(darkmatter::lifecycle::error::ShapeRule::Arity),
        source_path: PathBuf::from("prompts/plan.md"),
        property: "success".to_string(),
        verb: "set_frontmatter".to_string(),
        message: "expected 3 arguments [file, prop, value], got 1".to_string(),
    };
    let rendered = err.to_string();
    assert!(rendered.contains("set_frontmatter"), "got: {rendered}");
    assert!(rendered.contains("expected 3 arguments"), "got: {rendered}");
}

#[test]
fn lifecycle_multiple_actions_code_is_lifecycle_invalid() {
    // Regression: this cardinality variant used to fall through code()'s
    // catch-all to `composition.failed`, diverging from its sibling
    // `LifecycleActionOrder` which already mapped to the lifecycle family.
    let err = CompositionError::LifecycleMultipleLifecycleActions {
        source_path: PathBuf::from("prompts/plan.md"),
        property: "start".to_string(),
    };
    assert_eq!(err.code(), "composition.lifecycle_invalid");
}

#[test]
fn lifecycle_multiple_actions_detail_projects_property_and_message() {
    let err = CompositionError::LifecycleMultipleLifecycleActions {
        source_path: PathBuf::from("prompts/plan.md"),
        property: "start".to_string(),
    };
    let detail = err.detail();
    assert_eq!(
        detail["property"],
        json!("start"),
        "property must project the offending event name, got: {detail}"
    );
    // No dedicated `message` field on this variant, so the synthesized
    // value must be a present, non-null string.
    assert!(
        detail["message"].is_string(),
        "message must be a present non-null string, got: {detail}"
    );
}

#[test]
fn lifecycle_action_order_detail_projects_property_and_message() {
    // The named counterpart in the review: it too lacked an explicit
    // detail() arm and only got `property: null`. Guard it per-variant.
    let err = CompositionError::LifecycleActionOrder {
        source_path: PathBuf::from("prompts/plan.md"),
        property: "start".to_string(),
    };
    assert_eq!(err.code(), "composition.lifecycle_invalid");
    let detail = err.detail();
    assert_eq!(detail["property"], json!("start"), "got: {detail}");
    assert!(detail["message"].is_string(), "got: {detail}");
}

#[test]
fn lifecycle_object_data_positional_display_mentions_interpolation() {
    let err = CompositionError::LifecycleObjectDataThroughInterpolationPositional {
        source_path: PathBuf::from("prompts/plan.md"),
        property: "success".to_string(),
        verb: "merge_frontmatter".to_string(),
    };
    let rendered = err.to_string();
    assert!(rendered.contains("merge_frontmatter"), "got: {rendered}");
    assert!(rendered.contains("whole-value"), "got: {rendered}");
    assert!(rendered.contains("{{ ... }}"), "got: {rendered}");
}

#[test]
fn lifecycle_object_data_parameter_display_mentions_param() {
    let err = CompositionError::LifecycleObjectDataThroughInterpolationParameter {
        source_path: PathBuf::from("prompts/plan.md"),
        property: "success".to_string(),
        verb: "set_frontmatter".to_string(),
        param: "value".to_string(),
    };
    let rendered = err.to_string();
    assert!(rendered.contains("set_frontmatter"), "got: {rendered}");
    assert!(rendered.contains("parameter `value`"), "got: {rendered}");
}

#[test]
fn removed_grammar_names_the_path_spelling_and_replacement() {
    let err = CompositionError::RemovedGrammar { spelling: Box::new(crate::composition::RemovedSpelling::LoopFailFast),
        source_path: PathBuf::from("prompts/plan.md"),
        path: "start.stack".to_string(),
        removed: "stack".to_string(),
        replacement: "write the event as an ordered action list".to_string(),
        site: None,
    };
    assert_eq!(err.code(), "composition.lifecycle_invalid");
    assert!(matches!(
        err.frontmatter_block_spec(),
        Some(FrontmatterHighlight::Property(ref property)) if property == "start.stack"
    ));
    let rendered = render(&err);
    assert!(rendered.contains("start.stack"), "got: {rendered}");
    assert!(rendered.contains("removed"), "got: {rendered}");
    assert!(rendered.contains("ordered action list"), "got: {rendered}");
}

#[test]
fn new_lifecycle_errors_get_frontmatter_excerpt() {
    let source = source_from(
        "---\nsuccess:\n    sucess: \"x\"\n---\nbody\n",
    );
    let err = CompositionError::LifecycleUnknownVerb {
        source_path: PathBuf::from("review.md"),
        property: "success".to_string(),
        verb: "sucess".to_string(),
        rewrite: "did you mean `success`?".to_string(),
    }
    .enrich_frontmatter(&source, true);

    assert!(matches!(err, CompositionError::WithFrontmatter { .. }));
    assert!(err.frontmatter_excerpt().is_some());
}

// -------------------------------------------------------------------------
// Phase 1 autocomplete error variants
// -------------------------------------------------------------------------

#[test]
fn autocomplete_no_matches_display_includes_query() {
    let err = CompositionError::AutocompleteNoMatches {
        query: "foo".to_string(),
    };
    let rendered = err.to_string();
    assert!(rendered.contains("foo"), "got: {rendered}");
    assert!(rendered.contains("no files matched"), "got: {rendered}");
}

#[test]
fn autocomplete_over_cap_display_includes_query_and_cap() {
    let err = CompositionError::AutocompleteOverCap {
        query: "bar".to_string(),
        cap: 500,
    };
    let rendered = err.to_string();
    assert!(rendered.contains("bar"), "got: {rendered}");
    assert!(rendered.contains("500"), "got: {rendered}");
    assert!(rendered.contains("narrow your query"), "got: {rendered}");
}

#[test]
fn autocomplete_not_interactive_display_is_actionable() {
    let err = CompositionError::AutocompleteNotInteractive;
    let rendered = err.to_string();
    assert!(
        rendered.contains("interactive terminal"),
        "got: {rendered}"
    );
}

#[test]
fn autocomplete_errors_do_not_get_frontmatter_excerpt() {
    let source = source_from("---\ntitle: x\n---\nbody\n");
    let err = CompositionError::AutocompleteNoMatches {
        query: "q".to_string(),
    }
    .enrich_frontmatter(&source, true);
    assert!(
        matches!(err, CompositionError::AutocompleteNoMatches { .. }),
        "expected no wrapping, got: {err:?}"
    );
}

#[test]
fn autocomplete_over_cap_status_block_names_query() {
    use biscuit_terminal::prelude::TerminalRenderable;
    use biscuit_terminal::terminal::Terminal;

    let err = CompositionError::AutocompleteOverCap {
        query: "plan".to_string(),
        cap: 500,
    };
    let rendered = err.status_block(&Terminal::default()).render(&Terminal::default());
    assert!(rendered.contains("plan"), "got: {rendered}");
    assert!(rendered.contains("500"), "got: {rendered}");
    assert!(rendered.contains("narrow"), "got: {rendered}");
}

/// A hand-off refused for want of a coordinator must tell the user *both*
/// halves: which command cannot host it, and which command can.
///
/// Naming only the failure would leave the operator with a correct diagnostic
/// and no next step — the direct provider wrappers give no hint that `compose`
/// is the command that owns an active-document coordinator (R10 / AC30).
#[test]
fn proxy_without_owning_coordinator_names_the_command_that_can_host_it() {
    use biscuit_terminal::prelude::TerminalRenderable;
    use biscuit_terminal::terminal::Terminal;

    let err = CompositionError::LifecycleProxyWithoutOwningCoordinator {
        source_path: PathBuf::from("/repo/CLAUDE.md"),
        property: "failure[0].then[1].proxy".to_string(),
        target: "prompts/next.md".to_string(),
        command: "claudine claude".to_string(),
    };
    let rendered = err
        .status_block(&Terminal::default())
        .render(&Terminal::default());

    assert!(
        rendered.contains("prompts/next.md"),
        "the refused target is named, got: {rendered}"
    );
    assert!(
        rendered.contains("claudine claude"),
        "the command that cannot host it is named, got: {rendered}"
    );
    assert!(
        rendered.contains("claudine compose"),
        "a command that can host it is named, got: {rendered}"
    );
    assert!(
        rendered.contains("failure[0].then[1].proxy"),
        "the authored `proxy` action is located, got: {rendered}"
    );
}

/// Wrap a [`FileReferenceDiagnostic`] in the same `ComposeFailed` /
/// `Interpolation` shape the live compose path produces, so `detail()`
/// exercises the real projection.
fn file_ref_compose_error(diagnostic: FileReferenceDiagnostic) -> CompositionError {
    use darkmatter::markdown::SourceRef;
    CompositionError::ComposeFailed(MarkdownError::Interpolation {
        key: Some("spec".to_string()),
        expression: "frontmatter('features/spec.md')".to_string(),
        source: Box::new(SourceRef::Effective {
            rendered: "frontmatter('features/spec.md')".to_string(),
            origin_key: Some("spec".to_string()),
        }),
        cause: Box::new(ExpressionError::FileReference(diagnostic)),
    })
}

/// A `load_data` contract import that could not be read has its own typed
/// variant inside Darkmatter, but still renders as the file-reference
/// failure it used to be: the same code, `detail`, and status block.
#[test]
fn a_contract_import_failure_renders_as_an_invalid_file_reference() {
    use darkmatter::markdown::SourceRef;
    use darkmatter::markdown::compose::expression::data::DataError;
    let diagnostic = FileReferenceDiagnostic {
        function: "load_data",
        reference: "./types.yaml".to_string(),
        kind: FileRefFailure::NotFound,
        cwd: PathBuf::from("/repo"),
        fallback_dir: None,
        source: None,
        caller: None,
    };
    let import = CompositionError::ComposeFailed(MarkdownError::Interpolation {
        key: Some("spec".to_string()),
        expression: "frontmatter('features/spec.md')".to_string(),
        source: Box::new(SourceRef::Effective {
            rendered: "frontmatter('features/spec.md')".to_string(),
            origin_key: Some("spec".to_string()),
        }),
        cause: Box::new(ExpressionError::Data(std::sync::Arc::new(DataError::ContractImport(diagnostic.clone())))),
    });
    let former = file_ref_compose_error(diagnostic);

    assert_eq!(import.code(), "composition.invalid_file_reference");
    assert_eq!(import.code(), former.code());
    assert_eq!(import.detail(), former.detail());
    assert_eq!(import.detail()["reference"], json!("./types.yaml"), "{}", import.detail());
    let terminal = biscuit_terminal::terminal::Terminal::default();
    assert_eq!(
        import.status_block(&terminal).render(&terminal),
        former.status_block(&terminal).render(&terminal)
    );
}

#[test]
fn caller_file_classification_drift_keeps_schema_diagnostic_identity() {
    let err = CompositionError::ComposeFailed(
        MarkdownError::CallerFileClassificationChanged {
            property: "spec".to_string(),
        },
    );

    assert_eq!(err.code(), "composition.schema_validation");
    assert_eq!(err.detail()["problems"], json!(["/spec"]));
    assert_eq!(err.detail()["pointer_paths"], json!(["/spec"]));
    let rendered = err
        .status_block(&biscuit_terminal::terminal::Terminal::default())
        .render(&biscuit_terminal::terminal::Terminal::default());
    assert!(rendered.contains("spec"), "got: {rendered}");
    assert!(rendered.contains("eager"), "got: {rendered}");
}

#[test]
fn file_reference_detail_serializes_kind_as_snake_case() {
    // `kind` must be the catalog snake_case slug, never the Debug form.
    for (kind, expected) in [
        (FileRefFailure::NotFound, "not_found"),
        (FileRefFailure::Malformed, "malformed"),
        (FileRefFailure::FoundElsewhere, "found_elsewhere"),
        (FileRefFailure::RemoteNotEnabled, "remote_not_enabled"),
        (FileRefFailure::RemoteDenied, "remote_denied"),
        (FileRefFailure::RemoteNeedsApproval, "remote_needs_approval"),
    ] {
        let err = file_ref_compose_error(FileReferenceDiagnostic {
            function: "frontmatter",
            reference: "features/spec.md".to_string(),
            kind,
            cwd: PathBuf::from("/repo"),
            fallback_dir: None,
            source: None,
            caller: None,
        });
        let detail = err.detail();
        assert_eq!(
            detail["kind"],
            json!(expected),
            "kind must serialize snake_case, not Debug: {detail}"
        );
        assert_ne!(detail["kind"], json!(format!("{kind:?}")));
    }
}

#[test]
fn file_reference_detail_emits_full_registry_field_set() {
    let err = file_ref_compose_error(FileReferenceDiagnostic {
        function: "frontmatter",
        reference: "features/spec.md".to_string(),
        kind: FileRefFailure::Malformed,
        cwd: PathBuf::from("/repo/area"),
        fallback_dir: None,
        source: None,
        caller: None,
    });
    assert_eq!(err.code(), "composition.invalid_file_reference");
    let detail = err.detail();
    // Read the field set from the registry rather than restating it: the
    // catalog is additive, so a hard-coded list would keep passing while the
    // projection silently omitted every field added after it was written.
    let spec = crate::diagnostics::code_spec("composition.invalid_file_reference").unwrap();
    for &field in spec.detail {
        assert!(
            detail.get(field).is_some(),
            "detail missing registry field `{field}`: {detail}"
        );
    }
    assert_eq!(
        detail.as_object().unwrap().len(),
        spec.detail.len(),
        "detail carries keys the catalog does not declare: {detail}"
    );
    assert_eq!(detail["reference"], json!("features/spec.md"));
    assert_eq!(detail["base_dir"], json!("/repo/area"));
    // No fallback_dir set → projects to null (the optional sentinel).
    assert_eq!(detail["fallback_dir"], Value::Null);
    // Malformed reference offers no sibling suggestions.
    assert_eq!(detail["suggestions"], json!([]));
}

#[test]
fn file_reference_detail_reserves_the_unavailable_resolver_fields_as_null() {
    // The `FileReferenceDiagnostic` this projects from carries no authoring
    // context or candidate record, so these keys are present-and-null: the
    // file-resolution feature fills them. `failure` in particular must not be
    // back-derived from `kind` — Darkmatter folds permission and
    // missing-context errors into `NotFound`, so `no_match` here would assert a
    // classification nothing made.
    let err = file_ref_compose_error(FileReferenceDiagnostic {
        function: "frontmatter",
        reference: "features/spec.md".to_string(),
        kind: FileRefFailure::NotFound,
        cwd: PathBuf::from("/repo/area"),
        fallback_dir: None,
        source: None,
        caller: None,
    });
    let detail = err.detail();

    for field in [
        "source_path",
        "property",
        "event",
        "repository_root",
        "candidates",
        "failure",
    ] {
        // `.get`, not `detail[field]` — indexing yields `Null` for an *absent*
        // key too, which would pass this assertion on a payload that omits the
        // field entirely. Present-and-null is the contract.
        assert_eq!(
            detail.get(field),
            Some(&Value::Null),
            "`{field}` must be present and null until a resolver supplies it: {detail}"
        );
    }
    // ...while the fields the resolver *does* supply are unaffected.
    assert_eq!(detail["kind"], json!("not_found"));
    assert_eq!(detail["reference"], json!("features/spec.md"));
}

#[test]
fn file_reference_detail_carries_fallback_dir_when_set() {
    let err = file_ref_compose_error(FileReferenceDiagnostic {
        function: "frontmatter",
        reference: "features/spec.md".to_string(),
        kind: FileRefFailure::NotFound,
        cwd: PathBuf::from("/repo/area"),
        fallback_dir: Some(PathBuf::from("/launch/area")),
        source: None,
        caller: None,
    });
    let detail = err.detail();
    assert_eq!(detail["fallback_dir"], json!("/launch/area"));
}

#[test]
fn file_reference_detail_projects_lazy_caller_origin_and_candidate() {
    let origin = biscuit_file::FileResolutionContext::new("/repo/claudine")
        .with_repository_root("/repo")
        .with_source_path("/repo/prompts/target.md");
    let err = file_ref_compose_error(FileReferenceDiagnostic {
        function: "frontmatter",
        reference: "fixes/case/spec.md".to_string(),
        kind: FileRefFailure::NotFound,
        cwd: PathBuf::from("/repo/claudine"),
        fallback_dir: Some(PathBuf::from("/repo/claudine")),
        source: None,
        caller: Some(std::sync::Arc::new(
            darkmatter::markdown::compose::expression::CallerFileDiagnosticProvenance {
                property: "spec".to_string(),
                origin,
                candidate: PathBuf::from("/repo/claudine/fixes/case/spec.md"),
                candidate_provenance: biscuit_file::RootProvenance::Source,
            },
        )),
    });
    let detail = err.detail();

    assert_eq!(detail["reference"], json!("fixes/case/spec.md"));
    assert_eq!(detail["base_dir"], json!("/repo/claudine"));
    assert_eq!(detail["source_path"], json!("/repo/prompts/target.md"));
    assert_eq!(detail["property"], json!("spec"));
    assert_eq!(detail["repository_root"], json!("/repo"));
    assert_eq!(
        detail["candidates"],
        json!([{
            "path": "/repo/claudine/fixes/case/spec.md",
            "provenance": "source",
            "disposition": null,
        }])
    );
}

#[test]
fn file_reference_detail_does_not_invent_a_miss_for_a_read_io_failure() {
    let candidate = PathBuf::from("/repo/claudine/fixes/case/spec.md");
    let origin = biscuit_file::FileResolutionContext::new("/repo/claudine")
        .with_repository_root("/repo")
        .with_source_path("/repo/prompts/target.md");
    let err = file_ref_compose_error(FileReferenceDiagnostic {
        function: "frontmatter",
        reference: "fixes/case/spec.md".to_string(),
        kind: FileRefFailure::NotFound,
        cwd: PathBuf::from("/repo/claudine"),
        fallback_dir: Some(PathBuf::from("/repo/claudine")),
        source: Some(std::sync::Arc::new(
            biscuit_file::FileReferenceError::Io {
                path: candidate.clone(),
                source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
            },
        )),
        caller: Some(std::sync::Arc::new(
            darkmatter::markdown::compose::expression::CallerFileDiagnosticProvenance {
                property: "spec".to_string(),
                origin,
                candidate,
                candidate_provenance: biscuit_file::RootProvenance::Source,
            },
        )),
    });
    let detail = err.detail();

    assert_eq!(detail["failure"], Value::Null);
    assert_eq!(detail["candidates"][0]["disposition"], Value::Null);
    assert_ne!(detail["candidates"][0]["disposition"], json!("missing"));
}

#[test]
fn file_reference_detail_suggestions_match_rendered_did_you_mean() {
    // A missing `specs.md` next to a real `spec.md`: the detail
    // `suggestions` must equal the exact render-time computation.
    let dir = tempfile::tempdir().expect("tempdir");
    std::fs::write(dir.path().join("spec.md"), b"x").unwrap();

    let diagnostic = FileReferenceDiagnostic {
        function: "frontmatter",
        reference: "specs.md".to_string(),
        kind: FileRefFailure::NotFound,
        cwd: dir.path().to_path_buf(),
        fallback_dir: None,
        source: None,
        caller: None,
    };
    let err = file_ref_compose_error(diagnostic.clone());
    let detail = err.detail();

    // The same computation the renderer runs (errors/blocks.rs).
    let expected_path = diagnostic.cwd.join(&diagnostic.reference);
    let rendered = suggest_sibling_files(&expected_path, DEFAULT_MAX_SUGGESTIONS);

    assert_eq!(rendered, vec!["spec.md".to_string()], "fixture sanity");
    assert_eq!(
        detail["suggestions"],
        json!(rendered),
        "err.detail.suggestions must equal the rendered did-you-mean set"
    );
}

#[test]
fn file_reference_detail_suggestions_match_rendered_for_stale_directory() {
    // Stale-directory case (the motivating real-errors failure): the
    // reference's parent directory does not exist, so the suggestion logic
    // walks up to the nearest existing ancestor and ranks sibling
    // directories that contain the leaf file. The detail `suggestions`
    // must be NON-empty and carry the suggested relative path
    // (sibling_dir/leaf), matching the render-time computation byte-for-byte.
    let dir = tempfile::tempdir().expect("tempdir");
    let features = dir.path().join("features");
    std::fs::create_dir_all(features.join("2026-06-28-real-errors")).unwrap();
    std::fs::write(
        features.join("2026-06-28-real-errors").join("spec.md"),
        b"x",
    )
    .unwrap();

    let diagnostic = FileReferenceDiagnostic {
        function: "frontmatter",
        reference: "features/2026-06-21-opencode-log-fix/spec.md".to_string(),
        kind: FileRefFailure::NotFound,
        cwd: dir.path().to_path_buf(),
        fallback_dir: None,
        source: None,
        caller: None,
    };
    let err = file_ref_compose_error(diagnostic.clone());
    let detail = err.detail();

    // The same computation the renderer runs (errors/blocks.rs).
    let expected_path = diagnostic.cwd.join(&diagnostic.reference);
    let rendered = suggest_sibling_files(&expected_path, DEFAULT_MAX_SUGGESTIONS);

    assert_eq!(
        rendered,
        vec!["2026-06-28-real-errors/spec.md".to_string()],
        "fixture sanity: stale-directory arm must surface the real sibling path"
    );
    assert_eq!(
        detail["suggestions"],
        json!(rendered),
        "err.detail.suggestions must equal the rendered did-you-mean set for the stale-directory case"
    );
    // Non-empty + carries the suggested relative path explicitly.
    let suggestions = detail["suggestions"]
        .as_array()
        .expect("suggestions is an array");
    assert!(
        !suggestions.is_empty(),
        "stale-directory case must surface at least one suggestion"
    );
    assert!(
        suggestions.iter().any(|v| v
            .as_str()
            .is_some_and(|s| s.contains("2026-06-28-real-errors/spec.md"))),
        "stale-directory suggestion must carry the sibling/leaf relative path: {suggestions:?}"
    );
}

/// Each error family must reach its own family renderer, not collapse into the
/// generic `composition failed` catch-all. A mis-routed dispatcher arm would
/// swap the family-specific header for the generic one, so the header line is a
/// precise routing witness; the no-escape assertion confirms every family keeps
/// the `ColorDepth::None` plain-text contract after the split.
#[test]
fn phase_11_family_dispatch_routes_to_family_renderers() {
    use biscuit_terminal::discovery::detection::ColorDepth;

    let term = Terminal {
        color_depth: ColorDepth::None,
        ..Terminal::new_optimistic(80)
    };

    // (error, expected family-specific header line).
    let cases: Vec<(CompositionError, &str)> = vec![
        (
            // lifecycle family
            CompositionError::LifecycleErrNotAvailable {
                source_path: PathBuf::from("prompts/plan.md"),
                property: "start".to_string(),
                event: "start".to_string(),
                source: None,
            },
            "⤫ CompositionError: `err` not available in this event",
        ),
        (
            // schema / frontmatter family
            CompositionError::SchemaLoad {
                diagnostics: Vec::new(),
                source_path: PathBuf::from("prompts/plan.md"),
                message: "no such file".to_string(),
            },
            "⤫ CompositionError: schema load failed",
        ),
        (
            // selection / target family
            CompositionError::AutocompleteNoMatches {
                query: "foo".to_string(),
            },
            "⤫ CompositionError: no autocomplete matches",
        ),
        (
            // sequence / loop family
            CompositionError::SequenceInteractiveRejected { path: PathBuf::from("prompts/seq.md"), site: Box::new(crate::composition::SequenceSite::unlocated()) },
            "⤫ CompositionError: interactive rejected for sequence",
        ),
    ];

    for (err, expected_header) in cases {
        let rendered = err.report_block_error(&term);
        let header = rendered.lines().next().unwrap_or_default();
        assert_eq!(
            header, expected_header,
            "family renderer routing regressed for {err:?}"
        );
        assert!(
            !rendered.contains('\u{1b}'),
            "ColorDepth::None output must be escape-free for {err:?}: {rendered:?}"
        );
    }
}

// -- typed transport (Phase 4) --------------------------------------------
//
// The wrapper's whole purpose is that the concrete cause stays reachable. A
// test that only asserts `Display` text would pass against the `eyre!("{e}")`
// flattening these replaced.

fn proxy_reference_error() -> CompositionError {
    CompositionError::InvalidFileReference {
        context: Box::new(FileReferenceContext {
            source_path: PathBuf::from("/repo/run.md"),
            event: Some("initialize".to_string()),
            property: "initialize".to_string(),
            reference: "nope.md".to_string(),
            hint: "A `proxy` target must name an existing Markdown document.".to_string(),
        }),
        source: crate::harness::HarnessError::PathResolutionFailed {
            raw: "nope.md".to_string(),
            failure: crate::harness::PathResolutionFailure::TargetMissing,
            source_path: Some(PathBuf::from("/repo/run.md")),
            resolved: Some(PathBuf::from("/repo/nope.md")),
            resolution: None,
        },
    }
}

#[test]
fn invalid_file_reference_exposes_its_concrete_source() {
    let err = proxy_reference_error();
    let source = std::error::Error::source(&err).expect("wrapper must expose a source");
    let concrete = source
        .downcast_ref::<crate::harness::HarnessError>()
        .expect("the concrete typed error must survive the wrapper");
    assert!(matches!(
        concrete,
        crate::harness::HarnessError::PathResolutionFailed { .. }
    ));
}

#[test]
fn invalid_file_reference_owns_the_shared_code_for_every_surface() {
    // The wrapper must not coin a proxy-specific code: one identity, with the
    // surface told apart by `event` / `property` in detail.
    use crate::diagnostics::Diagnostic;
    let err = proxy_reference_error();
    assert_eq!(err.code(), "composition.invalid_file_reference");
    assert_eq!(err.role(), crate::diagnostics::DiagnosticRole::Semantic);
}

#[test]
fn invalid_file_reference_detail_unions_authoring_context_over_the_source() {
    use crate::diagnostics::Diagnostic;
    let detail = proxy_reference_error().detail();

    // Authoring context only this layer has.
    assert_eq!(detail["property"], serde_json::json!("initialize"));
    assert_eq!(detail["event"], serde_json::json!("initialize"));
    assert_eq!(detail["reference"], serde_json::json!("nope.md"));
    assert_eq!(detail["source_path"], serde_json::json!("/repo/run.md"));
    // Carried up from the typed source's own projection, not re-derived.
    assert_eq!(detail["failure"], serde_json::json!("no_match"));
    // Still unavailable: not invented to fill the shape.
    assert_eq!(detail["kind"], serde_json::Value::Null);
    assert_eq!(detail["candidates"], serde_json::Value::Null);
}

#[test]
fn invalid_file_reference_detail_declares_every_catalog_field() {
    use crate::diagnostics::Diagnostic;
    let detail = proxy_reference_error().detail();
    let spec = crate::diagnostics::code_spec("composition.invalid_file_reference").unwrap();
    for field in spec.detail {
        assert!(
            detail.get(*field).is_some(),
            "declared field `{field}` absent from the wrapper's projection"
        );
    }
    assert!(!detail.is_null(), "a registered code must not project top-level null");
}

#[test]
fn invalid_file_reference_without_an_event_still_renders_and_classifies() {
    // A non-lifecycle surface (schema, transclusion) has no event; the shared
    // code and the `null` event are both part of the contract.
    use crate::diagnostics::Diagnostic;
    let err = CompositionError::InvalidFileReference {
        context: Box::new(FileReferenceContext {
            source_path: PathBuf::from("/repo/run.md"),
            event: None,
            property: "$schema.plan".to_string(),
            reference: "@missing/plan.md".to_string(),
            hint: "hint".to_string(),
        }),
        source: crate::harness::HarnessError::RepoRootRequired {
            path: "@missing/plan.md".to_string(),
        },
    };
    assert_eq!(err.code(), "composition.invalid_file_reference");
    assert_eq!(err.detail()["event"], serde_json::Value::Null);
    assert!(err.to_string().contains("$schema.plan"), "got: {err}");
    let term = biscuit_terminal::terminal::Terminal::default();
    assert!(!err.status_block(&term).render(&term).is_empty());
}

#[test]
fn invalid_file_reference_anchors_its_frontmatter_excerpt_on_the_property() {
    let source = source_from("---\ninitialize:\n    proxy: nope.md\n---\nbody\n");
    let enriched = proxy_reference_error().enrich_frontmatter(&source, true);
    assert!(
        matches!(enriched, CompositionError::WithFrontmatter { .. }),
        "the wrapper is frontmatter-rooted and must capture an excerpt"
    );
    // The transparent wrapper still reaches the concrete cause underneath.
    assert!(enriched.to_string().contains("nope.md"), "got: {enriched}");
}

#[test]
fn invalid_file_reference_body_does_not_leak_escape_backslashes() {
    // Regression: the source's `Display` quotes the reference (`"nope.md"`),
    // and the href-oriented `escape_prose_path` escapes `"` — which Prose does
    // not treat as special, so the backslash rendered literally as `\"`.
    let term = biscuit_terminal::terminal::Terminal::default();
    let rendered = proxy_reference_error().status_block(&term).render(&term);
    assert!(
        !rendered.contains(r#"\""#),
        "escape backslash leaked into rendered body:\n{rendered}"
    );
    assert!(rendered.contains("nope.md"), "{rendered}");
}

/// Stage a bare-implicit `reference` under `<repo>/prompts/run.md` and wrap the
/// resulting harness resolution failure in the authoring surface, so the block
/// renders against a real source-first candidate plan.
fn implicit_reference_error(reference: &str, repo: &std::path::Path) -> CompositionError {
    let source = repo.join("prompts/run.md");
    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(&source, "x").unwrap();

    let context = biscuit_file::FileResolutionContext::new(source.parent().unwrap())
        .with_repository_root(repo);
    let source_err = crate::harness::resolve_harness_path(reference, &source, &context).unwrap_err();

    CompositionError::InvalidFileReference {
        context: Box::new(FileReferenceContext {
            source_path: source,
            event: Some("initialize".to_string()),
            property: "initialize[0].proxy".to_string(),
            reference: reference.to_string(),
            hint: "A `proxy` target must name an existing Markdown document.".to_string(),
        }),
        source: source_err,
    }
}

#[test]
fn invalid_file_reference_block_enumerates_the_plan_only_for_a_multi_candidate_miss() {
    // The ordered "Tried:" list is enumerated only when more than one candidate
    // was probed: an implicit miss (source + repository) shows it; an explicit
    // `./` miss (one candidate) does not, since its single path is already named
    // (spec §D8).
    let term = biscuit_terminal::terminal::Terminal::default();

    let implicit_repo = tempfile::tempdir().unwrap();
    let implicit = implicit_reference_error("absent.md", implicit_repo.path());
    let implicit_rendered = implicit.status_block(&term).render(&term);
    assert!(
        implicit_rendered.contains("Tried:"),
        "an implicit two-candidate miss must enumerate its plan:\n{implicit_rendered}"
    );

    let explicit_repo = tempfile::tempdir().unwrap();
    let explicit = implicit_reference_error("./absent.md", explicit_repo.path());
    let explicit_rendered = explicit.status_block(&term).render(&term);
    assert!(
        !explicit_rendered.contains("Tried:"),
        "an explicit single-candidate miss must not enumerate a one-item plan:\n{explicit_rendered}"
    );
}

// -- Burn-down batch 3: typed sources on the composition edges ---------------
//
// Each site below traded a flattened string for a retained `#[source]`. Two
// contracts are locked per site: the concrete cause is recoverable through
// `Error::source` (spec §L1), and every observable projection stayed exactly
// where it was (spec §D10 — richer detail, never renamed or re-valued detail).

fn markdown_error() -> MarkdownError {
    MarkdownError::AstParse("unbalanced `{{`".to_string())
}

/// The shell-audit catch-all publishes its `HarnessError` unboxed, so
/// `as_diagnostic` — a downcast list over concrete types — can resolve it.
/// Boxing it would publish the box instead and skip the diagnostic entirely.
#[test]
fn pre_flight_shell_audit_failed_publishes_its_harness_error() {
    let err = CompositionError::PreFlightShellAuditFailed {
        source: crate::harness::HarnessError::ShellCommandDenied {
            command: "rm -rf /".to_string(),
        },
    };

    let published = (&err as &(dyn std::error::Error + 'static))
        .source()
        .expect("the audit failure must publish a cause");
    assert!(
        published
            .downcast_ref::<crate::harness::HarnessError>()
            .is_some(),
        "the chain must publish the concrete HarnessError, not a wrapper"
    );
    assert!(
        crate::diagnostics::as_diagnostic(published).is_some(),
        "the published cause must resolve through the central registry"
    );
}

/// `PreFlightShellAuditFailed` replaced `PreFlightFailed(e.to_string())`, and
/// `PreFlightStateBuildFailed` replaced a `PreFlightFailed(format!(…))`. Both
/// duplicate the prose their prose twin rendered in order to hold a `#[source]`,
/// so lock the twins against drift: every observable projection must agree for
/// the same underlying failure. The shell audit's typed cause is the exception
/// to that: its registered identity is the cause's, which the prose twin
/// cannot know, so only its message must agree.
#[test]
fn pre_flight_twins_agree() {
    let audit_cause = crate::harness::HarnessError::ShellCommandDenied {
        command: "rm -rf /".to_string(),
    };
    let plain = CompositionError::PreFlightFailed(audit_cause.to_string());
    let sourced = CompositionError::PreFlightShellAuditFailed {
        source: crate::harness::HarnessError::ShellCommandDenied {
            command: "rm -rf /".to_string(),
        },
    };
    assert_eq!(plain.to_string(), sourced.to_string());
    assert_eq!(sourced.code(), audit_cause.code());
    assert_eq!(sourced.category(), audit_cause.category());
    assert_eq!(sourced.disposition(), audit_cause.disposition());
    assert_eq!(sourced.origin(), audit_cause.origin());
    assert_eq!(sourced.detail(), audit_cause.detail());

    let merge_cause = CtxMergeError::InvalidUserCtx {
        kind: "array".to_string(),
    };
    let plain = CompositionError::PreFlightFailed(format!(
        "lifecycle shell pre-flight: building early-binding state failed: {merge_cause}"
    ));
    let sourced = CompositionError::PreFlightStateBuildFailed {
        source: CtxMergeError::InvalidUserCtx {
            kind: "array".to_string(),
        },
    };
    assert_eq!(plain.to_string(), sourced.to_string());
    assert_eq!(plain.code(), sourced.code());
    assert_eq!(plain.detail(), sourced.detail());
}

/// The state builder's `CtxMergeError` survives as a chain member.
#[test]
fn pre_flight_state_build_failed_publishes_its_merge_error() {
    let err = CompositionError::PreFlightStateBuildFailed {
        source: CtxMergeError::InvalidUserCtx {
            kind: "array".to_string(),
        },
    };
    assert!(
        (&err as &(dyn std::error::Error + 'static))
            .source()
            .and_then(|c| c.downcast_ref::<CtxMergeError>())
            .is_some()
    );
}

/// `LifecycleShellResolution`'s typed source never changes how it renders:
/// with or without one, display, code, and detail are identical — only the
/// recoverable cause differs.
#[test]
fn lifecycle_shell_resolution_source_is_optional_and_leaves_display_unmoved() {
    let untyped = CompositionError::LifecycleShellResolution {
        source_path: PathBuf::from("run.md"),
        property: "start[0].shell.command".to_string(),
        raw: "echo {{ err.message }}".to_string(),
        message: "late-binding reference `err`".to_string(),
        source: None,
    };
    let typed = CompositionError::LifecycleShellResolution {
        source_path: PathBuf::from("run.md"),
        property: "start[0].shell.command".to_string(),
        raw: "echo {{ err.message }}".to_string(),
        message: "late-binding reference `err`".to_string(),
        source: Some(Box::new(markdown_error())),
    };

    assert_eq!(untyped.to_string(), typed.to_string());
    assert_eq!(untyped.code(), typed.code());
    assert_eq!(untyped.detail(), typed.detail());
    assert!(
        (&untyped as &(dyn std::error::Error + 'static))
            .source()
            .is_none(),
        "the late-binding guard has no typed cause to publish"
    );
    assert!(
        (&typed as &(dyn std::error::Error + 'static))
            .source()
            .is_some(),
        "the DM2 failure must publish its cause"
    );
}

/// The permissions probe now keeps the `io::Error`, so a handler can read the
/// OS reason instead of substring-matching the message. `Display` must not move.
#[test]
fn insufficient_file_permissions_keeps_its_io_error_and_display() {
    let err = CompositionError::InsufficientFilePermissions {
        path: PathBuf::from("/repo/run.md"),
        source: std::io::Error::new(std::io::ErrorKind::PermissionDenied, "denied"),
    };

    assert_eq!(
        err.to_string(),
        "insufficient file permissions (need read+write): /repo/run.md: denied"
    );
    let io = (&err as &(dyn std::error::Error + 'static))
        .source()
        .and_then(|c| c.downcast_ref::<std::io::Error>())
        .expect("the probe's io::Error must be recoverable");
    assert_eq!(io.kind(), std::io::ErrorKind::PermissionDenied);
}

/// The inline closure reads the agent's file rather than transcribing provider
/// output, so its reconciliation failure must publish the typed Darkmatter
/// cause the CLI walker renders from.
#[test]
fn inline_artifact_edit_failed_publishes_the_markdown_error() {
    let err = CompositionError::InlineArtifactEditFailed(markdown_error());

    assert_eq!(err.code(), "composition.failed");
    assert!(
        (&err as &(dyn std::error::Error + 'static))
            .source()
            .and_then(|c| c.downcast_ref::<MarkdownError>())
            .is_some()
    );
}

fn indented_root_refusal() -> MarkdownError {
    MarkdownError::FrontmatterTextEdit {
        reason: "frontmatter root mapping is indented by 4 spaces; text-preserving edits require \
                 top-level keys at column 0 (run `md clean --save <file>` to fix)"
            .to_string(),
        refusal: Some(darkmatter::markdown::TextEditRefusal::IndentedRoot { indent: 4 }),
    }
}

fn unstampable_baseline() -> CompositionError {
    CompositionError::InlineBaselineUnstampable {
        path: PathBuf::from("docs/run.md"),
        source: Box::new(indented_root_refusal()),
    }
}

/// The launch refusal names the document the editor could not (its reason
/// spells `<file>` literally) and keeps the editor's actionable reason.
#[test]
fn inline_baseline_unstampable_renders_the_path_and_the_editor_reason() {
    use biscuit_terminal::terminal::Terminal;
    let err = unstampable_baseline();
    let term = Terminal::new_optimistic(80);

    let rendered = strip_escape_codes(err.status_block(&term).render(&term));

    let prose = rendered.replace('┃', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(prose.contains("docs/run.md"), "{prose}");
    assert!(prose.contains("did not start"), "{prose}");
    assert!(prose.contains("indented by 4 spaces"), "{prose}");
    assert!(prose.contains("md clean --save <file>"), "{prose}");
    let display = err.to_string();
    assert!(display.contains("inline-compose cannot start"), "{display}");
    assert!(display.contains("docs/run.md"), "{display}");
    assert!(display.contains("indented by 4 spaces"), "{display}");
}

#[test]
fn inline_baseline_unstampable_owns_composition_failed_with_its_path() {
    let err = unstampable_baseline();

    assert_eq!(err.role(), crate::diagnostics::DiagnosticRole::Semantic);
    assert_eq!(err.code(), "composition.failed");
    assert_eq!(err.detail(), serde_json::json!({ "source_path": "docs/run.md" }));
}

/// The cause is boxed for `result_large_err`, so the chain publishes
/// `Box<MarkdownError>`; the typed refusal is still reachable through it.
#[test]
fn inline_baseline_unstampable_retains_the_typed_markdown_cause() {
    let err = unstampable_baseline();

    let cause = (&err as &(dyn std::error::Error + 'static))
        .source()
        .and_then(|c| c.downcast_ref::<Box<MarkdownError>>())
        .expect("the chain carries the boxed Darkmatter cause");
    assert!(matches!(cause.as_ref(), MarkdownError::FrontmatterTextEdit { reason, .. } if reason.contains("indented")));
}

// -- Staged for batches 4 and 5 ---------------------------------------------
//
// These variants have no call site yet; their consuming batches add them. The
// contract they must hold on arrival is that they are drop-in replacements for
// the prose variants they supersede, so it is locked here rather than left for
// the batch that discovers it is not true.

fn parse_error() -> ParseError {
    darkmatter::markdown::compose::expression::parse("1 +").unwrap_err()
}

/// `LifecycleWhenExpressionInvalid` shares `LifecycleStackInvalidShape`'s
/// `message`, so batch 4 can retain a `when:` parse error without moving
/// `Display`, the code, the detail payload, or the rendered block.
#[test]
fn lifecycle_when_expression_invalid_twins_with_the_shape_variant() {
    let message = format!("`when` is not a valid expression: {}", parse_error());
    let plain = CompositionError::LifecycleStackInvalidShape { fault: darkmatter::lifecycle::error::ShapeFault::of(darkmatter::lifecycle::error::ShapeRule::ItemType),
        source_path: PathBuf::from("run.md"),
        property: "start".to_string(),
        message: message.clone(),
    };
    let sourced = CompositionError::LifecycleWhenExpressionInvalid {
        source_path: PathBuf::from("run.md"),
        property: "start".to_string(),
        message,
        source: parse_error(),
    };

    assert_eq!(plain.to_string(), sourced.to_string());
    assert_eq!(plain.code(), sourced.code());
    assert_eq!(plain.category(), sourced.category());
    assert_eq!(plain.disposition(), sourced.disposition());
    assert_eq!(plain.origin(), sourced.origin());
    assert_eq!(plain.detail(), sourced.detail());

    let term = biscuit_terminal::terminal::Terminal::default();
    assert_eq!(
        plain.status_block(&term).render(&term),
        sourced.status_block(&term).render(&term),
        "the staged variant must render as its shape twin"
    );
    assert!(
        (&sourced as &(dyn std::error::Error + 'static))
            .source()
            .and_then(|c| c.downcast_ref::<ParseError>())
            .is_some()
    );
}

/// `LifecycleActionInvalidLongForm`'s optional `#[source]` retains the typed
/// `ActionExprError` (and its `ParseError` cause) without moving `Display`, the
/// code, the detail payload, or the rendered block. A `None`-sourced twin (the
/// shape failures that never had a lower cause) must be indistinguishable on
/// every observable surface.
#[test]
fn lifecycle_action_invalid_long_form_source_twins_with_the_sourceless_shape() {
    let cause = ActionExprError::Parse(Box::new(parse_error()));
    let message = format!("`x` is not a valid value: {cause}");
    let plain = CompositionError::LifecycleActionInvalidLongForm { fault: darkmatter::lifecycle::error::ShapeFault::of(darkmatter::lifecycle::error::ShapeRule::InvalidValue),
        source_path: PathBuf::from("run.md"),
        property: "start".to_string(),
        action: "set".to_string(),
        message: message.clone(),
        source: None,
    };
    let sourced = CompositionError::LifecycleActionInvalidLongForm { fault: darkmatter::lifecycle::error::ShapeFault::of(darkmatter::lifecycle::error::ShapeRule::InvalidValue),
        source_path: PathBuf::from("run.md"),
        property: "start".to_string(),
        action: "set".to_string(),
        message,
        source: Some(cause),
    };

    assert_eq!(plain.to_string(), sourced.to_string());
    assert_eq!(plain.code(), sourced.code());
    assert_eq!(plain.category(), sourced.category());
    assert_eq!(plain.disposition(), sourced.disposition());
    assert_eq!(plain.origin(), sourced.origin());
    assert_eq!(plain.detail(), sourced.detail());

    let term = biscuit_terminal::terminal::Terminal::default();
    assert_eq!(
        plain.status_block(&term).render(&term),
        sourced.status_block(&term).render(&term),
        "the sourced variant must render as its source-less twin"
    );

    // The concrete cause enum is recoverable directly (it is carried unboxed),
    // and its `Parse` arm carries the typed Darkmatter parse error.
    let action_cause = (&sourced as &(dyn std::error::Error + 'static))
        .source()
        .and_then(|c| c.downcast_ref::<ActionExprError>())
        .expect("the source downcasts to ActionExprError");
    assert!(
        matches!(action_cause, ActionExprError::Parse(_)),
        "the retained cause is the typed parse failure, got: {action_cause:?}"
    );
}

/// `LoopExpressionInvalid` derives its prose from `kind`, `condition`, and the
/// cause's stage.
#[test]
fn loop_expression_invalid_names_its_stage() {
    let parse_sourced = CompositionError::LoopExpressionInvalid {
        kind: "while".to_string(),
        condition: "1 +".to_string(),
        source: LoopExpressionCause::Parse(parse_error()),
    };
    assert_eq!(
        parse_sourced.to_string(),
        format!("invalid loop definition: failed to parse loop.while `1 +`: {}", parse_error())
    );

    let eval_cause = ExpressionError::UnknownFunction {
        name: "nope".to_string(),
    };
    let eval_text = format!("invalid loop definition: failed to evaluate loop.until `nope()`: {eval_cause}");
    let eval_sourced = CompositionError::LoopExpressionInvalid {
        kind: "until".to_string(),
        condition: "nope()".to_string(),
        source: LoopExpressionCause::Evaluate(Box::new(eval_cause)),
    };
    assert_eq!(eval_sourced.to_string(), eval_text);
}

/// `LoopActionExpressionInvalid` derives `InvalidAction`'s two template
/// messages from the cause's stage, so batch 5 can drop it in per stage.
#[test]
fn loop_action_expression_invalid_twins_with_invalid_action_at_both_stages() {
    let parse_twin = CompositionError::InvalidAction { fault: crate::composition::Fault::of(crate::composition::LoopActionRule::ReservedProperty),
        iteration: 2,
        action_index: 1,
        total_actions: 3,
        message: format!(
            "invalid template `{{{{x +}}}}` in loop action: {}",
            parse_error()
        ),
    };
    let parse_sourced = CompositionError::LoopActionExpressionInvalid {
        iteration: 2,
        action_index: 1,
        total_actions: 3,
        expression: "x +".to_string(),
        source: LoopExpressionCause::Parse(parse_error()),
    };
    assert_eq!(parse_twin.to_string(), parse_sourced.to_string());
    assert_eq!(parse_twin.code(), parse_sourced.code());
    assert_eq!(parse_twin.detail(), parse_sourced.detail());

    let eval_cause = ExpressionError::UnknownFunction {
        name: "nope".to_string(),
    };
    let eval_twin = CompositionError::InvalidAction { fault: crate::composition::Fault::of(crate::composition::LoopActionRule::ReservedProperty),
        iteration: 2,
        action_index: 1,
        total_actions: 3,
        message: format!("failed to evaluate template `{{{{nope()}}}}`: {eval_cause}"),
    };
    let eval_sourced = CompositionError::LoopActionExpressionInvalid {
        iteration: 2,
        action_index: 1,
        total_actions: 3,
        expression: "nope()".to_string(),
        source: LoopExpressionCause::Evaluate(Box::new(eval_cause)),
    };
    assert_eq!(eval_twin.to_string(), eval_sourced.to_string());
}

/// A registered code never projects a top-level `null` detail (spec §D7), and
/// every new variant must satisfy it — including the staged ones, whose
/// consuming batch would otherwise be the one to discover it does not.
#[test]
fn every_batch_3_variant_projects_a_catalog_shaped_detail() {
    let errors: Vec<CompositionError> = vec![
        CompositionError::PreFlightShellAuditFailed {
            source: crate::harness::HarnessError::ShellCommandDenied {
                command: "rm -rf /".to_string(),
            },
        },
        CompositionError::PreFlightStateBuildFailed {
            source: CtxMergeError::InvalidUserCtx {
                kind: "array".to_string(),
            },
        },
        CompositionError::InsufficientFilePermissions {
            path: PathBuf::from("/repo/run.md"),
            source: std::io::Error::other("denied"),
        },
        CompositionError::InlineArtifactEditFailed(markdown_error()),
        unstampable_baseline(),
        CompositionError::InlineArtifactUnreadable {
            path: PathBuf::from("/repo/run.md"),
            source: std::io::Error::other("gone"),
        },
        CompositionError::InlineGuardMissing {
            source_path: PathBuf::from("/repo/run.md"),
        },
        CompositionError::InlineRollbackFailed {
            path: PathBuf::from("/repo/run.md"),
            source: std::io::Error::other("read-only file system"),
        },
        CompositionError::CompletionBodyUnchanged {
            source_path: PathBuf::from("/repo/run.md"),
            reason: crate::composition::BodyRejection::Unchanged,
        },
        CompositionError::CompletionSchemaFailed {
            source_path: PathBuf::from("/repo/run.md"),
            problems: vec![crate::composition::CompletionProblem {
                property: "products".to_string(),
                message: "required property is missing".to_string(),
                kind: crate::composition::CompletionProblemKind::Missing,
                code: simplified_schema::ValidationProblemCode::MissingRequired,
                evidence: None,
                replacement: None,
            }],
            status: crate::composition::SchemaStatusReport {
                source_path: PathBuf::from("/repo/run.md"),
                required: Vec::new(),
                optional: Vec::new(),
                has_invalid_optional: false,
                raw_json_schema: true,
            },
        },
        CompositionError::LifecycleShellResolution {
            source_path: PathBuf::from("run.md"),
            property: "start[0].shell.command".to_string(),
            raw: "echo hi".to_string(),
            message: "boom".to_string(),
            source: Some(Box::new(markdown_error())),
        },
        CompositionError::LifecycleWhenExpressionInvalid {
            source_path: PathBuf::from("run.md"),
            property: "start".to_string(),
            message: "bad".to_string(),
            source: parse_error(),
        },
        CompositionError::LoopExpressionInvalid {
            kind: "while".to_string(),
            condition: "1 +".to_string(),
            source: LoopExpressionCause::Parse(parse_error()),
        },
        CompositionError::LoopActionExpressionInvalid {
            iteration: 1,
            action_index: 1,
            total_actions: 1,
            expression: "x".to_string(),
            source: LoopExpressionCause::Parse(parse_error()),
        },
    ];

    for err in &errors {
        assert!(
            !err.detail().is_null(),
            "`{}` projects a top-level null detail for code `{}`",
            err,
            err.code()
        );
    }
}

// -- carried diagnostic snapshots (spec §D9) -------------------------------
//
// `LoopIterationFailed` and `SequenceTaskPromptLaunch` are both raised at a
// boundary whose upstream returns an erased `color_eyre::eyre::Report`. The
// prose field records what failed; the snapshot records *which diagnostic*
// failed, so the facets survive a boundary no error value crosses.

/// The projection the CLI sites build from the erased wiring error.
fn carried_snapshot() -> DiagnosticSnapshot {
    DiagnosticSnapshot::from_diagnostic(&CompositionError::FileNotFound("missing.md".to_string()))
}

#[test]
fn loop_iteration_failed_carries_the_wiring_diagnostic_facets() {
    let err = CompositionError::LoopIterationFailed {
        event: Default::default(),
        iteration: 1,
        prompt_path: PathBuf::from("plan.md"),
        exit_code: 1,
        reason: "could not resolve provider binary".to_string(),
        exit_reason: None,
        snapshot: Some(Box::new(carried_snapshot())),
    };

    let CompositionError::LoopIterationFailed { snapshot, .. } = &err else {
        panic!("constructed variant");
    };
    let snapshot = snapshot.as_ref().expect("the wiring chain carried one");
    assert_eq!(snapshot.code, "composition.invalid_file_reference");
    assert_eq!(snapshot.category, "composition");
    assert_eq!(snapshot.detail["reference"], "missing.md");
}

#[test]
fn sequence_task_prompt_launch_carries_the_wrapper_diagnostic_facets() {
    let err = CompositionError::SequenceTaskPromptLaunch {
        event: Default::default(),
        task: "review".to_string(),
        path: PathBuf::from("tasks/review.md"),
        message: "could not resolve provider binary".to_string(),
        snapshot: Some(Box::new(carried_snapshot())),
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };

    let CompositionError::SequenceTaskPromptLaunch { snapshot, .. } = &err else {
        panic!("constructed variant");
    };
    let snapshot = snapshot.as_ref().expect("the wrapper chain carried one");
    assert_eq!(snapshot.code, "composition.invalid_file_reference");
    assert_eq!(snapshot.detail["reference"], "missing.md");
}

#[test]
fn carrying_a_snapshot_does_not_change_the_rendered_prose() {
    // Spec §D10: the snapshot is additive. Every existing surface — `Display`,
    // and therefore the summary text and status-block body built from it —
    // must read byte-for-byte the same with and without it.
    let without = CompositionError::LoopIterationFailed {
        event: Default::default(),
        iteration: 2,
        prompt_path: PathBuf::from("fixes/plan.md"),
        exit_code: 1,
        reason: "step_timeout".to_string(),
        exit_reason: Some("step_timeout".to_string()),
        snapshot: None,
    };
    let with = CompositionError::LoopIterationFailed {
        event: Default::default(),
        iteration: 2,
        prompt_path: PathBuf::from("fixes/plan.md"),
        exit_code: 1,
        reason: "step_timeout".to_string(),
        exit_reason: Some("step_timeout".to_string()),
        snapshot: Some(Box::new(carried_snapshot())),
    };
    assert_eq!(with.to_string(), without.to_string());

    let launch_without = CompositionError::SequenceTaskPromptLaunch {
        event: Default::default(),
        task: "review".to_string(),
        path: PathBuf::from("tasks/review.md"),
        message: "boom".to_string(),
        snapshot: None,
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };
    let launch_with = CompositionError::SequenceTaskPromptLaunch {
        event: Default::default(),
        task: "review".to_string(),
        path: PathBuf::from("tasks/review.md"),
        message: "boom".to_string(),
        snapshot: Some(Box::new(carried_snapshot())),
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };
    assert_eq!(launch_with.to_string(), launch_without.to_string());
}

/// A loop pass whose pre-spawn wiring failed speaks with the carried
/// diagnostic's identity, as a task that could not launch does, while its
/// message still names the pass. A snapshot whose code is the catch-all, or
/// none at all, leaves the wrapper `composition.failed`.
#[test]
fn a_loop_iteration_failure_speaks_with_the_carried_identity() {
    let cause = CompositionError::ModelRequired { provider: "OpenCode".to_string(), env_vars: vec!["OPENCODE_MODEL".to_string()], provider_origin: None };
    let pass = |snapshot: Option<DiagnosticSnapshot>| CompositionError::LoopIterationFailed {
        event: Default::default(),
        iteration: 2,
        prompt_path: PathBuf::from("plan.md"),
        exit_code: 1,
        reason: cause.to_string(),
        exit_reason: None,
        snapshot: snapshot.map(Box::new),
    };

    let with = pass(Some(DiagnosticSnapshot::from_diagnostic(&cause)));
    let selected = crate::diagnostics::DiagnosticSnapshot::select(&with).expect("a registered diagnostic");
    assert_eq!(
        (selected.code.as_str(), selected.category.as_str(), selected.disposition.as_str(), selected.origin.as_str()),
        ("composition.model_required", "composition", "correctable", "author"),
    );
    assert_eq!(selected.detail, json!({ "provider": "OpenCode" }));
    assert!(selected.message.starts_with("loop iteration 2 of plan.md"), "{}", selected.message);

    assert_eq!(pass(None).code(), "composition.failed");
    let catch_all = DiagnosticSnapshot::from_diagnostic(&CompositionError::PreFlightFailed("boom".to_string()));
    assert_eq!(catch_all.code, "composition.failed");
    assert_eq!(pass(Some(catch_all)).code(), "composition.failed");
}

/// Every wrapper that adds only where its cause failed takes the cause's
/// registered code and detail, whether the cause crossed an erased boundary
/// as a snapshot or is held typed; its message keeps naming the wrapper's
/// site, and a typed cause is not reported again as its own `err.cause`.
#[test]
fn every_location_wrapper_speaks_with_its_cause() {
    use crate::harness::HarnessError;
    let timeout = || HarnessError::InvalidTimeout {
        source_path: PathBuf::from("seq.md"),
        raw: "soon".to_string(),
        detail: "`soon` is not a duration".to_string(),
        site: None,
    };
    let model = CompositionError::ModelRequired { provider: "OpenCode".to_string(), env_vars: Vec::new(), provider_origin: None };
    let invalid_key = || CompositionError::LifecycleSetInvalidKey {
        source_path: PathBuf::from("doc.md"),
        property: "loop.action".to_string(),
        path: "a..b".to_string(),
        key: "a..b".to_string(),
        message: "an empty segment".to_string(),
    };
    let blacklisted = || CompositionError::ShellApprovalUnavailable {
        command: "dd if=a of=b".to_string(),
        source_file: PathBuf::from("seq.md"),
        line: 0,
        property: Some("sequence".to_string()),
        failure: ShellApprovalFailure::Blacklisted("dangerous".to_string()),
        authored: None,
    };
    let cases: Vec<(CompositionError, &str, Value, &str)> = vec![
        (
            CompositionError::LifecyclePrepFailed {
                event: Default::default(),
                source_path: PathBuf::from("doc.md"),
                property: "initialize[0].prep".to_string(),
                target: "helper.md".to_string(),
                message: model.to_string(),
                exit_code: None,
                snapshot: Some(Box::new(DiagnosticSnapshot::from_diagnostic(&model))),
            },
            "composition.model_required",
            json!({ "provider": "OpenCode" }),
            "`prep` of `helper.md` failed",
        ),
        (
            CompositionError::PreFlightShellAuditFailed { source: HarnessError::RepoRootRequired { path: "/tmp/x".to_string() } },
            "io.read_failed",
            HarnessError::RepoRootRequired { path: "/tmp/x".to_string() }.detail(),
            "pre-flight shell approval failed",
        ),
        (
            CompositionError::SequenceTaskTimeoutInvalid {
                context: Box::new(TaskTimeoutContext { task: "task `build`".to_string(), raw: "soon".to_string() }),
                source: timeout(),
                site: Box::new(crate::composition::SequenceSite::unlocated()),
            },
            "composition.lifecycle_invalid",
            json!({ "property": "timeout", "message": "`soon` is not a duration" }),
            "`timeout` in task `build`",
        ),
        (
            CompositionError::LoopEvaluationFailed {
                source_path: PathBuf::from("doc.md"),
                property: "loop.action".to_string(),
                iteration: 1,
                source: Box::new(invalid_key()),
            },
            "composition.lifecycle_invalid",
            invalid_key().detail(),
            "`loop.action` failed after pass 1",
        ),
        (
            CompositionError::SequenceShellFailed {
                command: "dd if=a of=b".to_string(),
                source: SequenceShellCause::Refused {
                    refusal: Box::new(blacklisted()),
                    harness: HarnessError::ShellCommandBlacklisted {
                        command: "dd if=a of=b".to_string(),
                        reason: "dangerous".to_string(),
                    },
                },
                site: Box::new(crate::composition::SequenceSite::at(std::path::Path::new("seq.md"), "sequence")),
            },
            "composition.shell_approval",
            blacklisted().detail(),
            "sequence shell source `$(dd if=a of=b)` failed: shell command blacklisted",
        ),
    ];
    for (wrapper, code, detail, message) in cases {
        let selected = crate::diagnostics::DiagnosticSnapshot::select(&wrapper).expect("a registered diagnostic");
        let spec = code_spec(code).expect("a registered code");
        assert_eq!(
            (selected.code.as_str(), selected.category.as_str(), selected.disposition.as_str(), selected.origin.as_str()),
            (code, spec.category.as_str(), spec.disposition.as_str(), spec.origin.as_str()),
            "{wrapper:?}",
        );
        assert_eq!(selected.detail, detail, "{wrapper:?}");
        assert!(selected.message.starts_with(message), "{}", selected.message);
        assert_ne!(selected.cause.as_ref().map(|cause| cause.code.as_str()), Some(code), "{wrapper:?}");
    }

    // A cause that is itself the catch-all leaves the wrapper's own code.
    let catch_all = CompositionError::LoopEvaluationFailed {
        source_path: PathBuf::from("doc.md"),
        property: "loop.until".to_string(),
        iteration: 1,
        source: Box::new(CompositionError::PreFlightFailed("boom".to_string())),
    };
    assert_eq!(catch_all.code(), "composition.failed");

    // A gate error outside the approval family leaves a shell source's own code.
    let unapproved = CompositionError::SequenceShellFailed {
        command: "ls".to_string(),
        source: SequenceShellCause::Approval(HarnessError::RepoRootRequired { path: "/tmp/x".to_string() }),
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };
    assert_eq!(unapproved.code(), "composition.failed");
}

/// A task whose prompt never launched speaks with the identity of the
/// failure its wrapper raised, so a sequence's `failure` handler matches
/// `(err.code == 'agent/missing')` as a direct run's would; the
/// message keeps naming the task. Without a registered diagnostic the
/// wrapper keeps the catch-all.
#[test]
fn a_task_launch_failure_speaks_with_the_carried_identity() {
    let cause = CompositionError::ModelRequired { provider: "OpenCode".to_string(), env_vars: vec!["OPENCODE_MODEL".to_string()], provider_origin: None };
    let launch = |snapshot: Option<DiagnosticSnapshot>| CompositionError::SequenceTaskPromptLaunch {
        event: Default::default(),
        task: "review".to_string(),
        path: PathBuf::from("tasks/review.md"),
        message: cause.to_string(),
        snapshot: snapshot.map(Box::new),
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };

    let with = launch(Some(DiagnosticSnapshot::from_diagnostic(&cause)));
    let selected = crate::diagnostics::DiagnosticSnapshot::select(&with).expect("a registered diagnostic");
    assert_eq!(
        (selected.code.as_str(), selected.category.as_str(), selected.disposition.as_str(), selected.origin.as_str()),
        ("composition.model_required", "composition", "correctable", "author"),
    );
    assert_eq!(selected.detail, json!({ "provider": "OpenCode" }));
    assert!(selected.message.starts_with("task `review` could not run prompt"), "{}", selected.message);

    assert_eq!(launch(None).code(), "composition.failed");
}
// ---------------------------------------------------------------------------
// `proxy.with` diagnostics
// ---------------------------------------------------------------------------

/// Render an error's status block to plain, single-spaced text.
///
/// Assertions here are about wording, not layout. The raw block word-wraps to
/// the terminal width, threads its left rule through every wrap point, and
/// carries SGR styling between words — so a multi-word assertion against it
/// would fail on presentation rather than content.
fn render(err: &CompositionError) -> String {
    use biscuit_terminal::prelude::TerminalRenderable;
    use biscuit_terminal::terminal::Terminal;
    let term = Terminal::default();
    let raw = err.status_block(&term).render(&term);

    let mut plain = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    while let Some(ch) = chars.next() {
        match ch {
            // CSI: `ESC [` params, ending at the first final byte. `[` is
            // itself inside the final-byte range, so it must be consumed
            // before the scan starts.
            '\u{1b}' => match chars.next() {
                Some('[') => {
                    for next in chars.by_ref() {
                        if ('\u{40}'..='\u{7e}').contains(&next) {
                            break;
                        }
                    }
                }
                // OSC: `ESC ]` … terminated by BEL or ST (`ESC \`).
                Some(']') => {
                    while let Some(next) = chars.next() {
                        if next == '\u{7}' {
                            break;
                        }
                        if next == '\u{1b}' {
                            chars.next();
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\u{2503}' => plain.push(' '),
            _ => plain.push(ch),
        }
    }
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn proxy_with_not_mapping_renders_and_locates_the_with_line() {
    let err = CompositionError::LifecycleWithNotMapping {
        source_path: PathBuf::from("router.md"),
        property: "initialize[0].proxy".to_string(),
        path: "with".to_string(),
        actual: "array".to_string(),
    };
    assert!(
        matches!(
            err.frontmatter_block_spec(),
            Some(FrontmatterHighlight::Property(ref p))
                if p == "initialize[0].proxy.with"
        ),
        "the excerpt must focus the `with` property"
    );

    let rendered = render(&err);
    assert!(rendered.contains("array"), "names the authored type: {rendered}");
    assert!(
        rendered.contains("initialize[0].proxy.with"),
        "names the full property path: {rendered}"
    );
    assert!(
        rendered.contains("with: {}"),
        "the hint must offer the empty-mapping equivalence: {rendered}"
    );
}

#[test]
fn runtime_set_shape_diagnostics_share_render_highlight_and_machine_identity() {
    let cases = [
        CompositionError::LifecycleSetPositionalRemoved {
            source_path: PathBuf::from("reported.md"),
            property: "initialize[1]".to_string(),
            path: "set".to_string(),
        },
        CompositionError::LifecycleSetNotMapping {
            source_path: PathBuf::from("reported.md"),
            property: "initialize[1]".to_string(),
            path: "set".to_string(),
            actual: "whole-mapping interpolation".to_string(),
        },
        CompositionError::LifecycleSetInvalidKey {
            source_path: PathBuf::from("reported.md"),
            property: "initialize[1]".to_string(),
            path: "set".to_string(),
            key: "{{ destination }}".to_string(),
            message: "destination keys must be literal".to_string(),
        },
    ];

    for error in cases {
        assert_eq!(error.code(), "composition.lifecycle_invalid");
        assert!(matches!(
            error.frontmatter_block_spec(),
            Some(FrontmatterHighlight::Property(ref property))
                if property == "initialize[1].set"
        ));
        let detail = error.detail();
        assert_eq!(
            detail["property"],
            serde_json::json!("initialize[1].set")
        );
        assert!(detail["message"].as_str().is_some_and(|message| !message.is_empty()));

        let rendered = render(&error);
        assert!(rendered.contains("reported.md"), "{rendered}");
        assert!(
            rendered.contains("initialize[1].set"),
            "{rendered}"
        );
        assert!(rendered.contains("set: {property: value}"), "{rendered}");
    }
}

#[test]
fn proxy_with_whole_mapping_renders_named_follow_up_and_explicit_key_hint() {
    let err = CompositionError::LifecycleWithWholeMapping {
        source_path: PathBuf::from("router.md"),
        property: "failure[1].proxy".to_string(),
        path: "with".to_string(),
        raw: "{{ payload }}".to_string(),
    };
    assert!(
        matches!(
            err.frontmatter_block_spec(),
            Some(FrontmatterHighlight::Property(ref p))
                if p == "failure[1].proxy.with"
        ),
        "the excerpt must focus the diagnostic's property path"
    );

    let rendered = render(&err);
    assert!(rendered.contains("payload"), "echoes the authored span: {rendered}");
    assert!(
        rendered.contains("not supported in this version"),
        "must say this is a named follow-up, not a permanent rule: {rendered}"
    );
    assert!(
        rendered.contains("explicit keys"),
        "the hint must point at explicit-key authoring: {rendered}"
    );
}

#[test]
fn proxy_with_dynamic_key_renders_without_inventing_a_dotted_path() {
    let err = CompositionError::LifecycleWithDynamicKey {
        source_path: PathBuf::from("router.md"),
        property: "initialize[0].proxy".to_string(),
        path: "with".to_string(),
        key: "{{ dynamic }}".to_string(),
    };
    // The path stops at `with`: appending `.{{ dynamic }}` would name a
    // property that does not exist.
    assert!(
        matches!(
            err.frontmatter_block_spec(),
            Some(FrontmatterHighlight::Property(ref p))
                if p == "initialize[0].proxy.with"
        ),
        "the excerpt must focus the diagnostic's property path"
    );

    let rendered = render(&err);
    assert!(rendered.contains("dynamic"), "names the offending key: {rendered}");
    assert!(
        rendered.contains("never interpolated"),
        "must explain that only values resolve: {rendered}"
    );
    assert!(
        rendered.contains("literal key"),
        "the hint must offer the fix: {rendered}"
    );
}

#[test]
fn with_unsupported_renders_verb_and_the_two_verbs_that_take_an_overlay() {
    let err = CompositionError::LifecycleWithUnsupported {
        source_path: PathBuf::from("router.md"),
        property: "failure[0].resume".to_string(),
        verb: "resume".to_string(),
    };
    assert!(
        matches!(
            err.frontmatter_block_spec(),
            Some(FrontmatterHighlight::Property(ref p)) if p == "failure[0].resume"
        ),
        "the excerpt must focus the diagnostic's property path"
    );

    let rendered = render(&err);
    assert!(rendered.contains("resume"), "names the receiving verb: {rendered}");
    assert!(
        rendered.contains("proxy: { target"),
        "the hint must show the proxy overlay form: {rendered}"
    );
    assert!(
        rendered.contains("retry: { with"),
        "the hint must show the retry overlay form: {rendered}"
    );
}

#[test]
fn proxy_with_diagnostics_share_the_lifecycle_authoring_code_and_project_facets() {
    // The lifecycle family shares one code; the `property`/`message` facets
    // are what distinguish these for finer handlers, so both must project.
    let cases = [
        CompositionError::LifecycleWithNotMapping {
            source_path: PathBuf::from("router.md"),
            property: "initialize[0].proxy".to_string(),
            path: "with".to_string(),
            actual: "array".to_string(),
        },
        CompositionError::LifecycleWithWholeMapping {
            source_path: PathBuf::from("router.md"),
            property: "initialize[0].proxy".to_string(),
            path: "with".to_string(),
            raw: "{{ payload }}".to_string(),
        },
        CompositionError::LifecycleWithDynamicKey {
            source_path: PathBuf::from("router.md"),
            property: "initialize[0].proxy".to_string(),
            path: "with".to_string(),
            key: "{{ k }}".to_string(),
        },
        CompositionError::LifecycleWithUnsupported {
            source_path: PathBuf::from("router.md"),
            property: "initialize[0].resume".to_string(),
            verb: "resume".to_string(),
        },
    ];
    for err in &cases {
        assert_eq!(err.code(), "composition.lifecycle_invalid", "for: {err:?}");
        let detail = err.detail();
        assert!(
            detail.get("property").and_then(|v| v.as_str()).is_some(),
            "`property` facet must project for: {err:?}"
        );
        assert!(
            detail.get("message").and_then(|v| v.as_str()).is_some(),
            "`message` facet must project for: {err:?}"
        );
    }
}

// -- Focused frontmatter excerpts (R6) ------------------------------------------

// A frozen copy of `prompts/clarify.md`, intentionally not kept in step with the
// live prompt.
const CLARIFY: &str = include_str!("../../../tests/fixtures/frozen_prompts/prompts/clarify.md");

/// The 1-based line of the first line of `text` that starts with `prefix`.
fn line_starting_with(text: &str, prefix: &str) -> usize {
    text.lines()
        .position(|line| line.starts_with(prefix))
        .map(|idx| idx + 1)
        .unwrap_or_else(|| panic!("no line starts with {prefix:?}"))
}

fn missing(name: &str) -> MissingProperty {
    MissingProperty {
        name: name.to_string(),
        type_label: None,
        description: None,
        interactive_shape: None,
    }
}

#[test]
fn caller_input_schema_problem_in_clarify_highlights_the_arm_declaration() {
    // The C5 report: `/spec` against the shipped `clarify.md` once rendered all
    // 29 lines with nothing highlighted.
    let source = source_from(CLARIFY);
    let spec_line = line_starting_with(CLARIFY, "    - spec:");
    let cases = [
        CompositionError::SchemaValidation {
            source_path: PathBuf::from("prompts/clarify.md"),
            message: "no existing file matched reference `fix`".to_string(),
            problems: vec!["/spec".to_string()],
            violations: Vec::new(),
            failures: Vec::new(),
        },
        CompositionError::UnresolvedFileReference {
            source_path: PathBuf::from("prompts/clarify.md"),
            property: "spec".to_string(),
            provided: "fix".to_string(),
            alternatives: vec![vec![vec!["**/*spec*.md".to_string()]]],
            is_array: false,
            reason: "no existing file matched reference `fix`".to_string(),
            problem: Box::new({
                let mut problem = simplified_schema::yaml_documents::locating_problem(&["spec".to_string()]);
                problem.code = simplified_schema::ValidationProblemCode::InvalidFileReference;
                problem.file_reference = Some(simplified_schema::FileReferenceDiagnostic::NoMatch { raw: "fix".into(), resolved_from: None });
                problem.message = "no existing file matched reference `fix`".into();
                problem
            }),
        },
        CompositionError::MissingProperties {
            source_path: PathBuf::from("prompts/clarify.md"),
            missing: vec![missing("spec")],
            frontmatter_description: None,
            pointer_paths: Vec::new(),
        },
    ];

    for err in cases {
        let code = err.code();
        let err = err.enrich_frontmatter(&source, true);
        let excerpt = err.frontmatter_excerpt().expect("the declaration is locatable");
        assert_eq!(excerpt.highlighted_lines(), vec![spec_line], "{code}");
        let block_lines = CLARIFY.lines().skip(1).position(|l| l == "---").unwrap() + 2;
        let shown: usize = excerpt.line_spans().iter().map(|(s, e)| e - s + 1).sum();
        assert!(shown < block_lines, "{code}: {shown} of {block_lines} lines");
    }
}

#[test]
fn several_schema_problems_show_the_union_of_their_regions() {
    let doc = "---\n$schema:\n  alpha: string(required)\n  beta: string\n  c: string\n  d: string\n  e: string\n  f: string\n  g: string\n  h: string\n  omega: string(required)\nbeta: 42\n---\nbody\n";
    let source = source_from(doc);

    let validation = CompositionError::SchemaValidation {
        source_path: PathBuf::from("review.md"),
        message: "invalid".to_string(),
        problems: vec!["/alpha".to_string(), "/omega".to_string()],
        violations: Vec::new(),
        failures: Vec::new(),
    }
    .enrich_frontmatter(&source, true);
    let excerpt = validation.frontmatter_excerpt().expect("both are declared");
    assert_eq!(excerpt.highlighted_lines(), vec![3, 11]);
    assert_eq!(excerpt.line_spans(), vec![(1, 6), (8, 13)]);

    // Missing entries and raw-schema pointer paths focus the same way, and a
    // same-named top-level key (`beta`, line 12) is shown with its declaration.
    let missing_err = CompositionError::MissingProperties {
        source_path: PathBuf::from("review.md"),
        missing: vec![missing("alpha")],
        frontmatter_description: None,
        pointer_paths: vec!["/beta".to_string(), "/nope".to_string()],
    }
    .enrich_frontmatter(&source, true);
    let excerpt = missing_err.frontmatter_excerpt().expect("declared properties");
    assert_eq!(excerpt.highlighted_lines(), vec![3, 4, 12]);
}

#[test]
fn inline_sequence_mismatch_focuses_prompt_and_sequence() {
    let doc = "---\nprompt: Do it\na: 1\nb: 2\nc: 3\nd: 4\ne: 5\nf: 6\ng: 7\nsequence:\n  - task: x\n---\nbody\n";
    let err = CompositionError::InlineComposeSequenceMismatch {
        source_path: PathBuf::from("review.md"),
    }
    .enrich_frontmatter(&source_from(doc), true);

    let excerpt = err.frontmatter_excerpt().expect("both keys are authored");
    assert_eq!(excerpt.highlighted_lines(), vec![2, 10]);
}

#[test]
fn shell_expansion_failure_is_excerpted_only_for_a_frontmatter_origin() {
    use darkmatter::markdown::compose::shell_expansion::{ShellCommandOrigin, ShellExpansionError};

    let doc = "---\ntitle: x\na: 1\nb: 2\nc: 3\nd: 4\ncmd: \"$(false)\"\n---\nbody\n::shell false\n";
    let source = source_from(doc);
    let failure = |origin| CompositionError::ShellExpansionFailed {
        source_path: PathBuf::from("review.md"),
        error: Box::new(ShellExpansionError::Denied {
            ctx: Box::new(biscuit_terminal::errors::SourceContext::new(
                PathBuf::from("review.md"),
                PathBuf::from("review.md"),
                doc,
            )),
            command: "false".to_string(),
            origin,
        }),
    };

    let frontmatter = failure(ShellCommandOrigin::Frontmatter {
        key: "cmd".to_string(),
        line: Some(7),
    })
    .enrich_frontmatter(&source, true);
    let excerpt = frontmatter.frontmatter_excerpt().expect("the key is authored");
    assert_eq!(excerpt.highlighted_lines(), vec![7]);
    assert_eq!(excerpt.line_spans(), vec![(4, 8)]);

    let body = failure(ShellCommandOrigin::Body { line: 10 }).enrich_frontmatter(&source, true);
    assert!(body.frontmatter_excerpt().is_none(), "got: {body:?}");
}

/// A prompt argument that resolved to nothing names its biscuit-file class in
/// a `failure:` row, the row the entry-point parity matrix reads; an error
/// with no reference names none.
#[test]
fn unresolved_prompt_arguments_render_their_failure_class() {
    use biscuit_file::ResolutionFailure;
    use biscuit_terminal::prelude::TerminalRenderable;
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let escape = CompositionError::InvalidReference {
        reference: "../outside.md".into(),
        source: biscuit_file::FileReferenceError::RelativeTreeEscape {
            base_dir: PathBuf::from("/repo"),
            candidate: PathBuf::from("/outside.md"),
            reference: "../outside.md".into(),
        },
    };
    let cases = [
        (escape, Some(("invalid-reference", ResolutionFailure::InvalidReference))),
        (CompositionError::FileNotFound("x.md".into()), Some(("no-match", ResolutionFailure::NoMatch))),
        (CompositionError::AutocompleteNotInteractive, Some(("no-match", ResolutionFailure::NoMatch))),
        (
            CompositionError::AutocompleteNoMatches { query: "q".into() },
            Some(("no-match", ResolutionFailure::NoMatch)),
        ),
        (CompositionError::NotMarkdown("x.txt".into()), None),
    ];
    let term = Terminal::new_optimistic(80);
    for (err, expected) in cases {
        assert_eq!(err.resolution_failure(), expected.map(|(_, class)| class), "{err:?}");
        let rendered = strip_escape_codes(err.status_block(&term).render(&term));
        match expected {
            Some((name, _)) => assert!(rendered.contains(&format!("failure: {name}")), "{err:?}: {rendered}"),
            None => assert!(!rendered.contains("failure:"), "{err:?}: {rendered}"),
        }
    }
}

// -- literal code-span contents --------------------------------------------
//
// A code span's contents are literal, so a value a diagnostic places between
// backticks must reach the terminal exactly as authored: Prose escaping there
// would show its backslashes. Each value carries an underscore pair, brackets,
// braces, and a backslash.

/// The authored value for one diagnostic field, tagged so each argument of a
/// multi-value diagnostic is asserted separately.
fn code_value(tag: &str) -> String {
    format!(r"{tag}_a_[x]{{{{ctx.area}}}}a\b")
}

/// Render `err` on a wide, colorless terminal and assert every value appears
/// exactly as authored, with no Prose escape added to any of them.
fn assert_code_values_render_literally(err: &CompositionError, values: &[String]) {
    use biscuit_terminal::errors::BlockError;
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let term = Terminal::builder()
        .width(500)
        .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
        .build();
    let rendered = strip_escape_codes(err.report_block_error(&term));
    for value in values {
        assert!(rendered.contains(value.as_str()), "{err:?}: `{value}` must render literally:\n{rendered}");
    }
    for escaped in [r"\_", r"\[", r"\{", r"a\\b"] {
        assert!(!rendered.contains(escaped), "{err:?}: escape `{escaped}` leaked into:\n{rendered}");
    }
}

#[test]
fn lifecycle_diagnostics_show_code_span_values_literally() {
    let source_path = || PathBuf::from("prompts/review.md");
    let v = code_value;
    let cases = vec![
        (
            CompositionError::LifecycleNestedSpanInLiteral {
                source_path: source_path(),
                property: "success.say".into(),
                literal: v("literal"),
                nested: v("nested"),
                suggestion: None,
            },
            vec![v("literal"), v("nested"), "`{{ … }}` inside a quoted string".to_string()],
        ),
        (
            CompositionError::LifecycleEvaluationError {
                source_path: source_path(),
                event: "start".into(),
                surface: "say".into(),
                message: "boom".into(),
                property: Some(v("property")),
                reason: LifecycleEvaluationReason::Expression,
                cause: None,
            },
            vec![v("property")],
        ),
        (
            CompositionError::RemovedValidationKey {
                source_path: source_path(),
                key: v("key"),
                replacement: "use a stack".into(),
            },
            vec![v("key")],
        ),
        (
            CompositionError::LifecycleActionInvalidShortForm {
                source_path: source_path(),
                property: "start".into(),
                raw: v("raw"),
                message: "bad".into(),
            },
            vec![v("raw")],
        ),
        (
            CompositionError::LifecycleSetInvalidKey {
                source_path: source_path(),
                property: "start".into(),
                path: "set".into(),
                key: v("key"),
                message: "bad".into(),
            },
            vec![v("key")],
        ),
        (
            CompositionError::LifecycleWithWholeMapping {
                source_path: source_path(),
                property: "start".into(),
                path: "with".into(),
                raw: v("raw"),
            },
            vec![v("raw")],
        ),
        (
            CompositionError::LifecycleWithDynamicKey {
                source_path: source_path(),
                property: "start".into(),
                path: "with".into(),
                key: v("key"),
            },
            vec![v("key")],
        ),
        (
            CompositionError::LifecycleWithEvaluationFailed {
                source_path: source_path(),
                property: "start".into(),
                path: "with.spec".into(),
                target: v("target"),
                message: "boom".into(),
                cause: None,
            },
            vec![v("target")],
        ),
        (
            CompositionError::LifecycleProxyWithoutOwningCoordinator {
                source_path: source_path(),
                property: "start".into(),
                target: v("target"),
                command: "claude".into(),
            },
            vec![v("target")],
        ),
        (
            CompositionError::LifecycleProxyCycle {
                source_path: source_path(),
                target: v("target"),
                chain: vec![v("first"), v("second")],
                limit: 8,
            },
            vec![v("target"), v("first"), v("second")],
        ),
        (
            CompositionError::LifecycleShortFormRemoved {
                source_path: source_path(),
                property: "start".into(),
                raw: v("raw"),
                rewrite: v("rewrite"),
            },
            vec![v("raw"), v("rewrite")],
        ),
        (
            CompositionError::InvalidFileReference {
                context: Box::new(FileReferenceContext {
                    source_path: source_path(),
                    event: Some("initialize".to_string()),
                    property: "initialize".to_string(),
                    reference: v("reference"),
                    hint: "A `proxy` target must name an existing Markdown document.".to_string(),
                }),
                source: crate::harness::HarnessError::PathResolutionFailed {
                    raw: "nope.md".to_string(),
                    failure: crate::harness::PathResolutionFailure::TargetMissing,
                    source_path: Some(PathBuf::from("/repo/run.md")),
                    resolved: Some(PathBuf::from("/repo/nope.md")),
                    resolution: None,
                },
            },
            vec![v("reference")],
        ),
    ];
    for (err, values) in cases {
        assert_code_values_render_literally(&err, &values);
    }
}

#[test]
fn nested_span_suggestion_names_the_wrapper_without_escapes() {
    let err = CompositionError::LifecycleNestedSpanInLiteral {
        source_path: PathBuf::from("prompts/review.md"),
        property: "success.say".into(),
        literal: "'a {{x}}'".into(),
        nested: "{{x}}".into(),
        suggestion: Some("'a ' + x".into()),
    };
    assert_code_values_render_literally(&err, &["its `{{ }}` wrapper".to_string()]);
}

#[test]
fn selection_diagnostics_show_code_span_values_literally() {
    let query = code_value("query");
    let cases = [
        CompositionError::AutocompleteNoMatches { query: query.clone() },
        CompositionError::AutocompleteOverCap { query: query.clone(), cap: 50 },
        CompositionError::AutocompleteCancelled { query: query.clone() },
    ];
    for err in cases {
        assert_code_values_render_literally(&err, std::slice::from_ref(&query));
    }
}

#[test]
fn selection_query_holding_a_backtick_stays_one_code_span() {
    use biscuit_terminal::errors::BlockError;
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let err = CompositionError::AutocompleteNoMatches { query: "q`_a_`".into() };
    let term = Terminal::builder()
        .width(500)
        .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
        .build();
    let rendered = strip_escape_codes(err.report_block_error(&term));
    // A double-backtick fence keeps the value's own backtick inside one span.
    assert!(rendered.contains("query `` q`_a_` ``."), "{rendered}");
}

#[test]
fn schema_parse_diagnostic_shows_the_property_literally() {
    let property = code_value("property");
    let err = CompositionError::SchemaParse {
        diagnostics: Vec::new(),
        source_path: PathBuf::from("prompts/review.md"),
        property: Some(property.clone()),
        message: "bad type".into(),
        span: None,
    };
    assert_code_values_render_literally(&err, &[property]);
}

// -------------------------------------------------------------------------
// Display rows: a diagnostic that lists items one per row keeps every row,
// rather than joining them into one wrapped paragraph.
// -------------------------------------------------------------------------

/// The block's visible rows on a wide colorless terminal: escape codes
/// stripped, the `┃` border removed, each row trimmed. Blank rows are kept so
/// paragraph gaps stay observable.
fn display_rows(err: &CompositionError) -> Vec<String> {
    use biscuit_terminal::errors::BlockError;
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let term = Terminal::builder()
        .width(500)
        .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
        .build();
    strip_escape_codes(err.report_block_error(&term))
        .lines()
        .map(|line| line.trim_start().trim_start_matches('┃').trim().to_string())
        .collect()
}

/// Asserts a row starting with `heading` is immediately followed by exactly
/// `items` as rows in order, and that no other row repeats any of them.
#[track_caller]
fn assert_rows_follow(rows: &[String], heading: &str, items: &[&str]) {
    let at = rows
        .iter()
        .position(|row| row.starts_with(heading))
        .unwrap_or_else(|| panic!("heading row `{heading}` missing: {rows:#?}"));
    let following: Vec<&str> = rows[at + 1..]
        .iter()
        .take(items.len())
        .map(String::as_str)
        .collect();
    assert_eq!(following, items, "rows after `{heading}`: {rows:#?}");
    for item in items {
        assert_eq!(
            rows.iter().filter(|row| row.contains(item)).count(),
            1,
            "`{item}` must appear on exactly one row: {rows:#?}"
        );
    }
}

#[test]
fn lifecycle_invalid_property_lists_each_expected_field_on_its_own_row() {
    let err = CompositionError::LifecycleInvalid { fault: darkmatter::lifecycle::error::ShapeFault::of(darkmatter::lifecycle::error::ShapeRule::LoopType),
        property: "success".into(),
        message: "unknown field `speek`".into(),
        source_file: PathBuf::from("prompts/run.md"),
        unknown_field: Some("speek".into()),
        expected_fields: vec!["say".into(), "effect".into()],
    };
    let rows = display_rows(&err);
    assert_rows_follow(&rows, "Expected one of:", &["- `say`", "- `effect`"]);
}

#[test]
fn invalid_file_reference_plan_lists_each_candidate_on_its_own_row() {
    let repo = tempfile::tempdir().unwrap();
    let err = implicit_reference_error("missing.md", repo.path());
    let rows = display_rows(&err);
    let tried: Vec<&String> = rows.iter().filter(|row| row.starts_with(['1', '2'])).collect();
    assert_eq!(tried.len(), 2, "one row per candidate: {rows:#?}");
    assert!(tried[0].starts_with("1. ") && tried[0].ends_with("missing.md"), "{rows:#?}");
    assert!(tried[1].starts_with("2. ") && tried[1].ends_with("missing.md"), "{rows:#?}");
    let heading = rows.iter().position(|row| row == "Tried:").expect("`Tried:` row");
    assert_eq!(&rows[heading + 1], tried[0], "{rows:#?}");
}

#[test]
fn composed_body_empty_lists_each_override_on_its_own_row() {
    let err = CompositionError::ComposedBodyEmpty {
        source_path: PathBuf::from("prompts/run.md"),
        mode: super::super::types::CompositionMode::ChainedDocument,
        inline_input: None,
        provided_overrides: vec!["topic".into(), "tone".into()],
        cause: darkmatter::findings::EmptyBodyCause::EmptyRendered,
    };
    let rows = display_rows(&err);
    assert_rows_follow(&rows, "Provided overrides:", &["- `topic`", "- `tone`"]);
}

#[test]
fn composed_body_empty_inline_edits_the_value_that_supplied_the_prompt() {
    use darkmatter::findings::EmptyBodyCause;

    for (input, edit) in [
        (InlinePromptInput::Frontmatter { position: None }, "frontmatter `prompt:`"),
        (InlinePromptInput::Caller, "the supplied `prompt=` or `--set` value"),
        (InlinePromptInput::Overlay, "the supplying overlay's `prompt` value"),
        (InlinePromptInput::LifecycleOverlay, "the lifecycle overlay's `prompt` value"),
        (InlinePromptInput::TaskWith, "the task's `with.prompt` value"),
    ] {
        let (message, hint) = input.finding_text(&EmptyBodyCause::EmptyRendered);
        assert!(message.ends_with("rendered to nothing."), "{message}");
        assert_eq!(hint, format!("write prompt text in {edit}"), "{input:?}");
    }
}

/// The block names what the composition proved, never a guess: each excluded
/// block by its line and condition, and the cause's own next step.
#[test]
fn composed_body_empty_names_each_excluded_block_and_claims_nothing_else() {
    let err = CompositionError::ComposedBodyEmpty {
        source_path: PathBuf::from("prompts/run.md"),
        mode: super::super::types::CompositionMode::ChainedDocument,
        inline_input: None,
        provided_overrides: Vec::new(),
        cause: darkmatter::findings::EmptyBodyCause::ExcludedBlocks {
            blocks: vec![darkmatter::findings::ExcludedBlock { line: 4, authored_column: Some(1), condition: "review".into(), excerpt: None }],
        },
    };
    let rows = display_rows(&err);
    assert_rows_follow(
        &rows,
        "Every block was left out because its condition was false:",
        &["- line 4: `review`"],
    );
    let whitespace = CompositionError::ComposedBodyEmpty {
        source_path: PathBuf::from("prompts/run.md"),
        mode: super::super::types::CompositionMode::ChainedDocument,
        inline_input: None,
        provided_overrides: Vec::new(),
        cause: darkmatter::findings::EmptyBodyCause::Whitespace,
    };
    let rows = display_rows(&whitespace);
    assert!(rows.iter().any(|row| row.contains("contains only whitespace")), "{rows:#?}");
    assert!(!rows.iter().any(|row| row.contains("when")), "{rows:#?}");
}

#[test]
fn schema_validation_lists_each_problem_on_its_own_row() {
    let err = CompositionError::SchemaValidation {
        source_path: PathBuf::from("prompts/run.md"),
        message: "two problems".into(),
        problems: vec!["/topic".into(), "/tone".into()],
        violations: Vec::new(),
        failures: Vec::new(),
    };
    let rows = display_rows(&err);
    assert_rows_follow(&rows, "Problems:", &["- `/topic`", "- `/tone`"]);
}

#[test]
fn missing_properties_lists_each_typed_property_on_its_own_row() {
    let err = CompositionError::MissingProperties {
        source_path: PathBuf::from("prompts/run.md"),
        missing: vec![
            MissingProperty {
                name: "topic".into(),
                type_label: Some("string".into()),
                description: None,
                interactive_shape: None,
            },
            MissingProperty {
                name: "tone".into(),
                type_label: Some("enum(formal|casual)".into()),
                description: None,
                interactive_shape: None,
            },
        ],
        frontmatter_description: None,
        pointer_paths: Vec::new(),
    };
    let rows = display_rows(&err);
    assert_rows_follow(
        &rows,
        "Missing:",
        &["- `topic`: string", "- `tone`: enum(formal|casual)"],
    );
}

#[test]
fn missing_properties_lists_each_pointer_on_its_own_row() {
    let err = CompositionError::MissingProperties {
        source_path: PathBuf::from("prompts/run.md"),
        missing: Vec::new(),
        frontmatter_description: None,
        pointer_paths: vec!["/topic".into(), "/tone".into()],
    };
    let rows = display_rows(&err);
    assert_rows_follow(&rows, "Validation problems:", &["- `/topic`", "- `/tone`"]);
}

fn sequence_step(
    step: usize,
    missing: Vec<MissingProperty>,
    pointer_paths: Vec<String>,
) -> SequenceMissingPropertiesEntry {
    SequenceMissingPropertiesEntry {
        subject: SequenceMissingSubject::Step { number: step, name: format!("step{step}") },
        source_path: PathBuf::from("prompts/seq.md"),
        missing,
        frontmatter_description: Some(format!("what step {step} does")),
        pointer_paths,
    }
}

#[test]
fn sequence_missing_properties_keeps_each_step_description_and_property_row() {
    let property = |name: &str| MissingProperty {
        name: name.into(),
        type_label: Some("string".into()),
        description: None,
        interactive_shape: None,
    };
    let err = CompositionError::SequenceMissingProperties {
        failure_count: 2,
        failures: vec![
            sequence_step(1, vec![property("topic"), property("tone")], Vec::new()),
            sequence_step(2, vec![property("audience")], Vec::new()),
        ],
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };
    let rows = display_rows(&err);
    assert_rows_follow(
        &rows,
        "Step 1: step1 (",
        &["what step 1 does", "- `topic`: string", "- `tone`: string"],
    );
    assert_rows_follow(
        &rows,
        "Step 2: step2 (",
        &["what step 2 does", "- `audience`: string"],
    );
}

/// A sequence document owes its own inputs even when it has no steps, so its
/// entry is headed by the document (and the reference that reached it), never
/// by an invented step number.
#[test]
fn sequence_missing_properties_heads_a_document_entry_by_its_file_and_container() {
    let property = |name: &str| MissingProperty {
        name: name.into(),
        type_label: Some("file".into()),
        description: Some("the spec".into()),
        interactive_shape: None,
    };
    let document = |container: &str, path: &str| SequenceMissingPropertiesEntry {
        subject: SequenceMissingSubject::Document { property: container.into() },
        source_path: PathBuf::from(path),
        missing: vec![property("spec")],
        frontmatter_description: None,
        pointer_paths: Vec::new(),
    };
    let err = CompositionError::SequenceMissingProperties {
        failure_count: 3,
        failures: vec![
            document("", "prompts/complete.yaml"),
            document("sequence[1].sequence", "prompts/child.yaml"),
            sequence_step(1, vec![property("topic")], Vec::new()),
        ],
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };
    let rows = display_rows(&err);
    assert!(
        rows.iter().any(|row| row.contains("Missing required schema properties in 1 step and 2 documents of the sequence.")),
        "{rows:#?}"
    );
    let root = rows.iter().position(|row| row.starts_with("Document ") && row.contains("complete.yaml"))
        .unwrap_or_else(|| panic!("no root document heading: {rows:#?}"));
    assert!(!rows[root].contains('('), "the root names no container: {}", rows[root]);
    assert_eq!(rows[root + 1], "- `spec`: file — the spec", "{rows:#?}");
    let nested = rows.iter().find(|row| row.contains("child.yaml"))
        .unwrap_or_else(|| panic!("no nested document heading: {rows:#?}"));
    assert!(nested.starts_with("Document ") && nested.ends_with("(`sequence[1].sequence`)"), "{nested}");
    assert!(rows.iter().any(|row| row.starts_with("Step 1: step1 (")), "{rows:#?}");
    assert!(!rows.iter().any(|row| row.starts_with("Step 0")), "{rows:#?}");
}

#[test]
fn sequence_missing_properties_lists_each_pointer_on_its_own_row() {
    let err = CompositionError::SequenceMissingProperties {
        failure_count: 1,
        failures: vec![sequence_step(
            1,
            Vec::new(),
            vec!["/topic".into(), "/tone".into()],
        )],
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };
    let rows = display_rows(&err);
    assert_rows_follow(
        &rows,
        "Step 1: step1 (",
        &["what step 1 does", "- `/topic`", "- `/tone`"],
    );
}

#[test]
fn agent_resolution_failure_lists_each_installed_agent_on_its_own_row() {
    let err = CompositionError::AgentResolutionFailed {
        source_path: PathBuf::from("prompts/run.md"),
        state: AgentResolutionState::SingleInvalid { hint: "nope".into() },
        installed: vec![Provider::Claude, Provider::Codex],
    };
    let rows = display_rows(&err);
    let listed: Vec<&String> = rows.iter().filter(|row| row.starts_with("- ")).collect();
    assert_eq!(
        listed,
        [&format!("- {}", Provider::Claude), &format!("- {}", Provider::Codex)],
        "{rows:#?}"
    );
}

#[test]
fn agent_resolution_breakdown_keeps_each_bullet_on_its_own_row() {
    let err = CompositionError::AgentResolutionFailed {
        source_path: PathBuf::from("prompts/run.md"),
        state: AgentResolutionState::NoAgent,
        installed: vec![Provider::Claude],
    };
    let rows = display_rows(&err);
    assert_eq!(
        rows.iter().filter(|row| row.starts_with("- ")).count(),
        3,
        "{rows:#?}"
    );
}

#[test]
fn loop_iteration_failure_keeps_the_watchdog_detail_row() {
    let err = CompositionError::LoopIterationFailed {
        event: Default::default(),
        iteration: 2,
        prompt_path: PathBuf::from("plan.md"),
        exit_code: 1,
        reason: "step_timeout\n  ↳ no stream activity for 30m".into(),
        exit_reason: Some("step_timeout".into()),
        snapshot: None,
    };
    let rows = display_rows(&err);
    assert_rows_follow(&rows, "step_timeout", &["↳ no stream activity for 30m"]);
}

#[test]
fn loop_rate_limit_keeps_the_provider_message_row() {
    let err = CompositionError::LoopRateLimited {
        iteration: 1,
        prompt_path: PathBuf::from("plan.md"),
        provider: None,
        model: None,
        reset_at: None,
        message: Some("Usage limit reached".into()),
    };
    let rows = display_rows(&err);
    assert_rows_follow(
        &rows,
        "loop halted at iteration 1 of plan.md: provider rate limited",
        &["↳ Usage limit reached"],
    );
}

#[test]
fn a_message_hint_row_stays_its_own_row() {
    // The catch-all block shows the variant's `Display`, whose glob hint is a
    // row of its own.
    let err = CompositionError::FileNotFound("plans/*.md".into());
    let message = err.to_string();
    let (first, hint) = message.split_once('\n').expect("a glob reference carries a hint row");
    let rows = display_rows(&err);
    assert_rows_follow(&rows, first, &[hint]);

    let err = CompositionError::SchemaLoad {
        diagnostics: Vec::new(),
        source_path: PathBuf::from("prompts/run.md"),
        message: message.clone(),
    };
    let rows = display_rows(&err);
    assert_rows_follow(&rows, first, &[hint]);
}

#[test]
fn a_blank_line_in_a_row_paragraph_still_separates_paragraphs() {
    let err = CompositionError::SchemaValidation {
        source_path: PathBuf::from("prompts/run.md"),
        message: "First\n\nSecond".into(),
        problems: Vec::new(),
        violations: Vec::new(),
        failures: Vec::new(),
    };
    let rows = display_rows(&err);
    let first = rows.iter().position(|row| row == "First").expect("`First` row");
    assert_eq!(rows[first + 1], "", "a blank row between paragraphs: {rows:#?}");
    assert_eq!(rows[first + 2], "Second", "{rows:#?}");
}

#[test]
fn lifecycle_renamed_event_is_a_lifecycle_authoring_error_naming_the_replacement() {
    let err = CompositionError::LifecycleRenamedEvent {
        source_path: PathBuf::from("prompts/review.md"),
        authored: "failed".to_string(),
        replacement: "blocked".to_string(),
    };
    assert_eq!(err.code(), "composition.lifecycle_invalid");
    assert_eq!(err.detail()["property"], json!("failed"));
    assert!(err.detail()["message"].as_str().is_some_and(|message| message.contains("`blocked`")));
    let term = Terminal::new_optimistic(80);
    let rendered = strip_escape_codes(err.status_block(&term).render(&term));
    // Inline code may lose its backticks when rendered.
    let prose = rendered.replace(['┃', '`'], " ").split_whitespace().collect::<Vec<_>>().join(" ");
    assert!(prose.contains("renamed lifecycle event"), "{prose}");
    assert!(prose.contains("Rename the failed: key to blocked:"), "{prose}");
}

mod check_failed {
    use super::*;
    use crate::composition::lifecycle_context::{LifecycleErrorInfo, LifecycleErrorInfoExt};
    use crate::diagnostics::{DiagnosticSnapshot, select_effective_diagnostic};
    use darkmatter::findings::{Diagnostic as Finding, FindingSink, Severity as FindingSeverity, Subject};

    /// A report whose first row is not the cause, as when a later task's
    /// failure is the one the real run returns.
    fn report() -> darkmatter::findings::FindingReport {
        let mut sink = FindingSink::new();
        let subject = sink.register_subject(Subject::document("seq.md", Some(PathBuf::from("seq.md"))));
        sink.push(subject, Finding::actionable("composition.missing_properties", FindingSeverity::Error, "`topic` has no value", "pass `topic=…`"));
        sink.finish()
    }

    /// Causes of each shape the selector treats differently: a plain
    /// semantic error, one behind a transparent wrapper, and one with a
    /// registered cause of its own.
    fn causes() -> Vec<CompositionError> {
        vec![
            CompositionError::FileNotFound("./missing.md".to_string()),
            CompositionError::FileNotFound("./missing.md".to_string()).already_emitted(),
            CompositionError::SequenceInteractiveRejected { path: PathBuf::from("seq.md"), site: Box::new(crate::composition::SequenceSite::unlocated()) },
        ]
    }

    #[test]
    fn every_err_field_and_the_snapshot_are_the_causes() {
        for cause in causes() {
            let expected = DiagnosticSnapshot::select(&cause).expect("the cause is registered");
            let expected_info = LifecycleErrorInfo::from_composition_error(&cause);
            let expected_erased = LifecycleErrorInfo::from_error_or_action("sequence", &cause);
            let expected_text = cause.to_string();
            let wrapped = CompositionError::check_failed(cause, report());

            assert_eq!(DiagnosticSnapshot::select(&wrapped).as_ref(), Some(&expected), "{wrapped:?}");
            assert_eq!(wrapped.to_string(), expected_text);
            let info = LifecycleErrorInfo::from_composition_error(&wrapped);
            assert_eq!((info.kind, info.variant, info.msg, info.snapshot), (expected_info.kind, expected_info.variant, expected_info.msg, expected_info.snapshot));
            let erased = LifecycleErrorInfo::from_error_or_action("sequence", &wrapped);
            assert_eq!((erased.kind, erased.variant, erased.msg, erased.snapshot), (expected_erased.kind, expected_erased.variant, expected_erased.msg, expected_erased.snapshot));
        }
    }

    /// The cause is not stored a second time as its own `err.cause`.
    #[test]
    fn the_stored_cause_chain_gains_no_entry() {
        let cause = CompositionError::FileNotFound("./missing.md".to_string());
        let wrapped = CompositionError::check_failed(cause, report());
        assert!(DiagnosticSnapshot::select(&wrapped).unwrap().cause.is_none());
        let selected = select_effective_diagnostic(&wrapped).and_then(|selected| selected.diagnostic()).unwrap();
        assert!(crate::diagnostics::next_registered_cause(selected).is_none());
    }

    #[test]
    fn the_report_is_kept_once_and_the_first_one_wins() {
        let wrapped = CompositionError::check_failed(CompositionError::FileNotFound("a.md".into()), report());
        let empty = darkmatter::findings::FindingSink::new().finish();
        let rewrapped = CompositionError::check_failed(wrapped, empty);
        assert_eq!(rewrapped.check_report().map(|report| report.diagnostics().len()), Some(1));
        assert!(matches!(rewrapped.checked_cause(), CompositionError::FileNotFound(_)));
    }
}

/// The innermost layer that knows a site decides it: `locate_sequence`
/// fills an unlocated site and leaves a located one as it was.
#[test]
fn locate_sequence_fills_only_what_the_site_does_not_know() {
    let unlocated = CompositionError::SequenceEmpty { site: Box::new(SequenceSite::unlocated()) };
    let located = unlocated.locate_sequence(Path::new("seq.md"), "sequence[0].sequence", Some("child"));
    assert_eq!(
        located.sequence_site(),
        Some(&SequenceSite::at(Path::new("seq.md"), "sequence[0].sequence").in_task("child"))
    );

    // An outer caller does not move it.
    let relocated = located.locate_sequence(Path::new("outer.md"), "sequence[3]", Some("outer"));
    assert_eq!(relocated.sequence_site().and_then(|site| site.file.as_deref()), Some(Path::new("seq.md")));
    assert_eq!(relocated.sequence_site().and_then(|site| site.task.as_deref()), Some("child"));

    // A known property without a file takes the caller's file and keeps
    // its own property; an empty caller property names the whole file.
    let mut site = SequenceSite { property: Some("sequence[1].name".into()), ..SequenceSite::unlocated() };
    site.fill(Path::new("rows.yaml"), "", None);
    assert_eq!(site, SequenceSite::at(Path::new("rows.yaml"), "sequence[1].name"));
    let whole = CompositionError::SequenceEmpty { site: Box::new(SequenceSite::unlocated()) }.locate_sequence(Path::new("rows.yaml"), "", None);
    assert_eq!(whole.sequence_site(), Some(&SequenceSite::file(Path::new("rows.yaml"))));

    // Control: an error with no site is returned unchanged.
    let other = CompositionError::FileNotFound("x.md".into()).locate_sequence(Path::new("seq.md"), "sequence", None);
    assert!(other.sequence_site().is_none());
    assert!(matches!(other, CompositionError::FileNotFound(_)));
}

/// `referenced_as` names the construct a read or parse failure is about only
/// when the reading layer did not know it.
#[test]
fn referenced_as_names_an_unknown_construct_only() {
    use crate::composition::sequence::model::ExecutableField;
    let read = || CompositionError::SequenceSourceRead {
        field: None,
        path: PathBuf::from("t.yaml"),
        site: Box::new(SequenceSite::unlocated()),
        source: std::io::Error::new(std::io::ErrorKind::NotFound, "gone"),
    };
    let named = read().referenced_as(ExecutableField::Task);
    assert!(named.to_string().starts_with("could not read task file `t.yaml`"), "{named}");
    let kept = read().referenced_as(ExecutableField::Task).referenced_as(ExecutableField::Group);
    assert!(kept.to_string().starts_with("could not read task file"), "{kept}");

    // Control: unnamed, the noun is the plain "file".
    assert!(read().to_string().starts_with("could not read file `t.yaml`"), "{}", read());
}

#[test]
fn write_back_collision_block_uses_the_sequence_hint() {
    let error = CompositionError::SequenceWriteBackCollision {
        group: "drafts".into(),
        target: "draft.md".into(),
        first: "draft".into(),
        second: "revise".into(),
        site: Box::new(crate::composition::SequenceSite::at(std::path::Path::new("seq.md"), "sequence[0].group")),
    };
    let hint = error.sequence_hint().unwrap();
    assert!(hint.contains("distinct inline-compose targets"), "{hint}");
    assert!(hint.contains("put the writers in one nested `sequence:`"), "{hint}");
    let terminal = Terminal::builder()
        .width(80)
        .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
        .build();
    let block = error.report_block_error(&terminal);
    let text = block.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ");
    assert!(text.contains(&hint), "{block}");
}

/// A blacklisted `$( … )` source's hint never offers approval, which cannot
/// admit it; a source that only lacked an approval handler still can be approved.
#[test]
fn a_refused_shell_sources_hint_follows_its_reason() {
    use crate::harness::HarnessError;
    let refused = |failure: ShellApprovalFailure| CompositionError::SequenceShellFailed {
        command: "dd if=a of=b".to_string(),
        source: SequenceShellCause::Refused {
            refusal: Box::new(CompositionError::ShellApprovalUnavailable {
                command: "dd if=a of=b".to_string(),
                source_file: PathBuf::from("seq.md"),
                line: 0,
                property: Some("sequence".to_string()),
                failure,
                authored: None,
            }),
            harness: HarnessError::ShellCommandBlacklisted {
                command: "dd if=a of=b".to_string(),
                reason: "dangerous".to_string(),
            },
        },
        site: Box::new(crate::composition::SequenceSite::at(std::path::Path::new("seq.md"), "sequence")),
    };
    let blacklisted = refused(ShellApprovalFailure::Blacklisted("dangerous".to_string())).sequence_hint().unwrap();
    assert!(!blacklisted.contains("Approve"), "{blacklisted}");
    assert!(blacklisted.contains("blacklisted"), "{blacklisted}");
    let no_handler = refused(ShellApprovalFailure::NoHandler).sequence_hint().unwrap();
    assert!(no_handler.contains("Approve"), "{no_handler}");
}

/// The refusals a launch makes before it spawns the provider each render a
/// block of their own: a heading naming the refusal, who supplied the
/// setting it names, and the remedy the dry run's row gives too; never the
/// generic "composition failed" block.
mod launch_refusals {
    use super::*;
    use crate::composition::ownership::{MismatchKind, TailMismatch};

    fn plain(err: &CompositionError) -> String {
        let term = Terminal::builder()
            .width(80)
            .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
            .is_nerd_font(Some(false))
            .build();
        err.report_block_error(&term)
    }

    fn at_key(key: &str, line: usize) -> Option<Box<SettingOrigin>> {
        Some(Box::new(SettingOrigin::Document {
            file: PathBuf::from("prompts/review.md"),
            key: key.to_string(),
            line,
            column: 1,
        }))
    }

    /// The block, after checking what every launch block must hold.
    fn checked(err: &CompositionError, code: &str) -> String {
        let block = plain(err);
        assert!(!block.contains("composition failed"), "{block}");
        assert_eq!(err.code(), code);
        let hint = err.launch_remedy().expect("a launch refusal has a remedy");
        let flat = block.split_whitespace().filter(|word| *word != "┃").collect::<Vec<_>>().join(" ");
        assert!(flat.contains(&hint), "the block's hint is the shared remedy `{hint}`:\n{block}");
        block
    }

    #[test]
    fn an_interactive_inline_refusal_names_the_document_key() {
        let err = CompositionError::InlineInteractiveUnsupported {
            provider: "Goose".to_string(),
            source_kind: SessionInteractivitySource::Frontmatter,
            origin: at_key("interactive", 3),
        };
        let block = checked(&err, "composition.inline_interactive_unsupported");
        assert!(block.contains("prompts/review.md:3:1"), "{block}");
        insta::assert_snapshot!(block);
    }

    #[test]
    fn an_interactive_inline_refusal_from_the_flag_is_the_callers() {
        let err = CompositionError::InlineInteractiveUnsupported {
            provider: "Goose".to_string(),
            source_kind: SessionInteractivitySource::InteractiveFlag,
            origin: Some(Box::new(SettingOrigin::supplied("the command line (`-i`/`--interactive`)"))),
        };
        let block = checked(&err, "composition.inline_interactive_unsupported");
        assert!(block.contains("run it without `--interactive`"), "{block}");
        insta::assert_snapshot!(block);
    }

    #[test]
    fn an_interactive_timeout_names_both_settings() {
        let err = CompositionError::InteractiveTimeoutConflict {
            source_kind: SessionInteractivitySource::Frontmatter,
            flag: "--timeout",
            interactive_origin: at_key("interactive", 2),
            timeout_origin: at_key("timeout", 3),
        };
        let block = checked(&err, "composition.interactive_timeout_conflict");
        assert!(block.contains("from `timeout` at prompts/review.md:3:1"), "{block}");
        insta::assert_snapshot!(block);
    }

    #[test]
    fn an_interactive_timeout_from_the_environment_names_the_variable() {
        let err = CompositionError::InteractiveTimeoutConflict {
            source_kind: SessionInteractivitySource::Frontmatter,
            flag: "--step-timeout",
            interactive_origin: at_key("interactive", 2),
            timeout_origin: Some(Box::new(SettingOrigin::supplied("the environment variable `CLAUDINE_STEP_TIMEOUT`"))),
        };
        let block = checked(&err, "composition.interactive_timeout_conflict");
        insta::assert_snapshot!(block);
    }

    #[test]
    fn a_provider_tail_mismatch_names_the_forwarded_argument() {
        let err = CompositionError::ProviderTailMismatch(TailMismatch {
            provider: Provider::Claude,
            command_path: Vec::new(),
            switch: "-c".to_string(),
            kind: MismatchKind::ExtraValue,
            value: Some("x=y".to_string()),
            declared_setter: None,
        });
        let block = checked(&err, "composition.provider_tail_mismatch");
        assert!(block.contains("provider argument does not fit Claude"), "{block}");
        insta::assert_snapshot!(block);
    }

    #[test]
    fn a_required_model_names_the_document_agent() {
        let err = CompositionError::model_required(
            Provider::OpenCode,
            Some(SettingOrigin::Document {
                file: PathBuf::from("prompts/review.md"),
                key: "agent".to_string(),
                line: 2,
                column: 1,
            }),
        );
        let block = checked(&err, "composition.model_required");
        assert!(block.contains("No model specified!"), "the model methods are kept:\n{block}");
        insta::assert_snapshot!(block);
    }

    #[test]
    fn a_document_key_is_located_where_the_file_writes_it() {
        let dir = std::env::temp_dir().join(format!("claudine-setting-origin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("review.md");
        std::fs::write(&file, "---\nagent: goose\n  # a comment\ninteractive: true\n---\nbody\n").unwrap();
        let origin = SettingOrigin::document_key(&file, "interactive");
        let missing = SettingOrigin::document_key(&file, "timeout");
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(
            origin,
            Some(SettingOrigin::Document { file, key: "interactive".to_string(), line: 4, column: 1 })
        );
        // A key the document does not write is nobody's to name.
        assert_eq!(missing, None);
    }
}

/// The unknown-member identity is one lookup over the cause chain, so every
/// wrapper that only adds where the read failed reports
/// `composition.unknown_current_member` and the authored path: loop
/// controls (after a pass and as a templated cap), a terminal event's
/// action, a task value, a `with:` value, a `prep` target's pre-flight
/// discovery, a directive condition, and a collection callback. A bare
/// lifecycle evaluation error, which no Claudine diagnostic wraps yet,
/// projects the same snapshot at the lifecycle envelope. The same wrappers
/// around any other cause keep their old code.
#[test]
fn every_wrapper_of_an_unknown_current_member_keeps_its_code_and_path() {
    use crate::composition::lifecycle_context::LifecycleCause;
    use darkmatter::lifecycle::LifecycleExprError;
    use darkmatter::markdown::compose::expression::ExpressionError;

    const PATH: &str = "current.claudine_pidd";
    let unknown = || ExpressionError::ReservedRootPathUnknown { root: "current", path: PATH.to_string() };
    let other = || ExpressionError::Parse("boom".into());
    let loop_until = |cause: ExpressionError| CompositionError::LoopEvaluationFailed {
        source_path: PathBuf::from("flow.md"),
        property: "loop.until".to_string(),
        iteration: 1,
        source: Box::new(CompositionError::LoopExpressionInvalid {
            kind: "until".to_string(),
            condition: "x".to_string(),
            source: LoopExpressionCause::Evaluate(Box::new(cause)),
        }),
    };
    let loop_action = |cause: ExpressionError| CompositionError::LoopEvaluationFailed {
        source_path: PathBuf::from("flow.md"),
        property: "loop.action".to_string(),
        iteration: 1,
        source: Box::new(CompositionError::LoopActionExpressionInvalid {
            iteration: 1,
            action_index: 1,
            total_actions: 1,
            expression: "x".to_string(),
            source: LoopExpressionCause::Evaluate(Box::new(cause)),
        }),
    };
    let loop_max = |cause: ExpressionError| CompositionError::LoopMaxTemplateInvalid {
        source_path: PathBuf::from("flow.md"),
        property: "loop.max".to_string(),
        template: "{{ x }}".to_string(),
        source: LoopExpressionCause::Evaluate(Box::new(cause)),
    };
    let lifecycle_cause = |cause: ExpressionError| LifecycleCause::new(LifecycleExprError::Evaluate(Box::new(cause)));
    let task_value = |cause: ExpressionError| CompositionError::SequenceTaskValueResolution {
        task: "step 1 (`legs`)".to_string(),
        field: "variables.tag".to_string(),
        message: cause.to_string(),
        cause: lifecycle_cause(cause),
        site: Box::new(crate::composition::SequenceSite::unlocated()),
    };
    let with_value = |cause: ExpressionError| CompositionError::LifecycleWithEvaluationFailed {
        source_path: PathBuf::from("caller.md"),
        property: "start[0].prep".to_string(),
        path: "with.tag".to_string(),
        target: "helper.md".to_string(),
        message: cause.to_string(),
        cause: Some(lifecycle_cause(cause)),
    };
    let interpolation = |cause: ExpressionError| MarkdownError::Interpolation {
        key: None,
        expression: "x".to_string(),
        source: Box::new(darkmatter::markdown::SourceRef::Effective { rendered: "x".to_string(), origin_key: None }),
        cause: Box::new(cause),
    };
    let discovery = |cause: ExpressionError| CompositionError::PreFlightDiscoveryFailed(interpolation(cause));
    let prep_target = |cause: ExpressionError| {
        let target = discovery(cause);
        CompositionError::LifecyclePrepFailed {
            event: Default::default(),
            source_path: PathBuf::from("caller.md"),
            property: "start[0].prep".to_string(),
            target: "@helper.md".to_string(),
            message: target.to_string(),
            exit_code: None,
            snapshot: Some(Box::new(DiagnosticSnapshot::from_diagnostic(&target))),
        }
    };

    type Wrap<'a> = Box<dyn Fn(ExpressionError) -> CompositionError + 'a>;
    let cases: Vec<(&str, Wrap<'_>, &str)> = vec![
        ("loop condition", Box::new(loop_until), "composition.failed"),
        ("loop action", Box::new(loop_action), "composition.failed"),
        ("templated loop cap", Box::new(loop_max), "composition.failed"),
        ("task value", Box::new(task_value), "composition.failed"),
        ("with value", Box::new(with_value), "composition.lifecycle_invalid"),
        ("pre-flight discovery", Box::new(discovery), "composition.expression_invalid"),
        ("prep target", Box::new(prep_target), "composition.expression_invalid"),
    ];
    for (site, build, control) in cases {
        let err = build(unknown());
        assert_eq!(err.code(), "composition.unknown_current_member", "{site}");
        assert_eq!(err.detail()["path"], PATH, "{site}");
        let snapshot = DiagnosticSnapshot::from_diagnostic(&err);
        assert_eq!((snapshot.code.as_str(), &snapshot.detail["path"]), ("composition.unknown_current_member", &json!(PATH)), "{site}");
        assert_eq!(build(other()).code(), control, "{site} control");
    }

    // The lifecycle envelope meets a bare evaluation error first.
    let bare = LifecycleExprError::Evaluate(Box::new(unknown()));
    let snapshot = DiagnosticSnapshot::select(&bare).expect("the unknown member is registered");
    assert_eq!((snapshot.code.as_str(), &snapshot.detail["path"]), ("composition.unknown_current_member", &json!(PATH)));
    assert!(DiagnosticSnapshot::select(&LifecycleExprError::Evaluate(Box::new(other()))).is_none());
}

/// A `current` read naming no member keeps its own code wherever Claudine
/// meets it, with the authored path in `err.detail.path`: a body or
/// frontmatter interpolation, a task guard, and a lifecycle expression. Any
/// other evaluation failure at those sites keeps its old code.
#[test]
fn an_unknown_current_member_has_its_own_code_at_every_site() {
    use crate::composition::lifecycle_context::LifecycleCause;
    use darkmatter::lifecycle::LifecycleExprError;
    use darkmatter::markdown::SourceRef;
    use darkmatter::markdown::compose::expression::ExpressionError;

    let unknown =
        || ExpressionError::ReservedRootPathUnknown { root: "current", path: "current.claudine_pidd".to_string() };
    let other = || ExpressionError::Parse("boom".into());
    let compose = |cause: ExpressionError| {
        CompositionError::ComposeFailed(MarkdownError::Interpolation {
            key: None,
            expression: "current.claudine_pidd".to_string(),
            source: Box::new(SourceRef::Effective { rendered: "x".to_string(), origin_key: None }),
            cause: Box::new(cause),
        })
    };
    let lifecycle_cause = |cause: ExpressionError| LifecycleCause::new(LifecycleExprError::Evaluate(Box::new(cause)));
    let guard = |cause: ExpressionError| CompositionError::TaskWhenEvaluationFailed {
        source_path: PathBuf::from("seq.md"),
        property: "sequence[0].when".to_string(),
        cause: TaskGuardFailure::Evaluate(lifecycle_cause(cause)),
    };
    let event = |cause: ExpressionError| CompositionError::LifecycleEvaluationError {
        source_path: PathBuf::from("doc.md"),
        event: "success".to_string(),
        surface: "when".to_string(),
        message: cause.to_string(),
        property: Some("success[0].when".to_string()),
        reason: LifecycleEvaluationReason::Expression,
        cause: Some(lifecycle_cause(cause)),
    };

    for (site, err, control) in [
        ("interpolation", compose(unknown()), "composition.expression_invalid"),
        ("task guard", guard(unknown()), "composition.failed"),
        ("lifecycle", event(unknown()), "composition.lifecycle_invalid"),
    ] {
        assert_eq!(err.code(), "composition.unknown_current_member", "{site}");
        assert_eq!(err.detail()["path"], "current.claudine_pidd", "{site}");
        assert!(crate::diagnostics::code_spec(err.code()).is_some(), "{site}");
        let control_err = match site {
            "interpolation" => compose(other()),
            "task guard" => guard(other()),
            _ => event(other()),
        };
        assert_eq!(control_err.code(), control, "{site} control");
    }
}

mod refused_command_sites {
    use super::*;

    const DOCUMENT: &str = "---\nagent: goose\nfirst: 1\nvalue: \"$(echo hi)\"\nother: neighbor\n---\nBody.\n";

    fn declined(property: Option<&str>) -> CompositionError {
        CompositionError::ShellCommandDenied {
            command: "echo hi".to_string(),
            source_file: PathBuf::from("review.md"),
            line: 4,
            property: property.map(str::to_string),
            authored: None,
        }
    }

    /// The line of the site selection reports for `error`, when it holds one.
    fn selected_site(error: &CompositionError) -> Option<usize> {
        let occurrence = crate::diagnostics::user_events::selected(error).expect("a classified refusal");
        assert_eq!(occurrence.facts().classification.as_str(), "shell/not-approved/rejected");
        occurrence.evidence().captured.as_ref().map(|site| site.line())
    }

    #[test]
    fn a_declined_frontmatter_command_is_located_at_the_property_the_document_wrote() {
        let located = declined(Some("value")).locate_refused_command(&source_from(DOCUMENT), &Default::default());
        assert_eq!(selected_site(&located), Some(4));
        assert!(matches!(located.presented(), CompositionError::ShellCommandDenied { .. }));
    }

    #[test]
    fn a_declined_command_the_document_did_not_write_has_no_site() {
        let source = source_from(DOCUMENT);
        let supplied = ["value".to_string()].into();
        assert_eq!(selected_site(&declined(Some("value")).locate_refused_command(&source, &supplied)), None, "a supplied key");
        assert_eq!(selected_site(&declined(None).locate_refused_command(&source, &Default::default())), None, "no property identity");
        assert_eq!(selected_site(&declined(Some("absent")).locate_refused_command(&source, &Default::default())), None, "a key the text lacks");
        let elsewhere = ResolvedCompositionSource { resolved_path: PathBuf::from("other.md"), ..source_from(DOCUMENT) };
        assert_eq!(selected_site(&declined(Some("value")).locate_refused_command(&elsewhere, &Default::default())), None, "another file");
    }
}

mod task_timeout_sites {
    use super::*;

    fn refused(raw: &str, file: &str) -> CompositionError {
        CompositionError::SequenceTaskTimeoutInvalid {
            context: Box::new(TaskTimeoutContext { task: "one".to_string(), raw: raw.to_string() }),
            source: crate::harness::parse_timeout(raw, std::path::Path::new(file)).unwrap_err(),
            site: Box::new(SequenceSite::at(std::path::Path::new(file), "sequence[0]").in_task("one".to_string())),
        }
    }

    fn position(error: &CompositionError) -> Option<(usize, usize)> {
        let site = error.sequence_site().expect("a sequence site");
        assert_eq!(site.property.as_deref(), Some("sequence[0]"), "the task's own property is kept");
        assert_eq!(site.position.is_some(), site.captured.is_some());
        site.position
    }

    #[test]
    fn a_refused_task_duration_is_located_at_the_value_its_file_wrote() {
        let yaml = "sequence:\n  - name: one\n    shell: echo hi\n    timeout: \"nope\"\n";
        assert_eq!(position(&refused("nope", "seq.yaml").locate_task_timeout(yaml, "sequence[0].timeout")), Some((4, 14)));
        let markdown = "---\nsequence:\n  - name: one\n    shell: echo hi\n    timeout: nope\n---\nBody.\n";
        assert_eq!(position(&refused("nope", "seq.md").locate_task_timeout(markdown, "sequence[0].timeout")), Some((5, 14)));
    }

    #[test]
    fn a_task_duration_its_file_did_not_write_has_no_site() {
        let templated = "sequence:\n  - name: one\n    shell: echo hi\n    timeout: \"{{ budget }}\"\n";
        assert_eq!(position(&refused("nope", "seq.yaml").locate_task_timeout(templated, "sequence[0].timeout")), None, "an expression");
        let absent = "sequence:\n  - name: one\n    shell: echo hi\n";
        assert_eq!(position(&refused("nope", "seq.yaml").locate_task_timeout(absent, "sequence[0].timeout")), None, "no such key");
    }
}
