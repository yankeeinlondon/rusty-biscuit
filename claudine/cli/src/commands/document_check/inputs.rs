//! The missing inputs a check reports: each prompt's own, prepared
//! passively, and each owning sequence document's, graded as one cohort;
//! and each prompt occurrence's completion findings
//! ([`Check::completion_rows`]), the only presence report for a required
//! property that is not `eager`.

use std::collections::BTreeSet;

use claudine::composition::{MissingProperty, SequenceCheck};
use darkmatter::findings::DiagnosticRelated;
use darkmatter::lifecycle::prompt_completion::{
    CompletionInputs, InvocationKnowledge, PromptMode, RecoveryAvailability, RequiredPropertyCertainty, RequiredPropertyFinding,
    analyze_completion, pending_keys,
};
use darkmatter::markdown::compose::passive::DeferralReason;

use super::*;
use super::tasks::{missing_input_severity, site_trail};

/// One missing input, graded once the whole cohort is known.
pub(super) struct MissingRow {
    pub(super) subject: SubjectId,
    pub(super) trail: Trail,
    pub(super) property: MissingProperty,
    pub(super) declared_in: PathBuf,
    pub(super) hint: String,
}

/// The object whose `with:` the prompt actually reads.
pub(super) fn prompt_inputs_location(referenced: Option<&Path>, launch_dir: Option<&Path>) -> String {
    match referenced {
        Some(path) => format!("`with:` beside `prompt:` in `{}`", shown(path, launch_dir)),
        None => "the task's `with:`".to_string(),
    }
}

impl Check {
    /// The missing inputs of a prompt task's document, prepared passively
    /// under the caller's setters and the task's `with:`.
    pub(super) fn prompt_inputs(&mut self, task: &PromptTask<'_>, rows: &mut Vec<MissingRow>) {
        if self.purpose == Purpose::Advisory {
            return;
        }
        // A `with:` value known only at the task's turn is not judged; the
        // document's other inputs still are.
        if !task.with_late.is_empty() {
            let keys: Vec<String> = task.with_late.iter().map(|key| format!("`{key}`")).collect();
            self.not_checked(task.subject, &format!("input {}", keys.join(", ")), "a `with:` value is known only when the task runs", None);
        }
        // A value that comes from a command stays as written; an input it
        // would supply still counts as given. A value the run writes before
        // the task is read as it will be then: known only at launch.
        if self.rewrites_unknown_keys(task) {
            self.not_checked(task.subject, "inputs", super::preview::REWRITTEN_UNKNOWN, None);
            return;
        }
        let session = self.turn_session(task);
        for name in task.written.iter().chain(&task.own_rewritten) {
            session.defer_written(name, DeferralReason::WrittenAtLaunch { name: name.clone() });
        }
        // A schema the run's initializer writes first decides the inputs
        // only at launch; the preview waits for it too.
        if let Some(reason) = self.schema_created_later(task) {
            self.schema_reported.insert((task.subject, task.prompt.resolved_path.clone()));
            self.not_checked(task.subject, "schema", &reason.describe(), None);
            return;
        }
        // The input check is part of the stage's own composition, under its
        // target.
        let Some(options) = self.passive_prepare_options(task, session.clone(), true) else { return };
        let (source, _) = self.prompt_at_read(task, &session, true);
        // Judged as the prompt launch judges it, so a completion-only
        // required value may stay absent, in either composition mode.
        match composition::sequence::document::prepare_prompt_values_with_schema(&source, options, task.mode) {
            Ok(_) => {}
            Err(CompositionError::MissingProperties { source_path, missing, .. }) => {
                // A value the task already waits for (its sequence's own
                // missing input) is reported once, by its owner.
                let waits = |name: &str| task.absent.iter().any(|(absent, _)| absent == name) || task.with_late.iter().any(|key| key == name);
                let prompt_refused = self.prompt_declaration_for(task).is_some();
                for property in missing.into_iter().filter(|property| {
                    !(waits(&property.name) || (prompt_refused && property.name == "prompt"))
                }) {
                    if session.written_value(&property.name).is_some() {
                        self.not_checked(
                            task.subject,
                            &format!("input `{}`", property.name),
                            "the run writes it before this task, so it is known only at launch",
                            None,
                        );
                        continue;
                    }
                    let hint = if self.mode == Mode::Sequence {
                        let location = prompt_inputs_location(task.referenced_prompt, self.launch_dir.as_deref());
                        format!("add `{}` to {location}, or pass `{}=<value>` after the file", property.name, property.name)
                    } else {
                        claudine::composition::report_diagnostics::missing_input_hint(&property.name)
                    };
                    rows.push(MissingRow {
                        subject: task.subject,
                        trail: task.trail.clone(),
                        hint,
                        property,
                        declared_in: source_path.clone(),
                    });
                }
            }
            // A refused declaration prevents the preview from reporting
            // independent findings from this frontmatter-only check.
            Err(CompositionError::SchemaValidation { source_path, violations, .. })
                if self.prompt_declaration_for(task).is_some() => {
                for problem in violations.iter().filter(|problem| !prompt_shape_problem(problem)) {
                    let source = self.schema_problem_source(&source_path, problem, Some(task));
                    let mut row = Diagnostic::projected(problem.code.diagnostic_code(), Severity::Error, problem.message.clone(), problem.hint.clone())
                        .with_source(source).with_trail(task.trail.clone());
                    darkmatter::user_events::document_schema::validation_problem(&mut row, problem, false);
                    self.push_row(task.subject, row);
                }
            }
            // The preview normally owns the schema's typed, located rows.
            Err(CompositionError::SchemaValidation { .. }) => {}
            // A `$schema` that cannot be prepared is this check's to report,
            // by the class the real launch check gives it (a slot by each
            // slot's own record); the preview meets it again.
            Err(
                error @ (CompositionError::SchemaLoad { .. }
                | CompositionError::SchemaParse { .. }
                | CompositionError::SchemaSlotFailed { .. }),
            ) => {
                self.schema_reported.insert((task.subject, task.prompt.resolved_path.clone()));
                self.push_error(task.subject, &error, task.trail.clone());
            }
            Err(error @ (CompositionError::PromptPropertyWrongType(_) | CompositionError::PromptPropertyMissing)) => {
                let supplied = self.supplied_value_source(&task.prompt.resolved_path, "prompt", Some(task));
                self.push_prompt_property_error(task.subject, &error, &task.prompt.resolved_path, supplied, task.trail.clone());
            }
            // A failure with a supplied value names no file of its own; the
            // prompt's matches the preview's row for it.
            Err(error) => {
                self.push_error_in(task.subject, &error, task.trail.clone(), Some(&task.prompt.resolved_path));
            }
        }
    }

