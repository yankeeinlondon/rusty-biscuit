//! Substrate diagnostics: the context-build failure, broken links, missing
//! anchors, and duplicate heading slugs.
//!
//! These are the tier-2 (post-index) graph diagnostics of the Phase-4 pipeline;
//! they range against the current document's concrete spans (via its source
//! map), never against message text. Duplicate-slug diagnostics carry
//! `relatedInformation` pointing at the colliding twins.

use lsp_types::{
    Diagnostic, DiagnosticRelatedInformation, DiagnosticSeverity, Location, NumberOrString, Range,
};

use super::DocumentContext;
use crate::context::{ContextFailure, resolution_failure_data};
use crate::diagnostics::codes::{code, source};
use crate::graph::LinkDiagnostic;
use darkmatter::markdown::generate_heading_slug;

/// All substrate diagnostics for the current document.
pub fn diagnostics(ctx: &DocumentContext) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    if let Some(failure) = ctx.resolution.failure() {
        out.push(context_failure_diagnostic(failure));
    }
    let Some(doc_id) = ctx.doc_id else {
        return out;
    };
    link_diagnostics(ctx, doc_id, &mut out);
    duplicate_heading_diagnostics(ctx, doc_id, &mut out);
    out
}

/// The one diagnostic a document without a file-resolution context gets,
/// at line 0, column 0, in place of every reference it cannot resolve.
fn context_failure_diagnostic(failure: &ContextFailure) -> Diagnostic {
    Diagnostic {
        range: Range::default(),
        severity: Some(DiagnosticSeverity::ERROR),
        code: Some(NumberOrString::String(code::CONTEXT_BUILD_FAILURE.to_string())),
        source: Some(source::CONTEXT.to_string()),
        message: format!(
            "file references are not resolved in this document ({:?}): {failure}",
            failure.resolution_failure()
        ),
        data: Some(resolution_failure_data(failure.resolution_failure())),
        ..Default::default()
    }
}

/// Broken relative paths and missing anchors.
fn link_diagnostics(ctx: &DocumentContext, doc_id: crate::graph::DocumentId, out: &mut Vec<Diagnostic>) {
    for (_, node) in ctx.graph.links(doc_id) {
        let Some(link) = node.as_link() else {
            continue;
        };
        // A declared schema type is not Markdown, even when its syntax resembles an autolink.
        if ctx.overlay.is_some_and(|overlay| {
            crate::overlay::schema::standalone_semantic_region_covers(&overlay.schema_authoring, node.span.start)
                || overlay.yaml_contract_covers(node.span.start)
        }) { continue; }
        let Some(kind) = ctx.graph.diagnose_unresolved(doc_id, &link.target, ctx.file_context())
        else {
            continue;
        };
        let Some(range) = ctx.source_map.byte_range_to_lsp(node.span.clone()) else {
            continue;
        };
        let (code_value, message, data) = match kind {
            LinkDiagnostic::BrokenPath { failure } => (
                code::BROKEN_PATH,
                darkmatter::markdown::errors::with_glob_hint(
                    format!("broken link: no document matches `{}`", link.raw_target),
                    failure,
                    &link.raw_target,
                ),
                Some(resolution_failure_data(failure)),
            ),
            LinkDiagnostic::MissingAnchor => (
                code::MISSING_ANCHOR,
                format!("missing anchor: `{}` has no matching heading", link.raw_target),
                None,
            ),
        };
        let classification = match kind {
            LinkDiagnostic::BrokenPath { failure: biscuit_file::ResolutionFailure::InvalidReference | biscuit_file::ResolutionFailure::MissingContext } => "link/malformed",
            LinkDiagnostic::BrokenPath { failure: biscuit_file::ResolutionFailure::Io } => "system/file/not-readable",
            LinkDiagnostic::BrokenPath { failure: biscuit_file::ResolutionFailure::NoMatch } => "link/missing-file",
            LinkDiagnostic::BrokenPath { failure: biscuit_file::ResolutionFailure::UnsupportedRemote } => "link/malformed-url",
            LinkDiagnostic::MissingAnchor => "link/missing-anchor",
        };
        let found = Diagnostic {
            range,
            severity: Some(DiagnosticSeverity::WARNING),
            code: Some(NumberOrString::String(code_value.to_string())),
            source: Some(source::LINKS.to_string()),
            message,
            data,
            ..Default::default()
        };
        // A `link/*` template words the verdict from its token; an
        // unreadable target's family still reads the sentence.
        let reason = match kind {
            _ if !classification.starts_with("link/") => serde_json::Value::from(found.message.clone()),
            LinkDiagnostic::BrokenPath { .. } => "broken_path".into(),
            LinkDiagnostic::MissingAnchor => "missing_anchor".into(),
        };
        let mut detail = serde_json::json!({
            "reason": reason, "reference": link.raw_target,
        });
        if let LinkDiagnostic::BrokenPath { failure } = kind {
            detail["failure"] = darkmatter::markdown::errors::resolution_failure_name(failure).into();
            if classification.starts_with("link/") && failure.glob_hint(&link.raw_target).is_some() {
                detail["literal_glob"] = true.into();
            }
        }
        out.push(crate::diagnostics::document_events::attach(ctx, found, classification, detail));
    }
}

/// Headings whose visible text generates the same GitHub anchor slug.
fn duplicate_heading_diagnostics(
    ctx: &DocumentContext,
    doc_id: crate::graph::DocumentId,
    out: &mut Vec<Diagnostic>,
) {
    // Group heading occurrences (range + base slug) by base slug.
    let mut occurrences: Vec<(String, String, lsp_types::Range)> = Vec::new();
    for (_, node) in ctx.graph.headings(doc_id) {
        if let Some(heading) = node.as_heading()
            && let Some(range) = ctx.source_map.byte_range_to_lsp(heading.title_span.clone())
        {
            occurrences.push((heading.title.clone(), generate_heading_slug(&heading.title), range));
        }
    }

    for index in 0..occurrences.len() {
        let (heading, slug, range) = &occurrences[index];
        let twins: Vec<&lsp_types::Range> = occurrences
            .iter()
            .enumerate()
            .filter(|(other, (_, other_slug, _))| *other != index && other_slug == slug)
            .map(|(_, (_, _, other_range))| other_range)
            .collect();
        if twins.is_empty() {
            continue;
        }
        let related = twins
            .into_iter()
            .map(|twin| DiagnosticRelatedInformation {
                location: Location::new(ctx.uri.clone(), *twin),
                message: "conflicting heading".to_string(),
            })
            .collect();
        let found = Diagnostic {
            range: *range,
            severity: Some(DiagnosticSeverity::WARNING),
            code: Some(NumberOrString::String(code::DUPLICATE_HEADING.to_string())),
            source: Some(source::LINKS.to_string()),
            message: format!("duplicate heading slug `{slug}`: anchors are disambiguated `-1`, `-2`, …"),
            related_information: Some(related),
            ..Default::default()
        };
        out.push(crate::diagnostics::document_events::attach(ctx, found, "heading/conflict", serde_json::json!({
            "reason": "duplicate_slug", "name": heading, "slug": slug,
        })));
    }
}
