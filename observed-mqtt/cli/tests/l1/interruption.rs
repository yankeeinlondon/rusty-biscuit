//! A command that is asked to stop: it still ends with one result, and says
//! what is known.

use std::process::{Command, Stdio};

use serde_json::{Value, json};

use crate::command::{Ran, command};
use crate::fake::{Fake, Reply};
use crate::schemas::assert_conforms;

const HISTORY: [&str; 4] = ["history", "--profile", "venice", "home/a"];

#[cfg(unix)]
fn stop(process: u32, signal: &str) {
    let sent = Command::new("kill").args([signal, &process.to_string()]).status();
    assert!(sent.unwrap().success());
}

#[cfg(unix)]
fn interrupt(process: u32) {
    stop(process, "-INT");
}

#[cfg(windows)]
fn interrupt(process: u32) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
    }
    const CTRL_BREAK_EVENT: u32 = 1;
    // SAFETY: plain integers; the group is that of a child of this test.
    let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, process) };
    assert_ne!(sent, 0, "{}", std::io::Error::last_os_error());
}

fn start(fake: &Fake, arguments: &[&str]) -> Command {
    let mut command = command(Some(&fake.runtime_dir()), arguments);
    command.stdout(Stdio::piped()).stderr(Stdio::piped());
    // Its own process group, so that the interruption reaches only it.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x200);
    command
}

async fn end(child: std::process::Child) -> Ran {
    let output = tokio::task::spawn_blocking(move || child.wait_with_output()).await.unwrap().unwrap();
    Ran {
        code: output.status.code(),
        stdout: String::from_utf8(output.stdout).unwrap(),
        stderr: String::from_utf8(output.stderr).unwrap(),
    }
}

/// Interrupt a command while its `requests`th request waits for an answer.
async fn interrupted(fake: &Fake, arguments: &[&str], requests: usize) -> Ran {
    let child = start(fake, arguments).spawn().unwrap();
    fake.until_asked(requests).await;
    interrupt(child.id());
    end(child).await
}

/// Check the failure and return it.
fn canceled(fake: &Fake, command: &str, ran: &Ran, value: &Value, code: &str) -> Value {
    assert_eq!((ran.code, ran.stderr.as_str()), (Some(1), ""), "{ran:?}");
    assert_conforms(command, value);
    assert_eq!((&value["ok"], &value["request_id"]), (&json!(false), &fake.asked()[0]["request_id"]));
    assert_eq!((&value["error"]["code"], &value["error"]["retryable"]), (&json!(code), &json!(false)));
    value["error"].clone()
}

macro_rules! formats {
    ($($name:ident: $format:literal, $decode:expr;)+) => {
        $(#[tokio::test]
        async fn $name() {
            let decode: fn(&str) -> Value = $decode;
            let fake = Fake::new(|_| Reply::Silence).await;
            let ran = interrupted(&fake, &[&HISTORY[..], &["--output", $format]].concat(), 1).await;
            let error = canceled(&fake, "history", &ran, &decode(&ran.stdout), "mqtt.request.canceled");
            assert!(error.get("detail").is_none(), "{error}");
        })+
    };
}

formats! {
    a_query_ends_with_one_json_value: "json", |text| serde_json::from_str(text).unwrap();
    a_query_ends_with_one_json5_value: "json5",
        |text| biscuit_file::Json5::from_str(text).unwrap().as_json_value().clone();
    a_query_ends_with_one_yaml_value: "yaml",
        |text| biscuit_file::Yaml::from_str(text).unwrap().as_json().unwrap();
    a_query_ends_with_one_toml_value: "toml",
        |text| biscuit_file::Toml::from_str(text).unwrap().as_json_value().unwrap();
}

#[tokio::test]
async fn a_watch_ends_with_one_value() {
    let fake = Fake::new(|_| Reply::Silence).await;
    let ran = interrupted(&fake, &["watch", "--profile", "venice", "home/#", "--output", "json"], 1).await;
    canceled(&fake, "watch", &ran, &ran.json(), "mqtt.request.canceled");
}

fn files(fake: &Fake) -> usize {
    fake.files().read_dir().unwrap().count()
}

#[tokio::test]
async fn an_export_leaves_no_file() {
    let fake = Fake::new(|request| match request["args"].get("cursor") {
        None => Reply::Data(json!({
            "profile": "venice", "coverage": "complete", "items": [], "next_cursor": "v1.next",
        })),
        Some(_) => Reply::Silence,
    })
    .await;
    let to = fake.files().join("a.jsonl");
    let export = ["export", "--profile", "venice", "a", "--to", to.to_str().unwrap(), "--output", "json"];
    let child = start(&fake, &export).spawn().unwrap();
    fake.until_asked(2).await;
    assert_eq!(files(&fake), 1, "the partial file is there");
    interrupt(child.id());
    let ran = end(child).await;
    canceled(&fake, "export", &ran, &ran.json(), "mqtt.request.canceled");
    assert_eq!(files(&fake), 0);
}

#[tokio::test]
async fn a_save_leaves_no_file() {
    let fake = Fake::new(|_| Reply::Silence).await;
    let to = fake.files().join("a.bin");
    let save = ["message", "--profile", "venice", "1", "--save-to", to.to_str().unwrap(), "--output", "json"];
    let ran = interrupted(&fake, &save, 1).await;
    canceled(&fake, "message", &ran, &ran.json(), "mqtt.request.canceled");
    assert_eq!(files(&fake), 0);
}

