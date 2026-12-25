//! A list's derived context and its reads: what the caller's slot gate,
//! data runtime, iteration budget, and shell authority see when a list
//! prepares its schemas and renders its templates. These read crate-private
//! context fields; the public rendering contract is covered by
//! `tests/l1/list_rendering.rs`.

use std::collections::HashMap;
use std::num::NonZeroU64;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use serde_json::{Map, Value, json};

use super::{ListCaller, ListDeclaration, ListErrorCode, ListFailure, ListKind, PreparedList, RenderOptions};
use crate::markdown::compose::expression::data::{DataSourceIdentity, Observation, ObservationKind};
use crate::markdown::compose::expression::iteration::{IterationBudget, IterationLimits, IterationPath};
use crate::markdown::compose::expression::read_gate::{GateRefusal, ReadGate, ReadLocation, ReadTarget};
use crate::markdown::compose::expression::{ExpressionError, ResolutionContext};

/// A gate that records every target it is asked about and refuses exactly
/// the local paths in `refused` (every read when `refuse_all`).
#[derive(Debug, Default)]
struct RecordingGate {
    refuse_all: bool,
    refused: Vec<PathBuf>,
    asked: Mutex<Vec<ReadTarget>>,
}

impl RecordingGate {
    fn allowing() -> Arc<Self> {
        Arc::new(Self::default())
    }

    fn refusing() -> Arc<Self> {
        Arc::new(Self { refuse_all: true, ..Self::default() })
    }

    fn refusing_paths(refused: Vec<PathBuf>) -> Arc<Self> {
        Arc::new(Self { refused, ..Self::default() })
    }

    fn asked_paths(&self) -> Vec<PathBuf> {
        self.asked
            .lock()
            .unwrap()
            .iter()
            .filter_map(|target| match &target.location {
                ReadLocation::Local(path) => Some(path.clone()),
                _ => None,
            })
            .collect()
    }
}

impl ReadGate for RecordingGate {
    fn check(&self, target: &ReadTarget) -> Result<(), GateRefusal> {
        self.asked.lock().unwrap().push(target.clone());
        let refused = self.refuse_all
            || matches!(&target.location, ReadLocation::Local(path) if self.refused.iter().any(|refused| refused == path));
        if refused { Err(GateRefusal::approval_required()) } else { Ok(()) }
    }

    fn admits_listed(&self, target: &ReadTarget) -> bool {
        self.check(target).is_ok()
    }
}

fn context_with_env(dir: &Path, env: HashMap<String, String>) -> ResolutionContext {
    ResolutionContext::new(biscuit_file::FileResolutionContext::from_snapshot(dir, None, env))
}

fn context(dir: &Path) -> ResolutionContext {
    context_with_env(dir, HashMap::new())
}

fn gated(context: &ResolutionContext, gate: &Arc<RecordingGate>) -> ResolutionContext {
    let mut gated = context.clone();
    gated.slot_gate = Some(Arc::clone(gate) as Arc<dyn ReadGate>);
    gated
}

fn declare(path: &Path, yaml: &str) -> ListDeclaration {
    let Value::Object(root) = serde_yaml_ng::from_str::<Value>(yaml).unwrap() else { panic!("not a mapping") };
    ListDeclaration::from_document(&root, path, &ListKind::Builtin).unwrap()
}

fn render(context: &ResolutionContext, path: &Path, yaml: &str) -> Result<Value, ListFailure> {
    let caller = ListCaller::standalone(context);
    let prepared = PreparedList::prepare(declare(path, yaml), &caller)?;
    prepared.render(&caller, &RenderOptions::default()).map(|list| list.to_value())
}

fn entry(path: &Path) -> String {
    DataSourceIdentity::local(path).read_set_entry()
}

fn observed(context: &ResolutionContext, path: &Path) -> Vec<ObservationKind> {
    let entry = entry(path);
    context
        .data
        .observations_since(Default::default())
        .into_iter()
        .filter(|observation: &Observation| observation.entry == entry)
        .map(|observation| observation.kind)
        .collect()
}

/// The refused read's local path, from a slot refusal.
fn refused_path(failure: ListFailure) -> PathBuf {
    match failure {
        ListFailure::Expression(error) => match *error {
            ExpressionError::SlotReadRefused { target, .. } => match target.location {
                ReadLocation::Local(path) => path,
                other => panic!("refused a non-local read: {other:?}"),
            },
            other => panic!("expected a slot refusal, got {other:?}"),
        },
        ListFailure::List(error) => panic!("expected a slot refusal, got the list failure {error:?}"),
    }
}

const ROW_SCHEMA: &str = "$schema:\n  rank: number\n";

