//! The files in `observed-mqtt/deploy`. `just test-real` tests the image itself, on a
//! host that has a container engine.

use std::path::Path;
use std::time::Duration;

use serde_json::Value;

use crate::process::mqttd;

fn seconds(text: &str) -> Duration {
    Duration::from_secs(text.strip_suffix('s').unwrap().parse().unwrap())
}

fn service(compose: &str) -> Value {
    let file: Value = serde_yaml_ng::from_str(compose).unwrap();
    assert_eq!(file["services"].as_object().unwrap().len(), 1);
    file["services"]["mqtt-history"].clone()
}

#[test]
fn the_image_builds_with_the_toolchain_of_the_workspace_and_pinned_images() {
    let dockerfile = include_str!("../../../deploy/Dockerfile");
    let toolchain: toml::Table = toml::from_str(include_str!("../../../../rust-toolchain.toml")).unwrap();
    let version = toolchain["toolchain"]["channel"].as_str().unwrap();
    assert!(dockerfile.contains(&format!("library/rust:{version}-")), "the image does not build with {version}");

    let mut stages: Vec<&str> = Vec::new();
    for line in dockerfile.lines().filter_map(|line| line.strip_prefix("FROM ")) {
        let (image, stage) = line.split_once(" AS ").unwrap();
        assert!(stages.contains(&image) || image.contains("@sha256:"), "{image} can change");
        stages.push(stage);
    }
    assert_eq!(stages.last(), Some(&"runtime"), "a build without a target makes the shipped image");
}

#[test]
fn the_container_is_confined_and_stops_cleanly() {
    let service = service(include_str!("../../../deploy/compose.yaml"));
    assert_eq!(service["user"], "10001:10001");
    assert_eq!(service["read_only"], true);
    assert_eq!(service["cap_drop"], serde_json::json!(["ALL"]));
    assert_eq!(service["security_opt"], serde_json::json!(["no-new-privileges:true"]));
    for open in ["ports", "expose", "privileged", "network_mode", "devices", "environment", "tty"] {
        assert!(service.get(open).is_none(), "{open}");
    }
    for mount in service["volumes"].as_array().unwrap() {
        let target = mount["target"].as_str().unwrap();
        let writable = ["/data", "/exports"].contains(&target);
        assert_eq!(mount["read_only"] == true, !writable, "{target}");
        assert!(!mount["source"].as_str().unwrap().contains("docker.sock"));
    }
    for mount in service["tmpfs"].as_array().unwrap() {
        assert!(mount.as_str().unwrap().contains(":uid=10001,gid=10001,mode=0700,"), "{mount}");
    }

    // The daemon's own limit has to run out first.
    let help = mqttd(&["run", "--help"]).output().unwrap();
    let help = String::from_utf8(help.stdout).unwrap();
    let limit = help.split("[default: ").find_map(|part| part.split(']').next().filter(|value| value.ends_with('s')));
    assert!(seconds(service["stop_grace_period"].as_str().unwrap()) > seconds(limit.unwrap()));
}

/// The guide has people keep passwords beside `compose.yaml`, in a checkout.
#[test]
fn what_an_installation_keeps_in_the_checkout_enters_neither_git_nor_a_build() {
    let service = service(include_str!("../../../deploy/compose.yaml"));
    let git = include_str!("../../../deploy/.gitignore");
    let build = include_str!("../../../deploy/Dockerfile.dockerignore");
    let own = service["volumes"].as_array().unwrap().iter().filter_map(|mount| mount["source"].as_str()?.strip_prefix("./"));
    let own: Vec<&str> = own.collect();
    assert!(own.contains(&"secrets"), "{own:?}");
    for path in own {
        assert!(git.lines().any(|line| line.trim_matches('/') == path), "{path} can be committed");
        assert!(build.lines().any(|line| line == format!("observed-mqtt/deploy/{path}")), "{path} is sent to the build");
    }
}

/// The example needs only its two password files.
#[test]
fn the_example_configuration_passes_the_check() {
    let example = include_str!("../../../deploy/config.example.toml");
    let site = tempfile::tempdir().unwrap();
    let secrets = site.path().join("secrets");
    std::fs::create_dir(&secrets).unwrap();
    // A literal TOML string, for the backslashes of a Windows path.
    let text = ["venice", "london"].iter().fold(example.to_string(), |text, name| {
        let there = format!("\"/run/secrets/{name}\"");
        assert!(text.contains(&there));
        text.replace(&there, &format!("'{}'", secrets.join(name).display()))
    });
    let config = site.path().join("config.toml");
    std::fs::write(&config, text).unwrap();
    let check = |config: &Path| {
        let output = mqttd(&["check", "--config", config.to_str().unwrap()]).output().unwrap();
        (output.status.code(), String::from_utf8(output.stderr).unwrap())
    };
    let (code, message) = check(&config);
    assert_eq!(code, Some(1));
    assert!(message.contains("profiles[0].password_file"), "{message}");
    for name in ["venice", "london"] {
        std::fs::write(secrets.join(name), "synthetic\n").unwrap();
    }
    let (code, message) = check(&config);
    assert_eq!(code, Some(0), "{message}");
    assert!(message.contains("2 profiles"), "{message}");
}
