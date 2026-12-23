//! The wire record deliberately excludes display excerpts and cache identity.

use std::num::NonZeroUsize;

use chrono::{DateTime, SecondsFormat, TimeDelta, Utc};
use serde::ser::{Error as _, SerializeMap};
use serde::{Serialize, Serializer};
use serde_json::Value;

use std::sync::Arc;

use super::Classification;
use super::template::PresentationPlan;

/// Seriousness is independent of whether policy stops the run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EventSeverity {
    /// A failed operation.
    Error,
    /// A tolerated problem, including one promoted to a policy stop.
    Warn,
    /// Information for the author.
    Info,
    /// Additional diagnostic information.
    Debug,
}

/// Who can address the problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EventOrigin {
    /// The document's author.
    Author,
    /// The caller supplying input.
    Caller,
    /// The model or service provider.
    Provider,
    /// The execution environment.
    Environment,
    /// The tool's implementation.
    Internal,
}

/// How the problem can resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EventDisposition {
    /// A retry may succeed without changes.
    Transient,
    /// A retry must wait for a limit to reset.
    Throttled,
    /// The responsible party can correct the input.
    Correctable,
    /// Further input is required.
    NeedsInput,
    /// The run cannot recover.
    Unrecoverable,
}

/// The tool reporting an occurrence. A document's selected registered host
/// does not change it: `md` examining a Claudine document still reports `md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EventApp {
    /// The `md` CLI and the Darkmatter library's default.
    #[default]
    Md,
    /// The Claudine CLI and library.
    Claudine,
    /// The Darkmatter language server.
    Dmls,
}

impl EventApp {
    /// The serialized tool name.
    pub fn as_str(self) -> &'static str {
        match self { Self::Md => "md", Self::Claudine => "claudine", Self::Dmls => "dmls" }
    }
}

/// Proven authored position. Line and column count from one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventLocation {
    /// File spelling attributed to the occurrence.
    pub file: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[allow(missing_docs)]
    pub line: Option<NonZeroUsize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[allow(missing_docs)]
    pub column: Option<NonZeroUsize>,
    /// Heading containing the position, when known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
}

/// An iteration retains the original numeric index or mapping key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum EventTrailLabel {
    /// Original zero-based collection index.
    Index(usize),
    /// Original mapping key or host label.
    Name(String),
}

/// One outer-to-inner step reaching an occurrence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "frame", rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum EventTrailFrame {
    Included {
        #[serde(skip_serializing_if = "Option::is_none")]
        file: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        line: Option<NonZeroUsize>,
    },
    Iteration { collection: String, label: EventTrailLabel },
    Task {
        label: String,
        property: String,
        #[serde(flatten, skip_serializing_if = "Option::is_none")]
        location: Option<EventLocation>,
    },
    Group {
        label: String,
        property: String,
        #[serde(flatten, skip_serializing_if = "Option::is_none")]
        location: Option<EventLocation>,
    },
    Sequence {
        label: String,
        property: String,
        #[serde(flatten, skip_serializing_if = "Option::is_none")]
        location: Option<EventLocation>,
    },
}

/// A second place that helps explain the event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EventRelated {
    /// The related authored location.
    #[serde(flatten)]
    pub location: EventLocation,
    /// Why the location matters.
    pub note: String,
}

/// Facts captured at observation, before any message template is selected.
#[derive(Debug, Clone, PartialEq)]
pub struct EventFacts {
    #[allow(missing_docs)]
    pub classification: Classification,
    /// Severity known by the producer, including when a template fails.
    pub producer_severity: EventSeverity,
    /// The tool reporting the occurrence; a host projects it before delivery.
    pub app: EventApp,
    /// A producer's explicit override of a template's default.
    pub severity_override: Option<EventSeverity>,
    #[allow(missing_docs)]
    pub at: DateTime<Utc>,
    #[allow(missing_docs)]
    pub origin: Option<EventOrigin>,
    #[allow(missing_docs)]
    pub disposition: Option<EventDisposition>,
    #[allow(missing_docs)]
    pub retry_at: Option<DateTime<Utc>>,
    #[allow(missing_docs)]
    pub location: Option<EventLocation>,
    #[allow(missing_docs)]
    pub trail: Vec<EventTrailFrame>,
    #[allow(missing_docs)]
    pub related: Vec<EventRelated>,
    detail: Value,
}

