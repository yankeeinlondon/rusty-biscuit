//! A sequence task's `when:` guard is an expression under Claudine's
//! installed registration, at every depth the shared task declaration
//! reaches: a root step, a step of an inline `sequence:`, and a leg under
//! `group.tasks`. Each `current.<pid>` read in a guard gets the answers a
//! lifecycle guard's read gets (one completion over the typed read, a typed
//! hover, navigation to the member's key in the installed `current.yaml`),
//! whatever the YAML layout, and an incompatible argument is flagged there
//! as in a lifecycle guard. A `when` key that is data (under `with:`, or in
//! an undeclared mapping) answers nothing, and a misplaced `group.when`
//! stays an unknown key.
//!
//! Documents live in the [`Fixture`] repository of
//! [`crate::claudine_schema_discovery`], which installs Claudine's
//! registration byte for byte, so the shipped schemas type them.

use serde_json::{Value, json};

use crate::claudine_schema_discovery::{Fixture, initialize_params, open, uri_of};
use crate::common::{LspFixture, LspWorkspace};
use crate::current_members::{defined_at, hover_text, key_in};
use crate::union_item_editor::{Document, position, request};

/// Claudine's installed `current` extension.
const CURRENT: &str = include_str!("../../../../claudine/registration/current.yaml");

/// The PID members with their declared types (only `agent_pid` nullable).
const MEMBERS: [(&str, &str); 2] =
    [("claudine_pid", "number(integer;min(1);required)"), ("agent_pid", "number(integer;min(1)) | null")];

/// What the editor answered for one `current.<member>` read.
#[derive(Debug)]
struct Answer {
    member: &'static str,
    /// The completion items labeled `current.<member>` with the member's
    /// first two characters typed.
    completions: Vec<Value>,
    /// The completion request's cursor and where the read starts.
    typed: (Value, Value),
    hover: String,
    definition: Option<(String, u64, u64, u64)>,
}

/// One session over the installed Claudine registration.
struct Session<'w> {
    fixture: Fixture,
    lsp: LspFixture<'w>,
}

impl<'w> Session<'w> {
    fn start(workspace: &'w LspWorkspace) -> Self {
        let fixture = Fixture::new(workspace.path());
        let mut lsp = LspFixture::start_with_snapshot(workspace, fixture.snapshot());
        lsp.initialize(initialize_params(&fixture.repo()));
        Self { fixture, lsp }
    }

    /// Opens `text` as `name` in the Claudine package and returns it with
    /// its published diagnostics.
    fn open(&mut self, name: &str, text: &str) -> (Document, Vec<Value>) {
        let uri = uri_of(&self.fixture.document(name, text));
        if name.ends_with(".yaml") {
            self.lsp.notify("textDocument/didOpen", json!({
                "textDocument": { "uri": uri, "languageId": "yaml", "version": 1, "text": text }
            }));
        } else {
            open(&self.lsp, &uri, text);
        }
        let diagnostics = self.lsp.wait_for_diagnostics(&uri);
        (Document { uri, text: text.to_string() }, diagnostics)
    }

    /// One answer per `current.<pid>` read in the document, in order.
    fn answers(&mut self, name: &str, text: &str) -> Vec<Answer> {
        let (document, _) = self.open(name, text);
        let mut found = Vec::new();
        for (at, _) in text.match_indices("current.") {
            let member_start = at + "current.".len();
            let Some((member, _)) = MEMBERS.iter().find(|(member, _)| text[member_start..].starts_with(member)) else {
                continue;
            };
            let inside = member_start + 2;
            let completion = request(&mut self.lsp, "textDocument/completion", &document, inside);
            let items = completion.get("items").unwrap_or(&completion).as_array().cloned().unwrap_or_default();
            let label = format!("current.{member}");
            found.push(Answer {
                member,
                completions: items.into_iter().filter(|item| item["label"].as_str() == Some(label.as_str())).collect(),
                typed: (position(text, inside), position(text, at)),
                hover: hover_text(&request(&mut self.lsp, "textDocument/hover", &document, inside)),
                definition: defined_at(&request(&mut self.lsp, "textDocument/definition", &document, inside)),
            });
        }
        found
    }
}

