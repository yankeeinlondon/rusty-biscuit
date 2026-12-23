//! `md schema about` implementation.
//!
//! Renders a human-readable reference for the SimplifiedSchema authoring
//! language from the typed descriptor catalog in
//! `darkmatter::markdown::schemas`, plus (under `--verbose`) the derived
//! `ctx.*` context-variable catalog and the typed expression-function
//! signatures. All three surfaces are read from compiled-in descriptor
//! catalogs, so the command stays documentation-only — it performs no document
//! parsing, no context capture, no `EffectEngine` construction, no file
//! resolution, and no network access. The only observable side effect is
//! printing to stdout. A data output always carries the whole catalog.

use biscuit_terminal::components::list::UnorderedList;
use biscuit_terminal::components::prose::{InlineProse, LineBreaks, Prose};
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::components::status::{Status, StatusState};
use biscuit_terminal::components::table::{Table, TableCellContent, TableColumn};
use biscuit_terminal::output::{OutputTarget, WidthRequest};
use biscuit_terminal::discovery::detection::ColorMode as TerminalColorMode;
use biscuit_terminal::terminal::Terminal;
use biscuit_terminal::utils::layout::WordWrap;
use color_eyre::eyre::Result;
use darkmatter::markdown::compose::context::context_variable_groups;
use darkmatter::markdown::compose::expression::expression_function_catalog;
use darkmatter::markdown::highlighting::CodeBlockMode;
use darkmatter::markdown::highlighting::ColorMode as MarkdownColorMode;
use darkmatter::markdown::Markdown;
use darkmatter::markdown::output::TerminalOptions;
use darkmatter::markdown::output::command::{AboutData, CommandValue, prose_document};
use renderable::{OutputOptions, Width};
use crate::args::Cli;
use crate::output::command::{CommandRun, Completed, DataShape};
use darkmatter::markdown::schemas::{
    AlphanumericOptionDescriptor, CoercionRuleDescriptor, InlineObjectRuleDescriptor, MatchSafeConstraintDescriptor,
    SchemaConstraintDescriptor, SchemaShapeDescriptor, SchemaTypeDescriptor,
    TriggerGrammarDescriptor, ValidationBehaviorDescriptor,
    coercion_rule_descriptors, inline_object_rule_descriptors, schema_constraint_descriptors,
    schema_shape_descriptors, schema_type_descriptors, validation_behavior_descriptors,
    match_safe_constraint_descriptors, trigger_grammar_descriptors,
};
use renderable::markdown::code_span;

const LEFT_MARGIN_CH: u32 = 1;
const RIGHT_MARGIN_CH: u32 = 2;

fn markdown_color_mode_from_terminal(mode: TerminalColorMode) -> MarkdownColorMode {
    match mode {
        TerminalColorMode::Light => MarkdownColorMode::Light,
        TerminalColorMode::Dark | TerminalColorMode::Unknown => MarkdownColorMode::Dark,
    }
}

/// Run `md schema about`.
pub fn run_about(output: OutputTarget, code_block_mode: CodeBlockMode, cli: &Cli) -> Result<()> {
    let skeleton = serde_json::json!({ "sections": [] });
    let run = CommandRun::begin(output, cli.width, WidthRequest::Auto, cli.verbose, DataShape::Typed(skeleton))?;
    let verbose = cli.verbose > 0;
    let data = AboutData::catalog();
    let prose = prose_document(&about_markdown(&data, verbose));
    let value = CommandValue::new(data, prose).with_terminal(move |options| {
        about_report(options, verbose, code_block_mode).unwrap_or_else(|error| error.to_string())
    });
    run.finish(Ok(Completed::success(value)))
}

fn about_report(options: &OutputOptions, verbose: bool, code_block_mode: CodeBlockMode) -> Result<String> {
    let terminal = Terminal::from_output_options(options);
    let mut report = SchemaAboutReport::new(&terminal, options, code_block_mode);

    report.header()?;
    report.shapes(schema_shape_descriptors())?;
    report.types(schema_type_descriptors())?;
    report.constraints(schema_constraint_descriptors())?;
    report.triggers(trigger_grammar_descriptors(), match_safe_constraint_descriptors())?;
    if verbose {
        report.inline_object_rules(inline_object_rule_descriptors())?;
        report.coercion_rules(coercion_rule_descriptors())?;
        report.validation_behavior(validation_behavior_descriptors())?;
        report.context_variables()?;
        report.expression_functions()?;
    } else {
        report.verbose_hint();
    }

    Ok(report.out)
}

/// The sections a formatted output shows without `--verbose`.
const SUMMARY_SECTIONS: &[&str] = &["shapes", "types", "constraints", "trigger_grammar", "match_safe_constraints"];

/// The catalog as a Markdown reference, for the Markdown and HTML outputs.
fn about_markdown(data: &AboutData, verbose: bool) -> String {
    let mut out = String::from("# SimplifiedSchema Language Reference\n");
    for section in data.sections.iter().filter(|section| verbose || SUMMARY_SECTIONS.contains(&section.id)) {
        out.push_str(&format!("\n## {}\n\n{}\n\n", section.title, section.description));
        if section.id == "context_variables" {
            out.push_str(&context_catalog_markdown());
            continue;
        }
        for entry in &section.entries {
            out.push_str(&format!("- {} — {}\n", code_span(&entry.name), entry.description.replace('\n', " ")));
            if let Some(example) = &entry.example {
                out.push_str(&format!("  - example: {}\n", code_span(&example.replace('\n', "\\n"))));
            }
            if !entry.constraints.is_empty() {
                let names: Vec<String> = entry.constraints.iter().map(|name| code_span(name)).collect();
                out.push_str(&format!("  - constraints: {}\n", names.join(", ")));
            }
            for detail in &entry.details {
                // A keyword such as `<type>` is code, not raw HTML.
                let value = detail.value.replace('\n', " ");
                let value = if detail.name == "keyword" { code_span(&value) } else { value };
                out.push_str(&format!("  - {}: {value}\n", detail.name));
            }
        }
    }
    out
}

