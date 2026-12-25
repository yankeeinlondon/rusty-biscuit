//! Phase 5 — recursive task graph and static preflight.
//!
//! Grammar matrices use the public preflight seam against files on disk.
//! Retained approval and runner fixtures construct legacy inert task models so
//! their contracts remain covered while authored stack grammar is removed.
//! References still resolve from their authoring directory, and cycle
//! detection compares canonical paths.

use std::fs;
use std::path::Path;

use serde_json::{Value, json};
use tempfile::TempDir;

use super::*;
use super::runtime_fixture::{load_sequence_fixture, write_sequence_fixture};
use crate::composition::error::CompositionError;
use crate::composition::sequence::resolve_sequence_plan;

// -- fixtures --------------------------------------------------------------

/// Write a Markdown source with the given frontmatter pairs and body.
///
/// Values are emitted as JSON, which is YAML flow syntax — the fixtures stay
/// readable without pulling a YAML serializer into the library's dev-deps.
fn write_legacy_source(dir: &Path, name: &str, frontmatter: &[(&str, Value)], body: &str) -> String {
    let frontmatter: Vec<_> = frontmatter.iter().map(|(key, value)| {
        let mut value = value.clone(); name_fixture_legs(&mut value); (*key, value)
    }).collect();
    write_source(dir, name, &frontmatter, body)
}

fn write_legacy_sequence(dir: &Path, name: &str, frontmatter: &[(&str, Value)]) -> String {
    let frontmatter: Vec<_> = frontmatter.iter().map(|(key, value)| {
        let mut value = value.clone(); name_fixture_legs(&mut value); (*key, value)
    }).collect();
    write_parser_sequence(dir, name, &frontmatter)
}

/// An unkinded YAML program reaches the graph's task parser even where a
/// formal sequence's schema would report a shape error first.
fn write_parser_sequence(dir: &Path, name: &str, values: &[(&str, Value)]) -> String {
    let body = values.iter().map(|(key, value)| (key.to_string(), value.clone())).collect();
    write_yaml(dir, name, &Value::Object(body));
    dir.join(name).display().to_string()
}

fn write_source(dir: &Path, name: &str, frontmatter: &[(&str, Value)], body: &str) -> String {
    let mut text = String::from("---\n");
    for (key, value) in frontmatter {
        text.push_str(&format!("{key}: {}\n", serde_json::to_string(value).unwrap()));
    }
    text.push_str("---\n\n");
    text.push_str(body);
    let path = dir.join(name);
    fs::write(&path, &text).unwrap();
    path.display().to_string()
}

fn write_legacy_yaml(dir: &Path, name: &str, value: &Value) {
    let mut value = value.clone(); name_fixture_legs(&mut value);
    write_yaml(dir, name, &value);
}

// Existing preflight fixtures exercise loading and approval, with authored leg
// names supplied here so those tests do not duplicate the name-validation matrix.
fn name_fixture_legs(value: &mut Value) {
    match value {
        Value::Object(map) => {
            if let Some(Value::Array(tasks)) = map.get_mut("tasks") {
                for (index, task) in tasks.iter_mut().enumerate() {
                    if let Some(task) = task.as_object_mut() { task.entry("name").or_insert(json!(format!("leg-{index}"))); }
                }
            }
            for value in map.values_mut() { name_fixture_legs(value); }
        }
        Value::Array(items) => for value in items { name_fixture_legs(value); },
        _ => {}
    }
}

fn write_yaml(dir: &Path, name: &str, value: &Value) {
    fs::write(
        dir.join(name),
        serde_json::to_string_pretty(value).unwrap(),
    )
    .unwrap();
}

/// Resolve an executable sequence and build its preflight graph.
fn legacy_graph_for(path: &str) -> Result<PreflightGraph, CompositionError> {
    let source = load_sequence_fixture(path)?;
    let fixture = super::runtime_fixture::RuntimeFixture::new(&source, source.resolved_path.parent().unwrap());
    let resolution = crate::test_support::context_for(&source.resolved_path);
    let plan = resolve_sequence_plan(&fixture.source, &resolution)?.expect("fixture declares a sequence");
    let context = darkmatter::markdown::compose::ComposeContext::capture_for_content(source.resolved_path.parent().unwrap(), "");
    fixture.build(&plan, context, &resolution)
}

fn graph_for(path: &str) -> Result<PreflightGraph, CompositionError> {
    let source = load_sequence_fixture(path)?;
    let resolution = crate::test_support::context_for(&source.resolved_path);
    let plan = resolve_sequence_plan(&source, &resolution)?.expect("fixture declares a sequence");
    build_preflight_graph(&plan, &source, &resolution)
}

fn err_for(path: &str) -> CompositionError {
    graph_for(path).expect_err("expected public preflight to reject this fixture")
}

fn legacy_err_for(path: &str) -> CompositionError {
    legacy_graph_for(path).expect_err("expected preflight to reject this fixture")
}

// -- transitive loading and origin-relative resolution ---------------------

mod loading {
    use super::*;

    fn init_git_repo(path: &Path) {
        let status = std::process::Command::new("git")
            .args(["init", "--quiet"])
            .current_dir(path)
            .status()
            .expect("git must be available for repository-context tests");
        assert!(status.success(), "git init failed for {}", path.display());
    }

    #[test]
    fn cross_repo_task_nested_reference_uses_its_own_repository_context() {
        let fixture = TempDir::new().unwrap();
        let launch_repo = fixture.path().join("launch");
        let task_repo = fixture.path().join("tasks");
        let nested = task_repo.join("nested");
        fs::create_dir_all(&launch_repo).unwrap();
        fs::create_dir_all(&nested).unwrap();
        init_git_repo(&launch_repo);
        init_git_repo(&task_repo);

        write_legacy_source(&task_repo, "repo-prompt.md", &[], "Repository prompt.\n");
        write_legacy_yaml(
            &nested,
            "task.yaml",
            &json!({ "kind": "task", "prompt": "repo-prompt.md" }),
        );
        let task_ref = nested.join("task.yaml").display().to_string();
        let source_path = write_legacy_sequence(
            &launch_repo,
            "sequence.yaml",
            &[("sequence", json!([{ "name": "external", "task": task_ref }]))],
        );
        let source = load_sequence_fixture(&source_path).unwrap();
        let plan = resolve_sequence_plan(&source, &crate::test_support::context_for(&source.resolved_path))
            .unwrap()
            .expect("fixture declares a sequence");
        let invocation = crate::invocation_context::InvocationContext::capture_at(&crate::test_support::snapshot(), &launch_repo).unwrap();
        let source_context = invocation.derive_source(&source.resolved_path).unwrap();
        let requirements =
            darkmatter::markdown::compose::ContextRequirements::for_document(&source.markdown);
        let evidence = invocation.runtime_evidence(
            &crate::invocation_context::RunEvidence::default(),
            &source_context,
            &requirements,
        );
        let context = darkmatter::markdown::compose::ComposeContext::capture_with_evidence(
            source_context.base_dir(),
            &requirements,
            &evidence,
        );

        let graph = build_preflight_graph_with_invocation(
            &plan,
            &source,
            context,
            &invocation,
            &source_context,
            None,
        )
        .unwrap();

        assert_eq!(graph.prompt_documents.len(), 1);
        assert_eq!(
            graph.prompt_documents[0].path,
            dunce::canonicalize(task_repo.join("repo-prompt.md")).unwrap(),
            "the nested bare reference must search the task document's repository root",
        );
        assert_eq!(invocation.work_snapshot().topology_probes, 2);
    }

    #[test]
    #[serial_test::serial(file_resolution_snapshot)]
    fn nested_references_reuse_all_request_resolution_inputs() {
        let request = TempDir::new().unwrap();
        let request_root = dunce::canonicalize(request.path()).unwrap();
        let source_dir = request_root.join("sequences");
        let home = request_root.join("home");
        let env_root = request_root.join("env");
        let magic = request_root.join("magic");
        let package = request_root.join("package");
        for dir in [&source_dir, &home, &env_root, &magic, &package] {
            fs::create_dir_all(dir).unwrap();
        }

        write_legacy_source(&home, "home.md", &[], "home\n");
        write_legacy_yaml(
            &home,
            "home-task.yaml",
            &json!({ "kind": "task", "prompt": "./home.md" }),
        );
        write_legacy_source(&env_root, "env.md", &[], "env\n");
        write_legacy_yaml(
            &env_root,
            "env-task.yaml",
            &json!({ "kind": "task", "prompt": "./env.md" }),
        );
        write_legacy_source(&package, "package.md", &[], "package\n");
        write_legacy_yaml(
            &package,
            "package-task.yaml",
            &json!({ "kind": "task", "prompt": "./package.md" }),
        );

        let nested = magic.join("nested");
        fs::create_dir_all(&nested).unwrap();
        write_legacy_source(&nested, "magic.md", &[], "magic\n");
        write_legacy_yaml(
            &nested,
            "magic-task.yaml",
            &json!({ "kind": "task", "prompt": "./magic.md" }),
        );
        write_legacy_yaml(
            &magic,
            "group.yaml",
            &json!({
                "kind": "group",
                "tasks": [
                    { "task": "nested/magic-task.yaml" },
                    { "task": "^package-task.yaml" },
                ],
            }),
        );

        let source = write_legacy_sequence(
            &source_dir,
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    { "name": "home", "task": "~/home-task.yaml" },
                    { "name": "env", "task": "{{CLAUDINE_SEQUENCE_SNAPSHOT_ROOT}}/env-task.yaml" },
                    { "name": "magic-and-package", "group": "@group.yaml" },
                ]),
            )],
        );
        let resolved = load_sequence_fixture(&source).unwrap();
        let plan = resolve_sequence_plan(&resolved, &crate::test_support::context_for(&resolved.resolved_path))
            .unwrap()
            .expect("fixture declares a sequence");
        let snapshot = biscuit_file::FileResolutionContext::from_snapshot(
            &request_root,
            Some(home),
            std::collections::HashMap::from([(
                "CLAUDINE_SEQUENCE_SNAPSHOT_ROOT".to_string(),
                env_root.display().to_string(),
            )]),
        )
        .with_repository_root(request_root)
        .with_package_area(package)
        .add_magic_path(magic, biscuit_file::PathPosition::Start);

        let ambient = TempDir::new().unwrap();
        let _home = test_toolkit::EnvGuard::set_safe("HOME", ambient.path());
        let _env = test_toolkit::EnvGuard::set_safe(
            "CLAUDINE_SEQUENCE_SNAPSHOT_ROOT",
            ambient.path(),
        );
        let graph = build_preflight_graph_with_context(
            &plan,
            &resolved,
            darkmatter::markdown::compose::ComposeContext::capture_for_dir(&source_dir),
            &snapshot,
        )
        .unwrap();

        let mut prompts: Vec<_> = graph
            .prompt_documents
            .iter()
            .map(|document| document.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        prompts.sort();
        assert_eq!(prompts, ["env.md", "home.md", "magic.md", "package.md"]);

        let PreflightAction::Group(group) = &graph.steps[2].task.as_ref().unwrap().action else {
            panic!("the magic reference must load the external group");
        };
        assert_eq!(group.tasks.len(), 2);
        assert!(
            graph
                .prompt_documents
                .iter()
                .any(|document| document.path == dunce::canonicalize(nested.join("magic.md")).unwrap()),
            "the nested task's prompt must resolve from the external group/task authoring base",
        );
    }

    /// A `task:` file, a `group:` file, and every `prompt:` under them are all
    /// loaded transitively — one preflight walk sees work three hops down.
    #[test]
    fn loads_tasks_groups_and_prompts_transitively() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();

        write_legacy_source(root, "leaf.md", &[("title", json!("Leaf"))], "Do the thing.\n");
        write_legacy_source(root, "review.md", &[("title", json!("Review"))], "Review.\n");
        write_legacy_yaml(
            root,
            "outer.yaml",
            &json!({ "kind": "task", "prompt": "leaf.md" }),
        );
        write_legacy_yaml(
            root,
            "group.yaml",
            &json!({
                "kind": "group",
                "name": "bundle",
                "tasks": [ { "task": "outer.yaml" }, { "prompt": "review.md" } ],
            }),
        );
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[("sequence", json!([{ "name": "one", "group": "group.yaml" }]))],
        );

        let graph = legacy_graph_for(&source).unwrap();
        let mut names: Vec<String> = graph
            .prompt_documents
            .iter()
            .map(|d| d.path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        names.sort();
        assert_eq!(
            names,
            vec!["leaf.md".to_string(), "review.md".to_string()],
            "both prompts under the group must be discovered transitively",
        );

        let PreflightAction::Group(group) = &graph.steps[0].task.as_ref().unwrap().action else {
            panic!("step 1 must expand to a group");
        };
        assert_eq!(group.name, "bundle");
        assert_eq!(group.tasks.len(), 2);
        assert_eq!(
            group.execution,
            GroupExecution::Serial,
            "serial is the default"
        );
    }

    /// A reference inside a referenced document resolves from *that* document's
    /// directory, not the sequence source's and not the process CWD.
    #[test]
    fn nested_references_resolve_from_their_authoring_directory() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let nested = root.join("nested");
        fs::create_dir(&nested).unwrap();

        // Two prompts named `target.md`: one beside the sequence, one beside the
        // task file. The task file must reach its own sibling.
        write_legacy_source(root, "target.md", &[("title", json!("Wrong"))], "wrong\n");
        write_legacy_source(&nested, "target.md", &[("title", json!("Right"))], "right\n");
        write_legacy_yaml(
            &nested,
            "task.yaml",
            &json!({ "kind": "task", "prompt": "target.md" }),
        );
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([{ "name": "one", "task": "nested/task.yaml" }]),
            )],
        );

        let graph = legacy_graph_for(&source).unwrap();
        let document = &graph.prompt_documents[0];
        assert!(
            document.path.starts_with(dunce::canonicalize(&nested).unwrap()),
            "the task file's sibling must win, got {}",
            document.path.display(),
        );
    }

    /// Independent branches may reach the same document; it is parsed once and
    /// appears once in the graph rather than being rejected as a cycle.
    #[test]
    fn shared_document_across_branches_is_not_a_cycle() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_legacy_source(root, "shared.md", &[("title", json!("Shared"))], "x\n");
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    { "name": "one", "prompt": "shared.md" },
                    { "name": "two", "prompt": "shared.md" },
                ]),
            )],
        );

        let graph = legacy_graph_for(&source).unwrap();
        assert_eq!(
            graph.prompt_documents.len(),
            1,
            "the shared document is deduplicated, not duplicated or rejected",
        );
        assert_eq!(graph.steps.len(), 2);
    }

    /// The by-path lookup returns each reached document, in the graph's own
    /// first-encounter order, and nothing for a path the graph never reached.
    #[test]
    fn prompt_document_finds_every_reached_document_by_path() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        for name in ["a", "b", "c"] {
            write_legacy_source(root, &format!("{name}.md"), &[("title", json!(name))], "x\n");
        }
        write_legacy_source(root, "unreached.md", &[("title", json!("unreached"))], "x\n");
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    { "name": "one", "prompt": "c.md" },
                    { "name": "two", "prompt": "a.md" },
                    { "name": "three", "prompt": "c.md" },
                    { "name": "four", "prompt": "b.md" },
                ]),
            )],
        );

        let graph = legacy_graph_for(&source).unwrap();

        let order: Vec<String> = graph.prompt_documents.iter()
            .map(|document| document.path.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(order, ["c.md", "a.md", "b.md"]);
        for name in ["a", "b", "c"] {
            let path = dunce::canonicalize(root.join(format!("{name}.md"))).unwrap();
            let document = graph.prompt_document(&path).unwrap_or_else(|| panic!("{name}.md was reached"));
            assert_eq!(document.path, path);
            assert_eq!(document.markdown.frontmatter().as_map().get("title"), Some(&json!(name)));
        }
        let unreached = dunce::canonicalize(root.join("unreached.md")).unwrap();
        assert!(graph.prompt_document(&unreached).is_none());
        assert!(graph.prompt_document(&root.join("missing.md")).is_none());
    }
}

// -- invocation parse memo --------------------------------------------------

/// A memo entry's key is the text its parse read, so a file that changes
/// between the walk's read and the parse, then reverts, can never be served
/// a parse of other bytes.
mod parse_memo {
    use super::*;

    #[test]
    fn a_referenced_data_document_parses_the_bytes_the_walk_read() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("g.yaml");
        fs::write(&path, "version: disk\n").unwrap();
        let sources = NestedSources::default();

        let held = sources.document(&path, Some(b"version: held\n")).unwrap();
        let again = sources.document(&path, Some(b"version: held\n")).unwrap();
        let disk = sources.document(&path, Some(b"version: disk\n")).unwrap();

        assert_eq!(held.value, json!({"version": "held"}));
        assert_eq!(held.text, b"version: held\n");
        assert!(Arc::ptr_eq(&held, &again), "the same bytes reuse the entry");
        assert_eq!(disk.value, json!({"version": "disk"}));
    }

    #[test]
    fn a_referenced_markdown_document_is_keyed_by_the_text_its_parse_read() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("g.md");
        fs::write(&path, "---\nversion: disk\n---\n").unwrap();
        let sources = NestedSources::default();

        let parsed = sources.document(&path, Some(b"---\nversion: held\n---\n")).unwrap();

        assert_eq!(parsed.value, json!({"version": "disk"}));
        assert_eq!(parsed.text, b"---\nversion: disk\n---\n");
    }

    #[test]
    fn a_data_container_source_parses_the_text_it_was_given() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("s.yaml");
        fs::write(&path, "label: disk\nsequence: []\n").unwrap();

        let parsed = parse_nested_source(&path, "label: held\nsequence: []\n".into()).unwrap();

        assert_eq!(parsed.document["label"], json!("held"));
        assert_eq!(parsed.source.original_text, "label: held\nsequence: []\n");
    }
}

// -- group catalogs --------------------------------------------------------

mod catalogs {
    use super::*;

    fn catalog_fixture(root: &Path, reference: &str) -> String {
        write_legacy_source(root, "impl.md", &[("title", json!("Impl"))], "x\n");
        write_legacy_yaml(
            root,
            "catalog.yaml",
            &json!({
                "kind": "group-catalog",
                "groups": [
                    { "name": "alpha", "tasks": [ { "prompt": "impl.md" } ] },
                    { "name": "beta", "tasks": [ { "shell": "echo beta" } ] },
                ],
            }),
        );
        write_legacy_sequence(
            root,
            "seq.yaml",
            &[("sequence", json!([{ "name": "one", "group": reference }]))],
        )
    }

    #[test]
    fn named_catalog_entry_resolves() {
        let dir = TempDir::new().unwrap();
        let source = catalog_fixture(dir.path(), "beta@catalog.yaml");
        let graph = legacy_graph_for(&source).unwrap();
        let PreflightAction::Group(group) = &graph.steps[0].task.as_ref().unwrap().action else {
            panic!("expected a group");
        };
        assert_eq!(group.name, "beta");
        assert_eq!(
            graph.shell_commands[0].command, "echo beta",
            "the catalog entry's shell task joins the approval set",
        );
    }

    /// A magic catalog reference composes: the split is on the *first* `@`, so
    /// the second one stays with the file reference.
    #[test]
    fn magic_catalog_reference_splits_on_first_at() {
        let (name, reference) =
            super::super::split_catalog_reference("build-group@@catalogs/all.yaml");
        assert_eq!(name.as_deref(), Some("build-group"));
        assert_eq!(reference, "@catalogs/all.yaml");
    }

    /// A leading `@` is a magic *file* reference to a `kind: group` document,
    /// not a nameless catalog lookup.
    #[test]
    fn leading_at_is_a_file_reference_not_a_catalog_name() {
        let (name, reference) = super::super::split_catalog_reference("@groups/my.yaml");
        assert_eq!(name, None);
        assert_eq!(reference, "@groups/my.yaml");
    }

