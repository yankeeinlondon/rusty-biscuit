//! Runtime context (`ComposeContext`) captured once at compose start for
//! deterministic output across the transclusion graph.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use super::capture::ContextRequirements;

/// Runtime context captured at compose start for deterministic output.
///
/// All date/time values are captured once when the context is created,
/// ensuring consistent values throughout the compose pipeline even
/// if the compose takes significant time.
///
/// Backed by `Arc` for cheap cloning across transclusion graphs.
/// The `values` map is the canonical backing store for all context variables.
/// Legacy public fields are kept for backward compatibility but are also
/// mirrored in the `values` map.
#[derive(Debug, Clone)]
pub struct ComposeContext {
    inner: std::sync::Arc<ComposeContextInner>,
}

/// Inner storage for ComposeContext, shared via Arc.
#[derive(Debug, Clone)]
struct ComposeContextInner {
    /// The directory the capture was anchored on. Retained so a later
    /// group extension cannot silently re-anchor the snapshot.
    anchor: PathBuf,
    /// The groups this context's values were captured for. A later
    /// [`ComposeContext::extend_with_evidence`] populates only the groups
    /// missing from this set.
    captured: ContextRequirements,
    /// The request's root document. `None` projects the absent-document
    /// identity (`ctx.self`, `ctx.last_updated`, `ctx.hash` null).
    root: Option<std::sync::Arc<super::capture::RootDocument>>,
    now: String,
    now_utc: String,
    today: String,
    yesterday: String,
    tomorrow: String,
    day: String,
    day_abbr: String,
    year: String,
    month: String,
    month_name: String,
    month_name_abbr: String,
    env: HashMap<String, String>,
    model_identity: Option<String>,
    values: serde_json::Map<String, serde_json::Value>,
    /// Lazily-memoized `values` with the compose-time `AGENT`/`MODEL` env
    /// overrides applied. Computed once on first `get_effective`/`as_object`
    /// so a `ctx.*` lookup clones only the requested leaf rather than the
    /// whole context map. Reset by [`ComposeContext::env_mut`] when the env
    /// (which the overrides derive from) is mutated.
    overrides: std::sync::OnceLock<serde_json::Map<String, serde_json::Value>>,
    capture_diagnostics: Vec<super::ContextMergeDiagnostic>,
    capture_timings: Vec<(String, Duration)>,
    /// Structured observations behind the captured `Repo` and `Network`
    /// groups, read by parameterized expression functions.
    observations: super::capture::CapturedObservations,
    /// The embedder's configuration capture, which projects its snapshot for
    /// each request context built over this context.
    config_source: Option<std::sync::Arc<dyn crate::config::load::ConfigSnapshotSource>>,
}

impl PartialEq for ComposeContext {
    fn eq(&self, other: &Self) -> bool {
        // Same Arc instance = equal; otherwise compare values
        std::sync::Arc::ptr_eq(&self.inner, &other.inner) || self.inner.values == other.inner.values
    }
}

impl Eq for ComposeContext {}

// Legacy public field accessors (backward compatible)
impl ComposeContext {
    /// ISO 8601 local datetime.
    pub fn now(&self) -> &str {
        &self.inner.now
    }
    /// ISO 8601 UTC datetime.
    pub fn now_utc(&self) -> &str {
        &self.inner.now_utc
    }
    /// Local date YYYY-MM-DD.
    pub fn today(&self) -> &str {
        &self.inner.today
    }
    /// Yesterday YYYY-MM-DD.
    pub fn yesterday(&self) -> &str {
        &self.inner.yesterday
    }
    /// Tomorrow YYYY-MM-DD.
    pub fn tomorrow(&self) -> &str {
        &self.inner.tomorrow
    }
    /// Full day of week name.
    pub fn day(&self) -> &str {
        &self.inner.day
    }
    /// Abbreviated day of week.
    pub fn day_abbr(&self) -> &str {
        &self.inner.day_abbr
    }
    /// Four-digit year.
    pub fn year(&self) -> &str {
        &self.inner.year
    }
    /// Two-digit month (01-12).
    pub fn month(&self) -> &str {
        &self.inner.month
    }
    /// Full month name.
    pub fn month_name(&self) -> &str {
        &self.inner.month_name
    }
    /// Abbreviated month name.
    pub fn month_name_abbr(&self) -> &str {
        &self.inner.month_name_abbr
    }
    /// Environment variables snapshot.
    pub fn env(&self) -> &HashMap<String, String> {
        &self.inner.env
    }
    /// The environment snapshot as the value of the bare `env` root.
    pub(crate) fn env_value(&self) -> serde_json::Value {
        serde_json::Value::Object(
            self.inner
                .env
                .iter()
                .map(|(key, value)| (key.clone(), serde_json::Value::String(value.clone())))
                .collect(),
        )
    }
    /// Access the values map.
    pub fn values(&self) -> &serde_json::Map<String, serde_json::Value> {
        &self.inner.values
    }
}

