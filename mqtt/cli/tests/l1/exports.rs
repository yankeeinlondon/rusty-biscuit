//! Files that `mqtt` writes: exact, complete, or not there at all.

use std::path::{Path, PathBuf};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde_json::{Value, json};

use crate::command::{Ran, ask, command};
use crate::fake::{Fake, Reply};
use crate::schemas::assert_conforms;

/// What the daemon's preview holds of a payload.
const PREVIEW: usize = 4096;

/// A stored message as the daemon lists it.
fn message(seq: usize, topic: &str, payload: &[u8]) -> Value {
    let start = &payload[..payload.len().min(PREVIEW)];
    let (encoding, shown) = match std::str::from_utf8(payload) {
        Ok(_) => ("utf8", String::from_utf8(start.to_vec()).unwrap()),
        Err(_) => ("base64", STANDARD.encode(start)),
    };
    json!({
        "seq": seq.to_string(), "topic": topic, "received_at": "2026-12-24T02:15:03.100000Z", "qos": 1,
        "retained": false, "dup": false, "encoding": encoding, "bytes": payload.len(),
        "truncated": start.len() < payload.len(), "payload": shown,
    })
}

fn page(items: Vec<Value>, next: Option<&str>) -> Value {
    let mut page = json!({ "profile": "venice", "coverage": "complete", "items": items });
    if let Some(next) = next {
        page["next_cursor"] = json!(next);
    }
    page
}

/// Bytes `offset..` of a payload, in ranges of `length`.
fn range(payload: &[u8], offset: usize, length: usize) -> Value {
    let end = payload.len().min(offset + length);
    let mut range = json!({ "offset": offset, "payload_b64": STANDARD.encode(&payload[offset..end]) });
    if end < payload.len() {
        range["next_offset"] = json!(end);
    }
    range
}

fn offset(request: &Value) -> usize {
    request["args"]["offset"].as_u64().unwrap() as usize
}

async fn export(fake: &Fake, to: &Path) -> Ran {
    let command = ["export", "--profile", "venice", "a", "--to", to.to_str().unwrap(), "--output", "json"];
    ask(&fake.runtime_dir(), &command).await
}

fn names(directory: &Path) -> Vec<PathBuf> {
    directory.read_dir().unwrap().map(|entry| entry.unwrap().path()).collect()
}

/// The export failed with `code` and left nothing behind.
async fn assert_fails(fake: &Fake, code: &str) {
    let ran = export(fake, &fake.files().join("a.jsonl")).await;
    assert_eq!((ran.code, &ran.json()["error"]["code"]), (Some(1), &json!(code)), "{ran:?}");
    assert_eq!(names(&fake.files()), Vec::<PathBuf>::new());
}

/// Longer than two ranges, with every byte value.
fn long() -> Vec<u8> {
    (0..300_000_u32).map(|index| (index * 7 % 256) as u8).collect()
}

/// Payloads that are empty, text, binary, and in several ranges, over pages of
/// which one is empty.
async fn varied() -> (Fake, Vec<Vec<u8>>) {
    let payloads = vec!["é\n\"=1+1\"".as_bytes().to_vec(), Vec::new(), vec![0xff, 0, 1], long()];
    let stored = payloads.clone();
    let fake = Fake::new(move |request| {
        if request["op"] == "message" {
            let id: usize = request["args"]["id"].as_str().unwrap().parse().unwrap();
            let payload = &stored[id];
            let mut detail = json!({ "profile": "venice", "message": message(id, "a", payload) });
            // Without an offset the daemon sends only the preview.
            if request["args"].get("offset").is_some() {
                detail["range"] = range(payload, offset(request), 128 * 1024);
            }
            return Reply::Data(detail);
        }
        let listed = |ids: std::ops::Range<usize>| ids.map(|id| message(id, "=cmd,\"x\"", &stored[id])).collect();
        Reply::Data(match request["args"]["cursor"].as_str() {
            None => page(listed(0..2), Some("v1.empty")),
            Some("v1.empty") => page(Vec::new(), Some("v1.last")),
            _ => page(listed(2..4), None),
        })
    })
    .await;
    (fake, payloads)
}

