//! The refusals an interactive session makes before it launches, shared by
//! the composition executor and the passive dry run
//! (`commands/document_check`), so both refuse the same sessions with the
//! same typed error.

use std::path::Path;
use std::time::Duration;

use claudine::composition::{
    CompositionError, ResolvedSessionInteractivity, SessionInteractivitySource, SettingOrigin,
};
use claudine::provider::{Provider, provider_info};

use super::timeouts::{TimeoutResolutionInput, resolve_single_timeout};

type AuthoredSetting<'a> = &'a dyn Fn(&str) -> Option<SettingOrigin>;

/// The prompt document a session launches, as its refusals name the
/// settings it read: who supplied a frontmatter key.
pub(crate) struct LaunchDocument<'a> {
    /// The prompt document.
    pub(crate) path: &'a Path,
    /// Who layered `key` over the document (a caller setter, a task's
    /// `with:`), as a phrase completing "supplied by …"; `None` when the run
    /// reads the document's own value.
    pub(crate) supplier: &'a dyn Fn(&str) -> Option<String>,
    /// A proven authored location for a setting supplied by a task.
    pub(crate) authored_setting: Option<AuthoredSetting<'a>>,
}

impl LaunchDocument<'_> {
    /// Who supplied frontmatter `key`: its caller, else the document where it
    /// writes the key; `None` when neither (a schema default).
    pub(crate) fn origin(&self, key: &str) -> Option<SettingOrigin> {
        if let Some(origin) = self.authored_setting.and_then(|authored| authored(key)) {
            return Some(origin);
        }
        match (self.supplier)(key) {
            Some(supplier) => Some(SettingOrigin::supplied(supplier)),
            None => SettingOrigin::document_key(self.path, key),
        }
    }

    /// Who made the session interactive.
    fn interactive_origin(&self, source: SessionInteractivitySource) -> Option<Box<SettingOrigin>> {
        match source {
            SessionInteractivitySource::InteractiveFlag => {
                Some(SettingOrigin::supplied("the command line (`-i`/`--interactive`)"))
            }
            SessionInteractivitySource::Frontmatter => self.origin("interactive"),
            SessionInteractivitySource::NoInteractiveFlag | SessionInteractivitySource::Default => None,
        }
        .map(Box::new)
    }
}

/// The refusal of an interactive inline composition on `provider`, which
/// cannot capture the final assistant message the inline body is written
/// from; `None` when the session is not interactive, not inline, or the
/// provider can.
pub(crate) fn inline_interactive_refusal(
    provider: Provider,
    session: ResolvedSessionInteractivity,
    inline: bool,
    document: &LaunchDocument<'_>,
) -> Option<CompositionError> {
    (session.value && inline && !provider_info(provider).supports_interactive_inline_closure).then(|| {
        CompositionError::InlineInteractiveUnsupported {
            provider: provider.to_string(),
            source_kind: session.source,
            origin: document.interactive_origin(session.source),
        }
    })
}

/// The refusal of an interactive session given an explicit wall-clock or
/// step-silence timeout, from the flag (`cli_timeout`, `cli_step_timeout`),
/// the frontmatter's `timeout`/`step_timeout` (`frontmatter_timeout`,
/// `frontmatter_step_timeout`, already parsed by the caller), or
/// `CLAUDINE_TIMEOUT`/`CLAUDINE_STEP_TIMEOUT`. The built-in step-silence
/// default never conflicts: an interactive session ignores it. `None` when
/// the session is not interactive or no timeout was requested.
pub(crate) fn interactive_timeout_conflict(
    session: ResolvedSessionInteractivity,
    cli_timeout: Option<&str>,
    cli_step_timeout: Option<&str>,
    frontmatter_timeout: Option<Duration>,
    frontmatter_step_timeout: Option<Duration>,
    document: &LaunchDocument<'_>,
) -> Option<CompositionError> {
    if !session.value {
        return None;
    }
    // Who supplied the timeout, by the layer `resolve_single_timeout` reads
    // first: a flag that parses, the frontmatter, then the environment
    // variable (which the built-in default never satisfies here).
    let requested = |flag: &str, key: &str, cli: Option<&str>, frontmatter: Option<Duration>, env_var: &'static str| {
        if let Some(raw) = cli.filter(|raw| claudine::harness::parse_timeout(raw, Path::new("<cli>")).is_ok()) {
            Some(Some(SettingOrigin::supplied(format!("the command line (`{flag} {raw}`)"))))
        } else if frontmatter.is_some() {
            Some(document.origin(key))
        } else {
            resolve_single_timeout(TimeoutResolutionInput { cli: None, frontmatter: None, env_var, built_in: None })
                .map(|_| Some(SettingOrigin::supplied(format!("the environment variable `{env_var}`"))))
        }
    };
    let (flag, timeout_origin) =
        match requested("--timeout", "timeout", cli_timeout, frontmatter_timeout, "CLAUDINE_TIMEOUT") {
            Some(origin) => ("--timeout", origin),
            None => (
                "--step-timeout",
                requested("--step-timeout", "step_timeout", cli_step_timeout, frontmatter_step_timeout, "CLAUDINE_STEP_TIMEOUT")?,
            ),
        };
    Some(CompositionError::InteractiveTimeoutConflict {
        source_kind: session.source,
        flag,
        interactive_origin: document.interactive_origin(session.source),
        timeout_origin: timeout_origin.map(Box::new),
    })
}

/// Who layered frontmatter `key` over `prepared`'s document, as a live
/// launch knows it: a value its caller layers carry (a lifecycle `set`, a
/// setter, or for a sequence task, what the sequence passes it), else the
/// `proxy.with` or `retry.with` of the `overlay` that reached the document,
/// as a phrase completing
/// "supplied by …"; `None` when the run reads the document's own value.
pub(crate) fn caller_supplier(
    prepared: &claudine::composition::PreparedComposition,
    overlay: &claudine::composition::AnchoredOverlay,
    key: &str,
) -> Option<String> {
    let layered = prepared.input_layers.set_overrides.as_ref().and_then(serde_json::Value::as_object);
    if layered.is_some_and(|layered| layered.contains_key(key)) {
        let written = claudine::composition::runtime_set_supplier();
        if prepared.input_layers.value_suppliers.get(key) == Some(&written) {
            return Some(written.noun().to_string());
        }
        // A sequence passes its task data (its `with:`, its step values); a
        // setter is the caller's own, in a sequence too.
        let from_sequence = prepared.input_layers.sequence_binding.is_some()
            && prepared.input_layers.data_override_keys.contains(key);
        return Some(supplier_phrase(key, from_sequence));
    }
    overlay.supplier(key).map(|supplier| supplier.noun().to_string())
}

/// The supplier of `key` layered over a document: the sequence that runs
/// it as a task (`from_sequence`), else the command line's setter.
pub(crate) fn supplier_phrase(key: &str, from_sequence: bool) -> String {
    if from_sequence { "the sequence that runs this task".to_string() } else { format!("the caller (`{key}=…`)") }
}
