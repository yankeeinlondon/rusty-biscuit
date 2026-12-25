//! Typed execution verdicts shared by public reporting and retained native diagnostics.
//!
//! Capture at the reporting boundary once and carry the returned occurrence;
//! display text supplies evidence, never the classification discriminator.

use std::error::Error;

use chrono::{DateTime, Utc};
use claudine_catalog_types::{Quantity, SignalEvent, Unit};
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::{EventApp, EventDisposition, EventFacts, EventOrigin, EventSeverity, calculate_retry_at};
use serde_json::{Value, json};

use crate::error::ClaudineError;
use crate::harness::HarnessError;
use crate::harness::error::ShellExecCause;

mod runtime_facts;

fn capture(code: &str, detail: Value, at: DateTime<Utc>, origin: EventOrigin, disposition: EventDisposition, severity: EventSeverity) -> EventOccurrence {
    EventOccurrence::new(execution_facts(code, detail, at, origin, disposition, severity)).expect("execution event has action metadata")
}

fn execution_facts(code: &str, mut detail: Value, at: DateTime<Utc>, origin: EventOrigin, disposition: EventDisposition, severity: EventSeverity) -> EventFacts {
    let detail = detail.as_object_mut().expect("execution facts are an object");
    if let Some(reason) = detail.get_mut("reason")
        && let Some(text) = reason.as_str()
    { *reason = safe(text).into(); }
    detail.retain(|_, value| !value.is_null());
    let mut facts = EventFacts::new(code.parse().expect("registered execution classification"), detail, severity, at).expect("typed execution facts serialize");
    facts.origin = Some(origin);
    facts.disposition = Some(disposition);
    facts.app = EventApp::Claudine;
    if severity == EventSeverity::Warn { facts.severity_override = Some(severity); }
    facts
}

/// Attribute an occurrence Claudine delivers to Claudine, whichever library
/// produced it. Idempotent, and it keeps the shared delivery claim.
pub fn attributed(occurrence: &EventOccurrence) -> EventOccurrence {
    occurrence.with_app(EventApp::Claudine)
}

/// A preparation's warnings as Claudine delivers them: each carried
/// occurrence is attributed once here, so every later projection (report
/// record, blocking stop, lifecycle `err`) shares the same prepared view.
pub fn attributed_warnings(
    mut warnings: Vec<darkmatter::markdown::compose::ComposeWarning>,
) -> Vec<darkmatter::markdown::compose::ComposeWarning> {
    for warning in &mut warnings {
        if let Some(occurrence) = warning.event.occurrence() {
            warning.event = attributed(occurrence).into();
        }
        if let Some(diagnostic) = warning.diagnostic.as_deref_mut()
            && let Some(occurrence) = diagnostic.event.occurrence()
        {
            diagnostic.event = attributed(occurrence).into();
        }
    }
    warnings
}

fn safe(text: &str) -> String { crate::secrets::mask_secrets(text).into_owned() }

/// The step of database work SQLite refused, as the `operation` token.
fn sqlite_operation(error: &rusqlite::Error) -> &'static str {
    use rusqlite::ErrorCode as Code;
    match error {
        rusqlite::Error::SqliteFailure(failure, _) => match failure.code {
            Code::CannotOpen | Code::NotADatabase | Code::DatabaseCorrupt => "open",
            Code::ReadOnly | Code::DiskFull | Code::ConstraintViolation | Code::TooBig => "write",
            Code::DatabaseBusy | Code::DatabaseLocked => "lock",
            _ => "query",
        },
        _ => "query",
    }
}

/// The check a refusal failed, as `rule`, with its operands masked.
fn refusal_facts(reason: &str, refusal: &crate::error::Refusal) -> Value {
    let mut facts = json!({"reason":reason, "rule":refusal.check.token()});
    if let Some(name) = &refusal.name { facts["name"] = safe(name).into(); }
    if let Some(value) = &refusal.value { facts["value"] = safe(value).into(); }
    if let Some(provider) = refusal.provider { facts["provider"] = provider.as_slug().into(); }
    facts
}

/// The operating system's account of a failed file operation: its kind token
/// and its own message, masked.
fn io_facts(reason: &str, source: &std::io::Error) -> Value {
    json!({"reason":reason, "io_kind":darkmatter::user_events::execution::io_kind_token(source.kind()), "os_error":safe(&source.to_string())})
}

/// Why repository discovery at the launch directory failed: the typed
/// operands `source` proves, and `launch_dir` where it names no path of its
/// own. Its sentence is not a fact.
pub(crate) fn launch_repository_facts(source: &sniff::SniffError, launch_dir: Option<&std::path::Path>) -> Value {
    use sniff::SniffError;
    let mut source = source;
    while let SniffError::RetainedObservation { source: retained } = source { source = retained; }
    let (mut detail, path) = match source {
        SniffError::NotARepository(path) => (json!({"reason":"not_in_repository"}), Some(path.as_path())),
        SniffError::Io(cause) => (io_facts("launch_repository_unreadable", cause), None),
        SniffError::Git { source, .. } => (json!({"reason":"launch_repository_unreadable", "git_error":safe(&source.to_string())}), None),
        SniffError::InvalidGitConfig { path, .. } | SniffError::UnsupportedMergeConfiguration { path, .. }
        | SniffError::BareRepository { path } => (json!({"reason":"launch_repository_unreadable"}), Some(path.as_path())),
        _ => (json!({"reason":"launch_repository_unreadable"}), None),
    };
    detail["operation"] = "discover-repository".into();
    if let Some(path) = launch_dir.or(path) { detail["path"] = biscuit_file::to_forward_slash_string(path).into(); }
    detail
}

/// An in-process capture for a classified producer with no native snapshot.
#[derive(Debug)]
pub struct CapturedOccurrence {
    event: EventOccurrence,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl CapturedOccurrence {
    /// Carry an occurrence from a producer that has no native snapshot.
    /// Claudine delivers it, so it is attributed once here and every later
    /// selection reads the same prepared view.
    pub fn new(event: EventOccurrence) -> Self {
        Self { event: attributed(&event), source: None }
    }

    /// Preserve the typed error behind the producer's classified view.
    #[must_use]
    pub fn with_source(mut self, source: impl Error + Send + Sync + 'static) -> Self {
        self.source = Some(Box::new(source));
        self
    }
}

impl std::fmt::Display for CapturedOccurrence {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // A typed source keeps its native message. Without one the template's
        // sentence is the only account: `reason` is a token.
        if let Some(source) = &self.source { return std::fmt::Display::fmt(source, formatter); }
        formatter.write_str(self.event.finished().message())
    }
}