#[tokio::test]
async fn jsonl_keeps_every_byte_of_every_payload() {
    let (fake, payloads) = varied().await;
    let to = fake.files().join("a.JSONL");
    let ran = export(&fake, &to).await;
    assert_eq!(ran.code, Some(0), "{ran:?}");
    let text = std::fs::read_to_string(&to).unwrap();
    let records: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).unwrap()).collect();
    let exported: Vec<Vec<u8>> =
        records.iter().map(|record| STANDARD.decode(record["payload_b64"].as_str().unwrap()).unwrap()).collect();
    assert_eq!(exported, payloads);
    assert_eq!(records[0]["topic"], "=cmd,\"x\"");
    assert_conforms("export", &ran.json());
    let data = &ran.json()["data"];
    let total: usize = payloads.iter().map(Vec::len).sum();
    assert_eq!((&data["rows"], &data["payload_bytes"]), (&json!(4), &json!(total)));
    assert_eq!((&data["file_bytes"], &data["destination"]), (&json!(text.len()), &json!(to.to_str().unwrap())));
    assert_eq!(names(&fake.files()), [to]);
    // One command, one ID.
    let asked = fake.asked();
    assert!(asked.iter().all(|request| request["request_id"] == ran.json()["request_id"]));
}

#[tokio::test]
async fn csv_keeps_every_byte_and_starts_no_formula() {
    let (fake, payloads) = varied().await;
    let to = fake.files().join("a.csv");
    assert_eq!(export(&fake, &to).await.code, Some(0));
    let mut reader = csv::Reader::from_path(&to).unwrap();
    let header: Vec<&str> = "profile,seq,topic,topic_b64,received_at,qos,retained,dup,payload_b64,props_json".split(',').collect();
    assert_eq!(reader.headers().unwrap(), &header[..]);
    let rows: Vec<csv::StringRecord> = reader.records().map(Result::unwrap).collect();
    let exported: Vec<Vec<u8>> = rows.iter().map(|row| STANDARD.decode(&row[8]).unwrap()).collect();
    assert_eq!(exported, payloads);
    assert_eq!(&rows[0][2], "'=cmd,\"x\"", "shown, not run");
    assert_eq!(STANDARD.decode(&rows[0][3]).unwrap(), b"=cmd,\"x\"");
    assert_eq!(rows[0].iter().take(8).skip(4).collect::<Vec<_>>(), ["2026-12-24T02:15:03.100000Z", "1", "false", "false"]);
    assert!(std::fs::read(&to).unwrap().ends_with(b"\r\n"));
}

#[tokio::test]
async fn properties_travel_as_one_column() {
    let fake = Fake::new(|_| {
        let mut message = message(1, "a", b"1");
        message["properties"] = json!({ "content_type": "text/plain, \"x\"" });
        Reply::Data(page(vec![message], None))
    })
    .await;
    let properties = json!({ "content_type": "text/plain, \"x\"" });
    let (jsonl, csv) = (fake.files().join("a.jsonl"), fake.files().join("a.csv"));
    export(&fake, &jsonl).await;
    export(&fake, &csv).await;
    let record: Value = serde_json::from_str(&std::fs::read_to_string(&jsonl).unwrap()).unwrap();
    let row = csv::Reader::from_path(&csv).unwrap().records().next().unwrap().unwrap();
    for column in [record["props_json"].as_str().unwrap(), &row[9]] {
        assert_eq!(serde_json::from_str::<Value>(column).unwrap(), properties);
    }
}

#[tokio::test]
async fn a_topic_without_messages_makes_an_empty_file() {
    let fake = Fake::new(|_| Reply::Data(page(Vec::new(), None))).await;
    let to = fake.files().join("a.jsonl");
    assert_eq!(export(&fake, &to).await.json()["data"]["rows"], 0);
    assert_eq!(std::fs::read(&to).unwrap(), b"");
}

#[tokio::test]
async fn a_cursor_that_expires_midway_leaves_no_file() {
    let fake = Fake::new(|request| match request["args"].get("cursor") {
        None => Reply::Data(page(vec![message(1, "a", b"1")], Some("v1.next"))),
        Some(_) => Reply::Refuse("mqtt.cursor.expired", false),
    })
    .await;
    assert_fails(&fake, "mqtt.cursor.expired").await;
}

