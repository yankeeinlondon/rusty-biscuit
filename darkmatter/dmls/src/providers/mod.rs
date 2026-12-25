//! The provider registry (AD-5).
//!
//! Each LSP capability is answered by an ordered chain of providers — the
//! Markdown substrate first, the Darkmatter overlay after (overlay lands in
//! Phases 7/9). A single [`Provider`] trait carries one defaulted method per
//! capability; [`ProviderRegistry`] holds the ordered `Vec` and applies the
//! design's per-capability merge policy. Every provider call is wrapped in a
//! panic boundary so one misbehaving provider degrades to an empty
//! contribution and a logged warning instead of taking down the request loop.

pub mod code_actions;
pub mod collections;
pub mod completion;
pub mod definition;
pub mod diagnostics;
pub mod dsl;
pub mod edits;
pub mod folding;
pub mod formatting;
pub mod frontmatter;
pub mod hover;
#[cfg(test)]
mod lifecycle_host_tests;
pub mod location;
pub(crate) mod option_argument;
pub mod reference_hover;
pub mod references;
pub mod rename;
pub mod semantic_tokens;
pub mod symbols;
pub mod type_definition_argument;
pub mod wiki;

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use lsp_types::{
    CompletionItem, Diagnostic, DocumentHighlight, DocumentLink, DocumentSymbol, FoldingRange,
    Hover, Location, Position, Uri, WorkspaceSymbol,
};

use biscuit_file::FileResolutionContext;

use crate::capabilities::ClientProfile;
use crate::context::{ContextFailure, DocumentResolution, ReferenceTarget, resolve_reference};
use crate::config::DmlsConfig;
use crate::graph::{DocumentId, WorkspaceGraph};
use crate::overlay::DocumentOverlay;
use crate::overlay::event_views::LifecycleHost;
use crate::overlay::schema::standalone_semantic_region_covers;
use crate::source_map::SourceMap;

/// Everything a provider needs to answer a request about one open document.
///
/// Borrows the live open-buffer snapshot (`text` + `source_map`, both
/// version-stamped) and the current immutable workspace graph; `doc_id` is the
/// current document's node in that graph (`None` when a fresh buffer has not
/// yet been indexed into the loaded snapshot).
pub struct DocumentContext<'a> {
    /// Occurrences shared by the open buffer when no frontmatter overlay exists.
    pub events: Option<&'a crate::workspace::documents::DocumentEvents>,
    /// The document URI.
    pub uri: &'a Uri,
    /// The document's resolved filesystem path (the graph's logical key).
    pub path: &'a Path,
    /// The exact buffer text.
    pub text: &'a str,
    /// Byte ↔ position map for this `(uri, version)`.
    pub source_map: &'a SourceMap,
    /// The graph to answer from: the live snapshot, or for references a
    /// request graph over the index store's candidates.
    pub graph: &'a WorkspaceGraph,
    /// This document's id in `graph`, if indexed.
    pub doc_id: Option<DocumentId>,
    /// Effective configuration.
    pub config: &'a DmlsConfig,
    /// Per-client capability gates.
    pub profile: &'a ClientProfile,
    /// The document's schema and authoring overlay, including a matched event
    /// template whose frontmatter is missing. Ordinary Markdown without
    /// frontmatter has no overlay.
    pub overlay: Option<&'a DocumentOverlay>,
    /// The document's file-resolution context, or why it has none. Every
    /// file reference resolves through it; with a failure, none resolves.
    pub resolution: &'a DocumentResolution,
    /// The host view of a document whose overlay carries none (no
    /// frontmatter), selected by the server under its configuration's
    /// installed registrations ([`OverlayState::unframed_host`](crate::overlay::OverlayState::unframed_host)).
    /// `None` outside a server, where [`Self::host_view`] falls back.
    pub host: Option<Arc<crate::overlay::hosts::HostView>>,
}

