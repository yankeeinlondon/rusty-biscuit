//! What each service manager is given, and which definitions count as ours. All
//! three are tested on every system.

use std::path::PathBuf;

use observed_mqtt_daemon::service::launchd::Launchd;
use observed_mqtt_daemon::service::{Definition, systemd, task};
use plist::Value;

const USER: &str = "S-1-5-21-1-2-3-1001";

/// An absolute path of this system.
fn path(rest: &str) -> PathBuf {
    if cfg!(windows) { format!(r"C:\{rest}").into() } else { format!("/{rest}").into() }
}

/// Everything that one of the formats could take for something else.
fn awkward() -> Definition {
    Definition {
        program: path(r"opt/100% $HOME/mqttd"),
        config: path(r#"home/Zoë 日本/it's "a" <b> & c \ ${X} %h;/config.toml"#),
        data_dir: path("data dir"),
        runtime_dir: path(r"run\"),
    }
}

fn launchd() -> Launchd {
    Launchd { launchctl: "launchctl".into(), home: path("Users/zoë"), user: 501 }
}

fn property_list(definition: &Definition) -> Vec<u8> {
    let mut file = Vec::new();
    launchd().render(definition).unwrap().to_writer_xml(&mut file).unwrap();
    file
}

#[test]
fn every_format_gives_back_what_was_put_in() {
    let definition = awkward();
    // systemd has no Windows paths.
    #[cfg(unix)]
    {
        let unit = systemd::render(&definition).unwrap();
        assert_eq!(systemd::recognize(unit.as_bytes()).as_ref(), Some(&definition), "{unit}");
    }
    let list = property_list(&definition);
    assert_eq!(launchd().recognize(&list).as_ref(), Some(&definition));
    let task = task::render(&definition, USER).unwrap();
    assert_eq!(task::recognize(&task, USER).as_ref(), Some(&definition), "{task}");
}

/// The expected line follows systemd.syntax(7) and "Command lines" in
/// systemd.service(5).
#[cfg(unix)]
#[test]
fn systemd_expands_nothing_in_a_path() {
    let unit = systemd::render(&awkward()).unwrap();
    let line = |name: &str| unit.lines().find_map(|line| line.strip_prefix(name)).unwrap();
    let command = line("ExecStart=");
    let program = r#""/opt/100%% $HOME/mqttd" "run" "--managed" "--log-level" "info" "--config" "#;
    assert!(command.starts_with(program), "{command}");
    let config = r#""/home/Zoë 日本/it's \"a\" <b> & c \\ $${X} %%h;/config.toml""#;
    assert!(command.contains(config), "{command}");
    assert!(line("WorkingDirectory=").ends_with(r#"it's "a" <b> & c \ ${X} %%h;"#), "{unit}");
}

/// What `CommandLineToArgvW` documents, without needing Windows. The tests of
/// the service have a Windows program take one apart.
#[test]
fn a_task_quotes_arguments_as_windows_programs_expect() {
    let task = task::render(&awkward(), USER).unwrap();
    let document = roxmltree::Document::parse(&task).unwrap();
    let arguments = document.descendants().find(|node| node.tag_name().name() == "Arguments");
    let line = arguments.unwrap().text().unwrap();
    assert!(line.contains(r#"it's \"a\" <b> & c \ ${X} %h;"#), "{line}");
    assert!(line.ends_with(r#"run\\""#), "{line}");
}

#[test]
fn a_launch_agent_restarts_only_after_a_failure_and_logs_only_problems() {
    let agent = Value::from_reader(std::io::Cursor::new(property_list(&awkward()))).unwrap();
    let agent = agent.as_dictionary().unwrap();
    assert_eq!(agent["RunAtLoad"].as_boolean(), Some(true));
    let restart = agent["KeepAlive"].as_dictionary().unwrap();
    assert_eq!(restart["SuccessfulExit"].as_boolean(), Some(false));
    let log = agent["StandardErrorPath"].as_string().unwrap();
    assert!(log.ends_with("observed-mqtt.log"), "{log}");
    let arguments: Vec<_> = agent["ProgramArguments"].as_array().unwrap().iter().collect();
    assert_eq!(arguments[4].as_string(), Some("warn"));
}

#[cfg(unix)]
fn an_edited_unit_is_not_ours(definition: &Definition) {
    let unit = systemd::render(definition).unwrap();
    for (from, to) in [("RestartSec=5", "RestartSec=9"), ("\"--managed\"", "\"--managed\" \"-x\"")] {
        assert!(unit.contains(from));
        assert_eq!(systemd::recognize(unit.replace(from, to).as_bytes()), None, "{to}");
    }
    assert_eq!(systemd::recognize(format!("{unit}\n[Service]\nNice=5\n").as_bytes()), None);
}

/// Whoever edits a definition takes it over, and it is no longer replaced or
/// deleted.
#[test]
fn an_edited_definition_is_not_ours() {
    let definition = awkward();
    #[cfg(unix)]
    an_edited_unit_is_not_ours(&definition);

    let list = String::from_utf8(property_list(&definition)).unwrap();
    let edited = list.replace("Background", "Interactive");
    assert_ne!(edited, list);
    assert_eq!(launchd().recognize(edited.as_bytes()), None);

    let task = task::render(&definition, USER).unwrap();
    for (from, to) in [
        ("--managed", "--other"),
        ("LeastPrivilege", "HighestAvailable"),
        ("InteractiveToken", "Password"),
        ("</Exec>", "</Exec><Exec><Command>other</Command></Exec>"),
    ] {
        assert!(task.contains(from));
        assert_eq!(task::recognize(&task.replace(from, to), USER), None, "{to}");
    }
    assert_eq!(task::recognize(&task, "S-1-5-21-9-9-9-1001"), None);
}

#[test]
fn something_else_under_our_name_is_not_ours() {
    for other in ["", "not a definition", "[Service]\nExecStart=/usr/bin/mqttd run\n", "<Task/>"] {
        assert_eq!(systemd::recognize(other.as_bytes()), None, "{other}");
        assert_eq!(launchd().recognize(other.as_bytes()), None, "{other}");
        assert_eq!(task::recognize(other, USER), None, "{other}");
    }
}

/// Windows leaves out defaults, adds settings, and can name the user.
#[test]
fn a_task_that_windows_has_rewritten_is_still_ours() {
    let definition = awkward();
    let task = task::render(&definition, USER).unwrap();
    let mut rewritten = task.clone();
    for (from, to) in [
        ("      <RunLevel>LeastPrivilege</RunLevel>\n", ""),
        ("    <Priority>7</Priority>\n", "    <UseUnifiedSchedulingEngine>true</UseUnifiedSchedulingEngine>\n"),
        ("<RegistrationInfo>", "<RegistrationInfo><URI>\\observed-mqtt</URI>"),
        (&format!("<UserId>{USER}</UserId>\n      <LogonType>"), "<UserId>HOST\\zoë</UserId>\n      <LogonType>"),
    ] {
        assert!(rewritten.contains(from), "{from}");
        rewritten = rewritten.replace(from, to);
    }
    assert_eq!(task::recognize(&rewritten, USER), Some(definition), "{rewritten}");
}

/// Found with `systemd-analyze verify`.
#[cfg(unix)]
#[test]
fn a_path_that_systemd_cannot_express_is_refused() {
    for end in [" ", r"\"] {
        let config = path(&format!("home/zoë{end}")).join("config.toml");
        assert_eq!(systemd::render(&Definition { config, ..awkward() }), None, "{end:?}");
    }
    for name in ["it's", "a\"b", r"a\b", "a*", "a?", "[a]"] {
        let program = path(name).join("mqttd");
        assert_eq!(systemd::render(&Definition { program, ..awkward() }), None, "{name}");
    }
}
