//! Extraction tests for [`session_compat_key`]: each launch input the harness
//! resolves must project into the facet the resume comparison reads, so a
//! canonical refresh that changes it is named — and inputs that only differ
//! because of the resume path (stripped argv, a new follow-up prompt) must not.

use super::*;

use std::path::PathBuf;

use crate::commands::wrap::profile::profile_for_provider;

fn claude() -> &'static dyn WrapperProfile {
    profile_for_provider(Provider::Claude).expect("claude profile exists")
}

/// A minimal launch bundle carrying `args`/`env`; every other field is inert for
/// the key computation, which reads only [`AttemptLaunch::env`].
fn launch_with(args: Vec<String>, env: HashMap<OsString, OsString>) -> AttemptLaunch {
    AttemptLaunch {
        args,
        provider_tail: claudine::composition::ProviderTail::default(),
        env,
        stdin_seed: None,
        wire_prompt: None,
        timeout_config: Default::default(),
        step_timeout_user_configured: false,
        stall_timeout: None,
        stall_timeout_user_configured: false,
    }
}

/// A representative launch state and the knobs a test flips.
struct Inputs {
    provider: Provider,
    yolo: bool,
    non_interactive: bool,
    use_structured: bool,
    structured_codex: bool,
    child_cwd: PathBuf,
    /// Canonical (pre-resume-normalization) argv.
    canonical_args: Vec<String>,
    /// The effective child environment the provider is spawned with (already
    /// carrying any per-attempt overlay).
    child_env: HashMap<OsString, OsString>,
    /// MCP `#tag`s the refreshed document body selects servers with.
    document_mcp_tags: Vec<String>,
    /// The inline write-grant posture, `None` for a run that writes nothing.
    write_posture: Option<String>,
    /// The provider overlay plan the attempt launches under.
    overlay: Option<claudine::provider_overlay::OverlayPlan>,
}

impl Default for Inputs {
    fn default() -> Self {
        Self {
            provider: Provider::Claude,
            yolo: false,
            non_interactive: true,
            use_structured: true,
            structured_codex: false,
            child_cwd: PathBuf::from("/repo"),
            canonical_args: Vec::new(),
            child_env: HashMap::new(),
            document_mcp_tags: Vec::new(),
            write_posture: None,
            overlay: None,
        }
    }
}

fn key_of(inputs: &Inputs) -> SessionCompatibilityKey {
    let launch = launch_with(inputs.canonical_args.clone(), inputs.child_env.clone());
    session_compat_key(
        inputs.provider,
        claude(),
        Path::new("/usr/bin/claude"),
        &inputs.child_cwd,
        inputs.yolo,
        inputs.non_interactive,
        inputs.use_structured,
        inputs.structured_codex,
        &inputs.canonical_args,
        &inputs.document_mcp_tags,
        &launch,
        inputs.write_posture.as_deref(),
        inputs.overlay.as_ref(),
    )
}

/// The write-grant posture is part of the permission facet: a refresh that
/// moves the document's writable root (or the grant a pinned mode allows)
/// names `permission_mode`, while an unchanged posture compares equal.
#[test]
fn write_posture_moves_the_permission_facet() {
    let base = key_of(&Inputs::default());
    assert_eq!(base.permission_mode, "prompt");

    let granted = key_of(&Inputs {
        write_posture: Some("claude:accept-edits".to_string()),
        ..Default::default()
    });
    assert_eq!(granted.permission_mode, "prompt;write=claude:accept-edits");
    assert_eq!(changed_tokens(&base, &granted), ["permission_mode"]);

    let moved_root = key_of(&Inputs {
        write_posture: Some("claude:accept-edits+add-dir=/elsewhere".to_string()),
        ..Default::default()
    });
    assert_eq!(changed_tokens(&granted, &moved_root), ["permission_mode"]);

    let same = key_of(&Inputs {
        write_posture: Some("claude:accept-edits".to_string()),
        ..Default::default()
    });
    assert!(granted.incompatibilities(&same).is_empty());

    let bypass = key_of(&Inputs {
        yolo: true,
        write_posture: Some("claude:bypass".to_string()),
        ..Default::default()
    });
    assert_eq!(bypass.permission_mode, "bypass;write=claude:bypass");
}

/// The property tokens of every facet that differs from `before` to `after`.
fn changed_tokens(before: &SessionCompatibilityKey, after: &SessionCompatibilityKey) -> Vec<String> {
    before
        .incompatibilities(after)
        .iter()
        .map(|change| change.property.as_token().into_owned())
        .collect()
}

