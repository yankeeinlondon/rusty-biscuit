//! Structural checks for the installed host's Markdown sequence state rows.
//! Referenced rows are inspected only in a current, guarded observation.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use biscuit_file::FileResolutionContext;
use darkmatter::config::registration::MarkdownSequenceStates;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::lists::{ListKind, present_keys, structural_findings};
use darkmatter::markdown::lists::reference::{find_span_aware, markdown_action, matching_paren, project_field, split_operator_args};
use darkmatter::markdown::schemas::slots::SlotSession;
use simplified_schema::yaml_documents::LoadedYamlDocument;
use serde_json::{Map, Value, json};

use super::FrontmatterAst;

const ROW_ACTION: &str = "composition.markdown_row_action";
const NO_ACTION: &str = "composition.markdown_sequence_without_action";
const LIST_DISPATCH: &str = "composition.list_not_runnable";
const TASK_OPTION: &str = "composition.task_option_invalid";
const TEMPLATE_OPTION: &str = "composition.sequence_invalid";

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Site {
    pub path: PathBuf,
    pub text: Arc<str>,
    pub span: std::ops::Range<usize>,
}

impl Site {
    fn new(path: &Path, text: &Arc<str>, span: std::ops::Range<usize>) -> Self {
        Self { path: path.to_path_buf(), text: Arc::clone(text), span }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Finding {
    pub code: String,
    pub detail: Value,
    pub message: String,
    pub primary: Site,
    pub reference: Option<Site>,
    pub event: darkmatter::user_events::catalog::EventAttachment,
}

impl Finding {
    fn diagnostic(&self) -> darkmatter::findings::Diagnostic {
        use darkmatter::findings::{Diagnostic, DiagnosticRelated, DiagnosticSource, Severity};
        let source = |site: &Site| {
            let span = darkmatter::markdown::AuthoredSpan::locate(&site.text, site.span.clone());
            DiagnosticSource {
                file: Some(site.path.clone()), line: span.as_ref().map(|span| span.line()),
                column: span.as_ref().map(|span| span.column()), section: None, inserted: false,
            }
        };
        let mut record = Diagnostic::projected(&self.code, Severity::Error, self.message.clone(), None)
            .with_source(source(&self.primary));
        if let Some(reference) = &self.reference {
            record.related.push(DiagnosticRelated { message: "referenced here".into(), source: source(reference) });
        }
        record
    }

    /// Attach the typed occurrence: `reason` names the refusal and `facts`
    /// carries its operands. The legacy `detail` and `message` stay as
    /// published; the template writes the event's message.
    fn classified(mut self, code: &str, reason: &str, facts: &Value) -> Self {
        let mut detail = facts.as_object().cloned().unwrap_or_default();
        detail.retain(|_, value| !value.is_null());
        detail.insert("reason".into(), reason.into());
        let mut record = self.diagnostic();
        darkmatter::user_events::document::attach(&mut record, code, Value::Object(detail), false);
        self.event = record.event;
        self
    }

    fn list_error(mut self, error: &darkmatter::markdown::lists::ListError) -> Self {
        let mut record = self.diagnostic();
        darkmatter::user_events::document_schema::list_error(&mut record, error, false);
        self.event = record.event;
        self
    }
}

#[derive(Clone, Debug, Default)]
pub(crate) struct SequenceObservation {
    pub findings: Vec<Finding>,
    pub state_keys: BTreeSet<String>,
}

struct Document<'a> {
    path: &'a Path,
    text: &'a Arc<str>,
    ast: Option<FrontmatterAst>,
}

impl Document<'_> {
    fn site(&self, pointer: &str, key: bool) -> Site {
        let span = self.ast.as_ref().and_then(|ast| ast.entry_by_pointer(pointer)).map(|entry| {
            if key { entry.key_span.clone().unwrap_or_else(|| entry.value_span.clone()) } else { entry.value_span.clone() }
        }).or_else(|| {
            let offset = match extension(self.path).as_str() {
                "json" | "json5" if key => biscuit_file::locate_json5_key(self.text, pointer),
                "json" | "json5" => biscuit_file::locate_json5(self.text, pointer),
                "jsonl" | "ndjson" if key => biscuit_file::locate_jsonl_key(self.text, pointer),
                "jsonl" | "ndjson" => biscuit_file::locate_jsonl(self.text, pointer),
                _ => None,
            }?;
            let width = if key { pointer.rsplit('/').next().map_or(0, str::len) } else { 0 };
            Some(offset..offset.saturating_add(width).min(self.text.len()))
        }).unwrap_or(0..0);
        Site::new(self.path, self.text, span)
    }
}

