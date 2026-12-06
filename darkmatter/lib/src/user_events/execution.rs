//! Typed execution verdicts beside compatibility reports and lifecycle state.

use std::error::Error;
use std::path::Path;

use serde_json::{Value, json};

use crate::findings::{Diagnostic, DiagnosticSource};
use crate::lifecycle::context::LifecycleErrorInfo;
use crate::lifecycle::error::LifecycleError;
use crate::lifecycle::executor::{LifecycleRunFailure, ShellRunError};
use crate::markdown::compose::ShellExpansionError;
use crate::markdown::compose::report_diagnostics::document_events;

use super::catalog::EventAttachment;

/// Attach execution facts after the report boundary has placed legacy evidence.
/// Earlier document verdicts always retain authority over their wrappers.
pub fn attach_error(error: &(dyn Error + 'static), records: &mut [Diagnostic]) {
    for record in records {
        if record.event.occurrence().is_some() { continue; }
        let mut current = Some(error);
        while let Some(error) = current {
            if let Some(lifecycle) = error.downcast_ref::<LifecycleError>()
                .or_else(|| error.downcast_ref::<Box<LifecycleError>>().map(AsRef::as_ref))
            {
                lifecycle_error(record, lifecycle);
                break;
            }
            if let Some(shell) = error.downcast_ref::<ShellExpansionError>()
                .or_else(|| error.downcast_ref::<Box<ShellExpansionError>>().map(AsRef::as_ref))
            {
                shell_error(record, shell);
                break;
            }
            if let Some(shell) = error.downcast_ref::<crate::markdown::compose::shell_blocks::ShellBlockError>()
                .or_else(|| error.downcast_ref::<Box<crate::markdown::compose::shell_blocks::ShellBlockError>>().map(AsRef::as_ref))
            {
                use crate::markdown::compose::shell_blocks::ShellBlockError;
                match shell {
                    ShellBlockError::Command { source, .. } => shell_error(record, source),
                    ShellBlockError::Parse { .. } => attach(record, "shell/malformed", json!({"reason": shell.to_string()})),
                    ShellBlockError::Unterminated { opening_text, .. } => attach(record, "directive/unclosed",
                        json!({"reason": "unterminated_block", "directive": "shell-block", "opening": opening_text})),
                }
                break;
            }
            if let Some(editor) = error.downcast_ref::<crate::editor::EditorError>() {
                use crate::editor::EditorError;
                let code = match editor {
                    EditorError::Cancelled { .. } => "session/interrupted",
                    EditorError::Missing { .. } => "system/file/not-readable",
                    EditorError::NoEditorFound | EditorError::ConfiguredEditorMissing { .. }
                    | EditorError::ConfiguredEditorCannotWait { .. } | EditorError::NoMatchingEditor { .. }
                    | EditorError::NonZeroExit { .. } | EditorError::LaunchFailed { .. } | EditorError::Io { .. } => "system/program/launch-failed",
                };
                let mut detail = json!({"reason": editor.to_string(), "operation":"edit"});
                match editor {
                    EditorError::ConfiguredEditorMissing { variable, value }
                    | EditorError::ConfiguredEditorCannotWait { variable, value } => {
                        detail["property"] = (*variable).into(); detail["command"] = value.clone().into();
                    }
                    EditorError::NonZeroExit { code, editor, path } => {
                        detail["exit_code"] = (*code).into(); detail["command"] = editor.clone().into();
                        detail["file"] = biscuit_file::to_forward_slash_string(path).into();
                    }
                    EditorError::LaunchFailed { full_command, .. } => detail["command"] = full_command.clone().into(),
                    EditorError::Io { operation, .. } => detail["operation"] = (*operation).into(),
                    EditorError::Cancelled { path } | EditorError::Missing { path } => {
                        detail["file"] = biscuit_file::to_forward_slash_string(path).into();
                    }
                    EditorError::NoEditorFound | EditorError::NoMatchingEditor { .. } => {}
                }
                attach(record, code, detail);
                break;
            }
            if let Some(config) = error.downcast_ref::<crate::config::load::ConfigError>()
                .or_else(|| error.downcast_ref::<Box<crate::config::load::ConfigError>>().map(AsRef::as_ref))
            {
                config_error(record, config);
                break;
            }
            if let Some(shell) = error.downcast_ref::<ShellRunError>() {
                match shell {
                    // No initialize event is proven here, so this stays on the raisable parent.
                    ShellRunError::BeforePreflight => attach(record, "lifecycle/not-allowed", json!({"reason": "before_preflight", "action": "shell"})),
                    ShellRunError::Value { source } => shell_error(record, source),
                    ShellRunError::Spawn { command, source } => attach(record, "shell/failed", json!({"reason": source.to_string(), "command": command})),
                    ShellRunError::Context { .. } => attach(record, "internal/bug", json!({"reason": shell.to_string()})),
                    ShellRunError::Target { program, .. } => attach(record, "shell/malformed", json!({"reason": shell.to_string(), "command": program})),
                }
                break;
            }
            if let Some(expression) = error.downcast_ref::<crate::lifecycle::error::LifecycleExprError>() {
                match expression {
                    crate::lifecycle::error::LifecycleExprError::Prose(_) => { attach(record, "lifecycle/invalid-value", json!({"reason": expression.to_string()})); break; }
                    crate::lifecycle::error::LifecycleExprError::Context(_) => { attach(record, "internal/bug", json!({"reason": expression.to_string()})); break; }
                    crate::lifecycle::error::LifecycleExprError::Evaluate(_) | crate::lifecycle::error::LifecycleExprError::Compose(_) => {}
                }
            }
            if let Some(effect) = error.downcast_ref::<crate::effects::EffectError>() {
                use crate::effects::EffectError;
                if let EffectError::Markdown { path, source } = effect {
                    record.source.get_or_insert_with(|| DiagnosticSource::file_only(Some(path.clone())));
                    current = Some(source.as_ref());
                    continue;
                }
                effect_error(record, effect);
                break;
            }
            if let Some(edit) = error.downcast_ref::<crate::editor::EditError>()
                .or_else(|| error.downcast_ref::<Box<crate::editor::EditError>>().map(AsRef::as_ref))
            {
                use crate::editor::EditError;
                match edit {
                    EditError::Io { operation, path, source } => {
                        let code = match *operation {
                            "create" => "system/file/not-writable",
                            "inspect" | "resolve" => "system/file/not-readable",
                            _ => "system/file/not-allowed",
                        };
                        attach_file_io(record, code, operation, path, source);
                        break;
                    }
                    EditError::Containment(effect) => {
                        effect_error(record, effect);
                        break;
                    }
                    EditError::Editor(editor) => {
                        current = Some(editor);
                        continue;
                    }
                    _ => {}
                }
            }
            if let Some(markdown) = error.downcast_ref::<crate::markdown::MarkdownError>()
                .or_else(|| error.downcast_ref::<Box<crate::markdown::MarkdownError>>().map(AsRef::as_ref))
            {
                use crate::markdown::MarkdownError;
                match markdown.without_iteration() {
                    MarkdownError::CtxMerge(crate::markdown::compose::context::merge::CtxMergeError::InvalidUserCtx { kind }) => {
                        attach(record, "parameters/invalid-type", json!({"reason": "invalid_user_ctx", "property": "ctx", "actual_type": kind, "expected_type": "object"}));
                        break;
                    }
                    // The stored-hash reader's own wording is the quotation:
                    // it names the component that failed to parse.
                    MarkdownError::MalformedStoredHash { property, reason } => {
                        attach(record, "parameters/invalid-value", json!({"reason": "malformed_stored_hash", "property": property, "validator_message": reason}));
                        break;
                    }
                    MarkdownError::DeferredKeyRead { property, dependency } => {
                        attach(record, "expression/not-allowed", json!({"reason": "deferred_key_read", "property": property, "name": dependency}));
                        break;
                    }
                    MarkdownError::NonPortableLink { reference, resolved } => {
                        attach(record, "link/malformed", json!({"reason": "non_portable_link", "reference": reference, "file": biscuit_file::to_forward_slash_string(resolved)}));
                        break;
                    }
                    MarkdownError::FileLinksTree { source, .. } => {
                        use biscuit_terminal::components::filesystem::FileSystemError;
                        let code = match source.as_ref() {
                            FileSystemError::PathNotFound { .. } => "transclude/missing-file",
                            FileSystemError::NotADirectory { .. } | FileSystemError::Ignore(_) => "directive/invalid-option",
                            FileSystemError::PermissionDenied { .. } | FileSystemError::IoError(_) => "system/file/not-readable",
                        };
                        // The missing directory's own verdict; other codes keep
                        // their family's current detail until it migrates.
                        let detail = match source.as_ref() {
                            FileSystemError::PathNotFound { path } => {
                                json!({"reason": "path_not_found", "directive": "file-links", "reference": biscuit_file::to_forward_slash_string(path)})
                            }
                            FileSystemError::NotADirectory { path } => json!({"reason": "not_a_directory", "directive": "file-links",
                                "option": "dir", "reference": biscuit_file::to_forward_slash_string(path)}),
                            // The ignore-file reader's words are external to Darkmatter.
                            FileSystemError::Ignore(error) => json!({"reason": "ignore_rules", "directive": "file-links",
                                "parser_message": error.to_string()}),
                            _ => json!({"reason": markdown.to_string(), "directive": "file-links", "operation": "read"}),
                        };
                        attach(record, code, detail);
                        break;
                    }
                    MarkdownError::FileLoad(_) => {
                        attach(record, "system/file/not-readable", json!({"reason": markdown.to_string(), "operation": "read"}));
                        break;
                    }
                    MarkdownError::UrlFetch(error) => {
                        let mut detail = json!({"reason": error.to_string(), "operation": "fetch"});
                        let code = request_failure(error, &mut detail);
                        attach(record, code, detail);
                        break;
                    }
                    MarkdownError::RenderTree(error) => {
                        let code = match error {
                            renderable::tree::RenderError::InvalidTree { .. } => "internal/bug",
                            renderable::tree::RenderError::Unsupported { .. } | renderable::tree::RenderError::LossyRejected { .. }
                            | renderable::tree::RenderError::FeatureResolution(_) => "output/invalid-value",
                        };
                        attach(record, code, json!({"reason": markdown.to_string()}));
                        break;
                    }
                    MarkdownError::Serialization(_) | MarkdownError::Transform(_) => {
                        attach(record, "internal/bug", json!({"reason": markdown.to_string()}));
                        break;
                    }
                    _ => {}
                }
            }
            current = error.source();
        }
    }
}

fn attach_file_io(record: &mut Diagnostic, code: &str, operation: &str, path: &Path, source: &std::io::Error) {
    record.source.get_or_insert_with(|| DiagnosticSource::file_only(Some(path.to_path_buf())));
    attach(record, code, json!({
        "reason": record.message, "operation": operation,
        "file": biscuit_file::to_forward_slash_string(path), "failure": format!("{:?}", source.kind()),
    }));
}

fn effect_error(record: &mut Diagnostic, error: &crate::effects::EffectError) {
    use crate::effects::EffectError;
    let mut detail = json!({"reason": error.to_string()});
    let code = match error {
        EffectError::InvalidFilePath(path) => {
            detail = json!({"reason": "effect_invalid_file_path", "reference": path});
            "parameters/malformed-path"
        }
        EffectError::InvalidKey(key) => {
            detail = json!({"reason": "effect_invalid_key", "property": key});
            "parameters/invalid-value"
        }
        EffectError::OutsideMutationRoot { path, .. } => {
            detail["file"] = biscuit_file::to_forward_slash_string(path).into();
            "system/file/not-allowed"
        }
        EffectError::HostNotAllowed(host) => {
            detail = json!({"reason": "host_not_allowed", "host": host, "operation": "post"});
            "transclude/not-approved/rejected"
        }
        EffectError::InvalidUrl(_) => {
            detail["operation"] = "post".into();
            "command/malformed-url"
        }
        EffectError::Network { url, source: biscuit_file::FetchError::PolicyDenied { host } } => {
            detail = json!({"reason": "host_not_allowed", "host": host, "reference": url, "operation": "post"});
            "transclude/not-approved/rejected"
        }
        EffectError::Network { url, source } => {
            detail["url"] = url.clone().into();
            detail["operation"] = "post".into();
            post_failure(source, &mut detail)
        }
        EffectError::PropertyType { op, prop } => {
            detail = json!({"reason": "effect_property_type", "property": prop, "operation": op});
            "parameters/invalid-type"
        }
        EffectError::Read { path, source } => {
            attach_file_io(record, "system/file/not-readable", "read", path, source);
            return;
        }
        EffectError::Write { path, source } => {
            attach_file_io(record, "system/file/not-writable", "write", path, source);
            return;
        }
        EffectError::SerializeJson(_) => "internal/bug",
        EffectError::Markdown { .. } => return,
    };
    attach(record, code, detail);
}

fn post_failure(error: &biscuit_file::FetchError, detail: &mut Value) -> &'static str {
    use biscuit_file::FetchError;
    let (code, failure) = match error {
        FetchError::UnsupportedScheme(scheme) => {
            detail["scheme"] = scheme.clone().into();
            ("command/malformed-url", "unsupported-scheme")
        }
        FetchError::HttpError { status, .. } => {
            detail["status_code"] = (*status).into();
            ("system/network/error-response", "http-status")
        }
        FetchError::RedirectBlocked { status, location } => {
            detail["status_code"] = (*status).into();
            detail["reference"] = location.clone().into();
            ("system/network/error-response", "redirect-blocked")
        }
        FetchError::RequestFailed(error) => (request_failure(error, detail), "request"),
        FetchError::BodyReadFailed(error) => (request_failure(error, detail), "read-body"),
        FetchError::ClientBuild(_) => ("system/network/failed", "client-build"),
        FetchError::InvalidHeader { header, .. } => {
            detail["property"] = header.clone().into();
            ("system/network/error-response", "invalid-header")
        }
        FetchError::PolicyDenied { host } => {
            detail["host"] = host.clone().into();
            ("transclude/not-approved/rejected", "host-not-allowed")
        }
    };
    detail["failure"] = failure.into();
    code
}