    #[test]
    fn missing_catalog_entry_lists_what_is_available() {
        let dir = TempDir::new().unwrap();
        let source = catalog_fixture(dir.path(), "gamma@catalog.yaml");
        let error = legacy_err_for(&source);
        let CompositionError::SequenceGroupCatalogLookup {
            name,
            problem,
            available,
            ..
        } = &error
        else {
            panic!("expected a catalog lookup failure, got: {error}");
        };
        assert_eq!(name, "gamma");
        assert_eq!(problem, "is not defined");
        assert_eq!(available, &vec!["alpha".to_string(), "beta".to_string()]);
        assert_eq!(error.user_event_occurrence().unwrap().finished().facts().classification.as_str(), "sequence/missing");
    }

    #[test]
    fn duplicate_catalog_entries_are_ambiguous() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_legacy_yaml(
            root,
            "catalog.yaml",
            &json!({
                "kind": "group-catalog",
                "groups": [
                    { "name": "dup", "tasks": [ { "shell": "echo a" } ] },
                    { "name": "dup", "tasks": [ { "shell": "echo b" } ] },
                ],
            }),
        );
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([{ "name": "one", "group": "dup@catalog.yaml" }]),
            )],
        );
        let error = legacy_err_for(&source);
        assert!(
            matches!(
                &error,
                CompositionError::SequenceGroupCatalogLookup { problem, .. }
                    if problem == "is defined more than once"
            ),
            "a duplicated group name must be ambiguous, not first-wins; got: {error}",
        );
        assert_eq!(error.user_event_occurrence().unwrap().finished().facts().classification.as_str(), "sequence/conflict");
    }
}

// -- cycles ----------------------------------------------------------------

mod cycles {
    use super::*;

    /// The reported chain is the whole path back to the repeat, so the author
    /// can see which hop closed the loop.
    #[test]
    fn task_cycle_reports_the_full_chain() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_legacy_yaml(root, "a.yaml", &json!({ "kind": "task", "task": "b.yaml" }));
        write_legacy_yaml(root, "b.yaml", &json!({ "kind": "task", "task": "a.yaml" }));
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[("sequence", json!([{ "name": "one", "task": "a.yaml" }]))],
        );

        let error = legacy_err_for(&source);
        let CompositionError::SequenceReferenceCycle { chain, .. } = &error else {
            panic!("expected a cycle, got: {error}");
        };
        let names: Vec<String> = chain
            .iter()
            .map(|p| p.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            vec![
                "seq.yaml".to_string(),
                "a.yaml".to_string(),
                "b.yaml".to_string(),
                "a.yaml".to_string(),
            ],
            "the chain runs from the entry document to the repeated hop",
        );
    }

    /// A prompt task pointing back at the sequence document is a cycle, not a
    /// silent re-entry.
    #[test]
    fn prompt_back_to_the_sequence_source_is_a_cycle() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_sequence_fixture(
            root,
            "steps.yaml",
            &[("sequence", json!([{ "name": "one", "prompt": "seq.md" }]))],
        );
        let source = write_source(
            root,
            "seq.md",
            &[("sequence", json!("steps.yaml"))],
            "Body.\n",
        );
        assert!(
            matches!(
                legacy_err_for(&source),
                CompositionError::SequenceReferenceCycle { .. }
            ),
            "a self-referencing prompt task must be a typed cycle",
        );
    }
}

// -- blocked constructs ----------------------------------------------------

mod blocked {
    use super::*;

    #[test]
    fn explicit_prompt_operations_require_a_single_document() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_legacy_source(
            root,
            "inner.md",
            &[("sequence", json!(["a", "b"]))],
            "Inner body.\n",
        );
        let source = write_sequence_fixture(
            root,
            "seq.yaml",
            &[("sequence", json!([{ "name": "one", "prompt": "inner.md" }]))],
        );
        let graph = graph_for(&source).unwrap();
        assert!(matches!(graph.steps[0].task.as_ref().unwrap().action, PreflightAction::Sequence(_)));

        for field in [ExecutableField::Compose, ExecutableField::InlineCompose] {
            let source = write_sequence_fixture(
                root,
                "seq.yaml",
                &[("sequence", json!([{ "name": "one", (field.key()): "inner.md" }]))],
            );
            let error = err_for(&source);
            let CompositionError::SequenceOperationMismatch { executable, target, .. } = &error else {
                panic!("expected a single-document operation refusal, got: {error}");
            };
            assert_eq!(*executable, field);
            assert!(target.ends_with("inner.md"));
        }
    }

    #[test]
    fn nested_group_task_is_accepted() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([{
                    "name": "one",
                    "group": {
                        "name": "outer",
                        "tasks": [ { "group": { "name": "inner", "tasks": [ { "shell": "echo x" } ] } } ],
                    },
                }]),
            )],
        );
        let graph = graph_for(&source).unwrap();
        let PreflightAction::Group(outer) = &graph.steps[0].task.as_ref().unwrap().action else { panic!("expected outer group") };
        assert!(matches!(outer.tasks[0].action, PreflightAction::Group(_)));
    }

    /// A valid group `loop` is frozen on the preflight group, its gate on
    /// the group's `loop` event and its location kept for diagnostics.
    #[test]
    fn group_loop_is_carried_on_the_preflight_group() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([{
                    "name": "one",
                    "group": {
                        "name": "looper",
                        "loop": { "while": "true" },
                        "tasks": [ { "shell": "echo x" } ],
                    },
                }]),
            )],
        );
        let graph = graph_for(&source).unwrap();
        let PreflightAction::Group(group) = &graph.steps[0].task.as_ref().unwrap().action else { panic!("expected a group") };
        let looping = group.loop_config.as_ref().expect("the group's loop is carried");
        // Runtime diagnostics locate a root step as `tasks[N]`, as every other
        // preflight task diagnostic does.
        assert_eq!(looping.location.property, "tasks[0].group.loop");
        assert!(matches!(&looping.config.condition, crate::composition::LoopCondition::While(text) if text == "true"));
    }

    /// A group document is never directly executable — it runs only as a task.
    #[test]
    fn direct_group_execution_is_rejected() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let mut frontmatter = darkmatter::markdown::Frontmatter::new();
        frontmatter.insert("kind", json!("group")).unwrap();
        let source = crate::composition::ResolvedCompositionSource {
            original_ref: "group.yaml".to_string(),
            resolved_path: root.join("group.yaml"),
            original_text: String::new(),
            markdown: darkmatter::markdown::Markdown::with_frontmatter(frontmatter, ""),
        };

        let error = reject_non_sequence_kind(&source).expect_err("a group is not executable");
        assert!(
            matches!(
                &error,
                CompositionError::SequenceUnsupportedConstruct { detail, .. }
                    if detail.contains("only as a sequence task")
            ),
            "the rejection must point the author at `group:`; got: {error}",
        );
    }

    /// A plain sequence document passes the same gate untouched.
    #[test]
    fn sequence_documents_pass_the_kind_gate() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_source(
            dir.path(),
            "seq.md",
            &[("kind", json!("sequence")), ("sequence", json!(["a"]))],
            "Body.\n",
        );
        let resolved = load_sequence_fixture(&source).unwrap();
        assert!(reject_non_sequence_kind(&resolved).is_ok());
    }
}

// -- group schema ----------------------------------------------------------

mod group_schema {
    use super::*;

    fn group_error(group: Value) -> CompositionError {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[("sequence", json!([{ "name": "one", "group": group }]))],
        );
        err_for(&source)
    }

    #[test]
    fn empty_task_list_is_rejected() {
        let error = group_error(json!({ "name": "g", "tasks": [] }));
        assert!(
            matches!(
                &error,
                CompositionError::SequenceGroupInvalid { problem, .. }
                    if problem.contains("at least one task")
            ),
            "got: {error}",
        );
    }

    #[test]
    fn invalid_execution_mode_is_rejected() {
        let error = group_error(json!({
            "name": "g", "execution": "concurrent", "tasks": [ { "shell": "echo x" } ],
        }));
        assert!(
            matches!(
                &error,
                CompositionError::RemovedGrammar { removed, .. }
                    if removed == "execution"
            ),
            "got: {error}",
        );
    }

    #[test]
    fn serial_execution_with_a_cap_is_removed() {
        let error = group_error(json!({
            "name": "g", "execution": "serial", "max_parallel": 2, "tasks": [ { "shell": "echo x" } ],
        }));
        assert!(
            matches!(
                &error,
                CompositionError::RemovedGrammar { removed, .. }
                    if removed == "execution"
            ),
            "got: {error}",
        );
    }

    /// `min(1)` boundary: a one-task group is legal, and `max_parallel: 1` is
    /// the smallest legal cap.
    #[test]
    fn single_task_parallel_group_with_cap_one_is_accepted() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([{
                    "name": "one",
                    "group": {
                        "name": "g",
                        "execution": "parallel",
                        "max_parallel": 1,
                        "tasks": [ { "shell": "echo x" } ],
                    },
                }]),
            )],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let PreflightAction::Group(group) = &graph.steps[0].task.as_ref().unwrap().action else {
            panic!("expected a group");
        };
        assert_eq!(group.max_parallel, Some(1));
        assert_eq!(group.execution, GroupExecution::Parallel);
    }

    #[test]
    fn zero_max_parallel_is_rejected() {
        let error = group_error(json!({
            "name": "g",
            "max_parallel": 0,
            "tasks": [ { "shell": "echo x" } ],
        }));
        assert!(
            matches!(
                &error,
                CompositionError::SequenceGroupInvalid { problem, .. }
                    if problem.contains(">= 1")
            ),
            "got: {error}",
        );
    }

    /// Group `operation`/`flow` are defaults; a task-level value wins, and the
    /// default never lands on a task type it cannot affect.
    #[test]
    fn group_defaults_apply_to_prompts_and_yield_to_task_overrides() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_legacy_source(root, "a.md", &[("title", json!("A"))], "a\n");
        write_legacy_source(root, "b.md", &[("title", json!("B"))], "b\n");
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([{
                    "name": "one",
                    "group": {
                        "name": "g",
                        "operation": "group-op",
                        "flow": "group-flow",
                        "tasks": [
                            { "prompt": "a.md" },
                            { "prompt": "b.md", "operation": "task-op" },
                            { "shell": "echo x" },
                        ],
                    },
                }]),
            )],
        );

        let graph = legacy_graph_for(&source).unwrap();
        let PreflightAction::Group(group) = &graph.steps[0].task.as_ref().unwrap().action else {
            panic!("expected a group");
        };
        assert_eq!(group.tasks[0].operation.as_deref(), Some("group-op"));
        assert_eq!(group.tasks[0].flow.as_deref(), Some("group-flow"));
        assert_eq!(
            group.tasks[1].operation.as_deref(),
            Some("task-op"),
            "a task-level value overrides the group default",
        );
        assert_eq!(
            group.tasks[2].operation, None,
            "a shell task never receives an operation it cannot act on",
        );
    }

    #[test]
    fn closed_task_parser_uses_only_an_available_spelling() {
        for (task, expected) in [
            (json!({"sequence": [], "looop": {"until": "true"}}), Some("loop")),
            (json!({"sequence": "./child.yaml", "looop": {"until": "true"}}), None),
            (json!({"shell": "echo ok", "wth": {}}), None),
            (json!({"prompt": "./prompt.md", "with": {}, "wth": {}}), None),
            (json!({"prompt": "./prompt.md", "wth": {}}), Some("with")),
        ] {
            let error = group_error(json!({"name": "test", "tasks": [task]}));
            let CompositionError::SequenceUnknownTaskField { key, site, suggestion, allowed, .. } = error else {
                panic!("{error}");
            };
            assert!(site.property.as_deref().unwrap().ends_with(&format!(".{key}")));
            assert_eq!(suggestion.as_deref(), expected, "{task}");
            assert!(!allowed.iter().any(|key| task.get(key).is_some()), "{task}: {allowed:?}");
            if task["sequence"].is_string() {
                assert!(!allowed.iter().any(|key| key == "loop"), "{allowed:?}");
            }
        }
    }

    /// A field that cannot affect the chosen task type is a typed error rather
    /// than a silently ignored key.
    #[test]
    fn meaningless_task_field_is_rejected() {
        let error = group_error(json!({
            "name": "g",
            "tasks": [ { "shell": "echo x", "with": { "a": 1 } } ],
        }));
        assert!(
            matches!(
                &error,
                CompositionError::SequenceTaskOptionInvalid { option, executable: Some(ExecutableField::Shell), .. }
                    if option == "with"
            ),
            "got: {error}",
        );
    }
}

// -- write-back collisions -------------------------------------------------

mod write_back {
    use super::*;

    fn inline_prompt(root: &Path, name: &str) {
        write_legacy_source(root, name, &[("prompt", json!("Write something."))], "old\n");
    }

    #[test]
    fn parallel_siblings_targeting_one_document_collide() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        inline_prompt(root, "target.md");
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([{
                    "name": "one",
                    "group": {
                        "name": "racers",
                        "execution": "parallel",
                        "tasks": [
                            { "prompt": "target.md", "name": "first" },
                            { "prompt": "target.md", "name": "second" },
                        ],
                    },
                }]),
            )],
        );

        let error = legacy_err_for(&source);
        let CompositionError::SequenceWriteBackCollision {
            group,
            target,
            first,
            second,
            ..
        } = &error
        else {
            panic!("expected a write-back collision, got: {error}");
        };
        assert_eq!(group, "racers");
        assert!(target.ends_with("target.md"));
        assert_eq!(first, "first");
        assert_eq!(second, "second");
    }

    /// Racing the sequence source itself is caught: an inline-compose sequence
    /// rewrites its own body between steps.
    #[test]
    fn collision_with_the_sequence_source_is_caught() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_sequence_fixture(
            root,
            "steps.yaml",
            &[("sequence", json!([{
                "name": "one",
                "group": {
                    "name": "racers",
                    "max_parallel": 2,
                    "tasks": [{ "prompt": "seq.md", "name": "racer" }],
                },
            }]))],
        );
        let source = write_source(
            root,
            "seq.md",
            &[
                ("prompt", json!("Compose the body.")),
                ("sequence", json!("steps.yaml")),
            ],
            "Body.\n",
        );
        // The self-reference closes an ancestry cycle before the collision map
        // is consulted; either rejection is abort-all and names the document.
        let error = err_for(&source);
        assert!(
            matches!(
                &error,
                CompositionError::SequenceReferenceCycle { .. }
                    | CompositionError::SequenceWriteBackCollision { .. }
            ),
            "racing the sequence source must be rejected; got: {error}",
        );
    }

    /// Distinct targets, and non-inline-compose prompts sharing a target, are
    /// both legal — only racing *write-backs* are illegal.
    #[test]
    fn plain_compose_siblings_do_not_collide() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_legacy_source(root, "plain.md", &[("title", json!("Plain"))], "x\n");
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([{
                    "name": "one",
                    "group": {
                        "name": "racers",
                        "execution": "parallel",
                        "tasks": [
                            { "prompt": "plain.md", "name": "first" },
                            { "prompt": "plain.md", "name": "second" },
                        ],
                    },
                }]),
            )],
        );
        assert!(
            legacy_graph_for(&source).is_ok(),
            "two plain compose tasks write nothing back and may share a document",
        );
    }

    /// Groups default to concurrency, so their write-back targets must be disjoint.
    #[test]
    fn default_concurrent_group_rejects_reused_inline_target() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        inline_prompt(root, "target.md");
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([{
                    "name": "one",
                    "group": {
                        "name": "chain",
                        "tasks": [
                            { "prompt": "target.md", "name": "first" },
                            { "prompt": "target.md", "name": "second" },
                        ],
                    },
                }]),
            )],
        );
        assert!(matches!(err_for(&source), CompositionError::SequenceWriteBackCollision {..}));
    }

    #[test]
    fn direct_graph_builders_require_an_admitted_group_registration() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_source(root, "child.md", &[("rows", json!([{"name":"body"}])),
            ("prompt", json!("write back"))], "Body");
        inline_prompt(root, "second.md");
        let first = json!({"name":"first","group":{"tasks":[
            {"name":"left","sequence":"./child.md -> rows"},
            {"name":"right","sequence":"child.md -> rows"}
        ]}});
        let compose = ComposeContext::capture_for_content(root, "");
        for (cap, target, expected) in [
            (None, "./child.md", true),
            (Some(Value::Null), "./child.md", true),
            (Some(json!(1)), "./child.md", true),
            (Some(json!(0)), "./child.md", false),
            (Some(json!(0)), "./second.md", false),
            (Some(json!(-1)), "./child.md", false),
            (Some(json!(1.5)), "./child.md", false),
            (Some(json!("1")), "./child.md", false),
            (Some(json!(true)), "./child.md", false),
            (Some(json!("")), "./child.md", false),
            (Some(json!([])), "./child.md", false),
            (Some(json!({})), "./child.md", false),
        ] {
            let mut registering = json!({"tasks":[{"name":"writer","prompt":target}]});
            if let Some(cap) = cap {
                registering["max_parallel"] = cap;
            }
            let source = write_parser_sequence(root, "seq.yaml", &[("sequence", json!([
                first, {"name":"registering","group":registering}
            ]))]);
            let source = load_sequence_fixture(&source).unwrap();
            let resolution = crate::test_support::context_for(&source.resolved_path);
            let plan = resolve_sequence_plan(&source, &resolution).unwrap().unwrap();
            for result in [
                build_preflight_graph(&plan, &source, &resolution),
                build_preflight_graph_with_context(&plan, &source, compose.clone(), &resolution),
            ] {
                match (expected, result.unwrap_err()) {
                    (true, CompositionError::SequenceWriteBackCollision { group, target, .. }) => {
                        assert_eq!(group, "<inline>");
                        assert_eq!(target.file_name().unwrap(), "child.md");
                    }
                    (false, CompositionError::SequenceGroupInvalid { site, .. }) => {
                        assert!(site.property.as_deref().unwrap().ends_with("group.max_parallel"), "{site:?}");
                    }
                    (_, error) => panic!("unexpected error for {registering}: {error}"),
                }
            }
        }
    }

    #[test]
    fn direct_graph_settles_late_registration_before_a_later_graph_refusal() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_source(root, "child.md", &[("rows", json!([{"name":"body"}])),
            ("prompt", json!("write back"))], "Body");
        let first = json!({"name":"first","group":{"tasks":[
            {"name":"left","sequence":"./child.md -> rows"},
            {"name":"right","sequence":"child.md -> rows"}
        ]}});
        let broken = json!({"name":"broken","group":{"tasks":[]}});
        let register = json!({"name":"register","prompt":"./child.md"});
        let source = write_parser_sequence(root, "seq.yaml", &[("sequence", json!([first, broken, register]))]);
        let CompositionError::SequenceWriteBackCollision { target, first, second, site, .. } = err_for(&source)
            else { panic!("earlier collision should take precedence") };
        assert_eq!(target.file_name().unwrap(), "child.md");
        assert_eq!((first.as_str(), second.as_str()), ("left", "right"));
        assert_eq!(site.task.as_deref(), Some("step 1 (`first`)"));
    }

    #[test]
    fn direct_graph_looks_up_a_late_registration_in_its_referenced_owner() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_source(root, "child.md", &[("rows", json!([{"name":"body"}])),
            ("prompt", json!("write back"))], "Body");
        write_sequence_fixture(root, "steps.yaml", &[
            ("picked", json!("./child.md")),
            ("sequence", json!([
                {"name":"first","group":{"tasks":[
                    {"name":"left","sequence":"./child.md -> rows"},
                    {"name":"right","sequence":"child.md -> rows"}
                ]}},
                {"name":"broken","group":{"tasks":[]}},
                {"name":"later","template":{"prompt":"{{ picked }}"},"sequence":[{"name":"register"}]}
            ])),
        ]);
        let source = write_source(root, "seq.md", &[
            ("picked", json!("./absent.md")), ("sequence", json!("./steps.yaml")),
        ], "");
        let CompositionError::SequenceWriteBackCollision { target, site, .. } = err_for(&source)
            else { panic!("the referenced owner's template registers the earlier collision") };
        assert_eq!(target.file_name().unwrap(), "child.md");
        assert_eq!(site.file.as_deref().and_then(Path::file_name).unwrap(), "steps.yaml");
    }
}

