//! Context-aware handler bodies: filesystem, path, skill, and document
//! functions that read a `ResolutionContext`.

use super::*;

/// Constructs an [`ExpressionError::Other`] for `function` with `message`
/// and its typed cause.
pub(crate) fn expression_other(function: &'static str, message: String, fault: FunctionFault) -> ExpressionError {
    ExpressionError::failed(function, message, fault)
}

/// The bound text of a required (non-null) `string` or `file` parameter.
///
/// Binding guarantees the value is text, so a miss is a Darkmatter defect;
/// it is reported as a contract violation instead of a panic.
pub(super) fn required_text<'a>(
    function: &'static str,
    call: &'a BoundCall<'_>,
    index: usize,
) -> Result<&'a str, ExpressionError> {
    call.args().text(index).ok_or_else(|| {
        ExpressionError::violated(function, format!("argument {index} did not bind to text"), FunctionFault::unbound(index + 1))
    })
}

pub(crate) fn file_reference_error(
    function: &'static str,
    raw: &str,
    ctx: &ResolutionContext,
    kind: FileRefFailure,
    source: Option<biscuit_file::FileReferenceError>,
) -> ExpressionError {
    ExpressionError::FileReference(file_reference_diagnostic(function, raw, ctx, kind, source))
}

/// The [`FileReferenceDiagnostic`] [`file_reference_error`] wraps, for a
/// caller that keeps it inside another typed error.
pub(crate) fn file_reference_diagnostic(
    function: &'static str,
    raw: &str,
    ctx: &ResolutionContext,
    kind: FileRefFailure,
    source: Option<biscuit_file::FileReferenceError>,
) -> FileReferenceDiagnostic {
    let caller = caller_file_value(ctx).map(|file| {
        Arc::new(super::super::CallerFileDiagnosticProvenance {
            property: file.top_level_property().unwrap_or_default().to_string(),
            origin: file.context().clone(),
            candidate: file.path().to_path_buf(),
            candidate_provenance: file.target().provenance(),
        })
    });
    let (reference, cwd) = authored_reference(raw, ctx);
    FileReferenceDiagnostic {
        function,
        reference,
        kind,
        cwd,
        fallback_dir: ctx.file_ref_fallback_dir.clone(),
        source: source.map(Arc::new),
        caller,
    }
}

/// The reference a failure names and the directory it was resolved from:
/// for an operand bound to a file, the reference as its supplier wrote it and
/// the directory that selected it, not the spelling the document shows;
/// otherwise `raw` in the document's directory.
fn authored_reference(raw: &str, ctx: &ResolutionContext) -> (String, PathBuf) {
    bound_operand(ctx)
        .map(|file| (file.reference().to_string(), file.context().cwd().to_path_buf()))
        .unwrap_or_else(|| (raw.to_string(), ctx.cwd.clone()))
}

/// The file bound to the dispatched call's operand, when a caller supplied it.
fn caller_file_value(ctx: &ResolutionContext) -> Option<&crate::markdown::compose::FileValue> {
    bound_operand(ctx).filter(|file| file.supplier().is_some())
}

/// The file bound to the operand of the file-operand call being dispatched
/// ([`takes_file_operand`]): the call uses this entry, never a fresh lookup
/// of the operand's spelling from the receiving document.
pub(crate) fn bound_operand(ctx: &ResolutionContext) -> Option<&crate::markdown::compose::FileValue> {
    ctx.active_file_value.as_ref()
}

/// The typed failure of `function` for `error`, raised on its operand `raw`.
fn typed_reference_error(
    function: &'static str,
    raw: &str,
    ctx: &ResolutionContext,
    error: biscuit_file::FileReferenceError,
) -> ExpressionError {
    file_reference_error(function, raw, ctx, FileRefFailure::classify(&error), Some(error))
}

/// The bound entry `file`, after the selecting context's containment rule.
/// Touches no other candidate.
fn contained_bound_path(
    function: &'static str,
    raw: &str,
    file: &crate::markdown::compose::FileValue,
    ctx: &ResolutionContext,
) -> Result<PathBuf, ExpressionError> {
    file.target().check_containment().map_err(|error| typed_reference_error(function, raw, ctx, error))?;
    Ok(file.path().to_path_buf())
}

/// Probes the bound entry `file` for a regular file: `Some(path)` when one is
/// there, `None` for nothing or another kind of entry. Only that entry is
/// probed, and only after the slot gate (or, in an editor observation, its
/// admission) allows probing it; a containment escape or I/O failure is the
/// typed file-reference failure. A miss is not observed here
/// ([`bound_miss`]), except by an editor observation, which observes what
/// it probed.
pub(crate) fn probe_bound(
    function: &'static str,
    raw: &str,
    file: &crate::markdown::compose::FileValue,
    ctx: &ResolutionContext,
) -> Result<Option<PathBuf>, ExpressionError> {
    if let Some(editor) = &ctx.editor {
        return super::super::editor_reads::resolve_bound(function, raw, file, ctx, editor);
    }
    let path = file.path();
    ctx.authorize_slot_read(function, ReadKind::Probe, || {
        Some(crate::markdown::compose::expression::read_gate::ReadLocation::Local(path.to_path_buf()))
    })?;
    match file.target().probe_file() {
        Ok(biscuit_file::ProbeDisposition::Matched) => Ok(Some(path.to_path_buf())),
        Ok(_) => Ok(None),
        Err(error) => Err(typed_reference_error(function, raw, ctx, error)),
    }
}

/// Settles a miss of the bound entry `file` outside an editor observation:
/// in a dry run whose launch creates that entry first, the answer is
/// unavailable (`Some`); otherwise the entry is observed as missing, since
/// creating it would change the answer.
pub(crate) fn bound_miss(file: &crate::markdown::compose::FileValue, ctx: &ResolutionContext) -> Option<ExpressionError> {
    if let Some(reason) = ctx.passive.as_ref().and_then(|session| session.created_among([file.path()])) {
        return Some(ExpressionError::Unavailable(Box::new(reason)));
    }
    ctx.data.observe_existence(file.path(), false);
    None
}

/// The failure of `function` for a remote read of `raw` that returned no
/// text: a host the policy refuses, or one that needs network approval, is a
/// typed file-reference failure (a dry run defers the latter instead, since
/// a dry run asks nothing), and any other failure is a
/// [`ExpressionError::RemoteRead`] keeping the remote runtime's kind and
/// wording.
pub(crate) fn remote_text_error(
    function: &'static str,
    raw: &str,
    ctx: &ResolutionContext,
    error: RemoteTextError,
) -> ExpressionError {
    match error {
        RemoteTextError::Denied => file_reference_error(function, raw, ctx, FileRefFailure::RemoteDenied, None),
        RemoteTextError::NeedsApproval if ctx.passive.is_some() => ExpressionError::Unavailable(Box::new(
            crate::markdown::compose::passive::DeferralReason::NetworkNeedsApproval { url: raw.to_string() },
        )),
        RemoteTextError::NeedsApproval => {
            file_reference_error(function, raw, ctx, FileRefFailure::RemoteNeedsApproval, None)
        }
        RemoteTextError::Failed(failure) => ExpressionError::RemoteRead {
            function,
            reference: authored_reference(raw, ctx).0,
            kind: failure.kind,
            message: failure.message,
            cause: failure.cause,
            config: failure.config,
        },
        RemoteTextError::Pending(pending) => *pending.0,
    }
}

pub(crate) fn resolve_arg(
    function: &'static str,
    raw: &str,
    ctx: &ResolutionContext,
) -> Result<Option<PathBuf>, ExpressionError> {
    let file_ref = parse_file_ref(function, raw, ctx)?;
    // Per D2 there is no launch-area fallback for a nested-document
    // reference — only repository and authoring-document candidates participate.
    resolve_document_file_ref(&file_ref, &ctx.cwd, &ctx.file_resolution_context)
    .map_err(|e| {
        file_reference_error(
            function,
            raw,
            ctx,
            FileRefFailure::classify(&e),
            Some(e),
        )
    })
}

pub(crate) fn parse_file_ref(
    function: &'static str,
    raw: &str,
    ctx: &ResolutionContext,
) -> Result<biscuit_file::FileReference, ExpressionError> {
    biscuit_file::FileReference::new(&normalize_path_arg(raw)).map_err(|e| {
        file_reference_error(function, raw, ctx, FileRefFailure::classify(&e), Some(e))
    })
}

