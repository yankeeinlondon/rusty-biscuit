//! Each distinct layout, on a narrow and a wide terminal where it differs.

use biscuit_test_harness::tmux::TmuxHarness;
use serde_json::{Value, json};
use test_toolkit::{Backend, Level, require_level};

use crate::fake::Reply;
use crate::pane::Pane;

const NARROW: u32 = 40;
const WIDE: u32 = 120;
const TIME: &str = "2026-12-24T02:15:03.100000Z";
/// Longer than a narrow terminal, without a place to break it.
const LONG_TOPIC: &str = "zigbee2mqtt/upstairs_bedroom_window_contact_sensor_left";
const READING: &str = r#"{"temperature":21.5,"humidity":40,"battery":97,"linkquality":120,"voltage":3000,"last":"end"}"#;
const CURSOR: &str = "v1.eyJvIjoiaGlzdG9yeSIsImIiOiIwMTIzNDU2Nzg5YWJjZGVmMDEyMzQ1Njc4OWFiY2RlZiIsImsiOjQ4MX0.\
    eyJhIjoxNzY2NTQxNjAwMDAwMDAwLCJiIjoxNzY2NTQ1MjAwMDAwMDAwfQ.0123456789abcdef-end";

pub fn message(seq: &str, topic: &str, payload: &str) -> Value {
    json!({
        "seq": seq, "topic": topic, "received_at": TIME, "qos": 1, "retained": false, "dup": false,
        "generation": "3", "encoding": "utf8", "bytes": payload.len(), "truncated": false, "payload": payload,
    })
}

fn answer(data: Value, warnings: &[&str]) -> Reply {
    Reply::Envelope(json!({ "version": 1, "ok": true, "data": data, "warnings": warnings }))
}

/// A gap in the coverage, as most of these results have.
fn partial(mut data: Value) -> Reply {
    data["profile"] = json!("venice");
    data["coverage"] = json!("partial");
    answer(data, &["mqtt.coverage.gap"])
}

macro_rules! needs_tmux {
    () => {
        require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux)
    };
}

#[test]
fn level2_messages_are_a_table_or_records_with_every_value_whole() {
    needs_tmux!();
    let mut pane = Pane::new(NARROW, |_| {
        partial(json!({
            "items": [message("5", LONG_TOPIC, READING), message("4", "home/küche/温度", "二十一度 ok"), message("2", "a", "")],
            "next_cursor": CURSOR,
        }))
    });
    let history = ["history", "--profile", "venice", "a"];
    let narrow = pane.run(&history);
    narrow.assert_styled();
    narrow.assert_tables(0);
    narrow.assert_shows(&["ID: 5", "ID: 4", "ID: 2", "(empty)", "二十一度 ok", "Coverage: partial", "There is more."]);
    for value in [LONG_TOPIC, TIME, "home/küche/温度", &format!("--cursor {CURSOR}")] {
        narrow.assert_exact(value);
    }

    pane.resize(200);
    let wide = pane.run(&history);
    wide.assert_styled();
    wide.assert_tables(1);
    wide.assert_shows(&["Received", "Payload", LONG_TOPIC, "home/küche/温度", "(empty)", "mqtt gaps --profile venice"]);
    wide.assert_exact(&format!("--cursor {CURSOR}"));
}

#[test]
fn level2_wide_characters_keep_the_borders_of_a_table_aligned() {
    needs_tmux!();
    let mut pane = Pane::new(WIDE, |_| {
        partial(json!({ "items": [
            message("4", "a", "二十一度"), message("3", "b", "plain"), message("2", "c", "🌡 21"),
            message("1", "d", "🔥🔥"), message("0", "e", "e\u{301}te\u{301}"),
        ]}))
    });
    let shown = pane.run(&["latest", "--profile", "venice", "#"]);
    shown.assert_tables(1);
    shown.assert_shows(&["二十一度", "🔥🔥"]);
}

/// Terminals draw joined emoji in different widths, so no table could be right
/// on all of them.
#[test]
fn level2_joined_emoji_are_not_put_in_a_table() {
    needs_tmux!();
    let mut pane = Pane::new(WIDE, |_| {
        partial(json!({ "items": [message("2", "a", "👩\u{200d}🔧 here"), message("1", "b", "🌡\u{fe0f} 21")] }))
    });
    let shown = pane.run(&["latest", "--profile", "venice", "#"]);
    shown.assert_tables(0);
    shown.assert_shows(&["Payload: 👩\u{200d}🔧 here", "Payload: 🌡\u{fe0f} 21"]);
}

