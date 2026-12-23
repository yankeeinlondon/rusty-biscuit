//! Design-time call checking: the five argument-type categories, whole-call
//! classification, and the passive walk that finds every authored call.
//!
//! Composition and DMLS both read these answers, so an editor error and a
//! composition rejection cannot disagree. Everything here is passive: no
//! expression is evaluated, no handler is entered, nothing reads a file or a
//! provider. A literal is judged by binding its value through the runtime
//! binder; any other argument by its design-time type at the call site, read
//! from a [`TypeScope`] so guards narrow it.
//!
//! A recursive-typed argument keeps its named reference and is judged through
//! the definition table its scope carries
//! ([`DeclaredTypes::with_definitions`](super::DeclaredTypes::with_definitions)):
//! subtyping is coinductive and conversion fit reads the reference's body
//! without re-entering it, so every check terminates.
//!
//! The rules are the spec's (`2026-10-28-schema-enhancements`, "Argument-Type
//! Categories"); `docs/` describes them for authors.
//!
//! ## Examples
//!
//! ```
//! use darkmatter::markdown::compose::expression::{
//!     ArgumentCategory, DeclaredTypes, TypeScope, check_expression_calls, parse_spanned,
//! };
//! use simplified_schema::parse_yaml_schema;
//!
//! let schema = parse_yaml_schema(&serde_yaml_ng::from_str("flag: boolean(required)").unwrap()).unwrap();
//! let declared = DeclaredTypes::new(Some(&schema));
//! let expr = parse_spanned("true ? 'ok' : min(flag, 5)").unwrap();
//! let checks = check_expression_calls(&expr, &TypeScope::unguarded(&declared));
//! assert_eq!(checks[0].category(), ArgumentCategory::Incompatible);
//! ```

use std::fmt;

use serde_json::Value;

use super::absence::branch_scope;
use simplified_schema::expression::ast::{
    Expr, ObjectEntry, SpannedCallArgument, SpannedCallback, SpannedExpr, SpannedExprKind, SpannedObjectEntry,
};
use super::call_binding::{
    CallBindingError, CompiledParameter, CompiledSignature, FunctionRegistration, NoNamedTypes, SignatureProblem,
    shape_from_property_def_with_definitions,
};
use super::data::options::HeaderMode;
use super::functions;
use super::prepared::PreparedValue;
use super::scope::{ObjectEntryType, Polarity, Shape as ScopeShape, TypeScope};
use simplified_schema::coercion::{Additional, ContentFormat, NumberShape, Shape, ValueKind, bind};
use simplified_schema::simplified::serialize_property_atom;
use simplified_schema::{
    Constraint, DefinitionTable, PropertyAtom, PropertyDef, SimplifiedType, TypeExpr, is_subtype_with_definitions,
};
use crate::markdown::span::SourceSpan;

/// How an argument's design-time type relates to a parameter's type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArgumentCategory {
    /// 1: a perfect match, or a conversion that is always safe.
    Compatible,
    /// 2: a perfect match if the value exists; it may be `null`, which the
    /// parameter rejects.
    NullableMatch,
    /// 3: might be the right type, might not.
    Uncertain,
    /// 4: the type is not known.
    Unknown,
    /// 5: known to be wrong.
    Incompatible,
}

impl ArgumentCategory {
    /// The category's number in the spec's table, 1 to 5.
    pub fn number(self) -> u8 {
        match self {
            Self::Compatible => 1,
            Self::NullableMatch => 2,
            Self::Uncertain => 3,
            Self::Unknown => 4,
            Self::Incompatible => 5,
        }
    }

    /// Order of concern: a proven error outranks a possible one, which
    /// outranks an unknown type, which outranks a possible `null`.
    fn rank(self) -> u8 {
        match self {
            Self::Compatible => 0,
            Self::NullableMatch => 1,
            Self::Unknown => 2,
            Self::Uncertain => 3,
            Self::Incompatible => 4,
        }
    }

    fn worst(self, other: Self) -> Self {
        if other.rank() > self.rank() { other } else { self }
    }
}

impl fmt::Display for ArgumentCategory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "category {}", self.number())
    }
}

/// An argument's design-time type.
#[derive(Debug, Clone, PartialEq)]
pub enum ArgumentType {
    /// Inline syntax accepted only by a function parameter; never a JSON value.
    Callback,
    /// A literal, judged by its value.
    Literal(Value),
    /// A typed value: the narrowed type of a variable at the call site, a
    /// call's declared return type, or the type of a `||` or `?:` operand
    /// union.
    Typed(ScopeShape),
    /// No usable type: an undeclared or untyped variable, a call or operator
    /// expression whose type is `unknown`.
    Unknown,
    /// An object literal with some literal members and some it cannot
    /// read: computed members, or keys an opaque spread may supply. It is
    /// classified, and displays, as [`Self::Typed`] with `shape`; its
    /// literal members stay visible to the checks that judge a value no
    /// computed member can change (a literal `load_data` option).
    PartialObject {
        /// The whole object's type.
        shape: ScopeShape,
        /// The members whose final value is a literal: written as one, or
        /// supplied by a literal object spread, after every later entry.
        literals: serde_json::Map<String, Value>,
        /// The names of the members whose final value is computed.
        computed: Vec<String>,
        /// Whether a spread whose fields are not literal may supply keys
        /// beyond `literals` and `computed`.
        opaque: bool,
    },
}

impl ArgumentType {
    /// The design-time type of `arg` at the site `scope` describes.
    ///
    /// Literals (including lists and objects of literals, and a negated
    /// number) carry their value; an object literal mixing literal and
    /// computed members is a [`Self::PartialObject`]; anything else carries
    /// [`expression_type`].
    pub fn of(arg: &SpannedExpr, scope: &TypeScope<'_>) -> Self {
        if let Some(value) = literal_value(arg) {
            return Self::Literal(value);
        }
        match expression_type(arg, scope) {
            ScopeShape::Unknown { .. } => Self::Unknown,
            shape @ ScopeShape::Arms { .. } => match partial_object(arg) {
                Some((literals, computed, opaque)) => Self::PartialObject { shape, literals, computed, opaque },
                None => Self::Typed(shape),
            },
        }
    }
}

/// The literal members, the computed member names, and whether an opaque
/// spread may supply other keys, of an object literal that has at least one
/// literal member and something it cannot read.
///
/// Entries fold in written order, as evaluation merges them: a literal
/// object spread supplies its members, a `null` spread nothing, and a later
/// entry replaces an earlier one's key. A spread of anything else may supply
/// any key, so it discards every member read before it; members written
/// after it stay readable.
fn partial_object(arg: &SpannedExpr) -> Option<(serde_json::Map<String, Value>, Vec<String>, bool)> {
    let entries = match &arg.kind {
        SpannedExprKind::Paren(inner) => return partial_object(inner),
        SpannedExprKind::ObjectLiteral(entries) => entries,
        _ => return None,
    };
    let mut literals = serde_json::Map::new();
    let mut computed: Vec<String> = Vec::new();
    let mut opaque = false;
    for entry in entries {
        match entry {
            SpannedObjectEntry::Field { key, value } => {
                computed.retain(|name| *name != key.value);
                match literal_value(value) {
                    Some(value) => {
                        literals.insert(key.value.clone(), value);
                    }
                    None => {
                        literals.remove(&key.value);
                        computed.push(key.value.clone());
                    }
                }
            }
            SpannedObjectEntry::Spread { operand } => match literal_value(operand) {
                Some(Value::Object(fields)) => {
                    computed.retain(|name| !fields.contains_key(name));
                    literals.extend(fields);
                }
                Some(Value::Null) => {}
                _ => {
                    literals.clear();
                    computed.clear();
                    opaque = true;
                }
            },
        }
    }
    (!literals.is_empty() && (!computed.is_empty() || opaque)).then_some((literals, computed, opaque))
}

/// The design-time type of `expr` at the site `scope` describes, without
/// evaluating anything:
///
/// | Expression | Type |
/// |---|---|
/// | a literal | that value |
/// | a variable, or a constant path on one | its type in `scope` |
/// | an object literal | a closed object declaring each member at its own type (shorthand `{a, b}` is `{a: a, b: b}`); spreads fold in written order ([`ScopeShape::object_of_entries`]) |
/// | an array literal | an array of the union of its items' types |
/// | a call | the union of the declared `returns` of every overload its argument count can select |
/// | `load_data(file, '<contract>')`, with or without an options argument | the literal contract's type (named references `unknown`), with `null` when `file` may be null; `null` for a literal `null` file |
/// | `load_data(file)`, or `load_data(file, null, options?)` | provisionally `{ <string>: unknown } \| unknown[]`; `{ <string>: unknown }[]` for a provable CSV/TSV read with object rows, `unknown[][]` with `header: false`; `null` added as for a contract |
/// | `try(expr, fallback)` | the union of both operands' types; an authored `[]` operand adds nothing when the other operand's type provably accepts `[]` |
/// | `x \|\| y` | `x`'s type without `null`, joined with `y`'s type where `x` is falsy |
/// | `c ? a : b` | `a`'s type where `c` holds, joined with `b`'s where it does not |
/// | any other operator | `unknown` |
///
/// Joins use [`ScopeShape::union`]. A call's own arguments are checked as a
/// call of their own ([`check_expression_calls`]); typing the call never
/// suppresses their findings.
pub fn expression_type(expr: &SpannedExpr, scope: &TypeScope<'_>) -> ScopeShape {
    if let Some(value) = literal_value(expr)
        && !value.is_array() && !value.is_object()
    {
        return ScopeShape::of_literal(&value);
    }
    match &expr.kind {
        SpannedExprKind::Paren(inner) => expression_type(inner, scope),
        SpannedExprKind::ObjectLiteral(entries) => ScopeShape::object_of_entries(
            entries
                .iter()
                .map(|entry| match entry {
                    SpannedObjectEntry::Field { key, value } => {
                        ObjectEntryType::Field(key.value.clone(), expression_type(value, scope))
                    }
                    SpannedObjectEntry::Spread { operand } => ObjectEntryType::Spread(expression_type(operand, scope)),
                })
                .collect(),
            scope.definitions(),
        ),
        SpannedExprKind::ArrayLiteral(items) => ScopeShape::array_of(
            &items
                .iter()
                .map(|item| expression_type(item, scope))
                .reduce(|left, right| left.union(&right))
                .unwrap_or(ScopeShape::Unknown { non_null: false }),
        ),
        SpannedExprKind::FunctionCall { name, args } => {
            // A list's declaration facts type an uncontracted read of it; an
            // explicit `as` keeps typing its call.
            if is_load_data(name)
                && args.get(1).is_none_or(|contract| literal_value(contract).is_some_and(|value| value.is_null()))
                && let Some(rows) = scope.declared().list_fact(expr)
            {
                return rows.clone();
            }
            // An editor's observation of this very call types it by what it
            // returned.
            if is_load_data(name)
                && let Some(observed) = scope.declared().observed_call(expr)
            {
                return observed.clone();
            }
            load_data_type(name, args, scope)
                .or_else(|| try_type(name, args, scope))
                .unwrap_or_else(|| call_returns(name, args.len()))
        }
        SpannedExprKind::CallbackCall { name, args } => {
            let Some(SpannedCallArgument::Callback(callback)) = args.get(1) else {
                return call_returns(name, args.len());
            };
            let item = callback_item(args, scope);
            let Ok(inner) = item.enter_spanned(scope, scope.lexical(), &callback.pattern) else {
                return call_returns(name, args.len());
            };
            let result = if name.eq_ignore_ascii_case("map") {
                expression_type(&callback.body, &inner)
            } else if name.eq_ignore_ascii_case("filter") {
                let kept = inner.assume(&callback.body.erase(), Polarity::True);
                let rebound = item.enter(&kept, scope.lexical(), &super::BindingPattern::Identifier("__item".into()))
                    .expect("an identifier accepts every item shape");
                rebound.type_of(&item.subject()).shape().clone()
            } else {
                return call_returns(name, args.len());
            };
            ScopeShape::array_of(&result)
        },
        SpannedExprKind::LogicalOr { left, right } => {
            let present = expression_type(left, scope).without_null();
            present.union(&expression_type(right, &scope.assume(&left.erase(), Polarity::False)))
        }
        SpannedExprKind::Ternary {
            condition,
            then_branch,
            else_branch,
        } => {
            let condition = condition.erase();
            let then_type = expression_type(then_branch, &scope.assume(&condition, Polarity::True));
            then_type.union(&expression_type(else_branch, &scope.assume(&condition, Polarity::False)))
        }
        _ => scope
            .type_of_expr(&expr.erase())
            .map_or(ScopeShape::Unknown { non_null: false }, |ty| ty.shape().clone()),
    }
}

/// Whether a call to `name` dispatches to the built-in `load_data`, by any
/// spelling (`LOAD_DATA`, the `loaddata` alias).
fn is_load_data(name: &str) -> bool {
    functions::inspect_registration(name, |registration| registration.name() == LOAD_DATA).unwrap_or(false)
}

/// The canonical name of the data-loading function.
const LOAD_DATA: &str = "load_data";

/// The type a `load_data` call returns when its `as` is a literal contract
/// the passive judgment accepts; `None` (the catalog's `any | null`) for a
/// computed or invalid contract. Options, literal or computed, never change
/// a contracted call's type.
///
/// An uncontracted call (one argument, or a literal `null` `as`) has no
/// declared result, so its type is provisional ([`uncontracted_type`]): an
/// open object or an array of unknown items, which proves no member absent.
///
/// A named-type reference, which a shape cannot resolve, is `unknown` in
/// place. The signature's null passthrough survives: a literal `null` file
/// returns `null`, and a file that may be `null` adds `null` to the type.
fn load_data_type(name: &str, args: &[SpannedExpr], scope: &TypeScope<'_>) -> Option<ScopeShape> {
    let (file, contract, options) = match args {
        [file] => (file, None, None),
        [file, contract] => (file, Some(contract), None),
        [file, contract, options] => (file, Some(contract), Some(options)),
        _ => return None,
    };
    if !is_load_data(name) {
        return None;
    }
    let carrier = contract.map_or(Some(Value::Null), literal_value)?;
    let denoted = if carrier.is_null() {
        uncontracted_type(file, options)
    } else {
        let written = super::data::written_contract(&carrier)?;
        let mut denoted = super::data::judge_written_contract(&written).ok()?;
        unresolved_as_unknown(&mut denoted);
        ScopeShape::of_type(&denoted)
    };
    let file = expression_type(file, scope);
    Some(match &file {
        ScopeShape::Arms { arms, nullable: true } if arms.is_empty() => file,
        file if file.admits_null() => denoted.union(&ScopeShape::of_literal(&Value::Null)),
        _ => denoted,
    })
}

