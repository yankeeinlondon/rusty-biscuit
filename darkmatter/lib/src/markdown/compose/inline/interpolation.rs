//! Body interpolation compose stage.

use super::super::super::Markdown;
use super::super::super::types::{AuthoredSpan, MarkdownError, MarkdownResult};
use super::super::context::effective_state as state;
use super::super::body_origin::{BodyOrigin, BodyProvenance, DataRanges, PendingRead, PendingReads, ScopeRanges};
use super::super::directive_targets::{DirectiveTargetRewrite, rewrite_directive_targets};
use super::super::context::options::ProseInterpolation;
use super::super::interpolation;
use super::super::interpolation::active_inputs::{active_input_ranges, intersects_active};
use super::super::shell_expansion;
use super::super::expression::{
    BindingView, EvaluationLookup, ExpressionError, ResolutionContext, ResolvedBinding,
};
use super::super::context::report::{CandidateLocus, ExcusedTarget};
use super::super::expression::absence::MissingRoot;
use super::super::member_sites::MemberFrame;
use super::super::pipeline::{FinalVerdict, blocking_guard};
use super::super::schema_validation::PreparedSchemas;
use super::super::ComposeWarning;
use super::super::site_scope::{SiteHook, SiteLookup};
use super::super::{ComposeReport, EffectiveState};
use serde_json::Value;
use tracing::debug;

/// Runs the interpolation stage.
///
/// Finds `{{ expression }}` patterns in content and evaluates them against the
/// effective state. Inline code spans (single backticks) are always scanned.
/// Fenced and indented code blocks are skipped by default; set
/// `interpolate_code_blocks` (via options or frontmatter) to scan them too.
///
/// The body is scanned once: text an expression or literal inserts, like any
/// data an earlier stage inserted, is never scanned again.
///
/// A child included with `interpolate=false` evaluates only its directive
/// inputs ([`active_input_ranges`]); its prose, code blocks included, keeps
/// every `{{ … }}` and `{{{ … }}}` as written.
///
/// A span that cannot be parsed or evaluated fails the stage regardless of
/// `ComposeOptions::fail_fast`, and the body is left unrewritten. Only the
/// shell-command discovery pass defers such failures to warnings. The failure
/// is anchored to its authored span when `body.origin` (the map from the
/// current body back to the loaded text) proves one, and a failure inside a
/// repeated `::map` / `::filter` copy keeps that copy's items
/// ([`MarkdownError::InIteration`]).
///
/// Under a blocking policy, a warning or undeclared read an evaluated
/// expression reported stops the stage before the next expression is
/// evaluated ([`MarkdownError::BlockedDiagnostics`]): a later one may compose
/// nested content that runs a shell. Spans are evaluated end to start, so
/// "next" is the previous span in the document.
///
/// ## Returns
///
/// The number of interpolations applied.
pub(crate) fn run_stage(
    markdown: &mut Markdown,
    state: &EffectiveState,
    options: &crate::markdown::compose::ComposeRequest,
    runtime: &shell_expansion::types::PipelineRuntime,
    report: &mut ComposeReport,
    body: &mut BodyProvenance,
    schemas: &PreparedSchemas,
) -> MarkdownResult<usize> {
    use interpolation::{Evaluator, ScanMode};

    // Under an `interpolate=false` inclusion only directive inputs evaluate,
    // and code blocks are prose: `interpolate_code_blocks` cannot re-enable
    // them.
    let prose_suppressed = options.prose_interpolation == ProseInterpolation::DisabledByInclusion;
    let scan_mode = if !prose_suppressed && resolve_interpolate_code_blocks(markdown, options) {
        ScanMode::Plain
    } else {
        ScanMode::MarkdownAware
    };

    // Wrap the effective state with a resolution context so read-side
    // expression functions (`frontmatter`, `file_exists`, `markdown_title`, …)
    // resolve filesystem paths and — when remote reads are enabled — HTTP(S)
    // URL arguments through the run's remote-fetch runtime.
    let document = DeferrableLookup {
        inner: state::ResolvingLookup::new(
            state,
            options.expression_resolution_context(&runtime.remote_fetch),
        ),
        defer_not_captured: options.defer_missing_runtime_context,
    };
    body.data.ensure_describes(markdown.content())?;
    let origin = body.origin.as_ref().filter(|origin| origin.describes(markdown.content()));
    let verdict = FinalVerdict { markdown, state, schemas };
    // A read after a command that has not run yet waits for it: the shell
    // stages evaluate it once the commands before it have run.
    let target_floor = first_command_end(markdown, markdown.content(), &body.data, options);
    // A guarded target is read where its inclusion is reached, once every
    // guard around it holds (`prepare_block_transclusions`, or the reference
    // walker's `build_node`); one in a block a dry run could not decide is
    // not read at all.
    let mut reserved = reserved_targets(markdown, body, options);
    // The approval walk reads a guarded target to reach its child, but a
    // guard may exist precisely because the target has no value yet. Such a
    // target is judged whole (`judge_guarded_target`): one that names
    // nothing stays as written and is recorded in `report.excused_targets`,
    // so the walk passes over it. Any other failure of a guarded target
    // stays fatal.
    let tolerated = walk_guarded_targets(markdown, body, options);
    // A guarded target left waiting for a command is excused in discovery
    // too: what the command writes decides it.
    let pending_excused: std::cell::RefCell<Vec<ExcusedTarget>> = std::cell::RefCell::new(Vec::new());
    let deferred_targets = std::cell::RefCell::new(Vec::new());
    let defer_target = |span: std::ops::Range<usize>, source: Option<&str>| {
        if overlaps_any(&reserved, &span) {
            return false;
        }
        if target_floor.is_none() {
            return true;
        }
        let late = is_late_read(target_floor, &span, source);
        if late {
            pending_excused.borrow_mut().extend(tolerated.excused(markdown.content(), &span));
            deferred_targets.borrow_mut().push(PendingRead { range: span, target: true });
        }
        !late
    };
    // A repeated body's sites read the frame of the copy they lie in; the
    // text the target pass leaves has shifted, so the second pass reads the
    // ranges carried past its edits.
    let (targets, target_roots) = {
        let sited = SiteLookup::new(&document, &body.scopes, Some(&runtime.iteration));
        let mut evaluator = Evaluator::new(&sited)
            .observing_missing_roots();
        // A template target's member reads are reported as the body pass
        // reports its own (see `rewrite_body`).
        if let Some(origin) = origin.filter(|_| !options.defer_expression_failures) {
            evaluator = evaluator.with_member_sites(report.member_candidates.clone(), MemberFrame::Body(origin));
        }
        let (targets, skipped) = rewrite_targets_guarded(
            markdown,
            &body.data,
            &evaluator,
            origin,
            &body.scopes,
            report,
            options,
            verdict,
            Some(&sited),
            (target_floor.is_some() || !reserved.is_empty()).then_some(&defer_target as _),
            &tolerated,
        )?;
        // The body pass leaves a target the walk could not read as written.
        reserved.extend(skipped);
        reserved.sort_by_key(|range| range.start);
        // A template target's undeclared reads are reported with the body
        // pass's; a whole value's warns as a skipped target instead
        // (`evaluate_inclusion_target`).
        let roots = target_roots(&evaluator, markdown, origin, markdown.content(), &targets.edits);
        (targets, roots)
    };
    report.add_warnings(targets.warnings);
    let scopes = body.scopes.after_edits(&targets.edits);
    let origin = origin.map(|origin| origin.after_edits(&targets.edits, &targets.output));
    let data = body.data.after_edits(&targets.edits, &targets.output);
    let mut waiting_targets = PendingReads::new(deferred_targets.into_inner()).after_edits(&targets.edits);
    let reserved = super::super::body_origin::ranges_after_edits(&reserved, &targets.edits);
    let floor = first_command_end(markdown, &targets.output, &data, options);
    let tolerated = tolerated.after_edits(&targets.edits);
    let deferred = std::cell::RefCell::new(Vec::new());
    let defer = |span: std::ops::Range<usize>, source: Option<&str>| {
        // A waiting target's expression is the target's to evaluate.
        if waiting_targets.intersects(&span) {
            return false;
        }
        let late = is_late_read(floor, &span, source);
        if late {
            pending_excused.borrow_mut().extend(tolerated.excused(&targets.output, &span));
            deferred.borrow_mut().push(PendingRead { range: span, target: false });
        }
        !late
    };
    // A declined span is never parsed, evaluated, or reported, and a declined
    // `{{{ … }}}` literal keeps its three braces.
    let active = prose_suppressed.then(|| active_input_ranges(&targets.output, Some(&data)));
    let selected = |span: std::ops::Range<usize>, source: Option<&str>| {
        if active.as_ref().is_some_and(|active| !intersects_active(active, &span)) || overlaps_any(&reserved, &span) {
            return false;
        }
        floor.is_none() || defer(span, source)
    };
    let select: interpolation::rewrite::SpanSelection<'_> =
        (prose_suppressed || floor.is_some() || !reserved.is_empty()).then_some(&selected as _);
    let result = rewrite_body(
        BodyRewrite { markdown, state, schemas, options, document: &document, runtime, scan_mode, tolerated: &tolerated, target_roots },
        &targets.output,
        &data,
        origin.as_ref(),
        &scopes,
        report,
        select,
    )?;

    report.excused_targets.extend(pending_excused.into_inner());
    let data = data.after_edits(&result.edits, &result.output);
    body.origin = origin.as_ref().map(|origin| origin.after_edits(&result.edits, &result.output));
    body.authored = body.authored.take().and_then(|authored| {
        authored
            .advanced(markdown.content(), &targets.edits, &targets.output)?
            .advanced(&targets.output, &result.edits, &result.output)
    });
    body.scopes = scopes.after_edits(&result.edits);
    let mut pending = deferred.into_inner();
    pending.extend(waiting_targets.take(|_| true));
    body.pending = PendingReads::new(pending).after_edits(&result.edits);
    body.data = data;
    *markdown.content_mut() = result.output;
    let replacements = targets.replacements + result.replacements;
    debug!(
        count = replacements,
        "compose: interpolations applied"
    );
    Ok(replacements)
}

