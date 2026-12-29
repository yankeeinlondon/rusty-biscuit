//! A dry run never runs `initialize`, yet a real run's `initialize` can
//! create a file a later read needs. `lifecycle::created_files` lists the
//! files a stack creates with a literal target, `CreatedFile::target`
//! resolves each one as its effect does, and a passive session told about
//! them (`PassiveSession::defer_created`) leaves a read of a still-absent
//! one unchecked instead of missing. Unrelated and existing files are read
//! as they are. A templated target is listed too: a host resolves it
//! (`CreatedFile::target_as`) or bounds it (`CreatedFile::pattern`). An
//! append to an existing file changes what it holds, never whether it
//! exists (`PassiveSession::initializer_changes`).

use std::path::{Path, PathBuf};

use darkmatter::lifecycle::{LifecycleSignal, created_files, md_host, parse_lifecycle_config_with, writes_unknown_files};
use darkmatter::markdown::compose::passive::{DeferralReason, DeferredConstruct, InitializerChange, PassiveSession};
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::{Markdown, MarkdownError};
use serde_json::json;
use tempfile::TempDir;

fn initialize(stack: serde_json::Value) -> Vec<darkmatter::lifecycle::CreatedFile> {
    let options = md_host::parse_options(None);
    let config = parse_lifecycle_config_with(&json!({ "initialize": stack }), Path::new("doc.md"), &options).unwrap();
    created_files(config.stack(LifecycleSignal::Initialize))
}

fn created(path: &str) -> DeferralReason {
    DeferralReason::CreatedAtLaunch { path: path.to_string() }
}

/// Whether a `composed` stack holds a writer `created_files` cannot list,
/// parsed strictly so `prep` and `proxy` are not kept opaque.
fn composed_writes_unknown(stack: serde_json::Value) -> bool {
    let options = darkmatter::lifecycle::LifecycleParseOptions {
        unknown_verbs: darkmatter::lifecycle::UnknownVerbPolicy::Reject,
        ..md_host::parse_options(None)
    };
    let config = parse_lifecycle_config_with(&json!({ "composed": stack }), Path::new("doc.md"), &options).unwrap();
    writes_unknown_files(config.stack(LifecycleSignal::Start))
}

#[test]
fn a_command_editor_or_called_target_is_an_unknown_writer_and_a_listed_write_is_not() {
    let unknown = [
        json!([{ "shell": "publish ./doc.md" }]),
        json!([{ "set": { "summary": "$(publish ./doc.md)" } }]),
        json!([{ "edit": "./doc.md" }]),
        json!([{ "prep": "./writer.md" }]),
        json!([{ "proxy": "./writer.md" }]),
        json!([{ "when": "flag", "then": [{ "shell": "publish ./doc.md" }] }]),
    ];
    for stack in unknown {
        assert!(composed_writes_unknown(stack.clone()), "{stack}");
    }

    let known = json!([
        { "set_frontmatter": ["doc.md", "summary", "ready"] },
        { "ensure_file": "notes.md" },
        { "set": { "summary": "ready" } },
    ]);
    assert!(!composed_writes_unknown(known.clone()), "every write is listed: {known}");
}

#[test]
fn every_file_creating_effect_with_a_literal_target_is_listed_in_authored_order() {
    let found = initialize(json!([
        { "ensure_file": "a.md" },
        { "ensure_file": ["b.md", "content"] },
        { "append_line": ["c.yaml", "kind: task"] },
        { "append_jsonl": ["d.jsonl", "{{ record }}"] },
        { "when": "flag", "then": [{ "ensure_file": "e.md" }], "else": [{ "append_line": ["f.md", "x"] }] },
        // Not a file a read can find.
        { "ensure_dir": "folder" },
        { "set_frontmatter": ["g.md", "k", "v"] },
        { "ensure_file": "{{ folder }}/h.md" },
    ]));
    let listed: Vec<(&str, &str, bool, bool)> =
        found.iter().map(|file| (file.verb.as_str(), file.reference.as_str(), file.conditional, file.template)).collect();
    assert_eq!(
        listed,
        [
            ("ensure_file", "a.md", false, false),
            ("ensure_file", "b.md", false, false),
            ("append_line", "c.yaml", false, false),
            ("append_jsonl", "d.jsonl", false, false),
            ("ensure_file", "e.md", true, false),
            ("append_line", "f.md", true, false),
            ("set_frontmatter", "g.md", false, false),
            ("ensure_file", "{{ folder }}/h.md", false, true),
        ]
    );
    assert_eq!(found[0].change(), InitializerChange::CreatesIfAbsent);
    assert_eq!(found[2].change(), InitializerChange::CreatesOrAppends);
    assert_eq!(found[3].change(), InitializerChange::CreatesOrAppends);
    assert_eq!(found[6].change(), InitializerChange::ChangesExisting);
    assert_eq!(found[0].path.to_string(), "initialize[0].ensure_file");
}

#[test]
fn a_target_resolves_beside_the_document_as_its_effect_resolves_it() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("docs")).unwrap();
    std::fs::write(dir.path().join("docs/existing.md"), "").unwrap();
    let source = dir.path().join("docs/doc.md");
    let context = biscuit_file::FileResolutionContext::new(dir.path()).with_repository_root(dir.path());
    let found = initialize(json!([{ "ensure_file": "notes.md" }, { "ensure_file": "existing.md" }, { "ensure_file": "https://example.invalid/x.md" }]));

    assert_eq!(found[0].target(&source, &context, dir.path()), Some(dir.path().join("docs/notes.md")));
    assert_eq!(found[1].target(&source, &context, dir.path()), Some(dir.path().join("docs/existing.md")));
    assert_eq!(found[2].target(&source, &context, dir.path()), None, "a URL has no local target");
}

/// The effect refuses to write outside its engine's mutation root, so a
/// target there is no file the run creates.
#[test]
fn a_target_outside_the_mutation_root_is_not_created() {
    let dir = TempDir::new().unwrap();
    let root = dir.path().join("repo");
    std::fs::create_dir_all(root.join("docs")).unwrap();
    let source = root.join("docs/doc.md");
    let context = biscuit_file::FileResolutionContext::new(&root).with_repository_root(&root);
    let found = initialize(json!([{ "ensure_file": "../../outside.md" }, { "ensure_file": "../inside.md" }]));

    assert_eq!(found[0].target(&source, &context, &root), None);
    assert_eq!(found[1].target(&source, &context, &root), Some(root.join("inside.md")));
}

