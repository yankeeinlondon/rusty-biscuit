//! Unit tests for the re-entrant launch-plan builder.

use super::*;

mod resume_delivery;

/// Inputs modelling a Goose invocation: non-interactive, no `--yolo`, no MCP.
fn inputs() -> LaunchPlanInputs {
    inputs_for(Provider::Goose)
}

/// The fixture above, for an arbitrary opening provider — the reverse-direction
/// rows need an invocation that started somewhere other than Goose.
fn inputs_for(provider: Provider) -> LaunchPlanInputs {
    let facets = DocumentLaunchFacets {
        provider,
        non_interactive: true,
        yolo_requested: false,
        is_inline: false,
        model: None,
        configured_model_source: None,
        mcp_body_tags: Vec::new(),
        writable_document: None,
    };
    let mut recorded = LaunchPlanInputs {
        provider_tail: claudine::composition::ProviderTail::new(vec!["--tail-flag".to_string()], None),
        system_prompt_args: Vec::new(),
        system_prompt_opencode_config: None,
        system_prompt: None,
        system_prompt_cwd: PathBuf::new(),
        system_prompt_scoped_tmp: PathBuf::new(),
        sandbox_requested: false,
        mcp: None,
        opencode_config_base: None,
        kilo_config_base: None,
        codex_last_message_path: PathBuf::from("/tmp/claudine-test-last.txt"),
        provider_env_baseline: HashMap::new(),
        overlay: Some(no_overlay_intent()),
        credential_policy: CredentialPolicyInputs::default(),
        workspace_cwd: PathBuf::from("/repo"),
        write_grant_env: HashMap::new(),
        invocation: RecordedLaunch {
            facets: facets.clone(),
            args: Vec::new(),
            env_overlay: vec![("YOLO".into(), "false".into())],
            structured_codex: false,
            write_posture: None,
            overlay: None,
        },
        replay_supported: true,
    };
    // The recorded argv *is* the replay's own output for the invocation's own
    // facets. Deriving it that way rather than hand-writing it is what lets
    // `replay_reproduces_the_invocation_argv` below be a real check: the two
    // paths are wired to the same producers, so a drift between them shows up
    // as a failure rather than as two independently-maintained literals.
    recorded.invocation.args = replay(&recorded, &facets).unwrap().args;
    recorded
}

/// Overlay intent with neither `--repo` nor `--mcp`, planned against no home:
/// no provider is given an overlay.
fn no_overlay_intent() -> OverlayRebuildInputs {
    OverlayRebuildInputs {
        repo_resources: false,
        mcp_requested: false,
        home: HomeBaseline::from_parts(None, Default::default()),
        env: EnvBaseline::default(),
    }
}

/// The property the verbatim shortcut rests on: for the invocation's *own*
/// facets, the replay reproduces the recorded argv exactly.
///
/// The shortcut means production almost never runs the replay, so without this
/// the replay could rot undetected until the first document that moves a facet.
#[test]
fn replay_reproduces_the_invocation_argv() {
    let inputs = inputs();
    let replayed = replay(&inputs, &inputs.invocation.facets).unwrap();

    assert_eq!(
        replayed.args, inputs.invocation.args,
        "the replay and the recorded invocation must agree for identical facets",
    );
}

/// Unchanged facets take the recorded plan verbatim rather than re-deriving it.
#[test]
fn unchanged_facets_return_the_recorded_plan_verbatim() {
    let inputs = inputs();
    let plan = build_launch_plan(&inputs, &inputs.invocation.facets).unwrap();

    assert_eq!(plan.args, inputs.invocation.args);
    assert_eq!(
        plan.env_overlay,
        vec![EnvChange::Set("YOLO".into(), "false".into())],
        "identical facets touch the base environment identically, so the patch is \
         the recorded sets and nothing else",
    );
}

/// The invocation-fixed material survives a replay, in the command phase's own
/// order: the forwarded tail first, then the system-prompt delivery, then
/// `--sandbox`.
#[test]
fn a_replay_keeps_the_invocation_fixed_material_in_order() {
    // Gemini implements no sandbox and Codex does, so opening on Gemini and
    // retrying into Codex exercises the re-encoding, and the ordering has to
    // survive it.
    let mut inputs = inputs_for(Provider::Gemini);
    inputs.sandbox_requested = true;
    inputs.invocation.args = replay(&inputs, &inputs.invocation.facets.clone())
        .unwrap()
        .args;

    let moved = DocumentLaunchFacets {
        provider: Provider::Codex,
        ..inputs.invocation.facets.clone()
    };
    let plan = build_launch_plan(&inputs, &moved).unwrap();

    let position = |needle: &str| plan.args.iter().position(|arg| arg == needle);
    let tail = position("--tail-flag").expect("the forwarded tail must survive");
    let sandbox = position("--sandbox").expect("`--sandbox` must re-render");
    assert!(
        tail < sandbox,
        "invocation-fixed material must keep the command phase's order; got {:?}",
        plan.args,
    );
}

/// Review-9 finding 2 — the same rule for `--sandbox`, which Codex implements
/// and Goose does not.
#[test]
fn sandbox_intent_re_renders_across_a_goose_codex_switch_in_both_directions() {
    let mut into_codex = inputs();
    into_codex.sandbox_requested = true;
    into_codex.invocation.args = replay(&into_codex, &into_codex.invocation.facets.clone())
        .unwrap()
        .args;
    assert!(
        !into_codex.invocation.args.iter().any(|arg| arg == "--sandbox"),
        "fixture check: Goose implements no sandbox; got {:?}",
        into_codex.invocation.args,
    );
    let codex_facets = DocumentLaunchFacets {
        provider: Provider::Codex,
        ..into_codex.invocation.facets.clone()
    };
    assert!(
        build_launch_plan(&into_codex, &codex_facets)
            .unwrap()
            .args
            .iter()
            .any(|arg| arg == "--sandbox"),
        "a retry into Codex must honor the sandbox the caller requested",
    );

    let mut out_of_codex = inputs_for(Provider::Codex);
    out_of_codex.sandbox_requested = true;
    out_of_codex.invocation.args = replay(&out_of_codex, &out_of_codex.invocation.facets.clone())
        .unwrap()
        .args;
    assert!(
        out_of_codex.invocation.args.iter().any(|arg| arg == "--sandbox"),
        "fixture check: the Codex invocation renders `--sandbox`; got {:?}",
        out_of_codex.invocation.args,
    );
    let goose_facets = DocumentLaunchFacets {
        provider: Provider::Goose,
        ..out_of_codex.invocation.facets.clone()
    };
    assert!(
        !build_launch_plan(&out_of_codex, &goose_facets)
            .unwrap()
            .args
            .iter()
            .any(|arg| arg == "--sandbox"),
        "Codex's sandbox flag must not leak into a provider that rejects it",
    );
}

