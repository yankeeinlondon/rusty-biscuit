use claudine::provider::Provider;
use color_eyre::eyre::Result;

use super::profile::WrapperProfile;

/// What a provider's resume command needs again from the options Claudine
/// injected into the fresh launch.
///
/// Profile-owned and static: each [`WrapperProfile::resume_settings`] lists
/// every option its producers inject (entrypoint, permission, write grant,
/// model, system prompt, sandbox, MCP, and output stages), so the fresh argv
/// can be read back as whole option/value groups. A value that looks like a
/// flag, such as a model name or instruction text, is therefore never read as
/// an option. An injected flag the list omits is read as a switch.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ResumeSettings {
    pub(crate) options: &'static [ResumeOption],
    /// How the provider records its system prompt with the session, when it
    /// does so conditionally. Only consulted for [`Replay::UnlessRecorded`].
    pub(crate) prompt_record: Option<PromptRecord>,
}

impl ResumeSettings {
    /// No injected option is replayed.
    #[cfg(test)]
    pub(crate) const NONE: Self = Self {
        options: &[],
        prompt_record: None,
    };
}

/// One option a wrapper producer injects into the fresh launch.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ResumeOption {
    pub(crate) flag: &'static str,
    pub(crate) arity: Arity,
    pub(crate) replay: Replay,
}

impl ResumeOption {
    pub(crate) const fn switch(flag: &'static str, replay: Replay) -> Self {
        Self {
            flag,
            arity: Arity::Switch,
            replay,
        }
    }

    pub(crate) const fn value(flag: &'static str, replay: Replay) -> Self {
        Self {
            flag,
            arity: Arity::Value,
            replay,
        }
    }
}

/// How many argv items one injected option spans when it is not written as
/// `--flag=value`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Arity {
    Switch,
    Value,
}

/// What the resume command does with one injected option group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Replay {
    /// The session keeps the setting, or the provider's resume delivery
    /// supplies it some other way; the group is not repeated.
    Retained,
    /// Repeated after the forwarded tail.
    AfterTail,
    /// Repeated inside the resume entrypoint, immediately before the first
    /// argument equal to this token (Codex reads `--sandbox` and `--add-dir`
    /// only ahead of its `resume` subcommand).
    BeforeToken(&'static str),
    /// Repeated after the tail unless the session recorded its system prompt;
    /// see [`PromptRecord`].
    UnlessRecorded,
    /// The resume command cannot carry it. The resume is refused before spawn
    /// with this stable setting name.
    Unsupported(&'static str),
}

/// A provider that records the system prompt with the session by default and
/// lets the caller turn that off.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PromptRecord {
    /// The option whose `on`/`off` value decides it explicitly.
    pub(crate) flag: &'static str,
    /// A switch that turns the default off when the option is absent.
    pub(crate) default_off_with: &'static str,
}

impl PromptRecord {
    /// Whether the session recorded its system prompt, judged from the
    /// caller's forwarded tail (the only place either option can come from).
    fn recorded(&self, tail: &[String]) -> bool {
        match option_value(tail, self.flag) {
            Some("off") => false,
            Some("on") => true,
            _ => !tail.iter().any(|arg| arg == self.default_off_with),
        }
    }
}

/// A resume whose provider would lose a setting the fresh launch delivered.
///
/// Carries only stable setting names, never their values or artifact paths.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{provider} cannot resume with these launch settings: {}", settings.join(", "))]
pub(crate) struct UnsupportedResumeSettings {
    pub(crate) provider: Provider,
    /// Sorted and unique; nonempty.
    pub(crate) settings: Vec<String>,
}

pub(crate) fn normalize_resume_args(
    profile: &dyn WrapperProfile,
    mut args: Vec<String>,
) -> Vec<String> {
    if args.first().is_some_and(|arg| arg == profile.binary()) {
        args.remove(0);
    }
    args
}

