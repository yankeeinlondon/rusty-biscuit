//! Installing, using, stopping, and restoring the container.

use serde_json::{Value, json};

use crate::rig::{Container, Mcp, PASSWORD, PLAIN_PASSWORD, Rig, profile, skip_or_require, until};

/// The gaps in which the service was not running, latest first.
fn downtime(collector: &Container, profile: &str) -> Vec<Value> {
    let page = collector.mqtt(&["gaps", "--profile", profile]);
    let gaps = page["data"]["items"].as_array().unwrap().clone();
    gaps.into_iter().filter(|gap| gap["reason"] == "collector_down").collect()
}

#[test]
fn real_a_fresh_installation_serves_two_brokers_to_people_and_agents() {
    let Some(rig) = Rig::new() else { return };
    let venice = rig.broker("venice", 1883);
    let london = rig.broker("london", 2883);
    rig.configure("", &[
        profile("venice", "mqtts://127.0.0.1:1884", "3.1.1", &["home/#"], &format!("{PASSWORD}\nca_file = '/run/secrets/venice-ca.pem'")),
        profile("london", "ws://127.0.0.1:2885/mqtt", "5", &["home/#"], PLAIN_PASSWORD),
    ]);
    let history = format!("{}:/data", rig.volume("history"));
    let collector = rig.collector("collector", &["-v", &history]);
    collector.until_ready();

    let facts = collector.inspect();
    assert_eq!(facts["Config"]["User"], "10001:10001");
    assert_eq!(facts["Config"]["Tty"], false);
    assert_eq!(facts["HostConfig"]["ReadonlyRootfs"], true);
    assert_eq!(facts["HostConfig"]["Privileged"], false);
    assert!(facts["HostConfig"]["PortBindings"].as_object().is_none_or(|ports| ports.is_empty()));
    let environment = facts["Config"]["Env"].to_string();
    assert!(!environment.contains("DISPLAY") && !environment.contains(&rig.password), "{environment}");
    // The health check of the image, exactly as the engine runs it.
    let image = &facts["Config"]["Healthcheck"]["Test"];
    let check: Vec<&str> = image.as_array().unwrap().iter().skip(1).map(|part| part.as_str().unwrap()).collect();
    assert_eq!(collector.exec(&check).status.code(), Some(0), "{check:?}");

    // One topic, different bytes.
    venice.publish("home/kitchen", "21");
    london.publish("home/kitchen", "19");
    collector.until_stored("venice", "home/kitchen", &["21"]);
    collector.until_stored("london", "home/kitchen", &["19"]);

    // An agent gets the same answer, and has no way to change a broker.
    let mut agent = Mcp::start(&collector);
    let tools = agent.request("tools/list", json!({}))["result"]["tools"].clone();
    let names: Vec<&str> = tools.as_array().unwrap().iter().map(|tool| tool["name"].as_str().unwrap()).collect();
    assert_eq!(names.len(), 12, "{names:?}");
    for control in ["mqtt_publish", "mqtt_clear_retained", "mqtt_connect", "mqtt_disconnect"] {
        assert!(!names.contains(&control));
    }
    let answer = agent.call("mqtt_history", json!({ "profile": "venice", "topic": "home/kitchen" }));
    let same = collector.mqtt(&["history", "--profile", "venice", "home/kitchen"]);
    assert_eq!(answer["data"]["items"], same["data"]["items"]);
    agent.end();

    // Nobody is connected now, and collection goes on.
    venice.publish("home/kitchen", "22");
    collector.until_stored("venice", "home/kitchen", &["21", "22"]);
    collector.until_stored("london", "home/kitchen", &["19"]);
    assert_eq!(collector.stop(), 0);
}

