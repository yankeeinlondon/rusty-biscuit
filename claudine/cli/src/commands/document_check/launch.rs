//! The launch settings a task's run reads from its prepared document: its
//! session mode (`interactive`), its timeouts (`timeout`, `step_timeout`,
//! `timeout_warn`, `step_timeout_warn`), and every other Claudine control
//! (`mode`, `exit_expressions`, `guard_settings`, `argv`, `description`,
//! the lifecycle events, …). The live launcher reads them from the prepared
//! composition (`build_execution_request`'s `prepared.selection_hints`, the
//! pipeline's, the harness's, and the runaway guards'
//! `prepared.effective_frontmatter`), so the check reads them from the
//! preview's preparation, the same values after interpolation, schema
//! defaults, `with:` values, and setters, and judges them with the same
//! functions: Claudine's schema verdict on a control
//! ([`composition::launch_control_refusal`]), the harness plan parser
//! ([`claudine::harness::check_harness_durations`]), the runaway guards'
//! frontmatter layer (`wrap/runaway_guard.rs::frontmatter_guard_layer`), and
//! the interactive-session refusals (`wrap/composition/interactivity.rs`).
//! When a preview fails, the stored-value verdict supplies defaults that
//! can be established without rendering and still judges settled controls.
//!
//! A value the run decides only at launch (one the preview left as
//! written, a `with:` value evaluated at the task's turn, a value a
//! lifecycle `set` writes, or a field rewritten before the document's reread)
//! is held out of every verdict, and a verdict that depends on it is not
//! checked.

use std::collections::BTreeMap;

use darkmatter::markdown::compose::passive::{Deferral, DeferredConstruct};

use super::*;

/// The launch keys a task's run reads from its prepared document.
const LAUNCH_KEYS: [&str; 5] = ["interactive", "timeout", "step_timeout", "timeout_warn", "step_timeout_warn"];

/// The harness keys among [`LAUNCH_KEYS`], in the order the harness parser
/// reads them.
const HARNESS_KEYS: [&str; 4] = ["timeout", "step_timeout", "timeout_warn", "step_timeout_warn"];

/// The runaway guards' frontmatter keys, in the order the launch reads them.
const GUARD_KEYS: [&str; 2] = ["exit_expressions", "guard_settings"];

/// The controls decided before the document's own `initialize` runs, which
/// keep their original verdict; provider selection judges them, so the
/// launch verdict here does not.
const EARLY_KEYS: [&str; 2] = ["agent", "model"];

/// What a task launches with, as far as the check knows it.
pub(super) struct LaunchValues {
    /// The frontmatter the run reads its launch settings from.
    frontmatter: Map<String, Value>,
    /// The session-mode hint from prepared or independently known values.
    interactive: Option<bool>,
    /// Each control whose value is known only at launch, with why.
    late: BTreeMap<String, String>,
    /// The late Claudine controls, beyond [`LAUNCH_KEYS`], that no other row
    /// reports as not checked, with why.
    unchecked: Vec<(String, String)>,
    /// Claudine's schema refusals of known controls, one per top-level
    /// key, from the run's post-shell verdict or from the stored-value
    /// verdict if preview failed.
    refusals: Vec<(String, CompositionError)>,
}

impl LaunchValues {
    /// Why `key` is known only at launch, when it is.
    pub(super) fn late(&self, key: &str) -> Option<&str> {
        self.late.get(key).map(String::as_str)
    }

    pub(super) fn interactive(&self) -> Option<bool> {
        self.interactive
    }

    /// A failed schema preparation cannot establish the absence of a
    /// default. Keep explicit literals as independent evidence.
    fn defer_unavailable_defaults(&mut self) {
        for key in LAUNCH_KEYS {
            if self.frontmatter.get(key).is_none_or(Value::is_null) {
                self.late.entry(key.to_owned())
                    .or_insert_with(|| "the launch schema could not establish the effective value".to_string());
            }
        }
    }
}

