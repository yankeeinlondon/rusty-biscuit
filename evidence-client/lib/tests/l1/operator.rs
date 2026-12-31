//! L1: the operator commands through their public library API, against a
//! stateful loopback fake of the Cloudflare API (bucket, domains,
//! lifecycle, permission groups, paged tokens, GraphQL analytics) and the
//! in-memory object store. Nothing sleeps: the retry delay is injected and
//! recorded.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use evidence_client::EvidenceError;
use evidence_client::canonical::{Json, Object, load_strict, observation_identity};
use evidence_client::contracts::{
    Attachment, Availability, BlobRef, CellRecord, CellRecordHeader, CollectionGroup, ReferenceKind, parse_collection,
};
use evidence_client::git_inputs::ObjectId;
use evidence_client::keys::{InputDescriptor, Keys};
use evidence_client::operator::cloudflare::{ApiOptions, Cloudflare, Management, api_base};
use evidence_client::operator::inventory::inventory;
use evidence_client::operator::journal::{Entry, Journal, journal_path};
use evidence_client::operator::provision::{
    GRACE_PREFIX, Mode, ProvisionReport, ProvisionRequest, State, Status, provision, s3_secret, secret_file,
    token_name, TokenRole,
};
use evidence_client::operator::usage::{OperationClass, UsageState, classify, usage};
use evidence_client::operator::BUCKET;
use evidence_client::storage::append::{BlobSource, append_record};
use evidence_client::storage::r2::RetryPolicy;
use evidence_client::{CellKey, RepositoryContext, Scope};
use serde_json::{Value, json};

use crate::common::memory::MemoryStore;
use crate::common::ready;

const ACCOUNT: &str = "0123456789abcdef0123456789abcdef";
const TOKEN: &str = "management-token-SECRET";
const READ_GROUP: &str = "group-read";
const WRITE_GROUP: &str = "group-write";
const ANALYTICS_GROUP: &str = "group-analytics";
/// 2026-11-15T00:00:00Z.
const NOW: u64 = 1_794_700_800;

// --- The fake account ------------------------------------------------------------

#[derive(Debug, Clone)]
struct Request {
    method: String,
    path: String,
    query: String,
    body: String,
}

#[derive(Default)]
struct World {
    bucket: Option<Value>,
    managed: bool,
    custom: Vec<Value>,
    rules: Vec<Value>,
    tokens: Vec<Value>,
    created: u32,
    /// Raw `(status, body)` answers by `METHOD /path`, which win over the
    /// model; `graphql` answers the analytics query.
    overrides: BTreeMap<String, (u16, String)>,
    graphql: Option<(u16, String)>,
    close_before_reply: bool,
    requests: Vec<Request>,
    retirement: Option<RetirementWorld>,
}

struct Fake {
    address: SocketAddr,
    world: Arc<Mutex<World>>,
    stop: Arc<AtomicBool>,
    thread: Option<std::thread::JoinHandle<()>>,
}

fn envelope(result: Value) -> String {
    json!({"success": true, "errors": [], "messages": [], "result": result}).to_string()
}

fn failure(code: u64) -> String {
    json!({"success": false, "errors": [{"code": code, "message": "nope"}], "messages": [], "result": null}).to_string()
}

impl Fake {
    fn start(world: World) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind loopback");
        let address = listener.local_addr().expect("address");
        let world = Arc::new(Mutex::new(world));
        let stop = Arc::new(AtomicBool::new(false));
        let thread = {
            let (world, stop) = (world.clone(), stop.clone());
            std::thread::spawn(move || {
                for stream in listener.incoming() {
                    if stop.load(Ordering::SeqCst) {
                        break;
                    }
                    if let Ok(stream) = stream {
                        serve(stream, &world);
                    }
                }
            })
        };
        Self { address, world, stop, thread: Some(thread) }
    }

    fn base(&self) -> String {
        format!("http://{}/client/v4", self.address)
    }

    fn api(&self) -> Cloudflare {
        client(&self.base(), Arc::new(Mutex::new(Vec::new())))
    }

    fn requests(&self) -> Vec<Request> {
        self.world.lock().expect("lock").requests.clone()
    }

    fn writes(&self) -> Vec<Request> {
        self.requests().into_iter().filter(|request| request.method != "GET" && !request.path.ends_with("/graphql")).collect()
    }

    fn with<R>(&self, f: impl FnOnce(&mut World) -> R) -> R {
        f(&mut self.world.lock().expect("lock"))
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

fn client(base: &str, delays: Arc<Mutex<Vec<Duration>>>) -> Cloudflare {
    let env = |name: &str| match name {
        "CLOUDFLARE_ACCOUNT_ID" => Some(ACCOUNT.to_owned()),
        "CLOUDFLARE_API_TOKEN" => Some(TOKEN.to_owned()),
        _ => None,
    };
    let options = ApiOptions {
        base: base.to_owned(),
        retry: RetryPolicy {
            attempts: 3,
            base: Duration::from_millis(100),
            cap: Duration::from_secs(1),
            retry_after_cap: Duration::from_secs(1),
            timeout: Duration::from_secs(2),
        },
        sleep: Arc::new(move |delay| {
            delays.lock().expect("lock").push(delay);
            Box::pin(async {})
        }),
    };
    Cloudflare::new(Management::from_env(env).expect("credentials"), options).expect("client")
}

fn read_request(stream: &TcpStream) -> Option<Request> {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_owned();
    let target = parts.next()?.to_owned();
    let (path, query) = target.split_once('?').map_or((target.clone(), String::new()), |(p, q)| (p.to_owned(), q.to_owned()));
    let mut length = 0;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header).ok()?;
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                length = value.trim().parse().ok()?;
            }
            if name.eq_ignore_ascii_case("authorization") {
                assert_eq!(value.trim(), format!("Bearer {TOKEN}"), "the management token is sent as a bearer token");
            }
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).ok()?;
    Some(Request { method, path, query, body: String::from_utf8(body).ok()? })
}

fn serve(mut stream: TcpStream, world: &Mutex<World>) {
    let Some(request) = read_request(&stream) else { return };
    let (status, body) = {
        let mut world = world.lock().expect("lock");
        world.requests.push(request.clone());
        if world.close_before_reply {
            return;
        }
        answer(&mut world, &request)
    };
    let head = format!("HTTP/1.1 {status} Fake\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", body.len());
    let _ = stream.write_all(head.as_bytes());
    let _ = stream.write_all(body.as_bytes());
    let _ = stream.flush();
}

fn query(request: &Request, name: &str) -> Option<String> {
    request.query.split('&').find_map(|pair| pair.strip_prefix(&format!("{name}=")).map(|value| value.replace("%20", " ")))
}

fn answer(world: &mut World, request: &Request) -> (u16, String) {
    let account = format!("/client/v4/accounts/{ACCOUNT}");
    let bucket = format!("{account}/r2/buckets/{BUCKET}");
    let route = format!("{} {}", request.method, request.path.strip_prefix(&account).unwrap_or(&request.path));
    if let Some(reply) = world.overrides.get(&route) {
        return reply.clone();
    }
    if let Some(retirement) = &mut world.retirement
        && let Some(result) = retirement.answer(&route, request)
    {
        return result;
    }
    let path = request.path.as_str();
    match (request.method.as_str(), path) {
        ("POST", "/client/v4/graphql") => world.graphql.clone().unwrap_or((500, String::new())),
        ("GET", p) if p == bucket => match &world.bucket {
            Some(found) => (200, envelope(found.clone())),
            None => (404, failure(10006)),
        },
        ("GET", p) if p == format!("{bucket}/domains/managed") && world.bucket.is_some() => {
            (200, envelope(json!({"bucketId": "b", "domain": "pub-1.r2.dev", "enabled": world.managed})))
        }
        ("GET", p) if p == format!("{bucket}/domains/custom") && world.bucket.is_some() => {
            (200, envelope(json!({"domains": world.custom})))
        }
        ("GET", p) if p == format!("{bucket}/lifecycle") && world.bucket.is_some() => (200, envelope(json!({"rules": world.rules}))),
        ("PUT", p) if p == format!("{bucket}/lifecycle") => {
            let body: Value = serde_json::from_str(&request.body).expect("a lifecycle body");
            world.rules = body["rules"].as_array().expect("rules").clone();
            (200, envelope(json!({})))
        }
        ("POST", p) if p == format!("{account}/r2/buckets") => {
            let body: Value = serde_json::from_str(&request.body).expect("a bucket body");
            assert_eq!(body["storageClass"], "Standard");
            world.bucket = Some(json!({"name": body["name"], "creation_date": "2026-11-15", "location": "ENAM", "storage_class": "Standard"}));
            world.rules = vec![default_abort_rule()];
            (200, envelope(world.bucket.clone().expect("created")))
        }
        ("GET", p) if p == format!("{account}/tokens/permission_groups") => {
            let groups = [(READ_GROUP, "Workers R2 Storage Bucket Item Read"), (WRITE_GROUP, "Workers R2 Storage Bucket Item Write"), (ANALYTICS_GROUP, "Account Analytics Read")];
            let name = query(request, "name").unwrap_or_default();
            let listed: Vec<Value> = groups.iter().filter(|(_, group)| group.contains(&name)).map(|(id, group)| json!({"id": id, "name": group, "scopes": []})).collect();
            (200, envelope(json!(listed)))
        }
        ("GET", p) if p == format!("{account}/tokens") => {
            let page: usize = query(request, "page").and_then(|page| page.parse().ok()).unwrap_or(1);
            let size: usize = query(request, "per_page").and_then(|size| size.parse().ok()).unwrap_or(20);
            let listed: Vec<Value> = world.tokens.iter().skip((page - 1) * size).take(size).cloned().collect();
            let info = json!({"page": page, "per_page": size, "count": listed.len(), "total_count": world.tokens.len()});
            (200, json!({"success": true, "errors": [], "messages": [], "result": listed, "result_info": info}).to_string())
        }
        ("POST", p) if p == format!("{account}/tokens") => {
            let body: Value = serde_json::from_str(&request.body).expect("a token body");
            world.created += 1;
            let id = format!("created-{}", world.created);
            let token = json!({"id": id, "name": body["name"], "status": "active", "policies": body["policies"]});
            world.tokens.push(token.clone());
            let mut answered = token;
            answered["value"] = json!(format!("value-of-{id}"));
            (200, envelope(answered))
        }
        _ => (404, failure(7003)),
    }
}

