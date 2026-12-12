//! Declaration validity of `narrows(...)` clauses.
//!
//! The one set of rules every consumer applies: the grammar (and so the
//! public type parser, standalone schema documents, the `type-definition`
//! and `schema` meta-types, and DMLS authoring), host catalog loading, and
//! runtime registration, which re-checks a programmatically built
//! [`FunctionType`] that never passed through the grammar. This module has no
//! dependency on the runtime registry; lowering a valid declaration to a
//! runtime fact stays with registration.
//!
//! It also holds the text-only predicates over a parsed definition that these
//! rules and their hosts share: value [`families`] and the container contract
//! ([`container_admission`]).

use super::fault::{GrammarConstruct as C, GrammarFault, GrammarRule as R};
use serde_json::Value;

use super::query::flattened_alternatives;
use super::serialize::serialize_property_def;
use super::types::{
    Constraint, DynamicKind, DynamicList, FunctionType, NarrowsClause, NarrowsKind, PropertyAtom, PropertyDef,
    SimplifiedType, TypeExpr, TemplateConstraintKind,
    narrows_target_problem, returns_exact_boolean,
};
use crate::span::SourceSpan;

/// One runtime value family, as the type predicates test it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    String,
    Number,
    Boolean,
    Array,
    Object,
}

impl Family {
    /// The bare type of the family: `unknown[]` for arrays.
    pub fn bare_atom(self) -> PropertyAtom {
        match self {
            Self::String => PropertyAtom::bare(SimplifiedType::String),
            Self::Number => PropertyAtom::bare(SimplifiedType::Number),
            Self::Boolean => PropertyAtom::bare(SimplifiedType::Boolean),
            Self::Object => PropertyAtom::bare(SimplifiedType::Object),
            Self::Array => {
                let mut atom = PropertyAtom::bare(SimplifiedType::Unknown);
                atom.is_array = true;
                atom
            }
        }
    }
}

pub const ALL_FAMILIES: &[Family] =
    &[Family::String, Family::Number, Family::Boolean, Family::Array, Family::Object];

/// The runtime families an alternative's values may belong to. A type whose
/// accepted values are not pinned to one family here keeps every family.
pub fn families(atom: &PropertyAtom) -> &'static [Family] {
    if atom.is_array {
        return &[Family::Array];
    }
    match &atom.ty {
        TypeExpr::InlineObject(_) => &[Family::Object],
        TypeExpr::Primitive(ty) => match ty {
            SimplifiedType::Literal => match atom.literal_value() {
                Some(Value::String(_)) => &[Family::String],
                Some(Value::Number(_)) => &[Family::Number],
                Some(Value::Bool(_)) => &[Family::Boolean],
                _ => ALL_FAMILIES,
            },
            SimplifiedType::Number => &[Family::Number],
            SimplifiedType::Boolean => &[Family::Boolean],
            SimplifiedType::Object => &[Family::Object],
            _ if crate::is_string_like(atom) => &[Family::String],
            _ => ALL_FAMILIES,
        },
        TypeExpr::Tuple(_) => &[Family::Array],
        // A stored reference needs its definition table to be classified;
        // without one a guard keeps it on both sides. A caller holding the
        // table opens it first.
        // A pending template type may be any family: it proves no fact.
        TypeExpr::Imported { .. } | TypeExpr::Union(_) | TypeExpr::Function(_) | TypeExpr::Ref(_) | TypeExpr::Slot(_) => {
            ALL_FAMILIES
        }
    }
}

/// How a definition stands against the container contract
/// (`type-definition(container)`), judged on its text alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerAdmission {
    /// Every non-null alternative is an array, tuple, object, or pattern
    /// dictionary, and at least one exists.
    Container,
    /// Every non-null alternative is a container or an unresolved named-type
    /// reference, and at least one is a reference: what the reference
    /// denotes is known only once its definition is resolved.
    Provisional,
    /// Some non-null alternative is not a container (a scalar, `unknown`,
    /// `any`, a function), or the definition has only `null` alternatives.
    NotContainer,
}

