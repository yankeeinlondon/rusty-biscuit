use clap::Args;
use claudine::provider::{OutputFormatSelector, Provider, SwitchAttachment, match_switch_token, provider_info};
use color_eyre::eyre::Result;

/// Shared wrapper args for provider subcommands.
///
/// Every option declared here is Claudine's wherever it is written before the
/// first `--`: [`crate::argv::hoist_wrapper_options`] moves each one ahead of
/// the first positional before clap runs, so clap is the only parser and the
/// position of an option never changes its meaning. The owned surface is read
/// from this definition ([`crate::argv::OwnedFlags::for_wrapper`]).
///
/// Anything after the first `--` is the provider's and is never read as a
/// wrapper option, even when it collides with a Claudine option name. The
/// separator is Claudine's own boundary and is not forwarded
/// ([`consume_passthrough_separator`]).
///
/// Unknown flags (belonging to the underlying agent) flow into `passthrough`
/// thanks to `ignore_errors(true)` on wrapper subcommands (see `parse_cli`).
#[derive(Debug, Clone, Args)]
pub struct WrapperArgs {
    /// Print help for this wrapper command.
    #[arg(short, long)]
    pub help: bool,

    /// Enable provider-specific YOLO/auto-approval mode.
    ///
    /// `CLAUDINE_YOLO=true` in the environment is equivalent to `--yolo`
    /// on the command line; both activate the same single intent signal.
    /// Note: yolo intent does not mean yolo *applied* — interactive
    /// launches that don't expose a non-interactive bypass (e.g.
    /// OpenCode TUI) will suppress the flag and the reporter's
    /// `effective_yolo` field will be `false` for those sessions.
    #[arg(short = 'y', long, env = "CLAUDINE_YOLO")]
    pub yolo: bool,

    /// Preserve this env var even when it matches sensitive-name filters.
    #[arg(long = "include", value_name = "ENV_NAME")]
    pub include: Vec<String>,

    /// Force interactive mode even when a prompt string is provided.
    #[arg(short = 'i', long = "interactive")]
    pub interactive: bool,

    /// Draft the initial prompt in an external editor before launching the provider.
    ///
    /// Authoring only: the edited prompt then selects the session mode like a
    /// prompt given on the command line (non-interactive by default,
    /// interactive with `-i`). The editor needs a terminal on stdin and stdout
    /// whatever the session mode.
    #[arg(long)]
    pub edit: bool,

    /// Override the model used by the provider.
    #[arg(short = 'm', long = "model", value_name = "MODEL")]
    pub model: Option<String>,

    /// Not implemented: declared only so the run is refused with Claudine's
    /// own message ([`crate::args::refuse_output_option`]) rather than being
    /// forwarded to the provider. Hidden from help.
    #[arg(short = 'o', long = "output", value_name = "TARGET", hide = true)]
    pub output: Option<String>,

