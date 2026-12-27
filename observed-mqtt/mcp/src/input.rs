//! Standard input, checked before the MCP library reads it.
//!
//! The library keeps the last of two equal keys and drops what it cannot read.
//! Either could turn a broken answer to a question for approval into a yes, or
//! leave the question open. So every line is checked here first, and one that
//! cannot count is replaced by a message that says so.

use std::io;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, ready};

use observed_mqtt::is_unambiguous_json;
use rmcp::transport::async_rw::DEFAULT_MAX_LINE_LENGTH;
use serde::Deserialize;
use serde::de::IgnoredAny;
use serde_json::{Value, json};
use tokio::io::{AsyncRead, ReadBuf};
use tokio_util::sync::CancellationToken;

/// The code of the error that takes the place of an answer that cannot be
/// used.
pub const MALFORMED: i32 = -32700;

/// What is known about the host of this session.
#[derive(Clone, Default)]
pub struct Host {
    /// Cancelled once the host has closed standard input.
    pub hung_up: CancellationToken,
    questions: Arc<AtomicUsize>,
}

/// Counts as an open question until it is dropped.
pub struct Question(Arc<AtomicUsize>);

impl Host {
    pub fn question(&self) -> Question {
        self.questions.fetch_add(1, Ordering::SeqCst);
        Question(Arc::clone(&self.questions))
    }

    fn is_asked(&self) -> bool {
        self.questions.load(Ordering::SeqCst) > 0
    }
}

impl Drop for Question {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Standard input. It also says when the host has closed it: the MCP library
/// lets running calls finish for some seconds after that, which is right for a
/// query, but neither for a watch nor for a question.
pub struct Input<R> {
    stdin: R,
    host: Host,
    /// The start of a line whose end has not arrived.
    line: Vec<u8>,
    /// Checked lines, of which `given` bytes were passed on.
    checked: Vec<u8>,
    given: usize,
    ended: bool,
}

impl<R> Input<R> {
    pub fn new(stdin: R, host: Host) -> Self {
        Self { stdin, host, line: Vec::new(), checked: Vec::new(), given: 0, ended: false }
    }

    fn end(&mut self) {
        self.ended = true;
        self.host.hung_up.cancel();
    }

