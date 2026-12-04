//! Spec acceptance criterion 7: the language server is **passive**.
//!
//! Driving every read-side request across a document dense with `::shell`,
//! `$(...)`, `predict_conflicts(...)`, and remote-URL constructs must analyze
//! them (a dangerous command is diagnosed) while running **nothing**: no child
//! process is spawned (a sentinel a shell directive would create never appears),
//! no Git merge is simulated, and no network fetch is made (the remote
//! constructs resolve instantly, never hanging on I/O).
//!
//! In-memory session (no real terminal or network resource), so it runs in the
//! standard `just test` gate with no terminal harness.

use crate::common;

use common::{LspFixture, LspWorkspace};
use serde_json::{Value, json};

/// Initialize params for the passive-analysis session: no `clientInfo`, no
/// workspace configuration, and line-only folding.
fn passive_initialize_params(root: &std::path::Path) -> Value {
    let root_uri = url::Url::from_directory_path(root).unwrap();
    json!({
        "processId": null,
        "capabilities": {
            "general": { "positionEncodings": ["utf-8", "utf-16"] },
            "textDocument": { "foldingRange": { "lineFoldingOnly": true } }
        },
        "workspaceFolders": [ { "uri": root_uri.as_str(), "name": "scratch" } ]
    })
}

#[test]
fn dsl_requests_spawn_no_processes_and_open_no_sockets() {
    #[cfg(feature = "effects-instrumentation")]
    let before = (
        darkmatter::effects::engine_build_count(),
        darkmatter::effects::network_attempt_count(),
    );

    let workspace = LspWorkspace::new();
    // A sentinel a shell directive *would* create if DMLS ever executed it. Its
    // continued absence after every request is the "no child process" proof.
    let sentinel = workspace.path().join("SENTINEL_SHOULD_NOT_EXIST");
    let sentinel_display = sentinel.to_string_lossy().replace('\\', "/");

    // Frontmatter `$()` + inline `$schema` Expression/meta-schema-typed values + body
    // `::shell` (dangerous + sentinel), a Git conflict prediction, a remote
    // `::url`, and a remote image link — every construct that could touch a
    // process, repository, or socket if the analyzer were not passive. The
    // Expression values exercise frontmatter completion/hover/diagnostics,
    // while the semantic schema values carry nonexistent imports and a remote
    // declaration. All parse, diagnose, or complete without resolving.
    let text = format!(
        "---\ntitle: Passive\ncommand: $(echo pwned)\n$schema:\n  when: expression\n  conflicts: expression\n  definition: type-definition\n  declaration: schema\ndefinition: 'Imported@./missing-types.yaml'\ndeclaration: https://example.com/schema.yaml\nwhen: length(title)\nconflicts: predict_conflicts(\"feature/example\")\n---\n\n\
         # Heading\n\n\
         ::shell rm -rf /tmp/dmls-should-not-run\n\n\
         ::shell touch {sentinel_display}\n\n\
         ::url https://example.com/remote.md\n\n\
         ::file ./missing.md\n\n\
         Conflicts: {{{{ predict_conflicts(\"feature/example\") }}}}\n\n\
         See {{{{ title }}}} and remote ![img](https://example.com/x.png).\n"
    );

    let doc_path = workspace.path().join("doc.md");
    std::fs::write(&doc_path, &text).unwrap();
    let doc_uri = url::Url::from_file_path(&doc_path).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(passive_initialize_params(workspace.path()));
    fixture.notify(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": doc_uri.as_str(),
                "languageId": "markdown",
                "version": 1,
                "text": text
            }
        }),
    );

    // Diagnostics analyze the dangerous command without running it.
    let diagnostics = fixture.wait_for_diagnostics(doc_uri.as_str());
    let has_security = diagnostics
        .iter()
        .any(|diagnostic| crate::common::matches_event_code(diagnostic, "shell/not-approved/rejected"));
    assert!(
        has_security,
        "the dangerous ::shell must be diagnosed: {diagnostics:?}"
    );

    // Drive every read-side request across the shell/remote spans and the
    // Expression-typed frontmatter values. Each must return promptly (no Git or
    // network hang) and never execute anything. `(11, 15)` lands inside the Git
    // function and `(24, 18)` lands inside the body invocation.
    let positions = [
        (16u32, 8u32),
        (18, 8),
        (20, 8),
        (22, 8),
        (24, 18),
        (26, 8),
        (2, 12),
        (8, 18),
        (9, 18),
        (10, 8),
        (11, 15),
    ];
    for (line, character) in positions {
        for method in [
            "textDocument/hover",
            "textDocument/definition",
            "textDocument/references",
            "textDocument/completion",
        ] {
            let mut params = json!({
                "textDocument": { "uri": doc_uri.as_str() },
                "position": { "line": line, "character": character }
            });
            if method == "textDocument/references" {
                params["context"] = json!({ "includeDeclaration": true });
            }
            let response = fixture.request(method, params);
            assert!(
                response.error.is_none(),
                "{method} errored: {:?}",
                response.error
            );
        }
    }
    let folding = fixture.request(
        "textDocument/foldingRange",
        json!({ "textDocument": { "uri": doc_uri.as_str() } }),
    );
    assert!(folding.error.is_none());
    let links = fixture.request(
        "textDocument/documentLink",
        json!({ "textDocument": { "uri": doc_uri.as_str() } }),
    );
    assert!(links.error.is_none());

    // Semantic tokens tokenize the `{{ }}`, `::shell`, `::url`, and image spans
    // without executing or fetching anything (spec criterion 8).
    let full = fixture.request(
        "textDocument/semanticTokens/full",
        json!({ "textDocument": { "uri": doc_uri.as_str() } }),
    );
    assert!(
        full.error.is_none(),
        "semanticTokens/full errored: {:?}",
        full.error
    );
    let range = fixture.request(
        "textDocument/semanticTokens/range",
        json!({
            "textDocument": { "uri": doc_uri.as_str() },
            "range": {
                "start": { "line": 0, "character": 0 },
                "end": { "line": 28, "character": 0 }
            }
        }),
    );
    assert!(
        range.error.is_none(),
        "semanticTokens/range errored: {:?}",
        range.error
    );

    // The standalone content-activation path must be equally passive. Neither
    // the named import nor the example reference is opened on a keystroke.
    let standalone = "$schema:\n  payload: 'Imported@./missing-types.yaml'\n  sample: 'string(example(./missing-example.md))'\n";
    let standalone_path = workspace.path().join("standalone.yaml");
    std::fs::write(&standalone_path, standalone).unwrap();
    let standalone_uri = url::Url::from_file_path(&standalone_path).unwrap();
    fixture.notify(
        "textDocument/didOpen",
        json!({
            "textDocument": {
                "uri": standalone_uri.as_str(),
                "languageId": "yaml",
                "version": 1,
                "text": standalone
            }
        }),
    );
    let _ = fixture.wait_for_diagnostics(standalone_uri.as_str());
    for method in ["textDocument/hover", "textDocument/completion"] {
        let response = fixture.request(
            method,
            json!({
                "textDocument": { "uri": standalone_uri.as_str() },
                "position": { "line": 1, "character": 16 }
            }),
        );
        assert!(
            response.error.is_none(),
            "{method} errored: {:?}",
            response.error
        );
    }

    fixture.shutdown();

    // The marquee guarantee: no shell directive ran, so the sentinel was never
    // created. (A regression that executed directives would materialize it.)
    assert!(
        !sentinel.exists(),
        "a shell directive was executed — the language server is not passive"
    );

    #[cfg(feature = "effects-instrumentation")]
    assert_eq!(
        (
            darkmatter::effects::engine_build_count(),
            darkmatter::effects::network_attempt_count(),
        ),
        before,
        "passive LSP requests must build no effect engine and attempt no network access",
    );
}

