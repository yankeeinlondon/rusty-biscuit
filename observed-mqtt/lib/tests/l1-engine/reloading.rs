//! Putting an edited configuration into effect while messages arrive.

use std::time::Duration;

use observed_mqtt::config::Config;
use observed_mqtt::engine::Engine;
use observed_mqtt::error::{ConfigMismatch, ErrorDetail};
use observed_mqtt::model::{
    Application, ConfigBinding, ConnectionState, ControlOutcome, GapReason, Receipt, ReloadOutcome,
    ReloadReceipt, ReloadResult, RestartSetting,
};
use observed_mqtt::wire::{Operation, Request, RequestOrigin};
use observed_mqtt::{Error, ErrorCode};
use serde_json::json;
use sqlx::Executor as _;
use uuid::Uuid;

use crate::broker::{Authority, Broker, Peer, Sent, qos0, qos1, within};
use crate::rig::{Rig, Running, payloads, profile, request, venice};

fn milan(broker: &Broker) -> String {
    profile("milan", &broker.url(), "5", &[("#", 1)])
}

/// The profile `venice` with settings that make it another connection.
fn changed(broker: &Broker) -> String {
    venice(broker).replace("rb-venice", "rb-changed")
}

fn disabled(table: String) -> String {
    table.replacen("url = ", "enabled = false\nurl = ", 1)
}

async fn reload(engine: &Running) -> Result<ReloadResult, Error> {
    engine.reload(Uuid::new_v4()).await
}

/// The names in a result: added, changed, removed, unchanged.
fn names(result: &ReloadResult) -> [String; 4] {
    [&result.added, &result.changed, &result.removed, &result.unchanged].map(|list| {
        list.iter().map(|id| id.as_str()).collect::<Vec<_>>().join(" ")
    })
}

async fn receipt(engine: &Running, id: Uuid) -> Option<ReloadReceipt> {
    let query = request(json!({ "request_id": id }));
    match engine.handle.status(&query).await.unwrap().data.receipt {
        Some(Receipt::Reload(receipt)) => Some(receipt),
        Some(other) => panic!("{other:?}"),
        None => None,
    }
}

async fn session(engine: &Running, op: Operation) -> Result<ControlOutcome, Error> {
    let request = Request::from_arguments(op, json!({ "profile": "venice" })).unwrap();
    let change = engine.handle.control(Uuid::new_v4(), RequestOrigin::Library, request);
    within("a change", change).await.map(|answer| answer.data.outcome)
}

fn publish(topic: &str) -> Request {
    let arguments = json!({ "profile": "venice", "topic": topic, "payload": "on", "qos": 1 });
    Request::from_arguments(Operation::Publish, arguments).unwrap()
}

/// Longer than the longest wait between two attempts to connect.
async fn is_left_alone(broker: &Broker) -> bool {
    tokio::time::timeout(Duration::from_millis(100), broker.hang_up()).await.is_err()
}

