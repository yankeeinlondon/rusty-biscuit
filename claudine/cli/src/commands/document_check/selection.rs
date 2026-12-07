//! The provider and model checks, decided by the selectors a real run uses:
//! `wrap/composition/target.rs::decide_target` for `compose` and
//! `inline-compose`, and `wrap/sequence/providers.rs::select_traced` for a
//! sequence task. Each selector records the sources it consulted, which the
//! provider finding lists as its chain. Nothing here asks, refreshes a
//! catalog, or starts a process: the installed providers come from the
//! read-only `PATH` snapshot, and the configuration from the passive load.

use claudine::composition::sequence::preflight::TaskIdentity;
use claudine::composition::sequence::preflight::providers::{HintLayer, HintState, LaunchDecision, ProviderPrediction};
use claudine::composition::{
    AgentResolutionState, EffectiveSelectionHints, InstalledProviderSnapshot, ResolvedExecutionTarget,
    ResolvedSessionInteractivity, SequenceTaskProviderProblem,
};
use claudine::diagnostics::Diagnostic as _;
use claudine::model_catalog::ModelCatalogService;

use super::launch::LaunchValues;
use super::*;
use crate::commands::wrap::composition::{ModelResolveMode, TargetDecision, TargetInputs, decide_target, interactivity};
use crate::commands::wrap::selection_trace::{LinkState, SelectionTrace};
use crate::commands::wrap::sequence::providers::{
    self as sequence_providers, OwnHints, SelectionInputs, SelectionSite, TaskTarget,
};

/// Where a prompt task's own provider hints come from.
pub(super) enum TaskHints {
    /// `compose`/`inline-compose`: the document's frontmatter under the
    /// caller's setters.
    Document,
    /// A sequence `prompt:` task: the walk's prediction, the enclosing
    /// sequence documents' hints that name an `agent`, and every enclosing
    /// sequence document, nearest first.
    Task {
        prediction: Option<Box<ProviderPrediction>>,
        enclosing: Vec<(PathBuf, EffectiveSelectionHints)>,
        consulted: Vec<PathBuf>,
    },
    /// A body step's sequence-scoped launch hints.
    Body(Box<OwnHints>),
}

/// The selection observations every task shares: built once per check.
pub(super) struct SelectionEnv {
    snapshot: InstalledProviderSnapshot,
    catalog: ModelCatalogService,
    favorite: Option<Provider>,
}

impl SelectionEnv {
    pub(super) fn observe(excluded: &std::collections::BTreeSet<Provider>, config: Option<&claudine::config::claudine_config::ClaudineConfig>) -> Self {
        let clients = sniff::programs::InstalledAiClients::new();
        let installed = composition::detect_installed_providers(&clients);
        let snapshot = composition::build_installed_snapshot(&installed, excluded, &clients);
        let catalog = match config {
            Some(config) => ModelCatalogService::with_overrides(config.models.clone()),
            None => ModelCatalogService::new(),
        };
        Self { snapshot, catalog, favorite: config.and_then(|config| config.preferred_agent) }
    }
}

/// A task's session mode.
pub(super) enum SessionMode {
    /// Decided before the run.
    Known(ResolvedSessionInteractivity),
    /// Decided when the task launches, for this reason.
    AtLaunch(String),
}

/// How a task's provider was decided.
enum Selected {
    /// The provider it launches.
    Provider(ResolvedExecutionTarget),
    /// Decided when the task runs, for this reason.
    AtLaunch(String),
    /// No provider: the finding is recorded.
    None,
}

/// What a real run does where the dry run found no provider.
#[derive(Clone, Copy)]
enum RealRun {
    /// An interactive run opens the picker, on `favorite` when one is configured.
    AsksToChoose { favorite: Option<Provider> },
    FailsNonInteractive,
    FailsBeforeTasks,
}

impl RealRun {
    /// The `detail.real_run` token of the finding's event.
    fn token(self) -> &'static str {
        match self {
            Self::AsksToChoose { .. } => "asks_to_choose",
            Self::FailsNonInteractive => "fails_non_interactive",
            Self::FailsBeforeTasks => "fails_before_tasks",
        }
    }

    fn phrase(self) -> String {
        match self {
            Self::AsksToChoose { favorite: Some(favorite) } => {
                format!("an interactive run asks you to choose; the picker defaults to the configured `preferred_agent` ({favorite})")
            }
            Self::AsksToChoose { favorite: None } => "an interactive run asks you to choose".to_string(),
            Self::FailsNonInteractive => "a non-interactive run fails here".to_string(),
            Self::FailsBeforeTasks => "the run fails before any task starts".to_string(),
        }
    }
}

