//! Loop execution value types — runtime options, per-iteration context and
//! output, and the final loop result.
//!
//! These are the data types consumed and produced by the engine
//! ([`super::engine`]); the engine module holds the execution/routing/gate
//! logic proper.

use darkmatter::markdown::compose::OverrideOrigin;
use serde_json::{Map, Value};

use super::super::coordinator::SurfacedHandoff;
use super::super::error::CompositionError;
use super::super::lifecycle::LifecycleSignal;
use super::super::runtime_state::LayeredOverrides;
use super::super::types::OnRateLimit;
use super::expression::LoopAmbient;
use super::frame::LoopOutcome;
use crate::stream::summary::RateLimitInfo;

/// Runtime options that can override per-document loop configuration.
///
/// `PartialEq` is intentionally not derived: the `interrupt_check` field is
/// a function pointer, and function-pointer equality is not meaningful in
/// Rust.
#[derive(Debug, Clone, Copy, Default)]
pub struct LoopExecutionOptions {
    /// Runtime iteration cap override.
    pub max_iterations: Option<usize>,
    /// Runtime rate-limit policy override. When set, takes precedence over
    /// any per-document [`LoopConfig::on_rate_limit`](super::super::types::LoopConfig::on_rate_limit).
    pub on_rate_limit: Option<OnRateLimit>,
    /// Optional interrupt poll, used by the engine during rate-limit
    /// pause sleeps to short-circuit if the user hits Ctrl+C. The function
    /// should return `true` when an interrupt has been observed.
    ///
    /// The engine itself never installs signal handlers — that remains the
    /// CLI's responsibility. When `None`, pause sleeps run to completion.
    pub interrupt_check: Option<fn() -> bool>,
    /// Override for the safety margin added on top of a provider's `reset_at`
    /// when pausing for a rate limit. `None` uses the built-in
    /// `PAUSE_RESET_MARGIN`. The CLI populates this from
    /// `CLAUDINE_PAUSE_RESET_MARGIN`; tests inject a near-zero value to keep
    /// pause-policy coverage fast without weakening it.
    pub pause_reset_margin: Option<std::time::Duration>,
}

/// Context passed to a single loop iteration executor.
#[derive(Debug, Clone, PartialEq)]
pub struct LoopIterationContext {
    /// 1-based iteration index.
    pub iteration: usize,
    /// Frontmatter state for this iteration.
    pub frontmatter: Map<String, Value>,
    /// The `loop` global's values for this iteration.
    pub ambient: LoopAmbient,
    /// The keys of [`Self::frontmatter`] the run produced: control variables
    /// lifted from the composed seed and the loop actions' results.
    pub produced: std::collections::BTreeSet<String>,
}

impl LoopIterationContext {
    /// Build the overrides for prompt preparation.
    ///
    /// The result is `caller` — the run's own override layers — with the
    /// current frontmatter on top. The loop values are not frontmatter: they
    /// are the `loop` global ([`LoopAmbient::to_value`]), never an override.
    ///
    /// A frontmatter key is authored only when `caller` supplied it as
    /// authored (a CLI setter carried through the seed) and the run did not
    /// produce it ([`Self::produced`]). A control variable lifted from the
    /// composed seed or a loop action result is data, even when it equals a
    /// setter's text, and its `{{ … }}` or `$( … )` is never scanned again.
    pub fn as_layered_overrides(&self, caller: &LayeredOverrides) -> LayeredOverrides {
        let mut overrides = caller.clone();
        for (key, value) in &self.frontmatter {
            let typed_by_caller = caller.origin_of(key) == OverrideOrigin::Authored
                && caller.values().contains_key(key)
                && !self.produced.contains(key);
            let origin = if typed_by_caller {
                OverrideOrigin::Authored
            } else {
                OverrideOrigin::Data
            };
            overrides.insert(origin, key.clone(), value.clone());
        }
        overrides
    }
}

