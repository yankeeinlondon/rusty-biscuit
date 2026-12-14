//! AST types for the SimplifiedSchema authoring grammar.
//!
//! These types model the result of parsing a `$schema` value from a Markdown
//! document's frontmatter. Two cooperating layers feed them:
//!
//! - The **YAML-shape** layer (in `simplified::mod`) inspects the
//!   `serde_yaml_ng::Value` rooted at `$schema` and decides whether the schema
//!   is a single object shape or a root-level union, and whether each property
//!   is a single atom or a property-level union.
//! - The **string** layer (in `simplified::grammar`) parses each individual
//!   type-and-constraint expression into a [`PropertyAtom`].
//!
//! An object that reuses other objects' members keeps that composition as
//! authored in [`SchemaShape::composition`]: an [`ObjectComposition`] of
//! inline [`InlineSpread`]s or a YAML [`Extends`] directive, each naming a
//! [`CompositionOperand`].
//!
//! See `darkmatter/features/2026-05-11-schemas/spec.md` for the authoring
//! reference.

use super::fault::{GrammarConstruct, GrammarFault, GrammarRule};
use indexmap::IndexMap;

use crate::span::SourceSpan;

use super::alphanumeric::{AlphanumericOption, AlphanumericOptions};

/// A SimplifiedSchema is either a single object shape or a root-level union of
/// object shapes.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SchemaRoot {
    /// A single object schema body.
    Single(SchemaShape),

    /// A root-level union: the document is valid if its frontmatter satisfies
    /// at least one arm.
    Union(Vec<SchemaArm>),
}

/// An object's key declarations ([`SchemaShape::key_declarations`]).
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyDeclarations {
    /// Named properties declared `removed(<replacement>)`: the key is
    /// refused whenever it is present, even with a `null` value, and the
    /// replacement text is the advice the problem carries. Kept apart from
    /// [`SchemaShape::properties`] so a removed key is never a completion,
    /// suggestion, or default candidate. Lowered as a `false` property
    /// schema plus the owning object's `x-darkmatter-removed` annotation
    /// ([`crate::validation::REMOVED_KEYS_ANNOTATION`]).
    #[serde(default, skip_serializing_if = "IndexMap::is_empty")]
    pub removed: IndexMap<String, String>,

    /// The object's `$advise-unknown-keys` opt-in: `Some` asks validation to
    /// advise on an undeclared key that closely resembles a declared one,
    /// with the listed names never advised on. `Some(vec![])` opts in with no
    /// exclusions; `None` (absent) disables the advice. Only meaningful on an
    /// open object, where an undeclared key is otherwise accepted silently.
    /// Read from the object's own declaration only; composition does not
    /// carry it from an operand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advise_unknown_keys: Option<Vec<String>>,
    /// A placement rule shared by open and closed key advice. It follows
    /// the fields through object composition.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub advice_scope: Option<crate::validation::KeyAdviceScope>,
}

impl KeyDeclarations {
    /// `Some` boxed declarations, or `None` when there are none.
    pub fn boxed(removed: IndexMap<String, String>, advise_unknown_keys: Option<Vec<String>>) -> Option<Box<Self>> {
        Self::with_scope(removed, advise_unknown_keys, None)
    }

    pub(crate) fn with_scope(
        removed: IndexMap<String, String>,
        advise_unknown_keys: Option<Vec<String>>,
        advice_scope: Option<crate::validation::KeyAdviceScope>,
    ) -> Option<Box<Self>> {
        (!removed.is_empty() || advise_unknown_keys.is_some() || advice_scope.is_some())
            .then(|| Box::new(Self { removed, advise_unknown_keys, advice_scope }))
    }
}

/// A single object schema body — a map of property names to (possibly union)
/// property definitions.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SchemaShape {
    /// Declaration-order map of literal property name to definition. `IndexMap`
    /// preserves insertion order so generated JSON Schemas are deterministic
    /// and diff-friendly.
    pub properties: IndexMap<String, PropertyDef>,

    /// Pattern / dictionary keys (`<string>`, `<starting::…>`, `<ending::…>`,
    /// `<pattern::…>`) in declaration order (Feature C). Kept separate from the
    /// literal [`SchemaShape::properties`] so literal keys retain precedence
    /// when lowered to JSON Schema `patternProperties` (conversion is Phase 3).
    pub pattern_keys: Vec<PatternKeyDef>,

    /// Object-level constraints authored via the reserved `$constraints`
    /// metadata key on a block-form schema object — currently `min-keys` /
    /// `max-keys` object arity (O-C3). The postfix inline form
    /// (`{ … }(min-keys(1))`) carries the equivalent constraints on the
    /// enclosing [`PropertyAtom`] instead; both surfaces desugar to the same
    /// canonical [`Constraint`] variants.
    pub constraints: Vec<Constraint>,

    /// The authored object composition (`...Name` spreads in an inline body,
    /// or a YAML `$extends` directive), kept as written for export, source
    /// locations, and editor navigation. The literal and pattern members
    /// above are only the members written in this object; resolution expands
    /// the operands into them and clears this field, so a resolved shape
    /// never carries it. `None` for an object without composition, which is
    /// also omitted when serialized so prepared shapes keep their form.
    /// Boxed so an ordinary shape (and every atom holding one) stays small.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composition: Option<Box<ObjectComposition>>,

    /// Removed keys and advisory metadata. Omitted when there are none and
    /// boxed to keep ordinary shapes small.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_declarations: Option<Box<KeyDeclarations>>,

    /// Set only by resolution, on a shape it assembled from a composition:
    /// where each member copied from another object was declared, so a
    /// lowering failure inside one names its declaration. Never serialized,
    /// and ignored by equality, so a composed object equals its handwritten
    /// equivalent.
    #[doc(hidden)]
    #[serde(skip)]
    pub composed_sites: ComposedSites,
}

impl SchemaShape {
    /// The named properties declared `removed(<replacement>)`, in
    /// declaration order.
    pub fn removed(&self) -> &IndexMap<String, String> {
        static EMPTY: std::sync::LazyLock<IndexMap<String, String>> = std::sync::LazyLock::new(IndexMap::new);
        self.key_declarations.as_ref().map_or(&EMPTY, |keys| &keys.removed)
    }

    /// The `$advise-unknown-keys` exclusions, `None` when the object does
    /// not opt in.
    pub fn advise_unknown_keys(&self) -> Option<&[String]> {
        self.key_declarations.as_ref()?.advise_unknown_keys.as_deref()
    }

    /// Where resolution copied the literal member `name` from, when it
    /// assembled this shape from a composition (`$extends`, `...name`) and
    /// another object declares the member: that declaration's source and
    /// path. `None` for a member written in this object, and for every
    /// member of a shape read back from a stored record.
    pub fn composed_member_site(&self, name: &str) -> Option<&super::SchemaReferenceSite> {
        self.composed_sites.literal(name)
    }

    /// The placement of rename candidates on this object.
    pub fn key_advice_scope(&self) -> Option<&crate::validation::KeyAdviceScope> {
        self.key_declarations.as_ref()?.advice_scope.as_ref()
    }
}

/// The declarations of the members a resolved object copied through
/// composition, by literal property name and by pattern-key position. See
/// [`SchemaShape::composed_sites`].
#[doc(hidden)]
#[derive(Clone, Default)]
pub struct ComposedSites(Option<std::sync::Arc<ComposedSiteTable>>);

#[doc(hidden)]
#[derive(Default)]
pub struct ComposedSiteTable {
    pub(crate) literals: IndexMap<String, super::SchemaReferenceSite>,
    pub(crate) patterns: Vec<Option<super::SchemaReferenceSite>>,
}

impl ComposedSites {
    pub(crate) fn new(table: ComposedSiteTable) -> Self {
        Self((!table.literals.is_empty() || table.patterns.iter().any(Option::is_some)).then(|| std::sync::Arc::new(table)))
    }

    /// The declaration of the copied literal member `name`.
    pub(crate) fn literal(&self, name: &str) -> Option<&super::SchemaReferenceSite> {
        self.0.as_ref()?.literals.get(name)
    }

    /// The declaration of the copied pattern member at `index`.
    pub(crate) fn pattern(&self, index: usize) -> Option<&super::SchemaReferenceSite> {
        self.0.as_ref()?.patterns.get(index)?.as_ref()
    }
}

// Transient lowering context, never part of what a shape means.
impl PartialEq for ComposedSites {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl std::fmt::Debug for ComposedSites {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("ComposedSites")
    }
}

impl SchemaShape {
    /// Creates an empty `SchemaShape`.
    pub fn new() -> Self {
        Self::default()
    }
}

/// How an object reuses the members of other named objects, in the syntax the
/// author wrote it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ObjectComposition {
    /// `...Name` spreads inside an inline object body, in source order.
    Inline(Vec<InlineSpread>),
    /// The YAML `$extends` directive of a schema object mapping. Its
    /// operands apply before the mapping's own members, wherever the key
    /// appears among them.
    Extends(Extends),
}

impl ObjectComposition {
    /// The operands in the order they apply.
    pub fn operands(&self) -> Vec<&CompositionOperand> {
        match self {
            Self::Inline(spreads) => spreads.iter().map(|spread| &spread.operand).collect(),
            Self::Extends(Extends::Scalar(operand)) => vec![operand],
            Self::Extends(Extends::Sequence(operands)) => operands.iter().collect(),
        }
    }
}

/// The value of a `$extends` directive, keeping the authored YAML form.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Extends {
    /// `$extends: Name`.
    Scalar(CompositionOperand),
    /// `$extends: [A, B]` or a block sequence; never empty.
    Sequence(Vec<CompositionOperand>),
}

/// One `...Name` spread of an inline object body.
///
/// The position is counted per member kind, because literal and pattern
/// members keep separate order: the spread applies after the first
/// `literals_before` entries of [`SchemaShape::properties`] and the first
/// `patterns_before` entries of [`SchemaShape::pattern_keys`], and before the
/// rest.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InlineSpread {
    /// Literal members written before the spread.
    pub literals_before: usize,
    /// Pattern members written before the spread.
    pub patterns_before: usize,
    /// The composed object.
    pub operand: CompositionOperand,
}

