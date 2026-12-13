//! F2/L1: typed execution failures observed through report and lifecycle adapters.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use biscuit_terminal::errors::SourceContext;
use darkmatter::lifecycle::{LifecycleErrorInfo, md_host};
use darkmatter::markdown::compose::{ShellCommandOrigin, ShellExpansionError};
use darkmatter::markdown::compose::report_diagnostics::{error_diagnostics, lifecycle_failure_diagnostics};
use darkmatter::user_events::{EventSeverity, execution};
use serde_json::json;

fn context() -> Box<SourceContext> {
    Box::new(SourceContext::new(Path::new("doc.md").to_path_buf(), Path::new("doc.md").to_path_buf(), "---\nrun: $(bad)\n---\n"))
}

fn origin() -> ShellCommandOrigin { ShellCommandOrigin::Frontmatter { key: "run".into(), line: Some(2) } }

#[test]
fn shell_terminal_and_approval_failures_keep_legacy_fields_and_typed_facts() {
    let cases = [
        (ShellExpansionError::Timeout { ctx: context(), command: "build --check".into(), timeout: Duration::from_millis(125), origin: origin() }, "shell/timed-out"),
        (ShellExpansionError::ExecutionFailed { ctx: context(), command: "build --check".into(), code: 7, stdout: "secret output".into(), stderr: "secret error".into(), origin: origin() }, "shell/failed"),
        (ShellExpansionError::Denied { ctx: context(), command: "build --check".into(), origin: origin() }, "shell/not-approved/rejected"),
        (ShellExpansionError::Blacklisted { ctx: context(), command: "build --check".into(), reason: "blacklist rule".into(), origin: origin() }, "shell/not-approved/rejected"),
        (ShellExpansionError::ApprovalRequired { ctx: context(), command: "build --check".into(), save_target: None, exclusion: None, origin: origin(), suggested_rules: Box::default() }, "shell/not-approved/non-interactive"),
        (ShellExpansionError::SkippedInDryRun { ctx: context(), command: "build --check".into(), origin: origin() }, "shell/not-approved/non-interactive"),
        (ShellExpansionError::ParseDirective { ctx: context(), origin: origin(), message: "unterminated command".into(), syntax: darkmatter::markdown::compose::shell_expansion::ShellSyntax::of(darkmatter::markdown::compose::shell_expansion::ShellSyntaxRule::Unparsed) }, "shell/malformed"),
        (ShellExpansionError::TemplateValueRejected { ctx: context(), command: "tool {{ token }}".into(), placeholder: "token".into(), declared_type: "string".into(), reason: darkmatter::markdown::compose::shell_expansion::template::RejectReason::EmbeddedNul, origin: origin() }, "parameters/invalid-value"),
        (ShellExpansionError::TemplateValueRejected { ctx: context(), command: "tool {{ token }}".into(), placeholder: "token".into(), declared_type: "string".into(), reason: darkmatter::markdown::compose::shell_expansion::template::RejectReason::NotScalar, origin: origin() }, "parameters/invalid-type"),
    ];
    for (error, code) in cases {
        let records = error_diagnostics(&error);
        assert_eq!(records.len(), 1);
        let record = &records[0];
        let event = record.user_event().unwrap();
        assert!(!event.message().contains("could not be prepared"), "{event:#?}");
        assert_eq!(event.facts().classification.as_str(), code);
        assert_eq!(event.severity(), EventSeverity::Error);
        assert_eq!(record.message, error.to_string());
        assert_eq!(event.facts().detail()["property"], "run");
        assert!(event.facts().detail().get("stdout").is_none());
        assert!(!event.message().contains("secret output"));
        let published = serde_json::to_value(record).unwrap();
        assert_eq!(published, serde_json::to_value(event.as_ref()).unwrap());
        for retired in ["source", "span", "iteration_path", "expected_type", "actual_type"] {
            assert!(published.get(retired).is_none(), "{code}: {retired}");
        }
        if code == "shell/timed-out" { assert_eq!(event.facts().detail()["timeout_ms"], 125); }
        if matches!(error, ShellExpansionError::ExecutionFailed { .. }) { assert_eq!(event.facts().detail()["exit_code"], 7); }
    }
}

