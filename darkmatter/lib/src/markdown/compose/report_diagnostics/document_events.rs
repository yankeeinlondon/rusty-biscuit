//! Typed document-event placement beside the compatibility diagnostics.

use std::error::Error;

use serde_json::{Value, json};

use super::{Diagnostic, MarkdownError};
use crate::markdown::compose::collection_blocks::CollectionError;
use crate::markdown::compose::conditions::ConditionError;
use crate::markdown::compose::context::report::ComposeWarning;
use crate::markdown::compose::expression::call_binding::{CallBindingError, SignatureProblem};
use crate::markdown::compose::expression::call_check::{CallCheck, CallProblem};
use crate::markdown::compose::expression::data::DataError;
use crate::markdown::compose::expression::{ExpressionError, FileRefFailure, FileReferenceDiagnostic};
use crate::markdown::compose::page_blocks::PageBlockError;
use crate::markdown::compose::{FileLinksError, TocLinkingError, TransclusionError};
use crate::user_events::document::attach;

struct Placement {
    code: &'static str,
    detail: Value,
}

impl Placement {
    fn new(code: &'static str, reason: impl ToString) -> Self {
        Self { code, detail: json!({"reason": reason.to_string()}) }
    }

    /// A placement whose `reason` is a typed token naming the native
    /// variant; the selected template writes the explanation.
    fn token(code: &'static str, reason: &'static str) -> Self {
        Self { code, detail: json!({"reason": reason}) }
    }

    fn field(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.detail[key] = value.into();
        self
    }

    fn apply(self, record: &mut Diagnostic, certain: bool) {
        attach(record, self.code, self.detail, certain);
    }
}

/// Classify the observed typed failure after the compatibility record's location
/// and evidence have been placed. Foreign errors remain unclassified here;
/// execution failures are projected by `user_events::execution`.
pub fn attach_error(error: &(dyn Error + 'static), records: &mut [Diagnostic]) {
    for record in records {
        if record.event.occurrence().is_some() { continue; }
        let mut current = Some(error);
        while let Some(error) = current {
            if let Some(markdown) = super::as_markdown_error(error) {
                let leaf = super::innermost(markdown);
                if let Some(placement) = markdown_placement(leaf, record) {
                    if matches!(leaf, MarkdownError::Setter { .. }) {
                        crate::user_events::document::attach_with_origin(record, placement.code, placement.detail, true,
                            Some(crate::user_events::EventOrigin::Caller));
                    } else { placement.apply(record, true); }
                } else if let Some(cause) = super::expression_cause(markdown) {
                    self::expression(record, cause, true);
                }
                break;
            }
            if let Some(expression) = error.downcast_ref::<ExpressionError>()
                .or_else(|| error.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref))
            {
                self::expression(record, expression, true);
                break;
            }
            if let Some(reference) = error.downcast_ref::<crate::markdown::reference::ReferenceError>()
                .or_else(|| error.downcast_ref::<Box<crate::markdown::reference::ReferenceError>>().map(AsRef::as_ref))
            {
                if let Some(placement) = reference_placement(reference, record) { placement.apply(record, true); }
                break;
            }
            if let Some(data) = error.downcast_ref::<DataError>() {
                match data {
                    DataError::ContractSchema { source, .. } => crate::user_events::document_schema::schema_error(record, source, true),
                    _ => if let Some(placement) = data_placement(data, record) { placement.apply(record, true); },
                }
                break;
            }
            current = error.source();
        }
    }
}

/// A collection's typed verdict at the site its caller already placed.
pub fn collection(record: &mut Diagnostic, error: &CollectionError, certain: bool) {
    if let Some(placement) = collection_placement(error, record) { placement.apply(record, certain); }
}

/// A passive or evaluated expression keeps the check that actually decided its
/// failure. This projector performs no reads and never evaluates an expression.
pub fn expression(record: &mut Diagnostic, error: &ExpressionError, certain: bool) {
    if let ExpressionError::SlotReadRefused {
        refusal: crate::markdown::compose::expression::read_gate::GateRefusal::InvalidPermissions(config), ..
    } = error.without_callbacks()
    {
        if let Some(projected) = super::config_error_diagnostics(config).into_iter().next() {
            record.event = projected.event.occurrence().map(|event| event.pin_location()).map(Into::into).unwrap_or_default();
        }
        return;
    }
    if let Some(DataError::ContractSchema { source, .. }) = error.data_failure().map(AsRef::as_ref) {
        crate::user_events::document_schema::schema_error(record, source, certain);
        return;
    }
    if let Some(placement) = expression_placement(error, record) { placement.apply(record, certain); }
    if let ExpressionError::SlotReadRefused {
        refusal: crate::markdown::compose::expression::read_gate::GateRefusal::ApprovalFailed { event, .. }, ..
    } = error.without_callbacks()
        && let Some(cause) = event.occurrence()
        && let Some(occurrence) = record.event.occurrence()
    {
        record.event = occurrence.clone().with_cause(cause.clone()).into();
    }
}

/// A call's typed arity, argument, or overload verdict, also used by the editor.
pub fn call(record: &mut Diagnostic, check: &CallCheck, certain: bool) {
    call_placement(check, record).apply(record, certain);
}