#[test]
fn real_history_survives_a_stop_a_crash_and_a_restore() {
    let Some(rig) = Rig::new() else { return };
    let broker = rig.broker("venice", 1883);
    rig.configure("", &[profile("venice", "mqtt://127.0.0.1:1883", "3.1.1", &["home/#"], PLAIN_PASSWORD)]);
    let history = rig.volume("history");
    let collector = rig.collector("collector", &["-v", &format!("{history}:/data")]);
    collector.until_ready();
    broker.publish("home/a", "1");
    collector.until_stored("venice", "home/a", &["1"]);

    assert_eq!(collector.stop(), 0);
    collector.start_again();
    collector.until_ready();
    let gaps = downtime(&collector, "venice");
    assert!(gaps.len() == 1 && gaps[0]["uncertain"] == false, "{gaps:?}");
    broker.publish("home/a", "2");
    collector.until_stored("venice", "home/a", &["1", "2"]);

    collector.kill();
    collector.start_again();
    collector.until_ready();
    let gaps = downtime(&collector, "venice");
    assert!(gaps.len() == 2 && gaps[0]["uncertain"] == true, "{gaps:?}");
    broker.publish("home/a", "3");
    collector.until_stored("venice", "home/a", &["1", "2", "3"]);

    // The backup of observed-mqtt/docs/deployment.md, restored into a new volume.
    let topics = |collector: &Container| collector.mqtt(&["topics", "--profile", "venice"])["data"]["items"].clone();
    let before = topics(&collector);
    assert_eq!(before[0]["count"], 3);
    assert_eq!(collector.stop(), 0);
    let copy = rig.volume("restored");
    rig.helper(&[&format!("{history}:/from:ro"), &format!("{copy}:/to")], "cp -a /from/. /to/");
    let restored = rig.collector("restored", &["-v", &format!("{copy}:/data")]);
    restored.until_ready();
    assert_eq!(topics(&restored), before);
    broker.publish("home/a", "4");
    restored.until_stored("venice", "home/a", &["1", "2", "3", "4"]);
    assert_eq!(restored.stop(), 0);

    // Going back: the original has seen nothing of the copy.
    collector.start_again();
    collector.until_ready();
    assert_eq!(topics(&collector), before);
}

#[test]
fn real_abandoned_agent_sessions_leave_nothing_behind() {
    let Some(rig) = Rig::new() else { return };
    let broker = rig.broker("venice", 1883);
    rig.configure("", &[profile("venice", "mqtt://127.0.0.1:1883", "3.1.1", &["home/#"], PLAIN_PASSWORD)]);
    let collector = rig.collector("collector", &["-v", &format!("{}:/data", rig.volume("history"))]);
    collector.until_ready();

    // More waiting sessions than one profile allows watches.
    let watch = json!({ "profile": "venice", "filter": "home/#", "timeout": "30s" });
    for _ in 0..10 {
        let mut agent = Mcp::start(&collector);
        agent.ask("tools/call", json!({ "name": "mqtt_watch", "arguments": watch }));
        agent.abandon();
    }
    until("the sessions to end", || {
        let processes = collector.processes();
        if processes.contains("mqtt-mcp") { Err(processes) } else { Ok(()) }
    });
    broker.publish("home/a", "1");
    let mut agent = Mcp::start(&collector);
    let batch = agent.call("mqtt_watch", json!({ "profile": "venice", "filter": "home/#", "count": 1, "after_seq": "0" }));
    assert_eq!(batch["data"]["items"][0]["payload"], "1", "{batch:#}");
    agent.end();
    assert_eq!(collector.connections()["venice"]["reconnects"], 0);
}

#[test]
fn real_another_user_can_neither_ask_nor_pose_as_the_service() {
    let Some(rig) = Rig::new() else { return };
    if !rig.has_other_users() {
        return skip_or_require("an engine whose containers can have a second user");
    }
    rig.configure("", &[profile("venice", "mqtt://127.0.0.1:1", "3.1.1", &["home/#"], PLAIN_PASSWORD)]);
    let collector = rig.collector("collector", &["-v", &format!("{}:/data", rig.volume("history"))]);
    until("the service to answer", || {
        let live = collector.exec(&["mqttd", "health", "--live"]);
        if live.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&live.stderr).into_owned()) }
    });
    let ask = |container: &Container, user: &str| {
        let output = container.exec_with(&["--user", user], &["mqtt", "status", "--output", "json"]);
        assert_eq!(output.status.code(), Some(1));
        serde_json::from_slice::<Value>(&output.stdout).unwrap()["error"]["code"].clone()
    };
    assert_eq!(ask(&collector, "10002:10002"), "mqtt.path.unsafe");

    // A service of the other user, where the first one's programs look for
    // theirs.
    let (data, run) = (format!("{}:/data", rig.volume("other-data")), format!("{}:/run/mqtt", rig.volume("other-run")));
    rig.helper(&[&data, &run], "chown 10002:10002 /data /run/mqtt; chmod 700 /data /run/mqtt");
    let impostor = rig.collector("impostor", &["-v", &data, "-v", &run, "--user", "10002:10002"]);
    until("the other service to answer", || {
        let live = impostor.exec(&["mqttd", "health", "--live"]);
        if live.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&live.stderr).into_owned()) }
    });
    assert_eq!(ask(&impostor, "10001:10001"), "mqtt.path.unsafe");
}
