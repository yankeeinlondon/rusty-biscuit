//! The configuration loader, through `Config::load` on real files.
//!
//! Every refusal is one edit of the shipped example, which `the_example_…`
//! proves valid. The default outcome of a bad value is a located error; only
//! the exceptions have their own tests.

use std::fs;
use std::path::PathBuf;

use mqtt::error::Location;
use mqtt::profile::{Protocol, Qos};
use mqtt::{Config, ConfigError, Error, ErrorCode, ErrorDetail, Violation};
use tempfile::TempDir;

const EXAMPLE: &str = include_str!("../../../deploy/config.example.toml");

struct Workspace(TempDir);

impl Workspace {
    fn new() -> Self {
        Self(tempfile::tempdir().expect("temp dir"))
    }

    fn write(&self, name: &str, contents: impl AsRef<[u8]>) -> PathBuf {
        let path = self.0.path().join(name);
        fs::write(&path, contents).expect("write fixture");
        path
    }

    fn load(&self, contents: impl AsRef<[u8]>) -> Result<Config, ConfigError> {
        let path = self.write("config.toml", contents);
        let result = Config::load(&path);
        let entries = fs::read_dir(self.0.path()).expect("list temp dir").count();
        assert_eq!(entries, 1, "loading a configuration must create nothing");
        result
    }
}

/// The example with one exact, single occurrence replaced.
fn edited(from: &str, to: &str) -> String {
    assert!(EXAMPLE.contains(from), "the example no longer contains {from:?}");
    EXAMPLE.replacen(from, to, 1)
}

/// The rejected field, its line, and the rule.
fn refused(contents: &str) -> (String, usize, Violation) {
    let error = Workspace::new().load(contents).expect_err(contents);
    assert_eq!(error.code(), ErrorCode::ConfigInvalid);
    let location = error.location().unwrap_or_else(|| panic!("no location: {error}"));
    (error.field().unwrap_or_default().to_string(), location.line, error.violation().clone())
}

fn line_of(contents: &str, needle: &str) -> usize {
    contents.lines().position(|line| line.contains(needle)).expect(needle) + 1
}

/// Replace `from` with `to` and expect a refusal of `field` on the line that
/// now holds `to`.
fn check(from: &str, to: &str, field: &str, violation: Violation) {
    let contents = edited(from, to);
    let line = line_of(&contents, to.lines().last().unwrap());
    assert_eq!(refused(&contents), (field.to_string(), line, violation), "{from:?} -> {to:?}");
}

#[test]
fn the_example_loads_with_the_documented_values() {
    let workspace = Workspace::new();
    let config = workspace.load(EXAMPLE).unwrap();
    let defaults = workspace.load(without_tables(&["storage", "limits", "control"])).unwrap();
    assert_eq!((config.storage, config.limits), (defaults.storage, defaults.limits));
    assert_eq!(config.storage.max_payload_bytes, 10_737_418_240);
    assert_eq!(config.limits.queue_bytes, 33_554_432);

    let [venice, london] = &config.profiles[..] else { panic!("expected two profiles") };
    assert_eq!(venice.url.to_string(), "mqtts://venice.example.com:8883");
    assert_eq!((venice.protocol, london.protocol), (Protocol::V311, Protocol::V5));
    let filters: Vec<_> = venice.subscriptions.iter().map(|s| (s.filter.as_str(), s.qos)).collect();
    let qos = Qos::AtLeastOnce;
    assert_eq!(filters, [("homeassistant/#", qos), ("zigbee2mqtt/#", qos), ("ratgdo/#", qos)]);
    assert_eq!(config.profile(&london.id), Some(london));
}

/// The example without the named tables.
fn without_tables(names: &[&str]) -> String {
    let mut kept = String::new();
    let mut skipping = false;
    for line in EXAMPLE.lines() {
        if line.starts_with('[') {
            skipping = names.iter().any(|name| line == format!("[{name}]"));
        }
        if !skipping {
            kept.push_str(line);
            kept.push('\n');
        }
    }
    kept
}

