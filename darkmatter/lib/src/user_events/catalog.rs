//! The compiled message catalog and memoized preparation of one occurrence.

use std::fmt;
use std::sync::{Arc, OnceLock};

use super::embedded_templates::EMBEDDED_TEMPLATES;
use super::template::{PreparedTemplate, TemplateError, declared_severity, example_cause_code};
use super::{Classification, ClassificationPrefix, EventFacts, EventFactsError, UserEvent, UserEventCause};

/// Producers migrated so far. The complete registry also contains planned codes.
pub const ACTIVE_CLASSIFICATIONS: &[&str] = &[
    "agent/plan-capped",
    "agent/plan-capped/weekly",
    "condition/undefined-untyped",
    "internal/bug",
    "interpolate/not-allowed",
    "interpolate/undefined-untyped",
];

/// A located refusal produced while preparing or verifying the catalog.
#[derive(Debug, Clone)]
pub struct CatalogProblem {
    #[allow(missing_docs)]
    pub path: String,
    #[allow(missing_docs)]
    pub classification: Classification,
    #[allow(missing_docs)]
    pub message: String,
}

/// No partially prepared catalog is published after a refusal.
#[derive(Debug, Clone)]
pub struct CatalogError {
    #[allow(missing_docs)]
    pub problems: Vec<CatalogProblem>,
}

impl fmt::Display for CatalogError {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (index, problem) in self.problems.iter().enumerate() {
            if index > 0 { writeln!(output)?; }
            write!(output, "{}: {}: {}", problem.path, problem.classification, problem.message)?;
        }
        Ok(())
    }
}
impl std::error::Error for CatalogError {}

fn problem(prefix: &str, message: impl Into<String>) -> CatalogProblem {
    CatalogProblem {
        path: format!("user-events/{prefix}/event.md"),
        classification: "schema/malformed".parse().expect("registered schema failure"),
        message: message.into(),
    }
}

fn template_problem(prefix: &str, error: TemplateError) -> CatalogProblem {
    CatalogProblem {
        path: format!("user-events/{prefix}/event.md:{}", error.path),
        classification: error.classification,
        message: error.message,
    }
}

/// Passive preparation uses the same declarations as runtime message evaluation.
pub struct PreparedCatalog {
    templates: Vec<PreparedTemplate>,
}

