//! The shared declared-type layer: what a site knows about a binding before
//! any guard refines it, and the stable subjects guards can refine.

use std::borrow::Cow;
use std::sync::Arc;

use serde_json::{Map, Value};

use super::Shape;
use super::raw::RawDeclarations;
use crate::markdown::compose::context::context_variable_descriptors;
use crate::markdown::compose::expression::binding::{Availability, BindingView, LocalId, NULL_ROOT};
use crate::markdown::compose::expression::fm_namespace::literal_index_key;
use super::LexicalTypes;
use crate::markdown::compose::expression::{
    Expr, FmPath, LOCAL_ROOT, fm_namespace_path, reserved_root_descriptors,
};
use crate::markdown::schemas::catalog::GlobalCatalog;
use crate::markdown::schemas::{DocumentTemplate, EffectiveSchema, SiteSchema};
use simplified_schema::{DefinitionTable, PropertyAtom, PropertyDef, SchemaArm, SchemaShape, SchemaRoot, TypeExpr};

/// The declarations one owner's sites share: its schema projection, its
/// static frontmatter, and the host roots its expressions may read.
///
/// Built once per document or owner and borrowed by every
/// [`TypeScope`](super::TypeScope) of that owner, so no site rebuilds the
/// schema. [`Self::for_schema`] is the complete projection of an effective
/// schema: its authored SimplifiedSchema first, then each matching trigger's
/// shape (a later one wins a shared property), then the conservative
/// projection of the merged JSON Schema ([`RawDeclarations`]), which carries
/// the baseline and every raw JSON Schema layer.
#[derive(Debug, Clone, Copy)]
pub struct DeclaredTypes<'s> {
    schema: Option<&'s SchemaRoot>,
    trigger_shapes: &'s [Arc<SchemaShape>],
    /// The schema whose [`RawDeclarations`] are the lowest layer. Kept as
    /// the schema, not its projection, so a site that reads no declaration
    /// never projects the merged JSON Schema (the baseline alone is large).
    raw: Option<RawSource<'s>>,
    definitions: Option<&'s DefinitionTable>,
    frontmatter: Option<&'s Map<String, Value>>,
    host_roots: HostRoots<'s>,
    host_catalog: Option<&'s GlobalCatalog>,
    /// Observed values' shapes by top-level key (an editor's evaluation);
    /// each replaces the declaration's shape for its property.
    observed: Option<&'s std::collections::BTreeMap<String, Shape>>,
    /// Observed `load_data` calls' shapes by the call as written, without
    /// spans (an editor's evaluation); each replaces a matching call's
    /// provisional type wherever it is typed.
    observed_calls: Option<&'s [(simplified_schema::expression::ast::Expr, Shape)]>,
    /// Declaration facts of `load_data` calls of lists, supplied by a caller
    /// that already holds them; each types a matching uncontracted call.
    list_facts: Option<&'s crate::markdown::lists::ListFacts>,
    /// Classification-dependent declarations for passive lifecycle analysis.
    pub(super) event_types: Option<&'s crate::user_events::inspection::EventTypeCatalog>,
    /// The owner is an event template: `err` is its own record, and only
    /// `err.cause` reads `event_types`.
    pub(super) event_template: bool,
}

/// The schema a [`DeclaredTypes`] projects on first read.
#[derive(Clone, Copy)]
struct RawSource<'s>(&'s EffectiveSchema);

impl std::fmt::Debug for RawSource<'_> {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RawSource")
    }
}

#[derive(Debug, Clone, Copy)]
enum HostRoots<'s> {
    None,
    Names(&'s [&'s str]),
    Registered(&'s [std::borrow::Cow<'static, str>]),
    View(&'s BindingView),
}

/// A binding a guard can say something about, resolved through the binding
/// model: bare `x` and `fm.x` are the same [`BindingId::Document`] unless a
/// host global shadows bare `x`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Subject {
    binding: BindingId,
    path: Vec<Member>,
}

/// The root binding of a [`Subject`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum BindingId {
    /// A top-level document property, by key.
    Document(String),
    /// A reserved namespace (`ctx`, `env`).
    Namespace(String),
    /// A host-declared global (`seq`, `loop`, `err`, …).
    Global(String),
    /// A lexical local, by frame and slot rather than spelling, so `x` and
    /// `local.x` are one binding and equal spellings in two frames are not.
    Local(LocalId),
    /// The key listing bare `current` evaluates to, selected by a postfix
    /// member or bracket step (`current['claudine_pid']`,
    /// `(current).claudine_pid`). The evaluator reads such a step from the
    /// listing's `null` placeholders, never from the live member that the
    /// dotted path `current.claudine_pid` reads, so every path below it is
    /// `null`.
    CurrentListing,
}

/// One constant step below a [`BindingId`].
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Member {
    /// `.name` or `['name']`.
    Field(String),
    /// `[n]`; a negative index counts from the end.
    Index(i64),
}

impl Subject {
    pub(super) fn global_member(&self, prefix: &[Member], name: &str) -> Self {
        let mut path = prefix.to_vec();
        path.push(Member::Field(name.to_string()));
        Self { binding: self.binding.clone(), path }
    }

    /// This subject's binding at the first steps of its path, `path`.
    pub(super) fn global_path(&self, path: &[Member]) -> Self {
        Self { binding: self.binding.clone(), path: path.to_vec() }
    }

    /// A document property path, as a `set` destination names it: `a.b`
    /// is property `a`, member `b`.
    pub fn document_path(path: &str) -> Option<Self> {
        let mut segments = path.split('.');
        let key = segments.next().filter(|key| !key.is_empty())?;
        Some(Self {
            binding: BindingId::Document(key.to_string()),
            path: segments.map(|segment| Member::Field(segment.to_string())).collect(),
        })
    }

