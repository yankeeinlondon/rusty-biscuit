//! Authoring errors the lifecycle parser and its static validators raise.
//!
//! Every variant names the authored path of the offending node so a host can
//! point its diagnostic at the right line. A host that keeps its own error
//! catalog maps each variant onto its twin field by field; the `Display` text
//! is part of that contract and is not reworded casually.

use std::path::{Path, PathBuf};

use thiserror::Error;

use crate::markdown::compose::expression::ParseError;

pub use super::shape_rule::{RemovedRule, ShapeFault, ShapeRule};

/// Lower-layer cause of an `action_value_to_expr` failure.
///
/// Carried as the optional typed `#[source]` of
/// [`LifecycleError::LifecycleActionInvalidLongForm`] so a handler can recover
/// the concrete [`ParseError`] through [`std::error::Error::source`] instead of
/// re-parsing the flattened message, whether the failing expression was a
/// whole value or one span of mixed text. The
/// [`Invalid`](ActionExprError::Invalid) arm carries the genuinely-prose
/// rejections (a null, an unsupported number, or object/array scalar data)
/// that never had a typed lower cause.
///
/// `Display` is byte-identical to the strings `action_value_to_expr` built
/// before the cause was typed — typing an error is not a licence to reword it.
#[derive(Error, Debug)]
pub enum ActionExprError {
    /// A whole-value `{{ … }}` interpolation span did not parse.
    ///
    /// Boxed to keep `ActionExprError` (and thus the unboxed
    /// `LifecycleActionInvalidLongForm` source slot) small — [`ParseError`]
    /// is the heavy member. The unboxed enum keeps the field downcastable
    /// while the boxed payload keeps host error enums under
    /// `clippy::result_large_err`.
    #[error("whole-value expression is not valid: {0}")]
    Parse(#[from] Box<ParseError>),
    /// A `{{ … }}` span inside mixed text (`"status {{ fm. }}"`) did not
    /// parse. The text stays a literal template; only its spans' syntax is
    /// checked, so nothing is evaluated.
    ///
    /// Boxed whole so `Option<ActionExprError>` stays 24 bytes: unboxed, this
    /// arm made `LifecycleActionInvalidLongForm` 136 bytes on Windows (whose
    /// `PathBuf` is 8 bytes wider), past `clippy::result_large_err`'s 128.
    /// `transparent` keeps the `Display` text and makes the next
    /// [`source`](std::error::Error::source) the [`ParseError`].
    #[error(transparent)]
    SpanParse(Box<SpanParseError>),
    /// A scalar shape that cannot become an action expression at all.
    #[error("{0}")]
    Invalid(String),
    /// A `set` value written as a whole-value `$( … )` breaks the
    /// shell-value grammar. Classified as `shell/malformed`, never as a
    /// lifecycle shape.
    #[error(transparent)]
    ShellValue(Box<ShellValueError>),
}

/// The payload of [`ActionExprError::ShellValue`].
#[derive(Error, Debug)]
#[error("{message}")]
pub struct ShellValueError {
    /// The authored path of the value, e.g. `start[0].set.branch`.
    pub property: String,
    /// The value as authored.
    pub command: String,
    /// The shell parser's native message.
    pub message: String,
    /// The grammar rule broken, which an event sends in place of `message`.
    pub syntax: crate::markdown::compose::shell_expansion::ShellSyntax,
}

/// The payload of [`ActionExprError::SpanParse`].
#[derive(Error, Debug)]
#[error("interpolation span `{{{{ {expression} }}}}` is not valid: {source}")]
pub struct SpanParseError {
    /// The span's inner expression text, as authored.
    pub expression: String,
    /// The Darkmatter parse failure.
    #[source]
    pub source: ParseError,
}

/// A lifecycle authoring error: the stack, an item, or an action does not
/// follow the lifecycle grammar.
///
/// Raised before anything runs. Hosts that keep a diagnostic catalog convert
/// each variant into a same-named twin carrying the same fields and the same
/// `Display` text.
#[derive(Error, Debug)]
pub enum LifecycleError {
    /// A lifecycle frontmatter property has an invalid value.
    #[error("invalid lifecycle property `{property}`: {message}")]
    LifecycleInvalid {
        /// The frontmatter property that failed to parse (e.g. `"success"`).
        property: String,
        /// The underlying deserialization error message.
        message: String,
        /// The source file whose frontmatter contained the invalid property.
        source_file: Box<Path>,
        /// The unknown field name extracted from the serde error (e.g. `"speak"`).
        unknown_field: Option<String>,
        /// The valid field names, when the error is an unknown field.
        expected_fields: Vec<String>,
        /// The grammar rule broken, when the failure is not an unknown field.
        fault: ShapeFault,
    },

    /// One lifecycle dictionary holds both `say` and its alias `speak`.
    ///
    /// The two keys name the same canonical verb, and a dictionary holds each
    /// canonical verb at most once. Carries the dictionary's authored path.
    #[error("lifecycle dictionary `{0}` has both `say` and `speak`; they are the same verb, so use one")]
    LifecycleSayConflict(String),

    /// A lifecycle `effect` action names an unknown sound effect.
    ///
    /// Carries the action's authored path and the name.
    #[error("lifecycle property `{0}` references unknown sound effect `{1}`")]
    LifecycleUnknownEffect(String, String),

