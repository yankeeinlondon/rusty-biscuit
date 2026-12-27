//! Results: what the daemon answers and every front end presents.
//!
//! Optional facts are omitted when absent, never written as `null`, so one
//! value has the same shape in JSON, YAML, and TOML.

use std::fmt;
use std::str::FromStr;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::{Error, ErrorCode, Violation};
use crate::profile::{ProfileId, Protocol, Qos, Scheme};
use crate::time::{TimeWindow, Timestamp};
use crate::topic::{TopicFilter, TopicName, TopicPrefix, validated_string};
use crate::wire::{Operation, RequestOrigin};

/// The most payload bytes a list result previews per message.
pub const PREVIEW_BYTES: usize = 4 * 1024;

/// Defines a non-negative integer ID that is written as a decimal string, so
/// that JSON readers with 53-bit numbers keep it exact.
macro_rules! decimal_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(try_from = "String", into = "String")]
        pub struct $name(i64);

        impl $name {
            /// `None` for a negative number.
            #[must_use]
            pub fn new(value: i64) -> Option<Self> {
                (value >= 0).then_some(Self(value))
            }

            #[must_use]
            pub fn get(self) -> i64 {
                self.0
            }
        }

        impl FromStr for $name {
            type Err = Violation;
            fn from_str(value: &str) -> Result<Self, Self::Err> {
                // One spelling per ID: no sign and no leading zero.
                let canonical = value.bytes().all(|b| b.is_ascii_digit())
                    && (value == "0" || !value.starts_with('0'));
                match value.parse() {
                    Ok(id) if canonical => Ok(Self(id)),
                    _ => Err(Violation::MessageId),
                }
            }
        }

        impl TryFrom<String> for $name {
            type Error = Violation;
            fn try_from(value: String) -> Result<Self, Self::Error> {
                value.parse()
            }
        }

        impl From<$name> for String {
            fn from(value: $name) -> Self {
                value.0.to_string()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(f)
            }
        }
    };
}

decimal_id! {
    /// A message's durable ID: its archive sequence number. IDs increase in
    /// commit order across all profiles. `0` precedes every message, so it is
    /// a valid point to resume from but never names one.
    Seq
}

decimal_id! {
    /// One broker connection of a profile. It increases with every connection
    /// and stays distinct across daemon restarts.
    ConnectionGeneration
}

validated_string! {
    /// An opaque position in a paged query. It grants no access, and only the
    /// daemon that issued it can read it.
    Cursor, check_cursor
}

/// Far above any cursor the daemon issues; it only stops a caller from making
/// the daemon decode an arbitrarily long one.
const MAX_CURSOR_BYTES: usize = 256 * 1024;

fn check_cursor(value: &str) -> Result<(), Violation> {
    let url_safe = |b: u8| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.');
    if (1..=MAX_CURSOR_BYTES).contains(&value.len()) && value.bytes().all(url_safe) {
        Ok(())
    } else {
        Err(Violation::CursorSyntax)
    }
}

/// How payload bytes are written as text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
    Utf8,
    Base64,
}

/// A payload, or the start of one. `bytes` is always the original size, so an
/// empty payload is distinct from a missing message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayloadView {
    pub encoding: Encoding,
    pub bytes: u64,
    pub truncated: bool,
    pub payload: String,
}

impl PayloadView {
    /// View at most `limit` of the original bytes. A valid UTF-8 payload is cut
    /// at a character boundary; anything else is standard base64.
    #[must_use]
    pub fn new(payload: &[u8], limit: usize) -> Self {
        let start = &payload[..payload.len().min(limit)];
        Self::from_start(start, payload.len() as u64, std::str::from_utf8(payload).is_ok())
    }

    /// View the first bytes of a payload of `bytes` bytes. `utf8` says whether
    /// the whole payload is valid UTF-8, which its start alone cannot show.
    pub(crate) fn from_start(start: &[u8], bytes: u64, utf8: bool) -> Self {
        let (encoding, shown, payload) = if utf8 {
            let whole = match std::str::from_utf8(start) {
                Ok(_) => start.len(),
                Err(error) => error.valid_up_to(),
            };
            (Encoding::Utf8, whole, String::from_utf8_lossy(&start[..whole]).into_owned())
        } else {
            (Encoding::Base64, start.len(), STANDARD.encode(start))
        };
        Self { encoding, bytes, truncated: (shown as u64) < bytes, payload }
    }
}

/// An MQTT 5 user property. Order and repeats are significant.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserProperty {
    pub name: String,
    pub value: String,
}

/// The MQTT 5 properties a message arrived with.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MessageProperties {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
    /// The sender's claim that the payload is UTF-8, which is not verified.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub payload_is_utf8: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expiry_seconds: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub response_topic: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub correlation_data_b64: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub user_properties: Vec<UserProperty>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subscription_ids: Vec<u32>,
}

