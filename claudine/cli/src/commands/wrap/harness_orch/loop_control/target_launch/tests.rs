//! Unit tests for the per-attempt launch rebuild.

use super::*;
use claudine::composition::{EffectiveSelectionHints, ModelHint};

/// Scrub an ambient `MODEL` for the duration of one rebuild.
///
/// Model resolution consults the generic `MODEL` environment variable *before*
/// frontmatter (`composition::select` precedence step 3), and a Claudine-wrapped
/// agent session exports one — so on such a host the ambient value silently
/// replaces every fixture's model and these rows hard-fail. Same host-dependence
/// class as [`FIXTURE_MODEL`]'s: the rebuild must be decided by the fixture, not
/// by the developer's shell.
pub(in crate::commands::wrap::harness_orch) fn without_ambient_model() -> test_toolkit::EnvGuard {
    test_toolkit::EnvGuard::remove_safe("MODEL")
}

/// [`super::rebuild_launch_identity`] with [`without_ambient_model`] applied.
///
/// Deliberately shadows the glob-imported production function so every row in
/// this module is hardened by construction — a new test cannot forget the guard.
fn rebuild_launch_identity(
    intent: &LaunchRebuildIntent,
    cli_model: Option<&str>,
    repo_root: Option<&Path>,
    document: &MaterializedHarnessPrompt,
    source_path: Option<&Path>,
) -> Result<RebuiltLaunchIdentity, crate::commands::wrap::launch_plan::LaunchPlanError> {
    let _no_model = without_ambient_model();
    super::rebuild_launch_identity(intent, cli_model, repo_root, document, source_path)
}

/// [`super::rebuild_target_launch`] with [`without_ambient_model`] applied.
fn rebuild_target_launch(
    intent: &LaunchRebuildIntent,
    cli_model: Option<&str>,
    repo_root: Option<&Path>,
    launch_area: &Path,
    target: &MaterializedHarnessPrompt,
) -> Result<TargetLaunchRebuild, crate::commands::wrap::launch_plan::LaunchPlanError> {
    let _no_model = without_ambient_model();
    super::rebuild_target_launch(intent, cli_model, repo_root, launch_area, target)
}

/// The argv the fixture's invocation recorded. Distinctive so a test can tell
/// the verbatim shortcut from a replay at a glance.
const RECORDED_ARGV: &str = "recorded-invocation-argv";

/// The model the OpenCode fixtures below launch with.
///
/// OpenCode is the only provider whose non-interactive launch *requires* a
/// resolved model, and with none supplied the rebuild falls through to the
/// host's `~/.config/opencode/config.json`. That made these tests pass on a
/// developer machine that happens to configure OpenCode and fail with "No model
/// specified" on one that does not (review-10 finding 5).
///
/// Delivered through `rebuild_launch_identity`'s `cli_model` seam rather than a
/// `model:` frontmatter hint: an explicit CLI model resolves ahead of both the
/// process environment and the model catalog, so this fixture depends on
/// neither — and cannot rot when a real model name leaves the catalog. The
/// value is deliberately not a real model; nothing here asserts on it.
pub(in crate::commands::wrap::harness_orch) const FIXTURE_MODEL: &str = "fixture/opencode-model";

/// The launch-plan inputs the fixture invocation recorded: Goose,
/// non-interactive, no `--yolo`, no model, no body tags.
///
/// `mcp: None` deliberately — these are unit tests, and a replay that reached
/// [`launch_plan::McpRebuildInputs`] would load the host's real MCP catalog and
/// make the result depend on the developer's machine. The MCP *facet* still
/// participates (it is part of `DocumentLaunchFacets`), so tag movement is still
/// observable; only the injector call is out of scope here.
fn plan_inputs() -> launch_plan::LaunchPlanInputs {
    launch_plan::LaunchPlanInputs {
        provider_tail: claudine::composition::ProviderTail::default(),
        system_prompt_args: Vec::new(),
        system_prompt_opencode_config: None,
        system_prompt: None,
        system_prompt_cwd: PathBuf::new(),
        system_prompt_scoped_tmp: PathBuf::new(),
        sandbox_requested: false,
        mcp: None,
        opencode_config_base: None,
        kilo_config_base: None,
        codex_last_message_path: PathBuf::from("/tmp/claudine-test-last-message.txt"),
        // The provider-shaped keys the fixture invocation wrote, none of which
        // existed beforehand — so a rebuild that stops writing one clears it.
        credential_policy: launch_plan::CredentialPolicyInputs::default(),
        provider_env_baseline: HashMap::from([
            (std::ffi::OsString::from("MODEL"), None),
            (std::ffi::OsString::from("OPENCODE_CONFIG_CONTENT"), None),
            (
                std::ffi::OsString::from("CODEX_HOME"),
                Some(std::ffi::OsString::from("/home/real/codex")),
            ),
        ]),
        overlay: Some(launch_plan::OverlayRebuildInputs {
            repo_resources: false,
            mcp_requested: false,
            home: claudine::invocation_context::HomeBaseline::from_parts(
                None,
                Default::default(),
            ),
            env: claudine::invocation_context::EnvBaseline::default(),
        }),
        workspace_cwd: PathBuf::from("/repo"),
        write_grant_env: HashMap::new(),
        invocation: launch_plan::RecordedLaunch {
            write_posture: None,
            facets: launch_plan::DocumentLaunchFacets {
                provider: Provider::Goose,
                non_interactive: true,
                yolo_requested: false,
                is_inline: false,
                model: None,
                configured_model_source: None,
                mcp_body_tags: Vec::new(),
                writable_document: None,
            },
            args: vec![RECORDED_ARGV.to_string()],
            env_overlay: vec![("YOLO".into(), "false".into())],
            structured_codex: false,
            overlay: None,
        },
        replay_supported: true,
    }
}

/// A snapshot in which every provider is runnable, with a synthetic binary for
/// each.
///
/// The rebuild resolves a *switched* provider's binary through the snapshot and
/// keeps the direct route's "not installed or not on PATH" failure when it finds
/// none, so a fixture without one would run `which` against the developer's own
/// machine — passing where a provider happens to be installed and failing where
/// it is not. Every path is distinct, which is what the binary-movement
/// assertions read.
fn all_installed() -> InstalledProviderSnapshot {
    InstalledProviderSnapshot {
        runnable: claudine::provider::PROVIDERS_DISPLAY_ORDER.to_vec(),
        excluded: std::collections::BTreeSet::new(),
        all_installed: claudine::provider::PROVIDERS_DISPLAY_ORDER.to_vec(),
        binary_paths: claudine::provider::PROVIDERS_DISPLAY_ORDER
            .into_iter()
            .map(|p| (p, PathBuf::from(format!("/fixture/bin/{}", p.as_slug()))))
            .collect(),
    }
}

/// [`all_installed`] with `absent` removed — the shape a refreshed `agent:`
/// naming an unavailable provider resolves against.
fn installed_without(absent: &[Provider]) -> InstalledProviderSnapshot {
    let mut snapshot = all_installed();
    snapshot.runnable.retain(|p| !absent.contains(p));
    snapshot.all_installed.retain(|p| !absent.contains(p));
    for provider in absent {
        snapshot.binary_paths.remove(provider);
    }
    snapshot
}

