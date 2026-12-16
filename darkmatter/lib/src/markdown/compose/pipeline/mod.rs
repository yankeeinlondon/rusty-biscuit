//! Compose pipeline domain: the driver (orchestrator spine) and the operation
//! registry.
//!
//! - [`operations`] owns the [`ComposeOperation`](operations::ComposeOperation)
//!   enum, its [`ComposePhase`](operations::ComposePhase) grouping, the
//!   authoritative descriptor table, and the default execution order.
//! - The phase-sequencing driver (`run_compose_pipeline*`) lives here; the
//!   per-phase dispatch and stage runners live in [`phases`], both lifted off
//!   `impl Markdown` in `compose/mod.rs`.

pub mod operations;
pub mod phases;

use super::super::Markdown;
use super::super::types::MarkdownResult;
use super::{
    ComposeOperation, ComposePhase, ComposeReport, ComposeSource, ComposeWarning,
    EffectiveStateBuilder, abbreviate_path, prepare_frontmatter_for_compose,
};
use super::{
    context, frontmatter_interpolation, frontmatter_shell_expansion, perf, remote,
    schema_validation, shell_expansion,
};
use super::body_origin::BodyProvenance;
use serde_json::{Map, Value};
use std::path::Path;
use tracing::{info, instrument, trace};

impl Markdown {
    /// Internal pipeline runner.
    pub(crate) fn run_compose_pipeline(&mut self, request: &super::ComposeRequest) -> MarkdownResult<ComposeReport> {
        self.run_root_pipeline(request.clone())
    }

    /// Runs the pipeline as a root over a request a root already holds: the
    /// caller's request, or one derived from it for an inline pass
    /// (pre-flight discovery, reference-graph content preparation).
    pub(crate) fn run_root_pipeline(&mut self, options: crate::markdown::compose::ComposeRequest) -> MarkdownResult<ComposeReport> {
        self.run_root_pipeline_hooked(options, None)
    }

    /// [`run_root_pipeline`](Self::run_root_pipeline), calling `hook` once for
    /// the root document between its frontmatter and its body.
    pub(crate) fn run_root_pipeline_hooked(
        &mut self,
        options: crate::markdown::compose::ComposeRequest,
        hook: Option<&mut super::ResolvedContextHook<'_>>,
    ) -> MarkdownResult<ComposeReport> {
        self.run_root_pipeline_collecting(options, hook).0
    }

    /// [`run_root_pipeline_hooked`](Self::run_root_pipeline_hooked), also
    /// returning, on failure, the warnings the failed documents had reported.
    pub(crate) fn run_root_pipeline_collecting(
        &mut self,
        mut options: crate::markdown::compose::ComposeRequest,
        hook: Option<&mut super::ResolvedContextHook<'_>>,
    ) -> (MarkdownResult<ComposeReport>, Vec<ComposeWarning>) {
        if let std::borrow::Cow::Owned(rooted) = options.root_document(self) {
            *self = rooted;
        }
        if let std::borrow::Cow::Owned(rooted) = options.rooted_at(self) {
            options = rooted;
        }
        // A constructor has no document, so `ComposeOptions::new` captures no
        // discovered `ctx.*` group. This is the first point that has both: an
        // extendable context grows to the groups this document names, and the
        // result seeds the request epoch every transcluded source extends.
        // The repository observation was fixed when the request was prepared,
        // so no descendant can establish it late.
        options.extend_context_for(self);

        // Reuse the caller-supplied shared runtime when present (so a pre-flight
        // walk and this pass fetch each URL once); otherwise build one whose
        // persistent store holds raw remote bodies. It is the only persistent
        // store a compose run uses (R18).
        // A dry run reads and writes no compose or shell cache, whatever the
        // caller set after `with_dry_run`.
        if options.is_dry_run() {
            options.cache_access_mode = crate::markdown::compose::CacheAccessMode::Off;
        }
        let remote_fetch = options.remote_fetch_runtime();
        options.remote_fetch = Some(remote_fetch.clone());
        // The same reuse rule for the data memo and read set: a caller's
        // runtime spans its whole command; otherwise this root run owns one.
        let data_runtime = options.data_runtime();
        options.data_runtime = Some(data_runtime.clone());
        // And for schema-slot resolution: one session per command, so its
        // grants are decided once and each template pinned once.
        if options.slot_session.is_none() {
            options.slot_session =
                Some(std::sync::Arc::new(crate::markdown::schemas::slots::SlotSession::for_request(&options)));
        }

        let mut runtime = shell_expansion::types::PipelineRuntime::with_remote_fetch(
            options.max_transclusion_depth,
            options.cache_access_mode,
            remote_fetch,
        )
        .with_iteration_limits(options.iteration_limits());
        // A dry run reads each local source once for all of its passes.
        runtime.cache = runtime.cache.clone().with_shared_reads(
            options.passive_session().map(|session| session.observations().local_reads().clone()),
        );
        // Discovery reads collections to find children; it consumes none of
        // the execution allowances.
        if options.nested_compose.is_discovery() {
            runtime.iteration = super::expression::iteration::IterationBudget::discovery(options.iteration_limits());
        }
        runtime.context_epoch.seed(options.context());
        runtime.root_source = Some((
            options.source.clone(),
            options.source_derivation.clone(),
            options.source_opening.clone(),
        ));

        // Eagerly register discovered remote URLs and start fetching. The two
        // discovery paths gate independently: directive (`::file`/`::url`)
        // discovery requires the explicit remote-transclusion opt-in, while
        // URL-typed expression-function arguments (`frontmatter(url)`, …) are a
        // read-side capability enabled whenever remote reads are configured —
        // so a caller that allows a host but never enables transclusion can
        // still prefetch and read its expression URLs.
        if options.remote_reads_enabled() {
            for url in remote::eager_remote_urls(
                &self.content,
                self.source_context_for_errors(),
                &options.source,
                &options.inclusion_operations(),
                options.allow_remote_transclusion && options.is_enabled(ComposeOperation::BlockTransclusion),
                options.is_enabled(ComposeOperation::Interpolation),
                options.prose_enabled(),
            ) {
                runtime.remote_fetch.register_and_fetch(url);
            }
        }

        // Every nested and transcluded child clones these options, so one
        // handle drains the ICMP denials raised anywhere under this root.
        let icmp = options.icmp.clone();
        // Same handle rule for the lazy root: one sink drains every fail-closed
        // `current.*` read raised anywhere under this root.
        let current = options.current_authority();
        let glob_warnings = options.glob_warnings.clone();
        let slot_session = options.slot_session.clone();
        let node = Self::pipeline_node(&options);
        let mut report = match self.run_compose_pipeline_node(options, &mut runtime, node, hook) {
            Ok(report) => report,
            Err(error) => return (Err(error), runtime.take_failed_warnings()),
        };
        report.cache_stats = Some(runtime.cache.stats());
        let remote_fetch_stats = runtime.remote_fetch.stats();
        report.warnings.extend(remote_fetch_stats.cache_compose_warnings());
        report.remote_fetch_stats = Some(remote_fetch_stats);
        report.warnings.extend(icmp.take_warnings());
        report.warnings.extend(current.take_warnings());
        report.add_warnings(glob_warnings.take_warnings());
        // An "always allow" a slot read could not save still applied; the
        // composition reports it.
        if let Some(session) = slot_session {
            report.warnings.extend(session.take_not_saved_warnings());
        }
        report.read_set = data_runtime.read_set();
        (Ok(report), Vec::new())
    }

