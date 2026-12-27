//! What a person sees, on narrow and wide terminals.

use biscuit_terminal::output::{OutputTarget, render_output};
use biscuit_terminal::terminal::Terminal;
use observed_mqtt::{Error, OutputProblem, WarningCode};
use observed_mqtt::model::{ConnectionPage, Gap, Message, MessageDetail, Page, SilentTopic, Status, TopicPage};
use observed_mqtt::wire::Envelope;
use renderable::{OutputOptions, TerminalProfile, Width};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use uuid::Uuid;

use super::text::serialize;
use super::{Present, Success};

fn show<T: Present + Serialize + DeserializeOwned>(
    result: Value,
    warnings: Vec<WarningCode>,
    options: &OutputOptions,
) -> String {
    let envelope = Envelope::<T> {
        request_id: Uuid::nil(),
        outcome: Ok(serde_json::from_value(result).unwrap()),
        warnings,
    };
    let result = envelope.outcome.as_ref().unwrap();
    let success = Success { envelope: &envelope, result, options, target: OutputTarget::Terminal };
    render_output(&success, OutputTarget::Terminal, options).unwrap().text
}

fn columns(columns: u32) -> OutputOptions {
    OutputOptions::new(Width::Columns(columns), TerminalProfile::plain())
}

fn message(seq: &str, topic: &str, payload: &str) -> Value {
    json!({
        "seq": seq, "topic": topic, "received_at": "2026-12-24T02:15:03.100000Z", "qos": 1,
        "retained": seq == "2", "dup": false, "generation": "3", "encoding": "utf8",
        "bytes": payload.len(), "truncated": false, "payload": payload,
    })
}

fn history(options: &OutputOptions) -> String {
    let reading = r#"{"temperature":21.5,"humidity":40,"battery":97,"linkquality":120,"voltage":3000}"#;
    let page = json!({
        "profile": "venice", "coverage": "partial", "next_cursor": "v1.0123456789abcdef",
        "items": [message("5", "zigbee2mqtt/kitchen", reading), message("2", "zigbee2mqtt/kitchen", "")],
    });
    show::<Page<Message>>(page, vec![WarningCode::CoverageGap, WarningCode::HistoryPruned], options)
}

fn payload(options: &OutputOptions) -> String {
    let detail = json!({
        "profile": "venice", "message": message("5", "zigbee2mqtt/kitchen", "{\n\t\"on\": true\n}\n```\nend"),
    });
    show::<MessageDetail>(detail, Vec::new(), options)
}

fn topics(options: &OutputOptions) -> String {
    let page = json!({
        "profile": "venice", "coverage": "complete",
        "items": [
            { "topic": "ratgdo/door", "count": 12, "last_seq": "40",
              "last_seen": "2026-12-24T02:15:03.100000Z", "last_live": "2026-12-24T02:15:03.100000Z" },
            { "topic": "ratgdo/light", "count": 1, "last_seq": "3", "last_seen": "2026-12-24T01:00:00.000000Z" },
        ],
        "branches": [{ "prefix": "ratgdo", "topics": 2, "messages": 13 }],
    });
    show::<TopicPage>(page, Vec::new(), options)
}

fn silent(options: &OutputOptions) -> String {
    let page = json!({
        "profile": "venice", "coverage": "unknown",
        "items": [
            { "topic": "ratgdo/door", "status": "silent", "last_live": "2026-12-24T01:00:00.000000Z" },
            { "topic": "ratgdo/light", "status": "retained_only" },
            { "topic": "ratgdo/lock", "status": "uncertain", "last_live": "2026-12-24T01:00:00.000000Z" },
        ],
    });
    show::<Page<SilentTopic>>(page, vec![WarningCode::CoverageGap], options)
}

fn gaps(options: &OutputOptions) -> String {
    let page = json!({
        "profile": "venice", "coverage": "partial",
        "items": [
            { "reason": "transport_outage", "uncertain": false,
              "start": "2026-12-24T02:14:00.000000Z", "end": "2026-12-24T02:15:00.000000Z" },
            { "reason": "transport_outage", "uncertain": true, "filter": "ratgdo/#",
              "start": "2026-12-24T03:00:00.000000Z" },
        ],
    });
    show::<Page<Gap>>(page, Vec::new(), options)
}

fn connections(options: &OutputOptions) -> String {
    let page = json!({ "items": [{
        "profile": "venice", "transport": "mqtts", "protocol": "3.1.1", "state": "degraded", "reconnects": 2,
        "filters": [
            { "filter": "zigbee2mqtt/#", "requested_qos": 1, "grant": { "outcome": "granted", "qos": 0 } },
            { "filter": "#", "requested_qos": 0, "grant": { "outcome": "refused", "reason_code": 128 } },
        ],
    }]});
    show::<ConnectionPage>(page, Vec::new(), options)
}

fn status(options: &OutputOptions) -> String {
    let status = json!({
        "version": "0.1.0", "ready": false, "uptime_seconds": 93_784,
        "storage": { "writable": true, "payload_bytes": 5_300_000, "payload_budget_bytes": 10_737_418_240_u64,
                     "file_bytes": 7_000_000, "free_bytes": 900_000_000_000_u64 },
        "queue": { "messages": 1, "bytes": 900 },
        "active_gaps": 1, "last_commit": "2026-12-24T02:15:03.100000Z",
        "capabilities": ["status", "history"],
    });
    show::<Status>(status, Vec::new(), options)
}

macro_rules! views {
    ($($narrow:ident, $wide:ident: $view:ident;)+) => {
        $(
            #[test]
            fn $narrow() {
                insta::assert_snapshot!($view(&columns(40)));
            }

            #[test]
            fn $wide() {
                insta::assert_snapshot!($view(&columns(120)));
            }
        )+
    };
}

