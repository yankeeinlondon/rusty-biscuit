//! The typed error catalog.
//!
//! Every failure has a registered [`ErrorCode`] and, where one helps, a typed
//! [`ErrorDetail`]. Rejected input is described by a [`Violation`], which says
//! which rule the value broke and never repeats the value: a configuration or
//! a request can carry a password or a broker payload.

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize, Serializer};
use uuid::Uuid;

use crate::model::{RestartSetting, Seq, SetupResult};
use crate::profile::ProfileId;
use crate::topic::TopicFilter;

macro_rules! error_codes {
    ($($(#[$doc:meta])* $variant:ident => $code:literal, retryable: $retryable:literal;)+) => {
        /// A stable, registered error code.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum ErrorCode {
            $($(#[$doc])* #[serde(rename = $code)] $variant,)+
        }

        impl ErrorCode {
            pub const ALL: &'static [ErrorCode] = &[$(ErrorCode::$variant),+];

            #[must_use]
            pub const fn as_str(self) -> &'static str {
                match self { $(ErrorCode::$variant => $code),+ }
            }

            /// Whether repeating the identical request can succeed without
            /// anyone changing it.
            #[must_use]
            pub const fn retryable(self) -> bool {
                match self { $(ErrorCode::$variant => $retryable),+ }
            }
        }
    };
}

error_codes! {
    /// The configuration file cannot be used.
    ConfigInvalid => "mqtt.config.invalid", retryable: false;
    /// The configuration changed after it was read for editing. Nothing was
    /// saved.
    ConfigStaleEdit => "mqtt.config.stale_edit", retryable: false;
    /// The program that tries out a broker is missing, does not fit this
    /// version, or failed. It says nothing about the broker.
    ProbeFailed => "mqtt.setup.probe_failed", retryable: false;
    /// The broker that was tried refused the login, the connection, or a
    /// subscription. Nothing was saved.
    SetupBrokerRejected => "mqtt.setup.broker_rejected", retryable: false;
    /// A change of the brokers was saved, but is not known to be in effect.
    SetupApplyFailed => "mqtt.setup.apply_failed", retryable: false;
    /// The background service could not be installed, started, or stopped.
    ServiceFailed => "mqtt.service.failed", retryable: false;
    /// The user of an MCP host did not approve a change. Nothing was sent.
    ApprovalFailed => "mqtt.mcp.approval_failed", retryable: false;
    /// The profile ID is not configured and has no archived history.
    ProfileUnknown => "mqtt.profile.unknown", retryable: false;
    /// The request frame or one of its arguments breaks the contract.
    RequestInvalid => "mqtt.request.invalid", retryable: false;
    /// The caller was interrupted before it had a result. Not retryable: a
    /// change may have been made all the same.
    RequestCanceled => "mqtt.request.canceled", retryable: false;
    /// A concrete topic name or literal topic prefix is not valid.
    TopicInvalid => "mqtt.topic.invalid", retryable: false;
    /// An MQTT topic filter is not valid.
    FilterInvalid => "mqtt.filter.invalid", retryable: false;
    /// A size or count is outside its documented bounds.
    LimitExceeded => "mqtt.limit.exceeded", retryable: false;
    /// The cursor is malformed or belongs to a different query.
    CursorInvalid => "mqtt.cursor.invalid", retryable: false;
    /// Pruning removed records the cursor depends on; start the query again.
    CursorExpired => "mqtt.cursor.expired", retryable: false;
    /// The message was pruned or never existed.
    MessageUnavailable => "mqtt.message.unavailable", retryable: false;
    /// No accepted subscription covers the watched filter.
    WatchUncovered => "mqtt.watch.uncovered", retryable: false;
    /// No daemon answers at the endpoint.
    DaemonUnavailable => "mqtt.daemon.unavailable", retryable: true;
    /// The daemon is already serving as many requests as it allows.
    DaemonBusy => "mqtt.daemon.busy", retryable: true;
    /// The daemon and its caller speak different contract versions.
    DaemonIncompatible => "mqtt.daemon.incompatible", retryable: false;
    /// The daemon does not use the configuration that the caller means.
    DaemonConfigMismatch => "mqtt.daemon.config_mismatch", retryable: false;
    /// The configuration changes settings that are read only at startup.
    /// Nothing of it was applied.
    DaemonRestartRequired => "mqtt.daemon.restart_required", retryable: false;
    /// Another daemon serves the same runtime directory.
    EndpointOwned => "mqtt.endpoint.owned", retryable: true;
    /// A directory or socket the service needs is not private to this user, or
    /// cannot be used.
    PathUnsafe => "mqtt.path.unsafe", retryable: false;
    /// A file the caller asked for already exists. It is left as it was.
    OutputExists => "mqtt.output.exists", retryable: false;
    /// A file the caller asked for cannot be written. Nothing is left behind.
    OutputFailed => "mqtt.output.failed", retryable: false;
    /// The archive is temporarily locked or overloaded.
    StorageBusy => "mqtt.storage.busy", retryable: true;
    /// The archive cannot be read or written.
    StorageFailed => "mqtt.storage.failed", retryable: false;
    /// Free space is below the configured floor.
    StorageLowSpace => "mqtt.storage.low_space", retryable: true;
    /// The query ran out of time before it could make resumable progress.
    QueryTimeout => "mqtt.query.timeout", retryable: true;
    /// The broker cannot be reached, or the connection to it failed.
    BrokerUnavailable => "mqtt.broker.unavailable", retryable: true;
    /// The broker refused the operation.
    BrokerRejected => "mqtt.broker.rejected", retryable: false;
    /// A publish may or may not have reached the broker. Never retryable: a
    /// repeat could deliver the command twice.
    PublishUnknown => "mqtt.publish.unknown", retryable: false;
}

impl fmt::Display for ErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A registered notice attached to a successful result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WarningCode {
    /// Collection was interrupted during the requested window, so an absent
    /// record does not prove an absent message.
    #[serde(rename = "mqtt.coverage.gap")]
    CoverageGap,
    /// Retention has removed records from the requested window.
    #[serde(rename = "mqtt.coverage.pruned")]
    HistoryPruned,
    /// The first broker is set up. From now on every program of this user can
    /// publish to it, as far as the broker lets the login.
    #[serde(rename = "mqtt.setup.can_publish")]
    CanPublish,
}

macro_rules! violations {
    ($($(#[$doc:meta])* $variant:ident => $text:literal;)+) => {
        /// The rule a rejected value broke.
        ///
        /// The `Display` text of each variant is unique. [`Violation::recover`]
        /// depends on that: serde carries a custom error only as text, and
        /// this is how a typed rule survives a trip through a deserializer.
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(tag = "rule", rename_all = "snake_case")]
        pub enum Violation {
            /// The number lies outside an inclusive range.
            OutOfRange { min: i64, max: i64 },
            /// Two settings cannot be combined; `with` is the other field.
            Conflict { with: String },
            $($(#[$doc])* $variant,)+
        }

        impl Violation {
            const FIXED: &'static [Violation] = &[$(Violation::$variant),+];
        }

        impl fmt::Display for Violation {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    Violation::OutOfRange { min, max } => write!(f, "must be between {min} and {max}"),
                    Violation::Conflict { with } => write!(f, "cannot be combined with {with}"),
                    $(Violation::$variant => f.write_str($text),)+
                }
            }
        }
    };
}

violations! {
    NotFound => "the file does not exist";
    Unreadable => "the file cannot be read";
    NotRegularFile => "is not a regular file";
    FileTooLarge => "the file is larger than its size limit";
    NotUtf8 => "is not valid UTF-8";
    Syntax => "the document is malformed";
    DuplicateKey => "the key appears more than once";
    UnknownField => "is not a recognized field";
    MissingField => "is required";
    WrongType => "has the wrong type";
    UnknownVariant => "is not one of the accepted values";
    UnsupportedVersion => "is not a supported version";
    Empty => "must not be empty";
    DuplicateValue => "repeats a value that must be unique";
    ProfileId => "must be 1 to 32 characters: a lowercase letter, then lowercase letters, digits, `_`, or `-`";
    ClientId => "must be 1 to 128 bytes without a NUL character";
    NulCharacter => "must not contain a NUL character";
    UrlSyntax => "must be a broker URL such as mqtts://broker.example.com:8883";
    UrlScheme => "must use the mqtt, mqtts, ws, or wss scheme";
    UrlHost => "must name a DNS host or IP address";
    UrlPort => "must state a port from 1 to 65535";
    UrlUserinfo => "must not contain credentials; use username and password_file";
    UrlQueryOrFragment => "must not contain a query or fragment";
    UrlPath => "has a path this scheme does not allow";
    PlaintextCredentials => "would send credentials unencrypted; use mqtts or wss, or set allow_plaintext = true";
    NeedsPlaintextConsent => "requires allow_plaintext = true";
    PlaintextAddress => "differs from url; permission to send credentials unencrypted holds for one address only";
    NeedsUsername => "requires username";
    NeedsAbsolutePath => "must be an absolute path";
    NeedsTls => "requires an mqtts or wss url";
    Certificate => "holds no usable PEM certificate";
    PrivateKey => "holds no usable PEM private key for the certificate";
    ClientCertificatePair => "requires cert_file and key_file together";
    SameDirectory => "data_dir and runtime_dir must be different directories";
    BudgetTooSmall => "is too small to hold one maximum-size message";
    TopicEmpty => "a topic must not be empty";
    TopicTooLong => "a topic is limited to 65535 bytes";
    TopicNul => "a topic must not contain a NUL character";
    TopicWildcard => "a topic must not contain the wildcards + or #";
    FilterEmpty => "a filter must not be empty";
    FilterTooLong => "a filter is limited to 65535 bytes";
    FilterNul => "a filter must not contain a NUL character";
    FilterSingleLevel => "+ must occupy a whole filter level";
    FilterMultiLevel => "# must be the whole last filter level";
    FilterExtension => "shared and exclusive subscriptions are not supported";
    CursorSyntax => "is not a cursor this service issued";
    CursorScope => "belongs to a different query; repeat the options it was issued for";
    MessageId => "must be a message ID: a decimal string";
    Timestamp => "must be an RFC 3339 time with an offset";
    Duration => "must be a positive whole number followed by s, m, h, or d";
    TimeBound => "must be a duration such as 15m or an RFC 3339 time with an offset";
    TimeOrder => "must be later than since";
    NeedsHistoryScope => "requires scope history";
    Uuid => "must be a UUID";
    RequestIdUsed => "was used before; look up its receipt, or send a new request with a new ID";
    ConfigBinding => "must be a configuration identity this service issued";
    Base64 => "must be standard base64";
    PayloadChoice => "requires exactly one of payload or payload_b64";
    RetainedEmpty => "an empty retained publish deletes the retained message; use clear_retained";
    TopicConfirmation => "must repeat the exact topic";
}

impl std::error::Error for Violation {}

impl Violation {
    /// The error code for a request argument that broke this rule. In a
    /// configuration file every violation is `mqtt.config.invalid`.
    #[must_use]
    pub fn request_code(&self) -> ErrorCode {
        match self {
            Violation::OutOfRange { .. } => ErrorCode::LimitExceeded,
            Violation::TopicEmpty
            | Violation::TopicTooLong
            | Violation::TopicNul
            | Violation::TopicWildcard => ErrorCode::TopicInvalid,
            Violation::FilterEmpty
            | Violation::FilterTooLong
            | Violation::FilterNul
            | Violation::FilterSingleLevel
            | Violation::FilterMultiLevel
            | Violation::FilterExtension => ErrorCode::FilterInvalid,
            Violation::CursorSyntax | Violation::CursorScope => ErrorCode::CursorInvalid,
            _ => ErrorCode::RequestInvalid,
        }
    }

    /// The violation whose `Display` text is `message`.
    fn recover(message: &str) -> Option<Self> {
        if let Some(found) = Self::FIXED.iter().find(|violation| violation.to_string() == message) {
            return Some(found.clone());
        }
        let (min, max) = message.strip_prefix("must be between ")?.split_once(" and ")?;
        Some(Violation::OutOfRange { min: min.parse().ok()?, max: max.parse().ok()? })
    }

    /// Classify a deserializer's message, returning the rule and the field
    /// serde names in it.
    ///
    /// The message itself is discarded, because serde quotes the offending
    /// value (`invalid type: string "hunter2"`).
    pub(crate) fn from_serde(message: &str) -> (Self, Option<String>) {
        if let Some(violation) = Self::recover(message) {
            return (violation, None);
        }
        let quoted = || {
            let (_, rest) = message.split_once('`')?;
            Some(rest.split_once('`')?.0.to_string())
        };
        if message.starts_with("missing field") {
            (Violation::MissingField, quoted())
        } else if message.starts_with("unknown field") {
            (Violation::UnknownField, quoted())
        } else if message.starts_with("duplicate") {
            (Violation::DuplicateKey, quoted())
        } else if message.starts_with("unknown variant") {
            (Violation::UnknownVariant, None)
        } else if message.starts_with("invalid type")
            || message.starts_with("invalid value")
            || message.starts_with("invalid length")
        {
            (Violation::WrongType, None)
        } else if message.starts_with("UUID parsing failed") {
            (Violation::Uuid, None)
        } else {
            (Violation::Syntax, None)
        }
    }
}

/// What is wrong with the archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StorageProblem {
    /// Another process owns the data directory.
    Owned,
    /// The database stayed locked, or every reader stayed busy, for too long.
    Contended,
    /// The disk is full.
    Full,
    /// A newer version of this program wrote the archive.
    SchemaNewer,
    /// The file is not an archive this program made, or was altered.
    SchemaUnrecognized,
    /// Upgrading the archive failed. It is unchanged.
    MigrationFailed,
    /// The archive holds something that cannot be read back.
    Corrupt,
    /// Saving failed in a way that leaves it unknown whether the data was
    /// stored. Never repeat the write.
    OutcomeUnknown,
    /// Any other failure to read or write the archive.
    Unusable,
}

impl fmt::Display for StorageProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            StorageProblem::Owned => "another process owns the data directory",
            StorageProblem::Contended => "the archive is busy",
            StorageProblem::Full => "the disk is full",
            StorageProblem::SchemaNewer => "a newer version wrote the archive",
            StorageProblem::SchemaUnrecognized => "the archive was altered or made by another program",
            StorageProblem::MigrationFailed => "the archive could not be upgraded and is unchanged",
            StorageProblem::Corrupt => "the archive is damaged",
            StorageProblem::OutcomeUnknown => "saving failed and the data may or may not be stored",
            StorageProblem::Unusable => "the archive cannot be read or written",
        })
    }
}

