//! A document's own eager `file` values, bound where they resolve.
//!
//! A value the document wrote for an eager `file` leaf (a literal, an
//! expression's result, a schema default, a frontmatter command's output) is
//! selected from the document's source context as soon as it holds final
//! text, spelled for the launch checkout, and bound to the entry it selected
//! ([`FileValue`]). Every later stage reads that binding instead of looking
//! the spelling up again: a spelling such as `sub/mod.md` names the selected
//! entry only from the launch checkout, so the document's folder could find a
//! same-named neighbor in its place.
//!
//! [`DocumentFiles::materialize`] is the one boundary. Composition calls it
//! once the caller's values are projected, after each frontmatter key
//! resolves (so a dependent reads the bound file), after a frontmatter
//! command's output lands, and when the schema stage inserts defaults and
//! commits the final spelling. Each call binds only a leaf with no binding
//! yet and respells a bound one from its binding.
//!
//! Each call first prepares the schema's defaults for the values it sees, so
//! every default (top-level, in a list item, below a container a caller
//! supplied, or in a container an expression just produced) is in place
//! before its readers. A default for an eager leaf is bound too, resolved from
//! the schema file that declares it; one whose eager leaf selects no file is
//! left for the schema stage, which reports it at the default.
//!
//! A leaf is a candidate only where the effective schema's eager
//! `format: darkmatter-file` marker selects it (properties, dictionary
//! values, list items, references, and the one validating union arm, as
//! [`eager_leaf_changes`] walks them). A lazy `file` leaf the document wrote
//! keeps its authored text; a value still awaiting interpolation or a
//! command and a value a dry run deferred are never selected here. A value a
//! caller supplied is the caller projection's to bind, except a caller value
//! that was itself a template: once evaluated it is selected here, from the
//! context the caller supplied it from.
//!
//! [`eager_leaf_changes`]: crate::markdown::schemas::rewrite::eager_leaf_changes

use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};

use serde_json::Value;

use super::schema_validation::FilledDefault;
use super::value_origin::ValuePathSegment;
use super::{ComposeRequest, FileValue, FileValueBindings, FileValueMode};
use crate::markdown::schemas::EffectiveSchema;

/// The eager `file` leaves of one document, against one effective schema.
pub(crate) struct DocumentFiles<'r> {
    effective: EffectiveSchema,
    options: &'r ComposeRequest,
    /// The document's own source context, which its values resolve from.
    context: biscuit_file::FileResolutionContext,
    /// Paths a caller supplied (a whole top-level key, or one leaf below it),
    /// which only the caller projection binds.
    caller_owned: Vec<Vec<ValuePathSegment>>,
    /// Caller values that were templates, with the context each was supplied
    /// from: once evaluated, a file below one resolves from that context.
    caller_templates: Vec<(Vec<ValuePathSegment>, biscuit_file::FileResolutionContext, super::Supplier)>,
    /// A schema default's path and the context of the schema file that
    /// declared it, which its value resolves from instead.
    defaults: Vec<(Vec<ValuePathSegment>, biscuit_file::FileResolutionContext)>,
    /// Whether the effective schema selects an eager file anywhere, so a
    /// call has leaves to bind.
    eager: bool,
    /// Whether the effective schema declares any default, so a call has
    /// defaults to prepare.
    declares_defaults: bool,
    /// The defaults [`Self::materialize`] wrote, for
    /// [`Self::record_defaults`].
    filled: RefCell<Vec<FilledDefault>>,
}

/// A default [`DocumentFiles::materialize`] prepared for a missing value.
struct PreparedDefault {
    applied: simplified_schema::AppliedDefault,
    /// Where it stands once written, with list indexes as indexes.
    at: Vec<ValuePathSegment>,
    /// Whether it fills a written `null` rather than a missing key.
    replaced_null: bool,
    context: biscuit_file::FileResolutionContext,
}

impl<'r> DocumentFiles<'r> {
    /// `None` when there is no effective schema, or it neither selects an
    /// eager file nor declares a default anywhere, so no call can change
    /// anything.
    pub(crate) fn new(effective: Option<EffectiveSchema>, options: &'r ComposeRequest) -> Option<Self> {
        let effective = effective?;
        let eager = crate::markdown::schemas::rewrite::selects_eager_files(&effective.json_schema);
        let declares_defaults = crate::markdown::schemas::rewrite::declares_defaults(&effective.json_schema);
        if !eager && !declares_defaults {
            return None;
        }
        Some(Self {
            options,
            context: options.local_expression_resolution_context().file_context(),
            caller_owned: super::schema_validation::caller_owned_paths(options),
            caller_templates: super::schema_validation::caller_template_origins(options),
            defaults: Vec::new(),
            eager,
            declares_defaults,
            effective,
            filled: RefCell::new(Vec::new()),
        })
    }

