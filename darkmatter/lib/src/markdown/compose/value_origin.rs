//! Whether a frontmatter value is an authored instruction or data.
//!
//! Darkmatter scans authored text for `{{ … }}`, `{{{ … }}}`, and whole-value
//! `$( … )` **once**. Everything an operation produces is data and is never
//! scanned again: an expression result, a file read, shell output, a literal
//! escape's output, a caller's data override, and the composed values a parent
//! hands to a transcluded child. Origin travels beside the value, never inside
//! it, so no in-band escaping is needed and no string is judged by how it looks.
//!
//! Body text carries the same distinction as byte ranges
//! ([`DataRanges`](super::body_origin::DataRanges)).

use serde_json::Value;
use std::collections::{BTreeSet, HashMap};
use std::ops::Range;
use std::sync::Arc;

use super::expression::trace::LoadOrigin;

/// Where a caller-supplied override value came from.
///
/// [`Authored`](Self::Authored) values are templates, exactly like text written
/// in the document: a person typed them (`md compose --set`, `key=value`).
/// [`Data`](Self::Data) values are inert: Darkmatter never evaluates their
/// `{{ … }}`, converts their `{{{ … }}}`, or runs their `$( … )`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum OverrideOrigin {
    /// A person wrote the value; it is scanned once like authored frontmatter.
    #[default]
    Authored,
    /// An operation produced the value; it is never scanned.
    Data,
}

/// The operation that supplied a document value, independent of its display wording.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SupplySite {
    /// A task's `with:` value; [`SupplyFacts::key`] names it when known.
    With,
    /// A command-line `key=value` setter or `--set` override.
    Setter,
    /// The `set` option of the directive that includes the document.
    DirectiveSet,
    /// A lifecycle `set` action; [`SupplyFacts::event`] names the event
    /// whose stack ran it when that is known.
    LifecycleSet,
    /// A lifecycle action's `with:` value, named by [`SupplyFacts::action`]
    /// and [`SupplyFacts::key`].
    LifecycleAction,
    #[allow(missing_docs)]
    Parent,
    #[allow(missing_docs)]
    State,
    #[allow(missing_docs)]
    Default,
    /// A value the caller passed as data.
    Data,
    #[default]
    #[allow(missing_docs)]
    Caller,
}

impl SupplySite {
    /// The token an event sends for this operation.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::With => "with", Self::Setter => "setter", Self::DirectiveSet => "directive_set",
            Self::LifecycleSet => "lifecycle_set", Self::LifecycleAction => "lifecycle_action", Self::Parent => "parent",
            Self::State => "state", Self::Default => "default", Self::Data => "data", Self::Caller => "caller",
        }
    }
}

/// A supplier's typed identity: the operation and the names it proves. An
/// event sends these and its template writes the sentence; [`Self::noun`] is
/// for native `Display` only.
///
/// Persisted in a reference record's attributes, so its serialized form is
/// what the reference graph round-trips.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SupplyFacts {
    #[allow(missing_docs)]
    pub site: SupplySite,
    /// The lifecycle action whose `with:` supplied the value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
    /// The `with:` key that supplied the value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The lifecycle event whose stack set the value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub event: Option<String>,
    /// The `key=value` setter as written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub setter_argument: Option<String>,
    /// The phrase naming the supplier in a native message.
    pub noun: String,
}

impl SupplyFacts {
    /// A caller supplier known only by its native `noun`.
    #[must_use]
    pub fn caller(noun: impl Into<String>) -> Self {
        Self { noun: noun.into(), ..Self::default() }
    }

    /// These facts as a schema problem's attribution.
    pub(crate) fn problem_supplier(&self) -> simplified_schema::ProblemSupplier {
        simplified_schema::ProblemSupplier {
            operation: self.site.as_str(), action: self.action.clone(), key: self.key.clone(),
            event: self.event.clone(), setter_argument: self.setter_argument.clone(),
        }
    }

    /// Writes the names this supplier proves into an event's `detail`:
    /// `supplier_action`, `supplier_key`, `supplier_event`, and
    /// `setter_argument`, each only when known. The operation's token goes
    /// under the field the template declares for it (`via` or `supplier`).
    pub fn write_operands(&self, detail: &mut serde_json::Map<String, Value>) {
        let operands = [
            ("supplier_action", &self.action), ("supplier_key", &self.key),
            ("supplier_event", &self.event), ("setter_argument", &self.setter_argument),
        ];
        for (field, value) in operands {
            if let Some(value) = value { detail.insert(field.to_string(), value.clone().into()); }
        }
    }
}

