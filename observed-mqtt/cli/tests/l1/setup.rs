//! `mqtt connect` as a script uses it, with real trials by `mqttd` against a
//! scripted broker.

use std::fs;
use std::io::Write as _;
use std::process::{Command, Stdio};

use observed_mqtt::config_edit::{EditSnapshot, binding_of};
use observed_mqtt::model::ConnectionState;
use observed_mqtt::profile::Protocol;
use observed_mqtt::wire::ConnectionsQuery;
use serde_json::{Value, json};

use crate::broker::{Authority, Broker, LIMIT, Sent};
use crate::command::Ran;
use crate::fake::{Fake, Reply};
use crate::interruption::{end, interrupt};
use crate::schemas::assert_conforms;
use crate::site::{EMPTY, SETTINGS, Site};

const SECRET: &str = "hunter2-marker";

async fn run(mut command: Command) -> Ran {
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    end(command.spawn().unwrap()).await
}

/// Run with a data format, and check the answer against the schema.
async fn setup(site: &Site, arguments: &[&str]) -> Value {
    let ran = run(site.command(&[&["connect", "--output", "json"], arguments].concat())).await;
    let answer = ran.json();
    assert_conforms("setup", &answer);
    assert_eq!(ran.code, Some(i32::from(answer["ok"] == false)), "{answer:#}");
    answer
}

fn profile(id: &str, url: &str) -> String {
    format!(
        "[[profiles]]\nid = '{id}' # {id} by hand\nurl = '{url}'\nprotocol = '3.1.1'\nclient_id = 'rb-{id}'\n\
         subscriptions = [{{ filter = 'home/#', qos = 0 }}]\n"
    )
}

fn assert_nothing_saved(site: &Site, before: &str) {
    assert_eq!(site.text(), before);
    assert_eq!(site.secrets(), Vec::<String>::new());
}

fn binding(site: &Site) -> String {
    serde_json::to_value(binding_of(&site.config()).unwrap()).unwrap().as_str().unwrap().to_string()
}

#[tokio::test]
async fn a_script_adds_a_broker_that_was_tried_and_the_password_stays_private() {
    let site = Site::with(EMPTY);
    let broker = Broker::new().await;
    fs::write(site.path("password"), format!("{SECRET}\n")).unwrap();
    let url = broker.url();
    // The spaces are padding here, and part of the value in a filter or username.
    let address = format!(" {url} ");
    let password = site.path("password");
    let arguments = [
        "--add", "--name", "venice", "--address", &address, "--filter", "home/#", "--filter", " a, b/+/c ", "--username", " reader ",
        "--password-file", password.to_str().unwrap(), "--allow-plaintext",
    ];
    let (answer, peer) = tokio::join!(setup(&site, &arguments), broker.serve());
    assert_eq!(peer.connect.username.as_deref(), Some(" reader "));
    assert_eq!(peer.connect.password.as_deref(), Some(SECRET));
    assert_eq!(answer["data"], json!({ "affected": ["venice"], "file_changed": true, "application": "stopped" }));
    assert_eq!(answer["warnings"], json!(["mqtt.setup.can_publish"]));

    let config = site.loaded();
    let saved = &config.profiles[0];
    assert_eq!((saved.url.to_string(), saved.protocol, saved.enabled), (url, Protocol::V5, true));
    let client_id = saved.client_id.as_str();
    assert!(client_id.starts_with("observed-mqtt-venice-") && client_id != peer.connect.client_id, "{client_id}");
    let login = saved.login.as_ref().unwrap();
    assert_eq!(login.username, " reader ");
    assert_eq!(fs::read_to_string(login.password_file.as_ref().unwrap()).unwrap().trim_end(), SECRET);
    let filters: Vec<(&str, i64)> =
        saved.subscriptions.iter().map(|one| (one.filter.as_str(), i64::from(one.qos))).collect();
    assert_eq!(filters, [("home/#", 1), (" a, b/+/c ", 1)]);

    let text = site.text();
    assert!(text.contains("# Kept by hand.") && text.contains("# on the big disk"), "{text}");
    // The arguments and variables of `mqttd` are in `seen`.
    assert!(site.seen().contains("probe"));
    for place in [&text, &site.seen(), &answer.to_string()] {
        assert!(!place.contains(SECRET), "{place}");
    }
}