// -- shell byte parity -----------------------------------------------------

mod shell {
    use super::*;

    /// The stored command is the *resolved* string, so what preflight approves
    /// is exactly what runs.
    #[test]
    fn shell_bytes_are_resolved_once_and_stored() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[("label", json!("alpha")), (
                "sequence",
                json!([{ "name": "alpha", "shell": "echo {{ label }}" }]),
            )],
        );

        let graph = legacy_graph_for(&source).unwrap();
        let PreflightAction::Shell { commands } = &graph.steps[0].task.as_ref().unwrap().action
        else {
            panic!("expected a shell task");
        };
        assert_eq!(commands, &vec!["echo alpha".to_string()]);
        assert_eq!(
            graph.shell_commands[0].command, "echo alpha",
            "the approval set carries the resolved bytes, not the template",
        );
    }

    /// A stored literal token resolves to the text it holds, exactly as
    /// composition will read it, so the approved bytes match what runs; the
    /// inserted text is data and is not scanned again.
    #[test]
    fn a_stored_token_resolves_to_its_text_in_approved_bytes() {
        let dir = TempDir::new().unwrap();
        let token = darkmatter::markdown::literal_token::encode("see {{ title }}");
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[
                ("title", json!("t")),
                ("note", json!(token)),
                ("sequence", json!([{ "name": "alpha", "shell": "echo '{{ note }}'" }])),
            ],
        );

        let graph = legacy_graph_for(&source).unwrap();
        assert_eq!(graph.shell_commands[0].command, "echo 'see {{ title }}'");
    }

    /// Each step resolves against its own state. The first step's command is
    /// approved as its bytes; the second step's, a later task, only by its
    /// shape, though its approval-time values still resolve per step.
    #[test]
    fn per_step_state_produces_per_step_bytes() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    { "name": "alpha", "shell": "echo {{ seq.name }}" },
                    { "name": "beta", "shell": "echo {{ seq.name }}" },
                ]),
            )],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let commands: Vec<&str> = graph
            .shell_commands
            .iter()
            .map(|c| c.command.as_str())
            .collect();
        assert!(commands.is_empty(), "runtime seq reads require templates");
        assert_eq!(step_commands(&graph, 0), vec!["echo {{ seq.name }}"]);
        assert_eq!(step_commands(&graph, 1), vec!["echo {{ seq.name }}"]);
        let shapes: Vec<&str> = graph
            .template_candidates
            .iter()
            .filter(|candidate| candidate.requirement == ModeRequirement::TemplateRequired)
            .filter_map(|candidate| candidate.authored())
            .collect();
        assert_eq!(shapes, vec!["echo {{ seq.name }}", "echo {{ seq.name }}"]);
    }

    fn step_commands(graph: &PreflightGraph, index: usize) -> Vec<String> {
        let PreflightAction::Shell { commands } = &graph.steps[index].task.as_ref().unwrap().action
        else {
            panic!("expected a shell task");
        };
        commands.clone()
    }

    /// The sequence-owned properties are frontmatter-root properties of each
    /// step, so the `fm` namespace reads the same value as the bare name.
    #[test]
    fn sequence_owned_properties_are_approved_as_runtime_templates() {
        let dir = TempDir::new().unwrap();
        let command = "echo {{ seq.name }}={{ seq.name }} \
                       {{ seq.index }}={{ seq.index }} \
                       {{ seq.run_id }}={{ seq.run_id }} \
                       {{ seq.previous.name || 'none' }}={{ seq.previous.name || 'none' }} \
                       {{ seq.next.name || 'none' }}={{ seq.next.name || 'none' }}";
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    { "name": "alpha", "shell": command },
                    { "name": "beta", "shell": command },
                ]),
            )],
        );

        let graph = legacy_graph_for(&source).unwrap();
        // A later task retains authored text; only structured dispatch fills it.
        let commands: Vec<String> =
            [step_commands(&graph, 0), step_commands(&graph, 1)].concat();
        assert_eq!(commands.len(), 2, "{commands:?}");
        assert!(graph.shell_commands.is_empty());
        assert_eq!(commands, vec![command.to_string(), command.to_string()]);
        assert_eq!(graph.template_candidates.len(), 2);
    }

    /// A command list preserves declaration order, which is also the order the
    /// concatenated stdout will follow.
    #[test]
    fn command_lists_keep_declaration_order() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([{ "name": "one", "shell": ["echo a", "echo b", "echo c"] }]),
            )],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let PreflightAction::Shell { commands } = &graph.steps[0].task.as_ref().unwrap().action
        else {
            panic!("expected a shell task");
        };
        assert_eq!(commands, &vec!["echo a", "echo b", "echo c"]);
    }

    /// `outputs` is the accumulator later tasks push onto, so a command
    /// reading it has no bytes up front: it is approved as a template, its
    /// placeholder late, never evaluated here — even in the first task.
    #[test]
    fn outputs_in_a_shell_command_is_a_late_template() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([{ "name": "one", "shell": "echo {{ last(seq.outputs) }}" }]),
            )],
        );
        let graph = legacy_graph_for(&source).unwrap();
        assert!(graph.shell_commands.is_empty(), "{:?}", graph.shell_commands);
        let task = graph.steps[0].task.as_ref().unwrap();
        assert_eq!(task.position, TaskPosition::First);
        let site = &task.shell_sites[0];
        assert_eq!(site.mode, SiteMode::Template);
        assert!(site.reads_late_value());
        assert_eq!(graph.template_candidates.len(), 1);
    }

    /// The lifecycle late-binding roots are rejected for the same reason.
    ///
    /// `current` belongs here even though Darkmatter owns it: it observes a
    /// fact when the reference is reached, and a shell command is resolved at
    /// preflight before any event fires (R33).
    #[test]
    fn lifecycle_late_binding_in_a_shell_command_is_rejected() {
        for root_name in ["err", "timing", "current"] {
            let dir = TempDir::new().unwrap();
            let command = format!("echo {{{{ {root_name}.message }}}}");
            let source = write_legacy_sequence(
                dir.path(),
                "seq.yaml",
                &[(
                    "sequence",
                    json!([{ "name": "one", "shell": command }]),
                )],
            );
            let error = legacy_err_for(&source);
            assert!(
                matches!(
                    &error,
                    CompositionError::SequenceShellLateBinding { root, .. } if root == root_name
                ),
                "`{root_name}` must be rejected in a shell command; got: {error}",
            );
            // The guidance names the task input by its current key; `params`
            // is step data, not an input.
            let message = error.to_string();
            assert!(message.contains("a task's `with`"), "{message}");
            assert!(!message.contains("`params`"), "{message}");
        }
    }

    /// Graph-phase shell bytes are resolved before per-task target selection,
    /// so a target-identity reference would expand a pre-selection value that
    /// execution then runs verbatim. Each root is rejected with the typed
    /// target-identity error naming the offending path (D4/AC7).
    #[test]
    fn target_identity_in_a_graph_phase_shell_command_is_rejected() {
        for root in ["ctx.agent", "ctx.model", "env.AGENT", "env.MODEL"] {
            let dir = TempDir::new().unwrap();
            let command = format!("echo {{{{ {root} }}}}");
            let source = write_legacy_sequence(
                dir.path(),
                "seq.yaml",
                &[(
                    "sequence",
                    json!([{ "name": "one", "shell": command }]),
                )],
            );
            let error = legacy_err_for(&source);
            assert!(
                matches!(
                    &error,
                    CompositionError::SequenceShellTargetIdentity { root: offending, .. }
                        if offending == root
                ),
                "`{root}` must be rejected with the typed target-identity error at \
                 graph preflight; got: {error}",
            );
        }
    }

    #[test]
    fn bracket_target_identity_is_rejected_on_every_graph_shell_surface() {
        let spellings = [
            (r#"ctx["agent"]"#, "ctx.agent"),
            (r#"ctx["model"]"#, "ctx.model"),
            (r#"env["AGENT"]"#, "env.AGENT"),
            (r#"env["MODEL"]"#, "env.MODEL"),
        ];

        for (access, canonical_root) in spellings {
            for position in ["primary", "setup", "teardown", "nested expression"] {
                let command = if position == "nested expression" {
                    format!("echo {{{{ [{access}] }}}}")
                } else {
                    format!("echo {{{{ {access} }}}}")
                };
                let task = match position {
                    "primary" | "nested expression" => json!({
                        "name": "one",
                        "shell": command,
                    }),
                    "setup" => json!({
                        "name": "one",
                        "shell": "echo primary",
                        "setup": [{ "shell": command }],
                    }),
                    "teardown" => json!({
                        "name": "one",
                        "shell": "echo primary",
                        "teardown": [{ "shell": command }],
                    }),
                    _ => unreachable!(),
                };
                let dir = TempDir::new().unwrap();
                let source = write_legacy_sequence(
                    dir.path(),
                    "seq.yaml",
                    &[("sequence", json!([task]))],
                );

                let error = legacy_err_for(&source);
                assert!(
                    matches!(
                        &error,
                        CompositionError::SequenceShellTargetIdentity { root, .. }
                            if root == canonical_root
                    ),
                    "`{access}` in the {position} position must be rejected as \
                     `{canonical_root}`; got: {error}",
                );
            }
        }
    }

    #[test]
    fn computed_ctx_and_env_indexes_fail_closed_at_graph_preflight() {
        for access in [r#"ctx[identity_key]"#, r#"env[lower("MODEL")]"#] {
            let dir = TempDir::new().unwrap();
            let command = format!("echo {{{{ {access} }}}}");
            let source = write_legacy_sequence(
                dir.path(),
                "seq.yaml",
                &[(
                    "sequence",
                    json!([{ "name": "one", "shell": command }]),
                )],
            );

            let error = legacy_err_for(&source);
            assert!(
                matches!(
                    &error,
                    CompositionError::SequenceShellTargetIdentity { root, .. }
                        if root == access
                ),
                "computed access `{access}` could select a target-identity leaf and must \
                 fail closed; got: {error}",
            );
        }

        assert_eq!(
            shape::first_target_identity_root("echo {{ seq[identity_key] }}"),
            None,
            "the conservative computed-index rule is limited to ctx/env namespaces",
        );
    }

    /// The target-identity scan visits every read position and reports the
    /// first in source order: a static path (dotted, string-keyed, through
    /// parentheses) at or below a target-identity root names the root; a
    /// `ctx`/`env` read with a numeric or computed index names the access up
    /// to its last such index, as written.
    #[test]
    fn target_identity_paths_are_found_in_every_read_position() {
        for (raw, expected) in [
            ("{{ ctx.agent[0] }}", Some("ctx.agent[0]")),
            ("{{ ctx[k].x[j].y }}", Some("ctx[k].x[j]")),
            ("{{ ctx[0] }}", Some("ctx[0]")),
            ("{{ (ctx)[k] }}", Some("(ctx)[k]")),
            ("{{ (ctx).agent }}", Some("ctx.agent")),
            ("{{ ctx['agent'].name }}", Some("ctx.agent")),
            ("{{ x ? 'a' : env.MODEL }}", Some("env.MODEL")),
            ("{{ upper(trim(ctx.model)) }}", Some("ctx.model")),
            ("{{ {a: env.AGENT} }}", Some("env.AGENT")),
            ("{{ a || ctx.agent }}", Some("ctx.agent")),
            ("{{ seq[ctx.agent] }}", Some("ctx.agent")),
            ("{{ env.MODEL == ctx.agent }}", Some("env.MODEL")),
            ("{{ ctx.cwd }} {{ ctx.agent }}", Some("ctx.agent")),
            ("{{ ctx.agentx }}", None),
            ("{{ ctx.cwd }}", None),
            ("{{ f(x)[k] }}", None),
            ("{{ fm.ctx.agent }}", None),
        ] {
            assert_eq!(shape::first_target_identity_root(raw).as_deref(), expected, "{raw}");
        }
    }

    /// The retained-syntax scan is the text scan: a malformed occurrence never
    /// hides a valid read beside it, and static-bracket and dotted spellings
    /// of one path agree.
    #[test]
    fn prepared_target_identity_scan_matches_the_text_scan() {
        use darkmatter::markdown::compose::expression::PreparedInterpolation;
        for raw in [
            "{{ 1 + }} {{ ctx.agent }}",
            "{{ ctx.agent }} {{ 1 + }}",
            "{{ 1 + }} {{ ctx.cwd }}",
            "{{ ctx['agent'] }} {{ ctx.agent }}",
            "{{ ctx.agent[0] }}",
            "{{ env[key] }}",
            "{{ ctx.cwd }} {{ env.HOME }} {{ fm.ctx.agent }}",
            "no placeholders",
        ] {
            assert_eq!(
                shape::first_target_identity_root_prepared(&PreparedInterpolation::new(raw)),
                shape::first_target_identity_root(raw),
                "{raw}"
            );
        }
        assert_eq!(
            shape::first_target_identity_root_prepared(&PreparedInterpolation::new("{{ 1 + }} {{ ctx.agent }}"))
                .as_deref(),
            Some("ctx.agent"),
        );
    }

    /// A task's `teardown:` stack resolves through the same graph phase, so a
    /// target-identity reference there is rejected identically — the bytes it
    /// would bake in are the bytes execution runs.
    #[test]
    fn target_identity_in_a_teardown_shell_command_is_rejected() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    {
                        "name": "one",
                        "shell": "echo primary",
                        "teardown": [{ "shell": "echo {{ env.AGENT }}" }],
                    },
                ]),
            )],
        );
        let error = legacy_err_for(&source);
        assert!(
            matches!(
                &error,
                CompositionError::SequenceShellTargetIdentity { root, .. } if root == "env.AGENT"
            ),
            "a teardown target-identity reference must be rejected; got: {error}",
        );
    }

    /// `ctx.*` and `env.*` as namespaces stay legal in graph-phase commands —
    /// only the agent/model identity leaves are target-dependent.
    #[test]
    fn non_identity_ctx_and_env_references_stay_legal_in_shell_commands() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([{
                    "name": "one",
                    // A fallback keeps an absent variable present: a shell
                    // command never runs with a missing value.
                    "shell": [
                        "echo {{ seq.name }}",
                        "echo {{ env.HOME || 'none' }}",
                        "echo {{ ctx[\"area\"] || 'none' }}",
                        "echo {{ env[\"HOME\"] || 'none' }}",
                    ],
                }]),
            )],
        );
        let graph = legacy_graph_for(&source).unwrap();
        assert!(
            !graph.shell_commands.is_empty(),
            "non-identity references must resolve, not reject"
        );
    }

    /// Conditional branches are potential work: a `when:`-guarded setup action
    /// contributes its command whether or not the guard reads true today.
    #[test]
    fn guarded_setup_and_teardown_commands_are_collected() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    {
                        "name": "one",
                        "shell": "echo primary",
                        "setup": [{ "when": "false", "then": [{ "shell": "echo setup" }] }],
                        "teardown": [{ "shell": "echo teardown" }],
                    },
                ]),
            )],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let commands: Vec<&str> = graph
            .shell_commands
            .iter()
            .map(|c| c.command.as_str())
            .collect();
        assert!(
            commands.contains(&"echo setup"),
            "a false `when:` guard must not hide a command from approval: {commands:?}",
        );
        assert!(commands.contains(&"echo teardown"), "{commands:?}");
        assert!(commands.contains(&"echo primary"), "{commands:?}");
    }

    /// A key/value shell action and its `on_error:` companion both count.
    #[test]
    fn key_value_shell_actions_and_on_error_are_collected() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    {
                        "name": "one",
                        "side_effect": { "set": { "ready": "{{ true }}" } },
                        "setup": [{ "shell": { "command": "echo main", "on_error": "echo recover" } }],
                    },
                ]),
            )],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let commands: Vec<&str> = graph
            .shell_commands
            .iter()
            .map(|c| c.command.as_str())
            .collect();
        assert_eq!(commands, vec!["echo main", "echo recover"]);
    }
}

// -- step shape ------------------------------------------------------------

mod steps {
    use super::*;

    /// A step with no executable runs the source document body, so it carries
    /// no task node at all.
    #[test]
    fn bodyless_step_has_no_task() {
        let dir = TempDir::new().unwrap();
        let source = write_source(
            dir.path(),
            "seq.md",
            &[("sequence", json!(["alpha", "beta"]))],
            "Work on {{ seq }}.\n",
        );
        let graph = legacy_graph_for(&source).unwrap();
        assert_eq!(graph.steps.len(), 2);
        assert!(graph.steps.iter().all(|s| s.task.is_none()));
        assert!(graph.prompt_documents.is_empty());
        assert!(graph.shell_commands.is_empty());
    }

    /// Mixed steps keep their sequence identity: the node carries the generated
    /// id and one-based ordering stays intact.
    #[test]
    fn mixed_steps_retain_identity_and_order() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_source(root, "body.md", &[], "Work on {{ seq.topic }}.\n");
        write_legacy_source(root, "review.md", &[("title", json!("Review"))], "r\n");
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    { "name": "alpha", "topic": "parsing", "prompt": "body.md" },
                    { "name": "run tests", "shell": "just test" },
                    { "name": "review", "prompt": "review.md", "with": { "topic": "x" } },
                ]),
            )],
        );

        let graph = legacy_graph_for(&source).unwrap();
        assert_eq!(
            graph.steps.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
            vec!["alpha", "run-tests", "review"],
        );
        assert!(matches!(graph.steps[0].task.as_ref().unwrap().action, PreflightAction::Prompt { .. }));
        assert!(graph.prompt_documents[0].path.ends_with("body.md"));
        assert!(matches!(
            graph.steps[1].task.as_ref().unwrap().action,
            PreflightAction::Shell { .. }
        ));
        let review = graph.steps[2].task.as_ref().unwrap();
        assert!(matches!(review.action, PreflightAction::Prompt { .. }));
        assert_eq!(
            review.with.get("topic").and_then(Value::as_str),
            Some("x"),
            "`with` travels with the node unevaluated; it binds just in time",
        );
    }

    /// An external `task:` file supplies the whole task; the referencing site
    /// contributes nothing but the reference.
    #[test]
    fn external_task_expands_to_the_referenced_file() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_legacy_yaml(
            root,
            "task.yaml",
            &json!({ "kind": "task", "shell": "echo external", "name": "outside" }),
        );
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[("sequence", json!([{ "name": "one", "task": "task.yaml" }]))],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let task = graph.steps[0].task.as_ref().unwrap();
        assert_eq!(task.name.as_deref(), Some("outside"));
        assert!(task.origin_path.ends_with("task.yaml"));
        assert!(
            matches!(&task.action, PreflightAction::Shell { commands } if commands == &["echo external"])
        );
    }

    /// A `kind: task` file carries its own `with`, authored by that file.
    #[test]
    fn a_task_file_carries_its_own_with() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        fs::create_dir_all(root.join("tasks")).unwrap();
        fs::write(root.join("tasks/review.md"), "---\ntitle: t\n---\n\nBody.\n").unwrap();
        write_legacy_yaml(
            root,
            "tasks/task.yaml",
            &json!({ "kind": "task", "prompt": "review.md", "with": { "notes": "./notes.md" } }),
        );
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[("sequence", json!([{ "name": "one", "task": "tasks/task.yaml" }]))],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let task = graph.steps[0].task.as_ref().unwrap();
        assert_eq!(task.with.get("notes"), Some(&json!("./notes.md")));
        assert!(task.origin_path.ends_with("tasks/task.yaml"), "{}", task.origin_path.display());
    }

    /// External task references are immutable: `with` goes inside the task
    /// file, never beside `task:`.
    #[test]
    fn with_beside_a_task_reference_is_rejected() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_legacy_yaml(root, "task.yaml", &json!({ "kind": "task", "prompt": "review.md" }));
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[("sequence", json!([{ "name": "one", "task": "task.yaml", "with": { "x": 1 } }]))],
        );
        let error = legacy_err_for(&source);
        assert!(
            matches!(
                &error,
                CompositionError::SequenceTaskOptionInvalid { option, executable: Some(ExecutableField::Task), .. }
                    if option == "with"
            ),
            "got: {error:?}",
        );
    }

    /// A malformed `with` in a `kind: task` file is the `with` family's error,
    /// located at that file's own top-level `with`.
    #[test]
    fn a_task_file_with_a_malformed_with_is_located_at_the_file() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        fs::write(root.join("review.md"), "---\ntitle: t\n---\n\nBody.\n").unwrap();
        write_legacy_yaml(root, "task.yaml", &json!({ "kind": "task", "prompt": "review.md", "with": 42 }));
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[("sequence", json!([{ "name": "one", "task": "task.yaml" }]))],
        );
        let error = legacy_err_for(&source);
        let CompositionError::LifecycleWithNotMapping { source_path, property, path, actual } = &error else {
            panic!("expected LifecycleWithNotMapping, got {error:?}");
        };
        assert!(source_path.ends_with("task.yaml"), "{}", source_path.display());
        assert_eq!((property.as_str(), path.as_str(), actual.as_str()), ("", "with", "number"));
        assert!(error.to_string().starts_with("`with` must be a mapping, got number"), "{error}");
    }

    /// A `kind: task` file must actually declare that kind.
    #[test]
    fn task_file_with_the_wrong_kind_is_rejected() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_legacy_yaml(root, "task.yaml", &json!({ "shell": "echo x" }));
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[("sequence", json!([{ "name": "one", "task": "task.yaml" }]))],
        );
        let error = legacy_err_for(&source);
        assert!(
            matches!(
                &error,
                CompositionError::SequenceReferenceInvalid { problem, .. }
                    if problem.contains("does not declare `kind: task`")
            ),
            "got: {error}",
        );
    }
}

