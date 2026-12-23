//! The sequence check: the library's recovering preflight walk
//! ([`check_sequence_tree`]), reported task by task.
//!
//! Every task the walk reached is its own subject, registered in authored
//! order (a container before its children) with its enclosing groups and
//! sequences in its trail. A task that failed to read reports that failure
//! and, for a prompt task, leaves its provider and inputs unchecked; a task
//! that was read gets its provider, model, inputs, and preview checks.

use std::collections::HashSet;

use claudine::composition::{
    CheckFailure, CheckedTask, OwnerFailure, RootList, SequenceCheck, SequenceCheckRequest,
    SiteFrame, TaskSite, check_sequence_tree,
};
use darkmatter::findings::TrailFrame;
use darkmatter::markdown::compose::SupplySite;
use darkmatter::markdown::compose::passive::DeferralReason;
use darkmatter::user_events::EventOrigin;
use darkmatter::user_events::document_schema::ValidationProblemSite;
use simplified_schema::{ValidationEvidence, ValidationProblem, ValidationProblemCode, ValidationProblemKind};
use simplified_schema::validation::ScalarRejection;

use super::*;
use super::inputs::{MissingRow, prompt_inputs_location};
use super::keys::{AuthoredKey, KeyVerdict, key_owners, property_pointer};

type ChildShape<'a> = (Option<&'a str>, &'a Path, Vec<String>, ChildShapeKind);
type ChildKey<'a> = (Option<&'a str>, &'a Path, &'a str, &'a str, &'a str);

#[derive(Default)]
struct ChildGrammar<'a> {
    shapes: HashSet<ChildShape<'a>>,
    keys: HashSet<ChildKey<'a>>,
}

pub(super) struct CoveredOwnerSchema {
    occurrence: Option<String>,
    document: PathBuf,
    problems: Vec<ValidationProblem>,
}

#[derive(Clone, Copy, Eq, Hash, PartialEq)]
pub(super) enum ChildShapeKind {
    Type,
    NonBlank,
    /// Text its declared content format refuses: a task guard that is blank
    /// or does not parse as an expression.
    Format,
    MissingGroupTasks,
    EmptyGroupTasks,
    ParallelMinimum,
    LoopCap,
}

/// The graph and key pass have reached these authored children. The
/// owner verdict can arrive before the child's subject is rendered.
fn child_grammar<'a>(
    check: &'a SequenceCheck, root: &ResolvedCompositionSource, task_keys: &[Vec<&'a KeyVerdict>],
) -> ChildGrammar<'a> {
    let nested: HashSet<_> = check.owner_failures.iter().filter_map(|owner| {
        Some((owner.task.as_ref()?.as_str(), owner.document.as_path()))
    }).collect();
    let root_inline = root.markdown.frontmatter().as_map().get("sequence").is_some_and(Value::is_array);
    let mut grammar = ChildGrammar::default();
    for (task, keys) in check.tasks.iter().zip(task_keys) {
        let file = task.site.file.as_path();
        // A selection or expression produces rows at launch addresses,
        // which do not describe values authored at those schema paths.
        if task.site.row.is_some() || (file == root.resolved_path && !root_inline) {
            continue;
        }
        let owner_for = |file: &Path| task.site.frames.iter().rev().map(|frame| frame.identity.as_str())
            .find(|identity| nested.contains(&(*identity, file)));
        let owner = owner_for(file);
        for failure in &task.failures {
            if let Some((property, kind)) = child_shape(task, &failure.error) {
                grammar.shapes.insert((owner, file, property, kind));
            }
        }
        for verdict in keys.iter().filter(|verdict| verdict.refusal) {
            for key in &verdict.offending_keys {
                grammar.keys.insert((owner_for(&verdict.file), &verdict.file, &verdict.instance_path, key, verdict.row.code.as_str()));
            }
        }
    }
    grammar
}

fn child_shape(task: &CheckedTask, error: &CompositionError) -> Option<(Vec<String>, ChildShapeKind)> {
    use ChildShapeKind::{EmptyGroupTasks, Format, MissingGroupTasks, NonBlank, ParallelMinimum, Type};
    use CompositionError as Error;

    let file = task.site.file.as_path();
    let property = match error {
        Error::LifecycleWithNotMapping { source_path, property, path, .. } if source_path == file => {
            let mut pointer = property_pointer(property);
            pointer.extend(property_pointer(path));
            return Some((pointer, Type));
        }
        Error::TaskWhenInvalid { source_path, property, .. }
        | Error::LifecycleStackInvalidShape { source_path, property, .. }
        | Error::LoopInvalid { source_path, property, .. } if source_path == file => property,
        error => {
            let site = error.sequence_site()?;
            if site.file.as_deref() != Some(file) {
                return None;
            }
            site.property.as_ref()?
        }
    };
    let pointer = property_pointer(property);
    let task_pointer = property_pointer(&task.site.property);
    let tail = pointer.strip_prefix(task_pointer.as_slice())?;
    let value = tail.iter().try_fold(&task.item, |value, segment| {
        if value.is_array() { value.get(segment.parse::<usize>().ok()?) } else { value.get(segment) }
    });
    let last = pointer.last().map(String::as_str);
    let blank = value.and_then(Value::as_str).is_some_and(|text| text.trim().is_empty());
    let kind = match error {
        Error::SequenceStepNameWrongType { .. } if blank => NonBlank,
        Error::TaskWhenInvalid { .. } if value.is_some_and(Value::is_string) => Format,
        Error::SequenceNullItem { .. } | Error::SequenceSourceShape { .. } | Error::SequenceStepNameWrongType { .. } => Type,
        Error::SequenceInvalid { .. } if tail.is_empty() && !task.item.is_object() && !task.item.is_string() => Type,
        Error::SequenceInvalid { .. } if last == Some("sequence") && value.is_some_and(|value| !value.is_array() && !value.is_string()) => Type,
        Error::SequenceReferenceInvalid { .. } if matches!(last, Some("prompt" | "compose" | "inline-compose")) && value.is_some_and(|value| !value.is_string()) => Type,
        Error::TaskWhenInvalid { .. } if value.is_some_and(|value| !value.is_string()) => Type,
        Error::SequenceDefaultValuesInvalid { key: None, .. } if last == Some("default-values") => Type,
        Error::LoopInvalid { .. } if last == Some("loop") && value.is_some_and(|value| !value.is_object()) => Type,
        Error::LoopInvalid { .. } if matches!(last, Some("while" | "until"))
            && value.is_some_and(|value| !value.is_string()) => Type,
        Error::LoopInvalid { .. } if loop_cap_property(&pointer) => ChildShapeKind::LoopCap,
        Error::LifecycleStackInvalidShape { .. } => Type,
        Error::SequenceGroupInvalid { .. } => match (last, value) {
            (_, Some(value)) if tail.is_empty() && !value.is_object() => Type,
            (Some("group"), Some(Value::Object(group))) if !group.contains_key("tasks") => MissingGroupTasks,
            (Some("group"), Some(value)) if !value.is_object() && !value.is_string() => Type,
            (Some("tasks"), Some(Value::Array(tasks))) if tasks.is_empty() => EmptyGroupTasks,
            (Some("tasks"), Some(value)) if !value.is_array() => Type,
            (Some("fail_fast"), Some(value)) if !value.is_boolean() => Type,
            (Some("variables"), Some(value)) if !value.is_object() => Type,
            (Some("max_parallel"), Some(value)) if !value.is_number()
                || value.as_f64().is_some_and(|number| number.fract() != 0.0) => Type,
            (Some("max_parallel"), Some(value)) if value.as_f64().is_some_and(|number| number < 1.0) => ParallelMinimum,
            (Some("name"), Some(_)) if blank => NonBlank,
            (Some("name"), Some(value)) if !value.is_string() => Type,
            _ => return None,
        },
        _ => return None,
    };
    Some((pointer, kind))
}

fn authored_shape(problem: &ValidationProblem) -> bool {
    problem.kind == ValidationProblemKind::Type
        || problem.evidence == Some(ValidationEvidence::UnionTypeMismatch)
        || matches!(&problem.evidence, Some(ValidationEvidence::UnionScalarRejections(arms))
            if arms.iter().all(|arm| arm.iter().any(|rule| matches!(rule, ScalarRejection::Type(_)))))
}

/// The cause an authored schema `problem` states: what two verdicts over
/// the same document (an owner's and a body preview's) share when they report
/// one problem. `None` for a value a default or a caller's file supplied,
/// which no authored text holds.
#[derive(PartialEq)]
struct SchemaCause<'p> {
    code: &'p simplified_schema::ValidationProblemCode,
    path: &'p str,
    evidence: Option<&'p ValidationEvidence>,
    property: Option<&'p str>,
    schema_path: Option<&'p simplified_schema::JsonPointer>,
    offending: &'p [String],
}

fn schema_cause(problem: &ValidationProblem) -> Option<SchemaCause<'_>> {
    (problem.default.is_none() && problem.caller_file.is_none()).then(|| SchemaCause {
        code: &problem.code,
        path: &problem.path,
        evidence: problem.evidence.as_ref(),
        property: problem.property.as_deref(),
        schema_path: problem.schema_path.as_ref(),
        offending: &problem.offending_properties,
    })
}

fn same_authored_problem(held: &ValidationProblem, problem: &ValidationProblem) -> bool {
    schema_cause(held).is_some_and(|held| schema_cause(problem).is_some_and(|problem| held == problem))
}

/// The grammar cause an authored schema `problem` states, in the vocabulary
/// the grammar's own refusals are classified in ([`child_shape`]): a schema
/// row and a grammar row about one authored value hold the same
/// [`ChildShapeKind`] at the same pointer. `None` for a problem no grammar
/// refusal states, a key problem (keyed by its offending keys instead), and a
/// value no authored text holds.
fn schema_shape(problem: &ValidationProblem) -> Option<ChildShapeKind> {
    use simplified_schema::ValidationProblemCode;

    if problem.default.is_some() || problem.caller_file.is_some() {
        return None;
    }
    if loop_cap_property(problem.instance_path.segments()) && loop_cap_constraint(problem) {
        return Some(ChildShapeKind::LoopCap);
    }
    match &problem.evidence {
        Some(ValidationEvidence::MinimumItems(1)) => Some(ChildShapeKind::EmptyGroupTasks),
        Some(ValidationEvidence::MinimumNumber(limit)) if limit.as_u64() == Some(1) => Some(ChildShapeKind::ParallelMinimum),
        Some(ValidationEvidence::Pattern(pattern)) if pattern == r"\S" => Some(ChildShapeKind::NonBlank),
        Some(ValidationEvidence::UnionMissingRequired(key)) if key == "tasks" => Some(ChildShapeKind::MissingGroupTasks),
        _ if problem.schema_path.as_ref().and_then(|path| path.segments().last()).is_some_and(|keyword| keyword == "format") => {
            Some(ChildShapeKind::Format)
        }
        _ if matches!(problem.code, ValidationProblemCode::RemovedKey | ValidationProblemCode::UnknownKey) => None,
        _ if problem.code == ValidationProblemCode::MissingRequired && problem.property.as_deref() == Some("tasks") => {
            Some(ChildShapeKind::MissingGroupTasks)
        }
        _ => authored_shape(problem).then_some(ChildShapeKind::Type),
    }
}

