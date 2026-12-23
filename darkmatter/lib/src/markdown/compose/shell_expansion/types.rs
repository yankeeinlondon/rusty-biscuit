//! Type definitions for shell expansion.

use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use super::executor::ShellOutcome;
use super::syntax::{ShellSyntax, ShellSyntaxRule};
use thiserror::Error;

use crate::markdown::Markdown;
use crate::markdown::compose::ComposeSource;
use crate::markdown::toc::MarkdownTocNode;
use crate::markdown::types::MarkdownResult;

/// Where a shell command originates in a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellCommandOrigin {
    /// Body `::shell` directive at the given 1-indexed line.
    Body { line: usize },
    /// Frontmatter property with a `$(...)` shell expression, or a command
    /// written in a property's text that a host composes as a body (Claudine's
    /// inline `prompt`).
    ///
    /// `line` is the 1-indexed file line of the frontmatter key when it can be
    /// resolved from the source context; it is `None` when the source context
    /// does not include frontmatter (e.g. in-memory or body-only contexts), or
    /// when no line of the property's text is proven to be the command's.
    Frontmatter { key: String, line: Option<usize> },
    /// Command inside a `::shell-block` / `::end-block` region.
    ///
    /// `start_line` is the 1-indexed line of the `::shell-block` opener.
    /// `command_line` is the 1-indexed line of the specific command within
    /// the block that would execute.
    ShellBlock {
        start_line: usize,
        command_line: usize,
    },
    /// A [`Body`](Self::Body) or [`ShellBlock`](Self::ShellBlock) origin
    /// (`site`) whose lines composition proved are the file lines the command
    /// was written on: `at` is the directive (or block command) in the
    /// error's loaded file. Composition places a body command's failure, and
    /// pre-flight discovery the commands it reports, this way; nothing compares
    /// origins, so placing never changes what is approved.
    /// Both fields are boxed to keep `ShellExpansionError` under the
    /// `result_large_err` threshold.
    Authored {
        site: Box<ShellCommandOrigin>,
        at: Box<crate::markdown::types::AuthoredSpan>,
    },
}

impl fmt::Display for ShellCommandOrigin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Body { line } => write!(f, "line {line}"),
            Self::Frontmatter { key, .. } => write!(f, "frontmatter.{key}"),
            Self::ShellBlock {
                start_line,
                command_line,
            } => write!(
                f,
                "shell block starting at line {start_line}, command at line {command_line}"
            ),
            Self::Authored { site, .. } => site.fmt(f),
        }
    }
}

impl ShellCommandOrigin {
    /// Returns the line number if this is a body or shell-block origin,
    /// or 0 for frontmatter.
    pub fn line_number(&self) -> usize {
        match self {
            Self::Body { line } => *line,
            Self::Frontmatter { line, .. } => line.unwrap_or(0),
            Self::ShellBlock { command_line, .. } => *command_line,
            Self::Authored { site, .. } => site.line_number(),
        }
    }

    /// `body` followed by the source lines around this origin; `body` alone
    /// without a line, which a frontmatter value a supplier wrote never has
    /// (the document's line for its key holds the value it displaced).
    fn excerpted(
        &self,
        ctx: &SourceContext,
        mut body: Vec<biscuit_terminal::components::prose::Prose>,
    ) -> Vec<biscuit_terminal::components::prose::Prose> {
        let line = self.line_number();
        if line > 0 {
            body.push(ctx.excerpt_prose(line, 1, "md"));
        }
        body
    }

    /// Whether the command was written in the body (a `::shell` line or a
    /// shell-block command), placed or not.
    pub fn is_body(&self) -> bool {
        !matches!(self, Self::Frontmatter { .. })
    }

    /// A [`Body`](Self::Body) origin at its authored `site`, and any other
    /// origin or an unproven site unchanged (see [`Self::Authored`]).
    pub(crate) fn placed(self, site: &crate::markdown::compose::site_scope::DirectiveSite) -> Self {
        match (self, site) {
            (Self::Body { .. }, crate::markdown::compose::site_scope::DirectiveSite::Authored(_, at)) => {
                Self::Authored { site: Box::new(Self::Body { line: at.line() }), at: Box::new(at.clone()) }
            }
            (origin, _) => origin,
        }
    }

    /// A [`ShellBlock`](Self::ShellBlock) origin at its authored block
    /// `opener` and `command` line, when both are proven; any other origin
    /// unchanged.
    pub(crate) fn placed_in_block(
        self,
        opener: &crate::markdown::compose::site_scope::DirectiveSite,
        command: &crate::markdown::compose::site_scope::DirectiveSite,
    ) -> Self {
        use crate::markdown::compose::site_scope::DirectiveSite;
        match (self, opener, command) {
            (Self::ShellBlock { .. }, DirectiveSite::Authored(_, block), DirectiveSite::Authored(_, at)) => Self::Authored {
                site: Box::new(Self::ShellBlock { start_line: block.line(), command_line: at.line() }),
                at: Box::new(at.clone()),
            },
            (origin, ..) => origin,
        }
    }
}

/// Resolves the 1-indexed file line for a frontmatter key from the source
/// context, or `None` when the context carries no frontmatter range or the key
/// cannot be located.
///
/// Handles simple top-level keys plus single- and double-quoted key forms.
pub(crate) fn frontmatter_key_line(ctx: &SourceContext, key: &str) -> Option<usize> {
    let range = ctx.frontmatter.as_ref()?;
    let fm_text = &ctx.content[range.clone()];
    let prefix_lines = ctx.content[..range.start].lines().count();

    for (idx, line) in fm_text.lines().enumerate() {
        // Unindented only: an indented match is a nested key or block-scalar
        // text of the same name, never this top-level key.
        if line.starts_with(&format!("{key}:"))
            || line.starts_with(&format!("'{key}':"))
            || line.starts_with(&format!("\"{key}\":"))
        {
            return Some(prefix_lines + idx + 1);
        }
    }

    None
}

/// [`frontmatter_key_line`] for a finding about `markdown`'s effective value
/// of `key`: `None` also when a supplier won the key or a value below it
/// ([`Markdown::holds_supplied_value`](crate::markdown::Markdown)), because
/// the document's lines then do not hold what the finding read.
pub(crate) fn authored_key_line(markdown: &crate::markdown::Markdown, ctx: &SourceContext, key: &str) -> Option<usize> {
    if markdown.holds_supplied_value(key) {
        return None;
    }
    frontmatter_key_line(ctx, key)
}

/// Parsed `::shell` directive with raw command, executable, args, span, and origin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellDirective {
    pub raw_command: String,
    pub executable: String,
    pub args: Vec<String>,
    pub span: std::ops::Range<usize>,
    /// Leading whitespace of the directive's source line, captured verbatim so
    /// multi-line output can be re-indented to stay nested under its container.
    /// Empty for frontmatter, synthetic, or column-1 directives.
    pub indent: String,
    pub origin: ShellCommandOrigin,
    pub error_handling: ErrorHandling,
    /// Per-command timeout override. When Some, takes precedence over the global timeout.
    pub timeout_override: Option<std::time::Duration>,
    /// When `true`, this directive bypasses the per-compose command cache: it
    /// neither reads a memoized result nor stores its own, executing fresh at
    /// every occurrence. Set by `--no-cache` (body), `::no-cache` (frontmatter),
    /// or `no_cache=true` (shell block).
    pub no_cache: bool,
    /// Parsed pipeline (supports chaining with && and ||).
    pub pipeline: Option<ShellPipeline>,
    /// Source context used for diagnostic rendering when execution fails.
    pub ctx: SourceContext,
}

impl ShellDirective {
    /// Returns the first executable in the directive (for backward compatibility).
    pub fn first_executable(&self) -> &str {
        if let Some(ref pipeline) = self.pipeline {
            &pipeline.actions[0].command.executable
        } else {
            &self.executable
        }
    }

    pub fn first_args(&self) -> &[String] {
        if let Some(ref pipeline) = self.pipeline {
            &pipeline.actions[0].command.args
        } else {
            &self.args
        }
    }

    /// Returns true if this directive contains a chain (multiple actions).
    pub fn is_chain(&self) -> bool {
        self.pipeline.as_ref().is_some_and(|p| p.actions.len() > 1)
    }
}

/// A parsed pipeline of commands connected by chain operators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellPipeline {
    /// Ordered list of actions with their preceding operators.
    /// The first action always has `ChainOperator::None`.
    pub actions: Vec<PipelineAction>,
}

impl ShellPipeline {
    /// Creates a simple single-command pipeline.
    pub fn single(executable: String, args: Vec<String>) -> Self {
        Self {
            actions: vec![PipelineAction {
                operator: ChainOperator::None,
                command: CommandAction {
                    executable,
                    args,
                    redirection: RedirectionConfig::default(),
                },
            }],
        }
    }

    /// Returns all executables in the pipeline.
    pub fn executables(&self) -> Vec<&str> {
        self.actions
            .iter()
            .map(|a| a.command.executable.as_str())
            .collect()
    }

    /// Returns a display string for the whole pipeline including chain
    /// operators and redirection tokens.
    pub fn display_string(&self) -> String {
        let mut parts = Vec::new();
        for action in &self.actions {
            let op_str = match action.operator {
                ChainOperator::None => "",
                ChainOperator::And => " && ",
                ChainOperator::Or => " || ",
            };
            let mut cmd = action.command.executable.clone();
            for arg in &action.command.args {
                if arg.contains(' ') || arg.contains('"') || arg.contains('\'') {
                    cmd.push_str(&format!(" \"{}\"", arg.replace('"', "\\\"")));
                } else {
                    cmd.push_str(&format!(" {arg}"));
                }
            }
            cmd.push_str(&render_redirection(&action.command.redirection));
            parts.push(format!("{op_str}{cmd}"));
        }
        parts.join("")
    }
}

/// A single action in a pipeline, with its chain operator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PipelineAction {
    /// The chain operator preceding this action (None for the first).
    pub operator: ChainOperator,
    /// The command to execute.
    pub command: CommandAction,
}

/// Chain operator connecting pipeline actions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChainOperator {
    /// First command in the pipeline (no preceding operator).
    None,
    /// `&&` — execute next only if previous succeeded.
    And,
    /// `||` — execute next only if previous failed.
    Or,
}

/// A single command with its redirection configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandAction {
    pub executable: String,
    pub args: Vec<String>,
    pub redirection: RedirectionConfig,
}

/// Configures stdout/stderr redirection for a command action.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RedirectionConfig {
    pub stdout: StdoutTarget,
    pub stderr: StderrTarget,
}

/// Where stdout should be directed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StdoutTarget {
    /// Capture stdout normally (default).
    #[default]
    Capture,
    /// Discard stdout (`> /dev/null`).
    Null,
    /// Route stdout to the original stderr destination (`>&2`), even if stderr is later redirected.
    ToStderr,
}

/// Renders a [`RedirectionConfig`] as the trailing redirection tokens that
/// would appear after a command (with a leading space when non-empty).
pub(crate) fn render_redirection(redir: &RedirectionConfig) -> String {
    // A duplicated destination survives a later null redirect; render that dup first.
    if redir.stdout == StdoutTarget::Null && redir.stderr == StderrTarget::ToStdout {
        return " 2>&1 > /dev/null".to_string();
    }
    if redir.stdout == StdoutTarget::ToStderr && redir.stderr == StderrTarget::Null {
        return " >&2 2> /dev/null".to_string();
    }
    let mut out = String::new();
    match redir.stdout {
        StdoutTarget::Capture => {}
        StdoutTarget::Null => out.push_str(" > /dev/null"),
        StdoutTarget::ToStderr => out.push_str(" >&2"),
    }
    match redir.stderr {
        StderrTarget::Capture => {}
        StderrTarget::Null => out.push_str(" 2> /dev/null"),
        StderrTarget::ToStdout => out.push_str(" 2>&1"),
    }
    out
}

/// Where stderr should be directed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StderrTarget {
    /// Capture stderr normally (default).
    #[default]
    Capture,
    /// Discard stderr (`2> /dev/null`).
    Null,
    /// Route stderr to the original stdout destination (`2>&1`), even if stdout is later redirected.
    ToStdout,
}

/// A shell command discovered during document graph analysis.
///
/// Returned by [`collect_shell_commands`] for pre-flight approval.
/// Contains enough information for the caller to check policy and
/// prompt the user without needing to understand the document graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellCommandEntry {
    /// The raw command as written in the directive (e.g., "sniff repo packages").
    pub raw_command: String,
    /// The resolved executable name (e.g., "sniff").
    pub executable: String,
    /// The argument list (e.g., ["repo", "packages"]).
    pub args: Vec<String>,
    /// Normalized form for rule matching (e.g., "sniff repo packages").
    pub normalized: String,
    /// Source file where this directive was found.
    pub source_file: PathBuf,
    /// Where this command originates (body line or frontmatter key).
    pub origin: ShellCommandOrigin,
    /// `source_file`'s context, held when `origin` is
    /// [`ShellCommandOrigin::Authored`] or a frontmatter key: a refusal of the
    /// command is reported in the file that wrote it, which for a transcluded
    /// child is not the document discovery started from.
    pub context: Option<Box<SourceContext>>,
}

