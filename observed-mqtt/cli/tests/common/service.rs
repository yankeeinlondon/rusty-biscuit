//! The real engine and the real server of `mqttd`, inside the test, with a
//! clock that stands still. What a front end is told can then be compared with
//! what the engine itself says.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use observed_mqtt::engine::{Engine, Handle, Options};
use observed_mqtt::ipc::Endpoint;
use observed_mqtt::model::{Connection, ConnectionState, Grant};
use observed_mqtt::time::Timestamp;
use observed_mqtt::{Client, Config};
use observed_mqtt_daemon::server::{Limits, serve};
use serde_json::json;
use tempfile::TempDir;
use tokio::sync::watch;

use crate::broker::{Broker, LIMIT, Peer, Publish, Published, Sent};
use crate::corpus::{Corpus, ProfileCase};

const CONTROL: &str = "[control]\nenabled = true\n\
    [[control.grants]]\nprincipal = 'lab'\ntoken_file = 'lab'\nprofile = 'venice'\n\
    actions = ['publish', 'clear_retained']\ntopic_prefix = 'testing/'\nmax_qos = 1\n\
    allow_retain = true\n\
    [[control.grants]]\nprincipal = 'ops'\ntoken_file = 'ops'\nprofile = 'venice'\n\
    actions = ['connect', 'disconnect']\n";

pub struct Service {
    pub handle: Handle,
    pub client: Client,
    dir: TempDir,
    now: Arc<AtomicI64>,
    _engine: Engine,
    _stopping: watch::Sender<bool>,
    _brokers: Vec<(Broker, Option<Peer>)>,
}

impl Service {
    /// Collect the corpus from two brokers, each delivery and outage at its own
    /// time. The clock then stays at `now`.
    pub async fn collecting(corpus: &str, now: &str) -> Self {
        Self::configured(corpus, now, "").await
    }

    /// The same, with broker control on. For the profile `venice`, the owner of
    /// the token `lab` may publish and clear below `testing/`, and that of `ops`
    /// may connect and disconnect.
    #[allow(dead_code)]
    pub async fn controlled(corpus: &str, now: &str) -> Self {
        Self::configured(corpus, now, CONTROL).await
    }

    async fn configured(corpus: &str, now: &str, control: &str) -> Self {
        let corpus: Corpus = serde_json::from_str(corpus).unwrap();
        let dir = tempfile::tempdir().unwrap();
        let mut text = "version = 1\ndata_dir = 'data'\nruntime_dir = 'run'\n".to_string();
        let mut brokers = Vec::new();
        for profile in &corpus.profiles {
            let broker = Broker::new().await;
            let filters = profile.subscriptions.iter().map(|wanted| {
                format!("{{ filter = '{}', qos = {} }}", wanted.filter, i64::from(wanted.requested_qos))
            });
            let filters: Vec<String> = filters.collect();
            text += &format!(
                "[[profiles]]\nid = '{0}'\nurl = '{1}'\nprotocol = '3.1.1'\nclient_id = 'rb-{0}'\n\
                 subscriptions = [{2}]\n",
                profile.id,
                broker.url(),
                filters.join(", ")
            );
            brokers.push((broker, None));
        }
        text += control;
        for (name, digit) in [("lab", "1"), ("ops", "2"), ("stranger", "3")] {
            std::fs::write(dir.path().join(name), digit.repeat(64)).unwrap();
        }
        let path = dir.path().join("mqtt.toml");
        std::fs::write(&path, text).unwrap();
        let config = Config::load(&path).unwrap();
        config.prepare_directories().unwrap();
        let endpoint = Endpoint::new(&config.runtime_dir).unwrap();
        let listener = endpoint.claim().unwrap().listen().unwrap();

        let first = corpus.deliveries[0].received_at.as_micros();
        let clock = Arc::new(AtomicI64::new(first - 60_000_000));
        let reading = clock.clone();
        let mut options = Options::new(config.storage);
        options.clock =
            Arc::new(move || Timestamp::from_micros(reading.load(Ordering::Relaxed)).unwrap());
        options.store.free_space = Arc::new(|_| Ok(1 << 40));
        options.store.query_budget = Duration::from_secs(60);
        options.tuning.backoff = Duration::from_millis(10);
        options.tuning.backoff_max = Duration::from_millis(40);
        // A heartbeat that sees the clock jump reports a suspended host.
        options.tuning.heartbeat = Duration::from_secs(3600);
        let engine = Engine::start_with(config, options).await.unwrap();
        let (stopping, stopped) = watch::channel(false);
        tokio::spawn(serve(listener, engine.handle(), Limits::default(), stopped));

        let mut service = Self {
            handle: engine.handle(),
            client: Client::new(endpoint),
            dir,
            now: clock,
            _engine: engine,
            _stopping: stopping,
            _brokers: brokers,
        };
        service.replay(&corpus).await;
        service.now.store(now.parse::<Timestamp>().unwrap().as_micros(), Ordering::Relaxed);
        service
    }

    pub fn runtime_dir(&self) -> PathBuf {
        self.dir.path().join("run")
    }