#[test]
fn lifecycle_parser_shapes_placement_and_conflict_keep_authored_properties() {
    for (input, code) in [
        (json!({"composed": 1}), "lifecycle/invalid-type"),
        (json!({"composed": "1"}), "lifecycle/invalid-value/call-shape"),
        (json!({"initialize": [{"shell": "echo hi"}]}), "lifecycle/not-allowed/shell"),
        (json!({"composed": [{"info": {"text": null}}]}), "lifecycle/invalid-type"),
        (json!({"composed": [{"info": {"text": "{{ ( }}"}}]}), "expression/malformed"),
        (json!({"composed": [{"when": "(", "then": [{"info": "hello"}]}]}), "expression/malformed"),
        (json!({"composed": [{"stop": [], "error": "bad"}]}), "lifecycle/conflict"),
    ] {
        let error = md_host::parse_lifecycle(&input, Path::new("doc.md"), None).unwrap_err();
        let records = error_diagnostics(&error);
        assert_eq!(records.len(), 1);
        let record = &records[0];
        let event = record.user_event().unwrap();
        assert!(!event.message().contains("could not be prepared"), "{event:#?}");
        assert_eq!(event.facts().classification.as_str(), code, "{input}: {error}");
        assert_eq!(record.message, error.to_string());
        assert!(event.facts().detail()["property"].as_str().unwrap().starts_with(if input.get("initialize").is_some() { "initialize" } else { "composed" }));
        assert_eq!(event.facts().location.as_ref().unwrap().file, "doc.md");
    }
}

#[test]
fn runtime_shell_exit_shares_occurrence_with_report_and_retains_internal_context() {
    let mut info = LifecycleErrorInfo::from_action_failure_with(&md_host::MdDiagnostics, "shell", "command `tool` exited with code 3");
    let message = info.msg.clone();
    let snapshot = serde_json::to_value(&info.snapshot).unwrap();
    execution::shell_exit("tool", 3, &mut info);
    let records = lifecycle_failure_diagnostics(&info);
    assert_eq!(records[0].code, "dm.lifecycle.failure");
    assert_eq!(info.msg, message);
    assert_eq!(serde_json::to_value(&info.snapshot).unwrap(), snapshot);
    assert_eq!(info.to_value()["code"], "shell/failed");
    let report = records[0].user_event().unwrap();
    let handler = info.user_event().unwrap();
    assert!(Arc::ptr_eq(&report, &handler));
    assert_eq!(report.facts().classification.as_str(), "shell/failed");
    assert_eq!(report.facts().detail()["exit_code"], 3);
}

#[test]
fn lifecycle_edit_keeps_known_file_io_as_its_immediate_cause() {
    use darkmatter::editor::EditError;
    use darkmatter::lifecycle::executor::LifecycleRunFailure;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("target.md");
    for (operation, code) in [("create", "system/file/not-writable"), ("inspect", "system/file/not-readable")] {
        let failure = LifecycleRunFailure::EditFailed {
            source_path: dir.path().join("doc.md"),
            property: "composed[0].edit".into(),
            target: path.clone(),
            error: Box::new(EditError::Io { operation, path: path.clone(), source: std::io::Error::other("fixture I/O failure") }),
        };
        let mut info = LifecycleErrorInfo::from_action_failure_with(&md_host::MdDiagnostics, "edit", "could not edit");
        execution::attach_run_failure(&failure, &mut info);
        let report = serde_json::to_value(&lifecycle_failure_diagnostics(&info)[0]).unwrap();
        assert_eq!(report, info.to_value());
        assert_eq!(report["code"], "lifecycle/failed", "{report}");
        assert_eq!(report["cause"]["code"], code, "{report}");
        assert_eq!(report["cause"]["detail"]["operation"], operation, "{report}");
        assert_eq!(report["cause"]["detail"]["path"], biscuit_file::to_forward_slash_string(&path), "{report}");
        assert_eq!(report["cause"]["detail"]["reason"], "edit_io", "{report}");
        assert_eq!(report["cause"]["detail"]["os_error"], "fixture I/O failure", "{report}");
        assert!(report["cause"].get("cause").is_none());
    }
}

