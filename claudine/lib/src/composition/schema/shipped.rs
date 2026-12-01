//! Claudine's shipped artifact: the prepared form of its registration
//! inventory.
//!
//! Claudine compiles in the files under `claudine/registration/`
//! ([`crate::composition::inventory`]). Preparing them (resolving and
//! lowering each trigger payload, checking it merges and compiles, preparing
//! the namespace catalog and the YAML kind definitions) used to run on first
//! use in every process. The checked-in artifact,
//! `claudine/lib/generated/shipped.json`, holds the result; [`registry`]
//! loads it once per process through the shared mechanism
//! ([`simplified_schema::shipped`]) after proving it describes exactly the
//! compiled inventory, the current Simplified Schema and Darkmatter
//! artifacts it was built over, and this crate's [`PREPARATION_REVISION`].
//!
//! Each payload member is a section decoded on first read. The complete
//! definitions the records reach are stored once each, in two pools
//! (`typed_definitions` and `json_schema_definitions`), and every record
//! names them in order by [`Digest`]; a view reads a pool only when one of
//! its records names an entry ([`PooledPayload`]). A refused artifact,
//! section, or pool a view depends on is never used; its consumer prepares
//! from the compiled text instead:
//!
//! | View | Consumer | Fallback |
//! | --- | --- | --- |
//! | [`Registry::registered`] | [`registered_payload`], served to [`claudine_hosts`](super::bundle::claudine_hosts)'s profile | registration prepares the trigger's payload |
//! | [`Registry::globals`] | [`claudine_globals`](super::globals::claudine_globals) | the namespace members prepared ([`prepare_namespace_catalog`]) |
//! | [`Registry::kinds`] | [`formal_sequence_kind`] | the `yaml-schema` members prepared ([`prepare_kinds`]) |
//!
//! Every record keeps its member's bundle path (`schemas/seq.yaml`) as its
//! provenance. Regenerate with `just shipped-schemas` from the repository
//! root after editing `claudine/registration/` or the code that prepares
//! it; see `claudine/docs/topics/schemas.md`.

use std::sync::OnceLock;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use darkmatter::markdown::schemas::catalog::{GlobalCatalog, GlobalCatalogRecord};
use darkmatter::markdown::schemas::shipped::{self as darkmatter_shipped, FreshDarkmatter};
use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;
use simplified_schema::embedded::EmbeddedDocument;
use simplified_schema::shipped::{
    self as mechanism, Acceptance, AcceptedArtifact, ArtifactDescriptor, CanonicalDigestRecord, Digest, FreshLower,
    LowerArtifact, RecordError, Refusal, Section, SectionError, Sections,
};
use simplified_schema::simplified::{DefKey, Definition, DefinitionTable};
use simplified_schema::triggers::assemble::ResolvedPayload;
use simplified_schema::SchemaShape;

use super::globals::{CLAUDINE_GLOBALS, HOST_CATALOG_IDENTITY, globals_from_sources, prepare_namespace_catalog};
use crate::composition::inventory::{self, MemberKind};

/// The owner name in Claudine's artifact header.
pub const OWNER: &str = "claudine";

/// Claudine's preparation revision. Increment it whenever code changes what
/// the shipped sources prepare to (a record's shape, or how the bundle or the
/// host catalog is prepared), then run `just shipped-schemas`.
pub const PREPARATION_REVISION: u32 = 8;

/// The artifact's repository-relative path.
pub const ARTIFACT_PATH: &str = "claudine/lib/generated/shipped.json";

/// The command that regenerates every shipped artifact, from the repository
/// root.
pub const REGENERATE_COMMAND: &str = "just shipped-schemas";

/// The checked-in artifact compiled into this build.
pub const ARTIFACT: &[u8] = include_bytes!("../../../generated/shipped.json");

/// Every compiled-in text Claudine's preparation reads, by virtual path:
/// every inventory member as `claudine/registration/{path}`. A change to any
/// member's bytes makes the artifact stale.
pub fn sources() -> &'static [EmbeddedDocument<'static>] {
    static PATHS: OnceLock<Vec<(String, &'static str)>> = OnceLock::new();
    static SOURCES: OnceLock<Vec<EmbeddedDocument<'static>>> = OnceLock::new();
    SOURCES.get_or_init(|| {
        let paths = PATHS.get_or_init(|| {
            inventory::members().iter().map(|member| (source_identity(member.path), member.text)).collect()
        });
        paths.iter().map(|(path, text)| EmbeddedDocument { path, text }).collect()
    })
}

/// The source identity of inventory member `path` in the artifact header.
fn source_identity(path: &str) -> String {
    format!("{}/{path}", inventory::SOURCE_DIR)
}

/// What Claudine's artifact must describe over `sources` and the lower
/// artifact states `lower` (Simplified Schema's, then Darkmatter's).
pub fn descriptor_over<'a>(sources: &'a [EmbeddedDocument<'a>], lower: &'a [LowerArtifact]) -> ArtifactDescriptor<'a> {
    ArtifactDescriptor {
        owner: OWNER,
        preparation_revision: PREPARATION_REVISION,
        sources,
        dependencies: lower,
        configuration: &[],
    }
}

/// The complete prepared payload: what preparation produces, what the
/// fallbacks read, and what a served view equals. The artifact stores it
/// pooled ([`PooledPayload`]).
#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClaudinePayload {
    /// Each trigger member's payload as registration prepares it, in
    /// bundle-path order.
    pub registered: Vec<RegisteredTriggerRecord>,
    /// The host catalog, prepared from the inventory's namespace members.
    pub globals: GlobalCatalogRecord,
    /// The inventory's `yaml-schema` members, prepared, in bundle-path order.
    pub kind_definitions: Vec<KindRecord>,
}

/// One prepared `kind: yaml-schema` member: what a document of its kinds is
/// validated against.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KindRecord {
    /// The member's bundle path (`schemas/formal-sequence-file.yaml`), its
    /// provenance.
    pub path: String,
    /// The kinds its `$schema` claims, in first-declared order.
    pub kinds: Vec<String>,
    /// The lowered JSON Schema of its `$schema`, an object. In the artifact
    /// its root `$defs` is the ordered list of its entries' digests in the
    /// `json_schema_definitions` pool.
    pub json_schema: serde_json::Value,
}

