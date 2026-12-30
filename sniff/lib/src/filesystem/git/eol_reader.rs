//! Git's end-of-line conversion of working-tree bytes, with no other filter.
//! See [`GitRepo::eol_reader`].

use std::sync::{Mutex, PoisonError};

use gix::bstr::{BStr, ByteSlice as _};
use gix::filter::plumbing::eol;

use super::git_path::GitPath;
use super::tracked_state::load_index_blob;
use super::types::GitRepo;
use crate::{Result, SniffError};

/// Request-scoped end-of-line conversion for one repository.
///
/// Captures the repository configuration, the attribute sources, and the
/// index once; every [`EolReader::to_git`] answers from that capture, so a
/// later edit to `.git/config` or the index is not seen. Working-tree
/// `.gitattributes` files are read lazily as directories are first visited.
///
/// `Send + Sync`: concurrent calls are allowed and serialize on one internal
/// lock.
pub struct EolReader {
    config: eol::Configuration,
    state: Mutex<State>,
}

struct State {
    repo: gix::Repository,
    index: gix::worktree::Index,
    stack: gix::worktree::Stack,
    attributes: gix::attrs::search::Outcome,
}

const _: () = {
    const fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<EolReader>();
};

impl std::fmt::Debug for EolReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EolReader")
            .field("config", &self.config)
            .finish_non_exhaustive()
    }
}

/// What [`EolReader::to_git`] did to the bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum EolConversion {
    /// No end-of-line rule applies, or applying it leaves the bytes as they
    /// were: the input is already the form Git would store.
    Unchanged,
    /// The bytes Git would store after converting CRLF line endings to LF.
    Converted(Vec<u8>),
}

impl GitRepo {
    /// An [`EolReader`] over this repository's current configuration,
    /// attributes, and index.
    ///
    /// Only end-of-line conversion is modeled (`core.autocrlf`, `core.eol`,
    /// and the `text`, `eol`, and legacy `crlf` attributes, with Git's
    /// precedence). No `filter` driver ever runs, and `ident` and
    /// `working-tree-encoding` are not applied. A missing index or a missing
    /// attributes file is the empty default.
    ///
    /// ## Errors
    ///
    /// - [`SniffError::BareRepository`]: the repository has no working tree.
    /// - [`SniffError::InvalidGitConfig`]: `core.autocrlf` is not `input` or
    ///   a Git boolean, or `core.eol` is not `lf`, `crlf`, or `native` (any
    ///   case). Git itself ignores a bad `core.eol`; it is refused here
    ///   rather than guessed.
    /// - [`SniffError::Git`]: unreadable index or attribute sources.
    pub fn eol_reader(&self) -> Result<EolReader> {
        if self.is_bare() {
            return Err(SniffError::BareRepository {
                path: self.repo_root().to_path_buf(),
            });
        }
        self.with_gix(EolReader::new)
    }
}

impl EolReader {
    /// [`GitRepo::eol_reader`] for a repository known to have a working tree.
    pub(super) fn new(repo: &gix::Repository) -> Result<Self> {
        let snapshot = repo.config_snapshot();
        let config = eol::Configuration {
            auto_crlf: parse_auto_crlf(
                snapshot
                    .plumbing()
                    .string_implicit("core.autocrlf")
                    .as_ref(),
            )
            .map_err(|value| invalid_config("core.autocrlf", value, repo))?,
            eol: parse_eol(snapshot.plumbing().string_implicit("core.eol").as_ref())
                .map_err(|value| invalid_config("core.eol", value, repo))?,
        };
        let index = super::open::read_index(repo)?;
        let stack = repo
            .attributes_only(
                &index,
                gix::worktree::stack::state::attributes::Source::WorktreeThenIdMapping,
            )
            .map_err(|error| SniffError::git("attributes", error))?
            .detach();
        let attributes = stack.selected_attribute_matches(["text", "eol", "crlf"]);
        Ok(Self {
            config,
            state: Mutex::new(State {
                repo: repo.clone(),
                index,
                stack,
                attributes,
            }),
        })
    }

    /// Converts working-tree `bytes` at `path` to the form Git would store,
    /// applying only end-of-line conversion.
    ///
    /// `path` need not be in the index: attributes and configuration still
    /// apply to an untracked path. When the rule is `text=auto` (including
    /// `core.autocrlf` with no attribute), the index blob at `path` is read
    /// only if `bytes` contain a CRLF, and an index blob that already holds
    /// CRLF leaves the bytes unchanged, as Git does. Git's CRLF round-trip
    /// safety check (`core.safecrlf`) is not applied: this writes no Git
    /// data, so it has nothing to refuse.
    ///
    /// ## Errors
    ///
    /// [`SniffError::Git`]: an attributes file or the index blob cannot be
    /// read.
    pub fn to_git(&self, path: &GitPath, bytes: &[u8]) -> Result<EolConversion> {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let state = &mut *guard;
        let relative = path.as_bytes().as_bstr();
        state
            .stack
            .at_entry(relative, None, &state.repo.objects)
            .map_err(|error| SniffError::git("attributes", error))?
            .matching_attributes(&mut state.attributes);
        let digest = digest(&state.attributes, self.config);

        let (repo, index) = (&state.repo, &state.index);
        let mut index_object =
            |buffer: &mut Vec<u8>| load_index_blob(repo, index, relative, buffer);
        let mut converted = Vec::new();
        let changed = eol::convert_to_git(
            bytes,
            digest,
            &mut converted,
            &mut index_object,
            eol::convert_to_git::Options {
                round_trip_check: None,
                config: self.config,
            },
        )
        .map_err(|error| SniffError::git("eol conversion", error))?;
        Ok(if changed && converted != bytes {
            EolConversion::Converted(converted)
        } else {
            EolConversion::Unchanged
        })
    }
}