/// Result from executing one prompt iteration.
#[derive(Debug, Default)]
pub struct LoopIterationOutput {
    /// Captured stdout or composed output for this iteration.
    pub output: String,
    /// Process-style exit code for this iteration.
    pub exit_code: i32,
    /// Optional execution error associated with the exit code.
    pub error: Option<CompositionError>,
    /// Terminal lifecycle signal emitted by this iteration, if any.
    ///
    /// A `blocked` or `failure` pass ends the loop before its gate.
    pub terminal_signal: Option<LifecycleSignal>,
    /// Rate-limit signal observed during this iteration, when present.
    ///
    /// Read by the engine between iterations to apply the configured
    /// [`OnRateLimit`] policy. May be set even on successful iterations —
    /// providers commonly attach a trailing rate-limit notice after a
    /// completion summary.
    pub rate_limit: Option<RateLimitInfo>,
    /// Structured `error_kind` from the iteration's session_end JSONL row
    /// (e.g. `step_timeout`, `wall_clock_timeout`, `usage_limit_reached`).
    ///
    /// Used by the loop runner to construct
    /// [`CompositionError::LoopIterationFailed`] with an honest cause
    /// instead of overloading [`CompositionError::LoopInvalid`].
    pub exit_reason: Option<String>,
    /// Provider identifier reported by the iteration's summary, when known.
    /// Used by the engine to enrich [`CompositionError::LoopRateLimited`]
    /// with attribution.
    pub provider_id: Option<String>,
    /// Model identifier reported by the iteration's summary, when known.
    /// Used by the engine to enrich [`CompositionError::LoopRateLimited`]
    /// with attribution.
    pub model_id: Option<String>,
    /// A proxy handoff this iteration's lifecycle surfaced, when one fired.
    ///
    /// Set by the executor when the iteration's `start`/terminal/`finalize`
    /// stack selected `proxy`. The engine ends the loop immediately — the
    /// target is not an extra iteration of the source loop (R7) — and moves
    /// the handoff onto [`LoopExecutionResult::handoff`].
    pub handoff: Option<SurfacedHandoff>,
    /// The prepared `ctx.*` snapshot of the composition run this iteration
    /// was.
    ///
    /// Every iteration is its own run, so the loop gate that follows it, and
    /// the next iteration's `loop.is_last` prediction, read this snapshot
    /// rather than the one the loop started with. `None` keeps the most recent
    /// snapshot the loop has.
    pub context: Option<darkmatter::markdown::compose::ComposeContext>,
    /// The effective frontmatter the pass composed with, when the executor
    /// prepared one.
    ///
    /// The gate and the condition read it beneath the loop's control state,
    /// so a gate action or a template filled after the pass reads every
    /// property the pass had, not only the ones the loop controls.
    pub frontmatter: Option<Map<String, Value>>,
    /// The pass's document as the sender of its gate's calls, as the
    /// preparation that produced [`Self::frontmatter`] recorded it. `None`
    /// sends as the loop's own sender.
    pub sender: Option<crate::composition::CallSender>,
    /// The cell of the pass's last provider attempt. The gate and the
    /// condition read its child as `current.agent_pid`; `None` reads `null`.
    pub attempt_pid: Option<crate::invocation_context::AttemptPid>,
}

impl LoopIterationOutput {
    /// Construct a successful iteration output.
    pub fn success(output: impl Into<String>) -> Self {
        Self {
            output: output.into(),
            exit_code: 0,
            error: None,
            terminal_signal: Some(LifecycleSignal::Success),
            rate_limit: None,
            exit_reason: None,
            provider_id: None,
            model_id: None,
            handoff: None,
            context: None,
            frontmatter: None,
            sender: None,
            attempt_pid: None,
        }
    }

    /// Construct a failed iteration output with a process-style exit code.
    pub fn failure(output: impl Into<String>, exit_code: i32, error: CompositionError) -> Self {
        Self {
            output: output.into(),
            exit_code,
            error: Some(error),
            terminal_signal: Some(LifecycleSignal::Failure),
            rate_limit: None,
            exit_reason: None,
            provider_id: None,
            model_id: None,
            handoff: None,
            context: None,
            frontmatter: None,
            sender: None,
            attempt_pid: None,
        }
    }

    /// Attach provider/model attribution to this output (builder style).
    #[must_use]
    pub fn with_attribution(
        mut self,
        provider_id: Option<String>,
        model_id: Option<String>,
    ) -> Self {
        self.provider_id = provider_id;
        self.model_id = model_id;
        self
    }

    /// Attach a rate-limit signal to this output (builder style).
    #[must_use]
    pub fn with_rate_limit(mut self, rate_limit: Option<RateLimitInfo>) -> Self {
        self.rate_limit = rate_limit;
        self
    }

    /// Attach a structured exit reason to this output (builder style).
    #[must_use]
    pub fn with_exit_reason(mut self, exit_reason: Option<String>) -> Self {
        self.exit_reason = exit_reason;
        self
    }

    /// Attach the terminal lifecycle signal emitted by the iteration.
    #[must_use]
    pub fn with_terminal_signal(mut self, signal: Option<LifecycleSignal>) -> Self {
        self.terminal_signal = signal;
        self
    }
}

