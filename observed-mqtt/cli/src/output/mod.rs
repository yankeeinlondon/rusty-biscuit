//! Printing one result, or one failure, in the format the user chose.
//!
//! A data format prints the same envelope that the daemon sends, on standard
//! output, for success and failure alike, and leaves standard error empty. A
//! formatted result goes to standard output and a failure to standard error.

pub mod not_running;
mod results;
pub mod shell;
#[cfg(test)]
mod tests;
mod text;

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use biscuit_terminal::output::{OutputTarget, WidthError, render_output, resolve_width};
use biscuit_terminal::terminal::Terminal;
use observed_mqtt::wire::Envelope;
use observed_mqtt::{Error, ErrorCode, ErrorDetail, WarningCode};
use renderable::tree::{Document, RenderNode};
use renderable::{CommandOutput, OutputOptions, TerminalProfile, Width};
use serde::Serialize;
use uuid::Uuid;

use crate::args::OutputArgs;
pub use results::{facts_line, paragraph};
pub use text::visible;

/// A result people can read.
pub trait Present {
    fn present(&self, view: &View<'_>) -> Vec<RenderNode>;
}

/// What a presentation depends on besides the result itself.
pub struct View<'a> {
    pub verbose: bool,
    /// How wide a line may be, where lines have a limit.
    pub columns: Option<u32>,
    pub warnings: &'a [WarningCode],
}

pub struct Printer {
    target: OutputTarget,
    options: OutputOptions,
    /// The configuration that the user named.
    config: Option<PathBuf>,
}

/// Part of a dialogue.
struct Remark(Vec<RenderNode>);

impl CommandOutput for Remark {
    type Data = ();

    fn as_prose(&self) -> Document {
        Document::new(RenderNode::root(self.0.clone()))
    }

    fn as_data(&self) -> Self::Data {}
}

struct Success<'a, T> {
    envelope: &'a Envelope<T>,
    result: &'a T,
    options: &'a OutputOptions,
    target: OutputTarget,
}

impl<'a, T: Present + Serialize> CommandOutput for Success<'a, T> {
    type Data = &'a Envelope<T>;

    fn as_prose(&self) -> Document {
        let columns = match (self.target, self.options.width) {
            (OutputTarget::Terminal | OutputTarget::Plain, Width::Columns(columns)) => Some(columns),
            _ => None,
        };
        let view = View {
            verbose: self.options.verbosity > 0,
            columns,
            warnings: &self.envelope.warnings,
        };
        let mut nodes = self.result.present(&view);
        if let Some(columns) = columns {
            nodes.iter_mut().for_each(|node| text::keep_whole(node, columns));
        }
        Document::new(RenderNode::root(nodes))
    }

    fn as_data(&self) -> Self::Data {
        self.envelope
    }
}

impl Printer {
    /// ## Errors
    ///
    /// When `OUTPUT_COLUMNS` is needed and is not a number of columns.
    pub fn new(args: &OutputArgs, config: Option<PathBuf>) -> Result<Self, WidthError> {
        let target = args.output;
        if target.is_data() {
            let options = OutputOptions::new(Width::Unlimited, TerminalProfile::plain());
            return Ok(Self { target, options, config });
        }
        let terminal = Terminal::new();
        let columns = std::env::var("OUTPUT_COLUMNS").ok();
        let resolved = resolve_width(args.width, columns.as_deref(), terminal.detected_columns())?;
        if let Some(warning) = resolved.warning {
            complain(format_args!("mqtt: {warning}"));
        }
        let options = OutputOptions::new(resolved.width, terminal.output_profile())
            .with_verbosity(args.verbose);
        Ok(Self { target, options, config })
    }

