//! The passive shipped-artifact corpus of
//! `2026-10-13-named-type-presence-and-local-names`.
//!
//! Every shipped schema artifact is walked recursively and classified: an
//! artifact is expected to load through the ordinary `$schema: ./file` path
//! unless [`EXCEPTIONS`] names it with a reason. An exception that no longer
//! matches its file (the file disappeared, gained content, or became
//! loadable) fails, so the list cannot rot. Inline `$schema` blocks in
//! shipped Markdown are parsed passively too, and those carrying named-type
//! references are resolved. The source-aware parsers of
//! `2026-10-25-schema-diagnostic-provenance` locate no failure in a valid
//! standalone artifact and return the source-free value for an inline one.
//! Every lowered artifact's local `$ref`s resolve in its root `$defs`, and a
//! loadable artifact that stores definitions resolves to the same bytes twice.
//!
//! The same walk accounts for the core types of `2026-10-16-core-schema-types`:
//! [`CORE_TYPE_USERS`] names every artifact declaring `unknown`/`any`, `null`,
//! `alphanumeric`, or `shell`, and no artifact may keep an `any(required)`
//! written to demand presence. The dialect trigger fixtures sit under
//! `tests/fixtures`, outside the walk, so they are named one by one.
//!
//! Passivity is observed, not assumed: the effect-engine and network-attempt
//! counters (`effects-instrumentation`) must not move; a parse is repeated
//! with the artifact's path moved into an empty directory and must give the
//! same result, so no neighboring file was consulted; and every input's bytes
//! and modification time are unchanged afterwards.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use biscuit_file::FileResolutionContext;
use darkmatter::markdown::{
    Markdown, compose::ComposeSource, schemas::{DarkmatterSchemas, resolve::{resolve_schema_with_roots, resolve_yaml_schema}},
};
use simplified_schema::triggers::{MatchExpr, PathSubject, parse_trigger_envelope_from_str};
use simplified_schema::resolve::ResolvedSchema;
use simplified_schema::{
    Constraint, NotSchemaReason, PropertyAtom, PropertyDef, SchemaDeclaration, SchemaError, SchemaShape, SimplifiedType,
    StandaloneSchemaDocument, StandaloneSchemaEnvelope, TypeExpr, locate_standalone_definition_failure, parse_property_definition,
    parse_schema_declaration, parse_schema_declaration_with_source, parse_standalone_schema_document,
};
use serde_yaml_ng::Value as YamlValue;

use crate::git_prefilter;

fn repo_root() -> PathBuf {
    biscuit_test_harness::manifest_dir!().join("../..")
}

/// How a shipped schema artifact is expected to behave. Unlisted artifacts are
/// [`Class::Loadable`], or [`Class::TypesOnly`] when their content is a
/// `types`-only tagged envelope.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Class {
    /// Parses as a standalone schema and resolves through `$schema: ./file`.
    Loadable,
    /// A `kind: schema` document with `types` and no `$schema`: a valid
    /// envelope that serves named-type imports, but never a `$schema` target.
    /// Derived from content, never listed in [`EXCEPTIONS`].
    TypesOnly,
    /// An empty file reserving a name.
    Placeholder,
    /// A YAML artifact that is not a schema document; any `$schema` it carries
    /// describes the artifact itself and must parse and resolve inline.
    NotASchema,
    /// Header keys beyond `kind`/`types` make the standalone loader reject the
    /// file, but every definition it carries parses passively.
    EnvelopeRejected,
    /// A definition does not parse; `error` is part of the expected message.
    Draft { error: &'static str },
    /// The standalone loader rejects the header and every definition parses,
    /// but the inline `$schema` names a type the document does not declare;
    /// `error` is part of the expected resolution message.
    Unresolved { error: &'static str },
    /// A `kind: schema-trigger` envelope: never a standalone schema, and its
    /// `$schema` payload parses and resolves inline from its own directory.
    Trigger,
    /// A built-in or host namespace (`kind: namespace-schema`), read only by
    /// the catalog it declares a global of. Its envelope parses as an
    /// ordinary tagged schema document, and its declarations parse and
    /// resolve inline from its own directory.
    GlobalCatalog,
    /// A `kind: yaml-schema` definition: the library admits it as a
    /// standalone envelope (against its own `yaml-schema.yaml`), it is never
    /// a trigger, and it is refused as a `$schema` target because it is
    /// selected by `kind`. Every definition it carries parses passively.
    YamlSchemaDefinition,
    /// A standalone `expression-schema` or `mutation-schema` document with
    /// private types. Schema resolution refuses both `$schema` targets and
    /// named-type imports from these catalogs.
    CallableCatalog,
}

struct Exception {
    /// The walked directory, repository-relative.
    dir: &'static str,
    /// The file, relative to `dir`.
    file: &'static str,
    class: Class,
    #[allow(dead_code, reason = "the reason is documentation for the reader")]
    reason: &'static str,
}

const fn exception(
    dir: &'static str,
    file: &'static str,
    class: Class,
    reason: &'static str,
) -> Exception {
    Exception {
        dir,
        file,
        class,
        reason,
    }
}

/// Every shipped schema artifact that does not load through `$schema: ./file`.
const EXCEPTIONS: &[Exception] = &[
    // claudine/schemas: a master sheet of provider research, still a draft:
    // its `$provider` header key is not part of the `kind: schema` envelope.
    exception(
        "claudine/schemas",
        "provider-research.yaml",
        Class::EnvelopeRejected,
        "a draft master sheet whose `$provider` header the envelope does not admit",
    ),
    // darkmatter/registration: the built-in globals, one namespace each; the
    // partials they import are libraries.
    exception(
        "darkmatter/registration",
        "fm.yaml",
        Class::GlobalCatalog,
        "the built-in `fm` namespace, read only by the built-in catalog",
    ),
    exception(
        "darkmatter/registration",
        "ctx.yaml",
        Class::GlobalCatalog,
        "the built-in `ctx` namespace, read only by the built-in catalog",
    ),
    exception(
        "darkmatter/registration",
        "current.yaml",
        Class::GlobalCatalog,
        "the built-in `current` namespace, read only by the built-in catalog",
    ),
    exception(
        "darkmatter/registration",
        "env.yaml",
        Class::GlobalCatalog,
        "the built-in `env` namespace, read only by the built-in catalog",
    ),
    exception(
        "darkmatter/registration",
        "err.yaml",
        Class::GlobalCatalog,
        "the built-in `err` namespace, read only by the built-in catalog",
    ),
    exception(
        "darkmatter/registration",
        "timing.yaml",
        Class::GlobalCatalog,
        "the built-in `timing` namespace, read only by the built-in catalog",
    ),
    exception(
        "darkmatter/schemas",
        "user-event-template.trigger.yaml",
        Class::Trigger,
        "the event-template authoring contract, applied by placement and match",
    ),
    // darkmatter/registration: Darkmatter's own shipped `kind: yaml-schema`
    // definition, shipped after the library's.
    exception(
        "darkmatter/registration",
        "list.yaml",
        Class::YamlSchemaDefinition,
        "the definition of a `kind: list` YAML file, applied by `kind`",
    ),
    // simplified-schema/schemas: the shipped `kind: yaml-schema` definitions
    // (the five envelope definitions and the trigger definition). The
    // library's corpus admits them; here Darkmatter's resolver must refuse
    // each as a `$schema` target, since a definition is selected by `kind`.
    exception(
        "simplified-schema/schemas",
        "schema.yaml",
        Class::YamlSchemaDefinition,
        "the definition of `kind: schema` documents, applied by `kind`",
    ),
    exception(
        "simplified-schema/schemas",
        "schema-trigger.yaml",
        Class::YamlSchemaDefinition,
        "the definition of `kind: schema-trigger` documents, applied by `kind`",
    ),
    exception(
        "simplified-schema/schemas",
        "namespace-schema.yaml",
        Class::YamlSchemaDefinition,
        "the definition of `kind: namespace-schema` documents, applied by `kind`",
    ),
    exception(
        "simplified-schema/schemas",
        "yaml-schema.yaml",
        Class::YamlSchemaDefinition,
        "the definition of `kind: yaml-schema` documents, applied by `kind`",
    ),
    exception(
        "simplified-schema/schemas",
        "expression-schema.yaml",
        Class::YamlSchemaDefinition,
        "the definition of `kind: expression-schema` callable catalogs, applied by `kind`",
    ),
    exception(
        "simplified-schema/schemas",
        "mutation-schema.yaml",
        Class::YamlSchemaDefinition,
        "the definition of `kind: mutation-schema` callable catalogs, applied by `kind`",
    ),
    exception(
        "darkmatter/registration",
        "partials/functions.yaml",
        Class::CallableCatalog,
        "the built-in expression-schema catalog",
    ),
    exception(
        "darkmatter/registration",
        "partials/mutations.yaml",
        Class::CallableCatalog,
        "the built-in mutation-schema catalog",
    ),
    exception(
        "darkmatter/registration",
        "partials/function-examples/as_line_separated.yaml",
        Class::NotASchema,
        "a `kind: example` artifact embedded by the expression-function catalog",
    ),
    exception(
        "darkmatter/registration",
        "partials/function-examples/as_ordered_list.yaml",
        Class::NotASchema,
        "a `kind: example` artifact embedded by the expression-function catalog",
    ),
    exception(
        "darkmatter/registration",
        "partials/function-examples/as_tsv.yaml",
        Class::NotASchema,
        "a `kind: example` artifact embedded by the expression-function catalog",
    ),
    exception(
        "darkmatter/registration",
        "partials/function-examples/as_unordered_list.yaml",
        Class::NotASchema,
        "a `kind: example` artifact embedded by the expression-function catalog",
    ),
    // claudine/registration
    exception(
        "claudine/registration",
        "composition.yaml",
        Class::Trigger,
        "Claudine's frontmatter catalog, applied by trigger",
    ),
    exception(
        "claudine/registration",
        "inline-composition.yaml",
        Class::Trigger,
        "inline-compose's document metadata, applied by trigger",
    ),
    exception(
        "claudine/registration",
        "sequence-document.yaml",
        Class::Trigger,
        "the sequence document's catalog, applied by trigger",
    ),
    exception(
        "claudine/registration",
        "task-document.yaml",
        Class::Trigger,
        "selects the task contract for Markdown frontmatter",
    ),
    exception(
        "claudine/registration",
        "group-document.yaml",
        Class::Trigger,
        "selects the group contract for Markdown frontmatter",
    ),
    exception(
        "claudine/registration",
        "group-catalog-document.yaml",
        Class::Trigger,
        "selects the group catalog contract for Markdown frontmatter",
    ),
    exception(
        "claudine/registration",
        "blast-radius.yaml",
        Class::Trigger,
        "types the `blast-radius` list additively, applied by trigger",
    ),
    exception(
        "claudine/registration",
        "current.yaml",
        Class::GlobalCatalog,
        "Claudine's extension of `current`, read only by its registered catalog",
    ),
    exception(
        "claudine/registration",
        "group.yaml",
        Class::GlobalCatalog,
        "Claudine's `group` host namespace, read only by its registered catalog",
    ),
    exception(
        "claudine/registration",
        "loop.yaml",
        Class::GlobalCatalog,
        "Claudine's `loop` host namespace, read only by its registered catalog",
    ),
    exception(
        "claudine/registration",
        "seq.yaml",
        Class::GlobalCatalog,
        "Claudine's `seq` host namespace, read only by its registered catalog",
    ),
    exception(
        "claudine/registration",
        "formal-sequence-file.yaml",
        Class::YamlSchemaDefinition,
        "the definition of a `kind: sequence` YAML file, applied by `kind`",
    ),
    exception(
        "claudine/registration",
        "task-file.yaml",
        Class::YamlSchemaDefinition,
        "the definition of a `kind: task` YAML file, applied by `kind`",
    ),
    exception(
        "claudine/registration",
        "group-file.yaml",
        Class::YamlSchemaDefinition,
        "the definition of a `kind: group` YAML file, applied by `kind`",
    ),
    exception(
        "claudine/registration",
        "group-catalog-file.yaml",
        Class::YamlSchemaDefinition,
        "the definition of a `kind: group-catalog` YAML file, applied by `kind`",
    ),
    // claudine/docs/schemas: design drafts, not loaded by any reader.
    exception(
        "claudine/docs/schemas",
        "claudine.yaml",
        Class::Placeholder,
        "draft placeholder",
    ),
    exception(
        "claudine/docs/schemas",
        "compose.yaml",
        Class::Placeholder,
        "draft placeholder",
    ),
    exception(
        "claudine/docs/schemas",
        "inline-compose.yaml",
        Class::Placeholder,
        "draft placeholder",
    ),
    exception(
        "claudine/docs/schemas",
        "partials/sequence.yaml",
        Class::Placeholder,
        "draft placeholder",
    ),
    exception(
        "claudine/docs/schemas",
        "partials/loop.yaml",
        Class::EnvelopeRejected,
        "draft spelling its catalog `typed:`",
    ),
    exception(
        "claudine/docs/schemas",
        "action.yaml",
        Class::Unresolved {
            error: "unknown named type `shell_command`",
        },
        "draft listing its types under `library:`, not `types:`",
    ),
    exception(
        "claudine/docs/schemas",
        "partials/flow-control.yaml",
        Class::Draft {
            error: "found `Ident(\"file\")`",
        },
        "draft function-signature syntax",
    ),
    exception(
        "claudine/docs/schemas",
        "partials/stack.yaml",
        Class::Draft {
            error: "expected a type name, found `LBracket`",
        },
        "spread syntax `[ ...stack_item[] ]`; also names the missing `shell@./shell.yaml`",
    ),
    exception(
        "claudine/docs/schemas",
        "partials/lifecycle.yaml",
        Class::Draft {
            error: "types: invalid SimplifiedSchema for property `<root>`: $schema must be a mapping or a sequence, got null",
        },
        "empty `types:`; the event placeholders are `unknown` and load",
    ),
];

/// Every shipped artifact (of any class whose definitions parse) that declares
/// one of the core types, with the canonical keywords it uses; `any` parses as
/// `unknown`. Native YAML null declarations parse as `null`.
const CORE_TYPE_USERS: &[(&str, &[&str])] = &[
    // Zero-argument verbs take `null` or an empty `unknown[]`, a generated
    // operand is `unknown` (or `null`) where its catalog parameter is, the
    // deprecated untyped verb values are `unknown`, and `shell` types the
    // shell command.
    ("darkmatter/registration/partials/lifecycle.yaml", &["null", "shell", "unknown"]),
    // The `blast-radius-report` type: a report's base has no commit on an unborn `HEAD`.
    ("darkmatter/registration/partials/functions.yaml", &["null"]),
    // The md profile's open keys and loose bodies.
    ("darkmatter/registration/partials/md-lifecycle.yaml", &["unknown"]),
    // A list's rows are open here; the list checker judges each one.
    ("darkmatter/registration/list.yaml", &["unknown"]),
    // A public error record admits any member before its code decides.
    ("darkmatter/registration/partials/user-event.yaml", &["unknown"]),
    // `cancelled-stop`'s short forms; the rest is referenced from Darkmatter.
    ("claudine/registration/action.yaml", &["null", "unknown"]),
    // Loose bodies and loop-action values.
    ("claudine/registration/lifecycle-events.yaml", &["unknown"]),
    // The `null`-typed Darkmatter event names.
    ("claudine/registration/shared.yaml", &["null"]),
    // Each inline arm types the other arm's key as `null`.
    ("claudine/registration/inline-composition.yaml", &["null"]),
    // The hash payload, which both metadata triggers import.
    ("claudine/registration/document.yaml", &["unknown"]),
    // The agent PID is `null` before a successful spawn.
    ("claudine/registration/current.yaml", &["null"]),
    // Step outputs, loop results, and leg payloads are any value.
    ("claudine/registration/group.yaml", &["unknown"]),
    ("claudine/registration/loop.yaml", &["unknown"]),
    ("claudine/registration/seq.yaml", &["unknown"]),
    // Markdown rows carry arbitrary authored state.
    ("claudine/registration/markdown-sequence-state.yaml", &["unknown"]),
    // The parser-checked task and step fields.
    ("claudine/registration/sequence.yaml", &["unknown"]),
    // `set_frontmatter.value` has a native null arm; the undefined actions are
    // `unknown` placeholders.
    (
        "claudine/docs/schemas/partials/side-effect.yaml",
        &["null", "unknown"],
    ),
    ("darkmatter/registration/partials/fm.yaml", &["unknown"]),
];

struct Artifact {
    dir: &'static str,
    /// Relative to `dir`, `/`-separated.
    file: String,
    path: PathBuf,
    source: String,
    class: Class,
}

impl Artifact {
    fn label(&self) -> String {
        format!("{}/{}", self.dir, self.file)
    }
}

/// Files below `dir` with extension `ext`, recursively and sorted. Build output,
/// dependencies, and fixture directories (`tests/fixtures`, a spike's `fixtures`)
/// are not shipped and are skipped.
fn files_below(dir: &Path, ext: &str) -> Vec<PathBuf> {
    typed_files_below(dir, ext).into_iter().map(|(path, _)| path).collect()
}

/// [`files_below`] with each file's no-follow type, as `DirEntry` reports it.
fn typed_files_below(dir: &Path, ext: &str) -> Vec<(PathBuf, fs::FileType)> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        let entries = fs::read_dir(&current)
            .unwrap_or_else(|error| panic!("{} is unreadable: {error}", current.display()));
        for entry in entries {
            let entry = entry.expect("directory entry");
            let path = entry.path();
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            if path.is_dir() {
                if !matches!(name, "fixtures" | "target" | "node_modules" | ".git") {
                    pending.push(path);
                }
            } else if path.extension().is_some_and(|extension| extension == ext) {
                found.push((path, entry.file_type().expect("file type")));
            }
        }
    }
    found.sort_by(|(a, _), (b, _)| a.cmp(b));
    found
}