#[test]
fn relative_paths_resolve_beside_the_configuration() {
    let workspace = Workspace::new();
    let contents = edited("\"/data\"", "\"./data\"")
        .replace("\"/run/mqtt\"", "\"run\"")
        .replace("\"/run/secrets/venice\"", "\"../venice\"");
    let config = workspace.load(contents).unwrap();
    let base = workspace.0.path();
    assert_eq!(config.data_dir, base.join("./data"));
    assert_eq!(config.runtime_dir, base.join("run"));
    let login = config.profiles[0].login.as_ref().unwrap();
    assert_eq!(login.password_file, Some(base.join("../venice")));
}

/// Field shapes, walked once through the bounded-integer validator.
#[test]
fn a_number_must_be_an_integer_within_its_range() {
    let range = Violation::OutOfRange { min: 1, max: 3650 };
    for (value, violation) in [
        ("0", range.clone()),
        ("-1", range.clone()),
        ("3651", range),
        ("30.0", Violation::WrongType),
        ("\"30\"", Violation::WrongType),
        ("[30]", Violation::WrongType),
        ("true", Violation::WrongType),
    ] {
        let to = format!("retention_days = {value}");
        check("retention_days = 30", &to, "storage.retention_days", violation);
    }
    // Too large for TOML's own integers, so the parser refuses it.
    let overflow = edited("retention_days = 30", "retention_days = 99999999999999999999");
    let field = "storage.retention_days".to_string();
    assert_eq!(refused(&overflow), (field, line_of(&overflow, "retention_days"), Violation::WrongType));
}

#[test]
fn every_bounded_number_is_wired_to_its_own_range() {
    let (mib, tib) = (1_048_576, 1_099_511_627_776);
    for (from, key, table, min, max) in [
        ("max_payload_bytes = 10737418240", "max_payload_bytes", "storage", mib, tib),
        ("min_free_bytes = 536870912", "min_free_bytes", "storage", mib, tib),
        ("batch_messages = 100", "batch_messages", "storage", 1, 500),
        ("batch_ms = 50", "batch_ms", "storage", 1, 1000),
        ("message_bytes = 1048576", "message_bytes", "limits", 1, 4 * mib),
        ("queue_messages = 2048", "queue_messages", "limits", 1, 8192),
        ("queue_bytes = 33554432", "queue_bytes", "limits", mib, 128 * mib),
    ] {
        let field = format!("{table}.{key}");
        for outside in [min - 1, max + 1] {
            let to = format!("{key} = {outside}");
            check(from, &to, &field, Violation::OutOfRange { min, max });
        }
        // The upper bound itself is inside, so the edit above is load-bearing.
        let accepted = edited(from, &format!("{key} = {max}")).replace("queue_bytes = 33554432", "queue_bytes = 134217728");
        assert!(Workspace::new().load(accepted).is_ok(), "{field} = {max}");
    }
}

#[test]
fn a_budget_must_hold_one_maximum_message() {
    // 1 MiB of payload, 65,535 bytes of topic, and 32 KiB of properties.
    let smallest = 1_048_576 + 65_535 + 32_768;
    let accepted = edited("queue_bytes = 33554432", &format!("queue_bytes = {smallest}"));
    assert!(Workspace::new().load(accepted).is_ok());
    let to = format!("queue_bytes = {}", smallest - 1);
    check("queue_bytes = 33554432", &to, "limits.queue_bytes", Violation::BudgetTooSmall);

    let contents = edited("message_bytes = 1048576", "message_bytes = 2097152")
        .replace("max_payload_bytes = 10737418240", "max_payload_bytes = 1048576");
    let line = line_of(&contents, "max_payload_bytes");
    let field = "storage.max_payload_bytes".to_string();
    assert_eq!(refused(&contents), (field, line, Violation::BudgetTooSmall));
}