/// A named object whose members are composed into the receiving object.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompositionOperand {
    /// The named type, the text left of `@`.
    pub name: String,
    /// The text right of `@` (`this`, a file path, or an embedded name);
    /// `None` for a bare name, which is the local reference `Name@this`
    /// written without its suffix.
    pub reference: Option<String>,
}

impl CompositionOperand {
    /// The reference the named-type resolver looks up: the written one, or
    /// [`LOCAL_REFERENCE`] for a bare name.
    pub fn resolved_reference(&self) -> &str {
        self.reference.as_deref().unwrap_or(LOCAL_REFERENCE)
    }
}

/// One pattern (dictionary) key of a schema object paired with its value
/// definition (Feature C — `darkmatter/features/2026-07-08-schema-plus`).
///
/// Declaration order is preserved by storing these in a `Vec` on
/// [`SchemaShape::pattern_keys`].
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatternKeyDef {
    /// The parsed pattern-key form.
    pub key: PatternKey,
    /// The value definition applied to matching keys.
    pub def: PropertyDef,
}

/// A pattern / dictionary key form (Feature C). Authored inside a schema
/// object with `<...>` syntax; kept verbatim until conversion (Phase 3) lowers
/// each form to JSON Schema `additionalProperties` / `patternProperties`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum PatternKey {
    /// `<string>` — matches any string key. Lowers to `additionalProperties`.
    CatchAll,
    /// `<starting::PREFIX>` — keys beginning with the literal string `PREFIX`.
    /// Desugars to the anchored regex `^PREFIX`.
    Starting(String),
    /// `<ending::SUFFIX>` — keys ending with the literal string `SUFFIX`.
    /// Desugars to the regex `SUFFIX$`.
    Ending(String),
    /// `<pattern::RE>` — a raw ECMA-262 regex escape hatch.
    Pattern(String),
}

impl PatternKey {
    /// Returns `true` if `key` uses the `<...>` pattern-key syntax.
    pub fn is_pattern_key(key: &str) -> bool {
        key.len() >= 2 && key.starts_with('<') && key.ends_with('>')
    }

    /// Parses a `<...>` pattern-key string. `key` must already satisfy
    /// [`PatternKey::is_pattern_key`].
    ///
    /// ## Errors
    ///
    /// Returns `Err` with a human-readable reason when the inner form is not
    /// one of the four recognized shapes (`<string>`, `<starting::…>`,
    /// `<ending::…>`, `<pattern::…>`).
    pub fn parse(key: &str) -> Result<PatternKey, String> {
        let inner = &key[1..key.len() - 1];
        if inner == "string" {
            Ok(PatternKey::CatchAll)
        } else if let Some(prefix) = inner.strip_prefix("starting::") {
            Ok(PatternKey::Starting(prefix.to_string()))
        } else if let Some(suffix) = inner.strip_prefix("ending::") {
            Ok(PatternKey::Ending(suffix.to_string()))
        } else if let Some(re) = inner.strip_prefix("pattern::") {
            Ok(PatternKey::Pattern(re.to_string()))
        } else {
            Err(format!(
                "unknown pattern key `{key}`; expected `<string>`, \
                 `<starting::…>`, `<ending::…>`, or `<pattern::…>`"
            ))
        }
    }
}

/// One arm of a root-level union. File references are resolved by the
/// resolution layer before validator construction.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SchemaArm {
    /// An inline shape declared directly in the YAML.
    Inline(SchemaShape),

    /// An unresolved file reference (resolved later via `biscuit-file`).
    FileRef(String),
}

/// A property definition is either a single atom or a property-level union of
/// atoms.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum PropertyDef {
    /// A single typed atom, e.g. `string(required)`.
    Single(PropertyAtom),

    /// A property-level union, e.g. `[string, number]`.
    Union(Vec<PropertyAtom>),
}

impl PropertyDef {
    /// Whether this property is required: some atom marks it `required`,
    /// written, inherited from a named type, or hoisted from a union arm.
    ///
    /// `required` is a presence contract only: the key must be written (or
    /// supplied by a default). It is independent of [`Self::admits_null`],
    /// which decides whether a written `null` satisfies the value type, so
    /// `null(required)` and `[number(required), null]` are both required.
    ///
    /// This is the one presence calculation shared by lowering, trigger
    /// matching, completion metadata, and composition. Phase projection keeps
    /// it for value typing and decides only parent `required` membership.
    /// Expects a **resolved** definition, whose inherited markers are already
    /// on its atoms.
    pub fn is_required(&self) -> bool {
        match self {
            Self::Single(atom) => atom.marks_required(),
            Self::Union(atoms) => atoms.iter().any(PropertyAtom::marks_required),
        }
    }

    /// Whether the property is `isolated`: some atom carries the marker,
    /// written, inherited from a named type, or on any union arm, as
    /// lowering hoists it. Expects a **resolved** definition.
    pub fn is_isolated(&self) -> bool {
        match self {
            Self::Single(atom) => atom.is_isolated(),
            Self::Union(atoms) => atoms.iter().any(PropertyAtom::is_isolated),
        }
    }

    /// Whether the property is host-`generated`: some atom carries the
    /// marker, as lowering hoists it from a union's arms. Expects a
    /// **resolved** definition.
    pub(crate) fn is_generated(&self) -> bool {
        match self {
            Self::Single(atom) => atom.is_generated(),
            Self::Union(atoms) => atoms.iter().any(PropertyAtom::is_generated),
        }
    }

    /// Whether the property's whole value admits null: a scalar `null` or
    /// `unknown`, or a property-level union with such an arm.
    ///
    /// Arrays never admit null as a whole (`null[]` is a list of nulls), and a
    /// nullable child of an object leaves the object non-nullable.
    pub fn admits_null(&self) -> bool {
        match self {
            Self::Single(atom) => atom.admits_null(),
            Self::Union(atoms) => atoms.iter().any(PropertyAtom::admits_null),
        }
    }

    /// Whether any atom supplies a property default.
    ///
    /// Valid union defaults are identical and collapse to one value during
    /// lowering; conflicting defaults fail schema preparation before a
    /// consumer can query the effective schema.
    pub fn has_default(&self) -> bool {
        match self {
            Self::Single(atom) => atom.has_default(),
            Self::Union(atoms) => atoms.iter().any(PropertyAtom::has_default),
        }
    }

    /// Checks the invariants of this definition's options that the parser
    /// checks for an authored definition: at most one `suggest`, distinct
    /// `function` overloads, and valid `narrows` clauses. Template-type
    /// resolution repeats them on a definition a returned type was
    /// substituted into.
    ///
    /// ## Errors
    ///
    /// [`SchemaError::Grammar`](crate::SchemaError::Grammar) for `property`,
    /// located where the problem records a span.
    pub fn check_union_invariants(&self, property: &str) -> Result<(), crate::SchemaError> {
        let arms = match self {
            Self::Single(atom) => std::slice::from_ref(atom),
            Self::Union(atoms) => atoms.as_slice(),
        };
        match super::grammar::union_invariant_problem(arms) {
            Some(problem) => Err(problem.into_error(property)),
            None => Ok(()),
        }
    }

    /// Whether a top-level atom of this definition (the single atom or any
    /// property-level union arm) is a template type, so its type is pending.
    pub fn has_pending_type(&self) -> bool {
        match self {
            Self::Single(atom) => atom.is_pending_type(),
            Self::Union(atoms) => atoms.iter().any(PropertyAtom::is_pending_type),
        }
    }

    /// The property's presence for consumers that may receive an
    /// unresolved template: [`Requiredness::Pending`] while an alternative
    /// is a template type, otherwise [`Self::is_required`]'s answer.
    ///
    /// An alternative is looked for through union types, grouped ones
    /// included, as [`flattened_alternatives`](super::query::flattened_alternatives)
    /// lists them. One that is an item of an array (`number | ({{ t }} |
    /// boolean)[]`) cannot make the value admit null, but the type it
    /// returns may carry a `required` marker, which an item alternative
    /// hoists to the property; so it leaves presence pending only while the
    /// rest of the definition does not already require it.
    pub fn requiredness(&self) -> Requiredness {
        let pending: Vec<bool> = super::query::flattened_alternatives(self)
            .iter()
            .filter(|alternative| alternative.atom.is_pending_type())
            .map(|alternative| alternative.is_array)
            .collect();
        if self.has_pending_type() || pending.iter().any(|is_item| !is_item) {
            Requiredness::Pending
        } else if self.is_required() {
            Requiredness::Required
        } else if pending.is_empty() {
            Requiredness::Optional
        } else {
            Requiredness::Pending
        }
    }

    /// The property-level alternatives of this definition, however they were
    /// written.
    ///
    /// Returns the arms of a [`PropertyDef::Union`], and the arms of a single
    /// non-array atom whose type is a [`TypeExpr::Union`] (a postfixed union
    /// reference such as `U(required)`). Returns `None` for any other
    /// definition, including an array of a union, whose alternatives describe
    /// its items (see [`PropertyAtom::union_arms`]).
    pub fn alternatives(&self) -> Option<&[PropertyAtom]> {
        match self {
            Self::Union(arms) => Some(arms),
            Self::Single(atom) if !atom.is_array => atom.union_arms(),
            Self::Single(_) => None,
        }
    }
}

