//! The client, its endpoint, and a daemon played by the test.

use std::fs;
use std::path::PathBuf;

use observed_mqtt::error::PathProblem;
use observed_mqtt::ipc::{Endpoint, Listener, ServerStream, read_frame, write_frame};
use observed_mqtt::wire::{ConfigIdentityQuery, Envelope, Operation, Request, RequestFrame, StatusQuery};
use observed_mqtt::{Client, Config, Error, ErrorCode, ErrorDetail, Violation};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::io::AsyncWriteExt as _;

struct Place {
    root: TempDir,
}

impl Place {
    fn new() -> Self {
        Self { root: tempfile::tempdir().unwrap() }
    }

    fn run(&self) -> PathBuf {
        self.root.path().join("run")
    }

    fn endpoint(&self) -> Endpoint {
        Endpoint::new(&self.run()).unwrap()
    }
}

fn status() -> RequestFrame {
    RequestFrame::new(Request::Status(StatusQuery { request_id: None }))
}

fn problem(error: &Error) -> PathProblem {
    assert_eq!(error.code(), ErrorCode::PathUnsafe, "{error}");
    match error.detail() {
        Some(ErrorDetail::Path { problem, .. }) => *problem,
        other => panic!("unexpected detail {other:?}"),
    }
}

/// Read one request and hand it to `answer`.
async fn once(mut listener: Listener, answer: impl AsyncFnOnce(Value, &mut ServerStream)) {
    let mut stream = listener.accept().await.unwrap();
    let request = read_frame(&mut stream).await.unwrap();
    answer(serde_json::from_slice(&request).unwrap(), &mut stream).await;
    // The client hangs up once it has read enough.
    let _ = read_frame(&mut stream).await;
}

/// Send a status request to a daemon that replies with `reply(request ID)`.
async fn reply_with(reply: impl FnOnce(&Value) -> Vec<u8>) -> Envelope<Value> {
    let place = Place::new();
    let claim = place.endpoint().claim().unwrap();
    let client = Client::new(place.endpoint());
    let frame = status();
    let daemon = once(claim.listen().unwrap(), async |request, stream| {
        write_frame(stream, &reply(&request["request_id"])).await.unwrap();
    });
    let (envelope, ()) = tokio::join!(client.request(&frame), daemon);
    assert_eq!(envelope.request_id, frame.request_id, "the caller always gets its own ID back");
    envelope
}

fn refused(envelope: &Envelope<Value>) -> ErrorCode {
    envelope.outcome.as_ref().unwrap_err().code()
}

#[tokio::test]
async fn a_request_and_its_reply_travel_unchanged() {
    let place = Place::new();
    let claim = place.endpoint().claim().unwrap();
    let client = Client::new(place.endpoint());
    let frame = status();
    let id = frame.request_id;
    let daemon = once(claim.listen().unwrap(), async |request, stream| {
        assert_eq!(request, json!({
            "version": 2, "request_id": id, "origin": "library", "op": "status", "args": {},
        }));
        let reply = json!({
            "version": 2, "request_id": id, "ok": true, "data": { "é": [1] },
            "warnings": ["mqtt.coverage.gap"],
        });
        write_frame(stream, &serde_json::to_vec(&reply).unwrap()).await.unwrap();
    });
    let (reply, ()) = tokio::join!(client.request::<Value>(&frame), daemon);
    assert_eq!(reply.outcome.unwrap(), json!({ "é": [1] }));
    assert_eq!(reply.warnings.len(), 1);
}

