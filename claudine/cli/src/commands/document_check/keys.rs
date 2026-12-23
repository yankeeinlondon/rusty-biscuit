//! Claudine's schema-key verdicts on the documents a sequence check loaded,
//! judged once per file and attached to each task occurrence that uses them.

use std::cell::OnceCell;
use std::collections::HashSet;

use claudine::composition::CheckedTask;
use claudine::composition::sequence::SourceOperator;
use claudine::composition::sequence::data::SourceFormat;
use claudine::composition::sequence::preflight::{CheckedSource, SequenceCheck};
use darkmatter::markdown::compose::expression::{
    AccessStep, Expr, FmPath, StaticAccessRead, fm_namespace_path, is_reserved_namespace, parse,
    static_access_reads,
};
use simplified_schema::validation::JsonPointer;
use simplified_schema::{Prepared, ValidationEvidence, ValidationProblem, ValidationProblemCode};
use darkmatter::findings::TrailFrame;

use super::*;
use super::tasks::property_segments;

/// One key verdict of Claudine's shipped schemas on a loaded document,
/// judged once per invocation and attached to every task occurrence that
/// uses the object it names.
pub(super) struct KeyVerdict {
    /// The file it was judged in.
    pub(super) file: PathBuf,
    /// The owning object's instance path, as JSON Pointer segments.
    pub(super) owner: Vec<String>,
    /// The same path as the schema wrote it (`/sequence/1/group`).
    pub(super) instance_path: String,
    /// The key's display path, preserving literal data offset segments.
    property: String,
    /// The data selection that produced this verdict. Formal documents
    /// have one verdict shared by all occurrences.
    selection: Option<TaskIdentity>,
    /// Every key an aggregate refusal covers.
    pub(super) offending_keys: Vec<String>,
    /// Whether it refuses the key (removed or unknown), not advice.
    pub(super) refusal: bool,
    code: ValidationProblemCode,
    /// The row, located in [`Self::file`].
    pub(super) row: Diagnostic,
}

#[derive(PartialEq, Eq, Hash)]
pub(super) struct AuthoredKey {
    pub(super) file: PathBuf,
    pub(super) owner: String,
    pub(super) key: String,
    pub(super) code: &'static str,
}

pub(super) struct KeyedRow {
    pub(super) subject: SubjectId,
    pub(super) path: String,
    pub(super) id: FindingId,
}

impl KeyVerdict {
    pub(super) fn authored_keys(&self) -> impl Iterator<Item = AuthoredKey> + '_ {
        let code = self.code.diagnostic_code();
        self.offending_keys.iter().map(move |key| AuthoredKey {
            file: self.file.clone(), owner: self.instance_path.clone(), key: key.clone(), code,
        })
    }

}

fn authored_property(prefix: &str, owner: &[String], key: Option<&str>, mut row: Option<&Value>) -> String {
    use std::fmt::Write;

    let mut property = prefix.to_string();
    for segment in owner {
        let index = segment.parse::<usize>().ok().filter(|_| row.is_none_or(Value::is_array));
        if let Some(index) = index {
            let _ = write!(property, "[{index}]");
            row = row.and_then(|value| value.get(index));
        } else {
            if !property.is_empty() {
                property.push('.');
            }
            property.push_str(segment);
            row = row.and_then(|value| value.get(segment));
        }
    }
    if let Some(key) = key {
        if !property.is_empty() {
            property.push('.');
        }
        property.push_str(key);
    }
    property
}

/// An authored property such as `sequence[1].group` as JSON Pointer
/// segments.
pub(super) fn property_pointer(property: &str) -> Vec<String> {
    super::positions::segments(&property_segments(property))
}