#[tokio::test]
async fn a_message_that_expires_midway_leaves_no_file() {
    let fake = Fake::new(|request| {
        if request["op"] == "export" {
            return Reply::Data(page(vec![message(1, "a", &long())], None));
        }
        match offset(request) {
            0 => Reply::Data(json!({
                "profile": "venice", "message": message(1, "a", &long()), "range": range(&long(), 0, 1000),
            })),
            _ => Reply::Refuse("mqtt.message.unavailable", false),
        }
    })
    .await;
    assert_fails(&fake, "mqtt.message.unavailable").await;
}

/// The first range of a long payload is `$range`, which does not add up.
macro_rules! wrong_ranges {
    ($($name:ident: $range:expr;)+) => {
        $(#[tokio::test]
        async fn $name() {
            let range: fn(&Value) -> Value = $range;
            let fake = Fake::new(move |request| {
                if request["op"] == "export" {
                    return Reply::Data(page(vec![message(1, "a", &long())], None));
                }
                let message = message(1, "a", &long());
                Reply::Data(json!({ "profile": "venice", "message": message, "range": range(request) }))
            })
            .await;
            assert_fails(&fake, "mqtt.daemon.incompatible").await;
        })+
    };
}

wrong_ranges! {
    a_payload_that_ends_early_leaves_no_file: |_| json!({ "offset": 0, "payload_b64": "AAE=" });
    a_payload_that_repeats_leaves_no_file: |_| range(&long(), 0, 1000);
    a_payload_that_never_advances_leaves_no_file: |request| {
        json!({ "offset": offset(request), "payload_b64": "", "next_offset": offset(request) })
    };
    a_payload_that_is_not_base64_leaves_no_file: |request| {
        json!({ "offset": offset(request), "payload_b64": "?" })
    };
}

#[tokio::test]
async fn an_existing_file_is_never_touched() {
    let fake = Fake::new(|_| Reply::Data(page(Vec::new(), None))).await;
    let to = fake.files().join("a.jsonl");
    std::fs::write(&to, "mine").unwrap();
    let ran = export(&fake, &to).await;
    assert_eq!((ran.code, &ran.json()["error"]["code"]), (Some(1), &json!("mqtt.output.exists")));
    assert_eq!(std::fs::read(&to).unwrap(), b"mine");
    assert_eq!(fake.asked().len(), 0, "refused before a long export starts");
}

/// The name is free when the export starts and taken when it ends.
#[tokio::test]
async fn a_file_that_appears_meanwhile_is_never_touched() {
    let (sender, receiver) = std::sync::mpsc::channel::<PathBuf>();
    let fake = Fake::new(move |_| {
        std::fs::write(receiver.recv().unwrap(), "theirs").unwrap();
        Reply::Data(page(vec![message(1, "a", b"1")], None))
    })
    .await;
    let to = fake.files().join("a.jsonl");
    sender.send(to.clone()).unwrap();
    let ran = export(&fake, &to).await;
    assert_eq!((ran.code, &ran.json()["error"]["code"]), (Some(1), &json!("mqtt.output.exists")));
    assert_eq!(std::fs::read(&to).unwrap(), b"theirs");
    assert_eq!(names(&fake.files()), [to]);
}

#[cfg(unix)]
#[tokio::test]
async fn a_symlink_is_not_written_through() {
    let fake = Fake::new(|_| Reply::Data(page(Vec::new(), None))).await;
    let (to, elsewhere) = (fake.files().join("a.jsonl"), fake.dir.path().join("elsewhere"));
    std::os::unix::fs::symlink(&elsewhere, &to).unwrap();
    let ran = export(&fake, &to).await;
    assert_eq!(ran.json()["error"]["code"], "mqtt.output.exists");
    assert!(!elsewhere.exists());
}

#[tokio::test]
async fn a_missing_directory_is_named() {
    let fake = Fake::new(|_| Reply::Data(page(Vec::new(), None))).await;
    let to = fake.files().join("missing").join("a.jsonl");
    let reply = export(&fake, &to).await.json();
    assert_conforms("export", &reply);
    let error = &reply["error"];
    assert_eq!(error["code"], "mqtt.output.failed");
    let detail = json!({ "kind": "output", "path": to.to_str().unwrap(), "problem": "no_directory" });
    assert_eq!(error["detail"], detail);
}