struct SchemaAboutReport<'a> {
    terminal: &'a Terminal,
    /// The columns components are laid out in, when the report has any.
    width: Option<u32>,
    /// The output width, which `width` cannot express when there is none.
    output_width: Width,
    profile: renderable::TerminalProfile,
    previous_blank: bool,
    code_block_mode: CodeBlockMode,
    out: String,
}

impl<'a> SchemaAboutReport<'a> {
    fn new(terminal: &'a Terminal, options: &OutputOptions, code_block_mode: CodeBlockMode) -> Self {
        let margin_width = LEFT_MARGIN_CH + RIGHT_MARGIN_CH;
        let width = terminal.columns().map(|columns| columns.saturating_sub(margin_width).max(1));
        let output_width = width.map_or(options.width, Width::Columns);
        Self {
            terminal,
            width,
            output_width,
            profile: options.terminal_profile.clone(),
            previous_blank: true,
            code_block_mode,
            out: String::new(),
        }
    }

    fn header(&mut self) -> Result<()> {
        self.prose("<b><yellow>SimplifiedSchema Language Reference</yellow></b>");
        self.blank();
        self.markdown(
            "A SimplifiedSchema describes the frontmatter a Markdown file expects. Put it under \
             `$schema` to name required fields, allowed types, defaults, and simple constraints. \
             Darkmatter uses that schema when you run `md schema validate` and during compose, so \
             invalid frontmatter fails early and common string values can be coerced before the \
             page is rendered.",
        )?;
        self.blank();
        self.markdown(
            "Use this as a quick authoring reference: what shapes are allowed, which type \
             keywords exist, which constraints can be attached, and what Darkmatter does with \
             values during compose.",
        )?;
        Ok(())
    }

    fn shapes(&mut self, shapes: &[SchemaShapeDescriptor]) -> Result<()> {
        self.heading("Schema Shapes");
        self.markdown(
            "A `$schema` value can use any of these forms. Choose the simplest shape that \
             describes the frontmatter you expect.",
        )?;
        let mut markdown = String::new();
        for shape in shapes {
            markdown.push_str(&format!(
                "- **{}.** {}\n  - Example: `{}`\n",
                escape_markdown(shape.name),
                shape.description,
                shape.example.replace('\n', "\\n")
            ));
        }
        self.blank();
        self.markdown(markdown)?;
        Ok(())
    }

    fn types(&mut self, types: &[SchemaTypeDescriptor]) -> Result<()> {
        self.heading("Type System");
        let rows = types
            .iter()
            .map(|t| {
                vec![
                    rows_cell(format_type_names(t)),
                    prose_cell(markdown_inline_to_prose(t.description)),
                    prose_cell(format_constraint_names(t.accepted_constraints)),
                ]
            })
            .collect();
        self.table(
            vec![
                TableColumn::new("Type")
                    .with_max_width(15)
                    .with_word_wrap(WordWrap::WrapProse(Some(4), None)),
                TableColumn::new("Meaning")
                    .with_min_width(24)
                    .with_word_wrap(WordWrap::WrapProse(Some(6), None)),
                TableColumn::new("Constraints")
                    .with_min_width(24)
                    .with_word_wrap(WordWrap::BespokeProse(
                        Some(4),
                        vec![' ', ',', '/', ';', '(', ')'],
                        None,
                    )),
            ],
            rows,
        );
        self.type_vocabulary_notes()?;
        for t in types.iter().filter(|t| !t.type_options.is_empty()) {
            self.type_options(t)?;
        }
        Ok(())
    }

    /// The options a type takes before the first `;`, with their effects and
    /// the conditions under which the canonical form drops them.
    fn type_options(&mut self, t: &SchemaTypeDescriptor) -> Result<()> {
        self.heading(&format!("Type Options: {}", escape_prose(t.keyword)));
        self.markdown(format!(
            "Options go before the first `;` in `{keyword}(...)`, separated by commas, and are \
             part of the type's identity; constraints follow the `;`. For example \
             `{keyword}(allow-dashes; min(1))`. An option that cannot change the accepted values \
             is redundant: the canonical form drops it, and options are listed in the order \
             below.",
            keyword = t.keyword,
        ))?;
        let rows = t
            .type_options
            .iter()
            .map(|option| {
                vec![
                    prose_cell(format!("<b>{}</b>", escape_prose(option.keyword()))),
                    rows_cell(format_option_effect(option)),
                ]
            })
            .collect();
        self.table(
            vec![
                TableColumn::new("Option")
                    .with_min_width(20)
                    .with_word_wrap(WordWrap::BespokeProse(Some(4), vec!['-'], None)),
                TableColumn::new("Effect")
                    .with_min_width(30)
                    .with_word_wrap(WordWrap::WrapProse(Some(6), None)),
            ],
            rows,
        );
        Ok(())
    }

    fn type_vocabulary_notes(&mut self) -> Result<()> {
        self.markdown(
            r#"Any of the above types can be made into an array by adding `[]` to the end of the type:

```yaml
$schema:
    # a string type
    foo: string
    # can be made into a string array
    bar: string[]
```

All types listed here, including those with the `[]` array modifier, can add constraints to the type by putting parentheses after the type. Multiple constraints are always delimited by the `;` character. As an example:

```yaml
$schema:
  foo: string(required)
  bar: "number(required; min(0); max(10))"
  baz: "string[](min(1))"
```

In this example, constraints are added to a string, a number, and an array of strings. The next section lists the available constraints.

> **Note:** the _values_ in schemas must be valid YAML strings. In some cases you won't need to put single or double quotes around them, but you can always quote the string and then you don't need to think about it."#,
        )
    }

