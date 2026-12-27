//! What a user is told when there is no result, or only part of one.

use observed_mqtt::ErrorCode;
use serde_json::{Value, json};

use crate::command::{ask, mqtt};
#[cfg(unix)]
use crate::command::{command, finish};
use crate::fake::{Fake, Reply};

const HISTORY: [&str; 4] = ["history", "--profile", "venice", "a"];

fn page(items: Value) -> Value {
    json!({ "profile": "venice", "coverage": "complete", "items": items })
}

#[test]
fn a_missing_daemon_is_a_failure_and_not_a_quiet_device() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("run");
    let ran = mqtt(Some(&missing), &HISTORY);
    assert_eq!((ran.code, ran.stdout.as_str()), (Some(1), ""));
    assert!(ran.stderr.contains("mqtt.daemon.unavailable") && ran.stderr.contains("not running"), "{ran:?}");

    for format in ["json", "json5", "yaml", "toml"] {
        let ran = mqtt(Some(&missing), &[&HISTORY[..], &["--output", format]].concat());
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(1), ""), "{format}");
        assert!(ran.stdout.contains("mqtt.daemon.unavailable") && ran.stdout.contains("not_running"), "{format}: {ran:?}");
    }
    assert!(!missing.exists(), "asking creates nothing");
}

#[tokio::test]
async fn the_flag_outranks_the_environment() {
    let fake = Fake::new(|_| Reply::Data(page(json!([])))).await;
    let wrong = fake.dir.path().join("elsewhere");
    let right = fake.runtime_dir();
    let flagged = [&HISTORY[..], &["--runtime-dir", right.to_str().unwrap()]].concat();
    assert_eq!(ask(&wrong, &flagged).await.code, Some(0));
    let flagged = [&HISTORY[..], &["--runtime-dir", wrong.to_str().unwrap()]].concat();
    assert_eq!(ask(&right, &flagged).await.code, Some(1));
    assert_eq!(fake.asked().len(), 1);
}

#[cfg(unix)]
#[test]
fn without_a_setting_the_users_own_data_directory_is_used() {
    use std::os::unix::fs::PermissionsExt as _;
    let home = tempfile::tempdir().unwrap();
    let run = home.path().join(".local/share/observed-mqtt/run");
    std::fs::create_dir_all(&run).unwrap();
    std::fs::set_permissions(&run, std::fs::Permissions::from_mode(0o755)).unwrap();
    let mut command = command(None, &["status", "--output", "json"]);
    command.env("HOME", home.path()).env_remove("XDG_DATA_HOME");
    // Its complaint about the directory shows which one it looked at.
    let error = finish(command).json()["error"].clone();
    assert_eq!(error["code"], "mqtt.path.unsafe");
    assert_eq!(error["detail"]["path"], run.to_str().unwrap());
}

#[tokio::test]
async fn an_old_daemon_is_told_apart_from_a_missing_one() {
    let fake = Fake::new(|_| Reply::Envelope(json!({ "version": 3, "ok": true, "data": {} }))).await;
    let ran = ask(&fake.runtime_dir(), &HISTORY).await;
    assert_eq!((ran.code, ran.stdout.as_str()), (Some(1), ""));
    assert!(ran.stderr.contains("mqtt.daemon.incompatible") && ran.stderr.contains("same version"), "{ran:?}");
    let data = ask(&fake.runtime_dir(), &[&HISTORY[..], &["--output", "json"]].concat()).await;
    assert_eq!((data.code, &data.json()["error"]["code"]), (Some(1), &json!("mqtt.daemon.incompatible")));
}

#[tokio::test]
async fn an_error_of_the_daemon_is_passed_on_with_the_requests_id() {
    let fake = Fake::new(|_| Reply::Refuse("mqtt.query.timeout", true)).await;
    let ran = ask(&fake.runtime_dir(), &[&HISTORY[..], &["--output", "json"]].concat()).await;
    let expected = json!({
        "version": 2, "request_id": fake.asked()[0]["request_id"], "ok": false,
        "error": { "code": ErrorCode::QueryTimeout, "message": "scripted", "retryable": true },
    });
    assert_eq!((ran.code, ran.json()), (Some(1), expected));
}