/// Why a file, a directory, or a socket was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathProblem {
    /// A symlink can be pointed elsewhere after it was checked.
    Symlink,
    NotDirectory,
    /// It belongs to another user, or another user is serving it.
    ForeignOwner,
    /// Other users can read or change it.
    Shared,
    /// It is something else than a regular file.
    NotFile,
    /// A symlink names a file that does not exist.
    Dangling,
    /// The file has a second name, which replacing it would separate.
    HardLink,
    /// The file or its directory cannot be written, as in a container that
    /// mounts it.
    ReadOnly,
    /// Another program holds it.
    Locked,
    /// The `.gitignore` in the directory of passwords does not cover them.
    NotIgnored,
    /// Something that is not the service's socket has its name.
    Occupied,
    /// The operating system limits a socket's path to about 100 bytes.
    TooLong,
    /// Any other failure to create or read it.
    Unusable,
}

impl fmt::Display for PathProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            PathProblem::Symlink => "must not be a symlink",
            PathProblem::NotDirectory => "is not a directory",
            PathProblem::ForeignOwner => "belongs to another user",
            PathProblem::Shared => "can be used by other users; give access to its owner only",
            PathProblem::NotFile => "is not a regular file",
            PathProblem::Dangling => "is a symlink to a file that does not exist",
            PathProblem::HardLink => "has more than one name; remove the other hard links first",
            PathProblem::ReadOnly => "is read-only here; if it is mounted into a container, edit it on the host",
            PathProblem::Locked => "is being changed by another program; try again",
            PathProblem::NotIgnored => "needs a line with only `*`, so that passwords are never committed",
            PathProblem::Occupied => "is in the way and is not a socket",
            PathProblem::TooLong => "is too long for a socket; choose a shorter runtime directory",
            PathProblem::Unusable => "cannot be created or read",
        })
    }
}

