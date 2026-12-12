//! Tests for the `claudine context` reports.

use super::effects::group_effect_descriptors;
use super::expressions::{render_expression_table, show_examples};
use super::format::{
    format_context_value_type, format_effect_example, format_function_examples, format_safety,
    format_value,
};
use super::*;
use darkmatter::catalog::Described;
use crate::commands::context_render::{
    configure_shared_table, function_first_column_width, inline_code_text,
    render_context_section, render_table_resilient, render_table_within_contract, report_column,
    value_column_budget,
    TableLayout,
};
use biscuit_terminal::components::table::table::{Table, TableCellContent, TableColumn};
use biscuit_terminal::terminal::Terminal;

/// The default, expression, and side-effect reports are documentation
/// only: the spec forbids them from instantiating or probing an effect
/// engine or touching the network. Rather than asserting that by code
/// inspection, this drives the real render functions and checks Darkmatter's
/// process-wide instrumentation counters did not move — catching a
/// regression that constructs an `EffectEngine` (the gateway to
/// allowlist/config reads and host discovery) or attempts an HTTP request.
#[test]
fn metadata_reports_construct_no_engine_and_attempt_no_network() {
    use darkmatter::effects::{engine_build_count, network_attempt_count};

    let builds_before = engine_build_count();
    let network_before = network_attempt_count();

    render_default_report();
    render_expressions_report();
    effects::render_side_effects_report();

    assert_eq!(
        engine_build_count(),
        builds_before,
        "documentation-only reports must not construct an EffectEngine",
    );
    assert_eq!(
        network_attempt_count(),
        network_before,
        "documentation-only reports must attempt no network access",
    );
}

/// The values report must capture the runtime context exactly once per
/// invocation — never per section or per row. The capture seam lets us
/// assert that automatically rather than by code inspection.
#[test]
fn values_report_captures_context_exactly_once() {
    use std::cell::Cell;
    let calls = Cell::new(0u32);
    render_values_report_with(|| {
        calls.set(calls.get() + 1);
        ComposeContext::capture_for_dir(&std::env::temp_dir())
    });
    assert_eq!(
        calls.get(),
        1,
        "values report must invoke capture exactly once; got {} calls",
        calls.get(),
    );
}

/// The spec keeps `Property`, `Type`, and the final column in the default
/// and values reports at every supported width, relying on wrapping rather
/// than a Claudine-specific narrow layout. At the documented minimum
/// supported width (`MIN_SUPPORTED_REPORT_WIDTH`), `render_context_section`
/// must keep all three columns — even with the widest unbreakable property
/// name *and* the binding `NestedMarkdownList` type token — by letting the
/// columns wrap instead of dropping `Type` or emitting the planner's
/// width-error string inline. Representative content from every column must
/// survive too, not merely the headers.
#[test]
fn default_report_preserves_all_columns_at_minimum_supported_width() {
    use crate::commands::context_render::MIN_SUPPORTED_REPORT_WIDTH;

    // The widest real property; 41 unbreakable cells on spaces.
    let property_width = "ctx.current_package_area_has_staged_files".len();
    // The widest real type token — the constraint that fixes the floor.
    let type_width = "NestedMarkdownList".len();
    let term = Terminal::new_optimistic(MIN_SUPPORTED_REPORT_WIDTH);

    let output = render_context_section(
        &term,
        property_width,
        type_width,
        "Description",
        |table| {
            table.add_row(vec![
                "ctx.current_package_area_has_staged_files".into(),
                "Boolean".into(),
                "Whether the current package area has staged files.".into(),
            ]);
            table.add_row(vec![
                "ctx.docs_outline".into(),
                "NestedMarkdownList".into(),
                "Nested outline of the in-scope docs.".into(),
            ]);
        },
    );

    assert!(
        !output.contains("could not be rendered"),
        "render at the minimum supported width must wrap content rather than \
         emit the width-error string; output was:\n{output}",
    );
    // All three columns survive — no alternate narrow layout drops Type.
    for header in ["Property", "Type", "Description"] {
        assert!(
            output.contains(header),
            "minimum-width report must keep the `{header}` column; output was:\n{output}",
        );
    }
    // Representative content from each column survives the wrap (tokens may
    // wrap across rows, so assert fragments that stay intact).
    for fragment in ["ctx.", "Boolean", "NestedMarkdownList", "staged"] {
        assert!(
            output.contains(fragment),
            "minimum-width report must retain `{fragment}` content; output was:\n{output}",
        );
    }
    // Output fits the terminal width without intentional overflow.
    let max = output
        .lines()
        .map(|l| biscuit_terminal::utils::block_constraint::visible_width(l) as usize)
        .max()
        .unwrap_or(0);
    assert!(
        max <= MIN_SUPPORTED_REPORT_WIDTH as usize,
        "minimum-width report must fit within the terminal width; max={max}; output:\n{output}",
    );
}