    /// Records each default [`Self::materialize`] wrote on `markdown` as the
    /// schema's value, and returns them: the caller marks each as data and
    /// keeps it with the defaults the schema stage inserts, which its
    /// verdicts read to tell a filled value from an authored one.
    #[must_use]
    pub(crate) fn record_defaults(&self, markdown: &mut crate::markdown::Markdown) -> Vec<FilledDefault> {
        let filled = std::mem::take(&mut *self.filled.borrow_mut());
        if filled.is_empty() {
            return filled;
        }
        use super::value_origin::{SourceTier, Supplier, SupplySite, ValueSource};
        let source = ValueSource::new(
            SourceTier::SchemaDefault,
            Supplier::new("a default of the document's schema").with_site(SupplySite::Default),
            self.options.source_file_resolution_context(),
        );
        for default in &filled {
            markdown.record_value_source(default.path().to_vec(), source.clone());
        }
        filled
    }

    /// Resolves each default under one of `defaults` (a path and the schema
    /// file declaring it) from that file, as the default's own value.
    #[must_use]
    pub(crate) fn with_defaults(
        mut self,
        defaults: impl IntoIterator<Item = (Vec<ValuePathSegment>, biscuit_file::FileResolutionContext)>,
    ) -> Self {
        self.defaults.extend(defaults);
        self
    }

    /// Fills each missing or `null` value of `frontmatter` the schema has a
    /// default for, then binds every eager `file` leaf that holds final text
    /// and has no binding in `files`, writing its spelling in place, and
    /// rewrites every bound eager leaf to its binding's spelling
    /// ([`Self::record_defaults`] records the defaults). A default whose
    /// eager leaf selects no file is not written: the schema stage inserts
    /// and reports it.
    ///
    /// `files` is keyed from the frontmatter root and gains each new binding.
    /// Top-level keys in `pending` are not walked; a root union judges them
    /// as values a later stage resolves. A leaf whose reference selects no
    /// existing regular file is left as it is, for the schema verdict to
    /// report.
    ///
    /// ## Returns
    ///
    /// The top-level keys whose value or bindings changed.
    pub(crate) fn materialize(
        &self,
        frontmatter: &mut indexmap::IndexMap<String, Value>,
        files: &mut FileValueBindings,
        pending: &HashSet<String>,
    ) -> Vec<String> {
        let base_dir = self.effective.document_base_dir();
        // Without a base directory no eager leaf can be judged, so a default
        // that may hold one waits for the schema stage like the leaf does.
        if self.eager && base_dir.is_none() {
            return Vec::new();
        }
        // Each bound leaf is judged as the entry it selected, so a union arm
        // or a file check never looks its spelling up from the document, and
        // its `match()` from the context that selected it: a default bound by
        // an earlier call keeps the arm its declaring file chose.
        let mut leaf_origins = Vec::new();
        let mut instance: indexmap::IndexMap<String, Value> = frontmatter
            .iter()
            .filter(|(key, _)| key.as_str() != "$schema" && !self.options.exclude_keys.contains(*key))
            .map(|(key, value)| {
                let at = [ValuePathSegment::Key(key.clone())];
                let bound = files.select(&at);
                let operands = bound.operands(value).into_owned();
                for (below, file) in bound.iter() {
                    if operands.pointer(&super::file_values::pointer_of(below)).is_some_and(Value::is_string) {
                        let path: Vec<ValuePathSegment> = at.iter().chain(below).cloned().collect();
                        leaf_origins.push((super::file_values::pointer_of(&path), file.context().clone()));
                    }
                }
                (key.clone(), operands)
            })
            .collect();
        let defaults = self.prepare_defaults(&mut instance, pending);
        let mut instance = Value::Object(instance.into_iter().collect());
        let mut selected: BTreeMap<Vec<ValuePathSegment>, (FileValue, String)> = BTreeMap::new();
        // Each default's eager leaf is selected from its declaring file before
        // any union arm judges it, and judged as that entry (its `match()` from
        // that file's context), as a bound leaf is.
        if self.eager {
            self.select_default_leaves(&mut instance, files, &defaults, &mut selected, &mut leaf_origins);
        }
        // Eager leaves below a default that selected no file.
        let mut unselected: Vec<Vec<ValuePathSegment>> = Vec::new();
        let changes = match base_dir.as_deref().filter(|_| self.eager) {
            Some(base_dir) => {
                let bound: &FileValueBindings = files;
                let origins = simplified_schema::validate::CallerOrigins::default().with_supplied_occurrences(leaf_origins);
                origins.judging(&instance, || {
                    crate::markdown::schemas::rewrite::eager_leaf_changes(
                        &self.effective,
                        &instance,
                        base_dir,
                        pending,
                        &mut |path, value| {
                            if let Some(file) = bound.get(path) {
                                return self.spelling(file).map(Value::String);
                            }
                            if let Some((_, text)) = selected.get(path) {
                                return Some(Value::String(text.clone()));
                            }
                            let Some((file, text)) = self.select(path, value, &defaults) else {
                                unselected.push(path.to_vec());
                                return None;
                            };
                            selected.insert(path.to_vec(), (file, text.clone()));
                            Some(Value::String(text))
                        },
                    )
                })
            }
            None => Default::default(),
        };
        let mut changed = Vec::new();
        // An eager leaf a default holds that selects no file keeps the whole
        // default for the schema stage, which reports it at the default.
        for default in defaults {
            if unselected.iter().any(|path| path.starts_with(&default.at))
                || simplified_schema::set_at(frontmatter, &default.applied.path, default.applied.value.clone()).is_err()
            {
                continue;
            }
            if let Some(ValuePathSegment::Key(key)) = default.at.first()
                && !changed.contains(key)
            {
                changed.push(key.clone());
            }
            self.filled.borrow_mut().push(FilledDefault::new(default.at, default.replaced_null, default.applied));
        }
        for (path, text) in changes {
            let Some(ValuePathSegment::Key(key)) = path.first() else {
                continue;
            };
            let Some(slot) = frontmatter.get_mut(key).and_then(|value| slot_below(value, &path[1..])) else {
                continue;
            };
            let mut touched = false;
            if *slot != text {
                *slot = text;
                touched = true;
            }
            if let Some((file, _)) = selected.remove(&path) {
                files.insert(path.clone(), file);
                touched = true;
            }
            if touched && !changed.contains(key) {
                changed.push(key.clone());
            }
        }
        changed
    }

