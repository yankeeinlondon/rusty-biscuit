//! Changes to the configuration file.
//!
//! An [`EditSnapshot`] is the file as it was when someone started to edit it.
//! Saving compares it with the file again, under a lock that all writers take,
//! so an edit never overwrites one it did not see. Comments, order, and
//! settings that a change does not mention stay as they are.
//!
//! A new password goes into a new private file. Replacing the configuration is
//! the single step that puts the change into effect: before it the old
//! configuration and password still belong together, and after it the new ones
//! do. The old password file is therefore kept until [`Obsolete::discard`].
//!
//! ```no_run
//! use observed_mqtt::config_edit::{Change, EditSnapshot};
//!
//! let snapshot = EditSnapshot::open("config.toml".as_ref())?;
//! let saved = snapshot.commit(&[Change::SetEnabled("venice".parse()?, false)])?;
//! println!("changed: {}", saved.file_changed);
//! // … once nothing uses the old settings any more:
//! saved.obsolete.discard()?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod document;
mod source;

use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};

use biscuit_hash::blake3_hash_bytes;
use sniff::filesystem::query::FileIdentity;

use crate::config::Config;
use crate::error::{ConfigError, Error, ErrorCode, OutputProblem, PathProblem, Violation};
use crate::locations::DefaultDirs;
use crate::model::ConfigBinding;
use crate::private_dir;
use crate::profile::{BrokerUrl, ClientId, ProfileId, Protocol, Subscription};
use crate::secret::Password;
use crate::secrets::{self, Secrets};
use document::{Document, NewSecret};
use source::Source;

/// What a new file starts with.
const EMPTY: &str = "version = 1\n";

/// One change to the brokers. Several can be saved together.
#[derive(Debug, Clone)]
pub enum Change {
    Add(NewProfile),
    Edit(ProfileId, ProfileEdit),
    SetEnabled(ProfileId, bool),
    Remove(ProfileId),
}

/// A broker to add. It starts enabled.
#[derive(Debug, Clone)]
pub struct NewProfile {
    pub id: ProfileId,
    pub url: BrokerUrl,
    pub protocol: Protocol,
    pub client_id: ClientId,
    pub login: Option<NewLogin>,
    /// Permission to send the login to `url` without encryption. Has no effect
    /// on an encrypted address.
    pub allow_plaintext: bool,
    /// As it is to be written. A relative path resolves beside the
    /// configuration, so make one that a user typed absolute.
    pub ca_file: Option<String>,
    pub subscriptions: Vec<Subscription>,
}

#[derive(Clone)]
pub struct NewLogin {
    pub username: String,
    /// `None` keeps the password of a user who is already configured, and
    /// otherwise sends the name alone.
    pub password: Option<Password>,
}

impl std::fmt::Debug for NewLogin {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("NewLogin(<redacted>)")
    }
}

/// Changes to an existing broker. The default changes nothing.
#[derive(Debug, Clone, Default)]
pub struct ProfileEdit {
    /// A different address withdraws the permission to send the login without
    /// encryption, unless `allow_plaintext` gives it again.
    pub url: Option<BrokerUrl>,
    pub protocol: Option<Protocol>,
    pub login: LoginEdit,
    pub allow_plaintext: Option<bool>,
    /// See [`NewProfile::ca_file`].
    pub ca_file: Option<String>,
    /// Replaces the whole list.
    pub subscriptions: Option<Vec<Subscription>>,
}

#[derive(Debug, Clone, Default)]
pub enum LoginEdit {
    #[default]
    Keep,
    /// Also withdraws the permission to send a login without encryption.
    Clear,
    Set(NewLogin),
}

/// The configuration as it was when editing started.
#[derive(Debug, Clone)]
pub struct EditSnapshot {
    /// Absolute, but with its links.
    path: PathBuf,
    source: Source,
    config: Option<Config>,
    defaults: DefaultDirs,
}

