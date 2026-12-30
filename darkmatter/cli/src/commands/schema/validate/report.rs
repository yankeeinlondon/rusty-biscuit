//! The human report of `md schema validate`: one heading per file and the
//! rows under it.
//!
//! [`sections`] words the report once. [`terminal`] prints it as indented
//! rows with `file://` links; [`portable`] is the same report as a Markdown or
//! HTML list with path links. A row names a file and never a line or column:
//! the excerpt under it shows where to look. The data records keep the
//! positions.

use std::path::Path;

use biscuit_terminal::components::prose::{InlineProse, LineBreaks, Prose};
use biscuit_terminal::components::renderable::TerminalRenderable;
use biscuit_terminal::errors::BlockError;
use biscuit_terminal::terminal::Terminal;
use biscuit_terminal::utils::escape_codes::strip_escape_codes;
use darkmatter::findings::{Diagnostic, SourceExcerpt, portable_file_destination, terminal_file_uri};
use darkmatter::markdown::schemas::{CALLABLE_CATALOG_CODE, LifecycleCallRefusal};
use renderable::tree::{Document, RenderNode, TreeRenderable as _};
use renderable::{OutputOptions, TerminalProfile, Width};
use simplified_schema::{SchemaAdvisory, ValidationEvidence};

use super::{FileOutcome, FileResult, ListFinding, PromptWarning, SchemaProblem, escape_prose, registered_code, unopened_argument};

/// The cells a row's text, a log entry, or an error's own rows sit in from
/// their file's heading.
const ROW_INDENT: usize = 4;
/// The cells an excerpt sits in, under the text of its row.
const EXCERPT_INDENT: usize = 6;
/// The cells a row's notes sit in.
const NOTE_INDENT: usize = 8;

/// Words the report writes and the files it names.
type Line = Vec<Piece>;

enum Piece {
    /// Prose markup.
    Markup(String),
    /// A link to `path`, an absolute path, shown as `label`.
    File { label: String, path: std::path::PathBuf },
}

/// One finding: its own line, then its notes and excerpts in order.
struct Row {
    line: Line,
    under: Vec<Under>,
}

enum Under {
    Note(Line),
    Excerpt(SourceExcerpt),
}

/// What a file's heading introduces.
enum Body<'a> {
    Rows(Vec<Row>),
    Block(&'a dyn BlockError),
    /// Classified records, which a terminal draws as log entries.
    Records(&'a [Diagnostic]),
}

struct Section<'a> {
    heading: Line,
    body: Body<'a>,
}

/// The report for a terminal, or for plain text under a plain profile, with
/// paths in log entries shown relative to `launch_dir`.
pub(super) fn terminal(results: &[FileResult], quiet: bool, verbose: u8, options: &OutputOptions, launch_dir: &Path) -> String {
    let terminal = Terminal::from_output_options(options);
    let mut out = String::new();
    for section in sections(results, quiet) {
        let heading = Prose::new(format!("- {}", terminal_markup(&section.heading)));
        push_line(&mut out, &heading.with_verbosity(verbose).render(&terminal));
        match section.body {
            Body::Rows(rows) => rows.iter().for_each(|row| push_row(&mut out, row, &terminal)),
            Body::Block(error) => push_line(&mut out, &error.status_block(&terminal).render(&terminal)),
            Body::Records(records) => {
                let entries = crate::output::document_entries_text(&with_grants(records), Some(launch_dir), &narrowed(&terminal, ROW_INDENT));
                out.push('\n');
                push_indented(&mut out, &entries, ROW_INDENT);
            }
        }
    }
    // An error block paints regardless of its terminal.
    if options.terminal_profile.degrades_to_plain() { strip_escape_codes(out) } else { out }
}

