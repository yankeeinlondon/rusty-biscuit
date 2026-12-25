//! One missing inclusion is one reported row on every `md` route, and two
//! occurrences that render alike are two rows: routes × constructs × policy.
//!
//! The reference check and composition both meet a missing inclusion;
//! composition recovers it under `--allow missing-transclusions`, and a later
//! policy stop repeats what composition reported. Each construct declares how
//! many occurrences it holds, and every route reports exactly that many
//! reference rows under every policy. Two controls pin the
//! count to the occurrences: creating the targets reports none, and removing
//! one occurrence reports one fewer.

use crate::common;

use common::CliProcessFixture;
use serde_json::Value;

/// One construct: the frontmatter and body of `doc.md`, the `--state` value
/// (`None`: no `--state`), and the other files it needs.
#[derive(Clone, Copy)]
struct Shape {
    frontmatter: &'static str,
    body: &'static str,
    state: Option<&'static str>,
    files: &'static [(&'static str, &'static str)],
    /// Whether `md validate refs` can walk it: composition tolerates a
    /// failing child the reference walk refuses.
    walkable: bool,
}

/// A construct holding `occurrences` missing inclusions, the same construct
/// with one occurrence removed, and the files that fix every occurrence.
struct Construct {
    full: Shape,
    occurrences: usize,
    fewer: Shape,
    fix: &'static [&'static str],
}

#[derive(Clone, Copy, Debug)]
enum Route {
    /// `md compose --output json`.
    Json,
    /// The same, with a `composed` event, through the lifecycle route.
    Lifecycle,
    /// `md compose`'s human report on stderr.
    Human,
    /// `md validate refs --output json`, for a construct no `--state` supplies.
    ValidateRefs,
}

const POLICIES: [&[&str]; 3] = [
    &[],
    &["--allow", "missing-transclusions"],
    &["--allow", "missing-transclusions", "--deny", "transclude/cycle"],
];

const LIFECYCLE: &str = "composed:\n  - stdout: done\n";
const MAP_BODY: &str = "::map items \"i => i\"\n::file ./{{ i }}.md\n::end-map\n";
const CHILD: &[(&str, &str)] = &[("child.md", "::file ./missing.md\n")];
/// A child whose composition fails (it includes itself) after composition
/// recovered its missing inclusions.
const FAILING_CHILD: &[(&str, &str)] =
    &[("child.md", "---\nprologue: ./missing.md\n---\n::file ./missing.md\n\n::file ./child.md\n")];
const FAILING_CHILD_FEWER: &[(&str, &str)] = &[("child.md", "::file ./missing.md\n\n::file ./child.md\n")];
/// A child that tolerates a failing grandchild, which the deny policy then
/// stops it on, after it recovered its missing inclusions.
const STOPPING_CHILD: &[(&str, &str)] = &[
    ("mid.md", "::file ./child.md\n"),
    ("child.md", "---\nprologue: ./missing.md\n---\n::file ./missing.md\n\n::file ./failing.md\n"),
    ("failing.md", "{{ 1 / 0 }}\n"),
];
const STOPPING_CHILD_FEWER: &[(&str, &str)] = &[
    ("mid.md", "::file ./child.md\n"),
    ("child.md", "::file ./missing.md\n\n::file ./failing.md\n"),
    ("failing.md", "{{ 1 / 0 }}\n"),
];
const FAILING_GRANDCHILD: &[(&str, &str)] =
    &[("mid.md", "::file ./child.md\n"), ("child.md", "::file ./missing.md\n\n::file ./child.md\n")];

const fn shape(frontmatter: &'static str, body: &'static str) -> Shape {
    Shape { frontmatter, body, state: None, files: &[], walkable: true }
}

const fn supplied(state: &'static str, files: &'static [(&'static str, &'static str)]) -> Shape {
    Shape { frontmatter: "", body: "Body.\n", state: Some(state), files, walkable: true }
}

/// The reference rows `route` reports for `shape` under `policy`.
fn rows(name: &str, shape: Shape, fixed: &[&str], route: Route, policy: &[&str]) -> Option<usize> {
    if (shape.state.is_some() || !shape.walkable) && matches!(route, Route::ValidateRefs) {
        return None;
    }
    let fixture = CliProcessFixture::named(name);
    for (file, text) in shape.files {
        fixture.write_file(format!("cwd/{file}"), text);
    }
    for file in fixed {
        fixture.write_file(format!("cwd/{file}"), "Present.\n");
    }
    let event = if matches!(route, Route::Lifecycle) { LIFECYCLE } else { "" };
    let document = fixture.write_file(
        "cwd/doc.md",
        &format!("---\ntitle: doc\n{}{event}---\n{}", shape.frontmatter, shape.body),
    );
    let mut command = fixture.command();
    match route {
        Route::ValidateRefs => {
            command.args(["validate", "refs", "--output", "json"]);
        }
        Route::Json | Route::Lifecycle => {
            command.args(["compose", "--output", "json"]).args(policy);
        }
        Route::Human => {
            command.arg("compose").args(policy);
        }
    }
    if let Some(state) = shape.state {
        command.args(["--state", state]);
    }
    let output = command.arg(&document).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let json = || -> Value { serde_json::from_str(&stdout).unwrap_or_else(|_| panic!("{route:?}: {stdout}\n{stderr}")) };
    Some(match route {
        // The reference report's entry, or the combined report's.
        Route::Human => stderr.lines()
            .filter(|line| line.trim_start().starts_with("■ Error: ") && ["(transclude/missing-file)", "(link/missing-file)", "(image/missing-file)"].iter().any(|code| line.ends_with(code)))
            .count(),
        Route::ValidateRefs => json()["issues"].as_array().unwrap().iter()
            .filter(|issue| issue["code"] == "MissingLocalTarget").count(),
        Route::Json | Route::Lifecycle => json()["diagnostics"].as_array().unwrap().iter()
            .filter(|row| row["code"].as_str().is_some_and(|code| matches!(code, "transclude/missing-file" | "link/missing-file" | "image/missing-file")))
            .count(),
    })
}

