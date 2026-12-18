//! `md schema triggers` implementation.

use biscuit_terminal::components::list::OrderedList;
use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::output::{OutputTarget, WidthRequest};
use biscuit_terminal::terminal::Terminal;
use renderable::markdown::code_span;
use renderable::OutputOptions;
use color_eyre::eyre::Result;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::output::command::{CommandValue, TriggerRegisteredData, TriggersData, prose_document};
use crate::args::Cli;
use crate::commands::trigger_findings::finding_diagnostic;
use crate::io::{DocumentOutsideRepository, open_argument};
use crate::output::command::{CommandRun, Completed, DataShape};
use crate::request::MdRequest;
use darkmatter::markdown::compose::report_diagnostics::schema_error_diagnostics;
use darkmatter::markdown::schemas::{DarkmatterSchemas, RegisteredTrace};
use simplified_schema::HostTriggerConflict;
use simplified_schema::roots::{InvalidSchemasDir, SchemaSearchRoot, SchemaRootKind, SchemaRootState};
use simplified_schema::triggers::{InvalidTriggerFinding, RegistrationMode, TriggerTrace, TriggerTraceEntry, trace_registry};
use std::path::Path;

/// Reports the five schema roots, shadowing, the triggers discovery skipped as
/// invalid, and condition-by-condition trigger results.
///
/// Formatted output writes each classified warning to stderr and identifies
/// its active code in the stdout trace. Data output keeps the trace's native
/// result fields and adds the classified diagnostic records.
///
/// A registered host whose matched triggers conflict fails the run (exit 1):
/// the trace still lists every match, names the conflict with both trigger
/// files, and a data output carries its `schema/conflict` record,
/// the refusal `md schema validate` and `md compose` give the document.
pub fn run_triggers(file: &Path, output: OutputTarget, cli: &Cli, request: &MdRequest) -> Result<()> {
    let skeleton = TriggersData {
        file: Some(file.display().to_string()),
        roots: Vec::new(),
        shadowed: Vec::new(),
        skipped: Vec::new(),
        triggers: Vec::new(),
        registered: None,
    };
    let mut run = CommandRun::begin(output, cli.width, WidthRequest::Auto, cli.verbose, DataShape::typed(&skeleton))?;
    let result = triggers_value(&mut run, file, request);
    run.finish(result)
}

