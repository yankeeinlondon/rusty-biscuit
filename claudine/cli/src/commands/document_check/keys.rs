//! Claudine's schema-key verdicts on the documents a sequence check loaded,
//! judged once per file and attached to each task occurrence that uses them.

use std::collections::HashSet;

use claudine::composition::CheckedTask;
use claudine::composition::sequence::SourceOperator;
use claudine::composition::sequence::data::SourceFormat;
use claudine::composition::sequence::preflight::{CheckedSource, SequenceCheck};
use simplified_schema::validation::JsonPointer;
use simplified_schema::{Prepared, ValidationProblem, ValidationProblemCode};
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

fn authored_property(prefix: &str, owner: &[String], key: Option<&str>) -> String {
    use std::fmt::Write;

    let mut property = prefix.to_string();
    for segment in owner {
        if let Ok(index) = segment.parse::<usize>() {
            let _ = write!(property, "[{index}]");
        } else {
            if !property.is_empty() {
                property.push('.');
            }
            property.push_str(segment);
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
    property_segments(property)
        .into_iter()
        .map(|segment| match segment {
            YamlPathSegment::Key(key) => key,
            YamlPathSegment::Index(index) => index.to_string(),
        })
        .collect()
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
            verdict.owner.starts_with(pointer)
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
            self.locate_schema_keys(file, true, source.orders, &mut problems);
            return verdicts(file, problems, None);
        }
        let report = if let Some(markdown) = observed.as_ref().and_then(|source| source.markdown)
            .or_else(|| root.filter(|_| !composition::is_yaml_source(file)).map(|root| &root.markdown))
        {
            let positions = self.position_map(file, true, markdown.frontmatter().mapping_orders());
            schemas.validate_with_source_positions(markdown, &positions).ok()
        } else if SourceFormat::for_path(file) == SourceFormat::Yaml {
            use darkmatter::markdown::schemas::YamlOutcome;
            use simplified_schema::yaml_documents::LoadedYamlDocument;
            let parsed = observed.as_ref().and_then(|source| {
                Some((source.text, source.yaml?, source.orders))
            }).or_else(|| {
                let root = root?;
                Some((root.original_text.as_str(), self.root_yaml.as_ref()?, root.markdown.frontmatter().mapping_orders()))
            });
            let validation = parsed.and_then(|(text, yaml, orders)| {
                let positions = self.position_map(file, false, orders);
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
            return verdicts(file, keyed_problems(report.problems, report.key_advice), None);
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
        self.locate_schema_keys(file, source.markdown.is_some(), source.orders, &mut problems);
        verdicts(file, problems, None)
    }

    /// A file-backed data selection uses the shared step declaration on the
    /// rows that actually enter the plan. The selected offset and effective
    /// operator output establish placement; the original row establishes
    /// whether there is an authored key the reported edit can change.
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
            let pointer = JsonPointer::from_segments(prefix.clone()).as_pointer_string();
            let Some(authored) = source.value.pointer(&pointer) else { continue };
            let instance = serde_json::json!({"kind": "sequence", "sequence": [&task.item]});
            let mut problems = data_key_problems(schema, &instance);
            problems.retain_mut(|problem| {
                let Some(relative) = problem.instance_path.segments().get(2..) else { return false };
                let Some(key) = problem.offending_property.as_deref() else { return false };
                if !selected_key_survives(task.data_operator.as_ref(), &task.item, relative, key, problem.code)
                    || authored.pointer(&JsonPointer::from_segments(relative.to_vec()).as_pointer_string())
                        .and_then(|object| object.get(key)).is_none()
                {
                    return false;
                }
                let mut owner = prefix.clone();
                owner.extend_from_slice(relative);
                problem.instance_path = JsonPointer::from_segments(owner);
                problem.path = problem.instance_path.as_pointer_string();
                true
            });
            self.locate_schema_keys(file, source.markdown.is_some(), source.orders, &mut problems);
            rows.extend(verdicts(file, problems, Some((&task.site.identity, property, prefix.len()))));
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

/// An operator's generated field has no authored key. For edits to a
/// retained key, a copy still needs its original spelling and an expression
/// needs every statically accessed field. A dependency on the whole
/// frontmatter or on a possible destination leaves the edit unproven.
fn selected_key_survives(
    operator: Option<&SourceOperator>, effective: &Value, owner: &[String], key: &str, code: ValidationProblemCode,
) -> bool {
    use claudine::composition::sequence::reserved::{is_executable_key, is_task_option_key};
    use darkmatter::markdown::compose::expression::{parse, static_access_reads};

    let top = owner.first().map_or(key, String::as_str);
    let advice = code == ValidationProblemCode::NearMissKey;
    match operator {
        Some(SourceOperator::Map { from, to }) => (top != to || !advice && from == to) && (!advice || top != from),
        Some(SourceOperator::Name { from }) => top != "name" && (!advice || top != from),
        Some(SourceOperator::Template { expr }) => top != "name" && (!advice || parse(expr).is_ok_and(|expr| {
            static_access_reads(&expr).iter().all(|read| {
                let path = read.static_path();
                let path = path.strip_prefix("fm.").unwrap_or(&path);
                let root = path.split('.').next().unwrap_or(path);
                let could_add_root = owner.is_empty() && effective.get(root).is_none()
                    && (is_executable_key(root) || is_task_option_key(root));
                root != "fm" && root != top && !could_add_root
            })
        })),
        None => true,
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
    file: &Path, problems: Vec<ValidationProblem>, selection: Option<(&TaskIdentity, &str, usize)>,
) -> Vec<KeyVerdict> {
    let mut seen = HashSet::new();
    problems.into_iter().filter_map(|problem| {
        if !seen.insert((problem.code.diagnostic_code(), problem.path.clone(), problem.offending_property.clone())) {
            return None;
        }
        let severity = if problem.code == ValidationProblemCode::NearMissKey { Severity::Warning } else { Severity::Error };
        let source = match (problem.line, problem.column) {
            (Some(line), column) => DiagnosticSource::at(Some(file.to_path_buf()), line as usize, column.unwrap_or(1) as usize),
            (None, _) => DiagnosticSource::file_only(Some(file.to_path_buf())),
        };
        let owner = problem.instance_path.segments();
        let (prefix, depth) = selection.map_or(("", 0), |(_, property, depth)| (property, depth));
        Some(KeyVerdict {
            file: file.to_path_buf(),
            owner: owner.to_vec(),
            instance_path: problem.path,
            property: authored_property(prefix, &owner[depth..], problem.offending_property.as_deref()),
            selection: selection.map(|(identity, _, _)| identity.clone()),
            offending_keys: problem.offending_properties,
            refusal: severity == Severity::Error,
            code: problem.code,
            row: Diagnostic::projected(problem.code.diagnostic_code(), severity, problem.message, problem.hint).with_source(source),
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
            with: Map::new(),
            with_evaluated: Map::new(),
            with_late: Vec::new(),
            reference: None,
            provider: None,
            sequence_document: None,
            seq: None,
            failures: Vec::new(),
            loaded: loaded
                .iter()
                .map(|(path, property)| LoadedDocument { path: PathBuf::from(path), property: Some(property.to_string()) })
                .collect(),
            turn_writes: None,
        }
    }

    fn verdict(file: &str, pointer: &str, key: &str) -> KeyVerdict {
        KeyVerdict {
            file: PathBuf::from(file),
            owner: JsonPointer::parse(pointer).segments().to_vec(),
            instance_path: pointer.to_string(),
            property: authored_property("", JsonPointer::parse(pointer).segments(), Some(key)),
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
                file: site.file.clone(),
                name: site.name.clone(),
                property: site.property.clone(),
                executable: Some(ExecutableField::Sequence),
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
            file: continued.site.file.clone(),
            name: continued.site.name.clone(),
            property: continued.site.property.clone(),
            executable: Some(ExecutableField::Sequence),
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
