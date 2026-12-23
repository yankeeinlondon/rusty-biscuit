//! Admission of standalone schema envelopes against the library's own
//! definitions.
//!
//! The `kind: schema`, `kind: yaml-schema`, `kind: namespace-schema`,
//! `kind: expression-schema`, and `kind: mutation-schema` envelopes are part
//! of the SimplifiedSchema language, so their definitions — `schema.yaml`,
//! `yaml-schema.yaml`, `namespace-schema.yaml`, `expression-schema.yaml`, and
//! `mutation-schema.yaml` in `simplified-schema/schemas/` — are compiled into
//! the library ([`ENVELOPE_DEFINITIONS`]). Every recognized envelope, on every
//! load path (the [`SimplifiedSchema`](crate::SimplifiedSchema) factories,
//! `$schema` targets, `Name@file` imports, embedded documents), is admitted
//! against its definition before its payload is read
//! (only a host that already judged a file against a definition it selected
//! reads it unadmitted, through
//! [`parse_selected_standalone_schema_document`](crate::parse_selected_standalone_schema_document)):
//!
//! | Envelope | Definition |
//! |---|---|
//! | `kind: schema` | `schema.yaml` |
//! | informal (`$schema` without `kind`) | `schema.yaml`, judged as if it declared `kind: schema` |
//! | `kind: yaml-schema` | `yaml-schema.yaml` |
//! | `kind: namespace-schema` | `namespace-schema.yaml` |
//! | `kind: expression-schema` | `expression-schema.yaml` (strict) |
//! | `kind: mutation-schema` | `mutation-schema.yaml` (strict) |
//!
//! Admission is soft (a `description: 123` reads as `"123"`) except for the
//! two callable catalogs, whose authored shape is admitted strictly: their
//! metadata is never converted, so a scalar of the wrong type is refused as
//! written.
//!
//! ## Bootstrap
//!
//! The five definitions are themselves `kind: yaml-schema` documents. Their
//! lowered form is loaded from the library's shipped artifact
//! ([`crate::shipped::registry`]) the first time any envelope is admitted.
//! When that artifact is refused, or when an artifact is generated, they are
//! parsed and lowered from their text without admission
//! ([`EnvelopeDefinitions::prepare_uncached`]); nothing consults them before
//! they exist. Generation then checks that each definition satisfies its own
//! contract. Their validators compile on first use either way.
//!
//! ## Side-effect freedom
//!
//! Admission reads no files and evaluates nothing: the definitions are
//! compiled in and their checks are passive.

use std::path::Path;
use std::sync::{Arc, OnceLock};

use crate::shipped::PreparationMode;

use serde_json::Value;

use crate::embedded::{EmbeddedDocument, ShippedSources};
use crate::errors::SchemaError;
use crate::outcome::ValidationFailure;
use crate::prepared::Prepared;
use crate::simplified::standalone::{RecognizedStandalone, parse_standalone_unadmitted, recognize_standalone};
use crate::simplified::{SchemaDeclaration, StandaloneSchemaEnvelope};
use crate::positions::PositionMap;
use crate::validation::{ValidationProblem, ValidationProblemCode};

/// Virtual path of the definition of `kind: schema` documents.
pub const SCHEMA_DEFINITION_PATH: &str = "simplified-schema/schemas/schema.yaml";

/// Virtual path of the definition of `kind: yaml-schema` documents.
pub const YAML_SCHEMA_DEFINITION_PATH: &str = "simplified-schema/schemas/yaml-schema.yaml";

/// Virtual path of the definition of `kind: schema-trigger` documents.
pub const SCHEMA_TRIGGER_DEFINITION_PATH: &str = "simplified-schema/schemas/schema-trigger.yaml";

/// Virtual path of the definition of `kind: namespace-schema` documents.
pub const NAMESPACE_SCHEMA_DEFINITION_PATH: &str = "simplified-schema/schemas/namespace-schema.yaml";

/// Virtual path of the definition of `kind: expression-schema` documents.
pub const EXPRESSION_SCHEMA_DEFINITION_PATH: &str = "simplified-schema/schemas/expression-schema.yaml";