/// The provisional type of an uncontracted `load_data` call: an open object
/// or an array of unknown items, since any parsed root becomes one of them.
/// A read the call provably makes as CSV or TSV (a literal `format`, else a
/// literal file's extension, with literal options) narrows it by its header
/// mode: objects with open keys for a header record or explicit names,
/// `unknown[][]` for `header: false`.
fn uncontracted_type(file: &SpannedExpr, options: Option<&SpannedExpr>) -> ScopeShape {
    let options = match options.map(literal_value) {
        None => Some(serde_json::Map::new()),
        Some(Some(Value::Null)) => Some(serde_json::Map::new()),
        Some(Some(Value::Object(members))) => Some(members),
        Some(_) => None,
    };
    let tabular_rows = options.and_then(|options| {
        let format = match options.get("format") {
            Some(Value::String(name)) => super::data::options::format_from_name(name)?,
            None | Some(Value::Null) => match literal_value(file)? {
                Value::String(path) => format_of_path(&path)?,
                _ => return None,
            },
            Some(_) => return None,
        };
        if !matches!(format, biscuit_file::DataFormat::Csv | biscuit_file::DataFormat::Tsv) {
            return None;
        }
        match options.get("header") {
            None | Some(Value::Null | Value::Bool(true) | Value::Array(_)) => Some(open_object()),
            Some(Value::Bool(false)) => Some(ScopeShape::array_of(&ScopeShape::Unknown { non_null: false })),
            Some(_) => None,
        }
    });
    match tabular_rows {
        Some(row) => ScopeShape::array_of(&row),
        None => open_object().union(&ScopeShape::array_of(&ScopeShape::Unknown { non_null: false })),
    }
}

/// An object with unknown keys, each of unknown type.
fn open_object() -> ScopeShape {
    super::data::judge_written_contract("{ <string>: unknown }")
        .map_or(ScopeShape::Unknown { non_null: true }, |def| ScopeShape::of_type(&def))
}

/// The type a two-operand `try(expr, fallback)` call returns: either
/// operand may be the result, so the union of their types, each read in the
/// call's own scope (neither operand narrows the other). `None` for another
/// function or argument count.
///
/// An authored `[]` operand (through parentheses) would add `unknown[]` and
/// erase a typed array's items, so it contributes nothing when some
/// alternative of the other operand's type provably accepts `[]`, judged
/// with the scope's definitions. Otherwise (a `min(1)` array, a non-empty
/// tuple, an object, a recursive reference that cannot be proven) the
/// ordinary union stands. General array-literal typing is unchanged.
fn try_type(name: &str, args: &[SpannedExpr], scope: &TypeScope<'_>) -> Option<ScopeShape> {
    let [expr, fallback] = args else {
        return None;
    };
    if !functions::inspect_registration(name, |registration| registration.name() == TRY).unwrap_or(false) {
        return None;
    }
    let expr_type = expression_type(expr, scope);
    let fallback_type = expression_type(fallback, scope);
    let absorbs_empty = |other: &ScopeShape| match other {
        ScopeShape::Unknown { .. } => true,
        ScopeShape::Arms { arms, .. } => arms.iter().any(|arm| {
            simplified_schema::completion::alternative_accepts_in(arm, &Value::Array(Vec::new()), scope.definitions())
        }),
    };
    Some(match (is_empty_array_literal(expr), is_empty_array_literal(fallback)) {
        (false, true) if absorbs_empty(&expr_type) => expr_type,
        (true, false) if absorbs_empty(&fallback_type) => fallback_type,
        _ => expr_type.union(&fallback_type),
    })
}

/// The canonical name of the recovery form.
const TRY: &str = "try";

/// Whether `expr` is the literal `[]`, through parentheses.
fn is_empty_array_literal(expr: &SpannedExpr) -> bool {
    match &expr.kind {
        SpannedExprKind::Paren(inner) => is_empty_array_literal(inner),
        SpannedExprKind::ArrayLiteral(items) => items.is_empty(),
        _ => false,
    }
}

/// Rewrites every named-type reference in `def`, at any depth, to `unknown`.
fn unresolved_as_unknown(def: &mut PropertyDef) {
    match def {
        PropertyDef::Single(atom) => unresolved_atom_as_unknown(atom),
        PropertyDef::Union(atoms) => atoms.iter_mut().for_each(unresolved_atom_as_unknown),
    }
}

fn unresolved_atom_as_unknown(atom: &mut PropertyAtom) {
    match &mut atom.ty {
        // A pending template type is untyped here, like an unresolved
        // reference: the check proves nothing against an unknown type.
        TypeExpr::Imported { .. } | TypeExpr::Ref(_) | TypeExpr::Slot(_) => {
            atom.ty = TypeExpr::Primitive(SimplifiedType::Unknown);
            atom.constraints.retain(|constraint| matches!(constraint, Constraint::Required));
        }
        TypeExpr::InlineObject(shape) => {
            shape.properties.values_mut().for_each(unresolved_as_unknown);
            shape.pattern_keys.iter_mut().for_each(|pattern| unresolved_as_unknown(&mut pattern.def));
        }
        TypeExpr::Union(arms) => arms.iter_mut().for_each(unresolved_atom_as_unknown),
        TypeExpr::Tuple(tuple) => {
            tuple.elements.iter_mut().for_each(|element| unresolved_as_unknown(&mut element.def));
            if let Some(spread) = tuple.spread.as_deref_mut() {
                unresolved_atom_as_unknown(spread);
            }
        }
        TypeExpr::Primitive(_) | TypeExpr::Function(_) => {}
    }
}

/// The union of the declared `returns` of every overload of `name` that
/// takes `count` arguments; `unknown` for a name nothing dispatches or a
/// count no overload takes. Overloads are never selected by argument type.
fn call_returns(name: &str, count: usize) -> ScopeShape {
    functions::inspect_registration(name, |registration| {
        registration
            .overloads()
            .iter()
            .filter(|signature| signature.accepts_count(count))
            .map(|signature| ScopeShape::of_type(signature.declared_returns()))
            .reduce(|left, right| left.union(&right))
    })
    .flatten()
    .unwrap_or(ScopeShape::Unknown { non_null: false })
}

impl fmt::Display for ArgumentType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Literal(value) => write!(f, "literal {value}"),
            Self::Callback => f.write_str("inline callback"),
            Self::PartialObject { shape, .. } => Self::Typed(shape.clone()).fmt(f),
            Self::Unknown | Self::Typed(ScopeShape::Unknown { .. }) => f.write_str("unknown"),
            Self::Typed(ScopeShape::Arms { arms, nullable }) => {
                let mut parts: Vec<String> = arms.iter().map(type_text).collect();
                if *nullable {
                    parts.push("null".to_string());
                }
                if parts.is_empty() {
                    parts.push("never".to_string());
                }
                f.write_str(&parts.join(" | "))
            }
        }
    }
}

/// An alternative's type as an argument has it: presence markers describe
/// the property, not the value.
fn type_text(atom: &PropertyAtom) -> String {
    let mut bare = atom.clone();
    bare.description = None;
    bare.constraints.retain(|constraint| !matches!(constraint, Constraint::Required));
    serialize_property_atom(&bare)
}

/// The category of passing an argument of design-time type `source` to
/// `parameter`, ignoring every other argument of the call.
///
/// A literal binds through the runtime binder (category 1 or 5). For a typed
/// argument an exact fit is [`is_subtype`]; otherwise the engine's
/// conversion rules decide, judged on types: constraints and refinements are
/// checked at runtime and never warn. Registered source exclusions apply.
/// Use [`check_call`] for a whole call: arity, overloads, and numeric
/// recovery change an argument's verdict.
///
/// A recursive reference in `source` resolves in nothing here, so its
/// argument is category 4; use [`classify_argument_with_definitions`].
pub fn classify_argument(source: &ArgumentType, parameter: &CompiledParameter) -> ArgumentCategory {
    classify_argument_with_definitions(source, parameter, &DefinitionTable::default())
}

/// [`classify_argument`] for a source whose recursive references point into
/// `definitions`.
pub fn classify_argument_with_definitions(
    source: &ArgumentType,
    parameter: &CompiledParameter,
    definitions: &DefinitionTable,
) -> ArgumentCategory {
    if let ArgumentType::PartialObject { shape, .. } = source {
        return classify_argument_with_definitions(&ArgumentType::Typed(shape.clone()), parameter, definitions);
    }
    if matches!(source, ArgumentType::Callback) {
        return if parameter.callback().is_some_and(|callback| {
            let parameters = callback.parameters.as_slice();
            parameters.len() == 1 && !parameters[0].optional && !parameters[0].rest
        }) { ArgumentCategory::Compatible } else { ArgumentCategory::Incompatible };
    }
    if parameter.callback().is_some() {
        return ArgumentCategory::Incompatible;
    }
    match source {
        ArgumentType::Callback | ArgumentType::PartialObject { .. } => unreachable!("classified above"),
        ArgumentType::Literal(value) => {
            if parameter.binds(value) {
                ArgumentCategory::Compatible
            } else {
                ArgumentCategory::Incompatible
            }
        }
        // `unknown | null` takes every value, so even an unknown one fits.
        ArgumentType::Unknown | ArgumentType::Typed(ScopeShape::Unknown { .. })
            if parameter.admits_null() && accepts_every_value(parameter.shape()) =>
        {
            ArgumentCategory::Compatible
        }
        ArgumentType::Unknown | ArgumentType::Typed(ScopeShape::Unknown { .. }) => ArgumentCategory::Unknown,
        ArgumentType::Typed(ScopeShape::Arms { arms, nullable }) => {
            let null_fits = parameter.admits_null();
            let mut fits = Vec::with_capacity(arms.len() + 1);
            for arm in arms {
                fits.push(arm_fit(arm, parameter, definitions));
            }
            if *nullable {
                fits.push(if null_fits { Fit::Fits } else { Fit::Wrong });
            }
            if fits.is_empty() {
                return ArgumentCategory::Compatible;
            }
            let non_null = &fits[..arms.len()];
            if fits.iter().all(|fit| *fit == Fit::Wrong) {
                ArgumentCategory::Incompatible
            } else if non_null.iter().all(|fit| *fit == Fit::Fits) {
                if *nullable && !null_fits {
                    if arms.is_empty() {
                        ArgumentCategory::Incompatible
                    } else {
                        ArgumentCategory::NullableMatch
                    }
                } else {
                    ArgumentCategory::Compatible
                }
            } else if non_null.contains(&Fit::Unknown) && !non_null.contains(&Fit::Wrong) && !non_null.contains(&Fit::Maybe) {
                ArgumentCategory::Unknown
            } else {
                ArgumentCategory::Uncertain
            }
        }
    }
}

fn accepts_every_value(shape: &Shape) -> bool {
    match shape {
        Shape::Any => true,
        Shape::Union(options) => options.iter().any(|option| matches!(option, Shape::Any)),
        _ => false,
    }
}

/// Whether one non-null source alternative fits a parameter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fit {
    Fits,
    Maybe,
    Unknown,
    Wrong,
}

impl Fit {
    fn best(self, other: Self) -> Self {
        let rank = |fit: Self| match fit {
            Self::Fits => 3,
            Self::Maybe => 2,
            Self::Unknown => 1,
            Self::Wrong => 0,
        };
        if rank(other) > rank(self) { other } else { self }
    }

    /// Every value fits only if every part fits; every value is wrong only
    /// if every part is.
    fn all(fits: impl IntoIterator<Item = Self>) -> Self {
        let fits: Vec<Self> = fits.into_iter().collect();
        if fits.is_empty() || fits.iter().all(|fit| *fit == Self::Fits) {
            Self::Fits
        } else if fits.iter().all(|fit| *fit == Self::Wrong) {
            Self::Wrong
        } else if fits.iter().all(|fit| matches!(fit, Self::Fits | Self::Unknown)) {
            Self::Unknown
        } else {
            Self::Maybe
        }
    }
}

fn arm_fit(arm: &PropertyAtom, parameter: &CompiledParameter, definitions: &DefinitionTable) -> Fit {
    // A literal alternative (a guard narrowed to `literal('release')`) is a
    // value: the binder decides it.
    if let Some(value) = arm.literal_value().filter(|_| !arm.is_array) {
        return if parameter.binds(value) { Fit::Fits } else { Fit::Wrong };
    }
    let Ok(source) = shape_from_property_def_with_definitions(&PropertyDef::Single(arm.clone()), &NoNamedTypes, definitions)
    else {
        return Fit::Unknown;
    };
    let excluded = parameter.excluded_sources();
    if !excluded.is_empty() {
        let kinds = source_kinds(&source);
        if !kinds.is_empty() && kinds.iter().all(|kind| excluded.contains(kind)) {
            return Fit::Wrong;
        }
        if kinds.iter().any(|kind| excluded.contains(kind)) {
            return fit(&source, parameter.shape()).best(Fit::Wrong).min_maybe();
        }
    }
    if subtype_of_parameter(arm, parameter.declared(), definitions) {
        return Fit::Fits;
    }
    fit(&source, parameter.shape())
}

impl Fit {
    /// Some source values are excluded: at best uncertain.
    fn min_maybe(self) -> Self {
        match self {
            Self::Fits => Self::Maybe,
            other => other,
        }
    }
}

fn subtype_of_parameter(arm: &PropertyAtom, declared: &PropertyDef, definitions: &DefinitionTable) -> bool {
    match declared {
        PropertyDef::Single(target) => is_subtype_with_definitions(arm, target, definitions),
        PropertyDef::Union(targets) => {
            targets.iter().any(|target| is_subtype_with_definitions(arm, target, definitions))
        }
    }
}