    /// Why `task`'s `$schema` is not checked, when a file reference it names
    /// (the value, or an entry of a list of them) is a file the root's
    /// `initialize`, or an earlier task, writes before this task: one that
    /// resolves to no file and whose candidate the run creates
    /// ([`PassiveSession::created_among`]), or an existing one whose
    /// contents it changes ([`PassiveSession::initializer_changes`]).
    pub(super) fn schema_created_later(&self, task: &PromptTask<'_>) -> Option<DeferralReason> {
        let invocation = self.invocation.as_ref()?;
        let context = invocation.derive_composition_source(task.prompt).ok()?;
        let context = context.file_resolution_context().for_source(&task.prompt.resolved_path);
        let references: Vec<&str> = match task.prompt.markdown.frontmatter().as_map().get("$schema")? {
            Value::String(reference) => vec![reference.as_str()],
            Value::Array(entries) => entries.iter().filter_map(Value::as_str).collect(),
            _ => return None,
        };
        // At the task's turn, an earlier task's writes count too.
        let observed = self.turn_session(task);
        references.into_iter().find_map(|raw| {
            let reference = FileReference::new(raw).ok()?;
            let detailed = reference.resolve_detailed(&context);
            match detailed.matched_path() {
                Some(path) => observed.initializer_changes(path),
                None => observed.created_among(detailed.probed_paths()),
            }
        })
    }