impl Check {
    /// The launch values of `task`: from its preview's preparation
    /// (`prepared`, with the deferrals that preparation recorded), else
    /// from its document under its `with:` values and the setters, where a
    /// templated value is known only when the prompt composes.
    pub(super) fn launch_values(
        &self,
        task: &PromptTask<'_>,
        prepared: Option<(&composition::PreparedComposition, &[Deferral])>,
    ) -> LaunchValues {
        // What the author wrote, under the task's `with:` values and the
        // setters, as the launch's verdict reads its lifecycle flags.
        let mut authored: Map<String, Value> =
            task.prompt.markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect();
        for (key, value) in task.with_evaluated.iter().chain(self.setters.iter()) {
            authored.insert(key.clone(), value.clone());
        }
        let frontmatter = match prepared {
            // A composed frontmatter is always a mapping.
            Some((prepared, _)) => prepared.effective_frontmatter.as_object().cloned().unwrap_or_default(),
            None => authored.clone(),
        };
        let deferrals = prepared.map(|(_, deferrals)| deferrals);
        let mut candidates: std::collections::BTreeSet<&str> = LAUNCH_KEYS.into_iter().collect();
        candidates.extend(frontmatter.keys().map(String::as_str));
        candidates.extend(task.written.iter().chain(task.with_late.iter()).map(String::as_str));
        candidates.extend(deferrals.into_iter().flatten().filter_map(|deferral| deferral.key.as_deref()));
        let mut late = BTreeMap::new();
        let session = self.turn_session(task);
        for key in candidates.into_iter().filter(|key| !EARLY_KEYS.contains(key)) {
            if let Some(reason) = self.late_reason(task, &session, key, &frontmatter, deferrals) {
                late.insert(key.to_string(), reason);
            }
        }
        let interactive = prepared.and_then(|(prepared, _)| prepared.selection_hints.interactive);
        let (unchecked, refusals) = match prepared {
            Some((prepared, deferrals)) => {
                // A value the preview left as written has its own row.
                let unchecked = late
                    .iter()
                    .filter(|(key, _)| !LAUNCH_KEYS.contains(&key.as_str()) && !deferred(key, deferrals))
                    .filter(|(key, _)| composition::is_launch_control(prepared, key))
                    .map(|(key, reason)| (key.clone(), reason.clone()))
                    .collect();
                let authored = Value::Object(authored);
                // Provider selection judges `agent` and `model`, from the
                // values it reads.
                let judged = |key: &str| !late.contains_key(key) && !EARLY_KEYS.contains(&key);
                let refusals = match composition::launch_control_refusal(prepared, &authored, judged) {
                    // One row per refused control, each located at its own key.
                    Some(CompositionError::SchemaValidation { problems, .. }) => {
                        let mut keys: Vec<String> = problems.iter().filter_map(|path| top_level_key(path)).collect();
                        keys.dedup();
                        keys.into_iter()
                            .filter_map(|key| {
                                composition::launch_control_refusal(prepared, &authored, |name| name == key)
                                    .map(|refusal| (key, refusal))
                            })
                            .collect()
                    }
                    Some(error) => vec![(String::new(), error)],
                    None => Vec::new(),
                };
                (unchecked, refusals)
            }
            None => (Vec::new(), Vec::new()),
        };
        LaunchValues { frontmatter, interactive, late, unchecked, refusals }
    }

    /// Why the launch key `key` of `task` is known only at launch: a caller
    /// setter is always known; a `with:` value evaluated at the task's
    /// turn, a value written to the document before its reread, and a value a lifecycle `set`
    /// writes are not; nor, prepared, one the preview left as written, or,
    /// unprepared, a templated one.
    fn late_reason(
        &self,
        task: &PromptTask<'_>,
        session: &PassiveSession,
        key: &str,
        frontmatter: &Map<String, Value>,
        deferrals: Option<&[Deferral]>,
    ) -> Option<String> {
        self.runtime_late_reason(task, session, key).or_else(|| match deferrals {
            Some(deferrals) => deferrals
                .iter()
                .find(|deferral| is_deferral_of(deferral, key))
                .map(|deferral| deferral.reason.describe()),
            None => {
                let templated = frontmatter
                    .get(key)
                    .and_then(Value::as_str)
                    .is_some_and(darkmatter::markdown::literal_token::holds_pending_syntax)
                    && (!task.with_evaluated.contains_key(key) || self.setters.contains_key(key));
                templated.then(|| RENDER_PENDING.to_string())
            }
        })
    }

