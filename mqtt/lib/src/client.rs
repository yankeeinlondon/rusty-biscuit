//! Asking a running daemon.
//!
//! [`Client`] has the same methods as the embedded engine's `Handle` and gives
//! the same answers. It starts no daemon and keeps no connection open, so it
//! survives a restart of the daemon.

use std::time::Duration;

use serde::de::DeserializeOwned;
use tokio::time::timeout;
use uuid::Uuid;

use crate::error::{Error, ErrorCode};
use crate::ipc::{Endpoint, ReadError, read_frame, write_frame};
use crate::model::{
    ConnectionPage, Gap, Message, MessageDetail, Page, SilentTopic, Stats, Status, TopicPage,
    WatchBatch,
};
use crate::wire::{
    Answer, ConnectionsQuery, Envelope, ExportQuery, GapsQuery, HistoryQuery, LatestQuery,
    MessageQuery, Request, RequestFrame, SearchQuery, SilentQuery, StatsQuery, StatusQuery,
    TopicsQuery, WatchQuery,
};

/// How long to wait for an answer beyond the time the daemon allows itself.
const GRACE: Duration = Duration::from_secs(5);

/// How long the daemon has to say that it is alive. It may first have to give
/// up on clients that connected and sent nothing, which takes 5 seconds.
const LIVE_LIMIT: Duration = Duration::from_secs(8);

/// A way to query the daemon at an [`Endpoint`]. Dropping the future of a call
/// cancels it.
#[derive(Debug, Clone)]
pub struct Client {
    endpoint: Endpoint,
}

/// Defines the operations that every client may call.
macro_rules! observations {
    ($($(#[$doc:meta])* $name:ident($query:ty) -> $output:ty;)+) => {$(
        $(#[$doc])*
        pub async fn $name(&self, query: &$query) -> Result<Answer<$output>, Error> {
            let frame = RequestFrame::new(Request::from(query.clone()));
            let reply = self.request(&frame).await;
            reply.outcome.map(|data| Answer { data, warnings: reply.warnings })
        }
    )+};
}

impl Client {
    /// A client that has not yet looked for the daemon.
    #[must_use]
    pub fn new(endpoint: Endpoint) -> Self {
        Self { endpoint }
    }

    /// A client for a daemon that is known to be running.
    ///
    /// ## Errors
    ///
    /// Those of [`live`](Self::live).
    pub async fn connect(endpoint: Endpoint) -> Result<Self, Error> {
        let client = Self::new(endpoint);
        client.live().await?;
        Ok(client)
    }

    /// Whether the daemon answers at all. Says nothing about its brokers or its
    /// archive; [`status`](Self::status) does.
    ///
    /// ## Errors
    ///
    /// `mqtt.daemon.unavailable` when nothing answers, and `mqtt.path.unsafe`
    /// when the endpoint cannot be trusted.
    pub async fn live(&self) -> Result<(), Error> {
        let reply = timeout(LIVE_LIMIT, self.exchange(&[])).await.map_err(|_| no_answer())??;
        if reply.is_empty() { Ok(()) } else { Err(misbehaving()) }
    }

    /// Send any request. A failure to reach the daemon is reported in the
    /// reply too, so the caller always has the request's ID.
    ///
    /// `T` is the operation's result type, or `serde_json::Value`.
    pub async fn request<T: DeserializeOwned>(&self, frame: &RequestFrame) -> Envelope<T> {
        let limit = frame.request.time_limit() + GRACE;
        let reply = async {
            frame.request.validate()?;
            let reply = self.exchange(&frame.encode()?).await?;
            accept(&reply, frame.request_id)
        };
        timeout(limit, reply).await.unwrap_or_else(|_| Err(no_answer())).unwrap_or_else(|error| {
            Envelope { request_id: frame.request_id, outcome: Err(error), warnings: Vec::new() }
        })
    }

    async fn exchange(&self, body: &[u8]) -> Result<Vec<u8>, Error> {
        let mut stream = self.endpoint.connect().await?;
        // A daemon that refuses a request may answer before it has read it all,
        // so a failed write is not yet the end.
        let _ = write_frame(&mut stream, body).await;
        read_frame(&mut stream).await.map_err(|error| match error {
            ReadError::TooLarge => misbehaving(),
            ReadError::Closed => {
                Error::new(ErrorCode::DaemonUnavailable, "the daemon hung up without answering")
            }
        })
    }

    observations! {
        /// The collector's own condition.
        status(StatusQuery) -> Status;
        /// The state of every configured profile.
        connections(ConnectionsQuery) -> ConnectionPage;
        /// Topics below a prefix, with their latest activity.
        topics(TopicsQuery) -> TopicPage;
        /// The latest message of each matching topic.
        latest(LatestQuery) -> Page<Message>;
        /// Messages that contain a text.
        search(SearchQuery) -> Page<Message>;
        /// The messages of one topic, newest first.
        history(HistoryQuery) -> Page<Message>;
        /// One message by ID.
        message(MessageQuery) -> MessageDetail;
        /// Wait for matching messages to be stored.
        watch(WatchQuery) -> WatchBatch;
        /// Counts over a window.
        stats(StatsQuery) -> Stats;
        /// Topics that have gone quiet.
        silent(SilentQuery) -> Page<SilentTopic>;
        /// Interruptions of collection.
        gaps(GapsQuery) -> Page<Gap>;
        /// One page of an export.
        export(ExportQuery) -> Page<Message>;
    }
}

/// Decode a reply and check that it answers this request. A daemon that could
/// not read the request's ID refuses it under the nil one.
fn accept<T: DeserializeOwned>(reply: &[u8], sent: Uuid) -> Result<Envelope<T>, Error> {
    let reply = Envelope::<T>::decode(reply).map_err(|error| match error.code() {
        ErrorCode::DaemonIncompatible => error,
        _ => misbehaving(),
    })?;
    match (&reply.outcome, reply.request_id) {
        (_, id) if id == sent => Ok(reply),
        (Err(_), id) if id.is_nil() => Ok(Envelope { request_id: sent, ..reply }),
        _ => Err(misbehaving()),
    }
}

fn no_answer() -> Error {
    Error::new(ErrorCode::DaemonUnavailable, "the daemon did not answer in time")
}

/// Whatever answers does not follow the contract, although it may claim to.
fn misbehaving() -> Error {
    Error::new(ErrorCode::DaemonIncompatible, "the daemon's answer does not follow the contract")
}