fn env_with(pairs: &[(&str, &str)]) -> HashMap<OsString, OsString> {
    pairs
        .iter()
        .map(|(k, v)| (OsString::from(k), OsString::from(v)))
        .collect()
}

#[test]
fn identical_inputs_produce_compatible_keys() {
    let base = key_of(&Inputs::default());
    let same = key_of(&Inputs::default());
    assert!(base.is_compatible(&same));
}

#[test]
fn the_model_facet_reads_the_effective_child_env() {
    let base = key_of(&Inputs::default());
    let with_model = key_of(&Inputs {
        child_env: env_with(&[("MODEL", "claude-sonnet")]),
        ..Inputs::default()
    });
    assert_eq!(with_model.model.as_deref(), Some("claude-sonnet"));
    assert_eq!(changed_tokens(&base, &with_model), ["model"]);
}

#[test]
fn changing_the_working_directory_projects_the_cwd_facet() {
    let base = key_of(&Inputs::default());
    let moved = key_of(&Inputs {
        child_cwd: PathBuf::from("/elsewhere"),
        ..Inputs::default()
    });
    assert_eq!(changed_tokens(&base, &moved), ["workspace_cwd"]);
}

#[test]
fn toggling_yolo_projects_the_permission_facet() {
    let base = key_of(&Inputs::default());
    let bypass = key_of(&Inputs {
        yolo: true,
        ..Inputs::default()
    });
    assert_eq!(changed_tokens(&base, &bypass), ["permission_mode"]);
}

#[test]
fn toggling_interactivity_projects_the_interactivity_facet() {
    let base = key_of(&Inputs::default());
    let interactive = key_of(&Inputs {
        non_interactive: false,
        ..Inputs::default()
    });
    assert_eq!(changed_tokens(&base, &interactive), ["interactivity"]);
}

#[test]
fn toggling_structured_output_projects_the_structured_facet() {
    let base = key_of(&Inputs::default());
    let text = key_of(&Inputs {
        use_structured: false,
        ..Inputs::default()
    });
    assert_eq!(
        changed_tokens(&base, &text),
        ["structured_output"]
    );
}

#[test]
fn swapping_the_provider_changes_provider_binary_and_resume_protocol() {
    let base = key_of(&Inputs::default());
    let launch = launch_with(Vec::new(), HashMap::new());
    let codex = session_compat_key(
        Provider::Codex,
        profile_for_provider(Provider::Codex).expect("codex profile"),
        Path::new("/usr/bin/codex"),
        Path::new("/repo"),
        false,
        true,
        true,
        false,
        &[],
        &[],
        &launch,
        None,
        None,
    );
    let named = changed_tokens(&base, &codex);
    for token in ["provider", "binary", "resume_protocol"] {
        assert!(named.iter().any(|named| named == token), "{token} missing from {named:?}");
    }
}

#[test]
fn a_changed_system_prompt_flag_projects_the_system_prompt_facet() {
    let base = key_of(&Inputs::default());
    let with_prompt = key_of(&Inputs {
        canonical_args: vec![
            "--append-system-prompt".to_string(),
            "be terse".to_string(),
        ],
        ..Inputs::default()
    });
    assert_eq!(
        changed_tokens(&base, &with_prompt),
        ["system_prompt"]
    );

    // A different inline system-prompt content flips the facet again.
    let other = key_of(&Inputs {
        canonical_args: vec![
            "--append-system-prompt".to_string(),
            "be verbose".to_string(),
        ],
        ..Inputs::default()
    });
    assert_eq!(
        changed_tokens(&with_prompt, &other),
        ["system_prompt"]
    );
}

/// An inline `--append-system-prompt` value that happens to name a real file
/// must be hashed as the literal string delivered to the provider, NOT as that
/// file's contents — only the `*-file` variant reads the file.
#[test]
fn an_inline_system_prompt_naming_a_file_is_hashed_as_the_literal() {
    let dir = tempfile::TempDir::new().unwrap();
    let file = dir.path().join("prompt.txt");
    let file_content = "CONTENT-FROM-FILE";
    std::fs::write(&file, file_content).unwrap();
    let path_literal = file.display().to_string();

    // Inline flag, value = the file's path.
    let inline_names_file = key_of(&Inputs {
        canonical_args: vec!["--append-system-prompt".to_string(), path_literal.clone()],
        ..Inputs::default()
    });
    // Inline flag, value = the file's *content* as a literal string.
    let inline_names_content = key_of(&Inputs {
        canonical_args: vec![
            "--append-system-prompt".to_string(),
            file_content.to_string(),
        ],
        ..Inputs::default()
    });
    // File flag, value = the file's path — reads the content.
    let file_flag = key_of(&Inputs {
        canonical_args: vec![
            "--append-system-prompt-file".to_string(),
            path_literal.clone(),
        ],
        ..Inputs::default()
    });

    // Compare the content digest alone (the substring after `=`); the flag name
    // itself legitimately differs between the inline and `-file` variants.
    let digest = |sp: &str| sp.split_once('=').map(|(_, h)| h.to_string()).unwrap();

    // The `*-file` variant reads the file, so its digest must match an inline
    // delivery of that same content...
    assert_eq!(
        digest(&file_flag.system_prompt),
        digest(&inline_names_content.system_prompt),
        "the -file variant must hash the file's content",
    );
    // ...while the inline variant that merely *names* the file must NOT — it
    // hashes the path literal the provider actually receives.
    assert_ne!(
        digest(&inline_names_file.system_prompt),
        digest(&inline_names_content.system_prompt),
        "an inline value naming a file must be hashed as the literal, not the file",
    );
}