#[test]
fn a_declared_file_is_matched_by_the_entry_it_names_not_by_its_spelling() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("present.md"), "").unwrap();
    let session = PassiveSession::new();
    session.defer_created(&dir.path().join("gen/notes.md"), created("gen/notes.md"));
    session.defer_created(&dir.path().join("present.md"), created("present.md"));

    assert_eq!(session.created_file(&dir.path().join("sub/../gen/./notes.md")), Some(created("gen/notes.md")));
    assert_eq!(session.created_file(&dir.path().join("gen/other.md")), None);
    assert_eq!(session.created_file(&dir.path().join("present.md")), None, "an existing file is read as it is");
    let pass = session.sharing_observations();
    assert_eq!(pass.created_among([dir.path().join("x.md"), dir.path().join("gen/notes.md")]), Some(created("gen/notes.md")));

    // A folder reached through a symlink is the same folder.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(dir.path(), dir.path().join("sub/link")).unwrap();
        assert_eq!(session.created_file(&dir.path().join("sub/link/gen/notes.md")), Some(created("gen/notes.md")));
    }

    // Another case names the same entry only where the volume opens it.
    std::fs::write(dir.path().join("CaseProbe"), "").unwrap();
    let insensitive = dir.path().join("caseprobe").exists();
    let other_case = session.created_file(&dir.path().join("GEN/Notes.md"));
    assert_eq!(other_case.is_some(), insensitive, "case-insensitive volume: {insensitive}");
}

fn dry_compose(dir: &Path, text: &str, declared: &[&str]) -> (Result<String, MarkdownError>, PassiveSession) {
    let path: PathBuf = dir.join("doc.md");
    std::fs::write(&path, text).unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir, ""))
        .with_source_file(path.clone())
        .with_dry_run();
    let session = options.passive_session().cloned().unwrap();
    for name in declared {
        session.defer_created(&dir.join(name), created(name));
    }
    let composed = Markdown::try_from(path.as_path())
        .unwrap()
        .compose_with(&crate::request_support::request(options))
        .map(|(composed, _)| composed.content().to_string());
    (composed, session)
}

#[test]
fn a_read_of_a_declared_file_is_left_as_written_and_an_unrelated_miss_is_refused() {
    let dir = TempDir::new().unwrap();
    let text = "::file gen/notes.md\n\nData {{ load_data('gen/data.json').name }}.\n\n::block when=\"file_exists('gen/flag.md')\"\nFlag.\n::end-block\n";

    let (composed, session) = dry_compose(dir.path(), text, &["gen/notes.md", "gen/data.json", "gen/flag.md"]);
    let body = composed.unwrap();
    assert!(body.contains("::file gen/notes.md"), "{body}");
    assert!(body.contains("{{ load_data('gen/data.json').name }}"), "{body}");
    assert!(body.contains("::block when=\"file_exists('gen/flag.md')\""), "{body}");
    let deferred: Vec<(DeferredConstruct, DeferralReason)> =
        session.deferrals().into_iter().map(|deferral| (deferral.construct, deferral.reason)).collect();
    assert!(deferred.contains(&(DeferredConstruct::Transclusion, created("gen/notes.md"))), "{deferred:?}");
    assert!(deferred.contains(&(DeferredConstruct::Interpolation, created("gen/data.json"))), "{deferred:?}");
    assert!(deferred.contains(&(DeferredConstruct::BlockCondition, created("gen/flag.md"))), "{deferred:?}");

    let (unrelated, _) = dry_compose(dir.path(), "::file gen/notes.md\n", &["gen/other.md"]);
    assert!(unrelated.is_err(), "an undeclared missing file is still missing: {unrelated:?}");
}

fn changed(path: &str) -> DeferralReason {
    DeferralReason::ChangedAtLaunch { path: path.to_string() }
}

/// A template is never a file before it runs; resolved, it is placed as
/// its literal spelling is, and unresolved it bounds the locations its
/// fixed text allows.
#[test]
fn a_templated_target_is_placed_as_resolved_or_bounded_by_its_fixed_text() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("docs")).unwrap();
    let source = dir.path().join("docs/doc.md");
    let context = biscuit_file::FileResolutionContext::new(dir.path()).with_repository_root(dir.path());
    let found = initialize(json!([
        { "ensure_file": ["{{ target }}", "x"] },
        { "append_line": ["logs/{{ day }}.jsonl", "x"] },
        { "ensure_file": "literal.md" },
    ]));

    assert!(found[0].template && found[1].template && !found[2].template);
    assert_eq!(found[0].target(&source, &context, dir.path()), None, "a template names no file before it runs");
    assert_eq!(found[0].target_as("gen/notes.md", &source, &context, dir.path()), Some(dir.path().join("docs/gen/notes.md")));
    assert_eq!(found[0].target_as("../../outside.md", &source, &context, dir.path()), None);
    assert!(found[2].pattern(&source, &context, dir.path()).is_none(), "a literal is no pattern");

    let anywhere = found[0].pattern(&source, &context, dir.path()).unwrap();
    assert!(anywhere.matches(&dir.path().join("any/where.md")));
    assert!(!anywhere.matches(&dir.path().parent().unwrap().join("elsewhere.md")), "the effect writes only below its mutation root");
    let logs = found[1].pattern(&source, &context, dir.path()).unwrap();
    assert!(logs.matches(&dir.path().join("docs/logs/2026-11-27.jsonl")));
    assert!(!logs.matches(&dir.path().join("docs/logs/notes.md")));
    assert!(!logs.matches(&dir.path().join("docs/other.jsonl")));
    assert!(logs.may_lie_below(&dir.path().join("docs")));
    assert!(!logs.may_lie_below(&dir.path().join("gen")));
}

/// A folder that exists is one folder however it is spelled (a link here, a
/// short name on Windows), and only that folder gains the other spelling.
#[test]
fn an_unresolved_destination_matches_another_spelling_of_its_existing_folder() {
    let dir = TempDir::new().unwrap();
    let (real, alias) = (dir.path().join("real"), dir.path().join("alias"));
    std::fs::create_dir(&real).unwrap();
    std::fs::create_dir(dir.path().join("elsewhere")).unwrap();
    crate::host_registration_snapshot::link_directory(&real, &alias);
    crate::host_registration_snapshot::link_directory(&dir.path().join("elsewhere"), &real.join("away"));
    let found = initialize(json!([{ "ensure_file": ["gen/{{ name }}.md", "x"] }]));

    for (declared, read) in [(&real, &alias), (&alias, &real)] {
        let context = biscuit_file::FileResolutionContext::new(declared).with_repository_root(declared);
        let pattern = found[0].pattern(&declared.join("doc.md"), &context, declared).unwrap();

        assert!(pattern.matches(&read.join("gen/notes.md")), "{}", read.display());
        assert!(pattern.may_lie_below(read), "{}", read.display());
        assert!(pattern.may_lie_below(&read.join("gen")), "{}", read.display());

        for other in [
            read.join("gen/notes.txt"),
            read.join("other/notes.md"),
            read.join("away/gen/notes.md"),
            dir.path().join("elsewhere/gen/notes.md"),
            dir.path().join("gen/notes.md"),
            dir.path().join("missing/gen/notes.md"),
        ] {
            assert!(!pattern.matches(&other), "{}", other.display());
        }
        assert!(!pattern.may_lie_below(&read.join("other")), "{}", read.display());
        assert!(!pattern.may_lie_below(&dir.path().join("elsewhere")));
    }
}