/// Where `member` is declared in the installed [`CURRENT`].
fn declared(member: &str) -> Option<(String, u64, u64, u64)> {
    let (line, character) = key_in(CURRENT, member);
    Some(("current.yaml".to_string(), line, character, character + member.len() as u64))
}

/// Asserts `found` holds one PID pair per expected site and every read gets
/// all three answers.
fn assert_answers(case: &str, found: &[Answer], pairs: usize) -> Result<(), String> {
    let members: Vec<&str> = found.iter().map(|answer| answer.member).collect();
    let expected: Vec<&str> = (0..pairs).flat_map(|_| ["claudine_pid", "agent_pid"]).collect();
    if members != expected {
        return Err(format!("{case}: reads {members:?}, expected {expected:?}"));
    }
    for (index, answer) in found.iter().enumerate() {
        let (member, ty) = MEMBERS.iter().find(|(member, _)| *member == answer.member).unwrap();
        let read = format!("{case} read {index} (current.{member})");
        if answer.completions.len() != 1 {
            return Err(format!("{read}: one suggestion: {:?}", answer.completions));
        }
        let range = &answer.completions[0]["textEdit"]["range"];
        if (&range["end"], &range["start"]) != (&answer.typed.0, &answer.typed.1) {
            return Err(format!("{read}: the edit replaces the typed read: {range}"));
        }
        if !answer.hover.contains(&format!("**`current.{member}`** — `{ty}`")) {
            return Err(format!("{read}: hover names the member and its type: {}", answer.hover));
        }
        if answer.definition != declared(member) {
            return Err(format!("{read}: definition {:?}", answer.definition));
        }
    }
    Ok(())
}

/// The quoted guard, and the same guard as a literal or folded block under
/// `indent`.
const GUARD: &str = "\"current.claudine_pid > 0 && current.agent_pid == null\"";

fn guard_block(indicator: &str, indent: &str) -> String {
    format!("{indicator}\n{indent}current.claudine_pid > 0 &&\n{indent}current.agent_pid == null\n")
}

/// `(case, declarations, PID pairs)` for every site, each in its own
/// document: the task guards of R3-F1.1 to R3-F1.4 and the lifecycle and
/// loop controls of R3-F1.6 and R3-F1.7.
fn sites() -> Vec<(&'static str, String, usize)> {
    vec![
        // R3-F1.1: a root step's quoted guard in a block and a flow mapping.
        ("root-block", format!("sequence:\n  - name: one\n    prompt: ./task.md\n    when: {GUARD}\n"), 1),
        ("root-flow", format!("sequence:\n  - {{ name: one, prompt: ./task.md, when: {GUARD} }}\n"), 1),
        // R3-F1.2: the same guard as a literal and a folded block.
        ("root-literal", format!("sequence:\n  - name: one\n    prompt: ./task.md\n    when: {}", guard_block("|", "      ")), 1),
        ("root-folded", format!("sequence:\n  - name: one\n    prompt: ./task.md\n    when: {}", guard_block(">-", "      ")), 1),
        // R3-F1.3: beside an inline `sequence:` and beside a prompt in it.
        (
            "inline-sequence",
            format!(
                "sequence:\n  - name: outer\n    when: {GUARD}\n    sequence:\n      - name: inner\n        prompt: ./task.md\n        when: {}",
                guard_block(">-", "          ")
            ),
            2,
        ),
        // R3-F1.4: beside `group:` and beside a prompt leg in `group.tasks`.
        (
            "group",
            format!(
                "sequence:\n  - when: {GUARD}\n    group:\n      tasks:\n        - name: leg\n          prompt: ./task.md\n          when: {GUARD}\n"
            ),
            2,
        ),
        // R3-F1.6: root `start[].when`, `loop.while`, `loop.until`, and
        // `loop.gate[].when`.
        (
            "root-lifecycle",
            format!(
                "sequence:\n  - name: one\nstart:\n  - when: {GUARD}\n    then: [{{ info: one }}]\nloop:\n  while: {GUARD}\n  until: {}  gate:\n    - when: {GUARD}\n      then: [{{ info: two }}]\n",
                guard_block(">-", "    ")
            ),
            4,
        ),
        // R3-F1.7: an inline sequence's and a group's `start[].when` and
        // folded `loop.until`.
        (
            "nested-lifecycle",
            format!(
                "sequence:\n  - name: outer\n    sequence:\n      - prompt: ./task.md\n    start:\n      - when: {GUARD}\n        then: [{{ info: one }}]\n    loop:\n      until: {}  - group:\n      tasks:\n        - {{ name: leg, prompt: ./task.md }}\n      start:\n        - when: {GUARD}\n          then: [{{ info: two }}]\n      loop:\n        until: {}",
                guard_block(">-", "        "),
                guard_block(">-", "          "),
            ),
            4,
        ),
    ]
}