/// Expression validation is passive (spec R7, DMLS Level 1): reporting an
/// undeclared property and an unknown function — in a frontmatter
/// `expression`, a lifecycle stack, and the body — runs no lifecycle action
/// (an `edit` neither launches an editor nor creates its target),
/// no frontmatter `$()` or `::shell`, writes no file, and reads no lazy
/// `current.*` value (DMLS never opens an evaluation
/// session; `undeclared_property.rs` scans the source for that).
#[test]
fn expression_validation_runs_no_actions_shells_file_effects_or_lazy_providers() {
    #[cfg(feature = "effects-instrumentation")]
    let before = (
        darkmatter::effects::engine_build_count(),
        darkmatter::effects::network_attempt_count(),
    );

    let workspace = LspWorkspace::new();
    let spelled = |name: &str| workspace.path().join(name).to_string_lossy().replace('\\', "/");
    let (frontmatter_shell, action_shell, body_shell) =
        (spelled("FRONTMATTER_SHELL_RAN"), spelled("ACTION_SHELL_RAN"), spelled("BODY_SHELL_RAN"));
    let text = format!(
        "---\n\
         $schema:\n  gate: expression\n\
         title: Passive validation\n\
         gate: current.branch == 'main' && missing_gate_fn(title)\n\
         note: $(touch {frontmatter_shell})\n\
         start:\n  - when: err\n    then:\n      - shell: touch {action_shell}\n      - set_frontmatter:\n          touched: true\n\
         finalize:\n  say: \"{{{{ current.os }}}}\"\n\
         composed:\n  - edit:\n      file: new/spec.md\n      create_new: true\n\
         ---\n\n\
         {{{{ current.branch }}}} {{{{ undeclared_prop }}}} {{{{ no_such_fn(title) }}}}\n\n\
         ::shell touch {body_shell}\n"
    );
    let doc_path = workspace.path().join("lifecycle.md");
    std::fs::write(&doc_path, &text).unwrap();
    let listing = |dir: &std::path::Path| {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    };
    let files_before = listing(workspace.path());
    let doc_uri = url::Url::from_file_path(&doc_path).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(passive_initialize_params(workspace.path()));
    fixture.notify(
        "textDocument/didOpen",
        json!({
            "textDocument": { "uri": doc_uri.as_str(), "languageId": "markdown", "version": 1, "text": text }
        }),
    );
    let diagnostics = fixture.wait_for_diagnostics(doc_uri.as_str());
    let reported = |code: &str| -> Vec<String> {
        diagnostics
            .iter()
            .filter(|diagnostic| crate::common::matches_event_code(diagnostic, code))
            .map(|diagnostic| diagnostic["message"].as_str().unwrap().to_string())
            .collect()
    };
    // Validation ran: both classifications reached the editor.
    assert!(
        reported("dm.expression.undeclared_property").iter().any(|message| message.starts_with("`undeclared_prop`")),
        "{diagnostics:#?}"
    );
    let unknown = reported("expression/unknown");
    for name in ["missing_gate_fn", "no_such_fn"] {
        assert!(unknown.iter().any(|message| message.starts_with(&format!("`{name}`"))), "{name}: {diagnostics:#?}");
    }
    // Hover on each lazy read evaluates nothing either.
    for (line, character) in [(4u32, 8u32), (13, 14), (16, 12), (20, 6)] {
        let response = fixture.request(
            "textDocument/hover",
            json!({ "textDocument": { "uri": doc_uri.as_str() }, "position": { "line": line, "character": character } }),
        );
        assert!(response.error.is_none(), "{:?}", response.error);
    }
    fixture.shutdown();

    for sentinel in [&frontmatter_shell, &action_shell, &body_shell] {
        assert!(!std::path::Path::new(sentinel).exists(), "{sentinel} was created: a shell ran");
    }
    assert_eq!(std::fs::read_to_string(&doc_path).unwrap(), text, "a lifecycle action wrote the document");
    assert_eq!(listing(workspace.path()), files_before, "validation created or removed files");

    #[cfg(feature = "effects-instrumentation")]
    assert_eq!(
        (
            darkmatter::effects::engine_build_count(),
            darkmatter::effects::network_attempt_count(),
        ),
        before,
        "passive validation must build no effect engine and attempt no network access",
    );
}