    fn constraints(&mut self, constraints: &[SchemaConstraintDescriptor]) -> Result<()> {
        self.heading("Constraint Vocabulary");
        self.markdown(
            "Constraints go inside `(...)` after a type, separated by commas or semicolons. \
             They narrow what a value may contain or provide metadata such as defaults.",
        )?;
        let wide = self.width.is_none_or(|width| width >= 120);
        let use_min_width = if wide { 26 } else { 20 };
        let applies_to_max_width = if wide { 24 } else { 16 };
        let meaning_min_width = if wide { 42 } else { 26 };
        let rows = constraints
            .iter()
            .map(|c| {
                vec![
                    prose_cell(format_constraint_use(c)),
                    prose_cell(format_targets(c.target_types)),
                    rows_cell(format_constraint_meaning(c)),
                ]
            })
            .collect();
        self.table(
            vec![
                TableColumn::new("Write")
                    .with_min_width(use_min_width)
                    .with_word_wrap(WordWrap::BespokeProse(
                        Some(4),
                        vec![' ', ',', '/', ';', '(', ')'],
                        None,
                    )),
                TableColumn::new("Applies To")
                    .with_min_width(12)
                    .with_max_width(applies_to_max_width)
                    .with_word_wrap(WordWrap::BespokeProse(
                        Some(4),
                        vec![' ', ',', '/', ';'],
                        None,
                    )),
                TableColumn::new("Meaning")
                    .with_min_width(meaning_min_width)
                    .with_word_wrap(WordWrap::WrapProse(Some(6), None)),
            ],
            rows,
        );
        Ok(())
    }

    fn triggers(
        &mut self,
        grammar: &[TriggerGrammarDescriptor],
        constraints: &[MatchSafeConstraintDescriptor],
    ) -> Result<()> {
        self.heading("Trigger Schemas");
        self.markdown("Trigger schemas activate an object-schema payload for matching documents. Their match language is pure and side-effect-free.")?;
        let mut markdown = String::new();
        for item in grammar {
            markdown.push_str(&format!(
                "- **{}.** {} — {}\n",
                escape_markdown(item.name),
                code_span(item.form),
                item.description,
            ));
        }
        self.markdown(markdown)?;
        self.markdown(format!(
            "**Match-safe constraints only:** {}. Constraints such as `default`, `generated`, `suggest`, `eager`, `match`, and `scheme` are rejected because trigger evaluation cannot transform values or consult external state.",
            constraints.iter().map(|item| format!("`{}`", item.keyword)).collect::<Vec<_>>().join(", ")
        ))?;
        self.blank();
        Ok(())
    }

    fn inline_object_rules(&mut self, rules: &[InlineObjectRuleDescriptor]) -> Result<()> {
        self.heading("Nested Objects");
        self.markdown(
            "Inline object literals are for nested frontmatter values. Use them when a property \
             is itself an object and you want Darkmatter to validate the fields inside it.",
        )?;
        self.detail_list(
            rules.iter().map(|r| (&r.name, &r.rule, &r.description)),
            "Details",
        )?;
        Ok(())
    }

    fn coercion_rules(&mut self, rules: &[CoercionRuleDescriptor]) -> Result<()> {
        self.heading("Compose-time Coercion");
        self.markdown(
            "When a schema expects a boolean or number, compose can turn common string forms into \
             real values before later compose stages run.",
        )?;
        self.detail_list(
            rules.iter().map(|r| (&r.name, &r.rule, &r.description)),
            "Behavior",
        )?;
        Ok(())
    }

    fn validation_behavior(&mut self, behaviors: &[ValidationBehaviorDescriptor]) -> Result<()> {
        self.heading("Validation Notes");
        self.markdown(
            "These notes explain how Darkmatter applies schemas in real documents.",
        )?;
        self.detail_list(
            behaviors.iter().map(|b| (&b.name, &b.rule, &b.description)),
            "Details",
        )?;
        Ok(())
    }

    fn context_variables(&mut self) -> Result<()> {
        self.heading("Context Variables");
        self.markdown(
            "`ctx.*` variables are captured at compose time and available in `{{ }}` \
             interpolation and expressions. Types and descriptions are projected from the base \
             frontmatter schema, so this list stays in step with validation.",
        )?;
        self.markdown(context_catalog_markdown())?;
        Ok(())
    }

    fn expression_functions(&mut self) -> Result<()> {
        self.heading("Expression Functions");
        self.markdown(
            "Read-side functions callable in `{{ }}` interpolation and `$( )` frontmatter values. \
             Each signature shows its parameter and return types; a fallible function returns a \
             `... | error` union.",
        )?;
        self.markdown(expression_function_signatures_markdown())?;
        Ok(())
    }

    fn heading(&mut self, title: &str) {
        self.blank();
        self.prose(format!("<b>{}</b>", title));
        self.blank();
    }

    fn prose<T: Into<String>>(&mut self, text: T) {
        let rendered = Prose::new(text.into())
            .with_word_wrap(WordWrap::WrapProse(Some(8), None));
        let rendered = self.fit(&rendered);
        self.block(&rendered);
    }

    fn markdown<T: Into<String>>(&mut self, text: T) -> Result<()> {
        let options = self.markdown_options();
        let rendered = Markdown::from(text.into()).as_terminal(options)?;
        self.block(&rendered);
        Ok(())
    }

    fn markdown_options(&self) -> TerminalOptions {
        let mut options = TerminalOptions::default();
        options.width = Some(self.output_width);
        options.color_mode = markdown_color_mode_from_terminal(self.terminal.color_mode());
        options.code_block_mode = self.code_block_mode;
        options.output_profile = Some(self.profile.clone());
        options
    }

    fn detail_list<'b, I>(&mut self, rules: I, detail_label: &str) -> Result<()>
    where
        I: IntoIterator<Item = (&'b &'static str, &'b &'static str, &'b &'static str)>,
    {
        self.blank();
        let mut list = UnorderedList::empty();
        for (name, detail, description) in rules {
            let item = if detail.trim().is_empty() {
                format!(
                    "<b>{}</b>. {}",
                    escape_prose(name),
                    escape_prose(&plain_markdown_text(description))
                )
            } else {
                format!(
                    "<b>{}</b>. {}\n  - {}: {}",
                    escape_prose(name),
                    escape_prose(&plain_markdown_text(description)),
                    escape_prose(detail_label),
                    escape_prose(&plain_markdown_text(detail))
                )
            };
            list.add(
                Prose::new(item)
                    .with_line_breaks(LineBreaks::Hard)
                    .with_word_wrap(WordWrap::WrapProse(Some(8), Some(2))),
            );
        }
        let rendered = self.fit(&list);
        self.block(&rendered);
        self.blank();
        Ok(())
    }

