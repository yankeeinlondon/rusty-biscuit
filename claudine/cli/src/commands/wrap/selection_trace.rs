//! The record of a provider selection: each source the selector consulted,
//! in precedence order, and what it found there.
//!
//! The selectors (`sequence/providers.rs::select_target`,
//! `composition/target.rs::decide_target`) push a link in the branch that
//! consults a source, so the record is the decision as it was made, never a
//! second description of it. A dry run renders it under the provider
//! finding; a real run ignores it.

/// What one consulted source held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LinkState {
    /// A command-line source the caller did not give.
    NotGiven,
    /// A document or task source that does not write the key.
    NotSet,
    /// The source wrote this value, and it decided the provider.
    Chose(String),
    /// The source wrote this value, which the task's turn evaluates.
    AtLaunch(String),
    /// The source wrote this value, which selects no provider.
    Unusable { value: String, why: Unusable },
}

/// Why a value a source wrote selects no provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unusable {
    NoProvider,
    UnknownProvider,
    /// The named provider's `binary` is not on `PATH`.
    NotInstalled { binary: String },
    MultipleInstalled,
    NoneInstalled,
}

impl Unusable {
    /// The `why` token of a `consulted` entry.
    fn token(&self) -> &'static str {
        match self {
            Self::NoProvider => "no_provider",
            Self::UnknownProvider => "unknown_provider",
            Self::NotInstalled { .. } => "not_installed",
            Self::MultipleInstalled => "multiple_installed",
            Self::NoneInstalled => "none_installed",
        }
    }
}

impl std::fmt::Display for Unusable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoProvider => f.write_str("names no provider"),
            Self::UnknownProvider => f.write_str("not a known provider"),
            Self::NotInstalled { binary } => write!(f, "not installed: `{binary}` is not on PATH"),
            Self::MultipleInstalled => f.write_str("more than one listed provider is installed, so a run asks"),
            Self::NoneInstalled => f.write_str("no listed provider is installed"),
        }
    }
}

/// One consulted source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct TraceLink {
    /// The source as the report names it (`--provider flag`, `plan.md agent`).
    pub(crate) source: String,
    pub(crate) state: LinkState,
    /// The task key that holds the value the author meant for this source,
    /// which the selector does not read; the event's message explains it.
    pub(crate) see: Option<&'static str>,
}

/// The consulted sources, in the order the selector read them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SelectionTrace {
    links: Vec<TraceLink>,
}

impl SelectionTrace {
    pub(crate) fn push(&mut self, source: impl Into<String>, state: LinkState) {
        self.links.push(TraceLink { source: source.into(), state, see: None });
    }

    /// Point the link read from `source`, if any, at the task key `see`.
    pub(crate) fn refer(&mut self, source: &str, see: &'static str) {
        if let Some(link) = self.links.iter_mut().find(|link| link.source == source) {
            link.see = Some(see);
        }
    }

    pub(crate) fn links(&self) -> &[TraceLink] {
        &self.links
    }

    /// The chain as the typed `consulted` fact of an `agent/*` event: each
    /// source in the order read, a state token, and the masked value it
    /// wrote. An unusable value adds `why`, with the `binary` a provider
    /// that is not installed runs as; a link whose value the task wrote
    /// under another key names that key as `see`.
    pub(crate) fn facts(&self) -> Vec<serde_json::Value> {
        self.links
            .iter()
            .map(|link| {
                let (state, value) = match &link.state {
                    LinkState::NotGiven => ("not_given", None),
                    LinkState::NotSet => ("not_set", None),
                    LinkState::Chose(value) => ("chosen", Some(value)),
                    LinkState::AtLaunch(value) => ("at_launch", Some(value)),
                    LinkState::Unusable { value, .. } => ("unusable", Some(value)),
                };
                let mut fact = serde_json::json!({"source": link.source, "state": state});
                if let Some(value) = value {
                    fact["value"] = masked(value).into();
                }
                if let LinkState::Unusable { why, .. } = &link.state {
                    fact["why"] = why.token().into();
                    if let Unusable::NotInstalled { binary } = why {
                        fact["binary"] = binary.as_str().into();
                    }
                }
                if let Some(see) = link.see {
                    fact["see"] = see.into();
                }
                fact
            })
            .collect()
    }