/// The tasks `verdict` belongs to: every occurrence of the innermost task
/// its file authors at or above the object it names; else every task whose
/// reference read the part of the file holding that object (a task file, a
/// whole group or sequence file, a selected catalog entry). Empty for an
/// object no occurrence uses, such as an unselected catalog entry.
pub(super) fn key_owners(tasks: &[CheckedTask], verdict: &KeyVerdict) -> Vec<usize> {
    let encloses = |property: &str| verdict.owner.starts_with(&property_pointer(property));
    let direct: HashSet<_> = tasks.iter().enumerate().filter_map(|(index, task)| {
        let (file, property) = task.site.authored();
        let in_selection = match &verdict.selection {
            Some(selection) => task.site.identity == *selection
                || task.site.frames.iter().any(|frame| frame.identity == *selection),
            None => task.site.row.is_none(),
        };
        if !in_selection || file != verdict.file {
            return None;
        }
        let direct_match = if let Some(pointer) = &task.site.row_pointer {
            verdict.owner.starts_with(&super::positions::segments(pointer))
        } else {
            encloses(property)
        };
        direct_match.then_some(index)
    }).collect();

    // A reached child supersedes its own enclosing task. It cannot take the
    // verdict away from a separate occurrence that stopped at its reference.
    let enclosing: HashSet<_> = direct.iter().flat_map(|index| {
        tasks[*index].site.frames.iter().map(|frame| &frame.identity)
    }).collect();
    tasks.iter().enumerate().filter_map(|(index, task)| {
        let loaded = || verdict.selection.is_none() && task.loaded.iter().any(|loaded| {
            loaded.path == verdict.file && loaded.property.as_deref().is_some_and(encloses)
        });
        (!enclosing.contains(&task.site.identity) && (direct.contains(&index) || loaded())).then_some(index)
    }).collect()
}

impl Check {
    /// The authored key verdicts of a root or a whole referenced document.
    /// A referenced task, group, or catalog uses its registered kind schema.
    pub(super) fn judge_keys(&self, file: &Path, observed: Option<CheckedSource<'_>>) -> Vec<KeyVerdict> {
        let Some(invocation) = &self.invocation else { return Vec::new() };
        let Ok(source_context) = invocation.derive_source(file) else { return Vec::new() };
        let context = source_context.file_resolution_context();
        let schemas = claudine::composition::schema::bundle::with_claudine_registration(
            darkmatter::markdown::schemas::DarkmatterSchemas::new(context.clone()),
        );
        let root = observed.is_none().then(|| self.root_ref());
        // The graph reads these documents as data. A task file's `$schema`
        // can govern its inline container, but cannot add keys to the task.
        if let Some(source) = observed.as_ref()
            && let Some(markdown) = source.markdown
            && let Ok(Some(contract)) = schemas.prepare_registered_frontmatter_kind(markdown)
        {
            let report = contract.validate_data(source.value, &simplified_schema::PositionMap::new());
            let mut problems = keyed_problems(report.problems, report.key_advice);
            self.locate_schema_keys(file, &mut problems);
            return verdicts(file, problems, None);
        }
        let report = if let Some(markdown) = observed.as_ref().and_then(|source| source.markdown)
            .or_else(|| root.filter(|_| !composition::is_yaml_source(file)).map(|root| &root.markdown))
        {
            let positions = self.position_map(file);
            schemas.validate_with_source_positions(markdown, &positions).ok()
        } else if SourceFormat::for_path(file) == SourceFormat::Yaml {
            use darkmatter::markdown::schemas::YamlOutcome;
            use simplified_schema::yaml_documents::LoadedYamlDocument;
            let parsed = observed.as_ref().and_then(|source| {
                Some((source.text, source.yaml?))
            }).or_else(|| {
                let root = root?;
                Some((root.original_text.as_str(), self.root_yaml.as_ref()?))
            });
            let validation = parsed.and_then(|(text, yaml)| {
                let positions = self.position_map(file);
                let document = LoadedYamlDocument::admit_parsed(text, file, yaml.as_ref().clone(), positions).ok()?;
                schemas.validate_loaded_yaml_document(&document).ok()
            });
            match validation {
                Some(YamlOutcome::Validated(validation)) => Some(validation.report),
                _ => None,
            }
        } else {
            None
        };
        if let Some(report) = report {
            let problems = keyed_problems(report.problems, report.key_advice);
            self.retain_schema_keys(file, &problems);
            return verdicts(file, problems, None);
        }

        let Some(source) = observed else { return Vec::new() };
        let mut instance = std::borrow::Cow::Borrowed(source.value);
        let kind = match source.value.get("kind").and_then(Value::as_str) {
            Some(kind) => kind,
            None if source.value.get("sequence").is_some() => {
                if let Some(object) = instance.to_mut().as_object_mut() {
                    object.insert("kind".into(), Value::String("sequence".into()));
                }
                "sequence"
            }
            None => return Vec::new(),
        };
        let Some(schema) = registered_kind(kind, file, context) else { return Vec::new() };
        let mut problems = data_key_problems(&schema, &instance);
        self.locate_schema_keys(file, &mut problems);
        verdicts(file, problems, None)
    }