/// As the live API answers it: `conditions` carries no `prefix`.
fn default_abort_rule() -> Value {
    json!({"id": "Default Multipart Abort Rule", "enabled": true, "conditions": {},
           "abortMultipartUploadsTransition": {"condition": {"maxAge": 604800, "type": "Age"}}})
}

fn grace_rule(id: &str, prefix: &str, days: u64, enabled: bool) -> Value {
    json!({"id": id, "enabled": enabled, "conditions": {"prefix": prefix},
           "deleteObjectsTransition": {"condition": {"maxAge": days * 86400, "type": "Age"}}})
}

fn bucket(storage_class: &str) -> Value {
    json!({"name": BUCKET, "creation_date": "2026-11-15", "location": "ENAM", "storage_class": storage_class})
}

fn bucket_resource() -> Value {
    json!({format!("com.cloudflare.edge.r2.bucket.{ACCOUNT}_default_{BUCKET}"): "*"})
}

fn token(id: &str, name: &str, resources: Value, groups: &[&str]) -> Value {
    let groups: Vec<Value> = groups.iter().map(|id| json!({"id": id, "name": "group"})).collect();
    json!({"id": id, "name": name, "status": "active",
           "policies": [{"id": "p", "effect": "allow", "resources": resources, "permission_groups": groups}]})
}

/// An account where everything already exists as it should.
fn provisioned() -> World {
    World {
        bucket: Some(bucket("Standard")),
        rules: vec![default_abort_rule(), grace_rule("rb-superseded-grace", GRACE_PREFIX, 14, true)],
        tokens: vec![
            token("t-writer", &format!("{BUCKET}-writer"), bucket_resource(), &[READ_GROUP, WRITE_GROUP]),
            token("t-reader", &format!("{BUCKET}-reader"), bucket_resource(), &[READ_GROUP]),
            token("t-metrics", &format!("{BUCKET}-metrics"), json!({format!("com.cloudflare.api.account.{ACCOUNT}"): "*"}), &[ANALYTICS_GROUP]),
        ],
        ..World::default()
    }
}

