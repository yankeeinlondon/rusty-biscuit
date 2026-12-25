//! Schema-driven eager-`file` value rewrite (normalization).
//!
//! Walks a compiled JSON Schema and finds every present, non-null value
//! under an eager `format: darkmatter-file` marker. Two callers use the walk:
//!
//! - the public [`EffectiveSchema::normalize_frontmatter`] rewrites each such
//!   value to portable text (the projection `relative(value)` /
//!   `dirname(value)` produce) and keeps no file identity;
//! - composition ([`eager_leaf_changes`]) hands each leaf to a callback that
//!   selects or reuses the bound file and returns its launch spelling.
//!
//! Either way the walk judges union arms against the original instance, never
//! a partly rewritten copy, so a supplied value keeps its caller origin.
//! Pure: it returns the changes and never mutates inputs.
//!
//! [`EffectiveSchema::normalize_frontmatter`]: super::EffectiveSchema::normalize_frontmatter
//!
//! The trigger is the compiled-schema marker `format: darkmatter-file` (the
//! eager `file(eager)` arm of [`super::simplified::SimplifiedType::File`]),
//! never the lazy `format: darkmatter-file-reference` marker (Decision #1).
//! Walking the compiled schema (rather than the SimplifiedSchema AST) means
//! raw JSON Schema authors who use Darkmatter's eager format get the same
//! normalization as SimplifiedSchema authors.
//!
//! Resolution consumes the shared document-backed context anchored at the
//! document `base_dir` — the same resolver the eager `file` validator resolves
//! through (implicit paths document-first then repository, no launch-area
//! fallback; D2) — so the stored value resolves identically at prepare time and
//! at every later read (Decision #5). The projection itself goes through
//! [`make_portable_relative`] so the stored string uses `/` separators on every
//! OS (Decision #2 / cross-platform stability).
//!
//! A local `$ref` is followed to its definition (recursive types lower to
//! root `$defs`), applying the reference's sibling keywords along with the
//! target. A reference that names nothing never authorizes a rewrite.
//! Revisiting a definition at a deeper value is normal for a recursive type;
//! only re-entering the same definition with the same value, which descends
//! nowhere, is cut short.
//!
//! See `darkmatter/features/2026-06-27-file-property-rewrite/spec.md` for
//! the full contract (Decisions #1–#9).
//!
//! [`ResolutionContext`]: crate::markdown::compose::expression::ResolutionContext
//! [`make_portable_relative`]: crate::markdown::compose::expression::path_projection::make_portable_relative

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use biscuit_file::FileReference;
use jsonschema::Validator;
use serde_json::Value;

use simplified_schema::format::DARKMATTER_FILE_FORMAT;
use super::scope::SchemaScope;
use super::validate::{self, CallerOrigins, ValidatorCache, error_top_level_key};
use crate::markdown::compose::ValuePathSegment;
use crate::markdown::compose::expression::path_projection::make_portable_relative_in_context;
use crate::markdown::compose::expression::resolve_ctx::{
    is_remote_url, normalize_path_arg, resolve_document_file_ref,
};

/// Outcome of normalizing a frontmatter instance against a schema.
///
/// Mirrors [`simplified_schema::coerce::CoercionOutcome`]'s shape: the (possibly
/// rewritten) instance plus a flag telling the caller whether anything
/// actually changed. Pure — the caller's input is never mutated.
#[derive(Debug, Clone)]
pub struct NormalizationOutcome {
    /// The rewritten instance (a clone when nothing changed).
    pub value: Value,
    /// Whether at least one eager-`file` value was actually rewritten.
    pub changed: bool,
}

/// Top-level dispatcher: rewrites every present eager-`file` value in
/// `instance` according to `json_schema`.
///
/// Pure: never mutates inputs. `base_dir` is the prompt document directory the
/// eager-`file` format validator resolves against, so the rewrite resolves
/// through the identical document-first-then-repository order the read side uses.
/// `fallback` (the launch area) is part of the arm validators' cache identity
/// but is not a resolution input (D2).
///
/// `composition_pending` carries the set of top-level keys still holding a
/// `$(...)` shell expression (compose pre-shell stage). The rewrite skips
/// those keys verbatim so a not-yet-expanded value is never rewritten
/// (Decision #4); their post-shell re-validation will handle them.
///
/// For a root `anyOf` union, the rewrite runs through every arm that accepts
/// the (already-converted) instance and is committed only when those arms
/// agree on the result, so the written order of the arms never matters
/// (Decision #8/#9).
///
/// Union arms are judged with validators from the process-wide
/// [`ValidatorCache`] (see [`ArmValidators`]); every value, and every file's
/// existence, is still judged afresh on each call.
pub fn rewrite_eager_file_values(
    json_schema: &Value,
    instance: &Value,
    base_dir: &Path,
    fallback: Option<&Path>,
    composition_pending: &HashSet<String>,
    request_context: &biscuit_file::FileResolutionContext,
) -> NormalizationOutcome {
    let mut cache = super::document_validator_cache();
    if let Some(fallback) = fallback {
        cache = cache.with_file_ref_fallback_dir(fallback);
    }
    let mut arms = ArmValidators::new(&cache, None, Some(base_dir), request_context);
    rewrite_with(json_schema, instance, base_dir, composition_pending, request_context, &mut arms)
}

/// [`rewrite_eager_file_values`] for an effective schema: its root-union arms
/// are judged with the validators its own validation compiled (the same
/// wrapped arms, fallback, and caller origins), so they are cache hits. A
/// property-level union arm is judged from the origin of the top-level
/// property it sits under, so a caller-supplied value selects the arm its
/// validation accepted.
pub(super) fn rewrite_for_effective(
    effective: &super::EffectiveSchema,
    instance: &Value,
    base_dir: &Path,
    composition_pending: &HashSet<String>,
) -> NormalizationOutcome {
    let context = &effective.file_resolution_context;
    let changes = eager_leaf_changes(effective, instance, base_dir, composition_pending, &mut |_, value| {
        rewrite_file_value(value, base_dir, context)
    });
    apply_changes(instance, changes)
}

/// The text `leaf` gives each eager-`file` leaf of `instance` that `effective`
/// selects, keyed by the leaf's path from the instance root.
///
/// The walk is [`rewrite_eager_file_values`]'s: it chooses union arms and
/// follows references exactly as that rewrite does, judging every value in
/// place (never a rewritten copy), so a value a caller supplied is judged from
/// the origin its [`CallerOrigins::judging`] scope bound. `leaf` receives
/// each selected leaf's path and authored value, and returns its new value or
/// `None` to leave it. A root union whose accepting arms would give a leaf
/// different text changes nothing.
pub(crate) fn eager_leaf_changes(
    effective: &super::EffectiveSchema,
    instance: &Value,
    base_dir: &Path,
    composition_pending: &HashSet<String>,
    leaf: &mut dyn FnMut(&[ValuePathSegment], &Value) -> Option<Value>,
) -> LeafChanges {
    effective_leaf_changes(effective, instance, Some(base_dir), composition_pending, leaf)
}

/// A schema default's eager leaf written over with the entry it selects from
/// the declaring file ([`retain_selected_defaults`]).
pub(crate) struct SelectedDefault {
    /// The leaf's path from the instance root.
    pub(crate) path: Vec<ValuePathSegment>,
    /// The default's text the entry replaced.
    pub(crate) original: Value,
    /// The declaring file's context, which judges the entry's `match()`.
    pub(crate) context: biscuit_file::FileResolutionContext,
}

