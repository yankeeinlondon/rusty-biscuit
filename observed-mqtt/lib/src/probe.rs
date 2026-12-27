//! What a trial of a broker asks for and answers.
//!
//! Setup tries a broker before it saves the settings, but a front end has no
//! MQTT client. It runs `mqttd probe` instead, writes one [`ProbeRequest`] to
//! its standard input, and reads one [`ProbeReply`] from its standard output.
//! Both are a single JSON value of at most [`MAX_PROBE_BYTES`] that ends with
//! the stream. `mqttd probe --version` prints a [`ProbeVersion`] first, so that
//! no password goes to a program that does not know this protocol.
//!
//! [`helper`](crate::helper) is the side that asks.

use std::collections::HashSet;
use std::fmt;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::{ConnectionProblem, Error, ProbeProblem, Violation};
use crate::model::Grant;
use crate::profile::{
    BrokerUrl, ClientId, ClientIdentity, Protocol, Subscription, TlsFiles,
};
use crate::secret::Redacted;
use crate::strict::{self, join_path, present, reportable};
use crate::topic::MAX_TOPIC_BYTES;

/// The version of this protocol. It changes on its own, not with the local
/// request frames.
pub const PROBE_VERSION: u32 = 1;

/// The most bytes of a request, and of a reply.
pub const MAX_PROBE_BYTES: usize = 1024 * 1024;

const MAX_SUBSCRIPTIONS: usize = 128;

/// One attempt to connect and subscribe, with nothing left to decide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeRequest {
    pub url: BrokerUrl,
    pub protocol: Protocol,
    /// Used for this attempt only.
    pub client_id: ClientId,
    pub subscriptions: Vec<Subscription>,
    /// Absolute paths.
    pub tls: TlsFiles,
    pub login: Option<ProbeLogin>,
}

/// `Debug` hides both.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProbeLogin {
    pub username: String,
    /// `None` sends the name alone.
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    pub password: Option<Redacted>,
}

impl fmt::Debug for ProbeLogin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ProbeLogin(<redacted>)")
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRequest {
    version: u32,
    url: String,
    protocol: Protocol,
    client_id: ClientId,
    subscriptions: Vec<Subscription>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    ca_file: Option<PathBuf>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    cert_file: Option<PathBuf>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    key_file: Option<PathBuf>,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    login: Option<ProbeLogin>,
}