/// Whether `def` denotes a container, treating an unresolved named-type
/// reference as provisionally admitted ([`ContainerAdmission`]).
///
/// `null` alternatives are dropped, so `string[] | null` is a container and
/// `null` alone is not. A bracket list such as `[string, number]` is a union
/// of its items, not a tuple, so it is a container only when every item is.
pub fn container_admission(def: &PropertyDef) -> ContainerAdmission {
    let mut provisional = false;
    let mut any_container = false;
    for alternative in flattened_alternatives(def) {
        if alternative.is_array {
            any_container = true;
            continue;
        }
        match &alternative.atom.ty {
            TypeExpr::Primitive(SimplifiedType::Null) => {}
            TypeExpr::InlineObject(_) | TypeExpr::Tuple(_) | TypeExpr::Primitive(SimplifiedType::Object) => {
                any_container = true;
            }
            // A recursive reference's body lives in a definition table this
            // text-only judgment does not consult.
            // A pending template type's shape is not known either.
            TypeExpr::Imported { .. } | TypeExpr::Ref(_) | TypeExpr::Slot(_) => provisional = true,
            _ => return ContainerAdmission::NotContainer,
        }
    }
    match (provisional, any_container) {
        (true, _) => ContainerAdmission::Provisional,
        (false, true) => ContainerAdmission::Container,
        (false, false) => ContainerAdmission::NotContainer,
    }
}

/// Whether the fully known `def` denotes a container: every non-null
/// alternative is an array, tuple, object, or pattern dictionary, and at
/// least one exists. An unresolved named-type reference is not proof; use
/// [`container_admission`] to admit one provisionally.
pub fn denotes_container(def: &PropertyDef) -> bool {
    container_admission(def) == ContainerAdmission::Container
}

pub fn is_null_type(atom: &PropertyAtom) -> bool {
    !atom.is_array && matches!(atom.ty, TypeExpr::Primitive(SimplifiedType::Null))
}

/// The family whose bare type `atom` is (`string`, `number`, `boolean`,
/// `object`, `unknown[]`), with no constraints beyond markers.
pub fn exact_family(atom: &PropertyAtom) -> Option<Family> {
    let [family] = families(atom) else {
        return None;
    };
    (type_identity(atom.clone()) == type_identity(family.bare_atom()) && !has_ordinary_constraints(atom))
        .then_some(*family)
}

/// Whether `atom` can be a true-iff fact's type: `null` or the bare type of
/// one family ([`exact_family`]). Only those have a complement narrowing
/// can represent.
pub(crate) fn is_exact_fact_type(atom: &PropertyAtom) -> bool {
    is_null_type(atom) || exact_family(atom).is_some()
}

/// Constraints that restrict values beyond the type identity. Markers and
/// annotations (`required`, defaults, suggestions, examples, categories) do
/// not.
pub fn has_ordinary_constraints(atom: &PropertyAtom) -> bool {
    atom.constraints.iter().chain(&atom.array_constraints).any(|constraint| {
        !matches!(
            constraint,
            Constraint::Required
                | Constraint::Default(_)
                | Constraint::Generated
                | Constraint::Isolated
                | Constraint::Eager
                | Constraint::Suggest(_)
                | Constraint::Example(_)
                | Constraint::Category(_)
                | Constraint::Members(_)
                | Constraint::LiteralValue(_)
                | Constraint::Dynamic(_)
                | Constraint::TemplateConstraint {
                    kind: TemplateConstraintKind::Default | TemplateConstraintKind::Literal,
                    ..
                }
        )
    })
}

/// `atom` as a member of a value type: its presence markers, timing, and
/// annotations removed, since a shape carries presence in `nullable` and two
/// arms that differ only there are one type. Nested object members keep
/// theirs.
pub fn type_identity(mut atom: PropertyAtom) -> PropertyAtom {
    let marker = |constraint: &Constraint| {
        matches!(
            constraint,
            Constraint::Required
                | Constraint::Default(_)
                | Constraint::Generated
                | Constraint::Isolated
                | Constraint::Eager
                | Constraint::Suggest(_)
                | Constraint::Example(_)
                | Constraint::Category(_)
                | Constraint::Dynamic(DynamicList {
                    kind: DynamicKind::Suggest,
                    ..
                })
                | Constraint::TemplateConstraint {
                    kind: TemplateConstraintKind::Default,
                    ..
                }
        )
    };
    atom.constraints.retain(|constraint| !marker(constraint));
    atom.array_constraints.retain(|constraint| !marker(constraint));
    atom.description = None;
    atom
}

