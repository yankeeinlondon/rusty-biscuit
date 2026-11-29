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
//! document's `set` does not reach its own composition, a rewrite of its own
//! frontmatter does, a sequence's root body step composes against the
//! `set` values), so the table asserts the relation, never a hand-written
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
    match route {
        Route::Compose => format!("---\n{head}---\nVisible.\n\n{body}\n"),
        Route::InlineCompose => format!("---\n{head}prompt: |\n  Visible.\n\n  {body}\n---\n"),
        Route::Sequence => format!("---\n{head}sequence:\n  - name: body\n---\nVisible.\n\n{body}\n"),
    }
}

fn command(route: Route) -> [&'static str; 2] {
    match route {
        Route::Compose => ["compose", "doc.md"],
        Route::InlineCompose => ["inline-compose", "doc.md"],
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

/// One `#[test]` per route, mutation, and construct, under the default
/// allowance or a document that tolerates invalid references; each runs
/// both file states side by side, since a spawned run is most of a row's
/// time.
macro_rules! matrix {
    ($($name:ident: $route:ident, $mutation:ident, $construct:ident, $tolerant:expr;)*) => {$(
        #[test]
        fn $name() {
            std::thread::scope(|scope| {
                for present in [Present::Old, Present::New] {
                    scope.spawn(move || assert_row(Mutation::$mutation, Construct::$construct, Route::$route, present, $tolerant));
                }
            });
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
}

/// A real sequence that stops at preflight reports what the check finds in
/// the state the run stopped in: its `initialize` has run, so an input that
/// stack would assign under a branch it did not take is missing, not left
/// for launch. The control takes the branch and launches.
#[test]
fn a_real_preflight_report_judges_the_inputs_initialize_left() {
    let document = |condition: &str| {
        format!(
            "---\nagent: goose\n$schema:\n  topic: string(required)\ninitialize:\n  - when: \"{condition}\"\n    then:\n      - set: {{topic: a}}\nsequence:\n  - name: body\n---\nRead {{{{ topic }}}}.\n"
        )
    };
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let fixture = staged("init-report-skipped-branch", &document("false"), Present::Old);
            let output = fixture.command().env("PROVIDER_MARKER", marker(&fixture)).args(["sequence", "doc.md"]).output().unwrap();
            let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
            assert_eq!(output.status.code(), Some(1), "{stderr}");
            assert!(!marker(&fixture).exists(), "{stderr}");
            assert!(stderr.contains("Sequence preflight found 1 error"), "{stderr}");
            assert!(stderr.contains("`topic` (string) is required and has no value"), "{stderr}");
        });
        scope.spawn(|| {
            let fixture = staged("init-report-taken-branch", &document("true"), Present::Old);
            let output = fixture.command().env("PROVIDER_MARKER", marker(&fixture)).args(["sequence", "doc.md"]).output().unwrap();
            let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
            assert_eq!(output.status.code(), Some(0), "{stderr}");
            assert!(marker(&fixture).exists(), "{stderr}");
        });
    });
}