/// Windows path separators must provide the same wrap opportunities as Unix
/// separators so runtime repository values do not raise the supported width.
#[test]
fn values_report_wraps_windows_paths_at_minimum_supported_width() {
    use crate::commands::context_render::MIN_SUPPORTED_REPORT_WIDTH;

    let term = Terminal::new_optimistic(MIN_SUPPORTED_REPORT_WIDTH);
    let property_width = 41;
    let type_width = 18;
    let budget = value_column_budget(
        MIN_SUPPORTED_REPORT_WIDTH as usize,
        property_width,
        type_width,
    );
    let path = r"W:\rb-repair\80bd1b3dae7a4823a2660615af60e485\claudine\cli";
    let value = middle_elide(path, budget);
    let output = render_context_section(&term, property_width, type_width, "Value", |table| {
        table.add_row(vec![
            "ctx.repo_root".into(),
            "string".into(),
            value.clone().into(),
        ]);
    });

    assert!(
        !output.contains("could not be rendered"),
        "Windows-shaped paths must wrap at the minimum supported width; output was:\n{output}",
    );
}

/// Every context section must use the same computed Property/Type widths.
/// The widths are derived from the complete catalog and reused per section.
#[test]
fn shared_property_type_widths_across_sections() {
    use biscuit_terminal::utils::block_constraint::visible_width;

    let term = Terminal::new_optimistic(200);
    let groups = context_variable_groups();

    let (property_width, type_width) = shared_column_widths(groups, &term);

    let rows = || groups.iter().flat_map(|group| group.members.iter());
    let max_property = rows()
        .map(|desc| visible_width(&format!("ctx.{}", desc.name)) as usize)
        .max()
        .unwrap_or(0);
    let max_type = rows()
        .map(|desc| visible_width(&format_context_value_type(&desc.display_type, &term)) as usize)
        .max()
        .unwrap_or(0);

    assert!(max_property > 0 && max_type > 0, "the catalog has rows");
    assert!(
        property_width >= max_property,
        "Property width ({property_width}) must cover longest property ({max_property})"
    );
    assert!(
        type_width >= max_type,
        "Type width ({type_width}) must cover longest type ({max_type})"
    );
}

/// The eleven `ctx` categories, in the namespace's `categories:` order.
const CTX_HEADINGS: [&str; 11] = [
    "Invocation",
    "Document",
    "Date and Time",
    "Repository",
    "File Changes",
    "Languages",
    "Documents",
    "Operating System",
    "Hardware",
    "Network",
    "Agent",
];

/// A colorless terminal wide enough that no `ctx.NAME` cell wraps.
fn plain_terminal() -> Terminal {
    let mut term = Terminal::new_optimistic(200);
    term.color_depth = biscuit_terminal::discovery::detection::ColorDepth::None;
    term.is_tty = false;
    term
}

/// One heading of a rendered context report and the tables beneath it, each
/// table as its de-styled first-column data cells (the `Property` header and
/// wrapped continuation rows excluded).
#[derive(Debug)]
struct ReportSection {
    heading: String,
    tables: Vec<Vec<String>>,
}