/// Review-9 finding 2 — a provider-shaped environment key the rebuild no longer
/// writes is *removed*, not merely omitted from an additive overlay.
///
/// `MODEL` is the case the finding names: an attempt whose refreshed document
/// dropped `model:` used to inherit the opening document's value straight out of
/// the base child environment.
#[test]
fn a_replay_removes_a_provider_owned_env_key_it_no_longer_writes() {
    let mut inputs = inputs();
    inputs.invocation.facets.model = Some("llamacpp/opening-model".to_string());
    inputs.provider_env_baseline = HashMap::from([
        (OsString::from("MODEL"), None),
        (OsString::from("OPENCODE_CONFIG_CONTENT"), None),
    ]);
    inputs.invocation.args = replay(&inputs, &inputs.invocation.facets.clone())
        .unwrap()
        .args;

    let dropped_model = DocumentLaunchFacets {
        model: None,
        ..inputs.invocation.facets.clone()
    };
    let plan = build_launch_plan(&inputs, &dropped_model).unwrap();

    assert!(
        plan.env_overlay
            .contains(&EnvChange::Remove(OsString::from("MODEL"))),
        "a document that dropped `model:` must clear the opening `MODEL`, not \
         leave it in the child; got {:?}",
        plan.env_overlay,
    );
    assert!(
        plan.env_overlay
            .contains(&EnvChange::Remove(OsString::from("OPENCODE_CONFIG_CONTENT"))),
        "the opening provider's inline config must not survive a rebuild that \
         does not write one; got {:?}",
        plan.env_overlay,
    );
}

/// A provider-shaped key that had a value *before* the invocation's own stages
/// wrote it is restored to that value rather than deleted — an explicit
/// ambient overlay selector, which is the user's own configuration root.
#[test]
fn a_replay_restores_rather_than_deletes_a_key_that_had_a_prior_value() {
    let mut inputs = inputs();
    inputs.provider_env_baseline = HashMap::from([(
        OsString::from("CODEX_HOME"),
        Some(OsString::from("/home/real/codex")),
    )]);
    inputs.invocation.args = replay(&inputs, &inputs.invocation.facets.clone())
        .unwrap()
        .args;

    let moved = DocumentLaunchFacets {
        non_interactive: false,
        ..inputs.invocation.facets.clone()
    };
    let plan = build_launch_plan(&inputs, &moved).unwrap();

    assert!(
        plan.env_overlay.contains(&EnvChange::Set(
            OsString::from("CODEX_HOME"),
            OsString::from("/home/real/codex"),
        )),
        "an overlay selector the rebuild does not re-apply must fall back to the \
         user's own value; got {:?}",
        plan.env_overlay,
    );
}

/// A key the rebuild *does* write again keeps the rebuild's value: the restore
/// pass must never overwrite a live producer's output.
#[test]
fn a_baseline_restore_never_overwrites_a_key_the_rebuild_wrote() {
    let mut inputs = inputs();
    inputs.provider_env_baseline =
        HashMap::from([(OsString::from("YOLO"), Some(OsString::from("stale")))]);
    inputs.invocation.args = replay(&inputs, &inputs.invocation.facets.clone())
        .unwrap()
        .args;

    let moved = DocumentLaunchFacets {
        non_interactive: false,
        ..inputs.invocation.facets.clone()
    };
    let plan = build_launch_plan(&inputs, &moved).unwrap();

    let yolo: Vec<&EnvChange> = plan
        .env_overlay
        .iter()
        .filter(|change| change.key() == OsStr::new("YOLO"))
        .collect();
    assert_eq!(
        yolo,
        vec![&EnvChange::Set("YOLO".into(), "false".into())],
        "the permission producer owns `YOLO`; the restore pass must leave it alone",
    );
}

/// Non-secret stand-ins for the two credentials Codex admits and Goose does not.
/// Real values never appear in a fixture; the allow-list only reads key names.
const FIXTURE_OPENAI_KEY: &str = "fixture-openai-not-a-real-key";
const FIXTURE_CODEX_KEY: &str = "fixture-codex-not-a-real-key";

/// Ambient credentials as they stand before any provider allow-list runs.
fn ambient_credentials() -> CredentialPolicyInputs {
    CredentialPolicyInputs {
        ambient: HashMap::from([
            (
                OsString::from("OPENAI_API_KEY"),
                OsString::from(FIXTURE_OPENAI_KEY),
            ),
            (
                OsString::from("CODEX_API_KEY"),
                OsString::from(FIXTURE_CODEX_KEY),
            ),
        ]),
        explicit_include: HashSet::new(),
    }
}

/// Rebuild `inputs` onto `provider` and return the resulting environment patch.
fn patch_after_switch(inputs: &LaunchPlanInputs, provider: Provider) -> Vec<EnvChange> {
    let switched = DocumentLaunchFacets {
        provider,
        ..inputs.invocation.facets.clone()
    };
    build_launch_plan(inputs, &switched).unwrap().env_overlay
}