/// The conversion the `text`, `eol`, and `crlf` attributes and `config`
/// select, with Git's precedence (`convert_attrs` in Git, mirrored by
/// gix-filter's private `Configuration::at_path`): `text` wins over the
/// legacy `crlf`; `eol` implies `text` unless the file is binary; with no
/// attribute, `core.autocrlf` decides.
fn digest(
    attributes: &gix::attrs::search::Outcome,
    config: eol::Configuration,
) -> eol::AttributesDigest {
    use eol::AttributesDigest as Digest;
    use gix::attrs::StateRef;

    let (mut text, mut eol_attr, mut crlf) = (None, None, None);
    for matched in attributes.iter_selected() {
        let state = matched.assignment.state;
        match matched.assignment.name.as_str() {
            "text" => text = Some(state),
            "eol" => eol_attr = Some(state),
            "crlf" => crlf = Some(state),
            _ => {}
        }
    }
    let text_digest = |state: Option<StateRef<'_>>| match state? {
        StateRef::Unspecified => None,
        StateRef::Set => Some(Digest::Text),
        StateRef::Unset => Some(Digest::Binary),
        StateRef::Value(value) => match value.as_bstr().as_bytes() {
            b"input" => Some(Digest::TextInput),
            b"auto" => Some(Digest::TextAuto),
            _ => None,
        },
    };
    let mut digest = text_digest(text).or_else(|| text_digest(crlf));
    if digest != Some(Digest::Binary) {
        let mode = match eol_attr {
            Some(StateRef::Value(value)) => match value.as_bstr().as_bytes() {
                b"lf" => Some(eol::Mode::Lf),
                b"crlf" => Some(eol::Mode::CrLf),
                _ => None,
            },
            _ => None,
        };
        digest = match (digest, mode) {
            (Some(Digest::TextAuto), Some(eol::Mode::Lf)) => Some(Digest::TextAutoInput),
            (Some(Digest::TextAuto), Some(eol::Mode::CrLf)) => Some(Digest::TextAutoCrlf),
            (_, Some(eol::Mode::CrLf)) => Some(Digest::TextCrlf),
            (_, Some(eol::Mode::Lf)) => Some(Digest::TextInput),
            (digest, None) => digest,
        };
    }
    match digest {
        None => config.auto_crlf.into(),
        Some(Digest::Text) => config.to_eol().into(),
        Some(digest) => digest,
    }
}

/// `core.autocrlf` as Git reads it: `input`, a Git boolean, or, written
/// without `=`, true. The error is the rejected value for the message.
fn parse_auto_crlf(
    value: Option<&Option<gix::bstr::BString>>,
) -> std::result::Result<eol::AutoCrlf, String> {
    match value {
        None => Ok(eol::AutoCrlf::Disabled),
        Some(None) => Ok(eol::AutoCrlf::Enabled),
        Some(Some(value)) => gix::config::tree::Core::AUTO_CRLF
            .try_into_autocrlf(value.as_bstr())
            .map_err(|_| quoted(value.as_bstr())),
    }
}

/// `core.eol`: `lf`, `crlf`, or `native` in any case, as Git accepts them.
fn parse_eol(
    value: Option<&Option<gix::bstr::BString>>,
) -> std::result::Result<Option<eol::Mode>, String> {
    let Some(value) = value else {
        return Ok(None);
    };
    let Some(value) = value else {
        return Err("(no value)".to_owned());
    };
    match value.to_ascii_lowercase().as_slice() {
        b"lf" => Ok(Some(eol::Mode::Lf)),
        b"crlf" => Ok(Some(eol::Mode::CrLf)),
        // `None` is gix's spelling of native; see `eol::Configuration::eol`.
        b"native" => Ok(None),
        _ => Err(quoted(value.as_bstr())),
    }
}

fn quoted(value: &BStr) -> String {
    format!("'{value}'")
}

fn invalid_config(key: &'static str, value: String, repo: &gix::Repository) -> SniffError {
    SniffError::InvalidGitConfig {
        key,
        value,
        path: repo.workdir().unwrap_or(repo.git_dir()).to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Unset is only testable here: a fixture repository inherits the host's
    /// system configuration, which sets `core.autocrlf` on Git for Windows.
    #[test]
    fn eol_unset_configuration_is_gits_default() {
        assert_eq!(parse_auto_crlf(None), Ok(eol::AutoCrlf::Disabled));
        assert_eq!(parse_eol(None), Ok(None));
        let digest_without_attributes: eol::AttributesDigest =
            eol::Configuration::default().auto_crlf.into();
        assert_eq!(digest_without_attributes, eol::AttributesDigest::Binary);
    }
}
