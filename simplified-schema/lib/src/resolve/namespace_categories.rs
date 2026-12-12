//! A namespace's `categories:` list against the `category(...)`
//! annotations it carries.
//!
//! A namespace with a list names its categories exactly and
//! case-sensitively, and two declaration sets must use only those names:
//!
//! 1. the annotations written under the file's own `types`, used or not;
//! 2. the annotations that survive in its effective `$schema`, after imports,
//!    `$extends`, and use-site postfixes: literal members, patterns, inline
//!    objects, list and tuple children, every union alternative, and each
//!    stored definition a member reaches (a recursive one once).
//!
//! An imported library's declarations count only where the effective schema
//! reaches them, and a local member that replaces an inherited one drops the
//! inherited annotation with it. An omitted or `null` list checks nothing.
//!
//! The first violation in that order is the refusal. It is located where the
//! annotation is written: resolution stamps each annotation with its writer
//! while the namespace is prepared ([`stamping`]), and its position is found
//! in the text resolution already read, so a refusal opens no file. An
//! inherited annotation is related to the namespace's list.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use std::collections::HashSet;

use crate::errors::{CategorySite, NamespaceCategoryError, NamespaceCategoryReason, SchemaError};
use crate::simplified::{
    Constraint, DefKey, DefinitionTable, NamespaceSchemaDocument, PropertyAtom, PropertyDef, SchemaShape,
    SchemaSourceId, SchemaSourceMap, SchemaSourcePath, SchemaSourcePathSegment, SchemaSpanKind, TypeExpr,
};

thread_local! {
    /// The namespace file being prepared, while its annotations are stamped.
    static STAMPING: RefCell<Option<SchemaSourceId>> = const { RefCell::new(None) };
}

/// Runs `resolve` with annotation stamping on for the namespace `own`:
/// [`super::expand_imports`] stamps the namespace's own payload and `types`
/// as `own`, and every atom an import brings in with the file that wrote it.
pub(super) fn stamping<T>(own: SchemaSourceId, resolve: impl FnOnce() -> T) -> T {
    struct Restore(Option<SchemaSourceId>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let previous = self.0.take();
            STAMPING.with_borrow_mut(|active| *active = previous);
        }
    }
    let previous = STAMPING.with_borrow_mut(|active| active.replace(own));
    let _restore = Restore(previous);
    resolve()
}

/// The namespace being stamped, when stamping is on.
pub(super) fn stamped_namespace() -> Option<SchemaSourceId> {
    STAMPING.with_borrow(Clone::clone)
}

/// Stamps the `category(...)` annotations of `atom`'s own two constraint
/// lists as written at `path` in `source`; nested atoms are not visited.
pub(super) fn stamp_atom(atom: &mut PropertyAtom, source: &SchemaSourceId, path: &SchemaSourcePath) {
    let mut occurrence = 0;
    for constraint in atom.constraints.iter_mut().chain(atom.array_constraints.iter_mut()) {
        if let Constraint::Category(annotation) = constraint {
            let index = occurrence;
            annotation.stamp(|| crate::simplified::SchemaConstraintOrigin {
                source: source.clone(),
                path: path.clone(),
                keyword: "category".to_string(),
                occurrence: index,
                span: None,
            });
            occurrence += 1;
        }
    }
}

/// [`stamp_atom`] over every atom of `shape`, authored at `path`, at the
/// paths expansion addresses them by.
pub(super) fn stamp_shape(shape: &mut SchemaShape, source: &SchemaSourceId, path: &SchemaSourcePath) {
    for (name, def) in &mut shape.properties {
        stamp_def(def, source, &path.property(name.as_str()));
    }
    for pattern in &mut shape.pattern_keys {
        stamp_def(&mut pattern.def, source, &path.property(super::pattern_key_source_name(&pattern.key)));
    }
}

fn stamp_def(def: &mut PropertyDef, source: &SchemaSourceId, path: &SchemaSourcePath) {
    match def {
        PropertyDef::Single(atom) => stamp_nested(atom, source, path),
        PropertyDef::Union(arms) => {
            for (index, arm) in arms.iter_mut().enumerate() {
                stamp_nested(arm, source, &path.union_arm(index));
            }
        }
    }
}