    /// Internal recursive pipeline runner shared by root and child documents.
    ///
    /// Frontmatter is resolved in a fixed order before the body stages run:
    /// **Call check → Interp pass 1 → Schema Validation → Shell Expansion →
    /// Interp pass 2**. The call check is passive: it rejects the document
    /// when an authored call on the composed surface is proven wrong against
    /// the schema's declared types, before anything is evaluated. Pass 1 resolves `{{ }}` against seed values; schema validation and
    /// coercion run next; authored `$(...)` frontmatter values then expand;
    /// pass 2 resolves only the keys that were deferred because they
    /// referenced shell-pending values. Every authored value is scanned once
    /// and its result is data (see [`value_origin`](super::value_origin)).
    /// Read-side functions and `fm.*` are available in both passes.
    ///
    /// Executes operations in four phases:
    /// 1. **Inline Pre** (serial): TextReplacement, PageBlocks, Interpolation, ShellExpansion, ShellBlocks
    /// 2. **Transclusion** (prepared serially, resolved concurrently): BlockTransclusion,
    ///    FrontmatterTransclusion, CodeTransclusion, TocLinking, FileLinks
    /// 3. **Inline Post** (serial): Cleanup, Normalization
    /// 4. **Finalization** (root-only serial): LinkNormalization
    #[instrument(skip_all, fields(source = ?options.source))]
    pub(crate) fn run_compose_pipeline_internal(
        &mut self,
        options: crate::markdown::compose::ComposeRequest,
        runtime: &mut shell_expansion::types::PipelineRuntime,
    ) -> MarkdownResult<ComposeReport> {
        let node = Self::pipeline_node(&options);
        self.run_compose_pipeline_node(options, runtime, node, None)
    }

    /// The ancestry node `options`' source enters the transclusion stack as.
    fn pipeline_node(options: &crate::markdown::compose::ComposeRequest) -> Option<(String, std::path::PathBuf)> {
        match &options.source {
            ComposeSource::Unknown => None,
            ComposeSource::File(path) => Some((
                biscuit_file::canonicalize_simplified(path)
                    .unwrap_or_else(|_| path.clone())
                    .to_string_lossy()
                    .to_string(),
                path.clone(),
            )),
            ComposeSource::Url(url) => {
                Some((url.to_string(), std::path::PathBuf::from(url.to_string())))
            }
        }
    }

    /// Runs every stage for one document under an explicit ancestry node.
    ///
    /// `node` is `(id, display path)`. Transcluded documents derive it from
    /// their source; an `as_markdown` child passes a unique node while its
    /// options carry the root source, so the shared stack counts the call
    /// without reporting the root as a cycle.
    pub(crate) fn run_compose_pipeline_node(
        &mut self,
        mut options: crate::markdown::compose::ComposeRequest,
        runtime: &mut shell_expansion::types::PipelineRuntime,
        node: Option<(String, std::path::PathBuf)>,
        mut hook: Option<&mut super::ResolvedContextHook<'_>>,
    ) -> MarkdownResult<ComposeReport> {
        let entered = node.is_some();
        // A dry run's schema files, and every other source this node reads
        // on this thread, come from its one observation of local files.
        let _shared_reads = options.passive_session().map(|session| {
            simplified_schema::resolve::buffers::enter_shared_reads(session.observations().local_reads().clone())
        });
        if let Some((id, path)) = node {
            runtime.transclusion.enter(id, path, 1)?;
        }
        options.iteration_budget = Some(runtime.iteration.clone());
        let nested = super::nested::NestedCompose::install(&mut options, runtime, self);

        // Outside the closure, so a failure can still hand on what it reported.
        // Boxed and built out of line, like `finish_document`: this frame
        // recurs once per nested composition, and the depth limit's test runs
        // at the edge of the 2 MiB test stack.
        let mut report = new_document_report();
        report.document = self.source().as_ref().and_then(ComposeSource::document_path).or_else(|| options.source.document_path());
        let result = (|| {
            // Passive and first, so a later failure keeps these warnings and
            // a blocking one stops the document before anything runs.
            report_link_titles(self, BodyProvenance::capture(self).origin.as_ref(), &options, &mut report)?;
            let prepared = self.prepare_document(&mut options, runtime, &mut report, &mut hook, nested.as_ref())?;
            let PreparedDocument { mut perf, provenance, prepared_schemas, effective_state } = *prepared;

            let mut transclusion_ran = false;
            let mut produced_titles_checked = false;
            // Body provenance lives until the transclusion directive parse,
            // the last stage that scans this body for instructions.
            let mut body = Some(BodyProvenance::capture(self));
            for operation in ComposeOperation::default_order() {
                // The inline stages are done, so a link one of them wrote is
                // in the body now. Before the `is_enabled` check: this runs
                // once however the request narrowed the stages.
                if !produced_titles_checked && operation.phase() != ComposePhase::InlinePre {
                    produced_titles_checked = true;
                    let origin = body.as_ref().and_then(|body| body.origin.as_ref());
                    report_link_titles(self, origin, &options, &mut report)?;
                }
                trace!(operation = ?operation, enabled = options.is_enabled(*operation), "compose: checking operation");
                // A dry run leaves the body's commands as written; it records
                // them once, before the first stage that would run one.
                if *operation == ComposeOperation::ShellExpansion
                    && options.is_dry_run()
                    && let Some(body) = body.as_ref()
                {
                    crate::markdown::compose::inline::shell_expansion::record_deferred_command_sites(self, &body.data, &options);
                }
                if !options.is_enabled(*operation) {
                    continue;
                }
                // The state and schema are final here, so an undeclared read
                // is judged now: a blocking one stops the next stage.
                stop_if_blocked(
                    &report,
                    &options,
                    Some(FinalVerdict { markdown: self, state: &effective_state, schemas: &prepared_schemas }),
                )?;

                info!(operation = ?operation, phase = ?operation.phase(), "compose: running operation");
                match operation.phase() {
                    ComposePhase::InlinePre => {
                        let op_start = perf.is_enabled().then(std::time::Instant::now);
                        let Some(body) = body.as_mut() else {
                            return Err(crate::markdown::types::MarkdownError::Transform(
                                "internal error: an inline-pre stage ran after the body's \
                                 provenance ended"
                                    .to_string(),
                            ));
                        };
                        self.run_inline_pre_operation(
                            *operation,
                            &effective_state,
                            &options,
                            runtime,
                            &mut report,
                            &mut perf,
                            body,
                            provenance.data(),
                            &prepared_schemas,
                        )?;
                        if let Some(start) = op_start
                            && let Some(kind) = operation.perf_metric()
                        {
                            perf.record(kind.to_perf_metric_kind(), start.elapsed());
                        }
                    }
                    ComposePhase::Transclusion => {
                        if transclusion_ran {
                            continue;
                        }

                        let enabled_transclusion_ops = ComposeOperation::default_order()
                            .iter()
                            .copied()
                            .filter(|op| {
                                op.phase() == ComposePhase::Transclusion && options.is_enabled(*op)
                            })
                            .collect::<Vec<_>>();

                        let body = body
                            .take()
                            .unwrap_or_else(|| BodyProvenance::capture(self));
                        self.run_transclusion_phase(
                            &enabled_transclusion_ops,
                            &effective_state,
                            &prepared_schemas,
                            &options,
                            runtime,
                            &mut report,
                            &mut perf,
                            body,
                        )?;
                        transclusion_ran = true;
                    }
                    ComposePhase::InlinePost => {
                        let op_start = perf.is_enabled().then(std::time::Instant::now);
                        self.run_inline_post_operation(*operation, &options, &mut report)?;
                        if let Some(start) = op_start
                            && let Some(kind) = operation.perf_metric()
                        {
                            perf.record(kind.to_perf_metric_kind(), start.elapsed());
                        }
                    }
                    ComposePhase::Finalization => {
                        if runtime.is_root() {
                            let op_start = perf.is_enabled().then(std::time::Instant::now);
                            self.run_finalization_operation(*operation, &options, &mut report)?;
                            if let Some(start) = op_start
                                && let Some(kind) = operation.perf_metric()
                            {
                                perf.record(kind.to_perf_metric_kind(), start.elapsed());
                            }
                        }
                    }
                }
            }

            if let Some(body) = body {
                report.body_origin = body.origin;
                report.body_data = Some(body.data);
                report.isolated_keys = Some(prepared_schemas.isolated_keys_for(self));
                report.body_sites = super::body_origin::BodySites {
                    scopes: body.scopes,
                    authored: body.authored,
                    unchecked: body.unchecked,
                };
            } else if runtime.is_root() {
                report.isolated_keys = Some(prepared_schemas.isolated_keys_for(self));
            }
            report.value_winners = self.value_sources().cloned().unwrap_or_default();

            super::unknown_identifiers::reconcile(
                &mut report,
                self,
                &options,
                &effective_state,
                &prepared_schemas,
            );
            report.attribute_to_document(&schema_validation::source_path(self, &options));
            report.max_transclusion_depth = runtime.transclusion.deepest_seen;
            if perf.is_enabled() {
                perf.set_capture_timings(options.context().capture_timings().to_vec());
            }
            report.perf = perf.finish();
            Ok(())
        })();
        let result = finish_document(result, report, runtime);

        let result = match nested {
            Some(nested) => nested.finish(result, runtime),
            None => result,
        };

        if entered {
            runtime.transclusion.exit();
        }

        result
    }
}

