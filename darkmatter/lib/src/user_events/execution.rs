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
                    ShellBlockError::Parse { syntax, .. } => {
                        let mut detail = json!({"reason": "shell_block_parse"});
                        syntax.write_facts(detail.as_object_mut().expect("shell facts are an object"));
                        attach(record, "shell/malformed", detail);
                    }
                    ShellBlockError::Unterminated { opening_text, .. } => attach(record, "directive/unclosed",
                        json!({"reason": "unterminated_block", "directive": "shell-block", "opening": opening_text})),
                }
                break;
            }
            if let Some(editor) = error.downcast_ref::<crate::editor::EditorError>() {
                let (code, detail) = editor_facts(editor);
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
                    ShellRunError::Spawn { command, source } => attach(record, "shell/failed",
                        json!({"reason": "spawn_failed", "command": command, "os_error": source.to_string()})),
                    ShellRunError::Context { .. } => attach(record, "internal/bug", json!({"invariant": "shell_context_invalid", "operation": "shell"})),
                    ShellRunError::Target { program, reason } => {
                        let mut detail = json!({"reason": "template_target", "command": program});
                        template_target_facts(reason, &mut detail);
                        attach(record, "shell/malformed", detail);
                    }
                }
                break;
            }
            if let Some(expression) = error.downcast_ref::<crate::lifecycle::error::LifecycleExprError>() {
                match expression {
                    // A caller's free-form account names no rule, so the
                    // event sends none.
                    crate::lifecycle::error::LifecycleExprError::Prose(_) => {
                        attach(record, "lifecycle/invalid-value", json!({"reason": "lifecycle_expression"}));
                        break;
                    }
                    crate::lifecycle::error::LifecycleExprError::Rule { rule, .. } => {
                        let mut detail = json!({"reason": "lifecycle_expression"});
                        rule.write_facts(detail.as_object_mut().expect("lifecycle facts are an object"));
                        attach(record, "lifecycle/invalid-value", detail);
                        break;
                    }
                    crate::lifecycle::error::LifecycleExprError::Context(_) => {
                        attach(record, "internal/bug", json!({"invariant": "lifecycle_context_invalid", "operation": "lifecycle_expression"}));
                        break;
                    }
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
                        attach_file_io(record, code, "edit_io", operation, path, source);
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
                    MarkdownError::MalformedStoredHash { property, fault, .. } => {
                        let mut detail = json!({"reason": "malformed_stored_hash", "property": property});
                        fault.write_facts(&mut detail);
                        attach(record, "parameters/invalid-value", detail);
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
                        let detail = match source.as_ref() {
                            FileSystemError::PathNotFound { path } => {
                                json!({"reason": "path_not_found", "directive": "file-links", "reference": biscuit_file::to_forward_slash_string(path)})
                            }
                            FileSystemError::NotADirectory { path } => json!({"reason": "not_a_directory", "directive": "file-links",
                                "option": "dir", "reference": biscuit_file::to_forward_slash_string(path)}),
                            // The ignore-file reader's words are external to Darkmatter.
                            FileSystemError::Ignore(error) => json!({"reason": "ignore_rules", "directive": "file-links",
                                "parser_message": error.to_string()}),
                            FileSystemError::PermissionDenied { path } => json!({"reason": "file_links_tree", "directive": "file-links",
                                "operation": "read", "path": biscuit_file::to_forward_slash_string(path), "io_kind": "permission_denied"}),
                            FileSystemError::IoError(error) => json!({"reason": "file_links_tree", "directive": "file-links",
                                "operation": "read", "io_kind": io_kind_token(error.kind()), "os_error": error.to_string()}),
                        };
                        attach(record, code, detail);
                        break;
                    }
                    MarkdownError::FileLoad(source) => {
                        attach(record, "system/file/not-readable", json!({"reason": "file_load", "operation": "read",
                            "io_kind": io_kind_token(source.kind()), "os_error": source.to_string()}));
                        break;
                    }
                    MarkdownError::UrlFetch(error) => {
                        let mut detail = json!({"operation": "fetch"});
                        if let Some(url) = error.url() { detail["url"] = url.as_str().into(); }
                        let code = request_failure(error, &mut detail);
                        attach(record, code, detail);
                        break;
                    }
                    MarkdownError::RenderTree(error) => {
                        use renderable::browser::FeatureResolveError;
                        use renderable::tree::RenderError;
                        // The output template writes the explanation; the
                        // renderer's label and loss account are its own words.
                        let (code, detail) = match error {
                            RenderError::InvalidTree { .. } => ("internal/bug", json!({"invariant": "render_tree_invalid", "operation": "render"})),
                            RenderError::Unsupported { label } => ("output/invalid-value", json!({"reason": "render_unsupported", "label": label})),
                            RenderError::LossyRejected { message } => ("output/invalid-value",
                                json!({"reason": "render_lossy", "renderer_message": message})),
                            RenderError::FeatureResolution(FeatureResolveError::UnresolvedFeature { feature, target }) => ("output/invalid-value",
                                json!({"reason": "feature_unresolved", "feature": feature.name(), "target": format!("{target:?}").to_lowercase()})),
                            RenderError::FeatureResolution(FeatureResolveError::HeadRequired { feature, target }) => ("output/invalid-value",
                                json!({"reason": "feature_head_required", "feature": feature.name(), "target": format!("{target:?}").to_lowercase()})),
                        };
                        attach(record, code, detail);
                        break;
                    }
                    MarkdownError::Serialization(_) | MarkdownError::Transform(_) => {
                        let invariant = if matches!(markdown.without_iteration(), MarkdownError::Serialization(_)) { "serialization_failed" } else { "transform_failed" };
                        attach(record, "internal/bug", json!({"invariant": invariant, "operation": "compose"}));
                        break;
                    }
                    _ => {}
                }
            }
            current = error.source();
        }
    }
}

