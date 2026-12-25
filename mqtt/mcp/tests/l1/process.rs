use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(biscuit_test_harness::bin_exe!("mqtt-mcp")).args(args).output().expect("run mqtt-mcp")
}

#[test]
fn it_identifies_itself() {
    let output = run(&["--version"]);
    assert!(output.status.success());
    let version = String::from_utf8(output.stdout).unwrap();
    assert_eq!(version.trim_end(), concat!("mqtt-mcp ", env!("CARGO_PKG_VERSION")));
}

/// A host reads standard output as protocol frames, so a refusal must not
/// write there.
#[test]
fn it_refuses_to_serve_without_touching_the_protocol_stream() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
}
