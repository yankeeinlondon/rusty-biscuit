//! The activation rule (plan Rule 15) through `decide`, the pin's capability
//! tables through `Capabilities::from_pin`, and the same-commit pin read of
//! `read_activation` against a fake canonical main.

use std::sync::Mutex;

use evidence_client::RepositoryContext;
use evidence_client::activation::{
    Activation, ActivationReason, ActivationState, Capabilities, PIN_MAX_BYTES, PIN_PATH, PinReading,
    REQUIRED_EXISTING, REQUIRED_INTRODUCED, decide, read_activation,
};
use evidence_client::canonical::canonical;
use evidence_client::contracts::{self, Generation};
use evidence_client::git_inputs::ObjectId;
use evidence_client::migration::{
    AUTHORITY_PATH, Authority, AuthorityCache, AuthoritySource, MainAuthority, MainFileError,
};
use evidence_client::recording::capture::ProofWrites;

use crate::common::ready;

const MAIN: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn required() -> impl Iterator<Item = (&'static str, Generation)> {
    REQUIRED_EXISTING.iter().map(|generation| ("existing", *generation))
        .chain(REQUIRED_INTRODUCED.iter().map(|generation| ("introduced", *generation)))
}

/// This build's own table; it advertises every required generation.
fn capable() -> Capabilities {
    Capabilities::runtime()
}

fn table<'a>(capabilities: &'a mut Capabilities, section: &str) -> &'a mut std::collections::BTreeMap<String, u64> {
    if section == "existing" { &mut capabilities.existing } else { &mut capabilities.introduced }
}

fn without(section: &str, kind: &str) -> Capabilities {
    let mut capabilities = capable();
    table(&mut capabilities, section).remove(kind);
    capabilities
}

fn at(section: &str, kind: &str, version: u64) -> Capabilities {
    let mut capabilities = capable();
    table(&mut capabilities, section).insert(kind.to_owned(), version);
    capabilities
}

/// A pin shaped as `scripts/ci/evidence_client_pin.py` writes it, carrying
/// `capabilities` as its compatibility tables.
fn pin(capabilities: &Capabilities) -> Vec<u8> {
    serde_json::json!({
        "kind": "evidence_client_pin", "schema_version": 1, "package": "evidence-client-cli",
        "command": "evidence-client", "version": "0.1.0", "tag": "evidence-client-cli-v0.1.0",
        "repository": "yankeeinlondon/rusty-biscuit", "commit": MAIN, "release_id": 1,
        "provenance": {"name": "provenance.json", "sha256": "0".repeat(64)},
        "compatibility": {"kind": "compatibility", "schema_version": 1, "client_version": "0.1.0",
                          "existing": capabilities.existing, "introduced": capabilities.introduced},
        "assets": {},
    }).to_string().into_bytes()
}

/// The derived outputs are a function of the state alone.
fn assert_outputs(activation: &Activation) {
    let (plan, writes, envelope, allowed) = match activation.state {
        ActivationState::Active => (contracts::REPORTING_PLAN_SCHEMA_VERSION, ProofWrites::AttemptProof, 2, true),
        ActivationState::Legacy => (contracts::RESOLVED_PLAN_SCHEMA_VERSION, ProofWrites::Legacy, 1, true),
        ActivationState::Refused => (contracts::RESOLVED_PLAN_SCHEMA_VERSION, ProofWrites::Legacy, 1, false),
    };
    assert_eq!(activation.plan_generation(), plan, "{activation:?}");
    assert_eq!(activation.proof_writes(), writes, "{activation:?}");
    assert_eq!(activation.envelope_version(), envelope, "{activation:?}");
    assert_eq!((activation.credit(), activation.writes()), (allowed, allowed), "{activation:?}");
    let json: serde_json::Value = serde_json::from_str(&canonical(&activation.to_json())).unwrap();
    let mut keys: Vec<_> = json.as_object().unwrap().keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["authority", "credit", "detail", "envelope_version", "plan_generation", "proof_writes",
                      "reason", "state", "writes"]);
    assert_eq!(json["state"], activation.state.as_str());
    assert_eq!(json["reason"], activation.reason.as_str());
    assert_eq!(json["authority"], activation.authority.as_str());
    assert_eq!(json["plan_generation"], plan);
    assert_eq!(json["proof_writes"], if writes == ProofWrites::AttemptProof { "attempt-proof" } else { "legacy" });
    assert_eq!(json["envelope_version"], envelope);
    assert_eq!(json["credit"], allowed);
    assert_eq!(json["writes"], allowed);
    assert!(!activation.detail.is_empty());
}