impl DocumentContext<'_> {
    pub(crate) fn user_event(&self, key: String, capture: impl FnOnce() -> darkmatter::user_events::catalog::EventOccurrence) -> darkmatter::user_events::catalog::EventOccurrence {
        if let Some(overlay) = self.overlay { overlay.analysis.user_event(key, capture) }
        else if let Some(events) = self.events { events.capture(key, capture) }
        else { capture().with_app(darkmatter::user_events::EventApp::Dmls) }
    }

    /// The shared text of the open snapshot this context borrows, for a
    /// finding that retains its authored site. `None` for a context built
    /// without a snapshot store, whose findings keep one line.
    pub(crate) fn snapshot_source(&self) -> Option<&Arc<str>> {
        self.events?.source().filter(|source| std::ptr::eq(source.as_ptr(), self.text.as_ptr()) && source.len() == self.text.len())
    }

    /// The authored line at `range`'s start, located at one-based character
    /// `column`, with the snapshot retained around it when this context
    /// borrows one.
    pub(crate) fn excerpt_at(&self, range: lsp_types::Range, column: usize) -> Option<darkmatter::findings::DiagnosticExcerpt> {
        use darkmatter::findings::DiagnosticExcerpt;
        let file = Some(self.path.to_path_buf());
        let line = range.start.line as usize + 1;
        let start = self.source_map.lsp_to_byte(range.start)?;
        let end = self.source_map.lsp_to_byte(range.end).filter(|end| *end >= start).unwrap_or(start);
        match self.snapshot_source() {
            Some(source) => DiagnosticExcerpt::anchored(file, source, start..end, line, column),
            None => DiagnosticExcerpt::at_offset(file, self.text, start, line, column),
        }
    }

    pub(crate) fn occurrence_for(&self, event: &serde_json::Value) -> Option<darkmatter::user_events::catalog::EventOccurrence> {
        self.overlay.and_then(|overlay| overlay.analysis.occurrence_for(event))
            .or_else(|| self.events.and_then(|events| events.occurrence_for(event)))
    }

    /// The file-resolution context, or why the document has none.
    pub fn file_context(&self) -> Result<&FileResolutionContext, &ContextFailure> {
        self.resolution.context()
    }

    /// The copy of the compiled-in source `source` in the document's
    /// repository, when it holds that file with the compiled text
    /// ([`crate::workspace::shipped_checkout_copy`]).
    pub(crate) fn shipped_checkout_copy(&self, source: &Path) -> Option<PathBuf> {
        crate::workspace::shipped_checkout_copy(self.file_context().ok()?.repository_root()?, source)
    }

    /// Resolves `raw` against the document's context, probing the
    /// filesystem; `None` when the document has no context.
    pub fn resolve_reference(&self, raw: &str) -> Option<ReferenceTarget> {
        self.file_context().ok().map(|context| resolve_reference(context, raw))
    }

    /// The host this document is analyzed as: the view its overlay's schema
    /// preparation selected, else the one the server selected for a
    /// document without frontmatter ([`Self::host`]). With neither (a
    /// context built outside a server, which has no installed
    /// registrations) it is the `md` host.
    pub fn host_view(&self) -> Arc<crate::overlay::hosts::HostView> {
        if let Some(view) = self.overlay.and_then(|overlay| overlay.host.as_ref()).or(self.host.as_ref()) {
            return Arc::clone(view);
        }
        Arc::new(crate::overlay::hosts::HostView::md())
    }
}

/// One member of a capability chain.
///
/// Every method defaults to an empty contribution, so a provider implements
/// only the capabilities it participates in.
#[allow(unused_variables)]
pub trait Provider: Send + Sync {
    /// Stable name for logging.
    fn name(&self) -> &'static str;

    /// Heading-hierarchy document symbols.
    fn document_symbols(&self, ctx: &DocumentContext) -> Vec<DocumentSymbol> {
        Vec::new()
    }

    /// Workspace-wide symbols matching `query`.
    fn workspace_symbols(&self, query: &str, documents: &[symbols::SymbolDocument]) -> Vec<WorkspaceSymbol> {
        Vec::new()
    }

