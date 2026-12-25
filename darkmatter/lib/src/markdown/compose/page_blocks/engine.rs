//! Engine for evaluating and rendering page block regions.

use std::ops::Range;

use super::types::{PageBlockError, PageBlockRegion};
use crate::markdown::compose::conditions::{self, AuthoredGuards, ConditionSite, Gate};
use crate::markdown::compose::site_scope::AuthoredOpener;
use crate::markdown::compose::expression::EvaluationLookup;
use crate::markdown::compose::ComposeReport;
use crate::markdown::compose::body_origin::TextEdit;
use crate::markdown::compose::call_precheck::condition_start;
use crate::markdown::compose::expression::absence::Observation;
use crate::markdown::compose::member_sites::BodyMembers;
use crate::markdown::compose::context::report::CandidateLocus;
use biscuit_terminal::errors::SourceContext;
use tracing::debug;

/// Renders page blocks by evaluating conditions and splicing content.
///
/// Walks the parsed region tree in source order, evaluates each block's
/// `when` condition, and produces output with true blocks' body content
/// preserved and false blocks removed entirely.
pub fn render_page_blocks<L: EvaluationLookup>(
    content: &str,
    regions: &[PageBlockRegion],
    state: &L,
    report: &mut ComposeReport,
    ctx: SourceContext,
) -> Result<String, PageBlockError> {
    render_page_blocks_with_edits(content, regions, state, report, ctx, &|_| None, None, None, &mut |_| false)
        .map(|rendered| rendered.map_or_else(String::new, |rendered| rendered.output))
}

/// What [`render_page_blocks_with_edits`] produced.
pub(crate) struct RenderedBlocks {
    pub output: String,
    /// The edits the rendering made to `content`, in source order.
    pub edits: Vec<TextEdit>,
    /// The regions of `content` a dry run could not decide and kept as
    /// written, in source order. No edit touches one.
    pub unchecked: Vec<Range<usize>>,
}

/// [`render_page_blocks`], also returning the edits the rendering made to
/// `content` in source order: a false block's whole region and a true block's
/// opening and closing directive lines, each replaced by nothing.
///
/// `stop` is asked before each condition is evaluated and after each false
/// one, given the report so far; `Ok(None)` means it answered `true` and no
/// later condition ran.
/// `opener` is the [`authored_opener`](crate::markdown::compose::site_scope::authored_opener)
/// of a region's span, when the body's map proves one. `members` turns the
/// member selectors a condition reached into warnings. `guards` reports a
/// false condition that is always false.
#[allow(clippy::too_many_arguments)]
pub(crate) fn render_page_blocks_with_edits<L: EvaluationLookup>(
    content: &str,
    regions: &[PageBlockRegion],
    state: &L,
    report: &mut ComposeReport,
    ctx: SourceContext,
    opener: AuthoredOpener<'_>,
    members: Option<&BodyMembers<'_>>,
    guards: Option<AuthoredGuards<'_>>,
    stop: &mut dyn FnMut(&ComposeReport) -> bool,
) -> Result<Option<RenderedBlocks>, PageBlockError> {
    debug!(region_count = regions.len(), "page_blocks: rendering");

    let mut edits = Vec::new();
    let mut unchecked = Vec::new();
    let mut output = String::with_capacity(content.len());
    let mut cursor = 0;

    for region in regions {
        // Append literal text before this block
        output.push_str(&content[cursor..region.span.start]);

        let condition = match &region.options.when_expr {
            Some(expr) => {
                let site = ConditionSite { span: &region.span, body_line: region.start_line, opener, current: &|| ctx.clone() };
                for warning in
                    conditions::collect_condition_context_warnings(expr, state, "condition")
                {
                    report.add_warning(site.locate_warning(warning));
                }
                if stop(report) {
                    return Ok(None);
                }
                match evaluate_when(content, &region.span, region.start_line, expr, &site, state, report, members, guards)? {
                    // A false condition may have reported itself always false.
                    Some(false) if stop(report) => return Ok(None),
                    Some(condition) => condition,
                    // A dry run cannot decide it: the region stays as written.
                    None => {
                        unchecked.push(region.span.clone());
                        output.push_str(&content[region.span.clone()]);
                        cursor = region.span.end;
                        continue;
                    }
                }
            }
            None => true, // No when → treated as enabled
        };

        if condition {
            // Render body, recursively processing nested children
            removed(&mut edits, region.span.start..region.body_span.start);
            let Some(body) = render_body(
                content,
                &region.body_span,
                &region.children,
                state,
                report,
                &ctx,
                opener,
                members,
                guards,
                &mut edits,
                &mut unchecked,
                stop,
            )?
            else {
                return Ok(None);
            };
            removed(&mut edits, region.body_span.end..region.span.end);
            output.push_str(&body);
            report.page_blocks_rendered += 1;
        } else {
            // False block: append nothing
            removed(&mut edits, region.span.clone());
            report.page_blocks_skipped += 1;
            // Located only now: resolving the authored opener reads the
            // filesystem, and only an excluded block is evidence.
            if let Some(condition) = &region.options.when_expr {
                let site = ConditionSite { span: &region.span, body_line: region.start_line, opener, current: &|| ctx.clone() };
                report.excluded_blocks.push(site.excluded_block(condition));
            }
        }

        cursor = region.span.end;
    }

    // Append trailing content after the last block
    output.push_str(&content[cursor..]);

    unchecked.sort_by_key(|range| range.start);
    Ok(Some(RenderedBlocks { output, edits, unchecked }))
}