/// A named edit of the fake account.
type Edit = (&'static str, fn(&mut World));
/// Storage per bucket, operations per bucket and action, and the state.
type UsageCase = (Vec<(&'static str, u64)>, Vec<(&'static str, &'static str, u64)>, UsageState);

fn block<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime").block_on(future)
}

fn request(secrets: &Path, hosts: &[&str]) -> ProvisionRequest {
    ProvisionRequest { bucket: BUCKET.to_owned(), hosts: hosts.iter().map(|host| (*host).to_owned()).collect(), secrets: secrets.to_path_buf() }
}

fn run(fake: &Fake, secrets: &Path, hosts: &[&str], mode: Mode) -> Result<ProvisionReport, EvidenceError> {
    block(provision(&fake.api(), &request(secrets, hosts), mode))
}

fn status_of(report: &ProvisionReport, name: &str) -> Status {
    report.findings.iter().find(|finding| finding.name == name).unwrap_or_else(|| panic!("no finding {name}: {report:?}")).status
}

fn text(report: &ProvisionReport) -> String {
    evidence_client::canonical::canonical(&report.to_json())
}

#[cfg(unix)]
fn mode_of(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path).expect("metadata").permissions().mode() & 0o777
}

// --- Credentials and the API base -----------------------------------------------

#[test]
fn missing_or_invalid_management_credentials_are_invalid_input_naming_no_value() {
    let cases: [(&[(&str, &str)], &str); 4] = [
        (&[("CLOUDFLARE_API_TOKEN", TOKEN)], "CLOUDFLARE_ACCOUNT_ID is unset"),
        (&[("CLOUDFLARE_ACCOUNT_ID", ACCOUNT)], "CLOUDFLARE_API_TOKEN is unset"),
        (&[("CLOUDFLARE_ACCOUNT_ID", "NOT-AN-ACCOUNT"), ("CLOUDFLARE_API_TOKEN", TOKEN)], "CLOUDFLARE_ACCOUNT_ID must be"),
        (&[("CLOUDFLARE_ACCOUNT_ID", ACCOUNT), ("CLOUDFLARE_API_TOKEN", "has space")], "CLOUDFLARE_API_TOKEN must be"),
    ];
    for (variables, expected) in cases {
        let env = |name: &str| variables.iter().find(|(key, _)| *key == name).map(|(_, value)| (*value).to_owned());
        let error = Management::from_env(env).expect_err("refused");
        let message = error.to_string();
        assert!(matches!(error, EvidenceError::InvalidInput(_)), "{message}");
        assert!(message.contains(expected), "{message}");
        assert!(!message.contains(TOKEN) && !message.contains("NOT-AN-ACCOUNT") && !message.contains("has space"), "{message}");
    }
    let env = |name: &str| match name {
        "CLOUDFLARE_ACCOUNT_ID" => Some(ACCOUNT.to_owned()),
        "CLOUDFLARE_API_TOKEN" => Some(TOKEN.to_owned()),
        _ => None,
    };
    let debug = format!("{:?}", Management::from_env(env).expect("valid"));
    assert!(!debug.contains(TOKEN) && !debug.contains(ACCOUNT), "{debug}");
}

#[test]
fn the_api_base_is_https_or_loopback_http_only() {
    let base = |value: Option<&str>| api_base(|name: &str| (name == "CLOUDFLARE_API_BASE_URL").then(|| value.map(str::to_owned)).flatten());
    assert_eq!(base(None).expect("default"), "https://api.cloudflare.com/client/v4");
    assert_eq!(base(Some("https://example.test/v4/")).expect("https"), "https://example.test/v4");
    for loopback in ["http://127.0.0.1:9/client/v4", "http://localhost:9", "http://[::1]:9/x"] {
        assert!(base(Some(loopback)).is_ok(), "{loopback}");
    }
    for refused in ["http://api.cloudflare.com/client/v4", "http://127.0.0.2:9", "ftp://x"] {
        assert!(matches!(base(Some(refused)), Err(EvidenceError::InvalidInput(_))), "{refused}");
    }
}

// --- Bucket ------------------------------------------------------------------------

#[test]
fn inspect_reports_an_empty_account_missing_and_sends_no_write() {
    let fake = Fake::start(World::default());
    let secrets = tempfile::tempdir().expect("secrets");
    let report = run(&fake, secrets.path(), &["mac-studio"], Mode::Inspect).expect("inspects");
    assert_eq!(report.state, State::Missing);
    assert_eq!(report.writes, 0);
    assert!(fake.writes().is_empty(), "{:?}", fake.writes());
    for name in [BUCKET, "rb-superseded-grace", &format!("{BUCKET}-writer"), &format!("{BUCKET}-host-mac-studio")] {
        assert_eq!(status_of(&report, name), Status::Missing, "{name}");
    }
    assert!(std::fs::read_dir(secrets.path()).expect("dir").next().is_none(), "inspect writes no secret");
}

#[test]
fn apply_creates_the_bucket_rule_and_tokens_and_a_rerun_writes_nothing() {
    let fake = Fake::start(World::default());
    let secrets = tempfile::tempdir().expect("secrets");
    let report = run(&fake, secrets.path(), &["mac-studio"], Mode::Apply).expect("applies");
    assert_eq!(report.state, State::Converged, "{report:?}");
    assert_eq!(status_of(&report, BUCKET), Status::Created);
    assert_eq!(status_of(&report, "rb-superseded-grace"), Status::Created);
    assert_eq!(status_of(&report, "Default Multipart Abort Rule"), Status::Tolerated);
    for role in ["writer", "reader", "metrics", "host-mac-studio"] {
        assert_eq!(status_of(&report, &format!("{BUCKET}-{role}")), Status::Created, "{role}");
    }
    // One bucket, one lifecycle write keeping the default rule, four tokens.
    let writes = fake.writes();
    assert_eq!(writes.iter().map(|request| request.method.as_str()).collect::<Vec<_>>(), ["POST", "PUT", "POST", "POST", "POST", "POST"]);
    let rules: Value = serde_json::from_str(&writes[1].body).expect("rules");
    assert_eq!(rules["rules"], json!([default_abort_rule(), grace_rule("rb-superseded-grace", GRACE_PREFIX, 14, true)]));
    // Each token is scoped as its role requires.
    let created: Vec<Value> = writes[2..].iter().map(|request| serde_json::from_str(&request.body).expect("token")).collect();
    let scope = |name: &str| created.iter().find(|token| token["name"] == name).expect("created")["policies"].clone();
    assert_eq!(scope(&format!("{BUCKET}-reader"))[0]["permission_groups"], json!([{"id": READ_GROUP}]));
    assert_eq!(scope(&format!("{BUCKET}-host-mac-studio"))[0]["permission_groups"], json!([{"id": READ_GROUP}]));
    assert_eq!(scope(&format!("{BUCKET}-writer"))[0]["resources"], bucket_resource());
    assert_eq!(scope(&format!("{BUCKET}-metrics"))[0]["permission_groups"], json!([{"id": ANALYTICS_GROUP}]));

    let rerun = run(&fake, secrets.path(), &["mac-studio"], Mode::Apply).expect("reruns");
    assert_eq!(rerun.state, State::Converged);
    assert_eq!(rerun.writes, 0);
    assert_eq!(fake.writes().len(), writes.len(), "a converged apply sends no write");
}

#[test]
fn created_secrets_land_only_in_owner_restricted_files_with_the_derived_s3_secret() {
    let fake = Fake::start(World { tokens: provisioned().tokens.into_iter().skip(1).collect(), ..provisioned() });
    let secrets = tempfile::tempdir().expect("secrets");
    let report = run(&fake, secrets.path(), &["rig-1"], Mode::Apply).expect("applies");
    let writer = secret_file(secrets.path(), TokenRole::Writer, None);
    let host = secret_file(secrets.path(), TokenRole::Host, Some("rig-1"));
    let writer_id = report.findings.iter().find(|finding| finding.name == token_name(BUCKET, TokenRole::Writer, None)).and_then(|finding| finding.id.clone()).expect("an id");

    let text = std::fs::read_to_string(&writer).expect("writer secrets");
    let value = format!("value-of-{writer_id}");
    assert_eq!(
        text,
        format!(
            "EVIDENCE_R2_ENDPOINT=https://{ACCOUNT}.r2.cloudflarestorage.com\nEVIDENCE_R2_BUCKET={BUCKET}\nEVIDENCE_R2_ACCESS_KEY_ID={writer_id}\nEVIDENCE_R2_SECRET_ACCESS_KEY={}\n",
            s3_secret(&value)
        )
    );
    // The host file is a ready host configuration the client itself loads.
    let config = evidence_client::config::from_file(&host).expect("protected and valid").expect("present");
    assert_eq!(config.access, evidence_client::config::Access::ReadOnly);
    assert_eq!(config.settings.bucket, BUCKET);
    assert!(config.settings.access_key_id.starts_with("created-"));
    assert_eq!(config.settings.secret_access_key, s3_secret(&format!("value-of-{}", config.settings.access_key_id)));
    #[cfg(unix)]
    for path in [&writer, &host] {
        assert_eq!(mode_of(path), 0o600, "{}", path.display());
    }
    // No secret value and no account ID reach the report.
    let document = self::text(&report);
    assert!(!document.contains("value-of-") && !document.contains(ACCOUNT) && !document.contains(TOKEN), "{document}");
    assert!(document.contains(&writer.display().to_string().replace('\\', "\\\\")), "{document}");
}

#[test]
fn the_s3_secret_is_the_sha256_hex_of_the_token_value() {
    assert_eq!(s3_secret("abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
}

#[test]
fn a_correct_account_is_a_no_op_for_apply() {
    let fake = Fake::start(provisioned());
    let secrets = tempfile::tempdir().expect("secrets");
    let report = run(&fake, secrets.path(), &[], Mode::Apply).expect("applies");
    assert_eq!(report.state, State::Converged, "{report:?}");
    assert!(fake.writes().is_empty());
    assert!(std::fs::read_dir(secrets.path()).expect("dir").next().is_none());
}

#[test]
fn public_access_or_the_wrong_storage_class_is_drift_and_apply_changes_nothing() {
    let cases: [Edit; 3] = [
        ("InfrequentAccess", |world| world.bucket = Some(bucket("InfrequentAccess"))),
        ("r2.dev", |world| world.managed = true),
        ("evidence.example.com", |world| world.custom = vec![json!({"domain": "evidence.example.com", "enabled": true})]),
    ];
    for (name, edit) in cases {
        let mut world = provisioned();
        world.tokens.clear();
        edit(&mut world);
        let fake = Fake::start(world);
        let secrets = tempfile::tempdir().expect("secrets");
        let inspected = run(&fake, secrets.path(), &[], Mode::Inspect).expect("inspects");
        assert_eq!(inspected.state, State::Drift, "{name}");
        let applied = run(&fake, secrets.path(), &[], Mode::Apply).expect("refuses as a report");
        assert_eq!(applied.state, State::Drift, "{name}");
        assert!(text(&applied).contains("drift"), "{name}");
        assert!(fake.writes().is_empty(), "{name}: {:?}", fake.writes());
        assert!(fake.with(|world| world.bucket.is_some()), "{name}: nothing is deleted");
    }
}

// --- Lifecycle -----------------------------------------------------------------------

#[test]
fn an_absent_grace_rule_is_added_beside_the_tolerated_default_and_nothing_else() {
    let mut world = provisioned();
    world.rules = vec![default_abort_rule()];
    let fake = Fake::start(world);
    let secrets = tempfile::tempdir().expect("secrets");
    let report = run(&fake, secrets.path(), &[], Mode::Apply).expect("applies");
    assert_eq!(report.state, State::Converged);
    let writes = fake.writes();
    assert_eq!(writes.len(), 1, "{writes:?}");
    assert_eq!(writes[0].method, "PUT");
    assert_eq!(fake.with(|world| world.rules.clone()), [default_abort_rule(), grace_rule("rb-superseded-grace", GRACE_PREFIX, 14, true)]);
}

#[test]
fn a_bucket_without_any_rule_gets_only_the_grace_rule() {
    let mut world = provisioned();
    world.rules.clear();
    let fake = Fake::start(world);
    let secrets = tempfile::tempdir().expect("secrets");
    run(&fake, secrets.path(), &[], Mode::Apply).expect("applies");
    assert_eq!(fake.with(|world| world.rules.clone()), [grace_rule("rb-superseded-grace", GRACE_PREFIX, 14, true)]);
}

#[test]
fn a_foreign_or_wrong_lifecycle_rule_is_drift_refused_and_kept() {
    let foreign = [
        ("expire-everything", grace_rule("expire-everything", "", 30, true)),
        ("wrong-prefix", grace_rule("wrong-prefix", "rb/", 14, true)),
        ("wrong-days", grace_rule("wrong-days", GRACE_PREFIX, 30, true)),
        ("disabled-grace", grace_rule("disabled-grace", GRACE_PREFIX, 14, false)),
        ("tiering", json!({"id": "tiering", "enabled": true, "conditions": {"prefix": ""},
            "storageClassTransitions": [{"condition": {"maxAge": 86400, "type": "Age"}, "storageClass": "InfrequentAccess"}]})),
    ];
    for (id, rule) in foreign {
        let mut world = provisioned();
        world.rules.push(rule.clone());
        let fake = Fake::start(world);
        let secrets = tempfile::tempdir().expect("secrets");
        let report = run(&fake, secrets.path(), &[], Mode::Apply).expect("refuses as a report");
        assert_eq!(report.state, State::Drift, "{id}");
        assert_eq!(status_of(&report, id), Status::Drift, "{id}");
        assert!(fake.writes().is_empty(), "{id}");
        assert!(fake.with(|world| world.rules.contains(&rule)), "{id}: never removed");
    }
}

// --- Tokens --------------------------------------------------------------------------

#[test]
fn wrongly_scoped_inactive_duplicate_or_extra_tokens_are_drift_and_never_revoked() {
    let cases: [Edit; 5] = [
        ("writer scoped as a reader", |world| world.tokens[0] = token("t-writer", &format!("{BUCKET}-writer"), bucket_resource(), &[READ_GROUP])),
        ("reader scoped to the account", |world| world.tokens[1] = token("t-reader", &format!("{BUCKET}-reader"), json!({format!("com.cloudflare.api.account.{ACCOUNT}"): "*"}), &[READ_GROUP])),
        ("disabled metrics", |world| world.tokens[2]["status"] = json!("disabled")),
        ("duplicate reader", |world| { let copy = world.tokens[1].clone(); world.tokens.push(copy) }),
        ("extra token", |world| world.tokens.push(token("t-old", &format!("{BUCKET}-old"), bucket_resource(), &[READ_GROUP]))),
    ];
    for (case, edit) in cases {
        let mut world = provisioned();
        edit(&mut world);
        let before = world.tokens.clone();
        let fake = Fake::start(world);
        let secrets = tempfile::tempdir().expect("secrets");
        let report = run(&fake, secrets.path(), &["new-host"], Mode::Apply).expect("refuses as a report");
        assert_eq!(report.state, State::Drift, "{case}");
        assert!(fake.writes().is_empty(), "{case}: nothing created or revoked");
        assert_eq!(fake.with(|world| world.tokens.clone()), before, "{case}");
        assert!(!text(&report).contains(ACCOUNT), "{case}: the account ID is redacted");
    }
}

#[test]
fn every_token_page_is_read_and_other_host_tokens_are_recognized() {
    let mut world = provisioned();
    for index in 0..120 {
        world.tokens.insert(0, token(&format!("other-{index}"), &format!("unrelated-{index}"), json!({}), &[]));
    }
    world.tokens.push(token("t-host", &format!("{BUCKET}-host-old-rig"), bucket_resource(), &[READ_GROUP]));
    let fake = Fake::start(world);
    let secrets = tempfile::tempdir().expect("secrets");
    let report = run(&fake, secrets.path(), &[], Mode::Inspect).expect("inspects");
    assert_eq!(report.state, State::Converged, "{report:?}");
    assert_eq!(status_of(&report, &format!("{BUCKET}-host-old-rig")), Status::Ok);
    let pages = fake.requests().iter().filter(|request| request.path.ends_with("/tokens")).count();
    assert_eq!(pages, 3, "124 tokens at 50 a page");
}

#[test]
fn an_existing_host_writer_is_reported_as_drift() {
    let mut world = provisioned();
    let host = format!("{BUCKET}-host-old-rig");
    world.tokens.push(token("t-host", &host, bucket_resource(), &[READ_GROUP, WRITE_GROUP]));
    let fake = Fake::start(world);
    let secrets = tempfile::tempdir().unwrap();
    let report = run(&fake, secrets.path(), &[], Mode::Inspect).unwrap();
    assert_eq!(status_of(&report, &host), Status::Drift);
    assert!(fake.writes().is_empty());
}

#[test]
fn a_secret_file_already_in_place_refuses_apply_before_any_write() {
    let fake = Fake::start(World::default());
    let secrets = tempfile::tempdir().expect("secrets");
    std::fs::write(secret_file(secrets.path(), TokenRole::Reader, None), "old").expect("an old file");
    let error = run(&fake, secrets.path(), &[], Mode::Apply).expect_err("refused");
    assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error}");
    assert!(fake.writes().is_empty(), "{:?}", fake.writes());
}

#[test]
fn a_created_token_answered_without_its_value_is_unavailable_and_names_the_token() {
    let mut world = provisioned();
    world.tokens.remove(1);
    world.overrides.insert("POST /tokens".to_owned(), (200, envelope(json!({"id": "t-9", "name": "x"}))));
    let fake = Fake::start(world);
    let secrets = tempfile::tempdir().expect("secrets");
    let error = run(&fake, secrets.path(), &[], Mode::Apply).expect_err("unavailable");
    let message = error.to_string();
    assert!(matches!(error, EvidenceError::Unavailable(_)), "{message}");
    assert!(message.contains("t-9") && message.contains("revoke it"), "{message}");
    assert!(std::fs::read_dir(secrets.path()).expect("dir").next().is_none(), "no secret file");
}

#[test]
fn an_invalid_or_repeated_host_name_is_refused_before_any_request() {
    let fake = Fake::start(World::default());
    let secrets = tempfile::tempdir().expect("secrets");
    for hosts in [&["Mac Studio"][..], &["-x"], &["a", "a"], &[""]] {
        assert!(matches!(run(&fake, secrets.path(), hosts, Mode::Apply), Err(EvidenceError::InvalidInput(_))), "{hosts:?}");
    }
    assert!(fake.requests().is_empty());
}

// --- Response robustness ---------------------------------------------------------------

/// Applies with one route answering `body`, and returns the error; the
/// default outcome is a located error with nothing applied.
fn refused_with(route: &str, body: String) -> String {
    let mut world = provisioned();
    world.overrides.insert(route.to_owned(), (200, body));
    let fake = Fake::start(world);
    let secrets = tempfile::tempdir().expect("secrets");
    let error = run(&fake, secrets.path(), &[], Mode::Apply).expect_err("refused");
    assert!(fake.writes().is_empty(), "{route}: nothing applied: {:?}", fake.writes());
    let message = error.to_string();
    assert!(matches!(error, EvidenceError::Malformed { .. }), "{route}: {message}");
    assert!(!message.contains(ACCOUNT) && !message.contains(TOKEN), "{message}");
    message
}

/// Each `(edit, expected)` shape of one member, against a control.
fn walk(route: &str, control: Value, pointer: &str, shapes: &[(Option<Value>, &str)]) {
    let mut world = provisioned();
    world.overrides.insert(route.to_owned(), (200, control.to_string()));
    let fake = Fake::start(world);
    let secrets = tempfile::tempdir().expect("secrets");
    assert_eq!(run(&fake, secrets.path(), &[], Mode::Apply).expect("the control applies").state, State::Converged);
    for (shape, expected) in shapes {
        let mut edited = control.clone();
        let (parent, member) = pointer.rsplit_once('/').expect("a member pointer");
        let target = edited.pointer_mut(parent).unwrap_or_else(|| panic!("{parent}")).as_object_mut().expect("an object");
        match shape {
            None => {
                target.remove(member);
            }
            Some(value) => {
                target.insert(member.to_owned(), value.clone());
            }
        }
        let message = refused_with(route, edited.to_string());
        assert!(message.contains(&format!("{pointer} {expected}")), "{route} {pointer}: {message}");
    }
}

fn string_shapes() -> Vec<(Option<Value>, &'static str)> {
    vec![(None, "is absent"), (Some(Value::Null), "is null"), (Some(json!(7)), "must be a string"), (Some(json!("")), "is empty")]
}

#[test]
fn bucket_and_public_access_fields_are_located_when_absent_null_mistyped_or_empty() {
    let route = format!("GET /r2/buckets/{BUCKET}");
    let control = json!({"success": true, "errors": [], "result": bucket("Standard")});
    walk(&route, control.clone(), "/result/storage_class", &string_shapes());
    walk(&route, control.clone(), "/result/name", &string_shapes());
    walk(&route, control, "/result", &[(None, "is absent"), (Some(Value::Null), "is null")]);
    // With the bucket present, its domains are read.
    let mut world = World { bucket: Some(bucket("Standard")), ..World::default() };
    world.overrides.insert(format!("GET /r2/buckets/{BUCKET}/domains/managed"), (200, envelope(json!({"enabled": "false"}))));
    let fake = Fake::start(world);
    let secrets = tempfile::tempdir().expect("secrets");
    let error = run(&fake, secrets.path(), &[], Mode::Inspect).expect_err("refused");
    assert!(error.to_string().contains("/result/enabled must be a boolean"), "{error}");
    let route = format!("GET /r2/buckets/{BUCKET}/domains/custom");
    for (domains, expected) in [(Value::Null, "/result/domains is null"), (json!("x"), "/result/domains must be a list"), (json!([1]), "/result/domains/0 must be an object"), (json!([{"enabled": true}]), "/result/domains/0/domain is absent")] {
        let mut world = World { bucket: Some(bucket("Standard")), ..World::default() };
        world.overrides.insert(route.clone(), (200, envelope(json!({"domains": domains}))));
        let fake = Fake::start(world);
        let error = run(&fake, secrets.path(), &[], Mode::Inspect).expect_err("refused");
        assert!(error.to_string().contains(expected), "{expected}: {error}");
    }
}

#[test]
fn lifecycle_rule_fields_are_located_and_an_empty_list_is_valid() {
    let route = format!("GET /r2/buckets/{BUCKET}/lifecycle");
    let check = |rules: Value, expected: &str| {
        let mut world = World { bucket: Some(bucket("Standard")), ..World::default() };
        world.overrides.insert(route.clone(), (200, envelope(json!({"rules": rules}))));
        let fake = Fake::start(world);
        let secrets = tempfile::tempdir().expect("secrets");
        let error = run(&fake, secrets.path(), &[], Mode::Apply).expect_err("refused");
        assert!(fake.writes().is_empty(), "{expected}");
        assert!(error.to_string().contains(expected), "{expected}: {error}");
    };
    check(Value::Null, "/result/rules is null");
    check(json!("rules"), "/result/rules must be a list");
    check(json!([default_abort_rule(), 1]), "/result/rules/1 must be an object");
    check(json!([1, 2]), "/result/rules/0 must be an object");
    let rule = grace_rule("g", GRACE_PREFIX, 14, true);
    for (pointer, value, expected) in [
        ("/id", Value::Null, "/result/rules/0/id is null"),
        ("/enabled", json!("true"), "/result/rules/0/enabled must be a boolean"),
        ("/conditions", Value::Null, "/result/rules/0/conditions is null"),
        ("/conditions/prefix", json!(1), "/result/rules/0/conditions/prefix must be a string"),
        ("/deleteObjectsTransition/condition/maxAge", json!("1209600"), "maxAge must be a non-negative integer"),
        ("/deleteObjectsTransition/condition/type", Value::Null, "condition/type is null"),
    ] {
        let mut edited = rule.clone();
        let (parent, member) = pointer.rsplit_once('/').expect("member");
        edited.pointer_mut(parent).expect("parent").as_object_mut().expect("object").insert(member.to_owned(), value);
        check(json!([edited]), expected);
    }
    // Empty is valid: the grace rule is missing and apply adds it.
    let mut world = World { bucket: Some(bucket("Standard")), ..World::default() };
    world.rules.clear();
    let fake = Fake::start(world);
    let secrets = tempfile::tempdir().expect("secrets");
    let report = run(&fake, secrets.path(), &[], Mode::Inspect).expect("inspects");
    assert_eq!(status_of(&report, "rb-superseded-grace"), Status::Missing);
}

#[test]
fn token_and_permission_group_fields_are_located() {
    let listing = |result: Value, info: Value| json!({"success": true, "errors": [], "result": result, "result_info": info}).to_string();
    let info = json!({"count": 1, "total_count": 1});
    let good = token("t", "x", json!({}), &[READ_GROUP]);
    let mut edits: Vec<(Value, Value, &str)> = vec![
        (json!([good.clone()]), Value::Null, "/result_info is null"),
        (json!([good.clone()]), json!({"count": "1", "total_count": 1}), "/result_info/count must be a non-negative integer"),
        (json!([good.clone()]), json!({"count": 1}), "/result_info/total_count is absent"),
        (json!([good.clone()]), json!({"count": 2, "total_count": 2}), "/result_info/count is 2, but the page lists 1"),
        (json!("tokens"), info.clone(), "/result must be a list"),
        (json!([good.clone(), 3]), json!({"count": 2, "total_count": 2}), "/result/1 must be an object"),
    ];
    for (pointer, value, expected) in [
        ("/id", Value::Null, "/result/0/id is null"),
        ("/name", json!(""), "/result/0/name is empty"),
        ("/policies", json!({}), "/result/0/policies must be a list"),
    ] {
        let mut edited = good.clone();
        edited.as_object_mut().expect("object").insert(pointer[1..].to_owned(), value);
        edits.push((json!([edited]), info.clone(), expected));
    }
    let mut edited = good.clone();
    edited["policies"][0]["permission_groups"] = json!([{"id": 5}]);
    edits.push((json!([edited]), info.clone(), "/result/0/policies/0/permission_groups/0/id must be a string"));
    let mut world_route = "GET /tokens".to_owned();
    for (result, info, expected) in edits {
        let message = refused_with(&world_route, listing(result, info));
        assert!(message.contains(expected), "{expected}: {message}");
    }
    world_route = "GET /tokens/permission_groups".to_owned();
    let message = refused_with(&world_route, envelope(json!([{"id": "g", "name": 1}])));
    assert!(message.contains("/result/0/name must be a string"), "{message}");
}

#[test]
fn the_envelope_is_strict_json_with_a_success_flag() {
    let route = format!("GET /r2/buckets/{BUCKET}");
    let good = envelope(bucket("Standard"));
    let duplicate = good.replacen("\"success\":true", "\"success\":true,\"success\":true", 1);
    assert!(refused_with(&route, duplicate).contains("duplicate-key"));
    assert!(refused_with(&route, format!("{good} trailing")).contains("trailing-content"));
    assert!(refused_with(&route, json!({"result": bucket("Standard")}).to_string()).contains("/success is absent"));
    // `success: false`, 401, and 5xx are not located shape errors.
    for (status, body, unauthorized) in [(200, failure(10000), false), (401, failure(10000), true), (403, failure(9109), true), (503, String::new(), false)] {
        let mut world = World::default();
        world.overrides.insert(route.clone(), (status, body));
        let fake = Fake::start(world);
        let secrets = tempfile::tempdir().expect("secrets");
        let error = run(&fake, secrets.path(), &[], Mode::Inspect).expect_err("refused");
        assert_eq!(matches!(error, EvidenceError::Unauthorized(_)), unauthorized, "{status}: {error}");
        assert_eq!(error.exit_code(), 7, "{status}");
    }
}

// --- Usage ---------------------------------------------------------------------------

fn analytics(storage: &[(&str, u64)], operations: &[(&str, &str, u64)]) -> String {
    let storage: Vec<Value> = storage.iter().map(|(bucket, bytes)| json!({"max": {"payloadSize": bytes, "metadataSize": 0}, "dimensions": {"bucketName": bucket}})).collect();
    let operations: Vec<Value> = operations.iter().map(|(bucket, action, requests)| json!({"sum": {"requests": requests}, "dimensions": {"actionType": action, "bucketName": bucket}})).collect();
    json!({"data": {"viewer": {"accounts": [{"r2StorageAdaptiveGroups": storage, "r2OperationsAdaptiveGroups": operations}]}}, "errors": null}).to_string()
}

fn usage_with(status: u16, body: String) -> evidence_client::operator::usage::UsageReport {
    let fake = Fake::start(World { graphql: Some((status, body)), ..World::default() });
    let report = block(usage(&fake.api(), NOW));
    let query = fake.requests().into_iter().find(|request| request.path.ends_with("/graphql")).expect("queried");
    let variables: Value = serde_json::from_str(&query.body).expect("a query");
    assert_eq!(variables["variables"]["start"], "2026-11-01T00:00:00Z");
    assert_eq!(variables["variables"]["accountTag"], ACCOUNT);
    report
}

#[test]
fn usage_below_seventy_percent_is_ok_and_aggregates_every_bucket() {
    let report = usage_with(200, analytics(
        &[(BUCKET, 2_000_000_000), ("other-bucket", 1_000_000_000)],
        &[(BUCKET, "PutObject", 100_000), ("other-bucket", "ListObjects", 50_000), (BUCKET, "GetObject", 1_000_000), ("other-bucket", "HeadObject", 500_000), (BUCKET, "DeleteObject", 9)],
    ));
    assert_eq!(report.state, UsageState::Ok, "{}", report.reason);
    let [storage, class_a, class_b] = report.meters.expect("meters");
    assert_eq!((storage.used, class_a.used, class_b.used), (3_000_000_000, 150_000, 1_500_000));
    assert_eq!(report.buckets["other-bucket"].class_a, 50_000);
    assert_eq!(report.buckets[BUCKET].free, 9);
    assert_eq!(storage.per_mille(), 300);
}

/// Live Cloudflare answers carry account-level operations (`ListBuckets`)
/// with `"bucketName": ""`; the first live run read them as malformed.
#[test]
fn account_level_operations_with_an_empty_bucket_name_count_toward_the_meters() {
    let live_row = json!({"dimensions": {"actionType": "ListBuckets", "bucketName": ""}, "sum": {"requests": 17}});
    let mut answer: Value = serde_json::from_str(&analytics(&[(BUCKET, 1_000)], &[(BUCKET, "PutObject", 3)])).expect("json");
    answer["data"]["viewer"]["accounts"][0]["r2OperationsAdaptiveGroups"].as_array_mut().expect("list").push(live_row);
    let report = usage_with(200, answer.to_string());
    assert_eq!(report.state, UsageState::Ok, "{}", report.reason);
    let [storage, class_a, _] = report.meters.expect("meters");
    assert_eq!((storage.used, class_a.used), (1_000, 20));
    assert_eq!(report.account_operations.class_a, 17);
    assert_eq!(report.buckets.keys().collect::<Vec<_>>(), [BUCKET], "no bucket is invented for the account");
    assert_eq!(report.buckets[BUCKET].class_a, 3);
    let document = evidence_client::canonical::canonical(&report.to_json());
    assert!(document.contains("\"account_operations\":{\"class_a\":17,\"class_b\":0,\"free\":0}"), "{document}");

    let empty_storage = analytics(&[("", 1)], &[]);
    let null_operation = analytics(&[], &[(BUCKET, "ListBuckets", 1)]).replace("\"bucketName\":\"rusty-biscuit-evidence\"", "\"bucketName\":null");
    let absent_operation = analytics(&[], &[(BUCKET, "ListBuckets", 1)]).replace(",\"bucketName\":\"rusty-biscuit-evidence\"", "");
    for (body, expected) in [
        (empty_storage, "r2StorageAdaptiveGroups/0/dimensions/bucketName is empty"),
        (null_operation, "r2OperationsAdaptiveGroups/0/dimensions/bucketName is null"),
        (absent_operation, "r2OperationsAdaptiveGroups/0/dimensions/bucketName is absent"),
    ] {
        let report = usage_with(200, body.clone());
        assert_eq!(report.state, UsageState::Unavailable, "{body}");
        assert!(report.reason.contains(expected), "{expected}: {}", report.reason);
    }
}

#[test]
fn usage_alerts_at_exactly_seventy_percent_of_any_allowance_and_not_at_69_9() {
    let cases: [UsageCase; 5] = [
        (vec![], vec![(BUCKET, "PutObject", 700_000)], UsageState::Alert),
        (vec![], vec![(BUCKET, "PutObject", 699_000)], UsageState::Ok),
        (vec![], vec![(BUCKET, "PutObject", 400_000), ("other", "CopyObject", 300_000)], UsageState::Alert),
        (vec![(BUCKET, 6_990_000_000)], vec![], UsageState::Ok),
        (vec![(BUCKET, 4_000_000_000), ("other", 3_000_000_000)], vec![(BUCKET, "GetObject", 7_000_000)], UsageState::Alert),
    ];
    for (storage, operations, expected) in cases {
        let report = usage_with(200, analytics(&storage, &operations));
        assert_eq!(report.state, expected, "{storage:?} {operations:?}: {}", report.reason);
    }
    let report = usage_with(200, analytics(&[], &[(BUCKET, "PutObject", 699_000)]));
    assert_eq!(report.meters.expect("meters")[1].per_mille(), 699);
}

#[test]
fn operations_are_classified_as_the_pricing_page_bills_them() {
    for action in ["PutObject", "CopyObject", "ListObjects", "CreateMultipartUpload", "UploadPart", "CompleteMultipartUpload"] {
        assert_eq!(classify(action), Some(OperationClass::A), "{action}");
    }
    for action in ["GetObject", "HeadObject"] {
        assert_eq!(classify(action), Some(OperationClass::B), "{action}");
    }
    assert_eq!(classify("DeleteObject"), Some(OperationClass::Free));
    let report = usage_with(200, analytics(&[], &[(BUCKET, "SomethingNew", 5)]));
    assert_eq!(report.meters.expect("meters")[1].used, 5, "an unknown action counts as Class A");
    assert_eq!(report.unclassified["SomethingNew"], 5);
}

#[test]
fn unreadable_metrics_are_unavailable_never_ok() {
    let good = analytics(&[(BUCKET, 1)], &[]);
    let cases = [
        (401, String::new(), "HTTP 401"),
        (200, format!("{good}x"), "trailing-content"),
        (200, good.replacen("\"errors\":null", "\"errors\":null,\"errors\":null", 1), "duplicate-key"),
        (200, json!({"data": null, "errors": [{"message": "not authorized for that account"}]}).to_string(), "not authorized for that account"),
        (200, json!({"data": {"viewer": {"accounts": []}}}).to_string(), "/data/viewer/accounts lists 0 accounts"),
        (200, json!({"errors": null}).to_string(), "/data is absent"),
        (200, json!({"data": {"viewer": {"accounts": [{"r2StorageAdaptiveGroups": null, "r2OperationsAdaptiveGroups": []}]}}}).to_string(), "r2StorageAdaptiveGroups is null"),
        (200, good.replace("\"payloadSize\":1", "\"payloadSize\":1.5"), "payloadSize must be a non-negative integer"),
        (200, analytics(&[], &[(BUCKET, "PutObject", 1)]).replace("\"requests\":1", "\"requests\":\"1\""), "requests must be a non-negative integer"),
        (200, good.replace("\"bucketName\":\"rusty-biscuit-evidence\"", "\"bucketName\":null"), "bucketName is null"),
        (200, good.replace("\"dimensions\":{\"bucketName\":\"rusty-biscuit-evidence\"},", ""), "/dimensions is absent"),
        (200, json!({"data": {"viewer": {"accounts": [{"r2StorageAdaptiveGroups": [1], "r2OperationsAdaptiveGroups": []}]}}}).to_string(), "/r2StorageAdaptiveGroups/0 must be an object"),
    ];
    for (status, body, expected) in cases {
        let report = usage_with(status, body.clone());
        assert_eq!(report.state, UsageState::Unavailable, "{body}");
        assert!(report.meters.is_none());
        assert!(report.reason.contains(expected), "{expected}: {}", report.reason);
        assert!(!report.reason.contains(ACCOUNT) && !report.reason.contains(TOKEN), "{}", report.reason);
    }
}

#[test]
fn a_transport_failure_is_retried_with_the_injected_delay_and_then_unavailable() {
    let fake = Fake::start(World { close_before_reply: true, ..World::default() });
    let delays = Arc::new(Mutex::new(Vec::new()));
    let report = block(usage(&client(&fake.base(), delays.clone()), NOW));
    assert_eq!(report.state, UsageState::Unavailable);
    assert!(report.reason.contains("after 3 attempts"), "{}", report.reason);
    assert_eq!(*delays.lock().expect("lock"), [Duration::from_millis(100), Duration::from_millis(200)]);
    assert_eq!(fake.requests().len(), 3);
}

#[test]
fn a_failed_write_is_sent_once() {
    let mut world = World::default();
    world.overrides.insert("POST /r2/buckets".to_owned(), (503, String::new()));
    let fake = Fake::start(world);
    let secrets = tempfile::tempdir().expect("secrets");
    let error = run(&fake, secrets.path(), &[], Mode::Apply).expect_err("unavailable");
    assert!(matches!(error, EvidenceError::Unavailable(_)), "{error}");
    assert_eq!(fake.writes().len(), 1);
}

// --- Journal -------------------------------------------------------------------------

#[test]
fn journal_lines_carry_ids_and_no_secret_in_an_owner_only_file() {
    let home = tempfile::tempdir().expect("home");
    let path = journal_path(home.path());
    assert!(path.ends_with(Path::new(".rusty-biscuit/evidence-client/operations/journal.jsonl")));
    let mut journal = Journal::open(&path).expect("opens");
    let entry = |result: Json| Entry {
        time: NOW + 3661,
        command: "operator provision apply".to_owned(),
        outcome: "converged".to_owned(),
        resources: vec![format!("bucket:{BUCKET}"), "token:writer:created-1".to_owned()],
        result,
    };
    journal.append(&entry(Json::Object(Object::new())), &[TOKEN, ACCOUNT]).expect("appends");
    journal.append(&entry(Json::Object(Object::new())), &[TOKEN, ACCOUNT]).expect("appends again");
    let mut leaking = Object::new();
    leaking.insert("detail", Json::string(&format!("{ACCOUNT}!")));
    let error = journal.append(&entry(Json::Object(leaking)), &[TOKEN, ACCOUNT]).expect_err("refused");
    assert!(matches!(error, EvidenceError::Integrity(_)));

    let text = std::fs::read_to_string(&path).expect("journal");
    let lines: Vec<Value> = text.lines().map(|line| serde_json::from_str(line).expect("a JSON line")).collect();
    assert_eq!(lines.len(), 2, "the refused entry wrote nothing");
    assert_eq!(lines[0]["timestamp"], "2026-11-15T01:01:01Z");
    assert_eq!(lines[0]["resources"], json!([format!("bucket:{BUCKET}"), "token:writer:created-1"]));
    assert!(!text.contains(ACCOUNT) && !text.contains(TOKEN));
    #[cfg(unix)]
    assert_eq!(mode_of(&path), 0o600);
}

/// A journal this client creates where new files default to
/// `Administrators` is owned by its user and accepts entries; an existing
/// journal owned by `Administrators` is still refused.
#[cfg(windows)]
#[test]
fn a_journal_created_where_new_files_default_to_administrators_is_owned_by_this_user() {
    use crate::common::windows_owner::{ADMINISTRATORS, make_administrators_the_default_owner};

    // Not elevated, the default cannot be moved, and only the ordinary
    // creation below is proved.
    let forced = make_administrators_the_default_owner();
    let home = tempfile::tempdir().expect("home");
    let path = journal_path(home.path());
    let entry = Entry {
        time: NOW,
        command: "operator usage".to_owned(),
        outcome: "read".to_owned(),
        resources: vec![format!("bucket:{BUCKET}")],
        result: Json::Object(Object::new()),
    };
    Journal::open(&path).expect("a new journal opens").append(&entry, &[TOKEN]).expect("appends");
    Journal::open(&path).expect("the created journal reopens").append(&entry, &[TOKEN]).expect("appends again");
    assert_eq!(std::fs::read_to_string(&path).expect("journal").lines().count(), 2);

    if forced {
        let foreign = path.with_file_name("foreign.jsonl");
        std::fs::write(&foreign, "").expect("a file this client did not restrict");
        let error = Journal::open(&foreign).expect_err("owned by Administrators");
        assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error}");
        assert!(error.to_string().contains(ADMINISTRATORS), "{error}");
    }
}

#[cfg(unix)]
#[test]
fn an_unprotected_journal_or_secrets_directory_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().expect("home");
    let path = home.path().join("journal.jsonl");
    std::fs::write(&path, "").expect("journal");
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("chmod");
    let error = Journal::open(&path).expect_err("refused");
    assert!(matches!(error, EvidenceError::InvalidInput(_)), "{error}");
    assert!(error.to_string().contains("mode 0644"), "{error}");
}

