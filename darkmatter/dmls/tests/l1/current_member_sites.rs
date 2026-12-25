//! Every frontmatter site the editor reads as an expression answers for the
//! `current` member under the cursor the way the body does: completion offers
//! each matching name once, over the name being typed; hover names the member
//! and its declared type (`agent_pid` nullable); definition lands on the
//! member's key in the installed namespace file. Moving the same read to
//! another field, or from a quoted scalar to a literal (`|`) or folded (`>-`)
//! block, keeps all three answers, and with two interpolations in one value
//! the one under the cursor answers. Text with no `{{ }}` in a text field,
//! and a document no host identifies, gets no PID answer.

use serde_json::Value;

use crate::claudine_host::marked;
use crate::common::{LspFixture, LspWorkspace};
use crate::current_members::{CURRENT, defined_at, host, hover_text, key_in, session};
use crate::union_item_editor::{Document, open_text, position, request};

/// The two PID members with their declared types (only `agent_pid`
/// nullable) and descriptions.
const MEMBERS: [(&str, &str, &str); 2] = [
    ("claudine_pid", "number(integer;min(1);required)", "The Claudine process."),
    ("agent_pid", "number(integer;min(1)) | null", "The agent process, once started."),
];

/// What the editor answered for one `current.<member>` read.
#[derive(Debug)]
struct Answer {
    member: &'static str,
    /// The completion items labeled `current.<member>` after the member's
    /// first two characters were typed.
    completions: Vec<Value>,
    /// The completion request's cursor and where the typed read starts.
    typed: (Value, Value),
    hover: String,
    definition: Option<(String, u64, u64, u64)>,
}

/// One answer per `current.<member>` read in `text`'s frontmatter, in order.
fn answers(fixture: &mut LspFixture<'_>, workspace: &LspWorkspace, name: &str, text: &str) -> Vec<Answer> {
    let (document, _) = open_text(fixture, workspace, name, text);
    let frontmatter_end = text[4..].find("\n---\n").map_or(text.len(), |at| at + 4);
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(at) = text[from..].find("current.").map(|at| from + at) {
        from = at + 1;
        let member_start = at + "current.".len();
        let Some((member, _, _)) = MEMBERS.iter().find(|(member, _, _)| text[member_start..].starts_with(member)) else {
            continue;
        };
        if at > frontmatter_end && !name.starts_with("body") {
            continue;
        }
        found.push(answer(fixture, &document, at, member));
    }
    found
}

fn answer(fixture: &mut LspFixture<'_>, document: &Document, read: usize, member: &'static str) -> Answer {
    let inside = read + "current.".len() + 2;
    let completion = request(fixture, "textDocument/completion", document, inside);
    let items = completion.get("items").unwrap_or(&completion).as_array().cloned().unwrap_or_default();
    let label = format!("current.{member}");
    Answer {
        member,
        completions: items.into_iter().filter(|item| item["label"].as_str() == Some(label.as_str())).collect(),
        typed: (position(&document.text, inside), position(&document.text, read)),
        hover: hover_text(&request(fixture, "textDocument/hover", document, inside)),
        definition: defined_at(&request(fixture, "textDocument/definition", document, inside)),
    }
}

/// Where `member` is declared in [`CURRENT`] as installed.
fn declared(member: &str) -> Option<(String, u64, u64, u64)> {
    let (line, character) = key_in(CURRENT, member);
    Some(("current.yaml".to_string(), line, character, character + member.len() as u64))
}

/// Asserts `found` holds `expected` reads (each PID once per entry of
/// `expected`, in order) and that every one gets all three answers.
fn assert_answers(case: &str, found: &[Answer], expected: &[&str]) {
    let members: Vec<&str> = found.iter().map(|answer| answer.member).collect();
    assert_eq!(members, expected, "{case}: the reads under test");
    for (index, answer) in found.iter().enumerate() {
        let (member, ty, description) = MEMBERS.iter().find(|(member, _, _)| *member == answer.member).unwrap();
        let read = format!("{case} read {index} (current.{member})");
        assert_eq!(answer.completions.len(), 1, "{read}: one suggestion: {:?}", answer.completions);
        let range = &answer.completions[0]["textEdit"]["range"];
        assert_eq!((&range["end"], &range["start"]), (&answer.typed.0, &answer.typed.1), "{read}: the edit replaces the typed read");
        let typed = format!("**`current.{member}`** — `{ty}` — {description}");
        assert!(answer.hover.contains(&typed), "{read}: hover names the member and its type: {}", answer.hover);
        assert_eq!(answer.definition, declared(member), "{read}: definition");
    }
}

/// Asserts no read in `found` gets a PID completion, hover, or definition.
fn assert_silent(case: &str, found: &[Answer]) {
    for (index, answer) in found.iter().enumerate() {
        let (_, _, description) = MEMBERS.iter().find(|(member, _, _)| *member == answer.member).unwrap();
        assert!(answer.completions.is_empty(), "{case} read {index}: {:?}", answer.completions);
        assert!(!answer.hover.contains(description), "{case} read {index}: {}", answer.hover);
        assert_eq!(answer.definition, None, "{case} read {index}");
    }
}

/// Both reads, as one scalar's text.
const BOTH: &str = "{{ current.claudine_pid }} / {{ current.agent_pid }}";

/// `document` (frontmatter lines after the opening `---`) with an empty body.
fn document(frontmatter: &str) -> String {
    format!("---\n{frontmatter}---\n\nBody\n")
}

/// The folded and literal spellings of a two-line guard under `indent`.
fn guard_block(indicator: &str, indent: &str) -> String {
    format!("{indicator}\n{indent}current.claudine_pid > 0 &&\n{indent}current.agent_pid == null\n")
}

