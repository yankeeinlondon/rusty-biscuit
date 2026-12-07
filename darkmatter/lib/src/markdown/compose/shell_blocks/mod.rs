//! Shell Blocks — block-level shell command execution.
//!
//! This module provides `::shell-block` / `::end-block` directives that
//! execute multiple shell commands sequentially and render their combined
//! output.

pub mod body;
pub mod parser;
pub mod render;
pub mod types;

pub use types::ShellBlockError;

use crate::markdown::compose::shell_expansion::syntax::{ShellSyntax, ShellSyntaxRule};
use super::shell_expansion::site::{SiteFrame, SiteScope, TemplateSite, prepare_refreshed_site, prepare_site};
use super::shell_expansion::template::HoleEvaluator;
use super::shell_expansion::types::{ShellCommandOrigin, ShellDirective, ShellExpansionError, ShellExpansionRuntime};
use super::shell_expansion::execute_prepared_directive;
use super::ComposeReport;
use super::body_origin::{AuthoredBody, DataRanges, EditOrigin, TextEdit};
use std::path::PathBuf;
use types::{ShellBlockCommandResult, SourceExcerpt};

/// What a shell-block stage needs to read a command as a template: the
/// authored body, the scope its placeholders are typed in, and the state they
/// are read from.
pub(crate) struct BlockTemplates<'a> {
    pub authored: &'a AuthoredBody,
    /// The authored body's `::block when=` guards and `::map` / `::filter`
    /// bodies; a command is typed inside those around it, as discovery typed
    /// it.
    pub scopes: super::collection_blocks::BodyScopes,
    pub scope: SiteScope<'a>,
    pub evaluator: &'a dyn HoleEvaluator,
    /// Told which block or command is read, so a repeated body's placeholders
    /// read the copy's frame and failures retain their authored site.
    pub site: Option<&'a dyn super::site_scope::SiteHook>,
    /// The authored document, for template diagnostics.
    pub ctx: biscuit_terminal::errors::SourceContext,
}

impl BlockTemplates<'_> {
    /// The authored commands of the block `pair` of `content`, with the
    /// current offset of each command and the authored 1-based line of the
    /// block's opener, or `None` when those sites cannot be traced back.
    fn authored_commands(
        &self,
        content: &str,
        pair: &super::block_pairs::BlockPair,
    ) -> Option<(Vec<(body::RawShellCommand, usize)>, usize)> {
        let start = self.authored.project(content, &(pair.span.start..pair.span.start + 1))?.start;
        let text = self.authored.text();
        let authored = super::block_pairs::scan_block_pairs_in(text, None)
            .ok()?
            .into_iter()
            .find(|candidate| candidate.span.start == start)?;
        let (commands, dangling) =
            body::group_logical_commands(&text[authored.body_span.clone()], authored.start_line + 1);
        if dangling.is_some() {
            return None;
        }
        // Interpolated arguments may contain newlines. Match each command's
        // authored start rather than assuming its physical line stayed put.
        let mut offsets = std::collections::BTreeMap::new();
        let mut offset = pair.body_span.start;
        for line in content[pair.body_span.clone()].split_inclusive('\n') {
            let bare = super::parse_utils::strip_blockquote_prefix(line);
            let start = offset + line.len() - bare.len();
            if start < offset + line.len()
                && let Some(span) = self.authored.project(content, &(start..start + 1))
            {
                offsets.insert(span.start, start);
            }
            offset += line.len();
        }
        let commands = commands.into_iter().map(|command| {
            let offset = *offsets.get(&(authored.body_span.start + command.physical_span.start))?;
            Some((command, offset))
        }).collect::<Option<Vec<_>>>()?;
        Some((commands, authored.start_line))
    }
}

/// Extract source file path from compose options.
fn source_file_from_options(options: &crate::markdown::compose::ComposeRequest) -> Option<PathBuf> {
    match &options.source {
        super::ComposeSource::File(path) => Some(path.clone()),
        _ => None,
    }
}

/// Run the shell blocks stage on the given content.
///
/// Returns the transformed content and a compose report.
#[cfg(test)]
pub(crate) fn run_shell_blocks_stage(
    content: &str,
    options: &crate::markdown::compose::ComposeRequest,
    runtime: &mut ShellExpansionRuntime,
    ctx: &biscuit_terminal::errors::SourceContext,
    line_offset: usize,
) -> Result<(String, ComposeReport), ShellBlockError> {
    run_shell_blocks_stage_in(content, None, None, options, runtime, ctx, line_offset, None)
        .map(|(content, report, _)| (content, report))
}

