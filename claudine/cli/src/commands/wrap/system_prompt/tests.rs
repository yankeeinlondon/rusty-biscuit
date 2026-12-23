use super::*;

#[test]
fn system_prompt_application_empty() {
    let app = SystemPromptApplication::empty();
    assert!(app.args.is_empty());
    assert!(app.env.is_empty());
    assert!(app.artifacts.is_empty());
    assert!(app.warnings.is_empty());
}

#[test]
fn scoped_tmp_dir_inside_repo() {
    let repo = tempfile::tempdir().unwrap();
    let gitignore = repo.path().join(".gitignore");
    std::fs::write(&gitignore, "target/\n").unwrap();
    let ctx = LaunchWorkspaceContext {
        launch_cwd: repo.path().join("sub"),
        repo_root: Some(repo.path().to_path_buf()),
        child_cwd: repo.path().join("sub"),
        package_context: None,
        warnings: vec![],
    };
    let dir = scoped_tmp_dir(&ctx);
    assert_eq!(dir, repo.path().join(".claudine").join("tmp"));
    assert!(dir.exists());

    let contents = std::fs::read_to_string(&gitignore).unwrap();
    assert!(contents.lines().any(|l| l == ".claudine/tmp/"));
}

#[test]
fn scoped_tmp_dir_outside_repo() {
    let cwd = tempfile::tempdir().unwrap();
    let ctx = LaunchWorkspaceContext {
        launch_cwd: cwd.path().to_path_buf(),
        repo_root: None,
        child_cwd: cwd.path().to_path_buf(),
        package_context: None,
        warnings: vec![],
    };
    let dir = scoped_tmp_dir(&ctx);
    assert_eq!(dir, cwd.path().join(".claudine-tmp"));
    assert!(dir.exists());
}

/// A bare launch CWD that already carries a `.gitignore` (repo added
/// later, or a nested ignore file) must get the entry naming the
/// directory that was actually created — not the repo-scoped one.
#[test]
fn scoped_tmp_dir_outside_repo_ignores_the_directory_it_created() {
    let cwd = tempfile::tempdir().unwrap();
    let gitignore = cwd.path().join(".gitignore");
    std::fs::write(&gitignore, "target/\n").unwrap();
    let ctx = LaunchWorkspaceContext {
        launch_cwd: cwd.path().to_path_buf(),
        repo_root: None,
        child_cwd: cwd.path().to_path_buf(),
        package_context: None,
        warnings: vec![],
    };
    let dir = scoped_tmp_dir(&ctx);

    let contents = std::fs::read_to_string(&gitignore).unwrap();
    assert!(contents.lines().any(|l| l == ".claudine-tmp/"));
    assert!(!contents.contains(".claudine/tmp/"));
    assert!(dir.ends_with(".claudine-tmp"));
}

#[test]
fn scoped_tempfile_creates_file_in_base() {
    let base = tempfile::tempdir().unwrap();
    let file = scoped_tempfile(base.path(), "test-prefix-").unwrap();
    let path = file.path();
    assert!(path.starts_with(base.path()));
    assert!(
        path.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("test-prefix-")
    );
    assert!(path.extension().unwrap() == "md");
    assert!(path.exists());
}

#[test]
fn maybe_gitignore_appends_once() {
    let repo = tempfile::tempdir().unwrap();
    let gitignore = repo.path().join(".gitignore");
    std::fs::write(&gitignore, "target/\n").unwrap();

    maybe_gitignore(repo.path(), ".claudine/tmp/");
    let contents = std::fs::read_to_string(&gitignore).unwrap();
    assert!(contents.contains(".claudine/tmp/"));
    assert_eq!(contents.matches(".claudine/tmp/").count(), 1);

    // Idempotent: second call must not append a duplicate.
    maybe_gitignore(repo.path(), ".claudine/tmp/");
    let contents2 = std::fs::read_to_string(&gitignore).unwrap();
    assert_eq!(contents2.matches(".claudine/tmp/").count(), 1);
}

#[test]
fn maybe_gitignore_noop_when_missing() {
    let repo = tempfile::tempdir().unwrap();
    // No .gitignore present — should not panic or create one.
    maybe_gitignore(repo.path(), ".claudine/tmp/");
    assert!(!repo.path().join(".gitignore").exists());
}

#[test]
fn maybe_gitignore_noop_when_already_present() {
    let repo = tempfile::tempdir().unwrap();
    let gitignore = repo.path().join(".gitignore");
    std::fs::write(&gitignore, ".claudine/tmp/\n").unwrap();

    maybe_gitignore(repo.path(), ".claudine/tmp/");
    let contents = std::fs::read_to_string(&gitignore).unwrap();
    assert_eq!(contents, ".claudine/tmp/\n");
}

