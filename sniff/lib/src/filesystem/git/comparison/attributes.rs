//! Whether a merge can be predicted from committed content alone, and the
//! committed attributes Git needs for it.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::io::Error;

use gix::ObjectId;
use gix::bstr::{BStr, BString, ByteSlice};
use gix::config::File;

use super::MergePolicy;
use super::session::Session;
use super::settings::MergeSettings;
use crate::filesystem::git::merge_conflicts::{
    PreparedMerge, SideChanges, SubmoduleChange, divergent_submodule, lossy_path, submodule_error,
};
use crate::{Result, SniffError};

const ATTRIBUTES: &str = "committed attributes";

/// The programs that attributes select for one path.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct SelectedPrograms {
    pub(crate) driver: Option<BString>,
    /// Whether `merge.default` names the driver.
    pub(crate) uses_default_driver: bool,
    pub(crate) filter: Option<BString>,
}

/// Rejects a merge in which a configured driver or filter, or
/// renormalization, applies to one of `paths`. `select` returns the programs
/// for the paths it is given, in their order.
///
/// A driver configured under a built-in name counts, because Git prefers it.
/// Only the presence of a command matters, even an empty one.
///
/// ## Errors
///
/// [`SniffError::UnsupportedMergeConfiguration`] with the setting and a path.
/// Renormalization is not scoped to a path, so it is reported for the first.
pub(crate) fn reject_external_programs(
    config: &File,
    settings: &MergeSettings,
    paths: &BTreeSet<BString>,
    select: impl FnOnce(&BTreeSet<BString>) -> Result<Vec<SelectedPrograms>>,
) -> Result<()> {
    let unsupported = |setting: String, path: &BString| SniffError::UnsupportedMergeConfiguration {
        setting,
        path: lossy_path(path.as_bstr()),
    };
    let Some(first) = paths.first() else {
        return Ok(());
    };
    if settings.renormalize {
        return Err(unsupported("merge.renormalize".to_owned(), first));
    }
    let configured = |section: &str, name: &BStr, key: &str| {
        let present = config.string_implicit_by(section, name, key).is_some();
        present.then(|| format!("{section}.{name}.{key}"))
    };
    for (path, programs) in paths.iter().zip(select(paths)?) {
        let default = settings.default_driver.as_ref().filter(|_| programs.uses_default_driver);
        let mut drivers = programs.driver.iter().chain(default);
        let mut found = drivers.find_map(|name| configured("merge", name.as_bstr(), "driver"));
        if let Some(name) = &programs.filter {
            let mut keys = ["process", "clean", "smudge"].into_iter();
            found = found.or_else(|| keys.find_map(|key| configured("filter", name.as_bstr(), key)));
        }
        if let Some(setting) = found {
            return Err(unsupported(setting, path));
        }
    }
    Ok(())
}

