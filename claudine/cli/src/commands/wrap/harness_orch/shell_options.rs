use std::path::{Path, PathBuf};
use std::sync::Arc;

use claudine::harness::CapturedPermissions;

/// Shell approval options deciding with `permissions`, the configuration
/// captured for the source document (see
/// [`CapturedPermissions::for_source`]).
pub(crate) fn build_harness_shell_options(permissions: CapturedPermissions) -> claudine::harness::ShellApprovalOptions {
    build_harness_shell_options_with_cache(permissions, None)
}

/// Build shell approval options, optionally reusing a shared approval
/// cache. Callers like the sequence orchestrator pass a shared cache so
/// that "allow once" approvals from earlier steps carry over to later
/// ones for the duration of the sequence run.
///
/// The interactive approval handler is installed whenever the process
/// can actually prompt — i.e. stdin and stderr are both TTYs. This is
/// independent of whether the spawned agent runs in interactive mode:
/// shell approval happens during preflight, before any agent is launched,
/// so there is no TTY contention. Non-TTY environments (CI, piped input)
/// get no handler and unapproved commands hard-fail as before.
pub(crate) fn build_harness_shell_options_with_cache(
    permissions: CapturedPermissions,
    shared_cache: Option<claudine::composition::SharedApprovalCache>,
) -> claudine::harness::ShellApprovalOptions {
    let approval_handler = prompt_handler(darkmatter_cli::approval::can_prompt_interactively());
    let mut opts = claudine::harness::ShellApprovalOptions {
        permissions,
        approval_handler,
        ..Default::default()
    };
    if let Some(cache) = shared_cache {
        opts.approval_cache = cache;
    }
    opts
}

/// `error` marked as raised while the launch requested the provider's
/// permission bypass ([`claudine::composition::CompositionError::with_provider_bypass_requested`]),
/// when `requested` and the audit that refused it under `approval_options`
/// was open. A recorded set closes the window, and a refusal there keeps its
/// own guidance. The policy itself never sees the request.
pub(crate) fn mark_provider_bypass(
    requested: bool,
    approval_options: &claudine::harness::ShellApprovalOptions,
    error: claudine::composition::CompositionError,
) -> claudine::composition::CompositionError {
    if requested && approval_options.closed_approvals.is_none() {
        error.with_provider_bypass_requested()
    } else {
        error
    }
}

/// The installed approval prompt: `md`'s own, which shows a template's
/// placeholders and only the choices a request offers. Without a terminal
/// there is no prompt, and an unapproved command fails as approval
/// unavailable.
fn prompt_handler(can_prompt: bool) -> Option<SharedApprovalHandler> {
    can_prompt.then(|| Arc::new(darkmatter_cli::approval::CliShellApprovalHandler) as SharedApprovalHandler)
}

/// The schema-slot session one launch pre-validates and composes a document
/// with ([`claudine::composition::launch_slot_session`]): a read
/// `permissions.network: ask` leaves undecided is asked about on the terminal
/// when one can prompt, and is `dm.schema.slot_approval_required` otherwise.
#[allow(clippy::result_large_err)]
pub(crate) fn launch_slot_session(
    invocation: &claudine::invocation_context::InvocationContext,
    context: &biscuit_file::FileResolutionContext,
) -> Result<Arc<darkmatter::markdown::schemas::slots::SlotSession>, claudine::composition::CompositionError> {
    claudine::composition::launch_slot_session(
        Some(invocation),
        context,
        prompt_handler(darkmatter_cli::approval::can_prompt_interactively()),
    )
}

type SharedApprovalHandler =
    Arc<dyn darkmatter::markdown::compose::shell_expansion::ShellApprovalHandler>;

#[derive(Clone)]
pub(crate) struct CachedHarnessLoopContext {
    pub(crate) source_path: PathBuf,
    pub(crate) repo_root: Option<PathBuf>,
    pub(crate) shell_options: claudine::harness::ShellApprovalOptions,
    /// The approval handler the run launched with, retained across a freeze.
    ///
    /// `freeze_shell_approvals` drops the live handler to close the approval
    /// window for the *current* document. Without this copy the drop would be
    /// permanent for the whole invocation, which would silently deny a proxy
    /// target its own approval window — see [`Self::refresh`].
    thawed_handler: Option<SharedApprovalHandler>,
}

