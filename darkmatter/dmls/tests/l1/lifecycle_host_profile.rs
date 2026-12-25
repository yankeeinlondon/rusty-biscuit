//! DMLS types a document's lifecycle stacks under its registered host: the
//! lifecycle artifact of the host whose trigger matches the document (here
//! the frozen Claudine artifact, in an explicitly registered format 3
//! bundle, [`crate::claudine_host`]) gives the host's events,
//! renames, per-event globals, and verbs, and the library's one scoped walk
//! (`darkmatter::lifecycle::lifecycle_call_checks`) narrows each call by the
//! `when` items around it, ending a fact at a write. A bundle whose artifact
//! is absent, stale, or refused registers no host, so the document is
//! analyzed under the `md` host's lifecycle.
//!
//! Every row runs a real stdio session with `[expressions] strict = true`,
//! where a call on a possibly-null `count` is a `dm.expression.uncertain_call`
//! warning: a guarded call is silent and a call after a write warns. Each
//! registered-host row is also compared with the library walk under the
//! profile the registration load builds from the same bundle.

use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use darkmatter::lifecycle::host_profile::HostLifecycleProfile;
use darkmatter::lifecycle::md_host;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::schemas::DarkmatterSchemas;
use serde_json::{Value, json};

use crate::claudine_host::{self, ARTIFACT, artifact_for, namespace, namespaces};
use crate::claudine_schema_discovery::{initialize_params, open, uri_of, write};
use crate::common::{LspFixture, LspWorkspace};

const CALL_CODES: [&str; 2] = ["dm.expression.uncertain_call", "dm.expression.incompatible_call"];
const STRICT: &str = "[expressions]\nstrict = true\n";

/// The registered bundle's lifecycle artifact.
#[derive(Clone, Copy, Debug)]
enum Artifact {
    /// The committed artifact, addressed to the bundle's namespaces.
    Shipped,
    /// No artifact: the member the manifest lists is missing.
    Absent,
    /// The artifact beside an edited (and re-addressed) `seq` namespace, so
    /// its catalog hash is stale.
    Stale,
    /// The artifact without its `success` event.
    LackingEvent,
    /// [`Self::Shipped`] in a format 4 manifest with [`SEQUENCE_STATES`].
    SequenceStates,
}

/// Sequence states that type one code no built-in host reports and one it
/// reports with other fields.
const SEQUENCE_STATES: &str = r#"markdown-sequence-states: {"action-keys": ["prompt"], "task-option-keys": ["when"], "errors": {"composition.list_not_runnable": {"row": {"type": "number", "optional": false}}, "sequence/not-allowed": {"row": {"type": "number", "optional": false}}}}
"#;

/// The host a row's documents are opened under.
#[derive(Clone, Copy, Debug)]
enum Host {
    /// The registered Claudine-shaped bundle with `artifact`; every document
    /// carries the trigger's marker.
    Claudine(Artifact),
    /// A repository with no registration.
    Md,
}

/// One document and what the editor must show for it.
struct Case {
    text: String,
    /// A needle on each line whose call warns.
    warns: Vec<&'static str>,
    /// Whether the library walk under the host must agree (false when the
    /// host's parser refuses the document).
    parity: bool,
    /// Whether no `dm.expression.*` diagnostic at all may appear.
    quiet: bool,
}

