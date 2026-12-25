//! Turning a command into requests, and its replies into one result.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use mqtt::ipc::Endpoint;
use mqtt::time::{TimeBound, TimeWindow, Timestamp};
use mqtt::wire::{
    Answer, Call, ConnectionsQuery, Envelope, ExportQuery, GapsQuery, HistoryQuery, LatestQuery,
    MessageQuery, Request, RequestFrame, SearchQuery, SearchScope, SilentQuery, StatsQuery,
    StatusQuery, TopicsQuery, WatchQuery,
};
use mqtt::{Client, Error, ErrorCode, ErrorDetail};
use serde::Serialize;
use uuid::Uuid;

use crate::args::{Command, ExportPath, WindowArgs};
use crate::export;
use crate::output::{Present, Printer};

/// What a command line asks for, checked as far as is possible without a
/// daemon.
pub enum Plan {
    Ask(Request),
    Export(ExportQuery, ExportPath),
    Save(MessageQuery, PathBuf),
}

/// An argument that cannot be used, named as the user wrote it.
pub type UsageError = String;

impl Plan {
    pub fn new(command: &Command) -> Result<Self, UsageError> {
        let request = match command {
            Command::Status => StatusQuery { request_id: None }.into(),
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
            Command::Completions { .. } => unreachable!("main prints completions"),
        };
        Request::validate(&request).map_err(|error| as_written(&error))?;
        Ok(Self::Ask(request))
    }

    pub async fn run(self, runtime_dir: Option<&Path>, printer: &Printer) -> ExitCode {
        let caller = Caller { id: Uuid::new_v4(), client: client(runtime_dir) };
        match self {
            Self::Export(query, to) => {
                printer.print(&caller.conclude(export::export(&caller, query, &to).await))
            }
            Self::Save(query, path) => {
                printer.print(&caller.conclude(export::save(&caller, query, &path).await))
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
        None => Endpoint::default_runtime_dir().ok_or_else(|| {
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
    async fn ask<Q: Call + Into<Request>>(&self, query: Q) -> Envelope<Q::Output> {
        match &self.client {
            Ok(client) => {
                let request = query.into();
                client.request(&RequestFrame { request_id: self.id, request, control_token: None }).await
            }
            Err(error) => self.conclude(Err(error.clone())),
        }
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
