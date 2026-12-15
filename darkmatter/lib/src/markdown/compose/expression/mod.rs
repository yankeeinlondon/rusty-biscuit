//! Core expression parsing and evaluation foundation.
//!
//! This module evaluates expressions for both interpolation and conditions.
//! It is the foundation for expression processing in the compose pipeline.
//! The passive syntax (AST, lexer, parser) lives in
//! [`simplified_schema::expression`]; its most-used items are re-exported
//! here.
//!
//! ## Components
//!
//! - **AST** (`Expr`) - Abstract syntax tree for expressions
//! - **Lexer** (`Lexer`) - Tokenizes expression strings
//! - **Parser** (`Parser`) - Builds AST from tokens
//! - **ExpressionFinder** (`lexer::ExpressionFinder`) - Locates `{{ … }}` in
//!   Markdown, skipping code blocks
//! - **EvaluationLookup** - Trait for resolving variable lookups
//!
//! ## Expression Syntax
//!
//! Variables:
//! - `foo` - Simple variable
//! - `user.name` - Nested property access (dot syntax for named properties)
//! - `items[0]` - Array index access (negative indexes count from end)
//! - `config["key"]` - Object key access
//! - `ctx.today` - Context variable
//! - `env.HOME` - Environment variable
//!
//! Operators (precedence high → low):
//! 1. Primary / member access (literals, variables, function calls,
//!    `foo.bar`, `foo[0]`, `(expr)`)
//! 2. Unary `!`, `-`
//! 3. Multiplicative `*`, `/`, `%`
//! 4. Additive `+`, `-` (`+` coerces a numeric string paired with a number,
//!    and otherwise doubles as string concatenation)
//! 5. Comparison `==`, `!=`, `>`, `>=`, `<`, `<=`
//! 6. Logical AND `&&`
//! 7. Logical OR `||`
//! 8. Ternary `? :` (right-associative; all binary operators are
//!    left-associative)
//!
//! `||` is logical OR on every surface and returns the operand that decided
//! the result: the first truthy operand, otherwise the last. `&&` returns a
//! boolean.
//!
//! ## Truthiness
//!
//! Falsy values: `null`, `false`, `0`, `0.0`, `""`, `[]`, `{}`. Everything
//! else is truthy.
//!
//! ## Null Propagation
//!
//! - Dot access on a `null` base or missing path returns `null` (no error).
//! - Bracket access never errors: out-of-bounds, `null` base, key on non-collection,
//!   and missing object keys all return `null`.
//! - Each function's catalog signature defines its null behavior. In particular,
//!   `map(null, x => x)` and `filter(null, x => x)` return empty arrays without
//!   executing the callback; null items and callback results remain data.
//!
//! ## Arithmetic Errors
//!
//! Division by zero (`x / 0`) and remainder by zero (`x % 0`) raise
//! evaluator errors. Non-numeric operands for `-`, `*`, `/`, `%` also raise
//! errors; `+` concatenates operands that do not form a mixed numeric pair.
//!
//! For full grammar, helper catalog, and timezone behavior see the
//! [Darkmatter Expressions](../../../../docs/topics/darkmatter-expressions.md)
//! topic.

pub(crate) mod absence;
pub mod binding;
pub mod call_binding;
pub mod call_check;
pub mod catalog;
pub mod ctx;
pub mod data;
mod deferred;
pub(crate) mod editor_reads;
pub mod diagnostics;
pub(crate) mod equality;
pub(crate) mod fm_namespace;
pub mod error;
pub mod fault;
pub mod file_suggestions;
pub mod functions;
pub mod host;
pub mod iterable;
pub mod iteration;
pub mod lexer;
pub mod lint;
pub mod member_check;
pub mod current_member_check;
pub(crate) mod path_projection;
pub mod prepared;
pub mod read_gate;
#[cfg(test)]
mod read_gate_tests;
pub mod resolve_ctx;
pub mod scope;
pub mod semantics;
pub mod spread;
pub mod trace;

pub(crate) use absence::static_access_reads_in_scope;
pub use absence::{
    AccessStep, StaticAccessRead, StaticVariableRead, branch_scope, static_access_reads, static_callback_reads,
    static_variable_reads, static_variable_reads_in_scope,
};
pub use simplified_schema::expression::ast::{
    BinaryOp, BindingPattern, CallArgument, Callback, Expr, ObjectEntry, SpannedCallArgument, SpannedBindingPattern, SpannedCallback,
    SpannedExpr, SpannedExprKind, SpannedObjectEntry,
};
pub use binding::{
    Availability, BindingError, BindingView, BindingViewBuilder, EvaluationSession,
    GlobalDeclaration, HostGlobals, LOCAL_ROOT, LazyProvider, MemberProvider, LexicalScope, LocalBinding, LocalId, ProtectedLocalName,
    ProtectedNameKind, ResolvedBinding, RootClass, RuntimeBinding, ScopeId, ScopedLookup, UnavailabilityReason,
    UnavailableBinding, check_local_names, is_local_path, is_reserved_namespace,
};
pub use call_binding::{
    BoundArgs, BoundCall, CallBindingError, CallErrorKind, CompiledSignature, EvaluationMode, FunctionRegistration,
    LazyCall, RegistrationError,
};
pub use call_check::{
    ALWAYS_FALSE_CALL_CODE, AlwaysFalseFinding, ArgumentCategory, ArgumentCheck, ArgumentType, CallCheck, CallFinding,
    CallProblem, DataProblem, INVALID_SPREAD_OPERAND_CODE, PreparedCallCheck, SPREAD_CHECK_NAME, check_call,
    check_call_with_definitions, check_call_with_registration, check_expression_calls, check_prepared_calls,
    classify_argument, classify_argument_with_definitions, expression_type,
};
pub use catalog::{
    CatalogCategory, EXPRESSION_FUNCTION_PAGES, ExpressionFunctionDescriptor, ExpressionFunctionPage, FunctionCatalog,
    FunctionExample, FunctionParameterDescriptor, ReservedRootDescriptor, RootEvaluation, RootMembers,
    expression_function_catalog, expression_function_descriptors, function_descriptors,
    generate_expression_function_page, generate_expression_function_table, reserved_root_descriptors,
};
#[cfg(any(test, feature = "effects-instrumentation"))]
pub use functions::test_hooks as function_test_hooks;
pub use ctx::CtxLookup;
pub use diagnostics::{
    ContractViolation, DataLocation, Diagnostic, DiagnosticDisplay, DiagnosticExcerpt, DiagnosticRelated, DiagnosticSource, ExpressionDiagnostic, GrantNeeded, INCOMPATIBLE_CALL_CODE, LegacyTrailProjection, ReferenceDetails, SchemaDefaultOrigin, Severity,
    UNCERTAIN_CALL_CODE, UNDECLARED_MEMBER_CODE, UNKNOWN_CURRENT_MEMBER_CODE,
    call_severity, expression_call_diagnostics, one_based_position,
};
pub use member_check::{MemberFinding, expression_member_diagnostics, expression_member_findings};
pub use current_member_check::{
    CurrentMemberFinding, unknown_current_member_at, unknown_current_member_diagnostics, unknown_current_member_findings,
    unknown_current_member_in,
};
pub use host::{
    FactsArtifact, HostCatalogError, HostFunctionCatalog, HostFunctionError, HostFunctionScope, HostFunctions,
    HostFunctionsBuilder, HostHandler, INCOMPLETE_ANALYSIS_CODE, IncompleteHostCall, incomplete_host_calls,
    install_host_functions,
};
pub use deferred::{defer_templates, is_deferred_template, is_deferred_value, is_malformed_template};
pub use fm_namespace::{
    FRONTMATTER_ROOT, FmPath, fm_namespace_path, resolve_fm_namespace_in_object,
};
pub use fault::{FunctionFault, FunctionRule};
pub use error::{
    CallerFileDiagnosticProvenance, ExpressionError, FileRefFailure, ListLoadError,
    CallbackRule, FileReferenceDiagnostic, ProviderFailureKind, RemoteCause, RemoteReadKind, SyntaxError,
};
pub use file_suggestions::{collect_sibling_candidates, suggest_sibling_files};
pub(crate) use path_projection::{
    make_portable_relative_in_context,
};
pub use resolve_ctx::ResolutionContext;
pub use spread::{SpreadSite, spread_operand_span};
pub use scope::{
    BindingId, DeclaredType, DeclaredTypes, GuardOrigin, Member, Polarity, PresenceEvidence, RawDeclarations,
    ItemFrame, LexicalTypes, PatternMismatch, ScopedType, Shape, SortKeySupport, SourceProjection, Subject, TypeScope, TypedLocal,
    WriteSet, project_pattern, project_source,
};
pub use lint::{ExpressionLint, ExpressionLintKind, is_whole_value_span, lint_expression, lint_spanned};
pub use lexer::{ExpressionFinder, ExpressionLocation, ExpressionScanResult, InterpolationLiteral, LiteralTokenLocation};
pub use simplified_schema::expression::lexer::{
    ComparisonOp, Lexer, LexerError, SyntaxFailure, SyntaxRule, Token, identifier_prefix_start, lex_spanned,
};
pub use simplified_schema::expression::parser::{
    ParseError, Parser, parse, parse_callback, parse_callback_spanned, parse_spanned,
};

pub use prepared::{
    AuthoredMode, PlaceholderView, PreparationError, PreparedExpression, PreparedInterpolation,
    PreparedInterpolationView, PreparedPlaceholder, PreparedValue, ValidationDiagnostic,
    evaluate_prepared, prepare_value, validate_callback, validate_expression, validate_expression_in_scope, validate_interpolation, validate_prepared,
};

use absence::{AbsenceScope, MissingRootObserver};
use serde_json::Value;

use crate::markdown::compose::{EvaluatedValue, FileValueBindings, value_origin::ValuePathSegment};

use simplified_schema::numeric::{self, NumberTextError, NumericAdmissionError};

use crate::catalog::{describe_for_error, suggest};

// The parser calls a Variable followed by '('. Check the exact token text
// because the lexer skips whitespace and can stop before the input ends.
fn is_callable_name(name: &str) -> bool {
    let mut lexer = Lexer::new(name);
    matches!(lexer.next_token(), Ok(Token::Variable(spelling)) if spelling == name)
        && matches!(lexer.next_token(), Ok(Token::Eof))
}

/// A value read as an arithmetic operand.
enum ArithmeticOperand {
    Number(f64),
    /// Not a number and not numeric text: booleans, null, arrays, objects,
    /// and text such as `"pear"`.
    NotNumeric,
    /// A number, or numeric text, that admission rejects
    /// (`"9007199254740993"`).
    Inadmissible(NumericAdmissionError),
}

/// Reads a value as an arithmetic operand. Text converts through the one
/// canonical numeric-text parser, and a stored number is admitted again
/// because a value supplied from outside the loaders (`--set`) may be an
/// exact integer no `f64` holds.
fn arithmetic_operand(value: &Value) -> ArithmeticOperand {
    let admitted = match value {
        Value::Number(number) => numeric::admit_json_number(number).map_err(NumberTextError::Admission),
        Value::String(text) => numeric::admit_number_text(text),
        _ => Err(NumberTextError::NotANumber),
    };
    match admitted {
        Ok(number) => ArithmeticOperand::Number(number),
        Err(NumberTextError::NotANumber) => ArithmeticOperand::NotNumeric,
        Err(NumberTextError::Admission(reason)) => ArithmeticOperand::Inadmissible(reason),
    }
}

/// Converts an expression value into a number for arithmetic operations,
/// returning an error tagged with the originating operator when the value is
/// not a number, or carrying the admission reason when it is a number that
/// cannot be represented.
fn require_number(value: &Value, op_label: &'static str) -> Result<f64, ExpressionError> {
    match arithmetic_operand(value) {
        ArithmeticOperand::Number(number) => Ok(number),
        ArithmeticOperand::NotNumeric => Err(ExpressionError::Arithmetic { op: op_label }),
        ArithmeticOperand::Inadmissible(reason) => Err(ExpressionError::failed(
            op_label,
            format!("The number {} {reason}", scalar_string(value)),
            FunctionFault::new(FunctionRule::NotFinite).with("value", scalar_string(value)),
        )),
    }
}

/// Converts a value to a number for array indexing.
///
/// Only actual numbers are accepted; all other types (including strings and
/// booleans) are rejected.
fn to_number_index(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        _ => None,
    }
}

/// The value a numeric literal evaluates to. The guard analysis models
/// literal operands with this, so it must stay the evaluator's only literal
/// conversion: the lexer already admitted the literal, and it is stored by
/// [`numeric::json_number`] (a whole value as an integer, never narrowed).
fn number_literal(n: f64) -> Option<Value> {
    numeric::json_number(n).map(Value::Number)
}

/// Stores a computed number; a non-finite result (overflow, `0 / 0`) is an
/// error, never infinity or a saturated value.
fn json_number(value: f64) -> Result<Value, String> {
    numeric::json_number(value)
        .map(Value::Number)
        .ok_or_else(|| format!("Arithmetic result is not finite: {value}"))
}