/// Error handling options parsed from `::shell` directive flags.
///
/// These options control how non-zero exit codes are handled, allowing
/// directives to gracefully handle expected failures instead of aborting
/// the pipeline.
///
/// ## Examples
///
/// ```
/// use darkmatter::markdown::compose::shell_expansion::types::{ErrorHandling, ErrorHandlingOutcome};
///
/// let handling = ErrorHandling {
///     when_error: Some("fallback text".to_string()),
///     ..Default::default()
/// };
/// let outcome = handling.resolve(1, "");
/// assert!(matches!(outcome, ErrorHandlingOutcome::Replace(ref s) if s == "fallback text"));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ErrorHandling {
    /// Catch-all: replace any non-zero exit with this text.
    pub when_error: Option<String>,
    /// Replace specific exit codes with text.
    pub when_exit_code: Vec<(i32, String)>,
    /// Replace all exit codes except the specified one with text.
    pub except_exit_code: Vec<(i32, String)>,
    /// If stderr contains `find`, replace with `replace_with`.
    pub stderr_contains: Vec<(String, String)>,
    /// If stderr lacks `find`, replace with `replace_with`.
    pub stderr_lacks: Vec<(String, String)>,
    /// Enrich error message for any failure.
    pub enrich_error: Option<String>,
    /// Enrich error message for specific exit code.
    pub enrich_error_on: Vec<(i32, String)>,
}

/// Outcome of applying error handling rules to a failed command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorHandlingOutcome {
    /// Replace the directive with this text (error suppressed).
    Replace(String),
    /// Propagate the error but add this enrichment context.
    Enrich(String),
    /// Propagate the error as-is.
    Propagate,
}

impl ErrorHandling {
    /// Returns `true` if no error handling options are configured.
    pub fn is_empty(&self) -> bool {
        self.when_error.is_none()
            && self.when_exit_code.is_empty()
            && self.except_exit_code.is_empty()
            && self.stderr_contains.is_empty()
            && self.stderr_lacks.is_empty()
            && self.enrich_error.is_none()
            && self.enrich_error_on.is_empty()
    }

    /// Resolves error handling for a failed command.
    ///
    /// Checks rules in priority order:
    /// 1. `--when-exit-code` (specific code match)
    /// 2. `--except-exit-code` (all codes except one)
    /// 3. `--stderr-contains` (stderr content match)
    /// 4. `--stderr-lacks` (stderr content absence)
    /// 5. `--when-error` (catch-all replacement)
    /// 6. `--enrich-error-on` (specific code enrichment)
    /// 7. `--enrich-error` (catch-all enrichment)
    pub fn resolve(&self, code: i32, stderr: &str) -> ErrorHandlingOutcome {
        // 1. Specific exit code handlers
        for (target_code, replacement) in &self.when_exit_code {
            if code == *target_code {
                return ErrorHandlingOutcome::Replace(replacement.clone());
            }
        }

        // 2. Except-exit-code handlers
        for (except_code, replacement) in &self.except_exit_code {
            if code != *except_code {
                return ErrorHandlingOutcome::Replace(replacement.clone());
            }
        }

        // 3. Stderr-contains handlers
        for (find, replacement) in &self.stderr_contains {
            if stderr.contains(find.as_str()) {
                return ErrorHandlingOutcome::Replace(replacement.clone());
            }
        }

        // 4. Stderr-lacks handlers
        for (find, replacement) in &self.stderr_lacks {
            if !stderr.contains(find.as_str()) {
                return ErrorHandlingOutcome::Replace(replacement.clone());
            }
        }

        // 5. Catch-all replacement
        if let Some(ref replacement) = self.when_error {
            return ErrorHandlingOutcome::Replace(replacement.clone());
        }

        // 6. Specific code enrichment
        for (target_code, enrichment) in &self.enrich_error_on {
            if code == *target_code {
                return ErrorHandlingOutcome::Enrich(enrichment.clone());
            }
        }

        // 7. Catch-all enrichment
        if let Some(ref enrichment) = self.enrich_error {
            return ErrorHandlingOutcome::Enrich(enrichment.clone());
        }

        ErrorHandlingOutcome::Propagate
    }
}

/// What happens when a shell command exceeds its timeout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShellTimeoutBehavior {
    /// Compose aborts with a shell-expansion error (default).
    #[default]
    Error,
    /// The shell result is replaced with an empty string and a warning is emitted.
    EmptyString,
}

/// The complete environment a request's shell children start from.
///
/// Without one, a child inherits the composing process's environment. A host
/// that composes several documents in one process, each under its own
/// captured environment, supplies the document's here
/// ([`ComposeOptions::with_shell_child_environment`](crate::markdown::compose::ComposeOptions::with_shell_child_environment)).
/// It replaces the inherited environment rather than overlaying it, values
/// are kept as raw OS strings, and the executable is looked up on its `PATH`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellChildEnvironment {
    vars: Arc<[(std::ffi::OsString, std::ffi::OsString)]>,
}

impl ShellChildEnvironment {
    /// A child environment holding exactly `vars`.
    pub fn new<I, K, V>(vars: I) -> Self
    where
        I: IntoIterator<Item = (K, V)>,
        K: Into<std::ffi::OsString>,
        V: Into<std::ffi::OsString>,
    {
        Self {
            vars: vars
                .into_iter()
                .map(|(key, value)| (key.into(), value.into()))
                .collect(),
        }
    }

    /// Every variable, in the order supplied.
    pub fn iter(&self) -> impl Iterator<Item = (&std::ffi::OsStr, &std::ffi::OsStr)> + '_ {
        self.vars.iter().map(|(key, value)| (key.as_os_str(), value.as_os_str()))
    }

    /// The `PATH` an executable is looked up on (case-insensitive on Windows).
    pub(crate) fn path(&self) -> Option<&std::ffi::OsStr> {
        self.iter()
            .find(|(key, _)| {
                if cfg!(windows) {
                    key.eq_ignore_ascii_case("PATH")
                } else {
                    *key == "PATH"
                }
            })
            .map(|(_, value)| value)
    }
}

/// Options for shell expansion behavior.
pub struct ShellExpansionOptions {
    pub timeout: std::time::Duration,
    pub timeout_behavior: ShellTimeoutBehavior,
    pub working_directory: Option<PathBuf>,
    pub approval_handler: Option<Arc<dyn ShellApprovalHandler>>,
    /// Whether to strip ANSI escape codes and set `NO_COLOR=1`.
    pub strip_ansi: bool,
}

impl Clone for ShellExpansionOptions {
    fn clone(&self) -> Self {
        Self {
            timeout: self.timeout,
            timeout_behavior: self.timeout_behavior,
            working_directory: self.working_directory.clone(),
            approval_handler: self.approval_handler.clone(),
            strip_ansi: self.strip_ansi,
        }
    }
}

impl fmt::Debug for ShellExpansionOptions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ShellExpansionOptions")
            .field("timeout", &self.timeout)
            .field("timeout_behavior", &self.timeout_behavior)
            .field("working_directory", &self.working_directory)
            .field(
                "approval_handler",
                if self.approval_handler.is_some() {
                    &"Some(..)"
                } else {
                    &"None"
                },
            )
            .field("strip_ansi", &self.strip_ansi)
            .finish()
    }
}

impl Default for ShellExpansionOptions {
    fn default() -> Self {
        Self {
            timeout: std::time::Duration::from_secs(10),
            timeout_behavior: ShellTimeoutBehavior::Error,
            working_directory: None,
            approval_handler: None,
            strip_ansi: true,
        }
    }
}

/// Trait for approval callbacks. The library never prompts directly.
pub trait ShellApprovalHandler: Send + Sync {
    fn approve(
        &self,
        request: ShellApprovalRequest,
    ) -> Result<ShellApprovalDecision, ShellExpansionError>;

    /// Asks about reads schema slots need, in the same pre-flight batch as
    /// the shell commands (slot requests come first), or about one read a
    /// slot computed during evaluation. One decision per request, in order;
    /// a decision that is not one of its request's
    /// [`choices`](crate::markdown::schemas::slots::grants::SlotGrantRequest::choices)
    /// counts as unanswered.
    ///
    /// The default answers nothing, so a handler that does not prompt for
    /// slot reads leaves each one `dm.schema.slot_approval_required`.
    ///
    /// ## Errors
    ///
    /// The prompt's I/O failure.
    fn approve_slot_reads(
        &self,
        requests: &[crate::markdown::schemas::slots::grants::SlotGrantRequest],
    ) -> Result<Vec<crate::markdown::schemas::slots::grants::SlotGrantDecision>, ShellExpansionError> {
        Ok(vec![crate::markdown::schemas::slots::grants::SlotGrantDecision::Unanswered; requests.len()])
    }
}

/// Information provided to the approval handler.
#[derive(Debug, Clone)]
pub struct ShellApprovalRequest {
    pub source: ComposeSource,
    pub origin: ShellCommandOrigin,
    pub raw_command: String,
    pub executable: String,
    pub args: Vec<String>,
    pub normalized_exact: String,
    /// The user configuration file an "always allow" choice saves its rule
    /// to (`~/.darkmatter.yaml`, or the file its `permissions` reference
    /// names); `None` when the request has no home, so nothing can be saved.
    pub save_target: Option<PathBuf>,
    /// The `!` entry that removed this command's pre-approval, when an
    /// exclusion (rather than a missing allow) is why it is asked about.
    pub exclusion: Option<crate::config::permissions::PolicyExclusion>,
    /// If the command was resolved from a shell alias, the original alias name.
    pub alias_name: Option<String>,
    /// When the request covers a chained command (e.g. `a && b`), this lists
    /// the unique executables in the chain in the order they first appear.
    /// For non-chained requests this is empty; the CLI prompt should fall
    /// back to `executable` in that case.
    pub chain_executables: Vec<String>,
    /// The choices this request may offer. A handler must not return a
    /// decision for a choice that is not offered.
    pub offered: super::template::OfferedChoices,
    /// The authored template, when the command has one with a placeholder.
    pub template: Option<super::template::TemplateApprovalView>,
}

/// Possible decisions from approval handler.
///
/// The three `…Persist` choices save their rule to the user's
/// `permissions.shell-commands` and approve the command for the rest of the
/// run either way; a rule that cannot be saved is reported as
/// `dm.config.not_saved`. There is no permanent deny: [`Self::Deny`] refuses
/// for this run only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellApprovalDecision {
    /// Save `exact <command>` for every segment.
    AllowExactPersist,
    /// Save `prefix <program>` for every program of the chain.
    AllowCommandPersist,
    /// Persist the request's template shape (`template <shape>`) and run the
    /// command in template mode. Valid only when the request offered the
    /// shape choice.
    AllowTemplatePersist,
    /// This session only. For a template request it approves the shape, not
    /// the bytes of this run.
    AllowOnce,
    /// Refuse the command for this run.
    Deny,
}

use biscuit_terminal::errors::SourceContext;
use super::template::ApprovalKey;

/// The operation and resource involved in policy or approval I/O.
#[derive(Debug, Clone)]
pub enum PolicyIoTarget {
    /// A policy file the handler reads.
    ReadFile(PathBuf),
    /// A policy file the handler writes.
    WriteFile(PathBuf),
    /// The stream supplying approval answers.
    ApprovalInput,
    /// The stream receiving approval prompts.
    ApprovalOutput,
}

impl PolicyIoTarget {
    pub(crate) fn operation(&self) -> &'static str {
        match self {
            Self::ReadFile(_) | Self::ApprovalInput => "read",
            Self::WriteFile(_) | Self::ApprovalOutput => "write",
        }
    }

    pub(crate) fn file(&self) -> Option<&Path> {
        match self {
            Self::ReadFile(path) | Self::WriteFile(path) => Some(path),
            Self::ApprovalInput | Self::ApprovalOutput => None,
        }
    }

    pub(crate) fn stream(&self) -> Option<&'static str> {
        match self {
            Self::ApprovalInput => Some("stdin"),
            Self::ApprovalOutput => Some("stderr"),
            Self::ReadFile(_) | Self::WriteFile(_) => None,
        }
    }
}

impl std::fmt::Display for PolicyIoTarget {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(path) = self.file() {
            write!(formatter, "{}", path.display())
        } else {
            formatter.write_str(self.stream().expect("approval stream"))
        }
    }
}

#[derive(Error, Debug)]
pub enum ShellExpansionError {
    #[error("Shell directive parse error at {origin}: {message}")]
    ParseDirective {
        ctx: Box<SourceContext>,
        origin: ShellCommandOrigin,
        /// The parser's native message, for `Display`.
        message: String,
        /// The grammar rule broken, which an event sends in place of
        /// `message`.
        syntax: ShellSyntax,
    },

    /// A frontmatter `$()` ternary's condition or branch expression failed to
    /// interpolate or evaluate. The typed cause is kept so a caller can tell a
    /// missing runtime context capture from an authoring mistake.
    #[error("Shell directive expression error at {origin}: {message}")]
    ExpressionEvaluation {
        ctx: Box<SourceContext>,
        origin: ShellCommandOrigin,
        message: String,
        #[source]
        cause: Box<crate::markdown::compose::expression::ExpressionError>,
    },

