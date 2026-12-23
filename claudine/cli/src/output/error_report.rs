use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::terminal::Terminal;
use claudine::composition::ProviderTail;
use claudine::harness::ProcessTermination;
use claudine::provider::Provider;
use claudine::secrets::Redactor;
use darkmatter::user_events::catalog::EventOccurrence;

use crate::commands::wrap::profile::ModelSource;
use crate::commands::wrap::provider_tail_report::{tail_names_switch, tail_redactor, tail_summary};
use crate::log;
use crate::output::native_exit::NativeExit;

/// Typed cause distilled from a provider's native (non-stream) process exit.
///
/// This is deliberately **separate** from the structured-stream
/// `stream/providers/vocabulary.rs` classification: that table classifies
/// semantic stream error *events*, whereas these are process-level exits that
/// only the wrapper observes. The two must not be conflated.
///
/// Variants are listed in classification precedence: the first that matches
/// wins, so a stronger cause is never overwritten by a weaker one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NativeCliCause {
    /// The user interrupted the run.
    Interrupted,
    /// A Claudine timeout stopped the provider.
    TimedOut,
    /// The provider binary (or a command it needed) could not be found.
    MissingBinary,
    /// An authentication or permission failure.
    AuthOrPermission,
    /// The provider's API layer reported an error.
    ApiFailure,
    /// The provider could not resolve the requested model.
    ModelNotFound { suggestions: Option<Vec<String>> },
    /// The provider rejected its argv during argument parsing. Carries the
    /// switch the diagnostic named, when it named one.
    ArgumentRejected { switch: Option<String> },
    /// A required argument was missing from the command.
    MissingArgument,
}

/// A classified exit plus the diagnostic line that decided it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NativeClassification {
    pub(crate) cause: NativeCliCause,
    /// The provider line whose signature matched; `None` for causes decided
    /// by termination or exit code alone.
    pub(crate) line: Option<String>,
    /// That line's stream already reached the terminal verbatim.
    pub(crate) line_shown: bool,
}

/// Signatures for each text-backed cause. Each entry is backed by a positive
/// and a near-miss fixture in the tests; a phrase that also occurs in
/// ordinary auth or API messages (such as a bare `invalid argument`) is not
/// a signature.
const AUTH_SIGNATURES: &[&str] = &[
    "permission denied",
    "access denied",
    "not authorized",
    "unauthorized",
    "authentication failed",
    "authentication error",
    "authentication required",
    "invalid api key",
];
const MODEL_SIGNATURES: &[&str] = &["providermodelnotfounderror", "model not found", "invalid model"];
const ARGUMENT_SIGNATURES: &[&str] = &[
    "unrecognized argument",
    "unknown flag",
    "unknown option",
    "unexpected argument",
];
const MISSING_ARGUMENT_SIGNATURES: &[&str] = &[
    "missing required argument",
    "the following required arguments were not provided",
];

/// Classify a provider's native process exit.
///
/// Precedence: interruption, timeout, missing binary,
/// authentication/permission, API failure, model not found, argument
/// rejected, missing argument. Text signatures are read from stderr, then
/// stdout. An exit that matches nothing returns `None`; so does one with no
/// captured evidence beyond its exit code.
pub(crate) fn classify_native_exit(exit: &NativeExit) -> Option<NativeClassification> {
    let decided = |cause| {
        Some(NativeClassification {
            cause,
            line: None,
            line_shown: false,
        })
    };
    if exit.termination == ProcessTermination::Interrupted
        || exit.exit_code == 130
        || exit.exit_code == 143
    {
        return decided(NativeCliCause::Interrupted);
    }
    if exit.termination == ProcessTermination::TimedOut {
        return decided(NativeCliCause::TimedOut);
    }
    if exit.termination == ProcessTermination::LaunchFailed {
        return decided(NativeCliCause::MissingBinary);
    }
    if !exit.failed() {
        return None;
    }
    let with_line = |cause, (line, shown): (&str, bool)| NativeClassification {
        cause,
        line: Some(line.to_string()),
        line_shown: shown,
    };
    if exit.exit_code == 127
        && let Some(found) = find_line(exit, |lower| {
            lower.contains("not found") || lower.contains("no such file")
        })
    {
        return Some(with_line(NativeCliCause::MissingBinary, found));
    }
    if let Some(found) = find_signature(exit, AUTH_SIGNATURES) {
        return Some(with_line(NativeCliCause::AuthOrPermission, found));
    }
    // Case-sensitive: the provider's own API-layer prefix.
    if let Some(found) = find_line_raw(exit, |line| line.contains("API Error:")) {
        return Some(with_line(NativeCliCause::ApiFailure, found));
    }
    if let Some(found) = find_signature(exit, MODEL_SIGNATURES) {
        let suggestions = exit.tails().find_map(|tail| parse_model_suggestions(&tail.text));
        return Some(with_line(NativeCliCause::ModelNotFound { suggestions }, found));
    }
    if let Some(found) = find_signature(exit, ARGUMENT_SIGNATURES) {
        let switch = extract_switch(found.0);
        return Some(with_line(NativeCliCause::ArgumentRejected { switch }, found));
    }
    if let Some(found) = find_signature(exit, MISSING_ARGUMENT_SIGNATURES) {
        return Some(with_line(NativeCliCause::MissingArgument, found));
    }
    None
}