    /// The file with the control token `lab`, `ops`, or that of a `stranger`.
    #[allow(dead_code)]
    pub fn token_file(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    /// The next message that the collector sends to a broker, which
    /// acknowledges it if it is to be.
    #[allow(dead_code)]
    pub async fn published(&mut self, profile: usize) -> Published {
        let peer = self._brokers[profile].1.as_mut().unwrap();
        loop {
            match peer.next().await {
                Sent::Puback(_) => {}
                Sent::Publish(message) => {
                    if message.id != 0 {
                        peer.puback(message.id, 0).await;
                    }
                    return message;
                }
                other => panic!("expected a PUBLISH, not {other:?}"),
            }
        }
    }

    /// Let a broker deliver one QoS 1 message, a second after the last one, and
    /// wait until it is stored. A second passes after it, too.
    #[allow(dead_code)]
    pub async fn deliver(&mut self, profile: usize, id: u16, topic: &str, payload: &[u8]) {
        self.now.fetch_add(1_000_000, Ordering::Relaxed);
        let stored = self.handle.activity().stored;
        let message = Publish { topic, payload, id, ..Publish::default() };
        self._brokers[profile].1.as_mut().unwrap().publish(message).await;
        let started = Instant::now();
        while self.handle.activity().stored == stored {
            assert!(started.elapsed() < LIMIT, "the message was not stored");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
        self.now.fetch_add(1_000_000, Ordering::Relaxed);
    }

    /// Everything the collector sent to a broker since it was granted its
    /// subscriptions, up to the acknowledgment of message `last`.
    #[allow(dead_code)]
    pub async fn sent_until_acknowledged(&mut self, profile: usize, last: u16) -> Vec<Sent> {
        let peer = self._brokers[profile].1.as_mut().unwrap();
        let mut sent = Vec::new();
        while sent.last() != Some(&Sent::Puback(last)) {
            assert_ne!(sent.last(), Some(&Sent::Nothing), "the connection was lost: {sent:?}");
            sent.push(peer.next().await);
        }
        sent
    }

    async fn replay(&mut self, corpus: &Corpus) {
        for index in 0..corpus.profiles.len() {
            self.connect(index, &corpus.profiles[index]).await;
        }
        enum Event {
            Delivery(usize),
            Down(usize),
            Up(usize),
        }
        let mut events = Vec::new();
        for (index, delivery) in corpus.deliveries.iter().enumerate() {
            events.push((delivery.received_at, Event::Delivery(index)));
        }
        for (index, profile) in corpus.profiles.iter().enumerate() {
            for gap in &profile.gaps {
                events.push((gap.start, Event::Down(index)));
                events.push((gap.end.unwrap(), Event::Up(index)));
            }
        }
        events.sort_by_key(|(time, _)| *time);

        let mut stored = 0;
        for (time, event) in events {
            self.now.store(time.as_micros(), Ordering::Relaxed);
            match event {
                Event::Down(index) => {
                    self._brokers[index].1 = None;
                    self.until(index, |connection| connection.state != ConnectionState::Degraded
                        && connection.state != ConnectionState::Ready).await;
                }
                Event::Up(index) => self.connect(index, &corpus.profiles[index]).await,
                Event::Delivery(index) => {
                    let delivery = &corpus.deliveries[index];
                    let broker = corpus.profiles.iter().position(|profile| profile.id == delivery.profile);
                    let payload = delivery.payload();
                    let message = Publish {
                        topic: delivery.topic.as_str(),
                        payload: &payload,
                        id: if i64::from(delivery.qos) == 0 { 0 } else { index as u16 + 1 },
                        retained: delivery.retained,
                        dup: delivery.dup,
                        properties: &[],
                    };
                    self._brokers[broker.unwrap()].1.as_mut().unwrap().publish(message).await;
                    stored += 1;
                    let started = Instant::now();
                    while self.handle.activity().stored < stored {
                        assert!(started.elapsed() < LIMIT, "a delivery was not stored");
                        tokio::time::sleep(Duration::from_millis(1)).await;
                    }
                }
            }
        }
    }

    /// Let a profile connect, and answer its subscriptions as the corpus says.
    async fn connect(&mut self, index: usize, profile: &ProfileCase) {
        let answer = |filter: &str| {
            let wanted = profile.subscriptions.iter().find(|wanted| wanted.filter.as_str() == filter);
            match wanted.unwrap().grant {
                Grant::Granted { qos } => i64::from(qos) as u8,
                Grant::Refused { reason_code } => reason_code,
                Grant::Pending => unreachable!("the corpus holds only answers"),
            }
        };
        let peer = self._brokers[index].0.granting(answer).await;
        self._brokers[index].1 = Some(peer);
        self.until(index, |connection| {
            connection.filters.iter().all(|filter| filter.grant != Grant::Pending)
                && matches!(connection.state, ConnectionState::Ready | ConnectionState::Degraded)
        })
        .await;
    }

    async fn until(&self, index: usize, expected: impl Fn(&Connection) -> bool) {
        let query = serde_json::from_value(json!({})).unwrap();
        let started = Instant::now();
        while !expected(&self.handle.connections(&query).await.unwrap().data.items[index]) {
            assert!(started.elapsed() < LIMIT, "the profile never got there");
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    }
}