/// Keeps each of `selected` (already written into `instance`) that an eager
/// `file` alternative of `effective` selects, and gives every other leaf
/// its `original` text back.
///
/// A default leaf is chosen by path alone, through every union alternative,
/// so a string that only an unselected file alternative types an eager file
/// is written over too. The arm walk of [`eager_leaf_changes`] then judges
/// the written instance, each kept entry's `match()` from its declaring
/// file, and a leaf it reaches through no selected file alternative is an
/// ordinary string again. Restoring one leaf can change which arm another
/// leaf is judged under, so the walk repeats until it restores nothing.
pub(crate) fn retain_selected_defaults(
    effective: &super::EffectiveSchema,
    instance: &mut Value,
    base_dir: Option<&Path>,
    selected: &mut Vec<SelectedDefault>,
) {
    let pending = HashSet::new();
    while !selected.is_empty() {
        let occurrences = selected.iter().map(|leaf| (crate::markdown::compose::file_values::pointer_of(&leaf.path), leaf.context.clone()));
        let origins = CallerOrigins::default().with_supplied_occurrences(occurrences);
        let mut reached = HashSet::new();
        origins.judging(instance, || {
            effective_leaf_changes(effective, instance, base_dir, &pending, &mut |path, _| {
                reached.insert(path.to_vec());
                None
            })
        });
        let before = selected.len();
        selected.retain(|leaf| {
            if reached.contains(&leaf.path) {
                return true;
            }
            let pointer = crate::markdown::compose::file_values::pointer_of(&leaf.path);
            if let Some(slot) = instance.pointer_mut(&pointer) {
                *slot = leaf.original.clone();
            }
            false
        });
        if selected.len() == before {
            break;
        }
    }
}

/// [`eager_leaf_changes`], with arms judged without a document directory
/// when `base_dir` is `None`.
fn effective_leaf_changes(
    effective: &super::EffectiveSchema,
    instance: &Value,
    base_dir: Option<&Path>,
    composition_pending: &HashSet<String>,
    leaf: &mut dyn FnMut(&[ValuePathSegment], &Value) -> Option<Value>,
) -> LeafChanges {
    let mut cache = super::document_validator_cache().with_caller_origins(effective.caller_origins.clone());
    if let Some(fallback) = effective.file_ref_fallback_dir.as_deref() {
        cache = cache.with_file_ref_fallback_dir(fallback);
    }
    let context = &effective.file_resolution_context;
    let wrapped = super::wrapped_root_arms(&effective.json_schema);
    let mut arms = ArmValidators::new(&cache, wrapped, base_dir, context);
    // A value a caller supplied below a property selects its arm from its own
    // origin, as its validation judged it.
    effective.caller_origins.judging(instance, || {
        Walk::new(&mut arms, &effective.json_schema, leaf).instance(instance, composition_pending)
    })
}

/// Whether the eager `format: darkmatter-file` marker appears anywhere in
/// `schema`: without one, [`eager_leaf_changes`] can select no leaf.
pub(crate) fn selects_eager_files(schema: &Value) -> bool {
    contains_eager_file_fragment(schema, schema)
}

/// Whether `root` can type the value at `path` (from the instance root) an
/// eager `file`: some fragment a path alone reaches there, through
/// references and every union arm, carries the eager marker itself or
/// through its references and arms. Which arm applies is not judged, so a
/// file-or-literal union counts.
///
/// A default's leaf so typed is judged as the entry it selects from the
/// schema file that declared it, and keeps that entry only where a
/// selected eager `file` arm reaches it ([`retain_selected_defaults`]).
pub(crate) fn declares_eager_file_at(root: &Value, path: &[ValuePathSegment]) -> bool {
    let mut fragments = Vec::new();
    crate::markdown::compose::schema_validation::fragments_below(root, root, path, &[], &mut fragments);
    let scope = SchemaScope::new(root);
    fragments.into_iter().any(|fragment| names_eager_file(fragment, scope, &mut Vec::new()))
}

/// The string leaves at or below `at` in `instance` that `root` can type an
/// eager `file` ([`declares_eager_file_at`]), by path from the instance root.
pub(crate) fn eager_leaves_below(root: &Value, instance: &Value, at: &[ValuePathSegment]) -> Vec<Vec<ValuePathSegment>> {
    fn collect(root: &Value, value: &Value, path: &mut Vec<ValuePathSegment>, found: &mut Vec<Vec<ValuePathSegment>>) {
        match value {
            Value::String(_) if declares_eager_file_at(root, path) => found.push(path.clone()),
            Value::Array(items) => {
                for (index, item) in items.iter().enumerate() {
                    path.push(ValuePathSegment::Index(index));
                    collect(root, item, path, found);
                    path.pop();
                }
            }
            Value::Object(members) => {
                for (key, member) in members {
                    path.push(ValuePathSegment::Key(key.clone()));
                    collect(root, member, path, found);
                    path.pop();
                }
            }
            _ => {}
        }
    }
    let node = at.iter().try_fold(instance, |node, step| match step {
        ValuePathSegment::Key(key) => node.get(key),
        ValuePathSegment::Index(index) => node.get(index),
    });
    let mut found = Vec::new();
    if let Some(node) = node {
        collect(root, node, &mut at.to_vec(), &mut found);
    }
    found
}

/// Whether `schema`, its reference target, or one of its arms is an eager
/// `file` fragment; members and items are not entered. Each definition is
/// entered once.
fn names_eager_file<'a>(schema: &'a Value, scope: SchemaScope<'a>, entered: &mut Vec<*const Value>) -> bool {
    if is_eager_file_fragment(schema) {
        return true;
    }
    if let Ok(Some(target)) = scope.resolve(schema, "")
        && !entered.contains(&std::ptr::from_ref(target))
    {
        entered.push(std::ptr::from_ref(target));
        if names_eager_file(target, scope, entered) {
            return true;
        }
    }
    ["anyOf", "oneOf", "allOf"]
        .into_iter()
        .filter_map(|combinator| schema.get(combinator).and_then(Value::as_array))
        .flatten()
        .any(|arm| names_eager_file(arm, scope, entered))
}

/// Whether `schema` declares a `default` keyword anywhere, so a document
/// under it can have defaults to prepare. A property
/// named `default` also counts; that only costs a preparation that finds
/// nothing.
pub(crate) fn declares_defaults(schema: &Value) -> bool {
    match schema {
        Value::Object(map) => map.contains_key("default") || map.values().any(declares_defaults),
        Value::Array(items) => items.iter().any(declares_defaults),
        _ => false,
    }
}

/// New text for eager-`file` leaves, keyed by path from the instance root.
pub(crate) type LeafChanges = BTreeMap<Vec<ValuePathSegment>, Value>;

/// `instance` with `changes` written at their paths.
fn apply_changes(instance: &Value, changes: LeafChanges) -> NormalizationOutcome {
    let mut value = instance.clone();
    let mut changed = false;
    for (path, text) in changes {
        let slot = path.iter().try_fold(&mut value, |node, step| match step {
            ValuePathSegment::Key(key) => node.get_mut(key),
            ValuePathSegment::Index(index) => node.get_mut(index),
        });
        if let Some(slot) = slot
            && *slot != text
        {
            *slot = text;
            changed = true;
        }
    }
    NormalizationOutcome { value, changed }
}

