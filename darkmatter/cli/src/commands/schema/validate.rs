//! `md schema validate` implementation.

use crate::args::Cli;
use crate::commands::compose::{NO_BASELINE_SCHEMA_ENV, disables_baseline_schema};
use crate::commands::trigger_findings::{DeliveredFindings, emit_warnings};
use crate::commands::schema::assignment::{self, Assignment, PositionalKind};
use crate::io::{DocumentArgumentError, OpenedArgument, open_argument, resolve_file_path};
use crate::output::command::{CommandRun, Completed, DataShape};
use crate::output::{ResolvedOutput, output_diagnostic, stderr_terminal};
use crate::request::MdRequest;
use biscuit_terminal::output::{OutputTarget, WidthRequest};
use biscuit_terminal::utils::escape_codes::strip_escape_codes;
use clap::CommandFactory as _;
use darkmatter::markdown::compose::expression::Severity;
use darkmatter::markdown::output::command::{CommandValue, FindingRow, ValidateData, prose_document};
use renderable::{OutputOptions, TerminalProfile, Width};
use darkmatter::markdown::errors::resolution_failure_name;
use biscuit_terminal::components::prose::{LineBreaks, Prose};
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::table::{Table, TableCellContent, TableColumn};
use biscuit_terminal::errors::BlockError;
use biscuit_terminal::terminal::Terminal;
use color_eyre::eyre::{Report, Result};
use darkmatter::markdown::Markdown;
use biscuit_file::FileResolutionContext;
use darkmatter::markdown::lists::{ListError, ListReason};
use darkmatter::markdown::schemas::{
    CALLABLE_CATALOG_CODE, DarkmatterSchemas, EffectiveSchema, LifecycleCallRefusal, LocatedRequiredProperty, PromptView, Route,
    SchemaLayers, YamlOutcome,
};
use darkmatter::findings::{Diagnostic, DiagnosticExcerpt, DiagnosticSource};
use darkmatter::lifecycle::prompt_completion::{PromptMode, registered_prompt_mode};
use darkmatter::config::registration::RegisteredHostProfile;
use simplified_schema::triggers::{InvalidTriggerFinding, TriggerSource};
use simplified_schema::yaml_documents::LoadedYamlDocument;
use simplified_schema::{
    AppliedDefault, CategorySite, NamespaceCategoryError, SchemaAdvisory, SchemaError, ValidationEvidence, ValidationProblem,
    ValidationProblemCode, ValidationProblemKind, ValidationTimings,
};
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Environment variable naming a custom baseline schema, read from the
/// captured request. Used when neither `--schema` nor `--disable baseline-schema`
/// is given and `DARKMATTER_NO_BASELINE_SCHEMA` is not truthy.
pub const BASELINE_SCHEMA_ENV: &str = "BASELINE_SCHEMA";

/// Per-file validation outcome.
enum FileOutcome {
    /// Validation completed (may or may not be valid).
    Validated {
        report_valid: bool,
        problems: Vec<ValidationProblem>,
        advisories: Vec<SchemaAdvisory>,
        /// Absent required properties the verdict accepted through their
        /// schema default, in validator order.
        defaults: Vec<AppliedDefault>,
        /// A list document's structural findings, located in its text.
        list_findings: Vec<ListFinding>,
        /// The lifecycle's record of each call scalar the schema refused,
        /// which stands in for the schema's problems on that scalar.
        call_refusals: Vec<CallRefusal>,
        /// A recognized agent prompt's warnings in the default view: each
        /// missing input a caller supplies (`parameters/missing`), then each
        /// completion finding (`output/required-property`). They never fail
        /// the document.
        prompt_warnings: Vec<Diagnostic>,
        schema_label: Option<String>,
        layers: AppliedLayers,
    },
    /// The file argument did not open (it is not valid reference syntax,
    /// failed to resolve, or matched no file); no document was read.
    Unopened(color_eyre::eyre::Report),
    /// Frontmatter could not be parsed.
    ParseError(String),
    /// A YAML document is not one admissible YAML document; the location is the 1-based line and UTF-8 byte column of the failure.
    YamlLoadError { message: String, location: Option<(usize, usize)> },
    /// Schema could not be resolved/built for this file.
    SchemaError(Box<SchemaError>),
    /// The schema is a template whose slots did not resolve for this run
    /// (a read nobody granted, a slot that failed): the check is
    /// unavailable, never a success. `diagnostics` are the slots' own
    /// records, each at its slot.
    Slots { error: Box<SchemaError>, diagnostics: Vec<darkmatter::markdown::compose::expression::Diagnostic> },
    /// A callable catalog failed the catalog reader's check
    /// (`dm.schema.callable_catalog`): `at` is the failing declaration in
    /// the document, `related` the other locations the failure involves.
    CallableCatalog { error: Box<SchemaError>, at: CatalogMark, related: Vec<CatalogMark> },
}

/// One structural finding of a list document (`dm.list.*`), with the
/// 1-based line and column of its token, counted as a problem's are.
struct ListFinding {
    error: ListError,
    position: Option<(u32, u32)>,
}

/// A refused lifecycle call scalar's classified record, with the coarse
/// kind of the schema problem it replaced.
struct CallRefusal {
    refusal: LifecycleCallRefusal,
    kind: &'static str,
}

/// One location of a [`FileOutcome::CallableCatalog`] failure, converted
/// from the reader's byte span in its file's text.
struct CatalogMark {
    /// What is at the location; for the primary mark, the failure itself.
    message: String,
    /// The file the mark is in; `None` for the validated document itself.
    file: Option<PathBuf>,
    /// The 1-based line and character column of `span.start`; `None` when
    /// the reader gave no span or the file's text could not be read.
    position: Option<(usize, usize)>,
    /// The byte range in the file's text, as the reader reported it.
    span: Option<std::ops::Range<usize>>,
}

impl FileOutcome {
    /// `SchemaError(error)`, or [`Self::Slots`] when `error` is a template
    /// that did not resolve; `document` names the file a record with no
    /// slot position of its own is about.
    fn schema_error(error: SchemaError, document: &Path) -> Self {
        match darkmatter::markdown::compose::report_diagnostics::template_diagnostics(&error, document) {
            Some(diagnostics) => Self::Slots { error: Box::new(error), diagnostics },
            None => Self::SchemaError(Box::new(error)),
        }
    }
}

/// The schema layers that judged a validated document, kept apart so the
/// output can say which of them applied. All empty means none did.
#[derive(Default)]
struct AppliedLayers {
    document: Option<DocumentSchema>,
    /// The matching triggers that layered a payload, in layering order.
    triggers: Vec<TriggerSource>,
    baseline: Option<AppliedBaseline>,
}

/// The form of the document's own schema.
enum DocumentSchema {
    /// An inline `$schema` mapping.
    Inline,
    /// A `$schema` file reference or bare name.
    Reference(String),
    /// A `$schema` root union (a sequence of arms).
    Union,
    /// A YAML document's selected definition: its claimed `kind`'s label or
    /// the `$schema` it named.
    Definition(String),
}

/// The baseline that applied.
enum AppliedBaseline {
    Embedded,
    Custom(PathBuf),
}

impl AppliedLayers {
    /// The layers a Markdown document's preparation reported. `md` is the
    /// validated document, whose `$schema` value tells the document layer's
    /// form; `baseline` is the selection that produced the baseline layer.
    fn for_markdown(layers: SchemaLayers, md: &Markdown, baseline: &Baseline) -> Self {
        let document = layers.document.then(|| match md.frontmatter().as_map().get("$schema") {
            Some(serde_json::Value::String(reference)) => DocumentSchema::Reference(reference.clone()),
            Some(serde_json::Value::Array(_)) => DocumentSchema::Union,
            _ => DocumentSchema::Inline,
        });
        let baseline = match (layers.baseline, baseline) {
            (true, Baseline::Custom(path)) => Some(AppliedBaseline::Custom(path.clone())),
            (true, _) => Some(AppliedBaseline::Embedded),
            (false, _) => None,
        };
        Self { document, triggers: layers.triggers, baseline }
    }

    /// The pretty success line's tail, naming every layer that applied.
    fn success_tail(&self) -> String {
        let mut named = Vec::new();
        named.extend(self.document.as_ref().map(|document| match document {
            DocumentSchema::Inline => "its inline $schema".to_string(),
            DocumentSchema::Reference(reference) => format!("its $schema {reference}"),
            DocumentSchema::Union => "its $schema union".to_string(),
            DocumentSchema::Definition(label) => format!("its definition {label}"),
        }));
        if !self.triggers.is_empty() {
            let names: Vec<String> = self.triggers.iter().map(trigger_display_name).collect();
            let noun = if names.len() == 1 { "trigger schema" } else { "trigger schemas" };
            named.push(format!("the {noun} {}", join_names(&names)));
        }
        named.extend(self.baseline.as_ref().map(|baseline| match baseline {
            AppliedBaseline::Embedded => "the Darkmatter default schema".to_string(),
            AppliedBaseline::Custom(path) => format!("the baseline schema {}", path.display()),
        }));
        if named.is_empty() {
            return "doesn't have a schema definition so is valid by default.".to_string();
        }
        let head = if self.document.is_some() {
            "has a schema definition and is valid based on"
        } else {
            "does not have an explicit schema definition but it is valid based on"
        };
        format!("{head} {}.", escape_prose(&join_names(&named)))
    }

    /// The JSON record's `layers` object.
    fn to_json(&self) -> serde_json::Value {
        let document = self.document.as_ref().map(|document| match document {
            DocumentSchema::Inline => serde_json::json!({ "form": "inline" }),
            DocumentSchema::Reference(reference) => serde_json::json!({ "form": "reference", "reference": reference }),
            DocumentSchema::Union => serde_json::json!({ "form": "union" }),
            DocumentSchema::Definition(label) => serde_json::json!({ "form": "definition", "reference": label }),
        });
        let baseline = self.baseline.as_ref().map(|baseline| match baseline {
            AppliedBaseline::Embedded => serde_json::json!({ "form": "darkmatter" }),
            AppliedBaseline::Custom(path) => serde_json::json!({ "form": "custom", "reference": path.display().to_string() }),
        });
        serde_json::json!({
            "document": document,
            "triggers": self.triggers.iter().map(ToString::to_string).collect::<Vec<_>>(),
            "baseline": baseline,
        })
    }
}

/// A trigger's file name, or its full `embedded:{bundle}/{name}` identity
/// for a bundle document, whose bare name would hide the bundle.
fn trigger_display_name(trigger: &TriggerSource) -> String {
    match (trigger.path(), trigger.file_name()) {
        (Some(_), Some(name)) => name.to_string(),
        _ => trigger.to_string(),
    }
}