/// What a document's frontmatter stages leave for its body stages.
struct PreparedDocument {
    perf: perf::PerfCollector,
    provenance: super::value_origin::FrontmatterProvenance,
    prepared_schemas: schema_validation::PreparedSchemas,
    effective_state: super::EffectiveState,
}

impl Markdown {
    /// Runs every stage before the body's: frontmatter preparation,
    /// interpolation, schema validation, shell expansion, the host hook, and
    /// the effective state build.
    ///
    /// Out of line, like `finish_document`: none of its temporaries is live
    /// when the body stages recurse through nested compositions, so they stay
    /// out of the pipeline frame that recurs once per level.
    #[inline(never)]
    fn prepare_document(
        &mut self,
        options: &mut crate::markdown::compose::ComposeRequest,
        runtime: &mut shell_expansion::types::PipelineRuntime,
        report: &mut ComposeReport,
        hook: &mut Option<&mut super::ResolvedContextHook<'_>>,
        nested: Option<&super::nested::NestedCompose>,
    ) -> MarkdownResult<Box<PreparedDocument>> {
        let mut perf = perf::PerfCollector::new(options.perf_enabled);

        let passive_shell = options.is_dry_run() && options.is_enabled(ComposeOperation::FrontmatterShellExpansion);
        let inherited_pending = options.pending_shell_inputs.as_ref().map(|keys| {
            keys.iter().filter(|key| {
                options.external_state.as_ref().and_then(Value::as_object).is_some_and(|state| state.contains_key(*key))
                    && self.frontmatter().as_map().get(*key).is_none_or(Value::is_null)
                    && ![options.set_overrides.as_ref(), options.data_overrides.as_ref()].into_iter()
                        .flatten().filter_map(Value::as_object).any(|overrides| overrides.contains_key(*key))
                    && !options.setters.names_whole_key(key)
            }).cloned().collect()
        }).or_else(|| passive_shell.then(std::collections::HashSet::new));
        let mut provenance = prepare_frontmatter_for_compose(self, options);
        options.inherited_leaves = std::sync::Arc::new(super::util::inherited_leaves(self, options));
        let mut deferred_keys = Vec::new();
        let mut provisional_keys = std::collections::HashSet::new();

        // Caller file parameters are invocation-owned semantic inputs.
        // Project them from their captured origins before the
        // first frontmatter dependency graph consumes their values. The
        // same schema assembly and projection are retained for validation,
        // post-shell trigger matching, and final body presentation.
        let mut trigger_registry = None;
        let mut prepared_schemas =
            schema_validation::prepare_schemas(self, options, &mut trigger_registry)?;
        // A skipped schema trigger is reported before anything can fail or
        // run, so a later failure still carries it, and a policy denying it
        // stops the document before its first effect.
        let consumer = schema_validation::source_path(self, options);
        for finding in prepared_schemas.discovery_findings() {
            report.add_warning(ComposeWarning::from_invalid_trigger(finding, consumer.clone()));
        }
        stop_if_blocked(report, options, None)?;
        if !options.setters.is_empty() {
            options.setter_bindings = super::setters::apply_setter_plan(self, options, &prepared_schemas, &mut provenance)?;
        }
        options.data_default_winners = super::util::apply_data_defaults(self, options, &mut provenance);
        // A setter or a default may have replaced an inherited value.
        if !options.inherited_leaves.is_empty() {
            options.inherited_leaves = std::sync::Arc::new(super::util::inherited_leaves(self, options));
        }
        prepared_schemas.adopt_data_defaults(options);
        let caller_projection = schema_validation::prepare_caller_projection(
            self,
            options,
            &prepared_schemas,
            provenance.data(),
        )?;
        caller_projection.install(self);
        caller_projection.install_files(options);
        options.adopt_inherited_file_values(self);
        options.adopt_caller_file_values(self);
        // The pre-approval gate collects from the document as prepared,
        // before any scan: after frontmatter pass 1 a produced value (an
        // expression result, a decoded literal token) would read as
        // authored text, and a `$( … )` it holds as a command to approve.
        // It is taken before schema defaults are filled too: the gate's own
        // composition fills and binds them again, each from the file that
        // declared it, where a filled copy would be judged as text the
        // document wrote.
        let preflight_source = (preflight_gate_applies(options, runtime)
            && !runtime
                .preflight_validated()
                .load(std::sync::atomic::Ordering::Acquire))
        .then(|| self.clone());
        // Every default composition fills: the schema verdicts tell a filled
        // lifecycle flag from a written one by it, and attribute a problem
        // with one to its default.
        let mut filled_defaults =
            schema_validation::materialize_document_files(self, options, &prepared_schemas, provenance.data());
        // A schema default is the schema's value, not authored text: no
        // stage scans it for `{{ … }}` or `$( … )`.
        for default in &filled_defaults {
            provenance.data_mut().mark(default.path().to_vec());
        }
        prepared_schemas.adopt_supplied_values(&caller_projection);
        options.list_isolated_keys = Some(prepared_schemas.list_isolated_keys(self));

        if let Some(inherited) = inherited_pending {
            let (outputs, sections) = frontmatter_interpolation::pending_section_targets(
                self.frontmatter(), &provenance, inherited, &options.exclude_keys,
                options.is_enabled(ComposeOperation::FrontmatterInterpolation),
            );
            if passive_shell {
                options.pending_shell_inputs = Some(outputs.clone());
            }
            report.pending_shell_outputs = Some(outputs);
            report.pending_sections = sections;
        }

        if options.is_enabled(ComposeOperation::FrontmatterTransclusion) {
            // A section template that produces blank text still participated in the render.
            let fm = self.frontmatter().as_map();
            report.has_body_sections = ["prologue", "epilogue"].into_iter().any(|key| {
                let nonblank = |value: &Value| value.as_str().is_some_and(|text| !text.trim().is_empty());
                match fm.get(key) {
                    Some(Value::Array(entries)) => entries.iter().any(nonblank),
                    Some(value) => nonblank(value),
                    None => false,
                }
            });
        }

        // A call the design-time check proves wrong rejects the document
        // before any of its expressions (and so any sibling effect) runs.
        run_call_precheck(self, &provenance, options, &prepared_schemas, report)?;
        report.passive_warnings = report.warnings.len();

        let shell_expansion_enabled =
            options.is_enabled(ComposeOperation::FrontmatterShellExpansion);

        // Frontmatter Interpolation: resolve {{ }} in frontmatter values
        // before EffectiveState is built, since it mutates frontmatter
        // inputs that drive later stages.
        //
        // When shell expansion is also enabled, defer any templated key
        // that references a shell-pending value (top-level `$(...)`). A
        // second interpolation pass after shell expansion will resolve
        // those keys against the shell-expanded values.
        if options.is_enabled(ComposeOperation::FrontmatterInterpolation) {
            let fm_start = perf.is_enabled().then(std::time::Instant::now);
            let fm_report = interpolate_frontmatter_pass(
                self,
                &mut provenance,
                options,
                report,
                &prepared_schemas,
                frontmatter_interpolation::FrontmatterPass::First {
                    defer_shell_pending: shell_expansion_enabled,
                },
                &mut filled_defaults,
            )?;
            report.frontmatter_interpolations_applied = fm_report.replacements;
            bind_rewritten_files(options, fm_report.rewritten_files);
            deferred_keys = fm_report.deferred_keys;
            provisional_keys = fm_report.provisional_keys;
            report.add_warnings(fm_report.warnings);
            add_frontmatter_candidates(report, "frontmatter-interpolation", fm_report.missing_roots);
            if let Some(start) = fm_start {
                perf.record(
                    perf::PerfMetricKind::FrontmatterInterpolation,
                    start.elapsed(),
                );
            }
        }

        // A provisional expression can turn a section into a non-string
        // before the command runs. Keep the authored slot for the readers
        // of this early snapshot, which are responsible for deferring it.
        if !shell_expansion_enabled {
            let fm = self.frontmatter_mut().as_map_mut();
            for entry in &report.pending_sections {
                if let Some(value) = fm.get_mut(entry.key).and_then(|value| {
                    if entry.listed {
                        value.as_array_mut()?.get_mut(entry.index)
                    } else {
                        Some(value)
                    }
                }) {
                    *value = Value::String(entry.authored.clone());
                }
            }
        }

        // Surface the set of deferred keys that are actually present in
        // this document's frontmatter (DM1 metadata). Lets callers
        // distinguish "raw because deferred" from "raw because composition
        // failed" for dry-run labeling and diagnostics.
        if !options.exclude_keys.is_empty() {
            let fm = self.frontmatter().as_map();
            report.deferred_frontmatter_keys = options
                .exclude_keys
                .iter()
                .filter(|k| fm.contains_key(*k))
                .cloned()
                .collect();
        }

        // Schema Validation: check frontmatter against $schema or baseline
        // AFTER frontmatter interpolation so template values like
        // `runtime_agent: '{{ env.AGENT }}'` are evaluated to their
        // resolved form before being checked. Runs BEFORE shell
        // expansion so the validator can fail-fast without triggering
        // (potentially expensive or side-effectful) shell commands when
        // the resolved frontmatter is invalid. This stage also coerces
        // schema-recognized scalars (e.g. the string "true" against a
        // boolean field) and writes the real types back into frontmatter,
        // so later stages and the composed output see coerced values.
        //
        // Problems on values a later stage resolves (a whole-value
        // `$(...)`, a template reading one, or a key pass 1 resolved from a
        // command's unexpanded text) are deferred to the post-shell pass
        // below; see `schema_validation::PendingDeferral`. Internal
        // non-terminal passes (shell-command discovery) that strip
        // FrontmatterShellExpansion set
        // `ComposeOptions::defer_shell_pending_schema_problems` so a
        // still-literal `$(...)` value is deferred rather than reported as a
        // final violation here.
        // Trigger-schema registry shared across both schema-validation
        // passes: the first pass (here) scans the `schemas/` ancestry from
        // disk; the post-shell pass below reuses that registry instead of
        // re-walking it (F8). Matching is re-evaluated against the current
        // frontmatter in each pass regardless.
        {
            let sv_start = perf.is_enabled().then(std::time::Instant::now);
            let schema_consumer = runtime
                .transclusion
                .root_path()
                .map(Path::to_path_buf)
                .unwrap_or_else(|| schema_validation::source_path(self, options));
            let mut files = options.file_values.clone();
            let defaulted = schema_validation::run_with_registry(
                self,
                options,
                &prepared_schemas,
                &caller_projection,
                provenance.data(),
                schema_validation::PendingDeferral::BeforeShell {
                    provenance: &provenance,
                    provisional: &provisional_keys,
                },
                provenance.expression_origins(),
                &schema_consumer,
                report,
                &mut filled_defaults,
                &mut files,
            )?;
            options.file_values = files;
            // A schema default is the schema's value, not authored text:
            // later stages never scan it for `{{ … }}` or `$( … )`.
            for path in defaulted {
                provenance.data_mut().mark(path);
            }
            if let Some(start) = sv_start {
                perf.record(perf::PerfMetricKind::SchemaValidation, start.elapsed());
            }
        }

        // Pre-Flight validation (v2 design step 4): when the caller
        // supplies a pre-approved command set, verify up-front that it
        // covers every command the condition-blind collector discovers —
        // before any frontmatter `$(...)`, body `::shell`, or shell block
        // executes. This removes the failure mode where an earlier
        // frontmatter command runs before a later body or shell-block
        // command is found unapproved. Root-only because the
        // collector already walks every child, nested `as_markdown` content
        // included; gated on a shell-executing
        // operation being enabled so the collection's own internal inline
        // compose (which disables shell execution) cannot recurse. A
        // frontmatter-surface compose checks its frontmatter commands only,
        // so it never dereferences the body graph.
        if let Some(preflight_source) = &preflight_source {
            super::preflight::validate_pre_approved(preflight_source, options, report)?;
            runtime
                .preflight_validated()
                .store(true, std::sync::atomic::Ordering::Release);
        }

        // A blocking warning reported so far stops the document before
        // its first frontmatter command runs. Undeclared reads wait: their
        // verdict needs the final frontmatter and schema.
        stop_if_blocked(report, options, None)?;

        // Frontmatter Shell Expansion: execute $(cmd) in frontmatter values
        // before EffectiveState is built, since the expanded values must be
        // visible to all later stages.
        if shell_expansion_enabled {
            let fse_start = perf.is_enabled().then(std::time::Instant::now);
            let fse_ctx = self.full_source_context_for_errors();
            // A `$( … )` command's placeholders are typed by the document's
            // schema; it is assembled only when a value can hold one.
            let fse_templates = self
                .frontmatter()
                .as_map()
                .values()
                .any(|value| value.as_str().is_some_and(|text| text.contains("$(")))
                .then(|| frontmatter_shell_expansion::FrontmatterTemplates {
                    effective: prepared_schemas.effective_for(self),
                    ctx: shell_expansion::site::authored_context(self, None),
                });
            // Member reads a ternary reached are judged before its command
            // runs; a discovery pass reports none.
            let member_candidates = std::sync::Arc::clone(&report.member_candidates);
            let mut fse_warnings = Vec::new();
            let fse_report = {
                let observed: &ComposeReport = report;
                let mut check = |warnings: &[ComposeWarning]| stop_if_blocked_with(observed, options, None, warnings, &[]);
                let members = (!options.defer_expression_failures && !member_candidates.is_empty()).then(|| {
                    frontmatter_shell_expansion::ShellMembers { candidates: &member_candidates, check: &mut check }
                });
                frontmatter_shell_expansion::execute_frontmatter_shell_expansion_into(
                    self.frontmatter_mut(),
                    options,
                    runtime,
                    &mut provenance,
                    &fse_ctx,
                    fse_templates.as_ref(),
                    members,
                    &mut fse_warnings,
                )
            };
            // A failure keeps the warnings found before it, unless it is the
            // policy stop that already carries them.
            let fse_report = fse_report.inspect_err(|error| {
                if error.blocked_diagnostics().is_none() {
                    report.add_warnings(std::mem::take(&mut fse_warnings));
                }
            })?;
            report.frontmatter_shell_expansions_applied = fse_report.replacements;
            report.shell_approvals_used += fse_report.approvals_used;
            // A command's output is final text: an eager file it names is
            // bound before the keys deferred until it ran read it.
            if fse_report.replacements > 0 {
                let pending: std::collections::HashSet<String> = deferred_keys.iter().cloned().collect();
                let mut files = options.file_values.clone();
                if let Some(document) =
                    super::document_files::DocumentFiles::new(prepared_schemas.effective_for(self), options)
                {
                    document.materialize(self.frontmatter_mut().as_map_mut(), &mut files, &pending);
                    for default in document.record_defaults(self) {
                        provenance.data_mut().mark(default.path().to_vec());
                        filled_defaults.push(default);
                    }
                }
                options.file_values = files;
            }
            report.add_warnings(fse_warnings);
            add_frontmatter_candidates(
                report,
                "frontmatter-shell-ternary",
                fse_report.missing_roots,
            );
            if let Some(start) = fse_start {
                perf.record(
                    perf::PerfMetricKind::FrontmatterShellExpansion,
                    start.elapsed(),
                );
            }

            // Second interpolation pass: templated keys that referenced
            // shell-pending values were deferred above. Now that shell
            // expansion has produced concrete values, resolve exactly those
            // keys from their authored text. Every other value, shell
            // output included, is data and is not scanned again.
            if options.is_enabled(ComposeOperation::FrontmatterInterpolation)
                && fse_report.replacements > 0
                && !deferred_keys.is_empty()
            {
                let fm_start = perf.is_enabled().then(std::time::Instant::now);
                let fm_report = interpolate_frontmatter_pass(
                    self,
                    &mut provenance,
                    options,
                    report,
                    &prepared_schemas,
                    frontmatter_interpolation::FrontmatterPass::Deferred(&deferred_keys),
                    &mut filled_defaults,
                )?;
                report.frontmatter_interpolations_applied += fm_report.replacements;
                bind_rewritten_files(options, fm_report.rewritten_files);
                report.add_warnings(fm_report.warnings);
                add_frontmatter_candidates(report, "frontmatter-interpolation", fm_report.missing_roots);
                if let Some(start) = fm_start {
                    perf.record(
                        perf::PerfMetricKind::FrontmatterInterpolation,
                        start.elapsed(),
                    );
                }
            }

            // Schema applicability is a function of the current
            // frontmatter snapshot. Re-assemble after shell expansion and
            // interpolation pass 2 so concrete values can select a
            // different root-union arm as well as activate or deactivate
            // trigger payloads, then judge the values the first pass
            // deferred as pending. `--disable schema-triggers` removes trigger
            // schemas from this pass, never the document and baseline
            // verdict. Only a caller that re-validates the post-shell
            // frontmatter itself takes that verdict over; compose then
            // checks caller-file classification and the values a result
            // suffix typed, which that caller does not judge, unless
            // trigger schemas (also unseen by it) are in play.
            if options.trigger_schemas || !options.caller_owns_post_shell_verdict {
                let schema_consumer = runtime
                    .transclusion
                    .root_path()
                    .map(Path::to_path_buf)
                    .unwrap_or_else(|| schema_validation::source_path(self, options));
                let mut files = options.file_values.clone();
                let defaulted = schema_validation::run_with_registry(
                    self,
                    options,
                    &prepared_schemas,
                    &caller_projection,
                    provenance.data(),
                    if options.caller_owns_post_shell_verdict {
                        schema_validation::PendingDeferral::CallerOwned
                    } else {
                        schema_validation::PendingDeferral::Final
                    },
                    provenance.expression_origins(),
                    &schema_consumer,
                    report,
                    &mut filled_defaults,
                    &mut files,
                )?;
                options.file_values = files;
                for path in defaulted {
                    provenance.data_mut().mark(path);
                }
            } else {
                schema_validation::verify_projection_stability(
                    self,
                    options,
                    &prepared_schemas,
                    &caller_projection,
                    provenance.data(),
                )?;
                schema_validation::validate_typed_shell_values(
                    self,
                    options,
                    &prepared_schemas,
                    &caller_projection,
                    &fse_report.typed_keys,
                    &filled_defaults,
                    provenance.expression_origins(),
                )?;
            }
        }

        // The host's hook sees the frontmatter every frontmatter command
        // has resolved, and may change the environment the body then
        // renders with (a launch identity chosen from that frontmatter).
        if let Some(hook) = hook.as_mut() {
            hook(self.frontmatter(), options.context_mut())?;
            if let Some(nested) = &nested {
                nested.align_launch_identity(options.context());
            }
        }

        // Build effective state for replacement/interpolation and condition checks.
        let esb_start = perf.is_enabled().then(std::time::Instant::now);
        let effective_state = document_state_builder(self, options)
            .with_current_authority(options.current_authority())
            .build()?;
        report.file_values = options.file_values.clone();
        if let Some(start) = esb_start {
            perf.record(perf::PerfMetricKind::EffectiveStateBuild, start.elapsed());
        }
        // The body's `as_markdown` content inherits this state, as this
        // document's `::file` children do.
        if let Some(nested) = nested {
            nested.align_state(effective_state.data(), prepared_schemas.isolated_keys_for(self), &options.file_values);
        }

        // Convert ctx diagnostics to compose warnings
        let source_display = match &options.source {
            ComposeSource::File(p) => abbreviate_path(p, options.resolution_context().home_dir()),
            ComposeSource::Url(u) => u.to_string(),
            ComposeSource::Unknown => "unknown".to_string(),
        };
        for diag in effective_state.ctx_diagnostics() {
            let warning = match diag {
                context::ContextMergeDiagnostic::UserCtxMerged { colliding_keys }
                    if colliding_keys.is_empty() =>
                {
                    // No warning needed when merge succeeded without collisions
                    continue;
                }
                context::ContextMergeDiagnostic::UserCtxMerged { colliding_keys } => {
                    let keys_list = colliding_keys.join(", ");
                    ComposeWarning::routine_notice(
                        "context",
                        format!(
                            "the <blue>{source_display}</blue> document <i>defines</i> a <inverse>ctx</inverse> property and keys [<dim>{keys_list}</dim>] in the <inverse>ctx</inverse> dictionary conflict with those provided by Darkmatter's normal context dictionary!"
                        ),
                    )
                }
                context::ContextMergeDiagnostic::InvalidUserCtxReplaced => ctx_override_warning(),
                context::ContextMergeDiagnostic::PartialRuntimeCapture { area, detail } => {
                    ComposeWarning::routine_notice(
                        "context",
                        format!("Partial runtime capture for {area}: {detail}"),
                    )
                }
            };
            report.warnings.push(warning);
        }

        Ok(Box::new(PreparedDocument { perf, provenance, prepared_schemas, effective_state }))
    }
}

