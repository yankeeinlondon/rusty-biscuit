//! Global catalogs: the one declaration of each global's shape.
//!
//! A catalog is a YAML document with `kind: schema`, an optional
//! `description`, and a `$schema` mapping from each global's name to its type,
//! usually a named import from a types-only partial:
//!
//! ```yaml
//! kind: schema
//! description: the globals of a host
//! $schema:
//!     fm: fm@./partials/fm.yaml -> the frontmatter
//!     env: object -> environment variables
//! ```
//!
//! Darkmatter's own globals are declared in another format: one
//! `kind: namespace-schema` file per global, in `darkmatter/registration/`
//! ([`super::builtin_namespaces`]). They are compiled in with the partials
//! they import, prepared ahead of time into the shipped artifact
//! ([`super::shipped`]), and read through [`GlobalCatalog::darkmatter`]. The
//! runtime baseline is the resolved `fm` definition, the `ctx.*` descriptor
//! catalog projects the `ctx` declaration, and `current` declares the same
//! shape. A caller that declares globals in a catalog document loads it with
//! [`GlobalCatalog::from_documents`] and its own [`GlobalRequirement`]s.
//!
//! A catalog becomes the baseline or a host's globals only by explicit
//! registration through [`GlobalCatalog`], never by discovery: trigger
//! discovery never claims it. To the standalone schema loader it is an
//! ordinary tagged schema document, so a document `$schema` that names a
//! catalog is accepted and gets the catalog's entries as document properties,
//! optional unless an entry says `required`. Shape is separate from
//! availability: which events may read a global is the host's
//! [`BindingView`](crate::markdown::compose::expression::BindingView).
//!
//! The loader is strict. Every required global must be declared exactly once
//! with a non-null, non-empty, resolvable definition of the required kind; an
//! undeclared name, a duplicate key, or trailing YAML is a [`CatalogError`]
//! naming the field. A declaration resolves like any document schema: a
//! recursive named type, and every structured acyclic type the declaration
//! reaches (even from one site), is stored once in [`GlobalDeclaration::definitions`]
//! and named by reference. A global typed by such a type is of the object
//! kinds when the type's body is an object.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, OnceLock};

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_yaml_ng::{Mapping, Value as YamlValue};
use simplified_schema::shipped::{PreparationMode, RecordError};
use thiserror::Error;

use super::embedded::{self, EmbeddedDocument};
use crate::config::load::SourcePosition;
use simplified_schema::errors::SchemaError;
use simplified_schema::NamespaceCategory;
use super::resolve;
use simplified_schema::resolve::describe_yaml;
use super::{
    DefinitionOuter, DefinitionTable, PropertyAtom, PropertyDef, SchemaShape, SchemaRoot, SimplifiedType, TypeExpr,
};

/// What a global's resolved definition must be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GlobalKind {
    /// A non-empty inline object shape with declared members.
    Shape,
    /// An open object: the `object` primitive, a non-empty shape, or an
    /// empty shape that does not constrain its keys (`$schema: {}`).
    OpenObject,
}

/// One global a catalog must declare.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GlobalRequirement {
    pub name: Cow<'static, str>,
    pub kind: GlobalKind,
    /// A global whose resolved shape this one must equal.
    pub same_as: Option<Cow<'static, str>>,
}

impl GlobalRequirement {
    /// A global whose definition is a non-empty object shape.
    #[must_use]
    pub const fn shape(name: &'static str) -> Self {
        Self { name: Cow::Borrowed(name), kind: GlobalKind::Shape, same_as: None }
    }

    /// [`Self::shape`] for a name read at runtime, such as one a discovered
    /// host catalog declares.
    #[must_use]
    pub fn owned_shape(name: String) -> Self {
        Self { name: Cow::Owned(name), kind: GlobalKind::Shape, same_as: None }
    }
}

/// The logical identity of Darkmatter's built-in catalog as a whole: an
/// inventory's name, not a file's.
pub const DARKMATTER_CATALOG_IDENTITY: &str = "darkmatter:globals";

/// Darkmatter's globals, in catalog order.
pub const DARKMATTER_GLOBALS: &[GlobalRequirement] = &[
    GlobalRequirement::shape("fm"),
    GlobalRequirement::shape("ctx"),
    GlobalRequirement { name: Cow::Borrowed("current"), kind: GlobalKind::Shape, same_as: Some(Cow::Borrowed("ctx")) },
    GlobalRequirement { name: Cow::Borrowed("env"), kind: GlobalKind::OpenObject, same_as: None },
    GlobalRequirement::shape("err"),
    GlobalRequirement::shape("timing"),
];

