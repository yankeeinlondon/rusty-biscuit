//! Tests for composition schema validation.

use super::*;
use crate::composition::resolve::resolve_composition_source;
#[cfg(feature = "prompt-tests")]
use crate::composition::resolve::resolve_composition_source_in_context;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
#[cfg(feature = "prompt-tests")]
use std::path::Path;
use tempfile::TempDir;

fn make_source(dir: &TempDir, document: &str) -> ResolvedCompositionSource {
    let file = dir.path().join("test.md");
    fs::write(&file, document).unwrap();
    // Anchored on the fixture directory rather than the ambient CWD: these
    // documents are absolute paths inside their own `TempDir`, so the monorepo
    // topology the ambient entry point walks decides nothing here. The tests
    // below that *do* assert independence from the process CWD use
    // `make_source_in` and keep the ambient entry point.
    crate::composition::resolve_fixture_source(file.to_str().unwrap()).unwrap()
}

// These helpers and the two `shipped_implement_plan_*` tests read the live
// `prompts/` tree, so they compile only with the opt-in `prompt-tests` feature
// (`just test-prompts all`). CI never runs them.
#[cfg(feature = "prompt-tests")]
fn shipped_implement_plan() -> PathBuf {
    biscuit_test_harness::manifest_dir!()
        .ancestors()
        .nth(2)
        .expect("repository root is two levels above claudine/lib")
        .join("prompts/_implement/implement-plan.md")
}

#[cfg(feature = "prompt-tests")]
fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).unwrap();
        }
    }
}

/// Prepares the shipped `implement-plan` prompt from a byte-for-byte copy of
/// the shipped `prompts/` tree inside a fresh git repository.
///
/// The prompt resolves its `::file ../_*.md` transclusions relative to its own
/// directory and reads `ctx.*` from its repository, so it needs a repository
/// around `prompts/`, not this checkout: capturing the monorepo's dirty-file
/// list and topology cost seconds and decided nothing the test asserts.
#[cfg(feature = "prompt-tests")]
fn prepare_shipped_implement_plan(
    commit_message: Option<&str>,
) -> PreparedComposition {
    let shipped = shipped_implement_plan();
    let shipped_prompts = shipped.ancestors().nth(2).expect("prompts/ is two levels above the prompt");
    let repo = TempDir::new().unwrap();
    copy_tree(shipped_prompts, &repo.path().join("prompts"));
    let status = std::process::Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(repo.path())
        .status()
        .expect("git must be available for repository-context tests");
    assert!(status.success(), "git init failed for {}", repo.path().display());

    let plan = repo.path().join("plan.md");
    fs::write(&plan, "---\ntotal-phases: 1\nstart-phase: 1\n---\n\n# Plan\n").unwrap();
    let prompt = repo.path().join("prompts/_implement/implement-plan.md");
    use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
    let request = crate::test_support::snapshot_at(prompt.parent().unwrap());
    let (context, tree) = darkmatter::markdown::compose::capture_resolution_context(&request).unwrap();
    let config = ConfigSnapshot::load_captured(&context, tree.as_ref(), ConfigLoadMode::Passive).unwrap();
    let source = resolve_composition_source_in_context(prompt.to_str().unwrap(), &context).unwrap();
    let mut overrides = serde_json::json!({
        "plan": plan,
    });
    if let Some(message) = commit_message {
        overrides
            .as_object_mut()
            .unwrap()
            .insert("commit-message".to_string(), message.into());
    }

    // The caller names the source's repository, as a canonical route derives
    // it from the source context.
    prepare_direct_with_schema(
        &source,
        PrepareOptions {
            config_snapshot: Some(std::sync::Arc::new(config)),
            set_overrides: Some(overrides),
            source_repo_root: context.repository_root().map(Path::to_path_buf),
            ..PrepareOptions::new(context)
        },
    )
    .expect("the shipped implement-plan prompt should prepare")
}

#[cfg(feature = "prompt-tests")]
fn success_shell_commands(prepared: &PreparedComposition) -> Vec<String> {
    crate::composition::lifecycle::collect_lifecycle_shell_commands_for(
        &prepared.lifecycle,
        &[crate::composition::LifecycleSignal::Success],
    )
    .into_iter()
    .map(|(command, _)| command)
    .collect()
}

#[test]
fn interactive_options_allowed_only_when_all_flags_true() {
    let permissive = InteractiveSchemaOptions {
        prompt_for_missing: true,
        stdin_is_tty: true,
        stderr_is_tty: true,
        silent: false,
    };
    assert!(permissive.allowed());

    assert!(
        !InteractiveSchemaOptions {
            silent: true,
            ..permissive
        }
        .allowed()
    );
    assert!(
        !InteractiveSchemaOptions {
            stdin_is_tty: false,
            ..permissive
        }
        .allowed()
    );
    assert!(
        !InteractiveSchemaOptions {
            stderr_is_tty: false,
            ..permissive
        }
        .allowed()
    );
    assert!(
        !InteractiveSchemaOptions {
            prompt_for_missing: false,
            ..permissive
        }
        .allowed()
    );
}

#[test]
fn interactive_options_default_is_denied() {
    let opts = InteractiveSchemaOptions::default();
    assert!(!opts.allowed());
}

#[test]
fn no_schema_passes_through_unchanged() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\ntitle: Hello\n---\nbody\n");

    let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    assert!(prepared.prompt.contains("body"));
}

#[cfg(feature = "prompt-tests")]
#[test]
fn shipped_implement_plan_prepares_with_unset_optional_commit_message() {
    let prepared = prepare_shipped_implement_plan(None);
    let frontmatter = prepared.effective_frontmatter.as_object().unwrap();
    // The shipped prompt declares `commit-message: ""`; absent/null bindings
    // are covered by the CLI's `implement_plan_commit_message` fixture tests.
    assert_eq!(
        frontmatter.get("commit-message"),
        Some(&serde_json::Value::String(String::new())),
        "an unsupplied message must keep the shipped prompt's empty-string default",
    );

    let commands = success_shell_commands(&prepared);
    assert_eq!(
        commands,
        [
            format!(
                "git add {}",
                biscuit_file::to_forward_slash_string(prepared.source_repo_root.as_ref().unwrap())
            ),
            "just commit".to_string(),
            "git add ..".to_string(),
            "git commit -m \"\"".to_string(),
        ],
        "preflight is condition-blind, so both branches must resolve without an evaluation error",
    );
}

#[cfg(feature = "prompt-tests")]
#[test]
fn shipped_implement_plan_preserves_supplied_commit_message_in_preflight_command() {
    let prepared = prepare_shipped_implement_plan(Some("chore: x"));
    assert_eq!(
        prepared
            .effective_frontmatter
            .get("commit-message")
            .and_then(serde_json::Value::as_str),
        Some("chore: x"),
    );

    let commands = success_shell_commands(&prepared);
    assert!(
        commands
            .iter()
            .any(|command| command == "git commit -m \"chore: x\""),
        "the exact resolved lifecycle command must retain the supplied message; got {commands:?}",
    );
}

#[test]
fn valid_required_property_passes() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required)'\ntitle: Plan a feature\n---\nbody\n",
    );

    let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    let fm = prepared.effective_frontmatter.as_object().unwrap();
    assert_eq!(
        fm.get("title").and_then(|v| v.as_str()),
        Some("Plan a feature")
    );
}

#[test]
fn prepares_prompt_with_bare_multiword_schema_values() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        concat!(
            "---\n$schema:\n",
            "  license: string(suggest(GPL v3, Apache 2.0))\n",
            "  status: enum(draft, in review; required)\n",
            "license: GPL v3\nstatus: in review\n---\n",
            "Review {{ status }} under {{ license }}.\n",
        ),
    );
    let prepared =
        prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context()))
            .expect("prepare a prompt with bare multiword schema values");
    assert!(prepared.prompt.contains("Review in review under GPL v3."), "{}", prepared.prompt);
}

#[test]
fn missing_required_returns_missing_properties_error() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required; eager)'\n---\nbody\n",
    );

    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties {
            missing,
            pointer_paths,
            ..
        } => {
            assert_eq!(missing.len(), 1);
            assert_eq!(missing[0].name, "title");
            assert_eq!(missing[0].type_label.as_deref(), Some("string"));
            assert!(!pointer_paths.is_empty());
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn invalid_required_returns_schema_validation_error() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  count: 'number(required)'\ncount: not-a-number\n---\nbody\n",
    );

    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    assert!(
        matches!(err, CompositionError::SchemaValidation { .. }),
        "got: {err:?}"
    );
}

#[test]
fn invalid_optional_is_dropped_and_retried() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required)'\n  count: 'number'\ntitle: Plan\ncount: not-a-number\n---\nbody\n",
    );

    let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    let fm = prepared.effective_frontmatter.as_object().unwrap();
    assert_eq!(fm.get("title").and_then(|v| v.as_str()), Some("Plan"));
    assert_eq!(
        fm.get("count"),
        None,
        "invalid optional `count` should be dropped and stay absent: composition never writes a declared but unset key",
    );
    assert_eq!(prepared.dropped_optionals.len(), 1);
    assert_eq!(prepared.dropped_optionals[0].code, simplified_schema::ValidationProblemCode::TypeMismatch);
    let record = crate::composition::report_diagnostics::dropped_optional_diagnostic(&source.resolved_path, &prepared.dropped_optionals[0], None);
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "parameters/invalid-type");
    assert_eq!(event.facts().detail()["consequence"], "dropped");
}

#[test]
fn invalid_optional_setter_is_dropped_and_retried() {
    // `count` is optional in the schema. When the user supplies a bad
    // value via `key=value` / `--set`, the override map must be
    // scrubbed alongside the source frontmatter so the retry succeeds.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required)'\n  count: 'number'\n---\nbody\n",
    );

    let options = PrepareOptions {
        set_overrides: Some(serde_json::json!({
            "title": "Plan",
            "count": "not-a-number",
        })),
        ..PrepareOptions::new(crate::test_support::context())
    };
    let prepared = prepare_direct_with_schema(&source, options).unwrap();
    let fm = prepared.effective_frontmatter.as_object().unwrap();
    assert_eq!(fm.get("title").and_then(|v| v.as_str()), Some("Plan"));
    assert_eq!(
        fm.get("count"),
        None,
        "invalid optional override `count` should be dropped and stay absent: composition never writes a declared but unset key",
    );
    assert_eq!(prepared.dropped_optionals.len(), 1);
    assert_eq!(prepared.dropped_optionals[0].code, simplified_schema::ValidationProblemCode::TypeMismatch);
    let record = crate::composition::report_diagnostics::dropped_optional_diagnostic(&source.resolved_path, &prepared.dropped_optionals[0], None);
    let event = record.user_event().unwrap();
    assert_eq!(event.facts().classification.as_str(), "parameters/invalid-type");
    assert_eq!(event.facts().detail()["consequence"], "dropped");
}

/// Phase 7 (acceptance criteria 10 + the reproduction fixture): a prompt
/// with a user `$schema` *and* a lifecycle `failure.message: "{{err.message}}"`
/// validates its ordinary schema inputs exactly as today (DM1b: deferred
/// lifecycle keys are excluded from user schema value validation) and still
/// reaches lifecycle parsing with the late-binding span deferred raw.
#[test]
fn schema_validates_while_lifecycle_err_span_is_deferred() {
    let dir = TempDir::new().unwrap();
    // Mirrors `prompts/implement-plan.md`: required numeric schema inputs
    // alongside a `failure` block whose message references the late-binding
    // `err` global. The `{{err.message}}` span must not be validated against the
    // user schema, must not fail composition, and must survive raw.
    let source = make_source(
        &dir,
        "---\n$schema:\n  phase: 'number(required)'\n  total_phases: 'number(required)'\nphase: 1\ntotal_phases: 3\nfailure:\n  message: \"❌️ phase {{phase}} failed: {{err.message}}\"\n---\nbody\n",
    );

    let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    let fm = prepared.effective_frontmatter.as_object().unwrap();

    // Ordinary schema inputs validated and present.
    assert_eq!(fm.get("phase").and_then(|v| v.as_i64()), Some(1));
    assert_eq!(fm.get("total_phases").and_then(|v| v.as_i64()), Some(3));

    // The lifecycle key is deferred (DM1) and its span survives raw.
    let failure = prepared
        .lifecycle
        .stack(crate::composition::LifecycleSignal::Failure);
    let [crate::composition::lifecycle_actions::LifecycleNode::Action(action)] = failure else {
        panic!("expected one failure action, got {failure:?}");
    };
    let crate::composition::lifecycle_actions::LifecycleActionKind::Communication(message) =
        &action.kind
    else {
        panic!("expected a message action, got {action:?}");
    };
    assert_eq!(
        message.text,
        darkmatter::markdown::compose::expression::Expr::StringLiteral(
            "❌️ phase {{phase}} failed: {{err.message}}".to_string()
        ),
        "lifecycle parsing sees the raw late-binding span after schema validation"
    );
}

#[test]
fn invalid_optional_drop_leaves_missing_required_surfaced() {
    // The optional `count` is invalid AND a different required value
    // is missing. After the drop+retry, the missing-required error
    // should surface so the user (or interactive loop) can fix it.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required; eager)'\n  count: 'number'\ncount: not-a-number\n---\nbody\n",
    );

    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => {
            assert_eq!(missing.len(), 1);
            assert_eq!(missing[0].name, "title");
        }
        other => panic!("expected MissingProperties after drop+retry, got {other:?}"),
    }
}

#[test]
fn schema_parse_error_for_invalid_schema_shape() {
    let dir = TempDir::new().unwrap();
    // `$schema: 42` is a wrong-shape value (a `SchemaError::FrontmatterShape`),
    // which is a malformed-schema problem, not a reference-resolution one.
    let source = make_source(&dir, "---\n$schema: 42\n---\nbody\n");

    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    assert!(
        matches!(
            err,
            CompositionError::SchemaParse { property: None, .. }
        ),
        "got: {err:?}"
    );
}

#[test]
fn schema_parse_error_for_grammar_failure_names_property_and_keeps_path_load_distinct() {
    let dir = TempDir::new().unwrap();
    // A bad constraint separator (`,` instead of `;`) is a grammar error in
    // the schema body — the motivating bug. It must surface as `SchemaParse`
    // attributed to the offending property, NOT the path-focused `SchemaLoad`.
    let source = make_source(
        &dir,
        "---\n$schema:\n    spec: file(required, match(**/*spec*.md))\nspec: \"x\"\n---\nbody\n",
    );

    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    let CompositionError::SchemaParse {
        property, message, ..
    } = &err
    else {
        panic!("expected SchemaParse, got: {err:?}");
    };
    assert_eq!(property.as_deref(), Some("spec"));
    assert!(
        message.contains("between constraints"),
        "message must carry the typed grammar detail, got: {message}"
    );
}