/// Trait for types that can resolve expression variable lookups.
///
/// Implementors provide path-based access to values for use during
/// expression evaluation. Both interpolation and condition evaluation
/// use this trait to resolve variable references.
///
/// ## Lookup Paths
///
/// Paths use dot notation for nested access:
/// - `name` - Top-level key
/// - `user.email` - Nested object property
/// - `ctx.today` - Runtime context value
/// - `env.HOME` - Environment variable
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::compose::expression::EvaluationLookup;
/// use serde_json::{Value, json};
/// use std::collections::HashMap;
///
/// struct SimpleLookup {
///     data: HashMap<String, Value>,
/// }
///
/// impl EvaluationLookup for SimpleLookup {
///     fn get(&self, path: &str) -> Option<Value> {
///         self.data.get(path).cloned()
///     }
/// }
///
/// let lookup = SimpleLookup {
///     data: [("name".to_string(), json!("Alice"))].into(),
/// };
/// assert_eq!(lookup.get("name"), Some(json!("Alice")));
/// ```
pub trait EvaluationLookup {
    /// Looks up a value by dotted path.
    ///
    /// ## Returns
    ///
    /// - `Some(Value)` when the path resolves to a value
    /// - `None` when the path does not resolve
    fn get(&self, path: &str) -> Option<Value>;

    /// Resolves a dotted path on the evaluator's error channel, classifying
    /// it as a document property, a reserved namespace, or a host global.
    ///
    /// Expression evaluation and interpolation read every variable through
    /// this method. The default wraps [`get`](Self::get) as a
    /// [`ResolvedBinding::Document`] and never fails; it declares no globals.
    /// Composition lookups override it so a known `ctx.*` variable with no
    /// captured value surfaces as [`ExpressionError::ContextNotCaptured`] or
    /// [`ExpressionError::ContextProjectionInvariant`], and an
    /// [`EvaluationSession`] fails a read of an unavailable global with
    /// [`ExpressionError::Binding`].
    ///
    /// ## Errors
    ///
    /// Only overriding implementations fail.
    fn resolve(&self, path: &str) -> Result<ResolvedBinding, ExpressionError> {
        Ok(ResolvedBinding::Document {
            value: self.get(path),
        })
    }

    /// The binding view this lookup was associated against; `None` for a
    /// lookup that declares no globals.
    fn binding_view(&self) -> Option<&BindingView> {
        None
    }

    /// Formats a value already obtained from [`resolve`](Self::resolve) for
    /// string interpolation, so the interpolator never looks `path` up twice.
    ///
    /// The default renders `null` as empty, strings verbatim, numbers and
    /// booleans with `to_string`, and arrays and objects as JSON. Lookups with
    /// configured name coercion override it.
    fn format_resolved(&self, _path: &str, value: &Value) -> String {
        default_format(value)
    }

    /// Looks up a value by path, coercing to a string.
    ///
    /// ## Returns
    ///
    /// - The string representation of the value when the path resolves
    /// - An empty string when the path does not resolve or the value is null
    fn get_string(&self, path: &str) -> String {
        self.get(path)
            .map(|value| self.format_resolved(path, &value))
            .unwrap_or_default()
    }

    /// Returns the resolution context for read-side filesystem, document, and
    /// repository functions.
    ///
    /// The default `None` is the **opt-out / test** case: a lookup that has no
    /// document anchor (or a unit test that does not exercise read-side
    /// functions). Every production surface that evaluates the grammar against
    /// a real document — frontmatter interpolation, body interpolation, `$()`
    /// ternary conditions, `when=` conditions, the public condition API, and
    /// claudine's loop/hook conditions — overrides this to return
    /// `Some(ctx)` so read-side functions resolve identically wherever the
    /// grammar runs. A `None`-returning lookup makes a read-side function
    /// return the recoverable "requires a document resolution context" error.
    fn resolution_context(&self) -> Option<ResolutionContext> {
        None
    }

    /// Borrowed companion to [`resolution_context`](Self::resolution_context).
    ///
    /// The owned method above is the public, compatibility-preserving accessor.
    /// This borrowed variant lets the evaluator dispatch a read-side function
    /// against a lookup's context **without cloning** it (Finding 12): a
    /// document with many `frontmatter()` / `file_exists()` calls would
    /// otherwise deep-clone the context — its `PathBuf`s, magic-path vector, and
    /// captured `ctx` map — once per call. Implementors that own or borrow a
    /// context override this to return `Some(&ctx)`; the evaluator prefers it
    /// and only falls back to the owned clone when it yields `None`.
    ///
    /// The default returns `None`, so a lookup that overrides only the owned
    /// method keeps working unchanged (the evaluator's owned fallback covers
    /// it).
    fn resolution_context_ref(&self) -> Option<&ResolutionContext> {
        None
    }

    /// Returns true when `name` is a known runtime context variable.
    ///
    /// The default implementation always returns `false`, which disables
    /// parser-aware typo detection for lookups that don't expose a context
    /// catalog.
    fn is_valid_context_variable(&self, _name: &str) -> bool {
        false
    }

    /// Returns the list of known runtime context variable names.
    ///
    /// The default implementation returns an empty slice. Implementors that
    /// expose a context catalog should override this so typo diagnostics can
    /// offer did-you-mean suggestions.
    fn context_variable_names(&self) -> &[&'static str] {
        &[]
    }

    /// Opens a new expression-evaluation scope.
    ///
    /// The lazy reserved root `current` memoizes **per expression evaluation,
    /// per key** (spec Q2/D5): repeated reads of one key inside a single
    /// `{{ … }}` span, `when=` condition, or `$()` branch agree, while the next
    /// expression observes the fact afresh. Every surface that evaluates one
    /// parsed expression calls this first; the default is a no-op for lookups
    /// that hold no lazy root.
    fn begin_expression_scope(&self) {}

    /// The value of `root[key]` for a bare root and a literal string key,
    /// when this lookup can answer it without materializing the whole root.
    /// `None` (the default) evaluates the root and indexes it as usual.
    ///
    /// The editor's property observation answers `fm['key']` here, because
    /// its whole `fm` is never known while the property's own template is
    /// unresolved, but one authored key usually is.
    fn resolve_index(&self, _root: &str, _key: &str) -> Option<Result<Value, ExpressionError>> {
        None
    }

    /// The enclosing request or standalone session's shared collection allowance.
    fn iteration_budget(&self) -> Option<&iteration::IterationBudget> {
        None
    }

    /// The innermost lexical scope this lookup reads locals from, if any.
    ///
    /// Delegating lookups forward their inner lookup's retained frame.
    fn lexical_scope(&self) -> Option<&std::sync::Arc<LexicalScope>> {
        None
    }

    /// Which functions a call may reach. Delegating lookups forward their
    /// inner lookup's policy.
    fn function_dispatch(&self) -> FunctionDispatch {
        FunctionDispatch::Standard
    }

    /// The files bound to the value [`resolve`](Self::resolve) reads at the
    /// dotted `path`, keyed from that value.
    ///
    /// The default answers a document property from the files bound to the
    /// resolution context's frontmatter
    /// ([`ResolutionContext::with_file_values`]); a reserved namespace has
    /// none. A lookup that keeps its own bindings (a lexical scope, a
    /// frontmatter state written as it is interpolated) overrides this so a
    /// value it shadowed or rewrote never takes the document's file.
    fn file_bindings(&self, path: &str) -> FileValueBindings {
        match self.resolution_context_ref() {
            Some(context) => document_file_bindings(&context.file_values, path),
            None => FileValueBindings::default(),
        }
    }
}

/// The files of `files`, bound to a document's frontmatter, that a read of
/// the dotted `path` reaches: a property and its members, read bare or
/// through `fm`. A reserved namespace reaches none.
pub fn document_file_bindings(files: &FileValueBindings, path: &str) -> FileValueBindings {
    if files.is_empty() {
        return FileValueBindings::default();
    }
    let path = match fm_namespace_path(path) {
        Some(FmPath::Whole) => return files.clone(),
        Some(FmPath::Member(member)) => member,
        None if binding::is_reserved_namespace(binding::root_of(path)) => return FileValueBindings::default(),
        None => path,
    };
    files.select(&dotted_path(path))
}

/// The steps of a dotted lookup path: each segment a mapping key.
pub(crate) fn dotted_path(path: &str) -> Vec<ValuePathSegment> {
    path.split('.').filter(|segment| !segment.is_empty()).map(|segment| ValuePathSegment::Key(segment.to_string())).collect()
}

/// The functions an evaluation may call.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FunctionDispatch {
    /// Every registered function: thread test functions, host functions,
    /// then built-ins.
    #[default]
    Standard,
    /// Only built-ins registered [`functions::SlotClass::Pure`] (lazy and
    /// callback functions included). Host and test functions, and every
    /// built-in that reads, captures, or acts, are refused before any
    /// argument is evaluated.
    PureBuiltins,
}

/// Refuses `name` unless it dispatches to a pure built-in.
fn admit_pure_builtin(name: &str) -> Result<(), ExpressionError> {
    if functions::dispatches_outside_builtins(name)
        || functions::builtin_slot_class(name) != Some(functions::SlotClass::Pure)
    {
        return Err(ExpressionError::violated(
            name.to_ascii_lowercase(),
            "only pure built-in functions may be called here",
            FunctionFault::new(FunctionRule::PureOnly),
        ));
    }
    Ok(())
}

/// Every call `expr` contains, callback bodies included, must reach a pure
/// built-in. A callback body is evaluated through a scoped lookup, so the
/// policy is checked over the whole body before any item is visited.
fn admit_pure_calls(expr: &Expr) -> Result<(), ExpressionError> {
    match expr {
        Expr::FunctionCall { name, args } => {
            admit_pure_builtin(name)?;
            args.iter().try_for_each(admit_pure_calls)
        }
        Expr::CallbackCall { name, args } => {
            admit_pure_builtin(name)?;
            args.iter().try_for_each(|argument| match argument {
                CallArgument::Value(value) => admit_pure_calls(value),
                CallArgument::Callback(callback) => admit_pure_calls(&callback.body),
            })
        }
        Expr::UnaryNot(value) | Expr::UnaryMinus(value) | Expr::Paren(value) => admit_pure_calls(value),
        Expr::Binary { left, right, .. } | Expr::Comparison { left, right, .. } | Expr::LogicalOr { left, right } => {
            admit_pure_calls(left)?;
            admit_pure_calls(right)
        }
        Expr::Index { base, index } => {
            admit_pure_calls(base)?;
            admit_pure_calls(index)
        }
        Expr::MemberAccess { base, .. } => admit_pure_calls(base),
        Expr::Ternary { condition, then_branch, else_branch } => {
            admit_pure_calls(condition)?;
            admit_pure_calls(then_branch)?;
            admit_pure_calls(else_branch)
        }
        Expr::ArrayLiteral(items) => items.iter().try_for_each(admit_pure_calls),
        Expr::ObjectLiteral(entries) => entries.iter().try_for_each(|entry| admit_pure_calls(entry.value())),
        Expr::Variable(_) | Expr::StringLiteral(_) | Expr::NumberLiteral(_) | Expr::BoolLiteral(_) => Ok(()),
    }
}

/// The default [`EvaluationLookup::format_resolved`] rendering.
pub(crate) fn default_format(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        Value::Number(n) => format_json_number(n),
        Value::Bool(b) => b.to_string(),
        other => other.to_string(),
    }
}

/// Checks if a JSON value is truthy.
///
/// ## Truthy Values
///
/// - Non-empty strings
/// - Non-zero numbers
/// - Boolean `true`
/// - Non-empty arrays
/// - Non-empty objects
///
/// ## Falsy Values
///
/// - Null
/// - Empty string
/// - Number `0` (or `0.0`)
/// - Boolean `false`
/// - Empty array
/// - Empty object
pub fn is_truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(v) => *v,
        Value::Number(n) => n.as_f64().unwrap_or(0.0) != 0.0,
        Value::String(s) => !s.is_empty(),
        Value::Array(values) => !values.is_empty(),
        Value::Object(values) => !values.is_empty(),
    }
}

/// Converts a JSON value to a number.
///
/// - `Number` -> `Some(n)`
/// - `String` -> `Some(n)` when the canonical numeric-text parser
///   ([`numeric::admit_number_text`]) admits it; `None` for other text,
///   including `"inf"`, `"NaN"`, and inexact text such as `"9007199254740993"`
/// - `Bool` -> `Some(1.0)` for true, `Some(0.0)` for false
/// - `Null` -> `None`
/// - `Array` | `Object` -> `None`
pub fn to_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => numeric::admit_number_text(s).ok(),
        Value::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
        Value::Null => None,
        Value::Array(_) | Value::Object(_) => None,
    }
}

/// Converts a JSON value to a number, coercing unparseable values to 0.0.
pub fn to_number_coerce(value: &Value) -> f64 {
    to_number(value).unwrap_or(0.0)
}

/// Converts a JSON value to its scalar string representation.
///
/// - `Null` -> empty string
/// - `Bool` -> `"true"` or `"false"`
/// - `Number` -> [`numeric::format_number`] (`4.0` is `"4"`); an integer
///   stored exactly keeps all its digits
/// - `String` -> the string itself
/// - `Array` | `Object` -> JSON string representation
pub fn scalar_string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => format_json_number(n),
        Value::String(s) => s.clone(),
        Value::Array(_) | Value::Object(_) => value.to_string(),
    }
}

/// The text form of a stored number: [`numeric::format_number`] for float
/// storage (`4.0` is `"4"`, `1e20` has no exponent), and every digit of an
/// integer stored exactly.
pub(crate) fn format_json_number(number: &serde_json::Number) -> String {
    match number.as_f64() {
        Some(value) if number.is_f64() => numeric::format_number(value),
        _ => number.to_string(),
    }
}