/// The noun of a command-line setter, as the text before and after its
/// argument.
const SETTER_NOUN: (&str, &str) = ("the command-line setter `", "`");

/// The names a [`Supplier`] proves beyond its operation.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct SupplyNames {
    action: Option<String>,
    key: Option<String>,
    event: Option<String>,
}

/// Who supplied a top-level frontmatter value the document did not author:
/// a caller override, a setter, a task's `with:`, an `initialize` `set`.
///
/// Composition records one for each key a supplier won, where the winner is
/// chosen, and every finding about that key's value reads it from there. A
/// supplied value is never located at, or excerpted from, the document's own
/// (displaced) value of the key: the finding names the supplier and, when
/// [`at`](Self::at) proves where the supplier wrote the value, points there,
/// otherwise names only the document's file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Supplier {
    // A boxed slice: the type sits inside error variants that must stay
    // small.
    noun: Box<str>,
    /// Whether `noun` is [`SETTER_NOUN`] around a `key=value` argument. A
    /// flag, not a second string: the type sits inside error variants that
    /// must stay small.
    names_argument: bool,
    site: SupplySite,
    /// Boxed for the same size reason as `names_argument`.
    names: Option<Box<SupplyNames>>,
    origin: crate::user_events::EventOrigin,
    at: Option<(std::path::PathBuf, crate::markdown::types::AuthoredSpan)>,
    captured: Option<Arc<crate::user_events::source::CapturedSite>>,
}

impl Supplier {
    /// A caller supplier named by `noun`, a phrase that completes "the value came
    /// from …" (``a command-line override (`--set`)``) in native messages
    /// only: an event names the supplier from [`Self::facts`]. Prefer the
    /// typed constructors ([`Self::task_with`], [`Self::lifecycle_action`],
    /// [`Self::lifecycle_set`]); hosts use [`Self::with_origin`] for values
    /// supplied by an authored action.
    #[must_use]
    pub fn new(noun: impl Into<String>) -> Self {
        Self { noun: noun.into().into_boxed_str(), names_argument: false, site: SupplySite::Caller, names: None, origin: crate::user_events::EventOrigin::Caller, at: None, captured: None }
    }

    /// The supplier of a value a task's `with.<key>` wrote.
    #[must_use]
    pub fn task_with(key: &str) -> Self {
        let mut supplier = Self::new(format!("the task's `with.{key}`")).with_site(SupplySite::With).with_origin(crate::user_events::EventOrigin::Author);
        supplier.names = Some(Box::new(SupplyNames { key: Some(key.to_string()), ..SupplyNames::default() }));
        supplier
    }

    /// The supplier of a value the lifecycle `action`'s `with.<key>` wrote
    /// (a `retry` or `proxy` passing values to the next attempt).
    #[must_use]
    pub fn lifecycle_action(action: &str, key: &str) -> Self {
        let mut supplier = Self::new(format!("the `{action}` action's `with.{key}`"))
            .with_site(SupplySite::LifecycleAction).with_origin(crate::user_events::EventOrigin::Author);
        supplier.names = Some(Box::new(SupplyNames { action: Some(action.to_string()), key: Some(key.to_string()), event: None }));
        supplier
    }

    /// The supplier of a value a lifecycle `set` action wrote: in the stack
    /// of `event` when the host knows it, else earlier in the run.
    #[must_use]
    pub fn lifecycle_set(event: Option<&str>) -> Self {
        let noun = match event {
            Some(event) => format!("the `{event}` stack's `set` action"),
            None => "a lifecycle `set` earlier in the run".to_string(),
        };
        let mut supplier = Self::new(noun).with_site(SupplySite::LifecycleSet).with_origin(crate::user_events::EventOrigin::Author);
        supplier.names = event.map(|event| Box::new(SupplyNames { event: Some(event.to_string()), ..SupplyNames::default() }));
        supplier
    }

    /// Retain the typed operation where a host chooses a value's supplier.
    #[must_use]
    pub fn with_site(mut self, site: SupplySite) -> Self {
        self.site = site;
        self
    }

    #[allow(missing_docs)]
    pub fn site(&self) -> SupplySite { self.site }