/// Adds the warnings of `markdown`'s link titles and stops the document when
/// one blocks. A discovery pass reports none (the real run owns them), and a
/// frontmatter-only compose never reads the body.
fn report_link_titles(
    markdown: &Markdown,
    origin: Option<&crate::markdown::compose::body_origin::BodyOrigin>,
    options: &super::ComposeRequest,
    report: &mut ComposeReport,
) -> MarkdownResult<()> {
    if options.defer_expression_failures || options.is_frontmatter_surface_only() {
        return Ok(());
    }
    report.add_warnings(crate::markdown::compose::link_title_warnings::link_title_warnings(markdown, origin));
    stop_if_blocked(report, options, None)
}

/// What makes an undeclared-property candidate's verdict final: the
/// document with its frontmatter complete, its effective state, and its
/// schemas.
#[derive(Clone, Copy)]
pub(crate) struct FinalVerdict<'a> {
    pub(crate) markdown: &'a Markdown,
    pub(crate) state: &'a super::EffectiveState,
    pub(crate) schemas: &'a schema_validation::PreparedSchemas,
}

/// Stops the document when a warning it has reported blocks under the
/// request's [`BlockingPolicy`](super::policy::BlockingPolicy), or, given a
/// `verdict`, an undeclared read it would report does.
///
/// Called where runtime warnings become known and before the next stage,
/// command, or expression, so the stop precedes any later effect; earlier
/// effects are not undone. It evaluates nothing. A blocking stop a nested
/// `as_markdown` child reported is returned here too, even when an `||`
/// fallback absorbed the call's failure. Pre-flight discovery
/// (`defer_expression_failures`) is never stopped here: it reads content the
/// real run may skip, and the real run owns the verdict.
///
/// ## Errors
///
/// [`MarkdownError::BlockedDiagnostics`](crate::markdown::types::MarkdownError::BlockedDiagnostics)
/// with the blocking warnings and, as earlier ones, the rest, in report order.
pub(crate) fn stop_if_blocked(
    report: &ComposeReport,
    options: &crate::markdown::compose::ComposeRequest,
    verdict: Option<FinalVerdict<'_>>,
) -> MarkdownResult<()> {
    stop_if_blocked_with(report, options, verdict, &[], &[])
}

