//! What the engine does with a connection, whichever MQTT version it speaks.

use std::future::{Ready, ready};
use std::io;
use std::sync::{Arc, Mutex, PoisonError};
use std::sync::atomic::{AtomicBool, Ordering};

use async_tungstenite::tungstenite;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpStream;
use tokio::sync::Notify;

use super::{Event, Failure, Outgoing, io_problem, v4, v5};
use crate::error::ConnectionProblem;
use crate::model::GapReason;
use crate::profile::{BrokerUrl, Subscription};

/// State shared by the two halves of a connection and its acknowledgements.
#[derive(Debug, Default)]
pub(super) struct Link {
    /// This side asked to disconnect.
    closing: AtomicBool,
    /// An acknowledgement could not be queued.
    overflow: Notify,
}

impl Link {
    pub fn is_closing(&self) -> bool {
        self.closing.load(Ordering::Relaxed)
    }
}

/// The sending half. Nothing here waits for the network.
pub(crate) struct Client {
    pub(super) requests: Requests,
    pub(super) link: Arc<Link>,
}

#[derive(Debug, Clone)]
pub(super) enum Requests {
    V4(mqtt311::AsyncClient),
    V5(mqtt5::AsyncClient),
}

impl Client {
    /// Ask for every filter in one packet, so one answer settles them all.
    /// `false` when the connection cannot take the request.
    pub fn subscribe(&self, subscriptions: &[&Subscription]) -> bool {
        match &self.requests {
            Requests::V4(client) => client.try_subscribe_many(v4::filters(subscriptions)).is_ok(),
            Requests::V5(client) => client.try_subscribe_many(v5::filters(subscriptions)).is_ok(),
        }
    }

    /// Send a message on this connection, or not at all.
    pub fn publish(&self, message: Outgoing) -> Result<Notice, Unsent> {
        let sent = match &self.requests {
            Requests::V4(client) => v4::publish(client, message).map(Notice::V4),
            Requests::V5(client) => v5::publish(client, message).map(Notice::V5),
        };
        sent.ok_or(Unsent::NoConnection)
    }

    /// Say goodbye once the acknowledgements already queued are sent. The
    /// events then end with [`End::Closed`]. `false` when there is no room to.
    pub fn close(&self) -> bool {
        self.link.closing.store(true, Ordering::Relaxed);
        match &self.requests {
            Requests::V4(client) => client.try_disconnect().is_ok(),
            Requests::V5(client) => client.try_disconnect().is_ok(),
        }
    }

    /// Wait until an acknowledgement is lost because too many were queued. The
    /// broker redelivers such a message only on a new connection.
    pub async fn overflowed(&self) {
        self.link.overflow.notified().await;
    }
}

/// Why a message was certainly not sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unsent {
    /// The connection it was meant for has ended or cannot take it.
    NoConnection,
    /// The broker said beforehand that it refuses such a message.
    Refused { reason_code: u8 },
}

/// Tells what became of one message.
#[derive(Debug)]
pub(crate) enum Notice {
    V4(mqtt311::PublishNotice),
    V5(mqtt5::PublishNotice),
}

/// What became of a message that was handed to a connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fate {
    /// QoS 0: written to the network.
    Sent,
    Acknowledged,
    /// Acknowledged by a broker that knew of no subscriber.
    NoSubscribers,
    Refused { reason_code: u8 },
    /// The connection ended first. The broker may or may not have it.
    Unknown,
}

impl Notice {
    pub async fn fate(self) -> Fate {
        match self {
            Notice::V4(notice) => v4::fate(notice).await,
            Notice::V5(notice) => v5::fate(notice).await,
        }
    }
}

/// Permission to tell the broker that a message is safe.
///
/// It belongs to the connection that delivered the message. Once that
/// connection is gone, sending does nothing: the broker redelivers the message
/// under a new identifier, and the old one may already mean something else.
#[derive(Debug)]
pub(crate) struct Ack {
    pub(super) token: Token,
    pub(super) link: Arc<Link>,
}

#[derive(Debug)]
pub(super) enum Token {
    V4(mqtt311::AsyncClient, mqtt311::ManualAck),
    V5(mqtt5::AsyncClient, mqtt5::ManualAck),
}

