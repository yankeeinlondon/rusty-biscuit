use darkmatter::effects::{EffectEngine, EffectError};
use serde_json::json;
use std::io::{self, BufRead, Write};
use std::net::TcpListener;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};
use std::thread;
use std::time::{Duration, Instant};

fn effect_event(verb: &str, error: &EffectError) -> serde_json::Value {
    use darkmatter::lifecycle::{LifecycleErrorInfo, md_host::MdDiagnostics};
    use darkmatter::markdown::compose::report_diagnostics::lifecycle_failure_diagnostics;

    let info = LifecycleErrorInfo::from_error_or_action_with(&MdDiagnostics, verb, error);
    let records = lifecycle_failure_diagnostics(&info);
    assert_eq!(records.len(), 1);
    let report = serde_json::to_value(&records[0]).unwrap();
    assert_eq!(report, info.to_value());
    assert!(!report["message"].as_str().unwrap().contains("could not be prepared"), "{report}");
    report
}

#[test]
fn file_effects_distinguish_read_write_and_confinement() {
    let dir = tempfile::tempdir().unwrap();
    let engine = EffectEngine::builder().mutation_root(dir.path()).build();
    let occupied = dir.path().join("occupied");
    std::fs::write(&occupied, "original").unwrap();
    for (verb, error, code, operation, path) in [
        ("set_frontmatter", engine.set_frontmatter("missing.md", "key", json!(1)).unwrap_err(),
            "system/file/not-readable", "read", dir.path().join("missing.md")),
        ("ensure_file", engine.ensure_file("occupied/child").unwrap_err(),
            "system/file/not-writable", "write", occupied.clone()),
        ("append_line", engine.append_line(".", "line").unwrap_err(),
            "system/file/not-writable", "write", dir.path().to_path_buf()),
        ("append_jsonl", engine.append_jsonl("occupied/child", json!({"a":1})).unwrap_err(),
            "system/file/not-writable", "write", occupied.clone()),
        ("ensure_dir", engine.ensure_dir("occupied").unwrap_err(),
            "system/file/not-writable", "write", occupied.clone()),
    ] {
        let event = effect_event(verb, &error);
        assert_eq!(event["code"], code, "{event}");
        assert_eq!(event["detail"]["operation"], operation, "{event}");
        assert_eq!(event["detail"]["path"], biscuit_file::to_forward_slash_string(&path), "{event}");
        assert_eq!(event["detail"]["reason"], format!("effect_{operation}"), "{event}");
        assert!(event["detail"]["io_kind"].is_string() && event["detail"]["os_error"].is_string(), "{event}");
    }
    let refusal = engine.ensure_file("../guarded.md").unwrap_err();
    assert_eq!(effect_event("ensure_file", &refusal)["code"], "system/file/not-allowed");
    assert_eq!(std::fs::read_to_string(occupied).unwrap(), "original");
}

#[test]
fn frontmatter_mutation_keeps_the_parse_and_hash_causes_distinct() {
    let dir = tempfile::tempdir().unwrap();
    let engine = EffectEngine::builder().mutation_root(dir.path()).build();
    let target = dir.path().join("target.md");
    for (input, code) in [
        ("---\nkey: [\n---\nBody\n", "frontmatter/malformed"),
        ("---\nhash: stale\n---\nBody\n", "parameters/invalid-value"),
    ] {
        std::fs::write(&target, input).unwrap();
        let error = engine.set_frontmatter("target.md", "key", json!(1)).unwrap_err();
        let event = effect_event("set_frontmatter", &error);
        assert_eq!(event["code"], code, "{event}");
        if code == "parameters/invalid-value" {
            assert_eq!(event["detail"]["property"], "hash", "{event}");
        }
        assert_eq!(event["location"]["file"], biscuit_file::to_forward_slash_string(&target), "{event}");
        assert_eq!(std::fs::read_to_string(&target).unwrap(), input);
    }
}

