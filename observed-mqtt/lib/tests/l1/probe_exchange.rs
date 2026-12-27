//! Finding and running the program that tries out a broker. `fake_helper`
//! stands in for `mqttd`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;
use std::{env, fs};

use observed_mqtt::helper::{Helper, locate};
use observed_mqtt::model::Grant;
use observed_mqtt::probe::{ProbeLogin, ProbeReply, ProbeRequest};
use observed_mqtt::profile::{Protocol, Qos, Subscription};
use observed_mqtt::secret::Redacted;
use observed_mqtt::service::{ServiceAction, ServiceReport, ServiceState};
use observed_mqtt::wire::Envelope;
use observed_mqtt::{Error, ErrorCode, ErrorDetail, ProbeProblem, ServiceProblem};
use tempfile::TempDir;

const REPLY: &str = r#"{"version":1,"stage":"subscribed","grants":[{"outcome":"granted","qos":1}]}"#;
const MARKER: &str = "Swordfish-Marker";

/// Long enough for a loaded machine to start a program.
const PATIENT: Duration = Duration::from_secs(30);

struct Installed(TempDir);

impl Installed {
    fn new(mode: &str) -> Self {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("mode"), mode).unwrap();
        fs::write(directory.path().join("reply"), REPLY).unwrap();
        let installed = Self(directory);
        fs::copy(biscuit_test_harness::bin_exe!("observed-mqtt-fake-helper"), installed.program()).unwrap();
        installed
    }

    fn program(&self) -> PathBuf {
        self.0.path().join(program_name())
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.0.path().join(name)).unwrap_or_default()
    }

    async fn probe(&self, deadline: Duration) -> Result<ProbeReply, Error> {
        Helper::open(self.program(), PATIENT).await.expect("a compatible helper");
        Helper::open(self.program(), deadline).await?.probe(&request()).await
    }
}

fn program_name() -> String {
    format!("mqttd{}", env::consts::EXE_SUFFIX)
}

fn request() -> ProbeRequest {
    ProbeRequest {
        url: "mqtt://127.0.0.1:1".parse().unwrap(),
        protocol: Protocol::V5,
        client_id: "trial".parse().unwrap(),
        subscriptions: vec![Subscription { filter: "#".parse().unwrap(), qos: Qos::AtLeastOnce }],
        tls: Default::default(),
        login: Some(ProbeLogin { username: "me".into(), password: Some(Redacted::new(MARKER)) }),
    }
}

