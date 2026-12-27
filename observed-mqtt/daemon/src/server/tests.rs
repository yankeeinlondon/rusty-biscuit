//! The server with a real engine, a scripted broker, and short limits.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Instant;

use observed_mqtt::Client;
use observed_mqtt::Config;
use observed_mqtt::engine::{Engine, Options};
use observed_mqtt::ipc::{ClientStream, Endpoint};
use observed_mqtt::model::{ConnectionState, StopReason};
use observed_mqtt::time::Timestamp;
use observed_mqtt::wire::{Operation, RequestOrigin, StatusQuery};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::task::JoinHandle;

use super::*;
use broker::{Broker, LIMIT, Peer, Sent, qos0, qos1, within};

#[allow(dead_code)]
#[path = "../../../lib/tests/common/broker.rs"]
mod broker;
#[path = "../../../lib/tests/common/private_temp.rs"]
mod private_temp;

const SHORT: Duration = Duration::from_millis(100);

/// Generous, except where a test shortens one to see it take effect.
fn patient() -> Limits {
    Limits { read: LIMIT, write: LIMIT, ..Limits::default() }
}

fn args<T: DeserializeOwned>(arguments: Value) -> T {
    serde_json::from_value(arguments).unwrap()
}

struct Rig {
    endpoint: Endpoint,
    client: Client,
    engine: Engine,
    stopping: watch::Sender<bool>,
    server: JoinHandle<()>,
    broker: Broker,
    peer: Peer,
    now: Arc<AtomicI64>,
    dir: TempDir,
}

impl Rig {
    /// A daemon whose profile `venice` is subscribed to everything.
    async fn new(limits: Limits) -> Self {
        let dir = private_temp::private_temp();
        let broker = Broker::new().await;
        let config = config(dir.path(), &broker);
        let endpoint = Endpoint::new(&config.runtime_dir).unwrap();
        let listener = endpoint.claim().unwrap().listen().unwrap();
        // A clock that a test moves by hand makes two answers comparable.
        let now = Arc::new(AtomicI64::new(Timestamp::now().as_micros()));
        let clock = now.clone();
        let mut options = Options::new(config.storage);
        options.clock =
            Arc::new(move || Timestamp::from_micros(clock.load(Ordering::Relaxed)).unwrap());
        options.store.free_space = Arc::new(|_| Ok(1 << 50));
        let engine = Engine::start_with(config, options).await.unwrap();
        let (stopping, stopped) = watch::channel(false);
        let server = tokio::spawn(serve(listener, engine.handle(), limits, stopped));
        let peer = broker.serve().await;
        let client = Client::new(endpoint.clone());
        let rig = Self { endpoint, client, engine, stopping, server, broker, peer, now, dir };
        rig.until(|state| state == ConnectionState::Ready).await;
        rig
    }

