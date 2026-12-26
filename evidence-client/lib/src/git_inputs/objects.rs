//! Git's canonical object encodings, decoded without a Git library: the gix
//! backend reads raw object data through them, and test fakes read frozen
//! loose objects the same way, so both agree on tree bytes.

use super::{ObjectId, RawTreeEntry};

/// The four object types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ObjectKind {
    Blob,
    Tree,
    Commit,
    Tag,
}

/// A decompressed loose object, `"<type> <size>\0<content>"`, split.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LooseObject {
    pub kind: ObjectKind,
    pub data: Vec<u8>,
}

/// Split a decompressed loose object. `None` when the header is malformed or
/// its size disagrees with the content.
pub fn parse_loose(bytes: &[u8]) -> Option<LooseObject> {
    let nul = bytes.iter().position(|&byte| byte == 0)?;
    let header = std::str::from_utf8(&bytes[..nul]).ok()?;
    let (kind, size) = header.split_once(' ')?;
    let kind = match kind {
        "blob" => ObjectKind::Blob,
        "tree" => ObjectKind::Tree,
        "commit" => ObjectKind::Commit,
        "tag" => ObjectKind::Tag,
        _ => return None,
    };
    let data = &bytes[nul + 1..];
    (size.parse::<usize>().ok()? == data.len()).then(|| LooseObject { kind, data: data.to_vec() })
}

/// A tree object's entries in stored order: repeated
/// `<octal mode> <name>\0<20-byte id>`. `None` when malformed. SHA-1 only.
pub fn parse_tree(mut data: &[u8]) -> Option<Vec<RawTreeEntry>> {
    let mut entries = Vec::new();
    while !data.is_empty() {
        let space = data.iter().position(|&byte| byte == b' ')?;
        let mode_digits = &data[..space];
        if mode_digits.is_empty() || !mode_digits.iter().all(|digit| (b'0'..=b'7').contains(digit)) {
            return None;
        }
        let mode = mode_digits.iter().try_fold(0_u32, |mode, digit| {
            mode.checked_mul(8)?.checked_add(u32::from(digit - b'0'))
        })?;
        let rest = &data[space + 1..];
        let nul = rest.iter().position(|&byte| byte == 0)?;
        let name = rest[..nul].to_vec();
        let raw: &[u8; 20] = rest.get(nul + 1..nul + 21)?.try_into().ok()?;
        entries.push(RawTreeEntry { mode, name, id: ObjectId::from_raw(raw) });
        data = &rest[nul + 21..];
    }
    Some(entries)
}

/// The fields of a commit the identity and ancestry walks read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitFields {
    pub tree: ObjectId,
    pub parents: Vec<ObjectId>,
}

/// The `tree` and `parent` headers of a commit object. `None` when there is
/// no well-formed `tree` header.
pub fn parse_commit(data: &[u8]) -> Option<CommitFields> {
    let mut tree = None;
    let mut parents = Vec::new();
    for line in data.split(|&byte| byte == b'\n') {
        if line.is_empty() {
            break; // the message follows the first blank line
        }
        let id = |value: &[u8]| {
            let text = std::str::from_utf8(value).ok()?;
            let id = ObjectId(text.to_owned());
            id.to_raw().map(|_| id)
        };
        if let Some(value) = line.strip_prefix(b"tree ") {
            tree = Some(id(value)?);
        } else if let Some(value) = line.strip_prefix(b"parent ") {
            parents.push(id(value)?);
        }
    }
    Some(CommitFields { tree: tree?, parents })
}