#[tokio::test]
async fn a_password_can_come_from_standard_input_and_a_missing_file_is_created() {
    let site = Site::new();
    let broker = Broker::new().await;
    let url = broker.url();
    let mut command = site.command(&[
        "connect", "--add", "--name", "venice", "--address", &url, "--filter", "#", "--username", "reader",
        "--password-stdin", "--allow-plaintext",
    ]);
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = command.spawn().unwrap();
    child.stdin.take().unwrap().write_all(format!("{SECRET}\n").as_bytes()).unwrap();
    // Shorter than the broker waits, so that a failure shows what the command said.
    let served = tokio::time::timeout(LIMIT / 2, broker.serve());
    let (ran, peer) = tokio::join!(end(child), served);
    assert_eq!(ran.code, Some(0), "{ran:?}");
    assert_eq!(peer.unwrap().connect.password.as_deref(), Some(SECRET));
    assert!(ran.stdout.contains("Saved venice.") && ran.stdout.contains("mqttd service install"), "{ran:?}");
    assert!(!ran.stdout.contains(SECRET) && !ran.stderr.contains(SECRET), "{ran:?}");
    assert!(ran.stderr.contains("can publish"), "{ran:?}");
    assert_eq!(site.loaded().profiles.len(), 1);
}

/// Refuse a CONNECT with `code`, or close the connection without a word, and
/// return what a script is told.
async fn refused(protocol: &str, code: Option<u8>, more: &[&str]) -> Value {
    let site = Site::with(EMPTY);
    let broker = Broker::new().await;
    let url = broker.url();
    let common = ["--add", "--name", "venice", "--address", &url, "--filter", "#", "--protocol", protocol];
    let arguments = [&common, more].concat();
    let script = async {
        let mut peer = broker.accept().await;
        if let Some(code) = code {
            peer.connack(code).await;
        }
    };
    let (answer, ()) = tokio::join!(setup(&site, &arguments), script);
    assert_nothing_saved(&site, EMPTY);
    assert!(broker.is_quiet().await, "one attempt is enough");
    answer["error"].clone()
}

macro_rules! refusals {
    ($($name:ident: $protocol:literal $code:expr, $more:expr => $error:literal, $text:literal;)+) => {
        $(#[tokio::test]
        async fn $name() {
            let error = refused($protocol, $code, &$more).await;
            assert_eq!(error["code"], $error, "{error}");
            assert!(error["message"].as_str().unwrap().contains($text), "{error}");
            assert_eq!(error["detail"]["reason_code"], $code.map_or(Value::Null, |code: u8| json!(code)), "{error}");
        })+
    };
}

const WITH_LOGIN: [&str; 4] = ["--username", "reader", "--allow-plaintext", "--save-anyway"];

refusals! {
    an_mqtt_3_refusal_asks_for_a_login: "3.1.1" Some(5), [] => "mqtt.setup.broker_rejected", "asks for a login";
    an_mqtt_5_refusal_asks_for_a_login: "5" Some(0x87), [] => "mqtt.setup.broker_rejected", "asks for a login";
    an_mqtt_3_silence_asks_for_nothing: "3.1.1" None, [] => "mqtt.broker.unavailable", "nothing was saved";
    an_mqtt_5_silence_asks_for_nothing: "5" None, [] => "mqtt.broker.unavailable", "nothing was saved";
    a_wrong_login_is_never_saved: "5" Some(0x86), WITH_LOGIN => "mqtt.setup.broker_rejected", "refused this login";
    a_banned_client_is_never_saved: "5" Some(0x8a), WITH_LOGIN => "mqtt.setup.broker_rejected", "refused the connection";
}

/// Without a scheme there are guesses, and none of them was confirmed.
#[tokio::test]
async fn an_absent_broker_without_a_scheme_is_not_saved() {
    let site = Site::with(EMPTY);
    let broker = Broker::new().await;
    let address = broker.address().to_string();
    let arguments =
        ["--add", "--name", "venice", "--filter", "#", "--save-anyway", "--protocol", "5", "--address", &address];
    // Not refused, which takes Windows two seconds for each attempt.
    let (answer, ()) = tokio::join!(setup(&site, &arguments), broker.hang_up());
    assert_eq!(answer["error"]["code"], "mqtt.broker.unavailable", "{answer:#}");
    assert!(broker.is_quiet().await, "a lost connection does not permit one without encryption");
    assert_nothing_saved(&site, EMPTY);
}