/// The session goes on: its connection carries messages, and is the same one.
async fn assert_intact(engine: &Running, peer: &mut Peer, generation: i64, payload: &str) {
    peer.publish(qos0("proof/of/life", payload.as_bytes())).await;
    let query = json!({ "profile": "venice", "query": payload, "scope": "latest" });
    let found = async {
        loop {
            let page = engine.handle.search(&request(query.clone())).await.unwrap().data;
            if let Some(message) = page.items.first() {
                return message.generation.unwrap().get();
            }
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    };
    assert_eq!(within("a stored message", found).await, generation);
}

#[tokio::test]
async fn a_change_to_one_broker_leaves_the_connection_of_another_alone() {
    let (first, second) = (Broker::new().await, Broker::new().await);
    let rig = Rig::new();
    let engine = rig.start(&[venice(&first), milan(&second)]).await;
    let (mut old, mut other) = (first.serve().await, second.serve().await);
    engine.ready("venice").await;
    let before = engine.ready("milan").await;
    let handle = engine.handle.clone();
    let watch = tokio::spawn(async move {
        let query = json!({ "profile": "milan", "filter": "#", "count": 1, "timeout": "30s" });
        handle.watch(&request(query)).await.unwrap().data
    });
    tokio::task::yield_now().await;

    rig.config(&[changed(&first), milan(&second)]);
    let result = reload(&engine).await.unwrap();
    assert_eq!(result.application, Application::Applied);
    assert_eq!(names(&result), ["", "venice", "", "milan"]);
    assert_eq!(old.next().await, Sent::Disconnect);
    let new = first.serve().await;
    assert_eq!(new.connect.client_id, "rb-changed");
    let after = engine.ready("venice").await;
    assert_eq!(after.generation.unwrap().get(), 2);

    assert!(is_left_alone(&second).await, "a second connection");
    let unchanged = engine.connection("milan").await;
    assert_eq!((unchanged.generation, unchanged.reconnects), (before.generation, 0));
    other.publish(qos1(1, "home/a", b"1")).await;
    assert_eq!(payloads(&within("the watch", watch).await.unwrap().items), ["1"]);
    assert_eq!(other.next().await, Sent::Puback(1));
    // The first start is the only interruption there ever was.
    assert_eq!(engine.gaps("milan", GapReason::Startup).await.len(), 1);
}

#[tokio::test]
async fn a_reload_without_a_change_touches_nothing_and_adopts_the_file() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    rig.config(&["# A remark.".to_string(), venice(&broker)]);
    // The remark is an edit that is not in use yet.
    assert_eq!(session(&engine, Operation::Connect).await.unwrap_err().code(), ErrorCode::ConfigStaleEdit);
    for _ in 0..2 {
        let result = reload(&engine).await.unwrap();
        assert_eq!((result.application, names(&result)), (Application::Applied, ["", "", "", "venice"].map(String::from)));
    }
    assert!(peer.is_quiet().await);
    assert_eq!(session(&engine, Operation::Connect).await.unwrap(), ControlOutcome::SessionRequested);
    assert_intact(&engine, &mut peer, 1, "same").await;
}

/// The path in the configuration stays the same, so only the contents tell.
#[tokio::test]
async fn a_password_or_certificate_replaced_at_its_path_is_a_change() {
    let rig = Rig::new();
    let file = |name: &str| rig.dir.path().join(name);
    let authority = Authority::issuing("127.0.0.1");
    let both = format!("{}{}", authority.ca_pem, Authority::issuing("127.0.0.1").ca_pem);
    std::fs::write(file("ca.pem"), &authority.ca_pem).unwrap();
    std::fs::write(file("password"), "first").unwrap();
    let broker = Broker::at(([127, 0, 0, 1], 0).into(), "mqtts", Some(authority)).await;
    let table = venice(&broker) + "username = 'u'\npassword_file = 'password'\nca_file = 'ca.pem'\n";
    let engine = rig.start(&[table]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;

    std::fs::write(file("password"), "second").unwrap();
    assert_eq!(session(&engine, Operation::Disconnect).await.unwrap_err().code(), ErrorCode::ConfigStaleEdit);
    assert_eq!(names(&reload(&engine).await.unwrap())[1], "venice");
    assert_eq!(peer.next().await, Sent::Disconnect);
    let mut peer = broker.serve().await;
    assert_eq!(peer.connect.password.as_deref(), Some("second"));

    std::fs::write(file("ca.pem"), both).unwrap();
    assert_eq!(names(&reload(&engine).await.unwrap())[1], "venice");
    assert_eq!(peer.next().await, Sent::Disconnect);
    let mut peer = broker.serve().await;
    let generation = engine.ready("venice").await.generation.unwrap().get();

    // One that cannot be used is found out before anything ends.
    for (name, contents) in [("ca.pem", Some("nonsense")), ("password", Some("")), ("password", None)] {
        let good = std::fs::read(file(name)).unwrap();
        match contents {
            Some(contents) => std::fs::write(file(name), contents).unwrap(),
            None => std::fs::remove_file(file(name)).unwrap(),
        }
        let error = reload(&engine).await.unwrap_err();
        assert_eq!(error.code(), ErrorCode::ConfigInvalid);
        let key = if name == "password" { "password_file" } else { "ca_file" };
        let expected = format!("profiles[0].{key}");
        assert!(matches!(error.detail(), Some(ErrorDetail::Config { field: Some(field), .. }) if *field == expected));
        std::fs::write(file(name), good).unwrap();
    }
    assert_intact(&engine, &mut peer, generation, "still").await;
}

#[tokio::test]
async fn a_setting_that_needs_a_restart_holds_every_change_back() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let write = |text: &str| std::fs::write(rig.dir.path().join("mqtt.toml"), text).unwrap();
    let head = "version = 1\ndata_dir = 'data'\nruntime_dir = 'run'\n";
    for (head, expected) in [
        (head.replace("'data'", "'elsewhere'"), vec![RestartSetting::DataDir]),
        (head.replace("'run'", "'elsewhere'"), vec![RestartSetting::RuntimeDir]),
        (format!("{head}[storage]\nretention_days = 5\n"), vec![RestartSetting::Storage]),
        (
            format!("{head}[limits]\nmessage_bytes = 5\n[storage]\nbatch_ms = 5\n"),
            vec![RestartSetting::Limits, RestartSetting::Storage],
        ),
    ] {
        write(&format!("{head}{}", changed(&broker)));
        let id = Uuid::new_v4();
        let result = engine.reload(id).await.unwrap();
        assert_eq!((result.application, &result.restart), (Application::RestartRequired, &expected));
        assert_eq!(names(&result)[1], "venice", "what a restart would change");
        let recorded = receipt(&engine, id).await.unwrap();
        assert_eq!((recorded.outcome, recorded.result), (ReloadOutcome::RestartRequired, Some(result)));
    }
    // Neither did it count as being in use.
    assert_eq!(session(&engine, Operation::Disconnect).await.unwrap_err().code(), ErrorCode::ConfigStaleEdit);
    assert!(!rig.dir.path().join("elsewhere").exists());
    assert_intact(&engine, &mut peer, 1, "same").await;

    assert!(engine.stop().await.clean);
    rig.settings = "[limits]\nmessage_bytes = 5".to_string();
    let engine = rig.start(&[changed(&broker)]).await;
    let peer = broker.serve().await;
    assert_eq!(peer.connect.client_id, "rb-changed");
    engine.ready("venice").await;
}