fn extension(path: &Path) -> String {
    path.extension().and_then(|ext| ext.to_str()).unwrap_or("").to_ascii_lowercase()
}

fn pointer_child(parent: &str, key: &str) -> String {
    format!("{parent}/{}", key.replace('~', "~0").replace('/', "~1"))
}

fn path_text(path: &Path) -> String {
    biscuit_file::to_forward_slash_string(path)
}

fn no_action(document: &Document<'_>) -> Finding {
    let detail = json!({"document": path_text(document.path), "property": "sequence"});
    Finding {
        code: NO_ACTION.into(),
        detail: detail.clone(),
        message: "A Markdown sequence needs a prompt, body, prologue, or epilogue to run for each state.".into(),
        primary: document.site("/sequence", true),
        reference: None, event: Default::default(),
    }.classified("sequence/missing", "markdown_sequence_without_action", &detail)
}

/// Inline facts, which require only the author's buffer and the installed descriptor.
pub(crate) fn authored(
    path: &Path,
    text: &str,
    root: &Map<String, Value>,
    body: &str,
    rules: &MarkdownSequenceStates,
) -> SequenceObservation {
    let mut result = SequenceObservation::default();
    let Some(sequence) = root.get("sequence") else { return result };
    let text = Arc::from(text);
    let source = Document { path, text: &text, ast: FrontmatterAst::parse(&text).and_then(|parsed| parsed.ast) };
    if let Some(rows) = sequence.as_array() {
        let mut check = States { rules, owner: &source, source: &source, reference: None, projection: None, names_available: true, result: &mut result };
        check.template(root);
        check.rows(rows, "/sequence", None);
    }
    if (sequence.is_array() || sequence.as_str().is_some_and(immediate_action_check))
        && markdown_action(|key| root.get(key), body).is_none()
    {
        result.findings.push(no_action(&source));
    }
    result
}

fn immediate_action_check(raw: &str) -> bool {
    let raw = raw.trim();
    if raw.starts_with("{{") || raw.starts_with("$(") {
        return raw.ends_with("}}") || raw.ends_with(')');
    }
    Literal::parse(raw).is_some_and(|literal| !literal.whole())
}

struct States<'a, 'd> {
    rules: &'a MarkdownSequenceStates,
    owner: &'a Document<'d>,
    source: &'a Document<'d>,
    reference: Option<Site>,
    projection: Option<Site>,
    names_available: bool,
    result: &'a mut SequenceObservation,
}

impl States<'_, '_> {
    fn template(&mut self, root: &Map<String, Value>) {
        if let Some(template) = root.get("template").and_then(Value::as_object) {
            self.keys(template, "/template", None, None);
        }
        if let Some(state) = root.get("$state") {
            state_keys(state, &mut self.result.state_keys);
        }
    }

    fn rows(&mut self, rows: &[Value], pointer: &str, projection: Option<&Projection>) {
        for (index, row) in rows.iter().enumerate() {
            let Some(row) = row.as_object() else { continue };
            let row_pointer = pointer_child(pointer, &index.to_string());
            match projection {
                Some(projection) => {
                    let mut projected = row.clone();
                    if project_field(&mut projected, &projection.from, &projection.to, projection.remove) {
                        self.keys(&projected, &row_pointer, Some(index + 1), projection.remove.then_some(projection.to.as_str()));
                    }
                }
                None => self.keys(row, &row_pointer, Some(index + 1), None),
            }
        }
    }