/// Evaluates an expression against a lookup to produce a JSON value.
///
/// This is the core expression evaluator shared by both condition and
/// interpolation evaluation. It handles all expression types including
/// literals, variables, operators, comparisons, and function calls.
///
/// ## Returns
///
/// - `Ok(Value)` with the evaluated JSON value on success
/// - `Err(ExpressionError)` retaining the typed failure cause
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::compose::expression::{evaluate, EvaluationLookup, Expr};
/// use serde_json::{Value, json};
/// use std::collections::HashMap;
///
/// struct SimpleLookup {
///     data: HashMap<String, Value>,
/// }
///
/// impl EvaluationLookup for SimpleLookup {
///     fn get(&self, path: &str) -> Option<Value> {
///         self.data.get(path).cloned()
///     }
/// }
///
/// let lookup = SimpleLookup {
///     data: [("name".to_string(), json!("Alice"))].into(),
/// };
/// let expr = Expr::Variable("name".to_string());
/// assert_eq!(evaluate(&expr, &lookup).unwrap(), json!("Alice"));
/// ```
pub fn evaluate<L: EvaluationLookup>(expr: &Expr, lookup: &L) -> Result<Value, ExpressionError> {
    evaluate_with_bindings(expr, lookup).map(EvaluatedValue::into_value)
}

/// [`evaluate`], keeping the files bound to the result's string leaves.
///
/// A file moves with every operation that passes a value through unchanged:
/// a property read, a member or index selection, parentheses, the chosen arm
/// of `?:`, `||`, and `try`, array and object constructors and spreads, and
/// the items `map` returns or `filter` keeps (at their new positions). Every
/// other operation builds new text, and its result is bound to nothing, even
/// when it equals a file's spelling.
pub fn evaluate_with_bindings<L: EvaluationLookup>(expr: &Expr, lookup: &L) -> Result<EvaluatedValue, ExpressionError> {
    // One call is one expression evaluation, which is the memo scope the lazy
    // `current` root refreshes at (Q2). The recursion below is
    // inside that scope, so it never reopens it.
    lookup.begin_expression_scope();
    let budget = evaluation_budget(lookup);
    evaluate_tracked(expr, lookup, AbsenceScope::default(), &mut (), &budget).map_err(|error| error.placed_in(expr))
}

/// [`evaluate`], reporting to `observer` every evaluated read of an unknown
/// root that no absence construct handles (spec Requirement 4).
///
/// Observation follows evaluation: an unchosen ternary branch or a
/// short-circuited operand is never read, so it is never reported. The same
/// holds for the member selectors a member-observing observer records
/// ([`MissingRootObserver::OBSERVES_MEMBERS`]); it is told the expression
/// finished on success and on failure. The value and error are exactly those
/// of [`evaluate`].
pub(crate) fn evaluate_observed<L: EvaluationLookup, O: MissingRootObserver>(
    expr: &Expr,
    lookup: &L,
    observer: &mut O,
) -> Result<Value, ExpressionError> {
    evaluate_observed_with_bindings(expr, lookup, observer).map(EvaluatedValue::into_value)
}

/// [`evaluate_observed`], keeping the result's files as
/// [`evaluate_with_bindings`] does.
pub(crate) fn evaluate_observed_with_bindings<L: EvaluationLookup, O: MissingRootObserver>(
    expr: &Expr,
    lookup: &L,
    observer: &mut O,
) -> Result<EvaluatedValue, ExpressionError> {
    lookup.begin_expression_scope();
    let budget = evaluation_budget(lookup);
    let result = evaluate_tracked(expr, lookup, AbsenceScope::default(), observer, &budget)
        .map_err(|error| error.placed_in(expr));
    if O::OBSERVES_MEMBERS {
        observer.finish_expression(expr);
    }
    result
}

fn evaluation_budget<L: EvaluationLookup>(lookup: &L) -> iteration::IterationBudget {
    lookup.iteration_budget().cloned()
        .or_else(|| lookup.resolution_context_ref().map(|context| context.iteration.clone()))
        .or_else(|| lookup.resolution_context().map(|context| context.iteration))
        .unwrap_or_else(|| iteration::IterationBudget::new(Default::default()))
}

/// Reports a document-property read of `path` that found no value, unless
/// `scope` handles its absence or the root is reserved. Only a
/// [`ResolvedBinding::Document`] read is a candidate: a namespace or a global
/// is never an undeclared property. Whether the property is declared anywhere
/// is decided once per document, against the final state and schema
/// (`unknown_identifiers::reconcile`).
pub(crate) fn observe_missing<O: MissingRootObserver>(
    path: &str,
    binding: &ResolvedBinding,
    scope: AbsenceScope<'_>,
    observer: &mut O,
) {
    if !O::OBSERVES
        || !matches!(binding, ResolvedBinding::Document { value: None })
        || scope.handles(path)
    {
        return;
    }
    let root = absence::root_of(path);
    if !absence::is_reserved_root(root) {
        observer.missing_root(root);
    }
}

/// Whether `expr` selects a member a member check can judge: a dotted
/// variable, a postfix member, or a string-literal bracket key.
pub(crate) fn is_member_selector(expr: &Expr) -> bool {
    match expr {
        Expr::Variable(path) => path.contains('.'),
        Expr::MemberAccess { .. } => true,
        Expr::Index { index, .. } => matches!(index.as_ref(), Expr::StringLiteral(_)),
        _ => false,
    }
}

/// The lookup's own answer for `base[index]`, when `base` is a bare root and
/// `index` a literal key; see [`EvaluationLookup::resolve_index`].
fn lookup_index<L: EvaluationLookup>(base: &Expr, index: &Expr, lookup: &L) -> Option<Result<Value, ExpressionError>> {
    match (base, index) {
        (Expr::Variable(root), Expr::StringLiteral(key)) if !root.contains('.') => lookup.resolve_index(root, key),
        _ => None,
    }
}

/// Whether the `load_data` call `expr` may be typed by the declaration of
/// the list it reads: its file is a string literal and its contract is
/// omitted or a literal `null`. A dynamic file or contract stays
/// provisional.
fn declaration_typed_call(expr: &Expr) -> bool {
    let Expr::FunctionCall { args, .. } = expr else {
        return false;
    };
    let literal_null = |contract: &Expr| matches!(contract, Expr::Variable(name) if name == binding::NULL_ROOT);
    matches!(args.first(), Some(Expr::StringLiteral(_))) && args.get(1).is_none_or(literal_null)
}

/// Recursive evaluation inside one already-open expression scope. `scope`
/// says whether this position handles absence; see [`absence`].
///
/// With a [`trace`] open, a node that derives its value clears the trace's
/// origin after evaluating; a parenthesized expression and a ternary forward
/// what their last evaluated child (the selected arm) left, and a `load_data`
/// call what its handler recorded.
fn evaluate_expr<L: EvaluationLookup, O: MissingRootObserver>(
    expr: &Expr,
    lookup: &L,
    scope: AbsenceScope<'_>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<Value, ExpressionError> {
    evaluate_tracked(expr, lookup, scope, observer, budget).map(EvaluatedValue::into_value)
}

/// [`evaluate_expr`], keeping the files bound to the result
/// ([`evaluate_with_bindings`]).
fn evaluate_tracked<L: EvaluationLookup, O: MissingRootObserver>(
    expr: &Expr,
    lookup: &L,
    scope: AbsenceScope<'_>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<EvaluatedValue, ExpressionError> {
    let value = evaluate_node(expr, lookup, scope, observer, budget);
    // An editor observation keeps what each `load_data` occurrence returned,
    // and whether its bound read was headerless and uncontracted, for typing
    // that call site (callback parameters included). The read mode is taken
    // whatever the outcome, so a failed call leaves none behind.
    if let Expr::FunctionCall { name, .. } = expr
        && editor_reads::is_collecting_calls()
        && functions::inspect_registration(name, |registration| registration.name() == data::load::FUNCTION)
            .unwrap_or(false)
    {
        let headerless = editor_reads::take_read_mode();
        if let Ok(returned) = &value {
            editor_reads::note_call(expr, returned.value(), headerless);
        }
        // A recognized list stops the call; its declaration types the call
        // only when the call names a literal file and binds no contract.
        if let Some(rows) = editor_reads::take_list_rows()
            && declaration_typed_call(expr)
        {
            editor_reads::note_list_call(expr, rows);
        }
    }
    if trace::is_active() {
        let forwards = match expr {
            Expr::Paren(_) | Expr::Ternary { .. } => true,
            Expr::FunctionCall { name, .. } => {
                functions::inspect_registration(name, |registration| registration.name() == data::load::FUNCTION)
                    .unwrap_or(false)
            }
            _ => false,
        };
        if !forwards {
            trace::derive();
        }
    }
    value
}

/// One node of [`evaluate_expr`].
fn evaluate_node<L: EvaluationLookup, O: MissingRootObserver>(
    expr: &Expr,
    lookup: &L,
    scope: AbsenceScope<'_>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<EvaluatedValue, ExpressionError> {
    let operand = scope.operand();
    if O::OBSERVES_MEMBERS && is_member_selector(expr) {
        observer.member_read(std::ptr::from_ref(expr).addr());
    }
    match expr {
        Expr::Variable(_) | Expr::Index { .. } | Expr::MemberAccess { .. } => {
            select_node(expr, lookup, scope, observer, budget).map(|(value, _)| value)
        }
        Expr::ArrayLiteral(items) => items
            .iter()
            .map(|item| evaluate_tracked(item, lookup, operand, observer, budget))
            .collect::<Result<Vec<_>, _>>()
            .map(EvaluatedValue::array),
        Expr::ObjectLiteral(entries) => {
            // Entries run once each in written order; the last one to supply
            // a key wins (with its files), and a null spread supplies nothing.
            let mut object = EvaluatedValue::plain(Value::Object(serde_json::Map::new()));
            for entry in entries {
                match entry {
                    ObjectEntry::Field { key, value } => {
                        let value = evaluate_tracked(value, lookup, operand, observer, budget)?;
                        object.set_at(&[ValuePathSegment::Key(key.clone())], value);
                    }
                    ObjectEntry::Spread { operand: spread } => {
                        let spread_value = evaluate_tracked(spread, lookup, operand, observer, budget)?;
                        match spread_value.value() {
                            Value::Object(fields) => {
                                for key in fields.keys() {
                                    let at = [ValuePathSegment::Key(key.clone())];
                                    if let Some(field) = spread_value.select(&at) {
                                        object.set_at(&at, field);
                                    }
                                }
                            }
                            Value::Null => {}
                            other => {
                                return Err(ExpressionError::InvalidSpreadOperand {
                                    found: crate::markdown::compose::context::merge::json_type_name(other),
                                    site: spread::SpreadSite::of(spread),
                                });
                            }
                        }
                    }
                }
            }
            Ok(object)
        }
        Expr::Paren(inner) => evaluate_tracked(inner, lookup, scope, observer, budget),
        Expr::LogicalOr { left: left_expr, right } => {
            let left = evaluate_tracked(left_expr, lookup, scope.absence_check(), observer, budget)?;
            if is_truthy(left.value()) {
                Ok(left)
            } else if O::OBSERVES {
                // Keeps `scope`'s handling: in a chain `a || b || "d"` that is
                // itself a left operand, `b` is handled too. The right operand
                // is read only when the left was falsy, so it gets the false side.
                let facts = scope.facts().assume(left_expr, scope::Polarity::False);
                evaluate_tracked(right, lookup, scope.with_facts(&facts), observer, budget)
            } else {
                evaluate_tracked(right, lookup, scope, observer, budget)
            }
        }
        Expr::Ternary {
            condition: condition_expr,
            then_branch,
            else_branch,
        } => {
            let condition = evaluate_expr(condition_expr, lookup, scope.absence_check(), observer, budget)?;
            let (branch, polarity) = if is_truthy(&condition) {
                (then_branch, scope::Polarity::True)
            } else {
                (else_branch, scope::Polarity::False)
            };
            if O::OBSERVES {
                // The chosen branch reads under its own side's facts only.
                let facts = scope.facts().assume(condition_expr, polarity);
                evaluate_tracked(branch, lookup, scope.with_facts(&facts), observer, budget)
            } else {
                evaluate_tracked(branch, lookup, scope, observer, budget)
            }
        }
        Expr::CallbackCall { name, args } => {
            evaluate_callback_function(name, args, lookup, scope, observer, budget)
        },
        Expr::FunctionCall { name, args } => {
            evaluate_function(name, args, lookup, scope, observer, budget)
        }
        _ => evaluate_text_node(expr, lookup, scope, observer, budget).map(EvaluatedValue::plain),
    }
}