fn loop_cap_property(path: &[String]) -> bool {
    matches!(path, [.., owner, cap] if owner == "loop" && cap == "max")
}

/// The shipped cap accepts a positive integer or one whole interpolation.
/// Match the rules that actually rejected the value in every alternative.
fn loop_cap_constraint(problem: &ValidationProblem) -> bool {
    use ScalarRejection::{MinimumNumber, Pattern, Type};

    let Some(ValidationEvidence::UnionScalarRejections(arms)) = &problem.evidence else { return false };
    let [nullable, integer, interpolation] = arms.as_slice() else { return false };
    if nullable.as_slice() != [Type("null")] {
        return false;
    }
    match (integer.as_slice(), interpolation.as_slice()) {
        ([Type("integer")], [Type("string")]) => true,
        ([Type("integer")], [Pattern(pattern)]) => pattern == r"^\s*\x7b\x7b[\s\S]*\x7d\x7d\s*$",
        ([MinimumNumber(limit)] | [Type("integer"), MinimumNumber(limit)] | [MinimumNumber(limit), Type("integer")], [Type("string")]) => {
            limit.as_u64() == Some(1)
        }
        _ => false,
    }
}

/// A missing required input.
#[cfg(test)]
pub(crate) use claudine::composition::report_diagnostics::MISSING_INPUT;

/// The severity of every missing input of a run: a warning when the real
/// run asks for them (it may collect, and every one has a shape it can ask
/// for), an error when it would refuse the batch.
pub(super) fn missing_input_severity(can_collect: bool, every_shape_supported: bool) -> Severity {
    if can_collect && every_shape_supported { Severity::Warning } else { Severity::Error }
}

/// The YAML path of an authored property such as `sequence[0].group.tasks[1]`.
pub(super) fn property_segments(property: &str) -> Vec<YamlPathSegment> {
    let mut segments = Vec::new();
    for part in property.split('.').filter(|part| !part.is_empty()) {
        let (key, mut rest) = part.split_once('[').map_or((part, ""), |(key, rest)| (key, rest));
        if !key.is_empty() {
            segments.push(YamlPathSegment::Key(key.to_string()));
        }
        while let Some((index, tail)) = rest.split_once(']') {
            if let Ok(index) = index.parse() {
                segments.push(YamlPathSegment::Index(index));
            }
            rest = tail.strip_prefix('[').unwrap_or(tail);
        }
    }
    segments
}

/// Maps a parser's execution address to the row and fields that supplied
/// it, preserving literal offset keys and mapped container operands.
fn authored_parser_owner<'a>(file: &'a Path, property: &str, task: Option<&'a CheckedTask>) -> (&'a Path, Vec<String>) {
    let (file, owner) = authored_task_path(file, property, task);
    (file, super::positions::segments(&owner))
}

/// A parser can name a task's plan address or the selected row's address.
/// In either frame, its suffix names an effective task field.
pub(super) fn authored_task_path<'a>(
    file: &'a Path, property: &str, task: Option<&'a CheckedTask>,
) -> (&'a Path, Vec<YamlPathSegment>) {
    if let Some(task) = task {
        let (authored_file, _) = task.site.authored();
        for (address_file, address) in [task.site.authored(), (task.site.file.as_path(), task.site.property.as_str())] {
            if file == address_file && let Some(suffix) = property.strip_prefix(address)
                && (suffix.is_empty() || suffix.starts_with('.'))
            {
                return (authored_file, task_field_path(task, property_segments(suffix)));
            }
        }
    }
    (file, property_segments(property))
}

/// Path to the supplier of an effective field below a task. Offset keys
/// and operator operands are literal segments, including any brackets.
fn task_field_path(task: &CheckedTask, mut fields: Vec<YamlPathSegment>) -> Vec<YamlPathSegment> {
    if let Some(YamlPathSegment::Key(field)) = fields.first()
        && let Some((template, supplied)) = &task.template_source
        && supplied.contains(field)
    {
        let mut path = template.clone();
        path.append(&mut fields);
        return path;
    }
    let Some(pointer) = &task.site.row_pointer else {
        if task.site.row.is_some() {
            return Vec::new();
        }
        let mut path = property_segments(&task.site.property);
        path.append(&mut fields);
        return path;
    };
    let mut path = pointer.clone();
    if let Some(YamlPathSegment::Key(field)) = fields.first_mut()
        && let Some(operator) = &task.data_operator
    {
        let Some(source) = operator.source_field(field) else { return path };
        *field = source.to_owned();
    }
    path.append(&mut fields);
    path
}

/// Whether `property` names an item of a `sequence` list (where `agent` and
/// `model` are step data), not a group leg.
fn is_sequence_item(property: &str) -> bool {
    property.rsplit('.').next().is_some_and(|last| last.starts_with("sequence["))
}

fn frame_noun(executable: Option<ExecutableField>) -> &'static str {
    match executable {
        Some(ExecutableField::Group) => "group",
        Some(ExecutableField::Sequence) => "sequence",
        _ => "task",
    }
}

/// The trail of a task at `site`: its enclosing tasks, then the task.
pub(super) fn site_trail(site: &TaskSite) -> Trail {
    let (_, property) = site.authored();
    let frames = site
        .frames
        .iter()
        .map(|frame: &SiteFrame| TrailFrame::Host {
            host: frame_noun(frame.executable),
            label: frame.name.clone(),
            property: frame.property.clone(),
            source: None,
        })
        .chain(std::iter::once(TrailFrame::Host {
            host: "task",
            label: site.name.clone(),
            property: property.to_owned(),
            source: None,
        }))
        .collect();
    Trail::new(frames)
}

/// Replace the occurrence's address with its authored field. A field in
/// a separate document follows the occurrence that reached that document.
fn task_field_trail(task: &CheckedTask, trail: &Trail, file: &Path, field: &[YamlPathSegment]) -> Trail {
    if field.is_empty() {
        return trail.clone();
    }
    let mut frames = trail.frames().to_vec();
    let authored_file = task.site.authored().0;
    let authored_property = TaskSite::display_property(field);
    if file != authored_file {
        if let Some(TrailFrame::Host { property, .. }) = frames.last_mut()
            && let Some(executable) = task.executable
        {
            *property = TaskSite::display_property(&task_field_path(task, vec![YamlPathSegment::Key(executable.key().into())]));
        }
        frames.push(TrailFrame::Host {
            host: frame_noun(task.terminal_executable()),
            label: file.file_name().unwrap_or(file.as_os_str()).to_string_lossy().into_owned(),
            property: authored_property,
            source: Some(DiagnosticSource::file_only(Some(file.to_path_buf()))),
        });
    } else if let Some(TrailFrame::Host { property, .. }) = frames.last_mut() {
        *property = authored_property;
    }
    Trail::new(frames)
}

/// The selection hints `frontmatter` holds, when they name an `agent`.
fn hints_of(path: &Path, frontmatter: &Map<String, Value>) -> Option<(PathBuf, claudine::composition::EffectiveSelectionHints)> {
    crate::commands::wrap::sequence::providers::hints_from_map(frontmatter)
        .ok()
        .filter(claudine::composition::EffectiveSelectionHints::names_agent)
        .map(|hints| (path.to_path_buf(), hints))
}

impl Check {
    /// Top-level body steps compose the invocation document, even when
    /// another file authored their rows. Nested bodies use the sequence
    /// document at their own turn.
    fn body_prompt_path<'a>(&'a self, site: &'a TaskSite) -> &'a Path {
        if site.frames.is_empty() {
            &self.root_ref().resolved_path
        } else {
            &site.file
        }
    }

    /// The root's selection hints under the caller's setters, as the real
    /// run's `collect_sites` reads them for a body step, when they name an
    /// `agent`.
    fn root_hints(&self) -> Option<(PathBuf, claudine::composition::EffectiveSelectionHints)> {
        let root = self.root_ref();
        let mut frontmatter: Map<String, Value> =
            root.markdown.frontmatter().as_map().iter().map(|(key, value)| (key.clone(), value.clone())).collect();
        frontmatter.extend(self.setters.clone());
        hints_of(&root.resolved_path, &frontmatter)
    }

    /// A `prompt:` task's prediction, whose folded inputs are all the real
    /// run's `collect_sites` reads for it.
    fn task_hints(task: &CheckedTask) -> selection::TaskHints {
        selection::TaskHints::Task { prediction: task.provider.clone().map(Box::new) }
    }

    fn enclosing_sequence_documents<'a>(&'a self, site: &'a TaskSite)
        -> impl Iterator<Item = &'a (PathBuf, Map<String, Value>)>
    {
        site.frames.iter().rev().filter_map(|frame| self.sequence_documents.get(frame.identity.as_str()))
    }

    /// A nested body selects the nearest sequence agent even when it
    /// composes a different document. A root body uses the invocation's
    /// hints under the caller's setters.
    fn body_hints(&self, task: &CheckedTask) -> selection::TaskHints {
        use crate::commands::wrap::sequence::providers::OwnHints;

        if let Some(prediction) = &task.provider {
            return selection::TaskHints::Body(Box::new(OwnHints::Task(prediction.clone())));
        }
        let site = &task.site;
        let own = if let Some(container) = site.frames.last() {
            let nearest = self.enclosing_sequence_documents(site)
                .find_map(|(path, frontmatter)| hints_of(path, frontmatter))
                .or_else(|| self.root_hints());
            let immediate = self.sequence_documents.get(container.identity.as_str());
            OwnHints::nested_body(self.body_prompt_path(site), immediate.map(|(_, frontmatter)| frontmatter),
                self.setters.contains_key("agent"), nearest)
        } else {
            OwnHints::Body(self.root_hints())
        };
        selection::TaskHints::Body(Box::new(own))
    }