fn request_failure(error: &reqwest::Error, detail: &mut Value) -> &'static str {
    let status = error.status();
    if let Some(status) = status { detail["status_code"] = status.as_u16().into(); }
    if error.is_timeout() { "system/network/slow" }
    else if status.is_some() { "system/network/error-response" }
    else if error.is_connect() { "system/network/unreachable" }
    else { "system/network/failed" }
}

fn attach(record: &mut Diagnostic, code: &str, detail: Value) {
    super::document::attach(record, code, detail, true);
}

/// A configuration failure keeps each problem's source and document order.
pub fn config_error(record: &mut Diagnostic, error: &crate::config::load::ConfigError) {
    let index = error.problems().iter().position(|problem| {
        record.source.as_ref().is_some_and(|source| source.file.as_ref() == Some(&problem.file)
            && source.line == problem.line && source.column == problem.column)
    }).unwrap_or(0);
    config_problem(record, error, index);
}

/// Preserve the exact verdict of a problem even when configuration layers combine.
pub fn config_problem(record: &mut Diagnostic, error: &crate::config::load::ConfigError, index: usize) {
    let code = error.event_classification(index);
    let problem = error.problems().get(index);
    if code.starts_with("config/") && let Some(problem) = problem {
        let mut detail = json!({"reason": problem.reason.token(), "revision": problem.revision.token()});
        if !problem.pointer.is_empty() { detail["property"] = problem.pointer.clone().into(); }
        if let Some(target) = &problem.reference_target { detail["target"] = biscuit_file::to_forward_slash_string(target).into(); }
        for (name, value) in problem.reason.facts() { detail[name] = value.into(); }
        attach(record, code, detail);
        return;
    }
    let mut detail = json!({"reason": record.message});
    if let Some(problem) = problem {
        detail["property"] = problem.pointer.clone().into();
        detail["file"] = biscuit_file::to_forward_slash_string(&problem.file).into();
        if let Some(target) = &problem.reference_target { detail["reference"] = biscuit_file::to_forward_slash_string(target).into(); }
    }
    if code == "system/file/not-readable" { detail["operation"] = "read".into(); }
    attach(record, code, detail);
}