// -- referenced-document lifecycle pre-scan --------------------------------

mod lifecycle_literals {
    use super::*;

    const DEFECT_SAY: &str = "{{ ok ? 'done in {{area}}' : 'failed' }}";

    /// One sequence per reference spelling, each naming a prompt whose
    /// `success.say` nests a span in a literal. The graph resolves the
    /// reference through the request snapshot, so the pre-scan sees exactly
    /// the document execution would compose.
    #[test]
    #[serial_test::serial(file_resolution_snapshot)]
    fn every_reference_spelling_reaches_the_referenced_document() {
        let request = TempDir::new().unwrap();
        let root = dunce::canonicalize(request.path()).unwrap();
        let sequences = root.join("sequences");
        let magic = root.join("magic");
        let package = root.join("package");
        let env_root = root.join("env");
        let nested = sequences.join("nested");
        for dir in [&sequences, &magic, &package, &env_root, &nested] {
            fs::create_dir_all(dir).unwrap();
        }
        let success = json!({ "say": DEFECT_SAY });
        let cases: [(&str, &Path, &str); 6] = [
            ("./nested/explicit.md", &nested, "explicit.md"),
            ("nested/implicit.md", &nested, "implicit.md"),
            ("@magic.md", &magic, "magic.md"),
            ("&root.md", &root, "root.md"),
            ("^package.md", &package, "package.md"),
            ("{{CLAUDINE_PRESCAN_ROOT}}/env.md", &env_root, "env.md"),
        ];
        let snapshot = biscuit_file::FileResolutionContext::from_snapshot(
            &root,
            None,
            std::collections::HashMap::from([(
                "CLAUDINE_PRESCAN_ROOT".to_string(),
                env_root.display().to_string(),
            )]),
        )
        .with_repository_root(root.clone())
        .with_package_area(package.clone())
        .add_magic_path(magic.clone(), biscuit_file::PathPosition::Start);
        // One capture for all six spellings: a full capture probes the host,
        // and the context is not what varies between the cases.
        let context = darkmatter::markdown::compose::ComposeContext::capture_for_dir(&sequences);

        for (reference, dir, file) in cases {
            write_legacy_source(dir, file, &[("success", success.clone())], "Prompt.\n");
            let source = write_legacy_sequence(
                &sequences,
                "seq.yaml",
                &[(
                    "sequence",
                    json!([
                        { "name": "clean", "shell": "true" },
                        { "name": "defect", "prompt": reference },
                    ]),
                )],
            );
            let resolved = load_sequence_fixture(&source).unwrap();
            let plan = resolve_sequence_plan(&resolved, &crate::test_support::context_for(&resolved.resolved_path)).unwrap().unwrap();
            let graph = build_preflight_graph_with_context(
                &plan,
                &resolved,
                context.clone(),
                &snapshot,
            )
            .unwrap_or_else(|error| panic!("{reference}: graph failed: {error}"));

            match graph.validate_prompt_lifecycle_literals() {
                Err(CompositionError::LifecycleNestedSpanInLiteral {
                    source_path,
                    property,
                    nested,
                    ..
                }) => {
                    assert_eq!(
                        source_path,
                        dunce::canonicalize(dir.join(file)).unwrap(),
                        "{reference}"
                    );
                    assert_eq!(property, "success.say.text", "{reference}");
                    assert_eq!(nested, "{{area}}", "{reference}");
                }
                other => panic!("{reference}: expected a nested-span rejection, got {other:?}"),
            }
            fs::remove_file(dir.join(file)).unwrap();
        }
    }

    #[test]
    fn clean_mixed_and_unparseable_documents_are_left_to_their_turn() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_legacy_source(
            root,
            "clean.md",
            &[("success", json!({ "say": "{{ 'done in ' + area }}", "info": "a {{ x ? 'in {{x}}' : 'y' }} b" }))],
            "Prompt.\n",
        );
        // An unparseable lifecycle block is its own turn's error, not the
        // pre-scan's; the nested span beside it is caught there by prepare.
        write_legacy_source(
            root,
            "broken.md",
            &[("success", json!({ "speak": "typo", "say": DEFECT_SAY }))],
            "Prompt.\n",
        );
        let source = write_legacy_sequence(
            root,
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    { "name": "clean", "prompt": "clean.md" },
                    { "name": "broken", "prompt": "broken.md" },
                ]),
            )],
        );
        let graph = legacy_graph_for(&source).unwrap();
        assert_eq!(graph.prompt_documents.len(), 2);
        graph
            .validate_prompt_lifecycle_literals()
            .expect("only a parseable single-pass defect is rejected up front");
    }
}

// -- task position and template approval -----------------------------------

mod template_position {
    use super::*;
    use crate::composition::preflight::resolve_graph_shell_approvals;
    use crate::composition::error::ShellApprovalFailure;
    use crate::harness::shell::ShellApprovalOptions;
    use darkmatter::markdown::compose::shell_expansion::template::{
        ModeRequirement, ShellPreApprovals, TemplateShape,
    };
    use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest, ShellExpansionError};
    use darkmatter::markdown::MarkdownError;

    fn task(graph: &PreflightGraph, step: usize) -> &PreflightTask {
        graph.steps[step].task.as_ref().expect("the step declares a task")
    }

    /// The spec's `build`/`clean` sequence, with `out: dist`.
    fn build_clean(dir: &Path) -> String {
        write_legacy_sequence(
            dir,
            "seq.yaml",
            &[
                ("$schema", json!({ "out": "string -> the build directory" })),
                ("out", json!("dist")),
                (
                    "sequence",
                    json!([
                        { "name": "build", "shell": "just build --out {{ out }}" },
                        { "name": "clean", "shell": "just clean --out {{ out }}/build" },
                    ]),
                ),
            ],
        )
    }

    /// Approve `graph` against the user permissions under `policy`, with no handler:
    /// whatever no rule covers fails as it does without a terminal.
    pub(super) fn approve(graph: &PreflightGraph, policy: &TempDir) -> Result<ShellPreApprovals, CompositionError> {
        let options = ShellApprovalOptions {
            permissions: crate::harness::shell::test_support::user_permissions(policy.path(), &[]),
            ..Default::default()
        };
        resolve_graph_shell_approvals(graph, &options, &|reference| {
            let options = ComposeOptions::new()
                .with_source_file(&reference.path)
                .with_deferred_schema_verdict(true)
                .with_deferred_shell_roots(reference.deferred_shell_roots())
                .with_data_overrides(Value::Object(reference.with.clone()));
            Ok(ComposeRequest::with_context(options, crate::test_support::context_for(&reference.path))
                .unwrap())
        }, None)
        .map(|result| result.approved_commands)
    }

    fn unavailable_command(error: CompositionError) -> String {
        match error {
            CompositionError::ShellApprovalUnavailable {
                command,
                failure: ShellApprovalFailure::NoHandler,
                ..
            } => command,
            other => panic!("expected a no-handler approval failure, got {other:?}"),
        }
    }

    /// An inline prompt document's run composes its `prompt`, so the graph
    /// audit discovers the prompt's command and never its body's: with no
    /// handler, a discovered body command would fail approval.
    #[test]
    fn an_inline_prompt_document_is_audited_on_its_prompt_not_its_body() {
        let dir = TempDir::new().unwrap();
        let policy = TempDir::new().unwrap();
        let step = write_legacy_source(
            dir.path(),
            "step.md",
            &[("prompt", json!("Update the body.\n\n::shell echo from-the-prompt\n"))],
            "# Body\n\n::shell echo from-the-body\n",
        );
        let path = write_legacy_sequence(dir.path(), "seq.yaml", &[("sequence", json!([{ "name": "one", "prompt": step }]))]);
        let graph = legacy_graph_for(&path).unwrap();
        crate::harness::shell::test_support::write_shell_rules(policy.path(), "exact echo from-the-prompt\n");

        let approved = approve(&graph, &policy).expect("the body's command is not part of the run");

        assert!(approved.contains_exact("echo from-the-prompt"), "{approved:?}");
        assert!(!approved.contains_exact("echo from-the-body"), "{approved:?}");
    }

    /// The graph audit's refusal of an inline step's `prompt` command names
    /// the step file and its `prompt` property, not a line of the generated
    /// document the step composes.
    #[test]
    fn an_inline_prompt_step_refusal_names_the_prompt_property() {
        let dir = TempDir::new().unwrap();
        let policy = TempDir::new().unwrap();
        fs::write(
            dir.path().join("step.md"),
            "---\nagent: goose\nprompt: |\n  Update the body.\n\n  ::shell echo unpermitted\n---\n# Body\n",
        )
        .unwrap();
        let path = write_legacy_sequence(dir.path(), "seq.yaml", &[("sequence", json!([{ "name": "one", "prompt": "step.md" }]))]);
        let graph = legacy_graph_for(&path).unwrap();

        let error = approve(&graph, &policy).expect_err("no rule permits the prompt's command");

        let message = error.to_string();
        let CompositionError::ShellApprovalUnavailable { source_file, line, property, .. } = error else {
            panic!("expected an approval refusal, got {error:?}");
        };
        assert_eq!(
            biscuit_file::canonicalize_simplified(&source_file).unwrap(),
            biscuit_file::canonicalize_simplified(&dir.path().join("step.md")).unwrap()
        );
        assert_eq!((line, property.as_deref()), (0, Some("prompt")), "{message}");
        assert!(message.contains("step.md (frontmatter `prompt`)"), "{message}");
    }

    /// The first task's command is approved as its resolved bytes; the second
    /// task's, though `out` is known now, only as its typed shape.
    #[test]
    fn the_first_task_is_resolved_and_a_later_task_is_a_template() {
        let dir = TempDir::new().unwrap();
        let graph = legacy_graph_for(&build_clean(dir.path())).unwrap();

        let build = task(&graph, 0);
        assert_eq!(build.position, TaskPosition::First);
        assert_eq!(
            build.shell_sites[0].mode,
            SiteMode::ResolvedBytes { bytes: "just build --out dist".to_string() }
        );
        let clean = task(&graph, 1);
        assert_eq!(clean.position, TaskPosition::Later);
        assert_eq!(clean.shell_sites[0].mode, SiteMode::Template);
        assert!(!clean.shell_sites[0].reads_late_value(), "`out` is an approval-time value");

        let approved: Vec<&str> = graph.shell_commands.iter().map(|c| c.command.as_str()).collect();
        assert_eq!(approved, vec!["just build --out dist"], "a later task's bytes are never approved");
        let required: Vec<_> = graph.template_candidates.iter().filter(|candidate| candidate.requirement == ModeRequirement::TemplateRequired).collect();
        let [candidate] = required.as_slice() else {
            panic!("one template site: {:?}", graph.template_candidates);
        };
        assert_eq!(candidate.requirement, ModeRequirement::TemplateRequired);
        assert!(!candidate.offered().exact, "a later task is never offered its bytes");
        let view = candidate.approval_view().unwrap();
        assert_eq!(view.display, "just clean --out {{ out: string }}/build");
        assert_eq!(view.shape.canonical_text(), "just clean --out {{ string }}/build");
    }

    /// An `exact` rule for the later task's current bytes does not cover it; a
    /// `template` rule for its shape does, without asking.
    #[test]
    fn an_exact_rule_never_covers_a_later_task_and_a_template_rule_does() {
        let dir = TempDir::new().unwrap();
        let graph = legacy_graph_for(&build_clean(dir.path())).unwrap();

        let policy = TempDir::new().unwrap();
        crate::harness::shell::test_support::write_shell_rules(policy.path(), "exact just build --out dist\nexact just clean --out dist/build\n");
        let error = approve(&graph, &policy).expect_err("the exact rule must not cover the later task");
        assert_eq!(unavailable_command(error), "just clean --out {{ out }}/build");

        crate::harness::shell::test_support::write_shell_rules(policy.path(), "exact just build --out dist\ntemplate just clean --out {{ string }}/build\n");
        let approved = approve(&graph, &policy).unwrap();
        assert!(approved.contains_exact("just build --out dist"));
        assert!(!approved.contains_exact("just clean --out dist/build"));
        let shape = TemplateShape::parse_rule("just clean --out {{ string }}/build").unwrap();
        assert!(approved.contains_template(&shape));
    }

    /// A value that exists at approval is still checked for presence in a
    /// later task: only late values skip the check.
    #[test]
    fn a_missing_approval_time_value_fails_preflight_in_any_task() {
        for step in [0, 1] {
            let dir = TempDir::new().unwrap();
            let mut steps = vec![json!({ "name": "one", "shell": "echo one" })];
            steps.insert(step, json!({ "name": "reader", "shell": "echo {{ absent }}" }));
            let source = write_legacy_sequence(dir.path(), "seq.yaml", &[("sequence", json!(steps))]);
            let error = legacy_err_for(&source);
            let CompositionError::SequenceShellResolution { source: Some(cause), .. } = &error else {
                panic!("step {step}: expected a typed resolution failure, got {error:?}");
            };
            let MarkdownError::ShellExpansion(shell) = cause.as_ref() else {
                panic!("step {step}: expected a shell cause, got {cause:?}");
            };
            assert!(
                matches!(shell.as_ref(), ShellExpansionError::MissingValue { expression, .. } if expression == "absent"),
                "step {step}: {shell:?}"
            );
        }
    }

    /// `err`, `timing`, and `current` are not late values: a command reading
    /// one stays refused, even when it also reads an allowed late root.
    #[test]
    fn forbidden_roots_stay_refused_even_beside_a_late_root() {
        for (command, root) in [
            ("echo {{ err.message }}", "err"),
            ("echo {{ timing.total }}", "timing"),
            ("echo {{ current.branch }}", "current"),
            ("echo {{ last(seq.outputs) }} {{ err.message }}", "err"),
            ("echo {{ last(seq.outputs) || timing.total }}", "timing"),
            ("echo {{ loop.count + current.branch }}", "current"),
        ] {
            let dir = TempDir::new().unwrap();
            let source = write_legacy_sequence(
                dir.path(),
                "seq.yaml",
                &[("sequence", json!([{ "name": "one", "shell": "echo hi" }, { "name": "two", "shell": command }]))],
            );
            let error = legacy_err_for(&source);
            assert!(
                matches!(&error, CompositionError::SequenceShellLateBinding { root: found, .. } if found == root),
                "`{command}` must be refused naming `{root}`; got {error:?}"
            );
        }
    }

    /// Claudine's process IDs are `current` members: a shell reading either
    /// is refused at preflight naming `current`, in the first task, a later
    /// task, beside an allowed late root, and in the sequence's own terminal
    /// event, so no command bytes ever come from them.
    #[test]
    fn process_id_reads_are_refused_like_every_current_read() {
        for member in ["claudine_pid", "agent_pid"] {
            let read = format!("{{{{ current.{member} }}}}");
            let layouts = [
                ("first task", json!({ "sequence": [{ "name": "one", "shell": format!("echo {read}") }] })),
                (
                    "later task",
                    json!({ "sequence": [{ "name": "one", "shell": "echo hi" }, { "name": "two", "shell": format!("echo {read}") }] }),
                ),
                (
                    "beside a late root",
                    json!({ "sequence": [
                        { "name": "one", "shell": "echo hi" },
                        { "name": "two", "shell": format!("echo {{{{ last(seq.outputs) }}}} {read}") },
                    ] }),
                ),
                (
                    "terminal event",
                    json!({
                        "success": [{ "shell": format!("echo {read}") }],
                        "sequence": [{ "name": "one", "shell": "echo hi" }],
                    }),
                ),
            ];
            for (layout, frontmatter) in layouts {
                let dir = TempDir::new().unwrap();
                let entries: Vec<(&str, Value)> =
                    frontmatter.as_object().unwrap().iter().map(|(key, value)| (key.as_str(), value.clone())).collect();
                let source = write_legacy_sequence(dir.path(), "seq.yaml", &entries);
                let error = legacy_err_for(&source);
                assert!(
                    matches!(&error, CompositionError::SequenceShellLateBinding { root, .. } if root == "current"),
                    "{member} in the {layout} must be refused naming `current`; got {error:?}"
                );
            }
        }
    }

    /// Every leg of a first group is first; a `group.*` reader is a template
    /// even there; every leg of a later group is later.
    #[test]
    fn a_first_group_qualifies_with_every_leg_and_group_readers_are_templates() {
        let dir = TempDir::new().unwrap();
        let group = |name: &str| {
            json!({ "name": name, "group": {
                "name": name,
                "execution": "parallel",
                "variables": { "label": "g" },
                "tasks": [
                    { "name": "a", "shell": "echo {{ word }} a" },
                    { "name": "b", "shell": "echo {{ word }} b" },
                    { "name": "reader", "shell": "echo {{ group.label }}" },
                ],
            }})
        };
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[("word", json!("w")), ("sequence", json!([group("first"), group("second")]))],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let legs = |step: usize| match &task(&graph, step).action {
            PreflightAction::Group(group) => group.tasks.clone(),
            other => panic!("expected a group, got {other:?}"),
        };

        let first = legs(0);
        for leg in &first[..2] {
            assert_eq!(leg.position, TaskPosition::First);
            assert!(matches!(leg.shell_sites[0].mode, SiteMode::ResolvedBytes { .. }), "{leg:?}");
        }
        assert_eq!(first[2].position, TaskPosition::First);
        assert_eq!(first[2].shell_sites[0].mode, SiteMode::Template);
        assert!(first[2].shell_sites[0].reads_late_value());

        for leg in legs(1) {
            assert_eq!(leg.position, TaskPosition::Later);
            assert_eq!(leg.shell_sites[0].mode, SiteMode::Template, "{leg:?}");
        }
        let approved: Vec<&str> = graph.shell_commands.iter().map(|c| c.command.as_str()).collect();
        assert_eq!(approved, vec!["echo w a", "echo w b"]);
    }

    /// Position is static: a task after work that runs no shell, or that a
    /// run skips, is still a later task.
    #[test]
    fn a_task_is_later_whatever_runs_before_it() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[
                ("word", json!("w")),
                (
                    "sequence",
                    json!([
                        { "name": "quiet", "side_effect": { "set": { "seen": true } } },
                        { "name": "speaks", "shell": "echo {{ word }}" },
                    ]),
                ),
            ],
        );
        let graph = legacy_graph_for(&source).unwrap();
        assert_eq!(task(&graph, 0).position, TaskPosition::First);
        let speaks = task(&graph, 1);
        assert_eq!(speaks.position, TaskPosition::Later);
        assert_eq!(speaks.shell_sites[0].mode, SiteMode::Template);
        assert!(graph.shell_commands.is_empty());
    }

    /// A step value derived from a late root is late itself, not a missing
    /// approval-time value.
    #[test]
    fn a_value_derived_from_a_late_root_is_late_not_missing() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[
                ("latest", json!("{{ last(seq.outputs) }}")),
                ("again", json!("{{ fm.latest }}")),
                ("sequence", json!([{ "name": "one", "shell": "echo {{ again }}" }])),
            ],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let site = &task(&graph, 0).shell_sites[0];
        assert_eq!(site.mode, SiteMode::Template);
        assert!(site.reads_late_value());
    }

    /// A document property named like a late root, read through `fm.`, is the
    /// document's value and resolves now. (`group`, not `loop`: a sequence
    /// document's root `loop:` is its own loop, not data.)
    #[test]
    fn an_fm_read_of_a_late_root_name_is_a_document_value() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[
                ("outputs_dir", json!("o")),
                ("group", json!({ "max": 1 })),
                ("sequence", json!([{ "name": "one", "shell": "echo {{ fm.group.max }}" }])),
            ],
        );
        let graph = legacy_graph_for(&source).unwrap();
        assert_eq!(
            task(&graph, 0).shell_sites[0].mode,
            SiteMode::ResolvedBytes { bytes: "echo 1".to_string() }
        );
    }

    /// A prompt task's parameter derived from `last(seq.outputs)` is late inside
    /// its document; an approval-time parameter is carried as data, so the
    /// document's command is neither missing a value nor approvable as bytes.
    #[test]
    fn a_late_task_parameter_is_late_in_its_document() {
        let dir = TempDir::new().unwrap();
        write_legacy_source(dir.path(), "doc.md", &[], "::shell echo {{ pkg }} {{ topic }}\n");
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[
                ("title", json!("t")),
                (
                    "sequence",
                    json!([{
                        "name": "one",
                        "prompt": "doc.md",
                        "with": { "pkg": "{{ last(seq.outputs) }}", "topic": "{{ title }}" },
                    }]),
                ),
            ],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let [reference] = graph.prompt_references.as_slice() else {
            panic!("one reference: {:?}", graph.prompt_references);
        };
        assert_eq!(reference.position, TaskPosition::First);
        assert_eq!(reference.deferred_with, vec!["pkg".to_string()]);
        assert_eq!(reference.with.get("topic"), Some(&json!("t")));

        let policy = TempDir::new().unwrap();
        let error = approve(&graph, &policy).expect_err("the late command needs a template approval");
        assert_eq!(unavailable_command(error), "echo {{ pkg }} {{ topic }}");

        crate::harness::shell::test_support::write_shell_rules(policy.path(), "template echo {{ string }} {{ string }}\n");
        approve(&graph, &policy).expect("the template rule covers the document's command");
    }

    /// A later task's document has every command with a placeholder approved
    /// as a template, though its values are known now; the same document as
    /// the first task may run its resolved bytes.
    #[test]
    fn a_later_tasks_document_is_approved_only_by_shape() {
        let dir = TempDir::new().unwrap();
        write_legacy_source(dir.path(), "doc.md", &[], "::shell echo {{ topic }}\n");
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    { "name": "one", "prompt": "doc.md", "with": { "topic": "t" } },
                    { "name": "two", "prompt": "doc.md", "with": { "topic": "t" } },
                ]),
            )],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let positions: Vec<TaskPosition> = graph.prompt_references.iter().map(|r| r.position).collect();
        assert_eq!(positions, vec![TaskPosition::First, TaskPosition::Later]);

        let policy = TempDir::new().unwrap();
        crate::harness::shell::test_support::write_shell_rules(policy.path(), "exact echo t\n");
        let error = approve(&graph, &policy).expect_err("the exact rule covers only the first reference");
        assert_eq!(unavailable_command(error), "echo {{ topic }}");
    }

    /// A stack `set` value written as `$( … )` is collected and approved: the
    /// first task's as its resolved bytes, a later task's by its shape.
    #[test]
    fn stack_set_shell_values_are_collected_and_approved() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[
                ("word", json!("w")),
                (
                    "sequence",
                    json!([
                        {
                            "name": "one",
                            "shell": "echo one",
                            "setup": [{ "when": "false", "then": [{ "set": { "v": "$(git --version {{ word }})" } }] }],
                        },
                        {
                            "name": "two",
                            "shell": "echo two",
                            "teardown": [{ "set": { "v": "$(git --version {{ word }})::ok" } }],
                        },
                    ]),
                ),
            ],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let one = task(&graph, 0);
        assert_eq!(one.approved_set_values.len(), 1);
        assert_eq!(one.approved_set_values[0].key, "v");
        let mut approved: Vec<&str> = graph.shell_commands.iter().map(|c| c.command.as_str()).collect();
        approved.sort_unstable();
        assert_eq!(approved, vec!["echo one", "echo two", "git --version w"]);

        let two = task(&graph, 1);
        assert!(two.approved_set_values.is_empty());
        let site = &two.shell_sites[1];
        assert_eq!(site.kind, ShellSiteKind::SetValue { key: "v".to_string() });
        assert_eq!(site.mode, SiteMode::Template);
        assert_eq!(site.authored, "git --version {{ word }}");
        assert_eq!(
            graph.template_candidates[0].approval_view().unwrap().shape.canonical_text(),
            "git --version {{ string }}"
        );
    }
}

