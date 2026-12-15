//! The inputs a document hands a document it calls: a sequence task, a
//! `proxy`, or a `prep`.
//!
//! [`build_child_inputs`] is the one place that decides them. It reads only
//! what the sender already knows (its prepared state, the call's own inputs,
//! the invocation's) and returns layers the receiving document's ordinary
//! preparation applies, so the child keeps its own authored source and
//! Darkmatter performs the one parent-under-child merge.
//!
//! The rule and its examples:
//! `claudine/docs/topics/flow-control/flow-control-reference.md`.

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::compose::{
    CallerInputRecord, CallerInputRecords, ComposeReport, FileValueBindings, OverrideOrigin, SourceTier, Supplier,
    SupplySite, ValuePathSegment, ValueSource, ValueSources,
};
use serde_json::{Map, Value};

use super::{CallerInputLayers, InheritedInputs, LayeredOverrides, PreparedComposition};

#[cfg(test)]
mod tests;

/// The frontmatter key that declares a document's fallback values.
const DEFAULT_VALUES: &str = "default-values";

/// What a preparation decided about `source` as a sender: the source of each
/// value it did not write, and the keys it never passes on.
///
/// The report names the keys the schemas it assembled isolate. A document no
/// schema was assembled for is still governed by Claudine's registration and
/// its triggers, which isolate its lifecycle events and run controls, so the
/// two are joined.
pub(super) fn sender_authority(
    report: &ComposeReport,
    source: &super::ResolvedCompositionSource,
    context: &FileResolutionContext,
) -> (Arc<ValueSources>, Arc<BTreeSet<String>>) {
    let mut isolated = super::schema::document_isolated_keys(&source.markdown, &source.resolved_path, context);
    if let Some(reported) = report.isolated_keys().filter(|reported| !reported.is_subset(&isolated)) {
        Arc::make_mut(&mut isolated).extend(reported.iter().cloned());
    }
    (Arc::clone(report.value_winners()), isolated)
}

/// The supplier of a value the sending document wrote itself.
fn sending_document() -> Supplier {
    Supplier::new("the calling document")
        .with_site(SupplySite::Parent)
        .with_origin(darkmatter::user_events::EventOrigin::Author)
}

/// The supplier of a value a `default-values` declaration filled.
fn fallback_supplier() -> Supplier {
    Supplier::new("a `default-values` declaration").with_site(SupplySite::Parent)
}

/// A sending document's state at the moment it calls another document.
///
/// It holds what the sender's own preparation decided, so a call rediscovers
/// no schema and reads no file: the live values, who won each, the keys the
/// sender's schemas isolate, and the fallbacks it declares and received.
#[derive(Clone)]
pub struct DocumentInputSnapshot {
    values: Arc<Map<String, Value>>,
    /// The files the values are bound to, keyed from the frontmatter root.
    files: Arc<FileValueBindings>,
    winners: Arc<ValueSources>,
    document: ValueSource,
    isolated: Arc<BTreeSet<String>>,
    local_defaults: CallerInputRecords,
    received_defaults: CallerInputRecords,
}

impl fmt::Debug for DocumentInputSnapshot {
    /// Names the properties, never the values: a document's state may carry
    /// secrets.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DocumentInputSnapshot")
            .field("values", &self.values.keys().collect::<Vec<_>>())
            .field("isolated", &self.isolated)
            .field("local_defaults", &self.local_defaults.keys().collect::<Vec<_>>())
            .field("received_defaults", &self.received_defaults.keys().collect::<Vec<_>>())
            .finish_non_exhaustive()
    }
}

impl DocumentInputSnapshot {
    /// A sender holding `values`, every one of them written in `context`,
    /// isolating Darkmatter's baseline keys and declaring no fallback.
    pub fn new(values: Map<String, Value>, context: FileResolutionContext) -> Self {
        Self {
            values: Arc::new(values),
            files: Arc::default(),
            winners: Arc::default(),
            document: ValueSource::new(SourceTier::Document, sending_document(), context),
            isolated: Arc::clone(darkmatter::markdown::schemas::darkmatter_baseline_isolated_keys()),
            local_defaults: CallerInputRecords::new(),
            received_defaults: CallerInputRecords::new(),
        }
    }