/// The runtime value kinds a source shape can produce. `numberlike` and
/// `boolish` keep their value as sent, so they produce text as well as the
/// native scalar.
fn source_kinds(shape: &Shape) -> Vec<ValueKind> {
    match shape {
        Shape::Any => Vec::new(),
        Shape::Null => vec![ValueKind::Null],
        Shape::Number(number) if number.as_sent => vec![ValueKind::Number, ValueKind::Text],
        Shape::Number(_) => vec![ValueKind::Number],
        Shape::Boolean { as_sent: true } => vec![ValueKind::Boolean, ValueKind::Text],
        Shape::Boolean { .. } => vec![ValueKind::Boolean],
        Shape::Text(_) | Shape::Content(_) => vec![ValueKind::Text],
        Shape::Literal(value) => vec![ValueKind::of(value)],
        Shape::Array(_) | Shape::Tuple(_) => vec![ValueKind::List],
        Shape::Object(_) => vec![ValueKind::Object],
        Shape::Union(options) => {
            let mut kinds = Vec::new();
            for kind in options.iter().flat_map(source_kinds) {
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            kinds
        }
        Shape::Assert(inner, _) | Shape::Deferrable(inner) => source_kinds(inner),
        Shape::Ref(reference) => reference.target().map_or_else(Vec::new, |target| source_kinds(&target)),
    }
}

/// The scalar family of a source or target shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    Number,
    Boolean,
    Text,
    Content(ContentFormat),
    List,
    Object,
    /// Retained `numberlike` text: admitted numeric text, kept as sent.
    /// Only ever a source family.
    NumberText,
    /// Retained `boolish` text: a boolean word, kept as sent. Only ever a
    /// source family.
    BooleanText,
}

fn literal_family(value: &Value) -> Option<Family> {
    match value {
        Value::Number(_) => Some(Family::Number),
        Value::Bool(_) => Some(Family::Boolean),
        Value::String(_) => Some(Family::Text),
        Value::Array(_) => Some(Family::List),
        Value::Object(_) => Some(Family::Object),
        Value::Null => None,
    }
}

/// Whether every value of `source` binds to `target`, some might, or none
/// can. Both are non-null source shapes; a target's constraints and
/// assertions are runtime checks and never decide a type-level verdict.
///
/// A source reference is judged by its target's body. That terminates:
/// translators close a cycle only through a value descent (an item, a
/// property, a tuple slot), and of those only an array item is compared, and
/// only against the target's own item shape, so every re-entry of a
/// reference is one level deeper into the finite `target`. A target-side
/// reference is never unfolded; it is judged by its family.
fn fit(source: &Shape, target: &Shape) -> Fit {
    match (source, target) {
        (Shape::Assert(inner, _) | Shape::Deferrable(inner), _) => fit(inner, target),
        (Shape::Ref(reference), _) => reference.target().map_or(Fit::Unknown, |body| fit(&body, target)),
        (Shape::Union(options), _) => Fit::all(options.iter().map(|option| fit(option, target))),
        // `numberlike` and `boolish` deliver either the native scalar or the
        // text as sent; every value fits only if both representations do.
        (Shape::Number(number), _) if number.as_sent => {
            let native = Shape::Number(NumberShape {
                as_sent: false,
                bounds: number.bounds.clone(),
            });
            Fit::all([fit(&native, target), retained_text_fit(Family::NumberText, target)])
        }
        (Shape::Boolean { as_sent: true }, _) => Fit::all([
            fit(&Shape::Boolean { as_sent: false }, target),
            retained_text_fit(Family::BooleanText, target),
        ]),
        (Shape::Any, _) => Fit::Unknown,
        (_, Shape::Any) => Fit::Fits,
        (_, Shape::Assert(inner, _) | Shape::Deferrable(inner)) => fit(source, inner),
        (_, Shape::Union(options)) => options.iter().map(|option| fit(source, option)).fold(Fit::Wrong, Fit::best),
        (Shape::Null, Shape::Null) => Fit::Fits,
        (Shape::Null, _) | (_, Shape::Null) => Fit::Wrong,
        (Shape::Literal(value), _) => {
            if bind(target, value).is_ok() {
                Fit::Fits
            } else {
                Fit::Wrong
            }
        }
        (_, Shape::Literal(value)) => match (family(source), literal_family(value)) {
            (Some(from), Some(to)) if from == to || family_fit(from, to, true) != Fit::Wrong => Fit::Maybe,
            _ => Fit::Wrong,
        },
        (Shape::Array(items), Shape::Array(target_items)) => match fit(&items.items, &target_items.items) {
            Fit::Fits => Fit::Fits,
            // An empty list binds whatever its element type.
            _ => Fit::Maybe,
        },
        (Shape::Array(_) | Shape::Tuple(_), Shape::Array(_) | Shape::Tuple(_)) => Fit::Maybe,
        (Shape::Object(_), Shape::Object(object)) => {
            if object.properties.is_empty()
                && object.patterns.is_empty()
                && matches!(object.additional, Additional::Any)
                && object.min_properties.is_none()
                && object.max_properties.is_none()
            {
                Fit::Fits
            } else {
                Fit::Maybe
            }
        }
        _ => match (family(source), family(target)) {
            (Some(from), Some(to)) => family_fit(from, to, scalar_text(target)),
            _ => Fit::Unknown,
        },
    }
}

/// Whether retained `numberlike` or `boolish` text (`text` is
/// [`Family::NumberText`] or [`Family::BooleanText`]) binds to `target`.
fn retained_text_fit(text: Family, target: &Shape) -> Fit {
    match target {
        Shape::Any => Fit::Fits,
        Shape::Null => Fit::Wrong,
        Shape::Assert(inner, _) | Shape::Deferrable(inner) => retained_text_fit(text, inner),
        Shape::Union(options) => options.iter().map(|option| retained_text_fit(text, option)).fold(Fit::Wrong, Fit::best),
        Shape::Literal(value) => match literal_family(value) {
            Some(to) if family_fit(text, to, true) != Fit::Wrong => Fit::Maybe,
            _ => Fit::Wrong,
        },
        _ => family(target).map_or(Fit::Unknown, |to| family_fit(text, to, scalar_text(target))),
    }
}

fn family(shape: &Shape) -> Option<Family> {
    match shape {
        Shape::Number(_) => Some(Family::Number),
        Shape::Boolean { .. } => Some(Family::Boolean),
        Shape::Text(_) => Some(Family::Text),
        Shape::Content(format) => Some(Family::Content(*format)),
        Shape::Array(_) | Shape::Tuple(_) => Some(Family::List),
        Shape::Object(_) => Some(Family::Object),
        Shape::Literal(value) => literal_family(value),
        Shape::Assert(inner, _) | Shape::Deferrable(inner) => family(inner),
        Shape::Ref(reference) => reference.target().and_then(|target| family(&target)),
        Shape::Any | Shape::Null | Shape::Union(_) => None,
    }
}

fn scalar_text(target: &Shape) -> bool {
    match target {
        Shape::Text(text) => text.scalar_text,
        Shape::Assert(inner, _) | Shape::Deferrable(inner) => scalar_text(inner),
        _ => true,
    }
}

/// The engine's direct conversions between families: number and boolean →
/// text always succeed (unless the text type refuses scalars); text →
/// number, boolean, or content may; a native value → `json`/`yaml` always
/// does.
///
/// Retained `numberlike`/`boolish` text is text, so it fits any text type,
/// and is narrower than arbitrary text: numeric text always converts to a
/// number and a boolean word to a boolean, while only `1` and `0` are both.
/// It is not always content: `+4` and `yes` are not JSON, and a tab-led
/// `\t4`, which admission trims, is not YAML.
fn family_fit(from: Family, to: Family, scalar_text: bool) -> Fit {
    use Family::{Boolean, BooleanText, Content, List, Number, NumberText, Object, Text};
    match (from, to) {
        (NumberText, Number) | (BooleanText, Boolean) | (NumberText | BooleanText, Text) => Fit::Fits,
        (NumberText, Boolean) | (BooleanText, Number) | (NumberText | BooleanText, Content(_)) => Fit::Maybe,
        (Number, Number) | (Boolean, Boolean) | (Text, Text) | (List, List) | (Object, Object) => Fit::Fits,
        (Content(_), Text) => Fit::Fits,
        (Content(left), Content(right)) if left == right => Fit::Fits,
        (Number | Boolean, Text) => {
            if scalar_text {
                Fit::Fits
            } else {
                Fit::Wrong
            }
        }
        (Number | Boolean | List | Object, Content(_)) => Fit::Fits,
        (Text | Content(_), Number | Boolean | Content(_)) => Fit::Maybe,
        _ => Fit::Wrong,
    }
}

/// The value of a literal argument: a scalar, `null`, a negated number, or
/// a list or object of literals (an object's spreads of literal objects or
/// `null` included).
fn literal_value(arg: &SpannedExpr) -> Option<Value> {
    match &arg.kind {
        SpannedExprKind::Paren(inner) => literal_value(inner),
        SpannedExprKind::StringLiteral(text) => Some(Value::String(text.clone())),
        SpannedExprKind::NumberLiteral(number) => serde_json::Number::from_f64(*number).map(Value::Number),
        SpannedExprKind::BoolLiteral(flag) => Some(Value::Bool(*flag)),
        SpannedExprKind::Variable(name) if name == super::binding::NULL_ROOT => Some(Value::Null),
        SpannedExprKind::UnaryMinus(inner) => match &inner.kind {
            SpannedExprKind::NumberLiteral(number) => serde_json::Number::from_f64(-*number).map(Value::Number),
            _ => None,
        },
        SpannedExprKind::ArrayLiteral(items) => items.iter().map(literal_value).collect::<Option<Vec<_>>>().map(Value::Array),
        // Spreads of literal objects and `null` fold in written order.
        SpannedExprKind::ObjectLiteral(entries) => {
            let mut object = serde_json::Map::new();
            for entry in entries {
                match entry {
                    SpannedObjectEntry::Field { key, value } => {
                        object.insert(key.value.clone(), literal_value(value)?);
                    }
                    SpannedObjectEntry::Spread { operand } => match literal_value(operand)? {
                        Value::Object(fields) => object.extend(fields),
                        Value::Null => {}
                        _ => return None,
                    },
                }
            }
            Some(Value::Object(object))
        }
        _ => None,
    }
}

/// One argument's verdict in a [`CallCheck`].
#[derive(Debug, Clone, PartialEq)]
pub struct ArgumentCheck {
    /// The argument's position.
    pub index: usize,
    /// The parameter it binds to.
    pub parameter: String,
    /// The parameter's declared type as written.
    pub parameter_type: String,
    /// The argument's design-time type.
    pub argument_type: ArgumentType,
    pub category: ArgumentCategory,
    /// Whether a numeric recovery (`number(x, fallback)`) means this
    /// argument's own failure cannot reject the call.
    pub recovered: bool,
}

/// A problem that belongs to the whole call rather than one argument; always
/// category 5.
#[derive(Debug, Clone, PartialEq)]
pub enum CallProblem {
    /// A callback pattern cannot bind its projected input or uses a protected name.
    InvalidCallback { span: SourceSpan, message: String, rule: super::CallbackRule },
    /// No overload takes this many arguments.
    Arity {
        supplied: usize,
        /// Every overload, as `name(a: number, …): number`.
        signatures: Vec<String>,
    },
    /// More than one overload would bind the literal arguments.
    Ambiguous { signatures: Vec<String> },
    /// Several overloads take this many arguments and none can bind them.
    NoOverload { signatures: Vec<String> },
    /// An object spread whose operand's type is neither an object nor
    /// `null`. Its [`CallCheck`] names the function `...` and spans the
    /// operand.
    InvalidSpreadOperand {
        /// The operand's span.
        span: SourceSpan,
        /// The JSON types the operand may have (`number`, `string | number`),
        /// worded as evaluation reports the value it found.
        found: String,
    },
}

/// The design-time verdict on one call.
#[derive(Debug, Clone, PartialEq)]
pub struct CallCheck {
    /// The function name as written.
    pub function: String,
    /// The call's span (name through closing parenthesis).
    pub span: SourceSpan,
    /// One entry per supplied argument, against the overload the verdict is
    /// for; empty when [`Self::problem`] is set.
    pub arguments: Vec<ArgumentCheck>,
    /// The argument spans, in order, for ranging argument diagnostics.
    pub argument_spans: Vec<SourceSpan>,
    pub problem: Option<CallProblem>,
    /// The runtime binder's typed count rejection, or its own error when
    /// literal arguments do not bind. Count bounds remain available without
    /// parsing the signature's display text.
    pub binding_error: Option<CallBindingError>,
    /// The argument whose authored literal text is not a well-formed file
    /// reference, bound to the parameter its function registers as
    /// [`false_for_malformed_reference`](super::call_binding::RegistrationBuilder::false_for_malformed_reference):
    /// the call is always `false`. Never set on a rejected call.
    pub always_false: Option<usize>,
    /// A `load_data` contract the passive check proves wrong; when set, the
    /// call is rejected with this problem's `dm.data.*` code at its argument.
    pub data_problem: Option<DataProblem>,
}

/// A static `load_data` failure ([`CallCheck::data_problem`]), found from
/// the literal `as` argument, literal option values, and the provable
/// effective format (a literal `format`, or a literal file's extension)
/// before anything runs.
///
/// Its message is the one execution reports for the same contract or
/// option, so a literal and a computed value fail alike.
#[derive(Debug, Clone)]
pub struct DataProblem {
    /// The `dm.data.*` code, always an error.
    pub code: &'static str,
    /// The argument the problem is ranged at: `2` (options) for
    /// `dm.data.invalid_options`, `1` (`as`) for every other code.
    pub argument: usize,
    pub message: String,
    /// The typed failure `message` displays, whose operands a user event
    /// reports.
    pub error: std::sync::Arc<super::data::DataError>,
}

impl PartialEq for DataProblem {
    /// `error` is the typed source of `message`, so it adds no distinction.
    fn eq(&self, other: &Self) -> bool {
        (self.code, self.argument, &self.message) == (other.code, other.argument, &other.message)
    }
}

