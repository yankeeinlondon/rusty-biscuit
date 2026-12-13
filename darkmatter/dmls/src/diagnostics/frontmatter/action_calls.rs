//! The editor's verdict on each lifecycle action written as one call
//! (`- set_frontmatter(spec, 'open-rulings', [])`, `finalize: info('done')`).
//!
//! Every action slot's scalar ([`StackExpression::action_slot`]) is admitted
//! by the lifecycle parser itself ([`LifecycleHost::admit_scalar`]), under the
//! document's host and its unknown-verb policy, so the editor reports exactly
//! what the host refuses before anything runs: a scalar that is not an
//! expression (`expression/malformed`), not one call
//! (`lifecycle/invalid-value/call-shape`), an unknown outer verb under a host
//! that rejects one (`lifecycle/unknown`), a wrong operand count
//! (`expression/arguments/missing`, `…/too-many`), a literal operand of the
//! wrong type (`…/invalid-type`), and a computed `set` destination
//! (`lifecycle/invalid-value/set-destination`). A `shell(…)` call whose
//! command reads a value no command approval can see (`err`, `timing`) is
//! `lifecycle/not-allowed/shell-call`, in every branch, as preflight refuses
//! it; a read only the host knows is late (a sequence's `seq.index`) is left
//! to the host. Each finding carries the library's own classification and
//! typed detail ([`document_events::lifecycle`]) and is ranged at the
//! failure's span through the scalar's exact projection, else on the whole
//! scalar (a block, folded, continued, or aliased value).
//!
//! One rejected scalar has one finding: the schema's generic problem at the
//! same instance path is withdrawn ([`withdraw_schema_problems`]), since it
//! repeats the same parser verdict without its code. The same holds for a
//! call whose outer verb's signature rejects an operand at the action's
//! typed site ([`ActionCalls::report`]). Whatever the verdict,
//! an action slot that is not an admitted call (a bare verb, an action the
//! host ignores, a refused scalar) gets no expression checks
//! ([`Verdict::Skip`]).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use darkmatter::lifecycle::actions::LifecyclePath;
use darkmatter::lifecycle::error::{LifecycleCallFailure, LifecycleCallFailureKind, LifecycleError};
use darkmatter::lifecycle::preflight::ShellAuditBindings;
use darkmatter::lifecycle::{CallScalar, parse_call_scalar};
use lsp_types::{Diagnostic, DiagnosticSeverity};

use super::{diagnostic, zero_range};
use crate::diagnostics::codes::{code, source};
use crate::diagnostics::document_events;
use crate::overlay::event_views::{LifecycleHost, StackExpression};
use crate::overlay::{FmPathSegment, FrontmatterAst};
use crate::providers::DocumentContext;

/// What the expression checks do with one action slot's scalar.
pub(super) enum Verdict {
    /// An admitted call: its operands are ordinary expressions, its outer
    /// name a lifecycle verb. `late_shell` marks a `shell(…)` call refused
    /// here for a late read, which is that read's one finding.
    Call { call: CallScalar, late_shell: bool },
    /// Not an admitted call; nothing in it is checked as an expression.
    Skip,
}

/// The verdicts on every action slot of a document, by frontmatter entry.
#[derive(Default)]
pub(super) struct ActionCalls {
    verdicts: HashMap<usize, Verdict>,
    /// The instance paths of the scalars reported here.
    reported: std::cell::RefCell<HashSet<String>>,
}

impl ActionCalls {
    /// The verdict on the action slot at entry `index`; `None` for any
    /// other stack expression.
    pub(super) fn verdict(&self, index: usize) -> Option<&Verdict> {
        self.verdicts.get(&index)
    }

    /// Records that the call at instance path `pointer` has a classified
    /// finding, so the schema's generic problem there is withdrawn.
    pub(super) fn report(&self, pointer: &str) {
        self.reported.borrow_mut().insert(pointer.to_string());
    }
}

