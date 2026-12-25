//! Declaration pairing, facet comparison, changed-line assignment, test
//! identities, file-local effects and Rust analysis limits (Rules 10–11).

mod reexports;

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::ops::Range;

use similar::{Algorithm, DiffTag, TextDiff};
use tree_hugger::rust_identifier_key;

use crate::report::{
    Analysis, Confidence, Declaration, DeclarationChangeKind, Endpoint, EndpointType, Evidence, FacetFlags,
    GitPath, Limit, LimitCode, Origin, Position, Relationship, Role, Side, SideOrBoth, Span, TestChange,
    TestChangeKind, TestTarget, UnassignedRange, UnassignedRegion,
};
use crate::side::{Findings, MAX_RELATIONSHIPS_PER_ORIGIN, PlacementPackage, RustFileContext, TargetModule};

use super::facts::{Decl, FileFacts};
use super::{RustFileComparison, RustSide};

/// Calls that read a path or value at run time. Matched against a changed
/// declaration's text: a heuristic that can see a mention in a comment.
const RUNTIME_INPUT_CALLS: [&str; 7] =
    ["env::var", "env::args", "fs::read", "File::open", "read_dir(", "read_to_string(", "OpenOptions::new"];

/// One analyzed side of the file.
pub(super) struct SideView<'a> {
    side: Side,
    path: &'a GitPath,
    text: &'a str,
    facts: &'a FileFacts,
    context: &'a RustFileContext,
    line_starts: Vec<usize>,
}

impl<'a> SideView<'a> {
    pub(super) fn new(side: &RustSide<'a>, text: &'a str, facts: &'a FileFacts) -> Self {
        // LF only, unlike `Position::at`: rustc treats a lone CR as no line
        // break, so Rust positions and changed ranges keep rustc's lines.
        let line_starts = std::iter::once(0)
            .chain(text.bytes().enumerate().filter(|(_, byte)| *byte == b'\n').map(|(index, _)| index + 1))
            .collect();
        Self { side: side.side, path: side.path, text, facts, context: side.context, line_starts }
    }

    /// One-based line of `byte`.
    fn line(&self, byte: usize) -> u32 {
        self.line_starts.partition_point(|start| *start <= byte) as u32
    }

    /// Inclusive line range of `range`; an empty range is its start line.
    fn lines(&self, range: &Range<usize>) -> (u32, u32) {
        let start = self.line(range.start);
        let end = if range.end > range.start { self.line(range.end - 1) } else { start };
        (start, end.max(start))
    }

    fn position(&self, byte: usize) -> Position {
        let mut byte = byte.min(self.text.len());
        while !self.text.is_char_boundary(byte) {
            byte -= 1;
        }
        let line = self.line(byte);
        let line_start = self.line_starts[line as usize - 1];
        Position {
            line,
            column: self.text[line_start..byte].chars().count() as u32 + 1,
            byte: byte as u64,
        }
    }

    fn span(&self, range: &Range<usize>) -> Span {
        Span { start: self.position(range.start), end: Some(self.position(range.end)) }
    }

    fn slice(&self, range: &Range<usize>) -> &'a str {
        self.text.get(range.clone()).unwrap_or_default()
    }

    /// The declaration endpoint of `decl`; `located` adds its span.
    fn endpoint(&self, decl: &Decl, located: bool) -> Endpoint {
        Endpoint {
            path: Some(self.path.clone()),
            name: Some(decl.name.clone()),
            kind: Some(decl.kind.clone()),
            location: located.then(|| self.span(&decl.span)),
            ..Endpoint::new(EndpointType::Declaration)
        }
    }

    fn limit(&self, code: LimitCode) -> Limit {
        Limit::new(code, Analysis::Source).side(self.side).path(self.path.clone())
    }

    /// The header without its body: what precedes and follows the body
    /// inside the declaration node.
    fn header(&self, decl: &Decl) -> String {
        match &decl.body {
            Some(body) => {
                let mut header = self.slice(&(decl.declaration.start..body.start)).to_string();
                header.push(' ');
                header.push_str(self.slice(&(body.end..decl.declaration.end)));
                header
            }
            None => self.slice(&decl.declaration).to_string(),
        }
    }

    /// The span's text outside the attributes, documentation and
    /// declaration node: comments and whitespace between them.
    fn gaps(&self, decl: &Decl) -> String {
        let mut covered: Vec<Range<usize>> = decl.attributes.clone();
        covered.extend(decl.doc.clone());
        covered.push(decl.declaration.clone());
        covered.sort_by_key(|range| range.start);
        let mut gaps = String::new();
        let mut at = decl.span.start;
        for range in covered {
            if range.start > at {
                gaps.push_str(self.slice(&(at..range.start)));
                gaps.push(' ');
            }
            at = at.max(range.end);
        }
        if decl.span.end > at {
            gaps.push_str(self.slice(&(at..decl.span.end)));
        }
        normalize(&gaps)
    }

    fn roles(&self, decl: &Decl) -> BTreeSet<Role> {
        let mut roles = BTreeSet::new();
        if decl.source_test {
            return BTreeSet::from([Role::Test]);
        }
        let targets = &self.context.targets;
        for target in targets {
            roles.insert(if target.is_test() { Role::Test } else { Role::Production });
        }
        for route in &self.context.build_scripts {
            roles.insert(if route.test_only { Role::Test } else { Role::Production });
        }
        if roles.is_empty() {
            roles.insert(Role::Production);
        }
        roles
    }
}

