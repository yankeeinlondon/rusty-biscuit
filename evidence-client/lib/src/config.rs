//! Where and as whom the client reaches the bucket: the `EVIDENCE_R2_*`
//! variables of a protected writer, the `EVIDENCE_R2_READ_*` variables of a
//! read-only job, or a host's owner-restricted files under
//! `<home>/.rusty-biscuit/evidence-client/`: the read-only `config.json`, and
//! `writer.env`, which holds the writer variables of a host that stores its
//! own results.
//!
//! Nothing here reads the process environment or finds the home directory:
//! callers pass an environment lookup and a home. No ambient AWS credential
//! source is ever consulted, and no error or `Debug` output carries a
//! secret. See `evidence-client/docs/recording.md#configuration`.

use std::fmt;
use std::path::{Path, PathBuf};

use crate::canonical::{Json, Object, Problem};
use crate::contracts::{CONTROL_DOCUMENT_LIMIT, Document, Fields, one_of};
use crate::error::EvidenceError;
use crate::storage::r2::R2Settings;

/// The configuration file's directory, below the home directory.
pub const CONFIG_DIRECTORY: &str = ".rusty-biscuit/evidence-client";
pub const CONFIG_FILE: &str = "config.json";
/// The host's writer key: the [`WRITER_VARIABLES`] as `NAME=value` lines, the
/// format `operator provision apply` writes.
pub const WRITER_FILE: &str = "writer.env";

/// A protected writer's variables: endpoint, bucket, access key ID, secret.
pub const WRITER_VARIABLES: [&str; 4] = [
    "EVIDENCE_R2_ENDPOINT",
    "EVIDENCE_R2_BUCKET",
    "EVIDENCE_R2_ACCESS_KEY_ID",
    "EVIDENCE_R2_SECRET_ACCESS_KEY",
];

/// A read-only job's variables, in the same order.
pub const READER_VARIABLES: [&str; 4] = [
    "EVIDENCE_R2_READ_ENDPOINT",
    "EVIDENCE_R2_READ_BUCKET",
    "EVIDENCE_R2_READ_ACCESS_KEY_ID",
    "EVIDENCE_R2_READ_SECRET_ACCESS_KEY",
];

/// What the credential may do. The client refuses to write with a
/// read-only credential before any request is made.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    ReadWrite,
    ReadOnly,
}

impl Access {
    fn as_str(self) -> &'static str {
        match self {
            Self::ReadWrite => "read-write",
            Self::ReadOnly => "read-only",
        }
    }
}

/// Where a configuration came from, for diagnostics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigSource {
    WriterVariables,
    ReaderVariables,
    HostFile(PathBuf),
    /// The host's [`WRITER_FILE`].
    WriterFile(PathBuf),
}

/// A loaded configuration. `Debug` redacts the secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StorageConfig {
    pub settings: R2Settings,
    pub access: Access,
    pub source: ConfigSource,
}

/// `<home>/.rusty-biscuit/evidence-client/config.json`.
pub fn config_path(home: &Path) -> PathBuf {
    CONFIG_DIRECTORY.split('/').fold(home.to_path_buf(), |path, part| path.join(part)).join(CONFIG_FILE)
}

/// `<home>/.rusty-biscuit/evidence-client/writer.env`.
pub fn writer_path(home: &Path) -> PathBuf {
    config_path(home).with_file_name(WRITER_FILE)
}

/// The configuration to use: the writer variables when any is set, else
/// the read-only variables when any is set, else the host's `config.json`
/// under `home`, else its `writer.env`. `Ok(None)` when none of them exists.
///
/// # Errors
///
/// `InvalidInput` (naming the variable or file, never a value) for a
/// partial or invalid variable family, both families set at once, or a
/// host file that is invalid or not protected; `IncompatibleVersion` for a
/// file of another `schema_version`; `Unavailable` when the file cannot be
/// read.
pub fn load(
    env: impl Fn(&str) -> Option<String>,
    home: Option<&Path>,
) -> Result<Option<StorageConfig>, EvidenceError> {
    if let Some(config) = from_variables(env)? {
        return Ok(Some(config));
    }
    let Some(home) = home else { return Ok(None) };
    match from_file(&config_path(home))? {
        Some(config) => Ok(Some(config)),
        None => from_writer_file(&writer_path(home)),
    }
}