    pub(super) fn check_sequence(&mut self) {
        let root = self.root_ref().clone();
        // The root's own keys are the root's; a verdict inside its list
        // waits for the task it belongs to.
        let (mut pending, own): (Vec<_>, Vec<_>) = self
            .judge_keys(&root.resolved_path, None)
            .into_iter()
            .partition(|verdict| verdict.owner.len() > 1 && verdict.owner[0] == "sequence");
        let root_subject = self.root_subject();
        self.push_key_rows(root_subject, &Trail::default(), &own.iter().collect::<Vec<_>>(), false);
        match super::super::compose::authored_prompt(&root) {
            Ok(Some(_)) => self.sequence_prompt_mode = composition::CompositionMode::InlineFrontmatterPrompt,
            Ok(None) => {}
            Err(error) => {
                self.prompt_declaration = self.push_prompt_property_error(root_subject, &error, &root.resolved_path, None, Trail::default());
                // The root's Markdown body cannot stand in for a refused
                // declaration. Only independently authored sections are read.
                self.sequence_prompt_mode = composition::CompositionMode::InlineFrontmatterPrompt;
            }
        }
        if self.purpose != Purpose::Advisory {
            self.sequence_supplied_files();
        }
        let frontmatter = root.markdown.frontmatter().as_map().clone();
        if let Some(Some(true)) =
            frontmatter.get("interactive").map(composition::parse_interactive_hint).and_then(Result::ok)
        {
            let subject = self.root_subject();
            let error = CompositionError::SequenceInteractiveRejected {
                path: root.resolved_path.clone(),
                site: Box::new(claudine::composition::SequenceSite::at(&root.resolved_path, "interactive")),
            };
            let source = self.locate(&[YamlPathSegment::Key("interactive".into())], false);
            let code = claudine::diagnostics::as_diagnostic(&error).map_or(INTERNAL_BUG, |known| known.code());
            let mut row = Diagnostic::actionable(
                code,
                Severity::Error,
                error.to_string(),
                CompositionError::SEQUENCE_INTERACTIVE_REMEDY,
            ).with_source(source);
            error.attach_user_event(&mut row);
            self.sink.push(subject, row);
        }
        let Some(invocation) = self.invocation.clone() else {
            self.push_key_rows(root_subject, &Trail::default(), &pending.iter().collect::<Vec<_>>(), false);
            return;
        };
        let source_context = match invocation.derive_composition_source(&root) {
            Ok(context) => context,
            Err(error) => {
                self.push_key_rows(root_subject, &Trail::default(), &pending.iter().collect::<Vec<_>>(), false);
                self.push_error(root_subject, &error, Trail::default());
                return;
            }
        };
        // The real run drops the root's invalid optional values, with a
        // warning, before it reads any task (`commands/sequence.rs`).
        if self.purpose == Purpose::DryRun {
            let (scrubbed, _, dropped) = composition::drop_invalid_optionals(
                root.clone(),
                (!self.setters.is_empty()).then(|| Value::Object(self.setters.clone())),
                Some(invocation.launch_cwd()),
                source_context.file_resolution_context(),
                invocation.trigger_findings(),
            );
            if self.prompt_declaration.is_none() && !scrubbed.markdown.frontmatter().as_map().contains_key("prompt") {
                self.sequence_prompt_mode = composition::CompositionMode::ChainedDocument;
            }
            for drop in dropped.iter().filter(|drop| self.prompt_declaration.is_none() || drop.property != "prompt") {
                if self.dropped_reported.insert((root.resolved_path.clone(), drop.property.clone())) {
                    let row = super::preview::dropped_row(self, &root.resolved_path, drop);
                    self.sink.push(root_subject, row);
                }
            }
        }
        let compose_context = invocation.capture_launch_context(&ContextRequirements::for_document(&root.markdown));
        let layers = (!self.setters.is_empty()).then(|| self.caller_layers(invocation.launch_file_resolution_context()));
        let mut check = check_sequence_tree(SequenceCheckRequest {
            source: &root,
            compose_context,
            invocation: &invocation,
            source_context: &source_context,
            caller_layers: layers.as_ref(),
            launch_dir: self.launch_dir.as_deref(),
            session: Some(&self.observations), completion: composition::CompletionCheck::Facts,
            root_initialize_ran: self.purpose != Purpose::DryRun,
        });
        // Every task composing a prompt is checked against the walk's read.
        self.loaded.extend(std::mem::take(&mut check.prompts));
        // Each loaded document is judged once, however many tasks use it,
        // and each verdict goes to every occurrence it belongs to.
        for file in &check.files {
            if *file != root.resolved_path && let Some(observed) = check.document(file) {
                self.locations.observed(file, &observed);
                pending.extend(self.judge_keys(file, Some(observed)));
            }
        }
        pending.extend(self.selected_key_rows(&check));
        let mut task_keys: Vec<Vec<&KeyVerdict>> = check.tasks.iter().map(|_| Vec::new()).collect();
        let mut root_keys = Vec::new();
        let root_reference = check.inventory.as_ref().ok().and_then(|inventory| inventory.owners.iter().find(|owner| {
            owner.role == claudine::composition::InputOwnerRole::RootReference
        })).map(|owner| &owner.path);
        for verdict in &pending {
            let owners = key_owners(&check.tasks, verdict);
            // If a whole referenced owner refuses its plan, the file still
            // supplies authoring findings even though no task is available
            // to own them. A readable list supplies its own occurrences.
            let root_reference_key = root_reference == Some(&verdict.file)
                && (check.list != RootList::Read || !verdict.owner.first().is_some_and(|key| key == "sequence"));
            if owners.is_empty() && verdict.file != root.resolved_path && !root_reference_key {
                continue;
            }
            if owners.is_empty() {
                root_keys.push(verdict);
            }
            for index in owners {
                // Parent failures may be published before their children.
                self.cover_keys(verdict, Some(&check.tasks[index].site.identity));
                task_keys[index].push(verdict);
            }
        }
        self.push_key_rows(root_subject, &Trail::default(), &root_keys, false);

        let mut blocker = None;
        let mut source_command_blocker = None;
        let (strict_root, other_failures): (Vec<_>, _) = std::mem::take(&mut check.root_failures)
            .into_iter().partition(|failure| matches!(&failure.error,
                CompositionError::SchemaValidation { source_path, violations, .. }
                    if source_path == &root.resolved_path && !violations.is_empty()));
        check.root_failures = other_failures;
        for failure in &check.root_failures {
            // For an unread list, the source failure follows the independent
            // root checks. That source failure alone blocks the task walk.
            blocker = self.push_failure(root_subject, failure, Trail::default(), None);
            if matches!(failure.error, CompositionError::SequenceShellFailed { .. }) {
                source_command_blocker = blocker;
            }
        }
        // The root's supplied files are judged on their own, before the walk
        // (`sequence_supplied_files`); the same verdict is not a second row.
        let supplied_only = |owner: &&OwnerFailure| matches!(
            &owner.failure.error,
            CompositionError::ComposeFailed(darkmatter::markdown::MarkdownError::SchemaValidationFailed { problems, .. })
                if !problems.is_empty() && problems.iter().all(|problem| problem.caller_file.is_some())
        ) && owner.document == root.resolved_path;
        // The real run leaves the root's own verdict to Phase 1c, which
        // composes the root under each root step's target: a failure that
        // only a launch identity decides is each position's own row, which
        // its probe reports.
        let positions = check.tasks.iter().any(|task| task.site.frames.is_empty());
        let child_grammar = child_grammar(&check, &root, &task_keys);
        let mut root_violations = Vec::new();
        for owner in check.owner_failures.iter().filter(|owner| owner.task.is_none()).filter(|owner| !supplied_only(owner)) {
            if positions && self.prompt_declaration.is_none() && owner.document == root.resolved_path && self.root_verdict_awaits_launch(&root) {
                self.root_verdict_deferred = true;
                continue;
            }
            if owner.document == root.resolved_path
                && let CompositionError::SchemaValidation { violations, .. } = &owner.failure.error
            {
                root_violations.extend(violations);
            }
            if let Some(id) = self.push_owner_failure(root_subject, owner, Trail::default(), &child_grammar, &[]) {
                self.owner_blocks.push((None, id, owner.document.clone()));
            }
        }
        // Strict admission can reject a value that ordinary owner preparation
        // coerces. Only its independent verdicts need a row of their own.
        for failure in strict_root {
            let owner = OwnerFailure { task: None, document: root.resolved_path.clone(), failure };
            if let Some(id) = self.push_owner_failure(root_subject, &owner, Trail::default(), &child_grammar, &root_violations) {
                self.owner_blocks.push((None, id, owner.document));
            }
        }
        // A prompt task whose owner is missing an input waits for it, as the
        // real run's discovery leaves its reference pending.
        self.waiting_prompts = match &check.inventory {
            Ok(inventory) => inventory
                .prompts
                .iter()
                .filter_map(|prompt| {
                    let entry = inventory.owners.get(prompt.owner)?.missing.as_ref()?;
                    let names = entry.missing.iter().map(|property| property.name.clone()).collect();
                    Some(((prompt.source_path.clone(), prompt.property.clone()), names))
                })
                .collect(),
            Err(_) => std::collections::HashMap::new(),
        };
        // A referenced sequence document's missing inputs, which a body task
        // composing it reads; its owner reports them.
        self.owner_missing = match &check.inventory {
            Ok(inventory) => inventory
                .owners
                .iter()
                .filter(|owner| owner.role != claudine::composition::InputOwnerRole::Root)
                .filter_map(|owner| owner.missing.as_ref())
                .map(|entry| (entry.source_path.clone(), entry.missing.iter().map(|property| property.name.clone()).collect()))
                .collect(),
            Err(_) => std::collections::HashMap::new(),
        };
        // The root's own missing inputs, which its body reads: a value its
        // `initialize` writes is known only when the run starts.
        self.root_absent = match &check.inventory {
            Ok(inventory) => {
                inventory
                    .owners
                    .iter()
                    .filter(|owner| owner.role == claudine::composition::InputOwnerRole::Root)
                    .filter_map(|owner| owner.missing.as_ref())
                    .flat_map(|entry| entry.missing.iter())
                    .map(|property| {
                        let name = property.name.clone();
                        let reason = if self.root_initialize.assigns(&name) {
                            DeferralReason::DependsOn { name: name.clone() }
                        } else {
                            DeferralReason::MissingInput { name: name.clone() }
                        };
                        (name, reason)
                    })
                    .collect()
            }
            Err(_) => Vec::new(),
        };
        self.runtime_written = check.runtime_written.clone();
        self.written_beyond_root_entry = check.written_beyond_root_entry.clone();
        self.looping = check.tasks.iter()
            .filter(|task| self.in_loop(task, &check.tasks))
            .map(|task| task.site.identity.as_str().to_string())
            .collect();
        self.sequence_documents = check.tasks.iter()
            .filter_map(|task| Some((task.site.identity.as_str().to_string(), task.sequence_document.clone()?)))
            .collect();
        let mut rows = Vec::new();
        match check.list {
            RootList::Command => {
                let reason = if source_command_blocker.is_some() {
                    "the shell command that supplies the list was refused"
                } else {
                    "the list comes from a shell command a dry run skips"
                };
                self.not_checked(root_subject, "tasks", reason, source_command_blocker);
            }
            // The root failure already said why the list was not decided.
            RootList::Deferred => {}
            RootList::Unread => {
                let reason = if frontmatter.contains_key("sequence") {
                    "`sequence` could not be read"
                } else {
                    "the file has no `sequence`"
                };
                self.not_checked(root_subject, "tasks", reason, blocker);
            }
            RootList::Read => {
                for (task, keys) in check.tasks.iter().zip(&task_keys) {
                    self.check_owned_task(task, keys, &check, &child_grammar, &mut rows);
                }
                self.handoff_rows(&check);
                self.probe_root(&check);
            }
        }
        if check.list != RootList::Read && self.purpose != Purpose::Advisory {
            let task = self.root_probe_task(&root, root_subject);
            if let Some((_, blocker)) = self.config_rows.first() {
                self.not_checked(root_subject, "transclusion", "the configuration does not load", Some(*blocker));
            } else {
                self.reference_only_rows(&task, &[]);
            }
        }
        self.owner_inputs(&check, &mut rows);
        self.push_missing_rows(rows);
        self.container_schemas(&check);
    }