/// Why a file the caller asked for was not written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputProblem {
    /// Something already has the name, even if only a broken symlink.
    Exists,
    /// The directory to write it in does not exist.
    NoDirectory,
    /// The operating system does not allow writing there.
    Denied,
    /// The disk is full, or a quota or file size limit is reached.
    Full,
    /// Any other failure to write it.
    Unusable,
}

impl fmt::Display for OutputProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            OutputProblem::Exists => "already exists and was not changed",
            OutputProblem::NoDirectory => "the directory to write it in does not exist",
            OutputProblem::Denied => "you are not allowed to write there",
            OutputProblem::Full => "there is no room left to write it",
            OutputProblem::Unusable => "cannot be written",
        })
    }
}

impl From<&io::Error> for OutputProblem {
    fn from(error: &io::Error) -> Self {
        match error.kind() {
            io::ErrorKind::AlreadyExists => OutputProblem::Exists,
            io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => OutputProblem::NoDirectory,
            io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
                OutputProblem::Denied
            }
            io::ErrorKind::StorageFull
            | io::ErrorKind::QuotaExceeded
            | io::ErrorKind::FileTooLarge => OutputProblem::Full,
            _ => OutputProblem::Unusable,
        }
    }
}

/// Why the program that tries out a broker gave no usable answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeProblem {
    /// There is no `mqttd` beside this program or in `PATH`.
    NotFound,
    /// It is another version, or not `mqttd` at all.
    Incompatible,
    /// The operating system did not start it.
    NotStarted,
    /// It did not answer in time and was stopped.
    Timeout,
    /// It ended with a failure.
    Failed,
    /// Its answer does not follow the protocol.
    Malformed,
    /// The request cannot be sent: it breaks the protocol or is too large.
    InvalidRequest,
}