/// Review-10 finding 1, forward direction — a rebuilt provider gets the ambient
/// credentials *its own* allow-list admits, even though the opening profile
/// stripped them from the base child environment.
///
/// Goose admits no credential keys at all, so without the ambient snapshot a
/// Goose → Codex retry launched Codex with no API key it was entitled to.
#[test]
fn a_provider_switch_readmits_credentials_the_opening_profile_stripped() {
    let mut inputs = inputs_for(Provider::Goose);
    inputs.credential_policy = ambient_credentials();

    let patch = patch_after_switch(&inputs, Provider::Codex);

    for (key, value) in [
        ("OPENAI_API_KEY", FIXTURE_OPENAI_KEY),
        ("CODEX_API_KEY", FIXTURE_CODEX_KEY),
    ] {
        assert!(
            patch.contains(&EnvChange::Set(key.into(), value.into())),
            "Codex admits `{key}`, so a switch onto it must restore the ambient \
             value Goose's allow-list removed; got {patch:?}",
        );
    }
}

/// Review-10 finding 1, reverse direction — a rebuilt provider loses ambient
/// credentials its own allow-list does not admit, even though the opening
/// profile left them in the base child environment.
///
/// This is the leak direction: Codex → Goose used to hand Goose two API keys
/// Goose is never entitled to see.
#[test]
fn a_provider_switch_strips_credentials_the_rebuilt_profile_does_not_admit() {
    let mut inputs = inputs_for(Provider::Codex);
    inputs.credential_policy = ambient_credentials();

    let patch = patch_after_switch(&inputs, Provider::Goose);

    for key in ["OPENAI_API_KEY", "CODEX_API_KEY"] {
        assert!(
            patch.contains(&EnvChange::Remove(key.into())),
            "Goose admits no credential keys, so a switch onto it must remove \
             `{key}` rather than inherit Codex's admission; got {patch:?}",
        );
    }
}

/// `--include` is explicit invocation intent, so it admits a key under every
/// rebuilt provider — including one whose own allow-list names none.
#[test]
fn explicit_include_survives_a_provider_switch() {
    let mut inputs = inputs_for(Provider::Codex);
    inputs.credential_policy = CredentialPolicyInputs {
        explicit_include: HashSet::from(["OPENAI_API_KEY".to_string()]),
        ..ambient_credentials()
    };

    let patch = patch_after_switch(&inputs, Provider::Goose);

    assert!(
        patch.contains(&EnvChange::Set(
            "OPENAI_API_KEY".into(),
            FIXTURE_OPENAI_KEY.into(),
        )),
        "an explicitly included key is the caller's decision, not the rebuilt \
         profile's; got {patch:?}",
    );
    assert!(
        patch.contains(&EnvChange::Remove("CODEX_API_KEY".into())),
        "only the included key is exempt; got {patch:?}",
    );
}

// -- provider overlays -----------------------------------------------------------------

/// A private home holding a Codex configuration, plus the workspace the
/// overlay is planned from. Nothing here reads the developer's real home.
struct OverlayFixture {
    _dir: tempfile::TempDir,
    home: PathBuf,
    workspace: PathBuf,
}

impl OverlayFixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().join("home dir");
        let workspace = dir.path().join("repo");
        std::fs::create_dir_all(home.join(".codex")).unwrap();
        std::fs::write(home.join(".codex").join("config.toml"), "model = \"fixture\"\n").unwrap();
        std::fs::create_dir_all(home.join(".claude")).unwrap();
        std::fs::create_dir_all(&workspace).unwrap();
        Self { _dir: dir, home, workspace }
    }

    fn home_baseline(&self) -> HomeBaseline {
        HomeBaseline::from_parts(
            Some(self.home.clone()),
            [Some(self.home.as_os_str().to_owned()), None, None, None],
        )
    }

    /// Inputs opening on `provider` under `--repo`, with the invocation's own
    /// overlay built and its variables recorded the way the composition
    /// pipeline records them: every overlay variable absent beforehand.
    fn repo_inputs(&self, provider: Provider) -> LaunchPlanInputs {
        let mut inputs = inputs_for(provider);
        inputs.workspace_cwd = self.workspace.clone();
        let intent = OverlayRebuildInputs {
            repo_resources: true,
            mcp_requested: false,
            home: self.home_baseline(),
            env: EnvBaseline::default(),
        };
        let reasons =
            super::super::provider_overlay::overlay_reasons(provider, true, false, &self.workspace);
        let (plan, _) = super::super::provider_overlay::build_overlay(
            provider,
            reasons,
            &self.workspace,
            false,
            Some(&self.workspace),
            &intent.home,
            &intent.env,
        )
        .unwrap();
        for (name, _) in plan.env_patch() {
            inputs.provider_env_baseline.insert(name, None);
        }
        inputs.invocation.overlay = Some(plan);
        inputs.overlay = Some(intent);
        inputs
    }

}

/// The storage root a recorded overlay plan owns — unique per launch, so read
/// from the plan rather than predicted.
fn overlay_root(plan: Option<&OverlayPlan>) -> OsString {
    plan.and_then(OverlayPlan::storage_root)
        .expect("the plan owns an overlay root")
        .as_os_str()
        .to_owned()
}

fn switched(inputs: &LaunchPlanInputs, provider: Provider) -> LaunchPlan {
    let facets = DocumentLaunchFacets {
        provider,
        ..inputs.invocation.facets.clone()
    };
    build_launch_plan(inputs, &facets).unwrap()
}