/// A node of [`evaluate_node`] whose value is built new, so no file is bound
/// to it.
fn evaluate_text_node<L: EvaluationLookup, O: MissingRootObserver>(
    expr: &Expr,
    lookup: &L,
    scope: AbsenceScope<'_>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<Value, ExpressionError> {
    let operand = scope.operand();
    match expr {
        Expr::StringLiteral(s) => Ok(Value::String(s.clone())),
        Expr::NumberLiteral(n) => number_literal(*n)
            .ok_or_else(|| ExpressionError::Parse(SyntaxError::typed(
                format!("Invalid numeric literal: {n}"),
                SyntaxFailure::of(SyntaxRule::InvalidNumber).found(n.to_string()),
            ))),
        Expr::BoolLiteral(b) => Ok(Value::Bool(*b)),
        Expr::UnaryNot(inner) => {
            let value = evaluate_expr(inner, lookup, operand, observer, budget)?;
            Ok(Value::Bool(!is_truthy(&value)))
        }
        Expr::UnaryMinus(inner) => {
            let value = evaluate_expr(inner, lookup, operand, observer, budget)?;
            if value.is_null() {
                return Ok(Value::Null);
            }
            let num = require_number(&value, "Unary '-'")?;
            json_number(-num).map_err(|message| ExpressionError::failed("Unary '-'", message, FunctionFault::new(FunctionRule::NotFinite)))
        }
        Expr::Binary { op, left, right } => {
            let left = evaluate_expr(left, lookup, operand, observer, budget)?;
            let right = evaluate_expr(right, lookup, operand, observer, budget)?;
            evaluate_binary(*op, &left, &right)
        }
        Expr::Comparison { left, op, right } => {
            let left = evaluate_expr(left, lookup, operand, observer, budget)?;
            let right = evaluate_expr(right, lookup, operand, observer, budget)?;

            let outcome = match op {
                ComparisonOp::Equal => equality::values_equal(&left, &right),
                ComparisonOp::NotEqual => !equality::values_equal(&left, &right),
                ComparisonOp::GreaterThan => to_number_coerce(&left) > to_number_coerce(&right),
                ComparisonOp::GreaterThanOrEqual => {
                    to_number_coerce(&left) >= to_number_coerce(&right)
                }
                ComparisonOp::LessThan => to_number_coerce(&left) < to_number_coerce(&right),
                ComparisonOp::LessThanOrEqual => {
                    to_number_coerce(&left) <= to_number_coerce(&right)
                }
            };
            Ok(Value::Bool(outcome))
        }
        Expr::Variable(_)
        | Expr::Index { .. }
        | Expr::MemberAccess { .. }
        | Expr::ArrayLiteral(_)
        | Expr::ObjectLiteral(_)
        | Expr::Paren(_)
        | Expr::LogicalOr { .. }
        | Expr::Ternary { .. }
        | Expr::CallbackCall { .. }
        | Expr::FunctionCall { .. } => {
            evaluate_node(expr, lookup, scope, observer, budget).map(EvaluatedValue::into_value)
        }
    }
}

/// Evaluates `expr` as the base of a member or index selection, as
/// [`evaluate_expr`] would, returning with its value the path it selected
/// in a dry run ([`select_node`]); `None` for any other expression.
fn evaluate_selection<L: EvaluationLookup, O: MissingRootObserver>(
    expr: &Expr,
    lookup: &L,
    scope: AbsenceScope<'_>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<(EvaluatedValue, Option<String>), ExpressionError> {
    if !matches!(expr, Expr::Variable(_) | Expr::Paren(_) | Expr::Index { .. } | Expr::MemberAccess { .. }) {
        return evaluate_tracked(expr, lookup, scope, observer, budget).map(|value| (value, None));
    }
    // This evaluates the node itself, so it records it as `evaluate_node`
    // and `evaluate_expr` would.
    if O::OBSERVES_MEMBERS && is_member_selector(expr) {
        observer.member_read(std::ptr::from_ref(expr).addr());
    }
    let selected = match expr {
        Expr::Paren(inner) => evaluate_selection(inner, lookup, scope, observer, budget),
        _ => select_node(expr, lookup, scope, observer, budget),
    };
    if trace::is_active() && !matches!(expr, Expr::Paren(_)) {
        trace::derive();
    }
    selected
}

/// A variable read or a member or index selection, with the path it
/// selected while a dry run can defer a read: the variable's path, then
/// each member, and each computed key as it evaluated. `seq.outputs`,
/// `seq['outputs']`, `(seq).outputs`, and `seq['out' + 'puts']` all select
/// `seq.outputs`, and each selection is checked against the passive session
/// ([`passive::check_selected`]), so a read is deferred by what it selects,
/// never by how it is spelled.
///
/// [`passive::check_selected`]: crate::markdown::compose::passive::check_selected
fn select_node<L: EvaluationLookup, O: MissingRootObserver>(
    expr: &Expr,
    lookup: &L,
    scope: AbsenceScope<'_>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<(EvaluatedValue, Option<String>), ExpressionError> {
    use crate::markdown::compose::passive;
    let checked = |selected: Option<String>, value: EvaluatedValue| {
        if let Some(path) = &selected {
            passive::check_selected(lookup, path, value.value())?;
        }
        Ok((value, selected))
    };
    match expr {
        Expr::Variable(path) => {
            let binding = lookup.resolve(path)?;
            passive::check_read(lookup, path, &binding)?;
            observe_missing(path, &binding, scope, observer);
            let selected = passive::is_active(lookup).then(|| path.clone());
            let value = binding.into_value().unwrap_or(Value::Null);
            Ok((with_lookup_bindings(value, || lookup.file_bindings(path)), selected))
        }
        Expr::Index { base, index } => {
            if let Some(value) = lookup_index(base, index, lookup) {
                let Expr::Variable(root) = base.as_ref() else {
                    unreachable!("the lookup answers only a bare root's index");
                };
                let Expr::StringLiteral(key) = index.as_ref() else {
                    unreachable!("the lookup answers only a literal key");
                };
                let value = with_lookup_bindings(value?, || {
                    lookup.file_bindings(root).select(&[ValuePathSegment::Key(key.clone())])
                });
                return checked(looked_up_selection(base, index, lookup), value);
            }
            // Access on a handled value is still that value's absence check.
            let (base, selected) = evaluate_selection(base, lookup, scope, observer, budget)?;
            let index = evaluate_expr(index, lookup, scope.operand(), observer, budget)?;
            let selected = selected.and_then(|path| selected_key(path, &index));
            let value = evaluate_index(base.value(), &index);
            let bindings = index_step(base.value(), &index)
                .map(|step| base.bindings().select(&[step]))
                .unwrap_or_default();
            checked(selected, EvaluatedValue::new(value, bindings))
        }
        Expr::MemberAccess { base, name } => {
            let (base, selected) = evaluate_selection(base, lookup, scope, observer, budget)?;
            let value = evaluate_member(base.value(), name);
            let bindings = if base.bindings().is_empty() {
                FileValueBindings::default()
            } else {
                base.bindings().select(&dotted_path(name))
            };
            checked(selected.map(|path| format!("{path}.{name}")), EvaluatedValue::new(value, bindings))
        }
        Expr::Paren(inner) => evaluate_selection(inner, lookup, scope, observer, budget),
        _ => evaluate_node(expr, lookup, scope, observer, budget).map(|value| (value, None)),
    }
}

/// `value` with the files `bindings` reports for it; a scalar other than a
/// string holds none, so the lookup is not asked.
fn with_lookup_bindings(value: Value, bindings: impl FnOnce() -> FileValueBindings) -> EvaluatedValue {
    match value {
        Value::String(_) | Value::Array(_) | Value::Object(_) => EvaluatedValue::new(value, bindings()),
        _ => EvaluatedValue::plain(value),
    }
}

/// The step `base[index]` takes into `base`, as [`evaluate_index`] reads it;
/// `None` when it reads nothing.
fn index_step(base: &Value, index: &Value) -> Option<ValuePathSegment> {
    match (base, index) {
        (Value::Array(items), _) => to_number_index(index)
            .and_then(|n| resolve_array_index(items.len(), n))
            .map(ValuePathSegment::Index),
        (Value::Object(_), Value::String(key)) => Some(ValuePathSegment::Key(key.clone())),
        _ => None,
    }
}

/// `path` selected one step further by the computed key `index`: a string
/// key as a member, a number as a position; `None` for any other key.
fn selected_key(path: String, index: &Value) -> Option<String> {
    match index {
        Value::String(key) => Some(format!("{path}.{key}")),
        Value::Number(position) => Some(format!("{path}[{position}]")),
        _ => None,
    }
}

/// The path `base[index]` selects when the lookup answered it itself
/// ([`lookup_index`]), in a dry run.
fn looked_up_selection<L: EvaluationLookup>(base: &Expr, index: &Expr, lookup: &L) -> Option<String> {
    match (base, index) {
        (Expr::Variable(root), Expr::StringLiteral(key)) if crate::markdown::compose::passive::is_active(lookup) => {
            Some(format!("{root}.{key}"))
        }
        _ => None,
    }
}

fn evaluate_binary(op: BinaryOp, left: &Value, right: &Value) -> Result<Value, ExpressionError> {
    // Numeric text that admission rejects still counts as numeric here, so
    // `"9007199254740993" + 1` reports the reason instead of concatenating.
    let mixed_number_and_numeric_string = op == BinaryOp::Add
        && matches!(
            (left, right),
            (Value::Number(_), Value::String(_)) | (Value::String(_), Value::Number(_))
        )
        && !matches!(arithmetic_operand(left), ArithmeticOperand::NotNumeric)
        && !matches!(arithmetic_operand(right), ArithmeticOperand::NotNumeric);
    if op == BinaryOp::Add
        && (left.is_string() || right.is_string())
        && !mixed_number_and_numeric_string
    {
        return Ok(Value::String(format!(
            "{}{}",
            scalar_string(left),
            scalar_string(right)
        )));
    }

    let label = match op {
        BinaryOp::Add => "Addition",
        BinaryOp::Sub => "Subtraction",
        BinaryOp::Mul => "Multiplication",
        BinaryOp::Div => "Division",
        BinaryOp::Mod => "Remainder",
    };
    let lhs = require_number(left, label)?;
    let rhs = require_number(right, label)?;

    let result = match op {
        BinaryOp::Add => lhs + rhs,
        BinaryOp::Sub => lhs - rhs,
        BinaryOp::Mul => lhs * rhs,
        BinaryOp::Div => {
            if rhs == 0.0 {
                return Err(ExpressionError::failed("division", "Division by zero", FunctionFault::new(FunctionRule::DivisionByZero)));
            }
            lhs / rhs
        }
        BinaryOp::Mod => {
            if rhs == 0.0 {
                return Err(ExpressionError::failed("remainder", "Remainder by zero", FunctionFault::new(FunctionRule::RemainderByZero)));
            }
            // C-style remainder: sign follows dividend (Rust's `%` already does this for f64).
            lhs % rhs
        }
    };
    json_number(result).map_err(|message| ExpressionError::failed(label, message, FunctionFault::new(FunctionRule::NotFinite)))
}

fn evaluate_index(base: &Value, index: &Value) -> Value {
    match base {
        Value::Null => Value::Null,
        Value::Array(items) => {
            to_number_index(index)
                .and_then(|n| resolve_array_index(items.len(), n))
                .map_or(Value::Null, |resolved| items[resolved].clone())
        }
        Value::Object(map) => match index {
            Value::String(s) => map.get(s).cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        },
        _ => Value::Null,
    }
}

fn evaluate_member(base: &Value, name: &str) -> Value {
    if base.is_null() {
        return Value::Null;
    }
    let mut current = base.clone();
    for segment in name.split('.') {
        match current {
            Value::Object(mut map) => {
                current = map.remove(segment).unwrap_or(Value::Null);
            }
            _ => return Value::Null,
        }
    }

    current
}

/// Error-message prefix for an unrecognized function name.
///
/// A stable contract: interpolation treats evaluation errors starting with
/// this prefix as fatal even in non-fail-fast mode, since an unknown symbol can
/// never resolve and would otherwise leak its literal `{{ … }}` text downstream.
pub(crate) const UNKNOWN_FUNCTION_PREFIX: &str = "Unknown function:";

/// Returns a plain-text error for an unrecognized function name, with a fuzzy
/// did-you-mean suggestion when one exists.
pub(crate) fn unknown_function_error(name: &str) -> ExpressionError {
    let mut text = format!("{UNKNOWN_FUNCTION_PREFIX} {name}");
    if let Some(suggestion) = suggest(expression_function_descriptors(), name, 1).first() {
        text.push_str("\n\nDid you mean:\n  ");
        text.push_str(&describe_for_error(*suggestion));
    }
    ExpressionError::UnknownFunction {
        name: text
            .strip_prefix(UNKNOWN_FUNCTION_PREFIX)
            .map(str::trim)
            .unwrap_or(name)
            .to_string(),
    }
}