/// A failed file operation: `reason` names the native variant and `path`
/// the file it worked on; the operating system's message is quoted as
/// `os_error` beside its kind token.
fn attach_file_io(record: &mut Diagnostic, code: &str, reason: &str, operation: &str, path: &Path, source: &std::io::Error) {
    record.source.get_or_insert_with(|| DiagnosticSource::file_only(Some(path.to_path_buf())));
    attach(record, code, json!({
        "reason": reason, "operation": operation, "path": biscuit_file::to_forward_slash_string(path),
        "io_kind": io_kind_token(source.kind()), "os_error": source.to_string(),
    }));
}

/// The snake_case token of an I/O error kind (`permission_denied`), sent as
/// `detail.io_kind`.
pub fn io_kind_token(kind: std::io::ErrorKind) -> String {
    let name = format!("{kind:?}");
    let mut token = String::with_capacity(name.len() + 4);
    for (index, character) in name.chars().enumerate() {
        if character.is_ascii_uppercase() && index > 0 { token.push('_'); }
        token.push(character.to_ascii_lowercase());
    }
    token
}

/// The code and typed facts of an editor workflow failure. `reason` names
/// the variant; a spawn or I/O failure quotes the operating system.
fn editor_facts(editor: &crate::editor::EditorError) -> (&'static str, Value) {
    use crate::editor::{EditorError, SurfaceRequest};
    const LAUNCH: &str = "system/program/launch-failed";
    let shown = |path: &Path| biscuit_file::to_forward_slash_string(path);
    match editor {
        EditorError::Cancelled { path } => ("session/interrupted", json!({"reason": "editor_cancelled", "operation": "edit", "path": shown(path)})),
        EditorError::Missing { path } => ("system/file/not-readable", json!({"reason": "edited_file_missing", "operation": "edit", "path": shown(path)})),
        EditorError::NoEditorFound => (LAUNCH, json!({"reason": "no_editor_found", "operation": "edit"})),
        EditorError::ConfiguredEditorMissing { variable, value } => (LAUNCH,
            json!({"reason": "configured_editor_missing", "operation": "edit", "variable": variable, "command": value})),
        EditorError::ConfiguredEditorCannotWait { variable, value } => (LAUNCH,
            json!({"reason": "configured_editor_cannot_wait", "operation": "edit", "variable": variable, "command": value})),
        EditorError::NoMatchingEditor { requested, .. } => (LAUNCH, json!({"reason": "no_matching_editor", "operation": "edit",
            "requested": match requested { SurfaceRequest::Any => "any", SurfaceRequest::Terminal => "terminal", SurfaceRequest::Gui => "gui" }})),
        EditorError::NonZeroExit { code, editor, path } => (LAUNCH,
            json!({"reason": "editor_non_zero_exit", "operation": "edit", "exit_code": code, "editor": editor, "path": shown(path)})),
        EditorError::LaunchFailed { editor, full_command, source } => (LAUNCH, json!({"reason": "editor_launch_failed", "operation": "edit",
            "editor": editor, "command": full_command, "io_kind": io_kind_token(source.kind()), "os_error": source.to_string()})),
        EditorError::Io { operation, source } => (LAUNCH, json!({"reason": "editor_io", "operation": "edit", "step": step_token(operation),
            "io_kind": io_kind_token(source.kind()), "os_error": source.to_string()})),
    }
}