#[test]
fn rebuilt_missing_binary_shares_provider_evidence_with_the_lifecycle_handler() {
    use claudine::composition::LifecycleErrorInfoExt;

    struct MissingBinary;
    impl WrapperProfile for MissingBinary {
        fn provider(&self) -> Provider { Provider::Codex }
        fn binary(&self) -> &'static str { "biscuit-test-provider-binary-unavailable-4981" }
        fn resume_settings(&self) -> crate::commands::wrap::profile::ResumeSettings {
            crate::commands::wrap::profile::ResumeSettings::NONE
        }
        fn prompt_delivery(&self, _: &[String], _: &str, _: bool) -> color_eyre::eyre::Result<crate::commands::wrap::profile::PromptDelivery> {
            unreachable!("binary resolution cannot deliver a prompt")
        }
    }
    let mut intent = intent();
    intent.installed_snapshot = Some(installed_without(&[Provider::Codex]));
    let error = resolve_binary_for(Provider::Codex, &MissingBinary, &intent).unwrap_err();
    assert!(error.to_string().starts_with("rebuilt provider binary resolution failed"));
    let event = crate::output::error_walker::selected_occurrence(&error).unwrap().finished();
    assert_eq!(event.facts().classification.as_str(), "agent/not-installed");
    assert_eq!(event.facts().detail()["provider"], "codex");
    assert!(event.message().contains(MissingBinary.binary()));
    assert!(event.message().contains(Provider::Codex.docs_url()));
    let handler = claudine::composition::LifecycleErrorInfo::from_error_or_action("harness_launch", &error);
    assert!(std::sync::Arc::ptr_eq(&handler.event.finished().unwrap(), &event));
    let seeded_handler = super::super::launch_plan_err_info(&error);
    assert!(std::sync::Arc::ptr_eq(&seeded_handler.event.finished().unwrap(), &event));
    let report = super::super::launch_plan_report(error);
    let fresh_handler = super::super::materialization_err_info(&report);
    assert!(std::sync::Arc::ptr_eq(&fresh_handler.event.finished().unwrap(), &event));
    let terminal = crate::output::error_walker::selected_occurrence(report.as_ref()).unwrap();
    assert!(std::sync::Arc::ptr_eq(&terminal.finished(), &event));
}

/// An environment carrying none of the variables model precedence consults.
///
/// Every fixture below uses it, so a `MODEL` the host shell exports (a
/// Claudine-wrapped agent session exports one into every command it launches)
/// can never out-rank a fixture's frontmatter.
fn no_ambient_env() -> claudine::invocation_context::DocumentEnvironment {
    claudine::invocation_context::DocumentEnvironment::default()
}

/// The invocation intent an unchanged run resolves against: Goose,
/// non-interactive, nothing explicit, MCP in play so a body tag counts.
pub(in crate::commands::wrap::harness_orch) fn intent() -> LaunchRebuildIntent {
    LaunchRebuildIntent {
        fixed_provider: None,
        invocation: None,
        fallback_provider: Provider::Goose,
        fallback_binary: PathBuf::from("/usr/bin/goose"),
        installed_snapshot: Some(all_installed()),
        default_non_interactive: true,
        cli_yolo: false,
        is_inline: false,
        mcp_enabled: true,
        fallback_provider_reason: ProviderResolutionReason::FavoriteAgent,
        fallback_model: None,
        dispatch_context: invocation_dispatch_context(),
        launch_plan_inputs: plan_inputs(),
        environment: no_ambient_env(),
    }
}

/// The composition-shaped dispatch context the fixture invocation published:
/// the three selection entries a moved facet must recompute, plus an
/// invocation-fixed entry a recompute must preserve.
fn invocation_dispatch_context() -> HashMap<String, serde_json::Value> {
    let mut context = HashMap::new();
    context.insert(
        "composition_file_ref".to_string(),
        serde_json::Value::String("doc.md".to_string()),
    );
    context.insert(
        "provider_selection_reason".to_string(),
        serde_json::Value::String("FavoriteAgent".to_string()),
    );
    context.insert(
        "resolved_model".to_string(),
        serde_json::Value::String(String::new()),
    );
    context.insert(
        "model_selection_reason".to_string(),
        serde_json::Value::String("ProviderDefault".to_string()),
    );
    context
}

/// Build a materialized prompt carrying a target's `model:` hint plus a
/// matching effective-frontmatter object, as canonical preparation would.
fn target_with_model(model: Option<&str>) -> MaterializedHarnessPrompt {
    let (selection_hints, frontmatter) = match model {
        Some(model) => (
            EffectiveSelectionHints {
                model: Some(ModelHint::Single(model.to_string())),
                ..EffectiveSelectionHints::default()
            },
            serde_json::json!({ "model": model }),
        ),
        None => (
            EffectiveSelectionHints::default(),
            serde_json::json!({ "title": "no model" }),
        ),
    };
    document(selection_hints, frontmatter, "body")
}

fn document(
    selection_hints: EffectiveSelectionHints,
    frontmatter: serde_json::Value,
    prompt: &str,
) -> MaterializedHarnessPrompt {
    document_with_tags(selection_hints, frontmatter, prompt, Vec::new())
}

/// A prepared document whose composed body selected `mcp_body_tags`.
///
/// The two are supplied separately on purpose: production captures the tag set
/// from the *composed* body and then lets a resume overwrite `prompt` with its
/// follow-up, so a document whose prompt and tags disagree is exactly the state
/// a resumed attempt is in.
fn document_with_tags(
    selection_hints: EffectiveSelectionHints,
    frontmatter: serde_json::Value,
    prompt: &str,
    mcp_body_tags: Vec<String>,
) -> MaterializedHarnessPrompt {
    MaterializedHarnessPrompt {
        sender: None,
        frontmatter_view: frontmatter.as_object().cloned().unwrap_or_default().into(),
        live_frontmatter: MaterializedHarnessPrompt::live_cell_from(&frontmatter, &Default::default()),
        frontmatter,
        prompt: prompt.to_string(),
        env_overrides: Vec::new(),
        selection_hints,
        inline_closure_plan: None,
        launch_schema: None,
        file_resolution_context: crate::request::test_context(),
        compose_context: None,
        document_epoch: None,
        lifecycle: None,
        runtime_state: std::sync::Arc::new(claudine::composition::RuntimeState::new()),
        loop_values: None,
        mcp_body_tags,
        attempt_pid: Default::default(),
    }
}

fn with_hints(hints: EffectiveSelectionHints) -> MaterializedHarnessPrompt {
    document(hints, serde_json::json!({ "title": "t" }), "body")
}

fn value_of<'a>(overrides: &'a [(String, String)], key: &str) -> Option<&'a str> {
    overrides
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

/// A target that pins its own `model:` resolves it into the rebuilt launch
/// identity — the `AGENT`/`MODEL`/`YOLO` env AND the early-binding context
/// that lifecycle `env.*` reads. This is the launch facet the L2 pinned-model
/// equivalence test observes through the target's `success` stack.
#[test]
fn rebuild_projects_target_model_into_env_and_context() {
    // A namespaced local-runner id is catalog-valid by construction, so this
    // is independent of the host's live model listings.
    let target = target_with_model(Some("llamacpp/probe-model-x"));
    let rebuild = rebuild_target_launch(&intent(), None, None, Path::new("."), &target).unwrap();

    assert_eq!(value_of(&rebuild.env_overrides, "AGENT"), Some("goose"));
    assert_eq!(
        value_of(&rebuild.env_overrides, "MODEL"),
        Some("llamacpp/probe-model-x"),
        "the target's own pinned model must reach the launch env",
    );
    assert_eq!(value_of(&rebuild.env_overrides, "YOLO"), Some("false"));
    assert_eq!(
        rebuild.prepared_context.env().get("MODEL").map(String::as_str),
        Some("llamacpp/probe-model-x"),
        "the lifecycle early-binding context must carry the target's model",
    );
}

/// Explicit `--model` is immutable invocation intent: it stays authoritative
/// over the target's frontmatter `model:` exactly as it would for a direct
/// invocation under the same CLI arguments.
#[test]
fn rebuild_keeps_explicit_cli_model_authoritative() {
    let target = target_with_model(Some("llamacpp/probe-model-x"));
    let rebuild = rebuild_target_launch(
        &intent(),
        Some("llamacpp/cli-pinned"),
        None,
        Path::new("."),
        &target,
    )
    .unwrap();

    assert_eq!(
        value_of(&rebuild.env_overrides, "MODEL"),
        Some("llamacpp/cli-pinned"),
        "explicit --model must win over the target frontmatter model",
    );
}

