//! The passive verdict of a document the registered `claudine` host runs as
//! an agent prompt ([`HostView::prompt_mode`](crate::overlay::hosts::HostView::prompt_mode)).
//!
//! A required property that is not `eager` is due when the provider's
//! completion check runs, not at launch, so its absence is never a generic
//! missing-property diagnostic here. The shared passive validator
//! ([`validate_passive_prompt`]) judges the launch view, which the
//! frontmatter pass reads in place of the generic verdict, and reports each
//! completion concern as an `output/required-property` warning placed at the
//! property's authored `$schema` declaration.

use std::collections::BTreeSet;
use std::sync::Arc;

use darkmatter::lifecycle::LifecycleConfig;
use darkmatter::lifecycle::prompt_completion::{
    PassivePromptReport, PromptMode, REQUIRED_PROPERTY_CODE, ReferencedDeclaration, RequiredPropertyCertainty,
    RequiredPropertyFinding, validate_passive_prompt,
};
use lsp_types::{Diagnostic, DiagnosticRelatedInformation, DiagnosticSeverity, Location, Range};
use simplified_schema::PositionMap;

use super::codes::source;
use super::document_events;
use super::frontmatter::{diagnostic, zero_range};
use crate::overlay::event_views::LifecycleHost;
use crate::overlay::{FrontmatterAst, SchemaBundle};
use crate::providers::DocumentContext;
use crate::source_map::SourceMap;
use crate::workspace::file_path_to_uri;

/// The passive verdict of `bundle`'s stored frontmatter as a `mode` prompt
/// whose lifecycle `lifecycle` parses. `None` when the launch projection
/// cannot be assembled, so the caller keeps the generic verdict.
///
/// A lifecycle that does not parse (its own diagnostics report why) proves
/// nothing about later writes, so every finding is only possible.
pub(super) fn passive_report(
    ctx: &DocumentContext,
    bundle: &SchemaBundle,
    lifecycle: &LifecycleHost,
    mode: PromptMode,
) -> Option<PassivePromptReport> {
    let stored = &bundle.frontmatter_json;
    let authored: BTreeSet<String> = stored.as_object()?.keys().cloned().collect();
    let (config, parsed) = match lifecycle.parse_lifecycle(stored, ctx.path) {
        Ok(config) => (config, true),
        Err(_) => (LifecycleConfig::default(), false),
    };
    let mut report =
        validate_passive_prompt(&bundle.effective, stored, &authored, &PositionMap::new(), &config, mode).ok()?;
    if !parsed {
        for finding in &mut report.findings {
            finding.detail.certainty = RequiredPropertyCertainty::Possible;
        }
    }
    Some(report)
}

/// One `output/required-property` diagnostic per finding, at the property's
/// declaration in the open document.
pub(super) fn diagnostics(
    ctx: &DocumentContext,
    ast: &FrontmatterAst,
    bundle: &SchemaBundle,
    findings: &[RequiredPropertyFinding],
    out: &mut Vec<Diagnostic>,
) {
    for finding in findings {
        let Some((range, related)) = declaration_site(ctx, ast, bundle, finding) else {
            continue;
        };
        let severity = match finding.severity {
            darkmatter::findings::Severity::Error => DiagnosticSeverity::ERROR,
            darkmatter::findings::Severity::Warning => DiagnosticSeverity::WARNING,
            darkmatter::findings::Severity::Info => DiagnosticSeverity::INFORMATION,
        };
        let message = finding.diagnostic(None).message;
        let mut found = diagnostic(range, severity, source::SCHEMA, REQUIRED_PROPERTY_CODE, message);
        found.related_information = related;
        out.push(document_events::project(ctx, found, |record| finding.classify(record)));
    }
}

/// Where `finding`'s property is declared: its key under the document's
/// inline `$schema` (the supporting alternative's, in a root union); the
/// `$schema` reference (the alternative's own entry, in a sequence), related
/// to the declaration in the referenced file; else the frontmatter mapping,
/// related to the declaring file when one is known.
fn declaration_site(
    ctx: &DocumentContext,
    ast: &FrontmatterAst,
    bundle: &SchemaBundle,
    finding: &RequiredPropertyFinding,
) -> Option<(Range, Option<Vec<DiagnosticRelatedInformation>>)> {
    let property = finding.property();
    let origin = finding.origin.as_ref().or_else(|| bundle.effective.origins.get(property));
    let schema = ast.schema_entry();
    let schema_span = || schema.map_or_else(|| ast.root_span(), |entry| entry.value_span.clone());
    let (span, related) = match &finding.declaration {
        Some(site) => {
            let span = ast
                .entry_by_pointer(&site.pointer())
                .map(|entry| match site.referenced {
                    // The reference string itself.
                    Some(_) => entry.value_span.clone(),
                    None => entry.key_span.clone().unwrap_or_else(|| entry.value_span.clone()),
                })
                .unwrap_or_else(schema_span);
            let related = site.referenced.as_ref().and_then(|referenced| referenced_declaration(ctx, referenced));
            (span, related.map(|related| vec![related]))
        }
        None => {
            let related = origin.and_then(|origin| origin.file()).and_then(|file| {
                Some(DiagnosticRelatedInformation {
                    location: Location::new(file_path_to_uri(file)?, zero_range()),
                    message: declared_here(property),
                })
            });
            (ast.root_span(), related.map(|related| vec![related]))
        }
    };
    Some((ctx.source_map.byte_range_to_lsp(span)?, related))
}

/// The declaration `referenced` names in its schema file: the property's
/// key there (in the declaring root-union arm), else the file's top when the
/// file no longer declares it. Reads the file the effective schema was
/// assembled from; a change to it renews the schema and so this pass.
fn referenced_declaration(ctx: &DocumentContext, referenced: &ReferencedDeclaration) -> Option<DiagnosticRelatedInformation> {
    let uri = file_path_to_uri(&referenced.file)?;
    let located = crate::work_counters::read_to_string(&referenced.file).ok().and_then(|text| {
        let span = referenced.locate(&text)?;
        SourceMap::new(uri.clone(), 0, ctx.source_map.encoding(), Arc::from(text)).byte_range_to_lsp(span)
    });
    Some(DiagnosticRelatedInformation {
        location: Location::new(uri, located.unwrap_or_else(zero_range)),
        message: declared_here(&referenced.property),
    })
}

fn declared_here(property: &str) -> String {
    format!("`{property}` is declared here")
}