#[test]
fn missing_required_surfaces_description_metadata() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required; eager) -> The page title'\n---\nbody\n",
    );

    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => {
            assert_eq!(missing[0].description.as_deref(), Some("The page title"));
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn missing_required_surfaces_frontmatter_description() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required; eager)'\ndescription: Plan a feature implementation\n---\nbody\n",
    );

    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties {
            frontmatter_description,
            ..
        } => {
            assert_eq!(
                frontmatter_description.as_deref(),
                Some("Plan a feature implementation")
            );
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn enum_missing_required_includes_members_in_type_label() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  tier: 'enum(small, medium, large; required; eager)'\n---\nbody\n",
    );

    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => {
            let label = missing[0]
                .type_label
                .as_deref()
                .expect("expected typed enum label");
            assert!(label.starts_with("enum("), "got: {label}");
            assert!(label.contains("small"), "got: {label}");
            assert!(label.contains("large"), "got: {label}");
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn set_overrides_can_supply_missing_required() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required)'\n---\nbody\n",
    );

    let options = PrepareOptions {
        set_overrides: Some(serde_json::json!({ "title": "Plan" })),
        ..PrepareOptions::new(crate::test_support::context())
    };
    let prepared = prepare_direct_with_schema(&source, options).unwrap();
    let fm = prepared.effective_frontmatter.as_object().unwrap();
    assert_eq!(fm.get("title").and_then(|v| v.as_str()), Some("Plan"));
}

#[test]
fn inline_compose_with_schema_validates_after_prompt_check() {
    // `inline-compose` already requires a frontmatter `prompt` property.
    // Schema validation runs after that check; absent `prompt` still
    // surfaces as `PromptPropertyMissing` rather than as a generic
    // schema problem.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  prompt: 'string(required)'\n---\nbody\n",
    );

    let err = prepare_inline_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    // The schema declares `prompt` as required, but `prepare_inline`
    // checks `PromptPropertyMissing` first against the raw source.
    // Darkmatter, however, runs schema validation during compose for
    // direct paths; for inline the temp markdown is built with
    // `fm.clone()` and re-validated. Either error is acceptable here;
    // we just want to make sure a typed error surfaces.
    assert!(
        matches!(
            err,
            CompositionError::PromptPropertyMissing
                | CompositionError::MissingProperties { .. }
        ),
        "got: {err:?}"
    );
}

#[test]
fn inline_compose_with_valid_prompt_and_schema_succeeds() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  prompt: 'string(required)'\nprompt: List three colors\n---\nbody\n",
    );

    let prepared = prepare_inline_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    assert!(prepared.prompt.contains("List three colors"));
}

// -- optional null acceptance (Phase 3) -------------------------------

#[test]
fn optional_string_resolved_to_null_passes_direct() {
    // Regression for the optional-schema-properties incident: an optional
    // `string` whose frontmatter ternary resolves to `null` must validate
    // successfully, and the resolved `null` must be retained in the
    // effective frontmatter rather than silently dropped.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        concat!(
            "---\n",
            "$schema:\n",
            "  design: 'string'\n",
            "design: \"{{ file_exists('design.md') ? 'design.md' : null }}\"\n",
            "---\nbody\n",
        ),
    );

    let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    let fm = prepared.effective_frontmatter.as_object().unwrap();
    assert!(
        fm.contains_key("design"),
        "optional property resolved to null must be retained"
    );
    assert_eq!(fm.get("design"), Some(&serde_json::Value::Null));
}

#[test]
fn optional_string_resolved_to_null_passes_inline() {
    // Same null-retention contract on the inline-compose path, which also
    // requires a `prompt` property.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        concat!(
            "---\n",
            "$schema:\n",
            "  prompt: 'string(required)'\n",
            "  design: 'string'\n",
            "prompt: List three colors\n",
            "design: \"{{ file_exists('design.md') ? 'design.md' : null }}\"\n",
            "---\nbody\n",
        ),
    );

    let prepared = prepare_inline_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    let fm = prepared.effective_frontmatter.as_object().unwrap();
    assert!(
        fm.contains_key("design"),
        "optional property resolved to null must be retained in inline compose"
    );
    assert_eq!(fm.get("design"), Some(&serde_json::Value::Null));
}

#[test]
fn required_eager_string_resolved_to_null_is_a_missing_property_for_direct_compose() {
    // AC9a / AC13: a `required; eager` property authored as a conditional
    // expression that resolves to `null` is a launch placeholder the caller
    // fills at launch, so direct compose reports it as `MissingProperties`
    // (the interactive-collection shape, with a text widget) rather than as a
    // wrong-type value. Without `eager` it is deferred to completion
    // (`prompt_launch` tests).
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        concat!(
            "---\n",
            "$schema:\n",
            "  design: 'string(required; eager)'\n",
            "design: \"{{ file_exists('design.md') ? 'design.md' : null }}\"\n",
            "---\nbody\n",
        ),
    );

    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    let CompositionError::MissingProperties { missing, .. } = err else {
        panic!("required property resolved to null must surface as MissingProperties, got: {err:?}");
    };
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].name, "design");
    assert!(
        matches!(missing[0].interactive_shape, Some(InteractiveShape::Text { .. })),
        "a null-resolved string is collectable: {:?}",
        missing[0].interactive_shape
    );
}

#[test]
fn required_expression_resolved_to_null_is_a_deferred_placeholder_at_inline_launch() {
    // The same placeholder under `inline-compose` for a non-eager `design`:
    // the document's own `null` stands for a value a later actor supplies, so
    // launch defers it; the completion verdict still requires a string.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        concat!(
            "---\n",
            "$schema:\n",
            "  prompt: 'string(required;eager)'\n",
            "  design: 'string(required)'\n",
            "prompt: write the design\n",
            "design: \"{{ file_exists('design.md') ? 'design.md' : null }}\"\n",
            "---\nbody\n",
        ),
    );

    let prepared = prepare_inline_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    let report = prepared.launch_schema.as_ref().and_then(|launch| launch.report.as_ref()).expect("launch report");
    let design = report.required.iter().find(|property| property.name == "design").expect("design is listed");
    assert_eq!(design.state, PropertyState::Deferred);
    assert_eq!(prepared.effective_frontmatter["design"], serde_json::Value::Null, "the working value is kept");
}

/// The voip.md shape as authored on 2026-09-05: `prompt` eager, the three
/// run outputs required but not eager.
const VOIP_SHAPED_SCHEMA: &str = concat!(
    "$schema:\n",
    "  prompt: 'string(required;eager)'\n",
    "  last_updated: 'string(required)'\n",
    "  researched_by: 'string(required)'\n",
    "  products: 'object(required)'\n",
);

#[test]
fn inline_launch_succeeds_with_required_non_eager_properties_absent() {
    // AC3: `prepare_inline` on the voip-shaped document succeeds with
    // `products` and `researched_by` absent; the retained launch report marks
    // them deferred, and the delivered prompt carries the path header.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        &format!("---\n{VOIP_SHAPED_SCHEMA}prompt: Research VoIP\n---\nbody\n"),
    );

    let prepared = prepare_inline_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    let report = prepared
        .launch_schema
        .as_ref()
        .and_then(|launch| launch.report.as_ref())
        .expect("launch report retained");
    let state = |name: &str| {
        report
            .required
            .iter()
            .find(|p| p.name == name)
            .unwrap_or_else(|| panic!("{name} is required"))
            .state
    };
    assert_eq!(state("prompt"), PropertyState::Valid);
    assert_eq!(state("last_updated"), PropertyState::Deferred);
    assert_eq!(state("researched_by"), PropertyState::Deferred);
    assert_eq!(state("products"), PropertyState::Deferred);
    assert!(prepared.prompt.contains(&format!(
        "**Document:** `{}`",
        source.resolved_path.display()
    )));
    assert!(prepared
        .prompt
        .contains("| `products` | `object(required)` | absent | required |"));
}

#[test]
fn direct_compose_of_the_same_document_defers_every_required_gap() {
    // Both prompt modes share one launch contract: a lifecycle `set` or the
    // agent may still supply the gaps before the completion verdict.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        &format!("---\n{VOIP_SHAPED_SCHEMA}prompt: Research VoIP\n---\nbody\n"),
    );

    let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    let report = prepared.launch_schema.as_ref().and_then(|launch| launch.report.as_ref()).expect("launch report retained");
    for name in ["last_updated", "products", "researched_by"] {
        let state = report.required.iter().find(|p| p.name == name).unwrap_or_else(|| panic!("{name} is required")).state;
        assert_eq!(state, PropertyState::Deferred, "{name}");
    }
}

#[test]
fn inline_launch_fails_naming_a_missing_eager_prompt() {
    // AC3: with `prompt` absent the launch gate names `prompt`, through the
    // schema (collectable) rather than the intrinsic prompt check.
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, &format!("---\n{VOIP_SHAPED_SCHEMA}---\nbody\n"));

    let err = pre_validate_schema_for_mode(&source, None, None, &crate::test_support::context(), SchemaUse::Prompt, &crate::composition::TriggerFindings::default(), None)
    .unwrap_err();
    let CompositionError::MissingProperties { missing, .. } = err else {
        panic!("expected MissingProperties naming prompt, got: {err:?}");
    };
    let names: Vec<&str> = missing.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(
        names,
        ["prompt"],
        "only the required eager property is launch-required"
    );
}

#[test]
fn inline_launch_type_checks_a_present_required_non_eager_value() {
    // Present values remain type-checked at launch in both modes: a
    // required-but-not-eager `object` supplied as a string is a launch error,
    // not something deferred to completion.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        &format!("---\n{VOIP_SHAPED_SCHEMA}prompt: Research VoIP\nproducts: not-an-object\n---\nbody\n"),
    );

    let err = pre_validate_schema_for_mode(&source, None, None, &crate::test_support::context(), SchemaUse::Prompt, &crate::composition::TriggerFindings::default(), None)
    .unwrap_err();
    assert!(
        matches!(err, CompositionError::SchemaValidation { ref problems, .. } if problems.iter().any(|p| p == "/products")),
        "got: {err:?}"
    );
    let err = prepare_inline_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    assert!(matches!(err, CompositionError::SchemaValidation { .. }), "got: {err:?}");
}

#[test]
fn a_caller_supplied_prompt_satisfies_the_eager_launch_gate_transiently() {
    // AC3 / AC13: a `--set prompt=…` (or an interactively collected value)
    // satisfies the eager gate, becomes the delivered prompt, and is never
    // written to the file.
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, &format!("---\n{VOIP_SHAPED_SCHEMA}---\nauthored body\n"));
    let overrides = serde_json::json!({ "prompt": "Research VoIP handsets" });

    let pre = pre_validate_schema_for_mode(&source, Some(&overrides), None, &crate::test_support::context(), SchemaUse::Prompt, &crate::composition::TriggerFindings::default(), None)
    .unwrap();
    let prepared = prepare_inline_with_schema(
        &pre.source,
        PrepareOptions {
            set_overrides: pre.set_overrides,
            ..PrepareOptions::new(crate::test_support::context())
        },
    )
    .unwrap();
    assert!(prepared.prompt.contains("Research VoIP handsets"));
    assert_eq!(
        prepared.effective_frontmatter["prompt"],
        serde_json::json!("Research VoIP handsets")
    );
    let on_disk = std::fs::read_to_string(&source.resolved_path).unwrap();
    assert!(!on_disk.contains("Research VoIP handsets"), "transient prompt must not persist");
    assert_eq!(on_disk, format!("---\n{VOIP_SHAPED_SCHEMA}---\nauthored body\n"));
}

#[test]
fn status_report_for_a_prompt_defers_required_non_eager_gaps() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        &format!("---\n{VOIP_SHAPED_SCHEMA}prompt: Research VoIP\n---\nbody\n"),
    );
    let inline = build_schema_status_report_for_mode(&source, None, None, &crate::test_support::context(), SchemaUse::Prompt, &crate::composition::TriggerFindings::default(), None)
    .unwrap()
    .unwrap();
    let container = build_schema_status_report_for_mode(&source, None, None, &crate::test_support::context(), SchemaUse::Container, &crate::composition::TriggerFindings::default(), None)
    .unwrap()
    .unwrap();
    let state = |report: &SchemaStatusReport, name: &str| {
        report.required.iter().find(|p| p.name == name).unwrap().state
    };
    assert_eq!(state(&inline, "products"), PropertyState::Deferred);
    assert_eq!(state(&container, "products"), PropertyState::Missing);
    assert_eq!(state(&inline, "prompt"), PropertyState::Valid);
    assert_eq!(state(&container, "prompt"), PropertyState::Valid);
}

// -- interactive_shape -----------------------------------------------

#[test]
fn missing_string_property_maps_to_text_plain_shape() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required; eager)'\n---\nbody\n",
    );
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => {
            assert_eq!(
                missing[0].interactive_shape,
                Some(InteractiveShape::Text {
                    format: TextFormat::Plain,
                    min_len: None,
                    max_len: None,
                })
            );
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn missing_number_property_maps_to_number_shape() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  count: 'number(required; integer; eager)'\n---\nbody\n",
    );
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => {
            assert_eq!(
                missing[0].interactive_shape,
                Some(InteractiveShape::Number {
                    integer: true,
                    min: None,
                    max: None,
                })
            );
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn missing_boolean_property_maps_to_boolean_shape() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  ready: 'boolean(required; eager)'\n---\nbody\n",
    );
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => {
            assert_eq!(missing[0].interactive_shape, Some(InteractiveShape::Boolean));
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn missing_enum_property_maps_to_enum_one_shape() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  tier: 'enum(small, medium, large; required; eager)'\n---\nbody\n",
    );
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => match &missing[0]
            .interactive_shape
        {
            Some(InteractiveShape::EnumOne { members }) => {
                assert_eq!(members.len(), 3);
                assert!(members.iter().any(|m| m == "small"));
                assert!(members.iter().any(|m| m == "large"));
            }
            other => panic!("expected EnumOne shape, got {other:?}"),
        },
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn missing_enum_array_property_maps_to_enum_many_shape() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  tags: 'enum(a, b, c)[](required; eager)'\n---\nbody\n",
    );
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => {
            assert!(matches!(
                missing[0].interactive_shape,
                Some(InteractiveShape::EnumMany { .. })
            ));
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn missing_file_property_maps_to_file_shape() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  template: 'file(required; eager)'\n---\nbody\n",
    );
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => {
            assert_eq!(
                missing[0].interactive_shape,
                Some(InteractiveShape::File {
                    is_array: false,
                    alternatives: Vec::new(),
                })
            );
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn missing_file_array_property_maps_to_file_array_shape() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  attachments: 'file[](required; eager)'\n---\nbody\n",
    );
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => {
            assert_eq!(
                missing[0].interactive_shape,
                Some(InteractiveShape::File {
                    is_array: true,
                    alternatives: Vec::new(),
                })
            );
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

#[test]
fn missing_file_property_preserves_match_patterns() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  cover: \"file(match('*.png', '*.jpg'); required; eager)\"\n---\nbody\n",
    );
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => match &missing[0]
            .interactive_shape
        {
            Some(InteractiveShape::File { alternatives, is_array }) => {
                assert!(!is_array);
                assert_eq!(alternatives, &[vec![vec!["*.png", "*.jpg"]]]);
            }
            other => panic!("expected File shape, got {other:?}"),
        },
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