/// Splits a rendered context report at its headings (unindented lines with
/// no box drawing) and its tables (contiguous runs of box-drawing lines).
fn parse_report(rendered: &str) -> Vec<ReportSection> {
    use biscuit_terminal::utils::escape_codes::strip_escape_codes;

    let is_box = |line: &str| line.chars().any(|ch| ('\u{2500}'..='\u{257F}').contains(&ch));
    let mut sections: Vec<ReportSection> = Vec::new();
    let mut in_table = false;
    for line in strip_escape_codes(rendered).lines() {
        if is_box(line) {
            let section = sections
                .last_mut()
                .unwrap_or_else(|| panic!("a table precedes every heading:\n{rendered}"));
            if !in_table {
                section.tables.push(Vec::new());
                in_table = true;
            }
            let cell = line.split('│').nth(1).map(str::trim).unwrap_or_default();
            if !cell.is_empty() && cell != "Property" {
                section.tables.last_mut().expect("table opened above").push(cell.to_string());
            }
            continue;
        }
        in_table = false;
        if !line.trim().is_empty() {
            assert!(!line.starts_with(' '), "unexpected indented line {line:?}:\n{rendered}");
            sections.push(ReportSection { heading: line.trim().to_string(), tables: Vec::new() });
        }
    }
    sections
}

/// A fixture whose list order (`Second`, `Empty`, `First`) differs from its
/// members' interleaved declaration order (`First.a`, `Second.b`, `First.c`).
fn interleaved_categories() -> Vec<simplified_schema::NamespaceCategory> {
    ["Second", "Empty", "First"]
        .into_iter()
        .enumerate()
        .map(|(index, name)| simplified_schema::NamespaceCategory {
            name: name.to_string(),
            description: None,
            line: index + 1,
            column: 7,
        })
        .collect()
}

fn interleaved_descriptors() -> Vec<ContextVariableDescriptor> {
    let real = &darkmatter::markdown::compose::context::context_variable_descriptors()[0];
    [("a", "First"), ("b", "Second"), ("c", "First")]
        .into_iter()
        .map(|(name, category)| {
            let mut descriptor = real.clone();
            descriptor.name = name;
            descriptor.category = category;
            descriptor
        })
        .collect()
}

fn assert_interleaved_layout(report: &str, rendered: &str) {
    let sections = parse_report(rendered);
    let shown: Vec<(&str, &Vec<Vec<String>>)> =
        sections.iter().map(|s| (s.heading.as_str(), &s.tables)).collect();
    assert_eq!(
        shown,
        [
            ("Second", &vec![vec!["ctx.b".to_string()]]),
            ("First", &vec![vec!["ctx.a".to_string(), "ctx.c".to_string()]]),
        ],
        "{report} report must render one table per listed, nonempty category:\n{rendered}"
    );
}

/// Both catalog reports render the group view: one heading and one table
/// per nonempty category in list order, a category's interleaved members
/// together in one table, and an empty category absent.
#[test]
fn context_reports_render_one_table_per_category_in_list_order() {
    use std::cell::Cell;

    let term = plain_terminal();
    let categories = interleaved_categories();
    let descriptors = interleaved_descriptors();
    let groups = ContextVariableGroup::from_descriptors(&categories, &descriptors);

    assert_interleaved_layout("default", &default_report_text(&groups, &term));

    let calls = Cell::new(0u32);
    let values = values_report_text(&groups, &term, || {
        calls.set(calls.get() + 1);
        ComposeContext::capture_for_dir(&std::env::temp_dir())
    });
    assert_eq!(calls.get(), 1, "the values report captures once");
    assert_interleaved_layout("values", &values);
    assert_eq!(
        parse_report(&values).iter().map(|s| s.tables.len()).sum::<usize>(),
        2,
        "exactly two tables:\n{values}"
    );
    for row in values.lines().filter(|line| line.contains("ctx.")) {
        assert!(row.contains("null"), "an uncaptured name renders `null`: {row:?}");
    }
}