/// A malformed fact payload cannot become a finished event.
#[derive(Debug, thiserror::Error)]
pub enum EventFactsError {
    /// Producer detail could not be converted to data.
    #[error("could not serialize event detail: {0}")]
    Detail(#[from] serde_json::Error),
    /// Every template's detail schema describes an object.
    #[error("event detail must be an object")]
    DetailNotObject,
    /// Action metadata is present as a pair; warnings and errors require it.
    #[error("event origin and disposition must both be supplied for actionable events")]
    MissingAction,
    /// A title is plain, nonempty single-line text.
    #[error("event title must be nonempty single-line text without control characters")]
    InvalidTitle,
}

impl EventFacts {
    /// Capture typed producer detail once; template-specific validation follows
    /// when the embedded catalog prepares the occurrence.
    pub fn new<T: Serialize>(
        classification: Classification,
        detail: T,
        producer_severity: EventSeverity,
        at: DateTime<Utc>,
    ) -> Result<Self, EventFactsError> {
        let detail = serde_json::to_value(detail)?;
        if !detail.is_object() {
            return Err(EventFactsError::DetailNotObject);
        }
        Ok(Self {
            classification, producer_severity, app: EventApp::Md, severity_override: None, at,
            origin: None, disposition: None, retry_at: None, location: None,
            trail: Vec::new(), related: Vec::new(), detail,
        })
    }

    #[allow(missing_docs)]
    pub fn detail(&self) -> &Value { &self.detail }

    pub(crate) fn extend_detail(&mut self, fields: serde_json::Map<String, Value>) {
        self.detail.as_object_mut().expect("event detail was admitted as an object").extend(fields);
    }

    pub(crate) fn record_property(&mut self, property: &str) {
        self.detail.as_object_mut().expect("event detail was admitted as an object")
            .insert("property".into(), property.into());
    }

    fn severity(&self, template: Option<EventSeverity>) -> EventSeverity {
        self.severity_override.or(template).unwrap_or(self.producer_severity)
    }

    fn validate_action(&self, severity: EventSeverity) -> Result<(), EventFactsError> {
        if self.origin.is_some() != self.disposition.is_some()
            || (matches!(severity, EventSeverity::Error | EventSeverity::Warn) && self.origin.is_none())
        {
            return Err(EventFactsError::MissingAction);
        }
        Ok(())
    }

    fn serialize_fields<M: SerializeMap>(&self, map: &mut M, severity: EventSeverity) -> Result<(), M::Error> {
        self.validate_action(severity).map_err(M::Error::custom)?;
        map.serialize_entry("code", &self.classification)?;
        map.serialize_entry("type", self.classification.type_segment())?;
        map.serialize_entry("subtype", self.classification.subtype())?;
        if let Some(kind) = self.classification.kind() { map.serialize_entry("kind", kind)?; }
        map.serialize_entry("severity", &severity)?;
        map.serialize_entry("app", &self.app)?;
        map.serialize_entry("at", &utc_text(self.at))?;
        if let Some(origin) = self.origin { map.serialize_entry("origin", &origin)?; }
        if let Some(disposition) = self.disposition { map.serialize_entry("disposition", &disposition)?; }
        if let Some(retry_at) = self.retry_at { map.serialize_entry("retry_at", &utc_text(retry_at))?; }
        if let Some(location) = &self.location { map.serialize_entry("location", location)?; }
        map.serialize_entry("trail", &self.trail)?;
        map.serialize_entry("related", &self.related)?;
        map.serialize_entry("detail", &self.detail)?;
        Ok(())
    }
}

impl Serialize for EventFacts {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        self.serialize_fields(&mut map, self.severity(None))?;
        map.end()
    }
}

/// Finished immutable message with an optional immediate classified cause.
#[derive(Debug, Clone, PartialEq)]
pub struct UserEvent {
    facts: EventFacts,
    severity: EventSeverity,
    title: String,
    message: String,
    plan: RetainedPlan,
    /// A cause cannot itself contain another cause.
    pub cause: Option<UserEventCause>,
}

