//! Changing a real broker with the shipped image: what arrives there, seen by a
//! subscriber of its own, and what the policy keeps away from it.

use serde_json::{Value, json};

use crate::rig::{Container, Mcp, PLAIN_PASSWORD, Rig, profile, until};

const TOKEN: &str = "/run/secrets/lab-control";

/// The service may write below `testing/`, by its own policy and by the
/// broker's rules.
const POLICY: &str = "[control]\nenabled = true\n[[control.grants]]\nprincipal = 'lab-cli'\n\
    token_file = '/run/secrets/lab-control'\nprofile = 'venice'\n\
    actions = ['publish', 'clear_retained']\ntopic_prefix = 'testing/'\nmax_qos = 1\n\
    allow_retain = true\n[[control.grants]]\nprincipal = 'lab-cli'\n\
    token_file = '/run/secrets/lab-control'\nprofile = 'venice'\n\
    actions = ['connect', 'disconnect']\n";

/// The profile, with a login that may also write.
fn venice(protocol: &str) -> String {
    profile("venice", "mqtt://127.0.0.1:1883", protocol, &["home/#", "testing/#"], PLAIN_PASSWORD)
        .replace("'historian'", "'operator'")
}

fn change(collector: &Container, arguments: &[&str]) -> Value {
    collector.mqtt(&[arguments, &["--control-token-file", TOKEN]].concat())
}

fn names(agent: &mut Mcp) -> Vec<String> {
    let tools = agent.request("tools/list", json!({}))["result"]["tools"].clone();
    tools.as_array().unwrap().iter().map(|tool| tool["name"].as_str().unwrap().to_string()).collect()
}

#[test]
fn real_a_granted_change_reaches_the_broker_exactly_once() {
    for protocol in ["3.1.1", "5"] {
        let Some(rig) = Rig::new() else { return };
        rig.secret("lab-control", &"5e".repeat(32));
        let broker = rig.broker("venice", 1883);
        broker.allow("operator", &["home/#", "testing/#"], &["testing/#"]);
        rig.configure(POLICY, &[venice(protocol)]);
        let collector = rig.collector("collector", &["-v", &format!("{}:/data", rig.volume("history"))]);
        collector.until_ready();

        // It is listening before anything is sent, and writes down everything.
        let observer = broker.observe("testing/#");
        let publish = ["publish", "--profile", "venice", "testing/lamp", "--qos", "1"];
        let sent = change(&collector, &[&publish[..], &["--payload", "on"]].concat());
        assert_eq!(sent["data"]["outcome"], "acknowledged", "{sent:#}");
        let id = sent["request_id"].as_str().unwrap();
        let found = change(&collector, &["status", "--request-id", id]);
        assert_eq!(found["data"]["receipt"], sent["data"]);

        let topic = ["--profile", "venice", "testing/lamp", "--confirm-topic", "testing/lamp"];
        let kept = change(&collector, &[&["publish"][..], &topic, &["--payload", "kept", "--retain"]].concat());
        assert_eq!(kept["data"]["outcome"], "sent", "{kept:#}");
        until("the broker to keep it", || match broker.retained("testing/lamp") {
            Some(payload) if payload == "kept" => Ok(()),
            other => Err(format!("{other:?}")),
        });
        let mut agent = Mcp::with_control(&collector, TOKEN);
        assert_eq!(names(&mut agent).len(), 16);
        let cleared = agent.call("mqtt_clear_retained", json!({
            "profile": "venice", "topic": "testing/lamp", "confirm_topic": "testing/lamp",
        }));
        assert_eq!(cleared["data"]["outcome"], "acknowledged", "{cleared:#}");
        assert_eq!(broker.retained("testing/lamp"), None, "a new subscriber gets nothing");
        collector.until_stored("venice", "testing/lamp", &["on", "kept", ""]);

        // Refused by the policy, although this login could write there.
        for topic in ["testing", "home/lamp", "Testing/lamp"] {
            let denied = agent.call("mqtt_publish", json!({ "profile": "venice", "topic": topic, "payload": "x" }));
            assert_eq!(denied["error"]["code"], "mqtt.control.denied", "{topic}: {denied:#}");
        }
        let last = agent.call("mqtt_publish", json!({ "profile": "venice", "topic": "testing/end", "payload": "." }));
        assert_eq!(last["data"]["outcome"], "sent");
        agent.end();
        assert_eq!(observer.until("testing/end ."), [
            "testing/lamp on", "testing/lamp kept", "testing/lamp ", "testing/end .",
        ]);
        assert_eq!(collector.stop(), 0);
    }
}

