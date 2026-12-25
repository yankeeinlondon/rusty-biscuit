use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::status::{Status, StatusState};
use biscuit_terminal::components::table::table::TableCellContent;
use clap::Args;
use color_eyre::eyre::Result;
use biscuit_terminal::terminal::Terminal;
use darkmatter::markdown::compose::context::{
    context_variable_groups, ContextVariableDescriptor, ContextVariableGroup,
};
use darkmatter::markdown::compose::expression::{
    expression_function_catalog, ExpressionFunctionDescriptor,
};
use darkmatter::markdown::compose::ComposeContext;

use crate::commands::context_render::{
    context_column_widths, inline_code_text, middle_elide, render_context_section,
    value_column_budget, MAX_REPORT_WIDTH,
};
use crate::log;

mod effects;
mod expressions;
mod format;
#[cfg(test)]
mod tests;

use format::{display_property, format_context_value_type, format_value};

/// Arguments for the `claudine context` subcommand.
#[derive(Debug, Args)]
#[group(id = "context_report", multiple = false)]
pub struct ContextArgs {
    /// Show live values for each context variable.
    #[arg(long, group = "context_report")]
    pub values: bool,

    /// Show the expression engine's operations and functions.
    #[arg(long, group = "context_report")]
    pub expressions: bool,

    /// Show the available side-effect capabilities.
    #[arg(long, group = "context_report")]
    pub side_effects: bool,
}

// ------------------------------------------------------------------
// Grouping helpers
// ------------------------------------------------------------------

/// The function catalog grouped for display: categories in the catalog's
/// `categories:` list order, functions alphabetical within each with their
/// overloads together. A listed category with no functions is omitted.
fn group_expression_descriptors(
) -> Vec<(&'static str, Vec<&'static ExpressionFunctionDescriptor>)> {
    let catalog = expression_function_catalog();
    catalog
        .categories
        .iter()
        .map(|category| {
            let functions: Vec<_> = catalog
                .descriptors
                .iter()
                .filter(|descriptor| descriptor.category == category.name)
                .collect();
            (&*category.name, functions)
        })
        .filter(|(_, functions)| !functions.is_empty())
        .collect()
}

// ------------------------------------------------------------------
// Default report
// ------------------------------------------------------------------

fn render_default_report() {
    let term = log::terminal();
    log::output(&default_report_text(context_variable_groups(), &term));
}

