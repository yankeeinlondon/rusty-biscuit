//! Changes to a configuration file, through `EditSnapshot` on real files.

use std::fs;
use std::path::{Path, PathBuf};

use observed_mqtt::config_edit::{
    Change, EditSnapshot, LockedConfig, LoginEdit, NewLogin, NewProfile, ProfileEdit, Saved,
};
use observed_mqtt::profile::{Protocol, Qos, Subscription};
use observed_mqtt::secret::Password;
use observed_mqtt::{Config, Error, ErrorCode, ErrorDetail, PathProblem, Violation};
use tempfile::TempDir;

use crate::private_temp::private_temp;

const EXAMPLE: &str = include_str!("../../../deploy/config.example.toml");

struct Workspace(TempDir);

impl Workspace {
    fn new() -> Self {
        Self(private_temp())
    }

    /// A workspace with this configuration and the password file `external`.
    fn with(contents: &str) -> Self {
        let workspace = Self::new();
        fs::write(workspace.path("external"), "hunter2\n").unwrap();
        fs::write(workspace.config(), contents).unwrap();
        workspace
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }

    fn config(&self) -> PathBuf {
        self.path("config.toml")
    }

    fn text(&self) -> String {
        fs::read_to_string(self.config()).unwrap()
    }

    fn save(&self, changes: &[Change]) -> Result<Saved, Error> {
        EditSnapshot::open(&self.config())?.commit(changes)
    }

    /// Save, and return what the file then loads as.
    fn saved(&self, changes: &[Change]) -> Config {
        let saved = self.save(changes).unwrap();
        assert!(saved.file_changed && saved.durable);
        let config = Config::load(&self.config()).unwrap();
        config.check_files().unwrap();
        assert_eq!(saved.config, config);
        config
    }

    fn secrets(&self) -> Vec<String> {
        names(&self.path("secrets")).into_iter().filter(|name| name != ".gitignore").collect()
    }
}

fn names(directory: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(directory) else { return Vec::new() };
    let mut names: Vec<_> = entries.map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    names
}

/// The shipped example with one password file, which exists.
fn example() -> String {
    let lines = EXAMPLE.replace("/run/secrets/venice", "external");
    let mut lines: Vec<_> = lines.lines().collect();
    let london = lines.iter().position(|line| line.contains("rb-london-history")).unwrap();
    let end = london + lines[london..].iter().position(|line| line.starts_with("subscriptions")).unwrap();
    let login = |line: &str| line.starts_with("username") || line.starts_with("password_file");
    let kept: Vec<_> = lines[london..end].iter().copied().filter(|line| !login(line)).collect();
    lines.splice(london..end, kept);
    lines.join("\n") + "\n"
}

fn subscriptions(filters: &[(&str, Qos)]) -> Vec<Subscription> {
    filters.iter().map(|(filter, qos)| Subscription { filter: filter.parse().unwrap(), qos: *qos }).collect()
}

fn new_profile(id: &str) -> NewProfile {
    NewProfile {
        id: id.parse().unwrap(),
        url: format!("mqtts://{id}.example.com:8883").parse().unwrap(),
        protocol: Protocol::V5,
        client_id: format!("observed-mqtt-{id}-01234567").parse().unwrap(),
        login: None,
        allow_plaintext: false,
        ca_file: None,
        subscriptions: subscriptions(&[("zigbee2mqtt/#", Qos::AtLeastOnce), ("a, b/+", Qos::AtLeastOnce)]),
    }
}

fn login(username: &str, password: Option<&str>) -> NewLogin {
    let password = password.map(|text| Password::from_text(text).unwrap());
    NewLogin { username: username.into(), password }
}

fn edit(id: &str, edit: ProfileEdit) -> Change {
    Change::Edit(id.parse().unwrap(), edit)
}

fn set_login(id: &str, username: &str, password: Option<&str>) -> Change {
    let login = LoginEdit::Set(login(username, password));
    edit(id, ProfileEdit { login, ..ProfileEdit::default() })
}

fn enable(id: &str, enabled: bool) -> Change {
    Change::SetEnabled(id.parse().unwrap(), enabled)
}

fn remove(id: &str) -> Change {
    Change::Remove(id.parse().unwrap())
}

fn path_problem(error: &Error) -> PathProblem {
    match error.detail() {
        Some(ErrorDetail::Path { problem, .. }) => *problem,
        other => panic!("expected a path problem, got {error}: {other:?}"),
    }
}

fn password_file(config: &Config, index: usize) -> Option<PathBuf> {
    config.profiles[index].login.as_ref()?.password_file.clone()
}