fn relative(path: &Path, base: &Path) -> String {
    path.strip_prefix(base)
        .expect("walked below its base")
        .components()
        .map(|component| component.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Classifies every `.yaml` artifact below each group and fails when an
/// exception no longer names an existing file.
fn collect_artifacts(groups: &[(&'static str, PathBuf)]) -> Vec<Artifact> {
    let mut artifacts = Vec::new();
    for (dir, path) in groups {
        for file in files_below(path, "yaml") {
            let relative = relative(&file, path);
            let class = EXCEPTIONS
                .iter()
                .find(|exception| exception.dir == *dir && exception.file == relative)
                .map_or(Class::Loadable, |exception| exception.class);
            let source = fs::read_to_string(&file)
                .unwrap_or_else(|error| panic!("{} is unreadable: {error}", file.display()));
            let class = match class {
                Class::Loadable if is_types_only(&source, &file) => Class::TypesOnly,
                other => other,
            };
            artifacts.push(Artifact {
                dir,
                file: relative,
                path: file,
                source,
                class,
            });
        }
    }
    for exception in EXCEPTIONS {
        assert!(
            artifacts
                .iter()
                .any(|artifact| artifact.dir == exception.dir && artifact.file == exception.file),
            "allow-listed `{}/{}` no longer exists; remove its exception",
            exception.dir,
            exception.file,
        );
    }
    artifacts
}

/// Whether `source` is a recognized standalone envelope with no `$schema`.
fn is_types_only(source: &str, path: &Path) -> bool {
    matches!(parse_standalone_schema_document(source, path), Ok(Some(document)) if !document.exports_schema)
}

/// Asserts that a `types`-only schema file is refused as a `$schema` target
/// with the `TypesOnly` reason, and that each of its non-function named
/// types still imports through `Name@./file` and lowers. Returns the number
/// of imports resolved and whether any of them stores definitions.
fn assert_types_only_file(
    path: &Path,
    document: &YamlValue,
    context: &FileResolutionContext,
    label: &str,
) -> (usize, bool) {
    let dir = path.parent().expect("artifact directory");
    let file_name = path.file_name().and_then(|name| name.to_str()).expect("UTF-8 file name");
    let error = resolve_schema_with_roots(&serde_json::json!(format!("./{file_name}")), dir, &[], context)
        .expect_err(&format!("{label} is `types`-only and must never apply as a document schema"));
    assert!(
        matches!(error, SchemaError::NotASchemaDocument { reason: NotSchemaReason::TypesOnly, .. }),
        "{label}: {error}"
    );
    let types = yaml_key(document, "types")
        .and_then(YamlValue::as_mapping)
        .unwrap_or_else(|| panic!("{label} declares `types:`"));
    let mut imports = 0;
    let mut stores_definitions = false;
    for (name, value) in types {
        let name = name.as_str().expect("a type name");
        let definition = parse_property_definition(name, value)
            .unwrap_or_else(|error| panic!("{label} `{name}`: {error}"));
        if is_function_definition(&definition) {
            continue;
        }
        let import = serde_yaml_ng::from_str::<YamlValue>(&format!("probe: \"{name}@./{file_name}\""))
            .expect("YAML");
        let resolved = resolve_yaml_schema(&import, dir, context)
            .unwrap_or_else(|error| panic!("{label} `{name}` must import: {error}"));
        assert_lowered(&resolved, &format!("{label} `{name}`"));
        stores_definitions |= resolved.json_schema.get("$defs").is_some();
        imports += 1;
    }
    (imports, stores_definitions)
}

type Fingerprint = Vec<(PathBuf, Vec<u8>, Option<SystemTime>)>;

fn fingerprint<'a>(paths: impl IntoIterator<Item = &'a Path>) -> Fingerprint {
    paths
        .into_iter()
        .map(|path| {
            let bytes = fs::read(path).expect("fingerprinted input is readable");
            let modified = fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .ok();
            (path.to_path_buf(), bytes, modified)
        })
        .collect()
}

#[cfg(feature = "effects-instrumentation")]
fn effect_counters() -> (u64, u64) {
    (
        darkmatter::effects::engine_build_count(),
        darkmatter::effects::network_attempt_count(),
    )
}

#[cfg(not(feature = "effects-instrumentation"))]
fn effect_counters() -> (u64, u64) {
    (0, 0)
}

fn yaml_key<'a>(map: &'a YamlValue, key: &str) -> Option<&'a YamlValue> {
    map.as_mapping()?.get(YamlValue::String(key.into()))
}

/// Passively parses an artifact's `$schema` and `types` bodies: the whole body
/// through the declaration parser, and every non-`$` entry of a mapping (or of
/// each mapping arm of a root union) as a property definition. Returns the
/// parsed definitions, or every failure message.
fn parse_bodies(document: &YamlValue) -> Result<Vec<PropertyDef>, Vec<String>> {
    let mut definitions = Vec::new();
    let mut failures = Vec::new();
    for key in ["$schema", "types"] {
        let Some(body) = yaml_key(document, key) else {
            continue;
        };
        if let Err(error) = parse_schema_declaration(body) {
            failures.push(format!("{key}: {error}"));
        }
        let mappings: Vec<&serde_yaml_ng::Mapping> = match body {
            YamlValue::Mapping(map) => vec![map],
            YamlValue::Sequence(arms) => arms.iter().filter_map(YamlValue::as_mapping).collect(),
            _ => Vec::new(),
        };
        for map in mappings {
            for (name, value) in map {
                let Some(name) = name.as_str() else { continue };
                // A `removed(…)` key declaration belongs to its object, not
                // to a property definition.
                if name.starts_with('$') || value.as_str().is_some_and(|text| text.starts_with("removed(")) {
                    continue;
                }
                match parse_property_definition(name, value) {
                    Ok(definition) => definitions.push(definition),
                    Err(error) => failures.push(format!("{key}.{name}: {error}")),
                }
            }
        }
    }
    if failures.is_empty() {
        Ok(definitions)
    } else {
        Err(failures)
    }
}

/// The standalone parse of `source`, reduced to what must not depend on the
/// path: the parsed product, or the error message.
fn standalone_outcome(
    source: &str,
    path: &Path,
) -> Result<Option<StandaloneSchemaDocument>, String> {
    match parse_standalone_schema_document(source, path) {
        Ok(document) => Ok(document.map(|mut document| {
            document.path = PathBuf::new();
            document
        })),
        Err(SchemaError::SchemaDocument { message, .. }) => Err(message),
        Err(other) => Err(other.to_string()),
    }
}

/// Whether a catalog entry is a function: a `function(...)` type or a union
/// of them (an overload set).
fn is_function_definition(definition: &PropertyDef) -> bool {
    let is_function = |atom: &PropertyAtom| match &atom.ty {
        TypeExpr::Function(_) => true,
        TypeExpr::Union(arms) => arms.iter().all(|arm| matches!(arm.ty, TypeExpr::Function(_))),
        _ => false,
    };
    match definition {
        PropertyDef::Single(atom) => is_function(atom),
        PropertyDef::Union(atoms) => atoms.iter().all(is_function),
    }
}

/// Whether the artifact's own `types` mapping declares `name`.
fn declares_local_type(document: &YamlValue, name: &str) -> bool {
    yaml_key(document, "types")
        .and_then(YamlValue::as_mapping)
        .is_some_and(|types| types.contains_key(YamlValue::String(name.into())))
}

fn is_named_type_error(error: &SchemaError) -> bool {
    match error {
        SchemaError::UnknownNamedType { .. }
        | SchemaError::ConstraintConflict { .. }
        | SchemaError::UnionReference { .. } => true,
        SchemaError::ReferencedSchema { source, .. } => is_named_type_error(source),
        SchemaError::Aggregate { errors } => errors.iter().any(is_named_type_error),
        _ => false,
    }
}

fn assert_lowered(resolved: &ResolvedSchema, label: &str) {
    assert!(
        resolved.json_schema.is_object(),
        "{label} must lower to a JSON Schema object: {}",
        resolved.json_schema
    );
    assert_references_resolve(&resolved.json_schema, label);
}

/// Every local `$ref` of a lowered schema names an entry of its root
/// `$defs`, so each use of a stored definition, recursive or shared, reaches
/// its body. Data keywords are skipped: their values are never references.
fn assert_references_resolve(schema: &serde_json::Value, label: &str) {
    fn walk(node: &serde_json::Value, defs: Option<&serde_json::Map<String, serde_json::Value>>, label: &str) {
        match node {
            serde_json::Value::Object(map) => {
                if let Some(pointer) = map.get("$ref").and_then(serde_json::Value::as_str)
                    && let Some(key) = pointer.strip_prefix("#/$defs/")
                {
                    let key = key.replace("~1", "/").replace("~0", "~");
                    assert!(defs.is_some_and(|defs| defs.contains_key(&key)), "{label}: `{pointer}` must resolve");
                }
                for (key, value) in map {
                    if !matches!(key.as_str(), "const" | "default" | "examples" | "enum") && !key.starts_with("x-") {
                        walk(value, defs, label);
                    }
                }
            }
            serde_json::Value::Array(items) => items.iter().for_each(|item| walk(item, defs, label)),
            _ => {}
        }
    }
    walk(schema, schema.get("$defs").and_then(serde_json::Value::as_object), label);
}

/// The core types whose meaning or presence changed: `unknown` (alias `any`),
/// `null`, `alphanumeric`, and `shell`.
fn is_core_type(ty: SimplifiedType) -> bool {
    matches!(
        ty,
        SimplifiedType::Unknown
            | SimplifiedType::Null
            | SimplifiedType::Alphanumeric
            | SimplifiedType::Shell
    )
}

fn atom_core_types(atom: &PropertyAtom, found: &mut BTreeSet<&'static str>) {
    match &atom.ty {
        TypeExpr::Primitive(ty) if is_core_type(*ty) => {
            found.insert(ty.as_keyword());
        }
        TypeExpr::InlineObject(shape) => {
            for definition in shape.properties.values() {
                definition_core_types(definition, found);
            }
            for pattern in &shape.pattern_keys {
                definition_core_types(&pattern.def, found);
            }
        }
        TypeExpr::Union(arms) => {
            for arm in arms {
                atom_core_types(arm, found);
            }
        }
        _ => {}
    }
}

fn definition_core_types(definition: &PropertyDef, found: &mut BTreeSet<&'static str>) {
    match definition {
        PropertyDef::Single(atom) => atom_core_types(atom, found),
        PropertyDef::Union(atoms) => {
            for atom in atoms {
                atom_core_types(atom, found);
            }
        }
    }
}

fn record_core_types(
    users: &mut BTreeMap<String, BTreeSet<&'static str>>,
    label: &str,
    definitions: &[PropertyDef],
) {
    let mut found = BTreeSet::new();
    for definition in definitions {
        definition_core_types(definition, &mut found);
    }
    if !found.is_empty() {
        users.insert(label.to_string(), found);
    }
}

/// Every shipped schema artifact parses passively, or fails exactly as its
/// exception says. Parsing builds no effect engine, attempts no network
/// access, gives the same result from an empty directory, and mutates nothing.
#[test]
fn shipped_schema_artifacts_parse_passively() {
    let root = repo_root();
    let groups = [
        (
            "darkmatter/docs/schemas",
            root.join("darkmatter/docs/schemas"),
        ),
        ("darkmatter/schemas", root.join("darkmatter/schemas")),
        ("darkmatter/registration", root.join("darkmatter/registration")),
        ("simplified-schema/schemas", root.join("simplified-schema/schemas")),
        (
            "content-policy/schemas",
            root.join("content-policy/schemas"),
        ),
        ("schemas", root.join("schemas")),
        ("claudine/registration", root.join("claudine/registration")),
        ("claudine/schemas", root.join("claudine/schemas")),
        (".claudine/schemas", root.join(".claudine/schemas")),
        (
            "darkmatter/example-docs/schemas",
            root.join("darkmatter/example-docs/schemas"),
        ),
        ("claudine/docs/schemas", root.join("claudine/docs/schemas")),
    ];
    let artifacts = collect_artifacts(&groups);
    // A single top-level directory is too coarse for CI's test-input index, so
    // the repository-root schemas are also named file by file.
    for file in [
        "schemas/ci-evidence.yaml",
        "schemas/feature-review.yaml",
        "schemas/kind.yaml",
        "schemas/review-fix-cycle.yaml",
        "schemas/specification.yaml",
        "schemas/suggestion-review.yaml",
    ] {
        assert!(root.join(file).is_file(), "{file} is part of the corpus");
    }
    let before = fingerprint(artifacts.iter().map(|artifact| artifact.path.as_path()));
    let counters = effect_counters();
    let scratch = tempfile::tempdir().expect("scratch dir");
    let phantom_dir = scratch.path().join("empty");

    let mut definitions = 0usize;
    let mut loadable = 0usize;
    let mut core_type_users = BTreeMap::new();
    for artifact in &artifacts {
        let label = artifact.label();
        let document: YamlValue = serde_yaml_ng::from_str(&artifact.source)
            .unwrap_or_else(|error| panic!("{label} is not YAML: {error}"));
        let trigger = parse_trigger_envelope_from_str(&artifact.source);
        assert!(trigger.is_ok(), "{label}: trigger classification failed: {trigger:?}");
        let outcome = standalone_outcome(&artifact.source, &artifact.path);
        let phantom = phantom_dir.join(&artifact.file);
        assert_eq!(
            standalone_outcome(&artifact.source, &phantom),
            outcome,
            "{label}: the passive parse must not depend on files near the artifact",
        );
        let bodies = parse_bodies(&document);
        let located = locate_standalone_definition_failure(&artifact.source);
        match (&artifact.class, located) {
            (Class::Draft { error }, Some(failure)) => assert!(
                failure.error.to_string().contains(error),
                "{label}: expected a located failure containing `{error}`, got {failure}",
            ),
            (Class::Draft { .. }, None) => {}
            (_, Some(failure)) => panic!(
                "{label}: a shipped definition is located as invalid at {:?}: {failure}",
                failure.path,
            ),
            (_, None) => {}
        }
        match artifact.class {
            Class::Loadable | Class::TypesOnly => {
                assert!(
                    matches!(&outcome, Ok(Some(parsed)) if parsed.exports_schema == (artifact.class == Class::Loadable)),
                    "{label} must parse as a standalone schema; classify it in EXCEPTIONS if it is not one: {outcome:?}",
                );
                let parsed = bodies.unwrap_or_else(|failures| panic!("{label}: {failures:#?}"));
                definitions += parsed.len();
                record_core_types(&mut core_type_users, &label, &parsed);
                loadable += 1;
            }
            Class::CallableCatalog => {
                let Ok(Some(parsed_document)) = &outcome else {
                    panic!("{label} must parse as a standalone schema: {outcome:?}");
                };
                assert!(parsed_document.categories.is_some(), "{label} declares `categories:`");
                let parsed = bodies.unwrap_or_else(|failures| panic!("{label}: {failures:#?}"));
                assert!(
                    parsed.iter().any(is_function_definition),
                    "{label} holds no function type; reclassify it",
                );
                definitions += parsed.len();
                record_core_types(&mut core_type_users, &label, &parsed);
            }
            Class::Placeholder => {
                assert!(
                    artifact.source.trim().is_empty(),
                    "{label} is no longer an empty placeholder; reclassify it",
                );
                assert_eq!(outcome, Ok(None), "{label}");
            }
            Class::NotASchema => {
                assert_eq!(
                    outcome,
                    Ok(None),
                    "{label} is now claimed as a schema; reclassify it"
                );
                assert!(
                    matches!(parse_trigger_envelope_from_str(&artifact.source), Ok(None)),
                    "{label} is now claimed as a trigger; reclassify it",
                );
                let parsed = bodies.unwrap_or_else(|failures| panic!("{label}: {failures:#?}"));
                definitions += parsed.len();
                record_core_types(&mut core_type_users, &label, &parsed);
            }
            Class::YamlSchemaDefinition => {
                assert!(
                    matches!(&outcome, Ok(Some(parsed))
                        if parsed.exports_schema && parsed.envelope == StandaloneSchemaEnvelope::YamlSchema),
                    "{label} must be admitted as a `yaml-schema` envelope: {outcome:?}",
                );
                assert!(
                    matches!(parse_trigger_envelope_from_str(&artifact.source), Ok(None)),
                    "{label} is now claimed as a trigger; reclassify it",
                );
                let parsed = bodies.unwrap_or_else(|failures| panic!("{label}: {failures:#?}"));
                definitions += parsed.len();
                record_core_types(&mut core_type_users, &label, &parsed);
            }
            Class::EnvelopeRejected | Class::Unresolved { .. } => {
                let message =
                    outcome.expect_err(&format!("{label} now loads; remove its exception"));
                assert!(message.contains(" unexpected)"), "{label}: {message}");
                let parsed = bodies.unwrap_or_else(|failures| panic!("{label}: {failures:#?}"));
                definitions += parsed.len();
                record_core_types(&mut core_type_users, &label, &parsed);
            }
            Class::GlobalCatalog => {
                assert!(
                    matches!(&outcome, Ok(Some(parsed)) if parsed.exports_schema),
                    "{label} must parse as a tagged envelope with `$schema`: {outcome:?}"
                );
                let parsed = bodies.unwrap_or_else(|failures| panic!("{label}: {failures:#?}"));
                definitions += parsed.len();
                record_core_types(&mut core_type_users, &label, &parsed);
            }
            Class::Trigger => {
                assert_eq!(outcome, Ok(None), "{label} is a trigger, never a standalone schema");
                assert!(
                    matches!(parse_trigger_envelope_from_str(&artifact.source), Ok(Some(_))),
                    "{label} must parse as a trigger envelope",
                );
                let parsed = bodies.unwrap_or_else(|failures| panic!("{label}: {failures:#?}"));
                definitions += parsed.len();
                record_core_types(&mut core_type_users, &label, &parsed);
            }
            Class::Draft { error } => {
                let failures = bodies.expect_err(&format!("{label} now parses; reclassify it"));
                assert!(
                    failures.iter().any(|failure| failure.contains(error)),
                    "{label}: expected a failure containing `{error}`, got {failures:#?}",
                );
            }
        }
    }

    assert_eq!(
        effect_counters(),
        counters,
        "passive parsing must build no effect engine and attempt no network access"
    );
    assert!(!phantom_dir.exists(), "passive parsing must create nothing");
    assert!(
        before == fingerprint(artifacts.iter().map(|artifact| artifact.path.as_path())),
        "passive parsing must not modify any artifact",
    );
    let expected_users: BTreeMap<String, BTreeSet<&str>> = CORE_TYPE_USERS
        .iter()
        .map(|(label, keywords)| (label.to_string(), keywords.iter().copied().collect()))
        .collect();
    assert_eq!(
        core_type_users, expected_users,
        "the shipped artifacts declaring `unknown`/`any`, `null`, `alphanumeric`, or `shell` changed; update CORE_TYPE_USERS",
    );
    assert!(
        artifacts.len() >= 30,
        "the shipped artifact corpus shrank to {} files",
        artifacts.len()
    );
    assert!(
        loadable >= 10,
        "only {loadable} shipped artifacts are loadable"
    );
    assert!(
        definitions >= 120,
        "the shipped corpus shrank to {definitions} definitions"
    );
}

/// Every loadable shipped schema resolves through the ordinary
/// `$schema: ./file` path, with no unknown named type or constraint conflict,
/// and lowers to JSON Schema. Rejected envelopes still resolve their bodies
/// inline without a named-type error.
///
/// Runs over the artifacts `selected` picks, so that several tests can share
/// the corpus: resolving Claudine's schemas takes most of the time.
fn assert_resolve_and_lower(selected: impl Fn(&Artifact) -> bool) -> Tally {
    let root = repo_root();
    let groups = [
        (
            "darkmatter/docs/schemas",
            root.join("darkmatter/docs/schemas"),
        ),
        ("darkmatter/schemas", root.join("darkmatter/schemas")),
        ("darkmatter/registration", root.join("darkmatter/registration")),
        ("simplified-schema/schemas", root.join("simplified-schema/schemas")),
        (
            "content-policy/schemas",
            root.join("content-policy/schemas"),
        ),
        ("schemas", root.join("schemas")),
        ("claudine/registration", root.join("claudine/registration")),
        ("claudine/schemas", root.join("claudine/schemas")),
        (".claudine/schemas", root.join(".claudine/schemas")),
        (
            "darkmatter/example-docs/schemas",
            root.join("darkmatter/example-docs/schemas"),
        ),
        ("claudine/docs/schemas", root.join("claudine/docs/schemas")),
    ];
    let artifacts = collect_artifacts(&groups);
    for file in [
        "schemas/ci-evidence.yaml",
        "schemas/feature-review.yaml",
        "schemas/kind.yaml",
        "schemas/review-fix-cycle.yaml",
        "schemas/specification.yaml",
        "schemas/suggestion-review.yaml",
    ] {
        assert!(root.join(file).is_file(), "{file} is part of the corpus");
    }
    // Anchored in an empty directory: references resolve from each artifact's
    // own directory, never from the process directory.
    let scratch = tempfile::tempdir().expect("scratch dir");
    let context = FileResolutionContext::new(scratch.path());

    let mut resolved_files = 0usize;
    let mut types_only_files = 0usize;
    let mut with_definitions = 0usize;
    let mut inline_bodies = 0usize;
    for artifact in artifacts.iter().filter(|artifact| selected(artifact)) {
        let label = artifact.label();
        let dir = artifact.path.parent().expect("artifact directory");
        let reference = serde_json::json!(format!(
            "./{}",
            artifact
                .path
                .file_name()
                .and_then(|name| name.to_str())
                .expect("UTF-8 file name")
        ));
        let document: YamlValue = serde_yaml_ng::from_str(&artifact.source).expect("YAML");
        match artifact.class {
            Class::Loadable => {
                let resolved = resolve_schema_with_roots(&reference, dir, &[], &context)
                    .unwrap_or_else(|error| panic!("{label} must resolve: {error}"));
                assert!(
                    resolved.simplified.is_some(),
                    "{label} must resolve as a SimplifiedSchema"
                );
                assert_lowered(&resolved, &label);
                resolved_files += 1;
                if resolved.json_schema.get("$defs").is_some() {
                    let again = resolve_schema_with_roots(&reference, dir, &[], &context)
                        .unwrap_or_else(|error| panic!("{label} must resolve again: {error}"));
                    assert_eq!(
                        again.json_schema.to_string(),
                        resolved.json_schema.to_string(),
                        "{label}: stored definitions resolve to the same bytes"
                    );
                    with_definitions += 1;
                }
            }
            Class::TypesOnly => {
                let (imports, stores_definitions) =
                    assert_types_only_file(&artifact.path, &document, &context, &label);
                inline_bodies += imports;
                types_only_files += 1;
                with_definitions += usize::from(stores_definitions);
            }
            Class::Unresolved { error } => {
                let rejected = resolve_schema_with_roots(&reference, dir, &[], &context)
                    .expect_err(&format!("{label} now loads; remove its exception"));
                assert!(matches!(rejected, SchemaError::SchemaDocument { .. }), "{label}: {rejected}");
                let body = yaml_key(&document, "$schema").unwrap_or_else(|| panic!("{label} declares `$schema`"));
                let failure = resolve_yaml_schema(body, dir, &context)
                    .expect_err(&format!("{label} `$schema` now resolves; reclassify it"));
                assert!(failure.to_string().contains(error), "{label}: expected `{error}`, got {failure}");
                inline_bodies += 1;
            }
            Class::EnvelopeRejected | Class::NotASchema | Class::Trigger | Class::GlobalCatalog => {
                if artifact.class == Class::EnvelopeRejected {
                    let error = resolve_schema_with_roots(&reference, dir, &[], &context)
                        .expect_err(&format!("{label} now loads; remove its exception"));
                    assert!(
                        matches!(error, SchemaError::SchemaDocument { .. }),
                        "{label}: {error}"
                    );
                }
                for key in ["$schema", "types"] {
                    let Some(body) = yaml_key(&document, key) else {
                        continue;
                    };
                    match resolve_yaml_schema(body, dir, &context) {
                        Ok(resolved) => assert_lowered(&resolved, &format!("{label} `{key}`")),
                        // A trigger's `$schema` may name a type its own `types`
                        // declares, which resolving the body alone cannot see.
                        Err(SchemaError::UnknownNamedType { name, .. })
                            if key == "$schema" && declares_local_type(&document, &name) => {}
                        Err(error) => assert!(
                            !is_named_type_error(&error),
                            "{label} `{key}` resolved inline must not fail on a named type: {error}",
                        ),
                    }
                    inline_bodies += 1;
                }
            }
            Class::YamlSchemaDefinition => {
                let error = resolve_schema_with_roots(&reference, dir, &[], &context)
                    .expect_err(&format!("{label} is a `yaml-schema` and must never be a `$schema` target"));
                assert!(
                    matches!(error, SchemaError::NotASchemaDocument { reason: NotSchemaReason::SelectedByKind, .. }),
                    "{label}: {error}"
                );
            }
            Class::CallableCatalog => {
                // A callable catalog is private: never a document schema, and
                // none of its entries (helpers included) is an import source.
                let error = resolve_schema_with_roots(&reference, dir, &[], &context)
                    .expect_err(&format!("{label} must never apply as a document schema"));
                assert!(
                    matches!(error, SchemaError::NotASchemaDocument { reason: NotSchemaReason::CallableCatalog, .. }),
                    "{label} must be refused as a callable catalog: {error}"
                );
                let types = yaml_key(&document, "types")
                    .and_then(YamlValue::as_mapping)
                    .unwrap_or_else(|| panic!("{label} declares `types:`"));
                for (name, value) in types {
                    let name = name.as_str().expect("a type name");
                    let definition = parse_property_definition(name, value)
                        .unwrap_or_else(|error| panic!("{label} `{name}`: {error}"));
                    if is_function_definition(&definition) {
                        continue;
                    }
                    let import = serde_yaml_ng::from_str::<YamlValue>(&format!(
                        "probe: \"{name}@./{}\"",
                        artifact.path.file_name().and_then(|file| file.to_str()).expect("UTF-8 file name")
                    ))
                    .expect("YAML");
                    let error = resolve_yaml_schema(&import, dir, &context)
                        .expect_err(&format!("{label} `{name}` is a private helper"));
                    assert!(error.to_string().contains("callable catalog"), "{label} `{name}`: {error}");
                    inline_bodies += 1;
                }
            }
            Class::Placeholder | Class::Draft { .. } => {}
        }
    }
    Tally { resolved_files, types_only_files, with_definitions, inline_bodies }
}

/// How many artifacts and bodies of each kind [`assert_resolve_and_lower`] saw.
#[derive(Debug)]
struct Tally {
    resolved_files: usize,
    types_only_files: usize,
    with_definitions: usize,
    inline_bodies: usize,
}

fn is_claudine(artifact: &Artifact) -> bool {
    artifact.dir.starts_with("claudine/")
}

fn is_claudine_sequence(artifact: &Artifact) -> bool {
    artifact.label() == "claudine/registration/sequence.yaml"
}

#[test]
fn shipped_schemas_resolve_and_lower() {
    let tally = assert_resolve_and_lower(|artifact| !is_claudine(artifact));
    assert!(tally.resolved_files >= 5, "too few shipped schemas resolved: {tally:?}");
    // The global catalog's partials are `types`-only libraries: refused as a
    // `$schema` target, each of their types imported instead.
    assert!(tally.types_only_files >= 5, "too few `types`-only libraries: {tally:?}");
    assert!(tally.inline_bodies >= 9, "too few bodies resolved inline: {tally:?}");
}

#[test]
fn shipped_claudine_schemas_resolve_and_lower() {
    let tally = assert_resolve_and_lower(|artifact| is_claudine(artifact) && !is_claudine_sequence(artifact));
    assert!(tally.types_only_files >= 5, "too few `types`-only libraries: {tally:?}");
    // Claudine's lifecycle and sequence schemas store their repeated helpers
    // (as `types`-only libraries, through the imports of their types).
    assert!(tally.with_definitions >= 1, "no schema stores definitions: {tally:?}");
}

#[test]
fn the_shipped_claudine_sequence_schema_resolves_and_lowers() {
    let tally = assert_resolve_and_lower(is_claudine_sequence);
    assert_eq!((tally.types_only_files, tally.with_definitions), (1, 1), "{tally:?}");
}

#[test]
fn repository_kind_schema_validates_markdown_catalog_kinds() {
    let schema = repo_root().join("schemas/kind.yaml");
    let source = ComposeSource::File(schema.with_file_name("kind-validation.md"));
    let scratch = tempfile::tempdir().expect("isolated validation context");
    let context = FileResolutionContext::new(scratch.path()).without_home_dir();
    let api = DarkmatterSchemas::new(context);
    let validate = |kind: &str| {
        let document = Markdown::from(format!(
            "---\n$schema: ./kind.yaml\nkind: {kind}\n---\n# Catalog\n"
        ))
        .with_source(source.clone());
        api.validate(&document).expect("resolve the repository kind schema")
    };

    for kind in ["expression-schema", "mutation-schema"] {
        let report = validate(kind);
        assert!(report.valid && report.problems.is_empty(), "{kind}: {:?}", report.problems);
    }

    let report = validate("unsupported-catalog");
    assert!(!report.valid);
    let [problem] = report.problems.as_slice() else {
        panic!("expected one kind error: {:?}", report.problems);
    };
    assert_eq!(problem.path, "/kind");
    assert_eq!(problem.code, simplified_schema::ValidationProblemCode::ConstraintViolation);
    assert_eq!((problem.line, problem.column), (Some(3), Some(7)));
}

#[test]
fn review_fix_cycle_inputs_require_an_existing_specification_file() {
    let schema = include_str!("../../../../schemas/review-fix-cycle.yaml");
    let dir = tempfile::tempdir().expect("review workspace");
    fs::write(dir.path().join("review-fix-cycle.yaml"), schema).expect("write schema");
    for name in ["spec.md", "plan.md", "implementation-log.md"] {
        fs::write(dir.path().join(name), "# Fixture\n").expect("write referenced document");
    }
    let api = DarkmatterSchemas::new(FileResolutionContext::new(dir.path()).without_home_dir());
    let validate = |fields: &str| {
        let document = Markdown::from(format!("---\n$schema: ./review-fix-cycle.yaml\n{fields}---\n# Review\n"))
            .with_source(ComposeSource::File(dir.path().join("review.md")));
        api.validate(&document).expect("validate against the review schema")
    };
    let rejected_at = |fields: &str, path: &str| {
        let report = validate(fields);
        assert!(!report.valid, "{fields:?} must be rejected");
        assert!(
            report.problems.iter().any(|problem| problem.path == path),
            "{fields:?}: expected a problem at {path}: {:?}",
            report.problems
        );
    };

    for spec in ["spec.md", "./spec.md"] {
        let report = validate(&format!("spec: {spec}\n"));
        assert!(report.valid, "{spec}: {:?}", report.problems);
    }
    // An existing file outside `match(**/*spec*.md)` is refused, not only
    // left out of completion.
    rejected_at("spec: ./plan.md\n", "/spec");
    rejected_at("spec: ./missing-spec.md\n", "/spec");
    let missing = validate("plan: ./plan.md\n");
    assert!(!missing.valid, "spec is required");
    assert!(
        missing.problems.iter().any(|problem| problem.property.as_deref() == Some("spec")),
        "{:?}",
        missing.problems
    );

    for key in ["plan", "implementation-log"] {
        for value in ["", " null", " \"\"", " ./plan.md"] {
            let report = validate(&format!("spec: ./spec.md\n{key}:{value}\n"));
            assert!(report.valid, "{key}:{value:?}: {:?}", report.problems);
        }
        rejected_at(&format!("spec: ./spec.md\n{key}: [./plan.md]\n"), &format!("/{key}"));
    }
}

#[test]
fn specification_schema_validates_its_imported_cycle_fields() {
    let dir = tempfile::tempdir().expect("specification workspace");
    fs::write(
        dir.path().join("review-fix-cycle.yaml"),
        include_str!("../../../../schemas/review-fix-cycle.yaml"),
    )
    .expect("write cycle schema");
    fs::write(
        dir.path().join("specification.yaml"),
        include_str!("../../../../schemas/specification.yaml"),
    )
    .expect("write specification schema");
    let api = DarkmatterSchemas::new(FileResolutionContext::new(dir.path()).without_home_dir());
    let validate = |fields: &str| {
        let document = Markdown::from(format!("---\n$schema: ./specification.yaml\n{fields}---\n# Spec\n"))
            .with_source(ComposeSource::File(dir.path().join("spec.md")));
        api.validate(&document).expect("validate against the specification schema")
    };
    let good = "\
cycle-verdict: extend
blast-radius:
    packages: [darkmatter]
pipeline:
    name: schemas
";
    let report = validate(good);
    assert!(report.valid, "{:?}", report.problems);

    for (bad, path) in [
        (good.replace("extend", "maybe"), "/cycle-verdict"),
        (good.replace("[darkmatter]", "{package: darkmatter}"), "/blast-radius/packages"),
        (good.replace("name: schemas", "next: other"), "/pipeline"),
    ] {
        let report = validate(&bad);
        assert!(!report.valid, "{bad:?} must be rejected");
        let problem = report
            .problems
            .iter()
            .find(|problem| problem.path.starts_with(path))
            .unwrap_or_else(|| panic!("{bad:?}: expected a problem at {path}: {:?}", report.problems));
        assert!(problem.line.is_some(), "{bad:?}: the problem is located: {problem:?}");
    }
}

struct InlineSchema {
    label: String,
    path: PathBuf,
    declaration: YamlValue,
    /// The authored `$schema` value, laid out for the source-aware parser;
    /// `None` when the key is not written as a plain column-0 `$schema:`.
    authored: Option<String>,
}

/// The authored text of the column-0 `$schema:` entry's value in
/// `frontmatter`, in the form the source-aware parser requires: a value on
/// the key's line keeps its column (the key is blanked to spaces), a block
/// value starts at its first line, and the value runs to the next column-0
/// entry.
fn authored_schema_value(frontmatter: &str) -> Option<String> {
    let mut lines = frontmatter.split_inclusive('\n');
    let first = lines.find(|line| line.starts_with("$schema:"))?;
    let rest = &first["$schema:".len()..];
    let mut authored = if rest.trim().is_empty() {
        String::new()
    } else {
        format!("{}{rest}", " ".repeat("$schema:".len()))
    };
    for line in lines {
        let continues = line.trim().is_empty()
            || line.starts_with([' ', '\t'])
            || line.starts_with("- ")
            || line.trim_end() == "-";
        if !continues {
            break;
        }
        authored.push_str(line);
    }
    let trimmed = authored.trim_end().len();
    authored.truncate(trimmed);
    authored.push('\n');
    Some(authored)
}

/// The `$schema` value of every Markdown file below `dirs` whose frontmatter
/// declares one. A regular file Git reports free of the `$schema` needle is
/// never opened (a link always is), and a frontmatter without it is never YAML-decoded.
fn inline_schemas(root: &Path, dirs: &[PathBuf]) -> Vec<InlineSchema> {
    let pathspecs: Vec<String> = dirs
        .iter()
        .map(|dir| format!(":(glob){}/**/*.md", relative(dir, root)))
        .collect();
    let pathspecs: Vec<&str> = pathspecs.iter().map(String::as_str).collect();
    let skippable = git_prefilter::clean_tracked_files_without(root, &["$schema"], &pathspecs);
    let mut found = Vec::new();
    for dir in dirs {
        for (path, kind) in typed_files_below(dir, "md") {
            let label = relative(&path, root);
            if skippable.skips(&label, kind) {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else {
                continue;
            };
            let Some(frontmatter_text) = text
                .strip_prefix("---\n")
                .and_then(|rest| rest.find("\n---").map(|end| &rest[..end]))
            else {
                continue;
            };
            if !frontmatter_text.contains("$schema") {
                continue;
            }
            let Ok(frontmatter) = serde_yaml_ng::from_str::<YamlValue>(frontmatter_text) else {
                continue;
            };
            let Some(declaration) = yaml_key(&frontmatter, "$schema") else {
                continue;
            };
            found.push(InlineSchema {
                label,
                declaration: declaration.clone(),
                authored: authored_schema_value(frontmatter_text),
                path,
            });
        }
    }
    found
}

fn has_named_reference(declaration: &SchemaDeclaration) -> bool {
    matches!(declaration, SchemaDeclaration::Schema(_))
        && format!("{declaration:?}").contains("Imported {")
}

/// One slice of the inline-schema scope: every shipped documentation tree,
/// and the darkmatter, claudine, and messenger planning trees (where every
/// inline named-type reference lives). The internal `prompts/` folders and
/// fixture directories are outside the scope.
///
/// Each group is checked by one test in each of the
/// `shipped_markdown_inline_schemas_parse_passively` and
/// `shipped_markdown_named_type_references_resolve` modules, so nextest
/// spreads the walk of about 3,800 documents, and the opening and frontmatter
/// decoding of the third that Git does not rule out, over separate processes;
/// done in one process without Git's answer, each took over 6 s on native
/// Windows. [`inline_groups_cover_the_scope_once`] holds the groups to the
/// scope and the floors to the corpus-wide minimums.
struct InlineGroup {
    name: &'static str,
    /// Repository-relative directories, as the group's tests join them.
    dirs: &'static [&'static str],
    /// Minimum inline schemas found, and minimum parsed source-aware.
    min_schemas: usize,
    /// Minimum schemas with named-type references resolved.
    min_resolved: usize,
}

/// The whole scope, in the order the groups split it.
const INLINE_SCOPE: [&str; 16] = [
    "darkmatter/docs",
    "darkmatter/example-docs",
    "content-policy/docs",
    "biscuit-terminal/docs",
    "biscuit-file/docs",
    "sniff/docs",
    "homelab/docs",
    "docs/topics",
    "docs/cicd",
    "claudine/docs",
    ".claude/skills",
    "darkmatter/features",
    "darkmatter/fixes",
    "messenger/features",
    "claudine/features",
    "claudine/fixes",
];

/// Corpus-wide minimums the group floors must add up to.
const MIN_INLINE_SCHEMAS: usize = 500;
const MIN_NAMED_RESOLVED: usize = 4;

const INLINE_GROUPS: &[InlineGroup] = &[
    InlineGroup {
        name: "package_docs",
        dirs: &[
            "darkmatter/docs",
            "darkmatter/example-docs",
            "content-policy/docs",
            "biscuit-terminal/docs",
            "biscuit-file/docs",
            "sniff/docs",
            "homelab/docs",
            "docs/topics",
            "docs/cicd",
        ],
        min_schemas: 25,
        min_resolved: 1,
    },
    InlineGroup {
        name: "claudine_docs",
        dirs: &["claudine/docs"],
        min_schemas: 127,
        min_resolved: 0,
    },
    InlineGroup {
        name: "skills",
        dirs: &[".claude/skills"],
        // The skills' own frontmatter declares no `$schema`; those found here
        // are reached through symlinks into `claudine/docs`, which a checkout
        // without symlinks (native Windows) holds as plain files.
        min_schemas: 0,
        min_resolved: 0,
    },
    InlineGroup {
        name: "darkmatter_features",
        dirs: &["darkmatter/features"],
        min_schemas: 103,
        min_resolved: 0,
    },
    InlineGroup {
        name: "darkmatter_fixes_and_messenger_features",
        dirs: &["darkmatter/fixes", "messenger/features"],
        min_schemas: 82,
        min_resolved: 3,
    },
    InlineGroup {
        name: "claudine_features",
        dirs: &["claudine/features"],
        min_schemas: 87,
        min_resolved: 0,
    },
    InlineGroup {
        name: "claudine_fixes",
        dirs: &["claudine/fixes"],
        min_schemas: 76,
        min_resolved: 0,
    },
];

/// The group `name`, after checking that its test joined exactly the group's
/// directories onto `root`.
fn inline_group(root: &Path, name: &str, dirs: &[PathBuf]) -> &'static InlineGroup {
    let group = INLINE_GROUPS
        .iter()
        .find(|group| group.name == name)
        .unwrap_or_else(|| panic!("no inline group `{name}`"));
    let joined: Vec<String> = dirs.iter().map(|dir| relative(dir, root)).collect();
    assert_eq!(joined, group.dirs, "the `{name}` test must join exactly its group's directories");
    group
}