/// One trigger member's registered payload. `D` is how its definitions are
/// held: the complete [`DefinitionTable`], or in the artifact the ordered
/// digests of its entries in the `typed_definitions` pool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, bound(deserialize = "D: Deserialize<'de>"))]
pub struct RegisteredTriggerRecord<D = DefinitionTable> {
    /// The member's bundle path (`schemas/composition.yaml`), its provenance.
    pub path: String,
    /// Its prepared payload; `null` for a matcher-only trigger.
    #[serde(deserialize_with = "simplified_schema::shipped::present")]
    pub payload: Option<RegisteredPayloadRecord<D>>,
}

/// A registered trigger payload, resolved and checked inside the embedded
/// bundle: an object schema or a root union of object schemas.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegisteredPayloadRecord<D = DefinitionTable> {
    /// The lowered JSON Schema. In the artifact its root `$defs` is the
    /// ordered list of its entries' digests in the `json_schema_definitions`
    /// pool.
    pub json_schema: serde_json::Value,
    /// The object payload's shape; `null` for a root union or a payload with
    /// no SimplifiedSchema projection.
    #[serde(deserialize_with = "simplified_schema::shipped::present")]
    pub shape: Option<SchemaShape>,
    /// A root union's inline arms; `null` for an object payload.
    #[serde(deserialize_with = "simplified_schema::shipped::present")]
    pub union_arms: Option<Vec<SchemaShape>>,
    /// The cyclic named types the payload reaches, in allocation order.
    pub definitions: D,
    /// The bundle file declaring each imported default, by property path.
    pub default_files: Vec<DefaultFileRecord>,
    /// The canonical digest of `json_schema`.
    pub digest: CanonicalDigestRecord,
}

/// One entry of a payload's imported-default files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DefaultFileRecord {
    /// The object-property path of the defaulted property.
    pub property: Vec<String>,
    /// The declaring file's virtual path with `/` separators on every
    /// platform (`<claudine>/schemas/shared.yaml`).
    pub file: String,
}

/// `path` spelled with `/` separators, so the artifact's bytes do not depend
/// on the platform that generated it.
fn portable_path(path: &std::path::Path) -> Option<String> {
    let parts = path.components().map(|part| part.as_os_str().to_str()).collect::<Option<Vec<_>>>()?;
    Some(parts.join("/"))
}

/// A [`portable_path`] spelling as this platform's path: the value uncached
/// preparation produces.
fn native_path(portable: &str) -> PathBuf {
    portable.split('/').collect()
}

/// An accepted [`KindRecord`], ready to validate with.
#[derive(Debug)]
pub struct PreparedKind {
    /// [`KindRecord::path`].
    pub path: String,
    /// [`KindRecord::kinds`].
    pub kinds: Vec<String>,
    /// [`KindRecord::json_schema`], shared by every validator built from it.
    pub json_schema: std::sync::Arc<serde_json::Value>,
}

/// The `typed_definitions` pool, accepted: each typed `[key, definition]`
/// pair by its digest, in artifact order.
type TypedPool = IndexMap<Digest, (DefKey, Definition)>;

/// The `json_schema_definitions` pool, accepted: each `[$defs key, body]`
/// pair by its digest, in artifact order.
type JsonPool = IndexMap<Digest, (String, Value)>;

/// An accepted artifact's entries, one [`Section`] per payload member.
/// `registered` depends on both pools and `kinds` on the JSON pool, each
/// only once a record names an entry; a pool and `globals` depend on
/// nothing, so every section caches its own result (or the refusal of the
/// pool it needed) once.
struct Prepared {
    registered: Section<HashMap<String, Option<ResolvedPayload>>>,
    globals: Section<GlobalCatalog>,
    kinds: Section<Vec<PreparedKind>>,
    typed_definitions: Section<TypedPool>,
    json_schema_definitions: Section<JsonPool>,
}

impl Prepared {
    fn registered(&self) -> Result<&HashMap<String, Option<ResolvedPayload>>, &Refusal> {
        self.registered.get_with_dependencies(|acceptance, records| {
            accept_registered(acceptance, records, &|| self.typed_definitions(), &|| self.json_schema_definitions())
        })
    }

    fn globals(&self) -> Result<&GlobalCatalog, &Refusal> {
        self.globals.get(accept_globals)
    }

    fn kinds(&self) -> Result<&Vec<PreparedKind>, &Refusal> {
        self.kinds.get_with_dependencies(|acceptance, records| accept_kinds(acceptance, records, &|| self.json_schema_definitions()))
    }

    fn typed_definitions(&self) -> Result<&TypedPool, &Refusal> {
        self.typed_definitions.get(accept_typed_pool)
    }

    fn json_schema_definitions(&self) -> Result<&JsonPool, &Refusal> {
        self.json_schema_definitions.get(accept_json_pool)
    }
}

/// Claudine's loaded artifact, or why it was refused. Every view returns the
/// accepted entry, or its consumer's preparation from text when the artifact,
/// or that entry's section, was refused.
pub struct Registry {
    artifact: Result<AcceptedArtifact<Prepared>, Refusal>,
}

impl Registry {
    /// Loads `bytes` as Claudine's artifact over the process's Simplified
    /// Schema and Darkmatter artifacts.
    pub fn load(bytes: Option<&[u8]>) -> Self {
        Self::load_over(
            bytes,
            [
                simplified_schema::shipped::registry::registry().as_dependency(),
                darkmatter_shipped::registry().as_dependency(),
            ],
        )
    }

    /// Loads `bytes` as Claudine's artifact over the lower artifact states
    /// `lower`, Simplified Schema's then Darkmatter's (tests inject a refused
    /// or changed one). Nothing past the header and the payload's member list
    /// is decoded here, and nothing is prepared from text, even on a refusal.
    pub fn load_over(bytes: Option<&[u8]>, lower: [LowerArtifact; 2]) -> Self {
        let artifact = mechanism::accept_deferred(&descriptor_over(sources(), &lower), bytes, accept_sections);
        if let Err(refusal) = &artifact {
            tracing::debug!(owner = OWNER, %refusal, "shipped artifact refused; preparing compiled sources on use");
        }
        Self { artifact }
    }

    /// Why the artifact was refused, or `None` when its header and member
    /// list were accepted. A section can still be refused when first read
    /// ([`Self::check_all`]).
    pub fn refusal(&self) -> Option<&Refusal> {
        self.artifact.as_ref().err()
    }

