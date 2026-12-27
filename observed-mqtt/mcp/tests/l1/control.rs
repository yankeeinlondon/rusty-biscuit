//! The tools that change something: when they are offered, how the user is
//! asked, and that nothing reaches the daemon without a yes.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use observed_mqtt::wire::Operation;
use rmcp::model::{
    ClientConfig, ElicitRequestParams, ElicitResult, ElicitationAction, ElicitationCapability, ErrorData,
    FormElicitationCapability, ProtocolVersion, UrlElicitationCapability,
};
use rmcp::service::{ClientLifecycleMode, RequestContext};
use rmcp::{ClientHandler, RoleClient};
use serde_json::{Value, json};
use tokio::sync::Semaphore;

use crate::answers::NOW;
use crate::fake::{Fake, Reply};
use crate::service::Service;
use crate::session::{Session, Wire, checked, command};
use crate::tools::sorted;

const VENICE: usize = 0;
const CORPUS: &str = include_str!("../../../lib/tests/fixtures/two_profiles.json");
const CHANGES: [&str; 4] = ["mqtt_connect", "mqtt_disconnect", "mqtt_publish", "mqtt_clear_retained"];

type Answer = dyn Fn(&str) -> Result<ElicitResult, ErrorData> + Send + Sync;

/// A host whose user answers as a test says.
#[derive(Clone)]
struct User {
    can: Option<ElicitationCapability>,
    answer: Arc<Answer>,
    /// The questions so far.
    asked: Arc<Mutex<Vec<(String, Value)>>>,
    /// An answer waits for a permit.
    may_answer: Arc<Semaphore>,
}

impl User {
    fn answering(answer: impl Fn(&str) -> Result<ElicitResult, ErrorData> + Send + Sync + 'static) -> Self {
        Self {
            can: Some(ElicitationCapability::new().with_form(FormElicitationCapability::new())),
            answer: Arc::new(answer),
            asked: Arc::default(),
            may_answer: Arc::new(Semaphore::new(Semaphore::MAX_PERMITS)),
        }
    }

    fn agreeing() -> Self {
        Self::answering(|_| yes())
    }

    fn with(mut self, can: Option<ElicitationCapability>) -> Self {
        self.can = can;
        self
    }

    fn slow(mut self) -> Self {
        self.may_answer = Arc::new(Semaphore::new(0));
        self
    }

    fn asked(&self) -> Vec<(String, Value)> {
        self.asked.lock().unwrap().clone()
    }

    async fn until_asked(&self, count: usize) {
        let started = Instant::now();
        while self.asked().len() < count {
            assert!(started.elapsed() < Duration::from_secs(20), "{:?}", self.asked());
            tokio::time::sleep(Duration::from_millis(2)).await;
        }
    }
}

fn answered(action: ElicitationAction, content: Value) -> Result<ElicitResult, ErrorData> {
    Ok(ElicitResult::new(action).with_content(content))
}

fn yes() -> Result<ElicitResult, ErrorData> {
    answered(ElicitationAction::Accept, json!({ "approved": true }))
}

impl ClientHandler for User {
    fn get_info(&self) -> ClientConfig {
        let mut info = ClientConfig::default();
        info.capabilities.elicitation = self.can.clone();
        info
    }

    async fn create_elicitation(
        &self,
        request: ElicitRequestParams,
        _: RequestContext<RoleClient>,
    ) -> Result<ElicitResult, ErrorData> {
        let ElicitRequestParams::FormElicitationParams { message, requested_schema, .. } = request else {
            panic!("not a form")
        };
        let schema = serde_json::to_value(requested_schema).unwrap();
        self.asked.lock().unwrap().push((message.clone(), schema));
        self.may_answer.acquire().await.unwrap().forget();
        (self.answer)(&message)
    }
}

fn publish(topic: &str) -> Value {
    json!({ "profile": "venice", "topic": topic, "payload": "on", "qos": 1 })
}

fn arguments(tool: &str) -> Value {
    match tool {
        "mqtt_publish" => publish("testing/lamp"),
        "mqtt_clear_retained" => {
            json!({ "profile": "venice", "topic": "testing/lamp", "confirm_topic": "testing/lamp" })
        }
        _ => json!({ "profile": "venice" }),
    }
}