/// The report as one Markdown or HTML list.
pub(super) fn portable(results: &[FileResult], quiet: bool) -> Document {
    let files = sections(results, quiet)
        .into_iter()
        .map(|section| {
            let mut children = vec![RenderNode::paragraph(portable_nodes(&section.heading))];
            match section.body {
                Body::Rows(rows) if rows.is_empty() => {}
                Body::Rows(rows) => children.push(portable_list(rows)),
                Body::Block(error) => {
                    let plain = Terminal::from_output_options(&OutputOptions::new(Width::Unlimited, TerminalProfile::plain()));
                    // The block's own root cannot sit in a list item.
                    children.extend(error.status_block(&plain).render_tree().children().iter().cloned());
                }
                Body::Records(records) => children.push(portable_list(records.iter().map(record_row).collect())),
            }
            RenderNode::list_item(None, children)
        })
        .collect::<Vec<_>>();
    let children = if files.is_empty() { Vec::new() } else { vec![RenderNode::list(false, None, files)] };
    Document::new(RenderNode::root(children))
}

/// The report's sections in the order the files were given; a valid file has
/// none when `quiet`.
fn sections(results: &[FileResult], quiet: bool) -> Vec<Section<'_>> {
    results.iter().filter_map(|result| section(result, quiet)).collect()
}

fn section(result: &FileResult, quiet: bool) -> Option<Section<'_>> {
    let failed = |what: &str| heading(result, "<red>✗</red>", what);
    Some(match &result.outcome {
        FileOutcome::Validated { report_valid: true, advisories, prompt_warnings, layers, .. } => {
            if quiet {
                return None;
            }
            let rows = prompt_warnings.iter().map(prompt_warning_row).chain(advisories.iter().map(advisory_row)).collect();
            Section { heading: heading(result, "<green>✔</green>", &layers.success_tail()), body: Body::Rows(rows) }
        }
        FileOutcome::Validated { problems, advisories, list_findings, call_refusals, prompt_warnings, .. } => {
            let rows = problems
                .iter()
                .map(problem_row)
                .chain(list_findings.iter().map(list_finding_row))
                .chain(call_refusals.iter().map(|refused| call_refusal_row(&refused.refusal)))
                .chain(prompt_warnings.iter().map(prompt_warning_row))
                .chain(advisories.iter().map(advisory_row))
                .collect();
            Section { heading: failed("failed schema validation:"), body: Body::Rows(rows) }
        }
        FileOutcome::Unopened(err) => {
            let body = match unopened_argument(err) {
                Some(argument) => Body::Block(argument),
                None => Body::Rows(vec![Row::new(escape_prose(&format!("{err:#}")))]),
            };
            Section { heading: failed("could not be opened:"), body }
        }
        FileOutcome::ParseError { message, excerpt } => Section {
            heading: failed("has unparseable frontmatter:"),
            body: Body::Rows(vec![Row::new(escape_prose(&without_positions(message))).excerpt(excerpt)]),
        },
        FileOutcome::YamlLoadError { message, excerpt, first_key, .. } => {
            // The repeated key's earlier spelling is a row of its own.
            let message = match (first_key, message.split_once("; the key is first written at ")) {
                (Some(_), Some((message, _))) => message,
                _ => message,
            };
            let mut row = Row::new(escape_prose(&without_positions(message))).excerpt(excerpt);
            if first_key.is_some() {
                row = row.note("<dim>related:</dim> the key is first written here").excerpt(first_key);
            }
            Section { heading: failed("is not a valid YAML document:"), body: Body::Rows(vec![row]) }
        }
        FileOutcome::Slots { diagnostics, .. } => {
            Section { heading: failed("could not be checked: its schema's slots did not resolve:"), body: Body::Records(diagnostics) }
        }
        FileOutcome::SchemaError(err) => Section { heading: failed("has a schema definition error:"), body: Body::Block(err.as_ref()) },
        FileOutcome::CallableCatalog { at, related, .. } => {
            let row = Row::new(format!("<red>error</red> <dim>[{CALLABLE_CATALOG_CODE}]</dim> {}", escape_prose(&at.message))).excerpt(&at.excerpt);
            let row = related.iter().fold(row, |row, mark| row.related(&mark.message, mark.file.as_deref(), &mark.excerpt));
            Section { heading: failed("is not a valid callable catalog:"), body: Body::Rows(vec![row]) }
        }
    })
}