/// Add a broker at a port where nobody listens, which is the one failure in
/// which it is not at fault, nor known to be right.
async fn absent(more: &[&str]) -> (Site, Value) {
    let site = Site::with(EMPTY);
    let url = format!("mqtt://{}", Broker::new().await.address());
    let common = ["--add", "--name", "venice", "--filter", "#", "--save-anyway", "--address", &url];
    let answer = setup(&site, &[&common, more].concat()).await;
    (site, answer)
}

#[tokio::test]
async fn an_absent_broker_without_a_version_is_not_saved() {
    let (site, answer) = absent(&[]).await;
    assert_eq!(answer["error"]["detail"]["problem"], "refused", "{answer:#}");
    assert_nothing_saved(&site, EMPTY);
}

#[tokio::test]
async fn an_absent_broker_that_is_fully_described_is_saved_on_request() {
    let (site, answer) = absent(&["--protocol", "5"]).await;
    assert_eq!(answer["ok"], true, "{answer:#}");
    assert_eq!(site.loaded().profiles.len(), 1);
}

#[tokio::test]
async fn refused_subscriptions_are_named_by_position_and_saved_only_on_request() {
    let site = Site::with(EMPTY);
    let broker = Broker::new().await;
    let url = broker.url();
    let arguments = ["--add", "--name", "venice", "--address", &url, "--filter", "home/#", "--filter", "secret/#"];
    let grant = |filter: &str| if filter == "secret/#" { 0x87 } else { 1 };
    let (answer, _peer) = tokio::join!(setup(&site, &arguments), broker.granting(grant));
    assert_eq!(answer["error"]["code"], "mqtt.setup.broker_rejected");
    assert_eq!(answer["error"]["detail"]["refused"], json!([{ "position": 2, "reason_code": 0x87 }]));
    assert!(!answer.to_string().contains("secret/#"), "{answer}");
    assert_nothing_saved(&site, EMPTY);

    let arguments = [&arguments[..], &["--save-anyway"]].concat();
    let (answer, _peer) = tokio::join!(setup(&site, &arguments), broker.granting(grant));
    assert_eq!(answer["ok"], true, "{answer:#}");
    assert_eq!(site.loaded().profiles[0].subscriptions.len(), 2);
}

#[tokio::test]
async fn a_failed_certificate_check_never_leads_to_an_unencrypted_attempt() {
    let site = Site::with(EMPTY);
    let authority = Authority::issuing("127.0.0.1");
    fs::write(site.path("ca.pem"), &authority.ca_pem).unwrap();
    let broker = Broker::at(([127, 0, 0, 1], 0).into(), "mqtts", Some(authority)).await;
    let address = broker.address().to_string();
    let arguments = ["--add", "--name", "venice", "--address", &address, "--filter", "#", "--save-anyway"];
    let (answer, ()) = tokio::join!(setup(&site, &arguments), broker.fail_handshake());
    assert_eq!(answer["error"]["detail"]["problem"], "certificate_untrusted", "{answer:#}");
    assert!(broker.is_quiet().await, "there was a second attempt");
    assert_nothing_saved(&site, EMPTY);

    let ca = site.path("ca.pem");
    let arguments = [&arguments[..], &["--ca-file", ca.to_str().unwrap()]].concat();
    let (answer, _peer) = tokio::join!(setup(&site, &arguments), broker.serve());
    assert_eq!(answer["ok"], true, "{answer:#}");
    assert_eq!(site.loaded().profiles[0].url.to_string(), format!("mqtts://{address}"));
}