impl ComposeContext {
    /// Captures only the groups that cost no discovery: date/time, plus the
    /// environment snapshot every capture takes.
    ///
    /// Git, repository, file-change, language, document, OS, hardware, and GPU
    /// values are left uncaptured. Composition reads this snapshot as-is:
    /// evaluating a `ctx.*` key from one of those groups fails with
    /// [`ExpressionError::ContextNotCaptured`](crate::markdown::compose::expression::ExpressionError::ContextNotCaptured)
    /// rather than capturing it on demand.
    ///
    /// Prefer [`capture_for_document`](Self::capture_for_document) when the
    /// document is already in hand — it captures exactly the groups the
    /// document names, which additionally keeps those groups inside the
    /// compose cache key (see `cache::hashing::context_hash`).
    ///
    /// The snapshot is anchored nowhere (an empty path): it reads no process
    /// directory. [`ComposeRequest::prepare`](super::request::ComposeRequest::prepare)
    /// re-anchors it on the request directory;
    /// [`ComposeRequest::with_context`](super::request::ComposeRequest::with_context)
    /// keeps the options' context as given, so its empty anchor is the
    /// process directory there.
    pub fn capture_minimal() -> Self {
        Self::capture_for_content(std::path::Path::new(""), "")
    }

    /// Captures the runtime context using the given base directory.
    pub fn capture_for_dir(base_dir: &std::path::Path) -> Self {
        let (values, capture_diagnostics, timings, environment, observations) =
            super::capture::capture_runtime_context(base_dir);
        let requirements = super::capture::ContextRequirements::all();
        Self::from_values(
            values,
            capture_diagnostics,
            timings,
            environment,
            base_dir.to_path_buf(),
            requirements,
        )
        .with_observations(observations)
    }

    /// Demand-driven capture: scans `content` for `ctx.*` references and
    /// only captures the context groups actually needed.
    ///
    /// If the document uses no `ctx.*` variables, only date/time (zero I/O)
    /// is captured. This avoids git, repo, docs, OS, and hardware detection
    /// for documents that don't need them.
    ///
    /// **Note:** This scans only the provided string. If the document has
    /// frontmatter values containing `ctx.*` references, use
    /// [`capture_for_document`](Self::capture_for_document) instead.
    pub fn capture_for_content(base_dir: &std::path::Path, content: &str) -> Self {
        let (values, capture_diagnostics, timings, environment, observations) =
            super::capture::capture_runtime_context_for_content(base_dir, content);
        let requirements = super::capture::ContextRequirements::for_content(content);
        Self::from_values(
            values,
            capture_diagnostics,
            timings,
            environment,
            base_dir.to_path_buf(),
            requirements,
        )
        .with_observations(observations)
    }

    /// Demand-driven capture that scans both frontmatter values and body
    /// content for `ctx.*` references.
    ///
    /// This is the correct method when composing a full document, since
    /// frontmatter values may contain `ctx.*` references that are absent
    /// from the body.
    ///
    /// `doc` becomes the request's root document: `ctx.self`, `ctx.hash`, and
    /// `ctx.id` describe the text it was loaded from.
    pub fn capture_for_document(
        base_dir: &std::path::Path,
        doc: &crate::markdown::Markdown,
    ) -> Self {
        let requirements = super::capture::ContextRequirements::for_document(doc);
        let root = super::capture::RootDocument::from_markdown(doc);
        let (values, capture_diagnostics, timings, environment, observations) =
            super::capture::capture_runtime_context_for_seeded_requirements(
                base_dir,
                &requirements,
                super::capture::DocumentSeed { root: Some(&root), timestamp_ms: None, clock: None },
            );
        Self::from_values(
            values,
            capture_diagnostics,
            timings,
            environment,
            base_dir.to_path_buf(),
            requirements,
        )
        .with_observations(observations)
        .with_root(root)
    }