fn markdown_placement(error: &MarkdownError, record: &Diagnostic) -> Option<Placement> {
    let placement = match error {
        // The YAML parser's own words are the one quotation this family carries.
        MarkdownError::FrontmatterParse { source, .. } => Placement::token("frontmatter/malformed", "yaml_syntax")
            .field("parser_message", source.to_string()),
        MarkdownError::FrontmatterFenceMismatch { found, .. } => Placement::token("frontmatter/malformed", "fence_mismatch").field("value", found.clone()),
        MarkdownError::FrontmatterMerge(_) => Placement::token("frontmatter/malformed", "merge_conflict"),
        MarkdownError::FrontmatterTextEdit { .. } => match error.frontmatter_root_indent() {
            Some(indent) => Placement::token("frontmatter/malformed", "unsafe_text_edit").field("indent", indent),
            None => Placement::token("frontmatter/malformed", "unsafe_text_edit"),
        },
        MarkdownError::Interpolation { key, expression, cause, .. } => {
            let mut placement = expression_placement(cause, record)?.field("expression", expression.clone());
            placement.detail["via"] = key.as_ref().map_or_else(|| Value::from("body"), |_| Value::from("frontmatter"));
            if let Some(key) = key { placement.detail["property"] = key.clone().into(); }
            placement
        }
        MarkdownError::ParameterBinding { property, provided, .. } => Placement::token("parameters/invalid-value", "parameter_binding")
            .field("property", property.clone()).field("value", provided.clone()).field("via", "caller"),
        MarkdownError::CallerFileClassificationChanged { property } => Placement::token("parameters/invalid-type", "caller_file_classification_changed")
            .field("property", property.clone()).field("via", "caller"),
        MarkdownError::Setter { argument, path, reason, failure } => {
            use crate::markdown::compose::setters::SetterFailure;
            use simplified_schema::PathEditError;
            let placement = match failure {
                SetterFailure::Value(simplified_schema::SetterValueError::DuplicateKey { .. }) => Placement::new("command/malformed", reason),
                SetterFailure::Value(simplified_schema::SetterValueError::Number { .. }) => Placement::token("parameters/invalid-value", "setter_number"),
                SetterFailure::Ancestor => Placement::token("parameters/invalid-type", "ancestor_not_container"),
                SetterFailure::Path(PathEditError::ParentNotContainer { .. }) => Placement::token("parameters/invalid-type", "parent_not_container"),
                SetterFailure::Path(PathEditError::NumberUnderMissingParent { .. }) => Placement::token("parameters/ambiguous", "number_under_missing_parent"),
                SetterFailure::Path(PathEditError::IndexOutOfRange { .. }) => Placement::token("parameters/invalid-value", "index_out_of_range"),
                SetterFailure::Path(PathEditError::Missing { .. }) => Placement::token("parameters/invalid-value", "path_missing"),
                SetterFailure::Path(PathEditError::RemovalConflict { .. }) => Placement::token("parameters/invalid-value", "removal_conflict"),
            };
            placement.field("property", path.clone()).field("value", argument.clone()).field("via", "setter")
        }
        MarkdownError::Transclusion(error) => transclusion_placement(error, record)?,
        MarkdownError::Reference(error) => reference_placement(error, record)?,
        MarkdownError::PageBlock(error) => match error.as_ref() {
            PageBlockError::UnterminatedBlock { opening_text, .. } => Placement::new("directive/unclosed", error).field("directive", opening_text.clone()),
            PageBlockError::UnmatchedEnd { .. } => Placement::new("directive/unopened", error).field("directive", "end-block"),
            PageBlockError::ParseDirective { .. } => Placement::new("directive/malformed", error).field("directive", "block"),
            PageBlockError::Condition(error) => condition_placement(error, record)?,
        },
        MarkdownError::Collection(error) => collection_placement(error, record)?,
        MarkdownError::TocLinking(error) => toc_placement(error),
        MarkdownError::FileLinks(error) => file_links_placement(error),
        MarkdownError::MalformedDisclosure { .. } => Placement::new("directive/malformed", error).field("directive", "disclosure"),
        MarkdownError::InvalidLineRange(_) => Placement::new("transclude/invalid-option", error).field("option", "lines"),
        MarkdownError::AstParse(_) => Placement::new("directive/malformed", error),
        MarkdownError::ThemeLoad(_) => Placement::new("style/invalid-value", error).field("property", "theme"),
        // These are compatibility or execution boundaries, rather than a
        // document check owned by this projector.
        MarkdownError::BlockedDiagnostics { .. } | MarkdownError::InIteration(_)
        | MarkdownError::SchemaValidationFailed { .. } | MarkdownError::Normalization(_)
        | MarkdownError::ShellExpansion(_) | MarkdownError::ShellBlock(_)
        | MarkdownError::CtxMerge(_) | MarkdownError::MalformedStoredHash { .. }
        | MarkdownError::FileLoad(_) | MarkdownError::UrlFetch(_)
        | MarkdownError::Serialization(_) | MarkdownError::Transform(_) | MarkdownError::RenderTree(_)
        | MarkdownError::DeferredKeyRead { .. } | MarkdownError::NonPortableLink { .. }
        | MarkdownError::FileLinksTree { .. } => return None,
    };
    Some(placement)
}