/// The rebuild's environment seam feeds the *real* precedence chain, both of
/// its environment steps.
///
/// Without this, [`no_ambient_env`] would be indistinguishable from a seam that
/// dropped environment precedence altogether: every other fixture here supplies
/// an empty environment, so all of them would still pass while a production run
/// silently stopped honoring `MODEL` and `GOOSE_MODEL`.
#[test]
fn the_supplied_environment_outranks_the_targets_frontmatter_model() {
    let target = target_with_model(Some("llamacpp/frontmatter"));

    let mut generic = intent();
    generic.environment = [("MODEL", "llamacpp/from-generic-env")].into_iter().collect();
    let rebuild = rebuild_target_launch(&generic, None, None, Path::new("."), &target).unwrap();
    assert_eq!(
        value_of(&rebuild.env_overrides, "MODEL"),
        Some("llamacpp/from-generic-env"),
        "a `MODEL` in the supplied environment must reach the shared chain's step 3",
    );

    // Goose is the fixture provider, so `GOOSE_MODEL` is its step-2 variable.
    let mut provider_specific = intent();
    provider_specific.environment = [
        ("GOOSE_MODEL", "llamacpp/from-provider-env"),
        ("MODEL", "llamacpp/from-generic-env"),
    ]
    .into_iter()
    .collect();
    let rebuild =
        rebuild_target_launch(&provider_specific, None, None, Path::new("."), &target).unwrap();
    assert_eq!(
        value_of(&rebuild.env_overrides, "MODEL"),
        Some("llamacpp/from-provider-env"),
        "the provider's own model variable must reach step 2, ahead of the generic `MODEL`",
    );

    // The control: with the same document and an empty environment, the
    // frontmatter wins — so the two assertions above discriminate.
    let rebuild = rebuild_target_launch(&intent(), None, None, Path::new("."), &target).unwrap();
    assert_eq!(
        value_of(&rebuild.env_overrides, "MODEL"),
        Some("llamacpp/frontmatter"),
    );
}

/// The environment an attempt's child actually receives: the invocation's base,
/// then the rebuilt plan's patch, then the document's `AGENT`/`MODEL`/`YOLO`
/// triple — the same order [`super::super::super::build_harness_launch`] applies
/// them in.
///
/// Asserting on this rather than on the overlay vector is the point: an overlay
/// that merely *omits* a key looks identical to one that clears it, and the
/// difference is exactly what reaches the provider process.
fn effective_child_env(
    base: &[(&str, &str)],
    rebuilt: &RebuiltLaunchIdentity,
) -> HashMap<std::ffi::OsString, std::ffi::OsString> {
    let mut env: HashMap<std::ffi::OsString, std::ffi::OsString> = base
        .iter()
        .map(|(key, value)| ((*key).into(), (*value).into()))
        .collect();
    for change in &rebuilt.launch_env {
        match change {
            launch_plan::EnvChange::Set(key, value) => {
                env.insert(key.clone(), value.clone());
            }
            launch_plan::EnvChange::Remove(key) => {
                env.remove(key);
            }
        }
    }
    for (key, value) in &rebuilt.env_overrides {
        env.insert(key.clone().into(), value.clone().into());
    }
    env
}

/// The fixture intent, opened with a pinned model so a refresh can drop it.
fn intent_with_opening_model(model: &str) -> LaunchRebuildIntent {
    let mut intent = intent();
    intent.launch_plan_inputs.invocation.facets.model = Some(model.to_string());
    intent
}

/// Review-9 finding 2 — a refresh that drops `model:` clears `MODEL` from the
/// **child environment**, not merely from the overlay vector.
///
/// The overlay is applied over the invocation's base environment, which already
/// carries the opening document's `MODEL`. Omitting the key therefore left the
/// stale value in place; only a removal actually reaches the provider process
/// without it.
#[test]
fn rebuild_omits_model_when_target_pins_none() {
    let base = [("MODEL", "llamacpp/opening-model"), ("PATH", "/usr/bin")];
    let rebuilt = rebuild_launch_identity(
        &intent_with_opening_model("llamacpp/opening-model"),
        None,
        None,
        &target_with_model(None),
        None,
    )
    .unwrap();

    assert_eq!(value_of(&rebuilt.env_overrides, "AGENT"), Some("goose"));
    assert_eq!(
        value_of(&rebuilt.env_overrides, "MODEL"),
        None,
        "no frontmatter model means no MODEL overlay",
    );

    let env = effective_child_env(&base, &rebuilt);
    assert!(
        !env.contains_key(std::ffi::OsStr::new("MODEL")),
        "the child must not inherit the opening document's model; got {env:?}",
    );
    assert_eq!(
        env.get(std::ffi::OsStr::new("PATH")).map(|v| v.as_os_str()),
        Some(std::ffi::OsStr::new("/usr/bin")),
        "the patch must touch only the provider-owned half of the environment",
    );
}

/// Review-9 finding 2 — the same rule for provider-specific base values. A
/// retry that leaves OpenCode must not hand the new provider OpenCode's inline
/// config, and one that leaves an overlay provider must get the user's own
/// selector value back rather than the previous provider's overlay.
#[test]
fn a_provider_switch_clears_the_opening_providers_environment() {
    let base = [
        ("OPENCODE_CONFIG_CONTENT", "{\"opening\":true}"),
        ("CODEX_HOME", "/home/real/.claudine/.codex"),
        ("PATH", "/usr/bin"),
    ];
    let rebuilt = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Gemini)),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();

    let env = effective_child_env(&base, &rebuilt);
    assert!(
        !env.contains_key(std::ffi::OsStr::new("OPENCODE_CONFIG_CONTENT")),
        "OpenCode's inline config must not reach a Gemini retry; got {env:?}",
    );
    assert_eq!(
        env.get(std::ffi::OsStr::new("CODEX_HOME")).map(|v| v.as_os_str()),
        Some(std::ffi::OsStr::new("/home/real/codex")),
        "an overlay selector the rebuild does not re-apply must fall back to the \
         user's ambient value; got {env:?}",
    );
}

/// Non-secret stand-in for a credential Codex admits and Goose does not.
const FIXTURE_OPENAI_KEY: &str = "fixture-openai-not-a-real-key";

/// The fixture intent carrying an ambient credential the opening Goose profile
/// would have stripped.
fn intent_with_ambient_credential() -> LaunchRebuildIntent {
    let mut intent = intent();
    intent.launch_plan_inputs.credential_policy = launch_plan::CredentialPolicyInputs {
        ambient: HashMap::from([(
            std::ffi::OsString::from("OPENAI_API_KEY"),
            std::ffi::OsString::from(FIXTURE_OPENAI_KEY),
        )]),
        explicit_include: std::collections::HashSet::new(),
    };
    intent
}

/// Review-10 finding 1 — a Goose → Codex switch reaches the child with the
/// ambient credential Codex admits, which Goose's allow-list had removed from
/// the base environment.
#[test]
fn a_provider_switch_readmits_a_credential_the_target_admits() {
    let base = [("PATH", "/usr/bin")];
    let rebuilt = rebuild_launch_identity(
        &intent_with_ambient_credential(),
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Codex)),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();

    let env = effective_child_env(&base, &rebuilt);
    assert_eq!(
        env.get(std::ffi::OsStr::new("OPENAI_API_KEY"))
            .map(|v| v.as_os_str()),
        Some(std::ffi::OsStr::new(FIXTURE_OPENAI_KEY)),
        "Codex admits OPENAI_API_KEY, so a switch onto it must recover the \
         ambient value; got {env:?}",
    );
}

/// Review-10 finding 1, leak direction — a Codex → Goose switch removes an
/// ambient credential the base environment carries but Goose never admits.
#[test]
fn a_provider_switch_strips_a_credential_the_target_rejects() {
    let base = [("OPENAI_API_KEY", FIXTURE_OPENAI_KEY), ("PATH", "/usr/bin")];
    let mut intent = intent_with_ambient_credential();
    intent.launch_plan_inputs.invocation.facets.provider = Provider::Codex;
    let rebuilt = rebuild_launch_identity(
        &intent,
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Goose)),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();

    let env = effective_child_env(&base, &rebuilt);
    assert!(
        !env.contains_key(std::ffi::OsStr::new("OPENAI_API_KEY")),
        "Goose admits no credential keys, so Codex's ambient key must not reach \
         it; got {env:?}",
    );
    assert_eq!(
        env.get(std::ffi::OsStr::new("PATH")).map(|v| v.as_os_str()),
        Some(std::ffi::OsStr::new("/usr/bin")),
        "sanitation is scoped to sensitive keys; got {env:?}",
    );
}

/// The composed system-prompt body the fixture invocation captured.
const COMPOSED_SYSTEM_PROMPT: &str = "stay terse";