#[test]
fn a_changed_mcp_env_projects_the_mcp_facet() {
    let base = key_of(&Inputs::default());
    let with_mcp = key_of(&Inputs {
        child_env: env_with(&[("OPENCODE_CONFIG_CONTENT", "{\"mcp\":{\"fs\":{}}}")]),
        ..Inputs::default()
    });
    assert_eq!(
        changed_tokens(&base, &with_mcp),
        ["mcp_servers"]
    );
}

/// Inputs that differ only because of the resume path — a follow-up prompt
/// substituted onto argv, or resume-normalized argv the key never reads — must
/// not perturb any facet. The key is built from the canonical argv and the
/// effective env, so a compatible resume stays compatible.
#[test]
fn resume_only_differences_do_not_change_the_key() {
    let system_prompt_args = vec![
        "--append-system-prompt".to_string(),
        "stay terse".to_string(),
    ];
    let base = key_of(&Inputs {
        canonical_args: system_prompt_args.clone(),
        child_env: env_with(&[("MODEL", "claude-sonnet")]),
        ..Inputs::default()
    });

    // The resume attempt's *bundle* argv differs (resume entrypoint, dropped
    // system-prompt flag) and its stdin follow-up differs, but the canonical
    // argv and effective env are identical — so the key is unchanged.
    let resume_launch = launch_with(
        vec!["-r".to_string(), "sess-123".to_string()],
        env_with(&[("MODEL", "claude-sonnet")]),
    );
    let resume_key = session_compat_key(
        Provider::Claude,
        claude(),
        Path::new("/usr/bin/claude"),
        Path::new("/repo"),
        false,
        true,
        true,
        false,
        &system_prompt_args,
        &[],
        &resume_launch,
        None,
        None,
    );
    assert!(
        base.is_compatible(&resume_key),
        "a resume that only re-points argv and swaps the prompt must stay compatible; \
         differed on {:?}",
        base.incompatibilities(&resume_key),
    );
}

/// A `#tag` the refreshed body added moves the MCP facet: a fresh preparation of
/// that document would select a different server set, so the live session and the
/// new plan disagree.
#[test]
fn a_changed_document_mcp_tag_projects_the_mcp_facet() {
    let base = key_of(&Inputs::default());
    let tagged = key_of(&Inputs {
        document_mcp_tags: vec!["calendar".to_string()],
        ..Inputs::default()
    });
    assert_eq!(
        changed_tokens(&base, &tagged),
        ["mcp_servers"]
    );
}

/// A pure overlay plan for `provider` under a fixed home: planning touches no
/// filesystem, so the facet projection is tested without materializing one.
fn overlay_plan(provider: Provider, reasons: &[claudine::provider_overlay::OverlayReason]) -> claudine::provider_overlay::OverlayPlan {
    let home = claudine::invocation_context::HomeBaseline::from_parts(
        Some(PathBuf::from("/home/u")),
        Default::default(),
    );
    let env = claudine::invocation_context::EnvBaseline::default();
    claudine::provider_overlay::OverlayPlanner::new(&home, &env)
        .plan(provider, reasons.iter().copied().collect())
        .expect("the fixture requests a supported reason set")
}

