//! Every check after the root's `initialize` judges the state the real run
//! holds there, on every route. One table sweeps what `initialize` does
//! (mutation) × where the document reads the target (construct) × the route
//! × whether the document tolerates invalid references (allowance), with the
//! real run of the same files as the oracle for the dry run:
//!
//! - when the real run launches the provider, the dry run reports no error
//!   (every check is proven, or `not checked` as known only at launch);
//! - when the real run stops before the launch, the dry run refuses the same
//!   target, or leaves the check `not checked`;
//! - no dry-run error ever names a target the real run read successfully,
//!   which is the stale value the class of defect reported.
//!
//! Which target the real run reads differs by route (a standalone
//! document's `set` does not reach its own composition unless it loops, a
//! rewrite of its own frontmatter does, and a looping document and a
//! sequence's root body step compose against the `set` values), so the table asserts the relation, never a hand-written
//! expectation that could restate the defect.
//!
//! The real runs use the compiled `claudine-fake-goose`, which appends one
//! line per launch to `PROVIDER_MARKER`.

use std::fs;
use std::path::PathBuf;

use serde_json::Value;

use crate::common::{CliProcessFixture, strip_ansi};

#[derive(Clone, Copy, Debug)]
enum Mutation {
    /// `set: { target: ./new.md }`.
    Set,
    /// `set_frontmatter` of the root's own `target` to `./new.md`.
    RewriteOwnFrontmatter,
    /// `ensure_file` creates `./old.md`.
    CreateFile,
    /// `append_line` adds a line to `./old.md`.
    AppendToFile,
    /// Control: `set` of an unrelated key.
    Unrelated,
    /// Control: no `initialize`.
    None,
    /// [`Self::Set`] as the call `set('target', './new.md')`.
    SetCall,
    /// [`Self::RewriteOwnFrontmatter`] as a `set_frontmatter(…)` call.
    RewriteOwnFrontmatterCall,
    /// [`Self::CreateFile`] as an `ensure_file(…)` call.
    CreateFileCall,
}

#[derive(Clone, Copy, Debug)]
enum Construct {
    /// A body `::file` (Darkmatter's own table also sweeps `::code` and
    /// `epilogue:`, which share these readers).
    File,
    Prologue,
}

#[derive(Clone, Copy, Debug)]
enum Route {
    Compose,
    InlineCompose,
    /// `compose` of a document with a one-pass `loop:`.
    LoopCompose,
    /// `inline-compose` of a document with a one-pass `loop:`.
    LoopInline,
    Sequence,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Present {
    Old,
    New,
}

impl Mutation {
    fn stack(self) -> &'static str {
        match self {
            Self::Set => "initialize:\n  - set: {target: ./new.md}\n",
            Self::RewriteOwnFrontmatter => "initialize:\n  - set_frontmatter: [doc.md, target, ./new.md]\n",
            Self::CreateFile => "initialize:\n  - ensure_file: [old.md, \"OLD-CREATED\"]\n",
            Self::AppendToFile => "initialize:\n  - append_line: [old.md, \"OLD-APPENDED\"]\n",
            Self::Unrelated => "initialize:\n  - set: {other: ./new.md}\n",
            Self::None => "",
            Self::SetCall => "initialize:\n  - \"set('target', './new.md')\"\n",
            Self::RewriteOwnFrontmatterCall => "initialize:\n  - \"set_frontmatter('doc.md', 'target', './new.md')\"\n",
            Self::CreateFileCall => "initialize:\n  - \"ensure_file('old.md', 'OLD-CREATED')\"\n",
        }
    }
}

fn document(mutation: Mutation, construct: Construct, route: Route, tolerant: bool) -> String {
    let (section, body) = match construct {
        Construct::File => (String::new(), "::file {{ target }}"),
        Construct::Prologue => ("prologue: \"{{ target }}\"\n".to_string(), ""),
    };
    let tolerant = if tolerant { "ignore_invalid: true\n" } else { "" };
    let head = format!("agent: goose\n{}target: ./old.md\n{section}{tolerant}", mutation.stack());
    let looping = "n: 0\nloop:\n  while: \"n < 1\"\n  action: increment(n)\n";
    match route {
        Route::Compose => format!("---\n{head}---\nVisible.\n\n{body}\n"),
        Route::InlineCompose => format!("---\n{head}prompt: |\n  Visible.\n\n  {body}\n---\n"),
        Route::LoopCompose => format!("---\n{head}{looping}---\nVisible.\n\n{body}\n"),
        Route::LoopInline => format!("---\n{head}{looping}prompt: |\n  Visible.\n\n  {body}\n---\n"),
        Route::Sequence => format!("---\n{head}sequence:\n  - name: body\n---\nVisible.\n\n{body}\n"),
    }
}

