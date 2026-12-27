//! The commands that systemd and launchd are given, with scripts in place of
//! theirs. Nothing here reaches the service manager of whoever runs the tests.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};

use observed_mqtt::error::{ErrorDetail, ServiceProblem};
use observed_mqtt::Error;
use observed_mqtt_daemon::service::launchd::{LABEL, Launchd};
use observed_mqtt_daemon::service::systemd::{Systemd, UNIT};
use observed_mqtt_daemon::service::{Definition, Found, Manager};
use tempfile::TempDir;

/// Notes its arguments, and fails when there is a file `fail-<command>`.
const SYSTEMCTL: &str = r#"#!/bin/sh
cd "$(dirname "$0")" || exit 9
echo "$*" >> calls
[ -e "fail-$2" ] && { echo "secret-marker" >&2; exit 5; }
[ "$2" != show ] || cat answer
"#;

/// Knows an agent from `bootstrap` until `bootout`.
const LAUNCHCTL: &str = r#"#!/bin/sh
cd "$(dirname "$0")" || exit 9
echo "$*" >> calls
[ -e "fail-$1" ] && { echo "secret-marker" >&2; exit 5; }
case "$1 $2" in
"print gui/501") ;;
"print gui/501/"*) cat agent 2>/dev/null || exit 113 ;;
"bootstrap "*) printf '\tstate = running\n' > agent ;;
"bootout "*) rm agent ;;
esac
"#;

struct Fake {
    root: TempDir,
    definition: Definition,
}

impl Fake {
    fn new(script: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let fake = Self {
            definition: Definition {
                program: "/opt/my tools/mqttd".into(),
                config: "/home/zoë/config.toml".into(),
                data_dir: "/data".into(),
                runtime_dir: "/run/mqtt".into(),
            },
            root,
        };
        fs::write(fake.program(), script).unwrap();
        fs::set_permissions(fake.program(), fs::Permissions::from_mode(0o755)).unwrap();
        fake.answer("not-found", "inactive", Path::new(""));
        fake
    }

    fn path(&self, name: &str) -> PathBuf {
        self.root.path().join(name)
    }

    fn program(&self) -> PathBuf {
        self.path("ctl")
    }

    fn fail(&self, command: &str) {
        fs::write(self.path(&format!("fail-{command}")), "").unwrap();
    }

    /// The commands since the last time.
    fn calls(&self) -> Vec<String> {
        let calls = fs::read_to_string(self.path("calls")).unwrap_or_default();
        let _ = fs::remove_file(self.path("calls"));
        calls.lines().map(String::from).collect()
    }

    fn answer(&self, load: &str, active: &str, file: &Path) {
        let answer = format!("LoadState={load}\nActiveState={active}\nFragmentPath={}\n", file.display());
        fs::write(self.path("answer"), answer).unwrap();
    }

    fn systemd(&self) -> Systemd {
        Systemd { systemctl: self.program(), directory: self.path("units") }
    }

    fn unit(&self) -> PathBuf {
        self.path("units").join(UNIT)
    }

    fn launchd(&self) -> Launchd {
        Launchd { launchctl: self.program(), home: self.root.path().into(), user: 501 }
    }

    fn agent(&self) -> PathBuf {
        self.path("Library/LaunchAgents").join(format!("{LABEL}.plist"))
    }

    fn installed(&self, running: bool) -> Found {
        Found::Installed { definition: self.definition.clone(), running }
    }
}

fn problem(error: &Error) -> ServiceProblem {
    assert!(!format!("{error} {error:?}").contains("secret-marker"), "{error:?}");
    match error.detail() {
        Some(ErrorDetail::Service { problem }) => *problem,
        other => panic!("{other:?}: {error}"),
    }
}

#[tokio::test]
async fn systemd_is_told_about_a_new_unit_and_a_deleted_one() {
    let fake = Fake::new(SYSTEMCTL);
    let systemd = fake.systemd();
    assert_eq!(systemd.find().await.unwrap(), Found::Absent);
    fake.calls();

    systemd.register(&fake.definition).await.unwrap();
    assert_eq!(fake.calls(), ["--user daemon-reload".into(), format!("--user enable {UNIT}")]);
    fake.answer("loaded", "inactive", &fake.unit());
    assert_eq!(systemd.find().await.unwrap(), fake.installed(false));
    for state in ["active", "activating", "deactivating", "reloading"] {
        fake.answer("loaded", state, &fake.unit());
        assert_eq!(systemd.find().await.unwrap(), fake.installed(true), "{state}");
    }
    fake.answer("loaded", "failed", &fake.unit());
    assert_eq!(systemd.find().await.unwrap(), fake.installed(false));
    fake.calls();

    systemd.start().await.unwrap();
    systemd.stop(Path::new("")).await.unwrap();
    let expected = ["reset-failed", "start", "stop"].map(|command| format!("--user {command} {UNIT}"));
    assert_eq!(fake.calls(), expected);

    systemd.remove().await.unwrap();
    assert!(!fake.unit().exists());
    let calls = fake.calls();
    assert_eq!(calls.first(), Some(&format!("--user disable {UNIT}")));
    assert_eq!(calls.last().map(String::as_str), Some("--user daemon-reload"));
}