/// The overlay facet folds the whole plan: a launch without one reads `none`,
/// and the reason set, selector value, visible root, and exclusions all
/// appear, so two plans that show the provider a different configuration view
/// never compare equal. The per-launch root name is not part of the view, so
/// two launches of the same plan key equal.
#[test]
fn the_overlay_facet_folds_the_complete_plan() {
    use claudine::provider_overlay::OverlayReason::{Mcp, RepoResources};

    let none = key_of(&Inputs::default());
    assert_eq!(none.overlay, "none");

    let repo = key_of(&Inputs {
        overlay: Some(overlay_plan(Provider::Codex, &[RepoResources])),
        ..Default::default()
    });
    for part in [
        "provider=codex".to_string(),
        "reasons=repo_resources".to_string(),
        "CODEX_HOME=<overlay>".to_string(),
        "root=<overlay>".to_string(),
        "exclude=agents,prompts,skills".to_string(),
    ] {
        assert!(repo.overlay.contains(&part), "missing `{part}` in {}", repo.overlay);
    }
    assert_eq!(changed_tokens(&none, &repo), ["overlay"]);

    // Same selector and root, different reasons: `--repo` hides resources an
    // MCP-only overlay mirrors, so the facet must move.
    let mcp = key_of(&Inputs {
        overlay: Some(overlay_plan(Provider::Codex, &[Mcp])),
        ..Default::default()
    });
    assert!(mcp.overlay.contains("exclude="), "{}", mcp.overlay);
    assert_eq!(changed_tokens(&repo, &mcp), ["overlay"]);

    let (first, second) = (
        overlay_plan(Provider::Codex, &[RepoResources]),
        overlay_plan(Provider::Codex, &[RepoResources]),
    );
    assert_ne!(first.storage_root(), second.storage_root(), "fixture check: distinct launch roots");
    let same = key_of(&Inputs {
        overlay: Some(second),
        ..Default::default()
    });
    assert!(repo.incompatibilities(&same).is_empty(), "{} vs {}", repo.overlay, same.overlay);

    // A parent-shaped selector keeps the child segment below the launch root.
    let gemini = key_of(&Inputs {
        overlay: Some(overlay_plan(Provider::Gemini, &[Mcp])),
        ..Default::default()
    });
    assert!(gemini.overlay.contains("GEMINI_CLI_HOME=<overlay>;"), "{}", gemini.overlay);
    assert!(gemini.overlay.contains("root=<overlay>/.gemini;"), "{}", gemini.overlay);
}

/// The facet reads the plan, not the child environment: the selector already
/// sitting in the environment (the invocation's base) does not stand in for a
/// plan the attempt does not carry.
#[test]
fn the_overlay_facet_ignores_a_selector_the_plan_does_not_carry() {
    let with_env = key_of(&Inputs {
        child_env: env_with(&[("CODEX_HOME", "/home/u/.codex-overlay")]),
        ..Default::default()
    });
    assert_eq!(with_env.overlay, "none");
}

/// A refresh that moves every facet, with a credential planted in each input
/// the key reads, publishes no credential: disclosed settings are masked, and
/// the system prompt, MCP, and overlay facets name only the property.
#[test]
fn a_published_change_never_carries_a_planted_credential() {
    use claudine::provider_overlay::OverlayReason::Mcp;

    const TOKEN: &str = "sk-ant-api03-SENTINELabcdefghijklmnop";
    let base = key_of(&Inputs::default());
    let moved = key_of(&Inputs {
        yolo: true,
        non_interactive: false,
        use_structured: false,
        child_cwd: PathBuf::from(format!("/repo/API_KEY={TOKEN}")),
        canonical_args: vec![
            "--append-system-prompt".to_string(),
            format!("use API_KEY={TOKEN}"),
            "--mcp-config".to_string(),
            format!("{{\"fs\":{{\"args\":[\"--token\",\"{TOKEN}\"]}}}}"),
        ],
        child_env: env_with(&[
            ("MODEL", &format!("opus API_KEY={TOKEN}")),
            ("OPENCODE_CONFIG_CONTENT", &format!("{{\"mcp\":{{\"key\":\"{TOKEN}\"}}}}")),
        ]),
        write_posture: Some(format!("claude:accept-edits+add-dir=/{TOKEN}")),
        overlay: Some(overlay_plan(Provider::Codex, &[Mcp])),
        ..Inputs::default()
    });

    let changes = base.incompatibilities(&moved);
    assert_eq!(
        changes
            .iter()
            .map(|change| change.property.as_token().into_owned())
            .collect::<Vec<_>>(),
        [
            "model",
            "workspace_cwd",
            "permission_mode",
            "interactivity",
            "structured_output",
            "system_prompt",
            "mcp_servers",
            "overlay",
        ],
    );
    let published = serde_json::to_string(&changes).expect("changes serialize");
    assert!(!published.contains("SENTINEL"), "{published}");
    for change in &changes[5..] {
        assert_eq!((&change.before, &change.after), (&None, &None), "{change:?}");
    }
}