#[test]
fn a_required_key_must_be_present_and_not_empty() {
    for (from, field) in [
        ("version = 1\n", "version"),
        ("data_dir = \"/data\"\n", "data_dir"),
        ("runtime_dir = \"/run/mqtt\"\n", "runtime_dir"),
        ("id = \"venice\"\n", "profiles[0].id"),
        ("url = \"mqtts://venice.example.com:8883\"\n", "profiles[0].url"),
        ("protocol = \"3.1.1\"\n", "profiles[0].protocol"),
        ("client_id = \"rb-venice-history\"\n", "profiles[0].client_id"),
        ("subscriptions = [{ filter = \"zigbee2mqtt/#\", qos = 1 }]\n", "profiles[1].subscriptions"),
        ("filter = \"zigbee2mqtt/#\", qos = 1 }]", "profiles[1].subscriptions[0].filter"),
        (", qos = 1 }]", "profiles[1].subscriptions[0].qos"),
        ("enabled = false\n", "control.enabled"),
    ] {
        let to = match from {
            "filter = \"zigbee2mqtt/#\", qos = 1 }]" => "qos = 1 }]",
            ", qos = 1 }]" => " }]",
            _ => "",
        };
        let (actual, _, violation) = refused(&edited(from, to));
        assert_eq!((actual.as_str(), violation), (field, Violation::MissingField));
    }
    for (from, to, field, violation) in [
        ("data_dir = \"/data\"", "data_dir = \"\"", "data_dir", Violation::Empty),
        ("username = \"historian\"", "username = \"\"", "profiles[0].username", Violation::Empty),
        ("password_file = \"/run/secrets/venice\"", "password_file = \"\"", "profiles[0].password_file", Violation::Empty),
        ("client_id = \"rb-venice-history\"", "client_id = \"\"", "profiles[0].client_id", Violation::ClientId),
        ("url = \"mqtts://venice.example.com:8883\"", "url = \"\"", "profiles[0].url", Violation::UrlSyntax),
    ] {
        check(from, to, field, violation);
    }
}

#[test]
fn each_text_key_is_wired_to_its_validator() {
    for (from, to, field, violation) in [
        ("version = 1", "version = 2", "version", Violation::UnsupportedVersion),
        ("runtime_dir = \"/run/mqtt\"", "runtime_dir = \"/run/../data/.\"", "runtime_dir", Violation::SameDirectory),
        ("data_dir = \"/data\"", "data_dir = \"/da\\u0000ta\"", "data_dir", Violation::NulCharacter),
        ("id = \"venice\"", "id = \"Venice\"", "profiles[0].id", Violation::ProfileId),
        ("url = \"mqtts://venice.example.com:8883\"", "url = \"mqtts://venice.example.com\"", "profiles[0].url", Violation::UrlPort),
        ("protocol = \"3.1.1\"", "protocol = \"4\"", "profiles[0].protocol", Violation::UnknownVariant),
        ("protocol = \"3.1.1\"", "protocol = 5", "profiles[0].protocol", Violation::WrongType),
        ("id = \"london\"", "id = \"venice\" # again", "profiles[1].id", Violation::DuplicateValue),
        ("client_id = \"rb-london-history\"", "client_id = \"rb-venice-history\" # again", "profiles[1].client_id", Violation::DuplicateValue),
        ("{ filter = \"ratgdo/#\", qos = 1 }", "{ filter = \"zigbee2mqtt/#\", qos = 0 }", "profiles[0].subscriptions[2].filter", Violation::DuplicateValue),
        ("{ filter = \"ratgdo/#\", qos = 1 }", "{ filter = \"ratgdo/#/x\", qos = 1 }", "profiles[0].subscriptions[2].filter", Violation::FilterMultiLevel),
        ("{ filter = \"ratgdo/#\", qos = 1 }", "{ filter = \"ratgdo/#\", qos = 2 }", "profiles[0].subscriptions[2].qos", Violation::OutOfRange { min: 0, max: 1 }),
        // One wrong element, and a list where every element is wrong.
        ("{ filter = \"ratgdo/#\", qos = 1 }", "\"ratgdo/#\"", "profiles[0].subscriptions[2]", Violation::WrongType),
        ("subscriptions = [{ filter = \"zigbee2mqtt/#\", qos = 1 }]", "subscriptions = [1]", "profiles[1].subscriptions[0]", Violation::WrongType),
        ("subscriptions = [{ filter = \"zigbee2mqtt/#\", qos = 1 }]", "subscriptions = \"zigbee2mqtt/#\"", "profiles[1].subscriptions", Violation::WrongType),
        ("subscriptions = [{ filter = \"zigbee2mqtt/#\", qos = 1 }]", "subscriptions = []", "profiles[1].subscriptions", Violation::OutOfRange { min: 1, max: 128 }),
    ] {
        check(from, to, field, violation);
    }
}