    /// An inline container's `$schema` judges the values it sees at its
    /// turn, which a dry run never reaches: one `not checked` row each.
    fn container_schemas(&mut self, check: &SequenceCheck) {
        let Ok(inventory) = &check.inventory else { return };
        for container in inventory.inline_containers.iter().filter(|container| container.checks) {
            let task = check.tasks.iter().find(|task| {
                task.site.file == container.source_path && task.site.property == container.property
            });
            let subject = task
                .and_then(|task| self.task_subjects.get(task.site.identity.as_str()).copied())
                .unwrap_or_else(|| self.root_subject());
            self.not_checked(subject, "`$schema`", "an inline container's schema judges the values at its turn", None);
        }
    }

    /// Records `failure` at the authored field that supplied it, whether it
    /// carries a reference finding or a typed error. A key refusal a
    /// schema-key row already reported is not reported again; the row
    /// stands for it (its id when `subject` holds it, else `None`).
    fn push_failure(
        &mut self,
        subject: SubjectId,
        failure: &CheckFailure,
        trail: Trail,
        task: Option<&CheckedTask>,
    ) -> Option<FindingId> {
        let parser_key = match &failure.error {
            CompositionError::RemovedGrammar { source_path, removed, site: Some(site), .. } => {
                Some((source_path, removed, site, ValidationProblemCode::RemovedKey))
            }
            CompositionError::SequenceUnknownTaskField { key, site, .. } => {
                site.file.as_ref().map(|file| (file, key, site, ValidationProblemCode::UnknownKey))
            }
            _ => None,
        };
        if let Some((file, key, site, code)) = parser_key
            && let Some(property) = &site.property
            && let Some(owner) = property.strip_suffix(key)
            && (owner.is_empty() || owner.ends_with('.'))
        {
            let owner = owner.strip_suffix('.').unwrap_or(owner);
            let (file, owner) = authored_parser_owner(file, owner, task);
            let owner = simplified_schema::validation::JsonPointer::from_segments(owner).as_pointer_string();
            if self.key_is_covered(&AuthoredKey {
                file: file.to_path_buf(), owner: owner.clone(), key: key.clone(), code: code.diagnostic_code(),
            }, task.map(|task| &task.site)) {
                return self.keyed.get(&(file.to_path_buf(), key.clone()))?.iter()
                    .find(|row| row.subject == subject && row.path == owner
                        && self.sink.get(row.id).is_some_and(|record| record.code == code.diagnostic_code()))
                    .map(|row| row.id);
            }
        }
        if let CompositionError::SchemaValidation { source_path, violations, .. } = &failure.error
            && !violations.is_empty()
            && violations.iter().all(|problem| {
                matches!(problem.code, ValidationProblemCode::RemovedKey | ValidationProblemCode::UnknownKey)
                    && !problem.offending_properties.is_empty()
                    && problem.offending_properties.iter().all(|key| self.key_is_covered(&AuthoredKey {
                        file: source_path.clone(), owner: problem.path.clone(), key: key.clone(), code: problem.code.diagnostic_code(),
                    }, task.map(|task| &task.site)))
            })
        {
            return None;
        }
        // An expression a dry run could not evaluate without an effect is
        // not a defect: what depends on it is not checked.
        // A reference to a file the run creates before this point (a root
        // `initialize` `ensure_file`) is not missing either.
        if let Some(reason) = failure.error.deferral_reason().or(failure.pending.as_ref()) {
            let check = if subject == self.root_subject() { "tasks" } else { "task" };
            self.not_checked(subject, check, &reason.describe(), None);
            return None;
        }
        let trail = match task.zip(Self::task_error_address(&failure.error, task)) {
            Some((task, (file, path, _))) if !path.is_empty() => task_field_trail(task, &trail, file, &path),
            _ => trail,
        };
        let id = match &failure.finding {
            Some(finding) => {
                let finding = finding.clone().with_trail(trail);
                let source = self.task_error_source(&failure.error, task);
                let mut finding = match source {
                    Some(source) => finding.with_source(source),
                    None => finding,
                }.identified_by_reference();
                failure.error.attach_user_event(&mut finding);
                Some(self.sink.push(subject, finding))
            }
            None => self.push_error_context(subject, &failure.error, trail, None, task),
        };
        if let Some(id) = id
            && matches!(&failure.error, CompositionError::SequenceSourceShape { .. }
                | CompositionError::LifecycleStackInvalidShape { .. } | CompositionError::LoopInvalid { .. })
            && let Some((file, path, _)) = Self::task_error_address(&failure.error, task)
        {
            let pointer = super::positions::segments(&path);
            let kind = if matches!(&failure.error, CompositionError::LoopInvalid { .. }) && loop_cap_property(&pointer) {
                ChildShapeKind::LoopCap
            } else {
                ChildShapeKind::Type
            };
            self.grammar_rows.insert((subject, file.to_path_buf(), pointer), (id, kind));
        }
        id
    }

    /// The authored position of `property` in `file` (its key, a child
    /// `key`'s key, or with `value` that value); file-only when not proven.
    pub(super) fn locate_in(&self, file: &Path, property: &str, key: Option<&str>, value: bool) -> DiagnosticSource {
        let mut path = property_segments(property);
        if let Some(key) = key {
            path.push(YamlPathSegment::Key(key.to_string()));
        }
        self.locate_path(file, &path, value)
    }

    pub(super) fn locate_task_field(&self, task: &CheckedTask, fields: Vec<YamlPathSegment>, value: bool) -> DiagnosticSource {
        let file = task.site.authored().0;
        let field = task_field_path(task, fields);
        if field.is_empty() {
            return DiagnosticSource::file_only(Some(file.to_path_buf()));
        }
        self.locate_path(file, &field, value)
    }

    fn task_anchor(&self, task: &CheckedTask) -> DiagnosticSource {
        let file = task.site.authored().0;
        let mut path = task_field_path(task, Vec::new());
        if path.is_empty() {
            return DiagnosticSource::file_only(Some(file.to_path_buf()));
        }
        if task.item.get("name").is_some() {
            path.push(YamlPathSegment::Key("name".into()));
            let name = self.locate_path(file, &path, false);
            if name.line.is_some() { return name; }
            path.pop();
        }
        self.locate_path(file, &path, true)
    }

    /// The findings of one task the walk reached.
    /// [`Self::check_task`], knowing which failed sequence document, if any,
    /// owns the task: the real run stops at that document's own verdict, so
    /// what reads its values (inputs, preview) is not checked.
    fn check_owned_task(
        &mut self, task: &CheckedTask, keys: &[&KeyVerdict], check: &SequenceCheck,
        child_grammar: &ChildGrammar<'_>, rows: &mut Vec<MissingRow>,
    ) {
        let identity = task.site.identity.as_str();
        let body_prompt = task.executable.is_none().then(|| self.body_prompt_path(&task.site));
        // The row's list can fail independently of the document its body
        // step composes. Prefer the latter when attributing a blocked preview.
        let owner_blocked = self.owner_blocks.iter()
            .filter(|(owner, _, _)| owner.as_deref().is_none_or(|owner| identity.starts_with(&format!("{owner}.sequence["))))
            .min_by_key(|(_, _, document)| body_prompt.is_some_and(|path| path != document))
            .map(|(_, id, document)| (*id, document.clone()));
        self.covered_body_owner = body_prompt.and_then(|body_prompt| {
            self.covered_owner_schemas.iter().rposition(|covered| {
                covered.document == body_prompt && covered.occurrence.as_deref().is_none_or(|owner| {
                    task.site.frames.iter().any(|frame| frame.identity.as_str() == owner)
                })
            })
        });
        self.owner_blocked = owner_blocked;
        self.check_task(task, keys, rows);
        self.owner_blocked = None;
        self.covered_body_owner = None;
        // The task's own document failed: its subject exists now.
        for owner in check.owner_failures.iter().filter(|owner| owner.task.as_ref().is_some_and(|own| own.as_str() == identity)) {
            let Some(&subject) = self.task_subjects.get(identity) else { continue };
            let trail = site_trail(&task.site);
            let body_provider = check.tasks.iter().find_map(|body| {
                (body.executable.is_none() && body.site.file == owner.document
                    && body.site.frames.last().is_some_and(|frame| frame.identity.as_str() == identity))
                    .then_some(body.provider.as_ref()).flatten()
            });
            let selection_owns_empty_agent = body_provider.is_some_and(|provider| matches!(
                &provider.agent, claudine::composition::sequence::preflight::providers::HintState::EmptyAgentList { source }
                    if source.source_path == owner.document && source.property == "agent"
            ));
            let selected = match owner.failure.error.presented() {
                CompositionError::SchemaValidation { violations, .. } if selection_owns_empty_agent => {
                    violations.iter().filter(|problem| problem.path == "/agent").collect::<Vec<_>>()
                }
                _ => Vec::new(),
            };
            if let Some(id) = self.push_owner_failure(subject, owner, trail, child_grammar, &selected) {
                // A called Markdown sequence can still preview independent body expressions.
                if body_provider.is_some() && let CompositionError::SchemaValidation { violations, .. } = owner.failure.error.presented() {
                    self.covered_owner_schemas.push(CoveredOwnerSchema {
                        occurrence: Some(identity.to_string()), document: owner.document.clone(), problems: violations.clone(),
                    });
                } else {
                    self.owner_blocks.push((Some(identity.to_string()), id, owner.document.clone()));
                }
            }
        }
    }