    /// Selects each unbound eager leaf at or below a default (one
    /// `prepared` now, or one of [`Self::with_defaults`]) from the file that
    /// declared it, records it in `selected`, and writes the selected entry's
    /// absolute path into `instance`, pushing its JSON Pointer and context
    /// onto `origins`. A leaf that selects no file keeps its text, and so
    /// does one no selected eager `file` alternative reaches
    /// ([`retain_selected_defaults`]), which stays a string.
    ///
    /// [`retain_selected_defaults`]: crate::markdown::schemas::rewrite::retain_selected_defaults
    fn select_default_leaves(
        &self,
        instance: &mut Value,
        files: &FileValueBindings,
        prepared: &[PreparedDefault],
        selected: &mut BTreeMap<Vec<ValuePathSegment>, (FileValue, String)>,
        origins: &mut Vec<(String, biscuit_file::FileResolutionContext)>,
    ) {
        use crate::markdown::schemas::rewrite::{SelectedDefault, eager_leaves_below, retain_selected_defaults};
        let declared = prepared.iter().map(|default| (&default.at, &default.context)).chain(self.defaults.iter().map(|(at, context)| (at, context)));
        let mut written = Vec::new();
        let mut entries = BTreeMap::new();
        for (at, context) in declared {
            for leaf in eager_leaves_below(&self.effective.json_schema, instance, at) {
                if files.get(&leaf).is_some() || selected.contains_key(&leaf) || entries.contains_key(&leaf) {
                    continue;
                }
                let pointer = super::file_values::pointer_of(&leaf);
                let Some(slot) = instance.pointer_mut(&pointer) else {
                    continue;
                };
                let Some((file, text)) = self.select(&leaf, slot, prepared) else {
                    continue;
                };
                let original = std::mem::replace(
                    slot,
                    Value::String(
                        biscuit_file::faithful_path_text(file.path()).unwrap_or_else(|| file.path().to_string_lossy().into_owned()),
                    ),
                );
                entries.insert(leaf.clone(), (file, text));
                written.push(SelectedDefault { path: leaf, original, context: context.clone() });
            }
        }
        retain_selected_defaults(&self.effective, instance, self.effective.document_base_dir().as_deref(), &mut written);
        for leaf in written {
            if let Some(entry) = entries.remove(&leaf.path) {
                origins.push((super::file_values::pointer_of(&leaf.path), leaf.context));
                selected.insert(leaf.path, entry);
            }
        }
    }

