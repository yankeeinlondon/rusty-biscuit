//! The dispatch loop's read-ahead over the LSP transport.
//!
//! `lsp-server`'s stdio transport hands messages over through a channel of
//! capacity zero, so a loop that received from it directly could never see
//! the message after the one it is handling. A pump thread moves messages
//! into a bounded channel instead, and the loop admits them into a queue it
//! can look through, which is how a request's cancellation is seen before
//! the request runs.
//!
//! ```text
//! transport ──▶ pump thread ──▶ bounded channel ──fill──▶ admitted ──next──▶ dispatch
//! ```
//!
//! At most `2 * INBOX_CAPACITY + 1` messages are read ahead (the queue, the
//! channel, and the one the pump holds); past that the pump blocks, and the
//! transport with it.

use std::collections::VecDeque;
use std::thread::JoinHandle;

use crossbeam_channel::{Receiver, Sender};
use lsp_server::{Message, Notification, RequestId};
use lsp_types::notification::{Cancel, Notification as _};
use lsp_types::{CancelParams, NumberOrString};

use crate::router::StartupEvent;

/// The most messages the admitted queue and the pump's channel each hold.
const INBOX_CAPACITY: usize = 32;

/// Messages read ahead of dispatch. Dropping it stops and joins the pump.
pub(crate) struct Inbox {
    receiver: Receiver<Message>,
    admitted: VecDeque<Message>,
    pump: Option<Pump>,
}

/// The pump thread and the channel whose disconnection stops it.
struct Pump {
    stop: Sender<()>,
    thread: JoinHandle<()>,
}

impl Default for Inbox {
    /// An inbox with no pump, which never receives anything.
    fn default() -> Self {
        Self { receiver: crossbeam_channel::never(), admitted: VecDeque::new(), pump: None }
    }
}

impl Inbox {
    /// Starts pumping `transport`. With `admissions`, the pump reports each
    /// request and notification there as
    /// [`StartupEvent::InboxAdmitted`], once the loop can see it.
    pub(crate) fn start(transport: Receiver<Message>, admissions: Option<Sender<StartupEvent>>) -> Self {
        let (sender, receiver) = crossbeam_channel::bounded(INBOX_CAPACITY);
        let (stop, stopped) = crossbeam_channel::bounded(0);
        let thread = std::thread::Builder::new()
            .name("dmls-inbox".to_string())
            .spawn(move || pump(&transport, &sender, &stopped, admissions.as_ref()))
            .expect("spawn the inbox thread");
        Self { receiver, admitted: VecDeque::new(), pump: Some(Pump { stop, thread }) }
    }

    /// Admits messages already received, up to the queue's capacity.
    pub(crate) fn fill(&mut self) {
        while self.admitted.len() < INBOX_CAPACITY {
            // A disconnect is reported by the loop's blocking receive, once
            // everything admitted before it has been dispatched.
            let Ok(message) = self.receiver.try_recv() else { return };
            self.admitted.push_back(message);
        }
    }

    /// The oldest admitted message.
    pub(crate) fn next_admitted(&mut self) -> Option<Message> {
        self.admitted.pop_front()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.admitted.is_empty()
    }

    /// Where messages not yet admitted arrive, for a blocking receive once
    /// [`next_admitted`](Self::next_admitted) has none. Disconnects when the
    /// pump ends.
    pub(crate) fn receiver(&self) -> &Receiver<Message> {
        &self.receiver
    }

    /// Admits what has been received, then removes and returns every admitted
    /// cancellation of the request `id`.
    pub(crate) fn take_cancellations(&mut self, id: &RequestId) -> Vec<Notification> {
        self.fill();
        let (cancellations, rest) = std::mem::take(&mut self.admitted)
            .into_iter()
            .partition::<VecDeque<_>, _>(|message| cancels(message, id));
        self.admitted = rest;
        cancellations
            .into_iter()
            .filter_map(|message| match message {
                Message::Notification(notification) => Some(notification),
                _ => None,
            })
            .collect()
    }
}

impl Drop for Inbox {
    fn drop(&mut self) {
        if let Some(Pump { stop, thread }) = self.pump.take() {
            drop(stop);
            let _ = thread.join();
        }
    }
}