/// Against the real catalog, the default report shows the eleven `ctx`
/// categories once each in list order, one table under each, one row per
/// descriptor, and keeps the `File Changes` members in declaration order
/// within a single table.
#[test]
fn default_report_renders_the_real_categories_in_list_order() {
    let rendered = default_report_text(context_variable_groups(), &plain_terminal());
    let sections = parse_report(&rendered);

    let headings: Vec<&str> = sections.iter().map(|s| s.heading.as_str()).collect();
    assert_eq!(headings, CTX_HEADINGS, "{rendered}");
    for section in &sections {
        assert_eq!(section.tables.len(), 1, "`{}` has one table:\n{rendered}", section.heading);
    }

    let mut rows: Vec<&str> =
        sections.iter().flat_map(|s| s.tables.iter().flatten()).map(String::as_str).collect();
    let mut expected: Vec<String> = darkmatter::markdown::compose::context::context_variable_descriptors()
        .iter()
        .map(|desc| format!("ctx.{}", desc.name))
        .collect();
    rows.sort_unstable();
    expected.sort_unstable();
    assert_eq!(rows, expected, "one row per descriptor");

    let file_changes = &sections
        .iter()
        .find(|s| s.heading == "File Changes")
        .expect("a File Changes section")
        .tables[0];
    let position = |name: &str| {
        file_changes
            .iter()
            .position(|cell| cell == name)
            .unwrap_or_else(|| panic!("`{name}` in the File Changes table: {file_changes:?}"))
    };
    assert!(
        position("ctx.dirty_files") < position("ctx.merge_conflicts")
            && position("ctx.merge_conflicts") < position("ctx.dirty_source_code_files"),
        "File Changes keeps declaration order: {file_changes:?}"
    );
}

/// The expression report groups the function catalog by the categories in the
/// catalog's `categories:` list order, each category emitted once, with its
/// functions alphabetical by canonical name and every overload listed exactly
/// once under its canonical name.
#[test]
fn expression_groups_follow_category_list_order_and_sort_alphabetically() {
    let catalog = expression_function_catalog();
    let groups = group_expression_descriptors();

    let listed: Vec<&str> = catalog
        .categories
        .iter()
        .map(|category| &*category.name)
        .filter(|name| groups.iter().any(|(group, _)| group == name))
        .collect();
    let emitted: Vec<&str> = groups.iter().map(|(category, _)| *category).collect();
    assert_eq!(emitted, listed, "categories must follow the `categories:` list order");

    for (category, functions) in &groups {
        let names: Vec<&str> = functions.iter().map(|f| &*f.name).collect();
        let mut sorted = names.clone();
        sorted.sort_unstable();
        assert_eq!(names, sorted, "category `{category}` must list functions alphabetically");
    }

    let rendered: usize = groups.iter().map(|(_, functions)| functions.len()).sum();
    assert_eq!(rendered, catalog.descriptors.len(), "every overload renders exactly once");
}

/// The expression report's `Example` column follows the documented "where
/// layout permits" contract: it is dropped below `EXAMPLE_COLUMN_MIN_WIDTH`
/// (mirroring the side-effect report) and present at or above it. The guard
/// is what keeps the narrow report short enough to stay within the L2
/// capture pane. Drive `render_expression_table` with a real example cell and
/// assert the `Example` header's presence flips at the threshold.
#[test]
fn expression_table_drops_example_column_below_threshold() {
    use crate::commands::context_render::EXAMPLE_COLUMN_MIN_WIDTH;

    let example_cell: TableCellContent = "min(1, 2) → 1".into();
    let build_rows = || {
        vec![(
            "min(a, b)".into(),
            "smaller of two values".into(),
            example_cell.clone(),
        )]
    };

    // At the threshold the Example column (header and content) is present.
    let at = Terminal::new_optimistic(EXAMPLE_COLUMN_MIN_WIDTH);
    let wide = render_expression_table(&at, "Function", 9, "Description", build_rows());
    assert!(
        wide.contains("Example"),
        "Example column must be present at the threshold width; output:\n{wide}",
    );

    // One cell below the threshold the column is dropped entirely — no empty
    // cells, no header.
    let below = Terminal::new_optimistic(EXAMPLE_COLUMN_MIN_WIDTH - 1);
    let narrow = render_expression_table(&below, "Function", 9, "Description", build_rows());
    assert!(
        !narrow.contains("Example"),
        "Example column must be dropped below the threshold width; output:\n{narrow}",
    );
    // The remaining columns survive.
    for header in ["Function", "Description"] {
        assert!(
            narrow.contains(header),
            "narrow expression table must keep the `{header}` column; output:\n{narrow}",
        );
    }
}

