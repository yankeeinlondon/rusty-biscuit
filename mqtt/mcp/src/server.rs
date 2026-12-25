//! The MCP session.

use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Instant;

use mqtt::ipc::Endpoint;
use mqtt::wire::{Call, Envelope, Operation, Request, RequestFrame};
use mqtt::{Client, Error, ErrorCode};
use rmcp::handler::server::common::reject_cursor;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ErrorData, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, ServerInitializeError};
use rmcp::{RoleServer, ServerHandler, ServiceExt as _};
use serde::Serialize;
use serde_json::Value;
use tokio::io::{AsyncRead, ReadBuf};
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::results::{Summary, result};
use crate::tools;

/// Serve one session, until the host closes standard input.
///
/// ## Errors
///
/// A description for people when the session never began or ended abnormally.
pub async fn serve(runtime_dir: Option<PathBuf>) -> Result<(), &'static str> {
    let hung_up = CancellationToken::new();
    let (stdin, stdout) = rmcp::transport::stdio();
    let input = Input { stdin, hung_up: hung_up.clone() };
    let session = match (Server { runtime_dir, hung_up }).serve((input, stdout)).await {
        Ok(session) => session,
        Err(ServerInitializeError::ConnectionClosed(_)) => return Ok(()),
        // The error itself can hold what the host sent.
        Err(_) => return Err("the host did not begin an MCP session"),
    };
    info!("session started");
    session.waiting().await.map_err(|_| "the session ended abnormally")?;
    info!("session ended");
    Ok(())
}

/// Standard input, which says when the host has closed it. The MCP library
/// lets running calls finish for some seconds after that, which is right for a
/// query but would only keep a watch waiting for nobody.
struct Input<R> {
    stdin: R,
    hung_up: CancellationToken,
}

impl<R: AsyncRead + Unpin> AsyncRead for Input<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let before = buffer.filled().len();
        let read = Pin::new(&mut self.stdin).poll_read(context, buffer);
        let ended = match &read {
            Poll::Ready(Ok(())) => buffer.remaining() > 0 && buffer.filled().len() == before,
            Poll::Ready(Err(_)) => true,
            Poll::Pending => false,
        };
        if ended {
            self.hung_up.cancel();
        }
        read
    }
}

struct Server {
    runtime_dir: Option<PathBuf>,
    hung_up: CancellationToken,
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("mqtt-mcp", env!("CARGO_PKG_VERSION")))
            .with_instructions(tools::INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        reject_cursor(request.as_ref())?;
        Ok(ListToolsResult::with_all_items(tools::list().to_vec()))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        tools::list().iter().find(|tool| tool.name == name).cloned()
    }

    async fn call_tool(
        &self,
        call: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(operation) = tools::named(&call.name) else {
            return Err(ErrorData::invalid_params("this server has no such tool", None));
        };
        let arguments = Value::Object(call.arguments.unwrap_or_default());
        let started = Instant::now();
        // Dropping the call closes its connection, which ends the work in the
        // daemon and frees what it held there.
        tokio::select! {
            answer = self.answer(operation, arguments) => Ok(answer.into()),
            () = context.ct.cancelled() => {
                debug!(tool = operation.mcp_name(), ms = millis(started), "cancelled");
                Err(ErrorData::internal_error("the call was cancelled", None))
            }
            () = self.hung_up.cancelled(), if operation == Operation::Watch => {
                Err(ErrorData::internal_error("the session ended", None))
            }
        }
    }
}

impl Server {
    async fn answer(&self, operation: Operation, arguments: Value) -> CallToolResult {
        let request = match Request::from_arguments(operation, arguments) {
            Ok(request) => request,
            Err(error) => return refuse(operation, error),
        };
        let client = match self.client() {
            Ok(client) => client,
            Err(error) => return refuse(operation, error),
        };
        match request {
            Request::Status(query) => ask(&client, query).await,
            Request::Connections(query) => ask(&client, query).await,
            Request::Topics(query) => ask(&client, query).await,
            Request::Latest(query) => ask(&client, query).await,
            Request::Search(query) => ask(&client, query).await,
            Request::History(query) => ask(&client, query).await,
            Request::Message(query) => ask(&client, query).await,
            Request::Watch(query) => ask(&client, query).await,
            Request::Stats(query) => ask(&client, query).await,
            Request::Silent(query) => ask(&client, query).await,
            Request::Gaps(query) => ask(&client, query).await,
            Request::Export(query) => ask(&client, query).await,
            Request::Connect(_)
            | Request::Disconnect(_)
            | Request::Publish(_)
            | Request::ClearRetained(_) => unreachable!("control operations are not offered"),
        }
    }

    fn client(&self) -> Result<Client, Error> {
        let runtime_dir = match &self.runtime_dir {
            Some(runtime_dir) => runtime_dir.clone(),
            None => Endpoint::default_runtime_dir().ok_or_else(|| {
                let message = "this server was not told a runtime directory";
                Error::new(ErrorCode::DaemonUnavailable, message)
            })?,
        };
        Ok(Client::new(Endpoint::new(&runtime_dir)?))
    }
}

async fn ask<Q>(client: &Client, query: Q) -> CallToolResult
where
    Q: Call + Into<Request>,
    Q::Output: Serialize + Summary,
{
    let frame = RequestFrame::new(query.into());
    let started = Instant::now();
    let reply = client.request::<Q::Output>(&frame).await;
    conclude(frame.request.operation(), started, &reply)
}

/// A call that never reached the daemon.
fn refuse(operation: Operation, error: Error) -> CallToolResult {
    let reply = Envelope::<()> { request_id: Uuid::new_v4(), outcome: Err(error), warnings: Vec::new() };
    conclude(operation, Instant::now(), &reply)
}

fn conclude<T: Serialize + Summary>(
    operation: Operation,
    started: Instant,
    reply: &Envelope<T>,
) -> CallToolResult {
    let (tool, id, ms) = (operation.mcp_name(), reply.request_id, millis(started));
    match &reply.outcome {
        Ok(_) => debug!(tool, %id, ms, "answered"),
        Err(error) => warn!(tool, %id, ms, code = %error.code(), "failed"),
    }
    result(reply)
}

fn millis(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}
