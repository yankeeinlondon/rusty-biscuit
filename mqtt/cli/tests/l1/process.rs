use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(biscuit_test_harness::bin_exe!("mqtt")).args(args).output().expect("run mqtt")
}

#[test]
fn it_identifies_itself() {
    let output = run(&["--version"]);
    assert!(output.status.success());
    let version = String::from_utf8(output.stdout).unwrap();
    assert_eq!(version.trim_end(), concat!("mqtt ", env!("CARGO_PKG_VERSION")));
}

#[test]
fn a_bare_invocation_is_a_usage_error() {
    let output = run(&[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}
