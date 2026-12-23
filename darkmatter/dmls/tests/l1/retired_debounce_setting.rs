//! The retired `diagnostics.debounce_ms` setting: whatever shape a leftover
//! `diagnostics` section takes, in `.dmls.toml` or in the editor's settings,
//! it is ignored without a notice and the other settings beside it apply.

use dmls::config::{CONFIG_FILE_NAME, ConfigSeverity, ConfigSource, ConfigState};
use serde_json::{Value, json};

const DEFAULT_SLOW_MS: u64 = 200;
const CONTROL_SLOW_MS: u64 = 450;
const CONTROL_TOML: &str = "[schema]\nslow_validation_ms = 450\n";

/// A state over a workspace whose `.dmls.toml` holds `toml`. The directory
/// lives as long as the state is used.
fn load(toml: &str) -> (tempfile::TempDir, ConfigState) {
    let temp = tempfile::tempdir().unwrap();
    std::fs::write(temp.path().join(CONFIG_FILE_NAME), toml).unwrap();
    let state = ConfigState::load(vec![temp.path().to_path_buf()], None);
    (temp, state)
}

fn slow_ms(state: &ConfigState) -> u64 {
    state.effective().schema.slow_validation_ms
}

/// The one finding of `state`, a whole-source error from `source`.
fn assert_one_error(state: &ConfigState, source: &ConfigSource, label: &str) {
    let [finding] = state.diagnostics() else { panic!("{label}: {:?}", state.diagnostics()) };
    assert_eq!(finding.severity, ConfigSeverity::Error, "{label}");
    assert_eq!(&finding.source, source, "{label}");
    assert_eq!(finding.key, None, "{label}");
}

/// Every shape the retired section can take in TOML, as the lines to write
/// before the control table.
const TOML_SHAPES: [&str; 12] = [
    // The control: no leftover.
    "",
    "[diagnostics]\ndebounce_ms = 150\n",
    "[diagnostics]\ndebounce_ms = \"fast\"\n",
    "[diagnostics]\ndebounce_ms = true\n",
    "[diagnostics]\ndebounce_ms = -1\n",
    "[diagnostics]\ndebounce_ms = [150]\n",
    "[diagnostics.debounce_ms]\nvalue = 150\n",
    "[diagnostics]\n",
    "diagnostics = {}\n",
    "diagnostics = \"fast\"\n",
    "diagnostics = 150\n",
    "diagnostics = [150]\n",
];

#[test]
fn a_leftover_file_section_is_ignored_in_every_shape() {
    for shape in TOML_SHAPES {
        let (temp, state) = load(&format!("{shape}{CONTROL_TOML}"));
        assert_eq!(slow_ms(&state), CONTROL_SLOW_MS, "{shape:?}");
        assert!(state.diagnostics().is_empty(), "{shape:?}: {:?}", state.diagnostics());
        assert_eq!(state.file_path(), Some(temp.path().join(CONFIG_FILE_NAME).as_path()), "{shape:?}");
    }
}

#[test]
fn a_leftover_editor_section_is_ignored_in_every_shape() {
    let shapes = [
        // The control: no leftover.
        None,
        Some(json!({ "debounce_ms": 150 })),
        Some(json!({ "debounce_ms": "fast" })),
        Some(json!({ "debounce_ms": true })),
        Some(json!({ "debounce_ms": -1 })),
        Some(json!({ "debounce_ms": [150] })),
        Some(json!({ "debounce_ms": { "value": 150 } })),
        Some(json!({ "debounce_ms": null })),
        Some(json!({})),
        Some(json!("fast")),
        Some(json!(150)),
        Some(json!([150])),
        Some(Value::Null),
    ];
    for shape in shapes {
        let mut section = json!({ "schema": { "slow_validation_ms": CONTROL_SLOW_MS } });
        if let Some(shape) = &shape {
            section["diagnostics"] = shape.clone();
        }
        // Wrapped in `dmls`, and as the bare section object.
        for settings in [json!({ "dmls": section }), section.clone()] {
            let mut state = ConfigState::load(Vec::new(), None);
            state.apply_client_settings(settings.clone());
            assert_eq!(slow_ms(&state), CONTROL_SLOW_MS, "{settings}");
            assert!(state.diagnostics().is_empty(), "{settings}: {:?}", state.diagnostics());
        }
    }
}

/// Retiring the key does not loosen the file's syntax.
#[test]
fn a_malformed_file_holding_the_leftover_key_is_still_an_error() {
    for toml in [
        format!("[diagnostics]\ndebounce_ms = 150\ndebounce_ms = 300\n{CONTROL_TOML}"),
        format!("[diagnostics]\ndebounce_ms = 150\n{CONTROL_TOML}trailing garbage\n"),
    ] {
        let (temp, state) = load(&toml);
        assert_eq!(slow_ms(&state), DEFAULT_SLOW_MS, "{toml}");
        assert_one_error(&state, &ConfigSource::File(temp.path().join(CONFIG_FILE_NAME)), &toml);
    }
}

/// A leftover key does not hide an error in a supported setting beside it.
#[test]
fn an_invalid_setting_beside_the_leftover_key_is_still_an_error() {
    let toml = "[diagnostics]\ndebounce_ms = 150\n[schema]\nslow_validation_ms = \"x\"\n";
    let (temp, state) = load(toml);
    assert_eq!(slow_ms(&state), DEFAULT_SLOW_MS);
    assert_one_error(&state, &ConfigSource::File(temp.path().join(CONFIG_FILE_NAME)), "file");

    let (_temp, mut state) = load(CONTROL_TOML);
    state.apply_client_settings(json!({ "dmls": {
        "diagnostics": { "debounce_ms": 150 },
        "schema": { "slow_validation_ms": "x" }
    } }));
    assert_eq!(slow_ms(&state), CONTROL_SLOW_MS, "the file layer stays");
    assert_one_error(&state, &ConfigSource::EditorSettings, "editor");
}