fn expression_placement(error: &ExpressionError, record: &Diagnostic) -> Option<Placement> {
    let placement = match error.without_callbacks() {
        ExpressionError::Parse(_) | ExpressionError::MalformedLiteralToken(_) => Placement::new("expression/malformed", error),
        ExpressionError::UnknownFunction { name } => Placement::new("expression/unknown", error).field("name", name.clone()).field("what", "function"),
        ExpressionError::Arithmetic { op } => Placement::new("expression/invalid-type", error).field("name", *op).field("expected_type", "number"),
        ExpressionError::InvalidSpreadOperand { found, .. } => Placement::new("expression/invalid-type", error).field("name", "...").field("expected_type", "object | null").field("actual_type", *found),
        ExpressionError::InvalidCallback { .. } => Placement::new("expression/malformed", error).field("what", "callback"),
        ExpressionError::ReservedRootPathUnknown { path, .. } => Placement::new("expression/unknown", error).field("name", path.clone()).field("what", "member"),
        ExpressionError::Call(error) => binding_placement(error),
        ExpressionError::CallCheck(check) => call_placement(check, record),
        ExpressionError::ContractViolation { function, .. } | ExpressionError::Other { function, .. } => Placement::new("expression/arguments/invalid-value", error).field("name", function.clone()),
        ExpressionError::IterationLimit(error) => Placement::new("expression/runaway", error)
            .field("limit", error.limit).field("used", error.used).field("requested", error.requested)
            .field("what", match error.kind { crate::markdown::compose::expression::iteration::IterationLimitKind::Visits => "visits", crate::markdown::compose::expression::iteration::IterationLimitKind::ExpansionBytes => "expansion-bytes" }),
        ExpressionError::FileReference(file) => file_placement(file, false, &record.message),
        ExpressionError::GlobReference { function, source } => glob_placement(source, false).field("name", *function),
        ExpressionError::SchemaFileRead { file, .. } => file_placement(file, true, &record.message),
        ExpressionError::RemoteRead { function, reference, kind, .. } => {
            use crate::markdown::compose::expression::RemoteReadKind;
            let code = match kind { RemoteReadKind::Transport | RemoteReadKind::Infrastructure => "transclude/not-readable", RemoteReadKind::Policy => "transclude/not-approved", RemoteReadKind::InvalidReference => "transclude/malformed-url" };
            Placement::new(code, error).field("name", *function).field("reference", reference.clone())
        }
        ExpressionError::Data(data) | ExpressionError::NestedData(data) => data_placement(data, record)?,
        ExpressionError::SlotReadRefused { target, refusal } => {
            use crate::markdown::compose::expression::read_gate::GateRefusal;
            let (code, reason) = match refusal {
                GateRefusal::Denied => ("schema/not-approved/rejected", "denied"),
                GateRefusal::NetworkDenied => ("schema/not-approved/rejected", "network_denied"),
                GateRefusal::ApprovalRequired { .. } => ("schema/not-approved/non-interactive", "approval_required"),
                GateRefusal::ApprovalFailed { .. } => ("schema/not-approved", "approval_failed"),
                GateRefusal::InvalidPermissions(_) => return None,
            };
            Placement::token(code, reason).field("name", target.function.clone()).field("reference", target.location.to_string())
        }
        ExpressionError::ContextProjectionInvariant { .. } => Placement::new("internal/bug", error),
        ExpressionError::ContextNotCaptured { .. } | ExpressionError::FunctionContextNotCaptured { .. } => Placement::new("expression/not-allowed", error),
        ExpressionError::ExecutionNonceUnavailable { key, .. } => Placement::new("expression/not-allowed", error).field("name", key.clone()),
        ExpressionError::Binding(error) => {
            use crate::markdown::compose::expression::binding::BindingError;
            match error.as_ref() {
                BindingError::Unavailable(read) => Placement::new("expression/not-allowed", error).field("name", read.path.clone()),
                BindingError::ReservedName { .. } | BindingError::InvalidRoot { .. } | BindingError::Duplicate { .. }
                | BindingError::UnknownGlobal { .. } | BindingError::OmittedDeclaredGlobal { .. }
                | BindingError::ContradictsDeclaration { .. } | BindingError::InvalidReasonCode { .. } => Placement::new("expression/not-allowed", error),
            }
        }
        ExpressionError::Callback { .. } => unreachable!("without_callbacks removes callback wrappers"),
        ExpressionError::List(_) => return None,
        ExpressionError::Provider { .. } | ExpressionError::Unavailable(_) | ExpressionError::ObservationPending { .. } => return None,
    };
    Some(placement)
}

fn binding_placement(error: &CallBindingError) -> Placement {
    let base = |code| Placement::new(code, error).field("name", error.function().to_string());
    match error {
        CallBindingError::Type { .. } => {
            let mut placement = base("expression/arguments/invalid-type");
            if let Some(argument) = error.argument_errors().next() {
                placement = placement.field("property", argument.parameter.clone()).field("position", argument.index as u64)
                    .field("expected_type", argument.expected.clone()).field("actual_type", argument.received_kind().to_string()).field("value", argument.received.clone());
            }
            placement
        }
        CallBindingError::Arity { supplied, candidates, .. } => {
            let missing = candidates.iter().any(|candidate| matches!(candidate.problem, SignatureProblem::Arity { min, .. } if *supplied < min));
            base(if missing { "expression/arguments/missing" } else { "expression/arguments/too-many" }).field("argument_count", *supplied as u64)
                .field("signatures", json!(candidates.iter().map(|candidate| &candidate.signature).collect::<Vec<_>>()))
        }
        CallBindingError::AmbiguousOverload { signatures, .. } => base("expression/arguments/ambiguous").field("signatures", json!(signatures)),
        CallBindingError::ImplementationContract(_) => Placement::new("internal/bug", error),
    }
}