impl Eq for DataProblem {}

/// The diagnostic code of a call that is always `false` because an authored
/// literal argument is not a well-formed file reference
/// (`file_exists("https://")`). Composition reports it as a warning, and the
/// editor shows it under the same code.
pub const ALWAYS_FALSE_CALL_CODE: &str = "dm.expression.always_false_call";

/// The diagnostic code of an object spread whose operand is neither an
/// object nor `null`: proven by the operand's type before anything runs
/// ([`CallProblem::InvalidSpreadOperand`]), or found when it is evaluated
/// ([`ExpressionError::InvalidSpreadOperand`](super::ExpressionError::InvalidSpreadOperand)).
/// Always an error, ranged at the operand.
pub const INVALID_SPREAD_OPERAND_CODE: &str = "dm.expression.invalid_spread_operand";

/// The function name a spread operand's [`CallCheck`] carries.
pub const SPREAD_CHECK_NAME: &str = "...";

impl CallCheck {
    /// The call's category: 5 for a call problem, otherwise the most
    /// concerning argument category, recovered arguments excluded.
    pub fn category(&self) -> ArgumentCategory {
        if self.problem.is_some() || self.data_problem.is_some() {
            return ArgumentCategory::Incompatible;
        }
        self.arguments
            .iter()
            .filter(|argument| !argument.recovered)
            .map(|argument| argument.category)
            .fold(ArgumentCategory::Compatible, ArgumentCategory::worst)
    }

    /// Whether composition rejects the document because of this call.
    pub fn is_rejected(&self) -> bool {
        self.category() == ArgumentCategory::Incompatible
    }

    /// What composition reports when it rejects the document because of
    /// this call: a data problem's message, else the binder's own type error
    /// for a literal call, otherwise the first category 5 finding.
    pub fn rejection_message(&self) -> String {
        if let Some(problem) = self.data_problem.as_ref().filter(|_| self.problem.is_none()) {
            return problem.message.clone();
        }
        if let Some(error) = &self.binding_error
            && !matches!(self.problem, Some(CallProblem::Arity { .. }))
        {
            return error.to_string();
        }
        self.findings()
            .into_iter()
            .find(|finding| finding.category == ArgumentCategory::Incompatible)
            .map_or_else(|| format!("{}: the call cannot bind", self.function), |finding| finding.message)
    }

    /// The always-false advisory ([`Self::always_false`]), ranged at the
    /// malformed argument; `None` for any other call.
    pub fn always_false_finding(&self) -> Option<AlwaysFalseFinding> {
        let index = self.always_false?;
        Some(AlwaysFalseFinding {
            span: self.argument_spans.get(index).cloned().unwrap_or_else(|| self.span.clone()),
            argument: index,
            message: format!(
                "{}: argument {} is not a well-formed file reference, so this call is always false",
                self.function,
                index + 1
            ),
        })
    }

    /// The findings to show: the call problem ranged at the call, else each
    /// argument whose category is not 1 (and not recovered), ranged at the
    /// argument, with a data problem standing for its argument's own verdict.
    /// Severity is the consumer's choice.
    pub fn findings(&self) -> Vec<CallFinding> {
        if let Some(problem) = &self.problem {
            return vec![CallFinding {
                span: match problem {
                    CallProblem::InvalidCallback { span, .. } | CallProblem::InvalidSpreadOperand { span, .. } => span.clone(),
                    _ => self.span.clone(),
                },
                category: ArgumentCategory::Incompatible,
                argument: None,
                message: self.problem_message(problem),
            }];
        }
        let data = self.data_problem.as_ref();
        let mut found: Vec<CallFinding> = self
            .arguments
            .iter()
            .filter(|argument| !argument.recovered && argument.category != ArgumentCategory::Compatible)
            .filter(|argument| data.is_none_or(|problem| problem.argument != argument.index))
            .map(|argument| CallFinding {
                span: self.argument_spans.get(argument.index).cloned().unwrap_or_else(|| self.span.clone()),
                category: argument.category,
                argument: Some(argument.index),
                message: self.argument_message(argument),
            })
            .collect();
        if let Some(problem) = data {
            let at = found.iter().take_while(|finding| finding.argument < Some(problem.argument)).count();
            found.insert(at, CallFinding {
                span: self.argument_spans.get(problem.argument).cloned().unwrap_or_else(|| self.span.clone()),
                category: ArgumentCategory::Incompatible,
                argument: Some(problem.argument),
                message: problem.message.clone(),
            });
        }
        found
    }

    fn problem_message(&self, problem: &CallProblem) -> String {
        let function = &self.function;
        match problem {
            CallProblem::InvalidCallback { message, .. } => message.clone(),
            CallProblem::Arity { supplied, signatures } => format!(
                "{function}: no signature takes {supplied} argument{}; expected {}",
                if *supplied == 1 { "" } else { "s" },
                signatures.join(" or ")
            ),
            CallProblem::Ambiguous { signatures } => {
                format!("{function}: the arguments match more than one signature: {}", signatures.join(", "))
            }
            CallProblem::NoOverload { signatures } => {
                format!("{function}: no signature accepts these arguments; expected {}", signatures.join(" or "))
            }
            CallProblem::InvalidSpreadOperand { found, .. } => {
                format!("object spread requires an object or null, found {found}")
            }
        }
    }

    fn argument_message(&self, argument: &ArgumentCheck) -> String {
        let why = match argument.category {
            ArgumentCategory::Compatible => "it always binds",
            ArgumentCategory::NullableMatch => "it fits when present, but it may be null, which the parameter does not accept",
            ArgumentCategory::Uncertain => "some values of that type convert and others do not",
            ArgumentCategory::Unknown => "its type is not known until the document runs",
            ArgumentCategory::Incompatible => "no value of that type can bind",
        };
        format!(
            "{}: argument {} (`{}`) is {}, expected {} ({}: {why})",
            self.function,
            argument.index + 1,
            argument.parameter,
            argument.argument_type,
            argument.parameter_type,
            argument.category,
        )
    }
}

/// A call that can only return `false` ([`CallCheck::always_false_finding`]);
/// a warning under [`ALWAYS_FALSE_CALL_CODE`].
#[derive(Debug, Clone, PartialEq)]
pub struct AlwaysFalseFinding {
    /// The malformed argument's span.
    pub span: SourceSpan,
    pub argument: usize,
    /// Names the function and the argument.
    pub message: String,
}

/// One finding of a [`CallCheck`], ready to be shown with a severity.
#[derive(Debug, Clone, PartialEq)]
pub struct CallFinding {
    /// The argument's span, or the call's for a call problem.
    pub span: SourceSpan,
    pub category: ArgumentCategory,
    /// The argument's index; `None` when the finding ranges the call.
    pub argument: Option<usize>,
    /// Names the function, the parameter, both types, and why.
    pub message: String,
}

/// Whole-call classification of calling `name` with arguments of the given
/// design-time types: arity, overload selection, source exclusions, and
/// numeric recovery. `None` for a name nothing dispatches.
///
/// `span` and `argument_spans` locate the call's findings. A recursive
/// reference in an argument type resolves in nothing here; use
/// [`check_call_with_definitions`].
pub fn check_call(
    name: &str,
    arguments: &[ArgumentType],
    span: SourceSpan,
    argument_spans: Vec<SourceSpan>,
) -> Option<CallCheck> {
    check_call_with_definitions(name, arguments, span, argument_spans, &DefinitionTable::default())
}

/// [`check_call`] for argument types whose recursive references point into
/// `definitions`.
pub fn check_call_with_definitions(
    name: &str,
    arguments: &[ArgumentType],
    span: SourceSpan,
    argument_spans: Vec<SourceSpan>,
    definitions: &DefinitionTable,
) -> Option<CallCheck> {
    functions::inspect_registration(name, |registration| {
        check_call_with_registration(registration, name, arguments, span, argument_spans, definitions)
    })
}

/// [`check_call_with_definitions`] against `registration` instead of the
/// expression registry's entry for `name`: the same passive binder for a
/// callable the registry does not hold, such as a lifecycle verb's
/// positions. `name` is the function as written, which the findings name.
pub fn check_call_with_registration(
    registration: &FunctionRegistration,
    name: &str,
    arguments: &[ArgumentType],
    span: SourceSpan,
    argument_spans: Vec<SourceSpan>,
    definitions: &DefinitionTable,
) -> CallCheck {
    let mut check = CallCheck {
        function: name.to_string(),
        span,
        arguments: Vec::new(),
        argument_spans,
        problem: None,
        binding_error: None,
        always_false: None,
        data_problem: None,
    };
    classify_call(registration, arguments, definitions, &mut check);
    if check.problem.is_none() && registration.name() == LOAD_DATA {
        let options_bind = !binder_refuses(&check, 2);
        let leading_bind = !binder_refuses(&check, 0) && !binder_refuses(&check, 1);
        check.data_problem = load_data_problem(registration, arguments, options_bind, leading_bind);
    }
    if !check.is_rejected() {
        check.always_false = registration.malformed_reference_parameter().filter(|index| {
            matches!(arguments.get(*index), Some(ArgumentType::Literal(Value::String(text)))
                if !super::resolve_ctx::is_well_formed_reference(text))
        });
    }
    check
}

fn classify_call(
    registration: &FunctionRegistration,
    arguments: &[ArgumentType],
    definitions: &DefinitionTable,
    check: &mut CallCheck,
) {
    let signatures = || registration.overloads().iter().map(ToString::to_string).collect::<Vec<_>>();
    let candidates: Vec<&CompiledSignature> =
        registration.overloads().iter().filter(|signature| signature.accepts_count(arguments.len())).collect();
    if candidates.is_empty() {
        check.problem = Some(CallProblem::Arity {
            supplied: arguments.len(),
            signatures: signatures(),
        });
        check.binding_error = registration.check_arity(arguments.len()).err();
        return;
    }

    let literals: Option<Vec<Value>> = arguments
        .iter()
        .map(|argument| match argument {
            ArgumentType::Literal(value) => Some(value.clone()),
            _ => None,
        })
        .collect();
    if let Some(values) = literals {
        classify_literal_call(registration, arguments, &values, &candidates, check);
        return;
    }

    let verdicts: Vec<Vec<ArgumentCheck>> =
        candidates.iter().map(|signature| classify_against(signature, arguments, definitions)).collect();
    let worst = |checks: &[ArgumentCheck]| {
        checks
            .iter()
            .filter(|argument| !argument.recovered)
            .map(|argument| argument.category)
            .fold(ArgumentCategory::Compatible, ArgumentCategory::worst)
    };
    let possible = verdicts.iter().filter(|checks| worst(checks) != ArgumentCategory::Incompatible).min_by_key(|checks| worst(checks).rank());
    match possible {
        Some(checks) => check.arguments = checks.clone(),
        None if verdicts.len() == 1 => check.arguments = verdicts.into_iter().next().unwrap_or_default(),
        None => match shared_failing_argument(&verdicts) {
            Some(index) => {
                // Every overload fails on this one argument: range it there.
                let mut checks = verdicts.into_iter().next().unwrap_or_default();
                for argument in &mut checks {
                    if argument.index != index {
                        argument.category = ArgumentCategory::Compatible;
                    }
                }
                check.arguments = checks;
            }
            None => {
                check.problem = Some(CallProblem::NoOverload {
                    signatures: candidates.iter().map(ToString::to_string).collect(),
                })
            }
        },
    }
}

/// The one argument index that every overload rejects, when there is one.
fn shared_failing_argument(verdicts: &[Vec<ArgumentCheck>]) -> Option<usize> {
    let failing = |checks: &Vec<ArgumentCheck>| -> Vec<usize> {
        checks
            .iter()
            .filter(|argument| !argument.recovered && argument.category == ArgumentCategory::Incompatible)
            .map(|argument| argument.index)
            .collect()
    };
    let first = failing(verdicts.first()?);
    match first.as_slice() {
        [index] if verdicts.iter().all(|checks| failing(checks) == [*index]) => Some(*index),
        _ => None,
    }
}

/// Whether the binder already refuses argument `index` of a `load_data`
/// call: the binder's error is what execution reports first, so the passive
/// data checks defer to it.
fn binder_refuses(check: &CallCheck, index: usize) -> bool {
    check.arguments.iter().any(|argument| argument.index == index && argument.category == ArgumentCategory::Incompatible)
        || check.binding_error.as_ref().is_some_and(|error| error.argument_errors().any(|failure| failure.index == index))
}

