//! Every `md compose` check after `initialize` judges the one post-initialize
//! state (`commands/compose/initialized.rs`, `Initialized`). The checks take
//! it by type; this guard keeps the lifecycle host from rebuilding it from
//! the bootstrap request or handing a check the request `initialize` ran
//! under, the shape of every earlier stale-state defect.

use std::path::Path;

fn source(relative: &str) -> String {
    let path = biscuit_test_harness::manifest_dir!().join("src/commands").join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

/// The text of `fn name` in `text`, from its signature to the next item at
/// the same indentation.
fn function_body<'a>(text: &'a str, name: &str) -> &'a str {
    let start = text.find(&format!("fn {name}(")).unwrap_or_else(|| panic!("`fn {name}` is gone; update this guard"));
    let rest = &text[start..];
    let end = rest.find("\n    }\n").map_or(rest.len(), |end| end + "\n    }\n".len());
    &rest[..end]
}

#[test]
fn the_lifecycle_host_judges_only_the_post_initialize_state() {
    let host = source("compose/lifecycle.rs");
    // A lifecycle run always ran `initialize` before preparing.
    assert!(
        !host.contains("Initialized::without_initialize"),
        "the lifecycle host must form its state with `Initialized::after_initialize`"
    );
    assert_eq!(
        host.matches("Initialized::after_initialize(").count(),
        1,
        "the lifecycle host forms the post-initialize state exactly once"
    );
    // Preparation reads the state it is given, never the bootstrap request.
    let prepare = function_body(&host, "try_prepare");
    assert!(
        !prepare.contains("self.bootstrap"),
        "`try_prepare` must read the `Initialized` state, not the bootstrap request:\n{prepare}"
    );
}

#[test]
fn initializer_values_become_data_in_one_place() {
    let src = biscuit_test_harness::manifest_dir!().join("src");
    let mut found = Vec::new();
    visit(&src, &mut |path, text| {
        if path.ends_with(Path::new("commands/compose/initialized.rs")) {
            return;
        }
        for (number, line) in text.lines().enumerate() {
            if line.contains("with_data_overrides") {
                found.push(format!("{}:{}: {}", path.strip_prefix(&src).unwrap().display(), number + 1, line.trim()));
            }
        }
    });
    assert!(
        found.is_empty(),
        "install initializer values through `Initialized::after_initialize`:\n{}",
        found.join("\n")
    );
}

fn visit(dir: &Path, each: &mut impl FnMut(&Path, &str)) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            visit(&path, each);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            each(&path, &std::fs::read_to_string(&path).unwrap());
        }
    }
}