/// [`run_shell_blocks_stage`] over a body whose `data` bytes were inserted by
/// an earlier stage, also returning the edits it made (each block's output is
/// data).
///
/// Block markers must be authored, and data may supply a command's arguments
/// but never split a command, join two, or supply an executable, chain
/// operator, or redirection.
///
/// `first`, when set, runs only the first block, leaving the rest as written;
/// `Some(true)` says its commands hold reads evaluated after an earlier
/// command ran (see [`prepare_refreshed_site`]).
///
/// With `templates`, a command whose authored text holds a placeholder may
/// also run as a template (see [`prepare_site`]), including when the values
/// interpolated into the block keep its text from parsing as commands.
///
/// Every error names the composed document's file (none for a document
/// without one), so a caller can tell the document's own block failures from
/// a transcluded child's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn run_shell_blocks_stage_in(
    content: &str,
    data: Option<&DataRanges>,
    templates: Option<&BlockTemplates<'_>>,
    options: &crate::markdown::compose::ComposeRequest,
    runtime: &mut ShellExpansionRuntime,
    ctx: &biscuit_terminal::errors::SourceContext,
    line_offset: usize,
    first: Option<bool>,
) -> Result<(String, ComposeReport, Vec<TextEdit>), ShellBlockError> {
    run_shell_blocks(content, data, templates, options, runtime, ctx, line_offset, first)
        .map_err(|error| error.with_source_file(source_file_from_options(options)))
}