// -----------------------------------------------------------------------
// Phase 4 — spec-driven dispatcher tests
// -----------------------------------------------------------------------

#[test]
fn gemini_append_composes_existing_gemini_md() {
    let scoped_tmp = tempfile::tempdir().unwrap();
    let fake_home = tempfile::tempdir().unwrap();
    let gemini_dir = fake_home.path().join(".gemini");
    std::fs::create_dir_all(&gemini_dir).unwrap();
    std::fs::write(gemini_dir.join("GEMINI.md"), "Existing Gemini content.").unwrap();

    let spec = SystemPromptSpec {
        append: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
        },
        replace: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
        },
        memory_files: &[],
    };

    let app = apply_system_prompt_via_spec(
        &spec,
        SystemPromptMode::Append,
        false,
        "Overlay content.",
        Some(&gemini_dir),
        scoped_tmp.path(),
    )
    .unwrap();

    assert_eq!(app.args.len(), 0);
    assert_eq!(app.env.len(), 1);
    assert_eq!(app.env[0].0, "GEMINI_SYSTEM_MD");
    assert_eq!(app.artifacts.len(), 1);

    // Verify the merged content
    let tmp_path = PathBuf::from(app.env[0].1.to_str().unwrap());
    let merged = std::fs::read_to_string(&tmp_path).unwrap();
    assert_eq!(merged, "Existing Gemini content.\n\nOverlay content.");
}

#[test]
fn gemini_append_reports_an_unreadable_existing_prompt() {
    use claudine::provider::{Provider, provider_info};

    let provider_dir = tempfile::tempdir().unwrap();
    let scoped_tmp = tempfile::tempdir().unwrap();
    let prompt = provider_dir.path().join("GEMINI.md");
    std::fs::write(&prompt, [0xff]).unwrap();
    let error = apply_system_prompt_via_spec(
        provider_info(Provider::Gemini).system_prompt, SystemPromptMode::Append, false,
        "overlay", Some(provider_dir.path()), scoped_tmp.path(),
    ).unwrap_err();
    let occurrence = crate::output::error_walker::selected_occurrence(error.as_ref()).unwrap();
    assert_eq!(occurrence.facts().classification.as_str(), "system/file/not-readable");
    assert_eq!(occurrence.facts().detail()["operation"], "read");
    assert_eq!(occurrence.facts().detail()["path"], biscuit_file::to_forward_slash_string(&prompt));
    assert_eq!(occurrence.facts().detail()["reason"], "system_prompt_file");
    darkmatter::user_events::producer_contracts::check_occurrence("claudine_cli.runtime_inputs", &occurrence)
        .unwrap_or_else(|mismatch| panic!("{mismatch}"));
    let message = occurrence.finished().message().replace('\\', "");
    assert!(message.contains(&format!("`{}` could not be read.", biscuit_file::to_forward_slash_string(&prompt))), "{message}");
    assert_eq!(std::fs::read_dir(scoped_tmp.path()).unwrap().count(), 0);
    let library_event = claudine::diagnostics::user_events::selected(error.as_ref()).unwrap().finished();
    assert!(std::sync::Arc::ptr_eq(&library_event, &occurrence.finished()));
}

#[test]
fn system_prompt_write_failure_retains_the_typed_operation_and_source() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("system-prompt.md");
    let error = SystemPromptDeliveryError::File {
        path: path.clone(),
        operation: SystemPromptFileOperation::Write,
        source: std::io::Error::new(std::io::ErrorKind::WriteZero, "fixture write stopped"),
    }.into_captured_report();
    let occurrence = claudine::diagnostics::user_events::selected(error.as_ref()).unwrap();
    assert_eq!(occurrence.facts().classification.as_str(), "system/file/not-writable");
    assert_eq!(occurrence.facts().detail()["operation"], "write");
    assert_eq!(occurrence.facts().detail()["path"], biscuit_file::to_forward_slash_string(&path));
    assert_eq!(occurrence.facts().detail()["reason"], "system_prompt_file");
    assert_eq!(occurrence.facts().detail()["os_error"], "fixture write stopped");
    darkmatter::user_events::producer_contracts::check_occurrence("claudine_cli.runtime_inputs", &occurrence)
        .unwrap_or_else(|mismatch| panic!("{mismatch}"));
    assert_ne!(occurrence.finished().message(), "The message for this event could not be prepared.");
    assert!(error.chain().any(|cause| cause.downcast_ref::<std::io::Error>()
        .is_some_and(|source| source.kind() == std::io::ErrorKind::WriteZero)));
}

