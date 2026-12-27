//! The daemon's configuration file.
//!
//! [`Config::load`] reads one TOML file and either returns a complete, valid
//! configuration or says which key broke which rule and where. It creates
//! nothing, connects to nothing, and reads no other file.
//! [`Config::check_files`] is the separate step that reads the credential files
//! the configuration names.

use std::collections::HashSet;
use std::fs::{self, File};
use std::hash::Hash;
use std::io::{self, Read};
use std::ops::Range;
use std::path::{Component, Path, PathBuf};

use rustls::RootCertStore;
use serde::Deserialize;
use sniff::filesystem::query::FileIdentity;
use toml::Spanned;
use zeroize::Zeroizing;

use crate::error::{ConfigError, Error, Location, PathProblem, Violation};
use crate::locations::DefaultDirs;
use crate::private_dir;
use crate::profile::{
    BrokerUrl, ClientId, ClientIdentity, Login, Profile, ProfileId, Protocol, Qos, Subscription,
    TlsFiles,
};
use crate::secret::{Password, Redacted, read_to_limit};
use crate::secrets;
use crate::strict::{join_path, reportable};
use crate::tls;
use crate::topic::{MAX_TOPIC_BYTES, TopicFilter};

/// The most brokers one configuration may have.
pub const MAX_PROFILES: usize = 16;

/// The largest configuration file that is read.
pub const MAX_CONFIG_BYTES: u64 = 1024 * 1024;

/// The largest password file that is read.
pub const MAX_PASSWORD_BYTES: u64 = 16 * 1024;

/// The largest certificate or key file that is read.
pub const MAX_CERTIFICATE_BYTES: u64 = 4 * 1024 * 1024;

/// The most a message's MQTT 5 properties may occupy once serialized.
pub const MAX_PROPERTIES_BYTES: u64 = 32 * 1024;

/// The highest value `limits.message_bytes` may have.
pub const MAX_MESSAGE_BYTES: u64 = 4 * 1024 * 1024;

const MIB: i64 = 1024 * 1024;
const TIB: i64 = 1024 * 1024 * MIB;

/// A valid configuration. Every path is absolute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    path: PathBuf,
    /// Applies again whenever the file is read again.
    defaults: DefaultDirs,
    pub data_dir: PathBuf,
    pub runtime_dir: PathBuf,
    pub storage: Storage,
    pub limits: Limits,
    pub profiles: Vec<Profile>,
}

/// See [`Config::password_warnings`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PasswordWarnings {
    /// Password files whose permissions let other users read them.
    pub shared: usize,
    /// Files that setup made in the `secrets` directory beside the
    /// configuration and that the configuration does not name.
    pub unused: usize,
}

/// How much history is kept and how it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Storage {
    pub retention_days: u32,
    /// Counts raw payload bytes only; the database file is larger.
    pub max_payload_bytes: u64,
    pub min_free_bytes: u64,
    pub batch_messages: u32,
    pub batch_ms: u32,
}

impl Default for Storage {
    fn default() -> Self {
        Self {
            retention_days: 30,
            max_payload_bytes: 10 * 1024 * MIB as u64,
            min_free_bytes: 512 * MIB as u64,
            batch_messages: 100,
            batch_ms: 50,
        }
    }
}

/// Bounds on one message and on one profile's queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub message_bytes: u64,
    pub queue_messages: u32,
    pub queue_bytes: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self { message_bytes: MIB as u64, queue_messages: 2048, queue_bytes: 32 * MIB as u64 }
    }
}

impl Config {
    /// Read and validate the configuration at `path`.
    ///
    /// Relative paths in the file resolve beside the file. A relative `path`
    /// itself resolves from the launch directory.
    pub fn load(path: &Path) -> Result<Self, ConfigError> {
        Self::load_with(path, &DefaultDirs::standard())
    }

    /// Like [`load`](Self::load), with other directories for a file that names
    /// none. A directory in the file still comes first.
    pub fn load_with(path: &Path, defaults: &DefaultDirs) -> Result<Self, ConfigError> {
        let refuse = |violation| ConfigError::new(path, None, None, violation);
        Self::from_bytes(path, &read_bounded(path, MAX_CONFIG_BYTES).map_err(refuse)?, defaults)
    }

