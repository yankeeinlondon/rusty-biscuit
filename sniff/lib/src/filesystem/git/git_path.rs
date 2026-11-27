//! Byte-native repository-relative paths, as Git stores them. See
//! [`GitPath`].

use std::fmt;
use std::path::PathBuf;

use crate::{Result, SniffError};

/// A repository-relative path spelled with Git's own bytes.
///
/// Git stores path names as bytes with `/` separators; on Unix those bytes
/// may be any non-NUL sequence, including invalid UTF-8. A `GitPath` keeps
/// them exactly, so two distinct committed or indexed names never collapse
/// into one, and orders by those bytes (Git's tree and index order).
///
/// Construction checks only what holds on every OS: the path is nonempty,
/// relative, NUL-free, and has no empty, `.` or `..` component. Whether the
/// name can exist on this host's filesystem is
/// [`to_native_path`](Self::to_native_path)'s question.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GitPath(Vec<u8>);

impl GitPath {
    /// Validate `bytes` as a repository-relative Git path.
    ///
    /// ## Errors
    ///
    /// [`SniffError::InvalidRepositoryPath`], naming the escaped bytes, when
    /// the path is empty, starts with `/`, contains NUL, or has an empty,
    /// `.` or `..` component.
    pub fn new(bytes: impl Into<Vec<u8>>) -> Result<Self> {
        let path = Self(bytes.into());
        let reject = |reason| SniffError::InvalidRepositoryPath {
            path: path.escaped(),
            reason,
        };
        if path.0.is_empty() {
            return Err(reject("path is empty"));
        }
        if path.0.starts_with(b"/") {
            return Err(reject("path is absolute"));
        }
        if path.0.contains(&0) {
            return Err(reject("path contains NUL"));
        }
        for component in path.components() {
            match component {
                b"" => return Err(reject("path has an empty component")),
                b"." | b".." => return Err(reject("path has a '.' or '..' component")),
                _ => {}
            }
        }
        Ok(path)
    }

    /// The path's bytes exactly as Git stores them.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// The `/`-separated components, in order. Never empty.
    pub fn components(&self) -> impl Iterator<Item = &[u8]> {
        self.0.split(|byte| *byte == b'/')
    }

    /// The path as a native relative path to join onto the checkout root.
    ///
    /// The spelling is Git's on every OS, `/` separators included (Windows
    /// accepts them). On Unix the bytes are kept exactly. On Windows the path
    /// must be UTF-8 and every component must name exactly one file that no
    /// other spelling also names; see the errors below.
    ///
    /// The projection is lexical: it never consults the filesystem, so a
    /// symbolic link on disk today cannot change what a committed path means.
    ///
    /// ## Errors
    ///
    /// [`SniffError::InvalidRepositoryPath`], naming the escaped bytes, when
    /// the native path would not be exactly these components. On Windows
    /// that is a non-UTF-8 name, a component holding `<>:"|?*\` or a control
    /// character (`:` also names an NTFS stream), a component ending in `.`
    /// or a space (Windows strips them, aliasing another name), a reserved
    /// device name such as `CON` or `com1.txt`, or an 8.3 short-name form
    /// such as `GIT~1` that can alias a long name.
    pub fn to_native_path(&self) -> Result<PathBuf> {
        let reject = |reason| SniffError::InvalidRepositoryPath {
            path: self.escaped(),
            reason,
        };
        let native = native_path(self).map_err(reject)?;
        let identity = biscuit_file::PathIdentity::new(&native);
        let expected = self.native_components().map_err(reject)?;
        if identity.components() != expected.as_slice() {
            return Err(reject("path does not map to one native component per Git component"));
        }
        Ok(native)
    }

    /// The path as display text: UTF-8 runs verbatim, with `\`, control
    /// characters and every byte of an invalid UTF-8 sequence escaped
    /// (`\xff`), so distinct paths never render alike.
    pub fn escaped(&self) -> String {
        let mut out = String::with_capacity(self.0.len());
        for chunk in self.0.utf8_chunks() {
            for ch in chunk.valid().chars() {
                if ch == '\\' || ch.is_control() {
                    out.extend(ch.escape_default());
                } else {
                    out.push(ch);
                }
            }
            for byte in chunk.invalid() {
                out.push_str(&format!("\\x{byte:02x}"));
            }
        }
        out
    }