/// A type expression is a primitive type keyword, an inline object literal
/// declared with `{ ... }` syntax, a named-type reference (`Name@fileref`
/// or a bare local `Name`), a union of alternatives (a grouped `(A | B)[]`,
/// or after resolution a postfixed union-typed reference), a `tuple`, or a
/// description-only `function`.
///
/// `TypeExpr` is `Clone` but not `Copy` because every variant but
/// [`TypeExpr::Primitive`] carries owned data.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum TypeExpr {
    /// Built-in primitive type keyword (`string`, `number`, `object`, etc.).
    Primitive(SimplifiedType),
    /// Inline object literal: `{ foo: string, bar: number }`.
    InlineObject(SchemaShape),
    /// Named-type reference: `Name@fileref` (Feature B), or a bare
    /// non-keyword `Name`, which is `Name@this` ([`TypeExpr::local`]). Left
    /// of `@` is the named type to inline; right is the file reference
    /// (`this` = the current file). Postfix `[]` and `(constraints)` ride on the enclosing
    /// [`PropertyAtom`] (`is_array` / `constraints`), so this variant only
    /// carries the two parts that survive until resolution. The resolver
    /// (Phase 4) inline-expands imports before conversion; `to_json_schema`
    /// rejects any unresolved import that reaches it.
    Imported {
        /// The named type to inline (left of `@`).
        name: String,
        /// The raw file reference (right of `@`); `"this"` is the current file.
        reference: String,
    },
    /// The ordered, flattened alternatives of a union-typed named type that a
    /// use site referenced with a postfix (`U[]`, `U[](min(1))`,
    /// `U(required)`, `U -> text`).
    ///
    /// Only the resolver produces this variant; the passive parser keeps the
    /// authored [`TypeExpr::Imported`] reference. On an atom with `is_array`
    /// it is the one representation of an array whose items are a union: the
    /// atom's `array_constraints` and `description` belong to the container
    /// and each arm keeps its own constraints and description. Without
    /// `is_array` the atom carries the property's presence/timing markers and
    /// description over the union. Presence and generation are read through
    /// the arms rather than copied onto the atom, so an arm lowers exactly as
    /// it does in a property-level union. A bare reference `U` is still
    /// inlined as a [`PropertyDef::Union`].
    ///
    /// The parser also produces it for a grouped union followed by `[]`:
    /// `(string | number)[]` is this variant with `is_array` set, the same
    /// value a list of a union-typed named type resolves to.
    Union(Vec<PropertyAtom>),
    /// A positional tuple: `tuple([string, number?, ...number[]])`.
    Tuple(TupleType),
    /// A description-only function signature: `function(parameters(...);
    /// returns(...))`. It never validates data; a document schema that
    /// reaches one fails to convert.
    Function(Box<FunctionType>),
    /// A use of a stored named type, by its identity in the resolution's
    /// [`DefinitionTable`](super::DefinitionTable).
    ///
    /// Only the resolver produces this variant: for every use of a cyclic
    /// definition, and for each use of a shared acyclic definition that a
    /// reference can represent (other named types inline). The atom carrying it
    /// holds the use site's presence markers and annotations, inherited from
    /// the definition and merged with the use site's postfix; the shared body
    /// in the table carries none. With `is_array` the atom is a list whose
    /// items are the definition.
    Ref(super::DefKey),
    /// A template type: a `{{ … }}` slot whose result supplies the whole
    /// type definition of this position (a property's type, a property-level
    /// union arm, or a tuple element).
    ///
    /// This is the **pending** type. Parsing records it and evaluates
    /// nothing; it never lowers, validates, or converts, so every consumer
    /// answers it explicitly (it is not `unknown`, an empty object, or an
    /// optional property). Resolution replaces the atom with the returned
    /// definition, merged with the atom's written suffix (`[]`,
    /// `(constraints)`, `-> description`) by the named-type merge rules.
    Slot(Slot),
}

/// The presence of a property that may hold a template type, answered
/// without guessing: see [`PropertyDef::requiredness`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Requiredness {
    /// The property must be present (and its value is not nullable).
    Required,
    /// The property may be omitted or null.
    Optional,
    /// Unknown until a template type resolves: a written `(required)` alone
    /// cannot decide it, because the returned type may admit null.
    Pending,
}

/// The positions of a `tuple([...])` type.
///
/// Elements are ordered required first, then optional, then at most one
/// final spread; the parser rejects every other order. An optional position
/// may be omitted but, when supplied, never accepts `null` unless its type
/// does: tuple positions get no optional-null wrapper.
#[derive(Debug, Clone, PartialEq, Default, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TupleType {
    /// The positional elements, in order.
    pub elements: Vec<TupleElement>,
    /// The final spread (`...number[]`): an array-typed atom (`is_array` is
    /// always set) whose items type every position after the elements.
    #[serde(deserialize_with = "crate::shipped::wire_support::present")]
    pub spread: Option<Box<PropertyAtom>>,
}

impl TupleType {
    /// Checks that `def` can be one positional element: a tuple position
    /// takes a type without a description (the tuple's own `-> description`
    /// describes it) and with valid union invariants
    /// ([`PropertyDef::check_union_invariants`]). Template-type resolution
    /// checks an element a returned type was substituted into; an authored
    /// element cannot carry a description, and its other invariants are
    /// judged where they always were.
    ///
    /// ## Errors
    ///
    /// A message for the first problem found.
    pub fn check_element(def: &PropertyDef) -> Result<(), String> {
        let arms = match def {
            PropertyDef::Single(atom) => std::slice::from_ref(atom),
            PropertyDef::Union(atoms) => atoms.as_slice(),
        };
        if arms.iter().any(|atom| atom.description.is_some()) {
            return Err("a tuple element takes no `-> description`; describe the tuple instead".to_string());
        }
        def.check_union_invariants("<tuple element>").map_err(|error| match error {
            crate::SchemaError::Grammar { message, .. } => message,
            other => other.to_string(),
        })
    }

    /// How many leading positions must be present.
    pub fn required_len(&self) -> usize {
        self.elements.iter().filter(|element| !element.optional).count()
    }

    /// Whether `predicate` holds for some option of some position or for the
    /// spread.
    pub fn any_atom(&self, mut predicate: impl FnMut(&PropertyAtom) -> bool) -> bool {
        self.elements.iter().any(|element| match &element.def {
            PropertyDef::Single(atom) => predicate(atom),
            PropertyDef::Union(arms) => arms.iter().any(&mut predicate),
        }) || self.spread.as_deref().is_some_and(predicate)
    }

    /// Rebuilds the tuple with each position's definition, and the spread
    /// (as a single-atom definition), passed through `map` with its index;
    /// the spread's index is the element count.
    ///
    /// ## Errors
    ///
    /// The first error `map` returns.
    pub fn try_map_defs<E>(
        self,
        mut map: impl FnMut(usize, PropertyDef) -> Result<PropertyDef, E>,
    ) -> Result<Self, E> {
        let count = self.elements.len();
        let elements = self
            .elements
            .into_iter()
            .enumerate()
            .map(|(index, element)| {
                Ok(TupleElement {
                    def: map(index, element.def)?,
                    optional: element.optional,
                })
            })
            .collect::<Result<_, E>>()?;
        let spread = match self.spread {
            None => None,
            Some(atom) => Some(Box::new(match map(count, PropertyDef::Single(*atom))? {
                PropertyDef::Single(atom) => atom,
                PropertyDef::Union(arms) => PropertyAtom {
                    ty: TypeExpr::Union(arms),
                    is_array: true,
                    constraints: Vec::new(),
                    array_constraints: Vec::new(),
                    description: None,
                },
            })),
        };
        Ok(Self { elements, spread })
    }
}

/// One positional element of a [`TupleType`].
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TupleElement {
    /// The element's type; a [`PropertyDef::Union`] for `A | B`.
    pub def: PropertyDef,
    /// Whether the position may be omitted (`T?`).
    pub optional: bool,
}

/// A `function(...)` signature. Its `category(...)` and file-form
/// `example(./file)` constraints ride on the enclosing [`PropertyAtom`] as
/// [`Constraint::Category`] and [`Constraint::Example`]; its `-> description`
/// is the atom's description.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionType {
    /// `parameters(...)`.
    pub parameters: FunctionParameters,
    /// `returns(...)`: the value returned on success.
    pub returns: PropertyDef,
    /// `fallible`: the function may return an error for inputs that bound.
    pub fallible: bool,
    /// Inline `example(call => result)` constraints, in authored order.
    pub examples: Vec<CallExample>,
    /// `narrows(...)`: what a `true` (or `false`) result proves about one
    /// argument. `None` is meaningful: the function declares no fact.
    #[serde(deserialize_with = "crate::shipped::wire_support::present")]
    pub narrows: Option<NarrowsClause>,
}

/// What a predicate's boolean result proves about its original argument.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum NarrowsKind {
    /// `true-implies`: a `true` result proves the argument is the target.
    TrueImplies,
    /// `true-iff`: `true` proves the target and `false` proves its absence.
    TrueIff,
    /// `false-implies`: a `false` result proves the argument is the target.
    FalseImplies,
}

impl NarrowsKind {
    /// The authored keyword.
    pub fn keyword(self) -> &'static str {
        match self {
            Self::TrueImplies => "true-implies",
            Self::TrueIff => "true-iff",
            Self::FalseImplies => "false-implies",
        }
    }

    /// The kind spelled by `keyword`, if it is one of the three.
    pub fn from_keyword(keyword: &str) -> Option<Self> {
        match keyword {
            "true-implies" => Some(Self::TrueImplies),
            "true-iff" => Some(Self::TrueIff),
            "false-implies" => Some(Self::FalseImplies),
            _ => None,
        }
    }
}

/// A `narrows(name: T; kind)` or presence-only `narrows(name; kind)` clause.
///
/// Equality ignores the spans: they record where the clause was authored,
/// not what it says.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NarrowsClause {
    /// The narrowed parameter's name.
    pub parameter: String,
    /// Byte span of [`NarrowsClause::parameter`] in the type-expression string.
    pub parameter_span: SourceSpan,
    /// The target type; `None` for a presence-only clause (non-null).
    #[serde(deserialize_with = "crate::shipped::wire_support::present")]
    pub target: Option<PropertyAtom>,
    /// Byte span of the target, or of the parameter when there is none.
    pub target_span: SourceSpan,
    /// The implication.
    pub kind: NarrowsKind,
    /// Byte span of the implication keyword.
    pub kind_span: SourceSpan,
    /// Byte span of the whole clause, keyword through closing `)`.
    pub clause_span: SourceSpan,
}