impl Session<'_> {
    /// Gets this session ready for the merge of `theirs` into `ours`, whose
    /// best common ancestors are `bases`, at least one and neither commit
    /// itself.
    ///
    /// Under [`MergePolicy::CommittedOnly`] it checks that nothing outside the
    /// committed content could change the result, and installs the
    /// destination's attributes. Live Git needs neither.
    ///
    /// ## Returns
    ///
    /// Under [`MergePolicy::CommittedOnly`] and in unaltered history, the same
    /// merge ready to run in memory, in case Git turns out to be missing.
    /// Otherwise [`Session::prepare_without_git`] decides about one then.
    pub(crate) fn prepare_merge(
        &self,
        ours: ObjectId,
        theirs: ObjectId,
        bases: &[ObjectId],
    ) -> Result<Option<PreparedMerge>> {
        let snapshot = &*self.context.snapshot;
        if self.context.policy == MergePolicy::LiveDrivers {
            return Ok(None);
        }
        let settings = snapshot.merge_settings()?;
        if snapshot.alters_history() {
            self.private.write_work_files(self.attribute_files(ours)?)?;
            self.reject_unsafe_configuration(ours, theirs, bases, settings)?;
            return Ok(None);
        }
        let repo = snapshot.repository();
        let prepared = PreparedMerge::new(&repo, ours, theirs, bases)?;
        prepared.reject_unsafe_configuration(&snapshot.config, settings)?;
        let index = prepared.ours_index();
        let files = index.entries().iter().filter(|entry| {
            let mode = entry.mode;
            is_attribute_file(entry.path(index))
                && (mode == gix::index::entry::Mode::FILE || mode == gix::index::entry::Mode::FILE_EXECUTABLE)
        });
        let files = files.map(|entry| {
            let blob = repo.find_blob(entry.id).map_err(|error| SniffError::git(ATTRIBUTES, error))?;
            Ok((entry.path(index).to_owned(), blob.detach().data))
        });
        self.private.write_work_files(files.collect::<Result<Vec<_>>>()?)?;
        Ok(Some(prepared))
    }

    /// The regular `.gitattributes` files of a commit in altered history. A
    /// symbolic link is no attribute file to Git either.
    fn attribute_files(&self, commit: ObjectId) -> Result<Vec<(BString, Vec<u8>)>> {
        let listing = self.query(ATTRIBUTES, &["ls-tree", "-r", "-z", "--full-tree", &commit.to_string()])?;
        let mut files = Vec::new();
        for record in records(ATTRIBUTES, &listing)? {
            // `<mode> <type> <id>\t<path>`
            let (entry, path) = record.split_once_str("\t").ok_or_else(|| malformed(ATTRIBUTES, record))?;
            if !is_attribute_file(path.as_bstr()) || !entry.starts_with(b"100") {
                continue;
            }
            let id = entry.rsplit_once_str(" ").and_then(|(_, id)| ObjectId::from_hex(id).ok());
            let id = id.ok_or_else(|| malformed(ATTRIBUTES, record))?;
            files.push((path.into(), self.query(ATTRIBUTES, &["cat-file", "blob", &id.to_string()])?));
        }
        Ok(files)
    }

    /// The check of `PreparedMerge::reject_unsafe_configuration`, with trees
    /// and attributes read by Git.
    fn reject_unsafe_configuration(
        &self,
        ours: ObjectId,
        theirs: ObjectId,
        bases: &[ObjectId],
        settings: &MergeSettings,
    ) -> Result<()> {
        let mut paths = BTreeSet::new();
        let mut sides = Vec::new();
        for base in bases {
            sides.push((self.changes(*base, ours, &mut paths)?, self.changes(*base, theirs, &mut paths)?));
        }
        if let Some(path) = divergent_submodule(&sides) {
            return Err(submodule_error(path.as_bstr()));
        }
        reject_external_programs(&self.context.snapshot.config, settings, &paths, |paths| {
            self.selected_programs(paths)
        })
    }

    /// Adds every path that differs between two commits to `paths`. Of the
    /// changes themselves only those of submodules are returned.
    fn changes(&self, from: ObjectId, to: ObjectId, paths: &mut BTreeSet<BString>) -> Result<SideChanges> {
        const OPERATION: &str = "participating changes";
        let (from, to) = (from.to_string(), to.to_string());
        let options = ["diff-tree", "-r", "--raw", "-z", "--no-renames", "--no-ext-diff", "--no-textconv"];
        let output = self.query(OPERATION, &[&options[..], &[from.as_str(), to.as_str()]].concat())?;
        let mut side = SideChanges::default();
        let mut records = records(OPERATION, &output)?;
        while let Some(change) = records.next() {
            // `:<old mode> <new mode> <old id> <new id> <status>`, then the path.
            let malformed = || malformed(OPERATION, change);
            let path: BString = records.next().ok_or_else(malformed)?.into();
            let fields: Vec<_> = change.strip_prefix(b":").ok_or_else(malformed)?.split_str(" ").collect();
            let [old_mode, new_mode, old_id, new_id, _status] = fields[..] else {
                return Err(malformed());
            };
            let pin = |mode: &[u8], id: &[u8]| {
                let id = ObjectId::from_hex(id).map_err(|_| malformed())?;
                Ok::<_, SniffError>((mode == b"160000").then_some(id))
            };
            let submodule = SubmoduleChange { base: pin(old_mode, old_id)?, tip: pin(new_mode, new_id)? };
            if submodule.base.is_some() || submodule.tip.is_some() {
                side.submodules.insert(path.clone(), submodule);
            }
            paths.insert(path);
        }
        Ok(side)
    }

    fn selected_programs(&self, paths: &BTreeSet<BString>) -> Result<Vec<SelectedPrograms>> {
        // Windows allows 32767 characters for a whole command line.
        const BATCH_BYTES: usize = if cfg!(windows) { 24 << 10 } else { 96 << 10 };
        let mut selected = Vec::with_capacity(paths.len());
        let mut paths = paths.iter().peekable();
        while paths.peek().is_some() {
            let mut args: Vec<OsString> = ["check-attr", "-z", "merge", "filter", "--"].map(Into::into).into();
            let mut batch = Vec::new();
            let mut bytes = 0;
            while let Some(path) = paths.next_if(|path| batch.is_empty() || bytes + path.len() < BATCH_BYTES) {
                // Quotes and the separating space.
                bytes += path.len() + 3;
                let native = gix::path::from_bstring(path.clone())
                    .map_err(|_| malformed(ATTRIBUTES, path.as_bstr()))?;
                args.push(native.into());
                batch.push(path);
            }
            let output = self.query(ATTRIBUTES, &args)?;
            let fields: Vec<_> = records(ATTRIBUTES, &output)?.collect();
            let (answers, rest) = fields.as_chunks::<6>();
            if answers.len() != batch.len() || !rest.is_empty() {
                return Err(malformed(ATTRIBUTES, output.as_bstr()));
            }
            for ([path, merge, driver, same_path, filter, filter_name], asked) in answers.iter().zip(batch) {
                let expected: [&[u8]; 4] = [asked.as_slice(), b"merge", asked.as_slice(), b"filter"];
                if [*path, *merge, *same_path, *filter].map(|field| field.as_bytes()) != expected {
                    return Err(malformed(ATTRIBUTES, path));
                }
                // Git prints the states `set`, `unset` and `unspecified` like
                // names, so a program of that name counts as selected.
                selected.push(SelectedPrograms {
                    driver: Some((*driver).to_owned()),
                    uses_default_driver: *driver == "unspecified",
                    filter: Some((*filter_name).to_owned()),
                });
            }
        }
        Ok(selected)
    }
}

pub(super) fn is_attribute_file(path: &BStr) -> bool {
    path.rsplit_str("/").next() == Some(b".gitattributes")
}

fn malformed(operation: &'static str, record: &BStr) -> SniffError {
    let start: String = record.to_str_lossy().chars().take(200).collect();
    SniffError::git(operation, Error::other(format!("unexpected output from Git: {start:?}")))
}

/// NUL-terminated records, the last of which must be complete.
pub(super) fn records<'a>(operation: &'static str, output: &'a [u8]) -> Result<impl Iterator<Item = &'a BStr>> {
    let body = match output {
        [] => None,
        [body @ .., 0] => Some(body),
        _ => return Err(malformed(operation, output.as_bstr())),
    };
    Ok(body.into_iter().flat_map(|body| body.split(|byte| *byte == 0)).map(ByteSlice::as_bstr))
}

#[cfg(test)]
#[path = "attributes_tests.rs"]
mod tests;