    /// The snapshot of a prepared document: its composed frontmatter, the
    /// winners and isolation its preparation recorded, its own
    /// `default-values` declaration, and the fallbacks it was handed.
    ///
    /// A winner whose value the preparation later dropped (an invalid
    /// optional) is dropped with it. A whole YAML document also isolates what
    /// Claudine's registered sequence contract isolates.
    pub fn from_prepared(prepared: &PreparedComposition) -> Self {
        Self::of_preparation(
            &prepared.effective_frontmatter,
            &prepared.input_layers,
            &prepared.resolved_path,
            &prepared.value_winners,
            &prepared.isolated_keys,
        )
        .with_file_values(prepared.file_values.clone())
    }

    /// [`Self::from_prepared`] for the read a document's `initialize` runs
    /// against, which composed its frontmatter only.
    pub fn from_bootstrap(bootstrap: &super::BootstrapPreparation) -> Self {
        Self::of_preparation(
            &bootstrap.effective_frontmatter,
            &bootstrap.input_layers,
            &bootstrap.resolved_path,
            &bootstrap.value_winners,
            &bootstrap.isolated_keys,
        )
        .with_file_values(bootstrap.file_values.clone())
    }

    fn of_preparation(
        effective_frontmatter: &Value,
        input_layers: &CallerInputLayers,
        resolved_path: &std::path::Path,
        value_winners: &ValueSources,
        isolated_keys: &Arc<BTreeSet<String>>,
    ) -> Self {
        let values = effective_frontmatter.as_object().cloned().unwrap_or_default();
        let context = input_layers.file_resolution_context.for_source(resolved_path);
        let mut winners = value_winners.clone();
        winners.retain_present(&values);
        let declared_in = winners.source_of(DEFAULT_VALUES).map_or(&context, ValueSource::context).clone();
        let local_defaults = defaults_declared(values.get(DEFAULT_VALUES), &declared_in);
        let mut snapshot = Self::new(values, context)
            .with_winners(Arc::new(winners))
            .with_isolation(Arc::clone(isolated_keys))
            .with_local_defaults(local_defaults)
            .with_received_defaults(input_layers.data_defaults.clone());
        if !super::sequence::data::is_markdown(resolved_path) {
            snapshot = snapshot.with_registered_sequence_contract();
        }
        snapshot
    }

    /// The snapshot of a sender whose live state is `values`, taken where no
    /// preparation report is at hand: a sequence scope at one of its calls.
    ///
    /// `received` is what the sender itself was handed and `authored` the
    /// frontmatter its own document wrote (`None` for a scope with no
    /// document of its own, such as an inline list). Each value's source is
    /// decided as the scope's preparation decided it, never by comparing
    /// values: a setter or `with:` value its supplier, a value the document
    /// wrote the document (in `context`), a value it left to its sender that
    /// sender's recorded source, leaf by leaf inside a mapping both wrote, and
    /// a value only a fallback supplied its fallback rank. A write made while
    /// the scope ran is recorded afterwards with [`Self::with_runtime_write`].
    pub fn of_state(
        values: Map<String, Value>,
        context: FileResolutionContext,
        received: Option<&CallerInputLayers>,
        authored: Option<&Map<String, Value>>,
    ) -> Self {
        let mut winners = ValueSources::new();
        let mut files = FileValueBindings::default();
        let local_defaults = defaults_declared(values.get(DEFAULT_VALUES), &context);
        let overrides = received.map(CallerInputLayers::layered_overrides);
        for key in values.keys() {
            let path = vec![ValuePathSegment::Key(key.clone())];
            let supplied = overrides.as_ref().and_then(|overrides| overrides.values().get(key).map(|value| (overrides, value)));
            if let (Some(received), Some((overrides, value))) = (received, supplied)
                && !value.is_null()
            {
                // A value the scope still holds as it was supplied keeps the
                // file its supplier bound.
                if let Some(record) = received.caller_input_records.get(key)
                    && values.get(key) == Some(record.raw())
                {
                    files.replace(&path, record.file_values().clone());
                }
                let tier = received.value_tiers.get(key).copied().unwrap_or(match overrides.origin_of(key) {
                    OverrideOrigin::Authored => SourceTier::Invocation,
                    OverrideOrigin::Data => SourceTier::Input,
                });
                let written_in = received.caller_input_records.get(key)
                    .map_or(&received.file_resolution_context, CallerInputRecord::origin);
                winners.record(path, ValueSource::new(tier, overrides.supplier_for(key, value), written_in.clone()));
                continue;
            }
            // A `null` setter or `with:` value clears the key: only a
            // fallback can fill it.
            let cleared = supplied.is_some();
            let own = authored.and_then(|authored| authored.get(key)).filter(|value| !cleared && !value.is_null());
            let inherited = received
                .and_then(|received| received.inherited.as_ref())
                .and_then(|inherited| inherited.values.get(key).filter(|value| !cleared && !value.is_null()).map(|value| (inherited, value)));
            match (own, inherited) {
                (Some(own), Some((inherited, value))) => record_filled(own, value, &mut path.clone(), &inherited.sources, &mut winners),
                (Some(_), None) => {}
                (None, Some((inherited, value))) => {
                    record_inherited(&path, &inherited.sources, &mut winners);
                    if values.get(key) == Some(value) {
                        files.replace(&path, inherited.files.select(&path));
                    }
                }
                (None, None) => {
                    let fallback = received.and_then(|received| received.data_defaults.get(key)).or_else(|| local_defaults.get(key));
                    if let Some(fallback) = fallback.filter(|fallback| !fallback.raw().is_null()) {
                        winners.record(path, ValueSource::new(SourceTier::DataDefault, fallback_supplier(), fallback.origin().clone()));
                    }
                }
            }
        }
        let received_defaults = received.map(|received| received.data_defaults.clone()).unwrap_or_default();
        Self::new(values, context)
            .with_file_values(files)
            .with_winners(Arc::new(winners))
            .with_local_defaults(local_defaults)
            .with_received_defaults(received_defaults)
    }