/// The policy allows it and the broker does not.
#[test]
fn real_a_refusal_of_the_broker_is_reported_as_far_as_it_says_so() {
    let Some(rig) = Rig::new() else { return };
    rig.secret("lab-control", &"5e".repeat(32));
    let broker = rig.broker("venice", 1883);
    broker.allow("operator", &["home/#", "testing/#"], &[]);
    rig.configure(POLICY, &[venice("5")]);
    let collector = rig.collector("collector", &["-v", &format!("{}:/data", rig.volume("history"))]);
    collector.until_ready();
    let refused = change(&collector, &["publish", "--profile", "venice", "testing/lamp", "--payload", "on", "--qos", "1"]);
    assert_eq!(refused["error"]["code"], "mqtt.broker.rejected", "{refused:#}");
    // "Not authorized".
    assert_eq!(refused["error"]["detail"]["reason_code"], 0x87, "{refused:#}");
}

#[test]
fn real_a_disconnected_profile_stays_so_and_control_can_be_taken_away() {
    let Some(rig) = Rig::new() else { return };
    rig.secret("lab-control", &"5e".repeat(32));
    let broker = rig.broker("venice", 1883);
    broker.allow("operator", &["home/#", "testing/#"], &["testing/#"]);
    rig.configure(POLICY, &[venice("3.1.1")]);
    let collector = rig.collector("collector", &["-v", &format!("{}:/data", rig.volume("history"))]);
    collector.until_ready();
    broker.publish("home/a", "1");
    collector.until_stored("venice", "home/a", &["1"]);

    let done = change(&collector, &["disconnect", "--profile", "venice"]);
    assert_eq!(done["data"]["outcome"], "disconnected", "{done:#}");
    assert_eq!(collector.exec(&["mqttd", "health"]).status.code(), Some(1));
    assert_eq!(collector.connections()["venice"]["state"], "stopped");
    broker.publish("home/a", "missed");
    let offline = change(&collector, &["publish", "--profile", "venice", "testing/a", "--payload", "1"]);
    assert_eq!(offline["error"]["code"], "mqtt.broker.unavailable");
    let again = change(&collector, &["connect", "--profile", "venice"]);
    assert_eq!(again["data"]["outcome"], "session_requested", "{again:#}");
    collector.until_ready();
    broker.publish("home/a", "2");
    collector.until_stored("venice", "home/a", &["1", "2"]);
    let gaps = collector.mqtt(&["gaps", "--profile", "venice"]);
    assert!(gaps["data"]["items"].as_array().unwrap().iter().any(|gap| gap["reason"] == "disabled"));

    // Take it all back: the policy off, the broker's permission revoked, and a
    // restart. The history stays, and collecting goes on as before.
    broker.revoke("operator", "testing/#");
    rig.configure("[control]\nenabled = false\n", &[venice("3.1.1")]);
    assert_eq!(collector.stop(), 0);
    collector.start_again();
    collector.until_ready();
    let denied = change(&collector, &["publish", "--profile", "venice", "testing/a", "--payload", "1"]);
    assert_eq!(denied["error"]["code"], "mqtt.control.denied");
    let mut agent = Mcp::with_control(&collector, TOKEN);
    assert_eq!(names(&mut agent).len(), 12, "restarting the agent's server takes its tools away");
    agent.end();
    broker.publish("home/a", "3");
    collector.until_stored("venice", "home/a", &["1", "2", "3"]);
}