/// An editor workflow step's name as a snake_case token.
fn step_token(step: &str) -> String {
    let mut token = String::with_capacity(step.len());
    for character in step.chars() {
        if character.is_ascii_alphanumeric() { token.push(character.to_ascii_lowercase()); }
        else if !token.ends_with('_') { token.push('_'); }
    }
    token.trim_matches('_').to_owned()
}

/// Why a template-mode program cannot run directly, as `target_failure`
/// with the program or file it concerns.
fn template_target_facts(error: &crate::markdown::compose::shell_expansion::template::TemplateTargetError, detail: &mut Value) {
    use crate::markdown::compose::shell_expansion::template::TemplateTargetError;
    detail["target_failure"] = error.token().into();
    match error {
        TemplateTargetError::NotFound { program } => detail["program"] = program.clone().into(),
        TemplateTargetError::Interpreter { path, extension } => {
            detail["path"] = biscuit_file::to_forward_slash_string(path).into();
            detail["extension"] = extension.clone().into();
        }
        TemplateTargetError::NotNative { path } => detail["path"] = biscuit_file::to_forward_slash_string(path).into(),
        // The file reader's message is the operating system's.
        TemplateTargetError::Unreadable { path, message } => {
            detail["path"] = biscuit_file::to_forward_slash_string(path).into();
            detail["os_error"] = message.clone().into();
        }
    }
}

fn effect_error(record: &mut Diagnostic, error: &crate::effects::EffectError) {
    use crate::effects::EffectError;
    let mut detail = json!({});
    let code = match error {
        EffectError::InvalidFilePath(path) => {
            detail = json!({"reason": "effect_invalid_file_path", "reference": path});
            "parameters/malformed-path"
        }
        EffectError::InvalidKey(key) => {
            detail = json!({"reason": "effect_invalid_key", "property": key});
            "parameters/invalid-value"
        }
        EffectError::OutsideMutationRoot { path, root } => {
            detail = json!({"reason": "outside_mutation_root", "operation": "write",
                "path": biscuit_file::to_forward_slash_string(path), "root": biscuit_file::to_forward_slash_string(root)});
            "system/file/not-allowed"
        }
        EffectError::HostNotAllowed(host) => {
            detail = json!({"reason": "host_not_allowed", "host": host, "operation": "post"});
            "transclude/not-approved/rejected"
        }
        // The URL parser's words are the only account of what is wrong.
        EffectError::InvalidUrl(source) => {
            detail = json!({"reason": "invalid_url", "operation": "post", "parser_message": source.to_string()});
            "command/malformed-url"
        }
        EffectError::Network { url, source: biscuit_file::FetchError::PolicyDenied { host } } => {
            detail = json!({"reason": "host_not_allowed", "host": host, "reference": url, "operation": "post"});
            "transclude/not-approved/rejected"
        }
        EffectError::Network { url, source } => {
            detail = json!({"url": url, "operation": "post"});
            post_failure(source, &mut detail)
        }
        EffectError::PropertyType { op, prop } => {
            detail = json!({"reason": "effect_property_type", "property": prop, "operation": op});
            "parameters/invalid-type"
        }
        EffectError::Read { path, source } => {
            attach_file_io(record, "system/file/not-readable", "effect_read", "read", path, source);
            return;
        }
        EffectError::Write { path, source } => {
            attach_file_io(record, "system/file/not-writable", "effect_write", "write", path, source);
            return;
        }
        EffectError::SerializeJson(_) => {
            detail = json!({"invariant": "effect_json_serialization", "operation": "append"});
            "internal/bug"
        }
        // The closed detail declares exactly these facts, so no `certain`.
        EffectError::UnrepresentableFileReference { destination, property, reference } => {
            let detail = json!({"destination": biscuit_file::to_forward_slash_string(destination),
                "property": property, "reference": reference});
            super::document::attach_facts(record, "system/file/unrepresentable-reference", detail, None, None);
            return;
        }
        EffectError::Markdown { .. } => return,
    };
    attach(record, code, detail);
}

