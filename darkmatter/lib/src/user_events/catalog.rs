//! The compiled message catalog and memoized preparation of one occurrence.

use std::fmt;
use std::sync::{Arc, LazyLock, OnceLock};

use super::embedded_templates::EMBEDDED_TEMPLATES;
use super::source::{CapturedSite, CapturedSources, ExcerptTarget};
use super::template::{DetailDeclaration, PreparedTemplate, TemplateError, declared_severity, example_cause_code, locate};
use super::{Classification, ClassificationPrefix, EventFacts, EventFactsError, UserEvent, UserEventCause};

/// Producers migrated so far. The complete registry also contains planned codes.
pub const ACTIVE_CLASSIFICATIONS: &[&str] = &[
    "agent/exited",
    "agent/launch-failed",
    "agent/malformed",
    "agent/missing",
    "agent/not-authorized",
    "agent/not-authorized/forbidden",
    "agent/not-authorized/invalid-key",
    "agent/not-authorized/logged-out",
    "agent/not-authorized/missing-key",
    "agent/not-installed",
    "agent/out-of-credit",
    "agent/plan-capped",
    "agent/plan-capped/5-hour",
    "agent/plan-capped/weekly",
    "agent/rate-limited",
    "agent/unknown",
    "agent/unsupported",
    "blast-radius/ambiguous-symbol",
    "blast-radius/git-observation-failed",
    "blast-radius/invalid-base",
    "blast-radius/invalid-document-root",
    "blast-radius/invalid-symbol-query",
    "blast-radius/listing-invalid",
    "blast-radius/malformed-entry",
    "blast-radius/missing-path",
    "blast-radius/missing-symbol",
    "blast-radius/no-checkout",
    "blast-radius/outdated-entry",
    "blast-radius/symbol-index-unavailable",
    "blast-radius/uncheckable-entry",
    "body/empty",
    "changes/missing",
    "changes/unexpected",
    "code-block/unknown",
    "collection/invalid-type",
    "collection/not-iterable",
    "collection/untyped-source",
    "command/invalid-type",
    "command/invalid-value",
    "command/malformed",
    "command/malformed-url",
    "condition/always-false",
    "condition/undefined-untyped",
    "config/invalid-value",
    "config/malformed",
    "config/malformed-path",
    "config/missing-file",
    "data/ambiguous",
    "data/invalid-option",
    "data/invalid-type",
    "data/malformed",
    "data/not-allowed",
    "data/unsupported",
    "directive/invalid-option",
    "directive/malformed",
    "directive/not-allowed",
    "directive/unclosed",
    "directive/unknown",
    "directive/unopened",
    "expression/arguments/ambiguous",
    "expression/arguments/invalid-type",
    "expression/arguments/invalid-value",
    "expression/arguments/missing",
    "expression/arguments/too-many",
    "expression/invalid-type",
    "expression/malformed",
    "expression/not-allowed",
    "expression/runaway",
    "expression/unknown",
    "frontmatter/malformed",
    "heading/conflict",
    "heading/invalid-value",
    "image/empty",
    "image/malformed-url",
    "image/missing-file",
    "image/unsupported",
    "integration/always-true",
    "integration/ambiguous",
    "integration/conflict",
    "integration/malformed",
    "integration/missing-file",
    "internal/bug",
    "interpolate/not-allowed",
    "interpolate/undefined-untyped",
    "lifecycle/conflict",
    "lifecycle/failed",
    "lifecycle/invalid-type",
    "lifecycle/invalid-value",
    "lifecycle/invalid-value/call-shape",
    "lifecycle/invalid-value/duration",
    "lifecycle/invalid-value/set-destination",
    "lifecycle/not-allowed",
    "lifecycle/not-allowed/resume",
    "lifecycle/not-allowed/resume-setting",
    "lifecycle/not-allowed/shell",
    "lifecycle/not-allowed/shell-call",
    "lifecycle/removed",
    "lifecycle/unknown",
    "link/deprecated",
    "link/empty",
    "link/malformed",
    "link/malformed-url",
    "link/missing-anchor",
    "link/missing-file",
    "link/not-portable",
    "list/cycle",
    "list/empty",
    "list/invalid-type",
    "list/invalid-value",
    "list/malformed",
    "list/missing",
    "list/not-allowed",
    "list/runaway",
    "list/unknown",
    "loop/never-ends",
    "output/empty",
    "output/invalid-value",
    "output/missing",
    "output/required-property",
    "output/unchanged",
    "parameters/ambiguous",
    "parameters/invalid-type",
    "parameters/invalid-value",
    "parameters/malformed-path",
    "parameters/missing",
    "parameters/missing-file",
    "parameters/removed",
    "parameters/unknown",
    "schema/conflict",
    "schema/cycle",
    "schema/empty",
    "schema/invalid-type",
    "schema/malformed",
    "schema/malformed-path",
    "schema/missing-file",
    "schema/not-allowed",
    "schema/not-approved",
    "schema/not-approved/non-interactive",
    "schema/not-approved/rejected",
    "schema/not-readable",
    "schema/unknown",
    "sequence/conflict",
    "sequence/invalid-type",
    "sequence/missing",
    "sequence/missing-file",
    "sequence/not-allowed",
    "session/conflict",
    "session/context/low",
    "session/incomplete",
    "session/interrupted",
    "session/runaway",
    "session/runaway/exit-pattern",
    "session/runaway/repeating",
    "session/runaway/too-much-output",
    "session/timed-out",
    "session/timed-out/silence",
    "session/timed-out/wall-clock",
    "shell/allowlist/malformed",
    "shell/failed",
    "shell/malformed",
    "shell/not-approved",
    "shell/not-approved/non-interactive",
    "shell/not-approved/rejected",
    "shell/timed-out",
    "style/conflict",
    "style/deprecated",
    "style/empty",
    "style/invalid-type",
    "style/invalid-value",
    "style/unknown",
    "system/file/not-allowed",
    "system/file/not-readable",
    "system/file/not-writable",
    "system/file/unrepresentable-reference",
    "system/network/error-response",
    "system/network/failed",
    "system/network/slow",
    "system/network/unreachable",
    "system/program/launch-failed",
    "transclude/conflict",
    "transclude/cycle",
    "transclude/invalid-option",
    "transclude/malformed-path",
    "transclude/malformed-url",
    "transclude/missing",
    "transclude/missing-file",
    "transclude/not-approved",
    "transclude/not-approved/non-interactive",
    "transclude/not-approved/rejected",
    "transclude/not-readable",
    "transclude/not-ready",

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
    /// Typed reason facts, when the refusal came from template preparation.
    pub problem: Option<super::template::TemplateProblem>,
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
        problem: None,
    }
}