    /// This snapshot with `winners` as the source of each value the sender
    /// did not write.
    #[must_use]
    pub fn with_winners(mut self, winners: Arc<ValueSources>) -> Self {
        self.winners = winners;
        self
    }

    /// This snapshot with `files`, keyed from the frontmatter root, as the
    /// files its values are bound to. A binding whose value is gone is
    /// dropped.
    #[must_use]
    pub fn with_file_values(mut self, mut files: FileValueBindings) -> Self {
        files.retain(|path, _| matches!(path.first(), Some(ValuePathSegment::Key(key)) if self.values.contains_key(key)));
        self.files = Arc::new(files);
        self
    }

    /// The files the sender's values are bound to, keyed from the root.
    pub fn file_values(&self) -> &FileValueBindings {
        &self.files
    }

    /// This snapshot isolating exactly `isolated`, the keys every schema that
    /// governs the sender marks.
    #[must_use]
    pub fn with_isolation(mut self, isolated: Arc<BTreeSet<String>>) -> Self {
        self.isolated = isolated;
        self
    }

    /// This snapshot also isolating what Claudine's registered contract for a
    /// whole YAML sequence isolates.
    #[must_use]
    pub fn with_registered_sequence_contract(mut self) -> Self {
        let registered = darkmatter::markdown::schemas::isolated_keys_in_json(
            &super::schema::shipped::formal_sequence_kind().json_schema,
        );
        if !registered.is_subset(&self.isolated) {
            Arc::make_mut(&mut self.isolated).extend(registered);
        }
        self
    }

    /// This snapshot declaring `defaults` as its own fallbacks: the nearest
    /// declaration on every call it makes.
    #[must_use]
    pub fn with_local_defaults(mut self, defaults: CallerInputRecords) -> Self {
        self.local_defaults = defaults;
        self
    }

    /// This snapshot holding `defaults` as the fallbacks it was handed, each
    /// key already settled nearest sender first.
    #[must_use]
    pub fn with_received_defaults(mut self, defaults: CallerInputRecords) -> Self {
        self.received_defaults = defaults;
        self
    }

    /// This snapshot after the sender wrote `value` to top-level `key` while
    /// it ran. The whole value is the writer's from then on, including a
    /// value equal to the one it replaced.
    #[must_use]
    pub fn with_runtime_write(self, key: &str, value: Value, supplier: Supplier, context: FileResolutionContext) -> Self {
        self.with_bound_runtime_write(key, value, FileValueBindings::default(), supplier, context)
    }