    fn native_components(&self) -> std::result::Result<Vec<std::ffi::OsString>, &'static str> {
        #[cfg(unix)]
        {
            use std::os::unix::ffi::OsStrExt;
            Ok(self
                .components()
                .map(|name| std::ffi::OsStr::from_bytes(name).to_os_string())
                .collect())
        }
        #[cfg(not(unix))]
        {
            self.components()
                .map(|name| {
                    std::str::from_utf8(name)
                        .map(std::ffi::OsString::from)
                        .map_err(|_| NOT_UTF8)
                })
                .collect()
        }
    }
}

impl fmt::Display for GitPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.escaped())
    }
}

impl fmt::Debug for GitPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "GitPath({:?})", self.escaped())
    }
}

#[cfg(unix)]
fn native_path(path: &GitPath) -> std::result::Result<PathBuf, &'static str> {
    use std::os::unix::ffi::OsStrExt;
    Ok(PathBuf::from(std::ffi::OsStr::from_bytes(path.as_bytes())))
}

#[cfg(not(unix))]
const NOT_UTF8: &str = "path is not UTF-8, which a Windows path cannot hold";

#[cfg(not(unix))]
fn native_path(path: &GitPath) -> std::result::Result<PathBuf, &'static str> {
    let text = std::str::from_utf8(path.as_bytes()).map_err(|_| NOT_UTF8)?;
    for name in text.split('/') {
        if let Some(reason) = windows_component_problem(name) {
            return Err(reason);
        }
    }
    // Git's `/` is kept: Windows accepts it, and callers that hash or
    // compare the spelling (`working_state`'s id) stay equal across OSes.
    Ok(PathBuf::from(text))
}

/// Why `name` cannot be one Windows path component that names only itself,
/// or `None` when it can.
///
/// Compiled on every OS so its rules are tested everywhere; only Windows
/// applies it.
#[cfg(any(not(unix), test))]
pub(crate) fn windows_component_problem(name: &str) -> Option<&'static str> {
    if name
        .chars()
        .any(|ch| ch.is_control() || matches!(ch, '<' | '>' | ':' | '"' | '|' | '?' | '*' | '\\'))
    {
        return Some("path has a character a Windows path cannot hold");
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return Some("path has a component ending in '.' or ' ', which Windows strips");
    }
    // A device name is reserved whatever its extension (`nul.txt`) and
    // trailing spaces before it (`CON .txt`).
    let stem = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    let reserved = ["CON", "PRN", "AUX", "NUL"].iter().any(|device| stem.eq_ignore_ascii_case(device))
        || ["COM", "LPT"].iter().any(|prefix| {
            stem.len() > prefix.len()
                && stem.is_char_boundary(prefix.len())
                && stem[..prefix.len()].eq_ignore_ascii_case(prefix)
                && matches!(&stem[prefix.len()..], "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
        });
    if reserved {
        return Some("path has a reserved Windows device name");
    }
    if is_short_name_form(name) {
        return Some("path has an 8.3 short-name form that can alias another name on Windows");
    }
    None
}

