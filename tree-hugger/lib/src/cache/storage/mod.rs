//! The storage form of an analysis: path-free, positional section values,
//! each encoded with `postcard`, compressed with zstd and framed by its
//! uncompressed length and a BLAKE3 checksum of the compressed bytes.
//!
//! The public record types are never stored: their serde attributes (omitted
//! empty fields, tagged enums) only round-trip through self-describing
//! formats, and they repeat the file's path in every record. Each stored type
//! here mirrors one public type field by field, without the values a reader
//! rebuilds from the caller's file (`id`, `source.file_path`,
//! `identity.stable_key`, `schema_version`, `language`, `provenance`), and
//! every link to another record of the file is a [`Locator`] rather than an
//! ID. `docs/cache-design/entry-format.md` describes the sections.

use std::collections::HashMap;
use std::fmt;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::shared::schema_v2::{stable_key_path, stable_key_with_path};
use crate::shared::{ProgrammingLanguage, SymbolId, SymbolKindV2, SymbolRecord, symbol_id_from_stable_key};

pub(crate) mod comparison;
pub(crate) mod evidence;
pub(crate) mod input_reads;
pub(crate) mod records;

/// The version of every section's encoding. A change to any stored type, or
/// to the meaning of a stored value, bumps it; a section of another version
/// is a miss and is recomputed.
pub(crate) const SECTION_WIRE_VERSION: u32 = 4;

/// The zstd level every section is compressed at.
const COMPRESSION_LEVEL: i32 = 3;

/// The largest uncompressed section a reader accepts, so a damaged length
/// cannot make it allocate without bound.
pub(crate) const MAX_SECTION_BYTES: u64 = 512 * 1024 * 1024;

/// A section's encoded form, as one database row holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Frame {
    /// The length of the postcard bytes before compression.
    pub(crate) length: u64,
    /// The BLAKE3 digest of `payload`.
    pub(crate) checksum: [u8; 32],
    /// The compressed postcard bytes.
    pub(crate) payload: Vec<u8>,
}

/// Why a value could not be stored. The analysis it came from is still
/// complete; only the write is abandoned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodeError(pub(crate) String);

impl fmt::Display for EncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for EncodeError {}

/// Why a stored section could not be read: damaged framing, a value
/// postcard cannot decode, or a decoded value no analysis could produce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DecodeError(pub(crate) String);

impl DecodeError {
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// Encodes `value` into a [`Frame`].
pub(crate) fn encode<T: Serialize>(value: &T) -> Result<Frame, EncodeError> {
    let bytes = postcard::to_allocvec(value).map_err(|error| EncodeError(format!("encoding a section: {error}")))?;
    let payload = zstd::bulk::compress(&bytes, COMPRESSION_LEVEL)
        .map_err(|error| EncodeError(format!("compressing a section: {error}")))?;
    Ok(Frame {
        length: bytes.len() as u64,
        checksum: biscuit_hash::blake3_hash_bytes(&payload),
        payload,
    })
}

/// Decodes a [`Frame`]: the checksum must match, the decompressed bytes must
/// have exactly the recorded length, and the value must consume every byte.
pub(crate) fn decode<T: DeserializeOwned>(frame: &Frame) -> Result<T, DecodeError> {
    let bytes = decompress(frame)?;
    let (value, rest) =
        postcard::take_from_bytes::<T>(&bytes).map_err(|error| DecodeError(format!("undecodable section: {error}")))?;
    if !rest.is_empty() {
        return Err(DecodeError::new("trailing bytes after the section value"));
    }
    Ok(value)
}

/// The postcard bytes of a [`Frame`], after the checksum and length checks.
pub(crate) fn decompress(frame: &Frame) -> Result<Vec<u8>, DecodeError> {
    if biscuit_hash::blake3_hash_bytes(&frame.payload) != frame.checksum {
        return Err(DecodeError::new("section checksum mismatch"));
    }
    if frame.length > MAX_SECTION_BYTES {
        return Err(DecodeError::new("section length over the limit"));
    }
    let length = usize::try_from(frame.length).map_err(|_| DecodeError::new("section length over the limit"))?;
    let bytes = zstd::bulk::decompress(&frame.payload, length)
        .map_err(|error| DecodeError(format!("undecompressable section: {error}")))?;
    if bytes.len() != length {
        return Err(DecodeError::new("section length mismatch"));
    }
    Ok(bytes)
}

/// Re-frames postcard `bytes` as [`encode`] would, for a test that edits a
/// section below the value level.
pub(crate) fn frame_bytes(bytes: &[u8]) -> Result<Frame, EncodeError> {
    let payload = zstd::bulk::compress(bytes, COMPRESSION_LEVEL)
        .map_err(|error| EncodeError(format!("compressing a section: {error}")))?;
    Ok(Frame {
        length: bytes.len() as u64,
        checksum: biscuit_hash::blake3_hash_bytes(&payload),
        payload,
    })
}

/// A path-free reference to one declaration record of a file: what its
/// [`stable_symbol_key`](crate::shared::stable_symbol_key) holds besides the
/// language and the path. The same bytes at another path give the same
/// locators and, rebound there, that path's IDs.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) struct Locator {
    pub(crate) kind: SymbolKindV2,
    pub(crate) qualified_name: String,
    pub(crate) ordinal: u32,
}