    /// Definition locations for the construct under `offset`.
    fn definition(&self, ctx: &DocumentContext, offset: usize) -> Vec<Location> {
        Vec::new()
    }

    /// Document links (resolved eagerly; targets are cheap path joins).
    fn document_links(&self, ctx: &DocumentContext) -> Vec<DocumentLink> {
        Vec::new()
    }

    /// Reference locations for the construct under `offset`.
    fn references(&self, ctx: &DocumentContext, offset: usize, include_declaration: bool) -> Vec<Location> {
        Vec::new()
    }

    /// Same-document highlights for the construct under `offset`.
    fn document_highlights(&self, ctx: &DocumentContext, offset: usize) -> Vec<DocumentHighlight> {
        Vec::new()
    }

    /// Folding ranges for the whole document.
    fn folding_ranges(&self, ctx: &DocumentContext) -> Vec<FoldingRange> {
        Vec::new()
    }

    /// Hover for the construct under `offset`.
    fn hover(&self, ctx: &DocumentContext, offset: usize) -> Option<Hover> {
        None
    }

    /// Completion items at `offset`.
    fn completion(&self, ctx: &DocumentContext, offset: usize) -> Vec<CompletionItem> {
        Vec::new()
    }

    /// Push diagnostics for the whole document.
    fn diagnostics(&self, ctx: &DocumentContext) -> Vec<Diagnostic> {
        Vec::new()
    }

    /// Whether [`Self::diagnostics_with_host`] reads the lifecycle host, so
    /// a combined pass must supply it (and drops this provider's
    /// diagnostics when discovering it panics).
    fn reads_lifecycle_host(&self) -> bool {
        false
    }

    /// [`Self::diagnostics`] under `host`, the lifecycle host the combined
    /// pass discovered once for every provider; a provider must not
    /// rediscover it here.
    fn diagnostics_with_host(&self, ctx: &DocumentContext, host: &LifecycleHost) -> Vec<Diagnostic> {
        self.diagnostics(ctx)
    }
}

/// The Markdown substrate provider — the only Layer-0 provider.
///
/// Each capability delegates to a focused module (`symbols`, `definition`, …)
/// so the design's "one module per capability" shape holds even though a
/// single trait impl registers them all.
pub struct SubstrateProvider;

impl Provider for SubstrateProvider {
    fn name(&self) -> &'static str {
        "substrate"
    }

    fn document_symbols(&self, ctx: &DocumentContext) -> Vec<DocumentSymbol> {
        symbols::document_symbols(ctx)
    }

    fn workspace_symbols(&self, query: &str, documents: &[symbols::SymbolDocument]) -> Vec<WorkspaceSymbol> {
        symbols::workspace_symbols(query, documents)
    }

    fn definition(&self, ctx: &DocumentContext, offset: usize) -> Vec<Location> {
        definition::definition(ctx, offset)
    }

    fn document_links(&self, ctx: &DocumentContext) -> Vec<DocumentLink> {
        definition::document_links(ctx)
    }

    fn references(&self, ctx: &DocumentContext, offset: usize, include_declaration: bool) -> Vec<Location> {
        references::references(ctx, offset, include_declaration)
    }

    fn document_highlights(&self, ctx: &DocumentContext, offset: usize) -> Vec<DocumentHighlight> {
        references::document_highlights(ctx, offset)
    }

    fn folding_ranges(&self, ctx: &DocumentContext) -> Vec<FoldingRange> {
        folding::folding_ranges(ctx)
    }

    fn hover(&self, ctx: &DocumentContext, offset: usize) -> Option<Hover> {
        // Hover arbitration is first-non-empty-wins and the substrate runs
        // first, so a Layer-0 claim is final. Inside an activated standalone
        // schema region that is the wrong answer — the region is a declared
        // type, not prose — and the ordering cannot be reversed without giving
        // the overlay precedence over Markdown everywhere. Declining here is
        // the narrow fix: it is scoped to spans a schema document already owns,
        // so no ordinary Markdown buffer can reach it. A whole YAML
        // document's root `$schema` contract is such a declaration too.
        if ctx
            .overlay
            .is_some_and(|overlay| {
                standalone_semantic_region_covers(&overlay.schema_authoring, offset)
                    || overlay.yaml_contract_covers(offset)
            })
        {
            return None;
        }
        // The same ordering problem for a body `{{ … }}`: a heading or link
        // claims its whole span, which would hide the DSL provider's more
        // specific expression hover for an interpolation inside it.
        if crate::overlay::expressions::interpolation_at(ctx.text, dsl::body_base(ctx.text), offset).is_some() {
            return None;
        }
        hover::hover(ctx, offset)
    }

    fn completion(&self, ctx: &DocumentContext, offset: usize) -> Vec<CompletionItem> {
        completion::completion(ctx, offset)
    }

    fn diagnostics(&self, ctx: &DocumentContext) -> Vec<Diagnostic> {
        diagnostics::diagnostics(ctx)
    }
}