// --- Inventory -------------------------------------------------------------------------

fn context() -> RepositoryContext {
    RepositoryContext::rusty_biscuit()
}

fn report(run: &str) -> String {
    format!("<testsuites tests=\"10\" name=\"{run}\"/>")
}

fn sha256(bytes: &[u8]) -> String {
    biscuit_hash::sha256_hash_bytes(bytes)
}

/// One complete pre-push observation of `alpha` L1.
fn observation(outcome: &str, run: &str) -> Value {
    let passed = outcome == "pass";
    let mut cell = json!({
        "backends": [], "completion": "complete",
        "counts": {"errored": 0, "failed": if passed { 0 } else { 1 }, "passed": if passed { 9 } else { 8 }, "skipped": 1, "total": 10},
        "duration_s": 35, "exit_code": if passed { 0 } else { 100 }, "gate": "L1",
        "gate_input_identity": "deadbeefcafe", "outcome": outcome, "package": "alpha", "report": "alpha-L1.xml",
    });
    if !passed {
        cell["failed_tests"] = json!(["alpha::tests::broken"]);
    }
    let content = report(run);
    let mut observation = json!({
        "base": "a".repeat(40), "cell": cell, "completion": "complete",
        "producer": {"host": {"kernel": "Darwin 27.0.0", "os": "MacOS", "report_dir": format!("/evidence/{run}")}, "kind": "hook"},
        "reports": [{"bytes": content.len(), "path": "alpha-L1.xml", "sha256": sha256(content.as_bytes()), "store": "host-dir"}],
        "scope_identity": "0123456789abcdef",
    });
    let body = load_strict(observation.to_string().as_bytes(), usize::MAX).expect("loads").as_object().expect("object").clone();
    observation["observation_id"] = observation_identity(&body).into();
    observation
}

