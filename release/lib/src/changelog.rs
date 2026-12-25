//! Locate the accepted release entry in a committed Markdown changelog.

use std::ops::Range;

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};
use semver::Version;
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct Section {
    pub heading_start: usize,
    pub heading_end: usize,
    pub body_start: usize,
    pub body_end: usize,
}

fn headings(input: &str) -> Vec<Range<usize>> {
    let mut depth = 0;
    let mut start = 0;
    let mut headings = Vec::new();
    for (event, range) in Parser::new(input).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if depth == 0 && matches!(tag, Tag::Heading { level: HeadingLevel::H2, .. }) {
                    start = range.start;
                }
                depth += 1;
            }
            Event::End(tag) => {
                depth -= 1;
                if depth == 0 && tag == TagEnd::Heading(HeadingLevel::H2) {
                    headings.push(start..range.end);
                }
            }
            _ => {}
        }
    }
    headings
}

fn heading_label(heading: &str) -> &str {
    let heading = heading.trim().trim_start_matches('#').trim();
    if let Some(bracketed) = heading.strip_prefix('[') {
        return bracketed.split_once(']').map_or("", |(label, _)| label);
    }
    heading.split_whitespace().next().unwrap_or("")
}

pub fn release_section(input: &str, version: &Version) -> Result<Section, &'static str> {
    let headings = headings(input);
    let version = version.to_string();
    let start = usize::from(headings.first().is_some_and(|range| {
        heading_label(&input[range.clone()]).eq_ignore_ascii_case("Unreleased")
    }));
    let heading = headings.get(start).ok_or("missing release heading")?;
    if heading_label(&input[heading.clone()]) != version {
        return Err("first release heading does not name the accepted version");
    }
    if headings.iter().skip(start + 1).any(|range| heading_label(&input[range.clone()]) == version) {
        return Err("duplicate release heading");
    }
    Ok(Section {
        heading_start: heading.start,
        heading_end: heading.end,
        body_start: heading.end,
        body_end: headings.get(start + 1).map_or(input.len(), |next| next.start),
    })
}

pub(crate) fn verify(before: Option<&str>, after: &str, version: &Version) -> Result<(), &'static str> {
    let parsed = Parser::new_ext(after, Options::empty());
    let definition = parsed.reference_definitions().get(&version.to_string()).map(|entry| entry.span.clone());
    let section = release_section(after, version)?;
    if before.is_none() {
        return if headings(after).iter().any(|range| range.start >= section.body_end) {
            Err("first changelog contains another release section")
        } else {
            Ok(())
        };
    }
    let before = before.expect("existing changelog");
    let previous = Parser::new(before);
    let prior_defs = previous.reference_definitions();
    let next_defs = parsed.reference_definitions();
    let new_label = version.to_string();
    if prior_defs.get(&new_label).is_some()
        || next_defs.iter().any(|(name, def)| name != new_label
            && prior_defs.get(name).is_none_or(|old| old.dest != def.dest || old.title != def.title))
        || prior_defs.iter().any(|(name, _)| next_defs.get(name).is_none())
    {
        return Err("reference definitions outside the version's comparison link changed");
    }
    if headings(before).iter().any(|range| heading_label(&before[range.clone()]) == version.to_string()) {
        return Err("release heading already existed");
    }
    let mut bytes = after.to_owned();
    let mut end = section.body_end;
    let mut appended_definition = false;
    if let Some(definition) = definition.filter(|range| range.start >= section.body_end) {
        appended_definition = after[definition.end..].trim().is_empty();
        bytes.replace_range(definition, "");
        end = end.min(bytes.len());
    }
    // The last release section can include trailing definitions that predate it.
    // Keep the exact old suffix when release-plz inserted a section above it.
    let prefix = trim_blank_end(&bytes[..section.heading_start]);
    let Some(tail) = before.strip_prefix(prefix) else {
        return Err("changelog text changed before the new release section");
    };
    let old_suffix = trim_blank_start(tail);
    if end == after.len() && !old_suffix.is_empty() && bytes.ends_with(old_suffix) {
        end = bytes.len() - old_suffix.len();
    }
    let new_suffix = trim_blank_start(&bytes[end..]);
    if new_suffix == old_suffix
        || appended_definition && trim_blank_end(new_suffix) == trim_blank_end(old_suffix)
    {
        return Ok(());
    }
    Err("changelog text changed outside the new release section")
}

fn trim_blank_start(input: &str) -> &str {
    let mut remaining = input;
    while let Some((line, tail)) = remaining.split_once('\n') {
        if !line.trim().is_empty() {
            break;
        }
        remaining = tail;
    }
    remaining
}

fn trim_blank_end(input: &str) -> &str {
    let mut end = input.len();
    for line in input.split_inclusive('\n').rev() {
        if !line.trim().is_empty() {
            break;
        }
        end -= line.len();
    }
    &input[..end]
}