/// Every group is checked by one test in each module, the groups split
/// [`INLINE_SCOPE`] once and in order, and their floors add up to the
/// corpus-wide minimums.
#[test]
fn inline_groups_cover_the_scope_once() {
    let source = include_str!("shipped_schema_corpus.rs");
    for group in INLINE_GROUPS {
        let test = format!("    fn {}() {{", group.name);
        assert_eq!(
            source.matches(&test).count(),
            2,
            "group `{}` needs one test in each inline-schema module",
            group.name
        );
    }
    let split: Vec<&str> = INLINE_GROUPS.iter().flat_map(|group| group.dirs.iter().copied()).collect();
    assert_eq!(split, INLINE_SCOPE, "the groups must split the scope once, in order");
    assert!(INLINE_GROUPS.iter().map(|group| group.min_schemas).sum::<usize>() >= MIN_INLINE_SCHEMAS);
    assert!(INLINE_GROUPS.iter().map(|group| group.min_resolved).sum::<usize>() >= MIN_NAMED_RESOLVED);
}

/// Every inline `$schema` in the group's directories parses passively, and the
/// source-aware declaration parser returns the same declaration or the same
/// error. Each `named` label must parse with a named-type reference; each
/// `expected_failures` label must fail with an error containing its fragment.
/// The test passes the labels so that CI's test-input index ties each file to
/// that test alone.
fn assert_inline_schemas_parse_passively(
    root: &Path,
    group: &InlineGroup,
    dirs: &[PathBuf],
    named_labels: &[&str],
    expected_failures: &[(&str, &str)],
) {
    let schemas = inline_schemas(root, dirs);
    let before = fingerprint(schemas.iter().map(|schema| schema.path.as_path()));
    let counters = effect_counters();

    let mut named = Vec::new();
    let mut failed = Vec::new();
    let mut source_aware = 0usize;
    for schema in &schemas {
        let parsed = parse_schema_declaration(&schema.declaration);
        // The source-aware parser keeps the source-free value, and on failure
        // its semantic error.
        if let Some(authored) = &schema.authored {
            source_aware += 1;
            match (
                &parsed,
                parse_schema_declaration_with_source(&schema.declaration, authored, 0),
            ) {
                (Ok(declaration), Ok(aware)) => assert_eq!(
                    &aware.value, declaration,
                    "{}: the source-aware parse changed the declaration",
                    schema.label
                ),
                (Err(error), Err(failure)) => assert_eq!(
                    failure.error.to_string(),
                    error.to_string(),
                    "{}: the source-aware parse changed the error",
                    schema.label
                ),
                (parsed, aware) => panic!(
                    "{}: the source-free parse gave {parsed:?} but the source-aware parse gave {:?}",
                    schema.label,
                    aware.map(|aware| aware.value),
                ),
            }
        }
        match parsed {
            Ok(declaration) => {
                if has_named_reference(&declaration) {
                    named.push(schema.label.as_str());
                }
            }
            Err(error) => {
                let expected = expected_failures
                    .iter()
                    .find(|(label, _)| *label == schema.label)
                    .unwrap_or_else(|| {
                        panic!("{} does not parse passively: {error}", schema.label)
                    });
                assert!(
                    error.to_string().contains(expected.1),
                    "{}: {error}",
                    schema.label
                );
                failed.push(schema.label.as_str());
            }
        }
    }

    assert_eq!(
        effect_counters(),
        counters,
        "passive parsing must build no effect engine and attempt no network access"
    );
    assert!(
        before == fingerprint(schemas.iter().map(|schema| schema.path.as_path())),
        "passive parsing must not modify any document",
    );
    let expected_failed: Vec<&str> = expected_failures.iter().map(|(label, _)| *label).collect();
    assert_eq!(
        failed, expected_failed,
        "an expected failure now parses; remove it"
    );
    for label in named_labels {
        assert!(
            named.contains(label),
            "{label} must parse with a named-type reference; found {named:#?}"
        );
    }
    assert!(
        schemas.len() >= group.min_schemas,
        "the `{}` inline-schema corpus shrank to {}",
        group.name,
        schemas.len()
    );
    assert!(
        source_aware >= group.min_schemas,
        "only {source_aware} `{}` inline schemas were parsed source-aware",
        group.name
    );
}

