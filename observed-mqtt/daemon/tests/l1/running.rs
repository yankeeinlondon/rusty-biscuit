//! `mqttd run` and `mqttd health`.

use std::process::{Command, Output};
use std::time::Duration;

use observed_mqtt::ErrorCode;
use observed_mqtt::model::{Gap, GapReason};
use observed_mqtt::secret::ControlToken;
use observed_mqtt::wire::{Operation, Request, RequestFrame};
use serde_json::{Value, json};
use sqlx::sqlite::{SqliteConnectOptions, SqliteConnection};
use sqlx::{Connection as _, Executor as _};

use crate::broker::{Broker, Peer, Sent, qos0, qos1};
use crate::process::{Daemon, PATIENCE, Site, args, mqttd};

/// Nothing listens here.
const NOWHERE: &str = "mqtt://127.0.0.1:1";

fn code(output: &Output) -> Option<i32> {
    assert!(output.stdout.is_empty(), "diagnostics belong on standard error");
    output.status.code()
}

fn stderr(output: &Output) -> String {
    String::from_utf8(output.stderr.clone()).unwrap()
}

async fn publish(peer: &mut Peer, id: u16, payload: &str) {
    peer.publish(qos1(id, "home/a", payload.as_bytes())).await;
    assert_eq!(peer.next().await, Sent::Puback(id));
}

async fn payloads(site: &Site) -> Vec<(u64, String)> {
    let query = args(json!({ "profile": "venice", "topic": "home/a" }));
    let page = site.client().history(&query).await.unwrap().data;
    let found = page.items.into_iter().rev();
    found.map(|message| (message.seq.to_string().parse().unwrap(), message.payload.payload)).collect()
}

async fn downtime(site: &Site) -> Vec<Gap> {
    let query = args(json!({ "profile": "venice" }));
    let gaps = site.client().gaps(&query).await.unwrap().data.items;
    gaps.into_iter().filter(|gap| gap.reason == GapReason::CollectorDown).collect()
}

#[tokio::test]
async fn a_daemon_whose_broker_is_offline_is_alive_but_not_ready() {
    let site = Site::new(NOWHERE);
    let down = site.health(&["--live"]);
    assert_eq!(code(&down), Some(1));
    assert!(stderr(&down).contains("mqtt.daemon.unavailable"), "{}", stderr(&down));
    assert!(!site.path("run").exists(), "asking creates nothing");

    let mut daemon = site.start(&[]);
    site.until(&mut daemon, |status| !status.ready && status.storage.writable).await;
    assert_eq!(code(&site.health(&["--live"])), Some(0));
    let health = site.health(&[]);
    assert_eq!(code(&health), Some(1));
    assert!(stderr(&health).contains("not ready") && stderr(&health).contains("venice is "), "{}", stderr(&health));
    // The environment can name the directory instead.
    let named = mqttd(&["health", "--live"]).env("MQTT_RUNTIME_DIR", site.path("run")).output().unwrap();
    assert_eq!(code(&named), Some(0), "{}", stderr(&named));

    daemon.ask_to_stop();
    assert_eq!(daemon.exit().await.code(), Some(0), "{}", daemon.log());
    assert_eq!(daemon.stdout(), "");
    assert_eq!(code(&site.health(&["--live"])), Some(1));
}

/// Unix only: Windows does not take these places from the environment, so the
/// test would use the real ones.
#[cfg(unix)]
#[tokio::test]
async fn a_configuration_in_the_standard_place_needs_no_options() {
    let home = tempfile::tempdir().unwrap();
    let at_home = |arguments: &[&str]| {
        let mut command = mqttd(arguments);
        command.env("HOME", home.path()).env_remove("XDG_CONFIG_HOME").env_remove("XDG_DATA_HOME");
        command
    };
    let config = home.path().join(".config/observed-mqtt/config.toml");
    let missing = at_home(&["check"]).output().unwrap();
    assert_eq!(code(&missing), Some(1));
    assert!(stderr(&missing).contains(config.to_str().unwrap()), "{}", stderr(&missing));

    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    let profile = "version = 1\n[[profiles]]\nid = 'venice'\nurl = 'mqtt://127.0.0.1:1'\nprotocol = '3.1.1'\n\
                   client_id = 'rb-venice'\nsubscriptions = [{ filter = '#', qos = 1 }]\n";
    std::fs::write(&config, profile).unwrap();
    let mut daemon = Daemon::spawn(at_home(&["run"]), home.path().join("log"));
    let started = std::time::Instant::now();
    while code(&at_home(&["health", "--live"]).output().unwrap()) != Some(0) {
        assert!(daemon.is_running() && started.elapsed() < PATIENCE, "{}", daemon.log());
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }
    let ours = home.path().join(".local/share/observed-mqtt");
    assert!(ours.join("data").is_dir() && ours.join("run/mqtt.sock").exists());
    daemon.ask_to_stop();
    assert_eq!(daemon.exit().await.code(), Some(0), "{}", daemon.log());
}