/// The static failure of a `load_data` call (two arguments, or three with
/// options), judged with no I/O in the order execution meets them, so the
/// one problem reported is the one a run reports first:
///
/// 1. A literal `delimiter` value that is not one usable character
///    (`dm.data.invalid_options`, ranged at the options).
/// 2. A literal `as` contract (a string, or a list or mapping literal read as
///    [`super::data::written_contract`] reads it): the text alone decides a
///    document-local reference and a scalar; shipped
///    `Name@darkmatter:<stem>` imports are expanded from the embedded
///    sources, and a contract importing a file is accepted provisionally.
/// 3. When the effective format is provable, literal `delimiter` and `header`
///    options that cannot apply to it (`dm.data.invalid_options`).
/// 4. When the provable format is CSV or TSV, the tabular row rule, and with
///    a literal `header: false` the positional-row rule.
///
/// The effective format is provable from a literal `format`, even beside a
/// computed file; otherwise only when no computed value can set `format`
/// (the options omitted, `null`, fully literal, or an object whose computed
/// members do not include `format`) and the file is a literal whose
/// extension names a data format. A computed options value, or a computed
/// `format`, defers steps 3 and 4 to execution. Step 1 never looks at the
/// file, so a literal mistake is refused even beside a literal `null` file.
/// Options the binder refuses (`options_bind` false) are its error alone.
/// When it refuses the file or the contract (`leading_bind` false), only a
/// step 2 contract problem, which names the refused contract more exactly,
/// is reported; steps 1, 3, and 4 would outrank the binder's error, which
/// execution meets first.
///
/// Every literal option is judged as the binder converts it to its declared
/// field type, the value execution receives: `{header: "false"}` is a
/// headerless read and `{delimiter: 10}` is the delimiter `"10"`. Literal
/// members of a partly computed object are bound on their own; when they do
/// not bind, nothing about the options is judged.
///
/// A computed `as` the checker types as known string literals (a callback
/// item over a literal list) is judged per literal, and is proven wrong only
/// when every literal is; the first literal's problem is reported. Any other
/// computed `as` is unknown: it skips step 2 and the row rules of step 4,
/// while steps 1 and 3, which never depend on the contract, still run.
///
/// Malformed contract syntax is `None`: the binder's own type error already
/// rejects it. So is an unknown shipped type, which execution reports.
fn load_data_problem(
    registration: &FunctionRegistration,
    arguments: &[ArgumentType],
    options_bind: bool,
    leading_bind: bool,
) -> Option<DataProblem> {
    let no_contract = ArgumentType::Literal(Value::Null);
    let (file, contract, options) = match arguments {
        [file] => (file, &no_contract, OptionsView::Closed(None)),
        [file, contract] => (file, contract, OptionsView::Closed(None)),
        [file, contract, options] if options_bind => (file, contract, OptionsView::of(registration, options)),
        [file, contract, _] => (file, contract, OptionsView::Unknown),
        _ => return None,
    };
    // 1. Literal option values.
    let delimiter = match options.literal("delimiter") {
        Some(Value::String(text)) => match super::data::options::delimiter_byte(text) {
            Ok(byte) => Some(byte),
            Err(error) if leading_bind => return Some(data_problem(error)),
            Err(_) => None,
        },
        _ => None,
    };
    let header = match options.literal("header") {
        Some(Value::Bool(true)) => Some(HeaderMode::FirstRecord),
        Some(Value::Bool(false)) => Some(HeaderMode::None),
        Some(Value::Array(names)) => match super::data::options::header_names(names) {
            Ok(names) => Some(HeaderMode::Names(names)),
            Err(error) if leading_bind => return Some(data_problem(error)),
            Err(_) => None,
        },
        _ => None,
    };
    // 2. The contract, per literal carrier; `None` when it is not known.
    let verdicts: Option<Vec<ContractVerdict>> =
        literal_carriers(contract).map(|carriers| carriers.into_iter().map(judge_literal_contract).collect());
    if let Some(verdicts) = &verdicts
        && let Some(ContractVerdict::Problem(problem)) = verdicts.first()
        && verdicts.iter().all(|verdict| matches!(verdict, ContractVerdict::Problem(_)))
    {
        return Some(problem.clone());
    }
    if !leading_bind {
        return None;
    }
    let format = provable_format(file, &options)?;
    // 3. Applicability of literal options to the provable format.
    let chosen = super::data::options::DataOptions { format: Some(format), delimiter, header: header.clone() };
    if let Err(error) = chosen.check_applicability(format) {
        return Some(data_problem(error));
    }
    // 4. The row rules.
    if !matches!(format, biscuit_file::DataFormat::Csv | biscuit_file::DataFormat::Tsv) {
        return None;
    }
    let mut problems = verdicts?.into_iter().map(|verdict| match verdict {
        ContractVerdict::Problem(problem) => Some(problem),
        ContractVerdict::Rows { written, property, definitions } => {
            row_problem(&written, &property, &definitions, header.as_ref())
        }
        ContractVerdict::Open => None,
    });
    let first = problems.next()??;
    problems.all(|problem| problem.is_some()).then_some(first)
}

/// The literal `as` values a `load_data` contract argument can take: the
/// literal itself, or every arm of a non-null union of string literals.
/// `None` when any value is computed, so the contract is unknown.
fn literal_carriers(contract: &ArgumentType) -> Option<Vec<&Value>> {
    let carriers: Vec<&Value> = match contract {
        ArgumentType::Literal(carrier) => vec![carrier],
        ArgumentType::Typed(ScopeShape::Arms { arms, nullable: false }) => arms
            .iter()
            .map(|arm| arm.literal_value().filter(|value| !arm.is_array && value.is_string()))
            .collect::<Option<_>>()?,
        _ => return None,
    };
    (!carriers.is_empty()).then_some(carriers)
}

/// What the passive check can read of a `load_data` options argument: its
/// literal members as the shared binder binds them (so `{header: "false"}`
/// is `false` and `{delimiter: 10}` is `"10"`, exactly as execution receives
/// them), `null` members dropped.
enum OptionsView<'a> {
    /// Nothing computed: omitted or `null` (`None`), or a literal object.
    Closed(Option<serde_json::Map<String, Value>>),
    /// An object literal with some computed members, or keys an opaque
    /// spread may supply (`opaque`).
    Partial { bound: serde_json::Map<String, Value>, computed: &'a [String], opaque: bool },
    /// A computed value, a literal the binder judges, or literal members
    /// that do not bind on their own (execution's binder error comes first).
    Unknown,
}

impl<'a> OptionsView<'a> {
    fn of(registration: &FunctionRegistration, argument: &'a ArgumentType) -> Self {
        let (literals, computed) = match argument {
            ArgumentType::Literal(Value::Null) => return Self::Closed(None),
            ArgumentType::Literal(Value::Object(members)) => (members, None),
            ArgumentType::PartialObject { literals, computed, opaque, .. } => (literals, Some((computed.as_slice(), *opaque))),
            _ => return Self::Unknown,
        };
        // Every option field is optional, so the literal members bind as an
        // object of their own exactly as they do beside the computed ones.
        let present = literals.iter().filter(|(_, value)| !value.is_null()).map(|(key, value)| (key.clone(), value.clone())).collect();
        let Ok(Value::Object(bound)) = registration.bind_callback_value(2, Value::Object(present)) else {
            return Self::Unknown;
        };
        match computed {
            None => Self::Closed(Some(bound)),
            Some((computed, opaque)) => Self::Partial { bound, computed, opaque },
        }
    }

    /// The bound, non-null value of literal option `key`.
    fn literal(&self, key: &str) -> Option<&Value> {
        let members = match self {
            Self::Closed(members) => members.as_ref()?,
            Self::Partial { bound, .. } => bound,
            Self::Unknown => return None,
        };
        members.get(key).filter(|value| !value.is_null())
    }

    /// Whether no computed value can choose the format.
    fn format_is_closed(&self) -> bool {
        match self {
            Self::Closed(_) => true,
            Self::Partial { computed, opaque, .. } => !opaque && !computed.iter().any(|key| key == "format"),
            Self::Unknown => false,
        }
    }
}

/// The effective format a call provably reads; see [`load_data_problem`].
fn provable_format(file: &ArgumentType, options: &OptionsView<'_>) -> Option<biscuit_file::DataFormat> {
    if let Some(Value::String(name)) = options.literal("format") {
        return super::data::options::format_from_name(name);
    }
    if !options.format_is_closed() {
        return None;
    }
    let ArgumentType::Literal(Value::String(path)) = file else {
        return None;
    };
    format_of_path(path)
}

/// What a literal contract alone proves.
enum ContractVerdict {
    /// The contract is wrong whatever the data.
    Problem(DataProblem),
    /// The contract is valid; its rows are judged against a tabular format.
    /// The property is boxed so this verdict stays as small as the others.
    Rows { written: String, property: Box<PropertyDef>, definitions: std::sync::Arc<DefinitionTable> },
    /// Nothing is provable (malformed syntax the binder reports, or an
    /// unknown shipped type execution reports).
    Open,
}

/// Steps 2 of [`load_data_problem`] for one literal `as` value.
fn judge_literal_contract(carrier: &Value) -> ContractVerdict {
    use super::data::DataError;
    let Some(written) = super::data::written_contract(carrier) else {
        return ContractVerdict::Open;
    };
    match super::data::judge_written_contract(&written) {
        Err(DataError::ContractSchema { .. }) => ContractVerdict::Open,
        Err(error) => ContractVerdict::Problem(data_problem(error)),
        Ok(parsed) => match super::data::contract::expand_embedded_contract(&parsed, &written) {
            None => ContractVerdict::Rows {
                written: written.to_string(),
                property: Box::new(parsed),
                definitions: std::sync::Arc::new(DefinitionTable::default()),
            },
            Some(Ok(expanded)) => ContractVerdict::Rows {
                written: written.to_string(),
                property: Box::new(expanded.property),
                definitions: expanded.definitions,
            },
            Some(Err(error)) if matches!(*error, DataError::NotAContainer { .. }) => {
                ContractVerdict::Problem(data_problem(error))
            }
            Some(Err(_)) => ContractVerdict::Open,
        },
    }
}

/// Step 4 of [`load_data_problem`]: the contract's rows against a tabular
/// format, and against the row shape a literal `header` mode reads
/// (`header: false` positional rows, a list of names object rows).
fn row_problem(
    written: &str,
    property: &PropertyDef,
    definitions: &DefinitionTable,
    header: Option<&HeaderMode>,
) -> Option<DataProblem> {
    use super::data::DataError;
    let conflict = match (super::data::classify_rows(property, definitions), header) {
        (Ok(class), Some(header)) => super::data::contract::require_header_rows(header, class).err()?,
        (Ok(_), None) => return None,
        (Err(conflict), _) => conflict,
    };
    Some(data_problem(DataError::RowShapeConflict { written: written.to_string(), conflict }))
}

fn data_problem(error: impl Into<std::sync::Arc<super::data::DataError>>) -> DataProblem {
    let error = error.into();
    let argument = if matches!(*error, super::data::DataError::InvalidOptions { .. }) { 2 } else { 1 };
    DataProblem {
        code: error.code().unwrap_or(super::data::NOT_A_CONTAINER_CODE),
        argument,
        message: error.to_string(),
        error,
    }
}

/// The data format a literal file reference names by its extension: an
/// `http(s)` URL by its path (query and fragment ignored), anything else as
/// a local path. `None` for an extension `load_data` cannot read.
fn format_of_path(reference: &str) -> Option<biscuit_file::DataFormat> {
    let url = url::Url::parse(reference).ok().filter(|url| matches!(url.scheme(), "http" | "https"));
    let path = url.as_ref().map_or(reference, url::Url::path);
    super::data::load::data_format_of(std::path::Path::new(path))
}

/// A call whose every argument is a literal binds exactly as it will at
/// runtime, recovery and ambiguity included, without entering a handler.
fn classify_literal_call(
    registration: &FunctionRegistration,
    arguments: &[ArgumentType],
    values: &[Value],
    candidates: &[&CompiledSignature],
    check: &mut CallCheck,
) {
    let template = candidates[0];
    let base = |category: ArgumentCategory, index: usize, recovered: bool| {
        let parameter = template.parameter_for(index);
        ArgumentCheck {
            index,
            parameter: parameter.map_or_else(String::new, |parameter| parameter.name().to_string()),
            parameter_type: parameter.map_or_else(String::new, |parameter| parameter.type_text().to_string()),
            argument_type: arguments[index].clone(),
            category,
            recovered,
        }
    };
    match registration.bind_call(values) {
        Ok(call) => {
            let recovered = call.args().recovery().map(|recovery| recovery.subject);
            check.arguments = (0..values.len())
                .map(|index| base(ArgumentCategory::Compatible, index, recovered == Some(index)))
                .collect();
        }
        Err(error) => {
            match &error {
                CallBindingError::AmbiguousOverload { signatures, .. } => {
                    check.problem = Some(CallProblem::Ambiguous {
                        signatures: signatures.clone(),
                    });
                }
                CallBindingError::Type { candidates: failures, .. } => {
                    let failing: Vec<Vec<usize>> = failures
                        .iter()
                        .filter_map(|failure| match &failure.problem {
                            SignatureProblem::Arguments(errors) => {
                                Some(errors.iter().map(|error| error.index).collect())
                            }
                            SignatureProblem::Arity { .. } => None,
                        })
                        .collect();
                    match failing.first() {
                        Some(first) if failing.iter().all(|indexes| indexes == first) => {
                            check.arguments = (0..values.len())
                                .map(|index| {
                                    let category = if first.contains(&index) {
                                        ArgumentCategory::Incompatible
                                    } else {
                                        ArgumentCategory::Compatible
                                    };
                                    base(category, index, false)
                                })
                                .collect();
                        }
                        _ => {
                            check.problem = Some(CallProblem::NoOverload {
                                signatures: candidates.iter().map(ToString::to_string).collect(),
                            });
                        }
                    }
                }
                CallBindingError::Arity { supplied, .. } => {
                    check.problem = Some(CallProblem::Arity {
                        supplied: *supplied,
                        signatures: registration.overloads().iter().map(ToString::to_string).collect(),
                    });
                }
                CallBindingError::ImplementationContract(_) => {}
            }
            check.binding_error = Some(error);
        }
    }
}

/// Every argument's category against one overload, with numeric recovery
/// applied: a subject that may fail is recovered as far as its fallback is
/// certain to bind.
fn classify_against(
    signature: &CompiledSignature,
    arguments: &[ArgumentType],
    definitions: &DefinitionTable,
) -> Vec<ArgumentCheck> {
    let mut checks: Vec<ArgumentCheck> = arguments
        .iter()
        .enumerate()
        .map(|(index, argument)| {
            let parameter = signature.parameter_for(index).expect("the overload accepts this many arguments");
            ArgumentCheck {
                index,
                parameter: parameter.name().to_string(),
                parameter_type: parameter.type_text().to_string(),
                argument_type: argument.clone(),
                category: classify_argument_with_definitions(argument, parameter, definitions),
                recovered: false,
            }
        })
        .collect();
    if let Some((subject, fallback)) = signature.recovery()
        && let Some(fallback_category) = checks.get(fallback).map(|check| check.category)
        && fallback_category != ArgumentCategory::Incompatible
        && let Some(subject_check) = checks.get_mut(subject)
        && subject_check.category != ArgumentCategory::Compatible
    {
        if fallback_category == ArgumentCategory::Compatible {
            subject_check.recovered = true;
        } else if fallback_category.rank() < subject_check.category.rank() {
            // Recovered exactly when the fallback binds.
            subject_check.category = fallback_category;
        }
    }
    checks
}