/// The broker says something that is certainly not TLS, and then serves.
#[tokio::test]
async fn an_unencrypted_broker_is_found_but_not_given_a_login_without_consent() {
    let site = Site::with(EMPTY);
    let broker = Broker::new().await;
    let address = broker.address().to_string();
    let arguments = ["--add", "--name", "venice", "--address", &address, "--filter", "#"];
    let serve = async {
        let _first = broker.answer_with(b"HTTP/1.1 400 Bad Request\r\n\r\n").await;
        broker.serve().await
    };
    let with_login = [&arguments[..], &["--username", "reader"]].concat();
    let (answer, peer) = tokio::join!(setup(&site, &with_login), serve);
    assert_eq!(answer["error"]["code"], "mqtt.config.invalid", "{answer:#}");
    assert!(answer["error"]["message"].as_str().unwrap().contains("--allow-plaintext"), "{answer:#}");
    assert_eq!(peer.connect.username, None);
    assert_nothing_saved(&site, EMPTY);

    let serve = async {
        let _first = broker.answer_with(b"HTTP/1.1 400 Bad Request\r\n\r\n").await;
        broker.serve().await
    };
    let (answer, _peer) = tokio::join!(setup(&site, &arguments), serve);
    assert_eq!(answer["ok"], true, "{answer:#}");
    let config = site.loaded();
    assert_eq!(config.profiles[0].url.to_string(), format!("mqtt://{address}"));
    assert!(!config.profiles[0].allow_plaintext, "without a login there is nothing to allow");
}

/// Mistakes that are found before anything is tried or read.
fn unusable(arguments: &[&str]) {
    let site = Site::with(EMPTY);
    let output = site.command(&[&["connect"], arguments].concat()).output().unwrap();
    let error = String::from_utf8(output.stderr).unwrap();
    assert_eq!((output.status.code(), output.stdout.len()), (Some(2), 0), "{error}");
    assert!(!error.contains(SECRET), "{error}");
    assert_nothing_saved(&site, EMPTY);
    assert_eq!(site.seen(), "", "mqttd was started");
}

macro_rules! unusable {
    ($($name:ident: $($argument:literal)*;)+) => {
        $(#[test]
        fn $name() {
            unusable(&[$($argument),*]);
        })+
    };
}

unusable! {
    nothing_to_do_without_a_terminal:;
    settings_without_an_action: "--filter" "#";
    save_anyway_without_an_action: "--save-anyway";
    a_new_broker_without_an_address: "--add" "--name" "venice" "--filter" "#";
    a_password_in_an_address: "--add" "--name" "venice" "--filter" "#" "--address" "mqtt://u:hunter2-marker@localhost";
    a_file_for_a_password_without_a_user: "--add" "--name" "venice" "--address" "localhost" "--filter" "#" "--password-stdin";
    a_password_file_that_is_a_password: "--add" "--name" "venice" "--address" "localhost" "--filter" "#" "--username" "u" "--password-file" "hunter2-marker";
    the_same_filter_twice: "--add" "--name" "venice" "--address" "localhost" "--filter" "#" "--filter" "#";
    an_authority_for_an_unencrypted_address: "--add" "--name" "venice" "--address" "mqtt://localhost" "--filter" "#" "--ca-file" "ca.pem";
    a_login_in_the_clear_without_consent: "--add" "--name" "venice" "--address" "mqtt://localhost" "--filter" "#" "--username" "u";
    an_edit_of_nothing: "--edit" "venice" "--save-anyway";
    a_name_for_an_edit: "--edit" "venice" "--name" "paris";
    two_actions: "--edit" "venice" "--remove" "venice";
    a_removal_without_confirmation: "--remove" "venice";
}