#[test]
fn the_first_broker_creates_the_file_and_its_directories() {
    let workspace = Workspace::new();
    let path = workspace.path("not/there/config.toml");
    let snapshot = EditSnapshot::open(&path).unwrap();
    assert!(snapshot.config().is_none() && snapshot.bytes().is_none());
    assert!(!workspace.path("not").exists(), "opening creates nothing");

    let profile = NewProfile { login: Some(login("historian", Some("hunter2"))), ..new_profile("venice") };
    let saved = snapshot.commit(&[Change::Add(profile)]).unwrap();
    assert!(saved.file_changed);
    let text = fs::read_to_string(&path).unwrap();
    let reference = text.lines().find_map(|line| line.strip_prefix("password_file = ")).unwrap();
    let (_, name) = reference.trim_matches('"').split_once("./secrets/mqtt-").unwrap();
    assert!(name.len() == 32 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')), "{name}");
    assert_eq!(
        text.replace(name, "ID"),
        "version = 1\n\n[[profiles]]\nid = \"venice\"\nurl = \"mqtts://venice.example.com:8883\"\n\
         protocol = \"5\"\nclient_id = \"observed-mqtt-venice-01234567\"\nusername = \"historian\"\n\
         password_file = \"./secrets/mqtt-ID\"\nsubscriptions = [\n    \
         { filter = \"zigbee2mqtt/#\", qos = 1 },\n    { filter = \"a, b/+\", qos = 1 },\n]\n"
    );
    let secrets = path.with_file_name("secrets");
    assert_eq!(fs::read_to_string(secrets.join(".gitignore")).unwrap(), "*\n");
    assert_eq!(fs::read_to_string(secrets.join(format!("mqtt-{name}"))).unwrap(), "hunter2");
    assert_eq!(names(path.parent().unwrap()), ["config.toml", "config.toml.lock", "secrets"]);
    let config = Config::load(&path).unwrap();
    assert!(config.profiles[0].enabled);
    assert_eq!(config.password_warnings(), Default::default(), "nobody else can read it");
}

#[test]
fn adding_a_broker_leaves_every_other_byte_as_it_was() {
    let workspace = Workspace::with(&example());
    let config = workspace.saved(&[Change::Add(new_profile("paris"))]);
    let ids: Vec<_> = config.profiles.iter().map(|profile| profile.id.as_str()).collect();
    assert_eq!(ids, ["venice", "london", "paris"]);

    let text = workspace.text();
    let start = text.find("\n[[profiles]]\nid = \"paris\"").unwrap();
    let added = text[start..].find("\n]\n").unwrap() + 3;
    assert_eq!(format!("{}{}", &text[..start], &text[start + added..]), example());
}

#[test]
fn several_changes_are_saved_together_or_not_at_all() {
    let workspace = Workspace::with(&example());
    let config = workspace.saved(&[enable("venice", false), enable("london", false), Change::Add(new_profile("paris"))]);
    let enabled: Vec<_> = config.profiles.iter().map(|profile| profile.enabled).collect();
    assert_eq!(enabled, [false, false, true]);

    let before = workspace.text();
    for (last, code) in [
        (enable("rome", true), ErrorCode::ProfileUnknown),
        (remove("rome"), ErrorCode::ProfileUnknown),
        (edit("rome", ProfileEdit::default()), ErrorCode::ProfileUnknown),
        (Change::Add(new_profile("venice")), ErrorCode::ConfigInvalid),
    ] {
        let changes = [enable("venice", true), set_login("london", "me", Some("secret")), last];
        let error = workspace.save(&changes).unwrap_err();
        assert_eq!(error.code(), code);
        assert_eq!(workspace.text(), before);
        assert!(workspace.secrets().is_empty());
    }
}

#[test]
fn changes_that_are_already_in_effect_write_nothing() {
    let workspace = Workspace::with(&example());
    let venice = Config::load(&workspace.config()).unwrap().profiles[0].clone();
    let same = ProfileEdit {
        url: Some(venice.url.clone()),
        protocol: Some(venice.protocol),
        login: LoginEdit::Set(login("historian", None)),
        subscriptions: Some(venice.subscriptions.into_iter().rev().collect()),
        ..ProfileEdit::default()
    };
    for changes in [vec![], vec![enable("venice", true)], vec![edit("venice", same)]] {
        let saved = workspace.save(&changes).unwrap();
        assert!(!saved.file_changed);
        assert_eq!(saved.obsolete.discard().unwrap(), 0);
        assert_eq!(workspace.text(), example());
    }
}

#[test]
fn a_seventeenth_broker_is_refused_by_the_rule_of_the_loader() {
    let workspace = Workspace::new();
    let add = |n: usize| Change::Add(new_profile(&format!("p{n}")));
    workspace.saved(&(0..16).map(add).collect::<Vec<_>>());
    let error = workspace.save(&[add(16)]).unwrap_err();
    let violation = Violation::OutOfRange { min: 0, max: 16 };
    // The line would be one of a file that does not exist.
    let detail = ErrorDetail::Config { field: Some("profiles".into()), line: None, column: None, violation };
    assert_eq!(error.detail(), Some(&detail));
}

#[test]
fn removing_the_last_broker_leaves_an_empty_list_that_can_be_filled_again() {
    let with_comments = "# Written by hand\nversion = 1 # one\n\n# All my brokers\n\n# The lab\n[[profiles]]\n\
        id = \"venice\"\nurl = \"mqtts://v:1\"\nprotocol = \"5\"\nclient_id = \"c\"\n\
        subscriptions = [{ filter = \"#\", qos = 0 }]\n\n# Keep a month\n[storage]\nretention_days = 30 # days\n";
    let workspace = Workspace::with(with_comments);
    assert!(workspace.saved(&[remove("venice")]).profiles.is_empty());
    let text = workspace.text();
    let list = text.find("profiles = []").unwrap();
    assert!(list < text.find("[storage]").unwrap(), "{text}");
    for comment in ["# Written by hand", "# one", "# All my brokers", "# Keep a month", "# days"] {
        assert_eq!(text.matches(comment).count(), 1, "{comment}: {text}");
    }
    assert!(!text.contains("# The lab"), "{text}");

    assert_eq!(workspace.saved(&[Change::Add(new_profile("paris"))]).profiles.len(), 1);
    let text = workspace.text();
    assert!(!text.contains("profiles = []"), "{text}");
    assert_eq!(text.matches("# Keep a month\n[storage]\nretention_days = 30 # days\n").count(), 1);
}

#[test]
fn comments_around_an_empty_list_survive_the_first_broker() {
    let workspace = Workspace::with("version = 1\n\n# My brokers\nprofiles = [] # none yet\n\n[storage]\n");
    workspace.saved(&[Change::Add(new_profile("paris"))]);
    let text = workspace.text();
    assert!(text.starts_with("version = 1\n\n# My brokers\n# none yet\n[[profiles]]\nid = \"paris\"\n"), "{text}");
    assert!(text.ends_with("]\n\n[storage]\n"), "{text}");
}

/// Brokers and subscriptions can be written as tables or as inline lists.
#[test]
fn every_way_to_write_a_list_can_be_edited() {
    let inline = "version = 1\nprofiles = [\n  # first\n  { id = \"venice\", url = \"mqtts://v:1\", protocol = \"5\", \
        client_id = \"c\", subscriptions = [{ filter = \"#\", qos = 0 }] },\n]\n";
    let tables = "version = 1\n[[profiles]]\nid = \"venice\"\nurl = \"mqtts://v:1\"\nprotocol = \"5\"\nclient_id = \"c\"\n\
        # first\n[[profiles.subscriptions]]\nfilter = \"#\"\nqos = 0\n[limits]\n";
    for contents in [inline, tables] {
        let workspace = Workspace::with(contents);
        let wanted = subscriptions(&[("a/#", Qos::AtLeastOnce), ("#", Qos::AtMostOnce)]);
        let change = ProfileEdit {
            subscriptions: Some(wanted),
            login: LoginEdit::Set(login("me", None)),
            ..ProfileEdit::default()
        };
        let config = workspace.saved(&[edit("venice", change), Change::Add(new_profile("paris"))]);
        assert_eq!(config.profiles.len(), 2);
        let venice = &config.profiles[0];
        assert_eq!(venice.login.as_ref().unwrap().username, "me");
        assert_eq!(venice.subscriptions, subscriptions(&[("#", Qos::AtMostOnce), ("a/#", Qos::AtLeastOnce)]));
        assert_eq!(workspace.text().matches("# first").count(), 1, "{}", workspace.text());
        let config = workspace.saved(&[remove("venice")]);
        assert_eq!(config.profiles[0].id.as_str(), "paris");
        assert!(workspace.saved(&[remove("paris")]).profiles.is_empty());
    }
}

#[test]
fn an_edit_of_subscriptions_touches_only_the_entries_that_differ() {
    let workspace = Workspace::with(&example().replace("\"ratgdo/#\", qos = 1 },", "\"ratgdo/#\", qos = 1 }, # doors"));
    let wanted = subscriptions(&[
        ("office/#", Qos::AtLeastOnce),
        ("homeassistant/#", Qos::AtLeastOnce),
        ("zigbee2mqtt/#", Qos::AtMostOnce),
        ("ratgdo/#", Qos::AtLeastOnce),
    ]);
    let change = ProfileEdit { subscriptions: Some(wanted), ..ProfileEdit::default() };
    workspace.saved(&[edit("venice", change)]);
    let text = workspace.text();
    for line in [
        "    { filter = \"homeassistant/#\", qos = 1 },\n",
        "    { filter = \"zigbee2mqtt/#\", qos = 0 },\n",
        "    { filter = \"ratgdo/#\", qos = 1 }",
        "\n    { filter = \"office/#\", qos = 1 }",
        "# doors",
    ] {
        assert_eq!(text.matches(line).count(), 1, "{line:?} in {text}");
    }
}

#[test]
fn a_windows_file_keeps_its_line_endings() {
    let workspace = Workspace::with(&example().replace('\n', "\r\n"));
    workspace.saved(&[enable("venice", false), Change::Add(new_profile("paris"))]);
    let text = workspace.text();
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
    assert!(text.contains("id = \"paris\"\r\n"));
}

#[test]
fn a_line_feed_in_a_value_survives_in_a_windows_file() {
    let workspace = Workspace::with(&example().replace('\n', "\r\n"));
    let literal = "a\n\"b\"\\\t\u{7f}";
    let wanted = || subscriptions(&[(literal, Qos::AtLeastOnce)]);
    let added = NewProfile {
        login: Some(login(literal, Some("hunter2"))),
        subscriptions: wanted(),
        ..new_profile("paris")
    };
    let edited = ProfileEdit {
        login: LoginEdit::Set(login(literal, Some("hunter2"))),
        subscriptions: Some(wanted()),
        ..ProfileEdit::default()
    };
    let config = workspace.saved(&[Change::Add(added), edit("venice", edited)]);
    for id in ["paris", "venice"] {
        let profile = config.profile(&id.parse().unwrap()).unwrap();
        assert_eq!(profile.login.as_ref().unwrap().username, literal, "{id}");
        assert_eq!(profile.subscriptions, wanted(), "{id}");
    }
    let text = workspace.text();
    assert_eq!(text.matches('\n').count(), text.matches("\r\n").count());
}

#[test]
fn a_new_address_withdraws_consent_and_keeps_the_login() {
    let plain = example()
        .replace("mqtts://venice.example.com:8883", "mqtt://venice.example.com:1883")
        .replace("username = \"historian\"", "username = \"historian\"\nallow_plaintext = true");
    let workspace = Workspace::with(&plain);
    let moved = |url: &str, allow_plaintext| {
        let url = Some(url.parse().unwrap());
        edit("venice", ProfileEdit { url, allow_plaintext, ..ProfileEdit::default() })
    };
    let error = workspace.save(&[moved("mqtt://10.0.0.2:1883", None)]).unwrap_err();
    let refused = Violation::PlaintextCredentials;
    assert!(matches!(error.detail(), Some(ErrorDetail::Config { violation, .. }) if *violation == refused));
    assert_eq!(workspace.text(), plain);

    // The same address, spelled differently, is no move.
    assert!(!workspace.save(&[moved("mqtt://VENICE.example.com:1883", None)]).unwrap().file_changed);

    let config = workspace.saved(&[moved("mqtt://10.0.0.2:1883", Some(true))]);
    assert!(config.profiles[0].allow_plaintext);
    assert_eq!(password_file(&config, 0), Some(workspace.path("external")));
    assert!(workspace.text().contains("plaintext_url = \"mqtt://10.0.0.2:1883\""));

    let config = workspace.saved(&[moved("mqtts://10.0.0.2:8883", Some(true))]);
    assert!(!config.profiles[0].allow_plaintext, "an encrypted address needs none");
    assert!(!workspace.text().contains("plaintext"));
}

#[test]
fn a_login_follows_the_rules_for_passwords() {
    let workspace = Workspace::with(&example());
    let external = Some(workspace.path("external"));
    let config = workspace.saved(&[set_login("venice", "historian", None), enable("venice", false)]);
    assert_eq!(password_file(&config, 0), external, "the same user keeps the password");
    let config = workspace.saved(&[set_login("venice", "other", None)]);
    assert_eq!(config.profiles[0].login.as_ref().unwrap().username, "other");
    assert_eq!(password_file(&config, 0), None, "another user never gets it");

    let config = workspace.saved(&[set_login("venice", "other", Some("first"))]);
    let first = password_file(&config, 0).unwrap();
    let saved = workspace.save(&[set_login("venice", "other", Some("second"))]).unwrap();
    assert!(first.exists(), "it stays until the change is in effect");
    assert_eq!(saved.obsolete.discard().unwrap(), 1);
    assert!(!first.exists());

    let clear = ProfileEdit { login: LoginEdit::Clear, ..ProfileEdit::default() };
    let saved = workspace.save(&[edit("venice", clear)]).unwrap();
    assert!(saved.config.profiles[0].login.is_none());
    assert_eq!(saved.obsolete.discard().unwrap(), 1);
    assert!(workspace.secrets().is_empty());
    assert_eq!(fs::read_to_string(workspace.path("external")).unwrap(), "hunter2\n", "never ours to delete");
}

#[test]
fn a_password_file_is_copied_byte_for_byte_and_decoded_once() {
    for (contents, password) in [("p\n", "p"), ("p\r\n", "p"), ("p\n\n", "p\n"), ("p", "p")] {
        let workspace = Workspace::with(&example());
        fs::write(workspace.path("typed"), contents).unwrap();
        for source in [
            Password::from_file(&workspace.path("typed")).unwrap(),
            Password::from_reader(contents.as_bytes()).unwrap(),
        ] {
            assert_eq!(source.decoded().expose(), password);
            let set = LoginEdit::Set(NewLogin { username: "me".into(), password: Some(source) });
            let config = workspace.saved(&[edit("venice", ProfileEdit { login: set, ..Default::default() })]);
            let copy = password_file(&config, 0).unwrap();
            assert_eq!(fs::read(copy).unwrap(), contents.as_bytes());
            let read = config.profiles[0].login.as_ref().unwrap().read_password().unwrap().unwrap();
            assert_eq!(read.expose(), password);
        }
    }
    for (input, violation) in [
        (&b""[..], Violation::Empty),
        (b"\r\n", Violation::Empty),
        (b"\xff", Violation::NotUtf8),
        (&[b'x'; 16 * 1024 + 1], Violation::FileTooLarge),
    ] {
        assert_eq!(Password::from_reader(input).unwrap_err(), violation);
    }
    assert!(Password::from_reader(&[b'x'; 16 * 1024][..]).is_ok());
}

#[test]
fn a_password_that_is_used_twice_is_not_deleted() {
    let workspace = Workspace::with(&example());
    let config = workspace.saved(&[set_login("venice", "me", Some("shared"))]);
    let file = password_file(&config, 0).unwrap();
    let name = file.file_name().unwrap().to_str().unwrap();
    let text = workspace.text().replace(
        "client_id = \"rb-london-history\"",
        &format!("client_id = \"rb-london-history\"\nusername = \"me\"\npassword_file = \"secrets/../secrets/{name}\""),
    );
    fs::write(workspace.config(), text).unwrap();
    let saved = workspace.save(&[remove("venice")]).unwrap();
    assert_eq!(saved.obsolete.discard().unwrap(), 0);
    let saved = workspace.save(&[remove("london")]).unwrap();

    // Named again by hand, after the change and before it was in effect.
    let used_again = example().replace("\"external\"", &format!("'{}'", file.display()));
    fs::write(workspace.config(), used_again).unwrap();
    assert_eq!(saved.obsolete.discard().unwrap(), 0);
    assert!(file.exists());
}

#[test]
fn an_unreadable_configuration_keeps_the_old_password() {
    let workspace = Workspace::with(&example());
    let config = workspace.saved(&[set_login("venice", "me", Some("old"))]);
    let saved = workspace.save(&[set_login("venice", "me", Some("new"))]).unwrap();
    fs::write(workspace.config(), "version = ").unwrap();
    assert_eq!(saved.obsolete.discard().unwrap_err().code(), ErrorCode::ConfigInvalid);
    assert!(password_file(&config, 0).unwrap().exists());
}

#[test]
fn an_invalid_file_is_never_edited() {
    for contents in ["version = 1\nversion = 1\nprofiles = []\n", "version = 1\n", "", "version = 1\nprofiles = []\nx = 1"] {
        let workspace = Workspace::with(contents);
        let error = workspace.save(&[Change::Add(new_profile("paris"))]).unwrap_err();
        assert_eq!(error.code(), ErrorCode::ConfigInvalid);
        assert_eq!(workspace.text(), contents);
    }
    let workspace = Workspace::new();
    fs::create_dir(workspace.config()).unwrap();
    assert_eq!(EditSnapshot::open(&workspace.config()).unwrap_err().code(), ErrorCode::ConfigInvalid);
}

#[test]
fn settings_whose_files_are_unusable_are_not_saved() {
    let workspace = Workspace::with(&example());
    let ca_file = Some(workspace.path("absent.pem").to_str().unwrap().to_string());
    let change = edit("venice", ProfileEdit { ca_file, ..ProfileEdit::default() });
    let error = workspace.save(&[set_login("london", "me", Some("secret")), change]).unwrap_err();
    assert!(error.message().contains("profiles[0].ca_file"), "{error}");
    assert_eq!(workspace.text(), example());
    assert!(workspace.secrets().is_empty());
}

/// A new password has no file until the change is saved, which is no reason to
/// refuse it. Everything else counts, and nothing is written.
#[test]
fn a_change_can_be_checked_before_anything_is_saved() {
    let workspace = Workspace::with(&example());
    let snapshot = EditSnapshot::open(&workspace.config()).unwrap();
    let mut paris = new_profile("paris");
    paris.login = Some(login("me", Some("secret")));
    snapshot.check(&[Change::Add(paris), set_login("london", "me", Some("secret"))]).unwrap();

    let ca_file = Some(workspace.path("absent.pem").to_str().unwrap().to_string());
    let absent = edit("venice", ProfileEdit { ca_file, ..ProfileEdit::default() });
    assert!(snapshot.check(&[absent]).unwrap_err().message().contains("profiles[0].ca_file"));
    assert_eq!(snapshot.check(&[remove("rome")]).unwrap_err().code(), ErrorCode::ProfileUnknown);
    fs::remove_file(workspace.path("external")).unwrap();
    let kept = snapshot.check(&[enable("london", false)]).unwrap_err();
    assert!(kept.message().contains("password_file"), "{kept}");
    assert_eq!((workspace.text(), workspace.secrets()), (example(), Vec::new()));
}

#[test]
fn an_edit_never_overwrites_one_it_did_not_see() {
    let stale = |change: &dyn Fn(&Workspace)| {
        let workspace = Workspace::with(&example());
        let snapshot = EditSnapshot::open(&workspace.config()).unwrap();
        change(&workspace);
        let after = fs::read(workspace.config()).ok();
        let error = snapshot.commit(&[set_login("venice", "me", Some("secret"))]).unwrap_err();
        assert_eq!(error.code(), ErrorCode::ConfigStaleEdit);
        assert!(!error.retryable());
        assert_eq!(fs::read(workspace.config()).ok(), after);
        assert!(workspace.secrets().is_empty());
    };
    stale(&|workspace| drop(workspace.saved(&[enable("london", false)])));
    stale(&|workspace| fs::write(workspace.config(), example() + "# note\n").unwrap());
    stale(&|workspace| fs::remove_file(workspace.config()).unwrap());
    // The same bytes in another file.
    stale(&|workspace| {
        fs::write(workspace.path("other"), example()).unwrap();
        fs::rename(workspace.path("other"), workspace.config()).unwrap();
    });

    let workspace = Workspace::new();
    let snapshots = [(); 2].map(|()| EditSnapshot::open(&workspace.config()).unwrap());
    let [first, second] = snapshots.map(|snapshot| snapshot.commit(&[Change::Add(new_profile("venice"))]));
    assert!(first.is_ok());
    assert_eq!(second.unwrap_err().code(), ErrorCode::ConfigStaleEdit, "it expected no file");
}

#[test]
fn writers_under_the_lock_take_turns_and_lose_nothing() {
    let workspace = Workspace::with(&example());
    let path = workspace.config();
    // Whoever read before another one saved would be stale, or undo the other.
    let writers = ["a", "b", "c", "d"].map(|id| {
        let path = path.clone();
        std::thread::spawn(move || {
            let mut locked = LockedConfig::read(&path)?;
            locked.commit(&[Change::Add(new_profile(id))])?;
            // The same lock serves several saves.
            locked.commit(&[enable(id, false)])
        })
    });
    for writer in writers {
        assert!(writer.join().unwrap().unwrap().file_changed);
    }
    let config = Config::load(&path).unwrap();
    let disabled = config.profiles.iter().filter(|profile| !profile.enabled).count();
    assert_eq!((config.profiles.len(), disabled), (6, 4));
}

#[test]
fn reading_under_the_lock_needs_a_file() {
    let workspace = Workspace::new();
    let error = LockedConfig::read(&workspace.config()).unwrap_err();
    assert_eq!(error.code(), ErrorCode::ConfigInvalid);
    assert!(names(workspace.0.path()).is_empty());
}

#[test]
fn a_file_with_a_second_name_is_refused() {
    let workspace = Workspace::with(&example());
    fs::hard_link(workspace.config(), workspace.path("second")).unwrap();
    let error = EditSnapshot::open(&workspace.config()).unwrap_err();
    assert_eq!((error.code(), path_problem(&error)), (ErrorCode::PathUnsafe, PathProblem::HardLink));
}

#[test]
fn a_read_only_file_is_read_but_not_edited() {
    let workspace = Workspace::with(&example());
    let writable = fs::metadata(workspace.config()).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    fs::set_permissions(workspace.config(), read_only).unwrap();
    let error = EditSnapshot::open(&workspace.config()).unwrap_err();
    assert_eq!(path_problem(&error), PathProblem::ReadOnly);
    assert!(error.message().contains("on the host"), "{error}");
    let mut locked = LockedConfig::read(&workspace.config()).unwrap();
    assert_eq!(locked.snapshot().config().unwrap().profiles.len(), 2);
    assert_eq!(path_problem(&locked.commit(&[enable("venice", false)]).unwrap_err()), PathProblem::ReadOnly);
    // Windows cannot delete a read-only file.
    fs::set_permissions(workspace.config(), writable).unwrap();
}

#[test]
fn a_directory_of_passwords_that_is_not_ignored_is_refused() {
    let workspace = Workspace::with(&example());
    let saved = workspace.saved(&[set_login("venice", "me", Some("one"))]);
    let ignore = workspace.path("secrets/.gitignore");
    fs::write(&ignore, "*.bak\n").unwrap();
    let error = workspace.save(&[set_login("venice", "me", Some("two"))]).unwrap_err();
    assert_eq!(path_problem(&error), PathProblem::NotIgnored);
    assert_eq!(Config::load(&workspace.config()).unwrap(), saved);
    assert_eq!(workspace.secrets().len(), 1);

    // Interrupted while it was made.
    fs::write(&ignore, "").unwrap();
    workspace.saved(&[set_login("venice", "me", Some("two"))]);
    assert_eq!(fs::read_to_string(&ignore).unwrap(), "*\n");
    fs::write(&ignore, "# mine\r\n*\r\n").unwrap();
    workspace.saved(&[set_login("venice", "me", Some("three"))]);
    assert_eq!(fs::read_to_string(&ignore).unwrap(), "# mine\r\n*\r\n");
}

#[test]
fn no_password_reaches_the_configuration_a_message_or_debug_text() {
    const MARKER: &str = "Swordfish-Marker";
    let workspace = Workspace::with(&example());
    let changes = [set_login("venice", "me", Some(MARKER))];
    let saved = workspace.save(&changes).unwrap();
    let password = Password::from_text(MARKER).unwrap();
    let shown = format!("{changes:?} {saved:?} {password:?} {:?} {}", password.decoded(), workspace.text());
    assert!(!shown.contains(MARKER), "{shown}");
    fs::write(workspace.path("secrets/.gitignore"), "x").unwrap();
    let error = workspace.save(&changes).unwrap_err();
    assert!(!format!("{error} {error:?}").contains(MARKER));
}

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _, symlink};

    use super::*;

    fn mode(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().mode() & 0o7777
    }

    fn chmod(path: &Path, mode: u32) {
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).unwrap();
    }

    fn refused(workspace: &Workspace, change: Change) -> PathProblem {
        let before = fs::read(workspace.config()).ok();
        let error = workspace.save(&[change]).unwrap_err();
        assert_eq!(fs::read(workspace.config()).ok(), before);
        path_problem(&error)
    }

    #[test]
    fn everything_that_is_created_admits_this_user_only() {
        let workspace = Workspace::new();
        let path = workspace.path("new/config.toml");
        let profile = NewProfile { login: Some(login("me", Some("secret"))), ..new_profile("venice") };
        EditSnapshot::open(&path).unwrap().commit(&[Change::Add(profile)]).unwrap();
        let secrets = workspace.path("new/secrets");
        for directory in [&workspace.path("new"), &secrets] {
            assert_eq!(mode(directory), 0o700, "{directory:?}");
        }
        let files = names(&secrets).into_iter().map(|name| secrets.join(name));
        for file in files.chain([path.clone(), workspace.path("new/config.toml.lock")]) {
            assert_eq!(mode(&file), 0o600, "{file:?}");
        }
    }

    #[test]
    fn a_symlink_stays_and_its_target_is_edited() {
        let workspace = Workspace::with("");
        fs::remove_file(workspace.config()).unwrap();
        fs::create_dir(workspace.path("dotfiles")).unwrap();
        let target = workspace.path("dotfiles/mqtt.toml");
        fs::write(&target, example()).unwrap();
        symlink("dotfiles/mqtt.toml", workspace.path("hop")).unwrap();
        symlink("hop", workspace.config()).unwrap();

        let snapshot = EditSnapshot::open(&workspace.config()).unwrap();
        assert_eq!(snapshot.target(), fs::canonicalize(&target).unwrap());
        assert_eq!(snapshot.base(), fs::canonicalize(workspace.0.path()).unwrap());
        snapshot.commit(&[set_login("venice", "me", Some("secret"))]).unwrap();
        assert_eq!(fs::read_link(workspace.config()).unwrap(), Path::new("hop"));
        assert!(fs::symlink_metadata(&target).unwrap().is_file());
        // The password is beside the link, where the reference points.
        assert_eq!(workspace.secrets().len(), 1);
        assert!(!workspace.path("dotfiles/secrets").exists());
        assert!(workspace.path("dotfiles/mqtt.toml.lock").exists(), "both names share one lock");

        // An edit through one name makes one through the other stale.
        let snapshot = EditSnapshot::open(&workspace.config()).unwrap();
        let fixed = fs::read_to_string(&target).unwrap().replace("./secrets", "../secrets");
        fs::write(&target, fixed.replace("batch_ms = 50", "batch_ms = 51")).unwrap();
        assert_eq!(snapshot.commit(&[enable("venice", false)]).unwrap_err().code(), ErrorCode::ConfigStaleEdit);

        let snapshot = EditSnapshot::open(&workspace.path("dotfiles/mqtt.toml"));
        assert!(snapshot.is_ok());
        let before = EditSnapshot::open(&workspace.config());
        // The link now leads to an identical copy.
        fs::copy(&target, workspace.path("copy.toml")).unwrap();
        fs::remove_file(workspace.path("hop")).unwrap();
        symlink("copy.toml", workspace.path("hop")).unwrap();
        assert_eq!(before.unwrap().commit(&[]).unwrap_err().code(), ErrorCode::ConfigStaleEdit);
    }

    #[test]
    fn a_dangling_link_is_refused_and_not_filled() {
        let workspace = Workspace::new();
        symlink("absent.toml", workspace.config()).unwrap();
        assert_eq!(refused(&workspace, Change::Add(new_profile("paris"))), PathProblem::Dangling);
        assert_eq!(names(workspace.0.path()), ["config.toml"]);
        fs::remove_file(workspace.config()).unwrap();
        symlink("config.toml", workspace.config()).unwrap();
        assert_eq!(refused(&workspace, Change::Add(new_profile("paris"))), PathProblem::Unusable);
    }

    #[test]
    fn a_place_where_others_can_write_is_refused() {
        let change = || set_login("venice", "me", Some("secret"));
        let workspace = Workspace::with(&example());
        chmod(&workspace.config(), 0o666);
        assert_eq!(refused(&workspace, change()), PathProblem::Shared);
        chmod(&workspace.config(), 0o644);

        chmod(workspace.0.path(), 0o777);
        assert_eq!(refused(&workspace, change()), PathProblem::Shared);
        // In a directory like `/tmp` nobody can rename the files of others.
        chmod(workspace.0.path(), 0o1777);
        workspace.saved(&[change()]);
        chmod(workspace.0.path(), 0o700);

        chmod(&workspace.path("secrets"), 0o750);
        assert_eq!(refused(&workspace, change()), PathProblem::Shared);
        assert_eq!(workspace.secrets().len(), 1);
    }

    #[test]
    fn a_link_in_place_of_the_password_directory_is_refused() {
        let workspace = Workspace::with(&example());
        fs::create_dir(workspace.path("elsewhere")).unwrap();
        chmod(&workspace.path("elsewhere"), 0o700);
        symlink("elsewhere", workspace.path("secrets")).unwrap();
        assert_eq!(refused(&workspace, set_login("venice", "me", Some("secret"))), PathProblem::Symlink);
        assert!(names(&workspace.path("elsewhere")).is_empty());

        fs::remove_file(workspace.path("secrets")).unwrap();
        fs::write(workspace.path("secrets"), "").unwrap();
        assert_eq!(refused(&workspace, set_login("venice", "me", Some("secret"))), PathProblem::NotDirectory);
    }

    #[test]
    fn a_link_in_place_of_a_password_or_the_lock_is_not_followed() {
        let workspace = Workspace::with(&example());
        let config = workspace.saved(&[set_login("venice", "me", Some("old"))]);
        let saved = workspace.save(&[set_login("venice", "me", Some("new"))]).unwrap();
        let old = password_file(&config, 0).unwrap();
        fs::remove_file(&old).unwrap();
        symlink(workspace.path("external"), &old).unwrap();
        assert_eq!(saved.obsolete.discard().unwrap(), 0);
        assert!(old.is_symlink() && workspace.path("external").exists());

        let lock = workspace.path("config.toml.lock");
        fs::remove_file(&lock).unwrap();
        symlink(workspace.path("external"), &lock).unwrap();
        assert_eq!(refused(&workspace, enable("venice", false)), PathProblem::Unusable);
    }

    #[test]
    fn a_directory_that_cannot_be_written_is_read_without_a_lock() {
        if fs::metadata("/proc/self").is_ok_and(|found| found.uid() == 0) {
            return; // Nothing is read-only for root.
        }
        let workspace = Workspace::with(&example());
        chmod(workspace.0.path(), 0o500);
        let error = EditSnapshot::open(&workspace.config()).unwrap_err();
        let locked = LockedConfig::read(&workspace.config());
        let files = names(workspace.0.path());
        chmod(workspace.0.path(), 0o700);
        assert_eq!(path_problem(&error), PathProblem::ReadOnly);
        assert_eq!(locked.unwrap().snapshot().config().unwrap().profiles.len(), 2);
        assert_eq!(files, ["config.toml", "external"]);
    }
}