/// Checks every function call in `expr`, in every branch, including the
/// branches a run would never take and the operands a lazy function would
/// skip. Each argument's type is read at its own site: `site` refined by
/// the guards that enclose it ([`branch_scope`]).
///
/// `site` must be built over the declaration-only layer
/// ([`DeclaredTypes::for_schema`](super::DeclaredTypes::for_schema)): static
/// frontmatter values are runtime values, not design-time types. Recursive-typed arguments resolve in the layer's
/// [`DeclaredTypes::definitions`](super::DeclaredTypes::definitions). Unknown functions are skipped
/// ([`validate_expression`](super::validate_expression) reports them).
pub fn check_expression_calls(expr: &SpannedExpr, site: &TypeScope<'_>) -> Vec<CallCheck> {
    let mut checks = Vec::new();
    visit_nodes(expr, &mut |call| {
        if let SpannedExprKind::ObjectLiteral(entries) = &call.kind {
            for entry in entries {
                if let SpannedObjectEntry::Spread { operand } = entry {
                    checks.extend(spread_check(expr, operand, site));
                }
            }
            return;
        }
        if !matches!(call.kind, SpannedExprKind::FunctionCall { .. } | SpannedExprKind::CallbackCall { .. }) {
            return;
        }
        let local_site = branch_scope(expr, &call.span, site.clone());
        let (name, types, spans) = match &call.kind {
            SpannedExprKind::FunctionCall { name, args } => (
                name,
                args.iter().map(|arg| ArgumentType::of(arg, &branch_scope(call, &arg.span, local_site.clone()))).collect::<Vec<_>>(),
                args.iter().map(|arg| arg.span.clone()).collect(),
            ),
            SpannedExprKind::CallbackCall { name, args } => (
                name,
                args.iter().map(|arg| match arg {
                    SpannedCallArgument::Value(value) => ArgumentType::of(value, &local_site),
                    SpannedCallArgument::Callback(_) => ArgumentType::Callback,
                }).collect(),
                args.iter().map(|arg| arg.span().clone()).collect(),
            ),
            _ => return,
        };
        if let Some(mut check) = check_call_with_definitions(name, &types, call.span.clone(), spans, local_site.definitions()) {
            if let SpannedExprKind::CallbackCall { args, .. } = &call.kind {
                for (index, arg) in args.iter().enumerate() {
                    let SpannedCallArgument::Callback(callback) = arg else { continue; };
                    let accepts_callback = functions::inspect_registration(name, |registration| {
                        registration.overloads().iter().filter(|signature| signature.accepts_count(args.len()))
                            .any(|signature| signature.parameter_for(index)
                                .is_some_and(|parameter| parameter.callback().is_some()))
                    }).unwrap_or(false);
                    if check.problem.is_none() && !accepts_callback {
                        check.problem = Some(CallProblem::InvalidCallback {
                            span: callback.span(), message: format!("{name}: this argument position does not accept an inline callback"),
                            rule: super::CallbackRule::PositionNotAccepted,
                        });
                        break;
                    }
                    let error = super::check_local_names(callback.pattern.erase().names(), local_site.declared().binding_view())
                        .err().map(|error| (error.to_string(), super::CallbackRule::ProtectedName(error)))
                        .or_else(|| callback_scope(callback, args, &local_site).err()
                            .map(|error| (error.to_string(), super::CallbackRule::Pattern(error))));
                    if let Some((message, rule)) = error {
                        check.problem = Some(CallProblem::InvalidCallback { span: callback.pattern_span.clone(), message, rule });
                        break;
                    }
                }
            }
            checks.push(check);
        }
    });
    checks
}

/// The check of the spread operand `operand` of `root` when its type, at
/// its own site (every branch, callback bodies included), proves the spread
/// fails: it is neither an object nor `null`.
fn spread_check(root: &SpannedExpr, operand: &SpannedExpr, site: &TypeScope<'_>) -> Option<CallCheck> {
    let scope = branch_scope(root, &operand.span, site.clone());
    let found = super::scope::spread_always_fails(&expression_type(operand, &scope), scope.definitions())?.join(" | ");
    Some(CallCheck {
        function: SPREAD_CHECK_NAME.to_string(),
        span: operand.span.clone(),
        arguments: Vec::new(),
        argument_spans: Vec::new(),
        problem: Some(CallProblem::InvalidSpreadOperand { span: operand.span.clone(), found }),
        binding_error: None,
        always_false: None,
        data_problem: None,
    })
}

/// Whether the passive check proves that calling `name` with `args`, at the
/// site `scope` describes, cannot bind: the call is category 5 (an arity
/// problem, an overload no argument set fits, or an argument no value of its
/// type can bind). An argument whose type is unknown, uncertain, or maybe
/// null does not prove a rejection. `false` for a name nothing dispatches.
///
/// [`TypeScope::assume`] reads this so a rejected call grants no fact: the
/// spec's "facts apply only after a call is accepted by the normal call
/// checker". Each argument is typed in `scope` itself, which already holds
/// the facts of the guards enclosing the call, as
/// [`check_expression_calls`]'s `branch_scope` would give it.
pub(crate) fn call_is_rejected(name: &str, args: &[&Expr], scope: &TypeScope<'_>) -> bool {
    let types: Vec<ArgumentType> = args.iter().map(|arg| ArgumentType::of(&unlocated(arg), scope)).collect();
    check_call_with_definitions(name, &types, 0..0, Vec::new(), scope.declared().definitions())
        .is_some_and(|check| check.is_rejected())
}

/// `expr` as a [`SpannedExpr`] whose spans are all empty: the typing rules
/// read only the node kinds, never a span.
fn unlocated(expr: &Expr) -> SpannedExpr {
    let boxed = |inner: &Expr| Box::new(unlocated(inner));
    let kind = match expr {
        Expr::Variable(name) => SpannedExprKind::Variable(name.clone()),
        Expr::StringLiteral(text) => SpannedExprKind::StringLiteral(text.clone()),
        Expr::NumberLiteral(number) => SpannedExprKind::NumberLiteral(*number),
        Expr::BoolLiteral(flag) => SpannedExprKind::BoolLiteral(*flag),
        Expr::ArrayLiteral(items) => SpannedExprKind::ArrayLiteral(items.iter().map(unlocated).collect()),
        Expr::ObjectLiteral(entries) => SpannedExprKind::ObjectLiteral(
            entries
                .iter()
                .map(|entry| match entry {
                    ObjectEntry::Field { key, value } => SpannedObjectEntry::Field {
                        key: crate::markdown::span::Spanned::new(key.clone(), 0..0),
                        value: unlocated(value),
                    },
                    ObjectEntry::Spread { operand } => SpannedObjectEntry::Spread { operand: unlocated(operand) },
                })
                .collect(),
        ),
        Expr::UnaryNot(inner) => SpannedExprKind::UnaryNot(boxed(inner)),
        Expr::UnaryMinus(inner) => SpannedExprKind::UnaryMinus(boxed(inner)),
        Expr::Paren(inner) => SpannedExprKind::Paren(boxed(inner)),
        Expr::Binary { op, left, right } => SpannedExprKind::Binary {
            op: *op,
            left: boxed(left),
            right: boxed(right),
        },
        Expr::Index { base, index } => SpannedExprKind::Index {
            base: boxed(base),
            index: boxed(index),
        },
        Expr::MemberAccess { base, name } => SpannedExprKind::MemberAccess {
            base: boxed(base),
            name: name.clone(),
        },
        Expr::LogicalOr { left, right } => SpannedExprKind::LogicalOr {
            left: boxed(left),
            right: boxed(right),
        },
        Expr::Ternary {
            condition,
            then_branch,
            else_branch,
        } => SpannedExprKind::Ternary {
            condition: boxed(condition),
            then_branch: boxed(then_branch),
            else_branch: boxed(else_branch),
        },
        Expr::Comparison { left, op, right } => SpannedExprKind::Comparison {
            left: boxed(left),
            op: *op,
            right: boxed(right),
        },
        Expr::FunctionCall { name, args } => SpannedExprKind::FunctionCall {
            name: name.clone(),
            args: args.iter().map(unlocated).collect(),
        },
        Expr::CallbackCall { name, args } => SpannedExprKind::CallbackCall {
            name: name.clone(),
            args: args.iter().map(|argument| match argument {
                simplified_schema::expression::ast::CallArgument::Value(value) => SpannedCallArgument::Value(unlocated(value)),
                simplified_schema::expression::ast::CallArgument::Callback(callback) => {
                    let binding = |name: &String| crate::markdown::span::Spanned::new(name.clone(), 0..0);
                    let pattern = match &callback.pattern {
                        simplified_schema::expression::ast::BindingPattern::Identifier(name) => {
                            simplified_schema::expression::ast::SpannedBindingPattern::Identifier(binding(name))
                        }
                        simplified_schema::expression::ast::BindingPattern::Fields(fields) => {
                            simplified_schema::expression::ast::SpannedBindingPattern::Fields(fields.iter().map(binding).collect())
                        }
                    };
                    SpannedCallArgument::Callback(SpannedCallback {
                        pattern,
                        pattern_span: 0..0,
                        arrow: 0..0,
                        body: unlocated(&callback.body),
                    })
                }
            }).collect(),
        },
    };
    SpannedExpr::new(kind, 0..0)
}

/// A [`CallCheck`] in a prepared value, located in its string leaf.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedCallCheck {
    /// JSON pointer of the string leaf holding the expression.
    pub pointer: String,
    /// The expression text.
    pub expression: String,
    /// The check, with spans relative to the string leaf.
    pub check: CallCheck,
}

/// [`check_expression_calls`] for every expression of `prepared`, with spans
/// mapped onto their string leaves. Only checks whose category is not 1, or
/// that are always false, are returned.
pub fn check_prepared_calls(prepared: &PreparedValue, site: &TypeScope<'_>) -> Vec<PreparedCallCheck> {
    let mut found = Vec::new();
    for expression in prepared.expressions() {
        for mut check in check_expression_calls(expression.expr(), site) {
            if check.category() == ArgumentCategory::Compatible && check.always_false.is_none() {
                continue;
            }
            check.span = expression.leaf_span(&check.span);
            check.argument_spans = check.argument_spans.iter().map(|span| expression.leaf_span(span)).collect();
            if let Some(CallProblem::InvalidCallback { span, .. } | CallProblem::InvalidSpreadOperand { span, .. }) =
                &mut check.problem
            {
                *span = expression.leaf_span(span);
            }
            found.push(PreparedCallCheck {
                pointer: expression.pointer().to_string(),
                expression: expression.text().to_string(),
                check,
            });
        }
    }
    found
}

/// Calls `visit` for every function-call node in `expr`, outermost first.
pub(crate) fn visit_call_nodes<'e>(expr: &'e SpannedExpr, visit: &mut impl FnMut(&'e SpannedExpr)) {
    visit_nodes(expr, &mut |node| {
        if matches!(node.kind, SpannedExprKind::FunctionCall { .. } | SpannedExprKind::CallbackCall { .. }) {
            visit(node);
        }
    });
}

/// Calls `visit` for every node of `expr`, outermost first, children in
/// written order (callback bodies and spread operands included).
fn visit_nodes<'e>(expr: &'e SpannedExpr, visit: &mut impl FnMut(&'e SpannedExpr)) {
    visit(expr);
    match &expr.kind {
        SpannedExprKind::Variable(_)
        | SpannedExprKind::StringLiteral(_)
        | SpannedExprKind::NumberLiteral(_)
        | SpannedExprKind::BoolLiteral(_) => {}
        SpannedExprKind::ArrayLiteral(items) => items.iter().for_each(|item| visit_nodes(item, visit)),
        SpannedExprKind::ObjectLiteral(entries) => entries.iter().for_each(|entry| visit_nodes(entry.value(), visit)),
        SpannedExprKind::Paren(inner)
        | SpannedExprKind::UnaryNot(inner)
        | SpannedExprKind::UnaryMinus(inner)
        | SpannedExprKind::MemberAccess { base: inner, .. } => visit_nodes(inner, visit),
        SpannedExprKind::Binary { left, right, .. }
        | SpannedExprKind::Comparison { left, right, .. }
        | SpannedExprKind::LogicalOr { left, right } => {
            visit_nodes(left, visit);
            visit_nodes(right, visit);
        }
        SpannedExprKind::Index { base, index } => {
            visit_nodes(base, visit);
            visit_nodes(index, visit);
        }
        SpannedExprKind::Ternary {
            condition,
            then_branch,
            else_branch,
        } => {
            visit_nodes(condition, visit);
            visit_nodes(then_branch, visit);
            visit_nodes(else_branch, visit);
        }
        SpannedExprKind::CallbackCall { args, .. } => args.iter().for_each(|arg| visit_nodes(arg.expression(), visit)),
        SpannedExprKind::FunctionCall { args, .. } => args.iter().for_each(|arg| visit_nodes(arg, visit)),
    }
}

/// One invocation has one fresh item identity, independent of identically spelled captures.
pub(crate) fn callback_item(args: &[SpannedCallArgument], scope: &TypeScope<'_>) -> super::scope::ItemFrame {
    let shape = args.first().and_then(|arg| match arg {
        SpannedCallArgument::Value(value) => Some(expression_type(value, scope)),
        _ => None,
    }).unwrap_or(ScopeShape::Unknown { non_null: false });
    let entry = match super::scope::project_source(&shape, scope.definitions()) {
        super::scope::SourceProjection::Entries(entry) => entry,
        _ => ScopeShape::Unknown { non_null: false },
    };
    super::scope::ItemFrame::new(entry)
}

pub(crate) fn callback_scope<'d>(callback: &SpannedCallback, args: &[SpannedCallArgument], scope: &TypeScope<'d>) -> Result<TypeScope<'d>, super::scope::PatternMismatch> {
    callback_item(args, scope).enter_spanned(scope, scope.lexical(), &callback.pattern)
}

#[cfg(test)]
mod callback_tests {
    use super::*;
    use crate::markdown::compose::expression::{parse_spanned, static_access_reads, static_variable_reads};
    use simplified_schema::parse_yaml_schema;