fn rewrite_with(
    json_schema: &Value,
    instance: &Value,
    base_dir: &Path,
    composition_pending: &HashSet<String>,
    request_context: &biscuit_file::FileResolutionContext,
    arms: &mut ArmValidators<'_>,
) -> NormalizationOutcome {
    let changes = Walk::new(arms, json_schema, &mut |_, value| rewrite_file_value(value, base_dir, request_context))
        .instance(instance, composition_pending);
    apply_changes(instance, changes)
}

/// The union-arm validators of one rewrite invocation.
///
/// Each arm's validator is taken from the [`ValidatorCache`] at most once per
/// invocation and origin, and its handle retained, so a list of union items
/// costs one lookup per distinct arm and origin, not one per item. A
/// validator is compiled for a complete arm schema carrying the root `$defs`
/// it needs ([`super::scope::with_root_definitions`]), never for a fragment
/// with dangling references, so editing a definition only another arm's
/// pointers reach leaves its key alone; the cache keys
/// it by the document directory, fallback, request context, and caller
/// origins it judges with. Only compiled validators are shared: no verdict is
/// retained, so each value and each file's existence is judged on every call.
struct ArmValidators<'a> {
    /// Judges root-union arms, which see the whole instance, so each
    /// caller-supplied top-level property is judged from its own origin.
    root_cache: ValidatorCache,
    /// The origin of the top-level property being walked, as the origins of
    /// a validator whose whole instance is a value inside it (see
    /// [`Self::enter_property`]). A property-level arm compiles alone below
    /// that property, so its location no longer names it; the arm is judged
    /// from the property's origin instead, as the surrounding validation
    /// judged it.
    owner: CallerOrigins,
    /// The root arms as the effective schema's validators were compiled from
    /// (shared allocations whose digests the cache already holds), if known.
    wrapped_root_arms: Option<Arc<[Arc<Value>]>>,
    base_dir: Option<&'a Path>,
    context: &'a biscuit_file::FileResolutionContext,
    /// By arm address, then owning property's origin: the arm's validator,
    /// or `None` for an arm without the eager marker or one that does not
    /// compile. Every arm is borrowed from the invocation's schema, so an
    /// address names one arm for the whole invocation; the same arm reached
    /// under properties of different origins judges with different
    /// validators.
    property_arms: HashMap<*const Value, Vec<RetainedArm>>,
}

/// A property-level arm's validator for one owning-property origin.
type RetainedArm = (CallerOrigins, Option<Arc<Validator>>);

impl<'a> ArmValidators<'a> {
    fn new(
        cache: &ValidatorCache,
        wrapped_root_arms: Option<Arc<[Arc<Value>]>>,
        base_dir: Option<&'a Path>,
        context: &'a biscuit_file::FileResolutionContext,
    ) -> Self {
        Self {
            root_cache: cache.clone(),
            owner: CallerOrigins::default(),
            wrapped_root_arms,
            base_dir,
            context,
            property_arms: HashMap::new(),
        }
    }

    /// The validator for root-union arm `index`, or `None` when it does not
    /// compile (the surrounding validation reports that).
    fn root_arm(&self, index: usize, arm: &Value, root: &Value) -> Option<Arc<Validator>> {
        let wrapped = self.wrapped_root_arms.as_deref().and_then(|wrapped| wrapped.get(index));
        let looked_up = match wrapped {
            Some(wrapped) => self
                .root_cache
                .validator_for_reporting_compile(wrapped, self.base_dir, self.context),
            None => self.root_cache.validator_for_reporting_compile(
                &validate::wrap_arm_as_root_schema(arm, root),
                self.base_dir,
                self.context,
            ),
        };
        Self::note(looked_up)
    }

    /// Judges the property-level arms met from here on from the origin of
    /// top-level property `name`.
    fn enter_property(&mut self, name: &str) {
        self.owner = self.root_cache.caller_origins().scoped_to(name);
    }

    /// The validator for an eligible property-level arm, judged from the
    /// current property's origin, or `None` for an ineligible arm or one that
    /// does not compile.
    fn property_arm(&mut self, arm: &Value, root: &Value) -> Option<Arc<Validator>> {
        let retained = self.property_arms.entry(std::ptr::from_ref(arm)).or_default();
        if let Some((_, validator)) = retained.iter().find(|(origin, _)| *origin == self.owner) {
            return validator.clone();
        }
        let validator = contains_eager_file_fragment(arm, root)
            .then(|| {
                let cache = self.root_cache.clone().with_caller_origins(self.owner.clone());
                Self::note(cache.validator_for_reporting_compile(
                    &super::scope::with_root_definitions(arm, root),
                    self.base_dir,
                    self.context,
                ))
            })
            .flatten();
        retained.push((self.owner.clone(), validator.clone()));
        validator
    }

    fn note(looked_up: Result<(Arc<Validator>, bool), simplified_schema::errors::SchemaError>) -> Option<Arc<Validator>> {
        let (validator, compiled) = looked_up.ok()?;
        if compiled {
            crate::note_work!(RewriteArmCompile);
        }
        Some(validator)
    }
}

/// The `(definition, value)` pairs a walk is currently inside: the schema
/// a reference was followed to and the address of the value it was applied
/// to. Both are borrowed for as long as an entry is on the stack, so their
/// addresses identify a location.
type ActiveReferences = Vec<(*const Value, *const Value)>;

/// One walk of an instance against a compiled schema, collecting the text
/// `leaf` gives each eager-`file` leaf it selects.
///
/// Every judgment reads the instance's own nodes: a value is never replaced
/// by a rewritten copy before a later union or reference step judges it, so
/// an occurrence a [`CallerOrigins::judging`] scope bound keeps its origin
/// however deep the walk reaches it.
struct Walk<'s, 'a, 'l> {
    arms: &'l mut ArmValidators<'a>,
    root: &'s Value,
    leaf: &'l mut dyn FnMut(&[ValuePathSegment], &Value) -> Option<Value>,
    path: Vec<ValuePathSegment>,
    active: ActiveReferences,
}

impl<'s, 'a, 'l> Walk<'s, 'a, 'l> {
    fn new(
        arms: &'l mut ArmValidators<'a>,
        root: &'s Value,
        leaf: &'l mut dyn FnMut(&[ValuePathSegment], &Value) -> Option<Value>,
    ) -> Self {
        Self { arms, root, leaf, path: Vec::new(), active: Vec::new() }
    }

    /// The changes for a whole frontmatter `instance`.
    fn instance(mut self, instance: &Value, composition_pending: &HashSet<String>) -> LeafChanges {
        let root = self.root;
        if let Some(root_arms) = root.get("anyOf").and_then(Value::as_array) {
            return self.root_union(root_arms, instance, composition_pending);
        }
        let mut changes = LeafChanges::new();
        self.object(root, instance, composition_pending, &mut changes);
        changes
    }