impl PartialEq for NarrowsClause {
    fn eq(&self, other: &Self) -> bool {
        self.parameter == other.parameter && self.target == other.target && self.kind == other.kind
    }
}

/// Whether `returns` is exactly the single primitive `boolean`: the only
/// return type a `narrows` clause may accompany. `boolean | null`, `unknown`,
/// `boolish`, unions, and arrays do not qualify.
pub(crate) fn returns_exact_boolean(returns: &PropertyDef) -> bool {
    matches!(
        returns,
        PropertyDef::Single(PropertyAtom {
            ty: TypeExpr::Primitive(SimplifiedType::Boolean),
            is_array: false,
            ..
        })
    )
}

/// Why `target` cannot be a narrowing target, if it cannot: a named type
/// (reference) anywhere in it, at the top or nested in an object member,
/// dictionary value, tuple position, union arm, or function signature, is not
/// self-contained. A fact is applied against the document's definitions, not
/// the declaring catalog's, so a name inside the target could never be
/// honored as written.
pub(crate) fn narrows_target_problem(target: &PropertyAtom) -> Option<(Box<GrammarFault>, String)> {
    let name = named_reference_in(target)?;
    let message = format!(
        "a narrowing target cannot use the named type `{name}`, at its top or nested inside it; \
         write a self-contained type"
    );
    Some((GrammarRule::NotAllowed.at(GrammarConstruct::Narrows).inner(GrammarConstruct::TypeName).name(name), message))
}

/// The first named or definition-table reference in `atom`, depth first.
fn named_reference_in(atom: &PropertyAtom) -> Option<String> {
    let in_def = |def: &PropertyDef| match def {
        PropertyDef::Single(atom) => named_reference_in(atom),
        PropertyDef::Union(arms) => arms.iter().find_map(named_reference_in),
    };
    match &atom.ty {
        // A template type names nothing until it resolves; the grammar
        // refuses one inside a `function(...)` signature anyway.
        TypeExpr::Primitive(_) | TypeExpr::Slot(_) => None,
        TypeExpr::Imported { name, reference } if reference == LOCAL_REFERENCE => Some(name.clone()),
        TypeExpr::Imported { name, reference } => Some(format!("{name}@{reference}")),
        TypeExpr::Ref(key) => Some(key.name.clone()),
        TypeExpr::InlineObject(shape) => shape
            .properties
            .values()
            .chain(shape.pattern_keys.iter().map(|pattern| &pattern.def))
            .find_map(in_def),
        TypeExpr::Union(arms) => arms.iter().find_map(named_reference_in),
        TypeExpr::Tuple(tuple) => tuple
            .elements
            .iter()
            .find_map(|element| in_def(&element.def))
            .or_else(|| tuple.spread.as_deref().and_then(named_reference_in)),
        TypeExpr::Function(function) => function
            .parameters
            .as_slice()
            .iter()
            .find_map(|parameter| in_def(&parameter.def))
            .or_else(|| in_def(&function.returns))
            .or_else(|| function.narrows.as_ref()?.target.as_ref().and_then(named_reference_in)),
    }
}

/// The `parameters(...)` of a [`FunctionType`].
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum FunctionParameters {
    /// `parameters(void)`: the function takes no arguments.
    Void,
    /// Named parameters, ordered required, then optional, then at most one
    /// final rest parameter.
    List(Vec<FunctionParameter>),
}

impl FunctionParameters {
    /// The parameters, empty for [`FunctionParameters::Void`].
    pub fn as_slice(&self) -> &[FunctionParameter] {
        match self {
            Self::Void => &[],
            Self::List(parameters) => parameters,
        }
    }
}

/// One named parameter of a [`FunctionType`].
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionParameter {
    /// The parameter's name; documentation only, never part of a binding
    /// contract.
    pub name: String,
    /// The parameter's type. For a rest parameter it types each remaining
    /// argument.
    pub def: PropertyDef,
    /// `name?: T`: the argument may be omitted (but not passed `null` unless
    /// `T` admits it).
    pub optional: bool,
    /// `...name: T`: zero or more trailing arguments of `T`.
    pub rest: bool,
}

/// An inline `example(CALL => RESULT)` on a function type.
///
/// Equality ignores the spans: they record where the example was authored,
/// not what it says.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CallExample {
    /// The authored call, trimmed; it parses as a Darkmatter function-call
    /// expression.
    pub call: String,
    /// Byte span of [`CallExample::call`] in the type-expression string.
    pub call_span: SourceSpan,
    /// The expected outcome.
    pub expected: ExampleOutcome,
    /// Byte span of the authored result in the type-expression string.
    pub expected_span: SourceSpan,
    /// `display-only: REASON`: shown in documentation, never executed.
    #[serde(deserialize_with = "crate::shipped::wire_support::present")]
    pub display_only: Option<String>,
}

impl PartialEq for CallExample {
    fn eq(&self, other: &Self) -> bool {
        self.call == other.call
            && self.expected == other.expected
            && self.display_only == other.display_only
    }
}

/// What an inline function example expects its call to produce.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum ExampleOutcome {
    /// A literal value, compared structurally.
    Value(serde_json::Value),
    /// `=> error`: the call must fail.
    Error,
}

/// The [`TypeExpr::Imported`] reference that names the current schema's
/// own named types, written `Name@this` or as a bare `Name`.
pub const LOCAL_REFERENCE: &str = "this";

impl TypeExpr {
    /// A reference to the named type `name` in the schema that writes it.
    ///
    /// A bare `Name` and `Name@this` parse to this same value: they resolve
    /// through one namespace, and serialization chooses the spelling (see
    /// [`TypeExpr::is_local_reference`]).
    pub fn local(name: impl Into<String>) -> Self {
        Self::Imported {
            name: name.into(),
            reference: LOCAL_REFERENCE.to_string(),
        }
    }

    /// Whether this is a reference to a named type of the writing schema,
    /// in either spelling. A local reference never adds a file dependency.
    pub fn is_local_reference(&self) -> bool {
        matches!(self, Self::Imported { reference, .. } if reference == LOCAL_REFERENCE)
    }
}