    /// The operation and names this supplier proves, without its authored
    /// site.
    pub fn facts(&self) -> SupplyFacts {
        let names = self.names.as_deref();
        SupplyFacts {
            site: self.site,
            action: names.and_then(|names| names.action.clone()),
            key: names.and_then(|names| names.key.clone()),
            event: names.and_then(|names| names.event.clone()),
            setter_argument: self.setter_argument().map(str::to_string),
            noun: self.noun.to_string(),
        }
    }

    /// This supplier, proven to have written the value at `span` of `file`.
    #[must_use]
    pub fn written_at(mut self, file: impl Into<std::path::PathBuf>, span: crate::markdown::types::AuthoredSpan) -> Self {
        self.at = Some((file.into(), span));
        self
    }

    /// This supplier with the authored site it wrote the value at, cut from
    /// the supplier's own source: a finding about the value shows that
    /// excerpt, never the receiving document's text. Pair it with
    /// [`Self::written_at`] so the finding is located there too.
    #[must_use]
    pub fn with_captured(mut self, site: Arc<crate::user_events::source::CapturedSite>) -> Self {
        self.captured = Some(site);
        self
    }

    /// The authored site captured with [`Self::with_captured`].
    pub fn captured(&self) -> Option<&Arc<crate::user_events::source::CapturedSite>> {
        self.captured.as_ref()
    }

    /// The phrase naming the supplier in a native message.
    pub fn noun(&self) -> &str {
        &self.noun
    }

    /// Who supplied the value, independently of the operation that passed it.
    #[must_use]
    pub fn with_origin(mut self, origin: crate::user_events::EventOrigin) -> Self {
        self.origin = origin;
        self
    }

    #[allow(missing_docs)]
    pub fn origin(&self) -> crate::user_events::EventOrigin { self.origin }

    /// Where the supplier wrote the value, when that is proven.
    pub fn at(&self) -> Option<(&std::path::Path, &crate::markdown::types::AuthoredSpan)> {
        self.at.as_ref().map(|(file, span)| (file.as_path(), span))
    }

    /// The default supplier of a `--set` override key.
    pub(crate) fn set_override() -> Self {
        Self::new("a command-line override (`--set`)").with_site(SupplySite::Setter)
    }

    /// The default supplier of a data override key.
    pub(crate) fn data_override() -> Self {
        Self::new("a value the caller supplied as data").with_site(SupplySite::Data)
    }

    /// The supplier of a key `--state` filled because the document left it
    /// absent or `null`.
    pub(crate) fn external_state() -> Self {
        Self::new("the composition state (`--state`)").with_site(SupplySite::State)
    }

    /// The supplier of a key a caller's fallback value
    /// ([`with_data_defaults`](super::ComposeOptions::with_data_defaults))
    /// filled because nothing else set it.
    pub(crate) fn data_default() -> Self {
        Self::new("a default value the caller supplied").with_site(SupplySite::Default)
    }

    /// The supplier of a value a child document takes from the document that
    /// includes it.
    pub(crate) fn including_document() -> Self {
        Self::new("the including document").with_site(SupplySite::Parent).with_origin(crate::user_events::EventOrigin::Author)
    }

    /// The supplier of a key the including directive's `set` wrote.
    pub(crate) fn directive_set() -> Self {
        Self::new("the including directive's `set` option").with_site(SupplySite::DirectiveSet).with_origin(crate::user_events::EventOrigin::Author)
    }

    /// The supplier of a key the `key=value` setter `argument` wrote.
    #[must_use]
    pub fn setter(argument: &str) -> Self {
        let (before, after) = SETTER_NOUN;
        let mut supplier = Self::new(format!("{before}{argument}{after}")).with_site(SupplySite::Setter);
        supplier.names_argument = true;
        supplier
    }

    /// The `key=value` argument as written, when a command-line setter
    /// supplied the value.
    pub fn setter_argument(&self) -> Option<&str> {
        let (before, after) = SETTER_NOUN;
        self.names_argument.then(|| &self.noun[before.len()..self.noun.len() - after.len()])
    }
}

/// The supplier of each frontmatter value a document did not author, recorded
/// where the winner is chosen
/// ([`prepare_frontmatter_for_compose`](super::util::prepare_frontmatter_for_compose)
/// and the setter plan): a whole top-level key, or a value filled below a key
/// whose mapping the document wrote. A value absent from it is the document's
/// own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ValueWinners {
    supplied: HashMap<String, Supplier>,
    /// Values filled below a mapping the document wrote, each covering its
    /// whole subtree.
    nested: Vec<(Vec<ValuePathSegment>, Supplier)>,
}