/// The Layer-1 wiki-link provider (R-8).
///
/// Registered after the substrate so its contributions merge on top of plain
/// Markdown. Every method self-gates on `wiki.enable` and reads the resolution
/// pre-computed on each wiki-link node — no filesystem access at request time.
pub struct WikiProvider;

impl Provider for WikiProvider {
    fn name(&self) -> &'static str {
        "wiki"
    }

    fn definition(&self, ctx: &DocumentContext, offset: usize) -> Vec<Location> {
        wiki::definition(ctx, offset)
    }

    fn document_links(&self, ctx: &DocumentContext) -> Vec<DocumentLink> {
        wiki::document_links(ctx)
    }

    fn references(&self, ctx: &DocumentContext, offset: usize, include_declaration: bool) -> Vec<Location> {
        wiki::references(ctx, offset, include_declaration)
    }

    fn document_highlights(&self, ctx: &DocumentContext, offset: usize) -> Vec<DocumentHighlight> {
        wiki::document_highlights(ctx, offset)
    }

    fn hover(&self, ctx: &DocumentContext, offset: usize) -> Option<Hover> {
        wiki::hover(ctx, offset)
    }

    fn completion(&self, ctx: &DocumentContext, offset: usize) -> Vec<CompletionItem> {
        wiki::completion(ctx, offset)
    }

    fn diagnostics(&self, ctx: &DocumentContext) -> Vec<Diagnostic> {
        wiki::diagnostics(ctx)
    }
}

/// The Layer-2 frontmatter provider (schema intelligence).
///
/// Registered after the substrate and wiki providers so its frontmatter
/// contributions merge on top. Every method self-gates on the presence of the
/// [`DocumentOverlay`](crate::overlay::DocumentOverlay) in the context — a
/// document with no frontmatter block never reaches the overlay logic.
pub struct FrontmatterProvider;

impl Provider for FrontmatterProvider {
    fn name(&self) -> &'static str {
        "frontmatter"
    }

    fn document_symbols(&self, ctx: &DocumentContext) -> Vec<DocumentSymbol> {
        frontmatter::document_symbols(ctx)
    }

    fn definition(&self, ctx: &DocumentContext, offset: usize) -> Vec<Location> {
        frontmatter::definition(ctx, offset)
    }

    fn document_links(&self, ctx: &DocumentContext) -> Vec<DocumentLink> {
        frontmatter::document_links(ctx)
    }

    fn folding_ranges(&self, ctx: &DocumentContext) -> Vec<FoldingRange> {
        frontmatter::folding_ranges(ctx)
    }

    fn hover(&self, ctx: &DocumentContext, offset: usize) -> Option<Hover> {
        frontmatter::hover(ctx, offset)
    }

    fn completion(&self, ctx: &DocumentContext, offset: usize) -> Vec<CompletionItem> {
        frontmatter::completion(ctx, offset)
    }

    fn diagnostics(&self, ctx: &DocumentContext) -> Vec<Diagnostic> {
        frontmatter::diagnostics(ctx)
    }

    fn reads_lifecycle_host(&self) -> bool {
        true
    }

    fn diagnostics_with_host(&self, ctx: &DocumentContext, host: &LifecycleHost) -> Vec<Diagnostic> {
        crate::diagnostics::frontmatter::diagnostics_with_host(ctx, host)
    }
}

