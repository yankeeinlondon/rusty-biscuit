//! Where a `prologue:`/`epilogue:` value came from: the one accessor every
//! finding about a section value reads.
//!
//! Composition records the winner of each top-level key where it chooses it
//! (`prepare_frontmatter_for_compose` and the setter plan, onto the prepared
//! [`Markdown`]). A section value is then either the document's own, located
//! at its authored leaf, or a supplier's, which is never located at the
//! document's displaced value: it points at the supplier's own proven
//! position, or names the document's file alone and the supplier.
//!
//! The text locator ([`frontmatter_value_range`]) is private to this module,
//! so no reader can find "where key K is in the text" without first asking
//! who supplied the value. A source guard
//! (`lib/tests/l1/section_site_guard.rs`) pins the callers of the accessors.

use std::ops::Range;

use crate::markdown::Markdown;
use crate::markdown::compose::Supplier;
use crate::markdown::types::AuthoredSpan;

use super::types::{InclusionSite, file_of};

/// Who wrote one section slot's current value.
#[derive(Debug)]
pub(crate) enum SectionOrigin<'m> {
    /// The document wrote it: its byte range in the text it was located in,
    /// when that is proven.
    Document(Option<Range<usize>>),
    /// A supplier won the key; the document's own value was displaced.
    Supplied(&'m Supplier),
}

/// Where `document`'s `key` value, entry `index` of a list (ignored for a
/// scalar), reading `expected`, came from, located in `text` (the text the
/// document's frontmatter was loaded from) when the document wrote it.
///
/// `document` is the prepared copy: its frontmatter is the effective one and
/// carries the winners.
pub(crate) fn section_origin<'m>(
    document: &'m Markdown,
    text: Option<&str>,
    key: &str,
    index: usize,
    expected: &str,
) -> SectionOrigin<'m> {
    if let Some(supplier) = document.value_supplier(key) {
        return SectionOrigin::Supplied(supplier);
    }
    let in_list = document.frontmatter().as_map().get(key).is_some_and(serde_json::Value::is_array);
    SectionOrigin::Document(text.and_then(|text| frontmatter_value_range(text, key, in_list.then_some(index), expected)))
}

impl InclusionSite {
    /// The site of `document`'s `key` value reading `value`, entry `index` of
    /// a list: its authored leaf when the document wrote it and the position
    /// is proven, the supplier's proven position or the file alone when a
    /// supplier won the key, and `None` for a document with no file. A
    /// generated document's frontmatter is located in the file that wrote it
    /// ([`Markdown::with_frontmatter_authored_in`]).
    pub(crate) fn of_section_value(document: &Markdown, key: &str, index: usize, value: &str) -> Option<Self> {
        let origin = document.frontmatter_origin();
        let file = file_of(document).or_else(|| origin.map(|origin| origin.file.clone()))?;
        let text = document
            .loaded_source()
            .map(|loaded| &loaded.text)
            .or_else(|| origin.filter(|origin| origin.file == file).map(|origin| &origin.text));
        let construct = crate::findings::SectionKey::named(key).map(crate::findings::AuthoredConstruct::section);
        Some(match section_origin(document, text.map(|text| &**text), key, index, value) {
            SectionOrigin::Document(range) => {
                let authored = range.and_then(|range| AuthoredSpan::locate(text?, range));
                let site = Self::of_section(file, authored, construct, None);
                match text {
                    Some(text) => site.with_authored_text(text),
                    None => site,
                }
            }
            SectionOrigin::Supplied(supplier) => {
                let (at, span) = match supplier.at() {
                    Some((at, span)) => (at.to_path_buf(), Some(span.clone())),
                    None => (file.clone(), None),
                };
                Self::of_section(at, span, construct, Some(supplier.clone())).filling(file)
            }
        })
    }
}

/// The supplier of `document`'s `key` when one won it, for a section shape
/// refusal: such a refusal names no line of the document.
pub(crate) fn section_supplier<'m>(document: &'m Markdown, key: &str) -> Option<&'m Supplier> {
    document.value_supplier(key)
}

/// The byte range of a `prologue:`/`epilogue:` value reading `expected`
/// (`index` for one item of a list) in the loaded document `text`; `None`
/// when it cannot be proven. A leaf is located within its own property, so a
/// construct elsewhere the whole-frontmatter locator cannot read does not cost
/// it its place.
///
/// Private: it answers "where is key K in this text", which is only the
/// value's position when the document won the key ([`section_origin`]).
fn frontmatter_value_range(text: &str, key: &str, index: Option<usize>, expected: &str) -> Option<Range<usize>> {
    use crate::markdown::hash::{FrontmatterPathSegment, locate_frontmatter_leaves, locate_frontmatter_value_range};
    let mut path = vec![FrontmatterPathSegment::Key(key.to_string())];
    path.extend(index.map(FrontmatterPathSegment::Index));
    match locate_frontmatter_leaves(text, std::slice::from_ref(&path)) {
        Ok(mut leaves) => Some(leaves.pop()?.range),
        Err(_) => locate_frontmatter_value_range(text, key, index, expected),
    }
}