/// Every inline `$schema` in shipped documentation and planning trees parses
/// passively ([`assert_inline_schemas_parse_passively`]), one test per
/// [`InlineGroup`].
mod shipped_markdown_inline_schemas_parse_passively {
    use super::*;

    #[test]
    fn package_docs() {
        let root = repo_root();
        let dirs = [
            root.join("darkmatter/docs"),
            root.join("darkmatter/example-docs"),
            root.join("content-policy/docs"),
            root.join("biscuit-terminal/docs"),
            root.join("biscuit-file/docs"),
            root.join("sniff/docs"),
            root.join("homelab/docs"),
            root.join("docs/topics"),
            root.join("docs/cicd"),
        ];
        let group = inline_group(&root, "package_docs", &dirs);
        assert_inline_schemas_parse_passively(
            &root,
            group,
            &dirs,
            &["darkmatter/docs/research/parsing/_fleet_future.md"],
            &[],
        );
    }

    #[test]
    fn claudine_docs() {
        let root = repo_root();
        let dirs = [root.join("claudine/docs")];
        assert_inline_schemas_parse_passively(&root, inline_group(&root, "claudine_docs", &dirs), &dirs, &[], &[]);
    }

    #[test]
    fn skills() {
        let root = repo_root();
        let dirs = [root.join(".claude/skills")];
        assert_inline_schemas_parse_passively(&root, inline_group(&root, "skills", &dirs), &dirs, &[], &[]);
    }