#[allow(clippy::too_many_arguments)]
fn run_shell_blocks(
    content: &str,
    data: Option<&DataRanges>,
    templates: Option<&BlockTemplates<'_>>,
    options: &crate::markdown::compose::ComposeRequest,
    runtime: &mut ShellExpansionRuntime,
    ctx: &biscuit_terminal::errors::SourceContext,
    line_offset: usize,
    first: Option<bool>,
) -> Result<(String, ComposeReport, Vec<TextEdit>), ShellBlockError> {
    let source_file = source_file_from_options(options);

    // Scan for block pairs (both page and shell)
    let pairs = super::block_pairs::scan_block_pairs_in(content, data).map_err(|e| ShellBlockError::Parse {
        line: e.line() + line_offset,
        message: e.to_string(),
        excerpt: SourceExcerpt::default(),
        source_file: source_file.clone(),
        note: e.note_with(|line| Some(line + line_offset)).map(Into::into),
        authored: None,
        syntax: pair_syntax(&e),
    })?;

    // Filter for shell blocks only
    let mut shell_pairs: Vec<_> = pairs
        .into_iter()
        .filter(|p| matches!(p.kind, super::block_pairs::BlockOpenKind::Shell))
        .collect();
    if first.is_some() {
        shell_pairs.truncate(1);
    }

    if shell_pairs.is_empty() {
        return Ok((content.to_string(), ComposeReport::new(), Vec::new()));
    }


    let mut replacements = Vec::new();
    let mut report = ComposeReport::new();

    let site = templates.and_then(|templates| templates.site);
    // The entered offset is where a failure is reported: the opener for a
    // failure of the block itself, a command's own line once it is read or
    // run (the command lies in the same copy, so the frame is unchanged).
    let enter = |offset: usize| {
        if let Some(site) = site {
            site.enter(offset);
        }
    };

    for pair in shell_pairs {
        enter(pair.span.start);
        let region = parser::parse_shell_block_region(content, &pair).map_err(|error| error.shifted(line_offset))?;
        let body_text = &content[pair.body_span.clone()];
        let resolved = split_block_commands(body_text, pair.start_line + 1, line_offset).and_then(|commands| {
            if let Some(data) = data.filter(|data| data.intersects(&pair.body_span)) {
                reject_data_shaped_commands(
                    &commands,
                    &data.masked(content)[pair.body_span.clone()],
                    pair.start_line + 1,
                    body_text,
                    line_offset,
                    source_file.clone(),
                )?;
            }
            Ok(commands)
        });
        let block_start_line = pair.start_line + line_offset;
        let frame = |span: std::ops::Range<usize>| SiteFrame {
            span,
            indent: String::new(),
            error_handling: region.options.clone(),
            timeout_override: region.timeout_override,
            no_cache: region.no_cache,
        };
        let directive_of = |command: &types::ShellBlockCommand| ShellDirective {
            raw_command: command.raw_command.clone(),
            executable: command.executable.clone(),
            args: command.args.clone(),
            span: command.physical_span.clone(),
            // Opener indentation is applied once to the combined block output
            // at the splice boundary, not per command.
            indent: String::new(),
            origin: ShellCommandOrigin::ShellBlock {
                start_line: block_start_line,
                command_line: command.start_line + line_offset,
            },
            error_handling: region.options.clone(),
            timeout_override: region.timeout_override,
            no_cache: region.no_cache,
            pipeline: Some(command.pipeline.clone()),
            ctx: ctx.clone(),
        };

        // Each command as resolved bytes and, when its authored text holds a
        // placeholder, as a template site, with its line and its offset in
        // `content`.
        #[allow(clippy::type_complexity)]
        let mut commands: Vec<(
            Result<ShellDirective, ShellExpansionError>,
            Option<TemplateSite<'_>>,
            usize,
            usize,
        )> = Vec::new();
        let authored = templates.and_then(|templates| {
            templates
                .authored_commands(content, &pair)
                .map(|(commands, opener_line)| (templates, commands, opener_line))
        });
        match (resolved, authored) {
            (Ok(resolved), Some((templates, authored, opener_line))) if resolved.len() == authored.len() => {
                for (command, (raw, offset)) in resolved.iter().zip(authored) {
                    enter(offset);
                    let directive = directive_of(command);
                    let site = block_site(templates, &raw, opener_line, line_offset, frame(command.physical_span.clone()))?;
                    commands.push((Ok(directive), site, command.start_line, offset));
                }
            }
            (Ok(resolved), _) => {
                for command in &resolved {
                    let offset = pair.body_span.start + command.physical_span.start;
                    commands.push((Ok(directive_of(command)), None, command.start_line, offset));
                }
            }
            // The block's interpolated text no longer reads as commands: run
            // it from its authored text, a command with a placeholder as a
            // template and any other as its own (uninterpolated) bytes.
            (Err(error), Some((templates, authored, opener_line))) => {
                for (raw, offset) in authored {
                    let command_line = content[..offset].bytes().filter(|byte| *byte == b'\n').count() + 1;
                    enter(offset);
                    let site = block_site(templates, &raw, opener_line, line_offset, frame(raw.physical_span.clone()))?;
                    if site.is_some() {
                        let unread = ShellExpansionError::ParseDirective {
                            ctx: Box::new(ctx.clone()),
                            origin: ShellCommandOrigin::ShellBlock {
                                start_line: block_start_line,
                                command_line: command_line + line_offset,
                            },
                            message: "the block's interpolated text does not parse as commands".to_string(),
                            syntax: ShellSyntax::of(ShellSyntaxRule::InterpolatedTextUnparsed),
                        };
                        commands.push((Err(unread), site, command_line, offset));
                        continue;
                    }
                    if !super::expression::ExpressionFinder::scan_plain(&raw.raw_command).expressions.is_empty() {
                        // The block's text does not parse: a failure of the
                        // block, not of this command.
                        enter(pair.span.start);
                        return Err(error);
                    }
                    let single = split_block_commands(&raw.raw_command, command_line, line_offset)?;
                    for command in &single {
                        commands.push((Ok(directive_of(command)), None, command_line, offset));
                    }
                }
            }
            (Err(error), None) => return Err(error),
        }

        if commands.is_empty() {
            // Empty block body: replace with empty string
            replacements.push((pair.span.clone(), String::new()));
            report.shell_blocks_applied += 1;
            continue;
        }

        // Prepare all commands before executing any
        let mut prepared = Vec::new();
        for (directive, site, start_line, offset) in commands {
            enter(offset);
            let prepare = if first == Some(true) { prepare_refreshed_site } else { prepare_site };
            match prepare(directive, site.as_ref(), options, runtime) {
                Ok(p) => prepared.push((p, start_line, offset)),
                Err(e) => {
                    return Err(ShellBlockError::Command {
                        block_start_line,
                        command_line: start_line + line_offset,
                        partial_output: Box::new(Vec::new()),
                        excerpt: SourceExcerpt::from_text(
                            body_text,
                            start_line + line_offset,
                            pair.start_line + 1 + line_offset,
                            2,
                        ),
                        source: Box::new(e),
                        source_file: source_file.clone(),
                    });
                }
            }
        }

        // Execute sequentially
        let mut results = Vec::new();

        for (prep, start_line, offset) in prepared {
            enter(offset);
            match execute_prepared_directive(&prep, options, runtime) {
                Ok(execution) => {
                    results.push(ShellBlockCommandResult {
                        output: execution.combined_output(),
                    });
                    report.warnings.extend(execution.warnings);
                }
                Err(e) => {
                    // Check if this is an ExecutionFailed that might have been
                    // handled by ErrorHandling. execute_prepared_directive already
                    // applies error handling, so if we get an error here it's
                    // unhandled.
                    let partial: Vec<String> = results.iter().map(|r| r.output.clone()).collect();
                    return Err(ShellBlockError::Command {
                        block_start_line,
                        command_line: start_line + line_offset,
                        partial_output: Box::new(partial),
                        excerpt: SourceExcerpt::from_text(
                            body_text,
                            start_line + line_offset,
                            pair.start_line + 1 + line_offset,
                            2,
                        ),
                        source: Box::new(e),
                        source_file: source_file.clone(),
                    });
                }
            }
        }

        // Re-indent the combined block output to the opener's column so
        // generated lines stay nested under the surrounding list or block
        // quote. `indent_text` returns an empty rendered block unchanged, so an
        // empty block never becomes an indentation-only string.
        let output = super::indent::indent_text(
            &render::render_block_output(&results),
            &region.indent,
            None,
        );
        replacements.push((pair.span.clone(), output));
        report.shell_blocks_applied += 1;
    }

    // Apply replacements in reverse span order
    let mut new_content = content.to_string();
    let edits = super::body_origin::apply_replacements_with_edits(
        &mut new_content,
        replacements,
        EditOrigin::Data,
    );
    report.shell_approvals_used += runtime.take_recent_approval_count();
    report.warnings.extend(runtime.take_recent_warnings());

    Ok((new_content, report, edits))
}

/// The template site of one authored block command, or `None` when it has no
/// placeholder or is not a valid template.
fn block_site<'a>(
    templates: &BlockTemplates<'a>,
    raw: &body::RawShellCommand,
    opener_line: usize,
    line_offset: usize,
    frame: SiteFrame,
) -> Result<Option<TemplateSite<'a>>, ShellBlockError> {
    if super::expression::ExpressionFinder::scan_plain(&raw.raw_command).expressions.is_empty() {
        return Ok(None);
    }
    let origin = ShellCommandOrigin::ShellBlock {
        start_line: opener_line + line_offset,
        command_line: raw.start_line + line_offset,
    };
    templates
        .scope
        .site(
            &raw.raw_command,
            super::shell_expansion::template::parse_authored(&raw.raw_command),
            origin,
            templates.ctx.clone(),
            templates.evaluator,
            frame,
            &|types| templates.scopes.scope_at_line(types, raw.start_line),
        )
        .map_err(|error| ShellBlockError::Command {
            block_start_line: opener_line + line_offset,
            command_line: raw.start_line + line_offset,
            partial_output: Box::new(Vec::new()),
            excerpt: SourceExcerpt::default(),
            source: Box::new(error),
            source_file: None,
        })
}

