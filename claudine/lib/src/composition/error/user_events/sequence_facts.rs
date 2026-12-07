//! The typed facts of a wrapper classified `sequence/*`: a `reason`
//! token naming the native variant and the operands its template reads.
//! A rule text Claudine composes without a type of its own travels as
//! `description`.

use darkmatter::findings::{Diagnostic as Record, DiagnosticSource};
use serde_json::{Value, json};

use crate::composition::CompositionError;

/// The selected template's facts, or `None` when `code` is not this
/// family's or the variant carries no typed facts of its own. A producer that
/// proves the file holding the problem may set `record.source` when the
/// record has none.
pub(super) fn facts(error: &CompositionError, code: &str, record: &mut Record) -> Option<Value> {
    use CompositionError as E;
    use crate::composition::SequenceLoadCause;
    if !code.starts_with("sequence/") { return None; }
    let path = |path: &std::path::Path| biscuit_file::to_forward_slash_string(path);
    // A declaration is named by its key: a mapped source's synthesized
    // path (`[0].template`) is not where the author wrote it.
    let declaration = |property: &str| property.rsplit('.').next().unwrap_or(property).to_owned();
    // The native message named this file; the template does not, so it
    // stays the location.
    let mut located = |file: &std::path::Path| {
        if record.source.as_ref().is_none_or(|source| source.file.is_none()) {
            record.source = Some(DiagnosticSource::file_only(Some(file.to_path_buf())));
        }
    };
    let mut facts = match error {
        // sequence/conflict
        E::SequenceExclusiveExecutable { index, fields, .. } => {
            json!({"reason": "exclusive_executable", "step": index + 1, "executables": fields})
        }
        E::SequenceWriteBackCollision { group, target, first, second, .. } => {
            json!({"reason": "write_back_collision", "group": group, "target": path(target), "tasks": [first, second]})
        }
        E::SequenceReferenceCycle { chain, .. } => {
            json!({"reason": "reference_cycle", "chain": chain.iter().map(|file| path(file)).collect::<Vec<_>>()})
        }
        E::LifecyclePrepCycle { source_path, property, target, chain, limit } => {
            located(source_path);
            json!({"reason": "prep_cycle", "property": property, "target": target, "chain": chain, "limit": limit})
        }
        E::LifecycleProxyCycle { source_path, target, chain, limit } => {
            located(source_path);
            json!({"reason": "proxy_cycle", "target": target, "chain": chain, "limit": limit})
        }
        E::SequenceGroupCatalogLookup { name, path: catalog, failure, available, .. } => {
            use crate::composition::error::GroupCatalogFailure as F;
            let reason = match failure {
                F::Missing => "group_catalog_missing",
                F::Duplicate => "group_catalog_duplicate",
                F::NotObject => "group_catalog_not_object",
            };
            let mut facts = json!({"reason": reason, "group": name, "catalog": path(catalog)});
            if matches!(failure, F::Missing) && !available.is_empty() { facts["suggestions"] = json!(available); }
            facts
        }
        // sequence/invalid-type
        E::SequenceOperationMismatch { executable, reference, target, class, .. } => {
            let mut facts = json!({"reason": "operation_mismatch", "executable": executable.key(), "reference": reference,
                "target": path(target)});
            if let Some(class) = class { facts["class"] = super::super::render::document_class_name(*class).into(); }
            facts
        }
        E::SequenceSourceShape { actual_type, list_only, .. } => {
            json!({"reason": if *list_only { "source_not_a_list" } else { "source_shape" }, "actual_type": actual_type})
        }
        E::SequenceExternalWrongType { path: file, site, .. } => {
            // `sequence/source.rs` locates the retired `list:` key; every other
            // root shape is reported on the file as a whole.
            let reason = if site.property.as_deref() == Some("list") { "retired_list_key" } else { "external_wrong_type" };
            json!({"reason": reason, "target": path(file)})
        }
        E::SequenceStepNameWrongType { index, found, .. } => {
            json!({"reason": "step_name_wrong_type", "step": index + 1, "actual_type": found})
        }
        E::SequenceDefaultValuesInvalid { key: None, .. } => json!({"reason": "default_values_not_mapping"}),
        E::SequenceOffsetNotAList { path: offset, found, .. } => {
            json!({"reason": "offset_not_a_list", "offset": offset, "actual_type": found})
        }
        E::SequenceOperatorItemNotObject { operator, index, found, .. } => {
            json!({"reason": "operator_item_not_object", "operator": operator, "item": index + 1, "actual_type": found})
        }
        E::SequenceNullItem { index, .. } => json!({"reason": "null_item", "item": index + 1}),
        E::SequenceDeclarationShape { source_path, property, message } => {
            located(source_path);
            json!({"reason": "declaration_shape", "property": declaration(property), "description": message})
        }
        E::SequenceGroupInvalid { group, problem, .. } => {
            let mut facts = json!({"reason": "group_invalid", "description": problem});
            if group != "<inline>" { facts["group"] = group.clone().into(); }
            facts
        }
        // `context.task` is a display label that can already quote the name
        // (``step 1 (`t`)``); the location names the task instead.
        E::SequenceTaskTimeoutInvalid { context, .. } => json!({"reason": "task_timeout_invalid", "value": context.raw}),
        E::SequenceTaskInvalidSideEffect { task, problem, .. } => {
            json!({"reason": "side_effect_not_effect", "task": task, "description": problem})
        }
        E::SequenceInvalid { message, .. } => json!({"reason": "sequence_invalid", "description": message}),
        // sequence/missing
        E::SequenceEmpty { .. } => json!({"reason": "empty"}),
        E::SequenceStepNameMissing { index, .. } => json!({"reason": "step_name_missing", "step": index + 1}),
        E::SequenceOffsetMissing { path: offset, failed_at, found, .. } => {
            json!({"reason": "offset_missing", "offset": offset, "failed_at": failed_at, "actual_type": found})
        }
        E::SequenceOperatorMissingField { operator, field, index, .. } => {
            json!({"reason": "operator_missing_field", "operator": operator, "field": field, "item": index + 1})
        }
        E::SequenceOperatorEmptyName { index, expression, .. } => {
            json!({"reason": "operator_empty_name", "item": index + 1, "expression": expression})
        }
        E::SequenceUndefined { .. } => json!({"reason": "sequence_undefined"}),
        E::SequenceStepNotExecutable { step, name, path: document, .. } => {
            json!({"reason": "step_not_executable", "step": step, "task": name, "document": path(document)})
        }
        E::MarkdownSequenceWithoutAction { site } => {
            let mut facts = json!({"reason": "markdown_sequence_without_action"});
            if let Some(document) = &site.file { facts["document"] = path(document).into(); }
            facts
        }
        // sequence/missing-file
        E::InvalidFileReference { context, source } => {
            let mut facts = json!({"reason": "invalid_file_reference", "reference": context.reference, "property": context.property});
            if let Some(event) = &context.event { facts["event"] = event.clone().into(); }
            match source {
                crate::harness::HarnessError::PathResolutionFailed { failure, resolution, resolved, .. } => {
                    facts["failure"] = failure.as_str().into();
                    super::reference_probe(&mut facts, resolution.as_deref(), resolved.as_deref());
                }
                crate::harness::HarnessError::FileReferenceUnresolvable { source, resolution, .. } => {
                    facts["failure"] = crate::harness::error::file_reference_failure_slug(source).into();
                    super::reference_probe(&mut facts, resolution.as_deref(), None);
                }
                _ => {}
            }
            facts
        }
        E::SequenceReferenceResolution { field, reference, resolution, source, .. } => {
            let reason = if code == "sequence/not-allowed" { "remote_reference" } else { "reference_not_found" };
            let mut facts = json!({"reason": reason, "executable": field.key(), "reference": reference});
            if let SequenceLoadCause::NotFound { glob_hint: Some(_) } = source { facts["literal_glob"] = true.into(); }
            if reason == "reference_not_found"
                && let Some(candidate) = resolution.as_deref().and_then(|resolution| resolution.candidates().first())
            {
                facts["resolved"] = path(candidate.candidate().path()).into();
            }
            super::reference_probe(&mut facts, resolution.as_deref(), None);
            facts
        }
        E::SequenceDeclarationLoad { source_path, property, .. } => {
            located(source_path);
            json!({"reason": "declaration_load", "property": declaration(property)})
        }
        // sequence/not-allowed
        E::SequenceDefaultValuesInvalid { key: Some(key), .. } => json!({"reason": "default_values_reserved_key", "key": key}),
        E::SequenceReservedTemplateKey { key, .. } => json!({"reason": "reserved_template_key", "key": key}),
        E::SequenceTaskOptionInvalid { option, executable, inline, hint, .. } => {
            let mut facts = json!({"reason": "task_option_invalid", "option": option, "description": hint});
            if let Some(field) = executable {
                facts["executable"] = field.key().into();
                if *inline { facts["inline"] = true.into(); }
                facts["allowed"] = json!(crate::composition::sequence::reserved::allowed_task_options_for(*field, *inline));
            }
            facts
        }
        E::SequenceTaskTargetInvalid { executable, authored, .. } => {
            json!({"reason": "task_target_invalid", "executable": executable.key(), "reference": authored})
        }
        E::SequenceReservedStateKey { index, key, .. } => json!({"reason": "reserved_state_key", "step": index + 1, "key": key}),
        E::SequenceUnknownTaskField { key, executable, allowed, suggestion, .. } => {
            let mut facts = json!({"reason": "unknown_task_field", "key": key, "executable": executable.key(), "allowed": allowed});
            if let Some(suggestion) = suggestion { facts["suggestion"] = suggestion.clone().into(); }
            facts
        }
        E::SequenceSourceSyntax { authored, problem, .. } => {
            let mut facts = json!({"reason": problem.token(), "reference": authored});
            match problem {
                crate::composition::error::SourceSyntaxProblem::UnclosedOperator { operator } => facts["operator"] = operator.clone().into(),
                crate::composition::error::SourceSyntaxProblem::TrailingText { text } => facts["value"] = text.clone().into(),
                _ => {}
            }
            facts
        }
        E::SequenceUnknownOperator { operator, .. } => json!({"reason": "unknown_operator", "operator": operator}),
        E::SequenceOperatorArity { operator, expected, found, .. } => {
            json!({"reason": "operator_arity", "operator": operator, "expected_count": expected, "argument_count": found})
        }
        E::SequenceOffsetUnsupported { path: file, format, .. } => {
            json!({"reason": "offset_unsupported", "target": path(file), "format": format})
        }
        E::SequenceDeclarationMisplaced { source_path, property, hint } => {
            located(source_path);
            json!({"reason": "declaration_misplaced", "property": declaration(property), "description": hint})
        }
        E::SequenceReferenceInvalid { context, path: target, problem, .. } => {
            json!({"reason": "reference_invalid", "construct": context, "target": path(target), "description": problem})
        }
        E::SequenceNestedSequence { path: target, referenced_from, .. } => {
            json!({"reason": "nested_sequence", "target": path(target), "document": path(referenced_from)})
        }
        E::MarkdownRowAction { document, source_path, property, row, name, .. } => {
            let mut facts = json!({"reason": "markdown_row_action", "document": path(document), "source": path(source_path),
                "property": property});
            if let Some(row) = row { facts["row"] = (*row).into(); }
            if let Some(name) = name { facts["name"] = name.clone().into(); }
            facts
        }
        E::ListNotRunnable { site, related } => {
            let mut facts = json!({"reason": "list_not_runnable"});
            if let Some(source) = &site.file { facts["source"] = path(source).into(); }
            if let Some(related) = related {
                if let Some(document) = &related.file { facts["document"] = path(document).into(); }
                if site.property.is_none() && let Some(property) = &related.property { facts["property"] = property.clone().into(); }
            }
            facts
        }
        E::SequenceUnsupportedConstruct { construct, detail, .. } => {
            json!({"reason": "unsupported_construct", "construct": construct, "description": detail})
        }
        E::SequenceTaskWithReserved { task, key, .. } => json!({"reason": "with_reserved_key", "task": task, "key": key}),
        E::SequenceTaskUnsupported { task, construct, detail, .. } => {
            json!({"reason": "task_unsupported", "task": task, "construct": construct, "description": detail})
        }
        E::SequenceInteractiveRejected { .. } => json!({"reason": "interactive_rejected"}),
        _ => return None,
    };
    if facts.get("property").is_none() && let Some(property) = error.sequence_site().and_then(|site| site.property.clone()) {
        facts["property"] = property.into();
    }
    Some(facts)
}

#[cfg(test)]
mod tests;