    /// A single-pass lifecycle expression authors a `{{ … }}` span inside a
    /// quoted string literal.
    ///
    /// A whole-value communication field, a `when`/`while`/`until` predicate, a
    /// stack action operand, and a `proxy … with` value are each evaluated
    /// exactly once, so the nested span can never interpolate: it would reach
    /// the side effect as raw text.
    #[error(
        "lifecycle property `{property}` nests `{nested}` inside the string literal {literal} ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleNestedSpanInLiteral {
        /// The prompt file whose lifecycle frontmatter holds the literal.
        source_path: Box<Path>,
        /// Authored lifecycle path, e.g. `success[0].say.text` or
        /// `finalize[0].when`.
        property: String,
        /// The authored literal, quotes included.
        literal: String,
        /// The nested span as authored, e.g. `{{ctx.repo_name}}`.
        nested: String,
        /// The complete bare-expression rewrite from Darkmatter's lint, when
        /// one can be proven equivalent. Illustrative: it carries no YAML
        /// quoting and no `{{ }}` wrapper.
        suggestion: Option<String>,
    },

    /// A lifecycle expression makes a call the design-time check proves
    /// wrong (category 5): the same verdict that rejects the call in the body,
    /// before any lifecycle event or expression runs, in every branch.
    #[error(
        "lifecycle `{property}` calls a function with an argument that can never bind ({source_path}): {source}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleCallRejected {
        /// The prompt file whose lifecycle frontmatter holds the call.
        source_path: Box<Path>,
        /// Authored lifecycle path of the surface, e.g. `success[0].say.text`
        /// or `finalize[0].when`.
        property: String,
        /// The expression holding the call, as authored.
        expression: String,
        /// The call's shared category 5 record: the code, message, types,
        /// and authored position DMLS reports for the same call.
        diagnostic: Box<crate::markdown::compose::expression::Diagnostic>,
        /// The lifecycle call warnings found before the rejected call, in
        /// the order a successful check returns them; a failure report
        /// shows them before the rejection.
        earlier: Vec<crate::markdown::compose::ComposeWarning>,
        /// Always [`ExpressionError::CallCheck`](crate::markdown::compose::expression::ExpressionError::CallCheck).
        #[source]
        source: Box<crate::markdown::compose::expression::ExpressionError>,
    },

    /// A frontmatter document uses removed lifecycle grammar.
    ///
    /// Covers the retired spellings the lifecycle parser sees: the `stack:`
    /// key, the `action:` item aggregator (including the `{action: verb, …}`
    /// discriminator map), `say_first`, and the communication
    /// `message`/`sound`/`route` parameters. There is no acceptance period:
    /// the old spelling never runs.
    #[error(
        "`{path}` uses the removed `{removed}` grammar ({source_path}); {replacement}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    RemovedGrammar {
        /// The document that holds the removed spelling.
        source_path: Box<Path>,
        /// The authored path of the removed spelling, e.g. `start.stack`,
        /// `failure[0].say.message`, or `loop.while`.
        path: String,
        /// The removed spelling, e.g. `stack`, `say_first`, `_loop_count`.
        removed: String,
        /// What to write instead.
        replacement: String,
        /// Which removed spelling this is; an event sends its token in
        /// place of `replacement`.
        rule: RemovedRule,
        /// The verb the removed spelling named or sat under, when it has one.
        action: Option<String>,
    },

    /// A lifecycle stack, item, or body has an invalid shape (wrong type, an
    /// empty explicit branch, an orphan `then`/`else`, a sixth nesting level,
    /// a misplaced `no_error`, and so on).
    #[error(
        "invalid lifecycle stack item in `{property}` ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleStackInvalidShape {
        /// The prompt file whose lifecycle frontmatter held the malformed stack.
        source_path: Box<Path>,
        /// The authored path of the offending node (e.g. `start[0].then`).
        property: String,
        /// Human-readable description of the shape problem.
        message: String,
        /// The grammar rule broken.
        fault: ShapeFault,
    },

    /// A lifecycle `when:` condition failed to parse.
    ///
    /// The typed sibling of [`LifecycleStackInvalidShape`]: it shares that
    /// variant's `Display` (`message` keeps the prose) and adds the
    /// recoverable source.
    ///
    /// [`LifecycleStackInvalidShape`]: LifecycleError::LifecycleStackInvalidShape
    #[error(
        "invalid lifecycle stack item in `{property}` ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleWhenExpressionInvalid {
        /// The prompt file whose lifecycle frontmatter held the condition.
        source_path: Box<Path>,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// Human-readable description of the parse failure.
        message: String,
        /// The typed expression parse failure.
        #[source]
        source: ParseError,
    },

    /// A bare lifecycle action list item failed to parse (an empty verb).
    #[error(
        "invalid lifecycle action `{raw}` in `{property}` ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleActionInvalidShortForm {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The raw short-form string exactly as authored.
        raw: String,
        /// Human-readable parse failure description.
        message: String,
    },

    /// A long-form lifecycle action supplied an unknown field, wrong value
    /// type, or missing required parameter.
    #[error(
        "invalid lifecycle action `{action}` in `{property}` ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleActionInvalidLongForm {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The action verb (e.g. `"set_frontmatter"`, `"shell"`).
        action: String,
        /// Human-readable description of the long-form problem.
        message: String,
        /// The grammar rule broken.
        fault: ShapeFault,
        /// Typed cause when the failure came from converting an action value
        /// into an expression (`action_value_to_expr`). `None` for the
        /// shape failures — missing parameter, unknown key, wrong value type —
        /// that never had a lower cause.
        #[source]
        source: Option<ActionExprError>,
    },

    /// A lifecycle action verb is not recognized at parse time.
    #[error(
        "unknown lifecycle action `{verb}` in `{property}` ({source_path}){rewrite}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleUnknownVerb {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The unrecognized verb.
        verb: String,
        /// Did-you-mean rewrite, empty when no suggestion is available.
        rewrite: String,
    },

    /// A positional lifecycle action received a direct YAML map value.
    ///
    /// Object-valued side-effect arguments must be passed through a whole-value
    /// `{{ … }}` interpolation span; direct nested YAML objects are rejected.
    #[error(
        "lifecycle action `{verb}` in `{property}` received an object value where a scalar or array is expected; \
         pass object data through a whole-value `{{{{ ... }}}}` interpolation ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleObjectDataThroughInterpolationPositional {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The action verb.
        verb: String,
    },

    /// The removed positional lifecycle `set: [key, value]` form was used.
    #[error(
        "lifecycle `{property}.{path}` uses the removed positional `set` form ({source_path}); \
         use `set: {{property: value}}`",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleSetPositionalRemoved {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the node that holds the `set` verb (e.g.
        /// `start[0]`, `start` for a root dictionary, or a task's
        /// `tasks[0].side_effect`).
        property: String,
        /// The `set`-rooted path below `property`.
        path: String,
    },

    /// Lifecycle `set:` received a non-mapping payload.
    #[error(
        "lifecycle `{property}.{path}` must be a mapping, got {actual} ({source_path}); \
         use `set: {{property: value}}`",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleSetNotMapping {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the node that holds the `set` verb (e.g.
        /// `start[0]`, `start` for a root dictionary, or a task's
        /// `tasks[0].side_effect`).
        property: String,
        /// The `set`-rooted path below `property`.
        path: String,
        /// The authored payload type or named unsupported whole-value form.
        actual: String,
    },

    /// A lifecycle `set:` destination key is empty or dynamic.
    #[error(
        "lifecycle `{property}.{path}` has invalid destination key `{key}`: {message} \
         ({source_path}); use literal non-empty keys in `set: {{property: value}}`",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleSetInvalidKey {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the node that holds the `set` verb.
        property: String,
        /// The deepest representable `set` path.
        path: String,
        /// The invalid key, verbatim.
        key: String,
        /// Why the key is invalid.
        message: String,
    },

    /// A key/value lifecycle action parameter received a direct YAML map value.
    ///
    /// Object-valued side-effect arguments must be passed through a whole-value
    /// `{{ … }}` interpolation span; direct nested YAML objects are rejected.
    #[error(
        "lifecycle action `{verb}` parameter `{param}` in `{property}` received an object value where a scalar is expected; \
         pass object data through a whole-value `{{{{ ... }}}}` interpolation ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleObjectDataThroughInterpolationParameter {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The action verb.
        verb: String,
        /// The parameter name.
        param: String,
    },

    /// A `with:` — a task's, or a `proxy`, `retry`, or `prep` directive's —
    /// was authored with something other than a YAML mapping (including
    /// `null`).
    #[error(
        "`{at}` must be a mapping, got {actual} ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path),
        at = with_property_path(property, path)
    )]
    LifecycleWithNotMapping {
        /// The file that authored the `with`.
        source_path: Box<Path>,
        /// The authored path of the `with`'s owner: the action (e.g.
        /// `failure[0].retry`) or the task (`sequence[1]`; empty for the task
        /// an external `kind: task` file is).
        property: String,
        /// The `with`-rooted path below the action (`with`). Joined to
        /// `property` for the rendered property path.
        path: String,
        /// The JSON type name of the authored value.
        actual: String,
    },

    /// A `with` overlay was supplied as a single whole-mapping interpolation
    /// (`with: "{{ payload }}"`) rather than explicit keys.
    #[error(
        "`{at}` cannot be supplied as a whole-mapping interpolation `{raw}` ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path),
        at = with_property_path(property, path)
    )]
    LifecycleWithWholeMapping {
        /// The file that authored the `with`.
        source_path: Box<Path>,
        /// The authored path of the `with`'s owner (action or task).
        property: String,
        /// The `with`-rooted path below the action.
        path: String,
        /// The authored string, verbatim.
        raw: String,
    },

    /// A `with` overlay key carries an interpolation span. Keys name target
    /// frontmatter properties and are never interpolated.
    #[error(
        "`{at}` has a dynamic key `{key}`; `with:` keys must be static strings ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path),
        at = with_property_path(property, path)
    )]
    LifecycleWithDynamicKey {
        /// The file that authored the `with`.
        source_path: Box<Path>,
        /// The authored path of the `with`'s owner (action or task).
        property: String,
        /// The `with`-rooted path below the action. It gains a trailing
        /// `.{key}` segment only when the key is a safe path segment — a
        /// dotted path built from an unrepresentable key would point at a
        /// property that does not exist.
        path: String,
        /// The offending key, verbatim.
        key: String,
    },

    /// A `with` overlay was authored on an action that does not take one.
    ///
    /// Only `proxy`, `retry`, and `prep` accept `with`.
    #[error(
        "lifecycle action `{verb}` in `{property}` does not accept a `with` overlay; \
         `with` is only valid on `proxy`, `retry`, and `prep` ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleWithUnsupported {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the action (e.g. `failure[0].resume`).
        property: String,
        /// The action verb that received the overlay.
        verb: String,
    },

    /// A positional lifecycle action received the wrong number of arguments.
    #[error(
        "lifecycle action `{verb}` in `{property}` has the wrong arity ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleWrongArity {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The action verb.
        verb: String,
        /// Human-readable arity description.
        message: String,
        /// The arity rule broken, with the counts it admits.
        fault: ShapeFault,
    },

    /// A variadic expression-function action was authored in long form.
    ///
    /// Variadic functions (`and`, `or`) have no deterministic named-parameter
    /// mapping, so they reject the `verb: { param: value }` shape.
    #[error(
        "lifecycle expression function `{verb}` in `{property}` does not support long form; \
         use the positional array form (`{verb}: [...]`) ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleExpressionFunctionKeyValueUnsupported {
        /// The prompt file whose frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The variadic expression-function verb.
        verb: String,
    },

    /// An action was used in a forbidden event: a shell in `initialize`, or
    /// a lifecycle control outside its placement matrix.
    #[error(
        "lifecycle action `{action}` is not valid in the `{event}` event ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleActionPlacement {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The rejected action verb (e.g. `"skip"`, `"retry"`).
        action: String,
        /// The event name the action was placed in (e.g. `"start"`).
        event: String,
    },

    /// A document run by a host that renamed a Darkmatter event authors the
    /// Darkmatter spelling (`composed:` where the host says `start:`).
    #[error(
        "lifecycle event `{authored}` is named `{replacement}` by this host; write `{replacement}:` instead ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleRenamedEvent {
        /// The prompt file whose frontmatter holds the key.
        source_path: Box<Path>,
        /// The authored Darkmatter spelling (e.g. `"composed"`).
        authored: String,
        /// The host's spelling of the same event (e.g. `"start"`).
        replacement: String,
    },

    /// One lifecycle dictionary holds more than one flow-control directive.
    #[error(
        "lifecycle dictionary `{property}` has more than one flow-control directive; \
         at most one is allowed per dictionary ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleMultipleLifecycleActions {
        /// The prompt file whose lifecycle frontmatter held the dictionary.
        source_path: Box<Path>,
        /// The authored path of the dictionary (e.g. `start[0]`).
        property: String,
    },

    /// An unconditional flow-control directive is followed by another item in
    /// the same list.
    #[error(
        "flow-control directive `{property}` must be the last item in its list ({source_path})",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleActionOrder {
        /// The prompt file whose lifecycle frontmatter held the list.
        source_path: Box<Path>,
        /// The authored path of the directive (e.g. `success[0].stop`).
        property: String,
    },

    /// A lifecycle action received the wrong number or type of arguments,
    /// such as a negative `retry` count or a `proxy` without its target.
    #[error(
        "lifecycle action `{action}` in `{property}` has invalid arguments ({source_path}): {message}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleInvalidArgs {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the offending action or node (e.g. `start[1].shell`).
        property: String,
        /// The action verb (e.g. `"retry"`, `"proxy"`).
        action: String,
        /// Human-readable description of the argument problem.
        message: String,
        /// The grammar rule broken.
        fault: ShapeFault,
    },

    /// A `retry` or `resume` delay is not a positive duration. Raised while
    /// preparing a literal and when a computed delay is evaluated, so the bad
    /// action never becomes a recovery.
    #[error(
        "`{property}` in the `{event}` event is not a usable delay ({source_path}): {source}",
        source_path = biscuit_file::to_forward_slash_string(source_path)
    )]
    LifecycleInvalidDuration {
        /// The prompt file whose lifecycle frontmatter held the action.
        source_path: Box<Path>,
        /// The authored path of the delay operand (e.g. `failure[0].resume.delay`).
        property: String,
        /// The lifecycle event holding the action, as authored.
        event: String,
        /// Why the value is not a positive duration.
        source: super::duration::PositiveDurationError,
    },

    /// An action written as a call scalar (`set_frontmatter(spec, 'k', [])`)
    /// does not parse, is not one call, or does not bind its verb.
    #[error(transparent)]
    Call(Box<LifecycleCallFailure>),
}