/// `✗ the document {file} {what}`. The file is shown as the user spelled it
/// and links to the file it opened, or to its own absolute spelling when it
/// opened none.
fn heading(result: &FileResult, mark: &str, what: &str) -> Line {
    let target = result.document.as_deref().unwrap_or(&result.file);
    vec![
        Piece::Markup(format!("{mark} _<dim>the document</dim>_ ")),
        Piece::File {
            label: result.file.display().to_string(),
            path: std::path::absolute(target).unwrap_or_else(|_| target.to_path_buf()),
        },
        Piece::Markup(format!(" _<dim>{what}</dim>_")),
    ]
}

impl Row {
    fn new(markup: String) -> Self {
        Self { line: vec![Piece::Markup(markup)], under: Vec::new() }
    }

    fn note(mut self, markup: impl Into<String>) -> Self {
        self.under.push(Under::Note(vec![Piece::Markup(markup.into())]));
        self
    }

    fn excerpt(mut self, excerpt: &Option<SourceExcerpt>) -> Self {
        self.under.extend(excerpt.clone().map(Under::Excerpt));
        self
    }

    /// A related place: `message`, and `file` when it is not the validated
    /// document.
    fn related(mut self, message: &str, file: Option<&Path>, excerpt: &Option<SourceExcerpt>) -> Self {
        let mut line = vec![Piece::Markup(format!("<dim>related:</dim> {}", escape_prose(message)))];
        line.extend(file.into_iter().flat_map(in_file));
        self.under.push(Under::Note(line));
        self.excerpt(excerpt)
    }
}

/// ` (in {file})`.
fn in_file(file: &Path) -> Line {
    vec![Piece::Markup(" <dim>(in</dim> ".into()), file_piece(file), Piece::Markup("<dim>)</dim>".into())]
}

/// `file` as a link when it is a path on this host, else its name alone (an
/// embedded definition's virtual path).
fn file_piece(file: &Path) -> Piece {
    let label = file.display().to_string();
    if file.is_absolute() { Piece::File { label, path: file.to_path_buf() } } else { Piece::Markup(Prose::escape_text(&label)) }
}

/// One schema problem: the property (or root-union arm) it is about, its
/// message, and what the schema proves about it.
fn problem_row(problem: &SchemaProblem) -> Row {
    let SchemaProblem { problem, excerpt, sites } = problem;
    let mut prefix: Vec<String> = problem.arm_index.map(|arm| format!("arm[{arm}]:")).into_iter().collect();
    let named = |name: &str| format!("<inverse>{}</inverse>", escape_prose(name));
    if !problem.path.is_empty() {
        prefix.push(named(strip_pointer_prefix(&problem.path)));
    } else if let Some(property) = problem.property.as_deref() {
        prefix.push(named(property));
    } else if problem.arm_index.is_none() {
        prefix.push(named("root"));
    }
    let message = trim_redundant_property_prefix(&problem.message, problem.property.as_deref());
    let mut row = Row::new(format!("{} {}", prefix.join(" "), escape_prose(message)));

    if let Some(description) = problem.description.as_deref() {
        row = row.note(format!("<dim>{}</dim>", escape_prose(description)));
    }
    // What to do instead, when the schema proves it: a removed key's
    // replacement, or the declared key an unknown key resembles.
    if let Some(hint) = problem.hint.as_deref() {
        row = row.note(format!("<dim>hint:</dim> {}", escape_prose(hint)));
    }
    if let Some(reference) = problem.file_reference.as_ref() {
        let failure = darkmatter::markdown::errors::resolution_failure_name(reference.resolution_failure());
        row = row.note(format!("<dim>failure:</dim> {failure}"));
    }
    // A value a schema default supplied is repaired in the schema, not in
    // the frontmatter that never held it.
    if let Some(applied) = problem.default.as_ref() {
        row = row.note(format!("<dim>hint:</dim> {}", escape_prose(&darkmatter::markdown::errors::schema_default_repair(applied))));
    }
    row = row.excerpt(excerpt);
    // A namespace category rule names where the author fixes it, which may
    // be an imported library, and the entry or list it was checked against.
    if let Some(ValidationEvidence::NamespaceCategory(error)) = &problem.evidence {
        let mut sites = sites.iter();
        let mut next = || sites.next().cloned().flatten();
        let at = vec![Piece::Markup("<dim>at:</dim> ".into()), file_piece(&error.site.file)];
        row.under.push(Under::Note(at));
        row = row.excerpt(&next());
        for site in &error.related {
            row = row.related(&site.related_note(), Some(&site.file), &next());
        }
    }
    row
}