    /// Validate `bytes` as the contents of the configuration at `path`, which
    /// is not read.
    pub(crate) fn from_bytes(
        path: &Path,
        bytes: &[u8],
        defaults: &DefaultDirs,
    ) -> Result<Self, ConfigError> {
        let text = std::str::from_utf8(bytes).map_err(|error| {
            let valid = String::from_utf8_lossy(&bytes[..error.valid_up_to()]);
            let location = Location::of(&valid, valid.len());
            ConfigError::new(path, None, Some(location), Violation::NotUtf8)
        })?;
        Self::parse(path, text, defaults)
    }

    fn parse(path: &Path, text: &str, defaults: &DefaultDirs) -> Result<Self, ConfigError> {
        let document = Document { path, text };
        let absolute = std::path::absolute(path)
            .map_err(|_| ConfigError::new(path, None, None, Violation::Unreadable))?;
        let base = absolute.parent().unwrap_or(&absolute);
        let raw = document.decode()?;

        if *raw.version.as_ref() != 1 {
            return Err(document.refuse("version", raw.version.span(), Violation::UnsupportedVersion));
        }
        let directory = |field, value: Option<&Spanned<String>>, default: &Option<PathBuf>| {
            let Some(value) = value else {
                let missing = || ConfigError::new(path, Some(String::from(field)), None, Violation::MissingField);
                return default.clone().ok_or_else(missing);
            };
            document.path(base, field, value)
        };
        let data_dir = directory("data_dir", raw.data_dir.as_ref(), &defaults.data_dir)?;
        let runtime_dir = directory("runtime_dir", raw.runtime_dir.as_ref(), &defaults.runtime_dir)?;
        if lexical(&data_dir) == lexical(&runtime_dir) {
            // The two defaults differ, so the file names at least one of them.
            let named = [("runtime_dir", &raw.runtime_dir), ("data_dir", &raw.data_dir)];
            let named = named.into_iter().find_map(|(field, value)| Some((field, value.as_ref()?.span())));
            let (field, span) = named.unwrap_or(("runtime_dir", 0..0));
            return Err(document.refuse(field, span, Violation::SameDirectory));
        }
        let limits = document.limits(raw.limits.as_ref())?;
        let storage = document.storage(raw.storage.as_ref(), limits)?;
        let profiles = document.profiles(base, &raw.profiles)?;
        let defaults = defaults.clone();
        Ok(Self { path: absolute, defaults, data_dir, runtime_dir, storage, limits, profiles })
    }

    /// The configuration file this was loaded from.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    #[cfg(feature = "engine")]
    pub(crate) fn defaults(&self) -> &DefaultDirs {
        &self.defaults
    }

    #[must_use]
    pub fn profile(&self, id: &ProfileId) -> Option<&Profile> {
        self.profiles.iter().find(|profile| profile.id == *id)
    }

    /// Confirm that every password, certificate, and key file can be read and is
    /// usable. Their contents are discarded.
    pub fn check_files(&self) -> Result<(), ConfigError> {
        for (index, profile) in self.profiles.iter().enumerate() {
            let refuse = |field, violation| self.refuse_file(index, field, violation);
            if let Some(login) = &profile.login {
                login.read_password().map_err(|violation| refuse("password_file", violation))?;
            }
            if profile.url.scheme().is_encrypted() {
                // Without a `ca_file` the platform's authorities apply, which
                // are not part of the configuration.
                tls::client_config(&profile.tls, RootCertStore::empty)
                    .map_err(|(field, violation)| refuse(field, violation))?;
            }
        }
        Ok(())
    }

    /// An unusable file that the profile at `index` names in `field`.
    pub(crate) fn refuse_file(&self, index: usize, field: &str, violation: Violation) -> ConfigError {
        ConfigError::new(&self.path, Some(format!("profiles[{index}].{field}")), None, violation)
    }