    /// The defaults the effective schema supplies for missing or `null`
    /// values of `instance`, through the one default engine, each written
    /// into `instance` so the eager leaves below it are judged and selected.
    /// The schema stage applies the same engine to what is left, so a value
    /// gets the same default whichever of the two fills it.
    ///
    /// A default whose value is still a template, at or below a key in
    /// `pending` (a later stage writes that value), or under `$schema` or an
    /// excluded key is left for the schema stage. Each resolves from the
    /// schema file that declared it, else from the document.
    fn prepare_defaults(
        &self,
        instance: &mut indexmap::IndexMap<String, Value>,
        pending: &HashSet<String>,
    ) -> Vec<PreparedDefault> {
        if !self.declares_defaults {
            return Vec::new();
        }
        let Ok(applied) = self.effective.applied_defaults(&Value::Object(instance.clone().into_iter().collect())) else {
            return Vec::new();
        };
        let mut prepared = Vec::new();
        for applied in applied {
            let Some(key) = applied.path.segments().first() else {
                continue;
            };
            if key == "$schema"
                || pending.contains(key)
                || self.options.exclude_keys.contains(key)
                || super::schema_validation::holds_template(&applied.value)
            {
                continue;
            }
            let replaced_null = match applied.path.resolve_map(instance).value() {
                Some(value) if !value.is_null() => continue,
                found => found.is_some(),
            };
            if simplified_schema::set_at(instance, &applied.path, applied.value.clone()).is_err() {
                continue;
            }
            let at = applied
                .path
                .resolve_map(instance)
                .steps()
                .iter()
                .map(|step| match step {
                    simplified_schema::completion::PathStep::Key(key) => ValuePathSegment::Key((*key).to_string()),
                    simplified_schema::completion::PathStep::Index(index) => ValuePathSegment::Index(*index),
                })
                .collect();
            let context = match applied.origin.as_ref().and_then(|origin| origin.source.as_ref()) {
                Some(simplified_schema::SchemaSourceId::File(declared)) => self.context.for_source(declared),
                _ => self.context.clone(),
            };
            prepared.push(PreparedDefault { applied, at, replaced_null, context });
        }
        prepared
    }

    /// The text the run shows for `file`.
    fn spelling(&self, file: &FileValue) -> Option<String> {
        super::schema_validation::file_spelling(self.options, file)
    }

    /// The entry an unbound document leaf at `path` selects, with its
    /// spelling; `None` for a leaf that is not a final local reference to an
    /// existing regular file.
    fn select(&self, path: &[ValuePathSegment], value: &Value, prepared: &[PreparedDefault]) -> Option<(FileValue, String)> {
        let Value::String(raw) = value else {
            return None;
        };
        if crate::markdown::literal_token::holds_pending_syntax(raw)
            || self.options.passive_session().is_some_and(|session| session.deferred_value(raw).is_some())
        {
            return None;
        }
        // A schema default is the schema's value even below a container a
        // caller supplied, so it resolves from the file that declared it.
        let default = prepared
            .iter()
            .rev()
            .find(|default| path.starts_with(&default.at))
            .map(|default| &default.context)
            .or_else(|| self.defaults.iter().rev().find(|(default, _)| path.starts_with(default)).map(|(_, context)| context));
        // A caller's template is the caller's value once evaluated, so it
        // resolves from where the caller supplied it; any other caller value
        // is the caller projection's to bind.
        let caller = self.caller_templates.iter().find(|(template, _, _)| path.starts_with(template));
        if default.is_none() && caller.is_none() && self.caller_owned.iter().any(|owned| path.starts_with(owned)) {
            return None;
        }
        let context = match (default, caller) {
            (Some(context), _) => context,
            (None, Some((_, origin, _))) => origin,
            (None, None) => &self.context,
        };
        let normalized = super::expression::resolve_ctx::normalize_path_arg(raw);
        let reference = biscuit_file::FileReference::new(&normalized).ok()?;
        if reference.class().kind == biscuit_file::FileReferenceKind::Url {
            return None;
        }
        let target = reference.resolve_detailed(context).selected_local_target()?;
        let supplier = if default.is_some() { None } else { caller.map(|(_, _, supplier)| supplier.clone()) };
        let file = FileValue::new(target, context.clone(), path.to_vec(), supplier, FileValueMode::Eager);
        let text = self.spelling(&file)?;
        Some((file, text))
    }
}

/// The value `steps` below `value`, if the path exists.
fn slot_below<'v>(value: &'v mut Value, steps: &[ValuePathSegment]) -> Option<&'v mut Value> {
    steps.iter().try_fold(value, |parent, step| match step {
        ValuePathSegment::Key(key) => parent.get_mut(key),
        ValuePathSegment::Index(index) => parent.get_mut(index),
    })
}