struct Reports(BTreeMap<String, Bytes>);

#[async_trait]
impl BlobSource for Reports {
    async fn blob(&self, sha256: &str) -> Result<Option<Bytes>, EvidenceError> {
        Ok(self.0.get(sha256).cloned())
    }
}

/// Appends a pass on `c1` and a failure on `c2` (neither superseded here)
/// to `alpha`'s macOS record at one tree.
fn append_mixed(store: &MemoryStore) {
    let tree = "b".repeat(40);
    let runs = [("pass", "run-pass", "1".repeat(40)), ("fail", "run-fail", "2".repeat(40))];
    let mut groups = Vec::new();
    let mut attachments = Vec::new();
    let mut reports = BTreeMap::new();
    for (outcome, run, head) in &runs {
        let observation = observation(outcome, run);
        let bytes = json!({"schema_version": 3, "environment": "macos-latest", "head": head, "tree": tree, "observations": [observation]}).to_string().into_bytes();
        let id = observation["observation_id"].as_str().expect("id").to_owned();
        assert!(parse_collection(&bytes, 1 << 20).is_ok());
        groups.push(CollectionGroup::from_original(&bytes, &[id.as_str()]).expect("a group"));
        let content = report(run);
        attachments.push(Attachment {
            observation_id: id,
            reference_kind: ReferenceKind::Report,
            original_reference: "alpha-L1.xml".to_owned(),
            original_digest: sha256(content.as_bytes()),
            availability: Availability::Available(BlobRef::of(content.as_bytes())),
        });
        reports.insert(sha256(content.as_bytes()), Bytes::from(content));
    }
    let cell = CellKey { package: "alpha".into(), environment: "macos-latest".into(), gate: "L1".into() };
    let header = CellRecordHeader { repository_id: context().repository_id, scope: Scope::Main.label(), cell, inputs: format!("tree-{tree}") };
    let record = CellRecord::new(header, groups, Vec::new(), attachments).expect("a record");
    let keys = Keys::new(&context());
    ready(append_record(store, &keys, &Scope::Main, &InputDescriptor::Tree(ObjectId(tree)), &record, &Reports(reports))).expect("appends");
}

