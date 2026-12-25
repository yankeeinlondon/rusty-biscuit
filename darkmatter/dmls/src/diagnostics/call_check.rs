//! Argument-type diagnostics for function calls: Darkmatter's shared call
//! diagnostics ([`expression_call_diagnostics`](darkmatter::markdown::compose::expression::expression_call_diagnostics)) shown in the editor.
//!
//! Darkmatter decides every code, severity, message, and expected/actual
//! type ([`ExpressionDiagnostic`]); this module only ranges a record and maps
//! its severity to the protocol's. It holds no conversion, union, category,
//! or severity rule of its own, so the editor's errors are exactly the calls
//! composition rejects, reported with the same fields. The expected and
//! actual types travel in the LSP diagnostic's `data` as
//! `{"expected_type": …, "actual_type": …}`, `null` when unavailable.
//!
//! An object spread whose operand is provably neither an object nor `null`
//! arrives the same way, as a check Darkmatter names
//! [`SPREAD_CHECK_NAME`](darkmatter::markdown::compose::expression::SPREAD_CHECK_NAME)
//! under its own code, ranged at the operand.
//!
//! The same entry point ([`call_diagnostics`]) carries Darkmatter's
//! undeclared-member warnings ([`expression_member_findings`]) for every
//! branch and callback body of the expression, whatever
//! `expressions.strict` says; their `data` types are `null`, with passive
//! user-event facts alongside them. Lifecycle
//! stacks ([`stack_call_diagnostics`], [`check_diagnostics`]) get call
//! findings only, and frontmatter `$( … )` ternary pieces
//! ([`member_diagnostics`]) member findings only, as in composition.
//!
//! Every site, lifecycle stacks and ternary pieces included, also gets the
//! unknown-`current`-member errors of [`current_member_diagnostics`]: a
//! dotted `current` read the selected catalog has no member for fails
//! wherever composition evaluates it.
//!
//! Every site's [`TypeScope`] is built over the declaration-only layer
//! ([`DeclaredTypes::for_schema`]) of the document's effective schema, or of
//! its document template while the schema's slots are unresolved and no
//! snapshot is served ([`DeclaredTypes::for_template`]): a
//! frontmatter value is a runtime value (setters, caller inputs, and
//! interpolation can replace it), so it never narrows a design-time type.
//! The one fact the slot worker's current observation adds is a list's
//! declaration ([`PropertyView::list_facts`](crate::slot_jobs::PropertyView::list_facts)):
//! it types an uncontracted literal read of a list by what its declaration
//! guarantees, never by observed data, so a closed row proves a misspelled
//! member. A missing, refused, pending, or stale observation adds nothing.
//! Guards narrow it through the library alone: body `::block when`
//! conditions through `BodyGuards`, and lifecycle `when` items through
//! [`darkmatter::lifecycle::lifecycle_call_checks`].

use darkmatter::markdown::compose::expression::{
    CallCheck, DeclaredTypes, ExpressionDiagnostic, Severity, SpannedExpr, TypeScope,
    expression_member_findings, incomplete_host_calls, unknown_current_member_diagnostics, check_expression_calls,
};
use lsp_types::{Diagnostic, DiagnosticSeverity, NumberOrString, Range};

use crate::providers::DocumentContext;

/// One shared call finding, ranged in the checked expression's text.
pub(crate) struct CallDiagnostic {
    diagnostic: ExpressionDiagnostic,
    undefined: Option<darkmatter::user_events::interpolation::UndefinedValue>,
    check: Option<CallCheck>,
    current_member: Option<String>,
    /// The `(property, event)` of the lifecycle action whose outer verb this
    /// check binds ([`Self::of_action`]).
    action: Option<(String, String)>,
}

impl CallDiagnostic {
    /// This finding as the check of a lifecycle action's outer verb, written
    /// as a call at `property` in `event`'s stack: a rejection is classified
    /// as the hosts classify it, with the action's facts
    /// ([`darkmatter::lifecycle::classify_outer_verb_rejection`]).
    pub(crate) fn of_action(mut self, property: String, event: String) -> Self {
        self.action = Some((property, event));
        self
    }

    /// The check this finding reports, when it reports one.
    pub(crate) fn check(&self) -> Option<&CallCheck> {
        self.check.as_ref()
    }
}