/// Interrupt a command that has a control token, and return its error and the
/// ID that it sent.
async fn change(arguments: &[&str], code: &str) -> (Value, Value) {
    let fake = Fake::new(|_| Reply::Silence).await;
    let token = fake.files().join("token");
    std::fs::write(&token, "a".repeat(64)).unwrap();
    let more = ["--control-token-file", token.to_str().unwrap(), "--output", "json"];
    let ran = interrupted(&fake, &[arguments, &more].concat(), 1).await;
    let error = canceled(&fake, arguments[0], &ran, &ran.json(), code);
    (error, fake.asked()[0]["request_id"].clone())
}

#[tokio::test]
async fn a_publish_has_an_unknown_outcome() {
    let publish = ["publish", "--profile", "venice", "testing/lamp", "--payload", "on"];
    let (error, id) = change(&publish, "mqtt.publish.unknown").await;
    assert_eq!(error["detail"], json!({ "kind": "receipt", "request_id": id }));
}

#[tokio::test]
async fn a_clear_has_an_unknown_outcome() {
    let topic = "testing/lamp";
    let clear = ["clear-retained", "--profile", "venice", topic, "--confirm-topic", topic];
    let (error, id) = change(&clear, "mqtt.publish.unknown").await;
    assert_eq!(error["detail"], json!({ "kind": "receipt", "request_id": id }));
}

#[tokio::test]
async fn a_session_change_may_have_been_made() {
    for command in ["connect", "disconnect"] {
        let (error, id) = change(&[command, "--profile", "venice"], "mqtt.request.canceled").await;
        assert_eq!(error["detail"], json!({ "kind": "receipt", "request_id": id }));
        assert!(error["message"].as_str().unwrap().contains("may have been made"), "{error}");
    }
}

#[tokio::test]
async fn looking_up_a_receipt_changes_nothing() {
    let look_up = ["status", "--request-id", "2da691f2-048c-4dfe-b646-e6f2a715fc28"];
    let (error, _) = change(&look_up, "mqtt.request.canceled").await;
    assert!(error.get("detail").is_none(), "{error}");
}

#[tokio::test]
async fn a_person_is_told_how_to_look_up_a_change() {
    let fake = Fake::new(|_| Reply::Silence).await;
    let ran = interrupted(&fake, &HISTORY, 1).await;
    assert_eq!((ran.code, ran.stdout.as_str()), (Some(1), ""));
    assert_eq!(ran.stderr.trim_end(), "mqtt: interrupted before there was a result (mqtt.request.canceled)");

    let token = fake.files().join("token");
    std::fs::write(&token, "a".repeat(64)).unwrap();
    let connect = ["connect", "--profile", "venice", "--control-token-file", token.to_str().unwrap()];
    let ran = interrupted(&fake, &connect, 2).await;
    assert_eq!((ran.code, ran.stdout.as_str()), (Some(1), ""));
    let look_up = format!("mqtt status --request-id {}", fake.asked()[1]["request_id"].as_str().unwrap());
    assert!(ran.stderr.contains(&look_up), "{ran:?}");
}

#[cfg(unix)]
#[tokio::test]
async fn every_way_to_ask_it_to_stop_is_the_same() {
    for signal in ["-TERM", "-HUP"] {
        let fake = Fake::new(|_| Reply::Silence).await;
        let child = start(&fake, &[&HISTORY[..], &["--output", "json"]].concat()).spawn().unwrap();
        fake.until_asked(1).await;
        stop(child.id(), signal);
        let ran = end(child).await;
        canceled(&fake, "history", &ran, &ran.json(), "mqtt.request.canceled");
    }
}

/// The payload never ends, so the command is still reading when it is stopped.
#[cfg(unix)]
#[test]
fn a_payload_that_is_still_being_read_was_not_sent() {
    use std::io::Write as _;
    use std::os::fd::AsRawFd as _;

    let directory = tempfile::tempdir().unwrap();
    let token = directory.path().join("token");
    std::fs::write(&token, "a".repeat(64)).unwrap();
    let arguments = [
        "publish", "--profile", "venice", "testing/lamp", "--stdin", "--output", "json",
        "--control-token-file", token.to_str().unwrap(),
    ];
    let mut command = command(Some(directory.path()), &arguments);
    let (reader, mut writer) = std::io::pipe().unwrap();
    command.stdin(reader.try_clone().unwrap()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let child = command.spawn().unwrap();
    writer.write_all(b"x").unwrap();
    // Once the byte is gone, the command has read it, and listens for signals.
    let started = std::time::Instant::now();
    let mut waiting = libc::pollfd { fd: reader.as_raw_fd(), events: libc::POLLIN, revents: 0 };
    // SAFETY: one valid entry, which outlives the call.
    while unsafe { libc::poll(&raw mut waiting, 1, 0) } != 0 {
        assert!(started.elapsed().as_secs() < 20, "the payload is not being read");
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    interrupt(child.id());
    let output = child.wait_with_output().unwrap();
    drop(writer);
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!((output.status.code(), stderr.as_str()), (Some(1), ""));
    let value: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_conforms("publish", &value);
    assert_eq!(value["error"]["code"], "mqtt.request.canceled");
    assert_eq!(value["error"]["message"], "interrupted before anything was asked");
}

/// Too few open files are allowed for the program to start its work.
#[cfg(unix)]
#[test]
fn a_program_that_cannot_start_says_so_in_the_chosen_format() {
    let program = biscuit_test_harness::bin_exe!("mqtt");
    let mut command = Command::new("sh");
    command.args(["-c", "ulimit -n 4 && exec \"$0\" \"$@\""]).arg(program);
    command.args(HISTORY).args(["--output", "json"]).stdin(Stdio::null());
    let ran = crate::command::finish(command);
    let value = ran.json();
    assert_eq!(ran.code, Some(1), "{ran:?}");
    assert_conforms("history", &value);
    assert_eq!(value["error"]["code"], "mqtt.daemon.unavailable");
    assert!(value["error"]["message"].as_str().unwrap().contains("cannot start"), "{value}");
}