/// The code of a failed `post` request, with the facts its template words.
/// `detail` arrives holding the request's `url` and `operation`.
fn post_failure(error: &biscuit_file::FetchError, detail: &mut Value) -> &'static str {
    use biscuit_file::FetchError;
    match error {
        FetchError::UnsupportedScheme(scheme) => {
            *detail = json!({"reason": "unsupported_scheme", "scheme": scheme, "url": detail["url"], "operation": "post"});
            "command/malformed-url"
        }
        FetchError::HttpError { status, .. } => {
            detail["reason"] = "http_status".into();
            detail["status_code"] = (*status).into();
            "system/network/error-response"
        }
        FetchError::RedirectBlocked { status, location } => {
            detail["reason"] = "redirect_blocked".into();
            detail["status_code"] = (*status).into();
            detail["redirect_location"] = location.clone().into();
            "system/network/error-response"
        }
        FetchError::RequestFailed(error) => request_failure(error, detail),
        FetchError::BodyReadFailed(error) => {
            let code = request_failure(error, detail);
            if code == "system/network/failed" { detail["reason"] = "body_read_failed".into(); }
            code
        }
        FetchError::ClientBuild(_) => {
            detail["reason"] = "client_build".into();
            "system/network/failed"
        }
        FetchError::InvalidHeader { header, .. } => {
            detail["reason"] = "invalid_header".into();
            detail["header"] = header.clone().into();
            "system/network/error-response"
        }
        FetchError::PolicyDenied { host } => {
            *detail = json!({"reason": "host_not_allowed", "host": host, "reference": detail["url"], "operation": "post"});
            "transclude/not-approved/rejected"
        }
    }
}

