//! Parsed reads of the retired sequence globals, with presence-based escape
//! for ordinary document properties (including an authored or supplied null).
//!
//! The reads are Darkmatter's ([`static_access_reads`]); this module only
//! matches their roots against [`RETIRED_SEQUENCE_NAMES`].

use std::path::Path;

use darkmatter::markdown::compose::expression::{
    Expr, ExpressionFinder, parse, static_access_reads,
};
use serde_json::Value;

use super::{AuthoredDocument, super::LifecycleConfig};
use crate::composition::error::{CompositionError, SequenceSite};

/// Section 7's retired roots and their replacements. Member-specific `state`
/// replacements are resolved from the parsed path.
pub const RETIRED_SEQUENCE_NAMES: &[(&str, &str)] = &[
    ("state", "seq"), ("previous", "seq.previous"),
    ("previous_state", "seq.previous"), ("next", "seq.next"),
    ("next_state", "seq.next"), ("outputs", "seq.outputs"),
    ("sequence_id", "seq.run_id"), ("step", "seq.index"),
    ("total_steps", "seq.count"), ("is_first", "seq.is_first"),
    ("is_last", "seq.is_last"),
];

/// Which [`RETIRED_SEQUENCE_NAMES`] `values` declares, one bit per name in
/// that order: the only part of a `supplied` overlay the retired-read checks
/// read, so a check that passed under one set passes under it again.
pub fn retired_names_present(values: &serde_json::Map<String, Value>) -> u16 {
    RETIRED_SEQUENCE_NAMES.iter().enumerate()
        .filter(|(_, (name, _))| values.contains_key(*name))
        .fold(0, |present, (bit, _)| present | (1 << bit))
}

/// Retired sequence reads whose root `declared` does not claim, in source
/// order. A string selector extends its path like a member, which matters
/// for `state['sequence_id']`; a numeric or computed index ends it.
fn reads(expr: &Expr, declared: &impl Fn(&str) -> bool) -> impl Iterator<Item = (String, String)> {
    static_access_reads(expr).into_iter().filter_map(|access| {
        let path = access.static_path();
        let (root, suffix) = path.split_once('.').unwrap_or((&path, ""));
        if declared(root) { return None; }
        let (_, replacement) = RETIRED_SEQUENCE_NAMES.iter().find(|(old, _)| *old == root)?;
        let replacement = if root == "state" && suffix == "sequence_id" {
            "seq.run_id".to_string()
        } else if suffix.is_empty() { replacement.to_string() }
        else { format!("{replacement}.{suffix}") };
        Some((path, replacement))
    })
}

fn text_reads(text: &str, declared: &impl Fn(&str) -> bool) -> impl Iterator<Item = (String, String)> {
    ExpressionFinder::find_all_plain(text).into_iter().flat_map(|span| {
        parse(span.expression.trim()).ok().into_iter().flat_map(|expr| reads(&expr, declared).collect::<Vec<_>>())
    })
}

fn removed_read(source: &Path, path: String, site: SequenceSite, (removed, replacement): (String, String)) -> CompositionError {
    CompositionError::RemovedGrammar {
        source_path: source.to_path_buf(), path, removed,
        replacement: format!("use `{replacement}`"),
        spelling: Box::new(crate::composition::error::RemovedSpelling::Renamed { replacement }),
        site: Some(Box::new(site)),
    }
}

/// Reject retired roots in `lifecycle`'s events alone: the part of
/// [`reject_removed_sequence_reads`] that reads `frontmatter` only for which
/// names it declares, so a caller that has already checked the document's
/// frontmatter does not scan it again.
///
/// # Errors
/// Returns `RemovedGrammar` with the authored surface and replacement.
pub fn reject_removed_lifecycle_reads(
    source: &Path,
    frontmatter: &Value,
    supplied: Option<&Value>,
    lifecycle: &LifecycleConfig,
) -> Result<(), CompositionError> {
    visit_lifecycle_reads(source, frontmatter, supplied, lifecycle, &mut Err)
}

fn visit_lifecycle_reads(
    source: &Path,
    frontmatter: &Value,
    supplied: Option<&Value>,
    lifecycle: &LifecycleConfig,
    report: &mut impl FnMut(CompositionError) -> Result<(), CompositionError>,
) -> Result<(), CompositionError> {
    let declared = |key: &str| frontmatter.get(key).is_some()
        || supplied.is_some_and(|values| values.get(key).is_some());
    use darkmatter::lifecycle::{AuthoredSegment, LifecycleSourceMap};
    let mut sources = None;
    for signal in super::super::LifecycleSignal::ALL {
        let mut result = Ok(());
        darkmatter::lifecycle::walk_stack(lifecycle.stack(signal), &mut |path, surface| {
            if result.is_err() {
                return;
            }
            let mut emit = |found| {
                let property = path.to_string();
                // The walker includes implicit operand names for scalar
                // shorthand. Use the scalar the parser actually read.
                let source_map = sources.get_or_insert_with(|| LifecycleSourceMap::from_frontmatter(frontmatter));
                let authored = source_map.location(path).map(|segments| {
                    let mut authored = String::new();
                    for segment in segments {
                        match segment {
                            AuthoredSegment::Key(key) => {
                                if !authored.is_empty() {
                                    authored.push('.');
                                }
                                authored.push_str(key);
                            }
                            AuthoredSegment::Index(index) => authored.push_str(&format!("[{index}]")),
                        }
                    }
                    authored
                });
                let site = SequenceSite::at(source, authored.as_deref().unwrap_or(""));
                report(removed_read(source, property, site, found))
            };
            result = match surface.expr {
                Expr::StringLiteral(text) if !surface.is_expression() => text_reads(text, &declared).try_for_each(emit),
                expr => reads(expr, &declared).try_for_each(&mut emit),
            };
        });
        result?;
    }
    Ok(())
}

