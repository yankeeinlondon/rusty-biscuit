//! A misspelled `current` member (`current.claudine_pidd`) reaches every
//! lifecycle handler that runs for it as `composition.unknown_current_member`
//! with the full dotted path in `err.detail.path`, whichever site read it:
//! a guard, an action, a `with:` value, a loop control, a `prep` target's
//! body, directive condition, or collection callback.
//!
//! Each site has a typo case and a valid control. The handlers record
//! `<event> <err.code> <err.detail.path>` with `append_line`, and `finalize`
//! records the same when it has an `err`, so the trace also pins which events
//! ran for the failure, and that each ran once. The provider is the compiled
//! `claudine-fake-goose`, installed as `goose`; a shell task runs the compiled
//! argv recorder, which writes `ran.txt`.

use std::fs;

use crate::common::CliProcessFixture;

const TYPO: &str = "current.claudine_pidd";
const VALID: &str = "current.claudine_pid";

/// The handler events every document carries: both failure routes record
/// what they saw, and `finalize` marks the end.
const HANDLERS: &str = "failure:\n  - append_line: [trace.log, \"failure {{ err.code }} {{ err.detail.path }}\"]\n\
blocked:\n  - append_line: [trace.log, \"blocked {{ err.code }} {{ err.detail.path }}\"]\n\
finalize:\n  - when: err\n    then:\n      - append_line: [trace.log, \"finalize {{ err.code }} {{ err.detail.path }}\"]\n    else:\n      - append_line: [trace.log, finalize]\n";

/// How `claudine` runs a site's first file.
#[derive(Clone, Copy)]
enum Route {
    Compose,
    Sequence,
}

struct Outcome {
    status: Option<i32>,
    stderr: String,
    trace: Vec<String>,
    /// Whether the site's own effect (`ran.txt`) happened.
    ran: bool,
}