/// Joins names as prose: `a`, `a and b`, `a, b, and c`.
fn join_names(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} and {second}"),
        [rest @ .., last] => format!("{}, and {last}", rest.join(", ")),
    }
}

/// What `md schema validate` was asked for, beyond its inputs.
#[derive(Debug, Clone, Copy)]
pub struct ValidateOptions<'a> {
    /// `--schema`.
    pub schema: Option<&'a Path>,
    /// `--disable baseline-schema`.
    pub no_baseline_schema: bool,
    /// `--disable schema-triggers`.
    pub no_schema_triggers: bool,
    /// `--quiet`: hide formatted success rows; a data output keeps every file.
    pub quiet: bool,
    /// `--composed`: a recognized agent prompt is judged as a finished
    /// artifact, from its stored values alone.
    pub composed: bool,
    /// `--output`.
    pub output: OutputTarget,
}

/// One input's result.
struct FileResult {
    file: PathBuf,
    document: Option<PathBuf>,
    outcome: FileOutcome,
    findings: Vec<InvalidTriggerFinding>,
}

/// Run `md schema validate`.
///
/// The report is what the command was run to produce, so it is the deliverable
/// on stdout, with every file's record collected before anything prints. A
/// failure of any kind (a file that fails validation, cannot be opened or
/// parsed, or is not admissible YAML; a schema or baseline that cannot be
/// loaded) exits `1`. A data output tells them apart by each record's `error`
/// field. Arguments that cannot work together are usage errors (exit `2`).
///
/// An input whose resolved path ends in `.yaml` or `.yml` (any letter case)
/// is a whole YAML document, validated by the schema it selects (its claimed
/// `kind`, else its root `$schema`) with no baseline and no triggers. A
/// preflight opens every argument before anything is validated and refuses
/// assignments or `--schema` alongside any YAML input. The baseline is loaded
/// only when some input is not YAML.
///
/// At `verbose >= 2` a formatted run's stage timings go to stderr, per document;
/// stdout and the exit status are unaffected.
///
/// A schema trigger discovery skipped as invalid is a warning, never a failure:
/// it is reported once per invocation, on the first file that discovers it,
/// whatever that file's outcome (stderr in a formatted output, the record's
/// `warnings` in a data output).
///
/// A Markdown document the registered `claudine` host runs as an agent prompt
/// ([`registered_prompt_mode`], judged from its stored frontmatter) is checked
/// as a caller launches it, its warnings never failing it; `--composed`
/// checks its stored values as a finished artifact instead. Assignments with
/// `--composed` and such a prompt refuse the run before any file is
/// validated: one `parameters/invalid-value` record per assignment, exit `2`.
pub fn run_validate(inputs: &[String], options: &ValidateOptions<'_>, cli: &Cli, request: &MdRequest) -> Result<()> {
    let usage = |message: &str| -> color_eyre::Report {
        Cli::command().error(clap::error::ErrorKind::ValueValidation, message).into()
    };
    let (files, assignments) = split_inputs(inputs).map_err(|message| usage(&message))?;
    if files.is_empty() {
        return Err(usage("no Markdown or YAML files were provided"));
    }

    // Preflight: every argument is opened, and the batch judged, before any
    // file is validated or any outcome printed.
    let opened: Vec<(Result<OpenedArgument>, bool)> = files
        .iter()
        .map(|file| {
            let opened = open_argument(file, request);
            // An argument that did not open has no resolved path; its own
            // spelling decides whether it would have been YAML.
            let yaml = is_yaml_path(opened.as_ref().map_or(file.as_path(), OpenedArgument::path));
            (opened, yaml)
        })
        .collect();
    let any_yaml = opened.iter().any(|(_, yaml)| *yaml);
    if any_yaml && let Some(message) = yaml_usage_error(&assignments, options.schema) {
        return Err(usage(message));
    }

    let run = CommandRun::begin(options.output, cli.width, WidthRequest::Auto, cli.verbose, DataShape::Object)?;
    if options.composed && !assignments.is_empty() {
        let prompts: Vec<&Path> = files
            .iter()
            .zip(&opened)
            .filter(|(_, (opened, yaml))| {
                !*yaml
                    && opened
                        .as_ref()
                        .is_ok_and(|opened| recognized_prompt(opened, options.no_schema_triggers, request).is_some())
            })
            .map(|(file, _)| file.as_path())
            .collect();
        if !prompts.is_empty() {
            let refusals: Vec<Diagnostic> = prompts.iter().flat_map(|prompt| composed_setter_refusals(prompt, &assignments)).collect();
            let refused = if run.is_data() {
                let value = validate_value(Vec::new(), options.quiet, cli.verbose, request.launch_dir().to_path_buf());
                Ok(Completed::failure(value).with_diagnostics(refusals))
            } else {
                let plain = run.target() == OutputTarget::Plain;
                crate::output::emit_document_entries(&refusals, Some(request.launch_dir()), plain);
                Err(crate::output::report::ReportedExit(2).into())
            };
            // Arguments that cannot work together: a usage error's status,
            // in the envelope a refused schema run reports.
            return run.finish(refused).map_err(|error| match error.downcast_ref::<crate::output::report::ReportedExit>() {
                Some(_) => crate::output::report::ReportedExit(2).into(),
                None => error,
            });
        }
    }
    let result = validate_all(&files, opened, &assignments, options, cli.verbose, request, run.output());
    run.finish(result)
}

type ValidateValue = CommandValue<ValidateData>;

fn validate_all(
    files: &[PathBuf],
    opened: Vec<(Result<OpenedArgument>, bool)>,
    assignments: &[Assignment],
    options: &ValidateOptions<'_>,
    verbose: u8,
    request: &MdRequest,
    output: &ResolvedOutput,
) -> Result<Completed<ValidateValue>> {
    let is_data = output.target.is_data();
    // YAML documents never use the baseline, so a YAML-only batch never
    // loads (or fails on) one.
    let loaded = if opened.iter().any(|(_, yaml)| !*yaml) {
        load_api(options.schema, options.no_baseline_schema, request)
    } else {
        request
            .launch_context()
            .map(|context| (DarkmatterSchemas::new(context.clone()), Baseline::None))
            .map_err(|error| SchemaError::Baseline { message: format!("{error:#}"), source: None })
    };
    let session = slot_session(request, is_data);
    let plain = output.target == OutputTarget::Plain;
    let launch_dir = request.launch_dir().to_path_buf();
    let (api, baseline) = match loaded {
        Ok((api, baseline)) => (api.with_slot_session(std::sync::Arc::clone(&session)), baseline),
        Err(err) => {
            // A baseline holding a slot keeps its own code.
            let code = darkmatter::markdown::schemas::slots::codes::slot_prohibition_code(&err).unwrap_or("dm.schema.baseline");
            let mut diagnostic = output_diagnostic(code, Severity::Error, &err.to_string());
            darkmatter::user_events::document_schema::schema_error(&mut diagnostic, &err, true);
            if !is_data {
                crate::output::emit_document_entries(&[diagnostic], Some(&launch_dir), plain);
                return Err(crate::output::report::ReportedExit(1).into());
            }
            let value = validate_value(Vec::new(), options.quiet, verbose, launch_dir);
            return Ok(Completed::failure(value).with_diagnostics(vec![diagnostic]));
        }
    };

    let mut delivered = DeliveredFindings::default();
    let mut results = Vec::with_capacity(files.len());
    let stderr = (!is_data).then(stderr_terminal);

    for (file, (opened, yaml)) in files.iter().zip(opened) {
        let (outcome, timings, findings, document) = match opened {
            Ok(opened) if yaml => (validate_yaml(&api, &opened, request), None, Vec::new(), Some(opened.into_path())),
            Ok(opened) => {
                let checked =
                    validate_one(&api, &baseline, &opened, assignments, options.no_schema_triggers, options.composed, request);
                (checked.outcome, checked.timings, checked.findings, Some(opened.into_path()))
            }
            Err(err) => (FileOutcome::Unopened(err), None, Vec::new(), None),
        };
        let findings = delivered.first_seen(&findings);
        if let Some(terminal) = &stderr {
            // Warnings, so `--quiet` (which hides successes) keeps them.
            emit_warnings(&findings, Some(&launch_dir), plain);
            // Only a formatted run prompts, so only it can leave an "always
            // allow" that could not be saved.
            for warning in session.take_not_saved_warnings() {
                crate::output::stderr_warning(&warning.message);
            }
            if verbose > 1
                && let Some(timings) = &timings
            {
                emit_timings(file, timings, terminal);
            }
        }
        results.push(FileResult { file: file.clone(), document, outcome, findings });
    }

    let failed = results.iter().any(|result| !matches!(result.outcome, FileOutcome::Validated { report_valid: true, .. }));
    let value = validate_value(results, options.quiet, verbose, launch_dir);
    Ok(if failed { Completed::failure(value) } else { Completed::success(value) })
}

/// The command's value. The terminal and plain report draws a coded outcome's
/// records as log entries, with paths under `launch_dir` relative to it; the
/// portable body keeps the report's Markdown list items.
fn validate_value(results: Vec<FileResult>, quiet: bool, verbose: u8, launch_dir: PathBuf) -> ValidateValue {
    let data = ValidateData { files: results.iter().map(|result| file_record(&result.file, &result.outcome, &result.findings)).collect() };
    // The report's rows are already Markdown list items.
    let plain = pretty_report(&results, quiet, 0, &OutputOptions::new(Width::Unlimited, TerminalProfile::plain()), RecordView::Bullets);
    CommandValue::new(data, prose_document(&plain)).with_terminal(move |options| {
        pretty_report(&results, quiet, verbose, options, RecordView::Entries { launch_dir: &launch_dir })
    })
}

/// How a coded outcome's records are drawn under their file's heading.
#[derive(Clone, Copy)]
enum RecordView<'a> {
    /// Markdown list items, for the portable body.
    Bullets,
    /// Log entries, for a terminal.
    Entries { launch_dir: &'a Path },
}

fn pretty_report(results: &[FileResult], quiet: bool, verbose: u8, options: &OutputOptions, view: RecordView<'_>) -> String {
    let terminal = Terminal::from_output_options(options);
    let mut report = String::new();
    for result in results {
        render_pretty(&mut report, &result.file, result.document.as_deref(), &result.outcome, quiet, verbose, &terminal, view);
    }
    // An error block paints regardless of its terminal.
    if options.terminal_profile.degrades_to_plain() { strip_escape_codes(report) } else { report }
}