/// Preserve the typed shell discriminator and authored command, never filled values.
pub fn shell_error(record: &mut Diagnostic, error: &ShellExpansionError) {
    let code = match error {
        ShellExpansionError::ParseDirective { .. } | ShellExpansionError::TemplateGrammar { .. }
        | ShellExpansionError::TemplateTarget { .. } | ShellExpansionError::DynamicCommandShape { .. }
        | ShellExpansionError::UnevaluatedDependencyShape { .. } => "shell/malformed",
        ShellExpansionError::ExpressionEvaluation { cause, .. } => {
            document_events::expression(record, cause, true);
            return;
        }
        ShellExpansionError::CommandNotFound { .. } | ShellExpansionError::ExecutionFailed { .. } => "shell/failed",
        ShellExpansionError::Blacklisted { .. } | ShellExpansionError::Denied { .. } => "shell/not-approved/rejected",
        ShellExpansionError::ApprovalRequired { .. } | ShellExpansionError::SkippedInDryRun { .. } => "shell/not-approved/non-interactive",
        ShellExpansionError::NotPreApproved { .. } => "internal/bug",
        ShellExpansionError::MissingValue { .. } => "parameters/missing",
        ShellExpansionError::TemplateValueRejected { reason, .. } => match reason {
            crate::markdown::compose::shell_expansion::template::RejectReason::NotScalar
            | crate::markdown::compose::shell_expansion::template::RejectReason::DeclaredType => "parameters/invalid-type",
            crate::markdown::compose::shell_expansion::template::RejectReason::EmbeddedNul
            | crate::markdown::compose::shell_expansion::template::RejectReason::GuardRefinement => "parameters/invalid-value",
        },
        ShellExpansionError::Timeout { .. } => "shell/timed-out",
        ShellExpansionError::Config(error) => { config_error(record, error); return; }
        ShellExpansionError::PolicyIo { target, .. } if target.operation() == "read" => "system/file/not-readable",
        ShellExpansionError::PolicyIo { .. } => "system/file/not-writable",
        ShellExpansionError::Preflight(error) => {
            document_events::attach_error(error.as_ref(), std::slice::from_mut(record));
            attach_error(error.as_ref(), std::slice::from_mut(record));
            return;
        }
    };
    use crate::markdown::compose::shell_expansion::template::RejectReason;
    // A refused placeholder value names its native rejection; the template
    // writes the explanation.
    let reason = match error {
        ShellExpansionError::MissingValue { .. } => Value::from("shell_value_missing"),
        ShellExpansionError::TemplateValueRejected { reason, .. } => Value::from(match reason {
            RejectReason::NotScalar => "shell_value_not_scalar",
            RejectReason::DeclaredType => "shell_value_declared_type",
            RejectReason::EmbeddedNul => "shell_value_embedded_nul",
            RejectReason::GuardRefinement => "shell_value_guard_refinement",
        }),
        _ => error.to_string().into(),
    };
    let mut detail = json!({"reason": reason});
    if let Some(command) = error.command() { detail["command"] = command.into(); }
    if let Some(crate::markdown::compose::ShellCommandOrigin::Frontmatter { key, .. }) = error.origin() {
        detail["property"] = key.clone().into();
        detail["via"] = "frontmatter".into();
    }
    match error {
        ShellExpansionError::ApprovalRequired { save_target, exclusion, suggested_rules, .. } => {
            detail["suggested_rules"] = Value::Array(suggested_rules.alternatives.iter().map(|rules| json!({"rules": rules})).collect());
            if let Some(target) = save_target { detail["save_target"] = biscuit_file::to_forward_slash_string(target.as_ref()).into(); }
            if let Some(exclusion) = exclusion {
                detail["exclusion"] = json!({"file": biscuit_file::to_forward_slash_string(&exclusion.file), "revision": exclusion.revision.to_string(), "entry": exclusion.entry});
            }
        }
        ShellExpansionError::Timeout { timeout, .. } => detail["timeout_ms"] = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX).into(),
        ShellExpansionError::ExecutionFailed { code, stderr, .. } => {
            detail["exit_code"] = (*code).into();
            if !stderr.is_empty() { detail["stderr"] = stderr.clone().into(); }
        },
        // The `parameters/*` templates state the remedy, so the native hint
        // would repeat it beneath them.
        ShellExpansionError::MissingValue { expression, .. } => {
            detail["name"] = expression.clone().into();
            record.hint = None;
        }
        ShellExpansionError::TemplateValueRejected { placeholder, declared_type, .. } => {
            detail["name"] = placeholder.to_string().into();
            detail["expected_type"] = declared_type.to_string().into();
            record.hint = None;
        }
        ShellExpansionError::PolicyIo { target, source } => {
            detail["operation"] = target.operation().into();
            detail["failure"] = format!("{:?}", source.kind()).into();
            if let Some(path) = target.file() { detail["file"] = biscuit_file::to_forward_slash_string(path).into(); }
            if let Some(stream) = target.stream() { detail["stream"] = stream.into(); }
        }
        _ => {}
    }
    attach(record, code, detail);
}