/// Why a catalog field failed to load.
#[derive(Debug, Error)]
pub enum CatalogErrorReason {
    /// The document is not valid YAML: a syntax error, a duplicate key, or a
    /// second document.
    #[error("is not valid YAML: {0}")]
    Yaml(String),
    #[error("is required")]
    Missing,
    #[error("is null")]
    Null,
    #[error("must be {expected}, found {found}")]
    WrongType { expected: &'static str, found: &'static str },
    #[error("is empty")]
    Empty,
    #[error("must be `{expected}`, found `{found}`")]
    WrongKind { expected: &'static str, found: String },
    /// A key the catalog format or its requirements do not declare.
    #[error("is not a field or global this catalog declares")]
    Unknown,
    /// The definition did not parse or resolve.
    #[error("does not resolve: {0}")]
    Resolve(Box<SchemaError>),
    /// A [`GlobalRequirement::same_as`] mismatch.
    #[error("must declare the same shape as `{0}`")]
    Mismatch(Cow<'static, str>),
    /// Two namespace files declare one global; the file that declared it
    /// first.
    #[error("is already declared by `{0}`")]
    Duplicate(String),
    /// A built-in namespace file written in a host's extension mode
    /// (`extend: true`).
    #[error("is not accepted: a built-in namespace declares its root")]
    Extension,
    /// The built-in `ctx` does not give each member one listed category.
    #[error("{0}")]
    Category(Box<BuiltinCategoryFault>),
    /// The definition holds `{{ … }}` schema slots (directly or through an
    /// import). A catalog declares globals, which apply before any slot
    /// could be resolved, so it never holds one.
    #[error("{}", super::slots::codes::slots_not_allowed_message("a global catalog", .0))]
    SlotsNotAllowed(Box<simplified_schema::UnresolvedSlots>),
}

impl CatalogError {
    /// The slot code of a catalog holding slots,
    /// [`SLOT_NOT_ALLOWED_IN_BASELINE_CODE`](super::slots::codes::SLOT_NOT_ALLOWED_IN_BASELINE_CODE);
    /// `None` for every other failure.
    #[must_use]
    pub fn slot_code(&self) -> Option<&'static str> {
        matches!(self.reason, CatalogErrorReason::SlotsNotAllowed(_))
            .then_some(super::slots::codes::SLOT_NOT_ALLOWED_IN_BASELINE_CODE)
    }
}

/// A typed, field-located catalog load failure.
#[derive(Debug, Error)]
#[error("{}{reason}", self.place())]
pub struct CatalogError {
    /// The path, virtual or on disk, of the file the problem is in: the
    /// catalog, or for a built-in namespace that file or the library its
    /// `$schema` reached. [`DARKMATTER_CATALOG_IDENTITY`] when no file holds
    /// the problem (a missing built-in namespace).
    pub catalog: String,
    /// The failing field: `kind`, `namespace`, `description`, `$schema`,
    /// `$schema.<global>`, or the name of a missing global; empty for the
    /// whole document.
    pub field: String,
    /// Where in [`Self::catalog`], when the reader recorded it. Only
    /// built-in namespaces do.
    pub position: Option<SourcePosition>,
    pub reason: CatalogErrorReason,
}

impl CatalogError {
    /// The message up to its reason: the file, position, and field.
    fn place(&self) -> String {
        let at = self.position.as_ref().map(|at| format!(":{}:{}", at.line, at.column)).unwrap_or_default();
        let field = if self.field.is_empty() { String::new() } else { format!(" `{}`", self.field) };
        format!("global catalog `{}{at}`:{field} ", self.catalog)
    }
}

/// One global's resolved declaration.
///
/// Every stored named type the declaration reaches, recursive or shared, stays
/// a named reference ([`TypeExpr::Ref`]) into [`Self::definitions`]; a
/// whole-type description names the type instead of expanding it.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalDeclaration {
    name: String,
    definition: PropertyDef,
    definitions: Arc<DefinitionTable>,
    provenance: Option<GlobalProvenance>,
    categories: Option<Vec<NamespaceCategory>>,
}

/// Why the built-in `ctx` declaration's categories are refused: every direct
/// member is presented under exactly one heading of the namespace's
/// `categories:` list.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum BuiltinCategoryFault {
    #[error("declares no `categories:` list; every built-in `ctx` member is listed under one of its categories")]
    MissingList,
    #[error("`{member}` has no `category(...)`; give it one of the namespace's categories")]
    Uncategorized { member: String },
    #[error("`{member}` has {count} `category(...)` annotations; give it exactly one")]
    Repeated { member: String, count: usize },
    #[error("`{member}` has `category({category})`, which the namespace's `categories:` does not list")]
    Undeclared { member: String, category: String },
}

impl BuiltinCategoryFault {
    /// The direct member the fault is written on; `None` for a missing list.
    #[must_use]
    pub fn member(&self) -> Option<&str> {
        match self {
            Self::MissingList => None,
            Self::Uncategorized { member } | Self::Repeated { member, .. } | Self::Undeclared { member, .. } => Some(member),
        }
    }
}

/// Where a built-in global and its members are authored, as positions in the
/// compiled-in schema sources.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlobalProvenance {
    /// The repository-relative path of the namespace file that declares the
    /// global.
    pub source: String,
    /// 1-based line of the file's `namespace` value.
    pub line: usize,
    /// 1-based character column of the file's `namespace` value.
    pub column: usize,
    /// Each direct member's declaration, by member name. A member the
    /// namespace inherits (`$extends`) is located in the library that
    /// wrote it.
    pub members: BTreeMap<String, MemberOrigin>,
}

/// Where one member of a built-in global is declared.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MemberOrigin {
    /// The declaring file's repository-relative path.
    pub source: String,
    /// 1-based line of the member's key.
    pub line: usize,
    /// 1-based character column of the member's key.
    pub column: usize,
}

#[allow(missing_docs)]
impl GlobalDeclaration {
    /// A declaration prepared outside a catalog document: a host's
    /// `kind: namespace-schema` file
    /// ([`crate::config::registration::namespaces`]).
    pub(crate) fn new(name: String, definition: PropertyDef, definitions: Arc<DefinitionTable>) -> Self {
        Self { name, definition, definitions, provenance: None, categories: None }
    }

    /// This declaration, with its namespace file's `categories:` list.
    pub(crate) fn with_categories(self, categories: Option<Vec<NamespaceCategory>>) -> Self {
        Self { categories, ..self }
    }