/// What one body rewrite reads: the document, its state, and how to scan.
struct BodyRewrite<'a, L> {
    markdown: &'a Markdown,
    state: &'a EffectiveState,
    schemas: &'a PreparedSchemas,
    options: &'a crate::markdown::compose::ComposeRequest,
    document: &'a L,
    runtime: &'a shell_expansion::types::PipelineRuntime,
    scan_mode: interpolation::ScanMode,
    /// The guarded target tokens approval discovery judges whole (see
    /// `walk_guarded_targets`).
    tolerated: &'a GuardedTokens,
    /// The undeclared reads of the target pass before this one, reported
    /// with this pass's own.
    target_roots: TargetRoots,
}

/// Rewrites the expressions of `input` (the current body, or the text the
/// target pass left of it) that `select` accepts, reporting their warnings
/// and undeclared reads to `report`. Every site reads the frame of the
/// repeated copy (`scopes`) it lies in; `origin` anchors a failure to its
/// authored span.
fn rewrite_body<L: EvaluationLookup>(
    rewrite: BodyRewrite<'_, L>,
    input: &str,
    data: &DataRanges,
    origin: Option<&BodyOrigin>,
    scopes: &ScopeRanges,
    report: &mut ComposeReport,
    select: interpolation::rewrite::SpanSelection<'_>,
) -> MarkdownResult<interpolation::rewrite::InterpolationRewrite> {
    let BodyRewrite { markdown, state, schemas, options, document, runtime, scan_mode, tolerated, target_roots } = rewrite;
    let verdict = FinalVerdict { markdown, state, schemas };
    let lookup = SiteLookup::new(document, scopes, Some(&runtime.iteration));
    let mut evaluator = interpolation::Evaluator::new(&lookup)
        .observing_missing_roots();
    // A discovery pass reports no member reads; a body with no map to its
    // authored text names no site.
    if let Some(origin) = origin.filter(|_| !options.defer_expression_failures) {
        evaluator = evaluator.with_member_sites(report.member_candidates.clone(), MemberFrame::Body(origin));
    }
    let authored = markdown.loaded_source_context_for_errors();
    let locate = |root: &MissingRoot| root_locus(authored.as_ref(), origin, input, root);
    let missing_roots = |mark| {
        let roots = evaluator.missing_roots_since(mark);
        roots.iter().map(|root| (root.root.clone(), locate(root))).collect()
    };
    // As in `rewrite_targets_guarded`: a tolerated target token that names
    // nothing, or one of whose expressions fails for an excusable cause, is
    // left as written, every expression of it, and the pass run again
    // without it.
    let judge = TargetJudge::new(tolerated, input);
    let skipped: std::cell::RefCell<Vec<std::ops::Range<usize>>> = std::cell::RefCell::new(Vec::new());
    let mut result = loop {
        let unskipped = |span: std::ops::Range<usize>, source: Option<&str>| {
            if overlaps_any(&skipped.borrow(), &span) {
                return false;
            }
            if let Some(token) = judge.skips(&evaluator, Some(&lookup as &dyn SiteHook), &span) {
                skipped.borrow_mut().push(token);
                return false;
            }
            select.is_none_or(|select| select(span, source))
        };
        let attempt_select: interpolation::rewrite::SpanSelection<'_> =
            if tolerated.is_empty() { select } else { Some(&unskipped) };
        let mut guard =
            blocking_guard(report, options, Some(verdict), Some((evaluator.missing_root_mark(), &missing_roots)));
        let result = interpolation::interpolate_text_selected(
            input,
            Some(data),
            &evaluator,
            scan_mode,
            options.expression_failure_policy(),
            "interpolation",
            guard.as_deref_mut().map(|guard| guard as &mut dyn FnMut(&[ComposeWarning]) -> MarkdownResult<()>),
            Some(&lookup),
            attempt_select,
        );
        drop(guard);
        match result {
            Ok(result) => break result,
            Err(failure)
                if excusable_target_failure(&failure.error)
                    && failure.span.as_ref().is_some_and(|span| {
                        tolerated.token_at(span).is_some() && !overlaps_any(&skipped.borrow(), span)
                    }) =>
            {
                let token = failure.span.as_ref().and_then(|span| tolerated.token_at(span)).expect("checked above");
                skipped.borrow_mut().push(token);
                drop(evaluator.take_missing_roots());
            }
            Err(failure) => return Err(anchor_authored_failure(markdown, origin, scopes, report, failure)),
        }
    };
    report.excused_targets.extend(judge.excused(&skipped.into_inner(), &result.edits, &result.output));
    report.add_warnings(std::mem::take(&mut result.warnings));
    // The scanner evaluates spans end to start; restore document order so the
    // first authored read of a root is the one kept. The target pass's reads
    // join in their place: they were read with the body before it.
    let mut roots: Vec<(MissingRoot, Option<CandidateLocus>)> = evaluator
        .take_missing_roots()
        .into_iter()
        .map(|root| (root, None))
        .chain(target_roots.into_iter().map(|(root, locus)| (root, Some(locus))))
        .collect();
    roots.sort_by_key(|(root, _)| root.span.as_ref().map_or(usize::MAX, |span| span.start));
    for (root, locus) in roots {
        report.add_unknown_root_candidates("interpolation", vec![root], |root| {
            locus.clone().unwrap_or_else(|| locate(root))
        });
    }
    Ok(result)
}