    /// Print the outcome of a command. The exit code reports the command, so a
    /// reader that hangs up early, such as `head`, does not change it.
    pub fn print<T: Present + Serialize>(&self, envelope: &Envelope<T>) -> ExitCode {
        let rendered = match &envelope.outcome {
            _ if self.target.is_data() => text::serialize(envelope, self.target),
            Ok(result) => {
                let success = Success { envelope, result, options: &self.options, target: self.target };
                render_output(&success, self.target, &self.options).map(|rendered| rendered.text)
            }
            Err(error) => {
                complain(format_args!("{}", explain(error, self.config.as_deref())));
                return ExitCode::FAILURE;
            }
        };
        let written = rendered.map_err(io::Error::other).and_then(|mut text| {
            // Else the next prompt would continue the last line.
            if !text.ends_with('\n') {
                text.push('\n');
            }
            write_stdout(text.as_bytes())
        });
        if let Err(error) = written {
            complain(format_args!("mqtt: {error}"));
            return ExitCode::FAILURE;
        }
        if envelope.outcome.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
    }

    /// Whether results are laid out for a terminal, so that a dialogue fits.
    pub fn is_terminal(&self) -> bool {
        self.target == OutputTarget::Terminal
    }

    /// Show part of a dialogue on standard output, where the questions are.
    pub fn say(&self, mut nodes: Vec<RenderNode>) {
        if let Width::Columns(columns) = self.options.width {
            nodes.iter_mut().for_each(|node| text::keep_whole(node, columns));
        }
        if let Ok(rendered) = render_output(&Remark(nodes), self.target, &self.options) {
            // A terminal that is gone cannot be told.
            let _ = write_stdout(format!("{}\n", rendered.text.trim_matches('\n')).as_bytes());
        }
    }

    /// Say something more to a person, after the result.
    pub fn remark(&self, text: &str) {
        if !self.target.is_data() {
            complain(format_args!("  {text}"));
        }
    }
}

/// How to find out what became of a request.
fn look_up(request_id: Uuid) -> String {
    format!("Check the device, or `mqtt status --request-id {request_id}`.")
}

/// Write a line to standard error. `eprintln!` would panic when the terminal is
/// gone, and the program then waits for the abandoned question forever.
fn complain(line: std::fmt::Arguments<'_>) {
    let _ = writeln!(io::stderr(), "{line}");
}

/// Write everything, unless the reader has gone away.
pub fn write_stdout(bytes: &[u8]) -> io::Result<()> {
    let mut out = io::stdout().lock();
    match out.write_all(bytes).and_then(|()| out.flush()) {
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(()),
        other => other,
    }
}

/// A failure, and what to do about the ones a user can act on.
fn explain(error: &Error, config: Option<&Path>) -> String {
    match error.detail() {
        Some(ErrorDetail::NotRunning { runtime_dir }) => not_running::explain(runtime_dir, config),
        _ => format!("mqtt: {}", advise(error)),
    }
}

fn advise(error: &Error) -> String {
    let advice = match error.code() {
        ErrorCode::DaemonUnavailable => "Try again, or see what mqttd wrote to its log.",
        ErrorCode::DaemonIncompatible => "Install the same version of mqtt and mqttd.",
        ErrorCode::ProfileUnknown => "`mqtt connections` lists the profiles.",
        ErrorCode::CursorExpired => "Stored messages have expired since. Start again without --cursor.",
        ErrorCode::CursorInvalid => "Repeat the options of the command that printed the cursor.",
        ErrorCode::WatchUncovered => "`mqtt connections` lists the accepted subscriptions.",
        ErrorCode::PublishUnknown => {
            let advice = match error.detail() {
                Some(ErrorDetail::Receipt { request_id }) => look_up(*request_id),
                _ => String::new(),
            };
            return format!("{}\n  Do not simply repeat it. {advice}", visible(&error.to_string()));
        }
        ErrorCode::RequestCanceled => match error.detail() {
            Some(ErrorDetail::Receipt { request_id }) => &look_up(*request_id),
            _ => return visible(&error.to_string()),
        },
        ErrorCode::ConfigStaleEdit => "Someone else changed the file. Nothing was saved; start again.",
        ErrorCode::SetupApplyFailed | ErrorCode::DaemonRestartRequired => match error.detail() {
            Some(ErrorDetail::Setup { request_id: Some(request_id), .. }) => {
                &format!("The change stays saved. `mqtt status --request-id {request_id}` tells what became of it.")
            }
            _ => return visible(&error.to_string()),
        },
        ErrorCode::OutputExists => "Choose another name, or remove the file first.",
        _ => return visible(&error.to_string()),
    };
    format!("{}\n  {advice}", visible(&error.to_string()))
}