/// [`body::split_logical_commands`] of a block body starting on body line
/// `body_start_line`, a failure counted past `line_offset` header lines as
/// every shell-block failure leaving the stage is.
pub(crate) fn split_block_commands(
    body_text: &str,
    body_start_line: usize,
    line_offset: usize,
) -> Result<Vec<types::ShellBlockCommand>, ShellBlockError> {
    body::split_logical_commands(body_text, body_start_line).map_err(|error| error.shifted(line_offset))
}

/// Fails when inserted data shaped a block's commands: split or joined a
/// command, or supplied an executable, chain operator, or redirection.
///
/// `masked_body` is the block body with every data byte masked; it splits
/// into the same commands as the real body unless data contributed a line
/// break, a continuation, or command structure.
/// How a block's opener and closer fail to pair, as the `pairing` token and
/// the lines' own text.
fn pair_syntax(error: &super::block_pairs::BlockPairError) -> ShellSyntax {
    use super::block_pairs::BlockPairError as E;
    let syntax = ShellSyntax::of(ShellSyntaxRule::BlockPairs);
    match error {
        E::UnmatchedEnd { .. } => syntax.with("pairing", "unopened").with("closer", "::end-block"),
        E::UnmatchedCollectionEnd { closer, .. } => syntax.with("pairing", "unopened").with("closer", *closer),
        E::CrossedClose { closer, open_text, .. } => {
            syntax.with("pairing", "crossed_close").with("closer", closer.clone()).with("opening", open_text.clone())
        }
        E::UnterminatedBlock { opening_text, .. } => syntax.with("pairing", "unclosed").with("opening", opening_text.clone()),
        E::TrailingContent { content, .. } => {
            syntax.with("pairing", "trailing_text").with("closer", "::end-block").with("found", content.clone())
        }
        E::TrailingCollectionContent { closer, content, .. } => {
            syntax.with("pairing", "trailing_text").with("closer", *closer).with("found", content.clone())
        }
        E::CollectionInShellBody { directive, .. } => syntax.with("pairing", "misplaced").with("found", directive.clone()),
    }
}

