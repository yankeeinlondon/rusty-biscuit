//! The per-attempt prompt admission check: before `start` and the provider,
//! judge whether this attempt's completion check can still pass.
//!
//! The analysis is Darkmatter's shared
//! [`analyze_completion`](darkmatter::lifecycle::prompt_completion::analyze_completion);
//! this module supplies what a live attempt knows (its stabilized values,
//! the launch schema it was judged against, its lifecycle, whether it owns
//! `start`, and the recoveries it can still take) and turns a certain
//! refusal into [`CompositionError::RequiredProperty`]. Every other finding
//! is a warning the caller reports and then launches anyway.
//!
//! Design: `claudine/docs/topics/composition.md` ("Completion verdict").

use std::path::Path;

use darkmatter::findings::Severity;
use darkmatter::lifecycle::prompt_completion::{
    CompletionInputs, InvocationKnowledge, PromptMode, RecoveryAvailability, RequiredPropertyFinding,
    analyze_completion, pending_keys,
};

use super::schema::SchemaUse;
use super::{CLOSURE_OWNED_PROPERTIES, CompositionError, CompositionMode, InlineClosurePlan, LaunchSchema, LifecycleConfig};

/// What one prompt attempt knows at its admission point. Build with
/// [`Self::new`]; the defaults are the direct-run ones (the attempt owns
/// `start`, every recovery remains).
#[derive(Clone, Copy)]
pub struct PromptAdmission<'a> {
    source_path: &'a Path,
    mode: CompositionMode,
    launch_schema: Option<&'a LaunchSchema>,
    values: &'a serde_json::Value,
    lifecycle: Option<&'a LifecycleConfig>,
    inline_plan: Option<&'a InlineClosurePlan>,
    runs_start: bool,
    recovery: RecoveryAvailability,
}

/// The admission check's answer.
#[derive(Debug, Default)]
#[non_exhaustive]
pub struct AdmissionVerdict {
    /// Findings to report before launching; none of them stops the attempt.
    pub warnings: Vec<RequiredPropertyFinding>,
    /// A certain refusal: the attempt must not launch. Route it through the
    /// attempt's `blocked` event.
    pub refusal: Option<CompositionError>,
}

impl<'a> PromptAdmission<'a> {
    /// The attempt of the prompt at `source_path`, in `mode`, whose
    /// stabilized working frontmatter is `values`. `launch_schema` is the
    /// schema its launch verdict was judged against; without one, or for a
    /// container's schema, there is nothing to check.
    #[must_use]
    pub fn new(
        source_path: &'a Path,
        mode: CompositionMode,
        launch_schema: Option<&'a LaunchSchema>,
        values: &'a serde_json::Value,
        lifecycle: Option<&'a LifecycleConfig>,
    ) -> Self {
        Self {
            source_path,
            mode,
            launch_schema,
            values,
            lifecycle,
            inline_plan: None,
            runs_start: true,
            recovery: RecoveryAvailability::ALL,
        }
    }

    /// The inline guard, whose captured document holds the authored `prompt`
    /// an exact mention is read from. A caller's replacement prompt is not
    /// the authored text.
    #[must_use]
    pub fn with_inline_plan(mut self, plan: Option<&'a InlineClosurePlan>) -> Self {
        self.inline_plan = plan;
        self
    }

    /// Whether this provider run fires the document's `start`; a sequence
    /// body step masks it.
    #[must_use]
    pub fn with_start(mut self, runs_start: bool) -> Self {
        self.runs_start = runs_start;
        self
    }

    /// The recoveries the attempt can still take after a failed completion
    /// check.
    #[must_use]
    pub fn with_recovery(mut self, recovery: RecoveryAvailability) -> Self {
        self.recovery = recovery;
        self
    }

    /// Run the analysis once for this attempt.
    #[must_use]
    pub fn check(&self) -> AdmissionVerdict {
        let Some(launch) = self.launch_schema.filter(|launch| launch.schema_use == SchemaUse::Prompt) else {
            return AdmissionVerdict::default();
        };
        let empty = LifecycleConfig::default();
        let lifecycle = self.lifecycle.unwrap_or(&empty);
        let authored_prompt = self.inline_plan.and_then(authored_inline_prompt);
        let (mode, producers) = match self.mode {
            CompositionMode::ChainedDocument => (PromptMode::Compose, Vec::new()),
            // A successful inline closure stamps its owned properties before
            // the check; `prompt` it restores rather than produces.
            CompositionMode::InlineFrontmatterPrompt => (
                PromptMode::Inline,
                CLOSURE_OWNED_PROPERTIES.iter().filter(|key| **key != "prompt").map(|key| (*key).to_string()).collect(),
            ),
        };
        let findings = analyze_completion(
            CompletionInputs::new(&launch.effective, self.values, lifecycle, mode, InvocationKnowledge::Run)
                .with_prompt_text(authored_prompt.as_deref())
                .with_pending(pending_keys(self.values))
                .with_placeholders(launch.placeholders.iter().cloned())
                .with_producers(producers)
                .with_start(self.runs_start)
                .with_recovery(self.recovery),
        );
        let mut verdict = AdmissionVerdict::default();
        for finding in findings {
            if finding.severity == Severity::Error && verdict.refusal.is_none() {
                verdict.refusal = Some(CompositionError::RequiredProperty {
                    source_path: self.source_path.to_path_buf(),
                    finding: Box::new(finding),
                });
            } else {
                verdict.warnings.push(finding);
            }
        }
        verdict
    }
}

/// The `prompt` string of the document as the inline guard captured it.
fn authored_inline_prompt(plan: &InlineClosurePlan) -> Option<String> {
    let markdown = darkmatter::markdown::Markdown::from(plan.original_document_text.as_str());
    markdown.frontmatter().as_map().get("prompt").and_then(serde_json::Value::as_str).map(str::to_owned)
}

#[cfg(test)]
mod tests;
