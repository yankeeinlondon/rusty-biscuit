//! Trying out a broker once: connect, subscribe, and say how far it got.
//!
//! The connection is made here, step by step, and then handed to the same MQTT
//! clients that collect. They report only that connecting failed, and a caller
//! must know at which step: only some failures permit it to try again without
//! encryption or with the other MQTT version.
//!
//! Nothing is stored, published, logged, or acknowledged, and there is no second
//! attempt.

use std::io;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll, ready};
use std::time::Duration;

use async_tungstenite::tungstenite::client::IntoClientRequest as _;
use async_tungstenite::tungstenite::http::HeaderValue;
use mqtt_core::{WsAdapter, validate_response_headers};
use rustls::InvalidMessage;
use rustls::pki_types::ServerName;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, ReadBuf};
use tokio::net::{TcpStream, lookup_host};
use tokio::time::{Instant, timeout, timeout_at};
use tokio_rustls::TlsConnector;

use super::session::{Stream, websocket_failure};
use super::{Client, End, Event, Events, Failure, LinkOptions, Target, io_problem};
use crate::error::{ConnectionProblem, Error};
use crate::model::Grant;
use crate::probe::{ProbeReason, ProbeReply, ProbeRequest, ProbeStage};
use crate::profile::{Login, Profile, Protocol, Subscription};

/// How long an attempt may take. Less than
/// [`PROBE_DEADLINE`](crate::helper::PROBE_DEADLINE), so that a slow broker is
/// reported as one before the program that asks gives up on this one.
pub const TRIAL_LIMIT: Duration = Duration::from_secs(9);

/// How long the broker may take to notice the goodbye.
const GOODBYE: Duration = Duration::from_millis(500);

/// The MQTT 5 reason code for a protocol version that a broker does not know.
const UNSUPPORTED_VERSION: u8 = 0x84;

/// How much of a server's first answer is kept, and how long to wait for the
/// rest of its first line.
const FIRST_LINE: usize = 512;
const FIRST_LINE_LIMIT: Duration = Duration::from_millis(500);

/// Connect and subscribe as `request` says, within `limit`.
///
/// ## Errors
///
/// A certificate or key file that cannot be used. Whatever the network or the
/// broker does is a reply.
pub async fn probe(request: ProbeRequest, limit: Duration) -> Result<ProbeReply, Error> {
    let deadline = Instant::now() + limit;
    let target = target(request)?;
    let mut trial = Trial { target: &target, limit, stage: ProbeStage::Resolve };
    let outcome = timeout_at(deadline, trial.run()).await.unwrap_or(Err(match trial.stage {
        ProbeStage::Subscribe => ConnectionProblem::SubscribeTimeout.into(),
        _ => ConnectionProblem::Timeout.into(),
    }));
    Ok(match outcome {
        Ok(grants) => ProbeReply::Subscribed { grants },
        Err(reason) => ProbeReply::Ended { stage: trial.stage, reason },
    })
}

fn target(request: ProbeRequest) -> Result<Target, Error> {
    let ProbeRequest { url, protocol, client_id, subscriptions, tls, login } = request;
    let (login, password) = match login {
        Some(login) => {
            (Some(Login { username: login.username, password_file: None }), login.password)
        }
        None => (None, None),
    };
    let profile = Profile {
        id: "trial".parse().expect("a valid name"),
        enabled: true,
        url,
        protocol,
        client_id,
        login,
        // Whoever asks has decided that already.
        allow_plaintext: true,
        tls,
        subscriptions,
    };
    Target::with_password(profile, password)
        .map_err(|(field, violation)| Error::request(Some(field), violation))
}

impl From<ConnectionProblem> for ProbeReason {
    fn from(problem: ConnectionProblem) -> Self {
        Failure::from(problem).into()
    }
}

impl From<Failure> for ProbeReason {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Connection { problem, http_status } => Self::Connection { problem, http_status },
            Failure::Rejected { reason_code } => Self::Rejected { reason_code },
        }
    }
}

impl From<End> for ProbeReason {
    fn from(end: End) -> Self {
        match end {
            End::Closed => ConnectionProblem::Closed.into(),
            End::Failed { failure, .. } => failure.into(),
        }
    }
}