    /// [`Self::with_runtime_write`] of a value that copied the files `files`
    /// (keyed from the value) whole. The write replaces every binding the
    /// key held, so an equal plain value is never bound.
    #[must_use]
    pub fn with_bound_runtime_write(
        mut self, key: &str, value: Value, files: FileValueBindings, supplier: Supplier, context: FileResolutionContext,
    ) -> Self {
        Arc::make_mut(&mut self.files).replace(&[ValuePathSegment::Key(key.to_string())], files);
        Arc::make_mut(&mut self.values).insert(key.to_string(), value);
        Arc::make_mut(&mut self.winners).record(
            vec![ValuePathSegment::Key(key.to_string())],
            ValueSource::new(SourceTier::Runtime, supplier, context),
        );
        self
    }

    /// This snapshot with top-level `key` as `retained` holds it, or without
    /// it where `retained` has none: a value one attempt layered over the
    /// document (a prompt's `retry.with`) is not the document's live state.
    #[must_use]
    pub fn without_attempt_value(mut self, key: &str, retained: Option<&Self>) -> Self {
        let path = [ValuePathSegment::Key(key.to_string())];
        let mut winners = ValueSources::new();
        for (recorded, source) in self.winners.iter() {
            if !recorded.starts_with(&path) {
                winners.record(recorded.to_vec(), source.clone());
            }
        }
        let values = Arc::make_mut(&mut self.values);
        let files = Arc::make_mut(&mut self.files);
        files.remove_subtree(&path);
        match retained.and_then(|retained| retained.values.get(key).map(|value| (retained, value))) {
            Some((retained, value)) => {
                values.insert(key.to_string(), value.clone());
                files.replace(&path, retained.files.select(&path));
                if let Some(source) = retained.winners.source_of(key) {
                    winners.record(path.to_vec(), source.clone());
                }
                for (below, source) in retained.winners.below(&path) {
                    winners.record(below.to_vec(), source.clone());
                }
            }
            None => {
                values.remove(key);
            }
        }
        self.winners = Arc::new(winners);
        self
    }

    /// The sender's live values, before isolation.
    pub fn values(&self) -> &Map<String, Value> {
        &self.values
    }

    /// The keys the sender never passes on implicitly.
    pub fn isolated_keys(&self) -> &BTreeSet<String> {
        &self.isolated
    }

    /// The source of the value at `path`: its recorded winner, else the
    /// sending document itself.
    pub fn source_at(&self, path: &[ValuePathSegment]) -> &ValueSource {
        self.winners.source_at(path).unwrap_or(&self.document)
    }

    /// Whether top-level `key` holds a value the sender only took from a
    /// fallback declaration, which stays a fallback when passed on.
    fn took_fallback(&self, key: &str) -> bool {
        self.winners.source_of(key).is_some_and(|source| source.tier() == SourceTier::DataDefault)
    }
}

/// The non-null entries of a `default-values` mapping, each written in
/// `context`. Read only from a finished preparation, whose canonical options
/// refused an authored declaration that is not a mapping or names a reserved
/// key; anything else here supplies no fallback.
fn defaults_declared(declaration: Option<&Value>, context: &FileResolutionContext) -> CallerInputRecords {
    declaration
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| (key.clone(), CallerInputRecord::new(value.clone(), context.clone())))
        .collect()
}

/// Records the sender's source of the inherited value at `path`, and every
/// source recorded below it, as inherited.
fn record_inherited(path: &[ValuePathSegment], sources: &ValueSources, winners: &mut ValueSources) {
    if let Some(source) = sources.source_at(path) {
        winners.record(path.to_vec(), source.clone().at_tier(SourceTier::Inherited));
    }
    for (below, source) in sources.below(path) {
        winners.record(below.to_vec(), source.clone().at_tier(SourceTier::Inherited));
    }
}

/// Records the inherited source of each leaf of `inherited` that the
/// document's own `own` left absent or `null`, at every depth of a mapping
/// both write: the leaves Darkmatter's `inherit_beneath` takes from the
/// sender. The document's own leaves keep the document as their source.
fn record_filled(own: &Value, inherited: &Value, path: &mut Vec<ValuePathSegment>, sources: &ValueSources, winners: &mut ValueSources) {
    let (Value::Object(own), Value::Object(inherited)) = (own, inherited) else {
        return;
    };
    for (key, value) in inherited {
        path.push(ValuePathSegment::Key(key.clone()));
        match own.get(key) {
            None | Some(Value::Null) if !value.is_null() => record_inherited(path, sources, winners),
            Some(own) => record_filled(own, value, path, sources, winners),
            None => {}
        }
        path.pop();
    }
}

