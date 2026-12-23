//! A mapping refused for a key it does not write (a group with no `tasks`,
//! a `loop` with no condition) is published at the property that holds it:
//! the mapping's own position is its first key, which is not the missing
//! one. The real run names the same place: a group's refusal through its
//! preflight report, and a `loop` refusal, which stops the run before that
//! report, from the text the run already holds (L1).

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

/// One refused mapping: the document, the 1-based line of the property that
/// holds the mapping, that line's text, and the refusal's code.
struct Shape {
    document: &'static str,
    line: usize,
    marked: &'static str,
    code: &'static str,
}

const GROUP: &str = "sequence/invalid-type";
const LOOP: &str = "lifecycle/invalid-value";

/// The group's first key is `fail_fast`, on line 6.
const BLOCK_GROUP: Shape = Shape {
    document: "kind: sequence\nagent: goose\nsequence:\n  - name: fan\n    group:\n      fail_fast: true\n      name: g\n",
    line: 5,
    marked: "group:",
    code: GROUP,
};
const FLOW_GROUP: Shape = Shape {
    document: "kind: sequence\nagent: goose\nsequence:\n  - name: fan\n    group: {fail_fast: true, name: g}\n",
    line: 5,
    marked: "group: {fail_fast: true, name: g}",
    code: GROUP,
};
/// The loop's first key is `max`, on line 6.
const NESTED_LOOP: Shape = Shape {
    document: "kind: sequence\nagent: goose\nsequence:\n  - name: inner\n    loop:\n      max: 2\n    sequence:\n      - name: a\n        shell: echo a\n",
    line: 5,
    marked: "loop:",
    code: LOOP,
};
/// The loop's first key is `max`, on line 4.
const ROOT_LOOP: Shape = Shape {
    document: "kind: sequence\nagent: goose\nloop:\n  max: 2\nsequence:\n  - name: a\n    shell: echo a\n",
    line: 3,
    marked: "loop:",
    code: LOOP,
};
/// The loop's first key is `max`, on line 8.
const GROUP_LOOP: Shape = Shape {
    document: "kind: sequence\nagent: goose\nsequence:\n  - name: fan\n    group:\n      name: g\n      loop:\n        max: 2\n      tasks:\n        - name: a\n          shell: echo a\n",
    line: 7,
    marked: "loop:",
    code: LOOP,
};

fn staged(name: &str, shape: &Shape) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    std::fs::write(fixture.cwd().join("seq.yaml"), shape.document).unwrap();
    fixture
}

/// The report's lines without the entry bar and its indent.
fn entry_lines(stderr: &str) -> Vec<String> {
    strip_ansi(stderr).lines().map(|line| line.trim_start_matches(['┃', ' ']).trim_end().to_string()).collect()
}

impl Shape {
    /// The 1-based column of the property's key on its line.
    fn column(&self) -> usize {
        let line = self.document.lines().nth(self.line - 1).unwrap();
        line.len() - line.trim_start().len() + 1
    }
}

/// The report names the property's key by line and column, marks its line,
/// and points the caret at the key.
fn assert_anchored(stderr: &str, shape: &Shape) {
    let plain = strip_ansi(stderr);
    let lines = entry_lines(stderr);
    assert!(plain.contains(&format!("({})", shape.code)), "{stderr}");
    let link = format!("seq.yaml:{}:{}", shape.line, shape.column());
    assert!(lines.contains(&link), "`{link}` alone on its line: {stderr}");
    let marked = plain.lines().position(|line| line.split_once('▶').is_some_and(|(_, rest)| rest.trim() == shape.marked));
    let marked = marked.unwrap_or_else(|| panic!("`{}` is marked: {stderr}", shape.marked));
    let (source, caret) = (plain.lines().nth(marked).unwrap(), plain.lines().nth(marked + 1).unwrap_or_default());
    let key = shape.marked.split(':').next().unwrap();
    assert_eq!(caret.trim_start_matches(['┃', ' ']).trim_end(), "^", "one caret under the marked line: {stderr}");
    assert_eq!(
        caret.chars().position(|c| c == '^'),
        source.find(key).map(|byte| source[..byte].chars().count()),
        "the caret is under `{key}`: {stderr}"
    );
}

fn dry_run_anchors(name: &str, shape: &Shape) {
    let fixture = staged(name, shape);
    let output = fixture.command().args(["sequence", "seq.yaml", "--dry-run"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_anchored(&String::from_utf8_lossy(&output.stderr), shape);
}

fn live_run_anchors(name: &str, shape: &Shape) {
    let fixture = staged(name, shape);
    let output = fixture.command().args(["sequence", "seq.yaml"]).output().unwrap();
    assert_ne!(output.status.code(), Some(0));
    assert_anchored(&String::from_utf8_lossy(&output.stderr), shape);
}

macro_rules! shapes {
    ($($name:ident: $shape:expr;)*) => {
        /// Every shape the tests below cover, by test module.
        const COVERED: &[(&str, &Shape)] = &[$((stringify!($name), &$shape)),*];

        $(mod $name {
            use super::*;

            #[test]
            fn dry_run() {
                dry_run_anchors(concat!("missing-key-dry-", stringify!($name)), &$shape);
            }

            #[test]
            fn live_run() {
                live_run_anchors(concat!("missing-key-live-", stringify!($name)), &$shape);
            }
        })*
    };
}

shapes! {
    a_block_group_without_tasks: BLOCK_GROUP;
    a_flow_group_without_tasks: FLOW_GROUP;
    a_nested_sequence_loop_without_a_condition: NESTED_LOOP;
    a_group_loop_without_a_condition: GROUP_LOOP;
    a_root_loop_without_a_condition: ROOT_LOOP;
}

/// Each covered shape's `line` is the line of its `marked` text, and no
/// document writes the key its refusal says is missing.
#[test]
fn every_shape_names_the_line_of_its_property() {
    assert_eq!(COVERED.len(), 5);
    for (name, shape) in COVERED {
        let line = shape.document.lines().nth(shape.line - 1).unwrap_or_default();
        assert_eq!(line.trim(), shape.marked, "{name}");
        assert!(!shape.document.contains("tasks:") || shape.code == LOOP, "{name}");
        assert!(!shape.document.contains("until:") && !shape.document.contains("while:"), "{name}");
    }
}

/// The published location is the `group` key's token.
#[test]
fn a_group_without_tasks_publishes_the_position_of_its_group_key() {
    let fixture = staged("missing-key-json", &BLOCK_GROUP);
    let output = fixture.command().args(["sequence", "seq.yaml", "--dry-run", "--json"]).output().unwrap();
    let envelope: Value = serde_json::from_slice(&output.stdout).unwrap_or_else(|error| panic!("{error}: {}", String::from_utf8_lossy(&output.stderr)));
    let rows: Vec<&Value> = envelope["diagnostics"].as_array().unwrap().iter().filter(|row| row["severity"] == "error").collect();
    let [row] = rows.as_slice() else { panic!("{envelope:#}") };
    assert_eq!(row["code"], GROUP, "{row:#}");
    assert_eq!(row["detail"]["rule"], "group_tasks_empty", "{row:#}");
    assert_eq!((row["location"]["line"].as_u64(), row["location"]["column"].as_u64()), (Some(5), Some(5)), "{row:#}");
}