impl Check {
    /// The provider check of one task, decided as its real run would decide
    /// it. A provider known only at launch leaves the model requirement
    /// unchecked for the same reason; a chosen one is kept for the launch
    /// checks made from the prepared document ([`Self::check_launch`]).
    pub(super) fn check_provider_and_model(&mut self, task: &PromptTask<'_>) {
        let selected = match &task.selection {
            TaskHints::Document => self.select_document(task),
            TaskHints::Task { .. } | TaskHints::Body(_) => self.select_sequence_task(task),
        };
        let identity = match &selected {
            Selected::Provider(target) => LaunchIdentity::Known(target.clone()),
            Selected::AtLaunch(_) | Selected::None => LaunchIdentity::AtLaunch,
        };
        self.identities.insert(task.subject, identity);
        match selected {
            Selected::Provider(target) => {
                self.selected.insert(task.subject, target);
            }
            Selected::AtLaunch(reason) => {
                self.not_checked(task.subject, "provider", &reason, None);
                self.not_checked(task.subject, "model requirement", &reason, None);
            }
            Selected::None => {
                self.not_checked(task.subject, "model requirement", "no provider", None);
            }
        }
    }

    fn select_document(&mut self, task: &PromptTask<'_>) -> Selected {
        let Some(hints) = self.document_hints(task) else { return Selected::None };
        let environment = self.environment();
        self.selection_env();
        let env = self.selection_env.as_ref().expect("observed above");
        let inputs = TargetInputs {
            hints: &hints,
            snapshot: &env.snapshot,
            favorite: env.favorite,
            cli_model: None,
            catalog: &env.catalog,
            source_path: &task.prompt.resolved_path,
            is_tty: self.stderr_is_tty && !self.shared.silent,
            mode: ModelResolveMode::PASSIVE,
            environment: &environment,
        };
        let mut trace = SelectionTrace::default();
        let decision = decide_target(&inputs, &mut trace);
        let favorite = env.favorite;
        match decision {
            TargetDecision::Chosen(target) => self.installed(task, target, &trace),
            TargetDecision::Picker(state) => {
                self.push_unresolved(task, &state, &trace, Severity::Warning, RealRun::AsksToChoose { favorite }, None);
                Selected::None
            }
            TargetDecision::Refused(_) => {
                let state = classify_after_trace(&hints, &self.selection_env().snapshot);
                self.push_unresolved(task, &state, &trace, Severity::Error, RealRun::FailsNonInteractive, None);
                Selected::None
            }
        }
    }

