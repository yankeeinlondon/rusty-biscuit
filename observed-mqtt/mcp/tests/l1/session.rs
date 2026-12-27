//! `mqtt-mcp` as an MCP host runs it: a child process with piped standard
//! streams.

use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use rmcp::ClientHandler;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{ClientLifecycleMode, ClientServiceExt as _, RoleClient, RunningService, ServiceError};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader, DuplexStream, Lines};
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::task::JoinHandle;

/// How long any one step may take. Far above what each needs.
pub const LIMIT: Duration = Duration::from_secs(20);

/// Wait for `work`, but not forever.
pub async fn within<T>(what: &str, work: impl Future<Output = T>) -> T {
    tokio::time::timeout(LIMIT, work).await.unwrap_or_else(|_| panic!("timed out: {what}"))
}

/// `mqtt-mcp` with none of the caller's settings, logging all it ever does.
pub fn command(runtime_dir: &Path) -> Command {
    let mut command = Command::new(biscuit_test_harness::bin_exe!("mqtt-mcp"));
    command
        .env_remove("MQTT_RUNTIME_DIR")
        .current_dir(std::env::temp_dir())
        .arg("--runtime-dir")
        .arg(runtime_dir)
        .args(["--log-level", "debug"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    command
}

/// What the program left behind.
#[derive(Debug)]
pub struct Ended {
    pub code: Option<i32>,
    pub stderr: String,
}

/// A line of standard output, which must be a protocol frame.
fn frame(line: &str) -> Value {
    let value: Value = serde_json::from_str(line).unwrap_or_else(|_| panic!("not a protocol frame: {line:?}"));
    assert_eq!(value["jsonrpc"], "2.0", "not a protocol frame: {line:?}");
    value
}

/// A session of the MCP library's own client. Every line of standard output is
/// checked on its way there.
pub struct Session<H: ClientHandler = ()> {
    pub client: RunningService<RoleClient, H>,
    child: Child,
    relay: JoinHandle<()>,
    stderr: JoinHandle<String>,
}

impl Session {
    pub async fn start(runtime_dir: &Path) -> Self {
        Self::with((), command(runtime_dir), ClientLifecycleMode::Initialize).await
    }
}

impl<H: ClientHandler> Session<H> {
    /// A session with a host that may allow changes.
    pub async fn with_control(runtime_dir: &Path, host: H) -> Self {
        let mut command = command(runtime_dir);
        command.arg("--allow-control");
        Self::with(host, command, ClientLifecycleMode::Initialize).await
    }

    pub async fn with(host: H, mut command: Command, lifecycle: ClientLifecycleMode) -> Self {
        let mut child = command.spawn().unwrap();
        let stdout = child.stdout.take().unwrap();
        let (near, far) = tokio::io::duplex(1 << 20);
        let relay = tokio::spawn(relay(stdout, far));
        let stderr = tokio::spawn(collect(child.stderr.take().unwrap()));
        let transport = (near, child.stdin.take().unwrap());
        let client = within("the handshake", host.serve_with_lifecycle(transport, lifecycle)).await.unwrap();
        Self { client, child, relay, stderr }
    }

    pub async fn try_call(&self, tool: &str, arguments: Value) -> Result<CallToolResult, ServiceError> {
        within(tool, self.client.call_tool(params(tool, arguments))).await
    }

    /// Call a tool and check what holds for every result. Returns the
    /// structured content and the text beside it.
    pub async fn call(&self, tool: &str, arguments: Value) -> (Value, String) {
        let result = self.try_call(tool, arguments).await.unwrap();
        checked(serde_json::to_value(result).unwrap())
    }

    /// Close standard input, as a host does to end a session.
    pub async fn end(self) -> Ended {
        within("closing", self.client.cancel()).await.unwrap();
        let mut child = self.child;
        let status = within("the program to end", child.wait()).await.unwrap();
        within("the end of standard output", self.relay).await.unwrap();
        Ended { code: status.code(), stderr: self.stderr.await.unwrap() }
    }

    /// End the program without warning, as a crashing host might.
    pub async fn kill(mut self) {
        self.child.kill().await.unwrap();
        self.relay.await.unwrap();
    }
}

pub fn params(tool: &str, arguments: Value) -> CallToolRequestParams {
    let Value::Object(arguments) = arguments else { panic!("arguments are an object") };
    CallToolRequestParams::new(tool.to_string()).with_arguments(arguments)
}

/// Check a `tools/call` result and take it apart.
pub fn checked(result: Value) -> (Value, String) {
    let value = result["structuredContent"].clone();
    assert_eq!(value["version"], 2, "{result:#}");
    assert_eq!(result["isError"], json!(value["ok"] == false), "{result:#}");
    let content = result["content"].as_array().unwrap();
    assert_eq!((content.len(), &content[0]["type"]), (1, &json!("text")), "{result:#}");
    let text = content[0]["text"].as_str().unwrap().to_string();
    assert!(!text.is_empty() && text.chars().count() <= 1001, "{text:?}");
    assert!(!text.contains(char::is_control), "{text:?}");
    (value, text)
}

async fn relay(stdout: ChildStdout, mut client: DuplexStream) {
    let mut lines = BufReader::new(stdout).lines();
    while let Some(line) = lines.next_line().await.unwrap() {
        frame(&line);
        // The client may already have left.
        let _ = client.write_all(format!("{line}\n").as_bytes()).await;
    }
}

async fn collect(mut stderr: tokio::process::ChildStderr) -> String {
    let mut text = String::new();
    stderr.read_to_string(&mut text).await.unwrap();
    text
}

/// A session spoken line by line, for what a well-behaved client cannot say.
pub struct Wire {
    stdin: Option<ChildStdin>,
    stdout: Lines<BufReader<ChildStdout>>,
    child: Child,
    stderr: JoinHandle<String>,
}

impl Wire {
    /// Start the program and say nothing yet.
    pub fn open(runtime_dir: &Path) -> Self {
        Self::spawn(command(runtime_dir))
    }

    fn spawn(mut command: Command) -> Self {
        let mut child = command.spawn().unwrap();
        Self {
            stdin: child.stdin.take(),
            stdout: BufReader::new(child.stdout.take().unwrap()).lines(),
            stderr: tokio::spawn(collect(child.stderr.take().unwrap())),
            child,
        }
    }

    /// Start the program and complete the handshake.
    pub async fn start(runtime_dir: &Path) -> (Self, Value) {
        Self::open(runtime_dir).greet(json!({})).await
    }

    /// Start a program that may ask for changes, as a host that can show a form.
    pub async fn with_control(runtime_dir: &Path) -> Self {
        let mut command = command(runtime_dir);
        command.arg("--allow-control");
        Self::spawn(command).greet(json!({ "elicitation": {} })).await.0
    }

    pub async fn greet(mut self, capabilities: Value) -> (Self, Value) {
        let wire = &mut self;
        let parameters = json!({
            "protocolVersion": "2025-11-25", "capabilities": capabilities,
            "clientInfo": { "name": "test", "version": "0" },
        });
        wire.request(json!(0), "initialize", parameters).await;
        let welcome = wire.next().await;
        wire.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }).to_string()).await;
        (self, welcome)
    }

    pub async fn send(&mut self, line: &str) {
        let stdin = self.stdin.as_mut().unwrap();
        stdin.write_all(format!("{line}\n").as_bytes()).await.unwrap();
        stdin.flush().await.unwrap();
    }

    pub async fn request(&mut self, id: Value, method: &str, parameters: Value) {
        let request = json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": parameters });
        self.send(&request.to_string()).await;
    }

    pub async fn call(&mut self, id: i64, tool: &str, arguments: Value) {
        self.request(json!(id), "tools/call", json!({ "name": tool, "arguments": arguments })).await;
    }

    /// The next frame the program sends.
    pub async fn next(&mut self) -> Value {
        frame(&within("a frame", self.stdout.next_line()).await.unwrap().expect("the program ended"))
    }

    /// Close standard input. Returns the frames that were still to come.
    pub async fn end(mut self) -> (Vec<Value>, Ended) {
        drop(self.stdin.take());
        let mut frames = Vec::new();
        while let Some(line) = within("the end of standard output", self.stdout.next_line()).await.unwrap() {
            frames.push(frame(&line));
        }
        let status = within("the program to end", self.child.wait()).await.unwrap();
        (frames, Ended { code: status.code(), stderr: self.stderr.await.unwrap() })
    }
}