/// An append changes an existing file's content but never whether it
/// exists; `ensure_file` leaves an existing file as it is.
#[test]
fn an_append_changes_an_existing_files_content_but_not_its_existence() {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("log.jsonl"), "").unwrap();
    std::fs::write(dir.path().join("kept.md"), "").unwrap();
    let session = PassiveSession::new();
    session.declare_initializer_write(&dir.path().join("log.jsonl"), InitializerChange::CreatesOrAppends, created("log.jsonl"));
    session.declare_initializer_write(&dir.path().join("kept.md"), InitializerChange::CreatesIfAbsent, created("kept.md"));
    session.declare_initializer_write(&dir.path().join("gen/new.md"), InitializerChange::CreatesIfAbsent, created("gen/new.md"));

    assert_eq!(session.initializer_changes(&dir.path().join("log.jsonl")), Some(changed("log.jsonl")));
    assert_eq!(session.created_file(&dir.path().join("log.jsonl")), None, "an existing file's existence is proven");
    assert_eq!(session.initializer_changes(&dir.path().join("kept.md")), None, "ensure_file leaves an existing file as it is");
    assert_eq!(session.initializer_changes(&dir.path().join("gen/new.md")), Some(created("gen/new.md")));

    // A listing changes only by a file that does not exist yet.
    let folder = [dir.path().join("gen")];
    assert_eq!(session.changes_listing(&folder, |path| path.extension().is_some_and(|ext| ext == "md")), Some(created("gen/new.md")));
    assert_eq!(session.changes_listing(&folder, |path| path.extension().is_some_and(|ext| ext == "txt")), None);
    assert_eq!(session.changes_listing(&[dir.path().to_path_buf()], |path| path.ends_with("log.jsonl")), None);
}

/// An unresolved destination may create any absent file its pattern
/// matches, and an unresolved append may change any existing one.
#[test]
fn an_unresolved_destination_defers_what_its_pattern_may_reach() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("logs")).unwrap();
    std::fs::write(dir.path().join("logs/old.jsonl"), "").unwrap();
    let source = dir.path().join("doc.md");
    let context = biscuit_file::FileResolutionContext::new(dir.path()).with_repository_root(dir.path());
    let found = initialize(json!([{ "append_line": ["logs/{{ day }}.jsonl", "x"] }]));
    let session = PassiveSession::new();
    let pattern = found[0].pattern(&source, &context, dir.path()).unwrap();
    session.declare_unresolved_write(pattern, found[0].change(), created(&found[0].reference));

    assert!(session.created_file(&dir.path().join("logs/new.jsonl")).is_some());
    assert!(session.created_file(&dir.path().join("logs/new.md")).is_none());
    assert!(session.created_file(&dir.path().join("logs/old.jsonl")).is_none(), "an existing file still exists");
    assert!(matches!(session.initializer_changes(&dir.path().join("logs/old.jsonl")), Some(DeferralReason::ChangedAtLaunch { .. })));
    assert!(session.changes_listing(&[dir.path().join("logs")], |_| true).is_some());
    assert!(session.changes_listing(&[dir.path().join("docs")], |_| true).is_none());
}

/// A dry composition in `dir` whose session declares each `(name, change)`.
fn dry_compose_writes(dir: &Path, text: &str, writes: &[(&str, InitializerChange)]) -> (Result<String, MarkdownError>, PassiveSession) {
    let path: PathBuf = dir.join("doc.md");
    std::fs::write(&path, text).unwrap();
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir, ""))
        .with_source_file(path.clone())
        .with_dry_run();
    let session = options.passive_session().cloned().unwrap();
    for (name, change) in writes {
        session.declare_initializer_write(&dir.join(name), *change, created(name));
    }
    let composed = Markdown::try_from(path.as_path())
        .unwrap()
        .compose_with(&crate::request_support::request(options))
        .map(|(composed, _)| composed.content().to_string());
    (composed, session)
}

fn deferred(session: &PassiveSession) -> Vec<(DeferredConstruct, DeferralReason)> {
    session.deferrals().into_iter().map(|deferral| (deferral.construct, deferral.reason)).collect()
}

const APPENDS: InitializerChange = InitializerChange::CreatesOrAppends;
const ENSURES: InitializerChange = InitializerChange::CreatesIfAbsent;

/// Every content reader of an existing file an append targets leaves its
/// verdict to launch; with the file only ensured, each reads it as it is.
macro_rules! existing_content_readers {
    ($($name:ident: $text:expr, $construct:expr;)*) => {$(
        mod $name {
            use super::*;

            fn fixture() -> TempDir {
                let dir = TempDir::new().unwrap();
                std::fs::write(dir.path().join("blank.md"), "").unwrap();
                std::fs::write(dir.path().join("rows.jsonl"), "").unwrap();
                dir
            }

            #[test]
            fn appended() {
                let dir = fixture();
                let name = if $text.contains("rows.jsonl") { "rows.jsonl" } else { "blank.md" };
                let (composed, session) = dry_compose_writes(dir.path(), $text, &[(name, APPENDS)]);
                composed.unwrap();
                assert!(deferred(&session).contains(&($construct, changed(name))), "{:?}", deferred(&session));
            }

            #[test]
            fn ensured() {
                let dir = fixture();
                let name = if $text.contains("rows.jsonl") { "rows.jsonl" } else { "blank.md" };
                let (_, session) = dry_compose_writes(dir.path(), $text, &[(name, ENSURES)]);
                assert!(deferred(&session).is_empty(), "{:?}", deferred(&session));
            }
        }
    )*};
}

existing_content_readers! {
    a_file_directive_on_an_appended_file: "Read:\n\n::file blank.md\n", DeferredConstruct::Transclusion;
    a_code_directive_on_an_appended_file: "Read:\n\n::code blank.md\n", DeferredConstruct::Transclusion;
    a_prologue_on_an_appended_file: "---\nprologue: blank.md\n---\n\nRead.\n", DeferredConstruct::Transclusion;
    a_body_empty_check_on_an_appended_file:
        "::block when=\"!markdown_body_empty('blank.md')\"\nRead.\n::end-block\n", DeferredConstruct::BlockCondition;
    a_title_read_of_an_appended_file: "Title {{ markdown_title('blank.md') }}.\n", DeferredConstruct::Interpolation;
    a_data_read_of_an_appended_file: "Rows {{ length(load_data('rows.jsonl')) }}.\n", DeferredConstruct::Interpolation;
}