#[test]
fn an_unknown_key_is_refused_at_every_level() {
    for (from, key, field) in [
        ("version = 1", "retention = 1", "retention"),
        ("retention_days = 30", "days = 1", "storage.days"),
        ("queue_messages = 2048", "burst = 1", "limits.burst"),
        ("id = \"venice\"", "insecure = true", "profiles[0].insecure"),
        ("enabled = false", "allow = true", "control.allow"),
    ] {
        check(from, &format!("{from}\n{key}"), field, Violation::UnknownField);
    }
    check(
        "{ filter = \"ratgdo/#\", qos = 1 }",
        "{ filter = \"ratgdo/#\", qos = 1, retain = true }",
        "profiles[0].subscriptions[2].retain",
        Violation::UnknownField,
    );
}

#[test]
fn between_one_and_sixteen_profiles_are_allowed() {
    let head = EXAMPLE.split("[[profiles]]").next().unwrap();
    let profiles = |count: usize| {
        let profile = |n: usize| {
            format!(
                "[[profiles]]\nid = \"p{n}\"\nurl = \"mqtt://broker:1883\"\nprotocol = \"5\"\n\
                 client_id = \"c{n}\"\nsubscriptions = [{{ filter = \"#\", qos = 0 }}]\n"
            )
        };
        head.to_string() + &(0..count).map(profile).collect::<String>()
    };
    assert_eq!(Workspace::new().load(profiles(16)).unwrap().profiles.len(), 16);
    let violation = Violation::OutOfRange { min: 1, max: 16 };
    let (field, _, actual) = refused(&profiles(17));
    assert_eq!((field.as_str(), &actual), ("profiles", &violation));
    let (field, _, actual) = refused(&head.replacen("version = 1", "version = 1\nprofiles = []", 1));
    assert_eq!((field.as_str(), &actual), ("profiles", &violation));
    let (field, _, actual) = refused(head);
    assert_eq!((field.as_str(), actual), ("profiles", Violation::MissingField));
}

#[test]
fn credentials_need_encryption_or_explicit_consent() {
    let url = "url = \"mqtts://venice.example.com:8883\"";
    let plain = "url = \"mqtt://venice.example.com:1883\"";
    let contents = edited(url, plain);
    let line = line_of(&contents, "username");
    let field = "profiles[0].username".to_string();
    assert_eq!(refused(&contents), (field.clone(), line, Violation::PlaintextCredentials));
    let denied = edited(url, &format!("{plain}\nallow_plaintext = false"));
    assert_eq!(refused(&denied), (field, line + 1, Violation::PlaintextCredentials));
    let allowed = edited(url, &format!("{plain}\nallow_plaintext = true"));
    assert!(Workspace::new().load(allowed).is_ok());

    let password = "password_file = \"/run/secrets/venice\"";
    let (field, _, violation) = refused(&edited("username = \"historian\"\n", ""));
    assert_eq!((field.as_str(), violation), ("profiles[0].password_file", Violation::NeedsUsername));
    assert!(Workspace::new().load(edited(password, "")).is_ok(), "a username alone is allowed");
}

