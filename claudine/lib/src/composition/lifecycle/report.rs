//! The one place a lifecycle failure that no error return carries is shown.
//!
//! An event's executor records a failed action (a refused write, a failed
//! send, an editor that could not run) in its outcome. When the host's policy
//! keeps that failure out of the command's error return, because a terminal
//! phase leaves the outcome unchanged or a container folds it into an exit
//! code, the host reports it here, once, so the author still learns which
//! action failed and why.

use biscuit_terminal::terminal::Terminal;

use super::LifecycleEmitter;
use super::LifecycleSignal;
use super::context::LifecycleErrorInfo;
use super::executor::LifecycleEventOutcome;

/// Warn about a document event's action error that the run's error does not
/// carry.
///
/// An action error in `initialize` or `start` fails the document and is
/// reported as its error, so nothing is written for it here. Everywhere else
/// the warning is the failure's only trace: a terminal-phase event
/// (`success`, `failure`, `cancelled`, `finalize`, `loop`) leaves the outcome
/// unchanged, and `blocked` already runs for an earlier error, which the run
/// reports instead. An action under `no_error: true` never reaches the
/// outcome.
pub fn warn_tolerated_action_error(
    emitter: &dyn LifecycleEmitter,
    term: &Terminal,
    signal: LifecycleSignal,
    outcome: &LifecycleEventOutcome,
) {
    if matches!(signal, LifecycleSignal::Initialize | LifecycleSignal::Start) {
        return;
    }
    if let Some(error) = outcome.action_error.as_ref() {
        if let Some(occurrence) = error.event.occurrence() {
            let mut evidence = occurrence.evidence().clone();
            evidence.notes.push(format!("`{}` action failed:", signal.property_name()));
            let occurrence = occurrence.with_severity(darkmatter::user_events::EventSeverity::Warn).with_evidence(evidence);
            emitter.emit_user_event(signal, &occurrence, term);
        } else {
            let event = signal.property_name();
            emitter.emit_warn(&format!("`{event}` action failed: {}", error.msg), term);
        }
    }
}

/// Report a failure a container recorded and folded into its exit code.
///
/// `subject` identifies the container or step whose failure is reported.
/// Captured entries retain that scope as display evidence.
pub fn report_container_failure(
    emitter: &dyn LifecycleEmitter,
    term: &Terminal,
    subject: &str,
    error: &LifecycleErrorInfo,
) {
    if let Some(occurrence) = error.event.occurrence() {
        let mut evidence = occurrence.evidence().clone();
        evidence.notes.push(format!("{subject} failed:"));
        emitter.emit_user_event(LifecycleSignal::Failure, &occurrence.clone().with_evidence(evidence), term);
    } else {
        emitter.emit_error(&format!("{subject} failed: {}", error.msg), term);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::composition::LifecycleErrorInfoExt;
    use crate::composition::lifecycle::runtime::IterationSummarySignals;
    use crate::stream::summary::StreamExecutionSummary;
    use std::sync::Mutex;

    #[derive(Default)]
    struct Recorded(Mutex<Vec<(serde_json::Value, Vec<String>)>>);
    impl LifecycleEmitter for Recorded {
        fn emit_stderr(&self, _: LifecycleSignal, _: &str, _: &Terminal) {}
        fn emit_message(&self, _: &str, _: &std::path::Path, _: Option<&std::path::Path>, _: &crate::messaging::RuntimeMessagingSettings) {}
        fn emit_speech(&self, _: &str, _: biscuit_speaks::TtsConfig) {}
        fn emit_effect(&self, _: &str) {}
        fn emit_notification(&self, _: &str) {}
        fn emit_user_event(&self, _: LifecycleSignal, occurrence: &darkmatter::user_events::catalog::EventOccurrence, _: &Terminal) {
            self.0.lock().unwrap().push((serde_json::to_value(occurrence.finished()).unwrap(), occurrence.evidence().notes.clone()));
        }
    }

    /// F2/L1: lifecycle warning and container delivery retain the public event facts and scope.
    #[test]
    fn tolerated_and_container_failures_reuse_the_captured_event() {
        let reason = "the captured deadline expired";
        let mut info = LifecycleErrorInfo::from_action_failure("timeout", reason);
        info.event = IterationSummarySignals::from_summary(&StreamExecutionSummary {
            is_error: true, exit_code: 1, error_kind: Some("timeout".into()), error_message: Some(reason.into()),
            ..Default::default()
        }).event;
        let expected = info.to_value();
        assert_eq!(expected["code"], "session/timed-out/wall-clock");
        assert_eq!(expected["severity"], "error");
        assert_eq!(expected["detail"]["reason"], "timeout");
        assert_eq!(expected["detail"]["provider_message"], reason);
        let emitter = Recorded::default();
        let term = Terminal::new_optimistic(80);
        let outcome = LifecycleEventOutcome { action_error: Some(info.clone()), ..Default::default() };
        warn_tolerated_action_error(&emitter, &term, LifecycleSignal::Finalize, &outcome);
        report_container_failure(&emitter, &term, "sequence", &info);
        let records = emitter.0.lock().unwrap();
        assert_eq!(records.len(), 2);
        let mut expected_warning = expected.clone();
        expected_warning["severity"] = "warn".into();
        assert_eq!(records[0].0, expected_warning);
        assert_eq!(records[1].0, expected);
        assert!(records[0].1.contains(&"`finalize` action failed:".to_string()));
        assert!(records[1].1.contains(&"sequence failed:".to_string()));
    }
}