    #[error("Command not found: '{command}' at {origin}")]
    CommandNotFound {
        ctx: Box<SourceContext>,
        command: String,
        origin: ShellCommandOrigin,
    },

    /// The built-in blacklist refused the command. Nothing configures,
    /// extends, or overrides that list.
    #[error("Blacklisted command '{command}' at {origin}: {reason}")]
    Blacklisted {
        ctx: Box<SourceContext>,
        command: String,
        reason: String,
        origin: ShellCommandOrigin,
    },

    #[error("Approval required for '{command}' at {origin}")]
    ApprovalRequired {
        ctx: Box<SourceContext>,
        command: String,
        /// The user configuration file a `permissions.shell-commands` rule
        /// approving the command goes in; `None` without a home. Boxed to
        /// keep `ShellExpansionError` under the `result_large_err` threshold.
        save_target: Option<Box<PathBuf>>,
        /// The `!` entry that removed the command's pre-approval; no allow
        /// rule approves it while that entry matches. Boxed for size.
        exclusion: Option<Box<crate::config::permissions::PolicyExclusion>>,
        origin: ShellCommandOrigin,
        /// The `shell-commands` rules that would approve this command, from
        /// the choices its approval prompt would offer. Boxed for size.
        suggested_rules: Box<super::template::SuggestedRules>,
    },

    #[error("Command denied: '{command}' at {origin}")]
    Denied {
        ctx: Box<SourceContext>,
        command: String,
        origin: ShellCommandOrigin,
    },

    /// A dry run reached a command it never runs
    /// ([`ComposeOptions::with_dry_run`](crate::markdown::compose::ComposeOptions::with_dry_run)).
    /// Nothing was spawned and no cached outcome was read; whatever depends
    /// on the command's output is unchecked.
    #[error("Command skipped by the dry run: '{command}' at {origin}")]
    SkippedInDryRun {
        ctx: Box<SourceContext>,
        command: String,
        origin: ShellCommandOrigin,
    },

    #[error(
        "Command '{command}' at {origin} was not pre-approved{source_desc}. \
         This is a bug in the pre-flight scanner -- please report it."
    )]
    NotPreApproved {
        ctx: Box<SourceContext>,
        command: String,
        origin: ShellCommandOrigin,
        source_desc: String,
    },

    /// A shell command reads a value that is `null` (or absent). The command
    /// never runs with a missing value. `command` is the authored text; the
    /// value is never shown.
    #[error("shell command '{command}' reads '{expression}', which is missing ({origin})")]
    MissingValue {
        ctx: Box<SourceContext>,
        command: String,
        expression: String,
        origin: ShellCommandOrigin,
    },

    /// A command that can run only in template mode is not a valid template.
    /// No approval choice, prefix and once included, bypasses this.
    #[error("shell command '{command}' at {origin} must run as a template, but {reason}")]
    TemplateGrammar {
        ctx: Box<SourceContext>,
        command: String,
        reason: super::template::TemplateGrammarError,
        origin: ShellCommandOrigin,
    },

    /// A template-mode placeholder's value cannot become one argument of its
    /// declared type: it is an array or object, holds a NUL byte, or fails
    /// the declaration or one of its constraints. Nothing ran. The value is
    /// never shown; `placeholder` is the expression and `declared_type` the
    /// type it was checked against.
    #[error(
        "shell command '{command}' at {origin}: the value of '{placeholder}' {reason} \
         (declared type: {declared_type}); the command did not run"
    )]
    TemplateValueRejected {
        ctx: Box<SourceContext>,
        command: String,
        /// Boxed, with `declared_type`, to keep `ShellExpansionError` under
        /// the `result_large_err` threshold.
        placeholder: Box<str>,
        declared_type: Box<str>,
        reason: super::template::RejectReason,
        origin: ShellCommandOrigin,
    },

    /// A template-mode command's program cannot be run directly: it is not on
    /// the search path, or it would run through an interpreter that re-parses
    /// its arguments. Nothing ran, and nothing fell back to a shell.
    #[error("shell command '{command}' at {origin} cannot run as a template: {reason}")]
    TemplateTarget {
        ctx: Box<SourceContext>,
        command: String,
        /// Boxed to keep `ShellExpansionError` under the `result_large_err`
        /// threshold.
        reason: Box<super::template::TemplateTargetError>,
        origin: ShellCommandOrigin,
    },

    #[error(
        "dynamic command shape: command '{command}' at {origin} depends on frontmatter key '{key}', which is \
         resolved by frontmatter shell expansion. A condition-blind pre-flight cannot \
         approve a command whose shape is not yet known."
    )]
    DynamicCommandShape {
        ctx: Box<SourceContext>,
        command: String,
        key: String,
        origin: ShellCommandOrigin,
    },

    /// Discovery cannot evaluate `dependency` the way the compose pass will:
    /// shell probes answer `false`, `as_markdown` composes nothing, and a lazy
    /// `current` read observes nothing there. A command or nested
    /// content that depends on one could be approved in one shape and executed
    /// in another.
    #[error(
        "dynamic command shape: '{command}' at {origin} depends on {dependency}, which a \
         condition-blind pre-flight does not evaluate, so it cannot approve a command or \
         nested content whose shape is not yet known."
    )]
    UnevaluatedDependencyShape {
        ctx: Box<SourceContext>,
        command: String,
        dependency: String,
        origin: ShellCommandOrigin,
    },

    #[error("Command timed out after {timeout:?}: '{command}' at {origin}")]
    Timeout {
        ctx: Box<SourceContext>,
        command: String,
        timeout: std::time::Duration,
        origin: ShellCommandOrigin,
    },

    #[error("Command failed (exit {code}): '{command}' at {origin}")]
    ExecutionFailed {
        ctx: Box<SourceContext>,
        command: String,
        code: i32,
        stdout: String,
        stderr: String,
        origin: ShellCommandOrigin,
    },

    /// The request's `permissions` block is invalid, so no command may run:
    /// nothing is pre-approved and nothing is asked.
    #[error("shell commands cannot run: {0}")]
    Config(Box<crate::config::load::ConfigError>),

    /// Reading or writing a policy file or approval stream failed.
    #[error("could not {} {target}: {source}", .target.operation())]
    PolicyIo {
        target: PolicyIoTarget,
        #[source]
        source: std::io::Error,
    },

    /// A non-shell pre-flight failure (transform parse, ctx merge, schema
    /// validation, remote fetch, …) surfaced while the pre-flight walk built
    /// the command graph. Carries the original rich [`MarkdownError`] so the
    /// approval lifecycle's caller renders it identically to the `compose_with`
    /// path rather than flattening it into an opaque policy error.
    #[error(transparent)]
    Preflight(Box<crate::markdown::types::MarkdownError>),
}

impl ShellExpansionError {
    /// This failure of the body `::shell` line at `span` of `markdown`'s
    /// current body, placed where the line was written when `origin` proves
    /// it (see [`at_site`](Self::at_site)).
    #[must_use]
    pub(crate) fn at_authored_directive(
        self,
        markdown: &crate::markdown::Markdown,
        origin: Option<&crate::markdown::compose::body_origin::BodyOrigin>,
        span: &std::ops::Range<usize>,
    ) -> Self {
        self.at_site(&crate::markdown::compose::site_scope::DirectiveSite::of_span(markdown, origin, span))
    }

    /// A [`Body`](ShellCommandOrigin::Body) failure moved to its authored
    /// `site`: the loaded file becomes its context and its origin becomes
    /// [`Authored`](ShellCommandOrigin::Authored). The line it had counts the
    /// current body past the frontmatter, which an earlier stage may have
    /// shifted, so an unproven site keeps it and its diagnostic names only
    /// the file. Any other origin is unchanged.
    #[must_use]
    pub(crate) fn at_site(mut self, site: &crate::markdown::compose::site_scope::DirectiveSite) -> Self {
        if let crate::markdown::compose::site_scope::DirectiveSite::Authored(context, _) = site
            && let Some((ctx, origin)) = self.location_mut()
            && matches!(origin, ShellCommandOrigin::Body { .. })
        {
            *ctx = context.clone();
            *origin = std::mem::replace(origin, ShellCommandOrigin::Body { line: 0 }).placed(site);
        }
        self
    }

    /// As [`at_site`](Self::at_site), for a
    /// [`ShellBlock`](ShellCommandOrigin::ShellBlock) command: `opener` is the
    /// block's `::shell-block` line and `command` the command's first line.
    /// Placed only when both are proven.
    #[must_use]
    pub(crate) fn at_block_sites(
        mut self,
        opener: &crate::markdown::compose::site_scope::DirectiveSite,
        command: &crate::markdown::compose::site_scope::DirectiveSite,
    ) -> Self {
        use crate::markdown::compose::site_scope::DirectiveSite;
        if let (DirectiveSite::Authored(..), DirectiveSite::Authored(context, _)) = (opener, command)
            && let Some((ctx, origin)) = self.location_mut()
            && matches!(origin, ShellCommandOrigin::ShellBlock { .. })
        {
            *ctx = context.clone();
            *origin = std::mem::replace(origin, ShellCommandOrigin::Body { line: 0 }).placed_in_block(opener, command);
        }
        self
    }

    /// The authored shell command this error is about, when the variant carries
    /// one.
    ///
    /// `ParseDirective`, `ExpressionEvaluation`, `PolicyIo`, and `Preflight`
    /// describe failures that are not scoped to a single resolved command, so
    /// they return `None`.
    pub fn command(&self) -> Option<&str> {
        match self {
            Self::CommandNotFound { command, .. }
            | Self::Blacklisted { command, .. }
            | Self::ApprovalRequired { command, .. }
            | Self::Denied { command, .. }
            | Self::SkippedInDryRun { command, .. }
            | Self::NotPreApproved { command, .. }
            | Self::MissingValue { command, .. }
            | Self::TemplateGrammar { command, .. }
            | Self::TemplateValueRejected { command, .. }
            | Self::TemplateTarget { command, .. }
            | Self::DynamicCommandShape { command, .. }
            | Self::UnevaluatedDependencyShape { command, .. }
            | Self::Timeout { command, .. }
            | Self::ExecutionFailed { command, .. } => Some(command),
            Self::ParseDirective { .. }
            | Self::ExpressionEvaluation { .. }
            | Self::PolicyIo { .. }
            | Self::Config(_)
            | Self::Preflight(_) => None,
        }
    }

    /// The grammar rule a parse failure broke; another failure that reached
    /// a parse boundary reads as [`ShellSyntaxRule::Unparsed`].
    #[must_use]
    pub fn parse_syntax(&self) -> ShellSyntax {
        match self {
            Self::ParseDirective { syntax, .. } => syntax.clone(),
            _ => ShellSyntax::of(ShellSyntaxRule::Unparsed),
        }
    }

    /// The document context this error was raised against, when it has one.
    pub fn context(&self) -> Option<&SourceContext> {
        match self {
            Self::ParseDirective { ctx, .. }
            | Self::ExpressionEvaluation { ctx, .. }
            | Self::CommandNotFound { ctx, .. }
            | Self::Blacklisted { ctx, .. }
            | Self::ApprovalRequired { ctx, .. }
            | Self::Denied { ctx, .. }
            | Self::SkippedInDryRun { ctx, .. }
            | Self::NotPreApproved { ctx, .. }
            | Self::MissingValue { ctx, .. }
            | Self::TemplateGrammar { ctx, .. }
            | Self::TemplateValueRejected { ctx, .. }
            | Self::TemplateTarget { ctx, .. }
            | Self::DynamicCommandShape { ctx, .. }
            | Self::UnevaluatedDependencyShape { ctx, .. }
            | Self::Timeout { ctx, .. }
            | Self::ExecutionFailed { ctx, .. } => Some(ctx),
            Self::PolicyIo { .. } | Self::Config(_) | Self::Preflight(_) => None,
        }
    }

    /// Where in the document the failing command or directive was authored.
    ///
    /// `PolicyIo` and `Preflight` are not tied to a document location, so they
    /// return `None`.
    pub fn origin(&self) -> Option<&ShellCommandOrigin> {
        match self {
            Self::ParseDirective { origin, .. }
            | Self::ExpressionEvaluation { origin, .. }
            | Self::CommandNotFound { origin, .. }
            | Self::Blacklisted { origin, .. }
            | Self::ApprovalRequired { origin, .. }
            | Self::Denied { origin, .. }
            | Self::SkippedInDryRun { origin, .. }
            | Self::NotPreApproved { origin, .. }
            | Self::MissingValue { origin, .. }
            | Self::TemplateGrammar { origin, .. }
            | Self::TemplateValueRejected { origin, .. }
            | Self::TemplateTarget { origin, .. }
            | Self::DynamicCommandShape { origin, .. }
            | Self::UnevaluatedDependencyShape { origin, .. }
            | Self::Timeout { origin, .. }
            | Self::ExecutionFailed { origin, .. } => Some(origin),
            Self::PolicyIo { .. } | Self::Config(_) | Self::Preflight(_) => None,
        }
    }