fn call_placement(check: &CallCheck, record: &Diagnostic) -> Placement {
    if let Some(error) = &check.binding_error { return binding_placement(error); }
    if let Some(problem) = &check.data_problem { return data_problem_placement(problem.code, &problem.message).field("name", check.function.clone()); }
    let reason = if check.is_rejected() { check.rejection_message() } else { record.message.clone() };
    let base = |code| Placement::new(code, &reason).field("name", check.function.clone());
    let mut placement = match &check.problem {
        Some(CallProblem::InvalidCallback { .. }) => base("expression/malformed").field("what", "callback"),
        Some(CallProblem::Arity { supplied, signatures }) => {
            // The runtime binder records candidate minima. A static arity
            // check lacking that evidence retains the supplied count and the
            // signatures without guessing at their syntax.
            base("expression/arguments/invalid-value").field("argument_count", *supplied as u64).field("signatures", json!(signatures))
        }
        Some(CallProblem::Ambiguous { signatures }) => base("expression/arguments/ambiguous").field("signatures", json!(signatures)),
        Some(CallProblem::NoOverload { signatures }) => base("expression/arguments/invalid-type").field("signatures", json!(signatures)),
        Some(CallProblem::InvalidSpreadOperand { found, .. }) => base("expression/invalid-type").field("expected_type", "object | null").field("actual_type", found.clone()),
        None => base(if check.always_false.is_some() { "expression/arguments/invalid-value" } else { "expression/arguments/invalid-type" }),
    };
    if let Some(expected) = &record.expected_type { placement.detail["expected_type"] = expected.clone().into(); }
    if let Some(actual) = &record.actual_type { placement.detail["actual_type"] = actual.clone().into(); }
    placement
}

fn data_problem_placement(code: &str, reason: &str) -> Placement {
    use crate::markdown::compose::expression::data;
    let classification = match code {
        data::NOT_A_CONTAINER_CODE => "data/invalid-type",
        data::ROW_SHAPE_CONFLICT_CODE => "data/ambiguous",
        data::THIS_IMPORT_REJECTED_CODE => "data/not-allowed",
        data::UNSUPPORTED_FORMAT_CODE => "data/unsupported",
        data::MALFORMED_CODE => "data/malformed",
        data::CONTRACT_MISMATCH_CODE => "data/invalid-type",
        data::INVALID_OPTIONS_CODE => "data/invalid-option",
        _ => return Placement::new("internal/bug", "a static data verdict has no registered classification"),
    };
    Placement::new(classification, reason)
}

fn data_placement(error: &DataError, record: &Diagnostic) -> Option<Placement> {
    let placement = match error {
        DataError::FileReference(file) => file_placement(file, false, &record.message),
        DataError::ContractImport(file) => file_placement(file, true, &record.message),
        DataError::NotAContainer { written } => Placement::new("data/invalid-type", error).field("expected_type", written.clone()),
        DataError::RowShapeConflict { written, .. } => Placement::new("data/ambiguous", error).field("expected_type", written.clone()),
        DataError::ThisImportRejected { written, name } => Placement::new("data/not-allowed", error).field("expected_type", written.clone()).field("name", name.clone()),
        DataError::UnsupportedFormat { identity, extension } => {
            let mut placement = Placement::new("data/unsupported", error).field("file", identity.read_set_entry());
            if let Some(extension) = extension { placement = placement.field("actual_type", extension.clone()); }
            placement
        }
        DataError::Malformed { identity, .. } => Placement::new("data/malformed", error).field("file", identity.read_set_entry()),
        DataError::ContractMismatch { identity, written, .. } => Placement::new("data/invalid-type", &record.message).field("file", identity.read_set_entry()).field("expected_type", record.expected_type.clone().unwrap_or_else(|| written.clone())),
        DataError::InvalidOptions { key, reason } => Placement::new("data/invalid-option", reason).field("option", *key),
        DataError::ContractSchema { .. } => return None,
    };
    Some(placement)
}