/// One observed delivery. Equal payloads, retained replays, and possible
/// duplicates are separate messages.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Message {
    pub seq: Seq,
    pub topic: TopicName,
    pub received_at: Timestamp,
    pub qos: Qos,
    /// The RETAIN flag as received. A replayed retained message does not prove
    /// that the device is active.
    pub retained: bool,
    /// The DUP flag as received.
    pub dup: bool,
    /// Tells apart deliveries from before and after a reconnect.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<ConnectionGeneration>,
    #[serde(flatten)]
    pub payload: PayloadView,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub properties: Option<MessageProperties>,
}

/// A bounded slice of one message's original bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PayloadRange {
    pub offset: u64,
    pub payload_b64: String,
    /// Where the next range starts; absent at the end of the payload.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_offset: Option<u64>,
}

/// One message, with a byte range when the request asked for one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageDetail {
    pub profile: ProfileId,
    pub message: Message,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<PayloadRange>,
}

/// How much of the requested window collection can vouch for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Coverage {
    /// An accepted subscription covered the filter throughout.
    Complete,
    /// Collection was interrupted, or covered only part of the filter.
    Partial,
    /// Nothing was collecting for the filter.
    Unknown,
}

/// One page of results.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page<T> {
    pub profile: ProfileId,
    pub coverage: Coverage,
    pub items: Vec<T>,
    /// Present while unscanned candidates remain, even on an empty page.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<Cursor>,
}

/// A concrete topic in the archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopicSummary {
    pub topic: TopicName,
    pub count: u64,
    pub last_seq: Seq,
    pub last_seen: Timestamp,
    /// The last arrival that was not a retained replay.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_live: Option<Timestamp>,
}

/// Totals for the topics on one page below a branch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BranchSummary {
    pub prefix: TopicPrefix,
    pub topics: u64,
    pub messages: u64,
}

/// A page of topics with rollups that count this page only.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopicPage {
    #[serde(flatten)]
    pub page: Page<TopicSummary>,
    pub branches: Vec<BranchSummary>,
}

/// Why collection was interrupted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GapReason {
    /// The collector was not running, or its host was asleep.
    CollectorDown,
    /// The profile had started but was not yet connected.
    Startup,
    /// Connected, with no answer yet to the subscription request.
    Subscribing,
    /// The connection to the broker was lost.
    TransportOutage,
    /// The broker refused the filter or granted a lower QoS.
    SubscriptionRefused,
    /// An operator disconnected the profile, or it left the configuration.
    Disabled,
    /// Messages arrived faster than they could be stored.
    Overload,
    /// The archive could not be written.
    StorageFailure,
    /// A message was larger than the configured limit.
    Oversize,
    /// The broker sent a packet that could not be decoded.
    Malformed,
    /// The host's clock moved backwards, so times in the interval are
    /// ambiguous.
    ClockChanged,
}

/// An interval for which messages may be missing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gap {
    /// Absent when the gap affects the whole profile.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<TopicFilter>,
    pub reason: GapReason,
    pub start: Timestamp,
    /// Absent while the interruption continues.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end: Option<Timestamp>,
    /// The interval is an estimate, not a pair of observed events.
    pub uncertain: bool,
    /// The number of messages known to be lost. Absent when unknown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lost_count: Option<u64>,
}

/// Counts over a filter and a window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Stats {
    pub profile: ProfileId,
    pub coverage: Coverage,
    pub window: TimeWindow,
    pub messages: u64,
    pub payload_bytes: u64,
    pub retained: u64,
    pub duplicates: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_received: Option<Timestamp>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_received: Option<Timestamp>,
    /// Present when these totals cover only part of the window so far.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<Cursor>,
}

/// What the absence of a live message means.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Silence {
    /// Collection was complete and no live message arrived.
    Silent,
    /// Every recorded message was a retained replay.
    RetainedOnly,
    /// A gap or pruned history means a message could have been missed.
    Uncertain,
}

/// A previously observed topic with no live message in the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SilentTopic {
    pub topic: TopicName,
    pub status: Silence,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_live: Option<Timestamp>,
}

/// Why a watch returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    Count,
    Deadline,
    PageLimit,
    Gap,
}

/// The messages one watch call collected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchBatch {
    pub profile: ProfileId,
    pub coverage: Coverage,
    pub items: Vec<Message>,
    pub stop: StopReason,
    /// Pass as `after_seq` to continue without skipping a match.
    pub resume_seq: Seq,
}

/// The state of a profile's connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    Starting,
    Connecting,
    Subscribing,
    Ready,
    /// Connected, but not every filter was granted at its requested QoS.
    Degraded,
    Backoff,
    Stopping,
    Stopped,
    /// Not enabled in the configuration, so nothing is collected.
    Disabled,
}