/// The fixture intent carrying a resolved system prompt, plus the scoped temp
/// directory a provider-move re-delivery writes its file into.
///
/// The returned [`tempfile::TempDir`] must outlive the rebuild: it is the
/// directory, not the artifact, and dropping it early would remove the file for
/// a reason unrelated to what the test measures.
fn intent_with_system_prompt(
    mode: claudine::system_prompt::SystemPromptMode,
) -> (LaunchRebuildIntent, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let discovered = dir.path().join("system-prompt.md");
    std::fs::write(&discovered, COMPOSED_SYSTEM_PROMPT).unwrap();

    let mut intent = intent();
    intent.launch_plan_inputs.system_prompt = Some(
        claudine::system_prompt::ResolvedSystemPrompt::Ready(
            claudine::system_prompt::PreparedSystemPrompt {
                mode,
                source: claudine::system_prompt::SystemPromptSource::StandardDiscovered {
                    path: discovered,
                    scope: claudine::system_prompt::StandardPromptScope::Repo,
                },
                raw_text: COMPOSED_SYSTEM_PROMPT.to_string(),
                composed_markdown: COMPOSED_SYSTEM_PROMPT.to_string(),
                non_interactive_appendix: None,
            },
        ),
    );
    intent.launch_plan_inputs.system_prompt_cwd = dir.path().to_path_buf();
    intent.launch_plan_inputs.system_prompt_scoped_tmp = dir.path().to_path_buf();
    (intent, dir)
}

/// Every filesystem path the rebuilt bundle hands the child: argv tokens and
/// environment values alike, since file-backed delivery uses both.
fn referenced_existing_files(rebuilt: &RebuiltLaunchIdentity) -> Vec<PathBuf> {
    let from_args = rebuilt.args.iter().cloned();
    let from_env = rebuilt.launch_env.iter().filter_map(|change| match change {
        launch_plan::EnvChange::Set(_, value) => Some(value.to_string_lossy().into_owned()),
        launch_plan::EnvChange::Remove(_) => None,
    });
    from_args
        .chain(from_env)
        // `-c model_instructions_file=/path` names its path after an `=`.
        .map(|token| match token.split_once('=') {
            Some((_, tail)) => tail.to_string(),
            None => token,
        })
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .collect()
}

/// Review-10 finding 4 — a provider switch's system-prompt temp file survives
/// the `LaunchPlan` that wrote it.
///
/// File-backed delivery puts a *path* in the argv (Codex's replacement config
/// file) or in the child environment (Gemini's `GEMINI_SYSTEM_MD`), never the
/// content. The plan that created the `NamedTempFile` is consumed inside
/// `rebuild_launch_identity`, so unless the rebuilt bundle takes ownership the
/// file is unlinked when the builder returns — before `build_harness_launch`
/// spawns anything, and the provider then reads nothing.
///
/// The final assertion is the other half of the contract: the file is bound to
/// the bundle's lifetime, so dropping the bundle (which the attempt does only
/// after the child has exited) still cleans it up.
#[test]
fn a_provider_switch_keeps_its_system_prompt_file_alive_past_the_plan() {
    for (provider, mode) in [
        (
            Provider::Gemini,
            claudine::system_prompt::SystemPromptMode::Append,
        ),
        (
            Provider::Codex,
            claudine::system_prompt::SystemPromptMode::Replace,
        ),
    ] {
        let (intent, _scoped_tmp) = intent_with_system_prompt(mode);
        let rebuilt = rebuild_launch_identity(
            &intent,
            None,
            None,
            &with_hints(EffectiveSelectionHints {
                agent: Some(AgentHint::Single(provider)),
                ..EffectiveSelectionHints::default()
            }),
            None,
        )
        .unwrap();

        let referenced = referenced_existing_files(&rebuilt);
        let delivered: Vec<String> = referenced
            .iter()
            .filter_map(|path| std::fs::read_to_string(path).ok())
            .collect();
        // `contains`, not equality: Gemini's append delivery merges the host's
        // own `~/.gemini/GEMINI.md` ahead of the composed body.
        assert!(
            delivered
                .iter()
                .any(|body| body.contains(COMPOSED_SYSTEM_PROMPT)),
            "the {provider} launch must still be able to read its system-prompt \
             file after the plan was consumed; argv {:?}, env {:?}",
            rebuilt.args,
            rebuilt.launch_env,
        );

        let paths = referenced;
        drop(rebuilt);
        assert!(
            paths.iter().all(|path| !path.exists()),
            "the artifacts are bound to the bundle, so dropping it must clean \
             them up; {paths:?} survived",
        );
    }
}

/// The property the whole R8 comparison rests on: the rebuild is a pure
/// function of (document, intent), so an unchanged document cannot produce a
/// false refusal no matter how many attempts run.
#[test]
fn an_unchanged_document_rebuilds_to_an_identical_identity() {
    let doc = target_with_model(Some("llamacpp/probe-model-x"));
    let first = rebuild_launch_identity(&intent(), None, None, &doc, None).unwrap();
    let second = rebuild_launch_identity(&intent(), None, None, &doc, None).unwrap();

    assert_eq!(first.provider, second.provider);
    assert_eq!(first.binary_path, second.binary_path);
    assert_eq!(first.non_interactive, second.non_interactive);
    assert_eq!(first.yolo, second.yolo);
    assert_eq!(first.use_structured, second.use_structured);
    assert_eq!(first.codex_output.is_some(), second.codex_output.is_some());
    assert_eq!(first.mcp_tags, second.mcp_tags);
    assert_eq!(first.env_overrides, second.env_overrides);
    assert_eq!(first.dispatch_context, second.dispatch_context);
}

/// The single-bundle seam's safety property.
///
/// The attempt used to rebuild twice: once without a source path, whose
/// `env_overrides` overlaid the child environment, and once *with* one, whose
/// result fed the compatibility key. Collapsing them into the one call that
/// passes the source path is only sound if the source path moves no launch
/// facet — otherwise the surviving call would hand the child a different
/// environment than the deleted one did.
///
/// The source path once moved [`RebuiltLaunchIdentity::mcp_tags`], because the
/// rebuild lexed it. It no longer does: the tag set arrives on the prepared
/// document, and the path survives only as the subject of an
/// unavailable-provider diagnostic (review-11 findings 2 and 3).
#[test]
fn the_source_path_moves_no_facet_of_a_bundle() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("doc.md");
    std::fs::write(&source, "---\ntitle: t\n---\nwork on #calendar today\n").unwrap();
    let doc = target_with_model(Some("llamacpp/probe-model-x"));

    let env_only = rebuild_launch_identity(&intent(), None, None, &doc, None).unwrap();
    let with_source =
        rebuild_launch_identity(&intent(), None, None, &doc, Some(source.as_path())).unwrap();

    assert_eq!(
        env_only.env_overrides, with_source.env_overrides,
        "the one surviving rebuild must hand the child exactly the environment \
         the deleted env-only rebuild did",
    );
    assert_eq!(env_only.provider, with_source.provider);
    assert_eq!(env_only.binary_path, with_source.binary_path);
    assert_eq!(env_only.non_interactive, with_source.non_interactive);
    assert_eq!(env_only.yolo, with_source.yolo);
    assert_eq!(env_only.use_structured, with_source.use_structured);
    assert_eq!(
        env_only.codex_output.is_some(),
        with_source.codex_output.is_some()
    );
    assert_eq!(
        env_only.mcp_tags, with_source.mcp_tags,
        "the tag set is the prepared document's, so a source carrying its own \
         `#tag` may not move it",
    );
    assert!(
        with_source.mcp_tags.is_empty(),
        "and that prepared set is what governs — not the `#calendar` on disk",
    );
}

/// Frontmatter `agent:` moves the provider — and with it the binary and the
/// resume protocol the compatibility key reads.
#[test]
fn frontmatter_agent_moves_the_provider_and_its_binary() {
    let base = rebuild_launch_identity(&intent(), None, None, &with_hints(
        EffectiveSelectionHints::default(),
    ), None).unwrap();
    let switched = rebuild_launch_identity(&intent(), None, None, &with_hints(
        EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Claude)),
            ..EffectiveSelectionHints::default()
        },
    ), None).unwrap();

    assert_eq!(base.provider, Provider::Goose);
    assert_eq!(switched.provider, Provider::Claude);
    assert_ne!(
        base.binary_path, switched.binary_path,
        "a provider switch must move the binary the key records",
    );
}