/// `file_exists` of an existing file stays proven whatever changes it;
/// a listing changes only when a declared file is still absent.
#[test]
fn existence_of_an_appended_file_is_proven_and_a_listing_waits_for_a_new_file() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("gen")).unwrap();
    std::fs::write(dir.path().join("gen/old.md"), "").unwrap();
    let text = "{{ file_exists('gen/old.md') }} {{ length(find_files('gen/*.md')) }}\n";

    let (composed, session) = dry_compose_writes(dir.path(), text, &[("gen/old.md", APPENDS)]);
    assert_eq!(composed.unwrap().trim(), "true 1", "{:?}", deferred(&session));

    let (composed, session) = dry_compose_writes(dir.path(), text, &[("gen/new.md", ENSURES)]);
    let body = composed.unwrap();
    assert!(body.contains("{{ length(find_files('gen/*.md')) }}"), "{body}");
    assert!(body.starts_with("true"), "{body}");
    assert!(deferred(&session).contains(&(DeferredConstruct::Interpolation, created("gen/new.md"))), "{:?}", deferred(&session));

    let (composed, _) = dry_compose_writes(dir.path(), text, &[("other/new.md", ENSURES)]);
    assert_eq!(composed.unwrap().trim(), "true 1", "an unrelated file changes no listing");
}

/// `validate_schema` reads the page's `$schema` file and its named-type
/// imports; one the run creates first decides the verdict only at launch.
macro_rules! indirect_schema_reads {
    ($($name:ident: $schema:expr, $declared:expr;)*) => {$(
        mod $name {
            use super::*;

            fn fixture() -> TempDir {
                let dir = TempDir::new().unwrap();
                std::fs::write(dir.path().join("page.md"), "---\n$schema: gen/schema.yaml\ntopic: hi\n---\n").unwrap();
                if let Some(schema) = $schema {
                    std::fs::create_dir_all(dir.path().join("gen")).unwrap();
                    std::fs::write(dir.path().join("gen/schema.yaml"), schema).unwrap();
                }
                dir
            }

            const TEXT: &str = "Valid {{ validate_schema('page.md') }}.\n";

            #[test]
            fn created() {
                let dir = fixture();
                let (composed, session) = dry_compose_writes(dir.path(), TEXT, &[($declared, ENSURES)]);
                composed.unwrap();
                assert!(
                    deferred(&session).iter().any(|(construct, _)| *construct == DeferredConstruct::Interpolation),
                    "{:?}",
                    deferred(&session)
                );
            }

            #[test]
            fn unrelated() {
                let dir = fixture();
                let (composed, _) = dry_compose_writes(dir.path(), TEXT, &[("gen/unrelated.yaml", ENSURES)]);
                assert!(composed.is_err(), "the missing schema file is still missing: {composed:?}");
            }
        }
    )*};
}

indirect_schema_reads! {
    a_created_schema_file_read_through_validate_schema: None::<&str>, "gen/schema.yaml";
    a_created_named_type_import_read_through_validate_schema:
        Some("kind: schema\n$schema:\n    topic: Topic@types.yaml\n"), "gen/types.yaml";
}

/// A link into an existing file an append targets is not judged against
/// the headings the file holds now; without the append, the missing
/// fragment is still an issue.
#[test]
fn a_fragment_link_into_an_appended_file_is_not_judged() {
    use darkmatter::markdown::reference::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;

    let issues = |writes: &[(&str, InitializerChange)]| {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("notes.md"), "# Now\n").unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, "See [later](notes.md#later).\n").unwrap();
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), ""))
            .with_source_file(path.clone())
            .with_dry_run();
        let session = options.passive_session().cloned().unwrap();
        for (name, change) in writes {
            session.declare_initializer_write(&dir.path().join(name), *change, created(name));
        }
        let request = crate::request_support::request(options);
        let mut validation = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
        validation.validate_fragments = true;
        let report = Markdown::try_from(path.as_path()).unwrap().validate_references(validation).unwrap();
        report.issues.len()
    };

    assert_eq!(issues(&[("notes.md", APPENDS)]), 0);
    assert_eq!(issues(&[("notes.md", ENSURES)]), 1, "ensure_file leaves the headings as they are");
}

/// The reference graph does not descend into an existing inclusion an
/// append targets: what it includes is known only at launch.
#[test]
fn the_reference_graph_does_not_walk_an_appended_inclusion() {
    use darkmatter::markdown::reference::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;

    let issues = |change: InitializerChange| {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("part.md"), "::file missing.md\n").unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, "::file part.md\n").unwrap();
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), ""))
            .with_source_file(path.clone())
            .with_dry_run();
        options.passive_session().unwrap().declare_initializer_write(&dir.path().join("part.md"), change, created("part.md"));
        let request = crate::request_support::request(options);
        let validation = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
        Markdown::try_from(path.as_path()).unwrap().validate_references(validation).unwrap().issues.len()
    };

    assert_eq!(issues(APPENDS), 0);
    assert_eq!(issues(ENSURES), 1, "an unchanged inclusion is walked");
}

/// The pre-flight walk does not read an existing inclusion or `prologue`
/// an append targets: what it holds is known only at launch.
macro_rules! preflight_walks {
    ($($name:ident: $text:expr;)*) => {$(
        #[test]
        fn $name() {
            let walk = |change: InitializerChange| {
                let dir = TempDir::new().unwrap();
                std::fs::write(dir.path().join("part.md"), "::file missing.md\n").unwrap();
                let path = dir.path().join("doc.md");
                std::fs::write(&path, $text).unwrap();
                let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), ""))
                    .with_source_file(path.clone())
                    .with_dry_run();
                options.passive_session().unwrap().declare_initializer_write(&dir.path().join("part.md"), change, created("part.md"));
                let request = crate::request_support::request(options);
                Markdown::try_from(path.as_path()).unwrap().compose_preflight(&request).map(|_| ())
            };
            walk(APPENDS).expect("an appended inclusion is not walked");
            assert!(walk(ENSURES).is_err(), "an unchanged inclusion is walked and its missing child refused");
        }
    )*};
}

preflight_walks! {
    the_preflight_walk_skips_an_appended_inclusion: "::file part.md\n";
    the_preflight_walk_skips_an_appended_prologue: "---\nprologue: part.md\n---\n\nBody.\n";
}