impl PreparedCatalog {
    /// Admit a complete inventory, including each example's deepest-template selection.
    pub fn parse<'a>(sources: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Self, CatalogError> {
        let mut templates = Vec::new();
        let mut prefixes = std::collections::BTreeSet::new();
        let mut problems = Vec::new();
        let mut headers = Vec::new();
        for (prefix, source) in sources {
            if prefix.parse::<ClassificationPrefix>().is_err() {
                problems.push(problem(prefix, "template path is not a registered classification prefix"));
                continue;
            }
            if !prefixes.insert(prefix.to_owned()) {
                problems.push(problem(prefix, "duplicate template prefix"));
                continue;
            }
            match declared_severity(source) {
                Ok(severity) => headers.push((prefix, source, severity)),
                Err(error) => problems.push(template_problem(prefix, error)),
            }
        }
        if !problems.is_empty() { return Err(CatalogError { problems }); }
        for (prefix, source, _) in &headers {
            let cause_code = match example_cause_code(source) {
                Ok(code) => code,
                Err(error) => { problems.push(template_problem(prefix, error)); continue; }
            };
            let cause_severity = if let Some(code) = cause_code {
                let selected = headers.iter().filter(|(prefix, _, _)| {
                    code.as_str() == *prefix || code.as_str().strip_prefix(*prefix).is_some_and(|suffix| suffix.starts_with('/'))
                }).max_by_key(|(prefix, _, _)| prefix.len());
                match selected {
                    Some((_, _, severity)) => Some(*severity),
                    None => {
                        problems.push(template_problem(prefix, TemplateError::schema("example.cause.code", "cause classification has no template")));
                        continue;
                    }
                }
            } else { None };
            match PreparedTemplate::parse_with_cause_severity(prefix, source, cause_severity) {
                Ok(template) => templates.push(template),
                Err(error) => problems.push(template_problem(prefix, error)),
            }
        }
        templates.sort_unstable_by(|a, b| a.prefix().cmp(b.prefix()));
        if !problems.is_empty() { return Err(CatalogError { problems }); }
        let catalog = Self { templates };
        for template in &catalog.templates {
            let prefix = template.prefix();
            let code = template.example()["code"].as_str().expect("prepared example code");
            let code: Classification = code.parse().expect("prepared example classification");
            if catalog.select(code).is_none_or(|selected| selected.prefix() != prefix) {
                problems.push(problem(prefix, "example.code must select this precise template, rather than a deeper template"));
            }
            if let Some(cause) = template.example().get("cause") {
                let cause_code: Classification = cause["code"].as_str().expect("normalized cause code").parse().expect("normalized cause classification");
                let cause_template = catalog.select(cause_code).expect("admitted cause template");
                if let Err(mut error) = cause_template.validate_facts(cause) {
                    error.path = format!("example.cause.{}", error.path);
                    problems.push(template_problem(prefix, error));
                }
            }
            for parent in &catalog.templates {
                if parent.prefix() != prefix
                    && prefix.strip_prefix(parent.prefix()).is_some_and(|suffix| suffix.starts_with('/'))
                    && let Err(error) = template.check_inherits(parent) {
                    problems.push(template_problem(prefix, error));
                }
            }
        }
        if problems.is_empty() { Ok(catalog) } else { Err(CatalogError { problems }) }
    }

    /// Longest whole-segment prefix, including explicitly raisable parents.
    pub fn select(&self, classification: Classification) -> Option<&PreparedTemplate> {
        self.templates.iter().filter(|template| {
            classification.as_str() == template.prefix()
                || classification.as_str().strip_prefix(template.prefix()).is_some_and(|suffix| suffix.starts_with('/'))
        }).max_by_key(|template| template.prefix().len())
    }

    #[allow(missing_docs)]
    pub fn templates(&self) -> &[PreparedTemplate] { &self.templates }

    /// Evaluate examples only in explicit required validation, never in passive admission.
    pub fn verify(&self, active: &[&str]) -> Result<(), CatalogError> {
        let mut problems = Vec::new();
        for template in &self.templates {
            if let Err(error) = template.render_value(template.example()) {
                problems.push(template_problem(template.prefix(), error));
            }
            if let Some(cause) = template.example().get("cause") {
                let cause_code: Classification = cause["code"].as_str().expect("normalized cause code").parse().expect("normalized cause classification");
                let cause_template = self.select(cause_code).expect("admitted cause template");
                if let Err(mut error) = cause_template.render_value(cause) {
                    error.path = format!("example.cause.{}", error.path);
                    problems.push(template_problem(template.prefix(), error));
                }
            }
        }
        for code in active {
            match code.parse::<Classification>() {
                Ok(classification) => match self.select(classification) {
                    Some(template) => {
                        if template.example()["code"].as_str() == Some(classification.as_str()) { continue; }
                        let mut facts = template.example().clone();
                        let object = facts.as_object_mut().expect("prepared example mapping");
                        object.insert("code".into(), classification.as_str().into());
                        object.insert("type".into(), classification.type_segment().into());
                        object.insert("subtype".into(), classification.subtype().into());
                        if let Some(kind) = classification.kind() { object.insert("kind".into(), kind.into()); }
                        else { object.remove("kind"); }
                        if let Err(error) = template.render_value(&facts) {
                            problems.push(template_problem(template.prefix(), error));
                        }
                    }
                    None => problems.push(problem(code, "active classification has no message template")),
                },
                Err(error) => problems.push(problem(code, error.to_string())),
            }
        }
        if problems.is_empty() { Ok(()) } else { Err(CatalogError { problems }) }
    }

    /// Explicit preparation for authoring tools. Runtime readers use
    /// `EventOccurrence::finished` to share preparation and preserve a fallback.
    pub fn finish(&self, facts: &EventFacts, cause: Option<&UserEventCause>) -> Result<UserEvent, TemplateError> {
        let template = self.select(facts.classification).ok_or_else(|| {
            TemplateError::new("internal/bug", "code", "classification has no template")
        })?;
        let mut value = serde_json::to_value(facts).map_err(|error| TemplateError::schema("", error))?;
        value["severity"] = serde_json::json!(facts.severity_override.unwrap_or(template.severity()));
        if let Some(cause) = cause {
            let mut cause_value = serde_json::to_value(cause).map_err(|error| TemplateError::schema("cause", error))?;
            let object = cause_value.as_object_mut().expect("serialized cause mapping");
            object.remove("title");
            object.remove("message");
            if let Some(cause_template) = self.select(cause.facts().classification) {
                cause_template.validate_facts(&cause_value).map_err(|mut error| {
                    error.path = format!("cause.{}", error.path);
                    error
                })?;
            }
            value["cause"] = cause_value;
        }
        let message = template.render_value(&value)?;
        let mut event = UserEvent::new(facts.clone(), Some(template.severity()), message.title, message.message)
            .map_err(|error| TemplateError::schema("", error))?;
        event.cause = cause.cloned();
        Ok(event)
    }
}

/// The literal sources, in bytewise classification order.
pub fn embedded_sources() -> &'static [(&'static str, &'static str)] { EMBEDDED_TEMPLATES }

/// Prepare declarations once without evaluating a message or performing composition.
pub fn embedded_catalog() -> Result<&'static PreparedCatalog, &'static CatalogError> {
    static CATALOG: OnceLock<Result<PreparedCatalog, CatalogError>> = OnceLock::new();
    CATALOG.get_or_init(|| PreparedCatalog::parse(EMBEDDED_TEMPLATES.iter().copied())).as_ref()
}

struct Occurrence {
    evidence: crate::findings::DiagnosticDisplay,
    #[cfg(feature = "effects-instrumentation")]
    catalog: Option<Arc<PreparedCatalog>>,
    facts: EventFacts,
    fallback: UserEvent,
    cause: Option<EventOccurrence>,
    finished: OnceLock<Arc<UserEvent>>,
}