/// [`stop_if_blocked`] over `report` plus what a running stage has found but
/// not yet added to it: its `stage_warnings` (reported after the report's) and
/// the undeclared-read `stage_candidates` (judged only given a `verdict`).
pub(crate) fn stop_if_blocked_with(
    report: &ComposeReport,
    options: &crate::markdown::compose::ComposeRequest,
    verdict: Option<FinalVerdict<'_>>,
    stage_warnings: &[ComposeWarning],
    stage_candidates: &[super::context::report::UnknownRootCandidate],
) -> MarkdownResult<()> {
    let policy = options.blocking_policy();
    if policy.is_empty() || options.defer_expression_failures {
        return Ok(());
    }
    if let Some(stop) = options.nested_compose.take_blocked() {
        return Err(stop);
    }
    let pending = verdict
        .map(|verdict| {
            let mut pending = super::unknown_identifiers::pending_warnings(
                report,
                verdict.markdown,
                options,
                verdict.state,
                verdict.schemas,
            );
            pending.extend(super::unknown_identifiers::undeclared_warnings(
                stage_candidates,
                verdict.markdown,
                options,
                verdict.state,
                verdict.schemas,
            ));
            pending
        })
        .unwrap_or_default();
    let attributed = stage_warnings.iter().chain(&pending).cloned().map(|mut warning| {
        warning.attribute_to(report.document.as_deref());
        warning
    });
    let attributed: Vec<ComposeWarning> = attributed.collect();
    policy_stop(policy, report.warnings.iter().chain(&attributed))
}