    /// A file-backed data selection uses the shared step declaration on the
    /// rows that actually enter the plan. The schema judges the effective
    /// task. Key locations and proposed edits use the authoring row that
    /// supplied its value, with the selection's occurrence retained.
    pub(super) fn selected_key_rows(&self, tree: &SequenceCheck) -> Vec<KeyVerdict> {
        let Some(invocation) = &self.invocation else { return Vec::new() };
        let mut schemas = std::collections::HashMap::new();
        let mut rows = Vec::new();
        for task in tree.tasks.iter().filter(|task| task.selected_row) {
            let (file, property) = task.site.authored();
            let Some(source) = tree.document(file) else { continue };
            let Some(schema) = schemas.entry(file).or_insert_with(|| {
                let source_context = invocation.derive_source(file).ok()?;
                registered_kind("sequence", file, source_context.file_resolution_context())
            }) else { continue };
            let Some(prefix) = &task.site.row_pointer else { continue };
            let prefix = super::positions::segments(prefix);
            let pointer = JsonPointer::from_segments(prefix.clone()).as_pointer_string();
            let Some(authored) = source.value.pointer(&pointer) else { continue };
            let operator = task.data_operator.as_ref();
            let template = OnceCell::new();
            let template_reads = OnceCell::new();
            let instance = serde_json::json!({"kind": "sequence", "sequence": [&task.item]});
            let mut problems = data_key_problems(schema, &instance);
            problems.retain_mut(|problem| {
                let Some(relative) = problem.instance_path.segments().get(2..) else { return false };
                let Some(key) = problem.offending_property.as_deref() else { return false };
                let Some(relative) = selected_key_owner(operator, relative.to_vec(), key) else { return false };
                let Some(object) = authored.pointer(&JsonPointer::from_segments(relative.clone()).as_pointer_string())
                    .and_then(Value::as_object).filter(|object| object.contains_key(key)) else { return false };
                // An unknown key's suggestion is evidence too; only an
                // advisory is withdrawn when its edit would be unsafe.
                if let Some(ValidationEvidence::NearMissKey { candidate }) = &problem.evidence
                    && problem.code == ValidationProblemCode::NearMissKey
                {
                    if object.contains_key(candidate) {
                        return false;
                    }
                    let reads = match operator {
                        Some(SourceOperator::Template { expr }) => template_reads.get_or_init(|| {
                            template.get_or_init(|| parse(expr).ok()).as_ref().map(|expression| {
                                static_access_reads(expression).iter().filter_map(template_read_path).collect::<Vec<_>>()
                            })
                        }).as_deref(),
                        _ => None,
                    };
                    if !selected_edit_is_safe(operator, reads, authored, &relative, key, candidate) {
                        return false;
                    }
                }
                let mut owner = prefix.clone();
                owner.extend(relative);
                problem.instance_path = JsonPointer::from_segments(owner);
                problem.path = problem.instance_path.as_pointer_string();
                true
            });
            self.locate_schema_keys(file, &mut problems);
            rows.extend(verdicts(file, problems, Some((&task.site.identity, property, prefix.len(), authored))));
        }
        rows
    }

    pub(super) fn cover_keys(&mut self, verdict: &KeyVerdict, occurrence: Option<&TaskIdentity>) {
        if verdict.refusal {
            for key in verdict.authored_keys() {
                self.covered_keys.entry(key).or_default().push(occurrence.cloned());
            }
        }
    }

    pub(super) fn key_is_covered(&self, key: &AuthoredKey, task: Option<&claudine::composition::TaskSite>) -> bool {
        self.covered_keys.get(key).is_some_and(|occurrences| {
            task.is_none_or(|task| occurrences.iter().flatten().any(|occurrence| {
                let task_id = task.identity.as_str();
                occurrence.as_str() == task_id
                    || occurrence.as_str().strip_prefix(task_id).is_some_and(|tail| tail.starts_with('.'))
            }))
        })
    }