    /// The [`context`](Self::context) and [`origin`](Self::origin) together,
    /// for a host that composed text it generated and must report the
    /// failure against the file the text was authored in.
    pub fn location_mut(&mut self) -> Option<(&mut SourceContext, &mut ShellCommandOrigin)> {
        match self {
            Self::ParseDirective { ctx, origin, .. }
            | Self::ExpressionEvaluation { ctx, origin, .. }
            | Self::CommandNotFound { ctx, origin, .. }
            | Self::Blacklisted { ctx, origin, .. }
            | Self::ApprovalRequired { ctx, origin, .. }
            | Self::Denied { ctx, origin, .. }
            | Self::SkippedInDryRun { ctx, origin, .. }
            | Self::NotPreApproved { ctx, origin, .. }
            | Self::MissingValue { ctx, origin, .. }
            | Self::TemplateGrammar { ctx, origin, .. }
            | Self::TemplateValueRejected { ctx, origin, .. }
            | Self::TemplateTarget { ctx, origin, .. }
            | Self::DynamicCommandShape { ctx, origin, .. }
            | Self::UnevaluatedDependencyShape { ctx, origin, .. }
            | Self::Timeout { ctx, origin, .. }
            | Self::ExecutionFailed { ctx, origin, .. } => Some((ctx, origin)),
            Self::PolicyIo { .. } | Self::Config(_) | Self::Preflight(_) => None,
        }
    }

    /// The one next step for this failure: what its status block shows as
    /// its hint and its record carries as `hint`.
    pub fn remedy(&self) -> crate::markdown::errors::Remedy {
        use crate::markdown::errors::{NoRemedy, Remedy};
        let text = match self {
            Self::ParseDirective { .. } => "body syntax: `::shell \"command\"`. Frontmatter syntax: `key: $(command)`",
            Self::ExpressionEvaluation { .. } => "frontmatter ternary syntax: `key: $(condition ? command : command)`",
            Self::CommandNotFound { .. } => "install the binary or update `$PATH` so it is discoverable",
            Self::Blacklisted { .. } => {
                "the built-in blacklist cannot be overridden; run the command yourself if you trust it"
            }
            Self::ApprovalRequired { exclusion: Some(_), .. } => "excluded commands ask each time: approve it when prompted",
            Self::ApprovalRequired { exclusion: None, .. } => "approve it when prompted or add a `shell-commands` rule",
            Self::Denied { .. } => "approve the command when prompted, or add a `shell-commands` rule that allows it",
            Self::SkippedInDryRun { .. } => "a dry run runs no command; run without `--dry-run` to see its output",
            // The pre-flight scan approves every command before any runs.
            Self::NotPreApproved { .. } => return Remedy::None(NoRemedy::Internal),
            Self::MissingValue { .. } => {
                "a shell command never runs with a missing value. Supply the value, or give the expression a \
                 fallback such as `{{ name || 'default' }}`"
            }
            Self::TemplateGrammar { .. } => {
                "a command that reads a value produced later in the run can be approved only as a template: keep \
                 placeholders in arguments and use only `&&`, `||`, and the curated redirections"
            }
            Self::TemplateValueRejected { .. } => {
                "each placeholder fills exactly one argument with a string, number, or boolean that its declared \
                 type accepts; the command did not run"
            }
            Self::TemplateTarget { .. } => {
                "a template command runs its program directly with one argument per placeholder: use a native \
                 executable on `PATH`, not a shell builtin, a script without `#!`, or a `.cmd`/`.bat` file"
            }
            Self::DynamicCommandShape { .. } => {
                "move the dynamic value into the frontmatter command and reference its output as content, use a \
                 stable command shape, or split into two compose runs"
            }
            Self::UnevaluatedDependencyShape { .. } => {
                "pass `as_markdown` a string literal, keep shell probes out of commands and nested content, or \
                 split into two compose runs"
            }
            Self::Timeout { .. } => "raise the timeout, or pass `--allow shell-timeout` to warn instead of fail",
            Self::ExecutionFailed { .. } => "run the command directly to reproduce the failure",
            Self::Config(_) => "fix the `permissions` block; until then no shell command runs",
            Self::PolicyIo { target, .. } => match target {
                PolicyIoTarget::ReadFile(_) => "check that the policy file can be read",
                PolicyIoTarget::WriteFile(_) => "check that the policy file can be written",
                PolicyIoTarget::ApprovalInput => "check that the approval terminal can read an answer",
                PolicyIoTarget::ApprovalOutput => "check that the approval terminal can display prompts",
            },
            Self::Preflight(inner) => return inner.remedy(),
        };
        Remedy::fix(text)
    }
}

impl biscuit_terminal::errors::BlockError for ShellExpansionError {
    fn status_block(
        &self,
        term: &biscuit_terminal::terminal::Terminal,
    ) -> biscuit_terminal::components::status_block::StatusBlock {
        let block = self.bare_block(term);
        match self {
            // A pre-flight failure's block already shows its own remedy.
            ShellExpansionError::Preflight(_) => block,
            _ => self.remedy().apply(block),
        }
    }
}

impl ShellExpansionError {
    /// The block of this failure without its remedy.
    fn bare_block(
        &self,
        term: &biscuit_terminal::terminal::Terminal,
    ) -> biscuit_terminal::components::status_block::StatusBlock {
        use biscuit_terminal::errors::BlockError as _;
        use biscuit_terminal::components::prose::{LineBreaks, Prose};
        use biscuit_terminal::components::status::StatusState;
        use biscuit_terminal::components::status_block::StatusBlock;
        use biscuit_terminal::errors::{ErrorHeader, StatusBlockExt};

        match self {
            ShellExpansionError::ParseDirective {
                ctx,
                origin,
                message,
                ..
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "ShellExpansionError",
                    "directive parse failed",
                ))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!("<dim>Origin:</dim> {origin}\n<dim>Message:</dim> {message}")).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::ExpressionEvaluation {
                ctx,
                origin,
                message,
                ..
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "ShellExpansionError",
                    "expression evaluation failed",
                ))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!("<dim>Origin:</dim> {origin}\n<dim>Message:</dim> {message}")).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::CommandNotFound {
                ctx,
                command,
                origin,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ShellExpansionError", "command not found"))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::Blacklisted {
                ctx,
                command,
                reason,
                origin,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ShellExpansionError", "command blacklisted"))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}\n<dim>Reason:</dim> {reason}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::ApprovalRequired {
                ctx,
                command,
                save_target,
                exclusion,
                origin,
                ..
            } => {
                let mut text = format!("<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}");
                if let Some(exclusion) = exclusion {
                    text.push_str(&format!(
                        "\n<dim>Excluded by:</dim> <cyan>{}</cyan> in {}",
                        exclusion.entry,
                        exclusion.file.display()
                    ));
                }
                if let Some(target) = save_target {
                    text.push_str(&format!("\n<dim>Configuration:</dim> {}", target.display()));
                }
                StatusBlock::new(StatusState::Error)
                    .error_header(ErrorHeader::new("ShellExpansionError", "approval required"))
                    .body(origin.excerpted(ctx, vec![Prose::new(text).with_line_breaks(LineBreaks::Hard)]))
            }

            ShellExpansionError::Denied {
                ctx,
                command,
                origin,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ShellExpansionError", "command denied"))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::SkippedInDryRun {
                ctx,
                command,
                origin,
            } => StatusBlock::new(StatusState::Warning)
                .error_header(ErrorHeader::new("ShellExpansionError", "command skipped by the dry run"))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::NotPreApproved {
                ctx,
                command,
                origin,
                source_desc,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "ShellExpansionError",
                    "command not pre-approved",
                ))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}\n<dim>Source:</dim> {source_desc}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::MissingValue {
                ctx,
                command,
                expression,
                origin,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ShellExpansionError", "missing shell value"))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Reads:</dim> <cyan>{expression}</cyan>, which is missing\n<dim>Origin:</dim> {origin}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::TemplateGrammar {
                ctx,
                command,
                reason,
                origin,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ShellExpansionError", "not a valid command template"))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Reason:</dim> {reason}\n<dim>Origin:</dim> {origin}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::TemplateValueRejected {
                ctx,
                command,
                placeholder,
                declared_type,
                reason,
                origin,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ShellExpansionError", "shell value rejected"))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Reads:</dim> <cyan>{placeholder}</cyan>, whose value {reason}\n<dim>Declared type:</dim> {declared_type}\n<dim>Origin:</dim> {origin}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::TemplateTarget {
                ctx,
                command,
                reason,
                origin,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ShellExpansionError", "template target refused"))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Reason:</dim> {reason}\n<dim>Origin:</dim> {origin}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::DynamicCommandShape {
                ctx,
                command,
                key,
                origin,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "ShellExpansionError",
                    "dynamic command shape",
                ))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}\n<dim>Depends on:</dim> frontmatter.{key}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::UnevaluatedDependencyShape {
                ctx,
                command,
                dependency,
                origin,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new(
                    "ShellExpansionError",
                    "dynamic command shape",
                ))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}\n<dim>Depends on:</dim> {dependency}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::Timeout {
                ctx,
                command,
                timeout,
                origin,
            } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ShellExpansionError", "command timed out"))
                .body(origin.excerpted(ctx, vec![
                    Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}\n<dim>Timeout:</dim> {timeout:?}"
                    )).with_line_breaks(LineBreaks::Hard),
                ])),

            ShellExpansionError::ExecutionFailed {
                ctx,
                command,
                code,
                stdout,
                stderr,
                origin,
            } => {
                let stderr = stderr.trim_end();
                let stdout = stdout.trim_end();

                let stderr_section = if stderr.is_empty() {
                    String::new()
                } else {
                    format!("\n<dim>stderr:</dim>\n{}", truncate_output(stderr))
                };

                let stdout_section = if stdout.is_empty() {
                    String::new()
                } else if stderr.is_empty() || stdout_looks_relevant(stdout) {
                    format!("\n<dim>stdout:</dim>\n{}", truncate_output(stdout))
                } else {
                    String::new()
                };

                let mut body: Vec<Prose> = Vec::new();

                // 1. Linked source path.
                body.push(ctx.linked_path_prose());

                // 2. Source excerpt centered on the offending line, when the
                //    origin resolves to a real line. Frontmatter origins without
                //    a resolved line deliberately omit the excerpt rather than
                //    point at a misleading fallback.
                let excerpt_line = origin.line_number();
                let show_excerpt = match origin {
                    ShellCommandOrigin::Frontmatter { line, .. } => line.is_some(),
                    _ => excerpt_line > 0,
                };
                if show_excerpt {
                    body.push(ctx.excerpt_prose(excerpt_line, 1, "markdown"));
                }

                // 3. Composed frontmatter block, when present.
                if let Some(fm) = ctx.frontmatter_prose() {
                    body.push(fm);
                }

                // 4. Captured command output (stderr, then optional stdout).
                if !stderr_section.is_empty() || !stdout_section.is_empty() {
                    body.push(Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}\n<dim>Exit code:</dim> {code}{stderr_section}{stdout_section}"
                    )).with_line_breaks(LineBreaks::Hard));
                } else {
                    body.push(Prose::new(format!(
                        "<dim>Command:</dim> <cyan>{command}</cyan>\n<dim>Origin:</dim> {origin}\n<dim>Exit code:</dim> {code}"
                    )).with_line_breaks(LineBreaks::Hard));
                }

                StatusBlock::new(StatusState::Error)
                    .error_header(ErrorHeader::new("ShellExpansionError", "execution failed"))
                    .body(body)
            }

            ShellExpansionError::Config(error) => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ShellExpansionError", "permissions invalid"))
                .body(Prose::new(error.to_string())),

            ShellExpansionError::PolicyIo { target, source } => StatusBlock::new(StatusState::Error)
                .error_header(ErrorHeader::new("ShellExpansionError", "policy I/O error"))
                .body(Prose::new(format!(
                    "<dim>{}:</dim> {target}\n<dim>Operation:</dim> {}\n<dim>Kind:</dim> {:?}\n{source}",
                    if target.file().is_some() { "Path" } else { "Stream" },
                    target.operation(), source.kind()
                )).with_line_breaks(LineBreaks::Hard)),

            // Delegate to the wrapped rich error so its styled block (excerpt,
            // gutter, OSC8 header, schema problems, …) is preserved verbatim.
            ShellExpansionError::Preflight(inner) => inner.status_block(term),
        }
    }
}

/// Truncate captured command output to a tail-biased budget for block rendering.
///
/// Keeps the final [`MAX_LINES`] lines and the final [`MAX_BYTES`] bytes,
/// whichever is smaller after UTF-8-safe char-boundary slicing. A single
/// truncation marker prefixes the kept tail when either limit is exceeded.
/// Internal newlines are preserved exactly; no escaping or colorization is
/// applied.
fn truncate_output(text: &str) -> String {
    const MAX_LINES: usize = 20;
    const MAX_BYTES: usize = 2048;

    let total_lines = text.lines().count();
    let exceeds_lines = total_lines > MAX_LINES;
    let exceeds_bytes = text.len() > MAX_BYTES;

    if !exceeds_lines && !exceeds_bytes {
        return text.to_string();
    }

    // Byte position where the last MAX_BYTES begins (UTF-8 safe).
    let byte_start = if exceeds_bytes {
        let target = text.len() - MAX_BYTES;
        text.char_indices()
            .find(|&(i, _)| i >= target)
            .map(|(i, _)| i)
            .unwrap_or(0)
    } else {
        0
    };

    // Byte position where the last MAX_LINES begins.
    let line_start = if exceeds_lines {
        let skip = total_lines - MAX_LINES;
        let mut pos = 0usize;
        for (idx, line) in text.split_inclusive('\n').enumerate() {
            if idx >= skip {
                break;
            }
            pos += line.len();
        }
        pos
    } else {
        0
    };

    let start = byte_start.max(line_start);
    let marker = if line_start >= byte_start {
        "… output truncated; showing last 20 lines"
    } else {
        "… output truncated; showing last 2 KiB"
    };

    format!("{marker}\n{}", &text[start..])
}