fn stamp_nested(atom: &mut PropertyAtom, source: &SchemaSourceId, path: &SchemaSourcePath) {
    stamp_atom(atom, source, path);
    match &mut atom.ty {
        TypeExpr::InlineObject(shape) => stamp_shape(shape, source, path),
        TypeExpr::Union(arms) => {
            for (index, arm) in arms.iter_mut().enumerate() {
                stamp_nested(arm, source, &path.union_arm(index));
            }
        }
        TypeExpr::Tuple(tuple) => {
            for (index, element) in tuple.elements.iter_mut().enumerate() {
                stamp_def(&mut element.def, source, &path.union_arm(index));
            }
            if let Some(spread) = &mut tuple.spread {
                stamp_nested(spread, source, &path.union_arm(tuple.elements.len()));
            }
        }
        TypeExpr::Primitive(_) | TypeExpr::Imported { .. } | TypeExpr::Ref(_) | TypeExpr::Slot(_) | TypeExpr::Function(_) => {}
    }
}

/// The texts a namespace's preparation read, by the source that names them:
/// the namespace's own, and each import's.
pub(super) struct PreparedTexts<'a> {
    /// The namespace file's identity in its own stamps.
    pub(super) own: SchemaSourceId,
    /// The namespace file as a host reports it.
    pub(super) own_file: &'a Path,
    pub(super) own_text: &'a str,
    /// Every other source the preparation read.
    pub(super) lookup: &'a dyn Fn(&SchemaSourceId) -> Option<Arc<str>>,
}

/// The shared verdict of a namespace's categories over its unexpanded
/// local `types` and its effective schema `shape` with the stored
/// `definitions` it reaches. `Ok` when the document declares no list.
///
/// ## Errors
///
/// [`SchemaError::NamespaceCategory`] with reason
/// [`NamespaceCategoryReason::Undeclared`] for the first annotation the list
/// does not name.
pub(super) fn verdict(
    document: &NamespaceSchemaDocument,
    shape: &SchemaShape,
    definitions: &DefinitionTable,
    texts: &PreparedTexts<'_>,
) -> Result<(), SchemaError> {
    let Some(categories) = &document.categories else {
        return Ok(());
    };
    let declared = |name: &str| categories.iter().any(|category| category.name == name);
    let mut first = None;
    if let Some(types) = &document.local_types {
        let mut local = types.clone();
        let root = SchemaSourcePath::root().property("types");
        stamp_shape(&mut local, &texts.own, &root);
        walk_shape(&local, &root, None, &mut HashSet::new(), &mut |annotation, path| {
            if first.is_none() && !declared(annotation.as_str()) {
                first = Some((annotation.clone(), path.clone()));
            }
        });
    }
    if first.is_none() {
        let root = SchemaSourcePath::root().property("$schema");
        walk_shape(shape, &root, Some(definitions), &mut HashSet::new(), &mut |annotation, path| {
            if first.is_none() && !declared(annotation.as_str()) {
                first = Some((annotation.clone(), path.clone()));
            }
        });
    }
    match first {
        None => Ok(()),
        Some((annotation, path)) => Err(undeclared(document, &annotation, &path, texts)),
    }
}

type Visit<'v> = dyn FnMut(&crate::simplified::CategoryAnnotation, &SchemaSourcePath) + 'v;

/// Visits each `category(...)` annotation reachable from `def`, in the
/// traversal order of a namespace's membership check, with its effective
/// path below `def` (`branch`, `items[0]`, …): both constraint lists of
/// every atom, object members and patterns, list and tuple children, union
/// alternatives, and each stored definition of `definitions` a reference
/// reaches (a recursive one once).
///
/// A prepared catalog re-checks a stored declaration with it, so admitting a
/// record applies the same membership walk as preparing the namespace.
pub fn visit_category_annotations(
    def: &PropertyDef,
    definitions: &DefinitionTable,
    mut visit: impl FnMut(&str, &SchemaSourcePath),
) {
    walk_def(def, &SchemaSourcePath::root(), Some(definitions), &mut HashSet::new(), &mut |annotation, path| {
        visit(annotation.as_str(), path);
    });
}