/// `doc` reuses `file(required; eager; match('*.md'))` from `types.yaml`
/// with a use-site `match('guide*')`, beside one file for each group.
fn reused_doc_source(dir: &TempDir) -> ResolvedCompositionSource {
    for file in ["guide-intro.md", "notes.md", "guide.txt"] {
        fs::write(dir.path().join(file), "x\n").unwrap();
    }
    fs::write(
        dir.path().join("types.yaml"),
        "kind: schema\ntypes:\n  doc: \"file(required; eager; match('*.md'))\"\n",
    )
    .unwrap();
    make_source(dir, "---\n$schema:\n  doc: \"doc(match('guide*'))@./types.yaml\"\n---\nbody\n")
}

fn reused_doc_alternatives() -> Vec<Vec<Vec<String>>> {
    vec![vec![vec!["*.md".to_string()], vec!["guide*".to_string()]]]
}

#[test]
fn a_reused_file_type_keeps_inherited_presence_and_every_match_group() {
    let dir = TempDir::new().unwrap();
    let source = reused_doc_source(&dir);

    // `required` comes only from the named type; the chooser gets both groups.
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    let CompositionError::MissingProperties { missing, .. } = err else {
        panic!("expected MissingProperties, got {err:?}");
    };
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert_eq!(missing[0].name, "doc");
    assert_eq!(
        missing[0].interactive_shape,
        Some(InteractiveShape::File { is_array: false, alternatives: reused_doc_alternatives() })
    );

    // A provided partial completes against the same groups.
    let overrides = serde_json::json!({ "doc": "intro" });
    let err = pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect_err("`intro` names no file");
    let CompositionError::UnresolvedFileReference { property, alternatives, .. } = err else {
        panic!("expected UnresolvedFileReference, got {err:?}");
    };
    assert_eq!(property, "doc");
    assert_eq!(alternatives, reused_doc_alternatives());
}

#[test]
fn match_groups_stay_passive_for_an_existing_file_in_a_single_schema() {
    let dir = TempDir::new().unwrap();
    let source = reused_doc_source(&dir);
    // Each value satisfies at most one group; outside a root union `match`
    // only shapes completion and rejects none of them.
    for value in ["guide-intro.md", "notes.md", "guide.txt"] {
        let overrides = serde_json::json!({ "doc": value });
        pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
            .unwrap_or_else(|err| panic!("`{value}` is accepted: {err}"));
    }
}

#[test]
fn an_empty_match_intersection_parses_and_reports_the_partial() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  doc: \"file(required; eager; match('*.md'); match('*.txt'))\"\n---\nbody\n",
    );
    let overrides = serde_json::json!({ "doc": "partial" });
    let err = pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect_err("`partial` names no file");
    let CompositionError::UnresolvedFileReference { alternatives, .. } = err else {
        panic!("expected UnresolvedFileReference, not a schema error: {err:?}");
    };
    assert_eq!(alternatives, vec![vec![vec!["*.md".to_string()], vec!["*.txt".to_string()]]]);
}

#[test]
fn missing_object_property_has_no_interactive_shape() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  config: 'object(required; eager)'\n---\nbody\n",
    );
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::MissingProperties { missing, .. } => {
            assert_eq!(missing[0].interactive_shape, None);
        }
        other => panic!("expected MissingProperties, got {other:?}"),
    }
}

/// A field missing inside a value is a problem of that value: it keeps its
/// instance path and is never offered as a top-level property to collect.
#[test]
fn missing_nested_field_reports_its_instance_path() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  config: '{ name: string(required; eager) }(required)'\nconfig: {}\n---\nbody\n",
    );
    let err = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap_err();
    match err {
        CompositionError::SchemaValidation { message, problems, .. } => {
            assert_eq!(problems, ["/config"]);
            assert!(message.starts_with("/config: "), "{message}");
            assert!(message.contains("name"), "{message}");
        }
        other => panic!("expected SchemaValidation, got {other:?}"),
    }
}

// -- build_schema_status_report ---------------------------------------

#[test]
fn status_report_is_none_when_no_schema() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\ntitle: hi\n---\nbody\n");
    let report = build_schema_status_report(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap();
    assert!(report.is_none());
}

#[test]
fn status_report_categorizes_required_and_optional() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required)'\n  description: 'string'\ntitle: Plan\n---\nbody\n",
    );
    let report = build_schema_status_report(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap().unwrap();
    assert_eq!(report.required.len(), 1);
    assert_eq!(report.required[0].name, "title");
    assert_eq!(report.required[0].state, PropertyState::Valid);
    assert_eq!(report.optional.len(), 1);
    assert_eq!(report.optional[0].name, "description");
    assert_eq!(report.optional[0].state, PropertyState::Missing);
}

#[test]
fn status_report_marks_missing_required_correctly() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required; eager)'\n---\nbody\n",
    );
    let report = build_schema_status_report(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap().unwrap();
    assert_eq!(report.required[0].state, PropertyState::Missing);
}

#[test]
fn status_report_marks_invalid_required_correctly() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  count: 'number(required)'\ncount: not-a-number\n---\nbody\n",
    );
    let report = build_schema_status_report(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap().unwrap();
    assert_eq!(report.required[0].state, PropertyState::Invalid);
}

#[test]
fn status_report_marks_a_value_missing_a_nested_field_invalid() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  config: '{ name: string(required; eager) }(required)'\nconfig: {}\n---\nbody\n",
    );
    let report = build_schema_status_report(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap().unwrap();
    assert_eq!(report.required[0].name, "config");
    assert_eq!(report.required[0].state, PropertyState::Invalid);
}

#[test]
fn status_report_judges_a_caller_file_from_the_launch_area() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  spec: 'file(required;eager)'\n---\nbody\n",
    );
    let launch = TempDir::new().unwrap();
    fs::create_dir_all(launch.path().join("fixes/x")).unwrap();
    fs::write(launch.path().join("fixes/x/spec.md"), "# Spec\n").unwrap();

    let state = |spec: &str| {
        let overrides = serde_json::json!({ "spec": spec });
        build_schema_status_report(&source, Some(&overrides), Some(launch.path()), &crate::test_support::context(), &crate::composition::TriggerFindings::default())
            .unwrap()
            .unwrap()
            .required[0]
            .state
    };
    assert_eq!(
        state("fixes/x/spec.md"),
        PropertyState::Valid,
        "the document directory lacks the file; the launch area has it",
    );
    assert_eq!(state("fixes/y/spec.md"), PropertyState::Invalid);
}

#[test]
fn status_report_overrides_supply_missing_required() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required)'\n---\nbody\n",
    );
    let overrides = serde_json::json!({ "title": "supplied" });
    let report = build_schema_status_report(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .unwrap()
        .unwrap();
    assert_eq!(report.required[0].state, PropertyState::Valid);
}

#[test]
fn status_report_flags_invalid_optional() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required)'\n  count: 'number'\ntitle: Plan\ncount: nope\n---\nbody\n",
    );
    let report = build_schema_status_report(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap().unwrap();
    assert!(report.has_invalid_optional);
}

#[test]
fn status_report_does_not_mark_templated_required_as_invalid() {
    // Regression test for review-4 medium finding. The status report
    // runs against the *raw* frontmatter (no composition), so a
    // schema-constrained value supplied as a template expression
    // (`{{ env.AGENT }}`) would otherwise be flagged Invalid. The
    // preflight + prepare pipeline that executes immediately after
    // composes the frontmatter and finds the value valid — the
    // status report must agree.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        concat!(
            "---\n",
            "$schema:\n",
            "  runtime_agent: 'enum(goose; required)'\n",
            "  topic: 'string(required; eager)'\n",
            "runtime_agent: '{{ env.AGENT }}'\n",
            "---\nbody\n",
        ),
    );
    let report = build_schema_status_report(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap().unwrap();
    let runtime = report
        .required
        .iter()
        .find(|s| s.name == "runtime_agent")
        .expect("runtime_agent listed");
    assert_ne!(
        runtime.state,
        PropertyState::Invalid,
        "templated required value must not appear Invalid in the status report: {runtime:?}",
    );
    // The companion missing required must still appear Missing so the
    // user sees what they need to supply.
    let topic = report
        .required
        .iter()
        .find(|s| s.name == "topic")
        .expect("topic listed");
    assert_eq!(topic.state, PropertyState::Missing);
}

#[test]
fn status_report_does_not_mark_templated_optional_as_invalid() {
    // Same composition-tolerance, applied to optional properties:
    // a templated optional value must not contribute to
    // `has_invalid_optional`, because the prepare pipeline will not
    // drop it.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        concat!(
            "---\n",
            "$schema:\n",
            "  title: 'string(required)'\n",
            "  variant: 'enum(small, medium, large)'\n",
            "title: Plan\n",
            "variant: '{{ env.SIZE }}'\n",
            "---\nbody\n",
        ),
    );
    let report = build_schema_status_report(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap().unwrap();
    assert!(
        !report.has_invalid_optional,
        "templated optional must not be flagged invalid: {:?}",
        report.optional,
    );
    let variant = report
        .optional
        .iter()
        .find(|s| s.name == "variant")
        .expect("variant listed");
    assert_ne!(variant.state, PropertyState::Invalid);
}

#[test]
fn text_format_label_returns_human_strings() {
    assert_eq!(TextFormat::Plain.label(), "string");
    assert_eq!(TextFormat::Date.label(), "date (YYYY-MM-DD)");
    assert!(TextFormat::File.label().contains("file"));
}

#[test]
fn top_level_pointer_segment_handles_escaped_keys() {
    assert_eq!(
        top_level_pointer_segment("/title"),
        Some("title".to_string())
    );
    assert_eq!(
        top_level_pointer_segment("/nested/inner"),
        Some("nested".to_string())
    );
    assert_eq!(
        top_level_pointer_segment("/has~1slash"),
        Some("has/slash".to_string())
    );
    assert_eq!(top_level_pointer_segment(""), None);
    assert_eq!(top_level_pointer_segment("/"), None);
}

// -- composition-tolerant pre-validation ------------------------------

#[test]
fn pre_validate_does_not_reject_template_bearing_value() {
    // Regression test for review-3 high finding. A schema-constrained
    // value supplied as a template expression must NOT fail
    // pre-validation, because Darkmatter's compose pipeline can
    // resolve `{{ env.AGENT }}` into a valid enum member before the
    // prepare-time validator runs.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  runtime_agent: 'enum(goose; required)'\nruntime_agent: '{{ env.AGENT }}'\n---\nbody\n",
    );

    let pre = pre_validate_schema(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect("template-bearing required value must pass pre-validation");
    // Source/overrides are returned unchanged.
    assert!(pre.set_overrides.is_none());
    let raw = pre
        .source
        .markdown
        .frontmatter()
        .as_map()
        .get("runtime_agent")
        .and_then(|v| v.as_str())
        .unwrap();
    assert!(raw.contains("{{"), "value must not be dropped or scrubbed");
}

#[test]
fn pre_validate_defers_template_invalid_required_to_prepare_time() {
    // A required field with a template value used to fail at
    // pre-validation against the raw frontmatter. Composition may
    // resolve the template to a valid value, so the verdict is
    // deferred. Prepare-time still validates the composed result.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  runtime_agent: 'enum(goose; required)'\nruntime_agent: '{{ env.AGENT }}'\n---\nbody\n",
    );

    let pre = pre_validate_schema(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default());
    assert!(
        pre.is_ok(),
        "pre-validation must defer template-bearing invalid-required to prepare-time"
    );
}

#[test]
fn pre_validate_still_surfaces_literal_invalid_required() {
    // A required field with a literal (non-template) value that
    // doesn't satisfy the schema is definitively bad and surfaces
    // here as `SchemaValidation` so users see the error early.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  count: 'number(required)'\ncount: not-a-number\n---\nbody\n",
    );

    let err = pre_validate_schema(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap_err();
    assert!(
        matches!(err, CompositionError::SchemaValidation { .. }),
        "expected SchemaValidation for literal invalid-required, got: {err:?}"
    );
}

/// The problem pointers pre-validation rejects `frontmatter` with, or `None`
/// when it passes.
fn pre_validation_problems(frontmatter: &str) -> Option<Vec<String>> {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, &format!("---\n{frontmatter}---\nbody\n"));
    match pre_validate_schema(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()) {
        Ok(_) => None,
        Err(CompositionError::SchemaValidation { problems, .. }) => Some(problems),
        Err(other) => panic!("expected SchemaValidation, got: {other:?}"),
    }
}

#[test]
fn pre_validate_surfaces_literal_sibling_of_nested_template() {
    let problems = pre_validation_problems(
        "$schema:\n  cfg: \"{ counts: number[] }\"\ncfg:\n  counts: [three, \"{{ fm.x }}\"]\n",
    )
    .expect("the literal element is judged");
    assert_eq!(problems, vec!["/cfg/counts/0".to_string()]);
}

#[test]
fn pre_validate_surfaces_literal_sibling_of_deferred_operand() {
    let problems = pre_validation_problems(
        "$schema:\n  ops: \"{ min: tuple([number(deferred), number(deferred)]) }\"\n\
         ops:\n  min: [three, \"{{ fm.x }}\"]\n",
    )
    .expect("the literal operand is judged");
    assert_eq!(problems, vec!["/ops/min/0".to_string()]);
}