    fn verbose_hint(&mut self) {
        self.blank();
        let status = Status::from_prose("use <blue>--verbose</blue> to see additional details")
            .state(StatusState::Info);
        self.block(&status.render(self.terminal));
    }

    fn table(&mut self, columns: Vec<TableColumn>, rows: Vec<Vec<TableCellContent>>) {
        self.blank();
        let table = Table::new()
            .with_columns(columns.clone())
            .with_data(rows.clone())
            .alternate_background_color();
        if self.width.is_none_or(|width| table.plan_widths(width).is_ok()) {
            let rendered = self.fit(&table);
            self.block(&rendered);
        } else {
            self.stacked_rows(&columns, &rows);
        }
        self.blank();
    }

    /// The rows of a table too narrow for its columns, as a list that names each
    /// column, so a narrow width costs layout rather than content.
    fn stacked_rows(&mut self, columns: &[TableColumn], rows: &[Vec<TableCellContent>]) {
        let mut list = UnorderedList::empty();
        for row in rows {
            let mut cells = columns.iter().zip(row);
            let first = cells.next().map(|(_, cell)| cell_markup(cell)).unwrap_or_default();
            let rest: Vec<String> = cells
                .map(|(column, cell)| format!("<b>{}</b>: {}", escape_prose(&column.header), cell_markup(cell)))
                .collect();
            let item = std::iter::once(first).chain(rest).collect::<Vec<_>>().join("\n");
            list.add(
                Prose::new(item)
                    .with_line_breaks(LineBreaks::Hard)
                    .with_word_wrap(WordWrap::WrapProse(Some(8), Some(2))),
            );
        }
        let rendered = self.fit(&list);
        self.block(&rendered);
    }

    /// `component` inside the report's margins, which an unbounded report does
    /// not have to fit.
    fn fit(&self, component: &impl TerminalRenderable) -> String {
        match self.width {
            Some(width) => component.render_in_width(self.terminal, width),
            None => component.render(self.terminal),
        }
    }

    fn block(&mut self, rendered: &str) {
        for line in rendered.lines() {
            if line.trim().is_empty() {
                self.blank();
            } else {
                self.out.push_str(&" ".repeat(LEFT_MARGIN_CH as usize));
                self.out.push_str(line);
                self.out.push('\n');
                self.previous_blank = false;
            }
        }
    }

    fn blank(&mut self) {
        if !self.previous_blank {
            self.out.push('\n');
            self.previous_blank = true;
        }
    }
}

/// Renders the derived `ctx.*` catalog as a Markdown reference: one
/// level-three heading per category of the `ctx` namespace, in its
/// `categories:` order, over a flat list of that category's members in
/// declaration order. Both the terminal report and the Markdown/HTML outputs
/// use it, and the context-variables topic page embeds its exact output.
fn context_catalog_markdown() -> String {
    let mut out = String::new();
    for group in context_variable_groups() {
        out.push_str(&format!("\n### {}\n\n", escape_markdown(&group.category.name)));
        for descriptor in &group.members {
            let optionality = if descriptor.required { "" } else { " _(optional)_" };
            out.push_str(&format!(
                "- **ctx.{}** — `{}`{optionality} — {}\n",
                escape_markdown(descriptor.name),
                descriptor.display_type,
                descriptor.description,
            ));
        }
    }
    out
}

/// Renders the typed expression-function signatures as a Markdown reference:
/// categories in the catalog's `categories:` list order, functions
/// alphabetical within each, every overload on its own line.
fn expression_function_signatures_markdown() -> String {
    let catalog = expression_function_catalog();
    let mut out = String::new();
    for category in &catalog.categories {
        let mut group = catalog.descriptors.iter().filter(|d| d.category == category.name).peekable();
        if group.peek().is_none() {
            continue;
        }
        out.push_str(&format!("\n**{}**\n\n", escape_markdown(&category.name)));
        for descriptor in group {
            out.push_str(&format!(
                "- `{}` — {}\n",
                descriptor.typed_signature(),
                descriptor.description,
            ));
        }
    }
    out
}

fn prose_cell<T: Into<String>>(text: T) -> TableCellContent {
    InlineProse::new(text.into()).into()
}

/// A cell whose single newlines start new rows (a summary, then `- ` rows).
fn rows_cell<T: Into<String>>(text: T) -> TableCellContent {
    InlineProse::new(text.into()).with_line_breaks(LineBreaks::Hard).into()
}

/// A cell's Prose markup. Its `Display` is already painted, for a terminal that
/// may not be this one.
fn cell_markup(cell: &TableCellContent) -> String {
    match cell {
        TableCellContent::StyledInlineProse(prose) => prose.content().to_string(),
        other => other.to_string(),
    }
}

fn format_constraint_use(constraint: &SchemaConstraintDescriptor) -> String {
    match constraint.keyword {
        "min" => "min(<dim>number</dim>)".to_string(),
        "max" => "max(<dim>number</dim>)".to_string(),
        "default" => "default(<dim>value</dim>)".to_string(),
        "pattern" => "pattern(<dim>regex</dim>)".to_string(),
        "<members>" => "enum(<dim>member, ...</dim>)".to_string(),
        "match" => "match(<dim>glob, ...</dim>)".to_string(),
        "scheme" => "scheme(<dim>http, https, ...</dim>)".to_string(),
        _ => escape_prose(constraint.form),
    }
}

