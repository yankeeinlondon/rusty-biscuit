//! Evaluator for interpolation expressions.
//!
//! This module evaluates parsed AST expressions against state to produce
//! string output. The evaluator traverses the AST and resolves variables,
//! applies operators, and calls functions.
//!
//! ## Expression Evaluation
//!
//! - **Variables**: Resolved against `EffectiveState`
//!   - `{{ title }}` -> frontmatter/state lookup
//!   - `{{ user.name }}` -> nested object lookup
//!   - `{{ ctx.today }}` -> runtime context
//!   - `{{ env.HOME }}` -> environment variable
//!   - Unresolved variables evaluate to empty string
//!
//! - **Literals**: Return their string representation
//!   - `{{ "hello" }}` -> `"hello"`
//!   - `{{ 42 }}` -> `"42"`
//!
//! - **Fallback**: Returns primary if truthy, otherwise fallback
//!   - `{{ color || "unknown" }}` -> "unknown" if color is falsy
//!   - Chained: `{{ a || b || c }}` -> first truthy wins
//!
//! - **Ternary**: Boolean conditional
//!   - `{{ active ? "yes" : "no" }}` -> "yes" if active is truthy
//!
//! - **Comparison**: Evaluates to boolean for use in ternary
//!   - `{{ count > 0 ? "items" : "empty" }}`
//!   - Equality (`==`, `!=`): compares string representations
//!   - Ordering (`>`, `>=`, `<`, `<=`): numeric comparison, false if non-numeric
//!
//! - **Arithmetic**: `+`, `-`, `*`, `/`, `%` for numeric operands; `+`
//!   doubles as string concatenation when either operand is a string.
//!
//! - **Member / index access**: `foo.bar`, `items[0]`, `items[-1]`,
//!   `config["key"]`. Invalid access produces `null` rather than erroring.
//!
//! - **Functions**: Helper utilities for value transformation. The library
//!   includes `length`, `number`, `round`, plus type predicates
//!   (`is_string`, `is_array`, …), math helpers (`min`, `max`, `abs`),
//!   collection helpers (`first`, `last`), string predicates and case
//!   mutations, and date validators.
//!
//! ## Truthiness
//!
//! Falsy values: `null`, `false`, `0`, `0.0`, `""`, `[]`, `{}`. Everything
//! else is truthy.
//!
//! ## Examples
//!
//! ```
//! use darkmatter::markdown::compose::interpolation::{parse, Evaluator, EvalResult};
//! use darkmatter::markdown::compose::EffectiveStateBuilder;
//! use serde_json::json;
//!
//! let mut fm = serde_json::Map::new();
//! fm.insert("name".to_string(), json!("Alice"));
//!
//! let state = EffectiveStateBuilder::new()
//!     .with_frontmatter(fm)
//!     .build()
//!     .unwrap();
//!
//! let evaluator = Evaluator::new(&state);
//! let expr = parse("name").unwrap();
//!
//! match evaluator.eval(&expr) {
//!     EvalResult::Value(s) => assert_eq!(s, "Alice"),
//!     EvalResult::Error { .. } => panic!("Expected Value"),
//! }
//! ```

use crate::catalog::{describe_for_error, suggest};
use crate::markdown::compose::ComposeWarning;
use crate::markdown::compose::context::catalog::CONTEXT_VARIABLE_DESCRIPTORS;
use crate::markdown::compose::expression::absence::{AbsenceScope, MissingRoot, Observation};
use crate::markdown::compose::expression::{
    EvaluationLookup, Expr, ExpressionError, evaluate_observed, is_member_selector, observe_missing, scalar_string,
};
use crate::markdown::compose::member_sites::{MemberCandidates, MemberFrame};
use std::sync::Arc;
use std::cell::RefCell;
use serde_json::Value;
use std::collections::HashMap;
use tracing::{debug, trace};

/// Result of evaluating an expression.
#[derive(Debug, Clone)]
pub enum EvalResult {
    /// Successful evaluation producing a string.
    Value(String),

    /// Evaluation failed.
    ///
    /// The `original` field contains the expression string representation
    /// for error recovery (e.g., preserving unprocessed expressions).
    Error {
        /// Typed expression error.
        error: ExpressionError,
        /// Original expression for error recovery.
        original: String,
    },
}

impl EvalResult {
    /// Returns the value if successful, or the original expression if error.
    pub fn unwrap_or_original(self) -> String {
        match self {
            EvalResult::Value(s) => s,
            EvalResult::Error { original, .. } => format!("{{{{ {} }}}}", original),
        }
    }

    /// Returns true if this is a successful evaluation.
    pub fn is_value(&self) -> bool {
        matches!(self, EvalResult::Value(_))
    }

    /// Returns true if this is an error.
    pub fn is_error(&self) -> bool {
        matches!(self, EvalResult::Error { .. })
    }
}

/// Value representation for truthiness checks and comparisons.
///
/// This enum represents the runtime value of an expression before
/// string conversion, allowing truthiness tests and type-aware comparisons.
#[derive(Debug, Clone, PartialEq)]
pub enum EvalValue {
    /// String value.
    String(String),
    /// Numeric value.
    Number(f64),
    /// Null/missing value.
    Null,
    /// Boolean value.
    Bool(bool),
}

impl EvalValue {
    /// Checks if the value is truthy.
    ///
    /// ## Falsy Values
    ///
    /// - Empty string
    /// - Null
    /// - Boolean `false`
    /// - Number `0` (or `0.0`)
    ///
    /// All other values are truthy.
    pub fn is_truthy(&self) -> bool {
        match self {
            EvalValue::String(s) => !s.is_empty(),
            EvalValue::Number(n) => *n != 0.0,
            EvalValue::Null => false,
            EvalValue::Bool(b) => *b,
        }
    }

    /// Converts the value to its string representation.
    ///
    /// - `String` -> the string itself
    /// - `Number` -> [`simplified_schema::numeric::format_number`] (`4.0` is
    ///   `"4"`, never narrowed through an integer)
    /// - `Null` -> empty string
    /// - `Bool` -> `"true"` or `"false"`
    pub fn as_string(&self) -> String {
        match self {
            EvalValue::String(s) => s.clone(),
            EvalValue::Number(n) => simplified_schema::numeric::format_number(*n),
            EvalValue::Null => String::new(),
            EvalValue::Bool(b) => b.to_string(),
        }
    }

    /// Creates an `EvalValue` from a JSON `Value`.
    pub fn from_json(value: &Value) -> Self {
        match value {
            Value::Null => EvalValue::Null,
            Value::Bool(b) => EvalValue::Bool(*b),
            Value::Number(n) => EvalValue::Number(n.as_f64().unwrap_or(0.0)),
            Value::String(s) => EvalValue::String(s.clone()),
            // Arrays and objects convert to their JSON string representation
            v => EvalValue::String(v.to_string()),
        }
    }

    /// Attempts to convert the value to a number for comparison.
    ///
    /// - `Number` -> `Some(n)`
    /// - `String` -> `Some(n)` when the canonical numeric-text parser admits it
    /// - `Bool` -> `Some(1.0)` for true, `Some(0.0)` for false
    /// - `Null` -> `None`
    pub fn as_number(&self) -> Option<f64> {
        match self {
            EvalValue::Number(n) => Some(*n),
            EvalValue::String(s) => simplified_schema::numeric::admit_number_text(s).ok(),
            EvalValue::Bool(b) => Some(if *b { 1.0 } else { 0.0 }),
            EvalValue::Null => None,
        }
    }
}