#[test]
fn gemini_replace_writes_only_overlay() {
    let scoped_tmp = tempfile::tempdir().unwrap();
    let fake_home = tempfile::tempdir().unwrap();
    let gemini_dir = fake_home.path().join(".gemini");
    std::fs::create_dir_all(&gemini_dir).unwrap();
    std::fs::write(gemini_dir.join("GEMINI.md"), "Existing Gemini content.").unwrap();

    let spec = SystemPromptSpec {
        append: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
        },
        replace: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
        },
        memory_files: &[],
    };

    let app = apply_system_prompt_via_spec(
        &spec,
        SystemPromptMode::Replace,
        false,
        "Replacement content.",
        Some(&gemini_dir),
        scoped_tmp.path(),
    )
    .unwrap();

    assert_eq!(app.args.len(), 0);
    assert_eq!(app.env.len(), 1);
    assert_eq!(app.env[0].0, "GEMINI_SYSTEM_MD");

    let tmp_path = PathBuf::from(app.env[0].1.to_str().unwrap());
    let content = std::fs::read_to_string(&tmp_path).unwrap();
    assert_eq!(content, "Replacement content.");
}

#[test]
fn codex_append_exceeds_64kb_limit() {
    let scoped_tmp = tempfile::tempdir().unwrap();
    let huge_content = "x".repeat(CODEX_INLINE_LIMIT_BYTES + 1);

    let spec = SystemPromptSpec {
        append: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::ConfigKeyInline {
                flag: "-c",
                key: "developer_instructions",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::ConfigKeyInline {
                flag: "-c",
                key: "developer_instructions",
            },
        },
        replace: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::ConfigKeyFile {
                flag: "-c",
                key: "model_instructions_file",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::ConfigKeyFile {
                flag: "-c",
                key: "model_instructions_file",
            },
        },
        memory_files: &[],
    };

    let result = apply_system_prompt_via_spec(
        &spec,
        SystemPromptMode::Append,
        false,
        &huge_content,
        None,
        scoped_tmp.path(),
    );

    assert!(result.is_err());
    let report = result.unwrap_err();
    assert!(report.chain().any(|cause| cause.to_string().contains("64KB argv limit")), "the native refusal stays in the chain: {report:?}");
    // F2/L1: the refusal's occurrence carries only its typed operands, and
    // its template writes the message.
    let occurrence = crate::output::error_walker::selected_occurrence(report.as_ref()).expect("a captured refusal");
    assert_eq!(occurrence.facts().classification.as_str(), "command/invalid-value");
    darkmatter::user_events::producer_contracts::check_occurrence("claudine_cli.wrapper_arguments", &occurrence)
        .unwrap_or_else(|mismatch| panic!("{mismatch}"));
    assert_eq!(occurrence.facts().detail(), &serde_json::json!({"reason":"inline_system_prompt_too_large", "provider":"codex",
        "option":"--append-system-prompt", "count":CODEX_INLINE_LIMIT_BYTES + 1, "maximum":CODEX_INLINE_LIMIT_BYTES}));
    let event = occurrence.finished();
    assert_ne!(event.message(), "The message for this event could not be prepared.");
    assert!(!event.message().contains("64KB argv limit"), "{}", event.message());
    assert!(event.message().contains("over the 65536-byte limit codex accepts"), "{}", event.message());
}

#[test]
fn codex_append_small_content_pushes_config_key_inline() {
    let scoped_tmp = tempfile::tempdir().unwrap();

    let spec = SystemPromptSpec {
        append: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::ConfigKeyInline {
                flag: "-c",
                key: "developer_instructions",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::ConfigKeyInline {
                flag: "-c",
                key: "developer_instructions",
            },
        },
        replace: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::ConfigKeyFile {
                flag: "-c",
                key: "model_instructions_file",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::ConfigKeyFile {
                flag: "-c",
                key: "model_instructions_file",
            },
        },
        memory_files: &[],
    };

    let app = apply_system_prompt_via_spec(
        &spec,
        SystemPromptMode::Append,
        false,
        "Small prompt.",
        None,
        scoped_tmp.path(),
    )
    .unwrap();

    assert_eq!(
        app.args,
        vec!["-c", "developer_instructions=\"Small prompt.\""]
    );
    assert!(app.env.is_empty());
    assert!(app.artifacts.is_empty());
}

