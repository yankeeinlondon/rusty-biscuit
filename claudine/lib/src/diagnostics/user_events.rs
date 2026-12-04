//! Typed execution verdicts beside the legacy diagnostic contract.
//!
//! Capture at the reporting boundary once and carry the returned occurrence;
//! display text supplies evidence, never the classification discriminator.

use std::error::Error;

use chrono::{DateTime, Utc};
use claudine_catalog_types::{Quantity, SignalEvent, Unit};
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::{EventDisposition, EventFacts, EventOrigin, EventSeverity, calculate_retry_at};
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
    if severity == EventSeverity::Warn { facts.severity_override = Some(severity); }
    EventOccurrence::new(facts).expect("execution event has action metadata")
}

fn safe(text: &str) -> String { crate::secrets::mask_secrets(text).into_owned() }

/// Preserve the selected concrete error, including document-owned projectors.
pub fn selected(error: &(dyn Error + 'static)) -> Option<EventOccurrence> {
    let error: &(dyn Error + 'static) = super::select_effective_diagnostic(error)
        .map(|selected| selected.block_error() as &(dyn Error + 'static)).unwrap_or(error);
    if let Some(error) = error.downcast_ref::<crate::composition::CompositionError>() {
        return error.user_event_occurrence();
    }
    if let Some(error) = error.downcast_ref::<ClaudineError>() { return Some(from_claudine_error(error)); }
    if let Some(error) = error.downcast_ref::<HarnessError>() { return Some(from_harness_error(error)); }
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
    { return occurrence; }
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
        TemplateError(_) | LaunchContextDetection(_) | ReportingPathUnavailable(_) => ("internal/bug", Internal, Unrecoverable, json!({})),
        SystemPromptComposition(_) => ("internal/bug", Internal, Unrecoverable, json!({})),
    };
    detail["reason"] = safe(&error.to_string()).into();
    capture(code, detail, Utc::now(), origin, disposition, EventSeverity::Error)
}

/// Keep one configuration problem's own verdict and authored position.
pub fn from_config_problem(problem: &crate::config::load::ConfigProblem, at: DateTime<Utc>) -> EventOccurrence {
    let code = if problem.kind == crate::config::load::ConfigProblemKind::Syntax { "config/malformed" } else { "config/invalid-value" };
    let occurrence = capture(code, json!({"reason":safe(&problem.message), "property":problem.pointer,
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
                .into_iter().find_map(|record| record.event.occurrence().cloned()) { return occurrence; }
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

/// Restore only classifications the saved typed code and detail establish.
/// A former catch-all with no retained discriminator remains unclassified.
pub fn from_snapshot(snapshot: &super::DiagnosticSnapshot) -> Option<EventOccurrence> {
    let mut occurrence = snapshot_occurrence(&snapshot.code, &snapshot.origin, &snapshot.disposition,
        &snapshot.severity, &snapshot.detail, &snapshot.message)?;
    if let Some(cause) = &snapshot.cause
        && let Some(cause) = snapshot_occurrence(&cause.code, &cause.origin, &cause.disposition,
            &cause.severity, &cause.detail, &cause.message)
    { occurrence = occurrence.with_cause(cause); }
    Some(occurrence)
}

fn snapshot_occurrence(code: &str, origin: &str, disposition: &str, severity: &str, detail: &Value, message: &str) -> Option<EventOccurrence> {
    let replacement = darkmatter::user_events::migration::replacement(code)?;
    let code = match code {
        "cap.plan_limit" => match detail.get("limit_kind").and_then(Value::as_str) {
            Some("weekly") => "agent/plan-capped/weekly",
            Some("5-hour" | "five_hour") => "agent/plan-capped/5-hour",
            _ => "agent/plan-capped",
        },
        "auth.invalid" => "agent/not-authorized",
        "io.permission_denied" => match detail.get("operation").and_then(Value::as_str) {
            Some("read") => "system/file/not-readable",
            Some("write") => "system/file/not-writable",
            _ => "system/file/not-allowed",
        },
        _ if replacement.classifications.len() == 1 => replacement.classifications[0],
        _ => return None,
    };
    let mut detail = detail.clone();
    if !detail.is_object() { detail = json!({}); }
    detail["reason"] = safe(message).into();
    let origin = match origin { "author" => EventOrigin::Author, "caller" => EventOrigin::Caller, "environment" => EventOrigin::Environment, "provider" => EventOrigin::Provider, _ => EventOrigin::Internal };
    let disposition = match disposition { "transient" => EventDisposition::Transient, "throttled" => EventDisposition::Throttled, "needs_input" => EventDisposition::NeedsInput, "correctable" => EventDisposition::Correctable, _ => EventDisposition::Unrecoverable };
    let severity = match severity { "warn" | "warning" => EventSeverity::Warn, "info" => EventSeverity::Info, "debug" => EventSeverity::Debug, _ => EventSeverity::Error };
    Some(capture(code, detail, Utc::now(), origin, disposition, severity))
}

fn duration_millis(quantity: &Quantity) -> Option<i64> {
    let millis = match quantity.unit { Unit::DurationMillis => quantity.value, Unit::DurationSecs => quantity.value * 1000.0, _ => return None };
    (millis.is_finite() && millis >= 0.0 && millis < i64::MAX as f64).then_some(millis.round() as i64)
}

fn cap_code(timeframe: Option<&Quantity>) -> &'static str {
    match timeframe.and_then(duration_millis) {
        Some(18_000_000) => "agent/plan-capped/5-hour",
        Some(604_800_000) => "agent/plan-capped/weekly",
        _ => "agent/plan-capped",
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
            detail["limit_ms"] = json!(timeframe.as_ref().and_then(duration_millis));
            disposition = EventDisposition::Throttled;
            cap_code(timeframe.as_ref())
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
            let read = matches!(signal, PermissionDeniedRead { .. });
            detail["operation"] = if read { "read" } else { "write" }.into();
            detail["path"] = json!(path);
            detail["reason"] = message.as_deref().map(safe).into();
            origin = EventOrigin::Environment;
            if read { "system/file/not-readable" } else { "system/file/not-writable" }
        }
        StalledGeneration { message } | StepTimeout { message } => { detail["reason"] = message.as_deref().map(safe).into(); disposition = EventDisposition::Transient; "session/timed-out/silence" }
        Timeout { message } => { detail["reason"] = message.as_deref().map(safe).into(); disposition = EventDisposition::Transient; "session/timed-out/wall-clock" }
        ExitExpression { pattern, scope } => { detail["pattern"] = json!(pattern); detail["scope"] = json!(scope); "session/runaway/exit-pattern" }
        RunawayRepetition { cycle_len, repeats } => { detail["cycle_len"] = json!(cycle_len); detail["repeats"] = json!(repeats); "session/runaway/repeating" }
        RunawayVolume { lines, bytes } => { detail["lines"] = json!(lines); detail["bytes"] = json!(bytes); "session/runaway/too-much-output" }
        RepeatedStreamError { count } => { detail["count"] = json!(count); disposition = EventDisposition::Transient; "agent/malformed" }
        UnsupportedProtocolVersion { version, supported } => { detail["version"] = json!(version); detail["supported"] = json!(supported); "agent/unsupported" }
        TurnLimitReached { limit, message } => { detail["limit"] = json!(limit); detail["reason"] = message.as_deref().map(safe).into(); "session/incomplete" }
        SessionTimeLimitReached { limit } => { detail["limit_ms"] = json!(limit.as_ref().and_then(duration_millis)); disposition = EventDisposition::Transient; "session/timed-out/wall-clock" }
        Interrupted { message } => { detail["reason"] = message.as_deref().map(safe).into(); origin = EventOrigin::Caller; disposition = EventDisposition::Unrecoverable; "session/interrupted" }
        SessionTainted { cause } => { detail["reason"] = safe(cause).into(); disposition = EventDisposition::Unrecoverable; "session/incomplete" }
        HumanInputRequested { prompt } => { detail["prompt"] = prompt.as_deref().map(safe).into(); disposition = EventDisposition::NeedsInput; "session/incomplete" }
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
        "capacity_limit" => "system/network/failed",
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
        else if code.starts_with("session/timed-out") || matches!(code, "agent/exited" | "agent/malformed") { EventDisposition::Transient }
        else if matches!(code, "session/interrupted" | "session/incomplete") { EventDisposition::Unrecoverable }
        else { EventDisposition::Correctable };
    let origin = if code == "session/interrupted" { EventOrigin::Caller } else { EventOrigin::Provider };
    let severity = if code == "session/context/low" { EventSeverity::Warn } else { EventSeverity::Error };
    let retry = calculate_retry_at(at, detail.get("reset_at").and_then(Value::as_str), detail.get("retry_after_ms").and_then(Value::as_i64));
    let occurrence = capture(code, detail, at, origin, disposition, severity);
    let mut facts = occurrence.facts().clone();
    facts.retry_at = retry;
    Some(EventOccurrence::new(facts).expect("retry metadata preserves runtime facts"))
}

#[cfg(test)]
mod tests;