/// A finished immediate cause, with its own classification and template text.
#[derive(Debug, Clone, PartialEq)]
pub struct UserEventCause {
    facts: EventFacts,
    severity: EventSeverity,
    title: String,
    message: String,
    plan: RetainedPlan,
}

/// The human presentation program a template prepared beside the message.
/// Display only: never serialized, and neutral in equality, so two records
/// with the same facts and text compare equal whichever view prepared them.
#[derive(Debug, Clone, Default)]
struct RetainedPlan(Option<Arc<PresentationPlan>>);

impl PartialEq for RetainedPlan {
    fn eq(&self, _: &Self) -> bool { true }
}

impl UserEvent {
    /// Finish once with the selected template's default severity. Pass `None`
    /// when template preparation failed so producer severity remains intact.
    pub fn new(
        facts: EventFacts,
        template_severity: Option<EventSeverity>,
        title: impl Into<String>,
        message: impl Into<String>,
    ) -> Result<Self, EventFactsError> {
        let severity = facts.severity(template_severity);
        facts.validate_action(severity)?;
        let title = title.into();
        if title.trim().is_empty() || title.chars().any(|ch| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}')) {
            return Err(EventFactsError::InvalidTitle);
        }
        Ok(Self { facts, severity, title, message: message.into(), plan: RetainedPlan::default(), cause: None })
    }

    /// This event with the presentation program its template prepared.
    #[must_use]
    pub(crate) fn with_plan(mut self, plan: PresentationPlan) -> Self {
        self.plan = RetainedPlan(Some(Arc::new(plan)));
        self
    }

    /// The template's presentation program; `None` for a fallback record whose
    /// message could not be prepared.
    pub fn plan(&self) -> Option<&Arc<PresentationPlan>> { self.plan.0.as_ref() }

    #[allow(missing_docs)]
    pub fn facts(&self) -> &EventFacts { &self.facts }
    #[allow(missing_docs)]
    pub fn severity(&self) -> EventSeverity { self.severity }
    #[allow(missing_docs)]
    pub fn title(&self) -> &str { &self.title }
    #[allow(missing_docs)]
    pub fn message(&self) -> &str { &self.message }
}

impl From<UserEvent> for UserEventCause {
    fn from(event: UserEvent) -> Self {
        Self { facts: event.facts, severity: event.severity, title: event.title, message: event.message, plan: event.plan }
    }
}

impl UserEventCause {
    #[allow(missing_docs)]
    pub fn facts(&self) -> &EventFacts { &self.facts }
    /// The cause template's presentation program, as on [`UserEvent::plan`].
    pub fn plan(&self) -> Option<&Arc<PresentationPlan>> { self.plan.0.as_ref() }
}

impl Serialize for UserEvent {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        self.facts.serialize_fields(&mut map, self.severity)?;
        map.serialize_entry("title", &self.title)?;
        map.serialize_entry("message", &self.message)?;
        if let Some(cause) = &self.cause { map.serialize_entry("cause", cause)?; }
        map.end()
    }
}

impl Serialize for UserEventCause {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut map = serializer.serialize_map(None)?;
        self.facts.serialize_fields(&mut map, self.severity)?;
        map.serialize_entry("title", &self.title)?;
        map.serialize_entry("message", &self.message)?;
        map.end()
    }
}

pub(super) fn utc_text(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::AutoSi, true)
}

/// Honor the later usable provider bound, calculated against the observation
/// time. Malformed resets and negative or overflowing delays are ignored.
pub fn calculate_retry_at(at: DateTime<Utc>, reset: Option<&str>, delay_ms: Option<i64>) -> Option<DateTime<Utc>> {
    let absolute = reset.and_then(|text| DateTime::parse_from_rfc3339(text).ok()).map(|time| time.with_timezone(&Utc));
    let delayed = delay_ms.filter(|delay| *delay >= 0)
        .and_then(TimeDelta::try_milliseconds).and_then(|delay| at.checked_add_signed(delay));
    match (absolute, delayed) {
        (Some(absolute), Some(delayed)) => Some(absolute.max(delayed)),
        (Some(bound), None) | (None, Some(bound)) => Some(bound),
        (None, None) => None,
    }
}