    /// Why an earlier lifecycle or task write makes even an authored literal
    /// stale. A caller value has higher precedence than a file rewrite, but
    /// not than a `set` a looping root composes with.
    fn runtime_late_reason(&self, task: &PromptTask<'_>, session: &PassiveSession, key: &str) -> Option<String> {
        if self.setters.contains_key(key) && !self.root_initialize.replaces_caller_value(key) {
            return None;
        }
        if task.with_late.iter().any(|late| late == key) {
            return Some(format!("known only at launch: the task's `with: {key}` is evaluated at its turn"));
        }
        if !task.with_evaluated.contains_key(key)
            && let Some(reason) = session.rewritten_field(&task.prompt.resolved_path, key)
        {
            return Some(reason.describe());
        }
        task.written.iter().any(|written| written == key)
            .then(|| DeferralReason::WrittenAtLaunch { name: key.to_string() }.describe())
    }

    /// The launch checks of `task` that read its prepared document: the
    /// interactive-session refusals, the provider arguments, the model
    /// requirement, and the timeouts. Made after the preview, from the
    /// values it prepared ([`Self::launch_values`] recorded there), or from
    /// the document when it was not prepared.
    pub(super) fn check_launch(&mut self, task: &PromptTask<'_>) {
        if self.purpose == Purpose::Advisory {
            return;
        }
        let launch = match self.prepared_launch.remove(&task.subject) {
            Some(launch) => launch,
            None => {
                let mut launch = self.launch_values(task, None);
                self.check_authored_controls(task, &mut launch);
                if let Some(value) = launch.frontmatter.get("interactive") {
                    match composition::parse_interactive_hint(value) {
                        Ok(interactive) => launch.interactive = interactive,
                        Err(_) => {
                            launch.late.entry("interactive".to_string())
                                .or_insert_with(|| "the document has no usable interactive value".to_string());
                        }
                    }
                }
                launch
            }
        };
        let target = self.selected.remove(&task.subject);
        let mut refused = self.check_controls(task, &launch);
        if let Some((id, document)) = &self.owner_blocked
            && *document == task.prompt.resolved_path
            && let Some(properties) = self.owner_schema_fields.get(id)
        {
            refused.extend(HARNESS_KEYS.into_iter().chain(GUARD_KEYS).filter(|key| {
                !task.with_evaluated.contains_key(*key) && !task.with_late.iter().any(|late| late == key)
                    && properties.iter().any(|property| property.strip_prefix('/') == Some(key))
            }).map(str::to_owned));
        }
        self.check_guards(task, &launch, &refused);
        let durations = self.check_timeouts(task, &launch, &refused);
        self.check_interactive_session(task, target.as_ref().map(|target| target.provider), &launch, &durations);
        if let Some(target) = &target {
            self.check_provider_tail(task, target.provider, &launch);
            self.check_model(task, target, &launch);
        }
    }