fn case(text: String, warns: &[&'static str]) -> Case {
    Case { text, warns: warns.to_vec(), parity: true, quiet: false }
}

const HEAD: &str = "---\n$schema:\n  count: number\n  flag: boolean\ncount: 1\nflag: true\n";

/// Guard → call → set → call in `event`, with `verb` writing the calls.
fn guard_write(event: &str, verb: &str) -> String {
    format!(
        "{HEAD}{event}:\n  - when: count\n    then:\n      - {verb}: \"{{{{ min(count, 5) }}}}\"\n      - set:\n          count: 7\n      - {verb}: \"{{{{ min(count, 6) }}}}\"\n---\nBody\n"
    )
}

fn guard_write_cases(events: &[&str], verbs: &[&str]) -> Vec<Case> {
    events
        .iter()
        .flat_map(|event| verbs.iter().map(move |verb| case(guard_write(event, verb), &["min(count, 6)"])))
        .collect()
}

/// A host-only verb whose operand holds a call: silent under the guard, and
/// warning in the unguarded control item after it.
fn operand(event: &str, verb: &str, guarded: &str, control: &str) -> Case {
    case(
        format!("{HEAD}{event}:\n  - when: count\n    then:\n      - {verb}: {guarded}\n  - {verb}: {control}\n---\nBody\n"),
        &["min(count, 6)"],
    )
}

fn operand_cases(rows_in: std::ops::Range<usize>) -> Vec<Case> {
    let rows: [(&str, &str, &str); 9] = [
        ("start", "speak", "\"{{ min(count, N) }}\""),
        ("start", "effect", "\"{{ min(count, N) }}\""),
        ("start", "notify", "\"{{ min(count, N) }}\""),
        ("failure", "retry", "{ with: { x: \"{{ min(count, N) }}\" } }"),
        ("failure", "resume", "\"{{ min(count, N) }}\""),
        ("failure", "proxy", "{ target: \"@next.md\", with: { x: \"{{ min(count, N) }}\" } }"),
        ("success", "prep", "{ target: \"@next.md\", with: { x: \"{{ min(count, N) }}\" } }"),
        ("success", "break", "{ reason: \"{{ min(count, N) }}\" }"),
        ("success", "defer", "{ delay: 1s, reason: \"{{ min(count, N) }}\" }"),
    ];
    rows[rows_in]
        .iter()
        .map(|(event, verb, template)| operand(event, verb, &template.replace('N', "5"), &template.replace('N', "6")))
        .collect()
}

macro_rules! rows {
    ($($(#[$doc:meta])* $name:ident: $host:expr => $cases:expr;)+) => {
        $(
            $(#[$doc])*
            #[test]
            fn $name() {
                check($host, $cases);
            }
        )+
    };
}

rows! {
    /// R1-F1.1: Claudine's own `start`, `success`, `blocked`, `failure`,
    /// written with `stdout`.
    claudine_events_narrow_until_a_write_with_stdout: Host::Claudine(Artifact::Shipped) =>
        guard_write_cases(&["start", "success", "blocked", "failure"], &["stdout"]);
    /// R1-F1.1, written with Claudine's `say`.
    claudine_events_narrow_until_a_write_with_say: Host::Claudine(Artifact::Shipped) =>
        guard_write_cases(&["start", "success", "blocked", "failure"], &["say"]);

    /// R1-F1.2: the shared events with Claudine's `say`.
    shared_events_with_say_narrow_until_a_write: Host::Claudine(Artifact::Shipped) =>
        guard_write_cases(&["initialize", "cancelled", "finalize"], &["say"]);
    /// R1-F1.2: Darkmatter's `composed`/`failed` spellings are not Claudine
    /// stacks. Composition refuses the document (`LifecycleRenamedEvent`)
    /// before anything runs, so no narrowing applies: the values are analyzed
    /// as plain frontmatter and both calls warn.
    renamed_events_are_not_claudine_stacks: Host::Claudine(Artifact::Shipped) => ["composed", "failed"]
        .into_iter()
        .map(|renamed| {
            Case { parity: false, ..case(guard_write(renamed, "say"), &["min(count, 5)", "min(count, 6)"]) }
        })
        .collect();

    /// Guards Claudine's schema types as expressions are typed at their own
    /// site too: a nested guard under `when: timing.document_ms` is silent,
    /// and the same guard outside it warns (`timing` is typed by
    /// Darkmatter's global catalog; a document with its own `$schema` is not
    /// typed by Claudine's trigger, so this one has none).
    schema_typed_guards_take_the_guarded_scope: Host::Claudine(Artifact::Shipped) => vec![case(
        "---\nsuccess:\n  - when: timing.document_ms\n    then:\n      - when: min(timing.document_ms, 5) > 1\n        then:\n          - stdout: \"{{ min(timing.document_ms, 6) }}\"\n  - when: min(timing.document_ms, 7) > 1\n    then:\n      - stdout: done\n---\nBody\n".to_string(),
        &["min(timing.document_ms, 7)"],
    )];

    /// A built-in host's `err` is typed by its own contracts, never by the
    /// codes its manifest's sequence states declare.
    sequence_state_codes_do_not_type_a_built_in_hosts_error: Host::Claudine(Artifact::SequenceStates) => vec![case(
        "---\nfailure:\n  - when: err.code == 'composition.list_not_runnable'\n    then:\n      - stdout: \"{{ min(err.detail.row, 4) }}\"\n  - when: err.code == 'sequence/not-allowed'\n    then:\n      - stdout: \"{{ min(err.detail.row, 5) }}\"\n---\nBody\n".to_string(),
        &["min(err.detail.row, 4)", "min(err.detail.row, 5)"],
    )];

    /// R1-F1.3: Claudine's `loop` gate, beside a valid `until`.
    loop_gate_narrows_until_a_write: Host::Claudine(Artifact::Shipped) => vec![case(
        format!("{HEAD}loop:\n  max: 3\n  until: loop.count > 2\n  gate:\n    - when: count\n      then:\n        - stdout: \"{{{{ min(count, 5) }}}}\"\n        - set:\n            count: 7\n        - stdout: \"{{{{ min(count, 6) }}}}\"\n---\nBody\n"),
        &["min(count, 6)"],
    )];

    /// R1-F1.4: the false branch of `is_null(count)` proves `count` present.
    false_branch_narrows_until_a_write: Host::Claudine(Artifact::Shipped) => vec![case(
        format!("{HEAD}success:\n  - when: is_null(count)\n    then:\n      - stdout: none\n    else:\n      - stdout: \"{{{{ min(count, 5) }}}}\"\n      - set:\n          count: 7\n      - stdout: \"{{{{ min(count, 6) }}}}\"\n---\nBody\n"),
        &["min(count, 6)"],
    )];

    /// R1-F1.5: a write inside a nested conditional ends the fact for the
    /// later call.
    nested_write_ends_the_fact: Host::Claudine(Artifact::Shipped) => vec![case(
        format!("{HEAD}success:\n  - when: count\n    then:\n      - stdout: \"{{{{ min(count, 5) }}}}\"\n      - when: flag\n        then:\n          - set:\n              count: 7\n      - stdout: \"{{{{ min(count, 6) }}}}\"\n---\nBody\n"),
        &["min(count, 6)"],
    )];

    /// R1-F1.6: without a registered host, the `md` host's five events.
    md_events_narrow_until_a_write: Host::Md =>
        guard_write_cases(&["initialize", "composed", "failed", "cancelled", "finalize"], &["stdout"]);

    /// R1-F1.7: `err` is available in Claudine's `blocked` and `failure` and
    /// in `md`'s `failed`; reading it is no expression diagnostic.
    claudine_error_events_read_err: Host::Claudine(Artifact::Shipped) => ["blocked", "failure"]
        .into_iter()
        .map(|event| Case { quiet: true, ..case(format!("---\n{event}:\n  - stdout: \"{{{{ err.message }}}}\"\n---\nBody\n"), &[]) })
        .collect();
    md_failed_reads_err: Host::Md =>
        vec![Case { quiet: true, ..case("---\nfailed:\n  - stdout: \"{{ err.message }}\"\n---\nBody\n".to_string(), &[]) }];

    /// R1-F1.8: every other host-only verb's expression operand takes the
    /// guarded scope: the communication verbs.
    host_only_communication_operands_take_the_guarded_scope: Host::Claudine(Artifact::Shipped) => operand_cases(0..3);
    /// R1-F1.8: the recovery directives.
    host_only_recovery_operands_take_the_guarded_scope: Host::Claudine(Artifact::Shipped) => operand_cases(3..6);
    /// R1-F1.8: `prep`, `break`, and `defer`.
    host_only_flow_operands_take_the_guarded_scope: Host::Claudine(Artifact::Shipped) => operand_cases(6..9);

    /// A bundle whose artifact is absent, stale, or refused registers no
    /// host: a Claudine event is plain frontmatter to the `md` host, and
    /// nothing is narrowed.
    an_absent_artifact_falls_back_and_is_reported: Host::Claudine(Artifact::Absent) =>
        vec![Case { parity: false, ..case(guard_write("success", "stdout"), &["min(count, 5)", "min(count, 6)"]) }];
    a_stale_artifact_falls_back_and_is_reported: Host::Claudine(Artifact::Stale) =>
        vec![Case { parity: false, ..case(guard_write("success", "stdout"), &["min(count, 5)", "min(count, 6)"]) }];
    an_artifact_lacking_an_event_falls_back_and_is_reported: Host::Claudine(Artifact::LackingEvent) =>
        vec![Case { parity: false, ..case(guard_write("success", "stdout"), &["min(count, 5)", "min(count, 6)"]) }];
}

/// The committed artifact with its `success` event removed.
fn lacking_success() -> String {
    let mut root: Value = serde_json::from_str(ARTIFACT).unwrap();
    let events = root["events"].as_array_mut().unwrap();
    let before = events.len();
    events.retain(|event| event["name"] != json!("success"));
    assert_eq!(events.len(), before - 1);
    serde_json::to_string_pretty(&root).unwrap()
}

/// The bundle a row registers.
fn bundle_for(artifact: Artifact) -> crate::host_fixtures::Bundle {
    let bundle = claudine_host::bundle();
    match artifact {
        Artifact::Shipped => bundle,
        Artifact::SequenceStates => bundle.with_format(4),
        Artifact::Absent => {
            let mut bundle = bundle;
            bundle.members.remove(&bundle.lifecycle.clone());
            bundle
        }
        Artifact::Stale => {
            let edited = namespace("seq").replace("The step's one-based position.", "Edited.");
            bundle.with_file("schemas/seq.yaml", &edited)
        }
        Artifact::LackingEvent => {
            bundle.with_member("schemas/globals.lifecycle.json", &artifact_for(&lacking_success(), &namespaces(&namespace("seq"))))
        }
    }
}

fn check(host: Host, cases: Vec<Case>) {
    let workspace = LspWorkspace::new();
    let root = workspace.path();
    match host {
        Host::Claudine(artifact) => {
            claudine_host::install(root, &bundle_for(artifact));
            if let Artifact::SequenceStates = artifact {
                let manifest = root.join("home/.claudine/darkmatter-host.yaml");
                let text = std::fs::read_to_string(&manifest).unwrap();
                write(&manifest, &format!("{text}{SEQUENCE_STATES}"));
            }
        }
        Host::Md => crate::registered_host_views::repository(root, &[]),
    }
    write(&root.join(".dmls.toml"), STRICT);
    let mut session = LspFixture::start(&workspace);
    session.initialize(initialize_params(root));
    let texts: Vec<String> = cases
        .iter()
        .map(|case| match host {
            Host::Claudine(_) => claudine_host::marked(&case.text),
            Host::Md => case.text.clone(),
        })
        .collect();
    let documents: Vec<PathBuf> = texts
        .iter()
        .enumerate()
        .map(|(index, text)| {
            let path = root.join(format!("doc{index}.md"));
            write(&path, text);
            path
        })
        .collect();
    for ((case, text), path) in cases.iter().zip(&texts).zip(&documents) {
        let uri = uri_of(path);
        open(&session, &uri, text);
        let diagnostics = latest_diagnostics(&mut session, &uri);
        let label = format!("{host:?}\n{text}");

        let expected: Vec<u64> = case.warns.iter().map(|needle| line_of(text, needle)).collect();
        assert_eq!(call_lines(&diagnostics), expected, "{label}\n{diagnostics:#?}");
        if case.parity {
            assert_eq!(library_lines(host, text), expected, "the library walk disagrees: {label}");
        } else if matches!(host, Host::Claudine(Artifact::Shipped)) {
            let error = darkmatter::lifecycle::parse_lifecycle_config_with(
                &frontmatter_of(text),
                Path::new("doc.md"),
                &registered_profile().parse_options(None),
            )
            .expect_err("Claudine refuses a Darkmatter spelling");
            assert!(error.to_string().contains("blocked") || error.to_string().contains("start"), "{error}");
        }
        if case.quiet {
            let expression: Vec<&Value> = diagnostics
                .iter()
                .filter(|diagnostic| diagnostic["code"].as_str().is_some_and(|code| crate::common::matches_event_prefix(code, "dm.expression.")))
                .collect();
            assert!(expression.is_empty(), "{label}\n{expression:#?}");
        }
    }
    session.shutdown();
}

/// The latest diagnostics published for `uri` once the server has handled
/// everything sent so far.
fn latest_diagnostics(session: &mut LspFixture<'_>, uri: &str) -> Vec<Value> {
    session.flush_server();
    let mut latest = session.wait_for_diagnostics_params(uri);
    while let Some(params) = session.take_buffered_diagnostics(uri) {
        latest = params;
    }
    latest["diagnostics"].as_array().cloned().unwrap_or_default()
}

fn line_of(text: &str, needle: &str) -> u64 {
    text.lines().position(|line| line.contains(needle)).unwrap_or_else(|| panic!("{needle} in {text}")) as u64
}

/// The sorted lines of every call diagnostic.
fn call_lines(diagnostics: &[Value]) -> Vec<u64> {
    let mut lines: Vec<u64> = diagnostics
        .iter()
        .filter(|diagnostic| CALL_CODES.iter().any(|code| crate::common::matches_event_code(diagnostic, code)))
        .map(|diagnostic| diagnostic["range"]["start"]["line"].as_u64().unwrap())
        .collect();
    lines.sort_unstable();
    lines
}

/// The lifecycle profile the registration load builds from the valid
/// bundle, loaded once.
fn registered_profile() -> Arc<HostLifecycleProfile> {
    static PROFILE: OnceLock<Arc<HostLifecycleProfile>> = OnceLock::new();
    Arc::clone(PROFILE.get_or_init(|| {
        let fixture = crate::host_fixtures::Fixture::new();
        fixture.install_bundle("claudine", &claudine_host::bundle());
        let loaded = fixture.load_references(&[&format!("../claudine/{}", crate::host_fixtures::MANIFEST_NAME)]);
        assert!(loaded.diagnostics.is_empty(), "{:#?}", loaded.diagnostics);
        Arc::clone(loaded.profiles[0].lifecycle())
    }))
}

fn frontmatter_of(text: &str) -> Value {
    let markdown = Markdown::from(text);
    Value::Object(markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect())
}

/// The lines of every surface the library walk finds a strict call
/// diagnostic in, under `host`'s registry and parse options.
fn library_lines(host: Host, text: &str) -> Vec<u64> {
    let markdown = Markdown::from(text);
    let frontmatter = frontmatter_of(text);
    let dir = tempfile::tempdir().unwrap();
    let schema = DarkmatterSchemas::new(biscuit_file::FileResolutionContext::new(dir.path()))
        .effective_for(&markdown)
        .expect("the schema resolves");
    let profile = matches!(host, Host::Claudine(_)).then(registered_profile);
    let (config, registry) = match &profile {
        Some(profile) => (
            darkmatter::lifecycle::parse_lifecycle_config_with(&frontmatter, Path::new("doc.md"), &profile.parse_options(None)),
            profile.registry(),
        ),
        None => (md_host::parse_lifecycle(&frontmatter, Path::new("doc.md"), None), md_host::registry()),
    };
    let config = config.expect("the host parses the document");
    let mut lines: Vec<u64> = darkmatter::lifecycle::lifecycle_call_checks(&frontmatter, &config, registry, schema.as_ref())
        .iter()
        .filter(|surface| surface.checks.iter().any(|found| !found.check.diagnostics(true).is_empty()))
        .map(|surface| line_of(text, &surface.text))
        .collect();
    lines.sort_unstable();
    lines
}

/// A `resume` long form's `delay` and `backoff` under the registered Claudine
/// host view, in a Markdown document and in a YAML sequence: completion
/// offers both keys and `backoff`'s two values, and a delay literal the
/// duration grammar refuses is flagged at its `delay` key.
mod resume_pacing {
    use serde_json::{Value, json};

    use crate::claudine_schema_discovery::{Fixture, initialize_params, open, uri_of};
    use crate::common::{LspFixture, LspWorkspace};
    use crate::union_item_editor::{Document, position, request};

    /// A Markdown document whose `failure` stack holds one `resume` with
    /// `{FIELDS}` below its message.
    const MARKDOWN: &str = "---\nagent: claude\nfailure:\n  - resume:\n      message: continue\n{FIELDS}---\n\nBody\n";
    /// The same stack in a YAML sequence.
    const SEQUENCE: &str = "kind: sequence\nsequence:\n  - name: one\n    prompt: ./task.md\nfailure:\n  - resume:\n      message: continue\n{FIELDS}";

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

        fn open(&mut self, name: &str, text: &str) -> (Document, Vec<Value>) {
            let uri = uri_of(&self.fixture.document(name, text));
            if name.ends_with(".yaml") {
                self.lsp.notify(
                    "textDocument/didOpen",
                    json!({ "textDocument": { "uri": uri, "languageId": "yaml", "version": 1, "text": text } }),
                );
            } else {
                open(&self.lsp, &uri, text);
            }
            let diagnostics = self.lsp.wait_for_diagnostics(&uri);
            (Document { uri, text: text.to_string() }, diagnostics)
        }

        /// The completion labels at the end of the first `after` in `text`.
        fn labels(&mut self, name: &str, text: &str, after: &str) -> Vec<String> {
            let (document, _) = self.open(name, text);
            let at = text.find(after).unwrap_or_else(|| panic!("`{after}` in {text:?}")) + after.len();
            let completion = request(&mut self.lsp, "textDocument/completion", &document, at);
            let items = completion.get("items").unwrap_or(&completion).as_array().cloned().unwrap_or_default();
            items.iter().filter_map(|item| item["label"].as_str().map(str::to_string)).collect()
        }
    }

    const DURATION: &str = "lifecycle/invalid-value/duration";

    /// Both document kinds, by file name and template.
    const KINDS: [(&str, &str); 2] = [("md", MARKDOWN), ("yaml", SEQUENCE)];

    fn document(template: &str, fields: &str) -> String {
        template.replace("{FIELDS}", fields)
    }

    #[test]
    fn resume_completes_delay_backoff_and_backoff_values() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let mut failures = Vec::new();
        for (extension, template) in KINDS {
            let keys = document(template, "      \n");
            let labels = session.labels(&format!("resume-keys.{extension}"), &keys, "message: continue\n      ");
            for key in ["delay", "backoff"] {
                if !labels.iter().any(|label| label == key) {
                    failures.push(format!("{extension}: `{key}` under resume: {labels:?}"));
                }
            }
            let values = document(template, "      backoff: \n");
            let labels = session.labels(&format!("resume-backoff.{extension}"), &values, "backoff: ");
            let mut offered: Vec<&str> = labels.iter().map(String::as_str).collect();
            offered.sort_unstable();
            if offered != ["exponential", "fixed"] {
                failures.push(format!("{extension}: backoff values {labels:?}"));
            }
        }
        session.lsp.shutdown();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn a_malformed_resume_delay_is_flagged_at_its_delay_key() {
        let workspace = LspWorkspace::new();
        let mut session = Session::start(&workspace);
        let mut failures = Vec::new();
        for (extension, template) in KINDS {
            let valid = document(template, "      delay: 2s\n      backoff: exponential\n");
            let (_, clean) = session.open(&format!("resume-valid.{extension}"), &valid);
            if !duration_ranges(&clean).is_empty() {
                failures.push(format!("{extension}: a valid delay is flagged: {clean:#?}"));
            }
            let malformed = document(template, "      delay: \"2 mins\"\n");
            let (_, diagnostics) = session.open(&format!("resume-malformed.{extension}"), &malformed);
            let at = malformed.find("delay:").unwrap();
            let expected = (position(&malformed, at), position(&malformed, at + "delay".len()));
            if duration_ranges(&diagnostics) != [expected] {
                failures.push(format!("{extension}: expected one duration diagnostic at `delay`: {diagnostics:#?}"));
                continue;
            }
            let found = diagnostics.iter().find(|diagnostic| diagnostic["data"]["user_event"]["code"] == DURATION).unwrap();
            let detail = &found["data"]["user_event"]["detail"];
            let facts = [&detail["reason"], &detail["property"], &detail["event"], &detail["duration_fault"], &detail["unit"]];
            if facts != [&json!("malformed"), &json!("failure[0].resume.delay"), &json!("failure"), &json!("unknown_unit"), &json!("mins")] {
                failures.push(format!("{extension}: duration facts {detail:#}"));
            }
            crate::common::assert_claimed("darkmatter.lifecycle_error", found);
        }
        session.lsp.shutdown();
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    /// The ranges of every `lifecycle/invalid-value/duration` diagnostic.
    fn duration_ranges(diagnostics: &[Value]) -> Vec<(Value, Value)> {
        diagnostics
            .iter()
            .filter(|diagnostic| diagnostic["data"]["user_event"]["code"] == DURATION)
            .map(|diagnostic| (diagnostic["range"]["start"].clone(), diagnostic["range"]["end"].clone()))
            .collect()
    }
}
