//! Broker profiles: who to connect to, as whom, and what to subscribe to.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};
use std::path::PathBuf;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::error::Violation;
use crate::topic::{TopicFilter, validated_string};

validated_string! {
    /// The operator's stable name for a broker. Archived history is keyed by it.
    ProfileId, check_profile_id
}

validated_string! {
    /// The MQTT client identifier presented to the broker.
    ClientId, check_client_id
}

fn check_profile_id(value: &str) -> Result<(), Violation> {
    let mut bytes = value.bytes();
    let valid = value.len() <= 32
        && bytes.next().is_some_and(|first| first.is_ascii_lowercase())
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-');
    if valid { Ok(()) } else { Err(Violation::ProfileId) }
}

fn check_client_id(value: &str) -> Result<(), Violation> {
    if (1..=128).contains(&value.len()) && !value.contains('\0') {
        Ok(())
    } else {
        Err(Violation::ClientId)
    }
}

/// The MQTT protocol version spoken to a broker.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "&'static str")]
pub enum Protocol {
    /// Written `"3.1.1"`.
    V311,
    /// Written `"5"`.
    V5,
}

impl TryFrom<String> for Protocol {
    type Error = Violation;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        match value.as_str() {
            "3.1.1" => Ok(Protocol::V311),
            "5" => Ok(Protocol::V5),
            _ => Err(Violation::UnknownVariant),
        }
    }
}

impl From<Protocol> for &'static str {
    fn from(value: Protocol) -> Self {
        match value {
            Protocol::V311 => "3.1.1",
            Protocol::V5 => "5",
        }
    }
}

/// A supported quality of service. QoS 2 is not supported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(try_from = "i64", into = "i64")]
pub enum Qos {
    #[default]
    AtMostOnce,
    AtLeastOnce,
}

impl TryFrom<i64> for Qos {
    type Error = Violation;
    fn try_from(value: i64) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Qos::AtMostOnce),
            1 => Ok(Qos::AtLeastOnce),
            _ => Err(Violation::OutOfRange { min: 0, max: 1 }),
        }
    }
}

impl From<Qos> for i64 {
    fn from(value: Qos) -> Self {
        match value {
            Qos::AtMostOnce => 0,
            Qos::AtLeastOnce => 1,
        }
    }
}

/// How a broker is reached.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Scheme {
    /// MQTT over TCP.
    Mqtt,
    /// MQTT over TLS.
    Mqtts,
    /// MQTT over WebSocket.
    Ws,
    /// MQTT over WebSocket and TLS.
    Wss,
}

impl Scheme {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Scheme::Mqtt => "mqtt",
            Scheme::Mqtts => "mqtts",
            Scheme::Ws => "ws",
            Scheme::Wss => "wss",
        }
    }

    #[must_use]
    pub const fn is_encrypted(self) -> bool {
        matches!(self, Scheme::Mqtts | Scheme::Wss)
    }

    #[must_use]
    pub const fn is_websocket(self) -> bool {
        matches!(self, Scheme::Ws | Scheme::Wss)
    }
}

/// A broker address in canonical form.
///
/// `Display` is the origin that archived history is tied to, so two spellings
/// of one broker must render identically and the rendering must not change
/// between releases. This is parsed by hand because the `url` crate drops an
/// explicit default port and rewrites paths, and both must survive.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct BrokerUrl {
    scheme: Scheme,
    host: String,
    port: u16,
    path: String,
}

impl BrokerUrl {
    #[must_use]
    pub fn scheme(&self) -> Scheme {
        self.scheme
    }

    /// A lowercase DNS name or an IP address. IPv6 has no brackets.
    #[must_use]
    pub fn host(&self) -> &str {
        &self.host
    }

    #[must_use]
    pub fn port(&self) -> u16 {
        self.port
    }

    /// The WebSocket path. Empty for `mqtt` and `mqtts`.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }
}

impl FromStr for BrokerUrl {
    type Err = Violation;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let (scheme, rest) = value.split_once("://").ok_or(Violation::UrlSyntax)?;
        let scheme = match scheme.to_ascii_lowercase().as_str() {
            "mqtt" => Scheme::Mqtt,
            "mqtts" => Scheme::Mqtts,
            "ws" => Scheme::Ws,
            "wss" => Scheme::Wss,
            _ => return Err(Violation::UrlScheme),
        };
        // Checked over the whole remainder, before splitting: a raw `/` or `?`
        // inside a password must still read as credentials in the URL.
        if rest.contains('@') {
            return Err(Violation::UrlUserinfo);
        }
        if rest.contains(['?', '#']) {
            return Err(Violation::UrlQueryOrFragment);
        }
        let (authority, path) = match rest.find('/') {
            Some(slash) => rest.split_at(slash),
            None => (rest, ""),
        };

