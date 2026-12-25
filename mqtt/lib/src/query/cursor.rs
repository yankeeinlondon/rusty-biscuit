//! Cursors: a query's whole position, written as one opaque token.
//!
//! A cursor grants nothing. A caller can build one by hand, so every field is
//! checked again and the profile is looked up again on each page.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::Snapshot;
use crate::error::{Error, Violation};
use crate::model::Cursor;
use crate::strict;
use crate::time::{TimeWindow, Timestamp};
use crate::topic::TopicName;
use crate::wire::Operation;

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Token<K> {
    v: u32,
    op: Operation,
    /// [`binding`] of the request.
    q: String,
    /// The first page's `now`, in microseconds.
    at: i64,
    /// The window, in microseconds.
    w: Option<(i64, i64)>,
    high: i64,
    epoch: i64,
    key: K,
}

/// Identifies a request. `arguments` must leave out the cursor, and the limit,
/// which may change from page to page.
///
/// A repeated `since: 15m` therefore matches by its spelling, while the window
/// it meant on the first page comes from the cursor.
pub(super) fn binding(arguments: &impl Serialize) -> Result<String, Error> {
    let text = serde_json::to_string(arguments).map_err(|_| invalid())?;
    Ok(format!("{:016x}", biscuit_hash::xx_hash(&text)))
}

pub(super) fn encode<K: Serialize>(
    operation: Operation,
    binding: &str,
    snapshot: &Snapshot,
    key: K,
) -> Result<Cursor, Error> {
    let token = Token {
        v: VERSION,
        op: operation,
        q: binding.to_string(),
        at: snapshot.observed.as_micros(),
        w: snapshot.window.map(|window| (window.since.as_micros(), window.until.as_micros())),
        high: snapshot.high_water,
        epoch: snapshot.epoch,
        key,
    };
    let json = serde_json::to_vec(&token).map_err(|_| invalid())?;
    Cursor::new(URL_SAFE_NO_PAD.encode(json)).map_err(|_| invalid())
}

/// ## Errors
///
/// `mqtt.cursor.invalid` for a token that is damaged, or that was issued for
/// another operation or request.
pub(super) fn decode<K: DeserializeOwned>(
    cursor: &Cursor,
    operation: Operation,
    binding: &str,
) -> Result<(Snapshot, K), Error> {
    let json = URL_SAFE_NO_PAD.decode(cursor.as_str()).map_err(|_| invalid())?;
    let value = strict::parse(&json).map_err(|_| invalid())?;
    // Checked first, because another operation's key has another shape.
    let names = |field: &str, expected: &str| value.get(field).and_then(|v| v.as_str()) == Some(expected);
    if value.get("v").and_then(|v| v.as_u64()) != Some(u64::from(VERSION)) {
        return Err(invalid());
    }
    if !names("op", operation.wire_name()) || !names("q", binding) {
        return Err(Error::request(Some("args.cursor"), Violation::CursorScope));
    }
    let token: Token<K> = strict::decode(value, "").map_err(|_| invalid())?;
    let time = |micros| Timestamp::from_micros(micros).ok_or_else(invalid);
    let window = match token.w {
        Some((since, until)) if since < until => {
            Some(TimeWindow { since: time(since)?, until: time(until)? })
        }
        Some(_) => return Err(invalid()),
        None => None,
    };
    if token.high < 0 || token.epoch < 0 {
        return Err(invalid());
    }
    let snapshot =
        Snapshot { observed: time(token.at)?, window, high_water: token.high, epoch: token.epoch };
    Ok((snapshot, token.key))
}

pub(super) fn invalid() -> Error {
    Error::request(Some("args.cursor"), Violation::CursorSyntax)
}

/// The position in a list sorted by topic: continue after this one.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct TopicKey {
    /// Base64, because escaping a hostile topic in JSON can take six times its
    /// size and the cursor must stay within its own limit.
    after: String,
}

impl TopicKey {
    pub(super) fn new(topic: &TopicName) -> Self {
        Self { after: URL_SAFE_NO_PAD.encode(topic.as_str()) }
    }

    pub(super) fn topic(&self) -> Result<TopicName, Error> {
        let bytes = URL_SAFE_NO_PAD.decode(&self.after).map_err(|_| invalid())?;
        let topic = String::from_utf8(bytes).map_err(|_| invalid())?;
        TopicName::new(topic).map_err(|_| invalid())
    }

    /// The most a cursor holding `topic` adds to a reply: base64 twice.
    pub(super) fn cost(topic: &TopicName) -> usize {
        topic.as_str().len() * 16 / 9 + 8
    }
}