    /// This declaration, authored at `provenance`.
    pub(super) fn with_provenance(self, provenance: GlobalProvenance) -> Self {
        Self { provenance: Some(provenance), ..self }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    /// The resolved definition, with every import expanded; a use of a
    /// stored type stays a reference into [`Self::definitions`].
    pub fn definition(&self) -> &PropertyDef {
        &self.definition
    }

    /// The stored definitions, recursive or shared, that
    /// [`Self::definition`]'s references point into; empty when it reaches
    /// none.
    pub fn definitions(&self) -> &DefinitionTable {
        &self.definitions
    }

    /// Where the global is authored among Darkmatter's compiled-in sources;
    /// `None` for a declaration of any other catalog.
    pub fn provenance(&self) -> Option<&GlobalProvenance> {
        self.provenance.as_ref()
    }

    /// The namespace file's `categories:` list, in authored order; `None` for
    /// a namespace that omits it and for a catalog document's global. Each
    /// entry's line and column are in the declaring file: the built-in
    /// [`GlobalProvenance::source`], or a host's namespace member location.
    pub fn categories(&self) -> Option<&[NamespaceCategory]> {
        self.categories.as_deref()
    }

    /// The catalog's `-> description` of the global, or its namespace file's
    /// `description`.
    pub fn description(&self) -> Option<&str> {
        match &self.definition {
            PropertyDef::Single(atom) => atom.description.as_deref(),
            PropertyDef::Union(_) => None,
        }
    }

    /// The global's member shape; `None` for an open `object`. A global
    /// typed by a stored object type yields that type's body; members typed
    /// by stored types still reference [`Self::definitions`].
    pub fn shape(&self) -> Option<&SchemaShape> {
        shape_of(&self.definition, &self.definitions)
    }

    /// The declared member's definition.
    pub fn member(&self, name: &str) -> Option<&PropertyDef> {
        self.shape().and_then(|shape| shape.properties.get(name))
    }
}

/// A loaded catalog: each required global's resolved declaration, in
/// requirement order, and a registered host's extension of `current`.
///
/// The extension is kept apart from [`Self::globals`]: it declares no global
/// of its own, only members added to Darkmatter's reserved `current` root
/// ([`Self::current_member`]). Darkmatter's own catalog never has one.
#[derive(Debug, Clone, PartialEq)]
pub struct GlobalCatalog {
    description: Option<String>,
    globals: IndexMap<String, GlobalDeclaration>,
    current_extension: Option<GlobalDeclaration>,
}

/// Which declaration a [`CurrentMember`] comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CurrentMemberOrigin {
    /// Darkmatter's built-in `current` shape (the shared context type).
    Base,
    /// The selected host's extension of `current`.
    Extension,
}

/// One member of the reserved `current` root as a catalog declares it,
/// with the definition table its references point into. A base member and
/// an extension member never share a table, so a named type in one cannot
/// shadow a name in the other.
#[derive(Debug, Clone, Copy)]
pub struct CurrentMember<'a> {
    pub name: &'a str,
    pub definition: &'a PropertyDef,
    pub definitions: &'a DefinitionTable,
    pub origin: CurrentMemberOrigin,
}

/// The name of the one root a host may extend.
pub const CURRENT_ROOT: &str = "current";

/// Where a catalog's imports resolve.
enum Source<'a> {
    Embedded(&'a [EmbeddedDocument<'a>], PreparationMode<'a>),
    Disk {
        dir: &'a Path,
        context: &'a biscuit_file::FileResolutionContext,
    },
}