    /// The subject below local `id` at `prefix` (the member a destructured
    /// local names, or empty), below constant `rest` (`a.b`, or empty).
    pub(super) fn local(id: LocalId, prefix: &[Member], rest: &str) -> Self {
        Self {
            binding: BindingId::Local(id),
            path: prefix
                .iter()
                .cloned()
                .chain(
                    rest.split('.')
                        .filter(|segment| !segment.is_empty())
                        .map(|segment| Member::Field(segment.to_string())),
                )
                .collect(),
        }
    }

    pub fn binding(&self) -> &BindingId {
        &self.binding
    }

    pub fn path(&self) -> &[Member] {
        &self.path
    }

    /// This subject and each of its ancestors, longest first: `x.a.b`,
    /// `x.a`, `x`.
    pub fn ancestors_and_self(&self) -> impl Iterator<Item = Subject> + '_ {
        (0..=self.path.len()).rev().map(|length| Subject {
            binding: self.binding.clone(),
            path: self.path[..length].to_vec(),
        })
    }

    /// Whether a write to one of these subjects can change the other: the
    /// same binding, and one path a prefix of the other. An index step
    /// matches any member, since `x[-1]`, `x[2]`, and `x['2']` can name one
    /// element.
    pub(super) fn overlaps(&self, other: &Subject) -> bool {
        self.binding == other.binding
            && self.path.iter().zip(&other.path).all(|pair| match pair {
                (Member::Field(left), Member::Field(right)) => left == right,
                _ => true,
            })
    }
}

/// What the declared layer says about a [`Subject`].
#[derive(Debug, Clone, PartialEq)]
pub enum DeclaredType {
    /// A document property, or a constant path below one, with its projected
    /// type: optional where it or an object on its path may be absent.
    Property(PropertyDef),
    /// A top-level document property no layer declares.
    Undeclared,
    /// A document property or path whose type is `unknown`: the owner has no
    /// schema, a root-union arm leaves it undeclared, or the path leaves the
    /// declared shape (a dynamic key, an open object).
    NoProjection,
    /// A `ctx` member with a catalog descriptor.
    Context {
        /// Required, or defaulted to a non-null value.
        present: bool,
    },
    /// Any other reserved-namespace path.
    Namespace,
    /// A host global, with its static availability.
    Host(Availability),
}

/// How a variable path classifies under the owner's binding model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum VariableClass<'p> {
    /// A document property: bare `key.rest` or `fm.key.rest`.
    Document { key: &'p str, rest: &'p str },
    /// Bare `fm`, the whole frontmatter.
    WholeFrontmatter,
    /// A reserved namespace root other than `fm`.
    Namespace { root: &'p str, rest: &'p str },
    /// A host global root.
    Host { root: &'p str, rest: &'p str },
    /// The reserved `local` root: `local.<name>.<rest>`. `name` is empty for
    /// bare `local`, which names no binding. Bare locals (`x`) classify as
    /// `Document`; only a [`TypeScope`](super::TypeScope)'s lexical layers
    /// can tell them apart, because `DeclaredTypes` owns no locals.
    Local { name: &'p str, rest: &'p str },
}

/// A top-level declaration lookup.
// A short-lived lookup result, matched at once; boxing `Found` would add an
// allocation per lookup to save stack space no caller keeps.
#[allow(clippy::large_enum_variant)]
pub(crate) enum Declaration<'s> {
    /// The projected definition; owned when root-union arms or layers were
    /// folded into it.
    Found(Cow<'s, PropertyDef>),
    Undeclared,
    /// Declared, but its type is `unknown` (or the owner has no schema).
    NoProjection,
}

impl<'s> DeclaredTypes<'s> {
    /// The declared layer of an owner whose only layer is `schema`, with no
    /// static frontmatter and no host roots. [`Self::for_schema`] is the
    /// complete projection of an effective schema.
    pub const fn new(schema: Option<&'s SchemaRoot>) -> Self {
        Self {
            schema,
            trigger_shapes: &[],
            raw: None,
            definitions: None,
            frontmatter: None,
            host_roots: HostRoots::None,
            host_catalog: None,
            observed: None,
            observed_calls: None,
            list_facts: None,
            event_types: None,
            event_template: false,
        }
    }

    /// Types each property in `observed` by the shape of its observed value
    /// ([`Shape::observed`]) instead of its declaration's shape; the
    /// declared type itself stays what the schema says.
    pub fn with_observed(mut self, observed: &'s std::collections::BTreeMap<String, Shape>) -> Self {
        self.observed = Some(observed);
        self
    }

    /// Types each `load_data` call written as one of `calls` (compared
    /// without spans) by its observed values' shape instead of the call's
    /// provisional type.
    pub fn with_observed_calls(mut self, calls: &'s [(simplified_schema::expression::ast::Expr, Shape)]) -> Self {
        self.observed_calls = Some(calls);
        self
    }