/// The broker's answer to one subscription.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Grant {
    Pending,
    Granted { qos: Qos },
    Refused { reason_code: u8 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterStatus {
    pub filter: TopicFilter,
    pub requested_qos: Qos,
    pub grant: Grant,
}

/// One configured profile and its subscriptions. The broker's host is left
/// out; `mqttd`'s configuration holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Connection {
    pub profile: ProfileId,
    pub transport: Scheme,
    pub protocol: Protocol,
    pub state: ConnectionState,
    pub filters: Vec<FilterStatus>,
    pub reconnects: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub generation: Option<ConnectionGeneration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_error: Option<Error>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConnectionPage {
    pub items: Vec<Connection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<Cursor>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageStatus {
    pub writable: bool,
    pub payload_bytes: u64,
    pub payload_budget_bytes: u64,
    pub file_bytes: u64,
    pub free_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueueStatus {
    pub messages: u64,
    pub bytes: u64,
}

/// Stands for one configuration file and the directory its relative paths
/// resolve from, as the service sees them. It is a digest: the paths cannot be
/// read from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct ConfigBinding(String);

impl ConfigBinding {
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn from_digest(digest: [u8; 32]) -> Self {
        Self(digest.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

impl TryFrom<String> for ConfigBinding {
    type Error = Violation;
    fn try_from(value: String) -> Result<Self, Self::Error> {
        let hex = |b: u8| matches!(b, b'0'..=b'9' | b'a'..=b'f');
        if value.len() == 64 && value.bytes().all(hex) { Ok(Self(value)) } else { Err(Violation::ConfigBinding) }
    }
}

impl From<ConfigBinding> for String {
    fn from(value: ConfigBinding) -> Self {
        value.0
    }
}

/// Which configuration a service was started with. It stays the same across
/// restarts and edits of the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigIdentity {
    pub binding: ConfigBinding,
    /// Whether the operating system's service manager runs it, as
    /// `mqttd service` arranged.
    #[serde(default)]
    pub managed: bool,
}

/// Whether a reload put the configuration into effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Application {
    Applied,
    /// Nothing was applied, because `restart` names settings that only a
    /// restart can change.
    RestartRequired,
}

/// A setting that is read only when the service starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RestartSetting {
    DataDir,
    Limits,
    RuntimeDir,
    Storage,
}

impl fmt::Display for RestartSetting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            RestartSetting::DataDir => "data_dir",
            RestartSetting::Limits => "limits",
            RestartSetting::RuntimeDir => "runtime_dir",
            RestartSetting::Storage => "storage",
        })
    }
}

/// How the configuration file differs from the settings that were in use, and
/// whether it is in use now. Every list is sorted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReloadResult {
    pub application: Application,
    pub added: Vec<ProfileId>,
    pub changed: Vec<ProfileId>,
    pub removed: Vec<ProfileId>,
    pub unchanged: Vec<ProfileId>,
    pub restart: Vec<RestartSetting>,
}

/// What `mqtt connect` changed in the configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SetupResult {
    /// The brokers whose settings differ from before, sorted.
    pub affected: Vec<ProfileId>,
    pub file_changed: bool,
    pub application: SetupApplication,
}

/// Whether a daemon uses the configuration as it is saved now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SetupApplication {
    Applied,
    /// No daemon is running. The next one to start uses it.
    Stopped,
    /// The running daemon has to be restarted first.
    RestartRequired,
    /// It could not be applied, or nobody can tell whether it was.
    Failed,
}

/// The recorded outcome of a reload.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReloadOutcome {
    Pending,
    Applied,
    RestartRequired,
    /// The previous settings stayed in use.
    Failed,
    Unknown,
}

/// The durable record of one reload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReloadReceipt {
    pub request_id: Uuid,
    pub origin: RequestOrigin,
    pub outcome: ReloadOutcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<ReloadResult>,
    /// Why it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<ErrorCode>,
    pub started_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<Timestamp>,
}

/// The record of any request that could change something.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Receipt {
    Profile(ControlReceipt),
    Reload(ReloadReceipt),
}

/// The recorded outcome of a mutation. A pending mutation becomes `unknown`
/// when the daemon restarts before learning its result.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlOutcome {
    Pending,
    /// The profile is enabled and was asked to connect. Check `connections` for
    /// readiness.
    SessionRequested,
    /// The profile is disabled and its connection is closed.
    Disconnected,
    /// A QoS 0 message was written to the connection.
    Sent,
    /// The broker acknowledged a QoS 1 message. This does not show that a
    /// subscriber received it or that a device acted on it.
    Acknowledged,
    /// Acknowledged, and an MQTT 5 broker reported no matching subscriber.
    AcknowledgedNoSubscribers,
    /// Nothing changed: the broker refused the message, the connection ended
    /// before it was sent, or the configuration could not be changed.
    Rejected,
    Unknown,
}

/// The durable record of one mutation, without its payload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ControlReceipt {
    /// The ID of the request that asked for the mutation.
    pub request_id: Uuid,
    pub origin: RequestOrigin,
    pub action: Operation,
    pub profile: ProfileId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<TopicName>,
    pub outcome: ControlOutcome,
    pub started_at: Timestamp,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<Timestamp>,
}

/// The daemon's own condition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    pub version: String,
    pub uptime_seconds: u64,
    /// Storage is writable, and every enabled profile, at least one, is ready.
    pub ready: bool,
    /// No profile is enabled, so there is nothing to collect.
    pub idle: bool,
    /// Enabled profiles that are connected with all of their subscriptions.
    pub profiles_ready: u64,
    pub storage: StorageStatus,
    pub queue: QueueStatus,
    pub active_gaps: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_commit: Option<Timestamp>,
    /// The receipt the request asked for by ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<Receipt>,
}