    /// Remove grammar verdicts already represented at their authored
    /// occurrence. An independent owner verdict can block checks that
    /// use its values. A child-only duplicate leaves the siblings' checks
    /// available. A root schema problem with a runtime value names its supplier.
    fn push_owner_failure(
        &mut self, subject: SubjectId, owner: &OwnerFailure, trail: Trail, child_grammar: &ChildGrammar<'_>,
        reported: &[&ValidationProblem],
    ) -> Option<FindingId> {
        let CompositionError::SchemaValidation { source_path, problems, violations, .. } = &owner.failure.error else {
            return self.push_failure(subject, &owner.failure, trail, None);
        };
        let held = |problem: &ValidationProblem| {
            use simplified_schema::ValidationProblemCode;

            if matches!(problem.code, ValidationProblemCode::RemovedKey | ValidationProblemCode::UnknownKey) {
                let mut rows = problem.offending_properties.iter().map(|key| {
                    self.keyed.get(&(source_path.clone(), key.clone()))?.iter()
                        .find(|row| row.subject == subject && row.path == problem.path
                            && self.sink.get(row.id).is_some_and(|record| record.code == problem.code.diagnostic_code()))
                        .map(|row| row.id)
                });
                let first = rows.next().flatten()?;
                return rows.all(|row| row.is_some()).then_some(first);
            }
            let (id, kind) = self.grammar_rows.get(&(subject, source_path.clone(), problem.instance_path.segments().to_vec()))?;
            (schema_shape(problem) == Some(*kind)).then_some(*id)
        };
        let mut represented = None;
        let remaining: Vec<_> = violations.iter().filter(|problem| {
            if reported.iter().any(|old| same_authored_problem(old, problem)) { return false; }
            if self.prompt_declaration.is_some()
                && self.root_subject == Some(subject)
                && *source_path == self.root_ref().resolved_path
                && prompt_shape_problem(problem)
            {
                return false;
            }
            if let Some(id) = held(problem) {
                represented.get_or_insert(id);
                return false;
            }
            let occurrence = owner.task.as_ref().map(|task| task.as_str());
            let held_at = |kind| child_grammar.shapes.contains(&(
                occurrence, source_path.as_path(),
                problem.instance_path.segments().to_vec(), kind,
            ));
            if problem.default.is_some() || problem.caller_file.is_some() {
                return true;
            }
            let child_equivalent = if matches!(problem.code, ValidationProblemCode::RemovedKey | ValidationProblemCode::UnknownKey) {
                !problem.offending_properties.is_empty() && problem.offending_properties.iter().all(|key| child_grammar.keys.contains(&(
                    occurrence, source_path.as_path(), problem.path.as_str(), key.as_str(), problem.code.diagnostic_code(),
                )))
            } else {
                schema_shape(problem).is_some_and(held_at)
            };
            !child_equivalent
        }).collect();
        if remaining.is_empty() && !violations.is_empty() {
            if represented.is_none() {
                self.covered_owner_schemas.push(CoveredOwnerSchema {
                    occurrence: owner.task.as_ref().map(ToString::to_string),
                    document: owner.document.clone(),
                    problems: violations.clone(),
                });
            }
            return represented;
        }
        let narrowed = remaining.len() < violations.len();
        let first_path = remaining.first().map(|problem| problem.path.as_str())
            .or_else(|| problems.first().map(String::as_str));
        if !narrowed && first_path.is_none_or(|pointer| !pointer.starts_with('/')) {
            return self.push_failure(subject, &owner.failure, trail, None);
        }
        let code = claudine::diagnostics::as_diagnostic(&owner.failure.error).map_or(INTERNAL_BUG, |known| known.code());
        let hint = owner.failure.error.remedy();
        let message = if narrowed {
            let problems = remaining.iter().map(|problem| {
                if problem.path.is_empty() { problem.message.clone() } else { format!("{}: {}", problem.path, problem.message) }
            }).collect::<Vec<_>>().join("; ");
            format!("schema validation failed for {}: {problems}", biscuit_file::to_forward_slash_string(source_path))
        } else {
            owner.failure.error.to_string()
        };
        let mut diagnostic = Diagnostic::projected(code, Severity::Error, message, hint);
        if remaining.is_empty() {
            let pointer = simplified_schema::JsonPointer::parse(first_path.unwrap_or_default());
            diagnostic.source = Some(self.locate_schema_pointer(source_path, pointer.segments(), None, true));
            owner.failure.error.attach_user_event(&mut diagnostic);
        } else {
            let problems_with_sites = remaining.iter().map(|&problem| {
                (problem, self.schema_problem_site(source_path, problem, None))
            });
            darkmatter::user_events::document_schema::validation_problems(&mut diagnostic, problems_with_sites, false);
        }
        if self.root_subject == Some(subject) && *source_path == self.root_ref().resolved_path {
            for key in &self.assigned_at_run {
                if remaining.iter().any(|problem| problem.instance_path.segments().first() == Some(key)) {
                    diagnostic = diagnostic.with_note(format!(
                        "`{key}` was supplied by {}",
                        claudine::composition::runtime_set_supplier().noun(),
                    ));
                }
            }
        }
        let id = self.sink.push(subject, if trail.is_empty() { diagnostic } else { diagnostic.with_trail(trail) });
        let properties = if narrowed { remaining.iter().map(|problem| problem.path.clone()).collect() } else { problems.clone() };
        self.owner_schema_fields.insert(id, properties);
        Some(id)
    }

    /// The evidence for `problem` with `document`'s effective value.
    fn schema_problem_site(
        &self, document: &Path, problem: &ValidationProblem, task: Option<&PromptTask<'_>>,
    ) -> ValidationProblemSite {
        let file_only = || DiagnosticSource::file_only(Some(document.to_path_buf()));
        if problem.default.is_some() || problem.caller_file.is_some()
            || problem.evidence == Some(ValidationEvidence::DefaultPreparationFailed)
        {
            return ValidationProblemSite { source: Some(file_only()), ..Default::default() };
        }
        if let Some(key) = problem.instance_path.segments().first() {
            // Preparation folds explicit task input over the values retained
            // by the run, and an invocation setter over that input.
            if let Some(task) = task.filter(|task| task.with_evaluated.contains_key(key) && !self.setter_decides(key)) {
                let supplier = claudine::composition::task_with_supplier(key);
                let source = self.with_field_source(task, key, true)
                    .unwrap_or_else(|| DiagnosticSource::file_only(Some(task.task_path.clone())));
                return ValidationProblemSite {
                    source: Some(source), supply: Some(supplier.site()), origin: Some(supplier.origin()),
                    ..Default::default()
                };
            }
            // A write the root's `initialize` made is the root's own value
            // and what every document it calls inherits.
            if self.assigned_at_run.contains(key) {
                let supplier = claudine::composition::runtime_set_supplier();
                return ValidationProblemSite {
                    source: Some(file_only()), supply: Some(supplier.site()), origin: Some(supplier.origin()),
                    ..Default::default()
                };
            }
            if let Some(value) = self.setters.get(key) {
                let supplier = claudine::composition::setter_supplier(key, value);
                return ValidationProblemSite {
                    source: Some(file_only()), supply: Some(SupplySite::Setter), origin: Some(EventOrigin::Caller),
                    setter: supplier.setter_argument().map(str::to_string),
                    ..Default::default()
                };
            }
        }
        // A list's minimum length belongs to its declaration even when its
        // first item starts on the next line.
        let at_value = !matches!(problem.evidence, Some(ValidationEvidence::MinimumItems(_)))
            && problem.offending_property.is_none();
        let source = self.locate_schema_pointer(
            document, problem.instance_path.segments(), problem.offending_property.as_deref(), at_value,
        );
        ValidationProblemSite { source: Some(source), ..Default::default() }
    }

    pub(super) fn schema_problem_source(
        &self, document: &Path, problem: &ValidationProblem, task: Option<&PromptTask<'_>>,
    ) -> DiagnosticSource {
        self.schema_problem_site(document, problem, task).source.expect("schema problem has a file")
    }

    /// A body preview or root probe can reach schema evidence already
    /// reported by the grammar. Preserve independent schema constraints.
    pub(super) fn report_repeated_body_schema(
        &mut self, task: &PromptTask<'_>, error: &CompositionError, stopped_preview: bool,
    ) -> bool {
        let Some(covered) = self.covered_body_owner.and_then(|index| self.covered_owner_schemas.get(index)) else {
            return false;
        };
        let document = &task.prompt.resolved_path;
        if covered.document != *document {
            return false;
        }
        let violations = match error.presented() {
            CompositionError::SchemaValidation { source_path, violations, .. } if source_path == document => violations,
            CompositionError::ComposeFailed(darkmatter::markdown::MarkdownError::SchemaValidationFailed { problems, .. }) => problems,
            _ => return false,
        };
        let covered_here = |problem: &ValidationProblem| {
            covered.problems.iter().any(|held| same_authored_problem(held, problem))
        };
        let remaining: Vec<_> = violations.iter().filter(|problem| !covered_here(problem)).collect();
        if remaining.len() == violations.len() {
            return false;
        }
        if let Some(first) = remaining.first() {
            let details = remaining.iter().map(|problem| format!("{}: {}", problem.path, problem.message)).collect::<Vec<_>>().join("; ");
            let message = format!("schema validation failed for {}: {details}", biscuit_file::to_forward_slash_string(document));
            let code = claudine::diagnostics::as_diagnostic(error).map_or(INTERNAL_BUG, |known| known.code());
            let mut row = Diagnostic::projected(code, Severity::Error, message, first.hint.clone())
                .with_trail(task.trail.clone());
            let problems_with_sites = remaining.iter().map(|&problem| {
                (problem, self.schema_problem_site(document, problem, Some(task)))
            });
            darkmatter::user_events::document_schema::validation_problems(&mut row, problems_with_sites, false);
            self.push_row(task.subject, row);
        } else if stopped_preview && let Some(first) = violations.first() {
            let source = self.schema_problem_source(document, first, Some(task));
            let reason = format!("{} has a task failure already reported by the sequence check", shown(document, self.launch_dir.as_deref()));
            let id = self.not_checked(task.subject, "preview", &reason, None);
            self.sink.add_related(id, darkmatter::findings::DiagnosticRelated {
                message: "the sequence check reported the task failure here".to_string(),
                source,
            });
        }
        true
    }

