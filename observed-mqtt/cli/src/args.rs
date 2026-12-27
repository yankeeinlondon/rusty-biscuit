//! The command line, checked with the library's own validators.

use std::ffi::{OsStr, OsString};
use std::path::PathBuf;
use std::process::ExitCode;

use biscuit_terminal::output::{OutputTarget, WidthError, WidthRequest, parse_width_request};
use clap::builder::{
    NonEmptyStringValueParser, OsStringValueParser, PossibleValue, PossibleValuesParser,
    TypedValueParser,
};
use clap::error::ErrorKind;
use clap::{Args, CommandFactory as _, Parser, Subcommand, ValueEnum, ValueHint};
use clap_complete::Shell;
use clap_complete::env::Shells;
use observed_mqtt::model::{Cursor, Seq};
use observed_mqtt::profile::{ProfileId, Qos};
use observed_mqtt::time::TimeBound;
use observed_mqtt::topic::{TopicFilter, TopicName, TopicPrefix};
use observed_mqtt::wire::{PageLimit, RangeLength, SearchScope, TopicDepth, WatchCount, WatchTimeout};
use uuid::Uuid;

const EXAMPLES: &str = "\
Examples:
  mqtt connections
  mqtt history --profile venice zigbee2mqtt/kitchen --since 15m
  mqtt silent --profile venice 'zigbee2mqtt/#' --since 6h
  mqtt export --profile venice zigbee2mqtt/kitchen --since 1h --to ./kitchen.jsonl
  mqtt publish --profile venice testing/lamp --payload on --control-token-file ./lab-token

Quote a filter that contains # or +, so that the shell leaves it alone.

Exit codes:
  0  success, even when nothing was found
  1  the command failed, or was interrupted
  2  the command line is wrong; nothing was asked";

/// Query the MQTT history that a running mqttd has collected
///
/// connect, disconnect, publish, and clear-retained change something. They need
/// a control token that mqttd's configuration grants the change.
#[derive(Parser)]
#[command(name = "mqtt", bin_name = "mqtt", version, after_help = EXAMPLES)]
#[command(arg_required_else_help = true, disable_help_subcommand = true)]
pub struct Cli {
    /// The `runtime_dir` of the mqttd to ask
    ///
    /// Defaults to ~/.local/share/observed-mqtt/run, or on Windows to
    /// %LOCALAPPDATA%\observed-mqtt\run.
    #[arg(long, global = true, value_name = "DIR", env = "MQTT_RUNTIME_DIR", value_hint = ValueHint::DirPath)]
    pub runtime_dir: Option<PathBuf>,

    #[command(flatten)]
    pub output: OutputArgs,

    /// Print a script that sets up Tab completion, then exit
    #[arg(long, value_name = "SHELL", exclusive = true)]
    pub completions: Option<Shell>,

    #[command(subcommand)]
    command: Option<Command>,
}

impl Cli {
    /// The command, or `None` when only completions were asked for.
    pub fn requested(&self) -> Option<&Command> {
        match (&self.command, self.completions) {
            (None, None) => {
                Self::command().error(ErrorKind::MissingSubcommand, "a command is required").exit()
            }
            // `exclusive` covers the other options, but not a subcommand.
            (Some(_), Some(_)) => {
                let reason = "--completions cannot be used with a command";
                Self::command().error(ErrorKind::ArgumentConflict, reason).exit()
            }
            _ => {}
        }
        self.command.as_ref()
    }
}

#[derive(Args)]
pub struct OutputArgs {
    /// How to print the result. Without a terminal, `terminal` prints as `plain`
    #[arg(long, global = true, value_name = "FORMAT", default_value = "terminal", value_parser = output_target())]
    pub output: OutputTarget,

    /// How wide to print: columns, N%, auto, source, or unlimited. No effect on data formats
    #[arg(long, global = true, value_name = "WIDTH", default_value = "auto", value_parser = width)]
    pub width: WidthRequest,

    /// Show whole previews and more columns. No effect on data formats
    #[arg(short, long, global = true, action = clap::ArgAction::Count)]
    pub verbose: u8,
}

fn output_target() -> impl TypedValueParser<Value = OutputTarget> {
    let targets = OutputTarget::ALL.map(|target| {
        let value = PossibleValue::new(target.as_str());
        if target == OutputTarget::Html { value.alias("browser") } else { value }
    });
    PossibleValuesParser::new(targets).try_map(|name| name.parse::<OutputTarget>())
}

fn width(text: &str) -> Result<WidthRequest, WidthError> {
    parse_width_request(text)
}

