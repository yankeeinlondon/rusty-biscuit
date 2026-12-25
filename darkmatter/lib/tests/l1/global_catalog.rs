//! Darkmatter's global catalog through its public boundary
//! ([`GlobalCatalog`]), and the reader of catalog documents that declare
//! several globals, over a fixture that declares Darkmatter's.
//!
//! The catalog declares every global's shape once; the runtime baseline is
//! its resolved `fm`, the `ctx.*` descriptors project its `ctx`, and the
//! runtime `err`/`timing` values have exactly its members. The input
//! robustness matrix at the end edits one field of the fixture or a partial
//! per test, from an unedited positive control.

use std::collections::BTreeSet;
use std::path::Path;

use darkmatter::lifecycle::{LifecycleErrorInfo, LifecycleTiming};
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::context::context_variable_descriptors;
use darkmatter::markdown::compose::{ComposeContext, ComposeOptions};
use darkmatter::markdown::schemas::catalog::{
    CatalogError, CatalogErrorReason, DARKMATTER_GLOBALS, GlobalCatalog, GlobalCatalogRecord, GlobalDeclaration,
    GlobalRequirement,
};
use darkmatter::markdown::schemas::{DarkmatterSchemas, darkmatter_base_json_schema, darkmatter_base_schema};
use simplified_schema::resolve::substitute_acyclic_definitions;
use simplified_schema::shipped::RecordError;
use simplified_schema::{
    Constraint, PropertyDef, SchemaError, SchemaOriginKind, SchemaRoot, SchemaShape, SimplifiedType, TypeExpr, to_json_schema,
    to_json_schema_with_definitions,
};

use crate::git_prefilter;
use crate::request_support::context_at;

/// Where the aggregate-catalog fixture is placed, beside the `partials/` it
/// imports.
const CATALOG_PATH: &str = "darkmatter/registration/aggregate-catalog.yaml";

/// The catalog bundle's repository-relative paths, in [`Texts`] order.
const PATHS: [&str; 9] = [
    CATALOG_PATH,
    "darkmatter/registration/partials/fm.yaml",
    "darkmatter/registration/partials/style.yaml",
    "darkmatter/registration/partials/context-variables.yaml",
    "darkmatter/registration/partials/error.yaml",
    "darkmatter/registration/partials/timing.yaml",
    "content-policy/schemas/content-policy.yaml",
    "darkmatter/registration/partials/classification.yaml",
    "darkmatter/registration/partials/user-event.yaml",
];

/// The bundle's texts, the fixture and the shipped partials, read by each test with `include_str!`.
macro_rules! shipped {
    () => {
        Texts([
            include_str!("../fixtures/aggregate_catalog.yaml").to_string(),
            include_str!("../../../registration/partials/fm.yaml").to_string(),
            include_str!("../../../registration/partials/style.yaml").to_string(),
            include_str!("../../../registration/partials/context-variables.yaml").to_string(),
            include_str!("../../../registration/partials/error.yaml").to_string(),
            include_str!("../../../registration/partials/timing.yaml").to_string(),
            include_str!("../../../../content-policy/schemas/content-policy.yaml").to_string(),
            include_str!("../../../registration/partials/classification.yaml").to_string(),
            include_str!("../../../registration/partials/user-event.yaml").to_string(),
        ])
    };
}

/// One text per [`PATHS`] entry.
struct Texts([String; 9]);

impl Texts {
    fn documents(&self) -> Vec<(&str, &str)> {
        PATHS.iter().copied().zip(self.0.iter().map(String::as_str)).collect()
    }

    fn load(&self) -> Result<GlobalCatalog, CatalogError> {
        GlobalCatalog::from_documents(CATALOG_PATH, &self.documents(), DARKMATTER_GLOBALS)
    }

    fn write_below(&self, root: &Path) {
        for (path, text) in self.documents() {
            let target = root.join(path);
            std::fs::create_dir_all(target.parent().expect("parent")).expect("schema dir");
            std::fs::write(target, text).expect("write schema");
        }
    }
}

fn shape_keys(catalog: &GlobalCatalog, global: &str) -> Vec<String> {
    catalog
        .global(global)
        .and_then(|declaration| declaration.shape())
        .unwrap_or_else(|| panic!("`{global}` is an object shape"))
        .properties
        .keys()
        .cloned()
        .collect()
}

fn single(def: &PropertyDef) -> &simplified_schema::PropertyAtom {
    match def {
        PropertyDef::Single(atom) => atom,
        PropertyDef::Union(_) => panic!("expected a single atom: {def:?}"),
    }
}

// ── resolution and parity ──────────────────────────────────────────────────

#[test]
fn an_aggregate_catalog_loads_from_texts_alone_and_declares_the_built_in_globals() {
    let texts = shipped!();
    let loaded = texts.load().expect("the catalog loads");
    let lowered = |global: &GlobalDeclaration| {
        let mut shape = SchemaShape::default();
        let definition = substitute_acyclic_definitions(global.definition(), global.definitions());
        shape.properties.insert(global.name().to_string(), definition);
        to_json_schema_with_definitions(&SchemaRoot::Single(shape), global.definitions()).expect("lowers").to_string()
    };
    // Text, so member order counts; it carries the description too.
    for built_in in GlobalCatalog::darkmatter().globals() {
        let global = loaded.global(built_in.name()).unwrap_or_else(|| panic!("{}", built_in.name()));
        assert_eq!(lowered(global), lowered(built_in), "{}", built_in.name());
        assert_eq!(global.description(), built_in.description(), "{}", built_in.name());
    }
    let names: Vec<_> = loaded.globals().map(|global| global.name().to_string()).collect();
    assert_eq!(names, ["fm", "ctx", "current", "env", "err", "timing"]);
    assert_eq!(loaded.description(), Some("the shapes of every Darkmatter global"));
}

/// Read from the source texts, so it holds the current resolver's
/// selection: a structured object member type is stored as a definition of
/// `fm`, even when `fm` uses it once, and opening the reference gives the
/// body.
#[test]
fn imports_resolve_transitively_through_every_partial() {
    let catalog = shipped!().load().expect("the shipped catalog loads");
    let fm = catalog.global("fm").expect("fm");
    let member = |name: &str| fm.member(name).unwrap_or_else(|| panic!("fm.{name}"));
    for name in ["style", "ctx"] {
        assert!(matches!(single(member(name)).ty, TypeExpr::Ref(_)), "fm.{name} is stored: {:?}", member(name));
    }
    let opened = |name: &str| substitute_acyclic_definitions(member(name), fm.definitions());
    // `fm` → `style@./style.yaml` → its nested `page` shape.
    let style = opened("style");
    let TypeExpr::InlineObject(style) = &single(&style).ty else { panic!("style is a shape: {style:?}") };
    assert!(style.properties.contains_key("page") && style.properties.contains_key("markdown"));
    // `fm` → `context@./context-variables.yaml`, the same type as the `ctx` global.
    let fm_ctx = opened("ctx");
    let TypeExpr::InlineObject(fm_ctx) = &single(&fm_ctx).ty else { panic!("fm.ctx is a shape") };
    assert_eq!(Some(fm_ctx), catalog.global("ctx").and_then(|ctx| ctx.shape()));
    // `fm` → `policy@../../../content-policy/…`, climbing out of the area.
    let policy = opened("content_policy");
    let policy = single(&policy);
    assert!(policy.is_array && matches!(policy.ty, TypeExpr::Union(_)), "{policy:?}");
}