fn list_finding_row(finding: &ListFinding) -> Row {
    let property = strip_pointer_prefix(finding.error.property());
    let property = if property.is_empty() { "root" } else { property };
    Row::new(format!(
        "<inverse>{}</inverse> <dim>[{}]</dim> {}",
        escape_prose(property),
        finding.error.code(),
        escape_prose(finding.error.message()),
    ))
    .excerpt(&finding.excerpt)
}

/// A refused lifecycle call, with its offending operand's source.
fn call_refusal_row(refusal: &LifecycleCallRefusal) -> Row {
    let record = refusal.diagnostic();
    Row::new(format!(
        "<inverse>{}</inverse> <dim>[{}]</dim> {}",
        escape_prose(strip_pointer_prefix(&refusal.pointer().as_pointer_string())),
        escape_prose(&registered_code(record)),
        escape_prose(&record.message),
    ))
    .excerpt(&SourceExcerpt::of_diagnostic(record))
}

fn prompt_warning_row(PromptWarning { record, excerpt }: &PromptWarning) -> Row {
    Row::new(format!("<yellow>warning</yellow> <dim>[{}]</dim> {}", escape_prose(&registered_code(record)), escape_prose(&record.message)))
        .excerpt(excerpt)
}

fn advisory_row(advisory: &SchemaAdvisory) -> Row {
    Row::new(format!("<yellow>warning</yellow> <dim>[{}/{}]</dim> {}", advisory.source(), advisory.code(), escape_prose(&advisory.message())))
}

/// One slot's record: its message, code, and file, then the grants any one of
/// which would allow its read.
fn record_row(record: &Diagnostic) -> Row {
    let mut row = Row::new(format!("<red>error</red> <dim>[{}]</dim> {}", escape_prose(&record.code), escape_prose(&record.message)));
    if let Some(file) = record.source.as_ref().and_then(|source| source.file.as_deref()) {
        row.line.extend(in_file(file));
    }
    for grant in record.grants_needed.iter().flatten() {
        row = row.note(format!("<dim>allowed by:</dim> {} {} <dim>({})</dim>", grant.kind, escape_prose(&grant.target), grant.scope));
    }
    row.excerpt(&SourceExcerpt::of_diagnostic(record))
}

/// `records` with each grant that would allow a read as a note of its entry.
fn with_grants(records: &[Diagnostic]) -> Vec<Diagnostic> {
    records
        .iter()
        .map(|record| {
            record.grants_needed.iter().flatten().fold(record.clone(), |record, grant| {
                record.with_display_note(format!("allowed by: {} {} ({})", grant.kind, grant.target, grant.scope))
            })
        })
        .collect()
}

fn push_row(out: &mut String, row: &Row, terminal: &Terminal) {
    push_prose(out, &format!("{}- ", " ".repeat(ROW_INDENT)), EXCERPT_INDENT, &row.line, terminal);
    for under in &row.under {
        match under {
            Under::Note(line) => push_prose(out, &" ".repeat(NOTE_INDENT), NOTE_INDENT, line, terminal),
            Under::Excerpt(excerpt) => push_indented(out, &excerpt.render(&narrowed(terminal, EXCERPT_INDENT)), EXCERPT_INDENT),
        }
    }
}

/// `line` after `lead`, a line break inside it continuing `indent` cells in.
fn push_prose(out: &mut String, lead: &str, indent: usize, line: &Line, terminal: &Terminal) {
    let markup = terminal_markup(line).replace('\n', &format!("\n{}", " ".repeat(indent)));
    push_line(out, &Prose::new(format!("{lead}{markup}")).with_line_breaks(LineBreaks::Hard).render(terminal));
}

