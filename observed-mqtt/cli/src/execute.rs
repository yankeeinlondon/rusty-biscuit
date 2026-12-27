//! Turning a command into requests, and its replies into one result.

use std::fs::File;
use std::io::{self, Read as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use observed_mqtt::control::policy::read_token;
use observed_mqtt::ipc::Endpoint;
use observed_mqtt::model::ControlReceipt;
use observed_mqtt::secret::{ControlToken, Redacted};
use observed_mqtt::time::{TimeBound, TimeWindow, Timestamp};
use observed_mqtt::wire::{
    Answer, Call, ClearRetainedRequest, ConnectionsQuery, Envelope, ExportQuery, GapsQuery,
    HistoryQuery, LatestQuery, MAX_PUBLISH_BYTES, MessageQuery, PublishRequest, Request, RequestFrame,
    SearchQuery, SearchScope, SessionRequest, SilentQuery, StatsQuery, StatusQuery, TopicsQuery,
    WatchQuery,
};
use observed_mqtt::{Client, Error, ErrorCode, ErrorDetail, locations};
use serde::Serialize;
use serde::de::DeserializeOwned;
use uuid::Uuid;

use crate::args::{Command, ExportPath, PayloadArgs, WindowArgs};
use crate::export;
use crate::output::{Present, Printer};

/// What a command line asks for, checked as far as is possible without a
/// daemon.
pub enum Plan {
    Ask(Request),
    /// Ask as the owner of a control token.
    AskAs(ControlToken, Request),
    Export(ExportQuery, ExportPath),
    Save(MessageQuery, PathBuf),
}

/// An argument that cannot be used, named as the user wrote it.
pub type UsageError = String;

impl Plan {
    pub fn new(command: &Command) -> Result<Self, UsageError> {
        let mut token_file = None;
        let request = match command {
            Command::Status { request_id, control_token_file } => {
                token_file = control_token_file.as_deref();
                StatusQuery { request_id: *request_id }.into()
            }
            Command::Connections { page } => {
                ConnectionsQuery { limit: page.limit, cursor: page.cursor.clone() }.into()
            }
            Command::Topics { profile, prefix, depth, page } => TopicsQuery {
                profile: profile.profile.clone(),
                prefix: prefix.clone(),
                depth: *depth,
                limit: page.limit,
                cursor: page.cursor.clone(),
            }
            .into(),
            Command::Latest { profile, filter, page } => LatestQuery {
                profile: profile.profile.clone(),
                filter: filter.clone(),
                limit: page.limit,
                cursor: page.cursor.clone(),
            }
            .into(),
            Command::Search { profile, query, scope, window, page } => {
                let scope = SearchScope::from(*scope);
                if scope == SearchScope::History && page.cursor.is_none() {
                    check(*window)?;
                }
                SearchQuery {
                    profile: profile.profile.clone(),
                    query: query.clone(),
                    scope: Some(scope),
                    since: window.since,
                    until: window.until,
                    limit: page.limit,
                    cursor: page.cursor.clone(),
                }
                .into()
            }
            Command::History { profile, topic, window, page } => {
                if page.cursor.is_none() {
                    check(*window)?;
                }
                HistoryQuery {
                    profile: profile.profile.clone(),
                    topic: topic.clone(),
                    since: window.since,
                    until: window.until,
                    limit: page.limit,
                    cursor: page.cursor.clone(),
                }
                .into()
            }
            Command::Message { profile, id, offset, length, save_to } => {
                let query = MessageQuery {
                    profile: profile.profile.clone(),
                    id: *id,
                    offset: *offset,
                    length: *length,
                };
                if let Some(path) = save_to {
                    return Ok(Self::Save(query, path.clone()));
                }
                query.into()
            }
            Command::Watch { profile, filter, count, timeout, after_seq } => WatchQuery {
                profile: profile.profile.clone(),
                filter: filter.clone(),
                count: *count,
                timeout: *timeout,
                after_seq: *after_seq,
            }
            .into(),
            Command::Stats { profile, filter, window, cursor } => {
                if cursor.is_none() {
                    check(*window)?;
                }
                StatsQuery {
                    profile: profile.profile.clone(),
                    filter: filter.clone(),
                    since: window.since,
                    until: window.until,
                    cursor: cursor.clone(),
                }
                .into()
            }
            Command::Silent { profile, filter, since, until, page } => {
                if page.cursor.is_none() {
                    check(WindowArgs { since: Some(*since), until: *until })?;
                }
                SilentQuery {
                    profile: profile.profile.clone(),
                    filter: filter.clone(),
                    since: *since,
                    until: *until,
                    limit: page.limit,
                    cursor: page.cursor.clone(),
                }
                .into()
            }
            Command::Gaps { profile, since, until, page } => {
                if page.cursor.is_none() {
                    check(WindowArgs { since: *since, until: *until })?;
                }
                GapsQuery {
                    profile: profile.profile.clone(),
                    since: *since,
                    until: *until,
                    limit: page.limit,
                    cursor: page.cursor.clone(),
                }
                .into()
            }
            Command::Export { profile, topic, window, to } => {
                check(*window)?;
                let query = ExportQuery {
                    profile: profile.profile.clone(),
                    topic: topic.clone(),
                    since: window.since,
                    until: window.until,
                    limit: None,
                    cursor: None,
                };
                return Ok(Self::Export(query, to.clone()));
            }
            Command::Connect { profile, token } => {
                token_file = Some(&token.control_token_file);
                Request::Connect(SessionRequest { profile: profile.profile.clone() })
            }
            Command::Disconnect { profile, token } => {
                token_file = Some(&token.control_token_file);
                Request::Disconnect(SessionRequest { profile: profile.profile.clone() })
            }
            Command::Publish { profile, topic, payload, qos, retain, confirm_topic, token } => {
                token_file = Some(&token.control_token_file);
                Request::Publish(PublishRequest {
                    profile: profile.profile.clone(),
                    topic: topic.clone(),
                    payload: payload.payload.clone().map(Redacted::new),
                    payload_b64: read_payload(payload)?,
                    qos: *qos,
                    retain: retain.then_some(true),
                    confirm_topic: confirm_topic.clone(),
                })
            }
            Command::ClearRetained { profile, topic, confirm_topic, token } => {
                token_file = Some(&token.control_token_file);
                Request::ClearRetained(ClearRetainedRequest {
                    profile: profile.profile.clone(),
                    topic: topic.clone(),
                    confirm_topic: confirm_topic.clone(),
                })
            }
            Command::Completions { .. } => unreachable!("main prints completions"),
        };
        Request::validate(&request).map_err(|error| as_written(&error))?;
        let Some(path) = token_file else { return Ok(Self::Ask(request)) };
        let token = read_token(path).map_err(|violation| format!("--control-token-file {violation}"))?;
        Ok(Self::AskAs(token, request))
    }

    /// The failure to report when the user interrupts this. It has the ID of a
    /// request that may have changed something.
    pub fn interruption(&self, id: Uuid) -> Error {
        match self {
            Self::AskAs(_, Request::Publish(_) | Request::ClearRetained(_)) => Error::publish_unknown(id),
            Self::AskAs(_, request) if request.operation().is_control() => {
                let message = "interrupted; the change may have been made all the same";
                Error::new(ErrorCode::RequestCanceled, message)
                    .with_detail(ErrorDetail::Receipt { request_id: id })
            }
            _ => Error::new(ErrorCode::RequestCanceled, "interrupted before there was a result"),
        }
    }

    /// `id` names every request that this sends.
    pub async fn run(self, id: Uuid, runtime_dir: Option<&Path>, printer: &Printer) -> ExitCode {
        let caller = Caller { id, client: client(runtime_dir) };
        match self {
            Self::Export(query, to) => {
                printer.print(&caller.conclude(export::export(&caller, query, &to).await))
            }
            Self::Save(query, path) => {
                printer.print(&caller.conclude(export::save(&caller, query, &path).await))
            }
            Self::AskAs(token, Request::Status(query)) => {
                let looked_up = query.request_id.is_some();
                let reply = caller.send::<observed_mqtt::model::Status>(query.into(), Some(token)).await;
                let code = printer.print(&reply);
                if looked_up && reply.outcome.is_ok_and(|status| status.receipt.is_none()) {
                    printer.remark(
                        "There is no such request of this token's owner on record. It never reached mqttd, \
                         its record has expired, or another token made it.",
                    );
                }
                code
            }
            Self::AskAs(token, change) => {
                let reply = caller.send::<ControlReceipt>(change, Some(token)).await;
                let code = printer.print(&reply);
                // An unclear outcome names the ID already.
                if reply.outcome.is_err_and(|error| error.code() != ErrorCode::PublishUnknown) {
                    printer.remark(&format!("Request ID: {id}"));
                }
                code
            }
            Self::Ask(request) => match request {
                Request::Status(query) => caller.show(query, printer).await,
                Request::Connections(query) => caller.show(query, printer).await,
                Request::Topics(query) => caller.show(query, printer).await,
                Request::Latest(query) => caller.show(query, printer).await,
                Request::Search(query) => caller.show(query, printer).await,
                Request::History(query) => caller.show(query, printer).await,
                Request::Message(query) => caller.show(query, printer).await,
                Request::Watch(query) => caller.show(query, printer).await,
                Request::Stats(query) => caller.show(query, printer).await,
                Request::Silent(query) => caller.show(query, printer).await,
                Request::Gaps(query) => caller.show(query, printer).await,
                Request::Export(_)
                | Request::Connect(_)
                | Request::Disconnect(_)
                | Request::Publish(_)
                | Request::ClearRetained(_) => unreachable!("no command asks for this directly"),
            },
        }
    }
}

/// The payload that a file or standard input holds, if it is to come from there.
fn read_payload(source: &PayloadArgs) -> Result<Option<Redacted>, UsageError> {
    let (name, read) = match &source.payload_file {
        Some(path) => ("--payload-file", File::open(path).and_then(read_limited)),
        None if source.stdin => ("--stdin", read_limited(io::stdin())),
        None => return Ok(None),
    };
    let bytes = read.map_err(|error| format!("{name} cannot be read: {}", error.kind()))?;
    if bytes.len() > MAX_PUBLISH_BYTES {
        return Err(format!("{name} holds more than {MAX_PUBLISH_BYTES} bytes"));
    }
    Ok(Some(Redacted::new(STANDARD.encode(bytes))))
}

/// Everything, or enough to see that it is too much.
fn read_limited(source: impl io::Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    source.take(MAX_PUBLISH_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Refuse a window that is empty now. With a cursor this does not apply: the
/// first page fixed the window, however far the clock has moved since.
fn check(window: WindowArgs) -> Result<(), UsageError> {
    let Some(since) = window.since else { return Ok(()) };
    let resolved = TimeWindow::resolve(since, window.until, Timestamp::now());
    resolved.map(drop).map_err(|violation| match window.until {
        Some(TimeBound::Ago(_) | TimeBound::At(_)) => format!("--until {violation}"),
        None => "--since must be in the past".to_string(),
    })
}

/// A broken rule about `args.since`, told as one about `--since`.
fn as_written(error: &Error) -> UsageError {
    match error.detail() {
        Some(ErrorDetail::Request { field: Some(field), violation }) => {
            let field = field.trim_start_matches("args.").replace('_', "-");
            format!("--{field} {violation}")
        }
        _ => error.message().to_string(),
    }
}

fn client(runtime_dir: Option<&Path>) -> Result<Client, Error> {
    let runtime_dir = match runtime_dir {
        Some(runtime_dir) => runtime_dir.to_path_buf(),
        None => locations::runtime_dir().ok_or_else(|| {
            let message = "name the runtime directory with --runtime-dir";
            Error::new(ErrorCode::DaemonUnavailable, message)
        })?,
    };
    Ok(Client::new(Endpoint::new(&runtime_dir)?))
}

/// One command's conversation with the daemon. Every request in it carries the
/// ID that the result reports.
pub struct Caller {
    id: Uuid,
    client: Result<Client, Error>,
}

impl Caller {
    async fn send<T: DeserializeOwned>(
        &self,
        request: Request,
        control_token: Option<ControlToken>,
    ) -> Envelope<T> {
        match &self.client {
            Ok(client) => {
                client.request(&RequestFrame { request_id: self.id, request, control_token }).await
            }
            Err(error) => self.conclude(Err(error.clone())),
        }
    }

    async fn ask<Q: Call + Into<Request>>(&self, query: Q) -> Envelope<Q::Output> {
        self.send(query.into(), None).await
    }

    pub async fn answer<Q: Call + Into<Request>>(&self, query: Q) -> Result<Answer<Q::Output>, Error> {
        let reply = self.ask(query).await;
        reply.outcome.map(|data| Answer { data, warnings: reply.warnings })
    }

    async fn show<Q>(&self, query: Q, printer: &Printer) -> ExitCode
    where
        Q: Call + Into<Request>,
        Q::Output: Present + Serialize,
    {
        printer.print(&self.ask(query).await)
    }

    fn conclude<T>(&self, outcome: Result<Answer<T>, Error>) -> Envelope<T> {
        let (outcome, warnings) = match outcome {
            Ok(answer) => (Ok(answer.data), answer.warnings),
            Err(error) => (Err(error), Vec::new()),
        };
        Envelope { request_id: self.id, outcome, warnings }
    }
}