#[test]
fn pre_validate_surfaces_unknown_key_beside_a_template() {
    // Rendering a value never removes a key, so the closed object's extra
    // key stands even though its mapping holds a template.
    let problems = pre_validation_problems(
        "$schema:\n  ops: \"{ count: number(deferred) }\"\n\
         ops:\n  count: \"{{ fm.count }}\"\n  bogus: 1\n",
    )
    .expect("the unknown key is judged");
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("/ops"), "{problems:?}");
}

#[test]
fn pre_validate_surfaces_a_union_failure_beside_an_accepted_template() {
    // The schema already accepted the marked template, so a problem left on
    // its mapping is the closed object's, not one rendering could settle.
    let problems = pre_validation_problems(
        "$schema:\n  ops: \"{ pick: number(deferred) | { state: string(deferred) } }\"\n\
         ops:\n  pick:\n    state: \"{{ fm.state }}\"\n    bogus: 1\n",
    )
    .expect("the closed object is judged");
    assert!(problems.iter().any(|path| path.starts_with("/ops/pick")), "{problems:?}");
}

#[test]
fn pre_validate_accepts_a_marked_template_operand() {
    assert_eq!(
        pre_validation_problems(
            "$schema:\n  ops: \"{ count: number(integer; min(1); deferred) }\"\n\
             ops:\n  count: \"{{ fm.count }}\"\n"
        ),
        None
    );
}

#[test]
fn pre_validate_defers_only_the_nested_template_path() {
    assert_eq!(
        pre_validation_problems(
            "$schema:\n  cfg: \"{ counts: number[] }\"\ncfg:\n  counts: [3, \"{{ fm.x }}\"]\n"
        ),
        None,
        "the template's own problem waits for composition"
    );
}

#[test]
fn pre_validate_still_surfaces_genuinely_missing_required() {
    // Missing-required is composition-independent: no template can
    // conjure a key that isn't present anywhere. This case must still
    // produce `MissingProperties` so the CLI can drive interactive
    // collection.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  title: 'string(required; eager)'\n---\nbody\n",
    );

    let err = pre_validate_schema(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap_err();
    assert!(
        matches!(err, CompositionError::MissingProperties { .. }),
        "expected MissingProperties, got: {err:?}"
    );
}

#[test]
fn drop_invalid_optionals_skips_template_bearing_values() {
    // `count: '{{ env.COUNT }}'` is optional and currently looks like a
    // string (invalid for `number`). The pre-preflight scrub must NOT
    // drop it — composition can produce a numeric value.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  count: 'number'\ncount: '{{ env.COUNT }}'\n---\nbody\n",
    );

    let (scrubbed, _, _) = drop_invalid_optionals(source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default());
    let value = scrubbed
        .markdown
        .frontmatter()
        .as_map()
        .get("count")
        .and_then(|v| v.as_str());
    assert_eq!(value, Some("{{ env.COUNT }}"));
}

#[test]
fn drop_invalid_optionals_still_drops_literal_invalid_values() {
    // Non-template invalid optional values are still dropped early as
    // before (preserves the existing UX for hardcoded mistakes).
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  count: 'number'\ncount: nope\n---\nbody\n",
    );

    let (scrubbed, _, _) = drop_invalid_optionals(source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default());
    assert!(
        !scrubbed
            .markdown
            .frontmatter()
            .as_map()
            .contains_key("count"),
        "literal invalid optional should still be dropped pre-preflight",
    );
}

#[test]
fn drop_invalid_optionals_keeps_optional_eager_file_failures() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  spec: 'file(eager)'\nspec: missing/spec.md\n---\nbody\n",
    );

    let (scrubbed, _, dropped) = drop_invalid_optionals(source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default());
    assert!(dropped.is_empty());
    assert_eq!(
        scrubbed.markdown.frontmatter().as_map().get("spec"),
        Some(&serde_json::json!("missing/spec.md")),
        "optional eager file failures must remain visible for the schema error",
    );
}

#[test]
fn pre_validate_schema_reports_optional_eager_file_failures() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  spec: 'file(eager)'\nspec: missing/spec.md\n---\nbody\n",
    );

    let err = pre_validate_schema(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect_err("optional eager file failures should not be dropped");
    match err {
        CompositionError::SchemaValidation {
            message, problems, ..
        } => {
            assert!(
                message.contains("missing/spec.md"),
                "schema validation should retain the invalid file reference: {message}",
            );
            assert!(
                message.contains("no existing file matched reference"),
                "schema validation should retain the targeted file-reference reason: {message}",
            );
            assert_eq!(problems, vec!["/spec".to_string()]);
        }
        other => panic!("expected SchemaValidation, got {other:?}"),
    }
}

#[test]
fn inline_launch_allows_absent_eager_but_rejects_present_invalid_eager() {
    let dir = TempDir::new().unwrap();
    let absent = make_source(
        &dir,
        "---\n$schema:\n  label: 'string(eager)'\n---\nbody\n",
    );
    pre_validate_schema_for_mode(&absent, None, None, &crate::test_support::context(), SchemaUse::Prompt, &crate::composition::TriggerFindings::default(), None)
    .expect("an eager-only property remains optional");

    let invalid = make_source(
        &dir,
        "---\n$schema:\n  label: 'string(eager)'\nlabel: []\n---\nbody\n",
    );
    assert!(matches!(
        pre_validate_schema_for_mode(&invalid, None, None, &crate::test_support::context(), SchemaUse::Prompt, &crate::composition::TriggerFindings::default(), None),
        Err(CompositionError::SchemaValidation { .. })
    ));
}

#[test]
fn provided_file_match_partial_reports_unresolved_file_reference() {
    // `spec=everywhere` is a provided partial for a required `file(match)`
    // property with no literal `everywhere` file. Instead of the generic
    // SchemaValidation, the layer surfaces the typed UnresolvedFileReference
    // so the CLI can offer a glob+substring confirmation dialog.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  spec: 'file(required;match(**/*spec*.md);eager)'\n---\nbody\n",
    );
    let overrides = serde_json::json!({ "spec": "everywhere" });

    let err = pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect_err("a provided file(match) partial with no literal match should surface a typed error");
    match err {
        CompositionError::UnresolvedFileReference {
            property,
            provided,
            alternatives,
            is_array,
            reason,
            ..
        } => {
            assert_eq!(property, "spec");
            assert_eq!(provided, "everywhere");
            assert_eq!(alternatives, vec![vec![vec!["**/*spec*.md".to_string()]]]);
            assert!(!is_array);
            assert!(
                reason.contains("no existing file matched reference"),
                "reason should preserve the original file-reference failure text: {reason}",
            );
        }
        other => panic!("expected UnresolvedFileReference, got {other:?}"),
    }
}

#[test]
fn provided_file_array_match_partial_reports_unresolved_file_reference() {
    // `attachments=["everywhere"]` is a provided partial for a required
    // `file[](match)` property with no literal match. The classifier must
    // surface `is_array: true` so the CLI can resolve into an array value.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  attachments: 'file(required;match(**/*spec*.md);eager)[]'\n---\nbody\n",
    );
    let overrides = serde_json::json!({ "attachments": ["everywhere"] });

    let err = pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect_err("a provided file[](match) partial with no literal match should surface a typed error");
    match err {
        CompositionError::UnresolvedFileReference {
            property,
            provided,
            alternatives,
            is_array,
            reason,
            ..
        } => {
            assert_eq!(property, "attachments");
            assert_eq!(provided, "everywhere");
            assert_eq!(alternatives, vec![vec![vec!["**/*spec*.md".to_string()]]]);
            assert!(is_array, "file[] property must report is_array: true");
            assert!(
                reason.contains("no existing file matched reference"),
                "reason should preserve the original file-reference failure text: {reason}",
            );
        }
        other => panic!("expected UnresolvedFileReference, got {other:?}"),
    }
}

#[test]
fn provided_file_scalar_for_array_property_match_partial_reports_unresolved_file_reference() {
    // A scalar string supplied for a `file[]` property is treated as
    // single-element intent and should still classify as an unresolved
    // file reference with `is_array: true`.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  attachments: 'file(required;match(**/*spec*.md);eager)[]'\n---\nbody\n",
    );
    let overrides = serde_json::json!({ "attachments": "everywhere" });

    let err = pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect_err("a scalar partial for file[](match) should surface a typed error");
    match err {
        CompositionError::UnresolvedFileReference {
            property,
            provided,
            is_array,
            ..
        } => {
            assert_eq!(property, "attachments");
            assert_eq!(provided, "everywhere");
            assert!(is_array, "scalar provided to file[] property must still report is_array: true");
        }
        other => panic!("expected UnresolvedFileReference, got {other:?}"),
    }
}

#[test]
fn provided_file_array_multi_element_partial_reports_first_element() {
    // A multi-element `file[]` partial collapses to a single dialog anchored on
    // the first non-empty element; the trailing elements neither suppress the
    // typed error nor open a second unresolved-reference round.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  attachments: 'file(required;match(**/*spec*.md);eager)[]'\n---\nbody\n",
    );
    let overrides = serde_json::json!({ "attachments": ["everywhere", "here"] });

    let err = pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).expect_err(
        "a multi-element file[](match) partial with no literal match should surface a typed error",
    );
    match err {
        CompositionError::UnresolvedFileReference {
            property,
            provided,
            alternatives,
            is_array,
            ..
        } => {
            assert_eq!(property, "attachments");
            assert_eq!(provided, "everywhere");
            assert_eq!(alternatives, vec![vec![vec!["**/*spec*.md".to_string()]]]);
            assert!(is_array, "file[] property must report is_array: true");
        }
        other => panic!("expected UnresolvedFileReference, got {other:?}"),
    }
}

#[test]
fn provided_partial_value_handles_scalar_and_array_for_file_array() {
    assert_eq!(
        provided_partial_value(Some(&serde_json::json!("everywhere"))),
        Some("everywhere".to_string())
    );
    assert_eq!(
        provided_partial_value(Some(&serde_json::json!(["everywhere"]))),
        Some("everywhere".to_string())
    );
    assert_eq!(
        provided_partial_value(Some(&serde_json::json!(["", "everywhere", "else"]))),
        Some("everywhere".to_string())
    );
    assert_eq!(provided_partial_value(Some(&serde_json::json!([]))), None);
    assert_eq!(
        provided_partial_value(Some(&serde_json::json!(["", "  "]))),
        None
    );
    assert_eq!(
        provided_partial_value(Some(&serde_json::json!([42, true]))),
        None
    );
    assert_eq!(provided_partial_value(Some(&serde_json::json!(42))), None);
}

#[test]
fn provided_file_array_with_non_string_elements_stays_schema_validation() {
    // Non-string array elements are not valid file[] values and must not be
    // misclassified as a partial.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  attachments: 'file(required;match(**/*spec*.md);eager)[]'\n---\nbody\n",
    );
    let overrides = serde_json::json!({ "attachments": [42, true] });

    let err = pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect_err("non-string array elements should fail validation");
    assert!(
        matches!(err, CompositionError::SchemaValidation { .. }),
        "expected SchemaValidation for non-string file[] elements, got {err:?}",
    );
}

#[test]
fn provided_file_without_match_stays_schema_validation() {
    // A bare `file` (no `match(...)` glob) has nothing to walk, so a bad
    // provided value stays the generic SchemaValidation error rather than
    // the resolvable UnresolvedFileReference.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  spec: 'file(required;eager)'\n---\nbody\n",
    );
    let overrides = serde_json::json!({ "spec": "missing/spec.md" });

    let err = pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect_err("a bare-file bad value should still fail validation");
    assert!(
        matches!(err, CompositionError::SchemaValidation { .. }),
        "expected SchemaValidation for a bare file property, got {err:?}",
    );
}

#[test]
fn value_needs_composition_detects_nested_templates() {
    assert!(value_needs_composition(Some(&serde_json::json!(
        "{{ env.X }}"
    ))));
    assert!(value_needs_composition(Some(&serde_json::json!([
        "a", "{{ x }}"
    ]))));
    assert!(value_needs_composition(Some(&serde_json::json!({
        "nested": "{{ x }}"
    }))));
    assert!(!value_needs_composition(Some(&serde_json::json!("plain"))));
    assert!(!value_needs_composition(Some(&serde_json::json!(42))));
    assert!(!value_needs_composition(None));
    // Frontmatter shell expressions (`$(...)`) must also defer.
    assert!(value_needs_composition(Some(&serde_json::json!(
        "$(echo small)"
    ))));
    assert!(value_needs_composition(Some(&serde_json::json!([
        "a",
        "$(echo b)"
    ]))));
}

// -- post-shell validation -------------------------------------------

#[cfg(unix)]
fn approve_echo() -> std::collections::HashSet<String> {
    let mut set = std::collections::HashSet::new();
    set.insert("echo small".to_string());
    set.insert("echo medium".to_string());
    set.insert("echo large".to_string());
    set.insert("echo huge".to_string());
    set
}

#[cfg(unix)]
#[test]
fn post_shell_valid_value_passes() {
    // `$(echo small)` resolves to a valid enum member during shell
    // expansion. Post-shell validation must accept the composed value.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        concat!(
            "---\n",
            "$schema:\n",
            "  tier: 'enum(small, medium, large; required)'\n",
            "tier: $(echo small)\n",
            "---\nbody\n",
        ),
    );

    let opts = PrepareOptions {
        pre_approved_commands: Some(approve_echo().into()),
        ..PrepareOptions::new(crate::test_support::context())
    };
    let prepared = prepare_direct_with_schema(&source, opts).unwrap();
    let tier = prepared
        .effective_frontmatter
        .as_object()
        .unwrap()
        .get("tier")
        .and_then(|v| v.as_str())
        .unwrap();
    assert_eq!(tier, "small");
    assert!(prepared.dropped_optionals.is_empty());
}

#[cfg(unix)]
#[test]
fn post_shell_invalid_required_returns_schema_validation_error() {
    // `$(echo huge)` produces a value that is NOT a member of the
    // enum. Post-shell validation must surface a SchemaValidation
    // error so the provider is never launched on bad final input.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        concat!(
            "---\n",
            "$schema:\n",
            "  tier: 'enum(small, medium, large; required)'\n",
            "tier: $(echo huge)\n",
            "---\nbody\n",
        ),
    );

    let opts = PrepareOptions {
        pre_approved_commands: Some(approve_echo().into()),
        ..PrepareOptions::new(crate::test_support::context())
    };
    let err = prepare_direct_with_schema(&source, opts).unwrap_err();
    assert!(
        matches!(err, CompositionError::SchemaValidation { .. }),
        "expected post-shell SchemaValidation, got: {err:?}"
    );
}