/// Classify a transport failure by what the HTTP client proves and name it
/// in `detail.reason`; a status the response carried is kept.
fn request_failure(error: &reqwest::Error, detail: &mut Value) -> &'static str {
    let status = error.status();
    if let Some(status) = status { detail["status_code"] = status.as_u16().into(); }
    let (code, reason) = if error.is_timeout() { ("system/network/slow", "timeout") }
        else if status.is_some() { ("system/network/error-response", "http_status") }
        else if error.is_connect() { ("system/network/unreachable", "connect_failed") }
        else { ("system/network/failed", "request_failed") };
    detail["reason"] = reason.into();
    code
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
/// Every code takes the problem's [`ConfigReason`](crate::config::load::ConfigReason)
/// token and operands; `internal/bug` names it as the broken invariant.
pub fn config_problem(record: &mut Diagnostic, error: &crate::config::load::ConfigError, index: usize) {
    let code = error.event_classification(index);
    let Some(problem) = error.problems().get(index) else {
        attach(record, "internal/bug", json!({"invariant": "config_error_without_problem", "operation": "config_load"}));
        return;
    };
    if code == "internal/bug" {
        attach(record, code, json!({"invariant": format!("config_{}", problem.reason.token()), "operation": "config_load"}));
        return;
    }
    let mut detail = json!({"reason": problem.reason.token(), "revision": problem.revision.token()});
    if !problem.pointer.is_empty() { detail["property"] = problem.pointer.clone().into(); }
    if let Some(target) = &problem.reference_target { detail["target"] = biscuit_file::to_forward_slash_string(target).into(); }
    for (name, value) in problem.reason.facts() { detail[name] = value; }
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
        ShellExpansionError::NotPreApproved { command, .. } => {
            attach(record, "internal/bug", json!({"invariant": "shell_not_pre_approved", "operation": "shell", "command": command}));
            return;
        }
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
    // Every variant names itself; the selected template writes the
    // explanation.
    let reason = match error {
        ShellExpansionError::MissingValue { .. } => "shell_value_missing",
        ShellExpansionError::TemplateValueRejected { reason, .. } => match reason {
            RejectReason::NotScalar => "shell_value_not_scalar",
            RejectReason::DeclaredType => "shell_value_declared_type",
            RejectReason::EmbeddedNul => "shell_value_embedded_nul",
            RejectReason::GuardRefinement => "shell_value_guard_refinement",
        },
        ShellExpansionError::ParseDirective { .. } => "parse_directive",
        ShellExpansionError::TemplateGrammar { .. } => "template_grammar",
        ShellExpansionError::TemplateTarget { .. } => "template_target",
        ShellExpansionError::DynamicCommandShape { .. } => "dynamic_command_shape",
        ShellExpansionError::UnevaluatedDependencyShape { .. } => "unevaluated_dependency_shape",
        ShellExpansionError::CommandNotFound { .. } => "command_not_found",
        ShellExpansionError::ExecutionFailed { .. } => "execution_failed",
        ShellExpansionError::Blacklisted { .. } => "blacklisted",
        ShellExpansionError::Denied { .. } => "denied",
        ShellExpansionError::ApprovalRequired { .. } => "approval_required",
        ShellExpansionError::SkippedInDryRun { .. } => "skipped_in_dry_run",
        ShellExpansionError::Timeout { .. } => "timeout",
        ShellExpansionError::PolicyIo { .. } => "policy_io",
        ShellExpansionError::ExpressionEvaluation { .. } | ShellExpansionError::NotPreApproved { .. }
        | ShellExpansionError::Config(_) | ShellExpansionError::Preflight(_) => unreachable!("projected above"),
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
            detail["io_kind"] = io_kind_token(source.kind()).into();
            detail["os_error"] = source.to_string().into();
            if let Some(path) = target.file() { detail["path"] = biscuit_file::to_forward_slash_string(path).into(); }
            if let Some(stream) = target.stream() { detail["stream"] = stream.into(); }
        }
        ShellExpansionError::ParseDirective { syntax, .. } => syntax.write_facts(detail.as_object_mut().expect("shell facts are an object")),
        ShellExpansionError::TemplateGrammar { reason, .. } => detail["grammar"] = reason.token().into(),
        ShellExpansionError::TemplateTarget { reason, .. } => template_target_facts(reason, &mut detail),
        ShellExpansionError::DynamicCommandShape { key, .. } => detail["name"] = key.clone().into(),
        // The dependency is a call or a root; discovery's remark after the
        // comma is not a fact.
        ShellExpansionError::UnevaluatedDependencyShape { dependency, .. } => {
            detail["dependency"] = dependency.split(',').next().unwrap_or(dependency).into();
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
    if let Call(failure) = error {
        if record.source.is_none() { record.source = Some(DiagnosticSource::file_only(Some(failure.source_path.clone()))); }
        attach(record, failure.code(), failure.facts());
        // A late-bound `shell` call keeps the refused read as its cause,
        // classified as that read is everywhere else.
        if let Some(read) = failure.refused_read()
            && let Some(occurrence) = record.event.occurrence()
        {
            let mut cause = Diagnostic::projected("dm.lifecycle.failure", record.severity, read.to_string(), None);
            crate::markdown::compose::report_diagnostics::document_events::expression(&mut cause, &read, true);
            if let Some(cause) = cause.event.occurrence() {
                record.event = occurrence.clone().with_cause(cause.clone()).into();
            }
        }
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
                Some(crate::lifecycle::error::ActionExprError::ShellValue(_)) => "shell/malformed",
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
        LifecycleInvalidDuration { property, source_path, .. } => ("lifecycle/invalid-value/duration", property.as_str(), Some(source_path.as_path())),
        LifecycleCallRejected { .. } | Call(_) => unreachable!("rejected calls keep their classified record"),
    };
    if record.source.is_none() { record.source = file.map(|file| DiagnosticSource::file_only(Some(file.to_path_buf()))); }
    // Every variant carries a typed reason token naming it; its template
    // writes the explanation.
    let reason = match error {
        LifecycleActionPlacement { action, event, .. } if action == "shell" && event == "initialize" => Some("initialize_shell"),
        LifecycleActionPlacement { .. } => Some("action_placement"),
        LifecycleActionOrder { .. } => Some("action_order"),
        LifecycleWithUnsupported { .. } => Some("with_unsupported"),
        LifecycleExpressionFunctionKeyValueUnsupported { .. } => Some("function_key_values_unsupported"),
        LifecycleNestedSpanInLiteral { .. } => Some("nested_span_in_literal"),
        LifecycleWhenExpressionInvalid { .. } => Some("when_expression"),
        LifecycleActionInvalidLongForm { source: Some(crate::lifecycle::error::ActionExprError::Parse(_) | crate::lifecycle::error::ActionExprError::SpanParse(_)), .. } => Some("action_expression"),
        LifecycleActionInvalidLongForm { source: Some(crate::lifecycle::error::ActionExprError::ShellValue(_)), .. } => Some("parse_directive"),
        LifecycleWrongArity { .. } => Some("wrong_arity"),
        LifecycleInvalidArgs { .. } => Some("invalid_args"),
        LifecycleInvalid { unknown_field: Some(_), .. } => Some("unknown_field"),
        LifecycleInvalid { .. } => Some("invalid_property"),
        LifecycleSayConflict(_) => Some("say_conflict"),
        LifecycleMultipleLifecycleActions { .. } => Some("multiple_flow_controls"),
        LifecycleUnknownEffect(..) => Some("unknown_effect"),
        LifecycleUnknownVerb { .. } => Some("unknown_verb"),
        RemovedGrammar { .. } => Some("removed_grammar"),
        LifecycleSetPositionalRemoved { .. } => Some("set_positional_removed"),
        LifecycleRenamedEvent { .. } => Some("renamed_event"),
        LifecycleStackInvalidShape { .. } => Some("stack_invalid_shape"),
        LifecycleActionInvalidShortForm { .. } => Some("empty_action"),
        LifecycleActionInvalidLongForm { .. } => Some("action_invalid_long_form"),
        LifecycleObjectDataThroughInterpolationPositional { .. } => Some("object_data_positional"),
        LifecycleObjectDataThroughInterpolationParameter { .. } => Some("object_data_parameter"),
        LifecycleSetNotMapping { .. } => Some("set_not_mapping"),
        LifecycleWithNotMapping { .. } => Some("with_not_mapping"),
        LifecycleSetInvalidKey { key, .. } if key.is_empty() => Some("set_empty_key"),
        LifecycleSetInvalidKey { .. } => Some("set_dynamic_key"),
        LifecycleWithWholeMapping { .. } => Some("with_whole_mapping"),
        LifecycleWithDynamicKey { .. } => Some("with_dynamic_key"),
        LifecycleInvalidDuration { source, .. } => Some(source.reason_token()),
        LifecycleCallRejected { .. } | Call(_) => None,
    };
    let reason = reason.expect("rejected calls keep their classified record");
    let property = match error {
        LifecycleSetPositionalRemoved { property, path, .. } | LifecycleSetNotMapping { property, path, .. }
        | LifecycleSetInvalidKey { property, path, .. } => format!("{property}.{path}"),
        LifecycleWithNotMapping { property, path, .. } | LifecycleWithWholeMapping { property, path, .. }
        | LifecycleWithDynamicKey { property, path, .. } => crate::lifecycle::error::with_property_path(property, path),
        _ => property.to_string(),
    };
    let mut detail = json!({"reason": reason, "property": property});
    match error {
        // A `shell/malformed` template declares no `action`, and the value's
        // own path says where the command is written.
        LifecycleActionInvalidLongForm { source: Some(crate::lifecycle::error::ActionExprError::ShellValue(shell)), .. } => {
            detail["property"] = shell.property.clone().into();
            detail["command"] = shell.command.clone().into();
            shell.syntax.write_facts(detail.as_object_mut().expect("lifecycle facts are an object"));
        }
        LifecycleWithUnsupported { verb, .. } | LifecycleExpressionFunctionKeyValueUnsupported { verb, .. } => detail["action"] = verb.clone().into(),
        LifecycleUnknownVerb { verb, .. } => {
            detail["action"] = verb.clone().into();
            if let Some(suggestion) = crate::lifecycle::did_you_mean_verb(verb) { detail["suggestion"] = suggestion.into(); }
        }
        LifecycleUnknownEffect(_, name) => detail["name"] = name.clone().into(),
        LifecycleInvalid { unknown_field: Some(field), expected_fields, .. } => {
            detail["name"] = field.clone().into();
            if !expected_fields.is_empty() { detail["expected"] = json!(expected_fields); }
        }
        LifecycleInvalid { fault, .. } | LifecycleStackInvalidShape { fault, .. } => shape_facts(fault, &mut detail),
        LifecycleActionInvalidLongForm { action, fault, source: None | Some(crate::lifecycle::error::ActionExprError::Invalid(_)), .. } => {
            detail["action"] = action.clone().into();
            shape_facts(fault, &mut detail);
        }
        LifecycleObjectDataThroughInterpolationPositional { verb, .. } => detail["action"] = verb.clone().into(),
        LifecycleObjectDataThroughInterpolationParameter { verb, param, .. } => {
            detail["action"] = verb.clone().into();
            detail["name"] = param.clone().into();
        }
        LifecycleSetInvalidKey { key, .. } if !key.is_empty() => detail["name"] = key.clone().into(),
        LifecycleWithDynamicKey { key, .. } => detail["name"] = key.clone().into(),
        LifecycleWithWholeMapping { raw, .. } => detail["expression"] = raw.clone().into(),
        LifecycleRenamedEvent { authored, replacement, .. } => {
            detail["name"] = authored.clone().into();
            detail["replacement"] = replacement.clone().into();
        }
        LifecycleSetNotMapping { actual, .. } | LifecycleWithNotMapping { actual, .. } => detail["actual_type"] = actual.clone().into(),
        LifecycleActionPlacement { action, event, .. } => { detail["action"] = action.clone().into(); detail["event"] = event.clone().into(); }
        RemovedGrammar { removed, rule, action, .. } => {
            detail["name"] = removed.clone().into();
            detail["rule"] = rule.token().into();
            if let Some(action) = action { detail["action"] = action.clone().into(); }
        }
        LifecycleNestedSpanInLiteral { literal, nested, suggestion, .. } => {
            detail["literal"] = literal.clone().into();
            detail["expression"] = nested.clone().into();
            if let Some(suggestion) = suggestion { detail["suggestion"] = suggestion.clone().into(); }
        }
        LifecycleWhenExpressionInvalid { source, .. } => syntax_facts(&source.failure, &mut detail),
        LifecycleActionInvalidLongForm { action, source: Some(source), .. } => {
            detail["action"] = action.clone().into();
            match source {
                crate::lifecycle::error::ActionExprError::Parse(parse) => syntax_facts(&parse.failure, &mut detail),
                crate::lifecycle::error::ActionExprError::SpanParse(span) => {
                    syntax_facts(&span.source.failure, &mut detail);
                    detail["expression"] = span.expression.clone().into();
                }
                crate::lifecycle::error::ActionExprError::Invalid(_) | crate::lifecycle::error::ActionExprError::ShellValue(_) => {}
            }
        }
        LifecycleWrongArity { verb: action, fault, .. } | LifecycleInvalidArgs { action, fault, .. } => {
            detail["action"] = action.clone().into();
            shape_facts(fault, &mut detail);
        }
        LifecycleInvalidDuration { event, source, .. } => {
            detail["event"] = event.clone().into();
            if let Some(detail) = detail.as_object_mut() { source.write_facts(detail); }
        }
        _ => {}
    }
    attach(record, code, detail);
}

fn shape_facts(fault: &crate::lifecycle::error::ShapeFault, detail: &mut serde_json::Value) {
    if let Some(detail) = detail.as_object_mut() { fault.write_facts(detail); }
}

fn syntax_facts(failure: &crate::markdown::compose::expression::SyntaxFailure, detail: &mut serde_json::Value) {
    if let Some(detail) = detail.as_object_mut() {
        crate::markdown::compose::directive_failure::write_syntax_facts(failure, detail);
    }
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
    attach(&mut record, "shell/failed", json!({"reason": "execution_failed", "command": command, "exit_code": code}));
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
            // No typed cause was classified, so the event names the step
            // that failed and no rule.
            match failure {
                EvaluationFailed { property, event, .. } => ("lifecycle/invalid-value", Some(source_path.as_path()), property.clone(),
                    json!({"reason": "evaluation_failed", "event": event})),
                WithEvaluationFailed { property, path, target, .. } => ("lifecycle/invalid-value", Some(source_path.as_path()),
                    Some(crate::lifecycle::error::with_property_path(property, path)),
                    json!({"reason": "with_evaluation_failed", "target": target})),
                _ => unreachable!(),
            }
        }
        UnknownEffect { event, name } => ("lifecycle/unknown", None, None, json!({"reason": "unknown_effect", "event": event, "name": name})),
        BreakWithoutLoop { source_path, property } => ("lifecycle/not-allowed", Some(source_path.as_path()), Some(property.clone()), json!({"reason": "break_outside_loop"})),
        PrepUnavailable { source_path, property } => ("lifecycle/not-allowed", Some(source_path.as_path()), Some(property.clone()), json!({"reason": "prep_unavailable"})),
        PrepFailed { source_path, property, target, exit_code, event, .. } => {
            if event.occurrence().is_some() { info.event = event.clone(); return; }
            // The target reported no classified occurrence, so the event
            // names the target and, when it ended with one, its status.
            let mut detail = json!({"reason": "prep_failed", "action": "prep", "target": target});
            if let Some(code) = exit_code {
                detail["exit_code"] = (*code).into();
            }
            ("lifecycle/failed", Some(source_path.as_path()), Some(property.clone()), detail)
        },
        EditFailed { source_path, property, target, error } => {
            use crate::editor::EditError;
            // A failed edit keeps its typed failure as the immediate cause
            // (below) rather than copying the cause's message.
            let (code, detail) = match error.as_ref() {
                EditError::Unsupported => ("lifecycle/not-allowed", json!({"reason": "edit_unsupported"})),
                _ => {
                    let mut detail = json!({"reason": "edit_failed", "action": "edit",
                        "target": biscuit_file::to_forward_slash_string(target)});
                    edit_failure_facts(error, &mut detail);
                    ("lifecycle/failed", detail)
                }
            };
            (code, Some(source_path.as_path()), Some(property.clone()), detail)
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

/// Name an `edit` refusal that has no classified cause of its own:
/// `edit_failure` is its token and `editor` the editor it concerns. The
/// `lifecycle/failed` template words it.
pub fn edit_failure_facts(error: &crate::editor::EditError, detail: &mut Value) {
    use crate::editor::EditError;
    let (failure, editor) = match error {
        EditError::Occupied { .. } => ("occupied", None),
        EditError::NotRegularFile { .. } => ("not_regular_file", None),
        EditError::UrlRefused { .. } => ("url_refused", None),
        EditError::NoLocalTarget { .. } => ("no_local_target", None),
        EditError::StructuredOutputRefusesTerminalEditor { editor } => ("structured_output", Some(editor)),
        EditError::NoInteractiveSurface { editor, .. } => ("parallel_group_member", Some(editor)),
        EditError::NoInteractiveTerminal { editor, reason } => (reason.token(), Some(editor)),
        EditError::NoDisplaySession { editor } => ("no_display_session", Some(editor)),
        EditError::SurfaceBusy { editor } => ("surface_busy", Some(editor)),
        _ => return,
    };
    detail["edit_failure"] = failure.into();
    if let Some(editor) = editor { detail["editor"] = editor.clone().into(); }
}

/// Classify a warning whose producer raises an event and deferred no facts of
/// its own: `reason` names the warning's code, and a save that failed names
/// the file it would have written. An unclassified producer at this boundary
/// is an invariant failure that names the warning's code.
pub fn attach_warning(warning: &crate::markdown::compose::ComposeWarning, record: &mut Diagnostic) {
    if warning.routine { return; }
    let (code, mut detail) = match warning.code.as_deref() {
        Some(crate::config::load::CONFIG_NOT_SAVED_CODE) => ("system/file/not-writable", json!({"reason": "approval_not_saved", "operation": "write"})),
        Some(crate::markdown::compose::remote_fetch::RemoteFetchStats::CACHE_WARNING_CODE) => {
            ("system/file/not-writable", json!({"reason": "remote_cache_io", "operation": "write"}))
        }
        other => {
            let mut detail = json!({"invariant": "unclassified_warning", "operation": "compose"});
            if let Some(code) = other { detail["name"] = code.into(); }
            ("internal/bug", detail)
        }
    };
    if warning.code.as_deref() == Some(crate::config::load::CONFIG_NOT_SAVED_CODE)
        && let Some(file) = record.source.as_ref().and_then(|source| source.file.as_ref())
    {
        detail["path"] = biscuit_file::to_forward_slash_string(file).into();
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

/// An authored `error` directive deliberately selects a failed lifecycle
/// outcome. `event` is the host's name for the event whose stack raised it;
/// `authored` is the directive's own text; a reasonless `error` has none, and
/// `info.msg` keeps the host's default wording.
pub fn authored_error(info: &mut LifecycleErrorInfo, event: Option<&str>, authored: Option<&str>) {
    let mut record = record(info.msg.clone(), None);
    let mut detail = json!({"reason": "authored_error", "action": "error"});
    if let Some(event) = event { detail["event"] = event.into(); }
    if let Some(authored) = authored { detail["authored_message"] = authored.into(); }
    attach(&mut record, "lifecycle/failed", detail);
    info.event = record.event;
}
