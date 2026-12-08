//! A sequence `loop:` the loop parser refuses stops the real run before its
//! preflight report, so the run itself places the refusal: at the token the
//! dry run names, read from the text the run already holds. One case per
//! rule the parser can report on a container loop, plus the cap template's
//! resolution, which only a real run performs, and a `loop` a setter
//! supplies, which has no site in the document (L1).

use crate::common::{CliProcessFixture, strip_ansi};

/// Where the `loop:` block is written.
#[derive(Clone, Copy)]
enum Owner {
    /// On an inline nested sequence task.
    Nested,
    /// At the sequence document's root.
    Root,
    /// On a group object.
    Group,
}

/// One refused block: the text after `loop:` (a scalar on its line, or the
/// block's lines), the trimmed line the refusal is located on, and the
/// suffix of that line its position starts.
struct Case {
    body: &'static str,
    marked: &'static str,
    token: &'static str,
}

impl Owner {
    fn document(self, body: &str) -> String {
        let (head, indent, tail) = match self {
            Self::Nested => (
                "kind: sequence\nagent: goose\nsequence:\n  - name: inner\n    loop:",
                "      ",
                "    sequence:\n      - name: a\n        shell: echo a\n",
            ),
            Self::Root => ("kind: sequence\nagent: goose\nloop:", "  ", "sequence:\n  - name: a\n    shell: echo a\n"),
            Self::Group => (
                "kind: sequence\nagent: goose\nsequence:\n  - name: fan\n    group:\n      name: g\n      loop:",
                "        ",
                "      tasks:\n        - name: a\n          shell: echo a\n",
            ),
        };
        let mut document = head.to_string();
        for (index, line) in body.split_inclusive('\n').enumerate() {
            // The first piece continues the `loop:` line.
            if index > 0 { document.push_str(indent); }
            document.push_str(line);
        }
        document + tail
    }
}

/// The 1-based line and column of `case`'s token in `document`.
fn position(document: &str, case: &Case) -> (usize, usize) {
    let (index, line) = document.lines().enumerate().find(|(_, line)| line.trim() == case.marked)
        .unwrap_or_else(|| panic!("`{}` is a line of:\n{document}", case.marked));
    assert!(line.ends_with(case.token), "`{}` ends `{line}`", case.token);
    (index + 1, line.len() - case.token.len() + 1)
}

fn report(fixture: &CliProcessFixture, args: &[&str]) -> String {
    let output = fixture.command().arg("sequence").args(args).output().unwrap();
    assert_ne!(output.status.code(), Some(0), "the run is refused");
    strip_ansi(&String::from_utf8_lossy(&output.stderr))
}

/// The report's lines without the entry bar and its indent.
fn entry_lines(report: &str) -> Vec<&str> {
    report.lines().map(|line| line.trim_start_matches(['┃', ' ']).trim_end()).collect()
}

/// The report links `file:line:column` alone on its line, marks the line,
/// and puts its one caret under the token.
fn assert_located(report: &str, file: &str, document: &str, case: &Case) {
    let (line, column) = position(document, case);
    let link = format!("{file}:{line}:{column}");
    assert!(entry_lines(report).contains(&link.as_str()), "`{link}` alone on its line: {report}");
    let lines: Vec<&str> = report.lines().collect();
    let marked = lines.iter().position(|line| line.split_once('▶').is_some_and(|(_, rest)| rest.trim() == case.marked))
        .unwrap_or_else(|| panic!("`{}` is marked: {report}", case.marked));
    let (source, caret) = (lines[marked].trim_end(), lines.get(marked + 1).copied().unwrap_or_default());
    assert_eq!(caret.trim_start_matches(['┃', ' ']).trim_end(), "^", "one caret under the marked line: {report}");
    assert_eq!(
        caret.chars().position(|c| c == '^'),
        Some(source.chars().count() - case.token.chars().count()),
        "the caret is under `{}`: {report}", case.token
    );
}