impl EditSnapshot {
    /// Read the configuration at `path` in order to change it. It need not
    /// exist. A relative path resolves from the launch directory.
    ///
    /// ## Errors
    ///
    /// `mqtt.config.invalid` when the file cannot be read or is not valid, and
    /// `mqtt.path.unsafe` when it cannot be replaced safely, for example because
    /// it is read-only or other users can write to its directory.
    pub fn open(path: &Path) -> Result<Self, Error> {
        let snapshot = Self::read(path)?;
        snapshot.source.check_editable()?;
        Ok(snapshot)
    }

    /// Read the configuration, whether or not it can be changed.
    fn read(path: &Path) -> Result<Self, Error> {
        Self::read_with(path, &DefaultDirs::standard())
    }

    /// See [`Config::load_with`].
    pub(crate) fn read_with(path: &Path, defaults: &DefaultDirs) -> Result<Self, Error> {
        let path = std::path::absolute(path).map_err(|_| Error::path(path, PathProblem::Unusable))?;
        let source = Source::observe(&path)?;
        let config = source.contents.as_ref().map(|found| Config::from_bytes(&path, &found.bytes, defaults));
        Ok(Self { config: config.transpose()?, path, source, defaults: defaults.clone() })
    }

    /// `None` when there is no file yet.
    #[must_use]
    pub fn config(&self) -> Option<&Config> {
        self.config.as_ref()
    }

    /// The contents of the file.
    #[must_use]
    pub fn bytes(&self) -> Option<&[u8]> {
        self.source.contents.as_ref().map(|found| &found.bytes[..])
    }

    /// The configuration file with every link resolved.
    #[must_use]
    pub fn target(&self) -> &Path {
        &self.source.target
    }

    /// The directory that relative paths in the file resolve from, with every
    /// link resolved.
    #[must_use]
    pub fn base(&self) -> &Path {
        &self.source.base
    }

    /// Stands for [`target`](Self::target) and [`base`](Self::base). Replacing
    /// the file does not change it.
    #[must_use]
    pub fn binding(&self) -> ConfigBinding {
        bind(&self.source)
    }

    /// Confirm that the configuration would be valid with `changes`, as far as
    /// that can be told before they are saved. Writes nothing.
    ///
    /// ## Errors
    ///
    /// Those that [`commit`](Self::commit) would report about the changes or
    /// the files they name.
    pub fn check(&self, changes: &[Change]) -> Result<(), Error> {
        let bytes = apply(&self.path, &self.source, changes)?.text().into_bytes();
        let candidate = Config::from_bytes(&self.path, &bytes, &self.defaults);
        let mut candidate = candidate.map_err(ConfigError::without_location)?;
        // The files of new passwords do not exist yet.
        for change in changes {
            let (id, login) = match change {
                Change::Add(NewProfile { id, login: Some(login), .. })
                | Change::Edit(id, ProfileEdit { login: LoginEdit::Set(login), .. }) => (id, login),
                _ => continue,
            };
            let profile = candidate.profiles.iter_mut().find(|profile| profile.id == *id);
            if let Some(saved) = profile.and_then(|profile| profile.login.as_mut())
                && login.password.is_some()
            {
                saved.password_file = None;
            }
        }
        Ok(candidate.check_files()?)
    }

    /// Save `changes` together, or none of them.
    ///
    /// ## Errors
    ///
    /// Nothing was saved. `mqtt.config.stale_edit` means that the file changed
    /// after this snapshot was taken.
    pub fn commit(self, changes: &[Change]) -> Result<Saved, Error> {
        self.lock()?.commit(changes)
    }

    /// Lock the configuration and confirm that it is still as it was.
    pub fn lock(self) -> Result<LockedConfig, Error> {
        let confirm = || if Source::observe(&self.path)? == self.source { Ok(()) } else { Err(stale()) };
        // Otherwise a file that is gone would count as one that is unusable.
        confirm()?;
        if self.source.contents.is_none() {
            let directory = self.source.directory();
            let unwritten = |error: io::Error| Error::output(directory, OutputProblem::from(&error));
            private_dir::create(directory).map_err(unwritten)?;
        }
        self.source.check_editable()?;
        let lock = self.source.lock()?;
        confirm()?;
        Ok(LockedConfig { snapshot: self, _lock: Some(lock) })
    }
}