/// A limit on file size fails a write in the middle, as a full disk does.
#[cfg(target_os = "linux")]
#[tokio::test]
async fn running_out_of_room_leaves_no_file() {
    let fake = Fake::new(|request| {
        if request["op"] == "export" {
            return Reply::Data(page(vec![message(1, "a", &long())], None));
        }
        let range = range(&long(), offset(request), 128 * 1024);
        Reply::Data(json!({ "profile": "venice", "message": message(1, "a", &long()), "range": range }))
    })
    .await;
    let to = fake.files().join("a.jsonl");
    let program = biscuit_test_harness::bin_exe!("mqtt");
    let mut shell = std::process::Command::new("sh");
    shell.args(["-c", "trap '' XFSZ; ulimit -f 8; exec \"$@\"", "sh"]).arg(program);
    shell.args(["export", "--profile", "venice", "a", "--output", "json", "--to"]).arg(&to);
    shell.env("MQTT_RUNTIME_DIR", fake.runtime_dir());
    let ran = tokio::task::spawn_blocking(move || crate::command::finish(shell)).await.unwrap();
    let error = ran.json()["error"].clone();
    assert_eq!((&error["code"], &error["detail"]["problem"]), (&json!("mqtt.output.failed"), &json!("full")));
    assert_eq!(names(&fake.files()), Vec::<PathBuf>::new());
}

#[cfg(unix)]
#[tokio::test]
async fn an_exported_file_is_private() {
    use std::os::unix::fs::PermissionsExt as _;
    let fake = Fake::new(|_| Reply::Data(page(Vec::new(), None))).await;
    let to = fake.files().join("a.csv");
    export(&fake, &to).await;
    assert_eq!(std::fs::metadata(&to).unwrap().permissions().mode() & 0o777, 0o600);
}

#[tokio::test]
async fn an_interrupted_export_leaves_no_file() {
    let fake = Fake::new(|request| match request["args"].get("cursor") {
        None => Reply::Data(page(vec![message(1, "a", b"1")], Some("v1.next"))),
        Some(_) => Reply::Silence,
    })
    .await;
    let to = fake.files().join("a.jsonl");
    let mut command = command(Some(&fake.runtime_dir()), &["export", "--profile", "venice", "a", "--to", to.to_str().unwrap()]);
    command.stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped());
    // Its own process group, so that the interruption reaches only it.
    #[cfg(windows)]
    std::os::windows::process::CommandExt::creation_flags(&mut command, 0x200);
    let child = command.spawn().unwrap();
    fake.until_asked(2).await;
    assert_eq!(names(&fake.files()).len(), 1, "the partial file is there");
    interrupt(child.id());
    let output = tokio::task::spawn_blocking(move || child.wait_with_output()).await.unwrap().unwrap();
    assert_eq!((output.status.code(), output.stdout.as_slice()), (Some(130), &b""[..]));
    assert_eq!(names(&fake.files()), Vec::<PathBuf>::new());
}

#[cfg(unix)]
pub fn interrupt(process: u32) {
    let sent = std::process::Command::new("kill").args(["-INT", &process.to_string()]).status();
    assert!(sent.unwrap().success());
}

#[cfg(windows)]
pub fn interrupt(process: u32) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GenerateConsoleCtrlEvent(event: u32, group: u32) -> i32;
    }
    const CTRL_BREAK_EVENT: u32 = 1;
    // SAFETY: plain integers; the group is that of a child of this test.
    let sent = unsafe { GenerateConsoleCtrlEvent(CTRL_BREAK_EVENT, process) };
    assert_ne!(sent, 0, "{}", std::io::Error::last_os_error());
}

#[tokio::test]
async fn a_saved_payload_is_the_original_bytes() {
    let (fake, payloads) = varied().await;
    for (id, payload) in payloads.iter().enumerate() {
        let to = fake.files().join(format!("{id}.bin"));
        let id = id.to_string();
        let save = ["message", "--profile", "venice", &id, "--save-to", to.to_str().unwrap(), "--output", "json"];
        let ran = ask(&fake.runtime_dir(), &save).await;
        assert_eq!(ran.code, Some(0), "{ran:?}");
        if id == "0" {
            assert_conforms("message", &ran.json());
        }
        assert_eq!(&std::fs::read(&to).unwrap(), payload);
        assert_eq!(ran.json()["data"]["file_bytes"], payload.len());
    }
}