    async fn until(&self, expected: impl Fn(ConnectionState) -> bool) {
        let started = Instant::now();
        let query = args(json!({}));
        while !expected(self.engine.handle().connections(&query).await.unwrap().data.items[0].state) {
            assert!(started.elapsed() < LIMIT, "the profile never got there");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }

    /// Publish and wait until everything is stored.
    async fn store(&mut self, messages: &[(&str, &[u8])]) {
        for (topic, payload) in messages {
            self.peer.publish(qos0(topic, payload)).await;
        }
        let started = Instant::now();
        while self.engine.handle().activity().stored < messages.len() as u64 {
            assert!(started.elapsed() < LIMIT, "messages were not stored");
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
        // A window ends just before the present.
        self.now.fetch_add(1_000_000, Ordering::Relaxed);
    }

    async fn raw(&self, body: &[u8]) -> ClientStream {
        let mut stream = within("connecting", self.endpoint.connect()).await.unwrap();
        write_frame(&mut stream, body).await.unwrap();
        stream
    }

    /// Send any bytes as a request and return the reply.
    async fn ask(&self, body: &[u8]) -> Value {
        let mut stream = self.raw(body).await;
        let reply = within("a reply", read_frame(&mut stream)).await.unwrap();
        serde_json::from_slice(&reply).unwrap()
    }
}

fn config(dir: &Path, broker: &Broker) -> Config {
    let path = dir.join("mqtt.toml");
    let text = format!(
        "version = 1\ndata_dir = 'data'\nruntime_dir = 'run'\n[[profiles]]\nid = 'venice'\n\
         url = '{}'\nprotocol = '3.1.1'\nclient_id = 'rb-venice'\n\
         subscriptions = [{{ filter = '#', qos = 1 }}]\n",
        broker.url()
    );
    std::fs::write(&path, text).unwrap();
    let config = Config::load(&path).unwrap();
    config.prepare_directories().unwrap();
    config
}

const ID: &str = "2da691f2-048c-4dfe-b646-e6f2a715fc28";

fn request(op: &str, args: Value) -> Vec<u8> {
    let frame = json!({ "version": 2, "request_id": ID, "origin": "cli", "op": op, "args": args });
    serde_json::to_vec(&frame).unwrap()
}

/// Each operation answers a client exactly as it answers an embedding program.
#[tokio::test]
async fn every_observation_gives_a_client_the_answer_of_the_engine() {
    let mut rig = Rig::new(patient()).await;
    rig.store(&[("home/a", b"21"), ("home/a", b""), ("home/b", b"\xff\x00"), ("shed", b"on")]).await;
    let handle = rig.engine.handle();
    let mut compared = Vec::new();
    macro_rules! compare {
        ($($name:ident $arguments:tt)+) => {$(
            let query = args(json!($arguments));
            let here = handle.$name(&query).await;
            let there = rig.client.$name(&query).await;
            assert_eq!(there, here, stringify!($name));
            assert!(here.is_ok(), "{here:?}");
            compared.push(stringify!($name));
        )+};
    }
    compare! {
        connections {}
        config_identity {}
        topics { "profile": "venice", "prefix": "home/" }
        latest { "profile": "venice", "filter": "home/#" }
        search { "profile": "venice", "query": "ON" }
        history { "profile": "venice", "topic": "home/a", "limit": 1 }
        message { "profile": "venice", "id": "3", "offset": 1 }
        watch { "profile": "venice", "filter": "#", "after_seq": "0", "count": 4 }
        stats { "profile": "venice", "filter": "#" }
        silent { "profile": "venice", "filter": "#", "since": "1h" }
        gaps { "profile": "venice" }
        export { "profile": "venice", "topic": "home/b" }
    }
    let history = args(json!({ "profile": "venice", "topic": "home/a" }));
    assert_eq!(rig.client.history(&history).await.unwrap().data.items.len(), 2);
    // The only field that moves on its own is the uptime.
    let query = args(json!({}));
    let mut here = handle.status(&query).await.unwrap();
    let there = rig.client.status(&query).await.unwrap();
    here.data.uptime_seconds = there.data.uptime_seconds;
    assert_eq!(there, here);
    compared.push("status");

    let mut expected: Vec<&str> = Operation::ALL
        .iter()
        .filter(|operation| !operation.is_mutation())
        .map(|operation| operation.wire_name())
        .collect();
    expected.sort_unstable();
    compared.sort_unstable();
    assert_eq!(compared, expected);
}

#[tokio::test]
async fn an_engine_error_reaches_the_client_unchanged() {
    let rig = Rig::new(patient()).await;
    let query = args(json!({ "profile": "atlantis", "topic": "a" }));
    let there = rig.client.history(&query).await.unwrap_err();
    assert_eq!(there.code(), ErrorCode::ProfileUnknown);
    assert_eq!(there, rig.engine.handle().history(&query).await.unwrap_err());
}

/// A program from before an update may still be running, or be the one that
/// was updated.
#[tokio::test]
async fn a_request_of_another_version_changes_nothing() {
    let mut rig = Rig::new(patient()).await;
    let topic = json!({ "profile": "venice", "topic": "a", "confirm_topic": "a" });
    let mut publish = topic.clone();
    publish["payload"] = json!("on");
    let session = json!({ "profile": "venice" });
    for (op, args) in [
        ("connect", session.clone()),
        ("disconnect", session),
        ("publish", publish),
        ("clear_retained", topic),
    ] {
        let old = json!({
            "version": 1, "request_id": ID, "op": op, "args": args, "control_token": "1".repeat(64),
        });
        let reply = rig.ask(&serde_json::to_vec(&old).unwrap()).await;
        assert_eq!(reply["error"]["code"], "mqtt.daemon.incompatible", "{op}: {reply}");
        assert_eq!(reply["request_id"], ID);
        assert!(reply.get("data").is_none());
    }
    assert_eq!(receipt(&rig, ID.parse().unwrap()).await, Value::Null);
    // The next thing the broker hears is the acknowledgement of a new message.
    rig.peer.publish(qos1(7, "a", b"1")).await;
    assert_eq!(rig.peer.next().await, Sent::Puback(7));
}

fn publish() -> RequestFrame {
    let arguments = json!({ "profile": "venice", "topic": "any/lamp", "payload": "on", "qos": 1 });
    RequestFrame::new(Request::from_arguments(Operation::Publish, arguments).unwrap())
}

async fn receipt(rig: &Rig, id: Uuid) -> Value {
    let status = rig.client.status(&StatusQuery { request_id: Some(id) }).await.unwrap().data;
    serde_json::to_value(status.receipt).unwrap()
}

#[tokio::test]
async fn a_change_is_made_once_and_can_be_looked_up() {
    let mut rig = Rig::new(patient()).await;
    let frame = publish().from_origin(RequestOrigin::Mcp);
    let reply = async { rig.client.request::<Value>(&frame).await.outcome.unwrap() };
    let answer = async {
        let message = rig.peer.published_next().await;
        assert_eq!((message.topic.as_str(), &message.payload[..]), ("any/lamp", &b"on"[..]));
        rig.peer.puback(message.id, 0).await;
    };
    let (mut made, ()) = tokio::join!(reply, answer);
    assert_eq!((&made["outcome"], &made["origin"]), (&json!("acknowledged"), &json!("mcp")));
    assert_eq!(made["request_id"], json!(frame.request_id));
    made["kind"] = json!("profile");
    assert_eq!(receipt(&rig, frame.request_id).await, made);

    let again = rig.client.request::<Value>(&frame).await.outcome.unwrap_err();
    assert_eq!(again.code(), ErrorCode::RequestInvalid);
    rig.peer.publish(qos1(7, "a", b"1")).await;
    assert_eq!(rig.peer.next().await, Sent::Puback(7), "nothing else was sent");
}

#[tokio::test]
async fn a_client_that_hangs_up_does_not_stop_its_change() {
    let mut rig = Rig::new(patient()).await;
    let frame = publish();
    let stream = rig.raw(&frame.encode().unwrap()).await;
    let message = rig.peer.published_next().await;
    drop(stream);
    rig.peer.puback(message.id, 0).await;
    let started = Instant::now();
    while receipt(&rig, frame.request_id).await["outcome"] != "acknowledged" {
        assert!(started.elapsed() < LIMIT, "the outcome was never recorded");
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}

/// Whoever asks for a reload must have learned from this very daemon which
/// configuration it runs with, and cannot make it read another one.
#[tokio::test]
async fn a_reload_reaches_only_the_daemon_that_it_names() {
    let mut rig = Rig::new(patient()).await;
    let binding = rig.client.config_identity(&args(json!({}))).await.unwrap().data.binding;
    let path = rig.dir.path().join("mqtt.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    std::fs::write(&path, text.replace("rb-venice", "rb-changed")).unwrap();

    let other = serde_json::from_value(json!("ab".repeat(32))).unwrap();
    let refused = rig.client.reload(other).await;
    assert_eq!(refused.outcome.unwrap_err().code(), ErrorCode::DaemonConfigMismatch);
    for op in ["reload", "config_identity"] {
        let reply = rig.ask(&request(op, json!({ "path": path }))).await;
        assert_eq!(reply["error"]["code"], "mqtt.request.invalid");
        assert!(!reply.to_string().contains("mqtt.toml"), "{reply}");
    }
    let unnamed = rig.ask(&request("reload", json!({}))).await;
    assert_eq!(unnamed["error"]["detail"]["field"], "expected_config", "{unnamed}");
    rig.peer.publish(qos1(7, "a", b"1")).await;
    assert_eq!(rig.peer.next().await, Sent::Puback(7), "the session goes on");

    let reply = rig.client.reload(binding).await;
    let (id, result) = (reply.request_id, reply.outcome.unwrap());
    assert_eq!(result.changed.len(), 1);
    assert_eq!(rig.peer.next().await, Sent::Disconnect);
    assert_eq!(rig.broker.serve().await.connect.client_id, "rb-changed");
    let recorded = receipt(&rig, id).await;
    assert_eq!((&recorded["kind"], &recorded["outcome"]), (&json!("reload"), &json!("applied")));
    assert_eq!(recorded["result"], serde_json::to_value(result).unwrap());
}

/// Once the daemon may have the request, only a publish can have gone out.
#[tokio::test]
async fn a_lost_answer_leaves_only_a_publish_in_doubt() {
    let dir = tempfile::tempdir().unwrap();
    let endpoint = Endpoint::new(&dir.path().join("run")).unwrap();
    let client = Client::new(endpoint.clone());
    let topic = json!({ "profile": "venice", "topic": "a", "confirm_topic": "a" });
    let session = json!({ "profile": "venice" });
    let requests = [
        (publish().request, ErrorCode::PublishUnknown),
        (Request::from_arguments(Operation::ClearRetained, topic).unwrap(), ErrorCode::PublishUnknown),
        (Request::from_arguments(Operation::Connect, session).unwrap(), ErrorCode::DaemonUnavailable),
    ];
    for (request, _) in &requests {
        let absent = client.request::<Value>(&RequestFrame::new(request.clone())).await;
        assert_eq!(absent.outcome.unwrap_err().code(), ErrorCode::DaemonUnavailable, "nobody has it");
    }
    let claim = endpoint.claim().unwrap();
    let mut listener = claim.listen().unwrap();
    for (request, code) in requests {
        let frame = RequestFrame::new(request);
        let hang_up = async {
            // The question that comes before any change.
            let mut stream = listener.accept().await.unwrap();
            let asked: Value = serde_json::from_slice(&read_frame(&mut stream).await.unwrap()).unwrap();
            let identity = json!({
                "version": 2, "request_id": asked["request_id"], "ok": true,
                "data": { "binding": "ab".repeat(32) },
            });
            write_frame(&mut stream, &serde_json::to_vec(&identity).unwrap()).await.unwrap();
            let _ = read_frame(&mut stream).await;
            let mut stream = listener.accept().await.unwrap();
            read_frame(&mut stream).await.unwrap();
        };
        let (reply, ()) = tokio::join!(client.request::<Value>(&frame), hang_up);
        let error = reply.outcome.unwrap_err();
        assert_eq!((reply.request_id, error.code()), (frame.request_id, code));
        if code == ErrorCode::PublishUnknown {
            let detail = serde_json::to_value(error.detail()).unwrap();
            assert_eq!(detail["request_id"], json!(frame.request_id));
        }
    }
}

#[tokio::test]
async fn a_malformed_request_is_refused_with_its_reason() {
    let rig = Rig::new(patient()).await;
    let good = String::from_utf8(request("status", json!({}))).unwrap();
    assert_eq!(rig.ask(good.as_bytes()).await["ok"], true);
    let nil = Uuid::nil().to_string();
    for (from, to, id, code) in [
        ("{", "", nil.as_str(), "mqtt.request.invalid"),
        (r#""args":{}"#, r#""args":{"a":{"b":1,"b":2}}"#, &nil, "mqtt.request.invalid"),
        (r#""args":{}"#, r#""args":{"extra":1}"#, ID, "mqtt.request.invalid"),
        (r#""op":"status""#, r#""op":"reboot""#, ID, "mqtt.request.invalid"),
        (r#""version":2"#, r#""version":3"#, ID, "mqtt.daemon.incompatible"),
        (ID, "nonsense", &nil, "mqtt.request.invalid"),
    ] {
        let bad = good.replacen(from, to, 1);
        assert_ne!(bad, good, "{from:?} is not in the request");
        let reply = rig.ask(bad.as_bytes()).await;
        assert_eq!((&reply["request_id"], &reply["error"]["code"]), (&json!(id), &json!(code)), "{bad}");
    }
    // Only the length is sent. It is refused without waiting for the rest.
    let mut stream = rig.endpoint.connect().await.unwrap();
    stream.write_all(&u32::MAX.to_be_bytes()).await.unwrap();
    let reply = within("a reply", read_frame(&mut stream)).await.unwrap();
    let reply: Value = serde_json::from_slice(&reply).unwrap();
    assert_eq!(reply["error"]["code"], "mqtt.limit.exceeded");
}

/// Whether the daemon has hung up on this client.
async fn is_hung_up(stream: &mut ClientStream) -> bool {
    within("a hang-up", read_frame(stream)).await == Err(ReadError::Closed)
}

#[tokio::test]
async fn a_client_that_sends_nothing_useful_is_hung_up_on() {
    let rig = Rig::new(Limits { streams: 2, read: SHORT, ..patient() }).await;
    let mut silent = rig.endpoint.connect().await.unwrap();
    let mut halfway = rig.endpoint.connect().await.unwrap();
    halfway.write_all(&[0, 0, 0, 9, b'{']).await.unwrap();
    // Both places are taken, so this one waits until they are given up.
    within("a third client", rig.client.live()).await.unwrap();
    assert!(is_hung_up(&mut silent).await && is_hung_up(&mut halfway).await);
}

/// 200 previews make a reply far larger than the buffer between two processes.
#[tokio::test]
async fn a_client_that_does_not_take_its_answer_is_hung_up_on() {
    let mut rig = Rig::new(Limits { streams: 1, write: SHORT, ..patient() }).await;
    let payload = [b'x'; 4096];
    let messages: Vec<(&str, &[u8])> = (0..150).map(|_| ("big", &payload[..])).collect();
    rig.store(&messages).await;
    let query = json!({ "profile": "venice", "topic": "big", "limit": 200 });
    let mut slow = rig.raw(&request("history", query)).await;
    // There is one place, so this waits until the slow client has lost it.
    within("the next client", rig.client.live()).await.unwrap();
    assert!(is_hung_up(&mut slow).await, "the rest of the reply is gone");
}

/// Run `watches` that nothing satisfies, and return once the daemon counts
/// them, which is when one more is refused with `code`.
async fn saturate(rig: &Rig, watches: usize, code: ErrorCode) -> Vec<ClientStream> {
    let query = json!({ "profile": "venice", "filter": "never", "timeout": "30s" });
    let mut running = Vec::new();
    for _ in 0..watches {
        running.push(rig.raw(&request("watch", query.clone())).await);
    }
    until_refused(rig, code).await;
    running
}

/// One more watch, given a moment to be refused.
async fn one_more(rig: &Rig) -> Option<ErrorCode> {
    let query = args(json!({ "profile": "venice", "filter": "never", "timeout": "30s" }));
    let answer = tokio::time::timeout(SHORT, rig.client.watch(&query)).await;
    answer.ok().map(|answer| answer.unwrap_err().code())
}

async fn until_refused(rig: &Rig, code: ErrorCode) {
    let started = Instant::now();
    while one_more(rig).await != Some(code) {
        assert!(started.elapsed() < LIMIT, "never saturated");
    }
}

async fn until_admitted(rig: &Rig) {
    let started = Instant::now();
    while one_more(rig).await.is_some() {
        assert!(started.elapsed() < LIMIT, "a client that left still holds its place");
    }
}

#[tokio::test]
async fn health_is_answered_while_every_query_place_is_taken() {
    let rig = Rig::new(Limits { streams: 4, queries: 1, ..patient() }).await;
    let watches = saturate(&rig, 1, ErrorCode::DaemonBusy).await;
    let history = args(json!({ "profile": "venice", "topic": "a" }));
    let refused = rig.client.history(&history).await.unwrap_err();
    assert!(refused.code() == ErrorCode::DaemonBusy && refused.retryable());
    rig.client.live().await.unwrap();
    assert!(rig.client.status(&StatusQuery { request_id: None }).await.unwrap().data.ready);
    // Neither does a reload wait for somebody else's watch.
    let binding = rig.client.config_identity(&args(json!({}))).await.unwrap().data.binding;
    assert_eq!(rig.client.reload(binding).await.outcome.unwrap().unchanged.len(), 1);
    // Hanging up is enough to cancel a query and free its place.
    drop(watches);
    until_admitted(&rig).await;
    rig.client.history(&history).await.unwrap();
}

#[tokio::test]
async fn a_client_that_hangs_up_frees_its_watch() {
    let mut rig = Rig::new(patient()).await;
    let watches = saturate(&rig, 8, ErrorCode::LimitExceeded).await;
    drop(watches);
    until_admitted(&rig).await;
    // Collection never noticed.
    rig.store(&[("a", b"1")]).await;
    let query = args(json!({ "profile": "venice", "filter": "#", "after_seq": "0", "count": 1 }));
    let batch = rig.client.watch(&query).await.unwrap().data;
    assert_eq!((batch.items.len(), batch.stop), (1, StopReason::Count));
}

#[tokio::test]
async fn a_stop_answers_open_calls_and_removes_the_endpoint() {
    let mut rig = Rig::new(patient()).await;
    let watches = saturate(&rig, 8, ErrorCode::LimitExceeded).await;
    // Has sent nothing, and must not hold up the stop.
    let mut idle = rig.endpoint.connect().await.unwrap();

    rig.stopping.send_replace(true);
    assert!(is_hung_up(&mut idle).await);
    let report = rig.engine.shutdown(Instant::now() + LIMIT).await.unwrap();
    assert!(report.clean);
    for mut stream in watches {
        let reply = within("a reply", read_frame(&mut stream)).await.unwrap();
        let reply: Value = serde_json::from_slice(&reply).unwrap();
        assert_eq!(reply["error"]["code"], "mqtt.daemon.unavailable");
    }
    within("the server", &mut rig.server).await.unwrap();
    let gone = rig.client.live().await.unwrap_err();
    assert_eq!(gone.code(), ErrorCode::DaemonUnavailable);
    assert_eq!(rig.peer.next().await, Sent::Disconnect);
    rig.endpoint.claim().unwrap().listen().unwrap();
    drop(rig.broker);
}