impl std::ops::Deref for CallDiagnostic {
    type Target = ExpressionDiagnostic;
    fn deref(&self) -> &Self::Target { &self.diagnostic }
}

impl From<ExpressionDiagnostic> for CallDiagnostic {
    fn from(diagnostic: ExpressionDiagnostic) -> Self { Self { diagnostic, undefined: None, check: None, current_member: None, action: None } }
}

/// The protocol severity of a library severity.
pub(crate) fn lsp_severity(severity: Severity) -> DiagnosticSeverity {
    match severity {
        Severity::Error => DiagnosticSeverity::ERROR,
        Severity::Warning => DiagnosticSeverity::WARNING,
        Severity::Info => DiagnosticSeverity::INFORMATION,
    }
}

/// `found` as a protocol diagnostic at `range`, under `source`.
pub(crate) fn lsp_diagnostic(
    ctx: &DocumentContext,
    range: Range,
    source: &str,
    found: CallDiagnostic,
    site: darkmatter::user_events::interpolation::ValueSite,
) -> Diagnostic {
    let CallDiagnostic { diagnostic: found, undefined, check, current_member, action } = found;
    let rejected = found.severity == Severity::Error;
    let argument = found.argument;
    let record = Diagnostic {
        range,
        severity: Some(lsp_severity(found.severity)),
        code: Some(NumberOrString::String(found.code.to_string())),
        source: Some(source.to_string()),
        message: found.message,
        data: Some(serde_json::json!({
            "expected_type": found.expected_type,
            "actual_type": found.actual_type,
        })),
        ..Default::default()
    };
    match undefined {
        Some(mut detail) => {
            detail.site = site;
            super::user_events::attach(ctx, range, record, detail)
        }
        None => match (check, current_member) {
            (Some(check), _) => super::document_events::project(ctx, record, |finding| match &action {
                Some((property, event)) if rejected => {
                    darkmatter::lifecycle::classify_outer_verb_rejection(finding, &check, argument, property, event);
                }
                _ => darkmatter::markdown::compose::report_diagnostics::document_events::call(finding, &check, argument, false),
            }),
            (_, Some(name)) => {
                let error = darkmatter::markdown::compose::expression::ExpressionError::ReservedRootPathUnknown {
                    root: darkmatter::markdown::schemas::catalog::CURRENT_ROOT, path: name,
                };
                super::document_events::project(ctx, record, |finding| {
                    darkmatter::markdown::compose::report_diagnostics::document_events::expression(finding, &error, false);
                })
            }
            _ => record,
        },
    }
}

/// The declaration-only type layer of `ctx`'s served schema: every layer of
/// the bundle's effective schema (fresh or last-good,
/// [`DeclaredTypes::for_schema`]), else the document template of a schema
/// whose slots are unresolved ([`DeclaredTypes::for_template`]); without
/// either every variable is `unknown`. A current observation's list
/// declaration facts type the list reads it saw.
pub(crate) fn declared_types<'a>(ctx: &DocumentContext<'a>) -> DeclaredTypes<'a> {
    let Some(overlay) = ctx.overlay else {
        return DeclaredTypes::for_schema(None);
    };
    let declared = match overlay.bundle() {
        Some(bundle) => DeclaredTypes::for_schema(Some(&bundle.effective)),
        None => DeclaredTypes::for_template(overlay.slots.as_ref().and_then(|slots| slots.template.as_deref())),
    };
    let declared = match overlay.properties.as_deref() {
        Some(view) => declared.with_list_facts(&view.list_facts),
        None => declared,
    };
    with_host_catalog(declared, ctx)
}

/// `declared` typing the globals and the `current` members of the host the
/// document's overlay selected; unchanged for `md` and an ambiguous
/// selection, whose `current` has only Darkmatter's built-in members.
pub(crate) fn with_host_catalog<'a>(declared: DeclaredTypes<'a>, ctx: &DocumentContext<'a>) -> DeclaredTypes<'a> {
    match host_catalog(ctx) {
        Some(catalog) => declared.with_global_catalog(catalog),
        None => declared,
    }
}

/// The selected registered host's catalog, borrowed from the overlay's host
/// view for as long as the document context lives.
pub(crate) fn host_catalog<'a>(ctx: &DocumentContext<'a>) -> Option<&'a darkmatter::markdown::schemas::catalog::GlobalCatalog> {
    ctx.overlay.and_then(|overlay| overlay.host.as_deref()).and_then(|view| view.catalogs().first())
}