    #[test]
    fn darkmatter_features() {
        let root = repo_root();
        let dirs = [root.join("darkmatter/features")];
        assert_inline_schemas_parse_passively(&root, inline_group(&root, "darkmatter_features", &dirs), &dirs, &[], &[]);
    }

    #[test]
    fn darkmatter_fixes_and_messenger_features() {
        let root = repo_root();
        let dirs = [root.join("darkmatter/fixes"), root.join("messenger/features")];
        let group = inline_group(&root, "darkmatter_fixes_and_messenger_features", &dirs);
        let named = [
            "messenger/features/2026-09-17-research-metadata-pipeline/spikes/schema-pilots/probes/p14_multiline_import.md",
            "messenger/features/2026-09-17-research-metadata-pipeline/spikes/schema-pilots/probes/p15_one_line.md",
            "messenger/features/2026-09-17-research-metadata-pipeline/spikes/schema-pilots/probes/p15_single_quoted.md",
        ];
        // A spike probe recording that an unquoted parenthesized pattern does
        // not parse.
        let expected_failures = [(
            "messenger/features/2026-09-17-research-metadata-pipeline/spikes/schema-pilots/probes/p12_pattern_parens.md",
            "expected `,` or `)` in argument list",
        )];
        assert_inline_schemas_parse_passively(&root, group, &dirs, &named, &expected_failures);
    }