/// Virtual path of the definition of `kind: mutation-schema` documents.
pub const MUTATION_SCHEMA_DEFINITION_PATH: &str = "simplified-schema/schemas/mutation-schema.yaml";

/// The library's shipped `kind: yaml-schema` definitions, keyed by
/// repository-relative path, the keying a host's own embedded table uses:
/// the five envelope definitions and the trigger definition. They seed every
/// YAML document-kind registry ([`crate::yaml_documents::KindRegistry`]),
/// and the key is the path a checkout copy must have to replace one. They
/// reference each other by relative path only, so the slice is also the
/// document set their imports resolve in. Only the envelope definitions
/// admit envelopes; the trigger definition is a kind definition like a
/// user's.
pub const ENVELOPE_DEFINITIONS: &[EmbeddedDocument<'static>] = &[
    EmbeddedDocument { path: SCHEMA_DEFINITION_PATH, text: include_str!("../../schemas/schema.yaml") },
    EmbeddedDocument { path: YAML_SCHEMA_DEFINITION_PATH, text: include_str!("../../schemas/yaml-schema.yaml") },
    EmbeddedDocument { path: SCHEMA_TRIGGER_DEFINITION_PATH, text: include_str!("../../schemas/schema-trigger.yaml") },
    EmbeddedDocument { path: NAMESPACE_SCHEMA_DEFINITION_PATH, text: include_str!("../../schemas/namespace-schema.yaml") },
    EmbeddedDocument { path: EXPRESSION_SCHEMA_DEFINITION_PATH, text: include_str!("../../schemas/expression-schema.yaml") },
    EmbeddedDocument { path: MUTATION_SCHEMA_DEFINITION_PATH, text: include_str!("../../schemas/mutation-schema.yaml") },
];

/// The outcome of judging one envelope against its definition.
#[derive(Debug, Clone)]
pub struct EnvelopeAdmission {
    /// The envelope recognition found.
    pub envelope: StandaloneSchemaEnvelope,
    /// Virtual path of the definition the envelope was judged against.
    pub definition: &'static str,
    /// The admitted document after soft conversion when admitted (a
    /// `description: 123` reads as `"123"`; a callable catalog is admitted
    /// strictly, so its value is always as written), the document as written
    /// otherwise. Schema declarations (`$schema`, `types`) are never
    /// converted. An informal envelope's value carries no `kind`.
    pub value: Value,
    /// Positions of `value`'s nodes in the authored text, built when a
    /// coordinate is first requested.
    pub positions: PositionMap,
    /// The definition's problems, located against the authored text; empty
    /// when the envelope is admitted.
    pub problems: Vec<ValidationProblem>,
}

impl EnvelopeAdmission {
    /// Whether the envelope satisfies its definition.
    pub fn is_admitted(&self) -> bool {
        self.problems.is_empty()
    }

    /// Whether a problem is with the envelope itself rather than inside one
    /// of its schema-declaration carriers (`$schema`, `types`): an unknown
    /// key, metadata of the wrong shape, or a missing payload.
    pub(crate) fn has_envelope_problem(&self) -> bool {
        self.problems.iter().any(is_envelope_problem)
    }

    /// [`Self::to_error`] over the envelope's own problems; `None` when every
    /// problem is inside a declaration carrier.
    pub(crate) fn envelope_error(&self, path: &Path, source: &str) -> Option<SchemaError> {
        let problems: Vec<&ValidationProblem> = self.problems.iter().filter(|problem| is_envelope_problem(problem)).collect();
        (!problems.is_empty()).then(|| self.error_for(&problems, path, source))
    }

    /// The [`SchemaError::SchemaDocument`] for the reported problem, with its
    /// byte position in `source` as the span.
    pub(crate) fn to_error(&self, path: &Path, source: &str) -> SchemaError {
        let problems: Vec<&ValidationProblem> = self.problems.iter().collect();
        self.error_for(&problems, path, source)
    }

