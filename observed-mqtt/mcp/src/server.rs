//! The MCP session.

use std::path::PathBuf;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use observed_mqtt::ipc::Endpoint;
use observed_mqtt::model::{ControlReceipt, Status};
use observed_mqtt::secret::ControlToken;
use observed_mqtt::wire::{Call, Envelope, Operation, Request, RequestFrame, StatusQuery};
use observed_mqtt::{Client, Error, ErrorCode, locations};
use rmcp::handler::server::common::reject_cursor;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ErrorData, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, ServerInitializeError};
use rmcp::{RoleServer, ServerHandler, ServiceExt as _};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;
use tokio::io::{AsyncRead, ReadBuf};
use tokio::time::timeout;
use tokio_util::sync::CancellationToken;
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::results::{Summary, result};
use crate::tools;

/// How long to wait at the start for what the control token allows. A host may
/// not wait much longer for the session to begin.
const CAPABILITY_LIMIT: Duration = Duration::from_secs(5);

/// Serve one session, until the host closes standard input. With a token, also
/// offer the changes that the daemon allows its owner now.
///
/// ## Errors
///
/// A description for people when the session never began or ended abnormally.
pub async fn serve(
    runtime_dir: Option<PathBuf>,
    token: Option<ControlToken>,
) -> Result<(), &'static str> {
    let hung_up = CancellationToken::new();
    let mut server =
        Server { runtime_dir, hung_up: hung_up.clone(), token, offered: tools::reads().collect() };
    server.offered.extend(server.granted().await);
    let (stdin, stdout) = rmcp::transport::stdio();
    let input = Input { stdin, hung_up };
    let session = match server.serve((input, stdout)).await {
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
    token: Option<ControlToken>,
    /// Decided once, so that a host never sees a tool come or go. The daemon
    /// decides again about every call.
    offered: Vec<Operation>,
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("mqtt-mcp", env!("CARGO_PKG_VERSION")))
            .with_instructions(tools::instructions(&self.offered))
    }

    async fn list_tools(
        &self,
        request: Option<PaginatedRequestParams>,
        _: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        reject_cursor(request.as_ref())?;
        let tools = self.offered.iter().map(|operation| tools::tool(*operation)).collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        self.named(name).map(tools::tool)
    }

    async fn call_tool(
        &self,
        call: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(operation) = self.named(&call.name) else {
            return Err(ErrorData::invalid_params("this server has no such tool", None));
        };
        let arguments = Value::Object(call.arguments.unwrap_or_default());
        let started = Instant::now();
        // Dropping the call closes its connection, which ends the work in the
        // daemon and frees what it held there. A change goes on regardless, so
        // its result is still worth having.
        tokio::select! {
            answer = self.answer(operation, arguments) => Ok(answer.into()),
            () = context.ct.cancelled(), if !operation.is_control() => {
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
    fn named(&self, name: &str) -> Option<Operation> {
        self.offered.iter().copied().find(|operation| operation.mcp_name() == name)
    }

    /// The changes that the daemon allows the owner of the token. None when it
    /// cannot say: the reading tools work without a daemon, but a change is
    /// offered only when it is known to be allowed.
    async fn granted(&self) -> Vec<Operation> {
        let Some(token) = self.token.clone() else { return Vec::new() };
        let status = async {
            let frame = RequestFrame::new(StatusQuery { request_id: None }.into()).with_token(token);
            self.client()?.request::<Status>(&frame).await.outcome
        };
        let late = || Error::new(ErrorCode::DaemonUnavailable, "the daemon did not answer in time");
        match timeout(CAPABILITY_LIMIT, status).await.unwrap_or_else(|_| Err(late())) {
            Ok(status) => {
                let operations = status.capabilities.operations().iter().copied();
                operations.filter(|operation| operation.is_control()).collect()
            }
            Err(error) => {
                warn!(code = %error.code(), "no control tools are offered; restart to try again");
                Vec::new()
            }
        }
    }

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
            // Only a receipt belongs to someone. Without one, the answer must
            // not depend on the token still being valid.
            Request::Status(query) => {
                let token = query.request_id.and(self.token.clone());
                send::<Status>(&client, query.into(), token).await
            }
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
            change @ (Request::Connect(_)
            | Request::Disconnect(_)
            | Request::Publish(_)
            | Request::ClearRetained(_)) => {
                send::<ControlReceipt>(&client, change, self.token.clone()).await
            }
        }
    }

    fn client(&self) -> Result<Client, Error> {
        let runtime_dir = match &self.runtime_dir {
            Some(runtime_dir) => runtime_dir.clone(),
            None => locations::runtime_dir().ok_or_else(|| {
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
    send::<Q::Output>(client, query.into(), None).await
}

async fn send<T>(client: &Client, request: Request, token: Option<ControlToken>) -> CallToolResult
where
    T: Serialize + DeserializeOwned + Summary,
{
    let frame = RequestFrame { control_token: token, ..RequestFrame::new(request) };
    let started = Instant::now();
    let reply = client.request::<T>(&frame).await;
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
