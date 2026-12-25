//! One connection to one broker, the same for both MQTT versions.
//!
//! [`Target`] is everything needed to connect, read once at startup.
//! [`Target::open`] gives a [`Client`] to send with and [`Events`] to poll.
//! Each connection gets a fresh pair, so nothing carries over from one MQTT
//! session to the next: not a topic alias, a subscription, or an
//! acknowledgement.
//!
//! No text from the client library, the network, or the broker leaves this
//! module. A failure is described by a [`ConnectionProblem`] or by the broker's
//! reason code.

mod session;
mod v4;
mod v5;

use std::sync::Arc;
use std::time::Duration;

use async_tungstenite::tungstenite::http::Uri;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use mqtt5::TlsConfiguration;
use mqtt5::tokio_rustls::rustls;
use rustls::crypto::{CryptoProvider, ring};
use rustls::pki_types::pem::PemObject as _;
use rustls::pki_types::{CertificateDer, PrivateKeyDer};
use rustls::{ClientConfig, RootCertStore};

use crate::config::{MAX_CERTIFICATE_BYTES, MAX_MESSAGE_BYTES, MAX_PROPERTIES_BYTES, read_bounded};
use crate::control::authorize::Target as MessageTarget;
use crate::error::{ConnectionProblem, Error, ErrorCode, ErrorDetail, Violation};
use crate::model::Grant;
use crate::profile::{Profile, Protocol, Qos};
use crate::secret::Redacted;
use crate::store::StoredProperties;
use crate::topic::{MAX_TOPIC_BYTES, TopicName};

pub(crate) use session::{Ack, Client, End, Events, Fate, Notice, Unsent};

/// The largest packet read from a broker, whatever `limits.message_bytes` is.
/// Anything up to here is received whole, so a message over the configured
/// limit can be recorded as lost under its own topic. A larger packet ends the
/// connection before it is buffered.
const MAX_PACKET_BYTES: u32 =
    (MAX_MESSAGE_BYTES + MAX_TOPIC_BYTES as u64 + MAX_PROPERTIES_BYTES) as u32 + 16;

/// Requests waiting for the network, other than acknowledgements.
const OTHER_REQUESTS: usize = 8;

/// The parts of a connection that a caller may tune.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LinkOptions {
    pub connect_timeout: Duration,
    pub keep_alive: Duration,
    /// How many acknowledgements may wait for the network.
    pub ack_queue: u16,
}

impl LinkOptions {
    fn requests(&self) -> usize {
        usize::from(self.ack_queue) + OTHER_REQUESTS
    }

    fn keep_alive_seconds(&self) -> u16 {
        u16::try_from(self.keep_alive.as_secs()).unwrap_or(u16::MAX).max(1)
    }
}

/// A broker, and the credentials to connect with.
pub(crate) struct Target {
    pub profile: Profile,
    password: Option<Redacted>,
    tls: Option<Arc<ClientConfig>>,
}

impl Target {
    /// Read the credential and certificate files of `profile`.
    pub fn prepare(profile: Profile) -> Result<Self, Error> {
        let refuse = |field: &str, violation: Violation| {
            let field = format!("profiles.{}.{field}", profile.id);
            Error::new(ErrorCode::ConfigInvalid, format!("{field}: {violation}")).with_detail(
                ErrorDetail::Config { field: Some(field), line: None, column: None, violation },
            )
        };
        // The clients' URL parser is stricter than the MQTT schemes need.
        if profile.url.scheme().is_websocket() && profile.url.to_string().parse::<Uri>().is_err() {
            return Err(refuse("url", Violation::UrlPath));
        }
        let password = match &profile.login {
            Some(login) => login.read_password().map_err(|violation| refuse("password_file", violation))?,
            None => None,
        };
        let tls = if profile.url.scheme().is_encrypted() {
            let config = tls_config(&profile).map_err(|(field, violation)| refuse(field, violation))?;
            Some(Arc::new(config))
        } else {
            None
        };
        Ok(Self { profile, password, tls })
    }

    /// Start connecting. Nothing happens until the events are polled.
    pub fn open(&self, options: LinkOptions) -> Option<(Client, Events)> {
        match self.profile.protocol {
            Protocol::V311 => v4::open(self, options),
            Protocol::V5 => v5::open(self, options),
        }
    }

    fn tls(&self) -> Option<TlsConfiguration> {
        self.tls.clone().map(TlsConfiguration::Rustls)
    }

    /// The error callers see for a failure.
    pub fn error(&self, failure: Failure) -> Error {
        let profile = self.profile.id.clone();
        match failure {
            Failure::Connection { problem, http_status } => {
                Error::new(ErrorCode::BrokerUnavailable, problem.to_string())
                    .with_detail(ErrorDetail::Connection { profile, problem, http_status })
            }
            Failure::Rejected { reason_code } => {
                Error::new(ErrorCode::BrokerRejected, "the broker refused or ended the session")
                    .with_detail(ErrorDetail::Broker { profile, reason_code })
            }
        }
    }
}

/// Why a connection ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    Connection { problem: ConnectionProblem, http_status: Option<u16> },
    /// The broker gave this reason code.
    Rejected { reason_code: u8 },
}

impl From<ConnectionProblem> for Failure {
    fn from(problem: ConnectionProblem) -> Self {
        Failure::Connection { problem, http_status: None }
    }
}