impl ProbeRequest {
    /// Decode and validate a request.
    ///
    /// The bytes go straight into typed fields. A generic JSON value would hold
    /// the password in memory that nothing clears.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        let raw: RawRequest = decode_direct(bytes)?;
        let refuse = |field: &str, violation| Error::request(Some(field), violation);
        if raw.version != PROBE_VERSION {
            return Err(refuse("version", Violation::UnsupportedVersion));
        }
        let url: BrokerUrl = raw.url.parse().map_err(|violation| refuse("url", violation))?;
        let client = match (raw.cert_file, raw.key_file) {
            (Some(cert), Some(key)) => Some(ClientIdentity { cert, key }),
            (None, None) => None,
            (Some(_), None) => return Err(refuse("cert_file", Violation::ClientCertificatePair)),
            (None, Some(_)) => return Err(refuse("key_file", Violation::ClientCertificatePair)),
        };
        let request = Self {
            url,
            protocol: raw.protocol,
            client_id: raw.client_id,
            subscriptions: raw.subscriptions,
            tls: TlsFiles { ca: raw.ca_file, client },
            login: raw.login,
        };
        request.validate()?;
        Ok(request)
    }

    /// Encode a request, in memory that is cleared after use.
    ///
    /// ## Errors
    ///
    /// The violation of a request that [`decode`](Self::decode) would refuse,
    /// or `mqtt.setup.probe_failed` when it is too large.
    pub fn encode(&self) -> Result<Zeroizing<Vec<u8>>, Error> {
        self.validate()?;
        let raw = RawRequest {
            version: PROBE_VERSION,
            url: self.url.to_string(),
            protocol: self.protocol,
            client_id: self.client_id.clone(),
            subscriptions: self.subscriptions.clone(),
            ca_file: self.tls.ca.clone(),
            cert_file: self.tls.client.as_ref().map(|identity| identity.cert.clone()),
            key_file: self.tls.client.as_ref().map(|identity| identity.key.clone()),
            login: self.login.clone(),
        };
        encode_bounded(&raw)
    }

    fn validate(&self) -> Result<(), Error> {
        let refuse = |field: &str, violation| Err(Error::request(Some(field), violation));
        if !(1..=MAX_SUBSCRIPTIONS).contains(&self.subscriptions.len()) {
            let violation = Violation::OutOfRange { min: 1, max: MAX_SUBSCRIPTIONS as i64 };
            return refuse("subscriptions", violation);
        }
        let mut filters = HashSet::new();
        for (index, subscription) in self.subscriptions.iter().enumerate() {
            if !filters.insert(&subscription.filter) {
                return refuse(&format!("subscriptions[{index}].filter"), Violation::DuplicateValue);
            }
        }
        let client = self.tls.client.as_ref();
        let files: [(&str, Option<&Path>); 3] = [
            ("ca_file", self.tls.ca.as_deref()),
            ("cert_file", client.map(|identity| identity.cert.as_path())),
            ("key_file", client.map(|identity| identity.key.as_path())),
        ];
        for (field, file) in files {
            let Some(file) = file else { continue };
            if !self.url.scheme().is_encrypted() {
                return refuse(field, Violation::NeedsTls);
            }
            // The helper need not share this program's directory.
            if !file.is_absolute() {
                return refuse(field, Violation::NeedsAbsolutePath);
            }
        }
        if let Some(login) = &self.login {
            let length = login.username.len();
            if length == 0 {
                return refuse("login.username", Violation::Empty);
            }
            if login.username.contains('\0') {
                return refuse("login.username", Violation::NulCharacter);
            }
            if length > MAX_TOPIC_BYTES {
                let violation = Violation::OutOfRange { min: 1, max: MAX_TOPIC_BYTES as i64 };
                return refuse("login.username", violation);
            }
            if login.password.as_ref().is_some_and(|password| password.expose().is_empty()) {
                return refuse("login.password", Violation::Empty);
            }
        }
        Ok(())
    }
}

/// How far an attempt got.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeStage {
    /// Looking up the host name.
    Resolve,
    /// Opening the TCP connection.
    Connect,
    /// Securing it.
    Tls,
    /// Opening the WebSocket on it.
    Websocket,
    /// The connection stood and the MQTT greeting was sent. The broker had not
    /// accepted it.
    Greeting,
    /// The broker had accepted the connection, but not answered the
    /// subscription request.
    Subscribe,
    /// The broker answered the subscription request.
    Subscribed,
}

/// Why an attempt ended before the broker answered the subscription request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ProbeReason {
    Connection {
        problem: ConnectionProblem,
        /// The status of a refused WebSocket request.
        #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
        http_status: Option<u16>,
    },
    /// The server answered the TLS greeting with something that is certainly not
    /// TLS.
    NotTls {},
    /// The broker gave this reason code.
    Rejected { reason_code: u8 },
}

/// The result of an attempt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProbeReply {
    /// The broker's answers, in the order of the requested subscriptions. Some
    /// or all of them can be refusals.
    Subscribed { grants: Vec<Grant> },
    /// The attempt ended while it was at `stage`.
    Ended { stage: ProbeStage, reason: ProbeReason },
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReply {
    version: u32,
    stage: ProbeStage,
    #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
    reason: Option<ProbeReason>,
    grants: Vec<Grant>,
}