#[cfg(unix)]
#[test]
fn post_shell_invalid_optional_is_dropped_with_diagnostic() {
    // Optional `tier` becomes invalid after shell expansion. Drop it
    // from the effective frontmatter, track the drop, and let the run
    // continue.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        concat!(
            "---\n",
            "$schema:\n",
            "  title: 'string(required)'\n",
            "  tier: 'enum(small, medium, large)'\n",
            "title: Plan\n",
            "tier: $(echo huge)\n",
            "---\nbody\n",
        ),
    );

    let opts = PrepareOptions {
        pre_approved_commands: Some(approve_echo().into()),
        ..PrepareOptions::new(crate::test_support::context())
    };
    let prepared = prepare_direct_with_schema(&source, opts).unwrap();
    let fm = prepared.effective_frontmatter.as_object().unwrap();
    assert!(
        !fm.contains_key("tier"),
        "invalid optional `tier` should have been dropped post-shell"
    );
    let drops: Vec<_> = prepared
        .dropped_optionals
        .iter()
        .filter(|d| d.property == "tier")
        .collect();
    assert_eq!(drops.len(), 1, "expected one post-shell drop diagnostic");
    assert_eq!(drops[0].stage, DroppedOptionalStage::PostShellExpansion);
    assert_eq!(drops[0].code, simplified_schema::ValidationProblemCode::ConstraintViolation);
}

#[test]
fn pre_validation_drop_surfaces_diagnostic() {
    // A file-authored invalid optional value should produce a
    // DroppedOptional diagnostic from pre-validation.
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  count: 'number'\ncount: nope\n---\nbody\n",
    );

    let pre = pre_validate_schema(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap();
    assert_eq!(pre.dropped_optionals.len(), 1);
    assert_eq!(pre.dropped_optionals[0].property, "count");
    assert_eq!(pre.dropped_optionals[0].code, simplified_schema::ValidationProblemCode::TypeMismatch);
    assert_eq!(
        pre.dropped_optionals[0].source,
        DroppedOptionalSource::Frontmatter
    );
    assert_eq!(
        pre.dropped_optionals[0].stage,
        DroppedOptionalStage::PreValidation
    );
}

/// A drop names only the property, so a problem inside its value carries
/// its instance path as `pointer`; a problem on the value itself does not.
/// The reason is the validator's words either way.
#[test]
fn a_drop_locates_a_problem_inside_the_value() {
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  count: 'number'\n  config: '{ size: number }'\ncount: nope\nconfig:\n  size: big\n---\nbody\n",
    );
    let reasons = |drops: &[DroppedOptional]| -> Vec<(String, Option<String>, String)> {
        let mut reasons: Vec<_> = drops.iter().map(|d| (d.property.clone(), d.pointer.clone(), d.reason.clone())).collect();
        reasons.sort();
        reasons
    };

    let pre = pre_validate_schema(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap();
    let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
    for drops in [reasons(&pre.dropped_optionals), reasons(&prepared.dropped_optionals)] {
        assert_eq!(drops.len(), 2, "{drops:?}");
        assert_eq!((drops[0].0.as_str(), drops[0].1.as_deref()), ("config", Some("/config/size")), "{drops:?}");
        assert_eq!((drops[1].0.as_str(), drops[1].1.as_deref()), ("count", None), "{drops:?}");
        assert!(drops.iter().all(|drop| !drop.2.is_empty() && !drop.2.starts_with('/')), "{drops:?}");
    }
}

// ── Phase 4 regression: $schema references stay document-relative when ──
// ── a file-reference fallback is threaded into claudine's schema path. ──
//
// Re-affirms Phase 2B (darkmatter `DarkmatterSchemas`) at the claudine
// integration level: claudine's `load_effective_schema` builds
// `DarkmatterSchemas` with `with_file_ref_fallback_dir`, and the
// `$schema` REFERENCE resolution must stay document-relative while only
// `file`-typed property VALUES use the fallback (verification goal #6).

/// `$schema: ./schema.yaml` resolves relative to the document directory
/// even when `load_effective_schema` is given a fallback dir that does
/// NOT contain the schema file. If the fallback leaked into `$schema`
/// reference resolution, this would fail with `SchemaLoad`.
#[test]
fn schema_reference_stays_document_relative_through_claudine_load() {
    let doc_dir = TempDir::new().unwrap();
    let fallback_dir = TempDir::new().unwrap();
    // schema.yaml lives ONLY under the document dir.
    fs::write(
        doc_dir.path().join("schema.yaml"),
        "$schema:\n  title: string(required)\n",
    )
    .unwrap();
    let source = make_source(
        &doc_dir,
        "---\n$schema: ./schema.yaml\ntitle: Hello\n---\nbody\n",
    );

    // Fallback points at a dir WITHOUT schema.yaml.
    let effective = load_effective_schema(
        &source,
        None,
        Some(fallback_dir.path()),
        &crate::test_support::context_for(&source.resolved_path),
        &Default::default(),
        &crate::composition::TriggerFindings::default(),
        None,
    ).unwrap();
    assert!(
        effective.is_some(),
        "$schema reference must resolve from the document dir, not the fallback",
    );
}

/// A root-union `$schema` with a string arm referencing a YAML file also
/// resolves that arm relative to the document directory, not the fallback
/// (verification goal #6, root-union variant through claudine's path).
#[test]
fn root_union_schema_string_arm_stays_document_relative_through_claudine_load() {
    let doc_dir = TempDir::new().unwrap();
    let fallback_dir = TempDir::new().unwrap();
    fs::write(
        doc_dir.path().join("arm-a.yaml"),
        "$schema:\n  kind: string(required)\n",
    )
    .unwrap();
    let source = make_source(
        &doc_dir,
        "---\n$schema:\n  - ./arm-a.yaml\n  - fallback: string\nkind: feature\n---\nbody\n",
    );

    let effective = load_effective_schema(
        &source,
        None,
        Some(fallback_dir.path()),
        &crate::test_support::context_for(&source.resolved_path),
        &Default::default(),
        &crate::composition::TriggerFindings::default(),
        None,
    ).unwrap();
    assert!(
        effective.is_some(),
        "root-union $schema string arm must resolve from the document dir, not the fallback",
    );
}

/// A `file`-typed schema property value and `{{file_exists(spec)}}` agree
/// across prepare-time body interpolation and post-`chdir` schema
/// validation when both carry the same launch-area fallback
/// (verification goal #7, schema + body dimensions).
///
/// The event-time dimension (`{{file_exists(spec)}}` in a lifecycle
/// event) is covered by `prepare_time_and_event_time_agree_on_file_reference`
/// in `lifecycle_executor::tests`; this test asserts the schema validator
/// agrees with the body interpolation path so all three surfaces align.
#[test]
fn file_property_and_file_exists_agree_across_schema_and_body() {
    let doc_dir = TempDir::new().unwrap();
    let fallback_dir = TempDir::new().unwrap();
    // spec.md lives under the document directory (base_dir).
    fs::write(doc_dir.path().join("spec.md"), "# Spec\n").unwrap();

    // The prompt declares a `file`-typed `spec` property and a body
    // `{{file_exists(spec)}}`. Both must agree: schema validation passes
    // (spec resolves against the document dir) AND body interpolation renders
    // true. The launch-area fallback is diagnostic-only (D2).
    let source = make_source(
        &doc_dir,
        "---\n\
         $schema:\n\
         \x20 spec: 'file(eager; required)'\n\
         spec: spec.md\n\
         ---\n\
         result: {{file_exists(spec)}}\n",
    );

    let options = PrepareOptions {
        file_ref_fallback_dir: Some(fallback_dir.path().to_path_buf()),
        ..PrepareOptions::new(crate::test_support::context())
    };

    // Prepare threads the fallback into both Darkmatter composition
    // (body interpolation) and DarkmatterSchemas (schema validation).
    let prepared = prepare_direct_with_schema(&source, options).unwrap();

    // Schema validation passed: spec resolved against the document dir (no
    // SchemaValidation error was returned). The body interpolated
    // file_exists(spec) to `true`, agreeing with the schema's verdict.
    let prompt = &prepared.prompt;
    assert!(
        prompt.contains("result: true"),
        "body `{{{{file_exists(spec)}}}}` must agree with schema validation (both true) via \
         the shared document-dir anchor: {prompt:?}",
    );
}

/// Restores the process CWD on drop. CWD-mutating tests are serialized.
struct CwdGuard {
    prior: std::path::PathBuf,
}

impl CwdGuard {
    fn enter(dir: &std::path::Path) -> Self {
        let prior = std::env::current_dir().expect("read CWD");
        std::env::set_current_dir(dir).expect("set CWD");
        Self { prior }
    }
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.prior);
    }
}

/// Returns a resolved file-backed prompt whose source directory is `dir`.
fn make_source_in(dir: &std::path::Path, document: &str) -> ResolvedCompositionSource {
    let file = dir.join("prompt.md");
    fs::write(&file, document).unwrap();
    resolve_composition_source(file.to_str().unwrap(), &crate::test_support::snapshot()).unwrap()
}