#[tokio::test]
async fn history_grows_across_clients_a_clean_stop_and_a_crash() {
    let broker = Broker::new().await;
    let site = Site::new(&broker.url());
    let mut daemon = site.start(&[]);
    let mut peer = broker.serve().await;
    site.until_ready(&mut daemon).await;
    assert_eq!(code(&site.health(&[])), Some(0));

    // One client watches the first message and leaves. Collection goes on, and
    // two others see the rest.
    let first = site.client();
    let query = args(json!({ "profile": "venice", "filter": "#", "count": 1, "after_seq": "0" }));
    let (batch, ()) = tokio::join!(first.watch(&query), publish(&mut peer, 1, "1"));
    assert_eq!(batch.unwrap().data.items.len(), 1);
    drop(first);
    publish(&mut peer, 2, "2").await;
    let (one, other) = tokio::join!(payloads(&site), payloads(&site));
    assert_eq!(one, other);
    assert_eq!(one.iter().map(|(_, payload)| payload.as_str()).collect::<Vec<_>>(), ["1", "2"]);

    daemon.ask_to_stop();
    assert_eq!(daemon.exit().await.code(), Some(0), "{}", daemon.log());
    assert_eq!(peer.next().await, Sent::Disconnect);

    let mut daemon = site.start(&[]);
    let mut peer = broker.serve().await;
    site.until_ready(&mut daemon).await;
    publish(&mut peer, 1, "3").await;
    let gaps = downtime(&site).await;
    assert!(gaps.len() == 1 && !gaps[0].uncertain, "a clean stop is certain: {gaps:?}");
    daemon.kill();

    // The crash left its endpoint behind. That does not stop the next start.
    let mut daemon = site.start(&[]);
    let mut peer = broker.serve().await;
    site.until_ready(&mut daemon).await;
    publish(&mut peer, 1, "4").await;
    let gaps = downtime(&site).await;
    assert_eq!(gaps.len(), 2);
    assert!(gaps.iter().any(|gap| gap.uncertain), "nobody saw the crash: {gaps:?}");

    let stored = payloads(&site).await;
    let text: Vec<&str> = stored.iter().map(|(_, payload)| payload.as_str()).collect();
    assert_eq!(text, ["1", "2", "3", "4"]);
    assert!(stored.windows(2).all(|pair| pair[0].0 < pair[1].0), "{stored:?}");
}

/// Start `rival` beside a running daemon and return its complaint.
async fn rivalry(data: &str, run: &'static str) -> String {
    let broker = Broker::new().await;
    let site = Site::new(&broker.url());
    let mut daemon = site.start(&[]);
    let mut peer = broker.serve().await;
    site.until_ready(&mut daemon).await;

    let untouched = Broker::new().await;
    let rival = site.sibling(data, run, &untouched.url());
    let mut second = rival.start(&[]);
    assert_eq!(second.exit().await.code(), Some(1), "{}", second.log());
    let contacted = tokio::time::timeout(Duration::from_millis(50), untouched.accept()).await;
    assert!(contacted.is_err(), "the loser never reached a broker");

    // The first one still serves and collects.
    publish(&mut peer, 1, "still here").await;
    assert_eq!(payloads(&site).await.len(), 1);
    second.log()
}

#[tokio::test]
async fn a_second_daemon_for_the_same_archive_is_refused() {
    let log = rivalry("data", "other-run").await;
    assert!(log.contains(ErrorCode::StorageBusy.as_str()), "{log}");
}

#[tokio::test]
async fn a_second_daemon_for_the_same_endpoint_is_refused() {
    let log = rivalry("other-data", "run").await;
    assert!(log.contains(ErrorCode::EndpointOwned.as_str()), "{log}");
}

#[tokio::test]
async fn an_unusable_configuration_stops_the_start_before_anything_is_created() {
    let site = Site::new(NOWHERE);
    let text = std::fs::read_to_string(site.config()).unwrap();
    std::fs::write(site.config(), text.replace("qos = 1", "qos = 2")).unwrap();
    let mut daemon = site.start(&[]);
    assert_eq!(daemon.exit().await.code(), Some(1));
    let log = daemon.log();
    assert!(log.contains("profiles[0].subscriptions[0].qos"), "{log}");
    assert!(!site.path("data").exists() && !site.path("run").exists());
}