#[test]
fn codex_replace_writes_scoped_file_and_pushes_config_key_file() {
    let scoped_tmp = tempfile::tempdir().unwrap();

    let spec = SystemPromptSpec {
        append: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::ConfigKeyInline {
                flag: "-c",
                key: "developer_instructions",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::ConfigKeyInline {
                flag: "-c",
                key: "developer_instructions",
            },
        },
        replace: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::ConfigKeyFile {
                flag: "-c",
                key: "model_instructions_file",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::ConfigKeyFile {
                flag: "-c",
                key: "model_instructions_file",
            },
        },
        memory_files: &[],
    };

    let app = apply_system_prompt_via_spec(
        &spec,
        SystemPromptMode::Replace,
        false,
        "Replacement prompt.",
        None,
        scoped_tmp.path(),
    )
    .unwrap();

    assert_eq!(app.args.len(), 2);
    assert_eq!(app.args[0], "-c");
    assert!(app.args[1].starts_with("model_instructions_file="));
    assert!(app.env.is_empty());
    assert_eq!(app.artifacts.len(), 1);
}

#[test]
fn qwen_append_pushes_inline_flag() {
    let scoped_tmp = tempfile::tempdir().unwrap();

    let spec = SystemPromptSpec {
        append: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--append-system-prompt",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--append-system-prompt",
            },
        },
        replace: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--system-prompt",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--system-prompt",
            },
        },
        memory_files: &[],
    };

    let app = apply_system_prompt_via_spec(
        &spec,
        SystemPromptMode::Append,
        false,
        "Qwen append content.",
        None,
        scoped_tmp.path(),
    )
    .unwrap();

    assert_eq!(
        app.args,
        vec!["--append-system-prompt", "Qwen append content."]
    );
    assert!(app.env.is_empty());
    assert!(app.artifacts.is_empty());
}

#[test]
fn qwen_replace_pushes_inline_flag() {
    let scoped_tmp = tempfile::tempdir().unwrap();

    let spec = SystemPromptSpec {
        append: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--append-system-prompt",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--append-system-prompt",
            },
        },
        replace: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--system-prompt",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--system-prompt",
            },
        },
        memory_files: &[],
    };

    let app = apply_system_prompt_via_spec(
        &spec,
        SystemPromptMode::Replace,
        false,
        "Qwen replace content.",
        None,
        scoped_tmp.path(),
    )
    .unwrap();

    assert_eq!(app.args, vec!["--system-prompt", "Qwen replace content."]);
    assert!(app.env.is_empty());
    assert!(app.artifacts.is_empty());
}

#[test]
fn gemini_no_home_env_set() {
    let scoped_tmp = tempfile::tempdir().unwrap();

    let spec = SystemPromptSpec {
        append: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
        },
        replace: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::EnvVarFile {
                env_var: "GEMINI_SYSTEM_MD",
            },
        },
        memory_files: &[],
    };

    let app = apply_system_prompt_via_spec(
        &spec,
        SystemPromptMode::Append,
        false,
        "test",
        None,
        scoped_tmp.path(),
    )
    .unwrap();

    assert!(
        !app.env.iter().any(|(k, _)| k == "HOME"),
        "Gemini append must not set HOME"
    );
}

#[test]
fn codex_no_home_env_set() {
    let scoped_tmp = tempfile::tempdir().unwrap();

    let spec = SystemPromptSpec {
        append: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::ConfigKeyInline {
                flag: "-c",
                key: "developer_instructions",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::ConfigKeyInline {
                flag: "-c",
                key: "developer_instructions",
            },
        },
        replace: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::ConfigKeyFile {
                flag: "-c",
                key: "model_instructions_file",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::ConfigKeyFile {
                flag: "-c",
                key: "model_instructions_file",
            },
        },
        memory_files: &[],
    };

    let app = apply_system_prompt_via_spec(
        &spec,
        SystemPromptMode::Append,
        false,
        "test",
        None,
        scoped_tmp.path(),
    )
    .unwrap();

    assert!(
        !app.env.iter().any(|(k, _)| k == "HOME"),
        "Codex append must not set HOME"
    );
}

#[test]
fn qwen_no_home_env_set() {
    let scoped_tmp = tempfile::tempdir().unwrap();

    let spec = SystemPromptSpec {
        append: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--append-system-prompt",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--append-system-prompt",
            },
        },
        replace: claudine::provider::SystemPromptDeliveryByMode {
            interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--system-prompt",
            },
            non_interactive: claudine::provider::SystemPromptDelivery::InlineFlag {
                flag: "--system-prompt",
            },
        },
        memory_files: &[],
    };

    let app = apply_system_prompt_via_spec(
        &spec,
        SystemPromptMode::Append,
        false,
        "test",
        None,
        scoped_tmp.path(),
    )
    .unwrap();

    assert!(
        !app.env.iter().any(|(k, _)| k == "HOME"),
        "Qwen append must not set HOME"
    );
}