/// The configuration the variables name, or `None` when no variable of
/// either family is set.
///
/// # Errors
///
/// As [`load`], for the variables.
pub fn from_variables(env: impl Fn(&str) -> Option<String>) -> Result<Option<StorageConfig>, EvidenceError> {
    let writer = family(&env, &WRITER_VARIABLES)?;
    let reader = family(&env, &READER_VARIABLES)?;
    let (values, access, source) = match (writer, reader) {
        (Some(_), Some(_)) => {
            return Err(EvidenceError::InvalidInput(
                "both EVIDENCE_R2_* and EVIDENCE_R2_READ_* are set; a job holds one credential".to_owned(),
            ));
        }
        (Some(values), None) => (values, Access::ReadWrite, ConfigSource::WriterVariables),
        (None, Some(values)) => (values, Access::ReadOnly, ConfigSource::ReaderVariables),
        (None, None) => return Ok(None),
    };
    let [endpoint, bucket, access_key_id, secret_access_key] = values;
    Ok(Some(StorageConfig {
        settings: R2Settings { endpoint, bucket, access_key_id, secret_access_key },
        access,
        source,
    }))
}

/// Load a protected writer's credential, requiring the writer variable family.
///
/// # Errors
///
/// Refuses missing, conflicting, partial, and read-only credentials.
pub fn writer(env: impl Fn(&str) -> Option<String>) -> Result<StorageConfig, EvidenceError> {
    from_variables(env)?.filter(|config| config.access == Access::ReadWrite).ok_or_else(|| {
        EvidenceError::InvalidInput("a protected write requires the EVIDENCE_R2_* writer credential".to_owned())
    })
}

/// The writer key of a host that stores its own lists and results: the writer
/// variables, else the host's `writer.env`. Protected operations use
/// [`writer`], which never reads a file.
///
/// # Errors
///
/// `InvalidInput` naming what is missing and how to add it when this host
/// holds no writer key, or when the read-only variables are set; otherwise as
/// [`load`].
pub fn direct_writer(env: impl Fn(&str) -> Option<String>, home: Option<&Path>) -> Result<StorageConfig, EvidenceError> {
    match from_variables(env)? {
        Some(config) if config.access == Access::ReadWrite => return Ok(config),
        Some(_) => {
            return Err(EvidenceError::InvalidInput(
                "the read-only Cloudflare R2 key is set (EVIDENCE_R2_READ_*), which cannot store anything; unset it and \
                 set EVIDENCE_R2_*"
                    .to_owned(),
            ));
        }
        None => {}
    }
    let path = home.map(writer_path);
    if let Some(config) = path.as_deref().map(from_writer_file).transpose()?.flatten() {
        return Ok(config);
    }
    let file = path.map_or_else(|| format!("~/{CONFIG_DIRECTORY}/{WRITER_FILE}"), |path| path.display().to_string());
    Err(EvidenceError::InvalidInput(format!(
        "this machine has no Cloudflare R2 writer key: {file} does not exist and EVIDENCE_R2_* is unset. Copy \
         {CONFIG_DIRECTORY}/operations/secrets/{WRITER_FILE} from the home directory of the machine that ran \
         `evidence-client operator provision apply` to {file}, readable by you alone"
    )))
}