#[tokio::test]
async fn an_unusable_file_and_a_reload_meant_for_another_service_change_nothing() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut peer = broker.serve().await;
    engine.ready("venice").await;
    let path = rig.dir.path().join("mqtt.toml");
    for contents in [Some("version = 1\nnonsense = 1\n"), Some("version ="), Some(""), None] {
        match contents {
            Some(contents) => std::fs::write(&path, contents).unwrap(),
            None => std::fs::remove_file(&path).unwrap(),
        }
        let id = Uuid::new_v4();
        let error = engine.reload(id).await.unwrap_err();
        assert_eq!(error.code(), ErrorCode::ConfigInvalid, "{contents:?}");
        let recorded = receipt(&engine, id).await.unwrap();
        assert_eq!((recorded.outcome, recorded.error), (ReloadOutcome::Failed, Some(ErrorCode::ConfigInvalid)));
        assert!(recorded.finished_at.is_some() && recorded.result.is_none());
        // A single profile cannot be changed either.
        session(&engine, Operation::Disconnect).await.unwrap_err();
    }

    rig.config(&[changed(&broker)]);
    let other: ConfigBinding = serde_json::from_value(json!("ab".repeat(32))).unwrap();
    let id = Uuid::new_v4();
    let error = engine.handle.reload(id, RequestOrigin::Library, &other).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::DaemonConfigMismatch);
    let detail = ErrorDetail::ConfigMismatch { problem: ConfigMismatch::OtherFile };
    assert_eq!(error.detail(), Some(&detail));
    assert_eq!(receipt(&engine, id).await, None, "refused before anything was recorded");
    assert_intact(&engine, &mut peer, 1, "same").await;
}