/// The Layer-3 Darkmatter DSL provider: directives, transclusion,
/// interpolation, shell awareness, and fenced-language diagnostics.
///
/// Registered last so its contributions merge on top of every other provider;
/// each capability re-scans the buffer with the passive Phase-8 library scanners
/// and never executes a directive, expression, or command.
pub struct DslProvider;

impl Provider for DslProvider {
    fn name(&self) -> &'static str {
        "dsl"
    }

    fn definition(&self, ctx: &DocumentContext, offset: usize) -> Vec<Location> {
        if is_yaml_document(ctx) {
            return Vec::new();
        }
        dsl::definition(ctx, offset)
    }

    fn document_links(&self, ctx: &DocumentContext) -> Vec<DocumentLink> {
        if is_yaml_document(ctx) {
            return Vec::new();
        }
        dsl::document_links(ctx)
    }

    fn references(&self, ctx: &DocumentContext, offset: usize, include_declaration: bool) -> Vec<Location> {
        if is_yaml_document(ctx) {
            return Vec::new();
        }
        dsl::references(ctx, offset, include_declaration)
    }

    fn folding_ranges(&self, ctx: &DocumentContext) -> Vec<FoldingRange> {
        if is_yaml_document(ctx) {
            return Vec::new();
        }
        dsl::folding_ranges(ctx)
    }

    fn hover(&self, ctx: &DocumentContext, offset: usize) -> Option<Hover> {
        if is_yaml_document(ctx) {
            return None;
        }
        dsl::hover(ctx, offset)
    }

    fn completion(&self, ctx: &DocumentContext, offset: usize) -> Vec<CompletionItem> {
        if is_yaml_document(ctx) {
            return Vec::new();
        }
        dsl::completion(ctx, offset)
    }

    fn diagnostics(&self, ctx: &DocumentContext) -> Vec<Diagnostic> {
        if is_yaml_document(ctx) {
            return Vec::new();
        }
        dsl::diagnostics(ctx)
    }
}

/// Whether `ctx` is a whole YAML document, which has no Markdown body: the
/// body's directives, interpolations, and shell spans are not its syntax.
fn is_yaml_document(ctx: &DocumentContext) -> bool {
    crate::overlay::is_yaml_path(ctx.path)
}

/// Result cap for workspace symbol queries (design "workspace symbols: …
/// result cap").
const WORKSPACE_SYMBOL_CAP: usize = 256;

/// The ordered provider chain and its per-capability merge policies.
pub struct ProviderRegistry {
    providers: Vec<Box<dyn Provider>>,
}

impl Default for ProviderRegistry {
    fn default() -> Self {
        Self::with_substrate()
    }
}

impl ProviderRegistry {
    /// The default registry: the Markdown substrate followed by the Layer-1
    /// wiki provider (self-gated on `wiki.enable`). Later overlay providers
    /// (Phases 7/9) append after these, per AD-5.
    pub fn with_substrate() -> Self {
        Self {
            providers: vec![
                Box::new(SubstrateProvider),
                Box::new(WikiProvider),
                Box::new(FrontmatterProvider),
                Box::new(DslProvider),
            ],
        }
    }

    /// Runs `call` on each provider inside a panic boundary, discarding (and
    /// logging) a provider that panics.
    fn collect<T>(&self, capability: &str, mut call: impl FnMut(&dyn Provider) -> Vec<T>) -> Vec<T> {
        let mut merged = Vec::new();
        for provider in &self.providers {
            match catch_unwind(AssertUnwindSafe(|| call(provider.as_ref()))) {
                Ok(items) => merged.extend(items),
                Err(_) => {
                    tracing::error!(provider = provider.name(), capability, "provider panicked");
                }
            }
        }
        merged
    }

