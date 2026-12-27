//! Text that anyone can publish must not reach the terminal as a command.

use biscuit_test_harness::tmux::TmuxHarness;
use serde_json::json;
use test_toolkit::{Backend, Level, require_level};

use crate::fake::Reply;
use crate::level2_layouts::message;
use crate::pane::Pane;

/// Clear the screen, go to its start, set the title, open a link, start a red
/// text with a C1 control, overwrite the line, and reverse what follows.
const HOSTILE: &str =
    "\u{1b}[2J\u{1b}[H\u{1b}]0;owned\u{7}\u{1b}]8;;http://evil\u{1b}\\\u{9b}31m\rgone\u{202e}<b>**x**";

#[test]
fn level2_hostile_text_cannot_control_a_wide_terminal() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    assert_harmless(120);
}

#[test]
fn level2_hostile_text_cannot_control_a_narrow_terminal() {
    require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux);
    assert_harmless(60);
}

fn assert_harmless(columns: u32) {
    let mut pane = Pane::new(columns, |request| match request["op"].as_str().unwrap() {
        "message" => {
            let mut message = message("1", HOSTILE, HOSTILE);
            message["properties"] =
                json!({ "content_type": HOSTILE, "user_properties": [{ "name": HOSTILE, "value": HOSTILE }] });
            Reply::Data(json!({ "profile": "venice", "message": message }))
        }
        "latest" => Reply::Data(json!({
            "profile": "venice", "coverage": "complete", "items": [message("1", HOSTILE, HOSTILE)],
        })),
        _ => Reply::Envelope(json!({
            "version": 2, "ok": false,
            "error": { "code": "mqtt.request.invalid", "message": HOSTILE, "retryable": false },
        })),
    });
    let title = pane.tmux("#{pane_title}");
    let latest: &[&str] = &["latest", "--profile", "venice", "#"];
    let detail: &[&str] = &["message", "--profile", "venice", "1"];
    let failure: &[&str] = &["gaps", "--profile", "venice"];
    let data = [detail, &["--output", "json"]].concat();
    for (run, arguments) in [latest, detail, failure, &data].into_iter().enumerate() {
        let shown = pane.run(arguments);
        let rows = shown.rows.join("");
        assert!(rows.contains(r"\u{1b}[2J") || rows.contains(r"\u001b[2J"), "{}", shown.pane);
        for sequence in ["\u{1b}]8;;http://evil", "\u{9b}", "\u{7}", "\u{1b}[31m"] {
            assert!(!shown.raw.contains(sequence), "{sequence:?} in {:?}", shown.raw);
        }
        assert_eq!(pane.tmux("#{pane_title}"), title);
        for earlier in 1..=run + 1 {
            assert!(shown.pane.contains(&format!("[begin {earlier}]")), "run {earlier} was cleared from\n{}", shown.pane);
        }
    }
}