fn walk_shape(
    shape: &SchemaShape,
    path: &SchemaSourcePath,
    definitions: Option<&DefinitionTable>,
    visited: &mut HashSet<DefKey>,
    visit: &mut Visit<'_>,
) {
    for (name, def) in &shape.properties {
        walk_def(def, &path.property(name.as_str()), definitions, visited, visit);
    }
    for pattern in &shape.pattern_keys {
        walk_def(&pattern.def, &path.property(super::pattern_key_source_name(&pattern.key)), definitions, visited, visit);
    }
}

fn walk_def(
    def: &PropertyDef,
    path: &SchemaSourcePath,
    definitions: Option<&DefinitionTable>,
    visited: &mut HashSet<DefKey>,
    visit: &mut Visit<'_>,
) {
    match def {
        PropertyDef::Single(atom) => walk_atom(atom, path, definitions, visited, visit),
        PropertyDef::Union(arms) => {
            for (index, arm) in arms.iter().enumerate() {
                walk_atom(arm, &path.union_arm(index), definitions, visited, visit);
            }
        }
    }
}

fn walk_atom(
    atom: &PropertyAtom,
    path: &SchemaSourcePath,
    definitions: Option<&DefinitionTable>,
    visited: &mut HashSet<DefKey>,
    visit: &mut Visit<'_>,
) {
    for constraint in atom.constraints.iter().chain(&atom.array_constraints) {
        if let Constraint::Category(annotation) = constraint {
            visit(annotation, path);
        }
    }
    match &atom.ty {
        TypeExpr::InlineObject(shape) => walk_shape(shape, path, definitions, visited, visit),
        TypeExpr::Union(arms) => {
            for (index, arm) in arms.iter().enumerate() {
                walk_atom(arm, &path.union_arm(index), definitions, visited, visit);
            }
        }
        TypeExpr::Tuple(tuple) => {
            for (index, element) in tuple.elements.iter().enumerate() {
                walk_def(&element.def, &path.union_arm(index), definitions, visited, visit);
            }
            if let Some(spread) = &tuple.spread {
                walk_atom(spread, &path.union_arm(tuple.elements.len()), definitions, visited, visit);
            }
        }
        TypeExpr::Ref(key) => {
            if let Some(definition) = definitions.and_then(|table| table.get(key))
                && visited.insert(key.clone())
            {
                walk_def(&definition.body, path, definitions, visited, visit);
            }
        }
        TypeExpr::Primitive(_) | TypeExpr::Imported { .. } | TypeExpr::Slot(_) | TypeExpr::Function(_) => {}
    }
}

/// The refusal of `annotation`, found at effective `path` of the namespace.
fn undeclared(
    document: &NamespaceSchemaDocument,
    annotation: &crate::simplified::CategoryAnnotation,
    path: &SchemaSourcePath,
    texts: &PreparedTexts<'_>,
) -> SchemaError {
    let site = match annotation.origin() {
        Some(origin) if origin.source != texts.own && origin.source != SchemaSourceId::InlineDocument => {
            written_site(&origin.source, &origin.path, annotation.as_str(), origin.occurrence, texts)
        }
        Some(origin) => own_site(document, &origin.path, annotation.as_str(), origin.occurrence, texts),
        // An annotation resolution did not stamp is reported at the member.
        None => CategorySite::at(texts.own_file, path.to_string(), None, None),
    };
    let inherited = site.file != texts.own_file;
    let related = if inherited { vec![list_site(texts)] } else { Vec::new() };
    let reason = NamespaceCategoryReason::Undeclared {
        category: annotation.as_str().to_string(),
        property: site.path.clone(),
        namespace_file: texts.own_file.to_path_buf(),
    };
    SchemaError::NamespaceCategory(Box::new(NamespaceCategoryError { reason, site, related }))
}

/// The namespace's own annotation at `path` (under `$schema` or `types`).
fn own_site(
    document: &NamespaceSchemaDocument,
    path: &SchemaSourcePath,
    name: &str,
    occurrence: usize,
    texts: &PreparedTexts<'_>,
) -> CategorySite {
    let mut map = SchemaSourceMap::default();
    map.extend_prefixed(&document.source_map, &SchemaSourcePath::root().property("$schema"));
    if let Some(types) = &document.local_type_source_map {
        map.extend_prefixed(types, &SchemaSourcePath::root().property("types"));
    }
    let span = annotation_span(&map, texts.own_text, path, name, occurrence);
    CategorySite::at(texts.own_file, path.to_string(), Some(texts.own_text), span)
}