/// [`stop_if_blocked`] over warnings a pass found ahead of any composition
/// report: the pre-flight walk's skipped triggers, judged before the
/// approvals that permit the walk's commands to run.
///
/// ## Errors
///
/// As [`stop_if_blocked`], over `warnings` alone.
pub(crate) fn stop_if_warnings_blocked(
    options: &crate::markdown::compose::ComposeRequest,
    warnings: &[ComposeWarning],
) -> MarkdownResult<()> {
    let policy = options.blocking_policy();
    if policy.is_empty() || options.defer_expression_failures {
        return Ok(());
    }
    policy_stop(policy, warnings.iter())
}

/// The policy stop over `warnings`, in report order, when one blocks.
fn policy_stop<'w>(
    policy: &super::policy::BlockingPolicy,
    warnings: impl Iterator<Item = &'w ComposeWarning> + Clone,
) -> MarkdownResult<()> {
    if !warnings.clone().any(|warning| policy.blocks_warning(warning)) {
        return Ok(());
    }
    let (blocking, earlier) = warnings.cloned().partition(|warning| policy.blocks_warning(warning));
    Err(crate::markdown::types::MarkdownError::BlockedDiagnostics { blocking, earlier })
}

/// The mark to start at, and the roots an evaluator has recorded since a mark,
/// each with where it was read.
pub(crate) type MissingRootsSince<'a> =
    (usize, &'a dyn Fn(usize) -> Vec<(String, super::context::report::CandidateLocus)>);

/// A stage's check before each expression; see [`blocking_guard`].
pub(crate) type BlockingGuard<'a> = Box<dyn FnMut(&[ComposeWarning]) -> MarkdownResult<()> + 'a>;

/// The check a stage makes before each expression it evaluates (see
/// [`BeforeEval`](super::interpolation::BeforeEval)), or `None` without a
/// blocking policy: it stops the stage when a warning the stage reported
/// blocks, or, given a `verdict` and `missing_roots`, an undeclared read it
/// made does, so a later expression's effect (a nested shell) never runs.
///
/// Each call judges only what the stage reported since the last, so a stage
/// pays O(its warnings and reads) beyond evaluation; `report` is read in full
/// only to build the stop.
pub(crate) fn blocking_guard<'a>(
    report: &'a ComposeReport,
    options: &'a crate::markdown::compose::ComposeRequest,
    verdict: Option<FinalVerdict<'a>>,
    missing_roots: Option<MissingRootsSince<'a>>,
) -> Option<BlockingGuard<'a>> {
    use super::context::report::UnknownRootCandidate;
    let policy = options.blocking_policy();
    if policy.is_empty() || options.defer_expression_failures {
        return None;
    }
    let mut seen: Vec<ComposeWarning> = Vec::new();
    let mut candidates: Vec<UnknownRootCandidate> = Vec::new();
    let mut missing_roots = verdict.and(missing_roots);
    // Boxed: the guard is held across expression evaluation, which recurs
    // through nested compositions, so its captures stay off that stack.
    Some(Box::new(move |new: &[ComposeWarning]| {
        let mut blocked = new.iter().any(|warning| policy.blocks_warning(warning));
        seen.extend_from_slice(new);
        if let (Some(verdict), Some((checked, since))) = (verdict, missing_roots.as_mut()) {
            let first_new = candidates.len();
            for (root, locus) in since(*checked) {
                *checked += 1;
                let known = |candidate: &UnknownRootCandidate| candidate.root == root;
                if !report.unknown_root_candidates.as_slice().iter().any(known) && !candidates.iter().any(known) {
                    candidates.push(UnknownRootCandidate { root, stage: "interpolation", locus, event: Default::default() });
                }
            }
            blocked = blocked
                || (candidates.len() > first_new
                    && super::unknown_identifiers::undeclared_warnings(
                        &candidates[first_new..],
                        verdict.markdown,
                        options,
                        verdict.state,
                        verdict.schemas,
                    )
                    .iter()
                    .any(|warning| policy.blocks_warning(warning)));
        }
        if blocked {
            return stop_if_blocked_with(report, options, verdict, &seen, &candidates);
        }
        // A nested child's stop that an `||` fallback absorbed.
        options.nested_compose.take_blocked().map_or(Ok(()), Err)
    }))
}

