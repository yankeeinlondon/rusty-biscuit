//! Changing a real broker with the shipped image: what arrives there, seen by a
//! subscriber of its own, and what the broker's own rules refuse.

use serde_json::json;

use crate::rig::{Mcp, PLAIN_PASSWORD, Rig, profile, until};

/// The profile, with a login that may also write.
fn venice(protocol: &str) -> String {
    profile("venice", "mqtt://127.0.0.1:1883", protocol, &["home/#", "testing/#"], PLAIN_PASSWORD)
        .replace("'historian'", "'operator'")
}

#[test]
fn real_a_change_reaches_the_broker_exactly_once() {
    for protocol in ["3.1.1", "5"] {
        let Some(rig) = Rig::new() else { return };
        let broker = rig.broker("venice", 1883);
        broker.allow("operator", &["home/#", "testing/#"], &["testing/#"]);
        rig.configure("", &[venice(protocol)]);
        let collector = rig.collector("collector", &["-v", &format!("{}:/data", rig.volume("history"))]);
        collector.until_ready();

        // It is listening before anything is sent, and writes down everything.
        let observer = broker.observe("testing/#");
        let publish = ["publish", "--profile", "venice", "testing/lamp", "--qos", "1"];
        let sent = collector.mqtt(&[&publish[..], &["--payload", "on"]].concat());
        assert_eq!(sent["data"]["outcome"], "acknowledged", "{sent:#}");
        let id = sent["request_id"].as_str().unwrap();
        let found = collector.mqtt(&["status", "--request-id", id]);
        let mut recorded = sent["data"].clone();
        recorded["kind"] = json!("profile");
        assert_eq!(found["data"]["receipt"], recorded);

        let topic = ["--profile", "venice", "testing/lamp", "--confirm-topic", "testing/lamp"];
        let kept = collector.mqtt(&[&["publish"][..], &topic, &["--payload", "kept", "--retain"]].concat());
        assert_eq!(kept["data"]["outcome"], "sent", "{kept:#}");
        until("the broker to keep it", || match broker.retained("testing/lamp") {
            Some(payload) if payload == "kept" => Ok(()),
            other => Err(format!("{other:?}")),
        });
        let cleared = collector.mqtt(&[&["clear-retained"][..], &topic].concat());
        assert_eq!(cleared["data"]["outcome"], "acknowledged", "{cleared:#}");
        assert_eq!(broker.retained("testing/lamp"), None, "a new subscriber gets nothing");
        collector.until_stored("venice", "testing/lamp", &["on", "kept", ""]);

        // The agent finds the change of the command, and made none itself.
        let mut agent = Mcp::start(&collector);
        let status = agent.call("mqtt_status", json!({ "request_id": id }));
        assert_eq!(status["data"]["receipt"], recorded);
        agent.end();
        let last = collector.mqtt(&["publish", "--profile", "venice", "testing/end", "--payload", "."]);
        assert_eq!(last["data"]["outcome"], "sent");
        assert_eq!(observer.until("testing/end ."), [
            "testing/lamp on", "testing/lamp kept", "testing/lamp ", "testing/end .",
        ]);
        assert_eq!(collector.stop(), 0);
    }
}

#[test]
fn real_a_refusal_of_the_broker_is_reported_as_far_as_it_says_so() {
    let Some(rig) = Rig::new() else { return };
    let broker = rig.broker("venice", 1883);
    broker.allow("operator", &["home/#", "testing/#"], &[]);
    rig.configure("", &[venice("5")]);
    let collector = rig.collector("collector", &["-v", &format!("{}:/data", rig.volume("history"))]);
    collector.until_ready();
    let refused = collector.mqtt(&["publish", "--profile", "venice", "testing/lamp", "--payload", "on", "--qos", "1"]);
    assert_eq!(refused["error"]["code"], "mqtt.broker.rejected", "{refused:#}");
    // "Not authorized".
    assert_eq!(refused["error"]["detail"]["reason_code"], 0x87, "{refused:#}");
}

/// The image reads its configuration from a read-only mount, so a profile is
/// switched off by an edit on the host and `mqttd reload`.
#[test]
fn real_a_profile_is_switched_off_and_on_without_a_restart() {
    let Some(rig) = Rig::new() else { return };
    let broker = rig.broker("venice", 1883);
    broker.allow("operator", &["home/#", "testing/#"], &["testing/#"]);
    let on = venice("5");
    let off = on.replace("id = 'venice'", "id = 'venice'\nenabled = false");
    rig.configure("", std::slice::from_ref(&on));
    let collector = rig.collector("collector", &["-v", &format!("{}:/data", rig.volume("history"))]);
    collector.until_ready();
    broker.publish("home/a", "1");
    collector.until_stored("venice", "home/a", &["1"]);
    let reload = || {
        let output = collector.exec(&["mqttd", "reload"]);
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    };

    let refused = collector.mqtt(&["disconnect", "--profile", "venice"]);
    assert_eq!(refused["ok"], false, "the file cannot be written: {refused:#}");
    assert_eq!(collector.connections()["venice"]["state"], "ready");

    rig.configure("", &[off]);
    reload();
    assert_eq!(collector.exec(&["mqttd", "health"]).status.code(), Some(1));
    assert_eq!(collector.connections()["venice"]["state"], "disabled");
    broker.publish("home/a", "missed");
    let publish = ["publish", "--profile", "venice", "testing/a", "--payload", "1", "--qos", "1"];
    assert_eq!(collector.mqtt(&publish)["error"]["code"], "mqtt.broker.unavailable");
    rig.configure("", &[on]);
    reload();
    collector.until_ready();
    broker.publish("home/a", "2");
    collector.until_stored("venice", "home/a", &["1", "2"]);
    let gaps = collector.mqtt(&["gaps", "--profile", "venice"]);
    assert!(gaps["data"]["items"].as_array().unwrap().iter().any(|gap| gap["reason"] == "disabled"));

    // The broker's own permission is what limits a change.
    assert_eq!(collector.mqtt(&publish)["data"]["outcome"], "acknowledged");
    broker.revoke("operator", "testing/#");
    assert_eq!(collector.mqtt(&publish)["error"]["code"], "mqtt.broker.rejected");
    broker.publish("home/a", "3");
    collector.until_stored("venice", "home/a", &["1", "2", "3"]);
}
