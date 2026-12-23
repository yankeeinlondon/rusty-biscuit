//! Collection-blocks compose stage (`::map` / `::filter` regions).

use super::super::super::Markdown;
use super::super::super::types::{AuthoredSpan, MarkdownError, MarkdownResult, SourceRef};
use super::super::body_origin::BodyProvenance;
use super::super::collection_blocks::engine::{Execution, Halt, structure};
use super::super::collection_blocks::CollectionError;
use super::super::collection_blocks::parser::parse_collection_regions_in;
use super::super::context::effective_state as state;
use super::super::context::report::CandidateLocus;
use super::super::member_sites::BodyMembers;
use super::super::page_blocks;
use super::super::pipeline::{FinalVerdict, ReportWatch};
use super::super::schema_validation::PreparedSchemas;
use super::super::shell_expansion;
use super::super::{ComposeOperation, ComposeReport, EffectiveState};
use tracing::debug;

/// Whether `markdown`'s body holds an active collection region, in which case
/// this stage owns the page blocks too: a gate inside a repeated body must
/// see the iteration it is repeated for.
pub(crate) fn owns_page_blocks(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    body: &BodyProvenance,
) -> bool {
    let content = markdown.content();
    options.is_enabled(ComposeOperation::CollectionBlocks)
        && (content.contains("::map") || content.contains("::filter"))
        && parse_collection_regions_in(content, Some(&body.data), &options.enabled_operations, None)
            .map_or(true, |regions| !regions.is_empty())
}

/// Expands every active `::map` / `::filter` region, together with the page
/// blocks around and inside them, and carries `body` past the expansion.
///
/// Callbacks run here, in document order, before any body interpolation or
/// shell stage; the repeated bodies leave this stage as authored text with a
/// recorded lexical frame per copy.
pub(crate) fn run_stage(
    markdown: &mut Markdown,
    state: &EffectiveState,
    options: &crate::markdown::compose::ComposeRequest,
    runtime: &shell_expansion::types::PipelineRuntime,
    report: &mut ComposeReport,
    body: &mut BodyProvenance,
    schemas: &PreparedSchemas,
) -> MarkdownResult<()> {
    body.data.ensure_describes(markdown.content())?;
    let content = markdown.content();
    if !content.contains("::map") && !content.contains("::filter") {
        return Ok(());
    }
    debug!("compose: running collection blocks");
    let collections = parse_collection_regions_in(
        content,
        Some(&body.data),
        &options.enabled_operations,
        Some(std::path::Path::new("document")),
    )
    .map_err(|error| rejection(markdown, body, error))?;
    if collections.is_empty() {
        return Ok(());
    }
    let source = markdown.source_context_for_errors();
    let pages = if options.is_enabled(ComposeOperation::PageBlocks) {
        page_blocks::parser::parse_page_blocks_in(content, Some(&body.data), source.clone()).map_err(|error| {
            let origin = body.origin.as_ref().filter(|origin| origin.describes(content));
            error.at_authored_lines(markdown, origin, Some(&body.data))
        })?
    } else {
        Vec::new()
    };
    let origin = body.origin.as_ref().filter(|origin| origin.describes(content));
    for region in &pages {
        super::page_blocks::warn_unknown_options(region, report, &|span| crate::markdown::compose::site_scope::authored_opener(markdown, origin, span));
    }

    let lookup = state::ResolvingLookup::new(
        state,
        options.expression_resolution_context(&runtime.remote_fetch),
    );
    let recorded = report.unknown_root_candidates.len();
    // A dry run's passive session already defers a command's value.
    let pending_outputs = report.pending_shell_outputs.clone().filter(|_| !options.is_dry_run());
    let mut stopped = None;
    let nodes = structure(&pages, &collections);
    let expansion = {
        let mut watch = ReportWatch::new(report, options, FinalVerdict { markdown, state, schemas });
        let mut stop = |report: &ComposeReport| match watch.as_mut().map(|watch| watch.check(report)) {
            Some(Err(error)) => {
                stopped = Some(error);
                true
            }
            _ => false,
        };
        let origin = body.origin.as_ref().filter(|origin| origin.describes(content));
        let opener = |span: &std::ops::Range<usize>| super::super::site_scope::authored_opener(markdown, origin, span);
        let members = BodyMembers::new(&report.member_candidates, origin, options);
        let guards = crate::markdown::compose::conditions::AuthoredGuards::new(markdown, origin, body.authored.as_ref(), options);
        Execution::new(content, &lookup, &runtime.iteration, source, &opener, report, &mut stop)
            .with_members(members)
            .with_guards(guards)
            .with_pending_outputs(pending_outputs)
            .expand(&nodes)
    };
    let expansion = match expansion {
        Ok(expansion) => expansion,
        Err(Halt::Blocked) => return Err(stopped.expect("the stop recorded its error")),
        Err(Halt::Failed(error)) => return Err(anchor(markdown, body, *error)),
        // The page block or collection that met it keeps its text; one
        // reaching here is a traversal defect.
        Err(Halt::Unavailable(reason)) => {
            return Err(MarkdownError::Transform(format!(
                "internal error: a dry-run deferral ({}) escaped the collection traversal",
                reason.describe()
            )));
        }
    };
    super::page_blocks::prove_excluded_body(report, body, content, &expansion.output, nodes.iter().map(|node| node.span()));
    report.unknown_root_candidates.relocate_from(recorded, |locus| match locus {
        CandidateLocus::BodyLine(line) => super::super::unknown_identifiers::directive_locus(markdown, *line),
        other => other.clone(),
    });
    body.expand(markdown.content(), &expansion.splices, &expansion.output, expansion.scopes, expansion.unchecked)?;
    if !expansion.inert.is_empty() {
        body.data = body.data.with_data(&expansion.output, &expansion.inert);
    }
    *markdown.content_mut() = expansion.output;
    Ok(())
}