fn format_constraint_meaning(constraint: &SchemaConstraintDescriptor) -> String {
    match constraint.keyword {
        "min" => {
            "Sets a lower bound.\n\
             - <b>string</b>: minimum length\n\
             - <b>number</b>: minimum value\n\
             - <b>array</b>: minimum item count"
                .to_string()
        }
        "max" => {
            "Sets an upper bound.\n\
             - <b>string</b>: maximum length\n\
             - <b>number</b>: maximum value\n\
             - <b>array</b>: maximum item count"
                .to_string()
        }
        _ => markdown_inline_to_prose(constraint.description),
    }
}

/// The type keyword, then one row per alias.
fn format_type_names(t: &SchemaTypeDescriptor) -> String {
    let mut names = format!("<b>{}</b>", escape_prose(t.keyword));
    for alias in t.aliases {
        names.push_str(&format!("\n<dim>alias:</dim> {}", escape_prose(alias)));
    }
    names
}

/// The option's effect, then one row per condition that makes it redundant.
fn format_option_effect(option: &AlphanumericOptionDescriptor) -> String {
    let effect = option.effect();
    let mut chars = effect.chars();
    let capitalized = match chars.next() {
        Some(first) => format!("{}{}", first.to_uppercase(), chars.as_str()),
        None => String::new(),
    };
    let mut text = markdown_inline_to_prose(&capitalized);
    if let Some(needed) = option.redundant_without {
        text.push_str(&format!("\n- redundant without <b>{}</b>", escape_prose(needed.as_keyword())));
    }
    if let Some(other) = option.redundant_with {
        text.push_str(&format!("\n- redundant with <b>{}</b>", escape_prose(other.as_keyword())));
    }
    text
}

fn format_constraint_names(constraints: &[&str]) -> String {
    constraints
        .iter()
        .map(|keyword| escape_prose(keyword))
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_targets(targets: &str) -> String {
    targets.replace(" | ", ", ")
}

fn escape_prose(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' | '*' | '_' | '[' | ']' | '(' | ')' | '<' | '>' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn escape_markdown(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' | '*' | '_' | '[' | ']' | '(' | ')' | '<' | '>' | '`' => {
                escaped.push('\\');
                escaped.push(ch);
            }
            _ => escaped.push(ch),
        }
    }
    escaped
}

fn plain_markdown_text(text: &str) -> String {
    text.replace('`', "")
}

fn markdown_inline_to_prose(text: &str) -> String {
    let mut rendered = String::with_capacity(text.len());
    let mut rest = text;

    while let Some(open) = rest.find('`') {
        rendered.push_str(&escape_prose(&rest[..open]));
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('`') else {
            rendered.push_str(&escape_prose(&rest[open..]));
            return rendered;
        };

        rendered.push_str("<dim>");
        rendered.push_str(&escape_prose(&after_open[..close]));
        rendered.push_str("</dim>");
        rest = &after_open[close + 1..];
    }

    rendered.push_str(&escape_prose(rest));
    rendered
}

#[cfg(test)]
mod tests {
    use super::*;
    use biscuit_terminal::discovery::detection::ColorMode as TerminalColorMode;
    use darkmatter::markdown::highlighting::{
        CodeHighlighter, ColorMode as MarkdownColorMode, ThemePair,
    };
    use syntect::easy::HighlightLines;
    use syntect::highlighting::Color;

    fn terminal_for_mode(mode: TerminalColorMode) -> Terminal {
        let mut terminal = Terminal::new_optimistic(120);
        terminal.color_mode = mode;
        terminal
    }

    fn fg_sgr(color: Color) -> String {
        format!("\x1b[38;2;{};{};{}m", color.r, color.g, color.b)
    }

    fn bg_sgr(color: Color) -> String {
        format!("\x1b[48;2;{};{};{}m", color.r, color.g, color.b)
    }

    fn one_half_yaml_color(mode: MarkdownColorMode, line: &str, token: &str) -> Color {
        let highlighter = CodeHighlighter::new(ThemePair::OneHalf, mode);
        let syntax = darkmatter::markdown::language_grammar::LanguageGrammar::yaml()
            .resolve(highlighter.syntax_set())
            .expect("yaml syntax");
        let mut hl = HighlightLines::new(syntax, highlighter.theme());
        let token_start = line
            .find(token)
            .unwrap_or_else(|| panic!("missing token {token:?} in source line {line:?}"));
        let mut offset = 0;
        hl.highlight_line(line, highlighter.syntax_set())
            .expect("highlight line")
            .into_iter()
            .find_map(|(style, text)| {
                let end = offset + text.len();
                let matched = (offset..end).contains(&token_start);
                offset = end;
                matched.then_some(style.foreground)
            })
            .unwrap_or_else(|| panic!("missing token {token:?} in highlighted line {line:?}"))
    }

    fn one_half_background(mode: MarkdownColorMode) -> Color {
        CodeHighlighter::new(ThemePair::OneHalf, mode)
            .theme()
            .settings
            .background
            .expect("theme background")
    }

    fn render_schema_about_markdown(mode: TerminalColorMode) -> String {
        let terminal = terminal_for_mode(mode);
        let output = OutputOptions::new(Width::Columns(terminal.width()), terminal.output_profile());
        let report = SchemaAboutReport::new(&terminal, &output, CodeBlockMode::default());
        let mut options = report.markdown_options();
        options.code_theme = ThemePair::OneHalf;
        options.prose_theme = ThemePair::OneHalf;
        Markdown::from(
            "```yaml\n$schema:\n    # a string type\n    bar: string[]\n```\n",
        )
        .as_terminal(options)
        .expect("schema-about markdown render")
    }