#[test]
fn tls_files_need_a_tls_url_and_a_complete_pair() {
    let id = "id = \"venice\"";
    let both = format!("{id}\ncert_file = \"c.pem\"\nkey_file = \"k.pem\"\nca_file = \"ca.pem\"");
    let config = Workspace::new().load(edited(id, &both)).unwrap();
    assert!(config.profiles[0].tls.client.is_some() && config.profiles[0].tls.ca.is_some());

    for key in ["cert_file", "key_file"] {
        let to = format!("{id}\n{key} = \"x.pem\"");
        check(id, &to, &format!("profiles[0].{key}"), Violation::ClientCertificatePair);
    }
    for key in ["ca_file", "cert_file", "key_file"] {
        let contents = edited(id, &format!("{id}\n{key} = \"x.pem\"\nallow_plaintext = true"))
            .replace("mqtts://venice.example.com:8883", "ws://venice.example.com:80");
        let line = line_of(&contents, key);
        assert_eq!(refused(&contents), (format!("profiles[0].{key}"), line, Violation::NeedsTls));
    }
}

#[test]
fn control_fails_closed_until_it_exists() {
    check("enabled = false", "enabled = true", "control.enabled", Violation::ControlUnavailable);
    check("enabled = false", "enabled = \"false\"", "control.enabled", Violation::WrongType);
    let (field, _, violation) = refused(&edited("enabled = false", "enabled = false\n[[control.grants]]\nprincipal = \"lab\""));
    assert_eq!((field.as_str(), violation), ("control.grants", Violation::ControlUnavailable));
}

/// Document shapes, once for the TOML loader.
#[test]
fn a_malformed_document_is_refused_at_its_location() {
    check("version = 1", "version = 1\nversion = 1 # twice", "version", Violation::DuplicateKey);
    for (from, to) in [
        ("version = 1", "version ="),
        ("version = 1", "version = null"),
        ("version = 1", "version = 1 garbage"),
        ("data_dir = \"/data\"", "data_dir = \"/data"),
    ] {
        check(from, to, "", Violation::Syntax);
    }

    let mut bytes = b"version = 1\n# \xc3\xa9".to_vec();
    bytes.push(0xff);
    let error = Workspace::new().load(bytes).unwrap_err();
    assert_eq!(error.violation(), &Violation::NotUtf8);
    assert_eq!(error.location(), Some(Location { line: 2, column: 4 }));
}

#[test]
fn an_unusable_file_is_refused_without_a_location() {
    let workspace = Workspace::new();
    let load = |path: PathBuf| Config::load(&path).unwrap_err().violation().clone();
    assert_eq!(load(workspace.0.path().join("absent.toml")), Violation::NotFound);
    assert_eq!(load(workspace.0.path().to_path_buf()), Violation::NotRegularFile);

    let padded = |length: usize| format!("{EXAMPLE}{}", "#".repeat(length - EXAMPLE.len()));
    assert!(workspace.load(padded(1024 * 1024)).is_ok());
    assert_eq!(workspace.load(padded(1024 * 1024 + 1)).unwrap_err().violation(), &Violation::FileTooLarge);
}

#[test]
fn no_error_or_debug_text_repeats_a_sensitive_value() {
    for (from, to) in [
        ("username = \"historian\"", "username = \"historian\"\npassword = \"hunter2\""),
        ("username = \"historian\"", "username = [\"hunter2\"]"),
        ("url = \"mqtts://venice.example.com:8883\"", "url = \"mqtts://me:hunter2@venice.example.com:8883\""),
        ("protocol = \"3.1.1\"", "protocol = \"hunter2\""),
        ("retention_days = 30", "retention_days = \"hunter2\""),
        ("password_file = \"/run/secrets/venice\"", "password_file = \"hunter2"),
    ] {
        let error = Workspace::new().load(edited(from, to)).unwrap_err();
        let shown = format!("{error} {error:?} {:?}", Error::from(error.clone()));
        assert!(!shown.contains("hunter2"), "{shown}");
    }
    let shown = format!("{:?}", Workspace::new().load(EXAMPLE).unwrap());
    assert!(shown.contains("venice.example.com"));
    assert!(!shown.contains("historian") && !shown.contains("secrets"), "{shown}");
}