/// One arm of a property-level union (or the body of a non-union property).
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PropertyAtom {
    /// The type expression for this atom (primitive, inline object, or import).
    pub ty: TypeExpr,

    /// Whether the type was suffixed with `[]`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub is_array: bool,

    /// Constraints inside the parens that precede `[]` (or the only paren list
    /// when `is_array` is `false`). These bind to *items* for arrays and to
    /// the value otherwise.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub constraints: Vec<Constraint>,

    /// Constraints in the parens that follow `[]`. Empty for non-array atoms.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub array_constraints: Vec<Constraint>,

    /// Optional human-readable description supplied via `-> {description}`.
    /// An empty string is an explicit description and is kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

// The serialized atom is a shipped-artifact wire form: a field at its
// default value is omitted, and an omitted (or, for `description`, `null`)
// field reads back as that default.
fn is_false(value: &bool) -> bool {
    !*value
}

impl PropertyAtom {
    /// The atom's `suggest(...)` candidates that are known now, in authored
    /// order: a static list's candidates, or a dynamic list's literal ones
    /// (its slots supply the rest once resolved; see
    /// [`Self::has_pending_suggestions`]). `None` when the atom has no list.
    pub fn suggestion_candidates(&self) -> Option<std::borrow::Cow<'_, [SuggestionCandidate]>> {
        self.constraints.iter().find_map(|constraint| match constraint {
            Constraint::Suggest(candidates) => Some(std::borrow::Cow::Borrowed(candidates.as_slice())),
            Constraint::Dynamic(list) if list.kind == DynamicKind::Suggest => Some(std::borrow::Cow::Owned(
                list.elements
                    .iter()
                    .filter_map(|element| match element {
                        DynamicElement::Suggestion(candidate) => Some(candidate.clone()),
                        _ => None,
                    })
                    .collect(),
            )),
            _ => None,
        })
    }

    /// Whether the atom's `suggest(...)` list holds an unresolved slot, so
    /// [`Self::suggestion_candidates`] is not the whole list.
    pub fn has_pending_suggestions(&self) -> bool {
        self.constraints
            .iter()
            .any(|constraint| matches!(constraint, Constraint::Dynamic(list) if list.kind == DynamicKind::Suggest))
    }

    /// Whether the values this atom offers for completion (its `enum(...)`
    /// members, `literal(...)` value, or `suggest(...)` candidates) include an
    /// unresolved slot, so the known ones are not all of them.
    pub fn has_pending_values(&self) -> bool {
        self.constraints.iter().any(|constraint| {
            matches!(
                constraint,
                Constraint::Dynamic(_) | Constraint::TemplateConstraint { kind: TemplateConstraintKind::Literal, .. }
            )
        })
    }

    /// Whether this atom is a template type ([`TypeExpr::Slot`]): its type
    /// is pending until resolution, and no concrete-type helper describes it.
    pub fn is_pending_type(&self) -> bool {
        matches!(self.ty, TypeExpr::Slot(_))
    }

    /// Convenience constructor for a bare-typed atom with no constraints.
    pub fn bare(ty: SimplifiedType) -> Self {
        Self {
            ty: TypeExpr::Primitive(ty),
            is_array: false,
            constraints: Vec::new(),
            array_constraints: Vec::new(),
            description: None,
        }
    }

    /// Convenience constructor for a bare inline-object atom.
    pub fn bare_inline_object(shape: SchemaShape) -> Self {
        Self {
            ty: TypeExpr::InlineObject(shape),
            is_array: false,
            constraints: Vec::new(),
            array_constraints: Vec::new(),
            description: None,
        }
    }

    /// Iterates constraints that govern the containing property's presence
    /// and annotations, including constraints written after an array suffix.
    pub fn property_constraints(&self) -> impl Iterator<Item = &Constraint> {
        self.constraints.iter().chain(self.array_constraints.iter())
    }

    /// Whether this atom, standing alone as a property, is required: it
    /// carries a `required` marker, written, inherited, or hoisted from a
    /// union type's arms. Null admission does not cancel it (see
    /// [`PropertyDef::is_required`]).
    pub fn is_required(&self) -> bool {
        self.marks_required()
    }

    /// Whether this atom carries a `required` marker, written, inherited, or
    /// hoisted from a union type's arms.
    pub(crate) fn marks_required(&self) -> bool {
        self.property_constraints()
            .any(|constraint| matches!(constraint, Constraint::Required))
            || self
                .union_arms()
                .is_some_and(|arms| arms.iter().any(PropertyAtom::marks_required))
    }

    /// Whether this atom's whole value admits null: a non-array `null` or
    /// `unknown`, or a non-array union type with such an arm.
    pub fn admits_null(&self) -> bool {
        if self.is_array {
            return false;
        }
        match &self.ty {
            TypeExpr::Primitive(SimplifiedType::Null | SimplifiedType::Unknown) => true,
            TypeExpr::Union(arms) => arms.iter().any(PropertyAtom::admits_null),
            _ => false,
        }
    }

    /// Whether this atom marks its containing property as host-generated.
    /// Like [`PropertyAtom::is_required`], a union type's arms count.
    pub(crate) fn is_generated(&self) -> bool {
        self.property_constraints()
            .any(|constraint| matches!(constraint, Constraint::Generated))
            || self
                .union_arms()
                .is_some_and(|arms| arms.iter().any(PropertyAtom::is_generated))
    }

    /// Whether this atom marks its containing property as isolated. Like
    /// [`PropertyAtom::is_required`], a union type's arms count.
    pub(crate) fn is_isolated(&self) -> bool {
        self.property_constraints()
            .any(|constraint| matches!(constraint, Constraint::Isolated))
            || self
                .union_arms()
                .is_some_and(|arms| arms.iter().any(PropertyAtom::is_isolated))
    }

    /// Whether this atom supplies a default for its containing property.
    /// Like [`PropertyAtom::is_required`], a union type's arms count.
    pub(crate) fn has_default(&self) -> bool {
        self.property_constraints().any(|constraint| {
            matches!(
                constraint,
                Constraint::Default(_) | Constraint::TemplateConstraint { kind: TemplateConstraintKind::Default, .. }
            )
        })
            || self
                .union_arms()
                .is_some_and(|arms| arms.iter().any(PropertyAtom::has_default))
    }

    /// The alternatives of a [`TypeExpr::Union`] type: the item alternatives
    /// when `is_array` is set, the property alternatives otherwise.
    pub fn union_arms(&self) -> Option<&[PropertyAtom]> {
        match &self.ty {
            TypeExpr::Union(arms) => Some(arms),
            _ => None,
        }
    }

    /// The canonical type options of an `alphanumeric` atom; `None` for every
    /// other type.
    pub fn alphanumeric_options(&self) -> Option<AlphanumericOptions> {
        if !matches!(self.ty, TypeExpr::Primitive(SimplifiedType::Alphanumeric)) {
            return None;
        }
        Some(
            self.constraints
                .iter()
                .filter_map(|constraint| match constraint {
                    Constraint::Options(options) => Some(options.iter().copied()),
                    _ => None,
                })
                .flatten()
                .collect::<AlphanumericOptions>()
                .canonical(),
        )
    }

    /// The scalar const value this atom pins when it is a `literal(x)` type,
    /// with its lexed JSON type preserved (string / number / boolean).
    ///
    /// Returns `None` for every non-Literal type, and for a malformed Literal
    /// atom that somehow lacks its required [`Constraint::LiteralValue`]. This is
    /// the Literal analog of reading [`Constraint::Members`] off an `enum` atom:
    /// it never erases the scalar type (a string `'2'` stays a JSON string, a
    /// bare `2` stays a JSON number), so consumers can serialize the value back
    /// to correctly-typed YAML.
    pub fn literal_value(&self) -> Option<&serde_json::Value> {
        if !matches!(self.ty, TypeExpr::Primitive(SimplifiedType::Literal)) {
            return None;
        }
        self.constraints.iter().find_map(|constraint| match constraint {
            Constraint::LiteralValue(value) => Some(value),
            _ => None,
        })
    }
}

/// The full type vocabulary of the SimplifiedSchema grammar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum SimplifiedType {
    /// Any YAML string scalar.
    String,
    /// ISO-8601 date (`YYYY-MM-DD`).
    Date,
    /// ISO-8601 datetime.
    DateTime,
    /// Time-of-day with optional timezone.
    Time,
    /// Any JSON number.
    Number,
    /// JSON number or numeric-looking string.
    NumberLike,
    /// Any JSON boolean.
    Boolean,
    /// JSON boolean or `"true"` / `"false"` string forms.
    Boolish,
    /// Any YAML/JSON object (opaque in v1).
    Object,
    /// File reference resolved via `biscuit-file::FileReference`.
    File,
    /// Enumeration; constraint members are required.
    Enum,
    /// Absolute URL.
    Url,
    /// Email address (RFC 5322 addr-spec).
    Email,
    /// A string whose content parses as valid YAML (accepts JSON too).
    Yaml,
    /// A string whose content parses as strict JSON.
    Json,
    /// A property whose value must equal exactly one scalar. The value is
    /// carried by the required [`Constraint::LiteralValue`] (keeps this enum
    /// `Copy`), lexed with its scalar type: bare `true`/`false` → boolean,
    /// bare numberlike token → number, everything else / quoted → string.
    /// Compiles to JSON Schema `const`; the single-member-enum replacement.
    Literal,
    /// A string that must parse under the Darkmatter expression grammar
    /// (parse-only, never evaluated). The third content-format string type
    /// alongside [`SimplifiedType::Yaml`] and [`SimplifiedType::Json`].
    Expression,
    /// One complete SimplifiedSchema property definition. Its YAML carrier may
    /// be a string type expression, mapping object definition, or non-empty
    /// property union sequence; semantic validation is parse-only.
    TypeDefinition,
    /// One complete `$schema` declaration. Its YAML carrier may be a local
    /// reference string, inline mapping, or non-empty root union sequence;
    /// semantic validation is parse-only.
    Schema,
    /// Every value, including `null`, and omission. `any` is an equivalent
    /// spelling; `unknown` is canonical.
    Unknown,
    /// Only an explicit `null` value (or omission).
    Null,
    /// A string of ASCII letters and digits, widened or narrowed by the
    /// [`AlphanumericOption`]s carried in a positional
    /// [`Constraint::Options`] (keeps this enum `Copy`).
    Alphanumeric,
    /// A string holding a shell command: at least one non-whitespace
    /// character, never parsed, approved, or executed.
    Shell,
}

impl SimplifiedType {
    /// Returns the canonical lowercase keyword used in the grammar.
    pub fn as_keyword(self) -> &'static str {
        match self {
            SimplifiedType::String => "string",
            SimplifiedType::Date => "date",
            SimplifiedType::DateTime => "datetime",
            SimplifiedType::Time => "time",
            SimplifiedType::Number => "number",
            SimplifiedType::NumberLike => "numberlike",
            SimplifiedType::Boolean => "boolean",
            SimplifiedType::Boolish => "boolish",
            SimplifiedType::Object => "object",
            SimplifiedType::File => "file",
            SimplifiedType::Enum => "enum",
            SimplifiedType::Url => "url",
            SimplifiedType::Email => "email",
            SimplifiedType::Yaml => "yaml",
            SimplifiedType::Json => "json",
            SimplifiedType::Literal => "literal",
            SimplifiedType::Expression => "expression",
            SimplifiedType::TypeDefinition => "type-definition",
            SimplifiedType::Schema => "schema",
            SimplifiedType::Unknown => "unknown",
            SimplifiedType::Null => "null",
            SimplifiedType::Alphanumeric => "alphanumeric",
            SimplifiedType::Shell => "shell",
        }
    }

    /// Alternative spellings [`SimplifiedType::from_keyword`] accepts for this
    /// type besides its canonical [`SimplifiedType::as_keyword`].
    pub fn aliases(self) -> &'static [&'static str] {
        match self {
            SimplifiedType::Unknown => &["any"],
            _ => &[],
        }
    }

    /// Whether `name` is a built-in type keyword, including the structural
    /// `tuple` and `function`, which have no [`SimplifiedType`] of their own.
    /// Built-ins win over a local named type of the same name, so such a type
    /// is reachable only as `name@this`.
    pub fn is_keyword(name: &str) -> bool {
        Self::from_keyword(name).is_some() || matches!(name, "tuple" | "function")
    }

    /// Parses a type keyword. Returns `None` if `keyword` is not a known type.
    pub fn from_keyword(keyword: &str) -> Option<Self> {
        Some(match keyword {
            "string" => SimplifiedType::String,
            "date" => SimplifiedType::Date,
            "datetime" => SimplifiedType::DateTime,
            "time" => SimplifiedType::Time,
            "number" => SimplifiedType::Number,
            "numberlike" => SimplifiedType::NumberLike,
            "boolean" => SimplifiedType::Boolean,
            "boolish" => SimplifiedType::Boolish,
            "object" => SimplifiedType::Object,
            "file" => SimplifiedType::File,
            "enum" => SimplifiedType::Enum,
            "url" => SimplifiedType::Url,
            "email" => SimplifiedType::Email,
            "yaml" => SimplifiedType::Yaml,
            "json" => SimplifiedType::Json,
            "literal" => SimplifiedType::Literal,
            "expression" => SimplifiedType::Expression,
            "type-definition" => SimplifiedType::TypeDefinition,
            "schema" => SimplifiedType::Schema,
            "unknown" | "any" => SimplifiedType::Unknown,
            "null" => SimplifiedType::Null,
            "alphanumeric" => SimplifiedType::Alphanumeric,
            "shell" => SimplifiedType::Shell,
            _ => return None,
        })
    }
}

