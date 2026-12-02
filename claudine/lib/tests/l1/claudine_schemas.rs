//! Claudine's schema bundle under `claudine/registration/` (`2026-10-21-claudine-schemas`,
//! criteria 1–5): the bundle's files load through Darkmatter's loader, the action
//! types agree with the lifecycle parser's verb inventory and Darkmatter's
//! catalogs, the bundles copy the category short forms, all three lifecycle
//! stack families are typed recursively, and the fixture corpus under
//! `tests/fixtures/claudine-schemas/` gets its decided verdicts through the
//! same trigger-discovery path DMLS uses.
//!
//! Every bundle is loaded as Claudine's registered host profile, from the
//! bytes alone as the in-process launch loads its compiled registration
//! ([`SchemaRepo::discover`]) or published into the fixture home and loaded
//! through a `register` entry ([`SchemaRepo::discover_installed`]), and is
//! copied into a temporary repository's `registration/` folder (no schema
//! root) for the tests that import its types. Documents are judged from a
//! context built from a `RequestSnapshot` with that fixture home, so neither
//! the checkout nor the process environment is consulted. Each test reads
//! the repository files it needs with `include_str!`, so a change to one of
//! them schedules exactly the tests that read it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use biscuit_file::FileResolutionContext;
use claudine::composition::lifecycle::actions::all_lifecycle_verbs;
use claudine::composition::parse_lifecycle_config;
use darkmatter::effects::effect_descriptors;
use darkmatter::lifecycle::schema_projection::LifecycleSchemaProjection;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::compose::expression::expression_function_descriptors;
use darkmatter::markdown::compose::{ComposeSource, RequestSnapshot, build_resolution_context};
use simplified_schema::triggers::{PathSubject, parse_trigger_envelope_from_str};
use simplified_schema::validate::build_position_map;
use claudine::composition::registration::{FileKind, PublishedFile, RegistrationInventory};
use darkmatter::config::registration::{RegisteredHostProfile, RegisteredHosts};
use darkmatter::markdown::schemas::{DarkmatterSchemas, ValidationReport};
use simplified_schema::SchemaError;
use serde_json::{Value, json};

/// A key that selects `composition.yaml` without adding a lifecycle stack.
/// `initialize`, `cancelled`, and `finalize` are shared with Darkmatter's
/// `md` host and select nothing on their own, so a probe of Claudine's types
/// for them carries this line.
pub(crate) const CLAUDINE_SELECTOR: &str = "agent: claude";

/// One bundle file: its name under the bundle's `schemas/` and its text.
pub(crate) type BundleFile = (&'static str, String);

/// A temporary repository whose `registration/` folder holds a copy of a
/// schema bundle (outside every schema root), with a fixture home beside it.
pub(crate) struct SchemaRepo {
    _dir: tempfile::TempDir,
    docs: PathBuf,
    home: PathBuf,
    files: Vec<BundleFile>,
}

impl SchemaRepo {
    /// A repository holding `files` in `registration/`. The `.git` skeleton
    /// makes the folder a repository without spawning Git, so its `schemas/`
    /// (absent) is the file-tree-root schema location of every document
    /// under it.
    pub(crate) fn new(files: &[BundleFile]) -> Self {
        let dir = tempfile::tempdir().expect("temp dir");
        let repo = dir.path().join("repo");
        let git = repo.join(".git");
        std::fs::create_dir_all(git.join("objects")).expect("git objects");
        std::fs::create_dir_all(git.join("refs/heads")).expect("git refs");
        std::fs::write(git.join("HEAD"), "ref: refs/heads/main\n").expect("git HEAD");
        std::fs::write(git.join("config"), "[core]\nrepositoryformatversion = 0\nbare = false\n")
            .expect("git config");
        let registration = repo.join("registration");
        std::fs::create_dir_all(&registration).expect("registration dir");
        for (name, text) in files {
            std::fs::write(registration.join(name), text).expect("write schema");
        }
        let docs = repo.join("docs");
        std::fs::create_dir_all(&docs).expect("docs dir");
        let home = dir.path().join("home");
        std::fs::create_dir_all(&home).expect("home dir");
        Self { _dir: dir, docs, home, files: files.to_vec() }
    }

    /// Writes a document into the repository's `docs/` folder.
    pub(crate) fn write_document(&self, name: &str, text: &str) -> PathBuf {
        let path = self.docs.join(name);
        std::fs::write(&path, text).expect("write document");
        path
    }

    /// The context of a document in `docs/`, built from a snapshot carrying
    /// the fixture home and an empty environment.
    pub(crate) fn context(&self) -> FileResolutionContext {
        let snapshot = RequestSnapshot::new(&self.docs).with_home(Some(self.home.clone()));
        build_resolution_context(&snapshot).expect("fixture context")
    }

    /// The bundle as Claudine's registered host, loaded from its bytes as
    /// the in-process launch loads its compiled registration, with the
    /// repository's schema-root triggers above it.
    ///
    /// ## Errors
    ///
    /// The registration's refusals, as text, when the bundle does not load.
    pub(crate) fn discover(&self) -> Result<Discovered, String> {
        self.discover_with_hosts(registered_hosts_of(&self.files)?)
    }

    /// The bundle published into the fixture home by Claudine's publisher
    /// and loaded through a `register` entry naming its manifest, as
    /// Darkmatter loads an installed registration.
    ///
    /// ## Errors
    ///
    /// The registration's warnings, as text, when the bundle does not load.
    pub(crate) fn discover_installed(&self) -> Result<Discovered, String> {
        self.discover_installed_inventory(&inventory_of(&self.files))
    }

    /// Publishes the specified inventory so both readers can judge the same bundle format.
    pub(crate) fn discover_installed_inventory(&self, inventory: &RegistrationInventory) -> Result<Discovered, String> {
        use darkmatter::config::load::{ConfigRevision, Registration};
        claudine::composition::registration::publish(&self.home, inventory).map_err(|error| error.to_string())?;
        let entry = Registration {
            reference: claudine::composition::registration::MANIFEST_REFERENCE.to_string(),
            index: 0,
            declared_in: self.home.join(".darkmatter.yaml"),
            revision: ConfigRevision::User,
            at: None,
        };
        let loaded = darkmatter::config::registration::load_entries(
            &[entry],
            &self.context(),
            darkmatter::config::registration::md_owned_names(),
        );
        if !loaded.diagnostics.is_empty() {
            let messages: Vec<&str> = loaded.diagnostics.iter().map(|diagnostic| diagnostic.message.as_str()).collect();
            return Err(messages.join("\n"));
        }
        self.discover_with_hosts(Arc::new(RegisteredHosts::new(Arc::new(loaded))))
    }

    pub(crate) fn discover_with_hosts(&self, hosts: Arc<RegisteredHosts>) -> Result<Discovered, String> {
        let context = self.context();
        let profile = match hosts.claims() {
            [darkmatter::config::registration::HostClaim::Agreed { profile, .. }] => Arc::clone(profile),
            other => return Err(format!("one agreed Claudine claim, not {other:?}")),
        };
        let schemas = DarkmatterSchemas::new(context.clone())
            .with_registered_hosts(hosts)
            .with_trigger_discovery()
            .map_err(|error| error.to_string())?;
        Ok(Discovered { schemas, profile, context })
    }
}

/// The registration inventory `files` describe: each file as a `schemas/`
/// member (its kind and name taken from the compiled member of that name),
/// the compiled namespace members it does not replace, which the host
/// catalog and the lifecycle artifact need, and the compiled lifecycle
/// artifact.
///
/// The compiled members are read from the compiled table, not from
/// [`RegistrationInventory::claudine`], whose first use verifies the whole
/// compiled registration (about 0.35 s of every matrix cell);
/// [`inventory_of_the_compiled_members_is_the_compiled_inventory`] keeps the
/// two equal.
pub(crate) fn inventory_of(files: &[BundleFile]) -> RegistrationInventory {
    use claudine::composition::inventory::{self, MemberKind};
    let mut members: Vec<PublishedFile> = files
        .iter()
        .map(|(name, text)| {
            let member = claudine::composition::inventory::member(name);
            let kind = member.map_or(FileKind::Library, |member| member.kind.into());
            PublishedFile::new(format!("schemas/{name}"), kind, member.and_then(|member| member.name), text.clone().into_bytes())
        })
        .collect();
    for member in inventory::members_of(MemberKind::Namespace) {
        let path = member.bundle_path();
        if !members.iter().any(|kept| kept.path() == path) {
            members.push(PublishedFile::new(path, FileKind::Namespace, member.name, member.bytes()));
        }
    }
    if !members.iter().any(|kept| kept.path() == inventory::LIFECYCLE_BUNDLE_PATH) {
        members.push(PublishedFile::new(
            inventory::LIFECYCLE_BUNDLE_PATH,
            FileKind::Lifecycle,
            None::<&'static str>,
            inventory::LIFECYCLE_ARTIFACT,
        ));
    }
    // The compiled inventory's version is this package's: the test crate
    // belongs to the same package.
    RegistrationInventory::from_members(env!("CARGO_PKG_VERSION"), members)
}

/// `inventory_of` agrees with the verified compiled inventory, which
/// [`registered_hosts_of`] serves prepared when it is given exactly the
/// compiled files.
#[test]
fn inventory_of_the_compiled_members_is_the_compiled_inventory() {
    let files: Vec<BundleFile> = claudine::composition::inventory::members()
        .iter()
        .map(|member| (member.path, member.text.to_string()))
        .collect();
    assert!(inventory_of(&files) == *RegistrationInventory::claudine(), "the compiled members' inventory");
}

/// The registered hosts of `files` ([`inventory_of`]): the process's
/// prepared compiled registration when they are exactly its files, and a
/// profile prepared from their text otherwise.
///
/// ## Errors
///
/// The registration's refusals, as text, each naming its file.
pub(crate) fn registered_hosts_of(files: &[BundleFile]) -> Result<Arc<RegisteredHosts>, String> {
    let inventory = inventory_of(files);
    // Compared only when the member counts agree: the first use of the
    // compiled inventory verifies it, which costs more than most cells.
    let compiled_count = claudine::composition::inventory::members().len() + 1;
    if inventory.members().count() == compiled_count && inventory == *RegistrationInventory::claudine() {
        return Ok(Arc::clone(claudine::composition::schema::bundle::claudine_hosts()));
    }
    let profile = claudine::composition::schema::bundle::profile_of(&inventory).map_err(|refusals| {
        refusals.iter().map(|refusal| format!("{}: {}", refusal.file.display(), refusal.message)).collect::<Vec<_>>().join("\n")
    })?;
    Ok(claudine::composition::schema::bundle::hosts_of(profile))
}

/// A loaded bundle, reused for every document of one test.
pub(crate) struct Discovered {
    pub(crate) schemas: DarkmatterSchemas,
    /// The bundle's registered profile.
    pub(crate) profile: Arc<RegisteredHostProfile>,
    context: FileResolutionContext,
}

/// What Darkmatter decided for one document.
pub(crate) struct Judged {
    /// Whether `composition.yaml`'s trigger matched.
    pub(crate) claudine: bool,
    /// Whether `inline-composition.yaml`'s trigger matched.
    pub(crate) inline: bool,
    /// The effective schema's top-level properties, in every arm of a root
    /// union.
    pub(crate) properties: BTreeSet<String>,
    /// The validation verdict.
    pub(crate) report: ValidationReport,
    /// The frontmatter as the validated document holds it: converted by the
    /// one conversion engine, as Claudine's preparation reads it.
    pub(crate) held: Value,
    /// The effective schema's isolated keys ([`EffectiveSchema::isolated_keys`]).
    ///
    /// [`EffectiveSchema::isolated_keys`]: darkmatter::markdown::schemas::EffectiveSchema::isolated_keys
    pub(crate) isolated: BTreeSet<String>,
    /// The same keys found without assembling the schema
    /// ([`DarkmatterSchemas::isolated_keys_for`]).
    ///
    /// [`DarkmatterSchemas::isolated_keys_for`]: darkmatter::markdown::schemas::DarkmatterSchemas::isolated_keys_for
    pub(crate) isolated_unassembled: BTreeSet<String>,
}

impl Discovered {
    /// Whether the registered trigger whose file text is `trigger` selects
    /// the document at `path`.
    pub(crate) fn selects(&self, path: &Path, trigger: &str) -> bool {
        let markdown = Markdown::try_from(path).expect("document loads");
        let frontmatter = frontmatter_json(&markdown);
        let envelope = parse_trigger_envelope_from_str(trigger)
            .expect("the trigger parses")
            .expect("a trigger envelope");
        let subject = PathSubject::new(path, &self.context);
        self.profile
            .triggers()
            .iter()
            .filter(|registered| registered.trigger.envelope == envelope)
            .any(|registered| registered.trigger.envelope.conditions.matches(&frontmatter, &subject))
    }

    /// Judges the document at `path`: which registered triggers its
    /// frontmatter selects (identified by their envelopes), the effective
    /// schema, and the validation report.
    pub(crate) fn judge(&self, path: &Path, claudine_trigger: &str, inline_trigger: &str) -> Result<Judged, SchemaError> {
        let markdown = Markdown::try_from(path)
            .expect("document loads")
            .with_source(ComposeSource::File(path.to_path_buf()));
        let frontmatter = frontmatter_json(&markdown);
        let claudine_envelope = parse_trigger_envelope_from_str(claudine_trigger).ok().flatten();
        let inline_envelope = parse_trigger_envelope_from_str(inline_trigger).ok().flatten();
        let subject = PathSubject::new(path, &self.context);
        let mut claudine = false;
        let mut inline = false;
        for trigger in self.profile.triggers().iter().map(|registered| &registered.trigger) {
            let selected = trigger.envelope.conditions.matches(&frontmatter, &subject);
            if claudine_envelope.as_ref() == Some(&trigger.envelope) {
                claudine |= selected;
            } else if inline_envelope.as_ref() == Some(&trigger.envelope) {
                inline |= selected;
            }
        }
        let effective = self.schemas.effective_for(&markdown)?;
        // A root-union payload (`inline-composition.yaml`) keeps its
        // properties in its arms, so the declared keys are read from the
        // per-property origins too.
        let properties = effective
            .as_ref()
            .map(|effective| {
                let mut keys: BTreeSet<String> = effective.origins.keys().cloned().collect();
                if let Some(declared) = effective.json_schema["properties"].as_object() {
                    keys.extend(declared.keys().cloned());
                }
                keys
            })
            .unwrap_or_default();
        // The same judgment `DarkmatterSchemas::validate` makes, without
        // resolving the effective schema a second time.
        let mut data = frontmatter.clone();
        if let Some(map) = data.as_object_mut() {
            map.remove("$schema");
        }
        let report = match &effective {
            Some(effective) => effective.validate(&data),
            None => ValidationReport {
                valid: true,
                problems: Vec::new(),
                pending: Vec::new(),
                deferred: Vec::new(),
                advisories: Vec::new(),
                trigger_findings: Vec::new(),
                defaults: Vec::new(),
                key_advice: Vec::new(),
            },
        };
        let held = match &effective {
            Some(effective) => effective.coerce_frontmatter_with_pending(&data, &Default::default()).value,
            None => data,
        };
        let isolated = effective.as_ref().map(|effective| effective.isolated_keys().clone()).unwrap_or_default();
        let isolated_unassembled = self.schemas.isolated_keys_for(&markdown).as_ref().clone();
        Ok(Judged {
            claudine,
            inline,
            properties,
            report,
            held,
            isolated,
            isolated_unassembled,
        })
    }
}

pub(crate) fn frontmatter_json(markdown: &Markdown) -> Value {
    Value::Object(
        markdown
            .frontmatter()
            .as_map()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    )
}

/// Every problem as `(instance path, message)`.
pub(crate) fn problems(report: &ValidationReport) -> Vec<(String, String)> {
    report
        .problems
        .iter()
        .map(|problem| (problem.path.clone(), problem.message.clone()))
        .collect()
}

/// The resolved JSON Schema of every named type in `exports`, imported from
/// `file` in a discovered bundle: each export becomes one property of an
/// inline document schema, so the result is exactly what a reference to it
/// lowers to.
fn resolved_exports(repo: &SchemaRepo, file: &str, exports: &[&str]) -> BTreeMap<String, Value> {
    let (fragments, defs) = export_fragments(repo, file, exports);
    fragments
        .into_iter()
        .map(|(export, fragment)| {
            let mut fragment = dereferenced(&fragment, &defs, &mut Vec::new());
            strip_optional_null(&mut fragment);
            (export, fragment)
        })
        .collect()
}

/// [`resolved_exports`] as the resolver stored it: each export's fragment with
/// its `$ref`s intact, and the `$defs` they name. Dereferencing unrolls the
/// recursive lifecycle families, which costs seconds, so a test that only
/// asks whether exports resolve reads these instead.
fn export_fragments(repo: &SchemaRepo, file: &str, exports: &[&str]) -> (BTreeMap<String, Value>, Value) {
    let mut frontmatter = String::from("---\n$schema:\n");
    for export in exports {
        frontmatter.push_str(&format!("    t_{export}: \"{export}@../registration/{file}\"\n"));
    }
    frontmatter.push_str("---\n");
    let path = repo.write_document(&format!("exports-{file}.md"), &frontmatter);
    let markdown = Markdown::try_from(path.as_path())
        .expect("document loads")
        .with_source(ComposeSource::File(path.clone()));
    let effective = DarkmatterSchemas::new(repo.context())
        .effective_for(&markdown)
        .unwrap_or_else(|error| panic!("the exports of {file} resolve: {error}"))
        .expect("an inline schema is effective");
    let fragments = exports
        .iter()
        .map(|export| {
            let fragment = &effective.json_schema["properties"][format!("t_{export}")];
            assert!(!fragment.is_null(), "{file} exports `{export}`");
            (export.to_string(), fragment.clone())
        })
        .collect();
    (fragments, effective.json_schema["$defs"].clone())
}

/// Assert every local `$ref` reachable from `fragment`, through the
/// definitions it names, resolves to an entry of `defs`. Each definition is
/// visited once, so recursive families cost their size, not their unrolling.
fn assert_references_resolve(file: &str, export: &str, fragment: &Value, defs: &Value) {
    let mut pending = vec![fragment.clone()];
    let mut visited = std::collections::BTreeSet::new();
    while let Some(next) = pending.pop() {
        let mut references = Vec::new();
        collect_references(&next, &mut references);
        for reference in references {
            let key = reference
                .strip_prefix("#/$defs/")
                .unwrap_or_else(|| panic!("{file} `{export}` holds a non-local reference {reference}"));
            let body = defs
                .get(key)
                .unwrap_or_else(|| panic!("{file} `{export}` references a missing definition {reference}"));
            if visited.insert(key.to_string()) {
                pending.push(body.clone());
            }
        }
    }
}

/// `fragment` with every acyclic local `$ref` replaced by the definition it
/// names, so a test reads an export the same way whether the resolver stored a
/// type once or inlined it. A reference back into a definition being
/// replaced stays a reference.
pub(crate) fn dereferenced(fragment: &Value, defs: &Value, open: &mut Vec<String>) -> Value {
    match fragment {
        Value::Object(map) => {
            if let Some(key) = map.get("$ref").and_then(Value::as_str).and_then(|r| r.strip_prefix("#/$defs/"))
                && !open.iter().any(|name| name == key)
                && let Some(Value::Object(body)) = defs.get(key)
            {
                open.push(key.to_string());
                let mut merged = match dereferenced(&Value::Object(body.clone()), defs, open) {
                    Value::Object(merged) => merged,
                    _ => unreachable!("an object dereferences to an object"),
                };
                open.pop();
                for (name, value) in map.iter().filter(|(name, _)| name.as_str() != "$ref") {
                    merged.insert(name.clone(), dereferenced(value, defs, open));
                }
                return Value::Object(merged);
            }
            Value::Object(map.iter().map(|(name, value)| (name.clone(), dereferenced(value, defs, open))).collect())
        }
        Value::Array(items) => Value::Array(items.iter().map(|item| dereferenced(item, defs, open)).collect()),
        other => other.clone(),
    }
}

/// Every `$ref` in `fragment`, in document order.
pub(crate) fn collect_references(fragment: &Value, found: &mut Vec<String>) {
    match fragment {
        Value::Object(map) => {
            if let Some(Value::String(reference)) = map.get("$ref") {
                found.push(reference.clone());
            }
            map.values().for_each(|value| collect_references(value, found));
        }
        Value::Array(items) => items.iter().for_each(|item| collect_references(item, found)),
        _ => {}
    }
}

/// An optional property lowers to `anyOf: [null, …]`; this returns the
/// non-null part, so two references compare by their own shape.
fn strip_optional_null(fragment: &mut Value) {
    let Some(arms) = fragment.get("anyOf").and_then(Value::as_array).cloned() else {
        return;
    };
    let rest: Vec<Value> = arms.into_iter().filter(|arm| arm != &json!({ "type": "null" })).collect();
    *fragment = match rest.as_slice() {
        [single] => single.clone(),
        _ => json!({ "anyOf": rest }),
    };
}

/// [`strip_optional_null`], keeping the union's own annotations (its
/// `description`) on the arm left: a required declaration carries them
/// directly.
fn strip_optional_null_keeping_annotations(fragment: &mut Value) {
    let annotations: serde_json::Map<String, Value> = fragment
        .as_object()
        .map(|map| map.iter().filter(|(key, _)| *key != "anyOf").map(|(key, value)| (key.clone(), value.clone())).collect())
        .unwrap_or_default();
    strip_optional_null(fragment);
    if let Some(map) = fragment.as_object_mut() {
        for (key, value) in annotations {
            map.entry(key).or_insert(value);
        }
    }
}

/// The declaration of the top-level `property` in the lowered `root`, and
/// whether it came from an arm of a root union: the root's own
/// `properties`, or the first union arm (following a local `$ref`) that
/// declares it as more than `null`.
pub(crate) fn declared_fragment<'a>(root: &'a Value, property: &str) -> (&'a Value, bool) {
    if let Some(fragment) = root["properties"].get(property) {
        return (fragment, false);
    }
    let found = ["anyOf", "oneOf"]
        .iter()
        .filter_map(|keyword| root[*keyword].as_array())
        .flatten()
        .map(|arm| match arm["$ref"].as_str().and_then(|reference| reference.strip_prefix('#')) {
            Some(pointer) => root.pointer(pointer).unwrap_or(arm),
            None => arm,
        })
        .filter_map(|arm| arm["properties"].get(property))
        .find(|fragment| fragment["type"] != json!("null"));
    (found.unwrap_or(&Value::Null), true)
}