    /// Captures exactly `requirements` from request-owned evidence.
    ///
    /// Missing supplied facts produce partial-capture diagnostics. This entry
    /// point never discovers CWD, environment, Git, repository topology, OS,
    /// hardware, or GPU state.
    pub fn capture_with_evidence(
        base_dir: &std::path::Path,
        requirements: &super::capture::ContextRequirements,
        evidence: &super::capture::ContextCaptureEvidence,
    ) -> Self {
        Self::capture_with_evidence_seeded(base_dir, requirements, evidence, None)
    }

    fn capture_with_evidence_seeded(
        base_dir: &std::path::Path,
        requirements: &super::capture::ContextRequirements,
        evidence: &super::capture::ContextCaptureEvidence,
        root: Option<std::sync::Arc<super::capture::RootDocument>>,
    ) -> Self {
        let (values, diagnostics, timings, environment, observations) =
            super::capture::capture_runtime_context_with_evidence(
                base_dir,
                requirements,
                evidence,
                super::capture::DocumentSeed { root: root.as_deref(), timestamp_ms: None, clock: None },
            );
        let context = Self::from_values(
            values,
            diagnostics,
            timings,
            environment,
            base_dir.to_path_buf(),
            requirements.clone(),
        )
        .with_observations(observations);
        match root {
            Some(root) => context.with_root(root),
            None => context,
        }
    }

    /// Demand-driven supplied capture for one content fragment.
    pub fn capture_for_content_with_evidence(
        base_dir: &std::path::Path,
        content: &str,
        evidence: &super::capture::ContextCaptureEvidence,
    ) -> Self {
        let requirements = super::capture::ContextRequirements::for_content(content);
        Self::capture_with_evidence(base_dir, &requirements, evidence)
    }

    /// Demand-driven supplied capture over authored frontmatter and body.
    ///
    /// `document` becomes the request's root document, as for
    /// [`capture_for_document`](Self::capture_for_document).
    pub fn capture_for_document_with_evidence(
        base_dir: &std::path::Path,
        document: &crate::markdown::Markdown,
        evidence: &super::capture::ContextCaptureEvidence,
    ) -> Self {
        let requirements = super::capture::ContextRequirements::for_document(document);
        let root = super::capture::RootDocument::from_markdown(document);
        Self::capture_with_evidence_seeded(base_dir, &requirements, evidence, Some(root))
    }

    /// Attaches the host's configuration capture, so a request built over
    /// this context with [`ComposeRequest::with_context`] receives the host's
    /// snapshot for the repository its file-resolution context names. A
    /// snapshot supplied with [`ComposeOptions::with_config_snapshot`] takes
    /// precedence. Kept through extension and every clone.
    ///
    /// [`ComposeRequest::with_context`]: super::request::ComposeRequest::with_context
    /// [`ComposeOptions::with_config_snapshot`]: super::options::ComposeOptions::with_config_snapshot
    #[must_use]
    pub fn with_config_source(mut self, source: std::sync::Arc<dyn crate::config::load::ConfigSnapshotSource>) -> Self {
        std::sync::Arc::make_mut(&mut self.inner).config_source = Some(source);
        self
    }

    /// The host's configuration capture, if one is attached.
    pub fn config_source(&self) -> Option<&std::sync::Arc<dyn crate::config::load::ConfigSnapshotSource>> {
        self.inner.config_source.as_ref()
    }

    fn with_observations(mut self, observations: super::capture::CapturedObservations) -> Self {
        std::sync::Arc::make_mut(&mut self.inner).observations = observations;
        self
    }

    /// Structured observations behind the captured `Repo` and `Network` groups.
    pub(crate) fn observations(&self) -> &super::capture::CapturedObservations {
        &self.inner.observations
    }

    fn with_root(mut self, root: std::sync::Arc<super::capture::RootDocument>) -> Self {
        std::sync::Arc::make_mut(&mut self.inner).root = Some(root);
        self
    }

    /// Makes `document` this snapshot's root document unless it already has
    /// one or has projected document identity without one.
    ///
    /// A projected identity is never re-described, so every source of one
    /// request keeps reading the values captured first (R1).
    pub(crate) fn attach_root_document(&mut self, document: &crate::markdown::Markdown) {
        if self.inner.root.is_some()
            || self.inner.captured.contains(super::capture::ContextGroup::Document)
        {
            return;
        }
        let root = super::capture::RootDocument::from_markdown(document);
        std::sync::Arc::make_mut(&mut self.inner).root = Some(root);
    }