/// The command's one schema-slot session: every document's template resolves
/// through it, so a grant decided for one file holds for the rest of the run.
/// Its reads are decided by the `permissions` the launch context names. A
/// formatted run on a terminal asks; a data output never prompts, so an
/// unapproved read is `dm.schema.slot_approval_required`.
fn slot_session(request: &MdRequest, is_data: bool) -> std::sync::Arc<darkmatter::markdown::schemas::slots::SlotSession> {
    use darkmatter::markdown::schemas::slots::SlotSession;
    let data = darkmatter::markdown::compose::DataRuntime::new();
    let mut session = match request.launch_context() {
        Ok(context) => SlotSession::for_context(data, context),
        Err(_) => SlotSession::new(data),
    };
    if !is_data && crate::approval::can_prompt_interactively() {
        session = session.with_handler(std::sync::Arc::new(crate::approval::CliShellApprovalHandler));
    }
    std::sync::Arc::new(session)
}

/// Builds the [`DarkmatterSchemas`] entry point at the launch context with
/// the selected baseline, returned beside it. Each file re-anchors it on its
/// own context.
///
/// The first matching rule selects the baseline:
///
/// 1. `--disable baseline-schema`: none, ignoring `BASELINE_SCHEMA`.
/// 2. `--schema <path>`: that custom baseline, even when
///    `DARKMATTER_NO_BASELINE_SCHEMA` is truthy.
/// 3. A truthy `DARKMATTER_NO_BASELINE_SCHEMA`: none, ignoring
///    `BASELINE_SCHEMA`.
/// 4. `BASELINE_SCHEMA`: that custom baseline.
/// 5. Otherwise the embedded Darkmatter baseline.
///
/// Both variables come from the captured request, never the live process
/// environment. A custom path is a file reference resolved in the launch
/// context, like a document argument, and one that does not resolve or load
/// is an error, never a fallback to the embedded baseline. Removing the
/// baseline leaves document and trigger schemas active.
fn load_api(
    schema: Option<&Path>,
    no_baseline_schema: bool,
    request: &MdRequest,
) -> Result<(DarkmatterSchemas, Baseline), SchemaError> {
    let env = request.snapshot().env();
    let selection = if no_baseline_schema {
        Baseline::None
    } else if let Some(path) = schema {
        Baseline::Custom(path.to_path_buf())
    } else if disables_baseline_schema(env.get(NO_BASELINE_SCHEMA_ENV).map(String::as_str)) {
        Baseline::None
    } else if let Some(path) = env.get(BASELINE_SCHEMA_ENV) {
        Baseline::Custom(PathBuf::from(path))
    } else {
        Baseline::Embedded
    };

    let context = request.launch_context().map_err(|error| SchemaError::Baseline {
        message: format!("{error:#}"),
        source: None,
    })?;
    let api = DarkmatterSchemas::new(context.clone());
    let api = match &selection {
        Baseline::None => api,
        Baseline::Custom(path) => {
            let resolved = resolve_file_path(path, context).map_err(|error| {
                let message = format!("could not load baseline from `{}`: {error:#}", path.display());
                let source = error.downcast::<crate::io::DocumentArgumentError>().ok()
                    .map(|argument| Box::new(argument.into_schema_error()));
                SchemaError::Baseline { message, source }
            })?;
            api.with_baseline_from_file(resolved)?
        }
        Baseline::Embedded => api.with_darkmatter_baseline_json_schema()?,
    };
    Ok((api, selection))
}

/// The [`DarkmatterSchemas`] an ordinary run of `md schema validate` would use,
/// at the launch context: the same baseline selection, with no `--schema`.
///
/// ## Errors
///
/// As [`load_api`].
pub(crate) fn request_schemas(request: &MdRequest) -> Result<DarkmatterSchemas, SchemaError> {
    load_api(None, false, request).map(|(api, _)| api)
}

/// [`request_schemas`] for a document in `context`: its own resolution context,
/// with trigger discovery when it is inside a repository and the request's
/// registered hosts. The caller decides how to report what discovery skipped.
///
/// ## Errors
///
/// As [`load_api`], or when trigger discovery fails.
pub(crate) fn document_schemas(request: &MdRequest, context: biscuit_file::FileResolutionContext) -> Result<DarkmatterSchemas, SchemaError> {
    let hosts = request.registered_hosts(&context);
    let schemas = discover_document_triggers(request_schemas(request)?.with_file_resolution_context(context))?;
    Ok(match hosts {
        Some(hosts) => schemas.with_registered_hosts(hosts),
        None => schemas,
    })
}

/// `schemas` with trigger discovery when its context is inside a repository.
///
/// ## Errors
///
/// When trigger discovery fails.
pub(crate) fn discover_document_triggers(schemas: DarkmatterSchemas) -> Result<DarkmatterSchemas, SchemaError> {
    if schemas.file_resolution_context().repository_root().is_some() { schemas.with_trigger_discovery() } else { Ok(schemas) }
}

/// `schemas` with bare-name schema-root lookup but no triggers when its
/// context is inside a repository (`--disable schema-triggers`).
///
/// ## Errors
///
/// When a schema root cannot be inspected.
pub(crate) fn document_schema_roots(schemas: DarkmatterSchemas) -> Result<DarkmatterSchemas, SchemaError> {
    if schemas.file_resolution_context().repository_root().is_some() { schemas.with_schema_root_lookup() } else { Ok(schemas) }
}

/// The effective schema of `document` from `schemas` (a baseline selection)
/// in the document's `context`, with trigger discovery when
/// `discover_triggers` and the context is inside a repository; `None` when no
/// schema layer applies to the document.
///
/// Passive: the document is not composed, and its `$schema` is read as
/// written, never overlaid by anything a caller supplies.
///
/// ## Errors
///
/// When trigger discovery fails or the document's schema cannot be assembled.
pub(crate) fn effective_document_schema(
    schemas: DarkmatterSchemas,
    document: &Markdown,
    context: FileResolutionContext,
    discover_triggers: bool,
) -> Result<Option<EffectiveSchema>, SchemaError> {
    let schemas = schemas.with_file_resolution_context(context);
    let schemas = if discover_triggers { discover_document_triggers(schemas)? } else { document_schema_roots(schemas)? };
    schemas.effective_for(document)
}

/// The effective schema of `document` with the baseline an ordinary run
/// selects ([`request_schemas`], so `BASELINE_SCHEMA` and
/// `DARKMATTER_NO_BASELINE_SCHEMA` are read from the request's snapshot) and
/// trigger discovery, in the context of the document `opened` names, or the
/// launch context for a document read from stdin.
///
/// The triggers discovery skipped as invalid are returned beside the schema,
/// so a document schema that cannot be assembled still reports them; they are
/// empty when the failure came before discovery.
///
/// ## Errors
///
/// The context builder's error, or a [`SchemaError`] from the baseline,
/// trigger discovery, or the document's schema.
pub(crate) fn select_document_schema(
    document: &Markdown,
    opened: Option<&OpenedArgument>,
    request: &MdRequest,
) -> (Vec<InvalidTriggerFinding>, Result<Option<EffectiveSchema>>) {
    let discovered = (|| -> Result<DarkmatterSchemas> {
        let context = match opened {
            Some(opened) => opened.document_context(request)?,
            None => request.launch_context()?.clone(),
        };
        Ok(document_schemas(request, context)?)
    })();
    match discovered {
        Ok(schemas) => (schemas.discovery_findings().to_vec(), schemas.effective_for(document).map_err(Report::from)),
        Err(error) => (Vec::new(), Err(error)),
    }
}

/// The baseline [`load_api`] selected.
enum Baseline {
    None,
    Custom(PathBuf),
    Embedded,
}

/// One file's validation: its outcome, the schema timings, and the triggers
/// its discovery skipped as invalid.
///
/// The timings accumulate every schema step of the request: trigger
/// discovery, the pre-assignment resolution, and the final validation. They are `None` when the file failed before
/// discovery. The findings are kept whatever the outcome, so a later schema
/// or validation failure still reports them.
struct CheckedFile {
    outcome: FileOutcome,
    timings: Option<ValidationTimings>,
    findings: Vec<InvalidTriggerFinding>,
}

/// Validates a single file, keeping parse and schema failures apart so its
/// record can tell them apart.
///
/// A document the registered host runs as an agent prompt, recognized from
/// its stored frontmatter, is judged in the [`PromptView`] `composed`
/// selects; assignments are values a caller supplied, never the document's
/// own.
fn validate_one(
    api: &DarkmatterSchemas,
    baseline: &Baseline,
    opened: &OpenedArgument,
    assignments: &[Assignment],
    no_schema_triggers: bool,
    composed: bool,
    request: &MdRequest,
) -> CheckedFile {
    let early = |outcome, timings| CheckedFile { outcome, timings, findings: Vec::new() };
    // Legacy-spelling canonicalization: a verbatim `\\?\` result would gain a
    // path segment the gix-derived boundary lacks, disabling trigger discovery.
    let discovery_path = biscuit_file::canonicalize_simplified(opened.path())
        .unwrap_or_else(|_| opened.path().to_path_buf());
    let mut md = match Markdown::try_from(discovery_path.as_path()) {
        Ok(md) => md,
        Err(err) => return early(FileOutcome::ParseError(err.to_string()), None),
    };

    // The document's context resolves its schema `file` values and bounds
    // trigger discovery. A context that cannot be built has no better outcome
    // than the file's parse error.
    let document_context = match request.document_context(Some(opened.reference()), &discovery_path) {
        Ok(context) => context,
        Err(err) => return early(FileOutcome::ParseError(format!("{err:#}")), None),
    };
    let in_repository = document_context.repository_root().is_some();
    let hosts = (!no_schema_triggers).then(|| request.registered_hosts(&document_context)).flatten();
    let mut api = api.clone().with_file_resolution_context(document_context);
    let mut prompt = None;
    if let Some(hosts) = hosts {
        api = api.with_registered_hosts(hosts);
        let selected = api.registered_selection_for(&md);
        request.report_host_diagnostics(&selected.diagnostics);
        prompt = registered_prompt_mode(&selected).zip(selected.selection.registered().cloned());
    }
    let (api, mut timings) = if in_repository && !no_schema_triggers {
        match ValidationTimings::record(|| api.with_trigger_discovery()) {
            (Ok(api), discovery) => (api, discovery),
            (Err(err), discovery) => return early(FileOutcome::schema_error(err, &discovery_path), Some(discovery)),
        }
    } else {
        match document_schema_roots(api) {
            Ok(api) => (api, ValidationTimings::default()),
            Err(err) => return early(FileOutcome::schema_error(err, &discovery_path), None),
        }
    };
    let findings = api.discovery_findings().to_vec();
    let checked = |outcome, timings| CheckedFile { outcome, timings: Some(timings), findings: findings.clone() };
    // The reads the document's templates name are asked about once, before
    // anything resolves. Resolution reports a failed prompt on the reads
    // that reached it.
    if let Err(error) = api.approve_slot_reads(&md) {
        tracing::warn!(%error, "the schema slot reads could not be approved");
    }

    // Recorded before assignments replace any of them.
    let mut authored: std::collections::BTreeSet<String> = md.frontmatter().as_map().keys().cloned().collect();
    if !assignments.is_empty() {
        for assignment in assignments {
            authored.remove(&assignment.path[0]);
        }
        // Build the pre-assignment effective schema solely to coerce assignment
        // RHS values to declared property types. Validation resolves again
        // below because assignments may change trigger activation.
        // Recorded: on a cold request this is where the validator is built,
        // so leaving it out would report the later validation as a cache hit.
        let (effective, preparation) = ValidationTimings::record(|| api.effective_for(&md));
        timings.absorb(preparation);
        let effective = match effective {
            Ok(effective) => effective,
            Err(err) => return checked(FileOutcome::schema_error(err, &discovery_path), timings),
        };
        assignment::apply_all(
            md.frontmatter_mut().as_map_mut(),
            assignments,
            effective.as_ref(),
        );
    }

    let schema_label = if api.user_event_template_prefix(&md).is_some() {
        Some("user-event-template".to_string())
    } else {
        schema_label_from(&md)
    };
    // Resolve again after assignments: assignments may change which trigger
    // arms match, so the pre-assignment schema is only valid for coercion.
    // The schema-presence wording comes from this same preparation.
    let (validated, validation) = ValidationTimings::record(|| match &prompt {
        Some((mode, host)) => validate_prompt(&api, &md, &discovery_path, &authored, *mode, host, composed),
        None => api.validate_summarized(&md).map(|(report, summary)| (report, summary, Vec::new())),
    });
    timings.absorb(validation);
    let outcome = match validated {
        Ok((report, summary, prompt_warnings)) => {
            // A refused lifecycle call is reported as the lifecycle
            // classifies it, as `md compose` reports it, in place of the
            // schema's problems on its scalar.
            let refusals = api.lifecycle_call_refusals(&md, &report);
            let mut problems = report.problems;
            let call_refusals = refusals
                .into_iter()
                .map(|refusal| {
                    let kind = problems.iter().find(|problem| refusal.replaces(problem)).map_or("invalid", kind_str);
                    problems.retain(|problem| !refusal.replaces(problem));
                    CallRefusal { refusal, kind }
                })
                .collect();
            FileOutcome::Validated {
                report_valid: report.valid,
                problems,
                advisories: report.advisories,
                defaults: report.defaults,
                list_findings: Vec::new(),
                call_refusals,
                prompt_warnings,
                schema_label,
                layers: AppliedLayers::for_markdown(summary.layers, &md, baseline),
            }
        }
        Err(err) => FileOutcome::schema_error(err, &discovery_path),
    };
    checked(outcome, timings)
}