#[derive(Subcommand)]
pub enum Command {
    /// Show whether mqttd is ready, its storage, and what it may do
    Status {
        /// Also show what became of an earlier request to change something
        #[arg(long, value_name = "ID", requires = "control_token_file")]
        request_id: Option<Uuid>,
        /// A file with a control token: the one the request was made with
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
        control_token_file: Option<PathBuf>,
    },
    /// List the configured brokers and their subscriptions
    Connections {
        #[command(flatten)]
        page: PageArgs,
    },
    /// List the topics that have stored messages
    Topics {
        #[command(flatten)]
        profile: ProfileArg,
        /// Only topics that start with this text. Not a filter: + and # are refused
        #[arg(long, value_name = "TEXT")]
        prefix: Option<TopicPrefix>,
        /// Also total the topics by this many levels below the prefix, 1 to 32
        #[arg(long, value_name = "LEVELS")]
        depth: Option<TopicDepth>,
        #[command(flatten)]
        page: PageArgs,
    },
    /// Show the latest stored message of each matching topic
    Latest {
        #[command(flatten)]
        profile: ProfileArg,
        /// An MQTT topic filter, such as 'zigbee2mqtt/#'
        filter: TopicFilter,
        #[command(flatten)]
        page: PageArgs,
    },
    /// Find messages whose topic or first 4 KiB of text contain a text
    Search {
        #[command(flatten)]
        profile: ProfileArg,
        /// The literal text to find. Upper and lower case ASCII letters match
        #[arg(value_parser = NonEmptyStringValueParser::new())]
        query: String,
        /// Search each topic's latest message, or every message in the time range
        #[arg(long, value_enum, default_value_t = ScopeArg::Latest)]
        scope: ScopeArg,
        #[command(flatten)]
        window: WindowArgs,
        #[command(flatten)]
        page: PageArgs,
    },
    /// Show the messages of one topic, newest first
    History {
        #[command(flatten)]
        profile: ProfileArg,
        /// One exact topic, without wildcards
        topic: TopicName,
        #[command(flatten)]
        window: WindowArgs,
        #[command(flatten)]
        page: PageArgs,
    },
    /// Show one message, or save its payload
    Message {
        #[command(flatten)]
        profile: ProfileArg,
        /// The message's ID, as other commands print it
        id: Seq,
        /// Show the payload as base64 from this byte on
        #[arg(long, value_name = "BYTES")]
        offset: Option<u64>,
        /// Show at most this many payload bytes as base64, 1 to 131072
        #[arg(long, value_name = "BYTES")]
        length: Option<RangeLength>,
        /// Save the whole payload, byte for byte, as a new file
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath, conflicts_with_all = ["offset", "length"])]
        save_to: Option<PathBuf>,
    },
    /// Wait for new messages
    Watch {
        #[command(flatten)]
        profile: ProfileArg,
        /// An MQTT topic filter that an accepted subscription covers
        filter: TopicFilter,
        /// Return after this many messages, 1 to 100 [default: 5]
        #[arg(long, value_name = "MESSAGES")]
        count: Option<WatchCount>,
        /// Return after this long, 1s to 30s [default: 15s]
        #[arg(long, value_name = "DURATION")]
        timeout: Option<WatchTimeout>,
        /// First return stored messages newer than this ID
        #[arg(long, value_name = "ID")]
        after_seq: Option<Seq>,
    },
    /// Count the messages that match a filter
    Stats {
        #[command(flatten)]
        profile: ProfileArg,
        /// An MQTT topic filter
        filter: TopicFilter,
        #[command(flatten)]
        window: WindowArgs,
        /// Continue from the cursor of the previous page, with the same options
        #[arg(long)]
        cursor: Option<Cursor>,
    },
    /// List known topics that sent nothing new since a time
    Silent {
        #[command(flatten)]
        profile: ProfileArg,
        /// An MQTT topic filter
        filter: TopicFilter,
        /// Start of the time range: a duration such as 6h, or an RFC 3339 time
        #[arg(long, value_name = "TIME")]
        since: TimeBound,
        /// End of the time range [default: now]
        #[arg(long, value_name = "TIME")]
        until: Option<TimeBound>,
        #[command(flatten)]
        page: PageArgs,
    },
    /// List the times when messages may have been missed
    Gaps {
        #[command(flatten)]
        profile: ProfileArg,
        /// Start of the time range: a duration such as 6h, or an RFC 3339 time [default: 1d]
        #[arg(long, value_name = "TIME")]
        since: Option<TimeBound>,
        /// End of the time range [default: now]
        #[arg(long, value_name = "TIME")]
        until: Option<TimeBound>,
        #[command(flatten)]
        page: PageArgs,
    },
    /// Save every message of one topic, with whole payloads, as a new file
    Export {
        #[command(flatten)]
        profile: ProfileArg,
        /// One exact topic, without wildcards
        topic: TopicName,
        #[command(flatten)]
        window: WindowArgs,
        /// The file to create. Its extension, .jsonl or .csv, selects the format
        #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath, value_parser = OsStringValueParser::new().try_map(ExportPath::parse))]
        to: ExportPath,
    },
    /// Connect a profile that was disconnected, or that waits to try again
    Connect {
        #[command(flatten)]
        profile: ProfileArg,
        #[command(flatten)]
        token: TokenArg,
    },
    /// Disconnect a profile until `connect` or a restart of mqttd
    ///
    /// Until then mqttd collects nothing from this broker.
    Disconnect {
        #[command(flatten)]
        profile: ProfileArg,
        #[command(flatten)]
        token: TokenArg,
    },
    /// Send one message to a broker
    Publish {
        #[command(flatten)]
        profile: ProfileArg,
        /// One exact topic, without wildcards
        topic: TopicName,
        #[command(flatten)]
        payload: PayloadArgs,
        /// 0 sends without an answer. 1 waits for the broker to acknowledge it [default: 0]
        #[arg(long, value_name = "0|1", value_parser = clap::value_parser!(i64).range(0..=1).try_map(Qos::try_from))]
        qos: Option<Qos>,
        /// Let the broker keep the message for later subscribers. Needs --confirm-topic
        #[arg(long)]
        retain: bool,
        /// The same topic again, to confirm a retained message
        #[arg(long, value_name = "TOPIC")]
        confirm_topic: Option<TopicName>,
        #[command(flatten)]
        token: TokenArg,
    },
    /// Delete the message that a broker keeps for a topic
    ///
    /// Only this one topic. The history in mqttd stays as it is.
    ClearRetained {
        #[command(flatten)]
        profile: ProfileArg,
        /// One exact topic, without wildcards
        topic: TopicName,
        /// The same topic again, to confirm
        #[arg(long, value_name = "TOPIC")]
        confirm_topic: TopicName,
        #[command(flatten)]
        token: TokenArg,
    },
    /// Print a script that sets up Tab completion
    Completions { shell: Shell },
}

