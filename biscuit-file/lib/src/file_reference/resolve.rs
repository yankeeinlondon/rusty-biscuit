use std::path::{Path, PathBuf};

use tracing::{debug, trace};

use crate::file_reference::context::{
    FileResolutionContext, ImplicitBases, ResolutionContext, find_git_root, home_dir,
};
use crate::file_reference::error::{FileReferenceError, classify_error};
pub(crate) use crate::file_reference::lexical::normalize_components;
use crate::file_reference::lexical::simplify_root;
use crate::file_reference::parse;
use crate::file_reference::portable::{PathIdentity, first_seen_by_identity};
use crate::file_reference::{
    CompletionEntryForm, DetailedOutcome, EntryKind, FileReferenceKind, MagicPathList, ParsedReference,
    PartialCompletion, PathTemplate, ProbeDisposition, ProbedCandidate, ReferenceKind,
    ResolutionCandidate, ResolutionFailure, RootProvenance, TemplateSegment, make_candidate,
    make_partial_completion, make_probed,
};

#[cfg(feature = "url")]
use crate::file_reference::Resolved;

/// The engine-level result of a single detailed resolution.
///
/// [`resolve_core`] never returns an `Err`: every failure is a typed
/// [`CoreOutcome::Failed`] carrying its underlying [`FileReferenceError`]. The
/// legacy convenience projection ([`resolve`]) collapses this onto
/// `Result<Option<PathBuf>, _>`.
pub(crate) struct CoreResolution {
    pub candidates: Vec<ProbedCandidate>,
    /// The folders a recursive search walks, known even when the search
    /// failed; empty for any other reference.
    pub search_roots: Vec<PathBuf>,
    pub repository_root: Option<PathBuf>,
    /// The filesystem-anchoring kind that actually drove resolution.
    ///
    /// Differs from the authored kind only when environment interpolation
    /// reclassified a local anchoring reference (OQ1 option 2) -- e.g. an
    /// implicit `{{DIR}}/x.md` whose `DIR` expanded to an absolute path. `None`
    /// for failures that never reached candidate building; the detailed
    /// resolution then falls back to the authored kind.
    pub effective_kind: Option<FileReferenceKind>,
    /// The containment rule a selected candidate is held to, decided after
    /// interpolation; `None` when no rule applies or resolution failed
    /// before candidates were built.
    pub boundary: Option<SelectionBoundary>,
    pub outcome: CoreOutcome,
}

pub(crate) enum CoreOutcome {
    Matched(PathBuf),
    NoMatch,
    Failed(ResolutionFailure, FileReferenceError),
}

impl CoreOutcome {
    /// Split the engine outcome into the public [`DetailedOutcome`] plus the
    /// underlying error (present for every failure except `NoMatch`).
    pub(crate) fn into_parts(self) -> (DetailedOutcome, Option<FileReferenceError>) {
        match self {
            CoreOutcome::Matched(p) => (DetailedOutcome::Matched(p), None),
            CoreOutcome::NoMatch => (DetailedOutcome::Failed(ResolutionFailure::NoMatch), None),
            CoreOutcome::Failed(kind, e) => (DetailedOutcome::Failed(kind), Some(e)),
        }
    }
}

/// Resolve a parsed reference against runtime context, projecting the detailed
/// outcome onto the legacy `Result<Option<PathBuf>, _>` convenience shape
/// without reordering candidates.
pub(crate) fn resolve(
    parsed: &ParsedReference,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
) -> Result<Option<PathBuf>, FileReferenceError> {
    match resolve_core(parsed, magic_paths, vault_roots, ctx, EntryKind::File, &mut |_| true, &mut |_| false).outcome {
        CoreOutcome::Matched(p) => Ok(Some(p)),
        CoreOutcome::NoMatch => Ok(None),
        CoreOutcome::Failed(_, e) => Err(e),
    }
}

/// Resolve a parsed reference into the full engine-level detailed outcome.
///
/// Discovers the repository root at most once (D10) and only for kinds that
/// anchor on it, so an explicit/absolute/home/vault reference performs no git
/// lookup. The kind-specific candidate plan is then probed with a fallible
/// metadata operation.
///
/// `admit` is asked about each location, normalized as
/// [`DetailedResolution::probed_paths`](crate::DetailedResolution::probed_paths)
/// spells it, immediately before it is touched: a direct candidate before its
/// containment check and probe, and every recursive search root before the
/// walk (which lists them all). `false` stops the resolution there with
/// [`CoreOutcome::NoMatch`]; the caller that refused discards the outcome.
///
/// `present` is asked, in the same spelling, about a direct candidate that
/// passed admission and containment but holds nothing on disk; `true` makes
/// it the match (a file the caller holds that is not saved yet). A recursive
/// walk lists only the disk and never asks it.
pub(crate) fn resolve_core(
    parsed: &ParsedReference,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
    kind: EntryKind,
    admit: &mut dyn FnMut(&Path) -> bool,
    present: &mut dyn FnMut(&Path) -> bool,
) -> CoreResolution {
    #[cfg(feature = "url")]
    if matches!(parsed.kind, ReferenceKind::Url(_)) {
        return match interpolated_url_string(&parsed.kind, ctx) {
            Ok(raw) => failed_core(
                ResolutionFailure::UnsupportedRemote,
                FileReferenceError::RemoteNotLocal(raw),
            ),
            Err(e) => failed_core(classify_error(&e), e),
        };
    }

    let interpolated = match interpolate(parsed.kind.template(), ctx) {
        Ok(value) => value,
        Err(e) => return failed_core(classify_error(&e), e),
    };

    // OQ1 option 2: reclassify the local anchoring family from the interpolated
    // payload, rejecting any injected grammar sigil.
    let anchoring = match compute_effective_anchoring(parsed, &interpolated) {
        Ok(anchoring) => anchoring,
        Err(e) => return failed_core(classify_error(&e), e),
    };
    let effective_kind = effective_public_kind(parsed, anchoring);

    let repository_root = match anchored_repository_root(parsed, anchoring, ctx) {
        Ok(root) => root,
        Err(e) => return failed_core(classify_error(&e), e),
    };

    if parsed.recursive {
        if kind == EntryKind::Directory {
            return failed_core(
                ResolutionFailure::InvalidReference,
                FileReferenceError::InvalidSyntax(format!(
                    "recursive reference `{}` searches for files", parsed.authored
                )),
            );
        }
        resolve_recursive_core(
            parsed,
            &interpolated,
            anchoring,
            magic_paths,
            vault_roots,
            ctx,
            repository_root,
            effective_kind,
            admit,
        )
    } else {
        resolve_direct_core(
            parsed,
            &interpolated,
            anchoring,
            magic_paths,
            vault_roots,
            ctx,
            repository_root,
            effective_kind,
            kind,
            admit,
            present,
        )
    }
}

/// The filesystem-anchoring kind a local reference resolves as after one
/// interpolation pass (OQ1 option 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EffectiveAnchoring {
    Absolute,
    ExplicitRelative,
    ImplicitRelative,
}

/// Whether an authored kind is in the local filesystem-anchoring family whose
/// effective anchoring may change after interpolation.
///
/// Only these kinds are reclassified; sigil-pinned and URL kinds keep
/// their author-controlled sigil and are never re-derived from the payload.
fn is_local_anchoring(kind: &ReferenceKind) -> bool {
    matches!(
        kind,
        ReferenceKind::Relative(_)
            | ReferenceKind::ImplicitRelative(_)
            | ReferenceKind::Absolute(_)
    )
}

/// Compute the effective anchoring for a local reference.
///
/// Returns `None` for non-anchoring kinds (magic/repository-root/
/// repository-scoped/vault/home/URL), which
/// keep their authored classification. Recursive references use the same
/// post-interpolation anchoring as direct references because recursion is only
/// a search modifier over the underlying kind.
///
/// ## Errors
///
/// Returns [`FileReferenceError::InvalidSyntax`] when interpolation injects a
/// grammar sigil (`@`, `&`, `^`, `!`, `%`, `vault:`, or a URL scheme); those must stay
/// author-controlled and are never honored from an environment value.
///
/// Returns [`FileReferenceError::ForeignAbsolutePath`] when the payload is
/// absolute in the host-independent grammar but not on this host — a drive or
/// UNC path on POSIX, or a drive-less `/` path on Windows. Used verbatim, such
/// a path would be probed relative to the process CWD (or its current drive),
/// which neither the reference nor the context names.
fn compute_effective_anchoring(
    parsed: &ParsedReference,
    interpolated: &str,
) -> Result<Option<EffectiveAnchoring>, FileReferenceError> {
    if !is_local_anchoring(&parsed.kind) {
        return Ok(None);
    }
    if let Some(sigil) = injected_sigil(interpolated) {
        return Err(FileReferenceError::InvalidSyntax(format!(
            "interpolation produced `{interpolated}`, injecting the `{sigil}` reference \
             sigil; grammar sigils must be author-controlled"
        )));
    }
    Ok(Some(if parse::is_absolute_reference(interpolated) {
        if !Path::new(interpolated).is_absolute() {
            return Err(FileReferenceError::ForeignAbsolutePath {
                path: interpolated.to_string(),
            });
        }
        EffectiveAnchoring::Absolute
    } else if parse::is_explicit_relative(interpolated) {
        EffectiveAnchoring::ExplicitRelative
    } else {
        EffectiveAnchoring::ImplicitRelative
    }))
}

/// Detect an interpolation-injected grammar sigil at the anchor position.
fn injected_sigil(s: &str) -> Option<&'static str> {
    if s.starts_with('@') {
        Some("@")
    } else if s.starts_with('&') {
        Some("&")
    } else if s.starts_with('^') {
        Some("^")
    } else if s.starts_with('!') {
        Some("!")
    } else if s.starts_with('%') {
        Some("%")
    } else if s.starts_with("vault:") {
        Some("vault:")
    } else if parse::starts_with_ignore_ascii_case(s, "http://")
        || parse::starts_with_ignore_ascii_case(s, "https://")
    {
        Some("url scheme")
    } else {
        None
    }
}

pub(crate) fn repository_sigil(kind: &ReferenceKind) -> Option<char> {
    match kind {
        ReferenceKind::RepositoryRoot(_) => Some('&'),
        ReferenceKind::RepositoryScoped(_) => Some('^'),
        _ => None,
    }
}

/// Whether the resolution actually anchors on the repository root.
///
/// An implicit reference that stayed implicit anchors on it; one reclassified
/// to absolute or explicit-relative does not, so no git discovery is triggered.
/// Non-anchoring kinds defer to [`kind_uses_repository_root`].
fn resolution_uses_repository_root(
    parsed: &ParsedReference,
    anchoring: Option<EffectiveAnchoring>,
) -> bool {
    match anchoring {
        Some(EffectiveAnchoring::ImplicitRelative) => true,
        Some(_) => false,
        None => kind_uses_repository_root(&parsed.kind),
    }
}

