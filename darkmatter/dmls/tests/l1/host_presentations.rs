//! What hover and completion text show of a registered host is prepared
//! after the diagnostics it has no part in are published, and its arrival
//! changes those views alone: nothing is published, analyzed, or loaded
//! again for it.
//!
//! The server's registry worker runs one job at a time, so a presentation
//! held at the fixture's gate holds every job after it; a document's own
//! job is queued ahead of the first presentation by opening the document
//! while a startup probe is held.

use std::path::Path;

use dmls::work_counters::{host_loads, host_presentations, work_counts};
use dmls::{StartupEvent, StartupPhase};
use serde_json::json;

use crate::common::{LspFixture, LspWorkspace};
use crate::host_fixtures::{Bundle, MANIFEST_NAME, lifecycle_artifact_for};
use crate::host_registration_watches::{CHANGED, report, uri, watching_params};
use crate::registered_host_views::{hover_at, repository, write};
use crate::registered_yaml_kinds::TEAM_DEFINITION;
use crate::union_item_editor::{Document, initialize_params, offset_of, request};

/// `acme`'s `run` global, with one member typed by a named type used once.
const RUN: &str = "\
kind: namespace-schema
namespace: run
description: The run.
types:
    lap:
        index: \"number -> The lap's number.\"
$schema:
    lap: lap -> The current lap.
";

const MARKDOWN: &str = "---\nwidget:\n  size: 3\n---\n{{ run.lap }} {{ missing }}\n";
const TEAM: &str = "kind: team\nplatform:\n    name: slack\n";

/// `acme` with `run` as its `run` namespace and a registered `kind: team`.
fn bundle(run: &str) -> Bundle {
    Bundle::acme()
        .with_file("schemas/team.yaml", TEAM_DEFINITION)
        .with_member("schemas/run.yaml", run)
        .with_member("schemas/globals.lifecycle.json", &lifecycle_artifact_for("acme", &[("schemas/run.yaml", run)]))
}

fn install(root: &Path, run: &str) {
    bundle(run).write_to(&root.join("home/.acme"));
}

/// Opens `text` as `name` without waiting for its diagnostics.
fn open(fixture: &LspFixture<'_>, root: &Path, name: &str, text: &str) -> Document {
    write(root, name, text);
    let uri = uri(&root.join(name));
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": uri, "languageId": "markdown", "version": 1, "text": text } }),
    );
    Document { uri, text: text.to_string() }
}

/// The documentation of the completion item `label` just past `after`.
fn documentation(fixture: &mut LspFixture<'_>, document: &Document, after: &str, label: &str) -> String {
    let at = offset_of(&document.text, after, true);
    let result = request(fixture, "textDocument/completion", document, at);
    let items = result.get("items").unwrap_or(&result).as_array().cloned().unwrap_or_default();
    let item = items.iter().find(|item| item["label"] == label).unwrap_or_else(|| panic!("no {label}: {result}"));
    item["documentation"]["value"].as_str().unwrap_or_default().to_string()
}

/// Every view of the three documents a presentation could change, and the
/// hover of the Markdown document's one warning.
#[derive(Debug, PartialEq, Eq)]
struct Views {
    widget: String,
    lap: String,
    lap_item: String,
    platform: String,
    plain: String,
    warning: String,
}

struct Documents {
    markdown: Document,
    plain: Document,
    team: Document,
}

impl Documents {
    fn open(fixture: &LspFixture<'_>, root: &Path) -> Self {
        Self {
            markdown: open(fixture, root, "notes/widget.md", MARKDOWN),
            plain: open(fixture, root, "notes/plain.md", "{{ run.lap }}\n"),
            team: open(fixture, root, "notes/team.yaml", TEAM),
        }
    }

    fn all(&self) -> [&Document; 3] {
        [&self.markdown, &self.plain, &self.team]
    }

    fn views(&self, fixture: &mut LspFixture<'_>) -> Views {
        Views {
            widget: hover_at(fixture, &self.markdown, "widget:"),
            lap: hover_at(fixture, &self.markdown, "lap }}"),
            lap_item: documentation(fixture, &self.markdown, "{{ run.", "run.lap"),
            platform: hover_at(fixture, &self.team, "platform:"),
            plain: hover_at(fixture, &self.plain, "lap }}"),
            warning: hover_at(fixture, &self.markdown, "missing"),
        }
    }
}