impl ValueWinners {
    /// Records `supplier` as the winner of `key`.
    pub(crate) fn supplied(&mut self, key: &str, supplier: Supplier) {
        self.supplied.insert(key.to_string(), supplier);
    }

    /// The supplier of `key`'s value; `None` when the document wrote it.
    pub(crate) fn supplier_of(&self, key: &str) -> Option<&Supplier> {
        self.supplied.get(key)
    }

    /// Records `supplier` as the winner of the value at `path`, below the
    /// top level.
    pub(crate) fn supplied_at(&mut self, path: Vec<ValuePathSegment>, supplier: Supplier) {
        self.nested.push((path, supplier));
    }

    /// The supplier of the value at `path`: its top-level key's, else the one
    /// that filled a value at or above `path`; `None` when the document wrote
    /// it.
    pub(crate) fn supplier_at(&self, path: &[ValuePathSegment]) -> Option<&Supplier> {
        let top = match path.first() {
            Some(ValuePathSegment::Key(key)) => self.supplied.get(key),
            _ => None,
        };
        top.or_else(|| self.nested.iter().find(|(filled, _)| path.starts_with(filled)).map(|(_, supplier)| supplier))
    }

    /// Whether a supplier filled a value below top-level `key`.
    pub(crate) fn filled_below(&self, key: &str) -> bool {
        self.nested.iter().any(|(path, _)| matches!(path.first(), Some(ValuePathSegment::Key(top)) if top == key))
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.supplied.is_empty() && self.nested.is_empty()
    }

    /// Every key a supplier won.
    pub(crate) fn keys(&self) -> impl Iterator<Item = &str> {
        self.supplied.keys().map(String::as_str)
    }
}

/// One layer of top-level frontmatter overrides with a single origin.
///
/// Layers are applied in order by
/// [`ComposeOptions::with_override_layers`](super::ComposeOptions::with_override_layers):
/// a later layer's key replaces an earlier layer's key, and the key takes the
/// origin of the layer that supplied it.
#[derive(Debug, Clone, PartialEq)]
pub struct OverrideLayer {
    /// Origin of every value in [`values`](Self::values).
    pub origin: OverrideOrigin,
    /// A JSON object of top-level frontmatter keys. Any other JSON value
    /// contributes no keys.
    pub values: Value,
}

impl OverrideLayer {
    /// A layer of templates a person wrote.
    #[must_use]
    pub fn authored(values: Value) -> Self {
        Self {
            origin: OverrideOrigin::Authored,
            values,
        }
    }

    /// A layer of inert values an operation produced.
    #[must_use]
    pub fn data(values: Value) -> Self {
        Self {
            origin: OverrideOrigin::Data,
            values,
        }
    }
}

/// One step of a path from the frontmatter root to a value.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ValuePathSegment {
    /// A mapping key.
    Key(String),
    /// A list position.
    Index(usize),
}

/// Which input of a document supplied a value, from the document's own
/// frontmatter up to the invocation. It says how the value ranked, never
/// whether it is a template: that is [`OverrideOrigin`]'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SourceTier {
    /// The document wrote the value.
    Document,
    /// The document left the value absent or `null` and took it from the
    /// state it inherits
    /// ([`ComposeOptions::with_inherited_frontmatter`](super::ComposeOptions::with_inherited_frontmatter),
    /// or the state of the document that includes it).
    Inherited,
    /// An input of this one call: a data override, or the including
    /// directive's `set` option.
    Input,
    /// The invocation: a `--set` override or a `key=value` setter.
    Invocation,
    /// A write the host made while the document ran.
    Runtime,
    /// A caller fallback
    /// ([`ComposeOptions::with_data_defaults`](super::ComposeOptions::with_data_defaults)).
    DataDefault,
    /// A `default(...)` of the document's schema.
    SchemaDefault,
}

/// Where one winning frontmatter value came from: how it ranked, who supplied
/// it, and the context its relative file references resolve in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValueSource {
    tier: SourceTier,
    supplier: Supplier,
    context: biscuit_file::FileResolutionContext,
}

