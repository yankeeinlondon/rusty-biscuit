//! Narrowed types and the narrowing operations guards apply to them.

use serde_json::Value;

use super::GuardOrigin;
use super::projection::DeclaredType;
use crate::markdown::compose::expression::equality::values_equal;
use crate::markdown::schemas::completion::alternative_accepts;
use simplified_schema::simplified::narrowing::{
    families, has_ordinary_constraints, is_null_type, type_identity,
};
pub(super) use simplified_schema::simplified::narrowing::{Family, exact_family};
use simplified_schema::simplified::query::{reachable_definitions, resolved_alternatives};
use simplified_schema::{
    Constraint, DefKey, DefinitionTable, PropertyAtom, PropertyDef, SimplifiedType, TypeExpr, flattened_alternatives,
};

/// The values a subject may hold at one site.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// No usable type. `non_null` is the internal fact that the value is not
    /// null: presence evidence only, never compatibility with a concrete type.
    Unknown { non_null: bool },
    /// A finite union of non-null alternatives, plus `null` when `nullable`.
    /// Array alternatives carry `is_array`.
    Arms { arms: Vec<PropertyAtom>, nullable: bool },
}

/// Why a subject is present at a site.
#[derive(Debug, Clone, PartialEq)]
pub enum PresenceEvidence {
    /// The schema declares the property required.
    Declaration,
    /// A `ctx` descriptor is required or has a non-null default.
    Descriptor,
    /// The static frontmatter holds a concrete scalar, and nothing has
    /// written the property since.
    StaticValue,
    /// An enclosing guard proves it on every route to the site.
    Guard(GuardOrigin),
}

/// A subject's type at one site: its declaration, refined by every enclosing
/// guard since the last write.
#[derive(Debug, Clone, PartialEq)]
pub struct ScopedType {
    declared: DeclaredType,
    shape: Shape,
    evidence: Vec<PresenceEvidence>,
    refinements: Vec<GuardOrigin>,
    written: bool,
    /// The string a true `==` guard compared the subject with. A type left
    /// with one value by inequality or an `else` branch records none.
    equal_text: Option<String>,
}

#[allow(missing_docs)]
impl ScopedType {
    pub fn declared(&self) -> &DeclaredType {
        &self.declared
    }

    pub fn shape(&self) -> &Shape {
        &self.shape
    }

    /// The guards that narrowed the declaration at this site.
    pub fn refinements(&self) -> &[GuardOrigin] {
        &self.refinements
    }

    pub fn is_refined(&self) -> bool {
        !self.refinements.is_empty()
    }

    /// Whether a possible write since the declared layer was built means the
    /// static frontmatter no longer describes the subject.
    pub fn was_written(&self) -> bool {
        self.written
    }

    pub fn presence_evidence(&self) -> &[PresenceEvidence] {
        &self.evidence
    }

    pub fn admits_null(&self) -> bool {
        self.shape.admits_null()
    }

    /// Whether the type excludes `null`: statically proven present. This is
    /// conditional evidence at the site; it never replaces checking a value.
    pub fn proves_present(&self) -> bool {
        !self.shape.admits_null()
    }

    /// The first guard that proves presence, when one does. Only this
    /// evidence, never a declaration, permits a discovery-time null to wait
    /// for its guarded site.
    pub fn guard_presence(&self) -> Option<&GuardOrigin> {
        self.evidence.iter().find_map(|evidence| match evidence {
            PresenceEvidence::Guard(origin) => Some(origin),
            _ => None,
        })
    }

    /// Whether `value` is one the type admits. Constraints of the remaining
    /// alternatives are checked; an unknown shape admits every non-null value.
    /// So does an alternative that is or contains a recursive reference: a
    /// shape carries no definition table, and judging one without it would
    /// reject every value of a recursive type.
    pub fn admits(&self, value: &Value) -> bool {
        match (&self.shape, value) {
            (shape, Value::Null) => shape.admits_null(),
            (Shape::Unknown { .. }, _) => true,
            (Shape::Arms { arms, .. }, value) => arms
                .iter()
                .any(|arm| reaches_definition(arm) || alternative_accepts(arm, value)),
        }
    }

