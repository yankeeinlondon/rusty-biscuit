//! Asking the user, through the MCP host, before anything is changed.
//!
//! The question goes to the host as a form, a request of its own, while the
//! agent's call waits. Only a form that comes back with a clear yes lets the
//! call go on. This keeps an agent from acting unnoticed, but proves nothing: a
//! host can answer without asking anybody.

use std::fmt::Write as _;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use observed_mqtt::ApprovalProblem;
use observed_mqtt::profile::Qos;
use observed_mqtt::wire::{PublishRequest, Request};
use rmcp::RoleServer;
use rmcp::model::{
    BooleanSchema, CancelledNotificationParam, ClientResult, ElicitRequest, ElicitRequestParams,
    ElicitResult, ElicitationAction, ElicitationSchema, ServerRequest,
};
use rmcp::service::{ElicitationMode, PeerRequestOptions, RequestContext, ServiceError};
use serde_json::Value;

use crate::input::{Host, MALFORMED};

/// How long a form waits for its answer.
const LIMIT: Duration = Duration::from_secs(120);

/// The most payload bytes that a form shows.
const PREVIEW: usize = 256;

/// The one property of the form.
const APPROVED: &str = "approved";

/// Whether the host of this session can show a form.
///
/// From protocol 2026-07-28 on, a server can no longer send a request of its
/// own, so there the declared capability does not help.
pub fn is_possible(context: &RequestContext<RoleServer>) -> bool {
    context.protocol_version().is_some_and(|version| version.has_initialize())
        && context.peer.supported_elicitation_modes().contains(&ElicitationMode::Form)
}

/// Ask the user about `request`. Anything but `Ok` is a no.
pub async fn ask(
    request: &Request,
    context: &RequestContext<RoleServer>,
    host: &Host,
) -> Result<(), ApprovalProblem> {
    if !is_possible(context) {
        return Err(ApprovalProblem::Unsupported);
    }
    let _question = host.question();
    let form = ServerRequest::ElicitRequest(ElicitRequest::new(form(request)));
    let options = PeerRequestOptions::with_timeout(LIMIT);
    let sent = context.peer.send_cancellable_request(form, options).await;
    let form = sent.map_err(|error| problem(&error))?;
    let id = form.id.clone();
    // An answer that comes together with the end of the call is too late.
    let outcome = tokio::select! {
        biased;
        () = host.hung_up.cancelled() => return Err(ApprovalProblem::Disconnected),
        () = context.ct.cancelled() => Err(ApprovalProblem::Canceled),
        answer = form.await_response() => return match answer {
            Ok(ClientResult::ElicitResult(answer)) => read(&answer),
            Ok(_) => Err(ApprovalProblem::Malformed),
            Err(error) => Err(problem(&error)),
        },
    };
    let reason = Some("the call was cancelled".to_string());
    // The host closes the form. If it cannot be told, its answer is ignored.
    let _ = context.peer.notify_cancelled(CancelledNotificationParam::new(Some(id), reason)).await;
    outcome
}

fn problem(error: &ServiceError) -> ApprovalProblem {
    match error {
        ServiceError::Timeout { .. } => ApprovalProblem::Timeout,
        ServiceError::TransportClosed | ServiceError::TransportSend(_) => ApprovalProblem::Disconnected,
        ServiceError::Cancelled { .. } => ApprovalProblem::Canceled,
        ServiceError::McpError(error) if error.code.0 != MALFORMED => ApprovalProblem::HostFailed,
        _ => ApprovalProblem::Malformed,
    }
}

fn read(answer: &ElicitResult) -> Result<(), ApprovalProblem> {
    match answer.action {
        ElicitationAction::Accept => {}
        ElicitationAction::Decline => return Err(ApprovalProblem::Declined),
        ElicitationAction::Cancel => return Err(ApprovalProblem::Closed),
        _ => return Err(ApprovalProblem::Malformed),
    }
    let Some(Value::Object(content)) = &answer.content else { return Err(ApprovalProblem::Malformed) };
    match content.get(APPROVED) {
        Some(Value::Bool(true)) if content.len() == 1 => Ok(()),
        Some(Value::Bool(false)) if content.len() == 1 => Err(ApprovalProblem::Declined),
        _ => Err(ApprovalProblem::Malformed),
    }
}

