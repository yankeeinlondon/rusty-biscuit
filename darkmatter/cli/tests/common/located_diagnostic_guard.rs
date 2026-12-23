//! Shared engine for every package's `located_diagnostic_guard.rs`: a source
//! guard over the places that give a diagnostic an authored line.
//!
//! **The requirement.** A producer that holds the source text retains the
//! site: the record it publishes shows the authored line, not only its
//! number. Each package's entry table is the whole statement of that
//! requirement for the package. Every construction below is listed either as
//! one that retains its captured site or as a named exception with the reason
//! no site is retained. An exception is accepted behavior, not a defect.
//!
//! **What counts as a construction** ([`Form`]), in production source:
//!
//! - `DiagnosticSource::at`, called or passed as a function;
//! - a `DiagnosticSource { .. }` struct expression that writes a `line`
//!   field other than the literal `None`, a `..base` update included;
//! - an assignment `source.line = ..` (the receiver's last name is `source`)
//!   of anything but the literal `None`;
//! - an `EventLocation { .. }` or `WarningLocation { .. }` struct expression,
//!   under the same `line` rule.
//!
//! A return type (`-> DiagnosticSource {`), a `struct`/`impl`/`trait` header,
//! and a pattern (`let DiagnosticSource { .. } = ..`, a match arm, a
//! parameter) are not constructions. The source is read under `source_scan`'s
//! production-scope rule: comments, literals, and `#[cfg(test)]` code are
//! blanked and test-only module files are skipped.
//!
//! **Entries** ([`Entry`]), keyed by path relative to the scanned `src/` and
//! by enclosing item (`Type::method`, `function`, `outer::inner`; a closure
//! belongs to its enclosing `fn`; `(module)` outside every item):
//!
//! - `Captures`: `count` constructions whose site is retained in the same
//!   item, which must hold one of [`CAPTURE_SPELLINGS`];
//! - `CapturedBy`: `count` constructions whose site another named item
//!   attaches; that item must exist and hold a capture spelling, unless it
//!   is in another crate ([`By::External`]), which is named and not checked;
//! - `NoSite`: `count` constructions that retain no site, with one reason;
//! - `LinkOnly`: an item that builds only a file-only position and is listed
//!   by decision; it must exist and still hold `anchor`.
//!
//! Several entries may name one item (a function with a capturing arm and a
//! non-capturing one); their counts must add up to the constructions found
//! there. Line numbers appear only in failures, so moving code keeps its
//! entries.
//!
//! **What fails**, each with `path:line`: a construction in an item with no
//! entry; counts that do not add up; a stale entry (its item or path has no
//! construction, or a `LinkOnly` anchor is gone); a duplicate entry; an empty
//! reason or zero count; a capturing entry whose item holds no capture
//! spelling; a scan that read no file.
//!
//! **Limits.** This is a source guard, not proof about compiled code.
//!
//! - A capture spelling in an item does not prove that each arm of the item
//!   captures. That is why counts are explicit: a new construction in a
//!   listed item changes the count and must be classified by a person.
//! - A position carried in another type (Claudine's `SequenceSite`, a
//!   `ValidationProblem`'s `line`) is not a construction; it is judged where
//!   it funnels into one of the listed forms.
//! - `Self { .. }` inside `impl DiagnosticSource`, a type alias, a renamed
//!   import, and code a macro expands are not followed.
//! - A struct expression with no `line` field (`{ inserted: true, ..base }`)
//!   keeps whatever position `base` had and is not counted.
//!
//! A package other than `darkmatter-cli` that includes this file declares it
//! and `source_scan.rs` in `[package.metadata.ci.tests] source-inputs` and
//! spells both with `include_str!` inside its guard test, because CI's
//! test-input index does not count a `#[path]` include as a reference.

// Each including test binary uses a different subset.
#![allow(dead_code)]

// A binary's other source-scan gate may load `source_scan.rs` too; the copies
// are stateless, so loading it twice is harmless.
#[allow(clippy::duplicate_mod)]
#[path = "source_scan.rs"]
mod source_scan;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use source_scan::{ident_offsets, is_ident, line_at, matching_brace, production_sources};