    /// The non-null alternatives as a definition, or `None` for an unknown
    /// or null-only shape.
    pub fn narrowed_definition(&self) -> Option<PropertyDef> {
        match &self.shape {
            Shape::Arms { arms, .. } => match arms.as_slice() {
                [] => None,
                [single] => Some(PropertyDef::Single(single.clone())),
                arms => Some(PropertyDef::Union(arms.to_vec())),
            },
            Shape::Unknown { .. } => None,
        }
    }

    /// The type before any guard: the declaration and the `shape` it
    /// projects to, with declaration, descriptor, and static-value presence
    /// unless the subject was written.
    pub(super) fn declared_base(declared: DeclaredType, mut shape: Shape, static_scalar: bool, written: bool) -> Self {
        let mut evidence = Vec::new();
        match &declared {
            DeclaredType::Property(_) if !shape.admits_null() => evidence.push(PresenceEvidence::Declaration),
            DeclaredType::Context { present: true } => evidence.push(PresenceEvidence::Descriptor),
            _ => {}
        }
        if static_scalar && !written {
            evidence.push(PresenceEvidence::StaticValue);
            shape = shape.without_null();
        }
        Self {
            declared,
            shape,
            evidence,
            refinements: Vec::new(),
            written,
            equal_text: None,
        }
    }

    pub(super) fn equal_text(&self) -> Option<&str> {
        self.equal_text.as_deref()
    }

    pub(super) fn equal_to_text(mut self, text: Option<&str>) -> Self {
        if let Some(text) = text {
            self.equal_text = Some(text.to_string());
        }
        self
    }

    /// This type narrowed to `shape` by the guard at `origin`, or `None`
    /// when the guard contradicts it (no value survives): an impossible
    /// branch keeps its incoming type and gains no presence evidence.
    pub(super) fn refined(&self, shape: Shape, origin: &GuardOrigin) -> Option<Self> {
        if shape.is_empty() {
            return None;
        }
        let mut refined = self.clone();
        if shape != self.shape {
            refined.refinements.push(origin.clone());
        }
        if !shape.admits_null() && refined.guard_presence().is_none() {
            refined.evidence.push(PresenceEvidence::Guard(origin.clone()));
        }
        refined.shape = shape;
        Some(refined)
    }

    /// This fact about an unknown type, for a subject since known to hold
    /// `shape`.
    pub(super) fn typed_as(&self, shape: &Shape) -> Self {
        let shape = if self.shape.admits_null() { shape.clone() } else { shape.without_null() };
        if shape.is_empty() { self.clone() } else { Self { shape, ..self.clone() } }
    }

    /// What is known on either of two routes to one site.
    pub(super) fn join(&self, other: &Self) -> Self {
        let shape = self.shape.join(&other.shape);
        let guards_on_both = self.guard_presence().is_some() && other.guard_presence().is_some();
        let mut evidence: Vec<PresenceEvidence> = self
            .evidence
            .iter()
            .filter(|evidence| match evidence {
                PresenceEvidence::Guard(_) => guards_on_both,
                base => other.evidence.contains(base),
            })
            .cloned()
            .collect();
        if guards_on_both {
            for guard in &other.evidence {
                if matches!(guard, PresenceEvidence::Guard(_)) && !evidence.contains(guard) {
                    evidence.push(guard.clone());
                }
            }
        }
        if shape.admits_null() {
            evidence.clear();
        }
        let mut refinements = self.refinements.clone();
        for origin in &other.refinements {
            if !refinements.contains(origin) {
                refinements.push(origin.clone());
            }
        }
        Self {
            declared: self.declared.clone(),
            shape,
            evidence,
            refinements,
            written: self.written || other.written,
            equal_text: if self.equal_text == other.equal_text { self.equal_text.clone() } else { None },
        }
    }
}

/// Whether a type can be a `sort=` key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SortKeySupport {
    /// The type does not decide it: unknown, or at least one alternative can
    /// be a number or a string. The runtime key check applies.
    Undecided,
    /// No alternative can be a number or a string. The text names the type.
    Unsupported(String),
}