pub(super) fn reject_remote_url(function: &'static str, raw: &str) -> Result<(), ExpressionError> {
    if is_remote_url(raw) {
        return Err(expression_other(
            function,
            format!("{function}() does not accept HTTP(S) URLs"),
            FunctionFault::new(FunctionRule::RemoteUrl),
        ));
    }
    Ok(())
}

/// `absolute(file) -> file` — the absolute path a reference names.
///
/// An existing file returns its matched path. A missing local target returns
/// the resolver's first candidate for it, lexically normalized: the path a
/// later write to that reference would create. `absolute` therefore does not
/// prove existence; [`file_exists_fn`] does. The result uses the platform's
/// native separators. An operand bound to a selected file returns that entry,
/// whatever its spelling would select from this document.
///
/// ## Examples
///
/// With the document in `/r/prompts` inside repository `/r`:
///
/// - `absolute("notes.md")` → `/r/prompts/notes.md` when that file exists,
///   else `/r/notes.md` when only the repository copy exists.
/// - `absolute("./sub/new.md")` with no such file → `/r/prompts/sub/new.md`.
///
/// ## Errors
///
/// - An HTTP(S) URL is rejected without being fetched.
/// - A recursive (`%`) reference with no match is a `not_found` file-reference
///   error: its candidates are search directories, not a file path.
/// - An invalid reference, a tree escape, a missing home/vault/repository
///   anchor, or a candidate probe I/O failure is a typed file-reference error.
pub fn absolute_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    if let Some(file) = bound_operand(ctx) {
        let path = contained_bound_path("absolute", raw, file, ctx)?;
        return Ok(Value::String(path.to_string_lossy().to_string()));
    }
    reject_remote_url("absolute", raw)?;
    let file_ref = parse_file_ref("absolute", raw, ctx)?;
    observe_reference_probes(&file_ref, ctx);
    let typed = |e: biscuit_file::FileReferenceError| {
        file_reference_error("absolute", raw, ctx, FileRefFailure::classify(&e), Some(e))
    };
    let path = if file_ref.class().recursive {
        resolve_document_file_ref(&file_ref, &ctx.cwd, &ctx.file_resolution_context)
            .map_err(typed)?
            .ok_or_else(|| {
                file_reference_error("absolute", raw, ctx, FileRefFailure::NotFound, None)
            })?
    } else {
        resolve_document_file_ref_target(&file_ref, &ctx.cwd, &ctx.file_resolution_context)
            .map_err(typed)?
    };
    Ok(Value::String(path.to_string_lossy().to_string()))
}

/// `file_exists(value: unknown | null) -> bool` — whether a reference names an existing
/// file.
///
/// A well-formed reference with no matching regular file (including one that
/// names a directory) is `false`, and so is `null`: an optional reference that
/// was never supplied names no file. The argument is inspected, never
/// converted: a number, boolean, array, or object is `false`, so `42` does not
/// name a file called `42`. Only text can be `true`. The signature's
/// `narrows(...; true-implies)` clause lets a `file_exists(x)` guard prove
/// `x` suitable for a `file`. The proof attaches to the checked binding only;
/// an independent read of the same expression is not refined.
///
/// An operand bound to a selected file probes that entry alone, after the
/// slot gate or editor admission allows it: a missing planned file is
/// `false` even when this document's neighbor of the same name exists.
///
/// Text that is not a well-formed reference ([`is_well_formed_reference`]:
/// `""`, `https://`) is `false` before any filesystem or network access; it
/// can never name a file, so it is never tried as a local path.
///
/// ## Errors
///
/// A failure to answer is never reported as absence. A tree escape, a missing
/// home/vault/repository anchor, and a candidate probe I/O failure (a
/// permission error, for example) are typed file-reference errors. An HTTP(S)
/// URL is `true` once fetched; a denied or failed fetch is an error, and so is
/// any URL in a local-only context (no remote runtime).
pub fn file_exists_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    // The parameter is preservation-only (`unknown | null`), so this is the
    // caller's original value: only text names a file (spec decision 82).
    let Some(Value::String(raw)) = call.args().get(0) else {
        return Ok(Value::Bool(false));
    };
    let raw = raw.as_str();
    if let Some(file) = bound_operand(ctx) {
        return match probe_bound("file_exists", raw, file, ctx)? {
            Some(path) => {
                ctx.data.observe_existence(&path, true);
                Ok(Value::Bool(true))
            }
            None if ctx.editor.is_some() => Ok(Value::Bool(false)),
            None => bound_miss(file, ctx).map_or(Ok(Value::Bool(false)), Err),
        };
    }
    let normalized = normalize_path_arg(raw);
    let Ok(file_ref) = biscuit_file::FileReference::new(&normalized) else {
        return Ok(Value::Bool(false));
    };
    if file_ref.class().kind == biscuit_file::FileReferenceKind::Url {
        ctx.authorize_slot_read("file_exists", ReadKind::Probe, || remote_location(&normalized))?;
        record_url_read(ctx, &normalized);
        let fetched = ctx.fetch_remote_text(&normalized);
        observe_url_body(ctx, &normalized, fetched.as_ref().ok().and_then(Option::as_deref));
        return match fetched {
            Ok(Some(_)) => Ok(Value::Bool(true)),
            Ok(None) => Err(file_reference_error("file_exists", raw, ctx, FileRefFailure::RemoteNotEnabled, None)),
            Err(error) => Err(remote_text_error("file_exists", raw, ctx, error)),
        };
    }
    // An editor observation asks its gate before each candidate is probed,
    // and observes exactly the candidates it probed.
    let found = match &ctx.editor {
        Some(editor) => super::super::editor_reads::resolve_local("file_exists", raw, &file_ref, ctx, editor)?,
        None => resolve_document_file_ref(&file_ref, &ctx.cwd, &ctx.file_resolution_context)
            .map_err(|e| file_reference_error("file_exists", raw, ctx, FileRefFailure::classify(&e), Some(e)))?,
    };
    match &found {
        Some(path) => ctx.data.observe_existence(path, true),
        None if ctx.editor.is_some() => {}
        None => {
            if let Some(unavailable) = created_before_read(&file_ref, ctx) {
                return Err(unavailable);
            }
            record_probed_candidates(&file_ref, ctx);
        }
    }
    Ok(Value::Bool(found.is_some()))
}

/// Records the candidates a clean miss probed as missing probes: an absent
/// file is an observation too, and creating any of them would change the
/// answer. A recursive (`%`) reference's candidates are search folders, not
/// files, so it records nothing.
/// In a dry run, why a read of `file_ref`, which resolved to no file, is
/// unavailable instead of missing: a candidate it would resolve to is a file
/// the run creates before this composition
/// ([`PassiveSession::created_among`](crate::markdown::compose::passive::PassiveSession::created_among)),
/// so whether it exists, and what it holds, are known only at launch.
pub(crate) fn created_before_read(file_ref: &biscuit_file::FileReference, ctx: &ResolutionContext) -> Option<ExpressionError> {
    let session = ctx.passive.as_ref()?;
    if file_ref.class().recursive {
        return None;
    }
    let candidates =
        file_ref.candidate_plan_with_order(&ctx.file_context(), biscuit_file::CandidatePlanOrder::Resolution).ok()?;
    let reason = session.created_among(candidates.iter().map(biscuit_file::ResolutionCandidate::path))?;
    Some(ExpressionError::Unavailable(Box::new(reason)))
}

pub(crate) fn record_probed_candidates(file_ref: &biscuit_file::FileReference, ctx: &ResolutionContext) {
    if file_ref.class().recursive {
        return;
    }
    let Ok(candidates) =
        file_ref.candidate_plan_with_order(&ctx.file_context(), biscuit_file::CandidatePlanOrder::Resolution)
    else {
        return;
    };
    for candidate in candidates {
        ctx.data.observe_existence(candidate.path(), false);
    }
}

/// Records a read of the URL `raw` names, before any policy check or fetch;
/// text that is not a URL records nothing.
fn record_url_read(ctx: &ResolutionContext, raw: &str) {
    if let Ok(url) = url::Url::parse(raw) {
        ctx.data.record_url(&url);
    }
}

/// The gate location of the URL `raw` names; `None` for text that is not a
/// URL, which is never fetched.
fn remote_location(raw: &str) -> Option<crate::markdown::compose::expression::read_gate::ReadLocation> {
    url::Url::parse(raw).ok().map(crate::markdown::compose::expression::read_gate::ReadLocation::Remote)
}

/// Observes the fetch of the URL `raw` names: the hash of `body`, or no hash
/// when nothing was fetched.
fn observe_url_body(ctx: &ResolutionContext, raw: &str, body: Option<&str>) {
    if let Ok(url) = url::Url::parse(raw) {
        let identity = crate::markdown::compose::expression::data::DataSourceIdentity::Remote(Box::new(url));
        ctx.data.observe_read(&identity, body.map(|body| biscuit_hash::blake3_hash_bytes(body.as_bytes())));
    }
}

