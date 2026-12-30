//! Where a repository's objects are, and how to name those places to Git.

use std::ffi::OsString;
use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

use gix::bstr::{BString, ByteSlice};

use crate::{Result, SniffError};

/// `primary` and every store it borrows objects from, directly or through
/// another store, by canonical path. Each is listed once, before the stores
/// it adds, so stores that borrow from each other are fine.
///
/// ## Errors
///
/// Names the `info/alternates` file and line of an entry with malformed
/// quoting or one that is not a directory. Git drops such an entry with a
/// warning; a comparison could then miss objects it needs, so none is made.
pub(crate) fn resolve(primary: &Path) -> Result<Vec<PathBuf>> {
    let canonical = |path: &Path| biscuit_file::canonicalize_simplified(path);
    let mut stores = vec![canonical(primary).map_err(|error| SniffError::git("object store", error))?];
    let mut next = 0;
    while let Some(owner) = stores.get(next).cloned() {
        next += 1;
        let file = owner.join("info").join("alternates");
        let content = match std::fs::read(&file) {
            Ok(content) => content,
            Err(error) if error.kind() == ErrorKind::NotFound => continue,
            Err(error) => return Err(invalid(&file, None, &error.to_string())),
        };
        for (line, entry) in parse(&content).map_err(|line| invalid(&file, Some(line), "malformed quoting"))? {
            let path = gix::path::from_bstring(entry)
                .map_err(|_| invalid(&file, Some(line), "the path is not valid on this system"))?;
            // Joining an absolute path replaces the owner.
            let store = canonical(&owner.join(&path))
                .map_err(|error| invalid(&file, Some(line), &format!("{}: {error}", path.display())))?;
            if !store.is_dir() {
                return Err(invalid(&file, Some(line), &format!("{} is not a directory", path.display())));
            }
            if !stores.contains(&store) {
                stores.push(store);
            }
        }
    }
    Ok(stores)
}

fn invalid(file: &Path, line: Option<usize>, reason: &str) -> SniffError {
    let line = line.map(|line| format!(":{line}")).unwrap_or_default();
    SniffError::git(
        "object store alternates",
        Error::new(ErrorKind::InvalidData, format!("{}{line}: {reason}", file.display())),
    )
}

/// The entries of an `info/alternates` file with their line numbers, or the
/// line of the first one whose quoting is malformed. As in Git, `#` starts a
/// comment line, and an entry that starts with `"` is C-quoted and may span
/// lines.
fn parse(content: &[u8]) -> std::result::Result<Vec<(usize, BString)>, usize> {
    let mut entries = Vec::new();
    let mut rest = content;
    let mut line = 1;
    while !rest.is_empty() {
        let mut end = rest.find_byte(b'\n').unwrap_or(rest.len());
        if rest[0] == b'"' {
            let (entry, consumed) = gix::quote::ansi_c::undo(rest.as_bstr()).map_err(|_| line)?;
            if !matches!(rest.get(consumed), None | Some(b'\n')) {
                return Err(line);
            }
            entries.push((line, entry.into_owned()));
            end = consumed;
        } else if end > 0 && rest[0] != b'#' {
            entries.push((line, rest[..end].into()));
        }
        line += rest[..end].find_iter("\n").count() + 1;
        rest = rest.get(end + 1..).unwrap_or_default();
    }
    Ok(entries)
}

/// The value of `GIT_ALTERNATE_OBJECT_DIRECTORIES` that names `stores`.
///
/// Every element is C-quoted, so a path that holds the list separator, a
/// quote or a leading `#` stays one element. Only quotes and backslashes need
/// escaping; every other byte reaches Git as it is.
pub(crate) fn alternates_value(stores: &[PathBuf]) -> OsString {
    const SEPARATOR: &str = if cfg!(windows) { ";" } else { ":" };
    let mut value = OsString::new();
    for (index, store) in stores.iter().enumerate() {
        if index > 0 {
            value.push(SEPARATOR);
        }
        value.push("\"");
        value.push(escaped(store));
        value.push("\"");
    }
    value
}

