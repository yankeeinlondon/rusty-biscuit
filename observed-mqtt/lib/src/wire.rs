//! The versioned request and reply frames, and the operation registry.
//!
//! A request is one JSON object:
//!
//! ```json
//! {
//!     "version": 2,
//!     "request_id": "2da691f2-048c-4dfe-b646-e6f2a715fc28",
//!     "origin": "cli",
//!     "op": "history",
//!     "args": { "profile": "venice", "topic": "zigbee2mqtt/kitchen", "since": "15m" }
//! }
//! ```
//!
//! [`RequestFrame::decode`] is the only way in. It refuses unknown and repeated
//! keys, explicit nulls, and out-of-range values, so a decoded request needs no
//! further syntax checks. An error names the field and the rule but never the
//! value.

use std::fmt;
use std::str::FromStr;
use std::time::Duration;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use serde::de::{self, DeserializeOwned, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use uuid::Uuid;

use crate::error::{Error, ErrorCode, ErrorDetail, Violation, WarningCode};
use crate::model::{
    ConfigBinding, ConfigIdentity, ConnectionPage, ControlReceipt, Cursor, Gap, Message,
    MessageDetail, Page, ReloadResult, Seq, SilentTopic, Stats, Status, TopicPage, WatchBatch,
};
use crate::profile::{ProfileId, Qos};
use crate::schema::{Properties, Schema};
use crate::secret::Redacted;
use crate::strict::{decode, parse, present};
use crate::time::{QueryDuration, TimeBound};
use crate::topic::{TopicFilter, TopicName, TopicPrefix};

/// The contract version in every request and reply.
pub const CONTRACT_VERSION: u32 = 2;

/// The largest frame either side accepts.
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;

/// The largest encoded reply to a paged query. A page ends early to stay
/// within it.
pub const MAX_RESULT_BYTES: usize = 512 * 1024;

/// The largest payload a publish may carry, decoded.
pub const MAX_PUBLISH_BYTES: usize = 64 * 1024;

/// An integer within inclusive bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct Bounded<const MIN: u32, const MAX: u32>(u32);

impl<const MIN: u32, const MAX: u32> Bounded<MIN, MAX> {
    const RANGE: Violation = Violation::OutOfRange { min: MIN as i64, max: MAX as i64 };

    pub fn new(value: u32) -> Result<Self, Violation> {
        if (MIN..=MAX).contains(&value) { Ok(Self(value)) } else { Err(Self::RANGE) }
    }

    #[must_use]
    pub fn get(self) -> u32 {
        self.0
    }
}

impl<const MIN: u32, const MAX: u32> FromStr for Bounded<MIN, MAX> {
    type Err = Violation;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value.parse().map_err(|_| Self::RANGE).and_then(Self::new)
    }
}

impl<'de, const MIN: u32, const MAX: u32> Deserialize<'de> for Bounded<MIN, MAX> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Integer<const MIN: u32, const MAX: u32>;

        impl<const MIN: u32, const MAX: u32> Visitor<'_> for Integer<MIN, MAX> {
            type Value = Bounded<MIN, MAX>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an integer")
            }

            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                u32::try_from(value)
                    .map_err(|_| Bounded::<MIN, MAX>::RANGE)
                    .and_then(Bounded::new)
                    .map_err(E::custom)
            }

            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                u64::try_from(value)
                    .map_err(|_| E::custom(Bounded::<MIN, MAX>::RANGE))
                    .and_then(|value| self.visit_u64(value))
            }
        }

        deserializer.deserialize_any(Integer::<MIN, MAX>)
    }
}

/// Records per page: 50 unless given.
pub type PageLimit = Bounded<1, 200>;
/// Topic levels to roll up.
pub type TopicDepth = Bounded<1, 32>;
/// Messages per watch: 5 unless given.
pub type WatchCount = Bounded<1, 100>;
/// Bytes per payload range.
pub type RangeLength = Bounded<1, { 128 * 1024 }>;

/// How long a watch waits, from `1s` to `30s`. 15 seconds unless given.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "QueryDuration", into = "QueryDuration")]
pub struct WatchTimeout(QueryDuration);

impl WatchTimeout {
    #[must_use]
    pub fn as_secs(self) -> i64 {
        self.0.as_secs()
    }
}

