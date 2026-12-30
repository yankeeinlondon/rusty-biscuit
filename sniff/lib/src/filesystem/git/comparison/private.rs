//! The temporary repository a comparison's Git children work in.

use std::collections::HashSet;
use std::fs;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

use gix::ObjectId;
use gix::bstr::{BString, ByteSlice as _};

use super::settings::MergeSettings;
use super::snapshot::RepositorySnapshot;
use crate::filesystem::git::GitPath;
use crate::{Result, SniffError};

/// One comparison's private Git directory, work tree and home, deleted when
/// this value is dropped.
///
/// It starts with no template, configuration, hooks, attributes, index or
/// refs, and never gets an index. `HEAD` and `MERGE_HEAD` hold the two captured commits, so a merge can
/// name them and Git labels displaced files `~HEAD` and `~MERGE_HEAD`. What
/// the source repository contributes is written into it from captured values
/// before the first command runs; nothing here points back at the source.
///
/// Every Git child borrows this value until it is reaped and its output is
/// read, so the directories cannot be deleted under a running process.
#[derive(Debug)]
pub(crate) struct PrivateRepository {
    root: tempfile::TempDir,
}

impl PrivateRepository {
    /// `ours` is the merge's destination and `theirs` the incoming commit.
    pub(crate) fn create(ours: ObjectId, theirs: ObjectId) -> io::Result<Self> {
        let created = Self { root: tempfile::Builder::new().prefix("sniff-compare-").tempdir()? };
        for dir in [created.work_tree(), created.home(), created.temp(), created.hooks(), created.objects()] {
            fs::create_dir_all(dir)?;
        }
        fs::create_dir(created.git_dir().join("refs"))?;
        fs::write(created.empty_file(), "")?;
        fs::write(created.git_dir().join("HEAD"), format!("{ours}\n"))?;
        fs::write(created.git_dir().join("MERGE_HEAD"), format!("{theirs}\n"))?;
        Ok(created)
    }

    /// Installs the captured replacements, shallow boundary and grafts, so
    /// that every query here sees the source's history.
    pub(crate) fn write_history(&self, snapshot: &RepositorySnapshot) -> io::Result<()> {
        let replace = self.git_dir().join("refs").join("replace");
        fs::create_dir(&replace)?;
        for (original, replacement) in &snapshot.replacements {
            fs::write(replace.join(original.to_string()), format!("{replacement}\n"))?;
        }
        if let Some(shallow) = &snapshot.shallow {
            fs::write(self.shallow_file(), shallow)?;
        }
        fs::create_dir(self.git_dir().join("info"))?;
        if let Some(grafts) = &snapshot.grafts {
            fs::write(self.graft_file(), grafts)?;
        }
        Ok(())
    }

    /// Writes a configuration that holds nothing but `settings`, all of them
    /// data. A `merge.default` that names no built-in driver is left out: Git
    /// merges as text both without the setting and for a name nobody defines.
    pub(crate) fn write_settings(&self, settings: &MergeSettings) -> io::Result<()> {
        let builtin = |name: &BString| ["text", "binary", "union"].into_iter().find(|builtin| name == builtin);
        let merge = [
            ("default", settings.default_driver.as_ref().and_then(builtin).map(str::to_owned)),
            ("renames", settings.renames.map(|on| on.to_string())),
            ("renameLimit", settings.rename_limit.map(|limit| limit.to_string())),
            ("directoryRenames", settings.directory_renames.map(str::to_owned)),
            ("conflictStyle", settings.conflict_style.map(str::to_owned)),
        ];
        let mut config = String::from("[core]\n\trepositoryFormatVersion = 0\n\tbare = false\n");
        if let Some(on) = settings.ignore_case {
            config.push_str(&format!("\tignoreCase = {on}\n"));
        }
        config.push_str("[merge]\n");
        for (key, value) in merge {
            if let Some(value) = value {
                config.push_str(&format!("\t{key} = {value}\n"));
            }
        }
        fs::write(self.git_dir().join("config"), config)
    }