    fn check_task(&mut self, task: &CheckedTask, keys: &[&KeyVerdict], rows: &mut Vec<MissingRow>) {
        let site = &task.site;
        // A data row selected by another file is located where it was
        // written; it resolves from the file that selected it.
        let (authored_file, authored_property) = site.authored();
        let terminal = task.terminal_executable();
        let container = matches!(terminal, Some(ExecutableField::Group | ExecutableField::Sequence));
        if !container {
            self.tasks += 1;
        }
        // A nested task is labeled by the tasks it sits in, so occurrences
        // of one referenced file's tasks read apart.
        let label = site.frames.iter().map(|frame| frame.name.as_str()).chain([site.name.as_str()])
            .collect::<Vec<_>>().join(" → ");
        let subject = self.sink.register_subject(Subject::construct(
            "task",
            label,
            authored_property,
            Some(authored_file.to_path_buf()),
        ));
        self.task_subjects.insert(site.identity.as_str().to_string(), subject);
        let trail = site_trail(site);
        self.subject_trails.insert(subject, trail.clone());
        if let Some(advisory) = task.agent_advisory
        {
            let finding = claudine::composition::report_diagnostics::agent_advisory_diagnostic(
                advisory, authored_file, authored_property,
            ).with_trail(trail.clone());
            self.sink.push(subject, finding);
        }
        for warning in claudine::composition::report_diagnostics::composition_warning_diagnostics(&task.warnings) {
            self.sink.push(subject, warning.with_trail(trail.clone()));
        }
        // A verdict on an object this task's file authors names its key in
        // the trail; one on a file the task's reference read names the task.
        let (inside, read): (Vec<&KeyVerdict>, Vec<&KeyVerdict>) =
            keys.iter().partition(|verdict| verdict.file == authored_file);
        self.push_key_rows(subject, &trail, &inside, true);
        self.push_key_rows(subject, &trail, &read, false);
        let step = task.item.as_object().cloned().unwrap_or_default();

        let executables: Vec<ExecutableField> = step.keys().filter_map(|key| ExecutableField::from_key(key)).collect();
        let referenced_prompt = match task.referenced_task.as_ref() {
            Some((ExecutableField::Compose | ExecutableField::InlineCompose | ExecutableField::Prompt, path)) => Some(path.as_path()),
            _ => None,
        };
        if is_sequence_item(&site.property) {
            for (key, noun) in [("agent", "provider"), ("model", "model")] {
                if let Some(value) = step.get(key) {
                    let written = scalar_text(value);
                    let field = task_field_path(task, vec![YamlPathSegment::Key(key.into())]);
                    let source = if field.is_empty() {
                        DiagnosticSource::file_only(Some(authored_file.to_path_buf()))
                    } else {
                        self.locate_path(authored_file, &field, false)
                    };
                    // Where the selection belongs, as the token and file the template words.
                    let (placement, placed_in) = match (executables.as_slice(), task.referenced_task.as_ref()) {
                        ([], _) => ("composed_document", None),
                        ([ExecutableField::Compose | ExecutableField::InlineCompose | ExecutableField::Prompt], _) => ("task_with", None),
                        ([ExecutableField::Task], Some((ExecutableField::Compose | ExecutableField::InlineCompose | ExecutableField::Prompt, _))) => {
                            ("referenced_task_with", referenced_prompt.map(|path| super::outcome::shown(path, self.launch_dir.as_deref())))
                        }
                        ([ExecutableField::Group | ExecutableField::Sequence], _)
                        | ([ExecutableField::Task], Some((ExecutableField::Group | ExecutableField::Sequence, _))) => ("child_with", None),
                        _ => ("unread", None),
                    };
                    let mut facts = serde_json::json!({"reason":"selection_key_as_data", "property":key, "value":value, "placement":placement});
                    if let Some(file) = placed_in { facts["file"] = file.into(); }
                    let finding = classified(Diagnostic::actionable(
                        SELECTION_KEY_AS_DATA,
                        Severity::Warning,
                        format!("`{key}: {written}` is step data (read as `seq.{key}`), not the task's {noun}"),
                        match (executables.as_slice(), task.referenced_task.as_ref()) {
                            ([], _) => format!("to choose the {noun}, set `{key}:` in the frontmatter of the document this step composes"),
                            ([ExecutableField::Compose | ExecutableField::InlineCompose | ExecutableField::Prompt], _) => format!("to choose the {noun}, set `{key}:` in the task's `with:` or provide a fallback in `default-values:`"),
                            ([ExecutableField::Task], Some((ExecutableField::Compose | ExecutableField::InlineCompose | ExecutableField::Prompt, _))) => {
                                let location = prompt_inputs_location(referenced_prompt, self.launch_dir.as_deref());
                                format!("to choose the {noun}, set `{key}:` in {location}")
                            }
                            ([ExecutableField::Group | ExecutableField::Sequence], _)
                            | ([ExecutableField::Task], Some((ExecutableField::Group | ExecutableField::Sequence, _))) => {
                                format!("to choose the {noun}, put `{key}:` in the `with:` of the child prompt task that needs it")
                            }
                            _ => format!("remove `{key}:` if the sequence does not read `seq.{key}`"),
                        },
                    ), "parameters/invalid-value", facts)
                    .with_source(source)
                    .with_trail(task_field_trail(task, &trail, authored_file, &field));
                    self.sink.push(subject, finding);
                }
            }
        }

        let state_row = task.failures.iter().any(|failure| {
            matches!(failure.error.presented(), CompositionError::MarkdownRowAction { .. })
        });
        if executables.len() > 1 && !state_row {
            let keys: Vec<String> = executables.iter().map(|field| format!("`{}`", field.key())).collect();
            let blocker = self.sink.push(
                subject,
                classified(Diagnostic::actionable(
                    MULTIPLE_EXECUTABLES,
                    Severity::Error,
                    format!("this task names more than one executable: {}", keys.join(", ")),
                    "keep exactly one executable per task, and move the others into their own tasks",
                ), "sequence/conflict", serde_json::json!({
                    "reason": "exclusive_executable",
                    "executables": executables.iter().map(|field| field.key()).collect::<Vec<_>>(),
                }))
                .with_source(self.locate_task_field(task, Vec::new(), true))
                .with_trail(trail.clone()),
            );
            self.not_checked(subject, "task", "more than one executable", Some(blocker));
            return;
        }

        let mut command_blocker = None;
        if !task.failures.is_empty() {
            let mut blocker = None;
            let stopped_before_children = task.admission_failure.filter(|_| !task.children_reached);
            for (index, failure) in task.failures.iter().enumerate() {
                let stopped = stopped_before_children == Some(index);
                let id = self.push_failure(subject, failure, trail.clone(), Some(task));
                if stopped {
                    blocker = id;
                }
                if terminal == Some(ExecutableField::Shell)
                    && matches!(failure.error, CompositionError::ShellApprovalUnavailable { .. })
                {
                    command_blocker = command_blocker.or(id);
                }
            }
            if let Some(index) = stopped_before_children {
                let failure = &task.failures[index];
                // A launch-time dependency is already reported by `push_failure`.
                if failure.error.deferral_reason().is_some() || failure.pending.is_some() {
                    return;
                }
                let unread = "the task could not be read";
                match terminal {
                    Some(ExecutableField::Compose | ExecutableField::InlineCompose | ExecutableField::Prompt) => {
                        let unread = if failure.finding.is_some() { "the prompt file could not be read" } else { unread };
                        self.unchecked_prompt(subject, unread, blocker);
                    }
                    Some(ExecutableField::Sequence) => {
                        self.not_checked(subject, "tasks", "the sequence list could not be read", blocker);
                    }
                    Some(ExecutableField::Group) => {
                        self.not_checked(subject, "tasks", "the group list could not be read", blocker);
                    }
                    Some(ExecutableField::Shell) => {
                        self.not_checked(subject, "command", unread, blocker);
                    }
                    Some(ExecutableField::SideEffect) => {
                        self.not_checked(subject, "side effect", unread, blocker);
                    }
                    Some(ExecutableField::Task) | None => {
                        self.not_checked(subject, "task", unread, blocker);
                    }
                }
                return;
            }
        }

        if task.deferred_target {
            return;
        }

        let step_agent = step.get("agent");
        match (terminal, &task.prompt) {
            (None, _) => self.check_body_task(task, subject, trail, rows),
            (_, Some(prompt)) => {
                let Some(document) = self.load_document(subject, prompt, &trail) else { return };
                // An input its sequence is missing reaches the task as that
                // run's answer: what reads it, or a `with:` value derived
                // from it, stays as written; the rest is checked.
                let absent: Vec<_> = self
                    .waiting_prompts
                    .get(&(site.file.clone(), site.property.clone()))
                    .into_iter()
                    .flatten()
                    .map(|name| (name.clone(), DeferralReason::MissingInput { name: name.clone() }))
                    .collect();
                let with_source = match referenced_prompt {
                    Some(path) => (path, vec![YamlPathSegment::Key("with".into())]),
                    None => (authored_file, task_field_path(task, vec![YamlPathSegment::Key("with".into())])),
                };
                let prompt_task = PromptTask {
                    subject,
                    trail,
                    prompt: &document,
                    mode: task.prompt_mode.expect("an explicit prompt has a graph-backed mode"),
                    with_evaluated: task.with_evaluated.clone(),
                    with_source: (!with_source.1.is_empty()).then_some(with_source),
                    // An invocation setter decides its key for every document,
                    // so a `with:` entry for it that is only known later
                    // leaves nothing to wait for.
                    with_late: task.with_late.iter()
                        .filter(|key| !self.setter_decides(key))
                        .cloned().collect(),
                    caller_inputs: task.reference.as_ref().and_then(|reference| reference.call.as_ref()),
                    step_agent,
                    referenced_prompt,
                    selection: Self::task_hints(task),
                    label: site.name.clone(),
                    task_path: site.file.clone(),
                    written: self.written_before_called(task, &document),
                    own_rewritten: self.invocation.as_ref()
                        .map(|invocation| initialized::own_rewrites(&document, invocation).keys.into_iter().collect())
                        .unwrap_or_default(),
                    in_loop: self.looping.contains(task.site.identity.as_str()),
                    in_group: task.in_group(),
                    seq: task.seq.clone(),
                    absent,
                    // A prompt task's barrier composes its document before
                    // the run drops anything, and refuses an invalid value.
                    drops_invalid_optionals: false,
                    earlier: task.reference.as_ref().map_or(EarlierCheck::None, EarlierCheck::Discovery),
                    turn_writes: task.turn_writes.clone(),
                    allow_empty_body: false,
                    launch: LaunchStage::Task,
                    // A group's direct leg without its own takes the group's.
                    operation: match &task.declared_operation {
                        Some(operation) => TaskOperation::Known(operation.clone()),
                        None if site.frames.last().is_some_and(|frame| frame.terminal_executable == Some(ExecutableField::Group)) => {
                            TaskOperation::FromGroup
                        }
                        _ => TaskOperation::None,
                    },
                    completion: task.completion.as_ref().map_or(CompletionRead::None, CompletionRead::Checked),
                };
                self.check_task_prompt(&prompt_task, rows);
            }
            (Some(ExecutableField::Shell), None) => {
                let reason = if command_blocker.is_some() { "the shell command was refused" } else { "a dry run runs no commands" };
                self.not_checked(subject, "command", reason, command_blocker);
            }
            (Some(ExecutableField::SideEffect), None) => {
                self.not_checked(subject, "side effect", "a dry run dispatches no side effects", None);
            }
            // A container's children are checked at their own occurrences.
            (Some(_), None) => {}
        }
    }