    fn keys(&mut self, row: &Map<String, Value>, pointer: &str, ordinal: Option<usize>, projected: Option<&str>) {
        let actions: Vec<_> = self.rules.action_keys.iter().map(String::as_str).collect();
        let options: Vec<_> = self.rules.task_option_keys.iter().map(String::as_str).collect();
        let order: Vec<_> = row.keys().cloned().collect();
        self.result.state_keys.extend(row.keys().filter(|key| {
            !actions.contains(&key.as_str()) && !options.contains(&key.as_str())
        }).cloned());
        let option_code = if ordinal.is_some() { TASK_OPTION } else { TEMPLATE_OPTION };
        for (keys, code, reason) in [(&actions, ROW_ACTION, "markdown_row_action"), (&options, option_code, "markdown_row_option")] {
            for key in present_keys(row, &order, keys) {
                let (primary, reference) = match self.projection.as_ref().filter(|_| projected == Some(key)) {
                    Some(suffix) => (suffix.clone(), Some(self.source.site(pointer, false))),
                    None => (self.source.site(&pointer_child(pointer, key), true), self.reference.clone()),
                };
                let facts = json!({
                    "document": path_text(self.owner.path), "source": path_text(self.source.path),
                    "property": key, "row": ordinal, "name": ordinal.filter(|_| self.names_available).and_then(|_| row.get("name")?.as_str()),
                });
                let detail = if code == ROW_ACTION { facts.clone() } else { Value::Null };
                self.result.findings.push(Finding {
                    code: code.into(), detail,
                    message: format!("Move `{key}` to a YAML sequence task. Markdown sequence rows supply state fields."),
                    primary, reference, event: Default::default(),
                }.classified("sequence/not-allowed", reason, &facts));
            }
        }
    }
}

pub(crate) fn declared_keys(root: &Map<String, Value>) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    if let Some(state) = root.get("$state") {
        state_keys(state, &mut keys);
    }
    if let Some(template) = root.get("template").and_then(Value::as_object) {
        keys.extend(template.keys().cloned());
    }
    if let Some(rows) = root.get("sequence").and_then(Value::as_array) {
        keys.extend(rows.iter().filter_map(Value::as_object).flat_map(Map::keys).cloned());
    }
    keys
}

fn state_keys(value: &Value, keys: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) => keys.extend(fields.keys().filter(|key| {
            !key.starts_with('$') && !key.starts_with("...") && !key.starts_with('<')
        }).cloned()),
        Value::Array(arms) => arms.iter().for_each(|arm| state_keys(arm, keys)),
        _ => {}
    }
}

struct Projection {
    from: String,
    to: String,
    remove: bool,
}

struct Literal<'a> {
    path: &'a str,
    offset: Option<&'a str>,
    projection: Option<Projection>,
    template: bool,
    suffix: Option<usize>,
}

impl<'a> Literal<'a> {
    fn parse(raw: &'a str) -> Option<Self> {
        if raw.trim().is_empty() {
            return None;
        }
        let suffix = find_span_aware(raw, "::");
        let (file, projection, template) = match suffix {
            Some(at) => {
                let operator = raw[at + 2..].trim();
                let open = operator.find('(')?;
                let close = matching_paren(operator, open)?;
                if !operator[close + 1..].trim().is_empty() {
                    return None;
                }
                let verb = operator[..open].trim();
                let args_text = &operator[open + 1..close];
                let projection = if verb == "template" {
                    if args_text.trim().is_empty() { return None; }
                    None
                } else {
                    let args = split_operator_args(args_text);
                    let (from, to, remove) = match (verb, args.as_slice()) {
                        ("map", [from, to]) => (from.clone(), to.clone(), true),
                        ("name", [from]) => (from.clone(), "name".into(), false),
                        _ => return None,
                    };
                    Some(Projection { from, to, remove })
                };
                (&raw[..at], projection, verb == "template")
            }
            None => (raw, None, false),
        };
        if file.contains("{{") || file.contains("$(") {
            return None;
        }
        let (path, offset) = match find_span_aware(file, "->") {
            Some(at) => {
                let offset = file[at + 2..].trim();
                if offset.is_empty() {
                    return None;
                }
                (file[..at].trim(), Some(offset))
            }
            None => (file.trim(), None),
        };
        (!path.is_empty()).then_some(Self { path, offset, projection, template, suffix })
    }

    fn whole(&self) -> bool {
        self.offset.is_none() && self.suffix.is_none()
    }
}

pub(crate) fn has_literal_source(root: &Value) -> bool {
    root.get("sequence").and_then(Value::as_str).and_then(Literal::parse).is_some()
}