/// Where an undeclared read of `root`, recorded at its span of `input` (the
/// text `origin` maps to the authored body), is reported.
fn root_locus(
    authored: Option<&biscuit_terminal::errors::SourceContext>,
    origin: Option<&BodyOrigin>,
    input: &str,
    root: &MissingRoot,
) -> CandidateLocus {
    root.span
        .as_ref()
        .zip(authored)
        .and_then(|(span, context)| {
            origin
                .and_then(|origin| origin.project(span))
                .and_then(|range| AuthoredSpan::locate(&context.content, range))
                .map(|authored| authored.line())
                .or_else(|| {
                    super::super::unknown_identifiers::unique_authored_line(&context.content, input.get(span.clone())?)
                })
        })
        .map_or(CandidateLocus::Document, CandidateLocus::Line)
}

/// The undeclared reads of a directive-target pass, each with where it is
/// reported (see [`root_locus`]) and its span carried past the pass's
/// `edits` into the text the body pass scans, so that pass orders them
/// with its own reads.
type TargetRoots = Vec<(MissingRoot, CandidateLocus)>;

/// Locates the reads `evaluator` recorded in the target pass over `input`
/// and carries them past its `edits` (see [`TargetRoots`]).
fn target_roots<L: EvaluationLookup>(
    evaluator: &interpolation::Evaluator<'_, L>,
    markdown: &Markdown,
    origin: Option<&BodyOrigin>,
    input: &str,
    edits: &[super::super::body_origin::TextEdit],
) -> TargetRoots {
    let authored = markdown.loaded_source_context_for_errors();
    evaluator
        .take_missing_roots()
        .into_iter()
        .map(|mut root| {
            let locus = root_locus(authored.as_ref(), origin, input, &root);
            root.span = root
                .span
                .map(|span| super::super::body_origin::ranges_after_edits(&[span], edits).remove(0));
            (root, locus)
        })
        .collect()
}

