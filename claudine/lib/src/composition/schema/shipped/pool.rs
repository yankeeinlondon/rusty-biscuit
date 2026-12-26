//! The two definition pools of Claudine's shipped artifact: writing them at
//! generation ([`pool`]) and reading them back into complete records
//! ([`restore_json_schema`], [`restore_definitions`]). The wire layout is
//! described on [`PooledPayload`] and in
//! `simplified-schema/docs/topics/shipped-artifacts.md`.

use indexmap::IndexMap;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use serde_json::value::RawValue;
use simplified_schema::shipped::{Acceptance, Digest, RecordError, Refusal, SectionError};
use simplified_schema::simplified::{DefKey, Definition, DefinitionTable};

use super::{ClaudinePayload, GlobalCatalogRecord, KindRecord, RegisteredPayloadRecord, RegisteredTriggerRecord};

/// The `typed_definitions` pool, accepted: each typed `[key, definition]`
/// pair by its digest, in artifact order.
pub(super) type TypedPool = IndexMap<Digest, (DefKey, Definition)>;

/// The `json_schema_definitions` pool, accepted: each `[$defs key, body]`
/// pair by its digest, in artifact order.
pub(super) type JsonPool = IndexMap<Digest, (String, Value)>;

/// A pool section's accessor, read only when a record names an entry.
pub(super) type PoolAccess<'a, P> = dyn Fn() -> Result<&'a P, &'a Refusal> + 'a;

/// One pool entry as the artifact holds it: the digest of its exact bytes
/// in the artifact, and its decoded value. The bytes are hashed as written,
/// so verifying an entry never re-serializes it.
pub(super) struct FingerprintedEntry<T> {
    pub(super) digest: Digest,
    pub(super) value: T,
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
pub(super) fn accept_pool<T>(entries: IndexMap<Digest, FingerprintedEntry<T>>) -> Result<IndexMap<Digest, T>, RecordError> {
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

pub(super) fn accept_typed_pool(_: &Acceptance<'_>, entries: IndexMap<Digest, FingerprintedEntry<(DefKey, Definition)>>) -> Result<TypedPool, RecordError> {
    accept_pool(entries)
}

pub(super) fn accept_json_pool(_: &Acceptance<'_>, entries: IndexMap<Digest, FingerprintedEntry<(String, Value)>>) -> Result<JsonPool, RecordError> {
    check_lowered_bodies(accept_pool(entries)?)
}

/// Refuses a lowered definition body that is not a JSON Schema.
pub(super) fn check_lowered_bodies(pool: JsonPool) -> Result<JsonPool, RecordError> {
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
pub(super) fn restore_json_schema(schema: &mut Value, at: &str, pool: &PoolAccess<'_, JsonPool>) -> Result<(), SectionError> {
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
pub(super) fn restore_definitions(references: &[Digest], at: &str, pool: &PoolAccess<'_, TypedPool>) -> Result<DefinitionTable, SectionError> {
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

/// The artifact payload: a [`ClaudinePayload`] whose complete definitions
/// are stored once each. Every typed definition-table entry is a
/// `[key, definition]` pair in `typed_definitions`, and every root `$defs`
/// entry a `[$defs key, body]` pair in `json_schema_definitions`, each keyed
/// by the [`Digest`] of its compact bytes. A record names its entries by
/// digest, in their original order; a root `$defs` that was `{}` is `[]`
/// and an absent one stays absent. Pools list entries in first-use order:
/// registered records, then kind records, each in inventory order.
#[derive(Serialize)]
pub(super) struct PooledPayload {
    registered: Vec<RegisteredTriggerRecord<Vec<Digest>>>,
    globals: GlobalCatalogRecord,
    kind_definitions: Vec<KindRecord<Vec<Digest>>>,
    typed_definitions: IndexMap<Digest, Value>,
    json_schema_definitions: IndexMap<Digest, Value>,
}

/// One pool being built: each entry's pair and its exact compact bytes,
/// kept until every record is pooled so a reused digest is compared byte
/// for byte.
pub(super) struct PoolBuilder {
    pub(super) name: &'static str,
    pub(super) entries: IndexMap<Digest, (Value, Vec<u8>)>,
}

impl PoolBuilder {
    pub(super) fn new(name: &'static str) -> Self {
        Self { name, entries: IndexMap::new() }
    }

    /// Interns `pair` under the digest of its compact bytes, which are the
    /// bytes the artifact writes for it.
    pub(super) fn intern(&mut self, pair: Value) -> Result<Digest, String> {
        let bytes = serde_json::to_vec(&pair).map_err(|error| format!("a `{}` entry does not encode: {error}", self.name))?;
        self.insert(Digest::of(&bytes), pair, bytes)
    }

    /// Interns `pair` under `digest`: a new digest is appended, a reused one
    /// must carry the same bytes.
    pub(super) fn insert(&mut self, digest: Digest, pair: Value, bytes: Vec<u8>) -> Result<Digest, String> {
        match self.entries.get(&digest) {
            Some((_, stored)) if *stored == bytes => Ok(digest),
            Some(_) => Err(format!("two `{}` entries share digest `{digest}`", self.name)),
            None => {
                self.entries.insert(digest, (pair, bytes));
                Ok(digest)
            }
        }
    }

    pub(super) fn finish(self) -> IndexMap<Digest, Value> {
        self.entries.into_iter().map(|(digest, (pair, _))| (digest, pair)).collect()
    }
}

/// Replaces the root `$defs` object of `schema` with the ordered digests of
/// its `[key, body]` pairs in `pool`.
pub(super) fn pool_json_schema(schema: &mut Value, pool: &mut PoolBuilder) -> Result<(), String> {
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
pub(super) fn pool_definitions(table: &DefinitionTable, pool: &mut PoolBuilder) -> Result<Vec<Digest>, String> {
    table
        .iter()
        .map(|entry| {
            let pair = serde_json::to_value(entry).map_err(|error| format!("a `{}` entry does not encode: {error}", pool.name))?;
            pool.intern(pair)
        })
        .collect()
}

/// `payload` as the artifact stores it ([`PooledPayload`]).
pub(super) fn pool(payload: ClaudinePayload) -> Result<PooledPayload, String> {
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
            let at = |error: String| format!("`{}`: {error}", record.path);
            pool_json_schema(&mut record.json_schema, &mut json).map_err(at)?;
            let definitions = pool_definitions(&record.definitions, &mut typed).map_err(at)?;
            Ok(KindRecord {
                path: record.path,
                kinds: record.kinds,
                json_schema: record.json_schema,
                simplified: record.simplified,
                definitions,
                imports: record.imports,
                default_files: record.default_files,
            })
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