/// Project the effective anchoring onto a public [`FileReferenceKind`] for
/// diagnostics; falls back to the authored kind for non-reclassified references.
fn effective_public_kind(
    parsed: &ParsedReference,
    anchoring: Option<EffectiveAnchoring>,
) -> FileReferenceKind {
    match anchoring {
        Some(EffectiveAnchoring::Absolute) => FileReferenceKind::Absolute,
        Some(EffectiveAnchoring::ExplicitRelative) => FileReferenceKind::ExplicitRelative,
        Some(EffectiveAnchoring::ImplicitRelative) => FileReferenceKind::ImplicitRelative,
        None => parsed.kind.public_kind(),
    }
}

/// Build a failed [`CoreResolution`] with no attempted candidates.
fn failed_core(failure: ResolutionFailure, error: FileReferenceError) -> CoreResolution {
    CoreResolution {
        candidates: Vec::new(),
        search_roots: Vec::new(),
        repository_root: None,
        effective_kind: None,
        boundary: None,
        outcome: CoreOutcome::Failed(failure, error),
    }
}

/// Whether a reference kind anchors any of its roots on the repository root.
///
/// Only these kinds trigger git discovery; the rest never touch it, so an
/// explicit-relative, absolute, home, or vault reference cannot fail on a git
/// error it never needed.
fn kind_uses_repository_root(kind: &ReferenceKind) -> bool {
    matches!(
        kind,
        ReferenceKind::ImplicitRelative(_)
            | ReferenceKind::Magic(_)
            | ReferenceKind::RepositoryRoot(_)
            | ReferenceKind::RepositoryScoped(_)
    )
}

/// The outcome of probing a single candidate path with a fallible metadata
/// operation.
enum ProbeStep {
    /// The path does not exist (`NotFound`) -- advance the search.
    Missing,
    /// The path has a different entry kind.
    WrongKind,
    /// Metadata matches the requested entry kind.
    Matched,
    /// A permission or other I/O failure -- stop the search.
    Io(std::io::Error),
}

/// Probe a candidate with `fs::metadata`, distinguishing absence from I/O
/// failure. `Path::is_file()` is insufficient because it collapses permission
/// and other I/O errors into `false`. Metadata follows symlinks, so a symlink
/// to a file or directory matches the target kind.
///
/// A name the OS cannot hold (Windows rejects `*` and `?`) cannot exist, so it
/// is absent rather than an I/O failure: `docs/*.md` is a plain miss on every
/// OS.
fn probe_candidate(path: &Path, kind: EntryKind) -> ProbeStep {
    match std::fs::metadata(path) {
        Ok(meta) if match kind {
            EntryKind::File => meta.is_file(),
            EntryKind::Directory => meta.is_dir(),
        } => ProbeStep::Matched,
        Ok(_) => ProbeStep::WrongKind,
        Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::InvalidFilename) => {
            ProbeStep::Missing
        }
        Err(e) => ProbeStep::Io(e),
    }
}

pub(crate) fn parent_directory_exists(path: &Path) -> Result<bool, FileReferenceError> {
    match probe_candidate(path, EntryKind::Directory) {
        ProbeStep::Matched => Ok(true),
        ProbeStep::Missing | ProbeStep::WrongKind => Ok(false),
        ProbeStep::Io(source) => Err(FileReferenceError::Io { path: path.to_path_buf(), source }),
    }
}

#[cfg(feature = "url")]
fn interpolated_url_string(
    kind: &ReferenceKind,
    ctx: &ResolutionContext,
) -> Result<String, FileReferenceError> {
    let template = kind.template();
    let mut raw = String::new();
    for seg in &template.segments {
        match seg {
            TemplateSegment::Literal(l) => raw.push_str(l),
            TemplateSegment::EnvVar(name) => {
                // Source from the captured env snapshot, not live process env,
                // so `resolve_from`/`resolve_in_context` stay honest. A missing
                // var re-emits `{{NAME}}` verbatim (unchanged URL behavior).
                let val = ctx
                    .env
                    .get(name)
                    .cloned()
                    .unwrap_or_else(|| format!("{{{{{name}}}}}"));
                raw.push_str(&val);
            }
        }
    }
    Ok(raw)
}

/// Resolve a parsed reference to a typed [`Resolved`] target.
#[cfg(feature = "url")]
pub(crate) fn resolve_target(
    parsed: &ParsedReference,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
) -> Result<Option<Resolved>, FileReferenceError> {
    if let ReferenceKind::Url(_) = &parsed.kind {
        let raw = interpolated_url_string(&parsed.kind, ctx)?;
        let url = ::url::Url::parse(&raw)
            .map_err(|e| FileReferenceError::InvalidUrl(e.to_string()))?;
        let scheme = url.scheme();
        if scheme != "http" && scheme != "https" {
            return Err(FileReferenceError::InvalidUrl(format!(
                "unsupported scheme: {scheme}"
            )));
        }
        return Ok(Some(Resolved::Remote(url)));
    }

    let local = resolve(parsed, magic_paths, vault_roots, ctx)?;
    Ok(local.map(Resolved::Local))
}

/// Resolve without recursion -- probe the ordered candidate plan.
#[allow(clippy::too_many_arguments)]
fn resolve_direct_core(
    parsed: &ParsedReference,
    interpolated: &str,
    anchoring: Option<EffectiveAnchoring>,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
    repository_root: Option<PathBuf>,
    effective_kind: FileReferenceKind,
    kind: EntryKind,
    admit: &mut dyn FnMut(&Path) -> bool,
    present: &mut dyn FnMut(&Path) -> bool,
) -> CoreResolution {
    let boundary = candidate_boundary(parsed, anchoring, ctx, repository_root.as_deref()).map(SelectionBoundary::from);
    let candidates = match build_candidates(
        parsed,
        interpolated,
        anchoring,
        magic_paths,
        vault_roots,
        ctx,
        repository_root.as_deref(),
    ) {
        Ok(candidates) => candidates,
        Err(e) => {
            let failure = classify_error(&e);
            return CoreResolution {
                candidates: Vec::new(),
                search_roots: Vec::new(),
                repository_root,
                effective_kind: Some(effective_kind),
                boundary: boundary.clone(),
                outcome: CoreOutcome::Failed(failure, e),
            };
        }
    };

    let mut probed: Vec<ProbedCandidate> = Vec::with_capacity(candidates.len());
    for candidate in candidates {
        let location = normalize_absolute(candidate.path(), &ctx.cwd);
        if !admit(&location) {
            return CoreResolution {
                candidates: probed,
                search_roots: Vec::new(),
                repository_root,
                effective_kind: Some(effective_kind),
                boundary: boundary.clone(),
                outcome: CoreOutcome::NoMatch,
            };
        }
        if let Some(rule) = &boundary
            && let Err(error) = validate_containment(rule.as_boundary(), &parsed.authored, candidate.path())
        {
            return CoreResolution {
                candidates: probed,
                search_roots: Vec::new(),
                repository_root,
                effective_kind: Some(effective_kind),
                boundary: boundary.clone(),
                outcome: CoreOutcome::Failed(classify_error(&error), error),
            };
        }
        match probe_candidate(candidate.path(), kind) {
            ProbeStep::Matched => {
                let resolved = normalize_absolute(candidate.path(), &ctx.cwd);
                debug!(?resolved, "resolved file reference");
                probed.push(make_probed(candidate, ProbeDisposition::Matched));
                return CoreResolution {
                    candidates: probed,
                    search_roots: Vec::new(),
                    repository_root,
                    effective_kind: Some(effective_kind),
                    boundary: boundary.clone(),
                    outcome: CoreOutcome::Matched(resolved),
                };
            }
            ProbeStep::Missing if present(&location) => {
                debug!(resolved = ?location, "resolved file reference to a location the caller holds");
                probed.push(make_probed(candidate, ProbeDisposition::Matched));
                return CoreResolution {
                    candidates: probed,
                    search_roots: Vec::new(),
                    repository_root,
                    effective_kind: Some(effective_kind),
                    boundary: boundary.clone(),
                    outcome: CoreOutcome::Matched(location),
                };
            }
            ProbeStep::Missing => {
                trace!(candidate = ?candidate.path(), "candidate missing");
                probed.push(make_probed(candidate, ProbeDisposition::Missing));
            }
            ProbeStep::WrongKind => {
                trace!(candidate = ?candidate.path(), "candidate has the wrong entry kind");
                probed.push(make_probed(candidate, ProbeDisposition::NonFile));
            }
            ProbeStep::Io(err) => {
                // A permission or other I/O failure stops the search
                // with the candidate path and typed source attached; it must not
                // be misreported as absence.
                let kind = err.kind();
                let path = candidate.path().to_path_buf();
                probed.push(make_probed(candidate, ProbeDisposition::Io(kind)));
                let typed = FileReferenceError::Io { path, source: err };
                return CoreResolution {
                    candidates: probed,
                    search_roots: Vec::new(),
                    repository_root,
                    effective_kind: Some(effective_kind),
                    boundary: boundary.clone(),
                    outcome: CoreOutcome::Failed(ResolutionFailure::Io, typed),
                };
            }
        }
    }

    debug!("no candidate matched");
    CoreResolution {
        candidates: probed,
        search_roots: Vec::new(),
        repository_root,
        effective_kind: Some(effective_kind),
        boundary: boundary.clone(),
        outcome: CoreOutcome::NoMatch,
    }
}