fn check_task_guard_site(case: &str) {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let (_, declarations, pairs) = sites().into_iter().find(|(name, _, _)| *name == case).expect("declared site");
    let (name, text) = if case == "root-lifecycle" {
        (format!("{case}.md"), format!("---\n{declarations}---\n\nBody\n"))
    } else {
        (format!("{case}.yaml"), format!("kind: sequence\n{declarations}"))
    };
    let found = session.answers(&name, &text);
    session.lsp.shutdown();
    assert_answers(case, &found, pairs).unwrap_or_else(|failure| panic!("{failure}"));
}

macro_rules! task_guard_sites {
    ($($test:ident => $case:literal;)*) => {
        const TESTED_SITES: &[&str] = &[$($case),*];
        $(#[test]
        fn $test() {
            check_task_guard_site($case);
        })*
    };
}

task_guard_sites! {
    task_guards_root_block => "root-block";
    task_guards_root_flow => "root-flow";
    task_guards_root_literal => "root-literal";
    task_guards_root_folded => "root-folded";
    task_guards_inline_sequence => "inline-sequence";
    task_guards_group => "group";
    task_guards_markdown_root_lifecycle => "root-lifecycle";
    task_guards_nested_lifecycle => "nested-lifecycle";
}

#[test]
fn task_guards_answer_for_pid_members_at_every_depth() {
    let declarations = sites();
    let declared: std::collections::BTreeSet<_> = declarations.iter().map(|(case, _, _)| *case).collect();
    let tested: std::collections::BTreeSet<_> = TESTED_SITES.iter().copied().collect();
    assert_eq!(declared, tested, "every depth and layout has a scheduled test");
    assert_eq!(declared.len(), declarations.len(), "each site has a distinct name");
    assert_eq!(tested.len(), TESTED_SITES.len(), "each site is scheduled once");
}

#[test]
fn task_guards_leave_data_when_untyped() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let data = format!(
        "kind: sequence\nsequence:\n  - name: one\n    prompt: ./task.md\n    with:\n      when: {GUARD}\nschedule:\n  when: {GUARD}\n"
    );
    let found = session.answers("data-when.yaml", &data);
    session.lsp.shutdown();
    assert_eq!(found.len(), 4, "{found:?}");
    for answer in &found {
        assert!(answer.completions.is_empty(), "data `when`: {answer:?}");
        assert!(!answer.hover.contains(&format!("current.{}", answer.member)), "data `when`: {answer:?}");
        assert_eq!(answer.definition, None, "data `when`: {answer:?}");
    }
}

#[test]
fn task_guards_local_kind_keeps_registered_globals_out() {
    let workspace = LspWorkspace::new();
    let fixture = Fixture::new(workspace.path());
    crate::claudine_schema_discovery::write(
        &fixture.repo().join("claudine/schemas/sequence.yaml"),
        "kind: yaml-schema\n$schema:\n  kind: literal(sequence; required)\n  sequence: unknown[]\n  when: expression\n",
    );
    let mut lsp = LspFixture::start_with_snapshot(&workspace, fixture.snapshot());
    lsp.initialize(initialize_params(&fixture.repo()));
    let mut session = Session { fixture, lsp };
    let text = format!("kind: sequence\nsequence: []\nwhen: {GUARD}\n");
    let found = session.answers("local-kind.yaml", &text);
    session.lsp.shutdown();
    assert_eq!(found.len(), 2, "{found:?}");
    for answer in found {
        assert!(answer.completions.is_empty(), "the local definition owns the kind: {answer:?}");
        assert!(!answer.hover.contains(&format!("**`current.{}`**", answer.member)), "{answer:?}");
        assert_eq!(answer.definition, None, "{answer:?}");
    }
}