    /// Count what deserves attention about the password files, although it does
    /// not make the configuration unusable.
    #[must_use]
    pub fn password_warnings(&self) -> PasswordWarnings {
        let used: Vec<&Path> = self.password_files().collect();
        PasswordWarnings {
            shared: used.iter().filter(|file| private_dir::others_can_read(file)).count(),
            unused: secrets::unused(self.base(), &used),
        }
    }

    pub(crate) fn password_files(&self) -> impl Iterator<Item = &Path> {
        let logins = self.profiles.iter().filter_map(|profile| profile.login.as_ref());
        logins.filter_map(|login| login.password_file.as_deref())
    }

    /// The directory that relative paths in the file resolve from.
    pub(crate) fn base(&self) -> &Path {
        self.path.parent().unwrap_or(&self.path)
    }

    /// Create the data and runtime directories for this user alone, or confirm
    /// that the existing ones are private and are not one directory under two
    /// names.
    pub fn prepare_directories(&self) -> Result<(), Error> {
        private_dir::ensure(&self.data_dir)?;
        private_dir::ensure(&self.runtime_dir)?;
        let identity = |path: &Path| {
            FileIdentity::of_path(path, false).map_err(|_| Error::path(path, PathProblem::Unusable))
        };
        if identity(&self.data_dir)? == identity(&self.runtime_dir)? {
            let field = Some("runtime_dir".to_string());
            return Err(ConfigError::new(&self.path, field, None, Violation::SameDirectory).into());
        }
        Ok(())
    }
}

impl Login {
    /// Read the password file, dropping one final line ending and nothing
    /// else. `None` when the login has no password.
    pub fn read_password(&self) -> Result<Option<Redacted>, Violation> {
        let Some(path) = &self.password_file else {
            return Ok(None);
        };
        Ok(Some(Password::from_file(path)?.decoded()))
    }
}

/// Read a regular file of at most `max` bytes.
pub(crate) fn read_bounded(path: &Path, max: u64) -> Result<Vec<u8>, Violation> {
    let mut bytes = Vec::new();
    open_regular(path)?.take(max + 1).read_to_end(&mut bytes).map_err(|error| unreadable(&error))?;
    if bytes.len() as u64 > max { Err(Violation::FileTooLarge) } else { Ok(bytes) }
}

/// Like [`read_bounded`], in memory that is cleared after use.
pub(crate) fn read_secret(path: &Path, max: u64) -> Result<Zeroizing<Vec<u8>>, Violation> {
    let bytes = read_to_limit(open_regular(path)?, max).map_err(|error| unreadable(&error))?;
    bytes.ok_or(Violation::FileTooLarge)
}

fn open_regular(path: &Path) -> Result<File, Violation> {
    // Checked before opening: opening a FIFO blocks until something writes.
    if !fs::metadata(path).map_err(|error| unreadable(&error))?.is_file() {
        return Err(Violation::NotRegularFile);
    }
    File::open(path).map_err(|error| unreadable(&error))
}

fn unreadable(error: &io::Error) -> Violation {
    match error.kind() {
        io::ErrorKind::NotFound => Violation::NotFound,
        _ => Violation::Unreadable,
    }
}