#[derive(Args)]
pub struct ProfileArg {
    /// The broker's profile ID, as `mqtt connections` lists it
    #[arg(long, value_name = "ID")]
    pub profile: ProfileId,
}

#[derive(Args)]
pub struct TokenArg {
    /// A file with the control token that allows this
    #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
    pub control_token_file: PathBuf,
}

/// Where the payload comes from: exactly one of these.
#[derive(Args)]
#[group(required = true, multiple = false)]
pub struct PayloadArgs {
    /// The payload as text. Other programs on this host can see it while this runs
    #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
    pub payload: Option<String>,
    /// A file whose bytes are the payload, at most 64 KiB
    #[arg(long, value_name = "FILE", value_hint = ValueHint::FilePath)]
    pub payload_file: Option<PathBuf>,
    /// Read the payload from standard input, at most 64 KiB
    #[arg(long)]
    pub stdin: bool,
}

#[derive(Args, Clone, Copy)]
pub struct WindowArgs {
    /// Start of the time range: a duration such as 15m, or an RFC 3339 time [default: 1h]
    #[arg(long, value_name = "TIME")]
    pub since: Option<TimeBound>,
    /// End of the time range [default: now]
    #[arg(long, value_name = "TIME")]
    pub until: Option<TimeBound>,
}

#[derive(Args)]
pub struct PageArgs {
    /// Return at most this many entries, 1 to 200 [default: 50]
    #[arg(long, value_name = "ENTRIES")]
    pub limit: Option<PageLimit>,
    /// Continue from the cursor of the previous page, with the same options
    #[arg(long)]
    pub cursor: Option<Cursor>,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ScopeArg {
    Latest,
    History,
}

impl From<ScopeArg> for SearchScope {
    fn from(scope: ScopeArg) -> Self {
        match scope {
            ScopeArg::Latest => SearchScope::Latest,
            ScopeArg::History => SearchScope::History,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportFormat {
    Jsonl,
    Csv,
}

/// A file name whose extension says how to write it.
#[derive(Debug, Clone)]
pub struct ExportPath {
    pub path: PathBuf,
    pub format: ExportFormat,
}

impl ExportPath {
    fn parse(name: OsString) -> Result<Self, &'static str> {
        let path = PathBuf::from(name);
        let extension = path.extension().and_then(OsStr::to_str).map(str::to_ascii_lowercase);
        let format = match extension.as_deref() {
            Some("jsonl") => ExportFormat::Jsonl,
            Some("csv") => ExportFormat::Csv,
            _ => return Err("the file name must end in .jsonl or .csv"),
        };
        Ok(Self { path, format })
    }
}

/// Reject the command line as clap does: exit code 2, and nothing on standard
/// output.
pub fn usage_error(problem: impl std::fmt::Display) -> ! {
    Cli::command().error(ErrorKind::ValueValidation, problem).exit()
}

/// Print the script that `COMPLETE=<shell> mqtt` would.
pub fn print_completions(shell: Option<Shell>) -> ExitCode {
    let shells = Shells::builtins();
    let Some(shell) = shell.and_then(|shell| shells.completer(&shell.to_string())) else {
        usage_error("this shell is not supported");
    };
    let mut script = Vec::new();
    let written = shell.write_registration("COMPLETE", "mqtt", "mqtt", "mqtt", &mut script);
    match written.and_then(|()| crate::output::write_stdout(&script)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("mqtt: {error}");
            ExitCode::FAILURE
        }
    }
}