/// The path that the service was started with leads to another file now. That
/// file may be somebody else's, so it is not taken for an edit.
#[cfg(unix)]
#[tokio::test]
async fn a_path_that_leads_elsewhere_now_is_not_followed() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    rig.config(&[venice(&broker)]);
    let real = rig.dir.path().join("mqtt.toml");
    let (link, other) = (rig.dir.path().join("link.toml"), rig.dir.path().join("other.toml"));
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let engine = Engine::start_with(Config::load(&link).unwrap(), rig.options.clone()).await.unwrap();
    let mut peer = broker.serve().await;
    let handle = engine.handle();
    let binding = handle.config_identity(&request(json!({}))).await.unwrap().data.binding;
    let reload = async || {
        let answer = handle.reload(Uuid::new_v4(), RequestOrigin::Library, &binding).await;
        answer.map(|answer| names(&answer.data))
    };
    assert_eq!(reload().await.unwrap()[3], "venice");

    std::fs::copy(&real, &other).unwrap();
    std::fs::remove_file(&link).unwrap();
    std::os::unix::fs::symlink(&other, &link).unwrap();
    let error = reload().await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::DaemonConfigMismatch);
    let detail = ErrorDetail::ConfigMismatch { problem: ConfigMismatch::PathMoved };
    assert_eq!(error.detail(), Some(&detail));
    assert!(peer.is_quiet().await);
}

/// What was collected under a name stays readable under it, whatever happens
/// to the profile.
#[tokio::test]
async fn a_removed_profile_keeps_its_history_and_continues_it_when_it_returns() {
    let (first, second) = (Broker::new().await, Broker::new().await);
    let rig = Rig::new();
    let engine = rig.start(&[venice(&first), milan(&second)]).await;
    let (mut peer, _other) = (first.serve().await, second.serve().await);
    engine.ready("milan").await;
    peer.publish(qos1(1, "home/a", b"before")).await;
    engine.stored("venice", 1).await;
    let history = async |engine: &Running| {
        let query = request(json!({ "profile": "venice", "topic": "home/a" }));
        let page = engine.handle.history(&query).await.unwrap().data;
        page.items.iter().map(|item| item.payload.payload.clone()).collect::<Vec<_>>()
    };

    rig.config(&[milan(&second)]);
    assert_eq!(names(&reload(&engine).await.unwrap()), ["", "", "venice", "milan"]);
    let listed = engine.handle.connections(&request(json!({}))).await.unwrap().data.items;
    assert_eq!(listed.len(), 1);
    assert!(engine.status().await.ready, "the only one left is ready");
    assert_eq!(history(&engine).await, ["before"]);
    let query = json!({ "profile": "venice", "filter": "#", "timeout": "1s" });
    assert_eq!(engine.watch(query).await.unwrap_err().code(), ErrorCode::ProfileUnknown);

    assert!(engine.stop().await.clean);
    let engine = rig.start(&[milan(&second)]).await;
    let _other = second.serve().await;
    engine.ready("milan").await;
    assert_eq!(history(&engine).await, ["before"], "after a restart");

    // Under another address.
    let moved = Broker::new().await;
    rig.config(&[milan(&second), venice(&moved)]);
    assert_eq!(names(&reload(&engine).await.unwrap()), ["venice", "", "", "milan"]);
    let mut peer = moved.serve().await;
    let connection = engine.ready("venice").await;
    assert_eq!(connection.generation.unwrap().get(), 2, "its numbers go on");
    peer.publish(qos1(1, "home/a", b"after")).await;
    assert_eq!(payloads(&engine.stored("venice", 2).await), ["before", "after"]);
    assert_eq!(history(&engine).await, ["after", "before"]);
    let away = engine.gaps("venice", GapReason::Disabled).await;
    assert!(!away.is_empty() && away.iter().all(|gap| gap.end.is_some()), "{away:?}");
}