#[test]
fn level2_a_watch_says_why_it_ended_and_how_to_go_on() {
    needs_tmux!();
    let mut pane = Pane::new(NARROW, |_| {
        partial(json!({ "items": [message("5", "a", "on")], "stop": "deadline", "resume_seq": "4711" }))
    });
    let watch = ["watch", "--profile", "venice", "a"];
    for (columns, tables) in [(NARROW, 0), (WIDE, 1)] {
        pane.resize(columns);
        let shown = pane.run(&watch);
        shown.assert_styled();
        shown.assert_tables(tables);
        shown.assert_shows(&["1 message before the time ran out.", "To continue without missing any, add"]);
        shown.assert_exact("--after-seq 4711");
    }
}

#[test]
fn level2_a_payload_is_shown_whole() {
    needs_tmux!();
    let bytes = "AAEC".repeat(30);
    let binary = bytes.clone();
    let mut pane = Pane::new(NARROW, move |request| {
        let mut message = match request["args"]["id"].as_str().unwrap() {
            "1" => message("1", LONG_TOPIC, &format!("{{\n\t\"on\": true,\n\n        \"deep\": 1\n}}\n{READING}\n```\nlast")),
            _ => {
                let mut message = message("2", "camera", &binary);
                message["encoding"] = json!("base64");
                message["bytes"] = json!(90);
                message
            }
        };
        message["properties"] = json!({
            "content_type": "application/vnd.example.reading+json;charset=utf-8",
            "user_properties": [{ "name": "origin", "value": "bridge" }, { "name": "origin", "value": "again" }],
        });
        answer(json!({ "profile": "venice", "message": message }), &[])
    });
    for columns in [NARROW, WIDE] {
        pane.resize(columns);
        let text = pane.run(&["message", "--profile", "venice", "1"]);
        text.assert_styled();
        text.assert_shows(&["Payload:", "User property: origin = bridge", "User property: origin = again"]);
        text.assert_exact(LONG_TOPIC);
        text.assert_exact(READING);
        text.assert_exact("application/vnd.example.reading+json;charset=utf-8");
        let has_row = |wanted: &str| text.rows.iter().any(|row| row == wanted);
        for row in ["{", "    \"on\": true,", "        \"deep\": 1", "}", "```", "last"] {
            assert!(has_row(row), "{row:?} is not a row of\n{}", text.rows.join("\n"));
        }
        let binary = pane.run(&["message", "--profile", "venice", "2"]);
        binary.assert_shows(&["Payload, as base64:"]);
        binary.assert_exact(&bytes);
    }
}

#[test]
fn level2_topics_come_with_their_branches() {
    needs_tmux!();
    let topic = |name: &str, live: bool| {
        let mut topic = json!({ "topic": name, "count": 12, "last_seq": "40", "last_seen": TIME });
        if live {
            topic["last_live"] = json!(TIME);
        }
        topic
    };
    let page = json!({
        "items": [topic("ratgdo/door", true), topic("ratgdo/light", false)],
        "branches": [{ "prefix": "ratgdo/", "topics": 2, "messages": 24 }],
    });
    let mut pane = Pane::new(NARROW, move |_| partial(page.clone()));
    for (columns, tables) in [(NARROW, 1), (WIDE, 2)] {
        pane.resize(columns);
        let shown = pane.run(&["topics", "--profile", "venice"]);
        shown.assert_tables(tables);
        shown.assert_shows(&["ratgdo/door", "ratgdo/light", "never", "Totals of the topics above:", "ratgdo/ "]);
    }
}

#[test]
fn level2_silence_and_gaps_keep_their_reasons() {
    needs_tmux!();
    let mut pane = Pane::new(NARROW, |request| match request["op"].as_str().unwrap() {
        "silent" => partial(json!({ "items": [
            { "topic": "ratgdo/door", "status": "silent", "last_live": TIME },
            { "topic": "ratgdo/light", "status": "retained_only" },
            { "topic": LONG_TOPIC, "status": "uncertain" },
        ]})),
        _ => partial(json!({ "items": [
            { "reason": "transport_outage", "uncertain": true, "start": TIME, "end": "2026-12-24T02:16:03.100000Z" },
            { "reason": "oversize", "uncertain": false, "filter": LONG_TOPIC, "start": TIME, "end": TIME, "lost_count": 1 },
        ]})),
    });
    // The topic makes the table of gaps wider than 120 columns.
    for (columns, tables) in [(NARROW, 0), (200, 1)] {
        pane.resize(columns);
        let silent = pane.run(&["silent", "--profile", "venice", "#", "--since", "6h"]);
        silent.assert_tables(tables);
        silent.assert_shows(&["ratgdo/door", "only ever replayed by the broker", "uncertain: a message may have been missed"]);
        silent.assert_exact(LONG_TOPIC);
        let gaps = pane.run(&["gaps", "--profile", "venice"]);
        gaps.assert_tables(tables);
        gaps.assert_shows(&["transport outage", "about 1m", "unknown", "oversize"]);
        gaps.assert_exact(LONG_TOPIC);
    }
}