    /// Document symbols: union, containment order preserved by the provider.
    pub fn document_symbols(&self, ctx: &DocumentContext) -> Vec<DocumentSymbol> {
        self.collect("documentSymbol", |p| p.document_symbols(ctx))
    }

    /// Workspace symbols: union across providers, capped.
    pub fn workspace_symbols(&self, query: &str, documents: &[symbols::SymbolDocument]) -> Vec<WorkspaceSymbol> {
        let mut merged = self.collect("workspaceSymbol", |p| p.workspace_symbols(query, documents));
        merged.truncate(WORKSPACE_SYMBOL_CAP);
        merged
    }

    /// Definition: union of locations, deduplicated.
    pub fn definition(&self, ctx: &DocumentContext, offset: usize) -> Vec<Location> {
        dedup_locations(self.collect("definition", |p| p.definition(ctx, offset)))
    }

    /// Document links: union, deduplicated by range.
    pub fn document_links(&self, ctx: &DocumentContext) -> Vec<DocumentLink> {
        let mut merged = self.collect("documentLink", |p| p.document_links(ctx));
        merged.sort_by_key(|link| (link.range.start.line, link.range.start.character));
        merged.dedup_by_key(|link| link.range);
        merged
    }

    /// References: union, deduplicated by location.
    pub fn references(&self, ctx: &DocumentContext, offset: usize, include_declaration: bool) -> Vec<Location> {
        dedup_locations(self.collect("references", |p| p.references(ctx, offset, include_declaration)))
    }

    /// Document highlights: union within the current document, deduplicated.
    pub fn document_highlights(&self, ctx: &DocumentContext, offset: usize) -> Vec<DocumentHighlight> {
        let mut merged = self.collect("documentHighlight", |p| p.document_highlights(ctx, offset));
        merged.sort_by_key(|h| (h.range.start.line, h.range.start.character));
        merged.dedup_by_key(|h| h.range);
        merged
    }

    /// Folding: union, containment-sorted by start line.
    pub fn folding_ranges(&self, ctx: &DocumentContext) -> Vec<FoldingRange> {
        let mut merged = self.collect("foldingRange", |p| p.folding_ranges(ctx));
        merged.sort_by_key(|f| (f.start_line, f.end_line));
        merged
    }

    /// Hover: first non-empty wins.
    ///
    /// Every provider reads the overlay's compatibility projection
    /// ([`DocumentOverlay::presentation`](crate::overlay::DocumentOverlay::presentation))
    /// and the host view's ([`HostView::presentation`](crate::overlay::hosts::HostView::presentation))
    /// when they have one, so a named type used once is presented as written,
    /// inline, while completion labels and diagnostics read the stored
    /// definitions (completion formats its type details from the same
    /// projections: `dsl::with_site_scopes`, `dsl::presented_host_catalogs`).
    pub fn hover(&self, ctx: &DocumentContext, offset: usize) -> Option<Hover> {
        let presentation = ctx.overlay.and_then(crate::overlay::DocumentOverlay::presentation);
        let host = ctx.host.as_ref().map(crate::overlay::hosts::HostView::presentation);
        let projected = DocumentContext { overlay: presentation.as_ref().or(ctx.overlay), host, ..*ctx };
        let ctx = &projected;
        for provider in &self.providers {
            match catch_unwind(AssertUnwindSafe(|| provider.hover(ctx, offset))) {
                Ok(Some(hover)) => return Some(hover),
                Ok(None) => {}
                Err(_) => tracing::error!(provider = provider.name(), "hover provider panicked"),
            }
        }
        None
    }

    /// Completion: union, deduplicated by label + kind.
    pub fn completion(&self, ctx: &DocumentContext, offset: usize) -> Vec<CompletionItem> {
        let mut merged = self.collect("completion", |p| p.completion(ctx, offset));
        merged.dedup_by(|a, b| a.label == b.label && a.kind == b.kind);
        merged
    }