/// Observes what resolving `file_ref` probed: each candidate in resolution
/// order up to the first that exists, so creating an earlier candidate, or
/// removing the one found, is a change. A recursive (`%`) reference searches
/// folders rather than probing files, so it observes nothing.
pub(super) fn observe_reference_probes(file_ref: &biscuit_file::FileReference, ctx: &ResolutionContext) {
    if file_ref.class().recursive || file_ref.class().kind == biscuit_file::FileReferenceKind::Url {
        return;
    }
    let Ok(candidates) =
        file_ref.candidate_plan_with_order(&ctx.file_context(), biscuit_file::CandidatePlanOrder::Resolution)
    else {
        return;
    };
    for candidate in candidates {
        let exists = candidate.path().exists();
        ctx.data.observe_existence(candidate.path(), exists);
        if exists {
            break;
        }
    }
}

/// `has_command(cmd: string | null) -> bool` — pure existence/executability
/// probe for a host command. Reports whether `cmd` is on the request's
/// captured `PATH` or is an existing executable path; it **never executes**
/// the command. `null` and empty text read as `false`; a number or boolean
/// arrives converted to text, so `has_command(true)` looks for a command
/// named `true`.
///
/// Only two input shapes can probe: a bare name (`PATH` search) and an
/// absolute path (exists + executable, delegated to `which`). Any other
/// path-shaped input — `./mytool`, `bin/mytool`, `~/bin/mytool`, or a Windows
/// drive-relative `C:mytool` — reads as `false`: it is neither tilde-expanded
/// nor resolved against the resolution context or the process CWD.
///
/// The search path is the `PATH` of the request's captured environment, never
/// the process's: a request without one finds no bare name.
pub fn has_command_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    Ok(Value::Bool(call.args().text(0).is_some_and(|raw| command_exists(raw, ctx))))
}

/// Whether `raw` names a command [`has_command_fn`] finds; `false` for empty
/// text. Shared with `can_execute`, which checks it before any shell probe.
pub(super) fn command_exists(raw: &str, ctx: &ResolutionContext) -> bool {
    if raw.is_empty() {
        return false;
    }
    // `which` resolves relative paths against the directory it is given,
    // which would make document truth depend on where the composer was
    // launched — reject them before probing. The multi-component test mirrors
    // `which`'s own separator detection and also catches Windows
    // drive-relative inputs (`C:mytool` parses as Prefix + Normal but is not
    // absolute).
    let path = std::path::Path::new(raw);
    if !path.is_absolute() && path.components().count() > 1 {
        return false;
    }
    let search_path = ctx.file_resolution_context.env().get("PATH");
    which::which_in(raw, search_path, &ctx.cwd).is_ok()
}

/// `relative(file) -> file | Error::InvalidFilePath`
///
/// The returned path uses forward slashes so it can be persisted in Markdown
/// without platform-dependent text drift. An operand bound to a selected file
/// projects that entry, which must exist, from this document.
pub fn relative_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    if let Some(file) = bound_operand(ctx) {
        let Some(path) = probe_bound("relative", raw, file, ctx)? else {
            if let Some(unavailable) = bound_miss(file, ctx) {
                return Err(unavailable);
            }
            return Err(file_reference_error("relative", raw, ctx, FileRefFailure::NotFound, None));
        };
        ctx.data.observe_existence(&path, true);
        return Ok(Value::String(make_portable_relative_in_context(&path, &ctx.cwd, &ctx.file_resolution_context)));
    }
    if let Ok(file_ref) = parse_file_ref("relative", raw, ctx) {
        observe_reference_probes(&file_ref, ctx);
    }
    let abs = match resolve_arg("relative", raw, ctx)? {
        Some(p) => p,
        None => {
            return Err(file_reference_error(
                "relative",
                raw,
                ctx,
                FileRefFailure::NotFound,
                None,
            ));
        }
    };
    Ok(Value::String(make_portable_relative_in_context(
        &abs,
        &ctx.cwd,
        &ctx.file_resolution_context,
    )))
}

/// Resolves a raw path string to an absolute path shape through the shared
/// FS-path rules.
///
/// Rejects HTTP(S) URLs. Otherwise delegates entirely to `FileReference`
/// classification and its ordered candidate plan (D1/D3): an existing target
/// resolves to its matched path, and a missing target takes the plan's first
/// candidate as its shape. Path-component functions thus operate on missing
/// files and directories without a private prefix grammar or an existence
/// probe. Both existing and missing targets are shaped by the shared
/// [`resolve_document_file_ref_shape`], so a shape can never disagree with an
/// execution-time resolution on classification, candidate order, or
/// document-first anchoring.
pub(super) fn resolve_path_shape(
    name: &'static str,
    raw: &str,
    ctx: &ResolutionContext,
) -> Result<PathBuf, ExpressionError> {
    resolve_anchored_path_shape(name, raw, ctx).map(|shape| shape.path)
}

/// A resolved path shape and whether its authored reference was absolute.
pub(super) struct PathShape {
    path: PathBuf,
    absolute_input: bool,
}

/// [`resolve_path_shape`] plus whether the authored reference was absolute,
/// for the functions that return a path built from their input.
pub(super) fn resolve_anchored_path_shape(
    name: &'static str,
    raw: &str,
    ctx: &ResolutionContext,
) -> Result<PathShape, ExpressionError> {
    reject_remote_url(name, raw)?;
    let file_ref = parse_file_ref(name, raw, ctx)?;
    observe_reference_probes(&file_ref, ctx);
    // The shared shaper builds the same candidate plan execution probes
    // (document-first for implicit references), so a missing target's shape
    // is the first shared candidate rather than a source-first join.
    let path = resolve_document_file_ref_shape(&file_ref, &ctx.cwd, &ctx.file_resolution_context)
        .map_err(|e| file_reference_error(name, raw, ctx, FileRefFailure::classify(&e), Some(e)))?;
    Ok(PathShape {
        path,
        absolute_input: file_ref.class().kind == biscuit_file::FileReferenceKind::Absolute,
    })
}

/// Renders a path a function built from its input.
///
/// An absolute input keeps its absolute anchor, in portable spelling. Its
/// repository- or document-relative display form would be re-resolved
/// document-directory first by a later reader and could name a different
/// file. Any other input keeps the display form ([`path_display_components`]).
pub(super) fn render_built_path(path: &Path, absolute_input: bool, ctx: &ResolutionContext) -> String {
    if absolute_input {
        biscuit_file::to_forward_slash_string(path)
    } else {
        make_portable_relative_in_context(path, &ctx.cwd, &ctx.file_resolution_context)
    }
}

/// Parses a stem against the indexed grammar, returning the base name, parsed
/// index, and the original zero-padding width of the index.
pub(super) fn indexed_stem_info(stem: &str) -> Option<(String, u64, usize)> {
    let last_hyphen = stem.rfind('-')?;
    if last_hyphen == 0 {
        return None;
    }
    if stem.as_bytes().get(last_hyphen - 1) == Some(&b'-') {
        return None;
    }
    let base = &stem[..last_hyphen];
    let digits = &stem[last_hyphen + 1..];
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let width = digits.len();
    let index = digits.parse::<u64>().ok()?;
    Some((base.to_string(), index, width))
}

/// Formats an indexed stem, preserving the original zero-padding width.
pub(super) fn format_indexed_stem(base: &str, index: u64, width: usize) -> String {
    format!("{base}-{index:0>width$}")
}

/// Splits a resolved path into its display directory components and basename.
///
/// The display shape follows the same `relative(file)` policy used elsewhere:
/// repo-root relative, base-dir relative, `~`-aliased, or absolute. Components
/// are returned with `/` separators in mind.
pub(super) fn path_display_components(
    path: &Path,
    base_dir: &Path,
    request_context: &biscuit_file::FileResolutionContext,
) -> (Vec<String>, String) {
    let rel = make_portable_relative_in_context(path, base_dir, request_context);
    let trimmed = rel.strip_prefix('/').unwrap_or(&rel).to_string();
    match trimmed.rfind('/') {
        Some(pos) => {
            let dir_part = &trimmed[..pos];
            let dirs = if dir_part.is_empty() {
                Vec::new()
            } else {
                dir_part.split('/').map(|s| s.to_string()).collect()
            };
            (dirs, trimmed[pos + 1..].to_string())
        }
        None => (Vec::new(), trimmed),
    }
}

