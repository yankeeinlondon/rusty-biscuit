//! Typed execution verdicts beside Claudine's compatibility diagnostics.

use darkmatter::findings::{Diagnostic as Record, DiagnosticSource, Severity};
use darkmatter::user_events::catalog::EventOccurrence;
use darkmatter::user_events::{EventDisposition, EventOrigin};
use serde_json::json;

use super::{CompositionError, MarkdownLoadCause, ShellApprovalFailure};
use crate::composition::report_diagnostics::{ReportContext, failure_diagnostics};
use crate::diagnostics::Diagnostic;

impl CompositionError {
    /// The selected typed occurrence; collected checks and typed document wrappers
    /// retain the occurrence already observed by their original producer.
    pub fn user_event_occurrence(&self) -> Option<EventOccurrence> {
        match self {
            Self::SequenceTaskPromptLaunch { event, .. } | Self::LifecyclePrepFailed { event, .. }
            | Self::LoopIterationFailed { event, .. } if event.occurrence().is_some() => return event.occurrence().cloned(),
            Self::CheckFailed { report, cause } => {
                let records = report.diagnostics();
                return records.iter().find(|record| record.severity == Severity::Error)
                    .and_then(|record| record.event.occurrence().cloned())
                    .or_else(|| cause.user_event_occurrence());
            }
            Self::WithFrontmatter { inner, .. } | Self::LifecycleEvaluationAlreadyEmitted { inner } => return inner.user_event_occurrence(),
            _ => {}
        }
        failure_diagnostics(self, &ReportContext::default()).into_iter()
            .find_map(|record| record.event.occurrence().cloned())
    }