/// Whitespace runs outside string and character literals collapsed to one
/// space, ends trimmed. Literal contents (`"…"`, `b"…"`, `r#"…"#`, `' '`)
/// are kept byte for byte: whitespace inside them is part of the value.
/// A comment is not recognized, so a quote inside one only makes the
/// comparison stricter.
fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    let mut pending_space = false;
    while at < text.len() {
        let end = literal_end(text, at).unwrap_or_else(|| at + text[at..].chars().next().map_or(1, char::len_utf8));
        let piece = &text[at..end];
        if piece.chars().all(char::is_whitespace) {
            pending_space = !out.is_empty();
        } else {
            if pending_space {
                out.push(' ');
                pending_space = false;
            }
            out.push_str(piece);
        }
        at = end;
    }
    out
}

/// The end of the string, raw-string or character literal that starts at
/// byte `at`, or `None` when none starts there. An unterminated string runs
/// to the end of `text`.
fn literal_end(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    match bytes[at] {
        b'"' => {
            let mut index = at + 1;
            while index < bytes.len() {
                match bytes[index] {
                    b'\\' => index += 2,
                    b'"' => return Some(index + 1),
                    _ => index += 1,
                }
            }
            Some(bytes.len())
        }
        // `r"…"` and `r#"…"#`; a `b` or `c` prefix stays outside the literal.
        b'r' => {
            let prefix = bytes[..at].iter().rev().take_while(|byte| byte.is_ascii_alphanumeric() || **byte == b'_').take(2);
            if !matches!(prefix.collect::<Vec<_>>().as_slice(), [] | [b'b' | b'c']) {
                return None;
            }
            let hashes = bytes[at + 1..].iter().take_while(|byte| **byte == b'#').count();
            let quote = at + 1 + hashes;
            if bytes.get(quote) != Some(&b'"') {
                return None;
            }
            let closing = format!("\"{}", "#".repeat(hashes));
            Some(text[quote + 1..].find(&closing).map_or(bytes.len(), |offset| quote + 1 + offset + closing.len()))
        }
        // A quote closing one character (or one escape) later is a character
        // literal; otherwise it starts a lifetime or label.
        b'\'' => {
            let first = text[at + 1..].chars().next()?;
            let close = if first == '\\' {
                at + 3 + text.get(at + 3..)?.find('\'')?
            } else {
                at + 1 + first.len_utf8()
            };
            (bytes.get(close) == Some(&b'\'')).then_some(close + 1)
        }
        _ => None,
    }
}