impl fmt::Display for ProbeProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ProbeProblem::NotFound => "mqttd was not found beside this program or in PATH",
            ProbeProblem::Incompatible => "mqttd is not from the same version as this program",
            ProbeProblem::NotStarted => "mqttd could not be started",
            ProbeProblem::Timeout => "mqttd did not answer in time",
            ProbeProblem::Failed => "mqttd failed while trying the broker",
            ProbeProblem::Malformed => "mqttd gave an answer that cannot be used",
            ProbeProblem::InvalidRequest => "the settings cannot be given to mqttd",
        })
    }
}

/// Why the background service is not as it was asked to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ServiceProblem {
    /// The operating system manages no services for this user here.
    Unavailable,
    /// There is no service to start.
    NotInstalled,
    /// Something that `mqttd` did not install has the service's name.
    Foreign,
    /// The service is installed for another configuration file.
    OtherConfig,
    /// A daemon that is not the service already uses the configuration.
    AlreadyRunning,
    /// A path has a character that the service manager cannot be given.
    InvalidPath,
    /// The program that the service would run is not beside `mqttd`.
    ProgramMissing,
    /// The service manager reported a failure.
    Refused,
    /// The daemon did not answer in time after its start.
    NoAnswer,
    /// The daemon did not stop in time.
    StillRunning,
    /// Another program is changing the service.
    Busy,
    /// `mqttd` gave no usable answer about the service.
    HelperFailed,
}

