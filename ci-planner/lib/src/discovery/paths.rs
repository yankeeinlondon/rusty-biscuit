//! One spelling per directory, as the reference compares them.
//!
//! The reference spells a directory `os.path.normcase(os.path.realpath(p))`.
//! [`identity`] is that spelling computed lexically: `.` and `..` are
//! resolved and separators collapsed, but symlinks are **not** followed,
//! because the planner reads the checkout only through
//! [`Workspace`](crate::host::Workspace). Where the reference would resolve a
//! symlinked path dependency to the member it points at, this treats the
//! link as a distinct directory. A relative path is taken relative to the
//! checkout root (the reference uses the process's working directory, which
//! every caller sets to the root).

/// The path rules of one host family.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathStyle {
    /// `/` separators, case-sensitive (`posixpath.normcase` is the identity).
    Posix,
    /// `\` and `/` separators, case-folded (`ntpath.normcase`).
    Windows,
}

impl PathStyle {
    /// The style of the host the planner runs on.
    pub const HOST: PathStyle = if cfg!(windows) { PathStyle::Windows } else { PathStyle::Posix };

    pub(crate) fn separator(self) -> char {
        match self {
            PathStyle::Posix => '/',
            PathStyle::Windows => '\\',
        }
    }
}

/// `path`'s identity spelling: [`lexical`], then case-folded on Windows.
pub fn identity(path: &str, base: &str, style: PathStyle) -> String {
    let spelled = lexical(path, base, style);
    match style {
        PathStyle::Posix => spelled,
        PathStyle::Windows => spelled.to_lowercase(),
    }
}

/// `path` made absolute against `base` (itself absolute), with `.` and `..`
/// resolved, separators collapsed, and native separators.
pub fn lexical(path: &str, base: &str, style: PathStyle) -> String {
    let (prefix, parts) = split(path, base, style);
    let separator = style.separator();
    let mut spelled = prefix;
    spelled.push(separator);
    spelled.push_str(&parts.join(&separator.to_string()));
    spelled
}

/// `path` joined onto `directory` as `pathlib`'s `/` joins: an absolute
/// `path` replaces `directory`.
pub(crate) fn join(directory: &str, path: &str, style: PathStyle) -> String {
    if is_absolute(path, style) {
        return path.to_owned();
    }
    let separator = style.separator();
    if directory.ends_with(separator) {
        format!("{directory}{path}")
    } else {
        format!("{directory}{separator}{path}")
    }
}

/// The lexical parent of an identity spelling; `None` at the filesystem root.
pub(crate) fn parent(spelled: &str, style: PathStyle) -> Option<String> {
    let separator = style.separator();
    let trimmed = spelled.trim_end_matches(separator);
    let cut = trimmed.rfind(separator)?;
    let head = &trimmed[..cut];
    // The root keeps its separator: `/` and `c:\` are directories.
    if head.is_empty() || (style == PathStyle::Windows && head.ends_with(':')) {
        let root = &trimmed[..=cut];
        return (root != spelled).then(|| root.to_owned());
    }
    Some(head.to_owned())
}

/// The lexical parent of a path as written (`Path(p).parent`), `/` or the
/// style's separator, before any normalization.
pub(crate) fn written_parent(path: &str, style: PathStyle) -> String {
    let is_separator = |character: char| {
        character == '/' || (style == PathStyle::Windows && character == '\\')
    };
    let trimmed = path.trim_end_matches(is_separator);
    match trimmed.rfind(is_separator) {
        None => ".".to_owned(),
        Some(0) => trimmed[..1].to_owned(),
        Some(cut) => trimmed[..cut].to_owned(),
    }
}

/// `spelled` relative to `root` (both identity spellings) as a
/// repository-relative `/` path (`.` for the root itself), or `None` when it
/// is not under `root`.
pub(crate) fn relative_to(spelled: &str, root: &str, style: PathStyle) -> Option<String> {
    let separator = style.separator();
    if spelled == root {
        return Some(".".to_owned());
    }
    let rest = if root.ends_with(separator) {
        spelled.strip_prefix(root)?
    } else {
        spelled.strip_prefix(root)?.strip_prefix(separator)?
    };
    (!rest.is_empty()).then(|| rest.replace(separator, "/"))
}

fn is_absolute(path: &str, style: PathStyle) -> bool {
    match style {
        PathStyle::Posix => path.starts_with('/'),
        PathStyle::Windows => {
            let bytes = path.as_bytes();
            path.starts_with(['/', '\\'])
                || (bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':')
        }
    }
}

