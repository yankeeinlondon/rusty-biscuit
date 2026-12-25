//! A lifecycle `md compose` refuses before anything runs is reported from its
//! shipped event template on a terminal and in JSON alike: the same code and
//! the same explanation, never the native error sentence.

use serde_json::Value;

use crate::common::CliProcessFixture;

/// A refused document, the shipped entry both outputs must carry, and the
/// native sentence neither may show.
struct Refusal {
    name: &'static str,
    frontmatter: &'static str,
    code: &'static str,
    title: &'static str,
    /// Sentences the template writes: its explanation and its remedy.
    template: &'static [&'static str],
    location: &'static str,
    /// The marked source line, for a refusal whose record captured its site.
    marked_line: Option<&'static str>,
    native: &'static str,
}

const NUMERIC_STACK: Refusal = Refusal {
    name: "numeric-stack",
    frontmatter: "initialize: 42\n",
    code: "lifecycle/invalid-type",
    title: "Invalid Lifecycle Shape: initialize",
    template: &[
        "A lifecycle event takes a list of actions or a dictionary of verbs, and a number is written.",
        "Write the event as a list, one action per item",
    ],
    location: "doc.md:2",
    marked_line: Some("▶ initialize: 42"),
    native: "invalid lifecycle stack item",
};

const MALFORMED_WHEN: Refusal = Refusal {
    name: "malformed-when",
    frontmatter: "initialize:\n  - when: \"1 +\"\n    info: hi\n",
    code: "expression/malformed",
    title: "Malformed Expression: initialize[0].when",
    template: &[
        "is not valid expression syntax, so the action it guards can never be decided.",
        "Write the condition as a single bare expression",
    ],
    location: "doc.md:3",
    marked_line: Some("▶   - when: \"1 +\""),
    native: "invalid lifecycle stack item",
};

const INITIALIZE_SHELL: Refusal = Refusal {
    name: "initialize-shell",
    frontmatter: "initialize:\n  - shell: echo hi > ran.txt\n",
    code: "lifecycle/not-allowed/shell",
    title: "Shell Not Allowed in Initialize: initialize[0].shell",
    template: &[
        "Initialization is shell-free: it runs before the shell preflight approves any command",
        "Move the command to `start` or a later event.",
    ],
    location: "doc.md:3",
    marked_line: Some("▶   - shell: echo hi > ran.txt"),
    native: "is not valid in the `initialize` event",
};

const REJECTED_CALL: Refusal = Refusal {
    name: "rejected-call",
    frontmatter: "initialize:\n  - when: \"file_exists(1, 2, 3)\"\n    info: hi\n",
    code: "expression/arguments/too-many",
    title: "Too Many Function Arguments: file_exists",
    template: &[
        "`file_exists` was called with 3 arguments, more than any of its signatures takes.",
        "Remove the extra arguments.",
    ],
    location: "doc.md:3:12",
    marked_line: None,
    native: "calls a function with an argument that can never bind",
};

impl Refusal {
    /// Composes the document with `extra` arguments from its own launch
    /// directory; returns stdout and stderr once the run failed and no
    /// command wrote its marker.
    fn compose(&self, output: &str, extra: &[&str]) -> (String, String) {
        let fixture = CliProcessFixture::named(&format!("lifecycle-grammar-{}-{output}", self.name));
        fixture.write_file("cwd/doc.md", &format!("---\n{}---\nbody\n", self.frontmatter));
        let run = fixture.command().args(["compose", "doc.md"]).args(extra).output().expect("md runs");
        let stdout = String::from_utf8_lossy(&run.stdout).replace("\r\n", "\n");
        let stderr = String::from_utf8_lossy(&run.stderr).replace("\r\n", "\n");
        assert_eq!(run.status.code(), Some(1), "stdout:\n{stdout}\nstderr:\n{stderr}");
        assert!(!fixture.cwd().join("ran.txt").exists(), "a refused lifecycle ran a command");
        (stdout, stderr)
    }

    fn assert_terminal_entry(&self) {
        let (stdout, stderr) = self.compose("human", &[]);

        assert_eq!(stdout, "", "a refused document composes nothing");
        assert_eq!(stderr.matches(&format!("■ Error: {} ({})\n", self.title, self.code)).count(), 1, "{stderr}");
        for sentence in self.template {
            assert_eq!(stderr.matches(sentence).count(), 1, "missing `{sentence}`:\n{stderr}");
        }
        let location = stderr.find(&format!("┃ {}\n", self.location)).unwrap_or_else(|| panic!("no location:\n{stderr}"));
        if let Some(line) = self.marked_line {
            let marked = stderr.find(&format!("┃ {line}\n")).unwrap_or_else(|| panic!("no excerpt:\n{stderr}"));
            assert!(location < marked, "the excerpt follows its location:\n{stderr}");
        }
        assert!(!stderr.contains(self.native) && !stderr.contains("\nError: ") && !stderr.starts_with("Error: "), "{stderr}");
    }

    fn assert_json_record(&self) {
        let (stdout, stderr) = self.compose("json", &["--output", "json"]);

        assert_eq!(stderr, "", "a data output keeps stderr empty");
        let envelope: Value = serde_json::from_str(&stdout).expect("one JSON envelope");
        assert_eq!((envelope["outcome"].as_str(), envelope["document"].is_null()), (Some("failure"), true), "{envelope:#}");
        let [record] = envelope["diagnostics"].as_array().expect("diagnostics").as_slice() else {
            panic!("one diagnostic: {envelope:#}");
        };
        assert_eq!((record["code"].as_str(), record["title"].as_str()), (Some(self.code), Some(self.title)), "{record:#}");
        let message = record["message"].as_str().expect("a prepared message");
        for sentence in self.template {
            assert!(message.contains(sentence), "missing `{sentence}`: {record:#}");
        }
        assert!(!message.contains(self.native), "{record:#}");
    }
}

#[test]
fn a_numeric_initialize_stack_is_a_shipped_entry_on_the_terminal() {
    NUMERIC_STACK.assert_terminal_entry();
}

#[test]
fn a_numeric_initialize_stack_is_the_same_shipped_entry_in_json() {
    NUMERIC_STACK.assert_json_record();
}

#[test]
fn a_malformed_when_is_a_shipped_entry_on_the_terminal() {
    MALFORMED_WHEN.assert_terminal_entry();
}

#[test]
fn a_malformed_when_is_the_same_shipped_entry_in_json() {
    MALFORMED_WHEN.assert_json_record();
}

#[test]
fn an_initialize_shell_is_a_shipped_entry_with_its_remedy_and_site_on_the_terminal() {
    INITIALIZE_SHELL.assert_terminal_entry();
}

#[test]
fn an_initialize_shell_is_the_same_shipped_entry_in_json() {
    INITIALIZE_SHELL.assert_json_record();
}

#[test]
fn a_rejected_lifecycle_call_is_a_shipped_entry_on_the_terminal() {
    REJECTED_CALL.assert_terminal_entry();
}

#[test]
fn a_rejected_lifecycle_call_is_the_same_shipped_entry_in_json() {
    REJECTED_CALL.assert_json_record();
}