impl ValueSource {
    #[allow(missing_docs)]
    pub fn new(tier: SourceTier, supplier: Supplier, context: biscuit_file::FileResolutionContext) -> Self {
        Self { tier, supplier, context }
    }

    #[allow(missing_docs)]
    pub fn tier(&self) -> SourceTier { self.tier }

    #[allow(missing_docs)]
    pub fn supplier(&self) -> &Supplier { &self.supplier }

    /// The context of the file (or launch directory) that wrote the value.
    pub fn context(&self) -> &biscuit_file::FileResolutionContext { &self.context }

    /// This source ranked at `tier`, with the same supplier and context: a
    /// value keeps who wrote it and where when a later document receives it.
    #[must_use]
    pub fn at_tier(mut self, tier: SourceTier) -> Self {
        self.tier = tier;
        self
    }
}

/// The source of each frontmatter value, keyed by its path from the root.
///
/// An entry covers its whole subtree until a deeper entry says otherwise, so
/// a value one source owns entirely is one entry at its root, and a mapping
/// two documents contributed to holds one entry per contributed leaf. The
/// entry at the empty path, when present, covers every value no other entry
/// does.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValueSources {
    entries: std::collections::BTreeMap<Vec<ValuePathSegment>, ValueSource>,
}

impl ValueSources {
    #[allow(missing_docs)]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records `source` as the owner of the value at `path` and of everything
    /// below it, replacing what was recorded there.
    pub fn record(&mut self, path: Vec<ValuePathSegment>, source: ValueSource) {
        self.entries.retain(|existing, _| !existing.starts_with(&path));
        self.entries.insert(path, source);
    }

    /// The source of the value at `path`: the deepest entry at or above it.
    pub fn source_at(&self, path: &[ValuePathSegment]) -> Option<&ValueSource> {
        (0..=path.len()).rev().find_map(|depth| self.entries.get(&path[..depth]))
    }

    /// The source of top-level `key`'s value.
    pub fn source_of(&self, key: &str) -> Option<&ValueSource> {
        self.source_at(&[ValuePathSegment::Key(key.to_string())])
    }

    /// Every entry, in path order.
    pub fn iter(&self) -> impl Iterator<Item = (&[ValuePathSegment], &ValueSource)> {
        self.entries.iter().map(|(path, source)| (path.as_slice(), source))
    }

    /// Every entry strictly below `path`, in path order.
    pub fn below<'a>(&'a self, path: &'a [ValuePathSegment]) -> impl Iterator<Item = (&'a [ValuePathSegment], &'a ValueSource)> {
        self.iter().filter(move |(existing, _)| existing.len() > path.len() && existing.starts_with(path))
    }

    #[allow(missing_docs)]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Drops every entry whose path `frontmatter` no longer holds, as when a
    /// host removes a supplied value after composition. The empty path stays.
    pub fn retain_present(&mut self, frontmatter: &serde_json::Map<String, Value>) {
        self.entries.retain(|path, _| {
            let Some((ValuePathSegment::Key(first), rest)) = path.split_first() else {
                return path.is_empty();
            };
            let mut node = frontmatter.get(first);
            for segment in rest {
                node = match (segment, node) {
                    (ValuePathSegment::Key(key), Some(value)) => value.get(key),
                    (ValuePathSegment::Index(index), Some(value)) => value.get(index),
                    (_, None) => None,
                };
            }
            node.is_some()
        });
    }
}

/// The live state a document inherits beneath its own frontmatter
/// ([`ComposeOptions::with_inherited_frontmatter`](super::ComposeOptions::with_inherited_frontmatter)).
#[derive(Clone, PartialEq)]
pub(crate) struct InheritedFrontmatter {
    pub(crate) values: Arc<serde_json::Map<String, Value>>,
    pub(crate) sources: Arc<ValueSources>,
}

/// One inherited string the document took, with the context it was written
/// in: the document's schema may select it as a file reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct InheritedLeaf {
    pub(crate) path: Vec<ValuePathSegment>,
    pub(crate) raw: Value,
    pub(crate) origin: biscuit_file::FileResolutionContext,
    /// The sender's file binding for this leaf, keyed from the leaf (the
    /// empty path); empty when the sender bound none.
    pub(crate) files: crate::markdown::compose::FileValueBindings,
}