/// A long `Description` line must not starve the trailing `Example` column.
/// The shared planner grants surplus width greedily in column order, so
/// before the floor was introduced a group with one very long description
/// (the `String Mutations` `without_date` row) collapsed `Example` to a
/// one-token-wide sliver. With the floor, a representative example stays on
/// a single rendered line.
#[test]
fn expression_table_example_column_survives_long_description() {
    // Plain terminal so the example renders verbatim (no inline-code SGR).
    let mut term = Terminal::new_optimistic(140);
    term.color_depth =
        biscuit_terminal::discovery::detection::ColorDepth::None;
    term.is_tty = false;

    let example = "kebab_case(\"Hello World\") → hello-world";
    let long_description =
        "Removes substrings that are real YYYY-MM-DD calendar dates, leaving surrounding text untouched.";
    let rows = vec![
        (
            "kebab_case(x)".into(),
            "Converts a string to kebab-case.".into(),
            example.into(),
        ),
        (
            "without_date(string)".into(),
            long_description.into(),
            "without_date(\"Note 2024-06-15\") → Note".into(),
        ),
    ];
    let out = render_expression_table(&term, "Function", 20, "Description", rows);

    assert!(
        out.lines().any(|line| line.contains(example)),
        "example must render contiguously on one line, not wrapped to a sliver; output:\n{out}",
    );
}

/// `show_examples` is the single threshold both the expression sub-tables and
/// the side-effect report consult, so its boundary must hold exactly at
/// `EXAMPLE_COLUMN_MIN_WIDTH`.
#[test]
fn show_examples_threshold_is_inclusive() {
    use crate::commands::context_render::EXAMPLE_COLUMN_MIN_WIDTH;

    assert!(!show_examples(&Terminal::new_optimistic(
        EXAMPLE_COLUMN_MIN_WIDTH - 1
    )));
    assert!(show_examples(&Terminal::new_optimistic(EXAMPLE_COLUMN_MIN_WIDTH)));
    assert!(show_examples(&Terminal::new_optimistic(
        EXAMPLE_COLUMN_MIN_WIDTH + 1
    )));
}

/// Scalar array elements render with plain values — strings without JSON
/// quotes — while nested arrays/objects keep compact JSON serialization.
#[test]
fn format_value_renders_arrays_plainly() {
    let term = Terminal::new_optimistic(200);

    assert_eq!(
        format_value(&serde_json::json!(["alpha", "beta"]), &term),
        "alpha, beta",
    );
    assert_eq!(
        format_value(&serde_json::json!([1, 2, 3]), &term),
        "1, 2, 3",
    );
    assert_eq!(
        format_value(&serde_json::json!([true, false]), &term),
        "true, false",
    );
    // Nested structured elements keep compact JSON.
    assert_eq!(
        format_value(&serde_json::json!([{"k": 1}, ["x"]]), &term),
        r#"{"k":1}, ["x"]"#,
    );
}