/// Resolve a recursive (`%`) reference: the most local match of
/// `**/<payload>` under the same roots a direct reference would probe.
///
/// The search roots stay the diagnostics-visible candidates; the search
/// itself is `GlobReference`'s first-of-native-order, so the result is the
/// shallowest match under the first root that has one.
#[allow(clippy::too_many_arguments)]
fn resolve_recursive_core(
    parsed: &ParsedReference,
    interpolated: &str,
    anchoring: Option<EffectiveAnchoring>,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
    repository_root: Option<PathBuf>,
    effective_kind: FileReferenceKind,
    admit: &mut dyn FnMut(&Path) -> bool,
) -> CoreResolution {
    let boundary = candidate_boundary(parsed, anchoring, ctx, repository_root.as_deref()).map(SelectionBoundary::from);
    let failed = |repository_root, search_roots, error: FileReferenceError| CoreResolution {
        candidates: Vec::new(),
        search_roots,
        repository_root,
        effective_kind: Some(effective_kind),
        boundary: boundary.clone(),
        outcome: CoreOutcome::Failed(classify_error(&error), error),
    };
    let roots = match build_search_roots(
        parsed,
        interpolated,
        anchoring,
        magic_paths,
        vault_roots,
        ctx,
        repository_root.as_deref(),
    ) {
        Ok(roots) => roots,
        Err(e) => return failed(repository_root, Vec::new(), e),
    };

    // The walk lists every root before choosing, so every root is admitted
    // before it or a containment check starts.
    if !roots.iter().all(|root| admit(&normalize_absolute(root.path(), &ctx.cwd))) {
        return CoreResolution {
            candidates: Vec::new(),
            search_roots: Vec::new(),
            repository_root,
            effective_kind: Some(effective_kind),
            boundary: boundary.clone(),
            outcome: CoreOutcome::NoMatch,
        };
    }

    let absolute = anchoring == Some(EffectiveAnchoring::Absolute);
    let prefix = crate::file_reference::glob::recursive_prefix(interpolated, absolute);
    let mut search_roots: Vec<PathBuf> =
        roots.iter().map(|root| normalize_absolute(&root.path().join(prefix), &ctx.cwd)).collect();

    // The authored candidate under each root must not land outside its
    // boundary, as for a direct reference, even when nothing is found there.
    if let Some(rule) = &boundary {
        let rule = rule.as_boundary();
        for root in &roots {
            let authored_candidate = normalize_components(&root.path().join(interpolated));
            if let Err(error) = validate_containment(rule, &parsed.authored, &authored_candidate)
            {
                search_roots.retain(|root| validate_containment(rule, &parsed.authored, root).is_ok());
                return failed(repository_root, search_roots, error);
            }
        }
    }

    debug!(root_count = roots.len(), "starting recursive search");
    let found = match crate::file_reference::glob::take_first_recursive(
        parsed,
        interpolated,
        absolute,
        magic_paths,
        vault_roots,
        ctx,
    ) {
        Ok(found) => found,
        Err(e) => return failed(repository_root, search_roots, e.into_reference_error()),
    };
    let found = found.map(|path| normalize_absolute(&path, &ctx.cwd));
    if let Some(matched) = &found
        && let Some(rule) = &boundary
        && let Err(error) = validate_containment(rule.as_boundary(), &parsed.authored, matched)
    {
        return failed(repository_root, search_roots, error);
    }
    debug!(?found, "recursive search complete");

    // The search roots are the diagnostics-visible "candidates" for a recursive
    // reference; they carry provenance but are not direct file probes.
    let probed: Vec<ProbedCandidate> = roots
        .into_iter()
        .map(|candidate| make_probed(candidate, ProbeDisposition::SearchRoot))
        .collect();

    CoreResolution {
        candidates: probed,
        search_roots,
        repository_root,
        effective_kind: Some(effective_kind),
        boundary: boundary.clone(),
        outcome: match found {
            Some(path) => CoreOutcome::Matched(path),
            None => CoreOutcome::NoMatch,
        },
    }
}

/// The containment rule every candidate of this resolution is held to:
/// repository containment for `&`/`^`, the file-tree boundary for an
/// effective relative reference, and none otherwise.
fn candidate_boundary<'a>(
    parsed: &ParsedReference,
    anchoring: Option<EffectiveAnchoring>,
    ctx: &'a ResolutionContext,
    repository_root: Option<&'a Path>,
) -> Option<Boundary<'a>> {
    match (repository_sigil(&parsed.kind), repository_root) {
        (Some(sigil), Some(root)) => Some(Boundary::Repository { sigil, root }),
        _ => relative_boundary(anchoring, ctx),
    }
}

/// The repository root a reference anchors on, or the context's supplied
/// root when the reference does not anchor on one (so no discovery runs).
fn anchored_repository_root(
    parsed: &ParsedReference,
    anchoring: Option<EffectiveAnchoring>,
    ctx: &ResolutionContext,
) -> Result<Option<PathBuf>, FileReferenceError> {
    if anchoring == Some(EffectiveAnchoring::ImplicitRelative)
        && ctx.implicit_bases == ImplicitBases::Launch
        && let Some(scope) = &ctx.launch_scope
    {
        return Ok(scope.repository_root().map(Path::to_path_buf));
    }
    if !resolution_uses_repository_root(parsed, anchoring) {
        return Ok(ctx.repository_root.clone());
    }
    if let (ReferenceKind::Magic(_), Some(scope)) = (&parsed.kind, &ctx.launch_scope) {
        // `@` anchors on the immutable launch scope (ruling 2): the
        // snapshot's repository root — or its absence — is authoritative,
        // never the source-derived anchors or a fresh discovery.
        return Ok(scope.repository_root().map(Path::to_path_buf));
    }
    resolve_repository_root(ctx)
}

/// Resolve the repository root for a resolution context.
///
/// A caller-supplied `repository_root` always wins. When none was supplied, the
/// ambient compatibility methods (`allow_ambient_discovery`) discover it live
/// from `cwd` via `gix`; the explicit document-backed context does not, so its
/// absent root stays `None` (D2/D10) rather than being re-probed after the
/// context was captured. This is the single seam that makes the root
/// caller-suppliable without `biscuit-file` depending on `sniff`.
fn resolve_repository_root(
    ctx: &ResolutionContext,
) -> Result<Option<PathBuf>, FileReferenceError> {
    match &ctx.repository_root {
        Some(root) => Ok(Some(root.clone())),
        None if ctx.allow_ambient_discovery => find_git_root(&ctx.cwd),
        None => Ok(None),
    }
}

/// A search root paired with the provenance of where it came from.
///
/// Provenance is data, never inferred from a string prefix downstream. The
/// repository root is passed in pre-resolved so discovery happens at most once
/// per resolution (D10).
#[derive(Debug)]
struct RootEntry {
    path: PathBuf,
    provenance: RootProvenance,
}

/// The inputs the unified `@` root chain is built from.
///
/// One instance of this type is the single authority for `@` ordering:
/// direct candidates, recursive `%@` traversal, completion, and the
/// diagnostics root list all consume the chain it produces, so they cannot
/// teach different precedence. The anchors come from the launch `@` scope
/// for request contexts (ruling 2) or from the live ambient anchors for the
/// compatibility methods.
struct MagicChainInputs<'a> {
    /// The launch repository root, when the request directory had one.
    repository_root: Option<&'a Path>,
    /// The captured request directory; also the local root when no repository
    /// exists, and the base relative configured roots resolve against.
    request_dir: &'a Path,
    package_root: Option<&'a Path>,
    package_area: Option<&'a Path>,
    home: Option<&'a Path>,
    magic_paths: &'a MagicPathList,
}

impl MagicChainInputs<'_> {
    /// The root of the local tree: the launch repository root when one
    /// exists, otherwise the captured request directory.
    fn local_root(&self) -> &Path {
        self.repository_root.unwrap_or(self.request_dir)
    }
}

/// Build the ordered, deduplicated `@` root chain (R2 tier order).
///
/// Order: local configured prepends; package root; package-area root; local
/// root; local configured appends; user configured prepends; home; user
/// configured appends. A configured root explicitly marked
/// [`super::MagicPathTier::User`] is user tier regardless of where it lies;
/// otherwise tier is inferred from normalized lexical containment in the
/// local root. Every root is normalized ([`normalize_components`]); relative
/// configured roots are joined onto the captured request directory first, so
/// the tier test and the joined candidate share one absolute spelling.
/// Duplicates collapse after ordering, keeping the first root and its
/// provenance — so a configured root equal to an intrinsic one keeps its
/// `Magic` provenance.
fn build_magic_chain(inputs: &MagicChainInputs) -> Vec<RootEntry> {
    let local_root = normalize_components(inputs.local_root());

    let resolve_configured = |path: &Path| -> PathBuf {
        if path.is_absolute() {
            normalize_components(path)
        } else {
            normalize_components(&inputs.request_dir.join(path))
        }
    };
    let is_local = |resolved: &Path, tier: super::MagicPathTier| match tier {
        super::MagicPathTier::User => false,
        super::MagicPathTier::Inferred => resolved.starts_with(&local_root),
    };

    let split_by_tier = |entries: &[(PathBuf, super::MagicPathTier)]| {
        let mut local = Vec::new();
        let mut user = Vec::new();
        for (path, tier) in entries {
            let resolved = resolve_configured(path);
            let entry = RootEntry {
                path: resolved.clone(),
                provenance: RootProvenance::Magic,
            };
            if is_local(&resolved, *tier) {
                local.push(entry);
            } else {
                user.push(entry);
            }
        }
        (local, user)
    };
    let (local_prepends, user_prepends) = split_by_tier(&inputs.magic_paths.prepend);
    let (local_appends, user_appends) = split_by_tier(&inputs.magic_paths.append);

    let mut roots = Vec::with_capacity(
        local_prepends.len()
            + local_appends.len()
            + user_prepends.len()
            + user_appends.len()
            + 4,
    );
    roots.extend(local_prepends);
    if let Some(package_root) = inputs.package_root {
        roots.push(RootEntry {
            path: normalize_components(package_root),
            provenance: RootProvenance::PackageRoot,
        });
    }
    if let Some(package_area) = inputs.package_area {
        roots.push(RootEntry {
            path: normalize_components(package_area),
            provenance: RootProvenance::PackageArea,
        });
    }
    roots.push(RootEntry {
        path: local_root,
        provenance: if inputs.repository_root.is_some() {
            RootProvenance::Repository
        } else {
            RootProvenance::LocalRoot
        },
    });
    roots.extend(local_appends);
    roots.extend(user_prepends);
    if let Some(home) = inputs.home {
        roots.push(RootEntry {
            path: normalize_components(home),
            provenance: RootProvenance::Home,
        });
    }
    roots.extend(user_appends);

    first_seen_by_identity(roots, |root| PathIdentity::new(&root.path))
}

/// The ordered `@` search roots for an explicit [`FileResolutionContext`]:
/// the launch `@` scope's anchors plus the context's configured roots and
/// home, run through the shared chain builder. This is the R4 diagnostics
/// view; resolution and completion consume the same chain internally.
pub(crate) fn magic_root_chain_for_context(
    ctx: &FileResolutionContext,
) -> Vec<super::MagicSearchRoot> {
    let scope = ctx.launch_scope();
    let inputs = MagicChainInputs {
        repository_root: scope.repository_root(),
        request_dir: scope.request_dir(),
        package_root: scope.package_root(),
        package_area: scope.package_area(),
        home: ctx.home_dir(),
        magic_paths: ctx.magic_paths(),
    };
    build_magic_chain(&inputs)
        .into_iter()
        .map(|root| super::make_magic_search_root(root.path, root.provenance))
        .collect()
}

/// The `@` chain inputs for an internal [`ResolutionContext`]: the launch
/// `@` scope when one was captured, otherwise the live ambient anchors (whose
/// request directory is the CWD and whose local root falls back to it).
fn magic_chain_inputs<'a>(
    magic_paths: &'a MagicPathList,
    ctx: &'a ResolutionContext,
    repository_root: Option<&'a Path>,
) -> MagicChainInputs<'a> {
    match &ctx.launch_scope {
        Some(scope) => MagicChainInputs {
            repository_root: scope.repository_root(),
            request_dir: scope.request_dir(),
            package_root: scope.package_root(),
            package_area: scope.package_area(),
            home: ctx.home_dir.as_deref(),
            magic_paths,
        },
        None => MagicChainInputs {
            repository_root,
            request_dir: &ctx.cwd,
            package_root: ctx.package_root.as_deref(),
            package_area: ctx.package_area.as_deref(),
            home: ctx.home_dir.as_deref(),
            magic_paths,
        },
    }
}