/// Every effect the catalog classifies as writing a file is listed, with
/// the catalog's effect; the frontmatter verbs rewrite an existing file.
#[test]
fn every_file_writing_effect_in_the_catalog_is_listed_with_its_change() {
    let verbs = [
        ("set_frontmatter", json!(["g.md", "k", "v"])),
        ("merge_frontmatter", json!(["g.md", "{{ patch }}"])),
        ("delete_frontmatter", json!(["g.md", "k"])),
        ("increment_frontmatter", json!(["g.md", "k"])),
        ("decrement_frontmatter", json!(["g.md", "k"])),
        ("append_frontmatter", json!(["g.md", "k", "v"])),
        ("prepend_frontmatter", json!(["g.md", "k", "v"])),
    ];
    for (verb, args) in verbs {
        let found = initialize(json!([{ verb: args }]));
        assert_eq!(found.len(), 1, "{verb}");
        assert_eq!(found[0].change(), InitializerChange::ChangesExisting, "{verb}");
        // A merged object named by a value is known only when it runs.
        let expected = (verb != "merge_frontmatter").then(|| vec!["k".to_string()]);
        assert_eq!(found[0].properties, expected, "{verb}");
        assert_eq!(darkmatter::lifecycle::file_change(verb), Some(InitializerChange::ChangesExisting));
    }
    // Every catalogued verb is classified; only these write no file.
    let silent: Vec<&str> = darkmatter::effects::EFFECT_DESCRIPTORS
        .iter()
        .filter(|descriptor| descriptor.file_change.is_none())
        .map(|descriptor| descriptor.signature)
        .collect();
    assert_eq!(silent, ["set(key, value)", "ensure_dir(dir)", "http_post(url, body)"]);
}

/// The keys a frontmatter verb writes are listed when its operands name
/// them; a templated key or a merged value is known only when it runs, and
/// a verb that writes no frontmatter writes no key.
#[test]
fn a_frontmatter_write_lists_the_keys_its_operands_name() {
    let properties = |stack: serde_json::Value| initialize(stack).remove(0).properties;
    let keys = |names: &[&str]| Some(names.iter().map(ToString::to_string).collect::<Vec<_>>());
    assert_eq!(properties(json!([{ "merge_frontmatter": ["g.md", "{{ {ready: true, dest: 'x'} }}"] }])), keys(&["ready", "dest"]));
    assert_eq!(properties(json!([{ "merge_frontmatter": ["g.md", "{{ {...patch} }}"] }])), None);
    assert_eq!(properties(json!([{ "set_frontmatter": ["g.md", "{{ key }}", "v"] }])), None);
    assert_eq!(properties(json!([{ "ensure_file": "g.md" }])), keys(&[]));
}

/// A session forked from another keeps the declarations made so far and
/// takes later ones of its own: a declaration made on the fork never
/// reaches the original, nor one made on the original the fork.
#[test]
fn a_forked_session_keeps_its_own_later_declarations() {
    let dir = TempDir::new().unwrap();
    let original = PassiveSession::new();
    original.defer_created(&dir.path().join("root.md"), created("root.md"));
    let fork = original.forking_declarations();
    fork.defer_created(&dir.path().join("later.md"), created("later.md"));
    original.defer_created(&dir.path().join("after.md"), created("after.md"));

    assert_eq!(fork.created_file(&dir.path().join("root.md")), Some(created("root.md")));
    assert_eq!(fork.sharing_observations().created_file(&dir.path().join("later.md")), Some(created("later.md")));
    assert_eq!(fork.created_file(&dir.path().join("after.md")), None);
    assert_eq!(original.created_file(&dir.path().join("later.md")), None);
    assert!(fork.observations().same_observations(original.observations()));
}

/// Two writes to one destination keep both effects.
#[test]
fn two_writes_to_one_destination_combine_their_effects() {
    use InitializerChange::{ChangesExisting, CreatesIfAbsent, CreatesOrAppends, CreatesOrRewrites};
    assert_eq!(CreatesIfAbsent.combine(CreatesIfAbsent), CreatesIfAbsent);
    assert_eq!(CreatesIfAbsent.combine(CreatesOrAppends), CreatesOrAppends);
    assert_eq!(CreatesIfAbsent.combine(ChangesExisting), CreatesOrRewrites);
    assert_eq!(ChangesExisting.combine(CreatesIfAbsent), CreatesOrRewrites);
    assert_eq!(CreatesOrAppends.combine(CreatesIfAbsent), CreatesOrAppends);
    assert_eq!(ChangesExisting.combine(ChangesExisting), ChangesExisting);
    assert_eq!(CreatesOrAppends.combine(ChangesExisting), CreatesOrAppends);
}

/// A frontmatter rewrite changes an existing file's content and never
/// makes an absent file exist.
#[test]
fn a_frontmatter_rewrite_changes_an_existing_file_but_creates_none() {
    let dir = TempDir::new().unwrap();
    std::fs::write(dir.path().join("facts.md"), "").unwrap();
    let session = PassiveSession::new();
    session.declare_initializer_write(&dir.path().join("facts.md"), REWRITES, created("facts.md"));
    session.declare_initializer_write(&dir.path().join("gen/absent.md"), REWRITES, created("gen/absent.md"));

    assert_eq!(session.initializer_changes(&dir.path().join("facts.md")), Some(changed("facts.md")));
    assert_eq!(session.created_file(&dir.path().join("gen/absent.md")), None, "a rewrite refuses an absent file");
    assert_eq!(session.initializer_changes(&dir.path().join("gen/absent.md")), None);
    assert_eq!(session.changes_listing(&[dir.path().join("gen")], |_| true), None);
}

/// One page block over a rewritten file, read through the shapes a reader
/// can take; an unrelated rewrite leaves the empty verdict.
#[test]
fn a_read_of_a_rewritten_file_waits_for_launch() {
    for text in [
        "::file facts.md\n",
        "::block when=\"frontmatter('facts.md').ready\"\nRead.\n::end-block\n",
        "::block when=\"try_frontmatter('facts.md').value.ready\"\nRead.\n::end-block\n",
    ] {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("facts.md"), "---\nready: false\n---\n").unwrap();
        std::fs::write(dir.path().join("other.md"), "").unwrap();
        let (composed, session) = dry_compose_writes(dir.path(), text, &[("facts.md", REWRITES)]);
        composed.unwrap();
        assert!(deferred(&session).iter().any(|(_, reason)| *reason == changed("facts.md")), "{text}: {:?}", deferred(&session));

        let (_, session) = dry_compose_writes(dir.path(), text, &[("other.md", REWRITES)]);
        assert!(deferred(&session).is_empty(), "{text}: {:?}", deferred(&session));
    }
}

/// A destination pattern ensured and then appended to changes an existing
/// file as an append alone does, in either order.
#[test]
fn a_repeated_destination_pattern_keeps_its_strongest_effect() {
    let dir = TempDir::new().unwrap();
    std::fs::create_dir_all(dir.path().join("gen")).unwrap();
    std::fs::write(dir.path().join("gen/facts.md"), "").unwrap();
    let source = dir.path().join("doc.md");
    let context = biscuit_file::FileResolutionContext::new(dir.path()).with_repository_root(dir.path());
    let ensured = initialize(json!([{ "ensure_file": "gen/{{ dest }}.md" }, { "append_line": ["gen/{{ dest }}.md", "x"] }]));
    for order in [[0, 1], [1, 0]] {
        let session = PassiveSession::new();
        for index in order {
            let write = &ensured[index];
            session.declare_unresolved_write(write.pattern(&source, &context, dir.path()).unwrap(), write.change(), created(&write.reference));
        }
        assert!(session.initializer_changes(&dir.path().join("gen/facts.md")).is_some(), "{order:?}");
    }
    let session = PassiveSession::new();
    session.declare_unresolved_write(ensured[0].pattern(&source, &context, dir.path()).unwrap(), ensured[0].change(), created("x"));
    assert!(session.initializer_changes(&dir.path().join("gen/facts.md")).is_none(), "ensure_file alone keeps the file");
}

