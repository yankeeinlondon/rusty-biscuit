//! Darkmatter's lifecycle authoring errors, mapped onto their
//! [`CompositionError`] twins.
//!
//! Claudine's diagnostic catalog, block renderer, and tests are keyed on the
//! `CompositionError` variants, so each [`LifecycleError`] variant converts to
//! the same-named variant field by field and renders the same `Display`.
//!
//! The twins are Claudine's catalog projection of [`LifecycleError`] (and,
//! in `lifecycle_preflight.rs`, of `PreflightError`), not a second parser:
//! they are reached only through `From`. `tests/l1/lifecycle_one_implementation_guard.rs`
//! fails on a twin built anywhere else, except a reviewed Claudine grammar
//! that shares a variant.

use darkmatter::lifecycle::error::LifecycleError;

use super::CompositionError;

impl From<LifecycleError> for CompositionError {
    fn from(error: LifecycleError) -> Self {
        match error {
            LifecycleError::LifecycleInvalid {
                property,
                message,
                source_file,
                unknown_field,
                expected_fields,
                fault,
            } => Self::LifecycleInvalid {
                property,
                message,
                source_file: source_file.into(),
                unknown_field,
                expected_fields,
                fault,
            },
            LifecycleError::LifecycleSayConflict(path) => Self::LifecycleSayConflict(path),
            LifecycleError::LifecycleUnknownEffect(path, name) => Self::LifecycleUnknownEffect(path, name),
            LifecycleError::LifecycleNestedSpanInLiteral {
                source_path,
                property,
                literal,
                nested,
                suggestion,
            } => Self::LifecycleNestedSpanInLiteral {
                source_path: source_path.into(),
                property,
                literal,
                nested,
                suggestion,
            },
            // Claudine renders a failed preparation as its error alone; it
            // has no failure report to show the earlier warnings in.
            LifecycleError::LifecycleCallRejected {
                source_path,
                property,
                expression,
                diagnostic,
                earlier: _,
                source,
            } => Self::LifecycleCallRejected {
                source_path: source_path.into(),
                property,
                expression,
                diagnostic,
                source,
            },
            LifecycleError::RemovedGrammar {
                source_path,
                path,
                removed,
                replacement,
                rule,
                action,
            } => Self::RemovedGrammar {
                source_path: source_path.into(),
                path,
                removed,
                replacement,
                spelling: Box::new(super::RemovedSpelling::Lifecycle { rule, action }),
                site: None,
            },
            LifecycleError::LifecycleStackInvalidShape {
                source_path,
                property,
                message,
                fault,
            } => Self::LifecycleStackInvalidShape {
                source_path: source_path.into(),
                property,
                message,
                fault,
            },
            LifecycleError::LifecycleWhenExpressionInvalid {
                source_path,
                property,
                message,
                source,
            } => Self::LifecycleWhenExpressionInvalid {
                source_path: source_path.into(),
                property,
                message,
                source,
            },
            LifecycleError::LifecycleActionInvalidShortForm {
                source_path,
                property,
                raw,
                message,
            } => Self::LifecycleActionInvalidShortForm {
                source_path: source_path.into(),
                property,
                raw,
                message,
            },
            LifecycleError::LifecycleActionInvalidLongForm {
                source_path,
                property,
                action,
                message,
                source,
                fault,
            } => Self::LifecycleActionInvalidLongForm {
                source_path: source_path.into(),
                property,
                action,
                message,
                source,
                fault,
            },
            LifecycleError::LifecycleUnknownVerb {
                source_path,
                property,
                verb,
                rewrite,
            } => Self::LifecycleUnknownVerb {
                source_path: source_path.into(),
                property,
                verb,
                rewrite,
            },
            LifecycleError::LifecycleObjectDataThroughInterpolationPositional {
                source_path,
                property,
                verb,
            } => Self::LifecycleObjectDataThroughInterpolationPositional {
                source_path: source_path.into(),
                property,
                verb,
            },
            LifecycleError::LifecycleSetPositionalRemoved {
                source_path,
                property,
                path,
            } => Self::LifecycleSetPositionalRemoved {
                source_path: source_path.into(),
                property,
                path,
            },
            LifecycleError::LifecycleSetNotMapping {
                source_path,
                property,
                path,
                actual,
            } => Self::LifecycleSetNotMapping {
                source_path: source_path.into(),
                property,
                path,
                actual,
            },
            LifecycleError::LifecycleSetInvalidKey {
                source_path,
                property,
                path,
                key,
                message,
            } => Self::LifecycleSetInvalidKey {
                source_path: source_path.into(),
                property,
                path,
                key,
                message,
            },
            LifecycleError::LifecycleObjectDataThroughInterpolationParameter {
                source_path,
                property,
                verb,
                param,
            } => Self::LifecycleObjectDataThroughInterpolationParameter {
                source_path: source_path.into(),
                property,
                verb,
                param,
            },
            LifecycleError::LifecycleWithNotMapping {
                source_path,
                property,
                path,
                actual,
            } => Self::LifecycleWithNotMapping {
                source_path: source_path.into(),
                property,
                path,
                actual,
            },
            LifecycleError::LifecycleWithWholeMapping {
                source_path,
                property,
                path,
                raw,
            } => Self::LifecycleWithWholeMapping {
                source_path: source_path.into(),
                property,
                path,
                raw,
            },
            LifecycleError::LifecycleWithDynamicKey {
                source_path,
                property,
                path,
                key,
            } => Self::LifecycleWithDynamicKey {
                source_path: source_path.into(),
                property,
                path,
                key,
            },
            LifecycleError::LifecycleWithUnsupported {
                source_path,
                property,
                verb,
            } => Self::LifecycleWithUnsupported {
                source_path: source_path.into(),
                property,
                verb,
            },
            LifecycleError::LifecycleWrongArity {
                source_path,
                property,
                verb,
                message,
                fault,
            } => Self::LifecycleWrongArity {
                source_path: source_path.into(),
                property,
                verb,
                message,
                fault,
            },
            LifecycleError::Call(failure) => Self::LifecycleCall(failure),
            LifecycleError::LifecycleExpressionFunctionKeyValueUnsupported {
                source_path,
                property,
                verb,
            } => Self::LifecycleExpressionFunctionKeyValueUnsupported {
                source_path: source_path.into(),
                property,
                verb,
            },
            LifecycleError::LifecycleActionPlacement {
                source_path,
                property,
                action,
                event,
            } => Self::LifecycleActionPlacement {
                source_path: source_path.into(),
                property,
                action,
                event,
            },
            LifecycleError::LifecycleRenamedEvent {
                source_path,
                authored,
                replacement,
            } => Self::LifecycleRenamedEvent {
                source_path: source_path.into(),
                authored,
                replacement,
            },
            LifecycleError::LifecycleMultipleLifecycleActions {
                source_path,
                property,
            } => Self::LifecycleMultipleLifecycleActions {
                source_path: source_path.into(),
                property,
            },
            LifecycleError::LifecycleActionOrder {
                source_path,
                property,
            } => Self::LifecycleActionOrder {
                source_path: source_path.into(),
                property,
            },
            LifecycleError::LifecycleInvalidArgs {
                source_path,
                property,
                action,
                message,
                fault,
            } => Self::LifecycleInvalidArgs {
                source_path: source_path.into(),
                property,
                action,
                message,
                fault,
            },
            LifecycleError::LifecycleInvalidDuration {
                source_path,
                property,
                event,
                source,
            } => Self::LifecycleInvalidDuration {
                source_path: source_path.into(),
                property,
                event,
                source,
            },
        }
    }
}

#[cfg(test)]
mod tests;
