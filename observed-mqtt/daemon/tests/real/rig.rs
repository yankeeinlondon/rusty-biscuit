//! Disposable containers on a network that has only a loopback interface.
//!
//! | Variable | Meaning |
//! | --- | --- |
//! | `MQTT_CONTAINER_ENGINE` | The program to use: `docker` unless set |
//! | `MQTT_CONTAINERS_REQUIRED` | `1` fails a test that would be skipped |
//! | `MQTT_CONTAINER_RUN_ARGS` | More `run` options for containers of the service's user |
//! | `MQTT_BROKER_IMAGE` | Replaces the pinned broker image |

use std::fmt::Write as _;
use std::fs;
use std::io::{BufRead as _, BufReader, Write as _};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair};
use serde_json::{Value, json};
use tempfile::TempDir;

/// Mosquitto 2.1.4.
const BROKER: &str = "docker.io/library/eclipse-mosquitto@sha256:fa12172a051310efe5bcb7a6a11b77bd5faacb82cbacd7742aa758bf024fd8e4";
pub const IMAGE: &str = "mqtt-history:test";
pub const LOAD_IMAGE: &str = "mqtt-load:test";
const COMPOSE: &str = include_str!("../../../deploy/compose.yaml");

/// How long any one step may take.
pub const PATIENCE: Duration = Duration::from_secs(60);

fn engine() -> Command {
    Command::new(std::env::var("MQTT_CONTAINER_ENGINE").unwrap_or_else(|_| "docker".to_string()))
}

/// Skip a test for lack of something, or fail when it is required.
pub fn skip_or_require(missing: &str) {
    assert!(std::env::var("MQTT_CONTAINERS_REQUIRED").as_deref() != Ok("1"), "required: {missing}");
    eprintln!("skipped: {missing}");
}