/// The agent prompt `opened` is, judged from its stored frontmatter as
/// [`validate_one`] judges it; `None` for any other document, one that does
/// not load, and every document under `--disable schema-triggers`, which
/// loads no registered host.
fn recognized_prompt(opened: &OpenedArgument, no_schema_triggers: bool, request: &MdRequest) -> Option<PromptMode> {
    if no_schema_triggers {
        return None;
    }
    let path = biscuit_file::canonicalize_simplified(opened.path()).unwrap_or_else(|_| opened.path().to_path_buf());
    let md = Markdown::try_from(path.as_path()).ok()?;
    let context = request.document_context(Some(opened.reference()), &path).ok()?;
    let hosts = request.registered_hosts(&context)?;
    let api = DarkmatterSchemas::new(context).with_registered_hosts(hosts);
    registered_prompt_mode(&api.registered_selection_for(&md))
}

/// One `parameters/invalid-value` refusal per assignment: `--composed`
/// judges the values stored in `prompt` (as the user spelled it), which a
/// setter cannot supply.
fn composed_setter_refusals(prompt: &Path, assignments: &[Assignment]) -> Vec<Diagnostic> {
    const INVALID_VALUE: &str = "parameters/invalid-value";
    assignments
        .iter()
        .map(|assignment| {
            let mut record = output_diagnostic(INVALID_VALUE, Severity::Error, &assignment.raw);
            record.source = Some(DiagnosticSource::file_only(Some(prompt.to_path_buf())));
            let detail = serde_json::json!({
                "reason": "composed_setter",
                "property": assignment.path.join("."),
                "setter_argument": assignment.raw,
                "file": prompt.display().to_string(),
            });
            darkmatter::user_events::document::attach(&mut record, INVALID_VALUE, detail, true);
            if let Some(event) = record.user_event() {
                record.message = event.message().to_owned();
            }
            record
        })
        .collect()
}

/// [`DarkmatterSchemas::validate_prompt_summarized`] of `md`, the agent prompt
/// at `path` that `host` runs in `mode`, with its default-view warnings
/// placed in `path`. Only the default view reads the lifecycle; one the host
/// cannot parse is analyzed as empty, which the passive view already grades
/// as uncertain, and the verdict reports what is wrong with it.
fn validate_prompt(
    api: &DarkmatterSchemas,
    md: &Markdown,
    path: &Path,
    authored: &std::collections::BTreeSet<String>,
    mode: PromptMode,
    host: &RegisteredHostProfile,
    composed: bool,
) -> Result<(darkmatter::markdown::schemas::ValidationReport, darkmatter::markdown::schemas::PreparationSummary, Vec<Diagnostic>), SchemaError> {
    if composed {
        return api.validate_prompt_summarized(md, PromptView::Composed).map(|(validation, summary)| (validation.report, summary, Vec::new()));
    }
    let values = darkmatter::markdown::schemas::frontmatter_as_json(md);
    let lifecycle = darkmatter::lifecycle::parse_lifecycle_config_with(&values, path, &host.lifecycle().parse_options(Some(md.frontmatter())))
        .unwrap_or_default();
    let (validation, summary) = api.validate_prompt_summarized(md, PromptView::Run { authored, lifecycle: &lifecycle, mode })?;
    let text = md.shared_loaded_text();
    let mut warnings: Vec<Diagnostic> = validation
        .caller_inputs
        .iter()
        .map(|problem| {
            let position = problem.line.zip(problem.column).map(|(line, column)| (line as usize, column as usize));
            let mut record = located_warning(output_diagnostic("parameters/missing", Severity::Warning, &problem.message), path, text.as_ref(), position, None);
            darkmatter::user_events::document_schema::validation_problem(&mut record, problem, true);
            if let Some(event) = record.user_event() {
                record.message = event.message().to_owned();
            }
            record
        })
        .collect();
    warnings.extend(validation.findings.iter().map(|located| completion_warning(located, path, text.as_ref())));
    Ok((validation.report, summary, warnings))
}

/// A completion finding placed at its declaration in the document's own
/// `$schema` (the supporting alternative's, in a root union), or at the
/// `$schema` reference with the referenced file's declaration related to it;
/// at the document alone when another layer declares it.
fn completion_warning(located: &LocatedRequiredProperty, path: &Path, text: Option<&std::sync::Arc<str>>) -> Diagnostic {
    let declaration = located.declaration.clone().zip(text).map(|(span, text)| {
        let position = darkmatter::config::load::line_column(text, span.start);
        ((position.line, position.column), span)
    });
    let (position, span) = declaration.map_or((None, None), |(position, span)| (Some(position), Some(span)));
    let mut record = located_warning(located.finding.diagnostic(None), path, text, position, span);
    if let Some(referenced) = &located.referenced {
        let mut source = DiagnosticSource::file_only(Some(referenced.file.clone()));
        if let Some((text, range)) = referenced.text.as_deref().zip(referenced.range.clone()) {
            let position = darkmatter::config::load::line_column(text, range.start);
            source.line = Some(position.line);
            source.column = Some(position.column);
        }
        record = record.with_related(darkmatter::findings::DiagnosticRelated {
            message: format!("`{}` is declared here", located.finding.property()),
            source,
        });
        darkmatter::user_events::document::refresh(&mut record);
    }
    record
}

/// `record` at one-based `position` of `path`, keeping the authored line
/// from `text` (the document as loaded) beside it, with the construct at
/// `span` as its anchor when one is known; at `path` alone without a
/// position.
fn located_warning(
    mut record: Diagnostic,
    path: &Path,
    text: Option<&std::sync::Arc<str>>,
    position: Option<(usize, usize)>,
    span: Option<std::ops::Range<usize>>,
) -> Diagnostic {
    let file = Some(path.to_path_buf());
    let Some((line, column)) = position else {
        record.source = Some(DiagnosticSource::file_only(file));
        darkmatter::user_events::document::refresh(&mut record);
        return record;
    };
    record.source = Some(DiagnosticSource::at(file.clone(), line, column));
    let excerpt = text.and_then(|text| match span {
        Some(span) => DiagnosticExcerpt::anchored(file, text, span, line, column),
        None => DiagnosticExcerpt::anchored_line(file, text, line, Some(column), None),
    });
    record.with_excerpt(excerpt)
}

/// Whether `path` names a whole YAML document: its extension is `yaml` or
/// `yml`, ASCII case-insensitively.
fn is_yaml_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("yaml") || extension.eq_ignore_ascii_case("yml"))
}

/// Why a batch holding a YAML document is a usage error, if it is: an
/// assignment edits frontmatter, which a YAML document does not have, and
/// `--schema` replaces a baseline YAML documents never use.
fn yaml_usage_error(assignments: &[Assignment], schema: Option<&Path>) -> Option<&'static str> {
    if !assignments.is_empty() {
        Some("`<prop>=<value>` assignments apply to Markdown frontmatter and cannot be used with a YAML document")
    } else if schema.is_some() {
        Some("`--schema` replaces the Markdown baseline and cannot be used with a YAML document")
    } else {
        None
    }
}