/// Every spelling the engine accepts as "this item retains a captured site".
///
/// Matched as plain text in the item's sanitized body. `excerpt:` is a struct
/// field and does not match when its value is the literal `None`. Add a
/// spelling only when it attaches or returns source text for a record.
pub const CAPTURE_SPELLINGS: &[&str] = &[
    "with_excerpt(",
    "with_captured",
    "::anchored(",
    "anchored_line(",
    ".retaining(",
    "with_site(",
    "CapturedSite::",
    // The item is handed the captured site itself.
    "&CapturedSite",
    "authored_excerpt(",
    "line_excerpt(",
    "yaml_error_excerpt(",
    "reference_excerpt(",
    ".excerpt(",
    "authored_property_site(",
    "missing_property_site(",
    "captured_of(",
    "excerpt_at(",
    "with_authored_text(",
    "at_authored(",
    "with_evidence(",
    "display.excerpt =",
    ".captured =",
    "excerpt:",
    "self.proved(",
    "locate_read_path(",
    "CapturedSources {",
    "FrontmatterExcerpt::capture",
    "held_line(",
];

/// The item name of a construction outside every `fn`, `impl`, `mod`, and
/// `trait`.
pub const MODULE_ITEM: &str = "(module)";

/// How a located position is built.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    /// `DiagnosticSource::at`.
    At,
    /// A `DiagnosticSource { .. }` struct expression writing `line`.
    SourceLiteral,
    /// `source.line = ..`.
    LineAssignment,
    /// An `EventLocation { .. }` struct expression.
    EventLocation,
    /// A `WarningLocation { .. }` struct expression.
    WarningLocation,
}

impl fmt::Display for Form {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::At => "`DiagnosticSource::at`",
            Self::SourceLiteral => "`DiagnosticSource { line, .. }`",
            Self::LineAssignment => "`source.line = ..`",
            Self::EventLocation => "`EventLocation { .. }`",
            Self::WarningLocation => "`WarningLocation { .. }`",
        })
    }
}

/// One construction of a located position in production source.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    /// `/`-separated, relative to the scanned `src/`.
    pub path: String,
    pub item: String,
    pub form: Form,
    pub line: usize,
}

/// The item that attaches the captured site for a [`Entry::CapturedBy`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    /// An item of the scanned crate; checked to exist and to capture.
    Local { path: &'static str, item: &'static str },
    /// An item of another crate, which this scan cannot read; named only.
    External { krate: &'static str, item: &'static str },
}

/// How the constructions of one item are accounted for. See the module docs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    Captures { path: &'static str, item: &'static str, count: usize, how: &'static str },
    CapturedBy { path: &'static str, item: &'static str, count: usize, by: By, how: &'static str },
    NoSite { path: &'static str, item: &'static str, count: usize, reason: &'static str },
    LinkOnly { path: &'static str, item: &'static str, anchor: &'static str, reason: &'static str },
}

impl Entry {
    pub const fn path(&self) -> &'static str {
        match self {
            Self::Captures { path, .. } | Self::CapturedBy { path, .. } | Self::NoSite { path, .. } | Self::LinkOnly { path, .. } => path,
        }
    }

    pub const fn item(&self) -> &'static str {
        match self {
            Self::Captures { item, .. } | Self::CapturedBy { item, .. } | Self::NoSite { item, .. } | Self::LinkOnly { item, .. } => item,
        }
    }

    /// Constructions the entry accounts for; a `LinkOnly` accounts for none.
    pub const fn count(&self) -> Option<usize> {
        match self {
            Self::Captures { count, .. } | Self::CapturedBy { count, .. } | Self::NoSite { count, .. } => Some(*count),
            Self::LinkOnly { .. } => None,
        }
    }

    const fn text(&self) -> &'static str {
        match self {
            Self::Captures { how, .. } | Self::CapturedBy { how, .. } => how,
            Self::NoSite { reason, .. } | Self::LinkOnly { reason, .. } => reason,
        }
    }

    const fn kind(&self) -> &'static str {
        match self {
            Self::Captures { .. } => "Captures",
            Self::CapturedBy { .. } => "CapturedBy",
            Self::NoSite { .. } => "NoSite",
            Self::LinkOnly { .. } => "LinkOnly",
        }
    }

    fn label(&self) -> String {
        format!("{} entry for {} ({})", self.kind(), self.item(), self.path())
    }
}