impl GlobalCatalog {
    /// Darkmatter's compiled-in catalog: the accepted shipped artifact's
    /// ([`super::shipped`]), or, when that artifact or its section was refused, resolved once
    /// per process from the embedded documents. It reads no disk or network
    /// and does not depend on the launch directory.
    ///
    /// ## Panics
    ///
    /// When the artifact was refused and the compiled-in catalog does not
    /// load. This is a library bug, not an author error; a test loads it.
    pub fn darkmatter() -> &'static GlobalCatalog {
        super::shipped::registry().global_catalog()
    }

    /// [`Self::darkmatter`] prepared from the embedded documents, once per
    /// process: the fallback when the shipped artifact or its section was
    /// refused.
    pub(crate) fn darkmatter_from_sources() -> &'static GlobalCatalog {
        static CATALOG: OnceLock<GlobalCatalog> = OnceLock::new();
        CATALOG.get_or_init(|| {
            crate::note_work!(ShippedRuntimePreparation);
            super::builtin_namespaces::built_in(PreparationMode::Runtime)
                .unwrap_or_else(|error| panic!("the embedded global catalog must load: {error}"))
        })
    }

    /// Loads the catalog at virtual path `path` from `documents`, pairs of
    /// repository-relative virtual path and text. Imports resolve lexically
    /// among `documents` only, never on the disk.
    ///
    /// ## Errors
    ///
    /// A [`CatalogError`] naming the first failing field.
    pub fn from_documents(
        path: &str,
        documents: &[(&str, &str)],
        requirements: &[GlobalRequirement],
    ) -> Result<Self, CatalogError> {
        let table: Vec<EmbeddedDocument<'_>> =
            documents.iter().map(|&(path, text)| EmbeddedDocument { path, text }).collect();
        Self::load_embedded(path, &table, requirements, PreparationMode::Runtime)
    }

    /// Loads Darkmatter's built-in globals from `kind: namespace-schema`
    /// texts, pairs of repository-relative virtual path and text, one file
    /// per global of [`DARKMATTER_GLOBALS`]. Imports resolve lexically among
    /// Darkmatter's compiled-in schema documents, never on the disk and never
    /// to another of `sources`.
    ///
    /// Unlike a registered host's namespace files, these declare the reserved
    /// roots, so none may extend one (`extend: true`).
    ///
    /// ## Errors
    ///
    /// The first [`CatalogError`]: a file that is not a valid namespace
    /// schema or whose payload or private `types` do not resolve, a name that
    /// is not a Darkmatter global or that an earlier file declared, a global
    /// no file declares, one not of its required kind, or a `current` that
    /// differs from `ctx`.
    pub fn from_namespace_sources(sources: &[(&str, &str)]) -> Result<Self, CatalogError> {
        let sources: Vec<EmbeddedDocument<'_>> = sources.iter().map(|&(path, text)| EmbeddedDocument { path, text }).collect();
        super::builtin_namespaces::assemble(&sources, embedded::SHIPPED, PreparationMode::Runtime)
    }

    /// Loads the catalog file at `path`, resolving its imports from the
    /// file's directory through `context`.
    ///
    /// ## Errors
    ///
    /// A [`CatalogError`] naming the first failing field; an unreadable file
    /// is a [`CatalogErrorReason::Resolve`] on the whole document.
    pub fn from_file(
        path: &Path,
        requirements: &[GlobalRequirement],
        context: &biscuit_file::FileResolutionContext,
    ) -> Result<Self, CatalogError> {
        let catalog = path.display().to_string();
        let text = std::fs::read_to_string(path).map_err(|source| CatalogError {
            catalog: catalog.clone(),
            field: String::new(),
            position: None,
            reason: CatalogErrorReason::Resolve(Box::new(SchemaError::Io { path: path.to_path_buf(), source })),
        })?;
        Self::from_text(path, &text, requirements, context)
    }

    /// [`Self::from_file`] over `text`, the bytes the caller already read
    /// from `path`; `path` names the catalog and locates its imports, and is
    /// not read again.
    pub(crate) fn from_text(
        path: &Path,
        text: &str,
        requirements: &[GlobalRequirement],
        context: &biscuit_file::FileResolutionContext,
    ) -> Result<Self, CatalogError> {
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        Self::load_disk(&path.display().to_string(), text, dir, context, requirements)
    }

    /// [`Self::load`] for a catalog on the disk. Each global resolves on its
    /// own, so a failure names its field; the retaining scope makes a file
    /// that several globals import (`ctx` and `current` typed alike) one read.
    fn load_disk(
        catalog: &str,
        text: &str,
        dir: &Path,
        context: &biscuit_file::FileResolutionContext,
        requirements: &[GlobalRequirement],
    ) -> Result<Self, CatalogError> {
        simplified_schema::resolve::buffers::with_reads_retained(|| {
            Self::load(catalog, text, &Source::Disk { dir, context }, requirements)
        })
    }

    fn load_embedded(
        path: &str,
        documents: &[EmbeddedDocument<'_>],
        requirements: &[GlobalRequirement],
        mode: PreparationMode<'_>,
    ) -> Result<Self, CatalogError> {
        let Some(document) = embedded::find(documents, path) else {
            return Err(CatalogError {
                catalog: path.to_string(),
                field: String::new(),
                position: None,
                reason: CatalogErrorReason::Missing,
            });
        };
        Self::load(path, document.text, &Source::Embedded(documents, mode), requirements)
    }

    fn load(
        catalog: &str,
        text: &str,
        source: &Source<'_>,
        requirements: &[GlobalRequirement],
    ) -> Result<Self, CatalogError> {
        let fail = |field: &str, reason| CatalogError { catalog: catalog.to_string(), field: field.to_string(), position: None, reason };
        // Parsing to a `Value` rejects duplicate keys and a second document
        // before any map could merge them.
        let root: YamlValue = serde_yaml_ng::from_str(text).map_err(|error| fail("", CatalogErrorReason::Yaml(error.to_string())))?;
        let root = expect_mapping(&root, "").map_err(|reason| fail("", reason))?;
        for key in root.keys() {
            match key.as_str() {
                Some("kind" | "description" | "$schema") => {}
                Some(other) => return Err(fail(other, CatalogErrorReason::Unknown)),
                None => return Err(fail("", CatalogErrorReason::WrongType { expected: "string keys", found: describe_yaml(key) })),
            }
        }
        match required(root, "kind").map_err(|reason| fail("kind", reason))? {
            YamlValue::String(kind) if kind.is_empty() => return Err(fail("kind", CatalogErrorReason::Empty)),
            YamlValue::String(kind) if kind != "schema" => return Err(fail("kind", CatalogErrorReason::WrongKind { expected: "schema", found: kind.clone() })),
            YamlValue::String(_) => {}
            other => return Err(fail("kind", wrong_type("a string", other))),
        }
        let description = match root.get("description") {
            None => None,
            Some(YamlValue::Null) => return Err(fail("description", CatalogErrorReason::Null)),
            Some(YamlValue::String(text)) if text.trim().is_empty() => return Err(fail("description", CatalogErrorReason::Empty)),
            Some(YamlValue::String(text)) => Some(text.clone()),
            Some(other) => return Err(fail("description", wrong_type("a string", other))),
        };
        let declarations = required(root, "$schema").map_err(|reason| fail("$schema", reason))?;
        let declarations = expect_mapping(declarations, "a mapping of globals").map_err(|reason| fail("$schema", reason))?;
        if declarations.is_empty() {
            return Err(fail("$schema", CatalogErrorReason::Empty));
        }
        for key in declarations.keys() {
            let known = key.as_str().is_some_and(|name| requirements.iter().any(|r| r.name == name));
            if !known {
                let field = format!("$schema.{}", key.as_str().unwrap_or("?"));
                return Err(fail(&field, CatalogErrorReason::Unknown));
            }
        }

        let mut globals = IndexMap::with_capacity(requirements.len());
        for requirement in requirements {
            let field = format!("$schema.{}", requirement.name);
            let value = required(declarations, &requirement.name).map_err(|reason| fail(&field, reason))?;
            let (definition, definitions) =
                resolve_declaration(catalog, &requirement.name, value, source).map_err(|reason| fail(&field, reason))?;
            check_kind(requirement, &definition, &definitions).map_err(|reason| fail(&field, reason))?;
            if let Some(other) = &requirement.same_as {
                let same = globals
                    .get(other.as_ref())
                    .is_some_and(|earlier: &GlobalDeclaration| {
                        same_shape(&earlier.definition, &earlier.definitions, &definition, &definitions)
                    });
                if !same {
                    return Err(fail(&field, CatalogErrorReason::Mismatch(other.clone())));
                }
            }
            globals.insert(
                requirement.name.to_string(),
                GlobalDeclaration::new(requirement.name.to_string(), definition, definitions),
            );
        }
        Ok(Self { description, globals, current_extension: None })
    }

    /// A catalog of `declarations` prepared one by one (a registered host's
    /// namespace files), in the given order, with the host's admitted
    /// extension of `current`. The caller has checked the names are distinct
    /// and the extension's members collide with no base member.
    pub(crate) fn from_declarations(
        declarations: impl IntoIterator<Item = GlobalDeclaration>,
        current_extension: Option<GlobalDeclaration>,
    ) -> Self {
        let globals = declarations.into_iter().map(|declaration| (declaration.name.clone(), declaration)).collect();
        Self { description: None, globals, current_extension }
    }

    /// The host's extension of `current`: the members it adds, never a
    /// global of its own. `None` for Darkmatter's catalog and for a host that
    /// extends nothing.
    pub fn current_extension(&self) -> Option<&GlobalDeclaration> {
        self.current_extension.as_ref()
    }

    /// The built-in `current` declaration this catalog's members extend: its
    /// own when it declares `current` (Darkmatter's catalog), else
    /// Darkmatter's.
    fn current_base(&self) -> Option<&GlobalDeclaration> {
        match self.global(CURRENT_ROOT) {
            Some(base) => Some(base),
            None => GlobalCatalog::darkmatter().global(CURRENT_ROOT),
        }
    }

    /// Every member of `current` under this catalog: the built-in members in
    /// declaration order, then the extension's.
    pub fn current_members(&self) -> impl Iterator<Item = CurrentMember<'_>> {
        members_of(self.current_base(), CurrentMemberOrigin::Base)
            .chain(members_of(self.current_extension(), CurrentMemberOrigin::Extension))
    }

    /// The member `name` of `current` under this catalog, built-in first.
    pub fn current_member(&self, name: &str) -> Option<CurrentMember<'_>> {
        self.current_members().find(|member| member.name == name)
    }

    /// The catalog's `description`.
    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    /// The declaration of `name`.
    pub fn global(&self, name: &str) -> Option<&GlobalDeclaration> {
        self.globals.get(name)
    }

    /// Every declaration, in requirement order.
    pub fn globals(&self) -> impl Iterator<Item = &GlobalDeclaration> {
        self.globals.values()
    }

    /// The resolved `fm` definition as a document schema, with the
    /// definitions its references point into: the built-in baseline when this
    /// is Darkmatter's catalog. Lower the pair with
    /// [`to_json_schema_with_definitions`](super::to_json_schema_with_definitions).
    /// `None` for a catalog that declares no `fm`.
    pub fn baseline(&self) -> Option<(SchemaRoot, Arc<DefinitionTable>)> {
        let fm = self.global("fm")?;
        let shape = fm.shape()?.clone();
        Some((SchemaRoot::Single(shape), Arc::clone(&fm.definitions)))
    }

    /// The catalog that `record` describes, checked against `requirements`:
    /// the recorded globals are exactly the required ones, in requirement
    /// order, each of its required kind and `same_as` shape. Shipped-artifact
    /// acceptance builds a catalog this way instead of resolving its text.
    ///
    /// ## Errors
    ///
    /// A [`RecordError`] whose pointer is relative to the record
    /// (`/globals/2`) when a global is missing, extra, out of order, or not
    /// of its required kind.
    pub fn from_record(record: GlobalCatalogRecord, requirements: &[GlobalRequirement]) -> Result<Self, RecordError> {
        // A built-in catalog extends nothing; refused before any base shape
        // is consulted, so Darkmatter's own acceptance never asks for itself.
        if record.current_extension.is_some() {
            return Err(RecordError::new("/current_extension", "a built-in catalog records no extension of `current`"));
        }
        Self::from_globals_record(record, requirements)
    }

    /// [`Self::from_record`] for a registered host's catalog record, whose
    /// `current_extension` may hold the host's extension of `current`. The
    /// extension must be an object of named members (no pattern keys) of the
    /// root `current`, none of them a built-in member.
    ///
    /// ## Errors
    ///
    /// [`Self::from_record`]'s, and a [`RecordError`] at
    /// `/current_extension` for an extension that breaks those rules.
    pub fn from_host_record(mut record: GlobalCatalogRecord, requirements: &[GlobalRequirement]) -> Result<Self, RecordError> {
        let extension = record.current_extension.take();
        let mut catalog = Self::from_globals_record(record, requirements)?;
        if let Some(extension) = extension {
            admit_categories(&extension, "/current_extension")?;
            let declaration = GlobalDeclaration::from(extension);
            check_current_extension(&declaration).map_err(|message| RecordError::new("/current_extension", message))?;
            catalog.current_extension = Some(declaration);
        }
        Ok(catalog)
    }

    fn from_globals_record(record: GlobalCatalogRecord, requirements: &[GlobalRequirement]) -> Result<Self, RecordError> {
        if record.globals.len() != requirements.len() {
            return Err(RecordError::new(
                "/globals",
                format!("{} globals are recorded, {} are required", record.globals.len(), requirements.len()),
            ));
        }
        let mut globals = IndexMap::with_capacity(requirements.len());
        for (index, (global, requirement)) in record.globals.into_iter().zip(requirements).enumerate() {
            let at = format!("/globals/{index}");
            if global.name != requirement.name {
                return Err(RecordError::new(
                    format!("{at}/name"),
                    format!("`{}` is recorded where `{}` is required", global.name, requirement.name),
                ));
            }
            check_kind(requirement, &global.definition, &global.definitions)
                .map_err(|reason| RecordError::new(at.clone(), format!("`{}` {reason}", global.name)))?;
            admit_categories(&global, &at)?;
            if let Some(other) = &requirement.same_as {
                let same = globals
                    .get(other.as_ref())
                    .is_some_and(|earlier: &GlobalDeclaration| {
                        same_shape(&earlier.definition, &earlier.definitions, &global.definition, &global.definitions)
                    });
                if !same {
                    return Err(RecordError::new(at, format!("`{}` must declare the same shape as `{other}`", global.name)));
                }
            }
            globals.insert(global.name.clone(), GlobalDeclaration::from(global));
        }
        Ok(Self { description: record.description, globals, current_extension: None })
    }
}