/// What [`EditSnapshot::binding`] gives for the configuration at `path`, which
/// need not be valid or exist.
pub fn binding_of(path: &Path) -> Result<ConfigBinding, Error> {
    let path = std::path::absolute(path).map_err(|_| Error::path(path, PathProblem::Unusable))?;
    Ok(bind(&Source::observe(&path)?))
}

fn bind(source: &Source) -> ConfigBinding {
    // The lengths keep two pairs apart whose joined text is equal.
    let mut bytes = Vec::new();
    for path in [&source.target, &source.base] {
        let path = path.as_os_str().as_encoded_bytes();
        bytes.extend((path.len() as u64).to_le_bytes());
        bytes.extend(path);
    }
    ConfigBinding::from_digest(blake3_hash_bytes(&bytes))
}

fn stale() -> Error {
    let message = "the configuration changed since it was read; start the edit again";
    Error::new(ErrorCode::ConfigStaleEdit, message)
}

/// The configuration while no other cooperating program can change it.
#[derive(Debug)]
pub struct LockedConfig {
    snapshot: EditSnapshot,
    /// `None` where this program cannot write, and so no other can either.
    _lock: Option<File>,
}

impl LockedConfig {
    /// Lock the configuration at `path` and read it as it is now.
    ///
    /// A file or directory that is read-only is read without a lock.
    pub fn read(path: &Path) -> Result<Self, Error> {
        Self::read_with(path, &DefaultDirs::standard())
    }

    /// See [`Config::load_with`].
    pub(crate) fn read_with(path: &Path, defaults: &DefaultDirs) -> Result<Self, Error> {
        let path = std::path::absolute(path).map_err(|_| Error::path(path, PathProblem::Unusable))?;
        let source = Source::observe(&path)?;
        if source.contents.is_none() {
            return Err(ConfigError::new(&path, None, None, Violation::NotFound).into());
        }
        let lock = match source.lock() {
            Ok(lock) => Some(lock),
            Err(error) if is_read_only(&error) => None,
            Err(error) => return Err(error),
        };
        Ok(Self { snapshot: EditSnapshot::read_with(&path, defaults)?, _lock: lock })
    }

    #[must_use]
    pub fn snapshot(&self) -> &EditSnapshot {
        &self.snapshot
    }

    /// Like [`EditSnapshot::commit`]. The lock is kept.
    pub fn commit(&mut self, changes: &[Change]) -> Result<Saved, Error> {
        self.commit_with(changes, &|_| Ok(()))
    }

    fn commit_with(
        &mut self,
        changes: &[Change],
        reach: &dyn Fn(Step) -> io::Result<()>,
    ) -> Result<Saved, Error> {
        let EditSnapshot { path, source, config, defaults } = &mut self.snapshot;
        source.check_editable()?;
        let interrupted = |error: io::Error| Error::output(path, OutputProblem::from(&error));

        let document = apply(path, source, changes)?;
        let bytes = document.text().into_bytes();
        // Its lines are in no file yet, so a location would only mislead.
        let candidate = Config::from_bytes(path, &bytes, defaults).map_err(ConfigError::without_location)?;
        if config.as_ref() == Some(&candidate) {
            let obsolete = Obsolete { path: path.clone(), names: Vec::new() };
            return Ok(Saved { config: candidate, file_changed: false, durable: true, obsolete });
        }

        let secrets = NewSecrets::write(&source.base, &document.secrets)?;
        candidate.check_files()?;
        reach(Step::Checked).map_err(interrupted)?;
        let staged = source.stage(&bytes)?;
        reach(Step::Staged).map_err(interrupted)?;
        source.install(staged, bytes)?;
        secrets.keep();

        let durable = reach(Step::Installed).and_then(|()| source::sync_directory(source.directory()));
        let before = config.replace(candidate.clone());
        let names = before.iter().flat_map(Config::password_files);
        let names = names.filter_map(|file| secrets::managed_name(&source.base, file));
        let still_used: Vec<&Path> = candidate.password_files().collect();
        let names = names.filter(|name| !still_used.iter().any(|file| file.ends_with(name))).collect();
        let obsolete = Obsolete { path: path.clone(), names };
        Ok(Saved { config: candidate, file_changed: true, durable: durable.is_ok(), obsolete })
    }
}