/// Why a lifecycle call scalar was refused, with where it was written.
///
/// Every span is a byte range into [`Self::authored`], the decoded scalar;
/// `None` when no range inside it is proven, so a host anchors the whole
/// action.
#[derive(Error, Debug, Clone, PartialEq)]
#[error(
    "lifecycle action `{authored}` in `{property}` {kind} ({source_path})",
    authored = authored.trim(),
    source_path = biscuit_file::to_forward_slash_string(source_path)
)]
pub struct LifecycleCallFailure {
    /// The document whose lifecycle frontmatter holds the call.
    pub source_path: PathBuf,
    /// The authored path of the scalar, e.g. `initialize[0]`.
    pub property: String,
    /// The lifecycle event (or `loop`) whose stack holds the call.
    pub event: String,
    /// The decoded scalar as authored.
    pub authored: String,
    /// What is wrong.
    pub kind: LifecycleCallFailureKind,
    /// The offending range: a token, an operand, or a zero-width insertion
    /// point.
    pub span: Option<std::ops::Range<usize>>,
}

/// What is wrong with a lifecycle call scalar.
#[derive(Error, Debug, Clone, PartialEq)]
pub enum LifecycleCallFailureKind {
    /// The scalar is not a valid expression.
    #[error("is not a valid expression: {0}")]
    Malformed(ParseError),
    /// The scalar is a valid expression but not one unwrapped call: an
    /// operator, a property lookup, parentheses around the call, or a
    /// callback operand.
    #[error("is not a single call; an action is one call such as `info('done')`")]
    Shape,
    /// The call supplies too few or too many operands for every signature of
    /// its verb.
    #[error("{}", arity_message(.verb, *.supplied, *.too_many, .signatures))]
    Arity {
        #[allow(missing_docs)]
        verb: String,
        /// How many operands the call supplied.
        supplied: usize,
        /// The fewest operands any signature takes.
        minimum: usize,
        /// The most operands any signature takes; `None` for a rest
        /// parameter.
        maximum: Option<usize>,
        /// Each signature of the verb, as displayed.
        signatures: Vec<String>,
        /// Whether the call supplied too many operands rather than too few.
        too_many: bool,
        /// The verb's options a mapping can name but a call cannot, for a
        /// call with too many operands.
        mapping_options: Vec<String>,
    },
    /// A literal operand has a type its parameter never accepts.
    #[error("passes {actual} as operand {} (`{parameter}`) of `{verb}`, which takes {expected}", .index + 1)]
    ArgumentType {
        #[allow(missing_docs)]
        verb: String,
        /// The signature the operand was checked against.
        signature: String,
        /// The 0-based operand position.
        index: usize,
        /// The parameter's name.
        parameter: String,
        /// The type the parameter takes.
        expected: String,
        /// The type the literal has.
        actual: String,
    },
    /// A `set` call's destination is not a string literal.
    #[error("computes its `set` destination; the first operand of `set(…)` must be a string literal")]
    SetDestination,
    /// A `shell` call's command reads a value that has none when commands
    /// are approved; `read` is that refused read, the event's cause.
    #[error("builds its command from `{}`, which has no value when commands are approved", .read.path)]
    LateBoundShell {
        #[allow(missing_docs)]
        read: Box<crate::markdown::compose::expression::binding::UnavailableBinding>,
    },
}