/// A target's spelling independent of its description, constraint order, and
/// source location: what two overloads' facts are compared by.
pub fn canonical_target(atom: &PropertyAtom) -> String {
    let mut atom = atom.clone();
    atom.description = None;
    atom.constraints.sort_by_key(|constraint| format!("{constraint:?}"));
    atom.array_constraints.sort_by_key(|constraint| format!("{constraint:?}"));
    serialize_property_def(&PropertyDef::Single(atom))
}

/// Which declaration a [`NarrowsProblem`] belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProblemScope {
    /// One overload's clause is invalid on its own; the 0-based overload.
    Overload(usize),
    /// Two overloads disagree on the fact; 0-based, `first` before `later`.
    Overloads { first: usize, later: usize },
}

/// Why a `narrows(...)` declaration is invalid.
///
/// `span` is a byte range in the type-expression text overload `located`
/// was parsed from: for [`ProblemScope::Overloads`], the clause of the
/// overload that disagrees with the first declaring one, or the declaring
/// clause when the other declares none. `related` is then the other
/// overload. A programmatically built declaration carries whatever spans it
/// was given, which no consumer maps to a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NarrowsProblem {
    pub scope: ProblemScope,
    /// The verdict as a rule token and operands; `message` words it.
    pub fault: Box<GrammarFault>,
    pub message: String,
    /// The overload (index as in [`ProblemScope`]) whose text `span` is in.
    pub located: usize,
    pub span: SourceSpan,
    /// For [`ProblemScope::Overloads`], the overload `located` conflicts
    /// with.
    pub related: Option<RelatedOverload>,
}

/// The second declaration of a [`ProblemScope::Overloads`] problem.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelatedOverload {
    pub overload: usize,
    /// The overload's `narrows` clause; `None` when it declares none, so
    /// only the consumer that knows where each overload was written can
    /// locate it.
    pub span: Option<SourceSpan>,
    pub message: String,
}

impl NarrowsProblem {
    /// The message with its overload numbering, for a consumer reporting
    /// the whole overload set at once (registration, catalog loading).
    pub fn overload_message(&self) -> String {
        match self.scope {
            ProblemScope::Overload(index) => format!("overload {}: {}", index + 1, self.message),
            ProblemScope::Overloads { .. } => self.message.clone(),
        }
    }
}

/// What is wrong with `function`'s own `narrows` clause, if anything: the
/// return type, the named parameter, and the target. `None` without a
/// clause.
pub(crate) fn clause_problem(function: &FunctionType) -> Option<(Box<GrammarFault>, String, SourceSpan)> {
    let clause = function.narrows.as_ref()?;
    if !returns_exact_boolean(&function.returns) {
        return Some((
            R::NarrowsReturns.at(C::Narrows),
            "`narrows` requires `returns(boolean)`; `boolean | null`, `unknown`, `boolish`, \
             unions, and arrays do not qualify"
                .into(),
            clause.clause_span.clone(),
        ));
    }
    match function.parameters.as_slice().iter().find(|parameter| parameter.name == clause.parameter) {
        None => {
            return Some((
                R::NarrowsUnknownParameter.at(C::Narrows).name(clause.parameter.as_str()),
                format!("`narrows` names parameter `{}`, which this function does not declare", clause.parameter),
                clause.parameter_span.clone(),
            ));
        }
        Some(parameter) if parameter.rest => {
            return Some((
                R::NarrowsRestParameter.at(C::Narrows).name(clause.parameter.as_str()),
                format!("`narrows` names parameter `{}`, which is a rest parameter", clause.parameter),
                clause.parameter_span.clone(),
            ));
        }
        Some(_) => {}
    }
    let target = clause.target.as_ref()?;
    if let Some((fault, problem)) = narrows_target_problem(target) {
        return Some((fault, problem, clause.target_span.clone()));
    }
    // A grouped array such as `(string | number)[]` is one array type, not a
    // union: only a top-level union is rejected.
    if matches!(target.ty, TypeExpr::Union(_)) && !target.is_array {
        return Some((
            R::UnionNotAllowed.at(C::Narrows),
            "a narrowing target must be a single type, not a union".into(),
            clause.target_span.clone(),
        ));
    }
    if clause.kind == NarrowsKind::TrueIff && !is_exact_fact_type(target) {
        return Some((
            R::NarrowsFamily.at(C::Narrows).found(canonical_target(target)),
            format!(
                "a `true-iff` fact needs `null` or the bare type of one value family (`string`, `number`, \
                 `boolean`, `object`, `unknown[]`), not `{}`; use `true-implies` for a refinement",
                canonical_target(target)
            ),
            clause.target_span.clone(),
        ));
    }
    None
}