fn file_placement(file: &FileReferenceDiagnostic, schema: bool, reason: &str) -> Placement {
    let typed_failure = file.source.as_ref().map(|source| source.resolution_failure());
    let code = match (schema, file.kind, typed_failure) {
        (false, _, Some(biscuit_file::ResolutionFailure::Io)) => "transclude/not-readable",
        (true, _, Some(biscuit_file::ResolutionFailure::Io)) => "schema/not-readable",
        (false, _, Some(biscuit_file::ResolutionFailure::UnsupportedRemote)) if matches!(file.source.as_deref(), Some(biscuit_file::FileReferenceError::InvalidUrl(_))) => "transclude/malformed-url",
        (true, _, Some(biscuit_file::ResolutionFailure::UnsupportedRemote)) if matches!(file.source.as_deref(), Some(biscuit_file::FileReferenceError::InvalidUrl(_))) => "schema/malformed-path",
        (false, FileRefFailure::Malformed, _) => "transclude/malformed-path",
        (true, FileRefFailure::Malformed, _) => "schema/malformed-path",
        (false, FileRefFailure::NotFound | FileRefFailure::FoundElsewhere, _) => "transclude/missing-file",
        (true, FileRefFailure::NotFound | FileRefFailure::FoundElsewhere, _) => "schema/missing-file",
        (false, FileRefFailure::RemoteDenied, _) => "transclude/not-approved/rejected",
        (true, FileRefFailure::RemoteDenied, _) => "schema/not-approved/rejected",
        (false, FileRefFailure::RemoteNotEnabled | FileRefFailure::RemoteNeedsApproval, _) => "transclude/not-approved/non-interactive",
        (true, FileRefFailure::RemoteNotEnabled | FileRefFailure::RemoteNeedsApproval, _) => "schema/not-approved/non-interactive",
    };
    if schema {
        // The schema family's token names the typed failure; the code already
        // separates an unreadable file from a missing one.
        let token = match typed_failure {
            Some(biscuit_file::ResolutionFailure::Io) => "unreadable",
            Some(biscuit_file::ResolutionFailure::UnsupportedRemote) if code == "schema/malformed-path" => "invalid_url",
            _ => file.kind.as_str(),
        };
        return Placement::token(code, token).field("reference", file.reference.clone()).field("name", file.function);
    }
    Placement::new(code, reason).field("reference", file.reference.clone()).field("name", file.function).field("failure", file.kind.as_str())
}

fn resolution_code(failure: biscuit_file::ResolutionFailure) -> &'static str {
    use biscuit_file::ResolutionFailure;
    match failure {
        ResolutionFailure::InvalidReference => "transclude/malformed-path",
        ResolutionFailure::MissingContext => "transclude/not-ready",
        ResolutionFailure::NoMatch => "transclude/missing-file",
        ResolutionFailure::Io => "transclude/not-readable",
        ResolutionFailure::UnsupportedRemote => "transclude/malformed-url",
    }
}

fn condition_placement(error: &ConditionError, record: &Diagnostic) -> Option<Placement> {
    Some(match error {
        ConditionError::Parse { expr, .. } => Placement::new("expression/malformed", error).field("expression", expr.clone()).field("via", "condition"),
        ConditionError::Eval { expr, cause, .. } => expression_placement(cause, record)?.field("expression", expr.clone()).field("via", "condition"),
    })
}

fn collection_placement(error: &CollectionError, record: &Diagnostic) -> Option<Placement> {
    Some(match error {
        CollectionError::Malformed { .. } => Placement::new("directive/malformed", error),
        CollectionError::UntypedSource { kind, reference, .. } => Placement::new("collection/untyped-source", error).field("directive", kind.opener()).field("reference", reference.clone()),
        CollectionError::InvalidSource { kind, reference, .. } => Placement::new("collection/not-iterable", error).field("directive", kind.opener()).field("reference", reference.clone()),
        CollectionError::InvalidCallback { .. } => Placement::new("expression/malformed", error).field("what", "callback"),
        CollectionError::PatternMismatch { .. } => Placement::new("collection/invalid-type", error),
        CollectionError::InvalidSortKey { .. } => Placement::new("directive/invalid-option", error).field("option", "sort"),
        CollectionError::CallbackFailed { cause, .. } => expression_placement(cause, record)?,
        CollectionError::Budget { error, .. } => Placement::new("expression/runaway", error).field("limit", error.limit).field("used", error.used).field("requested", error.requested),
    })
}

fn transclusion_placement(error: &TransclusionError, record: &Diagnostic) -> Option<Placement> {
    Some(match error.without_site() {
        TransclusionError::Located { .. } => unreachable!("without_site removes location wrappers"),
        TransclusionError::ParseDirective { .. } => Placement::new("directive/malformed", error),
        TransclusionError::SectionShape { key, .. } => Placement::token("parameters/invalid-type", "section_shape").field("property", *key).field("expected_type", "string | string[]").field("via", "frontmatter"),
        TransclusionError::InvalidReference { reference, .. } | TransclusionError::UnsupportedReferenceType { reference } => Placement::new("transclude/malformed-path", error).field("reference", reference.clone()),
        TransclusionError::PendingSectionTarget { section, dependency } => Placement::new("transclude/not-ready", error).field("property", *section).field("name", dependency.clone()),
        TransclusionError::MissingSourceContext { reference, .. } => Placement::new("transclude/not-ready", error).field("reference", reference.clone()),
        TransclusionError::UnsupportedFileType { path } | TransclusionError::NonTextCodeSource { path } => Placement::new("transclude/invalid-option", error).field("file", biscuit_file::to_forward_slash_string(path)),
        TransclusionError::CycleDetected { chain } => Placement::new("transclude/cycle", error).field("chain", json!(chain.iter().map(|(path, line)| format!("{}:{line}", biscuit_file::to_forward_slash_string(path))).collect::<Vec<_>>())),
        TransclusionError::MaxDepthExceeded { max_depth } => Placement::new("expression/runaway", error).field("limit", *max_depth as u64),
        TransclusionError::ConditionEval { expr, cause, .. } => expression_placement(cause, record)?.field("expression", expr.clone()).field("via", "condition"),
        TransclusionError::ConditionParse { expr, .. } => Placement::new("expression/malformed", error).field("expression", expr.clone()).field("via", "condition"),
        TransclusionError::Relevel(_) => Placement::new("heading/invalid-value", error),
        TransclusionError::UrlExecutionDisabled { url } => Placement::new("transclude/not-approved/non-interactive", error).field("reference", url.clone()).field("permission", "network"),
        TransclusionError::RemoteFetchFailed { url, .. } => Placement::new("transclude/not-readable", error).field("reference", url.clone()),
        TransclusionError::RemoteNeedsApproval { url, host } => Placement::new("transclude/not-approved/non-interactive", error).field("reference", url.clone()).field("host", host.clone()).field("permission", "network"),
        TransclusionError::InvalidFrontmatterAssignment { raw, .. } => Placement::new("transclude/invalid-option", error).field("option", "set").field("value", raw.clone()),
        TransclusionError::InvalidReassignedFrontmatterProperty { name, .. } => Placement::new("transclude/conflict", error).field("property", name.clone()),
        TransclusionError::Io(_) => Placement::new(error.resolution_failure().map_or("transclude/not-readable", resolution_code), error),
        TransclusionError::FileReference(source) => reference_failure_placement(source),
        TransclusionError::UrlParse(_) => Placement::new("transclude/malformed-url", error),
        TransclusionError::Json(_) => Placement::new("transclude/invalid-option", error),
    })
}