/// The configuration with `changes`, which need not be valid.
fn apply(path: &Path, source: &Source, changes: &[Change]) -> Result<Document, Error> {
    let old = source.contents.as_ref().map_or(EMPTY.as_bytes(), |found| &found.bytes);
    let syntax = || Error::from(ConfigError::new(path, None, None, Violation::Syntax));
    let text = std::str::from_utf8(old).map_err(|_| syntax())?;
    // The parser drops it, and it means nothing.
    let mut document = Document::parse(text.trim_start_matches('\u{feff}')).ok_or_else(syntax)?;
    for change in changes {
        document.apply(change)?;
    }
    Ok(document)
}

fn is_read_only(error: &Error) -> bool {
    use crate::error::ErrorDetail;
    matches!(error.detail(), Some(ErrorDetail::Path { problem: PathProblem::ReadOnly, .. }))
}

/// Points in a save at which a test can make it fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The passwords are written and everything is valid.
    Checked,
    /// The new configuration is written, under another name.
    Staged,
    /// The new configuration is in place.
    Installed,
}

/// A saved change.
#[derive(Debug)]
pub struct Saved {
    /// The configuration as it is now.
    pub config: Config,
    /// False when the changes were already in effect.
    pub file_changed: bool,
    /// False when the operating system did not confirm that the change survives
    /// a power failure. It is saved nevertheless.
    pub durable: bool,
    pub obsolete: Obsolete,
}

/// Password files that setup made and that a saved change no longer uses.
/// Dropping this keeps them.
#[derive(Debug)]
#[must_use = "the old password files stay until they are discarded"]
pub struct Obsolete {
    path: PathBuf,
    names: Vec<String>,
}

impl Obsolete {
    /// Delete the files. Call this only when nothing uses the previous settings
    /// any more. A file that the configuration names again by now is kept.
    ///
    /// Returns how many files are gone.
    ///
    /// ## Errors
    ///
    /// When the configuration cannot be read again, and so nobody knows what it
    /// uses. Nothing was deleted.
    pub fn discard(self) -> Result<usize, Error> {
        if self.names.is_empty() {
            return Ok(0);
        }
        let locked = LockedConfig::read(&self.path)?;
        let snapshot = locked.snapshot();
        let mut used = Vec::new();
        for file in snapshot.config().into_iter().flat_map(Config::password_files) {
            match FileIdentity::of_path(file, true) {
                Ok(identity) => used.push(identity),
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(_) => return Err(Error::path(snapshot.base(), PathProblem::Unusable)),
            }
        }
        let secrets = Secrets::open(snapshot.base())?;
        Ok(self.names.iter().filter(|name| secrets.remove_unused(name, &used)).count())
    }
}

/// Password files of a change that is not saved yet. Dropping this deletes
/// them.
struct NewSecrets<'a> {
    directory: Option<Secrets>,
    written: Vec<&'a str>,
}

impl<'a> NewSecrets<'a> {
    fn write(base: &Path, secrets: &'a [NewSecret]) -> Result<Self, Error> {
        let mut written = Self { directory: None, written: Vec::new() };
        if secrets.is_empty() {
            return Ok(written);
        }
        let directory = written.directory.insert(Secrets::create(base)?);
        for secret in secrets {
            directory.add(&secret.name, secret.password.bytes())?;
            written.written.push(&secret.name);
        }
        let synced = directory.sync().and_then(|()| source::sync_directory(base));
        synced.map_err(|error| Error::output(base, OutputProblem::from(&error)))?;
        Ok(written)
    }

    fn keep(mut self) {
        self.written.clear();
    }
}