#[tokio::test]
async fn a_service_with_nothing_to_do_is_idle_and_gets_to_work_by_a_reload() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.settings = "profiles = []".to_string();
    let engine = rig.start(&[]).await;
    let status = engine.status().await;
    assert_eq!((status.idle, status.ready, status.profiles_ready), (true, false, 0));

    rig.settings.clear();
    rig.config(&[disabled(venice(&broker))]);
    assert_eq!(names(&reload(&engine).await.unwrap()), ["venice", "", "", ""]);
    assert_eq!(engine.connection("venice").await.state, ConnectionState::Disabled);
    assert!(engine.status().await.idle);
    assert!(is_left_alone(&broker).await);
    let refused = publish("a");
    let refused = engine.handle.control(Uuid::new_v4(), RequestOrigin::Library, refused).await.unwrap_err();
    assert_eq!(refused.code(), ErrorCode::BrokerUnavailable);

    rig.config(&[venice(&broker)]);
    assert_eq!(names(&reload(&engine).await.unwrap()), ["", "venice", "", ""]);
    let _peer = broker.serve().await;
    engine.ready("venice").await;
    let status = engine.status().await;
    assert_eq!((status.idle, status.ready, status.profiles_ready), (false, true, 1));

    // A disabled profile does not count against the others.
    rig.config(&[venice(&broker), disabled(profile("milan", "mqtt://127.0.0.1:1", "5", &[("#", 1)]))]);
    reload(&engine).await.unwrap();
    assert!(engine.status().await.ready);

    rig.settings = "profiles = []".to_string();
    rig.config(&[]);
    reload(&engine).await.unwrap();
    assert!(engine.status().await.idle);
    assert!(engine.stop().await.clean);
}

/// Everything that may be under way when a session is replaced.
#[tokio::test]
async fn a_replaced_session_finishes_what_it_accepted_and_nothing_crosses_over() {
    for protocol in ["3.1.1", "5"] {
        let broker = Broker::new().await;
        let mut rig = Rig::new();
        // The messages below are stored only because the session ends.
        rig.settings = "[storage]\nbatch_ms = 1000".to_string();
        let table = profile("venice", &broker.url(), protocol, &[("#", 1)]);
        let engine = rig.start(std::slice::from_ref(&table)).await;
        let mut old = broker.serve().await;
        engine.ready("venice").await;

        let watch = {
            let handle = engine.handle.clone();
            let query = request(json!({ "profile": "venice", "filter": "other", "timeout": "30s" }));
            tokio::spawn(async move { handle.watch(&query).await })
        };
        let (sent, handle) = (Uuid::new_v4(), engine.handle.clone());
        let sending =
            tokio::spawn(async move { handle.control(sent, RequestOrigin::Cli, publish("lamp")).await });
        let message = old.published_next().await;
        for id in 1..=3 {
            old.publish(qos1(id, "home/a", format!("{id}").as_bytes())).await;
        }
        engine.until_status(|status| status.queue.messages == 3).await;

        rig.config(&[table.replace("rb-venice", "rb-changed")]);
        let (handle, binding, id) = (engine.handle.clone(), engine.binding().await, Uuid::new_v4());
        let reloading =
            tokio::spawn(async move { handle.reload(id, RequestOrigin::Library, &binding).await });
        // The loss of coverage is told at once, not when the session has ended.
        let lost = within("the watch", watch).await.unwrap().unwrap_err();
        assert_eq!(lost.code(), ErrorCode::WatchUncovered);
        assert!(!reloading.is_finished() && !sending.is_finished());
        assert_eq!(receipt(&engine, id).await.unwrap().outcome, ReloadOutcome::Pending);
        // Too late for this session, and too early for the next.
        let late = engine.handle.control(Uuid::new_v4(), RequestOrigin::Cli, publish("late"));
        assert_eq!(within("a refusal", late).await.unwrap_err().code(), ErrorCode::BrokerUnavailable);
        old.publish(qos1(4, "home/a", b"late")).await;

        old.puback(message.id, 0).await;
        let done = sending.await.unwrap().unwrap().data;
        assert_eq!(done.outcome, ControlOutcome::Acknowledged);
        let result = within("the reload", reloading).await.unwrap().unwrap().data;
        assert_eq!(names(&result)[1], "venice");
        for id in 1..=3 {
            assert_eq!(old.next().await, Sent::Puback(id), "{protocol}");
        }
        assert_eq!(old.next().await, Sent::Disconnect);
        let recorded = receipt(&engine, id).await.unwrap();
        assert_eq!((recorded.outcome, recorded.result), (ReloadOutcome::Applied, Some(result)));

        let mut new = broker.serve().await;
        engine.ready("venice").await;
        // The same packet identifier belongs to another connection now.
        new.publish(qos1(1, "home/a", b"new")).await;
        let stored = engine.stored("venice", 4).await;
        assert_eq!(payloads(&stored), ["1", "2", "3", "new"]);
        let generations: Vec<_> = stored.iter().map(|item| item.generation.unwrap().get()).collect();
        assert_eq!(generations, [1, 1, 1, 2]);
        assert_eq!(new.next().await, Sent::Puback(1));
        assert!(new.is_quiet().await, "something was sent again");

        // One interruption, from the last message accepted to the new session.
        let gaps = engine.gaps("venice", GapReason::Startup).await;
        let [_, replaced] = &gaps[..] else { panic!("{gaps:?}") };
        assert!(replaced.start >= stored[2].received_at && replaced.end.unwrap() <= stored[3].received_at);
        assert!(engine.stop().await.clean);
    }
}