    /// A task with no executable, which composes its document's body or
    /// inline prompt together with the document's sections.
    fn check_body_task(
        &mut self,
        task: &CheckedTask,
        subject: SubjectId,
        trail: Trail,
        rows: &mut Vec<MissingRow>,
    ) {
        let site = &task.site;
        let root_step = site.frames.is_empty();
        if root_step && let Some(blocker) = self.prompt_declaration {
            self.not_checked(subject, "preview", "the invocation's prompt declaration was refused", Some(blocker));
            return;
        }
        let prompt_path = self.body_prompt_path(site);
        let is_root = self.root_ref().resolved_path == prompt_path;
        // A root step can compose a YAML invocation. A nested body goes
        // through the prompt task runner's Markdown reader.
        let document = if is_root && (root_step || !composition::is_yaml_source(prompt_path)) {
            self.root_ref().clone()
        } else {
            match self.load_document(subject, &site.file, &trail) {
                Some(document) => document,
                None => return,
            }
        };
        let label = shown(&document.resolved_path, self.launch_dir.as_deref());
        let authored = document.markdown.frontmatter().as_map();
        let mode = if root_step {
            self.sequence_prompt_mode
        } else {
            task.prompt_mode.expect("a nested body step has a graph-backed mode")
        };
        let inline = mode == composition::CompositionMode::InlineFrontmatterPrompt;
        // Composition reads sections from the document's frontmatter under
        // the caller's values (a setter, the root's `initialize` writes, or
        // a runtime write in a real run's report). A step's own data is
        // `seq.*` and adds none.
        let has_sections = ["prologue", "epilogue"].into_iter().any(|key| {
            authored.contains_key(key)
                || self.setters.get(key).is_some_and(|value| !value.is_null())
                || self.root_initialize.assigns(key)
        });
        // Phase 1c judges root steps before any task runs. A nested body is
        // first opened at its turn, after its container's entry events.
        let has_late_text = !root_step && {
            let path = &document.resolved_path;
            let session = self.prompt_turn_session(path, task.turn_writes.as_ref(), None);
            ["prologue", "epilogue"].iter().any(|key| session.rewritten_field(path, key).is_some())
                || session.appended_body(path).is_some()
        };
        let bodyless = !inline
            && !has_sections
            && !has_late_text
            && (composition::is_yaml_source(&document.resolved_path)
                || darkmatter::markdown::render_tree::embedded::without_embedded_metadata(document.markdown.content())
                    .trim()
                    .is_empty());
        if bodyless {
            let why = if composition::is_yaml_source(&document.resolved_path) {
                "and a YAML file has no body"
            } else {
                "and its body is empty"
            };
            let source = self.task_anchor(task);
            let blocker = self.sink.push(
                subject,
                classified(Diagnostic::actionable(
                    NO_EXECUTABLE,
                    Severity::Error,
                    format!("this task has no executable, so it would compose the body of {label}, {why}"),
                    {
                        let named: Vec<String> = [ExecutableField::Compose, ExecutableField::InlineCompose, ExecutableField::Prompt]
                            .into_iter()
                            .map(|field| {
                                let article = if field.noun().starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
                                format!("{article} {} (`{}: ./{}.md`)", field.noun(), field.key(), site.name)
                            })
                            .collect();
                        format!("add an executable that names a document: {}, or {}", named[..2].join(", "), named[2])
                    },
                ), "sequence/missing", serde_json::json!({
                    "reason": "no_executable", "document": label,
                    "yaml_source": composition::is_yaml_source(&document.resolved_path),
                }))
                .with_source(source)
                .with_trail(trail),
            );
            self.unchecked_prompt(subject, "no executable", Some(blocker));
            return;
        }
        self.sink.push(
            subject,
            Diagnostic::projected(
                NO_EXECUTABLE,
                Severity::Info,
                if inline {
                    format!("this task has no executable, so it composes the `prompt` of {label}")
                } else {
                    format!("this task has no executable, so it composes the body of {label}")
                },
                None,
            )
            .with_trail(trail.clone()),
        );
        // A section the root's `initialize` writes names its target only at
        // launch, so the root step's emptiness is not judged without it.
        for key in ["prologue", "epilogue"] {
            if root_step && self.root_initialize.assigns(key) {
                let reason = DeferralReason::WrittenAtLaunch { name: key.to_string() };
                self.session().declare_rewritten_field(&document.resolved_path, Some(key), reason);
            }
        }
        let prompt_task = PromptTask {
            subject,
            trail,
            prompt: &document,
            mode,
            with_evaluated: Map::new(),
            with_source: None,
            with_late: Vec::new(),
            // A nested body reads its container's call, an inline list's
            // included, as the step's turn folds it.
            caller_inputs: task.reference.as_ref().and_then(|reference| reference.call.as_ref())
                .or(task.body_call.as_ref()),
            step_agent: None,
            referenced_prompt: None,
            selection: self.body_hints(task),
            label: site.name.clone(),
            task_path: document.resolved_path.clone(),
            written: self.written_before(task),
            own_rewritten: Vec::new(),
            in_loop: self.looping.contains(task.site.identity.as_str()),
            in_group: task.in_group(),
            seq: task.seq.clone(),
            // A root step composes the root as a direct composition does; a
            // nested body step runs through a prompt task's barrier.
            drops_invalid_optionals: root_step,
            earlier: if root_step {
                EarlierCheck::Probe { written: self.root_initialize.probe_written() }
            } else {
                EarlierCheck::None
            },
            turn_writes: task.turn_writes.clone(),
            allow_empty_body: false,
            launch: if root_step { LaunchStage::RootStep } else { LaunchStage::Task },
            operation: TaskOperation::None,
            // The walk judges a root step and a nested body step whose
            // call it recorded; any other nested body step is judged from
            // its preview, with its events masked.
            completion: match (&task.completion, root_step) {
                (Some(completion), _) => CompletionRead::Checked(completion),
                (None, true) => CompletionRead::None,
                (None, false) => CompletionRead::MaskedBody,
            },
            // The document's own inputs are its owner's, reported once.
            absent: if is_root {
                self.root_absent.clone()
            } else {
                self.owner_missing
                    .get(&document.resolved_path)
                    .into_iter()
                    .flatten()
                    .map(|name| (name.clone(), DeferralReason::MissingInput { name: name.clone() }))
                    .collect()
            },
        };
        if root_step {
            // This preview is Phase 1c's probe at the step's position.
            self.root_positions.recording = Some(subject);
            self.check_prompt_task(&prompt_task);
            self.root_positions.recording = None;
        } else if is_root {
            self.check_prompt_task(&prompt_task);
        } else {
            self.check_task_prompt(&prompt_task, rows);
        }
    }