#[cfg(unix)]
#[tokio::test]
async fn a_data_directory_that_others_can_read_is_refused() {
    use std::os::unix::fs::PermissionsExt as _;
    let site = Site::new(NOWHERE);
    std::fs::create_dir(site.path("data")).unwrap();
    std::fs::set_permissions(site.path("data"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut daemon = site.start(&[]);
    assert_eq!(daemon.exit().await.code(), Some(1));
    assert!(daemon.log().contains(ErrorCode::PathUnsafe.as_str()), "{}", daemon.log());
    assert_eq!(std::fs::read_dir(site.path("data")).unwrap().count(), 0, "nothing was written");
}

/// The MQTT client prints a packet it cannot decode, payload and all.
#[tokio::test]
async fn logs_count_messages_and_never_show_them() {
    let broker = Broker::new().await;
    let site = Site::new(&broker.url());
    let mut daemon = site.start(&["--log-level", "debug"]);
    let mut peer = broker.serve().await;
    site.until_ready(&mut daemon).await;
    publish(&mut peer, 1, "hunter2").await;
    peer.publish(qos0("home/a", &[b'!'; 65])).await;
    peer.publish(qos1(2, "secret-topic", b"hunter2")).await;
    assert_eq!(peer.next().await, Sent::Puback(2));
    // QoS 3 does not exist.
    peer.raw(b"\x36\x0f\x00\x04leak\x00\x01hunter2").await;
    assert_eq!(peer.next().await, Sent::Nothing);
    let _peer = broker.serve().await;
    site.until_ready(&mut daemon).await;
    daemon.ask_to_stop();
    assert_eq!(daemon.exit().await.code(), Some(0));

    let log = daemon.log();
    for expected in ["collecting", "stopped", "stored=2", "oversize=1", "clean=true"] {
        assert!(log.contains(expected), "{expected:?} missing from {log}");
    }
    for private in ["hunter2", "home/a", "secret-topic", "leak", "!!!"] {
        assert!(!log.contains(private), "{private:?} is in {log}");
    }
}

#[tokio::test]
async fn logs_say_that_something_was_changed_and_not_what() {
    let broker = Broker::new().await;
    let site = Site::new(&broker.url());
    let token = "7".repeat(64);
    std::fs::write(site.path("lab-token"), &token).unwrap();
    let mut config = std::fs::read_to_string(site.config()).unwrap();
    config += "[control]\nenabled = true\n[[control.grants]]\nprincipal = 'lab'\n\
               token_file = 'lab-token'\nprofile = 'venice'\nactions = ['publish']\n\
               topic_prefix = 'testing/'\n";
    std::fs::write(site.config(), config).unwrap();
    let mut daemon = site.start(&["--log-level", "debug"]);
    let mut peer = broker.serve().await;
    site.until_ready(&mut daemon).await;
    let mut ids = Vec::new();
    for (topic, code) in [("testing/secret-topic", None), ("secret-topic", Some(ErrorCode::ControlDenied))] {
        let arguments = json!({ "profile": "venice", "topic": topic, "payload": "hunter2" });
        let request = Request::from_arguments(Operation::Publish, arguments).unwrap();
        let frame = RequestFrame::new(request).with_token(ControlToken::new(&token).unwrap());
        let reply = site.client().request::<Value>(&frame).await;
        assert_eq!(reply.outcome.err().map(|error| error.code()), code);
        ids.push(frame.request_id.to_string());
    }
    assert_eq!(peer.published_next().await.payload, b"hunter2");
    daemon.ask_to_stop();
    assert_eq!(daemon.exit().await.code(), Some(0));
    let log = daemon.log();
    for expected in ids.iter().map(String::as_str).chain(["a change was carried out", "a change was denied"]) {
        assert!(log.contains(expected), "{expected:?} missing from {log}");
    }
    for private in ["hunter2", "secret-topic", "testing/", "lab-token", &token] {
        assert!(!log.contains(private), "{private:?} is in {log}");
    }
}

#[tokio::test]
async fn a_stop_that_cannot_save_everything_fails() {
    let broker = Broker::new().await;
    let site = Site::new(&broker.url());
    let mut daemon = site.start(&["--stop-timeout", "1s"]);
    let mut peer = broker.serve().await;
    site.until_ready(&mut daemon).await;

    let database = SqliteConnectOptions::new().filename(site.path("data").join("history.sqlite"));
    let mut lock = SqliteConnection::connect_with(&database).await.unwrap();
    lock.execute("BEGIN IMMEDIATE").await.unwrap();
    peer.publish(qos1(1, "home/a", b"1")).await;
    site.until(&mut daemon, |status| status.queue.messages == 1).await;
    daemon.ask_to_stop();
    assert_eq!(daemon.exit().await.code(), Some(1), "{}", daemon.log());
    assert!(daemon.log().contains("clean=false unsaved=1"), "{}", daemon.log());
}

#[test]
fn a_stop_timeout_outside_its_range_is_a_usage_error() {
    let run = |timeout: &str| {
        let arguments = ["run", "--config", "missing.toml", "--stop-timeout", timeout];
        let mut command: Command = mqttd(&arguments);
        command.output().unwrap()
    };
    for timeout in ["0s", "2h", "soon", ""] {
        assert_eq!(code(&run(timeout)), Some(2), "{timeout:?}");
    }
    let accepted = run("1h");
    assert_eq!(code(&accepted), Some(1));
    assert!(stderr(&accepted).contains("missing.toml"), "{}", stderr(&accepted));
}