    /// Build a `ComposeContext` from pre-computed values.
    fn from_values(
        values: serde_json::Map<String, serde_json::Value>,
        capture_diagnostics: Vec<super::ContextMergeDiagnostic>,
        capture_timings: Vec<(String, Duration)>,
        env: HashMap<String, String>,
        anchor: PathBuf,
        captured: ContextRequirements,
    ) -> Self {
        let get_str = |key: &str| -> String {
            values
                .get(key)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        };

        Self {
            inner: std::sync::Arc::new(ComposeContextInner {
                anchor,
                captured,
                root: None,
                now: get_str("now"),
                now_utc: get_str("now_utc"),
                today: get_str("today"),
                yesterday: get_str("yesterday"),
                tomorrow: get_str("tomorrow"),
                day: get_str("day"),
                day_abbr: get_str("day_abbr"),
                year: get_str("year"),
                month: get_str("month"),
                month_name: get_str("month_name"),
                month_name_abbr: get_str("month_name_abbr"),
                env,
                model_identity: None,
                values,
                overrides: std::sync::OnceLock::new(),
                capture_diagnostics,
                capture_timings,
                observations: super::capture::CapturedObservations::default(),
                config_source: None,
            }),
        }
    }

    /// Whether `other` is this very snapshot (a clone that was never grown).
    pub(crate) fn is_same_snapshot(&self, other: &ComposeContext) -> bool {
        std::sync::Arc::ptr_eq(&self.inner, &other.inner)
    }

    /// The groups this snapshot's values were captured for.
    pub fn capture_requirements(&self) -> &ContextRequirements {
        &self.inner.captured
    }

    /// The directory this snapshot was anchored on at capture time.
    pub fn anchor(&self) -> &std::path::Path {
        &self.inner.anchor
    }

    /// This snapshot anchored on `anchor`, for a snapshot whose captured
    /// groups do not depend on where it was anchored.
    pub(crate) fn with_anchor(mut self, anchor: &std::path::Path) -> Self {
        std::sync::Arc::make_mut(&mut self.inner).anchor = anchor.to_path_buf();
        self
    }

    /// The groups of `required` this snapshot did not capture.
    pub fn missing_requirements(&self, required: &ContextRequirements) -> ContextRequirements {
        let missing = required
            .iter()
            .filter(|group| !self.inner.captured.contains(*group))
            .collect::<Vec<_>>();
        ContextRequirements::from_groups(missing)
    }

    /// Extend this snapshot in place with the groups of `required` it is
    /// missing, populated from supplied evidence.
    ///
    /// This is the same-epoch extension operation: it never re-anchors (the
    /// retained anchor is reused), never replaces the environment (the
    /// existing env map — including any compose-time overrides already
    /// installed through [`Self::env_mut`] — is what new groups derive from),
    /// and never overwrites an already-captured value. Original date/time
    /// fields, environment, anchor, and diagnostics are preserved; diagnostics
    /// and timings from the extension are appended.
    ///
    /// Returns `true` when at least one missing group was populated. A call
    /// whose requirements are already satisfied is a no-op returning `false`.
    pub fn extend_with_evidence(
        &mut self,
        required: &ContextRequirements,
        evidence: &super::capture::ContextCaptureEvidence,
    ) -> bool {
        self.extend_missing_with(required, |anchor, missing, seed| {
            super::capture::capture_runtime_context_with_evidence(anchor, missing, evidence, seed)
        })
    }

    /// Extend this snapshot in place with the groups of `required` it is
    /// missing, discovered from the host at the retained anchor.
    ///
    /// The discovery-backed twin of [`Self::extend_with_evidence`], with the
    /// same epoch guarantees: the retained anchor is the scanning base and the
    /// invocation directory (the process CWD is never read), the Agent group
    /// derives from the snapshot's own environment, and no captured value is
    /// overwritten. It is how a Darkmatter-owned request context grows when a
    /// transcluded source first names a group.
    pub fn extend_ambient(&mut self, required: &ContextRequirements) -> bool {
        self.extend_missing_with(required, |anchor, missing, seed| {
            super::capture::capture_runtime_context_for_seeded_requirements(anchor, missing, seed)
        })
    }