impl fmt::Display for ServiceProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ServiceProblem::Unavailable => "this system has no service manager for your user",
            ServiceProblem::NotInstalled => "the service is not installed",
            ServiceProblem::Foreign => {
                "a service with this name exists that mqttd did not install, or that was edited; it was left alone"
            }
            ServiceProblem::OtherConfig => {
                "the service is installed for another configuration file; uninstall it first"
            }
            ServiceProblem::AlreadyRunning => {
                "mqttd already runs with this configuration, but not as the service; stop it first"
            }
            ServiceProblem::InvalidPath => {
                "a path has characters that the service manager does not accept"
            }
            ServiceProblem::ProgramMissing => "the program of the service was not found beside mqttd; install mqttd again",
            ServiceProblem::Refused => "the service manager reported a failure",
            ServiceProblem::NoAnswer => "the service was started, but did not answer in time",
            ServiceProblem::StillRunning => "the service did not stop in time",
            ServiceProblem::Busy => "another program is changing the service; try again",
            ServiceProblem::HelperFailed => "mqttd gave no usable answer about the service",
        })
    }
}

/// Why a change that an agent asked for was not approved.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApprovalProblem {
    /// The MCP host cannot show a form.
    Unsupported,
    /// The user said no.
    Declined,
    /// The user closed the form without an answer.
    Closed,
    /// Nobody answered in time.
    Timeout,
    /// The answer was neither yes nor no.
    Malformed,
    /// The MCP host could not ask.
    HostFailed,
    /// The agent withdrew the call.
    Canceled,
    /// The MCP host went away.
    Disconnected,
}

impl fmt::Display for ApprovalProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ApprovalProblem::Unsupported => "this MCP host cannot ask the user for approval",
            ApprovalProblem::Declined => "the user did not approve the change",
            ApprovalProblem::Closed => "the user closed the question without an answer",
            ApprovalProblem::Timeout => "nobody approved the change in time",
            ApprovalProblem::Malformed => "the answer to the question for approval cannot be used",
            ApprovalProblem::HostFailed => "the MCP host failed to ask the user for approval",
            ApprovalProblem::Canceled => "the call was canceled before the user approved it",
            ApprovalProblem::Disconnected => "the MCP host left before the user approved the change",
        })
    }
}

/// Why the daemon's configuration is not the one a caller means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigMismatch {
    /// The daemon was started with another file.
    OtherFile,
    /// The path that the daemon was started with leads to another file or
    /// directory now.
    PathMoved,
    /// The caller names another runtime directory than the configuration does.
    RuntimeDir,
}

impl fmt::Display for ConfigMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ConfigMismatch::OtherFile => "the service uses another configuration file",
            ConfigMismatch::PathMoved => {
                "the service's configuration path leads to another place since it started; restart the service"
            }
            ConfigMismatch::RuntimeDir => {
                "the runtime directory that was named is not the one of this configuration"
            }
        })
    }
}