#[test]
fn level2_the_state_of_the_service_is_readable() {
    needs_tmux!();
    let mut pane = Pane::new(NARROW, |request| match request["op"].as_str().unwrap() {
        "connections" => answer(json!({ "items": [{
            "profile": "venice", "transport": "mqtts", "protocol": "3.1.1", "state": "degraded", "reconnects": 2,
            "filters": [
                { "filter": LONG_TOPIC, "requested_qos": 1, "grant": { "outcome": "granted", "qos": 1 } },
                { "filter": "#", "requested_qos": 0, "grant": { "outcome": "refused", "reason_code": 128 } },
            ],
            "last_error": { "code": "mqtt.broker.rejected", "message": "the broker refused or ended the session",
                            "retryable": false },
        }]}), &[]),
        "stats" => partial(json!({
            "window": { "since": TIME, "until": TIME }, "messages": 3, "payload_bytes": 8, "retained": 1,
            "duplicates": 1, "first_received": TIME, "last_received": TIME,
        })),
        _ => answer(json!({
            "version": "0.1.0", "ready": false, "uptime_seconds": 93_784,
            "storage": { "writable": true, "payload_bytes": 5_300_000, "payload_budget_bytes": 10_737_418_240_u64,
                         "file_bytes": 7_000_000, "free_bytes": 900_000_000_000_u64 },
            "queue": { "messages": 1, "bytes": 900 }, "active_gaps": 1, "last_commit": TIME,
            "capabilities": ["status"],
        }), &[]),
    });
    for (columns, tables) in [(NARROW, 0), (WIDE, 1)] {
        pane.resize(columns);
        let connections = pane.run(&["connections"]);
        connections.assert_styled();
        connections.assert_tables(tables);
        connections.assert_shows(&["not every subscription was accepted", "refused with code 128", "Last error"]);
        connections.assert_exact(LONG_TOPIC);
        let status = pane.run(&["status"]);
        status.assert_shows(&["Ready: no", "Running for: 1d 2h", "5.1 MiB of at most 10.0 GiB", "Open gaps: 1"]);
        status.assert_exact("mqtt connections");
        let stats = pane.run(&["stats", "--profile", "venice", "#"]);
        stats.assert_shows(&["Messages: 3", "Marked as duplicate: 1", "Coverage: partial"]);
        stats.assert_exact(TIME);
    }
}

#[test]
fn level2_receipts_name_what_was_done_and_where() {
    needs_tmux!();
    const ID: &str = "2da691f2-048c-4dfe-b646-e6f2a715fc28";
    let mut pane = Pane::new(NARROW, |request| match request["op"].as_str().unwrap() {
        "publish" => answer(json!({
            "request_id": ID, "action": "publish", "profile": "venice", "topic": LONG_TOPIC, "outcome": "acknowledged",
            "started_at": TIME, "finished_at": TIME,
        }), &[]),
        "message" => {
            answer(json!({ "profile": "venice", "message": message("1", "a", "on"), "range": { "offset": 0, "payload_b64": "b24=" } }), &[])
        }
        _ => partial(json!({ "items": [] })),
    });
    let token = pane.fake.files().join("token");
    std::fs::write(&token, "a".repeat(64)).unwrap();
    let token = token.to_str().unwrap().to_string();
    let publish =
        ["publish", "--profile", "venice", LONG_TOPIC, "--payload", "on", "--control-token-file", token.as_str()];
    for columns in [NARROW, WIDE] {
        pane.resize(columns);
        let receipt = pane.run(&publish);
        receipt.assert_styled();
        receipt.assert_shows(&["Outcome: acknowledged. The broker has it.", "Action: publish"]);
        receipt.assert_exact(LONG_TOPIC);
        receipt.assert_exact(ID);

        let file = |extension: &str| {
            let name = format!("a_destination_that_is_too_long_for_one_row_{columns}.{extension}");
            pane.fake.files().join(name).to_str().unwrap().to_string()
        };
        let (export, save) = (file("jsonl"), file("bin"));
        let exported = pane.run(&["export", "--profile", "venice", LONG_TOPIC, "--to", &export]);
        exported.assert_shows(&["Saved: 0 messages", "Coverage: partial"]);
        exported.assert_exact(&export);
        let saved = pane.run(&["message", "--profile", "venice", "1", "--save-to", &save]);
        saved.assert_shows(&["Saved: the payload of message 1", "File size: 2 B"]);
        saved.assert_exact(&save);
    }
}

#[test]
fn level2_a_failure_says_what_to_do() {
    needs_tmux!();
    let mut pane = Pane::new(NARROW, |_| Reply::Refuse("mqtt.cursor.expired", false));
    for columns in [NARROW, WIDE] {
        pane.resize(columns);
        let shown = pane.run(&["latest", "--profile", "venice", "#"]);
        // The terminal breaks these lines wherever its edge is.
        shown.assert_exact("mqtt: scripted (mqtt.cursor.expired)\n");
        shown.assert_exact("  Stored messages have expired since. Start again without --cursor.\n");
    }
}
