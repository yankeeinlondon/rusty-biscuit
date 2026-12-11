//! Darkmatter's built-in globals, assembled from `kind: namespace-schema`
//! files: one file per global, its members the file's `$schema` object.
//!
//! The files are prepared the way a registered host's are
//! ([`crate::config::registration::namespaces`]), but from compiled-in text
//! and under the opposite naming rule: a built-in file declares a root of
//! [`DARKMATTER_GLOBALS`], which a host may not, and never extends one. Each
//! declaration keeps where it and its members are authored
//! ([`GlobalProvenance`]).

use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use indexmap::IndexMap;
use serde_yaml_ng::Value as YamlValue;
use simplified_schema::resolve::{NamespaceDocumentError, PreparedNamespaceDocument, Sharing, prepare_embedded_namespace_document};
use simplified_schema::shipped::PreparationMode;
use simplified_schema::yaml_documents::{LoadedYaml, declaration_segments, load_yaml_document};
use simplified_schema::{SchemaError, SchemaReferenceSite, SchemaSourceId};

use super::catalog::{
    CatalogError, CatalogErrorReason, DARKMATTER_CATALOG_IDENTITY, DARKMATTER_GLOBALS, GlobalCatalog, GlobalDeclaration,
    GlobalProvenance, MemberOrigin, check_kind, expect_mapping, is_open_object, required, same_shape, wrong_type,
};
use super::embedded::{self, EmbeddedDocument, SHIPPED_SOURCES};
use super::{PropertyAtom, PropertyDef, SchemaRoot, SchemaShape, SimplifiedType, TypeExpr};
use crate::config::load::{SourcePosition, line_column};
use crate::config::registration::locate;

/// Darkmatter's built-in catalog, from its compiled-in namespace files.
pub(super) fn built_in(mode: PreparationMode<'_>) -> Result<GlobalCatalog, CatalogError> {
    assemble(embedded::NAMESPACES, embedded::SHIPPED, mode)
}