/// The writer key in the protected file `path`, or `None` when it is absent.
fn from_writer_file(path: &Path) -> Result<Option<StorageConfig>, EvidenceError> {
    let Some(bytes) = protected::read(path)? else { return Ok(None) };
    let refuse = |why: String| EvidenceError::InvalidInput(format!("{}: {why}", path.display()));
    let text = std::str::from_utf8(&bytes).map_err(|_| refuse("is not UTF-8".to_owned()))?;
    let mut values: [Option<String>; 4] = Default::default();
    for (number, line) in text.lines().enumerate() {
        if line.trim().is_empty() || line.starts_with('#') {
            continue;
        }
        let slot = line
            .split_once('=')
            .and_then(|(name, value)| Some((WRITER_VARIABLES.iter().position(|known| *known == name)?, value)));
        let Some((index, value)) = slot.filter(|(index, _)| values[*index].is_none()) else {
            return Err(refuse(format!("line {} is not one EVIDENCE_R2_* value, each given once", number + 1)));
        };
        values[index] = Some(value.to_owned());
    }
    let lookup = |name: &str| WRITER_VARIABLES.iter().position(|known| *known == name).and_then(|index| values[index].clone());
    let family = family(&lookup, &WRITER_VARIABLES).map_err(|error| match error {
        EvidenceError::InvalidInput(why) => refuse(why),
        other => other,
    })?;
    let [endpoint, bucket, access_key_id, secret_access_key] = family.ok_or_else(|| refuse("holds no EVIDENCE_R2_* values".to_owned()))?;
    Ok(Some(StorageConfig {
        settings: R2Settings { endpoint, bucket, access_key_id, secret_access_key },
        access: Access::ReadWrite,
        source: ConfigSource::WriterFile(path.to_path_buf()),
    }))
}

/// A value rule; the error names the rule, never the value.
type Check = fn(&str) -> Result<(), &'static str>;

/// One variable family: every member set and valid, or none set.
fn family(env: &impl Fn(&str) -> Option<String>, names: &[&str; 4]) -> Result<Option<[String; 4]>, EvidenceError> {
    let values = names.map(|name| env(name).filter(|value| !value.is_empty()));
    if values.iter().all(Option::is_none) {
        return Ok(None);
    }
    let checks: [Check; 4] = [check_endpoint, check_bucket, check_key, check_key];
    let mut found = Vec::with_capacity(4);
    for ((name, value), check) in names.iter().zip(values).zip(checks) {
        let Some(value) = value else {
            return Err(EvidenceError::InvalidInput(format!(
                "{name} is unset while other variables of its family are set"
            )));
        };
        check(&value).map_err(|rule| EvidenceError::InvalidInput(format!("{name} {rule}")))?;
        found.push(value);
    }
    Ok(found.try_into().ok())
}

fn check_endpoint(endpoint: &str) -> Result<(), &'static str> {
    const RULE: &str = "must be an https:// origin (a host and optional port, no path)";
    let Some(host) = endpoint.strip_prefix("https://") else {
        return Err(RULE);
    };
    let (name, port) = match host.split_once(':') {
        Some((name, port)) => (name, Some(port)),
        None => (host, None),
    };
    let name_ok = !name.is_empty()
        && name.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'-'));
    let port_ok = port.is_none_or(|port| port.bytes().all(|byte| byte.is_ascii_digit()) && port.parse::<u16>().is_ok());
    if name_ok && port_ok { Ok(()) } else { Err(RULE) }
}

fn check_bucket(bucket: &str) -> Result<(), &'static str> {
    let allowed = bucket.bytes().all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
    let edges = !bucket.starts_with('-') && !bucket.ends_with('-');
    if (3..=63).contains(&bucket.len()) && allowed && edges {
        Ok(())
    } else {
        Err("must be a bucket name: 3 to 63 lowercase letters, digits, and inner hyphens")
    }
}

fn check_key(key: &str) -> Result<(), &'static str> {
    if !key.is_empty() && key.bytes().all(|byte| (0x21..=0x7e).contains(&byte)) {
        Ok(())
    } else {
        Err("must be non-empty printable ASCII without spaces")
    }
}

/// The host configuration file (`evidence_client_config` version 1).
/// `Debug` redacts the secret, and a problem never quotes a key's value.
#[derive(Clone, PartialEq, Eq)]
pub struct HostConfig {
    pub access: Access,
    pub settings: R2Settings,
}

impl fmt::Debug for HostConfig {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("HostConfig")
            .field("access", &self.access)
            .field("settings", &self.settings)
            .finish()
    }
}

/// A string field checked by `check`, whose value no problem repeats.
fn checked(
    check: Check,
) -> impl Fn(&Json, &str) -> Result<String, Vec<Problem>> {
    move |value, pointer| {
        let refuse = |rule: &str| vec![Problem::new("invalid-field", pointer, format!("invalid-field: {pointer} {rule}"))];
        let Some(text) = value.as_str() else {
            return Err(refuse("must be a string"));
        };
        check(text).map_err(refuse)?;
        Ok(text.to_owned())
    }
}