fn triggers_value(run: &mut CommandRun, file: &Path, request: &MdRequest) -> Result<Completed<CommandValue<TriggersData>>> {
    let is_data = run.is_data();
    // The argument resolves first, so a tree escape or malformed reference is
    // `InvalidReference` rather than a later missing-repository error.
    let opened = open_argument(file, request)?;
    run.set_document(opened.path());
    // Legacy-spelling canonicalization: a verbatim `\\?\` result would gain a
    // path segment the gix-derived repository root lacks.
    let document_path = biscuit_file::canonicalize_simplified(opened.path())
        .unwrap_or_else(|_| opened.path().to_path_buf());
    let markdown = Markdown::try_from(document_path.as_path())?;
    let context = request.document_context(Some(opened.reference()), &document_path)?;
    if context.repository_root().is_none() {
        let error: color_eyre::eyre::Report = DocumentOutsideRepository { document: opened.path().to_path_buf() }.into();
        let mut record = darkmatter::findings::Diagnostic::projected("dm.compose.failure", darkmatter::findings::Severity::Error,
            error.to_string(), None);
        darkmatter::user_events::document::attach_with_origin(&mut record, "command/invalid-value",
            serde_json::json!({"reason":"outside_repository", "reference":biscuit_file::to_forward_slash_string(opened.path()), "command":"md schema triggers"}),
            true, Some(darkmatter::user_events::EventOrigin::Caller));
        return Err(crate::output::report::ClassifiedFailure::about_document(
            crate::output::report::ClassifiedFailure::located(error, vec![record])));
    }
    let hosts = request.registered_hosts(&context);
    let mut api = DarkmatterSchemas::new(context).with_trigger_discovery()?;
    if let Some(hosts) = hosts {
        api = api.with_registered_hosts(hosts);
    }
    let selected = api.registered_selection_for(&markdown);
    request.report_host_diagnostics(&selected.diagnostics);
    let registered = api.registered_trace(&markdown);
    let registry = api
        .trigger_registry()
        .expect("trigger discovery always installs a registry");
    let frontmatter = serde_json::Value::Object(
        markdown
            .frontmatter()
            .as_map()
            .iter()
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
    );
    let trace = trace_registry(registry, &frontmatter, Some(&document_path));
    let findings = registry.findings().to_vec();

    let mut data = TriggersData::new(file.display().to_string(), &trace, &findings);
    data.registered = registered.as_ref().map(TriggerRegisteredData::new);
    let document = opened.path().to_path_buf();
    let mut diagnostics: Vec<_> = findings.iter().map(finding_diagnostic).collect();
    let codes: Vec<String> = diagnostics.iter().map(|record| record.event.occurrence()
        .map_or(record.code.as_str(), |event| event.facts().classification.as_str()).to_owned()).collect();
    let prose = prose_document(&trace_markdown(&document, &trace, &findings, &codes, registered.as_ref()));
    let conflict = registered.as_ref().and_then(|registered| registered.conflict.clone());
    if let Some(conflict) = &conflict {
        let error = simplified_schema::SchemaError::HostTriggerConflict(Box::new(conflict.clone()));
        diagnostics.extend(schema_error_diagnostics(&error, &document).unwrap_or_default());
    }
    // The warning itself (with its reason) goes to stderr like every other
    // command's; the trace names only which triggers were skipped, so the
    // warning is not delivered twice.
    if !is_data {
        let plain = run.output().target == biscuit_terminal::output::OutputTarget::Plain;
        crate::output::emit_document_entries(&diagnostics[..findings.len()], Some(request.launch_dir()), plain);
    }
    let value = CommandValue::new(data, prose)
        .with_terminal(move |options| trace_report(&document, &trace, &findings, &codes, registered.as_ref(), options));
    let completed = if conflict.is_some() { Completed::failure(value) } else { Completed::success(value) };
    Ok(completed.with_diagnostics(diagnostics))
}

fn row(out: &mut String, terminal: &Terminal, content: String) {
    out.push_str(&Prose::new(content).render(terminal));
    out.push('\n');
}

fn trace_report(
    document: &Path,
    trace: &TriggerTrace,
    findings: &[InvalidTriggerFinding],
    codes: &[String],
    registered: Option<&RegisteredTrace>,
    options: &OutputOptions,
) -> String {
    let terminal = Terminal::from_output_options(options);
    let mut out = String::new();
    row(&mut out, &terminal, format!("<bold>Document:</bold> {}", escaped(document)));
    row(&mut out, &terminal, "<bold>Schema roots (search order):</bold>".to_string());
    let mut roots = OrderedList::empty();
    for root in trace.roots.entries() {
        roots.add(Prose::new(RootLine::of(root).prose()));
    }
    let roots = roots.render(&terminal);
    out.push_str(&roots);
    out.push('\n');

    row(&mut out, &terminal, "<bold>Shadowed envelopes:</bold>".to_string());
    if trace.shadowed.is_empty() {
        row(&mut out, &terminal, "- <dim>none</dim>".to_string());
    }
    for (path, winner) in &trace.shadowed {
        row(&mut out, &terminal, format!("- {} <dim>(shadowed by {})</dim>", escaped(path), escaped(winner)));
    }

    row(&mut out, &terminal, "<bold>Skipped invalid triggers:</bold>".to_string());
    if findings.is_empty() {
        row(&mut out, &terminal, "- <dim>none</dim>".to_string());
    }
    for (finding, code) in findings.iter().zip(codes) {
        row(&mut out, &terminal, format!(
            "- {} <dim>[{}]</dim>",
            Prose::escape_text(&finding.label()),
            code
        ));
    }

    row(&mut out, &terminal, "<bold>Registered host:</bold>".to_string());
    match registered {
        None => row(&mut out, &terminal, "- <dim>none</dim>".to_string()),
        Some(registered) => {
            let origin = &registered.origin;
            row(&mut out, &terminal, format!(
                "- {} {} <dim>(manifest {}, revision {})</dim>",
                Prose::escape_text(&origin.host),
                Prose::escape_text(&origin.version),
                escaped(&origin.manifest),
                Prose::escape_text(&origin.revision)
            ));
            for trigger in &registered.triggers {
                terminal_trigger(&mut out, &terminal, trigger);
            }
            if let Some(conflict) = &registered.conflict {
                row(&mut out, &terminal, format!(
                    "- <red>conflict</red> <dim>[schema/conflict]</dim>: {}",
                    Prose::escape_text_outside_code_spans(&conflict_text(conflict))
                ));
            }
        }
    }

    row(&mut out, &terminal, "<bold>Triggers:</bold>".to_string());
    if trace.triggers.is_empty() {
        row(&mut out, &terminal, "- <dim>none</dim>".to_string());
    }
    for trigger in &trace.triggers {
        terminal_trigger(&mut out, &terminal, trigger);
    }
    out
}

