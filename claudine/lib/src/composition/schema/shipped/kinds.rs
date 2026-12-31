//! The `kind: yaml-schema` members of Claudine's inventory in its shipped
//! artifact: preparing them from text ([`prepare_kinds`]), accepting their
//! records, and serving them ([`registered_kind`], [`formal_sequence_kind`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};
use simplified_schema::resolve::{DefaultFiles, ResolvedSchema};
use simplified_schema::shipped::{Acceptance, Digest, RecordError, SectionError};
use simplified_schema::simplified::DefinitionTable;
use simplified_schema::{SchemaOrigin, SchemaRoot};

use super::pool::{JsonPool, PoolAccess, TypedPool, restore_definitions, restore_json_schema};
use super::{native_path, portable_path, registry};
use crate::composition::inventory::{self, MemberKind};

/// One prepared `kind: yaml-schema` member: what a document of its kinds is
/// validated against, and the rest of what its text resolves to. `D` is how
/// its definitions are held, as in [`RegisteredTriggerRecord`](super::RegisteredTriggerRecord).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "D: Deserialize<'de>"))]
pub struct KindRecord<D = DefinitionTable> {
    /// The member's bundle path (`schemas/formal-sequence-file.yaml`), its
    /// provenance.
    pub path: String,
    /// The kinds its `$schema` claims, in first-declared order.
    pub kinds: Vec<String>,
    /// The lowered JSON Schema of its `$schema`, an object. In the artifact
    /// its root `$defs` is the ordered list of its entries' digests in the
    /// `json_schema_definitions` pool.
    pub json_schema: serde_json::Value,
    /// The parsed `$schema`.
    pub simplified: SchemaRoot,
    /// The named types `simplified` reaches by reference, in allocation
    /// order.
    pub definitions: D,
    /// The bundle files its named-type imports read, sorted, spelled as
    /// [`DefaultFileRecord::file`](super::DefaultFileRecord::file).
    pub imports: Vec<String>,
    /// The properties whose imported default each bundle file declares, by
    /// that file (spelled as in `imports`).
    pub default_files: BTreeMap<String, Vec<Vec<String>>>,
}

/// An accepted [`KindRecord`], ready to validate with.
#[derive(Debug)]
pub struct PreparedKind {
    /// [`KindRecord::path`].
    pub path: String,
    /// [`KindRecord::kinds`].
    pub kinds: Vec<String>,
    /// [`KindRecord::json_schema`], shared by every validator built from it.
    pub json_schema: Arc<serde_json::Value>,
    simplified: SchemaRoot,
    definitions: Arc<DefinitionTable>,
    imports: Vec<PathBuf>,
    default_files: DefaultFiles,
}

impl PreparedKind {
    fn of(record: KindRecord) -> Self {
        Self {
            path: record.path,
            kinds: record.kinds,
            json_schema: Arc::new(record.json_schema),
            simplified: record.simplified,
            definitions: Arc::new(record.definitions),
            imports: record.imports.iter().map(|file| native_path(file)).collect(),
            default_files: record
                .default_files
                .into_iter()
                .flat_map(|(file, properties)| properties.into_iter().map(move |property| (property, native_path(&file))))
                .collect(),
        }
    }

    /// What the member's text resolves to inside the inventory's bundle.
    #[must_use]
    pub fn resolved(&self) -> ResolvedSchema {
        let location = native_path(&format!("<{}>/{}", inventory::BUNDLE_NAME, self.path));
        ResolvedSchema {
            simplified: Some(self.simplified.clone()),
            definitions: Arc::clone(&self.definitions),
            json_schema: (*self.json_schema).clone(),
            origin: SchemaOrigin::referenced_file(location.clone()),
            imports: self.imports.clone(),
            examples: Vec::new(),
            referenced_files: vec![location],
            searched: Vec::new(),
            advisories: Vec::new(),
            default_files: self.default_files.clone(),
            contested_defaults: Default::default(),
        }
    }
}

/// The process registry's prepared `yaml-schema` member at bundle path
/// `path`, which [`claudine_hosts`](super::super::bundle::claudine_hosts) serves to
/// registration on the terms of [`registered_payload`](super::registered_payload). The member's
/// published text may carry `list-rendering`, which no part of a resolved
/// `$schema` reflects.
pub fn registered_kind(path: &str) -> Option<ResolvedSchema> {
    registry().kinds().iter().find(|kind| kind.path == path).map(PreparedKind::resolved)
}

