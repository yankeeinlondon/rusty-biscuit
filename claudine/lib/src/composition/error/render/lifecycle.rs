//! Terminal rendering for the lifecycle authoring/evaluation error family.
//!
//! Covers every `CompositionError::Lifecycle*` variant plus the retired
//! validation/handler-key diagnostic. The dispatcher in [`super`] routes this
//! family here; each arm reuses the shared path/link helpers rather than
//! copying styles.

use super::super::*;
use super::{escape_prose_path, render_file_link, rows};
use renderable::markdown::code_span;

/// Render the [`StatusBlock`] for a lifecycle-family [`CompositionError`].
pub(super) fn status_block(err: &CompositionError) -> StatusBlock {
    match err {
        CompositionError::LifecycleInvalid {
            property,
            message,
            source_file,
            unknown_field,
            expected_fields,
            ..
        } => {
            let file_link = render_file_link(source_file);

            // An unknown-field error carries a field catalog; render the
            // "Unknown property / Expected one of" form. Any other error
            // renders its raw message verbatim.
            let is_unknown_field = unknown_field.is_some() || !expected_fields.is_empty();

            let (body, hint) = if is_unknown_field {
                let dotted_property = match unknown_field {
                    Some(field) => format!("{property}.{field}"),
                    None => property.clone(),
                };
                let mut body = vec![Prose::new(format!(
                    "Unknown property <cyan>`{dotted_property}`</cyan> in {file_link}"
                ))];
                if !expected_fields.is_empty() {
                    let mut expected = String::from("<b>Expected one of:</b>");
                    for field in expected_fields {
                        expected.push_str(&format!("\n- <cyan>`{field}`</cyan>"));
                    }
                    body.push(rows(expected));
                }
                (
                    body,
                    "Check the lifecycle frontmatter section in your prompt file."
                        .to_string(),
                )
            } else {
                let body = vec![Prose::new(format!(
                    "Invalid value for lifecycle property <cyan>`{property}`</cyan> in \
                     {file_link}\n\n{}",
                    escape_prose_path(message)
                ))];
                let hint =
                    "Check the lifecycle frontmatter section in your prompt file.".to_string();
                (body, hint)
            };

            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "invalid lifecycle property",
                ))
                .body(body)
                .hint(hint)
        }
        CompositionError::LifecycleNestedSpanInLiteral {
            source_path,
            property,
            literal,
            nested,
            suggestion,
        } => {
            let file_link = render_file_link(source_path);
            let mut body = format!(
                "Lifecycle property <cyan>`{property}`</cyan> in {file_link} writes \
                 <cyan>{}</cyan> inside the string literal <cyan>{}</cyan>. A \
                 `{{{{ … }}}}` inside a quoted string is literal text, and this surface \
                 is evaluated once, so it is never interpolated.",
                code_span(nested),
                code_span(literal),
            );
            if let Some(suggestion) = suggestion {
                // Bare expression text: it may hold either quote character, so
                // no single YAML scalar style is safe to present as paste-ready.
                body.push_str(
                    "\n\n<b>Concatenate with `+` instead</b> (expression shown without \
                     its `{{ }}` wrapper or YAML quoting):\n\n",
                );
                body.push_str(&Prose::escape_text_outside_code_spans(suggestion));
            }

            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "nested interpolation inside a string literal",
                ))
                .body(body)
                .hint(
                    "Move the span out of the literal and join the pieces with `+`. If the \
                     braces are meant to appear literally, write `{{{ … }}}`.",
                )
        }
        CompositionError::LifecycleEvaluationError {
            source_path,
            event,
            surface,
            message,
            property,
            reason,
            ..
        } => {
            let file_link = render_file_link(source_path);
            let surface_label = match property {
                Some(property) => format!("<cyan>{}</cyan>", code_span(property)),
                None => lifecycle_evaluation_surface_label(surface),
            };
            let reason_text = escape_prose_path(message);
            let (title, opening, hint) = match reason {
                LifecycleEvaluationReason::Expression => (
                    "lifecycle evaluation error",
                    "A late-binding expression raised",
                    "This is a crashed expression, not a clean `false` guard: the run \
                     halts and exits non-zero. Fix the expression (resolve the missing \
                     path or variable, correct the function call) or guard it with a \
                     fallback so it evaluates instead of raising.",
                ),
                LifecycleEvaluationReason::BreakWithoutLoop => (
                    "lifecycle `break` outside a loop",
                    "A `break` fired with no enclosing loop",
                    "`break` ends the nearest loop around the page that fires it: a \
                     document's own `loop:`, or a looping group or sequence that contains \
                     it. Add a `loop:` there, or remove the `break`.",
                ),
            };
            let body = format!(
                "{opening} while the <cyan>`{event}`</cyan> lifecycle event was firing, \
                 in {surface_label} ({file_link}).\n\n<b>Reason:</b> {reason_text}"
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CompositionError", title))
                .body(body)
                .hint(hint)
        }
        CompositionError::RemovedValidationKey {
            source_path,
            key,
            replacement,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "The validation/handler key <cyan>{}</cyan> in {file_link} has been \
                 removed. Use the lifecycle stack model instead.\n\n\
                 <b>Replacement:</b> {}",
                code_span(key),
                escape_prose_path(replacement)
            );

            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "removed validation/handler key",
                ))
                .body(body)
                .hint(
                    "See the lifecycle documentation for `initialize`, `start`, `success`, \
                     `blocked`, `failure`, `finalize`, and `loop` stacks.",
                )
        }
        CompositionError::RemovedGrammar {
            source_path,
            path,
            removed,
            replacement,
            ..
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "<cyan>`{path}`</cyan> in {file_link} uses the removed {} grammar.\n\n\
                 <b>Replacement:</b> {}",
                code_span(removed),
                escape_prose_path(replacement)
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CompositionError", "removed grammar"))
                .body(body)
                .hint(super::provider::remedy_markup(&err.remedy().unwrap_or_else(|| replacement.clone())))
        }
        CompositionError::LifecycleCallRejected {
            source_path,
            property,
            expression,
            source,
            ..
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle <cyan>`{property}`</cyan> in {file_link} evaluates <cyan>{}</cyan>, \
                 which makes a call no value of its argument's type can satisfy.\n\n{source}",
                code_span(expression),
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CompositionError", "incompatible lifecycle call"))
                .body(body)
                .hint(
                    "The document is rejected before any lifecycle event runs, in every branch, \
                     exactly as the same call in the body is. Fix the argument's type or the call.",
                )
        }
        CompositionError::LifecycleStackInvalidShape {
            source_path,
            property,
            message,
            ..
        }
        | CompositionError::LifecycleWhenExpressionInvalid {
            source_path,
            property,
            message,
            ..
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle item <cyan>`{property}`</cyan> in {file_link} has an invalid \
                 shape.\n\n{message}"
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "invalid lifecycle item",
                ))
                .body(body)
                .hint(
                    "A lifecycle stack is a list of actions (`- verb: value`) or one \
                     dictionary of verbs. A guarded item is `when:` plus `then:` (and \
                     optionally `else:`), or `when:` plus sibling verbs.",
                )
        }
        CompositionError::LifecycleActionInvalidShortForm {
            source_path,
            property,
            raw,
            message,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Short-form lifecycle action <cyan>{}</cyan> in <cyan>`{property}`</cyan> \
                 in {file_link} could not be parsed.\n\n{message}",
                code_span(raw)
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "invalid lifecycle action",
                ))
                .body(body)
                .hint(
                    "Short-form actions use `verb(args)` grammar where args are Darkmatter \
                     expressions. Multi-word literals must be quoted: \
                     `say('using codex')`, not `say(using codex)`.",
                )
        }
        CompositionError::LifecycleActionInvalidLongForm {
            source_path,
            property,
            action,
            message,
            ..
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Long-form lifecycle action <cyan>`{action}`</cyan> in <cyan>`{property}`</cyan> \
                 in {file_link} could not be parsed.\n\n{message}"
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "invalid lifecycle action",
                ))
                .body(body)
        }
        CompositionError::LifecycleUnknownVerb {
            source_path,
            property,
            verb,
            rewrite,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Unknown lifecycle action <cyan>`{verb}`</cyan> in <cyan>`{property}`</cyan> \
                 in {file_link}.\n\n{rewrite}"
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "unknown lifecycle action",
                ))
                .body(body)
                .hint(
                    "Lifecycle actions use short form (`verb: value`) or long form \
                     (`verb: { param: value }`).",
                )
        }
        CompositionError::LifecycleObjectDataThroughInterpolationPositional {
            source_path,
            property,
            verb,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle action <cyan>`{verb}`</cyan> in <cyan>`{property}`</cyan> in \
                 {file_link} received an object value where a scalar or array was expected."
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "object value not allowed here",
                ))
                .body(body)
                .hint(
                    "Pass object data through a whole-value `{{ ... }}` interpolation, or use \
                     long form with a scalar parameter.",
                )
        }
        CompositionError::LifecycleObjectDataThroughInterpolationParameter {
            source_path,
            property,
            verb,
            param,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle action <cyan>`{verb}`</cyan> parameter <cyan>`{param}`</cyan> in \
                 <cyan>`{property}`</cyan> in {file_link} received an object value where a \
                 scalar was expected."
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "object value not allowed here",
                ))
                .body(body)
                .hint(
                    "Pass object data through a whole-value `{{ ... }}` interpolation.",
                )
        }
        CompositionError::LifecycleSetPositionalRemoved {
            source_path,
            property,
            path,
        } => set_shape_block(
            source_path,
            property,
            path,
            "positional `set` form removed",
            "This action uses the removed `set: [key, value]` form.",
        ),
        CompositionError::LifecycleSetNotMapping {
            source_path,
            property,
            path,
            actual,
        } => set_shape_block(
            source_path,
            property,
            path,
            "`set` must be a mapping",
            &format!("The authored `set` payload is {actual}, not a mapping."),
        ),
        CompositionError::LifecycleSetInvalidKey {
            source_path,
            property,
            path,
            key,
            message,
        } => set_shape_block(
            source_path,
            property,
            path,
            "invalid `set` destination",
            &format!("Destination key <cyan>{}</cyan> is invalid: {message}.", code_span(key)),
        ),
        CompositionError::LifecycleWithNotMapping {
            source_path,
            property,
            path,
            actual,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "{} <cyan>`{}`</cyan> in {file_link} is a {actual}; <cyan>`with`</cyan> must be \
                 a mapping of target frontmatter properties.",
                with_owner_label(property),
                with_property_path(property, path)
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CompositionError", "`with` must be a mapping"))
                .body(body)
                .hint(
                    "Author `with:` as a mapping of static keys, or omit it. `with: {}` is \
                     equivalent to omitting it.",
                )
        }
        CompositionError::LifecycleWithWholeMapping {
            source_path,
            property,
            path,
            raw,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "{} <cyan>`{}`</cyan> in {file_link} was supplied as the whole-mapping \
                 interpolation <cyan>{}</cyan>.\n\nSupplying the entire mapping from one \
                 expression is not supported in this version and is a named follow-up. Author \
                 the keys explicitly; each value may still be a whole-value interpolation \
                 carrying an object or array.",
                with_owner_label(property),
                with_property_path(property, path),
                code_span(raw)
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "whole-mapping `with` is not supported",
                ))
                .body(body)
                .hint(
                    "Write `with:` with explicit keys, e.g. `with: { spec: \"{{ spec }}\" }`.",
                )
        }
        CompositionError::LifecycleWithDynamicKey {
            source_path,
            property,
            path,
            key,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "{} <cyan>`{}`</cyan> in {file_link} has the dynamic key <cyan>{}</cyan>.\n\n\
                 <cyan>`with`</cyan> keys name top-level frontmatter properties of the target \
                 and are never interpolated. Only values resolve.",
                with_owner_label(property),
                with_property_path(property, path),
                code_span(key)
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "`with` keys must be static",
                ))
                .body(body)
                .hint("Use a literal key and move the expression into its value.")
        }
        CompositionError::LifecycleWithEvaluationFailed {
            source_path,
            property,
            path,
            target,
            message,
            ..
        } => {
            let file_link = render_file_link(source_path);
            let at = with_property_path(property, path);
            let (body, hint) = match overlay_directive(property) {
                Some(verb) => (
                    format!(
                        "Lifecycle action <cyan>`{verb}`</cyan> to <cyan>{}</cyan> in {file_link} \
                         could not resolve <cyan>`{at}`</cyan>.\n\n{message}\n\n\
                         The whole <cyan>`with`</cyan> mapping resolves at the source before the \
                         transition, so nothing was passed on and the source is still active.",
                        code_span(target)
                    ),
                    "`with:` values resolve against the source document — its live frontmatter, \
                     `ctx.*`/`env.*`, and the globals valid for this event.",
                ),
                None => (
                    format!(
                        "The task running <cyan>{}</cyan> in {file_link} could not resolve \
                         <cyan>`{at}`</cyan>.\n\n{message}\n\n\
                         The whole <cyan>`with`</cyan> mapping resolves at the task's turn before \
                         its document is composed, so the task did not launch.",
                        code_span(target)
                    ),
                    "A task's `with:` values resolve against the sequence's live state — step \
                     values, `seq.*`, runtime `set` writes, `ctx.*`, and `env.*`.",
                ),
            };
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "`with` value could not be resolved",
                ))
                .body(body)
                .hint(hint)
        }
        CompositionError::LifecycleWithUnsupported {
            source_path,
            property,
            verb,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle action <cyan>`{verb}`</cyan> in <cyan>`{property}`</cyan> in \
                 {file_link} received a <cyan>`with`</cyan> overlay, which only \
                 <cyan>`proxy`</cyan>, <cyan>`retry`</cyan>, and <cyan>`prep`</cyan> accept."
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "`with` is not accepted here",
                ))
                .body(body)
                .hint(
                    "Remove `with`, or use `set` for invocation-local state. Only \
                     `proxy: { target: ..., with: { ... } }`, `retry: { with: { ... } }`, and \
                     `prep: { target: ..., with: { ... } }` take an overlay.",
                )
        }
        CompositionError::LifecycleTransitionUnownedAtStage {
            source_path,
            property,
            verb,
            stage,
            reason,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle action <cyan>`{verb}`</cyan> in <cyan>`{property}`</cyan> in \
                 {file_link} ran at <cyan>`{stage}`</cyan>, which cannot act on \
                 it.\n\n{reason}"
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "transition has no owner at this stage",
                ))
                .body(body)
                .hint(
                    "`retry`, `resume`, and `defer` act on a provider attempt, so they \
                     need one to have run. Use `proxy`, `skip`, or `error` for a \
                     decision made before the provider launches.",
                )
        }
        CompositionError::LifecycleProxyWithoutOwningCoordinator {
            source_path,
            property,
            target,
            command,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "A lifecycle <cyan>`proxy`</cyan> in <cyan>`{property}`</cyan> in \
                 {file_link} hands off to <cyan>{}</cyan>, but <cyan>`{command}`</cyan> \
                 runs a provider memory file with a prompt supplied on the command \
                 line — it prepares no active document, so it owns no coordinator that \
                 can bring the target up.\n\nRunning the target from here would launch \
                 it with this invocation's own profile, argv, and MCP servers instead \
                 of the ones the target's own frontmatter selects, so the hand-off is \
                 refused rather than run against the wrong launch configuration.",
                code_span(target)
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "proxy has no owning coordinator",
                ))
                .body(body)
                .hint(
                    "Run the target through a composition command, which does own a \
                     coordinator: `claudine compose <target>` (or `inline-compose` / a \
                     `sequence` step). To keep using the provider wrapper, remove the \
                     `proxy` from the memory file's lifecycle.",
                )
        }
        CompositionError::LifecycleProxyCycle {
            source_path,
            target,
            chain,
            limit,
        } => {
            let file_link = render_file_link(source_path);
            let rendered_chain = chain
                .iter()
                .map(|hop| format!("<cyan>{}</cyan>", code_span(hop)))
                .collect::<Vec<_>>()
                .join(" → ");
            let body = format!(
                "A lifecycle <cyan>`proxy`</cyan> in {file_link} hands off to \
                 <cyan>{}</cyan>, which would re-enter a document already on the \
                 active chain or exceed the hop limit of {limit}.\n\nActive chain: \
                 {rendered_chain}",
                code_span(target)
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "proxy chain forms a cycle",
                ))
                .body(body)
                .hint(
                    "A document already on the chain cannot be handed off to again — an \
                     overlay does not make it a distinct target. Give the chain a terminal \
                     document, or guard the `proxy` with a `when:` condition that stops it.",
                )
        }
        CompositionError::LifecycleResumeIncompatible {
            source_path,
            changed,
        } => {
            let file_link = render_file_link(source_path);
            let rendered_facets = changed
                .iter()
                .map(|change| format!("<cyan>`{}`</cyan>", change.property.label()))
                .collect::<Vec<_>>()
                .join(", ");
            let body = format!(
                "A lifecycle <cyan>`resume`</cyan> in {file_link} kept a live provider \
                 session, but a canonical refresh changed launch propert{plural} the \
                 provider fixed when the session opened: {rendered_facets}.\n\nResuming \
                 would mix the live session with a different launch plan.",
                plural = if changed.len() == 1 { "y" } else { "ies" },
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "resume incompatible after refresh",
                ))
                .body(body)
                .hint(
                    "A session cannot be resumed under launch settings it was not opened \
                     with. Use `retry` to start a fresh session with the new plan, or keep \
                     the changed propert(ies) stable across the resume.",
                )
        }
        CompositionError::LifecycleResumeSettingUnsupported {
            source_path,
            provider,
            settings,
        } => {
            let file_link = render_file_link(source_path);
            let rendered = settings
                .iter()
                .map(|setting| format!("<cyan>`{setting}`</cyan>"))
                .collect::<Vec<_>>()
                .join(", ");
            let body = format!(
                "A lifecycle <cyan>`resume`</cyan> in {file_link} would continue a \
                 <cyan>`{provider}`</cyan> session, but the provider cannot keep these launch \
                 settings on resume: {rendered}."
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CompositionError", "resume cannot keep launch settings"))
                .body(body)
                .hint("Use `retry` instead of `resume` to open a new session with the original settings.")
        }
        CompositionError::LifecycleProxyTargetBootstrapFailed {
            target_path,
            source_path,
            property,
            reason,
            ..
        } => {
            let source_link = render_file_link(source_path);
            let target_link = render_file_link(target_path);
            let body = format!(
                "The lifecycle <cyan>`proxy`</cyan> at <cyan>`{property}`</cyan> in \
                 {source_link} handed off to {target_link}, which could not be \
                 prepared.\n\n{reason}"
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "proxy target could not be prepared",
                ))
                .body(body)
                .hint(
                    "The hand-off was committed but the target never started — no part of \
                     it ran. Check that the target composes on its own before proxying to it.",
                )
        }
        CompositionError::LifecycleWrongArity {
            source_path,
            property,
            verb,
            message,
            ..
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle action <cyan>`{verb}`</cyan> in <cyan>`{property}`</cyan> in \
                 {file_link} has the wrong number of arguments.\n\n{message}"
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "wrong action arity",
                ))
                .body(body)
        }
        CompositionError::LifecycleCall(failure) => {
            let file_link = render_file_link(&failure.source_path);
            let body = format!(
                "Lifecycle action <cyan>{}</cyan> in <cyan>`{}`</cyan> in {file_link} {}.",
                code_span(failure.authored.trim()),
                failure.property,
                failure.kind
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CompositionError", "invalid lifecycle call"))
                .body(body)
        }
        CompositionError::LifecycleShortFormRemoved {
            source_path,
            property,
            raw,
            rewrite,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Short-form lifecycle action <cyan>{}</cyan> in <cyan>`{property}`</cyan> \
                 in {file_link} has been removed.\n\n\
                 <b>Rewrite to positional form:</b> <cyan>{}</cyan>",
                code_span(raw),
                code_span(rewrite)
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "short-form action removed",
                ))
                .body(body)
                .hint(
                    "Use short form (`verb: value`) or long form (`verb: { param: value }`). \
                     `verb(args)` is no longer accepted.",
                )
        }
        CompositionError::LifecycleActionPlacement {
            source_path,
            property: _,
            action,
            event,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle action <cyan>`{action}`</cyan> is not valid in the \
                 <cyan>`{event}`</cyan> event in {file_link}."
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "lifecycle action not valid here",
                ))
                .body(body)
                .hint(if action == "shell" && event == "initialize" {
                    "Initialization is shell-free because it runs before preflight. Move the \
                     command to `start` or a later event; approval cannot override this rule."
                } else {
                    "Check the \"Where valid\" matrix in the lifecycle spec: only certain \
                     control actions are allowed in each event."
                })
        }
        CompositionError::LifecycleRenamedEvent {
            source_path,
            authored,
            replacement,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle event <cyan>`{authored}`</cyan> in {file_link} is Darkmatter's name \
                 for the event Claudine calls <cyan>`{replacement}`</cyan>."
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CompositionError", "renamed lifecycle event"))
                .body(body)
                .hint(format!("Rename the `{authored}:` key to `{replacement}:`."))
        }
        CompositionError::LifecycleMultipleLifecycleActions {
            source_path, property, ..
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle dictionary <cyan>`{property}`</cyan> in {file_link} contains more \
                 than one flow-control directive."
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "multiple lifecycle actions",
                ))
                .body(body)
                .hint(
                    "Keep one flow-control directive per dictionary, or split the actions \
                     into list items and guard each directive with its own `when`.",
                )
        }
        CompositionError::LifecycleActionOrder {
            source_path, property, ..
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Flow-control directive <cyan>`{property}`</cyan> in {file_link} ends the \
                 event, so it must be the last item in its list."
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "lifecycle action must be last",
                ))
                .body(body)
                .hint(
                    "A flow-control directive ends the whole event, so anything after it in \
                     the same list would never run. Move it to the end of the list, or guard \
                     it with `when`.",
                )
        }
        CompositionError::LifecycleInvalidArgs {
            source_path,
            property,
            action,
            message,
            ..
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle action <cyan>`{action}`</cyan> in <cyan>`{property}`</cyan> in \
                 {file_link} has invalid arguments.\n\n{message}"
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "invalid lifecycle action arguments",
                ))
                .body(body)
        }
        CompositionError::LifecycleInvalidDuration {
            source_path,
            property,
            event,
            source,
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "The delay at <cyan>`{property}`</cyan> in the <cyan>`{event}`</cyan> event in \
                 {file_link} is not a usable duration: {source}."
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("CompositionError", "invalid recovery delay"))
                .body(body)
                .hint("Write a positive number with a unit, such as `30s`, `2 min`, or `1 hour`.")
        }
        CompositionError::LifecycleErrNotAvailable {
            source_path,
            property,
            event,
            ..
        } => {
            let file_link = render_file_link(source_path);
            let body = format!(
                "Lifecycle property <cyan>`{property}`</cyan> in {file_link} references the \
                 <cyan>`err`</cyan> global in the <cyan>`{event}`</cyan> event, which never \
                 carries an error."
            );
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "`err` not available in this event",
                ))
                .body(body)
                .hint(
                    "Use `err` only in `blocked`, `failure`, or `finalize` (where it is \
                     optional). To reference a frontmatter property named `err`, write \
                     `fm.err` explicitly.",
                )
        }
        CompositionError::InvalidFileReference { context, source } => {
            let FileReferenceContext {
                source_path,
                event,
                property,
                reference,
                hint,
            } = context.as_ref();
            let file_link = render_file_link(source_path);
            let surface = match event {
                Some(event) => format!(
                    "<cyan>`{property}`</cyan> in the <cyan>`{event}`</cyan> event of {file_link}"
                ),
                None => format!("<cyan>`{property}`</cyan> in {file_link}"),
            };
            // The resolver's message can carry its own `hint:` row.
            let mut body = vec![
                Prose::new(format!(
                    "Cannot resolve <cyan>{}</cyan>, referenced by {surface}.",
                    code_span(reference),
                )),
                rows(Prose::escape_text_outside_code_spans(&source.to_string())),
            ];
            // Enumerate the ordered plan only when the resolver tried more than
            // one candidate: the single-candidate `Display` above already names
            // its one path, so a "Tried:" list adds information solely for an
            // implicit reference that fell through source- then
            // repository-relative candidates (spec §D8).
            let candidates = source.resolution_candidates();
            if candidates.len() >= 2 {
                let mut tried = String::from("Tried:");
                for (index, probed) in candidates.iter().enumerate() {
                    let path = biscuit_file::to_forward_slash_string(probed.candidate().path());
                    tried.push_str(&format!("\n  {}. {}", index + 1, Prose::escape_text(&path)));
                }
                body.push(rows(tried));
            }
            StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "CompositionError",
                    "Unresolvable file reference",
                ))
                .body(body)
                .hint(escape_prose_path(hint))
        }
        // The dispatcher only routes lifecycle-family variants here.
        _ => unreachable!("non-lifecycle CompositionError routed to lifecycle renderer"),
    }
}

