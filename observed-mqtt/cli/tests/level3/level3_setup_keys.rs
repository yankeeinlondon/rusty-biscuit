//! The keys of `mqtt connect`, pressed as a person presses them.
//!
//! Each key under test is a key event of the X server, and kitty decides which
//! bytes it becomes. That depends on the keyboard protocol that the program
//! asked for, so typed bytes cannot show it. Commands and other plain text are
//! typed through the terminal's own remote control.

use std::fs;

use biscuit_test_harness::TerminalHarness as _;
use biscuit_test_harness::kitty::KittyHarness;
use biscuit_test_harness::xvfb::{Key, XvfbKitty};
use test_toolkit::{Level, require_level};

use crate::dialogue::{Dialogue, profile};
use crate::site::{EMPTY, SETTINGS, Site};

/// Nothing listens here, and nothing has to: the picker connects to no broker.
const URL: &str = "mqtt://127.0.0.1:1";

macro_rules! needs_private_display {
    () => {
        require_level!(Level::L3, XvfbKitty::can_launch(), "Xvfb + kitty (private X display)")
    };
}

fn terminal(config: &str) -> (XvfbKitty, Dialogue<KittyHarness>) {
    let kitty = XvfbKitty::launch(100, 50).expect("kitty on a private X display");
    // On a system without services, so that a saved broker leads to no question.
    let site = Site::with(config);
    fs::write(site.beside_programs("unmanaged"), "").unwrap();
    let dialogue = Dialogue::new(kitty.harness(), site, None);
    (kitty, dialogue)
}

/// Wait until the picker shows these rows, each up to the broker's address.
fn picker_shows(dialogue: &mut Dialogue<KittyHarness>, rows: [&str; 2]) {
    dialogue.until(&format!("picker with {rows:?}"), |screen| {
        let shown = screen.lines().filter_map(|row| Some(row.split_once(URL)?.0.trim()));
        screen.contains("Space=On/Off") && shown.eq(rows)
    });
}

/// Wait until the question at the bottom of the screen has this text.
fn question_shows(dialogue: &mut Dialogue<KittyHarness>, question: &str) {
    dialogue.until(question, |screen| {
        let mut rows = screen.lines().rev().map(str::trim).filter(|row| !row.is_empty());
        rows.next().is_some_and(|keys| keys.contains("Enter=Submit")) && rows.next() == Some(question)
    });
}

#[test]
fn level3_the_picker_saves_on_enter_and_on_no_other_key() {
    needs_private_display!();
    let config = SETTINGS.to_string() + &profile("venice", URL, true) + &profile("paris", URL, true);
    let (kitty, mut dialogue) = terminal(&config);

    for (is_escape, code, message) in
        [(true, 0, "Nothing had to be changed."), (false, 1, "canceled; nothing was saved")]
    {
        dialogue.start("connect");
        picker_shows(&mut dialogue, ["▶ ☑ venice", "☑ paris"]);
        kitty.press_key(Key::Space).unwrap();
        picker_shows(&mut dialogue, ["▶ ☐ venice", "☑ paris"]);
        if is_escape { kitty.press_key(Key::Escape) } else { kitty.press_ctrl('c') }.unwrap();
        let shown = dialogue.end(code);
        assert!(shown.contains(message), "{shown}");
        assert_eq!(dialogue.site.text(), config);
    }

    for (before, after, report) in [("☑", "☐", "Turned off: venice, paris"), ("☐", "☑", "Turned on: venice, paris")] {
        dialogue.start("connect");
        picker_shows(&mut dialogue, [&format!("▶ {before} venice"), &format!("{before} paris")]);
        kitty.press_key(Key::Space).unwrap();
        picker_shows(&mut dialogue, [&format!("▶ {after} venice"), &format!("{before} paris")]);
        kitty.press_key(Key::Down).unwrap();
        picker_shows(&mut dialogue, [&format!("{after} venice"), &format!("▶ {before} paris")]);
        kitty.press_key(Key::Space).unwrap();
        picker_shows(&mut dialogue, [&format!("{after} venice"), &format!("▶ {after} paris")]);
        kitty.press_key(Key::Enter).unwrap();
        let shown = dialogue.end(0);
        assert!(shown.contains(report), "{shown}");
        let enabled: Vec<bool> = dialogue.site.loaded().profiles.iter().map(|profile| profile.enabled).collect();
        assert_eq!(enabled, [after == "☑"; 2]);
    }
}

#[test]
fn level3_the_questions_of_an_add_take_capitals_and_can_be_left() {
    needs_private_display!();
    let (kitty, mut dialogue) = terminal(EMPTY);

    dialogue.start("connect --add");
    question_shows(&mut dialogue, "Name:");
    kitty.press_ctrl('c').unwrap();
    let shown = dialogue.end(1);
    assert!(shown.contains("canceled; nothing was saved"), "{shown}");
    assert_eq!(dialogue.site.text(), EMPTY);

    // A whole URL with a version can be saved without an answer of the broker.
    let add = format!("connect --add --name venice --address {URL} --protocol 5");
    for is_left in [true, false] {
        dialogue.start(&add);
        question_shows(&mut dialogue, "Topic filter:");
        kitty.press_shift('h').unwrap();
        question_shows(&mut dialogue, "Topic filter: H");
        dialogue.harness.send_text(b"ome/#").unwrap();
        question_shows(&mut dialogue, "Topic filter: Home/#");
        kitty.press_key(Key::Enter).unwrap();
        question_shows(&mut dialogue, "Another filter:");
        if is_left {
            kitty.press_key(Key::Escape).unwrap();
            let shown = dialogue.end(1);
            assert!(shown.contains("canceled; nothing was saved"), "{shown}");
            assert_eq!(dialogue.site.text(), EMPTY);
        }
    }
    kitty.press_key(Key::Enter).unwrap();
    question_shows(&mut dialogue, "Save it anyway, without having tried it? [y/N]");
    dialogue.harness.send_text(b"y").unwrap();
    question_shows(&mut dialogue, "Save it anyway, without having tried it? [y/N] y");
    kitty.press_key(Key::Enter).unwrap();
    let shown = dialogue.end(0);
    assert!(shown.contains("Saved venice."), "{shown}");
    let saved = dialogue.site.loaded();
    let filters: Vec<&str> = saved.profiles[0].subscriptions.iter().map(|saved| saved.filter.as_str()).collect();
    assert_eq!(filters, ["Home/#"]);
}