    /// Diagnostics with internal checker identities, before the LSP publisher
    /// substitutes each retained occurrence's active classification.
    ///
    /// The lifecycle host is read once for the pass from the document's
    /// selected host view ([`DocumentContext::host_view`]) and shared by
    /// every provider that [reads it](Provider::reads_lifecycle_host).
    pub fn diagnostics(&self, ctx: &DocumentContext) -> Vec<Diagnostic> {
        crate::work_counters::record_provider_diagnostic_run();
        self.diagnostics_discovering(ctx, pass_lifecycle_host)
    }

    /// [`Self::diagnostics`] with the pass's host from `discover`, which runs
    /// inside its own panic boundary. A panic there is logged as a panic of
    /// each provider that reads the host, and drops their diagnostics, as
    /// the same panic inside those providers would; the others are unaffected.
    fn diagnostics_discovering(
        &self,
        ctx: &DocumentContext,
        discover: impl FnOnce(&DocumentContext) -> LifecycleHost,
    ) -> Vec<Diagnostic> {
        let capability = "diagnostics";
        let host = catch_unwind(AssertUnwindSafe(|| discover(ctx))).ok();
        self.collect(capability, |p| match (p.reads_lifecycle_host(), &host) {
            (false, _) => p.diagnostics(ctx),
            (true, Some(host)) => p.diagnostics_with_host(ctx, host),
            (true, None) => {
                tracing::error!(provider = p.name(), capability, "provider panicked");
                Vec::new()
            }
        })
    }
}

/// The lifecycle host of one diagnostics pass. Only a document with
/// frontmatter has lifecycle stacks to check, so one without is given the
/// `md` host.
fn pass_lifecycle_host(ctx: &DocumentContext) -> LifecycleHost {
    if ctx.overlay.is_none() {
        return LifecycleHost::md();
    }
    LifecycleHost::for_document(ctx)
}

/// Deduplicates locations by `(uri, range)`, preserving first-seen order.
fn dedup_locations(locations: Vec<Location>) -> Vec<Location> {
    let mut seen: Vec<(String, Position, Position)> = Vec::new();
    let mut out = Vec::new();
    for location in locations {
        let key = (
            location.uri.as_str().to_string(),
            location.range.start,
            location.range.end,
        );
        if !seen.contains(&key) {
            seen.push(key);
            out.push(location);
        }
    }
    out
}

/// The document a heading completion at `offset` reads headings from: the
/// target of an anchor in an open link destination (a graph document, or a
/// Markdown file resolution finds outside the graph), or of a wiki heading
/// fragment (a wiki candidate only).
pub(crate) fn completion_heading_target(ctx: &DocumentContext, offset: usize) -> Option<std::path::PathBuf> {
    let document = completion::heading_target(ctx, offset).or_else(|| wiki::heading_target(ctx, offset));
    match document {
        Some(document) => ctx.graph.document(document).map(|record| record.path.to_path_buf()),
        None => completion::heading_target_file(ctx, offset),
    }
}

/// The document the link, wiki link, or transclusion at `offset` in the
/// document at `path` lands on, read from the graph's resolved edges: a
/// graph document, or a Markdown file outside the graph.
pub fn reference_target_at(
    graph: &WorkspaceGraph,
    path: &Path,
    offset: usize,
) -> Option<std::path::PathBuf> {
    use crate::graph::{EdgeKind, EdgeTarget};
    let document = graph.document_id(path)?;
    let references = graph
        .links(document)
        .chain(graph.wiki_links(document))
        .map(|(id, node)| (id, node, EdgeKind::References));
    let transclusions = graph
        .transclusions(document)
        .map(|(id, node)| (id, node, EdgeKind::Transcludes));
    references
        .chain(transclusions)
        .filter(|(_, node, _)| node.span.contains(&offset))
        .find_map(|(id, _, kind)| {
            graph.outgoing(id, kind).find_map(|edge| match &edge.target {
                EdgeTarget::Node(node) => {
                    let target = graph.node(*node)?;
                    graph.document(target.document).map(|record| record.path.to_path_buf())
                }
                EdgeTarget::File(file) => crate::graph::is_markdown_path(file).then(|| file.clone()),
                EdgeTarget::Unresolved(_) => None,
            })
        })
}