async fn names<H: ClientHandler>(session: &Session<H>) -> Vec<String> {
    let tools = session.client.list_all_tools().await.unwrap();
    tools.iter().map(|tool| tool.name.to_string()).collect()
}

fn assert_denied(result: &Value, problem: &str) {
    assert_eq!(result["error"]["code"], "mqtt.mcp.approval_failed", "{result:#}");
    assert_eq!(result["error"]["detail"], json!({ "kind": "approval", "problem": problem }), "{result:#}");
}

/// The snapshot locks what an agent reads about the tools that can do harm.
#[tokio::test]
async fn the_changing_tools_are_described_as_what_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let session = Session::with_control(&dir.path().join("run"), User::agreeing()).await;
    let tools = session.client.list_all_tools().await.unwrap();
    session.end().await;
    let names: Vec<&str> = tools.iter().map(|tool| &*tool.name).collect();
    let all = Operation::ALL.iter().filter_map(|operation| operation.mcp_name());
    assert_eq!(names, all.collect::<Vec<_>>());
    assert_eq!(names[12..], CHANGES);
    let tools = serde_json::to_value(&tools[12..]).unwrap();
    for tool in tools.as_array().unwrap() {
        let hints = &tool["annotations"];
        assert_eq!(hints["readOnlyHint"], false, "{tool}");
        assert_eq!(hints["destructiveHint"], tool["name"] != "mqtt_connect", "{tool}");
        for (name, property) in tool["inputSchema"]["properties"].as_object().unwrap() {
            assert!(property["description"].is_string(), "{name} is not described");
        }
    }
    insta::assert_snapshot!(serde_json::to_string_pretty(&sorted(tools)).unwrap());
}