/// The real run and the dry run both place `case`, written on `owner`.
fn both_runs_agree(name: &str, owner: Owner, case: &Case) {
    let document = owner.document(case.body);
    let fixture = CliProcessFixture::named(name);
    std::fs::write(fixture.cwd().join("seq.yaml"), &document).unwrap();
    assert_located(&report(&fixture, &["seq.yaml"]), "seq.yaml", &document, case);
    let (line, column) = position(&document, case);
    let link = format!("seq.yaml:{line}:{column}");
    let dry = report(&fixture, &["seq.yaml", "--dry-run"]);
    assert!(entry_lines(&dry).contains(&link.as_str()), "the dry run links `{link}` too: {dry}");
}

macro_rules! rules {
    ($($name:ident: $owner:ident, $body:literal, $marked:literal, $token:literal;)*) => {
        $(#[test]
        fn $name() {
            let case = Case { body: $body, marked: $marked, token: $token };
            both_runs_agree(concat!("loop-site-", stringify!($name)), Owner::$owner, &case);
        })*
    };
}

rules! {
    a_block_that_is_not_a_mapping: Nested, " 5\n", "loop: 5", "5";
    an_unknown_key: Nested, "\nuntil: \"true\"\nloops: 3\n", "loops: 3", "loops: 3";
    both_conditions: Nested, "\nwhile: \"true\"\nuntil: \"true\"\n", "while: \"true\"", "while: \"true\"";
    a_condition_that_is_not_text: Nested, "\nuntil: 5\n", "until: 5", "5";
    an_empty_condition: Nested, "\nuntil: \"\"\n", "until: \"\"", "\"\"";
    both_action_aliases: Nested, "\nuntil: \"true\"\naction: increment(x)\nactions: increment(x)\n", "actions: increment(x)", "increment(x)";
    actions_of_the_wrong_type: Nested, "\nuntil: \"true\"\nactions: 5\n", "actions: 5", "5";
    an_action_of_the_wrong_type: Nested, "\nuntil: \"true\"\nactions:\n  - increment(x)\n  - 5\n", "- 5", "5";
    an_empty_action: Nested, "\nuntil: \"true\"\naction: \"\"\n", "action: \"\"", "\"\"";
    an_unclosed_action: Nested, "\nuntil: \"true\"\naction: \"increment(x\"\n", "action: \"increment(x\"", "\"increment(x\"";
    an_unknown_action: Nested, "\nuntil: \"true\"\naction: bump(x)\n", "action: bump(x)", "bump(x)";
    an_action_with_too_many_arguments: Nested, "\nuntil: \"true\"\naction: increment(a, b)\n", "action: increment(a, b)", "increment(a, b)";
    a_cap_that_is_not_a_number: Nested, "\nuntil: \"true\"\nmax: true\n", "max: true", "true";
    a_cap_of_zero: Nested, "\nuntil: \"true\"\nmax: 0\n", "max: 0", "0";
    a_root_loop_with_both_conditions: Root, "\nwhile: \"true\"\nuntil: \"true\"\n", "while: \"true\"", "while: \"true\"";
    a_root_loop_with_a_cap_of_zero: Root, "\nuntil: \"true\"\nmax: 0\n", "max: 0", "0";
    a_group_loop_with_an_unknown_key: Group, "\nuntil: \"true\"\nloops: 3\n", "loops: 3", "loops: 3";
    a_group_loop_with_a_cap_of_zero: Group, "\nuntil: \"true\"\nmax: 0\n", "max: 0", "0";
}

/// The loop parser names the action item; the dry run reports the same item
/// through the schema, at the field inside it, so only the real run is
/// pinned at the item.
mod an_action_object {
    use super::*;

    fn real_run_names_the_item(name: &str, body: &'static str, marked: &'static str) {
        let case = Case { body, marked, token: marked.trim_start_matches("- ") };
        let document = Owner::Nested.document(case.body);
        let fixture = CliProcessFixture::named(name);
        std::fs::write(fixture.cwd().join("seq.yaml"), &document).unwrap();
        assert_located(&report(&fixture, &["seq.yaml"]), "seq.yaml", &document, &case);
    }

    #[test]
    fn without_an_op() {
        real_run_names_the_item("loop-site-action-no-op", "\nuntil: \"true\"\nactions:\n  - prop: x\n", "- prop: x");
    }