/// Evaluates the `when` condition `expr` of the region at `span` (on
/// one-based body `line`), adding the undeclared reads and the reached
/// undeclared members it reported to `report`, a failing condition's
/// included, and its always-false warning. `None` when a dry run cannot
/// decide it: the condition reads a value only an effect can produce, and
/// the deferral is recorded.
#[allow(clippy::too_many_arguments)]
fn evaluate_when<L: EvaluationLookup>(
    content: &str,
    span: &Range<usize>,
    line: usize,
    expr: &str,
    site: &ConditionSite<'_>,
    state: &L,
    report: &mut ComposeReport,
    members: Option<&BodyMembers<'_>>,
    guards: Option<AuthoredGuards<'_>>,
) -> Result<Option<bool>, PageBlockError> {
    let mut observation = Observation::default();
    let condition = site.evaluate_gate(expr, state, &mut observation, guards, Gate::Region(span), report);
    report.add_unknown_root_candidates("condition", std::mem::take(&mut observation.roots), |_| {
        CandidateLocus::BodyLine(line)
    });
    if let Some(members) = members {
        let start = condition_start(content, span.start, expr);
        report.add_warnings(members.warnings(start, expr, &mut observation));
    }
    match condition {
        Err(conditions::ConditionError::Eval { cause, .. }) if cause.unavailable_reason().is_some() => {
            if let (Some(session), Some(reason)) =
                (state.resolution_context_ref().and_then(|context| context.passive.as_ref()), cause.unavailable_reason())
            {
                session.record(crate::markdown::compose::passive::Deferral {
                    construct: crate::markdown::compose::passive::DeferredConstruct::BlockCondition,
                    reason: reason.clone(),
                    authored: expr.to_string(),
                    key: None,
                    line: Some(site.located().1),
                });
            }
            Ok(None)
        }
        condition => Ok(Some(condition?)),
    }
}

fn removed(edits: &mut Vec<TextEdit>, range: Range<usize>) {
    if !range.is_empty() {
        edits.push(TextEdit::authored(range, 0));
    }
}