fn contents(path: &Path, text: &str) -> Option<(Value, Option<FrontmatterAst>)> {
    let (value, ast) = match extension(path).as_str() {
        "md" | "markdown" => {
            let markdown = Markdown::try_from_content(text).ok()?;
            (darkmatter::markdown::schemas::frontmatter_as_json(&markdown),
                FrontmatterAst::parse(text).and_then(|parsed| parsed.ast))
        }
        "json" | "json5" => {
            let parsed = biscuit_file::Json5::from_str(text).ok()?;
            let orders = parsed.deserialize_raw::<darkmatter::markdown::MappingOrders>().ok()?;
            let value = parsed.as_json_value();
            if !unique_members(value, &orders, "") {
                return None;
            }
            (value.clone(), None)
        }
        "jsonl" | "ndjson" => {
            let mut values = Vec::new();
            for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
                let orders = serde_json::from_str::<darkmatter::markdown::MappingOrders>(line).ok()?;
                let value = serde_json::from_str(line).ok()?;
                if !unique_members(&value, &orders, "") {
                    return None;
                }
                values.push(value);
            }
            (Value::Array(values), None)
        }
        _ => (LoadedYamlDocument::load(text, path).ok()?.json().clone(), FrontmatterAst::parse_yaml_document(text, true).ast),
    };
    Some((value, ast))
}

// The source-order index retains every authored key, including duplicates
// that converting to a JSON object would collapse.
fn unique_members(value: &Value, order: &darkmatter::markdown::MappingOrders, pointer: &str) -> bool {
    match value {
        Value::Object(map) => order.get(pointer).is_some_and(|keys| keys.len() == map.len())
            && map.iter().all(|(key, child)| unique_members(child, order, &pointer_child(pointer, key))),
        Value::Array(items) => items.iter().enumerate().all(|(i, child)| unique_members(child, order, &pointer_child(pointer, &i.to_string()))),
        _ => true,
    }
}

pub(crate) fn observe_markdown(
    path: &Path,
    text: &str,
    root: &Map<String, Value>,
    profile: &darkmatter::config::registration::RegisteredHostProfile,
    context: &FileResolutionContext,
    session: &SlotSession,
    now: SystemTime,
) -> SequenceObservation {
    let mut result = SequenceObservation::default();
    let Some(rules) = profile.markdown_sequence_states() else { return result };
    let Some(literal) = root.get("sequence").and_then(Value::as_str).and_then(Literal::parse) else { return result };
    let text: Arc<str> = Arc::from(text);
    let Some(markdown) = Markdown::try_from_content(text.as_ref()).ok() else { return result };
    let owner = Document { path, text: &text, ast: FrontmatterAst::parse(&text).and_then(|parsed| parsed.ast) };
    let unavailable = initialized_files(root, path, context, profile);
    let Some(target) = session.observe_local_documents(context, &[literal.path], now, unavailable).0.pop().flatten() else { return result };
    let Some((value, ast)) = contents(&target.path, &target.text) else { return result };
    let source = Document { path: &target.path, text: &target.text, ast };
    let kind = value.get("kind");
    if literal.whole() && match kind {
        Some(Value::String(kind)) => kind == "sequence",
        None | Some(Value::Null) => value.get("sequence").is_some(),
        _ => false,
    } {
        return result;
    }
    if literal.whole() && markdown_action(|key| root.get(key), markdown.content()).is_none() {
        result.findings.push(no_action(&owner));
        return result;
    }
    let reference = owner.site("/sequence", true);
    let projection = literal.suffix.and_then(|_| {
        let mut suffix = owner.site("/sequence", false);
        let offset = find_span_aware(text.get(suffix.span.clone())?.trim_matches(['\'', '"']), "::")?;
        let start = suffix.span.start + offset + usize::from(text[suffix.span.clone()].starts_with(['\'', '"']));
        suffix.span = start..start + 2;
        Some(suffix)
    });
    let mut check = States { rules, owner: &owner, source: &source, reference: Some(reference.clone()), projection, names_available: !literal.template, result: &mut result };
    if literal.whole() && kind.and_then(Value::as_str) == Some("list")
        && matches!(extension(source.path).as_str(), "yaml" | "yml")
        && let Some(root) = value.as_object()
    {
        check.template(root);
        if let Some(rows) = root.get("list").and_then(Value::as_array) {
            check.rows(rows, "/list", None);
        }
        let loaded = LoadedYamlDocument::load(&target.text, &target.path).ok();
        for error in structural_findings(root, &target.path, &ListKind::Builtin) {
            let span = loaded.as_ref().and_then(|loaded| darkmatter::markdown::schemas::yaml_documents::list_finding_range(loaded, &error)).unwrap_or(0..0);
            result.findings.push(Finding {
                code: error.code().as_str().into(), detail: error.detail(), message: error.message().into(),
                primary: Site::new(&target.path, &target.text, span), reference: Some(reference.clone()), event: Default::default(),
            }.list_error(&error));
        }
    } else {
        let mut pointer = String::new();
        let mut selected = &value;
        if let Some(offset) = literal.offset {
            if matches!(extension(source.path).as_str(), "jsonl" | "ndjson") {
                return result;
            }
            for field in offset.split('.') {
                let Some(next) = selected.get(field) else { return result };
                selected = next;
                pointer = pointer_child(&pointer, field);
            }
        }
        if let Some(rows) = selected.as_array() {
            check.rows(rows, &pointer, literal.projection.as_ref());
        }
    }
    result
}

