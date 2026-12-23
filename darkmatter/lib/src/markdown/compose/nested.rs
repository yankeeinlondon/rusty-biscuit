//! Nested composition behind `as_markdown(content)`.
//!
//! A nested child is not a new request: it reuses the calling pipeline's
//! `ComposeOptions` (consent, remote policy, cache policy, captured context),
//! the request's context epoch, the shell runtime, and the transclusion
//! ancestry. Its node counts against the same `max_transclusion_depth` budget
//! as `::file`, so mixed `as_markdown`/transclusion recursion stops with the
//! existing typed error (decisions D8). The content inherits the calling
//! document's state, `--set` overrides, and setters through the same
//! derivation as a `::file` child of that document
//! (`transclusion::inherited_child_options`). See
//! `features/2026-09-09-more-context/spec.md` (R11, R20) and plan Phase 8.
//!
//! Expression handlers are synchronous, and so is the compose pipeline
//! (transclusion concurrency is rayon, not an async runtime), so the child runs
//! on the calling thread exactly as a transcluded child does inside the
//! transclusion engine.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use super::context::options::{SourceDerivation, SourceOpening};
use super::expression::ExpressionError;
use super::shell_expansion::types::PipelineRuntime;
use super::{ComposeReport, ComposeSource, ContextRequirements, transclusion};
use crate::markdown::Markdown;
use crate::markdown::types::{MarkdownError, MarkdownResult};

const FUNCTION: &str = "as_markdown";

/// What `as_markdown` may do on the surface that evaluates it.
#[derive(Clone, Default)]
pub(crate) enum NestedComposeSlot {
    /// No compose request backs this evaluation (passive validation, host
    /// adapters, bare `ResolutionContext`s); the call is a compose error.
    #[default]
    Unavailable,
    /// Shell-command discovery: record the evaluated content for the static
    /// preflight walk and return `""` without composing anything.
    Discover(Arc<Mutex<Vec<String>>>),
    /// A running compose pipeline: compose the content as a nested child.
    Active(NestedCompose),
}

impl std::fmt::Debug for NestedComposeSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Unavailable => "Unavailable",
            Self::Discover(_) => "Discover",
            Self::Active(_) => "Active",
        })
    }
}

impl NestedComposeSlot {
    /// A fresh discovery sink for one document of the preflight walk.
    pub(crate) fn discover() -> Self {
        Self::Discover(Arc::default())
    }

    /// Drains the content recorded by [`Self::Discover`].
    pub(crate) fn take_discovered(&self) -> Vec<String> {
        match self {
            Self::Discover(sink) => std::mem::take(&mut *lock(sink)),
            _ => Vec::new(),
        }
    }

    pub(crate) fn is_discovery(&self) -> bool {
        matches!(self, Self::Discover(_))
    }

    /// Takes the blocking stop a nested child of this document reported, so
    /// the document stops before its next effect instead of when its stages
    /// finish.
    pub(crate) fn take_blocked(&self) -> Option<MarkdownError> {
        let Self::Active(nested) = self else {
            return None;
        };
        let mut outcome = lock(&nested.scope.outcome);
        if matches!(outcome.restored, Some(MarkdownError::BlockedDiagnostics { .. })) {
            outcome.restored.take()
        } else {
            None
        }
    }

    /// Evaluates `as_markdown(content)` on this surface. `files` are the
    /// files bound where the call is evaluated, which content composed
    /// before the calling document's state is built inherits with the
    /// values it receives.
    pub(crate) fn evaluate(&self, content: &str, files: &super::FileValueBindings) -> Result<String, ExpressionError> {
        match self {
            Self::Unavailable => Err(violation(
                "is only available while a document is being composed".to_string(),
                None,
            )),
            Self::Discover(sink) => {
                lock(sink).push(content.to_string());
                Ok(String::new())
            }
            Self::Active(nested) => nested.compose(content, files),
        }
    }
}

/// Handle to the calling document's pipeline, installed once per document.
#[derive(Clone)]
pub(crate) struct NestedCompose {
    scope: Arc<Scope>,
}

struct Scope {
    /// The calling pipeline's options, without this handle (no `Arc` cycle).
    options: Mutex<crate::markdown::compose::ComposeRequest>,
    /// The calling pipeline's runtime, forked while its node is on the stack.
    runtime: Mutex<PipelineRuntime>,
    /// The calling document's effective state once its pipeline has built it
    /// ([`NestedCompose::align_state`]). Content composed after that inherits
    /// it as a `::file` child of the document would; a call made while the
    /// frontmatter is still resolving finds `None` and inherits only what the
    /// document itself inherited, with the files bound to the caller's
    /// inputs where the call is evaluated.
    caller_state: Mutex<Option<CallerState>>,
    /// The root document as it entered the pipeline, when this document owns
    /// the pre-approved gate. Frontmatter interpolation runs before that gate,
    /// so a nested call there validates the whole request first.
    root_gate: Option<Markdown>,
    outcome: Mutex<Outcome>,
}