/// Explicit CLI provider selection is immutable invocation intent: a
/// frontmatter `agent:` cannot move it, so it can never refuse a resume.
#[test]
fn an_explicit_cli_provider_pins_the_rebuilt_provider() {
    let pinned = LaunchRebuildIntent {
        fixed_provider: Some(Provider::Goose),
        ..intent()
    };
    let rebuilt = rebuild_launch_identity(&pinned, None, None, &with_hints(
        EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Claude)),
            ..EffectiveSelectionHints::default()
        },
    ), None).unwrap();

    assert_eq!(rebuilt.provider, Provider::Goose);
}

/// **Review-11 finding 4** — the per-attempt bundle carries the rebuilt
/// provider's capability warnings, and the command's output policy is what
/// decides whether they are shown.
///
/// The rebuild is where a provider switch's warnings are *born* — the invocation
/// asked Goose, and only the replay asks Claude — so a bundle that dropped them
/// left the attempt with nothing to render. Both suppressing verbosities are
/// asserted against the same populated bundle, which is what proves the gate
/// suppresses rather than the fixture producing nothing to suppress.
#[test]
fn the_rebuilt_bundle_carries_warnings_that_the_output_policy_gates() {
    // Goose implements no sandbox and Claude does not either, but the request
    // only reaches a *rebuilt* provider's `apply_sandbox` on the replay path, so
    // the switch below is what populates the list.
    let mut intent = intent();
    intent.launch_plan_inputs.sandbox_requested = true;

    let switched = rebuild_launch_identity(
        &intent,
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Claude)),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();

    assert!(
        !switched.warnings.is_empty(),
        "the switched bundle must carry the rebuilt provider's capability \
         warnings; got {:?}",
        switched.warnings,
    );
    assert_eq!(
        super::super::launch_warnings_to_render(
            &switched,
            claudine::stream::stderr::Verbosity::Normal
        ),
        switched.warnings.as_slice(),
        "an ordinary run renders every warning the bundle carries",
    );
    for suppressed in [
        claudine::stream::stderr::Verbosity::Quiet,
        claudine::stream::stderr::Verbosity::Silent,
    ] {
        assert!(
            super::super::launch_warnings_to_render(&switched, suppressed).is_empty(),
            "`{suppressed:?}` must suppress the replay's warnings exactly as it \
             suppresses the direct command's",
        );
    }
}

// ── Review-11 finding 2: refreshed selection obeys the invocation snapshot ───
//
// The refreshed `agent:` used to be accepted unchecked — a scalar always, a list
// by falling back to its first *unavailable* entry — and the missing binary was
// then papered over with the profile's bare executable name. A retry could
// therefore pass canonical preparation, fire `start`, and only die at `exec`,
// where a direct invocation of the same document refuses during selection.
//
// These rows pin both halves: the rebuild refuses, and it refuses with the
// diagnostic the direct non-interactive route produces for the same document.

/// The `CompositionError` a direct non-interactive invocation of `hints` raises
/// against `snapshot`.
///
/// Built from the same canonical gate the production direct route runs
/// (`composition::provider_for_state_non_tty`, reached from
/// `resolve_live_target_with_tty` with no TTY), so this is a real comparison and
/// not a restatement of the rebuild's own behavior.
fn direct_selection_error(
    hints: &EffectiveSelectionHints,
    snapshot: &InstalledProviderSnapshot,
    source_path: &Path,
) -> claudine::composition::CompositionError {
    let state = claudine::composition::classify_agent_resolution(hints, snapshot);
    crate::commands::wrap::composition::provider_for_state_non_tty(&state, snapshot, source_path)
        .expect_err("the fixture snapshot runs none of the hinted providers")
}

/// The refusal a rebuild against `snapshot` produces for `hints`.
fn rebuild_selection_error(
    hints: EffectiveSelectionHints,
    snapshot: InstalledProviderSnapshot,
    source_path: &Path,
) -> launch_plan::LaunchPlanError {
    let intent = LaunchRebuildIntent {
        installed_snapshot: Some(snapshot),
        ..intent()
    };
    rebuild_launch_identity(&intent, None, None, &with_hints(hints), Some(source_path))
        .err()
        .expect("an unavailable provider must refuse the rebuild")
}

/// Assert the rebuild refused with the *same* typed diagnostic the direct route
/// raises — variant, classified state, and installed list alike.
fn assert_matches_direct_refusal(
    hints: EffectiveSelectionHints,
    snapshot: InstalledProviderSnapshot,
) {
    let source = Path::new("/fixture/doc.md");
    let direct = direct_selection_error(&hints, &snapshot, source);
    let rebuilt = rebuild_selection_error(hints, snapshot, source);
    let handler = super::super::launch_plan_err_info(&rebuilt).user_event().unwrap();
    let terminal = crate::output::error_walker::selected_occurrence(&rebuilt).unwrap().finished();
    let direct_event = direct.user_event_occurrence().unwrap().finished();
    assert_eq!(terminal.facts().classification, direct_event.facts().classification);
    assert_eq!(terminal.facts().detail(), direct_event.facts().detail());
    assert!(std::sync::Arc::ptr_eq(&handler, &terminal));

    let launch_plan::LaunchPlanError::ProviderUnavailable(refusal) = &rebuilt else {
        panic!("the refusal must keep its selection identity, got: {rebuilt:?}");
    };
    let (
        claudine::composition::CompositionError::AgentResolutionFailed {
            source_path: got_path,
            state: got_state,
            installed: got_installed,
        },
        claudine::composition::CompositionError::AgentResolutionFailed {
            source_path: want_path,
            state: want_state,
            installed: want_installed,
        },
    ) = (refusal.presented(), &direct)
    else {
        panic!("both routes must raise AgentResolutionFailed; got {refusal:?} vs {direct:?}");
    };
    assert_eq!(got_state, want_state, "the classified state must match direct selection");
    assert_eq!(got_path, want_path);
    assert_eq!(got_installed, want_installed);
    let report = super::super::launch_plan_report(rebuilt);
    let terminal_report = crate::output::error_walker::selected_occurrence(report.as_ref()).unwrap().finished();
    assert!(std::sync::Arc::ptr_eq(&handler, &terminal_report));
}

/// A refreshed `agent:` scalar naming a provider the invocation's snapshot does
/// not run refuses as `SingleNotInstalled`, exactly as invoking that document
/// directly does — no bare-name binary, no spawn.
#[test]
fn a_refreshed_unavailable_scalar_agent_refuses_like_direct_selection() {
    let hints = EffectiveSelectionHints {
        agent: Some(AgentHint::Single(Provider::Claude)),
        ..EffectiveSelectionHints::default()
    };
    let snapshot = installed_without(&[Provider::Claude]);

    // Precondition: the state under comparison really is the scalar one.
    assert!(
        matches!(
            claudine::composition::classify_agent_resolution(&hints, &snapshot),
            claudine::composition::AgentResolutionState::SingleNotInstalled {
                provider: Provider::Claude
            }
        ),
        "fixture check: an unavailable scalar must classify as SingleNotInstalled",
    );

    assert_matches_direct_refusal(hints, snapshot);
}

/// A refreshed `agent:` list with no runnable member refuses as
/// `ZeroInstalledList` rather than silently launching its first entry — the
/// deliberate fallback that made the old rule diverge from direct selection.
#[test]
fn a_refreshed_agent_list_with_no_runnable_member_refuses_like_direct_selection() {
    let hints = EffectiveSelectionHints {
        agent: Some(AgentHint::List(vec![Provider::Claude, Provider::Codex])),
        ..EffectiveSelectionHints::default()
    };
    let snapshot = installed_without(&[Provider::Claude, Provider::Codex]);

    assert!(
        matches!(
            claudine::composition::classify_agent_resolution(&hints, &snapshot),
            claudine::composition::AgentResolutionState::ZeroInstalledList { .. }
        ),
        "fixture check: a list with no runnable member must classify as ZeroInstalledList",
    );

    assert_matches_direct_refusal(hints, snapshot);
}