fn arity_message(verb: &str, supplied: usize, too_many: bool, signatures: &[String]) -> String {
    let problem = if too_many { "too many" } else { "too few" };
    format!("passes {problem} operands to `{verb}` ({supplied}); it takes {}", signatures.join(" | "))
}

impl LifecycleCallFailure {
    /// The registered event code this failure is reported under.
    pub fn code(&self) -> &'static str {
        match &self.kind {
            LifecycleCallFailureKind::Malformed(_) => "expression/malformed",
            LifecycleCallFailureKind::Shape => "lifecycle/invalid-value/call-shape",
            LifecycleCallFailureKind::Arity { too_many: true, .. } => "expression/arguments/too-many",
            LifecycleCallFailureKind::Arity { too_many: false, .. } => "expression/arguments/missing",
            LifecycleCallFailureKind::ArgumentType { .. } => "expression/arguments/invalid-type",
            LifecycleCallFailureKind::SetDestination => "lifecycle/invalid-value/set-destination",
            LifecycleCallFailureKind::LateBoundShell { .. } => "lifecycle/not-allowed/shell-call",
        }
    }

    /// The typed facts of [`Self::code`]'s template. `mapping_options` is
    /// sent only when the verb has options a call cannot pass.
    pub fn facts(&self) -> serde_json::Value {
        use serde_json::json;
        let authored = self.authored.trim();
        match &self.kind {
            LifecycleCallFailureKind::Malformed(error) => {
                let mut detail = json!({
                    "reason": "parse", "property": self.property, "event": self.event, "expression": authored, "via": "frontmatter",
                });
                if let Some(detail) = detail.as_object_mut() {
                    crate::markdown::compose::directive_failure::write_syntax_facts(&error.failure, detail);
                }
                detail
            }
            LifecycleCallFailureKind::Shape => json!({"reason": "call_shape", "property": self.property, "event": self.event}),
            LifecycleCallFailureKind::Arity { verb, supplied, minimum, maximum, signatures, mapping_options, .. } => {
                let mut detail = json!({
                    "reason": "arity", "name": verb, "argument_count": supplied, "minimum": minimum,
                    "signatures": signatures, "property": self.property, "event": self.event, "expression": authored,
                    "via": "frontmatter",
                });
                if let Some(maximum) = maximum {
                    detail["maximum"] = (*maximum).into();
                }
                if !mapping_options.is_empty() {
                    detail["mapping_options"] = json!(mapping_options);
                }
                detail
            }
            LifecycleCallFailureKind::ArgumentType { verb, signature, index, parameter, expected, actual } => json!({
                "reason": "type", "name": verb, "signatures": [signature], "property": self.property, "event": self.event,
                "expression": authored, "via": "frontmatter",
                "arguments": [{
                    "signature": signature, "parameter": parameter, "position": index + 1,
                    "expected_type": expected, "actual_type": actual,
                }],
            }),
            LifecycleCallFailureKind::SetDestination => json!({
                "reason": "set_destination", "property": self.property, "event": self.event, "action": "set",
            }),
            LifecycleCallFailureKind::LateBoundShell { read } => json!({
                "reason": "late_bound_shell_call", "property": self.property, "event": self.event, "action": "shell",
                "name": read.path,
            }),
        }
    }

    /// The refused read a [`LifecycleCallFailureKind::LateBoundShell`] reports
    /// as its cause.
    pub fn refused_read(&self) -> Option<crate::markdown::compose::expression::ExpressionError> {
        use crate::markdown::compose::expression::{ExpressionError, binding::BindingError};
        match &self.kind {
            LifecycleCallFailureKind::LateBoundShell { read } => {
                Some(ExpressionError::Binding(Box::new(BindingError::Unavailable(read.clone()))))
            }
            _ => None,
        }
    }

    /// The authored site of this call in `source`, the loaded text of
    /// [`Self::source_path`] (named `file` in the site): a Markdown
    /// document's frontmatter, or a whole YAML file when `markdown` is
    /// false. The site marks the action's property, and its caret is the
    /// failure's span when the scalar there still decodes to
    /// [`Self::authored`] and the span projects into it. An alias or an
    /// unproven projection keeps the property anchor alone. `None` when
    /// `source` does not write the property.
    pub fn located_site(
        &self,
        file: Option<PathBuf>,
        source: std::sync::Arc<str>,
        markdown: bool,
    ) -> Option<crate::user_events::source::CapturedSite> {
        use crate::user_events::source::{CapturedSite, authored_path};
        let path = authored_path(&self.property)?;
        let site = if markdown {
            CapturedSite::frontmatter_property(file, std::sync::Arc::clone(&source), &path)?
        } else {
            CapturedSite::data_property(file, std::sync::Arc::clone(&source), &path)?
        };
        let Some(span) = self.span.clone() else { return Some(site) };
        let Some(segments) = value_path(&self.property) else { return Some(site) };
        let locate = if markdown { crate::markdown::compose::locate_frontmatter_span } else { crate::markdown::compose::locate_yaml_span };
        // For a scalar that does not decode to the parsed text, the locator
        // returns an alias token whole, which is the use site and not a range
        // inside the call.
        let projected = locate(&source, segments, &self.authored, span)
            .filter(|range| !source.get(range.clone()).is_some_and(|text| text.starts_with('*')));
        Some(match projected {
            Some(range) => site.with_caret(range.start),
            None => site,
        })
    }
}