    /// The error for the reported one of `problems`: the first that is not a
    /// missing required key, when there is one. A missing key is often the
    /// consequence of a misspelled one (`typed:` for `types:`), and the
    /// misspelling is the defect to point at.
    fn error_for(&self, problems: &[&ValidationProblem], path: &Path, source: &str) -> SchemaError {
        let reported = problems
            .iter()
            .find(|problem| problem.code != ValidationProblemCode::MissingRequired)
            .or(problems.first())
            .copied();
        let Some(problem) = reported else {
            return SchemaError::SchemaDocument {
                path: path.to_path_buf(),
                message: format!("the envelope satisfies `{}`", self.definition),
                source: None,
                span: None,
                parser_message: None,
            };
        };
        let mut location = problem.path.clone();
        if let Some(key) = problem.offending_property.as_deref().or(problem.property.as_deref()) {
            location = format!("{location}/{key}");
        }
        let location = if location.is_empty() { String::new() } else { format!("`{location}`: ") };
        let span = self.positions.byte_range(problem).map(|range| first_line(source, range));
        SchemaError::SchemaDocument {
            path: path.to_path_buf(),
            message: format!(
                "the {} envelope does not satisfy its definition `{}`: {location}{}",
                self.envelope.label(),
                self.definition,
                problem.message
            ),
            source: None,
            span,
            parser_message: None,
        }
    }
}

/// Recognizes `text` as a standalone schema envelope and judges it against
/// its definition.
///
/// ## Returns
///
/// `Ok(None)` when no envelope claims `text` (ordinary YAML, raw JSON Schema,
/// a non-mapping root); otherwise the admission, whose
/// [`problems`](EnvelopeAdmission::problems) are empty when the envelope is
/// admitted.
///
/// ## Errors
///
/// [`SchemaError::SchemaDocument`] when `text` is not valid YAML.
pub fn admit_envelope_text(text: &str, path: impl AsRef<Path>) -> Result<Option<EnvelopeAdmission>, SchemaError> {
    admit_envelope_text_with_mode(text, path, PreparationMode::Runtime)
}

/// [`admit_envelope_text`] against the definitions `mode` prepares with:
/// the process's loaded definitions, or a generation's freshly prepared ones.
///
/// ## Errors
///
/// As [`admit_envelope_text`].
pub fn admit_envelope_text_with_mode(
    text: &str,
    path: impl AsRef<Path>,
    mode: PreparationMode<'_>,
) -> Result<Option<EnvelopeAdmission>, SchemaError> {
    let path = path.as_ref();
    let Some(recognized) = recognize_standalone(text).map_err(|undecoded| undecoded_error(path, undecoded))? else {
        return Ok(None);
    };
    admit_recognized_with_mode(&recognized, text, path, mode).map(Some)
}

/// Judges an already recognized envelope against its definition.
pub(crate) fn admit_recognized(
    recognized: &RecognizedStandalone,
    source: &str,
    path: &Path,
) -> Result<EnvelopeAdmission, SchemaError> {
    admit_recognized_with_mode(recognized, source, path, PreparationMode::Runtime)
}

/// [`admit_recognized`] against the definitions `mode` prepares with.
pub(crate) fn admit_recognized_with_mode(
    recognized: &RecognizedStandalone,
    source: &str,
    path: &Path,
    mode: PreparationMode<'_>,
) -> Result<EnvelopeAdmission, SchemaError> {
    admit_recognized_setting_aside(recognized, source, path, mode, &[])
}

/// [`admit_recognized_with_mode`] judging the document without its
/// top-level keys `aside`: keys a host admitted itself, which the compiled
/// definition does not declare.
pub(crate) fn admit_recognized_setting_aside(
    recognized: &RecognizedStandalone,
    source: &str,
    path: &Path,
    mode: PreparationMode<'_>,
    aside: &[&str],
) -> Result<EnvelopeAdmission, SchemaError> {
    let definitions = crate::shipped::registry::envelopes(mode).map_err(|message| document_error(path, message))?;
    admit_with(definitions, recognized, source, path, aside)
}