fn check(authority: Authority, pin: &PinReading, runtime: &Capabilities, state: ActivationState, reason: ActivationReason) -> Activation {
    let activation = decide(authority, pin, runtime);
    assert_eq!((activation.state, activation.reason), (state, reason), "{authority:?} {pin:?}: {}", activation.detail);
    assert_eq!(activation.authority, authority);
    assert_outputs(&activation);
    activation
}

/// Every pin reading the matrix crosses with each authority and runtime.
fn pins() -> Vec<PinReading> {
    let mut pins = vec![PinReading::Absent, PinReading::Unread, PinReading::Invalid("bad".to_owned()),
                        PinReading::Read(Capabilities::default()), PinReading::Read(capable())];
    pins.extend(required().map(|(section, generation)| PinReading::Read(without(section, generation.kind))));
    pins.push(PinReading::Read(at("introduced", "cell_record", 1)));
    pins
}

fn runtimes() -> Vec<Capabilities> {
    let mut runtimes = vec![capable(), at("existing", "resolved-plan", 9)];
    runtimes.extend(required().map(|(section, generation)| without(section, generation.kind)));
    runtimes
}

// The plan's named scenarios, one test each.
macro_rules! scenario {
    ($($name:ident: $authority:expr, $pin:expr, $runtime:expr => $state:ident, $reason:ident;)*) => {
        $(
            #[test]
            fn $name() {
                check($authority, &$pin, &$runtime, ActivationState::$state, ActivationReason::$reason);
            }
        )*
    };
}

scenario! {
    older_pin_and_authority_stay_on_the_previous_generations:
        Authority::Notes, PinReading::Read(Capabilities::default()), capable() => Legacy, AuthorityNotes;
    staged_readers_with_legacy_writes_until_the_pin_advertises_them:
        Authority::R2, PinReading::Read(without("existing", "resolved-plan")), capable() => Legacy, PinNotCapable;
    // A pin released before the archive-guard scope was retired reads plan 9
    // and cannot read the 11 an active planner writes.
    a_pin_advertising_the_historical_reporting_plan_keeps_legacy_writes:
        Authority::R2, PinReading::Read(at("existing", "resolved-plan", 9)), capable() => Legacy, PinNotCapable;
    active_when_authority_pin_and_runtime_all_advertise_the_generations:
        Authority::R2, PinReading::Read(capable()), capable() => Active, Enabled;
    missing_incompatible_client_is_refused_credit_and_writes:
        Authority::R2, PinReading::Read(capable()), without("introduced", "attempt_proof") => Refused, RuntimeNotCapable;
    // A rollback pauses the authority with the capable pin still committed:
    // writers return to the previous generations, which the dual readers
    // still read. This decision itself restricts nothing; `paused` refuses
    // reuse and publication through the authority checks every command makes.
    post_activation_rollback_with_protected_writes_paused:
        Authority::Paused, PinReading::Read(capable()), capable() => Legacy, AuthorityPaused;
    without_a_pin_a_capable_checkout_build_is_active:
        Authority::R2, PinReading::Absent, capable() => Active, PinAbsent;
    without_a_pin_an_older_checkout_build_is_refused_credit_and_writes:
        Authority::R2, PinReading::Absent, without("introduced", "attempt_proof") => Refused, PinAbsent;
    an_offline_reading_of_r2_keeps_the_previous_generations:
        Authority::R2, PinReading::Unread, capable() => Legacy, PinUnread;
    an_unreadable_pin_is_refused_because_main_may_have_enabled_the_path:
        Authority::R2, PinReading::Invalid("syntax".to_owned()), capable() => Refused, PinInvalid;
}