fn command(route: Route) -> [&'static str; 2] {
    match route {
        Route::Compose | Route::LoopCompose => ["compose", "doc.md"],
        Route::InlineCompose | Route::LoopInline => ["inline-compose", "doc.md"],
        Route::Sequence => ["sequence", "doc.md"],
    }
}

fn staged(name: &str, document: &str, present: Present) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fs::copy(
        biscuit_test_harness::bin_exe!("claudine-fake-goose"),
        fixture.bin_dir().join(format!("goose{}", std::env::consts::EXE_SUFFIX)),
    )
    .expect("the fake provider is built with `test-fixtures`");
    fs::write(fixture.cwd().join("doc.md"), document).unwrap();
    let (file, text) = match present {
        Present::Old => ("old.md", "OLD\n"),
        Present::New => ("new.md", "NEW\n"),
    };
    fs::write(fixture.cwd().join(file), text).unwrap();
    fixture
}

fn marker(fixture: &CliProcessFixture) -> PathBuf {
    fixture.cwd().join("provider-launched.txt")
}

/// Every row as `(code, severity, message)`, and the row's whole JSON text.
fn rows(envelope: &Value) -> Vec<(String, String, String)> {
    envelope["diagnostics"]
        .as_array()
        .map(|rows| {
            rows.iter()
                .map(|row| (row["code"].as_str().unwrap_or_default().to_string(), row["severity"].as_str().unwrap_or_default().to_string(), row.to_string()))
                .collect()
        })
        .unwrap_or_default()
}

fn assert_row(mutation: Mutation, construct: Construct, route: Route, present: Present, tolerant: bool) {
    let label = format!("{mutation:?} × {construct:?} × {route:?} × {present:?} × tolerant={tolerant}");
    let text = document(mutation, construct, route, tolerant);
    let name = format!("init-matrix-{mutation:?}-{construct:?}-{route:?}-{present:?}-{tolerant}").to_lowercase();
    let args = command(route);

    let dry = staged(&format!("{name}-dry"), &text, present);
    let output = dry.command().env("PROVIDER_MARKER", marker(&dry)).args(args).args(["--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{label}: {error}: {stdout}"));
    assert!(!marker(&dry).exists(), "{label}: a dry run launched a provider");
    let rows = rows(&envelope);
    let errors: Vec<&String> = rows.iter().filter(|(_, severity, _)| severity == "error").map(|(_, _, row)| row).collect();
    let unchecked = rows.iter().any(|(code, _, _)| code == "dm.check.not_checked");

    let real = staged(&format!("{name}-real"), &text, present);
    let output = real.command().env("PROVIDER_MARKER", marker(&real)).args(args).output().unwrap();
    let real_stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    // The checks all come before the launch, so the real run's verdict is
    // whether it launched the provider (an inline run then also needs the
    // agent to write the body, which the fake one does not).
    let real_succeeded = marker(&real).exists();

    if real_succeeded {
        assert!(errors.is_empty(), "{label}: the real run succeeds, so the dry run reports no error: {errors:#?}\nreal: {real_stderr}");
        return;
    }
    // The real run stopped: the dry run refuses what it refused, or leaves
    // the check to launch. An error naming the other target is a verdict on
    // a value the run never read.
    let named = |target: &str| real_stderr.contains(&format!("{target}.md"));
    for target in ["old", "new"] {
        if !named(target) {
            assert!(
                !errors.iter().any(|row| row.contains(&format!("./{target}.md"))),
                "{label}: the real run never refused `{target}.md`: {errors:#?}\nreal: {real_stderr}"
            );
        }
    }
    assert!(!errors.is_empty() || unchecked, "{label}: the real run failed, so the dry run must refuse or defer: {rows:#?}\nreal: {real_stderr}");
}