/// A header's leading visibility modifier (`pub`, `pub(crate)`, ...) and the
/// rest.
fn split_visibility(header: &str) -> (&str, &str) {
    let trimmed = header.trim_start();
    let offset = header.len() - trimmed.len();
    let Some(after) = trimmed.strip_prefix("pub") else { return ("", header) };
    if after.starts_with(|c: char| c.is_alphanumeric() || c == '_') {
        return ("", header);
    }
    let mut end = offset + 3;
    let rest = after.trim_start();
    if rest.starts_with('(') {
        let open = header.len() - rest.len();
        let mut depth = 0usize;
        for (index, character) in header[open..].char_indices() {
            match character {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        end = open + index + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
    }
    (&header[..end], &header[end..])
}

/// One declaration pairing across sides.
struct Pair {
    old: Option<usize>,
    new: Option<usize>,
}

pub(super) fn compare(old: Option<SideView<'_>>, new: Option<SideView<'_>>, findings: &mut Findings) -> RustFileComparison {
    let mut out = RustFileComparison { analyzed: true, ..RustFileComparison::default() };
    let views = [old.as_ref(), new.as_ref()];
    let changes = Changes::of(old.as_ref().map_or("", |v| v.text), new.as_ref().map_or("", |v| v.text));
    let hunks = &changes.hunks;
    let mut limits = Vec::new();

    let pairs = pair_declarations(old.as_ref(), new.as_ref(), &mut limits);
    // Changed declaration indices per side (0 = old, 1 = new).
    let mut changed: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    let mut tests = BTreeSet::new();
    let placements_changed = old.as_ref().zip(new.as_ref()).is_some_and(|(old, new)| {
        old.context.package != new.context.package
            || old.context.package_manifest != new.context.package_manifest
            || !target_identities(&old.context.targets).eq(target_identities(&new.context.targets))
    });
    for pair in &pairs {
        let declaration = describe(pair, &views, hunks);
        let text_changed = declaration.change != DeclarationChangeKind::Unchanged;
        if text_changed {
            changed[0].extend(pair.old);
            changed[1].extend(pair.new);
        }
        if text_changed || placements_changed {
            test_changes(pair, &views, text_changed, &mut tests, &mut limits);
        }
        out.declarations.push(declaration);
    }
    out.test_changes = tests.into_iter().collect();

    reexports::compare(&views, &changed, &changes.bytes, &mut out.relationships, &mut limits);
    for (slot, view) in views.into_iter().enumerate() {
        let Some(view) = view else { continue };
        let side_hunks: Vec<(u32, u32)> = hunks.iter().filter(|h| h.0 == view.side).map(|h| (h.1, h.2)).collect();
        unassigned(view, &changes.bytes[slot], &mut out.unassigned_ranges);
        side_limits(view, &changed[slot], &side_hunks, &changes.bytes[slot], &mut limits);
        for &index in &changed[slot] {
            effects(view, &view.facts.decls[index], &mut out.relationships, &mut limits);
        }
    }
    for limit in merge_sides(limits) {
        findings.limit(limit);
    }
    out
}

/// Replaced line blocks up to this size (both sides together) are diffed
/// word by word to locate the changed text; larger ones fall back to
/// trimming their common prefix and suffix. Bounds the quadratic worst case.
const WORD_DIFF_MAX_BYTES: usize = 16 * 1024;

/// What changed between the two texts.
struct Changes {
    /// Changed line ranges per side from the Myers line diff, one-based and
    /// inclusive. A pure insertion has only a new range; a pure deletion
    /// only an old one.
    hunks: Vec<(Side, u32, u32)>,
    /// The changed text itself per side (0 = old, 1 = new), as byte ranges
    /// inside those hunks, sorted.
    bytes: [Vec<ChangedText>; 2],
}

/// One changed byte range of one side.
#[derive(Debug, Clone)]
struct ChangedText {
    range: Range<usize>,
    /// Whole lines inserted or deleted, rather than text located inside a
    /// replaced block.
    whole_lines: bool,
}

impl Changes {
    fn of(old: &str, new: &str) -> Self {
        let diff = TextDiff::configure().algorithm(Algorithm::Myers).diff_lines(old, new);
        let offsets = |slices: &[&str]| {
            std::iter::once(0).chain(slices.iter().scan(0, |at, slice| {
                *at += slice.len();
                Some(*at)
            }))
            .collect::<Vec<usize>>()
        };
        let (old_lines, new_lines) = (offsets(diff.old_slices()), offsets(diff.new_slices()));
        let mut hunks = Vec::new();
        let mut bytes: [Vec<ChangedText>; 2] = [Vec::new(), Vec::new()];
        for op in diff.ops() {
            if op.tag() == DiffTag::Equal {
                continue;
            }
            let (old_range, new_range) = (op.old_range(), op.new_range());
            if !old_range.is_empty() {
                hunks.push((Side::Old, old_range.start as u32 + 1, old_range.end as u32));
            }
            if !new_range.is_empty() {
                hunks.push((Side::New, new_range.start as u32 + 1, new_range.end as u32));
            }
            let old_block = old_lines[old_range.start]..old_lines[old_range.end];
            let new_block = new_lines[new_range.start]..new_lines[new_range.end];
            if old_block.is_empty() || new_block.is_empty() {
                for (slot, block) in [old_block, new_block].into_iter().enumerate() {
                    if !block.is_empty() {
                        bytes[slot].push(ChangedText { range: block, whole_lines: true });
                    }
                }
                continue;
            }
            let [old_changed, new_changed] = changed_inside(&old[old_block.clone()], &new[new_block.clone()]);
            for (slot, changed, base) in [(0, old_changed, old_block.start), (1, new_changed, new_block.start)] {
                bytes[slot].extend(
                    changed
                        .into_iter()
                        .map(|range| ChangedText { range: range.start + base..range.end + base, whole_lines: false }),
                );
            }
        }
        Self { hunks, bytes }
    }
}

/// The changed byte ranges of a replaced block on each side, relative to the
/// block. Adjacent changed tokens are one range.
fn changed_inside(old: &str, new: &str) -> [Vec<Range<usize>>; 2] {
    if old.len() + new.len() > WORD_DIFF_MAX_BYTES {
        let prefix = old
            .char_indices()
            .zip(new.chars())
            .find(|((_, a), b)| a != b)
            .map_or(old.len().min(new.len()), |((index, _), _)| index);
        let suffix = old[prefix..]
            .chars()
            .rev()
            .zip(new[prefix..].chars().rev())
            .take_while(|(a, b)| a == b)
            .map(|(a, _)| a.len_utf8())
            .sum::<usize>();
        return [prefix..old.len() - suffix, prefix..new.len() - suffix]
            .map(|range| if range.is_empty() { Vec::new() } else { vec![range] });
    }
    let diff = TextDiff::configure().algorithm(Algorithm::Myers).diff_words(old, new);
    let mut out: [Vec<Range<usize>>; 2] = [Vec::new(), Vec::new()];
    let mut at = [0usize, 0usize];
    let slices = [diff.old_slices(), diff.new_slices()];
    let mut cursor = [0usize, 0usize];
    for op in diff.ops() {
        let ranges = [op.old_range(), op.new_range()];
        for slot in 0..2 {
            // Token indices only grow, so the byte offset is carried forward.
            while cursor[slot] < ranges[slot].start {
                at[slot] += slices[slot][cursor[slot]].len();
                cursor[slot] += 1;
            }
            let start = at[slot];
            while cursor[slot] < ranges[slot].end {
                at[slot] += slices[slot][cursor[slot]].len();
                cursor[slot] += 1;
            }
            if op.tag() == DiffTag::Equal || start == at[slot] {
                continue;
            }
            match out[slot].last_mut() {
                Some(last) if last.end == start => last.end = at[slot],
                _ => out[slot].push(start..at[slot]),
            }
        }
    }
    out
}

type PairKey<'a> = (Vec<(&'a str, Cow<'a, str>)>, &'a str, Cow<'a, str>);

/// A Rust path retains its scope boundaries when each identifier is
/// normalized for identity.
fn qualified_name_key(written: &str) -> Cow<'_, str> {
    if written.is_ascii() && !written.contains("r#") {
        return Cow::Borrowed(written);
    }
    Cow::Owned(written.split("::").map(rust_identifier_key).collect::<Vec<_>>().join("::"))
}

/// Pair declarations by unique (containment chain, kind, in-file name),
/// independent of identifier spelling. An ambiguous match gets a limit.
fn pair_declarations(old: Option<&SideView<'_>>, new: Option<&SideView<'_>>, limits: &mut Vec<Limit>) -> Vec<Pair> {
    let mut groups: BTreeMap<PairKey<'_>, [Vec<usize>; 2]> = BTreeMap::new();
    for (slot, view) in [old, new].into_iter().enumerate() {
        let Some(view) = view else { continue };
        for (index, decl) in view.facts.decls.iter().enumerate() {
            let containment = decl.containment.iter().map(|container| {
                (container.kind.as_str(), rust_identifier_key(&container.name))
            }).collect();
            let key = (containment, decl.kind.as_str(), qualified_name_key(&decl.name));
            groups.entry(key).or_default()[slot].push(index);
        }
    }
    let mut pairs = Vec::new();
    for [olds, news] in groups.into_values() {
        if let ([old_index], [new_index]) = (olds.as_slice(), news.as_slice()) {
            pairs.push(Pair { old: Some(*old_index), new: Some(*new_index) });
            continue;
        }
        let ambiguous = !olds.is_empty() && !news.is_empty();
        for (indices, view) in [(&olds, old), (&news, new)] {
            let Some(view) = view else { continue };
            for &index in indices {
                if ambiguous {
                    let decl = &view.facts.decls[index];
                    limits.push(view.limit(LimitCode::AmbiguousDeclarationMatch).origin(view.endpoint(decl, false)));
                }
            }
        }
        pairs.extend(olds.iter().map(|&index| Pair { old: Some(index), new: None }));
        pairs.extend(news.iter().map(|&index| Pair { old: None, new: Some(index) }));
    }
    pairs
}

/// The report record of one pairing. A paired declaration is unchanged
/// exactly when its span's text is byte-identical on both sides; the facets
/// only say where a difference lies.
fn describe(pair: &Pair, views: &[Option<&SideView<'_>>; 2], hunks: &[(Side, u32, u32)]) -> Declaration {
    let old = pair.old.zip(views[0]).map(|(index, view)| (view, &view.facts.decls[index]));
    let new = pair.new.zip(views[1]).map(|(index, view)| (view, &view.facts.decls[index]));
    let (_, any_decl) = new.or(old).expect("a pairing holds at least one declaration");
    let mut roles = BTreeSet::new();
    for (view, decl) in old.iter().chain(new.iter()) {
        roles.extend(view.roles(decl));
    }
    let mut declaration = Declaration {
        old_path: old.map(|(view, _)| view.path.clone()),
        new_path: new.map(|(view, _)| view.path.clone()),
        change: DeclarationChangeKind::Unchanged,
        kind: any_decl.kind.clone(),
        name: any_decl.name.clone(),
        containment: any_decl.containment.clone(),
        old_span: old.map(|(view, decl)| view.span(&decl.span)),
        new_span: new.map(|(view, decl)| view.span(&decl.span)),
        facets: None,
        other_text_changed: None,
        possible_interface_change: None,
        roles: roles.into_iter().collect(),
        changed_ranges: None,
    };
    let ((old_view, old_decl), (new_view, new_decl)) = match (old, new) {
        (Some(old), Some(new)) => (old, new),
        _ => {
            declaration.change =
                if old.is_some() { DeclarationChangeKind::Removed } else { DeclarationChangeKind::Added };
            declaration.possible_interface_change = Some(any_decl.visible);
            return declaration;
        }
    };

    if old_view.slice(&old_decl.span) == new_view.slice(&new_decl.span) {
        declaration.facets = Some(FacetFlags {
            body: old_decl.body.as_ref().zip(new_decl.body.as_ref()).map(|_| false),
            signature: Some(false),
            visibility: Some(false),
            attributes: Some(false),
            documentation: Some(false),
        });
        declaration.other_text_changed = Some(false);
        declaration.possible_interface_change = Some(false);
        return declaration;
    }

    let body = match (&old_decl.body, &new_decl.body) {
        (Some(old_body), Some(new_body)) => Some(old_view.slice(old_body) != new_view.slice(new_body)),
        (None, None) => None,
        _ => Some(true),
    };
    let (old_header, new_header) = (old_view.header(old_decl), new_view.header(new_decl));
    let (old_visibility, old_rest) = split_visibility(&old_header);
    let (new_visibility, new_rest) = split_visibility(&new_header);
    let signature = normalize(old_rest) != normalize(new_rest);
    let visibility = normalize(old_visibility) != normalize(new_visibility);
    let attribute_texts =
        |view: &SideView<'_>, decl: &Decl| decl.attributes.iter().map(|a| normalize(view.slice(a))).collect::<Vec<_>>();
    let attributes = attribute_texts(old_view, old_decl) != attribute_texts(new_view, new_decl);
    let doc_text = |view: &SideView<'_>, decl: &Decl| decl.doc.as_ref().map(|doc| view.slice(doc).to_string());
    let documentation = doc_text(old_view, old_decl) != doc_text(new_view, new_decl);
    let any_facet = body == Some(true) || signature || visibility || attributes || documentation;
    // The span's text differs (the identical case returned above), so a
    // difference no facet owns (insignificant whitespace in a header or
    // attribute, a comment between the facets) is still a modification:
    // normalized equality never makes a changed declaration unchanged.
    let other = old_view.gaps(old_decl) != new_view.gaps(new_decl)
        || (old_header != new_header && !signature && !visibility)
        || !any_facet;
    declaration.facets = Some(FacetFlags {
        body,
        signature: Some(signature),
        visibility: Some(visibility),
        attributes: Some(attributes),
        documentation: Some(documentation),
    });
    declaration.other_text_changed = Some(other);
    declaration.possible_interface_change =
        Some((signature || visibility) && (old_decl.visible || new_decl.visible));
    declaration.change = DeclarationChangeKind::Modified;
    let mut ranges = Vec::new();
    for (view, decl) in [(old_view, old_decl), (new_view, new_decl)] {
        let (start, end) = view.lines(&decl.span);
        for &(side, hunk_start, hunk_end) in hunks.iter().filter(|hunk| hunk.0 == view.side) {
            if hunk_start <= end && hunk_end >= start {
                ranges.push(crate::report::LineRange {
                    side,
                    start_line: hunk_start.max(start),
                    end_line: hunk_end.min(end),
                });
            }
        }
    }
    declaration.changed_ranges = Some(ranges);
    declaration
}

/// Changed text covered by no declaration, attribute or documentation, as
/// the lines it is on, and every region where the parser recovered from a
/// syntax error.
///
/// Coverage is by byte, so an unchanged declaration on the same line does not
/// hide an edit beside it (an `impl` header before a one-line method). A
/// whitespace-only piece counts inside a macro invocation (whose tokens,
/// string literals included, are its arguments), and otherwise only on a line
/// that also holds text outside every declaration, or on an inserted or
/// deleted line no declaration touches: the newline ending a declaration's line is not a change beside
/// it, and the word diff may align the whitespace between two edited
/// declarations either way.
fn unassigned(view: &SideView<'_>, changed: &[ChangedText], out: &mut Vec<UnassignedRange>) {
    let mut covered: Vec<Range<usize>> = view.facts.decls.iter().map(|decl| decl.span.clone()).collect();
    covered.sort_by_key(|range| (range.start, range.end));
    let covered = merge_bytes(covered);
    let outside = |range: &Range<usize>| {
        let mut pieces = Vec::new();
        let mut at = range.start;
        let first = covered.partition_point(|span| span.end <= range.start);
        for span in covered[first..].iter().take_while(|span| span.start < range.end) {
            if span.start > at {
                pieces.push(at..span.start);
            }
            at = at.max(span.end);
        }
        if at < range.end {
            pieces.push(at..range.end);
        }
        pieces
    };
    let mut lines = Vec::new();
    for change in changed {
        for piece in outside(&change.range) {
            let in_macro = || {
                view.facts.macros.iter().any(|invocation| invocation.span.start <= piece.start && piece.end <= invocation.span.end)
            };
            if !view.slice(&piece).trim().is_empty() || in_macro() {
                lines.push(view.lines(&piece));
                continue;
            }
            let (first, last) = view.lines(&piece);
            for line in first..=last {
                let line_start = view.line_starts[line as usize - 1];
                let line_end = view.line_starts.get(line as usize).copied().unwrap_or(view.text.len());
                let rest = outside(&(line_start..line_end));
                let text_outside = rest.iter().any(|rest| !view.slice(rest).trim().is_empty());
                let blank_line = change.whole_lines && rest.len() == 1 && rest[0] == (line_start..line_end);
                if text_outside || blank_line {
                    lines.push((line, line));
                }
            }
        }
    }
    for (start, end) in merge(lines) {
        out.push(range(view.side, start, end, UnassignedRegion::OutsideDeclarations));
    }
    let errors = merge(view.facts.syntax_errors.iter().map(|error| view.lines(error)).collect());
    for (start, end) in errors {
        out.push(range(view.side, start, end, UnassignedRegion::RecoveredSyntax));
    }
}

/// Sorted byte ranges with overlapping ones merged.
fn merge_bytes(ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    let mut merged: Vec<Range<usize>> = Vec::with_capacity(ranges.len());
    for range in ranges {
        match merged.last_mut() {
            Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
            _ => merged.push(range),
        }
    }
    merged
}

fn range(side: Side, start_line: u32, end_line: u32, region: UnassignedRegion) -> UnassignedRange {
    UnassignedRange { side, start_line, end_line, region }
}

/// Sorted, overlapping or adjacent line ranges merged.
fn merge(mut ranges: Vec<(u32, u32)>) -> Vec<(u32, u32)> {
    ranges.sort_unstable();
    let mut merged: Vec<(u32, u32)> = Vec::with_capacity(ranges.len());
    for (start, end) in ranges {
        match merged.last_mut() {
            Some(last) if start <= last.1.saturating_add(1) => last.1 = last.1.max(end),
            _ => merged.push((start, end)),
        }
    }
    merged
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct TestPlacement {
    package: PlacementPackage,
    target: Option<TestTarget>,
    module_path: Option<Vec<String>>,
}

/// Cargo sorts routes by their placement identity first, so alternative
/// gates for the same target and module stay next to each other.
fn target_identities(targets: &[TargetModule]) -> impl Iterator<Item = (&PlacementPackage, crate::report::TargetKind, &str, Option<&[String]>)> {
    targets.chunk_by(|left, right| left.identity() == right.identity()).map(|group| group[0].identity())
}

struct TestSide<'a, 'view> {
    view: &'view SideView<'a>,
    name: Cow<'view, str>,
    placements: BTreeSet<TestPlacement>,
}

impl<'a, 'view> TestSide<'a, 'view> {
    fn new(view: &'view SideView<'a>, decl: &'view Decl, limits: &mut Vec<Limit>) -> Self {
        let inline: Vec<_> = decl
            .containment
            .iter()
            .filter(|container| container.kind == "module")
            .map(|container| rust_identifier_key(&container.name))
            .collect();
        let test_name = rust_identifier_key(&decl.simple_name);
        let mut placements: BTreeSet<_> = target_identities(&view.context.targets)
            .map(|(package, kind, name, path)| TestPlacement {
                package: package.clone(),
                target: Some(TestTarget { kind, name: name.to_owned() }),
                module_path: path.map(|path| path.iter().cloned().chain(inline.iter().map(|name| name.as_ref().to_owned())).collect()),
            })
            .collect();
        if placements.is_empty() {
            placements.insert(TestPlacement { package: view.context.owner(), target: None, module_path: None });
        }
        for placement in placements.iter().filter(|placement| placement.module_path.is_none()) {
            let origin = Endpoint {
                path: Some(view.path.clone()),
                package: placement.package.name.clone(),
                name: Some(test_name.as_ref().to_owned()),
                ..Endpoint::new(EndpointType::Test)
            };
            if placement.target.is_none() {
                limits.push(view.limit(LimitCode::TargetUnknown).origin(origin.clone()));
            }
            limits.push(view.limit(LimitCode::ModulePathUnknown).origin(origin));
        }
        Self { view, name: test_name, placements }
    }

    fn may_have(&self, placement: &TestPlacement) -> bool {
        let Some(manifest) = placement.package.manifest.as_ref() else { return true };
        let context = self.view.context;
        let Some(evidence) = context.packages.get(manifest) else { return false };
        if different_known(&placement.package.name, &evidence.name) {
            return false;
        }
        let Some(uncertainty) = &evidence.uncertainty else { return true };
        let Some(target) = &placement.target else {
            return !different_known(&placement.package.manifest, &context.package_manifest)
                || self.placements.iter().any(|other| other.package.manifest.as_ref() == Some(manifest));
        };
        uncertainty.kinds.contains(&target.kind)
            || uncertainty.names.contains(target)
            || evidence.incomplete_walks.contains(target)
            || self.placements.iter().any(|other| {
                other.package.manifest.as_ref() == Some(manifest)
                    && other.target.as_ref() == Some(target)
                    && (placement.module_path.is_none() || other.module_path.is_none() || placement.module_path == other.module_path)
            })
    }
}

/// Compare placements before grouping targets by module for the report. A
/// declaration can retain one placement while gaining or losing another.
fn test_changes(
    pair: &Pair,
    views: &[Option<&SideView<'_>>; 2],
    text_changed: bool,
    tests: &mut BTreeSet<TestChange>,
    limits: &mut Vec<Limit>,
) {
    let [old, new] = std::array::from_fn(|slot| {
        let (index, view) = [pair.old, pair.new][slot].zip(views[slot])?;
        let decl = &view.facts.decls[index];
        decl.test_function.then(|| TestSide::new(view, decl, limits))
    });
    let mut grouped: BTreeMap<(_, TestChange), Vec<TestTarget>> = BTreeMap::new();
    for (side, opposite, one_sided) in [
        (&old, &new, TestChangeKind::Removed),
        (&new, &old, TestChangeKind::Added),
    ] {
        let Some(side) = side else { continue };
        for placement in &side.placements {
            let paired = opposite.as_ref().is_some_and(|other| other.placements.contains(placement));
            let (change, both_paths) = if paired {
                if !text_changed || side.view.side == Side::New {
                    continue;
                }
                (TestChangeKind::Modified, true)
            } else if opposite.as_ref().is_none_or(|other| !other.may_have(placement)) {
                (one_sided, false)
            } else if text_changed {
                // The edited declaration is known, but the other side
                // cannot confirm or rule out this placement.
                (TestChangeKind::Modified, false)
            } else {
                continue;
            };
            let record = TestChange {
                old_path: old.as_ref().filter(|_| both_paths || side.view.side == Side::Old)
                    .map(|old| old.view.path.clone()),
                new_path: new.as_ref().filter(|_| both_paths || side.view.side == Side::New)
                    .map(|new| new.view.path.clone()),
                change,
                package: placement.package.name.clone(),
                targets: Vec::new(),
                module_path: placement.module_path.clone(),
                name: side.name.as_ref().to_owned(),
            };
            grouped.entry((&placement.package, record)).or_default().extend(placement.target.iter().cloned());
        }
    }
    tests.extend(grouped.into_iter().map(|((_, record), targets)| TestChange { targets, ..record }));
}

fn different_known<T: Eq>(old: &Option<T>, new: &Option<T>) -> bool {
    old.as_ref().zip(new.as_ref()).is_some_and(|(old, new)| old != new)
}

/// Limits that concern the whole side of the file.
fn side_limits(
    view: &SideView<'_>,
    changed: &[usize],
    hunks: &[(u32, u32)],
    changed_text: &[ChangedText],
    limits: &mut Vec<Limit>,
) {
    let facts = view.facts;
    if !view.context.build_scripts.is_empty() {
        limits.push(view.limit(LimitCode::BuildScript));
    }
    if view.context.conditional_route() {
        limits.push(view.limit(LimitCode::ConditionalCompilation));
    }
    for gate in &facts.conditional_inner_attributes {
        if changed_text.iter().any(|change| {
            change.range.start < gate.scope.end && gate.scope.start < change.range.end
        }) {
            limits.push(view.limit(LimitCode::ConditionalCompilation).location(view.span(&gate.attribute)));
        }
    }
    // A trait `impl` whose header changed (trait, self type, generics,
    // bounds) changes which implementation a call through the trait runs.
    for header in facts.impl_headers.iter().filter(|header| header.trait_impl) {
        if changed_text.iter().any(|change| change.range.start < header.span.end && header.span.start < change.range.end) {
            limits.push(view.limit(LimitCode::TraitDispatch).location(view.span(&header.span)));
        }
    }
    let changed_decls = || changed.iter().map(|&index| &facts.decls[index]);
    // Visible items, and private ones a child module file can name, may be
    // used from other files, which a one-file analysis does not read.
    if changed_decls().any(|decl| decl.visible || facts.has_out_of_line_modules) {
        limits.push(view.limit(LimitCode::CrossFileReference));
    }
    for invocation in &facts.macros {
        let location = view.span(&invocation.span);
        if invocation.include {
            limits.push(view.limit(LimitCode::GeneratedCode).location(location));
        }
        let (start, end) = view.lines(&invocation.span);
        if hunks.iter().any(|&(hunk_start, hunk_end)| hunk_start <= end && hunk_end >= start) {
            limits.push(view.limit(LimitCode::MacroExpansion).location(location));
        }
    }
    let by_id: HashMap<&str, &Decl> = facts.decls.iter().map(|decl| (decl.id.as_str(), decl)).collect();
    for decl in changed_decls() {
        let origin = || view.endpoint(decl, false);
        let containers = || decl.container_ids.iter().filter_map(|id| by_id.get(id.as_str()));
        if decl.kind == "trait"
            || decl.containment.iter().any(|container| container.kind == "trait")
            || facts.dispatch_limited.contains(&decl.id)
        {
            limits.push(view.limit(LimitCode::TraitDispatch).origin(origin()));
        }
        if decl.kind == "macro" || facts.macro_limited.contains(&decl.id) {
            limits.push(view.limit(LimitCode::MacroExpansion).origin(origin()));
        }
        if decl.cfg || containers().any(|container| container.cfg) {
            limits.push(view.limit(LimitCode::ConditionalCompilation).origin(origin()));
        }
        let text = view.slice(&decl.declaration);
        if RUNTIME_INPUT_CALLS.iter().any(|call| text.contains(call)) {
            limits.push(view.limit(LimitCode::RuntimeInput).origin(origin()));
        }
    }
}

/// The effects of one changed declaration on its side: a `file_local`
/// relationship per in-file owner of a `Scoped` reference to it, a
/// `candidate` per owner of a name-only reference that may mean it, and
/// limits for name-only and unresolved references.
fn effects(view: &SideView<'_>, decl: &Decl, relationships: &mut Vec<Relationship>, limits: &mut Vec<Limit>) {
    let facts = view.facts;
    let by_id: HashMap<&str, &Decl> = facts.decls.iter().map(|decl| (decl.id.as_str(), decl)).collect();
    let from = view.endpoint(decl, true);
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    let (mut name_only, mut unresolved) = (false, false);
    let name = rust_identifier_key(&decl.simple_name);
    for occurrence in &facts.occurrences {
        let targets_decl = occurrence.target.as_deref() == Some(decl.id.as_str());
        let origin = match occurrence.confidence {
            Confidence::Scoped if targets_decl => Origin::FileLocal,
            Confidence::NameOnly if targets_decl || occurrence.candidates.contains(&decl.id) => {
                name_only = true;
                Origin::Candidate
            }
            Confidence::Unresolved if occurrence.target.is_none() && rust_identifier_key(&occurrence.target_name) == name => {
                unresolved = true;
                continue;
            }
            _ => continue,
        };
        // A reference from inside the declaration itself is not an effect
        // on something else.
        if decl.span.start <= occurrence.span.start && occurrence.span.end <= decl.span.end {
            continue;
        }
        let owner = occurrence.owner.as_deref().and_then(|id| by_id.get(id));
        let to = match owner {
            Some(owner) => view.endpoint(owner, true),
            None => Endpoint {
                location: Some(view.span(&occurrence.owner_span)),
                ..Endpoint::path(view.path.clone())
            },
        };
        // One record per affected owner and origin, evidenced by its first
        // reference.
        if !seen.insert((origin, to.clone())) {
            continue;
        }
        found.push(Relationship {
            origin,
            side: view.side,
            from: from.clone(),
            to,
            via: Vec::new(),
            conditional: None,
            evidence: Some(Evidence {
                confidence: Some(occurrence.confidence),
                occurrence: Some(view.span(&occurrence.span)),
                ..Evidence::default()
            }),
        });
    }
    if name_only {
        limits.push(view.limit(LimitCode::NameOnlyReference).origin(view.endpoint(decl, false)));
    }
    if unresolved {
        limits.push(view.limit(LimitCode::UnresolvedReference).origin(view.endpoint(decl, false)));
    }
    if found.len() > MAX_RELATIONSHIPS_PER_ORIGIN {
        found.sort();
        found.truncate(MAX_RELATIONSHIPS_PER_ORIGIN);
        limits.push(view.limit(LimitCode::AnalysisLimitReached).origin(view.endpoint(decl, false)));
    }
    relationships.extend(found);
}

/// One limit per identity: an old and a new limit that differ only by side
/// become one `both` limit.
fn merge_sides(limits: Vec<Limit>) -> Vec<Limit> {
    let mut by_identity: BTreeMap<Limit, BTreeSet<Option<SideOrBoth>>> = BTreeMap::new();
    for mut limit in limits {
        let side = limit.side.take();
        by_identity.entry(limit).or_default().insert(side);
    }
    let mut merged = Vec::new();
    for (limit, sides) in by_identity {
        let both = sides.contains(&Some(SideOrBoth::Old)) && sides.contains(&Some(SideOrBoth::New));
        for side in sides {
            if both && matches!(side, Some(SideOrBoth::Old | SideOrBoth::New)) {
                continue;
            }
            merged.push(Limit { side, ..limit.clone() });
        }
        if both {
            merged.push(Limit { side: Some(SideOrBoth::Both), ..limit });
        }
    }
    merged
}
