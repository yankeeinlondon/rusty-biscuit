//! The MCP session.

use std::path::PathBuf;
use std::time::Instant;

use observed_mqtt::ipc::Endpoint;
use observed_mqtt::model::ControlReceipt;
use observed_mqtt::wire::{Call, Envelope, Operation, Request, RequestFrame, RequestOrigin};
use observed_mqtt::{ApprovalProblem, Client, Error, ErrorCode, Violation, locations};
use rmcp::handler::server::common::reject_cursor;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ErrorData, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
};
use rmcp::service::{RequestContext, ServerInitializeError};
use rmcp::{RoleServer, ServerHandler, ServiceExt as _};
use serde::Serialize;
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncWrite};
use tracing::{debug, info, warn};
use uuid::Uuid;

use crate::input::{Host, Input};
use crate::results::{Summary, result};
use crate::{approval, tools};

/// What was decided when the server was started.
pub struct Settings {
    pub runtime_dir: Option<PathBuf>,
    /// Whether an agent may ask the user for a change.
    pub allow_control: bool,
}

/// Serve one session on the standard streams, until the host closes standard
/// input.
///
/// ## Errors
///
/// A description for people when the session never began or ended abnormally.
pub async fn serve(settings: Settings) -> Result<(), &'static str> {
    let (stdin, stdout) = rmcp::transport::stdio();
    serve_on(settings, stdin, stdout).await
}

async fn serve_on(
    settings: Settings,
    input: impl AsyncRead + Send + Unpin + 'static,
    output: impl AsyncWrite + Send + Unpin + 'static,
) -> Result<(), &'static str> {
    let host = Host::default();
    let input = Input::new(input, host.clone());
    let session = match (Server { settings, host }).serve((input, output)).await {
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

struct Server {
    settings: Settings,
    host: Host,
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
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        reject_cursor(request.as_ref())?;
        let changes = self.settings.allow_control && approval::is_possible(&context);
        let tools = tools::offered(changes).map(tools::tool).collect();
        Ok(ListToolsResult::with_all_items(tools))
    }

    fn get_tool(&self, name: &str) -> Option<Tool> {
        tools::named(name, self.settings.allow_control).map(tools::tool)
    }

    async fn call_tool(
        &self,
        call: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let Some(operation) = tools::named(&call.name, self.settings.allow_control) else {
            return Err(ErrorData::invalid_params("this server has no such tool", None));
        };
        let arguments = Value::Object(call.arguments.unwrap_or_default());
        if operation.is_mutation() {
            return Ok(self.change(operation, arguments, &context).await.into());
        }
        let started = Instant::now();
        // Dropping the call closes its connection, which ends the work in the
        // daemon and frees what it held there.
        tokio::select! {
            answer = self.answer(operation, arguments) => Ok(answer.into()),
            () = context.ct.cancelled() => {
                debug!(tool = operation.mcp_name(), ms = millis(started), "cancelled");
                Err(ErrorData::internal_error("the call was cancelled", None))
            }
            () = self.host.hung_up.cancelled(), if operation == Operation::Watch => {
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
            // `change` handles those that an agent may ask for.
            Request::ConfigIdentity(_)
            | Request::Reload(_)
            | Request::Connect(_)
            | Request::Disconnect(_)
            | Request::Publish(_)
            | Request::ClearRetained(_) => {
                refuse(operation, Error::request(Some("op"), Violation::UnknownVariant))
            }
        }
    }

    /// Ask the user, and then the daemon. Without the user's approval, the daemon
    /// is not even contacted.
    async fn change(
        &self,
        operation: Operation,
        arguments: Value,
        context: &RequestContext<RoleServer>,
    ) -> CallToolResult {
        let request = match Request::from_arguments(operation, arguments) {
            Ok(request) => request,
            Err(error) => return refuse(operation, error),
        };
        // The user approves this value, and exactly this value is sent.
        let frame = RequestFrame::new(request).from_origin(RequestOrigin::Mcp);
        let mut approved = approval::ask(&frame.request, context, &self.host).await;
        if self.host.hung_up.is_cancelled() {
            approved = Err(ApprovalProblem::Disconnected);
        } else if context.ct.is_cancelled() {
            approved = Err(ApprovalProblem::Canceled);
        }
        if let Err(problem) = approved {
            return refuse(operation, Error::approval(problem));
        }
        let client = match self.client() {
            Ok(client) => client,
            Err(error) => return refuse(operation, error),
        };
        // From here on nothing takes the change back, so the call waits for its
        // outcome even when it is cancelled.
        let started = Instant::now();
        conclude(operation, started, &client.request::<ControlReceipt>(&frame).await)
    }

    fn client(&self) -> Result<Client, Error> {
        let runtime_dir = match &self.settings.runtime_dir {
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
    let frame = RequestFrame::new(query.into()).from_origin(RequestOrigin::Mcp);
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

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use observed_mqtt::ipc::Endpoint;
    use rmcp::model::{
        CancelledNotificationParam, ClientConfig, ElicitRequestParams, ElicitResult, ElicitationCapability,
    };
    use rmcp::service::NotificationContext;
    use rmcp::{ClientHandler, RoleClient};
    use serde_json::json;

    use super::*;

    /// A host whose user never answers.
    #[derive(Clone, Default)]
    struct Absent {
        closed: Arc<Mutex<usize>>,
    }

    impl ClientHandler for Absent {
        fn get_info(&self) -> ClientConfig {
            let mut info = ClientConfig::default();
            info.capabilities.elicitation = Some(ElicitationCapability::new());
            info
        }

        async fn create_elicitation(
            &self,
            _: ElicitRequestParams,
            _: RequestContext<RoleClient>,
        ) -> Result<ElicitResult, ErrorData> {
            std::future::pending().await
        }

        async fn on_cancelled(&self, _: CancelledNotificationParam, _: NotificationContext<RoleClient>) {
            *self.closed.lock().unwrap() += 1;
        }
    }

    /// Time passes only when nothing else is left to do, so this takes no two
    /// minutes.
    #[tokio::test(start_paused = true)]
    async fn a_form_without_an_answer_expires_after_two_minutes() {
        let dir = tempfile::tempdir().unwrap();
        let runtime_dir = dir.path().join("run");
        // Without a daemon that listens, contacting it would be another error.
        let _claim = Endpoint::new(&runtime_dir).unwrap().claim().unwrap();
        let (near, far) = tokio::io::duplex(1 << 16);
        let (input, output) = tokio::io::split(far);
        let settings = Settings { runtime_dir: Some(runtime_dir), allow_control: true };
        let server = tokio::spawn(serve_on(settings, input, output));
        let user = Absent::default();
        let client = user.clone().serve(near).await.unwrap();
        let started = tokio::time::Instant::now();
        let arguments = json!({ "profile": "venice" });
        let call = CallToolRequestParams::new("mqtt_disconnect")
            .with_arguments(arguments.as_object().unwrap().clone());
        let result = client.call_tool(call).await.unwrap();
        let waited = started.elapsed();
        assert!((Duration::from_secs(120)..Duration::from_secs(121)).contains(&waited), "{waited:?}");
        let error = &result.structured_content.unwrap()["error"];
        assert_eq!(error["detail"], json!({ "kind": "approval", "problem": "timeout" }));
        assert_eq!(*user.closed.lock().unwrap(), 1, "the host is told to close the form");
        client.cancel().await.unwrap();
        server.await.unwrap().unwrap();
    }
}