fn form(request: &Request) -> ElicitRequestParams {
    let describe = |property: BooleanSchema| {
        property.title("Approve this change").description("Applies to this one change only.").with_default(false)
    };
    let requested_schema = ElicitationSchema::builder()
        .required_bool_with(APPROVED, describe)
        .build()
        .expect("the property is defined");
    ElicitRequestParams::FormElicitationParams { meta: None, message: message(request), requested_schema }
}

/// What the user decides about. Everything that the agent chose is on one line
/// and in quotes, with `Debug` escaping quotes, line breaks, and invisible
/// characters, so that it cannot pass for a part of the question.
fn message(request: &Request) -> String {
    match request {
        Request::Connect(session) => format!(
            "An agent asks to connect the broker profile {:?}.\n\n\
             The configuration will say that it is enabled, so this stays in effect after a restart.",
            session.profile.as_str(),
        ),
        Request::Disconnect(session) => format!(
            "An agent asks to disconnect the broker profile {:?}.\n\n\
             Nothing will be collected from this broker, for anyone, until the profile is connected again. \
             The configuration will say that it is disabled, so this stays in effect after a restart.",
            session.profile.as_str(),
        ),
        Request::Publish(publish) => publishing(publish),
        Request::ClearRetained(clear) => format!(
            "An agent asks to delete the retained message of one topic, through the broker profile {:?}. \
             Quoted text comes from the agent.\n\n\
             Topic: {:?}\n\
             QoS: 1, the broker confirms it\n\
             Retained: yes, new subscribers will no longer get the message that the broker keeps now",
            clear.profile.as_str(),
            clear.topic.as_str(),
        ),
        _ => unreachable!("it changes nothing that an agent may ask for"),
    }
}

fn publishing(publish: &PublishRequest) -> String {
    let qos = match publish.qos {
        Some(Qos::AtLeastOnce) => "1, the broker confirms it",
        None | Some(Qos::AtMostOnce) => "0, nothing confirms it",
    };
    let retained = if publish.retain == Some(true) {
        "yes, the broker keeps it for new subscribers and replaces what it keeps now"
    } else {
        "no"
    };
    let mut message = format!(
        "An agent asks to send a message through the broker profile {:?}. Devices can act on it. Quoted text \
         comes from the agent.\n\n\
         Topic: {:?}\nQoS: {qos}\nRetained: {retained}\n",
        publish.profile.as_str(),
        publish.topic.as_str(),
    );
    let payload = publish.payload_bytes().expect("the request is valid");
    let bytes = if payload.len() == 1 { "byte" } else { "bytes" };
    let _ = write!(message, "Payload: {} {bytes}", payload.len());
    if payload.is_empty() {
        return message;
    }
    let (kind, shown, preview) = match str::from_utf8(&payload) {
        Ok(text) => {
            let shown = text.floor_char_boundary(PREVIEW);
            ("text", shown, format!("{:?}", &text[..shown]))
        }
        Err(_) => {
            let shown = payload.len().min(PREVIEW);
            ("binary, as base64", shown, format!("{:?}", STANDARD.encode(&payload[..shown])))
        }
    };
    if shown < payload.len() {
        let hidden = payload.len() - shown;
        let _ = write!(message, " of {kind}. CUT: only the first {shown} are shown, {hidden} are not\n{preview}");
    } else {
        let _ = write!(message, " of {kind}\n{preview}");
    }
    message
}

#[cfg(test)]
mod tests {
    use observed_mqtt::wire::Operation;
    use serde_json::json;

    use super::*;

    fn asked(operation: Operation, arguments: Value) -> String {
        message(&Request::from_arguments(operation, arguments).unwrap())
    }