/// Evaluator for interpolation expressions.
///
/// The evaluator takes parsed AST expressions and evaluates them against
/// an [`EvaluationLookup`] implementation to produce string output.
pub struct Evaluator<'a, L: EvaluationLookup> {
    state: &'a L,
    presentation_values: Option<&'a HashMap<String, Value>>,
    /// Unhandled reads of absent document properties, when the surface observes them.
    /// Stage-local and uncontended: one evaluator serves one stage.
    missing_roots: Option<RefCell<Vec<MissingRoot>>>,
    /// The document's undeclared-member candidates and how this surface names
    /// its sites, when it reports member reads.
    member_sites: Option<MemberSiteView<'a>>,
    /// Where the text being scanned lies in the text the surface's sites
    /// describe (see [`ScanSite`]).
    scan_site: std::cell::Cell<ScanSite>,
}

/// Where the text an [`Evaluator`] is scanning lies in the text its sites
/// (member keys, missing-root spans) are counted in.
///
/// A directive target is evaluated from its decoded token, not from the body
/// the surface describes, so its spans are shifted to the token's place.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ScanSite {
    /// The scanned text is the described text.
    #[default]
    Described,
    /// The scanned text starts at this offset of the described text, byte
    /// for byte.
    At(usize),
    /// The scanned text stands for this range of the described text but does
    /// not copy it byte for byte (an escaped token): a missing root is placed
    /// at the whole range and no member read is reported.
    Within { start: usize, end: usize },
}

impl ScanSite {
    fn place_root(self, span: &std::ops::Range<usize>) -> std::ops::Range<usize> {
        match self {
            Self::Described => span.clone(),
            Self::At(offset) => span.start + offset..span.end + offset,
            Self::Within { start, end } => start..end,
        }
    }

    fn place_member(self, span: &std::ops::Range<usize>) -> Option<std::ops::Range<usize>> {
        match self {
            Self::Within { .. } => None,
            _ => Some(self.place_root(span)),
        }
    }
}

/// What an evaluator that reports member reads keeps.
struct MemberSiteView<'a> {
    candidates: Arc<MemberCandidates>,
    frame: MemberFrame<'a>,
    /// Ordinals of the member selectors reached since the last
    /// [`Evaluator::member_warnings`].
    reached: RefCell<Vec<usize>>,
}

impl<'a, L: EvaluationLookup> Evaluator<'a, L> {
    /// Creates a new evaluator with the given lookup state.
    pub fn new(state: &'a L) -> Self {
        Self {
            state,
            presentation_values: None,
            missing_roots: None,
            member_sites: None,
            scan_site: std::cell::Cell::new(ScanSite::Described),
        }
    }

    /// Places the spans of the expressions evaluated next (see [`ScanSite`]);
    /// [`ScanSite::Described`] restores the default.
    pub(crate) fn set_scan_site(&self, site: ScanSite) {
        self.scan_site.set(site);
    }

    /// Records the member selectors each evaluation reaches, so
    /// [`Self::member_warnings`] can join them with `candidates`; `frame`
    /// names the site of each scanned `{{ … }}`. With no candidates nothing
    /// is recorded, and values and errors are unchanged either way.
    pub(crate) fn with_member_sites(mut self, candidates: Arc<MemberCandidates>, frame: MemberFrame<'a>) -> Self {
        if !candidates.is_empty() {
            self.member_sites = Some(MemberSiteView {
                candidates,
                frame,
                reached: RefCell::new(Vec::new()),
            });
        }
        self
    }

    /// Names the frontmatter leaf the next expressions are scanned from, for
    /// a [`MemberFrame::Leaf`] evaluator.
    pub(crate) fn set_member_leaf(&self, label: String) {
        if let Some(MemberSiteView { frame: MemberFrame::Leaf(leaf), .. }) = &self.member_sites {
            *leaf.borrow_mut() = Some(label);
        }
    }

    /// The undeclared-member warnings of the selectors the last evaluation
    /// reached, for the `{{ … }}` at `span` of the scanned text whose trimmed
    /// source is `expression`, in authored order. Always clears the record.
    pub(crate) fn member_warnings(&self, expression: &str, span: &std::ops::Range<usize>) -> Vec<ComposeWarning> {
        let Some(sites) = &self.member_sites else {
            return Vec::new();
        };
        let reached = sites.reached.take();
        match self.scan_site.get().place_member(span).and_then(|span| sites.frame.key(&span)) {
            Some(key) => sites.candidates.warnings(&key, expression, &reached),
            None => Vec::new(),
        }
    }

    /// Records every evaluated read of a root the lookup does not know and no
    /// absence construct handles, for full-document unknown-identifier
    /// warnings. Values and errors are unchanged.
    pub(crate) fn observing_missing_roots(mut self) -> Self {
        self.missing_roots = Some(RefCell::new(Vec::new()));
        self
    }

    /// How many missing roots are recorded so far; pair with
    /// [`Self::locate_missing_roots`].
    pub(crate) fn missing_root_mark(&self) -> usize {
        self.missing_roots.as_ref().map_or(0, |roots| roots.borrow().len())
    }

    /// Attributes every root recorded since `mark` to `span` of the scanned text.
    /// A span of the scanned text is placed by the current [`ScanSite`].
    pub(crate) fn locate_missing_roots(&self, mark: usize, span: Option<std::ops::Range<usize>>) {
        let span = span.map(|span| self.scan_site.get().place_root(&span));
        if let Some(roots) = &self.missing_roots {
            for root in roots.borrow_mut().iter_mut().skip(mark) {
                root.span = span.clone();
            }
        }
    }

    /// Forgets the roots recorded since `mark`.
    pub(crate) fn discard_missing_roots_since(&self, mark: usize) {
        if let Some(roots) = &self.missing_roots {
            roots.borrow_mut().truncate(mark);
        }
    }

    /// The roots recorded since `mark`, leaving them in place.
    pub(crate) fn missing_roots_since(&self, mark: usize) -> Vec<MissingRoot> {
        self.missing_roots
            .as_ref()
            .map_or_else(Vec::new, |roots| roots.borrow().iter().skip(mark).cloned().collect())
    }

    /// The dry run's passive session, when this evaluator's lookup belongs to
    /// one.
    pub(crate) fn passive_session(&self) -> Option<&crate::markdown::compose::passive::PassiveSession> {
        self.state.resolution_context_ref().and_then(|context| context.passive.as_ref())
    }

    /// Takes the recorded missing roots, leaving none.
    pub(crate) fn take_missing_roots(&self) -> Vec<MissingRoot> {
        self.missing_roots.as_ref().map(RefCell::take).unwrap_or_default()
    }

    fn evaluate(&self, expr: &Expr) -> Result<Value, ExpressionError> {
        if let Some(sites) = &self.member_sites {
            let mut observation = Observation::default();
            let result = evaluate_observed(expr, self.state, &mut observation);
            sites.reached.borrow_mut().extend(observation.take_reached());
            if let Some(roots) = &self.missing_roots {
                roots.borrow_mut().append(&mut observation.roots);
            }
            return result;
        }
        match &self.missing_roots {
            Some(roots) => {
                let mut observed = Vec::new();
                let result = evaluate_observed(expr, self.state, &mut observed);
                roots.borrow_mut().append(&mut observed);
                result
            }
            None => evaluate_observed(expr, self.state, &mut ()),
        }
    }