#[cfg(unix)]
fn escaped(path: &Path) -> OsString {
    use std::os::unix::ffi::{OsStrExt as _, OsStringExt as _};
    let mut out = Vec::new();
    for &byte in path.as_os_str().as_bytes() {
        if matches!(byte, b'"' | b'\\') {
            out.push(b'\\');
        }
        out.push(byte);
    }
    OsString::from_vec(out)
}

#[cfg(windows)]
fn escaped(path: &Path) -> OsString {
    use std::os::windows::ffi::{OsStrExt as _, OsStringExt as _};
    let mut out = Vec::new();
    for unit in path.as_os_str().encode_wide() {
        if unit == u16::from(b'"') || unit == u16::from(b'\\') {
            out.push(u16::from(b'\\'));
        }
        out.push(unit);
    }
    OsString::from_wide(&out)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    /// `<top>/<name>/objects` for each name, by canonical path.
    fn stores<const N: usize>(names: [&str; N]) -> (tempfile::TempDir, [PathBuf; N]) {
        let top = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(top.path()).unwrap();
        let stores = names.map(|name| {
            let store = root.join(name).join("objects");
            fs::create_dir_all(store.join("info")).unwrap();
            store
        });
        (top, stores)
    }

    fn borrow(store: &Path, alternates: impl AsRef<[u8]>) {
        fs::write(store.join("info").join("alternates"), alternates).unwrap();
    }

    #[test]
    fn a_store_without_alternates_stands_alone() {
        let (_top, [own]) = stores(["own"]);
        assert_eq!(resolve(&own).unwrap(), std::slice::from_ref(&own));
        borrow(&own, "");
        assert_eq!(resolve(&own).unwrap(), [own]);
    }

    /// `middle`'s relative entry leads to `far` only from `middle` itself:
    /// read from `own`, the same text names no directory.
    #[test]
    fn nested_relative_alternates_resolve_beside_their_owner() {
        let (_top, [own, middle, far]) = stores(["own", "deep/er/middle", "deep/far"]);
        borrow(&own, "# borrowed\n\n../../deep/er/middle/objects\n");
        borrow(&middle, "../../../far/objects");
        assert_eq!(resolve(&own).unwrap(), [own, middle, far]);
    }

    #[test]
    fn repeated_and_circular_alternates_are_listed_once() {
        let (_top, [own, other]) = stores(["own", "other"]);
        borrow(&own, format!("../../other/objects\n{}\n../../own/objects\n", other.display()));
        borrow(&other, "../../own/objects\n");
        assert_eq!(resolve(&own).unwrap(), [own, other]);
    }

    #[test]
    fn a_quoted_alternate_is_unquoted() {
        let (_top, [own, spaced]) = stores(["own", "with space"]);
        borrow(&own, "\"../../with\\040space/objects\"\n# end\n");
        assert_eq!(resolve(&own).unwrap(), [own, spaced]);
    }

    /// One bad entry rejects the whole list, and is located.
    #[test]
    fn a_malformed_or_absent_alternate_is_a_located_error() {
        let (_top, [own, other]) = stores(["own", "other"]);
        let valid = "../../other/objects\n";
        borrow(&own, valid);
        assert_eq!(resolve(&own).unwrap(), [own.clone(), other]);
        fs::write(own.join("a-file"), "").unwrap();
        let cases =
            ["\"../../other/objects\n", "\"../../other/objects\"x\n", "../../absent/objects\n", "a-file\n"];
        for bad in cases {
            borrow(&own, format!("{valid}{bad}"));
            let error = resolve(&own).expect_err(bad).to_string();
            let place = format!("{}:2: ", own.join("info").join("alternates").display());
            assert!(error.contains(&place), "{bad:?}: {error}");
        }
    }

    #[test]
    fn every_listed_store_is_quoted() {
        assert_eq!(alternates_value(&[]), "");
        #[cfg(unix)]
        assert_eq!(
            alternates_value(&["/a:b".into(), r#"/c"d\e"#.into(), "/#f g".into()]),
            r#""/a:b":"/c\"d\\e":"/#f g""#
        );
        #[cfg(windows)]
        assert_eq!(alternates_value(&[r"C:\a;b".into(), r"D:\c d".into()]), r#""C:\\a;b";"D:\\c d""#);
    }
}