/// As in WSL without systemd, or in a container.
#[tokio::test]
async fn without_a_manager_the_service_is_unavailable() {
    let fake = Fake::new(SYSTEMCTL);
    fake.fail("show");
    assert_eq!(fake.systemd().find().await.unwrap(), Found::Unavailable);
    let missing = Systemd { systemctl: fake.path("missing"), ..fake.systemd() };
    assert_eq!(missing.find().await.unwrap(), Found::Unavailable);

    let fake = Fake::new(LAUNCHCTL);
    fake.fail("print");
    assert_eq!(fake.launchd().find().await.unwrap(), Found::Unavailable);
}

#[tokio::test]
async fn a_registration_that_fails_leaves_what_was_there() {
    for failing in ["daemon-reload", "enable"] {
        let fake = Fake::new(SYSTEMCTL);
        let systemd = fake.systemd();
        fake.fail(failing);
        let error = systemd.register(&fake.definition).await.unwrap_err();
        assert_eq!(problem(&error), ServiceProblem::Refused);
        assert!(error.to_string().contains(&format!("systemctl --user {failing}")), "{error}");
        assert!(!fake.unit().exists());

        fs::remove_file(fake.path(&format!("fail-{failing}"))).unwrap();
        systemd.register(&fake.definition).await.unwrap();
        let before = fs::read(fake.unit()).unwrap();
        fake.fail(failing);
        let moved = Definition { program: "/other/mqttd".into(), ..fake.definition.clone() };
        systemd.register(&moved).await.unwrap_err();
        assert_eq!(fs::read(fake.unit()).unwrap(), before, "{failing}");
        assert_eq!(fs::read_dir(fake.path("units")).unwrap().count(), 1);
    }

    let fake = Fake::new(LAUNCHCTL);
    fake.fail("enable");
    let error = fake.launchd().register(&fake.definition).await.unwrap_err();
    assert_eq!(problem(&error), ServiceProblem::Refused);
    assert!(!fake.agent().exists());
}

#[tokio::test]
async fn units_from_elsewhere_are_foreign() {
    let fake = Fake::new(SYSTEMCTL);
    let systemd = fake.systemd();
    fake.answer("loaded", "active", Path::new("/usr/lib/systemd/user/observed-mqtt.service"));
    assert_eq!(systemd.find().await.unwrap(), Found::Foreign);
    fake.answer("masked", "inactive", Path::new(""));
    assert_eq!(systemd.find().await.unwrap(), Found::Foreign);
    // Our name, but not our work.
    fs::create_dir(fake.path("units")).unwrap();
    fs::write(fake.unit(), "[Service]\nExecStart=/bin/true\n").unwrap();
    fake.answer("loaded", "inactive", &fake.unit());
    assert_eq!(systemd.find().await.unwrap(), Found::Foreign);
    // A link can lead to a file that others share.
    fs::remove_file(fake.unit()).unwrap();
    std::os::unix::fs::symlink("/dev/null", fake.unit()).unwrap();
    assert_eq!(systemd.find().await.unwrap(), Found::Foreign);
}

#[tokio::test]
async fn launchd_loads_an_agent_and_unloads_it() {
    let fake = Fake::new(LAUNCHCTL);
    let launchd = fake.launchd();
    assert_eq!(launchd.find().await.unwrap(), Found::Absent);
    launchd.register(&fake.definition).await.unwrap();
    assert_eq!(launchd.find().await.unwrap(), fake.installed(false));
    fake.calls();

    launchd.start().await.unwrap();
    let start = format!("bootstrap gui/501 {}", fake.agent().display());
    assert_eq!(fake.calls().last(), Some(&start));
    assert_eq!(launchd.find().await.unwrap(), fake.installed(true));

    // It ended by itself, but launchd still knows it.
    fs::write(fake.path("agent"), "\tstate = not running\n").unwrap();
    assert_eq!(launchd.find().await.unwrap(), fake.installed(false));
    launchd.start().await.unwrap();
    assert_eq!(fake.calls().last(), Some(&format!("kickstart gui/501/{LABEL}")));

    // Another definition takes effect only once the old one is unloaded.
    let moved = Definition { program: "/other/mqttd".into(), ..fake.definition.clone() };
    launchd.register(&moved).await.unwrap();
    assert!(!fake.path("agent").exists());
    launchd.start().await.unwrap();
    launchd.stop(Path::new("")).await.unwrap();
    assert_eq!(launchd.find().await.unwrap(), Found::Installed { definition: moved, running: false });
    launchd.remove().await.unwrap();
    assert_eq!(launchd.find().await.unwrap(), Found::Absent);
}

#[tokio::test]
async fn an_agent_that_someone_else_loaded_is_foreign() {
    let fake = Fake::new(LAUNCHCTL);
    fs::write(fake.path("agent"), "\tstate = running\n").unwrap();
    assert_eq!(fake.launchd().find().await.unwrap(), Found::Foreign);
}