    #[test]
    fn with_an_op_of_the_wrong_type() {
        real_run_names_the_item("loop-site-action-op-type", "\nuntil: \"true\"\nactions:\n  - op: 5\n    prop: x\n", "- op: 5");
    }

    #[test]
    fn with_an_empty_field() {
        real_run_names_the_item("loop-site-action-empty-field", "\nuntil: \"true\"\nactions:\n  - op: increment\n    prop: \"\"\n", "- op: increment");
    }
}

/// A cap template is resolved only by a real run, at the root before
/// `initialize`; its refusals are placed at the template the document wrote.
mod a_cap_template {
    use super::*;

    fn real_run_names_the_template(name: &str, template: &str) {
        let body = format!("\nuntil: \"true\"\nmax: \"{template}\"\n");
        let marked = format!("max: \"{template}\"");
        let token = format!("\"{template}\"");
        let document = Owner::Root.document(&body);
        let fixture = CliProcessFixture::named(name);
        std::fs::write(fixture.cwd().join("seq.yaml"), &document).unwrap();
        let (line, column) = (5, 8);
        assert_eq!(document.lines().nth(line - 1).map(str::trim), Some(marked.as_str()));
        let report = report(&fixture, &["seq.yaml"]);
        assert!(entry_lines(&report).contains(&format!("seq.yaml:{line}:{column}").as_str()), "{report}");
        let lines: Vec<&str> = report.lines().collect();
        let at = lines.iter().position(|line| line.split_once('▶').is_some_and(|(_, rest)| rest.trim() == marked))
            .unwrap_or_else(|| panic!("`{marked}` is marked: {report}"));
        assert_eq!(
            lines[at + 1].chars().position(|c| c == '^'),
            Some(lines[at].trim_end().chars().count() - token.chars().count()),
            "the caret is under the template: {report}"
        );
    }

    #[test]
    fn that_resolves_to_nothing() {
        real_run_names_the_template("loop-site-cap-null", "{{ nope }}");
    }

    #[test]
    fn that_resolves_to_empty_text() {
        real_run_names_the_template("loop-site-cap-empty", "{{ '' }}");
    }

    #[test]
    fn that_resolves_to_text_that_is_not_a_number() {
        real_run_names_the_template("loop-site-cap-text", "{{ 'x' }}");
    }

    #[test]
    fn that_resolves_to_zero() {
        real_run_names_the_template("loop-site-cap-zero", "{{ 0 }}");
    }
}

/// A Markdown sequence document's `loop` is placed in its frontmatter, at
/// the file's own line numbers.
#[test]
fn a_markdown_root_loop_without_a_condition_is_placed_in_its_frontmatter() {
    let document = "---\nkind: sequence\nagent: goose\nloop:\n  max: 2\nsequence:\n  - name: a\n---\nbody\n";
    let case = Case { body: "", marked: "loop:", token: "loop:" };
    let fixture = CliProcessFixture::named("loop-site-markdown");
    std::fs::write(fixture.cwd().join("seq.md"), document).unwrap();
    assert_located(&report(&fixture, &["seq.md"]), "seq.md", document, &case);
    let dry = report(&fixture, &["seq.md", "--dry-run"]);
    assert!(entry_lines(&dry).contains(&"seq.md:4:1"), "the dry run links the same token: {dry}");
}

/// The document's `loop:` line holds the value the setter displaced, so the
/// refusal names the file alone and shows none of its lines.
#[test]
fn a_loop_a_setter_supplies_has_no_site_in_the_document() {
    let document = Owner::Root.document("\nuntil: \"true\"\n");
    let fixture = CliProcessFixture::named("loop-site-supplied");
    std::fs::write(fixture.cwd().join("seq.yaml"), &document).unwrap();
    let report = report(&fixture, &["seq.yaml", r#"loop={"max": 2}"#]);
    let lines = entry_lines(&report);
    assert!(report.contains("(lifecycle/invalid-value)"), "{report}");
    assert!(lines.contains(&"seq.yaml"), "the file alone: {report}");
    assert!(!report.contains("seq.yaml:"), "no position: {report}");
    assert!(!report.contains('▶') && !lines.contains(&"^"), "no excerpt: {report}");
}
