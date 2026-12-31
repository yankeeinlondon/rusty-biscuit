//! The provisioning, usage, and inventory commands' wiring: missing
//! management credentials are refused with exit 2 before any request, a
//! loopback fake of the Cloudflare API (through `CLOUDFLARE_API_BASE_URL`)
//! answers the control cases, and no secret reaches stdout, stderr, or the
//! journal. Behavior is proven in the library's `operator` tests.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{Value, json};

const ACCOUNT: &str = "0123456789abcdef0123456789abcdef";
const TOKEN: &str = "management-token-SECRET";
const BUCKET: &str = "rusty-biscuit-evidence";

/// Answers each request by `METHOD /path` (query ignored); a created token
/// gets the value `value-of-<n>`. Every request is counted.
struct Fake {
    address: SocketAddr,
    requests: Arc<Mutex<Vec<String>>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

fn envelope(result: Value) -> String {
    json!({"success": true, "errors": [], "messages": [], "result": result, "result_info": {"count": 0, "total_count": 0}}).to_string()
}

fn route(method: &str, path: &str, created: &mut u32, graphql: &(u16, String)) -> (u16, String) {
    let account = format!("/client/v4/accounts/{ACCOUNT}");
    let bucket = format!("{account}/r2/buckets/{BUCKET}");
    let groups = [("g-read", "Workers R2 Storage Bucket Item Read"), ("g-write", "Workers R2 Storage Bucket Item Write"), ("g-analytics", "Account Analytics Read"),
        ("g-storage", "Workers R2 Storage Write"), ("g-tokens", "Account API Tokens Write")];
    match method {
        "GET" if path == bucket => (200, envelope(json!({"name": BUCKET, "storage_class": "Standard"}))),
        "GET" if path == format!("{bucket}/domains/managed") => (200, envelope(json!({"enabled": false}))),
        "GET" if path == format!("{bucket}/domains/custom") => (200, envelope(json!({"domains": []}))),
        "GET" if path == format!("{bucket}/lifecycle") => (200, envelope(json!({"rules": [{"id": "rb-superseded-grace", "enabled": true,
            "conditions": {"prefix": "rb/superseded/"}, "deleteObjectsTransition": {"condition": {"type": "Age", "maxAge": 1_209_600}}}]}))),
        "GET" if path == format!("{account}/tokens/permission_groups") => {
            (200, envelope(json!(groups.iter().map(|(id, name)| json!({"id": id, "name": name})).collect::<Vec<_>>())))
        }
        "GET" if path == format!("{account}/tokens") => (200, envelope(json!([]))),
        "GET" if path == format!("{account}/tokens/verify") => (200, envelope(json!({"id": "a".repeat(32), "status": "active"}))),
        "GET" if path == format!("{account}/tokens/{}", "a".repeat(32)) => (200, envelope(json!({
            "id": "a".repeat(32), "name": "management", "status": "active",
            "policies": [{"effect": "allow", "resources": {format!("com.cloudflare.api.account.{ACCOUNT}"): "*"},
                          "permission_groups": [{"id": "g-storage"}, {"id": "g-tokens"}, {"id": "g-analytics"}]}]
        }))),
        "POST" if path == format!("{account}/tokens") => {
            *created += 1;
            (200, envelope(json!({"id": format!("token-{created}"), "value": format!("value-of-{created}")})))
        }
        "POST" if path == "/client/v4/graphql" => graphql.clone(),
        _ => (404, json!({"success": false, "errors": [{"code": 7003}]}).to_string()),
    }
}

impl Fake {
    fn start(graphql: (u16, String)) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let address = listener.local_addr().expect("address");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (requests, stop) = (requests.clone(), stop.clone());
            std::thread::spawn(move || {
                let mut created = 0;
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    let Ok(mut stream) = stream else { continue };
                    let Some((method, path)) = read_request(&stream) else { continue };
                    requests.lock().expect("lock").push(format!("{method} {path}"));
                    let (status, body) = route(&method, &path, &mut created, &graphql);
                    let head = format!("HTTP/1.1 {status} Fake\r\nConnection: close\r\nContent-Length: {}\r\n\r\n", body.len());
                    let _ = stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body.as_bytes()));
                }
            })
        };
        Self { address, requests, stop, thread: Some(thread) }
    }

    fn base(&self) -> String {
        format!("http://{}/client/v4", self.address)
    }

    fn requests(&self) -> Vec<String> {
        self.requests.lock().expect("lock").clone()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.address);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn read_request(stream: &TcpStream) -> Option<(String, String)> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let path = parts.next()?.split('?').next()?.to_owned();
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            length = value.trim().parse().ok()?;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some((method, path))
}