/// Every shown finding of every call in `expr`, in every branch, with each
/// argument typed at its own site under `site` (including the
/// incomplete-analysis warnings of [`incomplete_diagnostics`]), then every
/// undeclared-member warning, which `strict` does not change. `text` is the
/// text `expr` was parsed from; every span is in it.
pub(crate) fn call_diagnostics(expr: &SpannedExpr, text: &str, site: &TypeScope<'_>, strict: bool) -> Vec<CallDiagnostic> {
    let mut found = check_diagnostics(&check_expression_calls(expr, site), strict);
    found.extend(incomplete_diagnostics(expr));
    found.extend(undefined_members(expr, text, site));
    found.extend(current_member_diagnostics(expr, text, site));
    found
}

/// The undeclared-member warnings, for a frontmatter `$( … )` ternary piece,
/// which composition member-checks but does not call-check, then the
/// unknown-`current`-member errors.
pub(crate) fn member_diagnostics(expr: &SpannedExpr, text: &str, site: &TypeScope<'_>) -> Vec<CallDiagnostic> {
    let mut found = undefined_members(expr, text, site);
    found.extend(current_member_diagnostics(expr, text, site));
    found
}

fn undefined_members(expr: &SpannedExpr, text: &str, site: &TypeScope<'_>) -> Vec<CallDiagnostic> {
    use darkmatter::user_events::interpolation::{UndefinedValue, ValueSite};
    expression_member_findings(expr, text, site).into_iter().map(|finding| {
        CallDiagnostic {
            diagnostic: finding.diagnostic(),
            undefined: Some(UndefinedValue {
                name: finding.subject,
                member: Some(finding.member),
                declared_type: Some(finding.declared_type),
                suggestion: None,
                site: ValueSite::Interpolation,
                consequence: None,
                certain: false,
            }),
            check: None,
            current_member: None,
            action: None,
        }
    }).collect()
}

/// The call findings, for a lifecycle stack's expression, whose undeclared
/// member reads are not checked, then the unknown-`current`-member errors.
pub(crate) fn stack_call_diagnostics(expr: &SpannedExpr, text: &str, site: &TypeScope<'_>, strict: bool) -> Vec<CallDiagnostic> {
    let mut found = check_diagnostics(&check_expression_calls(expr, site), strict);
    found.extend(incomplete_diagnostics(expr));
    found.extend(current_member_diagnostics(expr, text, site));
    found
}

/// The one editor check of dotted `current` reads, shared by every
/// expression site: Darkmatter's [`unknown_current_member_diagnostics`],
/// judged under the catalog `site`'s declared types carry (the selected
/// host's, [`with_host_catalog`]), so a read the lazy root would refuse
/// is an error wherever its expression is checked.
pub(crate) fn current_member_diagnostics(expr: &SpannedExpr, text: &str, site: &TypeScope<'_>) -> Vec<CallDiagnostic> {
    unknown_current_member_diagnostics(expr, text, site).into_iter().map(|diagnostic| {
        let name = text.get(diagnostic.span.clone()).unwrap_or_default().to_string();
        CallDiagnostic { diagnostic, undefined: None, check: None, current_member: Some(name), action: None }
    }).collect()
}

/// One warning, under both strictness settings, per call in `expr` to a host
/// function whose analysis is incomplete in the entered host functions
/// ([`crate::providers::dsl::enter_host_functions`]), ranged on the whole
/// call. Such a call gets no category finding.
pub(crate) fn incomplete_diagnostics(expr: &SpannedExpr) -> Vec<CallDiagnostic> {
    incomplete_host_calls(expr).iter().map(|call| call.diagnostic().into()).collect()
}

/// The shown findings of checks Darkmatter already made, such as the
/// lifecycle surfaces' ([`darkmatter::lifecycle::lifecycle_call_checks`]).
pub(crate) fn check_diagnostics(checks: &[CallCheck], strict: bool) -> Vec<CallDiagnostic> {
    checks.iter().flat_map(|check| check.diagnostics(strict).into_iter().map(|diagnostic| {
        CallDiagnostic { diagnostic, undefined: None, check: Some(check.clone()), current_member: None, action: None }
    })).collect()
}