fn default_report_text(groups: &[ContextVariableGroup<'_>], term: &Terminal) -> String {
    let (property_width, type_width) = shared_column_widths(groups, term);
    render_context_groups(groups, term, property_width, type_width, "Description", |desc| {
        inline_code_text(desc.description, term)
    })
}

/// The `Property` and `Type` widths every section shares, measured over the
/// rows of all `groups` so the tables align down the whole report.
fn shared_column_widths(groups: &[ContextVariableGroup<'_>], term: &Terminal) -> (usize, usize) {
    let rows = || groups.iter().flat_map(|group| group.members.iter());
    let properties: Vec<String> = rows().map(|desc| display_property(desc.name)).collect();
    let types: Vec<String> = rows()
        .map(|desc| format_context_value_type(&desc.display_type, term))
        .collect();

    let property_labels: Vec<&str> = properties.iter().map(String::as_str).collect();
    let type_labels: Vec<&str> = types.iter().map(String::as_str).collect();
    context_column_widths(&property_labels, &type_labels)
}

/// One category heading and one table per group, each line-terminated and
/// each table followed by a blank line.
fn render_context_groups(
    groups: &[ContextVariableGroup<'_>],
    term: &Terminal,
    property_width: usize,
    type_width: usize,
    final_header: &str,
    final_cell: impl Fn(&ContextVariableDescriptor) -> String,
) -> String {
    let mut out = String::new();
    for group in groups {
        let heading = Prose::new(format!("<blue><b>{}</b></blue>", group.category.name));
        out.push_str(&heading.render(term));
        out.push('\n');

        let rendered = render_context_section(
            term,
            property_width,
            type_width,
            final_header,
            |table| {
                for desc in &group.members {
                    let row: Vec<TableCellContent> = vec![
                        display_property(desc.name).into(),
                        format_context_value_type(&desc.display_type, term).into(),
                        final_cell(desc).into(),
                    ];
                    table.add_row(row);
                }
            },
        );
        out.push_str(&rendered);
        out.push_str("\n\n");
    }
    out
}

// ------------------------------------------------------------------
// Values report
// ------------------------------------------------------------------

/// `claudine context --values` is a report about the *host*, not about a
/// document.
///
/// No document is supplied, so the root-document identity variables
/// (`ctx.self`, `ctx.last_updated`, `ctx.hash`) project their absent-document
/// shape. Synthesizing a placeholder document to fill them would report values
/// no composition will ever see.
fn render_values_report() {
    render_values_report_with(|| {
        // The host as the request snapshot describes it: its launch directory
        // and its environment.
        let snapshot = crate::request::snapshot();
        let mut context = ComposeContext::capture_for_dir(snapshot.request_dir());
        *context.env_mut() = snapshot.env().clone();
        context
    });
}

/// Renders the values report from a single injected capture.
///
/// `capture` is invoked exactly once — the report reuses one captured
/// `ComposeContext` for every section and row rather than re-capturing per
/// section. Tests inject a counting closure to enforce that contract (and the
/// host/repository discovery it implies) does not regress.
fn render_values_report_with(capture: impl FnOnce() -> ComposeContext) {
    let term = log::terminal();
    log::output(&values_report_text(context_variable_groups(), &term, capture));
}

fn values_report_text(
    groups: &[ContextVariableGroup<'_>],
    term: &Terminal,
    capture: impl FnOnce() -> ComposeContext,
) -> String {
    let ctx = capture();
    let values = ctx.values();
    let (property_width, type_width) = shared_column_widths(groups, term);

    // Budget for the trailing `Value` column at the resolved render width.
    // Pre-eliding a path that would otherwise wrap keeps it whole and
    // unambiguous. The helper switches to the wrapped-column budget when the
    // shared alignment pins cannot fit.
    let render_width = term.width().min(MAX_REPORT_WIDTH) as usize;
    let value_budget = value_column_budget(render_width, property_width, type_width);

    render_context_groups(groups, term, property_width, type_width, "Value", |desc| {
        let value = values.get(desc.name).unwrap_or(&serde_json::Value::Null);
        // Single-token string values (filesystem paths) are
        // middle-elided to the column budget so they never wrap at a
        // path separator into a deceptively-complete parent path.
        // Values with whitespace (CSVs, prose, lists) keep normal wrapping.
        if value.is_null() {
            Prose::new("<dim>null</dim>").render(term)
        } else if let Some(s) = value.as_str().filter(|s| !s.chars().any(char::is_whitespace)) {
            middle_elide(s, value_budget)
        } else {
            format_value(value, term)
        }
    })
}

// ------------------------------------------------------------------
// Expressions report
// ------------------------------------------------------------------

fn render_expressions_report() {
    let term = log::terminal();

    // Title
    let title = Prose::new("<blue><b>Darkmatter Expression Engine</b></blue>");
    log::data(&title.render(&term));
    log::data("");

    // Brief description
    let desc = Prose::new(
        "Expressions evaluate in <b>interpolation</b> <dim>{{ ... }}</dim> and <b>conditions</b> <dim>when=\"...\"</dim> surfaces.",
    );
    log::data(&desc.render(&term));
    log::data("");

    expressions::render_expressions_precedence(&term);
    expressions::render_expressions_truthiness(&term);
    expressions::render_expressions_unary(&term);
    expressions::render_expressions_comparison(&term);
    expressions::render_expressions_arithmetic(&term);
    expressions::render_expressions_variable_access(&term);
    expressions::render_expressions_null_propagation(&term);
    expressions::render_expressions_functions(&term);

    render_footer(true);
}

// ------------------------------------------------------------------
// Footer
// ------------------------------------------------------------------

fn render_footer(show_values_hint: bool) {
    let term = log::terminal();

    if show_values_hint {
        let msg = Status::from_prose(
            "<dim><i>use <blue>--values</blue> to convert the descriptions to actual host values</i></dim>",
        )
        .state(StatusState::Info);
        log::message(&msg.render(&term));
    }

    let msg1 = Status::from_prose(
        "<dim><i>use <blue>--expressions</blue> to see the expression engine's operations and functions</i></dim>",
    )
    .state(StatusState::Info);
    log::message(&msg1.render(&term));

    let msg2 = Status::from_prose(
        "<dim><i>use <blue>--side-effects</blue> to see the Darkmatter capabilities</i></dim>",
    )
    .state(StatusState::Info);
    log::message(&msg2.render(&term));
}

// ------------------------------------------------------------------
// Entry point
// ------------------------------------------------------------------

/// Show Darkmatter runtime context, expression engine, and side effects.
pub fn run(args: ContextArgs) -> Result<()> {
    if args.expressions {
        render_expressions_report();
        return Ok(());
    }

    if args.side_effects {
        effects::render_side_effects_report();
        render_footer(true);
        return Ok(());
    }

    if args.values {
        render_values_report();
        render_footer(false);
    } else {
        render_default_report();
        render_footer(true);
    }

    Ok(())
}
