//! The schema questions behind an agent prompt's passive completion analysis
//! ([`crate::lifecycle::prompt_completion`]), asked of one root alternative
//! (arm) at a time: does this arm demand a top-level property at completion
//! but not at launch, and what would its completion check say of a value?
//!
//! Every judgment reads the passive phase projections of the same effective
//! schema the launch verdict uses ([`EffectiveSchema::phase_projection`]), so
//! an eager `file` is judged as a reference and nothing is read from disk.

use std::borrow::Cow;
use std::collections::BTreeSet;

use serde_json::Value;
use simplified_schema::prepared::CompiledValidators;
use jsonschema::Validator;
use simplified_schema::validate::{FileRefAnchors, collect_arm_problems_with_anchors};
use simplified_schema::{SchemaError, SchemaPhase, ValidationProblemCode};

use super::{EffectiveSchema, PromptLaunchReport, attributable_top_level_key, pending_rendering_sets_aside, scan_pending_values};
use simplified_schema::PositionMap;

/// What one arm's completion check would say of a top-level property.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ArmJudgment {
    /// The arm demands the property and no value reaches it.
    Missing,
    /// The arm accepts the value (or its absence).
    Valid,
    /// The arm refuses the value at or below the property.
    Invalid,
}

/// One effective schema's completion and launch projections, narrowed to
/// the root arms a known instance can still select.
pub(crate) struct CompletionArms {
    completion: EffectiveSchema,
    launch: EffectiveSchema,
    /// Indices of the still-viable root arms (`[0]` for an object schema).
    viable: Vec<usize>,
    /// The instance each judgment edits one property of.
    base: Value,
}

impl EffectiveSchema {
    /// The arms of this schema `base` can still select, with both passive
    /// phase projections. A known, settled literal discriminant prunes the
    /// arms; a key in `unsettled` (pending, a placeholder, or one a later
    /// write may change) never does.
    ///
    /// ## Errors
    ///
    /// Returns [`SchemaError`] when a phase projection cannot be assembled.
    pub(crate) fn completion_arms(&self, base: &Value, unsettled: &BTreeSet<String>) -> Result<CompletionArms, SchemaError> {
        let completion = self.phase_projection(SchemaPhase::Completion)?;
        let launch = self.phase_projection(SchemaPhase::Launch)?;
        let count = |schema: &EffectiveSchema| match &schema.validators {
            CompiledValidators::Object(_) => 1,
            CompiledValidators::RootUnion(arms) => arms.len(),
        };
        // Both projections lower the same layers, so their arms align; a
        // projection that did not leaves nothing provable.
        let viable = if count(&completion) != count(&launch) {
            Vec::new()
        } else {
            match &completion.validators {
                CompiledValidators::Object(_) => vec![0],
                CompiledValidators::RootUnion(arms) => {
                    let settled = super::without_keys(base, unsettled);
                    let selected = completion
                        .json_schema
                        .get("anyOf")
                        .and_then(Value::as_array)
                        .and_then(|json_arms| simplified_schema::select_literal_discriminant_arm(json_arms, &settled));
                    (0..arms.len()).filter(|index| selected.is_none_or(|selected| selected == *index)).collect()
                }
            }
        };
        Ok(CompletionArms { completion, launch, viable, base: base.clone() })
    }

    /// The launch verdict of an agent prompt's stored frontmatter for a
    /// passive reader (an editor, `md schema validate`):
    /// [`Self::validate_prompt_launch`] with the default pending policy, so a
    /// problem a later rendering can settle (a `{{ … }}` value, a whole-value
    /// `$( … )`) is set aside, as [`Self::validate_with_options`] sets it
    /// aside.
    ///
    /// ## Errors
    ///
    /// See [`Self::validate_prompt_launch`].
    pub fn validate_prompt_launch_passive(
        &self,
        stored: &Value,
        authored: &BTreeSet<String>,
        positions: &PositionMap,
    ) -> Result<PromptLaunchReport, SchemaError> {
        let mut launch = self.validate_prompt_launch(stored, authored, positions)?;
        let report = &mut launch.report;
        let deferred = report.deferred.clone();
        report.problems.retain(|problem| {
            attributable_top_level_key(problem)
                .is_none_or(|key| !pending_rendering_sets_aside(problem, &key, stored, &deferred))
        });
        report.valid = report.problems.is_empty();
        report.pending = scan_pending_values(stored);
        Ok(launch)
    }
}