/// The embedded (generated) catalog equals the one loaded from the authored
/// files on disk, global by global, and the disk load is anchored at the
/// catalog's own directory, not the request's.
#[test]
fn every_global_has_generated_and_loaded_parity() {
    let dir = tempfile::tempdir().expect("temp dir");
    let elsewhere = tempfile::tempdir().expect("unrelated anchor");
    shipped!().write_below(dir.path());
    let loaded = GlobalCatalog::from_file(
        &dir.path().join(CATALOG_PATH),
        DARKMATTER_GLOBALS,
        &context_at(elsewhere.path()),
    )
    .expect("the disk catalog loads");
    let embedded = GlobalCatalog::darkmatter();
    // A stored type's key names the file it was read from (a path on disk,
    // an embedded path in the artifact), so declarations are compared by
    // their resolved values, each in its own definition table.
    for requirement in DARKMATTER_GLOBALS {
        let (on_disk, generated) = (loaded.global(&requirement.name).unwrap(), embedded.global(&requirement.name).unwrap());
        assert!(
            simplified_schema::resolve::same_resolved_value(on_disk.definition(), on_disk.definitions(), generated.definition(), generated.definitions()),
            "{}",
            requirement.name
        );
    }
    let names = |catalog: &GlobalCatalog| catalog.globals().map(|global| global.name().to_string()).collect::<Vec<_>>();
    assert_eq!(names(&loaded), names(embedded));
}

#[test]
fn the_runtime_baseline_is_the_catalogs_fm_definition() {
    let (baseline, definitions) = GlobalCatalog::darkmatter().baseline().expect("fm");
    assert_eq!(to_json_schema_with_definitions(&baseline, &definitions).expect("lowers"), darkmatter_base_json_schema());
    // The definition-free form declares the same members, every acyclic use
    // expanded.
    let (SchemaRoot::Single(shared), SchemaRoot::Single(inline)) = (&baseline, &darkmatter_base_schema())
    else {
        panic!("the baseline is an object shape");
    };
    assert!(shared.properties.keys().eq(inline.properties.keys()));
    assert!(to_json_schema(&darkmatter_base_schema()).is_ok());
    // Prepared from the source texts, with every structured member stored,
    // the baseline declares the same properties.
    let (source, source_definitions) = shipped!().load().expect("the shipped catalog loads").baseline().expect("fm");
    let SchemaRoot::Single(source) = &source else { panic!("the baseline is an object shape") };
    assert!(source.properties.keys().eq(inline.properties.keys()));
    assert!(!source_definitions.is_empty(), "the source baseline stores its structured members");
}

#[test]
fn ctx_and_current_share_one_shape_projected_by_the_context_descriptors() {
    let catalog = GlobalCatalog::darkmatter();
    let ctx = catalog.global("ctx").and_then(|ctx| ctx.shape()).expect("ctx");
    assert_eq!(Some(ctx), catalog.global("current").and_then(|current| current.shape()));
    let descriptors: Vec<_> = context_variable_descriptors().iter().map(|descriptor| descriptor.name).collect();
    let keys: Vec<_> = ctx.properties.keys().map(String::as_str).collect();
    assert_eq!(descriptors, keys);
    let env = single(catalog.global("env").expect("env").definition());
    assert_eq!(env.ty, TypeExpr::Primitive(SimplifiedType::Object));
}

#[test]
fn timing_declares_the_runtime_fields_as_optional_integers() {
    let catalog = GlobalCatalog::darkmatter();
    let runtime = LifecycleTiming { document_ms: Some(1), total_ms: Some(2), step_ms: Some(3) }.to_value();
    let runtime: BTreeSet<_> = runtime.as_object().expect("object").keys().cloned().collect();
    assert_eq!(shape_keys(catalog, "timing").into_iter().collect::<BTreeSet<_>>(), runtime);
    for member in catalog.global("timing").and_then(|timing| timing.shape()).expect("timing").properties.values() {
        assert!(!member.is_required(), "{member:?}");
        let atom = single(member);
        assert_eq!(atom.ty, TypeExpr::Primitive(SimplifiedType::Number));
        assert!(atom.constraints.contains(&Constraint::Integer), "{atom:?}");
    }
    // Unmeasured fields are absent, read as null.
    assert_eq!(LifecycleTiming::default().to_value(), serde_json::json!({}));
}

#[test]
fn err_declares_exactly_the_runtime_fields() {
    use darkmatter::user_events::{EventDisposition, EventFacts, EventLocation, EventOrigin, EventSeverity};
    use darkmatter::user_events::catalog::EventOccurrence;
    let at = "2026-11-30T09:34:00Z".parse().unwrap();
    let facts = |code: &str| {
        let mut facts = EventFacts::new(code.parse().unwrap(), serde_json::json!({"reason": "deadline reached"}), EventSeverity::Error, at).unwrap();
        facts.origin = Some(EventOrigin::Environment);
        facts.disposition = Some(EventDisposition::Transient);
        facts
    };
    let mut event = facts("session/timed-out/wall-clock");
    event.retry_at = Some(at);
    event.location = Some(EventLocation { file: "doc.md".into(), line: std::num::NonZeroUsize::new(1), column: None, section: None });
    let cause = EventOccurrence::new(facts("shell/failed")).unwrap();
    let mut info = LifecycleErrorInfo::from_action_failure_with(&darkmatter::lifecycle::md_host::MdDiagnostics, "shell", "deadline reached");
    info.event = EventOccurrence::new(event).unwrap().with_cause(cause).into();
    let value = info.to_value();
    assert_eq!(value["kind"], "wall-clock");
    assert_eq!(value["cause"]["code"], "shell/failed");
    let runtime: BTreeSet<_> = value.as_object().expect("object").keys().cloned().collect();
    let declared: BTreeSet<_> = shape_keys(GlobalCatalog::darkmatter(), "err").into_iter().collect();
    assert_eq!(declared, runtime);
    let err = GlobalCatalog::darkmatter().global("err").expect("err");
    let always: BTreeSet<_> = ["code", "detail", "message", "related", "severity", "trail"].into_iter().map(String::from).collect();
    let required: BTreeSet<_> = err
        .shape()
        .expect("shape")
        .properties
        .iter()
        .filter(|(_, def)| def.is_required())
        .map(|(name, _)| name.clone())
        .collect();
    assert_eq!(required, always, "only the always-present fields are required");
}