impl Shape {
    /// Whether values of this type can be an ordering key. Only a type with
    /// no number or string alternative at all is provably unsupported; a
    /// nullable or mixed union is left to the runtime check, which sees the
    /// actual keys.
    pub fn sort_key_support(&self, definitions: &DefinitionTable) -> SortKeySupport {
        let Shape::Arms { arms, nullable } = self else {
            return SortKeySupport::Undecided;
        };
        if arms.is_empty() {
            return if *nullable {
                SortKeySupport::Unsupported("null".to_string())
            } else {
                SortKeySupport::Undecided
            };
        }
        let orderable = arms
            .iter()
            .any(|arm| arm_families(arm, definitions).iter().any(|family| matches!(family, Family::String | Family::Number)));
        if orderable {
            return SortKeySupport::Undecided;
        }
        let mut parts: Vec<String> = arms.iter().map(simplified_schema::simplified::serialize_property_atom).collect();
        if *nullable {
            parts.push("null".to_string());
        }
        SortKeySupport::Unsupported(parts.join(" | "))
    }
}

impl Shape {
    /// The shape of a property declaration: [`Self::of_type`], plus `null`
    /// unless the property is required or has a non-null literal
    /// `default(...)`. Composition fills a missing or `null` value with its
    /// default, required or not, so such a property never reads as `null`.
    pub(super) fn from_definition(def: &PropertyDef) -> Self {
        let shape = Self::of_type(def);
        if def.is_required() || has_non_null_default(def) { shape } else { shape.with_null() }
    }

    /// The values of the type `def` itself, with no optionality: its leaf
    /// alternatives, normalized ([`Self::union`]). `null` is in the shape
    /// only when an alternative is `null`, as in a function's `returns(...)`.
    /// An `unknown` alternative makes the whole shape unknown.
    pub(crate) fn of_type(def: &PropertyDef) -> Self {
        let mut arms = Vec::new();
        let mut nullable = false;
        for alternative in flattened_alternatives(def) {
            let mut atom = alternative.atom.clone();
            atom.is_array |= alternative.is_array;
            match (&atom.ty, atom.is_array) {
                (TypeExpr::Primitive(SimplifiedType::Null), false) => nullable = true,
                (TypeExpr::Primitive(SimplifiedType::Unknown), false) => return Self::Unknown { non_null: false },
                _ => arms.push(atom),
            }
        }
        Self::normalized(arms, nullable)
    }

    /// The shape holding exactly the non-null `value`: its literal, or for a
    /// container (and a number no literal can pin) its bare family.
    pub(crate) fn of_literal(value: &Value) -> Self {
        match value {
            Value::Null => Self::Arms { arms: Vec::new(), nullable: true },
            value => Self::Arms { arms: vec![pinned_atom(value)], nullable: false },
        }
    }

    /// This shape with every acyclic stored named type opened into its
    /// definition's alternatives, in `definitions`: an alias followed to the
    /// type it names, a union flattened into its arms, `null` in a body made
    /// `nullable`. The result is the shape the same declaration has when
    /// written inline, so a guard can keep or drop each arm.
    ///
    /// A reference stays as written when it is recursive (its definition
    /// reaches itself), missing from `definitions`, carries a use-site
    /// constraint beyond presence markers, is a list of a list body, or opens
    /// to an `unknown` alternative. Only the top level opens; a reference
    /// inside an object member stays for a later member step. `self` when no
    /// alternative opens.
    pub fn with_references_opened(&self, definitions: &DefinitionTable) -> Self {
        self.opened(definitions, UseSite::KeepsConstrained)
    }

    /// [`Self::with_references_opened`] for enumerating the members a value
    /// of this shape declares: a reference constrained at its use site
    /// (`Contact(min-keys(1))`) opens too, since a constraint on the whole
    /// value cannot remove a field its definition declares. The other
    /// references that stay as written stay here too. Never use the result
    /// to keep or drop arms: the opened arms no longer carry the use-site
    /// constraint.
    pub fn with_member_references_opened(&self, definitions: &DefinitionTable) -> Self {
        self.opened(definitions, UseSite::OpensConstrained)
    }