    fn assert_yaml_uses_exact_theme(output: &str, expected_mode: MarkdownColorMode) {
        let background = one_half_background(expected_mode);
        let comment = one_half_yaml_color(expected_mode, "    # a string type", "#");
        let object_key = one_half_yaml_color(expected_mode, "    bar: string[]", "bar");
        let string_value = one_half_yaml_color(expected_mode, "    bar: string[]", "string[]");

        assert!(
            output.contains(&bg_sgr(background)),
            "expected OneHalf {:?} background RGB({},{},{}), raw:\n{output:?}",
            expected_mode,
            background.r,
            background.g,
            background.b,
        );
        assert!(
            output.contains(&format!("{}#", fg_sgr(comment)))
                && output.contains(&format!("{} a string type", fg_sgr(comment))),
            "expected OneHalf {:?} comment RGB({},{},{}), raw:\n{output:?}",
            expected_mode,
            comment.r,
            comment.g,
            comment.b,
        );
        assert!(
            output.contains(&format!("{}bar", fg_sgr(object_key))),
            "expected OneHalf {:?} YAML key RGB({},{},{}), raw:\n{output:?}",
            expected_mode,
            object_key.r,
            object_key.g,
            object_key.b,
        );
        assert!(
            output.contains(&format!("{}string[]", fg_sgr(string_value))),
            "expected OneHalf {:?} YAML scalar RGB({},{},{}), raw:\n{output:?}",
            expected_mode,
            string_value.r,
            string_value.g,
            string_value.b,
        );
    }

    /// The report a color terminal shows, with its escape codes intact.
    fn styled_about_report(verbose: bool, mode: CodeBlockMode) -> String {
        let terminal = Terminal::new_optimistic(80);
        let output = OutputOptions::new(Width::Columns(terminal.width()), terminal.output_profile());
        about_report(&output, verbose, mode).expect("schema about renders")
    }

    fn plain_about_report(verbose: bool) -> String {
        biscuit_terminal::utils::escape_codes::strip_escape_codes(styled_about_report(verbose, CodeBlockMode::default()))
    }

    #[test]
    fn code_block_dark_and_light_differ() {
        assert_ne!(
            styled_about_report(false, CodeBlockMode::Dark),
            styled_about_report(false, CodeBlockMode::Light),
            "forcing the dark vs light code-block variant must change the rendered output"
        );
    }

    #[test]
    fn tables_carry_background_stripes_when_color_is_available() {
        assert!(styled_about_report(false, CodeBlockMode::default()).contains("\x1b[48"));
    }

    #[test]
    fn verbose_report_wraps_each_link_overload_as_its_own_item() {
        let plain = plain_about_report(true);
        let link_overloads = concat!(
            " - link(file: file | null) -> string | null | error \u{2014} Creates a Markdown link\n",
            "   to a local file, using its relative path as the link text and its\n",
            "   absolute path as the destination. HTTP(S) URLs are rejected because they\n",
            "   need a description; null passes through.\n",
            " - link(target: file | null, desc: string | null) -> string | null | error \u{2014}\n",
            "   Creates a Markdown link to a local file or an HTTP(S) URL with the given\n",
            "   description as its text; null passes through.\n",
        );
        assert!(plain.contains(link_overloads), "{plain}");
    }

    #[test]
    fn report_uses_readable_terminal_components() {
        let plain = plain_about_report(false);
        let type_system = plain
            .split("Type System")
            .nth(1)
            .and_then(|after_heading| after_heading.split("Constraint Vocabulary").next())
            .expect("type system section should precede constraint vocabulary");

        assert!(
            plain.contains("┌"),
            "type/constraint sections should render real tables"
        );
        assert!(
            !plain.contains("file://"),
            "schema examples must not be interpreted as Markdown links"
        );
        assert!(
            !plain.contains("```"),
            "code examples should render as code blocks instead of literal Markdown fences"
        );
        assert!(
            !plain.contains('`'),
            "inline code spans should render as styled text instead of raw backtick-delimited Markdown"
        );
        assert!(
            !plain.contains("Table could not be rendered"),
            "schema about tables should fit the report width"
        );
        assert!(
            !plain.contains("all types (and array properties"),
            "universal constraint targets should not special-case arrays awkwardly"
        );
        assert!(
            !plain.contains("array-level"),
            "array constraint rows should use plain `array` language"
        );
        assert!(
            !plain.contains("string context"),
            "constraint examples should not carry implementation-context labels"
        );
        assert!(
            !plain.contains("min (string)")
                && !plain.contains("min (number)")
                && !plain.contains("min (array)")
                && !plain.contains("max (string)")
                && !plain.contains("max (number)")
                && !plain.contains("max (array)"),
            "min/max should be documented once each instead of repeated per type"
        );
        assert!(
            plain.contains("min(number)")
                && plain.contains("max(number)")
                && plain.contains("minimum length")
                && plain.contains("minimum value")
                && plain.contains("minimum item count")
                && plain.contains("maximum length")
                && plain.contains("maximum value")
                && plain.contains("maximum item count"),
            "consolidated min/max rows should explain each applicable type in user-facing terms"
        );
        assert!(
            !plain.contains("│ Arity ") && !plain.contains("│ Form ") && !plain.contains("│ Target "),
            "constraint table headings should be author-facing"
        );
        assert!(
            plain.contains("│ Write ")
                && plain.contains("│ Applies To ")
                && plain.contains("│ Meaning "),
            "constraint table should name usage and applicability clearly"
        );
        assert!(
            !plain.contains("default(\n") && !plain.contains("pattern(\n"),
            "constraint usage examples should not wrap immediately after the opening parenthesis"
        );
        assert!(
            !plain.contains("This report is generated from the typed descriptor catalog")
                && !plain.contains("documentation-only: it performs no document parsing"),
            "awkward implementation footer should not be user-visible"
        );
        assert!(
            !plain.contains("\n\n\n"),
            "schema about should not emit more than one blank line between blocks"
        );
        assert!(
            plain.contains("page is rendered.\n\n Use this"),
            "paragraph blocks should be separated by a blank line"
        );
        assert!(
            plain.contains("frontmatter you expect.\n\n - Single object"),
            "unordered lists should have a blank line before them"
        );
        assert!(
            plain.contains("Type System\n\n ┌"),
            "tables should have a blank line before them"
        );
        assert!(
            type_system.contains("│ Type ") && !type_system.contains("│ Keyword "),
            "type table should use the author-facing `Type` column heading"
        );
        assert!(
            !type_system.contains("match(glob") && !type_system.contains("scheme(http"),
            "type table should list constraint names without constraint parameters"
        );
        assert!(
            plain.contains("┘\n\n Any of the above types can be made into an array"),
            "type vocabulary notes should start after the table with a blank line"
        );
        assert!(
            plain.contains("bar: string[]") && plain.contains("baz: \"string[](min(1))\""),
            "type vocabulary notes should include array and constrained-array examples"
        );
        assert!(
            plain.contains("Note: the values in schemas must be valid YAML strings"),
            "type notes should explain that schema values are YAML strings and may be quoted"
        );
        assert!(
            plain.contains("use --verbose to see additional details"),
            "non-verbose output should tell readers how to see additional details"
        );
        assert!(
            !plain.contains("Nested Objects")
                && !plain.contains("Compose-time Coercion")
                && !plain.contains("Validation Notes"),
            "advanced schema details should only render with --verbose"
        );
        assert!(
            plain
                .lines()
                .filter(|line| !line.is_empty())
                .all(|line| line.starts_with(' ')),
            "nonblank report lines should use the document left margin"
        );
    }