/// Fails with every problem the guard finds in the production source under
/// `src_dir`.
pub fn assert_accounted(src_dir: &Path, entries: &[Entry]) {
    let problems = problems(&sources(src_dir), entries);
    assert!(
        problems.is_empty(),
        "located diagnostic guard ({}); paths below are relative to that directory:\n  {}",
        src_dir.display(),
        problems.join("\n  ")
    );
}

/// Sanitized production source per `/`-separated path relative to `src_dir`.
pub fn sources(src_dir: &Path) -> BTreeMap<String, String> {
    production_sources(src_dir)
}

/// Every construction in already-sanitized production sources, in path then
/// source order.
pub fn scan(sources: &BTreeMap<String, String>) -> Vec<Site> {
    let mut sites = Vec::new();
    for (path, text) in sources {
        let bytes = text.as_bytes();
        let items = item_spans(bytes);
        let mut found: Vec<(usize, Form)> = Vec::new();
        for (name, form) in
            [("DiagnosticSource", Form::SourceLiteral), ("EventLocation", Form::EventLocation), ("WarningLocation", Form::WarningLocation)]
        {
            for offset in ident_offsets(text, name) {
                let after = offset + name.len();
                if form == Form::SourceLiteral && names_at(bytes, after) {
                    found.push((offset, Form::At));
                } else if struct_expression_writes_line(bytes, offset, after) {
                    found.push((offset, form));
                }
            }
        }
        found.extend(ident_offsets(text, "line").into_iter().filter(|&offset| assigns_source_line(bytes, offset)).map(|offset| (offset, Form::LineAssignment)));
        found.sort_unstable();
        sites.extend(found.into_iter().map(|(offset, form)| Site {
            path: path.clone(),
            item: enclosing_item(&items, offset),
            form,
            line: line_at(text, offset),
        }));
    }
    sites
}