#[tokio::test]
async fn a_message_nobody_acknowledges_does_not_hold_a_replacement_up() {
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    rig.options.tuning.publish_timeout = Duration::from_millis(100);
    let engine = rig.start(&[venice(&broker)]).await;
    let mut old = broker.serve().await;
    engine.ready("venice").await;
    let handle = engine.handle.clone();
    let sending = tokio::spawn(async move {
        handle.control(Uuid::new_v4(), RequestOrigin::Cli, publish("lamp")).await
    });
    old.published_next().await;
    rig.config(&[changed(&broker)]);
    reload(&engine).await.unwrap();
    assert_eq!(sending.await.unwrap().unwrap_err().code(), ErrorCode::PublishUnknown);
    let mut new = broker.serve().await;
    engine.ready("venice").await;
    assert!(new.is_quiet().await, "it was sent again");
}

#[tokio::test]
async fn reloads_that_come_together_take_turns() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut old = broker.serve().await;
    engine.ready("venice").await;
    rig.config(&[changed(&broker)]);
    let (one, two) = tokio::join!(reload(&engine), reload(&engine));
    let mut results = [names(&one.unwrap()), names(&two.unwrap())];
    results.sort();
    assert_eq!(results, [["", "", "", "venice"], ["", "venice", "", ""]]);
    assert_eq!(old.next().await, Sent::Disconnect);
    let _new = broker.serve().await;
    engine.ready("venice").await;
    assert!(is_left_alone(&broker).await);
}

/// Once a session has ended there is no way back, so the engine gives up
/// rather than run with a state that the archive does not know of.
#[tokio::test]
async fn a_change_that_cannot_be_recorded_ends_the_engine() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let mut engine = rig.start(&[venice(&broker)]).await;
    let _old = broker.serve().await;
    engine.ready("venice").await;
    let mut raw = engine.raw().await;
    raw.execute(
        "CREATE TRIGGER fault BEFORE INSERT ON gaps WHEN NEW.reason = 'startup'
         BEGIN SELECT RAISE(ABORT, 'no'); END",
    )
    .await
    .unwrap();
    rig.config(&[changed(&broker)]);
    let id = Uuid::new_v4();
    assert_eq!(engine.reload(id).await.unwrap_err().code(), ErrorCode::StorageFailed);
    within("the failure", engine.engine.failed()).await;
    assert!(is_left_alone(&broker).await, "the new session must not start");
    raw.execute("DROP TRIGGER fault").await.unwrap();
    engine.stop().await;

    let engine = rig.start(&[changed(&broker)]).await;
    let _new = broker.serve().await;
    engine.ready("venice").await;
    let recorded = receipt(&engine, id).await.unwrap();
    assert_eq!((recorded.outcome, recorded.result), (ReloadOutcome::Unknown, None));
}

