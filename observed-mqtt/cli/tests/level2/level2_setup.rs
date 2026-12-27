//! `mqtt connect` as a person uses it: typed answers, a scripted broker, and
//! the real `mqttd` behind a simulated service manager.

use std::fs;
#[cfg(unix)]
use std::time::{Duration, Instant};

use biscuit_test_harness::TerminalHarness as _;
use biscuit_test_harness::tmux::TmuxHarness;
use test_toolkit::{Backend, Level, require_level};
use tokio::runtime::Runtime;

use crate::broker::{Authority, Broker, Sent, qos1};
use crate::dialogue::{Dialogue, ENTER, ESCAPE, profile};
use crate::site::{EMPTY, SETTINGS, Site};

const BACKSPACE: &str = "\u{7f}";
const DOWN: &str = "\u{1b}[B";

fn dialogue(site: Site) -> Dialogue<TmuxHarness> {
    let mut harness = TmuxHarness::new();
    harness.spawn_shell().expect("a tmux session");
    harness.resize(100, 100).unwrap();
    // The shell has the variable of whoever runs the tests.
    Dialogue::new(harness, site, Some("tmux-256color"))
}

macro_rules! needs_tmux {
    () => {
        require_level!(Level::L2, TmuxHarness::available(), Backend::Tmux)
    };
}

/// From nothing to a stored message, with a password that is never shown.
#[test]
fn level2_the_first_broker_is_set_up_and_collected_from() {
    needs_tmux!();
    let mut dialogue = dialogue(Site::new());
    let broker = dialogue.runtime.block_on(Broker::new());
    dialogue.start("connect --add");
    dialogue.answer("Name:", "venice");
    dialogue.answer("Broker address:", &broker.url());
    dialogue.answer("Topic filter:", "home/#");
    dialogue.answer("Another filter:", "$SYS/#");
    dialogue.answer("Another filter:", ENTER);
    dialogue.runtime.block_on(async { broker.accept().await.connack(0x87).await });
    dialogue.answer("Username:", "reader");
    dialogue.answer("Password:", "hunter2");
    let asked = dialogue.answer("Send the login all the same? [y/N]", "y");
    assert!(asked.contains("The broker asks for a login."), "{asked}");
    let trial = dialogue.runtime.block_on(broker.serve());
    assert_eq!(trial.connect.password.as_deref(), Some("hunter2"));
    let asked = dialogue.answer("Collect in the background, and start again at login? [Y/n]", ENTER);
    assert!(asked.contains("Any program running as you can publish"), "{asked}");
    let mut collecting = dialogue.runtime.block_on(broker.serve());
    let shown = dialogue.end(0);
    assert!(shown.contains("Service started. Collecting from venice."), "{shown}");
    assert_eq!(shown.matches("Saved venice.").count(), 1, "{shown}");
    assert!(!shown.contains("hunter2") && !dialogue.site.seen().contains("hunter2"), "{shown}");
    let definition = fs::read_to_string(dialogue.site.beside_programs("service.json")).unwrap();
    let definition: serde_json::Value = serde_json::from_str(&definition).unwrap();
    assert_eq!(definition["config"], dialogue.site.config().to_str().unwrap());

    dialogue.runtime.block_on(collecting.publish(qos1(1, "home/hall", b"21.5")));
    // It acknowledges what it has stored.
    assert_eq!(dialogue.runtime.block_on(collecting.next()), Sent::Puback(1));
    dialogue.start("history --profile venice home/hall");
    let shown = dialogue.end(0);
    assert!(shown.contains("21.5"), "{shown}");
}

