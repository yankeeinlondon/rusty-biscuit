mod attempt;
mod launch;
mod loop_control;
mod prompt;
mod session_key;
mod shell_options;
mod types;

pub(crate) use attempt::execute_harness_attempt;
pub(crate) use launch::build_harness_launch;
pub(crate) use session_key::session_compat_key;
pub(crate) use loop_control::{LaunchRebuildIntent, hintless_launch_model, planned_fallback_model, run_harness_loop};
pub(crate) use prompt::{
    bootstrap_harness_prompt, find_wrapper_harness_source, load_overlaid_document,
    materialize_passthrough_harness_seed,
    materialized_harness_prompt_from_prepared, preflight_harness_document,
};
#[cfg(test)]
pub(crate) use prompt::materialize_harness_prompt;
#[cfg(test)]
pub(crate) use shell_options::test_permissions;
pub(crate) use shell_options::{
    CachedHarnessLoopContext, apply_composition_shell_overrides, build_harness_shell_options,
    build_harness_shell_options_with_cache, launch_slot_session,
};
pub(crate) use types::{
    AttemptLaunch, HarnessPromptMode, HarnessPromptState, LoopPassPreparation,
    MaterializedHarnessPrompt, RetainedLoopSource, UnrecoveredLifecycleDowngrade,
    harness_prompt_mode_label,
};
