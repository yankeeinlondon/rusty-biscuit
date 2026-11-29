//! Prepared validation state and the strict/soft validation contract.
//!
//! A [`Prepared`] schema holds what judging a value needs, built once and
//! reused for every value: the lowered JSON Schema, its compiled validators,
//! its conversion plan, and the file anchors its validators resolve in.
//!
//! - [`Prepared::validate_strict`] judges the value as given; nothing is
//!   converted. It is the exact operation a host's raw validation performs.
//! - [`Prepared::validate_soft`] first applies the conversion engine's rules
//!   ([`crate::coerce`]) and judges the result. It is the coercing operation
//!   a host's ordinary validation performs. Conversion never repairs a
//!   violated constraint: `"2.5"` against `number(integer)` fails both ways.
//!
//! Both run two steps: default preparation ([`crate::defaults`]) fills each
//! missing or `null` property that declares a `default(...)`, then
//! validation judges that completed candidate. Both report the defaults
//! applied, and both borrow the input and never change it. On success the
//! accepted value is the input itself, borrowed, unless soft validation
//! converted it or applied a default; strict success is always borrowed.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use jsonschema::Validator;
use serde_json::Value;

use crate::coerce::{self, ConversionPlan, NestedTemplates};
use crate::defaults::{self, AppliedDefault, DefaultPlan, DefaultPreparation};
use crate::outcome::{ValidationFailure, ValidationSuccess};
use crate::validate::{self, FileRefAnchors, SHARED_VALIDATOR_CACHE, SchemaDigest, ValidatorCache};
use crate::{SchemaAdvisory, SchemaError, ValidationProblem, discriminant};

/// A schema's compiled validators.
#[derive(Clone)]
pub enum CompiledValidators {
    /// An ordinary object schema's validator.
    Object(Arc<Validator>),
    /// One validator per arm of a root `anyOf` union, each carrying the
    /// root's sibling assertions (see [`validate::wrap_arm_as_root_schema`]),
    /// so some arm accepts exactly the values the whole root accepts.
    /// Validation reports per arm.
    RootUnion(Vec<Arc<Validator>>),
}

impl CompiledValidators {
    /// Compiles `schema`, or each arm of its root union, through `cache`,
    /// resolving file values from `base_dir` in `context`.
    ///
    /// ## Errors
    ///
    /// [`SchemaError::BuildValidator`] when `jsonschema` rejects the schema.
    pub fn build(
        schema: &Arc<Value>,
        cache: &ValidatorCache,
        base_dir: Option<&Path>,
        context: &biscuit_file::FileResolutionContext,
    ) -> Result<Self, SchemaError> {
        match wrapped_root_arms(schema) {
            Some(arms) => arms
                .iter()
                .map(|arm| cache.validator_for_shared(arm, base_dir, context))
                .collect::<Result<Vec<_>, SchemaError>>()
                .map(Self::RootUnion),
            None => cache.validator_for_shared(schema, base_dir, context).map(Self::Object),
        }
    }

    /// [`Self::build`] for a schema whose identity the caller knows (see
    /// [`ValidatorCache::validator_for_shared_with_digest`]), so an ordinary
    /// object schema is compiled, or found, without being serialized. A root
    /// union's arms are wrapped as new schemas no layer describes, so each
    /// arm is still found by its canonical hash, as [`Self::build`] finds it.
    ///
    /// ## Errors
    ///
    /// As [`Self::build`].
    pub fn build_with_digest(
        schema: &Arc<Value>,
        digest: SchemaDigest,
        cache: &ValidatorCache,
        base_dir: Option<&Path>,
        context: &biscuit_file::FileResolutionContext,
    ) -> Result<Self, SchemaError> {
        if wrapped_root_arms(schema).is_some() {
            return Self::build(schema, cache, base_dir, context);
        }
        cache
            .validator_for_shared_with_digest(schema, digest, base_dir, context)
            .map(Self::Object)
    }

    /// Whether `instance` is accepted unchanged.
    pub fn accepts(&self, instance: &Value) -> bool {
        match self {
            Self::Object(validator) => validator.is_valid(instance),
            Self::RootUnion(arms) => arms.iter().any(|arm| arm.is_valid(instance)),
        }
    }