/// One `#[test]` per route, mutation, construct, and file state, under the
/// default allowance or a document that tolerates invalid references. A row
/// is two spawned runs, which are most of its time, so nextest schedules the
/// rows: two file states side by side in one test doubled its processes and
/// took a loaded host past the L1 budget.
macro_rules! matrix {
    ($($name:ident: $route:ident, $mutation:ident, $construct:ident, $tolerant:expr;)*) => {$(
        mod $name {
            use super::*;

            #[test]
            fn with_the_old_file() {
                assert_row(Mutation::$mutation, Construct::$construct, Route::$route, Present::Old, $tolerant);
            }

            #[test]
            fn with_the_new_file() {
                assert_row(Mutation::$mutation, Construct::$construct, Route::$route, Present::New, $tolerant);
            }
        }
    )*};
}

matrix! {
    compose_file_after_a_set: Compose, Set, File, false;
    compose_prologue_after_a_set: Compose, Set, Prologue, false;
    compose_tolerated_file_after_a_set: Compose, Set, File, true;
    compose_file_after_rewriting_its_own_frontmatter: Compose, RewriteOwnFrontmatter, File, false;
    compose_prologue_after_rewriting_its_own_frontmatter: Compose, RewriteOwnFrontmatter, Prologue, false;
    compose_tolerated_file_after_rewriting_its_own_frontmatter: Compose, RewriteOwnFrontmatter, File, true;
    compose_file_after_creating_it: Compose, CreateFile, File, false;
    compose_prologue_after_creating_it: Compose, CreateFile, Prologue, false;
    compose_tolerated_file_after_creating_it: Compose, CreateFile, File, true;
    compose_file_after_appending_to_it: Compose, AppendToFile, File, false;
    compose_prologue_after_appending_to_it: Compose, AppendToFile, Prologue, false;
    compose_file_after_an_unrelated_set: Compose, Unrelated, File, false;
    compose_prologue_after_an_unrelated_set: Compose, Unrelated, Prologue, false;
    compose_file_without_initialize: Compose, None, File, false;
    compose_prologue_without_initialize: Compose, None, Prologue, false;

    inline_file_after_a_set: InlineCompose, Set, File, false;
    inline_prologue_after_a_set: InlineCompose, Set, Prologue, false;
    inline_tolerated_file_after_a_set: InlineCompose, Set, File, true;
    inline_file_after_rewriting_its_own_frontmatter: InlineCompose, RewriteOwnFrontmatter, File, false;
    inline_prologue_after_rewriting_its_own_frontmatter: InlineCompose, RewriteOwnFrontmatter, Prologue, false;
    inline_tolerated_file_after_rewriting_its_own_frontmatter: InlineCompose, RewriteOwnFrontmatter, File, true;
    inline_file_after_creating_it: InlineCompose, CreateFile, File, false;
    inline_prologue_after_creating_it: InlineCompose, CreateFile, Prologue, false;
    inline_tolerated_file_after_creating_it: InlineCompose, CreateFile, File, true;
    inline_file_after_appending_to_it: InlineCompose, AppendToFile, File, false;
    inline_prologue_after_appending_to_it: InlineCompose, AppendToFile, Prologue, false;
    inline_file_after_an_unrelated_set: InlineCompose, Unrelated, File, false;
    inline_prologue_after_an_unrelated_set: InlineCompose, Unrelated, Prologue, false;
    inline_file_without_initialize: InlineCompose, None, File, false;
    inline_prologue_without_initialize: InlineCompose, None, Prologue, false;

    loop_compose_file_after_a_set: LoopCompose, Set, File, false;
    loop_compose_prologue_after_a_set: LoopCompose, Set, Prologue, false;
    loop_compose_tolerated_file_after_a_set: LoopCompose, Set, File, true;
    loop_compose_file_after_an_unrelated_set: LoopCompose, Unrelated, File, false;
    loop_compose_file_after_rewriting_its_own_frontmatter: LoopCompose, RewriteOwnFrontmatter, File, false;
    loop_compose_file_without_initialize: LoopCompose, None, File, false;
    loop_inline_file_after_a_set: LoopInline, Set, File, false;
    loop_inline_prologue_after_a_set: LoopInline, Set, Prologue, false;
    loop_inline_file_after_an_unrelated_set: LoopInline, Unrelated, File, false;

    sequence_file_after_a_set: Sequence, Set, File, false;
    sequence_prologue_after_a_set: Sequence, Set, Prologue, false;
    sequence_tolerated_file_after_a_set: Sequence, Set, File, true;
    sequence_file_after_rewriting_its_own_frontmatter: Sequence, RewriteOwnFrontmatter, File, false;
    sequence_prologue_after_rewriting_its_own_frontmatter: Sequence, RewriteOwnFrontmatter, Prologue, false;
    sequence_tolerated_file_after_rewriting_its_own_frontmatter: Sequence, RewriteOwnFrontmatter, File, true;
    sequence_file_after_creating_it: Sequence, CreateFile, File, false;
    sequence_prologue_after_creating_it: Sequence, CreateFile, Prologue, false;
    sequence_tolerated_file_after_creating_it: Sequence, CreateFile, File, true;
    sequence_file_after_appending_to_it: Sequence, AppendToFile, File, false;
    sequence_prologue_after_appending_to_it: Sequence, AppendToFile, Prologue, false;
    sequence_file_after_an_unrelated_set: Sequence, Unrelated, File, false;
    sequence_prologue_after_an_unrelated_set: Sequence, Unrelated, Prologue, false;
    sequence_file_without_initialize: Sequence, None, File, false;
    sequence_prologue_without_initialize: Sequence, None, Prologue, false;

    lifecycle_call_form_compose_file_after_rewriting_its_own_frontmatter: Compose, RewriteOwnFrontmatterCall, File, false;
    lifecycle_call_form_compose_file_after_creating_it: Compose, CreateFileCall, File, false;
    lifecycle_call_form_loop_compose_file_after_a_set: LoopCompose, SetCall, File, false;
    lifecycle_call_form_sequence_file_after_a_set: Sequence, SetCall, File, false;
    lifecycle_call_form_sequence_prologue_after_a_set: Sequence, SetCall, Prologue, false;
    lifecycle_call_form_sequence_file_after_rewriting_its_own_frontmatter: Sequence, RewriteOwnFrontmatterCall, File, false;
    lifecycle_call_form_sequence_file_after_creating_it: Sequence, CreateFileCall, File, false;
}