#[test]
fn a_refused_state_schema_is_never_read() {
    let dir = tempfile::tempdir().unwrap();
    let schema = dir.path().join("row.yaml");
    std::fs::write(&schema, ROW_SCHEMA).unwrap();
    let list = dir.path().join("list.yaml");
    let yaml = "kind: list\n$state: ./row.yaml\nlist:\n  - { name: a, rank: x }\n";

    let gate = RecordingGate::refusing();
    let refusing = gated(&context(dir.path()), &gate);
    let caller = ListCaller::standalone(&refusing);
    let failure = PreparedList::prepare(declare(&list, yaml), &caller).unwrap_err();
    assert_eq!(refused_path(failure), schema);
    assert!(gate.asked.lock().unwrap().iter().all(|target| target.function == "load_data"));
    assert!(!observed(&refusing, &schema).contains(&ObservationKind::File), "{:?}", observed(&refusing, &schema));

    // An allowing gate reads it, observes it, and the state is judged.
    let allowing = gated(&context(dir.path()), &RecordingGate::allowing());
    let error = render(&allowing, &list, yaml).unwrap_err();
    assert_eq!(error.as_list().map(super::ListError::code), Some(ListErrorCode::State));
    assert!(observed(&allowing, &schema).contains(&ObservationKind::File), "{:?}", observed(&allowing, &schema));
}

#[test]
fn a_refused_state_import_is_never_read() {
    let dir = tempfile::tempdir().unwrap();
    let types = dir.path().join("types.yaml");
    std::fs::write(&types, ROW_SCHEMA).unwrap();
    let list = dir.path().join("list.yaml");
    let yaml = "kind: list\n$state:\n    rank: rank@./types.yaml\nlist:\n  - { name: a, rank: x }\n";

    let gate = RecordingGate::refusing_paths(vec![types.clone()]);
    let refusing = gated(&context(dir.path()), &gate);
    let failure = PreparedList::prepare(declare(&list, yaml), &ListCaller::standalone(&refusing)).unwrap_err();
    assert_eq!(refused_path(failure), types);
    assert!(!observed(&refusing, &types).contains(&ObservationKind::File), "{:?}", observed(&refusing, &types));

    let allowing = gated(&context(dir.path()), &RecordingGate::allowing());
    let error = render(&allowing, &list, yaml).unwrap_err();
    assert_eq!(error.as_list().map(super::ListError::code), Some(ListErrorCode::State));
}

/// The list lives in `lists/`, below the caller's directory, and reads its
/// sibling `./other.yaml`.
struct TemplateRead {
    _dir: tempfile::TempDir,
    root: PathBuf,
    list: PathBuf,
    other: PathBuf,
}

impl TemplateRead {
    const YAML: &'static str = "kind: list\n$state:\n    rank: number\ntemplate:\n    os: \"{{ load_data('./other.yaml', 'string[]') }}\"\nlist:\n  - a\n  - { name: b, rank: x }\n";

    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        let list = root.join("lists/list.yaml");
        let other = root.join("lists/other.yaml");
        std::fs::create_dir_all(list.parent().unwrap()).unwrap();
        std::fs::write(&other, "- linux\n- macos\n").unwrap();
        Self { _dir: dir, root, list, other }
    }
}

#[test]
fn a_template_read_resolves_beside_the_list_and_is_recorded_when_a_later_row_fails() {
    let fixture = TemplateRead::new();
    let context = context(&fixture.root);
    let caller = ListCaller::standalone(&context);
    let prepared = PreparedList::prepare(declare(&fixture.list, TemplateRead::YAML), &caller).unwrap();
    assert_eq!(prepared.context().cwd, fixture.list.parent().unwrap());

    let error = prepared.render(&caller, &RenderOptions::default()).unwrap_err();
    assert_eq!(error.as_list().map(|error| (error.code(), error.row())), Some((ListErrorCode::State, Some(2))));
    assert!(context.data.read_set().contains(&entry(&fixture.other)), "{:?}", context.data.read_set());
    assert!(observed(&context, &fixture.other).contains(&ObservationKind::File));

    let recovered = prepared.render_recovering(&caller, &RenderOptions::default()).unwrap();
    assert_eq!(recovered.list.to_value()[0]["os"], json!(["linux", "macos"]));
}