    /// Append a system prompt from a file.
    #[arg(
        long = "append-system-prompt",
        visible_alias = "asp",
        value_name = "FILE",
        conflicts_with = "replace_system_prompt"
    )]
    pub append_system_prompt: Option<String>,

    /// Replace the provider's system prompt with contents from a file.
    #[arg(
        long = "replace-system-prompt",
        visible_alias = "rsp",
        value_name = "FILE",
        conflicts_with = "append_system_prompt"
    )]
    pub replace_system_prompt: Option<String>,

    /// Wall-clock timeout (e.g. `30s`, `5m`, `2h`). Sends SIGTERM then SIGKILL.
    /// Only valid in non-interactive mode.
    #[arg(short = 't', long = "timeout", value_name = "DURATION")]
    pub timeout: Option<String>,

    /// Step-silence timeout (e.g. `30s`, `5m`). Kills the child when no stream
    /// event is observed for this long. Only valid in non-interactive
    /// structured-stream mode.
    #[arg(long = "step-timeout", value_name = "DURATION")]
    pub step_timeout: Option<String>,

    /// OpenCode stalled-generation backstop budget (e.g. `10m`). Aborts when
    /// OpenCode repeatedly drops generations with no progress for this long.
    /// OpenCode-scoped, structured-stream only; `0s` disables. Default `10m`.
    #[arg(long = "stall-timeout", value_name = "DURATION")]
    pub stall_timeout: Option<String>,

    /// Show what would be executed without requiring or launching the child executable.
    #[arg(long)]
    pub dry_run: bool,

    /// Suppress env details and info messages, but still show the system prompt when set.
    #[arg(short = 'q', long)]
    pub quiet: bool,

    /// Suppress all Claudine preflight output (header, env, info, warnings).
    #[arg(long, conflicts_with = "quiet")]
    pub silent: bool,

    /// Set the OPERATION env var for the wrapped session.
    #[arg(long = "operation", visible_alias = "op", value_name = "OP")]
    pub operation: Option<String>,

    /// Enable provider-specific sandboxing.
    #[arg(long)]
    pub sandbox: bool,

    /// Use only repo-scoped skills, commands, and agents via a provider overlay.
    #[arg(long)]
    pub repo: bool,

    /// Enable Claudine-managed MCP session composition.
    #[arg(long)]
    pub mcp: bool,

    /// Activate specific MCP servers by ID or alias (comma-separated).
    #[arg(long = "use", value_name = "ID", value_delimiter = ',')]
    pub mcp_use: Vec<String>,

    /// Treat unresolved or ambiguous MCP tags as hard errors.
    #[arg(long)]
    pub strict: bool,

    /// Emit a performance report to stderr after command completion.
    #[arg(long)]
    pub perf: bool,

    /// Arguments forwarded to the wrapped provider CLI.
    ///
    /// Because wrapper subcommands use `ignore_errors(true)` (see `parse_cli`
    /// in main.rs), unknown flags from the underlying agent CLI land here
    /// instead of causing a clap error.
    #[arg(
        value_name = "ARGS",
        num_args = 0..,
        trailing_var_arg = true,
        allow_hyphen_values = true
    )]
    pub passthrough: Vec<String>,
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|arg| arg == flag)
}

fn has_flag_value(args: &[String], flag: &str, value: &str) -> bool {
    args.iter().enumerate().any(|(index, arg)| {
        if let Some(inline) = arg.strip_prefix(&format!("{flag}=")) {
            return inline == value;
        }
        arg == flag && args.get(index + 1).is_some_and(|next| next == value)
    })
}