/// Every broker off, and on again, each time as the restarted daemon sees it.
#[test]
fn level2_what_is_picked_survives_a_restart() {
    needs_tmux!();
    let broker = tokio::runtime::Runtime::new().unwrap();
    let (venice, paris) = broker.block_on(async { (Broker::new().await, Broker::new().await) });
    let profiles = profile("venice", &venice.url(), true) + &profile("paris", &paris.url(), true);
    let mut dialogue = dialogue(Site::with(&(SETTINGS.to_string() + &profiles)));
    let enabled = |dialogue: &Dialogue<TmuxHarness>| -> Vec<bool> {
        dialogue.site.loaded().profiles.iter().map(|profile| profile.enabled).collect()
    };
    let before = dialogue.site.text();
    let Dialogue { runtime, site, .. } = &mut dialogue;
    let mut peers = runtime.block_on(async { tokio::join!(site.start(), venice.serve(), paris.serve()) });

    dialogue.start("connect");
    let asked = dialogue.answer("Space=On/Off", ESCAPE);
    assert!(asked.contains("venice") && asked.contains(&paris.url()) && asked.contains("ready"), "{asked}");
    assert!(dialogue.end(0).contains("Nothing had to be changed."));
    dialogue.start("connect");
    dialogue.answer("Space=On/Off", ENTER);
    assert!(dialogue.end(0).contains("Nothing had to be changed."));
    assert_eq!(dialogue.site.text(), before);

    dialogue.start("connect");
    dialogue.answer("Space=On/Off", &format!(" {DOWN} {ENTER}"));
    let shown = dialogue.end(0);
    assert!(shown.contains("Turned off: venice, paris"), "{shown}");
    assert_eq!(enabled(&dialogue), [false, false]);
    let last = dialogue.runtime.block_on(async { (peers.1.next().await, peers.2.next().await) });
    assert_eq!(last, (Sent::Disconnect, Sent::Disconnect));
    dialogue.site.stop();
    dialogue.start("status");
    let shown = dialogue.end(1);
    assert!(shown.contains("not running") && shown.contains("mqtt connect"), "{shown}");

    let Dialogue { runtime, site, .. } = &mut dialogue;
    runtime.block_on(site.start());
    let quiet = dialogue.runtime.block_on(async { venice.is_quiet().await && paris.is_quiet().await });
    assert!(quiet, "a broker that is off was connected to");
    dialogue.start("connect");
    dialogue.answer("Space=On/Off", &format!(" {DOWN} {ENTER}"));
    peers = dialogue.runtime.block_on(async { ((), venice.serve().await, paris.serve().await) });
    let shown = dialogue.end(0);
    assert!(shown.contains("Turned on: venice, paris"), "{shown}");
    assert_eq!(enabled(&dialogue), [true, true]);
    drop(peers);
    dialogue.site.stop();
    let Dialogue { runtime, site, .. } = &mut dialogue;
    runtime.block_on(async { tokio::join!(site.start(), venice.serve(), paris.serve()) });
}

/// A broker that says nothing is not one that wants a login.
#[test]
fn level2_silence_leads_to_the_address_and_leaving_saves_nothing() {
    needs_tmux!();
    let mut dialogue = dialogue(Site::with(EMPTY));
    let broker = dialogue.runtime.block_on(Broker::new());
    let add = format!("connect --add --name venice --address {} --filter 'home/#' --protocol 5", broker.url());
    dialogue.start(&add);
    dialogue.runtime.block_on(broker.hang_up());
    let asked = dialogue.answer("Save it anyway, without having tried it? [y/N]", ENTER);
    assert!(asked.contains("No connection") && !asked.contains("login"), "{asked}");
    dialogue.answer("Broker address:", ESCAPE);
    let shown = dialogue.end(1);
    assert!(shown.contains("nothing was saved"), "{shown}");
    assert_eq!(dialogue.site.text(), EMPTY);

    // The same answered with yes, on a system without services.
    fs::write(dialogue.site.beside_programs("unmanaged"), "").unwrap();
    dialogue.start(&add);
    dialogue.runtime.block_on(broker.hang_up());
    dialogue.answer("Save it anyway, without having tried it? [y/N]", "y");
    let shown = dialogue.end(0);
    assert!(shown.contains("Saved venice.") && shown.contains("mqttd run --config"), "{shown}");
    assert!(!shown.contains("service install"), "{shown}");
    assert_eq!(dialogue.site.loaded().profiles.len(), 1);
}