    fn opened(&self, definitions: &DefinitionTable, use_site: UseSite) -> Self {
        let Self::Arms { arms, nullable } = self else {
            return self.clone();
        };
        if !arms.iter().any(|arm| opened_definition(arm, &[], definitions, use_site).is_some()) {
            return self.clone();
        }
        let mut opened = Vec::new();
        let mut nullable = *nullable;
        for arm in arms {
            let mut alternatives = Vec::new();
            push_opened(arm.clone(), definitions, use_site, &mut Vec::new(), &mut alternatives);
            if alternatives.iter().any(|atom| !atom.is_array && matches!(atom.ty, TypeExpr::Primitive(SimplifiedType::Unknown))) {
                opened.push(arm.clone());
                continue;
            }
            for atom in alternatives {
                if is_null_type(&atom) {
                    nullable = true;
                } else {
                    opened.push(atom);
                }
            }
        }
        Self::normalized(opened, nullable)
    }

    /// The one union normalization every projection, fold, and join uses.
    ///
    /// `unknown` absorbs every type, `null` included. Otherwise the members of
    /// both sides are flattened, a member equal to another as a type (presence
    /// markers and descriptions aside) is kept once, and the members take a
    /// canonical order, so equivalent unions are equal whatever the order of
    /// the arms or keys they came from. Distinct members stay alternatives:
    /// `file | string`, `string | string[]`, and `string[] | number[]` do not
    /// collapse.
    pub fn union(&self, other: &Self) -> Self {
        match (self, other) {
            (Self::Unknown { non_null: left }, Self::Unknown { non_null: right }) => {
                Self::Unknown { non_null: *left && *right }
            }
            (Self::Unknown { non_null }, other) | (other, Self::Unknown { non_null }) => {
                Self::Unknown { non_null: *non_null && !other.admits_null() }
            }
            (Self::Arms { arms: left, nullable: left_null }, Self::Arms { arms: right, nullable: right_null }) => {
                Self::normalized(left.iter().chain(right).cloned().collect(), *left_null || *right_null)
            }
        }
    }

    /// The shape as a definition: its alternatives, each marked `required`
    /// when `null` is excluded, with a `null` alternative when it is not.
    /// `None` for an unknown shape.
    pub(crate) fn to_definition(&self) -> Option<PropertyDef> {
        let Self::Arms { arms, nullable } = self else {
            return None;
        };
        let mut atoms = arms.clone();
        if *nullable {
            atoms.push(PropertyAtom::bare(SimplifiedType::Null));
        } else {
            for atom in &mut atoms {
                atom.constraints.push(Constraint::Required);
            }
        }
        Some(match atoms.len() {
            1 => PropertyDef::Single(atoms.remove(0)),
            _ => PropertyDef::Union(atoms),
        })
    }

    pub(super) fn with_null(self) -> Self {
        match self {
            Self::Unknown { .. } => Self::Unknown { non_null: false },
            Self::Arms { arms, .. } => Self::Arms { arms, nullable: true },
        }
    }

    /// `arms` with duplicates removed and in canonical order.
    fn normalized(arms: Vec<PropertyAtom>, nullable: bool) -> Self {
        let mut keyed: Vec<(String, PropertyAtom)> = arms
            .into_iter()
            .map(|atom| {
                let atom = type_identity(atom);
                (simplified_schema::simplified::serialize_property_atom(&atom), atom)
            })
            .collect();
        keyed.sort_by(|left, right| left.0.cmp(&right.0));
        keyed.dedup_by(|left, right| left.1 == right.1);
        Self::Arms {
            arms: keyed.into_iter().map(|(_, atom)| atom).collect(),
            nullable,
        }
    }

    pub fn admits_null(&self) -> bool {
        match self {
            Self::Unknown { non_null } => !non_null,
            Self::Arms { nullable, .. } => *nullable,
        }
    }

