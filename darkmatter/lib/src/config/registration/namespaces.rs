//! A registered host's global catalog, prepared from its
//! `kind: namespace-schema` files.
//!
//! Each namespace file declares one global (`namespace: loop`) whose members
//! are its `$schema` object. [`prepare_catalog`] resolves every namespace on
//! its own, from the verified bytes of a bundle only, with the file as the
//! import base and the owner of its private `types`, then assembles the
//! declarations into one [`GlobalCatalog`]. The same pass returns the exact
//! digest map the lifecycle artifact is versioned against
//! ([`namespace_catalog_hash`]): each namespace file and every bundled file
//! its resolution read, by bundle-relative path. The verified disk loader
//! and a host's generator of its embedded bundle both call it, so the hash a
//! host writes is the hash a reader checks.
//!
//! A namespace name must be an expression root identifier that no reserved
//! root, Darkmatter global, or `null` already names, and unique within the
//! bundle; a duplicate is reported on every declaration of it.
//!
//! One file may instead extend `current` (`namespace: current` with
//! `extend: true`): its `$schema` adds named members to the reserved root and
//! declares no global. Extension mode on any other name, a second extension,
//! a root spread, `$extends`, a pattern key, and a member the built-in
//! `current` already declares are refused at the authored declaration.
//!
//! User-facing guide: `darkmatter/docs/topics/host-registration.md`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use serde_json::{Value, json};
use simplified_schema::resolve::bundle::{self, BundleSources};
use simplified_schema::yaml_documents::{load_yaml_document, locating_problem};
use simplified_schema::resolve::NamespaceDocumentError;
use simplified_schema::{PropertyAtom, PropertyDef, TypeExpr};

use crate::config::load::{SourcePosition, line_column};
use crate::markdown::compose::expression::binding::{NULL_ROOT, check_root};
use crate::markdown::schemas::catalog::{
    CURRENT_ROOT, DARKMATTER_GLOBALS, GlobalCatalog, GlobalDeclaration, check_current_extension,
};

/// One namespace file of a prepared catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamespaceMember {
    /// The global it declares.
    pub namespace: String,
    /// Its bundle-relative path (`schemas/loop.yaml`).
    pub path: String,
    /// Where it was read: the installed file, or a virtual path for an
    /// embedded bundle. A global's declaration and members are located here.
    pub location: PathBuf,
    /// 1-based line and column of the `namespace` value, when known.
    pub at: Option<SourcePosition>,
    /// Whether the file extends `current` (`extend: true`) rather than
    /// declaring the global [`Self::namespace`].
    pub extend: bool,
    /// Each top-level `$schema` member, in authored order, with the 1-based
    /// position of its key in [`Self::location`] when known: where an
    /// editor navigates to the member's declaration.
    pub members: Vec<(String, Option<SourcePosition>)>,
}

/// A host's global catalog with the inputs it was prepared from.
#[derive(Debug, Clone)]
pub struct PreparedCatalog {
    /// One global per namespace, in bundle-path order.
    pub catalog: Arc<GlobalCatalog>,
    /// The namespace files, in bundle-path order.
    pub namespaces: Vec<NamespaceMember>,
    /// The BLAKE3 digest (lowercase hex) of every file the preparation used,
    /// by bundle-relative path: each namespace file and each bundled file it
    /// imports, directly or transitively. Empty for a host with no
    /// namespaces.
    pub digests: BTreeMap<String, String>,
    /// [`namespace_catalog_hash`] of [`Self::digests`].
    pub hash: String,
}

/// Why a namespace file cannot join the catalog, located in that file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamespaceRefusal {
    /// The namespace file's bundle-relative path.
    pub path: String,
    /// Where it was read.
    pub location: PathBuf,
    /// 1-based line and column, when known.
    pub at: Option<SourcePosition>,
    #[allow(missing_docs)]
    pub message: String,
}

/// The `catalog_hash` a lifecycle artifact records for a catalog prepared
/// from `digests` ([`PreparedCatalog::digests`]): the BLAKE3 digest of the
/// canonical JSON object mapping each bundle-relative path to its file's
/// digest. Independent of where the bundle is installed and of the order
/// files are listed in.
#[must_use]
pub fn namespace_catalog_hash(digests: &BTreeMap<String, String>) -> String {
    let map: serde_json::Map<String, Value> = digests.iter().map(|(path, digest)| (path.clone(), json!(digest))).collect();
    biscuit_hash::blake3_hash_json(&Value::Object(map))
}

/// The lowercase hexadecimal BLAKE3 digest of `bytes`, as a manifest's
/// `digests` records it.
#[must_use]
pub fn member_digest(bytes: &[u8]) -> String {
    use std::fmt::Write;
    biscuit_hash::blake3_hash_bytes(bytes).iter().fold(String::with_capacity(64), |mut hex, byte| {
        let _ = write!(hex, "{byte:02x}");
        hex
    })
}