/// `path` with `.` and `..` folded, for comparison only: a `..` after a
/// symlink means something else to the filesystem.
fn lexical(path: &Path) -> PathBuf {
    let mut folded = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                folded.pop();
            }
            other => folded.push(other),
        }
    }
    folded
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    version: Spanned<i64>,
    data_dir: Option<Spanned<String>>,
    runtime_dir: Option<Spanned<String>>,
    storage: Option<RawStorage>,
    limits: Option<RawLimits>,
    profiles: Spanned<Vec<RawProfile>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStorage {
    retention_days: Option<Spanned<i64>>,
    max_payload_bytes: Option<Spanned<i64>>,
    min_free_bytes: Option<Spanned<i64>>,
    batch_messages: Option<Spanned<i64>>,
    batch_ms: Option<Spanned<i64>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLimits {
    message_bytes: Option<Spanned<i64>>,
    queue_messages: Option<Spanned<i64>>,
    queue_bytes: Option<Spanned<i64>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawProfile {
    id: Spanned<ProfileId>,
    enabled: Option<bool>,
    url: Spanned<String>,
    protocol: Protocol,
    client_id: Spanned<ClientId>,
    username: Option<Spanned<String>>,
    password_file: Option<Spanned<String>>,
    allow_plaintext: Option<bool>,
    /// The address that `allow_plaintext` was given for. Setup writes it, so
    /// that consent does not carry over to another address.
    plaintext_url: Option<Spanned<String>>,
    ca_file: Option<Spanned<String>>,
    cert_file: Option<Spanned<String>>,
    key_file: Option<Spanned<String>>,
    subscriptions: Spanned<Vec<RawSubscription>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSubscription {
    filter: Spanned<TopicFilter>,
    qos: Qos,
}

/// The source text, for turning a byte span into a location.
struct Document<'a> {
    path: &'a Path,
    text: &'a str,
}

impl Document<'_> {
    fn refuse(&self, field: impl Into<String>, span: Range<usize>, violation: Violation) -> ConfigError {
        let location = Location::of(self.text, span.start);
        ConfigError::new(self.path, Some(field.into()), Some(location), violation)
    }

    fn decode(&self) -> Result<RawConfig, ConfigError> {
        let deserializer = toml::Deserializer::parse(self.text).map_err(|error| {
            let (violation, _) = Violation::from_serde(error.message());
            // The parser names no key, but a duplicate's span covers one.
            let key = error.span().and_then(|span| self.text.get(span));
            let key = key.filter(|_| violation == Violation::DuplicateKey);
            self.locate(key.map(str::to_string).and_then(reportable), &error, violation)
        })?;
        serde_path_to_error::deserialize(deserializer).map_err(|error| {
            let (violation, named) = Violation::from_serde(error.inner().message());
            let field = reportable(join_path("", error.path(), named));
            self.locate(field, error.inner(), violation)
        })
    }

    fn locate(&self, field: Option<String>, error: &toml::de::Error, violation: Violation) -> ConfigError {
        let location = error.span().map(|span| Location::of(self.text, span.start));
        ConfigError::new(self.path, field, location, violation)
    }

    fn path(&self, base: &Path, field: &str, value: &Spanned<String>) -> Result<PathBuf, ConfigError> {
        if value.as_ref().is_empty() {
            return Err(self.refuse(field, value.span(), Violation::Empty));
        }
        if value.as_ref().contains('\0') {
            return Err(self.refuse(field, value.span(), Violation::NulCharacter));
        }
        Ok(base.join(value.as_ref()))
    }

    fn number<T: TryFrom<i64>>(
        &self,
        field: &str,
        value: Option<&Spanned<i64>>,
        default: T,
        min: i64,
        max: i64,
    ) -> Result<T, ConfigError> {
        let Some(value) = value else { return Ok(default) };
        let in_range = Some(*value.as_ref()).filter(|number| (min..=max).contains(number));
        in_range
            .and_then(|number| T::try_from(number).ok())
            .ok_or_else(|| self.refuse(field, value.span(), Violation::OutOfRange { min, max }))
    }

    fn limits(&self, raw: Option<&RawLimits>) -> Result<Limits, ConfigError> {
        let defaults = Limits::default();
        let Some(raw) = raw else { return Ok(defaults) };
        let limits = Limits {
            message_bytes: self.number(
                "limits.message_bytes",
                raw.message_bytes.as_ref(),
                defaults.message_bytes,
                1,
                MAX_MESSAGE_BYTES as i64,
            )?,
            queue_messages: self.number(
                "limits.queue_messages",
                raw.queue_messages.as_ref(),
                defaults.queue_messages,
                1,
                8192,
            )?,
            queue_bytes: self.number(
                "limits.queue_bytes",
                raw.queue_bytes.as_ref(),
                defaults.queue_bytes,
                MIB,
                128 * MIB,
            )?,
        };
        let largest = limits.message_bytes + MAX_TOPIC_BYTES as u64 + MAX_PROPERTIES_BYTES;
        if limits.queue_bytes < largest {
            // Either key can be the one in the file; the default is never too
            // small for the default.
            let (field, value) = match (&raw.queue_bytes, &raw.message_bytes) {
                (Some(value), _) => ("limits.queue_bytes", value),
                (None, Some(value)) => ("limits.message_bytes", value),
                (None, None) => return Ok(limits),
            };
            return Err(self.refuse(field, value.span(), Violation::BudgetTooSmall));
        }
        Ok(limits)
    }

    fn storage(&self, raw: Option<&RawStorage>, limits: Limits) -> Result<Storage, ConfigError> {
        let defaults = Storage::default();
        let Some(raw) = raw else { return Ok(defaults) };
        let storage = Storage {
            retention_days: self.number(
                "storage.retention_days",
                raw.retention_days.as_ref(),
                defaults.retention_days,
                1,
                3650,
            )?,
            max_payload_bytes: self.number(
                "storage.max_payload_bytes",
                raw.max_payload_bytes.as_ref(),
                defaults.max_payload_bytes,
                MIB,
                TIB,
            )?,
            min_free_bytes: self.number(
                "storage.min_free_bytes",
                raw.min_free_bytes.as_ref(),
                defaults.min_free_bytes,
                MIB,
                TIB,
            )?,
            batch_messages: self.number(
                "storage.batch_messages",
                raw.batch_messages.as_ref(),
                defaults.batch_messages,
                1,
                500,
            )?,
            batch_ms: self.number(
                "storage.batch_ms",
                raw.batch_ms.as_ref(),
                defaults.batch_ms,
                1,
                1000,
            )?,
        };
        match &raw.max_payload_bytes {
            Some(value) if storage.max_payload_bytes < limits.message_bytes => {
                let field = "storage.max_payload_bytes";
                Err(self.refuse(field, value.span(), Violation::BudgetTooSmall))
            }
            _ => Ok(storage),
        }
    }

    fn count<T>(
        &self,
        field: &str,
        items: &Spanned<Vec<T>>,
        max: usize,
    ) -> Result<(), ConfigError> {
        self.count_from(1, field, items, max)
    }

    fn count_from<T>(
        &self,
        min: usize,
        field: &str,
        items: &Spanned<Vec<T>>,
        max: usize,
    ) -> Result<(), ConfigError> {
        if (min..=max).contains(&items.as_ref().len()) {
            return Ok(());
        }
        let violation = Violation::OutOfRange { min: min as i64, max: max as i64 };
        Err(self.refuse(field, items.span(), violation))
    }

    fn unique<'v, T: Hash + Eq>(
        &self,
        seen: &mut HashSet<&'v T>,
        field: String,
        value: &'v Spanned<T>,
    ) -> Result<(), ConfigError> {
        if seen.insert(value.as_ref()) {
            Ok(())
        } else {
            Err(self.refuse(field, value.span(), Violation::DuplicateValue))
        }
    }

    fn profiles(&self, base: &Path, raw: &Spanned<Vec<RawProfile>>) -> Result<Vec<Profile>, ConfigError> {
        self.count_from(0, "profiles", raw, MAX_PROFILES)?;
        let mut ids = HashSet::new();
        let mut client_ids = HashSet::new();
        let mut profiles = Vec::new();
        for (index, profile) in raw.as_ref().iter().enumerate() {
            let at = format!("profiles[{index}]");
            self.unique(&mut ids, format!("{at}.id"), &profile.id)?;
            self.unique(&mut client_ids, format!("{at}.client_id"), &profile.client_id)?;
            profiles.push(self.profile(base, &at, profile)?);
        }
        Ok(profiles)
    }

    fn profile(&self, base: &Path, at: &str, raw: &RawProfile) -> Result<Profile, ConfigError> {
        let url: BrokerUrl = raw
            .url
            .as_ref()
            .parse()
            .map_err(|violation| self.refuse(format!("{at}.url"), raw.url.span(), violation))?;
        let encrypted = url.scheme().is_encrypted();

        let file = |name: &str, value: &Option<Spanned<String>>| {
            value.as_ref().map(|value| self.path(base, &format!("{at}.{name}"), value)).transpose()
        };
        let tls_file = |name: &str, value: &Option<Spanned<String>>| match value {
            Some(value) if !encrypted => {
                Err(self.refuse(format!("{at}.{name}"), value.span(), Violation::NeedsTls))
            }
            value => file(name, value),
        };

        let ca = tls_file("ca_file", &raw.ca_file)?;
        let cert = tls_file("cert_file", &raw.cert_file)?;
        let key = tls_file("key_file", &raw.key_file)?;
        let unpaired = |name: &str, value: &Option<Spanned<String>>| {
            let span = value.as_ref().map_or(0..0, Spanned::span);
            self.refuse(format!("{at}.{name}"), span, Violation::ClientCertificatePair)
        };
        let client = match (cert, key) {
            (Some(cert), Some(key)) => Some(ClientIdentity { cert, key }),
            (Some(_), None) => return Err(unpaired("cert_file", &raw.cert_file)),
            (None, Some(_)) => return Err(unpaired("key_file", &raw.key_file)),
            (None, None) => None,
        };

        Ok(Profile {
            id: raw.id.as_ref().clone(),
            enabled: raw.enabled.unwrap_or(true),
            protocol: raw.protocol,
            client_id: raw.client_id.as_ref().clone(),
            login: self.login(base, at, raw, &url)?,
            allow_plaintext: raw.allow_plaintext.unwrap_or(false),
            tls: TlsFiles { ca, client },
            subscriptions: self.subscriptions(at, &raw.subscriptions)?,
            url,
        })
    }

    fn login(
        &self,
        base: &Path,
        at: &str,
        raw: &RawProfile,
        url: &BrokerUrl,
    ) -> Result<Option<Login>, ConfigError> {
        if let Some(value) = &raw.plaintext_url {
            let refuse = |violation| self.refuse(format!("{at}.plaintext_url"), value.span(), violation);
            let consented: BrokerUrl = value.as_ref().parse().map_err(refuse)?;
            if raw.allow_plaintext != Some(true) {
                return Err(refuse(Violation::NeedsPlaintextConsent));
            }
            if consented != *url {
                return Err(refuse(Violation::PlaintextAddress));
            }
        }
        let field = format!("{at}.password_file");
        let password_file = match &raw.password_file {
            Some(value) if raw.username.is_none() => {
                return Err(self.refuse(field, value.span(), Violation::NeedsUsername));
            }
            Some(value) => Some(self.path(base, &field, value)?),
            None => None,
        };
        let Some(username) = &raw.username else { return Ok(None) };
        let refuse = |violation| self.refuse(format!("{at}.username"), username.span(), violation);
        let name = username.as_ref();
        if name.is_empty() {
            return Err(refuse(Violation::Empty));
        }
        if name.contains('\0') {
            return Err(refuse(Violation::NulCharacter));
        }
        if name.len() > MAX_TOPIC_BYTES {
            return Err(refuse(Violation::OutOfRange { min: 1, max: MAX_TOPIC_BYTES as i64 }));
        }
        if !url.scheme().is_encrypted() && raw.allow_plaintext != Some(true) {
            return Err(refuse(Violation::PlaintextCredentials));
        }
        Ok(Some(Login { username: name.clone(), password_file }))
    }

    fn subscriptions(
        &self,
        at: &str,
        raw: &Spanned<Vec<RawSubscription>>,
    ) -> Result<Vec<Subscription>, ConfigError> {
        self.count(&format!("{at}.subscriptions"), raw, 128)?;
        let mut filters = HashSet::new();
        let mut subscriptions = Vec::new();
        for (index, subscription) in raw.as_ref().iter().enumerate() {
            let field = format!("{at}.subscriptions[{index}].filter");
            self.unique(&mut filters, field, &subscription.filter)?;
            subscriptions.push(Subscription {
                filter: subscription.filter.as_ref().clone(),
                qos: subscription.qos,
            });
        }
        Ok(subscriptions)
    }
}