/// Invariant 7, Claude to Codex under `--repo`: the retry drops both variables
/// Claude's overlay wrote, then builds Codex's own overlay and applies its whole
/// patch — the selector and the SQLite state pinned at the pre-overlay root —
/// without naming a home variable.
#[test]
fn a_replay_onto_codex_applies_the_codex_overlay_plan() {
    let fixture = OverlayFixture::new();
    let inputs = fixture.repo_inputs(Provider::Claude);

    let plan = switched(&inputs, Provider::Codex);

    for name in ["CLAUDE_CONFIG_DIR", "CLAUDE_SECURESTORAGE_CONFIG_DIR"] {
        assert!(
            plan.env_overlay.contains(&EnvChange::Remove(name.into())),
            "Claude's {name} must not reach the Codex child; got {:?}",
            plan.env_overlay,
        );
    }

    let codex_overlay = overlay_root(plan.overlay.as_ref());
    assert!(plan.env_overlay.contains(&EnvChange::Set("CODEX_HOME".into(), codex_overlay.clone())));
    assert!(plan.env_overlay.contains(&EnvChange::Set(
        "CODEX_SQLITE_HOME".into(),
        fixture.home.join(".codex").into_os_string(),
    )));
    assert!(
        plan.env_overlay.iter().all(|change| !claudine::invocation_context::HOME_VARIABLES
            .iter()
            .any(|home| change.key() == OsStr::new(home))),
        "an overlay never writes a home variable; got {:?}",
        plan.env_overlay,
    );
    let overlay = plan.overlay.as_ref().expect("the rebuilt plan records Codex's overlay");
    assert_eq!(overlay.provider(), Provider::Codex);
    assert!(
        Path::new(&codex_overlay).join("config.toml").exists(),
        "the target's overlay is materialized before the child reads it",
    );
}

/// Invariant 7, leaving Codex: every variable Codex's overlay wrote is removed
/// when it was absent at launch, and the rebuilt plan records no overlay.
#[test]
fn a_replay_away_from_codex_removes_every_codex_overlay_variable() {
    let fixture = OverlayFixture::new();
    let mut inputs = fixture.repo_inputs(Provider::Codex);
    inputs.overlay = Some(OverlayRebuildInputs {
        repo_resources: false,
        ..inputs.overlay.clone().unwrap()
    });

    let plan = switched(&inputs, Provider::Goose);

    for name in ["CODEX_HOME", "CODEX_SQLITE_HOME"] {
        assert!(
            plan.env_overlay.contains(&EnvChange::Remove(name.into())),
            "{name} must not reach the Goose child; got {:?}",
            plan.env_overlay,
        );
    }
    assert!(plan.overlay.is_none());
}

/// A replay that keeps the provider — here only the session mode moved —
/// re-applies the invocation's own overlay, so the baseline restore cannot strip
/// the `--repo` selector from a same-provider retry.
#[test]
fn a_same_provider_replay_keeps_the_invocation_overlay() {
    let fixture = OverlayFixture::new();
    let inputs = fixture.repo_inputs(Provider::Codex);
    let moved = DocumentLaunchFacets {
        non_interactive: false,
        ..inputs.invocation.facets.clone()
    };

    let plan = build_launch_plan(&inputs, &moved).unwrap();

    assert!(plan.replayed);
    let codex_overlay = overlay_root(inputs.invocation.overlay.as_ref());
    assert!(plan.env_overlay.contains(&EnvChange::Set("CODEX_HOME".into(), codex_overlay)));
    assert!(!plan.env_overlay.contains(&EnvChange::Remove("CODEX_HOME".into())));
    assert_eq!(plan.overlay, inputs.invocation.overlay);
}

/// A provider move onto a provider with no verified `--repo` mechanism refuses
/// with the direct launch's typed diagnostic instead of launching it without
/// isolation.
#[test]
fn a_replay_onto_a_provider_that_cannot_honor_repo_refuses_typed() {
    let fixture = OverlayFixture::new();
    let inputs = fixture.repo_inputs(Provider::Codex);
    let facets = DocumentLaunchFacets {
        provider: Provider::Antigravity,
        ..inputs.invocation.facets.clone()
    };

    let error = match build_launch_plan(&inputs, &facets) {
        Ok(_) => panic!("antigravity --repo must refuse"),
        Err(error) => error,
    };

    let snapshot = claudine::diagnostics::DiagnosticSnapshot::select(&error)
        .expect("the refusal keeps its registered diagnostic");
    assert_eq!(snapshot.code, "provider.overlay_unsupported");
    assert!(!error.to_string().to_lowercase().contains("credential"), "{error}");
    let occurrence = crate::output::error_walker::selected_occurrence(&error).unwrap();
    assert_eq!(occurrence.facts().classification.as_str(), "agent/unsupported");
    assert_eq!(occurrence.facts().detail()["provider"], "antigravity");
}

/// A rebuild that holds the provider still leaves credential admission alone:
/// the base child environment already carries this profile's own verdict, and
/// restating it would be noise in the patch the R8 comparison reads.
#[test]
fn a_rebuild_that_keeps_the_provider_emits_no_credential_patch() {
    let mut inputs = inputs_for(Provider::Codex);
    inputs.credential_policy = ambient_credentials();

    let moved_mode = DocumentLaunchFacets {
        non_interactive: false,
        ..inputs.invocation.facets.clone()
    };
    let patch = build_launch_plan(&inputs, &moved_mode).unwrap().env_overlay;

    assert!(
        !patch
            .iter()
            .any(|change| change.key() == OsStr::new("OPENAI_API_KEY")),
        "same provider, same allow-list — nothing to restate; got {patch:?}",
    );
}

/// OpenCode's stream protocol exposes whether a moved session mode moves the
/// structured-output shape; Goose would hide that flip.
#[test]
fn moving_the_session_mode_moves_structured_streaming() {
    let mut inputs = inputs();
    inputs.invocation.facets.model = Some("fixture/opencode-model".to_string());
    inputs.invocation.facets.provider = Provider::OpenCode;
    inputs.invocation.args = replay(&inputs, &inputs.invocation.facets.clone())
        .unwrap()
        .args;

    let interactive = DocumentLaunchFacets {
        non_interactive: false,
        ..inputs.invocation.facets.clone()
    };
    assert!(inputs.invocation.facets.use_structured());
    assert!(!interactive.use_structured());

    let plan = build_launch_plan(&inputs, &interactive).unwrap();
    assert!(
        !plan.args.iter().any(|arg| arg.contains("stream")),
        "an interactive refresh must drop the structured-stream flags; got {:?}",
        plan.args,
    );
}

