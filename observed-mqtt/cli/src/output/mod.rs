//! Printing one result, or one failure, in the format the user chose.
//!
//! A data format prints the same envelope that the daemon sends, on standard
//! output, for success and failure alike, and leaves standard error empty. A
//! formatted result goes to standard output and a failure to standard error.

mod not_running;
mod results;
#[cfg(test)]
mod tests;
mod text;

use std::io::{self, Write as _};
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
use text::visible;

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
    pub fn new(args: &OutputArgs) -> Result<Self, WidthError> {
        let target = args.output;
        if target.is_data() {
            let options = OutputOptions::new(Width::Unlimited, TerminalProfile::plain());
            return Ok(Self { target, options });
        }
        let terminal = Terminal::new();
        let columns = std::env::var("OUTPUT_COLUMNS").ok();
        let resolved = resolve_width(args.width, columns.as_deref(), terminal.detected_columns())?;
        if let Some(warning) = resolved.warning {
            eprintln!("mqtt: {warning}");
        }
        let options = OutputOptions::new(resolved.width, terminal.output_profile())
            .with_verbosity(args.verbose);
        Ok(Self { target, options })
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
                eprintln!("mqtt: {}", explain(error));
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
            eprintln!("mqtt: {error}");
            return ExitCode::FAILURE;
        }
        if envelope.outcome.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
    }

    /// Say something more to a person, after the result.
    pub fn remark(&self, text: &str) {
        if !self.target.is_data() {
            eprintln!("  {text}");
        }
    }
}

/// How to find out what became of a request.
fn look_up(request_id: Uuid) -> String {
    format!("Check the device, or `mqtt status --request-id {request_id} --control-token-file FILE`.")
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
fn explain(error: &Error) -> String {
    if let Some(ErrorDetail::NotRunning { runtime_dir }) = error.detail() {
        return format!("not running ({})\n\n{}\n", error.code(), not_running::explain(runtime_dir));
    }
    let advice = match error.code() {
        ErrorCode::DaemonUnavailable => "Try again, or see what mqttd wrote to its log.",
        ErrorCode::DaemonIncompatible => "Install the same version of mqtt and mqttd.",
        ErrorCode::ProfileUnknown => "`mqtt connections` lists the profiles.",
        ErrorCode::CursorExpired => "Stored messages have expired since. Start again without --cursor.",
        ErrorCode::CursorInvalid => "Repeat the options of the command that printed the cursor.",
        ErrorCode::WatchUncovered => "`mqtt connections` lists the accepted subscriptions.",
        ErrorCode::ControlDenied => {
            "mqttd's configuration decides what each control token allows. Nothing was changed."
        }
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
        ErrorCode::OutputExists => "Choose another name, or remove the file first.",
        _ => return visible(&error.to_string()),
    };
    format!("{}\n  {advice}", visible(&error.to_string()))
}