    fn select_sequence_task(&mut self, task: &PromptTask<'_>) -> Selected {
        let own = match &task.selection {
            TaskHints::Task { prediction: Some(prediction), .. } => OwnHints::Task(prediction.as_ref().clone()),
            TaskHints::Task { prediction: None, .. } => {
                self.not_checked(task.subject, "provider", "the task's `agent` could not be predicted", None);
                return Selected::None;
            }
            TaskHints::Body(own)
                if let OwnHints::BodyEmptyAgentList(path) = own.as_ref()
                    && let Some((blocker, document)) = &self.owner_blocked
                    && document == path
                    && self.owner_schema_fields.get(blocker).is_some_and(|fields| fields.iter().any(|field| field == "/agent")) =>
            {
                // The owner already reported the empty agent list at its
                // source. Selecting an outer provider would hide that refusal.
                self.not_checked(task.subject, "provider", "the sequence document's agent failed its schema check", Some(*blocker));
                return Selected::None;
            }
            TaskHints::Body(own) => own.as_ref().clone(),
            TaskHints::Document => unreachable!("a document has no sequence site"),
        };
        let (enclosing, consulted) = match &task.selection {
            TaskHints::Task { enclosing, consulted, .. } => (enclosing.clone(), consulted.clone()),
            _ => (Vec::new(), Vec::new()),
        };
        let site = SelectionSite {
            identity: TaskIdentity::default(),
            step: 0,
            name: task.label.clone(),
            label: task.label.clone(),
            task_path: task.task_path.clone(),
            prompt: Some(task.prompt.resolved_path.clone()),
            containers: Vec::new(),
            own,
            enclosing,
            consulted,
        };
        let environment = self.environment();
        self.selection_env();
        let env = self.selection_env.as_ref().expect("observed above");
        let inputs = SelectionInputs {
            snapshot: &env.snapshot,
            catalog: &env.catalog,
            cli_model: None,
            favorite: env.favorite,
            environment: &environment,
            silent: true,
        };
        let (result, mut trace) = sequence_providers::select_traced(&site, &inputs);
        if task.step_agent.is_some() {
            trace.refer("with.agent", "agent");
        }
        match result {
            Ok(TaskTarget::Own(target) | TaskTarget::Fallback(target)) => self.installed(task, target, &trace),
            Ok(TaskTarget::AtLaunch(_)) => Selected::AtLaunch(
                launch_reason(task, "agent").unwrap_or_else(|| "the task's `agent` is decided when it runs".to_string()),
            ),
            Ok(TaskTarget::Unresolved { state, .. }) => {
                // A sequence reviews every unresolved task on a terminal
                // (`review::needs_review`) and fails without one.
                if self.stderr_is_tty && !self.shared.silent {
                    self.push_unresolved(task, &state, &trace, Severity::Warning, RealRun::AsksToChoose { favorite: None }, None);
                } else {
                    self.push_unresolved(task, &state, &trace, Severity::Error, RealRun::FailsNonInteractive, None);
                }
                Selected::None
            }
            Err(error) => {
                // An unusable own hint fails the real run before any task
                // starts, on a terminal too.
                if let CompositionError::SequenceTaskProviderSelection { property, .. } = &error
                    && (property == "agent" || property.ends_with(".agent"))
                {
                    self.agent_reported.insert(task.subject);
                }
                // The run stops at this selection: the preview's read of the
                // composed `model` is not a second row for it.
                if let CompositionError::SequenceTaskProviderSelection { problem, .. } = &error
                    && let SequenceTaskProviderProblem::WrongType { key, .. } = problem.as_ref()
                {
                    self.hint_refused.insert((task.subject, key));
                }
                if let CompositionError::SequenceTaskProviderSelection { hint_path, property, problem, .. } = &error
                    && let SequenceTaskProviderProblem::Unresolvable { state, .. } = problem.as_ref()
                {
                    let source = self.provider_hint_source(task, hint_path, property);
                    self.push_unresolved(task, state, &trace, Severity::Error, RealRun::FailsBeforeTasks, source);
                } else {
                    let code = claudine::diagnostics::as_diagnostic(&error).map_or(INTERNAL_BUG, |known| known.code());
                    let (message, remedy, source) = match &error {
                        CompositionError::SequenceTaskProviderSelection { hint_path, property, problem, .. } => {
                            let key = property.rsplit('.').next().unwrap_or(property);
                            let setting = if key == "model" { "model" } else { "provider" };
                            let message = format!("cannot select a {setting} from `{key}` because {problem}");
                            (message, Some(problem.remedy().to_string()), self.provider_hint_source(task, hint_path, property))
                        }
                        _ => (error.to_string(), None, None),
                    };
                    let mut finding = Diagnostic::projected(code, Severity::Error, message, remedy)
                        .with_trail(task.trail.clone());
                    if let Some(source) = source {
                        finding = finding.with_source(source);
                    }
                    for line in trace.lines() {
                        finding = finding.with_note(line);
                    }
                    error.attach_user_event(&mut finding);
                    // The classified entry words the trace from `consulted`.
                    if let Some(event) = finding.event.occurrence()
                        && darkmatter::user_events::document::declares_detail(event.facts().classification.as_str(), "consulted")
                    {
                        let consulted = trace.facts();
                        if !consulted.is_empty() {
                            let fields = serde_json::json!({"consulted": consulted});
                            finding.event = event.with_detail_fields(fields.as_object().expect("typed selection trace").clone()).into();
                        }
                    }
                    self.sink.push(task.subject, finding);
                }
                Selected::None
            }
        }
    }

    fn provider_hint_source(&self, task: &PromptTask<'_>, file: &Path, property: &str) -> Option<DiagnosticSource> {
        let layer = match &task.selection {
            TaskHints::Task { prediction: Some(prediction), .. } => [&prediction.agent, &prediction.model]
                .into_iter().find_map(|state| {
                    let source = match state {
                        HintState::Absent => return None,
                        HintState::Static { source, .. } | HintState::DecidedAtLaunch { source, .. }
                        | HintState::Failed { source, .. } | HintState::Circular { source, .. }
                        | HintState::EmptyAgentList { source } => source,
                    };
                    (source.source_path == file && source.property == property).then_some(source.layer)
                }),
            _ => None,
        };
        match layer {
            Some(HintLayer::With) => self.with_field_source(task, property.rsplit('.').next()?, true)
                .or_else(|| Some(DiagnosticSource::file_only(Some(file.to_path_buf())))),
            Some(HintLayer::CallerSetter) => None,
            _ => Some(self.locate_in(file, property, None, true)),
        }
    }