/// The calling document's effective state and the keys of it a child never
/// inherits ([`transclusion::inherited_child_options`]).
struct CallerState {
    data: super::SharedFrontmatter,
    isolated_keys: std::sync::Arc<std::collections::BTreeSet<String>>,
}

#[derive(Default)]
struct Outcome {
    reports: Vec<ComposeReport>,
    deepest_seen: usize,
    context_groups: Option<ContextRequirements>,
    /// The first cycle, depth-limit, or pre-approved gate failure below this
    /// document. It replaces the expression error the call site reported, so
    /// the request fails with the same typed error a `::file` recursion or the
    /// root gate produces.
    restored: Option<MarkdownError>,
}

/// Unique per process so an `as_markdown` node never forms a cycle by itself
/// and repeated self-composition ends at the depth limit.
static NEXT_NODE: AtomicU64 = AtomicU64::new(0);

impl NestedCompose {
    /// Installs a handle for the document whose node `runtime` has just
    /// entered. Discovery options keep their discovery slot.
    pub(crate) fn install(
        options: &mut crate::markdown::compose::ComposeRequest,
        runtime: &PipelineRuntime,
        document: &Markdown,
    ) -> Option<Self> {
        if options.nested_compose.is_discovery() {
            return None;
        }
        let mut snapshot = options.clone();
        snapshot.nested_compose = NestedComposeSlot::Unavailable;
        let root_gate = super::pipeline::preflight_gate_applies(options, runtime).then(|| document.clone());
        let nested = Self {
            scope: Arc::new(Scope {
                options: Mutex::new(snapshot),
                runtime: Mutex::new(runtime.clone_for_child()),
                caller_state: Mutex::default(),
                root_gate,
                outcome: Mutex::default(),
            }),
        };
        options.nested_compose = NestedComposeSlot::Active(nested.clone());
        Some(nested)
    }

    /// Nested composition sees the same launch identity as the document body.
    pub(crate) fn align_launch_identity(&self, source: &super::ComposeContext) {
        let mut options = lock(&self.scope.options);
        let context = options.context_mut();
        *context.env_mut() = source.env().clone();
        context.set_model_identity(source.model_identity().map(str::to_owned));
    }

    /// Makes `state`, the calling document's effective state, and `files`,
    /// the files its values bound, what content composed through this handle
    /// inherits from now on, without the keys in `isolated_keys`.
    pub(crate) fn align_state(
        &self,
        state: &super::SharedFrontmatter,
        isolated_keys: std::sync::Arc<std::collections::BTreeSet<String>>,
        files: &super::FileValueBindings,
    ) {
        // The snapshot was taken before the document bound its files.
        lock(&self.scope.options).file_values = files.clone();
        *lock(&self.scope.caller_state) = Some(CallerState { data: state.clone(), isolated_keys });
    }

    /// Folds every nested child's report, depth, and context groups into the
    /// calling document once its stages finish. When the document fails,
    /// the skipped triggers those reports (the pre-approved gate's included)
    /// carry join the failure's warnings instead.
    pub(crate) fn finish(
        self,
        result: MarkdownResult<ComposeReport>,
        runtime: &mut PipelineRuntime,
    ) -> MarkdownResult<ComposeReport> {
        let outcome = std::mem::take(&mut *lock(&self.scope.outcome));
        runtime.transclusion.deepest_seen = runtime.transclusion.deepest_seen.max(outcome.deepest_seen);
        if let Some(groups) = &outcome.context_groups {
            runtime.record_context_groups(groups);
        }
        let failure = match (outcome.restored, result) {
            (Some(error), _) | (None, Err(error)) => error,
            (None, Ok(mut report)) => {
                for child in outcome.reports {
                    report.merge(child);
                }
                return Ok(report);
            }
        };
        // The document's own warnings are already kept; the triggers its
        // nested children and the pre-approved gate found follow them.
        runtime.record_failed_triggers(outcome.reports.into_iter().flat_map(|report| report.warnings));
        Err(failure)
    }

    /// A blocking warning the child's last stages reported stops the calling
    /// document as one the child stopped on does.
    ///
    /// Out of line and in place: a report moved through a closure here would
    /// add its copies to a frame that recurs once per nested composition.
    #[inline(never)]
    fn stop_if_child_blocked(&self, result: &mut MarkdownResult<ComposeReport>) {
        if let Ok(report) = result
            && let Err(stop) = super::pipeline::stop_if_blocked(report, &lock(&self.scope.options), None)
        {
            *result = Err(stop);
        }
    }

