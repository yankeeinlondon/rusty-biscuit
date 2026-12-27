//! Commands that a person can copy into their shell.

use std::path::Path;

use observed_mqtt::locations;

use super::text::visible;

/// `text` as one word of a command line.
///
/// Windows has two common shells. Double quotes work in both, except that
/// PowerShell replaces variables in them.
fn quoted_for(text: &str, windows: bool) -> String {
    let is_plain = |c: char| {
        c.is_alphanumeric() || matches!(c, '/' | '.' | '-' | '_' | ':' | '+' | '@' | ',') || (windows && c == '\\')
    };
    let needs_quotes = text.is_empty() || !text.chars().all(is_plain) || (windows && text.contains([',', '@']));
    match (needs_quotes, windows) {
        (false, _) => text.to_string(),
        (true, false) => format!("'{}'", text.replace('\'', r"'\''")),
        (true, true) if text.contains(['$', '`']) => format!("'{}'", text.replace('\'', "''")),
        (true, true) => format!("\"{text}\""),
    }
}

pub fn quoted(path: &Path) -> String {
    visible(&quoted_for(&path.display().to_string(), cfg!(windows)))
}

/// `command`, with the option that selects `config` unless that is the one in
/// the standard place.
pub fn with_config(command: &str, config: Option<&Path>) -> String {
    match config {
        Some(config) if locations::config_file().as_deref() != Some(config) => {
            format!("{command} --config {}", quoted(config))
        }
        _ => command.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::quoted_for;

    #[test]
    fn a_path_is_one_word_that_the_shell_leaves_alone() {
        for (text, unix) in [
            ("/etc/mqtt.toml", "/etc/mqtt.toml"),
            ("/a b/c", "'/a b/c'"),
            ("/a'b$HOME", r"'/a'\''b$HOME'"),
            ("~/x", "'~/x'"),
            ("a;rm", "'a;rm'"),
            ("", "''"),
        ] {
            assert_eq!(quoted_for(text, false), unix);
        }
        for (text, windows) in [
            (r"C:\mqtt\c.toml", r"C:\mqtt\c.toml"),
            (r"C:\Program Files\c.toml", r#""C:\Program Files\c.toml""#),
            (r"C:\a&b\c.toml", r#""C:\a&b\c.toml""#),
            (r"C:\it's $5\c.toml", r"'C:\it''s $5\c.toml'"),
        ] {
            assert_eq!(quoted_for(text, true), windows);
        }
    }
}
