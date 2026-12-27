//! `mqttd reload`, and a daemon that has nothing to collect.

use std::process::Output;

use observed_mqtt::ErrorCode;
use observed_mqtt::wire::ConfigIdentityQuery;

use crate::broker::{Broker, Sent, qos1};
use crate::process::Site;

const NOWHERE: &str = "mqtt://127.0.0.1:1";

fn told(output: &Output) -> String {
    assert!(output.stdout.is_empty(), "diagnostics belong on standard error");
    String::from_utf8(output.stderr.clone()).unwrap()
}

#[tokio::test]
async fn an_edited_file_is_put_into_effect_without_a_restart() {
    let broker = Broker::new().await;
    let site = Site::new(&broker.url());
    let absent = site.reload();
    assert_eq!(absent.status.code(), Some(1));
    assert!(told(&absent).contains(ErrorCode::DaemonUnavailable.as_str()), "{}", told(&absent));

    let mut daemon = site.start(&[]);
    let mut peer = broker.serve().await;
    site.until_ready(&mut daemon).await;
    let same = site.reload();
    assert_eq!(same.status.code(), Some(0), "{}", told(&same));
    assert!(told(&same).contains("unchanged: venice"), "{}", told(&same));

    site.edit("rb-venice-one", "rb-changed");
    let changed = site.reload();
    assert_eq!(changed.status.code(), Some(0), "{}", told(&changed));
    assert!(told(&changed).contains("in effect") && told(&changed).contains("  changed: venice"));
    assert_eq!(peer.next().await, Sent::Disconnect);
    let mut peer = broker.serve().await;
    assert_eq!(peer.connect.client_id, "rb-changed");
    site.until_ready(&mut daemon).await;

    // Neither of these ends the session.
    site.edit("message_bytes = 64", "message_bytes = 65");
    let restart = site.reload();
    assert_eq!(restart.status.code(), Some(1));
    let text = told(&restart);
    assert!(text.contains(ErrorCode::DaemonRestartRequired.as_str()) && text.contains("limits"), "{text}");
    site.edit("message_bytes = 65", "message_bytes = 64\nnonsense = 1");
    let invalid = site.reload();
    assert_eq!(invalid.status.code(), Some(1));
    assert!(told(&invalid).contains("limits.nonsense"), "{}", told(&invalid));
    peer.publish(qos1(1, "home/a", b"1")).await;
    assert_eq!(peer.next().await, Sent::Puback(1));
    daemon.ask_to_stop();
    assert_eq!(daemon.exit().await.code(), Some(0), "{}", daemon.log());
}

/// The state right after installing, before any broker is added.
#[tokio::test]
async fn a_daemon_without_brokers_is_alive_and_idle() {
    let site = Site::new(NOWHERE);
    let text = std::fs::read_to_string(site.config()).unwrap();
    let head = text.split("[storage]").next().unwrap();
    std::fs::write(site.config(), format!("{head}profiles = []\n")).unwrap();
    let mut daemon = site.start(&[]);
    let status = site.until(&mut daemon, |status| status.storage.writable).await;
    assert!(status.idle && !status.ready);
    assert_eq!(site.health(&["--live"]).status.code(), Some(0));
    let health = site.health(&[]);
    assert_eq!(health.status.code(), Some(1));
    assert!(told(&health).contains("no broker is enabled"), "{}", told(&health));

    let broker = Broker::new().await;
    let table = format!(
        "[[profiles]]\nid = 'venice'\nurl = '{}'\nprotocol = '5'\nclient_id = 'rb'\n\
         subscriptions = [{{ filter = '#', qos = 1 }}]\n",
        broker.url()
    );
    std::fs::write(site.config(), format!("{head}{table}")).unwrap();
    let added = site.reload();
    assert!(told(&added).contains("added: venice"), "{}", told(&added));
    let _peer = broker.serve().await;
    site.until_ready(&mut daemon).await;
    assert_eq!(site.health(&[]).status.code(), Some(0));
}

/// Two daemons with the same contents in different files are told apart.
#[tokio::test]
async fn an_identity_belongs_to_one_file() {
    let site = Site::new(NOWHERE);
    let other = site.sibling("other-data", "other-run", NOWHERE);
    let (mut one, mut two) = (site.start(&[]), other.start(&[]));
    let mut bindings = Vec::new();
    for (site, daemon) in [(&site, &mut one), (&other, &mut two)] {
        site.until(daemon, |_| true).await;
        let identity = site.client().config_identity(&ConfigIdentityQuery {}).await.unwrap().data;
        assert!(!identity.binding.as_str().contains("toml"), "a path must not be told");
        bindings.push(identity.binding);
    }
    assert_ne!(bindings[0], bindings[1]);
    let refused = other.client().reload(bindings.remove(0)).await.outcome.unwrap_err();
    assert_eq!(refused.code(), ErrorCode::DaemonConfigMismatch);
}