#[test]
fn the_inventory_counts_each_class_and_reads_every_indexed_record() {
    let store = MemoryStore::new().with_page_size(2);
    append_mixed(&store);
    store.insert("rb/releases/alpha-v1%2E0%2E0.json", vec![0u8; 100]);
    store.insert("rb/superseded/2026-11-01/revisions/main/x.json", vec![0u8; 30]);
    store.insert("rb/maintenance/sweeps/latest.json", vec![0u8; 7]);
    store.insert("rb/maintenance/pages/p.json", vec![0u8; 5]);
    store.insert("other-repository/blob", vec![0u8; 999]);
    let head = "4".repeat(40);
    for member in ["admission.json", "post-merge-record.json", "manifest.json"] {
        store.insert(&format!("rb/runs/900/1/{member}"), vec![0u8; 11]);
    }
    store.insert(&format!("rb/runs/by-head/{head}/900/1/started.json"), vec![0u8; 3]);
    store.insert(&format!("rb/runs/by-head/{head}/900/1/ref.json"), vec![0u8; 3]);
    store.insert(&format!("rb/runs/by-head/{head}/900/2/started.json"), vec![0u8; 3]);
    store.insert(&format!("rb/runs/900/1/audit/{}.json", "e".repeat(64)), vec![0u8; 13]);
    store.insert(&format!("rb/runs/anchor-certifications/wsl2-ubuntu/{}/{}.json", "a".repeat(64), "d".repeat(64)), vec![0u8; 17]);

    let before = store.calls().len();
    let report = ready(inventory(&store, &context())).expect("inventories");
    let classes: BTreeMap<&str, (u64, u64)> = report.classes.iter().map(|(name, tally)| (name.as_str(), (tally.objects, tally.bytes))).collect();
    assert_eq!(classes["indexes"].0, 1);
    assert_eq!(classes["revisions"].0, 1);
    assert_eq!(classes["blobs"].0, 2, "the two reports");
    assert_eq!(classes["release_pins"], (1, 100));
    assert_eq!(classes["grace_copies"], (1, 30));
    assert_eq!(classes["sweeps"], (1, 7));
    assert_eq!(classes["maintenance"], (1, 5));
    assert_eq!(classes["run_records"], (3, 33));
    assert_eq!(classes["run_index"], (3, 9));
    assert_eq!(classes["run_audits"], (1, 13));
    assert_eq!(classes["anchor_certifications"], (1, 17));
    assert_eq!((report.run_index_heads, report.run_record_gets), (1, 5 + 4), "one finished and one unfinished attempt");
    assert!(!classes.contains_key("other"), "another repository's keys are not listed: {classes:?}");
    assert_eq!(report.total.objects, report.classes.values().map(|tally| tally.objects).sum::<u64>());
    assert_eq!((report.records, report.mixed_outcome_records), (1, 1));
    assert_eq!((report.record_gets, report.proof_gets), (2, 1), "one index and revision; the pass's one report");
    assert!(report.unreadable.is_empty(), "{:?}", report.unreadable);
    let listed = store.calls()[before..].iter().filter(|(op, _)| *op == crate::common::memory::Op::List).count();
    assert_eq!(report.list_requests as usize, listed, "every page is counted");
    assert!(report.list_requests >= report.total.objects.div_ceil(2), "pages of two");
    assert_eq!(report.get_requests, 2);
    let document = evidence_client::canonical::canonical(&report.to_json());
    assert!(document.contains("\"kind\":\"operator_inventory\""), "{document}");
    assert!(store.calls()[before..].iter().all(|(op, _)| matches!(op, crate::common::memory::Op::List | crate::common::memory::Op::Get)), "read-only");
}