#[test]
fn a_refused_template_read_happens_before_the_read_and_ignores_the_memo() {
    let fixture = TemplateRead::new();
    let base = context(&fixture.root);
    // An ungated caller on the same data runtime reads the file first.
    let warm = render(&base, &fixture.list, "kind: list\ntemplate:\n    os: \"{{ load_data('./other.yaml', 'string[]') }}\"\nlist: [a]\n")
        .unwrap();
    assert_eq!(warm[0]["os"], json!(["linux", "macos"]));
    let before = base.data.observations_since(Default::default()).len();

    let gate = RecordingGate::refusing();
    let refusing = gated(&base, &gate);
    let failure = render(&refusing, &fixture.list, TemplateRead::YAML).unwrap_err();
    assert_eq!(refused_path(failure), fixture.other);
    assert_eq!(base.data.observations_since(Default::default()).len(), before, "the refusal observed nothing");

    // An allowing gate is asked, and the read succeeds from the memo.
    let gate = RecordingGate::allowing();
    let allowing = gated(&base, &gate);
    let caller = ListCaller::standalone(&allowing);
    let prepared = PreparedList::prepare(declare(&fixture.list, TemplateRead::YAML), &caller).unwrap();
    let recovered = prepared.render_recovering(&caller, &RenderOptions::default()).unwrap();
    assert_eq!(recovered.list.to_value()[0]["os"], json!(["linux", "macos"]));
    assert!(gate.asked_paths().contains(&fixture.other), "{:?}", gate.asked_paths());
}

#[test]
fn the_derived_context_keeps_the_callers_authority() {
    let fixture = TemplateRead::new();
    let gate = RecordingGate::allowing();
    let context = gated(&context(&fixture.root), &gate);
    let caller = ListCaller::standalone(&context);
    let prepared = PreparedList::prepare(declare(&fixture.list, "kind: list\nlist: [a, b, c]\n"), &caller).unwrap();
    let derived = prepared.context();

    let derived_gate = derived.slot_gate.as_ref().expect("the slot gate is kept");
    assert!(Arc::ptr_eq(derived_gate, context.slot_gate.as_ref().unwrap()));
    assert!(derived.data.same_instance(&context.data));
    assert_eq!(derived.lists.active(), std::slice::from_ref(&fixture.list));
    assert!(!context.lists.is_rendering(), "entering the list leaves the caller's path alone");

    // One visit to prepare, one per row, all on the caller's budget.
    assert_eq!(context.iteration.usage().visits, 1);
    prepared.render(&caller, &RenderOptions::default()).unwrap();
    assert_eq!(context.iteration.usage().visits, 4);
    assert_eq!(derived.iteration.usage().visits, 4);
}

/// A refused read beneath a collection callback, recovered or not, leaves
/// the renderer as the bare refusal, never a template failure.
#[test]
fn a_callback_wrapped_refused_template_read_keeps_its_channel() {
    let fixture = TemplateRead::new();
    for template in ["map([name], n => load_data('./other.yaml'))", "try(map([name], n => load_data('./other.yaml')), '')"] {
        let gate = RecordingGate::refusing_paths(vec![fixture.other.clone()]);
        let refusing = gated(&context(&fixture.root), &gate);
        let yaml = format!("kind: list\ntemplate:\n    os: \"{{{{ {template} }}}}\"\nlist: [a]\n");
        let failure = render(&refusing, &fixture.list, &yaml).unwrap_err();
        assert_eq!(refused_path(failure), fixture.other, "{template}");
        assert!(observed(&refusing, &fixture.other).is_empty(), "{template}: the refused file was read");
    }
}

fn iteration_limit(failure: ListFailure) -> bool {
    matches!(failure, ListFailure::Expression(error) if matches!(*error, ExpressionError::IterationLimit(_)))
}

#[test]
fn an_exhausted_iteration_budget_keeps_its_own_channel() {
    let dir = tempfile::tempdir().unwrap();
    let list = dir.path().join("list.yaml");
    let limits = |visits: u64| IterationLimits::default().with_max_visits(NonZeroU64::new(visits).unwrap());

    // Two visits: preparation and the first row; the second row runs out.
    let mut context = context(dir.path());
    context.iteration = IterationBudget::new(limits(2));
    let failure = render(&context, &list, "kind: list\nlist: [a, b]\n").unwrap_err();
    assert!(iteration_limit(failure.clone()), "{failure:?}");

    // A spent budget fails preparation itself.
    let mut context = self::context(dir.path());
    context.iteration = IterationBudget::new(limits(1));
    context.iteration.reserve_visit(&IterationPath::empty()).unwrap();
    let failure = PreparedList::prepare(declare(&list, "kind: list\nlist: []\n"), &ListCaller::standalone(&context)).unwrap_err();
    assert!(iteration_limit(failure.clone()), "{failure:?}");

    // A recovering render does not set it aside.
    let mut context = self::context(dir.path());
    context.iteration = IterationBudget::new(limits(2));
    let caller = ListCaller::standalone(&context);
    let prepared = PreparedList::prepare(declare(&list, "kind: list\nlist: [a, b]\n"), &caller).unwrap();
    let failure = prepared.render_recovering(&caller, &RenderOptions::default()).unwrap_err();
    assert!(iteration_limit(failure.clone()), "{failure:?}");
}