/// The check a stage that adds its findings straight to the report (page-block
/// and transclusion `when=` conditions) makes before each condition it
/// evaluates; `None` without a blocking policy. Like [`blocking_guard`], each
/// check judges only what the report gained since the last.
pub(crate) struct ReportWatch<'a> {
    options: &'a crate::markdown::compose::ComposeRequest,
    verdict: FinalVerdict<'a>,
    warnings: usize,
    candidates: usize,
}

impl<'a> ReportWatch<'a> {
    pub(crate) fn new(
        report: &ComposeReport,
        options: &'a crate::markdown::compose::ComposeRequest,
        verdict: FinalVerdict<'a>,
    ) -> Option<Self> {
        let active = !options.blocking_policy().is_empty() && !options.defer_expression_failures;
        active.then(|| Self {
            options,
            verdict,
            warnings: report.warnings.len(),
            candidates: report.unknown_root_candidates.len(),
        })
    }

    /// Stops when a warning or undeclared read `report` gained since the last
    /// check blocks (see [`stop_if_blocked`]).
    pub(crate) fn check(&mut self, report: &ComposeReport) -> MarkdownResult<()> {
        let policy = self.options.blocking_policy();
        let warnings = report.warnings.get(self.warnings..).unwrap_or_default();
        let candidates = report.unknown_root_candidates.as_slice().get(self.candidates..).unwrap_or_default();
        self.warnings = report.warnings.len();
        self.candidates = report.unknown_root_candidates.len();
        let blocked = warnings.iter().any(|warning| policy.blocks_warning(warning))
            || (!candidates.is_empty()
                && super::unknown_identifiers::undeclared_warnings(
                    candidates,
                    self.verdict.markdown,
                    self.options,
                    self.verdict.state,
                    self.verdict.schemas,
                )
                .iter()
                .any(|warning| policy.blocks_warning(warning)));
        if blocked {
            return stop_if_blocked(report, self.options, Some(self.verdict));
        }
        self.options.nested_compose.take_blocked().map_or(Ok(()), Err)
    }
}

/// Runs one frontmatter interpolation pass, attributing a failure to where
/// the failing value came from. A blocking warning one expression reports
/// stops the next, which may compose nested content that runs a shell.
///
/// Out of line, like `finish_document`: its guard and failure temporaries
/// would otherwise sit in the pipeline frame that recurs once per nested
/// composition.
/// Replaces the files bound to each key an interpolation pass rewrote with
/// those its new value bound.
fn bind_rewritten_files(
    options: &mut crate::markdown::compose::ComposeRequest,
    rewritten: Vec<(String, crate::markdown::compose::FileValueBindings)>,
) {
    for (key, files) in rewritten {
        let at = [super::value_origin::ValuePathSegment::Key(key)];
        options.file_values.replace(&at, files.select(&at));
    }
}

#[inline(never)]
fn interpolate_frontmatter_pass(
    markdown: &mut Markdown,
    provenance: &mut super::value_origin::FrontmatterProvenance,
    options: &crate::markdown::compose::ComposeRequest,
    report: &mut ComposeReport,
    prepared_schemas: &schema_validation::PreparedSchemas,
    pass: frontmatter_interpolation::FrontmatterPass<'_>,
    filled_defaults: &mut Vec<schema_validation::FilledDefault>,
) -> MarkdownResult<frontmatter_interpolation::FrontmatterInterpolationReport> {
    // Each eager file a resolved key holds is bound before its dependents read it.
    let document_files = super::document_files::DocumentFiles::new(prepared_schemas.effective_for(markdown), options);
    // Capture the on-disk locus before borrowing frontmatter so a failure can
    // render an OSC8 link, its authored span, and a focused excerpt instead of
    // the late-binding fallback.
    let fm_source_ctx = markdown.full_source_context_for_errors();
    let fm_authored_ctx = markdown.loaded_source_context_for_errors();
    let mut guard = blocking_guard(report, options, None, None);
    let interpolated = frontmatter_interpolation::interpolate_frontmatter_located(
        markdown.frontmatter_mut(),
        provenance,
        options.context(),
        options.expression_failure_policy(),
        pass,
        Some(options.frontmatter_resolution_context()),
        &options.exclude_keys,
        &options.name_coercion_keys,
        guard.as_deref_mut().map(|guard| guard as &mut dyn FnMut(&[ComposeWarning]) -> MarkdownResult<()>),
        (!options.defer_expression_failures).then(|| report.member_candidates.clone()),
        document_files.as_ref(),
    );
    drop(guard);
    if let Some(document_files) = &document_files {
        for default in document_files.record_defaults(markdown) {
            provenance.data_mut().mark(default.path().to_vec());
            filled_defaults.push(default);
        }
    }
    interpolated.map_err(|mut failure| {
        // The failed document keeps what the pass reported before failing.
        report.add_warnings(std::mem::take(&mut failure.warnings));
        attribute_frontmatter_failure(failure, markdown, options, fm_authored_ctx, &fm_source_ctx)
    })
}