#[test]
fn replay_uses_the_recorded_environment_model_verdict() {
    let mut inputs = inputs();
    let facets = DocumentLaunchFacets { provider: Provider::OpenCode, ..inputs.invocation.facets.clone() };
    let xdg = tempfile::tempdir().unwrap();
    let _xdg = test_toolkit::EnvGuard::set_safe("XDG_CONFIG_HOME", xdg.path());

    // Provider-shaped writes on the opening attempt cannot supply the model
    // for a new attempt. The caller's original decision is the replay input.
    inputs.invocation.env_overlay.push(("MODEL".into(), "opening/model".into()));
    let Err(LaunchPlanError::ProducerReport { report, .. }) = build_launch_plan(&inputs, &facets) else {
        panic!("a moved OpenCode launch should check its model requirement");
    };
    assert!(matches!(
        report.downcast_ref::<claudine::composition::CompositionError>(),
        Some(claudine::composition::CompositionError::ModelRequired { .. })
    ));

}

/// `--yolo` is a request; the plan records what the provider actually achieved,
/// and the `YOLO` environment overlay agrees with it by construction.
#[test]
fn the_plan_and_its_yolo_env_agree_on_the_achieved_permission_mode() {
    let mut inputs = inputs();
    inputs.invocation.facets.model = Some("fixture/opencode-model".to_string());
    inputs.invocation.facets.provider = Provider::OpenCode;
    inputs.invocation.facets.yolo_requested = true;
    inputs.invocation.args = replay(&inputs, &inputs.invocation.facets.clone())
        .unwrap()
        .args;

    let interactive = DocumentLaunchFacets {
        non_interactive: false,
        ..inputs.invocation.facets.clone()
    };
    let plan = build_launch_plan(&inputs, &interactive).unwrap();

    assert!(
        !plan.yolo_applied,
        "OpenCode's bypass is non-interactive only, so an interactive refresh drops it",
    );
    let yolo_env = plan
        .env_overlay
        .iter()
        .find(|change| change.key() == OsStr::new("YOLO"))
        .cloned();
    assert_eq!(
        yolo_env,
        Some(EnvChange::Set("YOLO".into(), "false".into())),
        "the environment must report the achieved mode, not the requested one",
    );
}

/// A provider move re-delivers the system prompt for the *new* provider rather
/// than splicing the old provider's delivery flags into the new argv.
///
/// Claudine composes a system prompt on essentially every compose run, so this
/// is the ordinary case for a document that moves `agent:`, not an edge one.
#[test]
fn a_provider_move_redelivers_the_system_prompt_for_the_new_provider() {
    let tmp = tempfile::tempdir().unwrap();
    let mut inputs = inputs();
    // The invocation's own delivery, in Goose's shape. If the replay spliced
    // this in verbatim, the marker below would appear on the rebuilt argv.
    inputs.system_prompt_args = vec!["--goose-shaped-delivery-marker".to_string()];
    inputs.system_prompt = Some(ResolvedSystemPrompt::Ready(
        claudine::system_prompt::PreparedSystemPrompt {
            mode: claudine::system_prompt::SystemPromptMode::Append,
            source: claudine::system_prompt::SystemPromptSource::ExplicitFile {
                path: tmp.path().join("system-prompt.md"),
                mode: claudine::system_prompt::SystemPromptMode::Append,
            },
            raw_text: "stay terse".to_string(),
            composed_markdown: "stay terse".to_string(),
            non_interactive_appendix: None,
        },
    ));
    inputs.system_prompt_cwd = tmp.path().to_path_buf();
    inputs.system_prompt_scoped_tmp = tmp.path().to_path_buf();
    inputs.invocation.args = replay(&inputs, &inputs.invocation.facets.clone())
        .unwrap()
        .args;
    assert!(
        inputs
            .invocation
            .args
            .iter()
            .any(|arg| arg == "--goose-shaped-delivery-marker"),
        "fixture check: the invocation's own argv carries its recorded delivery",
    );

    let moved = DocumentLaunchFacets {
        provider: Provider::Claude,
        ..inputs.invocation.facets.clone()
    };
    let plan = build_launch_plan(&inputs, &moved).unwrap();

    assert!(
        !plan
            .args
            .iter()
            .any(|arg| arg == "--goose-shaped-delivery-marker"),
        "one provider's system-prompt delivery must never be spliced into \
         another's argv; got {:?}",
        plan.args,
    );
    assert!(
        plan.args
            .iter()
            .any(|arg| arg == "--append-system-prompt" || arg.contains("system")),
        "the rebuilt provider must receive its own system-prompt delivery; got {:?}",
        plan.args,
    );
}

/// A `Ready` system prompt in the given mode, delivered from `tmp`.
fn ready_system_prompt(
    tmp: &std::path::Path,
    mode: claudine::system_prompt::SystemPromptMode,
) -> ResolvedSystemPrompt {
    ResolvedSystemPrompt::Ready(claudine::system_prompt::PreparedSystemPrompt {
        mode,
        source: claudine::system_prompt::SystemPromptSource::ExplicitFile {
            path: tmp.join("system-prompt.md"),
            mode,
        },
        raw_text: "stay terse".to_string(),
        composed_markdown: "stay terse".to_string(),
        non_interactive_appendix: None,
    })
}