/// The frontmatter path of an authored property such as `start[0]` or
/// `sequence[1].group.failure[0]`: dotted keys and bracketed list indexes.
/// `None` for a property written with a quoted key, which no call site uses.
fn value_path(property: &str) -> Option<Vec<crate::markdown::compose::value_origin::ValuePathSegment>> {
    use crate::markdown::compose::value_origin::ValuePathSegment;
    let mut segments = Vec::new();
    for part in property.split('.') {
        let (key, mut indexes) = part.split_once('[').unwrap_or((part, ""));
        if !key.is_empty() {
            segments.push(ValuePathSegment::Key(key.to_string()));
        }
        while !indexes.is_empty() {
            let (index, rest) = indexes.split_once(']')?;
            segments.push(ValuePathSegment::Index(index.parse().ok()?));
            indexes = rest.strip_prefix('[').unwrap_or(rest);
        }
    }
    (!segments.is_empty()).then_some(segments)
}

impl LifecycleError {
    /// The design-time verdict of a call this error rejects, when it is a
    /// [`LifecycleError::LifecycleCallRejected`].
    pub fn rejected_call(&self) -> Option<&crate::markdown::compose::expression::CallCheck> {
        match self {
            Self::LifecycleCallRejected { source, .. } => match source.as_ref() {
                crate::markdown::compose::expression::ExpressionError::CallCheck(check) => Some(check),
                _ => None,
            },
            _ => None,
        }
    }