fn find_signature<'a>(exit: &'a NativeExit, signatures: &[&str]) -> Option<(&'a str, bool)> {
    find_line(exit, |lower| signatures.iter().any(|signature| lower.contains(signature)))
}

/// The first captured line (stderr before stdout) whose lowercase form
/// satisfies `matches`, with whether its stream was shown.
fn find_line(exit: &NativeExit, matches: impl Fn(&str) -> bool) -> Option<(&str, bool)> {
    find_line_raw(exit, |line| matches(&line.to_lowercase()))
}

fn find_line_raw(exit: &NativeExit, matches: impl Fn(&str) -> bool) -> Option<(&str, bool)> {
    exit.tails().find_map(|tail| {
        tail.text
            .lines()
            .find(|line| matches(line))
            .map(|line| (line, tail.shown))
    })
}

/// The switch a rejection line names, trimmed of the quotes and punctuation
/// providers wrap it in (`'--foo'`, `"--foo"`, `--foo,`). Only the matched
/// line is read, so a switch quoted elsewhere in the output is never taken.
fn extract_switch(line: &str) -> Option<String> {
    line.split_whitespace().find_map(|candidate| {
        let trimmed =
            candidate.trim_matches(|c: char| matches!(c, '\'' | '"' | ',' | '.' | '`' | ':' | ';'));
        (trimmed.starts_with('-') && trimmed.len() > 1 && trimmed != "--")
            .then(|| trimmed.to_string())
    })
}

/// Whether [`AgentErrorReport::for_native_exit`] would attribute `exit` to
/// `tail`. A launch path that echoes provider output itself asks this first,
/// so a correlated diagnostic reaches the user once, inside the report.
pub(crate) fn attributes_to_tail(exit: &NativeExit, tail: &ProviderTail) -> bool {
    classify_native_exit(exit)
        .is_some_and(|classified| classification_attributes_to_tail(exit, tail, &classified))
}

fn classification_attributes_to_tail(
    exit: &NativeExit,
    tail: &ProviderTail,
    classified: &NativeClassification,
) -> bool {
    !tail.is_empty()
        && exit.failed()
        && match &classified.cause {
            NativeCliCause::ArgumentRejected { switch: None } => true,
            NativeCliCause::ArgumentRejected { switch: Some(switch) } => tail_names_switch(tail, switch),
            _ => false,
        }
}

/// The one report for a provider's terminal native failure, and whether it
/// attributes the failure to the forwarded tail.
#[derive(Debug, Clone)]
pub(crate) struct NativeExitReport {
    pub(crate) report: AgentErrorReport,
    pub(crate) correlated: bool,
    pub(crate) classified: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct AgentErrorReport {
    pub(crate) event: darkmatter::user_events::catalog::EventAttachment,
}

impl AgentErrorReport {
    /// Capture native exit classification, redacted evidence, and forwarded-argument attribution once.
    pub(crate) fn for_native_exit(provider: Provider, exit: &NativeExit, tail: &ProviderTail, model_source: Option<&ModelSource>) -> NativeExitReport {
        let classification = classify_native_exit(exit);
        let redactor = tail_redactor(tail);
        let correlated = classification.as_ref().is_some_and(|classified| classification_attributes_to_tail(exit, tail, classified));
        let event = native_occurrence(provider, exit, classification.as_ref(), &redactor, correlated.then_some(tail), model_source);
        NativeExitReport { report: Self { event: event.into() }, correlated, classified: classification.is_some() }
    }