    /// Records `verdicts` for `subject`, each once with `trail` and, when
    /// `at_key`, its key's full authored property as the trail's last
    /// property. A removed or unknown key is remembered, so the parser's
    /// refusal of the same key, or a formal file's aggregate refusal made of
    /// such keys only, is not reported a second time.
    pub(super) fn push_key_rows(&mut self, subject: SubjectId, trail: &Trail, verdicts: &[&KeyVerdict], at_key: bool) {
        for verdict in verdicts {
            let mut frames = trail.frames().to_vec();
            if at_key && let Some(TrailFrame::Host { property, .. }) = frames.last_mut() {
                property.clone_from(&verdict.property);
            }
            let id = self.sink.push(subject, verdict.row.clone().with_trail(Trail::new(frames)));
            if verdict.refusal {
                if subject == self.root_subject() {
                    self.cover_keys(verdict, None);
                }
                for key in &verdict.offending_keys {
                    self.keyed.entry((verdict.file.clone(), key.clone())).or_default().push(KeyedRow {
                        subject, path: verdict.instance_path.clone(), id,
                    });
                }
            }
        }
    }
}

/// The operator can supply an intact object's children under a new name.
/// A row-level spelling introduced by the operator belongs to its selector.
fn selected_key_owner(operator: Option<&SourceOperator>, mut owner: Vec<String>, key: &str) -> Option<Vec<String>> {
    let Some(operator) = operator else { return Some(owner) };
    if let Some(field) = owner.first_mut() {
        *field = operator.source_field(field)?.to_owned();
        Some(owner)
    } else {
        (operator.source_field(key) == Some(key)).then_some(owner)
    }
}

fn selected_edit_is_safe(
    operator: Option<&SourceOperator>, reads: Option<&[Vec<ReadStep<'_>>]>, row: &Value,
    owner: &[String], key: &str, candidate: &str,
) -> bool {
    match operator {
        Some(SourceOperator::Map { from, .. } | SourceOperator::Name { from }) => !owner.is_empty() || key != from,
        Some(SourceOperator::Template { .. }) => reads.is_some_and(|reads| {
            !reads.iter().any(|read| read_observes_edit(read, row, owner, key, candidate))
        }),
        None => true,
    }
}

#[derive(Clone, Copy)]
enum ReadStep<'a> {
    Key(&'a str),
    Index(f64),
    Dynamic,
    InvalidIndex,
}

fn index_step(index: &Expr) -> ReadStep<'_> {
    match index {
        Expr::Paren(inner) => index_step(inner),
        Expr::StringLiteral(key) => ReadStep::Key(key),
        Expr::NumberLiteral(index) => ReadStep::Index(*index),
        Expr::UnaryMinus(inner) => match index_step(inner) {
            ReadStep::Index(index) => ReadStep::Index(-index),
            _ => ReadStep::Dynamic,
        },
        Expr::BoolLiteral(_) | Expr::ObjectLiteral(_) | Expr::ArrayLiteral(_) => ReadStep::InvalidIndex,
        _ => ReadStep::Dynamic,
    }
}

fn template_read_path<'a>(read: &StaticAccessRead<'a>) -> Option<Vec<ReadStep<'a>>> {
    let base = match fm_namespace_path(read.variable) {
        Some(FmPath::Whole) => "",
        Some(FmPath::Member(path)) => path,
        None if is_reserved_namespace(read.root()) => return None,
        None => read.variable,
    };
    let mut path: Vec<_> = base.split('.').filter(|segment| !segment.is_empty()).map(ReadStep::Key).collect();
    for step in &read.steps {
        match step {
            AccessStep::Member(name) => path.extend(name.split('.').map(ReadStep::Key)),
            AccessStep::Key(key) => path.push(ReadStep::Key(key)),
            AccessStep::Index { index, .. } => path.push(index_step(index)),
        }
    }
    Some(path)
}