    /// Reads every section, both pools included, through the accessors the
    /// views use, and returns the first refusal: the artifact's, or the first
    /// section's in payload order. A view refused because a pool it names
    /// was refused reports that pool's refusal unchanged.
    ///
    /// ## Errors
    ///
    /// The first [`Refusal`].
    pub fn check_all(&self) -> Result<(), Refusal> {
        let prepared = match &self.artifact {
            Ok(accepted) => accepted.payload(),
            Err(refusal) => return Err(refusal.clone()),
        };
        // Every section is read, even after a refusal, so each caches its
        // result as a view's first read would.
        let refusals = [
            prepared.registered().err(),
            prepared.globals().err(),
            prepared.kinds().err(),
            prepared.typed_definitions().err(),
            prepared.json_schema_definitions().err(),
        ];
        match refusals.into_iter().flatten().next() {
            Some(refusal) => Err(refusal.clone()),
            None => Ok(()),
        }
    }

    fn accepted(&self) -> Option<&Prepared> {
        self.artifact.as_ref().ok().map(AcceptedArtifact::payload)
    }

    /// The accepted registered payloads, by trigger bundle path (`None`
    /// for a matcher-only trigger); `None` when the artifact or the section
    /// was refused, so registration prepares each payload.
    pub fn registered(&self) -> Option<&HashMap<String, Option<ResolvedPayload>>> {
        self.accepted()?.registered().ok()
    }

    /// This registry's prepared payload of the trigger at bundle path
    /// `path`; `None` when the artifact or its section was refused, or for a
    /// matcher-only trigger, so registration prepares it from text.
    pub fn registered_payload(&self, path: &str) -> Option<ResolvedPayload> {
        self.registered()?.get(path)?.clone()
    }

    /// Claudine's host catalog.
    ///
    /// ## Panics
    ///
    /// When the accepted entry is unavailable and the namespace members do
    /// not prepare: a build defect a test catches.
    pub fn globals(&self) -> &GlobalCatalog {
        match self.accepted().map(Prepared::globals) {
            Some(Ok(catalog)) => catalog,
            _ => globals_from_sources(),
        }
    }

    /// The inventory's prepared `yaml-schema` members.
    ///
    /// ## Panics
    ///
    /// When the accepted entry is unavailable and the members do not
    /// prepare: a build defect a test catches.
    pub fn kinds(&self) -> &[PreparedKind] {
        match self.accepted().map(Prepared::kinds) {
            Some(Ok(kinds)) => kinds,
            _ => kinds_from_sources(),
        }
    }
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Registry").field("refusal", &self.refusal()).finish_non_exhaustive()
    }
}

/// The process registry, loaded from [`ARTIFACT`] on first use.
pub fn registry() -> &'static Registry {
    static REGISTRY: OnceLock<Registry> = OnceLock::new();
    REGISTRY.get_or_init(|| Registry::load(Some(ARTIFACT)))
}

/// The process registry's prepared payload of the trigger at bundle path
/// `path`, which [`claudine_hosts`](super::bundle::claudine_hosts) serves to
/// registration; `None` when the artifact or its section was refused, or for
/// a matcher-only trigger, so registration prepares it from text. The
/// artifact describes exactly the compiled inventory, so a served payload
/// was prepared from the bytes the profile verifies.
pub fn registered_payload(path: &str) -> Option<ResolvedPayload> {
    registry().registered_payload(path)
}

fn accept_sections(_: &Acceptance<'_>, sections: &mut Sections) -> Result<Prepared, RecordError> {
    Ok(Prepared {
        registered: sections.take("registered")?,
        globals: sections.take("globals")?,
        kinds: sections.take("kind_definitions")?,
        typed_definitions: sections.take("typed_definitions")?,
        json_schema_definitions: sections.take("json_schema_definitions")?,
    })
}

/// A pool section's accessor, read only when a record names an entry.
type PoolAccess<'a, P> = dyn Fn() -> Result<&'a P, &'a Refusal> + 'a;

/// One pool entry as the artifact holds it: the digest of its exact bytes
/// in the artifact, and its decoded value. The bytes are hashed as written,
/// so verifying an entry never re-serializes it.
struct FingerprintedEntry<T> {
    digest: Digest,
    value: T,
}

impl<'de, T: serde::de::DeserializeOwned> Deserialize<'de> for FingerprintedEntry<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = <&'de RawValue>::deserialize(deserializer)?;
        let digest = Digest::of(raw.get().as_bytes());
        let value = serde_json::from_str(raw.get()).map_err(serde::de::Error::custom)?;
        Ok(Self { digest, value })
    }
}

/// Accepts a pool: every entry's key is the digest of its bytes.
fn accept_pool<T>(entries: IndexMap<Digest, FingerprintedEntry<T>>) -> Result<IndexMap<Digest, T>, RecordError> {
    entries
        .into_iter()
        .map(|(digest, entry)| {
            if entry.digest != digest {
                return Err(RecordError::new(
                    format!("/{digest}"),
                    format!("the entry's bytes digest to `{}`, not its key", entry.digest),
                ));
            }
            Ok((digest, entry.value))
        })
        .collect()
}

fn accept_typed_pool(_: &Acceptance<'_>, entries: IndexMap<Digest, FingerprintedEntry<(DefKey, Definition)>>) -> Result<TypedPool, RecordError> {
    accept_pool(entries)
}

fn accept_json_pool(_: &Acceptance<'_>, entries: IndexMap<Digest, FingerprintedEntry<(String, Value)>>) -> Result<JsonPool, RecordError> {
    check_lowered_bodies(accept_pool(entries)?)
}

/// Refuses a lowered definition body that is not a JSON Schema.
fn check_lowered_bodies(pool: JsonPool) -> Result<JsonPool, RecordError> {
    for (digest, (_, body)) in &pool {
        if !(body.is_object() || body.is_boolean()) {
            return Err(RecordError::new(format!("/{digest}/1"), "a lowered definition is a JSON Schema object or boolean"));
        }
    }
    Ok(pool)
}

/// A pool accessor's refusal as the depending section's: unchanged.
fn dependency(refusal: &Refusal) -> SectionError {
    SectionError::Dependency(refusal.clone())
}