    /// Apply the stored validator's defaults beside failed rendering.
    /// A failed owner verdict can already have reported the schema without
    /// obscuring a valid default for an unrelated property.
    fn check_authored_controls(&mut self, task: &PromptTask<'_>, launch: &mut LaunchValues) {
        let path = &task.prompt.resolved_path;
        // The prompt's own `initialize` runs after the launch controls are
        // loaded, so only a rewrite declared before the task's turn counts.
        if self.turn_session(task).rewrites_unknown_keys(path) {
            // The fallback values already carry the same rewrite evidence
            // as the preview and must wait for the reread.
            return;
        }
        if self.owner_blocked.as_ref().is_some_and(|(id, _)| self.configuration_blocks(*id))
            || self.schema_reported.contains(&(task.subject, path.clone()))
        {
            launch.defer_unavailable_defaults();
            self.not_checked(task.subject, "launch controls", "the launch schema could not be prepared", None);
            return;
        }
        let session = self.turn_session(task);
        let Some(options) = self.passive_prepare_options(task, session.clone(), false) else {
            launch.defer_unavailable_defaults();
            return;
        };
        let unreported = |key: &str| {
            !EARLY_KEYS.contains(&key)
                && !self.hint_refused.iter().any(|(subject, held)| *subject == task.subject && *held == key)
        };
        let value_keys: Vec<_> = LAUNCH_KEYS.into_iter().chain(GUARD_KEYS).collect();
        let Ok(controls) = composition::authored_launch_controls(
            task.prompt, &options, composition::SchemaUse::Prompt, &value_keys, |key| self.runtime_late_reason(task, &session, key).is_none(),
        ) else {
            self.not_checked(task.subject, "launch controls", "the launch schema could not be prepared", None);
            launch.defer_unavailable_defaults();
            return;
        };
        let refused_by_owner = self.owner_blocked.as_ref().is_some_and(|(_, document)| document == path);
        if !refused_by_owner {
            launch.refusals = controls.refusals.into_iter().filter(|(key, _)| unreported(key)).collect();
        }
        let mut values: indexmap::IndexMap<_, _> = value_keys.into_iter()
            .filter_map(|key| launch.frontmatter.get(key).map(|value| (key.to_owned(), value.clone())))
            .collect();
        for applied in controls.defaults {
            let key = &applied.path.segments()[0];
            if launch.late(key).is_none()
                && simplified_schema::property_path::set_at(&mut values, &applied.path, applied.value).is_err()
            {
                launch.late.insert(key.clone(), RENDER_PENDING.to_string());
            }
        }
        launch.frontmatter.extend(values);
        // Prompt preparation owns interpolation of `prompt:`.
        for key in controls.pending.into_iter().filter(|key| key != "prompt" && unreported(key)) {
            let reason = launch.late.entry(key.clone()).or_insert_with(|| RENDER_PENDING.to_string());
            if !LAUNCH_KEYS.contains(&key.as_str()) && !launch.refusals.iter().any(|(refused, _)| refused == &key) {
                launch.unchecked.push((key, reason.clone()));
            }
        }
        if controls.defaults_unavailable {
            launch.defer_unavailable_defaults();
            self.not_checked(task.subject, "launch controls", "schema defaults could not be applied", None);
        }
    }

    /// Claudine's schema verdict on each known control, as the run's
    /// early or post-shell schema judges it, each refusal located
    /// at its key, and a `not checked` row for each late control no other
    /// row covers. Returns the refused keys.
    fn check_controls(&mut self, task: &PromptTask<'_>, launch: &LaunchValues) -> Vec<String> {
        for (key, reason) in &launch.unchecked {
            self.not_checked(task.subject, &format!("launch control `{key}`"), reason, None);
        }
        for (key, refusal) in &launch.refusals {
            if self.report_repeated_body_schema(task, refusal, false) {
                continue;
            }
            let located = match refusal {
                CompositionError::SchemaValidation { problems, .. } => problems.first().map(|path| pointer_property(path)),
                _ => None,
            };
            let hint = if HARNESS_KEYS.contains(&key.as_str()) {
                TIMEOUT_HINT.to_string()
            } else {
                format!("write `{key}` as its schema declares it; the run refuses it before it launches")
            };
            self.push_launch_error(task, refusal, located.as_deref().map(|property| (Some(property), key.as_str())), &hint);
        }
        launch.refusals.iter().map(|(key, _)| key.clone()).collect()
    }