/// The members of `declaration`'s object shape, each with its table.
fn members_of(
    declaration: Option<&GlobalDeclaration>,
    origin: CurrentMemberOrigin,
) -> impl Iterator<Item = CurrentMember<'_>> {
    declaration.and_then(|declaration| declaration.shape().map(|shape| (declaration, shape))).into_iter().flat_map(
        move |(declaration, shape)| {
            shape.properties.iter().map(move |(name, definition)| CurrentMember {
                name,
                definition,
                definitions: declaration.definitions(),
                origin,
            })
        },
    )
}

/// Why `declaration` cannot be a host's extension of `current`: another
/// root, a value that is not one object of named members, or a member the
/// built-in `current` already declares.
pub(crate) fn check_current_extension(declaration: &GlobalDeclaration) -> Result<(), String> {
    if declaration.name != CURRENT_ROOT {
        return Err(format!("only `{CURRENT_ROOT}` can be extended, not `{}`", declaration.name));
    }
    let Some(shape) = declaration.shape() else {
        return Err(format!("the extension of `{CURRENT_ROOT}` must be one object of named members"));
    };
    if !shape.pattern_keys.is_empty() {
        return Err(format!("the extension of `{CURRENT_ROOT}` declares a pattern key; every member must be named"));
    }
    let base = GlobalCatalog::darkmatter().global(CURRENT_ROOT).and_then(GlobalDeclaration::shape);
    if let Some(name) = shape.properties.keys().find(|name| base.is_some_and(|base| base.properties.contains_key(*name))) {
        return Err(format!("`{CURRENT_ROOT}.{name}` is a built-in member and cannot be extended"));
    }
    Ok(())
}