const REWRITES: InitializerChange = InitializerChange::ChangesExisting;

/// `::toc-linking` selects its target and reads its headings only at
/// launch when the run creates or changes that target first; an unrelated
/// write keeps the composed verdict.
#[test]
fn a_toc_target_the_run_writes_first_is_left_unchecked() {
    let missing = |declared: &str| {
        let dir = TempDir::new().unwrap();
        let (composed, session) = dry_compose_writes(dir.path(), "::toc-linking ./gen/facts.md\n", &[(declared, ENSURES)]);
        (composed.unwrap().contains("::toc-linking"), deferred(&session).len())
    };
    assert_eq!(missing("gen/facts.md"), (true, 1));
    // The reference check reports the miss
    // (`the_reference_graph_leaves_a_created_toc_target_to_launch`).
    assert_eq!(missing("gen/other.md"), (false, 0), "an unrelated creation leaves the target missing");

    let blank = |change: InitializerChange| {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("facts.md"), "").unwrap();
        let (composed, session) = dry_compose_writes(dir.path(), "::toc-linking ./facts.md\n", &[("facts.md", change)]);
        composed.unwrap();
        deferred(&session)
    };
    assert_eq!(blank(APPENDS), [(DeferredConstruct::Transclusion, changed("facts.md"))]);
    assert_eq!(blank(REWRITES), [(DeferredConstruct::Transclusion, changed("facts.md"))]);
    assert!(blank(ENSURES).is_empty(), "ensure_file leaves the headings as they are");
}

/// The reference check does not report a `::toc-linking` target the run
/// creates first as missing.
#[test]
fn the_reference_graph_leaves_a_created_toc_target_to_launch() {
    use darkmatter::markdown::reference::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;

    let issues = |declared: &str| {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, "::toc-linking ./gen/facts.md\n").unwrap();
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), ""))
            .with_source_file(path.clone())
            .with_dry_run();
        options.passive_session().unwrap().defer_created(&dir.path().join(declared), created(declared));
        let request = crate::request_support::request(options);
        let validation = ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request));
        Markdown::try_from(path.as_path()).unwrap().validate_references(validation).unwrap().issues.len()
    };
    assert_eq!(issues("gen/facts.md"), 0);
    assert_eq!(issues("gen/other.md"), 1);
}

/// Approval discovery (`compose_preflight`) selects a `::toc-linking` chain
/// by the same rule as composition and the reference graph: a primary the
/// run creates first is left to launch, ahead of an existing fallback; an
/// unrelated creation keeps the missing-target error, the fallback, and a
/// trailing `false`'s suppression.
#[test]
fn approval_discovery_leaves_a_created_toc_target_to_launch() {
    let preflight = |text: &str, declared: &str| {
        let dir = TempDir::new().unwrap();
        std::fs::write(dir.path().join("fallback.md"), "## Old\n").unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, text).unwrap();
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), ""))
            .with_source_file(path.clone())
            .with_dry_run();
        let session = options.passive_session().cloned().unwrap();
        session.declare_initializer_write(&dir.path().join(declared), ENSURES, created(declared));
        let request = crate::request_support::request(options);
        Markdown::try_from(path.as_path()).unwrap().compose_preflight(&request).map(|report| report.approval_set())
    };
    let single = "::toc-linking ./gen/facts.md\n";
    let chained = "::toc-linking \"./gen/facts.md | ./fallback.md\"\n";
    let optional = "::toc-linking \"./gen/facts.md | false\"\n";

    for text in [single, chained, optional] {
        assert!(preflight(text, "gen/facts.md").is_ok(), "{text}: the created primary is selected at launch");
    }
    assert!(preflight(single, "gen/other.md").is_err(), "an unrelated creation leaves the target missing");
    assert!(preflight(chained, "gen/other.md").is_ok(), "the existing fallback is still selected");
    assert!(preflight(optional, "gen/other.md").is_ok(), "a trailing `false` still suppresses the miss");
    // A malformed directive is proven before any target is selected.
    let malformed = preflight("::toc-linking ./gen/facts.md level=h9\n", "gen/facts.md");
    assert!(
        matches!(malformed, Err(MarkdownError::TocLinking(darkmatter::markdown::compose::TocLinkingError::InvalidLevel { .. }))),
        "a syntax error stays an error: {malformed:?}"
    );
}

/// A `::file-links` listing the run may add a file to first is left
/// unchecked, in either listing form; appending to a listed file or
/// creating one elsewhere keeps the listing.
#[test]
fn a_file_listing_the_run_may_extend_is_left_unchecked() {
    for text in ["::file-links ./gen/*.md\n", "::file-links --dir gen\n"] {
        let listing = |writes: &[(&str, InitializerChange)]| {
            let dir = TempDir::new().unwrap();
            std::fs::create_dir_all(dir.path().join("gen")).unwrap();
            std::fs::create_dir_all(dir.path().join("elsewhere")).unwrap();
            std::fs::write(dir.path().join("gen/old.md"), "").unwrap();
            let (composed, session) = dry_compose_writes(dir.path(), text, writes);
            composed.unwrap();
            deferred(&session)
        };
        assert_eq!(listing(&[("gen/new.md", ENSURES)]), [(DeferredConstruct::Transclusion, created("gen/new.md"))], "{text}");
        assert!(listing(&[("elsewhere/new.md", ENSURES)]).is_empty(), "{text}");
        assert!(listing(&[("gen/old.md", APPENDS)]).is_empty(), "{text}");
        assert!(listing(&[("gen/new.json", ENSURES)]).is_empty(), "{text}: not a listed extension");
    }
}

/// Two frontmatter values holding the same span each read the declared
/// file, so each is deferred, whichever key a later read names. The session's report
/// holds the repeated deferral once; whether a key deferred is its own
/// evaluation's record (`PassiveSession::recording_scope`).
macro_rules! repeated_frontmatter_value_cases {
    ($($name:ident: $second:literal, $read:literal, $deferred:literal;)*) => {$(
        #[test]
        fn $name() {
            let dir = TempDir::new().unwrap();
            let text = format!(
                "---\nother: \"{{{{ file_exists('gen/facts.md') }}}}\"\nready: \"{}\"\n---\n::block when=\"{}\"\nReady.\n::end-block\n",
                $second, $read
            );

            let (composed, session) = dry_compose(dir.path(), &text, &["gen/facts.md"]);
            let body = composed.unwrap();
            let block_deferred = session
                .deferrals()
                .iter()
                .any(|deferral| deferral.construct == DeferredConstruct::BlockCondition);
            assert_eq!(block_deferred, $deferred, "{body}");
            assert_eq!(body.contains("::block when="), $deferred, "{body}");
        }
    )*};
}