    #[test]
    fn narrowing_predicates_accept_callback_results_in_guards() {
        let declared = super::super::DeclaredTypes::new(None);
        let scope = TypeScope::unguarded(&declared);
        for source in [
            "is_array(map([1], x => x)) ? min(1, 2) : 0",
            "is_array(map([{value: 1}], {value} -> value)) ? min(1, 2) : 0",
            "is_array(map([[1]], xs => filter(xs, n -> n > 0))) ? min(1, 2) : 0",
        ] {
            let checks = check_expression_calls(&parse_spanned(source).unwrap(), &scope);
            assert!(checks.iter().all(|check| !check.is_rejected()), "{source}: {checks:?}");
        }
    }

    #[test]
    fn callback_calls_check_dead_bodies_and_shadow_document_types() {
        let schema = parse_yaml_schema(&serde_yaml_ng::from_str("tags: boolean(required)").unwrap()).unwrap();
        let declared = super::super::DeclaredTypes::new(Some(&schema));
        let scope = TypeScope::unguarded(&declared);
        for source in ["map([], x => min(true, 5))", "map(null, x -> min(true, 5))"] {
            let expression = parse_spanned(source).unwrap();
            let checks = check_expression_calls(&expression, &scope);
            assert!(checks.iter().any(|check| check.function == "min" && check.is_rejected()), "{source}: {checks:?}");
        }
        for source in ["map([1, 2], tags => min(tags, 5))", "map([1], tags -> min(local.tags, 5))"] {
            let checks = check_expression_calls(&parse_spanned(source).unwrap(), &scope);
            assert!(checks.iter().all(|check| !check.is_rejected()), "{source}: {checks:?}");
        }
    }

    #[test]
    fn callback_signatures_and_patterns_reject_invalid_calls() {
        let declared = super::super::DeclaredTypes::new(None);
        let scope = TypeScope::unguarded(&declared);
        for source in ["map([1], true)", "map([1])", "map([1], x => x, 3)",
            "map(42, x => x)", "min(1, x => x)", "map([1], {key} => key)", "map(([1]), {key} => key)", "map([null], {key} => key)",
            "map([{a: 1}], {missing} => missing)"] {
            let checks = check_expression_calls(&parse_spanned(source).unwrap(), &scope);
            assert!(checks.iter().any(CallCheck::is_rejected), "{source}: {checks:?}");
        }
        for source in ["map(null, {key} => key)", "map([], {key} => key)",
            "map({a: 1}, {key,value} => min(value, 2))", "map([{key: null}], {key} => key)", "map([1], x => map([2], x -> min(x, 3)))"] {
            let checks = check_expression_calls(&parse_spanned(source).unwrap(), &scope);
            assert!(checks.iter().all(|check| !check.is_rejected()), "{source}: {checks:?}");
        }
    }

    #[test]
    fn callback_read_inventory_keeps_only_free_captures() {
        let expression = parse_spanned("map(missing, x => map(x.children, {value} -> local.value || x.name || fm.x || absent))").unwrap();
        let reads = static_variable_reads(&expression);
        assert_eq!(reads.iter().map(|read| read.path).collect::<Vec<_>>(), ["missing", "fm.x", "absent"]);
        assert!(reads[0].handles_absence);
        assert!(!reads[2].handles_absence);
        let erased = expression.erase();
        let access = static_access_reads(&erased);
        assert_eq!(access.iter().map(|read| read.static_path()).collect::<Vec<_>>(), ["missing", "fm.x", "absent"]);
        let guarded = parse_spanned("present ? map([], p => present.name) : []").unwrap();
        let guarded_reads = static_variable_reads(&guarded);
        assert_eq!(guarded_reads[1].path, "present.name");
        assert!(guarded_reads[1].handles_absence, "the callback keeps its enclosing capture's guard");
        for source in ["map([null], p => p ? fm.p : null)", "map([null], p => local.p ? fm.p : null)"] {
            let expression = parse_spanned(source).unwrap();
            let reads = static_variable_reads(&expression);
            assert!(!reads.iter().find(|read| read.path == "fm.p").unwrap().handles_absence, "{source}");
        }
    }

    #[test]
    fn callback_result_projection_preserves_members_nulls_and_filter_items() {
        let declared = super::super::DeclaredTypes::new(None);
        let scope = TypeScope::unguarded(&declared);
        for (source, expected) in [
            ("map([{name: 'Ada'}], p => p.name)", "literal(Ada)"),
            ("map({Ada: 90}, {value} => value)", "literal(90"),
            ("map(({Ada: 90}), {value} => value)", "literal(90"),
            ("filter([{name: 'Ada'}], {name} => name)", "name"),
            ("map([null], p => p)", "null"),
            ("filter(map(['./a.md'], x => x), f => is_file_type(f))", "file"),
            ("filter(map(['./a.md'], x => x), f => file_exists(f))", "file"),
        ] {
            let shape = expression_type(&parse_spanned(source).unwrap(), &scope);
            let text = ArgumentType::Typed(shape).to_string();
            assert!(text.contains(expected), "{source}: {text}");
            assert!(text.contains("[]"), "{source}: {text}");
        }
    }

    #[test]
    fn callback_patterns_protect_registered_loop_and_seq_globals() {
        use super::super::{Availability, BindingView, ScopeId, UnavailabilityReason};
        let view = BindingView::builder(ScopeId::new("callback"))
            .declare("seq", "sequence", Availability::Available)
            .declare("loop", "loop", Availability::Unavailable(UnavailabilityReason::new("host.loop")))
            .build().unwrap();
        let declared = super::super::DeclaredTypes::new(None).with_binding_view(&view);
        let scope = TypeScope::unguarded(&declared);
        for name in ["seq", "loop"] {
            let source = format!("map([], {name} => {name})");
            let checks = check_expression_calls(&parse_spanned(&source).unwrap(), &scope);
            assert_eq!(checks[0].rejection_diagnostic().unwrap().code, simplified_schema::expression::parser::INVALID_CALLBACK_CODE);
        }
    }

    #[test]
    fn callback_type_frames_retain_binding_spans_after_the_ast_is_dropped() {
        let declared = super::super::DeclaredTypes::new(None);
        let scope = TypeScope::unguarded(&declared);
        let retained = {
            let expression = parse_spanned("map([], {key,value} => key)").unwrap();
            let SpannedExprKind::CallbackCall { args, .. } = &expression.kind else { panic!("callback call"); };
            let SpannedCallArgument::Callback(callback) = &args[1] else { panic!("callback argument"); };
            callback_scope(callback, args, &scope).unwrap()
        };
        let frame = retained.lexical().unwrap();
        assert_eq!(frame.span_of_name("key"), Some(&(9..12)));
        assert_eq!(frame.span_of_name("value"), Some(&(13..18)));
        let shadow = frame.child(vec![super::super::scope::TypedLocal::new("key", ScopeShape::Unknown { non_null: false })]);
        assert_eq!(shadow.span_of_name("key"), None);
        assert_eq!(shadow.span_of_name("value"), Some(&(13..18)));
    }

    #[test]
    fn callback_declared_arrays_tuples_and_objects_keep_known_types() {
        let schema = parse_yaml_schema(&serde_yaml_ng::from_str(
            "people: '{name: string(required), active: boolean(required)}[](required)'\nt: tuple([string, number])\nscores:\n  Ada: number(required)\n  Grace: number(required)\n"
        ).unwrap()).unwrap();
        let declared = super::super::DeclaredTypes::new(Some(&schema));
        let scope = TypeScope::unguarded(&declared);
        for (source, parts) in [
            ("map(people, p => p.name)", vec!["string"]),
            ("filter(people, p => p.active)", vec!["name", "active"]),
            ("map(t, x => x)", vec!["string", "number"]),
            ("map(scores, {key,value} => value)", vec!["number"]),
        ] {
            let expr = parse_spanned(source).unwrap();
            let text = ArgumentType::Typed(expression_type(&expr, &scope)).to_string();
            for part in parts { assert!(text.contains(part), "{source}: {text}"); }
            assert!(!text.contains("unknown"), "{source}: {text}");
            assert!(check_expression_calls(&expr, &scope).iter().all(|check| !check.is_rejected()));
        }
    }

    #[test]
    fn callback_nested_scope_restores_outer_binding_and_separates_frontmatter_facts() {
        let schema = parse_yaml_schema(&serde_yaml_ng::from_str("x: string(required)").unwrap()).unwrap();
        let declared = super::super::DeclaredTypes::new(Some(&schema));
        let scope = TypeScope::unguarded(&declared);
        let source = "is_string(x) ? map([true], x => map([1], x => min(x, 5)) || min(x, 5)) : []";
        let checks = check_expression_calls(&parse_spanned(source).unwrap(), &scope);
        let min: Vec<_> = checks.iter().filter(|check| check.function == "min").collect();
        assert_eq!(min.len(), 2);
        assert!(!min[0].is_rejected());
        assert!(min[1].is_rejected());
        assert_eq!(scope.type_of_expr(&super::super::parse("x").unwrap()).unwrap().shape(),
            &expression_type(&parse_spanned("x").unwrap(), &scope));
    }
}

#[cfg(test)]
mod load_data_options_tests {
    use super::*;
    use crate::markdown::compose::expression::parse_spanned;

    /// The `load_data` call's data problem as `(code, argument)`, or `None`
    /// when the passive check proves nothing.
    fn problem(source: &str) -> Option<(&'static str, usize)> {
        let declared = super::super::DeclaredTypes::new(None);
        let scope = TypeScope::unguarded(&declared);
        let checks = check_expression_calls(&parse_spanned(source).unwrap(), &scope);
        let check = checks.iter().find(|check| check.function == "load_data").expect("a load_data call");
        check.data_problem.as_ref().map(|problem| (problem.code, problem.argument))
    }

    const INVALID: Option<(&str, usize)> = Some(("dm.data.invalid_options", 2));
    const ROWS: Option<(&str, usize)> = Some(("dm.data.row_shape_conflict", 1));

    #[test]
    fn a_partial_object_keeps_its_literal_members_and_classifies_as_its_shape() {
        let declared = super::super::DeclaredTypes::new(None);
        let scope = TypeScope::unguarded(&declared);
        let partial = ArgumentType::of(&parse_spanned("{delimiter: ';', format: x}").unwrap(), &scope);
        let ArgumentType::PartialObject { shape, literals, computed, opaque } = &partial else {
            panic!("{partial:?}");
        };
        assert_eq!(literals.get("delimiter"), Some(&Value::String(";".to_string())));
        assert_eq!(computed, &["format".to_string()]);
        assert!(!opaque);
        assert_eq!(partial.to_string(), ArgumentType::Typed(shape.clone()).to_string());
        // Every member literal, or every member computed, is not partial.
        assert!(matches!(ArgumentType::of(&parse_spanned("{a: 1}").unwrap(), &scope), ArgumentType::Literal(_)));
        assert!(matches!(ArgumentType::of(&parse_spanned("{a: x}").unwrap(), &scope), ArgumentType::Typed(_)));
    }

    #[test]
    fn literal_option_values_are_judged_in_execution_order() {
        // 1. A bad delimiter, whatever the file or the other members.
        assert_eq!(problem("load_data(f, 'tuple([string])[]', {delimiter: ';;'})"), INVALID);
        assert_eq!(problem("load_data(null, 'tuple([string])[]', {delimiter: ''})"), INVALID);
        assert_eq!(problem("load_data('rows.csv', 'tuple([string])[]', {delimiter: ';;', format: x})"), INVALID);
        // 2. The contract comes before applicability.
        assert_eq!(problem("load_data('rows.json', 'string', {delimiter: ';'})"), Some(("dm.data.not_a_container", 1)));
        // 3. Applicability to the provable format.
        assert_eq!(problem("load_data('rows.json', 'string[]', {delimiter: ';'})"), INVALID);
        assert_eq!(problem("load_data('rows.json', 'string[]', {header: true})"), INVALID);
        assert_eq!(problem("load_data(f, 'string[]', {format: 'yml', header: false})"), INVALID);
        assert_eq!(problem("load_data('rows.tsv', 'tuple([string])[]', {delimiter: ','})"), INVALID);
        assert_eq!(problem("load_data('rows.csv', 'tuple([string])[]', {format: 'tsv', delimiter: ';'})"), INVALID);
        // 4. The row rules on a provably tabular format.
        assert_eq!(problem("load_data('rows.csv', '{a: string}[]', {header: false})"), ROWS);
        assert_eq!(problem("load_data(f, '{a: string}[]', {format: 'csv', header: false})"), ROWS);
        assert_eq!(problem("load_data('rows.txt', 'string', {format: 'csv'})"), Some(("dm.data.not_a_container", 1)));
        assert_eq!(problem("load_data('rows.json', '{a: string}', {format: 'csv'})"), ROWS);
    }

    #[test]
    fn valid_or_unprovable_options_are_not_judged() {
        for source in [
            "load_data('rows.csv', 'tuple([string])[]', {delimiter: ';', header: false})",
            "load_data('rows.csv', 'tuple([string])[]', {format: 'csv', delimiter: '\\t'})",
            "load_data('rows.tsv', 'tuple([string])[]', {delimiter: '\\t'})",
            "load_data('rows.json', 'string[]', {header: null, delimiter: null})",
            "load_data('rows.json', 'string[]', null)",
            "load_data('rows.json', 'string[]', {})",
            // A computed options value or format may override the extension.
            "load_data('rows.json', 'string[]', opts)",
            "load_data('rows.json', 'string[]', {format: x, delimiter: ';'})",
            "load_data('rows.csv', '{a: string}[]', {format: x, header: false})",
            "load_data('rows.json', '{a: string}', {format: x})",
            // A computed header is judged at execution.
            "load_data('rows.csv', '{a: string}[]', {header: h})",
            // A file import decides its row mode only at execution.
            "load_data('rows.csv', 'Row@./row.yaml', {header: false})",
            // Unknown extension, no format: execution reports it.
            "load_data('rows.txt', 'string[]', {header: true})",
        ] {
            assert_eq!(problem(source), None, "{source}");
        }
        // A computed member beside a literal one still lets the literal be judged.
        assert_eq!(problem("load_data('rows.json', 'string[]', {header: h, delimiter: ';'})"), INVALID);
    }