/// The catalog of the namespace files `sources`, whose imports resolve among
/// `documents` ([`GlobalCatalog::from_namespace_sources`]).
pub(super) fn assemble(
    sources: &[EmbeddedDocument<'_>],
    documents: &[EmbeddedDocument<'_>],
    mode: PreparationMode<'_>,
) -> Result<GlobalCatalog, CatalogError> {
    let mut origins = Origins::new(documents);
    let mut declared: IndexMap<String, (Namespace<'_>, GlobalDeclaration)> = IndexMap::new();
    for &document in sources {
        let (file, prepared) = Namespace::prepare(document, documents, Sharing::Automatic, mode)?;
        let name = prepared.document.namespace.clone();
        let Some(requirement) = DARKMATTER_GLOBALS.iter().find(|requirement| requirement.name == name.as_str()) else {
            return Err(file.error("namespace", CatalogErrorReason::Unknown));
        };
        if let Some((first, _)) = declared.get(&name) {
            return Err(file.error("namespace", CatalogErrorReason::Duplicate(first.path.to_string())));
        }
        let provenance = origins.provenance(&file, &prepared.shape);
        let description = prepared.document.description;
        let open = is_open_object(&prepared.shape);
        let mut definition = object_of(prepared.shape, description.clone());
        check_kind(requirement, &definition, &prepared.resolved.definitions)
            .map_err(|reason| file.error("$schema", reason))?;
        if open {
            definition = open_object(description);
        }
        let declaration =
            GlobalDeclaration::new(name.clone(), definition, prepared.resolved.definitions).with_provenance(provenance);
        declared.insert(name, (file, declaration));
    }
    let mut globals: IndexMap<&str, GlobalDeclaration> = IndexMap::with_capacity(DARKMATTER_GLOBALS.len());
    for requirement in DARKMATTER_GLOBALS {
        let name = requirement.name.as_ref();
        let Some((file, declaration)) = declared.shift_remove(name) else {
            return Err(CatalogError {
                catalog: DARKMATTER_CATALOG_IDENTITY.to_string(),
                field: name.to_string(),
                position: None,
                reason: CatalogErrorReason::Missing,
            });
        };
        if let Some(other) = &requirement.same_as {
            let same = globals.get(other.as_ref()).is_some_and(|earlier| {
                same_shape(earlier.definition(), earlier.definitions(), declaration.definition(), declaration.definitions())
            });
            if !same {
                return Err(file.error("$schema", CatalogErrorReason::Mismatch(other.clone())));
            }
        }
        globals.insert(name, declaration);
    }
    Ok(GlobalCatalog::from_declarations(globals.into_values(), None))
}

/// The built-in `fm` as a definition-free schema: every acyclic use written
/// out, as [`super::darkmatter_base_schema`] publishes it. The catalog itself
/// stores the shared types once.
pub(super) fn inline_baseline(mode: PreparationMode<'_>) -> Result<SchemaRoot, CatalogError> {
    let fm = embedded::find(embedded::NAMESPACES, embedded::FM_NAMESPACE_PATH).expect("the `fm` namespace is compiled in");
    let (_, prepared) = Namespace::prepare(fm, embedded::SHIPPED, Sharing::Off, mode)?;
    Ok(SchemaRoot::Single(prepared.shape))
}

/// An object of the members of `shape`.
fn object_of(shape: SchemaShape, description: Option<String>) -> PropertyDef {
    single(TypeExpr::InlineObject(shape), description)
}

/// An open object that names no member to complete or check.
fn open_object(description: Option<String>) -> PropertyDef {
    single(TypeExpr::Primitive(SimplifiedType::Object), description)
}

fn single(ty: TypeExpr, description: Option<String>) -> PropertyDef {
    PropertyDef::Single(PropertyAtom { ty, is_array: false, constraints: Vec::new(), array_constraints: Vec::new(), description })
}

/// One namespace file whose text reads as YAML.
struct Namespace<'a> {
    path: &'a str,
    text: &'a str,
    loaded: LoadedYaml,
}

impl<'a> Namespace<'a> {
    /// Reads the file at `path` and prepares its value. Its header's typed
    /// reasons (`kind`, `namespace`, `$schema`) are decided here; every
    /// other rule is the shared namespace preparation's.
    fn prepare(
        EmbeddedDocument { path, text }: EmbeddedDocument<'a>,
        documents: &[EmbeddedDocument<'_>],
        sharing: Sharing,
        mode: PreparationMode<'_>,
    ) -> Result<(Self, PreparedNamespaceDocument), CatalogError> {
        let loaded = load_yaml_document(text, Path::new(path)).map_err(|error| {
            let (span, message) = match error {
                SchemaError::SchemaDocument { span, parser_message, message, .. } => (span, parser_message.unwrap_or(message)),
                other => (None, other.to_string()),
            };
            CatalogError {
                catalog: path.to_string(),
                field: String::new(),
                position: span.map(|span| line_column(text, span.start)),
                reason: CatalogErrorReason::Yaml(message),
            }
        })?;
        let file = Self { path, text, loaded };
        file.check_header()?;
        match prepare_embedded_namespace_document(text, path, documents, sharing, SHIPPED_SOURCES, mode) {
            Ok(prepared) if prepared.document.extend => Err(file.error("extend", CatalogErrorReason::Extension)),
            Ok(prepared) => Ok((file, prepared)),
            Err(error) => Err(file.refused(error, documents)),
        }
    }

    fn check_header(&self) -> Result<(), CatalogError> {
        let root = expect_mapping(&self.loaded.value, "").map_err(|reason| self.error("", reason))?;
        let text = |field: &str| match required(root, field).map_err(|reason| self.error(field, reason))? {
            YamlValue::String(value) if value.trim().is_empty() => Err(self.error(field, CatalogErrorReason::Empty)),
            YamlValue::String(value) => Ok(value.as_str()),
            other => Err(self.error(field, wrong_type("a string", other))),
        };
        let kind = text("kind")?;
        if kind != "namespace-schema" {
            let reason = CatalogErrorReason::WrongKind { expected: "namespace-schema", found: kind.to_string() };
            return Err(self.error("kind", reason));
        }
        text("namespace")?;
        let value = required(root, "$schema").map_err(|reason| self.error("$schema", reason))?;
        expect_mapping(value, "a mapping of members").map_err(|reason| self.error("$schema", reason))?;
        Ok(())
    }

    /// The failure of `field`, at its value; at the file alone when it has none.
    fn error(&self, field: &str, reason: CatalogErrorReason) -> CatalogError {
        CatalogError { catalog: self.path.to_string(), field: field.to_string(), position: self.position(field), reason }
    }

    fn position(&self, field: &str) -> Option<SourcePosition> {
        self.loaded.positions.exact_offset(&[field.to_string()], None).map(|start| line_column(self.text, start + self.loaded.offset))
    }

    /// `error` where its cause is written: this file, or the library it
    /// was reached through.
    fn refused(&self, error: NamespaceDocumentError, documents: &[EmbeddedDocument<'_>]) -> CatalogError {
        let (field, cause) = match error {
            NamespaceDocumentError::Invalid(cause) => ("", cause),
            NamespaceDocumentError::Unresolved(cause) => ("$schema", cause),
            NamespaceDocumentError::UnresolvedTypes(cause) => ("types", cause),
            NamespaceDocumentError::NotOneObject => {
                let reason = CatalogErrorReason::WrongType { expected: "one object", found: "a union" };
                return self.error("$schema", reason);
            }
        };
        let here = Path::new(self.path);
        let texts = |path: &Path| {
            if path == here {
                return Some(self.text);
            }
            documents.iter().find(|document| Path::new(document.path) == path).map(|document| document.text)
        };
        let site = locate::schema_error(&cause, here, &texts);
        let in_library = site.file != here;
        let position = site.at.or_else(|| if in_library { None } else { self.position(field) });
        CatalogError {
            catalog: site.file.to_str().unwrap_or(self.path).to_string(),
            field: if in_library { String::new() } else { field.to_string() },
            position,
            reason: CatalogErrorReason::Resolve(Box::new(cause)),
        }
    }
}

/// Where members are authored, loading each document once.
struct Origins<'d> {
    documents: &'d [EmbeddedDocument<'d>],
    loaded: HashMap<String, Option<LoadedYaml>>,
}

impl<'d> Origins<'d> {
    fn new(documents: &'d [EmbeddedDocument<'d>]) -> Self {
        Self { documents, loaded: HashMap::new() }
    }

    /// Where `file`'s global and each member of its resolved `shape` are
    /// authored.
    fn provenance(&mut self, file: &Namespace<'_>, shape: &SchemaShape) -> GlobalProvenance {
        let at = file.position("namespace").unwrap_or(SourcePosition::START);
        let mut members = BTreeMap::new();
        for name in shape.properties.keys() {
            let origin = match shape.composed_member_site(name) {
                Some(site) => self.inherited(site),
                None => file
                    .loaded
                    .positions
                    .exact_offset(&["$schema".to_string()], Some(name))
                    .map(|start| origin(file.path, file.text, start + file.loaded.offset)),
            };
            if let Some(origin) = origin {
                members.insert(name.clone(), origin);
            }
        }
        GlobalProvenance { source: file.path.to_string(), line: at.line, column: at.column, members }
    }

    /// Where the library declaration `site` is: its key, or the nearest one
    /// around it when it is written inside a type string.
    fn inherited(&mut self, site: &SchemaReferenceSite) -> Option<MemberOrigin> {
        let SchemaSourceId::Embedded(path) = &site.source else { return None };
        let document = embedded::find(self.documents, path)?;
        let loaded = self
            .loaded
            .entry(path.clone())
            .or_insert_with(|| load_yaml_document(document.text, Path::new(document.path)).ok())
            .as_ref()?;
        let segments = declaration_segments(loaded, document.text, &site.path, &["types", "$schema"], None)?;
        let (key, parent) = segments.split_last()?;
        let start = loaded.positions.exact_offset(parent, Some(key))?;
        Some(origin(document.path, document.text, start + loaded.offset))
    }
}

fn origin(path: &str, text: &str, offset: usize) -> MemberOrigin {
    let at = line_column(text, offset);
    MemberOrigin { source: path.to_string(), line: at.line, column: at.column }
}