/// The lifecycle parser owns the grammar verdict; expressions retain theirs.
pub fn lifecycle_error(record: &mut Diagnostic, error: &LifecycleError) {
    use LifecycleError::*;
    if let LifecycleCallRejected { diagnostic, .. } = error {
        record.event = diagnostic.event.clone();
        return;
    }
    let (code, property, file) = match error {
        LifecycleInvalid { property, source_file, unknown_field, .. } => (if unknown_field.is_some() { "lifecycle/unknown" } else { "lifecycle/invalid-value" }, property.as_str(), Some(source_file.as_path())),
        LifecycleSayConflict(property) => ("lifecycle/conflict", property.as_str(), None),
        LifecycleUnknownEffect(property, _) => ("lifecycle/unknown", property.as_str(), None),
        LifecycleNestedSpanInLiteral { property, source_path, .. } => ("expression/not-allowed", property.as_str(), Some(source_path.as_path())),
        RemovedGrammar { path, source_path, .. } => ("lifecycle/removed", path.as_str(), Some(source_path.as_path())),
        LifecycleStackInvalidShape { property, source_path, .. } => ("lifecycle/invalid-type", property.as_str(), Some(source_path.as_path())),
        LifecycleWhenExpressionInvalid { property, source_path, .. } => ("expression/malformed", property.as_str(), Some(source_path.as_path())),
        LifecycleActionInvalidShortForm { property, source_path, .. } => ("lifecycle/invalid-value", property.as_str(), Some(source_path.as_path())),
        LifecycleActionInvalidLongForm { property, source_path, source, .. } => {
            let code = match source {
                Some(crate::lifecycle::error::ActionExprError::Parse(_) | crate::lifecycle::error::ActionExprError::SpanParse(_)) => "expression/malformed",
                Some(crate::lifecycle::error::ActionExprError::Invalid(_)) | None => "lifecycle/invalid-type",
            };
            (code, property.as_str(), Some(source_path.as_path()))
        },
        LifecycleUnknownVerb { property, source_path, .. } => ("lifecycle/unknown", property.as_str(), Some(source_path.as_path())),
        LifecycleObjectDataThroughInterpolationPositional { property, source_path, .. }
        | LifecycleObjectDataThroughInterpolationParameter { property, source_path, .. }
        | LifecycleSetNotMapping { property, source_path, .. }
        | LifecycleWithNotMapping { property, source_path, .. } => ("lifecycle/invalid-type", property.as_str(), Some(source_path.as_path())),
        LifecycleSetPositionalRemoved { property, source_path, .. }
        | LifecycleShortFormRemoved { property, source_path, .. }
        | LifecycleRenamedEvent { authored: property, source_path, .. } => ("lifecycle/removed", property.as_str(), Some(source_path.as_path())),
        LifecycleSetInvalidKey { property, source_path, .. }
        | LifecycleWithWholeMapping { property, source_path, .. }
        | LifecycleWithDynamicKey { property, source_path, .. } => ("lifecycle/invalid-value", property.as_str(), Some(source_path.as_path())),
        LifecycleWrongArity { property, source_path, .. }
        | LifecycleInvalidArgs { property, source_path, .. } => ("expression/arguments/invalid-value", property.as_str(), Some(source_path.as_path())),
        LifecycleActionPlacement { property, source_path, action, event }
            if action == "shell" && event == "initialize" => ("lifecycle/not-allowed/shell", property.as_str(), Some(source_path.as_path())),
        LifecycleWithUnsupported { property, source_path, .. }
        | LifecycleExpressionFunctionKeyValueUnsupported { property, source_path, .. }
        | LifecycleActionPlacement { property, source_path, .. }
        | LifecycleActionOrder { property, source_path, .. } => ("lifecycle/not-allowed", property.as_str(), Some(source_path.as_path())),
        LifecycleMultipleLifecycleActions { property, source_path, .. } => ("lifecycle/conflict", property.as_str(), Some(source_path.as_path())),
        LifecycleCallRejected { .. } => unreachable!("rejected calls keep their classified record"),
    };
    if record.source.is_none() { record.source = file.map(|file| DiagnosticSource::file_only(Some(file.to_path_buf()))); }
    // The refusal family carries a typed reason token; its template writes
    // the explanation. Other families still carry native text until migrated.
    let refusal = match error {
        LifecycleActionPlacement { action, event, .. } if action == "shell" && event == "initialize" => Some("initialize_shell"),
        LifecycleActionPlacement { .. } => Some("action_placement"),
        LifecycleActionOrder { .. } => Some("action_order"),
        LifecycleWithUnsupported { .. } => Some("with_unsupported"),
        LifecycleExpressionFunctionKeyValueUnsupported { .. } => Some("function_key_values_unsupported"),
        LifecycleNestedSpanInLiteral { .. } => Some("nested_span_in_literal"),
        LifecycleWhenExpressionInvalid { .. } => Some("when_expression"),
        LifecycleActionInvalidLongForm { source: Some(crate::lifecycle::error::ActionExprError::Parse(_) | crate::lifecycle::error::ActionExprError::SpanParse(_)), .. } => Some("action_expression"),
        LifecycleWrongArity { .. } => Some("wrong_arity"),
        LifecycleInvalidArgs { .. } => Some("invalid_args"),
        _ => None,
    };
    let mut detail = json!({"reason": refusal.map_or_else(|| error.to_string(), str::to_string), "property": property});
    match error {
        LifecycleWithUnsupported { verb, .. } | LifecycleExpressionFunctionKeyValueUnsupported { verb, .. } => detail["action"] = verb.clone().into(),
        LifecycleUnknownVerb { verb, .. } => detail["action"] = verb.clone().into(),
        LifecycleUnknownEffect(_, name) => detail["name"] = name.clone().into(),
        LifecycleSetNotMapping { actual, .. } | LifecycleWithNotMapping { actual, .. } => detail["actual_type"] = actual.clone().into(),
        LifecycleActionPlacement { action, event, .. } => { detail["action"] = action.clone().into(); detail["event"] = event.clone().into(); }
        RemovedGrammar { removed, replacement, .. } => { detail["name"] = removed.clone().into(); detail["replacement"] = replacement.clone().into(); }
        LifecycleNestedSpanInLiteral { literal, nested, suggestion, .. } => {
            detail["literal"] = literal.clone().into();
            detail["expression"] = nested.clone().into();
            if let Some(suggestion) = suggestion { detail["suggestion"] = suggestion.clone().into(); }
        }
        // The expression parser's own wording is the quotation.
        LifecycleWhenExpressionInvalid { source, .. } => detail["parser_message"] = source.message.clone().into(),
        LifecycleActionInvalidLongForm { action, source: Some(source), .. } => {
            detail["action"] = action.clone().into();
            match source {
                crate::lifecycle::error::ActionExprError::Parse(parse) => detail["parser_message"] = parse.message.clone().into(),
                crate::lifecycle::error::ActionExprError::SpanParse(span) => {
                    detail["parser_message"] = span.source.message.clone().into();
                    detail["expression"] = span.expression.clone().into();
                }
                crate::lifecycle::error::ActionExprError::Invalid(_) => {}
            }
        }
        // The action grammar words its arity and argument rules as untyped
        // text, which the template quotes.
        LifecycleWrongArity { verb: action, message, .. } | LifecycleInvalidArgs { action, message, .. } => {
            detail["action"] = action.clone().into();
            detail["description"] = message.clone().into();
        }
        _ => {}
    }
    attach(record, code, detail);
}