fn run(name: &str, route: Route, files: &[(&str, String)]) -> Outcome {
    let fixture = CliProcessFixture::named(name);
    fixture.install_fake_provider("goose");
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
        fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the recorder fixture binary is built with `test-fixtures`");
    for (path, text) in files {
        fs::write(fixture.cwd().join(path), text).unwrap();
    }
    let args: &[&str] = match route {
        Route::Compose => &["compose", "--goose", "--yolo"],
        Route::Sequence => &["sequence", "--goose", "--yolo"],
    };
    let output = fixture
        .command()
        .env("PROVIDER_MARKER", fixture.cwd().join("launches.txt"))
        .env(test_toolkit::argv_recorder::ARGV_RECORDER_FILE, fixture.cwd().join("ran.txt"))
        .args(args)
        .arg(files[0].0)
        .output()
        .unwrap();
    Outcome {
        status: output.status.code(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        trace: fs::read_to_string(fixture.cwd().join("trace.log"))
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect(),
        ran: fixture.cwd().join("ran.txt").exists(),
    }
}

/// Which events a typo's failure reaches.
#[derive(Clone, Copy)]
enum Reaches {
    /// `failure` or `blocked`, then `finalize`, both with its `err`.
    Handler(&'static str),
    /// Only `finalize`: a terminal event's failure fires no `failure`.
    Finalize,
    /// No event: a loop control after a completed pass, whose events already
    /// ran once. Its surfaced identity is pinned in the library's error tests.
    NoEvent,
}

/// The typo fails the run and reaches exactly the events `reaches` names,
/// each once, with the unknown member's code and path.
fn assert_typo(name: &str, route: Route, files: Vec<(&str, String)>, reaches: Reaches) {
    let outcome = run(name, route, &files);
    assert_ne!(outcome.status, Some(0), "{name}: the typo fails the run\n{}", outcome.stderr);
    let seen = |event: &str| format!("{event} composition.unknown_current_member {TYPO}");
    let expected: Vec<String> = match reaches {
        Reaches::Handler(event) => vec![seen(event), seen("finalize")],
        Reaches::Finalize => vec![seen("finalize")],
        Reaches::NoEvent => outcome.trace.iter().filter(|line| *line == "finalize").cloned().collect(),
    };
    assert_eq!(outcome.trace, expected, "{name}: stderr:\n{}", outcome.stderr);
    assert!(outcome.stderr.contains(TYPO), "{name}: the failure names the read\n{}", outcome.stderr);
}

/// The valid read runs the site's effect and reports no failure.
fn assert_control(name: &str, route: Route, files: Vec<(&str, String)>) {
    let outcome = run(name, route, &files);
    assert_eq!(outcome.status, Some(0), "{name}: stderr:\n{}", outcome.stderr);
    assert!(
        !outcome.trace.is_empty() && outcome.trace.iter().all(|line| line == "finalize"),
        "{name}: {:?}\n{}",
        outcome.trace,
        outcome.stderr
    );
    assert!(outcome.ran, "{name}: the site's effect ran\n{}", outcome.stderr);
}

/// A document's frontmatter (`fm`, which may be empty) with the handlers,
/// then `body`.
fn doc(fm: &str, body: &str) -> String {
    format!("---\n{fm}{HANDLERS}---\n{body}")
}

/// A sequence whose one step writes `ran.txt`, with `fm` beside it.
fn flow(fm: &str) -> String {
    doc(&format!("{fm}sequence:\n  - name: one\n    side_effect: {{ append_line: [ran.txt, ok] }}\n"), "")
}

/// A caller that `prep`s `helper.md` (the helper's own effect writes
/// `ran.txt`), then launches.
fn prep_caller(helper_fm: &str, helper_body: &str) -> Vec<(&'static str, String)> {
    vec![
        ("caller.md", doc("start:\n  - prep: \"@helper.md\"\n", "Caller.\n")),
        (
            "helper.md",
            format!("---\n{helper_fm}start:\n  - append_line: [ran.txt, ok]\n---\n{helper_body}"),
        ),
        ("inc.md", "Included.\n".to_string()),
    ]
}

mod sites {
    use super::*;

    // R4-F2.1: task `when:` and a nested sequence's loop gate.
    pub fn task_when(expr: &str) -> Vec<(&'static str, String)> {
        vec![(
            "flow.md",
            doc(
                &format!("sequence:\n  - name: one\n    when: \"{expr} > 0\"\n    side_effect: {{ append_line: [ran.txt, ok] }}\n"),
                "",
            ),
        )]
    }

    pub fn nested_loop_gate(expr: &str) -> Vec<(&'static str, String)> {
        vec![(
            "flow.md",
            doc(
                &format!(
                    "sequence:\n  - name: outer\n    loop:\n      until: \"true\"\n      max: 1\n      gate:\n        - when: \"{expr} > 0\"\n          then:\n            - append_line: [ran.txt, ok]\n    sequence:\n      - name: one\n        side_effect: {{ append_line: [step.txt, ok] }}\n"
                ),
                "",
            ),
        )]
    }

    // R4-F2.2: lifecycle guards and actions.
    pub fn direct_start_when(expr: &str) -> Vec<(&'static str, String)> {
        vec![(
            "doc.md",
            doc(&format!("start:\n  - when: \"{expr} > 0\"\n    then:\n      - append_line: [ran.txt, ok]\n"), "Hello.\n"),
        )]
    }

    pub fn direct_start_action(expr: &str) -> Vec<(&'static str, String)> {
        vec![("doc.md", doc(&format!("start:\n  - append_line: [ran.txt, \"{{{{ {expr} }}}}\"]\n"), "Hello.\n"))]
    }

    pub fn direct_success_action(expr: &str) -> Vec<(&'static str, String)> {
        vec![("doc.md", doc(&format!("success:\n  - append_line: [ran.txt, \"{{{{ {expr} }}}}\"]\n"), "Hello.\n"))]
    }

    pub fn sequence_start_when(expr: &str) -> Vec<(&'static str, String)> {
        vec![("flow.md", flow(&format!("start:\n  - when: \"{expr} > 0\"\n    then:\n      - append_line: [ran.txt, ok]\n")))]
    }

    pub fn sequence_start_action(expr: &str) -> Vec<(&'static str, String)> {
        vec![("flow.md", flow(&format!("start:\n  - append_line: [ran.txt, \"{{{{ {expr} }}}}\"]\n")))]
    }

    // R4-F2.3: `with:` and task values.
    pub fn prep_with(expr: &str) -> Vec<(&'static str, String)> {
        vec![
            (
                "caller.md",
                doc(&format!("start:\n  - prep: {{ target: \"@helper.md\", with: {{ tag: \"{{{{ {expr} }}}}\" }} }}\n"), "Caller.\n"),
            ),
            ("helper.md", "---\nstart:\n  - append_line: [ran.txt, \"{{ tag }}\"]\n---\nHelp {{ tag }}.\n".to_string()),
        ]
    }

    pub fn task_with(expr: &str) -> Vec<(&'static str, String)> {
        vec![
            (
                "flow.md",
                doc(&format!("sequence:\n  - name: one\n    prompt: ./t.md\n    with:\n      tag: \"{{{{ {expr} }}}}\"\n"), ""),
            ),
            ("t.md", "---\nstart:\n  - append_line: [ran.txt, \"{{ tag }}\"]\n---\nvalue={{ tag }}\n".to_string()),
        ]
    }

    pub fn group_variables(expr: &str) -> Vec<(&'static str, String)> {
        vec![
            (
                "flow.md",
                doc(
                    &format!(
                        "sequence:\n  - name: legs\n    group:\n      name: legs\n      variables:\n        tag: \"{{{{ {expr} }}}}\"\n      tasks:\n        - name: one\n          side_effect: {{ append_line: [ran.txt, \"{{{{ group.tag }}}}\"] }}\n"
                    ),
                    "",
                ),
            ),
        ]
    }

    pub fn task_timeout(expr: &str) -> Vec<(&'static str, String)> {
        vec![(
            "flow.md",
            doc(
                &format!(
                    "sequence:\n  - name: one\n    shell: \"argv-recorder ran\"\n    timeout: \"{{{{ {expr} > 0 ? '5s' : 'never' }}}}\"\n"
                ),
                "",
            ),
        )]
    }

    // R4-F2.4: loop controls, at the root sequence, an inline sequence,
    // a group, and a document.
    fn root_loop(expr: &str, control: &str) -> Vec<(&'static str, String)> {
        let loop_block = loop_block(expr, control, "");
        vec![("flow.md", flow(&loop_block))]
    }

    fn loop_block(expr: &str, control: &str, indent: &str) -> String {
        let body = match control {
            "while" => format!("while: \"{expr} > 0 && loop.count < 1\"\n{indent}  max: 2"),
            "until" => format!("until: \"{expr} > 0\"\n{indent}  max: 2"),
            "max" => format!("max: \"{{{{ {expr} > 0 ? 1 : 2 }}}}\"\n{indent}  until: \"true\""),
            "action" => format!(
                "until: \"loop.count >= 2\"\n{indent}  max: 2\n{indent}  action:\n{indent}    - op: set\n{indent}      prop: tag\n{indent}      value: \"{{{{ {expr} }}}}\""
            ),
            other => unreachable!("{other}"),
        };
        format!("{indent}loop:\n{indent}  {body}\n")
    }

    pub fn root_while(expr: &str) -> Vec<(&'static str, String)> {
        root_loop(expr, "while")
    }
    pub fn root_until(expr: &str) -> Vec<(&'static str, String)> {
        root_loop(expr, "until")
    }
    pub fn root_max(expr: &str) -> Vec<(&'static str, String)> {
        root_loop(expr, "max")
    }
    pub fn root_action(expr: &str) -> Vec<(&'static str, String)> {
        root_loop(expr, "action")
    }

    fn inline_loop(expr: &str, control: &str) -> Vec<(&'static str, String)> {
        let block = loop_block(expr, control, "    ");
        vec![(
            "flow.md",
            doc(
                &format!(
                    "sequence:\n  - name: outer\n{block}    sequence:\n      - name: one\n        side_effect: {{ append_line: [ran.txt, ok] }}\n"
                ),
                "",
            ),
        )]
    }

    pub fn inline_while(expr: &str) -> Vec<(&'static str, String)> {
        inline_loop(expr, "while")
    }
    pub fn inline_until(expr: &str) -> Vec<(&'static str, String)> {
        inline_loop(expr, "until")
    }
    pub fn inline_max(expr: &str) -> Vec<(&'static str, String)> {
        inline_loop(expr, "max")
    }
    pub fn inline_action(expr: &str) -> Vec<(&'static str, String)> {
        inline_loop(expr, "action")
    }

    fn group_loop(expr: &str, control: &str) -> Vec<(&'static str, String)> {
        let block = loop_block(expr, control, "      ");
        vec![(
            "flow.md",
            doc(
                &format!(
                    "sequence:\n  - name: legs\n    group:\n      name: legs\n{block}      tasks:\n        - name: one\n          side_effect: {{ append_line: [ran.txt, ok] }}\n"
                ),
                "",
            ),
        )]
    }

    pub fn group_while(expr: &str) -> Vec<(&'static str, String)> {
        group_loop(expr, "while")
    }
    pub fn group_until(expr: &str) -> Vec<(&'static str, String)> {
        group_loop(expr, "until")
    }
    pub fn group_max(expr: &str) -> Vec<(&'static str, String)> {
        group_loop(expr, "max")
    }
    pub fn group_action(expr: &str) -> Vec<(&'static str, String)> {
        group_loop(expr, "action")
    }

    pub fn document_until(expr: &str) -> Vec<(&'static str, String)> {
        vec![(
            "doc.md",
            doc(&format!("{}start:\n  - append_line: [ran.txt, ok]\n", loop_block(expr, "until", "")), "Hello.\n"),
        )]
    }

    // R4-F2.5: composition errors in a `prep` target and a referenced prompt.
    pub fn prep_body(expr: &str) -> Vec<(&'static str, String)> {
        prep_caller("", &format!("Help {{{{ {expr} }}}}.\n"))
    }

    pub fn referenced_prompt(expr: &str) -> Vec<(&'static str, String)> {
        vec![
            ("flow.md", doc("sequence:\n  - name: one\n    prompt: ./p.md\n", "")),
            ("p.md", format!("---\nstart:\n  - append_line: [ran.txt, ok]\n---\nvalue={{{{ {expr} }}}}\n")),
        ]
    }

    // R4-F2.6: directive conditions and transclusion in a `prep` target.
    pub fn prep_block_when(expr: &str) -> Vec<(&'static str, String)> {
        prep_caller("", &format!("::block when=\"{expr} > 0\"\nShown.\n::end-block\n"))
    }

    pub fn prep_file_when(expr: &str) -> Vec<(&'static str, String)> {
        prep_caller("", &format!("Help.\n\n::file ./inc.md when=\"{expr} > 0\"\n"))
    }

    pub fn prep_code_when(expr: &str) -> Vec<(&'static str, String)> {
        prep_caller("", &format!("Help.\n\n::code ./inc.md when=\"{expr} > 0\"\n"))
    }

    pub fn prep_collection_when(expr: &str) -> Vec<(&'static str, String)> {
        prep_caller(ITEMS, &format!("::map items \"i => i\" when=\"{expr} > 0\"\n- {{{{ i }}}}\n::end-map\n"))
    }

    pub fn prep_transcluded(expr: &str) -> Vec<(&'static str, String)> {
        let mut files = prep_caller("", "Help.\n\n::file ./inc.md\n");
        files[2].1 = format!("Included {{{{ {expr} }}}}.\n");
        files
    }

    /// A typed list for a collection to iterate.
    const ITEMS: &str = "$schema:\n  items: number[](required)\nitems: [1, 2]\n";

    // R4-F2.7: collection callbacks in a `prep` target.
    pub fn prep_map_callback(expr: &str) -> Vec<(&'static str, String)> {
        prep_caller(ITEMS, &format!("::map items \"i => i + {expr}\"\n- {{{{ i }}}}\n::end-map\n"))
    }

    pub fn prep_filter_callback(expr: &str) -> Vec<(&'static str, String)> {
        prep_caller(ITEMS, &format!("::filter items \"i => i < {expr}\"\n- {{{{ i }}}}\n::end-filter\n"))
    }
}

/// `site => route, reaches` per row: a typo test and a valid control.
macro_rules! identity {
    ($($site:ident => $route:ident, $reaches:expr;)*) => {$(
        mod $site {
            use super::*;

            #[test]
            fn a_typo_keeps_its_code_and_path() {
                assert_typo(concat!("umi-typo-", stringify!($site)), Route::$route, sites::$site(TYPO), $reaches);
            }

            #[test]
            fn the_valid_read_runs() {
                assert_control(concat!("umi-ok-", stringify!($site)), Route::$route, sites::$site(VALID));
            }
        }
    )*};
}

identity! {
    task_when => Sequence, Reaches::Handler("failure");
    nested_loop_gate => Sequence, Reaches::Handler("failure");
    direct_start_when => Compose, Reaches::Handler("failure");
    direct_start_action => Compose, Reaches::Handler("failure");
    direct_success_action => Compose, Reaches::Finalize;
    sequence_start_when => Sequence, Reaches::Handler("failure");
    sequence_start_action => Sequence, Reaches::Handler("failure");
    prep_with => Compose, Reaches::Handler("failure");
    task_with => Sequence, Reaches::Handler("failure");
    group_variables => Sequence, Reaches::Handler("failure");
    task_timeout => Sequence, Reaches::Handler("failure");
    root_while => Sequence, Reaches::NoEvent;
    root_until => Sequence, Reaches::NoEvent;
    root_max => Sequence, Reaches::NoEvent;
    root_action => Sequence, Reaches::NoEvent;
    inline_while => Sequence, Reaches::Handler("failure");
    inline_until => Sequence, Reaches::Handler("failure");
    inline_max => Sequence, Reaches::Handler("failure");
    inline_action => Sequence, Reaches::Handler("failure");
    group_while => Sequence, Reaches::Handler("failure");
    group_until => Sequence, Reaches::Handler("failure");
    group_max => Sequence, Reaches::Handler("failure");
    group_action => Sequence, Reaches::Handler("failure");
    document_until => Compose, Reaches::NoEvent;
    prep_body => Compose, Reaches::Handler("failure");
    referenced_prompt => Sequence, Reaches::Handler("blocked");
    prep_block_when => Compose, Reaches::Handler("failure");
    prep_file_when => Compose, Reaches::Handler("failure");
    prep_code_when => Compose, Reaches::Handler("failure");
    prep_collection_when => Compose, Reaches::Handler("failure");
    prep_transcluded => Compose, Reaches::Handler("failure");
    prep_map_callback => Compose, Reaches::Handler("failure");
    prep_filter_callback => Compose, Reaches::Handler("failure");
}
