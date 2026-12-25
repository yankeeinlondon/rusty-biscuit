//! Wiring of `capture begin` and `capture finish`: one bound session
//! printed before launch, and the usage refusals (exit 2). What a capture
//! records is proven in the library's `capture` tests.

use crate::producers::{Host, stderr};

fn plan(host: &Host) -> std::path::PathBuf {
    let path = host.path("plan.json");
    let plan = serde_json::json!({
        "schema_version": 10,
        "head": host.head,
        "cells": [{"package": "alpha", "environment": "ubuntu-latest", "gate": "L1", "reusable": true}],
    });
    std::fs::write(&path, plan.to_string()).expect("plan");
    path
}

fn begin_args<'a>(plan: &'a str, checkout: &'a str, staging: &'a str, cell: &'a str) -> Vec<&'a str> {
    vec![
        "capture", "begin", "--plan", plan, "--cell", cell, "--mode", "native", "--checkout", checkout, "--isolation",
        "disposable-checkout", "--staging", staging,
    ]
}

#[test]
fn begin_prints_the_session_and_its_preflight_before_launch() {
    let host = Host::new();
    let (plan, repo, staging) = (plan(&host), host.repo(), host.path("staging"));
    let output = host.run(&begin_args(
        &plan.display().to_string(),
        &repo.display().to_string(),
        &staging.display().to_string(),
        "alpha/ubuntu-latest/L1",
    ));

    assert_eq!(output.status.code(), Some(0), "{}", stderr(&output));
    let printed: serde_json::Value = serde_json::from_slice(&output.stdout).expect("one JSON document");
    let session = printed["session"].as_str().expect("session");
    assert_eq!(session.len(), 64);
    assert_eq!(printed["cells"], serde_json::json!(["alpha/ubuntu-latest/L1"]));
    assert_eq!(printed["mode"], "native");
    let preflight = stderr(&output);
    assert!(preflight.contains("capture: cells alpha/ubuntu-latest/L1\ncapture: mode native\n"), "{preflight}");
    assert!(
        preflight.contains("capture: reusable") != preflight.contains("capture: smoke: "),
        "reusable or smoke, never both: {preflight}"
    );
    assert!(staging.join("session.json").is_file());
}

#[test]
fn usage_errors_exit_2_before_anything_is_written() {
    let host = Host::new();
    let (plan, repo, staging) = (plan(&host), host.repo(), host.path("staging"));
    let unknown = host.run(&begin_args(
        &plan.display().to_string(),
        &repo.display().to_string(),
        &staging.display().to_string(),
        "alpha/nowhere/L1",
    ));
    assert_eq!(unknown.status.code(), Some(2), "{}", stderr(&unknown));
    assert!(!staging.exists());

    let finish = host.run(&[
        "capture", "finish", "--staging", &staging.display().to_string(), "--session", &"0".repeat(64), "--run-root",
        &host.path("run").display().to_string(), "--outcome", "completed", "--rust", "1.97.1", "--target",
        "x86_64-unknown-linux-gnu", "--profile", "test", "--linker", "cc", "--branch", "refs/heads/feature", "--repo",
        &repo.display().to_string(),
    ]);
    assert_eq!(finish.status.code(), Some(2), "{}", stderr(&finish));
    assert!(stderr(&finish).contains("session.json"), "a session that was never begun: {}", stderr(&finish));
}