fn succeed(command: &mut Command) -> String {
    let output = command.output().unwrap();
    assert!(output.status.success(), "{command:?}: {}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// Wait until `probe` returns something.
pub fn until<T>(what: &str, mut probe: impl FnMut() -> Result<T, String>) -> T {
    let started = Instant::now();
    loop {
        match probe() {
            Ok(value) => return value,
            Err(state) => assert!(started.elapsed() < PATIENCE, "timed out: {what}: {state}"),
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// Everything one test creates. All of it is removed when this is dropped.
pub struct Rig {
    id: String,
    dir: TempDir,
    /// Of every login, new for each test.
    pub password: String,
    containers: Mutex<Vec<String>>,
    volumes: Mutex<Vec<String>>,
}

impl Rig {
    /// `None` when there is no container engine or no image, and neither is
    /// required.
    pub fn new() -> Option<Self> {
        let ready = engine().args(["image", "inspect", IMAGE, LOAD_IMAGE]).output();
        if !ready.is_ok_and(|output| output.status.success()) {
            skip_or_require("a container engine with the images that `just test-real` builds");
            return None;
        }
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let rig = Self {
            id: format!("mqtt-real-{}-{count}", std::process::id()),
            dir: tempfile::tempdir().unwrap(),
            password: uuid::Uuid::new_v4().simple().to_string(),
            containers: Mutex::default(),
            volumes: Mutex::default(),
        };
        fs::create_dir(rig.path("secrets")).unwrap();
        rig.secret("password", &rig.password);
        // The other containers join its network, so a broker can stop without
        // taking the network along.
        rig.start("net", &["--network", "none", "--entrypoint", "sleep"], &broker_image(), &["infinity"]);
        Some(rig)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }

    pub fn secret(&self, name: &str, value: &str) {
        fs::write(self.path("secrets").join(name), value).unwrap();
    }

    fn mount(&self, name: &str, target: &str) -> String {
        format!("{}:{target}:ro", self.path(name).display())
    }

    fn name(&self, name: &str) -> String {
        format!("{}-{name}", self.id)
    }

    pub fn volume(&self, name: &str) -> String {
        let name = self.name(name);
        let mut volumes = self.volumes.lock().unwrap();
        if !volumes.contains(&name) {
            succeed(engine().args(["volume", "create", &name]));
            volumes.push(name.clone());
        }
        name
    }

    fn start(&self, name: &str, options: &[&str], image: &str, arguments: &[&str]) -> Container {
        let name = self.name(name);
        self.containers.lock().unwrap().push(name.clone());
        succeed(engine().args(["run", "-d", "--name", &name]).args(options).arg(image).args(arguments));
        Container { name }
    }

    /// Run a command as root with these volumes, such as an operator's copy.
    pub fn helper(&self, volumes: &[&str], script: &str) -> String {
        let mut command = engine();
        command.args(["run", "--rm", "--network", "none", "--entrypoint", "sh"]);
        for volume in volumes {
            command.args(["-v", volume]);
        }
        succeed(command.args([&broker_image(), "-c", script]))
    }

    /// Start a broker with a plain listener on `port`, and one with TLS and one
    /// with WebSockets on the two ports after it. The user `publisher` may do
    /// anything; `historian` may read `home/#` and `load/#`.
    pub fn broker(&self, name: &str, port: u16) -> Broker {
        let files = format!("{name}-broker");
        fs::create_dir(self.path(&files)).unwrap();
        let authority = certificates(&self.path(&files));
        fs::write(self.path("secrets").join(format!("{name}-ca.pem")), authority).unwrap();
        let settings = format!(
            "user root\nallow_anonymous false\nplugin /usr/lib/mosquitto_dynamic_security.so\n\
             plugin_opt_config_file /tmp/users.json\n\
             listener {port} 127.0.0.1\n\
             listener {} 127.0.0.1\ncertfile /broker/cert.pem\nkeyfile /broker/key.pem\n\
             listener {} 127.0.0.1\nprotocol websockets\n",
            port + 1,
            port + 2
        );
        fs::write(self.path(&files).join("mosquitto.conf"), settings).unwrap();
        let net = format!("container:{}", self.name("net"));
        let script = format!(
            "[ -f /tmp/users.json ] || mosquitto_ctrl dynsec init /tmp/users.json admin {} >/dev/null; \
             exec mosquitto -c /broker/mosquitto.conf",
            self.password
        );
        let options = ["--network", &net, "-v", &self.mount(&files, "/broker"), "--entrypoint", "sh"];
        let container = self.start(name, &options, &broker_image(), &["-c", &script]);
        let broker = Broker { container, port, password: self.password.clone() };
        until("the broker to start", || broker.shell("dynsec listClients"));
        let mut setup = String::new();
        for (user, topics) in [("publisher", &["#"][..]), ("historian", &["home/#", "load/#"])] {
            write!(setup, "dynsec createRole {user};dynsec createClient {user} -p {};", self.password).unwrap();
            for topic in topics {
                for access in ["subscribePattern", "publishClientReceive", "publishClientSend"] {
                    write!(setup, "dynsec addRoleACL {user} {access} '{topic}' allow;").unwrap();
                }
            }
            write!(setup, "dynsec addClientRole {user} {user};").unwrap();
        }
        broker.shell(setup.trim_end_matches(';')).unwrap();
        broker
    }

    /// Write `config.toml` with these profiles and check it in the image.
    pub fn configure(&self, tables: &str, profiles: &[String]) {
        let text = format!(
            "version = 1\ndata_dir = '/data'\nruntime_dir = '/run/mqtt'\n{tables}\n{}",
            profiles.join("\n")
        );
        fs::write(self.path("config.toml"), text).unwrap();
        let output = self.collector_command(&["run", "--rm"], &[], &["check", "--config", "/etc/mqtt/config.toml"]).output().unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    }

    fn collector_command(&self, verb: &[&str], options: &[&str], arguments: &[&str]) -> Command {
        let mut command = engine();
        command
            .args(verb)
            .args(["--network", &format!("container:{}", self.name("net"))])
            .args(["-v", &self.mount("config.toml", "/etc/mqtt/config.toml")])
            .args(["-v", &self.mount("secrets", "/run/secrets")])
            .args(hardening(options))
            .args(service_user())
            .args(options)
            .arg(IMAGE)
            .args(arguments);
        command
    }

    /// Start the shipped image as `compose.yaml` does. A mount in `options`
    /// replaces the one that `compose.yaml` has in the same place.
    pub fn collector(&self, name: &str, options: &[&str]) -> Container {
        let name = self.name(name);
        self.containers.lock().unwrap().push(name.clone());
        succeed(&mut self.collector_command(&["run", "-d", "--name", &name], options, &[]));
        Container { name }
    }

    /// Start the load program against `broker`. Its report is its output.
    pub fn load(&self, broker: &Broker, mut plan: Value) -> Child {
        plan["broker"] = json!(format!("127.0.0.1:{}", broker.port));
        plan["username"] = json!("publisher");
        plan["password_file"] = json!("/run/secrets/password");
        plan["runtime_dir"] = json!("/run/mqtt");
        let name = self.name("load");
        self.containers.lock().unwrap().push(name.clone());
        engine()
            .args(["run", "--name", &name, "--network", &format!("container:{}", self.name("net"))])
            .args(["-v", &self.mount("secrets", "/run/secrets")])
            .args(["-v", &format!("{}:/run/mqtt", self.volume("run"))])
            .args(service_user())
            .args([LOAD_IMAGE, &plan.to_string()])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    /// Whether containers here can run as more than one user.
    pub fn has_other_users(&self) -> bool {
        let probe = ["--rm", "--user", "10002:10002", "--entrypoint", "/usr/local/bin/mqtt"];
        engine()
            .arg("run")
            .args(probe)
            .args(extra_arguments())
            .args([IMAGE, "--version"])
            .output()
            .is_ok_and(|output| output.status.success())
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        for name in self.containers.lock().unwrap().iter().rev() {
            if std::thread::panicking() && !name.ends_with("-net") {
                let logs = engine().args(["logs", "--tail", "40", name]).output();
                let logs = logs.map(|output| [output.stdout, output.stderr].concat()).unwrap_or_default();
                eprintln!("--- {name}\n{}", String::from_utf8_lossy(&logs));
            }
            let _ = engine().args(["rm", "-f", "-v", name]).output();
        }
        for name in self.volumes.lock().unwrap().iter() {
            let _ = engine().args(["volume", "rm", "-f", name]).output();
        }
    }
}

fn broker_image() -> String {
    std::env::var("MQTT_BROKER_IMAGE").unwrap_or_else(|_| BROKER.to_string())
}

fn extra_arguments() -> Vec<String> {
    let text = std::env::var("MQTT_CONTAINER_RUN_ARGS").unwrap_or_default();
    text.split_whitespace().map(str::to_string).collect()
}

fn service_user() -> Vec<String> {
    let mut arguments = vec!["--user".to_string(), compose()["user"].as_str().unwrap().to_string()];
    arguments.extend(extra_arguments());
    arguments
}

fn compose() -> Value {
    let file: Value = serde_yaml_ng::from_str(COMPOSE).unwrap();
    file["services"]["mqtt-history"].clone()
}

/// The limits of `compose.yaml` as options of `run`.
fn hardening(options: &[&str]) -> Vec<String> {
    let service = compose();
    let list = |key: &str| {
        let values = service[key].as_array().unwrap().clone();
        values.into_iter().map(|value| value.as_str().unwrap().to_string())
    };
    assert_eq!(service["read_only"], true);
    let mut arguments = vec!["--read-only".to_string()];
    arguments.extend(list("cap_drop").flat_map(|name| ["--cap-drop".to_string(), name]));
    arguments.extend(list("security_opt").flat_map(|option| {
        // Compose writes `no-new-privileges:true` where Podman wants no value.
        ["--security-opt".to_string(), option.trim_end_matches(":true").to_string()]
    }));
    arguments.extend(["--memory".to_string(), service["mem_limit"].as_str().unwrap().to_string()]);
    arguments.extend(["--pids-limit".to_string(), service["pids_limit"].to_string()]);
    let docker = engine().get_program().to_string_lossy().contains("docker");
    for mount in list("tmpfs") {
        let target = mount.split(':').next().unwrap().to_string();
        if options.iter().any(|option| option.split(':').any(|part| part == target)) {
            continue;
        }
        // Podman takes the owner from the image's directory instead.
        let mount = if docker { mount } else { mount.replace("uid=10001,gid=10001,", "") };
        arguments.extend(["--tmpfs".to_string(), mount]);
    }
    arguments
}

/// Create a server certificate for 127.0.0.1 in `dir` and return the PEM of
/// the authority that signed it.
fn certificates(dir: &std::path::Path) -> String {
    let mut authority = CertificateParams::new(Vec::new()).unwrap();
    authority.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let authority_key = KeyPair::generate().unwrap();
    let authority = authority.self_signed(&authority_key).unwrap();
    let key = KeyPair::generate().unwrap();
    let server = CertificateParams::new(vec!["127.0.0.1".to_string()]).unwrap();
    let server = server.signed_by(&key, &authority, &authority_key).unwrap();
    fs::write(dir.join("cert.pem"), server.pem()).unwrap();
    fs::write(dir.join("key.pem"), key.serialize_pem()).unwrap();
    authority.pem()
}

/// One profile. `more` holds further lines of TOML.
pub fn profile(id: &str, url: &str, protocol: &str, filters: &[&str], more: &str) -> String {
    let filters: Vec<String> = filters.iter().map(|filter| format!("{{ filter = '{filter}', qos = 1 }}")).collect();
    format!(
        "[[profiles]]\nid = '{id}'\nurl = '{url}'\nprotocol = '{protocol}'\nclient_id = 'rb-{id}'\n\
         username = 'historian'\nsubscriptions = [{}]\n{more}\n",
        filters.join(", ")
    )
}

pub const PASSWORD: &str = "password_file = '/run/secrets/password'";
pub const PLAIN_PASSWORD: &str = "password_file = '/run/secrets/password'\nallow_plaintext = true";

pub struct Broker {
    pub container: Container,
    pub port: u16,
    password: String,
}

impl Broker {
    /// Run `mosquitto_ctrl` for each command, separated by `;`.
    fn shell(&self, commands: &str) -> Result<String, String> {
        let control = format!("mosquitto_ctrl -h 127.0.0.1 -p {} -u admin -P {} ", self.port, self.password);
        let lines: Vec<String> = commands.split(';').map(|command| format!("{control}{command}")).collect();
        let output = self.container.exec(&["sh", "-ec", &lines.join("\n")]);
        let text = String::from_utf8_lossy(&[output.stdout, output.stderr].concat()).into_owned();
        // It reports a refused command on standard error and still exits with 0.
        let failed = !output.status.success() || text.contains("Error");
        if failed { Err(text) } else { Ok(text) }
    }

    /// Create a login that may read and write only these topics.
    pub fn allow(&self, user: &str, read: &[&str], write: &[&str]) {
        let mut setup = format!("dynsec createRole {user};dynsec createClient {user} -p {}", self.password);
        for topic in read {
            for access in ["subscribePattern", "publishClientReceive"] {
                write!(setup, ";dynsec addRoleACL {user} {access} '{topic}' allow").unwrap();
            }
        }
        for topic in write {
            write!(setup, ";dynsec addRoleACL {user} publishClientSend '{topic}' allow").unwrap();
        }
        write!(setup, ";dynsec addClientRole {user} {user}").unwrap();
        self.shell(&setup).unwrap();
    }

    /// Take the right to write away again.
    pub fn revoke(&self, user: &str, topic: &str) {
        self.shell(&format!("dynsec removeRoleACL {user} publishClientSend '{topic}'")).unwrap();
    }

    fn subscriber(&self, topic: &str, more: &[&str]) -> Vec<String> {
        let port = self.port.to_string();
        let command = ["mosquitto_sub", "-h", "127.0.0.1", "-p", &port, "-u", "publisher", "-P", &self.password];
        command.iter().chain(&["-q", "1", "-t", topic]).chain(more).map(ToString::to_string).collect()
    }

    /// What a new subscriber gets at once for `topic`.
    pub fn retained(&self, topic: &str) -> Option<String> {
        let command = self.subscriber(topic, &["--retained-only", "-C", "1", "-W", "2"]);
        let output = self.container.exec(&command.iter().map(String::as_str).collect::<Vec<_>>());
        let text = String::from_utf8(output.stdout).unwrap();
        output.status.success().then(|| text.trim_end().to_string())
    }

    /// Follow a filter with a client of its own, from now on.
    pub fn observe(&self, filter: &str) -> Observer {
        let command = self.subscriber(filter, &["-F", "%t %p"]);
        let command: Vec<&str> = command.iter().map(String::as_str).collect();
        let mut child = self.container.interactive(&command);
        let (seen, lines) = (Arc::new(Mutex::new(Vec::new())), child.stdout.take().unwrap());
        let written = seen.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(lines).lines().map_while(Result::ok) {
                written.lock().unwrap().push(line);
            }
        });
        let observer = Observer { child, seen };
        let start = format!("{}observer", filter.trim_end_matches('#'));
        until("the observer to be subscribed", || {
            self.publish(&start, "ready");
            let seen = observer.seen.lock().unwrap();
            if seen.is_empty() { Err("nothing seen".to_string()) } else { Ok(()) }
        });
        observer
    }

    /// Publish and wait for the broker's answer.
    pub fn publish(&self, topic: &str, payload: &str) {
        let port = self.port.to_string();
        let mut child = self.container.interactive(&[
            "mosquitto_pub", "-h", "127.0.0.1", "-p", &port, "-u", "publisher", "-P", &self.password,
            "-q", "1", "-t", topic, "-s",
        ]);
        child.stdin.take().unwrap().write_all(payload.as_bytes()).unwrap();
        assert!(child.wait().unwrap().success());
    }
}

/// A subscriber of the broker that has nothing to do with the service.
pub struct Observer {
    child: Child,
    seen: Arc<Mutex<Vec<String>>>,
}

impl Observer {
    /// Everything seen up to `last`, as `topic payload`.
    pub fn until(&self, last: &str) -> Vec<String> {
        until(last, || {
            let seen = self.seen.lock().unwrap().clone();
            let seen: Vec<String> = seen.into_iter().filter(|line| !line.ends_with("observer ready")).collect();
            if seen.iter().any(|line| line == last) { Ok(seen) } else { Err(format!("{seen:?}")) }
        })
    }
}

impl Drop for Observer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct Container {
    name: String,
}

impl Container {
    pub fn exec(&self, command: &[&str]) -> Output {
        self.exec_with(&[], command)
    }

    pub fn exec_with(&self, options: &[&str], command: &[&str]) -> Output {
        engine().arg("exec").args(options).arg(&self.name).args(command).stdin(Stdio::null()).output().unwrap()
    }

    /// `docker exec -i`, without a terminal.
    pub fn interactive(&self, command: &[&str]) -> Child {
        engine()
            .args(["exec", "-i", &self.name])
            .args(command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// Ask the `mqtt` command for JSON.
    pub fn mqtt(&self, arguments: &[&str]) -> Value {
        let output = self.exec(&[&["mqtt"], arguments, &["--output", "json"]].concat());
        assert!(output.stderr.is_empty(), "{}", String::from_utf8_lossy(&output.stderr));
        let value: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(output.status.success(), value["ok"] == true, "{value:#}");
        value
    }

    /// The state of each profile, by its ID.
    pub fn connections(&self) -> Value {
        let items = self.mqtt(&["connections"])["data"]["items"].clone();
        let items = items.as_array().cloned().unwrap_or_default();
        items.into_iter().map(|item| (item["profile"].as_str().unwrap().to_string(), item)).collect::<serde_json::Map<_, _>>().into()
    }

    pub fn until_ready(&self) {
        until("the collector to be ready", || {
            let health = self.exec(&["mqttd", "health"]);
            if health.status.success() { Ok(()) } else { Err(String::from_utf8_lossy(&health.stderr).into_owned()) }
        });
    }

    /// The payloads of one topic, oldest first.
    pub fn payloads(&self, profile: &str, topic: &str) -> Vec<String> {
        let page = self.mqtt(&["history", "--profile", profile, topic]);
        let items = page["data"]["items"].as_array().unwrap_or_else(|| panic!("{page:#}"));
        items.iter().rev().map(|item| item["payload"].as_str().unwrap().to_string()).collect()
    }

    pub fn until_stored(&self, profile: &str, topic: &str, expected: &[&str]) {
        until("messages to be stored", || {
            let payloads = self.payloads(profile, topic);
            if payloads == expected { Ok(()) } else { Err(format!("{payloads:?}")) }
        });
    }

    pub fn inspect(&self) -> Value {
        let text = succeed(engine().args(["inspect", &self.name]));
        serde_json::from_str::<Value>(&text).unwrap()[0].clone()
    }

    /// Stop it as `docker stop` with the grace period of `compose.yaml` does.
    /// Returns the exit code.
    pub fn stop(&self) -> i64 {
        let grace = compose()["stop_grace_period"].as_str().unwrap().trim_end_matches('s').to_string();
        succeed(engine().args(["stop", "-t", &grace, &self.name]));
        self.inspect()["State"]["ExitCode"].as_i64().unwrap()
    }

    pub fn kill(&self) {
        succeed(engine().args(["kill", "-s", "KILL", &self.name]));
        until("the container to end", || {
            if self.inspect()["State"]["Running"] == false { Ok(()) } else { Err("running".to_string()) }
        });
    }

    pub fn start_again(&self) {
        succeed(engine().args(["start", &self.name]));
    }

    /// The programs that run in it.
    pub fn processes(&self) -> String {
        succeed(engine().args(["top", &self.name]))
    }

    /// The most memory its main process has used, in KiB. `None` where the
    /// engine runs containers in a virtual machine.
    pub fn peak_memory(&self) -> Option<u64> {
        let process = self.inspect()["State"]["Pid"].as_u64()?;
        let status = fs::read_to_string(format!("/proc/{process}/status")).ok()?;
        let line = status.lines().find_map(|line| line.strip_prefix("VmHWM:"))?;
        line.split_whitespace().next()?.parse().ok()
    }
}

/// An MCP session through `docker exec -i`.
pub struct Mcp {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next: u32,
}

impl Mcp {
    pub fn start(container: &Container) -> Self {
        Self::launch(container, &[])
    }

    pub fn with_control(container: &Container, token_file: &str) -> Self {
        Self::launch(container, &["--allow-control", "--control-token-file", token_file])
    }

    fn launch(container: &Container, more: &[&str]) -> Self {
        let mut child = container.interactive(&[&["mqtt-mcp", "--runtime-dir", "/run/mqtt"], more].concat());
        let stdin = child.stdin.take().unwrap();
        let stdout = BufReader::new(child.stdout.take().unwrap());
        let mut session = Self { child, stdin, stdout, next: 0 };
        let client = json!({ "name": "test", "version": "0" });
        session.request("initialize", json!({ "protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": client }));
        session.send(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }));
        session
    }

    fn send(&mut self, frame: &Value) {
        writeln!(self.stdin, "{frame}").unwrap();
        self.stdin.flush().unwrap();
    }

    /// Send a request and do not wait for its answer.
    pub fn ask(&mut self, method: &str, parameters: Value) {
        self.next += 1;
        let id = self.next;
        self.send(&json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": parameters }));
    }

    pub fn request(&mut self, method: &str, parameters: Value) -> Value {
        self.ask(method, parameters);
        let mut line = String::new();
        self.stdout.read_line(&mut line).unwrap();
        let answer: Value = serde_json::from_str(&line).unwrap_or_else(|_| panic!("not a frame: {line:?}"));
        assert_eq!(answer["id"], self.next, "{answer:#}");
        answer
    }

    pub fn call(&mut self, tool: &str, arguments: Value) -> Value {
        self.request("tools/call", json!({ "name": tool, "arguments": arguments }))["result"]["structuredContent"].clone()
    }

    /// Close standard input and wait for the end.
    pub fn end(mut self) {
        drop(self.stdin);
        assert!(self.child.wait().unwrap().success());
    }

    /// Kill the client, as a host that crashes does.
    pub fn abandon(mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
}