    /// The problems of `instance` against `json_schema`, the schema these
    /// validators were built from, with discriminated unions narrowed to
    /// their selected arm. Problems carry no line or column.
    pub fn collect_problems(
        &self,
        json_schema: &Value,
        instance: &Value,
        anchors: FileRefAnchors<'_>,
    ) -> Vec<ValidationProblem> {
        match self {
            // Root `anyOf` union. When a shared literal discriminant selects a
            // single arm, report only that arm's problems; otherwise fall back
            // to the closest-matching-arm report.
            Self::RootUnion(arms) => {
                match json_schema
                    .get("anyOf")
                    .and_then(Value::as_array)
                    .and_then(|root_arms| discriminant::select_literal_discriminant_arm(root_arms, instance))
                {
                    Some(idx) => validate::collect_arm_problems_with_anchors(&arms[idx], instance, anchors, idx),
                    None => validate::collect_root_union_problems_with_anchors(arms, instance, anchors),
                }
            }
            // Ordinary object schema. Narrow any discriminated union (property,
            // item, or nested field) to its selected arm; other locations are
            // untouched.
            Self::Object(validator) => {
                let problems = validate::collect_problems_with_anchors(validator, instance, anchors);
                validate::narrow_discriminated_union_problems(json_schema, instance, anchors, problems)
            }
        }
    }
}

/// Sets each problem's declared property description. Whitespace-only
/// descriptions and descriptions identical to the rendered message are left
/// out, so the description only ever adds to the message.
///
/// It also settles key problems ([`validate::annotate_key_problems`]): a
/// removed key's problem names it with its replacement hint, and an unknown
/// key gains a hint to use a nearby key where it is allowed, or to remove
/// the unknown one.
pub fn describe_problems(json_schema: &Value, instance: &Value, problems: &mut [ValidationProblem]) {
    describe_problems_with_authored(json_schema, instance, instance, problems);
}

/// Enriches problems on the completed `instance` while placing suggested
/// edits against `authored`, before coercion and defaults.
pub fn describe_problems_with_authored(
    json_schema: &Value,
    instance: &Value,
    authored: &Value,
    problems: &mut [ValidationProblem],
) {
    validate::annotate_key_problems_with_authored(json_schema, instance, authored, problems);
    for problem in problems {
        // A removed key's path names its owning object, whose description
        // would misidentify what the author must fix.
        if problem.code == crate::ValidationProblemCode::RemovedKey {
            problem.description = None;
            continue;
        }
        problem.description = validate::resolve_problem_description(json_schema, problem, instance)
            .filter(|desc| !desc.trim().is_empty())
            .filter(|desc| *desc != problem.message);
    }
}

type Wrapped = (Arc<Value>, Arc<[Arc<Value>]>);
const RECENT_SCHEMAS: usize = 8;
/// [`wrapped_root_arms`]'s memo; module-level so [`reset_process_caches`] can clear it.
static WRAPPED: Mutex<Vec<Wrapped>> = Mutex::new(Vec::new());

/// Each arm of `schema`'s root union, wrapped as a root schema (see
/// [`validate::wrap_arm_as_root_schema`]), or `None` for a schema that is not
/// a root union.
///
/// A malformed root `anyOf` (empty, or with an arm that is neither a schema
/// object nor a boolean) is also `None`: the schema is then compiled whole,
/// and `jsonschema` rejects it instead of an arm being projected into an
/// unconstrained schema.
///
/// Memoized for the process over a few recent schemas (an entry holds its
/// schema alive, so `Arc` identity is a sound key): a root union merged with
/// a large trigger payload has megabyte-sized arms, and each verdict would
/// otherwise copy and rehash them for the validator cache.
pub fn wrapped_root_arms(schema: &Arc<Value>) -> Option<Arc<[Arc<Value>]>> {
    let arms = schema.get("anyOf").and_then(Value::as_array)?;
    if arms.is_empty() || !arms.iter().all(|arm| arm.is_object() || arm.is_boolean()) {
        return None;
    }
    let mut wrapped = WRAPPED.lock().expect("root arm memo poisoned");
    if let Some((_, hit)) = wrapped.iter().find(|(held, _)| Arc::ptr_eq(held, schema)) {
        return Some(Arc::clone(hit));
    }
    let arms: Arc<[Arc<Value>]> = arms
        .iter()
        .map(|arm| Arc::new(validate::wrap_arm_as_root_schema(arm, schema)))
        .collect();
    if wrapped.len() == RECENT_SCHEMAS {
        wrapped.remove(0);
    }
    wrapped.push((Arc::clone(schema), Arc::clone(&arms)));
    Some(arms)
}

pub(crate) fn reset_process_caches() {
    WRAPPED.lock().expect("root arm memo poisoned").clear();
}