/// `evidence-client operator ...` with a private HOME, no object
/// credentials, and the management credentials of `credentials`.
fn operator(home: &Path, base: &str, credentials: bool, args: &[&str]) -> Output {
    let mut command = operator_command(home, base, credentials, args);
    command.output().expect("run evidence-client")
}

fn operator_command(home: &Path, base: &str, credentials: bool, args: &[&str]) -> Command {
    let mut command = Command::new(biscuit_test_harness::bin_exe!("evidence-client"));
    command.arg("operator").args(args).env("HOME", home).env("USERPROFILE", home).env("CLOUDFLARE_API_BASE_URL", base);
    for name in [
        "EVIDENCE_R2_ENDPOINT", "EVIDENCE_R2_BUCKET", "EVIDENCE_R2_ACCESS_KEY_ID", "EVIDENCE_R2_SECRET_ACCESS_KEY",
        "EVIDENCE_R2_READ_ENDPOINT", "EVIDENCE_R2_READ_BUCKET", "EVIDENCE_R2_READ_ACCESS_KEY_ID", "EVIDENCE_R2_READ_SECRET_ACCESS_KEY",
        "CLOUDFLARE_ACCOUNT_ID", "CLOUDFLARE_API_TOKEN", "CLOUDFLARE_RETIREMENT_API_TOKEN",
    ] {
        command.env_remove(name);
    }
    if credentials {
        command.env("CLOUDFLARE_ACCOUNT_ID", ACCOUNT).env("CLOUDFLARE_API_TOKEN", TOKEN);
    }
    command
}

fn analytics(class_a: u64) -> String {
    json!({"data": {"viewer": {"accounts": [{"r2StorageAdaptiveGroups": [],
        "r2OperationsAdaptiveGroups": [{"sum": {"requests": class_a}, "dimensions": {"actionType": "PutObject", "bucketName": BUCKET}}]}]}}}).to_string()
}

#[test]
fn missing_management_credentials_exit_2_with_empty_stdout_and_no_request() {
    let fake = Fake::start((200, analytics(1)));
    let home = tempfile::tempdir().expect("home");
    for args in [&["provision", "inspect", "--output", "json"][..], &["provision", "apply", "--output", "json"], &["usage", "--output", "json"]] {
        let output = operator(home.path(), &fake.base(), false, args);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {}", String::from_utf8_lossy(&output.stderr));
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(String::from_utf8_lossy(&output.stderr).contains("CLOUDFLARE_ACCOUNT_ID"), "{args:?}");
    }
    assert!(fake.requests().is_empty(), "{:?}", fake.requests());
}

#[test]
fn a_plain_http_api_base_off_loopback_is_refused() {
    let home = tempfile::tempdir().expect("home");
    let output = operator(home.path(), "http://api.cloudflare.example/client/v4", true, &["provision", "inspect", "--output", "json"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
}

#[test]
fn inspect_against_the_fake_prints_one_json_report() {
    let fake = Fake::start((200, analytics(1)));
    let home = tempfile::tempdir().expect("home");
    let output = operator(home.path(), &fake.base(), true, &["provision", "inspect", "--output", "json"]);
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
    assert_eq!(report["kind"], "operator_provision");
    assert_eq!(report["state"], "missing", "the tokens are absent");
    assert_eq!(report["writes"], 0);
    assert!(fake.requests().iter().all(|request| request.starts_with("GET ")), "{:?}", fake.requests());
}

#[test]
fn apply_writes_secrets_only_to_private_files_and_journals_ids() {
    let fake = Fake::start((200, analytics(1)));
    let home = tempfile::tempdir().expect("home");
    let secrets = home.path().join("secrets");
    let journal = home.path().join("journal.jsonl");
    let output = operator(
        home.path(),
        &fake.base(),
        true,
        &["provision", "apply", "--host", "rig-1", "--secrets-dir", &secrets.display().to_string(), "--journal", &journal.display().to_string(), "--output", "json"],
    );
    assert_eq!(output.status.code(), Some(0), "{}", String::from_utf8_lossy(&output.stderr));
    let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
    assert_eq!(report["state"], "converged");
    let journal = std::fs::read_to_string(&journal).expect("a journal");
    for text in [String::from_utf8_lossy(&output.stdout).into_owned(), String::from_utf8_lossy(&output.stderr).into_owned(), journal.clone()] {
        assert!(!text.contains("value-of-") && !text.contains(TOKEN) && !text.contains(ACCOUNT), "{text}");
    }
    let entry: Value = serde_json::from_str(journal.lines().next().expect("one line")).expect("JSON");
    assert_eq!(entry["command"], "operator provision apply");
    assert!(entry["resources"].as_array().expect("ids").iter().any(|id| id.as_str().is_some_and(|id| id.ends_with(":token-1"))), "{entry}");
    let writer = std::fs::read_to_string(secrets.join("writer.env")).expect("writer secrets");
    assert!(writer.contains("EVIDENCE_R2_SECRET_ACCESS_KEY="), "{writer}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        for file in ["writer.env", "reader.env", "metrics.env", "host-rig-1.config.json"] {
            let mode = std::fs::metadata(secrets.join(file)).expect(file).permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "{file}");
        }
    }
}