/// `pre_validate_schema` with a `file(required)` value resolves against the
/// document directory (`base_dir`), not the ambient CWD and not the launch-area
/// fallback (which is diagnostic-only, D2). Proves the document dir drives
/// resolution independently of the process CWD, which is switched to an
/// unrelated directory.
#[test]
#[serial_test::serial(schema_validation_cwd)]
fn pre_validate_schema_resolves_file_against_document_dir() {
    let doc_dir = TempDir::new().unwrap();
    let fallback_dir = TempDir::new().unwrap();
    let unrelated = TempDir::new().unwrap();
    // spec.md lives under the document directory (base_dir).
    fs::write(doc_dir.path().join("spec.md"), "# Spec\n").unwrap();

    let source = make_source_in(
        doc_dir.path(),
        "---\n$schema:\n  spec: 'file(eager; required)'\nspec: spec.md\n---\nbody\n",
    );

    let _cwd = CwdGuard::enter(unrelated.path());
    let pre = pre_validate_schema(&source, None, Some(fallback_dir.path()), &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect("spec.md under the document dir must validate, CWD-independently");
    assert!(pre.dropped_optionals.is_empty());
}

/// A required eager value present only under the launch directory is not a
/// document-authored resolution candidate.
#[test]
#[serial_test::serial(schema_validation_cwd)]
fn pre_validate_schema_rejects_launch_only_file() {
    let doc_dir = TempDir::new().unwrap();
    let fallback_dir = TempDir::new().unwrap();
    let unrelated = TempDir::new().unwrap();
    fs::write(fallback_dir.path().join("spec.md"), "# Spec\n").unwrap();

    let source = make_source_in(
        doc_dir.path(),
        "---\n$schema:\n  spec: 'file(eager; required)'\nspec: spec.md\n---\nbody\n",
    );

    let _cwd = CwdGuard::enter(unrelated.path());
    let err = pre_validate_schema(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect_err("launch-only spec.md must be unreachable from the document context");
    assert!(
        matches!(err, CompositionError::SchemaValidation { .. }),
        "expected SchemaValidation for an unresolvable file value, got: {err:?}",
    );
}

/// A launch-only eager file supplied by the caller is invocation input, not a
/// document-authored reference. Pre-validation leaves its final resolution to
/// canonical preparation, which retains the caller's launch-area provenance.
#[test]
#[serial_test::serial(schema_validation_cwd)]
fn pre_validate_schema_defers_caller_eager_file_to_canonical_preparation() {
    let doc_dir = TempDir::new().unwrap();
    let launch_dir = TempDir::new().unwrap();
    let unrelated = TempDir::new().unwrap();
    fs::write(launch_dir.path().join("spec.md"), "# Spec\n").unwrap();

    for schema in ["file(required;eager)", "'file(required;eager)'"] {
        let source = make_source_in(
            doc_dir.path(),
            &format!("---\n$schema:\n  spec: {schema}\n---\nbody\n"),
        );
        let overrides = serde_json::json!({ "spec": "spec.md" });

        let _cwd = CwdGuard::enter(unrelated.path());
        let pre = pre_validate_schema(&source, Some(&overrides), Some(launch_dir.path()), &crate::test_support::context(), &crate::composition::TriggerFindings::default())
            .expect("caller-originated `spec.md` must reach canonical preparation");
        assert_eq!(pre.set_overrides, Some(overrides));
    }
}

/// A captured launch directory alone does not turn a non-resolving caller
/// value into a deferred file. Partial values must still reach the typed
/// interactive-resolution path, including both accepted `file[]` forms.
#[test]
fn pre_validate_schema_keeps_unresolved_caller_file_partials_interactive() {
    let dir = TempDir::new().unwrap();
    fs::write(dir.path().join("everywhere-spec.md"), "# Spec\n").unwrap();

    for (schema, overrides, property, is_array) in [
        (
            "spec: 'file(required;match(**/*spec*.md);eager)'",
            serde_json::json!({ "spec": "everywhere" }),
            "spec",
            false,
        ),
        (
            "attachments: 'file(required;match(**/*spec*.md);eager)[]'",
            serde_json::json!({ "attachments": "everywhere" }),
            "attachments",
            true,
        ),
        (
            "attachments: 'file(required;match(**/*spec*.md);eager)[]'",
            serde_json::json!({ "attachments": ["everywhere"] }),
            "attachments",
            true,
        ),
    ] {
        let source = make_source(
            &dir,
            &format!("---\n$schema:\n  {schema}\n---\nbody\n"),
        );

        let err = pre_validate_schema(&source, Some(&overrides), Some(dir.path()), &crate::test_support::context(), &crate::composition::TriggerFindings::default())
            .expect_err("the exact `everywhere` partial must remain interactive");
        match err {
            CompositionError::UnresolvedFileReference {
                property: actual_property,
                provided,
                is_array: actual_is_array,
                ..
            } => {
                assert_eq!(actual_property, property);
                assert_eq!(provided, "everywhere");
                assert_eq!(actual_is_array, is_array);
            }
            other => panic!("expected UnresolvedFileReference, got {other:?}"),
        }
    }
}

/// Captured launch metadata does not displace the source-local candidate when
/// no repository candidate exists.
#[test]
#[serial_test::serial(schema_validation_cwd)]
fn pre_validate_schema_ignores_launch_copy_when_source_exists() {
    let doc_dir = TempDir::new().unwrap();
    let fallback_dir = TempDir::new().unwrap();
    let unrelated = TempDir::new().unwrap();
    fs::write(doc_dir.path().join("spec.md"), "# doc copy\n").unwrap();
    fs::write(fallback_dir.path().join("spec.md"), "# fallback copy\n").unwrap();

    let source = make_source_in(
        doc_dir.path(),
        "---\n$schema:\n  spec: 'file(eager; required)'\nspec: spec.md\n---\nbody\n",
    );

    let _cwd = CwdGuard::enter(unrelated.path());
    pre_validate_schema(&source, None, Some(fallback_dir.path()), &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect("the source-local value must validate independently of the launch copy");
}

/// Optional eager-file failures remain visible for the later schema error
/// path instead of being silently removed during pre-validation.
#[test]
#[serial_test::serial(schema_validation_cwd)]
fn drop_invalid_optionals_keeps_unresolvable_eager_file_for_validation() {
    let doc_dir = TempDir::new().unwrap();
    let fallback_dir = TempDir::new().unwrap();
    let unrelated = TempDir::new().unwrap();
    fs::write(fallback_dir.path().join("notes.md"), "# Notes\n").unwrap();

    let source = make_source_in(
        doc_dir.path(),
        "---\n$schema:\n  notes: 'file(eager)'\nnotes: notes.md\n---\nbody\n",
    );

    let _cwd = CwdGuard::enter(unrelated.path());
    let (scrubbed, _overrides, dropped) =
        drop_invalid_optionals(source, None, Some(fallback_dir.path()), &crate::test_support::context(), &crate::composition::TriggerFindings::default());

    assert!(
        scrubbed
            .markdown
            .frontmatter()
            .as_map()
            .contains_key("notes"),
        "optional `notes` must remain visible for the schema validation error",
    );
    assert!(
        dropped.iter().all(|d| d.property != "notes"),
        "pre-validation must not emit a drop diagnostic for the eager-file failure",
    );
}

/// Companion negative: WITHOUT the fallback, the same optional eager
/// `file` value is unresolvable from the unrelated CWD. It must still be
/// kept by the pre-preflight scrubber because optional eager file failures
/// intentionally remain visible for the later schema error path instead of
/// being silently dropped.
#[test]
#[serial_test::serial(schema_validation_cwd)]
fn drop_invalid_optionals_keeps_unresolved_eager_file_when_no_fallback() {
    let doc_dir = TempDir::new().unwrap();
    let fallback_dir = TempDir::new().unwrap();
    let unrelated = TempDir::new().unwrap();
    fs::write(fallback_dir.path().join("notes.md"), "# Notes\n").unwrap();

    let source = make_source_in(
        doc_dir.path(),
        "---\n$schema:\n  notes: 'file(eager)'\nnotes: notes.md\n---\nbody\n",
    );

    let _cwd = CwdGuard::enter(unrelated.path());
    let (scrubbed, _overrides, dropped) = drop_invalid_optionals(source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default());

    assert!(
        scrubbed
            .markdown
            .frontmatter()
            .as_map()
            .contains_key("notes"),
        "unresolvable optional eager file values must remain visible for schema validation",
    );
    assert!(
        dropped.iter().all(|d| d.property != "notes"),
        "no drop diagnostic should be emitted for an optional eager file value",
    );
}

/// Sequence phase 1C analog: each sequence step pre-validates via
/// `pre_validate_schema(source, Some(step_overrides), launch_area, &crate::test_support::context())` before
/// per-step prepare (see `wrap::sequence::phase1c`). A step whose `file`
/// value comes through the per-step overlay (`set_overrides`) resolves against
/// the document directory (`base_dir`), CWD-independently; the launch-area
/// fallback is diagnostic-only (D2).
#[test]
#[serial_test::serial(schema_validation_cwd)]
fn sequence_step_pre_validation_resolves_file_against_document_dir() {
    let doc_dir = TempDir::new().unwrap();
    let fallback_dir = TempDir::new().unwrap();
    let unrelated = TempDir::new().unwrap();
    // The overlay-supplied spec lives under the document directory (base_dir).
    fs::write(doc_dir.path().join("step-spec.md"), "# Step Spec\n").unwrap();

    // The document declares a required `file` but supplies no value; the
    // per-step overlay (`set_overrides`) provides it, mirroring how
    // phase1c feeds `overlay.as_set_overrides(...)` into pre-validation.
    let source = make_source_in(
        doc_dir.path(),
        "---\n$schema:\n  spec: 'file(eager; required)'\n---\nbody\n",
    );
    let step_overrides = serde_json::json!({ "spec": "step-spec.md" });

    let _cwd = CwdGuard::enter(unrelated.path());
    pre_validate_schema(&source, Some(&step_overrides), Some(fallback_dir.path()), &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .expect("a per-step file value under the document dir must pass sequence pre-validation");
}

/// `build_schema_status_report` reports a `file`-typed value that resolves
/// against the document directory (`base_dir`) as `Valid`, not `Invalid` — so
/// the pre-prompt diagnostic agrees with the prepare pipeline instead of
/// flagging a value that will in fact validate. CWD-independent; the launch-area
/// fallback is diagnostic-only (D2).
#[test]
#[serial_test::serial(schema_validation_cwd)]
fn status_report_marks_document_dir_file_valid() {
    let doc_dir = TempDir::new().unwrap();
    let fallback_dir = TempDir::new().unwrap();
    let unrelated = TempDir::new().unwrap();
    fs::write(doc_dir.path().join("spec.md"), "# Spec\n").unwrap();

    let source = make_source_in(
        doc_dir.path(),
        "---\n$schema:\n  spec: 'file(eager; required)'\nspec: spec.md\n---\nbody\n",
    );

    let _cwd = CwdGuard::enter(unrelated.path());
    let report = build_schema_status_report(&source, None, Some(fallback_dir.path()), &crate::test_support::context(), &crate::composition::TriggerFindings::default())
        .unwrap()
        .unwrap();
    let spec = report
        .required
        .iter()
        .find(|s| s.name == "spec")
        .expect("spec listed");
    assert_eq!(
        spec.state,
        PropertyState::Valid,
        "a file value resolvable against the document dir must report Valid: {spec:?}",
    );
}

// -- stored literal tokens and data overrides are final values (N6) ---------

/// A stored literal token is judged by the text it holds and is never
/// "pending composition": a valid decoded value passes, an invalid optional
/// one is dropped, and the source handed on keeps the token bytes.
#[test]
fn a_stored_literal_token_is_judged_by_its_text() {
    use darkmatter::markdown::literal_token::{encode, encode_yaml_scalar};
    let dir = TempDir::new().unwrap();
    let valid = make_source(
        &dir,
        &format!(
            "---\n$schema:\n  mode: 'enum(alpha, beta)'\nmode: {}\n---\nbody\n",
            encode_yaml_scalar("alpha")
        ),
    );
    let pre = pre_validate_schema(&valid, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).expect("the decoded text is in the enum");
    assert_eq!(
        pre.source.markdown.frontmatter().as_map()["mode"],
        serde_json::json!(encode("alpha")),
        "the token is kept for composition to decode"
    );
    let status = build_schema_status_report(&valid, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap().unwrap();
    assert!(!status.has_invalid_optional, "{status:?}");

    let invalid = make_source(
        &dir,
        &format!(
            "---\n$schema:\n  count: 'number'\ncount: {}\n---\nbody\n",
            encode_yaml_scalar("$(echo 1)")
        ),
    );
    let (scrubbed, _, dropped) = drop_invalid_optionals(invalid, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default());
    assert!(
        !scrubbed.markdown.frontmatter().as_map().contains_key("count"),
        "a token holding command text is data, not a pending command"
    );
    assert_eq!(dropped.len(), 1);
}

/// A data override holding template text is judged; the same text typed by a
/// person stays a template and is deferred to composition.
#[test]
fn a_data_override_is_judged_and_an_authored_one_is_deferred() {
    use crate::composition::LayeredOverrides;
    let dir = TempDir::new().unwrap();
    let source = make_source(
        &dir,
        "---\n$schema:\n  count: 'number(required)'\ncount: 1\n---\nbody\n",
    );
    let value = serde_json::json!({"count": "{{ n }}"});

    let authored = LayeredOverrides::from_parts(Some(&value), &Default::default());
    pre_validate_layered_for_mode(&source, &authored, None, None, &crate::test_support::context(), SchemaUse::Prompt, &crate::composition::TriggerFindings::default(), None)
        .expect("an authored template is deferred to composition");

    let data_keys = std::collections::BTreeSet::from(["count".to_string()]);
    let data = LayeredOverrides::from_parts(Some(&value), &data_keys);
    let error =
        pre_validate_layered_for_mode(&source, &data, None, None, &crate::test_support::context(), SchemaUse::Prompt, &crate::composition::TriggerFindings::default(), None)
            .expect_err("a data string cannot satisfy `number`");
    assert!(matches!(error, CompositionError::SchemaValidation { .. }), "{error:?}");
}

#[test]
fn provided_file_match_partial_in_a_union_reports_unresolved_file_reference() {
    // A root union used to fall back to the generic SchemaValidation. The glob
    // now comes from the arm that declares `spec` as `file(match)`, or from the
    // D1 merge of every such arm.
    let dir = TempDir::new().unwrap();
    let overrides = serde_json::json!({ "spec": "everywhere" });
    for (schema, expected) in [
        (
            "  - spec: 'file(required;match(**/*spec*.md);eager)'\n  - design: 'file(required; eager)'\n",
            vec![vec![vec!["**/*spec*.md"]]],
        ),
        (
            "  - spec: 'file(required;match(**/features/**/spec.md);eager)'\n  \
             - spec: 'file(required;match(**/fixes/**/spec.md, **/features/**/spec.md);eager)'\n",
            // One alternative per arm, never one concatenated list.
            vec![
                vec![vec!["**/features/**/spec.md"]],
                vec![vec!["**/fixes/**/spec.md", "**/features/**/spec.md"]],
            ],
        ),
    ] {
        let source = make_source(&dir, &format!("---\n$schema:\n{schema}---\nbody\n"));
        let err = pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default())
            .expect_err("a union file(match) partial with no literal match must fail");
        let CompositionError::UnresolvedFileReference {
            property,
            provided,
            alternatives,
            is_array,
            reason,
            ..
        } = err
        else {
            panic!("{schema}: expected UnresolvedFileReference, got {err}");
        };
        assert_eq!(property, "spec");
        assert_eq!(provided, "everywhere");
        assert_eq!(alternatives, expected, "{schema}");
        assert!(!is_array);
        assert!(reason.contains("no existing file matched reference"), "{reason}");
    }

    // Arms that disagree on the array shape offer no single glob.
    let source = make_source(
        &dir,
        "---\n$schema:\n  - spec: 'file(required;match(**/*spec*.md);eager)'\n  \
         - spec: 'file(required;match(**/*spec*.md);eager)[]'\n---\nbody\n",
    );
    let err = pre_validate_schema(&source, Some(&overrides), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).expect_err("still invalid");
    assert!(matches!(err, CompositionError::SchemaValidation { .. }), "{err}");
}

#[test]
fn schema_status_report_keeps_the_heading_and_each_property_on_rows() {
    use biscuit_terminal::prelude::TerminalRenderable;

    let status = |name: &str, state| PropertyStatus {
        name: name.to_string(),
        type_label: "string".to_string(),
        description: None,
        state,
    };
    let report = SchemaStatusReport {
        source_path: PathBuf::from("prompts/seq.md"),
        required: vec![
            status("state", PropertyState::Valid),
            status("topic", PropertyState::Missing),
        ],
        optional: vec![status("tone", PropertyState::Valid)],
        has_invalid_optional: false,
        raw_json_schema: false,
    };
    let term = biscuit_terminal::terminal::Terminal::builder()
        .width(300)
        .color_depth(biscuit_terminal::discovery::detection::ColorDepth::None)
        .build();
    let rendered = biscuit_terminal::utils::escape_codes::strip_escape_codes(
        schema_status_report_prose(&report).render(&term),
    );
    let rows: Vec<&str> = rendered.lines().map(str::trim).filter(|row| !row.is_empty()).collect();
    assert_eq!(rows.len(), 4, "heading plus one row per property: {rows:#?}");
    assert!(rows[0].ends_with("prompt has the following schema:"), "{rows:#?}");
    assert!(rows[1].starts_with("✓ state: string"), "{rows:#?}");
    assert!(rows[2].starts_with("⍉ topic: string"), "{rows:#?}");
    assert!(rows[3].starts_with("✓ tone: string"), "{rows:#?}");
}

#[test]
fn presence_and_timing_read_through_a_resolved_union_reference() {
    let dir = TempDir::new().unwrap();
    let schema = serde_json::json!({
        "choice": ["string(required)", "number"],
        "loose": ["string", "file(eager)"],
        "listed": "choice[]",
        "marked": "loose(required)",
        "optional": "loose -> any",
        "timed": "loose(eager)",
        "loose_list": "loose[]",
    });
    let resolved = darkmatter::markdown::schemas::resolve::resolve_schema(
        &schema,
        dir.path(),
        &biscuit_file::FileResolutionContext::new(dir.path()),
    )
    .unwrap();
    let Some(simplified_schema::SchemaRoot::Single(shape)) = &resolved.simplified
    else {
        panic!("a single shape");
    };
    assert!(classify::is_required(Some(shape), "listed"), "inherited from an item arm");
    assert!(classify::is_required(Some(shape), "marked"), "use-site marker");
    assert!(!classify::is_required(Some(shape), "optional"));
    assert!(classify::is_eager(Some(shape), "timed"), "use-site timing");
    assert!(classify::is_eager(Some(shape), "optional"), "an eager arm, as in a property union");
    assert!(classify::is_eager(Some(shape), "loose"));
    // Darkmatter's launch projection agrees: an arm's `eager` times a list
    // of the union exactly as it times the union.
    assert!(classify::is_eager(Some(shape), "loose_list"), "an eager arm times the list");
}

#[test]
fn null_admitting_required_values_are_required() {
    let dir = TempDir::new().unwrap();
    let schema = serde_json::json!({
        "nothing": "null(required)",
        "anything": "unknown(required)",
        "maybe": ["string(required)", "null"],
        "nulls": "null[](required)",
        "concrete": "string(required)",
        "optional": ["string", "null"],
    });
    let resolved = darkmatter::markdown::schemas::resolve::resolve_schema(
        &schema,
        dir.path(),
        &biscuit_file::FileResolutionContext::new(dir.path()),
    )
    .unwrap();
    let Some(simplified_schema::SchemaRoot::Single(shape)) = &resolved.simplified
    else {
        panic!("a single shape");
    };
    assert!(!classify::is_required(Some(shape), "optional"));
    for required in ["nothing", "anything", "maybe", "nulls", "concrete"] {
        assert!(classify::is_required(Some(shape), required), "{required}");
    }
}

/// The identity selector sees the hints a frontmatter `$( … )` produced, and
/// the body, the retained context, and the retained caller layers all carry
/// the overrides it returned; the frontmatter command and the body render
/// once.
#[test]
fn selecting_preparation_renders_the_body_with_the_selected_identity() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\nagent: '$(echo goose)'\n---\nBODY_AGENT={{ env.AGENT }}\n");
    let mut options = PrepareOptions::new(crate::test_support::context());
    options.env_overrides = BTreeMap::from([("AGENT".to_string(), "claude".to_string())]);
    options.pre_approved_commands = Some(std::collections::HashSet::from(["echo goose".to_string()]).into());
    let seen = std::cell::RefCell::new(Vec::new());
    let select = |hints: &crate::composition::EffectiveSelectionHints| {
        seen.borrow_mut().push(hints.agent.clone());
        Ok(crate::composition::ResolvedIdentity { env: BTreeMap::from([("AGENT".into(), "goose".into())]), model: None })
    };

    let prepared = prepare_direct_with_schema_selecting(&source, options, &select).unwrap();

    assert_eq!(
        *seen.borrow(),
        [Some(crate::composition::AgentHint::Single(crate::provider_id::Provider::Goose))],
        "called once, with the command's answer"
    );
    assert!(prepared.prompt.contains("BODY_AGENT=goose"), "{}", prepared.prompt);
    assert_eq!(prepared.compose_context.env().get("AGENT").map(String::as_str), Some("goose"));
    assert_eq!(prepared.input_layers.env_overrides.get("AGENT").map(String::as_str), Some("goose"));
}

/// A resolved caller value that looks like a command is data: the selector
/// receives it as written.
#[test]
fn selecting_preparation_passes_a_command_looking_caller_model_as_data() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\ntitle: t\n---\nBODY_MODEL={{ env.MODEL }}\n");
    // A task's `with` values reach the document as a data layer.
    let options = PrepareOptions::new(crate::test_support::context()).with_layered_overrides(
        crate::composition::LayeredOverrides::from_parts(
            Some(&serde_json::json!({ "model": "$(echo x)" })),
            &std::collections::BTreeSet::from(["model".to_string()]),
        ),
    );
    let select = |hints: &crate::composition::EffectiveSelectionHints| {
        let model = hints.model.as_ref().map(|model| format!("{model:?}")).unwrap_or_default();
        assert!(model.contains("$(echo x)"), "{model}");
        Ok(crate::composition::ResolvedIdentity { env: BTreeMap::from([("MODEL".into(), "$(echo x)".into())]), model: Some("$(echo x)".into()) })
    };

    let prepared = prepare_direct_with_schema_selecting(&source, options, &select).unwrap();

    assert!(prepared.prompt.contains("BODY_MODEL=$(echo x)"), "{}", prepared.prompt);
}

/// A selector error ends the preparation with that error, before the body
/// renders.
#[test]
fn selecting_preparation_returns_the_selectors_error() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\nagent: goose\n---\nbody\n");
    let select = |_: &crate::composition::EffectiveSelectionHints| {
        Err(CompositionError::AgentHintInvalid("no provider".to_string()))
    };

    let error = prepare_direct_with_schema_selecting(&source, PrepareOptions::new(crate::test_support::context()), &select)
        .unwrap_err();

    assert!(matches!(error, CompositionError::AgentHintInvalid(ref message) if message == "no provider"), "{error:?}");
}

/// A key only the installed overrides set returns to its captured value, or
/// is unset.
#[test]
fn replacing_env_overrides_restores_or_unsets_dropped_keys() {
    let mut env = std::collections::HashMap::from([
        ("AGENT".to_string(), "claude".to_string()),
        ("MODEL".to_string(), "old".to_string()),
    ]);
    let installed = BTreeMap::from([
        ("AGENT".to_string(), "claude".to_string()),
        ("MODEL".to_string(), "old".to_string()),
    ]);

    crate::composition::replace_env_overrides(
        &mut env,
        &installed,
        &BTreeMap::from([("AGENT".to_string(), "goose".to_string())]),
        None,
    );

    assert_eq!(env, std::collections::HashMap::from([("AGENT".to_string(), "goose".to_string())]));
}

/// [`launch_control_refusal`] judges a Claudine control on the prepared
/// frontmatter as the launch's post-shell verdict does: a value of the wrong
/// type or shape is refused at its key, a value only the launch's own
/// parser judges (a duration string) is not, an ordinary property is the
/// composition's, and a key the caller holds out is never judged.
mod launch_control {
    use super::*;

    fn prepare(frontmatter: &str) -> PreparedComposition {
        let dir = TempDir::new().unwrap();
        // `agent` selects the Claudine trigger that types the controls.
        let source = make_source(&dir, &format!("---\nagent: goose\n{frontmatter}\n---\nbody\n"));
        crate::composition::prepare_direct(&source, PrepareOptions::new(crate::test_support::context()))
            .expect("the composition stage leaves a Claudine control to the launch verdict")
    }

    fn judged_except(frontmatter: &str, held_out: &str) -> Option<CompositionError> {
        let prepared = prepare(frontmatter);
        launch_control_refusal(&prepared, &prepared.effective_frontmatter.clone(), |key| key != held_out)
    }

    fn refusal(frontmatter: &str) -> Option<CompositionError> {
        judged_except(frontmatter, "")
    }

    /// The problem paths of the refusal of `frontmatter`, empty when the
    /// launch accepts it.
    fn refused(frontmatter: &str) -> Vec<String> {
        match refusal(frontmatter) {
            None => Vec::new(),
            Some(CompositionError::SchemaValidation { problems, .. }) => problems,
            Some(other) => panic!("not a schema refusal: {other:?}"),
        }
    }

    macro_rules! keys {
        ($($key:ident),*) => {$(
            mod $key {
                use super::*;

                const KEY: &str = stringify!($key);

                #[test]
                fn a_number_is_refused_at_the_key() {
                    assert_eq!(refused(&format!("{KEY}: 5")), [format!("/{KEY}")]);
                }

                #[test]
                fn an_empty_string_is_refused() {
                    assert_eq!(refused(&format!("{KEY}: \"\"")), [format!("/{KEY}")]);
                }

                #[test]
                fn a_duration_string_is_the_harness_parsers() {
                    assert!(refused(&format!("{KEY}: 5m")).is_empty());
                    assert!(refused(&format!("{KEY}: banana")).is_empty());
                }

                #[test]
                fn a_held_out_key_is_not_judged() {
                    assert!(judged_except(&format!("{KEY}: 5"), KEY).is_none());
                }
            }
        )*};
    }

    keys!(timeout, step_timeout, timeout_warn, step_timeout_warn);

    /// One `#[test]` per frontmatter shape: the problem paths the launch
    /// refuses it with (`[]`: it launches).
    macro_rules! shapes {
        ($($name:ident: $frontmatter:expr => [$($path:expr),*];)*) => {$(
            #[test]
            fn $name() {
                let expected: Vec<String> = vec![$($path.to_string()),*];
                assert_eq!(refused($frontmatter), expected);
            }
        )*};
    }

    mod exit_expressions {
        use super::*;

        shapes! {
            absent: "title: t" => [];
            null: "exit_expressions: null" => [];
            a_list: "exit_expressions: [{ pattern: done }]" => [];
            a_layer: "exit_expressions: { mode: override, rules: [{ pattern: done }] }" => [];
            empty_list: "exit_expressions: []" => [];
            a_number: "exit_expressions: 5" => ["/exit_expressions"];
            a_string: "exit_expressions: done" => ["/exit_expressions"];
            an_empty_string: "exit_expressions: \"\"" => ["/exit_expressions"];
            a_valid_rule_beside_a_number: "exit_expressions: [{ pattern: done }, 5]" => ["/exit_expressions/1"];
            only_a_number: "exit_expressions: [5]" => ["/exit_expressions/0"];
            a_pattern_of_the_wrong_type: "exit_expressions: [{ pattern: 5 }]" => ["/exit_expressions/0/pattern"];
            an_unknown_kind: "exit_expressions: [{ pattern: done, kind: glob }]" => ["/exit_expressions/0/kind"];
            an_unknown_rule_key: "exit_expressions: [{ patern: done }]" => ["/exit_expressions/0"];
        }
    }

    mod mode {
        use super::*;

        shapes! {
            absent: "title: t" => [];
            null: "mode: null" => [];
            append: "mode: append" => [];
            a_boolean: "mode: true" => ["/mode"];
            empty: "mode: \"\"" => ["/mode"];
            unknown: "mode: prepend" => ["/mode"];
            a_list: "mode: [append]" => ["/mode"];
            interpolated: "choice: true\nmode: \"{{ choice }}\"" => ["/mode"];
        }
    }

    mod other_controls {
        use super::*;

        shapes! {
            description_list: "description: [a]" => ["/description"];
            argv_number: "argv: 5" => ["/argv"];
            argv_element: "argv: [a, [b]]" => ["/argv/1"];
            argv_list: "argv: [a, b]" => [];
            guard_settings_number: "guard_settings: 5" => ["/guard_settings"];
            guard_settings_unknown_key: "guard_settings: { repetition: { enabeld: true } }" => ["/guard_settings/repetition"];
            guard_settings_negative: "guard_settings: { volume: { max_lines: -1 } }" => ["/guard_settings/volume/max_lines"];
            max_turns_text: "max_turns: many" => ["/max_turns"];
            content_policy_number: "content_policy: 5" => ["/content_policy"];
            lifecycle_operand: "start:\n  - length: [true]" => ["/start/0/length/0"];
            lifecycle_valid: "start:\n  - say: hello" => [];
            // A text the launch reads leniently converts.
            title_number: "title: 5" => [];
        }

        #[test]
        fn an_ordinary_property_is_the_compositions() {
            assert!(refused("$schema:\n  count: number\ncount: 5").is_empty());
        }

        #[test]
        fn every_refused_control_is_a_launch_control() {
            let prepared = prepare("mode: true\nexit_expressions: 5");
            assert!(is_launch_control(&prepared, "mode"));
            assert!(is_launch_control(&prepared, "exit_expressions"));
            assert!(!is_launch_control(&prepared, "body_text"));
        }
    }
}


#[test]
fn eager_file_refusal_retains_the_validator_problem_in_public_reporting() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\n$schema:\n  review: 'file(eager; required; match(**/*review*.md))'\n  plan: file\n  iteration: number\nreview: missing-review.md\nplan: plan-1.md\niteration: 1\n---\nImplement {{plan}} from {{review}}.\n");
    let context = crate::test_support::context_for(&source.resolved_path);
    let review = dir.path().join("missing-review.md");
    fs::write(&review, "Review.\n").unwrap();
    assert!(prepare_direct_with_schema(&source, PrepareOptions::new(context.clone())).is_ok());
    fs::remove_file(&review).unwrap();
    let error = prepare_direct_with_schema(&source, PrepareOptions::new(context)).unwrap_err();
    let CompositionError::SchemaValidation { violations, .. } = error.presented() else {
        panic!("expected the typed schema verdict: {error:?}");
    };
    assert!(!violations.is_empty(), "the validator problems were lost: {error:?}");
    assert!(violations.iter().any(|problem| problem.file_reference.is_some()), "the typed file refusal was lost: {error:?}");
    let records = crate::composition::report_diagnostics::failure_diagnostics(&error, &crate::composition::report_diagnostics::ReportContext::default());
    let event = records[0].user_event().expect("the typed problem is classified");
    assert_eq!(event.facts().classification.as_str(), "parameters/missing-file", "{error:?}; {records:?}");
    assert_eq!(event.facts().detail()["property"], "/review");
}