/// Evaluates the reads body interpolation left pending (see
/// [`BodyProvenance::pending`]) that `ready` accepts, in the current body.
///
/// A shell stage calls this once every command before a read has run, so the
/// read sees what those commands wrote; the data memo was already emptied as
/// each of them ran. The evaluation is body interpolation's own: the same
/// failure policy, blocking checks, warnings, and iteration frames.
///
/// ## Returns
///
/// The number of interpolations applied.
#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_pending(
    markdown: &mut Markdown,
    state: &EffectiveState,
    options: &crate::markdown::compose::ComposeRequest,
    runtime: &shell_expansion::types::PipelineRuntime,
    report: &mut ComposeReport,
    body: &mut BodyProvenance,
    schemas: &PreparedSchemas,
    ready: impl Fn(&std::ops::Range<usize>) -> bool,
) -> MarkdownResult<usize> {
    let selected = body.pending.take(ready);
    if selected.is_empty() {
        return Ok(0);
    }
    body.data.ensure_describes(markdown.content())?;
    let scan_mode = if resolve_interpolate_code_blocks(markdown, options) {
        interpolation::ScanMode::Plain
    } else {
        interpolation::ScanMode::MarkdownAware
    };
    let document = DeferrableLookup {
        inner: state::ResolvingLookup::new(state, options.expression_resolution_context(&runtime.remote_fetch)),
        defer_not_captured: options.defer_missing_runtime_context,
    };
    let (targets, plain): (Vec<_>, Vec<_>) = selected.into_iter().partition(|read| read.target);
    let mut plain = PendingReads::new(plain);
    let mut replacements = 0;
    let mut pending_roots = TargetRoots::new();
    if !targets.is_empty() {
        let chosen = |span: std::ops::Range<usize>, _: Option<&str>| targets.iter().any(|read| read.range == span);
        let origin = body.origin.clone().filter(|origin| origin.describes(markdown.content()));
        let rewrite = {
            let sited = SiteLookup::new(&document, &body.scopes, Some(&runtime.iteration));
            let mut evaluator = interpolation::Evaluator::new(&sited)
                .observing_missing_roots();
            // As in `run_stage`: a template target's reads are the body's.
            if let Some(origin) = origin.as_ref().filter(|_| !options.defer_expression_failures) {
                evaluator = evaluator.with_member_sites(report.member_candidates.clone(), MemberFrame::Body(origin));
            }
            let rewrite = rewrite_targets_guarded(
                markdown,
                &body.data,
                &evaluator,
                origin.as_ref(),
                &body.scopes,
                report,
                options,
                FinalVerdict { markdown, state, schemas },
                Some(&sited),
                Some(&chosen),
                &GuardedTokens::default(),
            )
            .map_err(|error| error.with_on_disk_source(&markdown.full_source_context_for_errors()))?
            .0;
            pending_roots = target_roots(&evaluator, markdown, origin.as_ref(), markdown.content(), &rewrite.edits);
            rewrite
        };
        report.add_warnings(rewrite.warnings);
        replacements += rewrite.replacements;
        plain = plain.after_edits(&rewrite.edits);
        let before = std::mem::replace(markdown.content_mut(), rewrite.output);
        body.advance(&before, &rewrite.edits, markdown.content())?;
    }
    let plain = plain.take(|_| true);
    if !plain.is_empty() {
        let chosen = |span: std::ops::Range<usize>, source: Option<&str>| {
            source.is_some() && plain.iter().any(|read| read.range == span)
        };
        let origin = body.origin.clone().filter(|origin| origin.describes(markdown.content()));
        let result = rewrite_body(
            BodyRewrite {
                markdown,
                state,
                schemas,
                options,
                document: &document,
                runtime,
                scan_mode,
                tolerated: &GuardedTokens::default(),
                target_roots: std::mem::take(&mut pending_roots),
            },
            markdown.content(),
            &body.data,
            origin.as_ref(),
            &body.scopes,
            report,
            Some(&chosen),
        )
        .map_err(|error| error.with_on_disk_source(&markdown.full_source_context_for_errors()))?;
        replacements += result.replacements;
        let before = std::mem::replace(markdown.content_mut(), result.output);
        body.advance(&before, &result.edits, markdown.content())?;
    }
    for (root, locus) in pending_roots {
        report.add_unknown_root_candidates("interpolation", vec![root], |_| locus.clone());
    }
    report.interpolations_applied += replacements;
    Ok(replacements)
}

