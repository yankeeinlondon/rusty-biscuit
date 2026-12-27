//! The command line itself. Nothing here reaches a daemon.

use crate::command::{Ran, command, finish, mqtt};

const HISTORY: [&str; 4] = ["history", "--profile", "venice", "a"];

fn refused(arguments: &[&str]) -> String {
    let ran = mqtt(None, arguments);
    assert_eq!((ran.code, ran.stdout.as_str()), (Some(2), ""), "{arguments:?}: {ran:?}");
    ran.stderr
}

#[test]
fn it_identifies_itself() {
    let version = concat!("mqtt ", env!("CARGO_PKG_VERSION"), "\n").to_string();
    let expected = Ran { code: Some(0), stdout: version, stderr: String::new() };
    assert_eq!(mqtt(None, &["--version"]), expected);
}

#[test]
fn a_command_is_required() {
    refused(&[]);
    assert!(refused(&["--output", "json"]).contains("a command is required"));
}

/// Data mode does not change how a usage error is reported.
#[test]
fn an_unusable_argument_is_named_before_anything_is_asked() {
    for (more, reason) in [
        (&["--since", "0m"][..], "must be a duration such as 15m"),
        (&["--since", "2026-12-24T02:00:00"], "RFC 3339 time with an offset"),
        (&["--since", "2999-01-01T00:00:00Z"], "--since must be in the past"),
        (&["--since", "1h", "--until", "2h"], "--until must be later than since"),
        (&["--limit", "0"], "must be between 1 and 200"),
        (&["--limit", "201"], "must be between 1 and 200"),
        (&["--limit", "many"], "must be between 1 and 200"),
        (&["--cursor", "not a cursor"], "is not a cursor this service issued"),
        (&["--output", "text"], "possible values: terminal, plain, markdown"),
        (&["--width", "0"], "less than one column"),
        (&["--json"], "unexpected argument"),
    ] {
        let arguments = [&HISTORY[..], &["--output", "json"][..usize::from(more[0] != "--output") * 2], more].concat();
        let stderr = refused(&arguments);
        assert!(stderr.contains(reason), "{more:?}: {stderr}");
    }
}

#[test]
fn names_filters_and_bounds_follow_the_rules_of_the_library() {
    for (arguments, reason) in [
        (&["history", "a"][..], "--profile <ID>"),
        (&["history", "--profile", "Venice", "a"], "1 to 32 characters"),
        (&["history", "--profile", "venice", "a/#"], "must not contain the wildcards"),
        (&["latest", "--profile", "venice", "a/#/b"], "# must be the whole last filter level"),
        (&["latest", "--profile", "venice", "$share/g/a"], "shared and exclusive"),
        (&["topics", "--profile", "venice", "--depth", "33"], "must be between 1 and 32"),
        (&["message", "--profile", "venice", "007"], "must be a message ID"),
        (&["message", "--profile", "venice", "7", "--length", "131073"], "must be between 1 and 131072"),
        (&["message", "--profile", "venice", "7", "--length", "1", "--save-to", "f"], "cannot be used with"),
        (&["watch", "--profile", "venice", "#", "--count", "101"], "must be between 1 and 100"),
        (&["watch", "--profile", "venice", "#", "--timeout", "31s"], "must be between 1 and 30"),
        (&["search", "--profile", "venice", ""], "a value is required"),
        (&["search", "--profile", "venice", "on", "--since", "1h"], "--since requires scope history"),
        (&["silent", "--profile", "venice", "#"], "--since <TIME>"),
        (&["export", "--profile", "venice", "a", "--to", "a.json"], "must end in .jsonl or .csv"),
        (&["export", "--profile", "venice", "a"], "--to <FILE>"),
        (&["publish", "--profile", "venice", "a", "--payload", "on", "--control-token-file", "t"], "unexpected argument"),
        (&["publish", "--profile", "venice", "a"], "--payload <TEXT>"),
        (&["status", "--control-token-file", "t"], "unexpected argument"),
        (&["status", "--request-id", "latest"], "--request-id"),
    ] {
        let stderr = refused(arguments);
        assert!(stderr.contains(reason), "{arguments:?}: {stderr}");
    }
}