/// Prepares the catalog of the namespace files at the bundle-relative
/// `paths`, reading only `sources` (whose member bytes are `members`).
/// `context` is the request's captured context; nothing is read through it.
///
/// ## Errors
///
/// Every refusal found: a file that is not a valid namespace schema or
/// whose payload does not resolve inside the bundle, a reserved name, and
/// each declaration of a duplicated name.
pub fn prepare_catalog(
    sources: &BundleSources,
    members: &BTreeMap<String, Arc<[u8]>>,
    paths: &[&str],
    context: &FileResolutionContext,
) -> Result<PreparedCatalog, Vec<NamespaceRefusal>> {
    let mut sorted: Vec<&str> = paths.to_vec();
    sorted.sort_unstable();
    sorted.dedup();
    let mut refusals = Vec::new();
    let mut prepared: Vec<(NamespaceMember, GlobalDeclaration)> = Vec::new();
    let mut extensions: Vec<(NamespaceMember, GlobalDeclaration)> = Vec::new();
    let mut digests = BTreeMap::new();
    for path in sorted {
        let location = sources.path_of(path).unwrap_or_else(|| sources.root().join(path));
        let refuse = |at: Option<SourcePosition>, message: String| NamespaceRefusal {
            path: path.to_string(),
            location: location.clone(),
            at,
            message,
        };
        let Some(bytes) = members.get(path) else {
            refusals.push(refuse(None, format!("`{path}` is not a member of the bundle")));
            continue;
        };
        let Ok(text) = std::str::from_utf8(bytes) else {
            refusals.push(refuse(None, "the namespace file is not UTF-8 text".to_string()));
            continue;
        };
        digests.insert(path.to_string(), member_digest(bytes));
        match prepare_one(sources, members, path, &location, text, context, &mut digests) {
            Ok(entry) if entry.0.extend => extensions.push(entry),
            Ok(entry) => prepared.push(entry),
            // The problem may be in a file the namespace imports.
            Err((site, message)) => refusals.push(NamespaceRefusal { location: site.file, ..refuse(site.at, message) }),
        }
    }

    let mut by_name: BTreeMap<&str, Vec<&NamespaceMember>> = BTreeMap::new();
    for (member, _) in &prepared {
        by_name.entry(member.namespace.as_str()).or_default().push(member);
    }
    for (name, declared) in &by_name {
        if declared.len() < 2 {
            continue;
        }
        for member in declared {
            let others: Vec<String> =
                declared.iter().filter(|other| other.path != member.path).map(|other| format!("`{}`", other.path)).collect();
            refusals.push(NamespaceRefusal {
                path: member.path.clone(),
                location: member.location.clone(),
                at: member.at.clone(),
                message: format!("namespace `{name}` is also declared by {}", others.join(", ")),
            });
        }
    }
    refusals.extend(duplicate_extensions(&extensions));
    if !refusals.is_empty() {
        refusals.sort_by(|left, right| left.path.cmp(&right.path).then_with(|| left.at.cmp(&right.at)));
        return Err(refusals);
    }
    let (mut namespaces, declarations): (Vec<_>, Vec<_>) = prepared.into_iter().unzip();
    let extension = extensions.pop().map(|(member, declaration)| {
        namespaces.push(member);
        namespaces.sort_by(|left, right| left.path.cmp(&right.path));
        declaration
    });
    let hash = namespace_catalog_hash(&digests);
    Ok(PreparedCatalog {
        catalog: Arc::new(GlobalCatalog::from_declarations(declarations, extension)),
        namespaces,
        digests,
        hash,
    })
}

/// A host extends `current` at most once: with two or more extensions,
/// every one is refused at its `namespace`, and each member written by more
/// than one of them is refused at its key in each file that writes it.
fn duplicate_extensions(extensions: &[(NamespaceMember, GlobalDeclaration)]) -> Vec<NamespaceRefusal> {
    if extensions.len() < 2 {
        return Vec::new();
    }
    let mut refusals = Vec::new();
    for (member, _) in extensions {
        let others: Vec<&(NamespaceMember, GlobalDeclaration)> =
            extensions.iter().filter(|(other, _)| other.path != member.path).collect();
        let listed: Vec<String> = others.iter().map(|(other, _)| format!("`{}`", other.path)).collect();
        refusals.push(NamespaceRefusal {
            path: member.path.clone(),
            location: member.location.clone(),
            at: member.at.clone(),
            message: format!("`{CURRENT_ROOT}` is also extended by {}; a host extends it once", listed.join(", ")),
        });
        for (name, at) in &member.members {
            let repeated: Vec<String> = others
                .iter()
                .filter(|(other, _)| other.members.iter().any(|(other_name, _)| other_name == name))
                .map(|(other, _)| format!("`{}`", other.path))
                .collect();
            if !repeated.is_empty() {
                refusals.push(NamespaceRefusal {
                    path: member.path.clone(),
                    location: member.location.clone(),
                    at: at.clone(),
                    message: format!("`{CURRENT_ROOT}.{name}` is also declared by {}", repeated.join(", ")),
                });
            }
        }
    }
    refusals
}