/// Every problem in `entries` as an account of the constructions in
/// already-sanitized production `sources`.
pub fn problems(sources: &BTreeMap<String, String>, entries: &[Entry]) -> Vec<String> {
    let mut problems = Vec::new();
    if sources.is_empty() {
        problems.push("scanned no production source; an empty scan cannot pass".to_string());
    }
    let items: BTreeMap<&str, Vec<ItemSpan>> = sources.iter().map(|(path, text)| (path.as_str(), item_spans(text.as_bytes()))).collect();
    // The sanitized text of every span named `item` in `path`, or `None`
    // when the path was not scanned or holds no such item.
    let body = |path: &str, item: &str| -> Option<String> {
        let text = sources.get(path)?;
        if item == MODULE_ITEM {
            return Some(text.clone());
        }
        let spans = &items[path];
        let bodies: Vec<&str> =
            spans.iter().filter(|span| enclosing_item(spans, span.start) == item).map(|span| &text[span.start..=span.end]).collect();
        (!bodies.is_empty()).then(|| bodies.join("\n"))
    };

    let mut seen = BTreeSet::new();
    let mut counted: BTreeMap<(&str, &str), Vec<&Entry>> = BTreeMap::new();
    for entry in entries {
        let label = entry.label();
        if entry.text().trim().is_empty() {
            problems.push(format!("{label} has no reason; say in one sentence why it is accounted for this way"));
        }
        if entry.count() == Some(0) {
            problems.push(format!("{label} has a zero count; remove it or count its constructions"));
        }
        if !seen.insert((entry.kind(), entry.path(), entry.item(), entry.text())) {
            problems.push(format!("duplicate {label}"));
            continue;
        }
        match entry {
            Entry::LinkOnly { path, item, anchor, .. } => match body(path, item) {
                None => problems.push(format!("stale {label}: {path} holds no item `{item}`")),
                Some(_) if anchor.trim().is_empty() => problems.push(format!("{label} has no anchor; name a code token of the item")),
                Some(text) if !text.contains(anchor) => {
                    problems.push(format!("stale {label}: `{item}` no longer contains its anchor `{anchor}`"));
                }
                Some(_) => {}
            },
            Entry::Captures { path, item, .. } => {
                counted.entry((path, item)).or_default().push(entry);
                if body(path, item).is_some_and(|text| !captures(&text)) {
                    problems.push(format!(
                        "{label}: `{item}` holds no capture spelling (see CAPTURE_SPELLINGS); name the item that attaches \
                         the site with CapturedBy, or list the construction as NoSite with one reason"
                    ));
                }
            }
            Entry::CapturedBy { path, item, by, .. } => {
                counted.entry((path, item)).or_default().push(entry);
                match by {
                    By::External { krate, item: by_item } => {
                        if krate.trim().is_empty() || by_item.trim().is_empty() {
                            problems.push(format!("{label} names an external capturer without its crate and item"));
                        }
                    }
                    By::Local { path: by_path, item: by_item } => match body(by_path, by_item) {
                        None => problems.push(format!("{label} names a capturer that does not exist: `{by_item}` in {by_path}")),
                        Some(text) if !captures(&text) => problems.push(format!(
                            "{label}: its capturer `{by_item}` ({by_path}) holds no capture spelling (see CAPTURE_SPELLINGS)"
                        )),
                        Some(_) => {}
                    },
                }
            }
            Entry::NoSite { path, item, .. } => counted.entry((path, item)).or_default().push(entry),
        }
    }

    let sites = scan(sources);
    let mut found: BTreeMap<(&str, &str), Vec<&Site>> = BTreeMap::new();
    for site in &sites {
        found.entry((site.path.as_str(), site.item.as_str())).or_default().push(site);
    }
    for (&(path, item), sites) in &found {
        let locations =
            sites.iter().map(|site| format!("{path}:{} {}", site.line, site.form)).collect::<Vec<_>>().join(", ");
        match counted.get(&(path, item)) {
            None => problems.push(format!(
                "unaccounted located diagnostic in `{item}`: {locations}. Either retain the captured site there and add \
                 Entry::Captures {{ path: \"{path}\", item: \"{item}\", count: {}, how: \"..\" }} (or CapturedBy naming the \
                 item that attaches it), or add Entry::NoSite {{ path: \"{path}\", item: \"{item}\", count: {}, reason: \"..\" }} \
                 with the one reason no site is retained",
                sites.len(),
                sites.len()
            )),
            Some(entries) => {
                let listed: usize = entries.iter().filter_map(|entry| entry.count()).sum();
                if listed != sites.len() {
                    let breakdown = entries
                        .iter()
                        .map(|entry| format!("{} {}", entry.kind(), entry.count().unwrap_or_default()))
                        .collect::<Vec<_>>()
                        .join(" + ");
                    problems.push(format!(
                        "changed count in `{item}`: entries account for {listed} ({breakdown}), found {} at {locations}. \
                         Classify each construction: one that retains its captured site goes to a Captures or CapturedBy \
                         count, one that does not goes to a NoSite entry with its reason",
                        sites.len()
                    ));
                }
            }
        }
    }
    for (&(path, item), entries) in &counted {
        if found.contains_key(&(path, item)) {
            continue;
        }
        let why = if sources.contains_key(path) { "builds no located position" } else { "is in a file the scan did not read" };
        for entry in entries {
            problems.push(format!("stale {}: `{item}` {why}; remove the entry", entry.label()));
        }
    }
    problems
}

fn captures(body: &str) -> bool {
    CAPTURE_SPELLINGS.iter().any(|spelling| {
        if *spelling == "excerpt:" {
            return body.match_indices(spelling).any(|(offset, _)| {
                let value = body[offset + spelling.len()..].trim_start();
                !value.starts_with(':') && !starts_with_ident(value.as_bytes(), "None")
            });
        }
        body.contains(spelling)
    })
}

fn starts_with_ident(bytes: &[u8], ident: &str) -> bool {
    bytes.starts_with(ident.as_bytes()) && !bytes.get(ident.len()).copied().is_some_and(is_ident)
}