/// Restores the root `$defs` of `schema` (at `at` in its section) from its
/// ordered digest list: absent stays absent, `[]` needs no pool and becomes
/// `{}`, and each digest's `[key, body]` pair is inserted in list order.
fn restore_json_schema(schema: &mut Value, at: &str, pool: &PoolAccess<'_, JsonPool>) -> Result<(), SectionError> {
    let Some(slot) = schema.get_mut("$defs") else { return Ok(()) };
    let Value::Array(references) = slot else {
        return Err(RecordError::new(format!("{at}/$defs"), "a root `$defs` is a list of pool digests").into());
    };
    let mut definitions = serde_json::Map::with_capacity(references.len());
    if !references.is_empty() {
        let pool = pool().map_err(dependency)?;
        for (index, reference) in references.iter().enumerate() {
            let entry_at = format!("{at}/$defs/{index}");
            let digest = Digest::deserialize(reference).map_err(|error| RecordError::new(entry_at.clone(), error.to_string()))?;
            let (key, body) = pool
                .get(&digest)
                .ok_or_else(|| RecordError::new(entry_at.clone(), format!("no `json_schema_definitions` entry has digest `{digest}`")))?;
            if definitions.insert(key.clone(), body.clone()).is_some() {
                return Err(RecordError::new(entry_at, format!("`$defs` key `{key}` is restored twice")).into());
            }
        }
    }
    *slot = Value::Object(definitions);
    Ok(())
}

/// Rebuilds a typed definition table (at `at` in its section) from its
/// ordered digest list; `[]` needs no pool.
fn restore_definitions(references: &[Digest], at: &str, pool: &PoolAccess<'_, TypedPool>) -> Result<DefinitionTable, SectionError> {
    if references.is_empty() {
        return Ok(DefinitionTable::default());
    }
    let pool = pool().map_err(dependency)?;
    let entries = references
        .iter()
        .enumerate()
        .map(|(index, digest)| {
            pool.get(digest).cloned().ok_or_else(|| {
                RecordError::new(format!("{at}/{index}"), format!("no `typed_definitions` entry has digest `{digest}`"))
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    DefinitionTable::try_from_ordered_entries(entries)
        .map_err(|error| RecordError::new(format!("{at}/{}", error.index()), error.to_string()).into())
}

fn accept_registered(
    _: &Acceptance<'_>,
    records: Vec<RegisteredTriggerRecord<Vec<Digest>>>,
    typed: &PoolAccess<'_, TypedPool>,
    json: &PoolAccess<'_, JsonPool>,
) -> Result<HashMap<String, Option<ResolvedPayload>>, SectionError> {
    let expected: Vec<String> = inventory::members_of(MemberKind::Trigger).map(|member| member.bundle_path()).collect();
    if records.len() != expected.len() {
        return Err(RecordError::new("", format!("{} triggers are recorded, {} are compiled in", records.len(), expected.len())).into());
    }
    records
        .into_iter()
        .zip(expected)
        .enumerate()
        .map(|(index, (record, path))| {
            let at = format!("/{index}");
            if record.path != path {
                return Err(RecordError::new(format!("{at}/path"), format!("`{}` is recorded where `{path}` belongs", record.path)).into());
            }
            let Some(mut payload) = record.payload else { return Ok((path, None)) };
            if !payload.json_schema.is_object() {
                return Err(RecordError::new(format!("{at}/payload/json_schema"), "a payload lowers to a JSON Schema object").into());
            }
            if payload.union_arms.is_some() == payload.shape.is_some() {
                return Err(RecordError::new(
                    format!("{at}/payload"),
                    "a payload records an object shape or root-union arms, not both",
                )
                .into());
            }
            let digest = payload
                .digest
                .digest()
                .map_err(|message| RecordError::new(format!("{at}/payload/digest/revision"), message))?;
            restore_json_schema(&mut payload.json_schema, &format!("{at}/payload/json_schema"), json)?;
            let definitions = restore_definitions(&payload.definitions, &format!("{at}/payload/definitions"), typed)?;
            let resolved = ResolvedPayload {
                json_schema: Arc::new(payload.json_schema),
                shape: payload.shape.map(Arc::new),
                union_arms: payload.union_arms.map(Arc::from),
                definitions: Arc::new(definitions),
                dependencies: Vec::new(),
                searched: Vec::new(),
                advisories: Vec::new(),
                pending: None,
                digest: Some(digest),
                default_files: payload.default_files.into_iter().map(|entry| (entry.property, native_path(&entry.file))).collect(),
            };
            Ok((path, Some(resolved)))
        })
        .collect()
}

fn accept_globals(_: &Acceptance<'_>, record: GlobalCatalogRecord) -> Result<GlobalCatalog, RecordError> {
    if record.identity != HOST_CATALOG_IDENTITY {
        return Err(RecordError::new("/identity", format!("`{}` is not the host catalog", record.identity)));
    }
    let catalog = GlobalCatalog::from_host_record(record, CLAUDINE_GLOBALS)?;
    check_current_extension(&catalog).map_err(|message| RecordError::new("/current_extension", message))?;
    Ok(catalog)
}

/// The members Claudine's extension of `current` declares, in authored
/// order (`claudine/registration/current.yaml`).
pub const CURRENT_EXTENSION_MEMBERS: &[&str] = &["claudine_pid", "agent_pid"];

/// Claudine's catalog extends `current` with exactly
/// [`CURRENT_EXTENSION_MEMBERS`].
fn check_current_extension(catalog: &GlobalCatalog) -> Result<(), String> {
    let declared: Vec<&str> = catalog
        .current_extension()
        .and_then(|extension| extension.shape())
        .map(|shape| shape.properties.keys().map(String::as_str).collect())
        .ok_or("the host catalog records no extension of `current`")?;
    if declared != CURRENT_EXTENSION_MEMBERS {
        return Err(format!("the extension of `current` declares {declared:?}, not {CURRENT_EXTENSION_MEMBERS:?}"));
    }
    Ok(())
}

fn accept_kinds(
    _: &Acceptance<'_>,
    records: Vec<KindRecord>,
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
            Ok(PreparedKind { path: record.path, kinds: record.kinds, json_schema: std::sync::Arc::new(record.json_schema) })
        })
        .collect()
}

/// Prepares every `yaml-schema` member of the inventory from its embedded
/// bytes inside the inventory's bundle scope, as a reader of the published
/// bundle prepares it, and returns its record.
///
/// ## Errors
///
/// A message naming the first member that does not prepare or claims no
/// kind.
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
            let json_schema = resolved.json_schema.clone();
            let source = RegisteredSource { host: crate::composition::registration::HOST_ID.to_string(), path: path.clone(), file: location };
            let definition =
                RegisteredDefinition::new(source, member.text, resolved, path.clone()).map_err(|error| format!("`{path}` claims no kind: {error}"))?;
            Ok(KindRecord { kinds: definition.definition().kinds().to_vec(), path, json_schema })
        })
        .collect()
}

