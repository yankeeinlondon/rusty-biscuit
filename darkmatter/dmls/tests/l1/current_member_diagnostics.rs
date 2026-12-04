//! A dotted `current` read whose first member the selected catalog does not
//! have fails composition (`ReservedRootPathUnknown`), so the editor reports
//! it as `dm.expression.unknown_current_member`, ranged on the member name,
//! at every expression site that gets the call check: body interpolation, a
//! frontmatter string, an `expression`-typed `$schema` value, a lifecycle
//! guard and action interpolation, a loop predicate, a `::filter` callback,
//! and a sequence task guard.
//!
//! Under Claudine's installed registration (the [`Fixture`] of
//! [`crate::claudine_schema_discovery`]) both PID members are known, so the
//! valid and parenthesized reads are clean while a misspelled PID and the
//! removed `current.ctx.*` nesting are flagged; the argument check of
//! `keys(current.claudine_pid)` still reports there. Under default
//! Darkmatter (a document outside the registering repository) and under a
//! host without the extension, `current.claudine_pid` itself is unknown.
//! Bare `current` and the placeholder selectors (`current['x']`,
//! `(current).x`) never fail at run time and stay clean everywhere.

use serde_json::{Value, json};

use crate::claudine_host::marked;
use crate::claudine_schema_discovery::{Fixture, initialize_params, open, uri_of};
use crate::common::{LspFixture, LspWorkspace};
use crate::union_item_editor::{open_text, position};

const UNKNOWN: &str = "dm.expression.unknown_current_member";
const INCOMPATIBLE: &str = "dm.expression.incompatible_call";

/// The `{READ}` placeholder each site template is instantiated with.
const READ: &str = "{READ}";

/// One session over Claudine's installed registration.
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

    /// The diagnostics of `text` opened as `name` inside the repository,
    /// where Claudine's registration applies, or outside it, where none
    /// does.
    fn diagnostics(&mut self, name: &str, text: &str, registered: bool) -> Vec<Value> {
        let path = match registered {
            true => self.fixture.document(name, text),
            false => self.fixture.outside(name, text),
        };
        let uri = uri_of(&path);
        if name.ends_with(".yaml") {
            self.lsp.notify("textDocument/didOpen", json!({
                "textDocument": { "uri": uri, "languageId": "yaml", "version": 1, "text": text }
            }));
        } else {
            open(&self.lsp, &uri, text);
        }
        self.lsp.wait_for_diagnostics(&uri)
    }
}

/// The `(start, end)` positions of every diagnostic with `code`.
fn ranges(diagnostics: &[Value], code: &str) -> Vec<(Value, Value)> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic["code"].as_str() == Some(code))
        .map(|diagnostic| (diagnostic["range"]["start"].clone(), diagnostic["range"]["end"].clone()))
        .collect()
}

/// The range of `member` in the first `read` of `text`.
fn member_range(text: &str, read: &str, member: &str) -> (Value, Value) {
    let at = text.find(read).unwrap_or_else(|| panic!("`{read}` in {text:?}")) + read.find(member).unwrap();
    (position(text, at), position(text, at + member.len()))
}

/// What one read must produce: `Some(member)` is one unknown-member error on
/// that name, `None` none.
const VARIANTS: [(&str, Option<&str>); 6] = [
    ("current.claudine_pid", None),
    ("current.agent_pid", None),
    ("(current.claudine_pid)", None),
    ("current.claudine_pidd", Some("claudine_pidd")),
    ("current.agent_pidx", Some("agent_pidx")),
    ("current.ctx.cwd", Some("ctx")),
];

/// Checks the selected reads under Claudine's registration, optionally including
/// the `keys(...)` argument control.
fn check_site(site: &str, template: &str, variants: &[(&str, Option<&str>)], check_call: bool) -> Vec<String> {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let mut failures = Vec::new();
    let extension = if template.starts_with("kind: sequence\n") { "yaml" } else { "md" };
    for (index, (read, expected)) in variants.iter().enumerate() {
        let text = template.replace(READ, read);
        let diagnostics = session.diagnostics(&format!("{site}-{index}.{extension}"), &text, true);
        let found = ranges(&diagnostics, UNKNOWN);
        let wanted: Vec<_> = expected.iter().map(|member| member_range(&text, read, member)).collect();
        if found != wanted {
            failures.push(format!("{site} `{read}`: expected {wanted:?}, found {diagnostics:#?}"));
        }
    }
    if check_call {
        let call = "keys(current.claudine_pid)";
        let text = template.replace(READ, call);
        let diagnostics = session.diagnostics(&format!("{site}-keys.{extension}"), &text, true);
        if ranges(&diagnostics, INCOMPATIBLE).is_empty() || !ranges(&diagnostics, UNKNOWN).is_empty() {
            failures.push(format!("{site} `{call}`: one argument error, no member error: {diagnostics:#?}"));
        }
    }
    session.lsp.shutdown();
    failures
}