/// Clones share one finished message, observation time, and immediate cause.
#[derive(Clone)]
pub struct EventOccurrence {
    inner: Arc<Occurrence>,
}

impl EventOccurrence {
    /// Admit producer facts before attempting catalog preparation, so a message failure
    /// always has an independently usable fallback with the original severity.
    pub fn new(facts: EventFacts) -> Result<Self, EventFactsError> {
        let fallback = UserEvent::new(
            facts.clone(), None, facts.classification.as_str(),
            "The message for this event could not be prepared.",
        )?;
        Ok(Self { inner: Arc::new(Occurrence { facts, fallback, evidence: Default::default(), #[cfg(feature = "effects-instrumentation")] catalog: test_hooks::current(), cause: None, finished: OnceLock::new() }) })
    }

    /// Retain the display evidence beside the observation, shared by every reader.
    pub fn with_evidence(self, evidence: crate::findings::DiagnosticDisplay) -> Self {
        Self { inner: Arc::new(Occurrence {
            facts: self.inner.facts.clone(), fallback: self.inner.fallback.clone(), evidence,
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(),
            cause: self.inner.cause.clone(), finished: self.inner.finished.clone(),
        }) }
    }

    #[allow(missing_docs)]
    pub fn evidence(&self) -> &crate::findings::DiagnosticDisplay { &self.inner.evidence }

    /// Attach a separately classified occurrence before readers finish this event.
    pub fn with_cause(self, cause: EventOccurrence) -> Self {
        Self { inner: Arc::new(Occurrence {
            facts: self.inner.facts.clone(), fallback: self.inner.fallback.clone(),
            evidence: self.inner.evidence.clone(),
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(),
            cause: Some(cause), finished: OnceLock::new(),
        }) }
    }

    #[allow(missing_docs)]
    pub fn facts(&self) -> &EventFacts { &self.inner.facts }

    /// Resolve and evaluate at most once across every clone of this occurrence.
    pub fn finished(&self) -> Arc<UserEvent> {
        Arc::clone(self.inner.finished.get_or_init(|| {
            let cause = self.inner.cause.as_ref().map(|cause| UserEventCause::from((*cause.finished()).clone()));
            #[cfg(feature = "effects-instrumentation")]
            let catalog = match self.inner.catalog.as_deref() { Some(catalog) => Ok(catalog), None => embedded_catalog() };
            #[cfg(not(feature = "effects-instrumentation"))]
            let catalog = embedded_catalog();
            let mut event = match catalog {
                Ok(catalog) => catalog.finish(&self.inner.facts, cause.as_ref()).unwrap_or_else(|_| self.inner.fallback.clone()),
                Err(_) => self.inner.fallback.clone(),
            };
            event.cause = cause;
            Arc::new(event)
        }))
    }
}

impl fmt::Debug for EventOccurrence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventOccurrence").field("facts", &self.inner.facts).finish_non_exhaustive()
    }
}

/// Transitional preparation metadata: neither equality nor legacy wire identity.
/// Clones share the observation even if policy checks it before report reconciliation.
#[derive(Debug, Clone, Default)]
pub struct EventAttachment(Arc<OnceLock<EventOccurrence>>);

impl EventAttachment {
    #[allow(missing_docs)]
    pub fn occurrence(&self) -> Option<&EventOccurrence> { self.0.get() }

    /// Capture once at the producer boundary, including across candidate clones.
    pub fn get_or_init(&self, capture: impl FnOnce() -> EventOccurrence) -> &EventOccurrence {
        self.0.get_or_init(capture)
    }

    #[allow(missing_docs)]
    pub fn finished(&self) -> Option<Arc<UserEvent>> { self.occurrence().map(EventOccurrence::finished) }
}

impl From<EventOccurrence> for EventAttachment {
    fn from(occurrence: EventOccurrence) -> Self { Self(Arc::new(OnceLock::from(occurrence))) }
}

impl PartialEq for EventAttachment {
    fn eq(&self, _: &Self) -> bool { true }
}
impl Eq for EventAttachment {}

/// Scoped catalog injection for producer-to-consumer tests; never compiled in production.
#[cfg(feature = "effects-instrumentation")]
pub mod test_hooks {
    use super::PreparedCatalog;
    use std::cell::RefCell;
    use std::sync::Arc;

    thread_local! {
        static CATALOG: RefCell<Option<Arc<PreparedCatalog>>> = const { RefCell::new(None) };
    }

    pub(super) fn current() -> Option<Arc<PreparedCatalog>> { CATALOG.with_borrow(Clone::clone) }

    /// Occurrences captured inside `run` keep this catalog after the scope ends.
    pub fn with_catalog<T>(catalog: PreparedCatalog, run: impl FnOnce() -> T) -> T {
        struct Restore(Option<Arc<PreparedCatalog>>);
        impl Drop for Restore {
            fn drop(&mut self) { CATALOG.set(self.0.take()); }
        }
        let _restore = Restore(CATALOG.replace(Some(Arc::new(catalog))));
        run()
    }
}