fn template_problem(prefix: &str, error: TemplateError) -> CatalogProblem {
    CatalogProblem {
        path: format!("user-events/{prefix}/event.md:{}", error.path),
        classification: error.classification,
        message: error.message,
        problem: error.problem,
    }
}

/// Passive preparation uses the same declarations as runtime message evaluation.
pub struct PreparedCatalog {
    templates: Vec<PreparedTemplate>,
}

impl PreparedCatalog {
    /// Admit a complete inventory, including each example's deepest-template selection.
    pub fn parse<'a>(sources: impl IntoIterator<Item = (&'a str, &'a str)>) -> Result<Self, CatalogError> {
        Self::admit(sources, PreparedTemplate::parse_with_cause_severity)
    }

    /// The checks every inventory passes, over templates `prepare` builds from
    /// `(prefix, source, cause severity)`.
    fn admit<'a>(
        sources: impl IntoIterator<Item = (&'a str, &'a str)>,
        prepare: impl Fn(&'a str, &'a str, Option<super::EventSeverity>) -> Result<PreparedTemplate, TemplateError>,
    ) -> Result<Self, CatalogError> {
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
            match prepare(prefix, source, cause_severity) {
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
                    // The failing text is the cause's own template, which this source holds no field of.
                    error.path = "example.cause".into();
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
        self.finish_with_sources(facts, cause, &CapturedSources::default())
    }

    /// [`Self::finish`] with the authored source `template_value` quotes.
    pub fn finish_with_sources(
        &self,
        facts: &EventFacts,
        cause: Option<&UserEventCause>,
        sources: &CapturedSources,
    ) -> Result<UserEvent, TemplateError> {
        let template = self.select(facts.classification).ok_or_else(|| {
            TemplateError::new("internal/bug", "code", "classification has no template")
        })?;
        finish_template(template, cause.and_then(|cause| self.select(cause.facts().classification)), facts, cause, sources)
    }
}