    /// The chain as numbered lines with aligned states. Values pass through
    /// the secret masker, since a hint may carry any text.
    pub(crate) fn lines(&self) -> Vec<String> {
        let width = self.links.iter().map(|link| link.source.chars().count()).max().unwrap_or(0) + 2;
        self.links
            .iter()
            .enumerate()
            .map(|(index, link)| {
                let state = match &link.state {
                    LinkState::NotGiven => "not given".to_string(),
                    LinkState::NotSet => "not set".to_string(),
                    LinkState::Chose(value) => format!("`{}` (chosen)", masked(value)),
                    LinkState::AtLaunch(value) => format!("`{}` (decided when the task runs)", masked(value)),
                    LinkState::Unusable { value, why } => format!("`{}`: {why}", masked(value)),
                };
                match link.see {
                    Some(see) => format!("{}. {:<width$}{state} (see `{see}:` above)", index + 1, link.source),
                    None => format!("{}. {:<width$}{state}", index + 1, link.source),
                }
            })
            .collect()
    }
}

fn masked(value: &str) -> String {
    claudine::secrets::mask_secrets(value).into_owned()
}

/// A hint value as written: a string bare, anything else as JSON.
pub(crate) fn hint_text(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

/// The `agent` parsed `hints` hold, written back as a hint value.
pub(crate) fn hints_agent_value(hints: &claudine::composition::EffectiveSelectionHints) -> serde_json::Value {
    use claudine::composition::AgentHint;
    use serde_json::Value;
    let slug = |provider: &claudine::provider::Provider| Value::String(provider.as_slug().to_string());
    match &hints.agent {
        Some(AgentHint::Single(provider)) => slug(provider),
        Some(AgentHint::List(providers)) => Value::Array(
            providers.iter().map(slug).chain(hints.agent_invalid.iter().cloned().map(Value::String)).collect(),
        ),
        None if hints.agent_was_list => Value::Array(hints.agent_invalid.iter().cloned().map(Value::String).collect()),
        None => hints.agent_invalid.first().cloned().map_or(Value::Null, Value::String),
    }
}

/// Why a classified hint selected no provider without asking; `None` for a
/// state that selects one.
pub(crate) fn unusable_reason(state: &claudine::composition::AgentResolutionState) -> Option<Unusable> {
    use claudine::composition::AgentResolutionState as State;
    Some(match state {
        State::Selected { .. } | State::ListOneInstalled { .. } => return None,
        State::NoAgent => Unusable::NoProvider,
        State::SingleInvalid { .. } => Unusable::UnknownProvider,
        State::SingleNotInstalled { provider } => {
            Unusable::NotInstalled { binary: claudine::provider::provider_info(*provider).binary.to_string() }
        }
        State::ListMultipleInstalled { .. } => Unusable::MultipleInstalled,
        State::ZeroInstalledList { .. } => Unusable::NoneInstalled,
    })
}

/// The link for a hint the selector classified: chosen, or why not.
pub(crate) fn classified(value: &serde_json::Value, state: &claudine::composition::AgentResolutionState) -> LinkState {
    match unusable_reason(state) {
        None => LinkState::Chose(hint_text(value)),
        Some(why) => LinkState::Unusable { value: hint_text(value), why },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_number_and_align_each_link_and_mask_secret_shaped_values() {
        let mut trace = SelectionTrace::default();
        trace.push("--provider flag", LinkState::NotGiven);
        trace.push("plan.md agent", LinkState::Unusable { value: "clade".into(), why: Unusable::UnknownProvider });
        trace.push("x agent", LinkState::Chose("sk-ant-api03-abcdefghijklmnopqrstuvwxyz0123456789".into()));
        trace.push("with.agent", LinkState::Unusable {
            value: "kimi".into(),
            why: Unusable::NotInstalled { binary: "kimi".into() },
        });
        trace.refer("with.agent", "agent");
        let lines = trace.lines();
        assert_eq!(lines[0], "1. --provider flag  not given");
        assert_eq!(lines[1], "2. plan.md agent    `clade`: not a known provider");
        assert!(lines[2].starts_with("3. x agent          `"), "{}", lines[2]);
        assert!(!lines[2].contains("abcdefghijklmnop"), "a secret-shaped value is masked: {}", lines[2]);
        let facts = trace.facts();
        assert_eq!(facts[0], serde_json::json!({"source": "--provider flag", "state": "not_given"}));
        assert_eq!(
            facts[1],
            serde_json::json!({"source": "plan.md agent", "state": "unusable", "value": "clade", "why": "unknown_provider"})
        );
        assert_eq!(
            facts[3],
            serde_json::json!({
                "source": "with.agent", "state": "unusable", "value": "kimi", "why": "not_installed", "binary": "kimi", "see": "agent"
            })
        );
        assert_eq!(lines[3], "4. with.agent       `kimi`: not installed: `kimi` is not on PATH (see `agent:` above)");
        assert_eq!(facts[2]["state"], "chosen");
        assert!(!facts[2]["value"].as_str().unwrap().contains("abcdefghijklmnop"), "{facts:?}");
    }
}
