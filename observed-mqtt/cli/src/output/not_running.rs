//! What to do when there is no `mqttd` to ask.

use std::path::Path;

use observed_mqtt::{Config, ConfigError, Violation, locations};

use super::shell::{quoted, with_config};
use super::text::visible;

/// Explain why nobody answers at `runtime_dir`, and what comes next, from the
/// configuration that the user named or the one in the standard place.
pub fn explain(runtime_dir: &Path, named: Option<&Path>) -> String {
    let file = named.and_then(|file| std::path::absolute(file).ok()).or_else(locations::config_file);
    let config = file.as_deref().map(Config::load);
    let standard = locations::runtime_dir().is_some_and(|standard| standard == runtime_dir);
    advise(runtime_dir, standard, file.as_deref().zip(config))
}

fn advise(asked: &Path, standard: bool, found: Option<(&Path, Result<Config, ConfigError>)>) -> String {
    let stopped = "mqttd is not running, so no messages are being collected.";
    let (file, config) = match found {
        Some((file, Ok(config))) => (Some(file), Some(config)),
        Some((file, Err(error))) if *error.violation() == Violation::NotFound => (Some(file), None),
        Some((file, Err(error))) => {
            let check = with_config("mqttd check", Some(file));
            return format!(
                "{stopped}\n\nIts configuration has a mistake:\n\n    {}\n\nCorrect it, and check it with:\n\n    \
                 {check}\n",
                visible(&error.to_string())
            );
        }
        None => (None, None),
    };
    match &config {
        Some(config) if config.runtime_dir != asked => {
            return format!(
                "No mqttd is running for {}.\n\nThe configuration {} uses another directory. To ask that \
                 service, use:\n\n    --runtime-dir {}\n",
                visible(&asked.display().to_string()),
                quoted(file.unwrap_or(config.path())),
                quoted(&config.runtime_dir)
            );
        }
        None if !standard => {
            return format!(
                "No mqttd is running for {}.\n\nStart the one whose configuration names this \
                 runtime_dir:\n\n    mqttd run --config FILE\n",
                visible(&asked.display().to_string())
            );
        }
        _ => {}
    }
    let profiles = config.map(|config| config.profiles).unwrap_or_default();
    if profiles.is_empty() {
        let add = with_config("mqtt connect --add", file);
        return format!("{stopped}\n\nNo brokers are configured. Add one to start collecting:\n\n    {add}\n");
    }
    let brokers: String = profiles
        .iter()
        .map(|profile| format!("    {}{}\n", profile.id, if profile.enabled { "" } else { " (off)" }))
        .collect();
    let first = if profiles.iter().any(|profile| profile.enabled) {
        String::new()
    } else {
        format!("All of them are off. Turn on the ones to collect from:\n\n    {}\n\n", with_config("mqtt connect", file))
    };
    format!("{stopped}\n\nThese brokers are configured:\n\n{brokers}\n{first}{}", start(file))
}

/// How to start `mqttd` with the configuration `file`.
pub fn start(file: Option<&Path>) -> String {
    format!(
        "Start collecting in this terminal:\n\n    {}\n\nOr in the background, now and whenever you log \
         in:\n\n    {}\n",
        with_config("mqttd run", file),
        with_config("mqttd service install", file)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn broker(enabled: bool) -> String {
        format!(
            "version = 1\n[[profiles]]\nid = 'home'\nenabled = {enabled}\nurl = 'mqtt://192.168.1.10:1883'\n\
             protocol = '3.1.1'\nclient_id = 'c'\nsubscriptions = [{{ filter = '#', qos = 0 }}]\n"
        )
    }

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
        shown.replace(&quoted(&file), "FILE").replace(&visible(&file.display().to_string()), "FILE")
    }

    #[test]
    fn without_a_broker_the_next_step_is_to_add_one() {
        for text in [None, Some("version = 1\nprofiles = []\n")] {
            assert_eq!(
                advice(text, None),
                "mqttd is not running, so no messages are being collected.\n\n\
                 No brokers are configured. Add one to start collecting:\n\n    \
                 mqtt connect --add --config FILE\n"
            );
        }
    }

    #[test]
    fn with_brokers_the_next_step_is_to_start_with_the_same_file() {
        let shown = advice(Some(&broker(true)), None);
        for expected in ["    home\n", "    mqttd run --config FILE\n", "    mqttd service install --config FILE\n"] {
            assert!(shown.contains(expected), "{shown}");
        }
        assert!(!shown.contains("off"), "{shown}");
    }

    #[test]
    fn with_every_broker_off_the_next_step_is_to_turn_one_on() {
        let shown = advice(Some(&broker(false)), None);
        assert!(shown.contains("home (off)") && shown.contains("    mqtt connect --config FILE\n"), "{shown}");
    }

    #[test]
    fn a_mistake_in_the_configuration_is_what_to_correct() {
        let shown = advice(Some("version = 2\nprofiles = []\n"), None);
        assert!(shown.contains("FILE:1:") && shown.contains("mqttd check --config FILE"), "{shown}");
        assert!(!shown.contains("connect --add"), "{shown}");
    }

    #[test]
    fn a_service_in_another_directory_is_pointed_to() {
        let elsewhere = std::env::temp_dir().join("elsewhere");
        let shown = advice(Some(&broker(true)), Some(&elsewhere));
        let standard = locations::runtime_dir().unwrap();
        assert!(shown.contains(&format!("--runtime-dir {}", quoted(&standard))), "{shown}");
        let shown = advice(None, Some(&elsewhere));
        assert!(shown.contains(&elsewhere.display().to_string()) && shown.contains("--config FILE"), "{shown}");
    }
}