#[derive(Debug, thiserror::Error)]
#[error("{flag} has been retired; use `{replacement}` instead")]
pub(crate) struct RetiredCompositionFlag {
    pub(crate) flag: &'static str,
    pub(crate) replacement: &'static str,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum WrapperArgumentError {
    #[error("{option} requires an interactive terminal")]
    InteractiveTerminalRequired { option: &'static str },
    #[error("do not pass `{argument}` directly to claudine {provider}; use Claudine's `--yolo` or `-y` switches instead. Claudine uses this CLI convention for all agents it provides a wrapper to.")]
    DirectYolo { provider: claudine::provider::Provider, argument: String },
    #[error("--non-interactive conflicts with interactive prompt mode for {}", .provider.as_slug())]
    InteractivePromptConflict { provider: Provider, option: &'static str },
    #[error("--yolo conflicts with existing '--approval-mode {value}' for {}", .provider.as_slug())]
    ApprovalModeConflict { provider: Provider, value: String },
}

impl WrapperArgumentError {
    pub(crate) fn occurrence(&self) -> darkmatter::user_events::catalog::EventOccurrence {
        // The template writes the explanation from these typed facts.
        let detail = match self {
            Self::InteractiveTerminalRequired { option } => serde_json::json!({"reason":"interactive_terminal_required", "option":option}),
            Self::DirectYolo { provider, argument } => serde_json::json!({"reason":"direct_yolo", "provider":provider.as_slug(),
                "option":claudine::secrets::mask_secrets(argument).into_owned()}),
            Self::InteractivePromptConflict { provider, option } => serde_json::json!({"reason":"interactive_prompt_conflict",
                "provider":provider.as_slug(), "option":option}),
            Self::ApprovalModeConflict { provider, value } => serde_json::json!({"reason":"approval_mode_conflict",
                "provider":provider.as_slug(), "option":"--approval-mode", "value":claudine::secrets::mask_secrets(value).into_owned()}),
        };
        crate::output::error_walker::capture_cli_error(
            "command/invalid-value", detail, darkmatter::user_events::EventOrigin::Caller,
        )
    }

    pub(crate) fn into_captured_report(self) -> color_eyre::eyre::Report {
        claudine::diagnostics::user_events::CapturedOccurrence::new(self.occurrence())
            .with_source(self).into()
    }
}

/// Reject retired composition flags that should no longer be forwarded to
/// wrapped providers. Users should migrate to `claudine compose` or
/// `claudine inline-compose`.
pub(crate) fn reject_retired_composition_flags(args: &[String]) -> Result<()> {
    const RETIRED: &[(&str, &str)] = &[
        ("--compose", "claudine compose --<provider> <file>"),
        (
            "--frontmatter-prompt",
            "claudine inline-compose --<provider> <file>",
        ),
        (
            "--prompt-file",
            "the provider CLI directly (claudine compose has different semantics)",
        ),
    ];

    for (flag, replacement) in RETIRED {
        if args
            .iter()
            .any(|a| a == flag || a.starts_with(&format!("{flag}=")))
        {
            return Err(RetiredCompositionFlag { flag, replacement }.into());
        }
    }

    Ok(())
}

pub(crate) fn has_explicit_native_output_request(provider: Provider, args: &[String]) -> bool {
    let args_before_separator = args
        .iter()
        .position(|arg| arg == "--")
        .map_or(args, |separator| &args[..separator]);

    provider_info(provider)
        .output_formats
        .iter()
        .any(|format| match format.selector {
            OutputFormatSelector::Default | OutputFormatSelector::TransportFlag { .. } => false,
            OutputFormatSelector::Flag { flag } => has_flag(args_before_separator, flag),
            OutputFormatSelector::FlagValue { flag } => {
                has_flag_value(args_before_separator, flag, format.native_name)
            }
            OutputFormatSelector::Positional { token } => {
                args_before_separator.iter().any(|arg| arg == token)
            }
        })
}

/// Whether the provider's non-interactive argv names a nonempty model.
/// Only switch spellings and attachments established for its entrypoint
/// count. A literal provider-side `--` ends option recognition.
pub(crate) fn has_forwarded_model(profile: &dyn super::profile::WrapperProfile, args: &[String]) -> bool {
    forwarded_model(profile, args, true).is_some()
}

/// The last effective native model switch on provider argv.
pub(crate) fn forwarded_model<'a>(
    profile: &dyn super::profile::WrapperProfile, args: &'a [String], non_interactive: bool,
) -> Option<&'a str> {
    let provider = profile.provider();
    let model_flag = provider_info(provider).model_cli_flag?;
    let context = super::provider_tail_report::SwitchContext::for_launch(profile, non_interactive);
    let path: Vec<_> = context.command_path.iter().map(String::as_str).collect();
    args.iter().take_while(|arg| arg.as_str() != "--").enumerate().filter_map(|(index, arg)| {
        let token = match_switch_token(provider, &path, arg).filter(|token| token.switch.flag == model_flag)?;
        let value = match token.attached {
            Some((_, value)) => Some(value),
            None if token.switch.accepts(SwitchAttachment::Space) => {
                args.get(index + 1).map(String::as_str).filter(|value| !value.starts_with('-'))
            }
            None => None,
        };
        value.filter(|value| !value.is_empty())
    }).last()
}

pub(crate) fn print_wrapper_help(provider: Provider) {
    let slug = provider.as_slug();
    println!(
        "Wrap {provider} with Claudine preflight/env handling\n\
         \n\
         Usage: claudine {slug} [OPTIONS] [ARGS]...\n\
         \n\
         Arguments:\n\
         \x20 [ARGS]...  Arguments forwarded to the wrapped provider CLI\n\
         \n\
         Options:\n\
         \x20 -y, --yolo               Enable provider-specific YOLO/auto-approval mode\n\
         \x20     --include <ENV_NAME>  Preserve this env var even when it matches sensitive-name filters\n\
         \x20 -i, --interactive         Force interactive mode even when a prompt string is provided\n\
         \x20     --edit                Draft the initial prompt in an external editor; combine with -i for an interactive session\n\
         \x20 -m, --model <MODEL>       Override the model used by the provider\n\
          \x20     --asp <FILE>             Append a system prompt from a file\n\
           \x20     --rsp <FILE>             Replace the provider's system prompt with contents from a file\n\
            \x20 -t, --timeout <DURATION>  Wall-clock timeout like 30s, 5m, 2h (non-interactive only)\n\
         \x20     --stall-timeout <DURATION>  OpenCode stalled-generation backstop like 10m; 0s disables\n\
         \x20     --dry-run             Show what would be executed without requiring or launching the child executable\n\
         \x20 -q, --quiet              Suppress env details and info; still show the system prompt when set\n\
         \x20     --silent              Suppress all Claudine preflight output\n\
         \x20     --operation <OP>      Set the OPERATION env var for the wrapped session\n\
         \x20     --sandbox             Enable provider-specific sandboxing\n\
         \x20     --repo                Use only repo-scoped skills, commands, and agents\n\
         \x20     --mcp                 Enable Claudine-managed MCP session composition\n\
         \x20     --use <ID>            Activate specific MCP servers by ID or alias\n\
         \x20     --strict              Treat unresolved or ambiguous MCP tags as hard errors\n\
         \x20     --perf                Emit a performance report to stderr after command completion\n\
         \x20 -h, --help               Print help"
    );
}

