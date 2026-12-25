//! The side-effect capability report.

use biscuit_terminal::components::prose::Prose;
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::table::table::Table;
use biscuit_terminal::terminal::Terminal;
use darkmatter::effects::{effect_descriptors, EffectSafety};

use crate::commands::context_render::{
    configure_shared_table, example_column_floor, function_first_column_width, inline_code_text,
    render_paragraph, render_table_resilient, render_unordered_list, report_column, TableLayout,
};
use crate::log;

use super::expressions::show_examples;
use super::format::{format_effect_example, format_safety};

/// The safety class a report row shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RowSafety {
    Effect(EffectSafety),
    /// The lifecycle `shell` action, which runs under shell approval rather
    /// than through Darkmatter's effect engine.
    ShellCommand,
}

/// One row of the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct CapabilityRow {
    pub(super) category: &'static str,
    /// The call shape with placeholder parameter names, such as
    /// `ensure_file(file, content)`; one row per overload.
    pub(super) signature: &'static str,
    pub(super) description: &'static str,
    pub(super) safety: RowSafety,
    /// A concrete call an author can write as a lifecycle list item. `None`
    /// only for a catalog entry without an example, which the report tests
    /// refuse.
    pub(super) invocation: Option<&'static str>,
}

/// The lifecycle `shell` action. It is not a Darkmatter side effect, so the
/// effect catalog does not list it; the report adds it so authors see the
/// call form beside the effects.
const SHELL_ROW: CapabilityRow = CapabilityRow {
    category: "Shell",
    signature: "shell(command)",
    description: "Runs the command text in the shell. Before any event runs, the text is resolved once and approval sees those exact bytes; only the approved bytes run.",
    safety: RowSafety::ShellCommand,
    invocation: Some("shell('echo ' + ctx.current_package_area)"),
};

/// Every row the report prints, in display order: each effect descriptor,
/// then the lifecycle `shell` action.
pub(super) fn capability_rows() -> Vec<CapabilityRow> {
    effect_descriptors()
        .iter()
        .map(|descriptor| CapabilityRow {
            category: descriptor.category,
            signature: descriptor.signature,
            description: descriptor.description,
            safety: RowSafety::Effect(descriptor.safety),
            invocation: descriptor.example.map(|example| example.invocation),
        })
        .chain([SHELL_ROW])
        .collect()
}

/// [`capability_rows`] grouped by consecutive category.
pub(super) fn group_capability_rows() -> Vec<(&'static str, Vec<CapabilityRow>)> {
    let mut groups: Vec<(&'static str, Vec<CapabilityRow>)> = Vec::new();
    for row in capability_rows() {
        match groups.last_mut() {
            Some((category, rows)) if *category == row.category => rows.push(row),
            _ => groups.push((row.category, vec![row])),
        }
    }
    groups
}

pub(super) fn format_row_safety(safety: RowSafety, term: &Terminal) -> String {
    match safety {
        RowSafety::Effect(safety) => format_safety(safety, term),
        RowSafety::ShellCommand => Prose::new("<red>ShellCommand</red>").render(term),
    }
}

pub(super) fn render_side_effects_report() {
    let term = log::terminal();

    let title = Prose::new("<blue><b>Darkmatter Side-Effect Capabilities</b></blue>");
    log::data(&title.render(&term));
    log::data("");

    let intro = Prose::new(
        "This report documents Darkmatter's side-effect capabilities and the lifecycle shell action. It is documentation-only and does not invoke any side effects. Capability signatures use placeholder names for their parameters; the examples show how to write each one as a call in a lifecycle event's list.",
    );
    log::data(&render_paragraph(intro, &term));

    let constraint_items = [
        "this report is documentation only and does not invoke side effects",
        "only an external orchestrator invokes side effects",
        "filesystem writes are restricted to the configured mutation root",
        "network operations are restricted by the host allowlist, which is deny-all by default",
        "Markdown mutations honor Darkmatter's auto-rehash behavior",
        "capability catalog membership does not imply authorization or availability",
        "`shell` is a lifecycle action, not a Darkmatter side effect; it runs only the command bytes approval saw",
    ];
    log::data(&render_unordered_list(
        &constraint_items
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>(),
        &term,
    ));

    let groups = group_capability_rows();

    let cap_width = function_first_column_width(
        "Capability",
        groups.iter().flat_map(|(_, rows)| rows.iter().map(|row| row.signature)),
    );

    // The Example column is useful on wider terminals, but at the minimum
    // supported width the four-column report cannot satisfy the table planner.
    // Drop the column below the shared threshold rather than emitting a
    // width-error diagnostic.
    let with_examples = show_examples(&term);

    for (category, rows) in &groups {
        let cat_heading = Prose::new(format!("<blue><b>{category}</b></blue>"));
        log::data(&cat_heading.render(&term));

        // Floor the `Example` column so a long `Description` line cannot starve
        // it under the planner's greedy surplus distribution. See
        // `example_column_floor`.
        let example_strings: Vec<String> =
            rows.iter().map(|row| format_effect_example(row.invocation)).collect();
        let example_width = example_column_floor(
            example_strings.iter().flat_map(|example| example.lines()),
        );

        let rendered = render_table_resilient(&term, |layout| {
            let mut capability = report_column("Capability");
            if layout == TableLayout::Pinned {
                capability = capability.with_min_width(cap_width).with_max_width(cap_width);
            }
            let mut columns = vec![
                capability,
                report_column("Description"),
                report_column("Safety"),
            ];
            if with_examples {
                let mut example = report_column("Example");
                if layout == TableLayout::Pinned {
                    example = example.with_min_width(example_width);
                }
                columns.insert(2, example);
            }
            let mut table = Table::new().with_columns(columns);
            configure_shared_table(&mut table);
            for (row, example) in rows.iter().zip(&example_strings) {
                let mut cells: Vec<biscuit_terminal::components::table::table::TableCellContent> = vec![
                    inline_code_text(row.signature, &term).into(),
                    inline_code_text(row.description, &term).into(),
                    format_row_safety(row.safety, &term).into(),
                ];
                if with_examples {
                    cells.insert(2, example.clone().into());
                }
                table.add_row(cells);
            }
            table
        });
        log::data(&rendered);
        log::data("");
    }
}