impl Document for HostConfig {
    const KIND: &'static str = "evidence_client_config";
    const MAX_BYTES: usize = CONTROL_DOCUMENT_LIMIT;

    fn read(fields: &mut Fields<'_>) -> Option<Self> {
        let access = fields.required("access", one_of(&["read-write", "read-only"]));
        let endpoint = fields.required("endpoint", checked(check_endpoint));
        let bucket = fields.required("bucket", checked(check_bucket));
        let access_key_id = fields.required("access_key_id", checked(check_key));
        let secret_access_key = fields.required("secret_access_key", checked(check_key));
        Some(Self {
            access: if access? == "read-only" { Access::ReadOnly } else { Access::ReadWrite },
            settings: R2Settings {
                endpoint: endpoint?,
                bucket: bucket?,
                access_key_id: access_key_id?,
                secret_access_key: secret_access_key?,
            },
        })
    }

    fn body(&self) -> Object {
        let mut object = Object::new();
        object
            .insert("access", self.access.as_str())
            .insert("endpoint", Json::string(&self.settings.endpoint))
            .insert("bucket", Json::string(&self.settings.bucket))
            .insert("access_key_id", Json::string(&self.settings.access_key_id))
            .insert("secret_access_key", Json::string(&self.settings.secret_access_key));
        object
    }
}

/// The host configuration file at `path`, after checking it is protected;
/// `None` when no file is there.
///
/// Protected means: a regular file (never a symbolic link) owned by the
/// current user, and on Unix a mode with no group or other bits, never on a
/// WSL drvfs volume (which cannot enforce mode bits); on Windows a DACL
/// granting access to nobody but the owner, `SYSTEM`, and `Administrators`.
///
/// # Errors
///
/// As [`load`], for the file.
pub fn from_file(path: &Path) -> Result<Option<StorageConfig>, EvidenceError> {
    let Some(bytes) = protected::read(path)? else {
        return Ok(None);
    };
    let config = HostConfig::load(&bytes).map_err(|error| error.into_input_error(&path.display().to_string()))?;
    if config.access != Access::ReadOnly {
        return Err(EvidenceError::InvalidInput(format!("{}: /access must be read-only for a host file", path.display())));
    }
    Ok(Some(StorageConfig {
        settings: config.settings,
        access: config.access,
        source: ConfigSource::HostFile(path.to_path_buf()),
    }))
}

/// Create an owner-restricted directory for client state.
pub(crate) fn create_private_directory(path: &Path) -> Result<(), EvidenceError> {
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.create(path).map_err(|error| EvidenceError::Unavailable(format!("{}: {error}", path.display())))?;
    restrict_to_owner(path)
}

pub(crate) fn read_private(path: &Path) -> Result<Option<Vec<u8>>, EvidenceError> {
    protected::read(path)
}

/// Whether a private file exists at `path`: `Ok(false)` when nothing is
/// there, `Ok(true)` when it passes [`from_file`]'s protection rules (any
/// size), and the same refusal as [`from_file`] otherwise. Operator
/// secret files and the operations journal are held to these rules.
///
/// # Errors
///
/// `InvalidInput` for a file that is not protected; `Unavailable` when it
/// cannot be inspected.
pub(crate) fn check_private(path: &Path) -> Result<bool, EvidenceError> {
    protected::check(path)
}

/// Makes the file this client just created at `path` private before
/// anything is written to it. On Unix the creation mode (0600) already is;
/// on Windows the file gets a protected DACL granting only the current
/// user, `SYSTEM`, and `Administrators`, instead of whatever its directory
/// passes down, and the current user as its owner, so it passes
/// [`check_private`] even where Windows makes `Administrators` the default
/// owner of new files (an elevated process).
///
/// # Errors
///
/// `Unavailable` when the access list or the owner cannot be set.
pub(crate) fn restrict_to_owner(path: &Path) -> Result<(), EvidenceError> {
    protected::restrict(path)
}