    /// Copies the groups of `groups` this snapshot is missing from `source`.
    ///
    /// Both snapshots must belong to one request epoch: `source` is the
    /// request's shared context, so the adopted values are the ones every other
    /// source in the request reads. Groups `source` has not captured are left
    /// missing. Capture diagnostics `source` carries that this snapshot lacks
    /// are appended so a partial capture still warns where it is read.
    pub(crate) fn adopt_groups(&mut self, source: &ComposeContext, groups: &ContextRequirements) {
        let adoptable = groups
            .iter()
            .filter(|group| {
                !self.inner.captured.contains(*group) && source.inner.captured.contains(*group)
            })
            .collect::<Vec<_>>();
        if adoptable.is_empty() {
            return;
        }
        let inner = std::sync::Arc::make_mut(&mut self.inner);
        let adopted = super::capture::ContextRequirements::from_groups(adoptable.iter().copied());
        for group in adoptable {
            for key in group.projected_keys() {
                if let Some(value) = source.inner.values.get(key) {
                    inner.values.insert(key.to_string(), value.clone());
                }
            }
            inner.captured = inner.captured.clone().with(group);
        }
        inner.observations.fill_from(&source.inner.observations, &adopted);
        for diagnostic in &source.inner.capture_diagnostics {
            if !inner.capture_diagnostics.contains(diagnostic) {
                inner.capture_diagnostics.push(diagnostic.clone());
            }
        }
        inner.overrides = std::sync::OnceLock::new();
    }

    fn extend_missing_with(
        &mut self,
        required: &ContextRequirements,
        capture: impl FnOnce(
            &std::path::Path,
            &ContextRequirements,
            super::capture::DocumentSeed<'_>,
        ) -> super::capture::CaptureResult,
    ) -> bool {
        let missing = self.missing_requirements(required);
        if missing.iter().next().is_none() {
            return false;
        }
        let seed = super::capture::DocumentSeed {
            root: self.inner.root.as_deref(),
            timestamp_ms: self.inner.values.get("timestamp_ms").and_then(serde_json::Value::as_i64),
            clock: Some(self.inner.observations.clock().reading()),
        };
        let (mut values, mut diagnostics, mut timings, environment, observations) =
            capture(&self.inner.anchor, &missing, seed);
        // The Agent group derives from the environment the snapshot already
        // carries, so compose-time overrides remain the effective identity.
        if missing.contains(super::capture::ContextGroup::Agent) {
            values.insert(
                "agent".into(),
                serde_json::Value::String(env_agent_or(&self.inner.env, "AGENT", "unknown")),
            );
            values.insert(
                "model".into(),
                serde_json::Value::String(env_agent_or(&self.inner.env, "MODEL", "default")),
            );
        }
        let inner = std::sync::Arc::make_mut(&mut self.inner);
        inner.values.extend(values);
        inner.observations.fill_from(&observations, &missing);
        inner.capture_diagnostics.append(&mut diagnostics);
        inner.capture_timings.append(&mut timings);
        for group in missing.iter() {
            inner.captured = inner.captured.clone().with(group);
        }
        // New values can change what an effective lookup resolves to; discard
        // any memoized effective map the same way `env_mut` does.
        inner.overrides = std::sync::OnceLock::new();
        // `environment` was rebuilt from the evidence bundle; the snapshot's
        // own env map (with overrides) is authoritative and is left as-is.
        drop(environment);
        true
    }

    /// Looks up a value from the backing store.
    pub fn get(&self, key: &str) -> Option<&serde_json::Value> {
        self.inner.values.get(key)
    }

    /// Classifies `ctx.<key>` against this snapshot's captured groups.
    ///
    /// A present value is the effective one (compose-time `AGENT`/`MODEL`
    /// overrides applied), matching [`Self::get_effective`].
    pub(crate) fn classify_ctx_key(&self, key: &str) -> super::checked::CtxLookupOutcome {
        use super::checked::CtxLookupOutcome;

        match CtxLookupOutcome::classify(
            key,
            |group| self.inner.captured.contains(group),
            |key| self.get_effective(key),
        ) {
            CtxLookupOutcome::ProjectionMissing { key, group: super::capture::ContextGroup::Document } => {
                let nonce_failure = self.inner.capture_diagnostics.iter().find_map(|diagnostic| match diagnostic {
                    super::ContextMergeDiagnostic::PartialRuntimeCapture { area, detail }
                        if *area == super::capture::NONCE_AREA =>
                    {
                        Some(detail.clone())
                    }
                    _ => None,
                });
                match nonce_failure {
                    Some(detail) => CtxLookupOutcome::NonceUnavailable { key, detail },
                    None => CtxLookupOutcome::ProjectionMissing {
                        key,
                        group: super::capture::ContextGroup::Document,
                    },
                }
            }
            outcome => outcome,
        }
    }