/// A wrong password is asked for again, and an edit keeps the right one.
#[test]
fn level2_a_login_can_be_corrected_and_is_kept_by_an_edit() {
    needs_tmux!();
    let mut dialogue = dialogue(Site::with(EMPTY));
    let broker = dialogue.runtime.block_on(Broker::new());
    dialogue.start(&format!(
        "connect --add --name venice --address {} --filter 'home/#' --username reader --allow-plaintext",
        broker.url()
    ));
    dialogue.runtime.block_on(async { broker.accept().await.connack(0x86).await });
    let asked = dialogue.answer("Username:", ENTER);
    assert!(asked.contains("The broker refused this login.") && asked.contains("reader"), "{asked}");
    dialogue.answer("Password:", "hunter2");
    let trial = dialogue.runtime.block_on(broker.serve());
    assert_eq!((trial.connect.username.as_deref(), trial.connect.password.as_deref()), (Some("reader"), Some("hunter2")));
    dialogue.answer("Collect in the background, and start again at login? [Y/n]", "n");
    let shown = dialogue.end(0);
    assert!(shown.contains("mqttd service install --config"), "{shown}");
    assert!(!dialogue.site.beside_programs("service.json").exists());

    dialogue.start("connect --edit venice");
    let asked = dialogue.answer("Broker address:", ENTER);
    assert!(asked.contains(&broker.url()), "{asked}");
    dialogue.answer("Topic filter:", "garden");
    let asked = dialogue.until("complaint", |screen| screen.contains("home/#garden") && screen.contains("last"));
    assert!(!asked.contains("Another filter:"), "{asked}");
    dialogue.answer("Topic filter:", &format!("{}garden/#", BACKSPACE.repeat("home/#garden".len())));
    dialogue.answer("Another filter:", ENTER);
    dialogue.answer("Username:", ENTER);
    dialogue.answer("Password:", ENTER);
    let trial = dialogue.runtime.block_on(broker.serve());
    assert_eq!(trial.connect.password.as_deref(), Some("hunter2"));
    let shown = dialogue.end(0);
    assert!(shown.contains("Press Enter to keep the password.") && shown.contains("Saved venice."), "{shown}");
    let profile = &dialogue.site.loaded().profiles[0];
    assert_eq!((profile.subscriptions[0].filter.as_str(), profile.allow_plaintext), ("garden/#", true));
}

/// An unknown authority is a reason to ask for its file, and none to go on
/// without encryption.
#[test]
fn level2_an_unknown_certificate_asks_for_its_authority() {
    needs_tmux!();
    let mut dialogue = dialogue(Site::with(EMPTY));
    let authority = Authority::issuing("127.0.0.1");
    // The space at the end is part of the name.
    let ca = dialogue.site.path("ca.pem ");
    fs::write(&ca, &authority.ca_pem).unwrap();
    let broker = Broker::at(([127, 0, 0, 1], 0).into(), "mqtts", Some(authority));
    let broker = dialogue.runtime.block_on(broker);
    dialogue.start(&format!("connect --add --name venice --address {} --filter 'home/#'", broker.address()));
    dialogue.runtime.block_on(broker.fail_handshake());
    let asked = dialogue.answer("Broker address:", ENTER);
    assert!(asked.contains("certificate") && !asked.contains("mqtt://"), "{asked}");
    dialogue.answer("CA file:", ca.to_str().unwrap());
    let _trial = dialogue.runtime.block_on(broker.serve());
    dialogue.answer("Collect in the background, and start again at login? [Y/n]", ESCAPE);
    dialogue.end(0);
    let profile = &dialogue.site.loaded().profiles[0];
    assert_eq!(profile.url.to_string(), format!("mqtts://{}", broker.address()));
    assert_eq!(profile.tls.ca.as_deref(), Some(ca.as_path()));
}

/// Spaces and commas belong to a filter and a username, also when the answers
/// are offered again. They cannot belong to a name or an address.
#[test]
fn level2_answers_are_saved_as_they_were_typed() {
    needs_tmux!();
    let mut dialogue = dialogue(Site::with(EMPTY));
    let broker = dialogue.runtime.block_on(Broker::new());
    let filters = [" room/temperature ", "a, b/+", " office/+/x "];
    dialogue.start("connect --add");
    dialogue.answer("Name:", " venice ");
    dialogue.answer("Broker address:", &format!(" {} ", broker.url()));
    dialogue.answer("Topic filter:", filters[0]);
    dialogue.answer("Another filter:", filters[1]);
    dialogue.answer("Another filter:", filters[2]);
    dialogue.answer("Another filter:", ENTER);
    let refuse_first = |filter: &str| if filter == filters[0] { 0x87 } else { 1 };
    dialogue.runtime.block_on(broker.granting(refuse_first));
    dialogue.answer("Username:", " reader ");
    dialogue.answer("Password:", " hunter2 ");
    dialogue.answer("Send the login all the same? [y/N]", " y ");
    let trial = dialogue.runtime.block_on(broker.granting(refuse_first));
    let login = (trial.connect.username.as_deref(), trial.connect.password.as_deref());
    assert_eq!(login, (Some(" reader "), Some(" hunter2 ")));
    dialogue.answer("Save it anyway? [y/N]", ENTER);
    dialogue.answer("Topic filter:", ENTER);
    dialogue.answer("Another filter:", ENTER);
    dialogue.answer("Another filter:", ENTER);
    dialogue.answer("Another filter:", ENTER);
    dialogue.runtime.block_on(broker.serve());
    dialogue.answer("Collect in the background, and start again at login? [Y/n]", "n");
    dialogue.end(0);
    let profile = &dialogue.site.loaded().profiles[0];
    assert_eq!((profile.id.as_str(), profile.url.to_string()), ("venice", broker.url()));
    let saved: Vec<&str> = profile.subscriptions.iter().map(|saved| saved.filter.as_str()).collect();
    assert_eq!(saved, filters);
    assert_eq!(profile.login.as_ref().unwrap().username, " reader ");
}