    fn is_empty(&self) -> bool {
        matches!(self, Self::Arms { arms, nullable: false } if arms.is_empty())
    }

    pub(crate) fn without_null(&self) -> Self {
        match self {
            Self::Unknown { .. } => Self::Unknown { non_null: true },
            Self::Arms { arms, .. } => Self::Arms { arms: arms.clone(), nullable: false },
        }
    }

    pub(super) fn join(&self, other: &Self) -> Self {
        self.union(other)
    }

    /// The true side of a truthiness test: `null` and always-falsy literals
    /// removed. The false side learns nothing, since `0`, `''`, `false`, and
    /// empty containers are falsy too.
    pub(super) fn truthy(&self) -> Self {
        match self {
            Self::Unknown { .. } => Self::Unknown { non_null: true },
            Self::Arms { arms, .. } => Self::Arms {
                arms: arms
                    .iter()
                    .filter(|arm| !arm.literal_value().is_some_and(|value| !is_truthy_literal(value)))
                    .cloned()
                    .collect(),
                nullable: false,
            },
        }
    }

    /// Only `null`, when `null` is possible; `None` from unknown would need
    /// no narrowing.
    pub(super) fn only_null(&self) -> Self {
        Self::Arms { arms: Vec::new(), nullable: self.admits_null() }
    }

    /// The true side of a family predicate: the alternatives that may be of
    /// `family`, without `null`. From unknown, the bare family type. A
    /// recursive reference is classified by its definition in `definitions`
    /// ([`arm_families`]) and kept as a reference.
    pub(super) fn of_family(&self, family: Family, definitions: &DefinitionTable) -> Self {
        match self {
            Self::Unknown { .. } => Self::Arms { arms: vec![family.bare_atom()], nullable: false },
            Self::Arms { arms, .. } => Self::Arms {
                arms: arms
                    .iter()
                    .filter(|arm| arm_families(arm, definitions).contains(&family))
                    .cloned()
                    .collect(),
                nullable: false,
            },
        }
    }

    /// The false side of a family predicate: alternatives that must be of
    /// `family` removed. Unknown stays unknown, since "not a string" has no
    /// representation.
    pub(super) fn without_family(&self, family: Family, definitions: &DefinitionTable) -> Self {
        match self {
            Self::Unknown { .. } => self.clone(),
            Self::Arms { arms, nullable } => Self::Arms {
                arms: arms
                    .iter()
                    .filter(|arm| arm_families(arm, definitions) != [family])
                    .cloned()
                    .collect(),
                nullable: *nullable,
            },
        }
    }

    /// The proven side of a true-implies fact: the values suitable for
    /// `target`, without `null`.
    ///
    /// For the bare type of one family this is [`Self::of_family`]. Otherwise
    /// an alternative already within `target` stays, one that shares a family
    /// with it becomes `target` (the guard proves the value suitable; it never
    /// invents members, item types, or existence), and the rest are removed.
    /// From unknown, `target`.
    pub(super) fn suitable_for(&self, target: &PropertyAtom, definitions: &DefinitionTable) -> Self {
        if is_null_type(target) {
            return self.only_null();
        }
        if let Some(family) = exact_family(target) {
            return self.of_family(family, definitions);
        }
        let target = type_identity(target.clone());
        match self {
            Self::Unknown { .. } => Self::Arms { arms: vec![target], nullable: false },
            Self::Arms { arms, .. } => {
                let reach = families(&target);
                let kept = arms.iter().filter_map(|arm| {
                    if simplified_schema::is_subtype_with_definitions(arm, &target, definitions)
                    {
                        Some(arm.clone())
                    } else if arm_families(arm, definitions).iter().any(|family| reach.contains(family)) {
                        Some(target.clone())
                    } else {
                        None
                    }
                });
                Self::normalized(kept.collect(), false)
            }
        }
    }