    /// Looks up a value after applying compose-time environment overrides.
    pub(crate) fn get_effective(&self, key: &str) -> Option<serde_json::Value> {
        self.effective_values().get(key).cloned()
    }

    /// Returns the full context as a JSON object.
    pub fn as_object(&self) -> serde_json::Value {
        serde_json::Value::Object(self.effective_values().clone())
    }

    /// Returns the `values` map with `AGENT`/`MODEL` env overrides applied,
    /// memoized once per context so repeated `ctx.*` lookups don't re-clone
    /// (and re-override) the entire map on every access.
    fn effective_values(&self) -> &serde_json::Map<String, serde_json::Value> {
        self.inner
            .overrides
            .get_or_init(|| self.values_with_env_agent_overrides())
    }

    /// Returns diagnostics from the capture phase.
    pub fn diagnostics(&self) -> &[super::ContextMergeDiagnostic] {
        &self.inner.capture_diagnostics
    }

    /// Returns per-group timings from the capture phase.
    ///
    /// Each entry is `(group_name, elapsed)`. Empty when no groups
    /// required I/O (e.g., DateTime-only capture).
    pub fn capture_timings(&self) -> &[(String, Duration)] {
        &self.inner.capture_timings
    }

    /// Iterates the exposed key names.
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.inner.values.keys().map(String::as_str)
    }

    /// Returns a mutable reference to the inner env map.
    ///
    /// Clones the `Arc` on write if shared. Use this to inject
    /// environment overrides before passing the context to
    /// [`ComposeOptions::new_with_context`].
    pub fn env_mut(&mut self) -> &mut HashMap<String, String> {
        let inner = std::sync::Arc::make_mut(&mut self.inner);
        // Mutating the env can change the AGENT/MODEL-derived overrides, so
        // discard any memoized effective map; it is rebuilt on next access.
        inner.overrides = std::sync::OnceLock::new();
        &mut inner.env
    }

    /// The resolved model supplied by a host for `ctx.model`.
    pub fn model_identity(&self) -> Option<&str> {
        self.inner.model_identity.as_deref()
    }

    /// Set the model identity independently of the captured environment.
    pub fn set_model_identity(&mut self, model: Option<String>) {
        let inner = std::sync::Arc::make_mut(&mut self.inner);
        inner.model_identity = model;
        inner.overrides = std::sync::OnceLock::new();
    }

    fn values_with_env_agent_overrides(&self) -> serde_json::Map<String, serde_json::Value> {
        let mut values = self.inner.values.clone();
        if let Some(agent) = normalized_env_value(&self.inner.env, "AGENT", "unknown") {
            values.insert(
                "agent".to_string(),
                serde_json::Value::String(agent),
            );
        }
        if let Some(model) = self.inner.model_identity.clone().or_else(|| normalized_env_value(&self.inner.env, "MODEL", "default")) {
            values.insert(
                "model".to_string(),
                serde_json::Value::String(model),
            );
        }
        values
    }

    /// Creates a context with fixed values for testing.
    ///
    /// Uses an empty environment to ensure deterministic test behavior.
    #[cfg(test)]
    pub fn fixed_for_testing() -> Self {
        let mut values = serde_json::Map::new();
        let fields = [
            ("now", "2024-06-15T10:30:00-07:00"),
            ("now_utc", "2024-06-15T17:30:00Z"),
            ("today", "2024-06-15"),
            ("yesterday", "2024-06-14"),
            ("tomorrow", "2024-06-16"),
            ("day", "Saturday"),
            ("day_abbr", "Sat"),
            ("year", "2024"),
            ("month", "06"),
            ("month_name", "June"),
            ("month_name_abbr", "Jun"),
        ];
        for (k, v) in &fields {
            values.insert((*k).to_string(), serde_json::Value::String(v.to_string()));
        }
        // A captured group projects every key it owns; the checked lookup
        // treats an omitted key as a malformed snapshot.
        for key in super::capture::ContextGroup::DateTime.projected_keys() {
            values.entry(key).or_insert(serde_json::Value::Null);
        }

        let get_str = |key: &str| -> String {
            values
                .get(key)
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        };

        Self {
            inner: std::sync::Arc::new(ComposeContextInner {
                anchor: PathBuf::new(),
                captured: ContextRequirements::from_groups([super::capture::ContextGroup::DateTime]),
                root: None,
                now: get_str("now"),
                now_utc: get_str("now_utc"),
                today: get_str("today"),
                yesterday: get_str("yesterday"),
                tomorrow: get_str("tomorrow"),
                day: get_str("day"),
                day_abbr: get_str("day_abbr"),
                year: get_str("year"),
                month: get_str("month"),
                month_name: get_str("month_name"),
                month_name_abbr: get_str("month_name_abbr"),
                env: HashMap::new(),
                model_identity: None,
                values,
                overrides: std::sync::OnceLock::new(),
                capture_diagnostics: Vec::new(),
                capture_timings: Vec::new(),
                observations: super::capture::CapturedObservations::default(),
                config_source: None,
            }),
        }
    }

    /// Returns a copy of [`fixed_for_testing`](Self::fixed_for_testing) with the
    /// given values inserted (or overwritten).
    ///
    /// Each inserted cataloged key marks its owning group captured, and that
    /// group's other keys project `null`, so the snapshot stays well formed.
    ///
    /// Lets a test build two contexts that differ only in a single value — e.g.
    /// a volatile `timestamp` — to prove the reference-graph identity is
    /// complete rather than reusing the compose-cache `context_hash`.
    #[cfg(test)]
    pub(crate) fn fixed_for_testing_with(
        extra: impl IntoIterator<Item = (&'static str, serde_json::Value)>,
    ) -> Self {
        let mut ctx = Self::fixed_for_testing();
        let inner = std::sync::Arc::make_mut(&mut ctx.inner);
        for (key, value) in extra {
            if let Some(group) = super::capture::ContextGroup::for_key(key)
                && !inner.captured.contains(group)
            {
                inner.captured = inner.captured.clone().with(group);
                for owned in group.projected_keys() {
                    inner.values.entry(owned).or_insert(serde_json::Value::Null);
                }
            }
            inner.values.insert(key.to_string(), value);
        }
        inner.overrides = std::sync::OnceLock::new();
        ctx
    }

    /// Returns this snapshot with `key` removed from the projection while its
    /// group stays captured: the malformed shape behind
    /// `ContextProjectionInvariant`.
    #[cfg(test)]
    pub(crate) fn with_projection_key_removed(mut self, key: &str) -> Self {
        let inner = std::sync::Arc::make_mut(&mut self.inner);
        inner.values.remove(key);
        inner.overrides = std::sync::OnceLock::new();
        self
    }
}