/// The arms of a lowered property: its `anyOf` arms without the null arm, or
/// the fragment itself.
fn arms_of(fragment: &Value) -> Vec<Value> {
    match fragment.get("anyOf").and_then(Value::as_array) {
        // An arm that is only another union is a stored union reached by
        // reference; its alternatives are this union's.
        Some(arms) => arms
            .iter()
            .filter(|arm| *arm != &json!({ "type": "null" }))
            .flat_map(|arm| match arm.as_object() {
                Some(map) if map.len() == 1 && map.contains_key("anyOf") => arms_of(arm),
                _ => vec![arm.clone()],
            })
            .collect(),
        None => vec![fragment.clone()],
    }
}

/// Every `description` annotation in `fragment`.
fn collect_descriptions(fragment: &Value, found: &mut Vec<String>) {
    match fragment {
        Value::Object(map) => {
            for (key, value) in map {
                match (key.as_str(), value) {
                    ("description", Value::String(text)) => found.push(text.clone()),
                    _ => collect_descriptions(value, found),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect_descriptions(item, found)),
        _ => {}
    }
}

/// `fragment` without its `description` annotations, so two declarations
/// compare by their value types alone.
fn without_descriptions(fragment: &Value) -> Value {
    match fragment {
        Value::Object(map) => Value::Object(
            map.iter()
                .filter(|(key, _)| key.as_str() != "description")
                .map(|(key, value)| (key.clone(), without_descriptions(value)))
                .collect(),
        ),
        Value::Array(items) => Value::Array(items.iter().map(without_descriptions).collect()),
        other => other.clone(),
    }
}

/// The one non-null arm of an optional property.
fn present(fragment: &Value) -> Value {
    let arms = arms_of(fragment);
    assert_eq!(arms.len(), 1, "a single-type property: {fragment}");
    arms[0].clone()
}

fn property_names(object: &Value) -> BTreeSet<String> {
    object["properties"]
        .as_object()
        .map(|properties| properties.keys().cloned().collect())
        .unwrap_or_default()
}

/// The keys beside a single action that `uncounted-keys` leaves out of a
/// category's one-verb count.
const SIBLINGS: &[&str] = &["when", "no_error"];

/// A category's verbs: its keys without the sibling keys.
fn verb_names(object: &Value) -> BTreeSet<String> {
    property_names(object).into_iter().filter(|key| !SIBLINGS.contains(&key.as_str())).collect()
}

fn is_closed_object(fragment: &Value) -> bool {
    fragment["type"] == "object" && fragment["additionalProperties"] == json!(false)
}

/// The hand-typed verbs the parser knows: every verb of
/// `all_lifecycle_verbs()` that is neither a Darkmatter side effect nor an
/// expression function, plus `set`, which the parser handles itself.
fn parser_hand_verbs() -> BTreeSet<String> {
    let generated = generated_verbs();
    let mut verbs: BTreeSet<String> = all_lifecycle_verbs()
        .into_iter()
        .filter(|verb| !generated.contains(*verb))
        .map(str::to_string)
        .collect();
    verbs.insert("set".to_string());
    verbs
}

/// Darkmatter's side-effect and expression-function names, without `set`,
/// which is typed once as the hand verb.
pub(crate) fn generated_verbs() -> BTreeSet<String> {
    let name_of = |signature: &str| signature.split('(').next().expect("a name").trim().to_string();
    effect_descriptors()
        .iter()
        .map(|descriptor| name_of(descriptor.signature))
        .chain(expression_function_descriptors().iter().filter(|descriptor| descriptor.accepts_value_arguments()).map(|descriptor| name_of(&descriptor.signature)))
        .filter(|name| name != "set")
        .collect()
}

/// The verbs the parser accepts as a bare list item (`- stop`), found by
/// parsing each known verb that way. `initialize` is the one event that also
/// places `skip`.
fn parser_bare_verbs() -> BTreeSet<String> {
    all_lifecycle_verbs()
        .into_iter()
        .filter(|verb| {
            parse_lifecycle_config(&json!({ "initialize": [verb] }), Path::new("bare.md")).is_ok()
        })
        .map(str::to_string)
        .collect()
}

const ACTION_EXPORTS: &[&str] = &["communicate", "flow", "shell", "expression", "bundle", "initialize-bundle"];
const CATEGORIES: &[&str] = &["communicate", "flow", "shell", "expression"];

macro_rules! shipped_bundle {
    () => {
        [
            ("action.yaml", include_str!("../../../registration/action.yaml").to_string()),
            ("lifecycle-events.yaml", include_str!("../../../registration/lifecycle-events.yaml").to_string()),
            ("linking.yaml", include_str!("../../../registration/linking.yaml").to_string()),
            ("document.yaml", include_str!("../../../registration/document.yaml").to_string()),
            ("composition.yaml", include_str!("../../../registration/composition.yaml").to_string()),
            ("group-catalog-document.yaml", include_str!("../../../registration/group-catalog-document.yaml").to_string()),
            ("group-document.yaml", include_str!("../../../registration/group-document.yaml").to_string()),
            ("task-document.yaml", include_str!("../../../registration/task-document.yaml").to_string()),
            ("inline-composition.yaml", include_str!("../../../registration/inline-composition.yaml").to_string()),
            ("sequence.yaml", include_str!("../../../registration/sequence.yaml").to_string()),
            ("markdown-sequence-state.yaml", include_str!("../../../registration/markdown-sequence-state.yaml").to_string()),
            ("sequence-document.yaml", include_str!("../../../registration/sequence-document.yaml").to_string()),
            ("shared.yaml", include_str!("../../../registration/shared.yaml").to_string()),
            ("content-policy.yaml", include_str!("../../../registration/content-policy.yaml").to_string()),
            ("claudine-config.yaml", include_str!("../../../registration/claudine-config.yaml").to_string()),
            ("formal-sequence-file.yaml", include_str!("../../../registration/formal-sequence-file.yaml").to_string()),
            ("group.yaml", include_str!("../../../registration/group.yaml").to_string()),
            ("loop.yaml", include_str!("../../../registration/loop.yaml").to_string()),
            ("current.yaml", include_str!("../../../registration/current.yaml").to_string()),
            ("seq.yaml", include_str!("../../../registration/seq.yaml").to_string()),
        ]
    };
}
pub(crate) use shipped_bundle;

// ── AC2: inventories ───────────────────────────────────────────────────────

#[test]
fn hand_verbs_equal_the_parser_inventory() {
    let bundle = [("action.yaml", include_str!("../../../registration/action.yaml").to_string())];
    let repo = SchemaRepo::new(&bundle);
    let types = resolved_exports(&repo, "action.yaml", CATEGORIES);
    let generated = generated_verbs();
    let hand: BTreeSet<String> = CATEGORIES
        .iter()
        .flat_map(|category| verb_names(&types[*category]))
        .filter(|verb| !generated.contains(verb))
        .collect();
    let parser = parser_hand_verbs();

    let unparsed: BTreeSet<&String> = hand.difference(&parser).collect();
    assert!(unparsed.is_empty(), "action types the parser does not accept: {unparsed:?}");
    let missing: BTreeSet<&String> = parser.difference(&hand).collect();
    assert!(missing.is_empty(), "parser verbs missing from the action types: {missing:?}");

    // Every verb sits in exactly one category.
    let mut seen = BTreeMap::new();
    for category in CATEGORIES {
        for verb in verb_names(&types[*category]) {
            if let Some(previous) = seen.insert(verb.clone(), *category) {
                panic!("`{verb}` is in both `{previous}` and `{category}`");
            }
        }
    }

    // `defer` is the one verb the parser accepts and the runtime refuses, and
    // its description says so where an author sees it; `break` and `prep`
    // run, and their descriptions say what happens when they cannot.
    let descriptions_of = |verb: &str| {
        let mut descriptions = Vec::new();
        collect_descriptions(&types["flow"]["properties"][verb], &mut descriptions);
        descriptions
    };
    let defer = descriptions_of("defer");
    assert!(defer.iter().any(|description| description.contains("planned")), "`defer` is described as planned: {defer:?}");
    for (verb, says) in [("break", "a break outside every loop fails its event"), ("prep", "a target that fails fails this event")] {
        let descriptions = descriptions_of(verb);
        assert!(
            descriptions.iter().any(|description| description.contains(says))
                && !descriptions.iter().any(|description| description.contains("planned") || description.contains("running it fails")),
            "`{verb}` is described as running: {descriptions:?}"
        );
    }
}

#[test]
fn generated_verb_keys_equal_the_darkmatter_catalogs() {
    let bundle = [
        ("action.yaml", include_str!("../../../registration/action.yaml").to_string()),
        ("lifecycle-events.yaml", include_str!("../../../registration/lifecycle-events.yaml").to_string()),
    ];
    let repo = SchemaRepo::new(&bundle);
    let types = resolved_exports(&repo, "action.yaml", ACTION_EXPORTS);
    let catalogs = generated_verbs();
    assert!(catalogs.len() >= 120, "the catalogs shrank to {}", catalogs.len());
    let hand = parser_hand_verbs();
    for (export, expected_generated) in [("expression", &catalogs), ("bundle", &catalogs), ("initialize-bundle", &catalogs)] {
        let generated: BTreeSet<String> = property_names(&types[export])
            .into_iter()
            .filter(|verb| !hand.contains(verb) && verb != "when" && verb != "no_error")
            .collect();
        assert_eq!(&generated, expected_generated, "`{export}` lists every catalog verb once");
        for verb in &generated {
            let value = without_descriptions(&types[export]["properties"][verb.as_str()]);
            assert_ne!(value, json!({}), "`{export}.{verb}` is typed");
        }
    }

    // Each generated key names the projected per-verb types by reference: a
    // category takes the short and (when the verb has one) the long form, a
    // bundle and the loop's loose bundle the short form only, and the loop's
    // single-action arm the category's forms.
    let projection = LifecycleSchemaProjection::shipped().expect("the shipped catalogs project");
    let projected: BTreeSet<String> = projection.verbs.iter().map(|(_, verb)| verb.name.clone()).collect();
    assert_eq!(projected, catalogs, "the projection covers the catalog verbs");
    let authored = |file: &str| -> biscuit_file::serde_yaml_ng::Value {
        let text = match file {
            "action.yaml" => include_str!("../../../registration/action.yaml"),
            _ => include_str!("../../../registration/lifecycle-events.yaml"),
        };
        biscuit_file::serde_yaml_ng::from_str(text).expect("the file parses")
    };
    let action = authored("action.yaml");
    let lifecycle = authored("lifecycle-events.yaml");
    let reference = |name: String| biscuit_file::serde_yaml_ng::Value::String(format!("{name}@darkmatter:lifecycle"));
    for (_, verb) in &projection.verbs {
        let short = reference(verb.short_type_name());
        let category = match verb.long_type_name() {
            Some(long) => biscuit_file::serde_yaml_ng::Value::Sequence(vec![short.clone(), reference(long)]),
            None => short.clone(),
        };
        assert_eq!(action["types"]["expression"][verb.name.as_str()], category, "`expression.{}`", verb.name);
        for bundle in ["bundle", "initialize-bundle", "cancelled-bundle"] {
            assert_eq!(action["types"][bundle][verb.name.as_str()], short, "`{bundle}.{}`", verb.name);
        }
        if verb.name != "max" {
            assert_eq!(lifecycle["types"]["loop-bundle"][verb.name.as_str()], short, "`loop-bundle.{}`", verb.name);
            assert_eq!(lifecycle["types"]["loop-single"][verb.name.as_str()], category, "`loop-single.{}`", verb.name);
        }
    }

    // The loop declares `max` once, as its iteration control, and every
    // other catalog verb as a loose key, in both arms.
    let lifecycle = resolved_exports(&repo, "lifecycle-events.yaml", &["loop-bundle", "loop-single"]);
    let loop_keys = property_names(&lifecycle["loop-bundle"]);
    let single_keys = property_names(&lifecycle["loop-single"]);
    for verb in &catalogs {
        assert!(loop_keys.contains(verb) && single_keys.contains(verb), "both loop arms list `{verb}`");
    }
    assert_eq!(single_keys, &loop_keys - &BTreeSet::from(["gate".to_string()]), "the arms differ only by `gate`");
    for arm in ["loop-bundle", "loop-single"] {
        let max_arms = arms_of(&lifecycle[arm]["properties"]["max"]);
        assert_eq!(max_arms.len(), 2, "`{arm}.max` is a count or a template: {max_arms:?}");
        assert!(max_arms.iter().any(|arm| arm["type"] == "integer"), "`{arm}.max` is the iteration count");
        assert!(
            max_arms.iter().any(|arm| arm["type"] == "string" && arm["pattern"].is_string()),
            "`{arm}.max` may be a whole-value interpolation"
        );
        assert!(!property_names(&lifecycle[arm]).contains("fail_fast"), "a loop has no `fail_fast`");
    }
    assert!(!single_keys.contains("gate"), "a `gate` never sits beside a loose verb");
}

#[test]
fn bare_verb_enum_equals_what_the_parser_accepts_as_a_bare_item() {
    let bundle = [
        ("action.yaml", include_str!("../../../registration/action.yaml").to_string()),
        ("lifecycle-events.yaml", include_str!("../../../registration/lifecycle-events.yaml").to_string()),
    ];
    let repo = SchemaRepo::new(&bundle);
    let types = resolved_exports(&repo, "lifecycle-events.yaml", &["bare-verb"]);
    let declared: BTreeSet<String> = types["bare-verb"]["enum"]
        .as_array()
        .expect("bare-verb is an enum")
        .iter()
        .map(|member| member.as_str().expect("string member").to_string())
        .collect();
    let parser = parser_bare_verbs();
    assert!(
        ["stop", "skip", "error", "retry"].iter().all(|verb| parser.contains(*verb)),
        "the derivation found the zero-argument directives: {parser:?}"
    );
    assert_eq!(declared, parser);
}

// ── AC4: bundles copy short forms; closure ─────────────────────────────────

#[test]
fn bundle_keys_are_the_union_of_their_categories_plus_when_and_no_error() {
    let bundle = [("action.yaml", include_str!("../../../registration/action.yaml").to_string())];
    let repo = SchemaRepo::new(&bundle);
    let types = resolved_exports(&repo, "action.yaml", ACTION_EXPORTS);
    for (export, categories) in [
        ("bundle", &["communicate", "flow", "shell", "expression"][..]),
        ("initialize-bundle", &["communicate", "flow", "expression"][..]),
    ] {
        let mut expected: BTreeSet<String> =
            categories.iter().flat_map(|category| property_names(&types[*category])).collect();
        expected.insert("when".to_string());
        expected.insert("no_error".to_string());
        assert_eq!(property_names(&types[export]), expected, "`{export}`'s keys");
        assert_eq!(present(&types[export]["properties"]["when"])["format"], "darkmatter-expression");
        assert_eq!(present(&types[export]["properties"]["no_error"])["type"], "boolean");
    }
    // A category is a single-action dictionary: one verb, with `when` and
    // `no_error` beside it and left out of the one-key count.
    for category in CATEGORIES {
        let object = &types[*category];
        assert!(SIBLINGS.iter().all(|key| property_names(object).contains(*key)), "`{category}` takes `when` and `no_error`");
        assert_eq!(present(&object["properties"]["when"])["format"], "darkmatter-expression");
        assert_eq!(present(&object["properties"]["no_error"])["type"], "boolean");
        assert!(object.get("maxProperties").is_none(), "`{category}` counts its verb apart from its siblings: {object}");
        assert_eq!(object["allOf"].as_array().map(Vec::len), Some(4), "`{category}` bounds each sibling combination");
    }
    assert!(
        !property_names(&types["initialize-bundle"]).contains("shell"),
        "the initialize bundle has no shell verb"
    );
}

#[test]
fn bundle_values_are_the_category_short_forms() {
    let bundle = [("action.yaml", include_str!("../../../registration/action.yaml").to_string())];
    let repo = SchemaRepo::new(&bundle);
    let types = resolved_exports(&repo, "action.yaml", ACTION_EXPORTS);
    let generated = generated_verbs();
    let mut long_forms = 0;
    for category in CATEGORIES {
        for verb in verb_names(&types[*category]) {
            let declared = &types[*category]["properties"][verb.as_str()];
            let arms: Vec<Value> = arms_of(declared).iter().map(without_descriptions).collect();
            // A long form is a closed-object arm. A hand verb has at most one
            // and `set` none; a generated verb has one per overload and
            // optional-parameter subset, whose shapes
            // `generated_verb_keys_equal_the_darkmatter_catalogs` pins.
            let (long, short): (Vec<Value>, Vec<Value>) = arms.into_iter().partition(is_closed_object);
            if generated.contains(&verb) {
                for export in ["bundle", "initialize-bundle"] {
                    let copied: Vec<Value> =
                        arms_of(&types[export]["properties"][verb.as_str()]).iter().map(without_descriptions).collect();
                    assert_eq!(copied, short, "`{export}.{verb}` is `{category}.{verb}`'s short form");
                }
                continue;
            }
            assert!(long.len() <= 1, "`{verb}` has at most one long form: {declared}");
            if let Some(long) = long.first() {
                long_forms += 1;
                assert_eq!(
                    present(&long["properties"]["no_error"])["type"],
                    "boolean",
                    "`{verb}`'s long form carries `no_error: boolean`: {long}"
                );
            }
            for export in ["bundle", "initialize-bundle"] {
                if export == "initialize-bundle" && *category == "shell" {
                    continue;
                }
                let copied: Vec<Value> =
                    arms_of(&types[export]["properties"][verb.as_str()]).iter().map(without_descriptions).collect();
                assert_eq!(copied, short, "`{export}.{verb}` is `{category}.{verb}`'s short form");
            }
        }
    }
    assert_eq!(long_forms, 21, "every hand verb but `set` has a long form");
    assert!(
        arms_of(&types["expression"]["properties"]["set"]).iter().all(|arm| !is_closed_object(arm)),
        "`set` has no long form"
    );
}

#[test]
fn action_objects_are_closed_and_data_maps_stay_open() {
    let bundle = [
        ("action.yaml", include_str!("../../../registration/action.yaml").to_string()),
        ("linking.yaml", include_str!("../../../registration/linking.yaml").to_string()),
    ];
    let repo = SchemaRepo::new(&bundle);
    let types = resolved_exports(&repo, "action.yaml", ACTION_EXPORTS);
    // A generated verb's object-typed parameter (`merge_frontmatter`'s `obj`,
    // `append_line`'s structured `text`) is data, typed by its catalog.
    let generated = generated_verbs();
    for export in ACTION_EXPORTS {
        let fragment = &types[*export];
        assert!(is_closed_object(fragment), "`{export}` is a closed object: {fragment}");
        assert!(fragment.get("patternProperties").is_none(), "`{export}` has no pattern keys");
        for (verb, declared) in fragment["properties"].as_object().expect("properties") {
            for arm in arms_of(declared) {
                if arm["type"] != "object" {
                    continue;
                }
                if verb == "set" {
                    assert!(arm.get("additionalProperties").is_none() && arm.get("properties").is_none(), "`{export}.set` is an open mapping: {arm}");
                    continue;
                }
                assert!(is_closed_object(&arm), "`{export}.{verb}`'s long form is closed: {arm}");
                for (parameter, value) in arm["properties"].as_object().expect("parameters") {
                    for parameter_arm in arms_of(value) {
                        if parameter_arm["type"] == "object" && !generated.contains(verb) {
                            assert_eq!(parameter, "with", "`{export}.{verb}.{parameter}` is a scalar parameter");
                            assert!(parameter_arm.get("additionalProperties").is_none(), "`with` stays open");
                        }
                    }
                }
            }
        }
    }
    let linking = resolved_exports(&repo, "linking.yaml", &["metadata"]);
    assert_eq!(linking["metadata"]["type"], "object");
    assert!(linking["metadata"].get("additionalProperties").is_none(), "linking metadata stays open");

    // No catch-all or pattern key is authored anywhere in the action types.
    let text = include_str!("../../../registration/action.yaml");
    for key in ["<string>", "<pattern::", "<starting::", "<ending::"] {
        assert!(!text.contains(key), "action.yaml declares no `{key}` key");
    }
}

#[test]
fn required_long_form_fields_survive_every_reference() {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let claudine = include_str!("../../../registration/composition.yaml");
    let inline = include_str!("../../../registration/inline-composition.yaml");
    for (event, item, missing) in [
        ("start", "{ shell: { on_error: oops } }", "command"),
        ("start", "{ proxy: { with: { a: 1 } } }", "target"),
        ("failure", "{ resume: { max_attempts: 2 } }", "message"),
        ("success", "{ say: { no_error: true } }", "text"),
        ("initialize", "{ info: {} }", "text"),
    ] {
        let path = repo.write_document("required.md", &format!("---\n{CLAUDINE_SELECTOR}\n{event}:\n    - {item}\n---\n"));
        let judged = discovered.judge(&path, claudine, inline).expect("judged");
        assert!(!judged.report.valid, "`{event}: [{item}]` lacks `{missing}`");
        assert!(
            judged.report.problems.iter().all(|problem| problem.path.starts_with(&format!("/{event}/0"))),
            "{:?}",
            problems(&judged.report)
        );
    }
}

// ── AC1 / AC3: loading and typed levels ────────────────────────────────────

#[test]
fn every_file_loads_and_every_export_resolves() {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let lifecycle_exports = [
        "bare-verb", "stack", "item", "conditional", "initialize-stack", "initialize-item", "initialize-conditional",
        "cancelled-stack", "cancelled-item", "cancelled-conditional", "loop-action", "loop-action-entry", "loop",
    ];
    let linking_exports = [
        "name", "allowed-tools", "tools", "skills", "license", "compatibility", "metadata",
        "user-invocable", "disable-model-invocation", "argument-hint", "max_turns",
    ];
    for (file, exports) in [
        ("action.yaml", &["interpolation", "count", "communicate", "flow", "shell", "expression", "bundle", "initialize-bundle"][..]),
        ("lifecycle-events.yaml", &lifecycle_exports[..]),
        ("linking.yaml", &linking_exports[..]),
        ("document.yaml", &["prompt", "sections", "hash", "last_updated"][..]),
        ("shared.yaml", &["common-attributes"][..]),
        ("sequence.yaml", &["steps", "step", "task", "group"][..]),
    ] {
        let (fragments, defs) = export_fragments(&repo, file, exports);
        assert_eq!(fragments.len(), exports.len(), "{file}");
        for (export, fragment) in &fragments {
            assert_references_resolve(file, export, fragment, &defs);
        }
    }

    // The six triggers load, and each payload resolves: an inline
    // composition gets every common attribute, and a sequence document gets
    // composition.yaml's and sequence-document.yaml's properties.
    let discovered = repo.discover().expect("the shipped bundle loads");
    assert_eq!(discovered.profile.triggers().len(), 6);
    assert!(discovered.schemas.trigger_registry().expect("registry").triggers.is_empty(), "no schema-root trigger");
    let path = repo.write_document("both.md", "---\nprompt: hi\n---\n");
    let judged = discovered
        .judge(
            &path,
            include_str!("../../../registration/composition.yaml"),
            include_str!("../../../registration/inline-composition.yaml"),
        )
        .expect("both payloads resolve");
    assert!(!judged.claudine && judged.inline);
    for property in ["initialize", "start", "loop", "agent", "hash", "last_updated", "max_turns", "verbosity", "sections", "content_policy"] {
        assert!(judged.properties.contains(property), "the effective schema declares `{property}`");
    }
    assert!(judged.report.valid, "{:?}", problems(&judged.report));

    let path = repo.write_document("sequence.md", "---
sequence: [plan]
prompt: hi
---
");
    let judged = discovered
        .judge(
            &path,
            include_str!("../../../registration/composition.yaml"),
            include_str!("../../../registration/inline-composition.yaml"),
        )
        .expect("both payloads resolve");
    assert!(judged.claudine && !judged.inline);
    for property in ["initialize", "agent", "prompt", "sequence", "template", "$state"] {
        assert!(judged.properties.contains(property), "the effective schema declares `{property}`");
    }
    assert!(judged.report.valid, "{:?}", problems(&judged.report));
}

/// A stack whose innermost conditional is `depth` levels deep and holds
/// `leaf` as its only `then` action.
fn nested(depth: usize, leaf: &str) -> String {
    let mut body = format!("[{leaf}]");
    for level in (1..=depth).rev() {
        body = format!("[{{ when: \"ctx.level == {level}\", then: {body}, else: [{{ warn: \"no\" }}] }}]");
    }
    body
}

/// A stack whose innermost conditional is `depth` levels deep and holds
/// `leaf` as its only `else` action: an unselected branch when the guards
/// are false.
fn nested_else(depth: usize, leaf: &str) -> String {
    let mut body = format!("[{leaf}]");
    for level in (1..=depth).rev() {
        let (then, otherwise) = if level == depth {
            ("[{ warn: \"no\" }]".to_string(), body)
        } else {
            (body, "[{ warn: \"no\" }]".to_string())
        };
        body = format!("[{{ when: \"ctx.level == {level}\", then: {then}, else: {otherwise} }}]");
    }
    body
}

/// Judges stacks placed by `holder` (an event, or the loop's gate) at depths
/// 1, 3, 5, 6, and 8: the recursive family types every level, so a good leaf
/// is valid and a bad leaf or a malformed long form is rejected at every
/// depth, in `then` and in `else`. The schema encodes no depth limit, so depths past the parser's
/// five levels are judged by type alone.
fn assert_typed_at_every_depth(bundle: &[BundleFile], claudine: &str, inline: &str, holder: &str, leaf_bad: &str) {
    let repo = SchemaRepo::new(bundle);
    let discovered = repo.discover().expect("the shipped bundle loads");
    let close = if holder.starts_with("loop") { " }" } else { "" };
    let judge = |name: &str, stack: String| {
        let path = repo.write_document(&format!("{name}.md"), &format!("---\n{CLAUDINE_SELECTOR}\n{holder}{stack}{close}\n---\n"));
        discovered.judge(&path, claudine, inline).expect("judged").report
    };
    for depth in [1, 3, 5, 6, 8] {
        for (branch, build) in [("then", nested as fn(usize, &str) -> String), ("else", nested_else)] {
            let valid = judge("ok", build(depth, "{ info: hi }"));
            assert!(valid.valid, "{holder}depth {depth} {branch}: {:?}", problems(&valid));
            let invalid = judge("bad", build(depth, leaf_bad));
            assert!(!invalid.valid, "{holder}depth {depth} {branch}: a bad leaf is rejected");
            let long = judge("long", build(depth, "{ warn: { txet: careful } }"));
            assert!(!long.valid, "{holder}depth {depth} {branch}: a malformed long form is rejected");
        }
    }
    for depth in [1, 4] {
        let mixed = judge("mixed", nested(depth, "{ when: \"ctx.x\", then: [stop], info: hi }"));
        assert!(!mixed.valid, "{holder}a conditional beside a sibling verb is rejected below level {depth}");
        let orphan = judge("orphan", nested(depth, "{ when: \"ctx.x\", else: [stop] }"));
        assert!(!orphan.valid, "{holder}an `else` without `then` is rejected below level {depth}");
        let sibling_no_error = judge("no-error", nested(depth, "{ when: \"ctx.x\", then: [stop], no_error: true }"));
        assert!(!sibling_no_error.valid, "{holder}a conditional's sibling `no_error` is rejected below level {depth}");
        let bundle = judge("bundle", nested(depth, "{ when: \"ctx.x\", info: hi, warn: careful }"));
        assert!(bundle.valid, "{holder}a guarded bundle below level {depth}: {:?}", problems(&bundle));
        let bare = judge("bare", nested(depth, "stop"));
        assert!(bare.valid, "{holder}a bare verb below level {depth}: {:?}", problems(&bare));
    }
}

#[test]
fn event_stacks_are_typed_at_every_depth() {
    assert_typed_at_every_depth(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        "start: ",
        "{ inf0: hi }",
    );
}

#[test]
fn initialize_stacks_exclude_shell_at_every_depth() {
    assert_typed_at_every_depth(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        "initialize: ",
        "{ shell: ls }",
    );
}

#[test]
fn loop_gate_is_typed_at_every_depth() {
    assert_typed_at_every_depth(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        "loop: { while: \"x < 3\", gate: ",
        "{ inf0: hi }",
    );
}

// ── AC5: the fixture corpus ────────────────────────────────────────────────

/// The schema verdict a fixture must get.
enum Verdict {
    Valid,
    /// Every listed `(instance path, text in the message)` is reported, and
    /// every problem lies under the first listed path's event.
    Invalid(&'static [(&'static str, &'static str)]),
}

/// What Claudine's lifecycle parser must decide for a fixture's stacks.
enum Parser {
    Accepts,
    /// Rejects, with this text in the error.
    Rejects(&'static str),
    /// The row's subject is not a lifecycle stack.
    NotJudged,
}

use Parser::{Accepts, NotJudged, Rejects};
use Verdict::{Invalid, Valid};

/// `(composition.yaml matches, inline-composition.yaml matches)`.
const CLAUDINE: (bool, bool) = (true, false);
/// Inline composition alone: a document with a non-null `prompt` and no
/// sequence, which composition.yaml leaves to inline-composition.yaml.
const INLINE: (bool, bool) = (false, true);
const NEITHER: (bool, bool) = (false, false);

/// One AC5 row: the fixture's name and text, the triggers it must select,
/// and its schema and parser verdicts.
type Case = (&'static str, &'static str, (bool, bool), Verdict, Parser);

/// The AC5 rows, split by subject so each test stays small; together they
/// name every file in `tests/fixtures/claudine-schemas/`.
pub(crate) const AC5_GROUPS: &[&[&str]] = &[
    &[
        "depth1",
        "depth3",
        "depth5",
        "depth6",
        "depth6-wrong-verb",
        "depth5-guarded-bundle",
        "depth4-completion",
        "root-dictionary",
        "bundle-in-then",
        "loop-gate",
        "long-forms",
        "bare-stop",
    ],
    &[
        "shell-in-initialize-list",
        "shell-in-initialize-then",
        "shell-in-initialize-root-dictionary",
        "shell-in-initialize-depth3-then",
        "shell-expansion-in-initialize-set",
        "shell-in-start",
        "message-shell-bundle-with-when",
    ],
    &[
        "when-with-then-and-sibling",
        "misspelled-parameter",
        "misspelled-verb",
        "misspelled-verb-in-then",
        "long-form-in-bundle",
        "long-form-in-root-dictionary",
    ],
    &["start-number", "agent-empty-list", "loop-number"],
    &[
        "generated-verb-typed-value",
        "generated-verb-wrong-type",
        "generated-verb-convertible-text",
        "generated-verb-deferred",
        "generated-verb-deferred-beside-unknown-parameter",
        "generated-verb-deferred-beside-extra-argument",
        "generated-verb-deferred-beside-bad-sibling",
        "generated-verb-malformed-template",
        "generated-verb-malformed-string-template",
        "handwritten-action-malformed-template",
        "optional-nonnullable-null",
        "ensure-file-overloads",
        "variadic-and-or",
        "generated-verb-numeric-recovery",
        "generated-verb-excluded-source",
    ],
    &[
        "single-action-root-dictionary",
        "single-action-branch-dictionaries",
        "single-action-loop-loose",
        "long-forms-in-loop-bundle",
        "conditional-root-dictionary",
    ],
    &[
        "empty-frontmatter",
        "unrelated-ticket",
        "null-identifiers",
        "controls-beside-ticket",
        "prompt-with-malformed-sequence",
        "linked-prompt",
    ],
];

/// Judges every row through trigger discovery, the effective schema, and
/// validation, then through Claudine's lifecycle parser. Selection is
/// asserted on its own, before the verdict.
fn assert_ac5(group: usize, bundle: &[BundleFile], claudine: &str, inline: &str, cases: &[Case]) {
    assert_eq!(
        cases.iter().map(|case| case.0).collect::<Vec<_>>(),
        AC5_GROUPS[group],
        "the rows are the group's fixtures"
    );
    let repo = SchemaRepo::new(bundle);
    let discovered = repo.discover().expect("the shipped bundle loads");
    for (name, text, (claudine_selected, inline_selected), verdict, parser) in cases {
        let path = repo.write_document(&format!("{name}.md"), text);
        let judged = discovered.judge(&path, claudine, inline).expect("judged");

        assert_eq!(
            (judged.claudine, judged.inline),
            (*claudine_selected, *inline_selected),
            "{name}: trigger selection"
        );
        assert_eq!(
            judged.properties.contains("initialize"),
            *claudine_selected || *inline_selected,
            "{name}: Claudine's payload is effective exactly when one of its triggers matches"
        );

        let found = problems(&judged.report);
        match verdict {
            Valid => assert!(judged.report.valid, "{name}: {found:?}"),
            Invalid(expected) => {
                assert!(!judged.report.valid, "{name} is invalid");
                for (pointer, needle) in *expected {
                    assert!(
                        found.iter().any(|(path, message)| path == pointer && message.contains(needle)),
                        "{name}: expected a problem at `{pointer}` naming `{needle}`, got {found:?}"
                    );
                }
                let event = expected[0].0.split('/').nth(1).expect("an event");
                assert!(
                    found.iter().all(|(path, _)| path.split('/').nth(1) == Some(event)),
                    "{name}: every problem is under `/{event}`: {found:?}"
                );
            }
        }

        let markdown = Markdown::try_from(path.as_path()).expect("document loads");
        let parsed = parse_lifecycle_config(&frontmatter_json(&markdown), &path);
        match parser {
            Accepts => assert!(parsed.is_ok(), "{name}: the parser accepts it: {parsed:?}"),
            Rejects(needle) => {
                let error = parsed.expect_err(&format!("{name}: the parser rejects it"));
                let rendered = format!("{error} {error:?}");
                assert!(rendered.contains(needle), "{name}: `{needle}` in {rendered}");
            }
            NotJudged => {}
        }
    }
}

#[test]
fn ac5_groups_name_every_fixture_once() {
    let fixtures: BTreeSet<String> =
        std::fs::read_dir(biscuit_test_harness::manifest_dir!().join("tests/fixtures/claudine-schemas"))
            .expect("fixture directory")
            .map(|entry| entry.expect("entry").path().file_stem().expect("stem").to_string_lossy().into_owned())
            .collect();
    let named: Vec<String> = AC5_GROUPS.iter().flat_map(|group| group.iter().map(|name| name.to_string())).collect();
    assert_eq!(named.len(), fixtures.len(), "no fixture is named twice");
    assert_eq!(named.into_iter().collect::<BTreeSet<_>>(), fixtures);
}

/// Depth 1, 3, and 5 are valid and depth 6 is the parser's to refuse (the
/// schema encodes no depth limit but types a misspelled verb at any depth); root
/// dictionaries, bundles as bodies, the loop gate, long forms, and a bare
/// `- stop` are valid.
#[test]
fn ac5_depths_and_stack_shapes() {
    assert_ac5(
        0,
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        &[
            ("depth1", include_str!("../fixtures/claudine-schemas/depth1.md"), CLAUDINE, Valid, Accepts),
            ("depth3", include_str!("../fixtures/claudine-schemas/depth3.md"), CLAUDINE, Valid, Accepts),
            ("depth5", include_str!("../fixtures/claudine-schemas/depth5.md"), CLAUDINE, Valid, Accepts),
            (
                "depth6",
                include_str!("../fixtures/claudine-schemas/depth6.md"),
                CLAUDINE,
                Valid,
                Rejects("conditionals nest at most 5 levels"),
            ),
            (
                // The schema reports the misspelled verb; the parser reports
                // the sixth level or the verb, whichever it meets first, and
                // both lie on this path.
                "depth6-wrong-verb",
                include_str!("../fixtures/claudine-schemas/depth6-wrong-verb.md"),
                CLAUDINE,
                Invalid(&[("/success/0/then/0/then/0/then/0/then/0/then/0/then/0", "sya")]),
                Rejects("success[0].then[0].then[0].then[0].then[0]"),
            ),
            (
                // A guarded bundle inside a level-5 conditional is level 6.
                "depth5-guarded-bundle",
                include_str!("../fixtures/claudine-schemas/depth5-guarded-bundle.md"),
                CLAUDINE,
                Valid,
                Rejects("conditionals nest at most 5 levels"),
            ),
            (
                // Four conditionals in `initialize`, `start`, `cancelled`, and
                // the loop gate, with generated long forms in the leaves: the
                // DMLS completion/hover document.
                "depth4-completion",
                include_str!("../fixtures/claudine-schemas/depth4-completion.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
            ("root-dictionary", include_str!("../fixtures/claudine-schemas/root-dictionary.md"), CLAUDINE, Valid, Accepts),
            ("bundle-in-then", include_str!("../fixtures/claudine-schemas/bundle-in-then.md"), CLAUDINE, Valid, Accepts),
            ("loop-gate", include_str!("../fixtures/claudine-schemas/loop-gate.md"), CLAUDINE, Valid, Accepts),
            ("long-forms", include_str!("../fixtures/claudine-schemas/long-forms.md"), CLAUDINE, Valid, Accepts),
            ("bare-stop", include_str!("../fixtures/claudine-schemas/bare-stop.md"), CLAUDINE, Valid, Accepts),
        ],
    );
}

/// `depth6-wrong-verb`'s problem carries the source position of the
/// misspelled verb's item, which the CLI and DMLS report.
#[test]
fn depth6_wrong_verb_is_positioned_at_the_verb() {
    let text = include_str!("../fixtures/claudine-schemas/depth6-wrong-verb.md");
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let path = repo.write_document("depth6-wrong-verb.md", text);
    let markdown = Markdown::try_from(path.as_path()).expect("document loads").with_source(ComposeSource::File(path.clone()));
    let effective = discovered.schemas.effective_for(&markdown).expect("resolves").expect("a trigger applies");
    let yaml = text.split("---\n").nth(1).expect("the frontmatter");
    let report = effective.validate_with_positions(&frontmatter_json(&markdown), &build_position_map(yaml));
    let line = u32::try_from(yaml.lines().position(|line| line.contains("sya:")).expect("the verb's line") + 1)
        .expect("a small line");
    let problem = report
        .problems
        .iter()
        .find(|problem| problem.path == "/success/0/then/0/then/0/then/0/then/0/then/0/then/0")
        .unwrap_or_else(|| panic!("a problem at the sixth-level item: {:?}", problems(&report)));
    assert_eq!(problem.line, Some(line), "{problem:?}");
    assert!(problem.column.is_some(), "{problem:?}");
}

/// `shell` in `initialize` is a schema error at every depth and the parser's
/// alone to refuse inside `set`; it is valid in `start`.
#[test]
fn ac5_shell_placement() {
    assert_ac5(
        1,
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        &[
            (
                "shell-in-initialize-list",
                include_str!("../fixtures/claudine-schemas/shell-in-initialize-list.md"),
                CLAUDINE,
                Invalid(&[("/initialize/1", "'shell' was unexpected")]),
                Rejects("shell"),
            ),
            (
                "shell-in-initialize-then",
                include_str!("../fixtures/claudine-schemas/shell-in-initialize-then.md"),
                CLAUDINE,
                Invalid(&[("/initialize/0/then/0", "'shell' was unexpected")]),
                Rejects("shell"),
            ),
            (
                "shell-in-initialize-root-dictionary",
                include_str!("../fixtures/claudine-schemas/shell-in-initialize-root-dictionary.md"),
                CLAUDINE,
                Invalid(&[("/initialize", "'shell' was unexpected")]),
                Rejects("shell"),
            ),
            (
                "shell-in-initialize-depth3-then",
                include_str!("../fixtures/claudine-schemas/shell-in-initialize-depth3-then.md"),
                CLAUDINE,
                Invalid(&[("/initialize/0/then/0/then/0/then/0", "'shell' was unexpected")]),
                Rejects("initialize[0].then[0].then[0].then[0].shell"),
            ),
            (
                "shell-expansion-in-initialize-set",
                include_str!("../fixtures/claudine-schemas/shell-expansion-in-initialize-set.md"),
                CLAUDINE,
                Valid,
                Rejects("initialize[0].set"),
            ),
            ("shell-in-start", include_str!("../fixtures/claudine-schemas/shell-in-start.md"), CLAUDINE, Valid, Accepts),
            (
                "message-shell-bundle-with-when",
                include_str!("../fixtures/claudine-schemas/message-shell-bundle-with-when.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
        ],
    );
}

/// Mixed conditionals, misspelled verbs and parameters, and long forms in
/// bundles are schema errors naming the offending key.
#[test]
fn ac5_malformed_actions() {
    assert_ac5(
        2,
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        &[
            (
                "when-with-then-and-sibling",
                include_str!("../fixtures/claudine-schemas/when-with-then-and-sibling.md"),
                CLAUDINE,
                Invalid(&[("/start/0", "\"warn\"")]),
                Rejects("warn"),
            ),
            (
                "misspelled-parameter",
                include_str!("../fixtures/claudine-schemas/misspelled-parameter.md"),
                CLAUDINE,
                Invalid(&[("/start/0/say", "txet")]),
                Rejects("start[0].say"),
            ),
            (
                "misspelled-verb",
                include_str!("../fixtures/claudine-schemas/misspelled-verb.md"),
                CLAUDINE,
                Invalid(&[("/start/0", "inf0")]),
                Rejects("inf0"),
            ),
            (
                "misspelled-verb-in-then",
                include_str!("../fixtures/claudine-schemas/misspelled-verb-in-then.md"),
                CLAUDINE,
                Invalid(&[("/start/0/then/0", "inf0")]),
                Rejects("inf0"),
            ),
            (
                "long-form-in-bundle",
                include_str!("../fixtures/claudine-schemas/long-form-in-bundle.md"),
                CLAUDINE,
                Invalid(&[("/success/0/say", "text")]),
                Rejects("long form"),
            ),
            (
                "long-form-in-root-dictionary",
                include_str!("../fixtures/claudine-schemas/long-form-in-root-dictionary.md"),
                CLAUDINE,
                Invalid(&[("/success/say", "text")]),
                Rejects("long form"),
            ),
        ],
    );
}

/// A single-action dictionary takes its verb's long form at a stack root, in
/// either branch, beside `when` in a list item, and as a loop's one loose
/// verb, as the parser does; several loose verbs beside a long form, and a
/// conditional written as a stack's root dictionary, are refused by both.
#[test]
fn ac5_single_action_dictionaries() {
    assert_ac5(
        5,
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        &[
            (
                "single-action-root-dictionary",
                include_str!("../fixtures/claudine-schemas/single-action-root-dictionary.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
            (
                "single-action-branch-dictionaries",
                include_str!("../fixtures/claudine-schemas/single-action-branch-dictionaries.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
            (
                "single-action-loop-loose",
                include_str!("../fixtures/claudine-schemas/single-action-loop-loose.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
            (
                "long-forms-in-loop-bundle",
                include_str!("../fixtures/claudine-schemas/long-forms-in-loop-bundle.md"),
                CLAUDINE,
                Invalid(&[("/loop/ensure_file", "file")]),
                Rejects("long form"),
            ),
            (
                "conditional-root-dictionary",
                include_str!("../fixtures/claudine-schemas/conditional-root-dictionary.md"),
                CLAUDINE,
                Invalid(&[("/start", "'then' was unexpected")]),
                Rejects("never carries `when`"),
            ),
        ],
    );
}

/// A generated verb's value is typed by its catalog signature: convertible
/// text and deferred templates pass, and a deferred operand never hides a
/// mistake beside it (an unknown parameter, an extra argument, an invalid
/// literal sibling). The verb's runtime registration decides its literal
/// operands where the types alone cannot (a numeric recovery fallback, a
/// refused source type). The parser's own operand rules are judged
/// separately.
#[test]
fn ac5_generated_operands() {
    assert_ac5(
        4,
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        &[
            (
                "generated-verb-typed-value",
                include_str!("../fixtures/claudine-schemas/generated-verb-typed-value.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
            (
                "generated-verb-wrong-type",
                include_str!("../fixtures/claudine-schemas/generated-verb-wrong-type.md"),
                CLAUDINE,
                Invalid(&[("/start/0/pr_list", "three")]),
                Accepts,
            ),
            (
                "generated-verb-convertible-text",
                include_str!("../fixtures/claudine-schemas/generated-verb-convertible-text.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
            (
                "generated-verb-deferred",
                include_str!("../fixtures/claudine-schemas/generated-verb-deferred.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
            (
                "generated-verb-deferred-beside-unknown-parameter",
                include_str!("../fixtures/claudine-schemas/generated-verb-deferred-beside-unknown-parameter.md"),
                CLAUDINE,
                Invalid(&[("/start/0/pr_list", "limit")]),
                Rejects("limit"),
            ),
            (
                "generated-verb-deferred-beside-extra-argument",
                include_str!("../fixtures/claudine-schemas/generated-verb-deferred-beside-extra-argument.md"),
                CLAUDINE,
                Invalid(&[("/start/0/min/2", "does not allow 3")]),
                Rejects("min"),
            ),
            (
                "generated-verb-deferred-beside-bad-sibling",
                include_str!("../fixtures/claudine-schemas/generated-verb-deferred-beside-bad-sibling.md"),
                CLAUDINE,
                Invalid(&[("/start/0/min/0", "three")]),
                Accepts,
            ),
            (
                "generated-verb-malformed-template",
                include_str!("../fixtures/claudine-schemas/generated-verb-malformed-template.md"),
                CLAUDINE,
                Invalid(&[("/start/0/pr_list", "{{ 1 + }}")]),
                Rejects("pr_list"),
            ),
            (
                "generated-verb-malformed-string-template",
                include_str!("../fixtures/claudine-schemas/generated-verb-malformed-string-template.md"),
                CLAUDINE,
                Invalid(&[
                    ("/start/0/ensure_file", "malformed template `{{ 1 + }}`"),
                    ("/start/1/trim/text", "malformed template `hello {{ 1 + }}`"),
                    ("/start/2/ensure_file/1", "malformed template `out/{{ 1 + }}.md`"),
                ]),
                Rejects("ensure_file"),
            ),
            (
                // The same syntax problem wherever a hand-written verb's
                // value is read as a template; the `$( … )` `set` value is
                // a command, not one.
                "handwritten-action-malformed-template",
                include_str!("../fixtures/claudine-schemas/handwritten-action-malformed-template.md"),
                CLAUDINE,
                Invalid(&[
                    ("/start/0/say", "malformed template `{{ 1 + }}`"),
                    ("/start/1/info/text", "malformed template `hello {{ 1 + }}`"),
                    ("/start/2/set/round", "malformed template `{{ fm.round + }}`"),
                    ("/start/3/shell", "malformed template `echo {{ 2 * }}`"),
                    ("/start/4/then/0/error/reason", "malformed template `failed {{ 3 - }}`"),
                    ("/start/4/else/0/proxy/with/note", "malformed template `next {{ 4 / }}`"),
                ]),
                Rejects("say"),
            ),
            (
                "optional-nonnullable-null",
                include_str!("../fixtures/claudine-schemas/optional-nonnullable-null.md"),
                CLAUDINE,
                Invalid(&[("/start/0/ping/1", "null"), ("/start/1/ping/timeout", "null")]),
                Rejects("{{ null }}"),
            ),
            (
                "ensure-file-overloads",
                include_str!("../fixtures/claudine-schemas/ensure-file-overloads.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
            (
                "variadic-and-or",
                include_str!("../fixtures/claudine-schemas/variadic-and-or.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
            (
                // The runtime registration decides: a fallback recovers a
                // subject the projected type rejects.
                "generated-verb-numeric-recovery",
                include_str!("../fixtures/claudine-schemas/generated-verb-numeric-recovery.md"),
                CLAUDINE,
                Valid,
                Accepts,
            ),
            (
                // `length` refuses a boolean its projected `string` converts,
                // at every depth.
                "generated-verb-excluded-source",
                include_str!("../fixtures/claudine-schemas/generated-verb-excluded-source.md"),
                CLAUDINE,
                Invalid(&[
                    ("/start/0/length/0", "does not accept a boolean"),
                    ("/start/1/then/0/length/val", "does not accept a boolean"),
                ]),
                Accepts,
            ),
        ],
    );
}

/// Malformed identifying values select `composition.yaml`, which rejects them.
#[test]
fn ac5_trigger_selection() {
    assert_ac5(
        3,
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        &[
            (
                "start-number",
                include_str!("../fixtures/claudine-schemas/start-number.md"),
                CLAUDINE,
                Invalid(&[("/start", "42")]),
                Rejects("start"),
            ),
            (
                "agent-empty-list",
                include_str!("../fixtures/claudine-schemas/agent-empty-list.md"),
                CLAUDINE,
                Invalid(&[("/agent", "[]")]),
                NotJudged,
            ),
            (
                "loop-number",
                include_str!("../fixtures/claudine-schemas/loop-number.md"),
                CLAUDINE,
                Invalid(&[("/loop", "42")]),
                Rejects("loop"),
            ),
        ],
    );
}

/// Missing, null, and unrelated values select nothing; a malformed non-null
/// `sequence` defeats the inline trigger, while application and linking data
/// remain accepted.
#[test]
fn ac5_trigger_selection_controls() {
    assert_ac5(
        6,
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        &[
            ("empty-frontmatter", include_str!("../fixtures/claudine-schemas/empty-frontmatter.md"), NEITHER, Valid, NotJudged),
            ("unrelated-ticket", include_str!("../fixtures/claudine-schemas/unrelated-ticket.md"), NEITHER, Valid, NotJudged),
            ("null-identifiers", include_str!("../fixtures/claudine-schemas/null-identifiers.md"), NEITHER, Valid, Accepts),
            ("controls-beside-ticket", include_str!("../fixtures/claudine-schemas/controls-beside-ticket.md"), INLINE, Valid, Accepts),
            (
                "prompt-with-malformed-sequence",
                include_str!("../fixtures/claudine-schemas/prompt-with-malformed-sequence.md"),
                CLAUDINE,
                Invalid(&[("/sequence", "tasks")]),
                NotJudged,
            ),
            ("linked-prompt", include_str!("../fixtures/claudine-schemas/linked-prompt.md"), INLINE, Valid, NotJudged),
        ],
    );
}

/// A linked prompt's eleven linking keys are all declared, so DMLS raises
/// no unknown-key warning, and the document root stays open for
/// application data.
#[test]
fn linked_prompt_declares_every_linking_key_and_keeps_the_root_open() {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let path = repo.write_document("linked.md", include_str!("../fixtures/claudine-schemas/linked-prompt.md"));
    let judged = discovered
        .judge(
            &path,
            include_str!("../../../registration/composition.yaml"),
            include_str!("../../../registration/inline-composition.yaml"),
        )
        .expect("judged");
    for key in [
        "name", "allowed-tools", "tools", "skills", "license", "compatibility", "metadata",
        "user-invocable", "disable-model-invocation", "argument-hint", "max_turns",
    ] {
        assert!(judged.properties.contains(key), "linking key `{key}` is declared");
    }
    let path = repo.write_document(
        "ticket.md",
        include_str!("../fixtures/claudine-schemas/controls-beside-ticket.md"),
    );
    let markdown = Markdown::try_from(path.as_path())
        .expect("document loads")
        .with_source(ComposeSource::File(path.clone()));
    let effective = discovered.schemas.effective_for(&markdown).expect("effective").expect("schema");
    // The inline payload is a root union: the root and each arm stay open.
    let root = &*effective.json_schema;
    let arms: Vec<&Value> = ["anyOf", "oneOf"]
        .iter()
        .filter_map(|keyword| root[*keyword].as_array())
        .flatten()
        .map(|arm| match arm["$ref"].as_str().and_then(|reference| reference.strip_prefix('#')) {
            Some(pointer) => root.pointer(pointer).expect("a local reference"),
            None => arm,
        })
        .collect();
    for schema in std::iter::once(root).chain(arms) {
        assert_ne!(schema["additionalProperties"], json!(false), "the document root stays open: {schema}");
        assert!(schema["properties"].get("ticket").is_none(), "`ticket` is not declared");
    }
    assert!(!effective.origins.contains_key("ticket"));
    assert!(effective.validate(&frontmatter_json(&markdown)).valid, "`ticket: 123` is accepted beside the controls");
}

/// The metadata properties `document.yaml` declares and both metadata
/// triggers import.
const DOCUMENT_METADATA: [&str; 3] = ["prompt", "hash", "last_updated"];

/// Compares two resolved JSON Schema graphs, each fragment read against the
/// schema root whose `$defs` its references name.
///
/// Generated definition keys are not compared: a local `$ref` on each side is
/// followed into its root, and the pair of references joins a bijective
/// mapping, so two spellings of the same definition agree and one spelling
/// never stands for two definitions. A visited pair is compared once, so a
/// recursive graph terminates. A reference on one side only is compared by
/// its target (with its sibling annotations), so an inlined and a shared
/// definition of one type agree.
struct GraphParity<'a> {
    left_root: &'a Value,
    right_root: &'a Value,
    forward: BTreeMap<String, String>,
    backward: BTreeMap<String, String>,
    visited: BTreeSet<(String, String)>,
}

impl<'a> GraphParity<'a> {
    fn new(left_root: &'a Value, right_root: &'a Value) -> Self {
        Self { left_root, right_root, forward: BTreeMap::new(), backward: BTreeMap::new(), visited: BTreeSet::new() }
    }

    /// The local reference of `fragment`, when it has one.
    fn local_ref(fragment: &Value) -> Option<&str> {
        fragment.get("$ref").and_then(Value::as_str).filter(|reference| reference.starts_with("#/"))
    }

    /// The definition `reference` names in `root`, with `fragment`'s other
    /// keys laid over it.
    fn dereferenced(root: &Value, fragment: &Value, reference: &str, at: &str) -> Value {
        let target = root
            .pointer(&reference[1..])
            .unwrap_or_else(|| panic!("{at}: `{reference}` names a definition of its root"));
        let siblings = fragment.as_object().expect("a reference is an object").iter().filter(|(key, _)| *key != "$ref");
        match target {
            Value::Object(map) => {
                let mut merged = map.clone();
                merged.extend(siblings.map(|(key, value)| (key.clone(), value.clone())));
                Value::Object(merged)
            }
            other => {
                assert!(siblings.count() == 0, "{at}: `{reference}` names a boolean schema beside annotations");
                other.clone()
            }
        }
    }

    fn assert_same(&mut self, left: &Value, right: &Value, at: &str) {
        self.compare(left, right, at, 0);
    }

    fn compare(&mut self, left: &Value, right: &Value, at: &str, depth: usize) {
        assert!(depth < 512, "{at}: the comparison does not terminate");
        match (Self::local_ref(left), Self::local_ref(right)) {
            (Some(left_ref), Some(right_ref)) => {
                let mapped = self.forward.entry(left_ref.to_string()).or_insert_with(|| right_ref.to_string());
                assert_eq!(mapped, right_ref, "{at}: `{left_ref}` is already paired with another definition");
                let mapped = self.backward.entry(right_ref.to_string()).or_insert_with(|| left_ref.to_string());
                assert_eq!(mapped, left_ref, "{at}: `{right_ref}` is already paired with another definition");
                let without_ref = |fragment: &Value| -> Value {
                    let mut map = fragment.as_object().expect("an object").clone();
                    map.remove("$ref");
                    Value::Object(map)
                };
                self.compare(&without_ref(left), &without_ref(right), &format!("{at} (beside $ref)"), depth + 1);
                if self.visited.insert((left_ref.to_string(), right_ref.to_string())) {
                    let left_target = self.left_root.pointer(&left_ref[1..]).cloned();
                    let right_target = self.right_root.pointer(&right_ref[1..]).cloned();
                    let left_target = left_target.unwrap_or_else(|| panic!("{at}: `{left_ref}` resolves"));
                    let right_target = right_target.unwrap_or_else(|| panic!("{at}: `{right_ref}` resolves"));
                    self.compare(&left_target, &right_target, &format!("{at} -> {left_ref}"), depth + 1);
                }
                return;
            }
            (Some(reference), None) => {
                let target = Self::dereferenced(self.left_root, left, reference, at);
                return self.compare(&target, right, &format!("{at} -> {reference}"), depth + 1);
            }
            (None, Some(reference)) => {
                let target = Self::dereferenced(self.right_root, right, reference, at);
                return self.compare(left, &target, &format!("{at} -> {reference}"), depth + 1);
            }
            (None, None) => {}
        }
        match (left, right) {
            (Value::Object(left_map), Value::Object(right_map)) => {
                let left_keys: BTreeSet<&String> = left_map.keys().collect();
                let right_keys: BTreeSet<&String> = right_map.keys().collect();
                assert_eq!(left_keys, right_keys, "{at}: the same keywords");
                for (key, value) in left_map {
                    self.compare(value, &right_map[key], &format!("{at}/{key}"), depth + 1);
                }
            }
            (Value::Array(left_items), Value::Array(right_items)) => {
                assert_eq!(left_items.len(), right_items.len(), "{at}: the same number of items");
                for (index, (left_item, right_item)) in left_items.iter().zip(right_items).enumerate() {
                    self.compare(left_item, right_item, &format!("{at}/{index}"), depth + 1);
                }
            }
            _ => assert_eq!(left, right, "{at}"),
        }
    }
}

/// The comparison follows references into `$defs` whatever their keys,
/// agrees an inlined definition with a shared one, terminates on a recursive
/// graph, and rejects a key that would stand for two definitions.
#[test]
fn graph_parity_compares_definitions_through_a_bijective_reference_mapping() {
    let recursive = |key: &str| {
        let reference = format!("#/$defs/{key}");
        json!({
            "$defs": { key: { "type": "array", "items": { "anyOf": [{ "type": "string" }, { "$ref": reference }] } } },
            "properties": { "tree": { "$ref": reference } }
        })
    };
    let (left, right) = (recursive("node"), recursive("node-2"));
    GraphParity::new(&left, &right).assert_same(&left["properties"]["tree"], &right["properties"]["tree"], "recursive");

    let shared = json!({ "$defs": { "h": { "type": "string" } }, "properties": { "a": { "$ref": "#/$defs/h" } } });
    let inlined = json!({ "properties": { "a": { "type": "string" } } });
    GraphParity::new(&shared, &inlined).assert_same(&shared["properties"]["a"], &inlined["properties"]["a"], "inlined");

    let one = json!({ "$defs": { "h": { "type": "string" } }, "a": { "$ref": "#/$defs/h" }, "b": { "$ref": "#/$defs/h" } });
    let two = json!({
        "$defs": { "x": { "type": "string" }, "y": { "type": "string" } },
        "a": { "$ref": "#/$defs/x" },
        "b": { "$ref": "#/$defs/y" }
    });
    let merged = std::panic::catch_unwind(|| {
        GraphParity::new(&one, &two).assert_same(&json!([one["a"], one["b"]]), &json!([two["a"], two["b"]]), "bijection");
    });
    assert!(merged.is_err(), "one definition must not pair with two");
    let differs = std::panic::catch_unwind(|| {
        let other = json!({ "$defs": { "h": { "type": "number" } }, "a": { "$ref": "#/$defs/h" } });
        GraphParity::new(&one, &other).assert_same(&one["a"], &other["a"], "target");
    });
    assert!(differs.is_err(), "different definitions behind equal keys differ");
}

/// `prompt`, `hash`, and `last_updated` resolve to one type graph through
/// the library itself, through each metadata trigger alone, and through
/// each trigger selected from the whole bundle, on disk and embedded. Each comparison
/// follows every definition the property reaches, so this holds whether a
/// definition is inlined or shared, and however its key is spelled.
/// The payload paths [`shared_payload_case`] compares, as (label, bundle,
/// frontmatter, installed): each trigger alone, then each selected from the
/// whole bundle, compiled in and installed; the two never select one
/// document. The first is the reference the others are compared with.
fn shared_payload_paths(shipped: &[BundleFile]) -> Vec<(&'static str, Vec<BundleFile>, &'static str, bool)> {
    let without = |dropped: &[&str]| -> Vec<BundleFile> {
        shipped.iter().filter(|(name, _)| !dropped.contains(name)).cloned().collect()
    };
    vec![
        ("composition.yaml alone", without(&["inline-composition.yaml"]), "---\nagent: claude\n---\n", false),
        ("inline-composition.yaml alone", without(&["composition.yaml"]), "---\nprompt: hi\n---\n", false),
        ("the shipped bundle, composition.yaml", shipped.to_vec(), "---\nstart: [stop]\n---\n", false),
        ("the shipped bundle, inline-composition.yaml", shipped.to_vec(), "---\nprompt: hi\n---\n", false),
        ("the installed bundle, composition.yaml", shipped.to_vec(), "---\nstart: [stop]\n---\n", true),
        ("the installed bundle, inline-composition.yaml", shipped.to_vec(), "---\nprompt: hi\n---\n", true),
    ]
}

/// `prompt`, `hash`, and `last_updated` resolve through payload path
/// `index` to the same type graph as through the reference path and the
/// library itself (`library_yaml`, `registration/document.yaml`), and the
/// path accepts and rejects the same values. Each comparison follows every
/// definition the property reaches, so this holds whether a definition is
/// inlined or shared, and however its key is spelled.
fn shared_payload_case(library_yaml: &str, index: usize) {
    let shipped = shipped_bundle!();
    let effective_of = |discovered: &Discovered, repo: &SchemaRepo, name: &str, frontmatter: &str| {
        let path = repo.write_document(name, frontmatter);
        let markdown = Markdown::try_from(path.as_path())
            .expect("document loads")
            .with_source(ComposeSource::File(path.clone()));
        discovered.schemas.effective_for(&markdown).expect("effective").expect("schema")
    };
    let payload_of = |(label, bundle, frontmatter, installed): &(&'static str, Vec<BundleFile>, &'static str, bool)| {
        let repo = SchemaRepo::new(bundle);
        let discovered =
            if *installed { repo.discover_installed() } else { repo.discover() }.expect("the bundle loads");
        (*label, effective_of(&discovered, &repo, "metadata.md", frontmatter))
    };

    // The library's own types, imported by a document's `$schema`.
    let library_repo = SchemaRepo::new(&[("document.yaml", library_yaml.to_string())]);
    let mut imports = String::from("---\n$schema:\n");
    for property in DOCUMENT_METADATA {
        imports.push_str(&format!("    {property}: {property}@../registration/document.yaml\n"));
    }
    imports.push_str("---\n");
    let library = effective_of(&library_repo.discover().expect("discovery"), &library_repo, "library.md", &imports);
    let library: &Value = &library.json_schema;

    let paths = shared_payload_paths(&shipped);
    let (first_label, first) = payload_of(&paths[0]);
    let (label, payload) = if index == 0 { (first_label, first.clone()) } else { payload_of(&paths[index]) };
    let first: &Value = &first.json_schema;
    for property in DOCUMENT_METADATA {
        let first_fragment = &first["properties"][property];
        assert!(!first_fragment.is_null(), "{first_label} declares `{property}`");

        // Every payload declaration, optional presence included, is one
        // graph. Inside a root union's arm (`inline-composition.yaml`) the
        // arm that requires the property declares it without the optional
        // null arm, so there the declarations are compared without it.
        if index != 0 {
            let schema: &Value = &payload.json_schema;
            let (fragment, in_arm) = declared_fragment(schema, property);
            assert!(!fragment.is_null(), "{label} declares `{property}`");
            let (mut expected, mut found) = (first_fragment.clone(), fragment.clone());
            if in_arm {
                strip_optional_null_keeping_annotations(&mut expected);
                strip_optional_null_keeping_annotations(&mut found);
            }
            GraphParity::new(first, schema).assert_same(&expected, &found, &format!("`{property}`: {first_label} vs {label}"));
        }

        // And it is the library's type, apart from the optional null arm.
        let mut declared = first_fragment.clone();
        strip_optional_null(&mut declared);
        let mut exported = library["properties"][property].clone();
        strip_optional_null(&mut exported);
        GraphParity::new(first, library).assert_same(
            &declared,
            &exported,
            &format!("`{property}`: {first_label} vs document.yaml"),
        );
    }

    // Behavioral parity: each payload accepts and rejects the same values.
    for (value, valid) in [
        (json!({ "prompt": "hi", "hash": "abc", "last_updated": "2026-10-26" }), true),
        (json!({ "prompt": "hi", "hash": { "kind": "detailed", "value": [1, { "a": "b" }], "ignored": ["x"] } }), true),
        (json!({ "prompt": "hi", "hash": [1] }), false),
        (json!({ "prompt": "hi", "hash": { "kind": "bogus" } }), false),
        (json!({ "prompt": ["hi"] }), false),
    ] {
        let report = payload.validate(&value);
        assert_eq!(report.valid, valid, "{label}: {value}: {:?}", problems(&report));
    }
}

/// One `#[test]` per payload path, so nextest spreads the six bundle
/// discoveries across cores. Each names the library schema itself, so a
/// change to it schedules every case.
mod shared_payload_properties_have_identical_types {
    use super::*;

    /// The case names, in path order, for the roster guard.
    const SHARED_PAYLOAD_CASES: &[&str] = &[
        "composition_alone",
        "inline_composition_alone",
        "shipped_bundle_composition",
        "shipped_bundle_inline_composition",
        "installed_bundle_composition",
        "installed_bundle_inline_composition",
    ];

    #[test]
    fn composition_alone() {
        shared_payload_case(include_str!("../../../registration/document.yaml"), 0);
    }

    #[test]
    fn inline_composition_alone() {
        shared_payload_case(include_str!("../../../registration/document.yaml"), 1);
    }

    #[test]
    fn shipped_bundle_composition() {
        shared_payload_case(include_str!("../../../registration/document.yaml"), 2);
    }

    #[test]
    fn shipped_bundle_inline_composition() {
        shared_payload_case(include_str!("../../../registration/document.yaml"), 3);
    }

    #[test]
    fn installed_bundle_composition() {
        shared_payload_case(include_str!("../../../registration/document.yaml"), 4);
    }

    #[test]
    fn installed_bundle_inline_composition() {
        shared_payload_case(include_str!("../../../registration/document.yaml"), 5);
    }

    /// Every payload path has its case, so a path added to the table is
    /// never left untested.
    #[test]
    fn every_payload_path_has_a_case() {
        let shipped = shipped_bundle!();
        assert_eq!(shared_payload_paths(&shipped).len(), SHARED_PAYLOAD_CASES.len(), "{SHARED_PAYLOAD_CASES:?}");
    }
}

/// One library type imported into two properties of the same schema keeps
/// both stored hash forms valid at each use, and an invalid value at either
/// use is reported at that property's instance path.
#[test]
fn hash_imported_twice_accepts_both_stored_forms_at_each_use() {
    let repo = SchemaRepo::new(&[("document.yaml", include_str!("../../../registration/document.yaml").to_string())]);
    let discovered = repo.discover().expect("discovery");
    let path = repo.write_document(
        "two-hashes.md",
        "---\n$schema:\n    first: hash@../registration/document.yaml\n    second: hash@../registration/document.yaml\n---\n",
    );
    let markdown = Markdown::try_from(path.as_path())
        .expect("document loads")
        .with_source(ComposeSource::File(path.clone()));
    let effective = discovered.schemas.effective_for(&markdown).expect("resolves").expect("an inline schema");

    // Two uses in one schema store `hash` once; each property refers to it.
    let references = |property: &str| {
        let mut found = Vec::new();
        collect_references(&effective.json_schema["properties"][property], &mut found);
        found
    };
    let (first_refs, second_refs) = (references("first"), references("second"));
    assert_eq!(first_refs.len(), 1, "`first` refers to one definition: {first_refs:?}");
    assert_eq!(first_refs, second_refs, "both uses refer to the same definition");
    let defs = effective.json_schema["$defs"].as_object().expect("the shared body is a definition");
    let key = first_refs[0].strip_prefix("#/$defs/").expect("a local definition");
    assert!(defs.contains_key(key), "`{key}` is stored: {defs:?}");
    assert_eq!(defs.len(), 1, "only `hash` is stored: {:?}", defs.keys().collect::<Vec<_>>());

    let shorthand = json!("0123456789abcdef");
    let longhand = json!({ "kind": "structured", "value": { "mixed": [1, true] }, "ignored": ["title"] });
    for (first, second) in [(&shorthand, &longhand), (&longhand, &shorthand), (&shorthand, &shorthand), (&longhand, &longhand)] {
        let report = effective.validate(&json!({ "first": first, "second": second }));
        assert!(report.valid, "first: {first}, second: {second}: {:?}", problems(&report));
    }
    for property in ["first", "second"] {
        for invalid in [json!([1]), json!({ "kind": "bogus" }), json!({ "ignored": "title" })] {
            let other = if property == "first" { "second" } else { "first" };
            let report = effective.validate(&json!({ property: invalid, other: shorthand }));
            assert!(!report.valid, "`{property}: {invalid}` is rejected");
            let found = problems(&report);
            assert!(
                found.iter().all(|(pointer, _)| pointer == &format!("/{property}") || pointer.starts_with(&format!("/{property}/"))),
                "`{property}: {invalid}` is reported at /{property} alone: {found:?}"
            );
        }
    }
}

#[test]
fn linking_types_accept_every_reader_form() {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let claudine = include_str!("../../../registration/composition.yaml");
    let inline = include_str!("../../../registration/inline-composition.yaml");
    for (frontmatter, valid) in [
        ("allowed-tools: Read, Grep", true),
        ("allowed-tools: [Read, Grep]", true),
        ("tools: [Read]", true),
        ("tools: { Read: true }", true),
        ("skills: review", true),
        ("compatibility: { claude: \">=2\" }", true),
        ("argument-hint: \"<file>\"", true),
        ("argument-hint: [msg]", true),
        ("metadata: { anything: [1, 2], nested: { ok: true } }", true),
        ("max_turns: 4", true),
        ("user-invocable: [1]", false),
        ("max_turns: [4]", false),
        ("name: { first: x }", false),
    ] {
        let path = repo.write_document("linking.md", &format!("---\nprompt: hi\n{frontmatter}\n---\n"));
        let judged = discovered.judge(&path, claudine, inline).expect("judged");
        assert_eq!(judged.report.valid, valid, "`{frontmatter}`: {:?}", problems(&judged.report));
    }
}

#[test]
fn sequence_container_schema_contract() {
    let files = shipped_bundle!();
    let repo = SchemaRepo::new(&files);
    let discovered = repo.discover().expect("shipped schema corpus loads");
    let trigger = include_str!("../../../registration/composition.yaml");
    let inline = include_str!("../../../registration/inline-composition.yaml");
    for (name, yaml, valid) in [
        ("empty", "cancelled: []", true),
        ("communication", "cancelled: [{stderr: cancelled}]", true),
        ("shell", "cancelled: [{shell: 'echo cancelled'}]", true),
        ("stop", "cancelled: [stop]", true),
        ("set", "cancelled: [{set: {finished: true}}]", true),
        ("conditional", "cancelled: [{when: true, then: [{stderr: cancelled}], else: [stop]}]", true),
        ("retry", "cancelled: [retry]", false),
        ("bundle-retry", "cancelled: {retry: null}", false),
        ("number", "cancelled: 7", false),
        ("task-fields", "cancelled: []\nsequence: [{name: review, prompt: './step.md', operation: review, flow: audit, topic: parsing, with: {x: 1}}]", true),
        ("nested", "cancelled: []\nsequence: [{name: child, sequence: [], cancelled: []}, {group: {tasks: [{name: leg, shell: 'echo done'}], fail_fast: false, cancelled: []}}]", true),
    ] {
        let (report, properties) = if yaml.contains("\nsequence:") {
            let text = format!("kind: sequence\n{yaml}\n");
            let path = repo.write_document(&format!("container-{name}.yaml"), &text);
            let validation = crate::sequence_schema::yaml_contract(&discovered, &path, &text);
            let properties = validation.effective().origins.keys().cloned().collect::<BTreeSet<_>>();
            (validation.report, properties)
        } else {
            let path = repo.write_document(&format!("container-{name}.md"), &format!("---\n{CLAUDINE_SELECTOR}\n{yaml}\n---\n"));
            let judged = discovered.judge(&path, trigger, inline).unwrap();
            assert!(judged.claudine, "{name}: selects shipped trigger");
            (judged.report, judged.properties)
        };
        assert_eq!(report.valid, valid, "{name}: {report:?}");
        for retired in ["state", "previous", "next", "outputs", "sequence_id"] {
            assert!(!properties.contains(retired), "retired catalog property {retired}");
        }
        assert_eq!(properties.contains("fail_fast"), yaml.contains("\nsequence:"), "{name}: fail_fast");
    }
}

// Bound each batch of schema evaluations so the L1 test stays below the time limit.
macro_rules! sequence_schema_shape_tests {
    ($test:ident, [$(($name:literal, $yaml:literal, $valid:literal)),+ $(,)?]) => {
        #[test]
        fn $test() {
            let files = shipped_bundle!();
            let repo = SchemaRepo::new(&files);
            let discovered = repo.discover().expect("shipped schema corpus loads");
            let cases = [$(($name, $yaml, $valid)),+];
            assert!(cases.len() <= 8, "split this group before adding another case");
            for (name, yaml, valid) in cases {
                let text = format!("kind: sequence\n{yaml}\n");
                let path = repo.write_document(&format!("shape-{name}.yaml"), &text);
                let report = crate::sequence_schema::yaml_contract(&discovered, &path, &text).report;
                assert_eq!(report.valid, valid, "{name}: {report:?}");
            }
        }
    };
}

sequence_schema_shape_tests!(task_when_schema_shapes, [
        ("task-when", "cancelled: []\nsequence: [{name: a, shell: x, when: 'ready && n > 1'}]", true),
        ("task-when-unparsable", "cancelled: []\nsequence: [{name: a, shell: x, when: 'n >='}]", false),
        ("leg-when-unparsable", "cancelled: []\nsequence: [{group: {tasks: [{name: leg, shell: x, when: 'n >='}]}}]", false),
        ("nested-when-unparsable", "cancelled: []\nsequence: [{name: a, sequence: [{name: b, shell: x, when: 'n >='}]}]", false),
        // A scalar such as `when: 5` converts to expression text here, as a
        // lifecycle `when` does; the task parser rejects every non-string guard.
        ("task-when-number", "cancelled: []\nsequence: [{name: a, shell: x, when: 5}]", true),
        ("task-when-list", "cancelled: []\nsequence: [{name: a, shell: x, when: [ready]}]", false),
        ("task-when-empty", "cancelled: []\nsequence: [{name: a, shell: x, when: ''}]", false),
        ("leg-when-map", "cancelled: []\nsequence: [{group: {tasks: [{name: leg, shell: x, when: {a: 1}}]}}]", false),
]);

sequence_schema_shape_tests!(container_loop_schema_shapes, [
        ("group-loop", "cancelled: []\nsequence: [{group: {tasks: [{name: leg, shell: x}], loop: {until: 'true'}}}]", true),
        ("group-loop-scalar", "cancelled: []\nsequence: [{group: {tasks: [{name: leg, shell: x}], loop: 5}}]", false),
        ("nested-loop-list", "cancelled: []\nsequence: [{name: child, sequence: [], loop: [until]}]", false),
        ("group-loop-max-zero", "cancelled: []\nsequence: [{group: {tasks: [{name: leg, shell: x}], loop: {until: 'true', max: 0}}}]", false),
        ("nested-loop-unknown-key", "cancelled: []\nsequence: [{name: child, sequence: [], loop: {until: 'true', maxx: 2}}]", false),
        ("deeper-loop-max-zero", "cancelled: []\nsequence: [{name: a, sequence: [{name: b, sequence: [], loop: {until: 'true', max: 0}}]}]", false),
        ("deeper-group-loop-gate", "cancelled: []\nsequence: [{name: a, sequence: [{group: {tasks: [{name: leg, shell: x}], loop: {until: 'true', gate: [{inf0: hi}]}}}]}]", false),
        ("root-loop", "loop: {until: 'true'}\nsequence: [{name: a, shell: x, when: ready}]", true),
]);

// ── Forbidden cancellation actions at every container boundary ─────────────

/// One well-formed item per flow directive that section 4 excludes from
/// `cancelled`. Each is accepted by a `start` stack, so a rejection under
/// `cancelled` is the restricted action set, not a malformed item.
const FORBIDDEN_IN_CANCELLED: [(&str, &str); 8] = [
    ("retry", "{ retry: 2 }"),
    ("resume", "{ resume: continue }"),
    ("proxy", "{ proxy: '@prompts/next.md' }"),
    ("prep", "{ prep: '@prompts/next.md' }"),
    ("skip", "{ skip: null }"),
    ("error", "{ error: stopped }"),
    ("break", "{ break: done }"),
    ("defer", "{ defer: 5m }"),
];

/// One cancellation site and the instance path of its first item.
struct CancelledSite {
    name: &'static str,
    frontmatter: &'static str,
    pointer: &'static str,
}

fn judge_cancelled(
    repo: &SchemaRepo, discovered: &Discovered, name: &str, values: &str, claudine: &str, inline: &str,
) -> ValidationReport {
    if values.starts_with("kind: sequence\n") {
        let path = repo.write_document(&format!("{name}.yaml"), values);
        crate::sequence_schema::yaml_contract(discovered, &path, values).report
    } else {
        let path = repo.write_document(&format!("{name}.md"), &format!("---\n{values}\n---\n"));
        discovered.judge(&path, claudine, inline).expect("judged").report
    }
}

/// Judges `site` against the discovered `bundle`: each `forbidden` item is
/// rejected with a problem at the site's pointer, and `[stop]` and `[]` are
/// valid.
fn assert_cancelled_restricted_at(
    bundle: &[BundleFile],
    claudine: &str,
    inline: &str,
    site: CancelledSite,
    forbidden: &[(&str, &str)],
) {
    let repo = SchemaRepo::new(bundle);
    let discovered = repo.discover().expect("the shipped bundle loads");
    let judge = |name: &str, items: &str| {
        judge_cancelled(&repo, &discovered, name, &site.frontmatter.replace("ITEMS", items), claudine, inline)
    };
    let CancelledSite { name: site_name, pointer, .. } = site;
    for (verb, item) in forbidden {
        let report = judge(&format!("cancelled-{verb}"), &format!("[{item}]"));
        let found = problems(&report);
        assert!(!report.valid, "{site_name}: `{verb}` is rejected in `cancelled`");
        assert!(
            found.iter().any(|(path, _)| path == pointer),
            "{site_name}: `{verb}` is reported at `{pointer}`: {found:?}"
        );
    }
    for (control, items) in [("stop", "[stop]"), ("empty", "[]")] {
        let report = judge(&format!("control-{control}"), items);
        assert!(report.valid, "{site_name}: `cancelled: {items}` is valid: {:?}", problems(&report));
    }
}

#[test]
fn forbidden_cancelled_items_are_well_formed_start_actions() {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    for (verb, item) in FORBIDDEN_IN_CANCELLED {
        let path = repo.write_document(&format!("start-{verb}.md"), &format!("---\nstart: [{item}]\n---\n"));
        let report = discovered
            .judge(
                &path,
                include_str!("../../../registration/composition.yaml"),
                include_str!("../../../registration/inline-composition.yaml"),
            )
            .expect("judged")
            .report;
        assert!(report.valid, "`{verb}` is a valid `start` action: {:?}", problems(&report));
    }
}

/// The schema and the lifecycle parser agree on every `break` and `prep`
/// shape in a `start` stack: what one accepts, the other accepts. The parser
/// reads the frontmatter the validated document holds, after the conversion
/// engine (`code: '2'` is `2` to it), exactly as Claudine's preparation
/// does. An explicit
/// `null` on an optional key reads as absent to the schema, so `prep: null`
/// is the parser's alone to reject (its unit tests cover it).
#[test]
fn break_and_prep_shapes_agree_between_schema_and_parser() {
    const SHAPES: &[(&str, bool)] = &[
        ("[break]", true),
        ("[{break: null}]", true),
        ("[{break: []}]", true),
        ("[{break: done}]", true),
        ("[{break: ''}]", true),
        ("[{break: {reason: done, code: 0}}]", true),
        ("[{break: {code: 255, no_error: true}}]", true),
        ("[{break: {code: 256}}]", false),
        ("[{break: {code: -1}}]", false),
        ("[{break: {code: 1.5}}]", false),
        ("[{break: {code: '2'}}]", true),
        ("[{break: {code: 'two'}}]", false),
        ("[{break: {reason: [a]}}]", false),
        ("[{break: {exit: 2}}]", false),
        ("[{break: 5}]", true),
        ("[{prep: '@a.md'}, {info: after}]", true),
        ("[{prep: {target: '@a.md', with: {}}}]", true),
        ("[{prep: {target: '@a.md', with: {stage: all}, no_error: true}}]", true),
        ("[prep]", false),
        ("[{prep: ''}]", false),
        ("[{prep: {with: {}}}]", false),
        ("[{prep: {target: ''}}]", false),
        ("[{prep: {target: '@a.md', with: [a]}}]", false),
        ("[{prep: {target: '@a.md', args: 1}}]", false),
    ];
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    for (index, (items, valid)) in SHAPES.iter().enumerate() {
        let path = repo.write_document(&format!("directive-{index}.md"), &format!("---\nstart: {items}\n---\n"));
        let judged = discovered
            .judge(
                &path,
                include_str!("../../../registration/composition.yaml"),
                include_str!("../../../registration/inline-composition.yaml"),
            )
            .expect("judged");
        let report = &judged.report;
        assert_eq!(report.valid, *valid, "schema verdict for `start: {items}`: {:?}", problems(report));
        let parsed = parse_lifecycle_config(&judged.held, &path);
        assert_eq!(parsed.is_ok(), *valid, "parser verdict for `start: {items}`: {parsed:?}");
    }
}

#[test]
fn document_cancelled_rejects_forbidden_actions() {
    assert_cancelled_restricted_at(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        CancelledSite {
            name: "document",
            frontmatter: "agent: claude\ncancelled: ITEMS",
            pointer: "/cancelled/0",
        },
        &FORBIDDEN_IN_CANCELLED,
    );
}

#[test]
fn task_cancelled_rejects_forbidden_actions() {
    assert_cancelled_restricted_at(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        CancelledSite {
            name: "task",
            frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - name: child\n    sequence: []\n    cancelled: ITEMS",
            pointer: "/sequence/0/cancelled/0",
        },
        &FORBIDDEN_IN_CANCELLED,
    );
}

#[test]
fn group_cancelled_rejects_forbidden_actions() {
    assert_cancelled_restricted_at(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        CancelledSite {
            name: "group",
            frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - group:\n      tasks: [{ name: leg, shell: 'echo done' }]\n      cancelled: ITEMS",
            pointer: "/sequence/0/group/cancelled/0",
        },
        &FORBIDDEN_IN_CANCELLED,
    );
}

#[test]
fn nested_sequence_child_cancelled_rejects_forbidden_actions() {
    assert_cancelled_restricted_at(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        CancelledSite {
            name: "nested sequence child",
            frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - name: outer\n    sequence:\n      - name: inner\n        sequence: []\n        cancelled: ITEMS",
            pointer: "/sequence/0/sequence/0/cancelled/0",
        },
        &FORBIDDEN_IN_CANCELLED,
    );
}

#[test]
fn group_leg_sequence_cancelled_rejects_forbidden_actions() {
    assert_cancelled_restricted_at(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        CancelledSite {
            name: "group leg",
            frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - group:\n      tasks:\n        - name: leg\n          sequence: []\n          cancelled: ITEMS",
            pointer: "/sequence/0/group/tasks/0/cancelled/0",
        },
        &FORBIDDEN_IN_CANCELLED,
    );
}

/// A task or group imported as an authored parameter type gets the same
/// restriction as one reached through a document's `sequence:`. Each document
/// compiles its own `$schema`, so one verb stands for the eight already judged
/// through the whole YAML sequence contract.
#[test]
fn imported_task_cancelled_rejects_forbidden_actions() {
    assert_cancelled_restricted_at(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        CancelledSite {
            name: "imported task",
            frontmatter: "$schema:\n  nested: task@../registration/sequence.yaml\nnested:\n  name: child\n  sequence: []\n  cancelled: ITEMS",
            pointer: "/nested/cancelled/0",
        },
        &FORBIDDEN_IN_CANCELLED[..1],
    );
}

#[test]
fn imported_group_cancelled_rejects_forbidden_actions() {
    assert_cancelled_restricted_at(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        CancelledSite {
            name: "imported group",
            frontmatter: "$schema:\n  nested: group@../registration/sequence.yaml\nnested:\n  tasks: [{ name: leg, shell: 'echo done' }]\n  cancelled: ITEMS",
            pointer: "/nested/cancelled/0",
        },
        &FORBIDDEN_IN_CANCELLED[..1],
    );
}

#[test]
fn imported_group_leg_cancelled_rejects_forbidden_actions() {
    assert_cancelled_restricted_at(
        &shipped_bundle!(),
        include_str!("../../../registration/composition.yaml"),
        include_str!("../../../registration/inline-composition.yaml"),
        CancelledSite {
            name: "imported group leg",
            frontmatter: "$schema:\n  nested: group@../registration/sequence.yaml\nnested:\n  tasks:\n    - name: leg\n      sequence: []\n      cancelled: ITEMS",
            pointer: "/nested/tasks/0/cancelled/0",
        },
        &FORBIDDEN_IN_CANCELLED[..1],
    );
}

// ── Cancellation stacks at every conditional depth ─────────────────────────

/// The deepest conditional level Claudine's lifecycle parser accepts
/// (`MAX_CONDITIONAL_DEPTH` in `darkmatter/lib/src/lifecycle/parse.rs`).
const PARSER_MAX_CONDITIONAL_DEPTH: usize = 5;

/// A cancellation stack's site: the frontmatter, with `ITEMS` standing for
/// the stack, and the instance path of the stack itself.
struct StackSite {
    name: &'static str,
    frontmatter: &'static str,
    stack: &'static str,
}

const DOCUMENT_CANCELLED: StackSite = StackSite {
    name: "document cancelled",
    frontmatter: "agent: claude\ncancelled: ITEMS",
    stack: "/cancelled",
};
const TASK_CANCELLED: StackSite = StackSite {
    name: "task cancelled",
    frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - name: child\n    sequence: []\n    cancelled: ITEMS",
    stack: "/sequence/0/cancelled",
};
const GROUP_CANCELLED: StackSite = StackSite {
    name: "group cancelled",
    frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - group:\n      tasks: [{ name: leg, shell: 'echo done' }]\n      cancelled: ITEMS",
    stack: "/sequence/0/group/cancelled",
};
const TASK_2_CANCELLED: StackSite = StackSite {
    name: "nested task cancelled",
    frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - name: outer\n    sequence:\n      - name: inner\n        sequence: []\n        cancelled: ITEMS",
    stack: "/sequence/0/sequence/0/cancelled",
};
const GROUP_2_CANCELLED: StackSite = StackSite {
    name: "nested group cancelled",
    frontmatter: "kind: sequence\nagent: claude\nsequence:\n  - group:\n      tasks:\n        - name: leg\n          group:\n            tasks: [{ name: inner, shell: 'echo done' }]\n            cancelled: ITEMS",
    stack: "/sequence/0/group/tasks/0/group/cancelled",
};

/// The items placed in `branch` (`then` or `else`) of a conditional `level`
/// levels deep, with each enclosing conditional descending through `then`.
/// Returns the stack and the instance path of `leaf` below the stack.
fn in_conditional(level: usize, branch: &str, leaf: &str) -> (String, String) {
    let mut stack = if branch == "then" {
        format!("[{{ when: \"ctx.l{level}\", then: [{leaf}] }}]")
    } else {
        format!("[{{ when: \"ctx.l{level}\", then: [{{ info: hi }}], else: [{leaf}] }}]")
    };
    for outer in (1..level).rev() {
        stack = format!("[{{ when: \"ctx.l{outer}\", then: {stack} }}]");
    }
    (stack, format!("{}/0/{branch}/0", "/0/then".repeat(level - 1)))
}

/// Judges `site` with each `forbidden` item in the `then` and the `else` of a
/// conditional `level` levels deep: each is rejected at its exact instance
/// path, and `stop` in the same places, `[stop]`, and `[]` are valid.
fn assert_cancelled_restricted_in_conditionals(site: &StackSite, level: usize, forbidden: &[(&str, &str)]) {
    use simplified_schema::yaml_documents::LoadedYamlDocument;

    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    // Each cell edits only a stack, so the same kind contract applies.
    let sequence_contract = site.frontmatter.starts_with("kind: sequence\n").then(|| {
        let control = site.frontmatter.replace("ITEMS", "[]");
        let path = repo.write_document("sequence.yaml", &control);
        let document = LoadedYamlDocument::load(&control, &path).expect("the control parses");
        let contract = discovered.schemas.prepare_yaml_contract(&document).expect("the schema loads")
            .expect("the sequence kind is registered");
        (path, contract)
    });
    let judge = |name: &str, items: &str| {
        let values = site.frontmatter.replace("ITEMS", items);
        if let Some((path, contract)) = &sequence_contract {
            let document = LoadedYamlDocument::load(&values, path).expect("the fixture parses");
            return contract.validate(&document).report;
        }
        judge_cancelled(
            &repo, &discovered, name, &values,
            include_str!("../../../registration/composition.yaml"),
            include_str!("../../../registration/inline-composition.yaml"),
        )
    };
    let StackSite { name: site_name, stack: base, .. } = site;
    for branch in ["then", "else"] {
        for (verb, item) in forbidden {
            let (items, below) = in_conditional(level, branch, item);
            let pointer = format!("{base}{below}");
            let found = problems(&judge(&format!("{verb}-{branch}"), &items));
            assert!(
                found.iter().any(|(path, _)| *path == pointer),
                "{site_name}: `{verb}` in a level-{level} `{branch}` is rejected at `{pointer}`: {found:?}"
            );
        }
        let (items, _) = in_conditional(level, branch, "stop");
        let report = judge(&format!("stop-{branch}"), &items);
        assert!(report.valid, "{site_name}: `stop` in a level-{level} `{branch}`: {:?}", problems(&report));
    }
    for (control, items) in [("stop", "[stop]"), ("empty", "[]")] {
        let report = judge(&format!("control-{control}"), items);
        assert!(report.valid, "{site_name}: `{items}` is valid: {:?}", problems(&report));
    }
}

/// One test per site and conditional level, each judging both branches.
macro_rules! cancelled_conditional_tests {
    ($($test:ident => ($site:expr, $level:expr, $forbidden:expr);)*) => {
        $(
            #[test]
            fn $test() {
                assert_cancelled_restricted_in_conditionals(&$site, $level, $forbidden);
            }
        )*
    };
}

cancelled_conditional_tests! {
    document_cancelled_rejects_forbidden_actions_in_level_1_conditionals =>
        (DOCUMENT_CANCELLED, 1, &FORBIDDEN_IN_CANCELLED);
    document_cancelled_rejects_forbidden_actions_in_level_2_conditionals =>
        (DOCUMENT_CANCELLED, 2, &FORBIDDEN_IN_CANCELLED);
    document_cancelled_rejects_forbidden_actions_in_level_3_conditionals =>
        (DOCUMENT_CANCELLED, 3, &FORBIDDEN_IN_CANCELLED);
    document_cancelled_rejects_forbidden_actions_in_level_4_conditionals =>
        (DOCUMENT_CANCELLED, 4, &FORBIDDEN_IN_CANCELLED);
    document_cancelled_rejects_forbidden_actions_in_level_5_conditionals =>
        (DOCUMENT_CANCELLED, PARSER_MAX_CONDITIONAL_DEPTH, &FORBIDDEN_IN_CANCELLED);
    task_cancelled_rejects_forbidden_actions_in_the_deepest_conditionals =>
        (TASK_CANCELLED, PARSER_MAX_CONDITIONAL_DEPTH, &FORBIDDEN_IN_CANCELLED);
    group_cancelled_rejects_forbidden_actions_in_the_deepest_conditionals =>
        (GROUP_CANCELLED, PARSER_MAX_CONDITIONAL_DEPTH, &FORBIDDEN_IN_CANCELLED);
    nested_task_cancelled_rejects_forbidden_actions_in_the_deepest_conditionals =>
        (TASK_2_CANCELLED, PARSER_MAX_CONDITIONAL_DEPTH, &FORBIDDEN_IN_CANCELLED);
    nested_group_cancelled_rejects_forbidden_actions_in_the_deepest_conditionals =>
        (GROUP_2_CANCELLED, PARSER_MAX_CONDITIONAL_DEPTH, &FORBIDDEN_IN_CANCELLED);
}

/// The schema encodes no conditional depth limit: a conditional one level
/// deeper than the parser accepts is schema-valid on a document and on a
/// nested container, while a forbidden action there is still a schema error,
/// and the lifecycle parser alone refuses the sixth level.
#[test]
fn cancelled_conditional_depth_is_the_parsers_alone_to_limit() {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let level = PARSER_MAX_CONDITIONAL_DEPTH + 1;
    let judge = |site: &StackSite, items: &str| {
        judge_cancelled(
            &repo, &discovered, "too-deep", &site.frontmatter.replace("ITEMS", items),
            include_str!("../../../registration/composition.yaml"),
            include_str!("../../../registration/inline-composition.yaml"),
        )
    };
    for site in [DOCUMENT_CANCELLED, TASK_2_CANCELLED] {
        let (items, _) = in_conditional(level, "then", "stop");
        let report = judge(&site, &items);
        assert!(report.valid, "{}: a level-{level} conditional is schema-valid: {:?}", site.name, problems(&report));
        let (items, below) = in_conditional(level, "else", "{ retry: 2 }");
        let pointer = format!("{}{below}", site.stack);
        let found = problems(&judge(&site, &items));
        assert!(
            found.iter().any(|(path, _)| *path == pointer),
            "{}: `retry` in a level-{level} `else` is rejected at `{pointer}`: {found:?}",
            site.name
        );
    }
    let path = repo.write_document("too-deep.md", &format!("---\ncancelled: {}\n---\n", in_conditional(level, "then", "stop").0));
    let markdown = Markdown::try_from(path.as_path()).expect("document loads");
    let error = parse_lifecycle_config(&frontmatter_json(&markdown), &path).expect_err("the parser refuses a sixth level");
    assert!(format!("{error}").contains("conditionals nest at most 5 levels"), "{error}");
}

/// A whole cancellation stack written as one dictionary, and a dictionary
/// `then`/`else` body at the deepest level, reject the same eight verbs.
#[test]
fn cancelled_dictionaries_reject_forbidden_actions() {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let judge = |name: &str, frontmatter: &str| {
        let path = repo.write_document(&format!("{name}.md"), &format!("---\n{CLAUDINE_SELECTOR}\n{frontmatter}\n---\n"));
        discovered
            .judge(
                &path,
                include_str!("../../../registration/composition.yaml"),
                include_str!("../../../registration/inline-composition.yaml"),
            )
            .expect("judged")
            .report
    };
    let deepest = PARSER_MAX_CONDITIONAL_DEPTH;
    for (verb, item) in FORBIDDEN_IN_CANCELLED {
        let found = problems(&judge(&format!("root-{verb}"), &format!("cancelled: {item}")));
        assert!(found.iter().any(|(path, _)| path == "/cancelled"), "root dictionary `{verb}`: {found:?}");
        for branch in ["then", "else"] {
            let (items, below) = in_conditional(deepest, branch, "stop");
            let items = items.replace("[stop]", item);
            let pointer = format!("/cancelled{}", below.trim_end_matches("/0"));
            let found = problems(&judge(&format!("body-{verb}-{branch}"), &format!("cancelled: {items}")));
            assert!(
                found.iter().any(|(path, _)| *path == pointer),
                "a level-{deepest} `{branch}` dictionary with `{verb}` is rejected at `{pointer}`: {found:?}"
            );
        }
    }
    let report = judge("root-control", "cancelled: { warn: cancelled, stop: null }");
    assert!(report.valid, "a dictionary of permitted verbs: {:?}", problems(&report));
}

/// Containers recurse, so a third-level container's `cancelled` stack is
/// typed like every other: a forbidden action there is a schema error at its
/// path.
#[test]
fn grandchild_cancelled_is_typed() {
    let repo = SchemaRepo::new(&shipped_bundle!());
    let discovered = repo.discover().expect("the shipped bundle loads");
    let text = "kind: sequence\nsequence:\n  - name: a\n    sequence:\n      - name: b\n        sequence:\n          - name: c\n            sequence: []\n            cancelled: [{ retry: 2 }]\n";
    let path = repo.write_document("grandchild.yaml", text);
    let report = crate::sequence_schema::yaml_contract(&discovered, &path, text).report;
    let found = problems(&report);
    assert!(
        found.iter().any(|(path, _)| path == "/sequence/0/sequence/0/sequence/0/cancelled/0"),
        "a grandchild's forbidden `cancelled` action is rejected at its path: {found:?}"
    );
}

// ── Single-action dictionaries (review 1, R1-F2) ───────────────────────────

/// The schema's and the lifecycle parser's verdicts on one frontmatter, with
/// the schema's problems.
struct SingleActionJudge {
    repo: SchemaRepo,
    discovered: Discovered,
}

impl SingleActionJudge {
    fn new() -> Self {
        let repo = SchemaRepo::new(&shipped_bundle!());
        let discovered = repo.discover().expect("the shipped bundle loads");
        Self { repo, discovered }
    }

    fn verdicts(&self, frontmatter: &str) -> (bool, Vec<(String, String)>, Result<(), String>) {
        let path = self.repo.write_document("single.md", &format!("---\n{CLAUDINE_SELECTOR}\n{frontmatter}\n---\n"));
        let judged = self
            .discovered
            .judge(&path, include_str!("../../../registration/composition.yaml"), include_str!("../../../registration/inline-composition.yaml"))
            .expect("judged");
        let markdown = Markdown::try_from(path.as_path()).expect("document loads");
        let parsed = parse_lifecycle_config(&frontmatter_json(&markdown), &path).map(|_| ()).map_err(|error| format!("{error} {error:?}"));
        (judged.report.valid, problems(&judged.report), parsed)
    }

    /// Both the schema and the parser accept `frontmatter`.
    fn assert_both_accept(&self, frontmatter: &str) {
        let (valid, found, parsed) = self.verdicts(frontmatter);
        assert!(valid, "the schema accepts `{frontmatter}`: {found:?}");
        assert!(parsed.is_ok(), "the parser accepts `{frontmatter}`: {parsed:?}");
    }

    /// Both reject `frontmatter`: the schema at or below `pointer`, the
    /// parser naming `needle`.
    fn assert_both_reject(&self, frontmatter: &str, pointer: &str, needle: &str) {
        let (valid, found, parsed) = self.verdicts(frontmatter);
        assert!(!valid, "the schema rejects `{frontmatter}`");
        assert!(
            found.iter().any(|(path, _)| path == pointer || path.starts_with(&format!("{pointer}/"))),
            "`{frontmatter}` is rejected at `{pointer}`: {found:?}"
        );
        let error = parsed.expect_err(&format!("the parser rejects `{frontmatter}`"));
        assert!(error.contains(needle), "`{frontmatter}`: `{needle}` in {error}");
    }
}

/// A single-action dictionary `body` as the root of `event`'s stack, as the
/// `then` body of a guarded item, and as its `else` body, with the instance
/// pointer of the dictionary in each.
fn single_action_positions(event: &str, body: &str) -> [(String, String); 3] {
    [
        (format!("{event}: {body}"), format!("/{event}")),
        (format!("{event}: [{{ when: \"fm.ready\", then: {body} }}]"), format!("/{event}/0/then")),
        (format!("{event}: [{{ when: \"fm.ready\", then: [{{ info: hi }}], else: {body} }}]"), format!("/{event}/0/else")),
    ]
}

/// Every event family accepts a single-action dictionary in long form at its
/// root and in both branches, as the lifecycle parser does (R1-F2.1–R1-F2.3),
/// and still refuses there what the family refuses as a list item.
#[test]
fn single_action_dictionaries_take_long_forms_at_every_stack_position() {
    let judge = SingleActionJudge::new();
    let ordinary = [
        "{ ensure_file: { file: notes.md } }",
        "{ say: { text: done } }",
        "{ shell: { command: \"git status\" } }",
        "{ error: { reason: failed } }",
    ];
    for event in ["start", "blocked", "success", "failure", "finalize"] {
        for body in ordinary {
            for (frontmatter, _) in single_action_positions(event, body) {
                judge.assert_both_accept(&frontmatter);
            }
        }
    }
    for body in ["{ info: { text: preparing } }", "{ ensure_file: { file: notes.md } }", "{ skip: { no_error: true } }"] {
        for (frontmatter, _) in single_action_positions("initialize", body) {
            judge.assert_both_accept(&frontmatter);
        }
    }
    for body in ["{ stop: { no_error: true } }", "{ shell: { command: \"git stash\" } }", "{ warn: { text: cancelled } }"] {
        for (frontmatter, _) in single_action_positions("cancelled", body) {
            judge.assert_both_accept(&frontmatter);
        }
    }

    // Event restrictions hold in the new form: no shell in `initialize`, no
    // recovery directive in `cancelled`.
    for (frontmatter, pointer) in single_action_positions("initialize", "{ shell: { command: ls } }") {
        judge.assert_both_reject(&frontmatter, &pointer, "shell");
    }
    for (frontmatter, pointer) in single_action_positions("cancelled", "{ retry: { max_attempts: 2 } }") {
        judge.assert_both_reject(&frontmatter, &pointer, "retry");
    }
}

/// Short dictionaries, one-element lists holding a long form, and bundles of
/// short forms keep passing (R1-F2.6); several verbs beside a long form keep
/// failing (R1-F2.7).
#[test]
fn single_action_controls_keep_their_verdicts() {
    let judge = SingleActionJudge::new();
    for event in ["initialize", "start", "blocked", "success", "failure", "cancelled", "finalize"] {
        judge.assert_both_accept(&format!("{event}: {{ info: hi }}"));
        judge.assert_both_accept(&format!("{event}: [{{ info: {{ text: hi }} }}]"));
        judge.assert_both_accept(&format!("{event}: {{ info: hi, warn: careful }}"));
    }
    judge.assert_both_accept("loop: { until: \"{{ true }}\", info: hi, warn: careful }");
    judge.assert_both_accept("loop: { until: \"{{ true }}\", gate: [{ ensure_file: { file: review.txt } }] }");

    for (frontmatter, pointer) in [
        ("start: { ensure_file: { file: a.md }, info: hi }", "/start"),
        ("start: { ensure_file: { file: a.md }, ensure_dir: { dir: logs } }", "/start"),
        ("start: { ensure_file: { file: a.md }, info: hi, no_error: true }", "/start"),
        ("start: [{ when: \"fm.ready\", ensure_file: { file: a.md }, info: hi }]", "/start/0"),
        ("start: [{ when: \"fm.ready\", then: { ensure_file: { file: a.md }, info: hi } }]", "/start/0/then"),
        ("loop: { until: \"{{ true }}\", ensure_file: { file: a.md }, info: hi }", "/loop"),
        ("loop: { until: \"{{ true }}\", ensure_file: { file: a.md }, ensure_dir: { dir: logs } }", "/loop"),
    ] {
        judge.assert_both_reject(frontmatter, pointer, "long form");
    }
}

/// `no_error` beside a single long form, and `when` beside one in a list
/// item, are the parser's single-action dictionaries too.
#[test]
fn single_action_dictionaries_take_their_sibling_keys() {
    let judge = SingleActionJudge::new();
    for frontmatter in [
        "start: { ensure_file: { file: notes.md }, no_error: true }",
        "success: [{ when: \"fm.ready\", then: { say: { text: done }, no_error: true } }]",
        "failure: [{ when: \"fm.ready\", ensure_file: { file: failure.md } }]",
        "failure: [{ when: \"fm.ready\", info: { text: failed }, no_error: true }]",
        "finalize: [{ no_error: true, shell: { command: \"git status\" } }]",
        "initialize: [{ when: \"fm.ready\", info: { text: ready } }]",
        "cancelled: [{ when: \"fm.ready\", stop: { no_error: true } }]",
    ] {
        judge.assert_both_accept(frontmatter);
    }
}

/// A loop's single loose verb takes its long form (R1-F2.4), and its gate is
/// an ordinary stack whose root and branch dictionaries take long forms
/// (R1-F2.5).
#[test]
fn loops_take_a_single_loose_long_form_and_gate_dictionaries() {
    let judge = SingleActionJudge::new();
    for frontmatter in [
        "loop: { until: \"{{ true }}\", ensure_file: { file: review.txt } }",
        "loop: { until: \"{{ true }}\", ensure_file: { file: review.txt }, no_error: true }",
        "loop: { while: \"iteration < 3\", action: increment(iteration), max: 3, on_rate_limit: pause, say: { text: next } }",
        "loop: { while: \"iteration < 3\", gate: { ensure_file: { file: pass.txt } } }",
        "loop: { while: \"iteration < 3\", gate: [{ when: \"iteration == 3\", then: { warn: { text: cap } }, else: { ensure_file: { file: pass.txt } } }] }",
    ] {
        judge.assert_both_accept(frontmatter);
    }
    judge.assert_both_reject(
        "loop: { until: \"{{ true }}\", gate: [stop], ensure_file: { file: review.txt } }",
        "/loop/ensure_file",
        "gate",
    );
}

/// The parser's placement and branch-shape rules at a dictionary, which
/// schema validation runs on the authored value too: `when` beside the
/// actions of a stack root or body; `no_error` written both beside and inside
/// a long form; and a guarded item holding no action.
#[test]
fn single_action_placement_rules_are_judged_alike_by_schema_and_parser() {
    let judge = SingleActionJudge::new();
    for (frontmatter, pointer, needle) in [
        ("start: { when: \"fm.ready\", info: hi }", "/start/when", "never carries `when`"),
        ("start: { when: \"fm.ready\", ensure_file: { file: a.md } }", "/start/when", "never carries `when`"),
        ("start: { ensure_file: { file: a.md, no_error: true }, no_error: true }", "/start/ensure_file/no_error", "both beside"),
        ("start: [{ when: \"fm.ready\", no_error: true }]", "/start/0", "needs `then` or sibling actions"),
    ] {
        judge.assert_both_reject(frontmatter, pointer, needle);
    }
}

/// The three event families, each with an event that uses it.
const FAMILY_EVENTS: [&str; 3] = ["start", "initialize", "cancelled"];

/// An authored `no_error` beside `then`, `false` included, is refused by
/// the schema as by the parser in every family's conditional
/// (`conditional`, `initialize-conditional`, `cancelled-conditional`); an
/// absent or `null` one passes both.
#[test]
fn an_authored_flag_beside_then_is_refused_in_every_family() {
    let judge = SingleActionJudge::new();
    for event in FAMILY_EVENTS {
        for flag in ["false", "true"] {
            let frontmatter = format!("{event}: [{{ when: \"fm.ready\", then: [stop], no_error: {flag} }}]");
            judge.assert_both_reject(&frontmatter, &format!("/{event}/0"), "cannot sit beside `then`/`else`");
        }
        let nested = format!("{event}: [{{ when: \"fm.ready\", then: [{{ when: \"fm.ready\", then: [stop], no_error: false }}] }}]");
        judge.assert_both_reject(&nested, &format!("/{event}/0/then/0"), "cannot sit beside `then`/`else`");
        judge.assert_both_accept(&format!("{event}: [{{ when: \"fm.ready\", then: [stop] }}]"));
        judge.assert_both_accept(&format!("{event}: [{{ when: \"fm.ready\", then: [stop], no_error: null }}]"));
    }
}

/// Two authored placements of one flag on `info` are refused by both in
/// every family, as a list item, a stack root, and a branch body; one
/// placement passes both.
#[test]
fn duplicate_flags_are_refused_in_every_family() {
    let judge = SingleActionJudge::new();
    for event in FAMILY_EVENTS {
        for (frontmatter, pointer) in [
            (format!("{event}: [{{ info: {{ text: hi, no_error: false }}, no_error: false }}]"), format!("/{event}/0/info/no_error")),
            (format!("{event}: {{ info: {{ text: hi, no_error: true }}, no_error: true }}"), format!("/{event}/info/no_error")),
            (
                format!("{event}: [{{ when: \"fm.ready\", then: {{ info: {{ text: hi, no_error: 'yes' }}, no_error: false }} }}]"),
                format!("/{event}/0/then/info/no_error"),
            ),
        ] {
            judge.assert_both_reject(&frontmatter, &pointer, "set both beside `info` and inside it");
        }
        judge.assert_both_accept(&format!("{event}: [{{ info: {{ text: hi }}, no_error: true }}]"));
        judge.assert_both_accept(&format!("{event}: [{{ info: {{ text: hi, no_error: true }} }}]"));
    }
}

/// A `when` with nothing to guard is refused by both in every family, with
/// or without a flag beside it.
#[test]
fn a_bare_when_is_refused_in_every_family() {
    let judge = SingleActionJudge::new();
    for event in FAMILY_EVENTS {
        judge.assert_both_reject(&format!("{event}: [{{ when: \"fm.ready\" }}]"), &format!("/{event}/0"), "needs `then` or sibling actions");
        judge.assert_both_reject(
            &format!("{event}: [{{ when: \"fm.ready\", then: [{{ when: \"fm.ready\" }}] }}]"),
            &format!("/{event}/0/then/0"),
            "needs `then` or sibling actions",
        );
        judge.assert_both_accept(&format!("{event}: [{{ when: \"fm.ready\", info: hi }}]"));
    }
}

/// A typed action's flag follows the flag rule in both checks: a number is
/// refused, at the flag, beside the action and inside its long form; text
/// that reads as a boolean passes.
#[test]
fn a_typed_actions_numeric_flag_is_refused_by_both() {
    let judge = SingleActionJudge::new();
    for (frontmatter, pointer) in [
        ("start: [{ info: { text: hi, no_error: 1 } }]", "/start/0/info"),
        ("start: [{ ensure_file: { file: a.md, no_error: 1 } }]", "/start/0/ensure_file"),
        ("start: [{ info: hi, no_error: 1 }]", "/start/0"),
        ("cancelled: [{ stop: { no_error: 1 } }]", "/cancelled/0/stop"),
    ] {
        judge.assert_both_reject(frontmatter, pointer, "no_error");
    }
    judge.assert_both_accept("start: [{ ensure_file: { file: a.md, no_error: 'yes' } }]");
    judge.assert_both_accept("start: [{ info: hi, no_error: 'no' }]");
}

/// A loop's loose verbs follow the bundle rules: a flag written beside and
/// inside its single long form is refused by both, and `set` takes no flag.
#[test]
fn a_loops_loose_verbs_follow_the_placement_rules() {
    let judge = SingleActionJudge::new();
    judge.assert_both_reject(
        "loop: { until: \"{{ true }}\", ensure_file: { file: review.txt, no_error: true }, no_error: true }",
        "/loop/ensure_file/no_error",
        "both beside",
    );
    judge.assert_both_reject("loop: { until: \"{{ true }}\", set: { done: true }, no_error: false }", "/loop/no_error", "does not apply to `set`");
    judge.assert_both_accept("loop: { until: \"{{ true }}\", set: { done: true } }");
    judge.assert_both_accept("loop: { until: \"{{ true }}\", ensure_file: { file: review.txt, no_error: true } }");
}


/// A conditional is a list item only: in every family, a stack root or a
/// `then`/`else` body written as a dictionary holding `then` is refused by
/// the schema as by the parser, whose message names the misplaced `when`.
#[test]
fn a_conditional_is_never_a_stack_dictionary() {
    let judge = SingleActionJudge::new();
    for event in ["initialize", "start", "finalize", "cancelled"] {
        for (frontmatter, pointer) in single_action_positions(event, "{ when: \"fm.ready\", then: [stop] }") {
            judge.assert_both_reject(&frontmatter, &pointer, "when");
        }
    }
    judge.assert_both_reject("loop: { until: \"{{ true }}\", gate: { when: \"fm.ready\", then: [stop] } }", "/loop", "when");
}

/// A single-action dictionary's long form is bound through the verb's
/// runtime registration like a list item's: `number`'s numeric recovery binds
/// a subject its types reject, and `length` refuses a boolean its types
/// accept, at the root, in a branch, and as a loop's loose verb. The parser
/// does not type-check literal operands, so it accepts all of them.
#[test]
fn single_action_long_forms_bind_through_the_registration() {
    let judge = SingleActionJudge::new();
    for frontmatter in [
        "start: { number: { x: pear, fallback: 7 } }",
        "success: [{ when: \"fm.ready\", then: { number: { x: pear, fallback: 7 } } }]",
        "loop: { until: \"{{ true }}\", number: { x: pear, fallback: 7 } }",
    ] {
        judge.assert_both_accept(frontmatter);
    }
    for (frontmatter, pointer) in [
        ("start: { length: { val: true } }", "/start/length/val"),
        ("success: [{ when: \"fm.ready\", then: [{ info: hi }], else: { length: { val: true } } }]", "/success/0/else/length/val"),
        ("loop: { until: \"{{ true }}\", length: { val: true } }", "/loop/length/val"),
    ] {
        let (valid, found, parsed) = judge.verdicts(frontmatter);
        assert!(!valid, "the registration refuses `{frontmatter}`");
        assert!(found.iter().any(|(path, _)| path == pointer), "`{frontmatter}` at `{pointer}`: {found:?}");
        assert!(parsed.is_ok(), "the parser accepts `{frontmatter}`: {parsed:?}");
    }
}