    #[test]
    fn options_the_binder_refuses_are_the_binders_error_alone() {
        let declared = super::super::DeclaredTypes::new(None);
        let scope = TypeScope::unguarded(&declared);
        for source in ["load_data('rows.json', 'string[]', {quote: ',', delimiter: ';'})", "load_data('rows.json', 'string[]', {format: 'CSV', header: true})"] {
            let checks = check_expression_calls(&parse_spanned(source).unwrap(), &scope);
            let check = checks.iter().find(|check| check.function == "load_data").unwrap();
            assert!(check.is_rejected(), "{source}");
            assert_eq!(check.data_problem, None, "{source}");
        }
    }

    #[test]
    fn both_arities_keep_the_contract_type() {
        let declared = super::super::DeclaredTypes::new(None);
        let scope = TypeScope::unguarded(&declared);
        let typed = |source: &str| ArgumentType::Typed(expression_type(&parse_spanned(source).unwrap(), &scope)).to_string();
        let two = typed("load_data('rows.csv', 'tuple([string, number])[]')");
        assert_eq!(typed("load_data('rows.csv', 'tuple([string, number])[]', {header: false})"), two);
        assert_eq!(typed("load_data('rows.csv', 'tuple([string, number])[]', opts)"), two);
        assert_eq!(typed("load_data(null, 'string[]', {format: 'csv'})"), typed("load_data(null, 'string[]')"));
    }

    /// An uncontracted call is provisional: the general container union, or
    /// for a provable CSV/TSV read the header mode's rows; `null` joins as
    /// the file argument requires, and a literal `null` file is `null`.
    #[test]
    fn an_uncontracted_call_has_a_provisional_type() {
        let declared = super::super::DeclaredTypes::new(None);
        let scope = TypeScope::unguarded(&declared);
        let shape = |source: &str| expression_type(&parse_spanned(source).unwrap(), &scope);
        trait Admits {
            fn admits(&self, value: &Value) -> bool;
        }
        impl Admits for ScopeShape {
            fn admits(&self, value: &Value) -> bool {
                match self {
                    ScopeShape::Unknown { non_null } => !(value.is_null() && *non_null),
                    ScopeShape::Arms { arms, nullable } => {
                        (value.is_null() && *nullable)
                            || arms.iter().any(|arm| {
                                simplified_schema::completion::alternative_accepts_in(arm, value, &DefinitionTable::default())
                            })
                    }
                }
            }
        }
        let general = shape("load_data('rows.yaml')");
        assert_eq!(shape("load_data('rows.yaml', null)"), general);
        assert_eq!(shape("load_data('rows.csv', null, {format: 'json'})"), general);
        assert!(general.admits(&serde_json::json!({"key": 1})) && general.admits(&serde_json::json!([1, "x"])));
        assert!(!general.admits(&Value::Null) && !general.admits(&serde_json::json!("text")));

        let objects = shape("load_data('rows.csv')");
        for source in ["load_data('rows.csv', null, {header: true})", "load_data('rows.tsv', null, {header: ['a']})", "load_data('x.txt', null, {format: 'csv'})"] {
            assert_eq!(shape(source), objects, "{source}");
        }
        assert!(objects.admits(&serde_json::json!([{"firstName": "Ada"}])) && !objects.admits(&serde_json::json!([["Ada"]])));

        let cells = shape("load_data('rows.csv', null, {header: false})");
        assert!(cells.admits(&serde_json::json!([["Ada", 1]])) && !cells.admits(&serde_json::json!([{"a": 1}])));
        // A computed header could choose either shape.
        assert_eq!(shape("load_data('rows.csv', null, {header: h})"), general);

        assert!(shape("load_data(f)").admits(&Value::Null), "a computed file may be null");
        assert_eq!(shape("load_data(null)"), ScopeShape::of_literal(&Value::Null));
        assert_eq!(shape("load_data(null, null, {header: false})"), ScopeShape::of_literal(&Value::Null));
    }

    #[test]
    fn the_passive_message_is_the_execution_message() {
        let declared = super::super::DeclaredTypes::new(None);
        let scope = TypeScope::unguarded(&declared);
        let checks = check_expression_calls(&parse_spanned("load_data('rows.json', 'string[]', {delimiter: ';'})").unwrap(), &scope);
        let passive = checks[0].data_problem.as_ref().unwrap().message.clone();
        let options = super::super::data::options::DataOptions::from_bound(Some(&serde_json::json!({"delimiter": ";"}))).unwrap();
        let execution = options.check_applicability(biscuit_file::DataFormat::Json).unwrap_err().to_string();
        assert_eq!(passive, execution);
    }
}

/// A host's extension of `current` types its members for the call check;
/// without that catalog they are `unknown`, and no guard refines them.
#[cfg(test)]
mod current_extension_tests {
    use super::*;
    use crate::markdown::compose::context::current::test_support::pid_catalog;
    use crate::markdown::compose::expression::{parse, parse_spanned};
    use crate::markdown::compose::expression::scope::Polarity;

    fn rejected(source: &str, scope: &TypeScope<'_>) -> bool {
        check_expression_calls(&parse_spanned(source).unwrap(), scope).iter().any(CallCheck::is_rejected)
    }

    #[test]
    fn extension_members_are_typed_by_the_selected_catalog() {
        let catalog = pid_catalog();
        let declared = super::super::DeclaredTypes::new(None).with_global_catalog(&catalog);
        let scope = TypeScope::unguarded(&declared);
        // A `string` parameter converts a number (`upper(2026)` is
        // `"2026"`), so the refused calls pass a number where no conversion
        // applies.
        for accepted in ["min(current.claudine_pid, 5)", "min(current.agent_pid || 1, 5)", "upper(current.claudine_pid)"] {
            assert!(!rejected(accepted, &scope), "{accepted}");
        }
        for refused in ["keys(current.claudine_pid)", "first(current.agent_pid || 1)"] {
            assert!(rejected(refused, &scope), "{refused} passes a number to a collection parameter");
        }

        let pid = scope.type_of_expr(&parse("current.claudine_pid").unwrap()).expect("a typed member");
        assert!(matches!(pid.declared(), super::super::DeclaredType::Namespace));
        assert!(!pid.shape().admits_null(), "a required member is a number");
        let child = scope.type_of_expr(&parse("current.agent_pid").unwrap()).expect("a typed member");
        assert!(child.shape().admits_null(), "{:?}", child.shape());
        for unknown in ["current.nope", "ctx.claudine_pid", "ctx.agent_pid"] {
            let ty = scope.type_of_expr(&parse(unknown).unwrap()).expect("a namespace path");
            assert!(matches!(ty.shape(), ScopeShape::Unknown { .. }), "{unknown}: {:?}", ty.shape());
        }
    }

    /// A test-only host function with a text-only parameter. A function
    /// signature refuses `string(no-coerce)` (a parameter's type is judged
    /// by the binder, not the schema validator), so the strict boundary is
    /// the registration fact `reject_sources`: a number is a type error
    /// before any conversion, where `upper`'s plain `string` converts it.
    /// The handler counts its entries, so a test can prove the check ran
    /// none.
    fn text_only_host(entries: &'static std::sync::atomic::AtomicUsize) -> super::super::HostFunctions {
        const CATALOG: &str = "kind: expression-schema\n\
            categories:\n    - Fixture -> Test-only functions.\n\
            types:\n    text_only: |-\n        function(\n            parameters(value: string);\n            returns(string);\n            category(Fixture);\n        ) -> Returns its text argument unchanged.\n";
        let catalog = super::super::HostFunctionCatalog::load(CATALOG, "text-only.yaml").expect("the fixture catalog loads");
        super::super::HostFunctions::builder(catalog)
            .function(
                "text_only",
                &[],
                |registration| registration.reject_sources("value", &[simplified_schema::coercion::ValueKind::Number]),
                std::sync::Arc::new(move |call| {
                    entries.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                    Ok(serde_json::json!(call.args().text(0).unwrap_or_default()))
                }),
            )
            .build()
            .expect("the fixture host registers")
    }

    /// The same text-only function written with `string(no-coerce)` is not
    /// a valid signature, so the fixture above spells the boundary through
    /// the registration instead.
    #[test]
    fn a_function_signature_refuses_no_coerce() {
        let catalog = "kind: expression-schema\ncategories:\n    - Fixture -> Test-only functions.\n\
            types:\n    text_only: |-\n        function(\n            parameters(value: string(no-coerce));\n            returns(string);\n            category(Fixture);\n        ) -> Text.\n";
        let error = super::super::HostFunctionCatalog::load(catalog, "text-only.yaml").expect_err("no-coerce is refused");
        assert!(error.to_string().contains("constraint `no-coerce` is not valid on `string`"), "{error}");
    }

    /// A text-only parameter takes a text literal and refuses either PID
    /// before evaluation, while the numeric and fallback calls stay valid.
    /// Without the extension the PID is an unknown member, never a type
    /// mismatch.
    #[test]
    fn a_text_only_parameter_refuses_either_pid() {
        static ENTRIES: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let host = text_only_host(&ENTRIES);
        let _scope = host.enter();
        let catalog = pid_catalog();
        let declared = super::super::DeclaredTypes::new(None).with_global_catalog(&catalog);
        let scope = TypeScope::unguarded(&declared);
        for accepted in ["text_only('1234')", "min(current.claudine_pid, 5)", "min(current.agent_pid || 0, 5)", "upper(current.claudine_pid)"] {
            assert!(!rejected(accepted, &scope), "{accepted}");
        }
        for refused in ["text_only(current.claudine_pid)", "text_only(current.agent_pid || 0)", "text_only(1234)"] {
            assert!(rejected(refused, &scope), "{refused} passes a number to a text-only parameter");
        }
        assert_eq!(ENTRIES.load(std::sync::atomic::Ordering::SeqCst), 0, "the check evaluates nothing");
        // The fallback is what makes the agent PID a plain number: bare, it
        // may be `null`, which the number parameter does not take.
        let category = |source: &str| check_expression_calls(&parse_spanned(source).unwrap(), &scope)[0].category();
        assert_eq!(category("min(current.agent_pid, 5)"), ArgumentCategory::NullableMatch);
        assert_eq!(category("min(current.agent_pid || 0, 5)"), ArgumentCategory::Compatible);

        let other = crate::markdown::compose::context::current::test_support::extended_catalog(&[("acme_pid", "number")]);
        let none = super::super::DeclaredTypes::new(None);
        let other = super::super::DeclaredTypes::new(None).with_global_catalog(&other);
        for (label, declared) in [("default", none), ("other host", other)] {
            let scope = TypeScope::unguarded(&declared);
            assert!(!rejected("text_only(current.claudine_pid)", &scope), "{label}: an undeclared member is unknown");
            assert!(rejected("text_only(1234)", &scope), "{label}: the fixture still refuses a literal number");
        }
    }

    #[test]
    fn default_and_other_catalogs_gain_neither_member() {
        let other = crate::markdown::compose::context::current::test_support::extended_catalog(&[("acme_pid", "number")]);
        let none = super::super::DeclaredTypes::new(None);
        let other = super::super::DeclaredTypes::new(None).with_global_catalog(&other);
        for (label, declared) in [("default", none), ("other host", other)] {
            let scope = TypeScope::unguarded(&declared);
            assert!(!rejected("keys(current.claudine_pid)", &scope), "{label}: an undeclared member is unknown");
            let ty = scope.type_of_expr(&parse("current.claudine_pid").unwrap()).unwrap();
            assert!(matches!(ty.shape(), ScopeShape::Unknown { .. }), "{label}");
        }
    }

    /// Only the dotted path reads a live member. A member or bracket step on
    /// bare `current` selects from its key listing, whose every value is a
    /// `null` placeholder, so the checker types it `null` as the evaluator
    /// reads it, for a built-in member as for an extension member.
    #[test]
    fn a_step_on_bare_current_is_typed_as_its_null_placeholder() {
        let catalog = pid_catalog();
        let declared = super::super::DeclaredTypes::new(None).with_global_catalog(&catalog);
        let scope = TypeScope::unguarded(&declared);
        for live in ["current.claudine_pid", "(current.claudine_pid)"] {
            let ty = scope.type_of_expr(&parse(live).unwrap()).unwrap();
            assert!(!ty.shape().admits_null(), "{live}: {:?}", ty.shape());
        }
        for placeholder in [
            "current['claudine_pid']",
            "(current).claudine_pid",
            "(current)['claudine_pid']",
            "current['agent_pid']",
            "current['branch']",
            "(current).branch",
            "current['nope']",
            "(current).claudine_pid.deeper",
        ] {
            let ty = scope.type_of_expr(&parse(placeholder).unwrap()).expect("a placeholder read");
            assert_eq!(ty.shape(), &ScopeShape::of_literal(&serde_json::Value::Null), "{placeholder}");
        }
        for refused in ["min(current['claudine_pid'], 5)", "min((current).claudine_pid, 5)"] {
            assert!(rejected(refused, &scope), "{refused} passes the placeholder null to a number parameter");
        }
        for accepted in ["min(current.claudine_pid, 5)", "min((current.claudine_pid), 5)", "keys(current['claudine_pid'])"] {
            assert!(!rejected(accepted, &scope), "{accepted}");
        }
        assert!(rejected("keys(current.claudine_pid)", &scope), "the live member stays a number");
        let bare = scope.type_of_expr(&parse("current").unwrap()).unwrap();
        assert!(matches!(bare.shape(), ScopeShape::Unknown { non_null: true }), "{:?}", bare.shape());
    }

    #[test]
    fn a_guard_on_a_current_member_refines_nothing() {
        let catalog = pid_catalog();
        let declared = super::super::DeclaredTypes::new(None).with_global_catalog(&catalog);
        let scope = TypeScope::unguarded(&declared);
        let read = parse("current.agent_pid").unwrap();
        for guard in ["current.agent_pid != null", "current.agent_pid", "is_number(current.agent_pid)"] {
            let inside = scope.assume(&parse(guard).unwrap(), Polarity::True);
            let ty = inside.type_of_expr(&read).unwrap();
            assert!(!ty.is_refined() && ty.shape().admits_null(), "{guard}: {:?}", ty.shape());
            assert!(inside.guarded_subjects().is_empty(), "{guard}");
        }
    }
}