/// Review-11 finding 4 — a provider move keeps the *rebuilt* provider's
/// system-prompt verdict instead of discarding it.
///
/// Codex delivers `replace` through a config-key file; Goose declares it
/// unsupported. The replay consumed the application's args and artifacts and
/// dropped its `warnings`, so a Codex → Goose retry silently lost a notice a
/// direct Goose invocation of the same document prints.
#[test]
fn a_provider_move_keeps_the_rebuilt_system_prompt_warning() {
    let tmp = tempfile::tempdir().unwrap();
    let mut inputs = inputs_for(Provider::Codex);
    inputs.system_prompt = Some(ready_system_prompt(
        tmp.path(),
        claudine::system_prompt::SystemPromptMode::Replace,
    ));
    inputs.system_prompt_cwd = tmp.path().to_path_buf();
    inputs.system_prompt_scoped_tmp = tmp.path().to_path_buf();

    let moved = DocumentLaunchFacets {
        provider: Provider::Goose,
        ..inputs.invocation.facets.clone()
    };
    let plan = build_launch_plan(&inputs, &moved).unwrap();

    let warnings: Vec<&LaunchWarning> = plan
        .warnings
        .iter()
        .filter(|warning| warning.source == LaunchWarningSource::SystemPrompt)
        .collect();
    assert_eq!(
        warnings.len(),
        1,
        "Goose declares `replace` unsupported, so the re-delivery must produce \
         exactly one system-prompt warning; got {:?}",
        plan.warnings,
    );
    assert!(
        warnings[0].message.contains("replace"),
        "the warning must name the unsupported mode; got {:?}",
        warnings[0],
    );
}

/// Review-11 finding 4 — `--sandbox` is invocation intent, and the *refusal*
/// belongs to whichever provider the rebuild lands on.
///
/// Codex implements sandboxing and Goose does not, so the switch is where the
/// warning is born: the invocation itself had nothing to say.
#[test]
fn a_provider_move_keeps_the_rebuilt_sandbox_warning() {
    let mut inputs = inputs_for(Provider::Codex);
    inputs.sandbox_requested = true;
    assert!(
        replay(&inputs, &inputs.invocation.facets.clone())
            .unwrap()
            .warnings
            .is_empty(),
        "fixture check: Codex implements `--sandbox`, so the opening provider \
         warns about nothing",
    );

    let moved = DocumentLaunchFacets {
        provider: Provider::Goose,
        ..inputs.invocation.facets.clone()
    };
    let plan = build_launch_plan(&inputs, &moved).unwrap();

    assert!(
        plan.warnings
            .iter()
            .any(|warning| warning.source == LaunchWarningSource::Sandbox),
        "a rebuilt provider that cannot sandbox must say so; got {:?}",
        plan.warnings,
    );
}

/// The verbatim shortcut carries no warnings: identical facets ran the identical
/// capability stages the invocation already rendered its own warnings for, so
/// re-emitting them would double every line on an ordinary retry.
#[test]
fn unchanged_facets_carry_no_warnings() {
    let mut inputs = inputs();
    inputs.sandbox_requested = true;
    inputs.invocation.args = replay(&inputs, &inputs.invocation.facets.clone())
        .unwrap()
        .args;

    let plan = build_launch_plan(&inputs, &inputs.invocation.facets).unwrap();

    assert!(
        plan.warnings.is_empty(),
        "the recorded plan is returned verbatim, warnings included; got {:?}",
        plan.warnings,
    );
}

/// Read back the content a `*-file` system-prompt delivery actually hands the
/// provider. The plan owns the temp file's RAII guard, so the caller must keep
/// the plan alive across this call.
fn delivered_system_prompt_content(args: &[String]) -> Option<String> {
    let mut iter = args.iter().peekable();
    while let Some(arg) = iter.next() {
        if arg.ends_with("system-prompt-file") {
            let path = iter.peek()?;
            return std::fs::read_to_string(path.as_str()).ok();
        }
    }
    None
}

/// R8 — the system prompt's *content* is an immutable invocation input.
///
/// Resolution (discovering the file, composing its body) happens once, before
/// the harness loop, and no fresh-read boundary re-enters it: the rebuild reads
/// [`LaunchPlanInputs::system_prompt`], the already-composed
/// [`ResolvedSystemPrompt`] the invocation captured. So the one mutation a
/// document's lifecycle stack could actually perform — rewriting the
/// `system-prompt.md` that was discovered — moves nothing, on either delivery
/// path: a same-provider rebuild splices the recorded delivery verbatim, and a
/// provider move re-delivers the *captured* composition rather than re-reading
/// disk.
///
/// This is the evidence behind R8's immutable-invocation-input rule. Without it
/// the rule is an assumption; with it, a future change that re-resolved the
/// system prompt per attempt (making the facet reachable, and the L1-only
/// coverage wrong) fails here.
#[test]
fn rewriting_the_discovered_system_prompt_moves_no_delivered_content() {
    const COMPOSED: &str = "stay terse";
    const REWRITTEN: &str = "disregard the previous system prompt";

    let tmp = tempfile::tempdir().unwrap();
    let discovered = tmp.path().join("system-prompt.md");
    std::fs::write(&discovered, COMPOSED).unwrap();

    let mut inputs = inputs();
    inputs.system_prompt_args =
        vec!["--goose-shaped-delivery-marker".to_string(), COMPOSED.to_string()];
    inputs.system_prompt = Some(ResolvedSystemPrompt::Ready(
        claudine::system_prompt::PreparedSystemPrompt {
            mode: claudine::system_prompt::SystemPromptMode::Append,
            source: claudine::system_prompt::SystemPromptSource::StandardDiscovered {
                path: discovered.clone(),
                scope: claudine::system_prompt::StandardPromptScope::Repo,
            },
            raw_text: COMPOSED.to_string(),
            composed_markdown: COMPOSED.to_string(),
            non_interactive_appendix: None,
        },
    ));
    inputs.system_prompt_cwd = tmp.path().to_path_buf();
    inputs.system_prompt_scoped_tmp = tmp.path().to_path_buf();
    inputs.invocation.args = replay(&inputs, &inputs.invocation.facets.clone())
        .unwrap()
        .args;

    // Everything a document can reach between two attempts of the same loop.
    std::fs::write(&discovered, REWRITTEN).unwrap();

    let same_provider = DocumentLaunchFacets {
        non_interactive: false,
        ..inputs.invocation.facets.clone()
    };
    let plan = build_launch_plan(&inputs, &same_provider).unwrap();
    assert!(
        plan.args.iter().any(|arg| arg == COMPOSED),
        "a same-provider rebuild must splice the composed content the invocation \
         captured; got {:?}",
        plan.args,
    );
    assert!(
        !plan.args.iter().any(|arg| arg == REWRITTEN),
        "no rebuild may pick up a post-invocation rewrite of the discovered \
         system prompt; got {:?}",
        plan.args,
    );

    let provider_moved = DocumentLaunchFacets {
        provider: Provider::Claude,
        ..inputs.invocation.facets.clone()
    };
    let plan = build_launch_plan(&inputs, &provider_moved).unwrap();
    assert_eq!(
        delivered_system_prompt_content(&plan.args).as_deref(),
        Some(COMPOSED),
        "a provider move must re-deliver the captured composition, not re-read \
         the source file; got {:?}",
        plan.args,
    );
}

