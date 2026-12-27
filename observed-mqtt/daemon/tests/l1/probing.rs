//! `mqttd probe` as the program that setup runs. What an attempt finds out is
//! tested in the `observed-mqtt` library.

use std::fs;
use std::io::Write as _;
use std::process::{Output, Stdio};

use biscuit_test_harness::bin_exe;
use observed_mqtt::ErrorCode;
use observed_mqtt::error::{ConnectionProblem, ErrorDetail, ProbeProblem};
use observed_mqtt::helper::Helper;
use observed_mqtt::model::Grant;
use observed_mqtt::probe::{
    MAX_PROBE_BYTES, ProbeReason, ProbeReply, ProbeRequest, ProbeStage, ProbeVersion,
};
use serde_json::{Value, json};

use crate::broker::{Broker, LIMIT, Sent, qos0, within};
use crate::private_temp::private_temp;
use crate::process::{PATIENCE, mqttd};

const SECRET: &str = "marker-5f1c";

fn request(url: &str) -> Value {
    json!({
        "version": 1,
        "url": url,
        "protocol": "3.1.1",
        "client_id": "observed-mqtt-trial-0123456789abcdef0123456789abcdef",
        "subscriptions": [{ "filter": "home/#", "qos": 1 }],
        "login": { "username": "historian", "password": SECRET },
    })
}

async fn helper() -> Helper {
    Helper::open(bin_exe!("mqttd"), PATIENCE).await.unwrap()
}

fn answer_to(input: &[u8]) -> Output {
    let mut command = mqttd(&["probe"]);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    // It may stop reading early.
    let _ = child.stdin.take().unwrap().write_all(input);
    child.wait_with_output().unwrap()
}

/// Neither a configuration nor an archive is needed, and none is made.
#[tokio::test]
async fn it_answers_the_real_caller_without_a_configuration() {
    let home = private_temp();
    let broker = Broker::new().await;
    let request = request(&broker.url()).to_string();
    let mut command = mqttd(&["probe"]);
    for variable in ["HOME", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "APPDATA", "LOCALAPPDATA"] {
        command.env(variable, home.path());
    }
    command.current_dir(home.path());
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    child.stdin.take().unwrap().write_all(request.as_bytes()).unwrap();
    let mut peer = broker.serve().await;
    peer.publish(qos0("home/private", b"private words")).await;
    assert_eq!(peer.connect.password.as_deref(), Some(SECRET));
    assert_eq!(peer.next().await, Sent::Disconnect);

    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
    let request = ProbeRequest::decode(request.as_bytes()).unwrap();
    assert!(ProbeReply::decode(&output.stdout, &request).unwrap().is_success());
    let said = String::from_utf8(output.stdout).unwrap();
    for private in [SECRET, "historian", "private", "home/"] {
        assert!(!said.contains(private), "{said}");
    }
    assert_eq!(fs::read_dir(home.path()).unwrap().count(), 0);
}

#[tokio::test]
async fn the_library_finds_out_through_it_what_a_broker_said() {
    let broker = Broker::new().await;
    let request = ProbeRequest::decode(request(&broker.url()).to_string().as_bytes()).unwrap();
    let helper = helper().await;
    let (reply, _peer) = tokio::join!(helper.probe(&request), broker.granting(|_| 0x80));
    let grants = vec![Grant::Refused { reason_code: 0x80 }];
    assert_eq!(reply.unwrap(), ProbeReply::Subscribed { grants });

    let (reply, ()) = tokio::join!(helper.probe(&request), broker.hang_up());
    let ProbeReply::Ended { stage: ProbeStage::Greeting, reason } = reply.unwrap() else { panic!() };
    assert!(matches!(reason, ProbeReason::Connection { problem: ConnectionProblem::Closed, .. }), "{reason:?}");
}

/// Giving up on a trial ends the program, which ends its connection.
#[tokio::test]
async fn it_ends_with_the_caller_and_with_the_deadline() {
    let broker = Broker::new().await;
    let request = ProbeRequest::decode(request(&broker.url()).to_string().as_bytes()).unwrap();
    let helper = helper().await;
    let trial = tokio::spawn(async move { helper.probe(&request).await });
    let mut peer = broker.accept().await;
    trial.abort();
    assert_eq!(peer.next().await, Sent::Nothing);
    assert!(broker.is_quiet().await);

    let request = ProbeRequest::decode(self::request(&broker.url()).to_string().as_bytes()).unwrap();
    // Too short for an answer, and long enough to be asked for the version.
    let hasty = Helper::open(bin_exe!("mqttd"), LIMIT / 2).await.unwrap();
    let (reply, mut peer) = tokio::join!(hasty.probe(&request), broker.accept());
    let error = reply.unwrap_err();
    assert_eq!(error.code(), ErrorCode::ProbeFailed);
    let timeout = ErrorDetail::Probe { problem: ProbeProblem::Timeout };
    assert_eq!(error.detail(), Some(&timeout));
    assert_eq!(within("the end of the program", peer.next()).await, Sent::Nothing);
}

#[test]
fn a_request_it_does_not_understand_has_no_answer() {
    let mut newer = request("mqtt://127.0.0.1:1");
    newer["version"] = json!(2);
    let mut unknown = request("mqtt://127.0.0.1:1");
    unknown["publish"] = json!("home/a");
    let twice = r#"{"version": 1, "version": 1}"#.to_string();
    let endless = " ".repeat(MAX_PROBE_BYTES + 1);
    for input in [String::new(), "{".into(), newer.to_string(), unknown.to_string(), twice, endless] {
        let output = answer_to(input.as_bytes());
        let shown: String = input.chars().take(80).collect();
        assert_eq!(output.status.code(), Some(1), "{shown}");
        assert!(output.stdout.is_empty(), "{shown}");
        let message = String::from_utf8(output.stderr).unwrap();
        assert!(message.starts_with("mqttd: ") && !message.contains(SECRET), "{message}");
    }
}

/// Setup asks for the version, so a person need not know of the command.
#[test]
fn it_tells_its_version_and_is_not_in_the_help() {
    let output = mqttd(&["probe", "--version"]).output().unwrap();
    assert!(output.status.success());
    assert_eq!(ProbeVersion::decode(&output.stdout), Ok(ProbeVersion::CURRENT));
    let help = mqttd(&["--help"]).output().unwrap();
    assert!(!String::from_utf8(help.stdout).unwrap().contains("probe"));
}