/// Reading works everywhere. A host that cannot ask is not offered the other
/// tools, and calling one anyway says why.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_host_that_cannot_show_a_form_only_reads() {
    let fake = Fake::new(|_| Reply::Data(json!({ "items": [] }))).await;
    let link = ElicitationCapability::new().with_url(UrlElicitationCapability::new());
    let both = link.clone().with_form(FormElicitationCapability::new());
    let old = ClientLifecycleMode::Initialize;
    // Its protocol has no requests from the server, whatever the host declares.
    let new = ClientLifecycleMode::Discover { preferred_versions: vec![ProtocolVersion::V_2026_07_28] };
    for (can, lifecycle, offered) in [
        (None, &old, false),
        (Some(link), &old, false),
        (Some(ElicitationCapability::new()), &old, true),
        (Some(both.clone()), &old, true),
        (Some(both), &new, false),
    ] {
        let user = User::agreeing().with(can.clone());
        let mut command = command(&fake.runtime_dir());
        command.arg("--allow-control");
        let session = Session::with(user.clone(), command, lifecycle.clone()).await;
        let names = names(&session).await;
        assert_eq!(names.len(), if offered { 16 } else { 12 }, "{can:?} {lifecycle:?}");
        let before = fake.asked().len();
        assert_eq!(session.call("mqtt_connections", json!({})).await.0["ok"], true);
        assert_eq!(fake.asked().len(), before + 1);
        if !offered {
            for tool in CHANGES {
                let (denied, said) = session.call(tool, arguments(tool)).await;
                assert_denied(&denied, "unsupported");
                assert!(said.contains("Nothing was changed") && said.contains("`mqtt` command"), "{said}");
            }
            assert_eq!(fake.asked().len(), before + 1);
            assert!(user.asked().is_empty());
        }
        assert_eq!(session.end().await.code, Some(0));
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_answer_but_yes_leaves_the_daemon_uncontacted() {
    type Reaction = fn(&str) -> Result<ElicitResult, ErrorData>;
    let reactions: [(Reaction, &str); 7] = [
        (|_| Ok(ElicitResult::new(ElicitationAction::Decline)), "declined"),
        (|_| answered(ElicitationAction::Accept, json!({ "approved": false })), "declined"),
        (|_| Ok(ElicitResult::new(ElicitationAction::Cancel)), "closed"),
        (|_| Ok(ElicitResult::new(ElicitationAction::Accept)), "malformed"),
        (|_| answered(ElicitationAction::Accept, json!({ "approved": "true" })), "malformed"),
        (|_| answered(ElicitationAction::Accept, json!({ "approved": true, "always": true })), "malformed"),
        (|_| Err(ErrorData::internal_error("no window", None)), "host_failed"),
    ];
    let fake = Fake::new(|_| Reply::Data(json!({}))).await;
    for (reaction, problem) in reactions {
        let user = User::answering(reaction);
        let session = Session::with_control(&fake.runtime_dir(), user.clone()).await;
        for tool in CHANGES {
            let (denied, said) = session.call(tool, arguments(tool)).await;
            assert_denied(&denied, problem);
            assert!(said.contains("Nothing was changed"), "{said}");
        }
        assert_eq!(user.asked().len(), CHANGES.len(), "each call asks once");
        let ended = session.end().await;
        assert!(!ended.stderr.contains("testing/lamp") && !ended.stderr.contains("approved"), "{ended:?}");
    }
    assert!(fake.asked().is_empty());
}

/// An invalid call could not be carried out, so there is nothing to ask.
#[tokio::test]
async fn invalid_arguments_are_refused_before_the_user_is_asked() {
    let fake = Fake::new(|_| Reply::Data(json!({}))).await;
    let user = User::agreeing();
    let session = Session::with_control(&fake.runtime_dir(), user.clone()).await;
    let large = "x".repeat(65_537);
    for (tool, arguments) in [
        ("mqtt_publish", json!({ "profile": "venice", "topic": "testing/#", "payload": "on" })),
        ("mqtt_publish", json!({ "profile": "venice", "topic": "a" })),
        ("mqtt_publish", json!({ "profile": "venice", "topic": "a", "payload": large })),
        ("mqtt_publish", json!({ "profile": "venice", "topic": "a", "payload": "on", "retain": true })),
        ("mqtt_publish", json!({ "profile": "venice", "topic": "a", "payload": "on", "approved": true })),
        ("mqtt_clear_retained", json!({ "profile": "venice", "topic": "a", "confirm_topic": "b" })),
        ("mqtt_connect", json!({})),
    ] {
        let (refused, _) = session.call(tool, arguments).await;
        assert_eq!(refused["ok"], false);
        assert_ne!(refused["error"]["code"], "mqtt.mcp.approval_failed", "{refused:#}");
    }
    assert!(user.asked().is_empty() && fake.asked().is_empty());
    assert_eq!(session.end().await.code, Some(0));
}

/// The answers arrive in another order than the questions, and each counts for
/// its own call only.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn forms_that_are_open_together_are_told_apart() {
    let fake = Fake::new(|_| Reply::Refuse("mqtt.broker.unavailable", true)).await;
    let user = User::answering(|question| {
        if question.contains("\"testing/3\"") { yes() } else { Ok(ElicitResult::new(ElicitationAction::Decline)) }
    })
    .slow();
    let session = Session::with_control(&fake.runtime_dir(), user.clone()).await;
    let topics = ["testing/1", "testing/2", "testing/3", "testing/4"];
    let together = async {
        tokio::join!(
            session.call("mqtt_publish", publish(topics[0])),
            session.call("mqtt_publish", publish(topics[1])),
            session.call("mqtt_publish", publish(topics[2])),
            session.call("mqtt_publish", publish(topics[3])),
        )
    };
    let release = async {
        user.until_asked(4).await;
        assert!(fake.asked().is_empty(), "nothing is sent while a form is open");
        user.may_answer.add_permits(4);
    };
    let ((first, second, third, fourth), ()) = tokio::join!(together, release);
    for (denied, _) in [first, second, fourth] {
        assert_denied(&denied, "declined");
    }
    assert_eq!(third.0["error"]["code"], "mqtt.broker.unavailable");
    let asked = fake.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!((&asked[0]["args"]["topic"], &asked[0]["origin"]), (&json!("testing/3"), &json!("mcp")));
    assert_eq!(asked[0]["request_id"], third.0["request_id"]);

    // A yes is not remembered.
    user.may_answer.add_permits(1);
    session.call("mqtt_publish", publish("testing/3")).await;
    assert_eq!(user.asked().len(), 5);
    session.end().await;
}