/// A session whose documents are published while the first presentation is
/// held, and those documents.
fn held_at_presentation<'w>(workspace: &'w LspWorkspace) -> (LspFixture<'w>, Documents) {
    let root = workspace.path();
    repository(root, &[".acme"]);
    install(root, RUN);
    let mut fixture = LspFixture::start_with_presentation_gate(workspace);
    fixture.initialize_unlisted(watching_params(root));
    fixture.wait_for_file_list();
    let documents = Documents::open(&fixture, root);
    fixture.barrier();
    fixture.open_startup_probe_gate();
    fixture.wait_for_registry_jobs();
    (fixture, documents)
}

/// Diagnostics, hover, and completion answer from the ordinary
/// registrations while the presentation is held. Releasing it changes the
/// views of the documents the host identifies, and nothing else happens.
#[test]
fn an_installed_presentation_changes_hover_and_completion_alone() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let (mut fixture, documents) = held_at_presentation(&workspace);
    for document in documents.all() {
        assert!(fixture.take_buffered_diagnostics(&document.uri).is_some(), "{} is published", document.uri);
        while fixture.take_buffered_diagnostics(&document.uri).is_some() {}
    }
    assert_eq!(host_presentations(), 0, "the presentation is held");

    let ordinary = documents.views(&mut fixture);
    assert!(ordinary.widget.contains("Type: **widget**"), "{ordinary:#?}");
    assert!(ordinary.lap.contains("`lap` — The current lap."), "{ordinary:#?}");
    assert!(ordinary.lap_item.contains("`lap` — The current lap."), "{ordinary:#?}");
    assert!(ordinary.platform.contains("Type: **platform(required)**"), "{ordinary:#?}");
    assert!(ordinary.warning.contains("Undefined Variable"), "{ordinary:#?}");
    let (before, loads) = (work_counts(), host_loads());

    fixture.open_presentation_gate();
    fixture.wait_for_registry_jobs();
    let presented = documents.views(&mut fixture);
    assert!(presented.widget.contains("Type: **object**"), "{presented:#?}");
    assert!(presented.lap.contains("`object` — The current lap."), "{presented:#?}");
    assert!(presented.lap_item.contains("`object` — The current lap."), "{presented:#?}");
    assert!(presented.platform.contains("Type: **object**"), "{presented:#?}");
    assert_eq!(presented.plain, ordinary.plain, "no registered host identifies a document without frontmatter");
    assert_eq!(presented.warning, ordinary.warning, "a published warning still explains itself");

    let work = work_counts().since(before);
    assert_eq!(
        (work.publishes, work.provider_diagnostic_runs, work.overlay_builds, work.yaml_preparations, work.reads),
        (0, 0, 0, 0, 0),
        "{work:?}"
    );
    assert_eq!((host_loads(), host_presentations()), (loads, 1));
    for document in documents.all() {
        assert!(fixture.take_buffered_diagnostics(&document.uri).is_none(), "{} was published again", document.uri);
    }
    fixture.shutdown();
}

/// A release published while the last one's presentation is held loads once
/// that one finishes, shows its own ordinary view, and ends with its own
/// presentation.
#[test]
fn a_newer_release_replaces_the_presentation_of_the_last() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let root = workspace.path();
    let (mut fixture, documents) = held_at_presentation(&workspace);

    install(root, &RUN.replace("The current lap.", "The newer lap."));
    let manifest = root.join("home/.acme").join(MANIFEST_NAME);
    fixture.notify(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": uri(&manifest), "type": CHANGED }] }),
    );
    fixture.barrier();
    let loads = host_loads();
    fixture.release_presentation();
    // The held one was reported before the release, the next after it.
    fixture.wait_for_event(StartupEvent::PresentationPrepared { installed: true });
    fixture.wait_for_event(StartupEvent::PresentationPreparing);
    fixture.barrier();
    assert_eq!(host_loads(), loads + 1);
    let lap = documents.views(&mut fixture).lap;
    assert!(lap.contains("`lap` — The newer lap."), "the newer release's ordinary view: {lap}");

    fixture.open_presentation_gate();
    fixture.wait_for_registry_jobs();
    let lap = documents.views(&mut fixture).lap;
    assert!(lap.contains("`object` — The newer lap."), "{lap}");
    assert_eq!(host_presentations(), 2);
    fixture.shutdown();
}