    /// The missing inputs of every owning sequence document: the root's
    /// under the root, a referenced document's under the task that
    /// references it.
    ///
    /// A real run discovers inputs after the root's `initialize` fires: the
    /// root reads its writes over its own values, and every document it
    /// references inherits them for a key it leaves unset, so an input that
    /// stack may write is `not checked` rather than missing.
    pub(super) fn owner_inputs(&mut self, check: &SequenceCheck, rows: &mut Vec<MissingRow>) {
        if self.purpose == Purpose::Advisory {
            return;
        }
        let Ok(inventory) = &check.inventory else { return };
        let root_list_missing = check.root_failures.iter()
            .any(|failure| match &failure.error {
                CompositionError::SequenceUndefined { .. } => true,
                // The retired `list:` rows key: the refusal names `sequence:` too.
                CompositionError::SequenceList { error, .. } => {
                    error.reason() == Some(darkmatter::markdown::lists::ListReason::WrongRowsKey)
                }
                _ => false,
            });
        for owner in &inventory.owners {
            let Some(entry) = &owner.missing else { continue };
            let (subject, trail) = match owner.role {
                claudine::composition::InputOwnerRole::Root | claudine::composition::InputOwnerRole::RootReference => {
                    (self.root_subject(), Trail::default())
                }
                claudine::composition::InputOwnerRole::Nested => {
                    let referenced_from = owner.referenced_from.as_deref();
                    let task = check.tasks.iter().find(|task| {
                        Some(task.site.file.as_path()) == referenced_from
                            && format!("{}.sequence", task.site.property) == owner.property
                    });
                    match task.and_then(|task| Some((self.task_subjects.get(task.site.identity.as_str()).copied()?, task))) {
                        Some((subject, task)) => (subject, site_trail(&task.site)),
                        None => (self.root_subject(), Trail::default()),
                    }
                }
            };
            for property in &entry.missing {
                // The sequence grammar's own refusal already owns this absent
                // value. Other inputs the schema discovers are independent.
                if root_list_missing && owner.role == claudine::composition::InputOwnerRole::Root
                    && property.name == "sequence"
                {
                    continue;
                }
                if self.root_initialize.assigns(&property.name) {
                    self.not_checked(subject, &format!("input `{}`", property.name), "the root's `initialize` writes it when it runs", None);
                    continue;
                }
                rows.push(MissingRow {
                    subject,
                    trail: trail.clone(),
                    hint: claudine::composition::report_diagnostics::missing_input_hint(&property.name),
                    property: property.clone(),
                    declared_in: entry.source_path.clone(),
                });
            }
        }
    }

    /// One `composition.missing_properties` row per missing input, graded
    /// by whether the real run would collect the whole cohort.
    pub(super) fn push_missing_rows(&mut self, rows: Vec<MissingRow>) {
        if rows.is_empty() {
            return;
        }
        let interactive = self.interactive_options();
        let every_shape = rows.iter().all(|row| row.property.interactive_shape.is_some());
        let severity = missing_input_severity(interactive.allowed(), every_shape);
        for row in rows {
            let mut record = claudine::composition::report_diagnostics::missing_property_diagnostic(
                &row.property, severity, &row.declared_in, row.hint,
            );
            // An absent input has no value to point at; its inline `$schema`
            // declaration is the authored site, when this check holds the
            // declaring document's text.
            if let Some(declaration) = self.locate_held_path(&row.declared_in, &[
                YamlPathSegment::Key("$schema".to_string()), YamlPathSegment::Key(row.property.name.clone()),
            ]) {
                record.set_location(Some(declaration));
            }
            self.sink.push(row.subject, record.with_trail(row.trail));
        }
    }
}