#[test]
fn task_guards_malformed_yaml_expression_has_one_diagnostic() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = "kind: sequence\nsequence:\n  - name: one\n    prompt: ./task.md\n    when: '['\n";
    let (_, diagnostics) = session.open("malformed.yaml", text);
    session.lsp.shutdown();
    assert_eq!(diagnostics.len(), 1, "{diagnostics:#?}");
    assert_eq!(diagnostics[0]["code"], "expression/malformed");
    assert_eq!(diagnostics[0]["range"]["start"]["line"], 4);
}

/// The `dm.expression.incompatible_call` diagnostics of `diagnostics`, as
/// the 0-based lines they start on.
fn incompatible_lines(diagnostics: &[Value]) -> Vec<u64> {
    diagnostics
        .iter()
        .filter(|diagnostic| crate::common::matches_event_code(diagnostic, "dm.expression.incompatible_call"))
        .filter_map(|diagnostic| diagnostic["range"]["start"]["line"].as_u64())
        .collect()
}

/// R3-F1.5: an incompatible PID argument is flagged in a root step's guard
/// and a leg's guard as in a lifecycle guard.
#[test]
fn task_guards_check_pid_arguments() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let text = "kind: sequence\nsequence:\n  - name: one\n    prompt: ./task.md\n    when: \"keys(current.claudine_pid) == []\"\n  - group:\n      tasks:\n        - name: leg\n          prompt: ./task.md\n          when: \"first(current.agent_pid || 1) == 1\"\nstart:\n  - when: \"keys(current.claudine_pid) == []\"\n    then: [{ info: one }]\n  - when: \"first(current.agent_pid || 1) == 1\"\n    then: [{ info: two }]\n";
    let (_, diagnostics) = session.open("calls.yaml", text);
    session.lsp.shutdown();
    let lines = incompatible_lines(&diagnostics);
    for (line, site) in [(4, "root step guard"), (9, "leg guard"), (11, "lifecycle keys"), (13, "lifecycle first")] {
        assert!(lines.contains(&line), "{site} (line {line}) is flagged: {diagnostics:#?}");
    }
}

/// R3-F1.5: the same incompatible PID arguments in a Markdown document's
/// lifecycle guards are flagged as they are in a sequence.
#[test]
fn markdown_lifecycle_guards_check_pid_arguments() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let markdown = "---\nprompt: run\nstart:\n  - when: \"keys(current.claudine_pid) == []\"\n    then: [{ info: one }]\n  - when: \"first(current.agent_pid || 1) == 1\"\n    then: [{ info: two }]\n---\n";
    let (_, diagnostics) = session.open("lifecycle-calls.md", markdown);
    session.lsp.shutdown();
    assert_eq!(incompatible_lines(&diagnostics), [3, 5], "Markdown lifecycle guards remain typed: {diagnostics:#?}");
}

/// R3-F1.8: a misplaced `group.when` stays an unknown key of the closed group.
#[test]
fn a_misplaced_group_when_stays_unknown() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let misplaced = "kind: sequence\nsequence:\n  - group:\n      when: \"current.claudine_pid > 0\"\n      tasks:\n        - { name: leg, prompt: ./task.md }\n";
    let (_, diagnostics) = session.open("group-when.yaml", misplaced);
    session.lsp.shutdown();
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic["code"].as_str().is_some_and(|code| crate::common::matches_event_prefix(code, "dm.schema."))
            && diagnostic["message"].as_str().is_some_and(|message| message.contains("when"))),
        "a misplaced `group.when` is an unknown key: {diagnostics:#?}"
    );
}
