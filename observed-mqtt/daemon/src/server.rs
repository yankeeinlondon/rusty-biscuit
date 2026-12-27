//! Serving local clients.
//!
//! Each connection carries one request and one reply. Every step has a time
//! limit and every resource a cap, so that no client can hold up collection,
//! the other clients, or a stop.

use std::sync::Arc;
use std::time::Duration;

use observed_mqtt::engine::Handle;
use observed_mqtt::ipc::{Listener, ReadError, ServerStream, discard, read_frame, write_frame};
use observed_mqtt::secret::ControlToken;
use observed_mqtt::wire::{Answer, Envelope, MAX_FRAME_BYTES, Request, RequestFrame};
use observed_mqtt::{Error, ErrorCode, Violation};
use serde::Serialize;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::sync::{Semaphore, watch};
use tokio::task::JoinSet;
use tokio::time::timeout;
use tracing::{debug, warn};
use uuid::Uuid;

#[cfg(test)]
mod tests;

/// Bounds on what clients may use.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Connections open at once. More wait to be accepted.
    pub streams: usize,
    /// How many of those may run a query. The rest are kept for health checks.
    pub queries: usize,
    /// How long a client has to send its request.
    pub read: Duration,
    /// How long a client has to take its reply.
    pub write: Duration,
    /// How long open connections may take to finish once the daemon stops.
    pub farewell: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            streams: 64,
            queries: 56,
            read: Duration::from_secs(5),
            write: Duration::from_secs(5),
            farewell: Duration::from_secs(3),
        }
    }
}