/// Where the user's `--` separator put Claudine's argument boundary in the
/// wrapper passthrough vector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DashBoundary {
    /// clap kept the `--` token (it followed the first positional, so
    /// `trailing_var_arg` captured it verbatim) at this index.
    Literal(usize),
    /// clap consumed the `--` (it preceded every positional); the protected
    /// tail starts at this index and no separator token remains.
    Consumed(usize),
}

impl DashBoundary {
    fn protected_from(self) -> usize {
        match self {
            Self::Literal(index) | Self::Consumed(index) => index,
        }
    }
}

/// Locate the user's first `--` relative to the passthrough vector.
///
/// The raw process arguments decide which `--` is Claudine's: the tokens
/// after the first raw `--` are the passthrough's tail, so a later `--`
/// inside that tail stays the provider's own separator. When the raw
/// arguments do not end the passthrough (a caller that did not come from the
/// process command line), the first literal `--` in the passthrough is used.
fn find_passthrough_dash_boundary_with_raw(
    passthrough: &[String],
    raw_args: &[String],
) -> Option<DashBoundary> {
    if let Some(raw_pos) = raw_args.iter().position(|arg| arg == "--") {
        let raw_tail = &raw_args[raw_pos + 1..];
        if passthrough.ends_with(raw_tail) {
            let index = passthrough.len() - raw_tail.len();
            return Some(if index > 0 && passthrough[index - 1] == "--" {
                DashBoundary::Literal(index - 1)
            } else {
                DashBoundary::Consumed(index)
            });
        }
    }
    passthrough
        .iter()
        .position(|arg| arg == "--")
        .map(DashBoundary::Literal)
}

/// Consume the user's `--` separator from the passthrough.
///
/// The first `--` is Claudine's boundary, not the provider's: the separator
/// token itself is removed so the arguments after it reach the provider as the
/// options they were written as, ahead of any separator the provider profile
/// adds before a prompt.
///
/// Returns where the arguments after that `--` start in the passthrough once
/// it is removed; `None` when no `--` was written.
pub(crate) fn consume_passthrough_separator(args: &mut Vec<String>) -> Option<usize> {
    let raw: Vec<String> = std::env::args().collect();
    consume_passthrough_separator_with_raw(args, &raw)
}

/// [`consume_passthrough_separator`] against explicit raw process arguments
/// (`argv[0]` included).
pub(crate) fn consume_passthrough_separator_with_raw(args: &mut Vec<String>, raw_args: &[String]) -> Option<usize> {
    let boundary = find_passthrough_dash_boundary_with_raw(args, raw_args);
    consume_passthrough_separator_at(args, boundary)
}

fn consume_passthrough_separator_at(args: &mut Vec<String>, dash_boundary: Option<DashBoundary>) -> Option<usize> {
    let boundary = dash_boundary?;
    if let DashBoundary::Literal(index) = boundary {
        args.remove(index);
    }
    Some(boundary.protected_from())
}

/// Describe the direct wrapper's forwarded passthrough, for reporting and for
/// resume assembly.
///
/// `args` is the passthrough after wrapper-flag and prompt extraction;
/// `dash_boundary` is [`ExtractedWrapperFlags::dash_boundary`] already
/// shifted for any token the prompt extraction removed before it. No
/// composition ownership rule runs here, and the child argv is not built
/// from the result.
pub(crate) fn passthrough_provider_tail(
    args: &[String],
    dash_boundary: Option<usize>,
) -> claudine::composition::ProviderTail {
    match dash_boundary {
        Some(at) => {
            let at = at.min(args.len());
            claudine::composition::ProviderTail::new(args[..at].to_vec(), Some(args[at..].to_vec()))
        }
        None => claudine::composition::ProviderTail::new(args.to_vec(), None),
    }
}

#[cfg(test)]
mod tests;