/// `is_indexed_file(file) -> bool` — true when the filename stem matches the
/// indexed grammar (`base-NNN`); `null` is `false`.
pub fn is_indexed_file_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Bool(false));
    };
    let path = resolve_path_shape("is_indexed_file", raw, ctx)?;
    let (_, base) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    let stem = file_stem(&base);
    Ok(Value::Bool(parse_indexed_stem(&stem).is_some()))
}

/// `file_index(file) -> number` — the parsed index, or `-1` when non-indexed.
pub fn file_index_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let path = resolve_path_shape("file_index", raw, ctx)?;
    let (_, base) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    let stem = file_stem(&base);
    let index = parse_indexed_stem(&stem)
        .map(|i| i.index as i64)
        .unwrap_or(-1);
    Ok(Value::Number(index.into()))
}

/// `increment_file_index(file) -> string` — bumps the numeric suffix, starting
/// at `2` for non-indexed files. Preserves zero-padding width for indexed stems.
///
/// The input is resolved first (an existing file, else its first candidate)
/// and only the filename changes, so the result sits in the resolved parent
/// directory. An absolute input returns an absolute path; any other input
/// returns its display form.
pub fn increment_file_index_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let PathShape { path, absolute_input } =
        resolve_anchored_path_shape("increment_file_index", raw, ctx)?;
    let (_, base) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    let ext = file_extension(&base);
    let stem = file_stem(&base);
    let new_stem = if let Some((base_name, index, width)) = indexed_stem_info(&stem) {
        let next = index.saturating_add(1);
        format_indexed_stem(&base_name, next, width)
    } else {
        format!("{stem}-2")
    };
    let new_base = if ext.is_empty() {
        new_stem
    } else {
        format!("{new_stem}.{ext}")
    };
    let out = path
        .parent()
        .map(|p| p.join(&new_base))
        .unwrap_or_else(|| PathBuf::from(&new_base));
    Ok(Value::String(render_built_path(&out, absolute_input, ctx)))
}

/// `decrement_file_index(file) -> string` — decrements the numeric suffix,
/// clamped at `0`. Non-indexed files start at `0` and preserve no padding.
///
/// Resolves its input and renders its result as [`increment_file_index_fn`]
/// does.
pub fn decrement_file_index_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let PathShape { path, absolute_input } =
        resolve_anchored_path_shape("decrement_file_index", raw, ctx)?;
    let (_, base) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    let ext = file_extension(&base);
    let stem = file_stem(&base);
    let new_stem = if let Some((base_name, index, width)) = indexed_stem_info(&stem) {
        let next = index.saturating_sub(1);
        format_indexed_stem(&base_name, next, width)
    } else {
        format!("{stem}-0")
    };
    let new_base = if ext.is_empty() {
        new_stem
    } else {
        format!("{new_stem}.{ext}")
    };
    let out = path
        .parent()
        .map(|p| p.join(&new_base))
        .unwrap_or_else(|| PathBuf::from(&new_base));
    Ok(Value::String(render_built_path(&out, absolute_input, ctx)))
}

#[derive(Clone, Copy)]
pub(super) enum IndexEndpoint {
    First,
    Last,
}

pub(super) fn find_index_endpoint(
    name: &'static str,
    call: &BoundCall<'_>,
    ctx: &ResolutionContext,
    endpoint: IndexEndpoint,
) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let PathShape {
        path: input,
        absolute_input,
    } = resolve_anchored_path_shape(name, raw, ctx)?;
    let Some(parent) = input.parent() else {
        return Ok(Value::String(render_built_path(&input, absolute_input, ctx)));
    };
    let filename = input
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let input_stem = file_stem(&filename);
    let input_extension = file_extension(&filename);
    let family_base = indexed_stem_info(&input_stem)
        .map(|(base, _, _)| base)
        .unwrap_or(input_stem);

    // A slot's gate judges the folder before it is enumerated (a listing
    // needs no approval of its own); a missing folder stays an existence
    // probe, answered below.
    ctx.authorize_slot_read(name, ReadKind::Listing, || {
        parent
            .is_dir()
            .then(|| crate::markdown::compose::expression::read_gate::ReadLocation::Local(parent.to_path_buf()))
    })?;
    let listed = crate::markdown::compose::expression::data::DataSourceIdentity::local(parent).read_set_entry();
    let entries = match std::fs::read_dir(parent) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            ctx.data.observe_existence(parent, false);
            return Ok(Value::String(render_built_path(&input, absolute_input, ctx)));
        }
        Err(error) => {
            return Err(expression_other(
                name,
                format!("failed to scan {}: {error}", parent.display()),
                scan_fault(parent, &error),
            ));
        }
    };
    let mut candidates = Vec::<(Option<u64>, String)>::new();
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|error| {
            expression_other(name, format!("failed to read {}: {error}", parent.display()), scan_fault(parent, &error))
        })?;
        let actual_name = entry.file_name().to_string_lossy().into_owned();
        names.push(actual_name.clone());
        if file_extension(&actual_name) != input_extension {
            continue;
        }
        let stem = file_stem(&actual_name);
        let ordinal = if stem == family_base {
            None
        } else if let Some((base, index, _)) = indexed_stem_info(&stem) {
            if base != family_base {
                continue;
            }
            Some(index)
        } else {
            continue;
        };
        // A slot sees only the family members its gate admits without
        // asking; the rest are left out, never prompted for.
        if !ctx.admits_listed_file(name, &parent.join(&actual_name)) {
            continue;
        }
        candidates.push((ordinal, actual_name));
    }
    ctx.data.observe_listing(crate::markdown::compose::expression::data::ObservationKind::Listing, listed, names);
    candidates.sort();
    let selected = match endpoint {
        IndexEndpoint::First => candidates.first(),
        IndexEndpoint::Last => candidates.last(),
    };
    let chosen = selected
        .map(|(_, filename)| parent.join(filename))
        .unwrap_or(input);
    Ok(Value::String(render_built_path(&chosen, absolute_input, ctx)))
}

/// Returns the lowest-indexed existing member of a file's index family,
/// scanning the input's resolved parent directory. With no member present the
/// input itself is returned. An absolute input returns an absolute path; any
/// other input returns its display form.
pub fn find_first_index_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    find_index_endpoint("find_first_index", call, ctx, IndexEndpoint::First)
}

/// Returns the highest-indexed existing member of a file's index family,
/// resolved and rendered as [`find_first_index_fn`] is.
pub fn find_last_index_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    find_index_endpoint("find_last_index", call, ctx, IndexEndpoint::Last)
}

/// `basename(file) -> string` — the final path component including extension.
pub fn basename_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let path = resolve_path_shape("basename", raw, ctx)?;
    let (_, base) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    Ok(Value::String(base))
}

/// `basename_without_index(file) -> string` — removes an indexed suffix from
/// the stem. Non-indexed basenames pass through unchanged.
pub fn basename_without_index_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let path = resolve_path_shape("basename_without_index", raw, ctx)?;
    let (_, base) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    let stem = file_stem(&base);
    let ext = file_extension(&base);
    let unindexed = match indexed_stem_info(&stem) {
        Some((base_name, _, _)) => base_name,
        None => stem,
    };
    let out = if ext.is_empty() {
        unindexed
    } else {
        format!("{unindexed}.{ext}")
    };
    Ok(Value::String(out))
}

/// `dirname(file) -> string` — the directory portion of a path.
///
/// An absolute input returns its absolute parent (portable spelling), even
/// inside the repository or the document directory, so a schema-materialized
/// caller value can derive a sibling path (`dirname(absolute(spec)) +
/// '/review-1.md'`) that stays beside it instead of being re-resolved against
/// the document. Any other input returns the directory portion of its display
/// path (`dirname("sub/x.md")` is `sub`).
pub fn dirname_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let PathShape { path, absolute_input } = resolve_anchored_path_shape("dirname", raw, ctx)?;
    // A path outside every projection root (repository, base directory, home)
    // has no relative display form; its absolute parent is the only anchor
    // that still resolves when another file name is appended to it.
    let projected = make_portable_relative_in_context(
        &path,
        &ctx.cwd,
        &ctx.file_resolution_context,
    );
    if absolute_input || Path::new(&projected).is_absolute() {
        return Ok(Value::String(
            path.parent()
                .map(biscuit_file::to_forward_slash_string)
                .unwrap_or_default(),
        ));
    }
    let (dirs, _) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    Ok(Value::String(if dirs.is_empty() {
        String::new()
    } else {
        dirs.join("/")
    }))
}