/// Validates one whole YAML document in its own context: its claimed `kind`
/// or root `$schema` selects the schema, and nothing else applies. A schema
/// file whose shape passes is then resolved ([`resolve_schema_file`]), so a
/// template is judged by what its slots return, never as written. A callable
/// catalog (`kind: expression-schema` or `kind: mutation-schema`) never is:
/// its check ends with the catalog reader, so its slots and examples stay
/// passive data.
fn validate_yaml(api: &DarkmatterSchemas, opened: &OpenedArgument, request: &MdRequest) -> FileOutcome {
    let path = biscuit_file::canonicalize_simplified(opened.path()).unwrap_or_else(|_| opened.path().to_path_buf());
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(err) => {
            return FileOutcome::YamlLoadError { message: format!("could not read the file: {err}"), location: None };
        }
    };
    let document = match LoadedYamlDocument::load(&text, &path) {
        Ok(document) => document,
        Err(err) => {
            let location = match &err {
                SchemaError::SchemaDocument { span: Some(span), .. } => {
                    let position = darkmatter::config::load::line_column(&text, span.start);
                    Some((position.line, position.column))
                }
                _ => None,
            };
            let message = match err {
                SchemaError::SchemaDocument { message, .. } => message,
                other => other.to_string(),
            };
            return FileOutcome::YamlLoadError { message, location };
        }
    };
    let context = match request.document_context(Some(opened.reference()), &path) {
        Ok(context) => context,
        Err(err) => return FileOutcome::YamlLoadError { message: format!("{err:#}"), location: None },
    };
    // Registered hosts' `kind: yaml-schema` definitions are the lowest kind
    // tier.
    let hosts = request.registered_hosts(&context);
    let mut api = api.clone().with_file_resolution_context(context);
    if let Some(hosts) = hosts {
        api = api.with_registered_hosts(hosts);
    }
    let (outcome, callable) = match api.validate_loaded_yaml_document(&document) {
        Ok(YamlOutcome::NoSchema) => (
            FileOutcome::Validated {
                report_valid: true,
                problems: Vec::new(),
                advisories: Vec::new(),
                defaults: Vec::new(),
                list_findings: Vec::new(),
                call_refusals: Vec::new(),
                prompt_warnings: Vec::new(),
                schema_label: None,
                layers: AppliedLayers::default(),
            },
            false,
        ),
        Ok(YamlOutcome::Validated(validation)) => {
            let callable = matches!(&validation.route, Route::Kind(kind) if is_callable_kind(kind));
            let list_findings = validation
                .list_findings
                .iter()
                .map(|error| ListFinding { error: error.clone(), position: validation.list_finding_position(error) })
                .collect();
            let outcome = FileOutcome::Validated {
                report_valid: validation.report.valid,
                problems: validation.report.problems,
                advisories: validation.report.advisories,
                defaults: validation.report.defaults,
                list_findings,
                call_refusals: Vec::new(),
                prompt_warnings: Vec::new(),
                layers: AppliedLayers {
                    document: Some(DocumentSchema::Definition(validation.definition.clone())),
                    ..AppliedLayers::default()
                },
                schema_label: Some(validation.definition),
            };
            (outcome, callable)
        }
        Err(err @ SchemaError::CallableCatalog { .. }) => {
            return catalog_outcome(err, &path, &text, api.file_resolution_context());
        }
        Err(err) => return FileOutcome::schema_error(err, &path),
    };
    if callable || !matches!(outcome, FileOutcome::Validated { report_valid: true, .. }) {
        return outcome;
    }
    match resolve_schema_file(&api, &path, &text) {
        Ok(()) => outcome,
        Err(err) => FileOutcome::schema_error(err, &path),
    }
}

/// Whether `kind`, a document's claimed kind, is one of the two callable
/// catalog kinds.
fn is_callable_kind(kind: &str) -> bool {
    use simplified_schema::StandaloneSchemaEnvelope;
    [StandaloneSchemaEnvelope::ExpressionSchema, StandaloneSchemaEnvelope::MutationSchema]
        .into_iter()
        .any(|envelope| envelope.kind() == Some(kind))
}

/// The [`FileOutcome::CallableCatalog`] of `error`, a catalog failure of the
/// document at `path` whose text is `text`, each span converted to a line
/// and column of its source. Built-in coordinates come from the embedded
/// catalog. A checkout path is reported when its text matches that source.
fn catalog_outcome(error: SchemaError, path: &Path, text: &str, context: &FileResolutionContext) -> FileOutcome {
    let SchemaError::CallableCatalog { message, span, related, .. } = &error else {
        return FileOutcome::schema_error(error, path);
    };
    let position = |text: &str, span: &Option<std::ops::Range<usize>>| {
        span.as_ref().map(|span| {
            let position = darkmatter::config::load::line_column(text, span.start);
            (position.line, position.column)
        })
    };
    let at = CatalogMark { message: message.clone(), file: None, position: position(text, span), span: span.clone() };
    let related = related
        .iter()
        .map(|related| {
            if related.file == path {
                return CatalogMark { message: related.message.clone(), file: None, position: position(text, &related.span), span: related.span.clone() };
            }
            let resolved = if related.file.is_absolute() {
                related.file.clone()
            } else {
                context.repository_root().unwrap_or(context.cwd()).join(&related.file)
            };
            let disk = std::fs::read_to_string(&resolved).ok();
            let embedded = darkmatter::markdown::compose::expression::catalog::embedded_catalog_source(&related.file);
            let matches = disk.as_deref().is_some_and(|disk| embedded.is_none_or(|embedded| disk == embedded));
            let file = if matches { resolved } else { related.file.clone() };
            let position = embedded.or(disk.as_deref()).and_then(|source| position(source, &related.span));
            CatalogMark { message: related.message.clone(), file: Some(file), position, span: related.span.clone() }
        })
        .collect();
    FileOutcome::CallableCatalog { error: Box::new(error), at, related }
}

/// Resolves `text`, the schema file at `path` whose shape already passed,
/// as a document naming it would: every `{{ … }}` slot it holds (template
/// constraints and template types) through the run's slot session, after
/// one batched approval of the reads they name, then every import the
/// result needs. A YAML document that is not a schema file has nothing to
/// resolve, and a namespace file is never a schema target (its kind check
/// already resolved it as a host's registration does). A callable catalog
/// never reaches this function ([`validate_yaml`] routes it away).
///
/// ## Errors
///
/// A slot that was refused or failed, or a returned definition or import
/// that does not resolve: the check is unavailable, never a success.
fn resolve_schema_file(api: &DarkmatterSchemas, path: &Path, text: &str) -> Result<(), SchemaError> {
    match simplified_schema::parse_standalone_schema_document(text, path) {
        Ok(Some(document)) if document.envelope != simplified_schema::StandaloneSchemaEnvelope::NamespaceSchema => {}
        _ => return Ok(()),
    }
    // Resolution reports a failed prompt on the reads that reached it.
    if let Err(error) = api.approve_template_reads(&api.schema_file_templates(path, text)) {
        tracing::warn!(%error, "the schema slot reads could not be approved");
    }
    api.resolve_schema_file(path, text).map(drop)
}

/// Writes one document's validation stage timings to stderr.
fn emit_timings(file: &Path, timings: &ValidationTimings, terminal: &Terminal) {
    let triggers = match timings.matched_triggers() {
        [] => "none".to_string(),
        names => escape_prose(&names.join(", ")),
    };
    let summary = format!(
        "<b>Validation timings</b> for {}\\\nmatched triggers: {triggers}\\\ncompile cache: <b>{}</b>",
        escape_prose(&file.display().to_string()),
        timings.compile_cache().name(),
    );
    eprintln!("{}", Prose::new(summary).render(terminal));

    let mut rows: Vec<Vec<TableCellContent>> = timings
        .stages()
        .map(|(stage, elapsed)| vec![stage.name().into(), milliseconds(elapsed).into()])
        .collect();
    rows.push(vec!["unassigned".into(), milliseconds(timings.unassigned()).into()]);
    rows.push(vec!["total".into(), milliseconds(timings.total()).into()]);
    let table = Table::new()
        .with_columns(vec![TableColumn::new("stage"), TableColumn::new("time")])
        .with_data(rows);
    eprintln!("{}", table.render(terminal));
}

fn milliseconds(elapsed: Duration) -> String {
    format!("{:.2} ms", elapsed.as_secs_f64() * 1000.0)
}

/// Splits positional inputs into file paths and parsed assignments. Returns
/// an error message describing the first invalid assignment encountered.
fn split_inputs(inputs: &[String]) -> Result<(Vec<PathBuf>, Vec<Assignment>), String> {
    let mut files = Vec::new();
    let mut assignments = Vec::new();
    for raw in inputs {
        match assignment::classify(raw) {
            PositionalKind::File(p) => files.push(PathBuf::from(p)),
            PositionalKind::Assignment(a) => assignments.push(a),
            PositionalKind::Invalid { raw, message } => {
                return Err(format!("invalid assignment `{raw}`: {message}"));
            }
        }
    }
    Ok((files, assignments))
}

fn schema_label_from(md: &Markdown) -> Option<String> {
    md.frontmatter()
        .as_map()
        .get("$schema")
        .and_then(|value| value.as_str())
        .map(String::from)
}

fn push_row(out: &mut String, row: &str) {
    out.push_str(row);
    out.push('\n');
}

#[allow(clippy::too_many_arguments)]
fn render_pretty(
    out: &mut String,
    file: &Path,
    document: Option<&Path>,
    outcome: &FileOutcome,
    quiet: bool,
    verbose: u8,
    terminal: &Terminal,
    view: RecordView<'_>,
) {
    let link = document_link(file, document);

    match outcome {
        FileOutcome::Validated {
            report_valid: true,
            advisories,
            prompt_warnings,
            layers,
            ..
        } => {
            if quiet {
                return;
            }
            let tail = layers.success_tail();
            let line =
                format!("- <green>✔</green> _<dim>the document</dim>_ {link} _<dim>{tail}</dim>_");
            push_row(out, &Prose::new(line).with_verbosity(verbose).render(terminal));
            for record in prompt_warnings {
                push_prompt_warning_bullet(out, record, terminal);
            }
            for advisory in advisories {
                push_advisory_bullet(out, advisory, terminal);
            }
        }
        FileOutcome::Validated {
            report_valid: false,
            problems,
            advisories,
            list_findings,
            call_refusals,
            prompt_warnings,
            ..
        } => {
            let header = format!(
                "- <red>✗</red> _<dim>the document</dim>_ {link} _<dim>failed schema validation:</dim>_"
            );
            push_row(out, &Prose::new(header).with_verbosity(verbose).render(terminal));
            for problem in problems {
                push_problem_bullet(out, problem, terminal);
            }
            for finding in list_findings {
                push_list_finding_bullet(out, finding, terminal);
            }
            for refused in call_refusals {
                push_call_refusal_bullet(out, &refused.refusal, terminal);
            }
            for record in prompt_warnings {
                push_prompt_warning_bullet(out, record, terminal);
            }
            for advisory in advisories {
                push_advisory_bullet(out, advisory, terminal);
            }
        }
        FileOutcome::Unopened(err) => {
            let header = format!(
                "- <red>✗</red> _<dim>the document</dim>_ {link} _<dim>could not be opened:</dim>_"
            );
            push_row(out, &Prose::new(header).with_verbosity(verbose).render(terminal));
            match unopened_argument(err) {
                Some(argument) => push_row(out, &argument.status_block(terminal).render(terminal)),
                None => {
                    let bullet = format!("    - {}", escape_prose(&format!("{err:#}")));
                    push_row(out, &Prose::new(bullet).render(terminal));
                }
            }
        }
        FileOutcome::ParseError(message) => {
            let header = format!(
                "- <red>✗</red> _<dim>the document</dim>_ {link} _<dim>has unparseable frontmatter:</dim>_"
            );
            push_row(out, &Prose::new(header).with_verbosity(verbose).render(terminal));
            let bullet = format!("    - {}", escape_prose(message));
            push_row(out, &Prose::new(bullet).render(terminal));
        }
        FileOutcome::YamlLoadError { message, location } => {
            let header = format!(
                "- <red>✗</red> _<dim>the document</dim>_ {link} _<dim>is not a valid YAML document:</dim>_"
            );
            push_row(out, &Prose::new(header).with_verbosity(verbose).render(terminal));
            let suffix = match location {
                Some((line, column)) => format!(" <dim>(at line {line}, column {column})</dim>"),
                None => String::new(),
            };
            let bullet = format!("    - {}{suffix}", escape_prose(message));
            push_row(out, &Prose::new(bullet).render(terminal));
        }
        FileOutcome::Slots { diagnostics, .. } => {
            let header = format!(
                "- <red>✗</red> _<dim>the document</dim>_ {link} _<dim>could not be checked: its schema's slots did not resolve:</dim>_"
            );
            push_row(out, &Prose::new(header).with_verbosity(verbose).render(terminal));
            match view {
                RecordView::Bullets => {
                    for diagnostic in diagnostics {
                        push_slot_bullet(out, diagnostic, terminal);
                    }
                }
                RecordView::Entries { launch_dir } => push_slot_entries(out, diagnostics, launch_dir, terminal),
            }
        }
        FileOutcome::SchemaError(err) => {
            let header = format!(
                "- <red>✗</red> _<dim>the document</dim>_ {link} _<dim>has a schema definition error:</dim>_"
            );
            push_row(out, &Prose::new(header).with_verbosity(verbose).render(terminal));
            let block = err.status_block(terminal);
            push_row(out, &block.render(terminal));
        }
        FileOutcome::CallableCatalog { at, related, .. } => {
            let header = format!(
                "- <red>✗</red> _<dim>the document</dim>_ {link} _<dim>is not a valid callable catalog:</dim>_"
            );
            push_row(out, &Prose::new(header).with_verbosity(verbose).render(terminal));
            let bullet = format!(
                "    - <red>error</red> <dim>[{CALLABLE_CATALOG_CODE}]</dim> {} <dim>(at {})</dim>",
                escape_prose(&at.message).replace('\n', "\n      "),
                escape_prose(&mark_location(file, at)),
            );
            push_row(out, &Prose::new(bullet).with_line_breaks(LineBreaks::Hard).render(terminal));
            for mark in related {
                let line = format!(
                    "        <dim>related:</dim> {} <dim>(at {})</dim>",
                    escape_prose(&mark.message),
                    escape_prose(&mark_location(file, mark)),
                );
                push_row(out, &Prose::new(line).render(terminal));
            }
        }
    }
}