/// Whether the path continues `::at` at `after`.
fn names_at(bytes: &[u8], after: usize) -> bool {
    let rest = &bytes[skip_ws(bytes, after)..];
    let Some(rest) = rest.strip_prefix(b"::") else { return false };
    starts_with_ident(rest.trim_ascii_start(), "at")
}

/// Whether the type name at `offset..after` opens a struct expression that
/// writes a `line` (or `line_number`) field other than the literal `None`.
fn struct_expression_writes_line(bytes: &[u8], offset: usize, after: usize) -> bool {
    let open = skip_ws(bytes, after);
    if bytes.get(open) != Some(&b'{') {
        return false;
    }
    let before = bytes[..path_start(bytes, offset)].trim_ascii_end();
    // `-> Type {` is a signature and `impl<T> Type {` a header; `=> Type {`
    // is a match arm's value.
    if before.ends_with(b">") && !before.ends_with(b"=>") {
        return false;
    }
    if ["struct", "impl", "for", "enum", "union", "trait", "mod"].iter().any(|keyword| ends_with_ident(before, keyword)) {
        return false;
    }
    let close = matching_brace(bytes, open);
    let inner = &bytes[open + 1..close];
    // A rest pattern; an update expression has its base after the dots.
    if inner.trim_ascii_end().ends_with(b"..") {
        return false;
    }
    let mut next = skip_ws(bytes, close + 1);
    while bytes.get(next) == Some(&b')') {
        next = skip_ws(bytes, next + 1);
    }
    let follows = |byte: u8| bytes.get(next) == Some(&byte) && bytes.get(next + 1) != Some(&byte);
    // `Type { .. } = value`, `Type { .. } => arm`, `Type { .. }: Type`.
    if follows(b'=') || follows(b':') {
        return false;
    }
    fields(inner).into_iter().any(|field| {
        let field = field.trim_ascii();
        ["line", "line_number"].iter().any(|name| {
            starts_with_ident(field, name) && {
                let value = field[name.len()..].trim_ascii_start();
                value.strip_prefix(b":").is_none_or(|value| value.trim_ascii() != b"None")
            }
        })
    })
}

/// The top-level, comma-separated fields of a struct expression's body.
fn fields(inner: &[u8]) -> Vec<&[u8]> {
    let mut fields = Vec::new();
    let mut depth = 0usize;
    let mut start = 0;
    for (offset, &byte) in inner.iter().enumerate() {
        match byte {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                fields.push(&inner[start..offset]);
                start = offset + 1;
            }
            _ => {}
        }
    }
    fields.push(&inner[start..]);
    fields
}

/// Whether the `line` at `offset` is the target of `<..>source.line = value`
/// with a value other than the literal `None`.
fn assigns_source_line(bytes: &[u8], offset: usize) -> bool {
    let before = bytes[..offset].trim_ascii_end();
    let Some(receiver) = before.strip_suffix(b".") else { return false };
    if !ends_with_ident(receiver.trim_ascii_end(), "source") {
        return false;
    }
    let equals = skip_ws(bytes, offset + "line".len());
    if bytes.get(equals) != Some(&b'=') || bytes.get(equals + 1) == Some(&b'=') {
        return false;
    }
    !starts_with_ident(&bytes[skip_ws(bytes, equals + 1)..], "None")
}

fn ends_with_ident(bytes: &[u8], ident: &str) -> bool {
    bytes.ends_with(ident.as_bytes()) && !bytes.len().checked_sub(ident.len() + 1).is_some_and(|at| is_ident(bytes[at]))
}

/// The start of the `a::b::` qualifier in front of the name at `offset`.
fn path_start(bytes: &[u8], offset: usize) -> usize {
    let mut cursor = offset;
    loop {
        let before = bytes[..cursor].trim_ascii_end();
        let Some(qualifier) = before.strip_suffix(b"::") else { return cursor };
        let qualifier = qualifier.trim_ascii_end();
        let mut start = qualifier.len();
        while start > 0 && is_ident(qualifier[start - 1]) {
            start -= 1;
        }
        if start == qualifier.len() {
            return cursor;
        }
        cursor = start;
    }
}