macro_rules! sites {
    ($($name:ident => $template:expr;)+) => {$(
        #[test]
        fn $name() {
            let failures = check_site(stringify!($name), $template, &VARIANTS, true);
            assert!(failures.is_empty(), "{}", failures.join("\n"));
        }
    )+};
}

sites! {
    // R3-F2.1
    body_interpolation => "---\nagent: claude\n---\n\nx {{ {READ} }}\n";
    // R3-F2.2
    frontmatter_title => "---\nagent: claude\ntitle: \"t {{ {READ} }}\"\n---\n\nBody\n";
    // R3-F2.3
    schema_expression_value => "---\nagent: claude\n$schema:\n  check: expression\ncheck: \"{READ}\"\n---\n\nBody\n";
    // R3-F2.4
    lifecycle_guard => "---\nagent: claude\nstart:\n  - when: \"{READ}\"\n    then: [{ info: one }]\n---\n\nBody\n";
    lifecycle_action_interpolation => "---\nagent: claude\nstart:\n  - info: \"pid {{ {READ} }}\"\n---\n\nBody\n";
    // R3-F2.5
    loop_predicate => "---\nagent: claude\nloop:\n  until: \"{READ}\"\n---\n\nBody\n";
    // R3-F2.6
    filter_callback => "---\nagent: claude\n$schema:\n  team: '{ name: string(required) }[](required)'\n---\n\n::filter team \"p => p.name == {READ}\"\n{{ p.name }}\n::end-filter\n";
}

/// The reads that are valid whatever the catalog: bare `current`, a built-in
/// member and what follows it, and the placeholder selectors.
const ALWAYS_CLEAN: [&str; 5] =
    ["keys(current)", "current.branch", "current.branch.name", "current['claudine_pidd']", "(current).claudine_pidd"];

/// R3-F2.8: a PID read is unknown under default Darkmatter, in the body and a
/// frontmatter string alike, and known under Claudine; the always-valid
/// reads are clean under both.
#[test]
fn default_darkmatter_has_no_pid_member_and_placeholders_stay_clean() {
    let workspace = LspWorkspace::new();
    let mut session = Session::start(&workspace);
    let mut failures = Vec::new();
    for (index, template) in
        ["---\ntitle: pids\n---\n\nx {{ {READ} }}\n", "---\ntitle: \"t {{ {READ} }}\"\n---\n\nBody\n"].iter().enumerate()
    {
        let text = template.replace(READ, "current.claudine_pid");
        let found = ranges(&session.diagnostics(&format!("default-pid-{index}.md"), &text, false), UNKNOWN);
        if found != [member_range(&text, "current.claudine_pid", "claudine_pid")] {
            failures.push(format!("default {index}: the PID is unknown: {found:?}"));
        }
        for (clean, read) in ALWAYS_CLEAN.iter().enumerate() {
            let text = template.replace(READ, read);
            for registered in [false, true] {
                // `agent` makes Claudine's registration identify the document.
                let text = if registered { text.replacen("---\n", "---\nagent: claude\n", 1) } else { text.clone() };
                let name = format!("clean-{index}-{clean}-{registered}.md");
                let found = ranges(&session.diagnostics(&name, &text, registered), UNKNOWN);
                if !found.is_empty() {
                    failures.push(format!("`{read}` (registered: {registered}): clean, found {found:?}"));
                }
            }
        }
    }
    session.lsp.shutdown();
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// R3-F2.8: a host the document selects whose catalog does not extend
/// `current` leaves a PID read unknown, while a built-in member stays known.
#[test]
fn a_host_without_the_extension_leaves_the_pid_unknown() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let mut fixture = crate::current_members::session(&workspace, &crate::current_members::host(false));
    let text = marked("---\ntitle: pids\n---\n\n{{ current.claudine_pid }} {{ current.branch }}\n");
    let (_, diagnostics) = open_text(&mut fixture, &workspace, "no-extension.md", &text);
    fixture.shutdown();
    assert_eq!(
        ranges(&diagnostics, UNKNOWN),
        [member_range(&text, "current.claudine_pid", "claudine_pid")],
        "{diagnostics:#?}"
    );
}

fn check_sequence_task_guard(variants: &[(&str, Option<&str>)], check_call: bool) {
    assert!(variants.len() <= 3, "partition additional reads into another case before growing this group");
    let failures = check_site("sequence_task_guard", "kind: sequence\nsequence:\n  - name: one\n    prompt: ./task.md\n    when: \"{READ}\"\n", variants, check_call);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn sequence_task_guard_known() {
    check_sequence_task_guard(&VARIANTS[..3], true);
}

#[test]
fn sequence_task_guard_unknown() {
    check_sequence_task_guard(&VARIANTS[3..], false);
}
