//! `just test-l3` starts here without asking, because no test of this area
//! reaches the desktop of whoever runs it. This keeps that true.

use std::fs;

use test_toolkit::test_layout::collect_test_sources;

/// Whatever raises a window or presses keys in the user's own session. Each is
/// in two parts, so that this file does not contain it.
const TAKES_FOCUS: [&str; 5] = [
    concat!("SpawnVisibility::", "Foreground"),
    concat!("focus_spawned", "_pane"),
    concat!("cliclick", "::"),
    concat!("xdotool", "::"),
    concat!("win_input", "::"),
];

#[test]
fn no_test_of_this_area_takes_the_focus() {
    let package = biscuit_test_harness::manifest_dir!();
    let mut scanned = Vec::new();
    for entry in fs::read_dir(package.parent().unwrap()).unwrap() {
        let entry = entry.unwrap();
        if !entry.path().join("tests").is_dir() {
            continue;
        }
        for (file, source) in collect_test_sources(&entry.path()).unwrap() {
            let file = format!("{}/{file}", entry.file_name().display());
            for api in TAKES_FOCUS {
                assert!(!source.contains(api), "{file} uses {api}; press keys with `XvfbKitty` instead");
            }
            scanned.push(file);
        }
    }
    for expected in ["cli/tests/level3/level3_setup_keys.rs", "lib/tests/common/broker.rs"] {
        assert!(scanned.iter().any(|file| file == expected), "{expected} was not scanned");
    }
}