    /// The observed shape of a `load_data` call written as `call`, when
    /// [`Self::with_observed_calls`] supplied one.
    pub(crate) fn observed_call(&self, call: &simplified_schema::expression::SpannedExpr) -> Option<&'s Shape> {
        let calls = self.observed_calls.filter(|calls| !calls.is_empty())?;
        let erased = call.erase();
        calls.iter().find(|(known, _)| *known == erased).map(|(_, shape)| shape)
    }

    /// Enable classification-dependent typing for lifecycle event members.
    pub fn with_event_types(mut self, catalog: &'s crate::user_events::inspection::EventTypeCatalog) -> Self {
        self.event_types = Some(catalog);
        self
    }

    /// Types `err.cause` in an event template, whose schema declares `err` as
    /// its own record, by the code a guard proves the cause to have.
    pub fn with_template_causes(mut self, catalog: &'s crate::user_events::inspection::EventTypeCatalog) -> Self {
        self.event_types = Some(catalog);
        self.event_template = true;
        self
    }

    /// Types each uncontracted (`as` omitted or a literal `null`)
    /// `load_data` call written as one of `facts`' calls by the rows its
    /// list declaration describes ([`crate::markdown::lists::shape`]). The
    /// facts are read as supplied: nothing is opened to check them.
    pub fn with_list_facts(mut self, facts: &'s crate::markdown::lists::ListFacts) -> Self {
        self.list_facts = Some(facts);
        self
    }

    /// The declaration facts of a `load_data` call written as `call`, when
    /// [`Self::with_list_facts`] supplied them.
    pub(crate) fn list_fact(&self, call: &simplified_schema::expression::SpannedExpr) -> Option<&'s Shape> {
        let facts = self.list_facts.filter(|facts| !facts.is_empty())?;
        facts.get(&call.erase())
    }

    /// The declared layer of every layer of `schema`, after resolution and
    /// merging: the authored SchemaRoot, the matching trigger shapes,
    /// and the merged JSON Schema's [`RawDeclarations`], with recursive
    /// references resolving in [`EffectiveSchema::layered_definitions`].
    /// `None` is an owner with no schema.
    pub fn for_schema(schema: Option<&'s EffectiveSchema>) -> Self {
        let Some(schema) = schema else {
            return Self::new(None);
        };
        Self {
            trigger_shapes: schema.trigger_shapes(),
            raw: Some(RawSource(schema)),
            definitions: Some(schema.layered_definitions()),
            ..Self::new(schema.simplified.as_ref())
        }
    }

    /// The declared layer of an expression site typed by `schema`
    /// ([`DarkmatterSchemas::site_schema_for`](crate::markdown::schemas::DarkmatterSchemas::site_schema_for)):
    /// [`Self::for_schema`] of a resolved schema, or the document template
    /// alone while slots are pending. A template has no trigger or baseline
    /// layer, so a property only those layers declare is undeclared there and
    /// its type is unknown; a constraint waiting on a slot is unknown, never
    /// the literals written beside it.
    pub fn for_site(schema: &'s SiteSchema) -> Self {
        match schema {
            SiteSchema::Effective(effective) => Self::for_schema(effective.as_ref()),
            SiteSchema::Template { template, .. } => Self::for_template(template.as_ref()),
        }
    }

    /// The declared layer of a pending document template alone (the
    /// template arm of [`Self::for_site`]), for a holder that keeps the
    /// template without its [`SiteSchema`]; `None` is an owner with no
    /// schema.
    pub fn for_template(template: Option<&'s DocumentTemplate>) -> Self {
        match template {
            Some(template) => Self::new(Some(&template.root)).with_definitions(&template.definitions),
            None => Self::new(None),
        }
    }

    /// Adds the table the projection's recursive references point into.
    /// Without it a recursive-typed property keeps its named reference, but
    /// the call check cannot see through it, so every call it reaches is
    /// category 4.
    pub fn with_definitions(mut self, definitions: &'s DefinitionTable) -> Self {
        self.definitions = Some(definitions);
        self
    }

    /// The table recursive references in the projection resolve in; empty
    /// when none was added.
    pub fn definitions(&self) -> &'s DefinitionTable {
        self.definitions.unwrap_or(&NO_DEFINITIONS)
    }

    /// Adds the owner's static frontmatter: a concrete scalar there is
    /// present until a write invalidates it.
    pub fn with_static_frontmatter(mut self, frontmatter: &'s Value) -> Self {
        self.frontmatter = frontmatter.as_object();
        self
    }

    /// Names the host roots the owner's expressions read, without
    /// availability (every one is available).
    pub fn with_host_globals(mut self, roots: &'s [&'s str]) -> Self {
        self.host_roots = HostRoots::Names(roots);
        self
    }

    /// [`Self::with_host_globals`] over an event registry's
    /// [host globals](crate::lifecycle::registry::EventRegistry::host_globals).
    pub(crate) fn with_registered_host_globals(mut self, roots: &'s [std::borrow::Cow<'static, str>]) -> Self {
        self.host_roots = HostRoots::Registered(roots);
        self
    }

    /// Uses `view`'s declared globals and their availability as host roots.
    pub fn with_binding_view(mut self, view: &'s BindingView) -> Self {
        self.host_roots = HostRoots::View(view);
        self
    }

    /// The host binding view, when the declared owner supplied one.
    pub fn binding_view(&self) -> Option<&BindingView> {
        match self.host_roots {
            HostRoots::View(view) => Some(view),
            _ => None,
        }
    }

    /// Types the host's globals by `catalog`, the host catalog its event
    /// registry carries. A host global the catalog does not declare is
    /// typed by Darkmatter's catalog (`err`, `timing`), else `unknown`.
    /// Typing a root does not declare it: only the host roots do.
    pub fn with_global_catalog(mut self, catalog: &'s GlobalCatalog) -> Self {
        self.host_catalog = Some(catalog);
        self
    }

    /// The stable subject `expr` reads: a variable, or constant member and
    /// index steps on one. A function result, a computed index, bare `fm`,
    /// and the `null` spelling have none. A `current` path has a subject so
    /// it is typed, but no guard refines it ([`is_current`]).
    pub fn subject(&self, expr: &Expr) -> Option<Subject> {
        self.subject_in(expr, None)
    }

    /// [`Self::subject`] with lexical locals: a bare name or `local.<name>`
    /// that `lexical` binds is a [`BindingId::Local`] subject, so `x` and
    /// `local.x` are one subject while `fm.x` stays a document subject.
    /// `local.<name>` with no such local has no subject.
    pub(crate) fn subject_in(&self, expr: &Expr, lexical: Option<&LexicalTypes>) -> Option<Subject> {
        match expr {
            Expr::Paren(inner) => self.subject_in(inner, lexical),
            Expr::Variable(path) => self.variable_subject_in(path, lexical),
            Expr::MemberAccess { base, name } => {
                let mut subject = listing_step(self.subject_in(base, lexical)?);
                subject.path.extend(name.split('.').map(|segment| Member::Field(segment.to_string())));
                Some(subject)
            }
            Expr::Index { base, index } => {
                if let Some(key) = literal_index_key(base, index) {
                    return Some(Subject {
                        binding: BindingId::Document(key.to_string()),
                        path: Vec::new(),
                    });
                }
                let mut subject = listing_step(self.subject_in(base, lexical)?);
                subject.path.push(constant_member(index)?);
                Some(subject)
            }
            _ => None,
        }
    }

    /// The subject of the variable read `path`; see [`Self::subject`].
    pub(crate) fn variable_subject(&self, path: &str) -> Option<Subject> {
        self.variable_subject_in(path, None)
    }

    /// [`Self::variable_subject`] resolving locals through `lexical`.
    pub(crate) fn variable_subject_in(&self, path: &str, lexical: Option<&LexicalTypes>) -> Option<Subject> {
        if path == NULL_ROOT {
            return None;
        }
        let class = self.classify_variable(path);
        if let Some(lexical) = lexical {
            match class {
                VariableClass::Local { name, rest } => {
                    return lexical.subject(name, rest);
                }
                VariableClass::Document { key, rest }
                    if !crate::markdown::compose::expression::fm_namespace::is_fm_namespace(path) =>
                {
                    if let Some(subject) = lexical.subject(key, rest) {
                        return Some(subject);
                    }
                }
                _ => {}
            }
        }
        let (binding, rest) = match class {
            VariableClass::Document { key, rest } => (BindingId::Document(key.to_string()), rest),
            VariableClass::Namespace { root, rest } => (BindingId::Namespace(root.to_string()), rest),
            VariableClass::Host { root, rest } => (BindingId::Global(root.to_string()), rest),
            _ => return None,
        };
        let path = rest
            .split('.')
            .filter(|segment| !segment.is_empty())
            .map(|segment| Member::Field(segment.to_string()))
            .collect();
        Some(Subject { binding, path })
    }

    /// Classifies `path` through the reserved namespaces, then the host
    /// roots, then document properties, as the evaluator resolves it.
    pub(crate) fn classify_variable<'p>(&self, path: &'p str) -> VariableClass<'p> {
        match fm_namespace_path(path) {
            Some(FmPath::Whole) => return VariableClass::WholeFrontmatter,
            Some(FmPath::Member(member)) => {
                let (key, rest) = split_root(member);
                return VariableClass::Document { key, rest };
            }
            None => {}
        }
        let (root, rest) = split_root(path);
        if root == LOCAL_ROOT {
            let (name, rest) = split_root(rest);
            VariableClass::Local { name, rest }
        } else if reserved_root_descriptors().iter().any(|descriptor| descriptor.name == root) {
            VariableClass::Namespace { root, rest }
        } else if self.host_availability(root).is_some() {
            VariableClass::Host { root, rest }
        } else {
            VariableClass::Document { key: root, rest }
        }
    }

    /// A top-level property's declaration, from the highest layer that
    /// declares it.
    ///
    /// A root-union document schema folds every arm (`root-level unions` in
    /// the declarations design): an arm that declares the property gives its
    /// type with that arm's optionality, an arm that does not gives the type
    /// a lower layer declares, else `unknown`, and the arms fold with
    /// [`Shape::union`]. An `unknown` result is [`Declaration::NoProjection`].
    pub(crate) fn declaration(&self, key: &str) -> Declaration<'s> {
        match self.schema {
            Some(SchemaRoot::Single(shape)) => {
                if let Some(def) = shape.properties.get(key) {
                    return Declaration::Found(Cow::Borrowed(def));
                }
            }
            Some(SchemaRoot::Union(arms)) => {
                if let Some(folded) = self.root_union_declaration(arms, key) {
                    return folded;
                }
            }
            None => {}
        }
        match self.lower_declaration(key) {
            Some(Some(def)) => Declaration::Found(Cow::Borrowed(def)),
            Some(None) => Declaration::NoProjection,
            None if self.schema.is_none() && self.trigger_shapes.is_empty() && self.raw.is_none() => {
                Declaration::NoProjection
            }
            None => Declaration::Undeclared,
        }
    }

    /// The fold of `arms` for `key`; `None` when no arm declares it.
    fn root_union_declaration(&self, arms: &'s [SchemaArm], key: &str) -> Option<Declaration<'s>> {
        let declared: Vec<Option<&'s PropertyDef>> = arms
            .iter()
            .map(|arm| match arm {
                SchemaArm::Inline(shape) => shape.properties.get(key),
                SchemaArm::FileRef(_) => None,
            })
            .collect();
        if declared.iter().all(Option::is_none) {
            return None;
        }
        // Arms that agree exactly keep the authored definition, constraints
        // and markers included.
        if let Some(Some(first)) = declared.first()
            && declared.iter().all(|def| *def == Some(*first))
        {
            return Some(Declaration::Found(Cow::Borrowed(*first)));
        }
        let lower = self.lower_declaration(key);
        let mut folded: Option<Shape> = None;
        for def in declared {
            let arm = match def.or(lower.flatten()) {
                Some(def) => Shape::from_definition(def),
                None => Shape::Unknown { non_null: false },
            };
            folded = Some(folded.map_or_else(|| arm.clone(), |folded| folded.union(&arm)));
        }
        Some(match folded.as_ref().and_then(Shape::to_definition) {
            Some(def) => Declaration::Found(Cow::Owned(def)),
            None => Declaration::NoProjection,
        })
    }

    /// The merged JSON Schema's projection, made on first read.
    fn raw_declarations(&self) -> Option<&'s RawDeclarations> {
        self.raw.map(|RawSource(schema)| schema.raw_declarations())
    }

    /// The declaration of `key` below the authored schema: the last trigger
    /// shape that declares it, else the merged JSON Schema's projection.
    /// `Some(None)` is a raw declaration whose type is `unknown`.
    fn lower_declaration(&self, key: &str) -> Option<Option<&'s PropertyDef>> {
        if let Some(def) = self.trigger_shapes.iter().rev().find_map(|shape| shape.properties.get(key)) {
            return Some(Some(def));
        }
        self.raw_declarations().and_then(|raw| raw.get(key))
    }

    /// The design-time type of every top-level property the projection
    /// declares, keyed by name: the variable-type projection the design-time
    /// call check reads (through [`TypeScope`](super::TypeScope), so guards
    /// refine it).
    ///
    /// A property declared `A(required)` is `A`, constraints kept; an optional
    /// one adds `null` by the shared presence rule. A root union folds its
    /// arms ([`Self::declaration`]). A recursive-typed property is its named
    /// reference, never an expansion, so the projection is finite; a consumer
    /// sees through it with [`Self::definitions`]. A name absent from the map
    /// is `unknown`: undeclared, or declared with a type that folds to
    /// `unknown`. Passive: no file, no value, no expression.
    pub fn top_level_types(&self) -> std::collections::BTreeMap<String, Shape> {
        let mut names: Vec<&str> = Vec::new();
        match self.schema {
            None => {}
            Some(SchemaRoot::Single(shape)) => names.extend(shape.properties.keys().map(String::as_str)),
            Some(SchemaRoot::Union(arms)) => {
                for arm in arms {
                    if let SchemaArm::Inline(shape) = arm {
                        names.extend(shape.properties.keys().map(String::as_str));
                    }
                }
            }
        }
        for shape in self.trigger_shapes {
            names.extend(shape.properties.keys().map(String::as_str));
        }
        if let Some(raw) = self.raw_declarations() {
            names.extend(raw.names());
        }
        let mut types = std::collections::BTreeMap::new();
        for name in names {
            if types.contains_key(name) {
                continue;
            }
            if let Declaration::Found(def) = self.declaration(name) {
                types.insert(name.to_string(), Shape::from_definition(&def));
            }
        }
        types
    }

    /// The declared type of `subject`.
    pub fn declared(&self, subject: &Subject) -> DeclaredType {
        self.projected(subject).0
    }

    /// The declared type of `subject` with the shape the declaration
    /// projects to.
    ///
    /// A constant path walks the declared shape one segment at a time
    /// ([`member_shape`]), opening a recursive reference only at the segment
    /// that crosses it. A reserved namespace and a host global are typed by
    /// their catalog declaration: a `ctx` member keeps its descriptor's
    /// presence, an available global's root is present, and an unavailable
    /// global has no type.
    pub(super) fn projected(&self, subject: &Subject) -> (DeclaredType, Shape) {
        let unknown = Shape::Unknown { non_null: false };
        match &subject.binding {
            BindingId::Document(key) if self.observed.is_some_and(|observed| observed.contains_key(key)) => {
                let observed = self.observed.and_then(|observed| observed.get(key)).cloned().unwrap_or(unknown);
                let shape = walk(observed, &subject.path, self.definitions());
                let declared = match self.declaration(key) {
                    Declaration::Undeclared if subject.path.is_empty() => DeclaredType::Undeclared,
                    Declaration::Found(def) if subject.path.is_empty() => DeclaredType::Property(def.into_owned()),
                    _ => shape.to_definition().map_or(DeclaredType::NoProjection, DeclaredType::Property),
                };
                (declared, shape)
            }
            BindingId::Document(key) => {
                let def = match self.declaration(key) {
                    Declaration::Found(def) => def,
                    Declaration::Undeclared => return (DeclaredType::Undeclared, unknown),
                    Declaration::NoProjection => return (DeclaredType::NoProjection, unknown),
                };
                if subject.path.is_empty() {
                    let shape = Shape::from_definition(&def);
                    return (DeclaredType::Property(def.into_owned()), shape);
                }
                let shape = walk(Shape::from_definition(&def), &subject.path, self.definitions());
                match shape.to_definition() {
                    Some(def) => (DeclaredType::Property(def), shape),
                    None => (DeclaredType::NoProjection, shape),
                }
            }
            BindingId::Namespace(root) if root == CURRENT_ROOT => (DeclaredType::Namespace, self.current_shape(&subject.path)),
            BindingId::CurrentListing => (DeclaredType::Namespace, Shape::of_literal(&Value::Null)),
            BindingId::Namespace(root) => {
                let catalog = GlobalCatalog::darkmatter().global(root);
                let typed = |path: &[Member]| match catalog {
                    Some(global) => walk(
                        Shape::of_type(global.definition()).without_null(),
                        path,
                        global.definitions(),
                    ),
                    None => Shape::Unknown { non_null: false },
                };
                match subject.path.as_slice() {
                    [Member::Field(name)] if root == CONTEXT_ROOT => {
                        match context_variable_descriptors().iter().find(|descriptor| descriptor.name == name) {
                            Some(descriptor) => {
                                let present = descriptor.required
                                    || descriptor.default.as_ref().is_some_and(|value| !value.is_null());
                                let shape = typed(&subject.path);
                                let shape = if present { shape.without_null() } else { shape };
                                (DeclaredType::Context { present }, shape)
                            }
                            None => (DeclaredType::Namespace, typed(&subject.path)),
                        }
                    }
                    path => (DeclaredType::Namespace, typed(path)),
                }
            }
            // A local's type lives in the `TypeScope`'s lexical layers, which
            // `DeclaredTypes` does not own; `TypeScope::type_of` answers it.
            BindingId::Local(_) => (DeclaredType::NoProjection, unknown),
            BindingId::Global(root) => {
                let availability = self.host_availability(root).cloned().unwrap_or(Availability::Available);
                let declaration = self
                    .host_catalog
                    .and_then(|catalog| catalog.global(root))
                    .or_else(|| GlobalCatalog::darkmatter().global(root));
                let shape = match (&availability, declaration) {
                    (Availability::Unavailable(_), _) | (_, None) => unknown,
                    (availability, Some(global)) => {
                        let base = Shape::of_type(global.definition());
                        let base = match availability {
                            Availability::Available => base.without_null(),
                            _ => base.union(&Shape::of_literal(&Value::Null)),
                        };
                        walk(base, &subject.path, global.definitions())
                    }
                };
                (DeclaredType::Host(availability), shape)
            }
        }
    }

    /// The type of the `current` path `path` under the host catalog: a member
    /// the built-in shape or the host's extension declares is typed by its own
    /// declaration and table; bare `current` (an object of member names) is
    /// a present `unknown`; any other path is `unknown`.
    fn current_shape(&self, path: &[Member]) -> Shape {
        let catalog = self.host_catalog.unwrap_or_else(|| GlobalCatalog::darkmatter());
        let Some((Member::Field(name), rest)) = path.split_first() else {
            return Shape::Unknown { non_null: path.is_empty() };
        };
        match catalog.current_member(name) {
            Some(member) => walk(Shape::from_definition(member.definition), rest, member.definitions),
            None => Shape::Unknown { non_null: false },
        }
    }

    /// The host catalog whose extension of `current` this layer types, when
    /// one was given ([`Self::with_global_catalog`]).
    pub fn global_catalog(&self) -> Option<&'s GlobalCatalog> {
        self.host_catalog
    }

    /// Whether the static frontmatter holds a concrete scalar at `subject`.
    pub(super) fn has_static_scalar(&self, subject: &Subject) -> bool {
        let BindingId::Document(key) = &subject.binding else {
            return false;
        };
        subject.path.is_empty()
            && self
                .frontmatter
                .and_then(|frontmatter| frontmatter.get(key))
                .is_some_and(|value| matches!(value, Value::Bool(_) | Value::Number(_) | Value::String(_)))
    }

    fn host_availability(&self, root: &str) -> Option<&'s Availability> {
        match self.host_roots {
            HostRoots::None => None,
            HostRoots::Names(names) => names.contains(&root).then_some(&AVAILABLE),
            HostRoots::Registered(names) => names.iter().any(|name| name == root).then_some(&AVAILABLE),
            HostRoots::View(view) => view.global(root).map(|declaration| declaration.availability()),
        }
    }
}