/// Which records a [`Constraint::ErrorRecord`] object admits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum RecordContract {
    /// A record of one registered classification.
    Classified,
    /// Any error record a host publishes, selected by the record's `code`.
    Public,
}

impl RecordContract {
    /// Every contract, in the order messages list them.
    pub const ALL: [Self; 2] = [Self::Classified, Self::Public];

    /// The contract's spelling in `$constraints` and in lowered JSON Schema.
    pub const fn as_keyword(self) -> &'static str {
        match self {
            Self::Classified => "classified",
            Self::Public => "public",
        }
    }

    /// The contract spelled `keyword`.
    pub fn parse(keyword: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|contract| contract.as_keyword() == keyword)
    }
}

/// The name a `category(Name)` annotation gives, with where it was written
/// when the resolution that produced it records that.
///
/// It serializes as the bare name, and two annotations are equal when their
/// names are: the origin is transient, set only while a namespace with a
/// `categories:` list is prepared, so a namespace's category check can
/// locate an annotation inherited through imports, aliases, lists, and
/// unions in the file that wrote it.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(transparent)]
pub struct CategoryAnnotation {
    name: String,
    #[serde(skip)]
    origin: Option<Box<super::source::SchemaConstraintOrigin>>,
}

impl CategoryAnnotation {
    #[allow(missing_docs)]
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.name
    }

    /// The declaration that wrote this annotation, when recorded.
    #[must_use]
    pub fn origin(&self) -> Option<&super::source::SchemaConstraintOrigin> {
        self.origin.as_deref()
    }

    /// Records `origin` as the writer, unless one is already recorded: the
    /// first stamp is the authored one.
    pub(crate) fn stamp(&mut self, origin: impl FnOnce() -> super::source::SchemaConstraintOrigin) {
        if self.origin.is_none() {
            self.origin = Some(Box::new(origin()));
        }
    }
}

impl PartialEq for CategoryAnnotation {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
    }
}

impl From<String> for CategoryAnnotation {
    fn from(name: String) -> Self {
        Self { name, origin: None }
    }
}

impl From<&str> for CategoryAnnotation {
    fn from(name: &str) -> Self {
        name.to_string().into()
    }
}

impl std::fmt::Display for CategoryAnnotation {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.name)
    }
}

/// One constraint applied to a [`PropertyAtom`].
///
/// Every constraint variant maps to either a JSON Schema keyword or an
/// `x-darkmatter-*` extension once converted. See `convert.rs` (Phase 2) for
/// the mapping.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum Constraint {
    // ── universal ────────────────────────────────────────────────────────
    /// The property must be present.
    Required,

    /// Default value (emitted as JSON Schema `default`).
    Default(serde_json::Value),

    /// The value is supplied by the host runtime (e.g. Darkmatter context
    /// capture) rather than authored in static frontmatter. Static
    /// authored-document validation skips `required` enforcement for
    /// `generated` properties; runtime/effective validation still type-checks
    /// host-supplied values. Orthogonal to `Required`, which controls
    /// type/nullability.
    Generated,

    /// The property belongs to the document that declares it, for a host
    /// that passes a parent document's values down to a child to leave out.
    /// Metadata only; it never changes what validates or whether the
    /// property is `required`, and it is refused in a root `$constraints`. Lowers to
    /// `x-darkmatter-isolated: true` on the property's top-level schema,
    /// hoisted above an optional `null` wrapper and above a property union's
    /// arms.
    Isolated,

    /// A value here that is a `{{ … }}` template (as the host's pending
    /// classification decides) is supplied later, when the template is rendered, so
    /// schema validation accepts it without judging it; every literal value
    /// here is judged as usual. Marks the node the atom lowers to: the item
    /// when written before `[]`, the list when written after it. Lowers to
    /// `x-darkmatter-deferred: true`.
    Deferred,

    // ── numeric ──────────────────────────────────────────────────────────
    /// Inclusive minimum.
    Min(f64),

    /// Inclusive maximum.
    Max(f64),

    /// Restrict to integer values.
    Integer,

    // ── string ───────────────────────────────────────────────────────────
    /// Minimum length in Unicode code points.
    MinLen(usize),

    /// Maximum length in Unicode code points.
    MaxLen(usize),

    /// `not-empty`: a written value must have content. Rejects `""` and
    /// whitespace-only text (strings, `yaml`, `json`, and declaration text),
    /// `[]` (lists, the same bound as `min(1)`), and `{}` (objects and
    /// mappings). It never rejects `null`: an optional property's `null` is
    /// unset. A schema error on `number`, `boolean`, `null`, and `unknown`,
    /// which have no "empty".
    NotEmpty,

    /// `no-coerce` on `string`: only text as written is accepted; a native
    /// number or boolean is a type mismatch instead of converting to its text.
    /// Lowers to `x-darkmatter-no-coerce: true`, which only conversion reads;
    /// strict validation already refuses a non-string.
    NoCoerce,

    /// ECMA-262 regex the value must match.
    Pattern(String),

    /// Ordered, non-validating completion candidates authored with
    /// `suggest(...)`.
    ///
    /// Available only on exact `string` and `number` types (including their
    /// array forms). At most one `suggest(...)` per complete property
    /// definition (including across property-union atoms). Candidates are
    /// advisory — they never restrict what document values are valid.
    ///
    /// See [`SuggestionCandidate`] for the per-candidate data model.
    Suggest(Vec<SuggestionCandidate>),

    // ── enum ─────────────────────────────────────────────────────────────
    /// Enumerated members.
    Members(Vec<String>),

    // ── literal ──────────────────────────────────────────────────────────
    /// The single scalar value a `literal(...)` property must equal, carried
    /// with its lexed JSON type (string / number / boolean). Positional like
    /// [`Constraint::Members`]; `keyword()` → `"<value>"`. Compiles to JSON
    /// Schema `const` (Phase 3).
    LiteralValue(serde_json::Value),

    // ── alphanumeric ─────────────────────────────────────────────────────
    /// The `alphanumeric` type options written before the first `;`, in
    /// authored order and possibly redundant. Positional like
    /// [`Constraint::Members`]; [`Constraint::keyword`] is the first authored
    /// option, which is how the option list is located in source. Identity
    /// is [`AlphanumericOptions::canonical`] of the set
    /// ([`PropertyAtom::alphanumeric_options`]). On a named-type reference
    /// the list is kept until resolution compares it with the target's.
    Options(Vec<AlphanumericOption>),

    // ── file ─────────────────────────────────────────────────────────────
    /// Glob patterns the resolved path must match. Patterns starting with `!`
    /// exclude.
    Match(Vec<String>),

    /// Require the containing property at stabilized launch and completion.
    /// On `file` values this also requires each present reference to exist.
    Eager,

    // ── url ──────────────────────────────────────────────────────────────
    /// Allowed URL schemes (lowercased).
    Scheme(Vec<String>),

    // ── array ────────────────────────────────────────────────────────────
    /// Items must be distinct.
    Unique,

    /// Minimum number of items in an array. Only legal in `array_constraints`.
    MinItems(usize),

    /// Maximum number of items in an array. Only legal in `array_constraints`.
    MaxItems(usize),

    // ── object arity ───────────────────────────────────────────────────────
    /// Minimum number of object properties (`min-keys`). Object-analog of
    /// [`Constraint::MinItems`]; lowers to JSON Schema `minProperties`
    /// (Feature C / O-C3).
    MinKeys(usize),

    /// Maximum number of object properties (`max-keys`). Object-analog of
    /// [`Constraint::MaxItems`]; lowers to JSON Schema `maxProperties`.
    MaxKeys(usize),

    /// `uncounted-keys(when, no_error)`: keys that `min-keys` and `max-keys`
    /// do not count, so `{ a, b, when }` with `max-keys(1)` admits one key
    /// besides `when`. Needs `min-keys` or `max-keys` on the same object and
    /// names at most [`MAX_UNCOUNTED_KEYS`] keys. Lowers to one `if`/`then`
    /// pair per combination of the named keys present, each bounding
    /// `minProperties`/`maxProperties` by that many more.
    UncountedKeys(Vec<String>),

    /// `$constraints: { closed: true }`: the object admits only its declared
    /// properties and pattern-key matches. Object-level; lives in
    /// [`SchemaShape::constraints`]. Roots are open without it; nested
    /// objects are always closed, so there it changes nothing.
    Closed,

    /// `$constraints: { error-record: classified }`: the object is an error
    /// record, judged against the contract of its own code by the check a
    /// host installs ([`crate::ValidatorCache::with_record_check`]).
    /// Object-level and block-form only. Lowers to
    /// `x-darkmatter-error-record`, an annotation to a validator with no
    /// check.
    ErrorRecord(RecordContract),

    // ── declaration options (`schema` / `type-definition`) ─────────────────
    // Each judges the authored declaration a value carries, never a data
    // value; see
    // `simplified-schema/docs/topics/language/schema-types.md`.
    /// `schema(mapping)`: the declaration's YAML carrier must be a mapping.
    Mapping,

    /// `schema(property(name, type-definition(...)))`: every inline object
    /// the declaration exports must declare `name`, and that property's
    /// declaration must satisfy `declaration` (a `type-definition` atom).
    /// May repeat with different names.
    Property {
        /// The property every exported object must declare.
        name: String,
        /// The `type-definition(...)` judging that property's declaration.
        declaration: Box<PropertyDef>,
    },

    /// `type-definition(forms(literal, enum))`: every top-level alternative
    /// of the declaration is a non-array atom built with one of these type
    /// keywords. A set: order and repeats carry no meaning.
    Forms(Vec<SimplifiedType>),

    /// `type-definition(declared-required)`: the declaration is marked
    /// `required` and admits no null alternative.
    DeclaredRequired,

    /// `type-definition(container)`: the declaration denotes a container
    /// ([`super::narrowing::denotes_container`]), judged on the literal text;
    /// an unresolved named-type reference passes provisionally
    /// ([`super::narrowing::container_admission`]).
    Container,

    // ── documentation ──────────────────────────────────────────────────────
    /// One or more example artifact file references (`example(...)`, Feature
    /// A). Non-validating for the annotated property — each referenced file is
    /// itself validated at schema-load time. Raw authored reference strings are
    /// preserved here; resolution is deferred to `resolve.rs` (Phase 6).
    Example(Vec<String>),

    /// `category(Name)`: documentation metadata available on every type. The
    /// name is the trimmed raw text and is case-sensitive. On a data type it
    /// lowers to the `x-darkmatter-category` annotation; a schema file that
    /// declares `categories:` rejects a name it does not list.
    Category(CategoryAnnotation),

    // ── lifecycle ──────────────────────────────────────────────────────────
    /// `operands(<verb>-short)` or `operands(<verb>-long)`: the value is the
    /// short or long form of the Darkmatter lifecycle verb `<verb>`, so
    /// schema validation binds its operands through that verb's runtime
    /// registration and the binder's verdict replaces the type's own for
    /// them. The lifecycle schema generator writes it on every generated verb
    /// arm; a verb the parser owns itself (`say`, `proxy`, `set`, …) carries
    /// it on its hand-written type, where it only checks the strings the
    /// parser reads as templates. Lowers to the `x-darkmatter-operands`
    /// annotation, which never fails a value by itself.
    Operands(String),

    // ── dynamic (unresolved `{{ … }}` slots) ───────────────────────────────
    /// An `enum(...)` member list or `suggest(...)` argument list holding at
    /// least one `{{ … }}` slot. A fully static list is always
    /// [`Constraint::Members`] or [`Constraint::Suggest`]; this variant exists
    /// only until resolution substitutes the slots, and lowering it fails
    /// with [`SchemaError::UnresolvedSlots`](crate::SchemaError::UnresolvedSlots).
    Dynamic(DynamicList),

    /// A `literal(...)`, `default(...)`, `min(...)`, `max(...)`, or
    /// `pattern(...)` whose whole argument is one `{{ … }}` slot. Resolution
    /// replaces it with the matching concrete constraint; until then lowering
    /// fails with [`SchemaError::UnresolvedSlots`](crate::SchemaError::UnresolvedSlots).
    TemplateConstraint {
        /// Which constraint the slot fills.
        kind: TemplateConstraintKind,
        /// The type the position belongs to: the atom's type keyword, or
        /// [`SimplifiedType::Unknown`] on a named-type reference, whose target
        /// is known only after resolution.
        target: SimplifiedType,
        /// The slot.
        slot: Slot,
    },
}