    /// Attach a typed verdict after the report boundary proves its authored site.
    pub fn attach_user_event(&self, record: &mut Record) {
        let error = self.presented();
        if matches!(error, Self::InlineBaselineUnstampable { .. } | Self::AtomicWriteFailed { .. } | Self::InlineRollbackFailed { .. }) {
            record.event = Default::default();
        } else if record.event.occurrence().is_some() { return; }
        match error {
            Self::SequenceTaskPromptLaunch { event, snapshot, .. } | Self::LifecyclePrepFailed { event, snapshot, .. }
            | Self::LoopIterationFailed { event, snapshot, .. } => {
                if let Some(occurrence) = event.occurrence().cloned().or_else(|| snapshot.as_deref().and_then(crate::diagnostics::user_events::from_snapshot)) {
                    record.event = occurrence.into();
                    darkmatter::user_events::document::refresh(record);
                    return;
                }
                if let Self::LoopIterationFailed { exit_reason: Some(kind), reason, .. } = error
                    && let Some(occurrence) = crate::diagnostics::user_events::from_runtime_kind(kind, json!({"reason":reason}), chrono::Utc::now())
                {
                    record.event = occurrence.into();
                    darkmatter::user_events::document::refresh(record);
                    return;
                }
            }
            Self::PreFlightShellAuditFailed { source } => {
                record.event = crate::diagnostics::user_events::from_harness_error(source).into();
                darkmatter::user_events::document::refresh(record);
                return;
            }
            Self::SequenceShellFailed { source: super::SequenceShellCause::Approval(source), .. } => {
                record.event = crate::diagnostics::user_events::from_harness_error(source).into();
                darkmatter::user_events::document::refresh(record);
                return;
            }
            Self::SequenceShellFailed { source: super::SequenceShellCause::Refused { refusal, .. }, .. } => {
                refusal.attach_user_event(record);
                return;
            }
            _ => {}
        }
        if let Self::SchemaLoad { diagnostics, .. } | Self::SchemaParse { diagnostics, .. }
            | Self::SchemaSlotFailed { slots: diagnostics, .. } = error
            && let Some(occurrence) = diagnostics.iter().find_map(|record| record.event.occurrence())
        {
            record.event = occurrence.clone().into();
            darkmatter::user_events::document::refresh(record);
            return;
        }
        if let Self::SequenceContainerSchemaViolation { diagnostic, .. } = error {
            record.event = diagnostic.event.clone();
            darkmatter::user_events::document::refresh(record);
            return;
        }
        if let Self::SequenceTaskProviderSelection { problem, .. } = error
            && let super::SequenceTaskProviderProblem::Evaluation(cause) = problem.as_ref()
        {
            let records = darkmatter::markdown::compose::report_diagnostics::error_diagnostics(cause);
            if let Some(occurrence) = records.iter().find_map(|record| record.event.occurrence()) {
                record.event = occurrence.clone().into();
                darkmatter::user_events::document::refresh(record);
                return;
            }
        }
        // A wrapper does not invent a second category for a document check.
        let typed = match error {
            Self::ComposeFailed(source) | Self::PreFlightDiscoveryFailed(source)
            | Self::FrontmatterParse(source) | Self::InlineArtifactEditFailed(source)
            | Self::InlineHashMalformed(source) => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source),
            Self::InlinePromptDirectiveFailed { cause: Some(source), .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref()),
            Self::ShellExpansionFailed { error, .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error.as_ref()),
            Self::SequenceList { error, .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error),
            Self::LifecycleCallRejected { source, .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref()),
            Self::SequenceDeclarationLoad { source, .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref()),
            Self::SequenceShellLateValue { source, .. } | Self::SequenceShellResolution { source: Some(source), .. } => darkmatter::markdown::compose::report_diagnostics::error_diagnostics(source.as_ref()),
            Self::LifecycleEvaluationError { .. } | Self::LoopExpressionInvalid { .. }
            | Self::LoopActionExpressionInvalid { .. } | Self::SequenceExpressionFailed { .. }
            | Self::TaskWhenEvaluationFailed { .. } | Self::LoopEvaluationFailed { .. }
            | Self::SequenceTaskValueResolution { .. } | Self::ResolutionContext(_) => {
                darkmatter::markdown::compose::report_diagnostics::error_diagnostics(error)
            }
            _ => Vec::new(),
        };
        if let Some(occurrence) = typed.iter().find_map(|record| record.event.occurrence()) {
            record.event = occurrence.clone().into();
            darkmatter::user_events::document::refresh(record);
            return;
        }
        let mut detail = json!({"reason": error.to_string(), "context": error.detail()});
        if let Some(context) = detail["context"].as_object_mut() { context.retain(|_, value| !value.is_null()); }
        if let Some(property) = error.sequence_site().and_then(|site| site.property.clone()) { detail["property"] = property.into(); }
        if let Some(file) = record.source.as_ref().and_then(|source| source.file.as_deref()) {
            detail["file"] = biscuit_file::to_forward_slash_string(file).into();
        }
        match error {
            Self::SequenceStepNameMissing { .. } | Self::SequenceOperatorEmptyName { .. } => detail["key"] = "name".into(),
            Self::SequenceStepNotExecutable { .. } => detail["key"] = "executable".into(),
            Self::SequenceUndefined { .. } | Self::MarkdownSequenceWithoutAction { .. } => detail["key"] = "sequence".into(),
            Self::PromptPropertyMissing | Self::PromptPropertyWrongType(_) => detail["property"] = "prompt".into(),
            Self::AtomicWriteFailed { path, .. } | Self::InlineRollbackFailed { path, .. } => {
                detail["file"] = biscuit_file::to_forward_slash_string(path).into();
                detail["operation"] = "write".into();
            }
            Self::InlineArtifactUnreadable { path, .. } => {
                detail["file"] = biscuit_file::to_forward_slash_string(path).into();
                detail["operation"] = "read".into();
            }
            Self::InlineBaselineUnstampable { path, source } => {
                detail["file"] = biscuit_file::to_forward_slash_string(path).into();
                if matches!(source.as_ref(), darkmatter::markdown::MarkdownError::FileLoad(_)) {
                    detail["operation"] = "write".into();
                }
                if record.source.is_none() { record.source = Some(DiagnosticSource::file_only(Some(path.clone()))); }
            }
            Self::LaunchRepositoryUnreadable { launch_dir, .. } => {
                detail["file"] = biscuit_file::to_forward_slash_string(launch_dir).into();
                detail["operation"] = "discover-repository".into();
            }
            Self::SequenceSourceRead { path, .. } => {
                detail["file"] = biscuit_file::to_forward_slash_string(path).into();
                detail["operation"] = "read".into();
            }
            Self::SequenceReferenceResolution { reference, .. } => {
                detail["reference"] = reference.clone().into();
                detail["operation"] = "resolve".into();
            }
            Self::ShellCommandDenied { command, source_file, line, property }
            | Self::ShellApprovalUnavailable { command, source_file, line, property, .. } => {
                detail["command"] = command.clone().into();
                detail["file"] = biscuit_file::to_forward_slash_string(source_file).into();
                if let Some(property) = property { detail["property"] = property.clone().into(); }
                if record.source.is_none() {
                    record.source = Some(if *line == 0 { DiagnosticSource::file_only(Some(source_file.clone())) }
                        else { DiagnosticSource::at(Some(source_file.clone()), *line, 1) });
                }
            }
            _ => {}
        }
        let code = classification(error);
        darkmatter::user_events::document::attach(record, code, detail, true);
        let occurrence = record.event.occurrence().expect("the typed execution verdict was attached");
        let mut facts = occurrence.facts().clone();
        facts.origin = Some(match code.split('/').next().expect("registered classification") {
            "internal" => EventOrigin::Internal,
            "system" => EventOrigin::Environment,
            "command" => EventOrigin::Caller,
            _ => match error {
                Self::LoopIterationFailed { .. } | Self::LoopRateLimited { .. } | Self::SequenceTaskPromptFailed { .. }
                | Self::CompletionBodyUnchanged { .. } | Self::CompletionSchemaFailed { .. }
                | Self::InlineAgentFrontmatterRejected { .. } => EventOrigin::Provider,
                Self::LoopInterrupted { .. } | Self::AutocompleteCancelled { .. } => EventOrigin::Caller,
                _ => match error.origin() {
                    crate::diagnostics::Origin::Author => EventOrigin::Author,
                    crate::diagnostics::Origin::Caller => EventOrigin::Caller,
                    crate::diagnostics::Origin::Provider => EventOrigin::Provider,
                    crate::diagnostics::Origin::Environment => EventOrigin::Environment,
                    crate::diagnostics::Origin::Internal => EventOrigin::Internal,
                },
            },
        });
        facts.disposition = Some(match code {
            "internal/bug" => EventDisposition::Unrecoverable,
            "agent/rate-limited" => EventDisposition::Throttled,
            "system/network/unreachable" => EventDisposition::Transient,
            _ => EventDisposition::Correctable,
        });
        if let Self::LoopRateLimited { reset_at, .. } = error { facts.retry_at = *reset_at; }
        record.event = EventOccurrence::new(facts).expect("execution facts have action metadata")
            .with_evidence(occurrence.evidence().clone()).into();
    }
}