impl Error for CapturedOccurrence {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|source| source as &dyn Error)
    }
}

/// Preserve the selected concrete error, including document-owned projectors.
pub fn selected(error: &(dyn Error + 'static)) -> Option<EventOccurrence> {
    selected_unattributed(error).as_ref().map(attributed)
}

/// The occurrence of a frontmatter command nothing could approve or the
/// user declined (a sequence's `$( … )` source included), at the property
/// its outermost composition wrapper located. Selection speaks for
/// the wrapped refusal, which holds no text, and the refusal is not a
/// document failure, whose report would read the wrapper.
fn located_approval_refusal(root: &(dyn Error + 'static)) -> Option<EventOccurrence> {
    use crate::composition::{CompositionError, ShellApprovalFailure};
    let mut current = Some(root);
    while let Some(cause) = current {
        if let Some(composition) = cause.downcast_ref::<CompositionError>() {
            let refused = |error: &CompositionError| matches!(
                error,
                CompositionError::ShellApprovalUnavailable { failure: ShellApprovalFailure::NoHandler, .. } | CompositionError::ShellCommandDenied { .. }
            );
            return match composition.presented() {
                CompositionError::SequenceShellFailed { source: crate::composition::SequenceShellCause::Refused { refusal, .. }, .. } => refused(refusal),
                presented => refused(presented),
            }
                .then(|| composition.located_user_event_occurrence())
                .flatten();
        }
        current = cause.source();
    }
    None
}

fn selected_unattributed(root: &(dyn Error + 'static)) -> Option<EventOccurrence> {
    let error: &(dyn Error + 'static) = super::select_effective_diagnostic(root)
        .map(|selected| selected.block_error() as &(dyn Error + 'static)).unwrap_or(root);
    if let Some(error) = error.downcast_ref::<crate::composition::CompositionError>() {
        return located_approval_refusal(root).or_else(|| error.user_event_occurrence());
    }
    if let Some(error) = error.downcast_ref::<super::RestoredDiagnostic>() {
        return error.occurrence().cloned();
    }
    if let Some(error) = error.downcast_ref::<ClaudineError>() { return Some(from_claudine_error(error)); }
    if let Some(error) = error.downcast_ref::<HarnessError>() { return Some(from_harness_error(error)); }
    let mut current = Some(error);
    while let Some(cause) = current {
        if let Some(captured) = cause.downcast_ref::<CapturedOccurrence>() {
            return Some(captured.event.clone());
        }
        if let Some(failure) = cause.downcast_ref::<crate::child_environment::ChildEnvironmentError>() {
            use crate::child_environment::ChildEnvironmentError::*;
            let (code, origin, detail) = match failure {
                NonAbsoluteHookValue { value } => ("parameters/malformed-path", EventOrigin::Caller,
                    json!({"reason": "non_absolute_hook_value", "property": crate::child_environment::AGENT_CWD_ENV, "value": safe(value), "expected_type": "absolute path"})),
                NonAbsoluteEntryDirectory { value } => ("parameters/malformed-path", EventOrigin::Caller,
                    json!({"reason": "non_absolute_entry_directory", "property": "launch-directory", "value": safe(value), "expected_type": "absolute path"})),
                CurrentDirectory { source } => {
                    let mut detail = io_facts("launch_directory_unreadable", source);
                    detail["operation"] = "capture launch directory".into();
                    ("system/file/not-readable", EventOrigin::Environment, detail)
                }
            };
            return Some(capture(code, detail, Utc::now(), origin, EventDisposition::Correctable, EventSeverity::Error));
        }
        current = cause.source();
    }
    darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error)
        .into_iter().find_map(|record| record.event.occurrence().cloned())
}

/// Classify library failures while retaining their original legacy facets.
pub fn from_claudine_error(error: &ClaudineError) -> EventOccurrence {
    use ClaudineError::*;
    use EventDisposition::{Correctable, Transient, Unrecoverable};
    use EventOrigin::{Caller, Environment, Internal, Provider};
    if let ConfigInvalid { problems } | ConfigConversion { problems } | ConfigEditRefused { problems, .. } = error
        && let Some(problem) = problems.first()
    { return from_config_problem(problem, Utc::now()); }
    if let SystemPromptComposition(error) = error
        && let Some(occurrence) = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error)
            .into_iter().find_map(|record| record.event.occurrence().cloned())
    { return attributed(&occurrence); }
    let (code, origin, disposition, detail) = match error {
        HttpError(source) => {
            let (code, reason) = if source.is_timeout() { ("system/network/slow", "timeout") }
                else if source.status().is_some() { ("system/network/error-response", "http_status") }
                else if source.is_connect() { ("system/network/unreachable", "connect_failed") }
                else { ("system/network/failed", "request_failed") };
            (code, Environment, Transient, json!({"reason":reason, "operation":"request", "status_code":source.status().map(|status| status.as_u16()), "url":source.url().map(|url| safe(url.as_str()))}))
        }
        // The URL parser's words are the only account of what is wrong.
        UrlError(source) => ("command/malformed-url", Caller, Correctable, json!({"reason":"invalid_url", "parser_message":safe(&source.to_string())})),
        Io(source) => (if source.kind() == std::io::ErrorKind::PermissionDenied { "system/file/not-allowed" } else { "system/file/not-readable" }, Environment, Correctable, io_facts("io_error", source)),
        ConfigNotFound(path) => ("config/missing-file", Caller, Correctable, json!({"reason":"config_not_found", "file":biscuit_file::to_forward_slash_string(path)})),
        JsonParse(source) => ("config/malformed", Caller, Correctable, json!({"reason":"json_parse", "parser_message":safe(&source.to_string())})),
        TomlParse(source) => ("config/malformed", Caller, Correctable, json!({"reason":"toml_parse", "parser_message":safe(&source.to_string())})),
        YamlParse(source) => ("config/malformed", Caller, Correctable, json!({"reason":"yaml_parse", "parser_message":safe(&source.to_string())})),
        PolicyNativeParse { source_id, source, .. } => ("config/malformed", Caller, Correctable, json!({"reason":"policy_native_parse",
            "policy_source":safe(source_id), "parser_message":source.as_ref().map(|cause| safe(&cause.to_string()))})),
        PolicyCliParse { provider, source, .. } => ("config/malformed", Caller, Correctable, json!({"reason":"policy_cli_parse",
            "provider":provider.as_slug(), "parser_message":source.as_ref().map(|cause| safe(&cause.to_string()))})),
        RegexError(source) => ("config/malformed", Caller, Correctable, json!({"reason":"regex_invalid", "parser_message":safe(&source.to_string())})),
        ProtectRuleParse { pattern, source } => ("config/malformed", Caller, Correctable, json!({"reason":"protect_rule_invalid",
            "value":safe(pattern), "parser_message":safe(&source.to_string())})),
        TemplateErrorWithCause { source, .. } => ("config/malformed", Caller, Correctable, json!({"reason":"template_invalid", "parser_message":safe(&source.to_string())})),
        ConfigValidationWithCause { source, .. } => match source {
            crate::error::ConfigCause::Read(cause) => ("system/file/not-readable", Caller, Correctable, io_facts("config_read", cause)),
            crate::error::ConfigCause::Json(cause) => ("config/malformed", Caller, Correctable, json!({"reason":"json_parse", "parser_message":safe(&cause.to_string())})),
            crate::error::ConfigCause::Json5(cause) => ("config/malformed", Caller, Correctable, json!({"reason":"json5_parse", "parser_message":safe(&cause.to_string())})),
            crate::error::ConfigCause::Path(simplified_schema::PropertyPathError::EmptySegment { argument, position }) => {
                ("config/malformed-path", Caller, Correctable, json!({"reason":"invalid_property_path", "path":safe(argument),
                    "path_fault":"empty_segment", "position":position}))
            }
        },
        ConfigValidation(refusal) => ("config/invalid-value", Caller, Correctable, refusal_facts("config_validation", refusal)),
        ConfigInvalid { .. } | ConfigConversion { .. } | ConfigEditRefused { .. } =>
            ("config/invalid-value", Caller, Correctable, json!({"reason":"config_invalid"})),
        ChronoParse(source) => ("config/invalid-value", Caller, Correctable, json!({"reason":"date_parse", "parser_message":source.to_string()})),
        // Nothing constructs these two; their native text is not a fact.
        ProtectInvalidPolicy(_) => ("config/invalid-value", Caller, Correctable, json!({"reason":"protect_policy_invalid"})),
        ProtectEnforcementMapping(_) => ("config/invalid-value", Caller, Correctable, json!({"reason":"protect_enforcement_mapping"})),
        PolicyBackendUnavailable(provider) => ("config/invalid-value", Caller, Correctable, json!({"reason":"policy_backend_unavailable", "provider":provider.as_slug()})),
        PolicySourceDiscovery(refusal) => ("config/invalid-value", Caller, Correctable, refusal_facts("policy_source_discovery", refusal)),
        PolicyAmbiguousContext(refusal) => ("config/invalid-value", Caller, Correctable, refusal_facts("policy_ambiguous_context", refusal)),
        InvalidReportingDateRange { from, to } => ("config/invalid-value", Caller, Correctable, json!({"reason":"invalid_date_range", "from":from, "to":to})),
        ConfigWrite { path, source } => {
            use darkmatter::config::write::ConfigWriteError;
            let mut detail = match source.as_ref() {
                ConfigWriteError::Io { source, .. } | ConfigWriteError::ReplacementFailed { source, .. } => io_facts("config_write", source),
                _ => json!({"reason":"config_write"}),
            };
            detail["write_failure"] = source.token().into();
            detail["path"] = biscuit_file::to_forward_slash_string(path).into();
            detail["operation"] = "write".into();
            ("system/file/not-writable", Environment, Correctable, detail)
        }
        LockError { path } => ("system/file/not-writable", Environment, Correctable,
            json!({"reason":"config_write", "write_failure":"lock_timeout", "path":biscuit_file::to_forward_slash_string(path), "operation":"write"})),
        PolicyApplyFailed { path, source, .. } => {
            let mut detail = source.as_ref().map_or_else(|| json!({"reason":"policy_io"}), |source| io_facts("policy_io", source));
            detail["path"] = biscuit_file::to_forward_slash_string(path).into();
            detail["operation"] = "write".into();
            ("system/file/not-writable", Environment, Correctable, detail)
        }
        LinkingError(refusal) => {
            let mut detail = json!({"reason":"linking_failed", "operation":"link", "rule":refusal.check.token()});
            if let Some(path) = &refusal.value { detail["path"] = safe(path).into(); }
            if let Some(root) = &refusal.name { detail["root"] = safe(root).into(); }
            ("system/file/not-writable", Environment, Correctable, detail)
        }
        // The database's own error has no stable token here; its sentence is not a fact.
        Sqlite(source) => ("system/file/not-readable", Environment, Correctable, json!({"reason":"database_failed",
            "operation":sqlite_operation(source), "database_error":safe(&source.to_string())})),
        SystemPromptFileNotFound(reference) => ("parameters/missing-file", Caller, Correctable,
            json!({"reason":"system_prompt_file_not_found", "reference":reference, "via":"caller"})),
        SystemPromptFileUnresolvable { reference, source } => {
            let code = match source.resolution_failure() {
                biscuit_file::ResolutionFailure::NoMatch => "parameters/missing-file",
                biscuit_file::ResolutionFailure::Io => "system/file/not-readable",
                biscuit_file::ResolutionFailure::InvalidReference | biscuit_file::ResolutionFailure::MissingContext
                | biscuit_file::ResolutionFailure::UnsupportedRemote => "parameters/malformed-path",
            };
            let reason = if code.starts_with("parameters/") { "system_prompt_file_unresolvable" } else { "invalid_file_reference" };
            (code, Caller, Correctable, json!({"reason":reason, "reference":reference, "via":"caller",
                "failure":darkmatter::markdown::errors::resolution_failure_name(source.resolution_failure())}))
        }
        ProviderNotAvailable(provider) => ("agent/not-installed", Environment, Correctable, json!({"reason":"provider_not_available", "provider":provider})),
        Adapter(source) => {
            use crate::hook_adapters::AdapterError;
            // `Message` has no typed cause; its token says so.
            let detail = match source {
                AdapterError::MissingField(field) => json!({"reason":"adapter", "failure":"missing_field", "field":field}),
                AdapterError::InvalidFieldType { field, expected } =>
                    json!({"reason":"adapter", "failure":"invalid_field_type", "field":field, "expected_type":expected}),
                AdapterError::UnknownEvent(event) => json!({"reason":"adapter", "failure":"unknown_event", "event":safe(event)}),
                AdapterError::ResponseNotSupported { provider, event } =>
                    json!({"reason":"adapter", "failure":"response_not_supported", "provider":provider.as_slug(), "event":event.as_slug()}),
                AdapterError::Message(_) => json!({"reason":"adapter", "failure":"unclassified"}),
            };
            ("agent/malformed", Provider, Transient, detail)
        }
        ProviderOverlayUnsupported { provider, reason, selector, .. } => ("agent/unsupported", Caller, Unrecoverable,
            json!({"reason":"provider_overlay_unsupported", "provider":provider.as_slug(), "activation":<&'static str>::from(*reason), "selector":selector})),
        ProviderOverlayFailed { provider, reason, stage, source } => ("agent/launch-failed", Environment, Correctable,
            json!({"reason":"provider_overlay_failed", "provider":provider.as_slug(), "activation":<&'static str>::from(*reason),
                "operation":stage.as_str(), "os_error":safe(&source.to_string())})),
        ConfigCreationNotSupported { provider } => ("command/invalid-value", Caller, Correctable,
            json!({"reason":"config_creation_unsupported", "provider":provider.as_slug()})),
        McpProviderNotSupported { provider, reason } => ("command/invalid-value", Caller, Correctable,
            json!({"reason":"mcp_unsupported", "provider":provider.as_slug(), "rule":reason.token()})),
        // Nothing constructs this; its native text is not a fact.
        PolicyUnsupportedQuery { provider, .. } => ("command/invalid-value", Caller, Correctable,
            json!({"reason":"policy_query_unsupported", "provider":provider.as_slug()})),
        PolicyUnsupportedMutation { provider, kind, .. } => ("command/invalid-value", Caller, Correctable,
            json!({"reason":"policy_mutation_unsupported", "provider":provider.as_slug(), "rule":kind.token()})),
        McpCatalogNotFound => ("config/missing-file", Caller, Correctable, json!({"reason":"mcp_catalog_not_found"})),
        McpServerNotFound { id } => ("config/invalid-value", Caller, Correctable, json!({"reason":"mcp_server_not_found", "name":id})),
        McpAliasConflict { alias, existing_id } => ("config/invalid-value", Caller, Correctable, json!({"reason":"mcp_alias_conflict", "name":alias, "other":existing_id})),
        McpAmbiguousMatch { query, candidates } => ("config/invalid-value", Caller, Correctable, json!({"reason":"mcp_ambiguous_match", "name":safe(query), "candidates":candidates})),
        McpImportConflict { name, providers } => ("config/invalid-value", Caller, Correctable, json!({"reason":"mcp_import_conflict", "name":name, "providers":providers})),
        LaunchContextDetection(source) => ("system/file/not-readable", Environment, Correctable, launch_repository_facts(source, None)),
        // An internal failure names the check that failed; its sentence is not a fact.
        TemplateError(_) => ("internal/bug", Internal, Unrecoverable, json!({"invariant":"dispatch_template_failed", "operation":"dispatch"})),
        ReportingPathUnavailable(_) => ("internal/bug", Internal, Unrecoverable, json!({"invariant":"reporting_path_unavailable", "operation":"reporting"})),
        SystemPromptComposition(_) => ("internal/bug", Internal, Unrecoverable,
            json!({"invariant":"system_prompt_composition_unclassified", "operation":"system_prompt"})),
    };
    capture(code, detail, Utc::now(), origin, disposition, EventSeverity::Error)
}

/// Keep one configuration problem's own verdict and authored position.
pub fn from_config_problem(problem: &crate::config::load::ConfigProblem, at: DateTime<Utc>) -> EventOccurrence {
    use crate::config::load::ConfigProblemKind;
    // The problem's message is Claudine's own prose; its kind, key,
    // location, and the YAML parser's own words are the facts.
    let (code, reason) = match problem.kind {
        // The legacy `config.json` is JSON5; every other configuration is YAML.
        ConfigProblemKind::Syntax if problem.file.as_deref().and_then(std::path::Path::extension).is_some_and(|extension| extension == "json") =>
            ("config/malformed", "json5_parse"),
        ConfigProblemKind::Syntax if problem.parser_message.is_some() => ("config/malformed", "yaml_syntax"),
        ConfigProblemKind::Syntax => ("config/malformed", "syntax"),
        ConfigProblemKind::UnknownKey => ("config/invalid-value", "unknown_setting"),
        _ => ("config/invalid-value", "invalid_setting"),
    };
    let property = (!problem.pointer.is_empty()).then(|| problem.pointer.clone());
    let mut detail = json!({"reason":reason, "property":property, "name":problem.unknown_key(),
        "parser_message":problem.parser_message});
    if let Some(rule) = &problem.rule { config_rule_facts(rule, &mut detail); }
    let occurrence = capture(code, detail, at,
        EventOrigin::Caller, EventDisposition::Correctable, EventSeverity::Error);
    let mut facts = occurrence.facts().clone();
    facts.location = problem.file.as_deref().map(|file| darkmatter::user_events::EventLocation {
        file: biscuit_file::to_forward_slash_string(file),
        line: problem.line.and_then(std::num::NonZeroUsize::new),
        column: problem.column.and_then(std::num::NonZeroUsize::new), section: None,
    });
    EventOccurrence::new(facts).expect("configuration placement preserves the admitted facts")
}

/// The rule a refused setting broke and its operands, by detail field name.
/// An authored value is masked and bounded before it is sent.
fn config_rule_facts(rule: &crate::config::load::ConfigRule, detail: &mut Value) {
    use crate::config::load::ConfigRule;
    const VALUE_LIMIT: usize = 80;
    detail["rule"] = rule.token().into();
    let path = |path: &std::path::Path| Value::from(biscuit_file::to_forward_slash_string(path));
    match rule {
        ConfigRule::Schema(refusal) => {
            detail["actual_type"] = refusal.actual_type.into();
            detail["value"] = refusal.value.as_deref().map(|value| {
                let masked = safe(value);
                match masked.char_indices().nth(VALUE_LIMIT) {
                    Some((end, _)) => format!("{}…", &masked[..end]),
                    None => masked,
                }
            }).into();
            detail["minimum"] = refusal.minimum.clone().into();
            detail["minimum_items"] = refusal.minimum_items.into();
            detail["pattern"] = refusal.pattern.clone().into();
            detail["missing_key"] = refusal.missing_key.clone().into();
            detail["replacement"] = refusal.replacement.clone().into();
            use darkmatter::user_events::document_schema::ValidatorRefusal;
            match &refusal.validator {
                Some(ValidatorRefusal::Words(words)) => detail["validator_message"] = safe(words).into(),
                Some(keyword) => {
                    let (field, value) = keyword.fact();
                    detail[field] = value;
                }
                None => {}
            }
        }
        ConfigRule::ExclusiveSettings { names } | ConfigRule::RequiresOneOf { names } => {
            detail["name"] = names[0].into();
            detail["other"] = names[1].into();
        }
        ConfigRule::FlatEntry { entry_kind } => detail["entry_kind"] = (*entry_kind).into(),
        ConfigRule::Unreadable { os_error } => detail["os_error"] = safe(os_error).into(),
        ConfigRule::Conversion { path: other, .. } => detail["path"] = other.as_deref().map(path).into(),
        ConfigRule::Refused(refusal) => {
            if let Some(name) = &refusal.name { detail["name"] = safe(name).into(); }
            if let Some(value) = &refusal.value { detail["value"] = safe(value).into(); }
        }
        // The token is the whole fact.
        _ => {}
    }
}

/// A harness stage proves the operation; its prose does not choose the code.
pub fn from_harness_error(error: &HarnessError) -> EventOccurrence {
    use HarnessError::*;
    let (code, detail) = match error {
        InvalidFrontmatter { source_path, property, .. } => ("parameters/invalid-type", json!({"reason":"invalid_frontmatter", "file":biscuit_file::to_forward_slash_string(source_path), "property":property})),
        InvalidTimeout { source_path, raw, .. } => ("parameters/invalid-value", json!({"reason":"invalid_timeout", "file":biscuit_file::to_forward_slash_string(source_path), "value":raw})),
        ShellCommandExecutionFailed { command, source, .. } => {
            let command = safe(command);
            match source {
                ShellExecCause::Which(_) => ("shell/failed", json!({"reason":"command_not_found", "command":command})),
                ShellExecCause::Spawn(cause) => ("shell/failed", json!({"reason":"spawn_failed", "command":command, "os_error":safe(&cause.to_string())})),
                ShellExecCause::Wait(cause) => ("shell/failed", json!({"reason":"wait_failed", "command":command, "os_error":safe(&cause.to_string())})),
                ShellExecCause::Timeout { limit, .. } => ("shell/timed-out", json!({"reason":"timeout", "command":command,
                    "timeout_ms":u64::try_from(limit.as_millis()).unwrap_or(u64::MAX)})),
            }
        }
        ShellApprovalUnavailable { command } => ("shell/not-approved/non-interactive", json!({"reason":"approval_required", "command":safe(command)})),
        ShellCommandDenied { command } => ("shell/not-approved/rejected", json!({"reason":"denied", "command":safe(command)})),
        ShellCommandBlacklisted { command, .. } => ("shell/not-approved/rejected", json!({"reason":"blacklisted", "command":safe(command)})),
        ShellPermissionsInvalid { source } => {
            if let Some(occurrence) = darkmatter::markdown::compose::report_diagnostics::config_error_diagnostics(source)
                .into_iter().find_map(|record| record.event.occurrence().cloned()) { return attributed(&occurrence); }
            ("config/invalid-value", json!({"reason":"shell_permissions_invalid"}))
        }
        RepoRootRequired { path } => ("parameters/malformed-path", json!({"reason":"repo_root_required", "reference":path})),
        PathResolutionFailed { raw, failure, .. } => (if *failure == crate::harness::PathResolutionFailure::TargetMissing { "parameters/missing-file" } else { "parameters/malformed-path" }, json!({"reason":"path_resolution_failed", "reference":raw, "failure":failure.as_str()})),
        FileReferenceUnresolvable { reference, source, .. } => {
            let (code, reason) = match source.resolution_failure() {
                biscuit_file::ResolutionFailure::NoMatch => ("parameters/missing-file", "file_reference_unresolvable"),
                biscuit_file::ResolutionFailure::Io => ("system/file/not-readable", "invalid_file_reference"),
                biscuit_file::ResolutionFailure::InvalidReference | biscuit_file::ResolutionFailure::MissingContext
                | biscuit_file::ResolutionFailure::UnsupportedRemote => ("parameters/malformed-path", "file_reference_unresolvable"),
            };
            (code, json!({"reason":reason, "reference":reference, "failure":crate::harness::error::file_reference_failure_slug(source)}))
        }
        ShellAuditParseError { source, .. } => {
            if let Some(occurrence) = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref())
                .into_iter().find_map(|record| record.event.occurrence().cloned()) { return attributed(&occurrence); }
            // Reached only when Darkmatter classified nothing: the parse
            // error's own rule, or `unparsed` for a failure of another kind.
            let mut detail = serde_json::Map::new();
            detail.insert("reason".into(), "parse_directive".into());
            match source.as_ref() {
                darkmatter::markdown::compose::shell_expansion::ShellExpansionError::ParseDirective { syntax, .. } => syntax.write_facts(&mut detail),
                _ => { detail.insert("syntax".into(), "unparsed".into()); }
            }
            ("shell/malformed", detail.into())
        }
    };
    if let InvalidTimeout { site: Some(site), .. } = error
        && let Some(file) = site.file()
    {
        // The caret is a byte the capture proved, so it is the column.
        let column = site.caret().and_then(|caret| site.source().get(..caret))
            .map(|before| before.rsplit('\n').next().unwrap_or_default().chars().count() + 1);
        let mut facts = execution_facts(code, detail, Utc::now(), EventOrigin::Author, EventDisposition::Correctable, EventSeverity::Error);
        facts.location = darkmatter::user_events::document::location(&darkmatter::findings::DiagnosticSource::at(Some(file.to_path_buf()), site.line(), column.unwrap_or(1)));
        let sources = darkmatter::user_events::source::CapturedSources { primary: Some(std::sync::Arc::clone(site)), ..Default::default() };
        // A wrapper that knows only the file must not replace the position.
        return EventOccurrence::new_with_source(facts, sources).expect("execution event has action metadata").pin_location();
    }
    capture(code, detail, Utc::now(), EventOrigin::Author, EventDisposition::Correctable, EventSeverity::Error)
}

/// Restore the verdict a native snapshot still proves. Version 1 stores no
/// observation time, so a restored occurrence is dated at restoration.
pub fn from_snapshot(snapshot: &super::DiagnosticSnapshot) -> Option<EventOccurrence> {
    if snapshot.schema_version != super::DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION { return None; }
    let at = Utc::now();
    let mut occurrence = snapshot_occurrence(&snapshot.code, &snapshot.origin, &snapshot.disposition,
        &snapshot.severity, &snapshot.detail, at)?;
    if let Some(cause) = &snapshot.cause
        && let Some(cause) = snapshot_occurrence(&cause.code, &cause.origin, &cause.disposition,
            &cause.severity, &cause.detail, at)
    { occurrence = occurrence.with_cause(cause); }
    Some(occurrence)
}

/// The length of a plan window a snapshot names by `limit_kind`.
fn persisted_limit_ms(detail: &Value) -> Option<i64> {
    match detail.get("limit_kind").and_then(Value::as_str) {
        Some("weekly") => Some(604_800_000),
        Some("5-hour" | "five_hour") => Some(18_000_000),
        _ => None,
    }
}

// These native verdicts retain enough evidence to publish after the live
// error is gone. For example, `io.read_failed` also carried invalid references
// and missing repository context, so the old code alone cannot prove a read.
fn persisted_classification(code: &str, detail: &Value) -> Option<&'static str> {
    Some(match code {
        "cap.plan_limit" => cap_code(persisted_limit_ms(detail)),
        "cap.rate_limit" => "agent/rate-limited",
        "cap.billing" => "agent/out-of-credit",
        "auth.invalid" => "agent/not-authorized",
        "auth.permission" => "agent/not-authorized/forbidden",
        "io.permission_denied" => file_access_refusal(detail.get("operation").and_then(Value::as_str)),
        "io.read_failed" if detail.get("operation").and_then(Value::as_str) == Some("read") => "system/file/not-readable",
        "io.write_failed" => "system/file/not-writable",
        "composition.invalid_file_reference" => match detail.get("failure").and_then(Value::as_str) {
            Some("invalid_syntax" | "missing_context" | "unsupported_remote") => "parameters/malformed-path",
            Some("no_match") => "parameters/missing-file",
            _ => return None,
        },
        "composition.model_required" => "agent/missing",
        "provider.unavailable" | "composition.provider_not_installed" => "agent/not-installed",
        "provider.launch_failed" | "provider.overlay_failed" => "agent/launch-failed",
        "provider.overlay_unsupported" => "agent/unsupported",
        "provider.exited" => "agent/exited",
        "provider.interrupted" => "session/interrupted",
        "provider.stream_error" => "agent/malformed",
        "provider.context_pressure" => "session/context/low",
        "provider.incomplete_subagents" => "session/incomplete",
        "timeout.step_silence" => "session/timed-out/silence",
        "timeout.wall_clock" => "session/timed-out/wall-clock",
        "runaway.exit_expression" => "session/runaway/exit-pattern",
        "runaway.repetition" => "session/runaway/repeating",
        "runaway.volume" => "session/runaway/too-much-output",
        _ => return None,
    })
}

/// One persisted verdict as an occurrence. It keeps the typed facts its
/// template declares and names the persisted code as its `reason`; the
/// snapshot's rendered message is never a fact.
fn snapshot_occurrence(native: &str, origin: &str, disposition: &str, severity: &str, detail: &Value, at: DateTime<Utc>) -> Option<EventOccurrence> {
    let code = persisted_classification(native, detail)?;
    let detail = if code.starts_with("parameters/") {
        let text = |key: &str| detail.get(key).and_then(Value::as_str).map(safe);
        json!({"reason":"invalid_file_reference", "reference":text("reference"), "property":text("property"), "failure":text("failure")})
    } else {
        let mut facts = runtime_facts::retained(code, detail);
        if code.starts_with("agent/plan-capped") && let Some(limit_ms) = persisted_limit_ms(detail) {
            facts.insert("limit_ms".into(), limit_ms.into());
        }
        facts.insert("reason".into(), native.replace('.', "_").into());
        Value::Object(facts)
    };
    let origin = match origin { "author" => EventOrigin::Author, "caller" => EventOrigin::Caller, "environment" => EventOrigin::Environment, "provider" => EventOrigin::Provider, _ => EventOrigin::Internal };
    let disposition = match disposition { "transient" => EventDisposition::Transient, "throttled" => EventDisposition::Throttled, "needs_input" => EventDisposition::NeedsInput, "correctable" => EventDisposition::Correctable, _ => EventDisposition::Unrecoverable };
    let severity = match severity { "warn" | "warning" => EventSeverity::Warn, "info" => EventSeverity::Info, "debug" => EventSeverity::Debug, _ => EventSeverity::Error };
    Some(capture(code, detail, at, origin, disposition, severity))
}

fn duration_millis(quantity: &Quantity) -> Option<i64> {
    let millis = match quantity.unit { Unit::DurationMillis => quantity.value, Unit::DurationSecs => quantity.value * 1000.0, _ => return None };
    (millis.is_finite() && millis >= 0.0 && millis < i64::MAX as f64).then_some(millis.round() as i64)
}

fn cap_code(limit_ms: Option<i64>) -> &'static str {
    match limit_ms {
        Some(18_000_000) => "agent/plan-capped/5-hour",
        Some(604_800_000) => "agent/plan-capped/weekly",
        _ => "agent/plan-capped",
    }
}

fn file_access_refusal(operation: Option<&str>) -> &'static str {
    match operation {
        Some("read") => "system/file/not-readable",
        Some("write") => "system/file/not-writable",
        _ => "system/file/not-allowed",
    }
}

/// Capture a provider signal at its original observation time.
/// Routine telemetry remains on its established stream and has no error entry.
pub fn from_signal(signal: &SignalEvent, provider: Option<&str>, at: DateTime<Utc>) -> Option<EventOccurrence> {
    use SignalEvent::*;
    let mut detail = json!({"provider":provider});
    let mut retry = None;
    let mut severity = EventSeverity::Error;
    let mut disposition = EventDisposition::Correctable;
    let mut origin = EventOrigin::Provider;
    let code = match signal {
        UsageCapped { model, timeframe, lifts_at, message, .. } => {
            detail["scope"] = serde_json::to_value(model).expect("cap scope serializes");
            detail["provider_message"] = message.as_deref().map(safe).into();
            retry = *lifts_at;
            detail["reset_at"] = json!(lifts_at.map(|time| time.to_rfc3339()));
            let limit_ms = timeframe.as_ref().and_then(duration_millis);
            detail["limit_ms"] = json!(limit_ms);
            disposition = EventDisposition::Throttled;
            cap_code(limit_ms)
        }
        RateLimited { status_code, reset_at, retry_after, message } => {
            detail["status_code"] = json!(status_code);
            detail["provider_message"] = message.as_deref().map(safe).into();
            let delay = retry_after.as_ref().and_then(duration_millis);
            detail["retry_after_ms"] = json!(delay);
            detail["reset_at"] = json!(reset_at.map(|time| time.to_rfc3339()));
            retry = calculate_retry_at(at, reset_at.as_ref().map(|time| time.to_rfc3339()).as_deref(), delay);
            disposition = EventDisposition::Throttled;
            "agent/rate-limited"
        }
        ProviderOverloaded { status_code, message } | RetriesExhausted { status_code, message, .. } => {
            detail["status_code"] = json!(status_code);
            detail["provider_message"] = message.as_deref().map(safe).into();
            if let RetriesExhausted { attempts, .. } = signal { detail["attempts"] = json!(attempts); }
            disposition = EventDisposition::Transient;
            if status_code.is_some() { "system/network/error-response" } else { "system/network/failed" }
        }
        NoFunds { message, top_up_url } => { detail["provider_message"] = message.as_deref().map(safe).into(); detail["url"] = top_up_url.as_deref().map(safe).into(); "agent/out-of-credit" }
        AuthInvalid { auth_kind, expired, message } => {
            detail["auth_kind"] = json!(auth_kind);
            detail["expired"] = json!(expired);
            detail["provider_message"] = message.as_deref().map(safe).into();
            if *expired == Some(true) { "agent/not-authorized/logged-out" } else { "agent/not-authorized" }
        }
        PermissionDeniedRead { path, message } | PermissionDeniedWrite { path, message } => {
            let operation = if matches!(signal, PermissionDeniedRead { .. }) { "read" } else { "write" };
            detail["operation"] = operation.into();
            detail["path"] = json!(path);
            detail["provider_message"] = message.as_deref().map(safe).into();
            origin = EventOrigin::Environment;
            file_access_refusal(Some(operation))
        }
        StalledGeneration { message } | StepTimeout { message } => { detail["provider_message"] = message.as_deref().map(safe).into(); disposition = EventDisposition::Transient; "session/timed-out/silence" }
        Timeout { message } => { detail["provider_message"] = message.as_deref().map(safe).into(); disposition = EventDisposition::Transient; "session/timed-out/wall-clock" }
        ExitExpression { pattern, scope } => { detail["pattern"] = json!(pattern); detail["scope"] = json!(scope); "session/runaway/exit-pattern" }
        RunawayRepetition { cycle_len, repeats } => {
            detail["cycle_len"] = json!(cycle_len);
            detail["repeats"] = json!(repeats);
            "session/runaway/repeating"
        }
        RunawayVolume { lines, bytes } => { detail["lines"] = json!(lines); detail["bytes"] = json!(bytes); "session/runaway/too-much-output" }
        RepeatedStreamError { count } => { detail["count"] = json!(count); disposition = EventDisposition::Transient; "agent/malformed" }
        UnsupportedProtocolVersion { version, supported } => { detail["version"] = json!(version); detail["supported"] = json!(supported); "agent/unsupported" }
        TurnLimitReached { limit, message } => { detail["limit"] = json!(limit); detail["provider_message"] = message.as_deref().map(safe).into(); "session/incomplete" }
        SessionTimeLimitReached { limit } => { detail["limit_ms"] = json!(limit.as_ref().and_then(duration_millis)); disposition = EventDisposition::Transient; "session/timed-out/wall-clock" }
        Interrupted { message } => { detail["provider_message"] = message.as_deref().map(safe).into(); origin = EventOrigin::Caller; disposition = EventDisposition::Unrecoverable; "session/interrupted" }
        SessionTainted { cause } => {
            match crate::signals::bespoke::unstated_taint(cause) {
                Some(taint) => detail["taint"] = taint.into(),
                None => detail["provider_message"] = safe(cause).into(),
            }
            disposition = EventDisposition::Unrecoverable;
            "session/incomplete"
        }
        HumanInputRequested { prompt } => {
            detail["prompt"] = prompt.as_deref().map(safe).into();
            disposition = EventDisposition::NeedsInput;
            "session/incomplete"
        }
        ModelCatalogDrift { unexpected, missing, .. } => { detail["count"] = json!(unexpected.len() + missing.len()); severity = EventSeverity::Warn; "agent/unknown" }
        UsageCapApproaching { .. } | AuthKindDetected { .. } | TokensConsumed { .. }
        | ModelResolved { .. } | ModelFallback { .. } | ProviderVersion { .. }
        | GenerationRetried { .. } | SessionResumable { .. } => return None,
    };
    // The verdict names its signal kind; the provider's own words travel as
    // `provider_message`.
    detail["reason"] = <&'static str>::from(signal.kind()).into();
    let mut occurrence = capture(code, detail, at, origin, disposition, severity);
    if retry.is_some() {
        let mut facts = occurrence.facts().clone();
        facts.retry_at = retry;
        occurrence = EventOccurrence::new(facts).expect("retry metadata preserves execution facts");
    }
    Some(occurrence)
}

/// The stop evidence a routine repetition notice shows. The captured event
/// sends `cycle_len` and `repeats` instead, and its template words them.
pub fn repetition_guard_message(cycle_len: usize, repeats: usize) -> String {
    format!("runaway repetition detected (cycle length {cycle_len}, {repeats} repeats)")
}

/// The runtime's registered guard label is a typed discriminator, not prose.
/// Unknown action verbs remain unclassified for their owning producer to handle.
///
/// An agent, session, or system verdict keeps only the typed members of
/// `detail` its template declares, takes `detail.provider_message` as the
/// provider's own words, and names the label as its `reason`. A
/// `detail.reason` sentence is not a fact there and is dropped.
pub fn from_runtime_kind(kind: &str, mut detail: Value, at: DateTime<Utc>) -> Option<EventOccurrence> {
    let normalized = kind.to_ascii_lowercase();
    let code = match normalized.as_str() {
        "rate_limit" | "rate_limited" | "rate_limit_error" | "rate_limit_exceeded" | "too_many_requests" | "resource_exhausted" => "agent/rate-limited",
        "quota_exceeded" | "usage_capped" | "usage_limit_reached" | "plan_limit" | "insufficient_quota" => "agent/plan-capped",
        "billing_error" | "no_funds" | "payment_required" | "credit_balance_too_low" => "agent/out-of-credit",
        "unauthorized" | "authentication_error" | "authentication_failed" | "auth_error" | "account_suspended" => "agent/not-authorized",
        "forbidden" | "permission_denied" | "permission_error" | "forbidden_error" | "access_denied" => "agent/not-authorized/forbidden",
        "invalid_api_key" => "agent/not-authorized/invalid-key",
        "missing_api_key" => "agent/not-authorized/missing-key",
        "logged_out" => "agent/not-authorized/logged-out",
        "timeout" => "session/timed-out/wall-clock",
        "step_timeout" | "step_silence" | "stalled_generation" => "session/timed-out/silence",
        "exit_expression" => "session/runaway/exit-pattern",
        "runaway_repetition" => "session/runaway/repeating",
        "runaway_volume" => "session/runaway/too-much-output",
        "repeated_stream_error" => "agent/malformed",
        "context_pressure" => "session/context/low",
        "interrupted" => "session/interrupted",
        "incomplete_subagents" => "session/incomplete",
        "launch_failed" => "agent/launch-failed",
        "capacity_limit" | "api_failure" => "system/network/failed",
        "agent_failure" => "agent/exited",
        "not_installed" => "agent/not-installed",
        "model_missing" => "agent/missing",
        "invalid_model" | "argument_rejected" => "parameters/invalid-value",
        "missing_argument" => "parameters/missing",
        "output_missing" => "output/missing",
        "output_empty" => "output/empty",
        "output_unchanged" => "output/unchanged",
        "output_invalid" => "output/invalid-value",
        "changes_missing" => "changes/missing",
        "changes_unexpected" => "changes/unexpected",
        _ => return None,
    };
    if !detail.is_object() { detail = json!({}); }
    // A parameters verdict's reason is the runtime's own kind token; its
    // message is the provider's (`native_line`) or the template's.
    if code.starts_with("parameters/") { detail["reason"] = normalized.clone().into(); }
    // A result verdict's reason is the kind token too; the summary's message
    // is the provider's own words, and its rate-limit timing is not a fact
    // these templates read.
    if code.starts_with("output/") || code.starts_with("changes/") {
        let message = detail.get("reason").and_then(Value::as_str).map(safe);
        let kept = |key: &str| detail.get(key).cloned().filter(|value| !value.is_null());
        detail = json!({"reason":normalized.clone(), "provider":kept("provider"), "model":kept("model"),
            "session_id":kept("session_id"), "exit_code":kept("exit_code"), "provider_message":message});
    }
    let retry = calculate_retry_at(at, detail.get("reset_at").and_then(Value::as_str), detail.get("retry_after_ms").and_then(Value::as_i64));
    if runtime_facts::owns(code) {
        let mut facts = runtime_facts::retained(code, &detail);
        if let Some(message) = detail.get("provider_message").and_then(Value::as_str) {
            facts.insert("provider_message".into(), safe(message).into());
        }
        facts.insert("reason".into(), normalized.clone().into());
        detail = Value::Object(facts);
    }
    let disposition = if matches!(code, "agent/rate-limited" | "agent/plan-capped") { EventDisposition::Throttled }
        else if code.starts_with("session/timed-out") || code.starts_with("system/network/") || matches!(code, "agent/exited" | "agent/malformed") { EventDisposition::Transient }
        else if code.starts_with("session/runaway/") || matches!(code, "session/interrupted" | "session/incomplete") { EventDisposition::Unrecoverable }
        else { EventDisposition::Correctable };
    let origin = match code {
        "session/interrupted" | "agent/missing" | "parameters/invalid-value" | "parameters/missing" => EventOrigin::Caller,
        "agent/not-installed" | "agent/launch-failed" => EventOrigin::Environment,
        _ => EventOrigin::Provider,
    };
    let severity = if code == "session/context/low" { EventSeverity::Warn } else { EventSeverity::Error };
    let occurrence = capture(code, detail, at, origin, disposition, severity);
    let mut facts = occurrence.facts().clone();
    facts.retry_at = retry;
    Some(EventOccurrence::new(facts).expect("retry metadata preserves runtime facts"))
}

#[cfg(test)]
mod tests;