/// Reads a guarded target the body passes left as written, once every guard
/// around its inclusion held (see
/// [`InclusionReach::Late`](super::super::directive_targets::InclusionReach::Late)).
///
/// It is the evaluation of [`run_stage`]'s target pass, at the current
/// state: the same lookup, failure policy, budget, and absent-target
/// warning, placed at the authored token. A failure is located as a body
/// interpolation failure is, with the copy's items. `line` is the
/// directive's one-based line in `markdown`'s current body.
///
/// ## Returns
///
/// The evaluated target; `None` when the token holds no expression.
#[allow(clippy::too_many_arguments)]
pub(crate) fn evaluate_late_target(
    markdown: &Markdown,
    state: &EffectiveState,
    options: &crate::markdown::compose::ComposeRequest,
    remote_fetch: &crate::markdown::compose::remote_fetch::RemoteFetchRuntime,
    iteration: &crate::markdown::compose::expression::iteration::IterationBudget,
    scopes: &ScopeRanges,
    origin: Option<&BodyOrigin>,
    report: &mut ComposeReport,
    target: &super::super::directive_targets::LateTarget,
    line: usize,
) -> MarkdownResult<Option<super::super::directive_targets::EvaluatedDirectiveTarget>> {
    use super::super::directive_targets::{EvaluatedDirectiveTarget, InclusionTarget, evaluate_inclusion_target};
    let document = DeferrableLookup {
        inner: state::ResolvingLookup::new(state, options.expression_resolution_context(remote_fetch)),
        defer_not_captured: options.defer_missing_runtime_context,
    };
    let sited = SiteLookup::new(&document, scopes, Some(iteration));
    let mut evaluator = interpolation::Evaluator::new(&sited)
        .observing_missing_roots();
    // As in `run_stage`: a template target's reads are the body's.
    let origin = origin.filter(|origin| origin.describes(markdown.content()));
    if let Some(origin) = origin.filter(|_| !options.defer_expression_failures) {
        evaluator = evaluator.with_member_sites(report.member_candidates.clone(), MemberFrame::Body(origin));
    }
    let inclusion = InclusionTarget {
        kind: target.kind,
        token: &target.token,
        raw: markdown.content().get(target.token.span.clone()).unwrap_or_default(),
        line: line + markdown.frontmatter_line_count(),
    };
    let value = evaluate_inclusion_target(
        &inclusion,
        &evaluator,
        interpolation::ExpressionFailurePolicy::Strict,
        None,
        Some(&sited),
    );
    for (root, locus) in target_roots(&evaluator, markdown, origin, markdown.content(), &[]) {
        report.add_unknown_root_candidates("interpolation", vec![root], |_| locus.clone());
    }
    let value = value
        .map_err(|failure| anchor_authored_failure(markdown, origin, scopes, report, failure))
        .map_err(|error| error.with_on_disk_source(&markdown.full_source_context_for_errors()))?;
    let Some(mut value) = value else {
        return Ok(None);
    };
    if matches!(value.target, EvaluatedDirectiveTarget::Absent { .. })
        && let Some(context) = markdown.loaded_source_context_for_errors()
        && let Some(authored) = origin
            .and_then(|origin| origin.project(&target.token.span))
            .and_then(|range| AuthoredSpan::locate(&context.content, range))
    {
        // The absent-target warning is the last one; it is about the token.
        if let Some(warning) = value.warnings.pop() {
            value.warnings.push(warning.at_authored(Some(context.display.clone()), &authored));
        }
    }
    report.add_warnings(value.warnings);
    report.interpolations_applied += value.replacements;
    Ok(Some(value.target))
}

/// The target tokens of the current body the body passes leave as written
/// (see [`InclusionReach::reserved`](super::super::directive_targets::InclusionReach::reserved)),
/// sorted. Composition, its preview, and the reference walker
/// (`markdown/reference/graph.rs::build_node`) read a guarded target late;
/// approval discovery reads every target with the body.
fn reserved_targets(
    markdown: &Markdown,
    body: &BodyProvenance,
    options: &crate::markdown::compose::ComposeRequest,
) -> Vec<std::ops::Range<usize>> {
    use super::super::context::options::BodyInclusionMode;
    if matches!(options.body_inclusion_mode, BodyInclusionMode::Discovery { .. }) {
        return Vec::new();
    }
    super::super::directive_targets::inclusion_reach(
        markdown.content(),
        &body.data,
        body.authored.as_ref(),
        &body.unchecked,
        &options.inclusion_operations(),
    )
    .into_iter()
    .filter_map(|(_, reach)| reach.reserved().cloned())
    .collect()
}

/// The guarded target tokens of the current body approval discovery reads
/// and judges whole (`judge_guarded_target`, [`excusable_target_failure`];
/// `preflight/collect.rs` passes over the inclusion of an excused one).
fn walk_guarded_targets(
    markdown: &Markdown,
    body: &BodyProvenance,
    options: &crate::markdown::compose::ComposeRequest,
) -> GuardedTokens {
    use super::super::context::options::BodyInclusionMode;
    use super::super::directive_targets::InclusionReach;
    if !matches!(options.body_inclusion_mode, BodyInclusionMode::Discovery { .. }) {
        return GuardedTokens::default();
    }
    let mut tokens = GuardedTokens::default();
    for (_, reach) in super::super::directive_targets::inclusion_reach(
        markdown.content(),
        &body.data,
        body.authored.as_ref(),
        &body.unchecked,
        &options.inclusion_operations(),
    ) {
        let site = match &reach {
            InclusionReach::Late(late) => Some(late.authored),
            _ => None,
        };
        if let Some(range) = reach.reserved() {
            tokens.ranges.push(range.clone());
            tokens.sites.push(site);
        }
    }
    tokens
}

/// The guarded target tokens of one text approval discovery judges whole,
/// in text order, each with where it starts in the authored body (`None`
/// for a token the authored inclusion index does not place).
#[derive(Debug, Clone, Default)]
struct GuardedTokens {
    ranges: Vec<std::ops::Range<usize>>,
    sites: Vec<Option<usize>>,
}

impl GuardedTokens {
    fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    fn index_at(&self, span: &std::ops::Range<usize>) -> Option<usize> {
        self.ranges.iter().position(|range| range.start < span.end && span.start < range.end)
    }

    /// The token `span` (a token or one of its expressions) lies in.
    fn token_at(&self, span: &std::ops::Range<usize>) -> Option<std::ops::Range<usize>> {
        self.index_at(span).map(|index| self.ranges[index].clone())
    }

    /// The same tokens in the text `edits` produced.
    fn after_edits(&self, edits: &[super::super::body_origin::TextEdit]) -> Self {
        Self { ranges: super::super::body_origin::ranges_after_edits(&self.ranges, edits), sites: self.sites.clone() }
    }

    /// The excusal of the token `span` lies in, as `text` writes it.
    fn excused(&self, text: &str, span: &std::ops::Range<usize>) -> Option<ExcusedTarget> {
        let index = self.index_at(span)?;
        self.excusal(index, text.get(self.ranges[index].clone())?)
    }

    /// The excusal of token `index`, written as `token`.
    fn excusal(&self, index: usize, token: &str) -> Option<ExcusedTarget> {
        let target = super::super::parse_utils::Cursor::new(token).read_value(0).ok()?;
        Some(ExcusedTarget { site: self.sites[index], target })
    }
}