/// `mark` as `path:line:column`, or the path alone when it is unlocated;
/// `file` is the validated document as the user spelled it.
fn mark_location(file: &Path, mark: &CatalogMark) -> String {
    let path = mark.file.as_deref().unwrap_or(file).display();
    match mark.position {
        Some((line, column)) => format!("{path}:{line}:{column}"),
        None => path.to_string(),
    }
}

/// `mark`'s data record: its message, file, line, column, and byte span;
/// `file` is the validated document as the user spelled it.
fn mark_record(file: &Path, mark: &CatalogMark) -> serde_json::Value {
    serde_json::json!({
        "message": mark.message,
        "file": mark.file.as_deref().unwrap_or(file).to_string_lossy(),
        "line": mark.position.map(|(line, _)| line),
        "column": mark.position.map(|(_, column)| column),
        "span": mark.span,
    })
}

/// One slot's record: its message, code, and position, then the grants any
/// one of which would allow its read.
fn push_slot_bullet(out: &mut String, diagnostic: &darkmatter::markdown::compose::expression::Diagnostic, terminal: &Terminal) {
    let location = diagnostic
        .source
        .as_ref()
        .map(|source| {
            let file = source.file.as_ref().map(|file| file.display().to_string()).unwrap_or_default();
            match (source.line, source.column) {
                (Some(line), Some(column)) => format!(" <dim>(at {} line {line}, column {column})</dim>", escape_prose(&file)),
                _ if !file.is_empty() => format!(" <dim>(in {})</dim>", escape_prose(&file)),
                _ => String::new(),
            }
        })
        .unwrap_or_default();
    let bullet = format!(
        "    - <red>error</red> <dim>[{}]</dim> {}{location}",
        escape_prose(&diagnostic.code),
        escape_prose(&diagnostic.message).replace('\n', "\n      "),
    );
    push_row(out, &Prose::new(bullet).with_line_breaks(LineBreaks::Hard).render(terminal));
    for grant in diagnostic.grants_needed.iter().flatten() {
        let line = format!(
            "        <dim>allowed by:</dim> {} {} <dim>({})</dim>",
            grant.kind,
            escape_prose(&grant.target),
            grant.scope
        );
        push_row(out, &Prose::new(line).render(terminal));
    }
}

/// The cells a log entry sits in from its file's heading, where a bullet's
/// text started.
const ENTRY_INDENT: usize = 4;

/// `diagnostics` as log entries under their file's heading, each grant that
/// would allow a read shown beside its record as the bullets showed it.
fn push_slot_entries(
    out: &mut String,
    diagnostics: &[darkmatter::markdown::compose::expression::Diagnostic],
    launch_dir: &Path,
    terminal: &Terminal,
) {
    let records: Vec<_> = diagnostics
        .iter()
        .map(|diagnostic| {
            diagnostic.grants_needed.iter().flatten().fold(diagnostic.clone(), |record, grant| {
                record.with_display_note(format!("allowed by: {} {} ({})", grant.kind, grant.target, grant.scope))
            })
        })
        .collect();
    let mut narrowed = terminal.clone();
    if let Some(columns) = terminal.columns() {
        narrowed.set_output_width(Width::Columns(columns.saturating_sub(ENTRY_INDENT as u32).max(20)));
    }
    let pad = " ".repeat(ENTRY_INDENT);
    for line in crate::output::document_entries_text(&records, Some(launch_dir), &narrowed).lines() {
        if line.is_empty() {
            out.push('\n');
        } else {
            push_row(out, &format!("{pad}{line}"));
        }
    }
}

fn push_advisory_bullet(out: &mut String, advisory: &SchemaAdvisory, terminal: &Terminal) {
    let bullet = format!(
        "    - <yellow>warning</yellow> <dim>[{}/{}]</dim> {}",
        advisory.source(),
        advisory.code(),
        escape_prose(&advisory.message()),
    );
    push_row(out, &Prose::new(bullet).render(terminal));
}

/// Renders one `ValidationProblem` as an indented Prose list item, with the
/// offending property name (or root-union arm) prefix and an optional
/// source-location suffix.
fn push_problem_bullet(out: &mut String, problem: &ValidationProblem, terminal: &Terminal) {
    let mut prefix_parts: Vec<String> = Vec::new();
    if let Some(arm_index) = problem.arm_index {
        prefix_parts.push(format!("arm[{arm_index}]:"));
    }
    if !problem.path.is_empty() {
        prefix_parts.push(format!(
            "<inverse>{}</inverse>",
            escape_prose(strip_pointer_prefix(&problem.path))
        ));
    } else if let Some(property) = problem.property.as_deref() {
        prefix_parts.push(format!("<inverse>{}</inverse>", escape_prose(property)));
    } else if problem.arm_index.is_none() {
        prefix_parts.push("<inverse>root</inverse>".to_string());
    }
    let prefix = if prefix_parts.is_empty() {
        String::new()
    } else {
        format!("{} ", prefix_parts.join(" "))
    };

    let location = format_location(problem);
    let location_suffix = if location.is_empty() {
        String::new()
    } else {
        format!(" <dim>(at {location})</dim>")
    };

    let message = trim_redundant_property_prefix(&problem.message, problem.property.as_deref());
    // A message's own `hint:` row stays a row, indented under its bullet.
    let message = escape_prose(message).replace('\n', "\n      ");
    let bullet = format!("    - {prefix}{message}{location_suffix}");
    push_row(out, &Prose::new(bullet).with_line_breaks(LineBreaks::Hard).render(terminal));

    // Surface the declared property description on its own dimmed sub-line,
    // one indent level beneath the bullet (Decision #7). Enrichment already
    // suppressed empty / message-equal descriptions, so a `Some` here renders.
    if let Some(description) = problem.description.as_deref() {
        let sub_line = format!("        <dim>{}</dim>", escape_prose(description));
        push_row(out, &Prose::new(sub_line).render(terminal));
    }
    // What to do instead, when the schema proves it: a removed key's
    // replacement, or the declared key an unknown key resembles.
    if let Some(hint) = problem.hint.as_deref() {
        let sub_line = format!("        <dim>hint:</dim> {}", Prose::escape_text_outside_code_spans(hint));
        push_row(out, &Prose::new(sub_line).render(terminal));
    }
    // The stable class of a failed `file` value (R5), on its own sub-line.
    if let Some(reference) = problem.file_reference.as_ref() {
        let sub_line = format!(
            "        <dim>failure:</dim> {}",
            darkmatter::markdown::errors::resolution_failure_name(reference.resolution_failure())
        );
        push_row(out, &Prose::new(sub_line).render(terminal));
    }
    // A value a schema default supplied is repaired in the schema, not in
    // the frontmatter that never held it.
    if let Some(applied) = problem.default.as_ref() {
        let sub_line = format!(
            "        <dim>hint:</dim> {}",
            Prose::escape_text_outside_code_spans(&darkmatter::markdown::errors::schema_default_repair(applied))
        );
        push_row(out, &Prose::new(sub_line).render(terminal));
    }
    // A namespace category rule names where the author fixes it, which may
    // be an imported library, and the entry or list it was checked against.
    if let Some(ValidationEvidence::NamespaceCategory(error)) = &problem.evidence {
        let sub_line = format!("        <dim>at:</dim> {}", escape_prose(&category_site_location(&error.site)));
        push_row(out, &Prose::new(sub_line).render(terminal));
        for site in &error.related {
            let sub_line = format!(
                "        <dim>related:</dim> {} <dim>(at {})</dim>",
                escape_prose(&site.related_note()),
                escape_prose(&category_site_location(site)),
            );
            push_row(out, &Prose::new(sub_line).render(terminal));
        }
    }
}

/// A list finding: its pointer, code, message, and position.
fn push_list_finding_bullet(out: &mut String, finding: &ListFinding, terminal: &Terminal) {
    let property = strip_pointer_prefix(finding.error.property());
    let property = if property.is_empty() { "root" } else { property };
    let location = match finding.position {
        Some((line, column)) => format!(" <dim>(at line {line}, column {column})</dim>"),
        None => String::new(),
    };
    let bullet = format!(
        "    - <inverse>{}</inverse> <dim>[{}]</dim> {}{location}",
        escape_prose(property),
        finding.error.code(),
        escape_prose(finding.error.message()),
    );
    push_row(out, &Prose::new(bullet).with_line_breaks(LineBreaks::Hard).render(terminal));
}