pub(crate) fn reject_data_shaped_commands(
    commands: &[types::ShellBlockCommand],
    masked_body: &str,
    body_start_line: usize,
    body_text: &str,
    line_offset: usize,
    source_file: Option<PathBuf>,
) -> Result<(), ShellBlockError> {
    let error = |line: usize, change: String, syntax: ShellSyntax| ShellBlockError::Parse {
        line: line + line_offset,
        message: format!(
            "inserted data {change}; interpolation may supply a command's arguments, never its \
             executable or structure"
        ),
        excerpt: SourceExcerpt::from_text(body_text, line, body_start_line, 2),
        source_file: source_file.clone(),
        note: None,
        authored: None,
        syntax,
    };
    let (masked_groups, _) = body::group_logical_commands(masked_body, body_start_line);
    let spans_match = masked_groups.len() == commands.len()
        && masked_groups
            .iter()
            .zip(commands)
            .all(|(masked, real)| masked.physical_span == real.physical_span);
    if !spans_match {
        let line = commands.first().map_or(body_start_line, |command| command.start_line);
        return Err(error(
            line,
            "splits or joins the block's commands".to_string(),
            ShellSyntax::of(ShellSyntaxRule::InterpolationChangedShape).with("change", "commands"),
        ));
    }
    let ctx = biscuit_terminal::errors::SourceContext::new(
        PathBuf::from("<shell-block>"),
        PathBuf::from("<shell-block>"),
        masked_body.to_string(),
    );
    for (masked, real) in masked_groups.iter().zip(commands) {
        if let Some((change, syntax)) = super::shell_expansion::parser::data_changed_shape(
            &real.pipeline,
            &masked.raw_command,
            false,
            &ctx,
        ) {
            return Err(error(real.start_line, change, syntax));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::markdown::compose::{ComposeOptions, ComposeRequest, test_request};
    use crate::markdown::compose::shell_expansion::types::{
        ShellApprovalDecision, ShellApprovalHandler, ShellApprovalRequest, ShellExpansionOptions,
        ShellTimeoutBehavior,
    };
    use std::sync::Arc;
    use tempfile::TempDir;

    fn test_ctx() -> biscuit_terminal::errors::SourceContext {
        biscuit_terminal::errors::SourceContext::new(
            std::path::PathBuf::from("/test"),
            std::path::PathBuf::from("test"),
            String::new(),
        )
    }

    struct AllowAllHandler;

    impl ShellApprovalHandler for AllowAllHandler {
        fn approve(
            &self,
            _request: ShellApprovalRequest,
        ) -> Result<ShellApprovalDecision, crate::markdown::compose::ShellExpansionError> {
            Ok(ShellApprovalDecision::AllowOnce)
        }
    }

    struct DenyAllHandler;

    impl ShellApprovalHandler for DenyAllHandler {
        fn approve(
            &self,
            _request: ShellApprovalRequest,
        ) -> Result<ShellApprovalDecision, crate::markdown::compose::ShellExpansionError> {
            Ok(ShellApprovalDecision::Deny)
        }
    }

    /// Handler that denies commands containing "deny-me" in the raw command.
    struct DenyMatchingHandler {
        pattern: String,
    }

    impl ShellApprovalHandler for DenyMatchingHandler {
        fn approve(
            &self,
            request: ShellApprovalRequest,
        ) -> Result<ShellApprovalDecision, crate::markdown::compose::ShellExpansionError> {
            if request.raw_command.contains(&self.pattern) {
                Ok(ShellApprovalDecision::Deny)
            } else {
                Ok(ShellApprovalDecision::AllowOnce)
            }
        }
    }

    fn test_options_with_handler(
        handler: Arc<dyn ShellApprovalHandler>,
    ) -> (ComposeRequest, TempDir) {
        let temp_dir = TempDir::new().unwrap();
        let options = test_request(
            ComposeOptions::new()
                .with_shell_approval_handler(handler)
                .with_config_snapshot(crate::markdown::compose::shell_expansion::test_shell_config(temp_dir.path(), &[]))
                .with_shell_working_directory(std::env::current_dir().unwrap()),
        );
        (options, temp_dir)
    }

    #[test]
    fn no_shell_blocks() {
        let content = "# Hello\n\nNo blocks here.\n";
        let options = test_request(ComposeOptions::new());
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(result, content);
        assert_eq!(report.shell_blocks_applied, 0);
    }

    /// T7 — `::shell-block no_cache=true` runs every command fresh: two
    /// `uuidgen` lines in one block yield distinct values.
    #[test]
    fn shell_block_no_cache_executes_fresh() {
        if which::which("uuidgen").is_err() {
            return;
        }
        let content = "::shell-block no_cache=true\nuuidgen\nuuidgen\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, _report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        let ids: Vec<&str> = result.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        assert_eq!(ids.len(), 2, "expected two output lines: {result:?}");
        assert_ne!(ids[0], ids[1], "no_cache=true must yield distinct values");
    }

    /// Default caching collapses identical commands across a shell block.
    #[test]
    fn shell_block_caches_by_default() {
        if which::which("uuidgen").is_err() {
            return;
        }
        let content = "::shell-block\nuuidgen\nuuidgen\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, _report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        let ids: Vec<&str> = result.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        assert_eq!(ids.len(), 2, "expected two output lines: {result:?}");
        assert_eq!(ids[0], ids[1], "cached command must share one value");
    }

    #[test]
    fn empty_shell_block() {
        let content = "::shell-block\n::end-block\n";
        let options = test_request(ComposeOptions::new());
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(result, "");
        assert_eq!(report.shell_blocks_applied, 1);
    }

    #[test]
    fn single_command_block() {
        let content = "::shell-block\necho hello\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(result.trim(), "hello");
        assert_eq!(report.shell_blocks_applied, 1);
    }

    #[test]
    fn multiple_commands() {
        let content = "::shell-block\necho hello\necho world\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        // Each command's output is concatenated verbatim; the line break between
        // them is each `echo`'s own trailing newline, not an inserted blank line.
        assert_eq!(result, "hello\nworld\n");
        assert_eq!(report.shell_blocks_applied, 1);
    }

    #[test]
    fn pipeline_command_block() {
        let content = "::shell-block\necho first && echo second\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(result, "first\n\nsecond\n");
        assert_eq!(report.shell_blocks_applied, 1);
    }

    #[test]
    fn pipeline_command_block_supports_stdout_null_redirect() {
        let content = "::shell-block\necho hidden > /dev/null && echo visible\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(result, "visible\n");
        assert_eq!(report.shell_blocks_applied, 1);
    }

    #[test]
    fn denial_prevents_execution() {
        let content = "::shell-block\necho hello\necho world\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(DenyAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let result = run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0);
        assert!(result.is_err());
    }

    #[test]
    fn denial_of_second_command_prevents_first_execution() {
        // All commands are prepared before any execute. If command 2 is denied
        // during preparation, command 1 must never execute.
        let content = "::shell-block\necho cmd1\necho deny-me\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(DenyMatchingHandler {
            pattern: "deny-me".to_string(),
        }));
        let mut runtime = ShellExpansionRuntime::new();
        let err = run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap_err();
        // The error should be about the second command being denied
        let msg = err.to_string();
        assert!(
            msg.contains("denied") || msg.contains("Approval"),
            "Expected denial error, got: {msg}"
        );
        // Command 1 should NOT have executed — no "cmd1" in output
        // (The function returns an error, so there's no output at all)
    }

    #[test]
    fn multiple_sibling_blocks() {
        let content = "::shell-block\necho a\n::end-block\n\n::shell-block\necho b\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(report.shell_blocks_applied, 2);
        assert!(result.contains("a"));
        assert!(result.contains("b"));
    }

    #[test]
    fn when_error_per_command() {
        let content =
            "::shell-block when_error=\"fallback\"\necho hello\nfalse\necho world\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(report.shell_blocks_applied, 1);
        // "hello" succeeds, "false" fails and is replaced with "fallback", "echo world" runs
        assert!(result.contains("hello"));
        assert!(result.contains("fallback"));
        assert!(result.contains("world"));
    }

    #[test]
    fn unhandled_failure_preserves_partial_output() {
        let content = "::shell-block\necho hello\nfalse\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let err = run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap_err();
        match err {
            ShellBlockError::Command { partial_output, .. } => {
                assert_eq!(partial_output.len(), 1);
                assert_eq!(partial_output[0].trim(), "hello");
            }
            other => panic!("Expected Command error, got: {other:?}"),
        }
    }

    #[test]
    fn timeout_override() {
        let content = "::shell-block timeout=1\nsleep 5\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let err = run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap_err();
        assert!(
            err.to_string().contains("timed out"),
            "Expected timeout error: {err}"
        );
    }

    #[test]
    fn pipeline_timeout_fallback_emits_warning() {
        // One timeout budget covers every `&&` segment, so `echo after` has to
        // spawn and exit inside it as well. A tight budget makes the second
        // segment time out too under parallel-suite load — the sleep must
        // overshoot the timeout by a wide margin, and the timeout must leave
        // room for a slow process spawn. The sleeping child is killed at the
        // timeout, so its length costs no wall clock.
        let content = "::shell-block\nsleep 10 && echo after\n::end-block\n";
        let temp_dir = TempDir::new().unwrap();
        let options = test_request(ComposeOptions::new().with_config_snapshot(crate::markdown::compose::shell_expansion::test_shell_config(temp_dir.path(), &[])).with_shell(ShellExpansionOptions {
            timeout: std::time::Duration::from_secs(1),
            timeout_behavior: ShellTimeoutBehavior::EmptyString,
            approval_handler: Some(Arc::new(AllowAllHandler)),
            ..Default::default()
        }));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert!(result.contains("after"));
        assert_eq!(report.warnings.len(), 1);
        assert!(report.warnings[0].message.contains("timed out"));
    }

    // ── Phase 4 edge-case tests ───────────────────────────────────────

    #[test]
    fn unterminated_shell_block() {
        let content = "::shell-block\necho hello\n";
        let options = test_request(ComposeOptions::new());
        let mut runtime = ShellExpansionRuntime::new();
        let err = run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("Unterminated") || msg.contains("parse error"),
            "Expected unterminated error: {msg}"
        );
    }

    #[test]
    fn unmatched_end_block() {
        let content = "::end-block\n";
        let options = test_request(ComposeOptions::new());
        let mut runtime = ShellExpansionRuntime::new();
        let err = run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap_err();
        let msg = err.to_string();
        assert!(
            msg.contains("Unmatched") || msg.contains("parse error"),
            "Expected unmatched error: {msg}"
        );
    }

    #[test]
    fn nested_page_block_with_shell_block() {
        // Page block evaluates to true, inner shell block should execute
        let content = "::block\n::shell-block\necho nested\n::end-block\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(report.shell_blocks_applied, 1);
        assert!(
            result.contains("nested"),
            "Expected nested output: {result}"
        );
    }

    #[test]
    fn all_commands_empty_output() {
        let content = "::shell-block\necho -n\necho -n\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(report.shell_blocks_applied, 1);
        assert_eq!(result, "", "Expected empty output for all-empty commands");
    }

    #[test]
    fn mixed_empty_and_non_empty_outputs() {
        let content = "::shell-block\necho -n\necho hello\necho -n\necho world\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(report.shell_blocks_applied, 1);
        // `echo -n` contributes an empty string, so it simply concatenates to
        // nothing; the surviving outputs keep their own trailing newlines.
        assert_eq!(result, "hello\nworld\n", "Expected mixed output: {result}");
    }

    #[test]
    fn continuation_with_escaped_backslash() {
        // echo \\ should produce a literal backslash, not continue
        // Then echo hello is a separate command
        let content = "::shell-block\necho \\\\\necho hello\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let (result, report) =
            run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap();
        assert_eq!(report.shell_blocks_applied, 1);
        assert!(result.contains("\\"), "Expected backslash output: {result}");
        assert!(result.contains("hello"), "Expected hello output: {result}");
    }

    /// An absolute document path on every OS: a rootless `/tmp/…` resolves
    /// against the current drive on Windows.
    const TEST_SOURCE: &str = if cfg!(windows) { "C:/tmp/test.md" } else { "/tmp/test.md" };

    #[test]
    fn source_file_in_error() {
        let content = "::shell-block\nfalse\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let options = options.with_source_file(TEST_SOURCE);
        let mut runtime = ShellExpansionRuntime::new();
        let err = run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap_err();
        match err {
            ShellBlockError::Command { source_file, .. } => {
                assert_eq!(source_file, Some(std::path::PathBuf::from(TEST_SOURCE)));
            }
            other => panic!("Expected Command error, got: {other:?}"),
        }
    }

    /// Every block error names the composed file, an option or pairing
    /// failure as well as a command's, so a caller can tell the document's
    /// own errors from a transcluded child's.
    #[test]
    fn every_block_error_names_the_source_file() {
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let options = options.with_source_file(TEST_SOURCE);
        for content in ["::shell-block timeout=bad\ntrue\n::end-block\n", "::shell-block\ntrue\n"] {
            let mut runtime = ShellExpansionRuntime::new();
            let err = run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap_err();
            let (ShellBlockError::Parse { source_file, .. }
            | ShellBlockError::Unterminated { source_file, .. }
            | ShellBlockError::Command { source_file, .. }) = &err;
            assert_eq!(source_file.as_deref(), Some(std::path::Path::new(TEST_SOURCE)), "{content:?}: {err:?}");
        }
    }

    // ── Phase 4 indentation tests ─────────────────────────────────────

    /// Composes a shell-block through the stage with an allow-once handler,
    /// returning the rewritten content.
    fn run_block_stage(content: &str) -> (String, ComposeReport) {
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 0).unwrap()
    }

    #[test]
    fn indented_block_output_under_list_item_is_reindented() {
        let content =
            "- intro\n\n    ::shell-block\n    echo hello\n    echo world\n    ::end-block\n\n- next\n";
        let (result, report) = run_block_stage(content);
        assert_eq!(report.shell_blocks_applied, 1);
        // Every output line keeps the opener's 4-space indent so the lines stay
        // nested under the list item rather than becoming siblings of the outer
        // list. The two outputs are adjacent (each `echo`'s own trailing newline
        // separates them) — no blank line is inserted between commands.
        assert!(result.contains("    hello\n    world\n"), "got: {result:?}");
        assert!(!result.contains("\nhello\n"), "got: {result:?}");
    }

    #[test]
    fn tab_indented_block_output_is_reindented() {
        let content =
            "- intro\n\n\t::shell-block\n\techo hello\n\techo world\n\t::end-block\n\n- next\n";
        let (result, report) = run_block_stage(content);
        assert_eq!(report.shell_blocks_applied, 1);
        assert!(result.contains("\thello\n\tworld\n"), "got: {result:?}");
    }

    #[test]
    fn root_level_block_output_has_no_indent() {
        let content = "intro\n\n::shell-block\necho hello\necho world\n::end-block\n\nnext\n";
        let (result, report) = run_block_stage(content);
        assert_eq!(report.shell_blocks_applied, 1);
        assert!(result.contains("hello\nworld\n"), "got: {result:?}");
        assert!(!result.contains("    hello"), "got: {result:?}");
    }

    #[test]
    fn block_output_preserves_trailing_whitespace_and_line_endings() {
        // Spec requirement 5: the only transformation a shell block applies to
        // captured output is container indentation. Trailing spaces and the
        // command's exact newline shape must survive byte-for-byte — the old
        // `trim()` contract stripped both.
        let content = "intro\n\n::shell-block\nprintf 'a  \\n\\nb\\n'\n::end-block\n\nnext\n";
        let (result, report) = run_block_stage(content);
        assert_eq!(report.shell_blocks_applied, 1);
        // `a  ` keeps its two trailing spaces; the interior blank line and the
        // final newline are preserved exactly as emitted.
        assert!(result.contains("a  \n\nb\n"), "got: {result:?}");
    }

    #[test]
    fn indented_block_trailing_newline_does_not_become_indent_only_line() {
        // `render_block_output` preserves the command's trailing newline
        // verbatim, so after re-indenting the block ends in a bare newline —
        // never an indentation-only `"    "` line. Mirrors the `::shell`
        // trailing-newline guarantee.
        let content = "- intro\n\n    ::shell-block\n    printf 'one\\n'\n    ::end-block\n\n- next\n";
        let (result, report) = run_block_stage(content);
        assert_eq!(report.shell_blocks_applied, 1);
        assert!(result.contains("    one\n\n- next"), "got: {result:?}");
        assert!(!result.contains("    one\n    "), "got: {result:?}");
    }

    #[test]
    fn empty_indented_block_does_not_become_indentation_only() {
        let content = "- intro\n\n    ::shell-block\n    ::end-block\n\n- next\n";
        let (result, report) = run_block_stage(content);
        assert_eq!(report.shell_blocks_applied, 1);
        // An empty rendered block stays empty; it must never collapse to a line
        // holding only the captured indent.
        assert_eq!(result, "- intro\n\n\n- next\n");
    }

    /// Composes a shell-block through the stage, then renders the rewritten
    /// content to HTML so the splice can be validated against the CommonMark
    /// block structure rather than raw substrings.
    fn run_block_stage_to_html(content: &str) -> String {
        let (rewritten, _report) = run_block_stage(content);
        let md: crate::markdown::Markdown = rewritten.as_str().into();
        md.as_html(crate::markdown::output::HtmlOptions::default())
            .unwrap()
    }

    #[test]
    fn indented_block_output_is_nested_under_list_item_in_commonmark() {
        // Re-indented block output is a continuation of the first list item, so
        // the document stays a single list with two items — the generated lines
        // are children of the parent <li>, not siblings of the outer list.
        let content =
            "- intro\n\n    ::shell-block\n    echo hello\n    echo world\n    ::end-block\n\n- next\n";
        let html = run_block_stage_to_html(content);
        assert_eq!(html.matches("<ul>").count(), 1, "got: {html}");
        assert_eq!(html.matches("<li>").count(), 2, "got: {html}");
    }

    #[test]
    fn root_level_block_output_is_a_sibling_block_in_commonmark() {
        // The column-1 baseline is intentionally a top-level sibling: the spliced
        // output splits the surrounding list into two separate <ul> blocks.
        let content =
            "- intro\n\n::shell-block\necho hello\necho world\n::end-block\n\n- next\n";
        let html = run_block_stage_to_html(content);
        assert_eq!(html.matches("<ul>").count(), 2, "got: {html}");
    }

    #[test]
    fn blockquote_marked_shell_block_output_is_re_quoted() {
        // A `>`-led shell block is recognized: the opener, body, and closer
        // markers are stripped for execution, and the rendered output is
        // re-quoted with the opener's `> ` prefix on every line so it stays
        // inside the block quote rather than escaping it.
        let content = "> ::shell-block\n> echo hello\n> echo world\n> ::end-block\n";
        let (result, report) = run_block_stage(content);
        assert_eq!(report.shell_blocks_applied, 1);
        assert!(result.contains("> hello\n> world\n"), "got: {result:?}");
        assert!(!result.contains("\nhello\n"), "got: {result:?}");
    }

    #[test]
    fn blockquote_shell_block_output_is_nested_in_blockquote_in_commonmark() {
        // The re-quoted output keeps the whole region inside a single
        // <blockquote> rather than breaking out into a sibling block.
        let content = "> ::shell-block\n> echo hello\n> echo world\n> ::end-block\n";
        let html = run_block_stage_to_html(content);
        assert_eq!(html.matches("<blockquote>").count(), 1, "got: {html}");
        assert!(html.contains("hello"), "got: {html}");
        assert!(html.contains("world"), "got: {html}");
    }

    #[test]
    fn nested_blockquote_marked_shell_block_output_is_re_quoted() {
        // A `> > `-led shell block replays the nested block-quote markers on
        // every emitted line so the output stays inside the nested quote rather
        // than escaping it.
        let content = "> > ::shell-block\n> > echo hello\n> > echo world\n> > ::end-block\n";
        let (result, report) = run_block_stage(content);
        assert_eq!(report.shell_blocks_applied, 1);
        assert!(
            result.contains("> > hello\n> > world\n"),
            "got: {result:?}"
        );
        assert!(!result.contains("\nhello\n"), "got: {result:?}");
    }

    #[test]
    fn nested_blockquote_shell_block_output_stays_nested_in_commonmark() {
        // The re-quoted output keeps the whole region inside the two-level
        // block quote: CommonMark renders nested <blockquote> wrappers rather
        // than the output breaking out into a sibling block.
        let content = "> > ::shell-block\n> > echo hello\n> > echo world\n> > ::end-block\n";
        let html = run_block_stage_to_html(content);
        assert_eq!(html.matches("<blockquote>").count(), 2, "got: {html}");
        assert!(html.contains("hello"), "got: {html}");
        assert!(html.contains("world"), "got: {html}");
    }

    #[test]
    fn prepare_failure_applies_line_offset() {
        let content = "::shell-block\necho hello\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(DenyAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let err = run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 5)
            .unwrap_err();

        match err {
            ShellBlockError::Command {
                block_start_line,
                command_line,
                source,
                ..
            } => {
                assert_eq!(
                    block_start_line, 6,
                    "block_start_line should include line_offset"
                );
                assert_eq!(command_line, 7, "command_line should include line_offset");
                if let crate::markdown::compose::ShellExpansionError::Denied { origin, .. } =
                    source.as_ref()
                {
                    assert_eq!(
                        origin.line_number(),
                        7,
                        "inner origin should include line_offset"
                    );
                } else {
                    panic!("expected Denied error, got: {source:?}");
                }
            }
            other => panic!("expected Command error, got: {other:?}"),
        }
    }

    #[test]
    fn execute_failure_applies_line_offset() {
        // Any non-zero exit will do; `false` is what the sibling failure tests
        // use. This one drove `rustc --edition=invalid` until run 35326800778,
        // where the archive consumer's rustup proxy spent the 10 s command
        // budget installing the pinned toolchain and the block timed out.
        let content = "::shell-block\nfalse\n::end-block\n";
        let (options, _temp) = test_options_with_handler(Arc::new(AllowAllHandler));
        let mut runtime = ShellExpansionRuntime::new();
        let err = run_shell_blocks_stage(content, &options, &mut runtime, &test_ctx(), 5)
            .unwrap_err();

        match err {
            ShellBlockError::Command {
                block_start_line,
                command_line,
                source,
                ..
            } => {
                assert_eq!(
                    block_start_line, 6,
                    "block_start_line should include line_offset"
                );
                assert_eq!(command_line, 7, "command_line should include line_offset");
                if let crate::markdown::compose::ShellExpansionError::ExecutionFailed {
                    origin,
                    ..
                } = source.as_ref()
                {
                    assert_eq!(
                        origin.line_number(),
                        7,
                        "inner origin should include line_offset"
                    );
                } else {
                    panic!("expected ExecutionFailed error, got: {source:?}");
                }
            }
            other => panic!("expected Command error, got: {other:?}"),
        }
    }
}