/// Why a broker connection failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionProblem {
    /// The host has no address, or no route leads to it.
    Unreachable,
    /// Nothing accepts connections at the host and port.
    Refused,
    /// The broker did not answer in time.
    Timeout,
    /// The broker closed the connection without saying why. A broker does this
    /// to an MQTT 3.1.1 client when another one connects with its client ID.
    Closed,
    /// No trusted authority vouches for the broker's certificate.
    CertificateUntrusted,
    /// The certificate was issued for a different host name.
    CertificateName,
    /// Any other TLS failure, such as an expired or missing certificate.
    Tls,
    /// The server refused the WebSocket, usually because of a wrong path.
    WebsocketRejected,
    /// The broker did not follow the MQTT protocol.
    Protocol,
    /// The broker sent a message over a size limit, configured or fixed.
    Oversize,
    /// The broker never answered a subscription request.
    SubscribeTimeout,
    /// Messages arrived faster than they could be stored.
    Overload,
    /// The archive cannot be written, so nothing is being collected.
    Storage,
    /// The collector's host was suspended.
    Suspended,
}

impl fmt::Display for ConnectionProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            ConnectionProblem::Unreachable => "the broker's host cannot be reached",
            ConnectionProblem::Refused => "nothing is listening at the broker's address",
            ConnectionProblem::Timeout => "the broker did not answer in time",
            ConnectionProblem::Closed => "the broker closed the connection",
            ConnectionProblem::CertificateUntrusted => "the broker's certificate is not trusted",
            ConnectionProblem::CertificateName => "the broker's certificate is for another host name",
            ConnectionProblem::Tls => "the secure connection failed",
            ConnectionProblem::WebsocketRejected => "the server refused the WebSocket; check the path",
            ConnectionProblem::Protocol => "the broker did not follow the MQTT protocol",
            ConnectionProblem::Oversize => "the broker sent a message over a size limit",
            ConnectionProblem::SubscribeTimeout => "the broker did not answer the subscription request",
            ConnectionProblem::Overload => "messages arrived faster than they could be stored",
            ConnectionProblem::Storage => "the archive cannot be written",
            ConnectionProblem::Suspended => "the collector's host was suspended",
        })
    }
}

/// Typed facts about a failure. Never holds a secret, a payload, or the path
/// of a credential file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ErrorDetail {
    /// Where the configuration breaks a rule. Line and column start at 1.
    Config {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        field: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        line: Option<u64>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        column: Option<u64>,
        violation: Violation,
    },
    /// Which request argument breaks a rule.
    Request {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        field: Option<String>,
        violation: Violation,
    },
    /// The contract version this side speaks.
    Version { supported: u32 },
    /// Why a daemon does not reload the configuration.
    ConfigMismatch { problem: ConfigMismatch },
    /// The settings that keep a configuration from being applied.
    Restart { settings: Vec<RestartSetting> },
    Profile { profile: ProfileId },
    Filter { profile: ProfileId, filter: TopicFilter },
    Message { profile: ProfileId, id: Seq },
    Storage {
        problem: StorageProblem,
        /// SQLite's extended result code.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sqlite_code: Option<u32>,
    },
    /// Free space beside the archive, and the configured floor.
    Space { free_bytes: u64, required_bytes: u64 },
    /// Nobody serves this runtime directory. Other failures to get an answer
    /// share the code `mqtt.daemon.unavailable`, but not this detail.
    NotRunning {
        #[serde(serialize_with = "lossy")]
        runtime_dir: PathBuf,
    },
    /// A directory or socket of the service, or a configuration that cannot be
    /// edited.
    Path {
        #[serde(serialize_with = "lossy")]
        path: PathBuf,
        problem: PathProblem,
    },
    /// A file on the caller's side.
    Output {
        #[serde(serialize_with = "lossy")]
        path: PathBuf,
        problem: OutputProblem,
    },
    /// The program that tries out a broker gave no usable answer.
    Probe { problem: ProbeProblem },
    Service { problem: ServiceProblem },
    Approval { problem: ApprovalProblem },
    /// The ID to look up a mutation's receipt with.
    Receipt { request_id: uuid::Uuid },
    Connection {
        profile: ProfileId,
        problem: ConnectionProblem,
        /// The status of a refused WebSocket request.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        http_status: Option<u16>,
    },
    /// The MQTT reason code the broker answered with.
    Broker { profile: ProfileId, reason_code: u8 },
    /// Subscriptions that the broker refused.
    Subscriptions { profile: ProfileId, refused: Vec<RefusedFilter> },
    /// A change of the brokers that is saved, although the command failed.
    Setup {
        #[serde(flatten)]
        result: SetupResult,
        /// The reload that was asked for, if one was.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        request_id: Option<Uuid>,
        /// What kept the change from taking effect.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cause: Option<ErrorCode>,
        /// The settings that only a restart applies.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        restart: Vec<RestartSetting>,
    },
}