fn toc_placement(error: &TocLinkingError) -> Placement {
    let placement = match error {
        TocLinkingError::ParseDirective { .. } => Placement::new("directive/malformed", error),
        TocLinkingError::InvalidCleanupService { service, .. } => Placement::new("directive/invalid-option", error).field("option", "cleanup").field("value", service.clone()),
        TocLinkingError::InvalidLevel { level, .. } => Placement::new("directive/invalid-option", error).field("option", "level").field("value", level.clone()),
        TocLinkingError::InvalidGlob { pattern, .. } => Placement::new("directive/invalid-option", error).field("option", "filter").field("value", pattern.clone()),
        TocLinkingError::Unresolved { targets, failure, .. } => Placement::new(failure.map_or("transclude/missing-file", resolution_code), error).field("targets", json!(targets)),
        TocLinkingError::Io(_) => Placement::new("transclude/not-readable", error),
    };
    placement.field("directive", "toc-linking")
}

fn file_links_placement(error: &FileLinksError) -> Placement {
    let placement = match error {
        FileLinksError::ParseDirective { .. } => Placement::new("directive/malformed", error),
        FileLinksError::InvalidDepth { value, .. } => Placement::new("directive/invalid-option", error).field("option", "depth").field("value", value.clone()),
        FileLinksError::MissingSourceContext { .. } => Placement::new("transclude/not-ready", error),
        FileLinksError::TargetNotFound { path, .. } => Placement::new("transclude/missing-file", error).field("reference", path.clone()),
        FileLinksError::TargetNotDirectory { path, .. } => Placement::new("directive/invalid-option", error).field("option", "dir").field("reference", path.clone()),
        FileLinksError::GlobReference { source, .. } => glob_placement(source, true).field("option", "glob"),
        FileLinksError::Unreadable { path, .. } => Placement::new("transclude/not-readable", error).field("file", biscuit_file::to_forward_slash_string(path)),
        FileLinksError::Io(_) => Placement::new("transclude/not-readable", error),
    };
    placement.field("directive", "file-links")
}

/// Keep the typed evaluation verdict while lenient discovery is still placing
/// the warning in the authored document. No template can finish before placement.
pub(crate) fn defer_expression(warning: &ComposeWarning, error: &ExpressionError, expression: &str) {
    let record = super::unlocated(warning.code.as_deref().unwrap_or(super::UNCODED_WARNING_CODE), crate::findings::Severity::Warning, warning.message.clone());
    let Some(placement) = expression_placement(error, &record) else { return; };
    let placement = placement.field("expression", expression.to_string());
    let mut facts = crate::user_events::EventFacts::new(
        placement.code.parse().expect("registered expression classification"), placement.detail,
        crate::user_events::EventSeverity::Warn, chrono::Utc::now(),
    ).expect("typed expression detail serializes");
    facts.origin = Some(crate::user_events::EventOrigin::Author);
    facts.disposition = Some(crate::user_events::EventDisposition::Correctable);
    warning.event.defer(facts);
}