#[tokio::test]
async fn an_edit_changes_what_it_names_and_keeps_the_rest() {
    let broker = Broker::new().await;
    let before = SETTINGS.to_string() + &profile("venice", &broker.url()) + &profile("paris", "mqtt://127.0.0.1:1");
    let site = Site::with(&before);
    let (answer, peer) =
        tokio::join!(setup(&site, &["--edit", "venice", "--filter", "home/#", "--filter", "garden/#"]), broker.serve());
    assert_eq!(answer["data"]["affected"], json!(["venice"]), "{answer:#}");
    assert_eq!(answer.get("warnings"), None);
    assert_ne!(peer.connect.client_id, "rb-venice", "a trial must not end the running session");
    let config = site.loaded();
    let filters: Vec<(&str, i64)> =
        config.profiles[0].subscriptions.iter().map(|one| (one.filter.as_str(), i64::from(one.qos))).collect();
    assert_eq!(filters, [("home/#", 0), ("garden/#", 1)]);
    assert_eq!((config.profiles[0].client_id.as_str(), config.profiles[0].protocol), ("rb-venice", Protocol::V311));
    assert!(site.text().ends_with(&profile("paris", "mqtt://127.0.0.1:1")), "{}", site.text());

    // The same once more is no change.
    let text = site.text();
    let (answer, _peer) =
        tokio::join!(setup(&site, &["--edit", "venice", "--filter", "home/#", "--filter", "garden/#"]), broker.serve());
    assert_eq!(answer["data"], json!({ "affected": [], "file_changed": false, "application": "stopped" }));
    assert_eq!(site.text(), text);
}

#[tokio::test]
async fn an_edited_password_is_kept_for_the_same_user_and_replaced_on_request() {
    let site = Site::with(EMPTY);
    let broker = Broker::new().await;
    let url = broker.url();
    fs::write(site.path("first"), "one\n").unwrap();
    fs::write(site.path("second"), "two\n").unwrap();
    let (first, second) = (site.path("first"), site.path("second"));
    let add = [
        "--add", "--name", "venice", "--address", &url, "--filter", "#", "--username", "reader", "--allow-plaintext",
        "--password-file", first.to_str().unwrap(),
    ];
    let (answer, _) = tokio::join!(setup(&site, &add), broker.serve());
    assert_eq!(answer["ok"], true, "{answer:#}");

    let (answer, peer) = tokio::join!(setup(&site, &["--edit", "venice", "--filter", "a"]), broker.serve());
    assert_eq!(answer["ok"], true, "{answer:#}");
    assert_eq!(peer.connect.password.as_deref(), Some("one"));
    let secrets = site.secrets();
    assert_eq!(secrets.len(), 1);

    let change = ["--edit", "venice", "--password-file", second.to_str().unwrap()];
    let (answer, peer) = tokio::join!(setup(&site, &change), broker.serve());
    assert_eq!(answer["ok"], true, "{answer:#}");
    assert_eq!(peer.connect.password.as_deref(), Some("two"));
    assert_eq!(site.secrets().len(), 1, "the old password is gone");
    assert_ne!(site.secrets(), secrets);

    let (answer, peer) = tokio::join!(setup(&site, &["--edit", "venice", "--username", "guest"]), broker.serve());
    assert_eq!(answer["ok"], true, "{answer:#}");
    let sent = (peer.connect.username.as_deref(), peer.connect.password.as_deref());
    assert_eq!(sent, (Some("guest"), None), "the password belongs to the other user");
    let login = site.loaded().profiles[0].login.clone().expect("a login");
    assert_eq!((login.username.as_str(), login.password_file, site.secrets().len()), ("guest", None, 0));

    let (answer, peer) = tokio::join!(setup(&site, &["--edit", "venice", "--no-login"]), broker.serve());
    assert_eq!(answer["ok"], true, "{answer:#}");
    assert_eq!(peer.connect.username, None);
    assert_eq!((site.loaded().profiles[0].login.is_none(), site.secrets().len()), (true, 0));
}

#[tokio::test]
async fn consent_to_an_unencrypted_login_does_not_move_with_the_broker() {
    let broker = Broker::new().await;
    let login = "username = 'reader'\nallow_plaintext = true\n";
    let site = Site::with(&(SETTINGS.to_string() + &profile("venice", "mqtt://127.0.0.1:1") + login));
    let (before, url) = (site.text(), broker.url());
    let edit = ["--edit", "venice", "--address", &url];
    let ran = run(site.command(&[&["connect", "--output", "json"][..], &edit].concat())).await;
    assert_eq!((ran.code, site.text()), (Some(2), before));
    assert!(broker.is_quiet().await, "the name was offered to the new address");

    let agreed = [&edit[..], &["--allow-plaintext"]].concat();
    let (answer, peer) = tokio::join!(setup(&site, &agreed), broker.serve());
    assert_eq!(answer["ok"], true, "{answer:#}");
    assert_eq!(peer.connect.username.as_deref(), Some("reader"));
    let saved = &site.loaded().profiles[0];
    assert_eq!((saved.url.to_string(), saved.allow_plaintext), (url, true));
}