    /// The true side of `x == value`: the values that may strictly equal
    /// `value` (`values_equal`).
    ///
    /// Against `null`, only `null`. Otherwise `null` is gone, alternatives of
    /// another runtime family are dropped, matching literals stay, and an
    /// unconstrained `string`, `enum`, `boolean`, or `number` narrows to the
    /// literal (a `number` only when that literal admits every storage of the
    /// value). Constrained alternatives and containers keep their arm.
    /// Unknown narrows the way an unconstrained alternative would.
    pub(super) fn equal_to(&self, value: &Value) -> Self {
        if value.is_null() {
            return self.only_null();
        }
        match self {
            Self::Unknown { .. } => Self::Arms { arms: vec![pinned_atom(value)], nullable: false },
            Self::Arms { arms, .. } => Self::Arms {
                arms: arms.iter().filter_map(|arm| arm_equal(arm, value)).collect(),
                nullable: false,
            },
        }
    }

    /// The true side of `x != value`: the values that may differ from it.
    /// Against `null`, every non-null value; otherwise literals (and `enum`
    /// members, and the matching `boolean`) that must equal it are removed,
    /// and `null` stays possible.
    pub(super) fn differs_from(&self, value: &Value) -> Self {
        if value.is_null() {
            return self.without_null();
        }
        match self {
            Self::Unknown { .. } => self.clone(),
            Self::Arms { arms, nullable } => Self::Arms {
                arms: arms.iter().filter_map(|arm| arm_differs(arm, value)).collect(),
                nullable: *nullable,
            },
        }
    }

    /// Every value of this shape, when it is a finite set of scalars: each
    /// alternative a literal, an `enum`, or a `boolean` with no ordinary
    /// constraints. `null` is included when nullable.
    pub(super) fn finite_values(&self) -> Option<Vec<Value>> {
        let Self::Arms { arms, nullable } = self else {
            return None;
        };
        let mut values = Vec::new();
        for arm in arms {
            if arm.is_array || has_ordinary_constraints(arm) {
                return None;
            }
            match arm.ty {
                TypeExpr::Primitive(SimplifiedType::Literal) => values.push(arm.literal_value()?.clone()),
                TypeExpr::Primitive(SimplifiedType::Enum) => {
                    values.extend(enum_members(arm)?.iter().map(|member| Value::String(member.clone())));
                }
                TypeExpr::Primitive(SimplifiedType::Boolean) => values.extend([Value::Bool(true), Value::Bool(false)]),
                _ => return None,
            }
        }
        if *nullable {
            values.push(Value::Null);
        }
        Some(values)
    }
}

/// [`families`], with a reference classified by the alternatives of its
/// definition body in `definitions`, following a body that is itself a
/// reference ([`resolved_alternatives`]: each definition opens once per
/// chain, so a recursive type is never expanded past its own body). A
/// reference that cannot be opened keeps every family, which never proves a
/// call valid or invalid falsely.
fn arm_families(atom: &PropertyAtom, definitions: &DefinitionTable) -> Vec<Family> {
    if !matches!(atom.ty, TypeExpr::Ref(_)) {
        return families(atom).to_vec();
    }
    if atom.is_array {
        return vec![Family::Array];
    }
    let use_site = PropertyDef::Single(atom.clone());
    let mut found: Vec<Family> = Vec::new();
    for alternative in resolved_alternatives(&use_site, definitions) {
        let mut arm = alternative.atom.clone();
        arm.is_array |= alternative.is_array;
        if is_null_type(&arm) {
            continue;
        }
        for family in families(&arm) {
            if !found.contains(family) {
                found.push(*family);
            }
        }
    }
    found
}

/// Whether a reference constrained at its use site opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum UseSite {
    /// It stays as written ([`Shape::with_references_opened`]).
    KeepsConstrained,
    /// It opens ([`Shape::with_member_references_opened`]).
    OpensConstrained,
}