/// Final result from a loop run.
#[derive(Debug)]
pub struct LoopExecutionResult {
    /// Exit code from the last executed iteration, or `0` if no iteration ran.
    pub final_exit_code: i32,
    /// Final committed frontmatter state.
    pub final_frontmatter: Map<String, Value>,
    /// Number of prompt iterations that actually ran.
    pub iteration_count: usize,
    /// Last captured iteration output.
    pub last_output: String,
    /// Optional loop, action, or iteration execution error.
    pub error: Option<CompositionError>,
    /// The proxy handoff the caller's active-document coordinator must
    /// consume, when any loop lifecycle event handed the run off.
    ///
    /// `None` for an ordinary loop end. `Some` when the document's
    /// `initialize` or an iteration's `start`/terminal/`finalize` stack
    /// selected `proxy` (the loop gate refuses one): the loop ends at once (the
    /// target is not an extra iteration of the source loop, R7) and the
    /// handoff travels here. An `initialize` handoff is an uncommitted
    /// [`SurfacedHandoff::Request`] — the engine has no run ledger, so it
    /// cannot answer the hop/cycle question, and a resolved-but-unapproved
    /// target is exactly the half-committed state the two-stage handoff
    /// exists to prevent. A terminal-stack handoff arrives
    /// [`SurfacedHandoff::Committed`] because the provider harness committed
    /// it against the shared invocation ledger while the source's stacks
    /// could still catch a refusal.
    ///
    /// A committed handoff is already in the run ledger's chain, so a caller
    /// that ignores this field leaves a hop recorded that no document adopted.
    pub handoff: Option<SurfacedHandoff>,
    /// How the loop ended on its own terms: its condition, its cap, or a
    /// `break`. `None` when a failure, handoff, cancellation, or `initialize`
    /// ended it instead.
    pub outcome: Option<LoopOutcome>,
    /// The `break` that ended the loop, when [`Self::outcome`] is
    /// [`LoopOutcome::Broken`]. Its code is the process exit code only when
    /// this loop is the root invocation's; the caller decides that.
    pub broken: Option<super::frame::LoopBreak>,
}

impl LoopExecutionResult {
    pub(super) fn success(
        final_frontmatter: Map<String, Value>,
        iteration_count: usize,
        last_output: String,
        final_exit_code: i32,
    ) -> Self {
        Self {
            final_exit_code,
            final_frontmatter,
            iteration_count,
            last_output,
            error: None,
            handoff: None,
            outcome: None,
            broken: None,
        }
    }

    pub(super) fn failure(
        final_frontmatter: Map<String, Value>,
        iteration_count: usize,
        last_output: String,
        final_exit_code: i32,
        error: CompositionError,
    ) -> Self {
        Self {
            final_exit_code,
            final_frontmatter,
            iteration_count,
            last_output,
            error: Some(error),
            handoff: None,
            outcome: None,
            broken: None,
        }
    }

    #[must_use]
    pub(super) fn with_outcome(mut self, outcome: LoopOutcome) -> Self {
        self.outcome = Some(outcome);
        self
    }

    /// End the loop with the `break` that interrupted it.
    #[must_use]
    pub(super) fn with_break(mut self, broken: super::frame::LoopBreak) -> Self {
        self.outcome = Some(LoopOutcome::Broken);
        self.broken = Some(broken);
        self
    }

    /// Attach the handoff the caller's coordinator must consume.
    #[must_use]
    pub fn with_handoff(mut self, handoff: SurfacedHandoff) -> Self {
        self.handoff = Some(handoff);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A loop action that leaves a setter's own template text in a key is
    /// data: the run produced it, and its text is never scanned again.
    #[test]
    fn a_produced_value_equal_to_an_authored_setter_is_data() {
        let caller = LayeredOverrides::authored(Some(&json!({ "note": "{{ secret }}", "kept": "{{ topic }}" })));
        let context = LoopIterationContext {
            iteration: 2,
            frontmatter: json!({ "note": "{{ secret }}", "kept": "{{ topic }}" }).as_object().unwrap().clone(),
            ambient: LoopAmbient::new(2, false, false, "", 0),
            produced: std::collections::BTreeSet::from(["note".to_string()]),
        };
        let overrides = context.as_layered_overrides(&caller);
        assert_eq!(overrides.origin_of("note"), OverrideOrigin::Data, "the run produced it");
        assert_eq!(overrides.origin_of("kept"), OverrideOrigin::Authored, "the setter the run never touched");
    }
}