/// `shape` after each constant step of `path`.
pub(super) fn walk(shape: Shape, path: &[Member], definitions: &DefinitionTable) -> Shape {
    path.iter().fold(shape, |shape, member| member_shape(&shape, member, definitions))
}

/// Whether a value of `shape` is known to declare the member `name`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MemberDeclaration {
    /// At least one non-null alternative declares it, and every one is a
    /// closed object.
    Declared,
    /// Every non-null alternative is a closed object, and none declares it.
    Undeclared,
    /// No non-null alternative, or one that is not a closed object: an
    /// unknown, open, pattern-key, array, scalar, or unresolved type.
    Unknown,
}

/// The declaration verdict for the member `name` on a value of `shape`.
///
/// `null` alternatives are ignored, so a null-only shape is
/// [`MemberDeclaration::Unknown`]. A recursive reference opens its
/// definition's body through the same alias budget [`member_shape`] uses; a
/// missing definition, an exhausted budget, or an unresolved import is
/// unknown. An optional member is declared.
pub(crate) fn declares_member(shape: &Shape, name: &str, definitions: &DefinitionTable) -> MemberDeclaration {
    let Shape::Arms { arms, .. } = shape else {
        return MemberDeclaration::Unknown;
    };
    arms_declare(arms, name, definitions, definitions.len())
}

