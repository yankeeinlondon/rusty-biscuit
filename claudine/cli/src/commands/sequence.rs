//! Top-level `claudine sequence <file>` command.

use std::io::IsTerminal;

use clap::Args;
use claudine::composition::{
    self, CompositionError, MarkdownLoadCause, ResolvedCompositionSource, SequenceExecutionOptions,
    SequenceShellCause, parse_interactive_hint,
};
use color_eyre::eyre::Result;
use tracing::info_span;

use super::compose::SharedComposeArgs;
use super::schema_interactive::emit_dropped_optional_warnings;

/// Run a Markdown state sequence or a sequence of tasks in a data file.
///
/// Positional tokens are one file reference plus optional `key=value` setters
/// in any order. Inline setters override `--set` on overlapping keys; reserved
/// per-step overlay keys still win over both.
#[derive(Debug, Clone, Args)]
#[command(after_help = super::compose::composition_help_footer!("sequence", "sequence.md"))]
pub struct SequenceArgs {
    #[command(flatten)]
    pub shared: SharedComposeArgs,

    /// One required file reference, then optional `key=value` setters
    /// (overriding `--set`) and arguments for the provider.
    #[arg(value_name = "ARG", num_args = 1.., required = true)]
    pub args: Vec<String>,

}

/// Entry point for `claudine sequence`; returns the process exit code.
///
/// Errors returned here bubble up to the top-level walker in `main.rs`,
/// which renders darkmatter `BlockError` reports for typed Markdown
/// failures and falls back to `color_eyre` otherwise.
pub fn run_sequence(
    args: SequenceArgs,
    verbose: u8,
    startup_timings: Option<crate::perf::StartupTimings>,
) -> Result<i32> {
    let _prep = super::prep_target::install_for(&args.shared, verbose);
    run_sequence_inner(
        args,
        verbose,
        startup_timings,
        crate::request::snapshot(),
        crate::request::document_environment_source(),
    )
}

/// Run `file` as a sequence invocation of its own, in this process: a
/// lifecycle `prep` target.
pub(crate) fn run_sequence_target(shared: SharedComposeArgs, file: String, verbose: u8) -> Result<i32> {
    run_sequence_inner(
        SequenceArgs { shared, args: vec![file] },
        verbose,
        None,
        crate::request::snapshot(),
        crate::request::document_environment_source(),
    )
}

#[allow(clippy::result_large_err)]
fn reject_sequence_interactive(
    source: &claudine::composition::ResolvedCompositionSource,
) -> std::result::Result<(), CompositionError> {
    if let Some(Some(true)) = source
        .markdown
        .frontmatter()
        .as_map()
        .get("interactive")
        .map(parse_interactive_hint)
        .transpose()?
    {
        return Err(CompositionError::SequenceInteractiveRejected {
            path: source.resolved_path.clone(),
            site: Box::new(claudine::composition::SequenceSite::at(&source.resolved_path, "interactive")),
        });
    }
    Ok(())
}

/// The resolved sequence and its retained whole-file YAML parse, if any.
#[derive(Debug)]
pub(crate) struct SequenceSource {
    pub(crate) document: ResolvedCompositionSource,
    pub(crate) yaml: Option<std::sync::Arc<biscuit_file::serde_yaml_ng::Value>>,
}

/// Resolve once, then load Markdown or project a supported data root onto a
/// bodyless document. Keep the authored text for diagnostics.
#[allow(clippy::result_large_err)]
pub(crate) fn resolve_sequence_source(
    file_ref: &str,
    context: &biscuit_file::FileResolutionContext,
) -> Result<SequenceSource, CompositionError> {
    let resolved_path = composition::resolve_source_path(file_ref, context)?;
    match composition::classify_document(&resolved_path, None) {
        Some(composition::DocumentClass::DataSequence) => {}
        Some(_) => return composition::load_markdown_source(file_ref, resolved_path)
            .map(|document| SequenceSource { document, yaml: None }),
        None => return Err(CompositionError::NotMarkdown(biscuit_file::to_forward_slash_string(&resolved_path))),
    }
    let original_text = composition::read_local_text(&resolved_path).map_err(|source| CompositionError::MarkdownLoad {
        path: resolved_path.clone(),
        source: MarkdownLoadCause::Read(source),
    })?;
    let (markdown, yaml) = composition::load_sequence_data_from_text(&resolved_path, &original_text)?;
    Ok(SequenceSource {
        document: ResolvedCompositionSource {
            original_ref: file_ref.to_string(), resolved_path, original_text, markdown,
        },
        yaml: yaml.map(|yaml| std::sync::Arc::new(yaml.value().clone())),
    })
}

