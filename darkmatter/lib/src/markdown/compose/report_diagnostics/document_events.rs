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

    /// An `internal/bug` placement: `invariant` names the check that failed
    /// and `operation` what was running.
    fn invariant(invariant: &'static str, operation: &'static str) -> Self {
        Self { code: "internal/bug", detail: json!({"invariant": invariant, "operation": operation}) }
    }

    fn field(mut self, key: &str, value: impl Into<Value>) -> Self {
        self.detail[key] = value.into();
        self
    }

    /// Adds the typed facts a native failure writes for itself.
    fn facts(mut self, write: impl FnOnce(&mut serde_json::Map<String, Value>)) -> Self {
        if let Some(detail) = self.detail.as_object_mut() { write(detail); }
        self
    }

    /// Adds a directive grammar failure's rule and operands.
    fn failure(self, failure: &crate::markdown::compose::directive_failure::DirectiveFailure) -> Self {
        self.facts(|detail| failure.write_facts(detail))
    }

    /// Adds an expression syntax failure's rule and operands.
    fn syntax(self, syntax: &simplified_schema::expression::SyntaxFailure) -> Self {
        self.facts(|detail| crate::markdown::compose::directive_failure::write_syntax_facts(syntax, detail))
    }

    fn apply(self, record: &mut Diagnostic, certain: bool) {
        attach(record, self.code, self.detail, certain);
    }
}

/// Classify the observed typed failure after the compatibility record's location
/// and evidence have been placed. Foreign errors remain unclassified here;
/// execution failures are projected by `user_events::execution`.
pub fn attach_error(error: &(dyn Error + 'static), records: &mut [Diagnostic]) {
    attach_error_as(error, records, RefusedRead::ConfigurationFinding);
}

/// How a remote read refused under an invalid `permissions` setting is
/// recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefusedRead {
    /// The record is the configuration finding, at the setting: the read
    /// itself has nothing to correct.
    ConfigurationFinding,
    /// The record stays the read's refusal, at the reference, with the
    /// configuration finding as its cause: for a host that reports that
    /// finding once for the invocation, as its own record.
    Refusal,
}