/// The root prefix (without its trailing separator) and the normalized parts.
fn split(path: &str, base: &str, style: PathStyle) -> (String, Vec<String>) {
    let text = native(path, style);
    let (prefix, mut parts, rest) = match anchor(&text, style) {
        Some((prefix, rest)) => (prefix, Vec::new(), rest),
        None if style == PathStyle::Windows && text.starts_with('\\') => {
            let base = native(base, style);
            let prefix = anchor(&base, style).map(|(prefix, _)| prefix).unwrap_or_default();
            (prefix, Vec::new(), text.as_str())
        }
        None => {
            let base = native(base, style);
            let (prefix, base_rest) = anchor(&base, style).unwrap_or((String::new(), base.as_str()));
            (prefix, normalized(base_rest, style, Vec::new()), text.as_str())
        }
    };
    parts = normalized(rest, style, parts);
    (prefix, parts)
}

fn native(path: &str, style: PathStyle) -> String {
    match style {
        PathStyle::Posix => path.to_owned(),
        PathStyle::Windows => path.replace('/', "\\"),
    }
}

/// An absolute path's root prefix and the rest; `None` when it is relative
/// (or, on Windows, rooted without a drive).
fn anchor(text: &str, style: PathStyle) -> Option<(String, &str)> {
    match style {
        PathStyle::Posix => text.starts_with('/').then(|| (String::new(), text)),
        PathStyle::Windows if text.starts_with("\\\\") => {
            let mut pieces = text[2..].splitn(3, '\\');
            let server = pieces.next().unwrap_or_default();
            let share = pieces.next().unwrap_or_default();
            let prefix = format!("\\\\{server}\\{share}");
            let rest = &text[prefix.len().min(text.len())..];
            Some((prefix, rest))
        }
        // A drive-relative `c:x` is read as `c:\x`: Cargo never reports one.
        PathStyle::Windows if text.len() >= 2 && text.as_bytes()[1] == b':' => {
            Some((text[..2].to_owned(), &text[2..]))
        }
        PathStyle::Windows => None,
    }
}

fn normalized(rest: &str, style: PathStyle, mut parts: Vec<String>) -> Vec<String> {
    for part in rest.split(style.separator()) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other.to_owned()),
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn posix_identity_resolves_dots_and_never_folds_case() {
        assert_eq!(identity("/R/ws/./a/../B//", "/x", PathStyle::Posix), "/R/ws/B");
        assert_eq!(identity("b", "/R/ws", PathStyle::Posix), "/R/ws/b");
        assert_eq!(identity("/", "/x", PathStyle::Posix), "/");
        assert_eq!(identity("/..", "/x", PathStyle::Posix), "/");
    }

    #[test]
    fn windows_identity_folds_separators_and_case() {
        assert_eq!(identity("C:/Repo/ws/b", "c:\\", PathStyle::Windows), "c:\\repo\\ws\\b");
        assert_eq!(identity("c:\\repo\\ws\\b", "c:\\", PathStyle::Windows), "c:\\repo\\ws\\b");
        assert_eq!(identity("\\\\Server\\Share\\x", "c:\\", PathStyle::Windows), "\\\\server\\share\\x");
        assert_eq!(identity("b", "C:\\R", PathStyle::Windows), "c:\\r\\b");
    }

    #[test]
    fn parents_stop_at_the_root() {
        assert_eq!(parent("/a/b", PathStyle::Posix).as_deref(), Some("/a"));
        assert_eq!(parent("/a", PathStyle::Posix).as_deref(), Some("/"));
        assert_eq!(parent("/", PathStyle::Posix), None);
        assert_eq!(parent("c:\\a", PathStyle::Windows).as_deref(), Some("c:\\"));
        assert_eq!(parent("c:\\", PathStyle::Windows), None);
    }

    #[test]
    fn relative_paths_are_repository_relative() {
        assert_eq!(relative_to("/R/a/b", "/R", PathStyle::Posix).as_deref(), Some("a/b"));
        assert_eq!(relative_to("/R", "/R", PathStyle::Posix).as_deref(), Some("."));
        assert_eq!(relative_to("/Rx/a", "/R", PathStyle::Posix), None);
        assert_eq!(relative_to("/a", "/", PathStyle::Posix).as_deref(), Some("a"));
        assert_eq!(relative_to("c:\\r\\a\\b", "c:\\r", PathStyle::Windows).as_deref(), Some("a/b"));
    }

    #[test]
    fn written_parents_follow_pathlib() {
        assert_eq!(written_parent("/R/a/Cargo.toml", PathStyle::Posix), "/R/a");
        assert_eq!(written_parent("Cargo.toml", PathStyle::Posix), ".");
        assert_eq!(written_parent("/Cargo.toml", PathStyle::Posix), "/");
        assert_eq!(written_parent("C:\\R\\a\\Cargo.toml", PathStyle::Windows), "C:\\R\\a");
    }

    #[test]
    fn joins_replace_with_an_absolute_path() {
        assert_eq!(join("/R/a", "../b", PathStyle::Posix), "/R/a/../b");
        assert_eq!(join("/R/a", "/elsewhere", PathStyle::Posix), "/elsewhere");
        assert_eq!(join("/", "a", PathStyle::Posix), "/a");
    }
}