#[test]
fn typed_runtime_expression_uses_document_verdict_instead_of_lifecycle_wrapper() {
    use darkmatter::lifecycle::error::LifecycleExprError;
    use darkmatter::markdown::compose::expression::ExpressionError;
    let info = LifecycleErrorInfo::from_expr_error_with(&md_host::MdDiagnostics, "info", LifecycleExprError::Evaluate(Box::new(ExpressionError::UnknownFunction { name: "minn".into() })));
    assert_eq!(info.user_event().unwrap().facts().classification.as_str(), "expression/unknown");
    let records = lifecycle_failure_diagnostics(&info);
    assert_eq!(records[0].code, "dm.expression.unknown_function");
    assert_eq!(records[0].user_event().unwrap().facts().classification.as_str(), "expression/unknown");
    assert!(Arc::ptr_eq(&records[0].user_event().unwrap(), &info.user_event().unwrap()));
    assert_eq!(info.user_event().unwrap().facts().detail()["name"], "minn");
}

#[test]
fn config_loader_keeps_syntax_and_setting_verdicts_located() {
    use biscuit_file::FileResolutionContext;
    use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
    let dir = tempfile::tempdir().unwrap();
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), Some(dir.path().to_path_buf()), Default::default());
    for (input, code, reason) in [("permissions: [\n", "config/malformed", "yaml_syntax"), ("unknown-setting: true\n", "config/invalid-value", "unknown_setting")] {
        std::fs::write(dir.path().join(".darkmatter.yaml"), input).unwrap();
        let error = ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).unwrap_err();
        let records = error_diagnostics(&error);
        assert_eq!(records.len(), error.problems().len());
        for record in records {
            let event = record.user_event().unwrap();
        assert!(!event.message().contains("could not be prepared"), "{event:#?}");
            assert_eq!(event.facts().classification.as_str(), code);
            assert!(event.facts().location.as_ref().unwrap().file.ends_with(".darkmatter.yaml"));
            assert_eq!(event.facts().detail()["reason"], reason);
            assert_eq!(record.code, "dm.config.invalid");
        }
    }
}

#[test]
fn absent_null_and_empty_lifecycle_values_stay_explicit_no_ops() {
    for input in [json!({}), json!({"composed": null}), json!({"composed": []})] {
        assert!(md_host::parse_lifecycle(&input, Path::new("doc.md"), None).unwrap().is_empty());
    }
}

#[test]
fn known_typed_invariant_failure_retains_legacy_catch_all_code() {
    let records = error_diagnostics(&darkmatter::markdown::MarkdownError::Transform("transform stage violated its invariant".into()));
    assert_eq!(records[0].code, "dm.compose.failure");
    assert_eq!(records[0].user_event().unwrap().facts().classification.as_str(), "internal/bug");
    let foreign = error_diagnostics(&std::fmt::Error);
    assert!(foreign[0].user_event().is_none());
}

#[test]
fn unclassified_warning_preserves_legacy_warning_grade_and_occurrence() {
    use darkmatter::markdown::compose::ComposeWarning;
    use darkmatter::markdown::compose::report_diagnostics::warning_diagnostic;
    let warning = ComposeWarning::new("future-stage", "a registered producer supplied no classified verdict");
    let first = warning_diagnostic(&warning);
    let second = warning_diagnostic(&warning);
    assert_eq!(first.code, "dm.compose.warning");
    assert_eq!(first.user_event().unwrap().facts().classification.as_str(), "internal/bug");
    assert_eq!(first.user_event().unwrap().severity(), EventSeverity::Warn);
    assert!(Arc::ptr_eq(&first.user_event().unwrap(), &second.user_event().unwrap()));

    let mut labeled = ComposeWarning::new("glob", "a warning that only reuses the symlink notice code");
    labeled.code = Some(ComposeWarning::GLOB_SKIPPED_SYMLINK_CODE.into());
    let record = warning_diagnostic(&labeled);
    assert_eq!(record.code, ComposeWarning::GLOB_SKIPPED_SYMLINK_CODE);
    let occurrence = record.user_event().unwrap();
    assert_eq!(occurrence.facts().classification.as_str(), "internal/bug");
    assert_eq!(occurrence.severity(), EventSeverity::Warn);
}