fn evaluate_callback_function<L: EvaluationLookup, O: MissingRootObserver>(
    name: &str,
    args: &[CallArgument],
    lookup: &L,
    scope: AbsenceScope<'_>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<EvaluatedValue, ExpressionError> {
    let name = name.to_ascii_lowercase();
    if lookup.function_dispatch() == FunctionDispatch::PureBuiltins {
        admit_pure_builtin(&name)?;
        args.iter().try_for_each(|argument| match argument {
            CallArgument::Value(value) => admit_pure_calls(value),
            CallArgument::Callback(callback) => admit_pure_calls(&callback.body),
        })?;
    }
    admit_editor_call(&name, lookup)?;
    let registration = functions::function_registration(&name).ok_or_else(|| unknown_function_error(&name))?;
    registration.check_arity(args.len()).map_err(|error| ExpressionError::Call(Box::new(error)))?;
    let invalid = |message: String, rule: CallbackRule| ExpressionError::InvalidCallback { span: 0..0, message, rule };
    if registration.evaluation() != EvaluationMode::Callback {
        return Err(invalid(format!("{name} does not accept inline callbacks"), CallbackRule::NotAccepted));
    }
    let [CallArgument::Value(input), CallArgument::Callback(callback)] = args else {
        return Err(invalid(format!("{name} requires an iterable and one inline callback"), CallbackRule::Arguments));
    };
    check_local_names(callback.pattern.names(), lookup.binding_view())
        .map_err(|error| invalid(error.to_string(), CallbackRule::ProtectedName(error)))?;
    let (value, input_files) = evaluate_tracked(input, lookup, scope.call_argument(&name, 0, args.len()), observer, budget)?
        .into_parts();
    let value = registration.bind_callback_value(0, value)
        .map_err(|error| ExpressionError::Call(Box::new(error)))?;
    let source = iterable::IterableSource::capture(value)
        .expect("the registered iterable parameter admits only collections or null");
    let locals = callback.pattern.names().map(|name| {
        scope::TypedLocal::new(name, scope::Shape::Unknown { non_null: false })
    }).collect();
    let facts = scope.facts();
    let lexical = match facts.lexical() {
        Some(parent) => parent.child(locals),
        None => scope::LexicalTypes::new(locals),
    };
    let facts = facts.within(lexical);
    let body_scope = scope.operand().with_facts(&facts);
    let mut result = Vec::new();
    for entry in source.entries() {
        // The files of the item at its position in the source: an element's
        // own, or an object entry's under its `value` field.
        let item_files = match entry.key() {
            Some(key) => input_files
                .select(&[ValuePathSegment::Key(key.to_string())])
                .prefixed(&[ValuePathSegment::Key("value".to_string())]),
            None => input_files.select(&[ValuePathSegment::Index(entry.index())]),
        };
        let path = iteration::IterationPath::empty().pushed(iteration::IterationFrame {
            collection: name.clone(), position: entry.position(),
        });
        budget.reserve_visit(&path).map_err(|error| ExpressionError::IterationLimit(Box::new(error)))?;
        let wrap = |source| ExpressionError::Callback {
            function: name.clone(), position: entry.position(), source: Box::new(source),
        };
        let bindings = match &callback.pattern {
            BindingPattern::Identifier(name) => {
                vec![(name.clone(), EvaluatedValue::new(entry.retained(), item_files.clone()))]
            }
            BindingPattern::Fields(fields) => fields.iter().map(|field| {
                let files = item_files.select(&[ValuePathSegment::Key(field.clone())]);
                entry.field(field).map(|value| (field.clone(), EvaluatedValue::new(value.into_owned(), files)))
                    .ok_or_else(|| invalid(
                        format!("item has no field `{field}` required by the callback pattern"),
                        CallbackRule::ItemMissingField(field.clone()),
                    ))
            }).collect::<Result<Vec<_>, _>>().map_err(&wrap)?,
        };
        let frame = match lookup.lexical_scope() {
            Some(parent) => parent.child_tracked(bindings),
            None => LexicalScope::new_tracked(bindings),
        };
        let local = ScopedLookup::new(lookup, frame);
        let value = evaluate_tracked(&callback.body, &local, body_scope, observer, budget).map_err(wrap)?;
        if name == "map" {
            result.push(value);
        } else if is_truthy(value.value()) {
            result.push(EvaluatedValue::new(entry.retained(), item_files));
        }
    }
    Ok(EvaluatedValue::array(result))
}

fn evaluate_function<L: EvaluationLookup, O: MissingRootObserver>(
    name: &str,
    args: &[Expr],
    lookup: &L,
    scope: AbsenceScope<'_>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<EvaluatedValue, ExpressionError> {
    // Only an observer reads absence handling, so a plain evaluation skips
    // the registration lookup per argument.
    let argument = |index: usize| {
        if O::OBSERVES { scope.call_argument(name, index, args.len()) } else { scope.operand() }
    };
    let name = name.to_ascii_lowercase();
    if lookup.function_dispatch() == FunctionDispatch::PureBuiltins {
        admit_pure_builtin(&name)?;
    }
    admit_editor_call(&name, lookup)?;
    admit_list_call(&name, lookup)?;
    if let Some((registration, kind)) = functions::lazy_function(&name) {
        return evaluate_lazy(registration, kind, args, lookup, argument, observer, budget);
    }
    let mut operand_file = None;
    let evaluated: Vec<Value> = if functions::is_context_function(&name) {
        let mut values = Vec::with_capacity(args.len());
        for (index, arg) in args.iter().enumerate() {
            let argument = argument(index);
            if index == 0 && functions::takes_file_operand(&name) {
                let (value, files) = evaluate_tracked(arg, lookup, argument, observer, budget)?.into_parts();
                operand_file = files.get(&[]).cloned();
                values.push(value);
            } else {
                values.push(evaluate_expr(arg, lookup, argument, observer, budget)?);
            }
        }
        values
    } else {
        args.iter()
            .enumerate()
            .map(|(index, arg)| evaluate_expr(arg, lookup, argument(index), observer, budget))
            .collect::<Result<_, _>>()?
    };
    // Prefer the borrowed context (Finding 12) so a read-side function
    // dispatched here does not deep-clone the lookup's context.
    let owned_ctx = owned_call_context(lookup, operand_file);
    let ctx = owned_ctx.as_deref().or_else(|| lookup.resolution_context_ref());
    match functions::call_function_with_caller(&name, &evaluated, ctx, Some(lookup)) {
        Some(result) => result.map(EvaluatedValue::plain),
        None => Err(unknown_function_error(&name)),
    }
}

/// Under an editor observation, refuses a call the editor does not make
/// ([`editor_reads::admit_call`]) once evaluation reaches it; every other
/// surface is unaffected.
fn admit_editor_call<L: EvaluationLookup>(name: &str, lookup: &L) -> Result<(), ExpressionError> {
    match lookup.resolution_context_ref() {
        Some(context) if context.editor.is_some() => editor_reads::admit_call(name),
        _ => Ok(()),
    }
}

/// While a list renders ([`ListAuthority::is_rendering`]), refuses a call
/// with an effect (nested composition, a login shell, a provider API, a
/// network probe: [`functions::SlotClass::Rejected`]) before any argument or
/// callback is evaluated. Every other surface is unaffected.
///
/// [`ListAuthority::is_rendering`]: crate::markdown::lists::ListAuthority::is_rendering
fn admit_list_call<L: EvaluationLookup>(name: &str, lookup: &L) -> Result<(), ExpressionError> {
    match lookup.resolution_context_ref() {
        Some(context)
            if context.lists.is_rendering() && functions::slot_class(name) == Some(functions::SlotClass::Rejected) =>
        {
            Err(ExpressionError::violated(
                name,
                "a list template may not call a function with an effect",
                FunctionFault::new(FunctionRule::EffectInListTemplate),
            ))
        }
        _ => Ok(()),
    }
}

/// The context a call needs owned: the lookup's own clone when it exposes no
/// borrowed context, or one carrying `operand_file`, the file bound to a
/// file-operand function's first argument, as its
/// [`ResolutionContext::active_file_value`]. `None` means the borrowed context
/// serves the call as it is.
///
/// Out of line and boxed: a context held by value in
/// [`evaluate_function`] would sit in a frame that recurs once per nested
/// composition.
#[inline(never)]
fn owned_call_context<L: EvaluationLookup>(
    lookup: &L,
    operand_file: Option<crate::markdown::compose::FileValue>,
) -> Option<Box<ResolutionContext>> {
    let borrowed = lookup.resolution_context_ref();
    let owned = if borrowed.is_none() { lookup.resolution_context().map(Box::new) } else { None };
    // A context inherited from an enclosing file-operand call still names that
    // call's operand; a call whose own operand is unbound must not read it.
    let stale = owned.as_deref().or(borrowed).is_some_and(|context| context.active_file_value.is_some());
    if operand_file.is_none() && !stale {
        return owned;
    }
    let mut selected = match owned {
        Some(owned) => owned,
        None => Box::new(borrowed?.clone()),
    };
    selected.active_file_value = operand_file;
    Some(selected)
}

/// Evaluates a lazy function's operands one at a time, binding each as it is
/// evaluated; an operand after the short-circuit is never evaluated or bound.
fn evaluate_lazy_function<'a, L: EvaluationLookup, O: MissingRootObserver>(
    registration: &call_binding::FunctionRegistration,
    kind: functions::LazyKind,
    args: &[Expr],
    lookup: &L,
    argument: impl Fn(usize) -> AbsenceScope<'a>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<Value, ExpressionError> {
    let call_error = |error| ExpressionError::Call(Box::new(error));
    registration.check_arity(args.len()).map_err(call_error)?;
    let mut call = registration.lazy_call().expect("a lazy registration starts a lazy call");
    let (stop_on_truthy, polarity) = match kind {
        functions::LazyKind::All => (false, scope::Polarity::True),
        functions::LazyKind::Any => (true, scope::Polarity::False),
        functions::LazyKind::Recover => unreachable!("try is evaluated by evaluate_recovery"),
    };
    // Each operand reads under the facts the earlier operands established.
    let mut facts = argument(0).facts();
    for (index, arg) in args.iter().enumerate() {
        let value = evaluate_expr(arg, lookup, argument(index).with_facts(&facts), observer, budget)?;
        let bound = call.bind_next(value).map_err(call_error)?;
        if is_truthy(bound) == stop_on_truthy {
            return Ok(Value::Bool(stop_on_truthy));
        }
        if O::OBSERVES {
            facts = facts.assume(arg, polarity);
        }
    }
    call.finish().map_err(call_error)?;
    Ok(Value::Bool(!stop_on_truthy))
}

/// [`evaluate_lazy_function`] and [`evaluate_recovery`] as one tracked
/// result: `try` passes its chosen arm's files on; `all` and `any` answer a
/// new boolean.
fn evaluate_lazy<'a, L: EvaluationLookup, O: MissingRootObserver>(
    registration: &call_binding::FunctionRegistration,
    kind: functions::LazyKind,
    args: &[Expr],
    lookup: &L,
    argument: impl Fn(usize) -> AbsenceScope<'a>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<EvaluatedValue, ExpressionError> {
    match kind {
        functions::LazyKind::All | functions::LazyKind::Any => {
            evaluate_lazy_function(registration, kind, args, lookup, argument, observer, budget).map(EvaluatedValue::plain)
        }
        functions::LazyKind::Recover => evaluate_recovery(registration, args, lookup, argument, observer, budget),
    }
}

/// Evaluates `try(expr, fallback)`: `expr` once, and `fallback` only when
/// `expr` failed with a recoverable read failure
/// ([`ExpressionError::is_recoverable_read_failure`]). Any value `expr`
/// produces, falsy ones included, is the result. Every other failure, and a
/// failure of `fallback` itself, propagates unchanged.
///
/// Both operands read under the call's own facts: neither learns anything
/// from the other. Recovery shares `budget` and touches no memo or read
/// set, so whatever `expr` read before failing stays recorded.
fn evaluate_recovery<'a, L: EvaluationLookup, O: MissingRootObserver>(
    registration: &call_binding::FunctionRegistration,
    args: &[Expr],
    lookup: &L,
    argument: impl Fn(usize) -> AbsenceScope<'a>,
    observer: &mut O,
    budget: &iteration::IterationBudget,
) -> Result<EvaluatedValue, ExpressionError> {
    let call_error = |error| ExpressionError::Call(Box::new(error));
    registration.check_arity(args.len()).map_err(call_error)?;
    let selected = match evaluate_tracked(&args[0], lookup, argument(0), observer, budget) {
        Ok(value) => (0, value),
        Err(error) if error.is_recoverable_read_failure() => {
            (1, evaluate_tracked(&args[1], lookup, argument(1), observer, budget)?)
        }
        Err(error) => return Err(error),
    };
    let (index, value) = selected;
    let (value, files) = value.into_parts();
    let value = registration.bind_callback_value(index, value).map_err(call_error)?;
    registration.check_lazy_return(&value).map_err(call_error)?;
    Ok(EvaluatedValue::new(value, files))
}

/// The position an index selects in a list of `len` items, counting a
/// negative index from the end; `None` for a non-whole or out-of-range index.
/// Computed in `f64` so a huge index is out of range rather than saturated.
fn resolve_array_index(len: usize, index: f64) -> Option<usize> {
    if index.fract() != 0.0 {
        return None;
    }
    let len = len as f64;
    let resolved = if index < 0.0 { len + index } else { index };
    (resolved >= 0.0 && resolved < len).then_some(resolved as usize)
}