/// Who supplies the values of one call's `with:`.
#[derive(Debug, Clone, Copy)]
enum CallSite<'a> {
    Task,
    Lifecycle(&'a str),
}

/// What one call supplies beside the sender's state: its evaluated `with:`
/// values, any `default-values` the call syntax allows, and the file that
/// wrote them.
#[derive(Clone, Copy)]
pub struct CallInputs<'a> {
    with: Option<&'a Map<String, Value>>,
    with_files: Option<&'a FileValueBindings>,
    defaults: Option<&'a CallerInputRecords>,
    suppliers: Option<&'a std::collections::BTreeMap<String, Supplier>>,
    context: &'a FileResolutionContext,
    site: CallSite<'a>,
}

impl fmt::Debug for CallInputs<'_> {
    /// Names the properties, never the values.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CallInputs")
            .field("with", &self.with.map(|with| with.keys().collect::<Vec<_>>()))
            .field("defaults", &self.defaults.map(|defaults| defaults.keys().collect::<Vec<_>>()))
            .field("site", &self.site)
            .finish_non_exhaustive()
    }
}

impl<'a> CallInputs<'a> {
    /// A sequence task's call, written in the file `context` describes. An
    /// omitted `with:` and an empty one supply nothing.
    pub fn task(with: Option<&'a Map<String, Value>>, context: &'a FileResolutionContext) -> Self {
        Self { with, with_files: None, defaults: None, suppliers: None, context, site: CallSite::Task }
    }

    /// The call of the lifecycle `action` (`proxy`, `prep`), written in the
    /// file `context` describes.
    pub fn lifecycle(action: &'a str, with: Option<&'a Map<String, Value>>, context: &'a FileResolutionContext) -> Self {
        Self { with, with_files: None, defaults: None, suppliers: None, context, site: CallSite::Lifecycle(action) }
    }

    /// This call with `files`, keyed from the `with:` root, as the files its
    /// values copied whole. Each keeps its selected entry in the receiving
    /// document; a value that only equals a file's spelling has none.
    #[must_use]
    pub fn with_file_values(mut self, files: &'a FileValueBindings) -> Self {
        self.with_files = Some(files);
        self
    }

    /// This call with its own admitted `default-values`, the nearest
    /// fallbacks of all.
    #[must_use]
    pub fn with_defaults(mut self, defaults: &'a CallerInputRecords) -> Self {
        self.defaults = Some(defaults);
        self
    }

    /// This call naming, per `with:` key, the supplier the call site already
    /// built (with its authored location), used unchanged.
    #[must_use]
    pub fn with_suppliers(mut self, suppliers: &'a std::collections::BTreeMap<String, Supplier>) -> Self {
        self.suppliers = Some(suppliers);
        self
    }

    /// The file context the call was written in.
    pub fn context(&self) -> &'a FileResolutionContext {
        self.context
    }

    fn supplier(&self, key: &str) -> Supplier {
        self.suppliers.and_then(|suppliers| suppliers.get(key).cloned()).unwrap_or_else(|| match self.site {
            CallSite::Task => Supplier::task_with(key),
            CallSite::Lifecycle(action) => Supplier::lifecycle_action(action, key),
        })
    }
}

/// The invocation's own inputs, captured once at the command and applied
/// unchanged to every document the invocation reaches.
#[derive(Clone)]
pub struct InvocationInputLayers {
    overrides: Arc<LayeredOverrides>,
    records: Arc<CallerInputRecords>,
    launch: FileResolutionContext,
    file_ref_fallback_dir: Option<std::path::PathBuf>,
}

impl fmt::Debug for InvocationInputLayers {
    /// Names the properties, never the values.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("InvocationInputLayers")
            .field("overrides", &self.overrides.values().keys().collect::<Vec<_>>())
            .field("file_ref_fallback_dir", &self.file_ref_fallback_dir)
            .finish_non_exhaustive()
    }
}