/// How approval discovery treats one guarded target token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TargetVerdict {
    /// It names nothing yet: left as written and excused.
    Skip,
    /// It is rendered and walked. `no_value` when one of its expressions
    /// yielded no value, so the rendered target is excused if it cannot be
    /// established (`{{ dir }}/notes.md` with a null `dir` is no URL).
    Render { no_value: bool },
}

/// The verdicts of one pass over `text`, each token judged once.
struct TargetJudge<'t> {
    tokens: &'t GuardedTokens,
    text: &'t str,
    /// The collection locals each unexpanded region of `text` binds.
    bindings: Vec<(std::ops::Range<usize>, Vec<String>)>,
    verdicts: std::cell::RefCell<Vec<Option<TargetVerdict>>>,
}

impl<'t> TargetJudge<'t> {
    fn new(tokens: &'t GuardedTokens, text: &'t str) -> Self {
        let bindings =
            if tokens.is_empty() { Vec::new() } else { super::super::collection_blocks::scopes::body_bindings(text) };
        Self { tokens, text, bindings, verdicts: std::cell::RefCell::new(vec![None; tokens.ranges.len()]) }
    }

    /// The token `span` lies in, when discovery leaves it as written.
    fn skips<L: EvaluationLookup>(
        &self,
        evaluator: &interpolation::Evaluator<'_, L>,
        site: Option<&dyn SiteHook>,
        span: &std::ops::Range<usize>,
    ) -> Option<std::ops::Range<usize>> {
        let index = self.tokens.index_at(span)?;
        let range = self.tokens.ranges[index].clone();
        let cached = self.verdicts.borrow()[index];
        let verdict = match cached {
            Some(verdict) => verdict,
            None => {
                let verdict = judge_guarded_target(evaluator, site, self.text.get(range.clone())?, range.start, &self.bindings);
                self.verdicts.borrow_mut()[index] = Some(verdict);
                verdict
            }
        };
        (verdict == TargetVerdict::Skip).then_some(range)
    }

    /// What the pass excused: every `skipped` token as written, and every
    /// rendered token one of whose expressions yielded no value as `output`
    /// (the text `edits` produced) holds it.
    fn excused(
        &self,
        skipped: &[std::ops::Range<usize>],
        edits: &[super::super::body_origin::TextEdit],
        output: &str,
    ) -> Vec<ExcusedTarget> {
        let verdicts = self.verdicts.borrow();
        let mut excused = Vec::new();
        for (index, range) in self.tokens.ranges.iter().enumerate() {
            let written = if skipped.contains(range) {
                self.text.get(range.clone())
            } else if verdicts[index] == Some(TargetVerdict::Render { no_value: true }) {
                super::super::body_origin::ranges_after_edits(std::slice::from_ref(range), edits)
                    .pop()
                    .and_then(|rendered| output.get(rendered))
            } else {
                None
            };
            excused.extend(written.and_then(|token| self.tokens.excusal(index, token)));
        }
        excused
    }
}

/// Whether a guarded target's evaluation failure lets approval discovery
/// leave the target as written and continue past it.
///
/// Only a failure that says the target has no value yet is excused:
///
/// - a file reference whose lookup found no match
///   ([`ResolutionFailure::NoMatch`](biscuit_file::ResolutionFailure::NoMatch)),
///   including a `load_data` source that does not exist, since a command
///   before the inclusion may create it;
/// - a value discovery cannot produce before execution
///   ([`ExpressionError::Unavailable`], [`ExpressionError::ObservationPending`]).
///   An uncaptured `ctx.*` group is already read as `null` here
///   (`defer_missing_runtime_context`), so it yields no value instead.
///
/// A callback-wrapped failure is judged by its cause. Every other failure
/// (a malformed or unreadable existing file, a parse, type, or unknown
/// function error, a refused remote read) keeps its ordinary handling.
fn excusable_target_failure(error: &MarkdownError) -> bool {
    fn excusable(cause: &ExpressionError) -> bool {
        use super::super::expression::data::DataError;
        let missing = |diagnostic: &super::super::expression::FileReferenceDiagnostic| {
            diagnostic.resolution_failure() == biscuit_file::ResolutionFailure::NoMatch
        };
        match cause {
            ExpressionError::FileReference(diagnostic) => missing(diagnostic),
            ExpressionError::Data(data) | ExpressionError::NestedData(data) => {
                matches!(data.as_ref(), DataError::FileReference(diagnostic) if missing(diagnostic))
            }
            ExpressionError::Callback { source, .. } => excusable(source),
            ExpressionError::Unavailable(_) | ExpressionError::ObservationPending { .. } => true,
            _ => false,
        }
    }
    matches!(error, MarkdownError::Interpolation { cause, .. } if excusable(cause))
}

