//! Publish numbered messages to a broker and account for every one of them in
//! the history of a running `mqttd`.
//!
//! The release checks run this beside the container (see
//! `observed-mqtt/docs/testing.md`). It takes one JSON argument:
//!
//! ```sh
//! cargo run -p mqtt --features engine --example load -- '{
//!     "broker": "127.0.0.1:1883", "runtime_dir": "./run", "profile": "local",
//!     "messages": 6000, "rate": 100, "topics": 100, "payload_bytes": 256, "live": true }'
//! ```
//!
//! With `live`, a reader follows the messages as they are stored and measures
//! the time from sending each one to seeing it in a query. Without it, nothing
//! talks to `mqttd` until the last message has been sent. Either way the
//! program then reads the whole archive back and prints one JSON report.

use std::collections::HashMap;
use std::error::Error;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use observed_mqtt::ipc::Endpoint;
use observed_mqtt::model::{ConnectionState, Gap, StorageStatus};
use observed_mqtt::time::Timestamp;
use observed_mqtt::Client;
use mqtt311::mqttbytes::QoS;
use mqtt311::{AsyncClient, Broker, Event, EventLoop, MqttOptions, Packet, PublishOptions};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tokio::task::JoinSet;

type Failure = Box<dyn Error + Send + Sync>;

/// A message can reach the broker just before the connection drops, and
/// `mqttd` notices the drop only afterwards. Its gap may start this much later.
const GAP_MARGIN_MICROS: i64 = 1_000_000;

/// How long to wait for the last acknowledgements and for `mqttd` to be ready.
const PATIENCE: Duration = Duration::from_secs(90);

/// The broker accepts a message before `mqttd` has stored it. The last ones get
/// this long, many times what storing a batch takes, before they count as missing.
const SETTLE: Duration = Duration::from_secs(2);

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Plan {
    /// Host and port of a plain MQTT 3.1.1 listener.
    broker: String,
    username: Option<String>,
    password_file: Option<PathBuf>,
    runtime_dir: PathBuf,
    profile: String,
    messages: usize,
    /// Messages per second.
    rate: u32,
    topics: usize,
    payload_bytes: usize,
    /// Follow the messages as they are stored.
    live: bool,
    /// The most messages one read of the live reader waits for.
    #[serde(default = "ten")]
    read_batch: usize,
}

fn ten() -> usize {
    10
}

/// What became of one message.
struct Fate {
    sent: Instant,
    sent_at: Timestamp,
    /// When the broker accepted it.
    accepted_at: Option<Timestamp>,
    visible_after: Option<Duration>,
}

#[derive(Serialize)]
struct Report {
    sent: usize,
    accepted: usize,
    /// Distinct messages in the archive.
    stored: usize,
    /// Extra copies of messages in the archive.
    duplicates: usize,
    /// Accepted by the broker but not in the archive.
    missing: usize,
    /// Those of `missing` that no gap accounts for.
    unreported: Vec<usize>,
    gaps: Vec<Gap>,
    seconds: f64,
    messages_per_second: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    live: Option<Live>,
    storage_before: StorageStatus,
    storage_after: StorageStatus,
}

/// What the live reader measured, in milliseconds.
#[derive(Serialize)]
struct Live {
    seen: usize,
    latency_p50: f64,
    latency_p95: f64,
    latency_p99: f64,
    latency_max: f64,
    reads: usize,
    read_interval_mean: f64,
    read_interval_max: f64,
}

type Fates = Arc<Mutex<Vec<Fate>>>;