/// Judges `recognized`, without its top-level keys `aside`, against
/// `definitions`.
fn admit_with(
    definitions: &EnvelopeDefinitions,
    recognized: &RecognizedStandalone,
    source: &str,
    path: &Path,
    aside: &[&str],
) -> Result<EnvelopeAdmission, SchemaError> {
    let (lowered, definition) = definitions.for_envelope(recognized.envelope);
    let prepared = lowered
        .prepared()
        .map_err(|error| document_error(path, format!("`{definition}` could not be prepared: {error}")))?;
    let mut document = document_json(recognized, path).map_err(|error| slot_key_error(source, path).unwrap_or(error))?;
    if let Value::Object(map) = &mut document {
        for key in aside {
            map.shift_remove(*key);
        }
    }
    let informal = recognized.envelope == StandaloneSchemaEnvelope::Pure;
    if informal && let Value::Object(map) = &mut document {
        map.shift_insert(0, "kind".into(), Value::String("schema".into()));
    }
    // A callable catalog's authored shape is its contract: nothing converts.
    let judged = if recognized.envelope.is_callable_catalog() {
        prepared.validate_strict(&document)
    } else {
        prepared.validate_soft(&document)
    };
    let (mut value, mut problems) = match judged {
        Ok(success) => (success.value.into_owned(), Vec::new()),
        Err(ValidationFailure::Unprepared { error }) => {
            return Err(document_error(path, format!("`{definition}` could not be prepared: {error}")));
        }
        Err(failure) => (document.clone(), failure.into_problems()),
    };
    // A namespace's category entries are names compared exactly: soft
    // admission would read `- 5` as `"5"`, so the written list is judged
    // as written and its verdict replaces the definition's for that key.
    if recognized.envelope == StandaloneSchemaEnvelope::NamespaceSchema
        && let Some(problem) = crate::yaml_documents::namespace_category_list_problem(recognized.mapping().get("categories"))
    {
        problems.retain(|problem| problem.instance_path.first() != Some("categories"));
        problems.insert(0, problem);
        value = document.clone();
    }
    if informal && let Value::Object(map) = &mut value {
        map.shift_remove("kind");
    }
    let positions = PositionMap::deferred(std::sync::Arc::from(source));
    positions.locate_all(&mut problems);
    Ok(EnvelopeAdmission { envelope: recognized.envelope, definition, value, positions, problems })
}

/// The recognized document as JSON, the form the definitions judge.
pub(crate) fn document_json(recognized: &RecognizedStandalone, path: &Path) -> Result<Value, SchemaError> {
    serde_json::to_value(recognized.mapping())
        .map_err(|error| document_error(path, format!("the envelope is not representable as a JSON object: {error}")))
}

/// The "quote the slot" error for a document [`document_json`] rejects when
/// its non-string keys are unquoted `{{ … }}` values: YAML read each as a
/// flow mapping keyed by a mapping. Proven by the same text with every such
/// value single-quoted converting; located at the first of them.
fn slot_key_error(source: &str, path: &Path) -> Option<SchemaError> {
    let slots = crate::slots::unquoted_slot_spans(source);
    let first = slots.first()?.clone();
    let (quoted, _) = crate::slots::quote_slots(source, &slots);
    let quoted: serde_yaml_ng::Value = serde_yaml_ng::from_str(&quoted).ok()?;
    serde_json::to_value(&quoted).ok()?;
    Some(SchemaError::SchemaDocument {
        path: path.to_path_buf(),
        message: crate::slots::quote_the_slot_message(source, &first),
        source: None,
        span: Some(first),
        parser_message: None,
    })
}

/// The five compiled envelope definitions, lowered. Each compiles its
/// validator on first admission.
pub struct EnvelopeDefinitions {
    schema: LoweredDefinition,
    yaml_schema: LoweredDefinition,
    namespace_schema: LoweredDefinition,
    expression_schema: LoweredDefinition,
    mutation_schema: LoweredDefinition,
}

/// The lowered JSON Schema of each envelope definition, in
/// [`ENVELOPE_DEFINITION_PATHS`] order.
pub(crate) type LoweredEnvelopes = [Arc<Value>; 5];