// The item-span routine below mirrors `path_lookup_guard.rs`, which cannot be
// included here: it needs a TOML parser that not every including package has.

/// A named item with a brace body: `fn`, `impl`, `mod`, or `trait`.
struct ItemSpan {
    start: usize,
    end: usize,
    name: String,
}

fn item_spans(bytes: &[u8]) -> Vec<ItemSpan> {
    let text = std::str::from_utf8(bytes).expect("sanitized source is UTF-8");
    let mut spans = Vec::new();
    for keyword in ["fn", "mod", "trait"] {
        for offset in ident_offsets(text, keyword) {
            let name_at = skip_ws(bytes, offset + keyword.len());
            let Some(name) = ident_at(bytes, name_at) else { continue };
            if let Some(open) = body_open(bytes, name_at + name.len()) {
                spans.push(ItemSpan { start: offset, end: matching_brace(bytes, open), name: name.to_string() });
            }
        }
    }
    for offset in ident_offsets(text, "impl") {
        let item_position = match previous_non_ws(bytes, offset) {
            None | Some(b';' | b'}' | b'{' | b']') => true,
            Some(_) => bytes[..offset].trim_ascii_end().ends_with(b"unsafe"),
        };
        if !item_position {
            continue;
        }
        if let Some(open) = body_open(bytes, offset + "impl".len()) {
            let name = impl_type_name(&text[offset + "impl".len()..open]);
            spans.push(ItemSpan { start: offset, end: matching_brace(bytes, open), name });
        }
    }
    spans.sort_by_key(|span| span.start);
    spans
}

/// The `{` opening the body of the item whose header continues at `from`, or
/// `None` for a body-less declaration (`fn f();`, `mod m;`).
fn body_open(bytes: &[u8], from: usize) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, &byte) in bytes.iter().enumerate().skip(from) {
        match byte {
            b'(' | b'[' => depth += 1,
            b')' | b']' => depth = depth.saturating_sub(1),
            b'{' if depth == 0 => return Some(offset),
            b';' if depth == 0 => return None,
            _ => {}
        }
    }
    None
}

/// The self type's last path segment in an `impl` header
/// (`<T> Trait for a::Type<T> where ..` names `Type`).
fn impl_type_name(header: &str) -> String {
    let mut header = header.trim_start();
    if header.starts_with('<') {
        let mut depth = 0usize;
        for (offset, character) in header.char_indices() {
            match character {
                '<' => depth += 1,
                '>' => {
                    depth -= 1;
                    if depth == 0 {
                        header = &header[offset + 1..];
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    let for_at = ident_offsets(header, "for").into_iter().next();
    let self_type = for_at.map_or(header, |offset| &header[offset + 3..]);
    let self_type = ident_offsets(self_type, "where").first().map_or(self_type, |&offset| &self_type[..offset]);
    let path = self_type.split('<').next().unwrap_or_default();
    path.rsplit("::").next().unwrap_or_default().trim().trim_start_matches(['&', ' ']).trim_start_matches("dyn ").to_string()
}

/// The `::`-joined names of the items enclosing `offset`, outermost first.
fn enclosing_item(items: &[ItemSpan], offset: usize) -> String {
    let names =
        items.iter().filter(|item| item.start <= offset && offset <= item.end).map(|item| item.name.as_str()).collect::<Vec<_>>();
    if names.is_empty() { MODULE_ITEM.to_string() } else { names.join("::") }
}

fn skip_ws(bytes: &[u8], mut index: usize) -> usize {
    while bytes.get(index).is_some_and(|byte| byte.is_ascii_whitespace()) {
        index += 1;
    }
    index
}

fn previous_non_ws(bytes: &[u8], offset: usize) -> Option<u8> {
    bytes[..offset].iter().rev().copied().find(|byte| !byte.is_ascii_whitespace())
}

/// The identifier starting at `index`, if one does.
fn ident_at(bytes: &[u8], index: usize) -> Option<&str> {
    let length = bytes.get(index..)?.iter().take_while(|&&byte| is_ident(byte)).count();
    (length > 0).then(|| std::str::from_utf8(&bytes[index..index + length]).expect("ASCII identifier"))
}
