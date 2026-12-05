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

fn capture(code: &str, mut detail: Value, at: DateTime<Utc>, origin: EventOrigin, disposition: EventDisposition, severity: EventSeverity) -> EventOccurrence {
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
    EventOccurrence::new(facts).expect("execution event has action metadata")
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
        let facts = self.event.facts();
        formatter.write_str(facts.detail().get("reason").and_then(Value::as_str).unwrap_or(facts.classification.as_str()))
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

fn selected_unattributed(error: &(dyn Error + 'static)) -> Option<EventOccurrence> {
    let error: &(dyn Error + 'static) = super::select_effective_diagnostic(error)
        .map(|selected| selected.block_error() as &(dyn Error + 'static)).unwrap_or(error);
    if let Some(error) = error.downcast_ref::<crate::composition::CompositionError>() {
        return error.user_event_occurrence();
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
            let (code, origin, mut detail) = match failure {
                NonAbsoluteHookValue { value } => ("parameters/malformed-path", EventOrigin::Caller,
                    json!({"property": crate::child_environment::AGENT_CWD_ENV, "value": safe(value), "expected_type": "absolute path"})),
                NonAbsoluteEntryDirectory { value } => ("parameters/malformed-path", EventOrigin::Caller,
                    json!({"property": "launch-directory", "value": safe(value), "expected_type": "absolute path"})),
                CurrentDirectory { .. } => ("system/file/not-readable", EventOrigin::Environment,
                    json!({"operation": "capture launch directory"})),
            };
            detail["reason"] = failure.to_string().into();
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
    let (code, origin, disposition, mut detail) = match error {
        HttpError(source) => {
            let code = if source.is_timeout() { "system/network/slow" }
                else if source.status().is_some() { "system/network/error-response" }
                else if source.is_connect() { "system/network/unreachable" }
                else { "system/network/failed" };
            (code, Environment, Transient, json!({"operation":"request", "status_code":source.status().map(|status| status.as_u16()), "url":source.url().map(|url| safe(url.as_str()))}))
        }
        UrlError(_) => ("command/malformed-url", Caller, Correctable, json!({})),
        Io(source) => (if source.kind() == std::io::ErrorKind::PermissionDenied { "system/file/not-allowed" } else { "system/file/not-readable" }, Environment, Correctable, json!({})),
        ConfigNotFound(path) => ("config/missing-file", Caller, Correctable, json!({"file":biscuit_file::to_forward_slash_string(path)})),
        JsonParse(_) | TomlParse(_) | YamlParse(_) | PolicyNativeParse { .. } | PolicyCliParse { .. }
        | RegexError(_) | ProtectRuleParse { .. } | TemplateErrorWithCause { .. } => ("config/malformed", Caller, Correctable, json!({})),
        ConfigValidationWithCause { source, .. } => (match source {
            crate::error::ConfigCause::Read(_) => "system/file/not-readable",
            crate::error::ConfigCause::Json(_) | crate::error::ConfigCause::Json5(_) => "config/malformed",
            crate::error::ConfigCause::Path(_) => "config/malformed-path",
        }, Caller, Correctable, json!({})),
        ConfigValidation(_) | ConfigInvalid { .. } | ConfigConversion { .. }
        | ConfigEditRefused { .. } | ChronoParse(_) | ProtectInvalidPolicy(_) | ProtectEnforcementMapping(_)
        | PolicyBackendUnavailable(_) | PolicySourceDiscovery(_) | PolicyAmbiguousContext(_)
        | InvalidReportingDateRange { .. } => ("config/invalid-value", Caller, Correctable, json!({})),
        ConfigWrite { path, .. } | LockError { path } | PolicyApplyFailed { path, .. } =>
            ("system/file/not-writable", Environment, Correctable, json!({"path":biscuit_file::to_forward_slash_string(path), "operation":"write"})),
        LinkingError(_) => ("system/file/not-writable", Environment, Correctable, json!({"operation":"write"})),
        Sqlite(_) => ("system/file/not-readable", Environment, Correctable, json!({})),
        SystemPromptFileNotFound(reference) => ("parameters/missing-file", Caller, Correctable, json!({"reference":reference, "via":"caller"})),
        SystemPromptFileUnresolvable { reference, source } => {
            let code = match source.resolution_failure() {
                biscuit_file::ResolutionFailure::NoMatch => "parameters/missing-file",
                biscuit_file::ResolutionFailure::Io => "system/file/not-readable",
                biscuit_file::ResolutionFailure::InvalidReference | biscuit_file::ResolutionFailure::MissingContext
                | biscuit_file::ResolutionFailure::UnsupportedRemote => "parameters/malformed-path",
            };
            (code, Caller, Correctable, json!({"reference":reference, "via":"caller"}))
        }
        ProviderNotAvailable(provider) => ("agent/not-installed", Environment, Correctable, json!({"provider":provider})),
        Adapter(_) => ("agent/malformed", Provider, Transient, json!({})),
        ProviderOverlayUnsupported { provider, .. } => ("agent/unsupported", Caller, Unrecoverable, json!({"provider":provider.as_slug()})),
        ProviderOverlayFailed { provider, stage, .. } => ("agent/launch-failed", Environment, Correctable, json!({"provider":provider.as_slug(), "operation":stage.as_str()})),
        ConfigCreationNotSupported { .. } | McpProviderNotSupported { .. } | PolicyUnsupportedQuery { .. }
        | PolicyUnsupportedMutation { .. } => ("command/invalid-value", Caller, Correctable, json!({})),
        McpCatalogNotFound => ("config/missing-file", Caller, Correctable, json!({})),
        McpServerNotFound { .. } => ("config/invalid-value", Caller, Correctable, json!({})),
        McpAliasConflict { .. } | McpAmbiguousMatch { .. } | McpImportConflict { .. } => ("config/invalid-value", Caller, Correctable, json!({})),
        LaunchContextDetection(_) => ("system/file/not-readable", Environment, Correctable, json!({"operation":"discover-repository"})),
        TemplateError(_) | ReportingPathUnavailable(_) => ("internal/bug", Internal, Unrecoverable, json!({})),
        SystemPromptComposition(_) => ("internal/bug", Internal, Unrecoverable, json!({})),
    };
    detail["reason"] = safe(&error.to_string()).into();
    capture(code, detail, Utc::now(), origin, disposition, EventSeverity::Error)
}

/// Keep one configuration problem's own verdict and authored position.
pub fn from_config_problem(problem: &crate::config::load::ConfigProblem, at: DateTime<Utc>) -> EventOccurrence {
    let code = if problem.kind == crate::config::load::ConfigProblemKind::Syntax { "config/malformed" } else { "config/invalid-value" };
    let reason = if problem.pointer.is_empty() { safe(&problem.message) }
        else { format!("`{}`: {}", problem.pointer, safe(&problem.message)) };
    let occurrence = capture(code, json!({"reason":reason, "property":problem.pointer,
        "file":problem.file.as_deref().map(biscuit_file::to_forward_slash_string)}), at,
        EventOrigin::Caller, EventDisposition::Correctable, EventSeverity::Error);
    let mut facts = occurrence.facts().clone();
    facts.location = problem.file.as_deref().map(|file| darkmatter::user_events::EventLocation {
        file: biscuit_file::to_forward_slash_string(file),
        line: problem.line.and_then(std::num::NonZeroUsize::new),
        column: problem.column.and_then(std::num::NonZeroUsize::new), section: None,
    });
    EventOccurrence::new(facts).expect("configuration placement preserves the admitted facts")
}

/// A harness stage proves the operation; its prose does not choose the code.
pub fn from_harness_error(error: &HarnessError) -> EventOccurrence {
    use HarnessError::*;
    let (code, mut detail) = match error {
        InvalidFrontmatter { source_path, property, .. } => ("parameters/invalid-type", json!({"file":biscuit_file::to_forward_slash_string(source_path), "property":property})),
        InvalidTimeout { source_path, raw, .. } => ("parameters/invalid-value", json!({"file":biscuit_file::to_forward_slash_string(source_path), "value":raw})),
        ShellCommandExecutionFailed { source, .. } => (if matches!(source, ShellExecCause::Timeout(_)) { "shell/timed-out" } else { "shell/failed" }, json!({})),
        ShellApprovalUnavailable { command } => ("shell/not-approved/non-interactive", json!({"command":safe(command)})),
        ShellCommandDenied { command } | ShellCommandBlacklisted { command, .. } => ("shell/not-approved/rejected", json!({"command":safe(command)})),
        ShellPermissionsInvalid { source } => {
            if let Some(occurrence) = darkmatter::markdown::compose::report_diagnostics::config_error_diagnostics(source)
                .into_iter().find_map(|record| record.event.occurrence().cloned()) { return attributed(&occurrence); }
            ("config/invalid-value", json!({}))
        }
        RepoRootRequired { path } => ("parameters/malformed-path", json!({"reference":path})),
        PathResolutionFailed { raw, failure, .. } => (if *failure == crate::harness::PathResolutionFailure::TargetMissing { "parameters/missing-file" } else { "parameters/malformed-path" }, json!({"reference":raw, "failure":failure.as_str()})),
        FileReferenceUnresolvable { reference, source, .. } => (match source.resolution_failure() {
            biscuit_file::ResolutionFailure::NoMatch => "parameters/missing-file",
            biscuit_file::ResolutionFailure::Io => "system/file/not-readable",
            biscuit_file::ResolutionFailure::InvalidReference | biscuit_file::ResolutionFailure::MissingContext
            | biscuit_file::ResolutionFailure::UnsupportedRemote => "parameters/malformed-path",
        }, json!({"reference":reference})),
        ShellAuditParseError { .. } => ("shell/malformed", json!({})),
    };
    detail["reason"] = safe(&error.to_string()).into();
    capture(code, detail, Utc::now(), EventOrigin::Author, EventDisposition::Correctable, EventSeverity::Error)
}

/// Restore the verdict a native snapshot still proves. Version 1 stores no
/// observation time, so a restored occurrence is dated at restoration.
pub fn from_snapshot(snapshot: &super::DiagnosticSnapshot) -> Option<EventOccurrence> {
    if snapshot.schema_version != super::DIAGNOSTIC_SNAPSHOT_SCHEMA_VERSION { return None; }
    let at = Utc::now();
    let mut occurrence = snapshot_occurrence(&snapshot.code, &snapshot.origin, &snapshot.disposition,
        &snapshot.severity, &snapshot.detail, &snapshot.message, at)?;
    if let Some(cause) = &snapshot.cause
        && let Some(cause) = snapshot_occurrence(&cause.code, &cause.origin, &cause.disposition,
            &cause.severity, &cause.detail, &cause.message, at)
    { occurrence = occurrence.with_cause(cause); }
    Some(occurrence)
}

// These native verdicts retain enough evidence to publish after the live
// error is gone. For example, `io.read_failed` also carried invalid references
// and missing repository context, so the old code alone cannot prove a read.
fn persisted_classification(code: &str, detail: &Value) -> Option<&'static str> {
    Some(match code {
        "cap.plan_limit" => cap_code(match detail.get("limit_kind").and_then(Value::as_str) {
            Some("weekly") => Some(604_800_000),
            Some("5-hour" | "five_hour") => Some(18_000_000),
            _ => None,
        }),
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

fn snapshot_occurrence(code: &str, origin: &str, disposition: &str, severity: &str, detail: &Value, message: &str, at: DateTime<Utc>) -> Option<EventOccurrence> {
    let code = persisted_classification(code, detail)?;
    let mut detail = detail.clone();
    if !detail.is_object() { detail = json!({}); }
    detail["reason"] = safe(message).into();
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
            detail["reason"] = message.as_deref().map(safe).into();
            retry = *lifts_at;
            detail["reset_at"] = json!(lifts_at.map(|time| time.to_rfc3339()));
            let limit_ms = timeframe.as_ref().and_then(duration_millis);
            detail["limit_ms"] = json!(limit_ms);
            disposition = EventDisposition::Throttled;
            cap_code(limit_ms)
        }
        RateLimited { status_code, reset_at, retry_after, message } => {
            detail["status_code"] = json!(status_code);
            detail["reason"] = message.as_deref().map(safe).into();
            let delay = retry_after.as_ref().and_then(duration_millis);
            detail["retry_after_ms"] = json!(delay);
            detail["reset_at"] = json!(reset_at.map(|time| time.to_rfc3339()));
            retry = calculate_retry_at(at, reset_at.as_ref().map(|time| time.to_rfc3339()).as_deref(), delay);
            disposition = EventDisposition::Throttled;
            "agent/rate-limited"
        }
        ProviderOverloaded { status_code, message } | RetriesExhausted { status_code, message, .. } => {
            detail["status_code"] = json!(status_code);
            detail["reason"] = message.as_deref().map(safe).into();
            if let RetriesExhausted { attempts, .. } = signal { detail["attempts"] = json!(attempts); }
            disposition = EventDisposition::Transient;
            if status_code.is_some() { "system/network/error-response" } else { "system/network/failed" }
        }
        NoFunds { message, top_up_url } => { detail["reason"] = message.as_deref().map(safe).into(); detail["url"] = top_up_url.as_deref().map(safe).into(); "agent/out-of-credit" }
        AuthInvalid { auth_kind, expired, message } => {
            detail["auth_kind"] = json!(auth_kind);
            detail["expired"] = json!(expired);
            detail["reason"] = message.as_deref().map(safe).into();
            if *expired == Some(true) { "agent/not-authorized/logged-out" } else { "agent/not-authorized" }
        }
        PermissionDeniedRead { path, message } | PermissionDeniedWrite { path, message } => {
            let operation = if matches!(signal, PermissionDeniedRead { .. }) { "read" } else { "write" };
            detail["operation"] = operation.into();
            detail["path"] = json!(path);
            detail["reason"] = message.as_deref().map(safe).into();
            origin = EventOrigin::Environment;
            file_access_refusal(Some(operation))
        }
        StalledGeneration { message } | StepTimeout { message } => { detail["reason"] = message.as_deref().map(safe).into(); disposition = EventDisposition::Transient; "session/timed-out/silence" }
        Timeout { message } => { detail["reason"] = message.as_deref().map(safe).into(); disposition = EventDisposition::Transient; "session/timed-out/wall-clock" }
        ExitExpression { pattern, scope } => { detail["pattern"] = json!(pattern); detail["scope"] = json!(scope); "session/runaway/exit-pattern" }
        RunawayRepetition { cycle_len, repeats } => {
            detail["cycle_len"] = json!(cycle_len);
            detail["repeats"] = json!(repeats);
            detail["reason"] = repetition_guard_message(*cycle_len as usize, *repeats as usize).into();
            "session/runaway/repeating"
        }
        RunawayVolume { lines, bytes } => { detail["lines"] = json!(lines); detail["bytes"] = json!(bytes); "session/runaway/too-much-output" }
        RepeatedStreamError { count } => { detail["count"] = json!(count); disposition = EventDisposition::Transient; "agent/malformed" }
        UnsupportedProtocolVersion { version, supported } => { detail["version"] = json!(version); detail["supported"] = json!(supported); "agent/unsupported" }
        TurnLimitReached { limit, message } => { detail["limit"] = json!(limit); detail["reason"] = message.as_deref().map(safe).into(); "session/incomplete" }
        SessionTimeLimitReached { limit } => { detail["limit_ms"] = json!(limit.as_ref().and_then(duration_millis)); disposition = EventDisposition::Transient; "session/timed-out/wall-clock" }
        Interrupted { message } => { detail["reason"] = message.as_deref().map(safe).into(); origin = EventOrigin::Caller; disposition = EventDisposition::Unrecoverable; "session/interrupted" }
        SessionTainted { cause } => { detail["reason"] = safe(cause).into(); disposition = EventDisposition::Unrecoverable; "session/incomplete" }
        HumanInputRequested { prompt } => {
            detail["prompt"] = prompt.as_deref().map(safe).into();
            detail["reason"] = prompt.as_deref().map(safe).into();
            disposition = EventDisposition::NeedsInput;
            "session/incomplete"
        }
        ModelCatalogDrift { unexpected, missing, .. } => { detail["count"] = json!(unexpected.len() + missing.len()); severity = EventSeverity::Warn; "agent/unknown" }
        UsageCapApproaching { .. } | AuthKindDetected { .. } | TokensConsumed { .. }
        | ModelResolved { .. } | ModelFallback { .. } | ProviderVersion { .. }
        | GenerationRetried { .. } | SessionResumable { .. } => return None,
    };
    if detail.get("reason").is_none_or(Value::is_null) { detail["reason"] = format!("Provider signal: {}.", <&'static str>::from(signal.kind())).into(); }
    let mut occurrence = capture(code, detail, at, origin, disposition, severity);
    if retry.is_some() {
        let mut facts = occurrence.facts().clone();
        facts.retry_at = retry;
        occurrence = EventOccurrence::new(facts).expect("retry metadata preserves execution facts");
    }
    Some(occurrence)
}

/// The stop evidence shared by repetition notices and their captured event.
pub fn repetition_guard_message(cycle_len: usize, repeats: usize) -> String {
    format!("runaway repetition detected (cycle length {cycle_len}, {repeats} repeats)")
}

/// The runtime's registered guard label is a typed discriminator, not prose.
/// Unknown action verbs remain unclassified for their owning producer to handle.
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
    if detail.get("reason").is_none_or(Value::is_null) { detail["reason"] = format!("The run reported {kind}.").into(); }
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
    let retry = calculate_retry_at(at, detail.get("reset_at").and_then(Value::as_str), detail.get("retry_after_ms").and_then(Value::as_i64));
    let occurrence = capture(code, detail, at, origin, disposition, severity);
    let mut facts = occurrence.facts().clone();
    facts.retry_at = retry;
    Some(EventOccurrence::new(facts).expect("retry metadata preserves runtime facts"))
}

#[cfg(test)]
mod tests;