/// An authored `ctx:` key is the document's `fm.ctx`; the `ctx` global is the
/// captured context, and neither changes the catalog's declaration.
#[test]
fn an_authored_fm_ctx_stays_independent_of_the_ctx_global() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("doc.md");
    std::fs::write(&path, "---\nctx:\n  note: authored\n---\n[{{ fm.ctx.note }}] [{{ fm.ctx.today == ctx.today }}]\n")
        .expect("write");
    let options = ComposeOptions::new_with_context(ComposeContext::capture_for_content(dir.path(), ""))
        .with_source_file(path.clone());
    let (composed, _) = Markdown::try_from(path.as_path())
        .expect("loads")
        .compose_with(&crate::request_support::request(options))
        .expect("composes");
    assert_eq!(composed.content().trim_end(), "[authored] [false]");
    assert!(!shape_keys(GlobalCatalog::darkmatter(), "ctx").contains(&"note".to_string()));
}

// ── never the baseline unless registered ───────────────────────────────────

/// Copies the catalog and partials into a repository's `schemas/` root, then
/// reaches the catalog through the discovery paths a document has. A trigger
/// walk of the root applies nothing, and a `$schema` naming a directory is no
/// schema file. A `$schema` naming the catalog reads it as the ordinary
/// tagged schema document its envelope is: its globals become document
/// properties, never the registered baseline. Explicit registration is the
/// one way its `fm` becomes the baseline.
#[test]
fn a_rediscovered_catalog_is_an_ordinary_schema_document_never_the_baseline() {
    let dir = tempfile::tempdir().expect("temp dir");
    let root = biscuit_file::canonicalize_simplified(dir.path()).expect("canonical");
    std::fs::create_dir_all(root.join(".git")).expect("repository marker");
    let texts = shipped!();
    // `darkmatter/registration/…` lands below `root/darkmatter`; the root's own
    // `schemas/` gets a flat copy of the catalog and its partials.
    texts.write_below(&root);
    std::fs::create_dir_all(root.join("schemas/partials")).expect("schemas");
    for (path, text) in texts.documents() {
        if let Some(rest) = path.strip_prefix("darkmatter/registration/") {
            std::fs::write(root.join("schemas").join(rest), text).expect("copy");
        }
    }
    let context = biscuit_file::FileResolutionContext::from_snapshot(&root, None, Default::default())
        .with_repository_root(&root);
    let api = DarkmatterSchemas::new(context.clone())
        .with_darkmatter_baseline_json_schema()
        .expect("baseline")
        .with_trigger_discovery()
        .expect("the root's catalog and partials are not triggers");
    let check = |frontmatter: &str| {
        let doc = root.join("doc.md");
        std::fs::write(&doc, format!("---\n{frontmatter}---\nBody\n")).expect("doc");
        let markdown = Markdown::try_from(doc.as_path())
            .expect("loads")
            .with_source(darkmatter::markdown::compose::ComposeSource::File(doc));
        api.effective_for(&markdown)
    };

    // No `$schema`: the trigger walk contributes nothing; only the baseline applies.
    let effective = check("title: plain\n").expect("prepares").expect("baseline");
    assert!(effective.origins.values().all(|origin| origin.kind == SchemaOriginKind::Baseline));
    assert!(!effective.declares_top_level_property("fm") && !effective.declares_top_level_property("timing"));

    // The faithful copy keeps the catalog's relative imports intact. Named by
    // `$schema`, its globals are document properties of document origin.
    let effective = check("$schema: ./darkmatter/registration/aggregate-catalog.yaml\n")
        .expect("the catalog reads as a tagged schema document")
        .expect("a document schema");
    assert!(effective.declares_top_level_property("fm") && effective.declares_top_level_property("timing"));
    assert!(
        effective.origins.values().any(|origin| origin.kind != SchemaOriginKind::Baseline),
        "the catalog's entries are document properties: {:?}",
        effective.origins
    );
    // A catalog directory is not a schema file.
    assert!(check("$schema: ./schemas/\n").is_err());
    // Explicit registration is the one way in.
    let registered = DarkmatterSchemas::new(context)
        .with_baseline_from_file(root.join(CATALOG_PATH))
        .expect("an explicitly registered catalog contributes its `fm`");
    let report = registered.validate(&Markdown::from("---\ncontent_policy: []\n---\nBody\n")).expect("validates");
    assert!(!report.valid, "the registered catalog's `fm` types `content_policy`");
}

#[test]
fn an_unloadable_catalog_registered_as_the_baseline_fails_naming_its_field() {
    let dir = tempfile::tempdir().expect("temp dir");
    let mut texts = shipped!();
    texts.0[0] = texts.0[0].replace("    env: object", "    env: null #");
    texts.write_below(dir.path());
    let error = DarkmatterSchemas::new(context_at(dir.path()))
        .with_baseline_from_file(dir.path().join(CATALOG_PATH))
        .err()
        .expect("the catalog does not load");
    assert!(matches!(&error, SchemaError::Baseline { message, .. } if message.contains("`$schema.env` is null")), "{error:?}");
}