#[tokio::test]
async fn a_reply_that_breaks_the_contract_is_refused() {
    let ok = |id: &Value| json!({ "version": 2, "request_id": id, "ok": true, "data": {} });
    let bytes = |value: Value| serde_json::to_vec(&value).unwrap();
    assert!(reply_with(|id| bytes(ok(id))).await.outcome.is_ok());

    let incompatible = ErrorCode::DaemonIncompatible;
    let other = json!("2da691f2-048c-4dfe-b646-e6f2a715fc28");
    assert_eq!(refused(&reply_with(|_| bytes(ok(&other))).await), incompatible);
    let nil = json!(uuid::Uuid::nil());
    assert_eq!(refused(&reply_with(|_| bytes(ok(&nil))).await), incompatible);
    assert_eq!(refused(&reply_with(|_| b"hello".to_vec()).await), incompatible);
    assert_eq!(refused(&reply_with(|_| Vec::new()).await), incompatible);
    let repeated = |id: &Value| {
        format!(r#"{{"version":2,"request_id":{id},"ok":true,"data":{{"a":1,"a":2}}}}"#).into_bytes()
    };
    assert_eq!(refused(&reply_with(repeated).await), incompatible);

    let newer = reply_with(|id| bytes(json!({ "version": 3, "request_id": id, "new": 1 }))).await;
    assert_eq!(refused(&newer), incompatible);
    let detail = newer.outcome.unwrap_err();
    assert_eq!(detail.detail(), Some(&ErrorDetail::Version { supported: 2 }));
}

/// Answer connections in turn, and return the operations that were asked for.
async fn play(mut listener: Listener, answers: Vec<Option<Value>>) -> Vec<String> {
    let mut asked = Vec::new();
    for answer in answers {
        let mut stream = listener.accept().await.unwrap();
        let request: Value = serde_json::from_slice(&read_frame(&mut stream).await.unwrap()).unwrap();
        asked.push(request["op"].as_str().unwrap().to_string());
        if let Some(mut answer) = answer {
            answer["request_id"] = request["request_id"].clone();
            write_frame(&mut stream, &serde_json::to_vec(&answer).unwrap()).await.unwrap();
            let _ = read_frame(&mut stream).await;
        }
    }
    let more = tokio::time::timeout(std::time::Duration::from_millis(20), listener.accept()).await;
    assert!(more.is_err(), "the client asked for more");
    asked
}

fn publish() -> RequestFrame {
    let arguments = json!({ "profile": "a", "topic": "b", "payload": "on" });
    RequestFrame::new(Request::from_arguments(Operation::Publish, arguments).unwrap())
}

/// A daemon that a package update left running must not see a change that it
/// may understand differently, or carry out and then answer incomprehensibly.
#[tokio::test]
async fn a_change_is_not_sent_to_a_daemon_of_another_version() {
    let failure = json!({ "code": "mqtt.daemon.incompatible", "message": "m", "retryable": false });
    let old = json!({ "version": 1, "ok": false, "error": failure });
    let identity = json!({ "version": 2, "ok": true, "data": { "binding": "ab".repeat(32) } });
    let outcome = async |answers: Vec<Option<Value>>| {
        let place = Place::new();
        let claim = place.endpoint().claim().unwrap();
        let client = Client::new(place.endpoint());
        let (frame, listener) = (publish(), claim.listen().unwrap());
        let (reply, asked) = tokio::join!(client.request::<Value>(&frame), play(listener, answers));
        (reply.outcome.map_err(|error| error.code()), asked)
    };
    let (reply, asked) = outcome(vec![Some(old.clone())]).await;
    assert_eq!((reply, asked), (Err(ErrorCode::DaemonIncompatible), vec!["config_identity".to_string()]));

    let both = ["config_identity".to_string(), "publish".to_string()];
    let done = json!({ "version": 2, "ok": true, "data": 1 });
    let (reply, asked) = outcome(vec![Some(identity.clone()), Some(done)]).await;
    assert_eq!((reply, &asked[..]), (Ok(json!(1)), &both[..]));
    // Exchanged between the two requests: it refused, so nothing was sent.
    let refusal = json!({ "version": 2, "ok": false, "error": {
        "code": "mqtt.daemon.incompatible", "message": "m", "retryable": false,
        "detail": { "kind": "version", "supported": 3 },
    } });
    for (answer, expected) in
        [(Some(refusal), ErrorCode::DaemonIncompatible), (None, ErrorCode::PublishUnknown)]
    {
        let (reply, asked) = outcome(vec![Some(identity.clone()), answer]).await;
        assert_eq!((reply, &asked[..]), (Err(expected), &both[..]));
    }
}

#[tokio::test]
async fn a_reload_names_the_configuration_it_is_meant_for() {
    let place = Place::new();
    let claim = place.endpoint().claim().unwrap();
    let client = Client::new(place.endpoint());
    let binding = "ab".repeat(32);
    let identity = json!({ "version": 2, "ok": true, "data": { "binding": binding } });
    let listener = claim.listen().unwrap();
    let (found, asked) =
        tokio::join!(client.config_identity(&ConfigIdentityQuery {}), play(listener, vec![Some(identity)]));
    assert_eq!(asked, ["config_identity"]);
    let expected = found.unwrap().data.binding;
    assert_eq!(expected.as_str(), binding);
    let frame: Value = serde_json::from_slice(&RequestFrame::reload(expected).encode().unwrap()).unwrap();
    assert_eq!((&frame["op"], &frame["expected_config"]), (&json!("reload"), &json!(binding)));
}

/// A daemon that cannot read a request cannot repeat its ID either.
#[tokio::test]
async fn a_refusal_without_an_id_still_reaches_the_caller() {
    let error = Error::request(None, Violation::Syntax);
    let sent = error.clone();
    let reply = Envelope::<()> { request_id: uuid::Uuid::nil(), outcome: Err(sent), warnings: vec![] };
    let received = reply_with(|_| reply.encode().unwrap()).await;
    assert_eq!(received.outcome.unwrap_err(), error);
}

#[tokio::test]
async fn a_daemon_that_hangs_up_or_floods_is_reported() {
    for (header, expected) in [
        (None, ErrorCode::DaemonUnavailable),
        // A length without its content.
        (Some(8_u32), ErrorCode::DaemonUnavailable),
        (Some(u32::MAX), ErrorCode::DaemonIncompatible),
    ] {
        let place = Place::new();
        let claim = place.endpoint().claim().unwrap();
        let client = Client::new(place.endpoint());
        let mut listener = claim.listen().unwrap();
        let daemon = async {
            let mut stream = listener.accept().await.unwrap();
            read_frame(&mut stream).await.unwrap();
            if let Some(length) = header {
                stream.write_all(&length.to_be_bytes()).await.unwrap();
                stream.flush().await.unwrap();
            }
        };
        let frame = status();
        let (reply, ()) = tokio::join!(client.request::<Value>(&frame), daemon);
        assert_eq!(refused(&reply), expected, "{header:?}");
    }
}

/// The clock is paused, so the wait takes no real time.
#[tokio::test(start_paused = true)]
async fn a_daemon_that_never_answers_is_given_up_on() {
    let place = Place::new();
    let claim = place.endpoint().claim().unwrap();
    let _listener = claim.listen().unwrap();
    let client = Client::new(place.endpoint());
    let started = tokio::time::Instant::now();
    let reply = client.request::<Value>(&status()).await;
    assert_eq!(refused(&reply), ErrorCode::DaemonUnavailable);
    assert_eq!(started.elapsed().as_secs(), 15);
    assert_eq!(client.live().await.unwrap_err().code(), ErrorCode::DaemonUnavailable);
}

#[tokio::test]
async fn without_a_daemon_nothing_is_created_and_the_client_says_so() {
    let place = Place::new();
    let client = Client::new(place.endpoint());
    let code = async || client.live().await.unwrap_err().code();
    assert_eq!(code().await, ErrorCode::DaemonUnavailable);
    assert!(!place.run().exists());
    assert_eq!(
        Client::connect(place.endpoint()).await.unwrap_err().code(),
        ErrorCode::DaemonUnavailable
    );

    // The directory of a daemon that has stopped.
    let claim = place.endpoint().claim().unwrap();
    drop(claim.listen().unwrap());
    assert_eq!(code().await, ErrorCode::DaemonUnavailable);
}

#[tokio::test]
async fn an_endpoint_has_one_owner_at_a_time() {
    let place = Place::new();
    let claim = place.endpoint().claim().unwrap();
    // The same directory under another spelling.
    let alias = Endpoint::new(&place.run().join("..").join("run")).unwrap();
    assert_eq!(alias.claim().unwrap_err().code(), ErrorCode::EndpointOwned);
    drop(claim);
    alias.claim().unwrap().listen().unwrap();
}

#[test]
fn a_runtime_directory_must_be_a_real_directory() {
    let place = Place::new();
    fs::write(place.run(), "").unwrap();
    assert_eq!(problem(&place.endpoint().claim().unwrap_err()), PathProblem::NotDirectory);
    assert_eq!(fs::read(place.run()).unwrap(), b"");
}

#[test]
fn only_observations_convert_into_a_request() {
    let request = Request::from(StatusQuery { request_id: None });
    assert_eq!(request.operation(), Operation::Status);
    assert_eq!(request.time_limit().as_secs(), 10);
    let watch = |args: Value| Request::Watch(serde_json::from_value(args).unwrap()).time_limit();
    assert_eq!(watch(json!({ "profile": "venice", "filter": "#" })).as_secs(), 20);
    let longest = json!({ "profile": "venice", "filter": "#", "timeout": "30s" });
    assert_eq!(watch(longest).as_secs(), 35);
}

fn config(place: &Place, data: &str, run: &str) -> Config {
    let path = place.root.path().join("mqtt.toml");
    let text = format!(
        "version = 1\ndata_dir = '{data}'\nruntime_dir = '{run}'\n[[profiles]]\nid = 'a'\n\
         url = 'mqtt://127.0.0.1:1'\nprotocol = '5'\nclient_id = 'a'\n\
         subscriptions = [{{ filter = '#', qos = 0 }}]\n"
    );
    fs::write(&path, text).unwrap();
    Config::load(&path).unwrap()
}

#[test]
fn the_data_and_runtime_directories_are_created_or_reused() {
    let place = Place::new();
    let config = config(&place, "state/data", "state/run");
    config.prepare_directories().unwrap();
    config.prepare_directories().unwrap();
    assert!(config.data_dir.is_dir() && config.runtime_dir.is_dir());
}

/// macOS and Windows usually treat both spellings as one directory. Linux does
/// not, and then they are two directories.
#[test]
fn a_directory_that_differs_only_in_case_is_recognized_where_it_is_the_same() {
    let place = Place::new();
    let config = config(&place, "Shared", "shared");
    fs::write(place.root.path().join("Probe"), "").unwrap();
    let same = place.root.path().join("probe").exists();
    match config.prepare_directories() {
        Ok(()) => assert!(!same),
        Err(error) => {
            assert!(same && error.code() == ErrorCode::ConfigInvalid, "{error}");
            assert!(error.message().contains("runtime_dir"), "{error}");
        }
    }
}

#[cfg(unix)]
mod unix {
    use std::os::unix::fs::{PermissionsExt as _, symlink};
    use std::os::unix::net::UnixListener;
    use std::path::Path;

    use super::*;

    fn mode(path: &Path) -> u32 {
        fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[tokio::test]
    async fn everything_the_daemon_creates_is_for_its_user_only() {
        let place = Place::new();
        let deep = place.root.path().join("a/b/run");
        let claim = Endpoint::new(&deep).unwrap().claim().unwrap();
        let _listener = claim.listen().unwrap();
        for (path, expected) in
            [("a", 0o700), ("a/b", 0o700), ("a/b/run", 0o700), ("a/b/run/mqtt.sock", 0o600), ("a/b/run/mqtt.lock", 0o600)]
        {
            assert_eq!(mode(&place.root.path().join(path)), expected, "{path}");
        }
    }

    #[tokio::test]
    async fn a_directory_that_others_can_use_is_refused_by_both_sides() {
        let place = Place::new();
        let claim = place.endpoint().claim().unwrap();
        let _listener = claim.listen().unwrap();
        for shared in [0o755, 0o710, 0o702] {
            fs::set_permissions(place.run(), fs::Permissions::from_mode(shared)).unwrap();
            let refused = Client::new(place.endpoint()).live().await.unwrap_err();
            assert_eq!(problem(&refused), PathProblem::Shared);
            assert_eq!(problem(&place.endpoint().claim().unwrap_err()), PathProblem::Shared);
            assert_eq!(mode(&place.run()), shared, "a loose directory is reported, not changed");
        }
    }

    #[tokio::test]
    async fn a_symlink_is_refused_by_both_sides() {
        let place = Place::new();
        let elsewhere = place.root.path().join("elsewhere");
        let claim = Endpoint::new(&elsewhere).unwrap().claim().unwrap();
        let _listener = claim.listen().unwrap();
        symlink(&elsewhere, place.run()).unwrap();
        assert_eq!(problem(&place.endpoint().claim().unwrap_err()), PathProblem::Symlink);
        let refused = Client::new(place.endpoint()).live().await.unwrap_err();
        assert_eq!(problem(&refused), PathProblem::Symlink);
    }

    /// `/` belongs to root. A test that runs as root has no foreign directory
    /// to try.
    #[test]
    fn a_directory_of_another_user_is_refused() {
        use std::os::unix::fs::MetadataExt as _;
        let mine = fs::metadata(tempfile::tempdir().unwrap().path()).unwrap().uid();
        let refused = Endpoint::new(Path::new("/")).unwrap().claim().unwrap_err();
        let expected = if mine == 0 { PathProblem::Shared } else { PathProblem::ForeignOwner };
        assert_eq!(problem(&refused), expected);
    }

    #[tokio::test]
    async fn only_an_abandoned_socket_is_replaced() {
        let place = Place::new();
        let claim = place.endpoint().claim().unwrap();
        let socket = place.run().join("mqtt.sock");
        // A crash leaves the socket file behind.
        drop(UnixListener::bind(&socket).unwrap());
        let refused = Client::new(place.endpoint()).live().await.unwrap_err();
        assert_eq!(refused.code(), ErrorCode::DaemonUnavailable);
        drop(claim.listen().unwrap());
        assert!(!socket.exists(), "a listener removes its socket");

        fs::write(&socket, "notes").unwrap();
        assert_eq!(problem(&claim.listen().unwrap_err()), PathProblem::Occupied);
        let refused = Client::new(place.endpoint()).live().await.unwrap_err();
        assert_eq!(problem(&refused), PathProblem::Occupied);
        assert_eq!(fs::read(&socket).unwrap(), b"notes");
        fs::remove_file(&socket).unwrap();
        symlink("/dev/null", &socket).unwrap();
        assert_eq!(problem(&claim.listen().unwrap_err()), PathProblem::Occupied);
    }

    #[tokio::test]
    async fn a_listener_leaves_the_socket_of_its_successor() {
        let place = Place::new();
        let claim = place.endpoint().claim().unwrap();
        let listener = claim.listen().unwrap();
        let socket = place.run().join("mqtt.sock");
        fs::remove_file(&socket).unwrap();
        let _successor = UnixListener::bind(&socket).unwrap();
        drop(listener);
        assert!(socket.exists());
    }

    #[tokio::test]
    async fn a_path_too_long_for_a_socket_is_named_as_the_problem() {
        let place = Place::new();
        let long = place.root.path().join("r".repeat(120));
        let claim = Endpoint::new(&long).unwrap().claim().unwrap();
        assert_eq!(problem(&claim.listen().unwrap_err()), PathProblem::TooLong);
    }

    #[test]
    fn one_directory_reached_through_a_symlinked_parent_is_recognized() {
        let place = Place::new();
        fs::create_dir(place.root.path().join("real")).unwrap();
        symlink("real", place.root.path().join("link")).unwrap();
        let refused = config(&place, "real/state", "link/state").prepare_directories().unwrap_err();
        assert_eq!(refused.code(), ErrorCode::ConfigInvalid);
        config(&place, "real/data", "link/run").prepare_directories().unwrap();
    }
}

#[cfg(windows)]
mod windows {
    use std::process::Command;

    use super::*;

    /// "Everyone" has the same SID on every machine and in every language.
    const EVERYONE: &str = "*S-1-1-0:(RX)";

    #[tokio::test]
    async fn a_directory_that_others_can_use_is_refused_by_both_sides() {
        let place = Place::new();
        let claim = place.endpoint().claim().unwrap();
        let _listener = claim.listen().unwrap();
        // The access list the service makes is one it accepts.
        place.endpoint().connect().await.unwrap();
        let granted = Command::new("icacls").arg(place.run()).args(["/grant", EVERYONE]).output().unwrap();
        assert!(granted.status.success(), "{granted:?}");
        let refused = Client::new(place.endpoint()).live().await.unwrap_err();
        assert_eq!(problem(&refused), PathProblem::Shared);
        assert_eq!(problem(&place.endpoint().claim().unwrap_err()), PathProblem::Shared);
    }
}
