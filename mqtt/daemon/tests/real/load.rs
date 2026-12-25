//! Every message of a steady stream is stored, or its loss is reported.
//!
//! Short by default. `just release-check` and `just soak` set the variables
//! that [`setting`] reads for the full runs.

use std::process::Child;
use std::time::Duration;

use serde_json::{Value, json};

use crate::rig::{Broker, Container, PLAIN_PASSWORD, Rig, profile};

fn setting(name: &str, default: u64) -> u64 {
    std::env::var(name).map_or(default, |value| value.parse().unwrap())
}

fn collect(rig: &Rig) -> (Broker, Container) {
    let broker = rig.broker("venice", 1883);
    rig.configure("", &[profile("venice", "mqtt://127.0.0.1:1883", "3.1.1", &["load/#"], PLAIN_PASSWORD)]);
    let history = format!("{}:/data", rig.volume("history"));
    // The load program needs the socket as well.
    let run = format!("{}:/run/mqtt", rig.volume("run"));
    let collector = rig.collector("collector", &["-v", &history, "-v", &run]);
    collector.until_ready();
    (broker, collector)
}

/// Wait for the load program and add what the container used to its report.
fn report(load: Child, collector: &Container) -> Value {
    let output = load.wait_with_output().unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let mut report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let state = collector.inspect();
    assert_eq!(state["State"]["OOMKilled"], false);
    assert_eq!(state["State"]["Running"], true);
    report["peak_memory_kib"] = json!(collector.peak_memory());
    report["image"] = state["Image"].clone();
    println!("{report:#}");
    report
}

fn plan(messages: u64, rate: u64, live: bool) -> Value {
    json!({ "profile": "venice", "messages": messages, "rate": rate, "topics": 100, "payload_bytes": 256, "live": live })
}

#[test]
fn real_a_steady_load_is_complete_and_quickly_visible() {
    let Some(rig) = Rig::new() else { return };
    let (broker, collector) = collect(&rig);
    let messages = setting("MQTT_LOAD_MESSAGES", 1_000);
    let report = report(rig.load(&broker, plan(messages, 100, true)), &collector);
    for count in ["sent", "accepted", "stored"] {
        assert_eq!(report[count], messages, "{count}");
    }
    assert_eq!(report["live"]["seen"], messages);
    assert_eq!(report["gaps"], json!([]));
    assert!(report["live"]["latency_p95"].as_f64().unwrap() < 1_000.0);
    assert!(report["storage_after"]["file_bytes"].as_u64().unwrap() < 1 << 30);
}

/// Publish with nobody else connected, disturb the collection after a third,
/// and require that a gap accounts for every message the archive lacks.
fn disturbed(disturb: impl FnOnce(&Broker, &Container, Duration), reason: &str) {
    let Some(rig) = Rig::new() else { return };
    let (broker, collector) = collect(&rig);
    let messages = setting("MQTT_SOAK_MESSAGES", 1_200);
    let rate = setting("MQTT_SOAK_RATE", 100);
    let load = rig.load(&broker, plan(messages, rate, false));
    std::thread::sleep(Duration::from_secs(messages / rate / 3));
    disturb(&broker, &collector, Duration::from_secs(setting("MQTT_SOAK_OUTAGE_SECONDS", 3)));
    let report = report(load, &collector);
    assert_eq!(report["sent"], messages);
    assert_eq!(report["unreported"], json!([]));
    assert!(report["gaps"].as_array().unwrap().iter().any(|gap| gap["reason"] == reason));
    // A third was sent before the disturbance. How much follows it depends on
    // the random delay before the next connection.
    assert!(report["stored"].as_u64().unwrap() > messages / 4);
}

#[test]
fn real_an_outage_of_the_broker_is_accounted_for_message_by_message() {
    let outage = |broker: &Broker, _: &Container, length| {
        broker.container.kill();
        std::thread::sleep(length);
        broker.container.start_again();
    };
    disturbed(outage, "transport_outage");
}

#[test]
fn real_a_crash_of_the_service_is_accounted_for_message_by_message() {
    let crash = |_: &Broker, collector: &Container, length| {
        collector.kill();
        std::thread::sleep(length);
        collector.start_again();
    };
    disturbed(crash, "collector_down");
}