/// The baseline never holds `{{ … }}` slots: a registered catalog whose `fm`
/// reaches one through its imports, a schema file, and an in-memory schema
/// each fail as a baseline with the slot code, and nothing the slot names is
/// read. The unedited catalog is the control.
#[test]
fn a_baseline_holding_a_slot_fails_with_the_slot_code() {
    use darkmatter::markdown::schemas::slots::codes::{SLOT_NOT_ALLOWED_IN_BASELINE_CODE, slot_prohibition_code};
    let assert_refused = |case: &str, error: SchemaError| {
        assert!(
            matches!(&error, SchemaError::Baseline { source: Some(source), .. } if matches!(**source, SchemaError::UnresolvedSlots(_))),
            "{case}: {error:?}"
        );
        assert_eq!(slot_prohibition_code(&error), Some(SLOT_NOT_ALLOWED_IN_BASELINE_CODE), "{case}");
        assert!(error.to_string().contains("env.TAGS"), "{case}: {error}");
    };

    // Control: the unedited catalog loads as the baseline.
    let dir = tempfile::tempdir().expect("temp dir");
    shipped!().write_below(dir.path());
    DarkmatterSchemas::new(context_at(dir.path()))
        .with_baseline_from_file(dir.path().join(CATALOG_PATH))
        .expect("the control catalog loads");

    // A catalog whose `fm` partial holds a slot (reached through the
    // catalog's import of the partial).
    let dir = tempfile::tempdir().expect("temp dir");
    let mut texts = shipped!();
    let edited = texts.0[1].replace("tags: \"string[] -> ", "tags: \"enum({{ env.TAGS }})[] -> ");
    assert_ne!(edited, texts.0[1]);
    texts.0[1] = edited;
    texts.write_below(dir.path());
    let error = DarkmatterSchemas::new(context_at(dir.path()))
        .with_baseline_from_file(dir.path().join(CATALOG_PATH))
        .err()
        .expect("a catalog holding a slot is not a baseline");
    assert_refused("catalog", error);
    let catalog = GlobalCatalog::from_file(&dir.path().join(CATALOG_PATH), DARKMATTER_GLOBALS, &context_at(dir.path()))
        .expect_err("the catalog itself refuses the slot");
    assert!(matches!(catalog.reason, CatalogErrorReason::SlotsNotAllowed(_)), "{catalog}");
    assert_eq!(catalog.slot_code(), Some(SLOT_NOT_ALLOWED_IN_BASELINE_CODE));

    // A plain schema file, its slot written in it and through an import.
    let dir = tempfile::tempdir().expect("temp dir");
    std::fs::write(dir.path().join("plain.yaml"), "$schema:\n    title: string\n").unwrap();
    std::fs::write(dir.path().join("direct.yaml"), "$schema:\n    tag: enum({{ env.TAGS }})\n").unwrap();
    std::fs::write(dir.path().join("types.yaml"), "kind: schema\ntypes:\n    tag: enum({{ env.TAGS }})\n").unwrap();
    std::fs::write(dir.path().join("imported.yaml"), "$schema:\n    tag: tag@./types.yaml\n").unwrap();
    DarkmatterSchemas::new(context_at(dir.path()))
        .with_baseline_from_file(dir.path().join("plain.yaml"))
        .expect("the control file loads");
    for case in ["direct", "imported"] {
        let error = DarkmatterSchemas::new(context_at(dir.path()))
            .with_baseline_from_file(dir.path().join(format!("{case}.yaml")))
            .err()
            .expect(case);
        assert_refused(case, error);
    }

    // An in-memory schema.
    let schema = simplified_schema::parse_yaml_schema(&serde_yaml_ng::from_str("tag: enum({{ env.TAGS }})").unwrap())
        .expect("a template parses");
    let error = DarkmatterSchemas::new(context_at(dir.path())).with_baseline(schema).err().expect("in memory");
    assert_refused("in memory", error);
}

/// The old separately embedded baseline under `docs/schemas/` is gone, and no
/// Darkmatter source or test names or includes it. A regular file Git reports
/// free of the old path is not opened (a link always is): opening every source file of the area took
/// about 2.5 s on native Windows alone and about 7 s in the package run.
#[test]
fn the_old_embedded_baseline_is_deleted_and_never_included() {
    let area = biscuit_test_harness::manifest_dir!().join("..");
    let old = ["docs", "schemas", "darkmatter.yaml"].join("/");
    assert!(!area.join(&old).exists());
    let needle = format!("darkmatter/{old}");
    let include = format!("{old}\")");
    let roots = ["lib/src", "lib/tests", "cli/src", "cli/tests", "dmls/src", "dmls/tests"];
    let pathspecs = roots.map(|root| format!(":(glob){root}/**/*.rs"));
    // Both spellings contain `old`, so Git's answer covers them.
    let skippable = git_prefilter::clean_tracked_files_without(&area, &[old.as_str()], &pathspecs.each_ref().map(String::as_str));
    let mut offenders = Vec::new();
    let mut pending: Vec<_> = roots.iter().map(|dir| area.join(dir)).collect();
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("readable source tree") {
            let entry = entry.expect("entry");
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                let key = path
                    .strip_prefix(&area)
                    .expect("below the area")
                    .components()
                    .map(|component| component.as_os_str().to_string_lossy())
                    .collect::<Vec<_>>()
                    .join("/");
                if skippable.skips(&key, entry.file_type().expect("file type")) {
                    continue;
                }
                let text = std::fs::read_to_string(&path).expect("source");
                let names_old = text.lines().any(|line| {
                    (line.contains(&needle) || line.contains(&include)) && !line.contains("is_none()")
                });
                if names_old {
                    offenders.push(path);
                }
            }
        }
    }
    assert!(offenders.is_empty(), "{offenders:#?}");
}

// ── input robustness matrix ────────────────────────────────────────────────

/// The plan's global-catalog matrix: every (column, row) cell.
const COLUMNS: [&str; 8] = ["kind", "$schema", "fm", "ctx", "current", "env", "err", "timing"];
const ROWS: [&str; 9] =
    ["control", "absent", "null", "wrong_type", "one_wrong", "every_wrong", "empty", "duplicate", "trailing"];

/// Which file a cell edits.
#[derive(Clone, Copy)]
enum File {
    Catalog = 0,
    Fm = 1,
    Error = 4,
    Timing = 5,
}