/// The refusal is scoped to *unavailable* providers: a list whose later entry is
/// runnable still selects that entry, so the rows above cannot pass by refusing
/// everything.
#[test]
fn a_refreshed_agent_list_still_selects_its_first_runnable_member() {
    let rebuilt = rebuild_launch_identity(
        &LaunchRebuildIntent {
            installed_snapshot: Some(installed_without(&[Provider::Claude])),
            ..intent()
        },
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            agent: Some(AgentHint::List(vec![Provider::Claude, Provider::Gemini])),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .expect("a list with one runnable member must still select it");

    assert_eq!(rebuilt.provider, Provider::Gemini);
    assert_eq!(
        rebuilt.binary_path,
        PathBuf::from("/fixture/bin/gemini"),
        "the selected provider's binary must come from the invocation snapshot",
    );
}

/// Frontmatter `interactive:` moves the session mode, and the
/// structured-output mode that mode implies moves with it.
#[test]
fn frontmatter_interactive_moves_the_mode_and_structured_output() {
    // OpenCode has a stream protocol, so structured streaming is on for it in
    // non-interactive mode; Goose has none and would hide the flip.
    let streaming = LaunchRebuildIntent {
        fallback_provider: Provider::OpenCode,
        ..intent()
    };
    let base = rebuild_launch_identity(&streaming, Some(FIXTURE_MODEL), None, &with_hints(
        EffectiveSelectionHints::default(),
    ), None).unwrap();
    let interactive = rebuild_launch_identity(&streaming, Some(FIXTURE_MODEL), None, &with_hints(
        EffectiveSelectionHints {
            interactive: Some(true),
            ..EffectiveSelectionHints::default()
        },
    ), None).unwrap();

    assert!(base.non_interactive);
    assert!(!interactive.non_interactive);
    assert!(
        base.use_structured && !interactive.use_structured,
        "structured streaming is non-interactive only, so the mode flip must move it",
    );
}

/// Review-10 finding 2 — the two interactivity markers follow the refreshed
/// mode into the child, in both directions.
///
/// The invocation stamped them from the *opening* mode, and nothing else in the
/// patch covers them, so an additive overlay left a retry that moved
/// `interactive:` shipping refreshed argv beside the opening mode's
/// `INTERACTIVE` (which wrapped providers read) and `CLAUDINE_INTERACTIVE`
/// (which gates hook behavior). Asserted on the effective child environment,
/// where that difference is observable.
#[test]
fn a_mode_refresh_moves_both_interactivity_markers_in_the_child_env() {
    // The base the invocation stamped for its own non-interactive opening.
    let opened_non_interactive = [
        ("INTERACTIVE", "false"),
        ("CLAUDINE_INTERACTIVE", "0"),
        ("PATH", "/usr/bin"),
    ];
    let to_interactive = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            interactive: Some(true),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();
    let env = effective_child_env(&opened_non_interactive, &to_interactive);
    assert_eq!(
        env.get(std::ffi::OsStr::new("INTERACTIVE")).map(|v| v.as_os_str()),
        Some(std::ffi::OsStr::new("true")),
        "an interactive refresh must not ship the opening mode's INTERACTIVE; got {env:?}",
    );
    assert_eq!(
        env.get(std::ffi::OsStr::new("CLAUDINE_INTERACTIVE")).map(|v| v.as_os_str()),
        Some(std::ffi::OsStr::new("1")),
        "the hook gate must move with the mode; got {env:?}",
    );

    // The reverse: an invocation that opened interactive, refreshed to
    // non-interactive by frontmatter.
    let opened_interactive = [
        ("INTERACTIVE", "true"),
        ("CLAUDINE_INTERACTIVE", "1"),
        ("PATH", "/usr/bin"),
    ];
    let interactive_intent = LaunchRebuildIntent {
        default_non_interactive: false,
        launch_plan_inputs: launch_plan::LaunchPlanInputs {
            invocation: launch_plan::RecordedLaunch {
                facets: launch_plan::DocumentLaunchFacets {
                    non_interactive: false,
                    ..plan_inputs().invocation.facets
                },
                ..plan_inputs().invocation
            },
            ..plan_inputs()
        },
        ..intent()
    };
    let to_non_interactive = rebuild_launch_identity(
        &interactive_intent,
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            interactive: Some(false),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();
    let env = effective_child_env(&opened_interactive, &to_non_interactive);
    assert_eq!(
        env.get(std::ffi::OsStr::new("INTERACTIVE")).map(|v| v.as_os_str()),
        Some(std::ffi::OsStr::new("false")),
        "a non-interactive refresh must not ship the opening mode's INTERACTIVE; got {env:?}",
    );
    assert_eq!(
        env.get(std::ffi::OsStr::new("CLAUDINE_INTERACTIVE")).map(|v| v.as_os_str()),
        Some(std::ffi::OsStr::new("0")),
        "the hook gate must move with the mode; got {env:?}",
    );
}

/// An unchanged document takes the verbatim shortcut, whose recorded overlay
/// carries no interactivity keys at all. The markers are restated absolutely
/// rather than only when the mode moved, so the bundle still agrees with the
/// mode it launches under.
#[test]
fn an_unchanged_document_still_states_the_interactivity_markers() {
    let rebuilt =
        rebuild_launch_identity(&intent(), None, None, &with_hints(
            EffectiveSelectionHints::default(),
        ), None)
        .unwrap();

    // A base that disagrees with the resolved mode: only an absolute restatement
    // corrects it.
    let env = effective_child_env(&[("INTERACTIVE", "true"), ("CLAUDINE_INTERACTIVE", "1")], &rebuilt);
    assert!(rebuilt.non_interactive);
    assert_eq!(
        env.get(std::ffi::OsStr::new("INTERACTIVE")).map(|v| v.as_os_str()),
        Some(std::ffi::OsStr::new("false")),
        "the markers must agree with the mode this bundle launches under; got {env:?}",
    );
    assert_eq!(
        env.get(std::ffi::OsStr::new("CLAUDINE_INTERACTIVE")).map(|v| v.as_os_str()),
        Some(std::ffi::OsStr::new("0")),
    );
}

/// `--yolo` records the permission mode the provider actually achieves, not
/// the one that was asked for: a provider whose bypass is non-interactive
/// only declines in an interactive session, which is a real mode change.
#[test]
fn the_permission_mode_records_what_yolo_achieved_not_what_was_asked() {
    // OpenCode's bypass is non-interactive only; Goose sets an env var that
    // applies in either mode and would hide the difference.
    let requested = LaunchRebuildIntent {
        cli_yolo: true,
        fallback_provider: Provider::OpenCode,
        ..intent()
    };
    let non_interactive = rebuild_launch_identity(&requested, Some(FIXTURE_MODEL), None, &with_hints(
        EffectiveSelectionHints::default(),
    ), None).unwrap();
    let interactive = rebuild_launch_identity(&requested, Some(FIXTURE_MODEL), None, &with_hints(
        EffectiveSelectionHints {
            interactive: Some(true),
            ..EffectiveSelectionHints::default()
        },
    ), None).unwrap();

    assert!(non_interactive.yolo);
    assert!(
        !interactive.yolo,
        "OpenCode bypass is non-interactive only, so an interactive refresh drops it",
    );
}

/// Review-9 finding 1: the stdout/stderr noise policy and the
/// structured-stderr suppression policy come from the REBUILT profile, so a
/// provider-switch retry filters the new provider's output with the new
/// provider's prefixes — not the opening provider's.
#[test]
fn noise_and_suppression_policy_come_from_the_rebuilt_profile() {
    let base = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints::default()),
        None,
    )
    .unwrap();
    let switched = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Gemini)),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();

    let gemini = profile_for_provider(Provider::Gemini).unwrap();
    assert_eq!(base.stderr_noise, profile_for_provider(Provider::Goose).unwrap().stderr_noise_prefixes());
    assert!(!base.suppress_stderr_on_success);
    assert_eq!(
        switched.stderr_noise,
        gemini.stderr_noise_prefixes(),
        "the rebuilt Gemini attempt must filter with Gemini's prefixes",
    );
    assert_eq!(switched.stdout_noise, gemini.stdout_noise_prefixes());
    assert!(
        switched.suppress_stderr_on_success,
        "Gemini's suppression policy must ride the rebuilt bundle",
    );
}