fn push_line(out: &mut String, line: &str) {
    out.push_str(line);
    out.push('\n');
}

fn push_indented(out: &mut String, text: &str, indent: usize) {
    for line in text.lines() {
        if line.is_empty() {
            out.push('\n');
        } else {
            push_line(out, &format!("{}{line}", " ".repeat(indent)));
        }
    }
}

/// `terminal` with room for `indent` cells before each row.
fn narrowed(terminal: &Terminal, indent: usize) -> Terminal {
    let mut narrowed = terminal.clone();
    if let Some(columns) = terminal.columns() {
        narrowed.set_output_width(Width::Columns(columns.saturating_sub(indent as u32).max(20)));
    }
    narrowed
}

/// `line` as Prose markup whose links are bare `file://` URIs. Without OSC 8
/// support a link shows its label alone, and `label <file://…>` at `-v`.
fn terminal_markup(line: &Line) -> String {
    line.iter()
        .map(|piece| match piece {
            Piece::Markup(markup) => markup.clone(),
            Piece::File { label, path } => {
                // A URI may hold parentheses, which would end the link.
                let uri = terminal_file_uri(path).replace('(', "%28").replace(')', "%29");
                format!("<blue>[{}]({uri})</blue>", Prose::escape_text(label))
            }
        })
        .collect()
}

/// `line` as phrasing nodes whose links are absolute paths.
fn portable_nodes(line: &Line) -> Vec<RenderNode> {
    let mut nodes = Vec::new();
    for piece in line {
        match piece {
            Piece::Markup(markup) => {
                // A parsed run loses the spaces at its ends, which here
                // separate it from the link beside it.
                let text = markup.trim();
                if markup.starts_with(' ') {
                    nodes.push(RenderNode::text(" "));
                }
                nodes.extend(InlineProse::new(text).with_line_breaks(LineBreaks::Hard).to_render_nodes());
                if markup.ends_with(' ') && !text.is_empty() {
                    nodes.push(RenderNode::text(" "));
                }
            }
            Piece::File { label, path } => {
                nodes.push(RenderNode::link(portable_file_destination(path), None, vec![RenderNode::text(label.as_str())]));
            }
        }
    }
    nodes
}

/// `rows` as list items: a row and the notes that follow it on lines of one
/// paragraph, and each excerpt as a code block after them.
fn portable_list(rows: Vec<Row>) -> RenderNode {
    let items = rows
        .into_iter()
        .map(|row| {
            let mut children = Vec::new();
            let mut lines = portable_nodes(&row.line);
            for under in row.under {
                match under {
                    Under::Note(line) => {
                        if !lines.is_empty() {
                            lines.push(RenderNode::hard_break());
                        }
                        lines.extend(portable_nodes(&line));
                    }
                    Under::Excerpt(excerpt) => {
                        if !lines.is_empty() {
                            children.push(RenderNode::paragraph(std::mem::take(&mut lines)));
                        }
                        children.extend(excerpt.portable_nodes());
                    }
                }
            }
            if !lines.is_empty() {
                children.push(RenderNode::paragraph(lines));
            }
            RenderNode::list_item(None, children)
        })
        .collect();
    RenderNode::list(false, None, items)
}

/// A YAML parser's `message` without the ` at line L column C` it writes
/// after a clause: the excerpt shows the place. Quoted text is the author's
/// and is kept as written.
fn without_positions(message: &str) -> String {
    let mut kept = String::with_capacity(message.len());
    for (index, part) in message.split('"').enumerate() {
        if index > 0 {
            kept.push('"');
        }
        let mut rest = part;
        while index % 2 == 0
            && let Some(at) = rest.find(" at line ")
        {
            kept.push_str(&rest[..at]);
            let after = &rest[at + " at line ".len()..];
            rest = position_end(after).map_or_else(
                || {
                    kept.push_str(" at line ");
                    after
                },
                |end| &after[end..],
            );
        }
        kept.push_str(rest);
    }
    kept
}