    #[test]
    fn claudine_features() {
        let root = repo_root();
        let dirs = [root.join("claudine/features")];
        assert_inline_schemas_parse_passively(&root, inline_group(&root, "claudine_features", &dirs), &dirs, &[], &[]);
    }

    #[test]
    fn claudine_fixes() {
        let root = repo_root();
        let dirs = [root.join("claudine/fixes")];
        assert_inline_schemas_parse_passively(&root, inline_group(&root, "claudine_fixes", &dirs), &dirs, &[], &[]);
    }
}

/// Every inline `$schema` in the group's directories carrying a named-type
/// reference resolves without a constraint conflict. The only unknown name is
/// `_fleet_future.md`'s bare `crate`, which that document defines under
/// `$types:` rather than in its `$schema`; its test passes that label as
/// `fleet_future`.
fn assert_named_type_references_resolve(root: &Path, group: &InlineGroup, dirs: &[PathBuf], fleet_future: Option<&str>) {
    let scratch = tempfile::tempdir().expect("scratch dir");
    let context = FileResolutionContext::new(scratch.path());

    let mut resolved = 0usize;
    for schema in inline_schemas(root, dirs) {
        let Ok(declaration) = parse_schema_declaration(&schema.declaration) else {
            continue;
        };
        if !has_named_reference(&declaration) {
            continue;
        }
        let dir = schema.path.parent().expect("document directory");
        let outcome = resolve_yaml_schema(&schema.declaration, dir, &context);
        if Some(schema.label.as_str()) == fleet_future {
            match outcome {
                Err(SchemaError::UnknownNamedType { name, .. }) => assert_eq!(name, "crate"),
                other => panic!("{} must report the unknown `crate`: {other:?}", schema.label),
            }
        } else {
            match outcome {
                Ok(resolved) => assert_lowered(&resolved, &schema.label),
                Err(error) => assert!(
                    !is_named_type_error(&error),
                    "{} must not fail on a named type: {error}",
                    schema.label
                ),
            }
        }
        resolved += 1;
    }
    assert!(
        resolved >= group.min_resolved,
        "only {resolved} `{}` inline schemas carry named-type references",
        group.name
    );
}

/// Every shipped inline `$schema` carrying a named-type reference resolves
/// ([`assert_named_type_references_resolve`]), one test per [`InlineGroup`].
mod shipped_markdown_named_type_references_resolve {
    use super::*;

    #[test]
    fn package_docs() {
        let root = repo_root();
        let dirs = [
            root.join("darkmatter/docs"),
            root.join("darkmatter/example-docs"),
            root.join("content-policy/docs"),
            root.join("biscuit-terminal/docs"),
            root.join("biscuit-file/docs"),
            root.join("sniff/docs"),
            root.join("homelab/docs"),
            root.join("docs/topics"),
            root.join("docs/cicd"),
        ];
        let group = inline_group(&root, "package_docs", &dirs);
        let fleet_future = "darkmatter/docs/research/parsing/_fleet_future.md";
        assert_named_type_references_resolve(&root, group, &dirs, Some(fleet_future));
    }

    #[test]
    fn claudine_docs() {
        let root = repo_root();
        let dirs = [root.join("claudine/docs")];
        assert_named_type_references_resolve(&root, inline_group(&root, "claudine_docs", &dirs), &dirs, None);
    }

    #[test]
    fn skills() {
        let root = repo_root();
        let dirs = [root.join(".claude/skills")];
        assert_named_type_references_resolve(&root, inline_group(&root, "skills", &dirs), &dirs, None);
    }

    #[test]
    fn darkmatter_features() {
        let root = repo_root();
        let dirs = [root.join("darkmatter/features")];
        assert_named_type_references_resolve(&root, inline_group(&root, "darkmatter_features", &dirs), &dirs, None);
    }