/// Human-readable label for the late-binding surface that raised a
/// [`CompositionError::LifecycleEvaluationError`].
///
/// `surface` is the raised
/// [`LifecycleErrorInfo::variant`](crate::composition::lifecycle_context::LifecycleErrorInfo::variant):
/// `when` for a guard, `interpolation` for a communication/action string, or an
/// action verb (`shell`, `set_frontmatter`, …) for a side-effect argument.
fn lifecycle_evaluation_surface_label(surface: &str) -> String {
    match surface {
        "when" => "the `when:` guard".to_string(),
        "interpolation" => "an interpolated string".to_string(),
        verb => format!("the `{verb}` action value"),
    }
}

fn set_shape_block(
    source_path: &std::path::Path,
    property: &str,
    path: &str,
    title: &'static str,
    explanation: &str,
) -> StatusBlock {
    let file_link = render_file_link(source_path);
    let body = format!(
        "Lifecycle action <cyan>`set`</cyan> at <cyan>`{property}.{path}`</cyan> in \
         {file_link} is not valid.\n\n{explanation}"
    );
    StatusBlock::new(StatusState::Error)
        .error_header(ErrorHeader::new("CompositionError", title))
        .body(body)
        .hint("Use only the mapping form: `set: {property: value}`.")
}

/// How a `LifecycleWith*` status block names the `with`'s owner.
fn with_owner_label(property: &str) -> &'static str {
    if overlay_directive(property).is_some() { "Lifecycle overlay" } else { "Task input" }
}