fn arms_declare(arms: &[PropertyAtom], name: &str, definitions: &DefinitionTable, aliases: usize) -> MemberDeclaration {
    if arms.is_empty() {
        return MemberDeclaration::Unknown;
    }
    let mut declared = false;
    for arm in arms {
        match arm_declares(arm, name, definitions, aliases) {
            MemberDeclaration::Unknown => return MemberDeclaration::Unknown,
            MemberDeclaration::Declared => declared = true,
            MemberDeclaration::Undeclared => {}
        }
    }
    if declared { MemberDeclaration::Declared } else { MemberDeclaration::Undeclared }
}

fn arm_declares(atom: &PropertyAtom, name: &str, definitions: &DefinitionTable, aliases: usize) -> MemberDeclaration {
    if atom.is_array {
        return MemberDeclaration::Unknown;
    }
    match &atom.ty {
        TypeExpr::InlineObject(shape) if shape.pattern_keys.is_empty() => {
            if shape.properties.contains_key(name) {
                MemberDeclaration::Declared
            } else {
                MemberDeclaration::Undeclared
            }
        }
        TypeExpr::Ref(key) if aliases > 0 => match definitions.get(key).map(|definition| Shape::of_type(&definition.body)) {
            Some(Shape::Arms { arms, .. }) => arms_declare(&arms, name, definitions, aliases - 1),
            _ => MemberDeclaration::Unknown,
        },
        _ => MemberDeclaration::Unknown,
    }
}