/// Reject retired roots on all authored expression surfaces before effects.
/// `supplied` is the reading document's caller/property overlay, not generated
/// sequence state. Presence, rather than truthiness, preserves authored data.
///
/// # Errors
/// Returns `RemovedGrammar` with the first authored surface and replacement.
pub fn reject_removed_sequence_reads(
    source: &Path,
    document: AuthoredDocument<'_>,
    supplied: Option<&Value>,
    lifecycle: Option<&LifecycleConfig>,
) -> Result<(), CompositionError> {
    visit_sequence_reads(source, document, supplied, lifecycle, &mut Err)
}

/// Every independently provable retired read, using the same order and
/// applicability as the launch barrier.
pub(crate) fn removed_sequence_reads(
    source: &Path,
    document: AuthoredDocument<'_>,
    supplied: Option<&Value>,
    lifecycle: Option<&LifecycleConfig>,
) -> Vec<CompositionError> {
    let mut failures = Vec::new();
    let _ = visit_sequence_reads(source, document, supplied, lifecycle, &mut |error| {
        failures.push(error);
        Ok(())
    });
    failures
}

fn visit_sequence_reads(
    source: &Path,
    document: AuthoredDocument<'_>,
    supplied: Option<&Value>,
    lifecycle: Option<&LifecycleConfig>,
    report: &mut impl FnMut(CompositionError) -> Result<(), CompositionError>,
) -> Result<(), CompositionError> {
    let declared = |key: &str| document.frontmatter.get(key).is_some()
        || supplied.is_some_and(|values| values.get(key).is_some());
    fn strings(
        source: &Path, value: &Value, property: String, declared: &impl Fn(&str) -> bool,
        report: &mut impl FnMut(CompositionError) -> Result<(), CompositionError>,
    ) -> Result<(), CompositionError> {
        match value {
            Value::String(text) => text_reads(text, declared).try_for_each(|found| {
                let site = SequenceSite::at(source, &property);
                report(removed_read(source, format!("frontmatter.{property}"), site, found))
            }),
            Value::Array(items) => {
                for (i, item) in items.iter().enumerate() {
                    strings(source, item, format!("{property}[{i}]"), declared, report)?;
                }
                Ok(())
            }
            Value::Object(map) => {
                for (key, item) in map {
                    let child = if property.is_empty() { key.clone() } else { format!("{property}.{key}") };
                    strings(source, item, child, declared, report)?;
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }
    strings(source, document.frontmatter, String::new(), &declared, report)?;
    for condition in ["while", "until"] {
        if let Some(text) = document.frontmatter.get("loop").and_then(|v| v.get(condition)).and_then(Value::as_str)
            && let Ok(expr) = parse(text)
        {
            let property = format!("loop.{condition}");
            for found in reads(&expr, &declared) {
                report(removed_read(source, property.clone(), SequenceSite::at(source, &property), found))?;
            }
        }
    }
    if let Some(lifecycle) = lifecycle {
        visit_lifecycle_reads(source, document.frontmatter, supplied, lifecycle, report)?;
    }
    if document.body.contains("::") {
        let context = biscuit_terminal::errors::SourceContext::new(
            source.to_path_buf(), source.to_path_buf(), document.body.to_string());
        let mut inspect_condition = |line: usize, condition: &str| -> Result<(), CompositionError> {
            if let Ok(expr) = parse(condition) {
                let line = line + document.body_line_offset;
                for found in reads(&expr, &declared) {
                    let site = SequenceSite::file(source).at_position(line, 1);
                    report(removed_read(source, format!("body:{line}.when"), site, found))?;
                }
            }
            Ok(())
        };
        if let Ok(directives) = darkmatter::markdown::compose::transclusion::parse_directives(document.body, context.clone()) {
            for directive in directives {
                if let Some(condition) = directive.options.when_expr {
                    inspect_condition(directive.line, &condition)?;
                }
            }
        }
        fn page_conditions<'a>(
            regions: &'a [darkmatter::markdown::compose::page_blocks::PageBlockRegion],
            conditions: &mut Vec<(usize, &'a str)>,
        ) {
            for region in regions {
                if let Some(condition) = &region.options.when_expr { conditions.push((region.start_line, condition)); }
                page_conditions(&region.children, conditions);
            }
        }
        if let Ok(regions) = darkmatter::markdown::compose::page_blocks::parser::parse_page_blocks(document.body, context) {
            let mut conditions = Vec::new();
            page_conditions(&regions, &mut conditions);
            for (line, condition) in conditions {
                inspect_condition(line, condition)?;
            }
        }
    }
    let spans = if document.frontmatter.get("interpolate_code_blocks").and_then(Value::as_bool) == Some(true) {
        ExpressionFinder::find_all_plain(document.body)
    } else { ExpressionFinder::new(document.body).find_all() };
    for span in spans {
        if let Ok(expr) = parse(span.expression.trim()) {
            for found in reads(&expr, &declared) {
                let (line, column) = biscuit_file::source_position(document.body, span.start).expect("expression boundary");
                let line = line + document.body_line_offset;
                let site = SequenceSite::file(source).at_position(line, column);
                report(removed_read(source, format!("body:{line}"), site, found))?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