/// A refused lifecycle call: its pointer, registered code, message, and the
/// offending operand's position.
fn push_call_refusal_bullet(out: &mut String, refusal: &LifecycleCallRefusal, terminal: &Terminal) {
    let record = refusal.diagnostic();
    let location = match record.source.as_ref().map(|source| (source.line, source.column)) {
        Some((Some(line), Some(column))) => format!(" <dim>(at line {line}, column {column})</dim>"),
        Some((Some(line), None)) => format!(" <dim>(at line {line})</dim>"),
        _ => String::new(),
    };
    let bullet = format!(
        "    - <inverse>{}</inverse> <dim>[{}]</dim> {}{location}",
        escape_prose(strip_pointer_prefix(&refusal.pointer().as_pointer_string())),
        escape_prose(&registered_code(record)),
        escape_prose(&record.message).replace('\n', "\n      "),
    );
    push_row(out, &Prose::new(bullet).with_line_breaks(LineBreaks::Hard).render(terminal));
}

/// A recognized prompt's warning: its registered code, message, and the
/// authored position it names.
fn push_prompt_warning_bullet(out: &mut String, record: &Diagnostic, terminal: &Terminal) {
    let location = match record.source.as_ref().map(|source| (source.line, source.column)) {
        Some((Some(line), Some(column))) => format!(" <dim>(at line {line}, column {column})</dim>"),
        Some((Some(line), None)) => format!(" <dim>(at line {line})</dim>"),
        _ => String::new(),
    };
    let bullet = format!(
        "    - <yellow>warning</yellow> <dim>[{}]</dim> {}{location}",
        escape_prose(&registered_code(record)),
        escape_prose(&record.message).replace('\n', "\n      "),
    );
    push_row(out, &Prose::new(bullet).with_line_breaks(LineBreaks::Hard).render(terminal));
}

/// The registered code a classified record's event carries, else its own code.
fn registered_code(record: &darkmatter::markdown::compose::expression::Diagnostic) -> String {
    record.event.occurrence().map_or_else(|| record.code.clone(), |event| event.facts().classification.as_str().to_string())
}

/// When `jsonschema` reports a `Required` failure, the message already starts
/// with the quoted property name (e.g. `"name" is a required property`). Since
/// we now surface that name as the bullet prefix, strip the duplicate from the
/// message so it reads naturally: `name is a required property`.
fn trim_redundant_property_prefix<'a>(message: &'a str, property: Option<&str>) -> &'a str {
    let Some(name) = property else {
        return message;
    };
    let quoted = format!("\"{name}\" ");
    message.strip_prefix(&quoted).unwrap_or(message)
}

/// Strips the leading `/` from a JSON pointer so the prefix reads as a
/// human-friendly property reference (`age` rather than `/age`,
/// `tags/2` rather than `/tags/2`).
fn strip_pointer_prefix(pointer: &str) -> &str {
    pointer.strip_prefix('/').unwrap_or(pointer)
}

/// Builds the styled, OSC8-hyperlinked Prose markup for a document. The
/// visible label is the argument as the user spelled it; the underlying
/// `file://` href is the absolute file it opened (`document`), so `@doc.md`
/// links to the file it found. An argument that opened nothing links to its
/// own absolute spelling. Without OSC 8 support the row shows the label
/// alone, and `label <file://…>` at `-v`.
fn document_link(file: &Path, document: Option<&Path>) -> String {
    let target = document.unwrap_or(file);
    let absolute = std::path::absolute(target).unwrap_or_else(|_| target.to_path_buf());
    format!(
        "<blue>[{label}](file://{href})</blue>",
        label = file.display(),
        href = absolute.display(),
    )
}

/// One file's data record. `warnings` holds the discovery findings first
/// (discovery runs before validation), then the schema advisories, and is
/// present on any outcome that has one.
fn file_record(file: &Path, outcome: &FileOutcome, findings: &[InvalidTriggerFinding]) -> serde_json::Value {
    use serde_json::json;

    let mut warnings_json: Vec<serde_json::Value> = findings
        .iter()
        .map(|finding| serde_json::to_value(FindingRow::from(finding)).expect("a finding row is JSON"))
        .collect();
    let file_str = file.to_string_lossy().into_owned();
    let mut value = match outcome {
        FileOutcome::Validated {
            report_valid,
            problems,
            advisories,
            defaults,
            list_findings,
            call_refusals,
            prompt_warnings,
            schema_label,
            layers,
        } => {
            let mut problems_json: Vec<serde_json::Value> = problems
                .iter()
                .map(|p| {
                    let mut problem = json!({
                        "path": p.path,
                        "property": p.property,
                        "message": p.message,
                        "kind": kind_str(p),
                        "line": p.line,
                        "column": p.column,
                        "arm_index": p.arm_index,
                        "description": p.description,
                    });
                    if let Some(applied) = &p.default {
                        problem["default"] = applied_default_record(applied);
                    }
                    // Present only when the schema proves one, so a problem
                    // without a hint keeps its existing record.
                    if let Some(hint) = &p.hint {
                        problem["hint"] = hint.as_str().into();
                    }
                    if let Some(ValidationEvidence::NamespaceCategory(error)) = &p.evidence {
                        category_problem_fields(&mut problem, p, error);
                    }
                    problem
                })
                .collect();
            problems_json.extend(list_findings.iter().map(list_finding_record));
            problems_json.extend(call_refusals.iter().map(call_refusal_record));
            // Each the registered event a host would send for it.
            warnings_json.extend(
                prompt_warnings.iter().map(|record| serde_json::to_value(record).expect("a classified record is JSON")),
            );
            warnings_json.extend(advisories.iter().map(|advisory| {
                json!({
                    "source": advisory.source(),
                    "code": advisory.code(),
                    "path": advisory.path(),
                    "message": advisory.message(),
                })
            }));
            let mut record = json!({
                "file": file_str,
                "valid": report_valid,
                "schema": schema_label,
                "layers": layers.to_json(),
                "problems": problems_json,
            });
            if !defaults.is_empty() {
                record["defaults"] = defaults.iter().map(applied_default_record).collect();
            }
            record
        }
        FileOutcome::Unopened(err) => json!({
            "file": file_str,
            "valid": false,
            "schema": serde_json::Value::Null,
            "error": "file_reference",
            "failure": unopened_argument(err)
                .map(|argument| resolution_failure_name(argument.resolution_failure())),
            "message": format!("{err:#}"),
            "problems": [],
        }),
        FileOutcome::ParseError(message) => json!({
            "file": file_str,
            "valid": false,
            "schema": serde_json::Value::Null,
            "error": "frontmatter_parse",
            "message": message,
            "problems": [],
        }),
        FileOutcome::YamlLoadError { message, location } => json!({
            "file": file_str,
            "valid": false,
            "schema": serde_json::Value::Null,
            "error": "yaml_parse",
            "message": message,
            "line": location.map(|(line, _)| line),
            "column": location.map(|(_, column)| column),
            "problems": [],
        }),
        FileOutcome::Slots { error, diagnostics } => {
            let mut grants_needed: Vec<&darkmatter::markdown::compose::expression::GrantNeeded> = Vec::new();
            for grant in diagnostics.iter().filter_map(|diagnostic| diagnostic.grants_needed.as_ref()).flatten() {
                if !grants_needed.contains(&grant) {
                    grants_needed.push(grant);
                }
            }
            let mut record = json!({
                "file": file_str,
                "valid": false,
                "schema": serde_json::Value::Null,
                "error": "slots",
                "message": error.to_string(),
                "problems": [],
                "diagnostics": diagnostics,
            });
            if !grants_needed.is_empty() {
                record["grants_needed"] = json!(grants_needed);
            }
            record
        }
        FileOutcome::SchemaError(err) => {
            let mut record = json!({
                "file": file_str,
                "valid": false,
                "schema": serde_json::Value::Null,
                "error": "schema",
                "message": err.to_string(),
                "problems": [],
            });
            // A slot where none may appear (a kind definition) names its code.
            if let Some(code) = darkmatter::markdown::schemas::slots::codes::slot_prohibition_code(err) {
                record["code"] = json!(code);
            }
            // A registered host's conflicting triggers name both files.
            if let SchemaError::HostTriggerConflict(conflict) = err.as_ref() {
                record["code"] = json!(darkmatter::config::registration::merge::HOST_TRIGGER_CONFLICT_CODE);
                record["related"] = json!([conflict.first.display().to_string(), conflict.second.display().to_string()]);
            }
            record
        }
        FileOutcome::CallableCatalog { error, at, related } => json!({
            "file": file_str,
            "valid": false,
            "schema": serde_json::Value::Null,
            "error": "schema",
            "code": CALLABLE_CATALOG_CODE,
            "message": error.to_string(),
            "line": at.position.map(|(line, _)| line),
            "column": at.position.map(|(_, column)| column),
            "span": at.span,
            "related": related.iter().map(|mark| mark_record(file, mark)).collect::<Vec<_>>(),
            "problems": [],
        }),
    };
    if !warnings_json.is_empty() {
        value
            .as_object_mut()
            .expect("every outcome is a JSON object")
            .insert("warnings".to_string(), warnings_json.into());
    }
    // The record's keys are alphabetical, a published contract that predates
    // `serde_json/preserve_order`.
    value.sort_all_objects();
    value
}

/// One default's data record: where it stands in, its value, and where the
/// schema declares it.
fn applied_default_record(applied: &AppliedDefault) -> serde_json::Value {
    let mut record = serde_json::json!({
        "path": applied.path.to_string(),
        "value": applied.value,
        "schema_location": applied.pointer,
    });
    if let Some(file) = applied.origin.as_ref().and_then(simplified_schema::SchemaOrigin::file) {
        record["schema_file"] = file.to_string_lossy().into_owned().into();
    }
    record
}

/// A list finding's problem record: its pointer, message, and position
/// as a schema problem's, plus its `dm.list.*` code and typed detail.
fn list_finding_record(finding: &ListFinding) -> serde_json::Value {
    let error = &finding.error;
    let kind = match error.reason() {
        Some(ListReason::Missing) => "missing",
        Some(ListReason::Null | ListReason::WrongType) => "type",
        _ => "invalid",
    };
    serde_json::json!({
        "path": error.property(),
        // As a schema problem's: only a missing value names its property.
        "property": (kind == "missing").then(|| error.key()).flatten(),
        "message": error.message(),
        "kind": kind,
        "line": finding.position.map(|(line, _)| line),
        "column": finding.position.map(|(_, column)| column),
        "code": error.code().as_str(),
        "detail": error.detail(),
    })
}