impl InvocationInputLayers {
    /// An invocation that supplied no setter, launched in `launch`.
    pub fn new(launch: FileResolutionContext) -> Self {
        Self { overrides: Arc::default(), records: Arc::default(), launch, file_ref_fallback_dir: None }
    }

    /// An invocation whose command-line setters are `setters`, a JSON object
    /// of top-level keys a person typed, each resolving from `launch`.
    pub fn from_setters(setters: Option<&Value>, launch: FileResolutionContext) -> Self {
        let overrides = LayeredOverrides::authored(setters);
        let records = overrides
            .values()
            .iter()
            .map(|(key, value)| (key.clone(), CallerInputRecord::new(value.clone(), launch.clone()).explicit()))
            .collect();
        Self { overrides: Arc::new(overrides), records: Arc::new(records), launch, file_ref_fallback_dir: None }
    }

    /// The invocation's inputs as `layers` carries them: the setters among
    /// the layers a document was handed, with their recorded origins.
    ///
    /// Layers that carry the captured invocation answer with it. Otherwise
    /// layers [`build_child_inputs`] made name each setter by its tier, and
    /// layers captured at the command hold nothing else as authored input.
    pub fn from_layers(layers: &CallerInputLayers) -> Self {
        if let Some(invocation) = &layers.invocation {
            return invocation.clone();
        }
        let handed = layers.layered_overrides();
        let built = layers.inherited.is_some() || !layers.value_tiers.is_empty();
        let mut overrides = LayeredOverrides::new();
        let mut records = CallerInputRecords::new();
        for (key, value) in handed.values() {
            let setter = match layers.value_tiers.get(key) {
                Some(tier) => *tier == SourceTier::Invocation,
                None => !built && handed.origin_of(key) == OverrideOrigin::Authored,
            };
            if !setter {
                continue;
            }
            overrides.insert_supplied(OverrideOrigin::Authored, key.clone(), value.clone(), handed.supplier_for(key, value));
            let record = layers.caller_input_records.get(key).cloned().unwrap_or_else(|| {
                CallerInputRecord::new(value.clone(), layers.file_resolution_context.clone()).explicit()
            });
            records.insert(key.clone(), record);
        }
        Self {
            overrides: Arc::new(overrides),
            records: Arc::new(records),
            launch: layers.file_resolution_context.clone(),
            file_ref_fallback_dir: layers.file_ref_fallback_dir.clone(),
        }
    }

    /// This invocation anchoring caller-supplied file references in `dir`.
    #[must_use]
    pub fn with_file_ref_fallback_dir(mut self, dir: Option<std::path::PathBuf>) -> Self {
        self.file_ref_fallback_dir = dir;
        self
    }

    /// The context the invocation was launched in.
    pub fn launch_context(&self) -> &FileResolutionContext {
        &self.launch
    }
}

/// A document as the sender of the calls its lifecycle makes (`proxy`,
/// `prep`): its state as its preparation left it, and the invocation's own
/// inputs, which every document the invocation reaches receives unchanged.
///
/// A driver builds one when it prepares the document and lends it to each
/// event's [`StackExecutionContext`], which adds the writes made since.
///
/// [`StackExecutionContext`]: super::lifecycle::executor::StackExecutionContext
#[derive(Debug, Clone)]
pub struct CallSender {
    snapshot: DocumentInputSnapshot,
    invocation: InvocationInputLayers,
}

impl CallSender {
    #[allow(missing_docs)]
    pub fn new(snapshot: DocumentInputSnapshot, invocation: InvocationInputLayers) -> Self {
        Self { snapshot, invocation }
    }

    /// The sender a prepared document is: its prepared state, and the
    /// invocation's inputs as the layers it was prepared with carry them.
    pub fn from_prepared(prepared: &PreparedComposition) -> Self {
        Self::new(
            DocumentInputSnapshot::from_prepared(prepared),
            InvocationInputLayers::from_layers(&prepared.input_layers),
        )
    }

    /// [`Self::from_prepared`] for a document's `initialize` read.
    pub fn from_bootstrap(bootstrap: &super::BootstrapPreparation) -> Self {
        Self::new(
            DocumentInputSnapshot::from_bootstrap(bootstrap),
            InvocationInputLayers::from_layers(&bootstrap.input_layers),
        )
    }