fn problem(error: &Error) -> ProbeProblem {
    assert_eq!(error.code(), ErrorCode::ProbeFailed);
    assert!(!format!("{error} {error:?}").contains(MARKER));
    match error.detail() {
        Some(ErrorDetail::Probe { problem }) => *problem,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn the_password_travels_only_through_standard_input() {
    let installed = Installed::new("answers");
    let reply = installed.probe(PATIENT).await.unwrap();
    assert_eq!(reply, ProbeReply::Subscribed { grants: vec![Grant::Granted { qos: Qos::AtLeastOnce }] });

    assert_eq!(installed.read("seen-request").matches(MARKER).count(), 1);
    assert!(ProbeRequest::decode(installed.read("seen-request").as_bytes()) == Ok(request()));
    let arguments = installed.read("seen-arguments");
    assert!(arguments.ends_with("[\"probe\"]\n"), "{arguments}");
    assert!(!arguments.contains(MARKER) && !installed.read("seen-environment").contains(MARKER));
}

/// Each side writes more than a pipe holds before the other one reads.
#[tokio::test]
async fn neither_side_can_block_the_other() {
    let installed = Installed::new("talks-first");
    let mut request = request();
    let filter = format!("a/{}", "x".repeat(60_000));
    request.subscriptions = (0..16)
        .map(|index| Subscription { filter: format!("{index}{filter}").parse().unwrap(), qos: Qos::AtLeastOnce })
        .collect();
    let grants = vec![r#"{"outcome":"granted","qos":1}"#; 16].join(",");
    let reply = format!(r#"{{"version":1,"stage":"subscribed","grants":[{grants}]}}"#);
    fs::write(installed.0.path().join("reply"), reply).unwrap();
    let helper = Helper::open(installed.program(), PATIENT).await.unwrap();
    assert!(helper.probe(&request).await.unwrap().is_success());
}

#[tokio::test]
async fn a_program_that_does_not_read_its_input_can_still_answer() {
    assert!(Installed::new("ignores-input").probe(PATIENT).await.unwrap().is_success());
}

#[tokio::test]
async fn an_unsuitable_program_gets_no_request() {
    for mode in ["other-version", "other-program", "refuses-version"] {
        let installed = Installed::new(mode);
        let error = Helper::open(installed.program(), PATIENT).await.unwrap_err();
        assert_eq!(problem(&error), ProbeProblem::Incompatible, "{mode}");
        assert!(!installed.0.path().join("started").exists(), "{mode}");
    }
    let directory = tempfile::tempdir().unwrap();
    let absent = directory.path().join("mqttd");
    assert_eq!(problem(&Helper::open(absent, PATIENT).await.unwrap_err()), ProbeProblem::NotStarted);
    assert_eq!(problem(&Helper::open("mqttd".into(), PATIENT).await.unwrap_err()), ProbeProblem::NotFound);
}

#[tokio::test]
async fn a_failure_of_the_program_is_no_answer_about_the_broker() {
    for (mode, expected) in [("fails", ProbeProblem::Failed), ("floods", ProbeProblem::Malformed)] {
        let error = Installed::new(mode).probe(PATIENT).await.unwrap_err();
        assert_eq!(problem(&error), expected, "{mode}");
    }
    let installed = Installed::new("answers");
    let two = REPLY.replace("[{", r#"[{"outcome":"granted","qos":1},{"#);
    for reply in ["", "{}", "null", &format!("{REPLY}{REPLY}"), &two] {
        fs::write(installed.0.path().join("reply"), reply).unwrap();
        assert_eq!(problem(&installed.probe(PATIENT).await.unwrap_err()), ProbeProblem::Malformed, "{reply}");
    }
}

/// Whether the program is gone, and also reaped where that is visible.
async fn wait_until_gone(installed: &Installed) {
    // A running program can be neither removed on Windows nor missing from
    // the process list elsewhere.
    let gone = || {
        #[cfg(windows)]
        return fs::remove_file(installed.program()).is_ok();
        #[cfg(unix)]
        {
            let id = installed.read("started");
            let listed = std::process::Command::new("ps").args(["-p", id.trim()]).output().unwrap();
            !listed.status.success()
        }
    };
    let wait = async {
        while !gone() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::time::timeout(PATIENT, wait).await.expect("the program is still there");
}

#[tokio::test]
async fn a_program_that_hangs_is_stopped_at_the_deadline() {
    let installed = Installed::new("hangs");
    let error = installed.probe(Duration::from_millis(1500)).await.unwrap_err();
    assert_eq!(problem(&error), ProbeProblem::Timeout);
    wait_until_gone(&installed).await;
}

#[tokio::test]
async fn a_program_is_stopped_when_nobody_waits_for_it() {
    let installed = Installed::new("hangs");
    let helper = Helper::open(installed.program(), PATIENT).await.unwrap();
    let request = request();
    let started = async {
        while installed.read("started").is_empty() {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    tokio::select! {
        outcome = helper.probe(&request) => panic!("{outcome:?}"),
        () = started => {}
    }
    wait_until_gone(&installed).await;
}

/// Something with the right name that can be run.
fn program(directory: &Path) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let path = directory.join(program_name());
    fs::write(&path, "").unwrap();
    #[cfg(unix)]
    fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    biscuit_file::canonicalize_simplified(&path).unwrap()
}

#[test]
fn the_program_beside_this_one_is_preferred() {
    let directory = tempfile::tempdir().unwrap();
    let at = |name: &str| directory.path().join(name);
    let (beside, listed) = (program(&at("bin")), program(&at("listed")));
    let own = at("bin").join("mqtt");
    fs::write(&own, "").unwrap();
    let path = env::join_paths([at("listed")]).unwrap();
    // Even when it is started from there.
    assert_eq!(locate(Some(&own), Some(&path), Some(&at("bin"))).unwrap(), beside);
    fs::remove_file(&beside).unwrap();
    assert_eq!(locate(Some(&own), Some(&path), Some(&at("bin"))).unwrap(), listed);
    assert_eq!(locate(None, Some(&path), None).unwrap(), listed);
}

#[test]
fn the_launch_directory_is_never_searched() {
    let directory = tempfile::tempdir().unwrap();
    let at = |name: &str| directory.path().join(name);
    let planted = program(&at("work"));
    let search = |entries: &[PathBuf]| locate(None, Some(&env::join_paths(entries).unwrap()), Some(&at("work")));
    let launch_spellings = [at("work"), at("work").join("."), at("work/../work"), PathBuf::new(), ".".into(), "work".into()];
    assert_eq!(problem(&search(&launch_spellings).unwrap_err()), ProbeProblem::NotFound);
    assert_eq!(problem(&locate(None, None, None).unwrap_err()), ProbeProblem::NotFound);
    assert_eq!(problem(&locate(None, Some(&OsString::new()), None).unwrap_err()), ProbeProblem::NotFound);

    #[cfg(unix)]
    {
        use std::os::unix::fs::{PermissionsExt as _, symlink};
        symlink(at("work"), at("alias")).unwrap();
        fs::create_dir(at("links")).unwrap();
        symlink(&planted, at("links").join("mqttd")).unwrap();
        assert!(search(&[at("alias"), at("links")]).is_err());
        let data = program(&at("data"));
        fs::set_permissions(&data, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(search(&[at("data")]).is_err(), "it cannot be run");
    }
    fs::create_dir_all(at("directory").join(program_name())).unwrap();
    let good = program(&at("good"));
    assert_eq!(search(&[at("work"), at("directory"), at("good")]).unwrap(), good);
    assert!(planted.exists());
}

fn service_answer(outcome: Result<ServiceReport, Error>) -> Vec<u8> {
    Envelope { request_id: uuid::Uuid::nil(), outcome, warnings: Vec::new() }.encode().unwrap()
}

#[tokio::test]
async fn the_same_program_manages_the_service() {
    let installed = Installed::new("answers");
    let reply = installed.0.path().join("reply");
    let helper = Helper::open(installed.program(), PATIENT).await.unwrap();
    let report = ServiceReport { state: ServiceState::Running, config: Some("/a b".into()), hint: None };
    fs::write(&reply, service_answer(Ok(report.clone()))).unwrap();
    let config = Path::new("/a b/config.toml");
    assert_eq!(helper.service(ServiceAction::Install, Some(config)).await.unwrap(), report);
    let arguments = installed.read("seen-arguments");
    let expected = r#"["service", "install", "--json", "--config", "/a b/config.toml"]"#;
    assert!(arguments.ends_with(&format!("{expected}\n")), "{arguments}");

    fs::write(&reply, service_answer(Err(Error::service(ServiceProblem::Foreign)))).unwrap();
    let error = helper.service(ServiceAction::Status, None).await.unwrap_err();
    assert_eq!(service_problem(&error), ServiceProblem::Foreign);
    assert!(installed.read("seen-arguments").ends_with("[\"service\", \"status\", \"--json\"]\n"));
}

#[tokio::test]
async fn a_program_that_cannot_manage_the_service_is_no_answer() {
    for (mode, reply) in [("fails", service_answer(Ok(report()))), ("answers", b"not json".to_vec())] {
        let installed = Installed::new(mode);
        fs::write(installed.0.path().join("reply"), reply).unwrap();
        let helper = Helper::open(installed.program(), PATIENT).await.unwrap();
        let error = helper.service(ServiceAction::Status, None).await.unwrap_err();
        assert_eq!(service_problem(&error), ServiceProblem::HelperFailed, "{mode}");
    }
}

fn report() -> ServiceReport {
    ServiceReport { state: ServiceState::Absent, config: None, hint: None }
}

fn service_problem(error: &Error) -> ServiceProblem {
    assert_eq!(error.code(), ErrorCode::ServiceFailed);
    match error.detail() {
        Some(ErrorDetail::Service { problem }) => *problem,
        other => panic!("{other:?}"),
    }
}