    /// The runaway guards' frontmatter layer, as the run reads it before it
    /// launches: each known `exit_expressions` or `guard_settings` value the
    /// schema did not already refuse (`refused`), judged alone so its
    /// refusal is located at its key.
    fn check_guards(&mut self, task: &PromptTask<'_>, launch: &LaunchValues, refused: &[String]) {
        for key in GUARD_KEYS {
            if launch.late(key).is_some() || refused.iter().any(|refused| refused == key) {
                continue;
            }
            let Some(value) = launch.frontmatter.get(key) else { continue };
            let alone = Map::from_iter([(key.to_string(), value.clone())]);
            if let Err(error) = crate::commands::wrap::runaway_guard::frontmatter_guard_layer(&alone) {
                let hint = format!("fix `{key}`: every rule needs a pattern, a known agent in its `scope`, and a regex that compiles");
                self.push_launch_error(task, &error, Some((None, key)), &hint);
            }
        }
    }

    /// Check the known, schema-accepted durations. Valid hard timeouts
    /// remain evidence for an interactive conflict after other refusals.
    fn check_timeouts(
        &mut self,
        task: &PromptTask<'_>,
        launch: &LaunchValues,
        refused: &[String],
    ) -> claudine::harness::HarnessDurationChecks {
        let late: Vec<(&str, &str)> =
            HARNESS_KEYS.into_iter().filter_map(|key| launch.late(key).map(|reason| (key, reason))).collect();
        if let Some((key, reason)) = late.first() {
            let check = if late.len() == 1 { format!("timeout `{key}`") } else { "timeouts".to_string() };
            self.not_checked(task.subject, &check, reason, None);
        }
        let known = HARNESS_KEYS.into_iter()
            .filter(|key| launch.late(key).is_none() && !refused.iter().any(|refused| refused == key))
            .filter_map(|key| launch.frontmatter.get(key).map(|value| (key.to_string(), value.clone())))
            .collect();
        let checks = claudine::harness::check_harness_durations(&known, &task.prompt.resolved_path);
        for (key, error) in &checks.refusals {
            self.push_launch_error(task, error, Some((Some(key), key)), TIMEOUT_HINT);
        }
        checks
    }