    /// Complete a chosen target using the same passive config lookup as launch.
    fn installed(&mut self, task: &PromptTask<'_>, mut target: ResolvedExecutionTarget, trace: &SelectionTrace) -> Selected {
        let runnable = self.selection_env.as_ref().is_some_and(|env| env.snapshot.runnable.contains(&target.provider));
        if runnable {
            if target.model.is_none()
                && launch_reason(task, "model").is_none()
                && ["$schema", "default-values"].iter().any(|key| task.prompt.markdown.frontmatter().as_map().contains_key(*key))
                && let Some(options) = self.passive_prepare_options(task, self.session(), false)
                && let Some(hints) = composition::read_selection_hints(task.prompt, &options, task.mode)
            {
                let env = self.selection_env.as_ref().expect("provider was selected");
                (target.model, target.model_reason) = crate::commands::wrap::composition::resolve_document_model(
                    &env.catalog, target.provider, &hints, None, ModelResolveMode::PASSIVE, &self.environment(),
                );
            }
            if let Some(invocation) = &self.invocation {
                let source = invocation.derive_composition_source(task.prompt).ok();
                let workspace = invocation.launch_workspace_context(source.as_ref().and_then(|source| source.repository_root()));
                let interactive = task.with_evaluated.get("interactive")
                    .or_else(|| task.prompt.markdown.frontmatter().as_map().get("interactive"))
                    .and_then(Value::as_bool);
                let non_interactive = !self.shared.resolve_session_interactivity(interactive).value;
                for issue in crate::commands::wrap::composition::complete_model(
                    &mut target, invocation, &workspace, non_interactive, self.shared.provider_tail.launch_args(),
                ) {
                    let location = match &issue.source {
                        claudine::provider::DefaultModelSource::File(path) => shown(path, self.launch_dir.as_deref()),
                        source => source.display_location(),
                    };
                    let message = format!("{} default model: skipped {location} ({})", issue.provider, issue.reason);
                    let mut finding = Diagnostic::projected("config.provider_default_unreadable", Severity::Info, message, None)
                        .with_trail(task.trail.clone());
                    finding.detail = Some(issue.detail());
                    if let claudine::provider::DefaultModelSource::File(path) = issue.source {
                        finding = finding.with_source(DiagnosticSource::file_only(Some(path)));
                    }
                    self.sink.push(task.subject, finding);
                }
            }
            return Selected::Provider(target);
        }
        let provider = target.provider;
        let source = trace
            .links()
            .iter()
            .find(|link| matches!(link.state, LinkState::Chose(_)))
            .map_or_else(|| "--provider flag".to_string(), |link| link.source.clone());
        let binary = provider_info(provider).binary;
        let mut finding = Diagnostic::actionable(
            PROVIDER_NOT_INSTALLED,
            Severity::Error,
            format!("the {provider} provider ({source}) is not installed: `{binary}` is not on PATH; the run fails when it launches"),
            format!("install {provider}, or choose another provider"),
        )
        .with_trail(task.trail.clone());
        for line in trace.lines() {
            finding = finding.with_note(line);
        }
        let detail = serde_json::json!({"reason":"binary_missing", "provider":provider.as_slug(), "executable":binary,
            "real_run":"fails_at_launch", "consulted":trace.facts()});
        darkmatter::user_events::document::attach(&mut finding, "agent/not-installed", detail, false);
        self.sink.push(task.subject, finding);
        Selected::None
    }

