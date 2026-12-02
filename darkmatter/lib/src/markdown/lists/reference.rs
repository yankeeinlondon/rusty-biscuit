//! Syntax and pure projections shared by hosts that read row references.

use simplified_schema::expression::scan::scan_plain;
use serde_json::{Map, Value};

/// The authored source of a Markdown document's repeated action.
pub enum MarkdownAction {
    /// A frontmatter prompt.
    Prompt,
    /// The body or a declared prologue or epilogue.
    Body,
}

/// Finds a non-null action marker or a body containing text.
pub fn markdown_action<'a>(property: impl Fn(&str) -> Option<&'a Value>, body: &str) -> Option<MarkdownAction> {
    let present = |key| property(key).is_some_and(|value| !value.is_null());
    if present("prompt") {
        Some(MarkdownAction::Prompt)
    } else if !body.trim().is_empty() || present("prologue") || present("epilogue") {
        Some(MarkdownAction::Body)
    } else {
        None
    }
}

/// Copies a required row field to a destination, optionally moving it.
pub fn project_field(row: &mut Map<String, Value>, from: &str, to: &str, remove: bool) -> bool {
    let Some(value) = row.get(from).cloned() else { return false };
    if remove {
        row.remove(from);
    }
    row.insert(to.to_string(), value);
    true
}

/// Split an argument list on top-level commas, honoring quotes and nesting,
/// then trim and unquote each argument.
pub fn split_operator_args(input: &str) -> Vec<String> {
    if input.trim().is_empty() {
        return Vec::new();
    }

    let mut args = Vec::new();
    let mut current = String::new();
    let mut scanner = SpanScanner::new(input);

    for (index, ch) in input.char_indices() {
        scanner.enter(index);
        if scanner.is_top_level() && ch == ',' {
            args.push(unquote(current.trim()));
            current.clear();
        } else {
            current.push(ch);
        }
        scanner.consume(index, ch);
    }
    args.push(unquote(current.trim()));
    args
}

/// Strip one matching pair of surrounding quotes.
fn unquote(input: &str) -> String {
    for quote in ['\'', '"'] {
        if input.len() >= 2 && input.starts_with(quote) && input.ends_with(quote) {
            return input[1..input.len() - 1].to_string();
        }
    }
    input.to_string()
}

/// Find the index of `needle` at top level — outside quotes, `{{ }}`
/// interpolation, and parentheses.
pub fn find_span_aware(haystack: &str, needle: &str) -> Option<usize> {
    let bytes = haystack.as_bytes();
    let needle_bytes = needle.as_bytes();
    let mut scanner = SpanScanner::new(haystack);

    for (index, ch) in haystack.char_indices() {
        scanner.enter(index);
        if scanner.is_top_level()
            && index + needle_bytes.len() <= bytes.len()
            && &bytes[index..index + needle_bytes.len()] == needle_bytes
        {
            return Some(index);
        }
        scanner.consume(index, ch);
    }
    None
}

/// Find the `)` matching the `(` at `open`, honoring quotes and nesting.
pub fn matching_paren(input: &str, open: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut scanner = SpanScanner::new(input);

    for (index, ch) in input.char_indices() {
        scanner.enter(index);
        if index < open {
            scanner.consume(index, ch);
            continue;
        }
        if !scanner.in_quotes() && !scanner.in_span() {
            if ch == '(' {
                depth += 1;
            } else if ch == ')' && depth > 0 {
                // A `(` at `open` inside an opaque interpolation is not
                // counted, so a later `)` can arrive at depth 0.
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
        }
        scanner.consume(index, ch);
    }
    None
}

/// Tracks quote, interpolation, and paren nesting while scanning left to right.
///
/// Each position is passed to `enter` before it is tested and to `consume`
/// after, so a character that opens a quote or paren is itself still seen at
/// the depth it opened from. A complete interpolation the shared expression
/// scanner finds (expression, `{{{ … }}}` literal, or literal token) is opaque
/// from its first `{`: its quotes, escapes, and parens never change this
/// scanner's state, so an escaped quote cannot expose a `::` or `->` inside
/// it. Openers it does not report (unclosed or escaped) keep the `{{`/`}}`
/// counter.
struct SpanScanner {
    in_single: bool,
    in_double: bool,
    interpolation: usize,
    parens: usize,
    prev: Option<char>,
    /// Complete interpolation ranges, ordered by start.
    spans: Vec<(usize, usize)>,
    /// End of the opaque span holding the current position, if any.
    span_end: Option<usize>,
}

impl SpanScanner {
    fn new(input: &str) -> Self {
        let scan = scan_plain(input);
        let mut spans: Vec<(usize, usize)> = scan
            .expressions
            .iter()
            .map(|span| (span.start, span.end))
            .chain(scan.literals.iter().map(|span| (span.start, span.end)))
            .chain(scan.tokens.iter().map(|span| (span.start, span.end)))
            .collect();
        spans.sort_unstable();
        Self {
            in_single: false,
            in_double: false,
            interpolation: 0,
            parens: 0,
            prev: None,
            spans,
            span_end: None,
        }
    }

    /// Opens the opaque span starting at `index`, if any. A span is only
    /// entered outside quotes, matching the `{{` counter it replaces.
    fn enter(&mut self, index: usize) {
        if self.span_end.is_none()
            && !self.in_quotes()
            && let Ok(at) = self.spans.binary_search_by_key(&index, |&(start, _)| start)
        {
            self.span_end = Some(self.spans[at].1);
        }
    }

    fn in_span(&self) -> bool {
        self.span_end.is_some()
    }

    fn consume(&mut self, index: usize, ch: char) {
        if let Some(end) = self.span_end {
            if index + ch.len_utf8() >= end {
                self.span_end = None;
                self.prev = None;
            }
            return;
        }
        match ch {
            '\'' if !self.in_double => self.in_single = !self.in_single,
            '"' if !self.in_single => self.in_double = !self.in_double,
            '{' if !self.in_quotes() && self.prev == Some('{') => self.interpolation += 1,
            '}' if !self.in_quotes() && self.prev == Some('}') && self.interpolation > 0 => {
                self.interpolation -= 1;
            }
            '(' if !self.in_quotes() => self.parens += 1,
            ')' if !self.in_quotes() && self.parens > 0 => self.parens -= 1,
            _ => {}
        }
        // `{{{{` must read as two spans, not one span plus a stray brace, so a
        // consumed brace never pairs with the next one.
        self.prev = if matches!(ch, '{' | '}') && self.prev == Some(ch) {
            None
        } else {
            Some(ch)
        };
    }

    fn in_quotes(&self) -> bool {
        self.in_single || self.in_double
    }

    fn is_top_level(&self) -> bool {
        !self.in_span() && !self.in_quotes() && self.interpolation == 0 && self.parens == 0
    }
}