/// A problem at `property` with the wording `message` and nothing typed.
fn worded_problem(property: &str, message: &str) -> ValidationProblem {
    let mut problem = simplified_schema::yaml_documents::locating_problem(&[property.to_string()]);
    problem.message = message.to_string();
    problem
}

fn no_match(raw: &str) -> Option<simplified_schema::FileReferenceDiagnostic> {
    Some(simplified_schema::FileReferenceDiagnostic::NoMatch { raw: raw.to_string(), resolved_from: None })
}

/// The unresolved-file-reference signal follows the problem's typed
/// `NoMatch` failure: a reworded message still qualifies, and the no-match
/// sentence without the typed failure does not.
#[test]
fn an_unresolved_file_reference_is_classified_by_its_typed_no_match_never_by_wording() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\n$schema:\n  spec: 'file(required;match(**/*spec*.md);eager)'\n---\nbody\n");
    let instance = serde_json::json!({ "spec": "everywhere" });
    let effective = load_effective_schema(
        &source,
        Some(&instance),
        None,
        &crate::test_support::context(),
        &Default::default(),
        &crate::composition::TriggerFindings::default(),
        None,
    )
    .unwrap()
    .expect("the document declares a schema");
    let classify =
        |problem: ValidationProblem| classify::classify_unresolved_file_reference(&source.resolved_path, &[problem], Some(&effective), &instance);

    let mut typed = worded_problem("spec", "the reference names nothing");
    typed.file_reference = no_match("everywhere");
    assert!(
        matches!(classify(typed), Some(CompositionError::UnresolvedFileReference { property, .. }) if property == "spec"),
        "a typed no-match qualifies whatever its message says"
    );

    let worded = worded_problem("spec", "no existing file matched reference `everywhere`");
    assert!(classify(worded).is_none(), "the sentence alone is no file-reference verdict");
}

/// A caller value's late no-match verdict is rebased by the typed failure
/// and its raw value: the message is never searched for either.
#[test]
fn a_caller_no_match_is_rebased_by_its_typed_failure_never_by_wording() {
    let origin = crate::test_support::context();
    let records: darkmatter::markdown::compose::CallerInputRecords = [(
        "spec".to_string(),
        darkmatter::markdown::compose::CallerInputRecord::new(serde_json::json!(["./absent-one.md", "./absent-two.md"]), origin.clone()),
    )]
    .into();
    let rebased = |problem: ValidationProblem| {
        let mut problems = [problem];
        supplied::rebase_caller_file_problems(&mut problems, &records);
        let [problem] = problems;
        problem.message
    };

    let mut typed = worded_problem("spec", "the reference names nothing");
    typed.file_reference = no_match("./absent-two.md");
    let message = rebased(typed);
    assert!(message.contains("`./absent-two.md`"), "the typed raw value selects the supplied value: {message}");
    assert!(message.contains(&origin.cwd().display().to_string()), "rebased on the caller's directory: {message}");

    let worded = "no existing file matched reference `./absent-two.md` while resolving from `/elsewhere`";
    assert_eq!(rebased(worded_problem("spec", worded)), worded, "the sentence alone rebases nothing");

    let mut foreign = worded_problem("spec", worded);
    foreign.file_reference = no_match("./not-supplied.md");
    assert_eq!(rebased(foreign), worded, "a failure about a value the caller did not supply is left alone");
}