const FORM: &str = "elicitation/create";

/// Call a tool and take the form that it opens.
async fn opened(wire: &mut Wire, id: i64) -> Value {
    wire.call(id, "mqtt_publish", publish("testing/lamp")).await;
    let form = wire.next().await;
    assert_eq!(form["method"], FORM, "{form}");
    form
}

#[tokio::test]
async fn an_ambiguous_answer_is_a_no_and_the_session_goes_on() {
    let fake = Fake::new(|_| Reply::Data(json!({}))).await;
    let mut wire = Wire::with_control(&fake.runtime_dir()).await;
    let accept = r#""action":"accept","content":{"approved":true}"#;
    for (id, answer) in [
        r#""result":{"action":"decline",ACCEPT}"#,
        r#""result":{"action":"accept","content":{"approved":false,"approved":true}}"#,
        r#""result":{"action":"decline"},"result":{ACCEPT}"#,
        r#""result":{ACCEPT},"error":{"code":1,"message":"no"}"#,
        r#""result":{"action":"perhaps","content":{"approved":true}}"#,
        r#""result":"yes""#,
        r#""result":{"approved":true}"#,
        r#""error":"no""#,
        r#""nothing":{}"#,
    ]
    .into_iter()
    .enumerate()
    {
        let form = opened(&mut wire, id as i64 + 1).await;
        let answer = answer.replace("ACCEPT", accept);
        wire.send(&format!(r#"{{"jsonrpc":"2.0","id":{},{answer}}}"#, form["id"])).await;
        let (denied, _) = checked(wire.next().await["result"].clone());
        assert_denied(&denied, "malformed");
    }
    // An answer to a question that nobody asked changes nothing either.
    wire.send(&format!(r#"{{"jsonrpc":"2.0","id":999,"result":{{{accept}}}}}"#)).await;
    let form = opened(&mut wire, 100).await;
    wire.send(&format!(r#"{{"jsonrpc":"2.0","id":{},"result":{{"action":"decline"}}}}"#, form["id"])).await;
    assert_denied(&checked(wire.next().await["result"].clone()).0, "declined");
    assert_eq!(wire.end().await.1.code, Some(0));
    assert!(fake.asked().is_empty());
}

/// It could be the answer, so going on would leave the user's decision unknown.
#[tokio::test]
async fn an_answer_without_a_usable_id_ends_the_session() {
    let fake = Fake::new(|_| Reply::Data(json!({}))).await;
    for answer in [
        r#"{"jsonrpc":"2.0","id":ID,"id":7,"result":{"action":"accept","content":{"approved":true}}}"#,
        r#"{"jsonrpc":"2.0","id":ID,"result":{"action":"accept""#,
        r#"[{"jsonrpc":"2.0","id":ID,"result":{"action":"accept","content":{"approved":true}}}]"#,
    ] {
        let mut wire = Wire::with_control(&fake.runtime_dir()).await;
        let form = opened(&mut wire, 1).await;
        wire.send(&answer.replace("ID", &form["id"].to_string())).await;
        let (denied, _) = checked(wire.next().await["result"].clone());
        assert_denied(&denied, "disconnected");
        assert_eq!(wire.end().await.1.code, Some(0));
    }
    assert!(fake.asked().is_empty());
}

#[tokio::test]
async fn a_cancelled_call_closes_its_form_and_a_late_yes_is_ignored() {
    let fake = Fake::new(|_| Reply::Refuse("mqtt.query.timeout", true)).await;
    let mut wire = Wire::with_control(&fake.runtime_dir()).await;
    let form = opened(&mut wire, 1).await;
    let cancel = json!({ "jsonrpc": "2.0", "method": "notifications/cancelled", "params": { "requestId": 1 } });
    wire.send(&cancel.to_string()).await;
    let closed = wire.next().await;
    assert_eq!(closed["method"], "notifications/cancelled", "{closed}");
    assert_eq!(closed["params"]["requestId"], form["id"]);
    let late = json!({ "action": "accept", "content": { "approved": true } });
    wire.send(&json!({ "jsonrpc": "2.0", "id": form["id"], "result": late }).to_string()).await;
    wire.call(2, "mqtt_status", json!({})).await;
    assert_eq!(wire.next().await["id"], 2, "the cancelled call gets no answer");
    assert_eq!(wire.end().await.1.code, Some(0));
    let asked = fake.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["op"], "status");
}

/// The MCP library alone would wait for five more seconds.
#[tokio::test]
async fn a_host_that_leaves_has_not_approved() {
    let fake = Fake::new(|_| Reply::Data(json!({}))).await;
    let mut wire = Wire::with_control(&fake.runtime_dir()).await;
    opened(&mut wire, 1).await;
    let started = Instant::now();
    let (_, ended) = wire.end().await;
    assert_eq!(ended.code, Some(0));
    assert!(started.elapsed() < Duration::from_secs(4), "{:?}", started.elapsed());
    assert!(fake.asked().is_empty());
}

/// With the real daemon and a scripted broker.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_approved_publish_reaches_the_broker_once_and_its_receipt_can_be_found() {
    let mut service = Service::collecting(CORPUS, NOW).await;
    let user = User::answering(|question| {
        if question.contains("home/") { Ok(ElicitResult::new(ElicitationAction::Decline)) } else { yes() }
    });
    let session = Session::with_control(&service.runtime_dir(), user.clone()).await;
    let (denied, _) = session.call("mqtt_publish", publish("home/lamp")).await;
    assert_denied(&denied, "declined");
    let lookup = json!({ "request_id": denied["request_id"] });
    let (status, _) = session.call("mqtt_status", lookup).await;
    assert_eq!(status["data"].get("receipt"), None, "{status:#}");

    let (called, message) =
        tokio::join!(session.call("mqtt_publish", publish("testing/lamp")), service.published(VENICE));
    let (made, said) = called;
    assert_eq!((message.topic.as_str(), message.payload.as_slice()), ("testing/lamp", &b"on"[..]));
    assert_eq!((&made["data"]["outcome"], &made["data"]["origin"]), (&json!("acknowledged"), &json!("mcp")));
    assert!(said.contains("does not show that a device acted") && !said.contains("testing/lamp"), "{said}");
    let (question, schema) = user.asked().pop().unwrap();
    for shown in ["\"venice\"", "Topic: \"testing/lamp\"", "QoS: 1", "Retained: no", "2 bytes of text\n\"on\""] {
        assert!(question.contains(shown), "{shown:?}: {question}");
    }
    assert_eq!(schema["required"], json!(["approved"]));
    assert_eq!(schema["properties"].as_object().unwrap().len(), 1);
    assert_eq!(schema["properties"]["approved"]["type"], "boolean");

    let (status, _) = session.call("mqtt_status", json!({ "request_id": made["request_id"] })).await;
    let mut expected = made["data"].clone();
    expected["kind"] = json!("profile");
    assert_eq!(status["data"]["receipt"], expected);
    // Only one: the next message is the next one asked for.
    let next = json!({ "profile": "venice", "topic": "testing/next", "payload_b64": "AP8=" });
    session.call("mqtt_publish", next).await;
    assert_eq!(service.published(VENICE).await.payload, [0, 0xFF]);
    let ended = session.end().await;
    for private in ["testing/lamp", "home/lamp", "Topic: "] {
        assert!(!ended.stderr.contains(private), "{private:?} is in {}", ended.stderr);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_lost_answer_tells_the_agent_not_to_repeat_the_call() {
    let fake = Fake::new(|_| Reply::HangUp).await;
    let session = Session::with_control(&fake.runtime_dir(), User::agreeing()).await;
    let (lost, said) = session.call("mqtt_publish", publish("testing/lamp")).await;
    assert_eq!(lost["error"]["code"], "mqtt.publish.unknown");
    assert!(said.contains("Do not repeat the call") && said.contains("mqtt_status"), "{said}");
    let asked = fake.asked();
    assert_eq!(asked.len(), 1);
    assert_eq!(asked[0]["request_id"], lost["request_id"]);
    session.end().await;
}