/// A refusal of one namespace file: where its problem is (the namespace
/// file, or a file it imports), and why.
type Refused = (super::locate::Site, String);

/// The member and declaration of the namespace file at `path`, recording in
/// `digests` every bundled file its resolution read.
fn prepare_one(
    sources: &BundleSources,
    members: &BTreeMap<String, Arc<[u8]>>,
    path: &str,
    location: &std::path::Path,
    text: &str,
    context: &FileResolutionContext,
    digests: &mut BTreeMap<String, String>,
) -> Result<(NamespaceMember, GlobalDeclaration), Refused> {
    let position = |field: &str| {
        load_yaml_document(text, location).ok().and_then(|loaded| {
            loaded.byte_range(&locating_problem(&[field.to_string()])).map(|range| line_column(text, range.start))
        })
    };
    let here = |at: Option<SourcePosition>| super::locate::Site { file: location.to_path_buf(), at };
    // The one namespace check `md schema validate` and DMLS run too; only
    // the reserved-name rules below are this host's.
    let (prepared, reads) = bundle::with(sources, || {
        simplified_schema::resolve::prepare_namespace_document(
            text,
            location,
            context,
            crate::markdown::schemas::embedded::SHIPPED_SOURCES,
        )
    });
    for served in &reads.served {
        if let Some(bytes) = members.get(served) {
            digests.insert(served.clone(), member_digest(bytes));
        }
    }
    let prepared = match prepared {
        Ok(Some(prepared)) => prepared,
        Ok(None) => return Err((here(None), "the file is not a namespace schema (`kind: namespace-schema`)".to_string())),
        Err(error) => {
            let texts = |file: &std::path::Path| {
                if file == location {
                    return Some(text);
                }
                members
                    .iter()
                    .find(|(member, _)| sources.path_of(member).as_deref() == Some(file))
                    .and_then(|(_, bytes)| std::str::from_utf8(bytes).ok())
            };
            let site = match &error {
                NamespaceDocumentError::Invalid(error) | NamespaceDocumentError::Unresolved(error) => {
                    super::locate::schema_error(error, location, &texts)
                }
                NamespaceDocumentError::NotOneObject => here(None),
            };
            // A payload that is not one object, or fails to resolve for a
            // reason other than a reference, is reported at its `$schema`. A
            // reference failure with no recorded declaration stays file-level:
            // its writer is unknown, so no key is guessed.
            let site = match (&error, &site.at) {
                (NamespaceDocumentError::Unresolved(inner), None)
                    if site.file == location && !is_reference_failure(inner) =>
                {
                    here(position("$schema"))
                }
                (NamespaceDocumentError::NotOneObject, None) if site.file == location => here(position("$schema")),
                _ => site,
            };
            return Err((site, error.to_string()));
        }
    };
    let at = position("namespace");
    let name = prepared.document.namespace.clone();
    let member_position = |key: &str| {
        load_yaml_document(text, location).ok().and_then(|loaded| {
            loaded
                .byte_range(&locating_problem(&["$schema".to_string(), key.to_string()]))
                .map(|range| key_start(text, range.start, key))
                .map(|start| line_column(text, start))
        })
    };
    let members: Vec<(String, Option<SourcePosition>)> =
        prepared.document.schema.properties.keys().map(|key| (key.clone(), member_position(key))).collect();
    if prepared.document.extend {
        return prepare_extension(prepared, text, path, location, at, members, &here, &position, &member_position);
    }
    if let Err(error) = check_root(&name) {
        if name == CURRENT_ROOT {
            return Err((
                here(at),
                format!("namespace `{name}` cannot be declared: {error}; write `extend: true` to add members to it"),
            ));
        }
        return Err((here(at.clone()), format!("namespace `{name}` cannot be declared: {error}")));
    }
    if name == NULL_ROOT {
        return Err((here(at.clone()), "namespace `null` cannot be declared: `null` is the null literal".to_string()));
    }
    if DARKMATTER_GLOBALS.iter().any(|global| global.name == name.as_str()) {
        return Err((here(at), format!("namespace `{name}` cannot be declared: `{name}` is a Darkmatter global")));
    }
    let (document, shape, resolved) = (prepared.document, prepared.shape, prepared.resolved);
    let definition = PropertyDef::Single(PropertyAtom {
        ty: TypeExpr::InlineObject(shape),
        is_array: false,
        constraints: Vec::new(),
        array_constraints: Vec::new(),
        description: document.description.clone(),
    });
    let member =
        NamespaceMember { namespace: name.clone(), path: path.to_string(), location: location.to_path_buf(), at, extend: false, members };
    Ok((member, GlobalDeclaration::new(name, definition, resolved.definitions)))
}