    /// Root-union pass: walk each arm that accepts the (already-converted)
    /// instance, and commit only when every accepting arm gives the same
    /// changes. Arms that disagree change nothing (Decision #9: "no
    /// guessing"), whatever order they are written in.
    ///
    /// Rewriting against an arm the validator never accepted would normalize a
    /// value under the wrong declaration, so only accepting arms take part.
    ///
    /// A raw schema's root may declare `properties` beside its `anyOf`; those
    /// apply whichever arm accepts, so they are walked first and each
    /// accepting arm's changes are laid over them. A generated SimplifiedSchema
    /// union declares no root `properties`, so that first pass changes nothing.
    fn root_union(&mut self, root_arms: &'s [Value], instance: &Value, composition_pending: &HashSet<String>) -> LeafChanges {
        let root = self.root;
        let mut agreed: Option<LeafChanges> = None;
        let mut beside_arms: Option<LeafChanges> = None;
        for (index, arm) in root_arms.iter().enumerate() {
            // A schema that fails to build cannot be a valid arm; skip it. The
            // surrounding validator already surfaces build failures elsewhere.
            let Some(validator) = self.arms.root_arm(index, arm, root) else {
                continue;
            };
            if !arm_accepts(&validator, instance, composition_pending) {
                continue;
            }
            let mut changes = match &beside_arms {
                Some(beside) => beside.clone(),
                None => {
                    let mut beside = LeafChanges::new();
                    self.object(root, instance, composition_pending, &mut beside);
                    beside_arms = Some(beside.clone());
                    beside
                }
            };
            self.object(arm, instance, composition_pending, &mut changes);
            match &agreed {
                None => agreed = Some(changes),
                Some(previous) if *previous == changes => {}
                Some(_) => return LeafChanges::new(),
            }
        }
        agreed.unwrap_or_default()
    }

    /// Non-union object pass: walk each declared property and change any
    /// present eager-file value under it. Properties absent from the schema or
    /// the instance are untouched.
    fn object(&mut self, schema: &'s Value, instance: &Value, composition_pending: &HashSet<String>, changes: &mut LeafChanges) {
        let Some(obj) = instance.as_object() else {
            return;
        };
        for (name, value) in obj {
            // Skip top-level keys still holding a `$(...)` shell expression —
            // the post-shell re-validation will rewrite them once they expand
            // (Decision #4).
            if composition_pending.contains(name) {
                continue;
            }
            // A root pattern key or catch-all gives its value a schema too.
            let member_schemas = member_schemas(schema, name);
            if member_schemas.is_empty() {
                continue;
            }
            self.arms.enter_property(name);
            self.path.push(ValuePathSegment::Key(name.clone()));
            for prop_schema in member_schemas {
                self.property(prop_schema, value, changes);
            }
            self.path.pop();
        }
    }

    /// Walks a single property's value (or array item), descending through
    /// nullable wrappers, references, unions, objects, and arrays to reach
    /// any eager-file markers. Absent / null / non-string scalars never match
    /// the eager-file marker (Decision #7).
    ///
    /// A local `$ref` applies its sibling keywords, then its target. A chain
    /// that cannot be resolved (missing target, reference-only loop) changes
    /// nothing: the validator reports it, and an unresolvable schema is never
    /// read as permission to rewrite. Re-entering a definition already active
    /// for the same value descends nowhere, so it changes nothing.
    fn property(&mut self, prop_schema: &'s Value, value: &Value, changes: &mut LeafChanges) {
        if value.is_null() {
            return;
        }
        // Look through the nullable `anyOf` wrapper so a `file(eager) | null`
        // property still triggers on its present, non-null arm.
        let effective = unwrap_nullable_arm(prop_schema).unwrap_or(prop_schema);
        let Ok(hops) = SchemaScope::new(self.root).chain(effective, "") else {
            return;
        };
        let [through @ .., target] = hops.as_slice() else {
            return;
        };
        if through.is_empty() {
            self.shape(effective, value, changes);
            return;
        }
        let location = (std::ptr::from_ref::<Value>(target), std::ptr::from_ref(value));
        if self.active.contains(&location) {
            return;
        }
        self.active.push(location);
        for hop in through {
            self.shape(hop, value, changes);
        }
        self.property(target, value, changes);
        self.active.pop();
    }

    /// Walks `value` through the keywords of `effective` alone, ignoring any
    /// `$ref` on it ([`Self::property`] follows references).
    fn shape(&mut self, effective: &'s Value, value: &Value, changes: &mut LeafChanges) {
        // Union (property-level, item-level, or an arm's own sentinel wrapper).
        // Walk only the one validating arm that carries the eager-file marker
        // (Decision #9: "no guessing").
        if let Some(union_arms) = effective.get("anyOf").and_then(Value::as_array) {
            self.property_union(union_arms, value, changes);
            return;
        }
        if is_eager_file_fragment(effective) {
            if let Some(text) = (self.leaf)(&self.path, value) {
                changes.insert(self.path.clone(), text);
            }
            return;
        }
        if effective.get("type").and_then(Value::as_str) == Some("array")
            && let Value::Array(items) = value
        {
            // A tuple position has its own schema; `items` types the rest.
            let positions = effective.get("prefixItems").and_then(Value::as_array);
            let rest = effective.get("items");
            for (index, item) in items.iter().enumerate() {
                let Some(item_schema) = positions.and_then(|positions| positions.get(index)).or(rest) else {
                    continue;
                };
                self.path.push(ValuePathSegment::Index(index));
                self.property(item_schema, item, changes);
                self.path.pop();
            }
            return;
        }
        if let Value::Object(members) = value
            && effective.get("type").and_then(Value::as_str).is_none_or(|kind| kind == "object")
        {
            for (name, member) in members {
                for sub_schema in member_schemas(effective, name) {
                    self.path.push(ValuePathSegment::Key(name.clone()));
                    self.property(sub_schema, member, changes);
                    self.path.pop();
                }
            }
        }
    }

    /// Union pass, shared by property unions and union items (`items.anyOf`):
    /// walk only the one validating arm that contains an eager-file marker.
    /// Zero or multiple such arms change nothing (Decision #9: "no
    /// guessing"); an arm that merely scores closest gains no file effects.
    ///
    /// An arm is eligible when its compiled fragment contains
    /// `format: darkmatter-file` anywhere, including through the definitions it
    /// references: a scalar `file(eager)` arm, the optional
    /// `[{const: ""}, file(eager)]` sentinel wrapper, or an object arm (inline or
    /// a recursive type) with a nested eager field. Arms without the marker are never counted, even
    /// if they validate, because they do not identify the value as
    /// eager-file-typed. The eligible arm is then walked by [`Self::property`],
    /// so object arms change only their own eager fields.
    fn property_union(&mut self, union_arms: &'s [Value], value: &Value, changes: &mut LeafChanges) {
        let root = self.root;
        let mut selected: Option<&'s Value> = None;
        for arm in union_arms {
            let Some(validator) = self.arms.property_arm(arm, root) else {
                continue;
            };
            if validator.is_valid(value) {
                if selected.is_some() {
                    // Ambiguous: more than one validating eager-file arm.
                    return;
                }
                selected = Some(arm);
            }
        }
        if let Some(arm) = selected {
            self.property(arm, value, changes);
        }
    }
}