/// An interactive rebuild clears both noise filters regardless of the
/// profile's prefixes, mirroring the invocation's own gate (a non-empty
/// stderr filter would pipe an interactive TUI's stderr and hang it on
/// SIGTTIN).
#[test]
fn an_interactive_rebuild_clears_the_noise_filters() {
    let interactive = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Gemini)),
            interactive: Some(true),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();

    assert!(interactive.stdout_noise.is_empty());
    assert!(interactive.stderr_noise.is_empty());
}

/// Review-9 finding 1: the Codex `--output-last-message` artifact rides the
/// rebuilt bundle as one coherent value — present iff the rebuilt plan
/// captures through it, wrapping the same sink path the rebuilt argv names.
#[test]
fn codex_artifact_present_iff_the_rebuilt_plan_captures_through_it() {
    let base = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints::default()),
        None,
    )
    .unwrap();
    assert!(
        base.codex_output.is_none(),
        "a non-Codex rebuild carries no artifact",
    );

    let into_codex = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Codex)),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();
    let artifact = into_codex
        .codex_output
        .as_ref()
        .expect("a non-interactive Codex rebuild captures through the artifact");
    let recorded = intent().launch_plan_inputs.codex_last_message_path;
    assert_eq!(
        artifact.last_message_path, recorded,
        "the artifact must wrap the recorded sink path",
    );
    let flag_position = into_codex
        .args
        .iter()
        .position(|arg| arg == "--output-last-message")
        .expect("the rebuilt argv names the sink");
    assert_eq!(
        into_codex.args.get(flag_position + 1).map(String::as_str),
        recorded.to_str(),
        "artifact and argv must name the same path",
    );

    let interactive_codex = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Codex)),
            interactive: Some(true),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();
    assert!(
        interactive_codex.codex_output.is_none(),
        "an interactive non-inline Codex rebuild does not capture through the file",
    );
}

/// Review-9 finding 1: a moved facet recomputes the dispatch context's
/// provider/model selection entries from the refreshed facets, while
/// invocation-fixed entries survive untouched.
#[test]
fn a_moved_facet_recomputes_the_dispatch_selection_metadata() {
    let switched = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            agent: Some(AgentHint::Single(Provider::Claude)),
            model: Some(ModelHint::Single("llamacpp/probe-model-x".to_string())),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();

    let context = &switched.dispatch_context;
    assert_eq!(
        context.get("provider_selection_reason"),
        Some(&serde_json::Value::String("FrontmatterSingle".to_string())),
    );
    assert_eq!(
        context.get("resolved_model"),
        Some(&serde_json::Value::String("llamacpp/probe-model-x".to_string())),
    );
    assert_eq!(
        context.get("model_selection_reason"),
        Some(&serde_json::Value::String("FrontmatterSingle".to_string())),
    );
    assert_eq!(
        context.get("composition_file_ref"),
        Some(&serde_json::Value::String("doc.md".to_string())),
        "invocation-fixed entries must survive the recompute",
    );
}

/// A model-only move keeps the invocation's provider-selection provenance via
/// the fallback reason (the rebuild cannot re-derive picker/favorite
/// provenance from the document), while the model entries recompute.
#[test]
fn a_model_only_move_keeps_the_fallback_provider_reason() {
    let moved = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints {
            model: Some(ModelHint::Single("llamacpp/probe-model-x".to_string())),
            ..EffectiveSelectionHints::default()
        }),
        None,
    )
    .unwrap();

    assert_eq!(
        moved.dispatch_context.get("provider_selection_reason"),
        Some(&serde_json::Value::String("FavoriteAgent".to_string())),
    );
    assert_eq!(
        moved.dispatch_context.get("resolved_model"),
        Some(&serde_json::Value::String("llamacpp/probe-model-x".to_string())),
    );
}

/// An unchanged document keeps the invocation's dispatch context verbatim —
/// including selection reasons a rebuild could not reproduce (picker,
/// favorite, sequence review).
#[test]
fn an_unchanged_document_keeps_the_invocation_dispatch_context() {
    let unchanged = rebuild_launch_identity(
        &intent(),
        None,
        None,
        &with_hints(EffectiveSelectionHints::default()),
        None,
    )
    .unwrap();

    assert_eq!(unchanged.dispatch_context, invocation_dispatch_context());
}

/// The MCP `#tag`s the **prepared document** composed participate in the
/// identity — but only when MCP is in play for the invocation at all.
///
/// This test previously asserted the tags were lexed from the source path on
/// disk. That encoded the drift review-11 finding 3 corrects: the bytes on disk
/// are raw authored Markdown, so a tag produced by `proxy.with`, a caller
/// override, or `#{{ … }}` interpolation is absent from them. Reading the
/// prepared set is also what makes the signal survive a resume, whose prompt
/// field carries the follow-up message rather than the composed body.
#[test]
fn body_mcp_tags_come_from_the_prepared_document_and_only_when_mcp_is_enabled() {
    // The prompt field deliberately carries a resume follow-up, and the source
    // on disk deliberately carries no tag, proving the set comes from neither.
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("doc.md");
    std::fs::write(&source, "---\ntitle: t\n---\nno tag in the authored text\n").unwrap();
    let doc = document_with_tags(
        EffectiveSelectionHints::default(),
        serde_json::json!({ "title": "t" }),
        "please finish the resumed work",
        vec!["calendar".to_string()],
    );

    let enabled =
        rebuild_launch_identity(&intent(), None, None, &doc, Some(source.as_path())).unwrap();
    assert_eq!(enabled.mcp_tags, vec!["calendar".to_string()]);

    let off = LaunchRebuildIntent {
        mcp_enabled: false,
        ..intent()
    };
    assert!(
        rebuild_launch_identity(&off, None, None, &doc, Some(source.as_path()))
            .unwrap()
            .mcp_tags
            .is_empty(),
        "with MCP off no body tag participates in the launch, so none may refuse a resume",
    );
}

/// No second read of the source can move the prepared tag set.
///
/// The rebuild used to open the source path itself and silently treat a read
/// failure as an empty body, so a document deleted, truncated, or rewritten
/// between canonical composition and the rebuild lost its MCP servers — they
/// reached neither the model as text (the child prompt has its tags removed)
/// nor the launch as configuration. Deleting the source is the sharpest form of
/// that race: `read_to_string` fails, and the old code answered `vec![]`.
#[test]
fn a_vanished_or_rewritten_source_cannot_erase_the_prepared_mcp_tags() {
    let dir = tempfile::tempdir().unwrap();
    let source = dir.path().join("doc.md");
    let doc = document_with_tags(
        EffectiveSelectionHints::default(),
        serde_json::json!({ "title": "t" }),
        "composed body",
        vec!["calendar".to_string()],
    );

    std::fs::write(&source, "---\ntitle: t\n---\nwork on #slack today\n").unwrap();
    let rewritten =
        rebuild_launch_identity(&intent(), None, None, &doc, Some(source.as_path())).unwrap();
    assert_eq!(
        rewritten.mcp_tags,
        vec!["calendar".to_string()],
        "a source rewritten to name a different server must not move the prepared set",
    );

    std::fs::remove_file(&source).unwrap();
    let vanished =
        rebuild_launch_identity(&intent(), None, None, &doc, Some(source.as_path())).unwrap();
    assert_eq!(
        vanished.mcp_tags,
        vec!["calendar".to_string()],
        "an unreadable source must not silently empty the prepared set",
    );
}

/// AC19 / R8: the inline write posture is part of every attempt's rebuild, not
/// a value snapshotted at invocation.
///
/// A retry, resume, or proxy re-derives it from *this* attempt's active
/// document, so a target outside the workspace acquires its own additional
/// writable root — and because the posture is a session-compatibility facet,
/// that movement is what a `resume` compares against. Freezing it would let a
/// resumed session launch under a grant its document never earned.
#[test]
fn the_write_posture_is_rebuilt_from_the_active_document() {
    let mut intent = intent();
    intent.is_inline = true;
    // The write grant is provider-shaped; Claude's is the one whose posture
    // names the additional root, so it is what makes the movement observable.
    let document = with_hints(EffectiveSelectionHints {
        agent: Some(claudine::composition::AgentHint::Single(
            claudine::provider::Provider::Claude,
        )),
        ..EffectiveSelectionHints::default()
    });

    let inside = rebuild_launch_identity(
        &intent,
        None,
        None,
        &document,
        Some(Path::new("/repo/nested/doc.md")),
    )
    .unwrap();
    let outside = rebuild_launch_identity(
        &intent,
        None,
        None,
        &document,
        Some(Path::new("/elsewhere/doc.md")),
    )
    .unwrap();

    let inside_posture = inside.write_posture.as_deref().expect("inline grants a posture");
    let outside_posture = outside
        .write_posture
        .as_deref()
        .expect("inline grants a posture");
    assert!(
        !inside_posture.contains("add-dir"),
        "a document inside the workspace needs no additional root: {inside_posture}"
    );
    assert!(
        outside_posture.contains("add-dir=/elsewhere"),
        "a document outside the workspace grants exactly its own root: {outside_posture}"
    );
    assert!(
        outside.args.iter().any(|arg| arg == "/elsewhere"),
        "the granted root must also reach the argv: {:?}",
        outside.args
    );
}