/// Runs the passive call check and adds its warnings to `report`; the
/// warnings found before a rejection are reported with it, as a later
/// stage's failure keeps the earlier warnings. The undeclared-member
/// candidates it found are kept on `report` for the evaluating stages
/// ([`ComposeReport::member_candidates`]), and so are the call advisories
/// inside a guarded inclusion target, for the transclusion stage that
/// reaches it ([`ComposeReport::held_advisories`]).
///
/// Out of line, like `finish_document`: its temporaries would otherwise sit
/// in the pipeline frame that recurs once per nested composition.
#[inline(never)]
fn run_call_precheck(
    markdown: &Markdown,
    provenance: &super::value_origin::FrontmatterProvenance,
    options: &crate::markdown::compose::ComposeRequest,
    prepared_schemas: &schema_validation::PreparedSchemas,
    report: &mut ComposeReport,
) -> MarkdownResult<()> {
    use super::call_precheck::{PrecheckFailure, check_document};
    let site = prepared_schemas.site_schema_for(markdown);
    match check_document(markdown, provenance, options, &site) {
        Ok((warnings, candidates, held)) => {
            report.add_warnings(warnings);
            report.member_candidates = std::sync::Arc::new(candidates);
            report.held_advisories = held;
            Ok(())
        }
        Err(PrecheckFailure::Frontmatter { failure, earlier }) => {
            report.add_warnings(earlier);
            Err(attribute_frontmatter_failure(
                failure,
                markdown,
                options,
                markdown.loaded_source_context_for_errors(),
                &markdown.full_source_context_for_errors(),
            ))
        }
        Err(PrecheckFailure::Body { error, earlier }) => {
            report.add_warnings(earlier);
            Err(*error)
        }
        // A blocking finding is known before anything runs, so it stops the
        // document here rather than after its effects.
        Err(PrecheckFailure::Blocked { blocking, rest }) => {
            Err(crate::markdown::types::MarkdownError::BlockedDiagnostics {
                blocking,
                earlier: report.warnings.iter().cloned().chain(rest).collect(),
            })
        }
    }
}

#[inline(never)]
fn new_document_report() -> Box<ComposeReport> {
    Box::default()
}

/// A document's report on success; on failure, the error, with the warnings
/// the document had reported kept in `runtime` for the root.
#[inline(never)]
fn finish_document(
    result: MarkdownResult<()>,
    report: Box<ComposeReport>,
    runtime: &shell_expansion::types::PipelineRuntime,
) -> MarkdownResult<ComposeReport> {
    match result {
        Ok(()) => Ok(*report),
        Err(error) => {
            runtime.record_failed_document(report.warnings);
            Err(error)
        }
    }
}

/// Attributes a frontmatter interpolation failure to where its value came
/// from: a value inside a setter names that setter, a value a supplier won (a
/// caller override, `--state` filling it) names that supplier (R5), and any
/// other is anchored to its authored span in the document.
fn attribute_frontmatter_failure(
    failure: frontmatter_interpolation::LocatedFrontmatterError,
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
    authored: Option<biscuit_terminal::errors::SourceContext>,
    on_disk: &biscuit_terminal::errors::SourceContext,
) -> crate::markdown::types::MarkdownError {
    if let Some(argument) = failing_setter(&failure, options) {
        return (*failure.error).with_supplier(crate::markdown::compose::Supplier::setter(argument).facts());
    }
    if let crate::markdown::types::MarkdownError::Interpolation { key: Some(key), .. } = failure.error.as_ref()
        && let Some(supplier) = failure
            .location
            .as_ref()
            .and_then(|location| markdown.value_supplier_at(&location.path))
            .or_else(|| markdown.value_supplier(key))
    {
        let supplier = supplier.facts();
        return (*failure.error).with_supplier(supplier);
    }
    failure.into_anchored(authored).with_on_disk_source(on_disk)
}

/// The setter that supplied the value a frontmatter failure happened in. With no
/// proven location, only a setter that replaced the whole key is certain.
fn failing_setter<'o>(
    failure: &frontmatter_interpolation::LocatedFrontmatterError,
    options: &'o crate::markdown::compose::ComposeRequest,
) -> Option<&'o str> {
    if let Some(location) = &failure.location {
        return options.setters.argument_covering(&location.path);
    }
    let crate::markdown::types::MarkdownError::Interpolation { key: Some(key), .. } = failure.error.as_ref() else {
        return None;
    };
    options
        .setters
        .names_whole_key(key)
        .then(|| options.setters.argument_covering(&[frontmatter_interpolation::ValuePathSegment::Key(key.clone())]))
        .flatten()
}

/// Records frontmatter undeclared-property reads, each located at its top-level key.
fn add_frontmatter_candidates(
    report: &mut ComposeReport,
    stage: &'static str,
    roots: Vec<(String, super::expression::absence::MissingRoot)>,
) {
    for (key, root) in roots {
        report.add_unknown_root_candidates(stage, vec![root], |_| {
            super::context::report::CandidateLocus::FrontmatterKey(key.clone())
        });
    }
}

/// Whether this pipeline owns the up-front pre-approved command gate: the
/// request root, with a pre-approved set and a shell-executing stage enabled.
pub(crate) fn preflight_gate_applies(
    options: &crate::markdown::compose::ComposeRequest,
    runtime: &shell_expansion::types::PipelineRuntime,
) -> bool {
    options.pre_approved_commands.is_some()
        && runtime.is_root()
        && (options.is_enabled(ComposeOperation::FrontmatterShellExpansion)
            || options.is_enabled(ComposeOperation::ShellExpansion)
            || options.is_enabled(ComposeOperation::ShellBlocks))
}

/// The effective-state inputs of one document: its prepared frontmatter over
/// the state it inherited, under the request's merge and `ctx` rules.
///
/// Composition builds the state its stages (and its transcluded children)
/// read from this, and pre-flight discovery builds the state it hands a child
/// from it, so both derive a child's inherited values the same way. Callers
/// add stage-specific inputs (presentation values, the lazy `current` scope)
/// before building.
pub(crate) fn document_state_builder(
    markdown: &Markdown,
    options: &crate::markdown::compose::ComposeRequest,
) -> EffectiveStateBuilder {
    EffectiveStateBuilder::new()
        .with_frontmatter(
            markdown
                .frontmatter()
                .as_map()
                .iter()
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect(),
        )
        .with_external_state(
            options
                .external_state
                .clone()
                .unwrap_or(Value::Object(Map::new())),
        )
        .with_merge_strategy(crate::markdown::MergeStrategy::PreferDocument)
        .with_replace_parent_wins(options.replace_parent_wins)
        .with_context(options.context().clone())
        .with_allow_ctx_override(options.allow_ctx_override)
        .with_name_coercion_keys(options.name_coercion_keys.clone())
}

/// The warning of a non-object `ctx` replaced by the runtime context. Out of
/// line: the pipeline's frame recurs once per nested composition.
#[inline(never)]
fn ctx_override_warning() -> ComposeWarning {
    ComposeWarning {
        code: Some(super::policy::CTX_OVERRIDE_CODE.to_string()),
        ..ComposeWarning::new("context", "Document ctx was not an object; replaced with runtime context")
    }
}
