//! A broker that does exactly what a test tells it to.
//!
//! It knows only enough MQTT to read what a subscriber sends and to write
//! chosen packets, valid or not. Every wait has a limit, so a test that expects
//! a packet which never comes fails instead of hanging.

// The WebSocket library fixes the error type of a handshake callback.
#![allow(clippy::result_large_err)]

use std::net::SocketAddr;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use async_tungstenite::tungstenite::Message as Frame;
use async_tungstenite::tungstenite::handshake::server::{ErrorResponse, Request, Response};
use futures_util::StreamExt as _;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::mpsc;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use tokio_rustls::rustls::{ServerConfig, crypto::ring};

pub const LIMIT: Duration = Duration::from_secs(4);

/// Wait for `work`, but not forever.
pub async fn within<T>(what: &str, work: impl Future<Output = T>) -> T {
    tokio::time::timeout(LIMIT, work).await.unwrap_or_else(|_| panic!("timed out: {what}"))
}

trait Stream: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Stream for T {}

/// A certificate authority and a server certificate it issued.
pub struct Authority {
    pub ca_pem: String,
    acceptor: TlsAcceptor,
}

impl Authority {
    /// Issue a certificate for `name`, a host name or an IP address.
    pub fn issuing(name: &str) -> Self {
        let ca_key = rcgen::KeyPair::generate().unwrap();
        let mut ca = rcgen::CertificateParams::new(Vec::new()).unwrap();
        ca.is_ca = rcgen::IsCa::Ca(rcgen::BasicConstraints::Unconstrained);
        let ca = ca.self_signed(&ca_key).unwrap();
        let key = rcgen::KeyPair::generate().unwrap();
        let server = rcgen::CertificateParams::new(vec![name.to_string()]).unwrap();
        let server = server.signed_by(&key, &ca, &ca_key).unwrap();
        let key = PrivateKeyDer::from(PrivatePkcs8KeyDer::from(key.serialize_der()));
        let config = ServerConfig::builder_with_provider(Arc::new(ring::default_provider()))
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![server.der().clone()], key)
            .unwrap();
        Self { ca_pem: ca.pem(), acceptor: TlsAcceptor::from(Arc::new(config)) }
    }
}

pub struct Broker {
    listener: TcpListener,
    pub scheme: &'static str,
    authority: Option<Authority>,
}

impl Broker {
    pub async fn new() -> Self {
        Self::at(([127, 0, 0, 1], 0).into(), "mqtt", None).await
    }

    pub async fn at(address: SocketAddr, scheme: &'static str, authority: Option<Authority>) -> Self {
        Self { listener: TcpListener::bind(address).await.unwrap(), scheme, authority }
    }

    pub fn address(&self) -> SocketAddr {
        self.listener.local_addr().unwrap()
    }

    pub fn url(&self) -> String {
        let path = if self.scheme.starts_with("ws") { "/some//path" } else { "" };
        format!("{}://{}{path}", self.scheme, self.address())
    }

    async fn stream(&self) -> TcpStream {
        within("a connection", self.listener.accept()).await.unwrap().0
    }

    /// Take a connection and drop it at once.
    pub async fn hang_up(&self) {
        drop(self.stream().await);
    }

    /// Take a connection and send `bytes`, whatever the client says first.
    /// The connection stays open for as long as the result is kept.
    pub async fn answer_with(&self, bytes: &[u8]) -> TcpStream {
        let mut stream = self.stream().await;
        within("sending", stream.write_all(bytes)).await.unwrap();
        stream
    }

    /// Whether nobody connects for a moment.
    pub async fn is_quiet(&self) -> bool {
        tokio::time::timeout(Duration::from_millis(100), self.listener.accept()).await.is_err()
    }

    /// Refuse a WebSocket with `status`.
    pub async fn refuse_websocket(&self, status: u16) {
        let refuse = |_: &Request, _: Response| {
            let mut refusal = ErrorResponse::new(Some("private words".to_string()));
            *refusal.status_mut() = status.try_into().unwrap();
            Err(refusal)
        };
        let accepted = async_tungstenite::tokio::accept_hdr_async(self.stream().await, refuse).await;
        assert!(accepted.is_err());
    }

    /// Take a connection whose handshake the client is expected to abandon.
    pub async fn fail_handshake(&self) {
        let acceptor = self.authority.as_ref().unwrap().acceptor.clone();
        assert!(within("a handshake", acceptor.accept(self.stream().await)).await.is_err());
    }