const PAIR: [&str; 2] = ["claudine_pid", "agent_pid"];
const TWO_PAIRS: [&str; 4] = ["claudine_pid", "agent_pid", "claudine_pid", "agent_pid"];
const THREE_PAIRS: [&str; 6] = ["claudine_pid", "agent_pid", "claudine_pid", "agent_pid", "claudine_pid", "agent_pid"];

/// Every site of R2-F1.1 to R2-F1.8 in one identified document each, as
/// `(case, frontmatter, reads)`.
fn sites() -> Vec<(&'static str, String, Vec<&'static str>)> {
    vec![
        // R2-F1.1: quoted and literal `title`, quoted custom `tagline`.
        ("title-quoted", format!("title: \"Run {BOTH}\"\n"), PAIR.to_vec()),
        ("title-literal", format!("title: |\n  Run {BOTH}\n"), PAIR.to_vec()),
        ("tagline-quoted", format!("tagline: \"Run {BOTH}\"\n"), PAIR.to_vec()),
        // R2-F1.2: folded `title`, the reads on two lines.
        ("title-folded", "title: >-\n  Run {{ current.claudine_pid }} /\n  {{ current.agent_pid }}\n".to_string(), PAIR.to_vec()),
        // R2-F1.3: quoted `prompt` and a quoted `sections` value.
        ("prompt-quoted", format!("prompt: \"Do {BOTH}\"\n"), PAIR.to_vec()),
        ("sections-quoted", format!("sections:\n  intro: \"Do {BOTH}\"\n"), PAIR.to_vec()),
        // R2-F1.4: the quoted guard, then the same guard as a literal and a
        // folded block.
        (
            "start-when",
            format!(
                "start:\n  - when: \"current.claudine_pid > 0 && current.agent_pid == null\"\n    then:\n      - info: one\n  - when: {}    then:\n      - info: two\n  - when: {}    then:\n      - info: three\n",
                guard_block("|", "      "),
                guard_block(">-", "      "),
            ),
            THREE_PAIRS.to_vec(),
        ),
        // R2-F1.5: `info` quoted, literal and folded, both reads in one scalar.
        (
            "start-info",
            format!(
                "start:\n  - info: \"Q {BOTH}\"\n  - info: |\n      L {BOTH}\n  - info: >-\n      F {{{{ current.claudine_pid }}}} /\n      {{{{ current.agent_pid }}}}\n"
            ),
            THREE_PAIRS.to_vec(),
        ),
        // R2-F1.6: quoted and folded `loop.until`.
        (
            "loop-until-quoted",
            "loop:\n  until: \"current.claudine_pid > 0 && current.agent_pid == null\"\n".to_string(),
            PAIR.to_vec(),
        ),
        ("loop-until-folded", format!("loop:\n  until: {}", guard_block(">-", "    ")), PAIR.to_vec()),
        // R2-F1.7: quoted and folded `loop.gate[].when`.
        (
            "loop-gate-when",
            format!(
                "loop:\n  gate:\n    - when: \"current.claudine_pid > 0 && current.agent_pid == null\"\n      then:\n        - info: one\n    - when: {}      then:\n        - info: two\n",
                guard_block(">-", "        ")
            ),
            TWO_PAIRS.to_vec(),
        ),
        // R2-F1.8: a sequence document's quoted `start[].info`.
        ("sequence-start-info", format!("sequence:\n  - prompt: task.md\nstart:\n  - info: \"S {BOTH}\"\n"), PAIR.to_vec()),
    ]
}

#[test]
fn every_frontmatter_expression_site_answers_for_the_member_under_the_cursor() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(true));
    let mut failures = Vec::new();
    for (case, frontmatter, reads) in sites() {
        let text = marked(&document(&frontmatter));
        let found = answers(&mut fixture, &workspace, &format!("{case}.md"), &text);
        if let Err(panic) = std::panic::catch_unwind(|| assert_answers(case, &found, &reads)) {
            failures.push(panic.downcast_ref::<String>().cloned().unwrap_or_default());
        }
    }
    fixture.shutdown();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// R2-F1.8: two body interpolations keep their typed answers, one suggestion
/// each.
#[test]
fn body_interpolations_answer_once_per_read() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(true));
    let text = marked(&format!("---\ntitle: pids\n---\n\nBody {BOTH}\n"));
    let found = answers(&mut fixture, &workspace, "body.md", &text);
    fixture.shutdown();
    assert_answers("body", &found, &PAIR);
}

/// R2-F1.9: the same sites in a document no host identifies, and PID text
/// with no `{{ }}` in an identified title and body, get no PID answer.
#[test]
fn unidentified_documents_and_unmarked_text_get_no_pid_answer() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let mut fixture = session(&workspace, &host(true));
    for (case, frontmatter, reads) in sites() {
        let found = answers(&mut fixture, &workspace, &format!("plain-{case}.md"), &document(&frontmatter));
        assert_eq!(found.len(), reads.len(), "{case}");
        assert_silent(&format!("unidentified {case}"), &found);
    }
    let body = answers(&mut fixture, &workspace, "body-plain.md", &format!("---\ntitle: pids\n---\n\nBody {BOTH}\n"));
    assert_eq!(body.len(), 2);
    assert_silent("unidentified body", &body);
    let unmarked = marked("---\ntitle: Run current.claudine_pid / current.agent_pid\n---\n\nBody current.claudine_pid and current.agent_pid\n");
    let found = answers(&mut fixture, &workspace, "body-unmarked.md", &unmarked);
    fixture.shutdown();
    assert_eq!(found.len(), 4);
    assert_silent("unmarked text", &found);
}
