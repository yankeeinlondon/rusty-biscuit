//! `git ls-tree -r --full-tree <commit> -- <paths>`, read from tree objects.
//!
//! Each line is `<mode> <type> <id>\t<path>`, byte for byte what Git prints
//! with its default `core.quotePath`: entries in tree order, modes
//! canonicalized, symlinks as `120000 blob`, submodules as `160000 commit`,
//! and unusual paths C-quoted.

use super::{GitObjects, ObjectId, RawTreeEntry};
use crate::error::EvidenceError;

/// What a listing found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listing {
    /// The lines, in Git's output order. A path absent from the tree
    /// contributes nothing.
    Lines(Vec<String>),
    /// An object the listing has to read is unavailable; nothing is listed,
    /// because a partial listing would be a different identity.
    MissingObject(ObjectId),
}

/// A literal pathspec, normalized the way Git's `prefix_path` does.
struct Pathspec {
    /// Repository-relative, `/`-separated, without a trailing `/`; empty for
    /// the whole tree.
    path: Vec<u8>,
    /// Written with a trailing `/`: it then matches only a tree or submodule.
    directory_only: bool,
}

/// Normalize `path`. `None` for a path Git refuses: one that leaves the
/// repository (`..` above the root), is absolute, or carries pathspec magic
/// (a leading `:`), which this reader does not interpret.
fn pathspec(path: &str) -> Option<Pathspec> {
    if path.starts_with('/') || path.starts_with(':') {
        return None;
    }
    let mut components: Vec<&str> = Vec::new();
    for component in path.split('/') {
        match component {
            "" | "." => {}
            ".." => {
                components.pop()?;
            }
            name => components.push(name),
        }
    }
    let directory_only = path.ends_with('/') && !components.is_empty();
    Some(Pathspec { path: components.join("/").into_bytes(), directory_only })
}

impl Pathspec {
    fn matches(&self, full: &[u8], entry: &RawTreeEntry) -> bool {
        if self.path.is_empty() {
            return true;
        }
        full == self.path.as_slice() && (!self.directory_only || entry.kind() != "blob")
    }

    /// Whether this pathspec names something strictly inside directory `full`.
    fn is_below(&self, full: &[u8]) -> bool {
        self.path.len() > full.len() && self.path.starts_with(full) && self.path[full.len()] == b'/'
    }
}

/// List `paths` at `commit`, as one `git ls-tree` invocation would.
///
/// `Ok(None)` when Git would refuse the whole invocation because one of
/// `paths` leaves the repository, is absolute, or starts with `:` (pathspec
/// magic, which is not interpreted). An unavailable commit or tree is
/// [`Listing::MissingObject`], never an empty listing.
pub async fn ls_tree(
    git: &dyn GitObjects,
    commit: &ObjectId,
    paths: &[&str],
) -> Result<Option<Listing>, EvidenceError> {
    let Some(specs) = paths.iter().map(|path| pathspec(path)).collect::<Option<Vec<_>>>() else {
        return Ok(None);
    };
    let Some(root) = git.commit_tree(commit).await? else {
        return Ok(Some(Listing::MissingObject(commit.clone())));
    };
    list_tree(git, &root, &specs).await.map(Some)
}

/// One level of the depth-first walk: a tree's entries, the next one to
/// visit, the tree's path, and whether a pathspec already covers all of it.
struct Frame {
    entries: Vec<RawTreeEntry>,
    next: usize,
    prefix: Vec<u8>,
    covered: bool,
}

async fn list_tree(
    git: &dyn GitObjects,
    root: &ObjectId,
    specs: &[Pathspec],
) -> Result<Listing, EvidenceError> {
    let mut lines = Vec::new();
    if specs.is_empty() {
        return Ok(Listing::Lines(lines));
    }
    let Some(entries) = git.tree(root).await? else {
        return Ok(Listing::MissingObject(root.clone()));
    };
    let mut stack = vec![Frame { entries, next: 0, prefix: Vec::new(), covered: false }];
    while let Some(frame) = stack.last_mut() {
        let Some(entry) = frame.entries.get(frame.next).cloned() else {
            stack.pop();
            continue;
        };
        frame.next += 1;
        let mut full = frame.prefix.clone();
        if !full.is_empty() {
            full.push(b'/');
        }
        full.extend_from_slice(&entry.name);
        let covered = frame.covered || specs.iter().any(|spec| spec.matches(&full, &entry));
        if entry.is_tree() {
            if covered || specs.iter().any(|spec| spec.is_below(&full)) {
                let Some(children) = git.tree(&entry.id).await? else {
                    return Ok(Listing::MissingObject(entry.id));
                };
                stack.push(Frame { entries: children, next: 0, prefix: full, covered });
            }
        } else if covered {
            lines.push(format!(
                "{:06o} {} {}\t{}",
                entry.canonical_mode(),
                entry.kind(),
                entry.id.0,
                quote_path(&full)
            ));
        }
    }
    Ok(Listing::Lines(lines))
}

/// A path as Git prints it with `core.quotePath` on: unchanged unless it holds
/// `"`, `\`, a control character, DEL, or any byte of 0x80 or above, in which
/// case it is wrapped in double quotes with C escapes (`\t`, `\n`, `\"`,
/// `\\`, ...) and three-digit octal for the rest, so `é` prints as
/// `"\303\251"`.
pub fn quote_path(path: &[u8]) -> String {
    let needs_quotes = |byte: u8| byte < 0x20 || byte == b'"' || byte == b'\\' || byte >= 0x7f;
    if !path.iter().copied().any(needs_quotes) {
        // Every byte is printable ASCII.
        return path.iter().map(|&byte| char::from(byte)).collect();
    }
    let mut quoted = String::from("\"");
    for &byte in path {
        let named = match byte {
            0x07 => Some('a'),
            0x08 => Some('b'),
            b'\t' => Some('t'),
            b'\n' => Some('n'),
            0x0b => Some('v'),
            0x0c => Some('f'),
            b'\r' => Some('r'),
            b'"' => Some('"'),
            b'\\' => Some('\\'),
            _ => None,
        };
        match named {
            Some(escape) => {
                quoted.push('\\');
                quoted.push(escape);
            }
            None if needs_quotes(byte) => quoted.push_str(&format!("\\{byte:03o}")),
            None => quoted.push(char::from(byte)),
        }
    }
    quoted.push('"');
    quoted
}