/// Completion and hover over the `fm` root, its members, the reserved `env`
/// and lazy `current` roots, and the released `doc`/`hook` names consult only
/// descriptors and the parsed document: no frontmatter `$()` runs and no
/// effect engine or network access is built. DMLS opens no evaluation session
/// (`undeclared_property.rs` scans the source for that), so `current.*` and
/// the process environment are never observed.
#[test]
fn fm_root_completion_and_hover_observe_nothing() {
    #[cfg(feature = "effects-instrumentation")]
    let before = (
        darkmatter::effects::engine_build_count(),
        darkmatter::effects::network_attempt_count(),
    );

    let workspace = LspWorkspace::new();
    let sentinel = workspace.path().join("FM_SHELL_RAN").to_string_lossy().replace('\\', "/");
    let text = format!(
        "---\ntitle: Passive\ndoc: {{ title: userland }}\nhook: $(touch {sentinel})\n---\n\n\
         A: {{{{ fm }}}} {{{{ fm.title }}}} {{{{ fm. }}}}\n\
         B: {{{{ doc.title }}}} {{{{ hook }}}} {{{{ current.branch }}}} {{{{ env.HOME }}}}\n"
    );
    let doc_path = workspace.path().join("fm.md");
    std::fs::write(&doc_path, &text).unwrap();
    let doc_uri = url::Url::from_file_path(&doc_path).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(passive_initialize_params(workspace.path()));
    fixture.notify(
        "textDocument/didOpen",
        json!({
            "textDocument": { "uri": doc_uri.as_str(), "languageId": "markdown", "version": 1, "text": text }
        }),
    );
    let _ = fixture.wait_for_diagnostics(doc_uri.as_str());
    let positions: Vec<(u32, u32)> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| line.starts_with("A:") || line.starts_with("B:"))
        .flat_map(|(line, content)| {
            content.match_indices("{{ ").map(move |(start, _)| (line as u32, (start + 4) as u32)).collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(positions.len(), 7, "{positions:?}");
    for (line, character) in positions {
        for method in ["textDocument/hover", "textDocument/completion"] {
            let response = fixture.request(
                method,
                json!({ "textDocument": { "uri": doc_uri.as_str() }, "position": { "line": line, "character": character } }),
            );
            assert!(response.error.is_none(), "{method} errored: {:?}", response.error);
        }
    }
    fixture.shutdown();

    assert!(!std::path::Path::new(&sentinel).exists(), "a frontmatter shell ran");
    #[cfg(feature = "effects-instrumentation")]
    assert_eq!(
        (
            darkmatter::effects::engine_build_count(),
            darkmatter::effects::network_attempt_count(),
        ),
        before,
        "fm completion and hover must build no effect engine and attempt no network access",
    );
}

/// Spec acceptance criterion 12, the DMLS part: lifecycle stacks that would
/// create files, run a shell, write frontmatter, and speak if they ran are
/// analyzed by hover, completion, diagnostics, and document symbols without
/// running any of it. No sentinel appears, no effect engine or network
/// access is built, and the document's bytes are unchanged.
#[test]
fn lifecycle_stacks_are_analyzed_and_never_run() {
    #[cfg(feature = "effects-instrumentation")]
    let before = (
        darkmatter::effects::engine_build_count(),
        darkmatter::effects::network_attempt_count(),
    );

    let workspace = LspWorkspace::new();
    let spelled = |name: &str| workspace.path().join(name).to_string_lossy().replace('\\', "/");
    let (ensured, touched) = (spelled("ENSURED_BY_INITIALIZE"), spelled("TOUCHED_BY_COMPOSED"));
    let text = format!(
        "---\n\
         title: Stacks\n\
         initialize:\n  - ensure_file: {ensured}\n\
         composed:\n  - shell: \"touch {touched}\"\n  - stdout: hi\n  - when: err\n    then:\n      - info: \"{{{{ err.message }}}}\"\n\
         finalize:\n  - set:\n      x: 1\n\
         failed:\n  - say: hi\n  - info: \"{{{{ err.message }}}} {{{{ timing.document_ms }}}}\"\n\
         ---\n\n\
         # Stacks\n\n{{{{ title }}}}\n"
    );
    let doc_path = workspace.path().join("stacks.md");
    std::fs::write(&doc_path, &text).unwrap();
    let doc_uri = url::Url::from_file_path(&doc_path).unwrap();

    let mut fixture = LspFixture::start(&workspace);
    fixture.initialize(passive_initialize_params(workspace.path()));
    fixture.notify(
        "textDocument/didOpen",
        json!({
            "textDocument": { "uri": doc_uri.as_str(), "languageId": "markdown", "version": 1, "text": text }
        }),
    );
    let diagnostics = fixture.wait_for_diagnostics(doc_uri.as_str());
    // Analysis ran: the `composed` guard's `err` read is diagnosed.
    assert!(
        diagnostics.iter().any(|diagnostic| crate::common::matches_event_code(diagnostic, "expression/not-allowed")),
        "{diagnostics:#?}"
    );

    let mut positions = Vec::new();
    for needle in ["ensure_file", "touch", "stdout", "when: err", "{{ err.message", "x: 1", "say: hi", "{{ timing.doc"] {
        let mut start = 0;
        while let Some(found) = text[start..].find(needle) {
            let offset = start + found + needle.len();
            let line_start = text[..offset].rfind('\n').map_or(0, |index| index + 1);
            positions.push((text[..offset].matches('\n').count() as u32, (offset - line_start) as u32));
            start = offset;
        }
    }
    assert!(positions.len() >= 9, "{positions:?}");
    for (line, character) in positions {
        for method in ["textDocument/hover", "textDocument/completion"] {
            let response = fixture.request(
                method,
                json!({ "textDocument": { "uri": doc_uri.as_str() }, "position": { "line": line, "character": character } }),
            );
            assert!(response.error.is_none(), "{method} errored: {:?}", response.error);
        }
    }
    let symbols =
        fixture.request("textDocument/documentSymbol", json!({ "textDocument": { "uri": doc_uri.as_str() } }));
    assert!(symbols.error.is_none(), "{:?}", symbols.error);
    fixture.shutdown();

    for sentinel in [&ensured, &touched] {
        assert!(!std::path::Path::new(sentinel).exists(), "{sentinel} was created: a lifecycle action ran");
    }
    assert_eq!(std::fs::read(&doc_path).unwrap(), text.as_bytes(), "a lifecycle action wrote the document");

    #[cfg(feature = "effects-instrumentation")]
    assert_eq!(
        (
            darkmatter::effects::engine_build_count(),
            darkmatter::effects::network_attempt_count(),
        ),
        before,
        "editor requests over lifecycle stacks must build no effect engine and attempt no network access",
    );
}

/// A `$schema` holding a `{{ load_data(…) }}` slot is resolved only on the
/// slot worker: neither before the worker runs (the job is held) nor after
/// its snapshot is installed does any request evaluate a slot.
#[test]
fn schema_slot_requests_evaluate_no_slot_before_or_after_the_worker_resolves_it() {
    use darkmatter::work_counters::{Work, snapshot};
    let workspace = LspWorkspace::new();
    let root = biscuit_file::canonicalize_simplified(workspace.path()).unwrap();
    std::fs::write(root.join("os.yaml"), "- Linux\n").unwrap();
    // The user's `permissions.file-read` admits the data file beside the
    // document.
    let config = root.join("home/.darkmatter.yaml");
    std::fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::fs::write(&config, "permissions:\n    file-read:\n        - ./os.yaml\n").unwrap();
    let text = "---\n$schema:\n  os: enum({{ load_data(\"./os.yaml\", \"string[]\") }})\nos: Linux\n---\n\nBody {{ os }}\n";
    let doc = root.join("doc.md");
    std::fs::write(&doc, text).unwrap();
    let doc_uri = url::Url::from_file_path(&doc).unwrap();
    let snapshot_request = darkmatter::markdown::compose::RequestSnapshot::new(&root).with_home(Some(root.join("home")));
    let mut fixture = LspFixture::start_with_slot_gate(&workspace, snapshot_request);
    fixture.initialize(passive_initialize_params(&root));
    let evaluated = || snapshot().get(Work::SlotResolution);
    let before = evaluated();
    fixture.notify(
        "textDocument/didOpen",
        json!({ "textDocument": { "uri": doc_uri.as_str(), "languageId": "markdown", "version": 1, "text": text } }),
    );
    fixture.wait_for_event(dmls::StartupEvent::SlotPreparing);

    let drive = |fixture: &mut LspFixture| {
        for (line, character) in [(2u32, 12u32), (3, 5), (6, 8)] {
            for method in ["textDocument/hover", "textDocument/completion", "textDocument/definition"] {
                let response = fixture.request(
                    method,
                    json!({ "textDocument": { "uri": doc_uri.as_str() }, "position": { "line": line, "character": character } }),
                );
                assert!(response.error.is_none(), "{method} errored: {:?}", response.error);
            }
        }
        let tokens = fixture.request("textDocument/semanticTokens/full", json!({ "textDocument": { "uri": doc_uri.as_str() } }));
        assert!(tokens.error.is_none());
    };
    drive(&mut fixture);
    assert_eq!(evaluated(), before, "no request evaluates a slot while the worker is held");

    fixture.release_slot_job();
    assert!(fixture.wait_for_slot_prepared());
    let resolved = evaluated();
    assert!(resolved > before, "control: the worker evaluated the slot");
    drive(&mut fixture);
    fixture.flush_server();
    let diagnostics = fixture.wait_for_diagnostics(doc_uri.as_str());
    assert!(
        diagnostics.iter().all(|diagnostic| !crate::common::matches_event_prefix(diagnostic["code"].as_str().unwrap_or(""), "dm.schema.slot_")),
        "{diagnostics:#?}"
    );
    assert_eq!(evaluated(), resolved, "requests serve the installed snapshot without evaluating");
}