/// Admits every action slot of `stacks` and reports each refusal, and each
/// provably late `shell(…)` read, into `out`.
pub(super) fn action_call_diagnostics(
    ctx: &DocumentContext,
    ast: &FrontmatterAst,
    lifecycle: &LifecycleHost,
    stacks: &[StackExpression<'_>],
    out: &mut Vec<Diagnostic>,
) -> ActionCalls {
    let mut calls = ActionCalls::default();
    for expression in stacks {
        let Some(slot) = expression.action_slot() else { continue };
        if calls.verdicts.contains_key(&expression.index) {
            continue;
        }
        let property = authored_property(&ast.path_at(expression.index));
        // The scalar's file is the diagnostic's own; the error names none.
        let admitted = lifecycle.admit_scalar(&expression.text, slot, &property, &expression.event, Path::new(""));
        let refusal = match admitted {
            Ok(action) => match action.call {
                Some(_) => match parse_call_scalar(&expression.text) {
                    Ok(call) => {
                        let late = late_shell_read(&call, &expression.text, &property, expression.event.name());
                        calls.verdicts.insert(expression.index, Verdict::Call { call, late_shell: late.is_some() });
                        late
                    }
                    Err(_) => None,
                },
                None => None,
            },
            Err(error @ LifecycleError::Call(_)) => Some(error),
            Err(error @ LifecycleError::LifecycleUnknownVerb { .. }) if parse_call_scalar(&expression.text).is_ok() => Some(error),
            Err(_) => None,
        };
        calls.verdicts.entry(expression.index).or_insert(Verdict::Skip);
        let Some(error) = refusal else { continue };
        let span = match &error {
            LifecycleError::Call(failure) => failure.span.clone(),
            _ => parse_call_scalar(&expression.text).ok().map(|call| call.name_span),
        };
        let doc_span = span.and_then(|span| expression.project(span)).unwrap_or_else(|| expression.projection().scalar_span());
        let range = ctx.source_map.byte_range_to_lsp(doc_span).unwrap_or_else(zero_range);
        let found = diagnostic(range, DiagnosticSeverity::ERROR, source::FRONTMATTER, code::LIFECYCLE_CALL, message(&error));
        out.push(document_events::lifecycle(ctx, found, &error));
        calls.report(&expression.entry.pointer);
    }
    calls
}

/// Removes from `out` the schema's problems at the instance paths of the
/// scalars [`action_call_diagnostics`] reported: schema validation runs the
/// same parser on a stack string and reports its refusal with a generic
/// schema code, which the classified finding replaces.
pub(super) fn withdraw_schema_problems(calls: &ActionCalls, out: &mut Vec<Diagnostic>) {
    let reported = calls.reported.borrow();
    if reported.is_empty() {
        return;
    }
    out.retain(|found| {
        let schema = found.source.as_deref() == Some(source::SCHEMA);
        let path = found.data.as_ref().and_then(|data| data.get("instance_path")).and_then(serde_json::Value::as_str);
        !(schema && path.is_some_and(|path| reported.contains(path)))
    });
}

/// The refusal of a `shell(…)` call whose command reads a value that has
/// none when commands are approved, by the static approval scope every host
/// shares ([`darkmatter::lifecycle::md_host::MdShellAuditBindings`]); the
/// caret is on the read.
fn late_shell_read(call: &CallScalar, authored: &str, property: &LifecyclePath, event: &str) -> Option<LifecycleError> {
    use darkmatter::markdown::compose::expression::{ExpressionError, binding::BindingError, static_variable_reads};
    let [operand] = call.operands.as_slice() else { return None };
    if call.verb != "shell" {
        return None;
    }
    let command = authored.get(operand.span.clone())?;
    // The approval scope reads `{{ … }}` text; one whole-value span is
    // exactly the operand, as preflight resolves it.
    let findings = darkmatter::lifecycle::md_host::MdShellAuditBindings.approval_findings(&format!("{{{{ {command} }}}}"));
    let read = findings.into_iter().find_map(|finding| match finding {
        ExpressionError::Binding(binding) => match *binding {
            BindingError::Unavailable(read) => Some(read),
            _ => None,
        },
        _ => None,
    })?;
    let span = static_variable_reads(operand).into_iter().find(|found| found.path == read.path).map(|found| found.span);
    Some(LifecycleError::Call(Box::new(LifecycleCallFailure {
        source_path: Default::default(),
        property: property.to_string(),
        event: event.to_string(),
        authored: authored.to_string(),
        kind: LifecycleCallFailureKind::LateBoundShell { read },
        span: Some(span.unwrap_or_else(|| operand.span.clone())),
    })))
}

/// `path`, a frontmatter path, as the lifecycle parser names a property
/// (`composed[0].then[1]`, `sequence[0].failure[0]`).
pub(super) fn authored_property(path: &[FmPathSegment<'_>]) -> LifecyclePath {
    let mut segments = path.iter();
    let root = match segments.next() {
        Some(FmPathSegment::Key(key)) => LifecyclePath::root(*key),
        Some(FmPathSegment::Index(index)) => LifecyclePath::root("").index(*index),
        None => LifecyclePath::root(""),
    };
    segments.fold(root, |at, segment| match segment {
        FmPathSegment::Key(key) => at.field(*key),
        FmPathSegment::Index(index) => at.index(*index),
    })
}

/// The parser's message without its empty source path, which the
/// diagnostic's own location names.
fn message(error: &LifecycleError) -> String {
    let text = error.to_string();
    match text.rfind(" ()") {
        Some(at) => format!("{}{}", &text[..at], &text[at + 3..]),
        None => text,
    }
}