/// `ext(file) -> string` — the final extension without the leading dot, or an
/// empty string when there is none.
pub fn ext_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let path = resolve_path_shape("ext", raw, ctx)?;
    let (_, base) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    Ok(Value::String(file_extension(&base)))
}

/// `parent_dir(file) -> string` — the directory segment immediately above the
/// basename, or an empty string when there is none.
pub fn parent_dir_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let path = resolve_path_shape("parent_dir", raw, ctx)?;
    let (dirs, _) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    Ok(Value::String(dirs.last().cloned().unwrap_or_default()))
}

/// `file_trailing(file) -> string` — the last directory segment plus the
/// basename, or just the basename when there is no directory.
pub fn file_trailing_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let path = resolve_path_shape("file_trailing", raw, ctx)?;
    let (dirs, base) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    Ok(Value::String(match dirs.last() {
        Some(d) => format!("{d}/{base}"),
        None => base,
    }))
}

/// `dir_leading(file) -> string` — the directory path before the last segment,
/// or an empty string when there is no leading directory.
pub fn dir_leading_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let path = resolve_path_shape("dir_leading", raw, ctx)?;
    let (dirs, _) = path_display_components(&path, &ctx.cwd, &ctx.file_resolution_context);
    Ok(Value::String(if dirs.len() <= 1 {
        String::new()
    } else {
        dirs[..dirs.len() - 1].join("/")
    }))
}

/// `join(left, right) -> string` — joins two path strings, normalizing leading
/// and duplicate separators. Validates the result through the shared FS-path
/// rules and rejects HTTP(S) arguments.
pub fn join_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let (Some(left_raw), Some(right_raw)) = (call.args().text(0), call.args().text(1)) else {
        return Ok(Value::Null);
    };
    if is_remote_url(left_raw) || is_remote_url(right_raw) {
        return Err(expression_other(
            "join",
            "join() does not accept HTTP(S) URLs".to_string(),
            FunctionFault::new(FunctionRule::RemoteUrl),
        ));
    }
    let left = resolve_path_shape("join", left_raw, ctx)?;
    let right = right_raw.trim_start_matches(['/', '\\']);
    let joined = left.join(right);
    let joined_str = joined.to_string_lossy().to_string();
    let validated = resolve_path_shape("join", &joined_str, ctx)?;
    Ok(Value::String(
        make_portable_relative_in_context(
            &validated,
            &ctx.cwd,
            &ctx.file_resolution_context,
        ),
    ))
}

/// Backslash-escapes the characters CommonMark treats as active in link text.
///
/// The backslash itself is escaped first, and is not optional: the two-argument
/// `link(target, desc)` takes its description straight from the caller, who can
/// supply a literal `\`. CommonMark honors a backslash before ASCII punctuation
/// inside link text, so an unescaped `\\server\share\[x]` would lose separators
/// and reopen the very bracket escaping this function performs.
///
/// The one-argument arm cannot reach that case: its description and its
/// destination project the same path, so a description that fell back to a
/// native spelling implies `portable_destination` already rejected the
/// destination.
///
/// Whitespace is preserved. The sibling
/// [`collapse_and_escape`](escape::collapse_and_escape) collapses it
/// deliberately, which is right for provider prose and wrong for a path.
pub(super) fn escape_link_text(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('[', "\\[")
        .replace(']', "\\]")
}

/// Returns `true` when a link destination needs angle-bracket wrapping to stay
/// CommonMark-safe.
pub(super) fn destination_needs_wrapping(dest: &str) -> bool {
    dest.chars().any(|c| {
        c.is_ascii_control()
            || c == ' '
            || c == '\t'
            || c == '('
            || c == ')'
            || c == '<'
            || c == '>'
    })
}

/// Formats a Markdown inline link `[text](destination)` with text and
/// destination escaping.
pub(super) fn format_markdown_link(text: &str, destination: &str) -> String {
    format!("[{}]({})", escape_link_text(text), markdown_destination(destination))
}

/// Formats a Markdown inline link whose text is one code span.
///
/// The label is fenced by [`renderable::markdown::code_span`] and is otherwise
/// literal: `[`, `]`, and `\` are not escaped, because a code span binds
/// tighter than link brackets and gives backslashes no meaning. An empty label
/// yields `[](destination)`, the same as `link(target, "")`.
pub(super) fn format_markdown_code_link(text: &str, destination: &str) -> String {
    format!(
        "[{}]({})",
        renderable::markdown::code_span(text),
        markdown_destination(destination)
    )
}

/// Spells a link destination, wrapping it in angle brackets when CommonMark
/// would otherwise end or split it.
pub(super) fn markdown_destination(destination: &str) -> String {
    if destination_needs_wrapping(destination) {
        let inner = destination.replace('<', "\\<").replace('>', "\\>");
        format!("<{inner}>")
    } else {
        destination.to_string()
    }
}

/// Renders a resolved local path as a `link()`-family destination.
///
/// ## Errors
///
/// [`ExpressionError`] when the path has no faithful portable spelling (a
/// Windows UNC, device, or unreducible verbatim path). `link()` has no
/// compose-report warning channel, and falling back to the raw argument is not
/// an option: it may be a magic (`@`), repository (`&`/`^`), or source-relative
/// reference that
/// names a different file once the composed document moves.
pub(super) fn portable_destination(function: &'static str, path: &Path) -> Result<String, ExpressionError> {
    biscuit_file::try_forward_slash_string(path).ok_or_else(|| {
        expression_other(
            function,
            format!(
                "{function}() cannot render {} as a Markdown destination: no faithful portable spelling exists, and CommonMark would consume the backslash escapes in its native form.",
                path.display()
            ),
            FunctionFault::new(FunctionRule::NotPortable).with("path", path.display().to_string()),
        )
    })
}

/// A directory listing the operating system refused, with its words quoted.
fn scan_fault(directory: &Path, error: &std::io::Error) -> FunctionFault {
    FunctionFault::new(FunctionRule::ScanFailed).with("path", directory.display().to_string()).with("os_error", error.to_string())
}

/// The raw label and destination shared by `link()` and `code_link()`, before
/// either spells the label as Markdown.
pub(super) struct LinkParts {
    label: String,
    destination: String,
}

/// Resolves the `link(file)` / `link(target, desc)` argument shapes for
/// `function`, which names the caller in every error.
///
/// Returns `Ok(None)` when a null argument propagates to a null result.
pub(super) fn resolve_link_parts(
    function: &'static str,
    call: &BoundCall<'_>,
    ctx: &ResolutionContext,
) -> Result<Option<LinkParts>, ExpressionError> {
    let args = call.args();
    // Overloads in catalog order: `(file)`, then `(target, desc)`.
    match call.overload() {
        0 => {
            let Some(raw) = args.text(0) else {
                return Ok(None);
            };
            if is_remote_url(raw) {
                return Err(expression_other(
                    function,
                    format!(
                        "{function}() one-argument form does not accept HTTP(S) URLs; use {function}(target, desc)"
                    ),
                    FunctionFault::new(FunctionRule::UrlNeedsLabel),
                ));
            }
            let path = link_target_path(function, raw, ctx)?;
            let label = make_portable_relative_in_context(
                &path,
                &ctx.cwd,
                &ctx.file_resolution_context,
            );
            let destination = portable_destination(function, &path)?;
            Ok(Some(LinkParts { label, destination }))
        }
        _ => {
            let (Some(target_raw), Some(label)) = (args.text(0), args.text(1)) else {
                return Ok(None);
            };
            let label = label.to_string();
            let destination = if is_remote_url(target_raw) {
                url::Url::parse(target_raw).map_err(|e| {
                    expression_other(
                        function,
                        format!("{function}() invalid URL {target_raw:?}: {e}"),
                        FunctionFault::new(FunctionRule::InvalidUrl).with("value", target_raw).with("parser_message", e.to_string()),
                    )
                })?;
                target_raw.to_string()
            } else {
                let path = link_target_path(function, target_raw, ctx)?;
                portable_destination(function, &path)?
            };
            Ok(Some(LinkParts { label, destination }))
        }
    }
}

/// The local path a `link()`-family target names: the bound entry for an
/// operand bound to a selected file, else the target's resolved shape.
fn link_target_path(function: &'static str, raw: &str, ctx: &ResolutionContext) -> Result<PathBuf, ExpressionError> {
    match bound_operand(ctx) {
        Some(file) => contained_bound_path(function, raw, file, ctx),
        None => resolve_path_shape(function, raw, ctx),
    }
}