fn initialized_files(
    root: &Map<String, Value>,
    path: &Path,
    context: &FileResolutionContext,
    profile: &darkmatter::config::registration::RegisteredHostProfile,
) -> impl Fn(&Path) -> bool {
    use darkmatter::lifecycle::{LifecycleSignal, created_files};
    use darkmatter::markdown::compose::passive::{DeferralReason, PassiveSession};

    let declarations = PassiveSession::new();
    if root.contains_key("initialize") {
        let host = super::event_views::LifecycleHost::of_with_states(Arc::clone(profile.lifecycle()), None);
        if let Ok(lifecycle) = host.parse_lifecycle(&Value::Object(root.clone()), path) {
            let mutation_root = context.repository_root().unwrap_or(context.base_dir());
            for write in created_files(lifecycle.stack(LifecycleSignal::Initialize)) {
                let reason = DeferralReason::CreatedAtLaunch { path: write.reference.clone() };
                if let Some(target) = write.target(path, context, mutation_root) {
                    declarations.declare_initializer_write(&target, write.change(), reason);
                } else if let Some(pattern) = write.pattern(path, context, mutation_root) {
                    declarations.declare_unresolved_write(pattern, write.change(), reason);
                }
            }
        }
    }
    move |target| declarations.initializer_changes(target).is_some()
}

fn dispatch_sites<'a>(value: &'a Value, pointer: &str, actions: &[String], sites: &mut Vec<(String, &'a str)>) {
    let Some(root) = value.as_object() else { return };
    for key in actions {
        if matches!(key.as_str(), "shell" | "side_effect") {
            continue;
        }
        let Some(value) = root.get(key) else { continue };
        let at = pointer_child(pointer, key);
        if let Some(raw) = value.as_str() {
            let raw = if key == "group" {
                raw.split_once('@').filter(|(name, _)| !name.trim().is_empty()).map_or(raw, |(_, file)| file)
            } else { raw };
            if let Some(literal) = Literal::parse(raw).filter(Literal::whole) {
                sites.push((at, literal.path));
            }
        } else if key == "sequence" {
            dispatch_rows(value, &at, actions, sites);
        } else if key == "group" && let Some(tasks) = value.get("tasks") {
            dispatch_rows(tasks, &pointer_child(&at, "tasks"), actions, sites);
        }
    }
}

fn dispatch_rows<'a>(value: &'a Value, pointer: &str, actions: &[String], sites: &mut Vec<(String, &'a str)>) {
    if let Some(rows) = value.as_array() {
        for (index, row) in rows.iter().enumerate() {
            dispatch_sites(row, &pointer_child(pointer, &index.to_string()), actions, sites);
        }
    }
}

fn dotted(pointer: &str) -> String {
    let mut path = String::new();
    for segment in pointer.split('/').skip(1) {
        if segment.parse::<usize>().is_ok() {
            path.push_str(&format!("[{segment}]"));
        } else {
            if !path.is_empty() { path.push('.'); }
            path.push_str(segment);
        }
    }
    path
}