fn record(message: String, file: Option<&Path>) -> Diagnostic {
    let mut record = Diagnostic::projected("dm.lifecycle.failure", crate::findings::Severity::Error, message, None);
    record.source = file.map(|file| DiagnosticSource::file_only(Some(file.to_path_buf())));
    record
}

/// Share the original typed failure rather than reconstructing facts from its text.
pub fn error_attachment(error: &(dyn Error + 'static)) -> EventAttachment {
    if let Some(expression) = error.downcast_ref::<crate::lifecycle::error::LifecycleExprError>() {
        return match expression {
            crate::lifecycle::error::LifecycleExprError::Evaluate(error) => error_attachment(error.as_ref()),
            crate::lifecycle::error::LifecycleExprError::Compose(error) => error_attachment(error.as_ref()),
            _ => attachment_from_report(error),
        };
    }
    attachment_from_report(error)
}

fn attachment_from_report(error: &(dyn Error + 'static)) -> EventAttachment {
    crate::markdown::compose::report_diagnostics::error_diagnostics(error)
        .into_iter().find(|record| record.event.occurrence().is_some()).map_or_else(EventAttachment::default, |record| record.event)
}

/// Runtime shell exits carry the authored command and observed status.
pub fn shell_exit(command: &str, code: i32, info: &mut LifecycleErrorInfo) {
    let mut record = record(info.msg.clone(), None);
    attach(&mut record, "shell/failed", json!({"reason": info.msg, "command": command, "exit_code": code}));
    info.event = record.event;
}

/// Capture facts before a host consumes its typed failure into legacy text.
pub fn attach_run_failure(failure: &LifecycleRunFailure, info: &mut LifecycleErrorInfo) {
    use LifecycleRunFailure::*;
    let (code, file, property, mut detail) = match failure {
        ShellTemplateRefused { error, source_path, property, .. } => {
            let mut record = record(info.msg.clone(), Some(source_path));
            shell_error(&mut record, error);
            info.event = record.event;
            info.property = Some(property.clone());
            return;
        }
        EvaluationFailed { source_path, cause, .. } | WithEvaluationFailed { source_path, cause, .. } => {
            if let Some(cause) = cause {
                let attachment = error_attachment(cause);
                if attachment.occurrence().is_some() { info.event = attachment; return; }
            }
            let property = match failure { EvaluationFailed { property, .. } => property.as_deref(), WithEvaluationFailed { property, .. } => Some(property.as_str()), _ => unreachable!() };
            ("lifecycle/invalid-value", Some(source_path.as_path()), property, json!({"reason": info.msg}))
        }
        UnknownEffect { event, name } => ("lifecycle/unknown", None, Some(event.as_str()), json!({"reason": info.msg, "name": name})),
        BreakWithoutLoop { source_path, property } => ("lifecycle/not-allowed", Some(source_path.as_path()), Some(property.as_str()), json!({"reason": "break_outside_loop"})),
        PrepUnavailable { source_path, property } => ("lifecycle/not-allowed", Some(source_path.as_path()), Some(property.as_str()), json!({"reason": "prep_unavailable"})),
        PrepFailed { source_path, property, target, event, .. } => {
            if event.occurrence().is_some() { info.event = event.clone(); return; }
            ("lifecycle/failed", Some(source_path.as_path()), Some(property.as_str()), json!({"reason": info.msg, "target": target}))
        },
        EditFailed { source_path, property, target, error } => {
            use crate::editor::EditError;
            let code = match error.as_ref() {
                EditError::Unsupported => "lifecycle/not-allowed",
                _ => "lifecycle/failed",
            };
            let reason = if code == "lifecycle/not-allowed" { "edit_unsupported".to_string() } else { info.msg.clone() };
            let mut detail = json!({"reason": reason});
            if code != "lifecycle/not-allowed" { detail["target"] = biscuit_file::to_forward_slash_string(target).into(); }
            (code, Some(source_path.as_path()), Some(property.as_str()), detail)
        }
        CancellationRecovery { source_path, action } => ("lifecycle/not-allowed", Some(source_path.as_path()), None, json!({"reason": "cancellation_recovery", "action": action})),
    };
    if let Some(property) = property { detail["property"] = property.into(); }
    let mut record = record(info.msg.clone(), file);
    attach(&mut record, code, detail);
    if let EditFailed { error, .. } = failure
        && let Some(cause) = error_attachment(error.as_ref()).occurrence()
        && let Some(occurrence) = record.event.occurrence()
    {
        record.event = occurrence.clone().with_cause(cause.clone()).into();
    }
    info.event = record.event;
}

/// Classify a warning whose producer raises an event. An unclassified producer
/// at this boundary is an invariant failure.
pub fn attach_warning(warning: &crate::markdown::compose::ComposeWarning, record: &mut Diagnostic) {
    if warning.routine { return; }
    let code = match warning.code.as_deref() {
        Some(crate::config::load::CONFIG_NOT_SAVED_CODE) => "system/file/not-writable",
        Some(crate::markdown::compose::remote_fetch::RemoteFetchStats::CACHE_WARNING_CODE) => "system/file/not-writable",
        _ => "internal/bug",
    };
    let mut detail = json!({"reason": warning.message});
    if let Some(file) = &record.source.as_ref().and_then(|source| source.file.as_ref()) {
        detail["file"] = biscuit_file::to_forward_slash_string(file).into();
    }
    let occurrence = warning.event.get_or_init(|| {
        let mut placed = record.clone();
        placed.event = Default::default();
        attach(&mut placed, code, detail);
        placed.event.occurrence().expect("classified warning invariant").clone()
    });
    record.event = occurrence.clone().into();
}

/// Add only the file the executor proves; a typed cause's own source wins.
pub fn place(info: &mut LifecycleErrorInfo, file: &Path) {
    let Some(occurrence) = info.event.occurrence() else { return; };
    if occurrence.facts().location.is_some() { return; }
    let mut record = record(info.msg.clone(), Some(file));
    record.event = info.event.clone();
    super::document::refresh(&mut record);
    info.event = record.event;
}

/// An authored `error` directive deliberately selects a failed lifecycle outcome.
pub fn authored_error(info: &mut LifecycleErrorInfo) {
    let mut record = record(info.msg.clone(), None);
    attach(&mut record, "lifecycle/failed", json!({"reason": info.msg, "action": "error"}));
    info.event = record.event;
}