fn terminal_trigger(out: &mut String, terminal: &Terminal, trigger: &TriggerTraceEntry) {
    let status = if trigger.matched { "<green>matched</green>" } else { "<red>not matched</red>" };
    let pending = if trigger.pending { " <dim>(payload pending: holds schema slots)</dim>" } else { "" };
    let additive = if trigger.registration_mode == RegistrationMode::Additive { " <dim>(additive)</dim>" } else { "" };
    row(out, terminal, format!("- {} — {status}{pending}{additive}", Prose::escape_text(&trigger_label(trigger))));
    for condition in &trigger.conditions {
        let result = if condition.matched {
            "<green>matched</green>".to_string()
        } else {
            format!(
                "<red>defeated</red>: {}",
                Prose::escape_text_outside_code_spans(
                    condition.defeat.as_deref().unwrap_or("condition did not match")
                )
            )
        };
        row(out, terminal, format!("  - condition {} — {result}", condition.index + 1));
    }
}

/// The trace as a Markdown document, for the Markdown and HTML outputs.
fn trace_markdown(
    document: &Path,
    trace: &TriggerTrace,
    findings: &[InvalidTriggerFinding],
    codes: &[String],
    registered: Option<&RegisteredTrace>,
) -> String {
    let mut out = format!("**Document:** {}\n\n**Schema roots (search order):**\n\n", code_span(&document.display().to_string()));
    for (index, root) in trace.roots.entries().iter().enumerate() {
        let line = RootLine::of(root);
        let value = line.value.as_deref().map(|value| format!(" {}", code_span(value))).unwrap_or_default();
        let note = line.note.map(|note| format!(" {note}")).unwrap_or_default();
        out.push_str(&format!("{}. {}:{value}{note}\n", index + 1, line.label));
    }

    out.push_str("\n**Shadowed envelopes:**\n\n");
    if trace.shadowed.is_empty() {
        out.push_str("- none\n");
    }
    for (path, winner) in &trace.shadowed {
        out.push_str(&format!(
            "- {} (shadowed by {})\n",
            code_span(&path.display().to_string()),
            code_span(&winner.display().to_string())
        ));
    }

    out.push_str("\n**Skipped invalid triggers:**\n\n");
    if findings.is_empty() {
        out.push_str("- none\n");
    }
    for (finding, code) in findings.iter().zip(codes) {
        let source = code_span(&finding.source().to_string());
        let label = finding.name().map_or_else(|| source.clone(), |name| format!("{name} ({source})"));
        out.push_str(&format!("- {label} {}\n", code_span(code)));
    }

    out.push_str("\n**Registered host:**\n\n");
    match registered {
        None => out.push_str("- none\n"),
        Some(registered) => {
            let origin = &registered.origin;
            out.push_str(&format!(
                "- {} {} (manifest {}, revision {})\n",
                code_span(&origin.host),
                code_span(&origin.version),
                code_span(&origin.manifest.display().to_string()),
                code_span(&origin.revision)
            ));
            for trigger in &registered.triggers {
                markdown_trigger(&mut out, trigger);
            }
            if let Some(conflict) = &registered.conflict {
                out.push_str(&format!("- conflict {}: {}\n", code_span("schema/conflict"), conflict_text(conflict)));
            }
        }
    }

    out.push_str("\n**Triggers:**\n\n");
    if trace.triggers.is_empty() {
        out.push_str("- none\n");
    }
    for trigger in &trace.triggers {
        markdown_trigger(&mut out, trigger);
    }
    out
}

