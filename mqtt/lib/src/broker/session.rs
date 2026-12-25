//! What the engine does with a connection, whichever MQTT version it speaks.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use async_tungstenite::tungstenite;
use tokio::net::TcpStream;
use tokio::sync::Notify;

use super::{Event, Failure, io_problem, v4, v5};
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

pub(super) async fn connect(address: String) -> std::io::Result<TcpStream> {
    TcpStream::connect(address).await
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