/// A function's `Example` cell shows every example, one per line: inline ones
/// as `call ⇒ result`, a display-only one with its reason, and file-form ones
/// with the file's invocation and returns, a tab shown as a visible `\t`.
#[test]
fn function_examples_render_both_forms_one_per_line() {
    let mut term = Terminal::new_optimistic(140);
    term.color_depth = biscuit_terminal::discovery::detection::ColorDepth::None;
    term.is_tty = false;
    let overloads = |name: &str| {
        darkmatter::markdown::compose::expression::function_descriptors(name)
    };

    let tsv = format_function_examples(&overloads("as_tsv")[0], &term);
    assert!(
        tsv.lines().any(|line| line
            == r#"as_tsv(["a", "b", "c"]) ⇒ "a\tb\tc" (from function-examples/as_tsv.yaml)"#),
        "{tsv}"
    );
    assert!(!tsv.contains('\t'));

    let code_link = format_function_examples(&overloads("code_link")[0], &term);
    assert!(
        code_link.contains("⇒") && code_link.contains("(display only: "),
        "{code_link}"
    );

    let is_array = format_function_examples(&overloads("is_array")[0], &term);
    assert!(is_array.lines().any(|line| line == "is_array([1, 2, 3]) ⇒ true"), "{is_array}");
}

/// Verify that expression and side-effect reports render without
/// exceeding the 140ch contract at wide terminal widths.
#[test]
fn reports_render_within_140ch_contract_at_wide_terminals() {
    use biscuit_terminal::utils::block_constraint::visible_width;

    let term = Terminal::new_optimistic(200);

    // Build an expression-function table similar to the real report.
    let func_groups = group_expression_descriptors();
    let all_sigs: Vec<String> = func_groups
        .iter()
        .flat_map(|(_, funcs)| funcs.iter().map(|f| f.signature.to_string()))
        .collect();
    let sig_refs: Vec<&str> = all_sigs.iter().map(|s| s.as_str()).collect();
    let func_width = function_first_column_width("Function", sig_refs.into_iter());

    for (category, functions) in &func_groups {
        let columns = vec![
            TableColumn::new("Function")
                .with_min_width(func_width)
                .with_max_width(func_width),
            TableColumn::new("Description"),
            TableColumn::new("Example"),
        ];
        let mut table = Table::new().with_columns(columns);
        configure_shared_table(&mut table);

        for func in functions {
            table.add_row(vec![
                inline_code_text(&func.signature, &term).into(),
                inline_code_text(&func.description, &term).into(),
                format_function_examples(func, &term).into(),
            ]);
        }

        let out = render_table_within_contract(&table, &term);
        let max = out.lines().map(|l| visible_width(l) as usize).max().unwrap_or(0);
        assert!(
            max <= 140,
            "expression table for '{category}' exceeded 140ch (max={max})"
        );
    }

    // Build a side-effect table similar to the real report.
    let effect_groups = group_effect_descriptors();
    let all_effect_sigs: Vec<String> = effect_groups
        .iter()
        .flat_map(|(_, effects)| effects.iter().map(|e| e.signature.to_string()))
        .collect();
    let effect_sig_refs: Vec<&str> = all_effect_sigs.iter().map(|s| s.as_str()).collect();
    let cap_width = function_first_column_width("Capability", effect_sig_refs.into_iter());

    for (category, effects) in &effect_groups {
        let out = render_table_resilient(&term, |layout| {
            let mut capability = report_column("Capability");
            if layout == TableLayout::Pinned {
                capability = capability.with_min_width(cap_width).with_max_width(cap_width);
            }
            let mut table = Table::new().with_columns(vec![
                capability,
                report_column("Description"),
                report_column("Example"),
                report_column("Safety"),
            ]);
            configure_shared_table(&mut table);

            for effect in effects {
                table.add_row(vec![
                    inline_code_text(effect.signature, &term).into(),
                    inline_code_text(effect.description, &term).into(),
                    format_effect_example(effect.example(), &term).into(),
                    format_safety(effect.safety, &term).into(),
                ]);
            }
            table
        });
        let max = out.lines().map(|l| visible_width(l) as usize).max().unwrap_or(0);
        assert!(
            max <= 140,
            "side-effect table for '{category}' exceeded 140ch (max={max})"
        );
    }
}

/// The values report has no document, so the root-document identity variables
/// must project their absent-document shape rather than a fabricated one.
///
/// `ctx.id` and `ctx.sid` are the exception: they identify the *execution*, so
/// they are present even with no document. A regression that synthesized a
/// placeholder document here would report a `ctx.hash` no composition of any
/// real file could produce.
#[test]
fn values_report_projects_the_absent_document_identity() {
    let context = ComposeContext::capture_for_dir(&std::env::temp_dir());
    let values = context.values();

    for key in ["self", "last_updated", "hash"] {
        assert_eq!(
            values.get(key),
            Some(&serde_json::Value::Null),
            "`ctx.{key}` has no answer without a document"
        );
    }
    for key in ["id", "sid"] {
        assert!(
            values.get(key).and_then(serde_json::Value::as_str).is_some(),
            "`ctx.{key}` identifies the execution and is present regardless"
        );
    }
}