#[test]
fn registration_missing_and_schema_failures_keep_their_typed_source_verdicts() {
    use crate::host_fixtures::Fixture;
    use darkmatter::markdown::compose::report_diagnostics::registration_diagnostic;
    let fixture = Fixture::new();
    let loaded = fixture.load_references(&["../host/absent.yaml"]);
    assert!(loaded.profiles.is_empty());
    let record = registration_diagnostic(&loaded.diagnostics[0]);
    assert_eq!(record.code, "dm.host.registration");
    assert_eq!(record.user_event().unwrap().facts().classification.as_str(), "integration/missing-file");
    assert_eq!(record.user_event().unwrap().severity(), EventSeverity::Warn);
    assert!(record.user_event().unwrap().facts().location.as_ref().unwrap().file.ends_with(".darkmatter.yaml"));
    fixture.write_member("host", "schemas/library.yaml", "kind: schema\ntypes:\n    widget: unknown_type\n");
    let loaded = fixture.load();
    assert!(loaded.profiles.is_empty());
    let records: Vec<_> = loaded.diagnostics.iter().map(registration_diagnostic).collect();
    assert!(records.iter().any(|record| record.user_event().unwrap().facts().classification.type_segment() == "schema"));
    for record in records { assert_eq!(record.user_event().unwrap().severity(), EventSeverity::Warn); }
}

#[test]
fn referenced_config_files_distinguish_absence_from_malformed_content() {
    use biscuit_file::FileResolutionContext;
    use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
    let dir = tempfile::tempdir().unwrap();
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), Some(dir.path().to_path_buf()), Default::default());
    for reference in ["./policy.yaml", "'./policy.yaml'"] {
        std::fs::write(dir.path().join(".darkmatter.yaml"), format!("permissions: {reference}\n")).unwrap();
        let snapshot = ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).unwrap();
        let error = snapshot.policy().unwrap_err();
        let records = error_diagnostics(&error);
        assert_eq!(records[0].code, "dm.config.reference");
        assert_eq!(records[0].user_event().unwrap().facts().classification.as_str(), "config/missing-file");
        assert!(records[0].user_event().unwrap().facts().detail()["reference"].as_str().unwrap().ends_with("policy.yaml"));
    }
    std::fs::write(dir.path().join("policy.yaml"), "permissions: [\n").unwrap();
    let snapshot = ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).unwrap();
    let error = snapshot.policy().unwrap_err();
    assert_eq!(error_diagnostics(&error)[0].user_event().unwrap().facts().classification.as_str(), "config/malformed");
    assert!(snapshot.policy().is_err(), "an invalid referenced policy never publishes grants");
}

#[test]
fn deferred_key_read_keeps_original_input_and_author_verdict_through_compose() {
    use darkmatter::markdown::Markdown;
    use darkmatter::markdown::compose::{ComposeContext, ComposeOptions, ComposeOperation};
    let dir = tempfile::tempdir().unwrap();
    let input = "---\nsummary: \"{{ failure.message }}\"\nfailure:\n  message: \"{{err.msg}}\"\n---\nbody\n";
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), input))
        .only(&[ComposeOperation::FrontmatterInterpolation]).with_exclude_keys(["failure"]);
    let markdown: Markdown = input.into();
    let error = markdown.compose_with(&crate::request_support::request_at(dir.path(), options)).unwrap_err();
    let records = error_diagnostics(&error);
    assert_eq!(records[0].code, "dm.compose.failure");
    let event = records[0].user_event().unwrap();
    assert!(!event.message().contains("could not be prepared"), "{event:#?}");
    assert_eq!(event.facts().classification.as_str(), "expression/not-allowed");
    assert_eq!(event.facts().detail()["property"], "summary");
    assert_eq!(event.facts().detail()["name"], "failure");
    assert_eq!(error.to_string(), "Transform error: frontmatter key 'summary' references deferred key 'failure': a compose-time value must not read a deferred (event-time) key");
}