#[cfg(windows)]
mod windows {
    use std::process::Command;

    use sniff::os::{StableUserId, current_user_id};

    use super::*;

    fn succeeded(command: &mut Command) {
        let output = command.output().unwrap();
        assert!(output.status.success(), "{output:?}");
    }

    /// Whom the access list of `path` mentions, as `icacls` saves it: without
    /// names, which depend on the language of Windows.
    fn admitted(workspace: &Workspace, path: &Path) -> Vec<String> {
        let saved = workspace.path("access-list");
        succeeded(Command::new("icacls").arg(path).arg("/save").arg(&saved));
        let bytes = fs::read(&saved).unwrap();
        let units: Vec<u16> = bytes.chunks_exact(2).map(|pair| u16::from_le_bytes([pair[0], pair[1]])).collect();
        let text = String::from_utf16(&units).unwrap();
        let (_, list) = text.split_once("D:").expect("an access list");
        let mut users: Vec<String> = list
            .split('(')
            .skip(1)
            .map(|entry| entry.split(')').next().unwrap().rsplit(';').next().unwrap().to_string())
            .collect();
        users.sort();
        users.dedup();
        users
    }

    fn refused(workspace: &Workspace) -> PathProblem {
        let before = workspace.text();
        let error = workspace.save(&[set_login("venice", "me", Some("secret"))]).unwrap_err();
        assert_eq!(workspace.text(), before);
        path_problem(&error)
    }

