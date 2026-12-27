//! The command line, and starting without a session.

use std::process::{Command, Output, Stdio};

fn run(arguments: &[&str]) -> Output {
    let mut command = Command::new(biscuit_test_harness::bin_exe!("mqtt-mcp"));
    command.args(arguments).env_remove("MQTT_RUNTIME_DIR").stdin(Stdio::null());
    command.output().expect("run mqtt-mcp")
}

#[test]
fn it_identifies_itself() {
    let output = run(&["--version"]);
    assert!(output.status.success());
    let version = String::from_utf8(output.stdout).unwrap();
    assert_eq!(version.trim_end(), concat!("mqtt-mcp ", env!("CARGO_PKG_VERSION")));
}

#[test]
fn a_host_that_closes_the_input_at_once_ends_it_quietly() {
    let output = run(&[]);
    assert_eq!((output.status.code(), output.stdout.len()), (Some(0), 0), "{output:?}");
}

/// A host reads standard output as protocol frames, so a usage error must not
/// write there.
#[test]
fn an_unknown_option_is_refused_on_standard_error() {
    for arguments in [
        &["--control-token-file", "token"][..],
        &["--allow-control=yes"],
        &["--log-level", "trace"],
        &["serve"],
    ] {
        let output = run(arguments);
        assert_eq!((output.status.code(), output.stdout.len()), (Some(2), 0), "{output:?}");
        assert!(!output.stderr.is_empty());
    }
}