    pub(crate) fn no_model_provided(provider: Provider) -> Self {
        Self { event: claudine::diagnostics::user_events::from_runtime_kind("model_missing", serde_json::json!({
            "provider":provider.as_slug(), "property":"model",
            "env_vars":claudine::provider::provider_info(provider).model_env_vars,
        }), chrono::Utc::now()).expect("registered missing model").into() }
    }

    #[allow(dead_code)]
    pub(crate) fn invalid_model(provider: Provider, exit_code: i32, model_source: Option<&ModelSource>, suggestions: Vec<String>) -> Self {
        let mut detail = serde_json::json!({
            "provider":provider.as_slug(), "exit_code":exit_code, "property":"model", "reason":"invalid_model", "suggestions":suggestions,
        });
        model_source_detail(&mut detail, model_source);
        let occurrence = claudine::diagnostics::user_events::from_runtime_kind("invalid_model", detail, chrono::Utc::now())
            .expect("registered invalid model");
        Self { event: with_suggestions(occurrence, &suggestions).into() }
    }

    #[allow(dead_code)]
    pub(crate) fn user_event(&self) -> Option<std::sync::Arc<darkmatter::user_events::UserEvent>> { self.event.finished() }

    fn text(&self, term: &Terminal) -> String {
        darkmatter::user_events::presentation::LogEntry::new(self.event.occurrence().expect("native reports retain their observation"), None)
            .with_timestamps(true).render(term)
    }