    /// Makes this Git directory stand in for the source's own: the complete
    /// captured configuration, commands included, and `info/attributes`.
    pub(crate) fn mirror_live(&self, snapshot: &RepositorySnapshot) -> io::Result<()> {
        let mut config = fs::File::create(self.git_dir().join("config"))?;
        for section in snapshot.config.sections() {
            // The captured configuration already holds what these include, and
            // their conditions would be judged against this directory.
            let name = section.header().name();
            if name.eq_ignore_ascii_case(b"include") || name.eq_ignore_ascii_case(b"includeIf") {
                continue;
            }
            section.write_to(&mut config)?;
            config.write_all(b"\n")?;
        }
        match fs::read(snapshot.common_dir.join("info").join("attributes")) {
            Ok(attributes) => fs::write(self.git_dir().join("info").join("attributes"), attributes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error),
        }
    }

    /// Creates `files` in the work tree, by repository path.
    ///
    /// ## Errors
    ///
    /// When this host cannot hold each file under exactly its own name: the
    /// path is unsafe, or the file system takes two of the names for one.
    pub(crate) fn write_work_files(&self, files: impl IntoIterator<Item = (BString, Vec<u8>)>) -> Result<()> {
        let mut directories = HashSet::new();
        for (path, content) in files {
            let refuse = |reason: &dyn std::fmt::Display| {
                SniffError::git("committed attributes", io::Error::other(format!("{path}: {reason}")))
            };
            let checked = GitPath::new(path.to_vec())?;
            if checked.components().any(is_git_metadata) {
                return Err(refuse(&"the path names Git's own directory"));
            }
            let native = checked.to_native_path()?;
            let mut directory = self.work_tree();
            for component in native.parent().into_iter().flat_map(Path::components) {
                directory.push(component);
                // Known by exact spelling, so an existing directory that is
                // not known was made under another one.
                if !directories.contains(&directory) {
                    fs::create_dir(&directory).map_err(|error| refuse(&error))?;
                    directories.insert(directory.clone());
                }
            }
            let mut file = fs::File::create_new(self.work_tree().join(&native)).map_err(|error| refuse(&error))?;
            file.write_all(&content).map_err(|error| refuse(&error))?;
        }
        Ok(())
    }

    pub(crate) fn git_dir(&self) -> PathBuf {
        self.root().join("git")
    }

    pub(crate) fn work_tree(&self) -> PathBuf {
        self.root().join("work")
    }

    /// Exists only when the source has a shallow boundary file.
    pub(crate) fn shallow_file(&self) -> PathBuf {
        self.git_dir().join("shallow")
    }

    /// Exists only when the source has a graft file.
    pub(crate) fn graft_file(&self) -> PathBuf {
        self.git_dir().join("info").join("grafts")
    }

    /// Where Git writes every object it makes.
    pub(crate) fn objects(&self) -> PathBuf {
        self.git_dir().join("objects")
    }

    pub(crate) fn hooks(&self) -> PathBuf {
        self.root().join("hooks")
    }

    pub(crate) fn home(&self) -> PathBuf {
        self.root().join("home")
    }

    pub(crate) fn temp(&self) -> PathBuf {
        self.root().join("tmp")
    }

    /// An empty file that stands in for user and system Git files.
    pub(crate) fn empty_file(&self) -> PathBuf {
        self.root().join("empty")
    }

    fn root(&self) -> &Path {
        self.root.path()
    }
}

/// Whether some file system takes `component` for `.git`: by case, or on
/// macOS by the code points HFS+ ignores in names. Windows' other spellings
/// are refused by [`GitPath::to_native_path`].
fn is_git_metadata(component: &[u8]) -> bool {
    let ignored = |ch: &char| {
        matches!(ch, '\u{200c}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{206a}'..='\u{206f}' | '\u{feff}')
    };
    let name: String = component.to_str_lossy().chars().filter(|ch| !ignored(ch)).collect();
    name.eq_ignore_ascii_case(".git")
}

#[cfg(test)]
#[path = "private_tests.rs"]
mod tests;