/// How approval discovery treats the guarded target `token` (quotes
/// included) at `offset` of the text `bindings` describes, judged from its
/// complete target.
///
/// It is left as written ([`TargetVerdict::Skip`]) when it names nothing
/// yet:
///
/// - a whole value (one `{{ … }}` filling the token) that is `null` or `""`;
/// - an expression that reads a collection local its unexpanded region has
///   not bound (the expanded copies bind and judge it per item).
///
/// Otherwise it is rendered and its complete target walked: a template
/// segment that is `null` or `""` (as an absent property reads) contributes
/// empty text and marks the target as having no value, and a whole value
/// that yields a concrete value is that value, whatever it read on the way.
/// A failing evaluation is left to the pass, which judges it by its typed
/// cause ([`excusable_target_failure`]); reading an absent property never
/// excuses it.
///
/// `evaluator` must observe missing roots; this evaluation's are left in
/// its record.
fn judge_guarded_target<L: EvaluationLookup>(
    evaluator: &interpolation::Evaluator<'_, L>,
    site: Option<&dyn SiteHook>,
    token: &str,
    offset: usize,
    bindings: &[(std::ops::Range<usize>, Vec<String>)],
) -> TargetVerdict {
    use super::super::expression::{ExpressionFinder, lint::whole_value_span};
    let Ok(decoded) = super::super::parse_utils::Cursor::new(token).read_value(0) else {
        return TargetVerdict::Render { no_value: false };
    };
    let whole = whole_value_span(&decoded);
    let expressions: Vec<String> = match &whole {
        Some(location) => vec![location.expression.clone()],
        None => ExpressionFinder::scan_plain(&decoded).expressions.into_iter().map(|location| location.expression).collect(),
    };
    if let Some(site) = site {
        site.enter(offset);
    }
    let unbound = |root: &str| {
        bindings.iter().any(|(body, names)| body.contains(&offset) && names.iter().any(|name| name == root))
    };
    let mut no_value = false;
    for source in &expressions {
        let Ok(expression) = interpolation::parse(source) else {
            return TargetVerdict::Render { no_value };
        };
        let mark = evaluator.missing_root_mark();
        let value = evaluator.eval_json(&expression);
        let roots = evaluator.missing_roots_since(mark);
        // A missing root is never a failure's cause: an absent property reads
        // as `null`, so an error here comes from something else and is left
        // to the pass to judge by its type.
        if roots.iter().any(|root| unbound(&root.root)) {
            return TargetVerdict::Skip;
        }
        let empty = match &value {
            Ok(Value::Null) => true,
            Ok(Value::String(text)) => text.is_empty(),
            _ => false,
        };
        if empty && whole.is_some() {
            return TargetVerdict::Skip;
        }
        no_value |= empty;
    }
    TargetVerdict::Render { no_value }
}

fn overlaps_any(ranges: &[std::ops::Range<usize>], span: &std::ops::Range<usize>) -> bool {
    ranges.iter().any(|range| range.start < span.end && span.start < range.end)
}

/// The end of the first command a later stage runs in `content` (the
/// current text of `markdown`'s body), when it holds an expression: a read
/// that starts there or later waits for that command.
fn first_command_end(
    markdown: &Markdown,
    content: &str,
    data: &DataRanges,
    options: &crate::markdown::compose::ComposeRequest,
) -> Option<usize> {
    if !content.contains("{{") {
        return None;
    }
    super::shell_expansion::command_sites(markdown, content, data, options)
        .first()
        .map(|site| site.span.end)
}

/// Whether the expression `source` at `span` reads a file (calls a
/// read-side function) and starts at or after `floor`.
fn is_late_read(floor: Option<usize>, span: &std::ops::Range<usize>, source: Option<&str>) -> bool {
    floor.is_some_and(|floor| span.start >= floor)
        && source
            .and_then(|source| interpolation::parse(source).ok())
            .is_some_and(|expr| super::super::remote::calls_read_side_function(&expr))
}

/// The directive-target pass of [`run_stage`], checking the blocking policy
/// before each target.
///
/// Out of line so its guard and failure temporaries stay out of
/// `run_stage`'s frame, which recurs once per nested composition.
#[inline(never)]
#[allow(clippy::too_many_arguments)]
fn rewrite_targets_guarded<L: EvaluationLookup>(
    markdown: &Markdown,
    data: &DataRanges,
    evaluator: &interpolation::Evaluator<'_, L>,
    origin: Option<&BodyOrigin>,
    ranges: &ScopeRanges,
    report: &mut ComposeReport,
    options: &crate::markdown::compose::ComposeRequest,
    verdict: FinalVerdict<'_>,
    site: Option<&dyn SiteHook>,
    select: interpolation::rewrite::SpanSelection<'_>,
    tolerated: &GuardedTokens,
) -> MarkdownResult<(DirectiveTargetRewrite, Vec<std::ops::Range<usize>>)> {
    // A tolerated target that names nothing (`judge_guarded_target`), or
    // whose evaluation fails for an excusable cause
    // (`excusable_target_failure`), is left as written and the pass is run
    // again without it.
    let judge = TargetJudge::new(tolerated, markdown.content());
    let skipped: std::cell::RefCell<Vec<std::ops::Range<usize>>> = std::cell::RefCell::new(Vec::new());
    let authored = markdown.loaded_source_context_for_errors();
    let missing_roots = |mark| {
        let roots = evaluator.missing_roots_since(mark);
        roots.iter().map(|root| (root.root.clone(), root_locus(authored.as_ref(), origin, markdown.content(), root))).collect()
    };
    let mut rewrite = loop {
        let unskipped = |span: std::ops::Range<usize>, source: Option<&str>| {
            if overlaps_any(&skipped.borrow(), &span) {
                return false;
            }
            if let Some(token) = judge.skips(evaluator, site, &span) {
                skipped.borrow_mut().push(token);
                return false;
            }
            select.is_none_or(|select| select(span, source))
        };
        let attempt_select: interpolation::rewrite::SpanSelection<'_> =
            if tolerated.is_empty() { select } else { Some(&unskipped) };
        // A template target's undeclared reads are judged as the body pass
        // judges its own; a whole value's are discarded as it is evaluated
        // (`evaluate_inclusion_target`).
        let mut guard =
            blocking_guard(report, options, Some(verdict), Some((evaluator.missing_root_mark(), &missing_roots)));
        let rewrite = rewrite_directive_targets(
            markdown.content(),
            Some(data),
            evaluator,
            markdown.frontmatter_line_count(),
            guard.as_deref_mut().map(|guard| guard as &mut dyn FnMut(&[ComposeWarning]) -> MarkdownResult<()>),
            site,
            attempt_select,
        );
        drop(guard);
        match rewrite {
            Ok(rewrite) => break rewrite,
            Err(failure)
                if excusable_target_failure(&failure.error)
                    && failure.span.as_ref().is_some_and(|span| {
                        tolerated.token_at(span).is_some() && !overlaps_any(&skipped.borrow(), span)
                    }) =>
            {
                let token = failure.span.as_ref().and_then(|span| tolerated.token_at(span)).expect("checked above");
                skipped.borrow_mut().push(token);
                drop(evaluator.take_missing_roots());
            }
            Err(failure) => return Err(anchor_authored_failure(markdown, origin, ranges, report, failure)),
        }
    };
    let skipped = skipped.into_inner();
    report.excused_targets.extend(judge.excused(&skipped, &rewrite.edits, &rewrite.output));
    // A skipped target's warning is about the authored token, quotes included.
    if let Some(context) = markdown.loaded_source_context_for_errors() {
        for (index, span) in std::mem::take(&mut rewrite.absent_targets) {
            if let Some(authored) = origin
                .and_then(|origin| origin.project(&span))
                .and_then(|range| AuthoredSpan::locate(&context.content, range))
            {
                let warning = rewrite.warnings[index].clone();
                rewrite.warnings[index] = warning.at_authored(Some(context.display.clone()), &authored);
            }
        }
    }
    Ok((rewrite, skipped))
}