/// A loaded [`GlobalCatalog`] as shipped-artifact data: the catalog's
/// virtual path, its description, and each global's resolved definition and
/// stored-definition table, in requirement order.
///
/// A host that ships a catalog prepares its record at generation
/// ([`Self::prepare`]) and rebuilds the catalog from an accepted artifact
/// with [`GlobalCatalog::from_record`] and the same requirements.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlobalCatalogRecord {
    /// The catalog's virtual path.
    pub identity: String,
    #[serde(deserialize_with = "simplified_schema::shipped::present")]
    pub description: Option<String>,
    pub globals: Vec<GlobalDeclarationRecord>,
    /// A registered host's extension of `current`; always written, `null`
    /// for a catalog without one. Accepted only by
    /// [`GlobalCatalog::from_host_record`].
    #[serde(deserialize_with = "simplified_schema::shipped::present")]
    pub current_extension: Option<GlobalDeclarationRecord>,
}

/// One global of a [`GlobalCatalogRecord`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GlobalDeclarationRecord {
    pub name: String,
    /// The resolved definition; a stored type stays a reference into
    /// `definitions`.
    pub definition: PropertyDef,
    pub definitions: DefinitionTable,
    /// Where the global is authored; always written, `null` for a global of
    /// any catalog but Darkmatter's built-in one.
    #[serde(deserialize_with = "simplified_schema::shipped::present")]
    pub provenance: Option<GlobalProvenance>,
    /// The namespace file's `categories:` list
    /// ([`GlobalDeclaration::categories`]); always written, `null` for a
    /// namespace without one.
    #[serde(deserialize_with = "simplified_schema::shipped::present")]
    pub categories: Option<Vec<NamespaceCategory>>,
}

impl GlobalDeclarationRecord {
    fn of(global: &GlobalDeclaration) -> Self {
        Self {
            name: global.name.clone(),
            definition: global.definition.clone(),
            definitions: global.definitions.as_ref().clone(),
            provenance: global.provenance.clone(),
            categories: global.categories.clone(),
        }
    }
}

impl From<GlobalDeclarationRecord> for GlobalDeclaration {
    fn from(record: GlobalDeclarationRecord) -> Self {
        Self {
            name: record.name,
            definition: record.definition,
            definitions: Arc::new(record.definitions),
            provenance: record.provenance,
            categories: record.categories,
        }
    }
}

