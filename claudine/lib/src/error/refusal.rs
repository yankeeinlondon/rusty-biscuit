//! The typed facts a configuration, policy, linking, or MCP refusal sends in
//! place of its native text.

use crate::provider::Provider;

/// The typed facts of a configuration or policy refusal: the check that
/// failed and its operands. An event sends these; `text` is the native
/// `Display` and is never sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal(Box<RefusalFacts>);

#[allow(missing_docs)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusalFacts {
    pub check: Check,
    /// The setting, route, source, or variable the check is about.
    pub name: Option<String>,
    /// The refused value as written.
    pub value: Option<String>,
    pub provider: Option<Provider>,
    pub text: String,
}

#[allow(missing_docs)]
impl Refusal {
    pub fn of(check: Check) -> Self {
        Self(Box::new(RefusalFacts { check, name: None, value: None, provider: None, text: String::new() }))
    }
    pub fn name(mut self, name: impl Into<String>) -> Self {
        self.0.name = Some(name.into());
        self
    }
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.0.value = Some(value.into());
        self
    }
    pub fn provider(mut self, provider: Provider) -> Self {
        self.0.provider = Some(provider);
        self
    }
    pub fn text(mut self, text: impl Into<String>) -> Self {
        self.0.text = text.into();
        self
    }
}

impl std::ops::Deref for Refusal {
    type Target = RefusalFacts;
    fn deref(&self) -> &RefusalFacts { &self.0 }
}

impl std::fmt::Display for Refusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { f.write_str(&self.text) }
}

macro_rules! tokens {
    ($(#[$meta:meta])* $name:ident { $($variant:ident => $token:literal,)+ }) => {
        $(#[$meta])*
        #[allow(missing_docs)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $name { $($variant,)+ }
        impl $name {
            /// Every value, for a test that walks the closed set.
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];
            /// The token an event sends for this value.
            pub fn token(self) -> &'static str { match self { $(Self::$variant => $token,)+ } }
        }
    };
}

tokens! {
    /// A check a [`Refusal`] failed, sent as `detail.rule`.
    Check {
        ExistingNotUtf8 => "existing_not_utf8",
        ExistingNotJson => "existing_not_json",
        ExistingNotObject => "existing_not_object",
        ExitScopeUnknownAgent => "exit_scope_unknown_agent",
        ExitPatternsEmpty => "exit_patterns_empty",
        MessengerNameBlank => "messenger_name_blank",
        MessengerActiveBlank => "messenger_active_blank",
        MessengerActiveUnknown => "messenger_active_unknown",
        MessengerFieldBlank => "messenger_field_blank",
        MessengerWebhookEnvBlank => "messenger_webhook_env_blank",
        MessengerWebhookInvalid => "messenger_webhook_invalid",
        CommandMissing => "command_missing",
        CommandNotOnPath => "command_not_on_path",
        ShebangEmpty => "shebang_empty",
        ShebangInterpreterMissing => "shebang_interpreter_missing",
        ShebangInterpreterNotOnPath => "shebang_interpreter_not_on_path",
        ScriptInterpreterMissing => "script_interpreter_missing",
        EnvSwitchInvalid => "env_switch_invalid",
        ProtectAllowPathsUnsupported => "protect_allow_paths_unsupported",
        ProtectWritePathSurface => "protect_write_path_surface",
        UnknownSoundEffect => "unknown_sound_effect",
        SqlIdentifierEmpty => "sql_identifier_empty",
        SqlIdentifierInvalid => "sql_identifier_invalid",
        SessionNotFound => "session_not_found",
        StoredProviderUnknown => "stored_provider_unknown",
        StoredEventUnknown => "stored_event_unknown",
        PolicySourceWithoutPath => "policy_source_without_path",
        PolicyPathUnavailable => "policy_path_unavailable",
        PolicyTargetUndetermined => "policy_target_undetermined",
        LinkCommandNotOnPath => "link_command_not_on_path",
        LinkSourceOutsideRoot => "link_source_outside_root",
        LinkSourceIsRoot => "link_source_is_root",
        LinkDestinationWithoutParent => "link_destination_without_parent",
        LinkSourceWithoutParent => "link_source_without_parent",
        LinkNoEntrypoint => "link_no_entrypoint",
        LinkFrontmatterNotMapping => "link_frontmatter_not_mapping",
        LinkFrontmatterUnclosed => "link_frontmatter_unclosed",
        LinkFrontmatterLayout => "link_frontmatter_layout",
    }
}

tokens! {
    /// Why a provider cannot perform an MCP operation.
    McpUnsupported {
        NoMcp => "no_mcp",
        NoConfigPath => "no_config_path",
        ExportNotImplemented => "export_not_implemented",
    }
}

impl std::fmt::Display for McpUnsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::NoMcp => "no MCP",
            Self::NoConfigPath => "no config path for scope",
            Self::ExportNotImplemented => "export not implemented",
        })
    }
}

tokens! {
    /// Which kind of policy change a provider backend cannot make.
    UnsupportedPolicyChange {
        LocalOverrideTarget => "local_override_target",
        Operation => "operation",
    }
}
