//! Byte-native repository path helpers. Git paths use `/` only; the root
//! directory is the empty path.

/// The directory holding `path` (`""` for a top-level path).
pub(super) fn parent(path: &[u8]) -> &[u8] {
    match path.iter().rposition(|byte| *byte == b'/') {
        Some(index) => &path[..index],
        None => &[],
    }
}

/// The last component of `path`.
pub(super) fn file_name(path: &[u8]) -> &[u8] {
    match path.iter().rposition(|byte| *byte == b'/') {
        Some(index) => &path[index + 1..],
        None => path,
    }
}

/// `dir/name`, or `name` when `dir` is the root.
pub(super) fn child(dir: &[u8], name: &[u8]) -> Vec<u8> {
    if dir.is_empty() {
        return name.to_vec();
    }
    let mut out = Vec::with_capacity(dir.len() + 1 + name.len());
    out.extend_from_slice(dir);
    out.push(b'/');
    out.extend_from_slice(name);
    out
}

/// The `Cargo.toml` inside `dir`.
pub(super) fn manifest_in(dir: &[u8]) -> Vec<u8> {
    child(dir, b"Cargo.toml")
}

/// `relative` resolved lexically against `dir`. `None` when it is absolute
/// or climbs above the repository root, so it names nothing captured.
pub(super) fn join(dir: &[u8], relative: &str) -> Option<Vec<u8>> {
    let bytes = relative.as_bytes();
    let drive = bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic();
    if relative.starts_with('/') || relative.starts_with('\\') || drive {
        return None;
    }
    let mut parts: Vec<&[u8]> = if dir.is_empty() {
        Vec::new()
    } else {
        dir.split(|byte| *byte == b'/').collect()
    };
    for part in bytes.split(|byte| *byte == b'/') {
        match part {
            b"" | b"." => {}
            b".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join(&b'/'))
}

/// Whether `path` is `dir` or lies beneath it.
pub(super) fn is_within(dir: &[u8], path: &[u8]) -> bool {
    dir.is_empty() || path == dir || (path.starts_with(dir) && path.get(dir.len()) == Some(&b'/'))
}

/// Every directory containing `path`, deepest first, ending with the root.
pub(super) fn ancestors(path: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut next = Some(parent(path));
    std::iter::from_fn(move || {
        let current = next?;
        next = if current.is_empty() { None } else { Some(parent(current)) };
        Some(current)
    })
}

/// UTF-8 text of a path, when it is UTF-8.
pub(super) fn utf8(path: &[u8]) -> Option<&str> {
    std::str::from_utf8(path).ok()
}