/// A budget a template's callback exhausts leaves the renderer as the bare
/// limit, never a template failure.
#[test]
fn a_callback_wrapped_iteration_limit_keeps_its_own_channel() {
    let dir = tempfile::tempdir().unwrap();
    let list = dir.path().join("list.yaml");
    let mut context = context(dir.path());
    // Preparation, the row, then the callback's first element runs out.
    context.iteration = IterationBudget::new(IterationLimits::default().with_max_visits(NonZeroU64::new(3).unwrap()));
    let yaml = "kind: list\ntemplate:\n    n: \"{{ map([1, 2, 3], x => map([x], y => y)) }}\"\nlist: [a]\n";
    let failure = render(&context, &list, yaml).unwrap_err();
    assert!(iteration_limit(failure.clone()), "{failure:?}");
}

/// The effect refusal comes before the call: the login shell a `has_alias`
/// would start is never launched, while outside a list the same authority
/// launches it.
#[cfg(unix)]
#[test]
fn an_effectful_template_call_never_reaches_its_effect() {
    use crate::markdown::compose::shell_expansion::probe::ShellProbe;

    let dir = tempfile::tempdir().unwrap();
    let shell = dir.path().join("missing/bash");
    let env = HashMap::from([("SHELL".to_string(), shell.display().to_string())]);
    let mut context = context_with_env(dir.path(), env.clone());
    context.shell_probe = ShellProbe::from_environment(&env);

    let failure = render(&context, &dir.path().join("list.yaml"), "kind: list\ntemplate:\n    probe: \"{{ has_alias('ll') }}\"\nlist: [a]\n")
        .unwrap_err();
    let error = failure.as_list().expect("a list failure");
    assert_eq!(error.code(), ListErrorCode::TemplateExpression);
    assert_eq!(context.shell_probe.launches(), 0, "the refused call launched the shell");

    let outside = crate::markdown::compose::expression::functions::call_function("has_alias", &[json!("ll")], Some(&context))
        .expect("registered");
    assert!(outside.is_ok(), "{outside:?}");
    assert_eq!(context.shell_probe.launches(), 1, "outside a list the same call launches the shell");
}

#[test]
fn validation_fields_never_reach_a_template() {
    let dir = tempfile::tempdir().unwrap();
    let context = context(dir.path());
    let caller = ListCaller::standalone(&context);
    let prepared = PreparedList::prepare(
        declare(&dir.path().join("list.yaml"), "kind: list\ntemplate:\n    seen: '{{ sequence_id }}'\nlist: [a]\n"),
        &caller,
    )
    .unwrap();
    let options = RenderOptions::default().with_validation_fields(Map::from_iter([("sequence_id".to_string(), json!("run-1"))]));
    assert_eq!(prepared.render(&caller, &options).unwrap().to_value()[0]["seen"], Value::Null);
}

/// `fill_default` answers one key as the render would fill it: a row's own
/// value wins, an earlier default is visible to a later one, a default that
/// reads its own key reads it unset, and a key no template names is `None`.
#[test]
fn fill_default_matches_the_rendered_value_of_one_key() {
    let dir = tempfile::tempdir().unwrap();
    let context = context(dir.path());
    let caller = ListCaller::standalone(&context);
    let prepared = PreparedList::prepare(
        declare(
            &dir.path().join("list.yaml"),
            "kind: list\ntemplate:\n    slug: '{{ name }}-x'\n    file: '{{ slug }}.md'\n    own: '{{ own ? own : \"unset\" }}'\nlist: [a]\n",
        ),
        &caller,
    )
    .unwrap();
    let row = Map::from_iter([("name".to_string(), json!("a"))]);

    assert_eq!(prepared.fill_default(&row, 0, "file", &caller).unwrap(), Some(json!("a-x.md")));
    assert_eq!(prepared.fill_default(&row, 0, "own", &caller).unwrap(), Some(json!("unset")));
    assert_eq!(prepared.fill_default(&row, 0, "absent", &caller).unwrap(), None);

    let authored = Map::from_iter([("name".to_string(), json!("a")), ("slug".to_string(), json!("mine"))]);
    assert_eq!(prepared.fill_default(&authored, 0, "slug", &caller).unwrap(), Some(json!("mine")));
    assert_eq!(prepared.fill_default(&authored, 0, "file", &caller).unwrap(), Some(json!("mine.md")));

    let rendered = prepared.render(&caller, &RenderOptions::default()).unwrap().to_value();
    assert_eq!(rendered[0]["file"], "a-x.md");
}