/// Returns `true` when captured stdout likely carries diagnostic information
/// worth showing alongside non-empty stderr.
fn stdout_looks_relevant(stdout: &str) -> bool {
    let lowered = stdout.to_lowercase();
    ["error", "fail", "fatal", "warning"]
        .iter()
        .any(|kw| lowered.contains(kw))
}

/// One `permissions.shell-commands` rule, without its `!`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ShellRuleEntry {
    Exact(String),
    Prefix(String),
    /// A `template <shape>` rule: an argument-list shape whose holes hold
    /// approval types. Matching is in [`super::template::matching`].
    Template(super::template::TemplateShape),
}

/// A set of `shell-commands` rules: one layer's allows or exclusions, or the
/// rules a run saved.
#[derive(Debug, Clone, Default)]
pub struct ShellRuleSet {
    pub entries: Vec<ShellRuleEntry>,
}

impl ShellRuleSet {
    /// Returns `true` when `normalized` exactly matches a [`ShellRuleEntry::Exact`] rule.
    pub fn matches_exact(&self, normalized: &str) -> bool {
        self.entries
            .iter()
            .any(|e| matches!(e, ShellRuleEntry::Exact(s) if s == normalized))
    }

    /// Returns `true` when `executable` matches a [`ShellRuleEntry::Prefix`] rule.
    pub fn matches_prefix(&self, executable: &str) -> bool {
        self.entries
            .iter()
            .any(|e| matches!(e, ShellRuleEntry::Prefix(s) if s == executable))
    }
}

/// How long a thread will block waiting for a concurrently-pending allow-once
/// approval of the *same* command before falling back to treating it as a
/// conflict. Mirrors the single-flight timeout in the compose cache so a wedged
/// peer can never hang composition indefinitely.
const RESERVATION_WAIT_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

/// Runtime state for shell expansion across recursive document composition.
#[derive(Debug, Clone)]
pub struct ShellExpansionRuntime {
    shared: Arc<std::sync::Mutex<SharedShellExpansionRuntime>>,
    /// Signaled whenever a pending allow-once reservation is completed, so
    /// threads blocked on the same command can re-evaluate. Shared (same `Arc`)
    /// across child runtimes alongside `shared`.
    reservation_done: Arc<std::sync::Condvar>,
    pub approvals_used: usize,
    /// `dm.config.not_saved` warnings of approvals made through this runtime
    /// since the last [`Self::take_recent_warnings`].
    recent_warnings: Vec<crate::markdown::compose::ComposeWarning>,
}

#[derive(Debug, Clone, Default)]
struct SharedShellExpansionRuntime {
    /// The two approval collections below are held behind `Arc` so
    /// [`ShellExpansionRuntime::snapshot`] is a refcount bump rather than a deep
    /// copy — a snapshot is taken once per directive, but they change only on
    /// approval. Writers copy-on-write via `Arc::make_mut`, so an outstanding
    /// snapshot keeps observing what it was taken with.
    /// Session approvals, tagged with their execution mode, so a
    /// resolved-byte approval never authorizes a template or the reverse.
    allow_once: Arc<HashSet<ApprovalKey>>,
    pending_allow_once: HashSet<ApprovalKey>,
    /// The rules an "always allow" choice added in this run, saved to the
    /// user configuration or not. They allow like a user rule and, like one,
    /// never override an exclusion; the captured policy itself never changes.
    saved: Arc<ShellRuleSet>,
    /// Per-compose memoization of whole command outcomes, keyed by the command,
    /// its execution context, and its deadline (see `cache_key`). Shared across
    /// recursive transclusion (same `Arc`), so an identical command in a child
    /// document reuses the root's result — "execute once per compose." Each
    /// entry is a once-cell, so concurrent identical requests share one
    /// execution; a cell left empty by a failure that produced no outcome is
    /// removed so the next reader runs the command itself.
    command_cache: HashMap<String, Arc<OnceLock<Option<ShellOutcome>>>>,
    /// Normalized commands for which a volatile-command discoverability warning
    /// has already been emitted, so the warning fires at most once per command.
    volatile_warned: HashSet<String>,
    /// Per-command count of threads currently enqueued on `reservation_done`
    /// inside [`ShellExpansionRuntime::reserve_allow_once`]. Incremented under
    /// this mutex immediately before the atomic `wait_timeout_while` park and
    /// decremented immediately after it returns, so any thread that acquires the
    /// mutex and observes a positive count knows the waiter is provably enqueued
    /// on the condvar. Exists only to let a notification test synchronize on a
    /// parked peer instead of inferring it from a sleep; `#[cfg(test)]`-gated so
    /// production builds carry neither the field nor its bookkeeping.
    #[cfg(test)]
    parked_waiters: HashMap<ApprovalKey, usize>,
}

/// What one directive is judged against: the request's captured shell
/// permissions, the rules this run saved, and this run's session approvals,
/// shared by pointer with the runtime rather than deep-copied.
///
/// The decision order is fixed: the built-in blacklist refuses first (the
/// caller checks it); an exclusion of any layer then requires an explicit
/// approval of this run; otherwise a segment is pre-approved when the user
/// rules, the saved rules, or both repository layers allow it.
///
/// ## Notes
///
/// Cloning a snapshot costs three refcount bumps. Because writers copy-on-write,
/// a snapshot is a stable view: approvals recorded after it was taken are
/// invisible to it, and a fresh snapshot is required to observe them.
#[derive(Debug, Clone)]
pub(crate) struct ShellRuntimeSnapshot {
    pub allow_once: Arc<HashSet<ApprovalKey>>,
    pub saved: Arc<ShellRuleSet>,
    pub policy: Arc<crate::config::permissions::PermissionPolicy>,
}

impl ShellRuntimeSnapshot {
    /// Whether `positive` holds for the saved rules, the user rules, or both
    /// repository layers. Exclusions are not consulted.
    pub(crate) fn allows(&self, positive: impl Fn(&ShellRuleSet) -> bool) -> bool {
        positive(&self.saved) || self.policy.shell().preapproves(&positive)
    }

    /// Every layer's `!` rules, without the `!`.
    pub(crate) fn exclusions(&self) -> &ShellRuleSet {
        self.policy.shell().exclusions()
    }

    /// The `!` entry `excluded` matches, judged layer by layer.
    pub(crate) fn exclusion(
        &self,
        excluded: impl Fn(&ShellRuleSet) -> bool,
    ) -> Option<crate::config::permissions::PolicyExclusion> {
        match self.policy.shell().verdict(|_| true, excluded) {
            crate::config::permissions::PermissionVerdict::ApprovalRequired { exclusion } => exclusion,
            crate::config::permissions::PermissionVerdict::Preapproved => None,
        }
    }

    /// The user configuration file an "always allow" choice saves to.
    pub(crate) fn save_target(&self) -> Option<PathBuf> {
        self.policy.home().map(|_| self.policy.user().block_file().to_path_buf())
    }
}

/// The [`ShellExpansionError::ApprovalRequired`] of a command nothing
/// approved: no rule covers it, or `exclusion` removed its pre-approval.
pub(crate) fn approval_required(
    ctx: &biscuit_terminal::errors::SourceContext,
    command: String,
    origin: &ShellCommandOrigin,
    save_target: Option<PathBuf>,
    exclusion: Option<crate::config::permissions::PolicyExclusion>,
    suggested_rules: super::template::SuggestedRules,
) -> ShellExpansionError {
    ShellExpansionError::ApprovalRequired {
        ctx: Box::new(ctx.clone()),
        command,
        save_target: save_target.map(Box::new),
        exclusion: exclusion.map(Box::new),
        origin: origin.clone(),
        suggested_rules: Box::new(suggested_rules),
    }
}

/// The captured permission policy of `request`.
///
/// ## Errors
///
/// [`ShellExpansionError::Config`] when its `permissions` block is invalid:
/// then no command runs.
pub(crate) fn request_policy(
    request: &crate::markdown::compose::ComposeRequest,
) -> Result<Arc<crate::config::permissions::PermissionPolicy>, ShellExpansionError> {
    request
        .config_snapshot()
        .policy()
        .map(Arc::clone)
        .map_err(|error| ShellExpansionError::Config(Box::new(error)))
}

/// Result of attempting to reserve a normalized command for allow-once
/// approval via [`ShellExpansionRuntime::try_reserve_allow_once`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ReserveOutcome {
    /// Caller now owns the reservation and must release it via
    /// `complete_allow_once` once the approval flow resolves.
    Reserved,
    /// Command is already in the `allow_once` set; no caller action required.
    AlreadyAllowed,
    /// Another thread holds a pending reservation for this exact command.
    Pending,
}

impl Default for ShellExpansionRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl ShellExpansionRuntime {
    pub fn new() -> Self {
        Self {
            shared: Arc::new(std::sync::Mutex::new(SharedShellExpansionRuntime::default())),
            reservation_done: Arc::new(std::sync::Condvar::new()),
            approvals_used: 0,
            recent_warnings: Vec::new(),
        }
    }

    /// Creates a child runtime inheriting allow-once and saved-rule state so
    /// that approvals persist across recursive transclusion.
    pub fn clone_for_child(&self) -> Self {
        Self {
            shared: Arc::clone(&self.shared),
            reservation_done: Arc::clone(&self.reservation_done),
            approvals_used: 0,
            recent_warnings: Vec::new(),
        }
    }

    /// Returns the warnings recorded since the last call (approvals that
    /// could not be saved, `dm.config.not_saved`) and clears them.
    pub fn take_recent_warnings(&mut self) -> Vec<crate::markdown::compose::ComposeWarning> {
        std::mem::take(&mut self.recent_warnings)
    }

    /// Returns the number of approvals used since the last call and resets the counter.
    pub fn take_recent_approval_count(&mut self) -> usize {
        let count = self.approvals_used;
        self.approvals_used = 0;
        count
    }

    /// Takes an immutable view of `request`'s captured permissions and this
    /// run's approvals.
    ///
    /// ## Errors
    ///
    /// [`ShellExpansionError::Config`] when the request's `permissions`
    /// block is invalid.
    ///
    /// ## Notes
    ///
    /// The lock is held only for two `Arc` clones — never across parsing,
    /// approval, or command execution.
    pub(crate) fn snapshot(
        &self,
        request: &crate::markdown::compose::ComposeRequest,
    ) -> Result<ShellRuntimeSnapshot, ShellExpansionError> {
        let policy = request_policy(request)?;
        let shared = self.shared.lock().unwrap();
        Ok(ShellRuntimeSnapshot {
            allow_once: Arc::clone(&shared.allow_once),
            saved: Arc::clone(&shared.saved),
            policy,
        })
    }

    /// Reserves a command for allow-once approval.
    ///
    /// When `may_wait` is `true` and another thread is mid-approval of this
    /// *exact* command, blocks (up to [`RESERVATION_WAIT_TIMEOUT`]) until that
    /// approval resolves, then re-evaluates — so concurrent sibling
    /// transclusions sharing one command reuse a single approval instead of
    /// racing into a spurious "approval required" error. Callers pass
    /// `may_wait = false` once they already hold a reservation in the current
    /// chain, since blocking while holding one risks a hold-and-wait deadlock.
    ///
    /// ## Returns
    ///
    /// - [`ReserveOutcome::Reserved`] when the caller now owns the reservation
    ///   and must call [`Self::complete_allow_once`] after the approval handler
    ///   resolves.
    /// - [`ReserveOutcome::AlreadyAllowed`] when the command is already in the
    ///   `allow_once` set; the caller need not prompt or release anything for
    ///   this command.
    /// - [`ReserveOutcome::Pending`] when another thread is currently approving
    ///   this exact command and the caller either passed `may_wait = false` or
    ///   the wait timed out. The caller MUST NOT implicitly approve other
    ///   un-reserved commands in the same chain.
    pub(crate) fn reserve_allow_once(&mut self, key: &ApprovalKey, may_wait: bool) -> ReserveOutcome {
        let mut shared = self.shared.lock().unwrap();
        loop {
            if shared.allow_once.contains(key) {
                return ReserveOutcome::AlreadyAllowed;
            }
            if shared.pending_allow_once.insert(key.clone()) {
                return ReserveOutcome::Reserved;
            }
            if !may_wait {
                return ReserveOutcome::Pending;
            }

            // Another thread owns the pending reservation for this exact
            // command. We hold no reservations of our own (the caller only
            // waits before reserving anything), so blocking here cannot
            // deadlock. Wake when the peer either approves it (now in
            // `allow_once`) or releases it (no longer pending).
            //
            // The count bump happens under the still-held mutex, then
            // `wait_timeout_while` atomically releases it as part of parking:
            // an observer that acquires the mutex and sees a positive count has
            // proof this thread is enqueued on the condvar. See
            // `parked_waiters_for_test`.
            #[cfg(test)]
            {
                *shared
                    .parked_waiters
                    .entry(key.clone())
                    .or_insert(0) += 1;
            }
            let (guard, timeout) = self
                .reservation_done
                .wait_timeout_while(shared, RESERVATION_WAIT_TIMEOUT, |state| {
                    state.pending_allow_once.contains(key)
                        && !state.allow_once.contains(key)
                })
                .unwrap();
            shared = guard;
            #[cfg(test)]
            {
                if let Some(count) = shared.parked_waiters.get_mut(key) {
                    *count -= 1;
                    if *count == 0 {
                        shared.parked_waiters.remove(key);
                    }
                }
            }
            if timeout.timed_out() {
                return ReserveOutcome::Pending;
            }
        }
    }