/// [`prepare_kinds`], once per process: the fallback when the shipped
/// artifact's entry was refused.
fn kinds_from_sources() -> &'static [PreparedKind] {
    static KINDS: OnceLock<Vec<PreparedKind>> = OnceLock::new();
    KINDS.get_or_init(|| {
        darkmatter::note_work!(ShippedRuntimePreparation);
        prepare_kinds()
            .unwrap_or_else(|error| panic!("Claudine's YAML kinds must prepare: {error}"))
            .into_iter()
            .map(|record| PreparedKind { path: record.path, kinds: record.kinds, json_schema: std::sync::Arc::new(record.json_schema) })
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

/// Prepares the payload from the compiled sources over the freshly prepared
/// Simplified Schema data `lower`, and runs every check discovery and
/// catalog loading run. The trigger bundle consults no artifact, registry,
/// or identity-keyed memo. The namespace catalog and the YAML kinds resolve
/// inside the inventory's bundle scope, which has no uncached mode, so they
/// read the lower registries; a registry serves only an artifact whose
/// recorded sources match the compiled text.
///
/// ## Errors
///
/// A message naming the first source that does not prepare or check.
pub fn prepare_payload(_lower: &FreshLower) -> Result<ClaudinePayload, String> {
    let registered = prepare_registered()?;
    let catalog = prepare_namespace_catalog()?;
    let globals = GlobalCatalogRecord::of(HOST_CATALOG_IDENTITY, &catalog.catalog);
    let rebuilt = GlobalCatalog::from_host_record(globals.clone(), CLAUDINE_GLOBALS)
        .map_err(|error| format!("the host catalog record does not rebuild: {}", error.message))?;
    check_current_extension(&rebuilt).map_err(|message| format!("the host catalog record does not rebuild: {message}"))?;
    let kind_definitions = prepare_kinds()?;
    Ok(ClaudinePayload { registered, globals, kind_definitions })
}

/// Prepares every trigger member of the inventory as registration prepares
/// it in process ([`darkmatter::config::registration::prepare_embedded_payload`]
/// over the compiled registration's embedded snapshot), and returns its
/// records in bundle-path order.
///
/// ## Errors
///
/// A message naming the first trigger that does not prepare, carries an
/// advisory (which the record does not keep), or names a file outside the
/// embedded bundle.
pub fn prepare_registered() -> Result<Vec<RegisteredTriggerRecord>, String> {
    let snapshot = super::bundle::snapshot_of(crate::composition::registration::RegistrationInventory::compiled_claudine())
        .map_err(|refusal| format!("the compiled registration does not verify: {}", refusal.message))?;
    let owned = darkmatter::config::registration::md_owned_names();
    inventory::members_of(MemberKind::Trigger)
        .map(|member| {
            let path = member.bundle_path();
            let matcher_only = simplified_schema::triggers::parse_trigger_envelope_from_str(member.text)
                .map_err(|error| format!("`{path}` is not a valid trigger: {error}"))?
                .is_some_and(|envelope| envelope.payload.is_none());
            if matcher_only {
                return Ok(RegisteredTriggerRecord { path, payload: None });
            }
            let payload = darkmatter::config::registration::prepare_embedded_payload(&snapshot, &path, owned)
                .map_err(|error| format!("`{path}` does not prepare: {error}"))?
                .ok_or_else(|| format!("`{path}` is not a schema trigger"))?;
            if !payload.advisories.is_empty() {
                return Err(format!("`{path}` prepares with advisories, which the artifact does not record: {:?}", payload.advisories));
            }
            let default_files = payload
                .default_files
                .iter()
                .map(|(property, file)| {
                    portable_path(file)
                        .map(|file| DefaultFileRecord { property: property.clone(), file })
                        .ok_or_else(|| format!("`{path}` names a default file that is not UTF-8"))
                })
                .collect::<Result<_, _>>()?;
            Ok(RegisteredTriggerRecord {
                path,
                payload: Some(RegisteredPayloadRecord {
                    digest: CanonicalDigestRecord::of(&payload.json_schema),
                    json_schema: (*payload.json_schema).clone(),
                    shape: payload.shape.as_deref().cloned(),
                    union_arms: payload.union_arms.as_deref().map(<[SchemaShape]>::to_vec),
                    definitions: (*payload.definitions).clone(),
                    default_files,
                }),
            })
        })
        .collect()
}

/// The artifact payload: a [`ClaudinePayload`] whose complete definitions
/// are stored once each. Every typed definition-table entry is a
/// `[key, definition]` pair in `typed_definitions`, and every root `$defs`
/// entry a `[$defs key, body]` pair in `json_schema_definitions`, each keyed
/// by the [`Digest`] of its compact bytes. A record names its entries by
/// digest, in their original order; a root `$defs` that was `{}` is `[]`
/// and an absent one stays absent. Pools list entries in first-use order:
/// registered records, then kind records, each in inventory order.
#[derive(Serialize)]
struct PooledPayload {
    registered: Vec<RegisteredTriggerRecord<Vec<Digest>>>,
    globals: GlobalCatalogRecord,
    kind_definitions: Vec<KindRecord>,
    typed_definitions: IndexMap<Digest, Value>,
    json_schema_definitions: IndexMap<Digest, Value>,
}

/// One pool being built: each entry's pair and its exact compact bytes,
/// kept until every record is pooled so a reused digest is compared byte
/// for byte.
struct PoolBuilder {
    name: &'static str,
    entries: IndexMap<Digest, (Value, Vec<u8>)>,
}

impl PoolBuilder {
    fn new(name: &'static str) -> Self {
        Self { name, entries: IndexMap::new() }
    }

    /// Interns `pair` under the digest of its compact bytes, which are the
    /// bytes the artifact writes for it.
    fn intern(&mut self, pair: Value) -> Result<Digest, String> {
        let bytes = serde_json::to_vec(&pair).map_err(|error| format!("a `{}` entry does not encode: {error}", self.name))?;
        self.insert(Digest::of(&bytes), pair, bytes)
    }

    /// Interns `pair` under `digest`: a new digest is appended, a reused one
    /// must carry the same bytes.
    fn insert(&mut self, digest: Digest, pair: Value, bytes: Vec<u8>) -> Result<Digest, String> {
        match self.entries.get(&digest) {
            Some((_, stored)) if *stored == bytes => Ok(digest),
            Some(_) => Err(format!("two `{}` entries share digest `{digest}`", self.name)),
            None => {
                self.entries.insert(digest, (pair, bytes));
                Ok(digest)
            }
        }
    }

    fn finish(self) -> IndexMap<Digest, Value> {
        self.entries.into_iter().map(|(digest, (pair, _))| (digest, pair)).collect()
    }
}

/// Replaces the root `$defs` object of `schema` with the ordered digests of
/// its `[key, body]` pairs in `pool`.
fn pool_json_schema(schema: &mut Value, pool: &mut PoolBuilder) -> Result<(), String> {
    let Some(slot) = schema.get_mut("$defs") else { return Ok(()) };
    let Value::Object(definitions) = std::mem::take(slot) else {
        return Err("a lowered schema's root `$defs` is an object".to_string());
    };
    let references = definitions
        .into_iter()
        .map(|(key, body)| pool.intern(Value::Array(vec![Value::String(key), body])).map(|digest| Value::String(digest.to_string())))
        .collect::<Result<_, _>>()?;
    *slot = Value::Array(references);
    Ok(())
}

/// The ordered digests of `table`'s `[key, definition]` pairs in `pool`.
fn pool_definitions(table: &DefinitionTable, pool: &mut PoolBuilder) -> Result<Vec<Digest>, String> {
    table
        .iter()
        .map(|entry| {
            let pair = serde_json::to_value(entry).map_err(|error| format!("a `{}` entry does not encode: {error}", pool.name))?;
            pool.intern(pair)
        })
        .collect()
}

/// `payload` as the artifact stores it ([`PooledPayload`]).
fn pool(payload: ClaudinePayload) -> Result<PooledPayload, String> {
    let mut typed = PoolBuilder::new("typed_definitions");
    let mut json = PoolBuilder::new("json_schema_definitions");
    let registered = payload
        .registered
        .into_iter()
        .map(|record| {
            let payload = record
                .payload
                .map(|mut payload| {
                    pool_json_schema(&mut payload.json_schema, &mut json)?;
                    let definitions = pool_definitions(&payload.definitions, &mut typed)?;
                    Ok::<_, String>(RegisteredPayloadRecord {
                        json_schema: payload.json_schema,
                        shape: payload.shape,
                        union_arms: payload.union_arms,
                        definitions,
                        default_files: payload.default_files,
                        digest: payload.digest,
                    })
                })
                .transpose()
                .map_err(|error| format!("`{}`: {error}", record.path))?;
            Ok(RegisteredTriggerRecord { path: record.path, payload })
        })
        .collect::<Result<_, String>>()?;
    let kind_definitions = payload
        .kind_definitions
        .into_iter()
        .map(|mut record| {
            pool_json_schema(&mut record.json_schema, &mut json).map_err(|error| format!("`{}`: {error}", record.path))?;
            Ok(record)
        })
        .collect::<Result<_, String>>()?;
    Ok(PooledPayload {
        registered,
        globals: payload.globals,
        kind_definitions,
        typed_definitions: typed.finish(),
        json_schema_definitions: json.finish(),
    })
}

/// A fresh, uncached generation of Claudine's artifact.
pub struct FreshClaudine {
    artifact: Vec<u8>,
}

impl FreshClaudine {
    /// Generates Claudine's artifact over `lower` and `darkmatter`, the fresh
    /// lower preparations of the same generation: the complete payload
    /// ([`prepare_payload`]) stored pooled.
    ///
    /// ## Errors
    ///
    /// A message when preparation or a generation check fails, or two
    /// distinct pool entries share a digest.
    pub fn prepare(lower: &FreshLower, darkmatter: &FreshDarkmatter) -> Result<Self, String> {
        darkmatter::note_work!(ArtifactGeneration);
        let payload = pool(prepare_payload(lower)?)?;
        let dependencies = [lower.as_dependency(), darkmatter.as_dependency()];
        let artifact = mechanism::generate(&descriptor_over(sources(), &dependencies), &payload)?;
        Ok(Self { artifact })
    }

    /// The generated artifact.
    pub fn artifact(&self) -> &[u8] {
        &self.artifact
    }
}

impl std::fmt::Debug for FreshClaudine {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("FreshClaudine").field("artifact_bytes", &self.artifact.len()).finish()
    }
}

/// Generates Claudine's artifact from current text along the whole
/// dependency chain, consulting no checked-in artifact or process registry,
/// and reads every section of the candidate back over those fresh lower
/// artifacts ([`Registry::check_all`]) before returning it.
///
/// ## Errors
///
/// A message when preparation or a generation check fails, or the
/// candidate is refused.
pub fn generate() -> Result<Vec<u8>, String> {
    let lower = FreshLower::prepare()?;
    let darkmatter = FreshDarkmatter::prepare(&lower)?;
    let fresh = FreshClaudine::prepare(&lower, &darkmatter)?;
    Registry::load_over(Some(fresh.artifact()), [lower.as_dependency(), darkmatter.as_dependency()])
        .check_all()
        .map_err(|refusal| format!("the generated artifact is refused: {refusal}"))?;
    Ok(fresh.artifact)
}

/// Accepts `bytes` as Claudine's artifact over the process's lower
/// artifacts and reads every section, for generation commands that report
/// where an artifact is refused.
///
/// ## Errors
///
/// The [`Refusal`] of the first failed check.
pub fn check_artifact(bytes: &[u8]) -> Result<(), Refusal> {
    Registry::load(Some(bytes)).check_all()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A typed `[key, definition]` pair named `name`, whose body is a
    /// primitive of type `primitive` (`"Boolean"`, `"String"`).
    fn typed(name: &str, primitive: &str) -> (DefKey, Definition) {
        serde_json::from_value(json!([
            { "namespace": { "Embedded": "schemas/shared.yaml" }, "name": name },
            {
                "body": { "Single": { "ty": { "Primitive": primitive } } },
                "origin": { "source": { "Embedded": "schemas/shared.yaml" }, "path": [{ "Property": name }] },
                "json_key": name
            }
        ]))
        .expect("a typed definition pair")
    }

    fn table(entries: &[(DefKey, Definition)]) -> DefinitionTable {
        DefinitionTable::try_from_ordered_entries(entries.iter().cloned()).expect("distinct entries")
    }

    fn digests(pool: &PoolBuilder) -> Vec<Digest> {
        pool.entries.keys().copied().collect()
    }

    #[test]
    fn an_exact_typed_pair_is_stored_once_and_a_changed_body_is_not() {
        let mut pool = PoolBuilder::new("typed_definitions");
        let first = pool_definitions(&table(&[typed("item", "Boolean"), typed("stack", "String")]), &mut pool).unwrap();
        let reused = pool_definitions(&table(&[typed("item", "Boolean")]), &mut pool).unwrap();
        assert_eq!(reused, [first[0]], "the exact pair keeps its digest");
        assert_eq!(pool.entries.len(), 2);

        // The same identity with a different body is a different entry.
        let changed = pool_definitions(&table(&[typed("item", "String")]), &mut pool).unwrap();
        assert_ne!(changed[0], first[0]);
        assert_eq!(digests(&pool), [first[0], first[1], changed[0]], "entries keep first-use order");

        // An unrelated insertion and a reorder change neither existing digest.
        let mut other = PoolBuilder::new("typed_definitions");
        let reordered =
            pool_definitions(&table(&[typed("unrelated", "Boolean"), typed("stack", "String"), typed("item", "Boolean")]), &mut other)
                .unwrap();
        assert_eq!(reordered[1..], [first[1], first[0]]);
        assert_eq!(digests(&other), reordered, "references follow the table's allocation order");

        // The stored pair is the table entry's own encoding.
        let (pair, bytes) = &pool.entries[&first[0]];
        assert_eq!(pair, &serde_json::to_value(typed("item", "Boolean")).unwrap());
        assert_eq!(Digest::of(bytes), first[0]);
        assert_eq!(bytes, &serde_json::to_vec(pair).unwrap());
    }

    #[test]
    fn a_lowered_pair_is_keyed_by_its_exact_member_order() {
        let mut pool = PoolBuilder::new("json_schema_definitions");
        let mut schema = json!({ "type": "object", "$defs": {
            "item": { "type": "object", "properties": { "a": true, "b": false } },
            "stack": { "type": "array" }
        }});
        pool_json_schema(&mut schema, &mut pool).unwrap();
        let references: Vec<Digest> = serde_json::from_value(schema["$defs"].clone()).expect("a digest list replaces `$defs`");
        assert_eq!(schema.as_object().unwrap().keys().collect::<Vec<_>>(), ["type", "$defs"], "`$defs` keeps its place");

        // An equal body whose members are in another order is a separate entry.
        let mut reordered = json!({ "$defs": { "item": { "properties": { "a": true, "b": false }, "type": "object" } } });
        pool_json_schema(&mut reordered, &mut pool).unwrap();
        let reordered: Vec<Digest> = serde_json::from_value(reordered["$defs"].clone()).unwrap();
        assert_ne!(reordered[0], references[0]);

        // The exact pair in another root is reused, whatever its position.
        let mut shared = json!({ "$defs": { "first": {}, "stack": { "type": "array" } } });
        pool_json_schema(&mut shared, &mut pool).unwrap();
        let shared: Vec<Digest> = serde_json::from_value(shared["$defs"].clone()).unwrap();
        assert_eq!(shared[1], references[1]);
        assert_eq!(digests(&pool), [references[0], references[1], reordered[0], shared[0]], "entries keep first-use order");

        let mut empty = json!({ "$defs": {} });
        pool_json_schema(&mut empty, &mut pool).unwrap();
        assert_eq!(empty, json!({ "$defs": [] }));
        let mut absent = json!({ "type": "object" });
        pool_json_schema(&mut absent, &mut pool).unwrap();
        assert_eq!(absent, json!({ "type": "object" }));
        assert_eq!(pool.entries.len(), 4, "neither adds an entry");
    }

    #[test]
    fn a_reused_digest_with_other_bytes_is_refused() {
        for (name, first, second) in [
            ("typed_definitions", serde_json::to_value(typed("item", "Boolean")).unwrap(), serde_json::to_value(typed("item", "String")).unwrap()),
            ("json_schema_definitions", json!(["item", { "type": "object" }]), json!(["item", { "type": "array" }])),
        ] {
            let mut pool = PoolBuilder::new(name);
            let digest = Digest(7);
            let bytes = serde_json::to_vec(&first).unwrap();
            assert_eq!(pool.insert(digest, first.clone(), bytes.clone()), Ok(digest));
            assert_eq!(pool.insert(digest, first, bytes), Ok(digest), "the same bytes reuse the entry");
            let collision = pool.insert(digest, second.clone(), serde_json::to_vec(&second).unwrap()).expect_err("a collision");
            assert_eq!(collision, format!("two `{name}` entries share digest `0000000000000007`"));
            assert_eq!(pool.entries.len(), 1);
        }
    }

    #[test]
    fn a_pooled_root_restores_in_place_and_in_order() {
        let original = json!({ "type": "object", "$defs": {
            "stack": { "type": "array" },
            "item": { "anyOf": [{ "$ref": "#/$defs/stack" }, true] }
        }, "required": ["a"] });
        let mut pooled = original.clone();
        let mut builder = PoolBuilder::new("json_schema_definitions");
        pool_json_schema(&mut pooled, &mut builder).unwrap();
        let pool: JsonPool =
            builder.finish().into_iter().map(|(digest, pair)| (digest, serde_json::from_value(pair).unwrap())).collect();
        let restored = {
            let mut restored = pooled.clone();
            restore_json_schema(&mut restored, "/json_schema", &|| Ok(&pool)).unwrap();
            restored
        };
        assert_eq!(serde_json::to_string(&restored).unwrap(), serde_json::to_string(&original).unwrap());

        // An empty list restores `{}` and an absent field stays absent, both
        // without reading the pool.
        let refused = Refusal {
            reason: mechanism::FallbackReason::MalformedArtifact,
            pointer: Some("/payload/json_schema_definitions".to_string()),
            line: None,
            column: None,
            detail: "unreadable".to_string(),
        };
        let mut empty = json!({ "$defs": [] });
        restore_json_schema(&mut empty, "/json_schema", &|| Err(&refused)).unwrap();
        assert_eq!(empty, json!({ "$defs": {} }));
        let mut absent = json!({ "type": "object" });
        restore_json_schema(&mut absent, "/json_schema", &|| Err(&refused)).unwrap();
        assert_eq!(absent, json!({ "type": "object" }));
        let mut needs_pool = pooled;
        assert_eq!(
            restore_json_schema(&mut needs_pool, "/json_schema", &|| Err(&refused)),
            Err(SectionError::Dependency(refused.clone()))
        );
    }

    fn json_pool(pairs: &[Value]) -> JsonPool {
        pairs.iter().map(|pair| (Digest::of(&serde_json::to_vec(pair).unwrap()), serde_json::from_value(pair.clone()).unwrap())).collect()
    }

    fn record_error(error: SectionError) -> (String, String) {
        match error {
            SectionError::Record(error) => (error.pointer, error.message),
            SectionError::Dependency(refusal) => panic!("a record error, not {refusal}"),
        }
    }

    #[test]
    fn a_pool_entry_is_fingerprinted_over_its_exact_bytes() {
        let text = r#"{"x":["item",{"b":1,"a":2}]}"#;
        let decoded: IndexMap<String, FingerprintedEntry<(String, Value)>> = serde_json::from_str(text).unwrap();
        assert_eq!(decoded["x"].digest, Digest::of(br#"["item",{"b":1,"a":2}]"#));
        assert_eq!(decoded["x"].value.1, json!({ "b": 1, "a": 2 }));
        for shape in [r#"{"x":["item"]}"#, r#"{"x":["item",{},1]}"#, r#"{"x":null}"#, r#"{"x":[1,{}]}"#] {
            assert!(serde_json::from_str::<IndexMap<String, FingerprintedEntry<(String, Value)>>>(shape).is_err(), "{shape}");
        }
    }

    #[test]
    fn a_pool_refuses_a_wrong_key_or_body_at_its_entry() {
        let pair = json!(["item", { "type": "object" }]);
        let right = Digest::of(&serde_json::to_vec(&pair).unwrap());
        let entry = |value: Value| FingerprintedEntry { digest: right, value: serde_json::from_value::<(String, Value)>(value).unwrap() };
        let wrong = Digest(1);
        let error = accept_pool(IndexMap::from([(wrong, entry(pair.clone()))])).expect_err("a digest mismatch");
        assert_eq!(error.pointer, "/0000000000000001");
        assert!(accept_pool(IndexMap::from([(right, entry(pair))])).is_ok());

        assert!(check_lowered_bodies(json_pool(&[json!(["a", {}]), json!(["b", false])])).is_ok());
        let numeric = json!(["item", 3]);
        let error = check_lowered_bodies(json_pool(&[json!(["a", {}]), numeric.clone()])).expect_err("a numeric body");
        assert_eq!(error.pointer, format!("/{}/1", Digest::of(&serde_json::to_vec(&numeric).unwrap())));
    }

    #[test]
    fn a_bad_root_reference_is_refused_at_its_index() {
        let item = json!(["item", { "type": "object" }]);
        let again = json!(["item", true]);
        let pool = json_pool(&[item.clone(), again.clone()]);
        let digest = |pair: &Value| Digest::of(&serde_json::to_vec(pair).unwrap()).to_string();
        let cases = [
            (json!({ "$defs": null }), "/json_schema/$defs"),
            (json!({ "$defs": { "item": true } }), "/json_schema/$defs"),
            (json!({ "$defs": [digest(&item), 7] }), "/json_schema/$defs/1"),
            (json!({ "$defs": [digest(&item), "000000000000000f"] }), "/json_schema/$defs/1"),
            (json!({ "$defs": [digest(&item), digest(&again)] }), "/json_schema/$defs/1"),
        ];
        for (mut schema, pointer) in cases {
            let error = restore_json_schema(&mut schema, "/json_schema", &|| Ok(&pool)).expect_err("refused");
            assert_eq!(record_error(error).0, pointer, "{schema}");
        }
    }

    #[test]
    fn a_bad_typed_reference_is_refused_at_its_index() {
        let pairs = [typed("item", "Boolean"), typed("item", "String"), typed("stack", "String")];
        let pool: TypedPool =
            pairs.iter().map(|pair| (Digest::of(&serde_json::to_vec(pair).unwrap()), pair.clone())).collect();
        let digests: Vec<Digest> = pool.keys().copied().collect();
        let mut same_key = pairs[2].clone();
        same_key.1.json_key = "item".to_string();
        let mut with_same_key = pool.clone();
        let same_key_digest = Digest::of(&serde_json::to_vec(&same_key).unwrap());
        with_same_key.insert(same_key_digest, same_key);
        for (references, pool, message) in [
            (vec![digests[2], Digest(15)], &pool, "no `typed_definitions` entry"),
            (vec![digests[2], digests[0], digests[1]], &pool, "is stored twice"),
            (vec![digests[0], same_key_digest], &with_same_key, "is stored twice"),
        ] {
            let error = restore_definitions(&references, "/0/payload/definitions", &|| Ok(pool)).expect_err("refused");
            let (pointer, detail) = record_error(error);
            assert_eq!(pointer, format!("/0/payload/definitions/{}", references.len() - 1));
            assert!(detail.contains(message), "{detail}");
        }
        let table = restore_definitions(&[digests[2], digests[0]], "/0/payload/definitions", &|| Ok(&pool)).unwrap();
        assert_eq!(table.iter().map(|(key, _)| key.name.as_str()).collect::<Vec<_>>(), ["stack", "item"]);
        let empty = restore_definitions(&[], "/0/payload/definitions", &|| panic!("an empty list reads no pool")).unwrap();
        assert!(empty.is_empty());
    }
}