/// A lowered schema compiled for validation, reused for every value it
/// judges.
pub struct Prepared {
    json_schema: Arc<Value>,
    validators: CompiledValidators,
    conversion: Arc<ConversionPlan>,
    /// The schema's defaults, compiled once.
    defaults: Arc<DefaultPlan>,
    /// The directory a relative file value resolves from; `context`'s `cwd`
    /// when `None`.
    base_dir: Option<PathBuf>,
    context: biscuit_file::FileResolutionContext,
    /// Whether `context` is one file values can resolve in; `false` for a
    /// schema built from in-memory content, whose file checks are unavailable.
    file_checks: bool,
    advisories: Vec<SchemaAdvisory>,
}

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prepared").field("json_schema", &self.json_schema).finish_non_exhaustive()
    }
}

impl Prepared {
    /// Compiles `json_schema` (a lowered schema, see [`crate::to_json_schema`])
    /// for validation, a raw JSON Schema's `default` keywords applying as a
    /// SimplifiedSchema `default(...)` does. File values resolve from
    /// `base_dir` (or `context`'s `cwd`) in `context`.
    ///
    /// ## Errors
    ///
    /// [`SchemaError::BuildValidator`] when `jsonschema` rejects the schema;
    /// [`SchemaError::ConflictingDefaults`] or [`SchemaError::RecursiveDefault`]
    /// when its defaults cannot be compiled (see [`DefaultPlan::compile`]).
    pub fn new(
        json_schema: Arc<Value>,
        base_dir: Option<PathBuf>,
        context: biscuit_file::FileResolutionContext,
    ) -> Result<Self, SchemaError> {
        let cache = &SHARED_VALIDATOR_CACHE;
        // The shared cache's plans are per canonical schema for the process,
        // so a schema prepared once per document or file (a host's kind
        // definition, say) compiles its defaults once, not per call.
        Self::assemble(json_schema, base_dir, context, cache, |schema| {
            DefaultPlan::for_identity(cache.canonical_digest_shared(schema).identity, schema, cache)
        })
    }

    /// [`Self::new`], compiling through `cache` instead of the process-wide
    /// shared cache. The library's compiled-in envelope definitions use a
    /// private cache: they live for the process, so they must not occupy, or
    /// be counted in, the cache a host resets and bounds.
    pub(crate) fn compiled_through(
        json_schema: Arc<Value>,
        base_dir: Option<PathBuf>,
        context: biscuit_file::FileResolutionContext,
        cache: &ValidatorCache,
    ) -> Result<Self, SchemaError> {
        Self::assemble(json_schema, base_dir, context, cache, |schema| {
            DefaultPlan::compile(Arc::clone(schema), cache).map(Arc::new)
        })
    }

    fn assemble(
        json_schema: Arc<Value>,
        base_dir: Option<PathBuf>,
        context: biscuit_file::FileResolutionContext,
        cache: &ValidatorCache,
        defaults: impl FnOnce(&Arc<Value>) -> Result<Arc<DefaultPlan>, SchemaError>,
    ) -> Result<Self, SchemaError> {
        let validators = CompiledValidators::build(&json_schema, cache, base_dir.as_deref(), &context)?;
        let conversion = ConversionPlan::for_hashed(cache.shared_schema_hash(&json_schema));
        let defaults = defaults(&json_schema)?;
        Ok(Self {
            json_schema,
            validators,
            conversion,
            defaults,
            base_dir,
            context,
            file_checks: true,
            advisories: Vec::new(),
        })
    }

    /// Marks this schema as having no file context: its file checks are
    /// unavailable rather than violated.
    pub(crate) fn without_file_checks(mut self) -> Self {
        self.file_checks = false;
        self
    }

    /// Reports `advisories` with every successful validation.
    #[must_use]
    pub fn with_advisories(mut self, advisories: Vec<SchemaAdvisory>) -> Self {
        self.advisories = advisories;
        self
    }

    /// The lowered JSON Schema values are judged against.
    pub fn json_schema(&self) -> &Arc<Value> {
        &self.json_schema
    }