fn assert_matrix(name: &str, construct: Construct, routes: &[Route]) {
    for &route in routes {
        let policies = match route {
            Route::ValidateRefs => &POLICIES[..1],
            Route::Json | Route::Lifecycle | Route::Human => &POLICIES[..],
        };
        for &policy in policies {
            let cell = format!("{name} {route:?} {policy:?}");
            for (variant, shape, fixed, expected) in [
                ("full", construct.full, &[][..], construct.occurrences),
                ("fewer", construct.fewer, &[][..], construct.occurrences - 1),
                ("fixed", construct.full, construct.fix, 0),
            ] {
                if let Some(count) = rows(name, shape, fixed, route, policy) {
                    assert_eq!(count, expected, "{cell} {variant}: one row per occurrence");
                }
            }
        }
    }
}

macro_rules! matrix {
    ($($name:ident => $construct:expr;)+) => {$(
        mod $name {
            use super::*;

            #[test]
            fn json_and_reference_reports() {
                assert_matrix(stringify!($name), $construct, &[Route::Json, Route::ValidateRefs]);
            }

            #[test]
            fn lifecycle_reports() {
                assert_matrix(stringify!($name), $construct, &[Route::Lifecycle]);
            }

            #[test]
            fn human_reports() {
                assert_matrix(stringify!($name), $construct, &[Route::Human]);
            }
        }
    )+};
}

matrix! {
    authored_section => Construct {
        full: shape("prologue: ./clip.md\n", "Body.\n"),
        occurrences: 1,
        fewer: shape("", "Body.\n"),
        fix: &["clip.md"],
    };
    supplied_section => Construct {
        full: supplied(r#"{"prologue":"./clip.md"}"#, &[]),
        occurrences: 1,
        fewer: shape("", "Body.\n"),
        fix: &["clip.md"],
    };
    repeated_authored_list_entries => Construct {
        full: shape("prologue: [./clip.md, ./clip.md]\n", "Body.\n"),
        occurrences: 2,
        fewer: shape("prologue: [./clip.md]\n", "Body.\n"),
        fix: &["clip.md"],
    };
    repeated_supplied_list_entries => Construct {
        full: supplied(r#"{"prologue":["./clip.md","./clip.md"]}"#, &[]),
        occurrences: 2,
        fewer: supplied(r#"{"prologue":["./clip.md"]}"#, &[]),
        fix: &["clip.md"],
    };
    same_target_in_both_keys => Construct {
        full: shape("prologue: ./clip.md\nepilogue: ./clip.md\n", "Body.\n"),
        occurrences: 2,
        fewer: shape("prologue: ./clip.md\n", "Body.\n"),
        fix: &["clip.md"],
    };
    child_included_twice => Construct {
        full: Shape { files: CHILD, ..shape("", "::file ./child.md\n\n::file ./child.md\n") },
        occurrences: 2,
        fewer: Shape { files: CHILD, ..shape("", "::file ./child.md\n") },
        fix: &["missing.md"],
    };
    child_of_a_supplied_section => Construct {
        full: supplied(r#"{"prologue":"./child.md"}"#, CHILD),
        occurrences: 1,
        fewer: supplied(r#"{"prologue":"./child.md"}"#, &[("child.md", "Child.\n")]),
        fix: &["missing.md"],
    };
    recoveries_in_a_child_that_then_fails => Construct {
        full: Shape { files: FAILING_CHILD, ..shape("", "::file ./child.md\n") },
        occurrences: 2,
        fewer: Shape { files: FAILING_CHILD_FEWER, ..shape("", "::file ./child.md\n") },
        fix: &["missing.md"],
    };
    recoveries_in_a_grandchild_that_then_fails => Construct {
        full: Shape { files: FAILING_GRANDCHILD, ..shape("", "::file ./mid.md\n") },
        occurrences: 1,
        fewer: Shape { files: &[("mid.md", "::file ./child.md\n"), ("child.md", "::file ./child.md\n")], ..shape("", "::file ./mid.md\n") },
        fix: &["missing.md"],
    };
    recoveries_before_a_childs_own_policy_stop => Construct {
        full: Shape { files: STOPPING_CHILD, walkable: false, ..shape("", "::file ./mid.md\n") },
        occurrences: 2,
        fewer: Shape { files: STOPPING_CHILD_FEWER, walkable: false, ..shape("", "::file ./mid.md\n") },
        fix: &["missing.md"],
    };
    map_copies => Construct {
        full: shape(concat!("items: [clip, clip-long, clip]\n", "$schema:\n  items: string[]\n"), MAP_BODY),
        occurrences: 3,
        fewer: shape(concat!("items: [clip, clip-long]\n", "$schema:\n  items: string[]\n"), MAP_BODY),
        fix: &["clip.md", "clip-long.md"],
    };
}