    /// Take a connection and read its CONNECT, without answering.
    pub async fn accept(&self) -> Peer {
        let stream = self.stream().await;
        stream.set_nodelay(true).unwrap();
        let stream: Box<dyn Stream> = match &self.authority {
            Some(authority) => {
                Box::new(within("a handshake", authority.acceptor.accept(stream)).await.unwrap())
            }
            None => Box::new(stream),
        };
        let (stream, path, unframed) = match self.scheme {
            "ws" | "wss" => {
                let (stream, path, unframed) = websocket(stream).await;
                (stream, path, Some(unframed))
            }
            _ => (stream, None, None),
        };
        let connect = Connect::default();
        let mut peer = Peer { stream, unframed, version: 0, path, connect, session_expiry: 0 };
        let (first, body) = peer.packet().await.expect("a CONNECT");
        assert_eq!(first, 0x10);
        peer.connect = Connect::read(&body);
        peer.version = body[6];
        if peer.version == 5 {
            peer.session_expiry = session_expiry(&body[11..][..usize::from(body[10])]);
        }
        peer
    }

    /// Accept a connection and grant every subscription at QoS 1.
    pub async fn serve(&self) -> Peer {
        self.granting(|_| 1).await
    }

    /// Accept a connection and answer each filter with a chosen code.
    pub async fn granting(&self, code: impl Fn(&str) -> u8) -> Peer {
        let mut peer = self.accept().await;
        peer.connack(0).await;
        let wanted = peer.subscribe().await;
        let codes: Vec<u8> = wanted.filters.iter().map(|(filter, _)| code(filter)).collect();
        peer.suback(wanted.id, &codes).await;
        peer
    }
}

/// Carry MQTT bytes in binary frames. Also returns the path asked for.
///
/// Bytes sent to the third value go to the network as they are, between frames.
async fn websocket(
    stream: Box<dyn Stream>,
) -> (Box<dyn Stream>, Option<String>, mpsc::UnboundedSender<Vec<u8>>) {
    let path = OnceLock::new();
    let accept = |request: &Request, mut response: Response| {
        path.set(request.uri().path().to_string()).unwrap();
        response.headers_mut().insert("Sec-WebSocket-Protocol", "mqtt".parse().unwrap());
        Ok(response)
    };
    let accepted = async_tungstenite::tokio::accept_hdr_async(stream, accept);
    let mut socket = within("a WebSocket", accepted).await.unwrap();
    let (near, mut far) = tokio::io::duplex(1 << 16);
    let (unframed, mut bytes) = mpsc::unbounded_channel::<Vec<u8>>();
    // Ends when either side closes, which happens when the test drops the peer.
    tokio::spawn(async move {
        let mut buffer = vec![0; 1 << 16];
        loop {
            tokio::select! {
                read = far.read(&mut buffer) => match read {
                    Ok(count) if count > 0 => {
                        if socket.send(Frame::binary(buffer[..count].to_vec())).await.is_err() { break }
                    }
                    _ => break,
                },
                Some(bytes) = bytes.recv() => {
                    if socket.get_mut().get_mut().write_all(&bytes).await.is_err() { break }
                }
                frame = socket.next() => match frame {
                    Some(Ok(Frame::Binary(bytes))) => {
                        if far.write_all(&bytes).await.is_err() { break }
                    }
                    Some(Ok(_)) => {}
                    _ => break,
                },
            }
        }
    });
    (Box::new(near), path.into_inner(), unframed)
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Connect {
    pub client_id: String,
    pub username: Option<String>,
    pub password: Option<String>,
    pub clean: bool,
    pub keep_alive: u16,
}

impl Connect {
    fn read(body: &[u8]) -> Self {
        let (version, flags) = (body[6], body[7]);
        let keep_alive = u16::from_be_bytes([body[8], body[9]]);
        let mut rest = &body[10..];
        if version == 5 {
            skip_properties(&mut rest);
        }
        let mut connect =
            Self { client_id: text(&mut rest), clean: flags & 2 != 0, keep_alive, ..Self::default() };
        connect.username = (flags & 0x80 != 0).then(|| text(&mut rest));
        connect.password = (flags & 0x40 != 0).then(|| text(&mut rest));
        connect
    }
}

/// The seconds for which a client wants its session kept, among the
/// properties of a CONNECT.
fn session_expiry(mut properties: &[u8]) -> u32 {
    while let [id, rest @ ..] = properties {
        properties = match id {
            0x11 => return u32::from_be_bytes(rest[..4].try_into().unwrap()),
            0x17 | 0x19 => &rest[1..],
            0x21 | 0x22 => &rest[2..],
            0x27 => &rest[4..],
            other => panic!("unexpected property {other:#x}"),
        };
    }
    0
}

fn text(rest: &mut &[u8]) -> String {
    let length = usize::from(u16::from_be_bytes([rest[0], rest[1]]));
    let text = String::from_utf8(rest[2..2 + length].to_vec()).unwrap();
    *rest = &rest[2 + length..];
    text
}

/// Test packets never have more than 127 bytes of properties to skip.
fn skip_properties(rest: &mut &[u8]) {
    assert!(rest[0] < 128);
    *rest = &rest[1 + usize::from(rest[0])..];
}

#[derive(Debug)]
pub struct Subscribe {
    pub id: u16,
    pub filters: Vec<(String, u8)>,
}

/// A PUBLISH to send. The defaults are QoS 0 and not retained.
#[derive(Debug, Clone, Default)]
pub struct Publish<'a> {
    pub topic: &'a str,
    pub payload: &'a [u8],
    /// The packet identifier of a QoS 1 message, or 0 for QoS 0.
    pub id: u16,
    pub retained: bool,
    pub dup: bool,
    /// Encoded MQTT 5 properties.
    pub properties: &'a [u8],
}