/// Assemble a resume launch's argv: the resume entrypoint's own arguments,
/// then the forwarded provider tail exactly once, then the option groups
/// Claudine injected into the fresh launch that the profile's
/// [`ResumeSettings`] replays.
///
/// `base_args` is the fresh launch's argv, which already contains
/// `provider_tail`. Only Claudine's injections are read for replay, so a
/// user-supplied flag in the tail is neither dropped nor doubled. The tail
/// keeps its authored order and repetitions, and is not filtered per
/// entrypoint: a resume entrypoint that rejects it fails natively. An injected
/// group is suppressed only when the entrypoint itself supplies that option.
///
/// ## Errors
///
/// [`UnsupportedResumeSettings`] naming every injected setting the profile
/// marks [`Replay::Unsupported`].
pub(crate) fn assemble_resume_args(
    profile: &dyn WrapperProfile,
    mut entrypoint_args: Vec<String>,
    base_args: &[String],
    provider_tail: &[String],
) -> Result<Vec<String>, UnsupportedResumeSettings> {
    let settings = profile.resume_settings();
    let injected = without_provider_tail(base_args, provider_tail);
    let prompt_recorded = settings
        .prompt_record
        .is_some_and(|record| record.recorded(provider_tail));

    // Suppression reads the entrypoint as the profile built it, before any
    // placed group, so repeated grants all survive.
    let native_entrypoint = entrypoint_args.clone();
    let mut unsupported: Vec<String> = Vec::new();
    let mut after_tail: Vec<String> = Vec::new();
    for (option, group) in option_groups(&settings, &injected) {
        let Some(option) = option else { continue };
        if carries_option(&native_entrypoint, option.flag) {
            continue;
        }
        match option.replay {
            Replay::Retained => {}
            Replay::UnlessRecorded if prompt_recorded => {}
            Replay::AfterTail | Replay::UnlessRecorded => after_tail.extend_from_slice(group),
            Replay::BeforeToken(token) => {
                // Each group lands immediately before the token, so groups
                // keep their injection order ahead of it.
                let at = entrypoint_args
                    .iter()
                    .position(|arg| arg == token)
                    .unwrap_or(entrypoint_args.len());
                entrypoint_args.splice(at..at, group.iter().cloned());
            }
            Replay::Unsupported(setting) => unsupported.push(setting.to_string()),
        }
    }
    if !unsupported.is_empty() {
        unsupported.sort();
        unsupported.dedup();
        return Err(UnsupportedResumeSettings {
            provider: profile.provider(),
            settings: unsupported,
        });
    }
    let mut args = entrypoint_args;
    args.extend(provider_tail.iter().cloned());
    args.extend(after_tail);
    Ok(args)
}

/// `base_args` with the forwarded tail's one contiguous run removed.
///
/// Every launch plan seeds its argv with the tail, and later stages only
/// insert the entrypoint subcommand at index zero or append, so the tail
/// starts at index zero when the caller supplied the entrypoint and at index
/// one when a stage inserted it. Anywhere else that invariant broke (legacy
/// recorded input); the base argv is returned whole so no Claudine injection
/// is lost.
fn without_provider_tail(base_args: &[String], provider_tail: &[String]) -> Vec<String> {
    if provider_tail.is_empty() {
        return base_args.to_vec();
    }
    let at = |start: usize| base_args.get(start..start + provider_tail.len()) == Some(provider_tail);
    let start = if at(0) {
        Some(0)
    } else if base_args.first().is_some_and(|first| !first.starts_with('-')) && at(1) {
        Some(1)
    } else {
        None
    };
    match start {
        Some(start) => base_args[..start]
            .iter()
            .chain(&base_args[start + provider_tail.len()..])
            .cloned()
            .collect(),
        None => {
            tracing::warn!(
                tail_len = provider_tail.len(),
                "provider tail not found after the entrypoint in the launch argv; resume reads the whole argv"
            );
            base_args.to_vec()
        }
    }
}

/// `injected` split into whole option groups, each with the profile option it
/// spells. Positional arguments (an injected entrypoint subcommand) and flags
/// the profile does not list come back with `None`.
fn option_groups<'a>(
    settings: &ResumeSettings,
    injected: &'a [String],
) -> Vec<(Option<&'static ResumeOption>, &'a [String])> {
    let lookup = |flag: &str| settings.options.iter().find(|option| option.flag == flag);
    let mut groups = Vec::new();
    let mut index = 0;
    while index < injected.len() {
        let token = injected[index].as_str();
        let (option, span) = match token.split_once('=') {
            Some((flag, _)) if flag.starts_with('-') && lookup(flag).is_some() => (lookup(flag), 1),
            _ => match lookup(token) {
                Some(option) if option.arity == Arity::Value => {
                    (Some(option), 2.min(injected.len() - index))
                }
                option => (option, 1),
            },
        };
        groups.push((option, &injected[index..index + span]));
        index += span;
    }
    groups
}

/// Whether `args` already supply `flag`, as `flag` or `flag=value`.
fn carries_option(args: &[String], flag: &str) -> bool {
    args.iter().any(|arg| {
        arg == flag
            || arg
                .strip_prefix(flag)
                .is_some_and(|rest| rest.starts_with('='))
    })
}

/// The value of the last `option` in `args`, in either spelling.
fn option_value<'a>(args: &'a [String], option: &str) -> Option<&'a str> {
    let mut found = None;
    for (index, arg) in args.iter().enumerate() {
        if arg == option {
            found = args.get(index + 1).map(String::as_str);
        } else if let Some(value) = arg.strip_prefix(option).and_then(|rest| rest.strip_prefix('=')) {
            found = Some(value);
        }
    }
    found
}

/// Validates that a lifecycle `Resume` control can proceed for the given
/// provider and session.
///
/// This is the CLI-side resume gate that replaced the removed handler DSL's
/// resume validation; it returns an eyre error instead of a typed harness error.
pub(crate) fn check_resume_support(
    provider_name: &str,
    supports_resume: bool,
    session_id: Option<&str>,
) -> Result<()> {
    if !supports_resume {
        return Err(color_eyre::eyre::eyre!(
            "provider \"{provider_name}\" does not support session resume"
        ));
    }
    if session_id.is_none() {
        return Err(color_eyre::eyre::eyre!(
            "cannot resume: no session ID available from previous attempt"
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