    /// Completes an allow-once reservation.
    ///
    /// Removes the command from the pending set. If `approved` is `true`, also
    /// inserts it into the allow-once set. Wakes any thread blocked in
    /// [`Self::reserve_allow_once`] waiting on this command.
    pub(crate) fn complete_allow_once(&mut self, key: &ApprovalKey, approved: bool) {
        {
            let mut shared = self.shared.lock().unwrap();
            shared.pending_allow_once.remove(key);
            if approved {
                Arc::make_mut(&mut shared.allow_once).insert(key.clone());
            }
        }
        self.reservation_done.notify_all();
    }

    /// The normalized commands currently held as pending allow-once
    /// reservations, sorted.
    ///
    /// Test seam for the exact definition of a leaked reservation: a command
    /// left in `pending_allow_once` after the flow that reserved it has
    /// returned, with no owner left to complete it. Asserting this set beats
    /// timing a subsequent composition, which cannot distinguish a leak from
    /// ordinary preparation cost.
    #[cfg(test)]
    pub(crate) fn pending_allow_once_for_test(&self) -> Vec<String> {
        let shared = self.shared.lock().unwrap();
        let mut pending: Vec<String> = shared.pending_allow_once.iter().map(ApprovalKey::command_text).collect();
        pending.sort();
        pending
    }

    /// The number of threads currently parked in [`Self::reserve_allow_once`]
    /// waiting on `normalized`.
    ///
    /// Reads the count under the same mutex the waiter incremented before
    /// parking, so a positive result proves the waiter is enqueued on
    /// `reservation_done` — the notification test uses this to release a
    /// reservation only once a peer is provably parked, rather than after a
    /// sleep that merely hopes it parked.
    #[cfg(test)]
    pub(crate) fn parked_waiters_for_test(&self, normalized: &str) -> usize {
        let shared = self.shared.lock().unwrap();
        shared
            .parked_waiters
            .iter()
            .filter(|(key, _)| key.command_text() == normalized)
            .map(|(_, count)| *count)
            .sum()
    }

    /// Saves `rule` to the user configuration of `policy` and adds it to
    /// this run's saved rules either way. A rule that cannot be saved is
    /// recorded as a `dm.config.not_saved` warning
    /// ([`Self::take_recent_warnings`]); the run's approval stands.
    pub(crate) fn save_rule(
        &mut self,
        policy: &crate::config::permissions::PermissionPolicy,
        rule: ShellRuleEntry,
        command: Option<super::template::FilledChain>,
    ) {
        if let Some(warning) = save_user_rule(policy, &rule, command) {
            self.recent_warnings.push(warning);
        }
        let mut shared = self.shared.lock().unwrap();
        let saved = Arc::make_mut(&mut shared.saved);
        if !saved.entries.contains(&rule) {
            saved.entries.push(rule);
        }
    }

    /// Returns the outcome cached under `key`, running `run` to produce it
    /// when no reader has yet, and whether this call ran it.
    ///
    /// A concurrent reader of the same key blocks until the first run finishes
    /// and then shares its outcome. An error that leaves no outcome (a missing
    /// executable, a spawn failure) is returned to the reader that ran and is
    /// not cached: a reader that waited on it runs the command itself.
    ///
    /// Takes `&self`: the cache lives behind the shared `Mutex`, so concurrent
    /// frontmatter values (executed via rayon) can consult it without a
    /// mutable borrow of the runtime. The mutex is never held while a command
    /// runs.
    pub(crate) fn cached_outcome<F>(
        &self,
        key: &str,
        run: F,
    ) -> Result<(ShellOutcome, bool), ShellExpansionError>
    where
        F: FnOnce() -> Result<ShellOutcome, ShellExpansionError>,
    {
        let cell = {
            let mut shared = self.shared.lock().unwrap();
            Arc::clone(
                shared
                    .command_cache
                    .entry(key.to_string())
                    .or_insert_with(|| Arc::new(OnceLock::new())),
            )
        };
        let mut run = Some(run);
        let mut failure = None;
        let stored = cell.get_or_init(|| {
            let run = run.take().expect("a once-cell initializes at most once");
            match run() {
                Ok(outcome) => Some(outcome),
                Err(error) => {
                    failure = Some(error);
                    None
                }
            }
        });
        if let Some(outcome) = stored {
            return Ok((outcome.clone(), run.is_none()));
        }
        {
            let mut shared = self.shared.lock().unwrap();
            if shared
                .command_cache
                .get(key)
                .is_some_and(|current| Arc::ptr_eq(current, &cell))
            {
                shared.command_cache.remove(key);
            }
        }
        match (failure, run) {
            (Some(error), _) => Err(error),
            (None, Some(run)) => run().map(|outcome| (outcome, true)),
            (None, None) => unreachable!("the reader that ran either failed or stored an outcome"),
        }
    }

    /// Records that a volatile command was just served from cache.
    ///
    /// Returns `true` the first time for a given `normalized` command so the
    /// caller emits the discoverability warning exactly once per command.
    pub(crate) fn note_volatile_cache_hit(&self, normalized: &str) -> bool {
        let mut shared = self.shared.lock().unwrap();
        shared.volatile_warned.insert(normalized.to_string())
    }
}

/// Saves `rule` to `policy`'s user configuration, returning the
/// `dm.config.not_saved` warning when it could not be saved.
pub(crate) fn save_user_rule(
    policy: &crate::config::permissions::PermissionPolicy,
    rule: &ShellRuleEntry,
    command: Option<super::template::FilledChain>,
) -> Option<crate::markdown::compose::ComposeWarning> {
    use crate::config::permissions::persist::{PersistentApproval, save_user_approval};
    let approval = PersistentApproval::ShellRule { rule: rule.clone(), command };
    save_user_approval(policy, &approval).err().map(|not_saved| {
        let mut warning = crate::markdown::compose::ComposeWarning::new("shell_approval", not_saved.to_string())
            .with_event_facts("system/file/not-writable".parse().expect("registered classification"), not_saved.event_detail());
        warning.code = Some(not_saved.code().to_string());
        warning.source = Some(NOT_SAVED_SOURCE.to_string());
        warning.path = not_saved.file;
        warning
    })
}

/// Producer of the `dm.config.not_saved` warning of a shell approval.
pub const NOT_SAVED_SOURCE: &str = "darkmatter.shell.approval";