#[cfg(test)]
mod tracked_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::HashMap;

    struct TestLookup {
        data: HashMap<String, Value>,
        /// Present only for tests that call read-side functions.
        context: Option<ResolutionContext>,
    }

    impl EvaluationLookup for TestLookup {
        fn get(&self, path: &str) -> Option<Value> {
            self.data.get(path).cloned()
        }

        fn resolution_context_ref(&self) -> Option<&ResolutionContext> {
            self.context.as_ref()
        }
    }

    fn lookup(data: Value) -> TestLookup {
        let map: HashMap<String, Value> = match data {
            Value::Object(obj) => obj.into_iter().collect(),
            _ => HashMap::new(),
        };
        TestLookup { data: map, context: None }
    }

    mod output_rendering {
        use super::*;

        #[test]
        fn scalar_string_keeps_json_array_form() {
            // Equality comparison and frontmatter shell expansion rely on this
            // byte-identical JSON form (spec criterion 8); it must not change.
            assert_eq!(scalar_string(&json!(["a", "b", "c"])), r#"["a","b","c"]"#);
            assert_eq!(scalar_string(&json!([])), "[]");
        }

    }

    mod error_enrichment {
        use super::*;

        #[test]
        fn unknown_function_includes_did_you_mean() {
            let err = evaluate(
                &parse("lenght(\"abc\")").unwrap(),
                &lookup(json!({})),
            )
            .unwrap_err();
            assert!(
                err.contains("Unknown function:"),
                "error should identify unknown function: {err}"
            );
            assert!(
                err.contains("Did you mean"),
                "error should offer a did-you-mean hint: {err}"
            );
            assert!(
                err.contains("length"),
                "error should suggest 'length': {err}"
            );
        }

        #[test]
        fn unknown_function_without_close_match_omits_suggestion() {
            // "xyzxyzxyz" is unrelated to every catalog function; the suggestion
            // quality gate (threshold max(2, 9/3) = 3) rejects every candidate,
            // so the error must carry the bare prefix and NO did-you-mean hint.
            let err = evaluate(
                &parse("xyzxyzxyz()").unwrap(),
                &lookup(json!({})),
            )
            .unwrap_err();
            assert!(err.starts_with("Unknown function:"), "{err}");
            assert!(
                !err.contains("Did you mean"),
                "unrelated typo must not emit a close-match suggestion: {err}"
            );
        }

        /// Arity is the binder's: a typed call error naming every candidate
        /// signature, never a handler's text.
        #[test]
        fn arity_error_is_typed_and_names_the_signatures() {
            let err = evaluate(&parse("length()").unwrap(), &lookup(json!({}))).unwrap_err();
            let ExpressionError::Call(call) = &err else {
                panic!("an arity error is a call error: {err:?}");
            };
            assert_eq!(call.kind(), call_binding::CallErrorKind::Arity);
            assert!(err.contains("no signature takes 0 arguments"), "{err}");
            assert!(err.contains("length("), "error should include function signature: {err}");
        }

        /// A callback function written without an inline callback parses as
        /// an ordinary call and reaches the value-only path; that path
        /// rejects it as a contract violation, not a handler failure.
        #[test]
        fn callback_function_without_inline_callback_is_a_contract_violation() {
            let err = evaluate(&parse("map([1], 1)").unwrap(), &lookup(json!({}))).unwrap_err();
            assert!(
                matches!(&err, ExpressionError::ContractViolation { function, .. } if function == "map"),
                "{err:?}"
            );
            assert!(err.is_authoring_fatal());
        }
    }

    mod parity {
        use super::*;

        #[test]
        fn logical_or_returns_operand_while_or_function_returns_bool() {
            // `a || "default"` returns the deciding operand; `or(a, "default")`
            // stays boolean.
            let state = lookup(json!({"a": "present"}));
            let logical_or_expr = Expr::LogicalOr {
                left: Box::new(Expr::Variable("a".to_string())),
                right: Box::new(Expr::StringLiteral("default".to_string())),
            };
            let or_expr = Expr::FunctionCall {
                name: "or".to_string(),
                args: vec![
                    Expr::Variable("a".to_string()),
                    Expr::StringLiteral("default".to_string()),
                ],
            };

            assert_eq!(evaluate(&logical_or_expr, &state).unwrap(), json!("present"));
            assert_eq!(evaluate(&or_expr, &state).unwrap(), json!(true));
        }

        #[test]
        fn logical_or_returns_right_operand_when_left_is_falsy() {
            let state = lookup(json!({}));
            let expr = Expr::LogicalOr {
                left: Box::new(Expr::Variable("missing".to_string())),
                right: Box::new(Expr::StringLiteral("default".to_string())),
            };

            assert_eq!(evaluate(&expr, &state).unwrap(), json!("default"));
        }

        #[test]
        fn condition_or_short_circuits_on_true() {
            let state = lookup(json!({"truthy_flag": true}));
            let expr = Expr::FunctionCall {
                name: "or".to_string(),
                args: vec![
                    Expr::Variable("truthy_flag".to_string()),
                    Expr::FunctionCall {
                        name: "UnknownFn".to_string(),
                        args: vec![Expr::Variable("x".to_string())],
                    },
                ],
            };

            assert_eq!(evaluate(&expr, &state).unwrap(), json!(true));
        }

        #[test]
        fn condition_and_short_circuits_on_false() {
            let state = lookup(json!({}));
            let expr = Expr::FunctionCall {
                name: "and".to_string(),
                args: vec![
                    Expr::Variable("false_flag".to_string()),
                    Expr::FunctionCall {
                        name: "UnknownFn".to_string(),
                        args: vec![Expr::Variable("x".to_string())],
                    },
                ],
            };

            assert_eq!(evaluate(&expr, &state).unwrap(), json!(false));
        }

        #[test]
        fn lazy_operators_accept_authored_minimum_arity() {
            let state = lookup(json!({}));
            assert_eq!(evaluate(&parse("and()").unwrap(), &state).unwrap(), json!(true));
            assert_eq!(evaluate(&parse("or()").unwrap(), &state).unwrap(), json!(false));
        }

        #[test]
        fn lazy_operators_accept_representative_variadic_arity() {
            let state = lookup(json!({}));
            assert_eq!(
                evaluate(&parse("and(true, 1, \"yes\")").unwrap(), &state).unwrap(),
                json!(true)
            );
            assert_eq!(
                evaluate(&parse("or(false, null, \"yes\")").unwrap(), &state).unwrap(),
                json!(true)
            );
        }

        #[test]
        fn comparison_behavior_is_consistent() {
            let state = lookup(json!({"count": 5, "name": "alice"}));

            // Numeric comparison
            let expr = Expr::Comparison {
                left: Box::new(Expr::Variable("count".to_string())),
                op: ComparisonOp::GreaterThan,
                right: Box::new(Expr::NumberLiteral(0.0)),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!(true));

            // String equality
            let expr = Expr::Comparison {
                left: Box::new(Expr::Variable("name".to_string())),
                op: ComparisonOp::Equal,
                right: Box::new(Expr::StringLiteral("alice".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!(true));

            // Two missing values are both null, and null equals null
            let expr = Expr::Comparison {
                left: Box::new(Expr::Variable("missing_a".to_string())),
                op: ComparisonOp::Equal,
                right: Box::new(Expr::Variable("missing_b".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!(true));
        }

        #[test]
        fn helper_functions_return_same_values() {
            let state = lookup(json!({"items": [1, 2, 3], "user": {"name": "Alice"}}));

            // length
            let expr = Expr::FunctionCall {
                name: "length".to_string(),
                args: vec![Expr::Variable("items".to_string())],
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!(3));

            // haskey
            let expr = Expr::FunctionCall {
                name: "has_key".to_string(),
                args: vec![
                    Expr::Variable("user".to_string()),
                    Expr::StringLiteral("name".to_string()),
                ],
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!(true));
        }

        #[test]
        fn bool_literal_evaluates_to_json_bool() {
            assert_eq!(
                evaluate(&Expr::BoolLiteral(true), &lookup(json!({}))).unwrap(),
                json!(true)
            );
            assert_eq!(
                evaluate(&Expr::BoolLiteral(false), &lookup(json!({}))).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn paren_evaluates_inner_expression() {
            let state = lookup(json!({"name": "Alice"}));
            let expr = Expr::Paren(Box::new(Expr::Variable("name".to_string())));
            assert_eq!(evaluate(&expr, &state).unwrap(), json!("Alice"));
        }

        #[test]
        fn ternary_with_bool_literals() {
            let state = lookup(json!({}));
            let expr = Expr::Ternary {
                condition: Box::new(Expr::BoolLiteral(true)),
                then_branch: Box::new(Expr::StringLiteral("yes".to_string())),
                else_branch: Box::new(Expr::StringLiteral("no".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!("yes"));

            let expr = Expr::Ternary {
                condition: Box::new(Expr::BoolLiteral(false)),
                then_branch: Box::new(Expr::StringLiteral("yes".to_string())),
                else_branch: Box::new(Expr::StringLiteral("no".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!("no"));
        }
    }

    mod comparison_operators {
        use super::*;

        fn cmp(left: Value, op: ComparisonOp, right: Value) -> Result<Value, String> {
            let state = lookup(json!({}));
            let expr = Expr::Comparison {
                left: Box::new(literal(left)),
                op,
                right: Box::new(literal(right)),
            };
            evaluate(&expr, &state).map_err(|error| error.to_string())
        }

        fn literal(value: Value) -> Expr {
            match value {
                Value::String(s) => Expr::StringLiteral(s),
                Value::Number(n) => Expr::NumberLiteral(n.as_f64().unwrap()),
                Value::Bool(b) => Expr::BoolLiteral(b),
                Value::Null => Expr::Variable("__missing__".to_string()),
                _ => panic!("only scalar literals supported in this helper"),
            }
        }

        #[test]
        fn equal_and_not_equal_numeric() {
            assert_eq!(
                cmp(json!(5), ComparisonOp::Equal, json!(5)).unwrap(),
                json!(true)
            );
            assert_eq!(
                cmp(json!(5), ComparisonOp::NotEqual, json!(6)).unwrap(),
                json!(true)
            );
        }

        #[test]
        fn greater_than_and_greater_than_or_equal() {
            assert_eq!(
                cmp(json!(6), ComparisonOp::GreaterThan, json!(5)).unwrap(),
                json!(true)
            );
            assert_eq!(
                cmp(json!(5), ComparisonOp::GreaterThan, json!(5)).unwrap(),
                json!(false)
            );
            assert_eq!(
                cmp(json!(5), ComparisonOp::GreaterThanOrEqual, json!(5)).unwrap(),
                json!(true)
            );
            assert_eq!(
                cmp(json!(4), ComparisonOp::GreaterThanOrEqual, json!(5)).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn less_than_and_less_than_or_equal() {
            assert_eq!(
                cmp(json!(4), ComparisonOp::LessThan, json!(5)).unwrap(),
                json!(true)
            );
            assert_eq!(
                cmp(json!(5), ComparisonOp::LessThan, json!(5)).unwrap(),
                json!(false)
            );
            assert_eq!(
                cmp(json!(5), ComparisonOp::LessThanOrEqual, json!(5)).unwrap(),
                json!(true)
            );
            assert_eq!(
                cmp(json!(6), ComparisonOp::LessThanOrEqual, json!(5)).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn comparisons_coerce_string_backed_numerics() {
            assert_eq!(
                cmp(json!("5"), ComparisonOp::GreaterThan, json!(3)).unwrap(),
                json!(true)
            );
            assert_eq!(
                cmp(json!("5"), ComparisonOp::LessThanOrEqual, json!(5)).unwrap(),
                json!(true)
            );
            assert_eq!(
                cmp(json!(2), ComparisonOp::LessThan, json!("3")).unwrap(),
                json!(true)
            );
            assert_eq!(
                cmp(json!("10"), ComparisonOp::GreaterThanOrEqual, json!("5")).unwrap(),
                json!(true)
            );
        }
    }

    mod arithmetic {
        use super::*;

        fn binary(op: BinaryOp, left: Value, right: Value) -> Result<Value, String> {
            let state = lookup(json!({}));
            let expr = Expr::Binary {
                op,
                left: Box::new(literal(left)),
                right: Box::new(literal(right)),
            };
            evaluate(&expr, &state).map_err(|error| error.to_string())
        }

        fn literal(value: Value) -> Expr {
            match value {
                Value::String(s) => Expr::StringLiteral(s),
                Value::Number(n) => Expr::NumberLiteral(n.as_f64().unwrap()),
                Value::Bool(b) => Expr::BoolLiteral(b),
                Value::Null => Expr::Variable("__missing__".to_string()),
                _ => panic!("only scalar literals supported in this helper"),
            }
        }

        #[test]
        fn addition_subtraction_multiplication_division() {
            assert_eq!(binary(BinaryOp::Add, json!(2), json!(3)).unwrap(), json!(5));
            assert_eq!(binary(BinaryOp::Sub, json!(7), json!(2)).unwrap(), json!(5));
            assert_eq!(
                binary(BinaryOp::Mul, json!(4), json!(3)).unwrap(),
                json!(12)
            );
            assert_eq!(
                binary(BinaryOp::Div, json!(10), json!(2)).unwrap(),
                json!(5)
            );
        }

        #[test]
        fn division_yields_fraction_when_not_integral() {
            let result = binary(BinaryOp::Div, json!(7), json!(2)).unwrap();
            assert_eq!(result.as_f64().unwrap(), 3.5);
        }

        #[test]
        fn modulus_basic_positive_operands() {
            assert_eq!(binary(BinaryOp::Mod, json!(7), json!(3)).unwrap(), json!(1));
            assert_eq!(
                binary(BinaryOp::Mod, json!(10), json!(5)).unwrap(),
                json!(0)
            );
        }

        #[test]
        fn c_style_remainder_negative_dividend() {
            // Sign follows the left operand (dividend).
            assert_eq!(
                binary(BinaryOp::Mod, json!(-5), json!(3)).unwrap(),
                json!(-2)
            );
            assert_eq!(
                binary(BinaryOp::Mod, json!(-7), json!(3)).unwrap(),
                json!(-1)
            );
            assert_eq!(
                binary(BinaryOp::Mod, json!(5), json!(-3)).unwrap(),
                json!(2)
            );
        }

        #[test]
        fn string_concatenation_when_either_operand_is_string() {
            assert_eq!(
                binary(BinaryOp::Add, json!("foo"), json!("bar")).unwrap(),
                json!("foobar")
            );
            assert_eq!(
                binary(BinaryOp::Add, json!("count: "), json!(5)).unwrap(),
                json!("count: 5")
            );
            assert_eq!(
                binary(BinaryOp::Add, json!(5), json!(" items")).unwrap(),
                json!("5 items")
            );
        }

        #[test]
        fn mixed_numeric_string_and_number_addition_is_arithmetic() {
            assert_eq!(
                binary(BinaryOp::Add, json!("2"), json!(1)).unwrap(),
                json!(3)
            );
            assert_eq!(
                binary(BinaryOp::Add, json!(1), json!("2")).unwrap(),
                json!(3)
            );
            assert_eq!(
                binary(BinaryOp::Add, json!("2.5"), json!(1)).unwrap(),
                json!(3.5)
            );
        }

        #[test]
        fn two_numeric_strings_still_concatenate() {
            assert_eq!(
                binary(BinaryOp::Add, json!("2"), json!("1")).unwrap(),
                json!("21")
            );
        }

        #[test]
        fn division_by_zero_returns_error() {
            let err = binary(BinaryOp::Div, json!(10), json!(0)).unwrap_err();
            assert!(err.contains("Division by zero"), "got: {err}");
        }

        #[test]
        fn remainder_by_zero_returns_error() {
            let err = binary(BinaryOp::Mod, json!(10), json!(0)).unwrap_err();
            assert!(err.contains("Remainder by zero"), "got: {err}");
        }

        #[test]
        fn arithmetic_errors_for_non_numeric_operands() {
            let state = lookup(json!({"arr": [1, 2, 3]}));
            // Subtraction on array is invalid
            let expr = Expr::Binary {
                op: BinaryOp::Sub,
                left: Box::new(Expr::Variable("arr".to_string())),
                right: Box::new(Expr::NumberLiteral(1.0)),
            };
            let err = evaluate(&expr, &state).unwrap_err();
            assert!(err.contains("Subtraction"), "got: {err}");

            // Multiplication on object is invalid
            let state = lookup(json!({"obj": {"a": 1}}));
            let expr = Expr::Binary {
                op: BinaryOp::Mul,
                left: Box::new(Expr::Variable("obj".to_string())),
                right: Box::new(Expr::NumberLiteral(2.0)),
            };
            let err = evaluate(&expr, &state).unwrap_err();
            assert!(err.contains("Multiplication"), "got: {err}");

            // Addition with two non-string non-numeric operands is invalid
            let state = lookup(json!({"arr": [1, 2]}));
            let expr = Expr::Binary {
                op: BinaryOp::Add,
                left: Box::new(Expr::Variable("arr".to_string())),
                right: Box::new(Expr::Variable("arr".to_string())),
            };
            let err = evaluate(&expr, &state).unwrap_err();
            assert!(err.contains("Addition"), "got: {err}");
        }

        #[test]
        fn arithmetic_with_boolean_operands_returns_error() {
            let state = lookup(json!({"flag": true}));

            // true + 1
            let expr = Expr::Binary {
                op: BinaryOp::Add,
                left: Box::new(Expr::Variable("flag".to_string())),
                right: Box::new(Expr::NumberLiteral(1.0)),
            };
            let err = evaluate(&expr, &state).unwrap_err();
            assert!(err.contains("Addition"), "got: {err}");

            // false - 1
            let expr = Expr::Binary {
                op: BinaryOp::Sub,
                left: Box::new(Expr::BoolLiteral(false)),
                right: Box::new(Expr::NumberLiteral(1.0)),
            };
            let err = evaluate(&expr, &state).unwrap_err();
            assert!(err.contains("Subtraction"), "got: {err}");

            // true * 2
            let expr = Expr::Binary {
                op: BinaryOp::Mul,
                left: Box::new(Expr::BoolLiteral(true)),
                right: Box::new(Expr::NumberLiteral(2.0)),
            };
            let err = evaluate(&expr, &state).unwrap_err();
            assert!(err.contains("Multiplication"), "got: {err}");

            // true / 2
            let expr = Expr::Binary {
                op: BinaryOp::Div,
                left: Box::new(Expr::BoolLiteral(true)),
                right: Box::new(Expr::NumberLiteral(2.0)),
            };
            let err = evaluate(&expr, &state).unwrap_err();
            assert!(err.contains("Division"), "got: {err}");

            // true % 2
            let expr = Expr::Binary {
                op: BinaryOp::Mod,
                left: Box::new(Expr::BoolLiteral(true)),
                right: Box::new(Expr::NumberLiteral(2.0)),
            };
            let err = evaluate(&expr, &state).unwrap_err();
            assert!(err.contains("Remainder"), "got: {err}");
        }

        #[test]
        fn unary_minus_with_boolean_returns_error() {
            let expr = Expr::UnaryMinus(Box::new(Expr::BoolLiteral(true)));
            let err = evaluate(&expr, &lookup(json!({}))).unwrap_err();
            assert!(err.contains("Unary '-'"), "got: {err}");
        }
    }

    mod access_semantics {
        use super::*;

        #[test]
        fn missing_member_path_evaluates_to_null() {
            let state = lookup(json!({"user": {"name": "Alice"}}));
            let expr = Expr::MemberAccess {
                base: Box::new(Expr::Variable("user".to_string())),
                name: "missing".to_string(),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn member_access_on_null_base_returns_null() {
            let state = lookup(json!({}));
            let expr = Expr::MemberAccess {
                base: Box::new(Expr::Variable("missing".to_string())),
                name: "foo".to_string(),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn member_access_on_non_object_returns_null() {
            let state = lookup(json!({"name": "Alice"}));
            let expr = Expr::MemberAccess {
                base: Box::new(Expr::Variable("name".to_string())),
                name: "foo".to_string(),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn bracket_index_on_null_base_returns_null() {
            let state = lookup(json!({}));
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("missing".to_string())),
                index: Box::new(Expr::NumberLiteral(0.0)),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn out_of_bounds_index_returns_null() {
            let state = lookup(json!({"items": [1, 2, 3]}));
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::NumberLiteral(10.0)),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn negative_index_resolves_from_end() {
            let state = lookup(json!({"items": ["a", "b", "c"]}));
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::UnaryMinus(Box::new(Expr::NumberLiteral(1.0)))),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!("c"));

            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::UnaryMinus(Box::new(Expr::NumberLiteral(2.0)))),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!("b"));
        }

        #[test]
        fn negative_index_out_of_range_returns_null() {
            let state = lookup(json!({"items": [1, 2]}));
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::UnaryMinus(Box::new(Expr::NumberLiteral(5.0)))),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn negative_index_on_empty_array_returns_null() {
            let state = lookup(json!({"items": []}));
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::UnaryMinus(Box::new(Expr::NumberLiteral(1.0)))),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn invalid_non_integer_index_returns_null() {
            let state = lookup(json!({"items": [1, 2, 3]}));
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::NumberLiteral(1.5)),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn string_key_access_on_object_returns_value() {
            let state = lookup(json!({"config": {"key": "value"}}));
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("config".to_string())),
                index: Box::new(Expr::StringLiteral("key".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!("value"));
        }

        #[test]
        fn string_key_access_on_non_collection_returns_null() {
            let state = lookup(json!({"config": "not-a-collection"}));
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("config".to_string())),
                index: Box::new(Expr::StringLiteral("key".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn missing_object_key_returns_null() {
            let state = lookup(json!({"config": {"a": 1}}));
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("config".to_string())),
                index: Box::new(Expr::StringLiteral("missing".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn chained_index_then_member_access() {
            let state = lookup(json!({"items": [{"name": "first"}, {"name": "second"}]}));
            // items[-1].name -> "second"
            let expr = Expr::MemberAccess {
                base: Box::new(Expr::Index {
                    base: Box::new(Expr::Variable("items".to_string())),
                    index: Box::new(Expr::UnaryMinus(Box::new(Expr::NumberLiteral(1.0)))),
                }),
                name: "name".to_string(),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!("second"));
        }

        #[test]
        fn bracket_index_with_non_numeric_returns_null() {
            let state = lookup(json!({"items": ["a", "b", "c"], "obj": {"x": 1}, "arr": [1]}));

            // Boolean index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::BoolLiteral(true)),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::BoolLiteral(false)),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // String index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::StringLiteral("0".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // Null index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::Variable("missing".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // Object index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::Variable("obj".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // Array index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("items".to_string())),
                index: Box::new(Expr::Variable("arr".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn object_bracket_with_non_string_index_returns_null() {
            let state = lookup(json!({"obj": {"key": "value"}}));

            // Numeric index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("obj".to_string())),
                index: Box::new(Expr::NumberLiteral(0.0)),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // Float index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("obj".to_string())),
                index: Box::new(Expr::NumberLiteral(1.5)),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // Boolean true index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("obj".to_string())),
                index: Box::new(Expr::BoolLiteral(true)),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // Boolean false index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("obj".to_string())),
                index: Box::new(Expr::BoolLiteral(false)),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // Null index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("obj".to_string())),
                index: Box::new(Expr::Variable("missing".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // Array index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("obj".to_string())),
                index: Box::new(Expr::Variable("arr".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // Object index
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("obj".to_string())),
                index: Box::new(Expr::Variable("obj".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);
        }

        #[test]
        fn object_bracket_with_string_key_preserved() {
            let state = lookup(json!({"config": {"theme": "dark", "nested": {"key": "value"}}}));

            // Existing string key
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("config".to_string())),
                index: Box::new(Expr::StringLiteral("theme".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!("dark"));

            // Missing string key
            let expr = Expr::Index {
                base: Box::new(Expr::Variable("config".to_string())),
                index: Box::new(Expr::StringLiteral("missing".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), Value::Null);

            // Nested object access via chained bracket
            let expr = Expr::Index {
                base: Box::new(Expr::Index {
                    base: Box::new(Expr::Variable("config".to_string())),
                    index: Box::new(Expr::StringLiteral("nested".to_string())),
                }),
                index: Box::new(Expr::StringLiteral("key".to_string())),
            };
            assert_eq!(evaluate(&expr, &state).unwrap(), json!("value"));
        }
    }

    /// `try(expr, fallback)` on the expression evaluator. A recoverable
    /// failure is a real `load_data` miss in a private temp directory; the
    /// fallback is an instrumented test function, so its entries are counted.
    mod recovery {
        use super::*;
        use crate::markdown::compose::expression::call_binding::FunctionRegistration;
        use crate::markdown::compose::expression::function_test_hooks;
        use std::num::NonZeroU64;
        use std::sync::Arc;

        const MISSING: &str = "load_data('absent.yaml', 'any[]')";

        fn context_lookup(dir: &std::path::Path) -> TestLookup {
            TestLookup {
                data: HashMap::new(),
                context: Some(ResolutionContext::new(biscuit_file::FileResolutionContext::new(dir))),
            }
        }

        /// `probe(v)` returns `v` and counts its entries.
        fn probe() -> function_test_hooks::TestFunctionGuard {
            let registration = FunctionRegistration::builder(
                "probe",
                "function(parameters(value: unknown | null); returns(unknown | null))",
            )
            .build()
            .unwrap();
            let guard = function_test_hooks::register(registration, Arc::new(|call| Ok(call.args().get(0).cloned().unwrap_or(Value::Null))));
            function_test_hooks::reset_handler_entries();
            guard
        }

        /// `fails()` always fails with a generic handler error, which is not a
        /// read failure.
        fn fails() -> function_test_hooks::TestFunctionGuard {
            let registration =
                FunctionRegistration::builder("fails", "function(parameters(void); returns(unknown | null))").build().unwrap();
            function_test_hooks::register(registration, Arc::new(|_| Err("handler refused".to_string())))
        }

        fn eval(source: &str, lookup: &TestLookup) -> Result<Value, ExpressionError> {
            evaluate(&parse(source).unwrap(), lookup)
        }

        #[test]
        fn fallback_not_evaluated_after_success() {
            let _probe = probe();
            let lookup = lookup(json!({}));
            for (literal, expected) in [
                ("null", json!(null)),
                ("false", json!(false)),
                ("0", json!(0)),
                ("''", json!("")),
                ("[]", json!([])),
                ("{}", json!({})),
                ("'kept'", json!("kept")),
            ] {
                function_test_hooks::reset_handler_entries();
                let value = eval(&format!("try({literal}, probe('fallback'))"), &lookup).unwrap();
                assert_eq!(value, expected, "{literal} is a success and is returned unchanged");
                assert_eq!(function_test_hooks::handler_entries("probe"), 0, "{literal}: the fallback never ran");
            }
        }

        #[test]
        fn protected_runs_once() {
            let _probe = probe();
            let value = eval("try(probe([1, 2]), 'fallback')", &lookup(json!({}))).unwrap();
            assert_eq!(value, json!([1, 2]));
            assert_eq!(function_test_hooks::handler_entries("probe"), 1);
        }

        #[test]
        fn fallback_runs_once_after_recoverable_failure() {
            let dir = tempfile::tempdir().unwrap();
            let _probe = probe();
            let lookup = context_lookup(dir.path());
            let value = eval(&format!("try({MISSING}, probe(['fallback']))"), &lookup).unwrap();
            assert_eq!(value, json!(["fallback"]));
            assert_eq!(function_test_hooks::handler_entries("probe"), 1);
            assert_eq!(function_test_hooks::handler_entries("load_data"), 1, "the protected operand ran once");
            // The miss stays the loader's: the same unguarded call still fails.
            let unguarded = eval(MISSING, &lookup).unwrap_err();
            assert!(unguarded.is_recoverable_read_failure(), "{unguarded:?}");
        }

        #[test]
        fn nonrecoverable_failure_skips_fallback() {
            let _probe = probe();
            let _fails = fails();
            let lookup = lookup(json!({}));
            for protected in ["fails()", "min()", "1 / 0", "no_such_function()"] {
                function_test_hooks::reset_handler_entries();
                let unguarded = eval(protected, &lookup).unwrap_err();
                let error = eval(&format!("try({protected}, probe(1))"), &lookup).unwrap_err();
                assert_eq!(error.to_string(), unguarded.to_string(), "{protected}: the error escapes unchanged");
                assert!(!error.is_recoverable_read_failure());
                assert_eq!(function_test_hooks::handler_entries("probe"), 0, "{protected}: the fallback never ran");
            }
        }

        #[test]
        fn fallback_error_escapes_its_own_try() {
            let dir = tempfile::tempdir().unwrap();
            let _fails = fails();
            let lookup = context_lookup(dir.path());
            let error = eval(&format!("try({MISSING}, fails())"), &lookup).unwrap_err();
            assert!(matches!(&error, ExpressionError::Other { message, .. } if message == "handler refused"), "{error:?}");
            // A fallback that itself misses is the fallback's own miss, not
            // a second chance for the same `try`.
            let error = eval(&format!("try({MISSING}, load_data('other.yaml', 'any[]'))"), &lookup).unwrap_err();
            assert!(error.to_string().contains("other.yaml"), "{error}");
        }

        #[test]
        fn enclosing_try_catches_recoverable_fallback_failure() {
            let dir = tempfile::tempdir().unwrap();
            let lookup = context_lookup(dir.path());
            let value = eval(&format!("try(try({MISSING}, load_data('other.yaml', 'any[]')), 'outer')"), &lookup).unwrap();
            assert_eq!(value, json!("outer"));
        }

        #[test]
        fn enclosing_try_rethrows_nonrecoverable_fallback_failure() {
            let dir = tempfile::tempdir().unwrap();
            let _probe = probe();
            let _fails = fails();
            let lookup = context_lookup(dir.path());
            let error = eval(&format!("try(try({MISSING}, fails()), probe('outer'))"), &lookup).unwrap_err();
            assert!(matches!(&error, ExpressionError::Other { message, .. } if message == "handler refused"), "{error:?}");
            assert_eq!(function_test_hooks::handler_entries("probe"), 0);
        }

        #[test]
        fn try_shares_the_iteration_budget() {
            let dir = tempfile::tempdir().unwrap();
            let limited = |visits: u64| {
                let mut lookup = context_lookup(dir.path());
                let context = lookup.context.as_mut().unwrap();
                context.iteration = iteration::IterationBudget::new(iteration::IterationLimits::new(
                    NonZeroU64::new(visits).unwrap(),
                    NonZeroU64::MAX,
                ));
                lookup
            };
            let fallback = "map([1, 2], x => x)";
            // Control: the fallback alone fits in two visits.
            assert_eq!(eval(fallback, &limited(2)).unwrap(), json!([1, 2]));
            // The protected operand spends one visit before its read fails;
            // the fallback then has one left, not a fresh two.
            let protected = "map([1], x => load_data('absent.yaml', 'any[]'))";
            let error = eval(&format!("try({protected}, {fallback})"), &limited(2)).unwrap_err();
            assert!(matches!(error, ExpressionError::IterationLimit(_)), "{error:?}");
            assert_eq!(eval(&format!("try({protected}, {fallback})"), &limited(3)).unwrap(), json!([1, 2]));
        }

        #[test]
        fn try_lookup_is_case_insensitive() {
            let dir = tempfile::tempdir().unwrap();
            let lookup = context_lookup(dir.path());
            for spelling in ["TRY", "Try", "tRy"] {
                assert_eq!(eval(&format!("{spelling}({MISSING}, 7)"), &lookup).unwrap(), json!(7), "{spelling}");
                assert_eq!(eval(&format!("{spelling}(0, 7)"), &lookup).unwrap(), json!(0), "{spelling}");
            }
        }

        #[test]
        fn wrong_arity_fails_before_evaluation() {
            let _probe = probe();
            let lookup = lookup(json!({}));
            for source in ["try()", "try(probe(1))", "try(probe(1), probe(2), probe(3))"] {
                function_test_hooks::reset_handler_entries();
                let error = eval(source, &lookup).unwrap_err();
                assert!(
                    matches!(&error, ExpressionError::Call(call) if matches!(**call, call_binding::CallBindingError::Arity { .. })),
                    "{source}: {error:?}"
                );
                assert_eq!(function_test_hooks::handler_entries("probe"), 0, "{source}: nothing was evaluated");
            }
        }
    }

    mod truthiness {
        use super::*;

        #[test]
        fn falsy_null() {
            assert!(!is_truthy(&Value::Null));
        }

        #[test]
        fn falsy_false() {
            assert!(!is_truthy(&json!(false)));
        }

        #[test]
        fn falsy_zero_integer() {
            assert!(!is_truthy(&json!(0)));
        }

        #[test]
        fn falsy_zero_float() {
            assert!(!is_truthy(&json!(0.0)));
        }

        #[test]
        fn falsy_empty_string() {
            assert!(!is_truthy(&json!("")));
        }

        #[test]
        fn falsy_empty_array() {
            assert!(!is_truthy(&json!([])));
        }

        #[test]
        fn falsy_empty_object() {
            assert!(!is_truthy(&json!({})));
        }

        #[test]
        fn truthy_true() {
            assert!(is_truthy(&json!(true)));
        }

        #[test]
        fn truthy_non_empty_string() {
            assert!(is_truthy(&json!("hello")));
        }

        #[test]
        fn truthy_non_zero_positive_integer() {
            assert!(is_truthy(&json!(1)));
        }

        #[test]
        fn truthy_non_zero_negative_integer() {
            assert!(is_truthy(&json!(-1)));
        }

        #[test]
        fn truthy_non_zero_float() {
            assert!(is_truthy(&json!(0.1)));
        }

        #[test]
        fn truthy_non_empty_array() {
            assert!(is_truthy(&json!([0])));
        }

        #[test]
        fn truthy_non_empty_object() {
            assert!(is_truthy(&json!({"a": 1})));
        }
    }

    mod date_helpers {
        use super::*;

        fn eval_expr(expr_str: &str) -> Result<Value, String> {
            let expr = parse(expr_str).map_err(|e| e.message)?;
            evaluate(&expr, &lookup(json!({}))).map_err(|error| error.to_string())
        }

        fn eval_expr_with_data(expr_str: &str, data: Value) -> Result<Value, String> {
            let expr = parse(expr_str).map_err(|e| e.message)?;
            evaluate(&expr, &lookup(data)).map_err(|error| error.to_string())
        }

        // ── Strict date validators ─────────────────────────────────────

        #[test]
        fn isdate_accepts_valid_iso_date() {
            assert_eq!(eval_expr(r#"is_date("2024-06-15")"#).unwrap(), json!(true));
        }

        #[test]
        fn isdate_rejects_invalid_and_non_strings() {
            assert_eq!(eval_expr(r#"is_date("not-a-date")"#).unwrap(), json!(false));
            assert_eq!(eval_expr(r#"is_date("2024/06/15")"#).unwrap(), json!(false));
            assert_eq!(eval_expr("is_date(123)").unwrap(), json!(false));
            assert_eq!(eval_expr("is_date(null)").unwrap(), json!(false));
            assert_eq!(eval_expr("is_date(true)").unwrap(), json!(false));
        }

        #[test]
        fn isdateutc_same_contract_as_isdate() {
            assert_eq!(
                eval_expr(r#"is_date_utc("2024-06-15")"#).unwrap(),
                json!(true)
            );
            assert_eq!(eval_expr(r#"is_date_utc("bad")"#).unwrap(), json!(false));
            assert_eq!(eval_expr("is_date_utc(123)").unwrap(), json!(false));
        }

        #[test]
        fn isdatetime_accepts_iso_datetimes() {
            assert_eq!(
                eval_expr(r#"is_datetime("2024-06-15T12:30:00")"#).unwrap(),
                json!(true)
            );
            assert_eq!(
                eval_expr(r#"is_datetime("2024-06-15T12:30:00Z")"#).unwrap(),
                json!(true)
            );
            assert_eq!(
                eval_expr(r#"is_datetime("2024-06-15T12:30:00+02:00")"#).unwrap(),
                json!(true)
            );
        }

        #[test]
        fn isdatetime_rejects_plain_dates_and_non_strings() {
            assert_eq!(
                eval_expr(r#"is_datetime("2024-06-15")"#).unwrap(),
                json!(false)
            );
            assert_eq!(eval_expr("is_datetime(123)").unwrap(), json!(false));
            assert_eq!(eval_expr("is_datetime(null)").unwrap(), json!(false));
        }

        #[test]
        fn isdatetimeutc_same_contract_as_isdatetime() {
            assert_eq!(
                eval_expr(r#"is_datetime_utc("2024-06-15T12:30:00Z")"#).unwrap(),
                json!(true)
            );
            assert_eq!(
                eval_expr(r#"is_datetime_utc("2024-06-15")"#).unwrap(),
                json!(false)
            );
        }

        // ── Relative date validators (deterministic false cases) ───────

        #[test]
        fn istoday_returns_false_for_distant_dates() {
            // Using a date far in the past so it is never "today"
            assert_eq!(
                eval_expr(r#"is_today("1900-01-01")"#).unwrap(),
                json!(false)
            );
            assert_eq!(
                eval_expr(r#"is_today("2100-12-31")"#).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn istoday_rejects_non_strings_and_null() {
            assert_eq!(eval_expr("is_today(123)").unwrap(), json!(false));
            assert_eq!(eval_expr("is_today(null)").unwrap(), json!(false));
            assert_eq!(eval_expr("is_today(true)").unwrap(), json!(false));
        }

        #[test]
        fn istodayutc_returns_false_for_distant_dates() {
            assert_eq!(
                eval_expr(r#"is_today_utc("1900-01-01")"#).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn isyesterday_returns_false_for_distant_dates() {
            assert_eq!(
                eval_expr(r#"is_yesterday("1900-01-01")"#).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn isyesterdayutc_returns_false_for_distant_dates() {
            assert_eq!(
                eval_expr(r#"is_yesterday_utc("1900-01-01")"#).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn istomorrow_returns_false_for_distant_dates() {
            assert_eq!(
                eval_expr(r#"is_tomorrow("1900-01-01")"#).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn istomorrowutc_returns_false_for_distant_dates() {
            assert_eq!(
                eval_expr(r#"is_tomorrow_utc("1900-01-01")"#).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn isthismonth_returns_false_for_distant_dates() {
            assert_eq!(
                eval_expr(r#"is_this_month("1900-01-01")"#).unwrap(),
                json!(false)
            );
            assert_eq!(
                eval_expr(r#"is_this_month("2100-12-31")"#).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn isthismonthutc_returns_false_for_distant_dates() {
            assert_eq!(
                eval_expr(r#"is_this_month_utc("1900-01-01")"#).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn isthisyear_returns_false_for_distant_dates() {
            assert_eq!(
                eval_expr(r#"is_this_year("1900-01-01")"#).unwrap(),
                json!(false)
            );
            assert_eq!(
                eval_expr(r#"is_this_year("2100-12-31")"#).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn isthisyearutc_returns_false_for_distant_dates() {
            assert_eq!(
                eval_expr(r#"is_this_year_utc("1900-01-01")"#).unwrap(),
                json!(false)
            );
        }

        #[test]
        fn relative_validators_accept_datetime_strings_and_return_bool() {
            // Verify datetime strings parse without error and return boolean
            let result = eval_expr(r#"is_today("1900-01-01T00:00:00")"#).unwrap();
            assert!(result.is_boolean());
            let result = eval_expr(r#"is_today_utc("1900-01-01T00:00:00Z")"#).unwrap();
            assert!(result.is_boolean());
        }

        #[test]
        fn all_date_helper_names_are_dispatchable() {
            // Smoke test: every required helper name parses and evaluates
            let helpers = [
                r#"is_date("2024-06-15")"#,
                r#"is_date_utc("2024-06-15")"#,
                r#"is_datetime("2024-06-15T12:00:00")"#,
                r#"is_datetime_utc("2024-06-15T12:00:00Z")"#,
                r#"is_today("1900-01-01")"#,
                r#"is_today_utc("1900-01-01")"#,
                r#"is_yesterday("1900-01-01")"#,
                r#"is_yesterday_utc("1900-01-01")"#,
                r#"is_tomorrow("1900-01-01")"#,
                r#"is_tomorrow_utc("1900-01-01")"#,
                r#"is_this_month("1900-01-01")"#,
                r#"is_this_month_utc("1900-01-01")"#,
                r#"is_this_year("1900-01-01")"#,
                r#"is_this_year_utc("1900-01-01")"#,
            ];
            for expr_str in &helpers {
                let result = eval_expr(expr_str);
                assert!(
                    result.is_ok(),
                    "{expr_str} should parse and evaluate, got: {result:?}"
                );
                assert!(
                    result.unwrap().is_boolean(),
                    "{expr_str} should return a boolean"
                );
            }
        }

        #[test]
        fn date_helpers_work_with_variables() {
            let data = json!({
                "date_str": "2024-06-15",
                "bad_str": "not-a-date",
                "distant": "1900-01-01"
            });
            assert_eq!(
                eval_expr_with_data("is_date(date_str)", data.clone()).unwrap(),
                json!(true)
            );
            assert_eq!(
                eval_expr_with_data("is_date(bad_str)", data.clone()).unwrap(),
                json!(false)
            );
            assert_eq!(
                eval_expr_with_data("is_today(distant)", data.clone()).unwrap(),
                json!(false)
            );
            assert_eq!(
                eval_expr_with_data("is_this_year(distant)", data.clone()).unwrap(),
                json!(false)
            );
        }
    }
}