views! {
    history_on_a_narrow_terminal, history_on_a_wide_terminal: history;
    payload_on_a_narrow_terminal, payload_on_a_wide_terminal: payload;
    topics_on_a_narrow_terminal, topics_on_a_wide_terminal: topics;
    silent_on_a_narrow_terminal, silent_on_a_wide_terminal: silent;
    gaps_on_a_narrow_terminal, gaps_on_a_wide_terminal: gaps;
    connections_on_a_narrow_terminal, connections_on_a_wide_terminal: connections;
    status_on_a_narrow_terminal, status_on_a_wide_terminal: status;
}

/// Styles are on, so escape sequences are expected, but only our own.
#[test]
fn a_topic_and_a_payload_cannot_control_a_styled_terminal() {
    let hostile = "\u{1b}[2J\u{1b}]8;;http://evil\u{7}\u{9b}31m\r";
    let options = OutputOptions::new(Width::Columns(120), Terminal::new_optimistic(120).output_profile());
    let page = json!({ "profile": "venice", "coverage": "complete", "items": [message("1", hostile, hostile)] });
    let detail = json!({ "profile": "venice", "message": message("1", hostile, hostile) });
    for shown in [
        show::<Page<Message>>(page, Vec::new(), &options),
        show::<MessageDetail>(detail, Vec::new(), &options),
    ] {
        assert!(shown.contains('\u{1b}'), "styled: {shown:?}");
        for sequence in ["\u{1b}[2J", "\u{1b}]8;;http://evil", "\u{9b}", "\r", "\u{7}"] {
            assert!(!shown.contains(sequence), "{sequence:?} in {shown:?}");
        }
        assert!(shown.contains(r"\u{1b}[2J"), "{shown:?}");
    }
}

/// The edge of a terminal continues a row without changing it, so what is copied
/// is the value. No other output may have the marks that arrange this.
#[test]
fn values_longer_than_a_row_stay_whole() {
    let topic = "zigbee2mqtt/upstairs-bedroom-window_contact_sensor_left";
    let cursor = format!("v1.{}-end", "0123456789abcdef-".repeat(6));
    let page = json!({
        "profile": "venice", "coverage": "partial", "next_cursor": cursor,
        "items": [message("5", topic, "on")],
    });
    let line = format!("  {{\"reading\":\"{}\"}}", "x".repeat(60));
    let detail = json!({ "profile": "venice", "message": message("5", topic, &format!("a\n\n{line}\nb")) });
    let styled = OutputOptions::new(Width::Columns(40), Terminal::new_optimistic(40).output_profile());
    let is_mark = |c: char| ('\u{2060}'..='\u{206f}').contains(&c);
    for options in [styled, columns(40)] {
        let page = show::<Page<Message>>(page.clone(), vec![WarningCode::CoverageGap], &options);
        for whole in [topic, &format!("--cursor {cursor}"), "mqtt gaps --profile venice", "2026-12-24T02:15:03.100000Z"] {
            assert!(page.contains(whole), "{whole} in {page}");
        }
        let detail = show::<MessageDetail>(detail.clone(), Vec::new(), &options);
        assert!(detail.contains(&format!("a\n\n{line}\nb")), "{detail}");
        assert!(!page.contains(is_mark) && !detail.contains(is_mark));
    }
    let envelope = Envelope::<Page<Message>> {
        request_id: Uuid::nil(),
        outcome: Ok(serde_json::from_value(page).unwrap()),
        warnings: Vec::new(),
    };
    for target in [OutputTarget::Markdown, OutputTarget::MarkdownPlus, OutputTarget::Html] {
        let options = columns(40);
        let result = envelope.outcome.as_ref().unwrap();
        let success = Success { envelope: &envelope, result, options: &options, target };
        let text = render_output(&success, target, &options).unwrap().text;
        assert!(text.contains(&cursor) && !text.contains(is_mark), "{target}: {text}");
    }
}

/// Success and failure alike, with characters that each format has to escape.
#[test]
fn every_data_format_holds_the_same_value() {
    let hostile = "\u{1b}[2J\u{9b}\u{7f}\u{e000}'\"\\\n\r\t é 1.0 null";
    let page = json!({ "profile": "venice", "coverage": "complete", "items": [message("1", "a", hostile)] });
    let success = Envelope::<Page<Message>> {
        request_id: Uuid::nil(),
        outcome: Ok(serde_json::from_value(page).unwrap()),
        warnings: vec![WarningCode::CoverageGap],
    };
    let error = Error::output(std::path::Path::new(hostile), OutputProblem::Exists);
    let failure = Envelope::<Page<Message>> { request_id: Uuid::nil(), outcome: Err(error), warnings: Vec::new() };
    for envelope in [success, failure] {
        let expected = serde_json::to_value(&envelope).unwrap();
        let written = |target| {
            let text = serialize(&envelope, target).unwrap();
            assert!(!text.chars().any(|c| c.is_control() && c != '\n'), "{target}: {text:?}");
            text
        };
        let json: Value = serde_json::from_str(&written(OutputTarget::Json)).unwrap();
        assert_eq!(json, expected);
        let json5 = biscuit_file::Json5::from_str(written(OutputTarget::Json5)).unwrap();
        assert_eq!(json5.as_json_value(), &expected);
        let yaml = biscuit_file::Yaml::from_str(written(OutputTarget::Yaml)).unwrap();
        assert_eq!(yaml.as_json().unwrap(), expected);
        let toml = biscuit_file::Toml::from_str(written(OutputTarget::Toml)).unwrap();
        assert_eq!(toml.as_json_value().unwrap(), expected);
    }
}