/// The expected public outcome: the loaded globals, or a failure at `field`.
#[derive(Clone, Copy, Debug)]
enum Expect {
    Loads,
    Missing(&'static str),
    Null(&'static str),
    WrongType(&'static str),
    Empty(&'static str),
    /// The document is not valid YAML; nothing names a field.
    Yaml,
    /// The declaration does not parse or resolve.
    Resolve(&'static str),
}

fn replace_once(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "`{from}` occurs once");
    text.replacen(from, to, 1)
}

fn tail(text: &str, from: &str, to: &str) -> String {
    let start = text.find(from).unwrap_or_else(|| panic!("`{from}` occurs"));
    format!("{}{to}", &text[..start])
}

/// The context type's members, as an inline block under `name`, with every
/// line passed through `member`.
fn context_block(texts: &Texts, name: &str, member: impl Fn(&str) -> String) -> String {
    let partial = &texts.0[3];
    let body = &partial[partial.find("    context:\n").expect("context type") + "    context:\n".len()..];
    // Inlined in the catalog, the partial's local `recent-commits` helper is
    // named by its file.
    let members: String = body
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(|line| line.replacen("recent-commits(generated; required; category(Repository)) ->", "recent-commits(generated; required; category(Repository))@./partials/context-variables.yaml ->", 1))
        .map(|line| format!("{}\n", member(&line)))
        .collect();
    format!("    {name}:\n{members}")
}

const CTX_LINE: &str = "    ctx: context@./partials/context-variables.yaml -> context captured once at the start of the document's lifecycle\n";
const CURRENT_LINE: &str = "    current: context@./partials/context-variables.yaml -> the same context, materialized lazily when an event reads it, plus any members the selected host adds\n";

fn check_cell(column: &str, row: &str, file: File, edit: impl Fn(&Texts, &str) -> String, expect: Expect) {
    assert!(COLUMNS.contains(&column) && ROWS.contains(&row), "{column}/{row} is a matrix cell");
    let mut texts = shipped!();
    let index = file as usize;
    let edited = edit(&texts, &texts.0[index]);
    if row != "control" {
        assert_ne!(edited, texts.0[index], "{column}/{row} edits its file");
    }
    texts.0[index] = edited;
    let outcome = texts.load();
    let failure = |error: &CatalogError| (error.field.clone(), format!("{:?}", error.reason));
    match (expect, &outcome) {
        (Expect::Loads, Ok(catalog)) => {
            // Public results: every global, so the baseline too, means what
            // the built-in one does.
            for built_in in GlobalCatalog::darkmatter().globals() {
                let global = catalog.global(built_in.name()).unwrap_or_else(|| panic!("{}", built_in.name()));
                let same = simplified_schema::resolve::same_resolved_value(
                    global.definition(),
                    global.definitions(),
                    built_in.definition(),
                    built_in.definitions(),
                );
                assert!(same, "{column}/{row}: `{}`", built_in.name());
                assert_eq!(global.description(), built_in.description(), "{column}/{row}");
            }
        }
        (Expect::Missing(field), Err(error)) => {
            assert_eq!(error.field, field, "{column}/{row}: {error}");
            assert!(matches!(error.reason, CatalogErrorReason::Missing), "{column}/{row}: {error}");
        }
        (Expect::Null(field), Err(error)) => {
            assert_eq!(error.field, field, "{column}/{row}: {error}");
            assert!(matches!(error.reason, CatalogErrorReason::Null), "{column}/{row}: {error}");
        }
        (Expect::WrongType(field), Err(error)) => {
            assert_eq!(error.field, field, "{column}/{row}: {error}");
            assert!(matches!(error.reason, CatalogErrorReason::WrongType { .. }), "{column}/{row}: {error}");
        }
        (Expect::Empty(field), Err(error)) => {
            assert_eq!(error.field, field, "{column}/{row}: {error}");
            assert!(matches!(error.reason, CatalogErrorReason::Empty), "{column}/{row}: {error}");
        }
        (Expect::Yaml, Err(error)) => {
            assert!(matches!(error.reason, CatalogErrorReason::Yaml(_)), "{column}/{row}: {error}");
        }
        (Expect::Resolve(field), Err(error)) => {
            assert_eq!(error.field, field, "{column}/{row}: {error}");
            assert!(matches!(error.reason, CatalogErrorReason::Resolve(_)), "{column}/{row}: {error}");
        }
        (expect, outcome) => panic!(
            "{column}/{row}: expected {expect:?}, got {:?}",
            outcome.as_ref().map(|_| "a loaded catalog").map_err(failure)
        ),
    }
}

macro_rules! matrix {
    ($($test:ident: $column:literal / $row:literal, $file:ident, $edit:expr => $expect:expr;)+) => {
        $(
            #[test]
            fn $test() {
                check_cell($column, $row, File::$file, $edit, $expect);
            }
        )+

        /// The generated tests are exactly the plan's cells.
        #[test]
        fn the_matrix_tests_cover_every_global_catalog_cell_once() {
            let generated: Vec<(&str, &str)> = vec![$(($column, $row)),+];
            let unique: BTreeSet<_> = generated.iter().copied().collect();
            assert_eq!(unique.len(), generated.len(), "a cell is generated twice");
            let table: BTreeSet<_> =
                COLUMNS.iter().flat_map(|column| ROWS.iter().map(move |row| (*column, *row))).collect();
            assert_eq!(unique, table);
        }
    };
}

matrix! {
    // ── kind ──
    kind_control: "kind" / "control", Catalog, |_, t| t.to_string() => Expect::Loads;
    kind_absent: "kind" / "absent", Catalog, |_, t| replace_once(t, "kind: schema\n", "") => Expect::Missing("kind");
    kind_null: "kind" / "null", Catalog, |_, t| replace_once(t, "kind: schema\n", "kind: null\n") => Expect::Null("kind");
    kind_wrong_type: "kind" / "wrong_type", Catalog, |_, t| replace_once(t, "kind: schema\n", "kind: 42\n") => Expect::WrongType("kind");
    // N/A for a scalar: a collection substituted there fails.
    kind_one_wrong: "kind" / "one_wrong", Catalog, |_, t| replace_once(t, "kind: schema\n", "kind: [schema, 1]\n") => Expect::WrongType("kind");
    kind_every_wrong: "kind" / "every_wrong", Catalog, |_, t| replace_once(t, "kind: schema\n", "kind: [1, 2]\n") => Expect::WrongType("kind");
    kind_empty: "kind" / "empty", Catalog, |_, t| replace_once(t, "kind: schema\n", "kind: ''\n") => Expect::Empty("kind");
    kind_duplicate: "kind" / "duplicate", Catalog, |_, t| replace_once(t, "kind: schema\n", "kind: schema\nkind: schema\n") => Expect::Yaml;
    kind_trailing: "kind" / "trailing", Catalog, |_, t| format!("{t}---\nkind: schema\n") => Expect::Yaml;
    // ── $schema ──
    schema_control: "$schema" / "control", Catalog, |_, t| t.to_string() => Expect::Loads;
    schema_absent: "$schema" / "absent", Catalog, |_, t| tail(t, "$schema:\n", "") => Expect::Missing("$schema");
    schema_null: "$schema" / "null", Catalog, |_, t| tail(t, "$schema:\n", "$schema: null\n") => Expect::Null("$schema");
    schema_wrong_type: "$schema" / "wrong_type", Catalog, |_, t| tail(t, "$schema:\n", "$schema: ./partials/fm.yaml\n") => Expect::WrongType("$schema");
    schema_one_wrong: "$schema" / "one_wrong", Catalog, |_, t| replace_once(t, "    timing: timing@./partials", "    timing: timing@@./partials") => Expect::Resolve("$schema.timing");
    schema_every_wrong: "$schema" / "every_wrong", Catalog, |_, t| tail(t, "$schema:\n", "$schema:\n    fm: 1\n    ctx: 1\n    current: 1\n    env: 1\n    err: 1\n    timing: 1\n") => Expect::WrongType("$schema.fm");
    schema_empty: "$schema" / "empty", Catalog, |_, t| tail(t, "$schema:\n", "$schema: {}\n") => Expect::Empty("$schema");
    schema_duplicate: "$schema" / "duplicate", Catalog, |_, t| format!("{t}$schema:\n    env: object\n") => Expect::Yaml;
    schema_trailing: "$schema" / "trailing", Catalog, |_, t| format!("{t}  : [\n") => Expect::Yaml;
    // ── fm (the `fm` partial) ──
    fm_control: "fm" / "control", Fm, |_, t| t.to_string() => Expect::Loads;
    fm_absent: "fm" / "absent", Catalog, |_, t| tail(t, "    fm: ", "") + &t[t.find("    ctx: ").unwrap()..] => Expect::Missing("$schema.fm");
    fm_null: "fm" / "null", Catalog, |_, t| replace_once(t, "    fm: fm@./partials/fm.yaml", "    fm: null #") => Expect::Null("$schema.fm");
    fm_wrong_type: "fm" / "wrong_type", Catalog, |_, t| replace_once(t, "    fm: fm@./partials/fm.yaml", "    fm: 42 #") => Expect::WrongType("$schema.fm");
    fm_one_wrong: "fm" / "one_wrong", Fm, |_, t| replace_once(t, "title: \"string -> Human", "title: \"strng -> Human") => Expect::Resolve("$schema.fm");
    fm_every_wrong: "fm" / "every_wrong", Fm, |_, t| tail(t, "    fm:\n", "    fm:\n        title: strng\n        tags: nmber[]\n        draft: bolish\n") => Expect::Resolve("$schema.fm");
    fm_empty: "fm" / "empty", Fm, |_, t| tail(t, "    fm:\n", "    fm: {}\n") => Expect::Empty("$schema.fm");
    fm_duplicate: "fm" / "duplicate", Fm, |_, t| replace_once(t, "        tags: \"string[] -> Freeform document tags.\"\n", "        tags: \"string[] -> Freeform document tags.\"\n        tags: string\n") => Expect::Resolve("$schema.fm");
    fm_trailing: "fm" / "trailing", Fm, |_, t| format!("{t}---\nextra: 1\n") => Expect::Resolve("$schema.fm");
    // ── ctx (its declaration, inlined where a member is edited) ──
    ctx_control: "ctx" / "control", Catalog, |_, t| t.to_string() => Expect::Loads;
    ctx_absent: "ctx" / "absent", Catalog, |_, t| replace_once(t, CTX_LINE, "") => Expect::Missing("$schema.ctx");
    ctx_null: "ctx" / "null", Catalog, |_, t| replace_once(t, CTX_LINE, "    ctx: null\n") => Expect::Null("$schema.ctx");
    ctx_wrong_type: "ctx" / "wrong_type", Catalog, |_, t| replace_once(t, CTX_LINE, "    ctx: true\n") => Expect::WrongType("$schema.ctx");
    ctx_one_wrong: "ctx" / "one_wrong", Catalog, |texts, t| replace_once(t, CTX_LINE, &context_block(texts, "ctx", |line| line.replacen("cwd: \"string(", "cwd: \"strng(", 1))) => Expect::Resolve("$schema.ctx");
    ctx_every_wrong: "ctx" / "every_wrong", Catalog, |texts, t| replace_once(t, CTX_LINE, &context_block(texts, "ctx", |line| format!("{}: strng", line.split(':').next().unwrap()))) => Expect::Resolve("$schema.ctx");
    ctx_empty: "ctx" / "empty", Catalog, |_, t| replace_once(t, CTX_LINE, "    ctx: {}\n") => Expect::Empty("$schema.ctx");
    ctx_duplicate: "ctx" / "duplicate", Catalog, |texts, t| replace_once(t, CTX_LINE, &context_block(texts, "ctx", |line| if line.trim_start().starts_with("cwd:") { format!("{line}\n{line}") } else { line.to_string() })) => Expect::Yaml;
    ctx_trailing: "ctx" / "trailing", Catalog, |_, t| replace_once(t, CTX_LINE, "    ctx: [context@./partials/context-variables.yaml\n") => Expect::Yaml;
    // ── current (must equal ctx) ──
    current_control: "current" / "control", Catalog, |_, t| t.to_string() => Expect::Loads;
    current_absent: "current" / "absent", Catalog, |_, t| replace_once(t, CURRENT_LINE, "") => Expect::Missing("$schema.current");
    current_null: "current" / "null", Catalog, |_, t| replace_once(t, CURRENT_LINE, "    current: null\n") => Expect::Null("$schema.current");
    current_wrong_type: "current" / "wrong_type", Catalog, |_, t| replace_once(t, CURRENT_LINE, "    current: 7\n") => Expect::WrongType("$schema.current");
    current_one_wrong: "current" / "one_wrong", Catalog, |texts, t| replace_once(t, CURRENT_LINE, &context_block(texts, "current", |line| line.replacen("cwd: \"string(", "cwd: \"strng(", 1))) => Expect::Resolve("$schema.current");
    current_every_wrong: "current" / "every_wrong", Catalog, |texts, t| replace_once(t, CURRENT_LINE, &context_block(texts, "current", |line| format!("{}: strng", line.split(':').next().unwrap()))) => Expect::Resolve("$schema.current");
    current_empty: "current" / "empty", Catalog, |_, t| replace_once(t, CURRENT_LINE, "    current: \"\"\n") => Expect::Empty("$schema.current");
    current_duplicate: "current" / "duplicate", Catalog, |_, t| replace_once(t, CURRENT_LINE, &format!("{CURRENT_LINE}{CURRENT_LINE}")) => Expect::Yaml;
    current_trailing: "current" / "trailing", Catalog, |_, t| replace_once(t, CURRENT_LINE, "    current: [context@./partials/context-variables.yaml\n") => Expect::Yaml;
    // ── env ──
    env_control: "env" / "control", Catalog, |_, t| t.to_string() => Expect::Loads;
    env_absent: "env" / "absent", Catalog, |_, t| replace_once(t, "    env: object -> environment variables captured once at the start of the document's lifecycle\n", "") => Expect::Missing("$schema.env");
    env_null: "env" / "null", Catalog, |_, t| replace_once(t, "    env: object", "    env: null #") => Expect::Null("$schema.env");
    env_wrong_type: "env" / "wrong_type", Catalog, |_, t| replace_once(t, "    env: object", "    env: string") => Expect::WrongType("$schema.env");
    env_one_wrong: "env" / "one_wrong", Catalog, |_, t| replace_once(t, "    env: object", "    env: \"{ HOME: strng, PATH: string }\" #") => Expect::Resolve("$schema.env");
    env_every_wrong: "env" / "every_wrong", Catalog, |_, t| replace_once(t, "    env: object", "    env: \"{ HOME: strng, PATH: nmber }\" #") => Expect::Resolve("$schema.env");
    env_empty: "env" / "empty", Catalog, |_, t| replace_once(t, "    env: object", "    env: \"\" #") => Expect::Empty("$schema.env");
    env_duplicate: "env" / "duplicate", Catalog, |_, t| replace_once(t, "    env: object", "    env: object\n    env: object #") => Expect::Yaml;
    env_trailing: "env" / "trailing", Catalog, |_, t| replace_once(t, "    env: object", "    env: [object") => Expect::Yaml;
    // ── err (the `err` partial) ──
    err_control: "err" / "control", Error, |_, t| t.to_string() => Expect::Loads;
    err_absent: "err" / "absent", Catalog, |_, t| replace_once(t, "    err: err@./partials/error.yaml -> the active failure\n", "") => Expect::Missing("$schema.err");
    err_null: "err" / "null", Catalog, |_, t| replace_once(t, "    err: err@./partials/error.yaml", "    err: null #") => Expect::Null("$schema.err");
    err_wrong_type: "err" / "wrong_type", Catalog, |_, t| replace_once(t, "    err: err@./partials/error.yaml", "    err: string #") => Expect::WrongType("$schema.err");
    err_one_wrong: "err" / "one_wrong", Error, |_, t| replace_once(t, "message: string(generated; required)", "message: strng(generated; required)") => Expect::Resolve("$schema.err");
    err_every_wrong: "err" / "every_wrong", Error, |_, t| tail(t, "    err:\n", "    err:\n        kind: strng\n        message: bolean\n") => Expect::Resolve("$schema.err");
    err_empty: "err" / "empty", Error, |_, t| tail(t, "    err:\n", "    err: {}\n") => Expect::Empty("$schema.err");
    err_duplicate: "err" / "duplicate", Error, |_, t| format!("{t}        message: string\n") => Expect::Resolve("$schema.err");
    err_trailing: "err" / "trailing", Error, |_, t| format!("{t}---\nextra: 1\n") => Expect::Resolve("$schema.err");
    // ── timing (the `timing` partial) ──
    timing_control: "timing" / "control", Timing, |_, t| t.to_string() => Expect::Loads;
    timing_absent: "timing" / "absent", Catalog, |_, t| replace_once(t, "    timing: timing@./partials/timing.yaml -> observed durations\n", "") => Expect::Missing("$schema.timing");
    timing_null: "timing" / "null", Catalog, |_, t| replace_once(t, "    timing: timing@./partials/timing.yaml", "    timing: null #") => Expect::Null("$schema.timing");
    timing_wrong_type: "timing" / "wrong_type", Catalog, |_, t| replace_once(t, "    timing: timing@./partials/timing.yaml", "    timing: number #") => Expect::WrongType("$schema.timing");
    timing_one_wrong: "timing" / "one_wrong", Timing, |_, t| replace_once(t, "step_ms: \"number(integer; min(0); generated)", "step_ms: \"number(integer; min(0); generatd)") => Expect::Resolve("$schema.timing");
    timing_every_wrong: "timing" / "every_wrong", Timing, |_, t| tail(t, "    timing:\n", "    timing:\n        document_ms: nmber\n        total_ms: nmber\n        step_ms: nmber\n") => Expect::Resolve("$schema.timing");
    timing_empty: "timing" / "empty", Timing, |_, t| tail(t, "    timing:\n", "    timing: {}\n") => Expect::Empty("$schema.timing");
    timing_duplicate: "timing" / "duplicate", Timing, |_, t| format!("{t}        step_ms: number\n") => Expect::Resolve("$schema.timing");
    timing_trailing: "timing" / "trailing", Timing, |_, t| format!("{t}  : [\n") => Expect::Resolve("$schema.timing");
}

/// `text` with every `; category(…)` annotation removed: the shared context
/// type as it was written before the `ctx` categories.
fn without_categories(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("; category(") {
        let end = start + rest[start..].find(')').expect("a closed annotation") + 1;
        out.push_str(&rest[..start]);
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

/// Removes every `key` member below `value`; how many were removed.
fn erase(value: &mut serde_json::Value, key: &str) -> usize {
    match value {
        serde_json::Value::Object(map) => {
            let own = usize::from(map.shift_remove(key).is_some());
            own + map.values_mut().map(|child| erase(child, key)).sum::<usize>()
        }
        serde_json::Value::Array(items) => items.iter_mut().map(|child| erase(child, key)).sum(),
        _ => 0,
    }
}

/// The `ctx` categories change the validation baseline only by their
/// `x-darkmatter-category` annotations: with those erased, the baseline
/// lowered from the shipped shared type equals the one lowered from it
/// without its `category(…)` constraints, member for member.
#[test]
fn categories_change_the_baseline_only_by_their_annotation() {
    let lower = |texts: &Texts| {
        let catalog = texts.load().expect("the catalog loads");
        let (schema, definitions) = catalog.baseline().expect("`fm` is declared");
        to_json_schema_with_definitions(&schema, &definitions).expect("lowers")
    };
    let shipped = shipped!();
    let mut before = shipped!();
    before.0[3] = without_categories(&before.0[3]);
    assert_eq!(before.0[3].matches("; category(").count(), 0);
    assert_eq!(shipped.0[3].matches("; category(").count(), 100);

    let mut categorized = lower(&shipped);
    assert_eq!(categorized, darkmatter_base_json_schema(), "the fixture lowers to the shipped baseline");
    assert_eq!(erase(&mut categorized, "x-darkmatter-category"), 100);
    assert_eq!(categorized, lower(&before));
}

/// `current` declared with a valid shape that differs from `ctx` fails on the
/// shared-shape rule, not on its own definition.
#[test]
fn a_current_shape_differing_from_ctx_is_a_mismatch() {
    let mut texts = shipped!();
    let block = context_block(&texts, "current", |line| line.replacen("cwd: \"string(", "cwd: \"number(", 1));
    texts.0[0] = replace_once(&texts.0[0], CURRENT_LINE, &block);
    let error = texts.load().expect_err("current differs from ctx");
    assert_eq!(error.field, "$schema.current");
    assert!(matches!(&error.reason, CatalogErrorReason::Mismatch(target) if target == "ctx"), "{error}");
}

// ── shared shapes across definition tables ──────────────────────────────────

/// A library whose `context` holds a structured `inner` used once, which is
/// stored as its own definition. `bound` is `inner`'s lower bound.
fn shape_library(bound: u32) -> String {
    format!("kind: schema\ntypes:\n    inner: \"{{ n: number(min({bound})) }}\"\n    context: \"{{ a: string, box: inner }}\"\n")
}

/// A catalog declaring every Darkmatter global, `ctx` and `current` as given.
fn shape_catalog(ctx: &str, current: &str) -> String {
    format!(
        "kind: schema\n$schema:\n    fm: \"{{ title: string }}\"\n    ctx: \"{ctx} -> the start\"\n    current: \"{current} -> \
         lazily\"\n    env: object\n    err: \"{{ message: string }}\"\n    timing: \"{{ ms: number }}\"\n"
    )
}

/// `host/catalog.yaml` loaded from its texts beside `host/types.yaml` (bound
/// 1), `host/copy.yaml` (an equal copy), and `host/other.yaml` (bound 2).
fn load_shapes(ctx: &str, current: &str, requirements: &[GlobalRequirement]) -> Result<GlobalCatalog, CatalogError> {
    let (catalog, equal, other) = (shape_catalog(ctx, current), shape_library(1), shape_library(2));
    GlobalCatalog::from_documents(
        "host/catalog.yaml",
        &[
            ("host/catalog.yaml", catalog.as_str()),
            ("host/types.yaml", equal.as_str()),
            ("host/copy.yaml", equal.as_str()),
            ("host/other.yaml", other.as_str()),
        ],
        requirements,
    )
}

/// The Darkmatter requirements without `current`'s shared-shape rule.
fn unchecked_requirements() -> Vec<GlobalRequirement> {
    DARKMATTER_GLOBALS.iter().cloned().map(|requirement| GlobalRequirement { same_as: None, ..requirement }).collect()
}

const BACKED: &str = "context@./types.yaml";
const COPIED: &str = "context@./copy.yaml";
const INLINE: &str = "{ a: string, box: inner@./types.yaml }";
const BOUND_TWO: &str = "context@./other.yaml";

/// `ctx` and `current` are equal when their resolved values are, wherever
/// each stores its bodies: one imported and one written inline, or each
/// imported from its own copy of the type. The stored `context` and the
/// single-use `inner` are each a definition of the importing declaration.
#[test]
fn equal_bodies_in_separate_definition_tables_declare_the_same_shape() {
    for (ctx, current) in [(BACKED, INLINE), (INLINE, BACKED), (BACKED, COPIED)] {
        let catalog = load_shapes(ctx, current, DARKMATTER_GLOBALS).unwrap_or_else(|error| panic!("{ctx} / {current}: {error}"));
        let record = GlobalCatalogRecord::of("host/catalog.yaml", &catalog);
        let accepted = GlobalCatalog::from_record(record, DARKMATTER_GLOBALS)
            .unwrap_or_else(|error| panic!("{ctx} / {current}: the record is accepted: {error:?}"));
        assert_eq!(accepted, catalog, "{ctx} / {current}");
        for name in ["ctx", "current"] {
            let declaration = catalog.global(name).expect("declared");
            let stored: BTreeSet<&str> = declaration.definitions().iter().map(|(key, _)| key.name.as_str()).collect();
            let written = if name == "ctx" { ctx } else { current };
            let outer = single(declaration.definition());
            if written == INLINE {
                assert!(matches!(outer.ty, TypeExpr::InlineObject(_)), "{name}: {outer:?}");
                assert_eq!(stored, BTreeSet::from(["inner"]), "{name}");
            } else {
                assert!(matches!(outer.ty, TypeExpr::Ref(ref key) if key.name == "context"), "{name}: {outer:?}");
                assert_eq!(stored, BTreeSet::from(["context", "inner"]), "{name}");
            }
            let shape = declaration.shape().expect("an object shape");
            assert_eq!(shape.properties.keys().collect::<Vec<_>>(), ["a", "box"], "{name}");
        }
    }
}

/// One nested bound that differs (`min(1)` against `min(2)` inside the
/// stored `inner`) is a different shape, through source loading and through
/// record acceptance alike.
#[test]
fn a_differing_nested_bound_is_a_different_shape() {
    for (ctx, current) in [(BACKED, BOUND_TWO), (INLINE, BOUND_TWO)] {
        let error = load_shapes(ctx, current, DARKMATTER_GLOBALS).expect_err("the nested bound differs");
        assert_eq!(error.field, "$schema.current", "{ctx} / {current}");
        assert!(matches!(&error.reason, CatalogErrorReason::Mismatch(target) if target == "ctx"), "{ctx} / {current}: {error}");

        let unchecked = load_shapes(ctx, current, &unchecked_requirements()).expect("each declaration is valid alone");
        let record = GlobalCatalogRecord::of("host/catalog.yaml", &unchecked);
        let error = GlobalCatalog::from_record(record, DARKMATTER_GLOBALS).expect_err("the record is refused");
        assert_eq!(error, RecordError::new("/globals/2", "`current` must declare the same shape as `ctx`"), "{ctx} / {current}");
    }
}

#[test]
fn a_kind_other_than_schema_is_refused() {
    let mut texts = shipped!();
    texts.0[0] = replace_once(&texts.0[0], "kind: schema\n", "kind: schema-trigger\n");
    let error = texts.load().expect_err("not a schema catalog");
    assert_eq!(error.field, "kind");
    assert!(matches!(error.reason, CatalogErrorReason::WrongKind { .. }), "{error}");
}

#[test]
fn an_unknown_global_or_header_field_is_refused() {
    let mut texts = shipped!();
    texts.0[0] = format!("{}    tracking: object\n", texts.0[0]);
    let error = texts.load().expect_err("tracking is not a Darkmatter global");
    assert_eq!(error.field, "$schema.tracking");
    assert!(matches!(error.reason, CatalogErrorReason::Unknown));
    let mut texts = shipped!();
    texts.0[0] = format!("name: globals\n{}", texts.0[0]);
    assert_eq!(texts.load().expect_err("name is not a header field").field, "name");
}

// ── shape versus availability ──────────────────────────────────────────────

/// The catalog declares `err`'s shape, but `md`'s `initialize` view declares
/// it unavailable: a read fails with the view's reason and never falls back
/// to a document `err` property, which `fm.err` still reads.
#[test]
fn an_unavailable_err_fails_with_the_views_reason_not_fm_err() {
    use darkmatter::lifecycle::registry::EventRegistry;
    use darkmatter::markdown::MarkdownError;
    use darkmatter::markdown::compose::EffectiveStateBuilder;
    use darkmatter::markdown::compose::expression::{
        AuthoredMode, Availability, BindingError, EvaluationSession, ExpressionError, RuntimeBinding,
        evaluate_prepared, prepare_value,
    };

    assert!(GlobalCatalog::darkmatter().global("err").is_some());
    let registry = EventRegistry::md();
    let initialize = registry.id("initialize").expect("md registers initialize");
    let view = registry.globals(initialize).clone();
    let Some(Availability::Unavailable(reason)) = registry.err_availability(initialize).cloned() else {
        panic!("`err` is unavailable in initialize");
    };
    let frontmatter = serde_json::json!({ "err": { "msg": "from the document" } });
    let document = EffectiveStateBuilder::new()
        .with_frontmatter(serde_json::from_value(frontmatter).expect("map"))
        .build()
        .expect("state");
    let runtime = view.globals().map(|global| {
        let binding = match global.availability() {
            Availability::Unavailable(reason) => RuntimeBinding::unavailable(reason.clone()),
            _ => RuntimeBinding::eager(serde_json::json!({})),
        };
        (global.root().to_string(), binding)
    });
    let session = EvaluationSession::associate(view.clone(), &document, runtime.collect::<Vec<_>>()).expect("session");
    let render = |text: &str| {
        let prepared = prepare_value(&serde_json::json!(text), AuthoredMode::InterpolatedValue).expect("prepares");
        evaluate_prepared(&prepared, &session)
    };
    let error = render("{{ err.msg }}").expect_err("`err` is unavailable");
    let MarkdownError::Interpolation { cause, .. } = &error else { panic!("{error:?}") };
    let ExpressionError::Binding(binding) = cause.as_ref() else { panic!("{cause:?}") };
    let BindingError::Unavailable(read) = binding.as_ref() else { panic!("{binding:?}") };
    assert_eq!((read.root.as_str(), read.reason.code()), ("err", reason.code()));
    assert_eq!(render("{{ fm.err.msg }}").expect("document data"), serde_json::json!("from the document"));
}