/// Built-in blacklist rule types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BlacklistRule {
    Executable(&'static str),
    ExecutablePrefix(&'static str),
    SubcommandPrefix {
        executable: &'static str,
        prefix: &'static [&'static str],
    },
    ArgExact {
        executable: &'static str,
        arg: &'static str,
    },
    ArgPrefix {
        executable: &'static str,
        arg_prefix: &'static str,
    },
    RawToken(&'static str),
}

/// Combined pipeline runtime for recursive composition.
#[derive(Debug)]
pub(crate) struct PipelineRuntime {
    pub transclusion: crate::markdown::compose::transclusion::TransclusionRuntime,
    pub shell: ShellExpansionRuntime,
    pub cache: crate::markdown::compose::cache::RunLocalCache,
    pub remote_fetch: crate::markdown::compose::remote_fetch::RemoteFetchRuntime,
    /// The request's visit and expansion-byte counters, shared by every
    /// nested collection, child, and explicit nested composition.
    pub iteration: crate::markdown::compose::expression::iteration::IterationBudget,
    /// The request's shared runtime context, grown as sources name groups.
    pub context_epoch: crate::markdown::compose::context::authority::SharedRequestContextEpoch,
    /// Every context group read by a source composed under this runtime — the
    /// context-group closure a cached result of this subtree depends on.
    context_groups: crate::markdown::compose::ContextRequirements,
    /// The request root's source, the resolution base for `as_markdown`
    /// content wherever in the graph it is called. `None` for runtimes built
    /// outside the root compose entry point.
    pub root_source: Option<crate::markdown::compose::nested::RootSource>,
    /// Whether this runtime belongs to a transcluded or nested child. Root-only
    /// stages key on this rather than stack depth, because an in-memory root
    /// pushes no node and its first child is also at depth 1.
    is_child: bool,
    /// Set once the root's pre-approved command gate has passed. Shared with
    /// children so frontmatter `as_markdown` content, which composes before
    /// the root reaches its gate, triggers the gate first instead.
    preflight_validated: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The warnings each failed document had reported, shared with children
    /// so the root can return them beside the failure
    /// ([`Markdown::compose_with_warnings`](crate::markdown::Markdown::compose_with_warnings)).
    failed_warnings: std::sync::Arc<std::sync::Mutex<Vec<crate::markdown::compose::ComposeWarning>>>,
}

impl PipelineRuntime {
    /// Test-only constructor with a default (deny-all) remote-fetch runtime.
    /// Production code uses [`Self::with_remote_fetch`] to inject the run's
    /// shared fetch runtime.
    #[cfg(test)]
    pub fn new(
        max_depth: usize,
        cache_access_mode: crate::markdown::compose::cache::CacheAccessMode,
    ) -> Self {
        let cache = crate::markdown::compose::cache::RunLocalCache::new(cache_access_mode);
        let remote_fetch = crate::markdown::compose::remote_fetch::RemoteFetchRuntime::with_store(
            &crate::markdown::compose::remote::RemoteReadConfig::default(),
            None,
        );
        Self {
            transclusion: crate::markdown::compose::transclusion::TransclusionRuntime::new(
                max_depth,
            ),
            shell: ShellExpansionRuntime::new(),
            cache,
            remote_fetch,
            iteration: crate::markdown::compose::expression::iteration::IterationBudget::new(Default::default()),
            context_epoch: Default::default(),
            context_groups: crate::markdown::compose::ContextRequirements::from_groups([]),
            root_source: None,
            is_child: false,
            preflight_validated: Default::default(),
            failed_warnings: Default::default(),
        }
    }

    /// Creates a `PipelineRuntime` with the given remote fetch runtime.
    ///
    /// The run-local cache never gets a persistent store (R18): a configured
    /// cache root reaches only `remote_fetch`, which persists raw remote-URL
    /// bodies.
    pub fn with_remote_fetch(
        max_depth: usize,
        cache_access_mode: crate::markdown::compose::cache::CacheAccessMode,
        remote_fetch: crate::markdown::compose::remote_fetch::RemoteFetchRuntime,
    ) -> Self {
        let cache = crate::markdown::compose::cache::RunLocalCache::new(cache_access_mode);
        Self {
            transclusion: crate::markdown::compose::transclusion::TransclusionRuntime::new(
                max_depth,
            ),
            shell: ShellExpansionRuntime::new(),
            cache,
            remote_fetch,
            iteration: crate::markdown::compose::expression::iteration::IterationBudget::new(Default::default()),
            context_epoch: Default::default(),
            context_groups: crate::markdown::compose::ContextRequirements::from_groups([]),
            root_source: None,
            is_child: false,
            preflight_validated: Default::default(),
            failed_warnings: Default::default(),
        }
    }

    /// This runtime counting against a fresh budget of `limits`.
    #[must_use]
    pub fn with_iteration_limits(
        mut self,
        limits: crate::markdown::compose::expression::iteration::IterationLimits,
    ) -> Self {
        self.iteration = crate::markdown::compose::expression::iteration::IterationBudget::new(limits);
        self
    }

    /// Creates a child runtime sharing cycle detection and inheriting
    /// shell expansion state (saved rules and allow-once approvals).
    pub fn clone_for_child(&self) -> Self {
        Self {
            transclusion: self.transclusion.clone_for_child(),
            shell: self.shell.clone_for_child(),
            cache: self.cache.clone(),
            remote_fetch: self.remote_fetch.clone(),
            iteration: self.iteration.clone(),
            context_epoch: std::sync::Arc::clone(&self.context_epoch),
            context_groups: crate::markdown::compose::ContextRequirements::from_groups([]),
            root_source: self.root_source.clone(),
            is_child: true,
            preflight_validated: std::sync::Arc::clone(&self.preflight_validated),
            failed_warnings: std::sync::Arc::clone(&self.failed_warnings),
        }
    }

    /// [`Self::clone_for_child`], keeping the warnings of the child's failed
    /// documents apart until the inclusion that composed it places them
    /// ([`Self::adopt_failed_warnings`]).
    pub(crate) fn clone_for_included_child(&self) -> Self {
        let mut child = self.clone_for_child();
        child.failed_warnings = Default::default();
        child
    }

    /// Keeps `child`'s failed documents' warnings as [`Self::record_failed_document`]
    /// does, after `place` records how they were reached. Called whether the
    /// child failed or not: a failure it tolerated can still be reported by a
    /// later failure of the root.
    pub(crate) fn adopt_failed_warnings(
        &self,
        child: &Self,
        place: impl FnOnce(&mut [crate::markdown::compose::ComposeWarning]),
    ) {
        let mut warnings =
            std::mem::take(&mut *child.failed_warnings.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        place(&mut warnings);
        self.record_failed_document(warnings);
    }

    /// Keeps the warnings a document reported before it failed. A parent
    /// fails after its child, and its warnings came first, so they lead.
    #[inline(never)]
    pub(crate) fn record_failed_document(&self, warnings: Vec<crate::markdown::compose::ComposeWarning>) {
        let mut failed = self.failed_warnings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        failed.splice(0..0, warnings);
    }

    /// Keeps, after those already kept, the skipped-trigger warnings among
    /// `warnings`: what a failed document's nested compositions found.
    pub(crate) fn record_failed_triggers(
        &self,
        warnings: impl IntoIterator<Item = crate::markdown::compose::ComposeWarning>,
    ) {
        let mut failed = self.failed_warnings.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        failed.extend(warnings.into_iter().filter(|warning| warning.invalid_trigger_source().is_some()));
    }

    /// The warnings [`Self::record_failed_document`] and
    /// [`Self::record_failed_triggers`] kept, in report order, each skipped
    /// trigger once (its first report).
    pub(crate) fn take_failed_warnings(&self) -> Vec<crate::markdown::compose::ComposeWarning> {
        let failed =
            std::mem::take(&mut *self.failed_warnings.lock().unwrap_or_else(std::sync::PoisonError::into_inner));
        let mut triggers = Vec::new();
        failed
            .into_iter()
            .filter(|warning| match warning.invalid_trigger_source() {
                Some(trigger) if triggers.contains(&trigger) => false,
                Some(trigger) => {
                    triggers.push(trigger);
                    true
                }
                None => true,
            })
            .collect()
    }

    /// Whether this runtime composes the request root rather than a child.
    pub fn is_root(&self) -> bool {
        !self.is_child
    }

    /// The request-wide "pre-approved gate passed" flag.
    pub fn preflight_validated(&self) -> &std::sync::Arc<std::sync::atomic::AtomicBool> {
        &self.preflight_validated
    }

    /// Merges a child runtime's stats and context-group closure back into this
    /// runtime.
    pub fn merge_child(&mut self, child: &Self) {
        self.transclusion.merge_child(&child.transclusion);
        self.record_context_groups(&child.context_groups);
    }

    pub fn record_context_groups(&mut self, groups: &crate::markdown::compose::ContextRequirements) {
        self.context_groups = self.context_groups.union(groups);
    }

    pub fn context_groups(&self) -> &crate::markdown::compose::ContextRequirements {
        &self.context_groups
    }

    pub fn load_markdown(&self, path: &std::path::Path) -> MarkdownResult<Markdown> {
        self.cache.load_markdown(path)
    }

    pub fn load_toc_headings(
        &self,
        path: &std::path::Path,
    ) -> std::io::Result<Vec<MarkdownTocNode>> {
        self.cache.load_toc_headings(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exited(code: i32) -> ShellOutcome {
        ShellOutcome {
            status: super::super::executor::ShellStatus::Exited(code),
            stdout: format!("run {code}"),
            stderr: String::new(),
            timed_out_after: None,
        }
    }

    /// Concurrent readers of one key share one execution: every reader waits
    /// on the same once-cell, and only the first runs the command.
    #[test]
    fn concurrent_identical_requests_share_one_execution() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let runtime = ShellExpansionRuntime::new();
        let runs = AtomicUsize::new(0);
        let start = std::sync::Barrier::new(8);
        let results: Vec<_> = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..8)
                .map(|_| {
                    scope.spawn(|| {
                        start.wait();
                        runtime.cached_outcome("key", || {
                            runs.fetch_add(1, Ordering::SeqCst);
                            std::thread::sleep(std::time::Duration::from_millis(50));
                            Ok(exited(1))
                        })
                    })
                })
                .collect();
            handles.into_iter().map(|handle| handle.join().unwrap()).collect()
        });
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert_eq!(results.iter().filter(|result| result.as_ref().unwrap().1).count(), 1);
        assert!(results.iter().all(|result| result.as_ref().unwrap().0 == exited(1)));
    }

    /// A failure that leaves no outcome is not cached: the next reader runs.
    #[test]
    fn a_failure_without_an_outcome_is_not_cached() {
        let runtime = ShellExpansionRuntime::new();
        let failed = runtime.cached_outcome("key", || {
            Err(ShellExpansionError::PolicyIo {
                target: PolicyIoTarget::ApprovalOutput,
                source: std::io::Error::other("spawn"),
            })
        });
        assert!(failed.is_err());
        let (outcome, fresh) = runtime.cached_outcome("key", || Ok(exited(0))).unwrap();
        assert!(fresh);
        assert_eq!(outcome, exited(0));
        let (_, fresh) = runtime
            .cached_outcome("key", || panic!("a cached outcome is reused"))
            .unwrap();
        assert!(!fresh);
    }

    use biscuit_terminal::components::renderable::TerminalRenderable;
    use biscuit_terminal::discovery::detection::ColorDepth;
    use biscuit_terminal::errors::{BlockError, SourceContext};
    use biscuit_terminal::prelude::strip_escape_codes;
    use biscuit_terminal::terminal::Terminal;
    use renderable::markdown::MarkdownRenderable;

    #[test]
    fn resolve_when_exit_code_matches() {
        let handling = ErrorHandling {
            when_exit_code: vec![(42, "caught 42".to_string())],
            ..Default::default()
        };
        assert_eq!(
            handling.resolve(42, ""),
            ErrorHandlingOutcome::Replace("caught 42".to_string())
        );
    }

    #[test]
    fn resolve_when_exit_code_no_match() {
        let handling = ErrorHandling {
            when_exit_code: vec![(42, "caught".to_string())],
            ..Default::default()
        };
        assert_eq!(handling.resolve(1, ""), ErrorHandlingOutcome::Propagate);
    }

    #[test]
    fn resolve_except_exit_code_catches_others() {
        let handling = ErrorHandling {
            except_exit_code: vec![(99, "caught".to_string())],
            ..Default::default()
        };
        // Code 1 is not 99, so it should be caught
        assert_eq!(
            handling.resolve(1, ""),
            ErrorHandlingOutcome::Replace("caught".to_string())
        );
        // Code 99 is the exception, so it should propagate
        assert_eq!(handling.resolve(99, ""), ErrorHandlingOutcome::Propagate);
    }

    #[test]
    fn resolve_stderr_contains_matches() {
        let handling = ErrorHandling {
            stderr_contains: vec![("warning".to_string(), "found warning".to_string())],
            ..Default::default()
        };
        assert_eq!(
            handling.resolve(1, "warning: something bad"),
            ErrorHandlingOutcome::Replace("found warning".to_string())
        );
    }

    #[test]
    fn resolve_stderr_contains_no_match() {
        let handling = ErrorHandling {
            stderr_contains: vec![("fatal".to_string(), "found fatal".to_string())],
            ..Default::default()
        };
        assert_eq!(
            handling.resolve(1, "warning: minor issue"),
            ErrorHandlingOutcome::Propagate
        );
    }

    #[test]
    fn resolve_stderr_lacks_matches_when_absent() {
        let handling = ErrorHandling {
            stderr_lacks: vec![("fatal".to_string(), "non-fatal".to_string())],
            ..Default::default()
        };
        assert_eq!(
            handling.resolve(1, "error: minor"),
            ErrorHandlingOutcome::Replace("non-fatal".to_string())
        );
    }

    #[test]
    fn resolve_stderr_lacks_no_match_when_present() {
        let handling = ErrorHandling {
            stderr_lacks: vec![("fatal".to_string(), "non-fatal".to_string())],
            ..Default::default()
        };
        assert_eq!(
            handling.resolve(1, "fatal error occurred"),
            ErrorHandlingOutcome::Propagate
        );
    }

    #[test]
    fn resolve_when_error_catches_all() {
        let handling = ErrorHandling {
            when_error: Some("fallback".to_string()),
            ..Default::default()
        };
        assert_eq!(
            handling.resolve(1, "anything"),
            ErrorHandlingOutcome::Replace("fallback".to_string())
        );
        assert_eq!(
            handling.resolve(127, ""),
            ErrorHandlingOutcome::Replace("fallback".to_string())
        );
    }

    #[test]
    fn resolve_enrich_error_on_matches_code() {
        let handling = ErrorHandling {
            enrich_error_on: vec![(127, "command not found hint".to_string())],
            ..Default::default()
        };
        assert_eq!(
            handling.resolve(127, ""),
            ErrorHandlingOutcome::Enrich("command not found hint".to_string())
        );
        assert_eq!(handling.resolve(1, ""), ErrorHandlingOutcome::Propagate);
    }

    #[test]
    fn resolve_enrich_error_catches_all() {
        let handling = ErrorHandling {
            enrich_error: Some("check your setup".to_string()),
            ..Default::default()
        };
        assert_eq!(
            handling.resolve(1, ""),
            ErrorHandlingOutcome::Enrich("check your setup".to_string())
        );
    }

    #[test]
    fn resolve_priority_exit_code_before_when_error() {
        let handling = ErrorHandling {
            when_exit_code: vec![(42, "specific".to_string())],
            when_error: Some("generic".to_string()),
            ..Default::default()
        };
        // Specific code match takes priority
        assert_eq!(
            handling.resolve(42, ""),
            ErrorHandlingOutcome::Replace("specific".to_string())
        );
        // Non-matching code falls through to when_error
        assert_eq!(
            handling.resolve(1, ""),
            ErrorHandlingOutcome::Replace("generic".to_string())
        );
    }

    #[test]
    fn resolve_priority_replace_before_enrich() {
        let handling = ErrorHandling {
            when_error: Some("replaced".to_string()),
            enrich_error: Some("enriched".to_string()),
            ..Default::default()
        };
        // Replace takes priority over enrich
        assert_eq!(
            handling.resolve(1, ""),
            ErrorHandlingOutcome::Replace("replaced".to_string())
        );
    }

    #[test]
    fn resolve_empty_handling_propagates() {
        let handling = ErrorHandling::default();
        assert_eq!(
            handling.resolve(1, "any stderr"),
            ErrorHandlingOutcome::Propagate
        );
    }

    #[test]
    fn is_empty_checks_all_fields() {
        assert!(ErrorHandling::default().is_empty());
        assert!(
            !ErrorHandling {
                when_error: Some("x".to_string()),
                ..Default::default()
            }
            .is_empty()
        );
        assert!(
            !ErrorHandling {
                when_exit_code: vec![(1, "x".to_string())],
                ..Default::default()
            }
            .is_empty()
        );
        assert!(
            !ErrorHandling {
                enrich_error: Some("x".to_string()),
                ..Default::default()
            }
            .is_empty()
        );
    }

    #[test]
    fn shell_timeout_behavior_default_is_error() {
        assert_eq!(ShellTimeoutBehavior::default(), ShellTimeoutBehavior::Error);
    }

    #[test]
    fn shell_expansion_options_default_timeout_behavior_is_error() {
        let opts = ShellExpansionOptions::default();
        assert_eq!(opts.timeout_behavior, ShellTimeoutBehavior::Error);
    }

    #[test]
    fn shell_command_origin_body_display() {
        let origin = ShellCommandOrigin::Body { line: 42 };
        assert_eq!(format!("{origin}"), "line 42");
    }

    #[test]
    fn shell_command_origin_frontmatter_display() {
        let origin = ShellCommandOrigin::Frontmatter {
            key: "files".to_string(),
            line: Some(3),
        };
        assert_eq!(format!("{origin}"), "frontmatter.files");
    }

    #[test]
    fn shell_command_origin_shell_block_display() {
        let origin = ShellCommandOrigin::ShellBlock {
            start_line: 10,
            command_line: 12,
        };
        assert_eq!(
            format!("{origin}"),
            "shell block starting at line 10, command at line 12"
        );
    }

    #[test]
    fn shell_command_origin_line_number_body() {
        let origin = ShellCommandOrigin::Body { line: 42 };
        assert_eq!(origin.line_number(), 42);
    }

    #[test]
    fn shell_command_origin_line_number_frontmatter_with_line() {
        let origin = ShellCommandOrigin::Frontmatter {
            key: "x".to_string(),
            line: Some(7),
        };
        assert_eq!(origin.line_number(), 7);
    }

    #[test]
    fn shell_command_origin_line_number_frontmatter_without_line() {
        let origin = ShellCommandOrigin::Frontmatter {
            key: "x".to_string(),
            line: None,
        };
        assert_eq!(origin.line_number(), 0);
    }

    #[test]
    fn shell_command_origin_line_number_shell_block() {
        let origin = ShellCommandOrigin::ShellBlock {
            start_line: 10,
            command_line: 12,
        };
        assert_eq!(origin.line_number(), 12);
    }

    // ------------------------------------------------------------------
    // Tail-biased output truncation
    // ------------------------------------------------------------------

    #[test]
    fn truncate_output_tail_keeps_last_lines() {
        let long: String = (1..=30).map(|i| format!("line {i}\n")).collect();
        let truncated = truncate_output(&long);
        assert!(
            truncated.starts_with("… output truncated; showing last 20 lines"),
            "expected line truncation marker, got: {truncated}"
        );
        assert!(
            truncated.contains("line 11\n"),
            "missing start of tail: {truncated}"
        );
        assert!(truncated.contains("line 30"), "missing end of tail: {truncated}");
        assert!(
            !truncated.contains("line 1\n"),
            "should not contain head: {truncated}"
        );
        assert!(
            !truncated.contains("line 10\n"),
            "should not contain line just before tail: {truncated}"
        );
    }

    #[test]
    fn truncate_output_tail_keeps_last_bytes() {
        let big = "x".repeat(3000);
        let truncated = truncate_output(&big);
        assert!(
            truncated.starts_with("… output truncated; showing last 2 KiB"),
            "expected byte truncation marker, got: {truncated}"
        );
        assert!(truncated.ends_with('x'), "should end with content: {truncated}");
        let content = &truncated["… output truncated; showing last 2 KiB\n".len()..];
        assert!(
            content.len() <= 2048,
            "content exceeded 2 KiB: {}",
            content.len()
        );
    }

    #[test]
    fn truncate_output_preserves_internal_newlines() {
        let text = (1..=25)
            .map(|i| format!("line {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let truncated = truncate_output(&text);
        assert!(
            truncated.contains("line 6\nline 7"),
            "internal newlines lost: {truncated}"
        );
        assert_eq!(
            truncated.lines().count(),
            21,
            "expected marker + 20 lines, got: {truncated}"
        );
    }

    #[test]
    fn truncate_output_does_not_split_utf8() {
        let prefix = "α".repeat(500);
        let tail = "β".repeat(2000);
        let text = format!("{prefix}\n{tail}");
        let truncated = truncate_output(&text);
        assert!(truncated.contains('β'), "tail missing: {truncated}");
        assert!(
            truncated.is_char_boundary(truncated.len()),
            "truncated at invalid UTF-8 boundary: {truncated:?}"
        );
    }

    #[test]
    fn truncate_output_does_not_add_ansi() {
        let text = "x\n".repeat(25);
        let truncated = truncate_output(&text);
        assert!(
            !truncated.contains('\x1b'),
            "truncate_output must not add ANSI escapes: {truncated:?}"
        );
    }

    // ------------------------------------------------------------------
    // ExecutionFailed diagnostic rendering
    // ------------------------------------------------------------------

    #[test]
    fn execution_failed_rendered_diagnostic_includes_stderr() {
        let err = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(test_source_context()),
            command: "sniff repo packages --bad-flag".to_string(),
            code: 2,
            stdout: "".to_string(),
            stderr: "error: unknown flag --bad-flag".to_string(),
            origin: ShellCommandOrigin::Body { line: 42 },
        };
        let term = no_color_terminal();
        let rendered = strip_escape_codes(err.status_block(&term).render(&term));
        assert!(
            rendered.contains("error: unknown flag --bad-flag"),
            "stderr missing from rendered diagnostic: {rendered}"
        );
        assert!(
            rendered.contains("stderr:"),
            "stderr label missing: {rendered}"
        );
    }

    #[test]
    fn execution_failed_includes_stdout_when_stderr_empty() {
        let err = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(test_source_context()),
            command: "echo output".to_string(),
            code: 1,
            stdout: "only stdout".to_string(),
            stderr: "".to_string(),
            origin: ShellCommandOrigin::Body { line: 42 },
        };
        let term = no_color_terminal();
        let rendered = strip_escape_codes(err.status_block(&term).render(&term));
        assert!(
            rendered.contains("only stdout"),
            "stdout missing when stderr empty: {rendered}"
        );
        assert!(rendered.contains("stdout:"), "stdout label missing: {rendered}");
    }

    #[test]
    fn execution_failed_omits_irrelevant_stdout_when_stderr_present() {
        let err = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(test_source_context()),
            command: "cargo build".to_string(),
            code: 101,
            stdout: "   Compiling foo v0.1.0\n    Finished dev target\n".to_string(),
            stderr: "error: could not compile".to_string(),
            origin: ShellCommandOrigin::Body { line: 42 },
        };
        let term = no_color_terminal();
        let rendered = strip_escape_codes(err.status_block(&term).render(&term));
        assert!(
            rendered.contains("error: could not compile"),
            "stderr missing: {rendered}"
        );
        assert!(
            !rendered.contains("Compiling foo"),
            "irrelevant stdout should be omitted: {rendered}"
        );
    }

    #[test]
    fn execution_failed_includes_relevant_stdout_when_stderr_present() {
        let err = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(test_source_context()),
            command: "cargo test".to_string(),
            code: 101,
            stdout: "test foo::bar ... FAILED".to_string(),
            stderr: "error: test failed".to_string(),
            origin: ShellCommandOrigin::Body { line: 42 },
        };
        let term = no_color_terminal();
        let rendered = strip_escape_codes(err.status_block(&term).render(&term));
        assert!(
            rendered.contains("test foo::bar ... FAILED"),
            "relevant stdout missing: {rendered}"
        );
    }

    #[test]
    fn execution_failed_trims_trailing_whitespace() {
        let err = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(test_source_context()),
            command: "cmd".to_string(),
            code: 1,
            stdout: "".to_string(),
            stderr: "err\n\n\t  ".to_string(),
            origin: ShellCommandOrigin::Body { line: 42 },
        };
        let term = no_color_terminal();
        let rendered = strip_escape_codes(err.status_block(&term).render(&term));
        assert!(rendered.contains("err"), "stderr content missing: {rendered}");
        assert!(
            !rendered.contains("err\n\n\t  "),
            "trailing whitespace should be trimmed: {rendered}"
        );
    }

    #[test]
    fn execution_failed_markdown_representation_has_no_ansi() {
        let err = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(test_source_context()),
            command: "cmd".to_string(),
            code: 1,
            stdout: "".to_string(),
            stderr: "oops".to_string(),
            origin: ShellCommandOrigin::Body { line: 42 },
        };
        let term = no_color_terminal();
        let block = err.status_block(&term);
        let md = block.render_markdown();
        assert!(
            !md.contains('\x1b'),
            "markdown representation must contain no ANSI escapes: {md:?}"
        );
        assert!(md.contains("oops"), "stderr missing from markdown: {md}");
    }

    #[test]
    fn execution_failed_rendered_diagnostic_includes_linked_path() {
        let err = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(full_file_source_context()),
            command: "sniff repo packages --bad-flag".to_string(),
            code: 2,
            stdout: "".to_string(),
            stderr: "error: unknown flag --bad-flag".to_string(),
            origin: ShellCommandOrigin::Body { line: 5 },
        };
        let term = no_color_terminal();
        let rendered = strip_escape_codes(err.status_block(&term).render(&term));
        assert!(
            rendered.contains("test.md"),
            "linked path missing from rendered diagnostic: {rendered}"
        );
        // A terminal without OSC 8 prints the link text alone, never a
        // `[text](url)` fallback.
        assert!(
            !rendered.contains("](file://"),
            "no Markdown link fallback in a rendered diagnostic: {rendered}"
        );
    }

    #[test]
    fn execution_failed_rendered_diagnostic_includes_frontmatter_block() {
        let err = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(full_file_source_context()),
            command: "sniff repo packages --bad-flag".to_string(),
            code: 2,
            stdout: "".to_string(),
            stderr: "error: unknown flag --bad-flag".to_string(),
            origin: ShellCommandOrigin::Body { line: 5 },
        };
        let term = no_color_terminal();
        let rendered = strip_escape_codes(err.status_block(&term).render(&term));
        assert!(
            rendered.contains("```yaml"),
            "frontmatter fenced block missing: {rendered}"
        );
        assert!(
            rendered.contains("title: Test"),
            "frontmatter content missing: {rendered}"
        );
    }

    #[test]
    fn execution_failed_frontmatter_origin_omits_excerpt_without_line() {
        let err = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(full_file_source_context()),
            command: "echo fail".to_string(),
            code: 1,
            stdout: "".to_string(),
            stderr: "frontmatter stderr".to_string(),
            origin: ShellCommandOrigin::Frontmatter {
                key: "cmd".to_string(),
                line: None,
            },
        };
        let term = no_color_terminal();
        let rendered = strip_escape_codes(err.status_block(&term).render(&term));
        assert!(
            rendered.contains("frontmatter.cmd"),
            "frontmatter origin field missing: {rendered}"
        );
        assert!(
            rendered.contains("frontmatter stderr"),
            "stderr missing: {rendered}"
        );
        assert!(
            !rendered.contains(" │ "),
            "excerpt line gutter should be absent without a resolved line: {rendered}"
        );
    }

    #[test]
    fn execution_failed_frontmatter_origin_includes_excerpt_with_line() {
        let err = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(full_file_source_context()),
            command: "echo fail".to_string(),
            code: 1,
            stdout: "".to_string(),
            stderr: "frontmatter stderr".to_string(),
            origin: ShellCommandOrigin::Frontmatter {
                key: "cmd".to_string(),
                line: Some(3),
            },
        };
        let term = no_color_terminal();
        let rendered = strip_escape_codes(err.status_block(&term).render(&term));
        assert!(
            rendered.contains("frontmatter.cmd"),
            "frontmatter origin field missing: {rendered}"
        );
        assert!(
            rendered.contains("> 3 │"),
            "excerpt gutter for frontmatter line 3 missing: {rendered}"
        );
        assert!(
            rendered.contains("cmd: \"$(echo fail)\""),
            "frontmatter key line missing from excerpt: {rendered}"
        );
    }

    #[test]
    fn frontmatter_key_line_resolves_quoted_and_unquoted_keys() {
        let content = "---\nunquoted: 1\n'quoted': 2\n\"double\": 3\n---\n# Body\n";
        let ctx = SourceContext::new(
            std::path::PathBuf::from("/test.md"),
            std::path::PathBuf::from("test.md"),
            content,
        );
        assert_eq!(frontmatter_key_line(&ctx, "unquoted"), Some(2));
        assert_eq!(frontmatter_key_line(&ctx, "quoted"), Some(3));
        assert_eq!(frontmatter_key_line(&ctx, "double"), Some(4));
        assert_eq!(frontmatter_key_line(&ctx, "missing"), None);
    }

    #[test]
    fn frontmatter_key_line_skips_a_nested_key_of_the_same_name() {
        let content = "---\na:\n  x: 1\nb: |\n  x: 2\nx: 3\n---\n";
        let ctx = SourceContext::new(std::path::PathBuf::from("/test.md"), std::path::PathBuf::from("test.md"), content);
        assert_eq!(frontmatter_key_line(&ctx, "x"), Some(6));
    }

    #[test]
    fn origin_names_the_authored_location_or_none_for_unscoped_failures() {
        let origin = ShellCommandOrigin::Frontmatter {
            key: "cmd".to_string(),
            line: Some(3),
        };
        let located = ShellExpansionError::Denied {
            ctx: Box::new(full_file_source_context()),
            command: "echo fail".to_string(),
            origin: origin.clone(),
        };
        assert_eq!(located.origin(), Some(&origin));

        let unscoped = ShellExpansionError::PolicyIo {
            target: PolicyIoTarget::ReadFile(PathBuf::from("/policy.toml")),
            source: std::io::Error::other("unreadable"),
        };
        assert_eq!(unscoped.origin(), None);
    }

    #[test]
    fn location_mut_relocates_a_failure_and_is_none_for_unscoped_failures() {
        let mut located = ShellExpansionError::ExecutionFailed {
            ctx: Box::new(test_source_context()),
            command: "false".to_string(),
            code: 1,
            stdout: String::new(),
            stderr: String::new(),
            origin: ShellCommandOrigin::Body { line: 10 },
        };
        let property = ShellCommandOrigin::Frontmatter { key: "prompt".to_string(), line: None };
        let (ctx, origin) = located.location_mut().expect("a located failure");
        *ctx = full_file_source_context();
        *origin = property.clone();

        assert_eq!(located.origin(), Some(&property));
        assert_eq!(located.context(), Some(&full_file_source_context()));

        let mut unscoped = ShellExpansionError::PolicyIo {
            target: PolicyIoTarget::ReadFile(PathBuf::from("/policy.toml")),
            source: std::io::Error::other("unreadable"),
        };
        assert!(unscoped.location_mut().is_none());
    }

    fn test_source_context() -> SourceContext {
        SourceContext::new(
            std::path::PathBuf::from("/test.md"),
            std::path::PathBuf::from("test.md"),
            "# Test\n::shell sniff repo packages --bad-flag\n",
        )
    }

    fn full_file_source_context() -> SourceContext {
        SourceContext::new(
            std::path::PathBuf::from(if cfg!(windows) { "C:/test.md" } else { "/test.md" }),
            std::path::PathBuf::from("test.md"),
            "---\ntitle: Test\ncmd: \"$(echo fail)\"\n---\n# Body\n::shell sniff repo packages --bad-flag\n",
        )
    }

    fn no_color_terminal() -> Terminal {
        Terminal::builder()
            .width(80)
            .color_depth(ColorDepth::None)
            .build()
    }
}