    fn compose(&self, content: &str, files: &super::FileValueBindings) -> Result<String, ExpressionError> {
        // The setup and the fold run out of line, and the child travels
        // boxed: this frame recurs once per nested composition, so only what
        // the recursive call needs is live in it.
        let mut child = self.prepare_child(content, files)?;
        let NestedChild { markdown, runtime, options, node, .. } = &mut *child;
        let options = options.take().expect("a prepared child holds its request");
        let mut result = markdown.run_compose_pipeline_node(options, runtime, node.take(), None);
        self.stop_if_child_blocked(&mut result);
        self.fold_child(child, result)
    }

    /// Parses `content` and derives the request and runtime its nested
    /// pipeline runs with.
    #[inline(never)]
    fn prepare_child(&self, content: &str, files: &super::FileValueBindings) -> Result<Box<NestedChild>, ExpressionError> {
        let source_context = biscuit_terminal::errors::SourceContext::new(
            PathBuf::from("as_markdown()"),
            PathBuf::from("as_markdown()"),
            content,
        );
        let (frontmatter, body) = crate::markdown::frontmatter::parse_frontmatter(content, source_context)
            .map_err(|error| violation(format!("content has invalid frontmatter: {error}"), Some("frontmatter")))?;
        let authored_keys: Option<HashSet<String>> = (frontmatter.raw_source().is_some()
            || !frontmatter.is_empty())
        .then(|| frontmatter.as_map().keys().cloned().collect());
        let child = Markdown::with_frontmatter(frontmatter, body);

        let mut runtime = lock(&self.scope.runtime).clone_for_child();
        // The content inherits the caller's state and the request's overrides
        // exactly as a `::file` child of the caller does.
        let mut options = match lock(&self.scope.caller_state).as_ref() {
            Some(state) => transclusion::inherited_child_options(
                &lock(&self.scope.options),
                &state.data,
                &state.isolated_keys,
                &transclusion::BlockOptions::default(),
            ),
            // Before the state is built, the content receives only what the
            // document itself received: its inherited state, with the files
            // it inherited, and the request's inputs. The snapshot was taken
            // before the document bound a caller's file, so those come from
            // where the call is evaluated.
            None => {
                let mut options = lock(&self.scope.options).clone();
                for (path, file) in files.iter().filter(|(_, file)| file.supplier().is_some()) {
                    if options.inherited_file_values.get(path).is_none() {
                        options.inherited_file_values.insert(path.to_vec(), file.clone());
                    }
                }
                options
            }
        };
        if let Some(root) = &self.scope.root_gate
            && !runtime.preflight_validated().load(Ordering::Acquire)
        {
            // The gate's skipped-trigger warnings fold into the calling
            // document with the nested reports, or follow its warnings into
            // the failure when the gate (a denied trigger included) stops it.
            let mut gate_report = ComposeReport::default();
            let gate = super::preflight::validate_pre_approved(root, &options, &mut gate_report);
            let mut outcome = lock(&self.scope.outcome);
            outcome.reports.push(gate_report);
            if let Err(error) = gate {
                let message = format!("the pre-approved command gate failed: {error}");
                outcome.restored.get_or_insert(error);
                return Err(violation(message, Some("command_gate")));
            }
            drop(outcome);
            runtime.preflight_validated().store(true, Ordering::Release);
        }
        // Relative references resolve against the root document (R11), not
        // the transcluded document that happens to call the function.
        if let Some((source, derivation, opening)) = runtime.root_source.clone() {
            options.source = source;
            options.source_derivation = derivation;
            options.source_opening = opening;
        }
        // The preflight graph's edges belong to the caller, not this content.
        options.preflight_graph = None;
        // Nested content is not the prompt being launched.
        options.prompt_launch_validation = false;
        let context = runtime.context_epoch.context_for_source(
            options.context(),
            &ContextRequirements::for_document_with(&child, options.prose_enabled()),
            options.context_authority(),
        );
        runtime.record_context_groups(context.capture_requirements());
        let options = options.derive(|options| options.with_request_context(context));

        let node = format!("as_markdown#{}", NEXT_NODE.fetch_add(1, Ordering::Relaxed));
        Ok(Box::new(NestedChild {
            markdown: child,
            runtime,
            options: Some(options),
            node: Some((node, PathBuf::from("as_markdown()"))),
            authored_keys,
        }))
    }

