//! A dry run reports one row per occurrence of a missing inclusion:
//! routes × constructs × policy.
//!
//! The reference walk and the preview (retried past the missing inclusion)
//! both meet each occurrence. Every cell declares how many occurrences its
//! construct holds and expects exactly that many reference rows, whether the
//! prompt refuses the inclusion or tolerates it (`ignore_invalid: true`).
//! Removing one occurrence reports one fewer, and creating the targets
//! reports none.

use std::fs;

use serde_json::Value;

use crate::common::CliProcessFixture;

const MAP: &str = "items: [clip, clip-long, clip]\n$schema:\n  items: string[]\n";
const FEWER_MAP: &str = "items: [clip, clip-long]\n$schema:\n  items: string[]\n";
const MAP_BODY: &str = "::map items \"i => i\"\n::file ./{{ i }}.md\n::end-map\n";
const CHILD_TWICE: &str = "::file ./child.md\n\n::file ./child.md\n";

/// A construct's prompt frontmatter and body, its count, the same construct
/// with one occurrence removed, and the files that fix every occurrence.
struct Construct {
    full: (&'static str, &'static str),
    occurrences: usize,
    fewer: (&'static str, &'static str),
    fix: &'static [&'static str],
}

#[derive(Clone, Copy, Debug)]
enum Route {
    /// `claudine compose doc.md`.
    Compose,
    /// A sequence task naming an inline prompt, whose body is generated
    /// from its `prompt:` value.
    TaskInlinePrompt,
}

fn construct(name: &str) -> Construct {
    match name {
        "list" => Construct {
            full: ("prologue: [./clip.md, ./clip.md]\n", "Body.\n"),
            occurrences: 2,
            fewer: ("prologue: [./clip.md]\n", "Body.\n"),
            fix: &["clip.md"],
        },
        "both_keys" => Construct {
            full: ("prologue: ./clip.md\nepilogue: ./clip.md\n", "Body.\n"),
            occurrences: 2,
            fewer: ("prologue: ./clip.md\n", "Body.\n"),
            fix: &["clip.md"],
        },
        "child_twice" => Construct {
            full: ("", CHILD_TWICE),
            occurrences: 2,
            fewer: ("", "::file ./child.md\n"),
            fix: &["missing.md"],
        },
        "map" => Construct { full: (MAP, MAP_BODY), occurrences: 3, fewer: (FEWER_MAP, MAP_BODY), fix: &["clip.md", "clip-long.md"] },
        _ => unreachable!(),
    }
}

/// The reference rows `route`'s dry run reports for the prompt
/// `(frontmatter, body)`, with `fixed` created.
fn rows(route: Route, tolerates: bool, (frontmatter, body): (&str, &str), fixed: &[&str]) -> usize {
    let fixture = CliProcessFixture::named("dry-run-occurrence-matrix");
    let claude = fixture.bin_dir().join(format!("claude{}", std::env::consts::EXE_SUFFIX));
    fs::write(&claude, "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let cwd = fixture.cwd();
    // Text beside the inclusions, so a tolerated miss leaves a prompt.
    let body = format!("Visible.\n\n{body}");
    let body = body.as_str();
    let policy = if tolerates { "ignore_invalid: true\n" } else { "" };
    let child_policy = if tolerates { "---\nignore_invalid: true\n---\n" } else { "" };
    fs::write(cwd.join("child.md"), format!("{child_policy}::file ./missing.md\n")).unwrap();
    for file in fixed {
        fs::write(cwd.join(file), "Present.\n").unwrap();
    }
    let args = match route {
        Route::Compose => {
            fs::write(cwd.join("doc.md"), format!("---\nagent: claude\n{policy}{frontmatter}---\n{body}")).unwrap();
            ["compose", "doc.md"]
        }
        Route::TaskInlinePrompt => {
            let prompt = serde_json::to_string(body).unwrap();
            fs::write(cwd.join("notes.md"), format!("---\nagent: claude\n{policy}{frontmatter}prompt: {prompt}\n---\n")).unwrap();
            fs::write(cwd.join("seq.yaml"), "kind: sequence\nagent: claude\nsequence:\n  - name: write\n    prompt: ./notes.md\n").unwrap();
            ["sequence", "seq.yaml"]
        }
    };
    let output = fixture.command().args(args).args(["--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let report: Value = serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("not JSON:\n{stdout}"));
    let count = report["diagnostics"].as_array().unwrap().iter()
        .filter(|row| row["code"].as_str().is_some_and(|code| code.starts_with("dm.reference.")))
        .count();
    let status = if count == 0 { 0 } else if tolerates { 1 } else { 2 };
    assert_eq!(output.status.code(), Some(status), "{report:#}");
    count
}

#[derive(Debug, Clone, Copy)]
enum Variation {
    Full,
    Fewer,
    Fixed,
}

fn assert_cell(name: &str, route: Route, tolerates: bool, variation: Variation) {
    let construct = construct(name);
    let (prompt, fixed, expected) = match variation {
        Variation::Full => (construct.full, &[][..], construct.occurrences),
        Variation::Fewer => (construct.fewer, &[][..], construct.occurrences - 1),
        Variation::Fixed => (construct.full, construct.fix, 0),
    };
    let count = rows(route, tolerates, prompt, fixed);
    assert_eq!(count, expected, "{name} {route:?} tolerates={tolerates} {variation:?}: one row per occurrence");
}

macro_rules! matrix {
    ($($test:ident: $name:literal, $route:ident, $tolerates:literal;)+) => {$(
        mod $test {
            use super::*;

            #[test]
            fn full() {
                assert_cell($name, Route::$route, $tolerates, Variation::Full);
            }

            #[test]
            fn fewer() {
                assert_cell($name, Route::$route, $tolerates, Variation::Fewer);
            }

            #[test]
            fn fixed() {
                assert_cell($name, Route::$route, $tolerates, Variation::Fixed);
            }
        }
    )+};
}

matrix! {
    compose_list: "list", Compose, false;
    compose_list_tolerated: "list", Compose, true;
    compose_both_keys: "both_keys", Compose, false;
    compose_both_keys_tolerated: "both_keys", Compose, true;
    compose_child_twice: "child_twice", Compose, false;
    compose_child_twice_tolerated: "child_twice", Compose, true;
    compose_map: "map", Compose, false;
    compose_map_tolerated: "map", Compose, true;
    inline_task_list: "list", TaskInlinePrompt, false;
    inline_task_list_tolerated: "list", TaskInlinePrompt, true;
    inline_task_both_keys: "both_keys", TaskInlinePrompt, false;
    inline_task_both_keys_tolerated: "both_keys", TaskInlinePrompt, true;
    inline_task_child_twice: "child_twice", TaskInlinePrompt, false;
    inline_task_child_twice_tolerated: "child_twice", TaskInlinePrompt, true;
    inline_task_map: "map", TaskInlinePrompt, false;
    inline_task_map_tolerated: "map", TaskInlinePrompt, true;
}