#[test]
fn typed_transform_and_renderer_failures_keep_authored_vs_internal_split() {
    use darkmatter::markdown::MarkdownError;
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("target.md");
    for (error, code) in [
        (MarkdownError::NonPortableLink { reference: "./sibling.md".into(), resolved: target.clone() }, "link/malformed"),
        (MarkdownError::FileLinksTree { at: " at line 2".into(), source: Box::new(biscuit_terminal::components::filesystem::FileSystemError::PathNotFound { path: target.clone() }) }, "transclude/missing-file"),
        (MarkdownError::FileLoad(std::io::Error::new(std::io::ErrorKind::PermissionDenied, "the read was refused")), "system/file/not-readable"),
        (MarkdownError::RenderTree(renderable::tree::RenderError::Unsupported { label: "unavailable conversion".into() }), "output/invalid-value"),
        (MarkdownError::RenderTree(renderable::tree::RenderError::InvalidTree { findings: vec![] }), "internal/bug"),
    ] {
        let record = error_diagnostics(&error).remove(0);
        assert!(!record.user_event().unwrap().message().contains("could not be prepared"), "{code}: {:?}", record.user_event().unwrap());
        assert_eq!(record.user_event().unwrap().facts().classification.as_str(), code);
        assert_eq!(record.message, error.to_string());
    }
}

#[test]
fn boxed_execution_errors_retain_the_same_typed_verdict_at_the_report_boundary() {
    use darkmatter::markdown::MarkdownError;
    let error = MarkdownError::Transform("an internal traversal invariant failed".into());
    let direct = error_diagnostics(&error);
    let boxed = error_diagnostics(&Box::new(error));
    assert_eq!(boxed[0].code, direct[0].code);
    assert_eq!(boxed[0].message, direct[0].message);
    assert_eq!(boxed[0].user_event().unwrap().facts().classification, direct[0].user_event().unwrap().facts().classification);
}

#[test]
fn combined_config_layers_preserve_each_problem_classification_and_order() {
    use biscuit_file::FileResolutionContext;
    use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
    use sniff::filesystem::git::GitRepo;
    let dir = tempfile::tempdir().unwrap();
    let base = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
    let home = base.join("home");
    let root = base.join("repo");
    std::fs::create_dir_all(&home).unwrap();
    let repo = git2::Repository::init(&root).unwrap();
    let blob = repo.blob(b"{}\n").unwrap();
    let mut builder = repo.treebuilder(None).unwrap();
    builder.insert(".darkmatter.yaml", blob, 0o100_644).unwrap();
    let tree = repo.find_tree(builder.write().unwrap()).unwrap();
    let signature = git2::Signature::now("Fixture", "fixture@example.com").unwrap();
    repo.commit(Some("HEAD"), &signature, &signature, "fixture", &tree, &[]).unwrap();
    std::fs::write(home.join(".darkmatter.yaml"), "permissions: ./absent.yaml\n").unwrap();
    std::fs::write(root.join(".darkmatter.yaml"), "permissions: ./policy.yaml\n").unwrap();
    std::fs::write(root.join("policy.yaml"), "permissions: [\n").unwrap();
    let captured = GitRepo::discover(&root).unwrap().unwrap().committed_tree().unwrap();
    let context = FileResolutionContext::from_snapshot(root.clone(), Some(home.clone()), Default::default()).with_repository_root(&root);
    let snapshot = ConfigSnapshot::load(&context, Some(&captured), ConfigLoadMode::Passive).unwrap();
    let error = snapshot.policy().unwrap_err();
    let records = error_diagnostics(&error);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].user_event().unwrap().facts().classification.as_str(), "config/missing-file");
    assert_eq!(records[1].user_event().unwrap().facts().classification.as_str(), "config/malformed");
    assert_eq!(records[0].source.as_ref().unwrap().file.as_ref(), Some(&home.join(".darkmatter.yaml")));
    assert_eq!(records[1].source.as_ref().unwrap().file.as_ref(), Some(&root.join(".darkmatter.yaml")));
    assert!(records.iter().all(|record| record.code == "dm.config.reference"));
}