#[test]
fn first_task_shell_template_scripted_choices_persist_and_settle() {
    use darkmatter::markdown::compose::shell_expansion::types::{ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest};
    use crate::harness::shell::ShellApprovalOptions;
    struct Handler(ShellApprovalDecision);
    impl ShellApprovalHandler for Handler {
        fn approve(&self, request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
            assert!(request.offered.exact && request.offered.shape && request.offered.prefix);
            assert_eq!(request.normalized_exact, "git --version hello");
            assert_eq!(request.template.unwrap().display, "git --version {{ word: string }}");
            Ok(self.0.clone())
        }
    }
    let source = TempDir::new().unwrap();
    let path = write_legacy_sequence(source.path(), "seq.yaml", &[("word", json!("hello")), ("sequence", json!([{ "name": "probe", "shell": "git --version {{ word }}" }]))]);
    let graph = legacy_graph_for(&path).unwrap();
    for (decision, row, template_mode) in [
        (ShellApprovalDecision::AllowExactPersist, "exact git --version hello\n", false),
        (ShellApprovalDecision::AllowTemplatePersist, "template git --version {{ string }}\n", true),
        (ShellApprovalDecision::AllowCommandPersist, "prefix git\n", false),
    ] {
        let dir = TempDir::new().unwrap();
        let options = ShellApprovalOptions { permissions: crate::harness::shell::test_support::user_permissions(dir.path(), &[]), approval_handler: Some(Arc::new(Handler(decision))), ..Default::default() };
        crate::composition::preflight::resolve_graph_shell_approvals(&graph, &options, &|_| unreachable!(), None).unwrap();
        assert_eq!(crate::harness::shell::test_support::saved_rules(dir.path()), [row.trim_end()]);
        let mut task = graph.steps[0].task.as_ref().unwrap().clone();
        graph.settle_task_shell_modes(&mut task);
        assert_eq!(task.shell_sites[0].mode == SiteMode::Template, template_mode);
    }
}

mod shell_template_program_approval {
    use super::*;
    use crate::composition::preflight::{PreFlightResult, resolve_graph_shell_approvals, resolve_shell_approvals, resolve_lifecycle_shell_commands};
    use crate::harness::shell::ShellApprovalOptions;
    use darkmatter::markdown::compose::{ComposeOptions, ComposeRequest};
    use darkmatter::markdown::compose::shell_expansion::{ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest};
    use darkmatter::markdown::compose::shell_expansion::template::ShellPreApprovals;
    use std::sync::Mutex;

    struct Handler(ShellApprovalDecision, Mutex<Vec<ShellApprovalRequest>>);
    impl ShellApprovalHandler for Handler {
        fn approve(&self, request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
            assert!(request.offered.exact, "resolved bytes stay approvable");
            assert!(!request.offered.shape && !request.offered.prefix, "program holes cannot grant a shape or prefix: {request:?}");
            self.1.lock().unwrap().push(request);
            Ok(self.0.clone())
        }
    }

    fn check(adapter: &str, event: &str, long: bool, chain: bool) {
        let source = TempDir::new().unwrap();
        let command = if chain { "git --version && {{ tool }} probe" } else { "{{ tool }} probe" };
        let resolved = command.replace("{{ tool }}", "argv-recorder");
        let action = if long { json!({"shell": {"command": command}}) } else { json!({"shell": command}) };
        let event_value = if event == "loop" { json!({"gate": [action]}) } else { json!([action]) };
        let mut fm = vec![("tool", json!("argv-recorder"))];
        if adapter == "standalone" {
            fm.push((event, event_value));
            let path = write_source(source.path(), "prompt.md", &fm, "Body.");
            let source = crate::composition::resolve_fixture_source(&path).unwrap();
            let frontmatter = crate::composition::prepare::frontmatter_to_value(source.markdown.frontmatter());
            let mut lifecycle = crate::composition::lifecycle::parse_lifecycle_config(&frontmatter, &source.resolved_path).unwrap();
            let request = ComposeRequest::with_context(ComposeOptions::new(), crate::test_support::context_for(&source.resolved_path)).unwrap();
            // A restamp of the resolved command must retain its authored program hole.
            for _ in 0..2 {
                resolve_lifecycle_shell_commands(&mut lifecycle, &frontmatter, request.context(), &source.resolved_path,
                    request.resolution_context(), None, crate::composition::lifecycle::bindings::EnclosingLoop::Outside, None).unwrap();
            }
            check_decisions(&resolved, &[], |options| {
                crate::composition::preflight::settle_lifecycle_shell_modes(
                    &lifecycle, &crate::composition::LifecycleSignal::ALL, &ShellPreApprovals::new(),
                );
                resolve_shell_approvals(None, None, options, Some(&lifecycle), Some(&source.resolved_path))
            });
        } else {
            let task = if adapter.contains("prompt") {
                let prompt = write_legacy_source(source.path(), "prompt.md", &[("tool", json!("argv-recorder")), (event, event_value)], "Prompt.");
                json!({"name": "probe", "prompt": prompt})
            } else {
                match event {
                    "primary" => json!({"name": "probe", "shell": command}),
                    stage => json!({"name": "probe", "shell": "echo baseline", stage: [action]}),
                }
            };
            let step = if adapter.starts_with("group") {
                json!({"name": "bundle", "group": {"name": "group", "tasks": [task]}})
            } else {
                task
            };
            fm.push(("sequence", json!([step])));
            let path = write_legacy_sequence(source.path(), "seq.yaml", &fm);
            let graph = legacy_graph_for(&path).unwrap();
            assert_eq!(graph.prompt_references.len(), usize::from(adapter.contains("prompt")));
            let prompt_request = graph.prompt_references.first().map(|reference| {
                ComposeRequest::with_context(
                    ComposeOptions::new().with_source_file(&reference.path)
                        .with_deferred_schema_verdict(true).with_deferred_shell_roots(reference.deferred_shell_roots())
                        .with_data_overrides(Value::Object(reference.with.clone())),
                    crate::test_support::context_for(&reference.path),
                ).unwrap()
            });
            check_decisions(&resolved, &["exact echo baseline"], |options| {
                let result = resolve_graph_shell_approvals(&graph, options, &|_| {
                    Ok(prompt_request.clone().expect("prepared the fixture's only prompt"))
                }, None);
                let approvals = graph.approved_shell_commands().unwrap();
                assert_eq!(approvals.contains_exact(&resolved), result.is_ok());
                result
            });
        }
    }

    fn check_decisions(
        resolved: &str,
        rules: &[&str],
        approve: impl Fn(&ShellApprovalOptions) -> Result<PreFlightResult, CompositionError>,
    ) {
        for decision in [ShellApprovalDecision::AllowCommandPersist, ShellApprovalDecision::AllowTemplatePersist,
            ShellApprovalDecision::AllowExactPersist, ShellApprovalDecision::AllowOnce, ShellApprovalDecision::Deny] {
            // The prepared source is shared. Each decision gets its own policy and cache.
            let dir = TempDir::new().unwrap();
            let handler = Arc::new(Handler(decision.clone(), Mutex::new(Vec::new())));
            let options = ShellApprovalOptions {
                permissions: crate::harness::shell::test_support::user_permissions(dir.path(), rules),
                approval_handler: Some(handler.clone()),
                ..Default::default()
            };
            let result = approve(&options);
            let requests = handler.1.lock().unwrap();
            assert_eq!(requests.len(), 1, "{decision:?}: {result:?}");
            assert_eq!(requests[0].normalized_exact, resolved);
            let allowed = matches!(decision, ShellApprovalDecision::AllowExactPersist | ShellApprovalDecision::AllowOnce);
            assert_eq!(result.is_ok(), allowed, "{decision:?}: {result:?}");
            if let Ok(approved) = &result {
                assert!(approved.approved_commands.contains_exact(resolved));
                assert_eq!(approved.approved_commands.templates().count(), 0);
            }
            let mut expected_rules = rules.iter().map(|rule| (*rule).to_string()).collect::<Vec<_>>();
            if decision == ShellApprovalDecision::AllowExactPersist {
                expected_rules.push(format!("exact {resolved}"));
            }
            assert_eq!(crate::harness::shell::test_support::saved_rules(dir.path()), expected_rules, "{decision:?}");
        }
    }

    fn boundary_choice(command: &str, shape: bool) {
        struct BoundaryHandler(bool, Mutex<Vec<ShellApprovalRequest>>);
        impl ShellApprovalHandler for BoundaryHandler {
            fn approve(&self, request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
                assert!(request.offered.exact);
                assert_eq!(request.offered.shape, self.0);
                assert!(!request.offered.prefix, "variable native-shell program: {request:?}");
                self.1.lock().unwrap().push(request);
                Ok(ShellApprovalDecision::AllowCommandPersist)
            }
        }
        let dir = TempDir::new().unwrap();
        let path = write_legacy_source(dir.path(), "prompt.md", &[
            ("tool", json!("argv-recorder")),
            ("start", json!([{"shell": command}])),
        ], "Body.");
        let source = crate::composition::resolve_fixture_source(&path).unwrap();
        let frontmatter = crate::composition::prepare::frontmatter_to_value(source.markdown.frontmatter());
        let mut lifecycle = crate::composition::lifecycle::parse_lifecycle_config(&frontmatter, &source.resolved_path).unwrap();
        let request = ComposeRequest::with_context(ComposeOptions::new(), crate::test_support::context_for(&source.resolved_path)).unwrap();
        resolve_lifecycle_shell_commands(&mut lifecycle, &frontmatter, request.context(), &source.resolved_path,
            request.resolution_context(), None, crate::composition::lifecycle::bindings::EnclosingLoop::Outside, None).unwrap();
        let handler = Arc::new(BoundaryHandler(shape, Mutex::new(Vec::new())));
        let options = ShellApprovalOptions { permissions: crate::harness::shell::test_support::user_permissions(dir.path(), &[]), approval_handler: Some(handler.clone()), ..Default::default() };
        let result = resolve_shell_approvals(None, None, &options, Some(&lifecycle), Some(&source.resolved_path));
        assert!(result.is_err(), "unoffered program approval must fail: {result:?}");
        assert_eq!(handler.1.lock().unwrap().len(), 1, "must reach authored site approval");
        assert!(crate::harness::shell::test_support::saved_rules(dir.path()).is_empty(), "no grant persisted");
    }

    macro_rules! boundary_cases {
        ($group:ident, $shape:literal, $($name:ident => $command:literal),+ $(,)?) => {
            mod $group {
                use super::*;
                $(
                    #[test]
                    fn $name() {
                        boundary_choice($command, $shape);
                    }
                )+
            }
        };
    }

    boundary_cases!(leading_curated_redirects_withdraw_program_choice, false,
        stdout_file => "> /dev/null {{ tool }} probe",
        stderr_file => "2> /dev/null {{ tool }} probe",
        stdout_to_stderr => ">&2 {{ tool }} probe",
        stderr_to_stdout => "2>&1 {{ tool }} probe",
    );
    boundary_cases!(native_shell_line_boundaries_withdraw_program_choice, true,
        lf => "git --version\n{{ tool }} probe",
        crlf => "git --version\r\n{{ tool }} probe",
        lf_stdout_file => "git --version\n> /dev/null {{ tool }} probe",
        crlf_stderr_file => "git --version\r\n2> /dev/null {{ tool }} probe",
        lf_stdout_to_stderr => "git --version\n>&2 {{ tool }} probe",
        crlf_stderr_to_stdout => "git --version\r\n2>&1 {{ tool }} probe",
    );

    macro_rules! cases {
        ($name:ident, $adapter:literal, $event:literal) => {
            mod $name {
                use super::*;
                #[test] fn short_program() { check($adapter, $event, false, false); }
                #[test] fn long_program() { check($adapter, $event, true, false); }
                #[test] fn short_chain() { check($adapter, $event, false, true); }
                #[test] fn long_chain() { check($adapter, $event, true, true); }
            }
        };
    }
    cases!(first_primary, "first", "primary");
    cases!(first_setup, "first", "setup");
    cases!(first_teardown, "first", "teardown");
    cases!(group_primary, "group", "primary");
    cases!(group_setup, "group", "setup");
    cases!(group_teardown, "group", "teardown");
    cases!(prompt_start, "prompt", "start");
    cases!(prompt_success, "prompt", "success");
    cases!(prompt_finalize, "prompt", "finalize");
    cases!(prompt_failure, "prompt", "failure");
    cases!(prompt_blocked, "prompt", "blocked");
    cases!(prompt_loop, "prompt", "loop");
    cases!(group_prompt_start, "group_prompt", "start");
    cases!(group_prompt_success, "group_prompt", "success");
    cases!(group_prompt_finalize, "group_prompt", "finalize");
    cases!(group_prompt_failure, "group_prompt", "failure");
    cases!(group_prompt_blocked, "group_prompt", "blocked");
    cases!(group_prompt_loop, "group_prompt", "loop");
    cases!(standalone_start, "standalone", "start");
    cases!(standalone_success, "standalone", "success");
    cases!(standalone_finalize, "standalone", "finalize");
    cases!(standalone_failure, "standalone", "failure");
    cases!(standalone_blocked, "standalone", "blocked");
    cases!(standalone_loop, "standalone", "loop");
}

mod container_grammar {
    use super::*;

    #[test]
    fn group_fields_matrix() {
        let dir = TempDir::new().unwrap();
        let control = json!({"name":"work", "tasks":[{"name":"leg", "shell":"echo untouched"}]});
        let cases = [
            ("tasks", Value::Null, false), ("tasks", json!(123), false),
            ("tasks", json!([{"name":"leg", "shell":"echo untouched"}, 123]), false),
            ("tasks", json!([123]), false), ("tasks", json!([]), false),
            ("fail_fast", json!(true), true), ("fail_fast", json!(false), true),
            ("fail_fast", Value::Null, false), ("fail_fast", json!("true"), false),
            ("fail_fast", json!(123), false), ("variables", json!({}), true),
            ("variables", Value::Null, false), ("variables", json!(123), false),
        ];
        for (key, value, valid) in cases {
            let mut group = control.clone(); group[key] = value.clone();
            let path = write_parser_sequence(dir.path(), "seq.yaml", &[("sequence", json!([{"name":"work", "group": group}]))]);
            assert_eq!(graph_for(&path).is_ok(), valid, "{key}={value}");
        }
        for key in ["legs", "succeeded", "failed", "cancelled"] {
            let mut group = control.clone(); group["variables"] = json!({key: "reserved"});
            let path = write_parser_sequence(dir.path(), "seq.yaml", &[("sequence", json!([{"name":"work", "group": group}]))]);
            assert!(err_for(&path).to_string().contains(key));
        }
    }