impl Ack {
    pub fn send(self) {
        let full = match self.token {
            Token::V4(client, ack) => {
                matches!(client.try_manual_ack(ack), Err(mqtt311::ClientError::RequestChannelFull(_)))
            }
            Token::V5(client, ack) => {
                matches!(client.try_manual_ack(ack), Err(mqtt5::ClientError::RequestChannelFull(_)))
            }
        };
        if full {
            self.link.overflow.notify_one();
        }
    }
}

/// The receiving half. Polling it is what drives the network.
pub(crate) enum Events {
    V4(Box<v4::Source>),
    V5(Box<v5::Source>),
}

/// Why the events ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum End {
    /// The disconnect this side asked for is complete.
    Closed,
    Failed {
        failure: Failure,
        /// Set when a message was received but could not be read.
        loss: Option<GapReason>,
    },
}

impl End {
    pub(super) fn lost(problem: ConnectionProblem, reason: GapReason) -> Self {
        End::Failed { failure: problem.into(), loss: Some(reason) }
    }
}

impl<T: Into<Failure>> From<T> for End {
    fn from(failure: T) -> Self {
        End::Failed { failure: failure.into(), loss: None }
    }
}

impl Events {
    /// Wait for the broker's next act. After an error, call it no more.
    ///
    /// Dropping the future part-way can lose data already read, so keep it
    /// across other work.
    pub async fn next(&mut self) -> Result<Event, End> {
        match self {
            Events::V4(source) => source.next().await,
            Events::V5(source) => source.next().await,
        }
    }
}

/// `host:port` when the host is an IPv6 address. Both clients join the two
/// without brackets, which only names and IPv4 addresses survive.
pub(super) fn ipv6_address(url: &BrokerUrl) -> Option<String> {
    url.host().contains(':').then(|| format!("[{}]:{}", url.host(), url.port()))
}

pub(super) trait ReadWrite: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> ReadWrite for T {}

/// A connection that is ready for MQTT, with TLS and WebSocket already on it.
pub(super) type Stream = Box<dyn ReadWrite>;

/// Gives a client `stream` for its first connection, and none for another.
pub(super) fn once<Options>(
    stream: Stream,
) -> impl Fn(String, Options) -> Ready<io::Result<Stream>> + Send + Sync + 'static {
    let stream = Mutex::new(Some(stream));
    move |_, _| {
        let stream = stream.lock().unwrap_or_else(PoisonError::into_inner).take();
        ready(stream.ok_or_else(|| io::ErrorKind::NotConnected.into()))
    }
}

pub(super) async fn connect(address: String) -> std::io::Result<TcpStream> {
    TcpStream::connect(address).await
}

/// Classify a failed read or write on a connection. A WebSocket hides its own
/// errors in that of the stream.
pub(super) fn io_failure(error: &std::io::Error) -> End {
    use tungstenite::error::ProtocolError::ResetWithoutClosingHandshake;
    match error.get_ref().and_then(|inner| inner.downcast_ref::<tungstenite::Error>()) {
        None => io_problem(error).into(),
        Some(tungstenite::Error::Capacity(_)) => {
            End::lost(ConnectionProblem::Oversize, GapReason::Oversize)
        }
        Some(
            tungstenite::Error::ConnectionClosed
            | tungstenite::Error::AlreadyClosed
            | tungstenite::Error::Protocol(ResetWithoutClosingHandshake),
        ) => ConnectionProblem::Closed.into(),
        Some(_) => End::lost(ConnectionProblem::Protocol, GapReason::Malformed),
    }
}

pub(super) fn websocket_failure(error: &tungstenite::Error) -> Failure {
    let problem = match error {
        tungstenite::Error::Http(response) => {
            return Failure::Connection {
                problem: ConnectionProblem::WebsocketRejected,
                http_status: Some(response.status().as_u16()),
            };
        }
        tungstenite::Error::Io(error) => io_problem(error),
        tungstenite::Error::ConnectionClosed | tungstenite::Error::AlreadyClosed => {
            ConnectionProblem::Closed
        }
        tungstenite::Error::Protocol(tungstenite::error::ProtocolError::ResetWithoutClosingHandshake) => {
            ConnectionProblem::Closed
        }
        tungstenite::Error::Capacity(_) => ConnectionProblem::Oversize,
        _ => ConnectionProblem::WebsocketRejected,
    };
    problem.into()
}