#[test]
fn an_authority_other_than_r2_is_legacy_whatever_the_pin_and_runtime() {
    for (authority, reason) in [(Authority::Notes, ActivationReason::AuthorityNotes),
                                (Authority::Paused, ActivationReason::AuthorityPaused)] {
        for pin in pins() {
            for runtime in runtimes() {
                check(authority, &pin, &runtime, ActivationState::Legacy, reason);
            }
        }
    }
}

#[test]
fn under_r2_an_unread_or_invalid_pin_decides_whatever_the_runtime() {
    for runtime in runtimes() {
        check(Authority::R2, &PinReading::Unread, &runtime, ActivationState::Legacy, ActivationReason::PinUnread);
        let invalid = check(Authority::R2, &PinReading::Invalid("the pin file: syntax".to_owned()), &runtime,
                            ActivationState::Refused, ActivationReason::PinInvalid);
        assert!(invalid.detail.ends_with("the pin file: syntax"), "{}", invalid.detail);
    }
}

#[test]
fn a_pin_missing_any_required_generation_or_holding_another_version_is_not_capable() {
    let mut pinned: Vec<_> = required()
        .map(|(section, generation)| (format!("{section}.{} {} (absent)", generation.kind, generation.version),
                                      without(section, generation.kind)))
        .collect();
    pinned.extend(required().map(|(section, generation)| {
        let version = u64::from(generation.version) + 1;
        (format!("{section}.{} {} (found {version})", generation.kind, generation.version),
         at(section, generation.kind, version))
    }));
    assert_eq!(pinned.len(), 10);
    for (named, capabilities) in pinned {
        for runtime in runtimes() {
            let activation = check(Authority::R2, &PinReading::Read(capabilities.clone()), &runtime,
                                   ActivationState::Legacy, ActivationReason::PinNotCapable);
            assert!(activation.detail.ends_with(&named), "{}", activation.detail);
        }
    }
}

#[test]
fn a_capable_pin_refuses_a_runtime_missing_or_mismatching_any_required_generation() {
    for (section, generation) in required() {
        for runtime in [without(section, generation.kind), at(section, generation.kind, u64::from(generation.version) + 1)] {
            let activation = check(Authority::R2, &PinReading::Read(capable()), &runtime,
                                   ActivationState::Refused, ActivationReason::RuntimeNotCapable);
            assert!(activation.detail.contains(&format!("{section}.{}", generation.kind)), "{}", activation.detail);
        }
    }
}

#[test]
fn the_required_set_is_plan_rule_fifteen_and_this_build_advertises_it() {
    let named: Vec<_> = required().map(|(section, generation)| (section, generation.kind, generation.version)).collect();
    assert_eq!(named, [("existing", "resolved-plan", 15), ("introduced", "cell_record", 2),
                       ("introduced", "attempt_proof", 1), ("introduced", "inbox_submission", 2),
                       ("introduced", "hosted_observation_envelope", 2)]);
    assert_eq!(Capabilities::runtime().missing(), Vec::<String>::new());
    assert_eq!(Capabilities::default().missing().len(), 5);
}

// ---------------------------------------------------------------------------
// Capabilities::from_pin
// ---------------------------------------------------------------------------

#[test]
fn a_pin_built_from_this_build_reads_back_as_its_runtime_table() {
    assert_eq!(Capabilities::from_pin(&pin(&capable())).unwrap(), capable());
}