/// Collect the ordered search roots for a reference kind, each tagged with its
/// provenance. `repository_root` is the pre-resolved root (supplied or
/// discovered once); kinds that do not anchor on it ignore it.
fn collect_roots(
    kind: &ReferenceKind,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
    repository_root: Option<&Path>,
) -> Result<Vec<RootEntry>, FileReferenceError> {
    let source = |path: PathBuf| RootEntry {
        path,
        provenance: RootProvenance::Source,
    };
    match kind {
        ReferenceKind::Relative(_) => Ok(vec![source(ctx.cwd.clone())]),
        ReferenceKind::ImplicitRelative(_) => {
            Ok(implicit_relative_roots(ctx, repository_root))
        }
        ReferenceKind::Absolute(_) => Ok(vec![RootEntry {
            path: PathBuf::from("/"),
            provenance: RootProvenance::Absolute,
        }]),
        ReferenceKind::Magic(_) => Ok(build_magic_chain(&magic_chain_inputs(
            magic_paths,
            ctx,
            repository_root,
        ))),
        ReferenceKind::RepositoryRoot(_) => match repository_root {
            Some(root) => Ok(vec![RootEntry {
                path: root.to_path_buf(),
                provenance: RootProvenance::Repository,
            }]),
            None => Err(FileReferenceError::OutsideRepository {
                sigil: '&',
                reference_cwd: ctx.cwd.clone(),
            }),
        },
        ReferenceKind::RepositoryScoped(_) => {
            let Some(repository_root) = repository_root else {
                return Err(FileReferenceError::OutsideRepository {
                    sigil: '^',
                    reference_cwd: ctx.cwd.clone(),
                });
            };
            let mut roots = Vec::new();
            if let Some(package_root) = &ctx.package_root {
                roots.push(RootEntry {
                    path: package_root.clone(),
                    provenance: RootProvenance::PackageRoot,
                });
            }
            if let Some(package_area) = &ctx.package_area {
                roots.push(RootEntry {
                    path: package_area.clone(),
                    provenance: RootProvenance::PackageArea,
                });
            }
            roots.push(RootEntry {
                path: repository_root.to_path_buf(),
                provenance: RootProvenance::Repository,
            });
            Ok(roots)
        }
        ReferenceKind::Home(_) => match &ctx.home_dir {
            Some(home) => Ok(vec![RootEntry {
                path: home.clone(),
                provenance: RootProvenance::Home,
            }]),
            None => Err(FileReferenceError::MissingHomeContext),
        },
        ReferenceKind::Vault(_) => {
            let mut roots: Vec<RootEntry> = vault_roots
                .iter()
                .cloned()
                .map(|path| RootEntry {
                    path,
                    provenance: RootProvenance::Vault,
                })
                .collect();
            if let Some(vault_env) = ctx.env.get("VAULT") {
                roots.extend(std::env::split_paths(vault_env).map(|path| RootEntry {
                    path,
                    provenance: RootProvenance::Vault,
                }));
            }
            if roots.is_empty() {
                return Err(FileReferenceError::VaultNotConfigured);
            }
            Ok(roots)
        }
        #[cfg(feature = "url")]
        ReferenceKind::Url(_) => Ok(vec![]),
    }
}

/// The ordered implicit-relative roots under the selected lookup policy.
///
/// In authoring mode, when `cwd` equals the repository root they collapse to a single
/// source-provenance candidate; when no repository root is available
/// `cwd` is the only candidate. It is the single authority for implicit
/// ordering -- both direct and recursive resolution route through it.
fn implicit_relative_roots(ctx: &ResolutionContext, repository_root: Option<&Path>) -> Vec<RootEntry> {
    if ctx.implicit_bases == ImplicitBases::Launch && let Some(scope) = &ctx.launch_scope {
        return scope.bases_with_provenance().into_iter()
            .map(|(path, provenance)| RootEntry { path, provenance })
            .collect();
    }
    let cwd = &ctx.cwd;
    match repository_root {
        Some(git_root) => {
            let mut roots = vec![RootEntry {
                path: cwd.to_path_buf(),
                provenance: RootProvenance::Source,
            }];
            if git_root != cwd {
                roots.push(RootEntry {
                    path: git_root.to_path_buf(),
                    provenance: RootProvenance::Repository,
                });
            }
            roots
        }
        None => vec![RootEntry {
            path: cwd.to_path_buf(),
            provenance: RootProvenance::Source,
        }],
    }
}

/// Build the ordered, deduplicated candidate paths for non-recursive
/// resolution, each carrying the provenance of its root.
#[allow(clippy::too_many_arguments)]
fn build_candidates(
    parsed: &ParsedReference,
    interpolated: &str,
    anchoring: Option<EffectiveAnchoring>,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
    repository_root: Option<&Path>,
) -> Result<Vec<ResolutionCandidate>, FileReferenceError> {
    // The local anchoring family uses the effective anchoring computed from the
    // interpolated payload (OQ1 option 2) rather than the authored kind.
    if let Some(anchoring) = anchoring {
        let candidates = build_anchoring_candidates(anchoring, interpolated, ctx, repository_root);
        // Every relative candidate is checked before any is probed, so an
        // escaping fallback candidate is an error rather than a reason to
        // silently stop at (or skip to) another root.
        if let Some(boundary) = relative_boundary(Some(anchoring), ctx) {
            for candidate in &candidates {
                validate_lexical(boundary, &parsed.authored, candidate.path())?;
            }
        }
        return Ok(candidates);
    }

    #[cfg(feature = "url")]
    if matches!(parsed.kind, ReferenceKind::Url(_)) {
        return Ok(vec![]);
    }

    let roots = collect_roots(&parsed.kind, magic_paths, vault_roots, ctx, repository_root)?;
    let candidates: Vec<_> = roots
        .into_iter()
        .map(|root| {
            let joined = simplify_root(&root.path).join(interpolated);
            let path = if repository_sigil(&parsed.kind).is_some() {
                normalize_components(&joined)
            } else {
                joined
            };
            make_candidate(path, root.provenance)
        })
        .collect();
    let candidates = dedupe_candidates(candidates);
    if let (Some(sigil), Some(repository_root)) =
        (repository_sigil(&parsed.kind), repository_root)
    {
        for candidate in &candidates {
            validate_lexical(
                Boundary::Repository {
                    sigil,
                    root: repository_root,
                },
                &parsed.authored,
                candidate.path(),
            )?;
        }
    }
    Ok(candidates)
}

/// Build candidates for a local reference from its effective anchoring.
///
/// `Absolute` yields the payload verbatim; `ExplicitRelative` yields exactly one
/// `cwd`-relative candidate. `ImplicitRelative` uses the configured lookup policy.
fn build_anchoring_candidates(
    anchoring: EffectiveAnchoring,
    interpolated: &str,
    ctx: &ResolutionContext,
    repository_root: Option<&Path>,
) -> Vec<ResolutionCandidate> {
    match anchoring {
        EffectiveAnchoring::Absolute => {
            vec![make_candidate(PathBuf::from(interpolated), RootProvenance::Absolute)]
        }
        EffectiveAnchoring::ExplicitRelative => {
            vec![make_candidate(
                simplify_root(&ctx.cwd).join(interpolated),
                RootProvenance::Source,
            )]
        }
        EffectiveAnchoring::ImplicitRelative => {
            let candidates = implicit_relative_roots(ctx, repository_root)
                .into_iter()
                .map(|root| {
                    make_candidate(simplify_root(&root.path).join(interpolated), root.provenance)
                })
                .collect();
            dedupe_candidates(candidates)
        }
    }
}

/// Build the ordered, deduplicated search roots for recursive resolution.
fn build_search_roots(
    parsed: &ParsedReference,
    interpolated: &str,
    anchoring: Option<EffectiveAnchoring>,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
    repository_root: Option<&Path>,
) -> Result<Vec<ResolutionCandidate>, FileReferenceError> {
    let roots = match anchoring {
        Some(anchoring) => {
            collect_anchoring_roots(anchoring, interpolated, ctx, repository_root)
        }
        None => collect_roots(&parsed.kind, magic_paths, vault_roots, ctx, repository_root)?,
    };
    let candidates = roots
        .into_iter()
        .map(|root| {
            make_candidate(simplify_root(&root.path).to_path_buf(), root.provenance)
        })
        .collect();
    let candidates = dedupe_candidates(candidates);
    if let Some(boundary) = relative_boundary(anchoring, ctx) {
        for candidate in &candidates {
            let authored_candidate = normalize_components(&candidate.path().join(interpolated));
            validate_lexical(boundary, &parsed.authored, &authored_candidate)?;
        }
    }
    if let (Some(sigil), Some(repository_root)) =
        (repository_sigil(&parsed.kind), repository_root)
    {
        let authored_candidate = normalize_components(&repository_root.join(interpolated));
        validate_lexical(
            Boundary::Repository {
                sigil,
                root: repository_root,
            },
            &parsed.authored,
            &authored_candidate,
        )?;
    }
    Ok(candidates)
}

/// Collect the search roots of a local reference's effective anchoring, for
/// recursive (`%`) resolution and [`reference_roots`].
fn collect_anchoring_roots(
    anchoring: EffectiveAnchoring,
    interpolated: &str,
    ctx: &ResolutionContext,
    repository_root: Option<&Path>,
) -> Vec<RootEntry> {
    match anchoring {
        EffectiveAnchoring::Absolute => vec![RootEntry {
            path: Path::new(interpolated)
                .ancestors()
                .last()
                .unwrap_or_else(|| Path::new(interpolated))
                .to_path_buf(),
            provenance: RootProvenance::Absolute,
        }],
        EffectiveAnchoring::ExplicitRelative => vec![RootEntry {
            path: ctx.cwd.clone(),
            provenance: RootProvenance::Source,
        }],
        EffectiveAnchoring::ImplicitRelative => {
            implicit_relative_roots(ctx, repository_root)
        }
    }
}

/// The roots a reference's payload is searched under, with the containment
/// rule a search under them keeps.
///
/// Shared by recursive (`%`) resolution and `GlobReference`, so both read the
/// one sigil-to-roots mapping that single-file resolution uses.
pub(crate) struct ReferenceRoots {
    /// Absolute, normalized roots in precedence order, without duplicates.
    pub roots: Vec<PathBuf>,
    /// Whether the payload resolved as an absolute path; its one root is then
    /// the filesystem root.
    pub absolute: bool,
    /// The tree root a relative payload must stay inside, when one applies.
    pub tree_boundary: Option<PathBuf>,
    /// The sigil and repository root a `&` or `^` payload must stay inside.
    pub repository: Option<(char, PathBuf)>,
}

