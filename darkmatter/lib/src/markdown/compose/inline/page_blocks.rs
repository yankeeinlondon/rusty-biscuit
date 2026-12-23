//! Page-blocks compose stage (conditional content regions).

use std::ops::Range;

use super::super::super::Markdown;
use super::super::super::types::MarkdownResult;
use super::super::context::effective_state as state;
use super::super::body_origin::BodyProvenance;
use super::super::page_blocks;
use super::super::shell_expansion;
use super::super::context::report::CandidateLocus;
use super::super::{ComposeReport, ComposeWarning, EffectiveState};
use super::super::pipeline::{FinalVerdict, ReportWatch};
use super::super::schema_validation::PreparedSchemas;
use super::super::member_sites::BodyMembers;
use super::super::site_scope::authored_opener;
use tracing::debug;

/// Runs page blocks (conditional content regions) and carries `body` past
/// the regions they remove. A marker line that holds data is not a marker.
pub(crate) fn run_stage(
    markdown: &mut Markdown,
    state: &EffectiveState,
    options: &crate::markdown::compose::ComposeRequest,
    runtime: &shell_expansion::types::PipelineRuntime,
    report: &mut ComposeReport,
    body: &mut BodyProvenance,
    schemas: &PreparedSchemas,
) -> MarkdownResult<()> {
    if super::collection_blocks::owns_page_blocks(markdown, options, body) {
        return Ok(());
    }
    debug!("compose: running page blocks");
    let mut watch = ReportWatch::new(report, options, FinalVerdict { markdown, state, schemas });
    let source = markdown.source_context_for_errors();
    body.data.ensure_describes(markdown.content())?;
    let regions = page_blocks::parser::parse_page_blocks_in(markdown.content(), Some(&body.data), source.clone())
        .map_err(|error| {
            let origin = body.origin.as_ref().filter(|origin| origin.describes(markdown.content()));
            error.at_authored_lines(markdown, origin, Some(&body.data))
        })?;
    if regions.is_empty() {
        return Ok(());
    }

    let origin = body.origin.as_ref().filter(|origin| origin.describes(markdown.content()));
    for region in &regions {
        warn_unknown_options(region, report, &|span| crate::markdown::compose::site_scope::authored_opener(markdown, origin, span));
    }

    let lookup = state::ResolvingLookup::new(
        state,
        options.expression_resolution_context(&runtime.remote_fetch),
    );
    let recorded = report.unknown_root_candidates.len();
    // A blocking finding stops before the next condition runs: a condition
    // may compose nested content.
    let mut stopped = None;
    let mut stop = |report: &ComposeReport| match watch.as_mut().map(|watch| watch.check(report)) {
        Some(Err(error)) => {
            stopped = Some(error);
            true
        }
        _ => false,
    };
    let origin = body.origin.as_ref().filter(|origin| origin.describes(markdown.content()));
    let members = BodyMembers::new(&report.member_candidates, origin, options);
    let rendered = page_blocks::engine::render_page_blocks_with_edits(
        markdown.content(),
        &regions,
        &lookup,
        report,
        source,
        &|span| authored_opener(markdown, origin, span),
        members.as_ref(),
        crate::markdown::compose::conditions::AuthoredGuards::new(markdown, origin, body.authored.as_ref(), options),
        &mut stop,
    )?;
    let Some(page_blocks::engine::RenderedBlocks { output: rendered, edits, unchecked }) = rendered else {
        return Err(stopped.expect("the stop recorded its error"));
    };
    prove_excluded_body(report, body, markdown.content(), &rendered, regions.iter().map(|region| &region.span));
    report.unknown_root_candidates.relocate_from(recorded, |locus| match locus {
        CandidateLocus::BodyLine(line) => {
            super::super::unknown_identifiers::directive_locus(markdown, *line)
        }
        other => other.clone(),
    });
    body.advance(markdown.content(), &edits, &rendered)?;
    debug_assert!(body.unchecked.is_empty(), "page blocks are decided once");
    body.unchecked = super::super::body_origin::ranges_after_edits(&unchecked, &edits);
    *markdown.content_mut() = rendered;
    Ok(())
}

/// Both structural traversals must exclude every top-level region and have
/// no other authored body content before attributing emptiness to blocks.
pub(super) fn prove_excluded_body<'a>(
    report: &mut ComposeReport,
    body: &BodyProvenance,
    current: &str,
    rendered: &str,
    regions: impl ExactSizeIterator<Item = &'a Range<usize>>,
) {
    report.all_body_blocks_excluded = !report.excluded_blocks.is_empty()
        && report.excluded_blocks.len() == regions.len()
        && rendered.trim().is_empty()
        && (report.replacements_applied == 0
            || body.authored.as_ref().is_some_and(|authored| authored.blank_outside_regions(current, regions)));
}

/// Reports each unknown option of `region` and its nested blocks, at the
/// block's authored opener when `opener` proves it.
pub(super) fn warn_unknown_options(
    region: &page_blocks::PageBlockRegion,
    report: &mut ComposeReport,
    opener: crate::markdown::compose::site_scope::AuthoredOpener<'_>,
) {
    for unknown in &region.options.unknown_options {
        let warning = ComposeWarning::unknown_directive_option(
            "page_blocks",
            "block",
            unknown,
            format!("Unknown page block option: '{}'", unknown),
        )
        .at_line(region.start_line);
        report.add_warning(match opener(&region.span) {
            Some((context, span)) => warning.at_authored(Some(context.display), &span),
            None => warning,
        });
    }
    for child in &region.children {
        warn_unknown_options(child, report, opener);
    }
}