#[tokio::test]
async fn a_stop_waits_for_a_reload_under_way() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let mut old = broker.serve().await;
    engine.ready("venice").await;
    let handle = engine.handle.clone();
    let sending = tokio::spawn(async move {
        handle.control(Uuid::new_v4(), RequestOrigin::Cli, publish("lamp")).await
    });
    let message = old.published_next().await;
    rig.config(&[changed(&broker)]);
    let (handle, binding, id) = (engine.handle.clone(), engine.binding().await, Uuid::new_v4());
    let reloading = tokio::spawn(async move { handle.reload(id, RequestOrigin::Cli, &binding).await });
    let begun = async {
        while engine.connection("venice").await.state == ConnectionState::Ready {
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    };
    within("the session to end", begun).await;
    let stopping = tokio::spawn(engine.stop());
    old.puback(message.id, 0).await;
    sending.await.unwrap().unwrap();
    assert!(within("the stop", stopping).await.unwrap().clean);
    let result = reloading.await.unwrap().unwrap().data;

    let engine = rig.start(&[changed(&broker)]).await;
    let recorded = receipt(&engine, id).await.unwrap();
    assert_eq!((recorded.outcome, recorded.result), (ReloadOutcome::Applied, Some(result)));
}

/// Enabling and disabling a profile is saved, so it holds after a restart.
#[tokio::test]
async fn a_disconnected_profile_stays_so_after_a_restart() {
    let broker = Broker::new().await;
    let rig = Rig::new();
    let engine = rig.start(&[venice(&broker)]).await;
    let _peer = broker.serve().await;
    engine.ready("venice").await;
    let path = rig.dir.path().join("mqtt.toml");
    let before = std::fs::read_to_string(&path).unwrap();
    session(&engine, Operation::Disconnect).await.unwrap();
    assert!(!Config::load(&path).unwrap().profiles[0].enabled);
    assert!(engine.stop().await.clean);

    let start = async || Engine::start_with(Config::load(&path).unwrap(), rig.options.clone()).await.unwrap();
    let engine = start().await;
    assert!(is_left_alone(&broker).await);
    let request = Request::from_arguments(Operation::Connect, json!({ "profile": "venice" })).unwrap();
    engine.handle().control(Uuid::new_v4(), RequestOrigin::Cli, request).await.unwrap();
    let _peer = broker.serve().await;
    let after = std::fs::read_to_string(&path).unwrap();
    assert!(after.starts_with(before.split("[[profiles]]").next().unwrap()), "{after}");
    assert!(Config::load(&path).unwrap().profiles[0].enabled);
}

/// As with a configuration that is mounted into a container.
#[cfg(unix)]
#[tokio::test]
async fn a_configuration_that_cannot_be_written_is_reloaded_but_not_edited() {
    use std::os::unix::fs::PermissionsExt as _;
    let broker = Broker::new().await;
    let mut rig = Rig::new();
    // The archive stays outside of what becomes read-only.
    let archive = crate::private_temp::private_temp();
    let folder: std::path::PathBuf = rig.dir.path().join("mounted");
    std::fs::create_dir(&folder).unwrap();
    let path = folder.join("mqtt.toml");
    let text = |table: String| {
        let base = archive.path().display();
        format!("version = 1\ndata_dir = '{base}/data'\nruntime_dir = '{base}/run'\n{table}")
    };
    std::fs::write(&path, text(venice(&broker))).unwrap();
    rig.options.tuning.heartbeat = Duration::from_secs(1);
    let engine = Engine::start_with(Config::load(&path).unwrap(), rig.options.clone()).await.unwrap();
    let mut peer = broker.serve().await;
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o500)).unwrap();
    if std::fs::write(folder.join("probe"), "").is_ok() {
        return; // Nothing is read-only for root.
    }
    let handle = engine.handle();
    let request = Request::from_arguments(Operation::Disconnect, json!({ "profile": "venice" })).unwrap();
    let error = handle.control(Uuid::new_v4(), RequestOrigin::Cli, request).await.unwrap_err();
    assert_eq!(error.code(), ErrorCode::PathUnsafe, "{error}");
    assert!(peer.is_quiet().await, "the session goes on");

    std::fs::write(&path, text(changed(&broker))).unwrap();
    let binding = handle.config_identity(&crate::rig::request(json!({}))).await.unwrap().data.binding;
    let result = handle.reload(Uuid::new_v4(), RequestOrigin::Cli, &binding).await;
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(names(&result.unwrap().data)[1], "venice");
    assert_eq!(broker.serve().await.connect.client_id, "rb-changed");
}