    /// Supplies alternate values for side-effect-free path string rendering.
    /// All other expression evaluation continues to use the native lookup values.
    pub(crate) fn with_presentation_values(mut self, values: &'a HashMap<String, Value>) -> Self {
        self.presentation_values = Some(values);
        self
    }

    /// Evaluates an expression to a string result.
    ///
    /// ## Returns
    ///
    /// - `EvalResult::Value` with the evaluated string on success
    /// - `EvalResult::Error` with details if evaluation fails
    ///
    /// ## Supported Expressions
    ///
    /// - Variable resolution (simple and nested paths)
    /// - String and number literals
    /// - Fallback expressions (`a || b`)
    /// - Ternary expressions (`a ? b : c`)
    /// - Comparison expressions (`a == b`, `a > b`, etc.)
    /// - Function calls (`length()`, `number()`, `round()`)
    pub fn eval(&self, expr: &Expr) -> EvalResult {
        trace!(expr = ?expr, "interpolation: evaluating expression");
        // The variable fast path below reads the lookup without going through
        // `evaluate`, so this surface opens the expression scope itself (Q2).
        self.state.begin_expression_scope();

        if let Some(value) = self.presentation_value(expr) {
            // A presented value is a constant access chain, read whole.
            if let Some(sites) = &self.member_sites {
                let selectors = crate::markdown::compose::expression::member_check::expr_nodes(expr)
                    .into_iter()
                    .enumerate()
                    .filter(|(_, node)| is_member_selector(node))
                    .map(|(ordinal, _)| ordinal);
                sites.reached.borrow_mut().extend(selectors);
            }
            return EvalResult::Value(scalar_string(&value));
        }

        // Preserve debug/trace logging for variable resolution
        if let Expr::Variable(name) = expr {
            // The fast path is the evaluator's own read of node 0.
            if let Some(sites) = &self.member_sites
                && is_member_selector(expr)
            {
                sites.reached.borrow_mut().push(0);
            }
            // One resolution, then the lookup's own formatting hook (some
            // production lookups apply configured name coercion there); a
            // second lookup could hide an error or observe another value.
            let binding = match self.state.resolve(name) {
                Ok(binding) => binding,
                Err(error) => {
                    return EvalResult::Error {
                        error,
                        original: expr.to_string(),
                    };
                }
            };
            if let Err(error) = crate::markdown::compose::passive::check_read(self.state, name, &binding) {
                return EvalResult::Error {
                    error,
                    original: expr.to_string(),
                };
            }
            if let Some(roots) = &self.missing_roots {
                observe_missing(name, &binding, AbsenceScope::default(), &mut *roots.borrow_mut());
            }
            let value = binding
                .into_value()
                .map(|value| self.state.format_resolved(name, &value))
                .unwrap_or_default();
            if value.is_empty() {
                debug!(variable = %name, "interpolation: unresolved variable");
            } else {
                trace!(result = %value, "interpolation: resolved");
            }
            return EvalResult::Value(value);
        }

        match self.evaluate(expr) {
            Ok(value) => EvalResult::Value(scalar_string(&value)),
            Err(error) => EvalResult::Error {
                error,
                original: expr.to_string(),
            },
        }
    }