/// Compute the [`ReferenceRoots`] of a parsed reference whose payload
/// interpolated to `interpolated`.
pub(crate) fn reference_roots(
    parsed: &ParsedReference,
    interpolated: &str,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
) -> Result<ReferenceRoots, FileReferenceError> {
    let anchoring = compute_effective_anchoring(parsed, interpolated)?;
    let repository_root = anchored_repository_root(parsed, anchoring, ctx)?;
    let entries = match anchoring {
        Some(anchoring) => {
            collect_anchoring_roots(anchoring, interpolated, ctx, repository_root.as_deref())
        }
        None => collect_roots(
            &parsed.kind,
            magic_paths,
            vault_roots,
            ctx,
            repository_root.as_deref(),
        )?,
    };
    let mut seen = std::collections::HashSet::new();
    let roots = entries
        .into_iter()
        .map(|entry| normalize_absolute(simplify_root(&entry.path), &ctx.cwd))
        .filter(|root| seen.insert(root.clone()))
        .collect();
    let tree_boundary = match relative_boundary(anchoring, ctx) {
        Some(Boundary::Tree { base_dir }) => Some(base_dir.to_path_buf()),
        _ => None,
    };
    Ok(ReferenceRoots {
        roots,
        absolute: anchoring == Some(EffectiveAnchoring::Absolute),
        tree_boundary,
        repository: repository_sigil(&parsed.kind).zip(repository_root),
    })
}

/// Remove lexically duplicate candidates while preserving first-seen order.
///
/// The dedupe key is [`PathIdentity`], so `<root>/x` reached via two roots that
/// name the same directory -- including one spelled verbatim and one legacy,
/// even when the verbatim path is too long to reduce -- collapses to one entry;
/// the earlier candidate keeps its provenance and its spelling.
fn dedupe_candidates(candidates: Vec<ResolutionCandidate>) -> Vec<ResolutionCandidate> {
    first_seen_by_identity(candidates, |candidate| PathIdentity::new(candidate.path()))
}

/// Build the ordered candidate plan without probing the filesystem.
///
/// Shares the exact builder that [`resolve_core`] probes, so a plan a consumer
/// inspects cannot drift from what execution attempts.
pub(crate) fn candidate_plan(
    parsed: &ParsedReference,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
) -> Result<Vec<ResolutionCandidate>, FileReferenceError> {
    candidate_plan_with_boundary(parsed, magic_paths, vault_roots, ctx).map(|(candidates, _)| candidates)
}

/// [`candidate_plan`] with the containment rule its candidates are held to,
/// decided from the same interpolation and anchoring.
pub(crate) fn candidate_plan_with_boundary(
    parsed: &ParsedReference,
    magic_paths: &MagicPathList,
    vault_roots: &[PathBuf],
    ctx: &ResolutionContext,
) -> Result<(Vec<ResolutionCandidate>, Option<SelectionBoundary>), FileReferenceError> {
    #[cfg(feature = "url")]
    if matches!(parsed.kind, ReferenceKind::Url(_)) {
        return Ok((Vec::new(), None));
    }

    let interpolated = interpolate(parsed.kind.template(), ctx)?;
    let anchoring = compute_effective_anchoring(parsed, &interpolated)?;
    let repository_root = anchored_repository_root(parsed, anchoring, ctx)?;
    let boundary = candidate_boundary(parsed, anchoring, ctx, repository_root.as_deref()).map(SelectionBoundary::from);

    let candidates = if parsed.recursive {
        build_search_roots(
            parsed,
            &interpolated,
            anchoring,
            magic_paths,
            vault_roots,
            ctx,
            repository_root.as_deref(),
        )
    } else {
        build_candidates(
            parsed,
            &interpolated,
            anchoring,
            magic_paths,
            vault_roots,
            ctx,
            repository_root.as_deref(),
        )
    }?;
    Ok((candidates, boundary))
}

/// Probe `path` for a regular file, distinguishing absence and a wrong entry
/// kind from an I/O failure, as resolution probes a candidate.
pub(crate) fn probe_selected_file(path: &Path) -> Result<ProbeDisposition, FileReferenceError> {
    match probe_candidate(path, EntryKind::File) {
        ProbeStep::Matched => Ok(ProbeDisposition::Matched),
        ProbeStep::Missing => Ok(ProbeDisposition::Missing),
        ProbeStep::WrongKind => Ok(ProbeDisposition::NonFile),
        ProbeStep::Io(source) => Err(FileReferenceError::Io { path: path.to_path_buf(), source }),
    }
}

/// The payload text [`resolve_core`] interpolates for `kind`: a URL's lenient
/// form (an unset variable kept verbatim) or a local path's strict one.
pub(crate) fn interpolated_payload(
    kind: &ReferenceKind,
    ctx: &ResolutionContext,
) -> Result<String, FileReferenceError> {
    #[cfg(feature = "url")]
    if matches!(kind, ReferenceKind::Url(_)) {
        return interpolated_url_string(kind, ctx);
    }
    interpolate(kind.template(), ctx)
}

/// Interpolate template segments using the resolution context's env vars.
fn interpolate(
    template: &PathTemplate,
    ctx: &ResolutionContext,
) -> Result<String, FileReferenceError> {
    Ok(interpolate_pieces(template, ctx)?
        .into_iter()
        .map(|piece| piece.text)
        .collect())
}

/// One interpolated run of a template: authored text, or the value of one
/// `{{VAR}}`.
pub(crate) struct InterpolatedPiece {
    pub text: String,
    pub from_env: bool,
}

/// Interpolate a template, keeping each authored run apart from each
/// environment value so a glob can read only the authored text as glob
/// syntax.
pub(crate) fn interpolate_pieces(
    template: &PathTemplate,
    ctx: &ResolutionContext,
) -> Result<Vec<InterpolatedPiece>, FileReferenceError> {
    template
        .segments
        .iter()
        .map(|segment| match segment {
            TemplateSegment::Literal(s) => Ok(InterpolatedPiece {
                text: s.clone(),
                from_env: false,
            }),
            TemplateSegment::EnvVar(name) => ctx
                .env
                .get(name)
                .map(|value| InterpolatedPiece {
                    text: value.clone(),
                    from_env: true,
                })
                .ok_or_else(|| FileReferenceError::MissingEnvironmentVariable {
                    name: name.clone(),
                }),
        })
        .collect()
}

/// Normalize a path to absolute without following symlinks.
pub(crate) fn normalize_absolute(path: &Path, cwd: &Path) -> PathBuf {
    if path.is_absolute() {
        normalize_components(path)
    } else {
        normalize_components(&cwd.join(path))
    }
}

/// The containment rule a candidate is checked against.
///
/// One lexical-then-canonical check serves both: the repository-only `&`/`^`
/// sigils and the file-tree boundary for effective relative references. Only
/// the escape error differs.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Boundary<'a> {
    Repository { sigil: char, root: &'a Path },
    Tree { base_dir: &'a Path },
}

impl Boundary<'_> {
    fn root(&self) -> &Path {
        match self {
            Self::Repository { root, .. } => root,
            Self::Tree { base_dir } => base_dir,
        }
    }

    fn escape(&self, reference: &str, candidate: &Path) -> FileReferenceError {
        let root = normalize_components(self.root());
        let candidate = normalize_components(candidate);
        match self {
            Self::Repository { sigil, .. } => FileReferenceError::RepositoryEscape {
                sigil: *sigil,
                reference: reference.to_string(),
                repository_root: root,
                escaped_candidate: candidate,
            },
            Self::Tree { .. } => FileReferenceError::RelativeTreeEscape {
                base_dir: root,
                candidate,
                reference: reference.to_string(),
            },
        }
    }
}

/// An owned [`Boundary`], kept with a selected target so its containment can
/// be checked again when the target is used, long after the context that
/// decided it is gone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum SelectionBoundary {
    Repository { sigil: char, root: PathBuf },
    Tree { base_dir: PathBuf },
}

impl SelectionBoundary {
    pub(crate) fn as_boundary(&self) -> Boundary<'_> {
        match self {
            Self::Repository { sigil, root } => Boundary::Repository { sigil: *sigil, root },
            Self::Tree { base_dir } => Boundary::Tree { base_dir },
        }
    }
}

impl From<Boundary<'_>> for SelectionBoundary {
    fn from(boundary: Boundary<'_>) -> Self {
        match boundary {
            Boundary::Repository { sigil, root } => Self::Repository { sigil, root: root.to_path_buf() },
            Boundary::Tree { base_dir } => Self::Tree { base_dir: base_dir.to_path_buf() },
        }
    }
}

/// The boundary an effective anchoring is held to, if any. Only the relative
/// kinds are; an absolute payload (including an absolute `{{VAR}}`
/// expansion) never is.
fn relative_boundary<'a>(
    anchoring: Option<EffectiveAnchoring>,
    ctx: &'a ResolutionContext,
) -> Option<Boundary<'a>> {
    match anchoring {
        Some(EffectiveAnchoring::ImplicitRelative) if ctx.implicit_bases == ImplicitBases::Launch => ctx
            .launch_boundary
            .as_deref()
            .map(|base_dir| Boundary::Tree { base_dir }),
        Some(EffectiveAnchoring::ExplicitRelative | EffectiveAnchoring::ImplicitRelative) => ctx
            .relative_boundary
            .as_deref()
            .map(|base_dir| Boundary::Tree { base_dir }),
        _ => None,
    }
}

fn validate_lexical(
    boundary: Boundary,
    reference: &str,
    candidate: &Path,
) -> Result<(), FileReferenceError> {
    if normalize_components(candidate).starts_with(normalize_components(boundary.root())) {
        Ok(())
    } else {
        Err(boundary.escape(reference, candidate))
    }
}

/// Enforce lexical and real-landing containment: the candidate must stay
/// inside the root as written, and the canonical form of the candidate (or of
/// its deepest existing ancestor, for a target not yet created) must stay
/// inside the canonical root. A symlink, junction, or reparse point that
/// leads out is an escape. Like any check-then-open, this is subject to
/// filesystem changes before a later open; it is a reference rule, not a
/// sandbox.
pub(crate) fn validate_containment(
    boundary: Boundary,
    reference: &str,
    candidate: &Path,
) -> Result<(), FileReferenceError> {
    validate_lexical(boundary, reference, candidate)?;
    let root = boundary.root();
    let canonical_root = match crate::canonicalize_simplified(root) {
        Ok(canonical) => canonical,
        // A tree root that does not exist contains no file, so no candidate
        // inside it can land elsewhere; the lexical check already decided.
        Err(error)
            if error.kind() == std::io::ErrorKind::NotFound
                && matches!(boundary, Boundary::Tree { .. }) =>
        {
            return Ok(());
        }
        Err(source) => {
            return Err(FileReferenceError::Io {
                path: root.to_path_buf(),
                source,
            });
        }
    };
    let existing = deepest_existing_ancestor(candidate)?;
    let canonical_existing = crate::canonicalize_simplified(&existing).map_err(|source| {
        FileReferenceError::Io {
            path: existing.clone(),
            source,
        }
    })?;
    if canonical_existing.starts_with(&canonical_root) {
        Ok(())
    } else {
        Err(boundary.escape(reference, candidate))
    }
}