    /// This sender without the values one attempt layered over the document
    /// under `keys`: each is as `retained`, the same document's sender before
    /// that attempt, holds it.
    #[must_use]
    pub fn without_attempt_values<'k>(mut self, keys: impl IntoIterator<Item = &'k String>, retained: Option<&Self>) -> Self {
        for key in keys {
            self.snapshot = self.snapshot.without_attempt_value(key, retained.map(|retained| &retained.snapshot));
        }
        self
    }

    #[allow(missing_docs)]
    pub fn snapshot(&self) -> &DocumentInputSnapshot {
        &self.snapshot
    }

    #[allow(missing_docs)]
    pub fn invocation(&self) -> &InvocationInputLayers {
        &self.invocation
    }
}

/// Builds the inputs the document `sender` calls receives.
///
/// From highest precedence to lowest, the child applies:
///
/// 1. the `invocation`'s setters, a `null` one clearing the key as a `null`
///    `with:` value does;
/// 2. the `call`'s `with:` values, each replacing its whole top-level key, a
///    `null` clearing the key so only a fallback can fill it;
/// 3. its own authored frontmatter;
/// 4. the sender's live state, less the keys the sender's schemas isolate and
///    less a value the sender itself only took from `default-values`.
///
/// Fallbacks travel beside the live state: the call's own, then the sender's
/// declaration, then those the sender received, the nearest candidate winning
/// each key. The sender's isolation filters them too. The receiving
/// document's own declaration and its schema defaults come after, in its
/// preparation.
///
/// An isolated key may still arrive through `with:` or a setter. Nothing here
/// reads the receiving document, and no file is opened.
pub fn build_child_inputs(
    sender: &DocumentInputSnapshot,
    call: CallInputs<'_>,
    invocation: &InvocationInputLayers,
) -> CallerInputLayers {
    let mut layers = CallerInputLayers::new(call.context.clone());
    layers.file_ref_fallback_dir = invocation.file_ref_fallback_dir.clone();
    layers.invocation = Some(invocation.clone());

    let mut inherited = Map::new();
    let mut files = FileValueBindings::default();
    let mut sources = ValueSources::new();
    sources.record(Vec::new(), sender.document.clone());
    for (key, value) in sender.values.iter() {
        if sender.isolated.contains(key) || sender.took_fallback(key) {
            continue;
        }
        inherited.insert(key.clone(), value.clone());
        let path = [ValuePathSegment::Key(key.clone())];
        files.replace(&path, sender.files.select(&path));
        if let Some(source) = sender.winners.source_of(key) {
            sources.record(path.to_vec(), source.clone());
        }
        for (below, source) in sender.winners.below(&path) {
            sources.record(below.to_vec(), source.clone());
        }
    }
    layers.inherited = Some(InheritedInputs { values: Arc::new(inherited), sources: Arc::new(sources), files: Arc::new(files) });

    let mut overrides = LayeredOverrides::new();
    for (key, value) in call.with.into_iter().flatten() {
        overrides.insert_supplied(OverrideOrigin::Data, key.clone(), value.clone(), call.supplier(key));
        layers.value_tiers.insert(key.clone(), SourceTier::Input);
        let bound = call.with_files.map(|files| files.select(&[ValuePathSegment::Key(key.clone())])).unwrap_or_default();
        layers.caller_input_records.insert(
            key.clone(),
            CallerInputRecord::new(value.clone(), call.context.clone()).explicit().with_file_values(bound),
        );
    }
    for (key, value) in invocation.overrides.values() {
        let origin = invocation.overrides.origin_of(key);
        match invocation.overrides.suppliers().get(key) {
            Some(supplier) => overrides.insert_supplied(origin, key.clone(), value.clone(), supplier.clone()),
            None => overrides.insert(origin, key.clone(), value.clone()),
        }
        layers.value_tiers.insert(key.clone(), SourceTier::Invocation);
        if let Some(record) = invocation.records.get(key) {
            layers.caller_input_records.insert(key.clone(), record.clone());
        }
    }
    layers.set_layered_overrides(overrides);

    let nearest_first = call.defaults.into_iter().chain([&sender.local_defaults, &sender.received_defaults]);
    for (key, record) in nearest_first.flatten() {
        if !record.raw().is_null() && !sender.isolated.contains(key) {
            layers.data_defaults.entry(key.clone()).or_insert_with(|| record.clone());
        }
    }
    layers
}