/// The literal sources, in bytewise classification order.
pub fn embedded_sources() -> &'static [(&'static str, &'static str)] { EMBEDDED_TEMPLATES }

/// The active codes a built-in `host` can report: every one for `claudine`,
/// and for `md` those that need no agent or sequence runner.
pub(crate) fn host_classifications(host: &str) -> impl Iterator<Item = &'static str> {
    let every = host == "claudine";
    ACTIVE_CLASSIFICATIONS.iter().copied().filter(move |code| {
        every || !matches!(code.split('/').next(),
            Some("agent" | "changes" | "integration" | "loop" | "output" | "sequence" | "session"))
    })
}

static EMBEDDED_CATALOG: OnceLock<Result<PreparedCatalog, CatalogError>> = OnceLock::new();

/// Prepare all declarations once for authoring, metadata publication and verification.
/// Runtime occurrences prepare only their selected templates until this is requested.
pub fn embedded_catalog() -> Result<&'static PreparedCatalog, &'static CatalogError> {
    EMBEDDED_CATALOG.get_or_init(|| PreparedCatalog::admit(EMBEDDED_TEMPLATES.iter().copied(), |prefix, _, _| {
        let index = embedded_index(prefix).expect("an embedded prefix selects its own template");
        EMBEDDED[index].prepared(index).cloned()
    })).as_ref()
}

/// What has been prepared of one embedded template. Each part is prepared
/// once per process, on first use; caller-supplied sources never reach it.
#[derive(Default)]
struct EmbeddedEntry {
    /// Shared by detail-only readers and [`Self::template`]. A refusal is kept
    /// without its source location.
    detail: OnceLock<Result<Arc<DetailDeclaration>, TemplateError>>,
    template: OnceLock<Result<PreparedTemplate, TemplateError>>,
    /// Whether `template` preserves its ancestors' declarations.
    inherits: OnceLock<Result<(), TemplateError>>,
}

static EMBEDDED: LazyLock<Vec<EmbeddedEntry>> =
    LazyLock::new(|| EMBEDDED_TEMPLATES.iter().map(|_| EmbeddedEntry::default()).collect());

impl EmbeddedEntry {
    fn detail(&self, index: usize, contract: bool) -> Result<&Arc<DetailDeclaration>, TemplateError> {
        let (prefix, source) = EMBEDDED_TEMPLATES[index];
        self.detail
            .get_or_init(|| {
                if contract { crate::note_work!(EventContractPreparation); }
                DetailDeclaration::parse_unlocated(prefix, source).map(Arc::new)
            })
            .as_ref()
            .map_err(|error| locate(error.clone(), source))
    }

    fn prepared(&self, index: usize) -> Result<&PreparedTemplate, TemplateError> {
        self.template.get_or_init(|| {
            let source = EMBEDDED_TEMPLATES[index].1;
            let cause_severity = example_cause_code(source)?.and_then(|code| embedded_index(code.as_str()))
                .map(|cause| declared_severity(EMBEDDED_TEMPLATES[cause].1)).transpose()?;
            PreparedTemplate::parse_embedded(source, self.detail(index, false)?, cause_severity)
        }).as_ref().map_err(Clone::clone)
    }
}

/// The detail declaration of the embedded template `classification` selects,
/// lent for the process and prepared on first use from that template's
/// frontmatter alone. Unlike [`embedded_catalog`] it prepares no facts schema,
/// example, or body of any template, which is most of the catalog's cost.
///
/// `Ok(None)` means no embedded template covers the code.
///
/// ## Errors
///
/// The located refusal of a selected template whose declaration is invalid.
pub fn embedded_detail(classification: Classification) -> Result<Option<&'static DetailDeclaration>, TemplateError> {
    embedded_index(classification.as_str())
        .map(|index| EMBEDDED[index].detail(index, true).map(Arc::as_ref))
        .transpose()
}

