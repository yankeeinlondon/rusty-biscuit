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
//! The duplicate checks span files, and read every file whose envelope
//! parsed, including one refused for a problem of its own (a payload that
//! does not resolve, a built-in member): a local refusal never hides a
//! collision with another file.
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

use super::RegistrationReason;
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
    /// The typed facts a classified event carries instead of
    /// [`Self::message`].
    pub reason: RegistrationReason,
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
/// whose payload does not resolve inside the bundle, a reserved name, each
/// declaration of a duplicated name, and each extension of `current` when
/// there are two or more. A file refused for its own problem is still a
/// declaration of the name, extension, and members it wrote.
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
    // Files refused on their own whose name and members were read.
    let mut refused_members: Vec<NamespaceMember> = Vec::new();
    let mut digests = BTreeMap::new();
    for path in sorted {
        let location = sources.path_of(path).unwrap_or_else(|| sources.root().join(path));
        let refuse = |at: Option<SourcePosition>, reason: RegistrationReason, message: String| NamespaceRefusal {
            path: path.to_string(),
            location: location.clone(),
            at,
            message,
            reason,
        };
        let Some(bytes) = members.get(path) else {
            let reason = RegistrationReason::NotABundleMember { value: path.to_string() };
            refusals.push(refuse(None, reason, format!("`{path}` is not a member of the bundle")));
            continue;
        };
        let Ok(text) = std::str::from_utf8(bytes) else {
            refusals.push(refuse(None, RegistrationReason::MemberNotUtf8, "the namespace file is not UTF-8 text".to_string()));
            continue;
        };
        digests.insert(path.to_string(), member_digest(bytes));
        match prepare_one(sources, members, path, &location, text, context, &mut digests) {
            Ok(entry) if entry.0.extend => extensions.push(entry),
            Ok(entry) => prepared.push(entry),
            // The problem may be in a file the namespace imports.
            Err((member, refused)) => {
                refusals.extend(
                    refused
                        .into_iter()
                        .map(|(site, reason, message)| NamespaceRefusal { location: site.file, ..refuse(site.at, reason, message) }),
                );
                refused_members.extend(member);
            }
        }
    }

    let mut by_name: BTreeMap<&str, Vec<&NamespaceMember>> = BTreeMap::new();
    for member in prepared.iter().map(|(member, _)| member).chain(refused_members.iter().filter(|member| !member.extend)) {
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
                reason: RegistrationReason::NamespaceDuplicate { namespace: (*name).to_string() },
            });
        }
    }
    // Extension mode on another root extends nothing, so it is no second
    // extension of `current`.
    let mut extending: Vec<&NamespaceMember> = extensions
        .iter()
        .map(|(member, _)| member)
        .chain(refused_members.iter().filter(|member| member.extend && member.namespace == CURRENT_ROOT))
        .collect();
    extending.sort_by(|left, right| left.path.cmp(&right.path));
    refusals.extend(duplicate_extensions(&extending));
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
/// than one of them is refused at its key in each file that writes it. A
/// built-in member is refused as built in, never also as repeated.
fn duplicate_extensions(extensions: &[&NamespaceMember]) -> Vec<NamespaceRefusal> {
    if extensions.len() < 2 {
        return Vec::new();
    }
    let base = GlobalCatalog::darkmatter().global(CURRENT_ROOT).and_then(GlobalDeclaration::shape);
    let built_in = |name: &str| base.is_some_and(|base| base.properties.contains_key(name));
    let mut refusals = Vec::new();
    for member in extensions {
        let others: Vec<&NamespaceMember> = extensions.iter().copied().filter(|other| other.path != member.path).collect();
        let listed: Vec<String> = others.iter().map(|other| format!("`{}`", other.path)).collect();
        refusals.push(NamespaceRefusal {
            path: member.path.clone(),
            location: member.location.clone(),
            at: member.at.clone(),
            message: format!("`{CURRENT_ROOT}` is also extended by {}; a host extends it once", listed.join(", ")),
            reason: RegistrationReason::CurrentExtendedTwice,
        });
        for (name, at) in member.members.iter().filter(|(name, _)| !built_in(name)) {
            let repeated: Vec<String> = others
                .iter()
                .filter(|other| other.members.iter().any(|(other_name, _)| other_name == name))
                .map(|other| format!("`{}`", other.path))
                .collect();
            if !repeated.is_empty() {
                refusals.push(NamespaceRefusal {
                    path: member.path.clone(),
                    location: member.location.clone(),
                    at: at.clone(),
                    message: format!("`{CURRENT_ROOT}.{name}` is also declared by {}", repeated.join(", ")),
                    reason: RegistrationReason::CurrentMemberRepeated { member_name: name.clone() },
                });
            }
        }
    }
    refusals
}