/// The definition the reference `atom` opens to in
/// [`Shape::with_references_opened`], or `None` when it stays as written:
/// not a reference, on the current alias chain `open`, missing, recursive,
/// or (under [`UseSite::KeepsConstrained`]) constrained at the use site.
fn opened_definition<'d>(
    atom: &PropertyAtom,
    open: &[DefKey],
    definitions: &'d DefinitionTable,
    use_site: UseSite,
) -> Option<&'d simplified_schema::Definition> {
    let TypeExpr::Ref(key) = &atom.ty else {
        return None;
    };
    if open.contains(key) || (use_site == UseSite::KeepsConstrained && has_ordinary_constraints(atom)) {
        return None;
    }
    let definition = definitions.get(key)?;
    let body = match &definition.body {
        PropertyDef::Single(atom) => std::slice::from_ref(atom),
        PropertyDef::Union(atoms) => atoms.as_slice(),
    };
    // Recursive when the body reaches the definition itself; a body that
    // reaches a missing definition is not opened either.
    let acyclic = body
        .iter()
        .all(|atom| reachable_definitions(atom, definitions).is_some_and(|reached| reached.get(key).is_none()));
    acyclic.then_some(definition)
}

/// Pushes `atom`'s alternatives onto `out`, opening an acyclic reference
/// through alias and union bodies ([`opened_definition`]). A list of a
/// definition whose body has a list alternative stays a reference, since
/// that alternative has no element type at the list's element site.
fn push_opened(
    atom: PropertyAtom,
    definitions: &DefinitionTable,
    use_site: UseSite,
    open: &mut Vec<DefKey>,
    out: &mut Vec<PropertyAtom>,
) {
    let Some(definition) = opened_definition(&atom, open, definitions, use_site) else {
        out.push(atom);
        return;
    };
    let alternatives: Vec<PropertyAtom> = flattened_alternatives(&definition.body)
        .into_iter()
        .map(|alternative| {
            let mut arm = alternative.atom.clone();
            arm.is_array |= alternative.is_array;
            arm
        })
        .collect();
    if atom.is_array && alternatives.iter().any(|arm| arm.is_array) {
        out.push(atom);
        return;
    }
    let TypeExpr::Ref(key) = &atom.ty else {
        unreachable!("only a reference opens");
    };
    open.push(key.clone());
    for mut arm in alternatives {
        arm.is_array |= atom.is_array;
        push_opened(arm, definitions, use_site, open, out);
    }
    open.pop();
}

/// Whether `atom` is or contains a recursive reference.
fn reaches_definition(atom: &PropertyAtom) -> bool {
    reachable_definitions(atom, &DefinitionTable::default()).is_none()
}

fn is_truthy_literal(value: &Value) -> bool {
    crate::markdown::compose::expression::is_truthy(value)
}

fn enum_members(atom: &PropertyAtom) -> Option<&[String]> {
    atom.constraints.iter().find_map(|constraint| match constraint {
        Constraint::Members(members) => Some(members.as_slice()),
        _ => None,
    })
}

fn literal_atom(value: Value) -> PropertyAtom {
    let mut atom = PropertyAtom::bare(SimplifiedType::Literal);
    atom.constraints.push(Constraint::LiteralValue(value));
    atom
}

fn with_members(atom: &PropertyAtom, members: Vec<String>) -> PropertyAtom {
    let mut atom = atom.clone();
    for constraint in &mut atom.constraints {
        if let Constraint::Members(existing) = constraint {
            *existing = members.clone();
        }
    }
    atom
}

/// The family of a non-null value.
fn family_of(value: &Value) -> Option<Family> {
    match value {
        Value::String(_) => Some(Family::String),
        Value::Number(_) => Some(Family::Number),
        Value::Bool(_) => Some(Family::Boolean),
        Value::Array(_) => Some(Family::Array),
        Value::Object(_) => Some(Family::Object),
        Value::Null => None,
    }
}

/// The narrowest alternative holding every value strictly equal to the
/// non-null `value`: its literal, or for a container (and a number no
/// literal can pin) the bare family.
fn pinned_atom(value: &Value) -> PropertyAtom {
    match value {
        Value::String(_) | Value::Bool(_) => literal_atom(value.clone()),
        Value::Number(_) => pinned_number(value).unwrap_or_else(|| PropertyAtom::bare(SimplifiedType::Number)),
        _ => family_of(value).unwrap_or(Family::Object).bare_atom(),
    }
}