impl CachedHarnessLoopContext {
    pub(crate) fn with_shell_options(
        source_path: &Path,
        repo_root: Option<&Path>,
        shell_options: claudine::harness::ShellApprovalOptions,
    ) -> Self {
        Self {
            source_path: source_path.to_path_buf(),
            repo_root: repo_root.map(Path::to_path_buf),
            thawed_handler: shell_options.approval_handler.clone(),
            shell_options,
        }
    }

    /// Re-point the options at `source_path` and the `permissions` captured
    /// for it, and — when the active document actually changed — reopen the
    /// approval window.
    ///
    /// The thaw is what makes a proxy target's shell approval equivalent to
    /// invoking that target directly (R9). A freeze is scoped to the document
    /// that earned it: the source's frozen cache must not decide, on the
    /// target's behalf, that a command the target alone declares is denied.
    /// Re-prompting here is free of TTY contention because the source's child
    /// process has already exited and the target has not launched yet.
    ///
    /// Only a document change thaws. Retry and resume re-read the *same*
    /// document mid-run, where the freeze is the point: their unchanged
    /// commands hit the invocation-wide cache and new ones stay denied rather
    /// than prompting behind a live agent.
    pub(crate) fn refresh(&mut self, source_path: &Path, repo_root: Option<&Path>, permissions: CapturedPermissions) {
        let repo_root = repo_root.map(Path::to_path_buf);
        if self.source_path != source_path || self.repo_root != repo_root {
            self.source_path = source_path.to_path_buf();
            self.repo_root = repo_root;
            self.shell_options.permissions = permissions;
            self.shell_options.approval_handler = self.thawed_handler.clone();
        }
    }

    pub(crate) fn shell_options(&self) -> &claudine::harness::ShellApprovalOptions {
        &self.shell_options
    }

    /// Strip the interactive approval handler so subsequent harness-loop
    /// iterations operate in deny-only mode.  Cached and pre-approved
    /// commands still pass; new uncached commands are denied without
    /// prompting.  This enforces the spec contract: "all shell approvals
    /// are resolved before the provider workflow begins."
    ///
    /// Scoped to the active document — [`Self::refresh`] reopens the window
    /// when the run hands off to a different one.
    pub(crate) fn freeze_shell_approvals(&mut self) {
        self.shell_options.approval_handler = None;
    }
}

/// Permissions captured from a temporary home, so a test never reads or
/// writes the process's home.
#[cfg(test)]
pub(crate) mod test_permissions {
    use std::path::Path;
    use std::sync::Arc;

    use claudine::harness::CapturedPermissions;

    /// The configuration of a user whose home is `home`, with `rules` as the
    /// `permissions.shell-commands` of `~/.darkmatter.yaml` (no file is
    /// written when there are none), and no repository.
    pub(crate) fn user_config(home: &Path, rules: &[&str]) -> Arc<darkmatter::config::load::ConfigSnapshot> {
        std::fs::create_dir_all(home).unwrap();
        if !rules.is_empty() {
            let mut text = String::from("permissions:\n  shell-commands:\n");
            for rule in rules {
                text.push_str(&format!("    - {}\n", serde_json::to_string(rule).unwrap()));
            }
            std::fs::write(home.join(".darkmatter.yaml"), text).unwrap();
        }
        let context = biscuit_file::FileResolutionContext::from_snapshot(home, Some(home.to_path_buf()), Default::default());
        Arc::new(
            darkmatter::config::load::ConfigSnapshot::load(&context, None, darkmatter::config::load::ConfigLoadMode::Passive)
                .unwrap(),
        )
    }

    /// [`user_config`]'s evaluated permissions.
    pub(crate) fn user_permissions(home: &Path, rules: &[&str]) -> CapturedPermissions {
        CapturedPermissions::of_snapshot(&user_config(home, rules))
    }

    /// The `permissions.shell-commands` entries saved under `home`, as written.
    pub(crate) fn saved_rules(home: &Path) -> Vec<String> {
        let snapshot = user_config(home, &[]);
        let policy = snapshot.policy().unwrap();
        policy.user().permissions().shell_commands.value.iter().map(|entry| entry.authored.clone()).collect()
    }
}

#[cfg(test)]
mod tests;