/// The member and declaration of an extension (`extend: true`): only of
/// `current`, written as named members, none of them built in.
#[allow(clippy::too_many_arguments)]
fn prepare_extension(
    prepared: simplified_schema::resolve::PreparedNamespaceDocument,
    text: &str,
    path: &str,
    location: &std::path::Path,
    at: Option<SourcePosition>,
    members: Vec<(String, Option<SourcePosition>)>,
    here: &dyn Fn(Option<SourcePosition>) -> super::locate::Site,
    position: &dyn Fn(&str) -> Option<SourcePosition>,
    member_position: &dyn Fn(&str) -> Option<SourcePosition>,
) -> Result<(NamespaceMember, GlobalDeclaration), Refused> {
    let name = prepared.document.namespace.clone();
    if name != CURRENT_ROOT {
        return Err((
            here(position("extend")),
            format!("`extend: true` is accepted only for `{CURRENT_ROOT}`; `{name}` cannot be extended"),
        ));
    }
    let authored = &prepared.document.schema;
    // Membership must be enumerable from the authored keys, so every
    // collision is with a key the author wrote, never an expanded import.
    if authored.composition.is_some() {
        let at = member_position("$extends").or_else(|| position("$schema"));
        return Err((
            here(at),
            format!("the extension of `{CURRENT_ROOT}` must list its members by name; a root spread or `$extends` is not allowed"),
        ));
    }
    if !authored.pattern_keys.is_empty() {
        let key = authored_keys(text).into_iter().find(|key| key.starts_with('<')).unwrap_or_default();
        return Err((
            here(member_position(&key).or_else(|| position("$schema"))),
            format!("the extension of `{CURRENT_ROOT}` declares the pattern key `{key}`; every member must be named"),
        ));
    }
    let base = GlobalCatalog::darkmatter().global(CURRENT_ROOT).and_then(GlobalDeclaration::shape);
    if let Some((key, key_at)) =
        members.iter().find(|(key, _)| base.is_some_and(|base| base.properties.contains_key(key.as_str())))
    {
        return Err((
            here(key_at.clone()),
            format!("`{CURRENT_ROOT}.{key}` is a built-in member; an extension adds members and never redeclares one"),
        ));
    }
    let definition = PropertyDef::Single(PropertyAtom {
        ty: TypeExpr::InlineObject(prepared.shape),
        is_array: false,
        constraints: Vec::new(),
        array_constraints: Vec::new(),
        description: prepared.document.description.clone(),
    });
    let declaration = GlobalDeclaration::new(name.clone(), definition, prepared.resolved.definitions);
    check_current_extension(&declaration).map_err(|message| (here(position("$schema")), message))?;
    let member = NamespaceMember { namespace: name, path: path.to_string(), location: location.to_path_buf(), at, extend: true, members };
    Ok((member, declaration))
}

/// The `$schema` mapping's keys as written in `text`, in authored order;
/// empty when the text does not read.
fn authored_keys(text: &str) -> Vec<String> {
    serde_yaml_ng::from_str::<serde_yaml_ng::Value>(text)
        .ok()
        .and_then(|root| root.get("$schema").and_then(serde_yaml_ng::Value::as_mapping).cloned())
        .map(|schema| schema.keys().filter_map(|key| key.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

/// The start of key `key` written at or after `start`, the located span's
/// start: a locator may point at the member's value, but a declaration is
/// navigated to at its key.
fn key_start(text: &str, start: usize, key: &str) -> usize {
    let line_start = text[..start].rfind('\n').map_or(0, |newline| newline + 1);
    let line = &text[line_start..];
    let bare = line.trim_start();
    let indent = line.len() - bare.len();
    let quoted = [format!("\"{key}\""), format!("'{key}'"), key.to_string()];
    if quoted.iter().any(|spelling| bare.starts_with(spelling.as_str())) && line_start + indent <= start {
        return line_start + indent;
    }
    start
}

fn is_reference_failure(error: &simplified_schema::SchemaError) -> bool {
    use simplified_schema::SchemaError;
    matches!(
        error,
        SchemaError::Unresolved { .. }
            | SchemaError::NoMatch { .. }
            | SchemaError::RemoteUnsupported { .. }
            | SchemaError::BundleBoundary { .. }
            | SchemaError::InvalidExample { .. }
            | SchemaError::BareNameSiblingExists { .. }
            | SchemaError::TriggerSchemaReferenced { .. }
    )
}