/// Whether `path` (absolute, symbolic links resolved) lies on a WSL drvfs
/// mount of a Windows drive, by the Linux `mountinfo` table `mountinfo`:
/// the longest mount point containing `path` has type `drvfs`, or `9p`
/// with the superblock option `aname=drvfs`.
///
/// # Errors
///
/// `Unavailable` for a malformed mountinfo line: skipping it could hide the
/// mount the file is on.
pub fn is_on_drvfs(mountinfo: &[u8], path: &[u8]) -> Result<bool, EvidenceError> {
    let mut best: Option<(usize, bool)> = None;
    for (number, line) in mountinfo.split(|&byte| byte == b'\n').enumerate() {
        if line.is_empty() {
            continue;
        }
        let malformed = || EvidenceError::Unavailable(format!("mountinfo line {} is malformed", number + 1));
        let fields: Vec<&[u8]> = line.split(|&byte| byte == b' ').collect();
        let separator = fields.iter().skip(6).position(|field| *field == b"-").map(|at| at + 6).ok_or_else(malformed)?;
        let (Some(point), Some(kind), Some(options)) =
            (fields.get(4), fields.get(separator + 1), fields.get(separator + 3))
        else {
            return Err(malformed());
        };
        let point = unescape(point);
        let contains = path == point.as_slice()
            || point == b"/"
            || (path.starts_with(&point) && path.get(point.len()) == Some(&b'/'));
        if !contains || best.is_some_and(|(length, _)| length > point.len()) {
            continue;
        }
        let drvfs = *kind == b"drvfs"
            || (*kind == b"9p" && options.split(|&byte| byte == b',' || byte == b';').any(|option| option == b"aname=drvfs"));
        best = Some((point.len(), drvfs));
    }
    Ok(best.is_some_and(|(_, drvfs)| drvfs))
}

/// mountinfo's `\ooo` octal escapes.
fn unescape(field: &[u8]) -> Vec<u8> {
    let mut decoded = Vec::with_capacity(field.len());
    let mut index = 0;
    while index < field.len() {
        let octal = (field[index] == b'\\')
            .then(|| field.get(index + 1..index + 4))
            .flatten()
            .filter(|digits| digits.iter().all(|digit| (b'0'..=b'7').contains(digit)))
            .and_then(|digits| u8::from_str_radix(std::str::from_utf8(digits).ok()?, 8).ok());
        match octal {
            Some(byte) => {
                decoded.push(byte);
                index += 4;
            }
            None => {
                decoded.push(field[index]);
                index += 1;
            }
        }
    }
    decoded
}

#[cfg(unix)]
mod protected {
    use std::fs::OpenOptions;
    use std::io::Read;
    use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
    use std::path::Path;

    use crate::contracts::CONTROL_DOCUMENT_LIMIT;
    use crate::error::EvidenceError;

    fn refuse(path: &Path, why: impl std::fmt::Display) -> EvidenceError {
        EvidenceError::InvalidInput(format!("{} {why}; the evidence configuration must be private", path.display()))
    }

    /// The file's bytes, read through one handle that was checked first, so
    /// nothing can be swapped in between the check and the read.
    pub(super) fn read(path: &Path) -> Result<Option<Vec<u8>>, EvidenceError> {
        let unavailable = |error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", path.display()));
        let Some((file, metadata)) = open(path)? else {
            return Ok(None);
        };
        if metadata.len() > CONTROL_DOCUMENT_LIMIT as u64 {
            return Err(refuse(path, "is larger than any configuration file"));
        }
        let mut bytes = Vec::with_capacity(usize::try_from(metadata.len()).unwrap_or(0));
        file.take(CONTROL_DOCUMENT_LIMIT as u64 + 1).read_to_end(&mut bytes).map_err(unavailable)?;
        Ok(Some(bytes))
    }

    pub(super) fn check(path: &Path) -> Result<bool, EvidenceError> {
        Ok(open(path)?.is_some())
    }

    pub(super) fn restrict(_: &Path) -> Result<(), EvidenceError> {
        Ok(())
    }

