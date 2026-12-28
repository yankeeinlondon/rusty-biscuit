//! The implementation digest's file framing, compiled twice: by `build.rs`
//! (through `#[path]`), which embeds [`implementation_digest`] of the
//! selection sources, and by the library, so a test can recompute the
//! embedded value from the same files.
//!
//! Each file is framed as its repository-relative `/` path, NUL, the decimal
//! byte length of its content, NUL, and the content with every CRLF turned
//! into LF, so a Windows `autocrlf` checkout and a Linux one embed the same
//! digest. Frames are concatenated in path order and hashed with SHA-256.

/// One file's frame. `path` is repository-relative with `/` separators.
pub fn frame_source(path: &str, content: &[u8]) -> Vec<u8> {
    let mut normalized = Vec::with_capacity(content.len());
    let mut index = 0;
    while index < content.len() {
        if content[index] == b'\r' && content.get(index + 1) == Some(&b'\n') {
            index += 1;
            continue;
        }
        normalized.push(content[index]);
        index += 1;
    }
    let mut frame = Vec::with_capacity(path.len() + normalized.len() + 24);
    frame.extend_from_slice(path.as_bytes());
    frame.push(0);
    frame.extend_from_slice(normalized.len().to_string().as_bytes());
    frame.push(0);
    frame.extend_from_slice(&normalized);
    frame
}

/// The path a locked package's `Cargo.lock` entry is framed under, before the
/// package's name.
pub const LOCKED_PACKAGE: &str = "Cargo.lock#";

/// The `[[package]]` entries of `name` in the text of a `Cargo.lock`: the
/// version, source, and checksum that decide which code is linked. Empty when
/// it names no such package.
pub fn locked_package(lock: &str, name: &str) -> String {
    let named = format!("name = \"{name}\"");
    let lock = lock.replace("\r\n", "\n");
    lock.split("\n\n").map(str::trim).filter(|entry| entry.lines().any(|line| line == named)).collect::<Vec<_>>().join("\n")
}

/// Lowercase SHA-256 hex of every `(path, content)` frame, in path order
/// whatever order `files` is given in.
pub fn implementation_digest(files: &[(&str, &[u8])]) -> String {
    let mut sorted: Vec<&(&str, &[u8])> = files.iter().collect();
    sorted.sort_by(|left, right| left.0.cmp(right.0));
    let mut hasher = biscuit_hash::Sha256Hasher::new();
    for (path, content) in sorted {
        hasher.update(&frame_source(path, content));
    }
    hasher.finalize()
}