fn normalized_env_value(
    env: &HashMap<String, String>,
    key: &str,
    default: &str,
) -> Option<String> {
    env.get(key).map(|value| {
        let trimmed = value.trim_ascii();
        if trimmed.is_empty() {
            default.to_string()
        } else {
            trimmed.to_string()
        }
    })
}

/// The trimmed `key` env value (or `default`), as required by the Agent group.
fn env_agent_or(env: &HashMap<String, String>, key: &str, default: &str) -> String {
    normalized_env_value(env, key, default).unwrap_or_else(|| default.to_string())
}

#[cfg(test)]
mod evidence_tests {
    use super::*;
    use crate::markdown::compose::{ContextCaptureEvidence, ContextGroup, ContextRequirements};

    #[test]
    fn ambient_and_supplied_absence_populate_the_same_repository_values() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let content = "{{ ctx.repo_root }} {{ ctx.dirty_files }} {{ ctx.programming_language }}";
        let ambient = ComposeContext::capture_for_content(directory.path(), content);
        let supplied = ComposeContext::capture_for_content_with_evidence(
            directory.path(),
            content,
            &ContextCaptureEvidence::new(HashMap::new())
                .with_git(None)
                .with_repository(None, None)
                .with_file_changes(Vec::new())
                .with_languages(None),
        );