/// [`attach_error`], recording a read an invalid setting refused as `refused`.
pub fn attach_error_as(error: &(dyn Error + 'static), records: &mut [Diagnostic], refused: RefusedRead) {
    for record in records {
        if record.event.occurrence().is_some() { continue; }
        let mut current = Some(error);
        while let Some(error) = current {
            if let Some(markdown) = super::as_markdown_error(error) {
                let leaf = super::innermost(markdown);
                let refusing = match leaf {
                    MarkdownError::Transclusion(transclusion) => match transclusion.without_site() {
                        TransclusionError::RemoteFetchFailed { config: Some(config), .. } => Some(config),
                        _ => None,
                    },
                    _ => None,
                };
                if let (Some(config), RefusedRead::ConfigurationFinding) = (refusing, refused) {
                    invalid_configuration(record, config);
                } else if let Some(placement) = markdown_placement(leaf, record) {
                    if matches!(leaf, MarkdownError::Setter { .. }) {
                        // A `parameters/*` template states the setter's
                        // remedy, so the native hint would repeat it.
                        if placement.code.starts_with("parameters/") { record.hint = None; }
                        crate::user_events::document::attach_with_origin(record, placement.code, placement.detail, true,
                            Some(crate::user_events::EventOrigin::Caller));
                    } else { placement.apply(record, true); }
                } else if let Some(cause) = super::expression_cause(markdown) {
                    expression_as(record, cause, true, refused);
                }
                if let (Some(config), RefusedRead::Refusal) = (refusing, refused) {
                    configuration_cause(record, config);
                }
                break;
            }
            if let Some(expression) = error.downcast_ref::<ExpressionError>()
                .or_else(|| error.downcast_ref::<Box<ExpressionError>>().map(AsRef::as_ref))
            {
                expression_as(record, expression, true, refused);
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

/// A read refused because the configuration is invalid is that
/// configuration's own finding, at the setting that broke it.
fn invalid_configuration(record: &mut Diagnostic, config: &crate::config::load::ConfigError) {
    if let Some(projected) = super::config_error_diagnostics(config).into_iter().next() {
        record.event = projected.event.occurrence().map(|event| event.pin_location()).map(Into::into).unwrap_or_default();
    }
}

/// [`RefusedRead::Refusal`]: the read's own refusal keeps its placement and
/// carries the configuration finding as its cause.
fn configuration_cause(record: &mut Diagnostic, config: &crate::config::load::ConfigError) {
    if let Some(occurrence) = record.event.occurrence()
        && let Some(projected) = super::config_error_diagnostics(config).into_iter().next()
        && let Some(cause) = projected.event.occurrence()
    {
        record.event = occurrence.clone().with_cause(cause.pin_location()).into();
    }
}

/// A collection's typed verdict at the site its caller already placed.
pub fn collection(record: &mut Diagnostic, error: &CollectionError, certain: bool) {
    if let Some(placement) = collection_placement(error, record) { placement.apply(record, certain); }
}

/// A passive or evaluated expression keeps the check that actually decided its
/// failure. This projector performs no reads and never evaluates an expression.
pub fn expression(record: &mut Diagnostic, error: &ExpressionError, certain: bool) {
    expression_as(record, error, certain, RefusedRead::ConfigurationFinding);
}

fn expression_as(record: &mut Diagnostic, error: &ExpressionError, certain: bool, refused: RefusedRead) {
    let refusing = match error.without_callbacks() {
        ExpressionError::RemoteRead { config: Some(config), .. } => Some(config),
        _ => None,
    };
    if let ExpressionError::SlotReadRefused {
        refusal: crate::markdown::compose::expression::read_gate::GateRefusal::InvalidPermissions(config), ..
    } = error.without_callbacks()
    {
        if let Some(projected) = super::config_error_diagnostics(config).into_iter().next() {
            record.event = projected.event.occurrence().map(|event| event.pin_location()).map(Into::into).unwrap_or_default();
        }
        return;
    }
    if let (Some(config), RefusedRead::ConfigurationFinding) = (refusing, refused) {
        invalid_configuration(record, config);
        return;
    }
    if let Some(DataError::ContractSchema { source, .. }) = error.data_failure().map(AsRef::as_ref) {
        crate::user_events::document_schema::schema_error(record, source, certain);
        return;
    }
    if let Some(placement) = expression_placement(error, record) { placement.apply(record, certain); }
    if let Some(config) = refusing {
        configuration_cause(record, config);
    }
    if let ExpressionError::SlotReadRefused {
        refusal: crate::markdown::compose::expression::read_gate::GateRefusal::ApprovalFailed { event, .. }, ..
    } = error.without_callbacks()
        && let Some(cause) = event.occurrence()
        && let Some(occurrence) = record.event.occurrence()
    {
        record.event = occurrence.clone().with_cause(cause.clone()).into();
    }
}

/// A call's typed arity, argument, or overload verdict, also used by the
/// editor. `argument` is the argument the finding is ranged at, `None` for a
/// finding ranged at the whole call.
pub fn call(record: &mut Diagnostic, check: &CallCheck, argument: Option<usize>, certain: bool) {
    call_placement(check, record, argument).apply(record, certain);
}

/// The HTTP client's words are quoted; a verdict the remote runtime reached
/// itself travels as its `remote_failure` token, never as a provider's message.
fn remote_cause(placement: Placement, cause: crate::markdown::compose::expression::RemoteCause, message: &str) -> Placement {
    match cause.token() {
        Some(token) => placement.field("remote_failure", token),
        None => placement.field("provider_message", message.to_string()),
    }
}

fn markdown_placement(error: &MarkdownError, record: &Diagnostic) -> Option<Placement> {
    let placement = match error {
        // The YAML parser's own words are the one quotation this family
        // carries; the loader's refusal of a number is a rule token.
        MarkdownError::FrontmatterParse { source, fault, .. } => {
            let placement = Placement::token("frontmatter/malformed", "yaml_syntax");
            match fault {
                Some(fault) => fault.facts().into_iter().fold(placement, |placement, (field, value)| placement.field(field, value)),
                None => placement.field("parser_message", source.to_string()),
            }
        }
        MarkdownError::FrontmatterFenceMismatch { found, .. } => Placement::token("frontmatter/malformed", "fence_mismatch").field("value", found.clone()),
        MarkdownError::FrontmatterMerge(_) => Placement::token("frontmatter/malformed", "merge_conflict"),
        MarkdownError::FrontmatterTextEdit { refusal, .. } => {
            use crate::markdown::TextEditRefusal;
            let placement = Placement::token("frontmatter/malformed", "unsafe_text_edit");
            match refusal {
                Some(TextEditRefusal::IndentedRoot { indent }) => placement.field("indent", *indent),
                Some(TextEditRefusal::UnmanagedValueChanged { key }) => placement.field("cause", "unmanaged_value_changed").field("key", key.clone()),
                Some(TextEditRefusal::UnsupportedValueForm { key }) => placement.field("cause", "unsupported_value_form").field("key", key.clone()),
                Some(TextEditRefusal::RepeatedKey { key }) => placement.field("cause", "repeated_key").field("key", key.clone()),
                None => placement,
            }
        }
        MarkdownError::Interpolation { key, expression, cause, source } => {
            let mut placement = expression_placement(cause, record)?.field("expression", expression.clone());
            placement.detail["via"] = key.as_ref().map_or_else(|| Value::from("body"), |_| Value::from("frontmatter"));
            if let Some(key) = key { placement.detail["property"] = key.clone().into(); }
            // The expression families name the supplier beside `via`, which
            // says where the expression sits; a `parameters/*` template
            // names it as `via`.
            let field = ["supplier", "supplier_key"].into_iter()
                .find(|field| crate::user_events::document::declares_detail(placement.code, field));
            match (source.as_ref(), field) {
                (crate::markdown::types::SourceRef::Supplied { supplier }, Some(field)) => placement
                    .field(if field == "supplier" { "supplier" } else { "via" }, supplier.site.as_str())
                    .facts(|detail| supplier.write_operands(detail)),
                _ => placement,
            }
        }
        MarkdownError::ParameterBinding { property, provided, .. } => Placement::token("parameters/invalid-value", "parameter_binding")
            .field("property", property.clone()).field("value", provided.clone()).field("via", "caller"),
        MarkdownError::CallerFileClassificationChanged { property } => Placement::token("parameters/invalid-type", "caller_file_classification_changed")
            .field("property", property.clone()).field("via", "caller"),
        MarkdownError::Setter { argument, path, failure, document, .. } => {
            use crate::markdown::compose::setters::SetterFailure;
            use simplified_schema::PathEditError;
            let placement = match failure.as_ref() {
                SetterFailure::Value(simplified_schema::SetterValueError::DuplicateKey { key }) => Placement::token("command/malformed", "duplicate_key")
                    .field("key", key.clone()),
                SetterFailure::Value(simplified_schema::SetterValueError::Number { .. }) => Placement::token("parameters/invalid-value", "setter_number"),
                SetterFailure::Ancestor => Placement::token("parameters/invalid-type", "ancestor_not_container"),
                SetterFailure::Path(PathEditError::ParentNotContainer { path, found }) => Placement::token("parameters/invalid-type", "parent_not_container")
                    .field("parent", path.clone()).field("actual_type", found.to_string()),
                SetterFailure::Path(PathEditError::NumberUnderMissingParent { .. }) => Placement::token("parameters/ambiguous", "number_under_missing_parent"),
                SetterFailure::Path(PathEditError::IndexOutOfRange { len, .. }) => Placement::token("parameters/invalid-value", "index_out_of_range").field("length", *len),
                SetterFailure::Path(PathEditError::Missing { .. }) => Placement::token("parameters/invalid-value", "path_missing"),
                SetterFailure::Path(PathEditError::RemovalConflict { .. }) => Placement::token("parameters/invalid-value", "removal_conflict"),
            };
            let placement = placement.field("property", path.clone()).field("value", argument.clone()).field("via", "setter");
            match document {
                Some(document) => placement.field("file", biscuit_file::to_forward_slash_string(std::path::Path::new(document))),
                None => placement,
            }
        }
        MarkdownError::Transclusion(error) => transclusion_placement(error, record)?,
        MarkdownError::Reference(error) => reference_placement(error, record)?,
        MarkdownError::PageBlock(error) => match error.as_ref() {
            // The pairing scan also closes `::shell-block`, so the opening names the directive.
            PageBlockError::UnterminatedBlock { opening_text, .. } => Placement::token("directive/unclosed", "unterminated_block")
                .field("directive", if opening_text.trim_start().starts_with("::shell-block") { "shell-block" } else { "block" })
                .field("opening", opening_text.clone()),
            PageBlockError::UnmatchedEnd { .. } => Placement::token("directive/unopened", "unmatched_end").field("directive", "end-block"),
            PageBlockError::ParseDirective { failure, .. } => Placement::token("directive/malformed", "parse_directive")
                .field("directive", "block").failure(failure),
            PageBlockError::Condition(error) => condition_placement(error, record)?,
        },
        MarkdownError::Collection(error) => collection_placement(error, record)?,
        MarkdownError::TocLinking(error) => toc_placement(error),
        MarkdownError::FileLinks(error) => file_links_placement(error),
        MarkdownError::MalformedDisclosure { failure, .. } => Placement::token("directive/malformed", "malformed_disclosure")
            .field("directive", "disclosure").failure(failure),
        MarkdownError::InvalidLineRange(_) => Placement::token("transclude/invalid-option", "invalid_line_range").field("option", "lines"),
        MarkdownError::AstParse(message) => Placement::token("directive/malformed", "ast_parse").field("parser_message", message.clone()),
        MarkdownError::ThemeLoad(message) => Placement::token("style/invalid-value", "highlight_failed").field("property", "theme")
            .field("parser_message", message.clone()),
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
        // The call check's record is classified where it is made.
        MarkdownError::LifecycleCall { .. } => return None,
    };
    Some(placement)
}

fn expression_placement(error: &ExpressionError, record: &Diagnostic) -> Option<Placement> {
    let placement = match error.without_callbacks() {
        ExpressionError::Parse(error) => {
            let placement = Placement::token("expression/malformed", "parse");
            match &error.failure { Some(syntax) => placement.syntax(syntax), None => placement }
        }
        ExpressionError::MalformedLiteralToken(token) => literal_token_placement(token),
        ExpressionError::UnknownFunction { name } => {
            // The native name carries a did-you-mean block after its first
            // line; the template lists the suggestion from its own field.
            let name = name.lines().next().unwrap_or(name).trim();
            let placement = Placement::token("expression/unknown", "unknown_function").field("name", name);
            match crate::catalog::suggest(crate::markdown::compose::expression::catalog::expression_function_descriptors(), name, 1).first() {
                Some(suggestion) => placement.field("suggestion", crate::catalog::Described::key(*suggestion).split('(').next().unwrap_or_default().trim()),
                None => placement,
            }
        }
        ExpressionError::Arithmetic { op } => Placement::token("expression/invalid-type", "arithmetic").field("name", *op).field("expected_type", "number"),
        ExpressionError::InvalidSpreadOperand { found, .. } => Placement::token("expression/invalid-type", "invalid_spread_operand").field("expected_type", "object | null").field("actual_type", *found),
        ExpressionError::InvalidCallback { rule, .. } => Placement::token("expression/malformed", "invalid_callback").facts(|detail| rule.write_facts(detail)),
        ExpressionError::ReservedRootPathUnknown { root, path } => Placement::token("expression/unknown", "reserved_root_path_unknown").field("name", path.clone()).field("root", *root),
        ExpressionError::Call(error) => binding_placement(error),
        ExpressionError::CallCheck(check) => {
            let argument = check.findings().into_iter()
                .find(|finding| finding.category == crate::markdown::compose::expression::call_check::ArgumentCategory::Incompatible)
                .and_then(|finding| finding.argument);
            call_placement(check, record, argument)
        }
        // The native message is for `Display`; the event sends the rule.
        ExpressionError::ContractViolation { function, fault, .. } => function_placement("contract_violation", function, fault.as_deref()),
        ExpressionError::Other { function, fault, .. } => function_placement("function_error", function, fault.as_deref()),
        ExpressionError::IterationLimit(error) => iteration_placement(error),
        ExpressionError::FileReference(file) => file_placement(file, false, record),
        ExpressionError::GlobReference { function, source } => glob_placement(source, false).field("name", *function),
        ExpressionError::SchemaFileRead { file, .. } => file_placement(file, true, record),
        ExpressionError::RemoteRead { function, reference, kind, message, cause, .. } => {
            use crate::markdown::compose::expression::RemoteReadKind;
            let (code, token) = match kind {
                RemoteReadKind::Transport => ("transclude/not-readable", "transport"),
                RemoteReadKind::Infrastructure => ("transclude/not-readable", "infrastructure"),
                RemoteReadKind::Policy => ("transclude/not-approved", "policy"),
                RemoteReadKind::InvalidReference => ("transclude/malformed-url", "invalid_reference"),
            };
            remote_cause(Placement::token(code, token).field("name", *function).field("reference", reference.clone()), *cause, message)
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
            let placement = Placement::token(code, reason).field("name", target.function.clone()).field("reference", target.location.to_string());
            if matches!(refusal, GateRefusal::NetworkDenied) {
                placement.field("remedy", crate::config::network::network_remedy().token())
            } else {
                placement
            }
        }
        ExpressionError::ContextProjectionInvariant { key, group } => Placement::invariant("context_projection", "context_capture")
            .field("name", format!("ctx.{key}")).field("group", group_token(*group)),
        ExpressionError::ContextNotCaptured { key, group } => Placement::token("expression/not-allowed", "context_not_captured")
            .field("name", format!("ctx.{key}")).field("group", group_token(*group)),
        ExpressionError::FunctionContextNotCaptured { function, group } => Placement::token("expression/not-allowed", "function_context_not_captured")
            .field("name", function.clone()).field("group", group_token(*group)),
        // The entropy source's failure is the operating system's report.
        ExpressionError::ExecutionNonceUnavailable { key, detail } => Placement::token("expression/not-allowed", "execution_nonce_unavailable")
            .field("name", format!("ctx.{key}")).field("os_error", detail.clone()),
        ExpressionError::Binding(error) => binding_error_placement(error),
        ExpressionError::Callback { .. } => unreachable!("without_callbacks removes callback wrappers"),
        ExpressionError::List(_) => return None,
        ExpressionError::BlastRadius { code, detail, .. } => Placement { code, detail: (**detail).clone() },
        ExpressionError::Provider { .. } | ExpressionError::Unavailable(_) | ExpressionError::ObservationPending { .. } => return None,
    };
    Some(placement)
}

/// A literal token's failure as a typed token, quoting only the base64
/// decoder's report.
fn literal_token_placement(token: &crate::markdown::literal_token::TokenError) -> Placement {
    use crate::markdown::literal_token::TokenError;
    let placement = Placement::token("expression/malformed", "malformed_literal_token");
    match token {
        TokenError::NotAToken => placement.field("failure", "not_a_token"),
        TokenError::Unterminated => placement.field("failure", "unterminated"),
        TokenError::MissingVersion => placement.field("failure", "missing_version"),
        TokenError::UnsupportedVersion { version } => placement.field("failure", "unsupported_version").field("value", version.clone()),
        TokenError::InvalidPayload { .. } => placement.field("failure", "invalid_payload"),
        TokenError::InvalidUtf8 => placement.field("failure", "invalid_utf8"),
        TokenError::Embedded => placement.field("failure", "embedded"),
    }
}

fn iteration_placement(error: &crate::markdown::compose::expression::iteration::IterationError) -> Placement {
    use crate::markdown::compose::expression::iteration::IterationLimitKind;
    Placement::token("expression/runaway", "iteration_limit")
        .field("limit", error.limit).field("used", error.used).field("requested", error.requested)
        .field("limit_kind", match error.kind { IterationLimitKind::Visits => "visits", IterationLimitKind::ExpansionBytes => "expansion_bytes" })
}

/// A binding refusal names the global root; a registration mistake also
/// names its scope and the conflicting declaration.
fn binding_error_placement(error: &crate::markdown::compose::expression::binding::BindingError) -> Placement {
    use crate::markdown::compose::expression::binding::BindingError;
    let token = |reason| Placement::token("expression/not-allowed", reason).field("name", error.root());
    match error {
        BindingError::Unavailable(read) => Placement::token("expression/not-allowed", "unavailable_global")
            .field("name", read.path.clone()).field("scope", read.scope.to_string()).field("value", read.reason.code()),
        BindingError::ReservedName { .. } => token("reserved_name"),
        BindingError::InvalidRoot { .. } => token("invalid_root"),
        BindingError::Duplicate { .. } => token("duplicate_global"),
        BindingError::UnknownGlobal { scope, .. } => token("unknown_global").field("scope", scope.to_string()),
        BindingError::OmittedDeclaredGlobal { scope, .. } => token("omitted_declared_global").field("scope", scope.to_string()),
        BindingError::ContradictsDeclaration { scope, declared, supplied, .. } => token("contradicts_declaration")
            .field("scope", scope.to_string()).field("expected_type", declared.clone()).field("actual_type", supplied.clone()),
        BindingError::InvalidReasonCode { code, .. } => token("invalid_reason_code").field("value", code.clone()),
    }
}

/// The capture group's snake_case token (`git_history`).
fn group_token(group: crate::markdown::compose::context::capture::ContextGroup) -> String {
    let mut token = String::new();
    for (index, ch) in format!("{group:?}").chars().enumerate() {
        if ch.is_ascii_uppercase() && index > 0 { token.push('_'); }
        token.push(ch.to_ascii_lowercase());
    }
    token
}

/// Each argument that failed to bind, in candidate then argument order.
fn binding_arguments(error: &CallBindingError) -> Value {
    use crate::markdown::compose::expression::call_binding::ArgumentProblem;
    let candidates: &[crate::markdown::compose::expression::call_binding::CandidateFailure] = match error {
        CallBindingError::Type { candidates, .. } | CallBindingError::Arity { candidates, .. } => candidates,
        _ => &[],
    };
    Value::Array(candidates.iter().flat_map(|candidate| match &candidate.problem {
        SignatureProblem::Arguments(errors) => errors.iter().map(|argument| {
            let problem = match argument.problem {
                ArgumentProblem::SourceExcluded => "source_excluded",
                ArgumentProblem::NullNotAdmitted => "null_not_admitted",
                ArgumentProblem::Conversion(_) => "conversion",
            };
            json!({
                "signature": candidate.signature, "parameter": argument.parameter, "position": argument.index + 1,
                "expected_type": argument.expected, "actual_type": argument.received_kind().to_string(), "problem": problem,
            })
        }).collect::<Vec<_>>(),
        SignatureProblem::Arity { .. } => Vec::new(),
    }).collect())
}

/// A function failure as its rule and operands; one built outside the
/// engine carries no rule, and the template then names the function alone.
fn function_placement(reason: &'static str, function: &str, fault: Option<&crate::markdown::compose::expression::FunctionFault>) -> Placement {
    let placement = Placement::token("expression/arguments/invalid-value", reason).field("name", function.to_string());
    match fault {
        Some(fault) => placement.facts(|detail| fault.write_facts(detail)),
        None => placement,
    }
}

fn binding_placement(error: &CallBindingError) -> Placement {
    let base = |code, reason| Placement::token(code, reason).field("name", error.function().to_string());
    match error {
        CallBindingError::Type { candidates, .. } => {
            let placement = base("expression/arguments/invalid-type", "type")
                .field("signatures", json!(candidates.iter().map(|candidate| &candidate.signature).collect::<Vec<_>>()));
            let arguments = binding_arguments(error);
            if arguments.as_array().is_some_and(Vec::is_empty) { placement } else { placement.field("arguments", arguments) }
        }
        CallBindingError::Arity { supplied, candidates, .. } => {
            let bounds: Vec<_> = candidates.iter().filter_map(|candidate| match candidate.problem {
                SignatureProblem::Arity { min, max, .. } => Some((min, max)),
                SignatureProblem::Arguments(_) => None,
            }).collect();
            let missing = bounds.iter().any(|(min, _)| supplied < min);
            let mut placement = base(if missing { "expression/arguments/missing" } else { "expression/arguments/too-many" }, "arity")
                .field("argument_count", *supplied as u64)
                .field("signatures", json!(candidates.iter().map(|candidate| &candidate.signature).collect::<Vec<_>>()));
            if let Some(minimum) = bounds.iter().map(|(min, _)| *min).min() { placement = placement.field("minimum", minimum as u64); }
            // A rest parameter takes any number, so no maximum is proven.
            if !bounds.is_empty() && let Some(maximum) = bounds.iter().map(|(_, max)| *max).collect::<Option<Vec<_>>>().and_then(|maxima| maxima.into_iter().max()) {
                placement = placement.field("maximum", maximum as u64);
            }
            placement
        }
        CallBindingError::AmbiguousOverload { signatures, exact, .. } => base("expression/arguments/ambiguous", "ambiguous_overload")
            .field("signatures", json!(signatures)).field("exact", *exact),
        CallBindingError::ImplementationContract(_) => Placement::invariant("implementation_contract", "function_call")
            .field("name", error.function().to_string()),
    }
}

/// The design-time verdict on one call: a whole-call problem, or the finding
/// at `argument` (the argument a diagnostic is ranged at).
fn call_placement(check: &CallCheck, record: &Diagnostic, argument: Option<usize>) -> Placement {
    use crate::markdown::compose::expression::call_check::ArgumentCategory;
    if let Some(error) = &check.binding_error { return binding_placement(error); }
    if let Some(problem) = &check.data_problem { return data_problem_placement(problem).field("name", check.function.clone()); }
    let base = |code, reason| Placement::token(code, reason).field("name", check.function.clone());
    match &check.problem {
        Some(CallProblem::InvalidCallback { rule, .. }) => base("expression/malformed", "invalid_callback").facts(|detail| rule.write_facts(detail)),
        Some(CallProblem::Arity { supplied, signatures }) => {
            // The runtime binder records candidate minima. A static arity
            // check lacking that evidence retains the supplied count and the
            // signatures without guessing at their syntax.
            base("expression/arguments/invalid-value", "arity").field("argument_count", *supplied as u64).field("signatures", json!(signatures))
        }
        Some(CallProblem::Ambiguous { signatures }) => base("expression/arguments/ambiguous", "ambiguous").field("signatures", json!(signatures)),
        Some(CallProblem::NoOverload { signatures }) => base("expression/arguments/invalid-type", "no_overload").field("signatures", json!(signatures)),
        Some(CallProblem::InvalidSpreadOperand { found, .. }) => Placement::token("expression/invalid-type", "invalid_spread_operand")
            .field("expected_type", "object | null").field("actual_type", found.clone()),
        None => {
            let code = if check.always_false.is_some() { "expression/arguments/invalid-value" } else { "expression/arguments/invalid-type" };
            let always_false = record.code == crate::markdown::compose::expression::ALWAYS_FALSE_CALL_CODE
                || (argument.is_some() && argument == check.always_false);
            let index = argument.or(check.always_false.filter(|_| always_false));
            let found = index.and_then(|index| check.arguments.iter().find(|candidate| candidate.index == index));
            let reason = match found.map(|found| found.category) {
                _ if always_false => "always_false",
                Some(ArgumentCategory::NullableMatch) => "nullable_match",
                Some(ArgumentCategory::Uncertain) => "uncertain",
                Some(ArgumentCategory::Unknown) => "unknown",
                Some(ArgumentCategory::Incompatible) => "incompatible",
                Some(ArgumentCategory::Compatible) | None => "uncertain",
            };
            let mut placement = base(code, reason);
            if let Some(found) = found {
                let mut entry = json!({"parameter": found.parameter, "position": found.index + 1});
                if !always_false {
                    entry["expected_type"] = found.parameter_type.clone().into();
                    entry["actual_type"] = found.argument_type.to_string().into();
                }
                placement = placement.field("arguments", json!([entry]));
            } else if let Some(index) = index {
                placement = placement.field("arguments", json!([{"position": index + 1}]));
            }
            placement
        }
    }
}

/// A passive `load_data` verdict sends the same typed facts execution sends
/// for the same contract or option.
fn data_problem_placement(problem: &crate::markdown::compose::expression::call_check::DataProblem) -> Placement {
    data_facts(&problem.error)
        .unwrap_or_else(|| Placement::invariant("data_verdict_unclassified", "data_check"))
}

fn data_placement(error: &DataError, record: &Diagnostic) -> Option<Placement> {
    match error {
        DataError::FileReference(file) => Some(file_placement(file, false, record)),
        DataError::ContractImport(file) => Some(file_placement(file, true, record)),
        DataError::ContractMismatch { .. } => {
            // One record per violation: its expected and actual types and its
            // data location are that record's evidence.
            let mut placement = data_facts(error)?;
            if let Some(expected) = &record.expected_type { placement = placement.field("expected_type", expected.clone()); }
            if let Some(actual) = &record.actual_type { placement = placement.field("actual_type", actual.clone()); }
            if let Some(violation) = &record.contract_violation {
                placement = placement.field("violation", violation.kind);
                if let Some(constraint) = &violation.constraint { placement = placement.field("constraint", constraint.clone()); }
            }
            Some(placement)
        }
        _ => data_facts(error),
    }
}

/// The typed facts of a `load_data` verdict: a token naming the native
/// variant and its operands. Only a format parser's words are quoted.
fn data_facts(error: &DataError) -> Option<Placement> {
    use crate::markdown::compose::expression::data::{InvalidOption, MalformedKind, RowShapeConflict};
    let placement = match error {
        DataError::NotAContainer { written } => Placement::token("data/invalid-type", "not_a_container").field("contract", written.clone()),
        DataError::RowShapeConflict { written, conflict } => {
            let placement = match conflict {
                RowShapeConflict::MixedRows { object, list } => Placement::token("data/ambiguous", "mixed_rows")
                    .field("object_arm", object.clone()).field("list_arm", list.clone()),
                RowShapeConflict::NotARow { element } => Placement::token("data/ambiguous", "not_a_row").field("element", element.clone()),
                RowShapeConflict::NotTabular { arm } => Placement::token("data/ambiguous", "not_tabular").field("arm", arm.clone()),
                RowShapeConflict::NoRowMode => Placement::token("data/ambiguous", "no_row_mode"),
                RowShapeConflict::HeaderlessObjectRows => Placement::token("data/ambiguous", "headerless_object_rows"),
                RowShapeConflict::NamedListRows => Placement::token("data/ambiguous", "named_list_rows"),
            };
            placement.field("contract", written.clone())
        }
        DataError::ThisImportRejected { written, name } => Placement::token("data/not-allowed", "this_import")
            .field("contract", written.clone()).field("type_name", name.clone()),
        DataError::UnsupportedFormat { identity, extension } => {
            let placement = Placement::token("data/unsupported", "unsupported_format").field("file", identity.read_set_entry());
            match extension { Some(extension) => placement.field("extension", extension.clone()), None => placement }
        }
        DataError::Malformed { identity, format, kind, message, .. } => {
            let placement = Placement::token("data/malformed", kind.token()).field("file", identity.read_set_entry())
                .field("format", data_format_token(*format));
            match kind.as_ref() {
                MalformedKind::Syntax => placement.field("parser_error", message.clone()),
                MalformedKind::NotUtf8 | MalformedKind::NotADataFormat => placement,
                MalformedKind::HeaderWidth { names, fields, line } => placement.field("names", *names as u64)
                    .field("fields", *fields as u64).field("line", *line as u64),
                MalformedKind::HeaderNames(problems) => placement.field("columns", Value::Array(problems.iter().map(|problem| {
                    let mut column = json!({"column": problem.column, "name": problem.name});
                    if let Some((earlier, key)) = &problem.collides_with {
                        column["collides_with"] = (*earlier as u64).into();
                        column["key"] = key.clone().into();
                    }
                    column
                }).collect())),
            }
        }
        DataError::ContractMismatch { identity, format, written, .. } => Placement::token("data/invalid-type", "contract_mismatch")
            .field("file", identity.read_set_entry()).field("contract", written.clone()).field("format", data_format_token(*format)),
        DataError::InvalidOptions { key, reason } => {
            let placement = Placement::token("data/invalid-option", reason.token()).field("option", *key);
            match reason {
                InvalidOption::HeaderItemType { item, found } => placement.field("item", *item as u64).field("actual_type", *found),
                InvalidOption::EmptyColumnName { item } => placement.field("item", *item as u64),
                // `name` is the checked function's, so the authored text is `value`.
                InvalidOption::RepeatedColumn { name } | InvalidOption::UnknownFormat { name } | InvalidOption::UnknownOption { name } => {
                    placement.field("value", name.clone())
                }
                InvalidOption::NotAnObject { found } => placement.field("actual_type", *found),
                InvalidOption::WrongType { expected, found } => placement.field("expected_type", *expected).field("actual_type", *found),
                InvalidOption::NotTabular { format } => placement.field("format", data_format_token(*format)),
                InvalidOption::EmptyHeader | InvalidOption::InvalidDelimiter | InvalidOption::TsvDelimiter => placement,
            }
        }
        DataError::FileReference(_) | DataError::ContractImport(_) | DataError::ContractSchema { .. } => return None,
    };
    Some(placement)
}

/// The canonical `format` option name of a data format.
fn data_format_token(format: biscuit_file::DataFormat) -> &'static str {
    use biscuit_file::DataFormat;
    match format {
        DataFormat::Toml => "toml",
        DataFormat::Yaml => "yaml",
        DataFormat::Json => "json",
        DataFormat::Json5 => "json5",
        DataFormat::Jsonl => "jsonl",
        DataFormat::Csv => "csv",
        DataFormat::Tsv => "tsv",
        DataFormat::Markdown => "markdown",
        DataFormat::Pdf => "pdf",
        DataFormat::Text => "text",
    }
}

fn file_placement(file: &FileReferenceDiagnostic, schema: bool, record: &Diagnostic) -> Placement {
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
    // As for a schema: the token names the typed failure behind the code.
    let token = match (typed_failure, file.source.as_deref()) {
        (Some(biscuit_file::ResolutionFailure::Io), _) => "unreadable",
        (_, Some(biscuit_file::FileReferenceError::InvalidUrl(_))) if code == "transclude/malformed-url" => "invalid_url",
        _ => file.kind.as_str(),
    };
    let mut placement = Placement::token(code, token).field("reference", file.reference.clone()).field("name", file.function);
    if let Some(failure) = record.reference_details.as_ref().and_then(|details| details.failure.clone()) {
        placement = placement.field("failure", failure);
    }
    if file.glob_hint().is_some() { placement = placement.field("literal_glob", true); }
    // Only a missing file's template lists where the resolver looked.
    if code == "transclude/missing-file" { placement = with_resolver_evidence(placement, record); }
    match file.source.as_deref() {
        Some(source) => file_reference_operands(placement, source),
        None => placement,
    }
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
        ConditionError::Parse { expr, failure, .. } => Placement::token("expression/malformed", "parse").syntax(failure)
            .field("expression", expr.clone()).field("via", "condition"),
        ConditionError::Eval { expr, cause, .. } => expression_placement(cause, record)?.field("expression", expr.clone()).field("via", "condition"),
    })
}

fn collection_placement(error: &CollectionError, record: &Diagnostic) -> Option<Placement> {
    Some(match error {
        CollectionError::Malformed { failure, .. } => Placement::token("directive/malformed", "malformed_region").failure(failure),
        CollectionError::UntypedSource { kind, reference, .. } => Placement::token("collection/untyped-source", "untyped_source").field("directive", kind.opener()).field("reference", reference.clone()),
        CollectionError::InvalidSource { kind, reference, actual_type, declared, .. } => Placement::token("collection/not-iterable", "invalid_source")
            .field("directive", kind.opener()).field("reference", reference.clone())
            .field("actual_type", actual_type.clone()).field("declared", *declared),
        CollectionError::InvalidCallback { rule, .. } => Placement::token("expression/malformed", "invalid_callback").facts(|detail| rule.write_facts(detail)),
        CollectionError::PatternMismatch { mismatch, .. } => {
            let mut placement = Placement::token("collection/invalid-type", "pattern_mismatch")
                .field("failure", mismatch.token()).field("role", mismatch.role);
            if let Some(field) = &mismatch.field { placement = placement.field("field", field.clone()); }
            if let Some(entry) = &mismatch.entry_type { placement = placement.field("entry_type", entry.clone()); }
            placement
        }
        CollectionError::InvalidSortKey { found, earlier, .. } => {
            let placement = Placement::token("directive/invalid-option", if earlier.is_some() { "mixed_sort_keys" } else { "invalid_sort_key" })
                .field("option", "sort").field("actual_type", found.clone());
            match earlier { Some(earlier) => placement.field("expected_type", *earlier), None => placement }
        }
        CollectionError::CallbackFailed { cause, .. } => expression_placement(cause, record)?,
        CollectionError::Budget { error, .. } => iteration_placement(error),
    })
}

fn transclusion_placement(error: &TransclusionError, record: &Diagnostic) -> Option<Placement> {
    Some(match error.without_site() {
        TransclusionError::Located { .. } => unreachable!("without_site removes location wrappers"),
        TransclusionError::ParseDirective { failure, .. } => Placement::token("directive/malformed", "parse_directive").failure(failure),
        TransclusionError::SectionShape { key, .. } => Placement::token("parameters/invalid-type", "section_shape").field("property", *key).field("expected_type", "string | string[]").field("via", "frontmatter"),
        TransclusionError::InvalidReference { reference, directive_kind, .. } => Placement::token("transclude/malformed-path", "invalid_reference")
            .field("reference", reference.clone()).field("directive", directive_kind.as_str()),
        TransclusionError::UnsupportedReferenceType { reference } => Placement::token("transclude/malformed-path", "unsupported_reference_type").field("reference", reference.clone()),
        TransclusionError::PendingSectionTarget { section, dependency } => Placement::token("transclude/not-ready", "pending_section_target").field("property", *section).field("name", dependency.clone()),
        TransclusionError::MissingSourceContext { reference, .. } => Placement::token("transclude/not-ready", "missing_source_context").field("reference", reference.clone()),
        TransclusionError::UnsupportedFileType { path } => {
            let placement = Placement::token("transclude/invalid-option", "unsupported_file_type").field("file", biscuit_file::to_forward_slash_string(path));
            // A section key's remedy names the key and offers inline text;
            // a file that is not UTF-8 cannot be offered `::code`.
            let placement = match error.inclusion_site().and_then(|site| site.construct()).filter(|construct| construct.section_key().is_some()) {
                Some(construct) => placement.field("construct", construct.token()),
                None => placement,
            };
            if crate::markdown::compose::transclusion::is_binary(path) { placement.field("binary", true) } else { placement }
        }
        TransclusionError::NonTextCodeSource { path } => Placement::token("transclude/invalid-option", "non_text_code_source").field("file", biscuit_file::to_forward_slash_string(path)),
        // Each file once, in inclusion order; the lines stay in the trail.
        TransclusionError::CycleDetected { chain } => Placement::token("transclude/cycle", "cycle_detected")
            .field("chain", json!(crate::user_events::document_reference::cycle_chain(chain.iter().map(|(path, _)| path.as_path())))),
        TransclusionError::MaxDepthExceeded { max_depth } => Placement::token("expression/runaway", "transclusion_depth").field("limit", *max_depth as u64),
        TransclusionError::ConditionEval { expr, cause, .. } => expression_placement(cause, record)?.field("expression", expr.clone()).field("via", "condition"),
        TransclusionError::ConditionParse { expr, failure, .. } => Placement::token("expression/malformed", "parse").syntax(failure)
            .field("expression", expr.clone()).field("via", "condition"),
        TransclusionError::Relevel(_) => Placement::token("heading/invalid-value", "relevel_failed"),
        TransclusionError::UrlExecutionDisabled { url } => Placement::token("transclude/not-approved/non-interactive", "url_execution_disabled").field("reference", url.clone()),
        TransclusionError::RemoteFetchFailed { url, reason, cause, .. } => {
            remote_cause(Placement::token("transclude/not-readable", "remote_fetch_failed").field("reference", url.clone()), *cause, reason)
        }
        TransclusionError::RemoteNeedsApproval { url, host } => Placement::token("transclude/not-approved/non-interactive", "remote_needs_approval")
            .field("reference", url.clone()).field("host", host.clone()).field("permission", "network"),
        TransclusionError::InvalidFrontmatterAssignment { raw, reason, .. } => {
            use crate::markdown::compose::transclusion::AssignmentProblem;
            let placement = match reason {
                AssignmentProblem::NotJson5 { parser_message } => Placement::token("transclude/invalid-option", "assignment_not_json5")
                    .field("parser_message", parser_message.clone()),
                AssignmentProblem::NotAnObject => Placement::token("transclude/invalid-option", "assignment_not_object"),
            };
            placement.field("option", "set").field("value", raw.clone())
        }
        TransclusionError::InvalidReassignedFrontmatterProperty { name, .. } => Placement::token("transclude/conflict", "reassigned_property").field("property", name.clone()),
        TransclusionError::Io(source) => match error.target_not_found_details() {
            Some(missing) => {
                let supplier = error.inclusion_site().and_then(|site| site.supplier()).or(missing.supplier.as_ref());
                let mut placement = Placement::token("transclude/missing-file", "target_not_found")
                    .field("reference", missing.reference.clone()).field("construct", missing.construct_or_file().token());
                if biscuit_file::ResolutionFailure::NoMatch.glob_hint(&missing.reference).is_some() { placement = placement.field("literal_glob", true); }
                if let Some(supplier) = supplier {
                    let supplier = supplier.facts();
                    placement = placement.field("supplier", supplier.site.as_str()).facts(|detail| supplier.write_operands(detail));
                }
                with_resolver_evidence(placement, record)
            }
            None => Placement::token("transclude/not-readable", "io").field("os_error", source.to_string()),
        },
        TransclusionError::FileReference(source) => with_reference_facts(reference_failure_placement(source), record),
        // The URL and JSON parsers' own words are the quotations.
        TransclusionError::UrlParse(source) => Placement::token("transclude/malformed-url", "url_parse").field("parser_message", source.to_string()),
        TransclusionError::Json(source) => Placement::token("transclude/invalid-option", "json_option").field("parser_message", source.to_string()),
    })
}

fn toc_placement(error: &TocLinkingError) -> Placement {
    let placement = match error {
        TocLinkingError::ParseDirective { failure, .. } => Placement::token("directive/malformed", "parse_directive").failure(failure),
        TocLinkingError::InvalidCleanupService { service, .. } => Placement::token("directive/invalid-option", "invalid_cleanup_service")
            .field("option", "cleanup").field("value", service.clone()),
        TocLinkingError::InvalidLevel { level, .. } => Placement::token("directive/invalid-option", "invalid_level").field("option", "level").field("value", level.clone()),
        // The glob compiler's words are external to Darkmatter.
        TocLinkingError::InvalidGlob { pattern, message, .. } => Placement::token("directive/invalid-option", "invalid_glob")
            .field("option", "filter").field("value", pattern.clone()).field("parser_message", message.to_string()),
        TocLinkingError::Unresolved { targets, failure, glob_hint, .. } => {
            let placement = Placement::token(failure.map_or("transclude/missing-file", resolution_code), "unresolved_target").field("targets", json!(targets));
            let placement = match failure { Some(failure) => placement.field("failure", crate::markdown::errors::resolution_failure_name(*failure)), None => placement };
            if glob_hint.is_some() { placement.field("literal_glob", true) } else { placement }
        }
        TocLinkingError::Io(source) => Placement::token("transclude/not-readable", "io").field("os_error", source.to_string()),
    };
    placement.field("directive", "toc-linking")
}

fn file_links_placement(error: &FileLinksError) -> Placement {
    let placement = match error {
        FileLinksError::ParseDirective { failure, .. } => Placement::token("directive/malformed", "parse_directive").failure(failure),
        FileLinksError::InvalidDepth { value, .. } => Placement::token("directive/invalid-option", "invalid_depth").field("option", "depth").field("value", value.clone()),
        FileLinksError::MissingSourceContext { .. } => Placement::token("transclude/not-ready", "missing_source_context"),
        FileLinksError::TargetNotFound { path, .. } => Placement::token("transclude/missing-file", "target_not_found").field("reference", path.clone()),
        FileLinksError::TargetNotDirectory { path, .. } => Placement::token("directive/invalid-option", "not_a_directory").field("option", "dir").field("reference", path.clone()),
        FileLinksError::GlobReference { source, .. } => glob_placement(source, true).field("option", "glob"),
        FileLinksError::Unreadable { path, source, .. } => Placement::token("transclude/not-readable", "unreadable")
            .field("file", biscuit_file::to_forward_slash_string(path)).field("os_error", source.to_string()),
        FileLinksError::Io(source) => Placement::token("transclude/not-readable", "io").field("os_error", source.to_string()),
    };
    placement.field("directive", "file-links")
}

/// Keep the typed evaluation verdict while lenient discovery is still placing
/// the warning in the authored document. No template can finish before placement.
pub(crate) fn defer_expression(warning: &ComposeWarning, error: &ExpressionError, expression: &str) {
    let record = super::unlocated(warning.code.as_deref().unwrap_or(super::UNCODED_WARNING_CODE), crate::findings::Severity::Warning, warning.message.clone());
    let Some(mut placement) = expression_placement(error, &record) else { return; };
    // A cause outside the expression families (a refused remote read) keeps its own template's facts.
    if crate::user_events::document::declares_detail(placement.code, "expression") {
        placement = placement.field("expression", expression.to_string());
    }
    let mut facts = crate::user_events::EventFacts::new(
        placement.code.parse().expect("registered expression classification"), placement.detail,
        crate::user_events::EventSeverity::Warn, chrono::Utc::now(),
    ).expect("typed expression detail serializes");
    facts.origin = Some(crate::user_events::EventOrigin::Author);
    facts.disposition = Some(crate::user_events::EventDisposition::Correctable);
    warning.event.defer(facts);
}

/// Seed a call advisory's typed verdict before its warning is placed: the
/// finding's code and its argument select the reason.
pub(crate) fn defer_call(warning: &ComposeWarning, check: &CallCheck, finding: &crate::markdown::compose::expression::ExpressionDiagnostic) {
    let record = super::unlocated(finding.code, crate::findings::Severity::Warning, warning.message.clone());
    let placement = call_placement(check, &record, finding.argument);
    let mut facts = crate::user_events::EventFacts::new(
        placement.code.parse().expect("registered call classification"), placement.detail,
        crate::user_events::EventSeverity::Warn, chrono::Utc::now(),
    ).expect("typed call detail serializes");
    facts.origin = Some(crate::user_events::EventOrigin::Author);
    facts.disposition = Some(crate::user_events::EventDisposition::Correctable);
    warning.event.defer(facts);
}

/// Seed the typed verdict of an unknown `ctx` variable: the variable as
/// written and the catalog's nearest variable, when one is close.
pub(crate) fn defer_unknown_context_variable(warning: &ComposeWarning, written: &str, suggestion: Option<&str>) {
    let mut placement = Placement::token("expression/unknown", "unknown_context_variable").field("name", written);
    if let Some(suggestion) = suggestion { placement = placement.field("suggestion", suggestion); }
    let mut facts = crate::user_events::EventFacts::new(
        placement.code.parse().expect("registered expression classification"), placement.detail,
        crate::user_events::EventSeverity::Warn, chrono::Utc::now(),
    ).expect("typed expression detail serializes");
    facts.origin = Some(crate::user_events::EventOrigin::Author);
    facts.disposition = Some(crate::user_events::EventDisposition::Correctable);
    warning.event.defer(facts);
}

/// A transcluded heading re-leveled past H6 and written as bold text keeps
/// its typed facts on the warning until the warning is placed.
pub(crate) fn defer_heading_overflow(warning: &ComposeWarning, title: &str, would_become: u8) {
    let detail = json!({"reason": "transclusion_overflow", "name": title.trim(), "would_become": would_become});
    let mut facts = crate::user_events::EventFacts::new(
        "heading/invalid-value".parse().expect("registered heading classification"), detail,
        crate::user_events::EventSeverity::Warn, chrono::Utc::now(),
    ).expect("typed heading detail serializes");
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
    } else if let Some(placement) = expression_warning_placement(warning, code) {
        placement
    } else if let Some(placement) = reference_warning_placement(warning) {
        placement
    } else if let Some(placement) = document_warning_placement(warning) {
        placement
    } else { Placement::new(code, reason) };
    if !code.starts_with("expression/") {
        if let Some(expected) = &record.expected_type { placement = placement.field("expected_type", expected.clone()); }
        if let Some(actual) = &record.actual_type { placement = placement.field("actual_type", actual.clone()); }
    }
    let occurrence = warning.event.get_or_init(|| {
        let mut placed = record.clone();
        placed.event = Default::default();
        placement.apply(&mut placed, true);
        placed.event.occurrence().expect("typed warning placement").clone()
    });
    record.event = occurrence.clone().into();
}

/// A style or heading warning whose producer seeded no typed facts and kept
/// no failure record: only the verdict its code proves.
fn document_warning_placement(warning: &ComposeWarning) -> Option<Placement> {
    use crate::markdown::compose::policy;
    Some(match warning.code.as_deref()? {
        policy::STYLE_UNKNOWN_KEY_CODE => Placement::token("style/unknown", "unknown_key"),
        policy::STYLE_DEPRECATED_CODE => Placement::token("style/deprecated", "deprecated_key"),
        super::TRANSCLUSION_HEADING_OVERFLOW_CODE => Placement::token("heading/invalid-value", "transclusion_overflow"),
        super::NORMALIZATION_LEVEL_OVERFLOW_CODE => Placement::token("heading/invalid-value", "level_overflow"),
        _ => return None,
    })
}

/// A `::file` assignment or link-title warning whose producer seeded no typed
/// facts and kept no failure record: only the verdict its code proves.
fn reference_warning_placement(warning: &ComposeWarning) -> Option<Placement> {
    use crate::markdown::compose::policy;
    Some(match warning.code.as_deref()? {
        policy::INVALID_FRONTMATTER_ASSIGNMENT_CODE => Placement::token("transclude/invalid-option", "invalid_assignment").field("option", "set"),
        policy::REASSIGNED_FRONTMATTER_PROPERTY_CODE => Placement::token("transclude/conflict", "reassigned_property"),
        policy::LINK_MALFORMED_TITLE_CODE => Placement::token("link/malformed", "malformed_title"),
        policy::LINK_LEGACY_TITLE_CODE => Placement::token("link/deprecated", "legacy_title"),
        _ => return None,
    })
}

/// An expression warning whose producer seeded no typed facts keeps only
/// the verdict its code proves, never the warning's sentence.
fn expression_warning_placement(warning: &ComposeWarning, code: &'static str) -> Option<Placement> {
    use crate::markdown::compose::context::report::WarningSubject;
    Some(match warning.code.as_deref()? {
        ComposeWarning::EXPRESSION_PARSE_FAILURE_CODE => Placement::token(code, "parse"),
        ComposeWarning::EXPRESSION_EVALUATION_FAILURE_CODE => Placement::token(code, "evaluation_failed"),
        ComposeWarning::UNKNOWN_CONTEXT_VARIABLE_CODE => {
            let placement = Placement::token(code, "unknown_context_variable");
            match warning.identity.as_ref().map(|identity| &identity.subject) {
                Some(WarningSubject::Root { name, .. }) => placement.field("name", name.clone()),
                _ => placement,
            }
        }
        crate::markdown::compose::expression::UNCERTAIN_CALL_CODE => Placement::token(code, "uncertain"),
        crate::markdown::compose::expression::ALWAYS_FALSE_CALL_CODE => Placement::token(code, "always_false"),
        _ => return None,
    })
}

/// The style check's warning at the location its caller has already placed.
pub fn style_warning(record: &mut Diagnostic, diagnostic: &crate::style::StyleDiagnostic, certain: bool) {
    use crate::style::{StyleSourceKind, StyleWarningKind};
    let mut placement = match &diagnostic.warning.kind {
        StyleWarningKind::UnknownKey => Placement::token("style/unknown", "unknown_key"),
        StyleWarningKind::Deprecated { replacement } => Placement::token("style/deprecated", "deprecated_key").field("suggestions", json!([replacement])),
        StyleWarningKind::KnownButInactive { .. } => return,
    }.field("property", diagnostic.warning.path.clone()).field("via", match diagnostic.origin.kind {
        StyleSourceKind::Document => "frontmatter", StyleSourceKind::File => "file", StyleSourceKind::Setters => "setter",
    });
    if let Some(suggestion) = &diagnostic.warning.suggestion { placement = placement.field("suggestions", json!([suggestion])); }
    if diagnostic.origin.kind == StyleSourceKind::Setters {
        placement = placement.field("argument", diagnostic.origin.source.clone());
        crate::user_events::document::attach_with_origin(record, placement.code, placement.detail, certain,
            Some(crate::user_events::EventOrigin::Caller));
    } else { placement.apply(record, certain); }
}

/// A style verdict at the location its caller has already placed: a schema
/// problem keeps its validator's token, and a style rule its typed kind.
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
        _ => { Placement::invariant("style_verdict_unclassified", "style_validation").field("name", problem.code).apply(record, certain); return; }
    };
    let property = if problem.path.is_empty() { "style".to_owned() } else { format!("style.{}", problem.path) };
    let mut placement = match problem.code {
        // A style value checked against its schema keeps the validator's
        // verdict as a typed token and its wording as a quotation.
        simplified_schema::SCHEMA_TYPE_MISMATCH_CODE => Placement::token(code, "type_mismatch").field("validator_message", problem.message.clone()),
        simplified_schema::SCHEMA_CONSTRAINT_CODE => match &problem.kind {
            crate::style::StyleProblemKind::Keyword(fault) => Placement::token(code, "constraint_violation")
                .field("keyword", crate::user_events::document_schema::keyword_facts(fault)),
            _ => Placement::token(code, "constraint_violation").field("validator_message", problem.message.clone()),
        },
        simplified_schema::SCHEMA_KIND_CHECK_CODE => Placement::token(code, "kind_check"),
        simplified_schema::SCHEMA_MISSING_REQUIRED_CODE => Placement::token(code, "missing_required"),
        simplified_schema::SCHEMA_UNKNOWN_KEY_CODE => Placement::token(code, "unknown_key"),
        simplified_schema::SCHEMA_NEAR_MISS_KEY_CODE => Placement::token(code, "near_miss_key"),
        simplified_schema::SCHEMA_REMOVED_KEY_CODE => Placement::token(code, "removed_key"),
        simplified_schema::SCHEMA_INVALID_FILE_REFERENCE_CODE => Placement::token(code, "invalid_file_reference"),
        _ => style_kind_placement(code, problem),
    }.field("property", property);
    if let Some(suggestion) = &problem.suggestion {
        placement = placement.field("suggestions", serde_json::json!([suggestion]));
    }
    if let Some(origin) = &problem.origin {
        if origin.kind == crate::style::StyleSourceKind::Setters {
            // A style verdict's own `value` is the value refused, so the
            // setter argument is named apart from it.
            placement = placement.field(if code.starts_with("style/") { "argument" } else { "value" }, origin.source.clone()).field("via", "caller");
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

/// A style verdict's typed token and operands. A verdict that kept no typed
/// kind names the token its code proves.
fn style_kind_placement(code: &'static str, problem: &crate::style::StyleProblem) -> Placement {
    use crate::style::StyleProblemKind as K;
    use simplified_schema::SetterValueError;
    match &problem.kind {
        K::NotAMapping { found } => Placement::token(code, "not_a_mapping").field("actual_type", *found),
        K::RootNotAMapping { found } => Placement::token(code, "root_not_a_mapping").field("actual_type", *found),
        K::SpellingConflict { first, second } => Placement::token(code, "spelling_conflict").field("first", first.clone()).field("second", second.clone()),
        K::WidthConflict => Placement::token(code, "width_conflict"),
        K::EmptyFile => Placement::token(code, "empty_file"),
        K::UnknownKey { suggestion } => {
            let placement = Placement::token(code, "unknown_key");
            match suggestion { Some(suggestion) => placement.field("suggestions", json!([suggestion])), None => placement }
        }
        K::DeprecatedKey { replacement } => Placement::token(code, "deprecated_key").field("suggestions", json!([replacement])),
        K::InvalidValue { reason, value, expected_type, actual_type, rule, allowed } => {
            let mut placement = Placement::token(code, reason);
            for (key, fact) in [("value", value), ("expected_type", expected_type), ("actual_type", actual_type)] {
                if let Some(fact) = fact { placement = placement.field(key, fact.clone()); }
            }
            if let Some(rule) = rule { placement = placement.field("rule", *rule); }
            if !allowed.is_empty() { placement = placement.field("allowed", json!(allowed)); }
            placement
        }
        K::Undecodable { parser_message } => Placement::token(code, "undecodable").field("parser_message", parser_message.clone()),
        K::SetterNotStyle { found } => Placement::token(code, "setter_not_style").field("name", found.clone()),
        K::SetterOpenObject { open } => Placement::token(code, "setter_open_object").field("name", format!("style.{open}")),
        K::SetterValue(SetterValueError::DuplicateKey { key }) => Placement::token(code, "duplicate_key").field("key", key.clone()),
        K::SetterValue(SetterValueError::Number { message }) => Placement::token(code, "invalid_number").field("parser_message", message.clone()),
        K::Verdict => Placement::token(code, match code {
            "style/unknown" => "unknown_key",
            "style/deprecated" => "deprecated_key",
            "style/conflict" => "spelling_conflict",
            "style/empty" => "empty_file",
            "style/invalid-type" => "root_not_a_mapping",
            _ => "invalid_value",
        }),
        K::Keyword(fault) => Placement::token(code, "constraint_violation").field("keyword", crate::user_events::document_schema::keyword_facts(fault)),
    }
}

fn reference_placement(error: &crate::markdown::reference::ReferenceError, record: &Diagnostic) -> Option<Placement> {
    use crate::markdown::reference::ReferenceError;
    Some(match error {
        ReferenceError::ParseDirective { directive_text, failure, .. } => Placement::token("directive/malformed", "parse_directive")
            .field("text", directive_text.to_string()).failure(failure),
        ReferenceError::SectionShape { key, supplier, .. } => Placement::token("parameters/invalid-type", "section_shape").field("property", *key)
            .field("expected_type", "string | string[]").field("via", supplier.as_ref().map_or("frontmatter", |supplier| supplier.site().as_str())),
        ReferenceError::MissingSourceContext { reference, .. } => Placement::token("transclude/not-ready", "missing_source_context").field("reference", reference.clone()),
        ReferenceError::FileReference(source) => with_reference_facts(reference_failure_placement(source), record),
        ReferenceError::Io(source) => Placement::token(if source.kind() == std::io::ErrorKind::NotFound { "transclude/missing-file" } else { "transclude/not-readable" }, "io")
            .field("os_error", source.to_string()),
        ReferenceError::Url(source) => Placement::token("transclude/malformed-url", "url_parse").field("parser_message", source.to_string()),
        ReferenceError::Compose(source) => markdown_placement(super::innermost(source), record)?,
        ReferenceError::DirectiveFailure(source) => transclusion_placement(source, record)?,
        ReferenceError::Validation(_) | ReferenceError::ReferenceGraphMismatch(_) => return None,
    })
}

fn glob_placement(error: &biscuit_file::GlobReferenceError, directive: bool) -> Placement {
    use biscuit_file::GlobReferenceError;
    if let GlobReferenceError::Io { path, source } = error {
        return Placement::token("transclude/not-readable", "io")
            .field("file", biscuit_file::to_forward_slash_string(path)).field("os_error", source.to_string());
    }
    let placement = glob_refusal_placement(error);
    if directive { return placement; }
    // A function's glob argument is refused with the same token and facts,
    // under the expression code that corresponds to the directive one.
    let code = if placement.code == "directive/invalid-option" { "expression/arguments/invalid-value" } else { "expression/not-allowed" };
    Placement { code, ..placement }
}

/// A glob reference refused before any search, as a directive reports it: a
/// token naming the native variant, the pattern as written, and the glob
/// compiler's words.
fn glob_refusal_placement(error: &biscuit_file::GlobReferenceError) -> Placement {
    use biscuit_file::GlobReferenceError;
    let placement = match error {
        GlobReferenceError::InvalidGlob { message, .. } => Placement::token("directive/invalid-option", "invalid_glob")
            .field("parser_message", message.clone()),
        GlobReferenceError::MalformedPrefix { .. } => Placement::token("directive/invalid-option", "malformed_prefix"),
        GlobReferenceError::NoPositivePattern => Placement::token("directive/invalid-option", "no_positive_pattern"),
        GlobReferenceError::RejectedPrefix { .. } => Placement::token("directive/not-allowed", "rejected_prefix"),
        GlobReferenceError::RelativeTreeEscape { base_dir, .. } => Placement::token("directive/not-allowed", "relative_tree_escape")
            .field("base_dir", biscuit_file::to_forward_slash_string(base_dir)),
        GlobReferenceError::OutsideRepository { sigil, .. } => Placement::token("directive/not-allowed", "outside_repository").field("value", sigil.to_string()),
        GlobReferenceError::Unresolvable { .. } => Placement::token("directive/not-allowed", "unresolvable"),
        GlobReferenceError::InvalidContext(_) => Placement::token("directive/not-allowed", "invalid_context"),
        GlobReferenceError::Io { .. } => unreachable!("an unreadable search path is a transclusion failure"),
    };
    match error {
        GlobReferenceError::InvalidGlob { pattern, .. } | GlobReferenceError::MalformedPrefix { pattern, .. }
        | GlobReferenceError::RejectedPrefix { pattern, .. } | GlobReferenceError::RelativeTreeEscape { pattern, .. }
        | GlobReferenceError::OutsideRepository { pattern, .. } | GlobReferenceError::Unresolvable { pattern, .. } => {
            placement.field("reference", pattern.clone())
        }
        GlobReferenceError::NoPositivePattern | GlobReferenceError::InvalidContext(_) | GlobReferenceError::Io { .. } => placement,
    }
}

fn reference_failure_placement(error: &biscuit_file::FileReferenceError) -> Placement {
    let code = match error {
        biscuit_file::FileReferenceError::RemoteNotLocal(_) => "transclude/not-approved/non-interactive",
        biscuit_file::FileReferenceError::InvalidUrl(_) => "transclude/malformed-url",
        biscuit_file::FileReferenceError::Io { source, .. } if source.kind() == std::io::ErrorKind::NotFound => "transclude/missing-file",
        _ => resolution_code(error.resolution_failure()),
    };
    file_reference_operands(Placement::token(code, file_reference_token(error)), error)
}

/// A file-reference error's variant as a `reason` token.
pub(crate) fn file_reference_token(error: &biscuit_file::FileReferenceError) -> &'static str {
    use biscuit_file::FileReferenceError as E;
    match error {
        E::InvalidSyntax(_) => "invalid_syntax",
        E::UnsupportedScheme { .. } => "unsupported_scheme",
        E::ForeignAbsolutePath { .. } => "foreign_absolute_path",
        E::MissingEnvironmentVariable { .. } => "missing_environment_variable",
        E::CurrentDirectory(_) => "current_directory",
        E::Git(_) => "git",
        E::BareRepository => "bare_repository",
        E::VaultNotConfigured => "vault_not_configured",
        E::UnsupportedUserHome(_) => "unsupported_user_home",
        E::MissingHomeContext => "missing_home_context",
        E::OutsideRepository { .. } => "outside_repository",
        E::RepositoryEscape { .. } => "repository_escape",
        E::BoundaryEscape { .. } => "boundary_escape",
        E::RepositoryRootNotContainingSource { .. } => "repository_root_not_containing_source",
        E::CwdOutsideBaseDir { .. } => "cwd_outside_base_dir",
        E::ResolutionUnavailable { .. } => "resolution_unavailable",
        E::RelativeContextDirectory { .. } => "relative_context_directory",
        E::BaseDirNotRepositoryRoot { .. } => "base_dir_not_repository_root",
        E::RelativeTreeEscape { .. } => "relative_tree_escape",
        E::RelativePath { .. } => "relative_path",
        E::Io { .. } => "io",
        E::RemoteNotLocal(_) => "remote_not_local",
        E::InvalidUrl(_) => "invalid_url",
    }
}

/// The typed operands a file-reference error carries. Only the operating
/// system's and the URL parser's own words are quoted.
fn file_reference_operands(placement: Placement, error: &biscuit_file::FileReferenceError) -> Placement {
    use biscuit_file::FileReferenceError as E;
    match error {
        E::MissingEnvironmentVariable { name } => placement.field("variable", name.clone()),
        E::UnsupportedScheme { scheme, reference } => placement.field("scheme", scheme.clone()).field("reference", reference.clone()),
        E::RepositoryEscape { reference, .. } | E::BoundaryEscape { reference, .. } | E::ResolutionUnavailable { reference }
        | E::RelativeTreeEscape { reference, .. } => placement.field("reference", reference.clone()),
        E::Io { source, .. } | E::CurrentDirectory(source) => placement.field("os_error", source.to_string()),
        E::InvalidUrl(message) => placement.field("parser_message", message.clone()),
        _ => placement,
    }
}

/// `placement` with the reference, its construct, and the resolver's class of
/// failure the record's builder found, each where the selected template
/// declares it and the native error did not already supply it; a missing
/// file also gains its resolver evidence.
fn with_reference_facts(mut placement: Placement, record: &Diagnostic) -> Placement {
    let Some(details) = &record.reference_details else { return placement };
    for (key, value) in [("reference", &details.reference), ("construct", &details.construct), ("failure", &details.failure)] {
        if let Some(value) = value && placement.detail.get(key).is_none()
            && crate::user_events::document::declares_detail(placement.code, key)
        {
            placement = placement.field(key, value.clone());
        }
    }
    if placement.code == "transclude/missing-file" { placement = with_resolver_evidence(placement, record); }
    placement
}

/// `placement` with the resolver evidence the record's builder already
/// gathered: the base directory, the resolved path or every searched
/// location, and nearby files, each in the resolver's order.
fn with_resolver_evidence(mut placement: Placement, record: &Diagnostic) -> Placement {
    let Some(details) = &record.reference_details else { return placement };
    if let Some(base) = &details.base { placement = placement.field("base", base.clone()); }
    if let Some(resolved) = &details.resolved { placement = placement.field("resolved", resolved.clone()); }
    if let Some(searched) = &details.searched { placement = placement.field("searched", json!(searched)); }
    if let Some(suggestions) = &details.suggestions { placement = placement.field("suggestions", json!(suggestions)); }
    placement
}