fn classification(error: &CompositionError) -> &'static str {
    use CompositionError as E;
    match error {
        E::ShellApprovalUnavailable { failure: ShellApprovalFailure::Blacklisted(_), .. } => "shell/not-approved/rejected",
        E::MarkdownLoad { source: MarkdownLoadCause::Read(_), .. } => "system/file/not-readable",
        E::MarkdownLoad { source: MarkdownLoadCause::Yaml(_), .. } => "frontmatter/malformed",
        E::InvalidFileReference { context, source } => {
            let schema = context.property == "$schema" || context.property.starts_with("$schema.");
            use crate::harness::error::PathResolutionFailure;
            let failure = match source {
                crate::harness::HarnessError::PathResolutionFailed { failure, .. } => Some(match failure {
                    PathResolutionFailure::EmptyReference => biscuit_file::ResolutionFailure::InvalidReference,
                    PathResolutionFailure::NoSourceParent => biscuit_file::ResolutionFailure::MissingContext,
                    PathResolutionFailure::TargetMissing => biscuit_file::ResolutionFailure::NoMatch,
                }),
                crate::harness::HarnessError::FileReferenceUnresolvable { source, .. } => Some(source.resolution_failure()),
                _ => None,
            };
            match failure {
                Some(biscuit_file::ResolutionFailure::NoMatch) => if schema { "schema/missing-file" } else { "sequence/missing-file" },
                Some(biscuit_file::ResolutionFailure::Io) => if schema { "schema/not-readable" } else { "system/file/not-readable" },
                Some(biscuit_file::ResolutionFailure::InvalidReference | biscuit_file::ResolutionFailure::UnsupportedRemote) => if schema { "schema/malformed-path" } else { "parameters/malformed-path" },
                Some(biscuit_file::ResolutionFailure::MissingContext) | None => "internal/bug",
            }
        }
        E::InlineBaselineUnstampable { source, .. } => match source.as_ref() {
            darkmatter::markdown::MarkdownError::FileLoad(_) => "system/file/not-writable",
            darkmatter::markdown::MarkdownError::FrontmatterParse { .. }
            | darkmatter::markdown::MarkdownError::FrontmatterFenceMismatch { .. }
            | darkmatter::markdown::MarkdownError::FrontmatterMerge(_) => "frontmatter/malformed",
            _ => "internal/bug",
        },
        E::LifecycleInvalid { unknown_field: Some(_), .. } => "lifecycle/unknown",
        E::LifecycleActionInvalidLongForm { source: Some(super::ActionExprError::Parse(_) | super::ActionExprError::SpanParse(_)), .. } => "expression/malformed",
        E::ResolutionContext(darkmatter::markdown::compose::ContextBuildError::Discovery { .. }) => "system/file/not-readable",
        E::SequenceDefaultValuesInvalid { key: Some(_), .. } => "sequence/not-allowed",
        E::SequenceTaskProviderSelection { problem, .. } => match problem.as_ref() {
            super::SequenceTaskProviderProblem::Unresolvable { state, .. } => agent_state(state),
            super::SequenceTaskProviderProblem::WrongType { .. } => "parameters/invalid-type",
            super::SequenceTaskProviderProblem::Evaluation(_) => "expression/invalid-type",
            super::SequenceTaskProviderProblem::Circular(_) => "expression/not-allowed",
            super::SequenceTaskProviderProblem::EmptyAgentList => "parameters/invalid-value",
        },
        E::AgentResolutionFailed { state, .. } => agent_state(state),
        E::SequenceReferenceResolution { source, .. } => match source {
            super::SequenceLoadCause::Reference(source) => match source.resolution_failure() {
                biscuit_file::ResolutionFailure::NoMatch => "sequence/missing-file",
                biscuit_file::ResolutionFailure::InvalidReference => "parameters/malformed-path",
                biscuit_file::ResolutionFailure::UnsupportedRemote => "sequence/not-allowed",
                biscuit_file::ResolutionFailure::Io => "system/file/not-readable",
                biscuit_file::ResolutionFailure::MissingContext => "internal/bug",
            },
            super::SequenceLoadCause::NotFound { .. } => "sequence/missing-file",
            super::SequenceLoadCause::HomeDir => "parameters/malformed-path",
            super::SequenceLoadCause::Read(_) => "system/file/not-readable",
            super::SequenceLoadCause::Yaml(_) | super::SequenceLoadCause::Json5(_)
            | super::SequenceLoadCause::JsonLine { .. } | super::SequenceLoadCause::DuplicateKey { .. }
            | super::SequenceLoadCause::Frontmatter(_) => "frontmatter/malformed",
            super::SequenceLoadCause::Schema(_) => "schema/malformed",
        },
        E::SequenceShellFailed { source: super::SequenceShellCause::Unavailable, .. } => "shell/not-approved/non-interactive",
        E::SequenceGroupCatalogLookup { failure, .. } => match failure {
            super::GroupCatalogFailure::Missing => "sequence/missing",
            super::GroupCatalogFailure::Duplicate => "sequence/conflict",
            super::GroupCatalogFailure::NotObject => "sequence/invalid-type",
        },
        E::PreFlightStateBuildFailed { .. } => "parameters/invalid-type",
        E::SequenceContainerSchemaViolation { .. } => "parameters/invalid-value",
        E::SequenceTaskPromptLaunch { .. } => "agent/launch-failed",
        E::SequenceTaskPromptFailed { .. } => "agent/exited",
        E::SequenceShellTargetIdentity { .. } => "expression/not-allowed",
        E::InvalidReference { .. }
        | E::AutocompleteNoMatches { .. } => "parameters/malformed-path",
        E::FileNotFound(..)
        | E::FileReferenceNoMatch { .. }
        | E::UnresolvedFileReference { .. } => "parameters/missing-file",
        E::PromptPropertyWrongType(..)
        | E::AgentHintWrongType(..)
        | E::ModelHintWrongType(..)
        | E::InteractiveHintWrongType(..)
        | E::YoloHintWrongType(..)
        | E::InvalidIncrementType { .. }
        | E::InvalidDecrementType { .. } => "parameters/invalid-type",
        E::UnsupportedInteractiveSchema { .. }
        | E::AutocompleteOverCap { .. } => "parameters/invalid-value",
        E::PromptPropertyMissing
        | E::MissingProperties { .. }
        | E::SequenceMissingProperties { .. } => "parameters/missing",
        E::AgentHintAmbiguous { .. } => "parameters/ambiguous",
        E::RemovedValidationKey { .. } => "parameters/removed",
        E::InlineComposeSequenceMismatch { .. }
        | E::AutocompleteNotInteractive => "command/invalid-value",
        E::NotMarkdown(..) => "command/invalid-type",
        E::LoopMaxIterationsEnvInvalid { .. } => "config/invalid-value",
        E::ModelRequired { .. }
        | E::ModelSelectionFailed { .. }
        | E::NoRunnableProviders
        | E::SelectionUnavailable { .. }
        | E::InteractiveSelectionRequired => "agent/missing",
        E::AgentHintInvalid(..) => "agent/unknown",
        E::LoopIterationFailed { .. } => "agent/exited",
        E::LoopRateLimited { .. } => "agent/rate-limited",
        E::InlineAgentFrontmatterRejected { .. }
        | E::CompletionSchemaFailed { .. } => "output/invalid-value",
        E::CompletionBodyUnchanged { .. } => "output/unchanged",
        E::InlineArtifactUnreadable { .. }
        | E::LaunchRepositoryUnreadable { .. }
        | E::SequenceSourceRead { .. } => "system/file/not-readable",
        E::InlineRollbackFailed { .. }
        | E::AtomicWriteFailed { .. } => "system/file/not-writable",
        E::InsufficientFilePermissions { .. } => "system/file/not-allowed",
        E::SequenceSourceParse { .. }
        | E::FrontmatterParse(..) => "frontmatter/malformed",
        E::SchemaParse { .. } => "schema/malformed",
        E::SchemaLoad { .. } => "schema/missing-file",
        E::SchemaValidation { .. } => "schema/invalid-type",
        E::SchemaSlotFailed { .. } => "schema/not-approved",
        E::InlinePromptDirectiveFailed { .. } => "directive/malformed",
        E::LifecycleSayConflict(..)
        | E::LifecycleMultipleLifecycleActions { .. } => "lifecycle/conflict",
        E::InteractiveTimeoutConflict { .. } => "session/conflict",
        E::ProviderTailMismatch(..) | E::InlineInteractiveUnsupported { .. } => "agent/unsupported",
        E::LifecycleUnknownEffect(..)
        | E::LifecycleUnknownVerb { .. } => "lifecycle/unknown",
        E::LifecycleInvalid { .. }
        | E::LifecycleStackInvalidShape { .. }
        | E::LifecycleActionInvalidShortForm { .. }
        | E::LifecycleActionInvalidLongForm { .. }
        | E::LifecycleSetNotMapping { .. }
        | E::LifecycleWithNotMapping { .. }
        | E::LifecycleObjectDataThroughInterpolationPositional { .. }
        | E::LifecycleObjectDataThroughInterpolationParameter { .. } => "lifecycle/invalid-type",
        E::LifecycleSetInvalidKey { .. }
        | E::LifecycleCancellationRecovery { .. }
        | E::LoopInvalid { .. }
        | E::LoopMaxTemplateInvalid { .. }
        | E::LoopRateLimitPolicyNotAccepted { .. }
        | E::InvalidAction { .. } => "lifecycle/invalid-value",
        E::LifecycleWrongArity { .. } | E::LifecycleInvalidArgs { .. } => "expression/arguments/invalid-value",
        E::RemovedGrammar { .. }
        | E::LifecycleSetPositionalRemoved { .. }
        | E::LifecycleShortFormRemoved { .. }
        | E::LifecycleRenamedEvent { .. } => "lifecycle/removed",
        E::LifecycleActionPlacement { .. }
        | E::LifecycleActionOrder { .. }
        | E::LifecycleWithUnsupported { .. }
        | E::LifecycleResumeWithoutSession { .. }
        | E::LifecycleResumeIncompatible { .. }
        | E::LifecycleSetupPhaseRecoveryUnsupported { .. }
        | E::LifecycleDeferNotImplemented { .. }
        | E::LifecycleBreakWithoutLoop { .. }
        | E::LifecyclePrepUnavailable { .. }
        | E::WhenMisplaced { .. }
        | E::LoopActionWriteRefused { .. }
        | E::LifecycleExpressionFunctionKeyValueUnsupported { .. } => "lifecycle/not-allowed",
        E::LifecyclePrepFailed { .. }
        | E::LifecycleEditFailed { .. }
        | E::LifecycleRequeueEnqueueFailed { .. }
        | E::LifecycleProxyTargetBootstrapFailed { .. }
        | E::LifecycleInitializeFailed { .. }
        | E::LifecycleLoopGateFailed { .. } => "lifecycle/failed",
        E::SequenceExclusiveExecutable { .. }
        | E::SequenceWriteBackCollision { .. }
        | E::SequenceReferenceCycle { .. }
        | E::LifecyclePrepCycle { .. }
        | E::LifecycleProxyCycle { .. }
        | E::SequenceOperationMismatch { .. } => "sequence/conflict",
        E::SequenceSourceShape { .. }
        | E::SequenceExternalWrongType { .. }
        | E::SequenceStepNameWrongType { .. }
        | E::SequenceDefaultValuesInvalid { .. }
        | E::SequenceOffsetNotAList { .. }
        | E::SequenceOperatorItemNotObject { .. }
        | E::SequenceNullItem { .. }
        | E::SequenceDeclarationShape { .. }
        | E::SequenceGroupInvalid { .. }
        | E::SequenceTaskTimeoutInvalid { .. }
        | E::SequenceTaskInvalidSideEffect { .. }
        | E::SequenceInvalid { .. } => "sequence/invalid-type",
        E::SequenceEmpty { .. }
        | E::SequenceStepNameMissing { .. }
        | E::SequenceOffsetMissing { .. }
        | E::SequenceOperatorMissingField { .. }
        | E::SequenceOperatorEmptyName { .. }
        | E::SequenceUndefined { .. }
        | E::SequenceStepNotExecutable { .. }
        | E::MarkdownSequenceWithoutAction { .. }
        => "sequence/missing",
        E::SequenceReservedTemplateKey { .. }
        | E::SequenceTaskOptionInvalid { .. }
        | E::SequenceTaskTargetInvalid { .. }
        | E::SequenceReservedStateKey { .. }
        | E::SequenceUnknownTaskField { .. }
        | E::SequenceSourceSyntax { .. }
        | E::SequenceUnknownOperator { .. }
        | E::SequenceOperatorArity { .. }
        | E::SequenceOffsetUnsupported { .. }
        | E::SequenceDeclarationMisplaced { .. }
        | E::SequenceReferenceInvalid { .. }
        | E::SequenceNestedSequence { .. }
        | E::MarkdownRowAction { .. }
        | E::ListNotRunnable { .. }
        | E::SequenceUnsupportedConstruct { .. }
        | E::SequenceTaskWithReserved { .. }
        | E::SequenceTaskUnsupported { .. }
        | E::SequenceInteractiveRejected { .. } => "sequence/not-allowed",
        E::SequenceDeclarationLoad { .. } => "sequence/missing-file",
        E::LifecycleWhenExpressionInvalid { .. }

        | E::TaskWhenInvalid { .. }
        | E::LoopExpressionInvalid { .. }
        | E::LoopActionExpressionInvalid { .. }
        | E::SequenceExpressionFailed { .. }
        | E::LifecycleCallRejected { .. } => "expression/malformed",
        E::LifecycleErrNotAvailable { .. }
        | E::LifecycleWithWholeMapping { .. }
        | E::LifecycleWithDynamicKey { .. }
        | E::LifecycleShellTemplateRefused { .. }
        | E::SequenceShellLateBinding { .. } => "expression/not-allowed",
        E::LifecycleWithEvaluationFailed { .. }
        | E::TaskWhenEvaluationFailed { .. }
        | E::LoopEvaluationFailed { .. }
        | E::LifecycleEvaluationError { .. }
        | E::SequenceTaskValueResolution { .. } => "expression/invalid-type",
        E::LifecycleNestedSpanInLiteral { .. } => "interpolate/not-allowed",
        E::ShellApprovalUnavailable { .. }
        | E::SequenceShellApprovalChanged { .. } => "shell/not-approved/non-interactive",
        E::ShellCommandDenied { .. } => "shell/not-approved/rejected",
        E::ShellExpansionFailed { .. }
        | E::SequenceShellFailed { .. }
        | E::SequenceTaskShellExit { .. }
        | E::SequenceTaskShellSpawn { .. }
        | E::SequenceTaskShellWait { .. }
        | E::SequenceTaskShellIsolation { .. }
        | E::LifecycleShellResolution { .. }
        | E::SequenceShellResolution { .. } => "shell/failed",
        E::SequenceTaskShellTimeout { .. } => "shell/timed-out",
        E::SequenceTaskShellRunaway { .. } => "session/runaway",
        E::LoopLimitExceeded { .. } => "loop/never-ends",
        E::LoopInterrupted { .. }
        | E::AutocompleteCancelled { .. } => "session/interrupted",
        E::ComposedBodyEmpty { .. } => "body/empty",
        E::ResolutionContext(..)
        | E::InlineGuardMissing { .. }
        | E::InlineHashMalformed(..)
        | E::InlineArtifactEditFailed(..)
        | E::PreFlightFailed(..)


        | E::SequenceShellLateValue { .. }
        | E::LifecycleTransitionUnownedAtStage { .. }
        | E::LifecycleProxyWithoutOwningCoordinator { .. }
        | E::ComposeFailed(..)
        | E::PreFlightDiscoveryFailed(..)
        | E::PreFlightShellAuditFailed { .. }
        | E::MarkdownLoad { .. }
        | E::SequenceList { .. }


        | E::LifecycleEvaluationAlreadyEmitted { .. }
        | E::WithFrontmatter { .. }
        | E::CheckFailed { .. } => "internal/bug",
    }
}

fn agent_state(state: &crate::composition::AgentResolutionState) -> &'static str {
    use crate::composition::AgentResolutionState as State;
    match state {
        State::NoAgent => "agent/missing",
        State::SingleInvalid { .. } => "agent/unknown",
        State::SingleNotInstalled { .. } | State::ZeroInstalledList { .. } => "agent/not-installed",
        State::ListMultipleInstalled { .. } => "parameters/ambiguous",
        State::Selected { .. } | State::ListOneInstalled { .. } => "internal/bug",
    }
}