#[test]
fn post_unsupported_scheme_keeps_the_protocol_without_connecting() {
    let engine = EffectEngine::builder().build();
    let error = engine.http_post("ftp://127.0.0.1/v1", Vec::new()).unwrap_err();
    let event = effect_event("http_post", &error);
    assert_eq!(event["code"], "command/malformed-url", "{event}");
    assert_eq!(event["detail"]["reason"], "unsupported_scheme", "{event}");
    assert_eq!(event["detail"]["url"], "ftp://127.0.0.1/v1", "{event}");
    assert_eq!(event["detail"]["scheme"], "ftp", "{event}");
    assert_eq!(event["detail"]["operation"], "post", "{event}");
    assert!(matches!(error, EffectError::Network { source: biscuit_file::FetchError::UnsupportedScheme(scheme), .. } if scheme == "ftp"));

    let malformed = engine.http_post("missing scheme", Vec::new()).unwrap_err();
    let event = effect_event("http_post", &malformed);
    assert_eq!(event["code"], "command/malformed-url", "{event}");
    assert!(event["detail"].get("scheme").is_none(), "{event}");
    assert_eq!(event["detail"]["reason"], "invalid_url", "{event}");
    assert!(matches!(malformed, EffectError::InvalidUrl(_)));
}

#[test]
fn post_preserves_the_refused_connection() {
    let reserved = tokio::net::TcpSocket::new_v4().unwrap();
    reserved.bind("127.0.0.1:0".parse().unwrap()).unwrap();
    let address = reserved.local_addr().unwrap();
    // Released before the request: macOS leaves a connection to a bound port
    // that is not listening unanswered, and refuses one to a closed port.
    drop(reserved);
    let engine = EffectEngine::builder().allowed_hosts(["127.0.0.1"]).build();
    let error = engine.http_post(&format!("http://{address}/hook"), Vec::new()).unwrap_err();
    assert!(matches!(&error, EffectError::Network { source: biscuit_file::FetchError::RequestFailed(source), .. } if source.is_connect()), "{error:#?}");
    let event = effect_event("http_post", &error);
    assert_eq!(event["code"], "system/network/unreachable", "{event}");
    assert_eq!(event["detail"]["operation"], "post", "{event}");
}

#[test]
fn post_preserves_response_redirect_and_body_verdicts() {
    const REDIRECT_TARGET: &str = "/blocked";
    for (response, status, failure, code) in [
        ("HTTP/1.1 429 Too Many Requests\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", Some(429), "http_status", "system/network/error-response"),
        ("HTTP/1.1 307 Temporary Redirect\r\nLocation: /blocked\r\nContent-Length: 0\r\nConnection: close\r\n\r\n", Some(307), "redirect_blocked", "system/network/error-response"),
        ("HTTP/1.1 200 OK\r\nContent-Length: 100\r\nConnection: close\r\n\r\nx", None, "body_read_failed", "system/network/failed"),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        listener.set_nonblocking(true).unwrap();
        let server = thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(2);
            let mut stream = loop {
                match listener.accept() {
                    Ok((stream, _)) => break stream,
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock && Instant::now() < deadline => {
                        thread::sleep(Duration::from_millis(2));
                    }
                    Err(error) => panic!("the loopback POST did not reach its server: {error}"),
                }
            };
            stream.set_nonblocking(false).unwrap();
            stream.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
            let mut request = io::BufReader::new(&mut stream);
            let mut line = String::new();
            request.read_line(&mut line).unwrap();
            assert_eq!(line.trim(), "POST /hook HTTP/1.1");
            while !line.trim().is_empty() {
                line.clear();
                request.read_line(&mut line).unwrap();
            }
            stream.write_all(response.as_bytes()).unwrap();
        });
        let url = format!("http://{address}/hook");
        let engine = EffectEngine::builder().allowed_hosts(["127.0.0.1"]).build();
        let result = engine.http_post(&url, Vec::new());
        server.join().unwrap();
        let error = result.unwrap_err();
        let event = effect_event("http_post", &error);
        assert_eq!(event["code"], code, "{event}");
        assert_eq!(event["detail"].get("status_code").and_then(serde_json::Value::as_u64), status, "{event}");
        assert_eq!(event["detail"]["url"], url, "{event}");
        assert_eq!(event["detail"]["reason"], failure, "{event}");
        if failure == "redirect_blocked" {
            assert_eq!(event["detail"]["redirect_location"], REDIRECT_TARGET, "{event}");
        } else if failure == "body_read_failed" {
            assert!(matches!(error, EffectError::Network { source: biscuit_file::FetchError::BodyReadFailed(_), .. }));
        }
    }
}