#[tokio::test]
async fn a_broker_is_removed_and_an_unknown_one_is_an_error() {
    let site = Site::with(&(SETTINGS.to_string() + &profile("venice", "mqtt://127.0.0.1:1")));
    for change in [&["--remove", "rome", "--yes"][..], &["--edit", "rome", "--filter", "#"]] {
        assert_eq!(setup(&site, change).await["error"]["code"], "mqtt.profile.unknown");
    }
    let answer = setup(&site, &["--remove", "venice", "--yes"]).await;
    assert_eq!(answer["data"], json!({ "affected": ["venice"], "file_changed": true, "application": "stopped" }));
    assert!(site.loaded().profiles.is_empty());
    assert!(site.text().starts_with(SETTINGS), "{}", site.text());
}

#[tokio::test]
async fn a_taken_name_is_refused_before_the_broker_is_asked() {
    let site = Site::with(&(SETTINGS.to_string() + &profile("venice", "mqtt://127.0.0.1:1")));
    let add = ["--add", "--name", "venice", "--address", "127.0.0.1:1", "--filter", "#"];
    let answer = setup(&site, &add).await;
    assert_eq!(answer["error"]["code"], "mqtt.config.invalid");
    assert!(answer["error"]["message"].as_str().unwrap().contains("--edit venice"), "{answer:#}");
    assert_eq!(site.seen(), "");
}

#[tokio::test]
async fn without_a_helper_nothing_is_saved_even_on_request() {
    let site = Site::with(EMPTY);
    fs::remove_file(site.program("mqttd")).unwrap();
    let arguments = ["--add", "--name", "venice", "--address", "mqtt://127.0.0.1:1", "--filter", "#", "--protocol", "5"];
    let answer = setup(&site, &[&arguments[..], &["--save-anyway"]].concat()).await;
    assert_eq!(answer["error"]["code"], "mqtt.setup.probe_failed", "{answer:#}");
    assert_nothing_saved(&site, EMPTY);
}

#[tokio::test]
async fn a_configuration_that_is_not_valid_is_left_alone() {
    let broken = format!("{EMPTY}surprise = 1\n");
    let site = Site::with(&broken);
    let arguments = ["--add", "--name", "venice", "--address", "mqtt://127.0.0.1:1", "--filter", "#"];
    assert_eq!(setup(&site, &arguments).await["error"]["code"], "mqtt.config.invalid");
    assert_nothing_saved(&site, &broken);
    assert_eq!(site.seen(), "");
}

/// The option and the variable count one by one, although one hides the other.
#[tokio::test]
async fn each_named_runtime_directory_must_be_that_of_the_configuration() {
    let site = Site::with(&(SETTINGS.to_string() + &profile("venice", "mqtt://127.0.0.1:1")));
    let before = site.text();
    let (own, other) = (site.path("run"), site.path("elsewhere"));
    for (option, variable, is_right) in [(&other, &own, false), (&own, &other, false), (&own, &own, true)] {
        let mut command = site.command(&["connect", "--output", "json", "--remove", "venice", "--yes"]);
        command.arg("--runtime-dir").arg(option).env("MQTT_RUNTIME_DIR", variable);
        let answer = run(command).await.json();
        assert_conforms("setup", &answer);
        if is_right {
            assert_eq!(answer["ok"], true, "{answer:#}");
        } else {
            assert_eq!(answer["error"]["code"], "mqtt.daemon.config_mismatch", "{answer:#}");
            assert_eq!(answer["error"]["detail"]["problem"], "runtime_dir", "{answer:#}");
            assert_eq!(site.text(), before);
        }
    }
}

#[tokio::test]
async fn a_daemon_with_another_configuration_prevents_the_change() {
    let site = Site::with(&(SETTINGS.to_string() + &profile("venice", "mqtt://127.0.0.1:1")));
    let before = site.text();
    let fake = Fake::at(site.files.clone(), |_| Reply::Refuse("mqtt.request.invalid", false)).await;
    let answer = setup(&site, &["--remove", "venice", "--yes"]).await;
    assert_eq!(answer["error"]["code"], "mqtt.daemon.config_mismatch", "{answer:#}");
    assert_eq!(site.text(), before);
    assert_eq!(fake.asked(), Vec::<Value>::new());
}