    /// Accepts `value` only if, once its defaults are applied, it matches
    /// the schema's types and constraints; nothing is converted. On success
    /// the accepted value is `value` itself, borrowed, and `defaults` lists
    /// the defaults the verdict relied on, which the caller may apply.
    ///
    /// ## Errors
    ///
    /// [`ValidationFailure`] with every problem found, or
    /// [`ValidationFailure::Unprepared`] for a used default that breaks its
    /// own definition or expands without end, or for a key whose selecting
    /// patterns or catch-alls declare different defaults (see
    /// [`crate::defaults::prepare_defaults`]).
    pub fn validate_strict<'input>(&self, value: &'input Value) -> Result<ValidationSuccess<'input>, ValidationFailure> {
        let prepared = self.complete(Cow::Borrowed(value))?;
        self.judge(prepared, value).map(|success| ValidationSuccess { value: Cow::Borrowed(value), ..success })
    }

    /// Applies defaults, then converts what the conversion engine permits
    /// (the string `"4"` for a `number`), then applies any default the
    /// conversion made reachable, and judges the result. On success the
    /// accepted value is `value` itself, borrowed, when nothing changed, and
    /// an owned copy holding the defaults and conversions otherwise.
    ///
    /// ## Errors
    ///
    /// [`ValidationFailure`] with every problem left after conversion. A
    /// failure never carries the partially converted value.
    /// [`ValidationFailure::Unprepared`] for a used default that breaks its
    /// own definition or expands without end, or for a key whose selecting
    /// patterns or catch-alls declare different defaults (see
    /// [`crate::defaults::prepare_defaults`]).
    pub fn validate_soft<'input>(&self, value: &'input Value) -> Result<ValidationSuccess<'input>, ValidationFailure> {
        // Defaults go in before conversion: conversion commits a nested value
        // only once the complete schema accepts it, which a missing required
        // child would prevent. Defaults reachable only after conversion (a
        // union arm that the converted value selects) follow.
        let before = self.complete(Cow::Borrowed(value))?;
        if self.validators.accepts(&before.candidate) {
            return Ok(self.accepted(before.candidate, before.defaults, value));
        }
        let converted = match coerce::validation_working_copy(
            &self.conversion,
            &self.json_schema,
            &before.candidate,
            &NestedTemplates::default(),
        ) {
            Cow::Owned(converted) => Some(converted),
            Cow::Borrowed(_) => None,
        };
        let Some(converted) = converted else {
            return self.judge(before, value);
        };
        let after = self.complete(Cow::Owned(converted))?;
        let mut defaults = before.defaults;
        for late in after.defaults {
            if !defaults.iter().any(|early| early.path == late.path) {
                defaults.push(late);
            }
        }
        self.judge(DefaultPreparation { candidate: after.candidate, defaults }, value)
    }

    /// `instance` with its defaults applied.
    fn complete<'input>(&self, instance: Cow<'input, Value>) -> Result<DefaultPreparation<'input>, ValidationFailure> {
        defaults::prepare_defaults(&self.defaults, instance, &NestedTemplates::default())
            .map_err(|error| ValidationFailure::Unprepared { error: Arc::new(error) })
    }

    /// Accepts the completed candidate when it has no problems; `written` is
    /// the value before its defaults were applied.
    fn judge<'input>(&self, prepared: DefaultPreparation<'input>, written: &Value) -> Result<ValidationSuccess<'input>, ValidationFailure> {
        if self.validators.accepts(&prepared.candidate) {
            return Ok(self.accepted(prepared.candidate, prepared.defaults, written));
        }
        // A problem about an inserted value is attributed to its default.
        let mut problems = self.problems(&prepared.candidate, written);
        defaults::attribute_problems(&mut problems, &defaults::filling_missing(&prepared.defaults, written));
        if problems.is_empty() {
            Ok(self.accepted(prepared.candidate, prepared.defaults, written))
        } else {
            Err(ValidationFailure::from_problems(problems, self.file_checks))
        }
    }

    fn accepted<'input>(
        &self,
        value: Cow<'input, Value>,
        defaults: Vec<AppliedDefault>,
        authored: &Value,
    ) -> ValidationSuccess<'input> {
        let key_advice = validate::key_advice(&self.json_schema, authored);
        ValidationSuccess {
            value,
            advisories: self.advisories.clone(),
            defaults,
            key_advice,
        }
    }

    /// The near-miss key advice for `value` ([`validate::key_advice`]): an
    /// undeclared key of an object that opts in with `$advise-unknown-keys`
    /// and closely resembles exactly one declared key with an applicable
    /// remedy. Advice never fails
    /// validation, so a caller that judged `value` some other way (or whose
    /// value failed) asks for it here.
    pub fn key_advice(&self, value: &Value) -> Vec<ValidationProblem> {
        validate::key_advice(&self.json_schema, value)
    }

    fn problems(&self, instance: &Value, authored: &Value) -> Vec<ValidationProblem> {
        let anchors = FileRefAnchors::Resolved {
            base_dir: self.base_dir.as_deref(),
            fallback: None,
            context: &self.context,
            excused: None,
        };
        let mut problems = self.validators.collect_problems(&self.json_schema, instance, anchors);
        let none = NestedTemplates::default();
        coerce::annotate_problems(&self.conversion, &self.json_schema, instance, &none, &mut problems);
        describe_problems_with_authored(&self.json_schema, instance, authored, &mut problems);
        problems
    }
}