#[test]
fn usage_exits_0_ok_1_alert_and_7_unavailable() {
    for (graphql, code, state) in [((200, analytics(1)), 0, "ok"), ((200, analytics(700_000)), 1, "alert"), ((401, String::new()), 7, "unavailable"), ((200, "{".to_owned()), 7, "unavailable")] {
        let fake = Fake::start(graphql);
        let home = tempfile::tempdir().expect("home");
        let output = operator(home.path(), &fake.base(), true, &["usage", "--output", "json"]);
        assert_eq!(output.status.code(), Some(code), "{state}: {}", String::from_utf8_lossy(&output.stderr));
        let report: Value = serde_json::from_slice(&output.stdout).expect("one JSON value");
        assert_eq!(report["state"], state);
        let journal = home.path().join(".rusty-biscuit/evidence-client/operations/journal.jsonl");
        let line: Value = serde_json::from_str(std::fs::read_to_string(journal).expect("journaled").trim()).expect("JSON");
        assert_eq!(line["outcome"], state);
    }
}

#[test]
fn apply_refuses_unproven_analytics_before_mutating_or_opening_its_journal() {
    let fake = Fake::start((403, String::new()));
    let home = tempfile::tempdir().expect("home");
    let journal = home.path().join("journal.jsonl");
    let output = operator(home.path(), &fake.base(), true,
        &["provision", "apply", "--journal", journal.to_str().expect("path"), "--output", "json"]);
    assert_eq!(output.status.code(), Some(7));
    let report: Value = serde_json::from_slice(&output.stdout).expect("structured error");
    let message = report["error"]["message"].as_str().expect("message");
    assert!(message.contains("Analytics") && !message.contains(TOKEN) && !message.contains(ACCOUNT), "{message}");
    assert!(!journal.exists());
    assert!(fake.requests().iter().all(|request| request.starts_with("GET ") || request == "POST /client/v4/graphql"));
}

#[test]
fn inventory_without_object_credentials_exits_2() {
    let home = tempfile::tempdir().expect("home");
    let output = operator(home.path(), "https://api.cloudflare.invalid", false, &["inventory", "--output", "json"]);
    assert_eq!(output.status.code(), Some(2), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stdout.is_empty());
}

#[test]
fn retirement_apply_refuses_malformed_inventory_before_network_or_journal() {
    let fake = Fake::start((200, analytics(1)));
    let home = tempfile::tempdir().expect("home");
    let inventory = home.path().join("malformed.json");
    let journal = home.path().join("retirement.jsonl");
    std::fs::write(&inventory, r#"{"head":null,"head":"duplicate"}"#).expect("fixture");
    let output = operator_command(home.path(), &fake.base(), true, &[
        "retire-worker-store", "apply", "--expected-main", &"a".repeat(40),
        "--inventory", inventory.to_str().unwrap(), "--journal", journal.to_str().unwrap(),
        "--output", "json",
    ])
    .env("CLOUDFLARE_RETIREMENT_API_TOKEN", "retirement-test-token")
    .output().expect("run client");
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let error = String::from_utf8_lossy(&output.stderr);
    assert!(error.contains("malformed.json") && error.contains("duplicate"), "{error}");
    assert!(fake.requests().is_empty());
    assert!(!journal.exists());
}

#[test]
fn retirement_never_uses_the_management_token_as_a_fallback() {
    let fake = Fake::start((200, analytics(1)));
    let home = tempfile::tempdir().expect("home");
    let output = operator(home.path(), &fake.base(), true, &[
        "retire-worker-store", "inventory", "--expected-main", &"a".repeat(40), "--output", "json",
    ]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("CLOUDFLARE_RETIREMENT_API_TOKEN"));
    assert!(fake.requests().is_empty());
}
