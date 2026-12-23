//! Level 1 coverage for the one provenance rule every `with:` follows: a
//! relative file value resolves from the file that authored it.
//!
//! Every row runs the real `claudine` binary against a stub provider. The
//! fixture puts a `notes.md` with a distinct `marker` in each directory a
//! value could resolve from, so the target's rendered `ROUTE=<marker>` names
//! the directory that won:
//!
//! - `prompts/router/` — the authoring document of a `proxy`, `retry`, or `prep`
//! - `prompts/target/` — the target document, the old `proxy.with` rule
//! - the launch directory — where a caller setter resolves from

use crate::common;

use common::provenance::{install_goose, run_compose};
use common::{CliProcessFixture, strip_ansi, write};
#[cfg(unix)]
use common::write_executable;

/// The fixture with a stub provider and a `notes.md` marker in each candidate
/// directory.
fn fixture(name: &str) -> CliProcessFixture {
    let fixture = CliProcessFixture::named(name);
    fixture.initialize_repository();
    fixture.seed_user_config();
    install_goose(&fixture);
    for (folder, marker) in [("prompts/router", "authoring"), ("prompts/target", "target"), ("", "launch")] {
        write(&fixture.cwd().join(folder).join("notes.md"), &format!("---\nmarker: {marker}\n---\n"));
    }
    fixture
}

/// The shared target: `notes` is a file, and the body names its marker.
fn write_target(fixture: &CliProcessFixture) {
    write(
        &fixture.cwd().join("prompts/target/target.md"),
        "---\n$schema:\n  notes: 'file(required)'\n  choice: string\nmarker: \"{{ frontmatter(notes, 'marker') }}\"\n---\nROUTE={{ marker }}\n",
    );
}

/// A target that renders `notes` itself, under `schema`, so its raw or bound
/// value is visible.
fn write_raw_target(fixture: &CliProcessFixture, schema: &str) {
    write(
        &fixture.cwd().join("prompts/target/raw.md"),
        &format!("---\n$schema:\n  notes: {schema}\n---\nNOTES={{{{ notes }}}}\n"),
    );
}

/// The `NOTES=` value of the prompt the provider received, with separators
/// made portable. Read from the stub's record, since the terminal wraps a
/// long path.
fn launched_notes(fixture: &CliProcessFixture, stderr: &str) -> String {
    let prompt = std::fs::read_to_string(fixture.home().join("provider-prompt"))
        .unwrap_or_else(|error| panic!("the provider did not launch ({error}); stderr:\n{stderr}"));
    prompt
        .lines()
        // The stub records argv joined by spaces; the prompt is followed by
        // the system-prompt flag.
        .find_map(|line| line.split_once("NOTES=").map(|(_, value)| value.split(" --system").next().unwrap_or(value).trim().to_string()))
        .unwrap_or_else(|| panic!("no NOTES= line; prompt:\n{prompt}"))
        .replace('\\', "/")
}

/// Run `claudine compose --goose document` from the fixture root, expecting
/// failure; returns stderr.
fn run_compose_failing(fixture: &CliProcessFixture, document: &std::path::Path) -> String {
    let output = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .args(["compose", "--goose", document.to_str().unwrap()])
        .assert()
        .failure()
        .get_output()
        .clone();
    assert!(!fixture.audio_spool().exists(), "provenance tests must not publish audio");
    strip_ansi(&String::from_utf8_lossy(&output.stderr))
}

/// The provider stub records each launch here; its absence means nothing
/// launched.
fn provider_launched(fixture: &CliProcessFixture) -> bool {
    fixture.home().join("provider-prompt").exists()
}

#[test]
fn a_proxy_with_file_resolves_from_the_router_not_the_target_or_the_launch_directory() {
    let fixture = fixture("with-provenance-proxy");
    write_target(&fixture);
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: '../target/target.md', with: {notes: ./notes.md}}}\n---\nRouter.\n",
    );

    // With no caller setters Darkmatter would otherwise treat the overlay as
    // launch-area input; with an unrelated setter, as target-authored. Both
    // must give way to the authoring file.
    for setters in [&[][..], &["choice=caller"][..]] {
        let output = run_compose(&fixture, fixture.cwd(), &router, setters);
        assert!(output.contains("ROUTE=authoring"), "setters {setters:?}; stderr:\n{output}");
    }
}

#[test]
fn a_caller_setter_still_resolves_from_the_launch_directory_and_outranks_proxy_with() {
    let fixture = fixture("with-provenance-caller-wins");
    write_target(&fixture);
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: '../target/target.md', with: {notes: ./notes.md}}}\n---\nRouter.\n",
    );

    let output = run_compose(&fixture, fixture.cwd(), &router, &["notes=notes.md"]);

    assert!(output.contains("ROUTE=launch"), "stderr:\n{output}");
}

/// A `retry` is authored by the document it re-enters, so its `with` resolves
/// from that document's directory, not the launch directory.
#[cfg(unix)]
#[test]
fn a_retry_with_file_resolves_from_the_retried_document() {
    let fixture = fixture("with-provenance-retry");
    write_executable(
        &fixture.bin_dir().join("goose"),
        "#!/bin/sh\nif [ ! -f \"$HOME/provider-attempted\" ]; then\n  : > \"$HOME/provider-attempted\"\n  exit 1\nfi\nprintf 'provider reached\\n'\n",
    );
    let document = fixture.cwd().join("prompts/router/retry.md");
    write(
        &document,
        "---\n$schema:\n  notes: file\nmarker: \"{{ notes ? frontmatter(notes, 'marker') : 'none' }}\"\nstart:\n    - {append_line: ['events.log', 'attempt={{ marker }}']}\nfailure:\n    - {retry: {max_attempts: 1, with: {notes: ./notes.md}}}\n---\nRETRY={{ marker }}\n",
    );

    let output = run_compose(&fixture, fixture.cwd(), &document, &[]);

    // A missing relative `events.log` is created beside the retried document.
    let events = std::fs::read_to_string(fixture.cwd().join("prompts/router/events.log")).unwrap_or_default();
    assert!(
        events.contains("attempt=none") && events.contains("attempt=authoring"),
        "events:\n{events}\nstderr:\n{output}"
    );
}

/// A `prep` target receives `with` as caller values, but those values were
/// authored by the document whose `prep` fired, not typed at the launch.
#[test]
fn a_prep_with_file_resolves_from_the_calling_document() {
    let fixture = fixture("with-provenance-prep");
    write_target(&fixture);
    let caller = fixture.cwd().join("prompts/router/caller.md");
    write(
        &caller,
        "---\ninitialize:\n    - {prep: {target: '../target/target.md', with: {notes: ./notes.md}}}\n---\nCaller.\n",
    );

    let output = run_compose(&fixture, fixture.cwd(), &caller, &[]);

    assert!(output.contains("ROUTE=authoring"), "stderr:\n{output}");
}