fn rejection(markdown: &Markdown, body: &BodyProvenance, error: CollectionError) -> MarkdownError {
    let error = error.with_file_note(markdown, body.origin.as_ref(), Some(&body.data));
    anchor(markdown, body, error.into())
}

/// A collection failure, or a gate failure inside a repeated copy, located in
/// the loaded file the way body interpolation locates its own: the engine
/// located it in the body text. A document with no loaded file keeps the
/// engine's location, named by its context identity when it has one.
fn anchor(markdown: &Markdown, body: &BodyProvenance, error: MarkdownError) -> MarkdownError {
    let origin = body.origin.as_ref().filter(|origin| origin.describes(markdown.content()));
    let relocate = |source: Option<&SourceRef>| -> Option<SourceRef> {
        let Some(context) = markdown.loaded_source_context_for_errors() else {
            return source.and_then(|source| markdown.identified_unfiled(source));
        };
        let span = match source {
            Some(SourceRef::OnDiskSpan { span, .. }) => Some(span.range()),
            _ => None,
        };
        let located = span
            .zip(origin)
            .and_then(|(span, origin)| origin.project(&span))
            .and_then(|range| AuthoredSpan::locate(&context.content, range));
        Some(match located {
            Some(authored) => SourceRef::OnDiskSpan { context, span: authored },
            None => SourceRef::OnDisk(context),
        })
    };
    match error {
        MarkdownError::Collection(inner) => {
            match relocate(inner.site().map(|site| site.source.as_ref())) {
                Some(source @ SourceRef::OnDiskSpan { .. }) => (*inner).with_source(source).into(),
                _ => MarkdownError::Collection(inner),
            }
        }
        MarkdownError::InIteration(mut failure) => {
            // The engine's body-relative site names no real file, so it is
            // replaced even when only the file can be proven, and kept only
            // under a file-less document's identity.
            failure.location = relocate(failure.location.as_deref()).map(Box::new);
            MarkdownError::InIteration(failure)
        }
        other => other,
    }
}