/// Whether `record`'s stored `categories:` list is one a namespace file could
/// have prepared to: nonempty, with unique trimmed nonblank names, trimmed
/// nonblank descriptions, positive coordinates, and naming every
/// `category(...)` its definition reaches. `at` points at the record.
pub(super) fn admit_categories(record: &GlobalDeclarationRecord, at: &str) -> Result<(), RecordError> {
    let Some(categories) = &record.categories else {
        return Ok(());
    };
    let at = format!("{at}/categories");
    if categories.is_empty() {
        return Err(RecordError::new(at, "a recorded `categories:` list is never empty; an omitted list is `null`"));
    }
    for (index, category) in categories.iter().enumerate() {
        let entry = format!("{at}/{index}");
        let trimmed = |text: &str| !text.trim().is_empty() && text.trim() == text;
        if !trimmed(&category.name) {
            return Err(RecordError::new(format!("{entry}/name"), "a category name is nonblank and trimmed"));
        }
        if category.description.as_deref().is_some_and(|description| !trimmed(description)) {
            return Err(RecordError::new(format!("{entry}/description"), "a category description is nonblank and trimmed"));
        }
        if let Some(first) = categories[..index].iter().position(|earlier| earlier.name == category.name) {
            return Err(RecordError::new(
                format!("{entry}/name"),
                format!("`{}` is already listed at `{at}/{first}`", category.name),
            ));
        }
        for (field, value) in [("line", category.line), ("column", category.column)] {
            if value == 0 {
                return Err(RecordError::new(format!("{entry}/{field}"), "a source coordinate is 1-based"));
            }
        }
    }
    let mut undeclared = None;
    simplified_schema::resolve::visit_category_annotations(&record.definition, &record.definitions, |name, path| {
        if undeclared.is_none() && !categories.iter().any(|category| category.name == name) {
            undeclared = Some((name.to_string(), path.to_string()));
        }
    });
    match undeclared {
        None => Ok(()),
        Some((category, path)) => Err(RecordError::new(
            at,
            format!("`{}.{path}` has `category({category})`, which the list does not name", record.name),
        )),
    }
}

impl GlobalCatalogRecord {
    /// Loads the catalog at virtual path `path` from `documents`, as
    /// [`GlobalCatalog::from_documents`] does, in `mode`; generation passes
    /// [`PreparationMode::Uncached`].
    ///
    /// ## Errors
    ///
    /// The [`CatalogError`] of the first failing field.
    pub fn prepare(
        path: &str,
        documents: &[EmbeddedDocument<'_>],
        requirements: &[GlobalRequirement],
        mode: PreparationMode<'_>,
    ) -> Result<Self, CatalogError> {
        GlobalCatalog::load_embedded(path, documents, requirements, mode).map(|catalog| Self::of(path, &catalog))
    }

    /// The record of an already loaded `catalog` found at `path`.
    #[must_use]
    pub fn of(path: &str, catalog: &GlobalCatalog) -> Self {
        Self {
            identity: path.to_string(),
            description: catalog.description.clone(),
            globals: catalog
                .globals()
                .map(GlobalDeclarationRecord::of)
                .collect(),
            current_extension: catalog.current_extension().map(GlobalDeclarationRecord::of),
        }
    }
}

/// A catalog an [`EventRegistry`](crate::lifecycle::registry::EventRegistry)
/// registers: a compiled host's process-lifetime catalog, borrowed, or one
/// loaded at runtime and owned by everything that shares it. Equality
/// compares the catalogs, not where they live.
#[derive(Debug, Clone)]
pub enum CatalogHandle {
    Static(&'static GlobalCatalog),
    Shared(Arc<GlobalCatalog>),
}

impl std::ops::Deref for CatalogHandle {
    type Target = GlobalCatalog;

    fn deref(&self) -> &GlobalCatalog {
        match self {
            Self::Static(catalog) => catalog,
            Self::Shared(catalog) => catalog,
        }
    }
}

impl PartialEq for CatalogHandle {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}

impl From<&'static GlobalCatalog> for CatalogHandle {
    fn from(catalog: &'static GlobalCatalog) -> Self {
        Self::Static(catalog)
    }
}

impl From<Arc<GlobalCatalog>> for CatalogHandle {
    fn from(catalog: Arc<GlobalCatalog>) -> Self {
        Self::Shared(catalog)
    }
}

/// Whether `text` claims the global-catalog envelope: `kind: schema` with a
/// `$schema` mapping and no `types`. Passive: nothing is resolved.
#[must_use]
pub fn is_global_catalog(text: &str) -> bool {
    serde_yaml_ng::from_str::<YamlValue>(text).is_ok_and(|value| {
        value.as_mapping().is_some_and(|map| {
            map.get("kind").and_then(YamlValue::as_str) == Some("schema")
                && matches!(map.get("$schema"), Some(YamlValue::Mapping(_)))
                && !map.contains_key("types")
        })
    })
}

pub(super) fn wrong_type(expected: &'static str, found: &YamlValue) -> CatalogErrorReason {
    match found {
        YamlValue::Null => CatalogErrorReason::Null,
        other => CatalogErrorReason::WrongType { expected, found: describe_yaml(other) },
    }
}

pub(super) fn expect_mapping<'v>(value: &'v YamlValue, expected: &'static str) -> Result<&'v Mapping, CatalogErrorReason> {
    match value {
        YamlValue::Mapping(map) => Ok(map),
        other => Err(wrong_type(if expected.is_empty() { "a mapping" } else { expected }, other)),
    }
}

/// The value of `key`; absence and an explicit null are distinct failures.
pub(super) fn required<'v>(map: &'v Mapping, key: &str) -> Result<&'v YamlValue, CatalogErrorReason> {
    match map.get(key) {
        None => Err(CatalogErrorReason::Missing),
        Some(YamlValue::Null) => Err(CatalogErrorReason::Null),
        Some(value) => Ok(value),
    }
}

