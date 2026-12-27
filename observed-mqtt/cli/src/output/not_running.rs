//! What to do when there is no `mqttd` to ask.

use std::path::Path;

use observed_mqtt::{Config, ConfigError, Violation, locations};

use super::text::visible;

/// A configuration that works once the address is right.
const EXAMPLE: &str = r##"version = 1

[[profiles]]
id = "home"
url = "mqtt://192.168.1.10:1883"
protocol = "3.1.1"
client_id = "observed-mqtt-home"
subscriptions = [{ filter = "#", qos = 0 }]
"##;

/// Explain why nobody answers at `runtime_dir`, and what comes next, from the
/// configuration in the standard place.
pub fn explain(runtime_dir: &Path) -> String {
    let file = locations::config_file();
    let config = file.as_deref().map(Config::load);
    let standard = locations::runtime_dir().is_some_and(|standard| standard == runtime_dir);
    advise(runtime_dir, standard, file.as_deref().zip(config))
}

fn advise(asked: &Path, standard: bool, found: Option<(&Path, Result<Config, ConfigError>)>) -> String {
    let show = |path: &Path| visible(&path.display().to_string());
    let stopped = "The mqttd service is not running, so no messages are being collected.";
    match found {
        Some((file, Ok(config))) if config.runtime_dir == asked => {
            let brokers: Vec<_> = config.profiles.iter().map(|profile| profile.id.to_string()).collect();
            format!(
                "{stopped}\n\nBrokers set up in {}: {}\n\nStart collecting from them:\n\n    mqttd run",
                show(file),
                brokers.join(", ")
            )
        }
        Some((file, Ok(config))) => format!(
            "No mqttd service is running for {}.\n\nYour configuration, {}, uses another directory. To ask \
             that service, add:\n\n    --runtime-dir {}",
            show(asked),
            show(file),
            show(&config.runtime_dir)
        ),
        _ if !standard && !matches!(&found, Some((_, Err(error))) if *error.violation() != Violation::NotFound) => {
            format!(
                "No mqttd service is running for {}.\n\nStart the one whose configuration names this \
                 runtime_dir:\n\n    mqttd run --config FILE",
                show(asked)
            )
        }
        Some((_, Err(error))) if *error.violation() != Violation::NotFound => format!(
            "{stopped}\n\nIts configuration has a mistake:\n\n    {}\n\nCorrect it, then start the \
             service:\n\n    mqttd run",
            visible(&error.to_string())
        ),
        found => {
            let file = found.map_or_else(|| "a file".to_string(), |(file, _)| show(file));
            let example: String = EXAMPLE
                .lines()
                .map(|line| if line.is_empty() { "\n".to_string() } else { format!("    {line}\n") })
                .collect();
            format!(
                "{stopped}\n\nIt needs at least one MQTT broker to collect from, and none is set up yet.\n\n\
                 1. Describe your broker in {file}:\n\n{example}\n2. Start collecting:\n\n    mqttd run"
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The advice for a configuration file with this text, or for none.
    fn advice(text: Option<&str>, asked: Option<&Path>) -> String {
        let place = tempfile::tempdir().unwrap();
        let file = place.path().join("config.toml");
        if let Some(text) = text {
            std::fs::write(&file, text).unwrap();
        }
        let standard = locations::runtime_dir().unwrap();
        let asked = asked.unwrap_or(&standard);
        let shown = advise(asked, asked == standard, Some((&file, Config::load(&file))));
        shown.replace(&visible(&file.display().to_string()), "FILE")
    }

    #[test]
    fn without_a_broker_it_shows_how_to_add_the_first() {
        let shown = advice(None, None);
        assert!(shown.contains("none is set up yet") && shown.contains("in FILE:"), "{shown}");
        let example: Vec<_> = shown.lines().filter_map(|line| line.strip_prefix("    ")).collect();
        assert_eq!(example.last(), Some(&"mqttd run"));
        // What a reader copies from the screen is a working configuration.
        let copied = example[..example.len() - 1].join("\n");
        assert!(advice(Some(&copied), None).contains("Brokers set up in FILE: home\n"));
    }

    #[test]
    fn a_mistake_in_the_configuration_is_what_to_correct() {
        let shown = advice(Some("version = 2\nprofiles = []\n"), None);
        assert!(shown.contains("FILE:1:") && shown.contains("Correct it"), "{shown}");
    }

    #[test]
    fn a_service_in_another_directory_is_pointed_to() {
        let elsewhere = std::env::temp_dir().join("elsewhere");
        let shown = advice(Some(EXAMPLE), Some(&elsewhere));
        let standard = locations::runtime_dir().unwrap();
        assert!(shown.contains(&format!("--runtime-dir {}", standard.display())), "{shown}");
        let shown = advice(None, Some(&elsewhere));
        assert!(shown.contains(&elsewhere.display().to_string()) && shown.contains("--config FILE"), "{shown}");
    }
}