/// The first problem with the `narrows` declarations of an overload set,
/// checking each overload's clause and then their agreement: when any
/// overload declares a fact, every overload declares the same parameter at
/// the same position, the same implication, and the same canonical target
/// (or none).
pub fn declaration_problem(overloads: &[FunctionType]) -> Option<NarrowsProblem> {
    let indexed: Vec<(usize, &FunctionType)> = overloads.iter().enumerate().collect();
    declaration_problem_indexed(&indexed)
}

/// [`declaration_problem`] over the overloads among a union's options: its
/// non-array `function` arms. Indexes in the problem are into `arms`.
pub(crate) fn overload_arms_problem(arms: &[PropertyAtom]) -> Option<NarrowsProblem> {
    let indexed: Vec<(usize, &FunctionType)> = arms
        .iter()
        .enumerate()
        .filter_map(|(index, arm)| match &arm.ty {
            TypeExpr::Function(function) if !arm.is_array => Some((index, &**function)),
            _ => None,
        })
        .collect();
    declaration_problem_indexed(&indexed)
}

fn declaration_problem_indexed(overloads: &[(usize, &FunctionType)]) -> Option<NarrowsProblem> {
    for &(index, function) in overloads {
        if let Some((fault, message, span)) = clause_problem(function) {
            return Some(NarrowsProblem {
                scope: ProblemScope::Overload(index),
                fault,
                message,
                located: index,
                span,
                related: None,
            });
        }
    }
    let (first, declaring, declared) = overloads
        .iter()
        .find_map(|&(index, function)| function.narrows.as_ref().map(|clause| (index, function, clause)))?;
    let expected = effective_fact(declaring);
    for &(other, function) in overloads {
        if other == first {
            continue;
        }
        // A missing fact is located at the declaring clause, the only clause
        // there is; disagreeing facts at the later overload's clause.
        let (rule, message, located, span, related) = match (&function.narrows, effective_fact(function)) {
            (None, _) => (
                R::NarrowsMissingOverload,
                format!(
                    "overload {} declares `narrows` but overload {} does not; every overload must declare the same fact",
                    first + 1,
                    other + 1
                ),
                first,
                declared.clause_span.clone(),
                RelatedOverload {
                    overload: other,
                    span: None,
                    message: format!("overload {} declares no `narrows` fact", other + 1),
                },
            ),
            (Some(clause), fact) if fact != expected => (
                R::NarrowsDifferingOverloads,
                format!(
                    "overloads {} and {} declare different `narrows` facts; every overload must declare the same one",
                    first + 1,
                    other + 1
                ),
                other,
                clause.clause_span.clone(),
                RelatedOverload {
                    overload: first,
                    span: Some(declared.clause_span.clone()),
                    message: format!("overload {} declares its `narrows` fact here", first + 1),
                },
            ),
            _ => continue,
        };
        let scope = ProblemScope::Overloads { first: first.min(other), later: first.max(other) };
        return Some(NarrowsProblem { scope, fault: rule.at(C::Overload), message, located, span, related: Some(related) });
    }
    None
}

/// What an overload's clause means, for agreement: parameter name and
/// position, implication, and canonical target (`None` for presence).
fn effective_fact(function: &FunctionType) -> Option<(&str, Option<usize>, NarrowsKind, Option<String>)> {
    let NarrowsClause { parameter, target, kind, .. } = function.narrows.as_ref()?;
    let position = function.parameters.as_slice().iter().position(|declared| &declared.name == parameter);
    Some((parameter.as_str(), position, *kind, target.as_ref().map(canonical_target)))
}