impl Drop for NewSecrets<'_> {
    fn drop(&mut self) {
        if let Some(directory) = &self.directory {
            for name in &self.written {
                let _ = directory.remove(name);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../tests/common/private_temp.rs"]
mod private_temp;

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use super::private_temp::private_temp;

    const BEFORE: &str = "version = 1

[[profiles]]
id = \"venice\"
url = \"mqtts://venice.example.com:8883\"
protocol = \"5\"
client_id = \"c\"
username = \"historian\"
password_file = \"./secrets/mqtt-00000000000000000000000000000000\"
subscriptions = [{ filter = \"#\", qos = 1 }]
";

    fn new_password() -> Change {
        let password = Password::from_text("new").unwrap();
        let login = NewLogin { username: "historian".into(), password: Some(password) };
        let edit = ProfileEdit { login: LoginEdit::Set(login), ..ProfileEdit::default() };
        Change::Edit("venice".parse().unwrap(), edit)
    }

    /// A configuration whose password setup made.
    fn workspace() -> (tempfile::TempDir, PathBuf) {
        let directory = private_temp();
        let base = biscuit_file::canonicalize_simplified(directory.path()).unwrap();
        let secrets = Secrets::create(&base).unwrap();
        secrets.add("mqtt-00000000000000000000000000000000", b"old").unwrap();
        let path = directory.path().join("config.toml");
        let mut file = private_dir::create_file(&path).unwrap();
        io::Write::write_all(&mut file, BEFORE.as_bytes()).unwrap();
        (directory, path)
    }

    fn password(path: &Path) -> String {
        let config = Config::load(path).unwrap();
        config.check_files().unwrap();
        let login = config.profiles[0].login.clone().unwrap();
        login.read_password().unwrap().unwrap().expose().to_string()
    }

    fn names(directory: &Path) -> Vec<String> {
        let entries = fs::read_dir(directory).unwrap();
        let mut names: Vec<_> =
            entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    fn commit_failing_at(path: &Path, failure: Step) -> Result<Saved, Error> {
        let mut locked = EditSnapshot::open(path).unwrap().lock().unwrap();
        locked.commit_with(&[new_password()], &|step| {
            if step == failure { Err(io::ErrorKind::StorageFull.into()) } else { Ok(()) }
        })
    }

    #[test]
    fn a_failure_before_the_replacement_leaves_the_old_pair_and_nothing_else() {
        let (directory, path) = workspace();
        let secrets = directory.path().join("secrets");
        for step in [Step::Checked, Step::Staged] {
            let error = commit_failing_at(&path, step).unwrap_err();
            assert_eq!(error.code(), ErrorCode::OutputFailed, "{step:?}");
            assert_eq!(fs::read_to_string(&path).unwrap(), BEFORE);
            assert_eq!(password(&path), "old");
            assert_eq!(names(&secrets), [".gitignore", "mqtt-00000000000000000000000000000000"]);
            assert_eq!(names(directory.path()), ["config.toml", "config.toml.lock", "secrets"]);
        }
    }

    #[test]
    fn a_failure_after_the_replacement_is_reported_as_saved() {
        let (directory, path) = workspace();
        let saved = commit_failing_at(&path, Step::Installed).unwrap();
        assert!(saved.file_changed && !saved.durable);
        assert_eq!(password(&path), "new");
        // Until someone says that the change is in effect, both files stay.
        assert_eq!(names(&directory.path().join("secrets")).len(), 3);
        assert_eq!(saved.obsolete.discard().unwrap(), 1);
        assert_eq!(names(&directory.path().join("secrets")).len(), 2);
        assert_eq!(password(&path), "new");
    }

    #[test]
    fn a_file_that_appears_while_the_first_one_is_saved_is_not_overwritten() {
        let directory = private_temp();
        let path = directory.path().join("config.toml");
        let mut locked = EditSnapshot::open(&path).unwrap().lock().unwrap();
        let profile = NewProfile {
            id: "venice".parse().unwrap(),
            url: "mqtts://venice.example.com:8883".parse().unwrap(),
            protocol: Protocol::V5,
            client_id: "c".parse().unwrap(),
            login: None,
            allow_plaintext: false,
            ca_file: None,
            subscriptions: vec![Subscription { filter: "#".parse().unwrap(), qos: Default::default() }],
        };
        let error = locked.commit_with(&[Change::Add(profile)], &|step| match step {
            Step::Staged => fs::write(&path, "mine"),
            _ => Ok(()),
        });
        assert_eq!(error.unwrap_err().code(), ErrorCode::ConfigStaleEdit);
        assert_eq!(fs::read_to_string(&path).unwrap(), "mine");
        assert_eq!(names(directory.path()), ["config.toml", "config.toml.lock"]);
    }
}