/// Anchors a body failure to its authored span when `origin` proves one, and
/// gives a failure inside a repeated copy (`ranges`) that copy's items. The
/// warnings the rewrite reported before failing go to `report` first, so the
/// failed document keeps them.
///
/// `origin` maps the text the failing span indexes back to the loaded
/// document. An expression inside text an earlier stage inserted (an authored
/// replacement value) has no origin and keeps its file-only presentation
/// instead of a guessed position.
fn anchor_authored_failure(
    markdown: &Markdown,
    origin: Option<&BodyOrigin>,
    ranges: &ScopeRanges,
    report: &mut ComposeReport,
    failure: interpolation::LocatedInterpolationError,
) -> MarkdownError {
    let interpolation::LocatedInterpolationError { error, span, warnings } = failure;
    report.add_warnings(warnings);
    let mut error = *error;
    if let Some(context) = markdown.loaded_source_context_for_errors()
        && let Some(authored) = span
            .clone()
            .zip(origin)
            .and_then(|(span, origin)| origin.project(&span))
            .and_then(|range| AuthoredSpan::locate(&context.content, range))
    {
        error = error.with_authored_span(context, authored);
    }
    // A target refused before its directive runs (a bound file escaping its
    // boundary, `directive_targets::bound_target_text`) names the target's
    // place, as the directive's own target failure does.
    error = match (error, span.as_ref()) {
        (MarkdownError::Transclusion(inner), Some(span)) => {
            let site = super::super::site_scope::DirectiveSite::of_span(markdown, origin, span);
            let site = super::super::transclusion::InclusionSite::of_directive(markdown, &site);
            MarkdownError::Transclusion(Box::new(inner.at_inclusion(site)))
        }
        (other, _) => other,
    };
    match span {
        Some(span) => super::super::site_scope::scope_failure(error, markdown, origin, ranges, span),
        None => error,
    }
}

/// [`ResolvingLookup`](state::ResolvingLookup) that can answer an uncaptured
/// group with `null` (see `ComposeOptions::defer_missing_runtime_context`).
///
/// A projection-invariant failure is never deferred: it is a Darkmatter bug,
/// not a verdict a later pass could reach differently.
struct DeferrableLookup<'a> {
    inner: state::ResolvingLookup<'a>,
    defer_not_captured: bool,
}

/// A [`DeferrableLookup`] for the lookup parity inventory
/// (`compose::tests::lookup_parity`).
#[cfg(test)]
pub(crate) fn deferrable_lookup_for_tests<'a>(
    state: &'a crate::markdown::compose::EffectiveState,
    resolution_context: ResolutionContext,
) -> impl EvaluationLookup + 'a {
    DeferrableLookup {
        inner: state::ResolvingLookup::new(state, resolution_context),
        defer_not_captured: true,
    }
}

impl EvaluationLookup for DeferrableLookup<'_> {
    fn get(&self, path: &str) -> Option<Value> {
        self.inner.get(path)
    }

    fn resolve(&self, path: &str) -> Result<ResolvedBinding, ExpressionError> {
        match self.inner.resolve(path) {
            Err(ExpressionError::ContextNotCaptured { .. }) if self.defer_not_captured => {
                Ok(ResolvedBinding::classify(path, None))
            }
            other => other,
        }
    }

    fn binding_view(&self) -> Option<&BindingView> {
        self.inner.binding_view()
    }

    fn format_resolved(&self, path: &str, value: &Value) -> String {
        self.inner.format_resolved(path, value)
    }

    fn get_string(&self, path: &str) -> String {
        self.inner.get_string(path)
    }

    fn resolution_context(&self) -> Option<ResolutionContext> {
        self.inner.resolution_context()
    }

    fn resolution_context_ref(&self) -> Option<&ResolutionContext> {
        self.inner.resolution_context_ref()
    }

    fn is_valid_context_variable(&self, name: &str) -> bool {
        self.inner.is_valid_context_variable(name)
    }

    fn context_variable_names(&self) -> &[&'static str] {
        self.inner.context_variable_names()
    }

    fn begin_expression_scope(&self) {
        self.inner.begin_expression_scope();
    }
}

/// Resolves whether interpolation should process fenced/indented code blocks.
///
/// Inline code spans are always interpolated; this only governs fenced and
/// indented code blocks.
///
/// Checks (in priority order):
/// 1. `ComposeOptions::interpolate_code_blocks`
/// 2. Frontmatter `interpolate_code_blocks` key
pub(crate) fn resolve_interpolate_code_blocks(markdown: &Markdown, options: &crate::markdown::compose::ComposeRequest) -> bool {
    if options.interpolate_code_blocks {
        return true;
    }

    if let Ok(Some(value)) = markdown.fm_get::<bool>("interpolate_code_blocks") {
        return value;
    }

    false
}