    #[test]
    fn darkmatter_fixes_and_messenger_features() {
        let root = repo_root();
        let dirs = [root.join("darkmatter/fixes"), root.join("messenger/features")];
        let group = inline_group(&root, "darkmatter_fixes_and_messenger_features", &dirs);
        assert_named_type_references_resolve(&root, group, &dirs, None);
    }

    #[test]
    fn claudine_features() {
        let root = repo_root();
        let dirs = [root.join("claudine/features")];
        assert_named_type_references_resolve(&root, inline_group(&root, "claudine_features", &dirs), &dirs, None);
    }

    #[test]
    fn claudine_fixes() {
        let root = repo_root();
        let dirs = [root.join("claudine/fixes")];
        assert_named_type_references_resolve(&root, inline_group(&root, "claudine_fixes", &dirs), &dirs, None);
    }
}

/// Research contracts are the largest shipped users of named types, and they
/// live outside any `schemas/` directory as `_schema.yaml`, `_types.yaml`, and
/// `*.schema.yaml`. Each must parse passively, resolve through the ordinary
/// `$schema: ./file` path with no named-type error, and lower to JSON Schema.
#[test]
fn shipped_research_contracts_resolve_and_lower() {
    let root = repo_root();
    let dirs = [
        root.join("claudine/docs/research"),
        root.join("messenger/docs"),
    ];
    let contracts: Vec<PathBuf> = dirs
        .iter()
        .flat_map(|dir| files_below(dir, "yaml"))
        .filter(|path| {
            path.file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| {
                    matches!(name, "_schema.yaml" | "_types.yaml") || name.ends_with(".schema.yaml")
                })
        })
        .collect();
    let before = fingerprint(contracts.iter().map(PathBuf::as_path));
    let counters = effect_counters();
    let scratch = tempfile::tempdir().expect("scratch dir");
    let context = FileResolutionContext::new(scratch.path());

    let mut definitions = 0usize;
    let mut named_references = 0usize;
    for path in &contracts {
        let label = relative(path, &root);
        let source = fs::read_to_string(path).expect("contract is readable");
        let document: YamlValue = serde_yaml_ng::from_str(&source)
            .unwrap_or_else(|error| panic!("{label} is not YAML: {error}"));
        definitions += parse_bodies(&document)
            .unwrap_or_else(|failures| panic!("{label} does not parse passively: {failures:#?}"))
            .len();
        named_references += source.matches("@this").count() + source.matches("@./").count()
            + source.matches("@../").count();

        if is_types_only(&source, path) {
            named_references += assert_types_only_file(path, &document, &context, &label).0;
            continue;
        }
        let reference = serde_json::json!(format!(
            "./{}",
            path.file_name().and_then(|name| name.to_str()).expect("UTF-8 file name")
        ));
        let dir = path.parent().expect("contract directory");
        let resolved = resolve_schema_with_roots(&reference, dir, &[], &context)
            .unwrap_or_else(|error| panic!("{label} must resolve: {error}"));
        assert!(
            resolved.simplified.is_some(),
            "{label} must resolve as a SimplifiedSchema"
        );
        assert_lowered(&resolved, &label);
    }

    assert!(
        contracts.len() >= 29,
        "the research contract corpus shrank to {} files",
        contracts.len()
    );
    assert!(
        definitions >= 550,
        "the research contract corpus shrank to {definitions} definitions"
    );
    assert!(
        named_references >= 330,
        "the research contracts carry only {named_references} named-type references"
    );
    assert_eq!(effect_counters(), counters, "resolving a contract ran an effect");
    assert_eq!(
        fingerprint(contracts.iter().map(PathBuf::as_path)),
        before,
        "resolving a contract mutated it"
    );
}

/// The value of `key` in `map`, panicking with `label` when it is missing.
fn shape_property<'a>(shape: &'a SchemaShape, key: &str, label: &str) -> &'a PropertyDef {
    shape
        .properties
        .get(key)
        .unwrap_or_else(|| panic!("{label} declares no `{key}`"))
}

fn inline_shape<'a>(definition: &'a PropertyDef, label: &str) -> &'a SchemaShape {
    match definition {
        PropertyDef::Single(PropertyAtom {
            ty: TypeExpr::InlineObject(shape),
            is_array: false,
            ..
        }) => shape,
        other => panic!("{label} must be an inline object: {other:?}"),
    }
}

/// The migrated side-effect partial and Claudine's frontmatter catalog carry
/// the presence the migration decided, read through the passive parser:
/// `set_frontmatter.value` admits null and is therefore optional,
/// `merge_frontmatter` takes exactly `file` and a required `obj`, and the
/// sequence values Claudine injects are null-admitting `unknown`s, never
/// required.
#[test]
fn migrated_shipped_definitions_declare_their_presence() {
    let root = repo_root();
    let side_effect_path = root.join("claudine/docs/schemas/partials/side-effect.yaml");
    let claudine_path = root.join("claudine/registration/shared.yaml");
    let before = fingerprint([side_effect_path.as_path(), claudine_path.as_path()]);
    let counters = effect_counters();

    let side_effect: YamlValue =
        serde_yaml_ng::from_str(&fs::read_to_string(&side_effect_path).expect("readable"))
            .expect("side-effect partial is YAML");
    let types = yaml_key(&side_effect, "types").expect("the partial has `types`");
    let definition = parse_property_definition(
        "side_effect",
        yaml_key(types, "side_effect").expect("`side_effect` type"),
    )
    .expect("`side_effect` parses");
    let actions = inline_shape(&definition, "side_effect");

    let set = inline_shape(shape_property(actions, "set_frontmatter", "side_effect"), "set_frontmatter");
    let value = shape_property(set, "value", "set_frontmatter");
    assert!(value.admits_null(), "`set_frontmatter.value` must admit null: {value:?}");
    assert!(!value.is_required(), "a null-admitting `value` is never required");
    for key in ["file", "prop"] {
        let argument = shape_property(set, key, "set_frontmatter");
        assert!(argument.is_required() && !argument.admits_null(), "`set_frontmatter.{key}`: {argument:?}");
    }

    let merge = inline_shape(shape_property(actions, "merge_frontmatter", "side_effect"), "merge_frontmatter");
    assert_eq!(
        merge.properties.keys().map(String::as_str).collect::<Vec<_>>(),
        ["file", "obj"],
        "`merge_frontmatter` takes `file` and `obj` only",
    );
    let obj = shape_property(merge, "obj", "merge_frontmatter");
    assert_eq!(
        obj,
        &PropertyDef::Single(PropertyAtom {
            constraints: vec![Constraint::Required],
            ..PropertyAtom::bare(SimplifiedType::Object)
        }),
        "`merge_frontmatter.obj` is `object(required)`",
    );
    assert!(obj.is_required());

    let claudine: YamlValue =
        serde_yaml_ng::from_str(&fs::read_to_string(&claudine_path).expect("readable"))
            .expect("Claudine's catalog is YAML");
    let schema = yaml_key(yaml_key(&claudine, "types").expect("the library has `types`"), "common-attributes")
        .expect("the catalog's common attributes");
    let property = |key: &str| {
        parse_property_definition(key, yaml_key(schema, key).unwrap_or_else(|| panic!("no `{key}`")))
            .unwrap_or_else(|error| panic!("`{key}`: {error}"))
    };
    for key in ["state", "previous", "next", "outputs", "sequence_id", "fail_fast"] {
        assert!(yaml_key(schema, key).is_none(), "`{key}` is not an authored catalog property");
    }
    let cancelled = property("cancelled");
    assert!(!cancelled.is_required() && !cancelled.admits_null(), "{cancelled:?}");

    assert_eq!(effect_counters(), counters, "parsing a definition ran an effect");
    assert!(
        before == fingerprint([side_effect_path.as_path(), claudine_path.as_path()]),
        "parsing a definition mutated it"
    );
}

/// Every shipped catalog entry carrying `narrows(...)` compiles a fact
/// through the public registration path, and doing so runs nothing: the
/// effect counters stay put and the catalog file is untouched.
#[test]
fn shipped_catalog_narrows_clauses_compile_facts_passively() {
    use darkmatter::markdown::compose::expression::call_binding::{FactKind, FactType, FunctionRegistration};
    use darkmatter::markdown::compose::expression::expression_function_descriptors;

    let path = repo_root().join("darkmatter/registration/partials/functions.yaml");
    let before = fingerprint([path.as_path()]);
    let counters = effect_counters();

    let mut declared: BTreeMap<String, Vec<_>> = BTreeMap::new();
    for descriptor in expression_function_descriptors() {
        declared.entry(descriptor.name.to_string()).or_default().push(descriptor.function_type.clone());
    }
    let mut facts = BTreeMap::new();
    for (name, overloads) in declared {
        if overloads.iter().all(|overload| overload.narrows.is_none()) {
            continue;
        }
        let registration = FunctionRegistration::builder_from_types(name.clone(), overloads)
            .build()
            .unwrap_or_else(|error| panic!("`{name}` registers: {error}"));
        let fact = registration.narrowing_fact().unwrap_or_else(|| panic!("`{name}` compiles a fact")).clone();
        facts.insert(name, (fact.kind(), fact.fact_type().clone()));
    }

    let ty = |text: &'static str| FactType::Type(text.into());
    assert_eq!(
        facts,
        BTreeMap::from([
            ("file_exists".to_string(), (FactKind::TrueImplies, ty("file"))),
            ("is_array".to_string(), (FactKind::TrueIff, ty("unknown[]"))),
            ("is_empty".to_string(), (FactKind::FalseImplies, FactType::NonNull)),
            ("is_file_type".to_string(), (FactKind::TrueImplies, ty("file"))),
            ("is_null".to_string(), (FactKind::TrueIff, ty("null"))),
            ("is_number".to_string(), (FactKind::TrueIff, ty("number"))),
            ("is_object".to_string(), (FactKind::TrueIff, ty("object"))),
            ("is_string".to_string(), (FactKind::TrueIff, ty("string"))),
        ]),
    );

    assert_eq!(effect_counters(), counters, "compiling a shipped fact ran an effect");
    assert!(before == fingerprint([path.as_path()]), "compiling a shipped fact mutated the catalog");
}

/// The first `steps` property condition anywhere in `expr`.
fn steps_condition(expr: &MatchExpr) -> Option<&PropertyAtom> {
    match expr {
        MatchExpr::Property { name, atom } if name == "steps" => Some(atom),
        MatchExpr::All(children) | MatchExpr::Group(children) | MatchExpr::None(children) => {
            children.iter().find_map(steps_condition)
        }
        MatchExpr::MinMatch { of, .. } => of.iter().find_map(steps_condition),
        _ => None,
    }
}