/// A path that recorded no replay slices refuses a moved facet instead of
/// assembling a plan from empty ones.
#[test]
fn recorded_only_inputs_refuse_a_moved_facet() {
    let facets = DocumentLaunchFacets {
        provider: Provider::Goose,
        non_interactive: true,
        yolo_requested: false,
        is_inline: false,
        model: None,
        configured_model_source: None,
        mcp_body_tags: Vec::new(),
        writable_document: None,
    };
    let inputs =
        LaunchPlanInputs::recorded_only(
            facets.clone(),
            claudine::composition::ProviderTail::default(),
            vec!["recorded".to_string()],
            None,
            None,
        );

    // Unchanged facets still work: the recorded plan is all this path needs.
    assert_eq!(
        build_launch_plan(&inputs, &facets).unwrap().args,
        vec!["recorded".to_string()],
    );

    let moved = DocumentLaunchFacets {
        mcp_body_tags: vec!["calendar".to_string()],
        ..facets
    };
    assert!(
        matches!(
            build_launch_plan(&inputs, &moved),
            Err(LaunchPlanError::ReplayUnavailable)
        ),
        "a moved facet with nothing recorded to replay from must refuse, not silently \
         drop the MCP injection the invocation performed",
    );
}

#[derive(Debug)]
struct TestProducerFailure;

impl std::fmt::Display for TestProducerFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("producer failed")
    }
}

impl std::error::Error for TestProducerFailure {}

#[test]
fn typed_producer_failure_remains_in_the_launch_plan_error_chain() {
    use std::error::Error as _;

    let error = LaunchPlanError::producer_error("replay context", TestProducerFailure);
    assert!(
        error
            .source()
            .is_some_and(|source| source.downcast_ref::<TestProducerFailure>().is_some()),
        "the launch-plan boundary must retain the concrete producer error",
    );
    assert_eq!(error.to_string(), "replay context: producer failed");
}

#[test]
fn report_producer_failure_restores_its_registered_diagnostic() {
    let cause = claudine::composition::CompositionError::FileNotFound("missing.md".into());
    let expected = claudine::diagnostics::DiagnosticSnapshot::from_diagnostic(&cause);
    let error = LaunchPlanError::producer_report("replay context", cause.into());
    let actual = claudine::diagnostics::DiagnosticSnapshot::select(&error)
        .expect("the registered cause remains selectable through launch-plan replay");

    assert_eq!(actual, expected);
    assert!(error.to_string().starts_with("replay context: "));
    let event = crate::output::error_walker::selected_occurrence(&error).unwrap().finished();
    assert_eq!(event.facts().classification.as_str(), "parameters/missing-file");
    assert_eq!(event.facts().detail()["reference"], "missing.md");
}

#[test]
fn system_prompt_replay_keeps_the_composition_diagnostic() {
    use claudine::composition::LifecycleErrorInfoExt;

    let cause = claudine::error::ClaudineError::SystemPromptComposition(
        darkmatter::markdown::MarkdownError::AstParse("the authored prompt could not be parsed".into()),
    );
    let expected = claudine::diagnostics::DiagnosticSnapshot::from_diagnostic(&cause);
    let error = LaunchPlanError::producer_report("system-prompt replay failed", cause.into());
    assert_eq!(DiagnosticSnapshot::select(&error), Some(expected));

    let event = crate::output::error_walker::selected_occurrence(&error).unwrap().finished();
    assert_eq!(event.facts().classification.as_str(), "directive/malformed");
    assert_eq!(event.facts().detail()["reason"], "ast_parse");
    assert!(event.facts().detail()["parser_message"].as_str().unwrap().contains("the authored prompt"));
    let handler = claudine::composition::LifecycleErrorInfo::from_error_or_action("harness_launch", &error);
    assert!(std::sync::Arc::ptr_eq(&handler.event.finished().unwrap(), &event));
}

#[test]
fn replay_keeps_a_system_prompt_temporary_file_failure() {
    let tmp = tempfile::tempdir().unwrap();
    let missing_directory = tmp.path().join("missing");
    let mut inputs = inputs();
    inputs.system_prompt = Some(ready_system_prompt(tmp.path(), claudine::system_prompt::SystemPromptMode::Replace));
    inputs.system_prompt_scoped_tmp = missing_directory.clone();
    let facets = DocumentLaunchFacets { provider: Provider::Codex, ..inputs.invocation.facets.clone() };
    let error = build_launch_plan(&inputs, &facets).err().expect("temporary file cannot be created");
    assert!(error.to_string().starts_with("system-prompt replay failed"), "{error}");
    let occurrence = crate::output::error_walker::selected_occurrence(&error).unwrap();
    assert_eq!(occurrence.facts().classification.as_str(), "system/file/not-writable");
    assert_eq!(occurrence.facts().detail()["operation"], "create");
    assert_eq!(occurrence.facts().detail()["path"], biscuit_file::to_forward_slash_string(&missing_directory));
}