/// A task written in a `kind: task` file resolves its `with` from that file.
#[test]
fn a_task_file_with_resolves_from_the_task_file_in_another_directory() {
    let fixture = fixture("with-provenance-task-file");
    write_target(&fixture);
    write(&fixture.cwd().join("tasks/notes.md"), "---\nmarker: task-file\n---\n");
    write(
        &fixture.cwd().join("tasks/task.yaml"),
        "kind: task\nprompt: ../prompts/target/target.md\nwith:\n  notes: ./notes.md\n",
    );
    let sequence = fixture.cwd().join("sequence.yaml");
    write(&sequence, "kind: sequence\nsequence:\n  - name: one\n    task: tasks/task.yaml\n");

    let assertion = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .args(["sequence", "--goose", sequence.to_str().unwrap()])
        .assert()
        .success();

    let prompt = std::fs::read_to_string(fixture.home().join("provider-prompt")).unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    assert!(prompt.contains("ROUTE=task-file"), "prompt:\n{prompt}\nstderr:\n{stderr}");
}

/// A lazy file value that does not exist binds to its first candidate, from
/// the authoring file.
#[test]
fn a_lazy_missing_file_binds_from_the_authoring_file() {
    let fixture = fixture("with-provenance-lazy-missing");
    write_raw_target(&fixture, "file");
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: '../target/raw.md', with: {notes: ./missing.md}}}\n---\nRouter.\n",
    );

    let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

    let notes = launched_notes(&fixture, &output);
    assert!(notes.ends_with("prompts/router/missing.md"), "{notes}; stderr:\n{output}");
}

/// An eager file value resolves from the authoring file before the target
/// launches.
#[test]
fn an_eager_file_resolves_from_the_authoring_file() {
    let fixture = fixture("with-provenance-eager");
    write_raw_target(&fixture, "'file(required;eager)'");
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: '../target/raw.md', with: {notes: ./notes.md}}}\n---\nRouter.\n",
    );

    let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

    let notes = launched_notes(&fixture, &output);
    assert!(notes.ends_with("prompts/router/notes.md"), "{notes}; stderr:\n{output}");
}

/// An eager file value that does not exist fails before the target launches,
/// naming the path the authoring file selects.
#[test]
fn an_eager_missing_file_fails_from_the_authoring_file_and_launches_nothing() {
    let fixture = fixture("with-provenance-eager-missing");
    write_raw_target(&fixture, "'file(required;eager)'");
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: '../target/raw.md', with: {notes: ./missing.md}}}\n---\nRouter.\n",
    );

    let stderr = run_compose_failing(&fixture, &router);

    let portable = stderr.replace('\\', "/");
    assert!(portable.contains("missing.md"), "stderr:\n{stderr}");
    assert!(!portable.contains("prompts/target/missing.md"), "the target's directory is not the origin; stderr:\n{stderr}");
    assert!(!provider_launched(&fixture), "nothing launches after the failure");
}

/// A lazy remote value stays the URL, and nothing is fetched.
#[test]
fn a_lazy_remote_value_stays_a_url() {
    let fixture = fixture("with-provenance-remote");
    write_raw_target(&fixture, "file");
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: '../target/raw.md', with: {notes: 'https://example.invalid/notes.md'}}}\n---\nRouter.\n",
    );

    let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

    assert_eq!(launched_notes(&fixture, &output), "https://example.invalid/notes.md", "stderr:\n{output}");
}

/// A schema union with both a file and a string arm cannot say which the
/// value is, so the value stays as authored.
#[test]
fn an_ambiguous_file_or_string_value_stays_raw() {
    let fixture = fixture("with-provenance-ambiguous");
    write_raw_target(&fixture, "[file, string]");
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: '../target/raw.md', with: {notes: ./notes.md}}}\n---\nRouter.\n",
    );

    let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

    assert_eq!(launched_notes(&fixture, &output), "./notes.md", "stderr:\n{output}");
}

/// A `with` value that copies the router's own, already anchored file value
/// keeps that file's identity.
#[test]
fn a_forwarded_anchored_value_keeps_its_identity() {
    let fixture = fixture("with-provenance-forwarded");
    write_target(&fixture);
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        "---\n$schema:\n  notes: 'file(required)'\nnotes: ./notes.md\ninitialize:\n    - {proxy: {target: '../target/target.md', with: {notes: '{{ notes }}'}}}\n---\nRouter.\n",
    );

    let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

    assert!(output.contains("ROUTE=authoring"), "stderr:\n{output}");
}

/// A chained handoff whose middle document types the value differently: a
/// string there is a newly produced relative string at the next hop, so it
/// takes the middle document's origin; a file there was anchored at the
/// first hop and keeps that identity.
#[test]
fn a_chained_handoff_follows_each_hops_schema() {
    let fixture = fixture("with-provenance-chained");
    write_target(&fixture);
    write(&fixture.cwd().join("prompts/middle/notes.md"), "---\nmarker: middle\n---\n");
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: '../middle/middle.md', with: {notes: ./notes.md}}}\n---\nRouter.\n",
    );

    for (middle_schema, expected) in [("string", "ROUTE=middle"), ("'file(required)'", "ROUTE=authoring")] {
        write(
            &fixture.cwd().join("prompts/middle/middle.md"),
            &format!("---\n$schema:\n  notes: {middle_schema}\ninitialize:\n    - {{proxy: {{target: '../target/target.md', with: {{notes: '{{{{ notes }}}}'}}}}}}\n---\nMiddle.\n"),
        );

        let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

        assert!(output.contains(expected), "middle `notes: {middle_schema}`; stderr:\n{output}");
    }
}

/// A `with` mapping evaluates atomically: one failing value installs no
/// overlay and launches no target.
#[test]
fn an_evaluation_error_installs_no_partial_overlay() {
    let fixture = fixture("with-provenance-atomic");
    write_target(&fixture);
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        "---\ninitialize:\n    - {proxy: {target: '../target/target.md', with: {notes: ./notes.md, broken: '{{ no_such_fn() }}'}}}\n---\nRouter.\n",
    );

    let stderr = run_compose_failing(&fixture, &router);

    assert!(stderr.contains("■ Error: Unknown Function: no_such_fn (expression/unknown)"), "stderr:\n{stderr}");
    assert!(stderr.contains("initialize[0].proxy"), "stderr:\n{stderr}");
    assert!(stderr.contains("no_such_fn"), "stderr:\n{stderr}");
    assert!(!stderr.contains("ROUTE="), "the target was never composed; stderr:\n{stderr}");
    assert!(!provider_launched(&fixture), "nothing launches after the failure");
}

