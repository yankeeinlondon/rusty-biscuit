//! Re-select a planned target's model under the document that runs it.
//! Per-task provider selection is [`super::providers`].

use color_eyre::eyre::{Result, eyre};

/// What a step's planned target is re-selected from when the document that
/// runs it enters: the model catalog and `--model`, with the sequence's
/// selection hints (`--set` applied) for a step whose task has none recorded.
#[derive(Clone, Copy)]
pub(super) struct StepSelection<'a> {
    pub(super) raw_hints: &'a claudine::composition::EffectiveSelectionHints,
    pub(super) catalog: &'a claudine::model_catalog::ModelCatalogService,
    pub(super) cli_model: Option<&'a str>,
}

impl StepSelection<'_> {
    /// `planned` as the document captured under `environment` runs it, its
    /// model re-selected from `hints`: the task's own (or, for a body step,
    /// the sequence document's).
    ///
    /// Preflight plans every step's target under the launch map, before any
    /// later document has captured its own. The provider never depends on the
    /// environment, so it stands; the model's environment steps (the
    /// provider-specific variables, then `MODEL`) are re-read from the
    /// document's map, and the re-selected model is the one that runs. A
    /// model the user confirmed on the review screen, or passed as `--model`,
    /// is a decision rather than a reading of the environment and stands too.
    pub(super) fn for_document(
        &self,
        planned: claudine::composition::ResolvedExecutionTarget,
        hints: &claudine::composition::EffectiveSelectionHints,
        environment: &claudine::invocation_context::DocumentEnvironment,
    ) -> claudine::composition::ResolvedExecutionTarget {
        use claudine::composition::ModelResolutionReason;

        if matches!(
            planned.model_reason,
            ModelResolutionReason::ExplicitCli | ModelResolutionReason::SequenceReview
        ) {
            return planned;
        }
        let (model, model_reason) = super::super::composition::resolve_document_model(
            self.catalog,
            planned.provider,
            hints,
            self.cli_model,
            super::super::composition::ModelResolveMode::REBUILD,
            environment,
        );
        claudine::composition::ResolvedExecutionTarget {
            model,
            model_reason,
            ..planned
        }
    }
}