/// The virtual paths of the envelope definitions, in the order their
/// lowered forms are recorded.
pub(crate) const ENVELOPE_DEFINITION_PATHS: [&str; 5] = [
    SCHEMA_DEFINITION_PATH,
    YAML_SCHEMA_DEFINITION_PATH,
    NAMESPACE_SCHEMA_DEFINITION_PATH,
    EXPRESSION_SCHEMA_DEFINITION_PATH,
    MUTATION_SCHEMA_DEFINITION_PATH,
];

impl std::fmt::Debug for EnvelopeDefinitions {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("EnvelopeDefinitions")
    }
}

/// One definition's lowered JSON Schema and its lazily compiled validators.
struct LoweredDefinition {
    json_schema: Arc<Value>,
    prepared: OnceLock<Result<Prepared, String>>,
}

impl LoweredDefinition {
    fn new(json_schema: Arc<Value>) -> Self {
        Self { json_schema, prepared: OnceLock::new() }
    }

    /// The definition compiled for validation through a private cache: the
    /// definitions live for the process, so they must not occupy, or be
    /// counted in, the cache a host resets and bounds.
    fn prepared(&self) -> Result<&Prepared, &str> {
        self.prepared
            .get_or_init(|| {
                let private = crate::validate::ValidatorCache::new();
                Prepared::compiled_through(
                    Arc::clone(&self.json_schema),
                    None,
                    crate::schema::content_context(),
                    &private,
                )
                .map(Prepared::without_file_checks)
                .map_err(|error| error.to_string())
            })
            .as_ref()
            .map_err(String::as_str)
    }
}

impl EnvelopeDefinitions {
    /// Definitions whose lowered schemas were already prepared (an accepted
    /// artifact's records).
    pub(crate) fn from_lowered(lowered: LoweredEnvelopes) -> Self {
        let [schema, yaml_schema, namespace_schema, expression_schema, mutation_schema] = lowered;
        Self {
            schema: LoweredDefinition::new(schema),
            yaml_schema: LoweredDefinition::new(yaml_schema),
            namespace_schema: LoweredDefinition::new(namespace_schema),
            expression_schema: LoweredDefinition::new(expression_schema),
            mutation_schema: LoweredDefinition::new(mutation_schema),
        }
    }

    /// Parses and lowers every compiled envelope definition from its text,
    /// without admission (none can be admitted before all exist) and without
    /// consulting the library's artifact or registry.
    ///
    /// ## Errors
    ///
    /// The parser's or lowering's error for a definition that does not
    /// prepare.
    pub(crate) fn prepare_uncached() -> Result<Self, SchemaError> {
        Ok(Self::from_lowered([
            Arc::new(lower_definition(SCHEMA_DEFINITION_PATH)?),
            Arc::new(lower_definition(YAML_SCHEMA_DEFINITION_PATH)?),
            Arc::new(lower_definition(NAMESPACE_SCHEMA_DEFINITION_PATH)?),
            Arc::new(lower_definition(EXPRESSION_SCHEMA_DEFINITION_PATH)?),
            Arc::new(lower_definition(MUTATION_SCHEMA_DEFINITION_PATH)?),
        ]))
    }

    /// [`admit_envelope_text`] against these definitions.
    ///
    /// ## Errors
    ///
    /// As [`admit_envelope_text`].
    pub fn admit(&self, text: &str, path: impl AsRef<Path>) -> Result<Option<EnvelopeAdmission>, SchemaError> {
        let path = path.as_ref();
        let Some(recognized) = recognize_standalone(text).map_err(|undecoded| undecoded_error(path, undecoded))? else {
            return Ok(None);
        };
        admit_with(self, &recognized, text, path, &[]).map(Some)
    }

    /// The lowered definitions, in [`ENVELOPE_DEFINITION_PATHS`] order.
    pub(crate) fn json_schemas(&self) -> [&Value; 5] {
        [
            &self.schema.json_schema,
            &self.yaml_schema.json_schema,
            &self.namespace_schema.json_schema,
            &self.expression_schema.json_schema,
            &self.mutation_schema.json_schema,
        ]
    }