impl Check {
    /// One `output/required-property` row per completion finding of `task`'s
    /// occurrence, judged against the launch schema its preview `prepared`
    /// as a run's attempt ([`InvocationKnowledge::Run`]) with the facts of
    /// the proposed invocation. A certain refusal of `compose` is an error,
    /// every other finding a warning. `missing` names inputs already reported
    /// as missing for this occurrence, a value its owner waits for is the
    /// owner's row, a late `with:` value arrives at the task's turn (`not
    /// checked` by [`Self::prompt_inputs`]), and `assigned` holds the values
    /// the root's `initialize` assigns, whose schema check is already `not
    /// checked`: none gets a row here. A finding the run's earlier writes
    /// leave open is `not checked` too, as the input check reads them.
    pub(super) fn completion_rows(
        &mut self,
        task: &PromptTask<'_>,
        prepared: &composition::PreparedComposition,
        missing: &[(String, DeferralReason)],
        assigned: &BTreeSet<String>,
    ) {
        // A real run that stopped at preflight met its own barrier and
        // checks each attempt at its turn.
        if self.purpose != Purpose::DryRun {
            return;
        }
        let Some(launch) = prepared.launch_schema.as_ref().filter(|launch| launch.schema_use == composition::SchemaUse::Prompt) else {
            return;
        };
        let findings = match task.completion {
            CompletionRead::None => return,
            CompletionRead::Checked(completion) => completion.analyze(&launch.effective),
            CompletionRead::Direct | CompletionRead::MaskedBody => self.previewed_completion(task, prepared, launch),
        };
        let reported = |name: &str| {
            missing.iter().chain(&task.absent).any(|(absent, _)| absent == name)
                || task.with_late.iter().any(|key| key == name)
                || assigned.contains(name)
        };
        for finding in findings.into_iter().filter(|finding| !reported(finding.property())) {
            let property = finding.property();
            if finding.detail.certainty == RequiredPropertyCertainty::Possible && task.written.iter().chain(&task.own_rewritten).any(|key| key == property) {
                let check = format!("completion of `{property}`");
                self.not_checked(task.subject, &check, "the run writes it before this task, so it is known only at launch", None);
                continue;
            }
            let row = self.completion_row(&task.prompt.resolved_path, task.trail.clone(), &finding);
            self.push_row(task.subject, row);
        }
    }

    /// One `output/required-property` row per completion finding of each
    /// Markdown prompt a `prep` or `proxy` at the top of an entry stack calls
    /// with a literal target, chains included
    /// ([`CheckedTask::handoffs`](claudine::composition::CheckedTask::handoffs),
    /// [`SequenceCheck::root_handoffs`]): under the subject of the task whose
    /// stacks (or whose targets') make the call, or the root's for its own
    /// `start`, placed at the target's declaration. The walk judged each
    /// against the target's own launch schema, which no preview here
    /// prepares; the run's barrier refuses the same certain findings.
    pub(super) fn handoff_rows(&mut self, check: &SequenceCheck) {
        if self.purpose != Purpose::DryRun {
            return;
        }
        let root = self.root_subject();
        let callers = std::iter::once((root, Trail::default(), &check.root_handoffs)).chain(check.tasks.iter().filter_map(|task| {
            let subject = *self.task_subjects.get(task.site.identity.as_str())?;
            Some((subject, self.subject_trails.get(&subject).cloned().unwrap_or_default(), &task.handoffs))
        }));
        let rows: Vec<_> = callers
            .flat_map(|(subject, trail, handoffs)| handoffs.iter().flat_map(move |completion| {
                let trail = trail.clone();
                completion.findings.iter().map(move |finding| (subject, trail.clone(), &completion.document, finding))
            }))
            .map(|(subject, trail, document, finding)| (subject, self.completion_row(document, trail, finding)))
            .collect();
        for (subject, row) in rows {
            self.push_row(subject, row);
        }
    }

