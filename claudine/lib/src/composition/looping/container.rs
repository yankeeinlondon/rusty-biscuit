//! The loop protocol a looping container runs after each pass.
//!
//! A sequence or group settles a pass through its own `ContainerRunner`
//! (`start`, children, terminal event, `finalize`). When the pass succeeded,
//! [`finish_container_pass`] ends the loop if a `break` is pending, else runs
//! the gate, reads the condition, classifies the cap, and stages the action
//! into the container's runtime `set` layer, in the order a document loop
//! uses. Pass results are the container's own:
//! the caller reports them to the frame before the gate.

use indexmap::IndexMap;
use darkmatter::markdown::compose::SharedFrontmatter;
use serde_json::Value;

use super::super::error::CompositionError;
use super::super::lifecycle::LifecycleRunGuard;
use super::super::lifecycle_executor::StackExecutionContext;
use super::super::runtime_state::RuntimeState;
use super::engine::{LoopGateOutcome, run_loop_gate};
use super::expression::LoopExpressionLookup;
use super::frame::{LoopDecision, LoopFrame};

/// What a looping container does after a successful pass.
#[derive(Debug)]
pub enum ContainerPassEnd {
    /// The condition no longer asks for a pass: publish the result.
    Complete,
    /// The action was staged and the frame advanced: enter `start` again.
    Continue,
    /// A `break` ended the loop (in the pass or in its gate): publish the
    /// pass's partial result without reading the condition.
    Broken(super::frame::LoopBreak),
}

/// Run the gate, condition, cap, and action after a container pass.
///
/// `gate` is the owner's `loop` event context: its `frontmatter` is the
/// container's current state (base values under runtime mutations), and its
/// `loop_values` are `frame`'s values after the pass was recorded. The staged
/// action writes only the keys it changed into `runtime`, so every child of
/// the next pass reads them as ordinary frontmatter.
///
/// ## Errors
///
/// The gate's failure, the condition's located failure, the typed
/// exhaustion ([`CompositionError::LoopLimitExceeded`]), or the action's
/// located failure. None of them commits anything, and none re-enters an
/// event of the pass that already finished.
pub fn finish_container_pass(
    frame: &mut LoopFrame,
    guard: &mut LifecycleRunGuard<'_>,
    gate: &StackExecutionContext<'_>,
    runtime: &RuntimeState,
) -> Result<ContainerPassEnd, CompositionError> {
    let ambient = gate
        .loop_values
        .expect("a container loop gate carries its loop values");
    if let Some(broken) = frame.pending_break() {
        return Ok(ContainerPassEnd::Broken(broken));
    }
    if let LoopGateOutcome::Fail(error) = run_loop_gate(guard, gate, gate.source_path, frame.count()) {
        return Err(error);
    }
    if let Some(broken) = frame.pending_break() {
        return Ok(ContainerPassEnd::Broken(broken));
    }
    // The gate's view is read in place: a pass copies only what its action
    // writes, never the container's definitions.
    let frontmatter = gate.frontmatter;
    // A container owns no provider child: its condition reads the container's
    // own (provider-free) authority, where `current.agent_pid` is `null`.
    let current_state = super::loop_current_state(
        gate.current.clone().unwrap_or_else(|| crate::invocation_context::claudine_current_authority(None, None)),
        gate.prepared_context,
    );
    let lookup = LoopExpressionLookup::new(
        frontmatter,
        ambient,
        gate.file_resolution_context,
        gate.source_path,
    )
    .with_file_ref_fallback_dir(gate.ctx_base_dir)
    .with_prepared_context(gate.prepared_context)
    .with_runtime_state(Some(runtime))
    .with_current(Some(&current_state));
    match frame.decide(&lookup)? {
        LoopDecision::Complete => Ok(ContainerPassEnd::Complete),
        LoopDecision::Exhausted(error) => Err(error),
        LoopDecision::Continue => {
            let staged = frame.stage_actions(frontmatter, &lookup)?;
            crate::note_work!(ContainerStateNodes, crate::work_counters::value_nodes(staged.owned()));
            // The keys the action wrote, in document order. A write of the
            // value a key already held is a write all the same: the container
            // becomes the value's supplier.
            let written: std::collections::BTreeSet<&str> = frame.config().actions.iter().map(crate::composition::LoopAction::property).collect();
            let changed: IndexMap<String, Value> = staged
                .iter()
                .filter(|(key, _)| written.contains(key.as_str()))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            if !changed.is_empty() {
                runtime
                    .set_batch_from(gate.effect_engine, &changed, frontmatter, gate.source_path)
                    .map_err(|source| CompositionError::LoopActionWriteRefused {
                        source_path: gate.source_path.to_path_buf(),
                        property: frame.action_property(),
                        iteration: frame.count(),
                        source: Box::new(source),
                    })?;
            }
            frame.advance();
            Ok(ContainerPassEnd::Continue)
        }
    }
}

/// The runtime state a looping container's pass starts from.
///
/// A retry of the pass restores exactly this: the mutation layer as the pass
/// entered it and the output entries of earlier passes. Lexical position and
/// active handoffs are not part of a pass and stay as they are.
#[derive(Debug, Clone)]
pub struct PassCheckpoint {
    mutations: darkmatter::markdown::FrontmatterMap,
    sources: std::collections::BTreeMap<String, std::path::PathBuf>,
    files: darkmatter::markdown::compose::FileValueBindings,
    outputs: usize,
}

impl PassCheckpoint {
    /// Record the pass entry state of `runtime`.
    pub fn take(runtime: &RuntimeState) -> Self {
        let (mutations, sources, files, outputs) = runtime.checkpoint();
        Self { mutations, sources, files, outputs }
    }

    /// How many output entries earlier passes committed.
    pub fn outputs(&self) -> usize {
        self.outputs
    }

    /// Return `runtime` to this pass's entry state.
    pub fn restore(&self, runtime: &RuntimeState) {
        runtime.restore_pass_with_sources(self.mutations.clone(), self.sources.clone(), self.files.clone(), self.outputs);
    }
}

/// The current state of a container: `base` under the runtime mutations,
/// each with the files it copied.
pub fn container_state(base: &SharedFrontmatter, runtime: &RuntimeState) -> SharedFrontmatter {
    let mut state = base.clone();
    let files = runtime.mutation_files();
    for (key, value) in runtime.mutations() {
        let bound = files.select(&[darkmatter::markdown::compose::ValuePathSegment::Key(key.clone())]);
        state.insert_evaluated(key, darkmatter::markdown::compose::EvaluatedValue::new(value, bound));
    }
    state
}