/// Enforce lexical and resolved-target containment for a repository sigil.
pub(crate) fn validate_repository_containment(
    sigil: char,
    reference: &str,
    candidate: &Path,
    repository_root: &Path,
) -> Result<(), FileReferenceError> {
    validate_containment(
        Boundary::Repository {
            sigil,
            root: repository_root,
        },
        reference,
        candidate,
    )
}

/// Enforce lexical and resolved-target containment of any candidate in
/// `boundary`.
///
/// Unlike [`validate_repository_containment`], the resolved check follows
/// symlinks from the deepest ancestor whose *target* exists, so a broken
/// symlink is judged by the directory holding it and reads as missing rather
/// than as an I/O failure.
pub(crate) fn validate_boundary_containment(
    reference: &str,
    candidate: &Path,
    boundary: &Path,
) -> Result<(), FileReferenceError> {
    let escape = || FileReferenceError::BoundaryEscape {
        reference: reference.to_string(),
        boundary: normalize_components(boundary),
        escaped_candidate: normalize_components(candidate),
    };
    if !normalize_components(candidate).starts_with(normalize_components(boundary)) {
        return Err(escape());
    }
    let canonical_boundary = crate::canonicalize_simplified(boundary).map_err(|source| {
        FileReferenceError::Io {
            path: boundary.to_path_buf(),
            source,
        }
    })?;
    let normalized = normalize_components(candidate);
    let mut current = Some(normalized.as_path());
    while let Some(path) = current {
        match crate::canonicalize_simplified(path) {
            Ok(canonical) if canonical.starts_with(&canonical_boundary) => return Ok(()),
            Ok(_) => return Err(escape()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                current = path.parent();
            }
            Err(source) => {
                return Err(FileReferenceError::Io {
                    path: path.to_path_buf(),
                    source,
                });
            }
        }
    }
    Err(escape())
}

fn deepest_existing_ancestor(path: &Path) -> Result<PathBuf, FileReferenceError> {
    let mut current = Some(path);
    while let Some(candidate) = current {
        match std::fs::symlink_metadata(candidate) {
            Ok(_) => return Ok(candidate.to_path_buf()),
            // A regular file part-way down the path (`ENOTDIR`), or a name
            // the OS cannot hold (Windows rejects `*`), means this path does
            // not exist either; the probe reports that failure.
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::NotFound
                        | std::io::ErrorKind::NotADirectory
                        | std::io::ErrorKind::InvalidFilename
                ) =>
            {
                current = candidate.parent();
            }
            Err(source) => {
                return Err(FileReferenceError::Io {
                    path: candidate.to_path_buf(),
                    source,
                });
            }
        }
    }
    Err(FileReferenceError::Io {
        path: path.to_path_buf(),
        source: std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "no existing ancestor for containment candidate",
        ),
    })
}

/// Compute a relative path from the directory `base` to `target`.
///
/// Both are first normalized by [`normalize_components`], so the resolver's
/// lexical semantics apply; the route itself comes from the shared
/// [`PathIdentity`]. `None` when either is relative or the two have different
/// roots (another drive or share).
pub(crate) fn diff_paths(target: &Path, base: &Path) -> Option<PathBuf> {
    let target = normalize_components(target);
    let base = normalize_components(base);
    if !target.is_absolute() || !base.is_absolute() {
        return None;
    }
    PathIdentity::new(&target)
        .relative_from(&PathIdentity::new(&base))
        .map(|route| route.to_path_buf())
}

/// Expand a partial completion token into its implied roots and segments,
/// discovering the repository root and home directory from live process state.
///
/// See [`FileReference::complete_partial`] for the public contract.
pub(crate) fn complete_partial(
    token: &str,
    cwd: &Path,
) -> Result<Option<PartialCompletion>, FileReferenceError> {
    let Some((form, path_part)) = classify_token(token)? else {
        return Ok(None);
    };

    let cwd_abs = if cwd.is_absolute() {
        cwd.to_path_buf()
    } else {
        let ambient = std::env::current_dir().map_err(FileReferenceError::CurrentDirectory)?;
        ambient.join(cwd)
    };

    // Capture home once (via the cross-platform provider) rather than reading
    // it deep inside the root builder.
    let home = home_dir();
    let repository_root = find_git_root(&cwd_abs)?;
    // The ambient completer has no request-configured magic roots; they only
    // reach completion through the context-aware entry point.
    let magic_paths = MagicPathList::default();
    let magic_roots: Vec<PathBuf> = build_magic_chain(&MagicChainInputs {
        repository_root: repository_root.as_deref(),
        request_dir: &cwd_abs,
        package_root: None,
        package_area: None,
        home: home.as_deref(),
        magic_paths: &magic_paths,
    })
    .into_iter()
    .map(|root| root.path)
    .collect();
    let anchors = CompletionAnchors {
        cwd: &cwd_abs,
        repository_root: repository_root.as_deref(),
        package_root: None,
        package_area: None,
        magic_root_paths: &magic_roots,
        relative_boundary: None,
        launch_bases: None,
    };

    Ok(Some(expand_completion(form, path_part, token, &anchors)?))
}

/// Expand a partial completion token against an explicit resolution context,
/// reading no ambient process state.
///
/// See [`FileReference::complete_partial_in_context`] for the public contract.
pub(crate) fn complete_partial_in_context(
    token: &str,
    ctx: &FileResolutionContext,
) -> Result<Option<PartialCompletion>, FileReferenceError> {
    let Some((form, path_part)) = classify_token(token)? else {
        return Ok(None);
    };
    ctx.validate()?;

    // `@` completion enumerates from the launch `@` scope's chain — the same
    // roots resolution probes — with the typed scope segment appended only
    // after root selection. Completion never re-derives the scope from the
    // authoring `cwd` (ruling 2).
    let magic_roots: Vec<PathBuf> = magic_root_chain_for_context(ctx)
        .iter()
        .map(|root| root.path().to_path_buf())
        .collect();
    let launch_bases = (ctx.implicit_bases() == ImplicitBases::Launch)
        .then(|| ctx.launch_scope().bases());
    let anchors = CompletionAnchors {
        cwd: ctx.cwd(),
        repository_root: ctx.repository_root(),
        package_root: ctx.package_root(),
        package_area: ctx.package_area(),
        magic_root_paths: &magic_roots,
        relative_boundary: if launch_bases.is_some() {
            ctx.launch_boundary()
        } else {
            (ctx.base_dir_is_boundary() && !ctx.external_relative_allowed()).then(|| ctx.base_dir())
        },
        launch_bases: launch_bases.as_deref(),
    };

    Ok(Some(expand_completion(form, path_part, token, &anchors)?))
}

/// The captured anchors a completion expansion enumerates from.
///
/// Independent of whether they were discovered live (ambient `complete_partial`)
/// or supplied by a request-scoped [`FileResolutionContext`]
/// (`complete_partial_in_context`), so both entry points share one root builder.
/// This is the D9 seam: a value completion emits enumerates from the same roots
/// execution's candidate builder probes, so the two cannot teach different
/// precedence. `magic_roots` is the prebuilt `@` chain (R3): completion appends
/// its scope segment only after those roots are selected.
struct CompletionAnchors<'a> {
    cwd: &'a Path,
    repository_root: Option<&'a Path>,
    package_root: Option<&'a Path>,
    package_area: Option<&'a Path>,
    magic_root_paths: &'a [PathBuf],
    launch_bases: Option<&'a [PathBuf]>,
    /// The tree root implicit-relative completion roots must stay inside;
    /// `None` under the same conditions as
    /// [`ResolutionContext::relative_boundary`].
    relative_boundary: Option<&'a Path>,
}

/// Split a token's path portion, build its roots from the shared anchors, and
/// assemble the [`PartialCompletion`].
fn expand_completion(
    form: CompletionEntryForm,
    path_part: &str,
    reference: &str,
    anchors: &CompletionAnchors,
) -> Result<PartialCompletion, FileReferenceError> {
    let (scope, active) = split_scope_and_active(path_part);
    let roots = completion_roots(form, scope, anchors);
    let rendered_prefix = match form {
        CompletionEntryForm::Magic => format!("@{scope}"),
        CompletionEntryForm::RepositoryRoot => format!("&{scope}"),
        CompletionEntryForm::RepositoryScoped => format!("^{scope}"),
        CompletionEntryForm::ImplicitRelative => scope.to_string(),
    };
    if matches!(
        form,
        CompletionEntryForm::RepositoryRoot | CompletionEntryForm::RepositoryScoped
    ) {
        let sigil = if form == CompletionEntryForm::RepositoryRoot {
            '&'
        } else {
            '^'
        };
        let Some(repository_root) = anchors.repository_root else {
            return Err(FileReferenceError::OutsideRepository {
                sigil,
                reference_cwd: anchors.cwd.to_path_buf(),
            });
        };
        for root in &roots {
            validate_repository_containment(sigil, reference, root, repository_root)?;
        }
    }
    if form == CompletionEntryForm::ImplicitRelative
        && let Some(base_dir) = anchors.relative_boundary
    {
        for root in &roots {
            validate_containment(Boundary::Tree { base_dir }, reference, root)?;
        }
    }
    Ok(make_partial_completion(
        form,
        roots,
        active.to_string(),
        rendered_prefix,
    ))
}

/// Build the ordered completion roots for an entry form, each with the scope
/// appended.
///
/// `Magic` reuses the prebuilt `@` chain from [`build_magic_chain`] — the
/// same roots execution probes — appending the typed scope segment only
/// after root selection (R3). `RepositoryRoot` uses only the repository root;
/// `RepositoryScoped` walks package root, package-area root, then repository
/// root. `ImplicitRelative` uses the configured lookup policy. Duplicate
/// roots collapse, keeping first-seen order.
fn completion_roots(
    form: CompletionEntryForm,
    scope: &str,
    anchors: &CompletionAnchors,
) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = Vec::new();
    match form {
        CompletionEntryForm::Magic => {
            for root in anchors.magic_root_paths {
                push_unique(&mut roots, append_scope(root, scope));
            }
        }
        CompletionEntryForm::ImplicitRelative if let Some(bases) = anchors.launch_bases => {
            for base in bases {
                push_unique(&mut roots, append_scope(base, scope));
            }
        }
        CompletionEntryForm::ImplicitRelative => {
            push_unique(&mut roots, append_scope(anchors.cwd, scope));
            if let Some(repo) = anchors.repository_root {
                push_unique(&mut roots, append_scope(repo, scope));
            }
        }
        CompletionEntryForm::RepositoryRoot => {
            if let Some(repo) = anchors.repository_root {
                push_unique(&mut roots, append_scope(repo, scope));
            }
        }
        CompletionEntryForm::RepositoryScoped => {
            if let Some(package_root) = anchors.package_root {
                push_unique(&mut roots, append_scope(package_root, scope));
            }
            if let Some(package_area) = anchors.package_area {
                push_unique(&mut roots, append_scope(package_area, scope));
            }
            if let Some(repo) = anchors.repository_root {
                push_unique(&mut roots, append_scope(repo, scope));
            }
        }
    }
    roots
}