/// Remove a broker while a daemon with this configuration answers the reload
/// with `reply`.
async fn removed_with(reply: impl Fn() -> Reply + Send + 'static) -> (Value, Vec<Value>) {
    let site = Site::with(&(SETTINGS.to_string() + &profile("venice", "mqtt://127.0.0.1:1")));
    let fake = Fake::at(site.files.clone(), move |_| reply()).await;
    *fake.binding.lock().unwrap() = binding(&site);
    let answer = setup(&site, &["--remove", "venice", "--yes"]).await;
    assert!(site.loaded().profiles.is_empty(), "it is saved whatever the daemon says");
    (answer, fake.asked())
}

#[tokio::test]
async fn a_lost_reply_leaves_the_saved_state_and_the_id_to_ask_about() {
    let (answer, asked) = removed_with(|| Reply::HangUp).await;
    let error = &answer["error"];
    assert_eq!(error["code"], "mqtt.setup.apply_failed", "{answer:#}");
    assert_eq!(asked[0]["op"], "reload");
    assert_eq!(error["detail"]["request_id"], asked[0]["request_id"]);
    assert_eq!(error["detail"]["file_changed"], true);
    assert_eq!(error["detail"]["affected"], json!(["venice"]));
    assert_eq!(error["detail"]["application"], "failed");
}

#[tokio::test]
async fn a_change_that_needs_a_restart_is_a_failure_that_names_the_settings() {
    let (answer, _) = removed_with(|| {
        Reply::Data(json!({ "application": "restart_required", "added": [], "changed": [], "removed": ["venice"],
            "unchanged": [], "restart": ["data_dir"] }))
    })
    .await;
    let error = &answer["error"];
    assert_eq!(error["code"], "mqtt.daemon.restart_required", "{answer:#}");
    assert_eq!(error["detail"]["application"], "restart_required");
    assert_eq!(error["detail"]["restart"], json!(["data_dir"]));
}

#[tokio::test]
async fn a_password_whose_replacement_is_not_confirmed_is_kept() {
    let site = Site::with(EMPTY);
    let broker = Broker::new().await;
    let url = broker.url();
    fs::write(site.path("password"), "one\n").unwrap();
    let password = site.path("password");
    let password = password.to_str().unwrap();
    let add = [
        "--add", "--name", "venice", "--address", &url, "--filter", "#", "--username", "reader", "--allow-plaintext",
        "--password-file", password,
    ];
    let (answer, _) = tokio::join!(setup(&site, &add), broker.serve());
    assert_eq!(answer["ok"], true, "{answer:#}");
    let fake = Fake::at(site.files.clone(), |_| Reply::HangUp).await;
    *fake.binding.lock().unwrap() = binding(&site);
    fs::write(password, "two\n").unwrap();
    let change = ["--edit", "venice", "--password-file", password];
    let (answer, _) = tokio::join!(setup(&site, &change), broker.serve());
    assert_eq!(answer["error"]["code"], "mqtt.setup.apply_failed", "{answer:#}");
    assert_eq!(site.secrets().len(), 2, "the daemon may still use the old one");
}

#[tokio::test]
async fn an_interruption_during_the_trial_saves_nothing() {
    let site = Site::with(EMPTY);
    let broker = Broker::new().await;
    let url = broker.url();
    let mut command = site.command(&[
        "connect", "--output", "json", "--add", "--name", "venice", "--address", &url, "--filter", "#",
    ]);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x200);
    let child = command.spawn().unwrap();
    let _silent = broker.accept().await;
    interrupt(child.id());
    let answer = end(child).await.json();
    assert_eq!(answer["error"]["code"], "mqtt.request.canceled", "{answer:#}");
    assert_nothing_saved(&site, EMPTY);
}