/// Where `L`, `L column C`, or `L, column C` at the start of `text` ends.
fn position_end(text: &str) -> Option<usize> {
    let number = |text: &str| Some(text.bytes().take_while(u8::is_ascii_digit).count()).filter(|digits| *digits > 0);
    let line = number(text)?;
    let column = [" column ", ", column "].into_iter().find_map(|word| {
        let rest = text[line..].strip_prefix(word)?;
        Some(line + word.len() + number(rest)?)
    });
    Some(column.unwrap_or(line))
}

/// The property name already leads the row, so a message that starts with it
/// (`"name" is a required property`) drops it.
fn trim_redundant_property_prefix<'a>(message: &'a str, property: Option<&str>) -> &'a str {
    let Some(name) = property else {
        return message;
    };
    message.strip_prefix(&format!("\"{name}\" ")).unwrap_or(message)
}

/// `pointer` as an author reads a property: `tags/2` for `/tags/2`.
fn strip_pointer_prefix(pointer: &str) -> &str {
    pointer.strip_prefix('/').unwrap_or(pointer)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parser_message_loses_every_position_and_keeps_quoted_text() {
        for (written, shown) in [
            ("did not find `]` at line 2 column 1, while parsing a sequence at line 1 column 4", "did not find `]`, while parsing a sequence"),
            ("not valid YAML at line 12, column 3", "not valid YAML"),
            ("stopped at line 7", "stopped"),
            ("duplicate entry with key \"x at line 1 column 2\" at line 3 column 4", "duplicate entry with key \"x at line 1 column 2\""),
            ("looked at line endings", "looked at line endings"),
        ] {
            assert_eq!(without_positions(written), shown);
        }
    }

    /// A duplicate key's report: an excerpt under its row and a related one.
    fn duplicate(file: &Path) -> FileResult {
        let text: std::sync::Arc<str> = "a: é\nb: 2\na: 3\n".into();
        FileResult {
            file: file.to_path_buf(),
            document: Some(file.to_path_buf()),
            outcome: FileOutcome::YamlLoadError {
                message: "duplicate key".to_string(),
                location: Some((3, 1)),
                excerpt: super::super::line_excerpt(file, &text, 11..12),
                first_key: super::super::line_excerpt(file, &text, 0..1),
            },
            findings: Vec::new(),
        }
    }

    fn options(profile: TerminalProfile) -> OutputOptions {
        OutputOptions::new(Width::Columns(80), profile)
    }

    #[test]
    fn a_styled_report_links_the_bare_file_and_highlights_its_excerpts() {
        // A space and a `#` in the name must be escaped, not read as a fragment.
        let file = std::env::temp_dir().join("a #1.yaml");
        let mut colored = Terminal::new_optimistic(80);
        colored.osc_link_support = true;
        let styled = terminal(&[duplicate(&file)], false, 0, &options(colored.output_profile()), &std::env::temp_dir());
        let uri = terminal_file_uri(&file);
        assert!(uri.ends_with("/a%20%231.yaml") && !uri.contains(['#', '?']), "{uri}");
        assert!(styled.contains(&format!("\x1b]8;;{uri}")), "{styled:?}");
        let shown = strip_escape_codes(styled.clone());
        assert_eq!(shown.matches('▶').count(), 2, "{shown}");
        assert!(!shown.contains('^'), "a highlighted excerpt has no caret row: {shown}");
        let marked = styled.lines().find(|line| strip_escape_codes(*line).contains("a: 3")).expect("the marked row");
        assert!(marked.contains("48;"), "the marked row is painted: {marked:?}");
    }

    #[test]
    fn a_plain_report_is_escape_free_with_a_caret_under_each_excerpt() {
        let file = std::env::temp_dir().join("dup.yaml");
        let shown = terminal(&[duplicate(&file)], false, 0, &options(TerminalProfile::plain()), &std::env::temp_dir());
        assert!(!shown.contains('\x1b'), "{shown:?}");
        assert!(shown.contains("      ▶ a: 3\n        ^\n") && shown.contains("      ▶ a: é\n        ^\n"), "{shown}");
    }
}