/// Push a root only if an equal one is not already present, preserving order.
fn push_unique(roots: &mut Vec<PathBuf>, root: PathBuf) {
    if !roots.iter().any(|r| r == &root) {
        roots.push(root);
    }
}

/// Classify a raw token into an entry form plus the path portion following
/// the sigil (if any).
///
/// Returns `Ok(None)` for any form the supplement does not support.
///
/// ## Errors
///
/// Returns [`FileReferenceError::InvalidSyntax`] when a direct or recursive
/// magic token remains rooted after the documented `@` or `@/` sigil.
fn classify_token(
    token: &str,
) -> Result<Option<(CompletionEntryForm, &str)>, FileReferenceError> {
    // Recursive (`%`) wraps another form; completion support would need to
    // deal with it explicitly, so opt out.
    if token.starts_with('%') {
        if token.starts_with("%@") || token.starts_with("%&") || token.starts_with("%^") {
            parse::parse(token)?;
        }
        return Ok(None);
    }
    // Vault, absolute, explicit-relative, and interpolation forms
    // are all deliberately out of scope.
    if token.starts_with("vault:") {
        return Ok(None);
    }
    if token.starts_with('!') {
        parse::parse(token)?;
        return Ok(None);
    }
    if token.starts_with('/') {
        return Ok(None);
    }
    if token.starts_with("./") || token.starts_with("../") || token == "." || token == ".." {
        return Ok(None);
    }
    if token.starts_with("{{") {
        return Ok(None);
    }

    if let Some(rest) = token.strip_prefix('@') {
        parse::parse(token)?;
        Ok(Some((
            CompletionEntryForm::Magic,
            rest.strip_prefix('/').unwrap_or(rest),
        )))
    } else if let Some(rest) = token.strip_prefix('&') {
        parse::parse(token)?;
        Ok(Some((
            CompletionEntryForm::RepositoryRoot,
            rest.strip_prefix('/').unwrap_or(rest),
        )))
    } else if let Some(rest) = token.strip_prefix('^') {
        parse::parse(token)?;
        Ok(Some((
            CompletionEntryForm::RepositoryScoped,
            rest.strip_prefix('/').unwrap_or(rest),
        )))
    } else {
        Ok(Some((CompletionEntryForm::ImplicitRelative, token)))
    }
}

/// Split a path portion into a (scope, active_segment) pair at the last
/// `/`.
///
/// The scope includes the trailing `/` so callers can concatenate it onto
/// other strings without special-casing an empty path.
fn split_scope_and_active(path: &str) -> (&str, &str) {
    match path.rfind('/') {
        Some(idx) => (&path[..=idx], &path[idx + 1..]),
        None => ("", path),
    }
}