/// Compatibility warnings that already carry finite producer identities retain
/// those identities; no message parsing is used to recover lost structure.
pub fn attach_warning(warning: &ComposeWarning, record: &mut Diagnostic) {
    if record.event.occurrence().is_some() { return; }
    if let Some(facts) = warning.event.pending_facts() {
        record.event = warning.event.clone();
        attach(record, facts.classification.as_str(), facts.detail().clone(), true);
        return;
    }
    if let Some(failure) = &warning.failure
        && let Some(occurrence) = failure.record.event.occurrence()
    {
        attach(record, occurrence.facts().classification.as_str(), occurrence.facts().detail().clone(), true);
        return;
    }
    use crate::markdown::compose::policy;
    let code = match warning.code.as_deref() {
        Some(policy::CTX_OVERRIDE_CODE) => "parameters/invalid-type",
        Some(policy::INVALID_FRONTMATTER_ASSIGNMENT_CODE) => "transclude/invalid-option",
        Some(policy::REASSIGNED_FRONTMATTER_PROPERTY_CODE) => "transclude/conflict",
        Some(policy::STYLE_UNKNOWN_KEY_CODE) => "style/unknown",
        Some(policy::STYLE_DEPRECATED_CODE) => "style/deprecated",
        Some(policy::LINK_MALFORMED_TITLE_CODE) => "link/malformed",
        Some(policy::LINK_LEGACY_TITLE_CODE) => "link/deprecated",
        Some(ComposeWarning::EXPRESSION_PARSE_FAILURE_CODE) => "expression/malformed",
        Some(ComposeWarning::EXPRESSION_EVALUATION_FAILURE_CODE) => "expression/arguments/invalid-value",
        Some(ComposeWarning::UNKNOWN_CONTEXT_VARIABLE_CODE) => "expression/unknown",
        Some(super::TRANSCLUSION_HEADING_OVERFLOW_CODE | super::NORMALIZATION_LEVEL_OVERFLOW_CODE) => "heading/invalid-value",
        Some(crate::markdown::compose::expression::UNCERTAIN_CALL_CODE) => "expression/arguments/invalid-type",
        Some(crate::markdown::compose::expression::ALWAYS_FALSE_CALL_CODE) => "expression/arguments/invalid-value",
        _ => return,
    };
    let reason = warning.diagnostic.as_deref().map_or(warning.message.as_str(), |diagnostic| diagnostic.message.as_str());
    let mut placement = if warning.code.as_deref() == Some(policy::CTX_OVERRIDE_CODE) {
        Placement::token(code, "ctx_override").field("property", "ctx").field("expected_type", "object").field("via", "frontmatter").field("consequence", "replaced")
    } else { Placement::new(code, reason) };
    if let Some(expected) = &record.expected_type { placement = placement.field("expected_type", expected.clone()); }
    if let Some(actual) = &record.actual_type { placement = placement.field("actual_type", actual.clone()); }
    let occurrence = warning.event.get_or_init(|| {
        let mut placed = record.clone();
        placed.event = Default::default();
        placement.apply(&mut placed, true);
        placed.event.occurrence().expect("typed warning placement").clone()
    });
    record.event = occurrence.clone().into();
}

/// The style check's warning at the location its caller has already placed.
pub fn style_warning(record: &mut Diagnostic, diagnostic: &crate::style::StyleDiagnostic, certain: bool) {
    use crate::style::{StyleSourceKind, StyleWarningKind};
    let mut placement = match &diagnostic.warning.kind {
        StyleWarningKind::UnknownKey => Placement::new("style/unknown", &record.message),
        StyleWarningKind::Deprecated { replacement } => Placement::new("style/deprecated", &record.message).field("suggestions", json!([replacement])),
        StyleWarningKind::KnownButInactive { .. } => return,
    }.field("property", diagnostic.warning.path.clone()).field("via", match diagnostic.origin.kind {
        StyleSourceKind::Document => "frontmatter", StyleSourceKind::File => "file", StyleSourceKind::Setters => "setter",
    });
    if let Some(suggestion) = &diagnostic.warning.suggestion { placement = placement.field("suggestions", json!([suggestion])); }
    if diagnostic.origin.kind == StyleSourceKind::Setters {
        placement = placement.field("value", diagnostic.origin.source.clone());
        crate::user_events::document::attach_with_origin(record, placement.code, placement.detail, certain,
            Some(crate::user_events::EventOrigin::Caller));
    } else { placement.apply(record, certain); }
}