pub(crate) fn observe_dispatch(
    path: &Path,
    text: &str,
    root: &Value,
    profile: &darkmatter::config::registration::RegisteredHostProfile,
    context: &FileResolutionContext,
    session: &SlotSession,
    now: SystemTime,
) -> DispatchObservation {
    let Some(rules) = profile.markdown_sequence_states() else { return DispatchObservation::default() };
    if root.get("kind").and_then(Value::as_str) == Some("list") {
        // A list opened for editing is data; its validity does not depend
        // on whether some executable owner dispatches it.
        return DispatchObservation::default();
    }
    let mut sites = Vec::new();
    match root.get("kind").and_then(Value::as_str) {
        Some("task") => dispatch_sites(root, "", &rules.action_keys, &mut sites),
        Some("group") => {
            if let Some(tasks) = root.get("tasks") {
                dispatch_rows(tasks, "/tasks", &rules.action_keys, &mut sites);
            }
        }
        Some("group-catalog") => {
            if let Some(groups) = root.get("groups").and_then(Value::as_array) {
                for (index, group) in groups.iter().enumerate() {
                    if let Some(tasks) = group.get("tasks") {
                        dispatch_rows(tasks, &format!("/groups/{index}/tasks"), &rules.action_keys, &mut sites);
                    }
                }
            }
        }
        Some("sequence") | None => {
            let Some(sequence) = root.get("sequence") else { return DispatchObservation::default() };
            if sequence.is_array() {
                dispatch_rows(sequence, "/sequence", &rules.action_keys, &mut sites);
            } else if let Some(literal) = sequence.as_str().and_then(Literal::parse).filter(Literal::whole) {
                sites.push(("/sequence".into(), literal.path));
            }
        }
        _ => {}
    }
    let paths: Vec<_> = sites.iter().map(|(_, reference)| *reference).collect();
    if paths.is_empty() {
        return DispatchObservation::default();
    }
    let text: Arc<str> = Arc::from(text);
    let owner = Document { path, text: &text, ast: FrontmatterAst::parse_yaml_document(&text, true).ast };
    let mut findings = Vec::new();
    let unavailable = root.as_object().map(|root| initialized_files(root, path, context, profile));
    let (targets, observations) = session.observe_local_documents(context, &paths, now, |path| {
        unavailable.as_ref().is_some_and(|unavailable| unavailable(path))
    });
    for ((pointer, _), target) in sites.into_iter().zip(&targets) {
        let Some(target) = target else { continue };
        let Some((value, ast)) = contents(&target.path, &target.text) else { continue };
        if value.get("kind").and_then(Value::as_str) != Some("list") {
            continue;
        }
        let source = Document { path: &target.path, text: &target.text, ast };
        let detail = json!({"source": path_text(source.path), "document": path_text(path), "property": dotted(&pointer)});
        findings.push(Finding {
            code: LIST_DISPATCH.into(),
            detail: detail.clone(),
            message: "A list supplies data. Use a Markdown sequence to run one action for each state.".into(),
            primary: source.site("/kind", true),
            reference: Some(owner.site(&pointer, true)), event: Default::default(),
        }.classified("sequence/not-allowed", "list_not_runnable", &detail));
    }
    DispatchObservation { findings, observations, targets: targets.into_iter().flatten().collect() }
}

#[derive(Default)]
pub(crate) struct DispatchObservation {
    pub findings: Vec<Finding>,
    pub observations: Vec<darkmatter::markdown::compose::expression::data::Observation>,
    pub targets: Vec<darkmatter::markdown::schemas::slots::observe::ObservedLocalDocument>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unlocated_finding_keeps_the_file_without_inventing_coordinates() {
        let text: Arc<str> = Arc::from("{}");
        let document = Document { path: Path::new("rows.yaml"), text: &text, ast: None };
        let finding = no_action(&document);
        let event = finding.event.finished().unwrap();
        let location = event.facts().location.as_ref().unwrap();
        assert_eq!(location.file, "rows.yaml");
        assert!(location.line.is_none());
        assert!(location.column.is_none());
        assert_eq!(event.facts().detail()["certain"], false);
    }
}