impl ProbeReply {
    /// Decode the reply to `request`.
    ///
    /// ## Errors
    ///
    /// The field that breaks the protocol, including one that contradicts
    /// another or `request`.
    pub fn decode(bytes: &[u8], request: &ProbeRequest) -> Result<Self, Error> {
        let raw: RawReply = decode_value(bytes)?;
        let refuse = |field: &str, violation| Err(Error::request(Some(field), violation));
        if raw.version != PROBE_VERSION {
            return refuse("version", Violation::UnsupportedVersion);
        }
        let conflict = |with: &str| Violation::Conflict { with: with.to_string() };
        match (raw.stage, raw.reason) {
            (ProbeStage::Subscribed, Some(_)) => refuse("reason", conflict("stage")),
            (ProbeStage::Subscribed, None) => {
                let wanted = request.subscriptions.len();
                if raw.grants.len() != wanted {
                    let count = wanted as i64;
                    return refuse("grants", Violation::OutOfRange { min: count, max: count });
                }
                if let Some(index) = raw.grants.iter().position(|grant| *grant == Grant::Pending) {
                    return refuse(&format!("grants[{index}]"), conflict("stage"));
                }
                Ok(Self::Subscribed { grants: raw.grants })
            }
            (_, None) => refuse("reason", Violation::MissingField),
            (_, Some(_)) if !raw.grants.is_empty() => refuse("grants", conflict("stage")),
            (stage, Some(reason)) => {
                let possible = match reason {
                    ProbeReason::Connection { .. } => true,
                    ProbeReason::NotTls {} => stage == ProbeStage::Tls,
                    ProbeReason::Rejected { .. } => {
                        matches!(stage, ProbeStage::Greeting | ProbeStage::Subscribe)
                    }
                };
                if possible { Ok(Self::Ended { stage, reason }) } else { refuse("reason", conflict("stage")) }
            }
        }
    }

    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        let raw = match self {
            Self::Subscribed { grants } => RawReply {
                version: PROBE_VERSION,
                stage: ProbeStage::Subscribed,
                reason: None,
                grants: grants.clone(),
            },
            Self::Ended { stage, reason } => RawReply {
                version: PROBE_VERSION,
                stage: *stage,
                reason: Some(*reason),
                grants: Vec::new(),
            },
        };
        encode_bounded(&raw).map(|bytes| bytes.to_vec())
    }

    /// Whether the broker accepted every subscription.
    #[must_use]
    pub fn is_success(&self) -> bool {
        let granted = |grant: &Grant| matches!(grant, Grant::Granted { .. });
        matches!(self, Self::Subscribed { grants } if grants.iter().all(granted))
    }
}

/// What `mqttd probe --version` prints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProbeVersion {
    /// The value is [`PROBE_VERSION`] of that program.
    pub probe_version: u32,
}

impl ProbeVersion {
    pub const CURRENT: Self = Self { probe_version: PROBE_VERSION };

    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        decode_value(bytes)
    }

    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        encode_bounded(self).map(|bytes| bytes.to_vec())
    }
}

/// Decode a JSON document that holds no secret.
fn decode_value<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Error> {
    let refuse = |(field, violation): (Option<String>, _)| Error::request(field.as_deref(), violation);
    check_size(bytes)?;
    strict::parse(bytes).and_then(|value| strict::decode(value, "")).map_err(refuse)
}

fn decode_direct<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, Error> {
    check_size(bytes)?;
    let mut deserializer = serde_json::Deserializer::from_slice(bytes);
    let decoded = serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        // Only a reader of text appends a location, which would hide the rule.
        let message = error.inner().to_string();
        let message = message.rsplit_once(" at line ").map_or(&message[..], |(message, _)| message);
        let (violation, named) = Violation::from_serde(message);
        let field = reportable(join_path("", error.path(), named));
        Error::request(field.as_deref(), violation)
    })?;
    deserializer.end().map_err(|_| Error::request(None, Violation::Syntax))?;
    Ok(decoded)
}

fn check_size(bytes: &[u8]) -> Result<(), Error> {
    if bytes.len() <= MAX_PROBE_BYTES { Ok(()) } else { Err(Error::request(None, Violation::FileTooLarge)) }
}

fn encode_bounded(value: &impl Serialize) -> Result<Zeroizing<Vec<u8>>, Error> {
    /// Never grows, because that would leave a copy behind.
    struct Bounded(Zeroizing<Vec<u8>>);

    impl Write for Bounded {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.0.len() + bytes.len() > MAX_PROBE_BYTES {
                return Err(io::ErrorKind::FileTooLarge.into());
            }
            self.0.extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    let mut bounded = Bounded(Zeroizing::new(Vec::with_capacity(MAX_PROBE_BYTES)));
    // The message could quote a path, so it is dropped.
    serde_json::to_writer(&mut bounded, value).map_err(|_| Error::probe(ProbeProblem::InvalidRequest))?;
    Ok(bounded.0)
}