/// Enter at every question keeps the file as it is, byte for byte.
#[test]
fn level2_an_edit_that_accepts_every_suggestion_changes_nothing() {
    needs_tmux!();
    let authority = Authority::issuing("127.0.0.1");
    let trusted = authority.ca_pem.clone();
    let runtime = Runtime::new().unwrap();
    let broker = runtime.block_on(Broker::at(([127, 0, 0, 1], 0).into(), "mqtts", Some(authority)));
    let config = format!(
        "{SETTINGS}[[profiles]]\nid = \"venice\"\nurl = \"{}\"\nprotocol = \"3.1.1\"\nclient_id = \"rb-venice\"\n\
         username = \" reader \"\npassword_file = \"password\"\nca_file = \"ca.pem\"\n\
         subscriptions = [{{ filter = \" room/temperature \", qos = 0 }}]\n",
        broker.url()
    );
    let mut dialogue = dialogue(Site::with(&config));
    fs::write(dialogue.site.path("password"), "hunter2").unwrap();
    let ca = dialogue.site.path("ca.pem");
    fs::write(&ca, Authority::issuing("127.0.0.1").ca_pem).unwrap();
    dialogue.start("connect --edit venice");
    dialogue.answer("Broker address:", ENTER);
    dialogue.answer("Topic filter:", ENTER);
    dialogue.answer("Another filter:", ENTER);
    dialogue.answer("Username:", ENTER);
    let asked = dialogue.answer("Password:", ENTER);
    assert!(asked.contains("Press Enter to keep the password."), "{asked}");
    // An authority that is not the broker's leads to the question for its file.
    runtime.block_on(broker.fail_handshake());
    dialogue.answer("Broker address:", ENTER);
    fs::write(&ca, trusted).unwrap();
    let asked = dialogue.answer("CA file:", ENTER);
    assert!(asked.contains(ca.to_str().unwrap()), "{asked}");
    let trial = runtime.block_on(broker.serve());
    let login = (trial.connect.username.as_deref(), trial.connect.password.as_deref());
    assert_eq!(login, (Some(" reader "), Some("hunter2")));
    dialogue.end(0);
    assert_eq!(dialogue.site.text(), config);
}

#[test]
fn level2_a_removal_has_to_be_confirmed() {
    needs_tmux!();
    let mut dialogue =
        dialogue(Site::with(&(SETTINGS.to_string() + &profile("venice", "mqtt://127.0.0.1:1", true))));
    for (answer, left) in [(ENTER, 1), ("y", 0)] {
        dialogue.start("connect --remove venice");
        dialogue.answer("Remove venice? [y/N]", answer);
        dialogue.end(0);
        assert_eq!(dialogue.site.loaded().profiles.len(), left);
    }
}

/// Whoever closes the window during a question must not leave a program behind.
#[cfg(unix)]
#[test]
fn level2_a_closed_terminal_ends_the_command() {
    needs_tmux!();
    let mut dialogue = dialogue(Site::with(EMPTY));
    dialogue.start("connect --add");
    dialogue.until("question", |screen| screen.contains("Name:"));
    let program = dialogue.site.program("mqtt");
    // `pgrep` finds the program by its path, which no other test shares.
    let is_running = || {
        let found = std::process::Command::new("pgrep").arg("-f").arg(format!("^{}", program.display())).output();
        !found.unwrap().stdout.is_empty()
    };
    assert!(is_running());
    let mut close = biscuit_test_harness::tmux::tmux_command();
    let closed = close.args(["kill-session", "-t", dialogue.harness.session_name()]).status().unwrap();
    assert!(closed.success());
    let started = Instant::now();
    while is_running() {
        if started.elapsed() > Duration::from_secs(5) {
            let _ = std::process::Command::new("pkill").args(["-9", "-f"]).arg(format!("^{}", program.display())).status();
            panic!("it still runs without its terminal");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