/// A refusal of one namespace file: where its problem is (the namespace
/// file, or a file it imports), and why.
type Refused = (super::locate::Site, RegistrationReason, String);

/// A namespace file that cannot join the catalog: its authored name, mode,
/// and members when its envelope parsed (which still take part in the
/// host's duplicate checks), and every problem found in it.
type Failed = (Option<NamespaceMember>, Vec<Refused>);

/// The member and declaration of the namespace file at `path`, recording in
/// `digests` every bundled file its resolution read. Refused with every
/// problem found in the file: one, except an extension redeclaring several
/// built-in members, which is refused at each of their keys.
fn prepare_one(
    sources: &BundleSources,
    members: &BTreeMap<String, Arc<[u8]>>,
    path: &str,
    location: &std::path::Path,
    text: &str,
    context: &FileResolutionContext,
    digests: &mut BTreeMap<String, String>,
) -> Result<(NamespaceMember, GlobalDeclaration), Failed> {
    let loaded = load_yaml_document(text, location).ok();
    let position = |field: &str| {
        loaded.as_ref().and_then(|loaded| {
            loaded.byte_range(&locating_problem(&[field.to_string()])).map(|range| line_column(text, range.start))
        })
    };
    let here = |at: Option<SourcePosition>| super::locate::Site { file: location.to_path_buf(), at };
    // A member is navigated to at its key, as the parser located it, in
    // block and flow (`$schema: { a: … }`) mappings alike, quoted or not.
    let member_position = |key: &str| {
        loaded.as_ref().and_then(|loaded| {
            loaded
                .positions
                .exact_offset(&["$schema".to_string()], Some(key))
                .map(|start| line_column(text, start + loaded.offset))
        })
    };
    let identity = |document: &simplified_schema::NamespaceSchemaDocument| NamespaceMember {
        namespace: document.namespace.clone(),
        path: path.to_string(),
        location: location.to_path_buf(),
        at: position("namespace"),
        extend: document.extend,
        members: document.schema.properties.keys().map(|key| (key.clone(), member_position(key))).collect(),
    };
    // `md schema validate` and DMLS run `prepare_namespace_document`: this
    // resolution and the check of unused `types`, which registration makes
    // of every member kind at once (`declared_types`) and an embedded host
    // may defer. The reserved-name rules below are this host's.
    let (prepared, reads) = bundle::with(sources, || {
        simplified_schema::resolve::resolve_namespace_document(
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
        Ok(None) => {
            let message = "the file is not a namespace schema (`kind: namespace-schema`)".to_string();
            return Err((None, vec![(here(None), RegistrationReason::NotANamespaceSchema, message)]));
        }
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
                NamespaceDocumentError::Invalid(error)
                | NamespaceDocumentError::Unresolved(error)
                | NamespaceDocumentError::UnresolvedTypes(error) => {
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
            // Only an invalid envelope leaves the name and members unread;
            // an undeclared category is found after they are read.
            let member = match &error {
                NamespaceDocumentError::Invalid(error) if !matches!(error, simplified_schema::SchemaError::NamespaceCategory(_)) => None,
                NamespaceDocumentError::Invalid(_)
                | NamespaceDocumentError::Unresolved(_)
                | NamespaceDocumentError::UnresolvedTypes(_)
                | NamespaceDocumentError::NotOneObject => {
                    simplified_schema::parse_namespace_schema_document(text, location).ok().flatten().map(|document| identity(&document))
                }
            };
            let (failure, behind) = match &error {
                NamespaceDocumentError::Invalid(schema) => ("envelope", Some(schema)),
                NamespaceDocumentError::Unresolved(schema) | NamespaceDocumentError::UnresolvedTypes(schema) => {
                    ("unresolved_schema", Some(schema))
                }
                NamespaceDocumentError::NotOneObject => ("not_one_object", None),
            };
            let (cause, parser_message, grammar) = behind.map(super::schema_cause).map_or((None, None, None), |(cause, quoted, grammar)| (Some(cause), quoted, grammar));
            let category = match &error {
                NamespaceDocumentError::Invalid(simplified_schema::SchemaError::NamespaceCategory(category)) => Some(category.clone()),
                _ => None,
            };
            let reason = RegistrationReason::NamespaceInvalid { failure, cause, parser_message, grammar, category };
            return Err((member, vec![(site, reason, error.to_string())]));
        }
    };
    let member = identity(&prepared.document);
    if prepared.document.extend {
        return prepare_extension(prepared, text, member, &here, &position, &member_position);
    }
    let (name, at) = (member.namespace.clone(), member.at.clone());
    if let Err(error) = check_root(&name) {
        let message = if name == CURRENT_ROOT {
            format!("namespace `{name}` cannot be declared: {error}; write `extend: true` to add members to it")
        } else {
            format!("namespace `{name}` cannot be declared: {error}")
        };
        let reason = RegistrationReason::NamespaceNameInvalid { namespace: name.clone() };
        return Err((Some(member), vec![(here(at), reason, message)]));
    }
    if name == NULL_ROOT {
        let message = "namespace `null` cannot be declared: `null` is the null literal".to_string();
        return Err((Some(member), vec![(here(at), RegistrationReason::NamespaceReserved { namespace: name.clone() }, message)]));
    }
    if DARKMATTER_GLOBALS.iter().any(|global| global.name == name.as_str()) {
        let message = format!("namespace `{name}` cannot be declared: `{name}` is a Darkmatter global");
        return Err((Some(member), vec![(here(at), RegistrationReason::NamespaceReserved { namespace: name.clone() }, message)]));
    }
    let (document, shape, resolved) = (prepared.document, prepared.shape, prepared.resolved);
    let definition = PropertyDef::Single(PropertyAtom {
        ty: TypeExpr::InlineObject(shape),
        is_array: false,
        constraints: Vec::new(),
        array_constraints: Vec::new(),
        description: document.description.clone(),
    });
    let declaration = GlobalDeclaration::new(name, definition, resolved.definitions).with_categories(document.categories);
    Ok((member, declaration))
}

/// The declaration of `member`, an extension (`extend: true`): only of
/// `current`, written as named members, none of them built in. A refusal
/// keeps `member`.
fn prepare_extension(
    prepared: simplified_schema::resolve::PreparedNamespaceDocument,
    text: &str,
    member: NamespaceMember,
    here: &dyn Fn(Option<SourcePosition>) -> super::locate::Site,
    position: &dyn Fn(&str) -> Option<SourcePosition>,
    member_position: &dyn Fn(&str) -> Option<SourcePosition>,
) -> Result<(NamespaceMember, GlobalDeclaration), Failed> {
    let name = prepared.document.namespace.clone();
    if name != CURRENT_ROOT {
        return Err((
            Some(member),
            vec![(
                here(position("extend")),
                RegistrationReason::ExtendNotCurrent { namespace: name.clone() },
                format!("`extend: true` is accepted only for `{CURRENT_ROOT}`; `{name}` cannot be extended"),
            )],
        ));
    }
    let authored = &prepared.document.schema;
    // Membership must be enumerable from the authored keys, so every
    // collision is with a key the author wrote, never an expanded import.
    if authored.composition.is_some() {
        let at = member_position("$extends").or_else(|| position("$schema"));
        return Err((
            Some(member),
            vec![(
                here(at),
                RegistrationReason::ExtensionNotByName,
                format!("the extension of `{CURRENT_ROOT}` must list its members by name; a root spread or `$extends` is not allowed"),
            )],
        ));
    }
    if !authored.pattern_keys.is_empty() {
        let key = authored_keys(text).into_iter().find(|key| key.starts_with('<')).unwrap_or_default();
        return Err((
            Some(member),
            vec![(
                here(member_position(&key).or_else(|| position("$schema"))),
                RegistrationReason::ExtensionPatternKey { member_name: key.clone() },
                format!("the extension of `{CURRENT_ROOT}` declares the pattern key `{key}`; every member must be named"),
            )],
        ));
    }
    let base = GlobalCatalog::darkmatter().global(CURRENT_ROOT).and_then(GlobalDeclaration::shape);
    let redeclared: Vec<Refused> = member
        .members
        .iter()
        .filter(|(key, _)| base.is_some_and(|base| base.properties.contains_key(key.as_str())))
        .map(|(key, key_at)| {
            (
                here(key_at.clone()),
                RegistrationReason::BuiltinMemberRedeclared { member_name: key.clone() },
                format!("`{CURRENT_ROOT}.{key}` is a built-in member; an extension adds members and never redeclares one"),
            )
        })
        .collect();
    if !redeclared.is_empty() {
        return Err((Some(member), redeclared));
    }
    let definition = PropertyDef::Single(PropertyAtom {
        ty: TypeExpr::InlineObject(prepared.shape),
        is_array: false,
        constraints: Vec::new(),
        array_constraints: Vec::new(),
        description: prepared.document.description.clone(),
    });
    let declaration = GlobalDeclaration::new(name.clone(), definition, prepared.resolved.definitions)
        .with_categories(prepared.document.categories);
    if let Err(message) = check_current_extension(&declaration) {
        return Err((Some(member), vec![(here(position("$schema")), RegistrationReason::ExtensionNotByName, message)]));
    }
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