#[tokio::test]
async fn an_interruption_after_the_change_says_that_it_is_saved() {
    let site = Site::with(&(SETTINGS.to_string() + &profile("venice", "mqtt://127.0.0.1:1")));
    let fake = Fake::at(site.files.clone(), |_| Reply::Silence).await;
    *fake.binding.lock().unwrap() = binding(&site);
    let mut command = site.command(&["connect", "--output", "json", "--remove", "venice", "--yes"]);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x200);
    let child = command.spawn().unwrap();
    fake.until_asked(1).await;
    interrupt(child.id());
    let answer = end(child).await.json();
    assert_conforms("setup", &answer);
    assert_eq!(answer["error"]["code"], "mqtt.setup.apply_failed", "{answer:#}");
    assert_eq!(answer["error"]["detail"]["request_id"], fake.asked()[0]["request_id"]);
    assert!(site.loaded().profiles.is_empty());
}

/// The whole way, with the real daemon: the new broker is collected from, and
/// the other one never notices.
#[tokio::test]
async fn a_running_daemon_uses_a_new_broker_without_disturbing_the_others() {
    let (first, second) = (Broker::new().await, Broker::new().await);
    let mut site = Site::with(&(SETTINGS.to_string() + &profile("venice", &first.url())));
    let (mut collected, ()) = tokio::join!(first.serve(), site.start());
    let url = second.url();
    let add = ["--add", "--name", "paris", "--address", &url, "--filter", "#"];
    let brokers = async {
        let trial = second.serve().await;
        assert_ne!(trial.connect.client_id, "");
        second.serve().await
    };
    let (answer, collecting) = tokio::join!(setup(&site, &add), brokers);
    assert_eq!(answer["data"], json!({ "affected": ["paris"], "file_changed": true, "application": "applied" }));
    assert_eq!(answer.get("warnings"), None, "only the first broker needs the notice");
    assert_eq!(collecting.connect.client_id, site.loaded().profile(&"paris".parse().unwrap()).unwrap().client_id.as_str());
    let query: ConnectionsQuery = serde_json::from_str("{}").unwrap();
    let connections = site.client().connections(&query).await.unwrap().data.items;
    assert_eq!((connections.len(), connections[0].state), (2, ConnectionState::Ready));
    assert!(collected.is_quiet().await && first.is_quiet().await);

    // The receipt of the reload is under the ID of the answer.
    let id = answer["request_id"].as_str().unwrap();
    let ran = run(site.command(&["status", "--request-id", id, "--output", "json"])).await.json();
    assert_eq!(ran["data"]["receipt"]["kind"], "reload", "{ran:#}");

    let (answer, sent) = tokio::join!(setup(&site, &["--remove", "venice", "--yes"]), collected.next());
    assert_eq!(answer["data"]["application"], "applied", "{answer:#}");
    assert_eq!(sent, Sent::Disconnect);
}

#[tokio::test]
async fn a_stopped_daemon_is_looked_for_where_the_configuration_says() {
    let site = Site::with(EMPTY);
    let ran = run(site.command(&["status"])).await;
    assert_eq!((ran.code, ran.stdout.as_str()), (Some(1), ""));
    let text = ran.stderr.replace(char::is_whitespace, "");
    assert!(text.starts_with("mqttdisnotrunning"), "{ran:?}");
    assert!(text.contains("mqttconnect"), "without a broker, adding one comes first: {ran:?}");
}

/// A change that someone else made after the settings were read.
#[tokio::test]
async fn a_change_by_someone_else_is_not_overwritten() {
    let site = Site::with(EMPTY);
    let broker = Broker::new().await;
    let url = broker.url();
    let add = ["--add", "--name", "venice", "--address", &url, "--filter", "#"];
    let meddle = async {
        let mut peer = broker.accept().await;
        fs::write(site.config(), format!("{EMPTY}# newer\n")).unwrap();
        peer.connack(0).await;
        let wanted = peer.subscribe().await;
        peer.suback(wanted.id, &[1]).await;
        peer
    };
    let (answer, _peer) = tokio::join!(setup(&site, &add), meddle);
    assert_eq!(answer["error"]["code"], "mqtt.config.stale_edit", "{answer:#}");
    assert_nothing_saved(&site, &format!("{EMPTY}# newer\n"));
    assert!(EditSnapshot::open(&site.config()).is_ok());
}