impl TryFrom<QueryDuration> for WatchTimeout {
    type Error = Violation;
    fn try_from(value: QueryDuration) -> Result<Self, Self::Error> {
        if value.as_secs() <= 30 {
            Ok(Self(value))
        } else {
            Err(Violation::OutOfRange { min: 1, max: 30 })
        }
    }
}

impl FromStr for WatchTimeout {
    type Err = Violation;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        value.parse::<QueryDuration>()?.try_into()
    }
}

impl From<WatchTimeout> for QueryDuration {
    fn from(value: WatchTimeout) -> Self {
        value.0
    }
}

/// Defines request arguments. An optional argument may be left out but not
/// `null`, and an unknown one is refused.
///
/// The comment on an argument is also its description in the schema that
/// callers read, after the description of its type.
macro_rules! arguments {
    ($($(#[$doc:meta])* $name:ident {
        $($(#[doc = $required_doc:literal])* $required:ident: $required_type:ty,)*
        $(; $($(#[doc = $optional_doc:literal])* $optional:ident: $optional_type:ty,)*)?
    })+) => {$(
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $($(#[doc = $required_doc])* pub $required: $required_type,)*
            $($(
                $(#[doc = $optional_doc])*
                #[serde(default, deserialize_with = "present", skip_serializing_if = "Option::is_none")]
                pub $optional: Option<$optional_type>,
            )*)?
        }

        impl Schema for $name {
            fn schema() -> Value {
                #[allow(unused_mut)]
                let mut properties = Properties::default();
                $(properties.add::<$required_type>(stringify!($required), true, &[$($required_doc),*]);)*
                $($(properties.add::<$optional_type>(stringify!($optional), false, &[$($optional_doc),*]);)*)?
                properties.finish()
            }
        }
    )+};
}

arguments! {
    StatusQuery {
        ;
        /// Also look up the receipt of the change that this request asked for.
        /// The answer holds none when no such request is on record.
        request_id: Uuid,
    }
    ConnectionsQuery {
        ;
        /// Items per page: 50 unless given.
        limit: PageLimit,
        cursor: Cursor,
    }
    TopicsQuery {
        profile: ProfileId,
        ;
        /// Every topic unless given.
        prefix: TopicPrefix,
        /// Also total the topics by this many levels below the prefix: 1 unless
        /// given.
        depth: TopicDepth,
        /// Items per page: 50 unless given.
        limit: PageLimit,
        cursor: Cursor,
    }
    LatestQuery {
        profile: ProfileId,
        filter: TopicFilter,
        ;
        /// Items per page: 50 unless given.
        limit: PageLimit,
        cursor: Cursor,
    }
    /// A literal, ASCII-case-insensitive search of topics and payload starts.
    SearchQuery {
        profile: ProfileId,
        /// Literal text to find. The case of ASCII letters is ignored.
        query: String,
        ;
        /// `latest` reads the latest message of each topic, and `history` every
        /// message in the time range. `latest` unless given.
        scope: SearchScope,
        /// The start of the time range, only with scope `history`: the last hour
        /// unless given.
        since: TimeBound,
        /// The end of the time range, itself excluded: now unless given.
        until: TimeBound,
        /// Items per page: 50 unless given.
        limit: PageLimit,
        cursor: Cursor,
    }
    /// Messages of one exact topic, newest first.
    HistoryQuery {
        profile: ProfileId,
        topic: TopicName,
        ;
        /// The start of the time range: the last hour unless given.
        since: TimeBound,
        /// The end of the time range, itself excluded: now unless given.
        until: TimeBound,
        /// Items per page: 50 unless given.
        limit: PageLimit,
        cursor: Cursor,
    }
    /// One message, with a byte range when `offset` or `length` is given.
    MessageQuery {
        profile: ProfileId,
        id: Seq,
        ;
        /// The first payload byte to return: 0 unless given.
        offset: u64,
        /// How many payload bytes to return: 131072 unless given.
        length: RangeLength,
    }
    WatchQuery {
        profile: ProfileId,
        filter: TopicFilter,
        ;
        /// Return after this many messages: 5 unless given.
        count: WatchCount,
        /// Return after this long: `15s` unless given.
        timeout: WatchTimeout,
        /// Catch up on stored messages after this one before waiting.
        after_seq: Seq,
    }
    StatsQuery {
        profile: ProfileId,
        filter: TopicFilter,
        ;
        /// The start of the time range: the last hour unless given.
        since: TimeBound,
        /// The end of the time range, itself excluded: now unless given.
        until: TimeBound,
        cursor: Cursor,
    }
    SilentQuery {
        profile: ProfileId,
        filter: TopicFilter,
        /// Topics with a live message since then are left out.
        since: TimeBound,
        ;
        /// The end of the time range, itself excluded: now unless given.
        until: TimeBound,
        /// Items per page: 50 unless given.
        limit: PageLimit,
        cursor: Cursor,
    }
    GapsQuery {
        profile: ProfileId,
        ;
        /// The start of the time range: the last day unless given.
        since: TimeBound,
        /// The end of the time range, itself excluded: now unless given.
        until: TimeBound,
        /// Items per page: 50 unless given.
        limit: PageLimit,
        cursor: Cursor,
    }
    /// One page of an export. Clients assemble the file.
    ExportQuery {
        profile: ProfileId,
        topic: TopicName,
        ;
        /// The start of the time range: the last hour unless given.
        since: TimeBound,
        /// The end of the time range, itself excluded: now unless given.
        until: TimeBound,
        /// Items per page: 50 unless given.
        limit: PageLimit,
        cursor: Cursor,
    }
    /// Which configuration the service was started with.
    ConfigIdentityQuery {}
    /// Have the service read its own configuration again.
    ReloadQuery {}
    SessionRequest {
        profile: ProfileId,
    }
    /// Exactly one of `payload` and `payload_b64` is required.
    PublishRequest {
        profile: ProfileId,
        topic: TopicName,
        ;
        /// The payload as text, at most 65536 bytes.
        payload: Redacted,
        /// The payload as base64, at most 65536 bytes once decoded.
        payload_b64: Redacted,
        /// 0 unless given: sent once, with no answer from the broker. With 1
        /// the broker acknowledges it. 2 is not allowed.
        qos: Qos,
        /// Have the broker keep the message for later subscribers: false unless
        /// given.
        retain: bool,
        /// Required for a retained publish; must equal `topic`.
        confirm_topic: TopicName,
    }
    ClearRetainedRequest {
        profile: ProfileId,
        topic: TopicName,
        /// Must equal `topic`.
        confirm_topic: TopicName,
    }
}

/// Which records a search reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SearchScope {
    #[default]
    Latest,
    History,
}

impl PublishRequest {
    /// The payload bytes to send.
    ///
    /// ## Errors
    ///
    /// The field and rule when no payload, both payloads, invalid base64, or
    /// more than [`MAX_PUBLISH_BYTES`] were given.
    pub fn payload_bytes(&self) -> Result<Vec<u8>, (&'static str, Violation)> {
        let (field, bytes) = match (&self.payload, &self.payload_b64) {
            (Some(text), None) => ("payload", text.expose().as_bytes().to_vec()),
            (None, Some(encoded)) => {
                let decoded = STANDARD.decode(encoded.expose());
                ("payload_b64", decoded.map_err(|_| ("payload_b64", Violation::Base64))?)
            }
            _ => return Err(("payload", Violation::PayloadChoice)),
        };
        if bytes.len() > MAX_PUBLISH_BYTES {
            return Err((field, Violation::OutOfRange { min: 0, max: MAX_PUBLISH_BYTES as i64 }));
        }
        Ok(bytes)
    }
}

/// Rules that involve more than one argument.
trait CrossCheck {
    fn cross_check(&self) -> Result<(), (&'static str, Violation)> {
        Ok(())
    }
}

macro_rules! no_cross_check {
    ($($name:ident),+) => { $(impl CrossCheck for $name {})+ };
}
no_cross_check!(
    StatusQuery, ConnectionsQuery, TopicsQuery, LatestQuery, HistoryQuery, MessageQuery, WatchQuery,
    StatsQuery, SilentQuery, GapsQuery, ExportQuery, ConfigIdentityQuery, ReloadQuery, SessionRequest
);

impl CrossCheck for SearchQuery {
    fn cross_check(&self) -> Result<(), (&'static str, Violation)> {
        if self.query.is_empty() {
            return Err(("query", Violation::Empty));
        }
        if self.scope.unwrap_or_default() == SearchScope::Latest {
            if self.since.is_some() {
                return Err(("since", Violation::NeedsHistoryScope));
            }
            if self.until.is_some() {
                return Err(("until", Violation::NeedsHistoryScope));
            }
        }
        Ok(())
    }
}

impl CrossCheck for PublishRequest {
    fn cross_check(&self) -> Result<(), (&'static str, Violation)> {
        let payload = self.payload_bytes()?;
        if self.retain == Some(true) {
            if payload.is_empty() {
                return Err(("payload", Violation::RetainedEmpty));
            }
            if self.confirm_topic.as_ref() != Some(&self.topic) {
                return Err(("confirm_topic", Violation::TopicConfirmation));
            }
        } else if self.confirm_topic.as_ref().is_some_and(|confirmed| *confirmed != self.topic) {
            return Err(("confirm_topic", Violation::TopicConfirmation));
        }
        Ok(())
    }
}

impl CrossCheck for ClearRetainedRequest {
    fn cross_check(&self) -> Result<(), (&'static str, Violation)> {
        if self.confirm_topic == self.topic {
            Ok(())
        } else {
            Err(("confirm_topic", Violation::TopicConfirmation))
        }
    }
}

/// Ties a request's arguments to the result a caller gets back.
pub trait Call: Serialize + DeserializeOwned {
    type Output: Serialize + DeserializeOwned;
}

/// Whether an operation only reads or can change something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OperationClass {
    Query,
    /// Recorded under the ID of its request before anything changes.
    Mutation,
}

macro_rules! operations {
    ($($(#[$doc:meta])* $variant:ident($arguments:ty) => $output:ty, $wire:literal, $class:ident, cli: $cli:expr, mcp: $mcp:expr;)+) => {
        /// Every operation of the contract. Names are frozen.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum Operation {
            $($(#[$doc])* #[serde(rename = $wire)] $variant,)+
        }

        impl Operation {
            pub const ALL: &'static [Operation] = &[$(Operation::$variant),+];

            /// The name in a request frame's `op`.
            #[must_use]
            pub const fn wire_name(self) -> &'static str {
                match self { $(Operation::$variant => $wire),+ }
            }

            /// The command of `mqtt`, if it has one.
            #[must_use]
            pub const fn cli_name(self) -> Option<&'static str> {
                match self { $(Operation::$variant => $cli),+ }
            }

            /// The tool of `mqtt-mcp`. `None` for what an AI agent must not
            /// reach.
            #[must_use]
            pub const fn mcp_name(self) -> Option<&'static str> {
                match self { $(Operation::$variant => $mcp),+ }
            }

            #[must_use]
            pub const fn class(self) -> OperationClass {
                match self { $(Operation::$variant => OperationClass::$class),+ }
            }

            #[must_use]
            pub const fn is_mutation(self) -> bool {
                matches!(self.class(), OperationClass::Mutation)
            }

            /// The JSON Schema of the operation's arguments. It accepts
            /// everything [`Request::from_arguments`] does, and a little more.
            #[must_use]
            pub fn argument_schema(self) -> Value {
                match self { $(Operation::$variant => <$arguments>::schema()),+ }
            }
        }

        /// A request with its typed arguments.
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub enum Request {
            $($(#[$doc])* $variant($arguments),)+
        }

        impl Request {
            #[must_use]
            pub fn operation(&self) -> Operation {
                match self { $(Request::$variant(_) => Operation::$variant),+ }
            }

            fn decode(operation: Operation, args: Value) -> Result<Self, (Option<String>, Violation)> {
                match operation {
                    $(Operation::$variant => decode(args, "args").map(Request::$variant),)+
                }
            }

            /// Check the rules that involve more than one argument. Decoding
            /// does this already; call it on a request built in code.
            pub fn validate(&self) -> Result<(), Error> {
                match self { $(Request::$variant(arguments) => arguments.cross_check(),)+ }
                    .map_err(|(field, violation)| {
                        Error::request(Some(&format!("args.{field}")), violation)
                    })
            }
        }

        impl Serialize for Request {
            /// Writes the arguments alone; the frame writes `op`.
            fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                match self { $(Request::$variant(arguments) => arguments.serialize(serializer),)+ }
            }
        }
    };
}

operations! {
    Status(StatusQuery) => Status, "status", Query, cli: Some("status"), mcp: Some("mqtt_status");
    Connections(ConnectionsQuery) => ConnectionPage, "connections", Query, cli: Some("connections"), mcp: Some("mqtt_connections");
    Topics(TopicsQuery) => TopicPage, "topics", Query, cli: Some("topics"), mcp: Some("mqtt_topics");
    Latest(LatestQuery) => Page<Message>, "latest", Query, cli: Some("latest"), mcp: Some("mqtt_latest");
    Search(SearchQuery) => Page<Message>, "search", Query, cli: Some("search"), mcp: Some("mqtt_search");
    History(HistoryQuery) => Page<Message>, "history", Query, cli: Some("history"), mcp: Some("mqtt_history");
    Message(MessageQuery) => MessageDetail, "message", Query, cli: Some("message"), mcp: Some("mqtt_message");
    Watch(WatchQuery) => WatchBatch, "watch", Query, cli: Some("watch"), mcp: Some("mqtt_watch");
    Stats(StatsQuery) => Stats, "stats", Query, cli: Some("stats"), mcp: Some("mqtt_stats");
    Silent(SilentQuery) => Page<SilentTopic>, "silent", Query, cli: Some("silent"), mcp: Some("mqtt_silent");
    Gaps(GapsQuery) => Page<Gap>, "gaps", Query, cli: Some("gaps"), mcp: Some("mqtt_gaps");
    Export(ExportQuery) => Page<Message>, "export", Query, cli: Some("export"), mcp: Some("mqtt_export");
    /// Which configuration the service runs with, for a caller that is about to
    /// have it reloaded.
    ConfigIdentity(ConfigIdentityQuery) => ConfigIdentity, "config_identity", Query, cli: None, mcp: None;
    /// `mqttd reload` sends it.
    Reload(ReloadQuery) => ReloadResult, "reload", Mutation, cli: None, mcp: None;
    Connect(SessionRequest) => ControlReceipt, "connect", Mutation, cli: Some("connect"), mcp: Some("mqtt_connect");
    Disconnect(SessionRequest) => ControlReceipt, "disconnect", Mutation, cli: Some("disconnect"), mcp: Some("mqtt_disconnect");
    Publish(PublishRequest) => ControlReceipt, "publish", Mutation, cli: Some("publish"), mcp: Some("mqtt_publish");
    ClearRetained(ClearRetainedRequest) => ControlReceipt, "clear_retained", Mutation, cli: Some("clear-retained"), mcp: Some("mqtt_clear_retained");
}

/// `SessionRequest` is left out, because it belongs to two operations.
macro_rules! observations {
    ($($arguments:ty => $variant:ident),+ $(,)?) => {
        $(impl From<$arguments> for Request {
            fn from(arguments: $arguments) -> Self {
                Request::$variant(arguments)
            }
        })+
    };
}
observations! {
    StatusQuery => Status,
    ConnectionsQuery => Connections,
    TopicsQuery => Topics,
    LatestQuery => Latest,
    SearchQuery => Search,
    HistoryQuery => History,
    MessageQuery => Message,
    WatchQuery => Watch,
    StatsQuery => Stats,
    SilentQuery => Silent,
    GapsQuery => Gaps,
    ExportQuery => Export,
    ConfigIdentityQuery => ConfigIdentity,
    ReloadQuery => Reload,
}

macro_rules! calls {
    ($($arguments:ty => $output:ty),+ $(,)?) => {
        $(impl Call for $arguments { type Output = $output; })+
    };
}
calls! {
    StatusQuery => Status,
    ConnectionsQuery => ConnectionPage,
    TopicsQuery => TopicPage,
    LatestQuery => Page<Message>,
    SearchQuery => Page<Message>,
    HistoryQuery => Page<Message>,
    MessageQuery => MessageDetail,
    WatchQuery => WatchBatch,
    StatsQuery => Stats,
    SilentQuery => Page<SilentTopic>,
    GapsQuery => Page<Gap>,
    ExportQuery => Page<Message>,
    ConfigIdentityQuery => ConfigIdentity,
    ReloadQuery => ReloadResult,
    SessionRequest => ControlReceipt,
    PublishRequest => ControlReceipt,
    ClearRetainedRequest => ControlReceipt,
}

impl Request {
    /// Decode and validate the arguments of one operation: a JSON object whose
    /// keys the caller has already found to be unique.
    ///
    /// ## Errors
    ///
    /// Names the argument as `args.limit` and the rule it broke, and never
    /// repeats its value.
    pub fn from_arguments(operation: Operation, args: Value) -> Result<Self, Error> {
        let request = Self::decode(operation, args).map_err(refuse)?;
        request.validate()?;
        Ok(request)
    }

    /// How long the daemon works on this request before it gives up.
    #[must_use]
    pub fn time_limit(&self) -> Duration {
        match self {
            Request::Watch(query) => query.wait() + Duration::from_secs(5),
            // Room to wait for another editor of the configuration, and for
            // sessions to finish what they accepted before they end.
            Request::Reload(_) | Request::Connect(_) | Request::Disconnect(_) => Duration::from_secs(40),
            // Room for the archive to record the request and its outcome, and
            // for the broker to answer in between.
            _ if self.operation().is_mutation() => Duration::from_secs(15),
            _ => Duration::from_secs(10),
        }
    }
}

impl WatchQuery {
    /// How long to wait for messages.
    #[must_use]
    pub fn wait(&self) -> Duration {
        Duration::from_secs(self.timeout.map_or(15, |timeout| timeout.as_secs().unsigned_abs()))
    }
}

/// Which program a request says it comes from. It is recorded with a change and
/// decides nothing: any local program can claim any of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RequestOrigin {
    Cli,
    Mcp,
    Library,
}

/// One request as it travels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestFrame {
    pub request_id: Uuid,
    pub origin: RequestOrigin,
    pub request: Request,
    /// The configuration that a reload is meant for. Required for a reload, and
    /// refused with anything else.
    pub expected_config: Option<ConfigBinding>,
}

/// A refused frame. `request_id` is present when it could be read, so the
/// refusal can still be matched to its request.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{error}")]
pub struct FrameError {
    pub request_id: Option<Uuid>,
    pub error: Error,
}

#[derive(Serialize)]
struct FrameOut<'a> {
    version: u32,
    request_id: Uuid,
    origin: RequestOrigin,
    op: Operation,
    args: &'a Request,
    #[serde(skip_serializing_if = "Option::is_none")]
    expected_config: Option<&'a ConfigBinding>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FrameIn {
    #[serde(rename = "version")]
    _version: Value,
    request_id: Uuid,
    origin: RequestOrigin,
    op: Operation,
    args: Value,
    #[serde(default, deserialize_with = "present")]
    expected_config: Option<ConfigBinding>,
}

impl RequestFrame {
    /// A frame with a fresh ID, from a program that embeds this library.
    #[must_use]
    pub fn new(request: Request) -> Self {
        let origin = RequestOrigin::Library;
        Self { request_id: Uuid::new_v4(), origin, request, expected_config: None }
    }

    /// A request to reload the configuration that `expected` stands for.
    #[must_use]
    pub fn reload(expected: ConfigBinding) -> Self {
        Self { expected_config: Some(expected), ..Self::new(ReloadQuery {}.into()) }
    }

    #[must_use]
    pub fn from_origin(self, origin: RequestOrigin) -> Self {
        Self { origin, ..self }
    }

    /// Check the rules that involve more than one field. Decoding does this
    /// already; call it on a frame built in code.
    pub fn validate(&self) -> Result<(), Error> {
        let field = Some("expected_config");
        match (&self.request, &self.expected_config) {
            (Request::Reload(_), None) => Err(Error::request(field, Violation::MissingField)),
            (Request::Reload(_), Some(_)) | (_, None) => self.request.validate(),
            (_, Some(_)) => {
                let with = format!("op {}", self.request.operation().wire_name());
                Err(Error::request(field, Violation::Conflict { with }))
            }
        }
    }

    /// The JSON body of this frame.
    ///
    /// ## Errors
    ///
    /// `mqtt.limit.exceeded` when the body is over [`MAX_FRAME_BYTES`].
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        encode(&FrameOut {
            version: CONTRACT_VERSION,
            request_id: self.request_id,
            origin: self.origin,
            op: self.request.operation(),
            args: &self.request,
            expected_config: self.expected_config.as_ref(),
        })
    }

    /// Decode and validate a request body.
    ///
    /// The version is checked before the rest of the frame, so the fields of
    /// another version are reported as `mqtt.daemon.incompatible`.
    pub fn decode(bytes: &[u8]) -> Result<Self, FrameError> {
        let value = parse_body(bytes).map_err(|error| FrameError { request_id: None, error })?;
        let request_id = value.get("request_id").and_then(Value::as_str);
        let request_id = request_id.and_then(|id| id.parse().ok());
        Self::from_value(value).map_err(|error| FrameError { request_id, error })
    }

    fn from_value(value: Value) -> Result<Self, Error> {
        check_version(&value)?;
        let frame: FrameIn = decode(value, "").map_err(refuse)?;
        let request = Request::from_arguments(frame.op, frame.args)?;
        let frame = Self {
            request_id: frame.request_id,
            origin: frame.origin,
            request,
            expected_config: frame.expected_config,
        };
        frame.validate()?;
        Ok(frame)
    }
}

fn refuse((field, violation): (Option<String>, Violation)) -> Error {
    Error::request(field.as_deref(), violation)
}

fn encode(body: &impl Serialize) -> Result<Vec<u8>, Error> {
    let bytes = serde_json::to_vec(body).map_err(|_| Error::request(None, Violation::Syntax))?;
    check_size(bytes.len())?;
    Ok(bytes)
}

fn check_size(length: usize) -> Result<(), Error> {
    if length > MAX_FRAME_BYTES {
        let max = MAX_FRAME_BYTES as i64;
        return Err(Error::request(None, Violation::OutOfRange { min: 1, max }));
    }
    Ok(())
}

fn parse_body(bytes: &[u8]) -> Result<Value, Error> {
    check_size(bytes.len())?;
    let value = parse(bytes).map_err(refuse)?;
    if value.is_object() { Ok(value) } else { Err(Error::request(None, Violation::WrongType)) }
}

fn check_version(value: &Value) -> Result<(), Error> {
    let version = value.get("version");
    let version = version.ok_or_else(|| Error::request(Some("version"), Violation::MissingField))?;
    if version.as_u64().is_none() {
        return Err(Error::request(Some("version"), Violation::WrongType));
    }
    if version.as_u64() != Some(u64::from(CONTRACT_VERSION)) {
        let message = format!("version: {}", Violation::UnsupportedVersion);
        return Err(Error::new(ErrorCode::DaemonIncompatible, message)
            .with_detail(ErrorDetail::Version { supported: CONTRACT_VERSION }));
    }
    Ok(())
}

/// A result and the notices that qualify it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer<T> {
    pub data: T,
    pub warnings: Vec<WarningCode>,
}

/// The reply to one request: the CLI's data output, the IPC reply body, and
/// the MCP structured result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope<T> {
    pub request_id: Uuid,
    pub outcome: Result<T, Error>,
    /// Notices about a successful result.
    pub warnings: Vec<WarningCode>,
}