    #[test]
    fn group_legs_require_unique_nonempty_names_and_execution_is_removed() {
        let dir = TempDir::new().unwrap();
        for tasks in [json!([{"shell":"untouched"}]), json!([{"name":"", "shell":"untouched"}]), json!([{"name":null, "shell":"untouched"}]), json!([{"name":123, "shell":"untouched"}]), json!([{"name":"same", "shell":"untouched"}, {"name":"same", "shell":"untouched"}])] {
            let path = write_parser_sequence(dir.path(), "seq.yaml", &[("sequence", json!([{"name":"work", "group":{"name":"bundle", "tasks":tasks}}]))]);
            assert!(err_for(&path).to_string().contains("bundle"));
        }
        for execution in [Value::Null, json!("parallel"), json!("serial"), json!(123)] {
            let path = write_parser_sequence(dir.path(), "seq.yaml", &[("sequence", json!([{"name":"work", "group":{"name":"bundle", "execution":execution, "tasks":[{"name":"leg", "shell":"untouched"}]}}]))]);
            assert!(matches!(err_for(&path), CompositionError::RemovedGrammar {..}));
        }
    }
}

mod container_yaml_matrix {
    use super::*;

    #[test]
    fn group_and_catalog_file_fields_matrix() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let control = "tasks: [{name: leg, shell: echo untouched}]\n";
        // Optional fields are absent in the control. Variables deliberately
        // allow arbitrary JSON values, so element-type rejection is inapplicable.
        let fields = [
            ("tasks", "null", false), ("tasks", "123", false),
            ("tasks", "[{name: leg, shell: echo untouched}, 123]", false),
            ("tasks", "[123]", false), ("tasks", "[]", false),
            ("tasks", "[", false),
            ("fail_fast", "true", true), ("fail_fast", "false", true),
            ("fail_fast", "null", false), ("fail_fast", "'false'", false),
            ("fail_fast", "'true'", false), ("fail_fast", "123", false),
            ("fail_fast", "[]", false), ("fail_fast", "[", false),
            ("variables", "{}", true), ("variables", "null", false),
            ("variables", "123", false), ("variables", "[]", false),
            ("variables", "{", false),
            ("variables", "{sample: [a, 123]}", true),
            ("variables", "{sample: [123]}", true),
            ("variables", "{sample: null}", true),
            ("variables", "{sample: '123'}", true),
            ("variables", "{legs: reserved}", false),
            ("variables", "{succeeded: reserved}", false),
            ("variables", "{failed: reserved}", false),
            ("variables", "{cancelled: reserved}", false),
            ("cancelled", "[]", true), ("cancelled", "null", false),
            ("cancelled", "123", false), ("cancelled", "[123]", false),
            ("cancelled", "[{warn: good}, 123]", false),
            ("cancelled", "[", false),
        ];
        let mut cases = vec![("control".to_owned(), control.to_owned(), true),
            ("tasks absent".into(), String::new(), false)];
        for (field, value, valid) in fields {
            let replacement = format!("{field}: {value}\n");
            let yaml = if field == "tasks" {replacement} else {format!("{control}{replacement}")};
            cases.push((format!("{field}={value}"), yaml, valid));
        }
        for (field, value) in [("tasks", "[]"), ("variables", "{}"), ("fail_fast", "true"), ("cancelled", "[]")] {
            let yaml = if field == "tasks" {format!("tasks: []\n{control}")}
                else {format!("{control}{field}: {value}\n{field}: {value}\n")};
            cases.push((format!("duplicate {field}"), yaml, false));
        }
        for (label, from, to) in [
            ("leg name absent", "name: leg, ", ""),
            ("leg name empty", "name: leg", "name: ''"),
            ("leg name null", "name: leg", "name: null"),
            ("leg name wrong type", "name: leg", "name: 123"),
            ("leg name duplicate", "name: leg", "name: leg, name: other"),
            ("leg name invalid", "name: leg", "name: ["),
            ("leg name nonunique", "{name: leg, shell: echo untouched}", "{name: leg, shell: echo untouched}, {name: leg, shell: echo untouched}"),
        ] {
            cases.push((label.into(), control.replacen(from, to, 1), false));
        }
        cases.push(("invalid trailing content".into(), format!("{control}invalid: [\n"), false));
        for catalog in [false, true] {
            for (label, yaml, valid) in &cases {
                let document = if catalog {
                    format!("kind: group-catalog\ngroups:\n  - name: bundle\n{}", yaml.lines().map(|line| format!("    {line}\n")).collect::<String>())
                } else { format!("kind: group\nname: bundle\n{yaml}") };
                fs::write(root.join("group.yaml"), document).unwrap();
                let reference = if catalog {"bundle@group.yaml"} else {"group.yaml"};
                let path = write_sequence_fixture(root, "seq.yaml", &[("sequence", json!([{"name":"work", "group":reference}]))]);
                let result = graph_for(&path);
                assert_eq!(result.is_ok(), *valid, "catalog={catalog}: {label}: {yaml}: {result:?}");
                if let Ok(graph) = result {
                    let PreflightAction::Group(group) = &graph.steps[0].task.as_ref().unwrap().action else { panic!("expected group") };
                    assert_eq!(group.execution, GroupExecution::Parallel);
                    assert_eq!(group.tasks.len(), 1);
                    assert_eq!(group.fail_fast, label != "fail_fast=false");
                    assert_eq!(group.lifecycle.cancelled_declared, label == "cancelled=[]");
                    assert_eq!(group.lifecycle.clone().cancelled_declared, group.lifecycle.cancelled_declared);
                    assert_eq!(group.tasks[0].name.as_deref(), Some("leg"));
                    if label.starts_with("variables={sample:") {
                        assert!(group.variables.contains_key("sample"));
                    } else { assert!(group.variables.is_empty()); }
                    assert_eq!(graph.steps.len(), 1);
                }
            }
        }
    }
}

mod nesting {
    use super::*;

    #[test]
    fn inline_sequence_preflight_preserves_nested_positions_and_duplicates() {
        let dir = TempDir::new().unwrap();
        let path = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([
            {"name":"outer","sequence":[
                {"name":"same","shell":"echo first"},
                {"name":"same","shell":"echo second"}
            ]}
        ]))]);
        let graph = graph_for(&path).unwrap();
        let PreflightAction::Sequence(inner) = &graph.steps[0].task.as_ref().unwrap().action else { panic!("nested sequence") };
        assert_eq!(inner.steps.iter().map(|step| step.id.as_str()).collect::<Vec<_>>(), ["same", "same-2"]);
        assert_eq!(inner.steps[0].task.as_ref().unwrap().position, TaskPosition::First);
        assert_eq!(inner.steps[1].task.as_ref().unwrap().position, TaskPosition::Later);
        assert_eq!(graph.shell_commands.iter().map(|command| command.command.as_str()).collect::<Vec<_>>(), ["echo first", "echo second"]);
    }

    #[test]
    fn referenced_sequence_suffix_and_origin_are_preserved() {
        let dir = TempDir::new().unwrap();
        fs::create_dir(dir.path().join("nested")).unwrap();
        write_yaml(&dir.path().join("nested"), "steps.json", &json!({"rows":[{"title":"child","shell":"echo child"}]}));
        let path = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([
            {"name":"outer","sequence":"nested/steps.json -> rows ::name(title)"}
        ]))]);
        let graph = graph_for(&path).unwrap();
        let PreflightAction::Sequence(inner) = &graph.steps[0].task.as_ref().unwrap().action else { panic!("nested sequence") };
        assert_eq!(inner.steps[0].name, "child");
        assert_eq!(inner.steps[0].task.as_ref().unwrap().origin_path, biscuit_file::canonicalize_simplified(&dir.path().join("nested/steps.json")).unwrap());
    }

    #[test]
    fn sequence_reference_cycle_reports_the_active_chain() {
        let dir = TempDir::new().unwrap();
        write_yaml(dir.path(), "a.json", &json!({"sequence":[{"name":"b","sequence":"b.json"}]}));
        write_yaml(dir.path(), "b.json", &json!({"sequence":[{"name":"a","sequence":"a.json"}]}));
        let path = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([{"name":"a","sequence":"a.json"}]))]);
        let CompositionError::SequenceReferenceCycle { chain, .. } = err_for(&path) else { panic!("cycle diagnostic") };
        assert_eq!(chain.iter().map(|path| path.file_name().unwrap().to_str().unwrap()).collect::<Vec<_>>(), ["root.yaml", "a.json", "b.json", "a.json"]);
    }
}

mod phase7 {
    use super::*;

    #[test]
    fn distinct_groups_in_one_active_catalog_are_legal() {
        let dir = TempDir::new().unwrap();
        write_yaml(dir.path(), "catalog.json", &json!({"kind":"group-catalog", "groups":[
            {"name":"outer","tasks":[{"name":"inner","group":"inner@catalog.json"}]},
            {"name":"inner","tasks":[{"name":"leaf","shell":"echo safe"}]}
        ]}));
        let path = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([{ "name":"root", "group":"outer@catalog.json" }]))]);
        let graph = graph_for(&path).unwrap();
        assert_eq!(graph.shell_commands[0].command, "echo safe");
    }

    #[test]
    fn mixed_reference_cycle_names_every_active_reference() {
        let dir = TempDir::new().unwrap();
        write_yaml(dir.path(), "inner.json", &json!({"sequence":[{"name":"task","task":"task.json"}]}));
        write_yaml(dir.path(), "task.json", &json!({"kind":"task","group":"checks@catalog.json"}));
        write_yaml(dir.path(), "catalog.json", &json!({"kind":"group-catalog","groups":[
            {"name":"checks","tasks":[{"name":"back","sequence":"inner.json"}]}
        ]}));
        let path = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([{ "name":"inner", "sequence":"inner.json" }]))]);
        let CompositionError::SequenceReferenceCycle { chain, .. } = err_for(&path) else { panic!("cycle diagnostic") };
        assert_eq!(chain.iter().map(|path| path.file_name().unwrap().to_str().unwrap()).collect::<Vec<_>>(),
            ["root.yaml", "inner.json", "task.json", "catalog.json#checks", "inner.json"]);
    }

    #[test]
    fn sequence_reuse_is_legal_and_only_all_first_descendants_offer_bytes() {
        let dir = TempDir::new().unwrap();
        // The referenced document declares the value its commands read.
        write_yaml(dir.path(), "inner.json", &json!({"value":"early","sequence":[
            {"name":"first","sequence":[{"name":"leaf","shell":"echo {{ value }}"}]},
            {"name":"second","shell":"echo {{ value }}"}
        ]}));
        let path = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([
            {"name":"one","sequence":"inner.json"}, {"name":"two","sequence":"inner.json"}
        ]))]);
        let graph = graph_for(&path).unwrap();
        assert_eq!(graph.template_candidates.iter().map(|candidate| candidate.resolved.is_some()).collect::<Vec<_>>(),
            [true, false, false, false]);
        assert_eq!(graph.steps.len(), 2);
    }

    /// A referenced sequence's shells read its own authored value over the
    /// caller's, the caller's where it leaves the key unset, and the task's
    /// `with:` value over both.
    #[test]
    fn referenced_sequence_shells_use_their_own_value_then_the_callers() {
        let child = |value: Option<&str>| {
            let mut child = json!({"start":[{"shell":"echo {{ value }}"}], "sequence":[{"name":"leaf","shell":"echo {{ value }}-leaf"}]});
            if let Some(value) = value { child["value"] = json!(value); }
            child
        };
        let commands = |child: Value, with: Option<Value>| {
            let dir = TempDir::new().unwrap();
            write_yaml(dir.path(), "child.json", &child);
            let mut call = json!({"name":"child","sequence":"child.json"});
            if let Some(with) = with { call["with"] = with; }
            let path = write_sequence_fixture(dir.path(), "root.yaml", &[("value", json!("caller")), ("sequence", json!([
                call, {"name":"after","shell":"echo {{ value }}-after"}
            ]))]);
            let graph = graph_for(&path).unwrap();
            let authored = match &graph.steps[0].task.as_ref().unwrap().action {
                PreflightAction::Sequence(sequence) => sequence.frontmatter.as_ref().and_then(|fm| fm.get("value")).cloned(),
                _ => panic!("a sequence"),
            };
            (graph.shell_commands.iter().map(|command| command.command.clone()).collect::<Vec<_>>(), authored)
        };
        // The root's later step offers only a template in every case.
        let (own, authored) = commands(child(Some("child")), None);
        assert_eq!(own, ["echo child", "echo child-leaf"], "the child's authored value wins");
        assert_eq!(authored, Some(json!("child")));
        let (inherited, _) = commands(child(None), None);
        assert_eq!(inherited, ["echo caller", "echo caller-leaf"], "an unset key inherits the caller's value");
        let (forced, _) = commands(child(Some("child")), Some(json!({"value": "{{ value }}"})));
        assert_eq!(forced, ["echo caller", "echo caller-leaf"], "`with:` forces the caller's value");
    }

    #[test]
    fn nested_inline_write_back_collision_is_rejected() {
        let dir = TempDir::new().unwrap();
        write_source(dir.path(), "write.md", &[("prompt", json!("write"))], "body");
        let path = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([
            {"name":"parallel","group":{"tasks":[
                {"name":"a","sequence":[{"name":"write","prompt":"write.md"}]},
                {"name":"b","sequence":[{"name":"nested","sequence":[{"name":"write","prompt":"write.md"}]}]}
            ]}}
        ]))]);
        let CompositionError::SequenceWriteBackCollision { first, second, target, .. } = err_for(&path) else { panic!("collision diagnostic") };
        assert_eq!((first.as_str(), second.as_str()), ("a", "b"));
        assert_eq!(target.file_name().unwrap(), "write.md");
    }

    #[test]
    fn container_shell_discovery_walks_both_branches_and_shell_values() {
        let dir = TempDir::new().unwrap();
        let path = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([
            {"name":"nested","sequence":[], "success":[
                {"when":"false","then":[{"shell":{"command":"echo then","on_error":"warning"}}],"else":[{"shell":"echo else"}]},
                {"set":{"captured":"$(echo captured)"}}
            ]}
        ]))]);
        let graph = graph_for(&path).unwrap();
        let commands: Vec<_> = graph.shell_commands.iter().map(|command| command.command.as_str()).collect();
        assert_eq!(commands, ["echo then", "echo else", "echo captured"]);
    }

    #[test]
    fn container_shells_refuse_unavailable_roots_even_beside_late_values() {
        let dir = TempDir::new().unwrap();
        for root in ["err.message", "timing.total", "current.model"] {
            let path = write_sequence_fixture(dir.path(), "root.yaml", &[("sequence", json!([
                {"name":"nested","sequence":[],"finalize":[{"shell":format!("echo {{{{ {root} }}}} {{{{ seq.outputs }}}}")}]}
            ]))]);
            assert!(matches!(err_for(&path), CompositionError::SequenceShellLateBinding {..}), "{root}");
        }
    }

    #[test]
    fn container_events_are_discovered_and_terminal_commands_require_templates() {
        let dir = TempDir::new().unwrap();
        let path = write_sequence_fixture(dir.path(), "root.yaml", &[("value", json!("early")), ("sequence", json!([
            {"name":"group","group":{"name":"checks", "finalize":[{"shell":"echo {{ value }}"}],
                "tasks":[{"name":"a","shell":"echo {{ value }}"},{"name":"b","shell":"echo {{ group.label }}"}],
                "variables":{"label":"label"}}}
        ]))]);
        let graph = graph_for(&path).unwrap();
        let candidates = &graph.template_candidates;
        assert_eq!(candidates.len(), 3);
        let terminal = candidates.iter().find(|candidate| format!("{:?}", candidate.site.origin).contains("finalize")).unwrap();
        assert_eq!(terminal.requirement, ModeRequirement::TemplateRequired);
        assert!(candidates.iter().any(|candidate| candidate.authored() == Some("echo {{ value }}") && candidate.resolved.is_some()));
        assert!(candidates.iter().any(|candidate| candidate.authored() == Some("echo {{ group.label }}") && candidate.resolved.is_none()));
    }
}

mod task_guards {
    //! A task's `when:` narrows the values the sequence evaluates for that
    //! task — its `shell:` command and its `with:` — and nothing else.

    use super::*;
    use darkmatter::markdown::compose::shell_expansion::template::{HoleTiming, ModeRequirement};

    pub(super) fn task(graph: &PreflightGraph, step: usize) -> &PreflightTask {
        graph.steps[step].task.as_ref().expect("the step declares a task")
    }

    /// The `(expression, guard label, late roots)` of each `Guarded` hole of
    /// the task's first site.
    pub(super) fn guarded_holes(task: &PreflightTask) -> Vec<(String, String, Vec<String>)> {
        task.shell_sites[0]
            .template
            .as_ref()
            .expect("a typed site")
            .placeholders()
            .filter_map(|placeholder| match &placeholder.timing {
                HoleTiming::Guarded { guard, roots } => {
                    Some((placeholder.expression.clone(), guard.label().to_string(), roots.clone()))
                }
                _ => None,
            })
            .collect()
    }

    pub(super) fn sequence(dir: &Path, steps: Value) -> String {
        write_sequence_fixture(dir, "seq.yaml", &[("sequence", steps)])
    }

    pub(super) fn missing_value(error: CompositionError) -> String {
        match &error {
            CompositionError::SequenceShellResolution { message, .. } if message.contains("which is missing") => {
                message.clone()
            }
            other => panic!("expected a missing-value refusal, got {other:?}"),
        }
    }

    #[test]
    fn a_guard_proven_missing_value_waits_for_the_tasks_template() {
        let dir = TempDir::new().unwrap();
        let source = sequence(dir.path(), json!([{ "name": "commit", "when": "msg", "shell": "git commit -m {{ msg }}" }]));

        let graph = graph_for(&source).expect("the guard proves `msg` present when the task runs");

        let task = task(&graph, 0);
        assert_eq!(task.shell_sites[0].mode, SiteMode::Template);
        assert_eq!(guarded_holes(task), vec![("msg".to_string(), "tasks[0].when".to_string(), Vec::new())]);
        assert!(graph.shell_commands.is_empty(), "no bytes stand in for the missing value");
        assert_eq!(graph.template_candidates[0].requirement, ModeRequirement::TemplateRequired);
    }

    #[test]
    fn the_same_command_without_a_guard_still_fails_preflight() {
        let dir = TempDir::new().unwrap();
        let source = sequence(dir.path(), json!([{ "name": "commit", "shell": "git commit -m {{ msg }}" }]));
        missing_value(err_for(&source));
    }

    #[test]
    fn a_guard_on_one_value_does_not_defer_another() {
        let dir = TempDir::new().unwrap();
        let source = sequence(dir.path(), json!([{ "name": "one", "when": "x", "shell": "tool {{ x }} {{ y }}" }]));
        let message = missing_value(err_for(&source));
        assert!(message.contains("`y`"), "{message}");
    }

    #[test]
    fn a_guarded_late_value_is_left_to_its_command_not_the_step_barrier() {
        let dir = TempDir::new().unwrap();
        let source = sequence(
            dir.path(),
            json!([
                { "name": "guarded", "when": "seq.outputs[3]", "shell": "tool {{ seq.outputs[3] }}" },
                { "name": "plain", "shell": "tool {{ seq.outputs[3] }}" },
            ]),
        );

        let graph = graph_for(&source).unwrap();

        let guarded = task(&graph, 0);
        assert_eq!(
            guarded_holes(guarded),
            vec![("seq.outputs[3]".to_string(), "tasks[0].when".to_string(), vec!["seq".to_string()])]
        );
        assert!(!guarded.shell_sites[0].reads_late_value());
        assert_eq!(guarded.late_sites().count(), 0, "the barrier reads nothing for the guarded task");
        let plain = task(&graph, 1);
        assert!(plain.shell_sites[0].reads_late_value(), "an unguarded late value keeps its barrier");
        assert_eq!(plain.late_sites().count(), 1);
    }