/// The frontmatter values that are data, as paths from the root.
///
/// A path marks its whole subtree: `[replace]` makes every leaf under
/// `replace` data. Paths not covered by any entry are authored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub(crate) struct DataPaths {
    paths: BTreeSet<Vec<ValuePathSegment>>,
}

impl DataPaths {
    /// The marked paths, in sorted order.
    pub(crate) fn paths(&self) -> impl ExactSizeIterator<Item = &Vec<ValuePathSegment>> {
        self.paths.iter()
    }

    /// Marks `path` and everything below it as data.
    pub(crate) fn mark(&mut self, path: Vec<ValuePathSegment>) {
        if self.is_data(&path) {
            return;
        }
        self.paths.retain(|existing| !existing.starts_with(&path));
        self.paths.insert(path);
    }

    /// Marks the whole value of top-level `key` as data.
    pub(crate) fn mark_key(&mut self, key: &str) {
        self.mark(vec![ValuePathSegment::Key(key.to_string())]);
    }

    /// Marks each leaf `overlay` supplies below `prefix` as data.
    ///
    /// A non-empty object recurses, because a deep merge keeps the siblings it
    /// does not name; anything else (a scalar, an array, an empty object)
    /// replaces the value at its path wholesale.
    pub(crate) fn mark_leaves(&mut self, prefix: &mut Vec<ValuePathSegment>, overlay: &Value) {
        match overlay {
            Value::Object(map) if !map.is_empty() => {
                for (key, value) in map {
                    prefix.push(ValuePathSegment::Key(key.clone()));
                    self.mark_leaves(prefix, value);
                    prefix.pop();
                }
            }
            _ => self.mark(prefix.clone()),
        }
    }

    /// Makes top-level `key` authored again, as when an authored override
    /// replaces it.
    pub(crate) fn clear_key(&mut self, key: &str) {
        self.paths
            .retain(|path| path.first() != Some(&ValuePathSegment::Key(key.to_string())));
    }

    /// Makes the value at `path` authored again, keeping every other value's
    /// origin.
    ///
    /// A mark on an ancestor covers `path` too, so it is split into marks on the
    /// values beside the path; `root` is the frontmatter that names them.
    pub(crate) fn clear_path(&mut self, path: &[ValuePathSegment], root: &Value) {
        self.paths.retain(|existing| !existing.starts_with(path));
        let Some(ancestor) = self.paths.iter().find(|marked| path.starts_with(marked)).cloned() else {
            return;
        };
        self.paths.remove(&ancestor);
        let mut prefix = Vec::with_capacity(path.len());
        let mut current = Some(root);
        for step in path {
            let on_route = prefix.len() >= ancestor.len();
            if on_route {
                for sibling in children_of(current).filter(|sibling| sibling != step) {
                    let mut marked = prefix.clone();
                    marked.push(sibling);
                    self.paths.insert(marked);
                }
            }
            current = match step {
                ValuePathSegment::Key(key) => current.and_then(|value| value.get(key)),
                ValuePathSegment::Index(index) => current.and_then(|value| value.get(index)),
            };
            prefix.push(step.clone());
        }
    }

    /// Whether the value at `path` is data.
    pub(crate) fn is_data(&self, path: &[ValuePathSegment]) -> bool {
        self.paths.iter().any(|marked| path.starts_with(marked))
    }

    /// Whether top-level `key` is wholly data.
    pub(crate) fn is_data_key(&self, key: &str) -> bool {
        self.is_data(&[ValuePathSegment::Key(key.to_string())])
    }

    /// `value` at `path` with every data leaf replaced by `null`, so a caller
    /// that classifies or analyzes templates sees authored text only.
    pub(crate) fn authored_view(&self, path: &mut Vec<ValuePathSegment>, value: &Value) -> Value {
        if self.is_data(path) {
            return Value::Null;
        }
        match value {
            Value::Array(items) => Value::Array(
                items
                    .iter()
                    .enumerate()
                    .map(|(index, item)| {
                        path.push(ValuePathSegment::Index(index));
                        let view = self.authored_view(path, item);
                        path.pop();
                        view
                    })
                    .collect(),
            ),
            Value::Object(map) => Value::Object(
                map.iter()
                    .map(|(key, item)| {
                        path.push(ValuePathSegment::Key(key.clone()));
                        let view = self.authored_view(path, item);
                        path.pop();
                        (key.clone(), view)
                    })
                    .collect(),
            ),
            other => other.clone(),
        }
    }
}