pub(super) fn accept_kinds(
    _: &Acceptance<'_>,
    records: Vec<KindRecord<Vec<Digest>>>,
    typed: &PoolAccess<'_, TypedPool>,
    json: &PoolAccess<'_, JsonPool>,
) -> Result<Vec<PreparedKind>, SectionError> {
    let expected: Vec<String> = inventory::members_of(MemberKind::YamlSchema).map(|member| member.bundle_path()).collect();
    if records.len() != expected.len() {
        return Err(RecordError::new("", format!("{} kinds are recorded, {} are compiled in", records.len(), expected.len())).into());
    }
    records
        .into_iter()
        .zip(expected)
        .enumerate()
        .map(|(index, (mut record, path))| {
            let at = format!("/{index}");
            if record.path != path {
                return Err(RecordError::new(format!("{at}/path"), format!("`{}` is recorded where `{path}` belongs", record.path)).into());
            }
            if !record.json_schema.is_object() {
                return Err(RecordError::new(format!("{at}/json_schema"), "a kind lowers to a JSON Schema object").into());
            }
            if record.kinds.is_empty() {
                return Err(RecordError::new(format!("{at}/kinds"), "a kind definition claims at least one kind").into());
            }
            restore_json_schema(&mut record.json_schema, &format!("{at}/json_schema"), json)?;
            let definitions = restore_definitions(&record.definitions, &format!("{at}/definitions"), typed)?;
            Ok(PreparedKind::of(KindRecord {
                path: record.path,
                kinds: record.kinds,
                json_schema: record.json_schema,
                simplified: record.simplified,
                definitions,
                imports: record.imports,
                default_files: record.default_files,
            }))
        })
        .collect()
}

/// Prepares every `yaml-schema` member of the inventory from its embedded
/// bytes inside the inventory's bundle scope, as a reader of the published
/// bundle prepares it, and returns its record.
///
/// ## Errors
///
/// A message naming the first member that does not prepare, claims no kind,
/// or resolves to something the record does not hold.
pub fn prepare_kinds() -> Result<Vec<KindRecord>, String> {
    use simplified_schema::yaml_documents::{RegisteredDefinition, RegisteredSource};
    let sources = inventory::bundle_sources();
    let context = inventory::bundle_context();
    inventory::members_of(MemberKind::YamlSchema)
        .map(|member| {
            let path = member.bundle_path();
            let location = sources.path_of(&path).ok_or_else(|| format!("`{path}` is not a bundle member"))?;
            let (resolved, _) = simplified_schema::resolve::bundle::with(sources, || {
                simplified_schema::resolve::prepare_yaml_schema_text(
                    &location,
                    member.text,
                    &[],
                    &context,
                    darkmatter::markdown::schemas::shipped_sources(),
                )
            });
            let resolved = resolved.map_err(|error| format!("`{path}` does not prepare: {error}"))?;
            let source = RegisteredSource { host: crate::composition::registration::HOST_ID.to_string(), path: path.clone(), file: location.clone() };
            let definition =
                RegisteredDefinition::new(source, member.text, resolved, path.clone()).map_err(|error| format!("`{path}` claims no kind: {error}"))?;
            let kinds = definition.definition().kinds().to_vec();
            kind_record(path, &location, kinds, definition.definition().resolved())
        })
        .collect()
}

/// The record of the member at `path` (`location` in the bundle), which
/// resolved to `resolved` and claims `kinds`. Refuses whatever
/// [`PreparedKind::resolved`] could not restore.
fn kind_record(path: String, location: &Path, kinds: Vec<String>, resolved: &ResolvedSchema) -> Result<KindRecord, String> {
    let ResolvedSchema {
        simplified,
        definitions,
        json_schema,
        origin,
        imports,
        examples,
        referenced_files,
        searched,
        advisories,
        default_files,
        contested_defaults,
    } = resolved;
    let Some(simplified) = simplified else { return Err(format!("`{path}` has no SimplifiedSchema form")) };
    if *origin != SchemaOrigin::referenced_file(location) || referenced_files.as_slice() != [location] {
        return Err(format!("`{path}` does not resolve as its own file"));
    }
    if !(examples.is_empty() && searched.is_empty() && advisories.is_empty() && contested_defaults.is_empty()) {
        return Err(format!("`{path}` resolves with examples, searched locations, advisories, or contested defaults, which the artifact does not record"));
    }
    let portable = |file: &PathBuf| portable_path(file).ok_or_else(|| format!("`{path}` names a file that is not UTF-8"));
    let mut by_file: BTreeMap<String, Vec<Vec<String>>> = BTreeMap::new();
    for (property, file) in default_files {
        by_file.entry(portable(file)?).or_default().push(property.clone());
    }
    Ok(KindRecord {
        kinds,
        json_schema: json_schema.clone(),
        simplified: simplified.clone(),
        definitions: (**definitions).clone(),
        imports: imports.iter().map(portable).collect::<Result<_, _>>()?,
        default_files: by_file,
        path,
    })
}

/// [`prepare_kinds`], once per process: the fallback when the shipped
/// artifact's entry was refused.
pub(super) fn kinds_from_sources() -> &'static [PreparedKind] {
    static KINDS: OnceLock<Vec<PreparedKind>> = OnceLock::new();
    KINDS.get_or_init(|| {
        darkmatter::note_work!(ShippedRuntimePreparation);
        prepare_kinds()
            .unwrap_or_else(|error| panic!("Claudine's YAML kinds must prepare: {error}"))
            .into_iter()
            .map(PreparedKind::of)
            .collect()
    })
}

/// The prepared kind that claims `kind: sequence`
/// (`schemas/formal-sequence-file.yaml`).
///
/// ## Panics
///
/// When no inventory member claims `sequence`: a build defect a test
/// catches.
pub fn formal_sequence_kind() -> &'static PreparedKind {
    registry()
        .kinds()
        .iter()
        .find(|kind| kind.kinds.iter().any(|claimed| claimed == "sequence"))
        .expect("Claudine's inventory defines `kind: sequence`")
}