    #[test]
    fn a_referencing_guard_narrows_the_referenced_tasks_command() {
        let dir = TempDir::new().unwrap();
        write_yaml(dir.path(), "task.yaml", &json!({ "kind": "task", "shell": "tool {{ msg }}" }));
        let source = sequence(dir.path(), json!([{ "name": "one", "when": "msg", "task": "task.yaml" }]));

        let graph = graph_for(&source).expect("the reference's guard decides whether the task runs");

        let task = task(&graph, 0);
        assert_eq!(task.when.as_deref(), Some("msg"));
        assert_eq!(guarded_holes(task), vec![("msg".to_string(), "tasks[0].when".to_string(), Vec::new())]);
    }

    #[test]
    fn a_guarded_with_value_that_is_missing_now_is_late_for_the_document() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("doc.md"), "---\ntitle: t\n---\n\nBody.\n").unwrap();
        let guarded = sequence(
            dir.path(),
            json!([{ "name": "one", "when": "msg", "prompt": "doc.md", "with": { "message": "{{ msg }}", "other": "{{ y }}" } }]),
        );

        let graph = graph_for(&guarded).unwrap();

        let reference = &graph.prompt_references[0];
        assert_eq!(reference.deferred_with, vec!["message".to_string()]);
        assert_eq!(reference.with.get("other"), Some(&Value::Null), "an unguarded value is still read now");

        let unguarded = sequence(
            dir.path(),
            json!([{ "name": "one", "prompt": "doc.md", "with": { "message": "{{ msg }}" } }]),
        );
        let graph = graph_for(&unguarded).unwrap();
        assert!(graph.prompt_references[0].deferred_with.is_empty());
        assert_eq!(graph.prompt_references[0].with.get("message"), Some(&Value::Null));
    }

    /// A guard naming a `with:` key reads the caller's bindings, where that
    /// key is not yet bound: it proves nothing about the value the key gets.
    #[test]
    fn a_tasks_own_with_value_cannot_prove_its_guard() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("doc.md"), "---\ntitle: t\n---\n\nBody.\n").unwrap();
        let source = sequence(
            dir.path(),
            json!([{ "name": "one", "when": "message", "prompt": "doc.md", "with": { "message": "{{ msg }}" } }]),
        );

        let graph = graph_for(&source).unwrap();

        let reference = &graph.prompt_references[0];
        assert!(reference.deferred_with.is_empty(), "{:?}", reference.deferred_with);
        assert_eq!(reference.with.get("message"), Some(&Value::Null), "the value is read now");
    }

    /// The referenced document has its own scope: the caller's `when: msg`
    /// does not prove `msg` for the document's unguarded command.
    #[test]
    fn a_callers_guard_does_not_narrow_the_referenced_document() {
        let dir = TempDir::new().unwrap();
        for (row, document) in [
            ("lifecycle", "---\nstart:\n    - shell: tool {{ msg }}\n---\n\nBody.\n"),
            ("body", "---\ntitle: t\n---\n\n::shell tool {{ msg }}\n"),
        ] {
            fs::write(dir.path().join("doc.md"), document).unwrap();
            let source = sequence(dir.path(), json!([{ "name": "one", "when": "msg", "prompt": "doc.md" }]));
            let graph = graph_for(&source).expect("the graph reads no document command");
            assert!(graph.prompt_references[0].deferred_with.is_empty(), "{row}");

            let policy = TempDir::new().unwrap();
            crate::harness::shell::test_support::write_shell_rules(policy.path(), "template tool {{ string }}\n");
            let error = super::template_position::approve(&graph, &policy).expect_err(row);

            let message = error.to_string();
            assert!(message.contains("msg") && message.contains("which is missing"), "{row}: {message}");
        }
    }
}

mod scope_site_conformance {
    //! The sequence cells of the type-scope conformance matrix
    //! (`lifecycle/executor/tests/scope_site_conformance.rs`), each named
    //! `{site}_{case}` after its row there.

    use super::task_guards::{guarded_holes, missing_value, sequence, task};
    use super::*;
    use darkmatter::markdown::compose::shell_expansion::template::{ApprovalType, ModeRequirement};

    fn shell_task(guard: &str, command: &str) -> Value {
        json!([{ "name": "one", "when": guard, "shell": command }])
    }

    fn with_task(guard: &str, with: Value) -> Value {
        json!([{ "name": "one", "when": guard, "prompt": "doc.md", "with": with }])
    }

    fn graph(steps: Value) -> Result<PreflightGraph, CompositionError> {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("doc.md"), "---\ntitle: t\n---\n\nBody.\n").unwrap();
        graph_for(&sequence(dir.path(), steps))
    }

    /// Preflight accepts the first task's command as a template and marks
    /// exactly `expressions` as guarded.
    fn assert_shell_guarded(steps: Value, expressions: &[&str]) {
        let graph = graph(steps.clone()).unwrap_or_else(|error| panic!("preflight refused {steps}: {error}"));
        let task = task(&graph, 0);
        assert_eq!(task.shell_sites[0].mode, SiteMode::Template, "{steps}");
        let mut holes: Vec<String> = guarded_holes(task).into_iter().map(|(expression, ..)| expression).collect();
        holes.sort();
        assert_eq!(holes, expressions, "{steps}");
        assert!(graph.shell_commands.is_empty(), "no bytes stand in for a missing value");
        assert_eq!(graph.template_candidates[0].requirement, ModeRequirement::TemplateRequired);
    }

    fn assert_shell_missing(steps: Value, expression: &str) {
        let message = missing_value(graph(steps.clone()).expect_err("a missing value no guard proves"));
        assert!(message.contains(&format!("`{expression}`")), "{steps}: {message}");
    }

    /// The `with:` keys of the first reference left late for the document,
    /// and the values read now.
    fn with_outcome(steps: Value) -> (Vec<String>, Map<String, Value>) {
        let graph = graph(steps.clone()).unwrap_or_else(|error| panic!("preflight refused {steps}: {error}"));
        let reference = &graph.prompt_references[0];
        let mut late = reference.deferred_with.clone();
        late.sort();
        (late, reference.with.clone())
    }

    fn assert_with_late(steps: Value, keys: &[&str]) {
        assert_eq!(with_outcome(steps.clone()).0, keys, "{steps}");
    }

    /// No guard proves `message`: it is read now, as `null`.
    fn assert_with_read_now(steps: Value) {
        let (late, with) = with_outcome(steps.clone());
        assert!(late.is_empty(), "{steps}: {late:?}");
        assert_eq!(with.get("message"), Some(&Value::Null), "{steps}");
    }

    fn message(value: &str) -> Value {
        json!({ "message": value })
    }

    #[test]
    fn sequence_task_shell_negated_guard() {
        assert_shell_missing(shell_task("!msg", "tool {{ msg }}"), "msg");
    }

    #[test]
    fn sequence_task_shell_and_operands() {
        assert_shell_guarded(shell_task("a && b", "tool {{ a }} {{ b }}"), &["a", "b"]);
    }

    #[test]
    fn sequence_task_shell_or_join() {
        assert_shell_missing(shell_task("a || b", "tool {{ a }}"), "a");
    }

    #[test]
    fn sequence_task_shell_bare_and_fm_alias() {
        assert_shell_guarded(shell_task("fm.msg", "tool {{ msg }}"), &["msg"]);
        assert_shell_guarded(shell_task("msg", "tool {{ fm.msg }}"), &["fm.msg"]);
    }

    #[test]
    fn sequence_task_shell_is_string_alias() {
        for guard in ["is_string(msg)", "isString(msg)"] {
            assert_shell_guarded(shell_task(guard, "tool {{ msg }}"), &["msg"]);
        }
    }

    #[test]
    fn sequence_task_shell_file_exists_alias() {
        for guard in ["file_exists(target)", "fileExists(target)"] {
            assert_shell_guarded(shell_task(guard, "tool {{ target }}"), &["target"]);
        }
    }

    #[test]
    fn sequence_task_shell_not_null() {
        assert_shell_guarded(shell_task("msg != null", "tool {{ msg }}"), &["msg"]);
    }

    #[test]
    fn sequence_task_shell_equality() {
        assert_shell_guarded(shell_task("mode == 'release'", "tool {{ mode }}"), &["mode"]);
    }

    /// Truthiness removes only `null` from an undeclared value: the hole keeps
    /// the broad approval type, so the live value is still validated when the
    /// command fills.
    #[test]
    fn sequence_task_shell_unknown_value() {
        let steps = shell_task("msg", "tool {{ msg }}");
        assert_shell_guarded(steps.clone(), &["msg"]);
        let graph = graph(steps).unwrap();
        let template = task(&graph, 0).shell_sites[0].template.clone().expect("a typed site");
        let hole = template.placeholders().next().expect("one hole");
        assert_eq!(hole.typing.approval, ApprovalType::BroadString);
    }

    #[test]
    fn sequence_task_shell_contradictory_guard() {
        let guard = "mode == 'a' && mode == 'b'";
        assert_shell_guarded(shell_task(guard, "tool {{ mode }}"), &["mode"]);
        assert_shell_missing(shell_task(guard, "tool {{ mode }} {{ y }}"), "y");
    }

    #[test]
    fn sequence_task_shell_sibling_path() {
        assert_shell_guarded(shell_task("x.a", "tool {{ x.a }}"), &["x.a"]);
        assert_shell_missing(shell_task("x.a", "tool {{ x.b }}"), "x.b");
    }

    #[test]
    fn sequence_task_shell_facts_stay_in_their_owner() {
        assert_shell_missing(
            json!([
                { "name": "one", "when": "msg", "shell": "tool {{ msg }}" },
                { "name": "two", "shell": "tool {{ msg }}" },
            ]),
            "msg",
        );
    }

    #[test]
    fn sequence_task_with_negated_guard() {
        assert_with_read_now(with_task("!msg", message("{{ msg }}")));
    }

    #[test]
    fn sequence_task_with_and_operands() {
        assert_with_late(with_task("a && b", json!({ "message": "{{ a }}", "other": "{{ b }}" })), &["message", "other"]);
    }

    #[test]
    fn sequence_task_with_or_join() {
        assert_with_read_now(with_task("msg || b", message("{{ msg }}")));
    }

    #[test]
    fn sequence_task_with_bare_and_fm_alias() {
        assert_with_late(with_task("fm.msg", message("{{ msg }}")), &["message"]);
        assert_with_late(with_task("msg", message("{{ fm.msg }}")), &["message"]);
    }

    #[test]
    fn sequence_task_with_is_string_alias() {
        for guard in ["is_string(msg)", "isString(msg)"] {
            assert_with_late(with_task(guard, message("{{ msg }}")), &["message"]);
        }
    }

    #[test]
    fn sequence_task_with_file_exists_alias() {
        for guard in ["file_exists(msg)", "fileExists(msg)"] {
            assert_with_late(with_task(guard, message("{{ msg }}")), &["message"]);
        }
    }

    #[test]
    fn sequence_task_with_not_null() {
        assert_with_late(with_task("msg != null", message("{{ msg }}")), &["message"]);
    }

    #[test]
    fn sequence_task_with_equality() {
        assert_with_late(with_task("msg == 'release'", message("{{ msg }}")), &["message"]);
    }

    /// Only a whole-value read is proven; text around the read is composed now.
    #[test]
    fn sequence_task_with_unknown_value() {
        assert_with_late(with_task("msg", message("{{ msg }}")), &["message"]);
        let (late, _) = with_outcome(with_task("msg", message("prefix {{ msg }}")));
        assert!(late.is_empty(), "{late:?}");
    }

    #[test]
    fn sequence_task_with_contradictory_guard() {
        let guard = "msg == 'a' && msg == 'b'";
        assert_with_late(with_task(guard, message("{{ msg }}")), &["message"]);
        let (late, with) = with_outcome(with_task(guard, json!({ "message": "{{ msg }}", "other": "{{ y }}" })));
        assert_eq!(late, ["message"]);
        assert_eq!(with.get("other"), Some(&Value::Null));
    }

    #[test]
    fn sequence_task_with_sibling_path() {
        assert_with_late(with_task("x.a", message("{{ x.a }}")), &["message"]);
        assert_with_read_now(with_task("x.a", message("{{ x.b }}")));
    }

    #[test]
    fn sequence_task_with_facts_stay_in_their_owner() {
        let graph = graph(json!([
            { "name": "one", "when": "msg", "prompt": "doc.md", "with": { "message": "{{ msg }}" } },
            { "name": "two", "prompt": "doc.md", "with": { "message": "{{ msg }}" } },
        ]))
        .unwrap();
        assert_eq!(graph.prompt_references[0].deferred_with, ["message"]);
        assert!(graph.prompt_references[1].deferred_with.is_empty());
        assert_eq!(graph.prompt_references[1].with.get("message"), Some(&Value::Null));
    }
}

/// Pins the observable result of static shell-site analysis: which error wins
/// when several placeholders are wrong, and the byte coordinates every
/// diagnostic and template span is reported in.
mod static_analysis_characterization {
    use super::*;
    use darkmatter::markdown::MarkdownError;
    use darkmatter::markdown::compose::ShellExpansionError;
    use darkmatter::markdown::compose::expression::ExpressionError;
    use darkmatter::markdown::compose::shell_expansion::template::TemplateGrammarError;
    use darkmatter::markdown::compose::shell_expansion::template::HoleTiming;

    fn shell_steps(commands: &[&str]) -> Value {
        Value::Array(
            commands
                .iter()
                .enumerate()
                .map(|(index, command)| json!({ "name": format!("s{index}"), "shell": command }))
                .collect(),
        )
    }

    /// Frontmatter every case shares: present values, including the falsy ones.
    fn fixture(dir: &Path, steps: Value) -> String {
        write_legacy_sequence(
            dir,
            "seq.yaml",
            &[
                ("prog", json!("echo")),
                ("word", json!("w")),
                ("ok", json!(true)),
                ("zero", json!(0)),
                ("empty", json!("")),
                ("no", json!(false)),
                ("sequence", steps),
            ],
        )
    }

    fn commands_graph(commands: &[&str]) -> Result<PreflightGraph, CompositionError> {
        let dir = TempDir::new().unwrap();
        legacy_graph_for(&fixture(dir.path(), shell_steps(commands)))
    }

    /// A stack `set` value in the last of `leading` plain steps' teardown.
    fn set_graph(value: &str, later: bool) -> Result<PreflightGraph, CompositionError> {
        let dir = TempDir::new().unwrap();
        let task = json!({ "name": "one", "shell": "echo one", "teardown": [{ "set": { "v": value } }] });
        let steps = if later { json!([{ "name": "zero", "shell": "echo z" }, task]) } else { json!([task]) };
        legacy_graph_for(&fixture(dir.path(), steps))
    }

    fn shell_sites(graph: &PreflightGraph) -> &[PreparedShellSite] {
        &graph.steps.last().unwrap().task.as_ref().unwrap().shell_sites
    }

    fn assert_parse_failure(error: &CompositionError, command: &str, text: &str) {
        let CompositionError::SequenceShellResolution { command: found, source: Some(source), message, .. } = error
        else {
            panic!("expected a typed resolution failure for `{text}`, got {error:?}");
        };
        assert_eq!(found, command);
        assert!(message.contains(&format!("interpolation of `{text}` failed")), "{message}");
        let MarkdownError::Interpolation { expression, cause, .. } = &**source else {
            panic!("the parse failure is carried typed, got {source:?}");
        };
        assert_eq!(expression, text);
        assert!(matches!(**cause, ExpressionError::Parse(_)), "{cause:?}");
    }

    // -- control and malformed expressions -----------------------------------

    #[test]
    fn a_well_formed_command_is_the_control_for_every_malformed_case_below() {
        let graph = commands_graph(&["echo {{ word }} {{ word }}"]).unwrap();
        assert_eq!(
            shell_sites(&graph)[0].mode,
            SiteMode::ResolvedBytes { bytes: "echo w w".to_string() }
        );
    }

    #[test]
    fn a_malformed_expression_alone_is_a_typed_parse_failure_in_any_task() {
        for commands in [vec!["echo {{ 1 + }}"], vec!["echo hi", "echo {{ 1 + }}"]] {
            let error = commands_graph(&commands).unwrap_err();
            assert_parse_failure(&error, "echo {{ 1 + }}", "1 +");
        }
    }

    #[test]
    fn a_malformed_expression_beside_err_reports_whichever_resolution_reaches_first() {
        // The malformed occurrence suppresses the approval diagnostics, so
        // `err` is no longer refused by name; resolution then evaluates the
        // occurrences in order and stops at the first failure.
        let error = commands_graph(&["echo {{ err.message }} {{ 1 + }}"]).unwrap_err();
        assert_parse_failure(&error, "echo {{ err.message }} {{ 1 + }}", "1 +");

        let error = commands_graph(&["echo {{ 1 + }} {{ err.message }}"]).unwrap_err();
        let CompositionError::SequenceShellResolution { source: Some(source), message, .. } = &error else {
            panic!("expected a resolution failure, got {error:?}");
        };
        assert!(message.contains("interpolation of `err.message` failed"), "{message}");
        let MarkdownError::Interpolation { cause, .. } = &**source else { panic!("{source:?}") };
        assert!(matches!(**cause, ExpressionError::Binding(_)), "{cause:?}");
    }