    fn accept(&mut self, mut bytes: &[u8]) {
        while let Some(end) = bytes.iter().position(|byte| *byte == b'\n') {
            self.line.extend_from_slice(&bytes[..=end]);
            bytes = &bytes[end + 1..];
            let line = std::mem::take(&mut self.line);
            match check(&line) {
                Checked::Good => self.checked.extend(line),
                Checked::Replaced(message) => {
                    self.checked.extend(message.to_string().into_bytes());
                    self.checked.push(b'\n');
                }
                // Perhaps the answer to a question, but to which?
                Checked::Unassigned { .. } if self.host.is_asked() => return self.end(),
                Checked::Unassigned { readable: true } => self.checked.extend(line),
                Checked::Unassigned { readable: false } | Checked::Useless => {}
            }
        }
        self.line.extend_from_slice(bytes);
        // The library refuses a line of this length, and knows how to do that
        // without keeping it.
        if self.line.len() > DEFAULT_MAX_LINE_LENGTH + 2 {
            self.checked.append(&mut self.line);
        }
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for Input<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        context: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = &mut *self;
        loop {
            let waiting = &this.checked[this.given..];
            if !waiting.is_empty() {
                let count = waiting.len().min(buffer.remaining());
                buffer.put_slice(&waiting[..count]);
                this.given += count;
                return Poll::Ready(Ok(()));
            }
            this.checked.clear();
            this.given = 0;
            if this.ended {
                return Poll::Ready(Ok(()));
            }
            let mut bytes = [0; 8192];
            let mut read = ReadBuf::new(&mut bytes);
            match ready!(Pin::new(&mut this.stdin).poll_read(context, &mut read)) {
                Ok(()) if !read.filled().is_empty() => this.accept(read.filled()),
                outcome => {
                    this.end();
                    return Poll::Ready(outcome);
                }
            }
        }
    }
}

enum Checked {
    Good,
    /// To be passed on instead.
    Replaced(Value),
    /// It could be an answer, but not to a particular question.
    Unassigned { readable: bool },
    /// It asks for nothing and answers nothing.
    Useless,
}

/// What decides who a message is for. A repeated key makes it unreadable.
#[derive(Deserialize)]
struct Header {
    id: Option<Id>,
    method: Option<IgnoredAny>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Id {
    Number(i64),
    Text(String),
}

impl From<Id> for Value {
    fn from(id: Id) -> Self {
        match id {
            Id::Number(number) => number.into(),
            Id::Text(text) => text.into(),
        }
    }
}

fn check(line: &[u8]) -> Checked {
    let line = line.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(line);
    if line.trim_ascii().is_empty() {
        return Checked::Good;
    }
    let clear = is_unambiguous_json(line);
    match serde_json::from_slice::<Header>(line) {
        Ok(Header { method: Some(_), .. }) if clear => Checked::Good,
        Ok(Header { id: None, method: Some(_) }) => Checked::Useless,
        // A call without a name is refused under its own ID.
        Ok(Header { id: Some(id), method: Some(_) }) => Checked::Replaced(json!({
            "jsonrpc": "2.0", "id": Value::from(id), "method": "tools/call", "params": {},
        })),
        Ok(Header { id: Some(id), method: None }) => {
            if clear && is_answer(line) {
                return Checked::Good;
            }
            let error = json!({ "code": MALFORMED, "message": "the answer cannot be used" });
            Checked::Replaced(json!({ "jsonrpc": "2.0", "id": Value::from(id), "error": error }))
        }
        Ok(Header { id: None, method: None }) | Err(_) => Checked::Unassigned { readable: clear },
    }
}

/// Whether a response has either a result or an error, and not both.
fn is_answer(line: &[u8]) -> bool {
    let Ok(answer) = serde_json::from_slice::<Value>(line) else { return false };
    match (answer.get("result"), answer.get("error")) {
        (Some(_), None) => true,
        (None, Some(error)) => error["code"].is_i64() && error["message"].is_string(),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use tokio::io::AsyncReadExt as _;

    use super::*;

    async fn passed(lines: &str, asked: bool) -> (Vec<Value>, bool) {
        let host = Host::default();
        let _question = asked.then(|| host.question());
        // Longer than the input, so that only the filter can end it early.
        let endless = lines.as_bytes().chain(tokio::io::repeat(b' ').take(1 << 16));
        let mut input = Input::new(endless, host.clone());
        let mut bytes = vec![0; 4096];
        let mut read = Vec::new();
        while read.len() < 1 << 16 {
            match input.read(&mut bytes).await.unwrap() {
                0 => break,
                count => read.extend_from_slice(&bytes[..count]),
            }
        }
        let text = String::from_utf8(read).unwrap();
        let messages = text.lines().filter(|line| !line.trim().is_empty());
        let ended_early = input.stdin.get_ref().1.limit() > 0;
        (messages.map(|line| serde_json::from_str(line).unwrap()).collect(), ended_early)
    }

    #[tokio::test]
    async fn a_message_that_cannot_count_gets_an_answer_under_its_own_id() {
        for (line, id) in [
            (r#"{"jsonrpc":"2.0","id":7,"result":{"action":"decline","action":"accept"}}"#, json!(7)),
            (r#"{"jsonrpc":"2.0","id":"a","result":{},"result":{"action":"accept"}}"#, json!("a")),
            (r#"{"jsonrpc":"2.0","id":7,"result":{},"error":{"code":1,"message":""}}"#, json!(7)),
            (r#"{"jsonrpc":"2.0","id":7,"error":"no"}"#, json!(7)),
            (r#"{"jsonrpc":"2.0","id":7}"#, json!(7)),
        ] {
            let (messages, ended) = passed(&format!("{line}\n"), true).await;
            assert_eq!(messages.len(), 1, "{line}");
            assert_eq!((&messages[0]["id"], &messages[0]["error"]["code"]), (&id, &json!(MALFORMED)), "{line}");
            assert!(!ended, "{line}");
        }
        let call = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"a","name":"b"}}"#;
        let (messages, ended) = passed(&format!("{call}\n"), true).await;
        assert_eq!(messages, [json!({ "jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {} })]);
        assert!(!ended);
    }

    #[tokio::test]
    async fn an_answer_to_nobody_ends_the_session_only_while_a_question_is_open() {
        for line in [
            "{",
            r#"{"id":1,"id":2,"result":{"action":"accept"}}"#,
            r#"{"id":null,"result":{"action":"accept"}}"#,
            r#"{"id":[1],"result":{}}"#,
            r#"[{"id":1,"result":{}}]"#,
        ] {
            let after = r#"{"jsonrpc":"2.0","method":"later"}"#;
            let text = format!("{line}\n{after}\n");
            assert_eq!(passed(&text, true).await, (Vec::new(), true), "{line}");
            let (messages, ended) = passed(&text, false).await;
            assert_eq!(messages.last(), Some(&serde_json::from_str(after).unwrap()), "{line}");
            assert!(!ended, "{line}");
        }
    }

    #[tokio::test]
    async fn good_messages_pass_unchanged_and_in_order() {
        let lines = "\u{feff}{\"id\":1,\"method\":\"a\"}\r\n\n{\"method\":\"b\"}\n\
                     {\"id\":2,\"result\":{\"é\":1e3}}\n{\"id\":3,\"error\":{\"code\":-1,\"message\":\"x\"}}\n";
        let host = Host::default();
        let _question = host.question();
        let mut input = Input::new(lines.as_bytes(), host.clone());
        let mut read = String::new();
        input.read_to_string(&mut read).await.unwrap();
        assert_eq!(read, lines);
        assert!(host.hung_up.is_cancelled());
    }

    #[tokio::test]
    async fn a_line_that_is_too_long_is_left_to_the_library() {
        let line = "x".repeat(DEFAULT_MAX_LINE_LENGTH + 10_000);
        let mut input = Input::new(line.as_bytes(), Host::default());
        let mut read = Vec::new();
        input.read_to_end(&mut read).await.unwrap();
        assert!(read.len() > DEFAULT_MAX_LINE_LENGTH);
    }
}