#[test]
fn shell_report_keeps_the_proven_frontmatter_file_and_line() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("doc.md");
    let content = "---\nrun: $(tool --check)\n---\nbody\n";
    let error = ShellExpansionError::Denied {
        ctx: Box::new(SourceContext::new(file.clone(), file.clone(), content)),
        command: "tool --check".into(), origin: origin(),
    };
    let record = error_diagnostics(&error).remove(0);
    assert_eq!(record.source.as_ref().unwrap().file.as_ref(), Some(&file));
    let event = record.user_event().unwrap();
    let location = event.facts().location.as_ref().unwrap();
    assert_eq!(location.file, biscuit_file::to_forward_slash_string(&file));
    assert_eq!(location.line.unwrap().get(), 2);
    assert_eq!(event.facts().detail()["command"], "tool --check");
}

#[test]
fn malformed_shell_permission_rules_keep_the_allowlist_family() {
    use biscuit_file::FileResolutionContext;
    use darkmatter::config::load::{ConfigLoadMode, ConfigSnapshot};
    let dir = tempfile::tempdir().unwrap();
    let context = FileResolutionContext::from_snapshot(dir.path().to_path_buf(), Some(dir.path().to_path_buf()), Default::default());
    let file = dir.path().join(".darkmatter.yaml");
    std::fs::write(&file, "permissions:\n  shell-commands: []\n").unwrap();
    let control = ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).unwrap();
    assert!(control.policy().is_ok());
    std::fs::write(&file, "permissions:\n  shell-commands: [123]\n").unwrap();
    let snapshot = ConfigSnapshot::load(&context, None, ConfigLoadMode::Passive).unwrap();
    let error = snapshot.permissions().unwrap_err();
    let record = error_diagnostics(&error).remove(0);
    assert_eq!(record.code, "dm.config.invalid");
    assert_eq!(record.user_event().unwrap().facts().classification.as_str(), "shell/allowlist/malformed");
    assert!(record.user_event().unwrap().facts().detail()["property"].as_str().unwrap().starts_with("/permissions/shell-commands"));
    assert!(snapshot.policy().is_err());
}

#[test]
fn compose_catch_all_keeps_typed_parameter_failures_and_legacy_fields() {
    use darkmatter::markdown::MarkdownError;
    use darkmatter::markdown::compose::context::merge::CtxMergeError;
    for (error, code, property) in [
        (MarkdownError::CtxMerge(CtxMergeError::InvalidUserCtx { kind: "number".into() }), "parameters/invalid-type", "ctx"),
        (MarkdownError::MalformedStoredHash { property: "hash".into(), reason: "invalid digest".into(), fault: Box::new(darkmatter::markdown::hash::StoredHashFault::of(darkmatter::markdown::hash::StoredHashRule::NotAHash)) }, "parameters/invalid-value", "hash"),
    ] {
        let records = error_diagnostics(&error);
        let record = &records[0];
        assert_eq!(record.code, "dm.compose.failure");
        assert_eq!(record.message, error.to_string());
        let event = record.user_event().unwrap();
        assert_eq!(event.facts().classification.as_str(), code);
        assert_eq!(event.facts().detail()["property"], property);
        assert!(darkmatter::user_events::migration::replacement(&record.code).unwrap().classifications.contains(&code));
        assert_ne!(event.message(), "The message for this event could not be prepared.");
    }
}