/// Parses and resolves one declaration on its own, so a failure names its
/// global. The definition's references point into the returned table.
fn resolve_declaration(
    catalog: &str,
    name: &str,
    value: &YamlValue,
    source: &Source<'_>,
) -> Result<(PropertyDef, Arc<DefinitionTable>), CatalogErrorReason> {
    match value {
        YamlValue::String(text) if text.trim().is_empty() => return Err(CatalogErrorReason::Empty),
        YamlValue::Mapping(map) if map.is_empty() => return Err(CatalogErrorReason::Empty),
        YamlValue::String(_) | YamlValue::Mapping(_) => {}
        other => return Err(wrong_type("a type expression or mapping", other)),
    }
    let mut single = Mapping::new();
    single.insert(YamlValue::String(name.to_string()), value.clone());
    let single = YamlValue::Mapping(single);
    let resolved = match source {
        Source::Embedded(documents, mode) => resolve::prepare_embedded_catalog_declaration_with_mode(
            &single,
            catalog,
            documents,
            simplified_schema::resolve::Sharing::Automatic,
            *mode,
        )
        .map(|(resolved, _)| resolved),
        Source::Disk { dir, context } => resolve::resolve_catalog_declaration(&single, dir, context),
    }
    .map_err(|error| match error {
        SchemaError::UnresolvedSlots(unresolved) => CatalogErrorReason::SlotsNotAllowed(unresolved),
        error => CatalogErrorReason::Resolve(Box::new(error)),
    })?;
    match resolved.simplified {
        Some(SchemaRoot::Single(mut shape)) => shape
            .properties
            .shift_remove(name)
            .map(|definition| (definition, resolved.definitions))
            .ok_or(CatalogErrorReason::Missing),
        _ => Err(CatalogErrorReason::WrongType { expected: "a single definition", found: "a union" }),
    }
}

/// The single non-array atom `definition` is, looking through a reference to
/// a recursive type to that type's body; `None` for a union or an array.
///
/// Alias chains between definitions are acyclic (admission rejects a cycle
/// that never descends into a value), and the walk stops after as many steps
/// as the table has entries in any case.
fn resolved_atom<'a>(definition: &'a PropertyDef, definitions: &'a DefinitionTable) -> Option<&'a PropertyAtom> {
    let mut current = definition;
    for _ in 0..=definitions.len() {
        let PropertyDef::Single(atom) = current else {
            return None;
        };
        if atom.is_array {
            return None;
        }
        match &atom.ty {
            TypeExpr::Ref(key) => current = &definitions.get(key)?.body,
            _ => return Some(atom),
        }
    }
    None
}

/// The member shape `definition` resolves to in `definitions`; `None` for
/// anything but one object.
pub(super) fn shape_of<'a>(definition: &'a PropertyDef, definitions: &'a DefinitionTable) -> Option<&'a SchemaShape> {
    match &resolved_atom(definition, definitions)?.ty {
        TypeExpr::InlineObject(shape) => Some(shape),
        _ => None,
    }
}

/// Whether `shape` is an object any key may join: it declares no member and
/// puts no constraint on its keys.
pub(super) fn is_open_object(shape: &SchemaShape) -> bool {
    shape.properties.is_empty()
        && shape.pattern_keys.is_empty()
        && shape.constraints.is_empty()
        && shape.key_declarations.is_none()
}

pub(super) fn check_kind(
    requirement: &GlobalRequirement,
    definition: &PropertyDef,
    definitions: &DefinitionTable,
) -> Result<(), CatalogErrorReason> {
    let Some(atom) = resolved_atom(definition, definitions) else {
        let found = match definition {
            PropertyDef::Single(atom) if atom.is_array => "an array",
            PropertyDef::Single(PropertyAtom { ty: TypeExpr::Ref(key), .. })
                if definitions.outer(key) == Some(DefinitionOuter::Array) =>
            {
                "an array"
            }
            _ => "a union",
        };
        return Err(CatalogErrorReason::WrongType { expected: "an object", found });
    };
    match (&atom.ty, requirement.kind) {
        (TypeExpr::InlineObject(shape), GlobalKind::OpenObject) if is_open_object(shape) && atom.constraints.is_empty() => Ok(()),
        (TypeExpr::InlineObject(shape), _) if shape.properties.is_empty() && shape.pattern_keys.is_empty() => {
            Err(CatalogErrorReason::Empty)
        }
        (TypeExpr::InlineObject(_), _) => Ok(()),
        (TypeExpr::Primitive(SimplifiedType::Object), GlobalKind::OpenObject) => Ok(()),
        (TypeExpr::Primitive(other), _) => Err(CatalogErrorReason::WrongType {
            expected: match requirement.kind {
                GlobalKind::Shape => "an object shape",
                GlobalKind::OpenObject => "an object",
            },
            found: other.as_keyword(),
        }),
        _ => Err(CatalogErrorReason::WrongType { expected: "an object shape", found: "a union" }),
    }
}

/// Equal resolved values, each read in its own definition table, ignoring
/// the declarations' own descriptions. A body stored under a reference
/// equals the same body written inline or stored under another key (two
/// files that each declare it); a recursive reference compares by key.
pub(super) fn same_shape(
    left: &PropertyDef,
    left_definitions: &DefinitionTable,
    right: &PropertyDef,
    right_definitions: &DefinitionTable,
) -> bool {
    simplified_schema::resolve::same_resolved_value(left, left_definitions, right, right_definitions)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_embedded_catalog_loads_every_darkmatter_global_in_order() {
        let names: Vec<_> = GlobalCatalog::darkmatter().globals().map(GlobalDeclaration::name).collect();
        assert_eq!(names, ["fm", "ctx", "current", "env", "err", "timing"]);
    }

    #[test]
    fn the_catalog_envelope_is_detected_by_content() {
        assert!(is_global_catalog(include_str!("../../../tests/fixtures/aggregate_catalog.yaml")));
        assert!(!is_global_catalog(include_str!("../../../../registration/partials/fm.yaml")));
        assert!(!is_global_catalog(include_str!("../../../../registration/fm.yaml")));
        assert!(!is_global_catalog("$schema:\n  title: string\n"));
    }
}