fn finish_template(
    template: &PreparedTemplate,
    cause_template: Option<&PreparedTemplate>,
    facts: &EventFacts,
    cause: Option<&UserEventCause>,
    sources: &CapturedSources,
) -> Result<UserEvent, TemplateError> {
    let mut value = serde_json::to_value(facts).map_err(|error| TemplateError::schema("", error))?;
    value["severity"] = serde_json::json!(facts.severity_override.unwrap_or(template.severity()));
    if let Some(cause) = cause {
        let mut cause_value = serde_json::to_value(cause).map_err(|error| TemplateError::schema("cause", error))?;
        let object = cause_value.as_object_mut().expect("serialized cause mapping");
        object.remove("title");
        object.remove("message");
        if let Some(cause_template) = cause_template {
            cause_template.validate_facts(&cause_value).map_err(|mut error| {
                error.path = format!("cause.{}", error.path);
                error
            })?;
        }
        value["cause"] = cause_value;
    }
    let message = template.render_with_sources(&value, sources)?;
    let mut event = UserEvent::new(facts.clone(), Some(template.severity()), message.title, message.message)
        .map_err(|error| TemplateError::schema("", error))?
        .with_plan(message.plan);
    event.cause = cause.cloned();
    Ok(event)
}

fn embedded_index(code: &str) -> Option<usize> {
    EMBEDDED_TEMPLATES.iter().enumerate().filter(|(_, (prefix, _))| {
        code == *prefix || code.strip_prefix(*prefix).is_some_and(|suffix| suffix.starts_with('/'))
    }).max_by_key(|(_, (prefix, _))| prefix.len()).map(|(index, _)| index)
}

fn embedded_template_at(index: usize) -> Result<&'static PreparedTemplate, TemplateError> {
    // CLI startup prepares only the selected template and its ancestors. The
    // required full-catalog verifier still judges every shipped declaration.
    let entry = &EMBEDDED[index];
    let template = entry.prepared(index)?;
    entry.inherits.get_or_init(|| {
        for (parent, (parent_prefix, _)) in EMBEDDED_TEMPLATES.iter().enumerate() {
            if template.prefix().strip_prefix(*parent_prefix).is_some_and(|suffix| suffix.starts_with('/')) {
                template.check_inherits(embedded_template_at(parent)?)?;
            }
        }
        Ok(())
    }).clone()?;
    Ok(template)
}

fn finish_embedded(facts: &EventFacts, cause: Option<&UserEventCause>, sources: &CapturedSources) -> Result<UserEvent, TemplateError> {
    if let Some(catalog) = EMBEDDED_CATALOG.get() {
        return catalog.as_ref().map_err(|error| TemplateError::schema("", error))?.finish_with_sources(facts, cause, sources);
    }
    let index = embedded_index(facts.classification.as_str())
        .ok_or_else(|| TemplateError::new("internal/bug", "code", "classification has no template"))?;
    let cause_template = cause.and_then(|cause| embedded_index(cause.facts().classification.as_str()))
        .map(embedded_template_at).transpose()?;
    finish_template(embedded_template_at(index)?, cause_template, facts, cause, sources)
}

struct Occurrence {
    terminal_delivered: Arc<std::sync::atomic::AtomicBool>,
    location_pinned: bool,
    evidence: crate::findings::DiagnosticDisplay,
    /// Source inputs fixed at observation; display evidence never alters them.
    sources: Arc<super::source::CapturedSources>,
    #[cfg(feature = "effects-instrumentation")]
    catalog: Option<Arc<PreparedCatalog>>,
    facts: EventFacts,
    fallback: UserEvent,
    cause: Option<EventOccurrence>,
    finished: Arc<OnceLock<Arc<UserEvent>>>,
}