/// Whether `name` has the shape Windows generates for 8.3 short names
/// (`PROGRA~1`, `GIT~1`, `REPORT~12.TXT`): one to six characters, `~`, a
/// number, and an optional extension of up to three characters.
#[cfg(any(not(unix), test))]
fn is_short_name_form(name: &str) -> bool {
    let (base, extension) = match name.rsplit_once('.') {
        Some((base, extension)) if !base.is_empty() => (base, Some(extension)),
        _ => (name, None),
    };
    if extension.is_some_and(|extension| extension.is_empty() || extension.chars().count() > 3) {
        return false;
    }
    let Some((stem, number)) = base.rsplit_once('~') else {
        return false;
    };
    let stem_len = stem.chars().count();
    (1..=6).contains(&stem_len)
        && !stem.contains('~')
        && !number.is_empty()
        && number.chars().all(|ch| ch.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn construction_rejects_paths_that_are_not_repository_relative() {
        for (bytes, reason) in [
            (&b""[..], "empty"),
            (b"/abs", "absolute"),
            (b"a\0b", "NUL"),
            (b"a//b", "empty component"),
            (b"a/", "empty component"),
            (b"./a", "'.'"),
            (b"a/../b", "'.'"),
        ] {
            let error = GitPath::new(bytes).unwrap_err();
            assert!(
                matches!(&error, SniffError::InvalidRepositoryPath { reason: r, .. } if r.contains(reason)),
                "{bytes:?}: {error}"
            );
        }
    }

    #[test]
    fn bytes_order_and_escaping_are_exact() {
        let a = GitPath::new(b"dir/a\xffb.rs".to_vec()).unwrap();
        assert_eq!(a.as_bytes(), b"dir/a\xffb.rs");
        assert_eq!(a.escaped(), "dir/a\\xffb.rs");
        assert_eq!(GitPath::new("café/x\\y\tz").unwrap().escaped(), "café/x\\\\y\\tz");
        let mut sorted = vec![
            GitPath::new("b").unwrap(),
            GitPath::new("a/z").unwrap(),
            GitPath::new("a.rs").unwrap(),
        ];
        sorted.sort();
        let spelled: Vec<_> = sorted.iter().map(GitPath::escaped).collect();
        assert_eq!(spelled, ["a.rs", "a/z", "b"], "byte order: '.' (0x2e) sorts before '/' (0x2f)");
    }

    #[test]
    fn native_projection_keeps_every_component_in_git_spelling() {
        let native = GitPath::new("src/nested dir/lib.rs").unwrap().to_native_path().unwrap();
        assert_eq!(native, PathBuf::from("src").join("nested dir").join("lib.rs"));
        assert_eq!(native.to_str(), Some("src/nested dir/lib.rs"), "'/' is kept on every OS");
    }

    #[cfg(unix)]
    #[test]
    fn unix_projection_keeps_non_utf8_and_windows_only_problem_names() {
        use std::os::unix::ffi::OsStrExt;
        for bytes in [&b"a\xffb.rs"[..], b"CON", b"x:y", b"trailing.", b"GIT~1", b"back\\slash"] {
            let native = GitPath::new(bytes).unwrap().to_native_path().unwrap();
            assert_eq!(native.as_os_str().as_bytes(), bytes);
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_projection_rejects_unrepresentable_components() {
        for bytes in [&b"a\xffb.rs"[..], b"dir/CON", b"x:y", b"trailing.", b"GIT~1/x", b"back\\slash"] {
            let error = GitPath::new(bytes).unwrap().to_native_path().unwrap_err();
            assert!(matches!(error, SniffError::InvalidRepositoryPath { .. }), "{bytes:?}: {error}");
        }
    }

    #[test]
    fn windows_component_rules() {
        for name in [
            "a<b", "a>b", "a:b", "file::$DATA", "a\"b", "a|b", "a?b", "a*b", "a\\b", "a\u{1}b",
            "dot.", "space ", ".git.", "CON", "con", "Con.txt", "nul.tar.gz", "AUX", "PRN", "COM1",
            "lpt9.log", "COM¹", "CON .txt", "GIT~1", "git~1", "PROGRA~1", "REPORT~12.TXT", "a~1.rs",
        ] {
            assert!(windows_component_problem(name).is_some(), "{name} must be rejected");
        }
        for name in [
            "lib.rs", ".git", ".gitignore", "CONFIG", "console.rs", "COM", "COM10", "LPT", "nul_x",
            "~1", "toolong~1", "a~b", "a~1.toml", "a~", "naïve.rs", "space in.rs",
        ] {
            assert_eq!(windows_component_problem(name), None, "{name} must be accepted");
        }
    }
}