impl EffectiveSchema {
    /// The root alternatives of this schema's document layer, in the order
    /// the document wrote them: an inline `$schema` sequence, or the root
    /// union of the one file `$schema` references. `None` when that layer
    /// is one object, or there is none.
    ///
    /// Every lower layer merges under each alternative and a host's root
    /// union makes the cross product with its arms major, so effective arm
    /// `k` is alternative `k % len`.
    pub(crate) fn document_alternatives(&self) -> Option<&[Value]> {
        self.phase_layers.document.as_deref()?.get("anyOf")?.as_array().map(Vec::as_slice)
    }

    /// The file the document's `$schema` sequence entry `alternative`
    /// references; `None` for an inline mapping, or when `$schema` is not a
    /// sequence.
    pub(crate) fn document_arm_file(&self, alternative: usize) -> Option<&std::path::Path> {
        self.phase_layers.document_arm_files.get(alternative)?.as_deref()
    }
}

/// The top-level keys of `stored` a later rendering resolves: a whole-value
/// `$( … )`, or a value holding a `{{ … }}` template.
pub fn pending_keys(stored: &Value) -> BTreeSet<String> {
    scan_pending_values(stored).into_iter().map(|pending| pending.key).collect()
}

impl CompletionArms {
    /// The still-viable arm indices, ascending.
    pub(crate) fn viable(&self) -> &[usize] {
        &self.viable
    }

    /// Whether `arm` demands top-level `key` at completion while launch
    /// leaves its absence alone: a required, non-`eager` property with no
    /// default that fills it.
    pub(crate) fn defers(&self, arm: usize, key: &str) -> bool {
        judge_with(&self.completion, arm, &self.base, key, None) == ArmJudgment::Missing
            && judge_with(&self.launch, arm, &self.base, key, None) != ArmJudgment::Missing
    }

    /// What `arm`'s completion check says of `key` holding `value` (`None`:
    /// absent), every other property as in the base instance. Defaults
    /// apply first, as the completion check applies them.
    pub(crate) fn judge(&self, arm: usize, key: &str, value: Option<&Value>) -> ArmJudgment {
        judge_with(&self.completion, arm, &self.base, key, value)
    }

    /// Whether some arm declares top-level `key` `generated`: a value the
    /// host supplies after launch.
    pub(crate) fn generated(&self, key: &str) -> bool {
        let schema = self.completion.json_schema.as_ref();
        let marked = |object: &Value| {
            object
                .pointer(&format!("/properties/{}", key.replace('~', "~0").replace('/', "~1")))
                .and_then(|property| property.get("x-darkmatter-generated"))
                .and_then(Value::as_bool)
                .unwrap_or(false)
        };
        marked(schema)
            || ["anyOf", "allOf"].iter().any(|keyword| {
                schema.get(*keyword).and_then(Value::as_array).is_some_and(|arms| arms.iter().any(marked))
            })
    }
}

fn arm_validator(schema: &EffectiveSchema, arm: usize) -> Option<&Validator> {
    match &schema.validators {
        CompiledValidators::Object(validator) => (arm == 0).then_some(validator.as_ref()),
        CompiledValidators::RootUnion(arms) => arms.get(arm).map(AsRef::as_ref),
    }
}

fn judge_with(schema: &EffectiveSchema, arm: usize, base: &Value, key: &str, value: Option<&Value>) -> ArmJudgment {
    let Some(validator) = arm_validator(schema, arm) else {
        return ArmJudgment::Valid;
    };
    let mut instance = match base {
        Value::Object(map) => map.clone(),
        _ => serde_json::Map::new(),
    };
    match value {
        Some(value) => instance.insert(key.to_string(), value.clone()),
        None => instance.remove(key),
    };
    let instance = Value::Object(instance);
    let templates = schema.nested_templates(&instance);
    let candidate = match schema.complete(Cow::Borrowed(&instance), &templates) {
        Ok(prepared) => prepared.candidate.into_owned(),
        // The launch verdict reports a refused default.
        Err(_) => instance.clone(),
    };
    let problems = collect_arm_problems_with_anchors(validator, &candidate, FileRefAnchors::Syntax, arm);
    let mut judgment = ArmJudgment::Valid;
    for problem in problems.iter().filter(|problem| attributable_top_level_key(problem).as_deref() == Some(key)) {
        if problem.instance_path.is_empty() && problem.code == ValidationProblemCode::MissingRequired {
            return ArmJudgment::Missing;
        }
        judgment = ArmJudgment::Invalid;
    }
    judgment
}