/// A refused subscription. The filter itself is left out, because errors end up
/// in logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefusedFilter {
    /// Which filter of the command or the configuration it is. The first is 1.
    pub position: usize,
    pub reason_code: u8,
}

/// A path need not be Unicode, but a report about it must still be writable.
fn lossy<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
    serializer.serialize_str(&path.to_string_lossy())
}

/// A failure as every caller sees it: from an embedded handle, over IPC, in
/// CLI data output, and in an MCP result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(try_from = "RawError", into = "RawError")]
#[error("{message} ({code})")]
pub struct Error {
    code: ErrorCode,
    message: String,
    // Boxed to keep every `Result` in this crate small.
    detail: Option<Box<ErrorDetail>>,
}

impl Error {
    /// `message` is for people. It must not contain a secret or a payload.
    #[must_use]
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into(), detail: None }
    }

    #[must_use]
    pub fn with_detail(mut self, detail: ErrorDetail) -> Self {
        self.detail = Some(Box::new(detail));
        self
    }

    /// A request argument, or the frame itself when `field` is `None`, that
    /// broke `violation`.
    #[must_use]
    pub fn request(field: Option<&str>, violation: Violation) -> Self {
        let message = match field {
            Some(field) => format!("{field}: {violation}"),
            None => format!("request: {violation}"),
        };
        Self::new(violation.request_code(), message)
            .with_detail(ErrorDetail::Request { field: field.map(str::to_string), violation })
    }

    /// Nobody can tell whether the broker has the message of this request.
    #[must_use]
    pub fn publish_unknown(request_id: Uuid) -> Self {
        let message = "the broker may or may not have the message";
        Self::new(ErrorCode::PublishUnknown, message)
            .with_detail(ErrorDetail::Receipt { request_id })
    }

    pub(crate) fn path(path: &Path, problem: PathProblem) -> Self {
        Self::new(ErrorCode::PathUnsafe, format!("{}: {problem}", path.display()))
            .with_detail(ErrorDetail::Path { path: path.to_path_buf(), problem })
    }

    #[must_use]
    pub fn config_mismatch(problem: ConfigMismatch) -> Self {
        Self::new(ErrorCode::DaemonConfigMismatch, problem.to_string())
            .with_detail(ErrorDetail::ConfigMismatch { problem })
    }

    pub(crate) fn probe(problem: ProbeProblem) -> Self {
        Self::new(ErrorCode::ProbeFailed, problem.to_string())
            .with_detail(ErrorDetail::Probe { problem })
    }

    #[must_use]
    pub fn service(problem: ServiceProblem) -> Self {
        Self::new(ErrorCode::ServiceFailed, problem.to_string())
            .with_detail(ErrorDetail::Service { problem })
    }

    /// Like [`service`](Self::service), saying also what to do about it.
    #[must_use]
    pub fn service_with(problem: ServiceProblem, advice: &str) -> Self {
        Self::new(ErrorCode::ServiceFailed, format!("{problem}; {advice}"))
            .with_detail(ErrorDetail::Service { problem })
    }

    #[must_use]
    pub fn approval(problem: ApprovalProblem) -> Self {
        Self::new(ErrorCode::ApprovalFailed, problem.to_string())
            .with_detail(ErrorDetail::Approval { problem })
    }

    /// A file on the caller's side that could not be written.
    #[must_use]
    pub fn output(path: &Path, problem: OutputProblem) -> Self {
        let code = match problem {
            OutputProblem::Exists => ErrorCode::OutputExists,
            _ => ErrorCode::OutputFailed,
        };
        Self::new(code, format!("{}: {problem}", path.display()))
            .with_detail(ErrorDetail::Output { path: path.to_path_buf(), problem })
    }

    #[must_use]
    pub fn code(&self) -> ErrorCode {
        self.code
    }

    #[must_use]
    pub fn message(&self) -> &str {
        &self.message
    }

    #[must_use]
    pub fn detail(&self) -> Option<&ErrorDetail> {
        self.detail.as_deref()
    }

    #[must_use]
    pub fn retryable(&self) -> bool {
        self.code.retryable()
    }
}

#[derive(Serialize, Deserialize)]
struct RawError {
    code: ErrorCode,
    message: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    detail: Option<ErrorDetail>,
    retryable: bool,
}

impl From<Error> for RawError {
    fn from(error: Error) -> Self {
        Self {
            retryable: error.retryable(),
            code: error.code,
            message: error.message,
            detail: error.detail.map(|detail| *detail),
        }
    }
}

impl TryFrom<RawError> for Error {
    type Error = &'static str;