struct Trial<'a> {
    target: &'a Target,
    limit: Duration,
    /// What is being attempted now.
    stage: ProbeStage,
}

impl Trial<'_> {
    async fn run(&mut self) -> Result<Vec<Grant>, ProbeReason> {
        let stream = self.connect().await?;
        self.stage = ProbeStage::Greeting;
        // Beyond the deadline of the whole attempt, which has its own outcome.
        let options =
            LinkOptions { connect_timeout: self.limit * 2, keep_alive: self.limit * 2, ack_queue: 16 };
        let stream = Recorded::new(stream);
        let first = stream.first.clone();
        let opened = self.target.open_with(options, Some(Box::new(stream)));
        let (client, mut events) = opened.ok_or(ConnectionProblem::Protocol)?;
        let grants = self.subscribe(&client, &mut events).await.map_err(|reason| {
            let is_v5 = self.target.profile.protocol == Protocol::V5;
            if is_v5 && refuses_version(&first.lock().unwrap_or_else(PoisonError::into_inner)) {
                return ProbeReason::Rejected { reason_code: UNSUPPORTED_VERSION };
            }
            reason
        })?;
        if client.close() {
            let goodbye = async { while events.next().await.is_ok() {} };
            let _ = timeout(GOODBYE, goodbye).await;
        }
        Ok(grants)
    }

    async fn subscribe(
        &mut self,
        client: &Client,
        events: &mut Events,
    ) -> Result<Vec<Grant>, ProbeReason> {
        loop {
            match events.next().await? {
                Event::Connected(_) => {
                    self.stage = ProbeStage::Subscribe;
                    let wanted: Vec<&Subscription> = self.target.profile.subscriptions.iter().collect();
                    if !client.subscribe(&wanted) {
                        return Err(ConnectionProblem::Closed.into());
                    }
                }
                // The clients have matched the answer to the request and
                // checked that it answers every filter.
                Event::Subscribed(grants) => return Ok(grants),
                // Retained messages can come before the answer.
                Event::Published(_) | Event::Unusable => {}
            }
        }
    }

    async fn connect(&mut self) -> Result<Stream, ProbeReason> {
        let url = &self.target.profile.url;
        let found = lookup_host((url.host(), url.port())).await;
        let addresses: Vec<_> = found.map_err(|_| ConnectionProblem::Unreachable)?.collect();

        self.stage = ProbeStage::Connect;
        let mut failure = None;
        let mut connected = None;
        for address in addresses {
            match TcpStream::connect(address).await {
                Ok(stream) => {
                    connected = Some(stream);
                    break;
                }
                // "Refused" stands only when every address refuses.
                Err(error) if matches!(failure, None | Some(ConnectionProblem::Refused)) => {
                    failure = Some(io_problem(&error));
                }
                Err(_) => {}
            }
        }
        let stream = connected.ok_or_else(|| failure.unwrap_or(ConnectionProblem::Unreachable))?;
        let _ = stream.set_nodelay(true);

        let stream = match &self.target.tls {
            Some(config) => {
                self.stage = ProbeStage::Tls;
                let name = ServerName::try_from(url.host().to_string());
                let name = name.map_err(|_| ConnectionProblem::Tls)?;
                let handshake = TlsConnector::from(config.clone()).connect(name, Recorded::new(stream));
                match handshake.into_fallible().await {
                    Ok(stream) => Box::new(stream) as Stream,
                    Err((error, stream)) => return Err(not_secured(&error, stream).await),
                }
            }
            None => Box::new(stream),
        };
        if !url.scheme().is_websocket() {
            return Ok(stream);
        }

        self.stage = ProbeStage::Websocket;
        let refused = || ProbeReason::from(ConnectionProblem::WebsocketRejected);
        let mut request = url.to_string().into_client_request().map_err(|_| refused())?;
        request.headers_mut().insert("Sec-WebSocket-Protocol", HeaderValue::from_static("mqtt"));
        let opened = async_tungstenite::tokio::client_async(request, stream).await;
        let (socket, response) = opened.map_err(|error| websocket_failure(&error))?;
        validate_response_headers(&response).map_err(|_| refused())?;
        Ok(Box::new(WsAdapter::new(socket)))
    }
}