/// `link(file)` / `link(target, desc)` — emits a Markdown inline link.
///
/// - One argument: resolves a local file and uses `relative(file)` as the link
///   text and the resolved absolute path as the destination. HTTP(S) URLs are
///   rejected because a description is required.
/// - Two arguments: `target` may be a local file reference or an HTTP(S) URL;
///   `desc` must be a string and is used as the link text.
///
/// A file operand bound to a selected file links that entry.
pub fn link_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    Ok(resolve_link_parts("link", call, ctx)?.map_or(Value::Null, |parts| {
        Value::String(format_markdown_link(&parts.label, &parts.destination))
    }))
}

/// `code_link(file)` / `code_link(target, desc)` — emits a Markdown inline link
/// whose text is inline code, such as `` [`plans/foo.md`](/abs/plans/foo.md) ``.
///
/// Arguments, null handling, destinations, and errors are `link()`'s; only the
/// label differs (see [`format_markdown_code_link`]).
pub fn code_link_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    Ok(resolve_link_parts("code_link", call, ctx)?.map_or(Value::Null, |parts| {
        Value::String(format_markdown_code_link(&parts.label, &parts.destination))
    }))
}

/// Validates that a skill name is a single basename component.
pub(super) fn validate_skill_name(name: &str) -> bool {
    let path = Path::new(name);
    let mut components = path.components();
    matches!(components.next(), Some(std::path::Component::Normal(_)))
        && components.next().is_none()
}

/// Checks whether a direct child directory named `name` exists under any
/// root, observing each candidate probed up to the first found.
pub(super) fn skill_exists_in_roots(roots: &[PathBuf], name: &str, ctx: &ResolutionContext) -> bool {
    roots.iter().any(|root| {
        let candidate = root.join(name);
        let exists = candidate.is_dir();
        ctx.data.observe_existence(&candidate, exists);
        exists
    })
}

/// `has_skill(name)` — `true` when a direct child directory named `name` exists
/// in any user-scoped or local-scoped skill root for the executing agent;
/// `null` is `false`.
pub fn has_skill_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(name) = call.args().text(0) else {
        return Ok(Value::Bool(false));
    };
    // `ctx.area` is `""` at a monorepo root, so no skill is the answer, not an error.
    if name.is_empty() {
        return Ok(Value::Bool(false));
    }
    if !validate_skill_name(name) {
        return Err(expression_other(
            "has_skill",
            "has_skill() skill name must be a basename without path separators".to_string(),
            FunctionFault::new(FunctionRule::InvalidSkillName),
        ));
    }
    let agent = ctx.agent();
    let home_dir = ctx.home_dir().unwrap_or_else(|| PathBuf::from("."));
    let local_root = ctx
        .file_resolution_context
        .repository_root()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| ctx.cwd.clone());
    let roots = SkillRoots::new(home_dir, local_root).roots_for_agent(&agent);
    Ok(Value::Bool(skill_exists_in_roots(&roots, name, ctx)))
}

/// `has_local_skill(name)` — `true` when a direct child directory named `name`
/// exists in any local-scoped skill root for the executing agent; `null` is
/// `false`.
pub fn has_local_skill_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(name) = call.args().text(0) else {
        return Ok(Value::Bool(false));
    };
    // `ctx.area` is `""` at a monorepo root, so no skill is the answer, not an error.
    if name.is_empty() {
        return Ok(Value::Bool(false));
    }
    if !validate_skill_name(name) {
        return Err(expression_other(
            "has_local_skill",
            "has_local_skill() skill name must be a basename without path separators"
                .to_string(),
            FunctionFault::new(FunctionRule::InvalidSkillName),
        ));
    }
    let agent = ctx.agent();
    let local_root = ctx
        .file_resolution_context
        .repository_root()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| ctx.cwd.clone());
    let roots = SkillRoots::new(PathBuf::from("."), local_root).local_roots_for_agent(&agent);
    Ok(Value::Bool(skill_exists_in_roots(&roots, name, ctx)))
}

/// Loads a Markdown file via the resolution context, or the selected entry
/// of an operand bound to one. `Err` if the path is invalid or unreadable.
pub(super) fn load_markdown(
    raw: &str,
    ctx: &ResolutionContext,
    fname: &'static str,
) -> Result<Markdown, ExpressionError> {
    // HTTP(S) arguments read from the run's remote-fetch cache instead of disk,
    // mirroring how `::file`/`::code` directives resolve remote targets.
    if is_remote_url(raw) {
        ctx.authorize_slot_read(fname, ReadKind::Content, || remote_location(raw))?;
        record_url_read(ctx, raw);
        let fetched = ctx.fetch_remote_text(raw);
        observe_url_body(ctx, raw, fetched.as_ref().ok().and_then(Option::as_deref));
        return match fetched.map_err(|error| remote_text_error(fname, raw, ctx, error))? {
            Some(body) => Markdown::try_from_content(body).map_err(|e| {
                expression_other(
                    fname,
                    format!("{fname}() failed to parse {raw:?}: {e}"),
                    FunctionFault::new(FunctionRule::MarkdownParse).with("reference", raw),
                )
            }),
            None => Err(file_reference_error(
                fname,
                raw,
                ctx,
                FileRefFailure::RemoteNotEnabled,
                None,
            )),
        };
    }
    let found = match bound_operand(ctx) {
        Some(file) => {
            let found = probe_bound(fname, raw, file, ctx)?;
            if found.is_none()
                && let Some(unavailable) = bound_miss(file, ctx)
            {
                return Err(unavailable);
            }
            found
        }
        None => {
            let found = resolve_arg(fname, raw, ctx)?;
            // Creating any probed candidate would change the answer.
            if found.is_none()
                && let Ok(file_ref) = parse_file_ref(fname, raw, ctx)
            {
                if let Some(unavailable) = created_before_read(&file_ref, ctx) {
                    return Err(unavailable);
                }
                record_probed_candidates(&file_ref, ctx);
            }
            found
        }
    };
    let Some(path) = found else {
        return Err(file_reference_error(fname, raw, ctx, FileRefFailure::NotFound, None));
    };
    // A file the run's initializer changes holds other bytes by then.
    if let Some(reason) = ctx.passive.as_ref().and_then(|session| session.initializer_changes(&path)) {
        return Err(ExpressionError::Unavailable(Box::new(reason)));
    }
    ctx.authorize_slot_read(fname, ReadKind::Content, || {
        Some(crate::markdown::compose::expression::read_gate::ReadLocation::Local(path.clone()))
    })?;
    // Recorded before reading, so a file that resolves but fails to read or
    // parse is still a dependency.
    ctx.data.record_local(&path);
    let identity = crate::markdown::compose::expression::data::DataSourceIdentity::local(&path);
    // A reference that resolved but cannot be read (permissions, a race delete)
    // is still a file-reference failure: surface it through the shared
    // diagnostic carrying the typed `Io` cause, not an opaque `Other` string, so
    // it renders identically to a missing reference and `frontmatter()` /
    // `markdown_title()` / siblings all inherit the same report.
    // Read as a schema source is read, so an editor's open buffer is what a
    // resolution inside a buffer scope sees; outside one this is the file.
    let read = simplified_schema::resolve::buffers::read(&path).and_then(|bytes| {
        let hash = biscuit_hash::blake3_hash_bytes(&bytes);
        String::from_utf8(bytes)
            .map(|text| (text, hash))
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
    });
    ctx.data.observe_read(&identity, read.as_ref().ok().map(|(_, hash)| *hash));
    let content = read.map(|(text, _)| text).map_err(|e| {
        file_reference_error(
            fname,
            raw,
            ctx,
            FileRefFailure::NotFound,
            Some(biscuit_file::FileReferenceError::Io {
                path: path.clone(),
                source: e,
            }),
        )
    })?;
    Markdown::try_from_content(content)
        .map_err(|e| {
            expression_other(
                fname,
                format!("{fname}() failed to parse {raw:?}: {e}"),
                FunctionFault::new(FunctionRule::MarkdownParse).with("reference", raw),
            )
        })
}

/// `frontmatter(file)` → object; `frontmatter(file, prop)` → value | null.
pub fn frontmatter_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let md = load_markdown(raw, ctx, "frontmatter")?;
    let map = md.frontmatter().as_map();
    match call.args().text(1) {
        None => {
            let obj: serde_json::Map<String, Value> =
                map.iter().map(|(k, v)| (k.clone(), stored_value(v))).collect();
            Ok(Value::Object(obj))
        }
        Some(prop) => Ok(map.get(prop).map(stored_value).unwrap_or(Value::Null)),
    }
}