repeated_frontmatter_value_cases! {
    a_second_value_holding_the_same_span_is_deferred_too: "found: {{ file_exists('gen/facts.md') }}", "ready == 'found: true'", true;
    a_second_value_holding_it_in_parentheses_is_deferred_too: "found: {{ (file_exists('gen/facts.md')) }}", "ready == 'found: true'", true;
    a_second_value_on_an_unrelated_path_is_settled_false: "found: {{ file_exists('gen/other.md') }}", "ready == 'found: true'", false;
}

/// A document's own `prologue`/`epilogue` the host declares rewritten
/// before it composes (`declare_rewritten_field`) names no target in
/// composition, the pre-flight walk, or the reference graph; a rewrite of
/// another document's field, or of another field, keeps the miss.
#[test]
fn a_section_rewritten_in_the_document_itself_names_no_target() {
    use darkmatter::markdown::reference::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;

    // (composition succeeded, the walk succeeded, graph issues).
    let observe = |key: &str, declared_in: &str, field: Option<&str>| {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, format!("---\n{key}: ./missing.md\n---\n\nBody.\n")).unwrap();
        std::fs::write(dir.path().join("other.md"), "Other.\n").unwrap();
        let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), ""))
            .with_source_file(path.clone())
            .with_dry_run();
        let session = options.passive_session().cloned().unwrap();
        let reason = DeferralReason::WrittenAtLaunch { name: key.to_string() };
        session.declare_rewritten_field(&dir.path().join(declared_in), field, reason.clone());
        let request = crate::request_support::request(options);
        let markdown = Markdown::try_from(path.as_path()).unwrap();
        let composed = markdown.compose_with(&request).is_ok();
        let walked = markdown.compose_preflight(&request).is_ok();
        let issues = markdown
            .validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)))
            .unwrap()
            .issues
            .len();
        if composed {
            assert!(deferred(&session).contains(&(DeferredConstruct::Transclusion, reason)), "{:?}", session.deferrals());
        }
        (composed, walked, issues)
    };

    for key in ["prologue", "epilogue"] {
        assert_eq!(observe(key, "doc.md", Some(key)), (true, true, 0), "{key}");
        assert_eq!(observe(key, "./doc.md", None), (true, true, 0), "{key}: any key");
        assert_eq!(observe(key, "other.md", Some(key)), (false, false, 1), "{key}: another document");
        assert_eq!(observe(key, "doc.md", Some("ready")), (false, false, 1), "{key}: another field");
    }
}

#[test]
fn a_body_append_is_distinct_from_ensuring_and_rewriting_frontmatter() {
    let dir = TempDir::new().unwrap();
    let document = dir.path().join("doc.md");
    let other = dir.path().join("other.md");
    std::fs::write(&document, "Body.").unwrap();
    std::fs::write(&other, "Other.").unwrap();

    for second in [APPENDS, REWRITES] {
        for ordered in [[ENSURES, second], [second, ENSURES]] {
            let session = PassiveSession::new();
            for change in ordered {
                session.declare_initializer_write(&document, change, created("doc.md"));
            }
            let dot_spelling = dir.path().join("./doc.md");
            assert_eq!(session.initializer_changes(&dot_spelling), Some(changed("doc.md")));
            let expected_append = (second == APPENDS).then(|| changed("doc.md"));
            assert_eq!(session.appended_body(&dot_spelling), expected_append);
            assert_eq!(session.appended_body(&other), None);
        }
    }
}

#[test]
fn absent_empty_and_malformed_rewritten_sections_are_unknown_before_parsing() {
    use darkmatter::markdown::reference::ReferenceGraphOptions;
    use darkmatter::markdown::reference::validate::ReferenceValidationOptions;

    let dir = TempDir::new().unwrap();
    let path = dir.path().join("doc.md");
    let context = ComposeContext::capture_for_content(dir.path(), "");
    for old in ["", "prologue: []\n", "prologue: false\n", "prologue: [1, ./missing.md]\n"] {
        for (field, matching) in [("prologue", true), ("unrelated", false)] {
            std::fs::write(&path, format!("---\n{old}epilogue: 'Known epilogue.'\n---\n\nBody.\n")).unwrap();
            let options = ComposeOptions::new_with_context(context.clone())
                .with_source_file(path.clone()).with_dry_run();
            let session = options.passive_session().cloned().unwrap();
            let reason = DeferralReason::WrittenAtLaunch { name: field.to_string() };
            session.declare_rewritten_field(&path, Some(field), reason.clone());
            let request = crate::request_support::request(options);
            let markdown = Markdown::try_from(path.as_path()).unwrap();
            let composed = markdown.compose_with(&request);
            let walked = markdown.compose_preflight(&request);
            let graph = markdown.validate_references(ReferenceValidationOptions::with_graph(ReferenceGraphOptions::with_compose(&request)));
            let transclusions = markdown.transclusions_with_options(&request);
            let should_parse = matching || old.is_empty() || old.contains("[]");
            assert_eq!(composed.is_ok(), should_parse, "{old:?} {field}");
            assert_eq!(walked.is_ok(), should_parse, "{old:?} {field}");
            let deferrals = session.deferrals();
            assert_eq!(deferrals.iter().filter(|item| item.key.as_deref() == Some("prologue")).count(), usize::from(matching), "{deferrals:?}");
            if should_parse {
                let (composed, _) = composed.unwrap();
                assert!(composed.content().contains("Body.") && composed.content().contains("Known epilogue."));
                assert!(graph.unwrap().issues.is_empty());
                let transclusions = transclusions.unwrap();
                assert_eq!(transclusions.len(), 1);
                assert_eq!(transclusions[0].raw_target, "Known epilogue.");
            } else {
                assert!(transclusions.is_err());
                assert!(graph.is_err(), "{old:?} {field}");
            }
        }
    }
}

#[test]
fn a_templated_rewrite_is_scoped_to_its_matching_document_and_field() {
    let dir = TempDir::new().unwrap();
    let source = dir.path().join("source.md");
    let context = biscuit_file::FileResolutionContext::new(dir.path()).with_repository_root(dir.path());
    let found = initialize(json!([{ "set_frontmatter": ["notes-{{ suffix }}.md", "prologue", "./section.md"] }]));
    let document = dir.path().join("notes-day.md");
    let other = dir.path().join("summary-day.md");
    std::fs::write(&document, "Body.").unwrap();
    std::fs::write(&other, "Other.").unwrap();
    let pattern = found[0].pattern(&source, &context, dir.path()).unwrap();
    let reason = DeferralReason::WrittenAtLaunch { name: "prologue".into() };
    let session = PassiveSession::new();
    session.declare_unresolved_rewrite(pattern, Some("prologue"), reason.clone());

    assert_eq!(session.rewritten_field(&document, "prologue"), Some(reason.clone()));
    assert_eq!(session.named_rewrites(&document), vec![("prologue".into(), reason)]);
    assert_eq!(session.rewritten_field(&document, "epilogue"), None);
    assert_eq!(session.rewritten_field(&other, "prologue"), None);
    assert!(session.named_rewrites(&other).is_empty());
}