/// The type of `member` read from a value of `shape`: the union over its
/// alternatives, with `null` when the value itself may be `null` (a read
/// below `null` is `null`). An alternative the step cannot follow — an
/// undeclared or dynamic member, an open object, a scalar — contributes
/// `unknown`, which absorbs the rest.
pub(crate) fn member_shape(shape: &Shape, member: &Member, definitions: &DefinitionTable) -> Shape {
    let Shape::Arms { arms, nullable } = shape else {
        return Shape::Unknown { non_null: false };
    };
    let mut result = Shape::Arms { arms: Vec::new(), nullable: *nullable };
    for arm in arms {
        result = result.union(&arm_member(arm, member, definitions, definitions.len()));
    }
    result
}

/// [`member_shape`] for one alternative. A recursive reference opens its
/// definition's body for this one step; `aliases` bounds a chain of bodies
/// that are themselves references.
fn arm_member(atom: &PropertyAtom, member: &Member, definitions: &DefinitionTable, aliases: usize) -> Shape {
    let unknown = Shape::Unknown { non_null: false };
    if atom.is_array {
        return match member {
            Member::Index(_) => item_shape(atom).union(&Shape::of_literal(&Value::Null)),
            Member::Field(_) => unknown,
        };
    }
    match (&atom.ty, member) {
        (TypeExpr::InlineObject(shape), Member::Field(name)) => {
            shape.properties.get(name).map_or(unknown, Shape::from_definition)
        }
        (TypeExpr::Tuple(tuple), Member::Index(index)) => {
            let Ok(position) = usize::try_from(*index) else {
                return unknown;
            };
            match (tuple.elements.get(position), &tuple.spread) {
                (Some(element), _) if !element.optional => Shape::of_type(&element.def),
                (Some(element), _) => Shape::of_type(&element.def).union(&Shape::of_literal(&Value::Null)),
                (None, Some(spread)) => item_shape(spread).union(&Shape::of_literal(&Value::Null)),
                (None, None) => Shape::of_literal(&Value::Null),
            }
        }
        (TypeExpr::Ref(key), _) if aliases > 0 => match definitions.get(key) {
            Some(definition) => {
                let Shape::Arms { arms, nullable } = Shape::of_type(&definition.body) else {
                    return unknown;
                };
                let mut result = Shape::Arms { arms: Vec::new(), nullable };
                for arm in &arms {
                    result = result.union(&arm_member(arm, member, definitions, aliases - 1));
                }
                result
            }
            None => unknown,
        },
        _ => unknown,
    }
}