#[derive(Serialize)]
struct EnvelopeOut<'a, T> {
    version: u32,
    request_id: Uuid,
    ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<&'a T>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<&'a Error>,
    #[serde(skip_serializing_if = "<[_]>::is_empty")]
    warnings: &'a [WarningCode],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EnvelopeIn {
    #[serde(rename = "version")]
    _version: Value,
    request_id: Uuid,
    ok: bool,
    #[serde(default, deserialize_with = "present")]
    data: Option<Value>,
    #[serde(default, deserialize_with = "present")]
    error: Option<Value>,
    #[serde(default)]
    warnings: Vec<WarningCode>,
}

impl<T: Serialize> Serialize for Envelope<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        EnvelopeOut {
            version: CONTRACT_VERSION,
            request_id: self.request_id,
            ok: self.outcome.is_ok(),
            data: self.outcome.as_ref().ok(),
            error: self.outcome.as_ref().err(),
            warnings: &self.warnings,
        }
        .serialize(serializer)
    }
}

impl<T: Serialize> Envelope<T> {
    /// The JSON body of this reply.
    ///
    /// ## Errors
    ///
    /// `mqtt.limit.exceeded` when the body is over [`MAX_FRAME_BYTES`].
    pub fn encode(&self) -> Result<Vec<u8>, Error> {
        encode(self)
    }
}

impl<T: DeserializeOwned> Envelope<T> {
    /// Decode a reply body. `ok` must agree with whether `data` or `error` is
    /// present.
    pub fn decode(bytes: &[u8]) -> Result<Self, Error> {
        let value = parse_body(bytes)?;
        check_version(&value)?;
        let envelope: EnvelopeIn = decode(value, "").map_err(refuse)?;
        let outcome = match (envelope.ok, envelope.data, envelope.error) {
            (true, Some(data), None) => Ok(decode(data, "data").map_err(refuse)?),
            (false, None, Some(error)) => Err(decode(error, "error").map_err(refuse)?),
            _ => {
                let with = "data and error".to_string();
                return Err(Error::request(Some("ok"), Violation::Conflict { with }));
            }
        };
        Ok(Self { request_id: envelope.request_id, outcome, warnings: envelope.warnings })
    }
}