#[test]
fn a_config_error_keeps_its_location_in_the_shared_error() {
    let error = Workspace::new().load(edited("batch_ms = 50", "batch_ms = 0")).unwrap_err();
    let line = line_of(EXAMPLE, "batch_ms") as u64;
    let shared = Error::from(error);
    assert_eq!(shared.code(), ErrorCode::ConfigInvalid);
    assert_eq!(
        shared.detail(),
        Some(&ErrorDetail::Config {
            field: Some("storage.batch_ms".into()),
            line: Some(line),
            column: Some(12),
            violation: Violation::OutOfRange { min: 1, max: 1000 },
        })
    );
}

/// A workspace whose Venice profile uses all four credential files.
fn with_credentials() -> (Workspace, PathBuf) {
    let workspace = Workspace::new();
    for file in ["private-ca", "private-cert", "private-key", "private-login"] {
        workspace.write(file, "contents\n");
    }
    let one_profile = EXAMPLE.split("[[profiles]]\nid = \"london\"").next().unwrap();
    let contents = one_profile
        .replace("\"/run/secrets/venice\"", "\"private-login\"")
        .replace("id = \"venice\"", "id = \"venice\"\nca_file = \"private-ca\"\ncert_file = \"private-cert\"\nkey_file = \"private-key\"");
    let path = workspace.write("config.toml", contents);
    (workspace, path)
}

#[test]
fn check_files_names_the_key_whose_file_is_unusable() {
    let (workspace, path) = with_credentials();
    let config = Config::load(&path).unwrap();
    assert_eq!(config.check_files(), Ok(()));

    for (file, field) in [
        ("private-login", "password_file"),
        ("private-ca", "ca_file"),
        ("private-cert", "cert_file"),
        ("private-key", "key_file"),
    ] {
        let refused = || {
            let error = config.check_files().unwrap_err();
            assert_eq!(error.field(), Some(format!("profiles[0].{field}").as_str()));
            assert!(!error.to_string().contains(file), "the credential path leaked: {error}");
            error.violation().clone()
        };
        workspace.write(file, "");
        assert_eq!(refused(), Violation::Empty);
        fs::remove_file(workspace.0.path().join(file)).unwrap();
        assert_eq!(refused(), Violation::NotFound);
        workspace.write(file, "contents\n");
    }
}

#[test]
fn a_password_loses_one_line_ending_and_nothing_else() {
    let (workspace, path) = with_credentials();
    let config = Config::load(&path).unwrap();
    let login = config.profiles[0].login.as_ref().unwrap();
    let read = |contents: &[u8]| {
        workspace.write("private-login", contents);
        login.read_password().map(|password| password.unwrap().expose().to_string())
    };
    for (contents, password) in [
        ("secret", "secret"),
        ("secret\n", "secret"),
        ("secret\r\n", "secret"),
        ("secret\n\n", "secret\n"),
        (" secret \t\n", " secret \t"),
        ("secret\r", "secret\r"),
    ] {
        assert_eq!(read(contents.as_bytes()).as_deref(), Ok(password), "{contents:?}");
    }
    assert_eq!(read(b"\n"), Err(Violation::Empty));
    assert_eq!(read(b"\xff"), Err(Violation::NotUtf8));
    assert!(read(&[b'x'; 16 * 1024]).is_ok());
    assert_eq!(read(&[b'x'; 16 * 1024 + 1]), Err(Violation::FileTooLarge));
}