pub fn qos0<'a>(topic: &'a str, payload: &'a [u8]) -> Publish<'a> {
    Publish { topic, payload, ..Publish::default() }
}

pub fn qos1<'a>(id: u16, topic: &'a str, payload: &'a [u8]) -> Publish<'a> {
    Publish { topic, payload, id, ..Publish::default() }
}

/// A PUBLISH that the client sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Published {
    pub topic: String,
    pub payload: Vec<u8>,
    /// The packet identifier of a QoS 1 message, or 0 for QoS 0.
    pub id: u16,
    pub retained: bool,
    pub dup: bool,
}

/// What a subscriber sent.
#[derive(Debug, PartialEq, Eq)]
pub enum Sent {
    Puback(u16),
    Subscribe,
    Disconnect,
    Publish(Published),
    /// The connection is closed.
    Nothing,
}

/// One connected subscriber. Dropping it closes the connection.
pub struct Peer {
    stream: Box<dyn Stream>,
    /// Below the frames of a WebSocket.
    unframed: Option<mpsc::UnboundedSender<Vec<u8>>>,
    version: u8,
    /// Where a WebSocket was opened.
    pub path: Option<String>,
    pub connect: Connect,
    /// How long the broker is to keep the session, as MQTT 5 can say.
    pub session_expiry: u32,
}

impl Peer {
    /// The next packet's first byte and body, or `None` at the end.
    async fn packet(&mut self) -> Option<(u8, Vec<u8>)> {
        let read = async {
            let first = self.stream.read_u8().await.ok()?;
            let (mut length, mut shift) = (0, 0);
            loop {
                let byte = self.stream.read_u8().await.ok()?;
                length |= usize::from(byte & 0x7f) << shift;
                shift += 7;
                if byte < 128 {
                    break;
                }
            }
            let mut body = vec![0; length];
            self.stream.read_exact(&mut body).await.ok()?;
            Some((first, body))
        };
        within("a packet", read).await
    }

    /// Send bytes as they are. The subscriber may already be gone.
    pub async fn raw(&mut self, bytes: &[u8]) {
        let send = async {
            let _ = self.stream.write_all(bytes).await;
            let _ = self.stream.flush().await;
        };
        within("sending", send).await;
    }

    /// Send bytes to a WebSocket that are not in a frame.
    pub fn unframed(&self, bytes: &[u8]) {
        self.unframed.as_ref().expect("a WebSocket").send(bytes.to_vec()).unwrap();
    }

    async fn send(&mut self, first: u8, body: &[u8]) {
        let mut packet = vec![first];
        packet.extend(length(body.len()));
        packet.extend(body);
        self.raw(&packet).await;
    }

    pub async fn connack(&mut self, code: u8) {
        let body: &[u8] = if self.version == 5 { &[0, code, 0] } else { &[0, code] };
        self.send(0x20, body).await;
    }

