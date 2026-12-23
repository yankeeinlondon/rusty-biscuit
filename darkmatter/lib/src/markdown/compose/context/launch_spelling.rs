//! The text a selected local file shows: its path in the launch checkout.
//!
//! One rule serves every value that resolves to a local file, whoever
//! supplied it: an entry inside the checkout the request was launched in
//! shows its checkout-relative path with `/` separators, the form Git's file
//! lists use (`sub/mod.md`); anything else shows its faithful absolute path.
//! The text describes the selected entry and is never read back to find it.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use biscuit_file::{LaunchScope, PathIdentity};

use super::request::SourceRepositories;

/// Which spellings of the launch checkout's root a projection may match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchRootAliases {
    /// Only spellings the request has already seen, plus the selecting
    /// checkout's root when its canonical form is the launch root's; never
    /// touches the entry or its folders.
    Known,
    /// Also the root's canonical form and, failing that, the canonical form
    /// of the entry's ancestors; each spelling found is remembered.
    Discover,
}

/// The text of a selected local file
/// ([`ComposeRequest::spell_selected_path`](super::request::ComposeRequest::spell_selected_path)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SelectedSpelling {
    /// Below the launch checkout's root, `/`-separated (`sub/mod.md`).
    CheckoutRelative(String),
    /// Anywhere else: faithful absolute text.
    Absolute(String),
}

impl SelectedSpelling {
    #[allow(missing_docs)]
    pub fn as_str(&self) -> &str {
        match self {
            Self::CheckoutRelative(text) | Self::Absolute(text) => text,
        }
    }

    #[allow(missing_docs)]
    pub fn into_string(self) -> String {
        match self {
            Self::CheckoutRelative(text) | Self::Absolute(text) => text,
        }
    }
}

/// A selected path with no faithful text: it is not valid Unicode.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the selected file `{}` has a name that is not valid Unicode", .0.display())]
pub struct UnrepresentableSelectedPath(pub PathBuf);

pub(super) fn spell(
    repositories: &SourceRepositories,
    launch: &LaunchScope,
    origin_checkout: Option<&Path>,
    selected: &Path,
    aliases: LaunchRootAliases,
) -> Result<SelectedSpelling, UnrepresentableSelectedPath> {
    let absolute = || {
        biscuit_file::faithful_path_text(selected)
            .map(SelectedSpelling::Absolute)
            .ok_or_else(|| UnrepresentableSelectedPath(selected.to_path_buf()))
    };
    let Some(launch_root) = launch.repository_root() else {
        return absolute();
    };
    let entry = PathIdentity::new(selected);
    let Some((root_depth, suffix)) =
        below_launch_root(repositories, launch_root, origin_checkout, selected, &entry, aliases)
    else {
        return absolute();
    };
    // A checkout the request knows deeper than the launch root (a nested
    // repository or submodule) owns the entry instead.
    let launch_spellings: Vec<PathIdentity> =
        repositories.root_spellings(launch_root).iter().map(|spelling| PathIdentity::new(spelling)).collect();
    let nested = repositories.known_roots().into_iter().chain(origin_checkout.map(Path::to_path_buf)).any(|root| {
        let root = PathIdentity::new(&root);
        !launch_spellings.contains(&root) && entry.starts_with(&root) && root.components().len() > root_depth
    });
    if nested {
        return absolute();
    }
    relative_text(&suffix).map(SelectedSpelling::CheckoutRelative).map_or_else(absolute, Ok)
}

/// The entry's names below the launch root, with the depth of the root
/// spelling they were found under; `None` when the entry is not below it.
fn below_launch_root(
    repositories: &SourceRepositories,
    launch_root: &Path,
    origin_checkout: Option<&Path>,
    selected: &Path,
    entry: &PathIdentity,
    aliases: LaunchRootAliases,
) -> Option<(usize, Vec<OsString>)> {
    let strip = |root: &Path| {
        let root = PathIdentity::new(root);
        entry.strip_prefix(&root).map(|suffix| (root.components().len(), suffix.to_vec()))
    };
    if let Some(found) = repositories.root_spellings(launch_root).iter().find_map(|spelling| strip(spelling)) {
        return Some(found);
    }
    if aliases == LaunchRootAliases::Known {
        // A value selected in another request (a sequence handing a task its
        // file) may spell the launch checkout through an alias this request
        // never admitted. Comparing the two checkout roots touches neither the
        // entry nor its folders, so a lazy value stays unread.
        let origin = origin_checkout.filter(|origin| entry.starts_with(&PathIdentity::new(origin)))?;
        let canonical = repositories.canonical_root(launch_root)?;
        if repositories.canonical_root(origin)? != canonical {
            return None;
        }
        repositories.record_alias(origin, launch_root);
        return strip(origin);
    }
    let canonical = repositories.canonical_root(launch_root)?;
    if let Some(found) = strip(&canonical) {
        return Some(found);
    }
    // The entry itself is never canonicalized: a link keeps its own name.
    let ancestor = selected
        .ancestors()
        .skip(1)
        .find(|ancestor| biscuit_file::canonicalize_simplified(ancestor).is_ok_and(|real| real == canonical))?;
    repositories.record_alias(ancestor, launch_root);
    strip(ancestor)
}

/// `/`-joined names, or `None` when there are none, one is not Unicode, or
/// one is a literal `.` or `..` (a Windows verbatim name) that would read
/// back as a step.
fn relative_text(suffix: &[OsString]) -> Option<String> {
    if suffix.is_empty() {
        return None;
    }
    let names: Option<Vec<&str>> =
        suffix.iter().map(|name| name.to_str().filter(|name| !matches!(*name, "." | ".."))).collect();
    Some(names?.join("/"))
}

#[cfg(test)]
mod tests;