/// Clones and evidence refinements share one message cell even before its first
/// reader, as well as the observation time and immediate cause.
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
        Ok(Self { inner: Arc::new(Occurrence { terminal_delivered: Arc::new(std::sync::atomic::AtomicBool::new(false)), location_pinned: false, facts, fallback, evidence: Default::default(), sources: Default::default(), #[cfg(feature = "effects-instrumentation")] catalog: test_hooks::current(), cause: None, finished: Arc::new(OnceLock::new()) }) })
    }

    /// Admit facts with the authored source their message reads. The
    /// sources are frozen here: later evidence may add excerpt context but
    /// never changes what `template_value` quotes.
    pub fn new_with_source(facts: EventFacts, sources: super::source::CapturedSources) -> Result<Self, EventFactsError> {
        let occurrence = Self::new(facts)?;
        let inner = Arc::into_inner(occurrence.inner).expect("a new occurrence is unshared");
        Ok(Self { inner: Arc::new(Occurrence { sources: Arc::new(sources), ..inner }) })
    }

    /// The frozen source inputs captured at observation.
    pub fn captured_sources(&self) -> &super::source::CapturedSources { &self.inner.sources }

    /// The captured site an excerpt placement names. Display evidence added
    /// after observation wins over the frozen capture for the same target; a
    /// missing site never falls through to another target's source.
    /// A site is returned only while it proves the occurrence's current
    /// location for that target, so a moved finding never shows the old text.
    /// A one-line excerpt supplies the primary site last: the authored site
    /// it retained, or, from a producer that held only the line, that line
    /// alone with no context around it.
    pub fn source_for(&self, target: ExcerptTarget) -> Option<Arc<CapturedSite>> {
        match target {
            ExcerptTarget::Primary => [&self.inner.evidence.captured, &self.inner.sources.primary].into_iter().flatten()
                .find(|site| self.proves_primary(site)).cloned()
                .or_else(|| {
                    let excerpt = self.inner.evidence.excerpt.as_ref()?;
                    let site = excerpt.site().cloned().unwrap_or_else(|| Arc::new(CapturedSite::from_excerpt(excerpt)));
                    self.proves_primary(&site).then_some(site)
                }),
            ExcerptTarget::Related(index) => {
                let location = &self.inner.facts.related.get(index)?.location;
                [self.inner.evidence.captured_related.get(index), self.inner.sources.related.get(index)].into_iter()
                    .flatten().flatten().find(|site| proves(site, location)).cloned()
            }
            ExcerptTarget::Cause => self.inner.cause.as_ref().and_then(|cause| cause.source_for(ExcerptTarget::Primary)),
        }
    }

    /// Whether `site` is still the primary site. Inserted text proves none;
    /// with no location at all there is no claim a capture could contradict.
    fn proves_primary(&self, site: &CapturedSite) -> bool {
        if self.inner.evidence.inserted { return false; }
        match (&self.inner.facts.location, &self.inner.evidence.source) {
            (Some(location), _) => proves(site, location),
            (None, Some(source)) => !source.inserted && site.proves(source.file.as_deref(), source.line),
            (None, None) => true,
        }
    }

    /// Claim this occurrence's terminal delivery once across clones and refinements.
    /// Hosts call this at emission, never during rendering or serialization.
    /// A distinct occurrence can be delivered even when its facts are identical.
    pub fn claim_terminal_delivery(&self) -> bool {
        !self.inner.terminal_delivered.swap(true, std::sync::atomic::Ordering::AcqRel)
    }

    /// The same facts, sources, placement, and cause observed again now: a
    /// distinct occurrence with its own delivery claim and message, for a
    /// cached report reissued at another inclusion.
    pub(crate) fn replayed(&self) -> Self {
        let mut facts = self.inner.facts.clone();
        facts.at = chrono::Utc::now();
        let fallback = UserEvent::new(facts.clone(), None, self.inner.fallback.title(), self.inner.fallback.message())
            .expect("a replay preserves the admitted event facts");
        Self { inner: Arc::new(Occurrence {
            terminal_delivered: Arc::new(std::sync::atomic::AtomicBool::new(false)),
            location_pinned: self.inner.location_pinned,
            facts, fallback, evidence: self.inner.evidence.clone(),
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(), sources: Arc::clone(&self.inner.sources),
            cause: self.inner.cause.clone(), finished: Arc::new(OnceLock::new()),
        }) }
    }

    /// Retain the display evidence beside the observation, shared by every reader.
    pub fn with_evidence(self, evidence: crate::findings::DiagnosticDisplay) -> Self {
        Self { inner: Arc::new(Occurrence {
            terminal_delivered: Arc::clone(&self.inner.terminal_delivered),
            location_pinned: self.inner.location_pinned,
            facts: self.inner.facts.clone(), fallback: self.inner.fallback.clone(), evidence,
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(), sources: Arc::clone(&self.inner.sources),
            cause: self.inner.cause.clone(), finished: self.inner.finished.clone(),
        }) }
    }

    #[allow(missing_docs)]
    pub fn evidence(&self) -> &crate::findings::DiagnosticDisplay { &self.inner.evidence }

    /// A recovery boundary can report the typed verdict at warning severity.
    /// Preserve observation, cause, and placement while preparing the changed view
    /// once. A stopping policy alone must not change the severity.
    pub fn with_severity(&self, severity: super::EventSeverity) -> Self {
        if self.inner.facts.producer_severity == severity && self.inner.facts.severity_override == Some(severity) {
            return self.clone();
        }
        let mut facts = self.inner.facts.clone();
        facts.producer_severity = severity;
        facts.severity_override = Some(severity);
        let fallback = UserEvent::new(facts.clone(), None, self.inner.fallback.title(), self.inner.fallback.message())
            .expect("severity preserves the admitted event facts");
        Self { inner: Arc::new(Occurrence {
            terminal_delivered: Arc::clone(&self.inner.terminal_delivered),
            location_pinned: self.inner.location_pinned,
            facts, fallback, evidence: self.inner.evidence.clone(),
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(), sources: Arc::clone(&self.inner.sources),
            cause: self.inner.cause.clone(), finished: Arc::new(OnceLock::new()),
        }) }
    }

    /// Add typed producer or wrapper facts without changing observation, cause,
    /// evidence, or the shared delivery claim. Fields must belong to the selected
    /// template; the changed view is prepared once on its first read.
    pub fn with_detail_fields(&self, fields: serde_json::Map<String, serde_json::Value>) -> Self {
        let mut facts = self.inner.facts.clone();
        facts.extend_detail(fields);
        let fallback = UserEvent::new(facts.clone(), None, self.inner.fallback.title(), self.inner.fallback.message())
            .expect("typed recovery preserves the event metadata");
        Self { inner: Arc::new(Occurrence {
            terminal_delivered: Arc::clone(&self.inner.terminal_delivered),
            location_pinned: self.inner.location_pinned,
            facts, fallback, evidence: self.inner.evidence.clone(),
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(), sources: Arc::clone(&self.inner.sources),
            cause: self.inner.cause.clone(), finished: Arc::new(OnceLock::new()),
        }) }
    }

    /// Attribute the occurrence to the tool delivering it. Idempotent; a
    /// changed app is a new view prepared once, keeping observation time, the
    /// delivery claim, and evidence, and attributing the immediate cause too.
    pub fn with_app(&self, app: super::EventApp) -> Self {
        let cause = self.inner.cause.as_ref().map(|cause| cause.with_app(app));
        let cause_same = match (&self.inner.cause, &cause) {
            (Some(old), Some(new)) => Arc::ptr_eq(&old.inner, &new.inner),
            _ => true,
        };
        if self.inner.facts.app == app && cause_same { return self.clone(); }
        let mut facts = self.inner.facts.clone();
        facts.app = app;
        let fallback = UserEvent::new(facts.clone(), None, self.inner.fallback.title(), self.inner.fallback.message())
            .expect("attribution preserves the admitted event facts");
        Self { inner: Arc::new(Occurrence {
            terminal_delivered: Arc::clone(&self.inner.terminal_delivered),
            location_pinned: self.inner.location_pinned,
            facts, fallback, evidence: self.inner.evidence.clone(),
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(), sources: Arc::clone(&self.inner.sources),
            cause, finished: Arc::new(OnceLock::new()),
        }) }
    }

    /// A checker can prove an origin more precise than the compatibility record.
    /// Later display placement must not replace that source with the old locus.
    pub fn pin_location(&self) -> Self {
        Self { inner: Arc::new(Occurrence {
            terminal_delivered: Arc::clone(&self.inner.terminal_delivered),
            location_pinned: true,
            facts: self.inner.facts.clone(), fallback: self.inner.fallback.clone(), evidence: self.inner.evidence.clone(),
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(), sources: Arc::clone(&self.inner.sources),
            cause: self.inner.cause.clone(), finished: self.inner.finished.clone(),
        }) }
    }

    pub(crate) fn placement_location(&self, proposed: Option<super::EventLocation>) -> Option<super::EventLocation> {
        if self.inner.location_pinned || proposed.is_none() { self.inner.facts.location.clone().or(proposed) } else { proposed }
    }

    /// Placement may improve after a wrapper adds an authored iteration site.
    /// Preserve the observed verdict, time, and immediate cause. New display
    /// evidence does not invalidate a prepared template with unchanged facts.
    pub(crate) fn with_placement(
        &self,
        location: Option<super::EventLocation>,
        trail: Vec<super::EventTrailFrame>,
        related: Vec<super::EventRelated>,
        evidence: crate::findings::DiagnosticDisplay,
    ) -> Self {
        let proposed = location;
        let location = self.placement_location(proposed.clone());
        let mut evidence = evidence;
        if location != proposed { evidence = self.inner.evidence.clone(); }
        let same_facts = self.inner.facts.location == location && self.inner.facts.trail == trail && self.inner.facts.related == related;
        if same_facts
            && self.inner.evidence.excerpt == evidence.excerpt && self.inner.evidence.source == evidence.source && self.inner.evidence.notes == evidence.notes
            && self.inner.evidence.descriptions == evidence.descriptions
            && self.inner.evidence.reference_details == evidence.reference_details && self.inner.evidence.data_location == evidence.data_location
            && self.inner.evidence.trail == evidence.trail && self.inner.evidence.inserted == evidence.inserted
        {
            return self.clone();
        }
        // A moved finding keeps no capture of its old site: neither for the
        // excerpt nor for `template_value` in the message prepared next.
        let sources = match (&location, &self.inner.sources.primary) {
            (Some(moved), Some(primary)) if self.inner.facts.location != location && !proves(primary, moved) => {
                Arc::new(CapturedSources { primary: None, related: self.inner.sources.related.clone() })
            }
            _ => Arc::clone(&self.inner.sources),
        };
        if let Some(moved) = &location && evidence.captured.as_deref().is_some_and(|site| !proves(site, moved)) {
            evidence.captured = None;
        }
        let mut facts = self.inner.facts.clone();
        facts.location = location;
        facts.trail = trail;
        facts.related = related;
        let fallback = UserEvent::new(facts.clone(), None, self.inner.fallback.title(), self.inner.fallback.message())
            .expect("placement preserves the admitted event facts");
        Self { inner: Arc::new(Occurrence {
            terminal_delivered: Arc::clone(&self.inner.terminal_delivered),
            location_pinned: self.inner.location_pinned,
            facts, fallback, evidence,
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(), sources,
            cause: self.inner.cause.clone(), finished: if same_facts { self.inner.finished.clone() } else { Arc::new(OnceLock::new()) },
        }) }
    }

    /// Add the executor's authored property while retaining this observation and cause.
    pub fn at_property(&self, property: &str) -> Self {
        if self.inner.facts.detail().get("property").is_some() { return self.clone(); }
        let admits_property = embedded_index(self.inner.facts.classification.as_str())
            .and_then(|index| embedded_template_at(index).ok())
            .is_some_and(|template| template.detail_schema().property("property").is_some());
        if !admits_property { return self.clone(); }
        let mut facts = self.inner.facts.clone();
        facts.record_property(property);
        let fallback = UserEvent::new(facts.clone(), None, self.inner.fallback.title(), self.inner.fallback.message())
            .expect("an authored property preserves the event facts");
        Self { inner: Arc::new(Occurrence {
            terminal_delivered: Arc::clone(&self.inner.terminal_delivered),
            location_pinned: self.inner.location_pinned,
            facts, fallback, evidence: self.inner.evidence.clone(),
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(), sources: Arc::clone(&self.inner.sources),
            cause: self.inner.cause.clone(), finished: Arc::new(OnceLock::new()),
        }) }
    }

    /// Attach a separately classified occurrence before readers finish this event.
    pub fn with_cause(self, cause: EventOccurrence) -> Self {
        Self { inner: Arc::new(Occurrence {
            terminal_delivered: Arc::clone(&self.inner.terminal_delivered),
            location_pinned: self.inner.location_pinned,
            facts: self.inner.facts.clone(), fallback: self.inner.fallback.clone(),
            evidence: self.inner.evidence.clone(),
            #[cfg(feature = "effects-instrumentation")] catalog: self.inner.catalog.clone(), sources: Arc::clone(&self.inner.sources),
            cause: Some(cause), finished: Arc::new(OnceLock::new()),
        }) }
    }

    #[allow(missing_docs)]
    pub fn facts(&self) -> &EventFacts { &self.inner.facts }

    /// The occurrence attached as this one's immediate cause, unfinished, so
    /// a reader can select by its typed facts before placement is final.
    pub fn cause(&self) -> Option<&EventOccurrence> { self.inner.cause.as_ref() }

    /// Resolve and evaluate at most once across every clone of this occurrence.
    pub fn finished(&self) -> Arc<UserEvent> {
        Arc::clone(self.inner.finished.get_or_init(|| {
            let cause = self.inner.cause.as_ref().map(|cause| UserEventCause::from((*cause.finished()).clone()));
            #[cfg(feature = "effects-instrumentation")]
            let prepared = match self.inner.catalog.as_deref() {
                Some(catalog) => catalog.finish_with_sources(&self.inner.facts, cause.as_ref(), &self.inner.sources),
                None => finish_embedded(&self.inner.facts, cause.as_ref(), &self.inner.sources),
            };
            #[cfg(not(feature = "effects-instrumentation"))]
            let prepared = finish_embedded(&self.inner.facts, cause.as_ref(), &self.inner.sources);
            let mut event = prepared.unwrap_or_else(|_| self.inner.fallback.clone());
            event.cause = cause;
            Arc::new(event)
        }))
    }
}

/// Whether `site` is the one `location` names.
fn proves(site: &CapturedSite, location: &super::EventLocation) -> bool {
    site.proves(Some(std::path::Path::new(&location.file)), location.line.map(usize::from))
}

impl fmt::Debug for EventOccurrence {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("EventOccurrence").field("facts", &self.inner.facts).finish_non_exhaustive()
    }
}

/// Transitional preparation metadata: neither equality nor legacy wire identity.
/// Clones share the observation even if policy checks it before report reconciliation.
#[derive(Debug, Clone, Default)]
pub struct EventAttachment {
    occurrence: Arc<OnceLock<EventOccurrence>>,
    pending_facts: Arc<OnceLock<EventFacts>>,
}

impl EventAttachment {
    #[allow(missing_docs)]
    pub fn occurrence(&self) -> Option<&EventOccurrence> { self.occurrence.get() }

    /// Whether these attachments share the same capture, even before its
    /// occurrence or message is prepared.
    pub fn shares_capture_with(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.occurrence, &other.occurrence)
    }

    /// Capture once at the producer boundary, including across candidate clones.
    pub fn get_or_init(&self, capture: impl FnOnce() -> EventOccurrence) -> &EventOccurrence {
        self.occurrence.get_or_init(capture)
    }

    /// Keep a producer's typed verdict until its authored location is known.
    /// Readers cannot finish pending facts; the placement boundary completes them.
    pub(crate) fn defer(&self, facts: EventFacts) {
        self.pending_facts.get_or_init(|| facts);
    }

    pub(crate) fn pending_facts(&self) -> Option<&EventFacts> { self.pending_facts.get() }

    /// A capture of its own holding this one's verdict observed again now
    /// ([`EventOccurrence::replayed`]), which no clone of this one shares.
    pub(crate) fn replayed(&self) -> Self {
        let replay = Self::default();
        if let Some(occurrence) = self.occurrence() {
            replay.occurrence.get_or_init(|| occurrence.replayed());
        }
        if let Some(facts) = self.pending_facts() {
            let mut facts = facts.clone();
            facts.at = chrono::Utc::now();
            replay.defer(facts);
        }
        replay
    }

    #[allow(missing_docs)]
    pub fn finished(&self) -> Option<Arc<UserEvent>> { self.occurrence().map(EventOccurrence::finished) }
}

impl From<EventOccurrence> for EventAttachment {
    fn from(occurrence: EventOccurrence) -> Self {
        Self { occurrence: Arc::new(OnceLock::from(occurrence)), pending_facts: Default::default() }
    }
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