/// What spreading a value of one non-null alternative writes into an
/// object literal.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SpreadFields {
    /// Each declared key, the type of its value when written, and whether
    /// every value of the alternative writes it.
    pub(crate) fields: Vec<(String, Shape, bool)>,
    /// Whether the alternative may write keys it does not declare: an open
    /// or pattern-key object, a bare `object`, or a type that is not known
    /// to be closed.
    pub(crate) open: bool,
}

impl SpreadFields {
    fn opaque() -> Self {
        Self { fields: Vec::new(), open: true }
    }
}

/// What a spread of each non-null alternative of `shape` writes, or for an
/// alternative that is not an object (spreading it fails) the JSON type it
/// has instead (`number`, `array`, …). `None` for an unknown shape. A
/// recursive reference opens its definition through the same alias budget
/// [`member_shape`] uses; one that cannot be opened is
/// [`SpreadFields::open`] with no known keys.
pub(crate) fn spread_fields(shape: &Shape, definitions: &DefinitionTable) -> Option<Vec<Result<SpreadFields, &'static str>>> {
    let Shape::Arms { arms, .. } = shape else {
        return None;
    };
    let mut found = Vec::new();
    for arm in arms {
        arm_spread_fields(arm, definitions, definitions.len(), &mut found);
    }
    Some(found)
}

fn arm_spread_fields(
    atom: &PropertyAtom,
    definitions: &DefinitionTable,
    aliases: usize,
    found: &mut Vec<Result<SpreadFields, &'static str>>,
) {
    use simplified_schema::simplified::narrowing::{Family, families};
    if atom.is_array || matches!(atom.ty, TypeExpr::Tuple(_)) {
        found.push(Err("array"));
        return;
    }
    match &atom.ty {
        TypeExpr::InlineObject(shape) => found.push(Ok(SpreadFields {
            fields: shape
                .properties
                .iter()
                .map(|(name, def)| (name.clone(), Shape::of_type(def), def.is_required()))
                .collect(),
            open: !shape.pattern_keys.is_empty(),
        })),
        TypeExpr::Ref(key) => match definitions.get(key).map(|definition| Shape::of_type(&definition.body)) {
            Some(Shape::Arms { arms, .. }) if aliases > 0 => {
                for arm in &arms {
                    arm_spread_fields(arm, definitions, aliases - 1, found);
                }
            }
            _ => found.push(Ok(SpreadFields::opaque())),
        },
        _ => match families(atom) {
            [Family::String] => found.push(Err("string")),
            [Family::Number] => found.push(Err("number")),
            [Family::Boolean] => found.push(Err("boolean")),
            [Family::Array] => found.push(Err("array")),
            _ => found.push(Ok(SpreadFields::opaque())),
        },
    }
}