fn markdown_trigger(out: &mut String, trigger: &TriggerTraceEntry) {
    let status = if trigger.matched { "matched" } else { "not matched" };
    let pending = if trigger.pending { " (payload pending: holds schema slots)" } else { "" };
    let pending = if trigger.registration_mode == RegistrationMode::Additive { format!("{pending} (additive)") } else { pending.to_string() };
    let label = match &trigger.name {
        Some(name) => format!("{name} ({})", code_span(&trigger.source.to_string())),
        None => code_span(&trigger.source.to_string()),
    };
    out.push_str(&format!("- {label} — {status}{pending}\n"));
    for condition in &trigger.conditions {
        let result = if condition.matched {
            "matched".to_string()
        } else {
            format!("defeated: {}", condition.defeat.as_deref().unwrap_or("condition did not match"))
        };
        out.push_str(&format!("  - condition {} — {result}\n", condition.index + 1));
    }
}

/// What a formatted output says about one root.
struct RootLine {
    label: String,
    /// The folder, or an invalid variable's value.
    value: Option<String>,
    /// Why it is not searched, when it is not.
    note: Option<String>,
    invalid: bool,
}

impl RootLine {
    fn of(root: &SchemaSearchRoot) -> Self {
        let line = |value: Option<String>, note: Option<String>, invalid| Self { label: root.kind.label().to_string(), value, note, invalid };
        match &root.state {
            SchemaRootState::Searched(path) => line(Some(path.display().to_string()), None, false),
            SchemaRootState::Absent(path) => line(Some(path.display().to_string()), Some("(absent)".to_string()), false),
            SchemaRootState::Duplicate { path, of } => line(
                Some(path.display().to_string()),
                Some(format!("(same folder as the {}; searched there)", of.label())),
                false,
            ),
            SchemaRootState::NotApplicable => {
                let reason = match root.kind {
                    SchemaRootKind::Package => "none (the document is not in a package)",
                    SchemaRootKind::PackageArea => "none (the document is not in a package area)",
                    SchemaRootKind::Tree => "none",
                    SchemaRootKind::SchemasDir => "unset",
                    SchemaRootKind::Home => "none (no home directory)",
                };
                line(None, Some(reason.to_string()), false)
            }
            SchemaRootState::Invalid { value, reason } => {
                let reason = match reason {
                    InvalidSchemasDir::Empty => "invalid (empty)",
                    InvalidSchemasDir::Relative => "invalid (not an absolute path)",
                };
                line(Some(value.clone()), Some(reason.to_string()), true)
            }
        }
    }

    /// This line as Prose markup.
    fn prose(&self) -> String {
        let Self { label, value, note, invalid } = self;
        let value = match value {
            Some(value) if *invalid => format!(" {}", code_span(value)),
            Some(value) => format!(" {}", Prose::escape_text(value)),
            None => String::new(),
        };
        let note = match note {
            Some(note) if *invalid => format!(" <red>{note}</red>"),
            Some(note) => format!(" <dim>{note}</dim>"),
            None => String::new(),
        };
        format!("{label}:{value}{note}")
    }
}

/// `name (source)` for a labeled trigger, its source alone otherwise.
fn trigger_label(trigger: &TriggerTraceEntry) -> String {
    match &trigger.name {
        Some(name) => format!("{name} ({})", trigger.source),
        None => trigger.source.to_string(),
    }
}

/// The conflict's sentence, both triggers in code spans, each by its label
/// beside its file when it declares a `name`.
fn conflict_text(conflict: &HostTriggerConflict) -> String {
    let subject = conflict.subject.as_deref().map_or_else(|| "the root rules".to_string(), code_span);
    format!(
        "{} and {} conflict on {subject}: {}",
        code_span(&conflict.first_label()),
        code_span(&conflict.second_label()),
        conflict.reason
    )
}

fn escaped(path: &Path) -> String {
    Prose::escape_text(&path.display().to_string())
}