        for key in ["repo_root", "dirty_files", "programming_language"] {
            assert_eq!(ambient.get(key), supplied.get(key), "key: {key}");
        }
        assert!(supplied.diagnostics().is_empty());
    }

    #[test]
    fn missing_supplied_evidence_is_partial_and_never_falls_back() {
        let context = ComposeContext::capture_for_content_with_evidence(
            std::path::Path::new("does-not-need-to-exist"),
            "{{ ctx.os }}",
            &ContextCaptureEvidence::new(HashMap::new()),
        );

        assert_eq!(context.get("os"), Some(&serde_json::Value::Null));
        assert!(context.capture_timings().is_empty());
        assert!(context.diagnostics().iter().any(|diagnostic| matches!(
            diagnostic,
            super::super::ContextMergeDiagnostic::PartialRuntimeCapture { area: "os", .. }
        )));
    }

    #[test]
    fn unrequested_host_groups_need_no_host_evidence() {
        let requirements = ContextRequirements::for_content("ordinary markdown");
        assert!(requirements.contains(ContextGroup::DateTime));
        assert!(!requirements.contains(ContextGroup::Os));
        assert!(!requirements.contains(ContextGroup::Hardware));
        assert!(!requirements.contains(ContextGroup::Gpu));

        let context = ComposeContext::capture_with_evidence(
            std::path::Path::new("."),
            &requirements,
            &ContextCaptureEvidence::new(HashMap::new()),
        );
        assert!(!context.values().contains_key("os"));
        assert!(!context.values().contains_key("cpu_cores"));
        assert!(!context.values().contains_key("gpu"));
        assert!(context.diagnostics().is_empty());
    }

    #[test]
    #[serial_test::serial(supplied_environment)]
    fn supplied_environment_survives_process_environment_mutation() {
        let prior = std::env::var("AGENT").ok();
        let mut environment = HashMap::new();
        environment.insert("AGENT".to_string(), "captured-agent".to_string());
        let evidence = ContextCaptureEvidence::new(environment);

        unsafe { std::env::set_var("AGENT", "later-agent") };
        let context = ComposeContext::capture_for_content_with_evidence(
            std::path::Path::new("."),
            "{{ ctx.agent }}",
            &evidence,
        );
        unsafe {
            match prior {
                Some(value) => std::env::set_var("AGENT", value),
                None => std::env::remove_var("AGENT"),
            }
        }

        assert_eq!(context.env().get("AGENT").map(String::as_str), Some("captured-agent"));
        assert_eq!(
            context.get("agent"),
            Some(&serde_json::Value::String("captured-agent".to_string()))
        );
    }

    #[test]
    fn extension_populates_only_missing_groups_and_preserves_the_epoch() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let context = ComposeContext::capture_for_content(
            directory.path(),
            "{{ ctx.os }}",
        );
        assert!(context.capture_requirements().contains(ContextGroup::Os));
        assert!(!context.capture_requirements().contains(ContextGroup::Gpu));
        let original_now = context.now().to_string();
        let mut context = context;

        let mut environment = HashMap::new();
        environment.insert("AGENT".to_string(), "extension-agent".to_string());
        let evidence = ContextCaptureEvidence::new(environment).with_gpus(Vec::new());
        let required = ContextRequirements::for_content("{{ ctx.os }} {{ ctx.gpu }}");

        assert!(
            context.extend_with_evidence(&required, &evidence),
            "the gpu group was missing and must be populated"
        );
        assert!(context.capture_requirements().contains(ContextGroup::Gpu));
        assert_eq!(context.get("os"), context.get("os"));
        assert_eq!(context.now(), original_now);
        assert_eq!(
            context.anchor(),
            directory.path(),
            "extension must not re-anchor"
        );

        assert!(
            !context.extend_with_evidence(&required, &evidence),
            "a satisfied requirement set is a no-op"
        );
    }

    #[test]
    fn extension_keeps_installed_env_overrides_for_derived_identity() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let mut context =
            ComposeContext::capture_for_content(directory.path(), "{{ ctx.repo_root }}");
        let mut environment = HashMap::new();
        environment.insert("AGENT".to_string(), "launch-agent".to_string());
        let evidence = ContextCaptureEvidence::new(environment);
        context
            .env_mut()
            .insert("AGENT".to_string(), "override-agent".to_string());

        let required = ContextRequirements::for_content("{{ ctx.agent }}");
        assert!(context.extend_with_evidence(&required, &evidence));

        assert_eq!(
            context.get("agent"),
            Some(&serde_json::Value::String("override-agent".to_string())),
            "the snapshot env (with overrides) drives derived identity"
        );
    }
}

#[cfg(test)]
mod model_identity_tests {
    use super::ComposeContext;

    #[test]
    fn explicit_model_identity_survives_environment_updates() {
        let mut ctx = ComposeContext::fixed_for_testing();
        ctx.env_mut().insert("MODEL".into(), "captured".into());
        ctx.set_model_identity(Some("resolved".into()));
        assert_eq!(ctx.as_object()["model"], "resolved");
        assert_eq!(ctx.env().get("MODEL").unwrap(), "captured");
        let mut reread = ctx.clone();
        reread.env_mut().insert("MODEL".into(), "refresh".into());
        assert_eq!(reread.as_object()["model"], "resolved");
        reread.set_model_identity(None);
        assert_eq!(reread.as_object()["model"], "refresh");
    }
}