/// `try_frontmatter(file) -> { error, ok, value }` — `frontmatter(file)` as a
/// value instead of a failure.
///
/// A file that reads and parses gives `{ ok: true, value: <frontmatter>,
/// error: null }`. A file that is missing, unreadable, or whose frontmatter
/// does not parse (invalid YAML, a duplicate key) gives `{ ok: false, value:
/// null, error: <message> }`, so a document can report the problem instead of
/// failing its composition. Parsing is `frontmatter()`'s: an opening fence
/// that never closes is body text, which reads as empty frontmatter.
///
/// A read that has no result yet is not a failed read and stays an error
/// ([`ExpressionError::withholds_result`]): in a dry run, a URL that needs
/// network approval or a file the launch creates leaves the caller's
/// construct unchecked instead of reading `ok` as `false`.
pub fn try_frontmatter_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let (ok, value, error) = match load_markdown(raw, ctx, "try_frontmatter") {
        Ok(md) => {
            let object: serde_json::Map<String, Value> = md
                .frontmatter()
                .as_map()
                .iter()
                .map(|(key, value)| (key.clone(), stored_value(value)))
                .collect();
            (true, Value::Object(object), Value::Null)
        }
        // A read with no result yet (a dry run's deferral, a pending editor
        // observation, a slot's refusal) is never turned into a value.
        Err(error) if error.withholds_result() => return Err(error),
        Err(error) => (false, Value::Null, Value::String(error.to_string())),
    };
    let mut outcome = serde_json::Map::new();
    outcome.insert("error".to_string(), error);
    outcome.insert("ok".to_string(), Value::Bool(ok));
    outcome.insert("value".to_string(), value);
    Ok(Value::Object(outcome))
}

/// `find_files(pattern) -> file[] | Error` — every file a glob reference
/// matches, as absolute portable paths in native order.
///
/// The pattern is a [`GlobReference`](biscuit_file::GlobReference) authored
/// in this document: its prefix (`&`, `^`, `@`, `~`, `./`, bare, …) picks the
/// roots single-file resolution uses for that sigil, and the result merges
/// every root's matches, most local root first, then shallowest, then
/// component-wise. A bare pattern searches the document's folder, then the
/// repository root. `*` stays within one segment and `**` crosses segments;
/// a pattern without a wildcard names one path under each root. No hidden,
/// ignored, or underscore filter applies, so a `&**/…` walk from the
/// repository root also visits build output.
///
/// Directory symlinks are not followed. A file symlink a bare, `./`, or `../`
/// pattern matches whose target leaves the file tree is left out and reported
/// as a [`GLOB_SKIPPED_SYMLINK_CODE`](crate::markdown::compose::ComposeWarning::GLOB_SKIPPED_SYMLINK_CODE)
/// warning. A `null` pattern lists nothing; a pattern that cannot be parsed or
/// rooted is an [`ExpressionError::GlobReference`].
///
/// Inside a schema slot the result holds only the files the slot may read
/// without asking (`permissions.file-read`, or an approval for this run);
/// the others are left out, and nothing is asked about the listed folders.
pub fn find_files_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Array(Vec::new()));
    };
    let glob_error = |source| ExpressionError::GlobReference {
        function: "find_files",
        source: Arc::new(source),
    };
    // A URL keeps its `//`, so the glob reference rejects it as remote.
    let pattern = if is_remote_url(raw) { raw.to_string() } else { normalize_path_arg(raw) };
    let globs = biscuit_file::GlobReference::new([pattern]).map_err(glob_error)?;
    // A slot's gate judges each folder the pattern lists below before it is
    // enumerated; a listing needs no approval of its own, so this refuses
    // only when the gate cannot decide anything (invalid permissions).
    if ctx.slot_gate.is_some() {
        for root in glob_listing_roots(raw, ctx) {
            ctx.authorize_slot_read("find_files", ReadKind::Listing, || {
                Some(crate::markdown::compose::expression::read_gate::ReadLocation::Local(root))
            })?;
        }
    }
    // A file the run's initializer creates first may join the listing, so
    // what is listed now is no verdict.
    if let Some(session) = ctx.passive.as_ref() {
        let file_context = ctx.file_context();
        if let Some(reason) = session.changes_listing(&globs.roots(&file_context), |path| globs.matches(path, &file_context)) {
            return Err(ExpressionError::Unavailable(Box::new(reason)));
        }
    }
    let mut listing = globs.list_files(&ctx.file_context()).map_err(glob_error)?;
    ctx.glob_warnings.record("interpolation", &listing);
    // A slot sees only the files its gate admits without asking; the rest
    // are dropped silently, never prompted for.
    listing.matches.retain(|path| ctx.admits_listed_file("find_files", path));
    // The pattern names no single folder, so the listing is observed by the
    // pattern as written and the matched paths, never added to the read set.
    ctx.data.observe_listing(
        crate::markdown::compose::expression::data::ObservationKind::Glob,
        raw.to_string(),
        listing.matches.iter().map(|path| biscuit_file::to_forward_slash_string(path)).collect(),
    );
    Ok(Value::Array(
        listing
            .matches
            .iter()
            .map(|path| Value::String(biscuit_file::to_forward_slash_string(path)))
            .collect(),
    ))
}

/// The folders `find_files` lists below for the pattern `raw` in `ctx`:
/// what a slot's gate judges for that listing, before it runs and again for
/// its observation (which names the pattern as written). Empty when the
/// pattern cannot be rooted in `ctx`.
pub(crate) fn glob_listing_roots(raw: &str, ctx: &ResolutionContext) -> Vec<PathBuf> {
    let pattern = if is_remote_url(raw) { raw.to_string() } else { normalize_path_arg(raw) };
    biscuit_file::GlobReference::new([pattern]).map(|globs| globs.roots(&ctx.file_context())).unwrap_or_default()
}

/// A value read from another document's frontmatter, with stored literal
/// tokens decoded to the text they hold. The result is expression output, so
/// it is data either way; a malformed token stays raw, as every other reader
/// keeps it, rather than failing the reading expression.
pub(super) fn stored_value(value: &Value) -> Value {
    crate::markdown::literal_token::decode_literal_tokens(value)
        .unwrap_or_else(|_| value.clone())
}

/// `markdown_body_empty(file) -> bool | Error` — body has only whitespace;
/// `null` is `false`.
pub fn markdown_body_empty_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Bool(false));
    };
    let md = load_markdown(raw, ctx, "markdown_body_empty")?;
    Ok(Value::Bool(md.content().trim().is_empty()))
}

/// `markdown_title(file) -> string | null | Error` — frontmatter `title`,
/// else first H1. Multiple H1s: first wins, warning to STDERR.
pub fn markdown_title_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let md = load_markdown(raw, ctx, "markdown_title")?;
    if let Some(Value::String(t)) = md.frontmatter().as_map().get("title").map(stored_value) {
        return Ok(Value::String(t));
    }
    let h1s: Vec<String> = md
        .content()
        .lines()
        .filter_map(|l| l.strip_prefix("# ").map(|t| t.trim().to_string()))
        .collect();
    match h1s.as_slice() {
        [] => Ok(Value::Null),
        [single] => Ok(Value::String(single.clone())),
        [first, ..] => {
            tracing::warn!("markdown_title(): multiple H1 headings in {raw:?}; using the first");
            Ok(Value::String(first.clone()))
        }
    }
}