    const CTX_DOC_BEGIN_MARKER: &str =
        "<!-- BEGIN GENERATED: ctx catalog (source: md schema about / context_catalog_markdown) -->";
    const CTX_DOC_END_MARKER: &str = "<!-- END GENERATED: ctx catalog -->";

    /// The per-variable catalog reference in `docs/topics/state-management/context-variables.md`
    /// must be the exact `context_catalog_markdown()` output — the same renderer
    /// `md schema about --verbose` uses — so the doc can never drift from the
    /// schema-derived catalog. The generated block lives between the BEGIN/END
    /// marker comments; on mismatch this prints the expected block so a developer
    /// can paste it back between the markers to regenerate.
    #[test]
    fn context_variables_doc_matches_generated_catalog() {
        let doc = include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../docs/topics/state-management/context-variables.md"
        ));

        let generated = context_catalog_markdown();

        // Cross-check the generated catalog carries the migrated types and drops
        // the retired `_list` twins before comparing byte-for-byte with the doc.
        for (name, ty) in [
            ("ctx.now", "datetime"),
            ("ctx.today", "date"),
            ("ctx.packages", "string[]"),
            ("ctx.timestamp", "number(integer)"),
        ] {
            let entry = generated
                .lines()
                .find(|line| line.contains(&format!("**{name}**")))
                .unwrap_or_else(|| panic!("generated catalog missing {name}:\n{generated}"));
            assert!(
                entry.contains(ty),
                "generated {name} must be typed `{ty}`: {entry}"
            );
        }
        for list_twin in ["packages_list", "dirty_files_list"] {
            assert!(
                !generated.contains(list_twin),
                "generated catalog must not contain retired `_list` row {list_twin}:\n{generated}"
            );
        }

        let begin = doc.find(CTX_DOC_BEGIN_MARKER).unwrap_or_else(|| {
            panic!("context-variables.md missing BEGIN marker: {CTX_DOC_BEGIN_MARKER}")
        });
        let after_begin = doc[begin..]
            .find('\n')
            .map(|nl| begin + nl + 1)
            .expect("BEGIN marker line must be newline-terminated");
        let end = doc[after_begin..]
            .find(CTX_DOC_END_MARKER)
            .map(|offset| after_begin + offset)
            .unwrap_or_else(|| {
                panic!("context-variables.md missing END marker after BEGIN: {CTX_DOC_END_MARKER}")
            });
        let doc_block = &doc[after_begin..end];

        assert_eq!(
            doc_block.trim(),
            generated.trim(),
            "context-variables.md generated catalog is stale. Replace the content between the \
             markers with the regenerated block below.\n\n\
             ===== BEGIN REGENERATED BLOCK =====\n{}\n===== END REGENERATED BLOCK =====",
            generated.trim(),
        );
    }

    #[test]
    fn context_catalog_has_one_heading_and_flat_list_per_category() {
        let catalog = context_catalog_markdown();

        let headings: Vec<&str> = catalog.lines().filter_map(|line| line.strip_prefix("### ")).collect();
        let categories: Vec<&str> =
            context_variable_groups().iter().map(|group| group.category.name.as_str()).collect();
        assert_eq!(headings, categories);
        assert_eq!(headings.first(), Some(&"Invocation"));
        assert_eq!(headings.last(), Some(&"Agent"));
        for line in catalog.lines().filter(|line| !line.is_empty() && !line.starts_with("### ")) {
            assert!(line.starts_with("- **ctx."), "every item is a top-level member: {line:?}");
        }

        let file_changes = catalog
            .split("### File Changes\n")
            .nth(1)
            .and_then(|after| after.split("\n### ").next())
            .expect("File Changes group");
        let members: Vec<String> = file_changes
            .lines()
            .filter_map(|line| line.strip_prefix("- **ctx.")?.split_once("**").map(|(name, _)| name.replace("\\_", "_")))
            .collect();
        assert_eq!(&members[..3], ["dirty_files", "merge_conflicts", "dirty_source_code_files"]);
    }

    #[test]
    fn about_markdown_renders_the_grouped_catalog_only_when_verbose() {
        let data = AboutData::catalog();

        let verbose = about_markdown(&data, true);
        let expected = format!(
            "\n## Context Variables\n\n`ctx.*` variables available in `{{{{ }}}}` interpolation and expressions.\n\n{}\n## Expression Functions",
            context_catalog_markdown()
        );
        assert!(verbose.contains(&expected), "{verbose}");

        let quiet = about_markdown(&data, false);
        assert!(!quiet.contains("Context Variables") && !quiet.contains("ctx."), "{quiet}");
    }

    #[test]
    fn context_catalog_renders_migrated_variables_with_types() {
        let catalog = context_catalog_markdown();

        let now_line = catalog
            .lines()
            .find(|line| line.contains("**ctx.now**"))
            .expect("ctx.now entry");
        assert!(now_line.contains("datetime"), "ctx.now type: {now_line}");

        let packages_line = catalog
            .lines()
            .find(|line| line.contains("**ctx.packages**"))
            .expect("ctx.packages entry");
        assert!(packages_line.contains("string[]"), "ctx.packages type: {packages_line}");

        assert!(
            !catalog.contains("packages_list"),
            "removed twin packages_list must be absent:\n{catalog}"
        );
    }

    #[test]
    fn expression_function_signatures_render_typed_list_formatters() {
        let signatures = expression_function_signatures_markdown();
        assert!(
            signatures.contains("as_csv(list: unknown[] | null) -> string | null"),
            "missing typed as_csv signature:\n{signatures}"
        );
        assert!(
            signatures.contains("link(target: file | null, desc: string | null) -> string | null | error"),
            "missing authored link overload:\n{signatures}"
        );
        assert!(
            signatures.contains(
                "ensure_leading(var: string | number | null, prefix: string | number | null) -> string | number | null"
            ),
            "missing authored string signature:\n{signatures}"
        );
    }

    /// Categories follow the catalog's `categories:` list and functions are
    /// alphabetical within each, overloads together.
    #[test]
    fn expression_function_signatures_follow_category_list_and_alphabetical_order() {
        let signatures = expression_function_signatures_markdown();
        let headings: Vec<&str> = signatures
            .lines()
            .filter_map(|line| line.strip_prefix("**")?.strip_suffix("**"))
            .collect();
        let listed: Vec<&str> = expression_function_catalog()
            .categories
            .iter()
            .map(|category| &*category.name)
            .filter(|name| headings.contains(name))
            .collect();
        assert_eq!(headings, listed);

        for group in signatures.split("\n**").skip(1) {
            let names: Vec<&str> = group
                .lines()
                .filter_map(|line| line.strip_prefix("- `"))
                .map(|line| line.split('(').next().unwrap_or(line))
                .collect();
            let mut sorted = names.clone();
            sorted.sort_unstable();
            assert_eq!(names, sorted, "{group}");
        }
    }

    // The exact-text pins below were captured from `md --verbose schema about`
    // before the catalog descriptors became owned, so they prove the section's
    // source Markdown survived that refactor byte for byte. They pin excerpts,
    // not the whole catalog, so adding a function elsewhere does not churn them.

    #[test]
    fn expression_function_signatures_pin_category_heading_order() {
        let signatures = expression_function_signatures_markdown();
        let headings: Vec<&str> = signatures
            .lines()
            .filter_map(|line| line.strip_prefix("**")?.strip_suffix("**"))
            .collect();
        assert_eq!(
            headings,
            [
                "Type Predicates",
                "Math",
                "Collection",
                "String Predicates",
                "String Mutations",
                "Rendering",
                "Date Formatting",
                "Date Validators",
                "Date Arithmetic",
                "Logical",
                "Type Conversion",
                "Filesystem",
                "Context",
                "List Formatting",
                "Git",
                "Pull Requests",
                "CI/CD",
                "Shell",
                "Agentic CLIs",
                "Repository",
                "Blast Radius",
                "Network",
                "Composition",
            ]
        );
    }

    #[test]
    fn expression_function_signatures_pin_math_excerpt_exactly() {
        let signatures = expression_function_signatures_markdown();
        let excerpt = "\n**Math**\n\n\
             - `abs(x: number) -> number` — Returns the absolute value of a number.\n\
             - `max(a: number, b: number) -> number` — Returns the larger of two numbers.\n\
             - `min(a: number, b: number) -> number` — Returns the smaller of two numbers.\n\
             - `round(x: numberlike, [fallback: number]) -> number` — Rounds a number or numeric text to \
             the nearest whole number, halfway values away from zero. When `x` is not a number or numeric \
             text, a supplied `fallback` is rounded and returned instead; without one the call is a type \
             error.\n";
        assert!(signatures.contains(excerpt), "missing exact Math excerpt:\n{signatures}");
    }

    #[test]
    fn expression_function_signatures_pin_overloaded_link_lines_exactly() {
        let signatures = expression_function_signatures_markdown();
        let overloads = "\n\
             - `link(file: file | null) -> string | null | error` — Creates a Markdown link to a local \
             file, using its relative path as the link text and its absolute path as the destination. \
             HTTP(S) URLs are rejected because they need a description; null passes through.\n\
             - `link(target: file | null, desc: string | null) -> string | null | error` — Creates a \
             Markdown link to a local file or an HTTP(S) URL with the given description as its text; null \
             passes through.\n";
        assert!(signatures.contains(overloads), "missing exact link overloads:\n{signatures}");
    }

    #[test]
    fn schema_about_markdown_options_use_detected_terminal_mode() {
        for (terminal_mode, markdown_mode) in [
            (TerminalColorMode::Dark, MarkdownColorMode::Dark),
            (TerminalColorMode::Light, MarkdownColorMode::Light),
            (TerminalColorMode::Unknown, MarkdownColorMode::Dark),
        ] {
            let terminal = terminal_for_mode(terminal_mode);
            let output = OutputOptions::new(Width::Columns(terminal.width()), terminal.output_profile());
            let report = SchemaAboutReport::new(&terminal, &output, CodeBlockMode::default());
            let options = report.markdown_options();

            assert_eq!(options.color_mode, markdown_mode);
            assert_eq!(options.color_depth, None);
            assert_eq!(options.width, Some(renderable::output::Width::Columns(117)));
        }
    }

    #[test]
    fn schema_about_markdown_code_uses_inverted_theme_for_both_terminal_modes() {
        let dark_output = render_schema_about_markdown(TerminalColorMode::Dark);
        assert_yaml_uses_exact_theme(&dark_output, MarkdownColorMode::Light);

        let light_output = render_schema_about_markdown(TerminalColorMode::Light);
        assert_yaml_uses_exact_theme(&light_output, MarkdownColorMode::Dark);
    }
}