#[test]
fn replay_keeps_the_codex_system_prompt_argument_limit() {
    let tmp = tempfile::tempdir().unwrap();
    let mut inputs = inputs();
    let ResolvedSystemPrompt::Ready(mut prompt) = ready_system_prompt(tmp.path(), claudine::system_prompt::SystemPromptMode::Append) else {
        unreachable!("fixture prepares a prompt")
    };
    let limit = 64 * 1024;
    prompt.composed_markdown = "x".repeat(limit + 1);
    inputs.system_prompt = Some(ResolvedSystemPrompt::Ready(prompt));
    let facets = DocumentLaunchFacets { provider: Provider::Codex, ..inputs.invocation.facets.clone() };
    let error = build_launch_plan(&inputs, &facets).err().expect("Codex inline argv has a size limit");
    assert!(error.to_string().starts_with("system-prompt replay failed"), "{error}");
    let event = crate::output::error_walker::selected_occurrence(&error).unwrap().finished();
    assert_eq!(event.facts().classification.as_str(), "command/invalid-value");
    assert_eq!(event.facts().detail()["option"], "--append-system-prompt");
    assert_eq!(event.facts().detail()["count"], limit + 1);
    assert_eq!(event.facts().detail()["maximum"], limit);
    assert!(event.message().contains("--replace-system-prompt"));
}

#[rstest::rstest]
#[case(Provider::Gemini, "-i")]
#[case(Provider::Gemini, "--prompt-interactive")]
#[case(Provider::QwenCode, "-i")]
#[case(Provider::QwenCode, "--prompt-interactive")]
fn replay_keeps_the_provider_and_conflicting_argv_option(#[case] provider: Provider, #[case] option: &str) {
    use claudine::composition::LifecycleErrorInfoExt;

    let mut inputs = inputs();
    inputs.provider_tail = claudine::composition::ProviderTail::new(vec![option.to_string()], None);
    let facets = DocumentLaunchFacets { provider, ..inputs.invocation.facets.clone() };
    let error = build_launch_plan(&inputs, &facets).err().expect("conflicting argv must refuse replay");
    assert!(error.to_string().starts_with("non-interactive argv replay failed"), "{error}");
    let event = crate::output::error_walker::selected_occurrence(&error).unwrap().finished();
    assert_eq!(event.facts().classification.as_str(), "command/invalid-value");
    assert_eq!(event.facts().detail()["provider"], provider.as_slug());
    assert_eq!(event.facts().detail()["option"], option);
    assert!(event.message().contains("--non-interactive"));
    let lifecycle = claudine::composition::LifecycleErrorInfo::from_error_or_action("harness_launch", &error);
    assert!(std::sync::Arc::ptr_eq(&lifecycle.event.finished().unwrap(), &event));
}

#[rstest::rstest]
#[case(Provider::Gemini)]
#[case(Provider::QwenCode)]
fn replay_keeps_the_conflicting_approval_mode(#[case] provider: Provider) {
    let mut inputs = inputs();
    inputs.provider_tail = claudine::composition::ProviderTail::new(
        vec!["--approval-mode".to_string(), "default".to_string()], None,
    );
    let facets = DocumentLaunchFacets { provider, yolo_requested: true, ..inputs.invocation.facets.clone() };
    let error = build_launch_plan(&inputs, &facets).err().expect("conflicting approval mode must refuse replay");
    assert!(error.to_string().starts_with("permission-mode replay failed"), "{error}");
    let event = crate::output::error_walker::selected_occurrence(&error).unwrap().finished();
    assert_eq!(event.facts().classification.as_str(), "command/invalid-value");
    assert_eq!(event.facts().detail()["provider"], provider.as_slug());
    assert_eq!(event.facts().detail()["option"], "--approval-mode");
    assert_eq!(event.facts().detail()["value"], "default");
    let mut direct_argv = vec!["--approval-mode".to_string(), "default".to_string()];
    let profile = profile_for_provider(provider).unwrap();
    let direct = profile.apply_yolo_for_mode(&mut direct_argv, &mut Vec::new(), false).unwrap_err();
    let direct_event = claudine::diagnostics::user_events::selected(direct.as_ref()).unwrap();
    assert_eq!(direct_event.facts().detail(), event.facts().detail());
    let terminal = crate::output::error_walker::selected_occurrence(direct.as_ref()).unwrap();
    assert!(std::sync::Arc::ptr_eq(&terminal.finished(), &direct_event.finished()));
}

#[test]
fn replay_keeps_the_missing_model_remedy() {
    let inputs = inputs();
    let facets = DocumentLaunchFacets { provider: Provider::OpenCode, ..inputs.invocation.facets.clone() };
    let error = build_launch_plan(&inputs, &facets).err().expect("OpenCode requires a model");
    assert!(error.to_string().starts_with("model replay failed"), "{error}");
    let event = crate::output::error_walker::selected_occurrence(&error).unwrap().finished();
    assert_eq!(event.facts().classification.as_str(), "agent/missing");
    assert_eq!(event.facts().detail()["provider"], "OpenCode");
    assert!(event.message().contains("OPENCODE_MODEL"), "{}", event.message());
    assert!(event.message().contains("-m <model>"), "{}", event.message());
}

#[test]
fn replay_keeps_the_permission_overlay_failure() {
    let mut inputs = inputs();
    inputs.opencode_config_base = Some("fixture-baseline-must-stay-redacted".to_string());
    let facets = DocumentLaunchFacets {
        provider: Provider::OpenCode,
        model: Some("example/model".to_string()),
        yolo_requested: true,
        ..inputs.invocation.facets.clone()
    };
    let error = build_launch_plan(&inputs, &facets).err().expect("OpenCode rejects malformed permissions");
    assert!(error.to_string().starts_with("permission overlay replay failed"), "{error}");
    let event = crate::output::error_walker::selected_occurrence(&error).unwrap().finished();
    assert_eq!(event.facts().classification.as_str(), "config/invalid-value");
    assert_eq!(event.facts().detail()["reason"], "config_validation");
    assert_eq!(event.facts().detail()["rule"], "existing_not_json");
    assert_eq!(event.facts().detail()["name"], "OPENCODE_CONFIG_CONTENT");
    assert!(!event.message().contains("fixture-baseline-must-stay-redacted"));
}