#[test]
fn file_and_dir_verbs() {
    let dir = tempfile::TempDir::new().unwrap();
    let eng = EffectEngine::builder().mutation_root(dir.path()).build();

    // ensure_dir
    let made = eng.ensure_dir("out/logs").unwrap();
    assert!(std::path::Path::new(&made).is_dir());

    // ensure_file idempotent: returns absolute path, leaves existing untouched
    let p = eng.ensure_file("out/state.md").unwrap();
    std::fs::write(&p, "preexisting").unwrap();
    let p2 = eng.ensure_file("out/state.md").unwrap();
    assert_eq!(p, p2);
    assert_eq!(std::fs::read_to_string(&p).unwrap(), "preexisting");

    // ensure_file with content only writes when creating
    let c = eng
        .ensure_file_with_content("out/seed.md", "seed")
        .unwrap();
    assert_eq!(std::fs::read_to_string(&c).unwrap(), "seed");

    // append_line
    eng.append_line("out/logs/run.log", "first").unwrap();
    eng.append_line("out/logs/run.log", "second").unwrap();
    let log = std::fs::read_to_string(dir.path().join("out/logs/run.log")).unwrap();
    assert_eq!(log, "first\nsecond\n");

    // append_jsonl
    eng.append_jsonl("out/logs/events.jsonl", json!({"ok": true}))
        .unwrap();
    let jsonl = std::fs::read_to_string(dir.path().join("out/logs/events.jsonl")).unwrap();
    assert_eq!(jsonl.trim(), r#"{"ok":true}"#);

    // mutation-root escape is refused
    assert!(eng.ensure_file("../escape.md").is_err());
}

/// Parallel sequence members append to one log through separate engines; every
/// line must survive, which a read-modify-write replacement cannot guarantee.
#[test]
fn concurrent_append_line_calls_keep_every_line() {
    let dir = tempfile::TempDir::new().unwrap();

    thread::scope(|scope| {
        for writer in 0..8 {
            let root = dir.path();
            scope.spawn(move || {
                let eng = EffectEngine::builder().mutation_root(root).build();
                for line in 0..50 {
                    eng.append_line("events.log", &format!("{writer}-{line}")).unwrap();
                }
            });
        }
    });

    let log = std::fs::read_to_string(dir.path().join("events.log")).unwrap();
    assert_eq!(log.lines().count(), 8 * 50, "lost appends:\n{log}");
}

#[test]
fn http_post_uses_allowed_host_policy() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let requests = Arc::new(AtomicUsize::new(0));
    let request_count = Arc::clone(&requests);

    thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        request_count.fetch_add(1, Ordering::SeqCst);
        let mut buf = [0_u8; 4096];
        let _ = std::io::Read::read(&mut stream, &mut buf);
        let response = "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok";
        stream.write_all(response.as_bytes()).unwrap();
    });

    let eng = EffectEngine::builder()
        .allowed_hosts(["127.0.0.1"])
        .build();

    let response = eng
        .http_post(&format!("http://{addr}/hook"), b"{\"ok\":true}")
        .unwrap();

    assert_eq!(response["status"], json!(200));
    assert_eq!(response["body"], json!("ok"));
    assert_eq!(requests.load(Ordering::SeqCst), 1);
}