#[test]
fn an_unreadable_index_is_reported_not_counted() {
    let store = MemoryStore::new();
    append_mixed(&store);
    let index = store.keys().into_iter().find(|key| key.starts_with("rb/main/") && key.contains("/tree-")).expect("an index");
    store.insert(&index, "{\"kind\":\"cell_index\"");
    let report = ready(inventory(&store, &context())).expect("inventories");
    assert_eq!(report.records, 0);
    assert_eq!(report.unreadable.len(), 1, "{:?}", report.unreadable);
    assert!(report.unreadable[0].contains(&index), "{:?}", report.unreadable);
}

const RETIRE_HEAD: &str = "0123456789abcdef0123456789abcdef01234567";
const RETIRE_TOKEN: &str = "11111111111111111111111111111111";
const EXCLUSIVE: &str = "22222222222222222222222222222222";
const SHARED: &str = "33333333333333333333333333333333";
const LEGACY_D1: &str = "960d8e9e-7a45-4823-bff5-5436c46889a8";
const LEGACY_BUCKET: &str = "/r2/buckets/evidence-store-development";
const LEGACY_WORKER: &str = "/workers/scripts/evidence-store-development";

struct RetirementWorld {
    worker: bool,
    d1: bool,
    bucket: bool,
    exclusive: bool,
    token_rescoped: bool,
    objects: Vec<&'static str>,
    fail_d1_once: bool,
    owner: &'static str,
}