/// The locator of `record`, read from its stable key and checked to rebuild
/// exactly that key and ID.
pub(crate) fn record_locator(record: &SymbolRecord) -> Result<Locator, EncodeError> {
    let key = &record.identity.stable_key;
    let ordinal = key
        .rsplit_once("::")
        .and_then(|(_, ordinal)| ordinal.parse::<u32>().ok())
        .ok_or_else(|| EncodeError(format!("a record key without an ordinal: {key}")))?;
    let locator = Locator {
        kind: record.kind,
        qualified_name: record.identity.qualified_name.clone(),
        ordinal,
    };
    let rebuilt = stable_key_with_path(
        record.language,
        &stable_key_path(&record.source.file_path),
        locator.kind,
        &locator.qualified_name,
        locator.ordinal,
    );
    if rebuilt != *key || symbol_id_from_stable_key(&rebuilt) != record.id {
        return Err(EncodeError(format!("a record whose ID is not its locator's: {key}")));
    }
    Ok(locator)
}

/// Maps every ID a stored value may link to onto its [`Locator`].
#[derive(Debug, Default, Clone)]
pub(crate) struct LinkTable {
    by_id: HashMap<SymbolId, Locator>,
}

impl LinkTable {
    /// The locators of `records` and of `others`, the file's declarations a
    /// stored value can link to without holding (records of unselected
    /// kinds, or links read back from storage).
    pub(crate) fn new(
        records: &[SymbolRecord],
        others: impl IntoIterator<Item = (SymbolId, Locator)>,
    ) -> Result<Self, EncodeError> {
        let mut by_id: HashMap<SymbolId, Locator> = others.into_iter().collect();
        for record in records {
            by_id.insert(record.id.clone(), record_locator(record)?);
        }
        Ok(Self { by_id })
    }

    /// The locator of a linked `id`. An ID that is no declaration of the file
    /// cannot be stored path-free, so the write is abandoned.
    pub(crate) fn locate(&self, id: &SymbolId) -> Result<Locator, EncodeError> {
        self.by_id
            .get(id)
            .cloned()
            .ok_or_else(|| EncodeError(format!("a link to an ID that is no declaration of the file: {}", id.0)))
    }
}

/// Rebuilds the path-dependent values of a stored analysis for the file at
/// `path`: each locator's stable key and ID. It remembers every locator it
/// rebound, so a value read back can be stored again unchanged.
#[derive(Debug)]
pub(crate) struct Binding<'a> {
    language: ProgrammingLanguage,
    path: &'a Path,
    key_path: String,
    ids: HashMap<Locator, SymbolId>,
}

impl<'a> Binding<'a> {
    pub(crate) fn new(language: ProgrammingLanguage, path: &'a Path) -> Self {
        Self {
            language,
            path,
            key_path: stable_key_path(path),
            ids: HashMap::new(),
        }
    }

    pub(crate) fn language(&self) -> ProgrammingLanguage {
        self.language
    }

    pub(crate) fn path(&self) -> &'a Path {
        self.path
    }

    /// The stable key `locator` has in this file.
    pub(crate) fn stable_key(&self, locator: &Locator) -> String {
        stable_key_with_path(self.language, &self.key_path, locator.kind, &locator.qualified_name, locator.ordinal)
    }

    /// The ID `locator` has in this file.
    pub(crate) fn id(&mut self, locator: &Locator) -> SymbolId {
        if let Some(id) = self.ids.get(locator) {
            return id.clone();
        }
        let id = symbol_id_from_stable_key(&self.stable_key(locator));
        self.ids.insert(locator.clone(), id.clone());
        id
    }

    /// Every locator rebound so far, by the ID it was given.
    pub(crate) fn into_links(self) -> impl Iterator<Item = (SymbolId, Locator)> {
        self.ids.into_iter().map(|(locator, id)| (id, locator))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_round_trips_and_refuses_every_damaged_part() {
        let value = (7u32, "text".to_string(), vec![1u8, 2, 3]);
        let frame = encode(&value).expect("encode");
        assert_eq!(decode::<(u32, String, Vec<u8>)>(&frame).expect("decode"), value);

        let mut flipped = frame.clone();
        flipped.payload[0] ^= 1;
        assert_eq!(decode::<(u32, String, Vec<u8>)>(&flipped).unwrap_err().0, "section checksum mismatch");

        let mut longer = frame.clone();
        longer.length += 1;
        assert_eq!(decode::<(u32, String, Vec<u8>)>(&longer).unwrap_err().0, "section length mismatch");

        let mut oversized = frame.clone();
        oversized.length = MAX_SECTION_BYTES + 1;
        assert_eq!(decode::<(u32, String, Vec<u8>)>(&oversized).unwrap_err().0, "section length over the limit");

        let mut bytes = postcard::to_allocvec(&value).expect("postcard");
        bytes.push(0);
        let trailing = frame_bytes(&bytes).expect("frame");
        assert_eq!(decode::<(u32, String, Vec<u8>)>(&trailing).unwrap_err().0, "trailing bytes after the section value");

        let truncated = frame_bytes(&bytes[..3]).expect("frame");
        assert!(decode::<(u32, String, Vec<u8>)>(&truncated).unwrap_err().0.starts_with("undecodable section"));
    }

    #[test]
    fn a_binding_rebuilds_the_ids_analysis_gives_at_each_path() {
        let locator = Locator { kind: SymbolKindV2::Function, qualified_name: "m::f".into(), ordinal: 1 };
        for path in ["src/a.rs", "/other/checkout/src/a.rs"] {
            let mut binding = Binding::new(ProgrammingLanguage::Rust, Path::new(path));
            let expected = crate::shared::stable_symbol_key(
                ProgrammingLanguage::Rust,
                Path::new(path),
                SymbolKindV2::Function,
                "m::f",
                1,
            );
            assert_eq!(binding.stable_key(&locator), expected);
            assert_eq!(binding.id(&locator), symbol_id_from_stable_key(&expected));
        }
    }
}