/// One `{{ … }}` expression written as a schema value: a complete
/// `enum(...)`/`suggest(...)` list element, or the whole argument of a
/// template constraint ([`TemplateConstraintKind`]).
///
/// Parsing records it and evaluates nothing. Spans are byte ranges into the
/// source handed to the parser, exactly like [`SuggestionCandidate::span`]:
/// the type-expression string at first, the whole YAML or Markdown document
/// once source-aware parsing projects them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    /// The trimmed text between `{{` and `}}`.
    pub expression: String,
    /// The whole `{{ … }}`, both delimiters included.
    pub span: SourceSpan,
    /// The trimmed expression text alone.
    pub expression_span: SourceSpan,
    /// The schema file the slot was written in, whose context it evaluates
    /// in: stamped by resolution for every slot of a schema file, an
    /// imported definition, or a trigger payload. `None` only for a slot of
    /// an inline document `$schema` or of in-memory content, which evaluates
    /// in the request's own context.
    #[serde(with = "crate::shipped::wire_support::no_host_path")]
    pub origin: Option<std::path::PathBuf>,
}

/// Which list a [`DynamicList`] stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum DynamicKind {
    /// `enum(...)` members.
    Members,
    /// `suggest(...)` candidates.
    Suggest,
}

/// One authored element of a [`DynamicList`], in declaration order.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum DynamicElement {
    /// A static enum member.
    Member(String),
    /// A static suggestion candidate, interpreted for the list's target.
    Suggestion(SuggestionCandidate),
    /// A slot whose result supplies zero or more elements.
    Slot(Slot),
}

/// An `enum(...)` or `suggest(...)` list that contains at least one slot.
///
/// `target` is [`SimplifiedType::Enum`] for members, and for suggestions the
/// type the candidates are interpreted for: `String`, `Number`, or
/// `Alphanumeric`, and `String` on a named-type reference until resolution
/// reinterprets them.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DynamicList {
    /// Members or suggestions.
    pub kind: DynamicKind,
    /// The type the elements belong to.
    pub target: SimplifiedType,
    /// The elements in authored order.
    pub elements: Vec<DynamicElement>,
}

impl DynamicList {
    /// The slots of the list, in authored order.
    pub fn slots(&self) -> impl Iterator<Item = &Slot> {
        self.elements.iter().filter_map(|element| match element {
            DynamicElement::Slot(slot) => Some(slot),
            _ => None,
        })
    }
}

/// The constraint a [`Constraint::TemplateConstraint`] slot fills.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub enum TemplateConstraintKind {
    /// The value of a `literal(...)` type.
    Literal,
    /// `default(...)`.
    Default,
    /// `min(...)`.
    Min,
    /// `max(...)`.
    Max,
    /// `pattern(...)`.
    Pattern,
}

impl TemplateConstraintKind {
    /// The keyword the position is written with.
    pub fn as_keyword(self) -> &'static str {
        match self {
            Self::Literal => "literal",
            Self::Default => "default",
            Self::Min => "min",
            Self::Max => "max",
            Self::Pattern => "pattern",
        }
    }
}

impl Constraint {
    /// Returns the keyword name as it appears in the SimplifiedSchema grammar.
    pub fn keyword(&self) -> &'static str {
        match self {
            Constraint::Required => "required",
            Constraint::Default(_) => "default",
            Constraint::Generated => "generated",
            Constraint::Isolated => "isolated",
            Constraint::Deferred => "deferred",
            Constraint::Min(_) => "min",
            Constraint::Max(_) => "max",
            Constraint::Integer => "integer",
            Constraint::MinLen(_) => "min",
            Constraint::MaxLen(_) => "max",
            Constraint::NotEmpty => "not-empty",
            Constraint::NoCoerce => "no-coerce",
            Constraint::Pattern(_) => "pattern",
            Constraint::Suggest(_) => "suggest",
            Constraint::Members(_) => "<members>",
            Constraint::LiteralValue(_) => "<value>",
            Constraint::Options(options) => options
                .first()
                .map_or("<options>", |option| option.as_keyword()),
            Constraint::Match(_) => "match",
            Constraint::Eager => "eager",
            Constraint::Scheme(_) => "scheme",
            Constraint::Unique => "unique",
            Constraint::MinItems(_) => "min",
            Constraint::MaxItems(_) => "max",
            Constraint::MinKeys(_) => "min-keys",
            Constraint::MaxKeys(_) => "max-keys",
            Constraint::UncountedKeys(_) => "uncounted-keys",
            Constraint::Closed => "closed",
            Constraint::ErrorRecord(_) => "error-record",
            Constraint::Mapping => "mapping",
            Constraint::Property { .. } => "property",
            Constraint::Forms(_) => "forms",
            Constraint::DeclaredRequired => "declared-required",
            Constraint::Container => "container",
            Constraint::Example(_) => "example",
            Constraint::Category(_) => "category",
            Constraint::Operands(_) => "operands",
            Constraint::Dynamic(list) => match list.elements.first() {
                Some(DynamicElement::Slot(_)) | None => "{{",
                Some(DynamicElement::Member(_)) => "<members>",
                Some(DynamicElement::Suggestion(_)) => "suggest",
            },
            Constraint::TemplateConstraint { kind: TemplateConstraintKind::Literal, .. } => "<value>",
            Constraint::TemplateConstraint { kind, .. } => kind.as_keyword(),
        }
    }

    /// The slots this constraint holds, in authored order; empty for every
    /// concrete constraint.
    pub fn slots(&self) -> Vec<&Slot> {
        match self {
            Constraint::Dynamic(list) => list.slots().collect(),
            Constraint::TemplateConstraint { slot, .. } => vec![slot],
            _ => Vec::new(),
        }
    }
}

/// The most keys one [`Constraint::UncountedKeys`] may name: its lowering
/// holds one condition per combination of them.
pub const MAX_UNCOUNTED_KEYS: usize = 8;

/// Checks the key list of a [`Constraint::UncountedKeys`]: one to
/// [`MAX_UNCOUNTED_KEYS`] distinct, nonempty names. The error is the message
/// both authoring surfaces report.
pub(crate) fn check_uncounted_keys(keys: &[String]) -> Result<(), (Box<GrammarFault>, String)> {
    const OPTION: &str = "uncounted-keys";
    if keys.is_empty() {
        return Err((GrammarRule::MissingArguments.option(OPTION), "`uncounted-keys` requires at least one key".to_string()));
    }
    if keys.len() > MAX_UNCOUNTED_KEYS {
        return Err((
            GrammarRule::ArgumentCount.option(OPTION).limit(MAX_UNCOUNTED_KEYS).count(keys.len()),
            format!("`uncounted-keys` names at most {MAX_UNCOUNTED_KEYS} keys, got {}", keys.len()),
        ));
    }
    if keys.iter().any(|key| key.is_empty()) {
        return Err((
            GrammarRule::InvalidArgument.option(OPTION).expects(&["key_name"]).found(""),
            "`uncounted-keys` cannot name an empty key".to_string(),
        ));
    }
    if let Some(repeated) = keys.iter().enumerate().find_map(|(index, key)| keys[..index].contains(key).then_some(key)) {
        return Err((
            GrammarRule::Duplicate.at(GrammarConstruct::ArgumentList).opt(OPTION).name(repeated.as_str()),
            format!("`uncounted-keys` names `{repeated}` twice"),
        ));
    }
    Ok(())
}

/// Which spelling of a lifecycle verb an [`Constraint::Operands`] arm types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperandForm {
    /// `null`, a list of positional operands, or one scalar operand.
    Short,
    /// A mapping of named operands.
    Long,
}