impl RetirementWorld {
    fn answer(&mut self, route: &str, request: &Request) -> Option<(u16, String)> {
        let groups = ["Workers Scripts Write", "D1 Write", "Workers R2 Storage Write", "Account API Tokens Write"];
        let result = match route {
            "GET /tokens/verify" => json!({"id": RETIRE_TOKEN, "status": "active"}),
            "GET /tokens/permission_groups" => {
                let name = query(request, "name").expect("name");
                if !groups.contains(&name.as_str()) {
                    return None;
                }
                json!([{"id": name, "name": name}])
            }
            route if route == format!("GET /tokens/{RETIRE_TOKEN}") =>
                token(RETIRE_TOKEN, "retirement", json!({format!("com.cloudflare.api.account.{ACCOUNT}"): "*"}), &groups),
            "GET /tokens" => {
                let bucket = format!("com.cloudflare.edge.r2.bucket.{ACCOUNT}_default_evidence-store-development");
                let mut listed = vec![token(SHARED, "shared", json!({bucket.clone(): "*",
                    format!("com.cloudflare.edge.r2.bucket.{ACCOUNT}_default_{BUCKET}"): "*"}), &[READ_GROUP])];
                if self.exclusive {
                    let scope = if self.token_rescoped {
                        json!({bucket: "*", format!("com.cloudflare.edge.r2.bucket.{ACCOUNT}_default_{BUCKET}"): "*"})
                    } else {
                        json!({bucket: "*"})
                    };
                    listed.push(token(EXCLUSIVE, "exclusive", scope, &[READ_GROUP, WRITE_GROUP]));
                }
                return Some((200, json!({"success": true, "result": listed,
                    "result_info": {"count": listed.len(), "total_count": listed.len()}}).to_string()));
            }
            "GET /workers/scripts" if self.worker => json!([
                {"id": "evidence-store-development", "modified_on": "2026-11-12T15:00:00Z"}
            ]),
            "GET /workers/scripts" => json!([]),
            route if route == format!("GET {LEGACY_WORKER}/settings") && self.worker => json!({
                "bindings": [
                    {"name": "EVIDENCE_DB", "type": "d1", "database_id": self.owner},
                    {"name": "EVIDENCE_BUCKET", "type": "r2_bucket", "bucket_name": "evidence-store-development"}
                ]
            }),
            "GET /d1/database" => {
                let mut databases = vec![json!({"name": "rusty-biscuit", "uuid": "unrelated-database"})];
                if self.d1 {
                    databases.push(json!({"name": "evidence-store-development", "uuid": LEGACY_D1}));
                }
                json!(databases)
            }
            route if route == format!("GET /r2/buckets/{BUCKET}") =>
                json!({"name": BUCKET, "jurisdiction": "default", "creation_date": "2026-11-15"}),
            route if route == format!("GET {LEGACY_BUCKET}") && self.bucket =>
                json!({"name": "evidence-store-development", "jurisdiction": "default", "creation_date": "2026-11-12"}),
            route if route == format!("GET {LEGACY_BUCKET}/objects") =>
                self.objects.iter().map(|object| json!({"key": object})).collect::<Vec<_>>().into(),
            route if route == format!("DELETE {LEGACY_WORKER}") => {
                self.worker = false;
                Value::Null
            }
            route if route == format!("DELETE /d1/database/{LEGACY_D1}") => {
                if self.fail_d1_once {
                    self.fail_d1_once = false;
                    return Some((502, failure(1)));
                }
                self.d1 = false;
                Value::Null
            }
            route if route == format!("DELETE /tokens/{EXCLUSIVE}") => {
                self.exclusive = false;
                Value::Null
            }
            route if route == format!("DELETE {LEGACY_BUCKET}/objects/reports/old%20result.json") => {
                self.objects.clear();
                Value::Null
            }
            route if route == format!("DELETE {LEGACY_BUCKET}") => {
                assert!(self.objects.is_empty(), "bucket must be emptied first");
                self.bucket = false;
                Value::Null
            }
            _ => return None,
        };
        Some((200, envelope(result)))
    }
}

fn retirement_world() -> World {
    World {
        retirement: Some(RetirementWorld {
            worker: true,
            d1: true,
            bucket: true,
            exclusive: true,
            token_rescoped: false,
            objects: vec!["reports/old result.json"],
            fail_d1_once: false,
            owner: LEGACY_D1,
        }),
        ..World::default()
    }
}

#[test]
fn retirement_replays_exact_inventory_and_resumes_after_partial_delete() {
    use evidence_client::canonical::canonical;
    use evidence_client::operator::retirement::{Inventory, apply, inventory, verify_inventory};

    let fake = Fake::start(retirement_world());
    let journal = tempfile::tempdir().unwrap();
    let path = journal.path().join("journal.jsonl");
    let api = fake.api();
    let pinned = block(inventory(&api, RETIRE_HEAD)).unwrap();
    let bytes = canonical(&pinned.to_json());
    assert_eq!(Inventory::parse(bytes.as_bytes()).unwrap(), pinned);
    assert!(bytes.contains(EXCLUSIVE));
    assert!(!bytes.contains(SHARED));
    assert!(fake.writes().is_empty());

    fake.with(|state| state.retirement.as_mut().unwrap().fail_d1_once = true);
    assert!(block(apply(&api, RETIRE_HEAD, &pinned, &path, NOW)).is_err());
    assert_eq!(fake.writes().len(), 2);
    assert!(std::fs::read_to_string(&path).unwrap().contains("unconfirmed"));

    block(verify_inventory(&api, RETIRE_HEAD, &pinned)).unwrap();
    let result = block(apply(&api, RETIRE_HEAD, &pinned, &path, NOW)).unwrap();
    let finished = canonical(&result.to_json());
    assert_eq!(Inventory::parse(finished.as_bytes()).unwrap(), result);
    let previous: Value = serde_json::from_str(&bytes).unwrap();
    let finished: Value = serde_json::from_str(&finished).unwrap();
    for target in ["worker", "d1", "bucket", "restore_test"] {
        assert_eq!(finished[target], "absent");
    }
    for survivor in ["production_bucket", "unrelated_d1"] {
        assert_eq!(finished[survivor], previous[survivor]);
    }
    let paths: Vec<_> = fake.writes().into_iter().map(|request| request.path).collect();
    assert_eq!(paths.len(), 6);
    assert!(paths[4].ends_with("/objects/reports/old%20result.json"));
    assert!(paths[5].ends_with(LEGACY_BUCKET));
    assert!(paths.iter().all(|path| !path.ends_with(SHARED) && !path.ends_with(BUCKET)));

    block(apply(&api, RETIRE_HEAD, &pinned, &path, NOW)).unwrap();
    assert_eq!(fake.writes().len(), 6);
}

#[test]
fn retirement_refuses_rebound_worker_before_any_write() {
    use evidence_client::operator::retirement::{apply, inventory};

    let fake = Fake::start(retirement_world());
    let api = fake.api();
    let pinned = block(inventory(&api, RETIRE_HEAD)).unwrap();
    fake.with(|state| state.retirement.as_mut().unwrap().owner = "unrelated-database");
    let journal = tempfile::tempdir().unwrap();
    let path = journal.path().join("journal.jsonl");
    let error = block(apply(&api, RETIRE_HEAD, &pinned, &path, NOW)).unwrap_err();
    assert!(error.to_string().contains("/worker"));
    assert!(fake.writes().is_empty());
    assert!(!path.exists());
}

#[test]
fn retirement_inventory_rejects_invalid_shapes_and_document_boundaries() {
    use evidence_client::canonical::canonical;
    use evidence_client::operator::retirement::{Inventory, inventory};

    let fake = Fake::start(retirement_world());
    let bytes = canonical(&block(inventory(&fake.api(), RETIRE_HEAD)).unwrap().to_json());
    let baseline: Value = serde_json::from_str(&bytes).unwrap();
    for (field, invalid) in [
        ("head", Value::Null), ("head", json!(123)), ("head", json!("")),
        ("worker", json!("other")), ("d1_id", json!("unrelated-database")),
        ("production_bucket", json!("absent")), ("schema_version", json!(1.0)),
        ("exclusive_token_ids", Value::Null), ("exclusive_token_ids", json!(123)),
        ("exclusive_token_ids", json!([EXCLUSIVE, 1])), ("exclusive_token_ids", json!([1])),
        ("exclusive_token_ids", json!([EXCLUSIVE, EXCLUSIVE])),
    ] {
        let mut changed = baseline.clone();
        changed[field] = invalid;
        assert!(Inventory::parse(changed.to_string().as_bytes()).is_err(), "{field}");
    }
    let mut omitted = baseline.clone();
    omitted.as_object_mut().unwrap().remove("exclusive_token_ids");
    assert!(Inventory::parse(omitted.to_string().as_bytes()).is_err());
    let mut empty = baseline.clone();
    empty["exclusive_token_ids"] = json!([]);
    assert!(Inventory::parse(empty.to_string().as_bytes()).is_ok());
    assert!(Inventory::parse(format!("{{\"kind\":null,{}", &bytes[1..]).as_bytes()).is_err());
    assert!(Inventory::parse(format!("{bytes} garbage").as_bytes()).is_err());
    assert!(fake.writes().is_empty());
}


#[test]
fn retirement_preserves_a_token_that_gained_another_bucket_after_inventory() {
    use evidence_client::operator::retirement::{apply, inventory};

    let fake = Fake::start(retirement_world());
    let api = fake.api();
    let pinned = block(inventory(&api, RETIRE_HEAD)).unwrap();
    fake.with(|state| state.retirement.as_mut().unwrap().token_rescoped = true);
    let journal = tempfile::tempdir().unwrap();
    let path = journal.path().join("journal.jsonl");
    let error = block(apply(&api, RETIRE_HEAD, &pinned, &path, NOW)).unwrap_err();
    assert!(error.to_string().contains("pinned token changed scope"));
    assert!(fake.writes().is_empty());
    assert!(!path.exists());
}