/// A write's verb, change, reference, template flag, properties, and
/// conditional flag.
type ListedWrite = (String, InitializerChange, String, bool, Option<Vec<String>>, bool);

/// What a listing says about each write, beside the authored path that
/// differs between a call and its mapping.
fn listed_writes(found: &[darkmatter::lifecycle::CreatedFile]) -> Vec<ListedWrite> {
    found
        .iter()
        .map(|file| (file.verb.clone(), file.change(), file.reference.clone(), file.template, file.properties.clone(), file.conditional))
        .collect()
}

/// A call's string literal is the destination its mapping writes as plain
/// text: listed as a literal, resolved by the same target resolver, and
/// with the same frontmatter keys. Only the authored path differs, since a
/// call has no verb key.
#[test]
fn lifecycle_call_form_a_literal_call_operand_is_listed_like_its_mapping() {
    let dir = TempDir::new().unwrap();
    let source = dir.path().join("doc.md");
    let context = biscuit_file::FileResolutionContext::new(dir.path()).with_repository_root(dir.path());
    let mappings = initialize(json!([
        { "ensure_file": "./generated.md" },
        { "ensure_file": ["./b.md", "content"] },
        { "append_line": ["c.yaml", "kind: task"] },
        { "set_frontmatter": ["g.md", "ready", true] },
        { "merge_frontmatter": ["g.md", "{{ {ready: true, dest: 'x'} }}"] },
        { "when": "flag", "then": [{ "ensure_file": "e.md" }] },
    ]));
    let calls = initialize(json!([
        "ensure_file('./generated.md')",
        "ensure_file('./b.md', 'content')",
        "append_line('c.yaml', 'kind: task')",
        "set_frontmatter('g.md', 'ready', true)",
        "merge_frontmatter('g.md', {ready: true, dest: 'x'})",
        { "when": "flag", "then": ["ensure_file('e.md')"] },
    ]));

    assert_eq!(listed_writes(&calls), listed_writes(&mappings));
    assert!(calls.iter().all(|file| !file.template));
    assert_eq!(calls[3].properties, Some(vec!["ready".to_string()]));
    for (call, mapping) in calls.iter().zip(&mappings) {
        assert_eq!(call.target(&source, &context, dir.path()), mapping.target(&source, &context, dir.path()));
    }
    assert_eq!(calls[0].target(&source, &context, dir.path()), Some(dir.path().join("generated.md")));
    assert_eq!(calls[0].path.to_string(), "initialize[0]");
    assert_eq!(mappings[0].path.to_string(), "initialize[0].ensure_file");
}

/// A computed call operand names no file before the event runs: it is
/// listed as the whole-value expression it equals, bounded by the same
/// pattern, and a computed frontmatter key or spread object leaves its keys
/// unknown, as the mapping's does.
#[test]
fn lifecycle_call_form_a_computed_call_operand_is_deferred_like_a_whole_value_expression() {
    let dir = TempDir::new().unwrap();
    let source = dir.path().join("doc.md");
    let context = biscuit_file::FileResolutionContext::new(dir.path()).with_repository_root(dir.path());
    let mappings = initialize(json!([
        { "ensure_file": "{{ target }}" },
        { "set_frontmatter": ["g.md", "{{ key }}", true] },
        { "merge_frontmatter": ["g.md", "{{ {...patch} }}"] },
    ]));
    let calls = initialize(json!([
        "ensure_file(target)",
        "set_frontmatter('g.md', key, true)",
        "merge_frontmatter('g.md', {...patch})",
    ]));

    assert_eq!(listed_writes(&calls), listed_writes(&mappings));
    assert!(calls[0].template && calls[0].reference == "{{ target }}", "{:?}", calls[0]);
    assert_eq!(calls[0].target(&source, &context, dir.path()), None, "a computed operand names no file before it runs");
    assert_eq!(calls[1].properties, None);
    assert_eq!(calls[2].properties, None);
    let pattern = calls[0].pattern(&source, &context, dir.path()).unwrap();
    assert!(pattern.matches(&dir.path().join("any/where.md")));
    assert!(!pattern.matches(&dir.path().parent().unwrap().join("elsewhere.md")), "the effect writes only below its mutation root");

    // A concatenation is one computed operand, never a file named by its text.
    let concatenated = initialize(json!(["ensure_file('gen/' + day + '.md')"]));
    assert!(concatenated[0].template, "{:?}", concatenated[0]);
    assert_eq!(concatenated[0].target(&source, &context, dir.path()), None);
}

/// A dry run declares the file a call creates in `initialize` before the
/// body's read of it, exactly as it declares the mapping's: the read is left
/// for launch with the same reason, and nothing is written.
#[test]
fn lifecycle_call_form_an_initialized_call_leaves_a_dependent_read_unchecked_and_writes_nothing() {
    let outcome = |initialize: &str| {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("doc.md");
        std::fs::write(&path, format!("---\ninitialize:\n  - {initialize}\n---\n\nRead:\n\n::file ./generated.md\n")).unwrap();
        let markdown = Markdown::try_from(path.as_path()).unwrap();
        let options = md_host::parse_options(None);
        let frontmatter = serde_json::to_value(markdown.frontmatter().as_map()).unwrap();
        let config = parse_lifecycle_config_with(&frontmatter, &path, &options).unwrap();
        let context = biscuit_file::FileResolutionContext::new(dir.path()).with_repository_root(dir.path());
        let compose = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), ""))
            .with_source_file(path.clone())
            .with_dry_run();
        let session = compose.passive_session().cloned().unwrap();
        for write in created_files(config.stack(LifecycleSignal::Initialize)) {
            let target = write.target(&path, &context, dir.path()).expect("a literal destination resolves");
            session.declare_initializer_write(&target, write.change(), created(&write.reference));
        }
        let composed = markdown.compose_with(&crate::request_support::request(compose)).map(|(composed, _)| composed.content().to_string());
        let body = composed.unwrap();
        assert!(body.contains("::file ./generated.md"), "{body}");
        assert!(!dir.path().join("generated.md").exists(), "a dry run creates no file");
        deferred(&session)
    };

    let mapping = outcome("ensure_file: ./generated.md");
    let call = outcome("\"ensure_file('./generated.md')\"");
    assert_eq!(call, mapping);
    assert!(call.contains(&(DeferredConstruct::Transclusion, created("./generated.md"))), "{call:?}");
}