    /// [`analyze_completion`] over the values `task`'s preview prepared: a
    /// direct run's own lifecycle, or a nested body step's with its events
    /// masked. A value written before the task ([`PromptTask::written`],
    /// which for a direct run holds what the root's `initialize` rewrites in
    /// the document, or every key it assigns when the document loops), a
    /// late `with:`, and a value a later rendering resolves are pending. A
    /// `set` of a document with no loop never reaches the values the
    /// admission check reads, so it is not. The direct run's own
    /// `initialize` runs before that check: a control of it that leaves the
    /// route ([`composition::initialize_route`]) leaves no finding, or only
    /// a possible one when its guard is unknown.
    fn previewed_completion(
        &self,
        task: &PromptTask<'_>,
        prepared: &composition::PreparedComposition,
        launch: &composition::LaunchSchema,
    ) -> Vec<RequiredPropertyFinding> {
        let values = &prepared.effective_frontmatter;
        let mut pending: BTreeSet<String> = pending_keys(values);
        pending.extend(task.written.iter().chain(&task.own_rewritten).cloned());
        pending.extend(task.with_late.iter().cloned());
        let masked = composition::LifecycleConfig::default();
        let (lifecycle, runs_start, recovery) = match task.completion {
            CompletionRead::MaskedBody => (&masked, false, RecoveryAvailability::NONE),
            _ => (&prepared.lifecycle, true, RecoveryAvailability::ALL),
        };
        let route = composition::initialize_route(lifecycle);
        if route == composition::RouteReach::Never {
            return Vec::new();
        }
        let (mode, producers, prompt_text) = match task.mode {
            composition::CompositionMode::ChainedDocument => (PromptMode::Compose, Vec::new(), None),
            // A successful inline closure stamps its owned properties; it
            // restores `prompt` rather than producing it. Only the authored
            // `prompt` can mention a property, never a caller's replacement.
            composition::CompositionMode::InlineFrontmatterPrompt => (
                PromptMode::Inline,
                composition::CLOSURE_OWNED_PROPERTIES.iter().filter(|key| **key != "prompt").map(|key| (*key).to_string()).collect(),
                task.prompt.markdown.frontmatter().as_map().get("prompt").and_then(Value::as_str),
            ),
        };
        let mut findings = analyze_completion(
            CompletionInputs::new(&launch.effective, values, lifecycle, mode, InvocationKnowledge::Run)
                .with_prompt_text(prompt_text)
                .with_pending(pending)
                .with_placeholders(launch.placeholders.iter().cloned())
                .with_producers(producers)
                .with_start(runs_start)
                .with_recovery(recovery),
        );
        if route == composition::RouteReach::Maybe {
            for finding in &mut findings {
                finding.severity = Severity::Warning;
                finding.detail.certainty = RequiredPropertyCertainty::Possible;
            }
        }
        findings
    }

    /// `finding` as a row of an occurrence of `document`, at the property's
    /// declaration ([`RequiredPropertyFinding::declaration`]): its key in the
    /// document's inline `$schema` (the supporting alternative's, in a root
    /// union), or the `$schema` entry referencing the schema file that
    /// declares it, with the file's declaration as a related location. A
    /// property another layer declares is placed at the document's
    /// `$schema`, related to that layer's file when it has one.
    fn completion_row(&self, document: &Path, trail: Trail, finding: &RequiredPropertyFinding) -> Diagnostic {
        let property = finding.property();
        let schema = || YamlPathSegment::Key("$schema".to_string());
        let (source, related) = match &finding.declaration {
            Some(site) => {
                let mut path = vec![schema()];
                path.extend(site.arm.map(YamlPathSegment::Index));
                if site.referenced.is_none() {
                    path.push(YamlPathSegment::Key(property.to_string()));
                }
                let related = site.referenced.as_ref().map(|referenced| {
                    let mut within: Vec<_> = referenced.arm.map(YamlPathSegment::Index).into_iter().collect();
                    within.push(YamlPathSegment::Key(property.to_string()));
                    (referenced.file.clone(), within)
                });
                (self.locate_held_path(document, &path), related)
            }
            None => {
                let declared_in = finding.origin.as_ref().and_then(simplified_schema::SchemaOrigin::file).filter(|file| *file != document);
                let located = match declared_in {
                    None => self.locate_held_path(document, &[schema(), YamlPathSegment::Key(property.to_string())]),
                    Some(_) => self.locate_held_path(document, &[schema()]),
                };
                (located, declared_in.map(|file| (file.to_path_buf(), vec![YamlPathSegment::Key(property.to_string())])))
            }
        };
        let source = source.unwrap_or_else(|| DiagnosticSource::file_only(Some(document.to_path_buf())));
        let mut row = finding.diagnostic(Some(source)).with_trail(trail);
        if let Some((file, within)) = related {
            // A schema file may wrap its declarations in `$schema:` or not.
            let wrapped: Vec<_> = std::iter::once(schema()).chain(within.iter().cloned()).collect();
            let located = self.locate_path(&file, &wrapped, false);
            let declaration = if located.line.is_some() { located } else { self.locate_path(&file, &within, false) };
            row = row.with_related(DiagnosticRelated { message: format!("`{property}` is declared here"), source: declaration });
        }
        row
    }
}