#[cfg(all(test, feature = "effects-instrumentation"))]
mod tests {
    use super::*;

    /// Both diagnostics producers over `text`, on this thread, so a
    /// thread-local test function and its entry counter are the ones the
    /// check sees.
    fn diagnostics(text: &str) -> Vec<lsp_types::Diagnostic> {
        use std::collections::BTreeMap;
        use std::path::{Path, PathBuf};
        use std::sync::Arc;

        use lsp_types::{InitializeParams, Uri};

        use crate::capabilities::ClientProfile;
        use crate::config::DmlsConfig;
        use crate::graph::WorkspaceGraph;
        use crate::overlay::OverlayState;
        use crate::source_map::{PositionEncoding, SourceMap};

        let path = Path::new("/w/doc.md");
        let uri: Uri = "file:///w/doc.md".parse().unwrap();
        let config = DmlsConfig::default();
        let roots = [PathBuf::from("/w")];
        let resolution = crate::context::test_support::resolution_for(path);
        let state = OverlayState::default();
        let overlay = state.for_document(&uri, text, path, &config, &roots, &resolution);
        let source_map = SourceMap::new(uri.clone(), 1, PositionEncoding::Utf16, Arc::from(text));
        let graph = WorkspaceGraph::build(&BTreeMap::new(), 1, &crate::context::test_support::workspace_contexts());
        let profile = ClientProfile::from_initialize(&InitializeParams::default(), PositionEncoding::Utf16);
        let ctx = DocumentContext {
            events: None,
            uri: &uri,
            path,
            text,
            source_map: &source_map,
            graph: &graph,
            doc_id: None,
            config: &config,
            profile: &profile,
            overlay: overlay.as_ref(),
            resolution: &resolution,
            host: None,
        };
        let mut out = crate::diagnostics::frontmatter::diagnostics(&ctx);
        out.extend(crate::providers::dsl::diagnostics(&ctx));
        out
    }

    #[test]
    fn callbacks_reject_protected_patterns_and_nested_calls_without_execution() {
        let found = diagnostics("---\ntitle: ok\n---\n{{ map([], local => local) }}\n{{ map([], x => min(true, 5)) }}\n");
        let codes: Vec<_> = found.iter().filter_map(|diagnostic| match &diagnostic.code {
            Some(NumberOrString::String(code)) => Some(code.as_str()),
            _ => None,
        }).collect();
        assert!(codes.contains(&"dm.expression.invalid_callback"), "{found:#?}");
        assert!(codes.contains(&"dm.expression.incompatible_call"), "{found:#?}");
    }

    #[test]
    fn a_scalar_load_data_contract_shows_its_data_code_at_the_as_argument() {
        let text = "{{ load_data(\"d.yaml\", \"string\") }}\n";
        let found = diagnostics(text);
        let errors: Vec<_> = found.iter().filter(|diagnostic| diagnostic.severity == Some(DiagnosticSeverity::ERROR)).collect();
        let [error] = errors.as_slice() else { panic!("one error: {found:#?}") };
        assert_eq!(error.code, Some(NumberOrString::String("dm.data.not_a_container".into())), "{error:#?}");
        let column = text.find("\"string\"").unwrap() as u32;
        assert_eq!((error.range.start.line, error.range.start.character), (0, column), "{error:#?}");
    }

    /// The bracket spelling of a scalar union is the same union, so the
    /// editor shows the same data code at `as`; a list of containers is clean.
    #[test]
    fn a_bracketed_scalar_union_contract_shows_its_data_code_at_the_as_argument() {
        let text = "{{ load_data(\"d.yaml\", \"[string, number]\") }}\n";
        let found = diagnostics(text);
        let errors: Vec<_> = found.iter().filter(|diagnostic| diagnostic.severity == Some(DiagnosticSeverity::ERROR)).collect();
        let [error] = errors.as_slice() else { panic!("one error: {found:#?}") };
        assert_eq!(error.code, Some(NumberOrString::String("dm.data.not_a_container".into())), "{error:#?}");
        let column = text.find("\"[string").unwrap() as u32;
        assert_eq!((error.range.start.line, error.range.start.character), (0, column), "{error:#?}");
        let clean = diagnostics("{{ load_data(\"d.yaml\", \"['string[]', null]\") }}\n");
        assert!(clean.iter().all(|diagnostic| diagnostic.severity != Some(DiagnosticSeverity::ERROR)), "{clean:#?}");
    }