    fn for_envelope(&self, envelope: StandaloneSchemaEnvelope) -> (&LoweredDefinition, &'static str) {
        match envelope {
            StandaloneSchemaEnvelope::YamlSchema => (&self.yaml_schema, YAML_SCHEMA_DEFINITION_PATH),
            StandaloneSchemaEnvelope::NamespaceSchema => (&self.namespace_schema, NAMESPACE_SCHEMA_DEFINITION_PATH),
            StandaloneSchemaEnvelope::ExpressionSchema => (&self.expression_schema, EXPRESSION_SCHEMA_DEFINITION_PATH),
            StandaloneSchemaEnvelope::MutationSchema => (&self.mutation_schema, MUTATION_SCHEMA_DEFINITION_PATH),
            StandaloneSchemaEnvelope::Tagged | StandaloneSchemaEnvelope::Pure => (&self.schema, SCHEMA_DEFINITION_PATH),
        }
    }

    /// The generation check: each compiled definition is an envelope its
    /// own definitions admit.
    ///
    /// ## Errors
    ///
    /// The first definition's admission error.
    pub(crate) fn check_contracts(&self) -> Result<(), SchemaError> {
        for document in ENVELOPE_DEFINITIONS {
            let path = Path::new(document.path);
            let recognized = recognize_standalone(document.text)
                .map_err(|undecoded| undecoded_error(path, undecoded))?
                .ok_or_else(|| document_error(path, "not a standalone schema document"))?;
            let admission = admit_with(self, &recognized, document.text, path, &[])?;
            if !admission.is_admitted() {
                return Err(admission.to_error(path, document.text));
            }
        }
        Ok(())
    }
}

/// Parses and lowers one compiled definition without admission. Its imports
/// would be admitted against definitions that do not exist yet, so it is
/// lowered against an empty document table: a definition that imports
/// fails here.
fn lower_definition(path: &'static str) -> Result<Value, SchemaError> {
    let text = crate::embedded::find(ENVELOPE_DEFINITIONS, path)
        .map(|document| document.text)
        .ok_or_else(|| document_error(Path::new(path), "not a compiled envelope definition"))?;
    let document = parse_standalone_unadmitted(text, Path::new(path))?
        .ok_or_else(|| document_error(Path::new(path), "not a standalone schema document"))?;
    let SchemaDeclaration::Schema(schema) = document.declaration else {
        return Err(document_error(Path::new(path), "an envelope definition cannot be a whole-file reference"));
    };
    let resolved =
        crate::resolve::lower_embedded_definition(schema, document.local_types.as_ref(), path, &[], ShippedSources::NONE)?;
    Ok(resolved.json_schema)
}

/// Whether `problem` is with the envelope rather than inside a `$schema` or
/// `types` carrier: its instance path starts elsewhere, or it is reported on
/// the root mapping (an unknown key, a missing required key).
fn is_envelope_problem(problem: &ValidationProblem) -> bool {
    !matches!(problem.instance_path.first(), Some("$schema" | "types"))
}

/// `range` cut to its first line: a block collection is reported at its
/// opening line, not across every line it spans.
fn first_line(source: &str, range: std::ops::Range<usize>) -> std::ops::Range<usize> {
    let text = &source[range.clone()];
    let end = text.find(['\n', '\r']).map_or(range.end, |newline| range.start + text[..newline].trim_end().len());
    range.start..end
}

/// Text that is not YAML, located at the loader's mark when it has one.
fn undecoded_error(path: &Path, undecoded: crate::simplified::standalone::UndecodedSource) -> SchemaError {
    SchemaError::SchemaDocument { path: path.to_path_buf(), message: undecoded.message, source: None, span: undecoded.span, parser_message: undecoded.parser_message }
}

fn document_error(path: &Path, message: impl Into<String>) -> SchemaError {
    SchemaError::SchemaDocument { path: path.to_path_buf(), message: message.into(), source: None, span: None, parser_message: None }
}