#[tokio::main]
async fn main() -> Result<(), Failure> {
    let plan = std::env::args().nth(1).ok_or("usage: load <plan as JSON>")?;
    let plan: Plan = serde_json::from_str(&plan)?;
    let client = Client::new(Endpoint::new(&plan.runtime_dir)?);
    until_ready(&client, &plan).await?;
    let before = client.status(&query(json!({}))?).await?.data.storage;
    // Unique, so that a second run in the same archive is told apart.
    let run = Timestamp::now();

    let fates = Fates::default();
    let reader = plan.live.then(|| tokio::spawn(follow(client.clone(), plan.clone(), run, fates.clone())));
    let started = Instant::now();
    publish(&plan, run, &fates).await?;
    let seconds = started.elapsed().as_secs_f64();
    let live = match reader {
        Some(reader) => Some(reader.await??),
        None => None,
    };

    until_ready(&client, &plan).await?;
    tokio::time::sleep(SETTLE).await;
    let copies = audit(&client, &plan, run).await?;
    let gaps = gaps(&client, &plan, run).await?;
    let after = client.status(&query(json!({}))?).await?.data.storage;

    let fates = fates.lock().unwrap();
    let missing: Vec<usize> = (0..fates.len())
        .filter(|number| fates[*number].accepted_at.is_some() && !copies.contains_key(number))
        .collect();
    let report = Report {
        sent: fates.len(),
        accepted: fates.iter().filter(|fate| fate.accepted_at.is_some()).count(),
        stored: copies.len(),
        duplicates: copies.values().map(|copies| copies - 1).sum(),
        missing: missing.len(),
        unreported: missing.into_iter().filter(|number| !accounted(&fates[*number], &gaps)).collect(),
        gaps,
        seconds,
        messages_per_second: fates.len() as f64 / seconds,
        live,
        storage_before: before,
        storage_after: after,
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn query<T: DeserializeOwned>(arguments: Value) -> Result<T, Failure> {
    Ok(serde_json::from_value(arguments)?)
}

/// Whether a gap overlaps the time in which the broker had this message.
fn accounted(fate: &Fate, gaps: &[Gap]) -> bool {
    let from = fate.sent_at.as_micros();
    let until = fate.accepted_at.map_or(i64::MAX, Timestamp::as_micros) + GAP_MARGIN_MICROS;
    gaps.iter().any(|gap| {
        gap.start.as_micros() <= until && gap.end.is_none_or(|end| end.as_micros() >= from)
    })
}

/// Wait until the broker has granted every subscription of the profile.
async fn until_ready(client: &Client, plan: &Plan) -> Result<(), Failure> {
    let started = Instant::now();
    loop {
        let page = client.connections(&query(json!({}))?).await.map(|answer| answer.data.items);
        let ready = page.as_ref().is_ok_and(|items| {
            items.iter().any(|item| item.profile.as_str() == plan.profile && item.state == ConnectionState::Ready)
        });
        if ready {
            return Ok(());
        }
        if started.elapsed() > PATIENCE {
            return Err(format!("{} is not ready: {page:?}", plan.profile).into());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

fn payload(plan: &Plan, run: Timestamp, number: usize) -> String {
    let head = format!("{} {number} ", run.as_micros());
    format!("{head:x<width$}", width = plan.payload_bytes)
}

/// The number in a payload of this run.
fn number(run: Timestamp, payload: &str) -> Option<usize> {
    let mut parts = payload.split(' ');
    let same = parts.next()?.parse() == Ok(run.as_micros());
    same.then(|| parts.next()?.parse().ok()).flatten()
}

async fn publish(plan: &Plan, run: Timestamp, fates: &Fates) -> Result<(), Failure> {
    let (host, port) = plan.broker.rsplit_once(':').ok_or("broker needs a port")?;
    let mut options = MqttOptions::new("mqtt-load", Broker::tcp(host, port.parse()?));
    options.set_clean_session(true).set_keep_alive(5);
    if let (Some(username), Some(file)) = (&plan.username, &plan.password_file) {
        options.set_credentials(username.as_str(), std::fs::read_to_string(file)?.trim_end().as_bytes().to_vec());
    }
    let (client, events) = AsyncClient::builder(options).capacity(1024).try_build()?;
    let (connected, first) = tokio::sync::oneshot::channel();
    let driver = tokio::spawn(drive(events, connected));
    tokio::time::timeout(PATIENCE, first).await??;

    let mut pace = tokio::time::interval(Duration::from_secs(1) / plan.rate);
    let mut notices = JoinSet::new();
    for number in 0..plan.messages {
        pace.tick().await;
        fates.lock().unwrap().push(Fate {
            sent: Instant::now(),
            sent_at: Timestamp::now(),
            accepted_at: None,
            visible_after: None,
        });
        let topic = format!("load/{:03}", number % plan.topics);
        let options = PublishOptions::new(QoS::AtLeastOnce);
        let notice = client.publish_tracked(topic, payload(plan, run, number), options).await?;
        let fates = fates.clone();
        notices.spawn(async move {
            if notice.wait_async().await.is_ok() {
                fates.lock().unwrap()[number].accepted_at = Some(Timestamp::now());
            }
        });
    }
    // A message still unanswered after this counts as not accepted.
    let _ = tokio::time::timeout(PATIENCE, async { while notices.join_next().await.is_some() {} }).await;
    driver.abort();
    Ok(())
}

/// Keep the connection going, through any outage of the broker.
async fn drive(mut events: EventLoop, connected: tokio::sync::oneshot::Sender<()>) {
    let mut connected = Some(connected);
    loop {
        match events.poll().await {
            Ok(Event::Incoming(Packet::ConnAck(_))) => {
                if let Some(connected) = connected.take() {
                    let _ = connected.send(());
                }
            }
            Ok(_) => {}
            Err(_) => tokio::time::sleep(Duration::from_millis(200)).await,
        }
    }
}

/// Read messages in small batches as they are stored, and time the first sight
/// of each. Ends with the last one, or when none has come for [`PATIENCE`].
async fn follow(client: Client, plan: Plan, run: Timestamp, fates: Fates) -> Result<Live, Failure> {
    let mut resume = "0".to_string();
    let mut seen = 0;
    let mut intervals = Vec::new();
    let mut last = Instant::now();
    let mut progress = Instant::now();
    while seen < plan.messages && progress.elapsed() < PATIENCE {
        let count = plan.read_batch.min(plan.messages - seen);
        let watch = json!({ "profile": plan.profile, "filter": "load/#", "count": count, "timeout": "1s", "after_seq": resume });
        let batch = client.watch(&query(watch)?).await?.data;
        let now = Instant::now();
        intervals.push(milliseconds(now - last));
        last = now;
        resume = batch.resume_seq.to_string();
        let mut fates = fates.lock().unwrap();
        for message in batch.items {
            let Some(number) = number(run, &message.payload.payload) else { continue };
            let fate = &mut fates[number];
            if fate.visible_after.is_none() {
                fate.visible_after = Some(now - fate.sent);
                seen += 1;
                progress = now;
            }
        }
    }
    let mut latencies: Vec<f64> = {
        let fates = fates.lock().unwrap();
        fates.iter().filter_map(|fate| fate.visible_after).map(milliseconds).collect()
    };
    latencies.sort_by(f64::total_cmp);
    let percentile = |share: f64| {
        let index = (latencies.len() as f64 * share).ceil() as usize;
        latencies.get(index.saturating_sub(1)).copied().unwrap_or(f64::NAN)
    };
    Ok(Live {
        seen,
        latency_p50: percentile(0.50),
        latency_p95: percentile(0.95),
        latency_p99: percentile(0.99),
        latency_max: percentile(1.0),
        reads: intervals.len(),
        read_interval_mean: intervals.iter().sum::<f64>() / intervals.len() as f64,
        read_interval_max: intervals.iter().copied().fold(0.0, f64::max),
    })
}

fn milliseconds(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

/// How often the archive holds each message of this run.
async fn audit(client: &Client, plan: &Plan, run: Timestamp) -> Result<HashMap<usize, usize>, Failure> {
    let until = Timestamp::now();
    let mut copies = HashMap::new();
    for topic in 0..plan.topics.min(plan.messages) {
        let mut request = json!({
            "profile": plan.profile, "topic": format!("load/{topic:03}"),
            "since": run, "until": until, "limit": 200,
        });
        loop {
            let page = client.export(&query(request.clone())?).await?.data;
            for message in &page.items {
                if let Some(number) = number(run, &message.payload.payload) {
                    *copies.entry(number).or_insert(0) += 1;
                }
            }
            let Some(cursor) = page.next_cursor else { break };
            request["cursor"] = json!(cursor);
        }
    }
    Ok(copies)
}

async fn gaps(client: &Client, plan: &Plan, run: Timestamp) -> Result<Vec<Gap>, Failure> {
    let mut request = json!({ "profile": plan.profile, "since": run, "limit": 200 });
    let mut gaps = Vec::new();
    loop {
        let page = client.gaps(&query(request.clone())?).await?.data;
        gaps.extend(page.items);
        let Some(cursor) = page.next_cursor else { return Ok(gaps) };
        request["cursor"] = json!(cursor);
    }
}