#[tokio::test]
async fn finding_nothing_is_a_success_that_says_whether_anyone_was_listening() {
    for (coverage, meaning) in [("complete", "the whole time"), ("partial", "may be missing"), ("unknown", "says nothing")] {
        let fake = Fake::new(move |_| {
            Reply::Data(json!({ "profile": "venice", "coverage": coverage, "items": [] }))
        })
        .await;
        let ran = ask(&fake.runtime_dir(), &HISTORY).await;
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""));
        assert!(ran.stdout.contains("No messages.") && ran.stdout.contains(meaning), "{ran:?}");
        assert!(ran.stdout.ends_with('\n'), "the next prompt starts on its own row: {ran:?}");
    }
}

#[tokio::test]
async fn an_empty_page_with_more_to_come_is_not_the_end() {
    let mut data = page(json!([]));
    data["next_cursor"] = json!("v1.next");
    let fake = Fake::new(move |_| {
        Reply::Envelope(json!({ "version": 2, "ok": true, "data": data, "warnings": ["mqtt.coverage.gap"] }))
    })
    .await;
    let ran = ask(&fake.runtime_dir(), &HISTORY).await;
    assert_eq!(ran.code, Some(0), "a partial result is still a result");
    for expected in ["on this page yet", "--cursor v1.next", "mqtt gaps --profile venice"] {
        assert!(ran.stdout.contains(expected), "{expected:?}: {}", ran.stdout);
    }
    // The cursor goes back with the options as they were typed.
    let next = [&HISTORY[..], &["--since", "15m", "--cursor", "v1.next"]].concat();
    ask(&fake.runtime_dir(), &next).await;
    let arguments = json!({ "profile": "venice", "topic": "a", "since": "15m", "cursor": "v1.next" });
    assert_eq!(fake.asked()[1]["args"], arguments);
}

/// The first page fixed the window. By the second, the start has moved past a
/// fixed end, which must not matter.
#[tokio::test]
async fn a_cursor_outlives_the_window_it_was_made_for() {
    let fake = Fake::new(|_| Reply::Data(page(json!([])))).await;
    let window = ["--since", "1s", "--until", "2026-01-01T00:00:00Z"];
    let first = [&HISTORY[..], &window].concat();
    assert_eq!(ask(&fake.runtime_dir(), &first).await.code, Some(2));
    let second = [&first[..], &["--cursor", "v1.next"]].concat();
    assert_eq!(ask(&fake.runtime_dir(), &second).await.code, Some(0));
}

/// A broker's text can hold escape sequences for the terminal.
#[tokio::test]
async fn hostile_text_is_inert_in_every_format_and_intact_in_data() {
    let hostile = "a\u{1b}[2J\u{9b}31m\u{7f}\u{202e}\u{7}<script>x</script>|[y](http://z) **b** \"q\"";
    let fake = Fake::new(move |_| {
        Reply::Data(page(json!([{
            "seq": "1", "topic": hostile, "received_at": "2026-12-24T02:15:03.100000Z", "qos": 0,
            "retained": false, "dup": false, "encoding": "utf8", "bytes": hostile.len(),
            "truncated": false, "payload": hostile,
        }])))
    })
    .await;
    for format in ["terminal", "plain", "markdown", "markdown-plus", "html", "json", "json5", "yaml", "toml"] {
        let ran = ask(&fake.runtime_dir(), &[&HISTORY[..], &["--output", format]].concat()).await;
        assert_eq!((ran.code, ran.stderr.as_str()), (Some(0), ""), "{format}");
        let raw = ran.stdout.chars().find(|c| c.is_control() && *c != '\n');
        assert_eq!(raw, None, "{format}: {:?}", ran.stdout);
        let items = match format {
            "json" => serde_json::from_str(&ran.stdout).unwrap(),
            "json5" => biscuit_file::Json5::from_str(&ran.stdout).unwrap().as_json_value().clone(),
            "yaml" => biscuit_file::Yaml::from_str(&ran.stdout).unwrap().as_json().unwrap(),
            "toml" => biscuit_file::Toml::from_str(&ran.stdout).unwrap().as_json_value().unwrap(),
            "html" => {
                assert!(!ran.stdout.contains("<script>x") && !ran.stdout.contains("href"), "{}", ran.stdout);
                continue;
            }
            "markdown" | "markdown-plus" => {
                assert!(!ran.stdout.contains("|[y](") && !ran.stdout.contains(" **b**"), "{}", ran.stdout);
                continue;
            }
            _ => {
                assert!(ran.stdout.contains(r"\u{1b}[2J\u{9b}31m\u{7f}\u{202e}\u{7}<script>"), "{}", ran.stdout);
                continue;
            }
        };
        let item = &items["data"]["items"][0];
        assert_eq!((&item["topic"], &item["payload"]), (&json!(hostile), &json!(hostile)), "{format}");
    }
}