        let (host, port) = match authority.strip_prefix('[') {
            Some(bracketed) => {
                let (address, after) = bracketed.split_once(']').ok_or(Violation::UrlHost)?;
                let address: Ipv6Addr = address.parse().map_err(|_| Violation::UrlHost)?;
                (address.to_string(), after.strip_prefix(':').ok_or(Violation::UrlPort)?)
            }
            None => {
                let (host, port) = match authority.split_once(':') {
                    Some(parts) => parts,
                    None => (authority, ""),
                };
                (canonical_host(host)?, port)
            }
        };

        let path = match (scheme.is_websocket(), path) {
            (true, "") => "/mqtt",
            (true, path) if is_url_path(path) => path,
            (false, "" | "/") => "",
            _ => return Err(Violation::UrlPath),
        };
        Ok(Self { scheme, host, port: parse_port(port)?, path: path.to_string() })
    }
}

impl fmt::Display for BrokerUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { scheme, host, port, path } = self;
        let scheme = scheme.as_str();
        if host.contains(':') {
            write!(f, "{scheme}://[{host}]:{port}{path}")
        } else {
            write!(f, "{scheme}://{host}:{port}{path}")
        }
    }
}

fn parse_port(port: &str) -> Result<u16, Violation> {
    // `u16::from_str` accepts a leading `+`.
    if !port.bytes().all(|b| b.is_ascii_digit()) {
        return Err(Violation::UrlPort);
    }
    match port.parse() {
        Ok(port) if port > 0 => Ok(port),
        _ => Err(Violation::UrlPort),
    }
}

fn canonical_host(host: &str) -> Result<String, Violation> {
    let name = host.strip_suffix('.').unwrap_or(host);
    let valid_label = |label: &str| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    };
    if name.len() > 253 || !name.split('.').all(valid_label) {
        return Err(Violation::UrlHost);
    }
    // A numeric last label can only be an IPv4 address, so `10.0.0.300` is a
    // typo and not a DNS name.
    let last = name.rsplit('.').next().unwrap_or(name);
    if last.bytes().all(|b| b.is_ascii_digit()) && name.parse::<Ipv4Addr>().is_err() {
        return Err(Violation::UrlHost);
    }
    Ok(host.to_ascii_lowercase())
}

fn is_url_path(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.iter().enumerate().all(|(index, byte)| match byte {
        b'%' => {
            let escape = bytes.get(index + 1..index + 3);
            escape.is_some_and(|digits| digits.iter().all(u8::is_ascii_hexdigit))
        }
        b'"' | b'<' | b'>' | b'\\' | b'^' | b'`' | b'{' | b'|' | b'}' => false,
        _ => byte.is_ascii_graphic(),
    })
}

/// One configured subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subscription {
    pub filter: TopicFilter,
    pub qos: Qos,
}

/// Files that authenticate the two ends of a TLS connection.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TlsFiles {
    /// A PEM bundle that replaces the platform's trust roots.
    pub ca: Option<PathBuf>,
    pub client: Option<ClientIdentity>,
}

/// A client certificate and its private key. `Debug` hides where they are.
#[derive(Clone, PartialEq, Eq)]
pub struct ClientIdentity {
    pub cert: PathBuf,
    pub key: PathBuf,
}

impl fmt::Debug for ClientIdentity {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ClientIdentity(<redacted>)")
    }
}

/// The username and password file for a broker login. `Debug` hides both.
#[derive(Clone, PartialEq, Eq)]
pub struct Login {
    pub username: String,
    pub password_file: Option<PathBuf>,
}

impl fmt::Debug for Login {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Login(<redacted>)")
    }
}

/// One validated broker profile. All paths are absolute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub id: ProfileId,
    /// Whether to collect from this broker.
    pub enabled: bool,
    pub url: BrokerUrl,
    pub protocol: Protocol,
    pub client_id: ClientId,
    pub login: Option<Login>,
    /// Whether the login may be sent without encryption.
    pub allow_plaintext: bool,
    pub tls: TlsFiles,
    pub subscriptions: Vec<Subscription>,
}