/// A direct (non-inline) run grants nothing: there is no document the agent is
/// expected to write, so no posture is recorded and the compatibility facet
/// stays at the invocation's own permission state.
#[test]
fn a_direct_run_records_no_write_posture() {
    let document = with_hints(EffectiveSelectionHints::default());

    let rebuilt =
        rebuild_launch_identity(&intent(), None, None, &document, Some(Path::new("/repo/doc.md")))
            .unwrap();

    assert!(rebuilt.write_posture.is_none());
}

/// The fixture intent with a planned model for its Goose fallback provider, as
/// a sequence step's reviewed target supplies it.
fn intent_with_planned_model(model: &str) -> LaunchRebuildIntent {
    let mut intent = intent();
    intent.fallback_model = Some((model.to_string(), ModelResolutionReason::SequenceReview));
    intent
}

/// [`super::resolve_launch_model`] with an ambient `MODEL` scrubbed.
fn launch_model(
    intent: &LaunchRebuildIntent,
    provider: Provider,
    cli_model: Option<&str>,
    document: &MaterializedHarnessPrompt,
) -> (Option<String>, ModelResolutionReason) {
    let _no_model = without_ambient_model();
    super::resolve_launch_model(intent, provider, cli_model, None, &document.selection_hints)
}

/// A document that names no model launches the planned model, with the
/// planned reason, while the rebuild keeps the planned provider.
#[test]
fn a_document_without_a_model_launches_the_planned_model() {
    let intent = intent_with_planned_model("planned-model");
    assert_eq!(
        launch_model(&intent, Provider::Goose, None, &target_with_model(None)),
        (Some("planned-model".to_string()), ModelResolutionReason::SequenceReview),
    );

    let rebuilt =
        rebuild_launch_identity(&intent, None, None, &target_with_model(None), None).unwrap();
    assert_eq!(value_of(&rebuilt.env_overrides, "MODEL"), Some("planned-model"));
}

#[test]
fn an_empty_cli_model_does_not_replace_the_planned_model() {
    let intent = intent_with_planned_model("planned-model");
    let rebuilt =
        rebuild_launch_identity(&intent, Some(""), None, &target_with_model(None), None).unwrap();
    assert_eq!(value_of(&rebuilt.env_overrides, "MODEL"), Some("planned-model"));
}

/// `--model` outranks the planned model.
#[test]
fn an_explicit_cli_model_outranks_the_planned_model() {
    let intent = intent_with_planned_model("planned-model");
    assert_eq!(
        launch_model(&intent, Provider::Goose, Some("cli-model"), &target_with_model(None)),
        (Some("cli-model".to_string()), ModelResolutionReason::ExplicitCli),
    );
}

/// The launched document's own `model:` outranks the planned model.
#[test]
fn the_documents_own_model_outranks_the_planned_model() {
    let intent = intent_with_planned_model("planned-model");
    assert_eq!(
        launch_model(&intent, Provider::Goose, None, &target_with_model(Some("document-model"))),
        (Some("document-model".to_string()), ModelResolutionReason::FrontmatterSingle),
    );
}

/// A document whose `agent:` moves the provider gets that provider's own
/// resolution: the planned model belongs to the planned provider.
#[test]
fn the_planned_model_is_ignored_when_the_document_moves_the_provider() {
    let intent = intent_with_planned_model("planned-model");
    let moved = with_hints(EffectiveSelectionHints {
        agent: Some(AgentHint::Single(Provider::Gemini)),
        ..EffectiveSelectionHints::default()
    });
    let rebuilt = rebuild_launch_identity(&intent, None, None, &moved, None).unwrap();
    assert_eq!(rebuilt.provider, Provider::Gemini);
    assert_eq!(value_of(&rebuilt.env_overrides, "MODEL"), None);
    assert_eq!(
        launch_model(&intent, Provider::Gemini, None, &moved),
        (None, ModelResolutionReason::ProviderDefault),
    );
}

/// An unchanged run whose invocation launched the planned model rebuilds the
/// recorded plan verbatim: no model facet moved, so neither the argv nor the
/// session-compatibility key it feeds can differ from the invocation's.
#[test]
fn an_unchanged_run_with_a_planned_model_keeps_the_recorded_plan() {
    let mut intent = intent_with_opening_model("planned-model");
    intent.fallback_model =
        Some(("planned-model".to_string(), ModelResolutionReason::SequenceReview));
    let rebuilt =
        rebuild_launch_identity(&intent, None, None, &target_with_model(None), None).unwrap();

    assert_eq!(rebuilt.args, vec![RECORDED_ARGV.to_string()], "the plan must not replay");
    assert_eq!(rebuilt.dispatch_context, intent.dispatch_context);
    assert_eq!(value_of(&rebuilt.env_overrides, "MODEL"), Some("planned-model"));

    // Without the planned model the same run replays and drops it.
    let dropped = rebuild_launch_identity(
        &intent_with_opening_model("planned-model"),
        None,
        None,
        &target_with_model(None),
        None,
    )
    .unwrap();
    assert_ne!(dropped.args, vec![RECORDED_ARGV.to_string()]);
}

/// Document-owned models are read again; genuine enclosing/review/caller
/// fallbacks remain available when the launched document names none.
#[test]
fn planned_fallback_model_carries_what_the_document_cannot_re_derive() {
    let target = |model: Option<&str>, model_reason: ModelResolutionReason| {
        claudine::composition::ResolvedExecutionTarget {
            provider: Provider::Goose,
            provider_reason: ProviderResolutionReason::FrontmatterSingle,
            model: model.map(str::to_string),
            model_reason,
        }
    };
    let reviewed = target(Some("m"), ModelResolutionReason::SequenceReview);
    let from_frontmatter = target(Some("m"), ModelResolutionReason::FrontmatterSingle);
    let from_env = target(Some("m"), ModelResolutionReason::GenericEnv);
    let none = target(None, ModelResolutionReason::ProviderDefault);
    let absent = EffectiveSelectionHints::default();
    let own = EffectiveSelectionHints {
        model: Some(ModelHint::Single("m".to_string())),
        ..EffectiveSelectionHints::default()
    };

    assert_eq!(
        planned_fallback_model(&reviewed, &own),
        Some(("m".to_string(), ModelResolutionReason::SequenceReview))
    );
    assert_eq!(
        planned_fallback_model(&from_frontmatter, &absent),
        Some(("m".to_string(), ModelResolutionReason::FrontmatterSingle))
    );
    assert_eq!(planned_fallback_model(&from_frontmatter, &own), None);
    assert_eq!(
        planned_fallback_model(&from_env, &own),
        Some(("m".to_string(), ModelResolutionReason::GenericEnv))
    );
    assert_eq!(planned_fallback_model(&none, &absent), None);
}

#[test]
fn refreshed_document_yolo_moves_the_provider_permission_mode() {
    let intent = LaunchRebuildIntent {
        fallback_provider: Provider::Codex,
        ..intent()
    };
    for enabled in [true, false] {
        let rebuilt = rebuild_launch_identity(&intent, None, None, &with_hints(
            EffectiveSelectionHints { yolo: Some(enabled), ..EffectiveSelectionHints::default() },
        ), None).unwrap();
        assert_eq!(rebuilt.args.iter().any(|arg| arg == "--dangerously-bypass-approvals-and-sandbox"), enabled);
        assert_eq!(rebuilt.env_overrides.iter().find(|(key, _)| key == "YOLO").unwrap().1, enabled.to_string());
    }
}