    /// The shared record of the call this error rejects, when it is a
    /// [`LifecycleError::LifecycleCallRejected`].
    pub fn call_diagnostic(&self) -> Option<&crate::markdown::compose::expression::Diagnostic> {
        match self {
            Self::LifecycleCallRejected { diagnostic, .. } => Some(diagnostic),
            _ => None,
        }
    }

    /// The lifecycle call warnings found before the call this error rejects;
    /// empty for any other error.
    pub fn earlier_warnings(&self) -> &[crate::markdown::compose::ComposeWarning] {
        match self {
            Self::LifecycleCallRejected { earlier, .. } => earlier,
            _ => &[],
        }
    }
}

/// The rendered property path of a `with`: `{property}.{path}`, or `path`
/// alone for an owner with no path of its own.
#[doc(hidden)]
pub fn with_property_path(property: &str, path: &str) -> String {
    if property.is_empty() { path.to_string() } else { format!("{property}.{path}") }
}

/// Why an event-time lifecycle expression failed.
///
/// The `Err` type of an executor's expression layer: `when:` guards,
/// interpolation, control-argument evaluation, and side-effect argument
/// evaluation all fail through it. Every arm reaches the envelope boundary
/// ([`LifecycleErrorInfo::from_expr_error_with`]), so the typed value is
/// projected once rather than pre-flattened into prose at each raise site.
///
/// The lower-layer arms are `transparent`: they *replace* the concrete error
/// in the chain rather than adding a hop to it, so a handler recovers the stage
/// by downcasting to this enum and matching its arm.
///
/// The heavy members are boxed to keep the enum (and the `Result`s carrying it)
/// small — `clippy::result_large_err` fires on these hot helpers otherwise.
///
/// [`LifecycleErrorInfo::from_expr_error_with`]: super::context::LifecycleErrorInfo::from_expr_error_with
#[derive(Debug, Error)]
pub enum LifecycleExprError {
    /// A parsed expression could not be evaluated.
    #[error(transparent)]
    Evaluate(#[from] Box<crate::markdown::compose::expression::ExpressionError>),

    /// Event-time interpolation (subtree compose) raised.
    #[error(transparent)]
    Compose(#[from] Box<crate::markdown::MarkdownError>),

    /// A failure the expression layer describes itself, with no lower-layer
    /// error in hand: a control argument of the wrong shape, or template syntax
    /// in a `proxy.with` value that becomes the target's lifecycle
    /// configuration.
    #[error("{0}")]
    Prose(String),

    /// A lifecycle value that breaks a rule of the lifecycle grammar when
    /// it is evaluated. `message` is for `Display`; an event sends `rule`.
    #[error("{message}")]
    Rule {
        #[allow(missing_docs)]
        message: String,
        #[allow(missing_docs)]
        rule: LifecycleValueRule,
    },

    /// The request's file-resolution context failed validation. Boxed like
    /// its siblings: unboxed, its `PathBuf` made this enum too large for
    /// `clippy::result_large_err` on Windows.
    #[error(transparent)]
    Context(Box<crate::markdown::compose::ContextBuildError>),
}

impl From<crate::markdown::compose::ContextBuildError> for LifecycleExprError {
    fn from(error: crate::markdown::compose::ContextBuildError) -> Self {
        LifecycleExprError::Context(Box::new(error))
    }
}

/// The rule an evaluated lifecycle value breaks, with the text that breaks
/// it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LifecycleValueRule {
    /// A `$( … )` shell value outside a `set` action; `value` is as authored.
    ShellValueOutsideSet { value: String },
    /// A control argument that is not a number; `value` is what it became.
    NotANumber { value: String },
    /// A control argument that is negative or fractional.
    NotAWholeNumber { value: String },
    /// A control argument that takes text, such as a delay, evaluated to
    /// another type; `value` is what it became.
    NotAString { value: String },
    /// Template syntax `found` in the `with` key `key`, which becomes the
    /// target's lifecycle configuration.
    TemplateInConfiguration { key: String, found: String },
}

impl LifecycleValueRule {
    /// Writes `value_rule` and the rule's operands into an event's `detail`.
    pub(crate) fn write_facts(&self, detail: &mut serde_json::Map<String, serde_json::Value>) {
        let (token, facts): (&str, Vec<(&str, &String)>) = match self {
            Self::ShellValueOutsideSet { value } => ("shell_value_outside_set", vec![("value", value)]),
            Self::NotANumber { value } => ("not_a_number", vec![("value", value)]),
            Self::NotAWholeNumber { value } => ("not_a_whole_number", vec![("value", value)]),
            Self::NotAString { value } => ("not_a_string", vec![("value", value)]),
            Self::TemplateInConfiguration { key, found } => ("template_in_configuration", vec![("name", key), ("found", found)]),
        };
        detail.insert("value_rule".to_string(), token.into());
        for (field, value) in facts {
            detail.insert(field.to_string(), value.clone().into());
        }
    }
}

/// Why a lifecycle action failed when no classified error says so. A
/// `lifecycle/failed` event sends it as `action_failure` with its operands,
/// in place of the failure's native message.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum ActionFault {
    /// The action reached side-effect dispatch without being one: the
    /// grammar and the dispatcher disagree.
    NotSideEffect,
    /// Pre-flight approved neither the command's bytes nor its shape.
    CommandNotApproved { command: String },
    CommandUnresolved,
    Interrupted,
    CancelledBeforeEdit,
    CancelledDuringEdit,
    NoLocalTarget { reference: String },
    RecursiveUnmatched { reference: String },
    BlankPath,
    PathType { actual_type: String },
    MissingArgument,
    UnknownEffect { name: String },
    /// The host runs no recovery directive.
    NoRecovery,
    /// `os_error` quotes the operating system.
    OutputWrite { os_error: String },
    /// `os_error` quotes the opener or the operating system, when either
    /// said why.
    OutputOpen { os_error: Option<String> },
    /// The file reference a side effect was given cannot name its target.
    /// `class` is the resolver's failure class and `rule` the resolver
    /// variant; `operand` is the one fact that variant proves.
    FileReference { reference: String, class: &'static str, rule: &'static str, operand: Option<(&'static str, String)> },
    /// The host owns `name`, so `set` cannot write it.
    ReservedKey { name: String },
    /// `name` would replace the host declaration `declaration`.
    DeclarationKey { name: String, declaration: String },
    /// A container failed because a child it ran failed, and the child's
    /// own occurrence was not kept.
    ChildFailed,
    /// A container's cleanup events failed after its children finished.
    CleanupFailed,
    /// An operating-system call the action made failed, and nothing
    /// narrower classifies it. `os_error` quotes the operating system.
    OperatingSystem { os_error: String },
}

impl ActionFault {
    /// The fault of a file reference the resolver refused, as `reference`
    /// was authored.
    #[must_use]
    pub fn file_reference(reference: impl Into<String>, error: &biscuit_file::FileReferenceError) -> Self {
        use biscuit_file::FileReferenceError as E;
        let operand = match error {
            E::MissingEnvironmentVariable { name } => Some(("variable", name.clone())),
            E::UnsupportedScheme { scheme, .. } => Some(("scheme", scheme.clone())),
            E::Io { source, .. } | E::CurrentDirectory(source) => Some(("os_error", source.to_string())),
            _ => None,
        };
        Self::FileReference {
            reference: reference.into(),
            class: crate::markdown::errors::resolution_failure_name(error.resolution_failure()),
            rule: crate::markdown::compose::report_diagnostics::document_events::file_reference_token(error),
            operand,
        }
    }

    /// Writes `action_failure` and the fault's operands into an event's
    /// `detail`.
    pub(crate) fn write_facts(&self, detail: &mut serde_json::Map<String, serde_json::Value>) {
        let mut put = |field: &str, value: &str| { detail.insert(field.to_string(), value.into()); };
        let token = match self {
            Self::NotSideEffect => "not_side_effect",
            Self::CommandNotApproved { command } => { put("command", command); "command_not_approved" }
            Self::CommandUnresolved => "command_unresolved",
            Self::Interrupted => "interrupted",
            Self::CancelledBeforeEdit => "cancelled_before_edit",
            Self::CancelledDuringEdit => "cancelled_during_edit",
            Self::NoLocalTarget { reference } => { put("reference", reference); "no_local_target" }
            Self::RecursiveUnmatched { reference } => { put("reference", reference); "recursive_unmatched" }
            Self::BlankPath => "blank_path",
            Self::PathType { actual_type } => { put("actual_type", actual_type); "path_type" }
            Self::MissingArgument => "missing_argument",
            Self::UnknownEffect { name } => { put("name", name); "unknown_effect" }
            Self::NoRecovery => "no_recovery",
            Self::OutputWrite { os_error } => { put("os_error", os_error); "output_write" }
            Self::OutputOpen { os_error } => {
                if let Some(os_error) = os_error { put("os_error", os_error); }
                "output_open"
            }
            Self::FileReference { reference, class, rule, operand } => {
                put("reference", reference);
                put("failure", class);
                put("reference_failure", rule);
                if let Some((field, value)) = operand { put(field, value); }
                "file_reference"
            }
            Self::ReservedKey { name } => { put("name", name); "reserved_key" }
            Self::DeclarationKey { name, declaration } => {
                put("name", name);
                put("declaration", declaration);
                "declaration_key"
            }
            Self::ChildFailed => "child_failed",
            Self::CleanupFailed => "cleanup_failed",
            Self::OperatingSystem { os_error } => { put("os_error", os_error); "operating_system" }
        };
        detail.insert("action_failure".to_string(), token.into());
    }
}

/// A failed action whose cause the host proved: `fault` is what a
/// `lifecycle/failed` event sends, and `message` is the native account for
/// `Display`.
///
/// A host returns it (boxed) from a seam that hands back an erased error,
/// such as [`LifecycleHost::commit_set`](super::executor::LifecycleHost::commit_set),
/// so the executor names the cause instead of the action alone.
#[derive(Error, Debug, Clone, PartialEq, Eq)]
#[error("{message}")]
pub struct ActionFaultError {
    #[allow(missing_docs)]
    pub message: String,
    #[allow(missing_docs)]
    pub fault: ActionFault,
}

impl ActionFaultError {
    /// The typed cause in `error`'s chain: a host's [`ActionFaultError`], or
    /// a file reference the resolver refused (which knows its own spelling).
    #[must_use]
    pub fn fault_in(error: &(dyn std::error::Error + 'static)) -> Option<ActionFault> {
        use biscuit_file::FileReferenceError as E;
        let mut current = Some(error);
        while let Some(error) = current {
            if let Some(typed) = error.downcast_ref::<Self>() { return Some(typed.fault.clone()); }
            if let Some(reference) = error.downcast_ref::<E>() {
                let authored = match reference {
                    E::UnsupportedScheme { reference, .. } | E::RepositoryEscape { reference, .. } | E::BoundaryEscape { reference, .. }
                    | E::ResolutionUnavailable { reference } | E::RelativeTreeEscape { reference, .. } => Some(reference.clone()),
                    _ => None,
                };
                // A variant that keeps no spelling cannot name the reference.
                return authored.map(|authored| ActionFault::file_reference(authored, reference));
            }
            current = error.source();
        }
        None
    }
}

impl LifecycleExprError {
    /// A [`Self::Rule`] with its native `message`.
    pub fn rule(message: impl Into<String>, rule: LifecycleValueRule) -> Self {
        LifecycleExprError::Rule { message: message.into(), rule }
    }

    /// Build a [`Self::Prose`] arm from anything string-shaped.
    pub fn prose(message: impl Into<String>) -> Self {
        LifecycleExprError::Prose(message.into())
    }
}