    /// Accept an MQTT 5 connection with properties, such as the broker's limits.
    pub async fn connack_with(&mut self, properties: &[u8]) {
        let mut body = vec![0, 0];
        body.extend(length(properties.len()));
        body.extend(properties);
        self.send(0x20, &body).await;
    }

    /// Acknowledge a QoS 1 message. MQTT 3.1.1 has no room for the reason.
    pub async fn puback(&mut self, id: u16, reason: u8) {
        let mut body = id.to_be_bytes().to_vec();
        if self.version == 5 {
            body.extend([reason, 0]);
        }
        self.send(0x40, &body).await;
    }

    pub async fn subscribe(&mut self) -> Subscribe {
        let (first, body) = self.packet().await.expect("a SUBSCRIBE");
        assert_eq!(first, 0x82);
        let id = u16::from_be_bytes([body[0], body[1]]);
        let mut rest = &body[2..];
        if self.version == 5 {
            skip_properties(&mut rest);
        }
        let mut filters = Vec::new();
        while !rest.is_empty() {
            let filter = text(&mut rest);
            filters.push((filter, rest[0] & 3));
            rest = &rest[1..];
        }
        Subscribe { id, filters }
    }

    pub async fn suback(&mut self, id: u16, codes: &[u8]) {
        let mut body = id.to_be_bytes().to_vec();
        if self.version == 5 {
            body.push(0);
        }
        body.extend(codes);
        self.send(0x90, &body).await;
    }

    pub async fn publish(&mut self, message: Publish<'_>) {
        let mut body = (message.topic.len() as u16).to_be_bytes().to_vec();
        body.extend(message.topic.as_bytes());
        if message.id != 0 {
            body.extend(message.id.to_be_bytes());
        }
        if self.version == 5 {
            body.extend(length(message.properties.len()));
            body.extend(message.properties);
        }
        body.extend(message.payload);
        let qos = u8::from(message.id != 0) << 1;
        self.send(0x30 | u8::from(message.dup) << 3 | qos | u8::from(message.retained), &body).await;
    }

    /// End an MQTT 5 session with a reason, which MQTT 3.1.1 cannot give.
    pub async fn disconnect(mut self, code: u8) {
        if self.version == 5 {
            self.send(0xE0, &[code, 0]).await;
        }
    }

    /// Reset the connection, as an operating system does when a program closes
    /// one without having read everything: here, the rest of the next packet.
    pub async fn reset(mut self) {
        within("a packet to leave unread", self.stream.read_u8()).await.unwrap();
    }

    /// What the subscriber sends next, other than keep-alives.
    pub async fn next(&mut self) -> Sent {
        loop {
            let Some((first, body)) = self.packet().await else { return Sent::Nothing };
            match first {
                0x40 => return Sent::Puback(u16::from_be_bytes([body[0], body[1]])),
                0x82 => return Sent::Subscribe,
                0xC0 => self.send(0xD0, &[]).await,
                0xE0 => return Sent::Disconnect,
                0x30..=0x3F => return Sent::Publish(self.published(first, &body)),
                other => panic!("unexpected packet {other:#x}"),
            }
        }
    }

    fn published(&self, first: u8, mut rest: &[u8]) -> Published {
        let topic = text(&mut rest);
        let id = match first & 6 {
            0 => 0,
            _ => {
                let id = u16::from_be_bytes([rest[0], rest[1]]);
                rest = &rest[2..];
                id
            }
        };
        if self.version == 5 {
            skip_properties(&mut rest);
        }
        let (retained, dup) = (first & 1 != 0, first & 8 != 0);
        Published { topic, payload: rest.to_vec(), id, retained, dup }
    }

    /// The next packet, which must be a PUBLISH.
    pub async fn published_next(&mut self) -> Published {
        match self.next().await {
            Sent::Publish(message) => message,
            other => panic!("expected a PUBLISH, not {other:?}"),
        }
    }

    /// Whether the subscriber sends nothing for a moment. Only meaningful once
    /// something else shows that it had the chance.
    pub async fn is_quiet(&mut self) -> bool {
        tokio::time::timeout(Duration::from_millis(100), self.stream.read_u8()).await.is_err()
    }
}

fn length(mut value: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            bytes.push(byte);
            return bytes;
        }
        bytes.push(byte | 0x80);
    }
}