/// A `prep.with` evaluates atomically too: one failing value calls no target,
/// and the caller's event fails before anything launches.
#[test]
fn a_prep_evaluation_error_calls_no_target() {
    let fixture = fixture("with-provenance-prep-atomic");
    write_target(&fixture);
    let caller = fixture.cwd().join("prompts/router/caller.md");
    write(
        &caller,
        "---\ninitialize:\n    - {prep: {target: '../target/target.md', with: {notes: ./notes.md, broken: '{{ no_such_fn() }}'}}}\n---\nCaller.\n",
    );

    let stderr = run_compose_failing(&fixture, &caller);

    assert!(stderr.contains("■ Error: Unknown Function: no_such_fn (expression/unknown)"), "stderr:\n{stderr}");
    assert!(stderr.contains("no_such_fn") && stderr.contains("initialize[0].prep"), "stderr:\n{stderr}");
    assert!(!provider_launched(&fixture), "neither the target nor the caller launched");
}

/// A sequence task's document that proxies on hands its `with` to the target
/// through the sequence's own handoff loop, with the same origin rule.
#[test]
fn a_proxy_from_a_sequence_task_resolves_from_the_router() {
    let fixture = fixture("with-provenance-sequence-proxy");
    write_target(&fixture);
    write(
        &fixture.cwd().join("prompts/router/router.md"),
        "---\ninitialize:\n    - {proxy: {target: '../target/target.md', with: {notes: ./notes.md}}}\n---\nRouter.\n",
    );
    let sequence = fixture.cwd().join("sequence.yaml");
    write(&sequence, "kind: sequence\nsequence:\n  - name: one\n    prompt: prompts/router/router.md\n");

    let assertion = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .args(["sequence", "--goose", sequence.to_str().unwrap()])
        .assert()
        .success();

    let prompt = std::fs::read_to_string(fixture.home().join("provider-prompt")).unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&assertion.get_output().stderr));
    assert!(prompt.contains("ROUTE=authoring"), "prompt:\n{prompt}\nstderr:\n{stderr}");
}

/// A reusable sequence document in `sub/` whose prompt task passes `notes`
/// as a `with:` file value, and the three ways to reach it: invoked directly,
/// named by a root `sequence:`, and nested as a task. Returns the three
/// documents to invoke.
fn write_with_routes(fixture: &CliProcessFixture, notes: &str) -> [std::path::PathBuf; 3] {
    let sub = fixture.cwd().join("sub");
    write(&sub.join("brief.md"), "---\n$schema:\n  notes: 'file(required;eager)'\n---\nNOTES={{ notes }}\n");
    write(&sub.join("only-here.md"), "---\nmarker: child\n---\n");
    write(&sub.join("notes.md"), "---\nmarker: child\n---\n");
    let child = sub.join("child.yaml");
    write(&child, &format!("kind: sequence\nsequence:\n  - name: work\n    prompt: ./brief.md\n    with:\n      notes: '{notes}'\n"));
    let root = fixture.cwd().join("root.yaml");
    write(&root, "kind: sequence\nsequence: sub/child.yaml\n");
    let nested = fixture.cwd().join("nested.yaml");
    write(&nested, "kind: sequence\nsequence:\n  - name: outer\n    sequence: sub/child.yaml\n");
    [child, root, nested]
}

/// Run `claudine sequence --goose document` from the fixture root and return
/// the `NOTES=` value the provider received.
fn sequence_notes(fixture: &CliProcessFixture, document: &std::path::Path) -> String {
    let _ = std::fs::remove_file(fixture.home().join("provider-prompt"));
    let output = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .args(["sequence", "--goose", document.to_str().unwrap()])
        .output()
        .unwrap();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "{}: stderr:\n{stderr}", document.display());
    assert!(!fixture.audio_spool().exists(), "provenance tests must not publish audio");
    launched_notes(fixture, &stderr)
}