    /// The checked handle and its metadata; `None` when nothing is there.
    fn open(path: &Path) -> Result<Option<(std::fs::File, std::fs::Metadata)>, EvidenceError> {
        let unavailable = |error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", path.display()));
        let opened = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path);
        let file = match opened {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) if error.raw_os_error() == Some(libc::ELOOP) => {
                return Err(refuse(path, "is a symbolic link"));
            }
            Err(error) => return Err(unavailable(error)),
        };
        let metadata = file.metadata().map_err(unavailable)?;
        if !metadata.is_file() {
            return Err(refuse(path, "is not a regular file"));
        }
        // SAFETY: geteuid has no failure mode and touches no memory.
        let user = unsafe { libc::geteuid() };
        if metadata.uid() != user {
            return Err(refuse(path, format_args!("is owned by uid {}, not this user ({user})", metadata.uid())));
        }
        #[cfg(target_os = "linux")]
        if on_drvfs(path)? {
            return Err(refuse(path, "is on a WSL drvfs volume, which cannot enforce file modes"));
        }
        let mode = metadata.mode() & 0o777;
        if mode & 0o077 != 0 {
            return Err(refuse(path, format_args!("has mode {mode:04o}, which lets group or other users read it (chmod 600)")));
        }
        Ok(Some((file, metadata)))
    }

    #[cfg(target_os = "linux")]
    fn on_drvfs(path: &Path) -> Result<bool, EvidenceError> {
        use std::os::unix::ffi::OsStrExt;

        let unavailable = |error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", path.display()));
        // A private comparison against the mount table, which spells real
        // paths; nothing resolved here leaves this function.
        let real = std::fs::canonicalize(path).map_err(unavailable)?;
        let table = std::fs::read("/proc/self/mountinfo").map_err(unavailable)?;
        super::is_on_drvfs(&table, real.as_os_str().as_bytes())
    }
}

#[cfg(windows)]
mod protected {
    use std::path::Path;

    use crate::contracts::CONTROL_DOCUMENT_LIMIT;
    use crate::error::EvidenceError;

    /// `SYSTEM` and the built-in `Administrators` group: the principals a
    /// user-profile file inherits access for, which administer the host
    /// anyway.
    const SYSTEM_PRINCIPALS: [&str; 2] = ["S-1-5-18", "S-1-5-32-544"];

    fn refuse(path: &Path, why: impl std::fmt::Display) -> EvidenceError {
        EvidenceError::InvalidInput(format!("{} {why}; the evidence configuration must be private", path.display()))
    }

    pub(super) fn read(path: &Path) -> Result<Option<Vec<u8>>, EvidenceError> {
        let unavailable = |error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", path.display()));
        if !verify(path, true)? {
            return Ok(None);
        }
        std::fs::read(path).map(Some).map_err(unavailable)
    }

    pub(super) fn check(path: &Path) -> Result<bool, EvidenceError> {
        verify(path, false)
    }

    pub(super) fn restrict(path: &Path) -> Result<(), EvidenceError> {
        acl::restrict(path).map_err(|error| EvidenceError::Unavailable(format!("{}: {error}", path.display())))
    }

    /// Whether a protected file is at `path` (`false` when nothing is),
    /// refusing an unprotected one; `bounded` also refuses one larger than
    /// any configuration file.
    fn verify(path: &Path, bounded: bool) -> Result<bool, EvidenceError> {
        let unavailable = |error: std::io::Error| EvidenceError::Unavailable(format!("{}: {error}", path.display()));
        let metadata = match std::fs::symlink_metadata(path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(unavailable(error)),
        };
        if metadata.file_type().is_symlink() {
            return Err(refuse(path, "is a symbolic link"));
        }
        if !metadata.is_file() {
            return Err(refuse(path, "is not a regular file"));
        }
        if bounded && metadata.len() > CONTROL_DOCUMENT_LIMIT as u64 {
            return Err(refuse(path, "is larger than any configuration file"));
        }
        let user = acl::current_user_sid().map_err(unavailable)?;
        let security = acl::file_security(path).map_err(unavailable)?;
        if security.owner != user {
            return Err(refuse(path, format_args!("is owned by {}, not this user ({user})", security.owner)));
        }
        let Some(entries) = security.entries else {
            return Err(refuse(path, "has no access control list, which grants everyone access"));
        };
        for entry in entries {
            match entry {
                acl::Entry::Deny => {}
                acl::Entry::Allow(sid) if sid == user || SYSTEM_PRINCIPALS.contains(&sid.as_str()) => {}
                acl::Entry::Allow(sid) => {
                    return Err(refuse(path, format_args!("grants access to {sid}")));
                }
                acl::Entry::Other(kind) => {
                    return Err(refuse(path, format_args!("has an access entry of type {kind} this client cannot judge")));
                }
            }
        }
        Ok(true)
    }