/// The three shipped dialect trigger fixtures load, their `steps` condition is
/// the `unknown[](required)` gate (a list is present; null, absence, a scalar,
/// or a mapping is not), the passive matcher keeps every documented registry
/// decision, and each target schema resolves with its own required key.
#[test]
fn shipped_trigger_fixtures_gate_on_a_list_of_steps() {
    let root = repo_root();
    let triggers = [
        (
            "claudine",
            root.join("darkmatter/tests/fixtures/schema-triggers/schemas/claudine.trigger.yaml"),
            root.join("darkmatter/tests/fixtures/schema-triggers/schemas/claudine.yaml"),
            "provider",
        ),
        (
            "inline-compose",
            root.join("darkmatter/tests/fixtures/schema-triggers/schemas/inline-compose.trigger.yaml"),
            root.join("darkmatter/tests/fixtures/schema-triggers/schemas/inline-compose.yaml"),
            "output",
        ),
        (
            "sequence",
            root.join("darkmatter/tests/fixtures/schema-triggers/schemas/sequence.trigger.yaml"),
            root.join("darkmatter/tests/fixtures/schema-triggers/schemas/sequence.yaml"),
            "sequence_name",
        ),
    ];
    // `(frontmatter, dialects whose trigger matches)`.
    let decisions = [
        (serde_json::json!({ "steps": [] }), vec!["sequence"]),
        (serde_json::json!({ "steps": [1, "a", null] }), vec!["sequence"]),
        (serde_json::json!({ "steps": null }), vec![]),
        (serde_json::json!({ "steps": "oops" }), vec![]),
        (serde_json::json!({ "steps": { "a": 1 } }), vec![]),
        (serde_json::json!({}), vec![]),
        (serde_json::json!({ "kind": "claudine" }), vec!["claudine"]),
        (serde_json::json!({ "kind": "claudine", "steps": [] }), vec![]),
        (serde_json::json!({ "kind": "claudine", "steps": 5 }), vec!["claudine"]),
        (serde_json::json!({ "prompt": "x" }), vec!["inline-compose"]),
        (serde_json::json!({ "prompt": "x", "steps": [] }), vec![]),
        (serde_json::json!({ "prompt": "x", "steps": "oops" }), vec!["inline-compose"]),
        (serde_json::json!({ "prompt": "x", "steps": null }), vec!["inline-compose"]),
    ];
    let inputs: Vec<&Path> = triggers
        .iter()
        .flat_map(|(_, trigger, target, _)| [trigger.as_path(), target.as_path()])
        .collect();
    let before = fingerprint(inputs.iter().copied());
    let counters = effect_counters();
    let scratch = tempfile::tempdir().expect("scratch dir");
    let context = FileResolutionContext::new(scratch.path());

    let mut envelopes = Vec::new();
    for (dialect, trigger, target, required) in &triggers {
        let source = fs::read_to_string(trigger).expect("trigger is readable");
        let envelope = parse_trigger_envelope_from_str(&source)
            .unwrap_or_else(|error| panic!("{dialect} trigger must load: {error}"))
            .unwrap_or_else(|| panic!("{dialect} must be claimed as a trigger"));

        let steps = envelope
            .conditions
            .0
            .iter()
            .find_map(steps_condition)
            .unwrap_or_else(|| panic!("{dialect} has a `steps` condition"));
        assert_eq!(steps.ty, TypeExpr::Primitive(SimplifiedType::Unknown), "{dialect}");
        assert!(steps.is_array, "{dialect}: `steps` is a list");
        let gate = PropertyDef::Single(steps.clone());
        assert!(gate.is_required(), "{dialect}: `steps` must be a gate: {steps:?}");
        assert!(!gate.admits_null(), "{dialect}: a list of steps never admits null");

        let payload = envelope.payload.as_ref().expect("the trigger names a target");
        let file_name = target.file_name().and_then(|name| name.to_str()).expect("UTF-8");
        assert_eq!(payload.as_str(), Some(file_name), "{dialect} target");
        let resolved = resolve_schema_with_roots(
            &serde_json::json!(format!("./{file_name}")),
            target.parent().expect("target directory"),
            &[],
            &context,
        )
        .unwrap_or_else(|error| panic!("{dialect} target must resolve: {error}"));
        assert_eq!(
            resolved.json_schema["required"],
            serde_json::json!([required]),
            "{dialect} target requires `{required}`",
        );
        envelopes.push((*dialect, envelope));
    }

    let subject = PathSubject::detached();
    for (frontmatter, expected) in &decisions {
        let matched: Vec<&str> = envelopes
            .iter()
            .filter(|(_, envelope)| envelope.conditions.matches(frontmatter, &subject))
            .map(|(dialect, _)| *dialect)
            .collect();
        assert_eq!(&matched, expected, "registry decision for {frontmatter}");
    }

    assert_eq!(effect_counters(), counters, "matching a trigger ran an effect");
    assert!(
        before == fingerprint(inputs.iter().copied()),
        "loading a trigger mutated a fixture"
    );
}

/// The `kind` an artifact declares at its top level, when it is a string.
fn declared_kind(source: &str) -> Option<String> {
    let body = source.strip_prefix('\u{feff}').unwrap_or(source);
    let document: YamlValue = serde_yaml_ng::from_str(body).ok()?;
    yaml_key(&document, "kind").and_then(YamlValue::as_str).map(str::to_string)
}

/// Every `kind: yaml-schema` file in the two folders that ship definitions
/// is in the compiled-in table (and nothing else is): a definition added on
/// disk without its `include_str!` entry would apply in this checkout only.
#[test]
fn every_shipped_yaml_schema_definition_is_in_the_shipped_table() {
    let root = repo_root();
    let mut on_disk = Vec::new();
    for (dir, path) in [
        ("darkmatter/registration", root.join("darkmatter/registration")),
        ("simplified-schema/schemas", root.join("simplified-schema/schemas")),
    ] {
        for file in files_below(&path, "yaml") {
            let source = fs::read_to_string(&file).expect("readable");
            if declared_kind(&source).as_deref() == Some("yaml-schema") {
                on_disk.push(PathBuf::from(format!("{dir}/{}", relative(&file, &path))));
            }
        }
    }
    on_disk.sort();
    let mut shipped: Vec<PathBuf> = darkmatter::markdown::schemas::kind_host()
        .shipped
        .iter()
        .map(|definition| PathBuf::from(definition.path()))
        .collect();
    shipped.sort();
    assert_eq!(on_disk, shipped);
}

/// Every repository schema, trigger, and `yaml-schema` document passes its
/// definition through the registry of its own package area, where the
/// checkout copies of the shipped definitions sit in a schema root: each copy
/// is recognized as the source of its built-in (source-path identity), so the
/// corpus manufactures no duplicate claim, and validation follows the copy.
/// A schema template (one holding `{{ … }}` slots, such as Claudine's
/// sandboxing schema) passes passively: admission evaluates no slot.
#[test]
fn every_kinded_schema_artifact_passes_its_definition_through_the_registry() {
    use darkmatter::markdown::compose::{RequestSnapshot, build_resolution_context, build_resolution_context_with_catalog};
    use simplified_schema::yaml_documents::{Claim, DefinitionSource};
    use darkmatter::markdown::schemas::{DarkmatterSchemas, YamlOutcome};
    use simplified_schema::yaml_documents::{KindRegistry, RegistryScope};

    let root = repo_root();
    let areas = [
        ("darkmatter/schemas", root.join("darkmatter/schemas")),
        ("darkmatter/registration", root.join("darkmatter/registration")),
        ("darkmatter/docs/schemas", root.join("darkmatter/docs/schemas")),
        ("darkmatter/example-docs/schemas", root.join("darkmatter/example-docs/schemas")),
        ("simplified-schema/schemas", root.join("simplified-schema/schemas")),
        ("content-policy/schemas", root.join("content-policy/schemas")),
        ("claudine/registration", root.join("claudine/registration")),
        ("claudine/schemas", root.join("claudine/schemas")),
        ("claudine/docs/schemas", root.join("claudine/docs/schemas")),
        ("claudine/docs/research", root.join("claudine/docs/research")),
        (".claudine/schemas", root.join(".claudine/schemas")),
        ("schemas", root.join("schemas")),
    ];
    // Artifacts the corpus above already knows are not valid schema documents.
    let known_invalid = |dir: &str, file: &str| {
        EXCEPTIONS.iter().any(|exception| {
            exception.dir == dir
                && exception.file == file
                && matches!(
                    exception.class,
                    Class::Draft { .. } | Class::EnvelopeRejected | Class::Unresolved { .. } | Class::Placeholder
                )
        })
    };
    // Every folder is in this one checkout, so one repository discovery serves
    // them all; on Windows each discovery costs a quarter second.
    let catalog = build_resolution_context(&RequestSnapshot::new(&root).with_home(None))
        .expect("checkout context")
        .repository_scope_catalog()
        .cloned();
    let mut checked = 0usize;
    let mut failures = Vec::new();
    for (dir, path) in &areas {
        let files = files_below(path, "yaml");
        // One context and registry per folder: the folder's package area
        // decides its schema roots, and every artifact in it shares them.
        let snapshot = RequestSnapshot::new(path).with_home(None);
        let context = build_resolution_context_with_catalog(&snapshot, catalog.clone()).expect("checkout context");
        let registry = std::sync::Arc::new(KindRegistry::from_filesystem(&context, RegistryScope::WithRoots, darkmatter::markdown::schemas::kind_host()));
        for (kind, claim) in registry.claims() {
            if let Claim::Duplicate(files) = claim {
                failures.push(format!("{dir}: `{kind}` is claimed twice: {files:?}"));
            }
        }
        if *dir == "simplified-schema/schemas" {
            let Some(Claim::Healthy(trigger)) = registry.claim("schema-trigger") else {
                panic!("schema-trigger is claimed in {dir}");
            };
            assert!(
                matches!(trigger.source(), DefinitionSource::File(file) if file.ends_with("simplified-schema/schemas/schema-trigger.yaml")),
                "the checkout copy replaces the built-in: {:?}",
                trigger.source()
            );
        }
        let schemas = DarkmatterSchemas::new(context).with_kind_registry(registry);
        for file in files {
            let file_label = relative(&file, path);
            let source = fs::read_to_string(&file).expect("readable");
            let Some(kind) = declared_kind(&source) else { continue };
            if !matches!(kind.as_str(), "schema" | "schema-trigger" | "yaml-schema") || known_invalid(dir, &file_label) {
                continue;
            }
            let outcome = schemas.validate_yaml_document(&source, &file);
            checked += 1;
            match outcome {
                Ok(YamlOutcome::Validated(validation)) if validation.report.valid => {}
                Ok(YamlOutcome::Validated(validation)) => {
                    failures.push(format!("{dir}/{file_label}: {:?}", validation.report.problems))
                }
                other => failures.push(format!("{dir}/{file_label}: {other:?}")),
            }
        }
    }
    assert!(checked >= 20, "the corpus checked {checked} kinded artifacts");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// Claudine's shipped sandboxing schema is a template: its `os` enum is one
/// `load_data` slot naming `claudine/docs/os.yaml` relative to the schema.
/// It is admitted passively, as written, without resolving the slot (the
/// file's text is supplied, and nothing the slot names is read), and lowering
/// it reports the slot unresolved rather than producing a schema.
#[test]
fn the_shipped_sandboxing_schema_is_admitted_as_a_template_without_resolving() {
    let text = include_str!("../../../../claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml");
    let root = repo_root();
    let path = root.join("claudine/docs/research/providers/sandboxing/providers/sandboxing.yaml");
    let source = simplified_schema::SchemaSource::from(path.as_path())
        .bound(FileResolutionContext::new(path.parent().expect("the schema's folder")))
        .with_text(text);
    let schema = simplified_schema::SimplifiedSchema::try_from_yaml(source).expect("the template is admitted");
    assert!(!schema.is_resolved(), "the schema holds a slot");
    let slots: Vec<&str> = schema.pending_slots().iter().map(|slot| slot.expression.as_str()).collect();
    assert_eq!(slots, [r#"load_data("../../../../os.yaml", "string[]")"#]);
    assert_eq!(
        biscuit_file::canonicalize_simplified(&path.parent().unwrap().join("../../../../os.yaml")).ok(),
        biscuit_file::canonicalize_simplified(&root.join("claudine/docs/os.yaml")).ok(),
        "the slot names the shipped OS list"
    );
    assert!(schema.to_json_schema().is_err(), "a template does not lower before it resolves");
}