/// A sequence whose eager required `topic` only an `initialize` branch under
/// `condition` assigns.
fn branch_assigned_topic(condition: &str) -> String {
    format!(
        "---\nagent: goose\n$schema:\n  topic: string(required; eager)\ninitialize:\n  - when: \"{condition}\"\n    then:\n      - set: {{topic: a}}\nsequence:\n  - name: body\n---\nRead {{{{ topic }}}}.\n"
    )
}

/// A real sequence that stops at preflight reports what the check finds in
/// the state the run stopped in: its `initialize` has run, so an input that
/// stack would assign under a branch it did not take is missing, not left
/// for launch.
#[test]
fn a_real_preflight_report_judges_the_inputs_initialize_left() {
    let fixture = staged("init-report-skipped-branch", &branch_assigned_topic("false"), Present::Old);
    let output = fixture.command().env("PROVIDER_MARKER", marker(&fixture)).args(["sequence", "doc.md"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(1), "{stderr}");
    assert!(!marker(&fixture).exists(), "{stderr}");
    assert!(stderr.contains("Sequence preflight found 1 error"), "{stderr}");
    assert!(stderr.contains("`topic` (string) is required and has no value"), "{stderr}");
}

/// The control for the report above: the same sequence launches when
/// `initialize` takes the branch that assigns the input.
#[test]
fn a_real_sequence_launches_when_initialize_assigns_the_required_input() {
    let fixture = staged("init-report-taken-branch", &branch_assigned_topic("true"), Present::Old);
    let output = fixture.command().env("PROVIDER_MARKER", marker(&fixture)).args(["sequence", "doc.md"]).output().unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    assert!(marker(&fixture).exists(), "{stderr}");
}

/// `(name, frontmatter, body, command, extra argument, real run launches)`.
type AssignedCase = (&'static str, String, &'static str, &'static str, Option<&'static str>, bool);

/// One value `initialize` assigns, read where only a run that composes it can
/// judge it: a looping root composes it over the document's own value and the
/// caller's, so a dry run leaves it to launch and reports no verdict on the
/// value held before the stack ran. A sequence reads it the same way. Each
/// case's real run is the oracle, and the standalone control, whose `set`
/// does not reach its composition, keeps the verdict on its own value.
///
/// One `#[test]` per case, named as the case with `_` for `-`.
macro_rules! judged_at_launch {
    ($($name:ident,)*) => {
        mod an_assigned_value_is_judged_at_launch {
            use super::*;

            const STAMPED: &[&str] = &[$(stringify!($name)),*];

            $(
                #[test]
                fn $name() {
                    let name = stringify!($name).replace('_', "-");
                    let cases = assigned_cases();
                    let case = cases.iter().find(|case| case.0 == name).unwrap_or_else(|| panic!("no case is named `{name}`"));
                    assert_judged_at_launch(case);
                }
            )*

            #[test]
            fn every_case_has_exactly_one_test() {
                let cases: Vec<String> = assigned_cases().iter().map(|case| case.0.replace('-', "_")).collect();
                assert_eq!(cases, STAMPED);
            }
        }
    };
}

judged_at_launch! {
    loop_fixes_optional,
    loop_fixes_required,
    loop_breaks_required,
    sequence_breaks_required,
    loop_selects_block,
    loop_empties_section,
    loop_replaces_setter,
    loop_replaces_missing_setter,
}

fn assigned_schema(required: &str, assigned: &str, authored: &str) -> String {
    format!("$schema:\n  kind: enum(a{required})\ninitialize:\n  - set: {{kind: {assigned}}}\n{authored}")
}

/// The schema cases first, then the content ones.
fn assigned_cases() -> [AssignedCase; 8] {
    const LOOP: &str = "n: 0\nloop:\n  while: \"n < 1\"\n  action: increment(n)\n";
    const SEQUENCE: &str = "sequence:\n  - name: body\n";
    let schema = assigned_schema;
    [
        ("loop-fixes-optional", format!("{}{LOOP}", schema("", "a", "kind: b\n")), "Kind {{ kind }}.", "compose", None, true),
        ("loop-fixes-required", format!("{}{LOOP}", schema("; required", "a", "")), "Pass.", "compose", None, true),
        ("loop-breaks-required", format!("{}{LOOP}", schema("; required", "b", "kind: a\n")), "Pass.", "compose", None, false),
        ("sequence-breaks-required", format!("{}{SEQUENCE}", schema("; required", "b", "kind: a\n")), "Pass.", "sequence", None, false),
        (
            "loop-selects-block",
            format!("initialize:\n  - set: {{emit: true}}\nemit: false\n{LOOP}"),
            "::block when=emit\nShown.\n::end-block",
            "compose",
            None,
            true,
        ),
        (
            "loop-empties-section",
            format!("initialize:\n  - set: {{prologue: []}}\nprologue: ./gone.md\n{LOOP}"),
            "Visible.",
            "compose",
            None,
            true,
        ),
        (
            "loop-replaces-setter",
            format!("initialize:\n  - set: {{target: ./gone.md}}\n{LOOP}"),
            "::file {{ target }}",
            "compose",
            Some("target=./old.md"),
            false,
        ),
        (
            "loop-replaces-missing-setter",
            format!("initialize:\n  - set: {{prologue: []}}\n{LOOP}"),
            "Visible.",
            "compose",
            Some("prologue=./gone.md"),
            true,
        ),
    ]
}

fn assert_judged_at_launch((name, head, body, command, extra, launches): &AssignedCase) {
    let text = format!("---\nagent: goose\n{head}---\n{body}\n");
    let args: Vec<&str> = [*command, "doc.md"].into_iter().chain(*extra).collect();
    let dry = staged(&format!("init-assigned-{name}-dry"), &text, Present::Old);
    let output = dry.command().env("PROVIDER_MARKER", marker(&dry)).args(&args).args(["--dry-run", "--json"]).output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    let envelope: Value = serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{name}: {error}: {stdout}"));
    assert_eq!(output.status.code(), Some(0), "{name}: {envelope:#}");
    assert!(rows(&envelope).iter().any(|(code, _, _)| code == "dm.check.not_checked"), "{name}: {envelope:#}");

    let real = staged(&format!("init-assigned-{name}-real"), &text, Present::Old);
    let output = real.command().env("PROVIDER_MARKER", marker(&real)).args(&args).output().unwrap();
    assert_eq!(marker(&real).exists(), *launches, "{name}: {}", String::from_utf8_lossy(&output.stderr));
}

#[test]
fn a_standalone_roots_assignment_keeps_the_verdict_on_its_own_value() {
    // `eager`, so the dry run's launch verdict demands the value it holds.
    let text = format!("---\nagent: goose\n{}---\nPass.\n", assigned_schema("; required; eager", "a", ""));
    let fixture = staged("init-assigned-standalone-control", &text, Present::Old);
    let output = fixture
        .command()
        .env("PROVIDER_MARKER", marker(&fixture))
        .args(["compose", "doc.md", "--dry-run", "--json"])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_eq!(output.status.code(), Some(2), "{stdout}");
    assert!(stdout.contains("parameters/missing"), "{stdout}");
}