/// The `with:` value each case writes, given the fixture.
enum Notes {
    Relative(&'static str),
    Absolute,
}

/// Run route `route` (0 direct, 1 a root's `sequence:`, 2 nested as a task;
/// see [`write_with_routes`]) of `case`, and assert the prompt received
/// `expected`. Each route is its own test so the three run in parallel.
fn assert_with_route(case: &str, notes: Notes, route: usize, expected: &str) {
    let fixture = fixture(case);
    let spelled = match notes {
        Notes::Relative(notes) => notes.to_string(),
        Notes::Absolute => fixture.cwd().join("sub").join("only-here.md").to_str().unwrap().replace('\\', "/"),
    };
    let document = write_with_routes(&fixture, &spelled)[route].clone();
    let notes = sequence_notes(&fixture, &document);
    assert!(notes.ends_with(expected), "{}: {notes}", document.display());
}

#[cfg(unix)]
#[test]
fn a_referenced_task_with_file_survives_an_aliased_repository_path() {
    let fixture = fixture("with-provenance-sequence-alias");
    write_with_routes(&fixture, "./only-here.md");
    let alias = fixture.home().join("workspace");
    std::os::unix::fs::symlink(fixture.cwd(), &alias).unwrap();
    let notes = sequence_notes(&fixture, &alias.join("root.yaml"));
    assert!(notes.ends_with("sub/only-here.md"), "{notes}");
}

macro_rules! with_routes {
    ($($(#[$doc:meta])* $name:ident: $case:literal, $notes:expr, $expected:literal;)*) => {$(
        $(#[$doc])*
        mod $name {
            use super::*;
            #[test]
            fn direct() { assert_with_route($case, $notes, 0, $expected); }
            #[test]
            fn named_by_a_root() { assert_with_route($case, $notes, 1, $expected); }
            #[test]
            fn nested_as_a_task() { assert_with_route($case, $notes, 2, $expected); }
        }
    )*};
}

with_routes! {
    /// A relative `with:` file that exists only beside the task's sequence
    /// document is accepted by approval and bound from there on every route;
    /// the launch folder has no such file.
    a_sequence_task_with_file_resolves_beside_its_author_on_every_route:
        "with-provenance-sequence-routes", Notes::Relative("./only-here.md"), "sub/only-here.md";
    /// An absolute `with:` file is the same file on every route.
    an_absolute_sequence_task_with_file_is_the_same_on_every_route:
        "with-provenance-sequence-absolute", Notes::Absolute, "sub/only-here.md";
    /// With a `notes.md` in both the launch folder and beside the sequence
    /// document, the one beside the document is the file the prompt renders.
    a_sequence_task_with_file_prefers_its_authors_folder_over_the_launch_folder:
        "with-provenance-sequence-both", Notes::Relative("./notes.md"), "sub/notes.md";
}

// ── A selected file keeps its identity across Claudine's calls ──────────────
//
// A selected file renders as its repository-relative spelling
// (`prompts/router/notes.md`). Looked up again as text from another
// document's folder, that spelling names a different entry: each test below
// puts a decoy there (`<folder>/prompts/router/notes.md`), so a route that
// lost the identity reads the decoy's marker instead of `authoring`.

/// The router whose own `notes` is selected beside it, then handed on by
/// `call` (a `proxy` or `prep` directive) without a `with:`.
fn write_bound_router(fixture: &CliProcessFixture, call: &str, before: &str) -> std::path::PathBuf {
    let router = fixture.cwd().join("prompts/router/router.md");
    write(
        &router,
        &format!(
            "---\n$schema:\n  notes: 'file(eager)'\nnotes: ./notes.md\ninitialize:\n{before}    - {{{call}: '../target/bound.md'}}\n---\nRouter.\n"
        ),
    );
    write(
        &fixture.cwd().join("prompts/target/bound.md"),
        "---\n$schema:\n  notes: 'file(required)'\nmarker: \"{{ frontmatter(notes, 'marker') }}\"\n---\nROUTE={{ marker }} NOTES={{ notes }}\n",
    );
    write(&fixture.cwd().join("prompts/target/prompts/router/notes.md"), "---\nmarker: receiving-shadow\n---\n");
    write(&fixture.cwd().join("prompts/router/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    router
}

#[test]
fn file_value_an_inherited_proxy_binding_ignores_a_receiving_shadow() {
    let fixture = fixture("file-value-proxy-shadow");
    let router = write_bound_router(&fixture, "proxy", "");

    let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

    assert!(output.contains("ROUTE=authoring"), "stderr:\n{output}");
    assert_eq!(launched_notes(&fixture, &output), "prompts/router/notes.md");
}

/// The same handoff with the checkout named through a symlinked parent, as
/// every macOS temp directory is (`/var` against `/private/var`): the launch
/// directory is the real path, the documents keep the alias, and the value is
/// still spelled from the checkout.
#[cfg(unix)]
#[test]
fn file_value_an_inherited_proxy_binding_is_spelled_through_an_aliased_checkout() {
    let fixture = fixture("file-value-proxy-alias");
    write_bound_router(&fixture, "proxy", "");
    let alias = fixture.workspace_path().join("alias");
    std::os::unix::fs::symlink(fixture.cwd(), &alias).unwrap();

    let output = run_compose(&fixture, &alias, &alias.join("prompts/router/router.md"), &[]);

    assert!(output.contains("ROUTE=authoring"), "stderr:\n{output}");
    assert_eq!(launched_notes(&fixture, &output), "prompts/router/notes.md");
}

#[test]
fn file_value_an_inherited_prep_binding_ignores_a_receiving_shadow() {
    let fixture = fixture("file-value-prep-shadow");
    let router = write_bound_router(&fixture, "prep", "");

    let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

    assert!(output.contains("ROUTE=authoring"), "stderr:\n{output}");
}

/// A plain `set` of the same text replaces the value and drops its identity:
/// the target looks the text up from the document that wrote it.
#[test]
fn file_value_an_equal_text_plain_write_clears_the_identity() {
    let fixture = fixture("file-value-plain-write");
    let router = write_bound_router(&fixture, "proxy", "    - {set: {notes: 'prompts/router/notes.md'}}\n");

    let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

    assert!(output.contains("ROUTE=writer-lookup"), "stderr:\n{output}");
}

/// The control for the plain write: copying the bound value whole keeps the
/// identity.
#[test]
fn file_value_a_whole_value_set_keeps_the_identity() {
    let fixture = fixture("file-value-whole-copy");
    let router = write_bound_router(&fixture, "proxy", "    - {set: {notes: '{{ notes }}'}}\n");

    let output = run_compose(&fixture, fixture.cwd(), &router, &[]);

    assert!(output.contains("ROUTE=authoring"), "stderr:\n{output}");
}

/// A `retry.with` that copies a bound file whole hands the retried attempt
/// the entry, not a lookup of its spelling from the retried document.
#[cfg(unix)]
#[test]
fn file_value_a_retry_copy_keeps_the_identity() {
    let fixture = fixture("file-value-retry");
    write_executable(
        &fixture.bin_dir().join("goose"),
        "#!/bin/sh\nif [ ! -f \"$HOME/provider-attempted\" ]; then\n  : > \"$HOME/provider-attempted\"\n  exit 1\nfi\nprintf 'provider reached\\n'\n",
    );
    write(&fixture.cwd().join("prompts/router/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    let document = fixture.cwd().join("prompts/router/retry.md");
    write(
        &document,
        "---\n$schema:\n  notes: 'file(eager)'\n  other: file\nnotes: ./notes.md\nmarker: \"{{ other ? frontmatter(other, 'marker') : 'none' }}\"\nstart:\n    - {append_line: ['events.log', 'attempt={{ marker }}']}\nfailure:\n    - {retry: {max_attempts: 1, with: {other: '{{ notes }}'}}}\n---\nRETRY={{ marker }}\n",
    );

    let output = run_compose(&fixture, fixture.cwd(), &document, &[]);

    let events = std::fs::read_to_string(fixture.cwd().join("prompts/router/events.log")).unwrap_or_default();
    assert!(
        events.contains("attempt=none") && events.contains("attempt=authoring"),
        "events:\n{events}\nstderr:\n{output}"
    );
}

/// A file a `success` event copies whole into the state is still the same
/// entry when the loop prepares its next pass.
#[test]
fn file_value_a_loop_pass_keeps_a_written_identity() {
    let fixture = fixture("file-value-loop");
    write(&fixture.cwd().join("prompts/router/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    let document = fixture.cwd().join("prompts/router/loop.md");
    write(
        &document,
        "---\n$schema:\n  notes: 'file(eager)'\n  other: file\nnotes: ./notes.md\ncounter: 0\nmarker: \"{{ other ? frontmatter(other, 'marker') : 'none' }}\"\nloop:\n  while: 'counter < 1'\n  actions:\n    - 'increment(counter)'\nstart:\n    - {append_line: ['events.log', 'pass={{ marker }}']}\nsuccess:\n    - {set: {other: '{{ notes }}'}}\n---\nLOOP={{ marker }}\n",
    );

    let output = run_compose(&fixture, fixture.cwd(), &document, &[]);

    let events = std::fs::read_to_string(fixture.cwd().join("prompts/router/events.log")).unwrap_or_default();
    assert!(
        events.contains("pass=none") && events.contains("pass=authoring"),
        "events:\n{events}\nstderr:\n{output}"
    );
}

/// The receiving prompt for a sequence task, with a decoy where a lookup of
/// the spelling `prompts/router/notes.md` from its folder would land.
fn write_bound_receiver(fixture: &CliProcessFixture) {
    write(
        &fixture.cwd().join("prompts/target/bound.md"),
        "---\n$schema:\n  notes: 'file(required)'\nmarker: \"{{ frontmatter(notes, 'marker') }}\"\n---\nROUTE={{ marker }} NOTES={{ notes }}\n",
    );
    write(&fixture.cwd().join("prompts/target/prompts/router/notes.md"), "---\nmarker: receiving-shadow\n---\n");
}

/// Run `claudine sequence --goose document` from the fixture root; returns
/// the prompt the provider received.
fn run_sequence_prompt(fixture: &CliProcessFixture, document: &std::path::Path) -> String {
    let assertion = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .args(["sequence", "--goose", document.to_str().unwrap()])
        .assert();
    let output = assertion.get_output().clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "stderr:\n{stderr}");
    std::fs::read_to_string(fixture.home().join("provider-prompt"))
        .unwrap_or_else(|error| panic!("the provider did not launch ({error}); stderr:\n{stderr}"))
}

const BOUND_TASKS: &str = "  - name: one\n    prompt: prompts/target/bound.md\n    with:\n      notes: prompts/router/notes.md\n";

/// A task's `with:` file, selected from the sequence's folder, reaches the
/// prompt as that entry, so the prompt's same-named neighbor is never read.
#[test]
fn file_value_an_inline_sequence_task_binding_ignores_a_receiving_shadow() {
    let fixture = fixture("file-value-sequence-inline");
    write_bound_receiver(&fixture);
    let sequence = fixture.cwd().join("sequence.yaml");
    write(&sequence, &format!("kind: sequence\nsequence:\n{BOUND_TASKS}"));

    let prompt = run_sequence_prompt(&fixture, &sequence);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// The inline task binding with the checkout named through a symlinked
/// parent, as every macOS temp directory is (`/var` against `/private/var`):
/// the launch directory and the documents keep the alias while Git reports
/// the real root, and the value is still spelled from the checkout.
#[cfg(unix)]
#[test]
fn file_value_a_sequence_task_binding_through_an_aliased_checkout_keeps_the_identity() {
    let fixture = fixture("file-value-sequence-alias");
    write_bound_receiver(&fixture);
    write(&fixture.cwd().join("sequence.yaml"), &format!("kind: sequence\nsequence:\n{BOUND_TASKS}"));
    let alias = fixture.workspace_path().join("alias");
    std::os::unix::fs::symlink(fixture.cwd(), &alias).unwrap();

    let assertion = fixture
        .command_builder()
        .ambient_context(&alias)
        .build()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .args(["sequence", "--goose", alias.join("sequence.yaml").to_str().unwrap()])
        .assert();
    let output = assertion.get_output().clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "stderr:\n{stderr}");
    let prompt = std::fs::read_to_string(fixture.home().join("provider-prompt")).unwrap();

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// A sequence's own eager file value, read through an aliased checkout,
/// still reaches the task as the entry the sequence selected.
#[cfg(unix)]
#[test]
fn file_value_a_sequence_value_through_an_aliased_checkout_keeps_the_identity() {
    let fixture = fixture("file-value-sequence-value-alias");
    write_bound_receiver(&fixture);
    write(&fixture.cwd().join("seq/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    write(
        &fixture.cwd().join("seq/sequence.yaml"),
        "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nsequence:\n  - name: one\n    prompt: ../prompts/target/bound.md\n",
    );
    let alias = fixture.workspace_path().join("alias");
    std::os::unix::fs::symlink(fixture.cwd(), &alias).unwrap();

    let assertion = fixture
        .command_builder()
        .ambient_context(&alias)
        .build()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .args(["sequence", "--goose", alias.join("seq/sequence.yaml").to_str().unwrap()])
        .assert();
    let output = assertion.get_output().clone();
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "stderr:\n{stderr}");
    let prompt = std::fs::read_to_string(fixture.home().join("provider-prompt")).unwrap();

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// The same rows moved into a referenced file run exactly as they did inline.
#[test]
fn file_value_a_referenced_sequence_task_binding_matches_the_inline_one() {
    let fixture = fixture("file-value-sequence-referenced");
    write_bound_receiver(&fixture);
    write(&fixture.cwd().join("tasks.yaml"), &format!("kind: sequence\nsequence:\n{BOUND_TASKS}"));
    let sequence = fixture.cwd().join("sequence.yaml");
    write(&sequence, "kind: sequence\nsequence: tasks.yaml\n");

    let prompt = run_sequence_prompt(&fixture, &sequence);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// An `isolated` sequence value never passes down on its own, but a task
/// that supplies it explicitly with a whole-value copy hands on the entry.
#[test]
fn file_value_an_explicitly_supplied_isolated_value_keeps_its_identity() {
    let fixture = fixture("file-value-sequence-isolated");
    write_bound_receiver(&fixture);
    let sequence = fixture.cwd().join("sequence.yaml");
    write(
        &sequence,
        "kind: sequence\n$schema:\n  notes: 'file(eager; isolated)'\nnotes: prompts/router/notes.md\nsequence:\n  - name: one\n    prompt: prompts/target/bound.md\n    with:\n      notes: '{{ notes }}'\n",
    );

    let prompt = run_sequence_prompt(&fixture, &sequence);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// A receiving prompt with its own `notes` default, beside the file it names.
fn write_defaulted_receiver(fixture: &CliProcessFixture) {
    write(
        &fixture.cwd().join("prompts/target/own.md"),
        "---\n$schema:\n  notes: 'file(eager)'\nnotes: ./own-notes.md\nmarker: \"{{ frontmatter(notes, 'marker') }}\"\n---\nROUTE={{ marker }} NOTES={{ notes }}\n",
    );
    write(&fixture.cwd().join("prompts/target/own-notes.md"), "---\nmarker: child-own\n---\n");
    write(&fixture.cwd().join("prompts/target/prompts/router/notes.md"), "---\nmarker: receiving-shadow\n---\n");
}

const DEFAULTED_SEQUENCE: &str = "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: prompts/router/notes.md\nsequence:\n  - name: one\n    prompt: prompts/target/own.md\n";

/// The child's own frontmatter outranks the sequence's live value, so its
/// default file is read, not the one the sequence holds.
#[test]
fn file_value_a_childs_default_outranks_the_sequences_live_binding() {
    let fixture = fixture("file-value-sequence-default");
    write_defaulted_receiver(&fixture);
    let sequence = fixture.cwd().join("sequence.yaml");
    write(&sequence, DEFAULTED_SEQUENCE);

    let prompt = run_sequence_prompt(&fixture, &sequence);

    assert!(prompt.contains("ROUTE=child-own NOTES=prompts/target/own-notes.md"), "prompt:\n{prompt}");
}

/// An explicit `with:` copy outranks the child's default and hands on the
/// sequence's selected entry, never a lookup of its spelling.
#[test]
fn file_value_an_explicit_with_outranks_the_childs_default_and_keeps_the_identity() {
    let fixture = fixture("file-value-sequence-explicit");
    write_defaulted_receiver(&fixture);
    let sequence = fixture.cwd().join("sequence.yaml");
    write(&sequence, &format!("{DEFAULTED_SEQUENCE}    with:\n      notes: '{{{{ notes }}}}'\n"));

    let prompt = run_sequence_prompt(&fixture, &sequence);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// A group leg's plain write of the same text, merged into the sequence's
/// state, replaces the bound value: the next task reads a lookup of the text
/// from the sequence that wrote it, not the entry the sequence first held.
#[test]
fn file_value_a_same_text_write_merged_from_a_group_clears_the_identity() {
    let fixture = fixture("file-value-group-merge");
    write_bound_receiver(&fixture);
    write(&fixture.cwd().join("seq/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    let sequence = fixture.cwd().join("seq/sequence.yaml");
    let tasks = "  - name: legs\n    group:\n      name: legs\n      tasks:\n        - { name: a, side_effect: { set: { notes: prompts/router/notes.md } } }\n  - name: one\n    prompt: ../prompts/target/bound.md\n";
    let header = "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nsequence:\n";
    write(&sequence, &format!("{header}{tasks}"));

    let prompt = run_sequence_prompt(&fixture, &sequence);

    // The text now names the sequence's neighbor, and the value is spelled
    // from that entry.
    assert!(prompt.contains("ROUTE=writer-lookup NOTES=seq/prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// The control for the merge case: without the group's write, the task
/// reads the entry the sequence selected.
#[test]
fn file_value_a_sequence_binding_without_a_group_write_keeps_the_identity() {
    let fixture = fixture("file-value-group-control");
    write_bound_receiver(&fixture);
    write(&fixture.cwd().join("seq/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    let sequence = fixture.cwd().join("seq/sequence.yaml");
    write(
        &sequence,
        "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nsequence:\n  - name: one\n    prompt: ../prompts/target/bound.md\n",
    );

    let prompt = run_sequence_prompt(&fixture, &sequence);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// The rows of `seq/tasks.yaml`, whose own eager `notes` is selected beside
/// it; its folder holds the decoy a lookup of the spelling from there finds.
/// `when` is the first row's guard, if any.
fn write_owning_rows(fixture: &CliProcessFixture, when: &str) {
    write_bound_receiver(fixture);
    write(&fixture.cwd().join("seq/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    write(
        &fixture.cwd().join("seq/tasks.yaml"),
        &format!(
            "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nsequence:\n  - name: one\n{when}    prompt: ../prompts/target/bound.md\n"
        ),
    );
    write(&fixture.cwd().join("sequence.yaml"), "kind: sequence\nsequence: seq/tasks.yaml\n");
}

/// Run the rows directly (`seq/tasks.yaml`) or through a root's whole
/// reference (`sequence.yaml`); returns the prompt the provider received.
fn owning_rows_prompt(name: &str, referenced: bool, when: &str) -> String {
    let fixture = fixture(name);
    write_owning_rows(&fixture, when);
    let document = if referenced { "sequence.yaml" } else { "seq/tasks.yaml" };
    run_sequence_prompt(&fixture, &fixture.cwd().join(document))
}

/// The rows' working state holds the file their document selected, whether
/// the document is invoked or named by a root `sequence:`: the prompt reads
/// that entry, never the decoy beside the rows.
#[test]
fn file_value_rows_owned_by_a_directly_invoked_document_keep_its_binding() {
    let prompt = owning_rows_prompt("file-value-owning-direct", false, "");

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

#[test]
fn file_value_rows_owned_by_a_root_reference_keep_the_documents_binding() {
    let prompt = owning_rows_prompt("file-value-owning-referenced", true, "");

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// A row's `when:` reads the same bound file as the row runs with: a guard
/// that read the decoy would skip the row, and nothing would launch.
#[test]
fn file_value_a_referenced_rows_guard_reads_the_documents_binding() {
    let when = "    when: \"frontmatter(notes, 'marker') == 'authoring'\"\n";
    let prompt = owning_rows_prompt("file-value-owning-referenced-guard", true, when);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

#[test]
fn file_value_a_direct_rows_guard_reads_the_documents_binding() {
    let when = "    when: \"frontmatter(notes, 'marker') == 'authoring'\"\n";
    let prompt = owning_rows_prompt("file-value-owning-direct-guard", false, when);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// The same rows called as a nested `sequence:` task: the called document's
/// own selection is the state its children run in.
#[test]
fn file_value_rows_owned_by_a_nested_document_keep_its_binding() {
    let fixture = fixture("file-value-owning-nested");
    write_owning_rows(&fixture, "");
    let root = fixture.cwd().join("nested.yaml");
    write(&root, "kind: sequence\nsequence:\n  - name: outer\n    sequence: seq/tasks.yaml\n");

    let prompt = run_sequence_prompt(&fixture, &root);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// The rows of an inline nested list run in the enclosing document's bound
/// state, as they do one level up.
#[test]
fn file_value_an_inline_nested_list_inherits_the_documents_binding() {
    let fixture = fixture("file-value-owning-inline-nested");
    write_owning_rows(&fixture, "");
    write(
        &fixture.cwd().join("seq/inline.yaml"),
        "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nsequence:\n  - name: outer\n    sequence:\n      - name: one\n        prompt: ../prompts/target/bound.md\n",
    );

    let prompt = run_sequence_prompt(&fixture, &fixture.cwd().join("seq/inline.yaml"));

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// A Markdown sequence document called as a nested task prepares its own
/// values; its container events read the file it selected, never the decoy
/// beside it.
#[test]
fn file_value_a_nested_markdown_documents_events_keep_its_binding() {
    let fixture = fixture("file-value-owning-nested-markdown");
    write_owning_rows(&fixture, "");
    write(
        &fixture.cwd().join("seq/tasks.md"),
        "---\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nstart:\n    - {append_line: ['events.log', \"start={{ frontmatter(notes, 'marker') }}\"]}\nsequence:\n  - name: one\n---\nBODY\n",
    );
    let root = fixture.cwd().join("nested.yaml");
    write(&root, "kind: sequence\nsequence:\n  - name: outer\n    sequence: seq/tasks.md\n");

    let prompt = run_sequence_prompt(&fixture, &root);

    let events = std::fs::read_to_string(fixture.cwd().join("seq/events.log")).unwrap_or_default();
    assert!(events.contains("start=authoring"), "events:\n{events}\nprompt:\n{prompt}");
}

/// A nested YAML document's container events read the file it selected.
#[test]
fn file_value_a_nested_documents_events_keep_its_binding() {
    let fixture = fixture("file-value-owning-nested-events");
    write_owning_rows(&fixture, "");
    write(
        &fixture.cwd().join("seq/events.yaml"),
        "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nstart:\n    - {append_line: ['events.log', \"start={{ frontmatter(notes, 'marker') }}\"]}\nsequence:\n  - name: one\n    prompt: ../prompts/target/bound.md\n",
    );
    let root = fixture.cwd().join("nested.yaml");
    write(&root, "kind: sequence\nsequence:\n  - name: outer\n    sequence: seq/events.yaml\n");

    let prompt = run_sequence_prompt(&fixture, &root);

    let events = std::fs::read_to_string(fixture.cwd().join("seq/events.log")).unwrap_or_default();
    assert!(events.contains("start=authoring"), "events:\n{events}\nprompt:\n{prompt}");
}

/// A nested document's container event copies its bound file whole into
/// another key; a row that hands that key on passes the same entry.
#[test]
fn file_value_a_nested_containers_whole_value_set_keeps_the_identity() {
    let fixture = fixture("file-value-owning-nested-set");
    write_owning_rows(&fixture, "");
    write(
        &fixture.cwd().join("seq/copy.yaml"),
        "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nstart:\n    - {set: {other: '{{ notes }}'}}\nsequence:\n  - name: one\n    prompt: ../prompts/target/bound.md\n    with:\n      notes: '{{ other }}'\n",
    );
    let root = fixture.cwd().join("nested.yaml");
    write(&root, "kind: sequence\nsequence:\n  - name: outer\n    sequence: seq/copy.yaml\n");

    let prompt = run_sequence_prompt(&fixture, &root);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// A nested document's container `prep` hands its bound state on, as a
/// document's own `prep` does: the target reads the entry the container
/// selected.
#[test]
fn file_value_a_nested_containers_prep_hands_on_the_binding() {
    let fixture = fixture("file-value-owning-nested-prep");
    write_owning_rows(&fixture, "");
    write(
        &fixture.cwd().join("seq/prep.yaml"),
        "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nstart:\n    - {prep: '../prompts/target/bound.md'}\nsequence:\n  - name: noop\n    side_effect: {set: {done: true}}\n",
    );
    let root = fixture.cwd().join("nested.yaml");
    write(&root, "kind: sequence\nsequence:\n  - name: outer\n    sequence: seq/prep.yaml\n");

    let prompt = run_sequence_prompt(&fixture, &root);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// The invoked root's own `prep` hands on the file the root selected.
#[test]
fn file_value_a_root_sequences_prep_hands_on_the_binding() {
    let fixture = fixture("file-value-owning-root-prep");
    write_owning_rows(&fixture, "");
    let root = fixture.cwd().join("seq/prep.yaml");
    write(
        &root,
        "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nstart:\n    - {prep: '../prompts/target/bound.md'}\nsequence:\n  - name: noop\n    side_effect: {set: {done: true}}\n",
    );

    let prompt = run_sequence_prompt(&fixture, &root);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// A root in its own folder selects `notes` and names a whole document whose
/// `template:` reads that file for every row: the template reads the entry
/// the root selected, never a lookup of its spelling beside either document.
#[test]
fn file_value_a_referenced_documents_template_reads_the_roots_binding() {
    let prompt = template_marker("file-value-owning-template", " ../seq/template.yaml\n");

    assert!(prompt.contains("MARKER=authoring"), "prompt:\n{prompt}");
}

/// A receiving prompt that requires an existing file, with nothing beside it
/// under the inherited spelling: pre-flight input discovery judges the entry
/// the owning document selected, so the run launches.
fn eager_receiver_prompt(name: &str, root: &str, rows: &str) -> String {
    let fixture = fixture(name);
    write(
        &fixture.cwd().join("prompts/eager/eager.md"),
        "---\n$schema:\n  notes: 'file(required; eager)'\nmarker: \"{{ frontmatter(notes, 'marker') }}\"\n---\nROUTE={{ marker }} NOTES={{ notes }}\n",
    );
    write(&fixture.cwd().join("seq/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    write(
        &fixture.cwd().join("seq/eager.yaml"),
        &format!("kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nsequence:\n{rows}"),
    );
    write(&fixture.cwd().join("root.yaml"), root);
    run_sequence_prompt(&fixture, &fixture.cwd().join("root.yaml"))
}

const EAGER_ROW: &str = "  - name: one\n    prompt: ../prompts/eager/eager.md\n";

#[test]
fn file_value_an_eager_receiver_under_a_nested_document_reads_its_binding() {
    let prompt = eager_receiver_prompt("file-value-eager-nested", "kind: sequence\nsequence:\n  - name: outer\n    sequence: seq/eager.yaml\n", EAGER_ROW);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

#[test]
fn file_value_an_eager_receiver_under_a_root_reference_reads_its_binding() {
    let prompt = eager_receiver_prompt("file-value-eager-referenced", "kind: sequence\nsequence: seq/eager.yaml\n", EAGER_ROW);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

#[test]
fn file_value_an_eager_receiver_under_an_inline_list_reads_its_binding() {
    let rows = "  - name: outer\n    sequence:\n      - name: one\n        prompt: ../prompts/eager/eager.md\n";
    let prompt = eager_receiver_prompt("file-value-eager-inline", "kind: sequence\nsequence:\n  - name: outer\n    sequence: seq/eager.yaml\n", rows);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

#[test]
fn file_value_an_eager_receiver_given_a_whole_value_with_reads_its_binding() {
    let rows = "  - name: one\n    prompt: ../prompts/eager/eager.md\n    with:\n      notes: '{{ notes }}'\n";
    let prompt = eager_receiver_prompt("file-value-eager-with", "kind: sequence\nsequence:\n  - name: outer\n    sequence: seq/eager.yaml\n", rows);

    assert!(prompt.contains("ROUTE=authoring NOTES=prompts/router/notes.md"), "prompt:\n{prompt}");
}

/// A root in its own folder selects `notes`; a nested document's
/// `template:` reads it for every row. Both the root's whole reference and a
/// nested call hand the template the root's entry.
fn template_marker(name: &str, root_list: &str) -> String {
    let fixture = fixture(name);
    write(&fixture.cwd().join("seq/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    write(&fixture.cwd().join("a/prompts/router/notes.md"), "---\nmarker: sender-lookup\n---\n");
    write(&fixture.cwd().join("prompts/target/marker.md"), "---\n$schema:\n  marker: string\n---\nMARKER={{ marker }}\n");
    write(
        &fixture.cwd().join("seq/template.yaml"),
        "kind: sequence\n$schema:\n  notes: file\ntemplate:\n  prompt: ../prompts/target/marker.md\n  with:\n    marker: \"{{ frontmatter(notes, 'marker') }}\"\nsequence:\n  - name: one\n",
    );
    let root = fixture.cwd().join("a/root.yaml");
    write(&root, &format!("kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nsequence:{root_list}"));
    run_sequence_prompt(&fixture, &root)
}

#[test]
fn file_value_a_nested_documents_template_reads_the_roots_binding() {
    let prompt = template_marker("file-value-owning-nested-template", "\n  - name: outer\n    sequence: ../seq/template.yaml\n");

    assert!(prompt.contains("MARKER=authoring"), "prompt:\n{prompt}");
}

/// A shell task under a prefix rule reads `absolute(notes)` from the
/// document that selected `notes`: pre-flight stamps, and the task runs, the
/// selected entry, whether the rows are run directly, named by a root, or
/// called as a nested task.
fn shell_task_argument(name: &str, root: &str) -> Vec<Vec<String>> {
    shell_rows_argument(name, root, SHELL_ROW, "prefix argv-recorder\n")
}

const SHELL_ROW: &str = "  - name: one\n    shell: \"argv-recorder {{ absolute(notes) }}\"\n";

fn shell_rows_argument(name: &str, root: &str, rows: &str, rules: &str) -> Vec<Vec<String>> {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    let fixture = fixture(name);
    write(&fixture.cwd().join("seq/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    write(
        &fixture.cwd().join("seq/shell.yaml"),
        &format!("kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nsequence:\n{rows}"),
    );
    write(&fixture.cwd().join("root.yaml"), root);
    common::write_shell_permissions(fixture.home(), rules);
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
        fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    let records = fixture.home().join("argv.bin");
    let document = if root.is_empty() { fixture.cwd().join("seq/shell.yaml") } else { fixture.cwd().join("root.yaml") };
    let output = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env(ARGV_RECORDER_FILE, &records)
        .args(["sequence", "--goose", document.to_str().unwrap()])
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "stderr:\n{stderr}");
    let recorded = read_argv_records(&records).unwrap_or_else(|error| panic!("{error}; stderr:\n{stderr}"));
    let expected = biscuit_file::canonicalize_simplified(&fixture.cwd().join("prompts/router/notes.md")).unwrap();
    assert!(
        recorded.iter().all(|run| biscuit_file::canonicalize_simplified(std::path::Path::new(&run[0])).unwrap() == expected),
        "{recorded:?}\nstderr:\n{stderr}"
    );
    recorded
}

#[test]
fn file_value_a_direct_shell_task_runs_the_selected_file() {
    assert_eq!(shell_task_argument("file-value-shell-direct", "").len(), 1);
}

#[test]
fn file_value_a_root_referenced_shell_task_runs_the_selected_file() {
    assert_eq!(shell_task_argument("file-value-shell-referenced", "kind: sequence\nsequence: seq/shell.yaml\n").len(), 1);
}

#[test]
fn file_value_a_nested_shell_task_runs_the_selected_file() {
    let root = "kind: sequence\nsequence:\n  - name: outer\n    sequence: seq/shell.yaml\n";
    assert_eq!(shell_task_argument("file-value-shell-nested", root).len(), 1);
}

/// A later task's command is approved by its shape and filled when it runs:
/// the fill reads the selected entry too.
#[test]
fn file_value_a_later_template_shell_task_runs_the_selected_file() {
    let rows = format!("  - name: zero\n    side_effect: {{set: {{done: true}}}}\n{SHELL_ROW}");
    let recorded = shell_rows_argument("file-value-shell-template", "", &rows, "template argv-recorder {{ string }}\n");
    assert_eq!(recorded.len(), 1);
}

/// R1-F2.40: a nested call's `with:` that copies the caller's bound file
/// whole hands pre-flight (input discovery and the graph walk) the same entry
/// the run hands the child. The child's shell under a prefix rule is stamped,
/// and runs, with the selected file, never a same-named file beside the
/// caller or the child; with none beside the caller, discovery does not
/// refuse the value as missing.
fn nested_with_argument(name: &str, sender_decoy: bool, opened_through_alias: bool) {
    use test_toolkit::argv_recorder::{ARGV_RECORDER_FILE, read_argv_records};
    let fixture = fixture(name);
    write(&fixture.cwd().join("seq/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    if sender_decoy {
        write(&fixture.cwd().join("a/prompts/router/notes.md"), "---\nmarker: sender-lookup\n---\n");
    }
    write(
        &fixture.cwd().join("seq/shell.yaml"),
        "kind: sequence\n$schema:\n  notes: 'file(required; eager)'\nsequence:\n  - name: one\n    shell: \"argv-recorder {{ absolute(notes) }}\"\n",
    );
    let root = fixture.cwd().join("a/root.yaml");
    write(
        &root,
        "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nsequence:\n  - name: outer\n    sequence: ../seq/shell.yaml\n    with:\n      notes: '{{ notes }}'\n",
    );
    common::write_shell_permissions(fixture.home(), "prefix argv-recorder\n");
    std::fs::copy(
        biscuit_test_harness::bin_exe!("claudine-argv-recorder"),
        fixture.bin_dir().join(format!("argv-recorder{}", std::env::consts::EXE_SUFFIX)),
    )
    .unwrap();
    // macOS opens a temporary checkout as `/var/...` while the process
    // starts in `/private/var/...`: the same layout, through a symlink.
    let opened = if opened_through_alias {
        let alias = fixture.workspace_path().join("alias");
        #[cfg(unix)]
        std::os::unix::fs::symlink(fixture.cwd(), &alias).unwrap();
        alias.join("a/root.yaml")
    } else {
        root
    };
    let records = fixture.home().join("argv.bin");
    let output = fixture
        .command()
        .env("PATHEXT", ".COM;.EXE;.BAT;.CMD")
        .env(ARGV_RECORDER_FILE, &records)
        .args(["sequence", "--goose", opened.to_str().unwrap()])
        .output()
        .expect("claudine runs");
    let stderr = strip_ansi(&String::from_utf8_lossy(&output.stderr));
    assert!(output.status.success(), "stderr:\n{stderr}");
    let recorded = read_argv_records(&records).unwrap_or_else(|error| panic!("{error}; stderr:\n{stderr}"));
    let expected = biscuit_file::canonicalize_simplified(&fixture.cwd().join("prompts/router/notes.md")).unwrap();
    assert_eq!(recorded.len(), 1, "{recorded:?}\nstderr:\n{stderr}");
    assert_eq!(biscuit_file::canonicalize_simplified(std::path::Path::new(&recorded[0][0])).unwrap(), expected, "stderr:\n{stderr}");
}

#[test]
fn file_value_a_nested_calls_whole_value_with_runs_the_selected_file() {
    nested_with_argument("file-value-nested-with-yaml", true, false);
}

/// Input discovery prepares the root's values from the root's own folder, as
/// the run does, never from the launch directory's spelling of the checkout:
/// otherwise approval stamps the child's command through one spelling and
/// the run fills it through the other.
#[cfg(unix)]
#[test]
fn file_value_a_nested_calls_whole_value_with_runs_the_approved_bytes_through_an_aliased_checkout() {
    nested_with_argument("file-value-nested-with-alias", true, true);
}

/// A Markdown sequence document called with a whole-value `with:` copy
/// requires the file as an eager input: input discovery judges the entry the
/// caller selected (nothing shares its spelling beside the caller), and each
/// state's prompt reads that entry, never the decoy beside the document.
#[test]
fn file_value_a_nested_markdown_calls_whole_value_with_reaches_input_discovery() {
    let fixture = fixture("file-value-nested-with-markdown");
    write(&fixture.cwd().join("seq/prompts/router/notes.md"), "---\nmarker: writer-lookup\n---\n");
    write(
        &fixture.cwd().join("seq/body.md"),
        "---\n$schema:\n  notes: 'file(required; eager)'\nsequence:\n  - name: one\n---\nMARKER={{ frontmatter(notes, 'marker') }}\n",
    );
    let root = fixture.cwd().join("a/root.yaml");
    write(
        &root,
        "kind: sequence\n$schema:\n  notes: 'file(eager)'\nnotes: ../prompts/router/notes.md\nsequence:\n  - name: outer\n    sequence: ../seq/body.md\n    with:\n      notes: '{{ notes }}'\n",
    );

    let prompt = run_sequence_prompt(&fixture, &root);

    assert!(prompt.contains("MARKER=authoring"), "prompt:\n{prompt}");
}