/// `validate_schema(file)` / `validate_schema(file, obj)` -> bool | Error —
/// whether a document's frontmatter is valid against its declared schema.
///
/// The two-argument form validates the combined page: `obj` merged over the
/// document's frontmatter with the explicit-override merge `::file set=`
/// uses (nested objects merge; supplied values, arrays, and explicit `null`
/// replace). The combined page exists only in memory, so neither the file nor
/// `obj` changes, and an empty `obj` answers exactly as the one-argument form.
/// A page (combined or not) that declares no `$schema` is valid; `null` for
/// `file` passes through.
///
/// ## Errors
///
/// A file that cannot be loaded keeps its file-reference error. A `$schema`
/// target or named-type import that is missing, malformed, or unreadable is
/// an [`ExpressionError::SchemaFileRead`] naming that reference; a schema that
/// reads but cannot be resolved or compiled is an [`ExpressionError::Other`].
/// Both carry the same message. An invalid page is `false`, never an error.
/// In a schema slot, a schema file the slot may not read is
/// [`ExpressionError::SlotReadRefused`], and it is never opened.
pub fn validate_schema_fn(call: &BoundCall<'_>, ctx: &ResolutionContext) -> Result<Value, ExpressionError> {
    let Some(raw) = call.args().text(0) else {
        return Ok(Value::Null);
    };
    let md = load_markdown(raw, ctx, "validate_schema")?;
    let combined = match call.args().object(1) {
        Some(overrides) if !overrides.is_empty() => {
            let base = Value::Object(md.frontmatter().as_map().iter().map(|(k, v)| (k.clone(), v.clone())).collect());
            match crate::markdown::compose::context::effective_state::deep_merge_override(
                &base,
                &Value::Object(overrides.clone()),
            ) {
                Value::Object(merged) => Some(Markdown::with_frontmatter(
                    crate::markdown::Frontmatter::from_map(merged.into_iter().collect()),
                    md.content(),
                )),
                // An object merged over an object is always an object.
                _ => None,
            }
        }
        _ => None,
    };
    let page = combined.as_ref().unwrap_or(&md);
    if !page.frontmatter().as_map().contains_key("$schema") {
        return Ok(Value::Bool(true));
    }
    let schemas = DarkmatterSchemas::new(ctx.file_context());
    // A slot's gate judges each schema file before the resolver opens it.
    let (((validated, refusal), texts), observed) = simplified_schema::resolve::observed::collect(|| {
        simplified_schema::resolve::buffers::recording(|| ctx.gate_schema_reads("validate_schema", || schemas.validate(page)))
    });
    // The schema files the preparation read, imports at any depth included,
    // are dependencies of the call like the page itself, also when a later
    // import fails; an embedded schema reads no file. Each is observed with
    // the hash of the text the resolver read.
    for dependency in &observed.read {
        let identity = crate::markdown::compose::expression::data::DataSourceIdentity::local(dependency);
        let hash = texts
            .iter()
            .find(|(path, _)| crate::markdown::compose::expression::data::DataSourceIdentity::local(path) == identity)
            .map(|(_, text)| biscuit_hash::blake3_hash_bytes(text.as_bytes()));
        ctx.data.record_local(dependency);
        ctx.data.observe_read(&identity, hash);
    }
    if let Some(refusal) = refusal {
        return Err(refusal);
    }
    // A schema file or named-type import the run's initializer creates or
    // changes first decides the verdict only at launch, whether the
    // preparation failed on its absence or read its current bytes.
    if let Some(session) = ctx.passive.as_ref()
        && let Some(reason) = session
            .initializer_changes_among(&observed.read)
            .or_else(|| validated.is_err().then(|| session.created_among(&observed.searched)).flatten())
    {
        return Err(ExpressionError::Unavailable(Box::new(reason)));
    }
    let report = validated.map_err(|e| {
        let message = format!("validate_schema() error for {raw:?}: {e}");
        match unread_schema_file(ctx, e) {
            Some(file) => ExpressionError::SchemaFileRead { message, file: Box::new(file) },
            None => expression_other("validate_schema", message, FunctionFault::new(FunctionRule::SchemaUnusable).with("reference", raw)),
        }
    })?;
    Ok(Value::Bool(report.valid))
}

/// The first schema file `error` reports as unreadable, looking through the
/// referenced-schema and aggregate wrappers a failing import arrives in.
fn unread_schema_file(ctx: &ResolutionContext, error: simplified_schema::SchemaError) -> Option<FileReferenceDiagnostic> {
    match error {
        simplified_schema::SchemaError::ReferencedSchema { source, .. } => unread_schema_file(ctx, *source),
        simplified_schema::SchemaError::Aggregate { errors } => errors.into_iter().find_map(|error| unread_schema_file(ctx, error)),
        other => FileReferenceDiagnostic::from_schema_read("validate_schema", ctx.cwd.clone(), other).ok(),
    }
}


#[cfg(test)]
mod bound_operand_tests {
    //! A bound operand puts only its selected entry to the slot gate, so a
    //! refused or missing entry never leads to a probe of the receiving
    //! document's same-named neighbor.

    use std::sync::Mutex;

    use serde_json::json;

    use super::*;
    use crate::markdown::compose::expression::read_gate::{GateRefusal, ReadGate, ReadLocation, ReadTarget};
    use crate::markdown::compose::{FileValue, FileValueMode, ValuePathSegment};

    #[derive(Debug)]
    struct RecordingGate {
        allow: bool,
        asked: Mutex<Vec<ReadTarget>>,
    }

    impl ReadGate for RecordingGate {
        fn check(&self, target: &ReadTarget) -> Result<(), GateRefusal> {
            self.asked.lock().unwrap().push(target.clone());
            if self.allow { Ok(()) } else { Err(GateRefusal::approval_required()) }
        }

        fn admits_listed(&self, target: &ReadTarget) -> bool {
            self.asked.lock().unwrap().push(target.clone());
            self.allow
        }
    }

    /// A repository-less tree with the receiving document's folder `docs/`
    /// holding `docs/sub/later.md`, and a caller's planned `sub/later.md`
    /// (missing) bound as the operand.
    fn fixture(allow: bool) -> (tempfile::TempDir, ResolutionContext, Arc<RecordingGate>, PathBuf) {
        let dir = tempfile::tempdir().unwrap();
        let root = biscuit_file::canonicalize_simplified(dir.path()).unwrap();
        std::fs::create_dir_all(root.join("docs/sub")).unwrap();
        std::fs::write(root.join("docs/sub/later.md"), "---\ntitle: neighbor\n---\n").unwrap();
        let caller = biscuit_file::FileResolutionContext::new(&root);
        let target = biscuit_file::FileReference::new("sub/later.md").unwrap().plan_local_target(&caller).unwrap();
        let planned = target.path().to_path_buf();
        let file = FileValue::new(
            target,
            caller,
            vec![ValuePathSegment::Key("out".to_string())],
            None,
            FileValueMode::PlannedLazy,
        );
        let gate = Arc::new(RecordingGate { allow, asked: Mutex::new(Vec::new()) });
        let mut ctx = ResolutionContext::new(biscuit_file::FileResolutionContext::new(root.join("docs")));
        ctx.active_file_value = Some(file);
        ctx.slot_gate = Some(gate.clone() as Arc<dyn ReadGate>);
        (dir, ctx, gate, planned)
    }

    fn asked_locations(gate: &RecordingGate) -> Vec<ReadLocation> {
        gate.asked.lock().unwrap().iter().map(|target| target.location.clone()).collect()
    }

    #[test]
    fn file_value_refused_bound_operand_asks_only_for_its_entry() {
        for function in ["file_exists", "relative", "frontmatter", "load_data"] {
            let (_dir, ctx, gate, planned) = fixture(false);
            let result = call_function(function, &[json!("sub/later.md")], Some(&ctx)).expect("registered");
            assert!(
                matches!(result, Err(ExpressionError::SlotReadRefused { .. })),
                "{function}: {result:?}"
            );
            assert_eq!(asked_locations(&gate), vec![ReadLocation::Local(planned)], "{function}");
        }
    }

    #[test]
    fn file_value_allowed_missing_bound_operand_never_reaches_the_neighbor() {
        let (_dir, ctx, gate, planned) = fixture(true);
        let exists = call_function("file_exists", &[json!("sub/later.md")], Some(&ctx)).expect("registered");
        assert_eq!(exists.unwrap(), json!(false));
        let read = call_function("frontmatter", &[json!("sub/later.md")], Some(&ctx)).expect("registered");
        assert!(
            matches!(&read, Err(ExpressionError::FileReference(diagnostic)) if diagnostic.kind == FileRefFailure::NotFound),
            "{read:?}"
        );
        assert!(
            asked_locations(&gate).iter().all(|location| *location == ReadLocation::Local(planned.clone())),
            "{:?}",
            asked_locations(&gate)
        );
        // Without the binding, the same text selects the neighbor.
        let mut unbound = ctx.clone();
        unbound.active_file_value = None;
        unbound.slot_gate = None;
        let exists = call_function("file_exists", &[json!("sub/later.md")], Some(&unbound)).expect("registered");
        assert_eq!(exists.unwrap(), json!(true));
    }

    #[test]
    fn file_value_bound_failure_names_the_authored_reference_and_selecting_directory() {
        let (dir, mut ctx, _gate, _planned) = fixture(true);
        ctx.slot_gate = None;
        let read = call_function("frontmatter", &[json!("spelled/differently.md")], Some(&ctx)).expect("registered");
        let Err(ExpressionError::FileReference(diagnostic)) = read else {
            panic!("{read:?}");
        };
        assert_eq!(diagnostic.reference, "sub/later.md");
        assert_eq!(diagnostic.cwd, biscuit_file::canonicalize_simplified(dir.path()).unwrap());
        assert!(diagnostic.caller.is_none(), "the document supplied it");
    }
}