fn children_of(value: Option<&Value>) -> impl Iterator<Item = ValuePathSegment> + '_ {
    let keys = value.and_then(Value::as_object).into_iter().flatten().map(|(key, _)| ValuePathSegment::Key(key.clone()));
    let indexes = value.and_then(Value::as_array).into_iter().flatten().enumerate().map(|(index, _)| ValuePathSegment::Index(index));
    keys.chain(indexes)
}

/// Origin of one document's frontmatter during composition.
///
/// Captured once, after caller overrides and inherited state are merged and
/// before any frontmatter scan.
#[derive(Debug, Clone, Default)]
pub(crate) struct FrontmatterProvenance {
    /// Each authored top-level string exactly as written, before any scan.
    /// Data keys are absent.
    authored: HashMap<String, String>,
    /// Leaves that are data. Grows as scans produce values.
    data: DataPaths,
    /// The expression that produced each top-level key's current value, for
    /// a key whose authored value is wholly one `{{ expr }}`.
    expressions: HashMap<String, ExpressionOrigin>,
    /// The top-level keys a supplier won ([`ValueWinners`]): the document's
    /// line for one holds the value it displaced.
    supplied: BTreeSet<String>,
}

/// The whole-value `{{ expr }}` that produced a top-level key's value: where
/// it was authored and, for a direct `load_data` result, the source the
/// value was read from. Destination schema failures on the key name both.
#[derive(Debug, Clone)]
pub(crate) struct ExpressionOrigin {
    /// The string the expression was scanned in, which the authored scalar
    /// must still decode to for [`Self::span`] to project.
    pub(crate) scanned: String,
    /// Byte range of the `{{ … }}` in [`Self::scanned`].
    pub(crate) span: Range<usize>,
    /// The source of a direct load.
    pub(crate) load: Option<Arc<LoadOrigin>>,
}

impl FrontmatterProvenance {
    pub(crate) fn new(authored: HashMap<String, String>, data: DataPaths) -> Self {
        Self { authored, data, expressions: HashMap::new(), supplied: BTreeSet::new() }
    }

    /// Records that a supplier, not the document, wrote top-level `key`.
    pub(crate) fn mark_supplied(&mut self, key: &str) {
        self.supplied.insert(key.to_string());
    }

    /// Whether a supplier, not the document, wrote top-level `key`.
    pub(crate) fn is_supplied(&self, key: &str) -> bool {
        self.supplied.contains(key)
    }

    /// The provenance of a frontmatter whose every value is authored.
    pub(crate) fn all_authored(frontmatter: &crate::markdown::frontmatter::Frontmatter) -> Self {
        let authored = frontmatter
            .as_map()
            .iter()
            .filter_map(|(key, value)| value.as_str().map(|s| (key.clone(), s.to_string())))
            .collect();
        Self::new(authored, DataPaths::default())
    }

    /// The authored text of top-level `key` before any scan, when `key` is an
    /// authored string.
    pub(crate) fn authored_source(&self, key: &str) -> Option<&str> {
        self.authored.get(key).map(String::as_str)
    }

    /// Records `value` as the authored text of top-level `key`, which a person
    /// has just supplied; a non-string value has no authored text.
    pub(crate) fn set_authored_source(&mut self, key: &str, value: Option<&Value>) {
        self.expressions.remove(key);
        match value.and_then(Value::as_str) {
            Some(text) => self.authored.insert(key.to_string(), text.to_string()),
            None => self.authored.remove(key),
        };
    }

    /// Whether `key`'s authored value is a whole-value `$( … )` shell
    /// candidate. See [`authored_shell_candidate`].
    pub(crate) fn is_authored_shell_candidate(&self, key: &str) -> bool {
        self.authored_source(key).is_some_and(authored_shell_candidate)
    }

    /// Records the expression that produced top-level `key`'s value, or that
    /// no whole-value expression did (`None`).
    pub(crate) fn set_expression_origin(&mut self, key: &str, origin: Option<ExpressionOrigin>) {
        match origin {
            Some(origin) => self.expressions.insert(key.to_string(), origin),
            None => self.expressions.remove(key),
        };
    }

    /// Every top-level key whose value a whole-value expression produced.
    pub(crate) fn expression_origins(&self) -> &HashMap<String, ExpressionOrigin> {
        &self.expressions
    }

    pub(crate) fn data(&self) -> &DataPaths {
        &self.data
    }