    fn try_from(raw: RawError) -> Result<Self, Self::Error> {
        if raw.retryable != raw.code.retryable() {
            return Err("retryable contradicts the error code");
        }
        Ok(Self { code: raw.code, message: raw.message, detail: raw.detail.map(Box::new) })
    }
}

/// A line and column in a configuration file, both starting at 1. The column
/// counts characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    pub line: usize,
    pub column: usize,
}

impl Location {
    /// The location of byte `offset` in `text`.
    pub(crate) fn of(text: &str, offset: usize) -> Self {
        let mut end = offset.min(text.len());
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        let before = &text[..end];
        let line_start = before.rfind('\n').map_or(0, |newline| newline + 1);
        Self {
            line: before.matches('\n').count() + 1,
            column: before[line_start..].chars().count() + 1,
        }
    }
}

/// Why a configuration was refused, and where.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    path: PathBuf,
    field: Option<String>,
    location: Option<Location>,
    violation: Violation,
}

impl ConfigError {
    pub(crate) fn new(
        path: &Path,
        field: Option<String>,
        location: Option<Location>,
        violation: Violation,
    ) -> Self {
        Self { path: path.to_path_buf(), field, location, violation }
    }

    /// The configuration file, never a credential file it names.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The rejected key, such as `profiles[1].subscriptions[0].qos`.
    #[must_use]
    pub fn field(&self) -> Option<&str> {
        self.field.as_deref()
    }

    #[must_use]
    pub fn location(&self) -> Option<Location> {
        self.location
    }

    #[must_use]
    pub fn violation(&self) -> &Violation {
        &self.violation
    }

    #[must_use]
    pub fn code(&self) -> ErrorCode {
        ErrorCode::ConfigInvalid
    }
}

impl ConfigError {
    /// The same refusal without line and column, for text that is in no file.
    pub(crate) fn without_location(self) -> Self {
        Self { location: None, ..self }
    }
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.path.display())?;
        if let Some(Location { line, column }) = self.location {
            write!(f, ":{line}:{column}")?;
        }
        if let Some(field) = &self.field {
            write!(f, ": {field}")?;
        }
        write!(f, ": {}", self.violation)
    }
}

impl std::error::Error for ConfigError {}

impl From<ConfigError> for Error {
    fn from(error: ConfigError) -> Self {
        Error::new(error.code(), error.to_string()).with_detail(ErrorDetail::Config {
            line: error.location.map(|location| location.line as u64),
            column: error.location.map(|location| location.column as u64),
            field: error.field,
            violation: error.violation,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;

    #[test]
    fn every_violation_text_is_unique_and_recoverable() {
        let mut texts = HashSet::new();
        for violation in Violation::FIXED {
            assert!(texts.insert(violation.to_string()), "duplicate text: {violation}");
            assert_eq!(Violation::from_serde(&violation.to_string()), (violation.clone(), None));
        }
        let range = Violation::OutOfRange { min: 1, max: 200 };
        assert_eq!(Violation::from_serde(&range.to_string()), (range, None));
    }

    #[test]
    fn a_failed_write_says_what_to_change() {
        for (kind, problem) in [
            (io::ErrorKind::AlreadyExists, OutputProblem::Exists),
            (io::ErrorKind::NotFound, OutputProblem::NoDirectory),
            (io::ErrorKind::NotADirectory, OutputProblem::NoDirectory),
            (io::ErrorKind::PermissionDenied, OutputProblem::Denied),
            (io::ErrorKind::ReadOnlyFilesystem, OutputProblem::Denied),
            (io::ErrorKind::StorageFull, OutputProblem::Full),
            (io::ErrorKind::QuotaExceeded, OutputProblem::Full),
            (io::ErrorKind::Other, OutputProblem::Unusable),
        ] {
            assert_eq!(OutputProblem::from(&kind.into()), problem, "{kind:?}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_path_that_is_not_unicode_can_still_be_reported() {
        use std::os::unix::ffi::OsStrExt as _;
        let path = Path::new(std::ffi::OsStr::from_bytes(b"/a\xff"));
        for error in [
            Error::path(path, PathProblem::Shared),
            Error::output(path, OutputProblem::Exists),
        ] {
            let value = serde_json::to_value(&error).unwrap();
            assert_eq!(value["detail"]["path"], "/a\u{fffd}");
        }
    }

    #[test]
    fn a_location_counts_characters_not_bytes() {
        assert_eq!(Location::of("a\né = 1", 5), Location { line: 2, column: 3 });
        assert_eq!(Location::of("a", 99), Location { line: 1, column: 2 });
    }
}