    #[test]
    fn each_question_names_the_whole_target_and_the_effect() {
        let questions = [
            (Operation::Connect, json!({ "profile": "venice" })),
            (Operation::Disconnect, json!({ "profile": "venice" })),
            (Operation::Publish, json!({ "profile": "venice", "topic": "home/lamp/set", "payload": "on" })),
            (
                Operation::Publish,
                json!({ "profile": "venice", "topic": "a", "payload_b64": "AP8=", "qos": 1,
                        "retain": true, "confirm_topic": "a" }),
            ),
            (Operation::ClearRetained, json!({ "profile": "venice", "topic": "a/b", "confirm_topic": "a/b" })),
        ];
        let shown = questions.map(|(operation, arguments)| asked(operation, arguments));
        insta::assert_snapshot!(shown.join("\n\n----\n\n"));
    }

    #[test]
    fn text_from_the_agent_cannot_pass_for_the_question() {
        let topic = "lamp\u{202e}\u{200b}\u{7}\"\nQoS: 9";
        let arguments = json!({ "profile": "v", "topic": topic, "payload": "on\"\r\nTopic: \"\u{1b}[2Jsafe" });
        let shown = asked(Operation::Publish, arguments);
        assert!(shown.contains(r#"Topic: "lamp\u{202e}\u{200b}\u{7}\"\nQoS: 9""#), "{shown}");
        assert!(shown.ends_with(r#""on\"\r\nTopic: \"\u{1b}[2Jsafe""#), "{shown}");
        assert_eq!(shown.lines().filter(|line| line.starts_with("Topic: ")).count(), 1);
    }

    #[test]
    fn a_long_payload_is_cut_with_a_notice_and_a_long_topic_never() {
        let topic = "é/".repeat(20_000);
        let text = "a".to_string() + &"é".repeat(200);
        let arguments = json!({ "profile": "v", "topic": topic, "payload": text });
        let shown = asked(Operation::Publish, arguments);
        assert!(shown.contains(&format!("Topic: {topic:?}\n")));
        // The 256th byte is the first half of a character.
        let preview = format!("\"a{}\"", "é".repeat(127));
        let expected = format!("Payload: 401 bytes of text. CUT: only the first 255 are shown, 146 are not\n{preview}");
        assert!(shown.ends_with(&expected), "{}", &shown[shown.len() - 400..]);

        let binary = STANDARD.encode([0xFF; 300]);
        let shown = asked(Operation::Publish, json!({ "profile": "v", "topic": "a", "payload_b64": binary }));
        let expected = format!(
            "Payload: 300 bytes of binary, as base64. CUT: only the first 256 are shown, 44 are not\n{:?}",
            STANDARD.encode([0xFF; 256]),
        );
        assert!(shown.ends_with(&expected), "{shown}");
        let exact = asked(Operation::Publish, json!({ "profile": "v", "topic": "a", "payload": "x".repeat(256) }));
        assert!(exact.contains("Payload: 256 bytes of text\n") && !exact.contains("CUT"), "{exact}");
        let empty = asked(Operation::Publish, json!({ "profile": "v", "topic": "a", "payload": "" }));
        assert!(empty.ends_with("Payload: 0 bytes"), "{empty}");
    }

    #[test]
    fn only_an_accepted_form_with_exactly_one_yes_is_a_yes() {
        let answer = |action: &str, content: Value| -> ElicitResult {
            serde_json::from_value(json!({ "action": action, "content": content })).unwrap()
        };
        assert_eq!(read(&answer("accept", json!({ "approved": true }))), Ok(()));
        assert_eq!(read(&answer("accept", json!({ "approved": false }))), Err(ApprovalProblem::Declined));
        assert_eq!(read(&answer("decline", json!({ "approved": true }))), Err(ApprovalProblem::Declined));
        assert_eq!(read(&answer("cancel", json!({ "approved": true }))), Err(ApprovalProblem::Closed));
        for content in [
            json!({}), json!(null), json!(true), json!([true]), json!({ "approved": "true" }),
            json!({ "approved": 1 }), json!({ "approved": null }), json!({ "Approved": true }),
            json!({ "approved": true, "remember": true }),
        ] {
            assert_eq!(read(&answer("accept", content.clone())), Err(ApprovalProblem::Malformed), "{content}");
        }
    }
}