/// Reloading registrations that did not change keeps their presentation.
#[test]
fn an_unchanged_reload_prepares_no_second_presentation() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let root = workspace.path();
    repository(root, &[".acme"]);
    install(root, RUN);
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(watching_params(root));
    let documents = Documents::open(&fixture, root);
    fixture.wait_for_registry_jobs();
    let presented = documents.views(&mut fixture);
    assert!(presented.lap.contains("`object`"), "{presented:#?}");
    assert_eq!(host_presentations(), 1);

    let loads = host_loads();
    let manifest = root.join("home/.acme").join(MANIFEST_NAME);
    report(&mut fixture, &documents.markdown, &[(&manifest, CHANGED)]);
    assert_eq!(host_loads(), loads + 1, "the registrations were reloaded");
    assert_eq!(host_presentations(), 1);
    assert_eq!(documents.views(&mut fixture), presented);
    fixture.shutdown();
}

/// Startup runs in two phases, and its first loads the host: a presentation
/// queued then could occupy the worker ahead of the second phase.
#[test]
fn startup_finishes_before_a_presentation_is_queued() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let root = workspace.path();
    repository(root, &[".acme"]);
    install(root, RUN);
    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize_unlisted(watching_params(root));

    let startup = fixture.startup_events_until(|event| *event == StartupEvent::PresentationJobsOutstanding(1));
    let ended = |phase| startup.contains(&StartupEvent::StartupPhaseFinished(phase));
    assert!(ended(StartupPhase::Initial) && ended(StartupPhase::Discovered), "{startup:?}");
    fixture.wait_for_event(StartupEvent::PresentationPrepared { installed: true });
    fixture.shutdown();
}

/// A document that needs a registry once a presentation is already queued
/// is prepared first.
#[test]
fn a_documents_job_runs_before_a_queued_presentation() {
    let _ = include_str!("../../../lib/tests/host_fixtures/mod.rs");
    let workspace = LspWorkspace::new();
    let root = workspace.path();
    repository(root, &[".acme"]);
    install(root, RUN);
    let mut fixture = LspFixture::start_with_registry_and_presentation_gates(&workspace);
    fixture.release_presentation();
    fixture.initialize(initialize_params(root));
    fixture.wait_for_event(StartupEvent::PresentationPrepared { installed: true });
    open(&fixture, root, "notes/one.yaml", TEAM);
    fixture.wait_for_event(StartupEvent::RegistryPreparing);
    fixture.release_registry_job();
    fixture.wait_for_registry_jobs();
    // Three jobs are queued, the first document job of which reloads the
    // registrations: both documents' and a workspace pass. The worker holds
    // each, so it cannot reach the presentation the reload queues.
    install(root, &RUN.replace("The current lap.", "The newer lap."));
    let manifest = root.join("home/.acme").join(MANIFEST_NAME);
    open(&fixture, root, "notes/two.yaml", TEAM);
    fixture.wait_for_event(StartupEvent::RegistryPreparing);
    fixture.notify(
        "workspace/didChangeWatchedFiles",
        json!({ "changes": [{ "uri": uri(&manifest), "type": CHANGED }] }),
    );
    fixture.barrier();
    fixture.release_registry_job();
    fixture.wait_for_event(StartupEvent::RegistryPreparing);
    fixture.release_registry_job();
    fixture.wait_for_queued_presentation();
    let third = open(&fixture, root, "notes/three.yaml", TEAM);
    fixture.barrier();
    fixture.open_registry_gate();

    // Published while the presentation is held, so before it ran.
    let diagnostics = fixture.wait_for_diagnostics(&third.uri);
    assert!(diagnostics.is_empty(), "{diagnostics:#?}");
    assert_eq!(host_presentations(), 1);
    fixture.open_presentation_gate();
    fixture.wait_for_registry_jobs();
    assert_eq!(host_presentations(), 2);
    fixture.shutdown();
}