    /// Folds a finished child into this document's outcome and serializes
    /// the composed content.
    #[inline(never)]
    fn fold_child(
        &self,
        child: Box<NestedChild>,
        result: MarkdownResult<ComposeReport>,
    ) -> Result<String, ExpressionError> {
        let NestedChild { markdown: mut child, runtime, authored_keys, .. } = *child;
        let mut outcome = lock(&self.scope.outcome);
        outcome.deepest_seen = outcome.deepest_seen.max(runtime.transclusion.deepest_seen);
        outcome.context_groups = Some(match outcome.context_groups.take() {
            Some(groups) => groups.union(runtime.context_groups()),
            None => runtime.context_groups().clone(),
        });
        let mut report = match result {
            Ok(report) => report,
            Err(error) => {
                let structural = is_structural(&error);
                // Unless a structural failure replaces it, a data failure
                // keeps its type, so the caller reports its `dm.data.*`
                // records at the `as_markdown` call. It is marked as nested
                // so `try` around the call never takes it for its own read.
                if !structural && let Some(data) = data_failure(&error) {
                    return Err(ExpressionError::NestedData(data));
                }
                let message = format!("nested composition failed: {error}");
                if structural && outcome.restored.is_none() {
                    outcome.restored = Some(error);
                }
                return Err(violation(message, Some("composition")));
            }
        };
        for warning in &mut report.warnings {
            warning.stage = format!("as_markdown > {}", warning.stage);
        }
        outcome.reports.push(report);
        drop(outcome);

        // Composition merges request state into frontmatter; only the keys the
        // content authored belong to its serialization.
        match authored_keys {
            Some(keys) => child.frontmatter_mut().as_map_mut().retain(|key, _| keys.contains(key)),
            None => child.frontmatter_mut().as_map_mut().clear(),
        }
        Ok(child.as_string())
    }
}

/// A nested child between [`NestedCompose::prepare_child`] and
/// [`NestedCompose::fold_child`].
struct NestedChild {
    markdown: Markdown,
    runtime: PipelineRuntime,
    /// Taken by the recursive call.
    options: Option<crate::markdown::compose::ComposeRequest>,
    node: Option<(String, PathBuf)>,
    authored_keys: Option<HashSet<String>>,
}

fn is_structural(error: &MarkdownError) -> bool {
    let error = error.without_iteration();
    let transclusion_limit = matches!(
        error,
        MarkdownError::Transclusion(inner)
            if matches!(
                inner.as_ref(),
                transclusion::TransclusionError::CycleDetected { .. }
                    | transclusion::TransclusionError::MaxDepthExceeded { .. }
            )
    );
    transclusion_limit
        || error.iteration_failure().is_some()
        || error.pre_approval_violation().is_some()
        || error.shell_input_violation().is_some()
        // A collection's typing, pattern, ordering, and budget failures end
        // the request however a fallback handles the call that raised them.
        || matches!(error, MarkdownError::Collection(_))
        || matches!(error, MarkdownError::BlockedDiagnostics { .. })
}

/// The `load_data` failure anywhere in `error`'s source chain.
fn data_failure(error: &MarkdownError) -> Option<Arc<super::expression::data::DataError>> {
    let mut current: Option<&(dyn std::error::Error + 'static)> = Some(error);
    while let Some(cause) = current {
        let expression = cause
            .downcast_ref::<ExpressionError>()
            .or_else(|| cause.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref));
        if let Some(data) = expression.and_then(ExpressionError::data_failure) {
            return Some(data.clone());
        }
        current = cause.source();
    }
    None
}

/// `stage` is where the nested composition stopped, or `None` on a surface
/// that composes nothing.
fn violation(message: String, stage: Option<&'static str>) -> ExpressionError {
    use super::expression::{FunctionFault, FunctionRule};
    let fault = match stage {
        Some(stage) => FunctionFault::new(FunctionRule::NestedFailed).with("stage", stage),
        None => FunctionFault::new(FunctionRule::ComposeOnly),
    };
    ExpressionError::violated(FUNCTION, message, fault)
}

/// The guarded data is plain accumulation, so a panic elsewhere cannot leave
/// it logically inconsistent; recover rather than propagate the poison.
fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Root source recorded on the request runtime for nested children.
pub(crate) type RootSource = (ComposeSource, SourceDerivation, Option<SourceOpening>);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::pipeline::phases::tests::{
        not_pre_approved, not_pre_approved_in_shell_block,
    };

    /// A nested composition failure is reported as an expression failure an
    /// author's `||` fallback can absorb, except a pre-approval violation,
    /// which is restored as the compose's own error.
    #[test]
    fn a_pre_approval_violation_is_restored_not_absorbed() {
        assert!(is_structural(&MarkdownError::from(not_pre_approved())));
        assert!(is_structural(&not_pre_approved_in_shell_block()));
        assert!(!is_structural(&MarkdownError::Transform("ordinary".to_string())));
    }
}