    pub(crate) fn data_mut(&mut self) -> &mut DataPaths {
        &mut self.data
    }
}

/// Whether an **authored** frontmatter string is a whole-value `$( … )` shell
/// candidate.
///
/// The one shell-shape predicate shared by the runtime scan, preflight
/// collection, and the interpolation deferral mark (R1.2). It is only ever
/// applied to the authored source value, so interpolation can supply a
/// command's arguments but never its shape, and shell output that looks like
/// `$( … )` stays data.
pub(crate) fn authored_shell_candidate(source: &str) -> bool {
    source.trim_start().starts_with("$(")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn key(k: &str) -> ValuePathSegment {
        ValuePathSegment::Key(k.to_string())
    }

    #[test]
    fn a_marked_path_covers_its_subtree_only() {
        let mut data = DataPaths::default();
        data.mark(vec![key("a"), key("b")]);
        assert!(data.is_data(&[key("a"), key("b")]));
        assert!(data.is_data(&[key("a"), key("b"), ValuePathSegment::Index(0)]));
        assert!(!data.is_data(&[key("a")]));
        assert!(!data.is_data(&[key("a"), key("c")]));
    }

    #[test]
    fn overlay_leaves_mark_only_what_the_overlay_names() {
        let mut data = DataPaths::default();
        data.mark_leaves(&mut Vec::new(), &json!({"a": {"x": "{{ y }}"}, "b": [1]}));
        assert!(data.is_data(&[key("a"), key("x")]));
        assert!(!data.is_data(&[key("a"), key("sibling")]));
        assert!(data.is_data_key("b"));
    }

    #[test]
    fn clearing_a_key_makes_it_authored_again() {
        let mut data = DataPaths::default();
        data.mark_key("a");
        data.mark(vec![key("b"), key("c")]);
        data.clear_key("a");
        assert!(!data.is_data_key("a"));
        assert!(data.is_data(&[key("b"), key("c")]));
    }

    #[test]
    fn clearing_a_path_keeps_the_values_beside_it() {
        let mut data = DataPaths::default();
        data.mark_key("a");
        let root = json!({"a": {"b": {"c": 1, "d": 2}, "e": 3, "items": [4, 5]}});
        data.clear_path(&[key("a"), key("b"), key("c")], &root);
        assert!(!data.is_data(&[key("a"), key("b"), key("c")]));
        assert!(data.is_data(&[key("a"), key("b"), key("d")]));
        assert!(data.is_data(&[key("a"), key("e")]));
        assert!(data.is_data(&[key("a"), key("items"), ValuePathSegment::Index(1)]));
        assert!(!data.is_data(&[key("a")]));

        let mut data = DataPaths::default();
        data.mark_key("items");
        data.clear_path(&[key("items"), ValuePathSegment::Index(1)], &json!({"items": [4, 5, 6]}));
        assert!(data.is_data(&[key("items"), ValuePathSegment::Index(0)]));
        assert!(!data.is_data(&[key("items"), ValuePathSegment::Index(1)]));
        assert!(data.is_data(&[key("items"), ValuePathSegment::Index(2)]));
    }

    #[test]
    fn clearing_a_path_drops_marks_below_it_and_leaves_others() {
        let mut data = DataPaths::default();
        data.mark(vec![key("a"), key("b"), key("c")]);
        data.mark(vec![key("z")]);
        data.clear_path(&[key("a"), key("b")], &json!({"a": {"b": {"c": 1}}, "z": 2}));
        assert!(!data.is_data(&[key("a"), key("b"), key("c")]));
        assert!(data.is_data_key("z"));
    }

    #[test]
    fn the_authored_view_nulls_data_leaves() {
        let mut data = DataPaths::default();
        data.mark(vec![key("a"), key("x")]);
        let view = data.authored_view(
            &mut vec![key("a")],
            &json!({"x": "{{ data }}", "y": "{{ authored }}"}),
        );
        assert_eq!(view, json!({"x": null, "y": "{{ authored }}"}));
    }

    #[test]
    fn the_shell_candidate_is_decided_on_the_trimmed_start() {
        assert!(authored_shell_candidate("$(echo x)"));
        assert!(authored_shell_candidate("  $(echo x)"));
        assert!(!authored_shell_candidate("see $(echo x)"));
        assert!(!authored_shell_candidate("{{ cmd }}"));
    }
}