    /// The finding for a task no source chose a provider for: an unknown
    /// name, a provider not installed, or none at all.
    fn push_unresolved(
        &mut self,
        task: &PromptTask<'_>,
        state: &AgentResolutionState,
        trace: &SelectionTrace,
        severity: Severity,
        real_run: RealRun,
        source: Option<DiagnosticSource>,
    ) {
        let consequence = real_run.phrase();
        let slugs = |providers: &[Provider]| providers.iter().map(|provider| provider.as_slug()).collect::<Vec<_>>();
        // A run that fails here never reads the composed `agent`.
        if severity == Severity::Error {
            self.hint_refused.insert((task.subject, "agent"));
        }
        let noun = if self.mode == Mode::Sequence { "task" } else { "document" };
        let decisive = trace.links().iter().rev().find_map(|link| match &link.state {
            LinkState::Unusable { value, .. } => Some((link.source.clone(), value.clone())),
            _ => None,
        });
        let prompt_name = file_name(&task.prompt.resolved_path);
        let (code, event_code, message, hint, mut detail) = match (state, &decisive) {
            (AgentResolutionState::SingleInvalid { hint: name }, Some((source, _))) => {
                let near = Provider::fuzzy_match_cli_name(name);
                let hint = match near {
                    Some(near) => format!("did you mean `{near}`?"),
                    None => format!(
                        "use one of: {}",
                        claudine::provider_id::PROVIDERS_DISPLAY_ORDER
                            .iter()
                            .map(|provider| provider.as_slug().to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                };
                (PROVIDER_UNKNOWN, "agent/unknown", format!("`{name}` ({source}) is not a known provider; {consequence}"), hint,
                    serde_json::json!({"reason":"single_invalid", "value":name, "suggestion":near.map(|near| near.as_slug())}))
            }
            (AgentResolutionState::SingleNotInstalled { provider }, Some((source, _))) => {
                let binary = provider_info(*provider).binary;
                (
                    PROVIDER_NOT_INSTALLED, "agent/not-installed",
                    format!("the {provider} provider ({source}) is not installed: `{binary}` is not on PATH; {consequence}"),
                    format!("install {provider}, or choose another provider"),
                    serde_json::json!({"reason":"single_not_installed", "provider":provider.as_slug(), "executable":binary}),
                )
            }
            (AgentResolutionState::ZeroInstalledList { not_installed, invalid }, Some((source, _))) => (
                PROVIDER_NOT_INSTALLED, "agent/not-installed",
                format!("no provider listed in {source} is installed; {consequence}"),
                "install one of the listed providers, or choose another provider".to_string(),
                serde_json::json!({"reason":"zero_installed_list",
                    "providers":(!not_installed.is_empty()).then(|| slugs(not_installed)),
                    "unrecognized":(!invalid.is_empty()).then_some(invalid)}),
            ),
            (AgentResolutionState::ListMultipleInstalled { installed, .. }, Some((source, _))) => (
                PROVIDER_UNRESOLVED, "agent/missing",
                format!("more than one provider listed in {source} is installed; {consequence}"),
                format!("set {source} to one installed provider"),
                serde_json::json!({"reason":"multiple_installed", "installed":slugs(installed)}),
            ),
            _ => {
                // A step's own `agent:` is not read by the prompt it runs:
                // the facts say where the prompt does read one, and whether
                // the step's value can simply move there.
                let runnable = task.step_agent.and_then(|value| match value {
                    Value::Array(names) if names.len() == 1 => names[0].as_str(),
                    other => other.as_str(),
                }).and_then(Provider::parse_cli_name)
                    .filter(|provider| self.selection_env().snapshot.runnable.contains(provider));
                let location = super::inputs::prompt_inputs_location(task.referenced_prompt, self.launch_dir.as_deref());
                let (hint, facts) = match (task.step_agent, runnable) {
                    (Some(_), Some(provider)) => (
                        format!("move `agent:` and its value into {location}, or run with `--provider {}`", provider.as_slug()),
                        serde_json::json!({"step_agent":"movable", "suggestion":provider.as_slug()}),
                    ),
                    (Some(_), None) => (
                        format!("set `agent:` to an installed provider in {location}, or run with `--provider <provider>`"),
                        serde_json::json!({"step_agent":"unusable"}),
                    ),
                    (None, _) => (
                        format!("add `agent: <provider>` to {prompt_name}, or run with `--provider <provider>`"),
                        serde_json::json!({"document":prompt_name}),
                    ),
                };
                let mut detail = facts;
                detail["reason"] = "no_provider".into();
                if task.step_agent.is_some() && let Some(file) = task.referenced_prompt {
                    detail["inputs_file"] = shown(file, self.launch_dir.as_deref()).into();
                }
                (PROVIDER_UNRESOLVED, "agent/missing", format!("no provider for this {noun}; {consequence}"), hint, detail)
            }
        };
        detail["real_run"] = real_run.token().into();
        let consulted = trace.facts();
        if !consulted.is_empty() {
            detail["consulted"] = consulted.into();
        }
        detail.as_object_mut().expect("typed selection facts").retain(|_, value| !value.is_null());
        let mut finding = Diagnostic::actionable(code, severity, message, hint).with_trail(task.trail.clone());
        if let Some(source) = source {
            finding = finding.with_source(source);
        }
        for line in trace.lines() {
            finding = finding.with_note(line);
        }
        darkmatter::user_events::document::attach(&mut finding, event_code, detail, false);
        self.sink.push(task.subject, finding);
    }

    /// Whether the chosen provider needs a model this launch cannot find,
    /// by the precedence `exec_prep::resolve_model_and_validate` applies: the
    /// resolved model (the `-m` flag, the provider's variables, `MODEL`, the
    /// hints), then the provider's own variables and configured default.
    pub(super) fn check_model(&mut self, task: &PromptTask<'_>, target: &ResolvedExecutionTarget, launch: &LaunchValues) {
        let provider = target.provider;
        let info = provider_info(provider);
        if !info.model_required_in_non_tty {
            return;
        }
        let session = self.session_interactivity(launch);
        if matches!(session, SessionMode::Known(resolved) if resolved.value) {
            return;
        }
        let found = target.model.is_some()
            || crate::commands::wrap::profile::profile_for_provider(provider).is_some_and(|profile| {
                crate::commands::wrap::flags::has_forwarded_model(profile, self.shared.provider_tail.launch_args())
            });
        if found {
            return;
        }
        // The task's own `model` may still name one when it launches.
        if let Some(reason) = launch_reason(task, "model") {
            self.not_checked(task.subject, "model requirement", &reason, None);
            return;
        }
        if let SessionMode::AtLaunch(reason) = session {
            self.not_checked(task.subject, "model requirement", &reason, None);
            return;
        }
        let chosen_by_document = matches!(
            target.provider_reason,
            claudine::composition::ProviderResolutionReason::FrontmatterSingle
                | claudine::composition::ProviderResolutionReason::FrontmatterList
        );
        let origin = chosen_by_document
            .then(|| {
                let supplier = |key: &str| self.layered_supplier(task, key);
                let setting_origin = |key: &str| self.with_setting_origin(task, key);
                let document = interactivity::LaunchDocument {
                    path: &task.prompt.resolved_path, supplier: &supplier, authored_setting: Some(&setting_origin),
                };
                document.origin("agent")
            })
            .flatten();
        let refusal = CompositionError::model_required(provider, origin);
        let message = format!("{provider} needs a model in a non-interactive run, and none was found");
        self.push_launch_refusal(task, &refusal, message);
    }

    /// The task's session mode, as `SharedComposeArgs::resolve_session_interactivity`
    /// decides it at launch from the flags and the prepared document's
    /// `interactive` hint (the caller's setter, else the task's `with:`
    /// value, else the document's own, after interpolation and schema
    /// defaults); a hint known only at launch leaves the mode to launch
    /// unless the flags decide it.
    pub(super) fn session_interactivity(&self, launch: &LaunchValues) -> SessionMode {
        let decided_by_flags = self.shared.resolve_session_interactivity(Some(true)).value
            == self.shared.resolve_session_interactivity(Some(false)).value;
        if decided_by_flags {
            return SessionMode::Known(self.shared.resolve_session_interactivity(None));
        }
        if let Some(reason) = launch.late("interactive") {
            return SessionMode::AtLaunch(reason.to_string());
        }
        SessionMode::Known(self.shared.resolve_session_interactivity(launch.interactive()))
    }

    /// The refusals an interactive session makes before it launches, by the
    /// executor's own rules (`wrap/composition/interactivity.rs`): an inline
    /// composition on a `provider` that cannot capture the final assistant
    /// message, and an explicit timeout, from a flag, the environment, or
    /// either independently parsed hard timeout. A session whose mode, or
    /// a timeout whose value, is known only at launch leaves a refusal it
    /// would meet not checked; a timeout a flag or the environment requests
    /// conflicts whatever the frontmatter's.
    pub(super) fn check_interactive_session(
        &mut self,
        task: &PromptTask<'_>,
        provider: Option<Provider>,
        launch: &LaunchValues,
        durations: &claudine::harness::HarnessDurationChecks,
    ) {
        let late_timeout = ["timeout", "step_timeout"].into_iter().find_map(|key| launch.late(key));
        let supplier = |key: &str| self.layered_supplier(task, key);
        let setting_origin = |key: &str| self.with_setting_origin(task, key);
        let document = interactivity::LaunchDocument {
            path: &task.prompt.resolved_path, supplier: &supplier, authored_setting: Some(&setting_origin),
        };
        let refusals = |session| {
            let inline = provider.and_then(|provider| {
                interactivity::inline_interactive_refusal(provider, session, task.mode == composition::CompositionMode::InlineFrontmatterPrompt, &document)
            });
            let timeout = interactivity::interactive_timeout_conflict(
                session,
                self.shared.timeout.as_deref(),
                self.shared.step_timeout.as_deref(),
                durations.timeout,
                durations.step_timeout,
                &document,
            );
            [inline, timeout]
        };
        match self.session_interactivity(launch) {
            SessionMode::Known(session) => {
                let [inline, timeout] = refusals(session);
                if session.value
                    && timeout.is_none()
                    && let Some(reason) = late_timeout
                {
                    self.not_checked(task.subject, "interactive timeout", reason, None);
                }
                for refusal in [inline, timeout].into_iter().flatten() {
                    self.push_launch_refusal(task, &refusal, refusal.to_string());
                }
            }
            SessionMode::AtLaunch(reason) => {
                let interactive = ResolvedSessionInteractivity {
                    value: true,
                    source: claudine::composition::SessionInteractivitySource::Frontmatter,
                };
                let [inline, timeout] = refusals(interactive);
                let timeout = timeout.is_some() || late_timeout.is_some();
                for (refused, check) in [(inline.is_some(), "interactive inline composition"), (timeout, "interactive timeout")] {
                    if refused {
                        self.not_checked(task.subject, check, &reason, None);
                    }
                }
            }
        }
    }

    /// The resolved-provider check a real run makes of the forwarded
    /// provider arguments before it launches `provider`
    /// ([`SwitchContext::check`](crate::commands::wrap::provider_tail_report::SwitchContext::check)),
    /// at the command path the launch uses. A sequence checks every task
    /// whose provider is known before its first task, as a non-interactive
    /// launch; `compose` and `inline-compose` check at the session's mode,
    /// which a mode known only at launch leaves not checked when the two
    /// modes disagree.
    pub(super) fn check_provider_tail(&mut self, task: &PromptTask<'_>, provider: Provider, launch: &LaunchValues) {
        use crate::commands::wrap::provider_tail_report::SwitchContext;
        let Some(profile) = crate::commands::wrap::profile::profile_for_provider(provider) else { return };
        let check = |non_interactive| SwitchContext::for_launch(profile, non_interactive).check(&self.shared.provider_tail).err();
        let mismatch = match (self.mode, self.session_interactivity(launch)) {
            (Mode::Sequence, _) => check(true),
            (_, SessionMode::Known(session)) => check(!session.value),
            (_, SessionMode::AtLaunch(reason)) => match (check(true), check(false)) {
                (Some(mismatch), Some(_)) => Some(mismatch),
                (None, None) => None,
                _ => {
                    self.not_checked(task.subject, "provider arguments", &reason, None);
                    None
                }
            },
        };
        let Some(error) = mismatch else { return };
        self.push_launch_refusal(task, &error, error.to_string());
    }

    /// The row of a refusal the launch makes before it spawns the provider:
    /// `message` and the remedy its live block gives
    /// ([`CompositionError::launch_remedy`]), located at the document key
    /// that supplied the setting it names, when the document did.
    fn push_launch_refusal(&mut self, task: &PromptTask<'_>, refusal: &CompositionError, message: String) {
        let hint = refusal.launch_remedy().unwrap_or_default();
        let mut finding =
            Diagnostic::actionable(refusal.code(), Severity::Error, message, hint).with_trail(task.trail.clone());
        let origin = match refusal {
            CompositionError::InlineInteractiveUnsupported { origin, .. } => origin.as_deref(),
            // The timeout is what to drop; the mode is the alternative.
            CompositionError::InteractiveTimeoutConflict { timeout_origin, interactive_origin, .. } => {
                timeout_origin.as_deref().or(interactive_origin.as_deref())
            }
            CompositionError::ModelRequired { provider_origin, .. } => provider_origin.as_deref(),
            _ => None,
        };
        if let Some(claudine::composition::SettingOrigin::Document { file, line, column, .. }) = origin {
            finding = finding.with_source(DiagnosticSource::at(Some(file.clone()), *line, *column));
        }
        refusal.attach_user_event(&mut finding);
        self.sink.push(task.subject, finding);
    }

    /// Who layered frontmatter `key` over `task`'s prompt document, as the
    /// live launch names it (`interactivity::caller_supplier`): a caller
    /// setter, or a task's `with:` value.
    fn layered_supplier(&self, task: &PromptTask<'_>, key: &str) -> Option<String> {
        if self.setters.contains_key(key) {
            return Some(match self.assigned_at_run.iter().any(|written| written == key) {
                true => composition::runtime_set_supplier().noun().to_string(),
                false => interactivity::supplier_phrase(key, false),
            });
        }
        task.with_evaluated.contains_key(key).then(|| interactivity::supplier_phrase(key, self.mode == Mode::Sequence))
    }

    /// A mapped or template-supplied setting has a document token even
    /// though it was layered over the prompt document.
    fn with_setting_origin(&self, task: &PromptTask<'_>, key: &str) -> Option<claudine::composition::SettingOrigin> {
        if self.setters.contains_key(key) || !task.with_evaluated.contains_key(key) {
            return None;
        }
        let source = self.with_field_source(task, key, false)?;
        Some(claudine::composition::SettingOrigin::Document {
            file: source.file?, key: key.to_string(), line: source.line?, column: source.column?,
        })
    }

    /// The document's selection hints under the caller's setters, as a real
    /// run reads them; a hint of the wrong type is recorded.
    ///
    /// `compose` and `inline-compose` first read the hints as the document
    /// writes them, before any setter (`compose/prep.rs`'s eager target
    /// resolution), so a hint of the wrong type there refuses the run even
    /// when a setter replaces it (`interactive: 5` beside
    /// `interactive=false`). The launch environment reads the same hints
    /// (`preview.rs::launch_env`), relying on this row.
    ///
    /// Before that read, the route's launch check judges the document's
    /// schema, so a literal hint the schema refuses (`yolo: 5`) is that
    /// verdict, located at the key; one the check sets aside for
    /// composition (`yolo: "{{ n }}"`) is the hint's own refusal. Either is
    /// the one row for the key: the preview's later read of the composed
    /// value is not a second ([`Self::hint_refused`]).
    fn document_hints(&mut self, task: &PromptTask<'_>) -> Option<EffectiveSelectionHints> {
        if matches!(task.launch, LaunchStage::Direct)
            && let Err(error) = composition::parse_selection_hints_from_frontmatter(task.prompt.markdown.frontmatter())
        {
            if !self.push_launch_schema_refusal(task, &error) {
                self.push_error(task.subject, &error, task.trail.clone());
            }
            if let Some(key) = hint_key(&error) {
                self.hint_refused.insert((task.subject, key));
            }
            return None;
        }
        let mut frontmatter = task.prompt.markdown.frontmatter().clone();
        for key in ["agent", "model", "interactive"] {
            if let Some(value) = self.setters.get(key) {
                let _ = frontmatter.insert(key, value.clone());
            }
        }
        match composition::parse_selection_hints_from_frontmatter(&frontmatter) {
            Ok(mut hints) => {
                if self.setters.contains_key("model") {
                    hints.model_input = composition::ModelInput::Caller;
                }
                Some(hints)
            }
            Err(error) => {
                self.push_error(task.subject, &error, task.trail.clone());
                None
            }
        }
    }

    /// When `error` refuses a selection hint whose value the launch's
    /// schema check refuses first, that verdict as `task`'s row, located at
    /// the key, and the key held as reported ([`Self::hint_refused`]);
    /// `false` when the run reaches `error` itself.
    pub(super) fn push_launch_schema_refusal(&mut self, task: &PromptTask<'_>, error: &CompositionError) -> bool {
        let Some(key) = hint_key(error) else { return false };
        if self.hint_refused.contains(&(task.subject, key)) || (key == "agent" && self.agent_reported.contains(&task.subject)) {
            return false;
        }
        let Some(verdict) = self.launch_schema_refusal(task, key) else { return false };
        let code = claudine::diagnostics::as_diagnostic(&verdict).map_or("composition.schema_validation", |known| known.code());
        let supplied = self.setters.contains_key(key);
        let overlaid = task.with_evaluated.contains_key(key);
        let message = match &verdict {
            CompositionError::SchemaValidation { message, .. } if supplied || overlaid => {
                format!("schema validation failed: {message}")
            }
            _ => verdict.to_string(),
        };
        let source = if supplied {
            DiagnosticSource::file_only(None)
        } else if overlaid {
            self.with_field_source(task, key, true)
                .unwrap_or_else(|| DiagnosticSource::file_only(Some(task.task_path.clone())))
        } else {
            self.locate_in(&task.prompt.resolved_path, key, None, true)
        };
        let mut row = Diagnostic::projected(code, Severity::Error, message, verdict.remedy()).with_source(source);
        verdict.attach_user_event(&mut row);
        let row = if task.trail.is_empty() { row } else { row.with_trail(task.trail.clone()) };
        self.push_row(task.subject, row);
        self.hint_refused.insert((task.subject, key));
        true
    }

    /// The schema verdict a launch reaches before it reads `task`'s hint
    /// `key`, when that verdict refuses the key: `compose`/`inline-compose`'s
    /// launch check (`compose/prep.rs`) over the document as written, and a
    /// `prompt:` task's barrier (`task_run.rs::validate`) over its `with:`
    /// values and the caller's. `None` where that check does not judge
    /// first: a `compose` document that authors `initialize` (its staged
    /// boot judges the reread) or given caller values (the verdict waits for
    /// the composition), and a root step, whose document's hints are read
    /// before any check.
    fn launch_schema_refusal(&mut self, task: &PromptTask<'_>, key: &str) -> Option<CompositionError> {
        match task.launch {
            LaunchStage::Direct => {
                if crate::commands::wrap::composition::staged_boot::authors_initialize(task.prompt)
                    || crate::commands::compose::has_setters_beyond_selection_flags(&self.shared, self.setters.keys())
                {
                    return None;
                }
            }
            LaunchStage::Task => {}
            LaunchStage::RootStep | LaunchStage::Probe(_) => return None,
        }
        let options = self.passive_prepare_options(task, self.turn_session(task), false)?;
        composition::authored_launch_hint_refusal(task.prompt, &options, task.mode, key).ok()?
    }

    fn environment(&self) -> claudine::invocation_context::DocumentEnvironment {
        self.invocation.as_ref().map(|invocation| invocation.document_environment().clone()).unwrap_or_default()
    }

    fn selection_env(&mut self) -> &SelectionEnv {
        if self.selection_env.is_none() {
            let excluded = self.shared.excluded();
            self.selection_env = Some(SelectionEnv::observe(&excluded, self.config.as_ref()));
        }
        self.selection_env.as_ref().expect("built above")
    }
}

/// The classified state of `hints`, for a refusal the resolver returned.
fn classify_after_trace(hints: &EffectiveSelectionHints, snapshot: &InstalledProviderSnapshot) -> AgentResolutionState {
    composition::classify_agent_resolution(hints, snapshot)
}

/// Why a sequence task's own `key` (`agent` or `model`) is known only when
/// the task launches; `None` when preflight predicted it.
fn launch_reason(task: &PromptTask<'_>, key: &str) -> Option<String> {
    let TaskHints::Task { prediction: Some(prediction), .. } = &task.selection else { return None };
    let state = if key == "agent" { &prediction.agent } else { &prediction.model };
    let HintState::DecidedAtLaunch { reason, .. } = state else { return None };
    Some(match reason {
        LaunchDecision::RuntimeWritten => {
            format!("known only at launch: the task's `{key}` reads a value a lifecycle `set` may write before it runs")
        }
        LaunchDecision::LateValue => {
            format!("known only at launch: the task's `{key}` reads `seq`, `loop`, `group`, or `current`")
        }
        LaunchDecision::ShellSubstitution => format!("the task's `{key}` depends on a shell expansion"),
    })
}

/// The frontmatter key a selection hint refusal names; `None` for any other
/// error.
pub(super) fn hint_key(error: &CompositionError) -> Option<&'static str> {
    Some(match error.presented() {
        CompositionError::AgentHintWrongType(_) => "agent",
        CompositionError::ModelHintWrongType(_) => "model",
        CompositionError::InteractiveHintWrongType(_) => "interactive",
        CompositionError::YoloHintWrongType(_) => "yolo",
        _ => return None,
    })
}