/// The schemas an object `schema` gives member `name`: its declared property,
/// else each `patternProperties` entry whose pattern matches, else an object
/// `additionalProperties` (a dictionary's value type).
fn member_schemas<'s>(schema: &'s Value, name: &str) -> Vec<&'s Value> {
    if let Some(declared) = schema.get("properties").and_then(|properties| properties.get(name)) {
        return vec![declared];
    }
    let patterned: Vec<&Value> = schema
        .get("patternProperties")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(pattern, _)| fancy_regex::Regex::new(pattern).is_ok_and(|regex| regex.is_match(name).unwrap_or(false)))
        .map(|(_, fragment)| fragment)
        .collect();
    if !patterned.is_empty() {
        return patterned;
    }
    schema.get("additionalProperties").filter(|fragment| fragment.is_object()).into_iter().collect()
}

/// Whether a root-union arm accepts the (already-converted) instance.
///
/// A fully valid candidate is always accepted; otherwise — only when
/// `composition_pending` is non-empty — the arm is still accepted if every
/// residual validation problem points at a pending `$(...)` top-level key.
/// Those keys are re-validated and converted after shell expansion, so
/// deferring them here is sound; a problem on any non-pending key rejects the
/// arm. The same allowance [`simplified_schema::coerce::coerce_frontmatter_with_pending`]
/// applies.
fn arm_accepts(
    validator: &Validator,
    candidate: &Value,
    composition_pending: &HashSet<String>,
) -> bool {
    if validator.is_valid(candidate) {
        return true;
    }
    if composition_pending.is_empty() {
        return false;
    }
    let mut saw_problem = false;
    for err in validator.iter_errors(candidate) {
        saw_problem = true;
        match error_top_level_key(&err) {
            Some(key) if composition_pending.contains(&key) => {}
            _ => return false,
        }
    }
    saw_problem
}

/// If `schema` is one of Darkmatter's optional-property wrappers, the typed
/// inner arm: `{"anyOf":[{"type":"null"}, <typed>]}`, or the optional `file`
/// form `{"anyOf":[{"type":"null"}, {"const":""}, <file-typed>]}`. Any other
/// schema is `None`.
fn unwrap_nullable_arm(schema: &Value) -> Option<&Value> {
    let arms = schema.as_object()?.get("anyOf").and_then(Value::as_array)?;
    let null_first = arms.first().and_then(|arm| arm.get("type")).and_then(Value::as_str) == Some("null");
    match arms.as_slice() {
        [_, typed] if null_first => Some(typed),
        [_, empty, file] if null_first && empty.get("const").and_then(Value::as_str) == Some("") => Some(file),
        _ => None,
    }
}

/// Rewrites a single present eager-file value to its document-relative resolved
/// path. Returns `Some(new_value)` when the value was rewritten, `None` to
/// leave it untouched.
///
/// Leaves the value verbatim when:
/// - the value is not a string (Decision #7),
/// - the value is a remote URL ([`is_remote_url`], Decision #7),
/// - the resolved path is `None` (a non-local reference validation accepted,
///   Decision #7),
/// - rewriting produces a byte-identical string (idempotence fast path,
///   Decision #6).
fn rewrite_file_value(
    value: &Value,
    base_dir: &Path,
    request_context: &biscuit_file::FileResolutionContext,
) -> Option<Value> {
    let Value::String(raw) = value else {
        return None;
    };
    // Remote URLs are left verbatim — there is no local path to project
    // (Decision #7).
    if is_remote_url(raw) {
        return None;
    }
    // Resolve through the shared document-backed context — the same resolver
    // the eager-file format validator used to accept this value: implicit paths
    // document-first then repository, no launch-area fallback (D2). The rewrite
    // must consume the same resolver so the stored value resolves identically at
    // every later read (Decision #5).
    let normalized = normalize_path_arg(raw);
    let file_ref = match FileReference::new(&normalized) {
        Ok(r) => r,
        // Invalid syntax shouldn't surface here (validation already accepted
        // the value), but degrade gracefully rather than panic.
        Err(_) => return None,
    };
    let resolved = match resolve_document_file_ref(&file_ref, base_dir, request_context) {
        Ok(Some(abs)) => abs,
        // `None`: the reference is well-formed but resolves to nothing local
        // (e.g. a remote-resolving value validation accepted). Leave verbatim
        // (Decision #7).
        Ok(None) => return None,
        // Resolution error: the value shouldn't have passed validation, but
        // degrade gracefully.
        Err(_) => return None,
    };
    let portable = make_portable_relative_in_context(&resolved, base_dir, request_context);
    // Idempotence fast path: if the rewritten value equals the input, no
    // mutation is needed (Decision #6).
    if &portable == raw {
        return None;
    }
    Some(Value::String(portable))
}

/// Whether a compiled schema fragment carries the eager
/// `format: darkmatter-file` marker — the sole rewrite trigger (Decision
/// #1). The lazy `darkmatter-file-reference` marker returns `false`.
fn is_eager_file_fragment(schema: &Value) -> bool {
    schema.get("format").and_then(Value::as_str) == Some(DARKMATTER_FILE_FORMAT)
}

/// Whether the eager marker appears anywhere inside a compiled fragment or
/// the definitions it references in `root`. Each definition is searched once,
/// and a reference that names nothing contributes no marker.
fn contains_eager_file_fragment(schema: &Value, root: &Value) -> bool {
    contains_eager_marker(schema, SchemaScope::new(root), &mut Vec::new())
}