/// Why a TLS handshake failed. Only the first line of an HTTP response proves
/// that the server does not speak TLS; other bytes that make no sense can also
/// come from someone in between who wants a connection without encryption.
async fn not_secured(error: &io::Error, mut stream: Recorded<TcpStream>) -> ProbeReason {
    let problem = io_problem(error);
    let tls = error.get_ref().and_then(|inner| inner.downcast_ref::<rustls::Error>());
    if !matches!(tls, Some(rustls::Error::InvalidMessage(InvalidMessage::InvalidContentType))) {
        return problem.into();
    }
    // The alert that rustls sent may already have made the server hang up, so
    // whatever arrived counts.
    let rest = async {
        while !stream.received().contains(&b'\n') && stream.received().len() < FIRST_LINE {
            if !matches!(stream.read(&mut [0; 64]).await, Ok(1..)) {
                break;
            }
        }
    };
    let _ = timeout(FIRST_LINE_LIMIT, rest).await;
    if is_http(&stream.received()) { ProbeReason::NotTls {} } else { problem.into() }
}

/// Whether `bytes` begin with a status line such as `HTTP/1.1 400 Bad Request`.
fn is_http(bytes: &[u8]) -> bool {
    let Some(end) = bytes.iter().position(|byte| *byte == b'\n') else { return false };
    let line = bytes[..end].strip_suffix(b"\r").unwrap_or(&bytes[..end]);
    let status = line.strip_prefix(b"HTTP/1.0 ").or_else(|| line.strip_prefix(b"HTTP/1.1 "));
    let Some((code, reason)) = status.and_then(|status| status.split_at_checked(3)) else {
        return false;
    };
    matches!(code[0], b'1'..=b'5')
        && code.iter().all(u8::is_ascii_digit)
        && (reason.is_empty() || reason[0] == b' ')
        && !reason.iter().any(|byte| byte.is_ascii_control() && *byte != b'\t')
}

/// Whether `bytes` are the CONNACK with which a broker that knows only MQTT
/// 3.1.1 refuses a newer client. It has the older format, so the MQTT 5 client
/// cannot read it.
fn refuses_version(bytes: &[u8]) -> bool {
    bytes == [0x20, 2, 0, 1]
}

/// A connection that keeps the first bytes it received.
struct Recorded<S> {
    stream: S,
    first: Arc<Mutex<Vec<u8>>>,
}

impl<S> Recorded<S> {
    fn new(stream: S) -> Self {
        Self { stream, first: Arc::default() }
    }

    fn received(&self) -> MutexGuard<'_, Vec<u8>> {
        self.first.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Recorded<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let before = buffer.filled().len();
        ready!(Pin::new(&mut self.stream).poll_read(context, buffer))?;
        let mut first = self.received();
        let room = FIRST_LINE - first.len();
        let new = &buffer.filled()[before..];
        first.extend_from_slice(&new[..new.len().min(room)]);
        drop(first);
        Poll::Ready(Ok(()))
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Recorded<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        bytes: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.stream).poll_write(context, bytes)
    }

    fn poll_flush(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(context)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(context)
    }
}

#[cfg(test)]
mod tests {
    use super::is_http;

    #[test]
    fn only_a_whole_status_line_counts_as_http() {
        for line in ["HTTP/1.1 400 Bad Request\r\n", "HTTP/1.0 200\r\nServer: x\r\n", "HTTP/1.1 426 \n"] {
            assert!(is_http(line.as_bytes()), "{line:?}");
        }
        for line in [
            "", "HTTP/1.1 400 Bad Request", "HTTP/2 400 Bad\r\n", "HTTP/1.1 4000\r\n", "HTTP/1.1 4x0 Bad\r\n",
            "HTTP/1.1 999 Bad\r\n", "http/1.1 400 Bad\r\n", "SSH-2.0-OpenSSH_9.6\r\n", "HTTP/1.1  400 Bad\r\n",
            "HTTP/1.1 400 B\0d\r\n", " HTTP/1.1 400 Bad\r\n",
        ] {
            assert!(!is_http(line.as_bytes()), "{line:?}");
        }
    }
}