    fn presentation_value(&self, expr: &Expr) -> Option<Value> {
        match expr {
            Expr::Variable(path) => self.presentation_path_value(path),
            Expr::Paren(inner) => self.presentation_value(inner),
            Expr::MemberAccess { base, name } => {
                let mut value = self.presentation_value(base)?;
                for segment in name.split('.') {
                    value = value.as_object()?.get(segment)?.clone();
                }
                Some(value)
            }
            Expr::Index { base, index } => {
                let value = self.presentation_value(base)?;
                match (value, static_selector(index)?) {
                    (Value::Array(values), StaticSelector::Array(index)) => {
                        select_array_value(&values, index)
                    }
                    (Value::Object(values), StaticSelector::Object(key)) => {
                        values.get(key).cloned()
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn presentation_path_value(&self, path: &str) -> Option<Value> {
        use crate::markdown::compose::expression::{FmPath, fm_namespace_path};
        let path = match fm_namespace_path(path) {
            Some(FmPath::Member(path)) => path,
            Some(FmPath::Whole) => return None,
            None => path,
        };
        let mut segments = path.split('.');
        let first = segments.next()?;
        let mut value = self.presentation_values?.get(first)?;
        for segment in segments {
            value = value.as_object()?.get(segment)?;
        }
        Some(value.clone())
    }

    /// Evaluates an expression to a value (for truthiness checks).
    ///
    /// Unlike `eval()`, this returns an `EvalValue` that preserves type
    /// information for truthiness tests and comparisons.
    ///
    /// ## Supported Expressions
    ///
    /// - Variable resolution (with type preservation from JSON)
    /// - String literals
    /// - Number literals
    /// - Fallback expressions (returns first truthy value)
    /// - Ternary expressions (returns selected branch value)
    /// - Comparison expressions (returns Bool)
    /// - Function calls (returns appropriate type based on function)
    pub fn eval_value(&self, expr: &Expr) -> EvalValue {
        match self.evaluate(expr) {
            Ok(value) => EvalValue::from_json(&value),
            Err(_) => EvalValue::Null,
        }
    }

    /// Evaluates an expression to its raw JSON `Value`, preserving type.
    ///
    /// Unlike [`Self::eval`], which stringifies the result via `scalar_string`,
    /// this returns the typed `serde_json::Value` (so `false` stays a boolean,
    /// `2` stays a number, `null` stays null). Whole-value frontmatter
    /// interpolation uses it to keep a single `{{ expr }}` value typed instead
    /// of collapsing it to a string. The `Err` is the evaluator's message, so
    /// callers can fall back to the string path on failure.
    pub fn eval_json(&self, expr: &Expr) -> Result<Value, ExpressionError> {
        self.evaluate(expr)
    }

    /// Collects warnings for `ctx.*` references that don't resolve to a known
    /// runtime context variable.
    ///
    /// The check is parser-aware: it walks the AST so typo detection works even
    /// when the surrounding expression would otherwise evaluate to an empty
    /// string (the default for unresolved variables).
    pub fn collect_context_warnings(&self,
        expr: &Expr,
        warning_stage: &'static str,
    ) -> Vec<ComposeWarning> {
        let mut warnings = Vec::new();
        self.walk_context_variables(expr, &mut |name, raw| {
            if self.state.is_valid_context_variable(name) {
                return;
            }
            let mut message = format!("unknown context variable '{}'", raw);
            let suggestion = suggest(&CONTEXT_VARIABLE_DESCRIPTORS, name, 1).first().copied();
            if let Some(descriptor) = suggestion {
                message.push_str("\n  did you mean: ");
                message.push_str(&describe_for_error(descriptor));
            }
            let warning = ComposeWarning::unknown_context_variable(warning_stage, message, name);
            crate::markdown::compose::report_diagnostics::document_events::defer_unknown_context_variable(
                &warning, raw, suggestion.map(crate::catalog::Described::key),
            );
            warnings.push(warning);
        });
        warnings
    }

    fn walk_context_variables(&self,
        expr: &Expr,
        visitor: &mut dyn FnMut(&str, &str),
    ) {
        match expr {
            Expr::Variable(path) => {
                if let Some(name) = path.strip_prefix("ctx.") {
                    let first = name.split('.').next().unwrap_or(name);
                    if !first.is_empty() {
                        visitor(first, path);
                    }
                }
            }
            Expr::Paren(inner)
            | Expr::UnaryNot(inner)
            | Expr::UnaryMinus(inner) => self.walk_context_variables(inner, visitor),
            Expr::Binary { left, right, .. }
            | Expr::Comparison { left, right, .. }
            | Expr::LogicalOr { left, right } => {
                self.walk_context_variables(left, visitor);
                self.walk_context_variables(right, visitor);
            }
            Expr::Ternary {
                condition,
                then_branch,
                else_branch,
            } => {
                self.walk_context_variables(condition, visitor);
                self.walk_context_variables(then_branch, visitor);
                self.walk_context_variables(else_branch, visitor);
            }
            Expr::Index { base, index } => {
                self.walk_context_variables(base, visitor);
                self.walk_context_variables(index, visitor);
            }
            Expr::MemberAccess { base, .. } => self.walk_context_variables(base, visitor),
            Expr::CallbackCall { args, .. } => {
                for arg in args {
                    self.walk_context_variables(arg.expression(), visitor);
                }
            }
            Expr::FunctionCall { args, .. } => {
                for arg in args {
                    self.walk_context_variables(arg, visitor);
                }
            }
            _ => {}
        }
    }
}

enum StaticSelector<'a> {
    Array(i64),
    Object(&'a str),
}

fn static_selector(expr: &Expr) -> Option<StaticSelector<'_>> {
    match expr {
        Expr::NumberLiteral(value) => integer_literal(*value).map(StaticSelector::Array),
        Expr::UnaryMinus(inner) => match inner.as_ref() {
            Expr::NumberLiteral(value) => integer_literal(-*value).map(StaticSelector::Array),
            _ => None,
        },
        Expr::StringLiteral(value) => Some(StaticSelector::Object(value)),
        _ => None,
    }
}

fn integer_literal(value: f64) -> Option<i64> {
    (value.is_finite()
        && value.fract() == 0.0
        && value >= i64::MIN as f64
        && value <= i64::MAX as f64)
        .then_some(value as i64)
}

fn select_array_value(values: &[Value], index: i64) -> Option<Value> {
    let len = i64::try_from(values.len()).ok()?;
    let index = if index < 0 {
        len.checked_add(index)?
    } else {
        index
    };
    usize::try_from(index)
        .ok()
        .and_then(|index| values.get(index))
        .cloned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::EffectiveState;
    use crate::markdown::compose::interpolation::parse;
    use crate::markdown::compose::EffectiveStateBuilder;
    use crate::markdown::compose::ComposeContext;
    use serde_json::json;
    use std::collections::HashMap;

    fn test_context() -> ComposeContext {
        ComposeContext::fixed_for_testing()
    }

    fn create_test_state(data: serde_json::Value) -> EffectiveState {
        let fm: serde_json::Map<String, serde_json::Value> = match data {
            serde_json::Value::Object(obj) => obj.into_iter().collect(),
            _ => serde_json::Map::new(),
        };

        EffectiveStateBuilder::new()
            .with_frontmatter(fm)
            .with_context(test_context())
            .build()
            .unwrap()
    }

    mod eval_result {
        use super::*;

        #[test]
        fn unwrap_or_original_value() {
            let result = EvalResult::Value("hello".to_string());
            assert_eq!(result.unwrap_or_original(), "hello");
        }

        #[test]
        fn unwrap_or_original_error() {
            let result = EvalResult::Error {
                error: ExpressionError::Parse("test error".into()),
                original: "foo || bar".to_string(),
            };
            assert_eq!(result.unwrap_or_original(), "{{ foo || bar }}");
        }

        #[test]
        fn is_value() {
            let value = EvalResult::Value("x".to_string());
            let error = EvalResult::Error {
                error: ExpressionError::Parse("e".into()),
                original: "o".to_string(),
            };

            assert!(value.is_value());
            assert!(!value.is_error());
            assert!(!error.is_value());
            assert!(error.is_error());
        }
    }

    mod eval_value {
        use super::*;

        #[test]
        fn string_truthiness() {
            assert!(EvalValue::String("hello".to_string()).is_truthy());
            assert!(!EvalValue::String(String::new()).is_truthy());
        }

        #[test]
        fn number_truthiness() {
            assert!(EvalValue::Number(1.0).is_truthy());
            assert!(EvalValue::Number(-1.0).is_truthy());
            assert!(EvalValue::Number(0.5).is_truthy());
            assert!(!EvalValue::Number(0.0).is_truthy());
        }

        #[test]
        fn null_truthiness() {
            assert!(!EvalValue::Null.is_truthy());
        }

        #[test]
        fn bool_truthiness() {
            assert!(EvalValue::Bool(true).is_truthy());
            assert!(!EvalValue::Bool(false).is_truthy());
        }

        #[test]
        fn as_string_string() {
            assert_eq!(EvalValue::String("hello".to_string()).as_string(), "hello");
        }

        #[test]
        fn as_string_number_integer() {
            assert_eq!(EvalValue::Number(42.0).as_string(), "42");
        }

        #[test]
        fn as_string_number_float() {
            assert_eq!(EvalValue::Number(3.15).as_string(), "3.15");
        }

        #[test]
        fn as_string_null() {
            assert_eq!(EvalValue::Null.as_string(), "");
        }

        #[test]
        fn as_string_bool() {
            assert_eq!(EvalValue::Bool(true).as_string(), "true");
            assert_eq!(EvalValue::Bool(false).as_string(), "false");
        }

        #[test]
        fn from_json_null() {
            assert_eq!(EvalValue::from_json(&json!(null)), EvalValue::Null);
        }

        #[test]
        fn from_json_bool() {
            assert_eq!(EvalValue::from_json(&json!(true)), EvalValue::Bool(true));
            assert_eq!(EvalValue::from_json(&json!(false)), EvalValue::Bool(false));
        }

        #[test]
        fn from_json_number() {
            assert_eq!(EvalValue::from_json(&json!(42)), EvalValue::Number(42.0));
            assert_eq!(EvalValue::from_json(&json!(3.15)), EvalValue::Number(3.15));
        }

        #[test]
        fn from_json_string() {
            assert_eq!(
                EvalValue::from_json(&json!("hello")),
                EvalValue::String("hello".to_string())
            );
        }

        #[test]
        fn from_json_array() {
            let arr = json!([1, 2, 3]);
            match EvalValue::from_json(&arr) {
                EvalValue::String(s) => assert_eq!(s, "[1,2,3]"),
                _ => panic!("Expected String"),
            }
        }

        #[test]
        fn from_json_object() {
            let obj = json!({"a": 1});
            match EvalValue::from_json(&obj) {
                EvalValue::String(s) => assert!(s.contains("\"a\"")),
                _ => panic!("Expected String"),
            }
        }
    }

    mod eval_simple_variable {
        use super::*;

        #[test]
        fn presentation_values_apply_only_to_string_rendering() {
            let state = create_test_state(json!({
                "path": r"C:\work\spec.md",
                "unrelated": r"C:\work\spec.md",
                "files": [r"C:\work\first.md", r"C:\work\second.md"],
                "unrelated_files": [r"C:\work\first.md", r"C:\work\second.md"],
                "records": [{"path": r"C:\work\first.md"}],
                "mapping": {"primary": r"C:\work\first.md"},
                "index": 0,
            }));
            let presentation = HashMap::from([
                ("path".to_string(), json!("C:/work/spec.md")),
                (
                    "files".to_string(),
                    json!(["C:/work/first.md", "C:/work/second.md"]),
                ),
                (
                    "records".to_string(),
                    json!([{"path": "C:/work/first.md"}]),
                ),
                (
                    "mapping".to_string(),
                    json!({"primary": "C:/work/first.md"}),
                ),
            ]);
            let evaluator = Evaluator::new(&state).with_presentation_values(&presentation);
            let direct = parse("path").unwrap();
            let fallback = parse(r#"path || "missing""#).unwrap();
            let unrelated = parse("unrelated").unwrap();
            let unrelated_fallback = parse(r#"unrelated || "missing""#).unwrap();
            let first_file = parse("files[0]").unwrap();
            let last_file = parse("files[-1]").unwrap();
            let unrelated_file = parse("unrelated_files[0]").unwrap();
            let dynamic_index = parse("files[index]").unwrap();
            let member_path = parse("records[0].path").unwrap();
            let string_index = parse(r#"mapping["primary"]"#).unwrap();
            let render = |expr| match evaluator.eval(expr) {
                EvalResult::Value(value) => value,
                EvalResult::Error { error, .. } => panic!("unexpected evaluation error: {error}"),
            };

            assert_eq!(
                evaluator.eval_json(&direct).unwrap(),
                json!(r"C:\work\spec.md")
            );
            assert_eq!(render(&direct), "C:/work/spec.md");
            assert_eq!(render(&fallback), r"C:\work\spec.md");
            assert_eq!(render(&unrelated), r"C:\work\spec.md");
            assert_eq!(render(&unrelated_fallback), r"C:\work\spec.md");
            assert_eq!(render(&first_file), "C:/work/first.md");
            assert_eq!(render(&last_file), "C:/work/second.md");
            assert_eq!(
                evaluator.eval_json(&first_file).unwrap(),
                json!(r"C:\work\first.md")
            );
            assert_eq!(render(&unrelated_file), r"C:\work\first.md");
            assert_eq!(render(&dynamic_index), r"C:\work\first.md");
            assert_eq!(render(&member_path), "C:/work/first.md");
            assert_eq!(render(&string_index), "C:/work/first.md");
        }

        #[test]
        fn resolves_string_variable() {
            let state = create_test_state(json!({"name": "Alice"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("name").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "Alice"),
                EvalResult::Error { error, .. } => panic!("Expected Value, got error: {error}"),
            }
        }

        #[test]
        fn resolves_number_variable() {
            let state = create_test_state(json!({"count": 42}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("count").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "42"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn resolves_bool_variable() {
            let state = create_test_state(json!({"active": true}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("active").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "true"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn missing_variable_returns_empty() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("missing").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, ""),
                _ => panic!("Expected empty Value"),
            }
        }

        #[test]
        fn null_variable_returns_empty() {
            let state = create_test_state(json!({"nothing": null}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("nothing").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, ""),
                _ => panic!("Expected empty Value"),
            }
        }
    }

    mod eval_nested_variable {
        use super::*;

        #[test]
        fn resolves_nested_path() {
            let state = create_test_state(json!({
                "user": {
                    "name": "Bob",
                    "address": {
                        "city": "London"
                    }
                }
            }));
            let evaluator = Evaluator::new(&state);

            let expr = parse("user.name").unwrap();
            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "Bob"),
                _ => panic!("Expected Value"),
            }

            let expr = parse("user.address.city").unwrap();
            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "London"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn missing_nested_path_returns_empty() {
            let state = create_test_state(json!({"user": {"name": "Alice"}}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("user.missing.deep").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, ""),
                _ => panic!("Expected empty Value"),
            }
        }
    }

    mod eval_context_variable {
        use super::*;

        #[test]
        fn resolves_ctx_today() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("ctx.today").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "2024-06-15"), // From fixed_for_testing
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn resolves_ctx_year() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("ctx.year").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "2024"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn resolves_ctx_day() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("ctx.day").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "Saturday"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn ctx_unknown_returns_empty() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("ctx.unknown").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, ""),
                _ => panic!("Expected empty Value"),
            }
        }
    }

    mod eval_env_variable {
        use super::*;

        #[test]
        fn resolves_env_variable() {
            let mut ctx = test_context();
            ctx.env_mut()
                .insert("HOME".to_string(), "/home/user".to_string());

            let fm = serde_json::Map::new();
            let state = EffectiveStateBuilder::new()
                .with_frontmatter(fm)
                .with_context(ctx)
                .build()
                .unwrap();

            let evaluator = Evaluator::new(&state);
            let expr = parse("env.HOME").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "/home/user"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn missing_env_returns_empty() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("env.NONEXISTENT_VAR_12345").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, ""),
                _ => panic!("Expected empty Value"),
            }
        }
    }

    mod eval_array_interpolation {
        use super::*;

        /// Bare array interpolation renders compact JSON, so `{{ items }}` ≡
        /// `{{ as_json(items) }}` and agrees with the `+` operator.
        #[test]
        fn bare_array_renders_compact_json() {
            let state = create_test_state(json!({"items": ["a", "b", "c"]}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("items").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, r#"["a","b","c"]"#),
                EvalResult::Error { error, .. } => panic!("Expected Value, got error: {error}"),
            }
        }

        #[test]
        fn empty_array_renders_empty_json_array() {
            let state = create_test_state(json!({"items": []}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("items").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "[]"),
                _ => panic!("Expected Value"),
            }
        }

        /// `as_csv` reproduces the historical comma-joined bare-name output of
        /// the collapsed `ctx.*` list variables (spec criterion 7).
        #[test]
        fn as_csv_reproduces_comma_output() {
            let state = create_test_state(json!({"items": ["a", "b", "c"]}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("as_csv(items)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "a, b, c"),
                _ => panic!("Expected Value"),
            }
        }

        /// `as_unordered_list` reproduces the old `_list` twin's bullet output.
        #[test]
        fn as_unordered_list_reproduces_bullets() {
            let state = create_test_state(json!({"items": ["a", "b"]}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("as_unordered_list(items)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "- a\n- b"),
                _ => panic!("Expected Value"),
            }
        }

        /// The `depends_on` / `used_by` object-array shape renders as nested
        /// bullets (spec criterion 9).
        #[test]
        fn as_unordered_list_renders_object_array_nested() {
            let state = create_test_state(json!({
                "depends_on": [
                    { "package": "alpha", "dependencies": ["beta", "gamma"] }
                ]
            }));
            let evaluator = Evaluator::new(&state);
            let expr = parse("as_unordered_list(depends_on)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "- alpha\n  - beta\n  - gamma"),
                _ => panic!("Expected Value"),
            }
        }

        /// `==` compares the array value, not its rendered text: neither the
        /// line-separated interpolation output nor the JSON text equals it.
        #[test]
        fn equality_comparison_unaffected_by_line_separated_output() {
            let state = create_test_state(json!({"items": ["a", "b"]}));
            let evaluator = Evaluator::new(&state);
            for (source, expected) in [
                (r#"items == ["a", "b"] ? "yes" : "no""#, "yes"),
                (r#"items == '["a","b"]' ? "yes" : "no""#, "no"),
                (r#"items == "a\nb" ? "yes" : "no""#, "no"),
            ] {
                match evaluator.eval(&parse(source).unwrap()) {
                    EvalResult::Value(s) => assert_eq!(s, expected, "{source}"),
                    _ => panic!("Expected Value for {source}"),
                }
            }
        }
    }

    mod eval_literals {
        use super::*;

        #[test]
        fn evaluates_string_literal() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#""hello world""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "hello world"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn evaluates_single_quoted_string() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("'single quoted'").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "single quoted"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn evaluates_empty_string_literal() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#""""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, ""),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn evaluates_integer() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("42").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "42"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn evaluates_negative_integer() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("-17").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "-17"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn evaluates_float() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("3.14").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "3.14"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn evaluates_zero() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("0").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "0"),
                _ => panic!("Expected Value"),
            }
        }
    }

    mod eval_value_tests {
        use super::*;

        #[test]
        fn variable_preserves_type_string() {
            let state = create_test_state(json!({"name": "Alice"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("name").unwrap();

            match evaluator.eval_value(&expr) {
                EvalValue::String(s) => assert_eq!(s, "Alice"),
                _ => panic!("Expected String"),
            }
        }

        #[test]
        fn variable_preserves_type_number() {
            let state = create_test_state(json!({"count": 42}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("count").unwrap();

            match evaluator.eval_value(&expr) {
                EvalValue::Number(n) => assert_eq!(n, 42.0),
                _ => panic!("Expected Number"),
            }
        }

        #[test]
        fn variable_preserves_type_bool() {
            let state = create_test_state(json!({"active": true}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("active").unwrap();

            match evaluator.eval_value(&expr) {
                EvalValue::Bool(b) => assert!(b),
                _ => panic!("Expected Bool"),
            }
        }

        #[test]
        fn missing_variable_returns_null() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("missing").unwrap();

            assert_eq!(evaluator.eval_value(&expr), EvalValue::Null);
        }

        #[test]
        fn string_literal_value() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#""test""#).unwrap();

            match evaluator.eval_value(&expr) {
                EvalValue::String(s) => assert_eq!(s, "test"),
                _ => panic!("Expected String"),
            }
        }

        #[test]
        fn number_literal_value() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("99").unwrap();

            match evaluator.eval_value(&expr) {
                EvalValue::Number(n) => assert_eq!(n, 99.0),
                _ => panic!("Expected Number"),
            }
        }
    }

    mod eval_fallback {
        use super::*;

        #[test]
        fn uses_primary_if_truthy() {
            let state = create_test_state(json!({"color": "blue"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"color || "unknown""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "blue"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn uses_fallback_if_falsy() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"missing || "default""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "default"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn uses_fallback_for_empty_string() {
            let state = create_test_state(json!({"empty": ""}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"empty || "fallback""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "fallback"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn uses_fallback_for_null() {
            let state = create_test_state(json!({"nothing": null}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"nothing || "fallback""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "fallback"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn uses_fallback_for_false() {
            let state = create_test_state(json!({"flag": false}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"flag || "fallback""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "fallback"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn uses_fallback_for_zero() {
            let state = create_test_state(json!({"count": 0}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"count || "fallback""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "fallback"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn chained_fallback_uses_first_truthy() {
            let state = create_test_state(json!({"b": "second"}));
            let evaluator = Evaluator::new(&state);
            // a || b || c parses as Fallback(Fallback(a, b), c)
            let expr = parse(r#"a || b || "third""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "second"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn chained_fallback_uses_last_if_all_falsy() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"a || b || "default""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "default"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn fallback_to_variable() {
            let state = create_test_state(json!({"backup": "backup_value"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("missing || backup").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "backup_value"),
                _ => panic!("Expected Value"),
            }
        }
    }

    mod eval_ternary {
        use super::*;

        #[test]
        fn true_branch() {
            let state = create_test_state(json!({"active": true}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"active ? "yes" : "no""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "yes"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn false_branch() {
            let state = create_test_state(json!({"active": false}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"active ? "yes" : "no""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "no"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn truthy_string_condition() {
            let state = create_test_state(json!({"name": "Alice"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"name ? "present" : "absent""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "present"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn missing_condition_uses_else() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"missing ? "yes" : "no""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "no"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn branches_can_be_variables() {
            let state = create_test_state(json!({
                "active": true,
                "yes_val": "YES",
                "no_val": "NO"
            }));
            let evaluator = Evaluator::new(&state);
            let expr = parse("active ? yes_val : no_val").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "YES"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn nonzero_number_is_truthy() {
            let state = create_test_state(json!({"count": 5}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"count ? "has items" : "empty""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "has items"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn zero_is_falsy() {
            let state = create_test_state(json!({"count": 0}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"count ? "has items" : "empty""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "empty"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn nested_ternary_true_branch() {
            // a ? b ? c : d : e
            // When a is truthy and b is truthy -> c
            let state = create_test_state(json!({"a": true, "b": true}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"a ? b ? "c" : "d" : "e""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "c"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn nested_ternary_inner_false_branch() {
            // a ? b ? c : d : e
            // When a is truthy and b is falsy -> d
            let state = create_test_state(json!({"a": true, "b": false}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"a ? b ? "c" : "d" : "e""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "d"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn nested_ternary_outer_false_branch() {
            // a ? b ? c : d : e
            // When a is falsy -> e
            let state = create_test_state(json!({"a": false}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"a ? b ? "c" : "d" : "e""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "e"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn nested_ternary_in_false_branch() {
            // a ? b : c ? d : e
            // When a is falsy and c is truthy -> d
            let state = create_test_state(json!({"a": false, "c": true}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"a ? "b" : c ? "d" : "e""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "d"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn deeply_nested_ternary() {
            // a ? b ? c ? d : e : f : g
            let state = create_test_state(json!({"a": true, "b": true, "c": false}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"a ? b ? c ? "d" : "e" : "f" : "g""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "e"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn nested_ternary_with_mixed_variables_and_literals() {
            let state = create_test_state(json!({
                "flag": true,
                "name": "Alice",
                "default": "unknown"
            }));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"flag ? name ? name : default : "missing""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "Alice"),
                _ => panic!("Expected Value"),
            }
        }
    }

    mod eval_comparison {
        use super::*;

        #[test]
        fn equal_strings_match() {
            let state = create_test_state(json!({"x": "hello"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"x == "hello" ? "match" : "no match""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "match"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn equal_strings_no_match() {
            let state = create_test_state(json!({"x": "hello"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"x == "world" ? "match" : "no match""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "no match"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn equal_numbers() {
            let state = create_test_state(json!({"count": 5}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"count == 5 ? "five" : "other""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "five"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn not_equal() {
            let state = create_test_state(json!({"status": "active"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"status != "inactive" ? "running" : "stopped""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "running"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn greater_than() {
            let state = create_test_state(json!({"count": 10}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"count > 5 ? "many" : "few""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "many"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn greater_than_equal_boundary() {
            let state = create_test_state(json!({"count": 5}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"count >= 5 ? "enough" : "not enough""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "enough"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn less_than() {
            let state = create_test_state(json!({"count": 3}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"count < 5 ? "few" : "many""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "few"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn comparison_with_string_numbers() {
            // String "10" should be coerced to number for comparison
            let state = create_test_state(json!({"count": "10"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"count > 5 ? "big" : "small""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "big"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn comparison_non_numeric_string_returns_false() {
            // Non-numeric string comparison should return false
            let state = create_test_state(json!({"name": "alice"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"name > 5 ? "yes" : "no""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "no"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn comparison_both_missing_returns_false() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"a > b ? "yes" : "no""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "no"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn comparison_alone_returns_boolean_string() {
            // Direct comparison (not in ternary) returns "true" or "false"
            let state = create_test_state(json!({"x": 5}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("x > 3").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "true"),
                _ => panic!("Expected Value"),
            }
        }
    }

    mod eval_value_operators {
        use super::*;

        #[test]
        fn fallback_preserves_type() {
            let state = create_test_state(json!({"count": 42}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("count || 0").unwrap();

            match evaluator.eval_value(&expr) {
                EvalValue::Number(n) => assert_eq!(n, 42.0),
                _ => panic!("Expected Number"),
            }
        }

        #[test]
        fn fallback_returns_fallback_type() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"missing || "default""#).unwrap();

            match evaluator.eval_value(&expr) {
                EvalValue::String(s) => assert_eq!(s, "default"),
                _ => panic!("Expected String"),
            }
        }

        #[test]
        fn ternary_preserves_branch_type() {
            let state = create_test_state(json!({"active": true}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("active ? 1 : 0").unwrap();

            match evaluator.eval_value(&expr) {
                EvalValue::Number(n) => assert_eq!(n, 1.0),
                _ => panic!("Expected Number"),
            }
        }

        #[test]
        fn comparison_returns_bool() {
            let state = create_test_state(json!({"x": 5}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("x > 3").unwrap();

            match evaluator.eval_value(&expr) {
                EvalValue::Bool(b) => assert!(b),
                _ => panic!("Expected Bool"),
            }
        }
    }

    mod eval_value_as_number {
        use super::*;

        #[test]
        fn number_to_number() {
            assert_eq!(EvalValue::Number(42.0).as_number(), Some(42.0));
        }

        #[test]
        fn string_number_to_number() {
            assert_eq!(EvalValue::String("42".to_string()).as_number(), Some(42.0));
            assert_eq!(
                EvalValue::String("3.15".to_string()).as_number(),
                Some(3.15)
            );
            assert_eq!(EvalValue::String("-5".to_string()).as_number(), Some(-5.0));
        }

        #[test]
        fn non_numeric_string_returns_none() {
            assert_eq!(EvalValue::String("hello".to_string()).as_number(), None);
            assert_eq!(EvalValue::String("".to_string()).as_number(), None);
        }

        #[test]
        fn bool_to_number() {
            assert_eq!(EvalValue::Bool(true).as_number(), Some(1.0));
            assert_eq!(EvalValue::Bool(false).as_number(), Some(0.0));
        }

        #[test]
        fn null_returns_none() {
            assert_eq!(EvalValue::Null.as_number(), None);
        }
    }

    mod fn_length {
        use super::*;

        #[test]
        fn length_string() {
            let state = create_test_state(json!({"name": "Alice"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(name)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "5"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn length_array() {
            let state = create_test_state(json!({"items": [1, 2, 3]}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(items)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "3"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn length_object() {
            let state = create_test_state(json!({"data": {"a": 1, "b": 2}}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(data)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "2"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn length_number() {
            let state = create_test_state(json!({"count": 12345}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(count)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "5"),
                _ => panic!("Expected Value"),
            }
        }

        /// Ledger row 18: null is a type error (was `0`).
        #[test]
        fn length_null() {
            let state = create_test_state(json!({"nothing": null}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(nothing)").unwrap();

            assert!(evaluator.eval(&expr).is_error());
        }

        /// Ledger row 18: a missing variable is null, a type error (was `0`).
        #[test]
        fn length_missing_variable() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(missing)").unwrap();

            assert!(evaluator.eval(&expr).is_error());
        }

        /// Ledger row 18: a boolean is a type error (was `0`).
        #[test]
        fn length_bool() {
            let state = create_test_state(json!({"flag": true}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(flag)").unwrap();

            assert!(evaluator.eval(&expr).is_error());
        }

        #[test]
        fn length_empty_string() {
            let state = create_test_state(json!({"empty": ""}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(empty)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "0"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn length_empty_array() {
            let state = create_test_state(json!({"arr": []}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(arr)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "0"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn length_unicode_string() {
            // "Hello 🌍" = 5 chars ("Hello") + 1 space + 1 emoji = 7 characters
            let state = create_test_state(json!({"emoji": "Hello 🌍"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(emoji)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "7"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn length_no_args_error() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length()").unwrap();

            assert!(evaluator.eval(&expr).is_error());
        }

        #[test]
        fn length_string_literal() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"length("hello")"#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "5"),
                _ => panic!("Expected Value"),
            }
        }
    }

    mod fn_number {
        use super::*;

        #[test]
        fn number_string() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"number("42")"#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "42"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn number_string_float() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"number("3.14")"#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "3.14"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn number_already_numeric() {
            let state = create_test_state(json!({"count": 42}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("number(count)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "42"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn number_with_default() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"number("abc", -1)"#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "-1"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn number_null_uses_default() {
            let state = create_test_state(json!({"nothing": null}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("number(nothing, 99)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "99"),
                _ => panic!("Expected Value"),
            }
        }

        /// Ledger row 19: a missing (null) subject without a fallback is a
        /// type error (was `0`).
        #[test]
        fn number_missing_without_fallback_is_an_error() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("number(missing)").unwrap();

            assert!(evaluator.eval(&expr).is_error());
        }

        #[test]
        fn number_string_variable() {
            let state = create_test_state(json!({"str_num": "100"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("number(str_num)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "100"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn number_negative_string() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"number("-42")"#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "-42"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn number_no_args_error() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("number()").unwrap();

            assert!(evaluator.eval(&expr).is_error());
        }
    }

    mod fn_round {
        use super::*;

        #[test]
        fn round_number() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("round(3.7)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "4"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn round_down() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("round(3.2)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "3"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn round_string() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"round("2.8")"#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "3"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn round_variable() {
            let state = create_test_state(json!({"value": 4.5}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("round(value)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "5"), // halfway rounds away from zero
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn round_with_default() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"round("abc", 42)"#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "42"),
                _ => panic!("Expected Value"),
            }
        }

        /// Ledger row 13: a missing (null) subject without a fallback is a
        /// type error (was `0`).
        #[test]
        fn round_missing_without_fallback_is_an_error() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("round(missing)").unwrap();

            assert!(evaluator.eval(&expr).is_error());
        }

        #[test]
        fn round_negative() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("round(-3.7)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "-4"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn round_integer() {
            let state = create_test_state(json!({"n": 5}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("round(n)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "5"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn round_no_args_error() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("round()").unwrap();

            assert!(evaluator.eval(&expr).is_error());
        }
    }

    mod unknown_function {
        use super::*;

        #[test]
        fn unknown_function_error() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("unknown(x)").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Error { error, original } => {
                    assert!(error.to_string().contains("Unknown function"));
                    assert!(original.contains("unknown"));
                }
                _ => panic!("Expected Error"),
            }
        }

        #[test]
        fn unknown_function_eval_value_returns_null() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("unknown(x)").unwrap();

            assert_eq!(evaluator.eval_value(&expr), EvalValue::Null);
        }
    }

    mod function_in_expressions {
        use super::*;

        #[test]
        fn length_in_ternary() {
            let state = create_test_state(json!({"name": "Alice"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"length(name) >= 10 ? "long" : "short""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "short"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn length_in_ternary_long() {
            let state = create_test_state(json!({"name": "Christopher"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"length(name) >= 10 ? "long" : "short""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "long"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn function_in_comparison() {
            let state = create_test_state(json!({"items": [1, 2, 3, 4, 5]}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"length(items) > 3 ? "many" : "few""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "many"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn function_standalone_eval_value() {
            let state = create_test_state(json!({"name": "Bob"}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("length(name)").unwrap();

            match evaluator.eval_value(&expr) {
                EvalValue::Number(n) => assert_eq!(n, 3.0),
                _ => panic!("Expected Number"),
            }
        }

        #[test]
        fn function_in_fallback() {
            let state = create_test_state(json!({"items": []}));
            let evaluator = Evaluator::new(&state);
            // length(items) is 0 which is falsy, so fallback is used
            let expr = parse(r#"length(items) || "no items""#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(s) => assert_eq!(s, "no items"),
                _ => panic!("Expected Value"),
            }
        }
    }

    mod condition_helpers {
        use super::*;

        #[test]
        fn unary_not_truthiness() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("!missing").unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(v) => assert_eq!(v, "true"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn has_key_function() {
            let state = create_test_state(json!({"user": {"name": "Alice"}}));
            let evaluator = Evaluator::new(&state);
            let expr = parse(r#"has_key(user, "name")"#).unwrap();

            match evaluator.eval(&expr) {
                EvalResult::Value(v) => assert_eq!(v, "true"),
                _ => panic!("Expected Value"),
            }
        }

        #[test]
        fn and_or_functions() {
            let state = create_test_state(json!({"a": true, "b": false}));
            let evaluator = Evaluator::new(&state);

            let and_expr = parse("and(a, b)").unwrap();
            let or_expr = parse("or(a, b)").unwrap();

            match evaluator.eval(&and_expr) {
                EvalResult::Value(v) => assert_eq!(v, "false"),
                _ => panic!("Expected Value"),
            }
            match evaluator.eval(&or_expr) {
                EvalResult::Value(v) => assert_eq!(v, "true"),
                _ => panic!("Expected Value"),
            }
        }
    }

    /// Integration coverage for the operators, access forms, and helpers
    /// added during the expression-syntax expansion. These tests exercise
    /// the full path from `{{ ... }}` parsing through evaluation to ensure
    /// new functionality is reachable from interpolation.
    mod expression_syntax_integration {
        use super::*;

        fn render(state: &EffectiveState, source: &str) -> String {
            let evaluator = Evaluator::new(state);
            let expr = parse(source).unwrap_or_else(|e| panic!("parse {source:?}: {e}"));
            match evaluator.eval(&expr) {
                EvalResult::Value(s) => s,
                EvalResult::Error { error, .. } => {
                    panic!("eval {source:?} returned error: {error}")
                }
            }
        }

        #[test]
        fn arithmetic_in_interpolation() {
            let state = create_test_state(json!({ "count": 10 }));
            assert_eq!(render(&state, "count + 5"), "15");
            assert_eq!(render(&state, "count - 4"), "6");
            assert_eq!(render(&state, "count * 2"), "20");
            assert_eq!(render(&state, "count / 4"), "2.5");
            assert_eq!(render(&state, "count % 3"), "1");
        }

        #[test]
        fn string_concatenation_via_plus() {
            let state = create_test_state(json!({ "name": "Alice", "n": 3 }));
            assert_eq!(render(&state, r#""hello, " + name"#), "hello, Alice");
            assert_eq!(render(&state, r#"n + " items""#), "3 items");
        }

        #[test]
        fn less_than_or_equal_in_ternary() {
            let state = create_test_state(json!({ "count": 3 }));
            assert_eq!(render(&state, r#"count <= 3 ? "small" : "big""#), "small");
            let state = create_test_state(json!({ "count": 4 }));
            assert_eq!(render(&state, r#"count <= 3 ? "small" : "big""#), "big");
        }

        #[test]
        fn bracket_index_access() {
            let state = create_test_state(json!({ "items": ["a", "b", "c"] }));
            assert_eq!(render(&state, "items[0]"), "a");
            assert_eq!(render(&state, "items[-1]"), "c");
            // out-of-range -> null -> empty string
            assert_eq!(render(&state, "items[99]"), "");
        }

        #[test]
        fn bracket_object_key_access() {
            let state = create_test_state(json!({ "config": { "theme": "dark" } }));
            assert_eq!(render(&state, r#"config["theme"]"#), "dark");
            assert_eq!(render(&state, r#"config["missing"]"#), "");
        }

        #[test]
        fn chained_index_and_member_access() {
            let state = create_test_state(json!({
                "items": [{ "name": "first" }, { "name": "second" }]
            }));
            assert_eq!(render(&state, "items[-1].name"), "second");
            assert_eq!(render(&state, "items[0].name"), "first");
        }

        #[test]
        fn type_predicates_in_interpolation() {
            let state = create_test_state(json!({
                "tags": ["one"], "title": "doc", "count": 3
            }));
            assert_eq!(render(&state, "is_array(tags)"), "true");
            assert_eq!(render(&state, "is_string(title)"), "true");
            assert_eq!(render(&state, "is_number(count)"), "true");
            assert_eq!(render(&state, "is_empty(missing)"), "true");
            assert_eq!(render(&state, "is_empty(tags)"), "false");
        }

        #[test]
        fn collection_and_math_helpers() {
            let state = create_test_state(json!({ "items": [10, 20, 30] }));
            assert_eq!(render(&state, "first(items)"), "10");
            assert_eq!(render(&state, "last(items)"), "30");
            assert_eq!(render(&state, "min(2, 5)"), "2");
            assert_eq!(render(&state, "max(2, 5)"), "5");
            assert_eq!(render(&state, "abs(-7)"), "7");
        }

        #[test]
        fn string_predicates_and_mutations() {
            let state = create_test_state(json!({ "title": "Hello World" }));
            assert_eq!(render(&state, r#"starts_with(title, "Hello")"#), "true");
            assert_eq!(render(&state, r#"ends_with(title, "World")"#), "true");
            assert_eq!(render(&state, "lower(title)"), "hello world");
            assert_eq!(render(&state, "upper(title)"), "HELLO WORLD");
            assert_eq!(render(&state, "kebab_case(title)"), "hello-world");
            assert_eq!(render(&state, "snake_case(title)"), "hello_world");
            assert_eq!(render(&state, "camel_case(title)"), "helloWorld");
            assert_eq!(render(&state, "pascal_case(title)"), "HelloWorld");
        }

        #[test]
        fn date_validators_in_interpolation() {
            let state = create_test_state(json!({
                "good_date": "2024-06-15",
                "bad_date": "06-15-2024",
                "good_dt": "2024-06-15T12:30:00Z"
            }));
            assert_eq!(render(&state, "is_date(good_date)"), "true");
            assert_eq!(render(&state, "is_date(bad_date)"), "false");
            assert_eq!(render(&state, "is_date_time(good_dt)"), "true");
            assert_eq!(render(&state, "is_date(missing)"), "false");
        }

        #[test]
        fn null_propagation_through_helpers() {
            let state = create_test_state(json!({}));
            assert_eq!(render(&state, "lower(missing)"), "");
            assert_eq!(render(&state, "first(missing)"), "");
            // Ledger row 10: arithmetic does not admit null (it propagated).
            let evaluator = Evaluator::new(&state);
            assert!(evaluator.eval(&parse("min(missing, 5)").unwrap()).is_error());
        }

        #[test]
        fn arithmetic_division_by_zero_surfaces_error() {
            let state = create_test_state(json!({}));
            let evaluator = Evaluator::new(&state);
            let expr = parse("10 / 0").unwrap();
            assert!(evaluator.eval(&expr).is_error());
        }

        #[test]
        fn arithmetic_non_numeric_operand_errors() {
            let state = create_test_state(json!({ "items": [1, 2, 3] }));
            let evaluator = Evaluator::new(&state);
            let expr = parse("items - 1").unwrap();
            assert!(evaluator.eval(&expr).is_error());
        }
    }
}