/// `literal(value)`, when schema validation of that literal admits every
/// storage of the number that is strictly equal to it (`4` and `4.0`), so
/// the narrowed type never rejects a live value the evaluator sends there.
fn pinned_number(value: &Value) -> Option<PropertyAtom> {
    let atom = literal_atom(value.clone());
    // A literal never holds a reference, so the table-less check is exact.
    equal_storages(value).iter().all(|storage| alternative_accepts(&atom, storage)).then_some(atom)
}

/// `value` together with its other `i64`/`u64`/`f64` storages that are
/// strictly equal to it.
fn equal_storages(value: &Value) -> Vec<Value> {
    let Value::Number(number) = value else {
        return vec![value.clone()];
    };
    let mut storages = vec![value.clone()];
    let float = number.as_f64().filter(|float| float.fract() == 0.0);
    let candidates = [
        float.and_then(serde_json::Number::from_f64),
        float.filter(|float| float.abs() < i64::MAX as f64).map(|float| serde_json::Number::from(float as i64)),
        float.filter(|float| *float >= 0.0 && *float < u64::MAX as f64).map(|float| serde_json::Number::from(float as u64)),
    ];
    for candidate in candidates.into_iter().flatten().map(Value::Number) {
        if values_equal(&candidate, value) && !storages.contains(&candidate) {
            storages.push(candidate);
        }
    }
    storages
}

fn arm_equal(arm: &PropertyAtom, value: &Value) -> Option<PropertyAtom> {
    if let Some(literal) = arm.literal_value() {
        return values_equal(literal, value).then(|| arm.clone());
    }
    if !families(arm).contains(&family_of(value)?) {
        return None;
    }
    let plain = !has_ordinary_constraints(arm);
    if let (TypeExpr::Primitive(SimplifiedType::Enum), Value::String(text)) = (&arm.ty, value) {
        let members = enum_members(arm)?;
        return members.iter().any(|member| member == text).then(|| {
            if plain {
                literal_atom(value.clone())
            } else {
                with_members(arm, vec![text.clone()])
            }
        });
    }
    if arm.is_array || !plain {
        return Some(arm.clone());
    }
    match (&arm.ty, value) {
        (TypeExpr::Primitive(SimplifiedType::String | SimplifiedType::Boolean), _) => Some(literal_atom(value.clone())),
        (TypeExpr::Primitive(SimplifiedType::Number), _) => Some(pinned_number(value).unwrap_or_else(|| arm.clone())),
        _ => Some(arm.clone()),
    }
}

fn arm_differs(arm: &PropertyAtom, value: &Value) -> Option<PropertyAtom> {
    if let Some(literal) = arm.literal_value() {
        return (!values_equal(literal, value)).then(|| arm.clone());
    }
    if arm.is_array || has_ordinary_constraints(arm) {
        return Some(arm.clone());
    }
    match (&arm.ty, value) {
        (TypeExpr::Primitive(SimplifiedType::Enum), Value::String(text)) => {
            let remaining: Vec<String> = enum_members(arm)?.iter().filter(|member| *member != text).cloned().collect();
            match remaining.as_slice() {
                [] => None,
                [single] => Some(literal_atom(Value::String(single.clone()))),
                _ => Some(with_members(arm, remaining)),
            }
        }
        (TypeExpr::Primitive(SimplifiedType::Boolean), Value::Bool(flag)) => Some(literal_atom(Value::Bool(!flag))),
        _ => Some(arm.clone()),
    }
}

/// Whether one of `def`'s atoms declares a literal default other than `null`.
/// A pending `{{ }}` default is not known yet, so it does not count.
fn has_non_null_default(def: &PropertyDef) -> bool {
    let atoms = match def {
        PropertyDef::Single(atom) => std::slice::from_ref(atom),
        PropertyDef::Union(atoms) => atoms.as_slice(),
    };
    atoms.iter().any(|atom| {
        let constraints = if atom.is_array { &atom.array_constraints } else { &atom.constraints };
        constraints
            .iter()
            .any(|constraint| matches!(constraint, Constraint::Default(value) if !value.is_null()))
    })
}