/// What a broker did.
#[derive(Debug)]
pub(crate) enum Event {
    Connected(Accepts),
    /// Answers to the last subscription request, in the order of its filters.
    Subscribed(Vec<Grant>),
    Published(Publish),
    /// A message that breaks the protocol, such as one with a wildcard topic.
    Unusable,
}

/// What a broker said it accepts. An MQTT 3.1.1 broker cannot say.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Accepts {
    pub max_qos: Qos,
    pub retained: bool,
    pub max_packet: Option<u32>,
}

impl Default for Accepts {
    fn default() -> Self {
        Self { max_qos: Qos::AtLeastOnce, retained: true, max_packet: None }
    }
}

impl Accepts {
    /// The reason code of the refusal that sending `message` would provoke.
    /// A broker ends the whole connection with it.
    pub fn refusal(&self, message: &Outgoing) -> Option<u8> {
        // Fixed header, topic length, packet identifier, and no properties.
        let size = message.payload.len() + message.target.topic.as_str().len() + 10;
        if message.target.qos > self.max_qos {
            Some(0x9B)
        } else if message.target.retained && !self.retained {
            Some(0x9A)
        } else if self.max_packet.is_some_and(|max| size > max as usize) {
            Some(0x95)
        } else {
            None
        }
    }
}

/// A message to publish.
#[derive(Debug, Clone)]
pub(crate) struct Outgoing {
    pub target: MessageTarget,
    pub payload: Vec<u8>,
}

/// One delivery, before anyone has decided whether to keep it.
#[derive(Debug)]
pub(crate) struct Publish {
    pub topic: TopicName,
    pub payload: Vec<u8>,
    pub retained: bool,
    pub dup: bool,
    /// `None` when the properties are over their size limit.
    pub properties: Option<StoredProperties>,
    /// Present for QoS 1. The broker keeps the message until this is sent.
    pub ack: Option<Ack>,
}

fn topic(bytes: &[u8]) -> Option<TopicName> {
    TopicName::new(std::str::from_utf8(bytes).ok()?).ok()
}

fn encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
}

fn tls_config(profile: &Profile) -> Result<ClientConfig, (&'static str, Violation)> {
    let mut roots = RootCertStore::empty();
    match &profile.tls.ca {
        Some(path) => {
            for certificate in certificates(path).map_err(|violation| ("ca_file", violation))? {
                roots.add(certificate).map_err(|_| ("ca_file", Violation::Certificate))?;
            }
        }
        // A certificate the platform cannot parse must not disable the rest.
        // With none at all, every broker is reported as untrusted.
        None => {
            roots.add_parsable_certificates(rustls_native_certs::load_native_certs().certs);
        }
    }
    // Chosen here because installing a process-wide default is the host
    // program's decision, and rustls panics when it finds two and no default.
    let provider = CryptoProvider::get_default()
        .cloned()
        .unwrap_or_else(|| Arc::new(ring::default_provider()));
    let builder = ClientConfig::builder_with_provider(provider)
        .with_safe_default_protocol_versions()
        .map_err(|_| ("url", Violation::NeedsTls))?
        .with_root_certificates(roots);
    let Some(identity) = &profile.tls.client else {
        return Ok(builder.with_no_client_auth());
    };
    let chain = certificates(&identity.cert).map_err(|violation| ("cert_file", violation))?;
    let key = read_bounded(&identity.key, MAX_CERTIFICATE_BYTES)
        .map_err(|violation| ("key_file", violation))?;
    let key = PrivateKeyDer::from_pem_slice(&key).map_err(|_| ("key_file", Violation::PrivateKey))?;
    builder.with_client_auth_cert(chain, key).map_err(|_| ("key_file", Violation::PrivateKey))
}

fn certificates(path: &std::path::Path) -> Result<Vec<CertificateDer<'static>>, Violation> {
    let pem = read_bounded(path, MAX_CERTIFICATE_BYTES)?;
    let found: Result<Vec<_>, _> = CertificateDer::pem_slice_iter(&pem).collect();
    found.ok().filter(|found| !found.is_empty()).ok_or(Violation::Certificate)
}

/// Classify a failed read, write, or handshake.
fn io_problem(error: &std::io::Error) -> ConnectionProblem {
    use std::io::ErrorKind;
    if let Some(tls) = error.get_ref().and_then(|inner| inner.downcast_ref::<rustls::Error>()) {
        return tls_problem(tls);
    }
    match error.kind() {
        ErrorKind::ConnectionRefused => ConnectionProblem::Refused,
        ErrorKind::TimedOut => ConnectionProblem::Timeout,
        ErrorKind::UnexpectedEof
        | ErrorKind::ConnectionReset
        | ErrorKind::ConnectionAborted
        | ErrorKind::BrokenPipe
        | ErrorKind::NotConnected => ConnectionProblem::Closed,
        _ => ConnectionProblem::Unreachable,
    }
}

fn tls_problem(error: &rustls::Error) -> ConnectionProblem {
    use rustls::CertificateError;
    match error {
        rustls::Error::InvalidCertificate(
            CertificateError::NotValidForName | CertificateError::NotValidForNameContext { .. },
        ) => ConnectionProblem::CertificateName,
        // A bad signature is what a re-created authority with the old name gives.
        rustls::Error::InvalidCertificate(
            CertificateError::UnknownIssuer | CertificateError::BadSignature,
        ) => ConnectionProblem::CertificateUntrusted,
        _ => ConnectionProblem::Tls,
    }
}