    mod acl {
        use std::ffi::c_void;
        use std::io;
        use std::os::windows::ffi::OsStrExt;
        use std::path::Path;

        use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HLOCAL, LocalFree};
        use windows::Win32::Security::Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
            GetNamedSecurityInfoW, SDDL_REVISION_1, SE_FILE_OBJECT,
        };
        use windows::Win32::Security::{
            ACCESS_ALLOWED_ACE, ACE_HEADER, ACL, DACL_SECURITY_INFORMATION, GetAce,
            GetTokenInformation, OWNER_SECURITY_INFORMATION, PROTECTED_DACL_SECURITY_INFORMATION,
            PSECURITY_DESCRIPTOR, PSID, SetFileSecurityW, TOKEN_QUERY, TOKEN_USER, TokenUser,
        };
        use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
        use windows::core::{PCWSTR, PWSTR};

        const ACCESS_ALLOWED: u8 = 0;
        const ACCESS_DENIED: u8 = 1;
        /// An entry that only propagates to children and grants nothing here.
        const INHERIT_ONLY: u8 = 0x08;

        /// One access entry of a DACL that applies to the file itself.
        pub(super) enum Entry {
            Allow(String),
            Deny,
            Other(u8),
        }

        pub(super) struct Security {
            pub(super) owner: String,
            /// `None` for a null DACL.
            pub(super) entries: Option<Vec<Entry>>,
        }

        fn error(error: windows::core::Error) -> io::Error {
            io::Error::from_raw_os_error(error.code().0)
        }

        /// The `S-1-...` text of `sid`, valid while its owner is.
        unsafe fn sid_text(sid: PSID) -> io::Result<String> {
            let mut text = PWSTR::null();
            // SAFETY: the caller guarantees `sid` is a valid SID.
            unsafe { ConvertSidToStringSidW(sid, &raw mut text) }.map_err(error)?;
            // SAFETY: on success Win32 wrote a NUL-terminated UTF-16 string,
            // allocated with LocalAlloc, which is freed exactly once here.
            let rendered = unsafe { text.to_string() };
            let _ = unsafe { LocalFree(Some(HLOCAL(text.0.cast()))) };
            rendered.map_err(|_| io::Error::other("a SID could not be rendered"))
        }

        pub(super) fn current_user_sid() -> io::Result<String> {
            let mut token = HANDLE::default();
            // SAFETY: the pseudo-handle of this process needs no closing;
            // `token` is closed below on every path.
            unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &raw mut token) }.map_err(error)?;
            let mut needed = 0_u32;
            // SAFETY: a sizing call with no buffer; it fails by design.
            let _ = unsafe { GetTokenInformation(token, TokenUser, None, 0, &raw mut needed) };
            let mut buffer = vec![0_u8; needed as usize];
            // SAFETY: `buffer` holds `needed` bytes and outlives the call.
            let read = unsafe {
                GetTokenInformation(
                    token,
                    TokenUser,
                    Some(buffer.as_mut_ptr().cast::<c_void>()),
                    needed,
                    &raw mut needed,
                )
            };
            // SAFETY: `token` came from OpenProcessToken and is closed once.
            let _ = unsafe { CloseHandle(token) };
            read.map_err(error)?;
            // SAFETY: Win32 wrote a TOKEN_USER at the start of `buffer`; its
            // SID points into `buffer`, which lives until the end of this
            // function.
            let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
            unsafe { sid_text(user.User.Sid) }
        }

        /// Replaces the DACL of `path` with a protected one (nothing
        /// inherited) granting full access to the current user, `SYSTEM`,
        /// and `Administrators` only, and makes the current user its owner:
        /// an elevated process's new files default to `Administrators`
        /// ownership, which `verify` refuses.
        pub(super) fn restrict(path: &Path) -> io::Result<()> {
            let user = current_user_sid()?;
            let sddl: Vec<u16> =
                format!("O:{user}D:P(A;;FA;;;{user})(A;;FA;;;SY)(A;;FA;;;BA)").encode_utf16().chain(Some(0)).collect();
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            // SAFETY: `sddl` is NUL-terminated and outlives the call; on
            // success `descriptor` is a LocalAlloc'd descriptor freed below.
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    PCWSTR(sddl.as_ptr()),
                    SDDL_REVISION_1,
                    &raw mut descriptor,
                    None,
                )
            }
            .map_err(error)?;
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            // The DACL goes first: it grants the user WRITE_OWNER whatever
            // the inherited entries allowed. A process may always name its
            // own token user as owner, so the second call needs no privilege.
            let set = [DACL_SECURITY_INFORMATION | PROTECTED_DACL_SECURITY_INFORMATION, OWNER_SECURITY_INFORMATION]
                .into_iter()
                .try_for_each(|information| {
                    // SAFETY: `wide` is NUL-terminated and `descriptor` is
                    // valid until the LocalFree below.
                    unsafe { SetFileSecurityW(PCWSTR(wide.as_ptr()), information, descriptor) }.ok().map_err(error)
                });
            let _ = unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
            set
        }

        pub(super) fn file_security(path: &Path) -> io::Result<Security> {
            let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
            let mut owner = PSID::default();
            let mut dacl: *mut ACL = std::ptr::null_mut();
            let mut descriptor = PSECURITY_DESCRIPTOR::default();
            // SAFETY: `wide` is NUL-terminated and outlives the call; `owner`
            // and `dacl` point into `descriptor`, freed below.
            let status = unsafe {
                GetNamedSecurityInfoW(
                    PCWSTR(wide.as_ptr()),
                    SE_FILE_OBJECT,
                    OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION,
                    Some(&raw mut owner),
                    None,
                    Some(&raw mut dacl),
                    None,
                    &raw mut descriptor,
                )
            };
            if status != ERROR_SUCCESS {
                return Err(io::Error::from_raw_os_error(i32::try_from(status.0).unwrap_or(i32::MAX)));
            }
            // SAFETY: both point into `descriptor`, which is live until the
            // LocalFree at the end.
            let read = unsafe { read_security(owner, dacl) };
            let _ = unsafe { LocalFree(Some(HLOCAL(descriptor.0))) };
            read
        }

        /// # Safety
        ///
        /// `owner` and `dacl` (when non-null) must be valid.
        unsafe fn read_security(owner: PSID, dacl: *mut ACL) -> io::Result<Security> {
            let owner = unsafe { sid_text(owner) }?;
            if dacl.is_null() {
                return Ok(Security { owner, entries: None });
            }
            let count = unsafe { (*dacl).AceCount };
            let mut entries = Vec::with_capacity(usize::from(count));
            for index in 0..u32::from(count) {
                let mut ace: *mut c_void = std::ptr::null_mut();
                unsafe { GetAce(dacl, index, &raw mut ace) }.map_err(error)?;
                let header = unsafe { &*ace.cast::<ACE_HEADER>() };
                if header.AceFlags & INHERIT_ONLY != 0 {
                    continue;
                }
                entries.push(match header.AceType {
                    ACCESS_ALLOWED => {
                        let allowed = ace.cast::<ACCESS_ALLOWED_ACE>();
                        // The SID starts at `SidStart` and runs to the end of the ACE.
                        let sid = PSID(unsafe { &raw mut (*allowed).SidStart }.cast::<c_void>());
                        Entry::Allow(unsafe { sid_text(sid) }?)
                    }
                    ACCESS_DENIED => Entry::Deny,
                    other => Entry::Other(other),
                });
            }
            Ok(Security { owner, entries: Some(entries) })
        }
    }
}

#[cfg(not(any(unix, windows)))]
mod protected {
    use std::path::Path;

    use crate::error::EvidenceError;

    pub(super) fn read(path: &Path) -> Result<Option<Vec<u8>>, EvidenceError> {
        check(path).map(|_| None)
    }

    pub(super) fn restrict(_: &Path) -> Result<(), EvidenceError> {
        Ok(())
    }

    pub(super) fn check(path: &Path) -> Result<bool, EvidenceError> {
        Err(EvidenceError::InvalidInput(format!(
            "{}: this platform cannot prove a configuration file private",
            path.display()
        )))
    }
}