#[test]
fn a_width_from_the_environment_is_checked_when_it_is_used() {
    let run = |output: &str| {
        let mut command = command(None, &["status", "--output", output, "--runtime-dir", "missing"]);
        command.env("OUTPUT_COLUMNS", "wide");
        finish(command)
    };
    assert_eq!(run("plain").code, Some(2));
    // A data format has no width.
    assert_eq!(run("json").code, Some(1));
}

/// The commands of the documentation parse; there is only no one to answer.
#[test]
fn every_documented_example_is_a_valid_command() {
    let missing = tempfile::tempdir().unwrap();
    let to = missing.path().join("kitchen.jsonl");
    for arguments in [
        &["connections"][..],
        &["topics", "--profile", "venice", "--prefix", "zigbee2mqtt/", "--depth", "2"],
        &["latest", "--profile", "venice", "ratgdo/#"],
        &["history", "--profile", "venice", "zigbee2mqtt/kitchen", "--since", "15m", "--limit", "20"],
        &["watch", "--profile", "venice", "zigbee2mqtt/+", "--count", "5", "--timeout", "15s"],
        &["silent", "--profile", "venice", "zigbee2mqtt/#", "--since", "6h"],
        &["gaps", "--profile", "venice", "--since", "24h"],
        &["export", "--profile", "venice", "zigbee2mqtt/kitchen", "--since", "1h", "--to", to.to_str().unwrap()],
    ] {
        let arguments = [arguments, &["--output", "json"]].concat();
        let ran = mqtt(Some(&missing.path().join("run")), &arguments);
        assert_eq!(ran.code, Some(1), "{arguments:?}: {ran:?}");
        assert_eq!(ran.json()["error"]["code"], "mqtt.daemon.unavailable", "{arguments:?}");
    }
    assert_eq!(missing.path().read_dir().unwrap().count(), 0, "nothing was created");
}

#[test]
fn help_describes_each_command_on_standard_output() {
    let help = mqtt(None, &["--help"]);
    assert_eq!((help.code, help.stderr.as_str()), (Some(0), ""));
    for name in observed_mqtt::wire::Operation::ALL.iter().filter_map(|operation| operation.cli_name()) {
        let listed = help.stdout.lines().any(|line| line.trim_start().split(' ').next() == Some(name));
        assert!(listed, "{name}: {}", help.stdout);
    }
    let history = mqtt(None, &["history", "--help"]).stdout;
    assert!(history.contains("Usage: mqtt history") && history.contains("[default: 1h]"), "{history}");
}

#[test]
fn completions_print_the_script_a_shell_asks_for() {
    for (shell, marker) in [
        ("bash", "complete"),
        ("zsh", "#compdef mqtt"),
        ("fish", "complete --keep-order"),
        ("elvish", "edit:completion:arg-completer[mqtt]"),
        ("powershell", "Register-ArgumentCompleter"),
    ] {
        let script = mqtt(None, &["completions", shell]);
        assert_eq!((script.code, script.stderr.as_str()), (Some(0), ""), "{shell}");
        assert!(script.stdout.contains(marker), "{shell}: {}", script.stdout);
        assert_eq!(mqtt(None, &["--completions", shell]), script);
    }
    refused(&["--completions", "bash", "status"]);
    refused(&["completions", "tcsh"]);
}

/// What a shell does when Tab is pressed after `words`.
fn complete(words: &[&str]) -> Vec<String> {
    let mut command = command(None, &[&["--", "mqtt"], words].concat());
    command.env("COMPLETE", "fish").env("_CLAP_COMPLETE_INDEX", words.len().to_string());
    let ran = finish(command);
    ran.stdout.lines().map(|line| line.split('\t').next().unwrap().to_string()).collect()
}

#[test]
fn tab_completes_commands_and_fixed_values() {
    assert_eq!(complete(&["his"]), ["history"]);
    assert_eq!(complete(&["status", "--output", "js"]), ["json", "json5"]);
    assert_eq!(complete(&["search", "--scope", ""]), ["latest", "history"]);
}