    pub(crate) fn render(&self, term: &Terminal) {
        if !self.event.occurrence().expect("native reports retain their occurrence").claim_terminal_delivery() { return; }
        log::message("");
        log::message(&self.text(term));
        log::message("");
    }
}

fn native_occurrence(provider: Provider, exit: &NativeExit, classification: Option<&NativeClassification>, redactor: &Redactor, correlated: Option<&ProviderTail>, model_source: Option<&ModelSource>) -> EventOccurrence {
    let kind = match classification.map(|classified| &classified.cause) {
        Some(NativeCliCause::Interrupted) => "interrupted",
        Some(NativeCliCause::TimedOut) => "timeout",
        Some(NativeCliCause::MissingBinary) => "not_installed",
        Some(NativeCliCause::AuthOrPermission) => "unauthorized",
        Some(NativeCliCause::ModelNotFound { .. }) => "invalid_model",
        Some(NativeCliCause::ArgumentRejected { .. }) => "argument_rejected",
        Some(NativeCliCause::MissingArgument) => "missing_argument",
        Some(NativeCliCause::ApiFailure) => "api_failure",
        None => "agent_failure",
    };
    let line = classification.and_then(|classified| classified.line.as_deref())
        .or_else(|| exit.tails().find_map(|tail| tail.text.lines().find(|line| !line.trim().is_empty())))
        .map(|line| claudine::harness::concise_message(&redactor.redact(line).to_string()));
    let shown = classification.is_some_and(|classified| classified.line_shown)
        || (classification.is_none() && exit.tails().any(|tail| tail.shown));
    let reason = if let Some(tail) = correlated {
        format!("The provider rejected forwarded arguments: {}.{}", tail_summary(tail).phrase(), if shown { " Its own message is shown above." } else { "" })
    } else if shown { "The provider reported this problem in its output above.".into() }
    else { line.clone().unwrap_or_else(|| format!("The provider exited with code {}.", exit.exit_code)) };
    let mut detail = serde_json::json!({"provider":provider.as_slug(), "exit_code":exit.exit_code, "reason":reason});
    if let Some(line) = &line { detail["native_line"] = line.clone().into(); }
    if kind == "api_failure" { detail["operation"] = "provider-request".into(); }
    let mut suggestions = Vec::new();
    if let Some(classified) = classification {
        match &classified.cause {
            NativeCliCause::ModelNotFound { suggestions: offered } => {
                suggestions = offered.clone().unwrap_or_default().into_iter().map(|value| redactor.redact(&value).to_string()).collect();
                detail["property"] = "model".into();
                model_source_detail(&mut detail, model_source);
                if !suggestions.is_empty() { detail["suggestions"] = serde_json::json!(suggestions); }
            }
            NativeCliCause::ArgumentRejected { switch: Some(switch) } => detail["option"] = redactor.redact(switch).to_string().into(),
            _ => {}
        }
    }
    // The agent, session, and network templates quote the provider's line
    // themselves and say when it was already shown.
    if matches!(kind, "timeout" | "not_installed" | "unauthorized" | "agent_failure" | "interrupted" | "api_failure") {
        if let Some(line) = &line { detail["provider_message"] = line.clone().into(); }
        if shown { detail["line_shown"] = true.into(); }
    }
    // Only the parameters templates declare these; another kind's event
    // keeps its own reason sentence.
    if matches!(kind, "argument_rejected" | "missing_argument" | "invalid_model") {
        if shown { detail["line_shown"] = true.into(); }
        if kind == "argument_rejected" && correlated.is_some() { detail["forwarded"] = true.into(); }
    }
    let mut occurrence = claudine::diagnostics::user_events::from_runtime_kind(kind, detail, chrono::Utc::now())
        .expect("native-exit classifier uses registered runtime kinds");
    let mut evidence = occurrence.evidence().clone();
    evidence.notes.push(format!("Provider: {}; exit code: {}", crate::output::capitalize_provider(provider), exit.exit_code));
    occurrence = occurrence.with_evidence(evidence);
    // A parameters template quotes `native_line` itself.
    if correlated.is_some() && !shown && kind != "argument_rejected" && let Some(line) = line {
        let mut evidence = occurrence.evidence().clone();
        evidence.notes.push(line);
        occurrence = occurrence.with_evidence(evidence);
    }
    with_suggestions(occurrence, &suggestions)
}

/// Where the model was chosen, as the typed source the template names: the
/// `via` token, and the variable or configuration file behind it.
fn model_source_detail(detail: &mut serde_json::Value, model_source: Option<&ModelSource>) {
    detail["via"] = match model_source {
        Some(ModelSource::ProviderEnv { .. }) => "environment",
        Some(ModelSource::ConfigDefault(_)) => "config",
        Some(ModelSource::CliSwitch(_)) | None => "caller",
    }.into();
    match model_source {
        Some(ModelSource::ProviderEnv { var, .. }) => detail["variable"] = (*var).into(),
        Some(ModelSource::ConfigDefault(configured)) => match &configured.source {
            claudine::provider::DefaultModelSource::File(path) => detail["file"] = biscuit_file::to_forward_slash_string(path).into(),
            claudine::provider::DefaultModelSource::Env(var) => detail["variable"] = (*var).into(),
        },
        Some(ModelSource::CliSwitch(_)) | None => {}
    }
}

fn with_suggestions(occurrence: EventOccurrence, suggestions: &[String]) -> EventOccurrence {
    if suggestions.is_empty() { return occurrence; }
    let mut evidence = occurrence.evidence().clone();
    evidence.notes.push(format!("Did you mean: {}", suggestions.join(", ")));
    occurrence.with_evidence(evidence)
}

fn parse_model_suggestions(stderr: &str) -> Option<Vec<String>> {
    let lower = stderr.to_lowercase();
    let start = lower.find("suggestions:")?;
    let bracket_start = lower[start..].find('[')?;
    let bracket_end = lower[start + bracket_start..].find(']')?;
    let inner = &stderr[start + bracket_start + 1..start + bracket_start + bracket_end];

    let mut items = Vec::new();
    let mut in_quote = false;
    let mut current = String::new();
    for ch in inner.chars() {
        if ch == '"' {
            if in_quote {
                if !current.is_empty() {
                    items.push(current.clone());
                    current.clear();
                }
                in_quote = false;
            } else {
                in_quote = true;
            }
        } else if in_quote {
            current.push(ch);
        }
    }

    if items.is_empty() { None } else { Some(items) }
}

#[cfg(test)]
mod tests;