/// An annotation written in another file, `source`, at `path` of the named
/// types an import reads from it.
fn written_site(
    source: &SchemaSourceId,
    path: &SchemaSourcePath,
    name: &str,
    occurrence: usize,
    texts: &PreparedTexts<'_>,
) -> CategorySite {
    let file = match source {
        SchemaSourceId::File(file) => file.clone(),
        SchemaSourceId::Embedded(virtual_path) => PathBuf::from(virtual_path),
        SchemaSourceId::InlineDocument => texts.own_file.to_path_buf(),
    };
    let Some(text) = (texts.lookup)(source) else {
        return CategorySite::at(&file, path.to_string(), None, None);
    };
    // The import's named types are its `types` beside an export (whose
    // paths say so), else the one payload table, whichever carrier wrote it.
    let parsed = crate::simplified::parse_standalone_schema_document(&text, &file).ok().flatten();
    let Some(document) = parsed else {
        return CategorySite::at(&file, path.to_string(), None, None);
    };
    let span = annotation_span(&document.resolution_source_map(), &text, path, name, occurrence);
    let carried = matches!(path.segments().first(), Some(SchemaSourcePathSegment::Property(carrier)) if carrier == "$schema" || carrier == "types");
    let shown = if carried {
        path.to_string()
    } else {
        let carrier = if document.exports_schema { "$schema" } else { "types" };
        SchemaSourcePath::root().property(carrier).join(path).to_string()
    };
    CategorySite::at(&file, shown, Some(&text), span)
}

/// The `category(name)` written at `path` (its `occurrence`th annotation).
/// An atom nested inside a type string (a union arm in a list) records no
/// spans of its own, so the nearest enclosing declaration that does is
/// searched for the same annotation; failing that, the declaration itself.
fn annotation_span(
    map: &SchemaSourceMap,
    text: &str,
    path: &SchemaSourcePath,
    name: &str,
    occurrence: usize,
) -> Option<std::ops::Range<usize>> {
    if let Some(span) = map.constraint_span(text, path, "category", occurrence) {
        return Some(span);
    }
    let names = |span: &std::ops::Range<usize>| {
        text.get(span.clone())
            .and_then(|written| written.strip_prefix("category("))
            .and_then(|rest| rest.strip_suffix(')'))
            .is_some_and(|written| written.trim() == name)
    };
    let segments = path.segments();
    for end in (0..=segments.len()).rev() {
        let ancestor = segments[..end].iter().fold(SchemaSourcePath::root(), |path, segment| match segment {
            SchemaSourcePathSegment::Property(name) => path.property(name.as_str()),
            SchemaSourcePathSegment::UnionArm(index) => path.union_arm(*index),
            SchemaSourcePathSegment::Spread(index) => path.spread(*index),
        });
        let written = (0..).map_while(|index| map.constraint_span(text, &ancestor, "category", index)).find(|span| names(span));
        if let Some(span) = written {
            return Some(span);
        }
        if let Some(span) = map.spans(&ancestor, SchemaSpanKind::Atom).first().or_else(|| map.spans(&ancestor, SchemaSpanKind::Definition).first())
            && end < segments.len()
        {
            // The annotation as written inside the enclosing type string.
            let written = text.get(span.clone()).and_then(|declared| {
                declared.match_indices("category(").find_map(|(at, _)| {
                    let start = span.start + at;
                    let close = text[start..span.end].find(')')?;
                    let candidate = start..start + close + 1;
                    names(&candidate).then_some(candidate)
                })
            });
            return Some(written.unwrap_or_else(|| span.clone()));
        }
    }
    None
}

/// The namespace's `categories:` list, as the related site of an inherited
/// annotation.
fn list_site(texts: &PreparedTexts<'_>) -> CategorySite {
    let span = crate::simplified::standalone::top_level_value_span(texts.own_text, "categories");
    CategorySite::at(texts.own_file, "categories", Some(texts.own_text), span)
}