/// The verb and form an [`Constraint::Operands`] name (`number-short`)
/// spells; `None` when it is not `<verb>-short` or `<verb>-long` with a
/// nonempty verb made of letters, digits, and underscores.
pub fn operands_verb(name: &str) -> Option<(&str, OperandForm)> {
    let (verb, form) = if let Some(verb) = name.strip_suffix("-short") {
        (verb, OperandForm::Short)
    } else {
        (name.strip_suffix("-long")?, OperandForm::Long)
    };
    let valid = !verb.is_empty() && verb.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
    valid.then_some((verb, form))
}

/// One interpreted argument from a `suggest(...)` constraint.
///
/// Each candidate retains decoded text, a target-directed interpreted JSON
/// value, optional canonical decimal text for numeric candidates, and the
/// exact authored argument byte span.
///
/// `span` is a byte range into the source handed to the relevant parser. The
/// string grammar initially records a range into its type-expression string;
/// source-aware YAML parsing projects it into the complete YAML or Markdown
/// document without normalizing line endings.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SuggestionCandidate {
    /// Argument text after SimplifiedSchema quote and escape processing.
    pub decoded: String,
    /// Target-directed value retained as suggestion metadata.
    ///
    /// For `string(suggest(...))`, every candidate is a JSON string. For
    /// `number(suggest(...))`, a losslessly representable candidate is a JSON
    /// number; a non-representable one is retained as its canonical decimal
    /// string so the invalid metadata stays available for linting.
    pub interpreted: serde_json::Value,
    /// Normalized simple-decimal spelling for numeric candidates.
    ///
    /// Populated when the decoded text uses simple-decimal syntax — even when
    /// the value is not losslessly representable by the supported JSON number
    /// model. `None` for string candidates.
    #[serde(deserialize_with = "crate::shipped::wire_support::present")]
    pub canonical_decimal: Option<String>,
    /// Exact authored argument byte span, including argument quotes.
    pub span: SourceSpan,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simplified_type_keyword_round_trip() {
        for ty in [
            SimplifiedType::String,
            SimplifiedType::Date,
            SimplifiedType::DateTime,
            SimplifiedType::Time,
            SimplifiedType::Number,
            SimplifiedType::NumberLike,
            SimplifiedType::Boolean,
            SimplifiedType::Boolish,
            SimplifiedType::Object,
            SimplifiedType::File,
            SimplifiedType::Enum,
            SimplifiedType::Url,
            SimplifiedType::Email,
            SimplifiedType::Yaml,
            SimplifiedType::Json,
            SimplifiedType::Literal,
            SimplifiedType::Expression,
            SimplifiedType::TypeDefinition,
            SimplifiedType::Schema,
            SimplifiedType::Unknown,
            SimplifiedType::Null,
            SimplifiedType::Alphanumeric,
            SimplifiedType::Shell,
        ] {
            let kw = ty.as_keyword();
            assert_eq!(SimplifiedType::from_keyword(kw), Some(ty));
        }
    }

    #[test]
    fn any_is_an_alias_of_canonical_unknown() {
        assert_eq!(SimplifiedType::from_keyword("any"), Some(SimplifiedType::Unknown));
        assert_eq!(SimplifiedType::Unknown.as_keyword(), "unknown");
        assert_eq!(SimplifiedType::Unknown.aliases(), ["any"]);
        assert!(SimplifiedType::String.aliases().is_empty());
        for keyword in ["unknown", "any", "null", "alphanumeric", "shell"] {
            assert!(SimplifiedType::is_keyword(keyword), "{keyword}");
        }
    }

    #[test]
    fn alphanumeric_options_are_canonical_and_only_on_alphanumeric() {
        let mut atom = PropertyAtom::bare(SimplifiedType::Alphanumeric);
        assert_eq!(atom.alphanumeric_options(), Some(AlphanumericOptions::base()));
        atom.constraints.push(Constraint::Options(vec![
            AlphanumericOption::BlockLeadingDash,
            AlphanumericOption::AllowPeriods,
        ]));
        assert_eq!(
            atom.alphanumeric_options(),
            Some(AlphanumericOptions::base().with(AlphanumericOption::AllowPeriods))
        );
        assert_eq!(atom.constraints[0].keyword(), "block-leading-dash");
        assert_eq!(PropertyAtom::bare(SimplifiedType::String).alphanumeric_options(), None);
    }

    #[test]
    fn simplified_type_from_keyword_unknown() {
        assert_eq!(SimplifiedType::from_keyword("not-a-type"), None);
        // Case-sensitive: only lowercase keywords are accepted.
        assert_eq!(SimplifiedType::from_keyword("String"), None);
    }

    #[test]
    fn property_atom_bare_defaults_are_empty() {
        let atom = PropertyAtom::bare(SimplifiedType::String);
        assert_eq!(atom.ty, TypeExpr::Primitive(SimplifiedType::String));
        assert!(!atom.is_array);
        assert!(atom.constraints.is_empty());
        assert!(atom.array_constraints.is_empty());
        assert!(atom.description.is_none());
    }

    #[test]
    fn property_atom_bare_inline_object_defaults_are_empty() {
        let atom = PropertyAtom::bare_inline_object(SchemaShape::new());
        assert_eq!(atom.ty, TypeExpr::InlineObject(SchemaShape::new()));
        assert!(!atom.is_array);
        assert!(atom.constraints.is_empty());
        assert!(atom.array_constraints.is_empty());
        assert!(atom.description.is_none());
    }

    fn required(ty: SimplifiedType) -> PropertyAtom {
        let mut atom = PropertyAtom::bare(ty);
        atom.constraints.push(Constraint::Required);
        atom
    }

    #[test]
    fn required_marks_presence_independently_of_null_admission() {
        for ty in [SimplifiedType::Null, SimplifiedType::Unknown] {
            let def = PropertyDef::Single(required(ty));
            assert!(def.admits_null() && def.is_required(), "{ty:?}(required)");
            assert!(!PropertyDef::Single(PropertyAtom::bare(ty)).is_required(), "bare {ty:?}");
        }
        let nullable_union = PropertyDef::Union(vec![
            required(SimplifiedType::String),
            PropertyAtom::bare(SimplifiedType::Null),
        ]);
        assert!(nullable_union.admits_null() && nullable_union.is_required(), "hoisted from an arm");
        let mut postfixed = PropertyAtom::bare(SimplifiedType::Object);
        postfixed.ty = TypeExpr::Union(vec![
            required(SimplifiedType::String),
            PropertyAtom::bare(SimplifiedType::Unknown),
        ]);
        assert!(postfixed.admits_null() && postfixed.is_required(), "postfixed union with `unknown`");
        let unmarked = PropertyDef::Union(vec![
            PropertyAtom::bare(SimplifiedType::String),
            PropertyAtom::bare(SimplifiedType::Null),
        ]);
        assert!(!unmarked.is_required());

        // Item nullability and child nullability leave the container required.
        for ty in [SimplifiedType::Null, SimplifiedType::Unknown] {
            let mut list = PropertyAtom::bare(ty);
            list.is_array = true;
            list.array_constraints.push(Constraint::Required);
            assert!(PropertyDef::Single(list).is_required(), "{ty:?}[](required)");
        }
        let mut shape = SchemaShape::new();
        shape
            .properties
            .insert("child".into(), PropertyDef::Single(required(SimplifiedType::Null)));
        let mut parent = PropertyAtom::bare_inline_object(shape);
        parent.constraints.push(Constraint::Required);
        assert!(PropertyDef::Single(parent).is_required());

        // A concrete union and a concrete scalar can still become required.
        assert!(
            PropertyDef::Union(vec![
                required(SimplifiedType::String),
                PropertyAtom::bare(SimplifiedType::Number),
            ])
            .is_required()
        );
        assert!(PropertyDef::Single(required(SimplifiedType::String)).is_required());
    }

    #[test]
    fn property_semantics_include_value_and_array_constraints() {
        let mut value_required = PropertyAtom::bare(SimplifiedType::String);
        value_required.constraints.push(Constraint::Required);
        let mut array_default = PropertyAtom::bare(SimplifiedType::String);
        array_default.is_array = true;
        array_default
            .array_constraints
            .push(Constraint::Default(serde_json::json!([])));

        assert!(PropertyDef::Single(value_required.clone()).is_required());
        assert!(!PropertyDef::Single(value_required).has_default());
        assert!(!PropertyDef::Single(array_default.clone()).is_required());
        assert!(PropertyDef::Single(array_default.clone()).has_default());
        assert!(PropertyDef::Union(vec![
            PropertyAtom::bare(SimplifiedType::Number),
            array_default,
        ])
        .has_default());
    }

    #[test]
    fn schema_shape_default_is_empty() {
        let shape = SchemaShape::new();
        assert!(shape.properties.is_empty());
    }

    #[test]
    fn generated_keyword_is_canonical() {
        assert_eq!(Constraint::Generated.keyword(), "generated");
        assert_eq!(Constraint::Isolated.keyword(), "isolated");
    }

    #[test]
    fn literal_value_preserves_scalar_type() {
        // A string literal stays a JSON string, even a numberlike one.
        let mut atom = PropertyAtom::bare(SimplifiedType::Literal);
        atom.constraints
            .push(Constraint::LiteralValue(serde_json::Value::from("2")));
        assert_eq!(atom.literal_value(), Some(&serde_json::Value::from("2")));

        // A numeric literal stays a JSON number, a boolean a JSON boolean.
        let mut number = PropertyAtom::bare(SimplifiedType::Literal);
        number
            .constraints
            .push(Constraint::LiteralValue(serde_json::Value::from(2)));
        assert_eq!(number.literal_value(), Some(&serde_json::Value::from(2)));

        // A non-Literal atom never reports a literal value.
        assert!(PropertyAtom::bare(SimplifiedType::String).literal_value().is_none());
        // A Literal atom missing its required value is defensively `None`.
        assert!(PropertyAtom::bare(SimplifiedType::Literal).literal_value().is_none());
    }
}
