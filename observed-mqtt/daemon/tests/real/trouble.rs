//! What an operator sees when a broker or the disk misbehaves.

use crate::rig::{PASSWORD, PLAIN_PASSWORD, Rig, profile, until};

#[test]
fn real_each_broker_problem_has_its_own_explanation() {
    let Some(rig) = Rig::new() else { return };
    let broker = rig.broker("venice", 1883);
    rig.secret("wrong", "not the password");
    let plain = "mqtt://127.0.0.1:1883";
    rig.configure("", &[
        profile("offline", "mqtt://127.0.0.1:1", "3.1.1", &["home/#"], PLAIN_PASSWORD),
        profile("login", plain, "3.1.1", &["home/#"], "password_file = '/run/secrets/wrong'\nallow_plaintext = true"),
        profile("untrusted", "mqtts://127.0.0.1:1884", "3.1.1", &["home/#"], PASSWORD),
        // The broker accepts the connection at the right path, and nothing else.
        profile("nothing", "ws://127.0.0.1:1885/mqtt", "5", &["office/#"], PLAIN_PASSWORD),
        profile("partial", plain, "3.1.1", &["#", "home/#"], PLAIN_PASSWORD),
        profile("working", plain, "3.1.1", &["home/#"], PLAIN_PASSWORD),
    ]);
    let collector = rig.collector("collector", &["-v", &format!("{}:/data", rig.volume("history"))]);
    let connections = until("every profile to report", || {
        let found = collector.connections();
        let settled = found.as_object().is_some_and(|profiles| {
            profiles.len() == 6 && profiles.iter().all(|(id, profile)| id == "working" || profile["last_error"].is_object())
        });
        if settled && found["working"]["state"] == "ready" { Ok(found) } else { Err(found.to_string()) }
    });
    let problem = |id: &str| {
        let error = &connections[id]["last_error"];
        (error["code"].as_str().unwrap().to_string(), error["detail"]["problem"].as_str().unwrap_or_default().to_string())
    };
    let named = |code: &str, problem: &str| (code.to_string(), problem.to_string());
    assert_eq!(problem("offline"), named("mqtt.broker.unavailable", "refused"));
    assert_eq!(problem("login"), named("mqtt.broker.rejected", ""));
    assert_eq!(problem("untrusted"), named("mqtt.broker.unavailable", "certificate_untrusted"));
    let refused = |code: u8| serde_json::json!({ "outcome": "refused", "reason_code": code });
    assert_eq!(connections["nothing"]["state"], "degraded");
    assert_eq!(connections["nothing"]["filters"][0]["grant"], refused(135));
    assert_eq!(connections["partial"]["state"], "degraded");
    assert_eq!(connections["partial"]["filters"][0]["grant"], refused(128));
    assert_eq!(connections["partial"]["filters"][1]["grant"]["outcome"], "granted");

    // Not ready, but alive: a restart would not help.
    assert_eq!(collector.exec(&["mqttd", "health"]).status.code(), Some(1));
    assert_eq!(collector.exec(&["mqttd", "health", "--live"]).status.code(), Some(0));
    broker.publish("home/a", "1");
    collector.until_stored("partial", "home/a", &["1"]);
    collector.until_stored("working", "home/a", &["1"]);
}

#[test]
fn real_a_full_disk_stops_storing_and_not_answering() {
    let Some(rig) = Rig::new() else { return };
    let broker = rig.broker("venice", 1883);
    let storage = "[storage]\nmin_free_bytes = 4194304";
    rig.configure(storage, &[profile("venice", "mqtt://127.0.0.1:1883", "3.1.1", &["home/#"], PLAIN_PASSWORD)]);
    let collector = rig.collector("collector", &["--tmpfs", "/data:mode=0700,size=12m"]);
    collector.until_ready();
    broker.publish("home/a", "small");
    collector.until_stored("venice", "home/a", &["small"]);
    let large = "x".repeat(1_000_000);
    until("the disk to fill up", || {
        let status = collector.mqtt(&["status"]);
        if status["data"]["storage"]["writable"] == false {
            return Ok(());
        }
        broker.publish("home/large", &large);
        Err(status["data"]["storage"].to_string())
    });
    assert_eq!(collector.exec(&["mqttd", "health"]).status.code(), Some(1));
    assert_eq!(collector.exec(&["mqttd", "health", "--live"]).status.code(), Some(0));
    assert_eq!(collector.payloads("venice", "home/a"), ["small"]);
    // The next message cannot be stored. From then on nobody is listening, and
    // no answer may claim otherwise.
    broker.publish("home/a", "lost?");
    until("the interruption to show", || {
        let gaps = collector.mqtt(&["gaps", "--profile", "venice"])["data"]["items"].clone();
        let found = gaps.as_array().unwrap().iter().any(|gap| gap["reason"] == "storage_failure");
        if found { Ok(()) } else { Err(gaps.to_string()) }
    });
    let page = collector.mqtt(&["history", "--profile", "venice", "home/a"]);
    assert_eq!(page["data"]["coverage"], "partial", "{page:#}");
}