/// Append a scope string to a root directory.
///
/// Strips the trailing `/` before joining so the result is a normal
/// directory path rather than one with an empty final component. This is
/// completion's counterpart to the candidate builder, so it applies the same
/// [`simplify_root`] boundary: an emitted root must be spelled the way the
/// resolver will probe it.
fn append_scope(root: &Path, scope: &str) -> PathBuf {
    let root = simplify_root(root);
    let trimmed = scope.trim_end_matches('/');
    if trimmed.is_empty() {
        root.to_path_buf()
    } else {
        root.join(trimmed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An absolute host path built from POSIX-style `tail`.
    ///
    /// `diff_paths` requires both operands to be absolute, and Windows has no
    /// drive-less absolute path: `/a/b` is *rooted* there but `is_absolute()`
    /// is false, so a single literal cannot serve both platforms.
    fn abs(tail: &str) -> PathBuf {
        #[cfg(windows)]
        let root = Path::new(r"C:\");
        #[cfg(not(windows))]
        let root = Path::new("/");
        root.join(tail)
    }

    #[test]
    fn diff_paths_same_dir() {
        let result = diff_paths(&abs("a/b/file.txt"), &abs("a/b")).unwrap();
        assert_eq!(result, PathBuf::from("file.txt"));
    }

    #[test]
    fn diff_paths_sibling_dir() {
        let result = diff_paths(&abs("a/b/file.txt"), &abs("a/c")).unwrap();
        assert_eq!(result, PathBuf::from("../b/file.txt"));
    }

    #[test]
    fn diff_paths_parent() {
        let result = diff_paths(&abs("a/file.txt"), &abs("a/b/c")).unwrap();
        assert_eq!(result, PathBuf::from("../../file.txt"));
    }

    #[test]
    fn diff_paths_same_path() {
        let result = diff_paths(&abs("a/b"), &abs("a/b")).unwrap();
        assert_eq!(result, PathBuf::from("."));
    }

    #[test]
    fn normalize_dotdot() {
        let result = normalize_components(Path::new("/a/b/../c/./d"));
        assert_eq!(result, PathBuf::from("/a/c/d"));
    }

    #[test]
    fn normalize_clamps_parent_at_root() {
        assert_eq!(normalize_components(Path::new("/../a/../../b")), PathBuf::from("/b"));
        assert_eq!(normalize_components(Path::new("/..")), PathBuf::from("/"));
    }

    #[test]
    fn normalize_keeps_leading_parents_of_relative_path() {
        assert_eq!(normalize_components(Path::new("a/../../b")), PathBuf::from("../b"));
    }

    /// Verbatim spellings must collapse for the dedupe and containment keys,
    /// otherwise one directory reached through two producers (`canonicalize`
    /// vs `gix` discovery) reads as two distinct directories.
    #[cfg(windows)]
    #[test]
    fn normalize_components_reduces_verbatim_paths() {
        assert_eq!(
            normalize_components(Path::new(r"\\?\C:\a\c")),
            normalize_components(Path::new(r"C:\a\c")),
        );
    }

    /// Under `\\?\`, `..` is a directory name, so the path keeps it and its
    /// prefix; no legacy spelling names that directory.
    #[cfg(windows)]
    #[test]
    fn normalize_components_keeps_verbatim_dot_segments() {
        assert_eq!(
            normalize_components(Path::new(r"\\?\C:\a\b\..\c")),
            PathBuf::from(r"\\?\C:\a\b\..\c"),
        );
    }

    #[cfg(windows)]
    #[test]
    fn normalize_clamps_parent_at_drive_root() {
        assert_eq!(normalize_components(Path::new(r"C:\..\..\a")), PathBuf::from(r"C:\a"));
    }

    /// The resolved path and the caller's base routinely come from different
    /// producers on Windows -- resolution reports a legacy path while a caller
    /// hands `resolve_relative` a `canonicalize`d verbatim one. Without the
    /// verbatim reduction the two share no common prefix and the whole
    /// absolute path leaks out as the "relative" answer.
    #[cfg(windows)]
    #[test]
    fn diff_paths_bridges_verbatim_and_legacy_spellings() {
        let result = diff_paths(Path::new(r"C:\a\b\file.txt"), Path::new(r"\\?\C:\a\c")).unwrap();
        assert_eq!(result, PathBuf::from(r"..\b\file.txt"));
    }

    /// Another drive has no relative route; the caller reports
    /// [`FileReferenceError::RelativePath`] instead of receiving an absolute
    /// path dressed up as a relative one.
    #[cfg(windows)]
    #[test]
    fn diff_paths_across_drives_is_none() {
        assert_eq!(diff_paths(Path::new(r"D:\a\file.txt"), Path::new(r"C:\a")), None);
        assert_eq!(diff_paths(Path::new(r"\\server\share\f.txt"), Path::new(r"C:\a")), None);
    }

    #[test]
    fn diff_paths_requires_absolute_operands() {
        assert_eq!(diff_paths(Path::new("a/file.txt"), &abs("a")), None);
        assert_eq!(diff_paths(&abs("a/file.txt"), Path::new("a")), None);
    }

    #[test]
    fn interpolate_literal_only() {
        let ctx = ResolutionContext {
            cwd: PathBuf::from("/tmp"),
            home_dir: Some(PathBuf::from("/home/test")),
            env: std::collections::HashMap::new(),
            repository_root: None,
            package_root: None,
            package_area: None,
            allow_ambient_discovery: true,
            launch_scope: None,
            implicit_bases: ImplicitBases::Authoring,
            launch_boundary: None,
            relative_boundary: None,
        };
        let template = PathTemplate {
            segments: vec![TemplateSegment::Literal("foo/bar.md".to_string())],
        };
        let result = interpolate(&template, &ctx).unwrap();
        assert_eq!(result, "foo/bar.md");
    }

    #[test]
    fn interpolate_with_env_var() {
        let mut env = std::collections::HashMap::new();
        env.insert("PROJECT".to_string(), "myproject".to_string());
        let ctx = ResolutionContext {
            cwd: PathBuf::from("/tmp"),
            home_dir: None,
            env,
            repository_root: None,
            package_root: None,
            package_area: None,
            allow_ambient_discovery: true,
            launch_scope: None,
            implicit_bases: ImplicitBases::Authoring,
            launch_boundary: None,
            relative_boundary: None,
        };
        let template = PathTemplate {
            segments: vec![
                TemplateSegment::EnvVar("PROJECT".to_string()),
                TemplateSegment::Literal("/README.md".to_string()),
            ],
        };
        let result = interpolate(&template, &ctx).unwrap();
        assert_eq!(result, "myproject/README.md");
    }

    #[test]
    fn interpolate_missing_env_var() {
        let ctx = ResolutionContext {
            cwd: PathBuf::from("/tmp"),
            home_dir: None,
            env: std::collections::HashMap::new(),
            repository_root: None,
            package_root: None,
            package_area: None,
            allow_ambient_discovery: true,
            launch_scope: None,
            implicit_bases: ImplicitBases::Authoring,
            launch_boundary: None,
            relative_boundary: None,
        };
        let template = PathTemplate {
            segments: vec![TemplateSegment::EnvVar("MISSING".to_string())],
        };
        let result = interpolate(&template, &ctx);
        assert!(result.is_err());
    }

    #[test]
    fn normalize_absolute_relative_path() {
        let result = normalize_absolute(Path::new("foo/bar.txt"), Path::new("/home/user"));
        assert_eq!(result, PathBuf::from("/home/user/foo/bar.txt"));
    }

    #[test]
    fn normalize_absolute_already_absolute() {
        let result = normalize_absolute(Path::new("/etc/config.toml"), Path::new("/home/user"));
        assert_eq!(result, PathBuf::from("/etc/config.toml"));
    }

    /// Extract just the paths from a collected root list for comparison.
    fn root_paths(roots: &[RootEntry]) -> Vec<PathBuf> {
        roots.iter().map(|r| r.path.clone()).collect()
    }

    #[test]
    fn implicit_relative_without_repo_is_base_only() {
        use crate::file_reference::{MagicPathList, ParsedReference, ReferenceKind};

        // With no repository root supplied, the only candidate root is the base
        // directory (the "no git root discoverable" branch).
        let parsed = ParsedReference {
            authored: "nope.md".to_string(),
            payload_offset: 0,
            recursive: false,
            kind: ReferenceKind::ImplicitRelative(PathTemplate {
                segments: vec![TemplateSegment::Literal("nope.md".to_string())],
            }),
        };
        let ctx = ResolutionContext {
            cwd: PathBuf::from("/tmp"),
            home_dir: None,
            env: std::collections::HashMap::new(),
            repository_root: None,
            package_root: None,
            package_area: None,
            allow_ambient_discovery: true,
            launch_scope: None,
            implicit_bases: ImplicitBases::Authoring,
            launch_boundary: None,
            relative_boundary: None,
        };
        let roots =
            collect_roots(&parsed.kind, &MagicPathList::default(), &[], &ctx, None).unwrap();
        assert_eq!(root_paths(&roots), vec![PathBuf::from("/tmp")]);
        assert_eq!(roots[0].provenance, RootProvenance::Source);
    }

    #[test]
    fn home_kind_uses_context_home_dir() {
        let parsed = ReferenceKind::Home(PathTemplate {
            segments: vec![TemplateSegment::Literal("cfg.toml".to_string())],
        });
        let ctx = ResolutionContext {
            cwd: PathBuf::from("/tmp"),
            home_dir: Some(PathBuf::from("/home/test")),
            env: std::collections::HashMap::new(),
            repository_root: None,
            package_root: None,
            package_area: None,
            allow_ambient_discovery: true,
            launch_scope: None,
            implicit_bases: ImplicitBases::Authoring,
            launch_boundary: None,
            relative_boundary: None,
        };
        let roots = collect_roots(&parsed, &MagicPathList::default(), &[], &ctx, None).unwrap();
        assert_eq!(root_paths(&roots), vec![PathBuf::from("/home/test")]);
        assert_eq!(roots[0].provenance, RootProvenance::Home);
    }

    #[test]
    fn home_kind_without_home_is_typed_missing_context() {
        let parsed = ReferenceKind::Home(PathTemplate {
            segments: vec![TemplateSegment::Literal("cfg.toml".to_string())],
        });
        let ctx = ResolutionContext {
            cwd: PathBuf::from("/tmp"),
            home_dir: None,
            env: std::collections::HashMap::new(),
            repository_root: None,
            package_root: None,
            package_area: None,
            allow_ambient_discovery: true,
            launch_scope: None,
            implicit_bases: ImplicitBases::Authoring,
            launch_boundary: None,
            relative_boundary: None,
        };
        let err = collect_roots(&parsed, &MagicPathList::default(), &[], &ctx, None).unwrap_err();
        assert!(
            matches!(err, FileReferenceError::MissingHomeContext),
            "expected MissingHomeContext, got {err}"
        );
    }

    #[test]
    fn caller_supplied_repository_root_is_tried_after_base() {
        // With a supplied root, collect_roots uses it directly and never
        // performs git discovery from cwd.
        let parsed = ReferenceKind::ImplicitRelative(PathTemplate {
            segments: vec![TemplateSegment::Literal("x.md".to_string())],
        });
        let ctx = ResolutionContext {
            cwd: PathBuf::from("/tmp/base"),
            home_dir: None,
            env: std::collections::HashMap::new(),
            repository_root: Some(PathBuf::from("/tmp/repo")),
            package_root: None,
            package_area: None,
            allow_ambient_discovery: true,
            launch_scope: None,
            implicit_bases: ImplicitBases::Authoring,
            launch_boundary: None,
            relative_boundary: None,
        };
        let roots = collect_roots(
            &parsed,
            &MagicPathList::default(),
            &[],
            &ctx,
            ctx.repository_root.as_deref(),
        )
        .unwrap();
        assert_eq!(
            root_paths(&roots),
            vec![PathBuf::from("/tmp/base"), PathBuf::from("/tmp/repo")],
            "base is tried first; repository root is the fallback",
        );
        assert_eq!(roots[0].provenance, RootProvenance::Source);
        assert_eq!(roots[1].provenance, RootProvenance::Repository);
    }

    #[test]
    fn classify_token_rejects_empty_magic_payload() {
        assert!(matches!(
            classify_token("@"),
            Err(FileReferenceError::InvalidSyntax(_))
        ));
    }

    #[test]
    fn classify_token_magic_with_partial_name() {
        let (form, tail) = classify_token("@pr").unwrap().unwrap();
        assert_eq!(form, CompletionEntryForm::Magic);
        assert_eq!(tail, "pr");
    }

    #[test]
    fn classify_token_magic_with_scope_and_partial() {
        let (form, tail) = classify_token("@prompts/p").unwrap().unwrap();
        assert_eq!(form, CompletionEntryForm::Magic);
        assert_eq!(tail, "prompts/p");
    }

    #[test]
    fn classify_token_magic_optional_separator_matches_parser() {
        let (form, tail) = classify_token("@/prompts/p").unwrap().unwrap();
        assert_eq!(form, CompletionEntryForm::Magic);
        assert_eq!(tail, "prompts/p");
    }

    #[test]
    fn classify_token_empty_string_is_implicit_relative() {
        let (form, tail) = classify_token("").unwrap().unwrap();
        assert_eq!(form, CompletionEntryForm::ImplicitRelative);
        assert_eq!(tail, "");
    }

    #[test]
    fn classify_token_bare_subdir_is_implicit_relative() {
        let (form, tail) = classify_token("prompts/p").unwrap().unwrap();
        assert_eq!(form, CompletionEntryForm::ImplicitRelative);
        assert_eq!(tail, "prompts/p");
    }

    #[test]
    fn classify_token_rejects_recursive() {
        assert!(classify_token("%foo").unwrap().is_none());
        assert!(classify_token("%@foo").unwrap().is_none());
        assert!(matches!(
            classify_token("%@//etc/hosts"),
            Err(FileReferenceError::InvalidSyntax(_))
        ));
    }

    #[test]
    fn classify_token_rejects_unsupported_forms() {
        assert!(matches!(
            classify_token("!foo"),
            Err(FileReferenceError::InvalidSyntax(_))
        ));
        assert!(classify_token("/abs/path").unwrap().is_none());
        assert!(classify_token("./rel").unwrap().is_none());
        assert!(classify_token("../rel").unwrap().is_none());
        assert!(classify_token(".").unwrap().is_none());
        assert!(classify_token("..").unwrap().is_none());
        assert!(classify_token("vault:notes").unwrap().is_none());
        assert!(classify_token("{{DIR}}/x").unwrap().is_none());
    }

    #[test]
    fn split_scope_and_active_no_separator() {
        assert_eq!(split_scope_and_active(""), ("", ""));
        assert_eq!(split_scope_and_active("pro"), ("", "pro"));
    }

    #[test]
    fn split_scope_and_active_with_separator() {
        assert_eq!(split_scope_and_active("prompts/"), ("prompts/", ""));
        assert_eq!(split_scope_and_active("prompts/ab"), ("prompts/", "ab"));
        assert_eq!(
            split_scope_and_active("a/b/c"),
            ("a/b/", "c"),
            "last slash is the split point"
        );
    }

    #[test]
    fn append_scope_trims_trailing_slash() {
        assert_eq!(
            append_scope(Path::new("/root"), "prompts/"),
            PathBuf::from("/root/prompts")
        );
        assert_eq!(append_scope(Path::new("/root"), ""), PathBuf::from("/root"));
        assert_eq!(
            append_scope(Path::new("/root"), "/"),
            PathBuf::from("/root"),
            "a lone slash reduces to the root itself"
        );
    }

    #[test]
    fn complete_partial_rejects_unsupported_forms() {
        assert!(matches!(
            complete_partial("!foo", Path::new("/tmp")),
            Err(FileReferenceError::InvalidSyntax(_))
        ));
        let result = complete_partial("vault:x", Path::new("/tmp")).unwrap();
        assert!(result.is_none());
        let result = complete_partial("./x", Path::new("/tmp")).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn complete_partial_rejects_empty_magic_payload() {
        assert!(matches!(
            complete_partial("@", &std::env::temp_dir()),
            Err(FileReferenceError::InvalidSyntax(_))
        ));
    }

    #[test]
    fn complete_partial_implicit_relative_outside_repo() {
        let base = std::env::temp_dir();
        let result = complete_partial("prompts/p", &base)
            .unwrap()
            .expect("supported");
        assert_eq!(result.entry_form(), CompletionEntryForm::ImplicitRelative);
        assert_eq!(result.active_segment(), "p");
        assert_eq!(result.rendered_prefix(), "prompts/");
        // No git root above the temp directory, so only the base-derived root
        // is present.
        assert_eq!(result.roots(), &[base.join("prompts")]);
    }

    #[test]
    fn resolution_failure_invalid_reference() {
        let error = FileReferenceError::InvalidSyntax("@".to_string());
        assert_eq!(
            error.resolution_failure(),
            ResolutionFailure::InvalidReference
        );
    }

    #[test]
    fn resolution_failure_missing_context() {
        let error = FileReferenceError::MissingHomeContext;
        assert_eq!(
            error.resolution_failure(),
            ResolutionFailure::MissingContext
        );
    }

    #[test]
    fn resolution_failure_io() {
        let error = FileReferenceError::Io {
            path: abs("a/file.txt"),
            source: std::io::Error::from(std::io::ErrorKind::PermissionDenied),
        };
        assert_eq!(error.resolution_failure(), ResolutionFailure::Io);
    }

    #[test]
    fn resolution_failure_unsupported_remote() {
        let error = FileReferenceError::RemoteNotLocal("https://example.com/a.md".to_string());
        assert_eq!(
            error.resolution_failure(),
            ResolutionFailure::UnsupportedRemote
        );
    }

    /// `NoMatch` is an outcome without an error, so no error classifies as it.
    #[test]
    fn resolution_failure_never_no_match() {
        let errors = [
            FileReferenceError::InvalidSyntax("@".to_string()),
            FileReferenceError::MissingHomeContext,
            FileReferenceError::CurrentDirectory(std::io::Error::from(
                std::io::ErrorKind::NotFound,
            )),
            FileReferenceError::RemoteNotLocal("https://example.com/a.md".to_string()),
        ];
        for error in &errors {
            assert_ne!(
                error.resolution_failure(),
                ResolutionFailure::NoMatch,
                "{error}"
            );
        }
    }
}