/// A refused lifecycle call's problem record: its scalar's pointer and the
/// replaced schema problem's kind, with the lifecycle record's message,
/// registered `code`, typed `detail`, and the offending operand's position.
fn call_refusal_record(refused: &CallRefusal) -> serde_json::Value {
    let record = refused.refusal.diagnostic();
    let source = record.source.as_ref();
    serde_json::json!({
        "path": refused.refusal.pointer().as_pointer_string(),
        "property": serde_json::Value::Null,
        "message": record.message,
        "kind": refused.kind,
        "line": source.and_then(|source| source.line),
        "column": source.and_then(|source| source.column),
        "code": registered_code(record),
        "detail": record.event.occurrence().map(|event| event.facts().detail().clone()),
    })
}

/// A namespace category problem's registered event `code` and `detail`,
/// its primary `location`, and its `related` sites. The event is the
/// library's own projection, so this row and the event a host sends for the
/// same failure cannot drift.
fn category_problem_fields(record: &mut serde_json::Value, problem: &ValidationProblem, error: &NamespaceCategoryError) {
    let mut projected = darkmatter::findings::Diagnostic::projected(
        "dm.schema.kind_check",
        darkmatter::findings::Severity::Error,
        problem.message.clone(),
        None,
    );
    darkmatter::user_events::document_schema::validation_problem(&mut projected, problem, true);
    if let Some(occurrence) = projected.event.occurrence() {
        record["code"] = occurrence.facts().classification.as_str().into();
        record["detail"] = occurrence.facts().detail().clone();
    }
    record["location"] = category_site_record(&error.site);
    record["related"] = error
        .related
        .iter()
        .map(|site| {
            let mut related = category_site_record(site);
            related["message"] = site.related_note().into();
            related["span"] = serde_json::json!(site.position.as_ref().map(|position| &position.span));
            related
        })
        .collect();
}

/// `site`'s file, line, and column, the column counted in characters.
fn category_site_record(site: &CategorySite) -> serde_json::Value {
    let position = category_site_position(site);
    serde_json::json!({
        "file": site.file.to_string_lossy(),
        "line": position.map(|(line, _)| line),
        "column": position.map(|(_, column)| column),
    })
}

/// `site` as `path:line:column`, or the path alone when it is unlocated.
fn category_site_location(site: &CategorySite) -> String {
    match category_site_position(site) {
        Some((line, column)) => format!("{}:{line}:{column}", site.file.display()),
        None => site.file.display().to_string(),
    }
}

/// The 1-based line and character column of `site`, as host registration
/// counts them.
fn category_site_position(site: &CategorySite) -> Option<(usize, usize)> {
    site.position.as_ref().map(|position| (position.line, position.character_column()))
}

/// Stable lowercase token for a problem's kind, used in a data output; a YAML
/// document kind's own check is `kind_check` whatever its underlying kind.
fn kind_str(problem: &ValidationProblem) -> &'static str {
    if problem.code == ValidationProblemCode::KindCheck {
        return "kind_check";
    }
    match problem.kind {
        ValidationProblemKind::Missing => "missing",
        ValidationProblemKind::Type => "type",
        ValidationProblemKind::Invalid => "invalid",
    }
}

/// The problem's position in the complete document; the column is a 1-based
/// UTF-8 byte column.
fn format_location(problem: &ValidationProblem) -> String {
    match (problem.line, problem.column) {
        (Some(line), Some(column)) => format!("line {line}, column {column}"),
        (Some(line), None) => format!("line {line}"),
        (None, _) => String::new(),
    }
}

/// Escape text so it renders exactly as written inside Prose markup; code
/// spans it marks with backticks stay literal.
fn escape_prose(input: &str) -> String {
    Prose::escape_text_outside_code_spans(input)
}

/// The typed argument error inside an [`FileOutcome::Unopened`] report.
fn unopened_argument(err: &color_eyre::eyre::Report) -> Option<&DocumentArgumentError> {
    err.chain().find_map(|cause| cause.downcast_ref::<DocumentArgumentError>())
}

#[cfg(test)]
mod tests {
    //! The prompted path of [`resolve_schema_file`]: a terminal's handler is
    //! asked about the reads a schema file's slots name before anything is
    //! read, through the same seam the CLI's terminal handler implements.

    use super::*;
    use darkmatter::markdown::compose::shell_expansion::{ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest};
    use darkmatter::markdown::compose::{DataRuntime, ShellExpansionError};
    use darkmatter::markdown::schemas::slots::SlotSession;
    use darkmatter::markdown::schemas::slots::grants::{GrantDecision, GrantScope, GrantTarget, SlotGrantDecision, SlotGrantRequest};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    const SCHEMA: &str = "kind: schema\n$schema:\n    status: \"{{ load_data('./status.yaml', '{ type: string }').type }}(required)\"\n";

    /// Answers every slot read with a once-only file grant when `allow`,
    /// and with a deny otherwise, counting the batches it was asked.
    struct Scripted {
        allow: bool,
        asked: AtomicUsize,
    }

    #[derive(Default)]
    struct BrokenApproval(AtomicUsize);

    impl ShellApprovalHandler for BrokenApproval {
        fn approve(&self, _: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
            unreachable!("schema reads use the slot approval path")
        }

        fn approve_slot_reads(&self, _: &[SlotGrantRequest]) -> Result<Vec<SlotGrantDecision>, ShellExpansionError> {
            use darkmatter::markdown::compose::shell_expansion::PolicyIoTarget;
            self.0.fetch_add(1, Ordering::Relaxed);
            Err(ShellExpansionError::PolicyIo {
                target: PolicyIoTarget::ApprovalOutput,
                source: std::io::Error::other("prompt write failed"),
            })
        }
    }

    impl ShellApprovalHandler for Scripted {
        fn approve(&self, _request: ShellApprovalRequest) -> Result<ShellApprovalDecision, ShellExpansionError> {
            Ok(ShellApprovalDecision::Deny)
        }

        fn approve_slot_reads(&self, requests: &[SlotGrantRequest]) -> Result<Vec<SlotGrantDecision>, ShellExpansionError> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            let wanted = if self.allow { GrantDecision::Allow } else { GrantDecision::Deny };
            Ok(requests
                .iter()
                .map(|request| {
                    request
                        .choices
                        .iter()
                        .find(|grant| grant.decision == wanted && grant.scope == GrantScope::Once && matches!(grant.target, GrantTarget::File(_)))
                        .map_or(SlotGrantDecision::Unanswered, SlotGrantDecision::from_grant)
                })
                .collect())
        }
    }

    /// `schema.yaml` and its `status.yaml` type in a temp folder outside any
    /// repository, with no configuration pre-approving a read, resolved by
    /// the CLI's function under `handler`.
    fn resolve_under(handler: Arc<dyn ShellApprovalHandler>) -> Result<(), SchemaError> {
        let temp = tempfile::tempdir().expect("temp dir");
        let root = biscuit_file::canonicalize_simplified(temp.path()).expect("canonical temp dir");
        std::fs::write(root.join("status.yaml"), "type: enum(draft, published)\n").expect("write");
        let path = root.join("schema.yaml");
        std::fs::write(&path, SCHEMA).expect("write");
        let context = FileResolutionContext::new(&root).with_env(std::collections::HashMap::new());
        let session = SlotSession::new(DataRuntime::new()).with_handler(handler);
        let api = DarkmatterSchemas::new(context).with_slot_session(Arc::new(session));
        resolve_schema_file(&api, &path, SCHEMA)
    }

    #[test]
    fn an_approving_handler_is_asked_once_and_the_schema_file_resolves() {
        let handler = Arc::new(Scripted { allow: true, asked: AtomicUsize::new(0) });
        resolve_under(handler.clone()).expect("the approved read resolves");
        assert_eq!(handler.asked.load(Ordering::SeqCst), 1, "one batched prompt before resolution");
    }

    #[test]
    fn a_denying_handler_leaves_the_schema_file_unavailable_with_the_denied_code() {
        let handler = Arc::new(Scripted { allow: false, asked: AtomicUsize::new(0) });
        let error = resolve_under(handler).expect_err("a denied read never resolves");
        let diagnostics = darkmatter::markdown::compose::report_diagnostics::template_diagnostics(&error, Path::new("schema.yaml"))
            .expect("a slot failure has slot records");
        let codes: Vec<&str> = diagnostics.iter().map(|diagnostic| diagnostic.code.as_str()).collect();
        assert_eq!(codes, ["dm.schema.slot_denied"], "{error}");
    }

    fn assert_approval_failure(diagnostics: &[darkmatter::findings::Diagnostic]) {
        assert_eq!(diagnostics.len(), 1);
        let event = serde_json::to_value(&diagnostics[0]).unwrap();
        assert_eq!(event["code"], "schema/not-approved", "{event}");
        assert_eq!(event["cause"]["code"], "system/file/not-writable", "{event}");
        assert_eq!(event["cause"]["detail"]["stream"], "stderr", "{event}");
        assert!(event["cause"].get("location").is_none(), "{event}");
    }

    #[test]
    fn yaml_schema_validation_retains_a_failed_approval_batch() {
        let handler = Arc::new(BrokenApproval::default());
        let error = resolve_under(handler.clone()).expect_err("a failed approval prevents validation");
        assert_eq!(handler.0.load(Ordering::Relaxed), 1, "a failed batch is not asked again");
        let records = darkmatter::markdown::compose::report_diagnostics::template_diagnostics(&error, Path::new("schema.yaml")).unwrap();
        assert_approval_failure(&records);
    }

    #[test]
    fn markdown_schema_validation_retains_a_failed_approval_batch() {
        let temp = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(temp.path()).unwrap();
        let document = root.join("doc.md");
        std::fs::write(&document, "---\n$schema: ./schema.yaml\nstatus: draft\n---\nBody.\n").unwrap();
        std::fs::write(root.join("schema.yaml"), SCHEMA).unwrap();
        std::fs::write(root.join("status.yaml"), "type: enum(draft, published)\n").unwrap();
        let request = MdRequest::new(darkmatter::markdown::compose::RequestSnapshot::new(&root));
        let opened = open_argument(&document, &request).unwrap();
        let handler = Arc::new(BrokenApproval::default());
        let session = SlotSession::new(DataRuntime::new()).with_handler(handler.clone());
        let api = DarkmatterSchemas::new(FileResolutionContext::new(&root)).with_slot_session(Arc::new(session));
        let checked = validate_one(&api, &Baseline::None, &opened, &[], true, false, &request);
        assert_eq!(handler.0.load(Ordering::Relaxed), 1, "a failed batch is not asked again");
        let FileOutcome::Slots { diagnostics, .. } = checked.outcome else { panic!("a failed approval prevents validation") };
        assert_approval_failure(&diagnostics);
    }
}