/// The request a `$/cancelRequest` notification's params name.
pub(crate) fn cancelled_request(params: &serde_json::Value) -> Option<RequestId> {
    let params: CancelParams = serde_json::from_value(params.clone()).ok()?;
    Some(match params.id {
        NumberOrString::Number(number) => RequestId::from(number),
        NumberOrString::String(string) => RequestId::from(string),
    })
}

fn cancels(message: &Message, id: &RequestId) -> bool {
    matches!(message, Message::Notification(notification)
        if notification.method == Cancel::METHOD
            && cancelled_request(&notification.params).as_ref() == Some(id))
}

/// Forwards messages until `exit` is forwarded, either end disconnects, or
/// the inbox stops it. Waits for the stop on both channel operations, so the
/// thread can be joined whatever it is blocked on.
fn pump(
    transport: &Receiver<Message>,
    inbox: &Sender<Message>,
    stopped: &Receiver<()>,
    admissions: Option<&Sender<StartupEvent>>,
) {
    loop {
        let message = crossbeam_channel::select! {
            recv(transport) -> message => match message {
                Ok(message) => message,
                Err(_) => return,
            },
            recv(stopped) -> _ => return,
        };
        let method = match &message {
            Message::Request(request) => Some(request.method.clone()),
            Message::Notification(notification) => Some(notification.method.clone()),
            Message::Response(_) => None,
        };
        // Nothing follows `exit`: the stdio reader stops there too.
        let last = matches!(&message, Message::Notification(notification) if notification.method == "exit");
        crossbeam_channel::select! {
            send(inbox, message) -> sent => if sent.is_err() { return },
            recv(stopped) -> _ => return,
        }
        if let (Some(admissions), Some(method)) = (admissions, method) {
            let _ = admissions.send(StartupEvent::InboxAdmitted { method });
        }
        if last {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use crossbeam_channel::RecvTimeoutError;
    use lsp_server::{Connection, Request};
    use serde_json::{Value, json};

    use super::*;

    const BOUND: Duration = Duration::from_secs(10);

    fn notification(method: &str, params: Value) -> Message {
        Message::Notification(Notification::new(method.to_string(), params))
    }

    fn numbered(number: usize) -> Message {
        notification("test/numbered", json!(number))
    }

    fn number(message: &Message) -> u64 {
        match message {
            Message::Notification(notification) => notification.params.as_u64().expect("a numbered message"),
            other => panic!("not a numbered message: {other:?}"),
        }
    }

    /// Waits until the pump has put `count` messages where `fill` can see
    /// them.
    fn wait_for_admissions(events: &Receiver<StartupEvent>, count: usize) {
        for _ in 0..count {
            let event = events.recv_timeout(BOUND).expect("the pump forwards the message");
            assert!(matches!(event, StartupEvent::InboxAdmitted { .. }), "{event:?}");
        }
    }

    fn started() -> (Inbox, Connection, Receiver<StartupEvent>) {
        let (server, client) = Connection::memory();
        let (events_tx, events) = crossbeam_channel::unbounded();
        (Inbox::start(server.receiver, Some(events_tx)), client, events)
    }

    #[test]
    fn read_ahead_is_bounded_and_keeps_message_order() {
        let (mut inbox, client, events) = started();
        let total = 2 * INBOX_CAPACITY + 10;
        for index in 0..total {
            client.sender.send(numbered(index)).unwrap();
        }

        // The channel fills and the pump blocks on the next message.
        wait_for_admissions(&events, INBOX_CAPACITY);
        assert_eq!(events.recv_timeout(Duration::from_millis(50)), Err(RecvTimeoutError::Timeout));
        assert_eq!(inbox.receiver.len(), INBOX_CAPACITY);

        // Draining it admits a full queue and lets the pump fill it again,
        // and no further.
        inbox.fill();
        assert_eq!(inbox.admitted.len(), INBOX_CAPACITY);
        wait_for_admissions(&events, INBOX_CAPACITY);
        inbox.fill();
        assert_eq!(inbox.admitted.len(), INBOX_CAPACITY);
        assert_eq!(inbox.receiver.len(), INBOX_CAPACITY);
        assert_eq!(events.recv_timeout(Duration::from_millis(50)), Err(RecvTimeoutError::Timeout));

        let received: Vec<u64> = (0..total)
            .map(|_| {
                let message = inbox
                    .next_admitted()
                    .unwrap_or_else(|| inbox.receiver().recv_timeout(BOUND).expect("the message arrives"));
                number(&message)
            })
            .collect();
        assert_eq!(received, (0..total as u64).collect::<Vec<_>>());
    }

    /// Drops `inbox` on another thread, so a pump that cannot be joined fails
    /// the test instead of hanging it.
    fn assert_stops(inbox: Inbox) {
        let (done_tx, done) = crossbeam_channel::bounded(1);
        std::thread::spawn(move || {
            drop(inbox);
            let _ = done_tx.send(());
        });
        done.recv_timeout(BOUND).expect("the pump is joined");
    }

    #[test]
    fn stopping_joins_a_pump_blocked_on_its_send() {
        let (inbox, client, events) = started();
        for index in 0..INBOX_CAPACITY + 1 {
            client.sender.send(numbered(index)).unwrap();
        }
        wait_for_admissions(&events, INBOX_CAPACITY);
        // The last message has left the transport, so the pump holds it.
        while !client.sender.is_empty() {
            std::thread::yield_now();
        }
        assert_stops(inbox);
        // The pump dropped its transport end with it.
        assert!(client.sender.send(numbered(0)).is_err());
    }

    #[test]
    fn stopping_joins_a_pump_waiting_for_a_message() {
        let (inbox, client, _events) = started();
        assert_stops(inbox);
        assert!(client.sender.send(numbered(0)).is_err());
    }

    #[test]
    fn a_disconnect_follows_the_messages_before_it() {
        let (mut inbox, client, events) = started();
        client.sender.send(numbered(1)).unwrap();
        wait_for_admissions(&events, 1);
        drop(client);
        assert_eq!(inbox.receiver().recv_timeout(BOUND).map(|message| number(&message)).unwrap(), 1);
        assert!(matches!(inbox.receiver().recv_timeout(BOUND), Err(RecvTimeoutError::Disconnected)));
        inbox.fill();
        assert!(inbox.next_admitted().is_none());
    }

    #[test]
    fn the_pump_ends_after_forwarding_exit() {
        let (inbox, client, _events) = started();
        client.sender.send(notification("exit", Value::Null)).unwrap();
        let _ = client.sender.send(numbered(1));
        let Message::Notification(exit) = inbox.receiver().recv_timeout(BOUND).unwrap() else {
            panic!("`exit` is forwarded");
        };
        assert_eq!(exit.method, "exit");
        assert!(matches!(inbox.receiver().recv_timeout(BOUND), Err(RecvTimeoutError::Disconnected)));
    }

    #[test]
    fn taking_cancellations_removes_only_those_of_the_request() {
        let (mut inbox, client, events) = started();
        let cancel = |id: Value| notification("$/cancelRequest", json!({ "id": id }));
        let messages = [
            cancel(json!(7)),
            numbered(1),
            cancel(json!("7")),
            cancel(json!(7)),
            cancel(json!(8)),
            notification("$/cancelRequest", json!({})),
            Message::Request(Request::new(RequestId::from(7), "textDocument/hover".to_string(), Value::Null)),
        ];
        for message in messages {
            client.sender.send(message).unwrap();
        }
        wait_for_admissions(&events, 7);

        let taken = inbox.take_cancellations(&RequestId::from(7));
        assert_eq!(taken.iter().map(|taken| &taken.params["id"]).collect::<Vec<_>>(), [&json!(7), &json!(7)]);
        let left: Vec<String> = std::iter::from_fn(|| inbox.next_admitted())
            .map(|message| match message {
                Message::Notification(notification) => format!("{} {}", notification.method, notification.params),
                Message::Request(request) => request.method,
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            left,
            [
                "test/numbered 1",
                "$/cancelRequest {\"id\":\"7\"}",
                "$/cancelRequest {\"id\":8}",
                "$/cancelRequest {}",
                "textDocument/hover",
            ]
        );
    }
}