    #[test]
    fn everything_that_is_created_admits_this_user_only() {
        let Ok(StableUserId::WindowsSid(user)) = current_user_id() else { panic!("no user") };
        // Windows abbreviates the built-in administrator account.
        let user = if user.ends_with("-500") { "LA".to_string() } else { user };
        let workspace = Workspace::new();
        let path = workspace.path("new/config.toml");
        let profile = NewProfile { login: Some(login("me", Some("secret"))), ..new_profile("venice") };
        EditSnapshot::open(&path).unwrap().commit(&[Change::Add(profile)]).unwrap();
        let secrets = workspace.path("new/secrets");
        let files = names(&secrets);
        assert_eq!(files.len(), 2, "{files:?}");
        let created = files.into_iter().map(|name| secrets.join(name));
        let others = ["new", "new/secrets", "new/config.toml", "new/config.toml.lock"].map(|name| workspace.path(name));
        for path in created.chain(others) {
            assert_eq!(admitted(&workspace, &path), [user.as_str()], "{path:?}");
        }
    }

    #[test]
    fn a_password_directory_that_others_can_use_is_refused() {
        let workspace = Workspace::with(&example());
        workspace.saved(&[set_login("venice", "me", Some("old"))]);
        // "Everyone" has the same SID on every machine and in every language.
        succeeded(Command::new("icacls").arg(workspace.path("secrets")).args(["/grant", "*S-1-1-0:(RX)"]));
        assert_eq!(refused(&workspace), PathProblem::Shared);
        assert_eq!(workspace.secrets().len(), 1);
    }

    #[test]
    fn a_junction_in_place_of_the_password_directory_is_refused() {
        let workspace = Workspace::with(&example());
        fs::create_dir(workspace.path("elsewhere")).unwrap();
        let (link, target) = (workspace.path("secrets"), workspace.path("elsewhere"));
        succeeded(Command::new("cmd").args(["/C", "mklink", "/J"]).arg(link).arg(target));
        assert_eq!(refused(&workspace), PathProblem::Symlink);
        assert!(names(&workspace.path("elsewhere")).is_empty());
    }
}
