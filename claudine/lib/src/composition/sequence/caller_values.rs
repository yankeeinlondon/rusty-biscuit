//! A sequence scope as the sender of a call: its snapshot, its isolation, and
//! the layers [`build_child_inputs`] makes of them.
//!
//! [`build_child_inputs`]: crate::composition::build_child_inputs

use std::collections::BTreeSet;
use std::sync::{Arc, OnceLock};

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::{CallerInputRecord, CallerInputRecords};
use serde_json::{Map, Value};

use crate::composition::{CallInputs, CallSender, CallerInputLayers, DocumentInputSnapshot, InvocationInputLayers};

/// The step view's generated binding. It is the plan's, carried to a child
/// through its own execution scope, and never part of the sender's document
/// state.
const STEP_BINDING: &str = "seq";

pub(super) fn defaults_at(value: Option<&Value>, origin: &FileResolutionContext) -> CallerInputRecords {
    value.and_then(Value::as_object).into_iter().flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| (key.clone(), CallerInputRecord::new(value.clone(), origin.clone())))
        .collect()
}

/// What an inline or selected sequence isolates as a sender. It has no
/// installed document schema, so Darkmatter's baseline, Claudine's registered
/// sequence controls, and its own inline declaration decide.
pub(super) fn inline_isolation(
    check: Option<&super::declarations::PreparedSequenceSchema>,
) -> Arc<BTreeSet<String>> {
    static CONTROLS: OnceLock<Arc<BTreeSet<String>>> = OnceLock::new();
    let mut keys = Arc::clone(CONTROLS.get_or_init(|| {
        let mut keys = darkmatter::markdown::schemas::darkmatter_baseline_isolated_keys().as_ref().clone();
        keys.extend(darkmatter::markdown::schemas::isolated_keys_in_json(
            &crate::composition::schema::shipped::formal_sequence_kind().json_schema,
        ));
        Arc::new(keys)
    }));
    if let Some(check) = check {
        Arc::make_mut(&mut keys).extend(check.isolated_keys().cloned());
    }
    keys
}

/// The sequence scope making a call.
pub(super) struct Sender<'a> {
    /// The keys every schema governing the scope isolates.
    pub isolation: &'a Arc<BTreeSet<String>>,
    /// The file context of the document the scope's own values are written in.
    pub context: &'a FileResolutionContext,
    /// The layers the scope itself was handed.
    pub received: Option<&'a CallerInputLayers>,
    /// The frontmatter the scope's own document wrote; `None` for a scope
    /// with no document of its own.
    pub authored: Option<&'a Map<String, Value>>,
}

impl Sender<'_> {
    /// The scope's snapshot over `values`, its live state at the call.
    pub(super) fn snapshot<'v>(&self, values: impl Iterator<Item = (&'v String, &'v Value)>) -> DocumentInputSnapshot {
        let values: Map<String, Value> = values
            .filter(|(key, _)| key.as_str() != STEP_BINDING)
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        DocumentInputSnapshot::of_state(values, self.context.clone(), self.received, self.authored).with_isolation(Arc::clone(self.isolation))
    }

    /// [`Self::snapshot`] over `state`, keeping the files its values are
    /// bound to, so a value the scope selected reaches the callee as that
    /// file rather than as text to look up again.
    pub(super) fn bound_snapshot(&self, state: &darkmatter::markdown::compose::SharedFrontmatter) -> DocumentInputSnapshot {
        self.snapshot(state.iter()).with_file_values(state.bindings().clone())
    }

    /// The scope as the sender of the `proxy` and `prep` calls its own
    /// lifecycle makes, holding `state`: its state at the event, with the
    /// files its values are bound to.
    pub(super) fn call_sender(&self, state: &darkmatter::markdown::compose::SharedFrontmatter) -> CallSender {
        CallSender::new(self.bound_snapshot(state), self.invocation())
    }

    /// The invocation's own inputs, as the layers the scope was handed
    /// carry them.
    pub(super) fn invocation(&self) -> InvocationInputLayers {
        self.received.map_or_else(|| InvocationInputLayers::new(self.context.clone()), InvocationInputLayers::from_layers)
    }

    /// The layers the document a task of this scope calls receives: `with`
    /// and `call_defaults` are the task's own, written in `call`.
    pub(super) fn call(
        &self,
        snapshot: &DocumentInputSnapshot,
        with: &Map<String, Value>,
        with_files: &darkmatter::markdown::compose::FileValueBindings,
        call_defaults: &CallerInputRecords,
        call: &FileResolutionContext,
    ) -> CallerInputLayers {
        self.build(snapshot, CallInputs::task(Some(with), call).with_defaults(call_defaults).with_file_values(with_files))
    }

    fn build(&self, snapshot: &DocumentInputSnapshot, call: CallInputs<'_>) -> CallerInputLayers {
        let invocation = self.received.map_or_else(|| InvocationInputLayers::new(call.context().clone()), InvocationInputLayers::from_layers);
        crate::composition::build_child_inputs(snapshot, call, &invocation)
    }
}

/// The layers a root's whole `sequence:` reference hands the document it
/// names. It is a call like a task's, with no `with:` of its own, so moving
/// an inline list into the file it references changes nothing about what the
/// list reads.
///
/// The referrer's state is its prepared values when `prepared` and `options`
/// carries a captured context, else its authored values under its own
/// inputs: what [`owner_values`](super::document::owner_values) reads for
/// the referenced document itself.
///
/// ## Errors
///
/// The referrer's preparation errors.
pub(super) fn whole_reference_layers(
    referrer: &crate::composition::ResolvedCompositionSource,
    options: &super::SequenceSourceOptions<'_>,
    prepared: bool,
) -> Result<CallerInputLayers, crate::composition::CompositionError> {
    let context = options.file_resolution_context();
    let received = options.caller_layers();
    let authored: Map<String, Value> = referrer.markdown.frontmatter().as_map().iter()
        .map(|(key, value)| (key.clone(), crate::composition::closure::stored_text(value)))
        .collect();
    let prepared = match prepared {
        true => super::document::prepared_owner_values(options, None, || Ok(std::borrow::Cow::Borrowed(referrer)))?,
        false => None,
    };
    let (values, files) = match prepared {
        Some(prepared) => (prepared.values, prepared.file_values),
        None => (received.map_or_else(|| authored.clone(), |layers| layers.folded_values(Some(&authored))), Default::default()),
    };
    let isolation = Arc::new(super::source::caller_isolated_keys(&referrer.resolved_path, context));
    let sender = Sender { isolation: &isolation, context, received, authored: Some(&authored) };
    let snapshot = sender.snapshot(values.iter()).with_file_values(files);
    Ok(sender.call(&snapshot, &Map::new(), &Default::default(), &CallerInputRecords::default(), context))
}