    /// The invocation document before a step position or launch target is
    /// bound. Its passive reference walk also uses this view of the root.
    fn root_probe_task<'a>(&self, root: &'a ResolvedCompositionSource, subject: SubjectId) -> PromptTask<'a> {
        PromptTask {
            subject,
            trail: Trail::default(),
            prompt: root,
            mode: self.sequence_prompt_mode,
            with_evaluated: Map::new(),
            with_source: None,
            with_late: Vec::new(),
            caller_inputs: None,
            step_agent: None,
            referenced_prompt: None,
            selection: selection::TaskHints::Document,
            label: self.root_label(),
            task_path: root.resolved_path.clone(),
            seq: None,
            absent: self.root_absent.clone(),
            written: Vec::new(),
            own_rewritten: Vec::new(),
            in_loop: false,
            in_group: false,
            drops_invalid_optionals: true,
            earlier: EarlierCheck::None,
            turn_writes: None,
            allow_empty_body: true,
            launch: LaunchStage::Probe(LaunchIdentity::None),
            operation: TaskOperation::None,
            completion: CompletionRead::None,
        }
    }

    /// Phase 1c's probe of the invocation document, which a real run makes
    /// at every root step's position, in order, before any task starts,
    /// whatever executable the step names (a step naming one accepts an
    /// empty body), and which stops the run at the first position it
    /// refuses. A root step composing the root's own body makes the probe
    /// at its position in its preview ([`EarlierCheck::Probe`]); every
    /// other position is probed here, reporting under the root what no
    /// body step's preview already reported ([`RootPositions`]).
    ///
    /// Each reachable position is probed, a refusing one's successors
    /// too, since no position's composition reads another's. The
    /// independent inclusion walk needs no valid position, as a real
    /// run's pre-flight walks it with none bound. The walk also runs
    /// when the root's own verdict failed, leaving the composition
    /// `not checked`. An empty plan probes nothing.
    fn probe_root(&mut self, check: &SequenceCheck) {
        if self.purpose == Purpose::Advisory {
            return;
        }
        let root = self.root_ref().clone();
        let steps: Vec<&CheckedTask> = check.tasks.iter().filter(|task| task.site.frames.is_empty()).collect();
        if steps.is_empty() {
            return;
        }
        let subject = self.root_subject();
        let written = self.root_initialize.probe_written();
        // Explicit steps that launch a provider probe under its identity.
        let identity_at = |check: &Self, step: &CheckedTask| {
            let selected = check.task_subjects.get(step.site.identity.as_str()).and_then(|subject| check.identities.get(subject));
            match (selected, step.executable) {
                (Some(identity), _) => identity.clone(),
                (None, Some(ExecutableField::Compose | ExecutableField::InlineCompose | ExecutableField::Prompt)) => LaunchIdentity::AtLaunch,
                (None, _) => LaunchIdentity::None,
            }
        };
        let probe_at = |check: &Self, step: &CheckedTask| PromptTask {
            seq: step.seq.clone(),
            written: written.clone(),
            own_rewritten: Vec::new(),
            in_loop: check.looping.contains(step.site.identity.as_str()),
            launch: LaunchStage::Probe(identity_at(check, step)),
            ..check.root_probe_task(&root, subject)
        };
        let probed: Vec<&CheckedTask> = steps
            .iter()
            .copied()
            .filter(|step| step.executable.is_some() && !step.failures.iter().any(|failure| {
                matches!(failure.error.presented(), CompositionError::MarkdownRowAction { .. })
            }))
            .collect();
        // A child verdict can already represent every failure from this
        // schema. The probe still checks its own inputs against that evidence.
        let covered = self.covered_owner_schemas.iter().rposition(|verdict| {
            verdict.occurrence.is_none() && verdict.document == root.resolved_path
        });
        let owner_failed = !self.root_verdict_deferred
            && covered.is_none()
            && check.owner_failures.iter().any(|owner| owner.task.is_none() && owner.document == root.resolved_path);
        let blocker = self
            .owner_blocks
            .iter()
            .find(|(owner, _, document)| owner.is_none() && *document == root.resolved_path)
            .map(|(_, id, _)| *id);
        // When all positions are invalid, no body preview reached the
        // independent reference walk.
        if self.prompt_declaration.is_none() && probed.is_empty() && steps.iter().any(|step| step.failures.is_empty()) {
            return;
        }
        self.root_positions.probing = Some(subject);
        // A configuration that does not load is what the walk itself reads
        // (`network`, the permissions), so nothing is walked under it.
        let walked = match blocker {
            Some(blocker) if self.configuration_blocks(blocker) => Default::default(),
            _ => {
                let task = self.root_probe_task(&root, subject);
                if owner_failed || self.prompt_declaration.is_some() {
                    self.reference_only_rows(&task, &[])
                } else {
                    self.reference_rows(&task, &[])
                }
            }
        };
        if let Some(blocker) = self.prompt_declaration {
            if !probed.is_empty() {
                self.not_checked(subject, "composition", "the invocation's prompt declaration was refused", Some(blocker));
            }
            self.root_positions.probing = None;
            return;
        }
        if owner_failed {
            let reason = match blocker {
                Some(blocker) => self.blocked_reason(blocker, &root.resolved_path),
                None => format!("{} failed its own checks", shown(&root.resolved_path, self.launch_dir.as_deref())),
            };
            self.not_checked(subject, "composition", &reason, blocker);
            self.root_positions.probing = None;
            return;
        }
        let several = steps.len() > 1;
        self.covered_body_owner = covered;
        for step in probed {
            if several {
                let (_, property) = step.site.authored();
                let source = self.task_anchor(step);
                self.root_positions.position = Some(darkmatter::findings::DiagnosticRelated {
                    message: format!("met composing {} for step `{}` ({property})", self.root_label(), step.site.name),
                    source,
                });
            }
            let task = probe_at(self, step);
            self.probe(&task, &walked.rows);
            self.root_positions.position = None;
        }
        self.covered_body_owner = None;
        self.root_positions.probing = None;
    }

    /// Whether the root's own values prepare once what the launch identity
    /// decides (`AGENT`, `MODEL`, `ctx.agent`, `ctx.model`) is left for
    /// launch: the failure the walk's discovery met, which binds no
    /// identity, is then Phase 1c's to decide at each position.
    fn root_verdict_awaits_launch(&mut self, root: &ResolvedCompositionSource) -> bool {
        let task = PromptTask {
            subject: self.root_subject(),
            trail: Trail::default(),
            prompt: root,
            mode: self.sequence_prompt_mode,
            with_evaluated: Map::new(),
            with_source: None,
            with_late: Vec::new(),
            caller_inputs: None,
            step_agent: None,
            referenced_prompt: None,
            selection: selection::TaskHints::Document,
            label: self.root_label(),
            task_path: root.resolved_path.clone(),
            seq: None,
            absent: Vec::new(),
            written: self.root_initialize.probe_written(),
            own_rewritten: Vec::new(),
            in_loop: false,
            in_group: false,
            drops_invalid_optionals: true,
            earlier: EarlierCheck::None,
            turn_writes: None,
            allow_empty_body: true,
            launch: LaunchStage::Probe(LaunchIdentity::AtLaunch),
            operation: TaskOperation::None,
            completion: CompletionRead::None,
        };
        let session = self.session();
        for name in &task.written {
            session.defer_written(name, DeferralReason::WrittenAtLaunch { name: name.clone() });
        }
        let Some(options) = self.passive_prepare_options(&task, session, true) else { return false };
        matches!(
            composition::sequence::document::prepare_prompt_values_with_schema(root, options, task.mode),
            Ok(_) | Err(CompositionError::MissingProperties { .. })
        )
    }

    /// What `task`'s prompt reads that the run writes before the task
    /// composes: every key the graph's lifecycle may write (the graph's one
    /// rule, which also moves provider prediction to launch), the whole
    /// `group` root inside a group (bound at the group's start, from the
    /// `variables` it rereads then), and, for a sequence step, the
    /// `seq` members only its turn knows. The step's position, name, and
    /// neighbors stay known, and so do the outputs of a first step outside
    /// any loop: none yet.
    fn written_before(&self, task: &CheckedTask) -> Vec<String> {
        let mut written = self.runtime_written.clone();
        if task.in_group() {
            written.push("group".to_string());
        }
        if let Some(seq) = &task.seq {
            let first = seq.get("index").and_then(Value::as_u64) == Some(1)
                && !self.looping.contains(task.site.identity.as_str());
            written.extend(
                claudine::composition::LAUNCH_TIME_SEQ_MEMBERS
                    .iter()
                    .filter(|member| !(first && **member == "seq.outputs"))
                    .map(|member| (*member).to_string()),
            );
        }
        written
    }

    /// [`Self::written_before`] for a task that calls `document`, less each
    /// key the document authors itself: its own value outranks what the
    /// calling scope writes, so the write never reaches it. A key the task's
    /// `with:` names stays, since that input replaces the authored value,
    /// and so does an authored mapping, which the written value still fills.
    /// A key only the root's `initialize` or `start` writes stays only when
    /// that write reaches the document ([`Check::root_write_reaches_call`]).
    fn written_before_called(&self, task: &CheckedTask, document: &ResolvedCompositionSource) -> Vec<String> {
        let authored = document.markdown.frontmatter().as_map();
        let call = task.reference.as_ref().and_then(|reference| reference.call.as_ref());
        let mut written = self.written_before(task);
        written.retain(|key| {
            let own = authored.get(key).is_none_or(|value| value.is_null() || value.is_object())
                || task.with_evaluated.contains_key(key)
                || task.with_late.contains(key);
            let root_entry_only = self.runtime_written.contains(key) && !self.written_beyond_root_entry.contains(key);
            own && (!root_entry_only || self.root_write_reaches_call(document, &task.with_evaluated, &task.with_late, call, key))
        });
        written
    }

    /// Whether `task` runs inside a looping container: the root, an inline
    /// container or group object, or a referenced sequence document that
    /// declares `loop:`. Its `loop.*` values are its pass's.
    fn in_loop(&self, task: &CheckedTask, tasks: &[CheckedTask]) -> bool {
        let loops = |value: &Value| value.get("loop").is_some_and(|value| !value.is_null());
        self.root.as_ref().is_some_and(|root| root.markdown.frontmatter().as_map().get("loop").is_some_and(|value| !value.is_null()))
            || task.site.frames.iter().any(|frame| {
                tasks.iter().find(|enclosing| enclosing.site.identity == frame.identity).is_some_and(|enclosing| {
                    loops(&enclosing.item)
                        || enclosing.item.get("group").is_some_and(loops)
                        || enclosing.sequence_document.as_ref().is_some_and(|(_, frontmatter)| {
                            frontmatter.get("loop").is_some_and(|value| !value.is_null())
                        })
                })
            })
    }

    /// The provider, inputs, preview, and launch checks of a task's prompt.
    /// A missing input is its own finding; the preview keeps what reads it
    /// as written and composes the rest.
    pub(super) fn check_task_prompt(&mut self, task: &PromptTask<'_>, rows: &mut Vec<MissingRow>) {
        self.check_selection(task);
        self.check_task_inputs_and_preview(task, rows);
        self.check_launch(task);
    }

    /// The inputs and preview checks of a task's prompt, unless its owner's
    /// verdict failed.
    fn check_task_inputs_and_preview(&mut self, task: &PromptTask<'_>, rows: &mut Vec<MissingRow>) {
        if let Some((blocker, document)) = self.owner_blocked.clone() {
            // The real run's pre-flight walks the prompt's inclusions before
            // it judges the owner, so a failed owner does not hide them.
            if self.purpose != Purpose::Advisory && !self.configuration_blocks(blocker) {
                self.reference_only_rows(task, &[]);
            }
            let reason = self.blocked_reason(blocker, &document);
            self.not_checked(task.subject, "inputs and preview", &reason, Some(blocker));
            return;
        }
        let before = rows.len();
        self.prompt_inputs(task, rows);
        let missing: Vec<_> = rows[before..]
            .iter()
            .map(|row| (row.property.name.clone(), DeferralReason::MissingInput { name: row.property.name.clone() }))
            .collect();
        if let Some(blocker) = self.prompt_declaration_for(task) {
            self.reference_only_rows(task, &missing);
            self.not_checked(task.subject, "preview", "the invocation's prompt declaration was refused", Some(blocker));
            return;
        }
        self.preview(task, &missing);
    }

    fn unchecked_prompt(&mut self, subject: SubjectId, reason: &str, blocker: Option<FindingId>) {
        self.not_checked(subject, "provider", reason, blocker);
        self.not_checked(subject, "inputs", reason, blocker);
    }

    /// The document at `path`: the walk's read of a prompt, else this
    /// check's one read of the file, recording why it could not be read at
    /// each occurrence that needs it.
    fn load_document(&mut self, subject: SubjectId, path: &Path, trail: &Trail) -> Option<ResolvedCompositionSource> {
        if let Some(document) = self.loaded.get(path) {
            return Some(document.clone());
        }
        let invocation = self.invocation.clone()?;
        let raw = path.to_string_lossy().into_owned();
        match composition::resolve_composition_source_in_context(&raw, invocation.launch_file_resolution_context()) {
            Ok(document) => {
                self.loaded.insert(path.to_path_buf(), document.clone());
                Some(document)
            }
            Err(error) => {
                let blocker = self.push_error(subject, &error, trail.clone());
                self.unchecked_prompt(subject, "the prompt file could not be read", blocker);
                None
            }
        }
    }
}

#[cfg(test)]
#[path = "tasks/tests.rs"]
mod schema_aggregate_events;