/// Renders the body of a block, recursively processing nested child blocks;
/// `None` when `stop` ended the rendering.
#[allow(clippy::too_many_arguments)]
fn render_body<L: EvaluationLookup>(
    content: &str,
    body_span: &Range<usize>,
    children: &[PageBlockRegion],
    state: &L,
    report: &mut ComposeReport,
    ctx: &SourceContext,
    opener: AuthoredOpener<'_>,
    members: Option<&BodyMembers<'_>>,
    guards: Option<AuthoredGuards<'_>>,
    edits: &mut Vec<TextEdit>,
    unchecked: &mut Vec<Range<usize>>,
    stop: &mut dyn FnMut(&ComposeReport) -> bool,
) -> Result<Option<String>, PageBlockError> {
    if children.is_empty() {
        return Ok(Some(content[body_span.clone()].to_string()));
    }

    let mut output = String::new();
    let mut cursor = body_span.start;

    for child in children {
        // Append text between cursor and child block
        output.push_str(&content[cursor..child.span.start]);

        let condition = match &child.options.when_expr {
            Some(expr) => {
                let site = ConditionSite { span: &child.span, body_line: child.start_line, opener, current: &|| ctx.clone() };
                for warning in
                    conditions::collect_condition_context_warnings(expr, state, "condition")
                {
                    report.add_warning(site.locate_warning(warning));
                }
                if stop(report) {
                    return Ok(None);
                }
                match evaluate_when(content, &child.span, child.start_line, expr, &site, state, report, members, guards)? {
                    Some(false) if stop(report) => return Ok(None),
                    Some(condition) => condition,
                    None => {
                        unchecked.push(child.span.clone());
                        output.push_str(&content[child.span.clone()]);
                        cursor = child.span.end;
                        continue;
                    }
                }
            }
            None => true,
        };

        if condition {
            removed(edits, child.span.start..child.body_span.start);
            let Some(body) = render_body(
                content,
                &child.body_span,
                &child.children,
                state,
                report,
                ctx,
                opener,
                members,
                guards,
                edits,
                unchecked,
                stop,
            )?
            else {
                return Ok(None);
            };
            removed(edits, child.body_span.end..child.span.end);
            output.push_str(&body);
            report.page_blocks_rendered += 1;
        } else {
            removed(edits, child.span.clone());
            report.page_blocks_skipped += 1;
        }

        cursor = child.span.end;
    }

    // Append remaining body content after the last child
    output.push_str(&content[cursor..body_span.end]);

    Ok(Some(output))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::page_blocks::parser::parse_page_blocks;
    use crate::markdown::compose::{ComposeContext, EffectiveState, EffectiveStateBuilder};
    use serde_json::json;

    fn state_with(data: serde_json::Value) -> EffectiveState {
        let fm: serde_json::Map<String, serde_json::Value> = match data {
            serde_json::Value::Object(map) => map.into_iter().collect(),
            _ => serde_json::Map::new(),
        };
        EffectiveStateBuilder::new()
            .with_frontmatter(fm)
            .with_context(ComposeContext::fixed_for_testing())
            .build()
            .unwrap()
    }

    fn render(content: &str, state: &EffectiveState) -> (String, ComposeReport) {
        use std::path::PathBuf;
        use std::sync::Arc;
        let source = SourceContext::new(
            PathBuf::from("/test.md"),
            PathBuf::from("test.md"),
            Arc::from(content),
        );
        let regions = parse_page_blocks(content, source.clone()).unwrap();
        let mut report = ComposeReport::default();
        let output = render_page_blocks(content, &regions, state, &mut report, source).unwrap();
        (output, report)
    }

    #[test]
    fn when_true_preserves_body() {
        let content = "before\n::block when=\"flag\"\nbody\n::end-block\nafter\n";
        let state = state_with(json!({"flag": true}));
        let (output, report) = render(content, &state);
        assert_eq!(output, "before\nbody\nafter\n");
        assert_eq!(report.page_blocks_rendered, 1);
        assert_eq!(report.page_blocks_skipped, 0);
    }

    #[test]
    fn when_false_removes_block() {
        let content = "before\n::block when=\"flag\"\nbody\n::end-block\nafter\n";
        let state = state_with(json!({"flag": false}));
        let (output, report) = render(content, &state);
        assert_eq!(output, "before\nafter\n");
        assert_eq!(report.page_blocks_rendered, 0);
        assert_eq!(report.page_blocks_skipped, 1);
    }

    #[test]
    fn when_omitted_treated_as_true() {
        let content = "::block\nbody\n::end-block\n";
        let state = state_with(json!({}));
        let (output, report) = render(content, &state);
        assert_eq!(output, "body\n");
        assert_eq!(report.page_blocks_rendered, 1);
    }

    #[test]
    fn frontmatter_variable_resolution() {
        let content = "::block when=\"state == 'foo'\"\nfoo content\n::end-block\n";
        let state = state_with(json!({"state": "foo"}));
        let (output, _) = render(content, &state);
        assert_eq!(output, "foo content\n");
    }

    #[test]
    fn env_variable_resolution() {
        let content = "::block when=\"env.AGENT\"\nagent content\n::end-block\n";
        let mut ctx = ComposeContext::fixed_for_testing();
        ctx.env_mut()
            .insert("AGENT".to_string(), "claude".to_string());
        let state = EffectiveStateBuilder::new()
            .with_frontmatter(serde_json::Map::new())
            .with_context(ctx)
            .build()
            .unwrap();

        let source = SourceContext::new(
            std::path::PathBuf::from("/test.md"),
            std::path::PathBuf::from("test.md"),
            std::sync::Arc::from(content),
        );
        let regions = parse_page_blocks(content, source.clone()).unwrap();
        let mut report = ComposeReport::default();
        let output = render_page_blocks(content, &regions, &state, &mut report, source).unwrap();
        assert_eq!(output, "agent content\n");
    }

    #[test]
    fn true_outer_false_inner() {
        let content = "::block when=\"outer\"\nouter body\n::block when=\"inner\"\ninner body\n::end-block\nouter tail\n::end-block\n";
        let state = state_with(json!({"outer": true, "inner": false}));
        let (output, report) = render(content, &state);
        assert_eq!(output, "outer body\nouter tail\n");
        assert_eq!(report.page_blocks_rendered, 1);
        assert_eq!(report.page_blocks_skipped, 1);
    }

    #[test]
    fn false_outer_skips_everything() {
        let content = "::block when=\"outer\"\nouter body\n::block when=\"inner\"\ninner body\n::end-block\n::end-block\n";
        let state = state_with(json!({"outer": false, "inner": true}));
        let (output, report) = render(content, &state);
        assert_eq!(output, "");
        assert_eq!(report.page_blocks_rendered, 0);
        // Only the outer block is counted as skipped; inner is never evaluated
        assert_eq!(report.page_blocks_skipped, 1);
    }

    #[test]
    fn content_preserved_byte_for_byte() {
        let content = "aaa\n::block when=\"x\"\nbbb\n::end-block\nccc\n::block when=\"y\"\nddd\n::end-block\neee\n";
        let state = state_with(json!({"x": true, "y": true}));
        let (output, _) = render(content, &state);
        assert_eq!(output, "aaa\nbbb\nccc\nddd\neee\n");
    }

    #[test]
    fn report_counters_incremented() {
        let content = "::block when=\"a\"\nA\n::end-block\n::block when=\"b\"\nB\n::end-block\n::block when=\"c\"\nC\n::end-block\n";
        let state = state_with(json!({"a": true, "b": false, "c": true}));
        let (_, report) = render(content, &state);
        assert_eq!(report.page_blocks_rendered, 2);
        assert_eq!(report.page_blocks_skipped, 1);
    }

    #[test]
    fn condition_parse_error_propagates() {
        let content = "::block when=\"==\"\nbody\n::end-block\n";
        let state = state_with(json!({}));
        let source = SourceContext::new(
            std::path::PathBuf::from("/test.md"),
            std::path::PathBuf::from("test.md"),
            std::sync::Arc::from(content),
        );
        let regions = parse_page_blocks(content, source.clone()).unwrap();
        let mut report = ComposeReport::default();
        let result = render_page_blocks(content, &regions, &state, &mut report, source);
        assert!(result.is_err());
        assert!(matches!(result.unwrap_err(), PageBlockError::Condition(_)));
    }

    // ── Edge case regression tests ──────────────────────────────────────

    #[test]
    fn empty_block_body_true() {
        let content = "before\n::block when=\"x\"\n::end-block\nafter\n";
        let state = state_with(json!({"x": true}));
        let (output, report) = render(content, &state);
        assert_eq!(output, "before\nafter\n");
        assert_eq!(report.page_blocks_rendered, 1);
    }

    #[test]
    fn block_at_start_of_file() {
        let content = "::block when=\"x\"\nfirst\n::end-block\nrest\n";
        let state = state_with(json!({"x": true}));
        let (output, _) = render(content, &state);
        assert_eq!(output, "first\nrest\n");
    }

    #[test]
    fn block_at_end_of_file() {
        let content = "start\n::block when=\"x\"\nlast\n::end-block";
        let state = state_with(json!({"x": true}));
        let (output, _) = render(content, &state);
        assert_eq!(output, "start\nlast\n");
    }

    #[test]
    fn adjacent_blocks_mixed_conditions() {
        let content = "::block when=\"a\"\nA\n::end-block\n::block when=\"b\"\nB\n::end-block\n::block when=\"c\"\nC\n::end-block\n";
        let state = state_with(json!({"a": false, "b": true, "c": false}));
        let (output, report) = render(content, &state);
        assert_eq!(output, "B\n");
        assert_eq!(report.page_blocks_rendered, 1);
        assert_eq!(report.page_blocks_skipped, 2);
    }

    /// The reported edits describe the rendering exactly: replaying them on
    /// the input reproduces the output, nested and false blocks included.
    #[test]
    fn reported_edits_replay_to_the_rendered_output() {
        use std::path::PathBuf;
        let content = "a\n::block when=\"t\"\nB\n::block when=\"f\"\nC\n::end-block\nD\n::end-block\nE\n::block when=\"f\"\nF\n::end-block\nG\n";
        let state = state_with(json!({"t": true, "f": false}));
        let source = SourceContext::new(PathBuf::from("/test.md"), PathBuf::from("test.md"), content);
        let regions = parse_page_blocks(content, source.clone()).unwrap();
        let mut report = ComposeReport::default();
        let RenderedBlocks { output, edits, unchecked } =
            render_page_blocks_with_edits(content, &regions, &state, &mut report, source, &|_| None, None, None, &mut |_| false)
                .unwrap()
                .expect("nothing stops the rendering");
        assert!(unchecked.is_empty(), "every condition was decided");

        let mut replayed = String::new();
        let mut cursor = 0;
        for edit in &edits {
            assert!(edit.range.start >= cursor, "edits are sorted and disjoint: {edits:?}");
            assert_eq!(edit.replacement_len, 0);
            replayed.push_str(&content[cursor..edit.range.start]);
            cursor = edit.range.end;
        }
        replayed.push_str(&content[cursor..]);
        assert_eq!(output, "a\nB\nD\nE\nG\n");
        assert_eq!(replayed, output);
    }

    #[test]
    fn deeply_nested_three_levels_all_true() {
        let content =
            "::block\nL1\n::block\nL2\n::block\nL3\n::end-block\n::end-block\n::end-block\n";
        let state = state_with(json!({}));
        let (output, report) = render(content, &state);
        assert_eq!(output, "L1\nL2\nL3\n");
        assert_eq!(report.page_blocks_rendered, 3);
    }

    #[test]
    fn no_blocks_returns_content_unchanged() {
        let content = "just plain text\nno blocks here\n";
        let state = state_with(json!({}));
        let (output, report) = render(content, &state);
        assert_eq!(output, content);
        assert_eq!(report.page_blocks_rendered, 0);
        assert_eq!(report.page_blocks_skipped, 0);
    }
}