#[test]
fn empty_tables_are_valid_and_advertise_nothing() {
    let read = Capabilities::from_pin(br#"{"compatibility":{"existing":{},"introduced":{}}}"#).unwrap();
    assert_eq!(read, Capabilities::default());
}

#[test]
fn a_malformed_pin_is_a_located_problem() {
    let compat = |existing: &str, introduced: &str| format!(r#"{{"compatibility":{{"existing":{existing},"introduced":{introduced}}}}}"#);
    let cases: Vec<(&str, String, &str, &str)> = vec![
        ("not an object", "[]".to_owned(), "invalid-pin-capabilities", ""),
        ("absent compatibility", "{}".to_owned(), "invalid-pin-capabilities", "/compatibility"),
        ("null compatibility", r#"{"compatibility":null}"#.to_owned(), "invalid-pin-capabilities", "/compatibility"),
        ("compatibility not an object", r#"{"compatibility":[]}"#.to_owned(), "invalid-pin-capabilities", "/compatibility"),
        ("absent existing", r#"{"compatibility":{"introduced":{}}}"#.to_owned(), "invalid-pin-capabilities", "/compatibility/existing"),
        ("absent introduced", r#"{"compatibility":{"existing":{}}}"#.to_owned(), "invalid-pin-capabilities", "/compatibility/introduced"),
        ("table not an object", compat("[]", "{}"), "invalid-pin-capabilities", "/compatibility/existing"),
        ("null table", compat("{}", "null"), "invalid-pin-capabilities", "/compatibility/introduced"),
        ("string version", compat(r#"{"resolved-plan":"11"}"#, "{}"), "invalid-pin-capabilities", "/compatibility/existing/resolved-plan"),
        ("every member wrong-typed", compat(r#"{"a":true,"b":null}"#, "{}"), "invalid-pin-capabilities", "/compatibility/existing/a"),
        ("negative version", compat("{}", r#"{"cell_record":-2}"#), "invalid-pin-capabilities", "/compatibility/introduced/cell_record"),
        ("float version", compat("{}", r#"{"cell_record":2.0}"#), "invalid-pin-capabilities", "/compatibility/introduced/cell_record"),
        ("zero version", compat("{}", r#"{"cell_record":0}"#), "invalid-pin-capabilities", "/compatibility/introduced/cell_record"),
        ("empty kind", compat(r#"{"":1}"#, "{}"), "invalid-pin-capabilities", "/compatibility/existing"),
        ("duplicate key", compat(r#"{"resolved-plan":11,"resolved-plan":10}"#, "{}"), "duplicate-key", "/compatibility/existing"),
        ("trailing content", format!("{} {{}}", compat("{}", "{}")), "trailing-content", ""),
        ("too large", " ".repeat(PIN_MAX_BYTES + 1), "document-too-large", ""),
    ];
    for (name, text, code, pointer) in cases {
        let problem = Capabilities::from_pin(text.as_bytes()).expect_err(name);
        assert_eq!(problem.code, code, "{name}: {problem}");
        if code == "invalid-pin-capabilities" {
            assert_eq!(problem.pointer, pointer, "{name}: {problem}");
        }
    }
}

// ---------------------------------------------------------------------------
// read_activation
// ---------------------------------------------------------------------------

struct Main {
    commit: Result<&'static str, MainFileError>,
    authority: &'static str,
    pin: Result<Vec<u8>, MainFileError>,
    reads: Mutex<Vec<(String, String)>>,
}

impl Main {
    fn new(authority: &'static str, pin: Result<Vec<u8>, MainFileError>) -> Self {
        Self { commit: Ok(MAIN), authority, pin, reads: Mutex::new(Vec::new()) }
    }

    fn reads(&self) -> Vec<(String, String)> {
        self.reads.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl MainAuthority for Main {
    async fn main_commit(&self, _: &RepositoryContext) -> Result<ObjectId, MainFileError> {
        self.commit.clone().map(|commit| ObjectId(commit.to_owned()))
    }

    async fn file(&self, _: &RepositoryContext, commit: &ObjectId, path: &str) -> Result<Vec<u8>, MainFileError> {
        self.reads.lock().unwrap().push((commit.0.clone(), path.to_owned()));
        match path {
            AUTHORITY_PATH => Ok(format!(r#"{{"kind":"cutover_state","reason":"test","schema_version":1,"state":"{}"}}"#,
                                         self.authority).into_bytes()),
            PIN_PATH => self.pin.clone(),
            other => panic!("unexpected read of {other}"),
        }
    }
}

fn activation(main: &Main, cache: Option<&AuthorityCache>) -> (evidence_client::migration::AuthorityReading, Activation) {
    ready(read_activation(main, &RepositoryContext::rusty_biscuit(), cache))
}

#[test]
fn the_pin_is_read_at_the_commit_the_authority_was_read_from() {
    let main = Main::new("r2", Ok(pin(&capable())));
    let (reading, decided) = activation(&main, None);
    assert_eq!(reading.commit, Some(ObjectId(MAIN.to_owned())));
    assert_eq!((decided.state, decided.reason), (ActivationState::Active, ActivationReason::Enabled));
    assert_eq!(main.reads(), [(MAIN.to_owned(), AUTHORITY_PATH.to_owned()), (MAIN.to_owned(), PIN_PATH.to_owned())]);
}

#[test]
fn a_pin_main_does_not_commit_reads_as_absent() {
    let main = Main::new("r2", Err(MainFileError::Missing("HTTP 404".to_owned())));
    let (_, decided) = activation(&main, None);
    assert_eq!((decided.state, decided.reason), (ActivationState::Active, ActivationReason::PinAbsent));
}

#[test]
fn a_pin_read_failure_is_refused_and_an_outage_after_the_authority_is_unread() {
    let main = Main::new("r2", Err(MainFileError::Invalid("HTTP 403".to_owned())));
    let (_, decided) = activation(&main, None);
    assert_eq!((decided.state, decided.reason), (ActivationState::Refused, ActivationReason::PinInvalid));
    assert!(decided.detail.ends_with("HTTP 403"), "{}", decided.detail);
    let main = Main::new("r2", Ok(b"{".to_vec()));
    assert_eq!(activation(&main, None).1.reason, ActivationReason::PinInvalid);
    let main = Main::new("r2", Err(MainFileError::Disconnected("offline".to_owned())));
    let (_, decided) = activation(&main, None);
    assert_eq!((decided.state, decided.reason), (ActivationState::Legacy, ActivationReason::PinUnread));
}

#[test]
fn an_authority_other_than_r2_reads_no_pin() {
    for (word, reason) in [("notes", ActivationReason::AuthorityNotes), ("paused", ActivationReason::AuthorityPaused)] {
        let main = Main::new(word, Ok(pin(&capable())));
        let (_, decided) = activation(&main, None);
        assert_eq!((decided.state, decided.reason), (ActivationState::Legacy, reason));
        assert_eq!(main.reads(), [(MAIN.to_owned(), AUTHORITY_PATH.to_owned())]);
    }
}

#[test]
fn a_cached_r2_reading_reads_no_pin_and_stays_legacy() {
    let home = tempfile::tempdir().unwrap();
    let cache = AuthorityCache::under(home.path());
    let live = Main::new("r2", Ok(pin(&capable())));
    assert_eq!(activation(&live, Some(&cache)).1.state, ActivationState::Active);
    let mut offline = Main::new("r2", Ok(pin(&capable())));
    offline.commit = Err(MainFileError::Disconnected("offline".to_owned()));
    let (reading, decided) = activation(&offline, Some(&cache));
    assert!(matches!(reading.source, AuthoritySource::LocalCache(_)), "{reading:?}");
    assert_eq!(reading.authority, Authority::R2);
    assert_eq!((decided.state, decided.reason), (ActivationState::Legacy, ActivationReason::PinUnread));
    assert!(offline.reads().is_empty());
}

#[test]
fn a_missing_authority_file_pauses_and_reads_no_pin() {
    struct NoAuthority;
    #[async_trait::async_trait]
    impl MainAuthority for NoAuthority {
        async fn main_commit(&self, _: &RepositoryContext) -> Result<ObjectId, MainFileError> {
            Ok(ObjectId(MAIN.to_owned()))
        }
        async fn file(&self, _: &RepositoryContext, _: &ObjectId, path: &str) -> Result<Vec<u8>, MainFileError> {
            assert_eq!(path, AUTHORITY_PATH);
            Err(MainFileError::Missing("HTTP 404".to_owned()))
        }
    }
    let (reading, decided) = ready(read_activation(&NoAuthority, &RepositoryContext::rusty_biscuit(), None));
    assert_eq!(reading.authority, Authority::Paused);
    assert_eq!(reading.commit, Some(ObjectId(MAIN.to_owned())));
    assert_eq!((decided.state, decided.reason), (ActivationState::Legacy, ActivationReason::AuthorityPaused));
}