    #[test]
    fn callback_analysis_never_runs_provider_handlers() {
        use darkmatter::markdown::compose::expression::call_binding::FunctionRegistration;
        use darkmatter::markdown::compose::expression::function_test_hooks as hooks;
        let registration = FunctionRegistration::builder("callback_effect", "function(parameters(void); returns(boolean))").build().unwrap();
        let _effect = hooks::register(registration, std::sync::Arc::new(|_| panic!("passive callback executed a provider")));
        hooks::reset_handler_entries();
        let found = diagnostics("{{ map([1], x => callback_effect()) }}\n{{ filter(null, x -> callback_effect()) }}\n");
        assert!(found.iter().all(|diagnostic| diagnostic.severity != Some(DiagnosticSeverity::ERROR)), "{found:#?}");
        assert_eq!(hooks::handler_entries("callback_effect"), 0);
    }

    /// Criterion 53, editor side: diagnostics never enter a handler, even for
    /// a test-registered effect in branches a run would skip, while the
    /// proven-bad call beside it is still reported.
    #[test]
    fn diagnostics_never_enter_a_handler() {
        use darkmatter::markdown::compose::expression::call_binding::FunctionRegistration;
        use darkmatter::markdown::compose::expression::function_test_hooks as hooks;

        let registration = FunctionRegistration::builder("effect", "function(parameters(void); returns(boolean))")
            .build()
            .expect("the test signature compiles");
        let _effect = hooks::register(registration, std::sync::Arc::new(|_| Ok(serde_json::json!(true))));
        let text = concat!(
            "---\n",
            "$schema:\n  flag: boolean(required)\n",
            "flag: true\n",
            "title: \"{{ false ? effect() : 0 }}\"\n",
            "---\n\n",
            "{{ and(false, effect()) }} {{ or(true, effect(), min(flag, 5)) }}\n",
            "::block when=\"false && effect()\"\n{{ effect() }}\n::end-block\n",
        );
        hooks::reset_handler_entries();
        let found = diagnostics(text);
        assert_eq!(hooks::handler_entries("effect"), 0);
        assert_eq!(hooks::handler_entries("min"), 0);
        let codes: Vec<_> = found
            .iter()
            .filter_map(|diagnostic| match &diagnostic.code {
                Some(lsp_types::NumberOrString::String(code)) if code.ends_with("_call") => Some(code.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(codes, vec![crate::diagnostics::codes::code::EXPRESSION_INCOMPATIBLE_CALL], "{found:#?}");
    }

    /// The member check is passive too: a member read inside a `load_data`
    /// callback beside a test-registered effect is reported without entering
    /// either handler, so no data file is read.
    #[test]
    fn member_diagnostics_never_read_data_or_enter_a_handler() {
        use darkmatter::markdown::compose::expression::call_binding::FunctionRegistration;
        use darkmatter::markdown::compose::expression::function_test_hooks as hooks;

        let registration = FunctionRegistration::builder("member_effect", "function(parameters(void); returns(boolean))")
            .build()
            .expect("the test signature compiles");
        let _effect = hooks::register(registration, std::sync::Arc::new(|_| panic!("passive member check executed a provider")));
        let text = "{{ map(load_data(\"hosts.yaml\", \"{ name: string }[]\"), h => member_effect() ? h.nmae : h.name) }}\n";
        hooks::reset_handler_entries();
        let found = diagnostics(text);
        assert_eq!(hooks::handler_entries("member_effect"), 0);
        assert_eq!(hooks::handler_entries("load_data"), 0, "no data file is read");
        let members: Vec<_> = found
            .iter()
            .filter(|diagnostic| {
                diagnostic.code
                    == Some(NumberOrString::String(crate::diagnostics::codes::code::EXPRESSION_UNDECLARED_MEMBER.into()))
            })
            .collect();
        let [member] = members.as_slice() else { panic!("one member warning: {found:#?}") };
        let column = text.find("nmae").unwrap() as u32;
        assert_eq!((member.range.start.line, member.range.start.character, member.range.end.character), (0, column, column + 4));
        assert_eq!(member.severity, Some(DiagnosticSeverity::WARNING));
    }
}