/// The read can see an edited key if it follows the authored path to that
/// key or stops on an ancestor. A computed index can take any matching
/// route, but its subsequent selectors can still disprove an overlap.
fn read_observes_edit(mut read: &[ReadStep<'_>], mut row: &Value, owner: &[String], key: &str, candidate: &str) -> bool {
    for segment in owner {
        let Some((&step, remaining)) = read.split_first() else { return true };
        let next = match (row, step) {
            (Value::Object(map), ReadStep::Key(field)) if field == segment => map.get(segment),
            (Value::Object(map), ReadStep::Dynamic) => map.get(segment),
            (Value::Array(items), ReadStep::Index(_) | ReadStep::Dynamic) => {
                segment.parse::<usize>().ok().filter(|&wanted| match step {
                    ReadStep::Index(index) if index < 0.0 => items.len() as f64 + index == wanted as f64,
                    ReadStep::Index(index) => index == wanted as f64,
                    _ => true,
                }).and_then(|index| items.get(index))
            }
            _ => None,
        };
        let Some(next) = next else { return false };
        row = next;
        read = remaining;
    }
    match read.first() {
        None | Some(ReadStep::Dynamic) => true,
        Some(ReadStep::Key(field)) => *field == key || *field == candidate,
        Some(ReadStep::Index(_) | ReadStep::InvalidIndex) => false,
    }
}

fn registered_kind(kind: &str, file: &Path, context: &FileResolutionContext) -> Option<Prepared> {
    use simplified_schema::yaml_documents::Claim;
    let hosts = claudine::composition::schema::bundle::claudine_hosts();
    let Claim::Healthy(definition) = hosts.yaml_kinds().claim(kind)? else { return None };
    Prepared::new(
        std::sync::Arc::new(definition.resolved().json_schema.clone()),
        file.parent().map(Path::to_path_buf),
        context.clone(),
    ).ok()
}

fn keyed_problems(
    mut problems: Vec<ValidationProblem>,
    advice: Vec<ValidationProblem>,
) -> Vec<ValidationProblem> {
    problems.retain(|problem| matches!(problem.code, ValidationProblemCode::RemovedKey | ValidationProblemCode::UnknownKey));
    problems.extend(advice);
    problems
}

fn data_key_problems(schema: &Prepared, instance: &Value) -> Vec<ValidationProblem> {
    match schema.validate_soft(instance) {
        Ok(accepted) => accepted.key_advice,
        Err(refused) => keyed_problems(refused.problems().to_vec(), schema.key_advice(instance)),
    }
}

fn verdicts(
    file: &Path, problems: Vec<ValidationProblem>, selection: Option<(&TaskIdentity, &str, usize, &Value)>,
) -> Vec<KeyVerdict> {
    let mut seen = HashSet::new();
    problems.into_iter().filter_map(|problem| {
        if !seen.insert((problem.code.diagnostic_code(), problem.path.clone(), problem.offending_property.clone())) {
            return None;
        }
        let severity = if problem.code == ValidationProblemCode::NearMissKey { Severity::Warning } else { Severity::Error };
        let source = match (problem.line, problem.column) {
            (Some(line), Some(column)) => DiagnosticSource::at(Some(file.to_path_buf()), line as usize, column as usize),
            (line, _) => DiagnosticSource { line: line.map(|line| line as usize), ..DiagnosticSource::file_only(Some(file.to_path_buf())) },
        };
        let owner = problem.instance_path.segments();
        let (prefix, depth, row) = selection.map_or(("", 0, None), |(_, property, depth, row)| (property, depth, Some(row)));
        let mut finding = Diagnostic::projected(problem.code.diagnostic_code(), severity, problem.message.clone(), problem.hint.clone()).with_source(source);
        darkmatter::user_events::document_schema::validation_problem(&mut finding, &problem, false);
        Some(KeyVerdict {
            file: file.to_path_buf(),
            owner: owner.to_vec(),
            instance_path: problem.path,
            property: authored_property(prefix, &owner[depth..], problem.offending_property.as_deref(), row),
            selection: selection.map(|(identity, ..)| identity.clone()),
            offending_keys: problem.offending_properties,
            refusal: severity == Severity::Error,
            code: problem.code,
            row: finding,
        })
    }).collect()
}

#[cfg(test)]
mod key_owner_tests {
    use claudine::composition::{LoadedDocument, TaskSite};

    use super::*;

    fn task(file: &str, property: &str, loaded: &[(&str, &str)]) -> CheckedTask {
        CheckedTask {
            site: TaskSite {
                identity: TaskIdentity::root(0),
                name: property.to_string(),
                file: PathBuf::from(file),
                property: property.to_string(),
                frames: Vec::new(),
                row: None,
                row_pointer: None,
            },
            item: Value::Null,
            template_source: None,
            data_operator: None,
            selected_row: false,
            executable: None,
            referenced_task: None,
            prompt: None,
            prompt_mode: None,
            declared_operation: None,
            with: Map::new(),
            with_evaluated: Map::new(),
            with_late: Vec::new(),
            reference: None,
            body_call: None,
            provider: None,
            agent_advisory: None,
            deferred_target: false,
            sequence_document: None,
            seq: None,
            failures: Vec::new(),
            warnings: Vec::new(),
            admission_failure: None,
            children_reached: false,
            loaded: loaded
                .iter()
                .map(|(path, property)| LoadedDocument { path: PathBuf::from(path), property: Some(property.to_string()) })
                .collect(),
            turn_writes: None,
            completion: None,
            handoffs: Vec::new(),
        }
    }

    fn verdict(file: &str, pointer: &str, key: &str) -> KeyVerdict {
        KeyVerdict {
            file: PathBuf::from(file),
            owner: JsonPointer::parse(pointer).segments().to_vec(),
            instance_path: pointer.to_string(),
            property: authored_property("", JsonPointer::parse(pointer).segments(), Some(key), None),
            selection: None,
            offending_keys: vec![key.to_string()],
            refusal: true,
            code: ValidationProblemCode::UnknownKey,
            row: Diagnostic::projected("dm.schema.unknown_key", Severity::Error, "x", None),
        }
    }

    /// The innermost task a file authors above the key owns it, at every
    /// occurrence; else each task whose reference read the part holding it;
    /// a part no task uses owns nothing.
    #[test]
    fn a_verdict_belongs_to_the_occurrences_that_use_its_object() {
        let mut tasks = vec![
            task("seq.md", "sequence[0]", &[("child.yaml", "")]),
            task("child.yaml", "sequence[0]", &[]),
            task("seq.md", "sequence[1]", &[("child.yaml", "")]),
            task("child.yaml", "sequence[0]", &[]),
            task("seq.md", "sequence[2]", &[("cat.yaml", "groups[1]")]),
            task("seq.md", "sequence[3]", &[("t.yaml", "")]),
        ];
        for (index, task) in tasks.iter_mut().enumerate() {
            task.site.identity = TaskIdentity::root(index);
        }
        for (outer, inner) in [(0, 1), (2, 3)] {
            let site = &tasks[outer].site;
            let frame = claudine::composition::SiteFrame {
                identity: site.identity.clone(),
                name: site.name.clone(),
                property: site.property.clone(),
                file: site.file.clone(),
                executable: Some(ExecutableField::Sequence),
                terminal_executable: Some(ExecutableField::Sequence),
            };
            tasks[inner].site.identity = frame.identity.sequence_child(0);
            tasks[inner].site.frames.push(frame);
        }
        assert_eq!(key_owners(&tasks, &verdict("child.yaml", "/sequence/0", "promt")), vec![1, 3]);
        assert_eq!(key_owners(&tasks, &verdict("child.yaml", "", "fail_fast")), vec![0, 2]);
        assert_eq!(key_owners(&tasks, &verdict("cat.yaml", "/groups/1/tasks/0", "whem")), vec![4]);
        assert_eq!(key_owners(&tasks, &verdict("cat.yaml", "/groups/0/tasks/0", "whem")), Vec::<usize>::new());
        assert_eq!(key_owners(&tasks, &verdict("t.yaml", "", "whem")), vec![5]);
        assert_eq!(key_owners(&tasks, &verdict("seq.md", "/sequence/1/group", "max_paralel")), vec![2]);
    }

    #[test]
    fn one_reached_child_cannot_hide_a_distinct_referring_occurrence() {
        let mut stopped = task("seq.md", "sequence[0]", &[("child.yaml", "")]);
        stopped.site.identity = TaskIdentity::root(0);
        let mut continued = task("seq.md", "sequence[1]", &[("child.yaml", "")]);
        continued.site.identity = TaskIdentity::root(1);
        let mut child = task("child.yaml", "sequence[0]", &[]);
        child.site.identity = continued.site.identity.sequence_child(0);
        child.site.frames.push(claudine::composition::SiteFrame {
            identity: continued.site.identity.clone(),
            name: continued.site.name.clone(),
            property: continued.site.property.clone(),
            file: continued.site.file.clone(),
            executable: Some(ExecutableField::Sequence),
            terminal_executable: Some(ExecutableField::Sequence),
        });
        assert_eq!(
            key_owners(&[stopped, continued, child], &verdict("child.yaml", "/sequence/0", "wth")),
            vec![0, 2],
        );
    }

    #[test]
    fn a_verdicts_property_is_its_keys_authored_path() {
        assert_eq!(verdict("seq.md", "/sequence/1/group", "max_paralel").property, "sequence[1].group.max_paralel");
        assert_eq!(verdict("t.yaml", "", "whem").property, "whem");
        assert_eq!(verdict("cat.yaml", "/groups/1/tasks/0", "whem").property, "groups[1].tasks[0].whem");
    }
}