    /// A refusal identifying an individual value can locate that value. A
    /// reader rejecting a whole setting identifies only its authored key.
    fn push_launch_error<E>(&mut self, task: &PromptTask<'_>, error: &E, at: Option<(Option<&str>, &str)>, hint: &str)
    where
        E: claudine::diagnostics::Diagnostic + std::error::Error + 'static,
    {
        let path = &task.prompt.resolved_path;
        // The run's message leads with the document's path, which the row's
        // source already names.
        let message = error.to_string();
        let message = message.strip_prefix(&format!("{}: ", path.display())).map_or(message.clone(), str::to_string);
        let source = match at {
            Some((_, key)) if self.setters.contains_key(key) => DiagnosticSource::file_only(None),
            Some((field, key)) if task.with_evaluated.contains_key(key) => self.with_field_source(task, key, field.is_some())
                .unwrap_or_else(|| DiagnosticSource::file_only(Some(task.task_path.clone()))),
            // A value written empty (`timeout:`) has no span of its own:
            // its key is where it is written.
            Some((None, key)) => self.locate_in(path, key, None, false),
            Some((Some(property), key)) => [(property, true), (key, true), (key, false)]
                .into_iter()
                .map(|(property, value)| self.locate_in(path, property, None, value))
                .find(|source| source.line.is_some())
                .unwrap_or_else(|| DiagnosticSource::file_only(Some(path.clone()))),
            None => DiagnosticSource::file_only(Some(path.clone())),
        };
        let mut finding = Diagnostic::actionable(error.code(), Severity::Error, message, hint)
            .with_source(source)
            .with_trail(task.trail.clone());
        if let Some((_, key)) = at
            && self.setters.contains_key(key)
        {
            finding = finding.with_note(format!("`{key}` was supplied by the caller"));
        }
        if let Some(occurrence) = claudine::diagnostics::user_events::selected(error) {
            // The supplier travels as the typed `via` its template words.
            let caller = at.is_some_and(|(_, key)| self.setters.contains_key(key))
                && occurrence.facts().detail().get("via").is_none()
                && darkmatter::user_events::document::declares_detail(occurrence.facts().classification.as_str(), "via");
            finding.event = if caller {
                occurrence.with_detail_fields(serde_json::json!({"via": "caller"}).as_object().expect("typed supplier").clone())
            } else {
                occurrence
            }.into();
        }
        darkmatter::user_events::document::refresh(&mut finding);
        self.push_row(task.subject, finding);
    }

    /// Where a finding about the effective value of top-level `key` of `file`
    /// is when the run supplied that value: a caller setter has no place in a
    /// document (the file alone), and `task`'s `with:` value is at its own
    /// token, else its task file. `None` when the document wrote the value,
    /// whose position the caller may then read from `file`; reading it there
    /// for a supplied key would cite the value the supplier displaced.
    pub(super) fn supplied_value_source(
        &self, file: &Path, key: &str, task: Option<&PromptTask<'_>>,
    ) -> Option<DiagnosticSource> {
        if self.setters.contains_key(key) {
            return Some(DiagnosticSource::file_only(Some(file.to_path_buf())));
        }
        let task = task.filter(|task| task.with_evaluated.contains_key(key))?;
        Some(self.with_field_source(task, key, true)
            .unwrap_or_else(|| DiagnosticSource::file_only(Some(task.task_path.clone()))))
    }

    /// The token that supplied a task's `with:` setting, when the mapping
    /// has an authored address.
    pub(super) fn with_field_source(&self, task: &PromptTask<'_>, key: &str, value: bool) -> Option<DiagnosticSource> {
        let (file, path) = task.with_source.as_ref()?;
        let mut field = path.clone();
        field.push(YamlPathSegment::Key(key.to_string()));
        let source = self.locate_path(file, &field, value);
        Some(if value && source.line.is_none() { self.locate_path(file, &field, false) } else { source })
    }
}

/// The hint of a timeout the launch refuses.
const TIMEOUT_HINT: &str = "write the timeout as a positive duration such as `30s` or `5m`, each warning below its timeout";
const RENDER_PENDING: &str = "known only when the prompt composes";

/// Whether `deferral` left the frontmatter value of `key` for launch.
fn is_deferral_of(deferral: &Deferral, key: &str) -> bool {
    matches!(deferral.construct, DeferredConstruct::FrontmatterValue | DeferredConstruct::SchemaCheck)
        && deferral.key.as_deref() == Some(key)
}

/// Whether the preview left the frontmatter value of `key` for launch, which
/// its own `not checked` row reports.
fn deferred(key: &str, deferrals: &[Deferral]) -> bool {
    deferrals.iter().any(|deferral| is_deferral_of(deferral, key))
}

/// The top-level key a JSON pointer names (`/exit_expressions/1` →
/// `exit_expressions`).
fn top_level_key(pointer: &str) -> Option<String> {
    let first = pointer.strip_prefix('/')?.split('/').next().filter(|first| !first.is_empty())?;
    Some(first.replace("~1", "/").replace("~0", "~"))
}

/// The property path of a JSON pointer, as [`Check::locate_in`] reads one:
/// `/exit_expressions/1/kind` → `exit_expressions[1].kind`.
pub(super) fn pointer_property(pointer: &str) -> String {
    let mut property = String::new();
    for segment in pointer.trim_start_matches('/').split('/').filter(|segment| !segment.is_empty()) {
        let segment = segment.replace("~1", "/").replace("~0", "~");
        if !property.is_empty() && segment.bytes().all(|byte| byte.is_ascii_digit()) {
            property.push_str(&format!("[{segment}]"));
        } else {
            if !property.is_empty() {
                property.push('.');
            }
            property.push_str(&segment);
        }
    }
    property
}