fn contains_eager_marker<'a>(
    schema: &'a Value,
    scope: SchemaScope<'a>,
    searched: &mut Vec<*const Value>,
) -> bool {
    let found = match schema {
        Value::Object(map) => {
            is_eager_file_fragment(schema)
                || map.values().any(|child| contains_eager_marker(child, scope, searched))
        }
        Value::Array(values) => values.iter().any(|child| contains_eager_marker(child, scope, searched)),
        _ => return false,
    };
    if found {
        return true;
    }
    match scope.resolve(schema, "") {
        Ok(Some(target)) if !searched.contains(&std::ptr::from_ref(target)) => {
            searched.push(std::ptr::from_ref(target));
            contains_eager_marker(target, scope, searched)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::expression::functions::call_function;
    use crate::markdown::compose::expression::resolve_ctx::ResolutionContext;
    use serde_json::json;
    use tempfile::TempDir;

    /// `@spec.md` from an external document resolves through the unchanged
    /// launch `@` scope to the request repository, never to the child
    /// repository's decoy. The external document has no repository of its own,
    /// so the rewritten value is not repository-relative.
    #[test]
    fn any_default_keyword_needs_preparing() {
        let nested = json!({ "properties": { "paths": { "items": {
            "properties": { "label": { "type": "string" } },
            "default": { "label": "x" },
        } } } });
        let in_defs = json!({ "$defs": { "Label": { "type": "string", "default": "x" } } });
        let none = json!({ "properties": { "label": { "type": "string" } } });

        assert!(declares_defaults(&nested));
        assert!(declares_defaults(&in_defs));
        assert!(!declares_defaults(&none));
    }

    #[test]
    fn eager_rewrite_uses_the_launch_scope_instead_of_rediscovering_from_child() {
        let request_repo = TempDir::new().unwrap();
        let child_repo = TempDir::new().unwrap();
        std::fs::create_dir_all(request_repo.path().join(".git")).unwrap();
        std::fs::create_dir_all(child_repo.path().join(".git")).unwrap();
        let child_base = child_repo.path().join("docs");
        std::fs::create_dir_all(&child_base).unwrap();
        let request_target = request_repo.path().join("spec.md");
        std::fs::write(&request_target, "request").unwrap();
        std::fs::write(child_repo.path().join("spec.md"), "child decoy").unwrap();
        // No home: on Windows the temp directory is under it, which would
        // render the value as `~/…` instead of the path asserted below.
        let context = biscuit_file::FileResolutionContext::new(request_repo.path())
            .with_repository_root(request_repo.path())
            .without_home_dir()
            .for_trusted_external_cwd(&child_base);
        let schema = json!({
            "type": "object",
            "properties": {
                "spec": {"type": "string", "format": DARKMATTER_FILE_FORMAT}
            }
        });
        let input = json!({"spec": "@spec.md"});

        let outcome = rewrite_eager_file_values(
            &schema,
            &input,
            &child_base,
            None,
            &HashSet::new(),
            &context,
        );

        assert_eq!(context.repository_root(), None);
        assert!(outcome.changed);
        assert_eq!(
            outcome.value["spec"],
            json!(biscuit_file::to_forward_slash_string(&request_target))
        );
    }

    /// Creates a temp directory that looks like a git repository root, with
    /// an optional subdirectory the "document" lives in.
    ///
    /// The request context treats this temp directory as its repository root.
    fn repo_fixture() -> TempDir {
        let dir = TempDir::new().unwrap();
        std::fs::create_dir_all(dir.path().join(".git")).unwrap();
        dir
    }

    /// Schema fragment for a required `file(eager)` property named `spec`.
    fn eager_file_schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "spec": { "type": "string", "format": "darkmatter-file" }
            }
        })
    }

    /// Schema fragment for a required bare (lazy) `file` property named `spec`.
    fn lazy_file_schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "spec": { "type": "string", "format": "darkmatter-file-reference" }
            }
        })
    }

    /// Optional `file(eager)` property: nullable wrapper around the eager
    /// fragment. Mirrors `convert::atom_to_schema`'s optional-`file` shape.
    fn optional_eager_file_schema() -> Value {
        json!({
            "type": "object",
            "properties": {
                "spec": { "anyOf": [
                    { "type": "null" },
                    { "const": "" },
                    { "type": "string", "format": "darkmatter-file" }
                ] }
            }
        })
    }

    // ── Decision #1: only the eager marker triggers ───────────────────────

    #[test]
    fn eager_file_property_is_rewritten_to_document_relative() {
        let repo = repo_fixture();
        std::fs::create_dir_all(repo.path().join("area/sub")).unwrap();
        std::fs::write(repo.path().join("area/sub/spec.md"), "# Spec\n").unwrap();
        // base_dir is the document directory — a subdirectory of the repo.
        let base_dir = repo.path().join("area/sub");

        let schema = eager_file_schema();
        let instance = json!({ "spec": "./spec.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            &base_dir,
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(&base_dir),
        );
        assert!(outcome.changed);
        assert_eq!(outcome.value["spec"], json!("spec.md"));
    }

    #[test]
    fn rewritten_value_equals_relative_fn_output() {
        // Consistency with the existing projection (Decision #2): the
        // rewritten value must be byte-identical to what `relative(value)`
        // produces for the same input.
        let repo = repo_fixture();
        std::fs::create_dir_all(repo.path().join("docs")).unwrap();
        let abs = repo.path().join("docs/guide.md");
        std::fs::write(&abs, "# Guide\n").unwrap();
        let base_dir = repo.path().join("docs");

        // Projection via the shared helper the expression path uses.
        let ctx = ResolutionContext::at(base_dir.clone());
        let relative = call_function("relative", &[json!("./guide.md")], Some(&ctx))
            .expect("relative is registered")
            .expect("relative resolves");
        assert_eq!(relative, json!("guide.md"));

        // Projection via the rewrite pass.
        let schema = eager_file_schema();
        let instance = json!({ "spec": "./guide.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            &base_dir,
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(&base_dir),
        );
        assert!(outcome.changed);
        assert_eq!(outcome.value["spec"], relative);
    }

    #[test]
    fn string_property_holding_path_shaped_value_is_not_rewritten() {
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "spec": { "type": "string" }
            }
        });
        let instance = json!({ "spec": "./spec.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed);
        assert_eq!(outcome.value, instance);
    }

    #[test]
    fn raw_json_schema_with_eager_format_is_rewritten() {
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "doc": { "type": "string", "format": "darkmatter-file" }
            }
        });
        let instance = json!({ "doc": "./spec.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(outcome.changed);
        assert_eq!(outcome.value["doc"], json!("spec.md"));
    }

    #[test]
    fn raw_json_schema_with_other_format_is_not_rewritten() {
        let repo = repo_fixture();
        let schema = json!({
            "type": "object",
            "properties": {
                "email": { "type": "string", "format": "email" }
            }
        });
        let instance = json!({ "email": "user@example.com" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed);
        assert_eq!(outcome.value, instance);
    }

    #[test]
    fn lazy_file_reference_is_not_rewritten_even_when_file_exists() {
        // Decision #1: bare (lazy) `file` lowers to
        // `format: darkmatter-file-reference`, which is syntax-only and is
        // never a trigger.
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = lazy_file_schema();
        let instance = json!({ "spec": "./spec.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed);
        assert_eq!(outcome.value["spec"], json!("./spec.md"));
    }

    // ── Decision #6: idempotence ──────────────────────────────────────────

    #[test]
    fn rewrite_is_idempotent() {
        let repo = repo_fixture();
        std::fs::create_dir_all(repo.path().join("area")).unwrap();
        std::fs::write(repo.path().join("area/spec.md"), "# Spec\n").unwrap();
        let base_dir = repo.path();

        let schema = eager_file_schema();
        // First rewrite: `./area/spec.md` → repo-relative `area/spec.md`.
        let raw = json!({ "spec": "./area/spec.md" });
        let pending = HashSet::new();
        let first = rewrite_eager_file_values(
            &schema,
            &raw,
            base_dir,
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(base_dir),
        );
        assert!(first.changed);
        assert_eq!(first.value["spec"], json!("area/spec.md"));

        // Second rewrite: already-canonical value is a fixpoint.
        let second = rewrite_eager_file_values(
            &schema,
            &first.value,
            base_dir,
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(base_dir),
        );
        assert!(!second.changed, "second rewrite must be a no-op");
        assert_eq!(first.value, second.value);
    }

    // ── Decision #4: unresolvable values are never rewritten ──────────────

    #[test]
    fn unresolvable_eager_value_is_not_rewritten() {
        // A `file(eager)` value that does not resolve to an existing file
        // would have failed validation; the rewrite pass must not be invoked
        // on a failed-validation instance. This test double-belts the
        // contract: even if it were invoked, the missing file produces no
        // rewrite (the resolver returns `None`/`Err`).
        let repo = repo_fixture();
        let schema = eager_file_schema();
        let instance = json!({ "spec": "./does-not-exist.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed);
        assert_eq!(outcome.value["spec"], json!("./does-not-exist.md"));
    }

    // ── Decision #7: non-local and absent values pass through unchanged ───

    #[test]
    fn remote_url_eager_value_is_left_verbatim() {
        let repo = repo_fixture();
        let schema = eager_file_schema();
        let instance = json!({ "spec": "https://example.com/spec.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed);
        assert_eq!(outcome.value["spec"], json!("https://example.com/spec.md"));
    }

    #[test]
    fn absent_eager_file_property_is_unchanged() {
        let repo = repo_fixture();
        let schema = optional_eager_file_schema();
        let instance = json!({});
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed);
        assert_eq!(outcome.value, instance);
    }

    #[test]
    fn null_optional_eager_file_property_is_unchanged() {
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = optional_eager_file_schema();
        let instance = json!({ "spec": null });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed);
        assert_eq!(outcome.value["spec"], json!(null));
    }

    #[test]
    fn optional_eager_file_with_present_value_is_rewritten() {
        // The nullable wrapper's `unwrap_nullable_arm` reaches the eager arm
        // so a present, non-null value still triggers the rewrite.
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = optional_eager_file_schema();
        let instance = json!({ "spec": "./spec.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(outcome.changed);
        assert_eq!(outcome.value["spec"], json!("spec.md"));
    }

    // ── Decision #8: nested eager-file properties participate ─────────────

    #[test]
    fn inline_object_sub_property_eager_file_is_rewritten() {
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "config": {
                    "type": "object",
                    "additionalProperties": false,
                    "properties": {
                        "path": { "type": "string", "format": "darkmatter-file" },
                        "label": { "type": "string" }
                    }
                }
            }
        });
        let instance = json!({
            "config": { "path": "./spec.md", "label": "untouched" }
        });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(outcome.changed);
        assert_eq!(outcome.value["config"]["path"], json!("spec.md"));
        assert_eq!(outcome.value["config"]["label"], json!("untouched"));
    }

    #[test]
    fn array_of_eager_file_elements_are_rewritten() {
        let repo = repo_fixture();
        std::fs::write(repo.path().join("a.md"), "# A\n").unwrap();
        std::fs::write(repo.path().join("b.md"), "# B\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "refs": {
                    "type": "array",
                    "items": { "type": "string", "format": "darkmatter-file" }
                }
            }
        });
        let instance = json!({ "refs": ["./a.md", "./b.md"] });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(outcome.changed);
        assert_eq!(outcome.value["refs"], json!(["a.md", "b.md"]));
    }

    #[test]
    fn root_union_rewrites_committed_arm_eager_file() {
        // Two arms: the first carries an eager-file property plus a required
        // discriminator; the second is an unrelated object. The instance
        // satisfies arm 0 (carries `kind: "feature"`), so only arm 0's
        // `spec` is rewritten.
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = json!({
            "anyOf": [
                {
                    "type": "object",
                    "additionalProperties": true,
                    "properties": {
                        "kind": { "type": "string" },
                        "spec": { "type": "string", "format": "darkmatter-file" }
                    },
                    "required": ["kind"]
                },
                {
                    "type": "object",
                    "additionalProperties": true,
                    "properties": { "other": { "type": "string" } },
                    "required": ["other"]
                }
            ]
        });
        let instance = json!({ "kind": "feature", "spec": "./spec.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(outcome.changed);
        assert_eq!(outcome.value["spec"], json!("spec.md"));
        assert_eq!(outcome.value["kind"], json!("feature"));
    }

    /// An arm gated through an anchor, a resource ID, or a pointer whose
    /// definition names the anchor is compiled with the whole root table,
    /// at the root and inside a property union alike, so it rewrites like
    /// the direct-pointer control.
    #[test]
    fn a_union_arm_gated_by_an_anchor_or_resource_rewrites_its_eager_file() {
        let repo = repo_fixture();
        std::fs::write(repo.path().join("a.md"), "# A\n").unwrap();
        let defs = json!({
            "tagged": {"$anchor": "tag", "const": "feature"},
            "identified": {"$id": "urn:example:tag", "const": "feature"},
            "via-anchor": {"$ref": "#tag"},
        });
        for reference in ["#/$defs/tagged", "#tag", "urn:example:tag", "#/$defs/via-anchor"] {
            let arms = json!([
                {
                    "type": "object",
                    "properties": {
                        "kind": {"$ref": reference},
                        "spec": {"type": "string", "format": DARKMATTER_FILE_FORMAT}
                    },
                    "required": ["kind"]
                },
                {"type": "object", "properties": {"other": {"type": "string"}}, "required": ["other"]}
            ]);
            let root_level = json!({"anyOf": arms, "$defs": defs});
            let property_level = json!({"type": "object", "properties": {"item": {"anyOf": arms}}, "$defs": defs});
            for (schema, instance, pointer) in [
                (root_level, json!({"kind": "feature", "spec": "./a.md"}), "/spec"),
                (property_level, json!({"item": {"kind": "feature", "spec": "./a.md"}}), "/item/spec"),
            ] {
                let outcome = rewrite_eager_file_values(
                    &schema,
                    &instance,
                    repo.path(),
                    None,
                    &HashSet::new(),
                    &biscuit_file::FileResolutionContext::new(repo.path()),
                );
                assert_eq!(outcome.value.pointer(pointer), Some(&json!("a.md")), "{reference} at {pointer}");
            }
        }
    }

    #[test]
    fn root_union_without_matching_arm_leaves_instance_unchanged() {
        // No arm validates (missing every required discriminator). The
        // rewrite is a no-op — validation would have reported the problem.
        let repo = repo_fixture();
        let schema = json!({
            "anyOf": [
                {
                    "type": "object",
                    "properties": { "kind": { "type": "string" } },
                    "required": ["kind"]
                }
            ]
        });
        let instance = json!({ "spec": "spec.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed);
        assert_eq!(outcome.value, instance);
    }

    #[test]
    fn property_union_rewrites_when_exactly_one_eager_arm_validates() {
        // A property-level union `[file(eager), string]`. The value resolves
        // as a file so only the eager arm validates → rewrite is committed.
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "spec": { "anyOf": [
                    { "type": "string", "format": "darkmatter-file" },
                    { "type": "number" }
                ] }
            }
        });
        let instance = json!({ "spec": "./spec.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(outcome.changed);
        assert_eq!(outcome.value["spec"], json!("spec.md"));
    }

    // ── Decision #9: ambiguous property unions do not guess ───────────────

    #[test]
    fn ambiguous_property_union_is_not_rewritten() {
        // Two arms both carry the eager-file marker and both validate the
        // same string value. With two matching eager arms the rewrite cannot
        // pick one without guessing, so the value is left verbatim.
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "spec": { "anyOf": [
                    { "type": "string", "format": "darkmatter-file" },
                    { "type": "string", "format": "darkmatter-file" }
                ] }
            }
        });
        let instance = json!({ "spec": "./spec.md" });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed, "ambiguous union must not be rewritten");
        assert_eq!(outcome.value["spec"], json!("./spec.md"));
    }

    // ── Decision #4: composition-pending values are skipped ───────────────

    #[test]
    fn pending_eager_file_value_is_skipped_while_sibling_is_rewritten() {
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        std::fs::write(repo.path().join("design.md"), "# Design\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "spec": { "type": "string", "format": "darkmatter-file" },
                "design": { "type": "string", "format": "darkmatter-file" }
            }
        });
        // `spec` is pending (holds a `$(...)` shell expression); `design` is
        // concrete. The rewrite must skip `spec` and still rewrite `design`.
        let instance = json!({
            "spec": "$(echo spec.md)",
            "design": "./design.md"
        });
        let pending: HashSet<String> = ["spec".to_string()].into_iter().collect();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(outcome.changed);
        assert_eq!(
            outcome.value["spec"],
            json!("$(echo spec.md)"),
            "pending value must be left verbatim"
        );
        assert_eq!(outcome.value["design"], json!("design.md"));
    }

    /// A pending value reachable through a non-pending parent key is also
    /// skipped: `rewrite_file_value` checks for `$(`/`{{` markers in the raw
    /// string as a defensive backstop (Decision #4: "for nested shapes,
    /// skips a pending scalar in place").
    #[test]
    fn pending_marker_inside_nested_value_is_skipped() {
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "config": {
                    "type": "object",
                    "additionalProperties": false,
                    "properties": {
                        "path": { "type": "string", "format": "darkmatter-file" }
                    }
                }
            }
        });
        let instance = json!({
            "config": { "path": "$(echo spec.md)" }
        });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed, "pending nested scalar must be skipped");
        assert_eq!(outcome.value["config"]["path"], json!("$(echo spec.md)"));
    }

    // ── Non-string values under an eager-file marker are untouched ────────

    #[test]
    fn non_string_value_under_eager_file_marker_is_untouched() {
        // A non-string slipped under an eager-file marker (shouldn't happen
        // post-validation, but the rewrite degrades gracefully).
        let repo = repo_fixture();
        let schema = eager_file_schema();
        let instance = json!({ "spec": 42 });
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed);
        assert_eq!(outcome.value["spec"], json!(42));
    }

    /// A definition that reaches itself without descending into the value
    /// (here through its own optional wrapper) is entered once per value, so
    /// the walk ends and rewrites nothing, while a sibling eager field still
    /// rewrites.
    #[test]
    fn a_definition_reentered_for_the_same_value_rewrites_nothing() {
        let repo = repo_fixture();
        std::fs::write(repo.path().join("spec.md"), "# Spec\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "looped": {"$ref": "#/$defs/looped"},
                "spec": {"$ref": "#/$defs/file"}
            },
            "$defs": {
                "looped": {"anyOf": [{"type": "null"}, {"$ref": "#/$defs/looped"}]},
                "file": {"type": "string", "format": DARKMATTER_FILE_FORMAT}
            }
        });
        let instance = json!({"looped": "./spec.md", "spec": "./spec.md"});

        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &HashSet::new(),
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );

        assert_eq!(outcome.value["looped"], json!("./spec.md"));
        assert_eq!(outcome.value["spec"], json!("spec.md"));
    }

    /// R1-F2.11: one union arm, reached under a document-authored property
    /// and a caller-supplied one, is judged from each property's own origin.
    /// `other` is walked first; a validator retained by arm address alone
    /// would judge `spec` from the document's folder too, where `./*.md`
    /// does not admit `launch/a.md`.
    #[test]
    fn a_shared_arm_is_judged_from_each_owning_property_origin() {
        let repo = repo_fixture();
        let root = biscuit_file::canonicalize_simplified(repo.path()).unwrap();
        let launch = root.join("launch");
        std::fs::create_dir_all(&launch).unwrap();
        std::fs::write(root.join("a.md"), "# A\n").unwrap();
        std::fs::write(launch.join("a.md"), "# launch A\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "other": {"$ref": "#/$defs/pick"},
                "spec": {"$ref": "#/$defs/pick"}
            },
            "$defs": {
                "pick": {"anyOf": [
                    {
                        "type": "string",
                        "format": DARKMATTER_FILE_FORMAT,
                        "x-darkmatter-match": ["./*.md"]
                    },
                    {"type": "number"}
                ]}
            }
        });
        let launch_file = biscuit_file::to_forward_slash_string(&launch.join("a.md"));
        let instance = json!({"other": "./a.md", "spec": launch_file});
        let context = biscuit_file::FileResolutionContext::new(&root);
        let cache = ValidatorCache::new().with_caller_origins(CallerOrigins::new([(
            "spec".to_string(),
            biscuit_file::FileResolutionContext::new(&launch),
        )]));
        let mut arms = ArmValidators::new(&cache, None, Some(&root), &context);

        let outcome = rewrite_with(&schema, &instance, &root, &HashSet::new(), &context, &mut arms);

        assert_eq!(outcome.value["other"], json!("a.md"));
        assert_eq!(outcome.value["spec"], json!("launch/a.md"));
        let retained = arms.property_arms.values().map(Vec::len).max();
        assert_eq!(retained, Some(2), "the file arm is retained once per origin");
    }

    /// A value a caller supplied below a property is judged from its own
    /// origin when a union reached through a reference chooses its arm, even
    /// after a step of that chain changed a sibling. `note` is rewritten by
    /// the reference's sibling keywords first; judging `pick` in a rewritten
    /// copy would lose its occurrence and judge it from the document's folder,
    /// where `./*.md` does not admit `launch/a.md`.
    #[test]
    fn a_supplied_value_behind_a_reference_keeps_its_origin_after_a_sibling_is_rewritten() {
        let repo = repo_fixture();
        let root = biscuit_file::canonicalize_simplified(repo.path()).unwrap();
        let launch = root.join("launch");
        std::fs::create_dir_all(&launch).unwrap();
        std::fs::write(root.join("n.md"), "# N\n").unwrap();
        std::fs::write(launch.join("a.md"), "# launch A\n").unwrap();
        let schema = json!({
            "type": "object",
            "properties": {
                "item": {
                    "$ref": "#/$defs/picked",
                    "type": "object",
                    "properties": {"note": {"type": "string", "format": DARKMATTER_FILE_FORMAT}}
                }
            },
            "$defs": {
                "picked": {
                    "type": "object",
                    "properties": {"pick": {"anyOf": [
                        {
                            "type": "string",
                            "format": DARKMATTER_FILE_FORMAT,
                            "x-darkmatter-match": ["./*.md"]
                        },
                        {"type": "number"}
                    ]}}
                }
            }
        });
        let launch_file = biscuit_file::to_forward_slash_string(&launch.join("a.md"));
        let instance = json!({"item": {"note": "./n.md", "pick": launch_file}});
        let context = biscuit_file::FileResolutionContext::new(&root);
        let origins = CallerOrigins::new([]).with_supplied_occurrences([(
            "/item/pick".to_string(),
            biscuit_file::FileResolutionContext::new(&launch),
        )]);
        let cache = ValidatorCache::new().with_caller_origins(origins.clone());
        let mut arms = ArmValidators::new(&cache, None, Some(&root), &context);

        let outcome = origins.judging(&instance, || rewrite_with(&schema, &instance, &root, &HashSet::new(), &context, &mut arms));

        assert_eq!(outcome.value["item"]["note"], json!("n.md"));
        assert_eq!(outcome.value["item"]["pick"], json!("launch/a.md"), "the supplied value selects the file arm");
    }

    /// Sanity: a non-object instance (e.g. a bare string at the root) is
    /// returned unchanged since the schema's `properties` walk has nothing
    /// to iterate.
    #[test]
    fn non_object_instance_is_returned_unchanged() {
        let repo = repo_fixture();
        let schema = eager_file_schema();
        let instance = json!("not-an-object");
        let pending = HashSet::new();
        let outcome = rewrite_eager_file_values(
            &schema,
            &instance,
            repo.path(),
            None,
            &pending,
            &biscuit_file::FileResolutionContext::new(repo.path()),
        );
        assert!(!outcome.changed);
        assert_eq!(outcome.value, instance);
    }
}