/// The JSON types of `shape`'s alternatives, in order and distinct, when
/// spreading a value of it always fails: the shape is known, excludes
/// `null`, and none of its alternatives is an object.
pub(crate) fn spread_always_fails(shape: &Shape, definitions: &DefinitionTable) -> Option<Vec<&'static str>> {
    if shape.admits_null() {
        return None;
    }
    let arms = spread_fields(shape, definitions)?;
    let mut types: Vec<&'static str> = Vec::new();
    for arm in arms {
        let found = arm.err()?;
        if !types.contains(&found) {
            types.push(found);
        }
    }
    (!types.is_empty()).then_some(types)
}

/// The values of one item of the array alternative `atom`.
pub(super) fn item_shape(atom: &PropertyAtom) -> Shape {
    let mut item = atom.clone();
    item.is_array = false;
    item.array_constraints.clear();
    match item.ty {
        TypeExpr::Union(arms) => Shape::of_type(&PropertyDef::Union(arms)),
        _ => Shape::of_type(&PropertyDef::Single(item)),
    }
}

const CONTEXT_ROOT: &str = "ctx";

static NO_DEFINITIONS: std::sync::LazyLock<DefinitionTable> = std::sync::LazyLock::new(DefinitionTable::default);

static AVAILABLE: Availability = Availability::Available;

/// `current` refreshes between expressions, so a fact about it would not
/// survive to the guarded site.
const CURRENT_ROOT: &str = "current";

/// Whether `subject` reads the lazily refreshed `current` root, which no
/// guard refines.
pub(super) fn is_current(subject: &Subject) -> bool {
    matches!(&subject.binding, BindingId::Namespace(root) if root == CURRENT_ROOT)
        || matches!(subject.binding, BindingId::CurrentListing)
}

/// `subject` as the base of one more member or index step: a step on bare
/// `current` selects from its key listing ([`BindingId::CurrentListing`]),
/// as the evaluator does; only the dotted variable path reads a live member.
fn listing_step(subject: Subject) -> Subject {
    if subject.path.is_empty() && matches!(&subject.binding, BindingId::Namespace(root) if root == CURRENT_ROOT) {
        Subject {
            binding: BindingId::CurrentListing,
            path: Vec::new(),
        }
    } else {
        subject
    }
}

fn split_root(path: &str) -> (&str, &str) {
    path.split_once('.').unwrap_or((path, ""))
}

/// A constant index step: a string key, or an integral number.
fn constant_member(index: &Expr) -> Option<Member> {
    match index {
        Expr::Paren(inner) => constant_member(inner),
        Expr::StringLiteral(key) => Some(Member::Field(key.clone())),
        Expr::NumberLiteral(number) => index_literal(*number).map(Member::Index),
        Expr::UnaryMinus(inner) => match inner.as_ref() {
            Expr::NumberLiteral(number) => index_literal(-*number).map(Member::Index),
            _ => None,
        },
        _ => None,
    }
}

/// A whole literal within `i64`, never saturated: a larger index is not a
/// constant step the analysis can follow.
fn index_literal(number: f64) -> Option<i64> {
    const LIMIT: f64 = 9_223_372_036_854_775_808.0; // 2^63
    (number.fract() == 0.0 && (-LIMIT..LIMIT).contains(&number)).then_some(number as i64)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::expression::parse;
    use crate::markdown::schemas::DarkmatterSchemas;
    use crate::markdown::{Markdown, compose::ComposeSource};

    /// A reference whose definition is present is still unknown once the
    /// alias budget is spent: only a cycle of aliases could spend it.
    #[test]
    fn an_exhausted_alias_budget_is_unknown() {
        let dir = tempfile::TempDir::new().unwrap();
        std::fs::write(
            dir.path().join("types.yaml"),
            "kind: schema\ntypes:\n    node:\n        label: string(required)\n        children: node[](required)\n",
        )
        .unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, "---\n$schema:\n  tree: node(required)@./types.yaml\n---\nBody\n").unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path()).with_repository_root(dir.path());
        let markdown = Markdown::try_from(path.as_path()).unwrap().with_source(ComposeSource::File(path.clone()));
        let effective = DarkmatterSchemas::new(context).effective_for(&markdown).unwrap().expect("a schema");
        let declared = DeclaredTypes::for_schema(Some(&effective));
        let site = super::super::TypeScope::unguarded(&declared);
        let Shape::Arms { arms, .. } = site.type_of_expr(&parse("tree.children[0]").unwrap()).unwrap().shape().clone() else {
            panic!("a typed item");
        };
        let definitions = site.definitions();
        assert!(matches!(arms[0].ty, TypeExpr::Ref(_)));
        assert_eq!(arm_declares(&arms[0], "label", definitions, definitions.len()), MemberDeclaration::Declared);
        assert_eq!(arm_declares(&arms[0], "label", definitions, 0), MemberDeclaration::Unknown);
    }
}