/// Serve clients until `stopping` becomes true, then let the open connections
/// finish. The endpoint is gone before the last of them is.
pub async fn serve(
    mut listener: Listener,
    handle: Handle,
    limits: Limits,
    mut stopping: watch::Receiver<bool>,
) {
    let session = Session {
        handle,
        limits,
        queries: Arc::new(Semaphore::new(limits.queries)),
        stopping: stopping.clone(),
    };
    let streams = Arc::new(Semaphore::new(limits.streams));
    let mut open = JoinSet::new();
    loop {
        let accept = async {
            let place = Arc::clone(&streams).acquire_owned().await;
            (place, listener.accept().await)
        };
        let (place, accepted) = tokio::select! {
            // An error means that the daemon is gone, which is also a stop.
            _ = stopping.wait_for(|stopping| *stopping) => break,
            Some(_) = open.join_next() => continue,
            accepted = accept => accepted,
        };
        match accepted {
            Ok(stream) => {
                let session = session.clone();
                open.spawn(async move {
                    let _place = place;
                    session.converse(stream).await;
                });
            }
            Err(error) => {
                warn!(%error, "a client was not accepted");
                // When the system is out of resources, the next try fails too.
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
        }
    }
    drop(listener);
    let finish = async { while open.join_next().await.is_some() {} };
    if timeout(limits.farewell, finish).await.is_err() {
        open.shutdown().await;
    }
}

#[derive(Clone)]
struct Session {
    handle: Handle,
    limits: Limits,
    queries: Arc<Semaphore>,
    stopping: watch::Receiver<bool>,
}

impl Session {
    async fn converse(mut self, mut stream: ServerStream) {
        let read = tokio::select! {
            read = timeout(self.limits.read, read_frame(&mut stream)) => read,
            _ = self.stopping.wait_for(|stopping| *stopping) => return,
        };
        let reply = match read {
            Ok(Ok(body)) if body.is_empty() => Vec::new(),
            Ok(Ok(body)) => match self.answer(&body, &mut stream).await {
                Some(reply) => reply,
                None => return debug!("a client hung up before its answer was ready"),
            },
            Ok(Err(ReadError::TooLarge)) => {
                let max = MAX_FRAME_BYTES as i64;
                refusal(Uuid::nil(), Error::request(None, Violation::OutOfRange { min: 1, max }))
            }
            Ok(Err(ReadError::Closed)) => return,
            Err(_) => return debug!("a client connected and sent no request in time"),
        };
        let deliver = async {
            write_frame(&mut stream, &reply).await?;
            stream.shutdown().await?;
            // The client hangs up when it has the reply. Closing before that
            // could lose it.
            tokio::io::copy(&mut stream, &mut tokio::io::sink()).await
        };
        if timeout(self.limits.write, deliver).await.is_err() {
            debug!("a client did not take its answer in time");
            discard(stream);
        }
    }

    /// The reply to a request, or `None` when the client hung up.
    async fn answer(&self, body: &[u8], stream: &mut ServerStream) -> Option<Vec<u8>> {
        let frame = match RequestFrame::decode(body) {
            Ok(frame) => frame,
            Err(refused) => return Some(refusal(refused.request_id.unwrap_or_default(), refused.error)),
        };
        let id = frame.request_id;
        let _place = match (&frame.request, self.queries.try_acquire()) {
            (Request::Status(_), place) => place.ok(),
            (_, Ok(place)) => Some(place),
            (_, Err(_)) => {
                let busy = Error::new(ErrorCode::DaemonBusy, "the daemon is serving too many requests");
                return Some(refusal(id, busy));
            }
        };
        tokio::select! {
            reply = self.dispatch(frame) => Some(reply),
            // One request per connection, so anything that arrives now is the
            // end of it or a client that does not follow the contract. It stops
            // a query, but not a change to a broker that has begun.
            _ = stream.read_u8() => None,
        }
    }

    async fn dispatch(&self, frame: RequestFrame) -> Vec<u8> {
        let RequestFrame { request_id: id, request, control_token } = frame;
        let token = control_token.as_ref();
        if request.operation().is_control() {
            // It keeps its own time, to be able to say what became of it.
            return reply(id, self.handle.control(id, token, request).await);
        }
        let limit = request.time_limit();
        timeout(limit, self.query(id, token, &request)).await.unwrap_or_else(|_| {
            refusal(id, Error::new(ErrorCode::QueryTimeout, "the query ran out of time"))
        })
    }

    async fn query(&self, id: Uuid, token: Option<&ControlToken>, request: &Request) -> Vec<u8> {
        let handle = &self.handle;
        match request {
            Request::Status(query) => reply(id, handle.status_as(query, token).await),
            Request::Connections(query) => reply(id, handle.connections(query).await),
            Request::Topics(query) => reply(id, handle.topics(query).await),
            Request::Latest(query) => reply(id, handle.latest(query).await),
            Request::Search(query) => reply(id, handle.search(query).await),
            Request::History(query) => reply(id, handle.history(query).await),
            Request::Message(query) => reply(id, handle.message(query).await),
            Request::Watch(query) => reply(id, handle.watch(query).await),
            Request::Stats(query) => reply(id, handle.stats(query).await),
            Request::Silent(query) => reply(id, handle.silent(query).await),
            Request::Gaps(query) => reply(id, handle.gaps(query).await),
            Request::Export(query) => reply(id, handle.export(query).await),
            Request::Connect(_)
            | Request::Disconnect(_)
            | Request::Publish(_)
            | Request::ClearRetained(_) => unreachable!("control is not a query"),
        }
    }
}

fn reply<T: Serialize>(request_id: Uuid, result: Result<Answer<T>, Error>) -> Vec<u8> {
    let envelope = match result {
        Ok(Answer { data, warnings }) => Envelope { request_id, outcome: Ok(data), warnings },
        Err(error) => return refusal(request_id, error),
    };
    envelope.encode().unwrap_or_else(|error| refusal(request_id, error))
}

fn refusal(request_id: Uuid, error: Error) -> Vec<u8> {
    let envelope = Envelope::<()> { request_id, outcome: Err(error), warnings: Vec::new() };
    envelope.encode().expect("an error is far smaller than a frame")
}