/// Without the judged instance, a required property's null verdict is the
/// validator's typed `NullValue` evidence, not its `null is not of type`
/// sentence.
#[test]
fn a_null_required_value_is_promoted_by_typed_evidence_never_by_wording() {
    let dir = TempDir::new().unwrap();
    let source = make_source(&dir, "---\n$schema:\n  design: 'string(required)'\n---\nbody\n");
    let effective = load_effective_schema(
        &source,
        None,
        None,
        &crate::test_support::context(),
        &Default::default(),
        &crate::composition::TriggerFindings::default(),
        None,
    )
    .unwrap()
    .expect("the document declares a schema");
    let promoted = |problem: ValidationProblem| {
        let mut categorized = classify::categorize_problems(&[problem], Some(&effective), None);
        assert_eq!(categorized.invalid_required.len(), 1, "a wrong-type required value");
        classify::promote_null_required_to_missing(&mut categorized, Some(&effective), None);
        categorized.invalid_required.is_empty()
    };

    let mut typed = worded_problem("design", "the value is the wrong type");
    typed.code = simplified_schema::ValidationProblemCode::TypeMismatch;
    typed.evidence = Some(simplified_schema::ValidationEvidence::NullValue);
    assert!(promoted(typed), "typed null evidence promotes whatever the message says");

    let mut worded = worded_problem("design", "null is not of type \"string\"");
    worded.code = simplified_schema::ValidationProblemCode::TypeMismatch;
    assert!(!promoted(worded), "the validator's sentence alone promotes nothing");
}

const CLOSED_SETTINGS: &str = "  settings:\n    $constraints: {closed: true}\n    keep: string\n";
const REMOVED_LEGACY: &str = "  settings:\n    legacy: 'removed(use keep instead)'\n";

/// What a drop keeps: the discarded property, where it came from and when,
/// and the validator's operands for the member that failed inside it.
type DropFacts = (String, DroppedOptionalSource, DroppedOptionalStage, simplified_schema::ValidationProblemCode, Option<String>, Vec<String>, Option<String>, Option<String>);

fn drop_facts(drops: &[DroppedOptional]) -> Vec<DropFacts> {
    drops.iter().map(|drop| (
        drop.property.clone(), drop.source, drop.stage, drop.code, drop.pointer.clone(),
        drop.offending_properties.clone(), drop.suggestion.clone(), drop.replacement.clone(),
    )).collect()
}

fn unknown_child(source: DroppedOptionalSource, stage: DroppedOptionalStage) -> Vec<DropFacts> {
    vec![("settings".into(), source, stage, simplified_schema::ValidationProblemCode::UnknownKey,
        Some("/settings/keeep".into()), vec!["keeep".into()], Some("keep".into()), None)]
}

fn removed_child(source: DroppedOptionalSource, stage: DroppedOptionalStage) -> Vec<DropFacts> {
    vec![("settings".into(), source, stage, simplified_schema::ValidationProblemCode::RemovedKey,
        Some("/settings/legacy".into()), vec!["legacy".into()], None, Some("use keep instead".into()))]
}

fn schema_document(schema: &str, values: &str) -> String {
    format!("---\n$schema:\n{schema}{values}---\nbody\n")
}

/// A drop's `property` stays the discarded top-level value while the key
/// that failed inside it, its suggestion, and the schema's replacement
/// survive, wherever the document's own value is dropped.
#[test]
fn an_authored_drop_keeps_the_nested_key_that_failed() {
    use DroppedOptionalSource::Frontmatter;
    for (schema, values, expected) in [
        (CLOSED_SETTINGS, "settings:\n  keeep: x\n", unknown_child as fn(_, _) -> Vec<DropFacts>),
        (REMOVED_LEGACY, "settings:\n  legacy: x\n", removed_child),
    ] {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &schema_document(schema, values));
        let pre = pre_validate_schema(&source, None, None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap();
        assert_eq!(drop_facts(&pre.dropped_optionals), expected(Frontmatter, DroppedOptionalStage::PreValidation));
        let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
        assert_eq!(drop_facts(&prepared.dropped_optionals), expected(Frontmatter, DroppedOptionalStage::Composition));
        assert!(!prepared.effective_frontmatter.as_object().unwrap().contains_key("settings"));
    }
}

/// A value only composition can judge is dropped there with the same facts.
#[test]
fn a_composed_drop_keeps_the_nested_key_that_failed() {
    for (schema, values, expected) in [
        (CLOSED_SETTINGS, "settings:\n  keeep: \"{{ upper('x') }}\"\n", unknown_child as fn(_, _) -> Vec<DropFacts>),
        (REMOVED_LEGACY, "settings:\n  legacy: \"{{ upper('x') }}\"\n", removed_child),
    ] {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &schema_document(schema, values));
        let prepared = prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap();
        assert_eq!(drop_facts(&prepared.dropped_optionals), expected(DroppedOptionalSource::Frontmatter, DroppedOptionalStage::Composition));
    }
}

/// A caller's value is dropped as the caller's, before and during composition.
#[test]
fn an_override_drop_keeps_the_nested_key_that_failed() {
    use DroppedOptionalSource::Override;
    for (schema, value, expected) in [
        (CLOSED_SETTINGS, serde_json::json!({"settings": {"keeep": "x"}}), unknown_child as fn(_, _) -> Vec<DropFacts>),
        (REMOVED_LEGACY, serde_json::json!({"settings": {"legacy": "x"}}), removed_child),
    ] {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &schema_document(schema, ""));
        let pre = pre_validate_schema(&source, Some(&value), None, &crate::test_support::context(), &crate::composition::TriggerFindings::default()).unwrap();
        assert_eq!(drop_facts(&pre.dropped_optionals), expected(Override, DroppedOptionalStage::PreValidation));
        let options = PrepareOptions { set_overrides: Some(value), ..PrepareOptions::new(crate::test_support::context()) };
        let prepared = prepare_direct_with_schema(&source, options).unwrap();
        assert_eq!(drop_facts(&prepared.dropped_optionals), expected(Override, DroppedOptionalStage::Composition));
    }
}

/// Every drop site builds its record through `dropped_optional`. The final
/// post-shell site is driven here directly: a shell command produces a
/// value, never a key, so no document reaches it with a key problem.
#[test]
fn the_shared_drop_record_keeps_a_key_problems_operands_at_the_last_stage() {
    use simplified_schema::{ValidationEvidence, ValidationProblemCode};
    // Shaped as the validator shapes it: the path is the object that owns the key.
    let key_problem = |path: &[&str], code, key: &str| {
        let mut problem = simplified_schema::yaml_documents::locating_problem(&path.iter().map(|segment| segment.to_string()).collect::<Vec<_>>());
        problem.code = code;
        problem.offending_property = Some(key.to_string());
        problem.offending_properties = vec![key.to_string()];
        problem
    };
    let record = |problem: &ValidationProblem| drop_facts(&[dropped_optional(
        "settings".into(), DroppedOptionalSource::Composed, DroppedOptionalStage::PostShellExpansion, problem,
    )]);

    let mut unknown = key_problem(&["settings"], ValidationProblemCode::UnknownKey, "keeep");
    unknown.evidence = Some(ValidationEvidence::NearMissKey { candidate: "keep".into() });
    unknown.hint = Some("did you mean `keep`?".into());
    assert_eq!(record(&unknown), unknown_child(DroppedOptionalSource::Composed, DroppedOptionalStage::PostShellExpansion),
        "the validator's advice sentence is not a replacement");

    let mut removed = key_problem(&["settings"], ValidationProblemCode::RemovedKey, "legacy");
    removed.hint = Some("use keep instead".into());
    assert_eq!(record(&removed), removed_child(DroppedOptionalSource::Composed, DroppedOptionalStage::PostShellExpansion));

    let mut missing = simplified_schema::yaml_documents::locating_problem(&["settings".to_string()]);
    missing.code = ValidationProblemCode::MissingRequired;
    missing.property = Some("keep".into());
    let mut refused = simplified_schema::yaml_documents::locating_problem(&["config".to_string(), "size".to_string()]);
    refused.code = ValidationProblemCode::TypeMismatch;
    let mut whole = simplified_schema::yaml_documents::locating_problem(&["count".to_string()]);
    whole.code = ValidationProblemCode::TypeMismatch;
    for (problem, pointer) in [
        (&key_problem(&["settings", "inner"], ValidationProblemCode::UnknownKey, "keeep"), Some("/settings/inner/keeep")),
        (&key_problem(&["settings"], ValidationProblemCode::UnknownKey, "a/b~c"), Some("/settings/a~1b~0c")),
        (&missing, Some("/settings/keep")),
        (&refused, Some("/config/size")),
        (&whole, None),
    ] {
        assert_eq!(drop_pointer(problem).as_deref(), pointer, "{problem:?}");
    }
}

/// The pointer of a key problem is the key, at any depth; a required key an
/// optional object lacks is named the same way; a valid object is kept.
#[test]
fn a_drop_points_at_the_key_a_key_problem_names() {
    let pointers = |schema: &str, values: &str| -> Vec<(String, simplified_schema::ValidationProblemCode, Option<String>)> {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &schema_document(schema, values));
        prepare_direct_with_schema(&source, PrepareOptions::new(crate::test_support::context())).unwrap()
            .dropped_optionals.into_iter().map(|drop| (drop.property, drop.code, drop.pointer)).collect()
    };
    use simplified_schema::ValidationProblemCode::{InvalidFileReference, MissingRequired, UnknownKey};
    assert_eq!(
        pointers("  settings:\n    inner:\n      $constraints: {closed: true}\n      keep: string\n", "settings:\n  inner:\n    keeep: x\n"),
        [("settings".to_string(), UnknownKey, Some("/settings/inner/keeep".to_string()))],
    );
    assert_eq!(
        pointers("  settings: '{ keep: string(required; eager) }'\n", "settings: {}\n"),
        [("settings".to_string(), MissingRequired, Some("/settings/keep".to_string()))],
    );
    assert_eq!(
        pointers("  settings:\n    source: file\n", "settings:\n  source: 'https://x y'\n"),
        [("settings".to_string(), InvalidFileReference, Some("/settings/source".to_string()))],
    );
    assert_eq!(pointers(CLOSED_SETTINGS, "settings:\n  keep: x\n"), []);
}

/// Launch placeholders follow the winning value's origin, not the presence of
/// the key in a caller's state (R1-F3).
mod placeholder_origin {
    use super::*;
    use crate::composition::{InheritedInputs, LayeredOverrides, TriggerFindings};

    fn inherited(owner: serde_json::Value) -> InheritedInputs {
        InheritedInputs {
            values: std::sync::Arc::new(serde_json::Map::from_iter([("owner".to_string(), owner)])),
            sources: std::sync::Arc::default(),
            files: std::sync::Arc::default(),
        }
    }

    fn pre_validate(owner: &str, held: Option<serde_json::Value>) -> Result<PreValidatedSchema, CompositionError> {
        let dir = TempDir::new().unwrap();
        let source = make_source(&dir, &format!("---\n$schema:\n  owner: string(required)\nowner: {owner}\n---\nbody\n"));
        let held = held.map(inherited);
        pre_validate_layered_for_mode(
            &source,
            &LayeredOverrides::default(),
            held.as_ref(),
            None,
            &crate::test_support::context(),
            SchemaUse::Prompt,
            &TriggerFindings::default(),
            None,
        )
    }

    #[test]
    fn a_document_expression_over_inherited_state_is_left_to_composition() {
        for held in [serde_json::json!("parent"), serde_json::Value::Null] {
            pre_validate("\"{{ null }}\"", Some(held.clone())).unwrap_or_else(|error| panic!("{held}: {error:?}"));
        }
    }

    #[test]
    fn inherited_state_beneath_a_literal_null_takes_its_place() {
        pre_validate("null", Some(serde_json::json!("parent"))).expect("composition takes the parent's string");
    }

    #[test]
    fn an_inherited_null_over_a_literal_null_keeps_its_type_check() {
        let error = pre_validate("null", Some(serde_json::Value::Null)).expect_err("the caller's null is judged");
        assert!(
            matches!(&error, CompositionError::SchemaValidation { problems, .. } if problems == &["/owner"]),
            "{error:?}"
        );
    }

    #[test]
    fn a_literal_null_with_no_caller_is_a_placeholder() {
        pre_validate("null", None).expect("the document's own placeholder");
    }

    /// The dry run's authored launch verdict reads the same classifier.
    #[test]
    fn the_authored_launch_verdict_follows_the_winning_layer() {
        let refusal = |owner: &str, held: Option<serde_json::Value>| {
            let dir = TempDir::new().unwrap();
            let source = make_source(&dir, &format!("---\n$schema:\n  owner: string(required)\nowner: {owner}\n---\nbody\n"));
            let mut options = PrepareOptions::new(crate::test_support::context());
            options.inherited = held.map(inherited);
            authored_launch_hint_refusal(&source, &options, SchemaUse::Prompt, "owner").expect("the schema prepares")
        };

        assert!(refusal("null", None).is_none(), "the document's placeholder");
        assert!(refusal("\"{{ null }}\"", Some(serde_json::json!("parent"))).is_none(), "the document's expression wins");
        assert!(refusal("null", Some(serde_json::json!("parent"))).is_none(), "composition takes the parent's string");
        assert!(refusal("null", Some(serde_json::Value::Null)).is_some(), "the caller's null is judged");
    }

    #[test]
    fn the_owned_keys_follow_the_winning_layer() {
        let authored = serde_json::Map::from_iter([
            ("expression".to_string(), serde_json::json!("{{ null }}")),
            ("literal".to_string(), serde_json::Value::Null),
            ("alone".to_string(), serde_json::Value::Null),
            ("set".to_string(), serde_json::Value::Null),
        ]);
        let held = InheritedInputs {
            values: std::sync::Arc::new(serde_json::Map::from_iter([
                ("expression".to_string(), serde_json::json!("parent")),
                ("literal".to_string(), serde_json::Value::Null),
            ])),
            sources: std::sync::Arc::default(),
            files: std::sync::Arc::default(),
        };
        let supplied = std::collections::BTreeSet::from(["set".to_string()]);

        let owned = document_owned_keys(&authored, &supplied, Some(&held));

        assert_eq!(owned, std::collections::BTreeSet::from(["alone".to_string(), "expression".to_string()]));
    }
}