/// The style validator currently retains its closed diagnostic discriminator
/// rather than the whole schema problem. Keep that discriminator and its path.
pub fn style_problem(record: &mut Diagnostic, problem: &crate::style::StyleProblem, certain: bool) {
    use crate::style::layer;
    let code = match problem.code {
        layer::STYLE_INVALID_VALUE_CODE | layer::STYLE_INVALID_SETTER_CODE => "style/invalid-value",
        layer::STYLE_CONFLICT_CODE => "style/conflict",
        layer::STYLE_EMPTY_FILE_CODE => "style/empty",
        layer::STYLE_INVALID_ROOT_CODE => "style/invalid-type",
        crate::markdown::compose::policy::STYLE_UNKNOWN_KEY_CODE => "style/unknown",
        crate::markdown::compose::policy::STYLE_DEPRECATED_CODE => "style/deprecated",
        simplified_schema::SCHEMA_TYPE_MISMATCH_CODE => "parameters/invalid-type",
        simplified_schema::SCHEMA_MISSING_REQUIRED_CODE => "parameters/missing",
        simplified_schema::SCHEMA_UNKNOWN_KEY_CODE | simplified_schema::SCHEMA_NEAR_MISS_KEY_CODE => "parameters/unknown",
        simplified_schema::SCHEMA_REMOVED_KEY_CODE => "parameters/removed",
        simplified_schema::SCHEMA_INVALID_FILE_REFERENCE_CODE => "parameters/malformed-path",
        simplified_schema::SCHEMA_CONSTRAINT_CODE | simplified_schema::SCHEMA_KIND_CHECK_CODE => "parameters/invalid-value",
        _ => { Placement::new("internal/bug", "a style validator verdict has no registered classification").apply(record, certain); return; }
    };
    let property = if problem.path.is_empty() { "style".to_owned() } else { format!("style.{}", problem.path) };
    let mut placement = match problem.code {
        // A style value checked against its schema keeps the validator's
        // verdict as a typed token and its wording as a quotation.
        simplified_schema::SCHEMA_TYPE_MISMATCH_CODE => Placement::token(code, "type_mismatch").field("validator_message", problem.message.clone()),
        simplified_schema::SCHEMA_CONSTRAINT_CODE => Placement::token(code, "constraint_violation").field("validator_message", problem.message.clone()),
        simplified_schema::SCHEMA_KIND_CHECK_CODE => Placement::token(code, "kind_check"),
        simplified_schema::SCHEMA_MISSING_REQUIRED_CODE => Placement::token(code, "missing_required"),
        simplified_schema::SCHEMA_UNKNOWN_KEY_CODE => Placement::token(code, "unknown_key"),
        simplified_schema::SCHEMA_NEAR_MISS_KEY_CODE => Placement::token(code, "near_miss_key"),
        simplified_schema::SCHEMA_REMOVED_KEY_CODE => Placement::token(code, "removed_key"),
        simplified_schema::SCHEMA_INVALID_FILE_REFERENCE_CODE => Placement::token(code, "invalid_file_reference"),
        _ => Placement::new(code, &problem.message),
    }.field("property", property);
    if let Some(origin) = &problem.origin {
        if origin.kind == crate::style::StyleSourceKind::Setters {
            placement = placement.field("value", origin.source.clone()).field("via", "caller");
            crate::user_events::document::attach_with_origin(record, placement.code, placement.detail, certain,
                Some(crate::user_events::EventOrigin::Caller));
            return;
        }
        placement = placement.field("via", match origin.kind {
            crate::style::StyleSourceKind::Document => "frontmatter",
            crate::style::StyleSourceKind::File => "file",
            crate::style::StyleSourceKind::Setters => unreachable!("setters have caller attribution"),
        });
    }
    placement.apply(record, certain);
}

fn reference_placement(error: &crate::markdown::reference::ReferenceError, record: &Diagnostic) -> Option<Placement> {
    use crate::markdown::reference::ReferenceError;
    Some(match error {
        ReferenceError::ParseDirective { directive_text, .. } => Placement::new("directive/malformed", error).field("directive", directive_text.clone()),
        ReferenceError::SectionShape { key, supplier, .. } => Placement::token("parameters/invalid-type", "section_shape").field("property", *key)
            .field("expected_type", "string | string[]").field("via", supplier.as_ref().map_or("frontmatter", |supplier| supplier.site().as_str())),
        ReferenceError::MissingSourceContext { reference, .. } => Placement::new("transclude/not-ready", error).field("reference", reference.clone()),
        ReferenceError::FileReference(source) => reference_failure_placement(source),
        ReferenceError::Io(source) => Placement::new(if source.kind() == std::io::ErrorKind::NotFound { "transclude/missing-file" } else { "transclude/not-readable" }, source),
        ReferenceError::Url(_) => Placement::new("transclude/malformed-url", error),
        ReferenceError::Compose(source) => markdown_placement(super::innermost(source), record)?,
        ReferenceError::DirectiveFailure(source) => transclusion_placement(source, record)?,
        ReferenceError::Validation(_) | ReferenceError::ReferenceGraphMismatch(_) => return None,
    })
}

fn glob_placement(error: &biscuit_file::GlobReferenceError, directive: bool) -> Placement {
    use biscuit_file::GlobReferenceError;
    let (code, pattern) = match error {
        GlobReferenceError::InvalidGlob { pattern, .. } | GlobReferenceError::MalformedPrefix { pattern, .. } =>
            (if directive { "directive/invalid-option" } else { "expression/arguments/invalid-value" }, Some(pattern)),
        GlobReferenceError::NoPositivePattern =>
            (if directive { "directive/invalid-option" } else { "expression/arguments/invalid-value" }, None),
        GlobReferenceError::RejectedPrefix { pattern, .. } | GlobReferenceError::RelativeTreeEscape { pattern, .. }
        | GlobReferenceError::OutsideRepository { pattern, .. } | GlobReferenceError::Unresolvable { pattern, .. } =>
            (if directive { "directive/not-allowed" } else { "expression/not-allowed" }, Some(pattern)),
        GlobReferenceError::InvalidContext(_) => (if directive { "directive/not-allowed" } else { "expression/not-allowed" }, None),
        GlobReferenceError::Io { .. } => ("transclude/not-readable", None),
    };
    let mut placement = Placement::new(code, error);
    if let Some(pattern) = pattern { placement = placement.field("reference", pattern.clone()); }
    placement
}

fn reference_failure_placement(error: &biscuit_file::FileReferenceError) -> Placement {
    let code = match error {
        biscuit_file::FileReferenceError::RemoteNotLocal(_) => "transclude/not-approved/non-interactive",
        biscuit_file::FileReferenceError::InvalidUrl(_) => "transclude/malformed-url",
        biscuit_file::FileReferenceError::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => "transclude/missing-file",
        _ => resolution_code(error.resolution_failure()),
    };
    Placement::new(code, error)
}