/// Report that a dynamic source resolved to no steps.
///
/// This is the success path, so it is a notice rather than a warning — but it
/// goes to stderr like every other status line, leaving stdout clean for the
/// (empty) run.
pub(crate) fn emit_empty_sequence_notice(path: &std::path::Path) {
    use biscuit_terminal::prelude::TerminalRenderable;

    crate::log::message(
        &biscuit_terminal::components::prose::Prose::new(format!(
            "<dim>sequence</dim> <bold>{}</bold> resolved to <bold>0 steps</bold>; \
             nothing to run.",
            biscuit_file::to_forward_slash_string(path)
        ))
        .render(&crate::log::terminal()),
    );
}

/// Approve and execute one `$( … )` sequence source, returning its stdout.
///
/// The command is validated and approved through the same harness gate as
/// every other composition shell command, so a sequence source can never reach
/// a shell the user has not cleared.
#[allow(clippy::result_large_err)]
pub(crate) fn expand_shell_source(
    command: &str,
    source_file: &std::path::Path,
    options: &claudine::harness::ShellApprovalOptions,
) -> std::result::Result<String, CompositionError> {
    let approved = claudine::harness::shell::validate_and_approve_command(command, options).map_err(|e| {
        // Once the sequence's approval window closed, a command its recorded
        // approvals lack is a late command, not a missing prompt.
        if options.closed_approvals.is_some()
            && matches!(e, claudine::harness::HarnessError::ShellApprovalUnavailable { .. })
        {
            return CompositionError::SequenceShellResolution {
                command: command.to_string(),
                task: "sequence source".into(),
                approval_closed: true,
                message: "introduced an unapproved command after sequence approval closed".into(),
                source: None,
                site: Box::new(claudine::composition::SequenceSite::at(source_file, "sequence")),
            };
        }
        // A refusal pre-flight would make speaks with pre-flight's identity
        // (`composition.shell_approval` and its `reason`), not the gate's.
        let source = match claudine::composition::preflight::shell_approval_refusal(
            &e,
            command,
            source_file,
            0,
            Some("sequence".to_string()),
            options,
        ) {
            Some(refusal) => SequenceShellCause::Refused { refusal: Box::new(refusal), harness: e },
            None => SequenceShellCause::Approval(e),
        };
        CompositionError::SequenceShellFailed {
            command: command.to_string(),
            site: Box::new(claudine::composition::SequenceSite::unlocated()),
            source,
        }
    })?;

    let mut child = claudine::child_environment::command(&approved.executable).map_err(|e| {
        CompositionError::SequenceShellFailed {
            command: command.to_string(),
            site: Box::new(claudine::composition::SequenceSite::unlocated()),
            source: SequenceShellCause::Spawn(std::io::Error::other(e)),
        }
    })?;
    child.args(&approved.args);
    if let Some(directory) = source_file.parent() {
        child.current_dir(directory);
    }
    let output = child
        .output()
        .map_err(|e| CompositionError::SequenceShellFailed {
            command: command.to_string(),
            site: Box::new(claudine::composition::SequenceSite::unlocated()),
            source: SequenceShellCause::Spawn(e),
        })?;

    if !output.status.success() {
        return Err(CompositionError::SequenceShellFailed {
            command: command.to_string(),
            site: Box::new(claudine::composition::SequenceSite::unlocated()),
            source: SequenceShellCause::Exited {
                status: output.status.to_string(),
                stderr: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            },
        });
    }

    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

// The shell-source runner returns `CompositionError` by value to satisfy the
// library's runner signature; that enum is intentionally large and is boxed at
// the reporting boundary, not here.
//
// `request` is the launch document's snapshot; `documents` is where each step,
// group leg, and `proxy` target captures its own environment.
#[allow(clippy::result_large_err)]
fn run_sequence_inner(
    args: SequenceArgs,
    verbose: u8,
    startup_timings: Option<crate::perf::StartupTimings>,
    request: &darkmatter::markdown::compose::RequestSnapshot,
    documents: claudine::invocation_context::EnvironmentSource,
) -> Result<i32> {
    let SequenceArgs {
        mut shared,
        args,
    } = args;

    if let Some(ref raw) = shared.timeout {
        crate::commands::compose::parse_duration_flag(raw, "--timeout", false)?;
    }
    shared.step_timeout_secs()?;
    shared.stall_timeout_secs()?;

    // The clap positionals hold the file and any setters before it; the
    // arguments after the file are owned once the file is read, below.
    let file = super::compose::parse_composition_positionals(&args)?.file_ref
        .ok_or(super::compose::CallerSetterError::MissingFile)?;
    let _interrupt_guard = super::compose::interrupt::install_user_interrupt_guard(&file);
    let stderr_is_tty = std::io::stderr().is_terminal()
        || std::env::var_os("FORCE_COLOR").is_some();

    // One TTS pre-warm worker for the whole sequence, shared by every step and
    // task; dropping it on return cancels unfinished preparation.
    let prewarm = claudine::composition::lifecycle::prewarm::PrewarmWorker::deferred(false);
    let invocation = crate::request::with_darkmatter_config(claudine::invocation_context::InvocationContext::capture(request)?)
        .with_environment_source(documents)
        .with_prewarm(prewarm.handle());
    // Dropped on every return, so a skipped schema trigger recorded before a
    // failure is shown ahead of the error `main` renders.
    let _trigger_warnings =
        super::compose::TriggerWarningDrain::new(invocation.trigger_findings(), shared.silent);
    let file_resolution_context = invocation.launch_file_resolution_context().clone();
    let SequenceSource { document: mut source, yaml } = match resolve_sequence_source(&file, &file_resolution_context) {
        Ok(source) => source,
        Err(no_match @ CompositionError::FileReferenceNoMatch { .. }) => {
            match crate::completion::operation_file::recover_operation_file(&file, no_match) {
                crate::completion::operation_file::OperationFileRecovery::AttemptAutocomplete => {
                    let selected = crate::completion::operation_file::autocomplete_operation_file(
                        &file,
                        crate::completion::scopes::ComposeMode::Sequence,
                    )?;
                    resolve_sequence_source(&selected, &file_resolution_context).map_err(|e| {
                        composition::enrich_composition_source_load_error_in_context(
                            &selected,
                            e,
                            stderr_is_tty,
                            &file_resolution_context,
                        )
                    })?
                }
                crate::completion::operation_file::OperationFileRecovery::ExplicitNoMatch(err) => {
                    return Err(err.into());
                }
            }
        }
        Err(e) => {
            return Err(
                composition::enrich_composition_source_load_error_in_context(
                    &file,
                    e,
                    stderr_is_tty,
                    &file_resolution_context,
                ).into(),
            );
        }
    };

    // Derive the definitive source bundle from the same owner so a
    // top-level document selected from a different repository keeps that
    // repository's nested references (D2/D10, AC12). Downstream sequence
    // surfaces receive the source-derived file-resolution projection. A
    // `~`/`{{VAR}}` argument can supply its tree root.
    let source_context = invocation.derive_composition_source(&source)?;
    let file_resolution_context = source_context.file_resolution_context().clone();
    // A `kind: group`/`group-catalog`/`task` document is never directly
    // executable — it runs only as (or inside) a sequence task. Catching it
    // here names the construct instead of reporting a missing `sequence:` key.
    // No setter is layered yet, so every property is the document's own.
    composition::reject_non_sequence_kind(&source)
        .map_err(|error| error.locate_sequence_refusal(&source, &Default::default(), stderr_is_tty))?;
    // Owned against the sequence document as authored (its own `$schema` and
    // `agent`); per-step providers never narrow the candidates.
    let owned_tokens = super::compose::ownership::own_caller_arguments(
        &mut shared,
        &source,
        &file_resolution_context,
        Some(invocation.launch_cwd()),
    )?;
    let parsed = super::compose::parse_composition_positionals(&[args, owned_tokens].concat())?;

    reject_sequence_interactive(&source)
        .map_err(|error| error.locate_sequence_refusal(&source, &Default::default(), stderr_is_tty))?;


    let _sequence_span = info_span!(
        "sequence",
        file = %source.resolved_path.display(),
    )
    .entered();

    let projection = super::compose::project_caller_flags(&shared, parsed, &source, true)?;
    projection.apply_to_root(&mut source);
    // A `prep` target's override values are the ones its call captured.
    let set_overrides = match &shared.handed {
        Some(handed) => handed.set_overrides.clone(),
        None => projection.setters.clone(),
    };
    // A setter supplies a value; the sequence's `$state`/`template` are its
    // plan, so a setter (or `--set` key) naming one, or a path under one, is
    // refused before anything reads it.
    if let Some(serde_json::Value::Object(values)) = &set_overrides {
        for key in values.keys() {
            composition::sequence::declarations::reject_declaration_write(key, &source.resolved_path, "a setter")?;
        }
    }
    let mut authored_values: serde_json::Map<String, serde_json::Value> = source.markdown.frontmatter().as_map().iter()
        .map(|(key, value)| (key.clone(), value.clone())).collect();
    if let Some(serde_json::Value::Object(values)) = &set_overrides { authored_values.extend(values.clone()); }
    // The root `loop:` reads as lifecycle verbs below; the sequence grammar
    // judges it (and a root `when:`) first, with the loop parser's messages.
    let document_root: serde_json::Map<String, serde_json::Value> = source.markdown.frontmatter().as_map().iter()
        .map(|(key, value)| (key.clone(), value.clone())).collect();
    // This run stops here, before any report locates the refusal, so the
    // text already read places it at its authored token.
    let supplied = super::compose::prep::layered_keys(set_overrides.as_ref());
    let located = |error: CompositionError| {
        error.locate_loop_refusal(&source, &supplied, stderr_is_tty).locate_sequence_refusal(&source, &supplied, stderr_is_tty)
    };
    composition::sequence::grammar::validate_sequence_root(&document_root, &source.resolved_path).map_err(located)?;
    let authored = serde_json::Value::Object(authored_values);
    let lifecycle = composition::lifecycle::parse_lifecycle_config(&authored, &source.resolved_path).map_err(located)?;
    composition::lifecycle::bindings::reject_removed_sequence_reads(
        &source.resolved_path, composition::lifecycle::bindings::AuthoredDocument {
            frontmatter: &authored, body: source.markdown.content(),
            body_line_offset: source.markdown.frontmatter_line_count(),
        }, set_overrides.as_ref(), Some(&lifecycle),
    )
    .map_err(|error| error.locate_removed_read(&source, &supplied))?;

    let shell_options = super::wrap::build_harness_shell_options(claudine::harness::CapturedPermissions::for_source(
        &invocation,
        source_context.file_resolution_context(),
    ));
    // The runner outlives `source`, which the schema cleanup below consumes.
    let root_as_read = source.clone();
    let shell_runner = |command: &str, source_file: &std::path::Path| {
        expand_shell_source(command, source_file, &shell_options).map_err(|mut error| {
            // A refused command the root's own `sequence` value wrote is
            // placed at that value.
            let written = document_root.get("sequence").and_then(serde_json::Value::as_str)
                .and_then(|value| value.trim().strip_prefix("$(")?.strip_suffix(')'))
                .is_some_and(|inner| inner.trim() == command);
            if written
                && source_file == root_as_read.resolved_path
                && let CompositionError::SequenceShellFailed { site, source: SequenceShellCause::Refused { .. }, .. } = &mut error
            {
                **site = claudine::composition::SequenceSite::at(source_file, "sequence");
                return error.locate_sequence_refusal(&root_as_read, &supplied, stderr_is_tty);
            }
            error
        })
    };

    let admitted = composition::sequence::admit_authored_sequence(&source).map_err(located)?;
    composition::sequence::formal::formal_keys(&document_root, &source.resolved_path).map_err(located)?;
    let sequence_id = composition::sequence::normalize::allocate_sequence_id(&source.resolved_path);

    let caller_input_records =
        super::compose::caller_input_records(
            &shared,
            set_overrides.clone(),
            invocation.launch_file_resolution_context().clone(),
        );

    // Schema-aware doc-level scrub: drop invalid optional values only.
    // Missing required values are not reported here with a single-document
    // `MissingProperties` error: preflight aggregates them across every
    // owning document (`wrap::sequence::prepare_root_plan`) and every root
    // step (`wrap::sequence::run_phase_1c_with_schema`) into one
    // `SequenceMissingProperties` report, or collects them interactively.
    // The top-level source was resolved from launch context above. Capture that
    // directory before `chdir` as stable `file_ref_fallback_dir` diagnostic
    // metadata; document-authored values resolve source-relative, then against
    // the repository, never through launch as another candidate.
    let launch_area_fallback = Some(invocation.launch_cwd().to_path_buf());
    // Keep a refused invocation declaration for the mode decision at the
    // existing preflight boundary, even if a local schema would drop it.
    let refused_prompt = super::compose::authored_prompt(&source).is_err().then(|| source.clone());
    let (authored_source, set_overrides, mut dropped_optionals) =
        composition::drop_invalid_optionals(
            source,
            set_overrides,
            launch_area_fallback.as_deref(),
            &file_resolution_context,
            invocation.trigger_findings(),
        );
    if refused_prompt.is_some() {
        dropped_optionals.retain(|drop| drop.property != "prompt");
    }
    emit_dropped_optional_warnings(&dropped_optionals, &authored_source.resolved_path, Some(&authored_source));
    // Composition reads the document without its `$state`/`template:` and its
    // inline containers' declarations; the plan is filled from the document
    // as authored. Every later re-read sheds them too
    // (`reload_composition_source`).
    let source = composition::without_formal_sequence_keys(&authored_source);
    let root_sequence = super::wrap::sequence::RootSequence {
        sequence_id,
        authored: refused_prompt.unwrap_or(authored_source),
        yaml,
        admitted,
        shell_runner: &shell_runner,
        projection,
    };
    super::compose::emit_trigger_warnings(invocation.trigger_findings(), shared.silent);

    let execution_options = SequenceExecutionOptions { fail_fast_override: None };

    super::wrap::sequence::execute_sequence(
        &source,
        &root_sequence,
        &shared,
        set_overrides,
        caller_input_records,
        execution_options,
        verbose,
        shared.perf,
        startup_timings,
        invocation,
        source_context,
        file_resolution_context,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use darkmatter::markdown::{Frontmatter, Markdown};
    use serde_json::json;
    use std::fs;
    use tempfile::TempDir;

    fn shared_args() -> SharedComposeArgs {
        SharedComposeArgs {
            provider: None,
            claude: false,
            codex: false,
            gemini: false,
            goose: false,
            kimicode: false,
            opencode: false,
            qwen: false,
            kilo: false,
            pi: false,
            antigravity: false,
            exclude: Vec::new(),
            yolo: false,
            interactive: false,
            no_interactive: false,
            include: Vec::new(),
            model: None,
            output: None,
            append_system_prompt: None,
            replace_system_prompt: None,
            timeout: None,
            step_timeout: None,
            stall_timeout: None,
            operation: None,
            sandbox: false,
            repo: false,
            dry_run: false,
            dry_run_shell: false,
            json: false,
            quiet: false,
            silent: true,
            set: None,
            mcp: false,
            mcp_use: Vec::new(),
            strict: false,
            perf: false,
            max_iterations: None,
            on_rate_limit: None,
            caller_arguments: Default::default(),
            handed: None,
            provider_tail: Default::default(),
            provider_tail_notices: Default::default(),
        }
    }

    fn source_with_frontmatter(
        dir: &TempDir,
        frontmatter: &[(&str, serde_json::Value)],
    ) -> claudine::composition::ResolvedCompositionSource {
        let file = dir.path().join("seq.md");
        let mut fm = Frontmatter::new();
        for (key, value) in frontmatter {
            fm.insert(key, value.clone()).unwrap();
        }
        // Provide a minimal sequence so the document is otherwise valid.
        if !frontmatter.iter().any(|(k, _)| *k == "sequence") {
            fm.insert("sequence", json!(["step-1"])).unwrap();
        }
        let md = Markdown::with_frontmatter(fm, "body");
        fs::write(&file, md.as_string()).unwrap();
        claudine::composition::resolve_composition_source(file.to_string_lossy().as_ref(), crate::request::snapshot())
            .unwrap()
    }

    #[test]
    fn sequence_rejects_interactive_true() {
        let dir = TempDir::new().unwrap();
        let source = source_with_frontmatter(&dir, &[("interactive", json!(true))]);
        let err = reject_sequence_interactive(&source)
            .expect_err("interactive: true must be rejected for sequence");
        assert!(
            matches!(err, CompositionError::SequenceInteractiveRejected { .. }),
            "expected SequenceInteractiveRejected, got {err:?}"
        );
    }

    #[test]
    fn sequence_allows_interactive_false_null_and_absent() {
        let dir = TempDir::new().unwrap();
        let cases: Vec<Vec<(&str, serde_json::Value)>> = vec![
            vec![("interactive", json!(false))],
            vec![("interactive", json!(null))],
            vec![],
        ];
        for case in cases {
            let source = source_with_frontmatter(&dir, &case);
            assert!(
                reject_sequence_interactive(&source).is_ok(),
                "sequence should proceed for frontmatter {case:?}"
            );
        }
    }

    #[test]
    fn sequence_rejects_interactive_wrong_type() {
        let dir = TempDir::new().unwrap();
        let source = source_with_frontmatter(&dir, &[("interactive", json!("yes"))]);
        let err = reject_sequence_interactive(&source)
            .expect_err("interactive string must be rejected for sequence");
        assert!(
            matches!(err, CompositionError::InteractiveHintWrongType(_)),
            "expected InteractiveHintWrongType, got {err:?}"
        );
    }

    #[test]
    fn sequence_source_load_error_is_frontmatter_enriched() {
        let dir = TempDir::new().unwrap();
        let file = dir.path().join("malformed.md");
        fs::write(
            &file,
            "----\nsequence:\n  - step.md\ndescription: near-miss fence\n----\n# Body\n",
        )
        .unwrap();

        let args = SequenceArgs {
            shared: shared_args(),
            args: vec![file.to_string_lossy().into_owned()],
        };
        // Launched beside the document: the test process's directory is
        // inside this checkout, whose capture would walk the whole repository.
        let request = crate::request::snapshot().at_request_dir(dir.path());
        let report = run_sequence_inner(
            args,
            0,
            None,
            &request,
            crate::request::document_environment_source(),
        )
        .unwrap_err();
        let err = report
            .downcast::<CompositionError>()
            .expect("report should carry CompositionError");

        match err {
            CompositionError::WithFrontmatter { inner, .. } => {
                assert!(
                    matches!(*inner, CompositionError::FrontmatterParse(_)),
                    "inner error should remain FrontmatterParse"
                );
            }
            other => panic!("expected WithFrontmatter, got: {other:?}"),
        }
    }

    #[test]
    fn markdown_and_yaml_sequence_misses_share_explicit_recovery() {
        use claudine::diagnostics::Diagnostic;

        let dir = TempDir::new().unwrap();
        fs::create_dir_all(dir.path().join(".git")).unwrap();
        let suggestion = dir.path().join("flows/missing-sequence.yaml");
        fs::create_dir_all(suggestion.parent().unwrap()).unwrap();
        fs::write(&suggestion, "kind: sequence\nsequence:\n  - one\n").unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path())
            .with_repository_root(dir.path());

        for reference in ["./docs/missing-sequence.md", "./docs/missing-sequence.yaml"] {
            let no_match = resolve_sequence_source(reference, &context).unwrap_err();
            let recovery = crate::completion::operation_file::recover_operation_file(
                reference,
                no_match,
            );
            let crate::completion::operation_file::OperationFileRecovery::ExplicitNoMatch(err) =
                recovery
            else {
                panic!("explicit sequence reference must not attempt autocomplete");
            };
            let detail = err.detail();
            assert_eq!(detail["reference"], reference);
            assert_eq!(detail["failure"], "no_match");
            assert_eq!(
                detail["base_dir"],
                biscuit_file::to_forward_slash_string(dir.path())
            );
            assert_eq!(detail["candidates"].as_array().unwrap().len(), 1);
            if reference.ends_with(".yaml") {
                assert_eq!(
                    detail["suggestions"],
                    serde_json::json!(["flows/missing-sequence.yaml"])
                );
            } else {
                assert_eq!(detail["suggestions"], serde_json::json!([]));
            }
        }
    }

    /// A closed window's miss names the late command at the `sequence`
    /// value, before any rule, cache, or handler could open it, and runs
    /// nothing.
    #[test]
    fn a_closed_source_runner_refuses_a_command_its_recorded_approvals_lack() {
        let dir = TempDir::new().unwrap();
        let source = dir.path().join("child.md");
        fs::write(&source, "---\nsequence: \"$(git status)\"\n---\n").unwrap();
        let home = dir.path().join("home");
        let mut options = crate::commands::wrap::build_harness_shell_options(
            claudine::harness::CapturedPermissions::of_snapshot(
                &crate::commands::wrap::harness_orch::test_permissions::user_config(&home, &["prefix git"]),
            ),
        );
        let mut recorded = darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals::new();
        recorded.insert_exact("git --version".to_string());
        options.closed_approvals = Some(recorded);

        let error = expand_shell_source("git status", &source, &options).expect_err("a late command");

        match error {
            CompositionError::SequenceShellResolution { command, approval_closed, site, .. } => {
                assert_eq!(command, "git status");
                assert!(approval_closed);
                assert_eq!(*site, claudine::composition::SequenceSite::at(&source, "sequence"));
            }
            other => panic!("expected a closed-window refusal, got {other:?}"),
        }
    }
}