    #[test]
    fn a_target_identity_read_wins_on_either_side_of_a_malformed_expression() {
        for (access, root) in [
            ("ctx.agent", "ctx.agent"),
            (r#"ctx["model"]"#, "ctx.model"),
            ("env.AGENT", "env.AGENT"),
            (r#"env["MODEL"]"#, "env.MODEL"),
        ] {
            for command in [
                format!("echo {{{{ {access} }}}} {{{{ 1 + }}}}"),
                format!("echo {{{{ 1 + }}}} {{{{ {access} }}}}"),
                format!("echo {{{{ 1 + }}}} {{{{ {access} }}}} {{{{ 2 * }}}}"),
            ] {
                for commands in [vec![command.as_str()], vec!["echo hi", command.as_str()]] {
                    let error = commands_graph(&commands).unwrap_err();
                    assert!(
                        matches!(&error, CompositionError::SequenceShellTargetIdentity { root: found, command: c, .. }
                            if found == root && *c == command),
                        "`{command}` must be refused as `{root}`; got {error:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn unrelated_ctx_and_env_properties_beside_a_malformed_expression_are_not_identity_reads() {
        let error = commands_graph(&["echo {{ ctx.repo }} {{ env.HOME }} {{ 1 + }}"]).unwrap_err();
        assert_parse_failure(&error, "echo {{ ctx.repo }} {{ env.HOME }} {{ 1 + }}", "1 +");
    }

    // -- template position and grammar precedence ----------------------------

    #[test]
    fn a_program_hole_is_exact_in_the_first_task_and_a_grammar_refusal_in_a_later_one() {
        let graph = commands_graph(&["{{ prog }} arg"]).unwrap();
        assert_eq!(shell_sites(&graph)[0].mode, SiteMode::ResolvedBytes { bytes: "echo arg".to_string() });

        let error = commands_graph(&["echo hi", "{{ prog }} arg"]).unwrap_err();
        let CompositionError::SequenceShellResolution { source: Some(source), message, .. } = &error else {
            panic!("expected a grammar refusal, got {error:?}");
        };
        assert!(message.contains("it must run as a template"), "{message}");
        let MarkdownError::ShellExpansion(inner) = &**source else { panic!("{source:?}") };
        assert!(matches!(
            &**inner,
            ShellExpansionError::TemplateGrammar { reason: TemplateGrammarError::ProgramWordHole, .. }
        ), "{inner:?}");
    }

    #[test]
    fn an_optional_invalid_template_resolves_exactly_and_a_required_one_is_refused() {
        let graph = commands_graph(&["echo {{ prog }} | cat"]).unwrap();
        assert_eq!(
            shell_sites(&graph)[0].mode,
            SiteMode::ResolvedBytes { bytes: "echo echo | cat".to_string() }
        );

        let error = commands_graph(&["echo hi", "echo {{ prog }} | cat"]).unwrap_err();
        let CompositionError::SequenceShellResolution { source: Some(source), .. } = &error else {
            panic!("expected a grammar refusal, got {error:?}");
        };
        let MarkdownError::ShellExpansion(inner) = &**source else { panic!("{source:?}") };
        assert!(matches!(
            &**inner,
            ShellExpansionError::TemplateGrammar { reason: TemplateGrammarError::Pipe, .. }
        ), "{inner:?}");
    }

    #[test]
    fn a_late_read_beside_a_malformed_expression_still_reports_the_malformed_one() {
        let error = commands_graph(&["echo hi", "echo {{ 1 + }} {{ last(seq.outputs) }}"]).unwrap_err();
        assert_parse_failure(&error, "echo {{ 1 + }} {{ last(seq.outputs) }}", "1 +");
    }

    #[test]
    fn a_missing_value_fails_and_empty_zero_and_false_are_present() {
        let error = commands_graph(&["echo {{ nothere }}"]).unwrap_err();
        let CompositionError::SequenceShellResolution { source: Some(source), message, .. } = &error else {
            panic!("expected a missing-value failure, got {error:?}");
        };
        assert!(message.contains("it reads `nothere`, which is missing"), "{message}");
        let MarkdownError::ShellExpansion(inner) = &**source else { panic!("{source:?}") };
        assert!(matches!(&**inner, ShellExpansionError::MissingValue { expression, .. } if expression == "nothere"));

        let graph = commands_graph(&["echo {{ zero }}{{ empty }}{{ no }}"]).unwrap();
        assert_eq!(shell_sites(&graph)[0].mode, SiteMode::ResolvedBytes { bytes: "echo 0false".to_string() });
    }

    // -- `set` wrapper coordinates -------------------------------------------

    #[test]
    fn a_set_values_template_spans_index_the_extracted_command_in_bytes() {
        let value = "$(git é {{  word  }} ü {{ word }})::ok";
        for later in [false, true] {
            let graph = set_graph(value, later).unwrap();
            let site = &shell_sites(&graph)[1];
            assert_eq!(site.kind, ShellSiteKind::SetValue { key: "v".to_string() });
            assert_eq!(site.authored, "git é {{  word  }} ü {{ word }}");
            let template = site.template.as_ref().expect("a placeholder-bearing set value keeps its template");
            let holes: Vec<_> = template.placeholders().map(|hole| (hole.expression.clone(), hole.span.clone())).collect();
            assert_eq!(holes, vec![("word".to_string(), 7..19), ("word".to_string(), 23..33)]);
            for (_, span) in holes {
                assert!(site.authored[span.clone()].starts_with("{{") && site.authored[span].ends_with("}}"));
            }
            assert!(template.placeholders().all(|hole| hole.timing == HoleTiming::ApprovalTime));
            if later {
                assert_eq!(site.mode, SiteMode::Template);
            } else {
                assert_eq!(site.mode, SiteMode::ResolvedBytes { bytes: "$(git é w ü w)::ok".to_string() });
            }
        }
    }

    #[test]
    fn accepted_set_suffixes_keep_their_extracted_coordinates() {
        for suffix in ["::ok", "::exit-code", "::result", "::timeout:30", "::no-cache"] {
            let graph = set_graph(&format!("$(git é {{{{ word }}}}){suffix}"), true).unwrap();
            let site = &shell_sites(&graph)[1];
            assert_eq!(site.authored, "git é {{ word }}", "{suffix}");
            let spans: Vec<_> = site.template.as_ref().unwrap().placeholders().map(|hole| hole.span.clone()).collect();
            assert_eq!(spans, vec![7..17], "{suffix}");
        }
    }

    #[test]
    fn a_set_value_diagnostic_offset_indexes_the_raw_wrapper_and_a_late_namespace_has_none() {
        let value = "$(git é {{ err.message }})";
        for later in [false, true] {
            let error = set_graph(value, later).unwrap_err();
            let CompositionError::SequenceShellLateBinding { command, root, source: Some(source), .. } = &error else {
                panic!("expected a late-binding refusal, got {error:?}");
            };
            assert_eq!((command.as_str(), root.as_str()), (value, "err"));
            let ExpressionError::Binding(binding) = &**source else { panic!("{source:?}") };
            let darkmatter::markdown::compose::expression::BindingError::Unavailable(unavailable) = &**binding
            else {
                panic!("{binding:?}");
            };
            let span = unavailable.span.clone().expect("a normal diagnostic carries its raw span");
            assert_eq!(&value[span], "err.message", "the span indexes the raw wrapper bytes");
        }

        // The late-namespace append pass reports the read without a span.
        let error = set_graph("$(git é {{ current.branch }})", false).unwrap_err();
        let CompositionError::SequenceShellLateBinding { root, source: Some(source), .. } = &error else {
            panic!("expected a late-binding refusal, got {error:?}");
        };
        assert_eq!(root, "current");
        let ExpressionError::Binding(binding) = &**source else { panic!("{source:?}") };
        let darkmatter::markdown::compose::expression::BindingError::Unavailable(unavailable) = &**binding else {
            panic!("{binding:?}");
        };
        assert_eq!(unavailable.span, None);
    }

    #[test]
    fn a_set_value_with_a_dead_branch_unknown_function_is_refused_by_name() {
        for later in [false, true] {
            let error = set_graph("$(git é {{ ok ? 'a' : nofn() }})", later).unwrap_err();
            let CompositionError::SequenceShellResolution { source: Some(source), message, .. } = &error else {
                panic!("expected a resolution failure, got {error:?}");
            };
            assert!(message.starts_with("Unknown function: nofn"), "{message}");
            let MarkdownError::Interpolation { cause, .. } = &**source else { panic!("{source:?}") };
            assert!(matches!(**cause, ExpressionError::UnknownFunction { .. }), "{cause:?}");
        }
    }

    #[test]
    fn a_malformed_set_wrapper_fails_extraction_before_any_placeholder_is_read() {
        for later in [false, true] {
            let error = set_graph("$(git {{ word }}", later).unwrap_err();
            let CompositionError::SequenceShellResolution { command, message, source: None, .. } = &error else {
                panic!("expected an extraction failure, got {error:?}");
            };
            assert_eq!(command, "$(git {{ word }}");
            assert!(message.contains("must be a whole-value `$( … )` command"), "{message}");
        }
        // Malformed placeholders inside a malformed wrapper never get that far.
        let error = set_graph("$(git {{ 1 + }}", false).unwrap_err();
        assert!(matches!(&error, CompositionError::SequenceShellResolution { source: None, .. }), "{error:?}");
    }

    #[test]
    fn a_malformed_expression_inside_a_set_value_is_a_typed_parse_failure() {
        for later in [false, true] {
            let error = set_graph("$(git é {{ 1 + }})", later).unwrap_err();
            assert_parse_failure(&error, "$(git é {{ 1 + }})", "1 +");
        }
    }
}

/// Behavior the retained-syntax route must keep: every lifecycle position is
/// collected, and a retained template reads current values, never frozen ones.
mod prepared_site_behavior {
    use super::*;
    use darkmatter::markdown::compose::expression::{EvaluationLookup, ResolutionContext};
    use darkmatter::markdown::compose::shell_expansion::template::{LookupEvaluator, fill_template};

    fn sorted_commands(graph: &PreflightGraph) -> Vec<&str> {
        let mut commands: Vec<&str> = graph.shell_commands.iter().map(|c| c.command.as_str()).collect();
        commands.sort_unstable();
        commands
    }

    /// Placeholder-bearing commands in setup, teardown, an `on_error:`
    /// companion and a `set` value of the first task are each resolved from the
    /// same retained-syntax route as a body step.
    #[test]
    fn placeholder_commands_in_setup_teardown_on_error_and_set_resolve_once_each() {
        let dir = TempDir::new().unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[
                ("word", json!("w")),
                (
                    "sequence",
                    json!([{
                        "name": "one",
                        "shell": "echo body {{ word }}",
                        "setup": [{ "shell": { "command": "echo setup {{ word }}", "on_error": "echo recover {{ word }}" } }],
                        "teardown": [
                            { "shell": "echo teardown {{ word }}" },
                            { "set": { "v": "$(  echo set {{ word }}  )" } },
                        ],
                    }]),
                ),
            ],
        );
        let graph = legacy_graph_for(&source).unwrap();
        assert_eq!(
            sorted_commands(&graph),
            vec![
                "echo body w",
                "echo recover w",
                "echo set w",
                "echo setup w",
                "echo teardown w",
            ],
        );
        assert_eq!(graph.template_candidates.len(), 5);
    }

    struct DocumentLookup(ResolutionContext);

    impl EvaluationLookup for DocumentLookup {
        fn get(&self, _: &str) -> Option<Value> {
            None
        }

        fn resolution_context(&self) -> Option<ResolutionContext> {
            Some(self.0.clone())
        }
    }

    /// Retained syntax is not a retained value: the template prepared once
    /// reads `fixture.md` again on each fill.
    #[test]
    fn a_template_prepared_once_rereads_a_document_value_on_every_fill() {
        let dir = TempDir::new().unwrap();
        let fixture = dir.path().join("fixture.md");
        fs::write(&fixture, "---\nstatus: draft\n---\nBody\n").unwrap();
        let source = write_legacy_sequence(
            dir.path(),
            "seq.yaml",
            &[(
                "sequence",
                json!([
                    { "name": "zero", "shell": "echo zero" },
                    { "name": "one", "shell": "tool {{ frontmatter('fixture.md', 'status') }}" },
                ]),
            )],
        );
        let graph = legacy_graph_for(&source).unwrap();
        let site = &graph.steps[1].task.as_ref().unwrap().shell_sites[0];
        assert_eq!(site.mode, SiteMode::Template);
        let template = site.template.as_ref().expect("a later task keeps its template");

        let context = ResolutionContext::new(biscuit_file::FileResolutionContext::from_snapshot(
            dir.path(),
            Some(dir.path().to_path_buf()),
            HashMap::new(),
        ));
        let lookup = DocumentLookup(context);
        let evaluator = LookupEvaluator::new(&lookup);
        let args = |template| fill_template(template, &evaluator, None).unwrap().segments[0].args.clone();

        assert_eq!(args(template), ["draft"]);
        fs::write(&fixture, "---\nstatus: ready\n---\nBody\n").unwrap();
        assert_eq!(args(template), ["ready"]);
    }
}

/// The owning document's schema and the task's `when:` reach the template
/// sequence preflight returns: each hole keeps its declared validator, and a
/// guard that narrows a declared type keeps that refinement, so filling the
/// template accepts and rejects exactly what the schema and guard allow.
mod schema_typed_holes {
    use super::*;
    use darkmatter::markdown::compose::expression::ExpressionError;
    use darkmatter::markdown::compose::shell_expansion::template::{
        CommandTemplate, HoleError, RejectReason, fill_template,
    };

    const COMMAND: &str = "tool {{ count }} {{ mode }}";

    /// A sequence with `count: number(min(1))` and `mode: enum(release, debug)`
    /// whose later task runs `COMMAND` under `when` (if any), and whose root
    /// `finalize` captures `count` through a whole-value `set`.
    fn graph(when: Option<&str>) -> PreflightGraph {
        let dir = TempDir::new().unwrap();
        let mut typed = json!({ "name": "typed", "shell": COMMAND });
        if let Some(when) = when {
            typed["when"] = json!(when);
        }
        let source = write_parser_sequence(
            dir.path(),
            "seq.yaml",
            &[
                ("$schema", json!({ "count": "number(min(1))", "mode": "enum(release, debug)" })),
                ("count", json!(2)),
                ("mode", json!("release")),
                ("finalize", json!([{ "set": { "stamp": "$(stamp {{ count }})" } }])),
                ("sequence", json!([{ "name": "first", "shell": "echo first" }, typed])),
            ],
        );
        graph_for(&source).unwrap()
    }

    fn template<'g>(graph: &'g PreflightGraph, authored: &str) -> &'g CommandTemplate {
        let candidate = graph
            .template_candidates
            .iter()
            .find(|candidate| candidate.authored() == Some(authored))
            .unwrap_or_else(|| panic!("no candidate for `{authored}`: {:?}", graph.template_candidates));
        candidate.template.as_ref().expect("the command parses as a template")
    }

    /// Fill `template` with `count` and `mode`, returning the arguments or the
    /// rejected expression and its reason.
    fn fill(template: &CommandTemplate, count: Value, mode: &str) -> Result<Vec<String>, (String, RejectReason)> {
        let values = json!({ "count": count, "mode": mode });
        let evaluate = |expression: &str| -> Result<Value, ExpressionError> {
            Ok(values.get(expression).cloned().unwrap_or(Value::Null))
        };
        fill_template(template, &evaluate, None)
            .map(|chain| chain.segments[0].args.clone())
            .map_err(|error| match error {
                HoleError::Rejected { expression, reason, .. } => (expression, reason),
                other => panic!("expected a rejected value, got {other:?}"),
            })
    }

    #[test]
    fn a_later_task_keeps_its_schema_validator_and_guard_refinement() {
        let graph = graph(Some("mode == 'release'"));
        let template = template(&graph, COMMAND);

        assert_eq!(fill(template, json!(2), "release"), Ok(vec!["2".into(), "release".into()]));
        assert_eq!(fill(template, json!(0), "release"), Err(("count".into(), RejectReason::DeclaredType)));
        assert_eq!(fill(template, json!("2"), "release"), Err(("count".into(), RejectReason::DeclaredType)));
        assert_eq!(fill(template, json!(2), "debug"), Err(("mode".into(), RejectReason::GuardRefinement)));
    }

    /// Control: without the guard, `debug` satisfies the declared enum, so the
    /// refinement above came from the task's `when:`.
    #[test]
    fn without_a_guard_the_declared_enum_accepts_every_member() {
        let graph = graph(None);
        let template = template(&graph, COMMAND);

        assert_eq!(fill(template, json!(2), "debug"), Ok(vec!["2".into(), "debug".into()]));
        assert_eq!(fill(template, json!(2), "nightly"), Err(("mode".into(), RejectReason::DeclaredType)));
    }

    /// A container `set` command shares the projection: the schema's validator
    /// applies, and no task guard reaches it.
    #[test]
    fn a_container_set_command_keeps_the_schema_validator() {
        let graph = graph(Some("mode == 'release'"));
        let template = template(&graph, "stamp {{ count }}");

        assert_eq!(fill(template, json!(2), "debug"), Ok(vec!["2".into()]));
        assert_eq!(fill(template, json!(0), "debug"), Err(("count".into(), RejectReason::DeclaredType)));
    }
}

/// F2/L1: an open graph audit with an invocation judges each known site by
/// its own repository's rules, so one repository's grant never approves the
/// same bytes another repository wrote.
mod per_source_shell_policy {
    use super::*;
    use crate::composition::preflight::resolve_graph_shell_approvals;
    use crate::harness::shell::ShellApprovalOptions;

    const GRANT: &str = "permissions:\n  shell-commands:\n    - prefix ls\n";

    fn git(path: &Path, args: &[&str]) {
        let status = std::process::Command::new("git")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(path)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }

    /// A repository at `path` holding `docs/sequence.yaml`, whose
    /// `.darkmatter.yaml` is `committed` at `HEAD` and `working` on disk.
    fn repository(path: &Path, committed: Option<&str>, working: Option<&str>) -> std::path::PathBuf {
        fs::create_dir_all(path.join("docs")).unwrap();
        let document = path.join("docs/sequence.yaml");
        fs::write(&document, "sequence: []\n").unwrap();
        if let Some(text) = committed {
            fs::write(path.join(".darkmatter.yaml"), text).unwrap();
        }
        git(path, &["init", "--quiet"]);
        git(path, &["add", "-A"]);
        git(path, &["commit", "--quiet", "--allow-empty", "-m", "fixture"]);
        match working {
            Some(text) => fs::write(path.join(".darkmatter.yaml"), text).unwrap(),
            None => { let _ = fs::remove_file(path.join(".darkmatter.yaml")); }
        }
        biscuit_file::canonicalize_simplified(&document).unwrap()
    }

    /// Approve `ls -la`, written by both `first` and `second`, with the first
    /// document's options and no one to ask; with `invocation`, each site is
    /// judged by its own repository.
    fn approve(
        directory: &Path, first: &Path, second: &Path, per_source: bool,
    ) -> (Result<crate::composition::PreFlightResult, CompositionError>, PreflightGraph) {
        let home = directory.join("home");
        fs::create_dir_all(&home).unwrap();
        let snapshot = crate::test_support::snapshot().with_home(Some(home));
        let invocation = crate::invocation_context::InvocationContext::capture_at(&snapshot, first.parent().unwrap()).unwrap();
        let owner = invocation.derive_source(first).unwrap();
        let options = ShellApprovalOptions {
            permissions: crate::harness::CapturedPermissions::for_source(&invocation, owner.file_resolution_context()),
            ..Default::default()
        };
        let mut graph = PreflightGraph::default();
        for file in [first, second] {
            graph.push_shell_command(DiscoveredCommand {
                command: "ls -la".into(), source_file: file.to_path_buf(), origin: "task → shell".into(), property: Some("shell".into()),
                exact_call: false,
            });
        }
        let policy = crate::composition::PerSourcePolicy { invocation: &invocation, owner: first };
        let result = resolve_graph_shell_approvals(&graph, &options, &|_| unreachable!(), per_source.then_some(policy));
        (result, graph)
    }

    fn refused_file(result: &Result<crate::composition::PreFlightResult, CompositionError>) -> std::path::PathBuf {
        match result {
            Err(CompositionError::ShellApprovalUnavailable { command, source_file, .. }) => {
                assert_eq!(command, "ls -la");
                source_file.clone()
            }
            other => panic!("expected a missing approval, got {other:?}"),
        }
    }

    #[test]
    fn the_same_bytes_in_a_repository_without_the_rule_are_refused() {
        let directory = TempDir::new().unwrap();
        let first = repository(&directory.path().join("granting"), Some(GRANT), Some(GRANT));
        let second = repository(&directory.path().join("silent"), None, None);

        let (result, graph) = approve(directory.path(), &first, &second, true);

        assert_eq!(refused_file(&result), second);
        // Nothing the graph runs was approved, so no command dispatches.
        assert!(!graph.approved_shell_commands().is_some_and(|approved| approved.contains_exact("ls -la")));
        // Without the invocation the owner's rules decide every site, as
        // before: the control that makes the refusal above load-bearing.
        let (owner_only, _) = approve(directory.path(), &first, &second, false);
        assert!(owner_only.is_ok(), "{owner_only:?}");
    }

    #[test]
    fn bytes_both_repositories_grant_in_both_revisions_are_approved_once_per_source() {
        let directory = TempDir::new().unwrap();
        let first = repository(&directory.path().join("one"), Some(GRANT), Some(GRANT));
        let second = repository(&directory.path().join("two"), Some(GRANT), Some(GRANT));

        let (result, graph) = approve(directory.path(), &first, &second, true);

        let result = result.unwrap();
        assert!(result.approved_commands.contains_exact("ls -la"));
        assert_eq!(result.total_discovered, 2, "deduplicated within a source, not across sources");
        assert!(graph.approved_shell_commands().is_some_and(|approved| approved.contains_exact("ls -la")));
    }

    #[test]
    fn a_rule_only_in_the_working_copy_grants_nothing() {
        let directory = TempDir::new().unwrap();
        let first = repository(&directory.path().join("one"), Some(GRANT), Some(GRANT));
        let second = repository(&directory.path().join("uncommitted"), None, Some(GRANT));

        let (result, _) = approve(directory.path(), &first, &second, true);

        assert_eq!(refused_file(&result), second);
    }
}
