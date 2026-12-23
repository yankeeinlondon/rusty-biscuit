//! `blast_radius()`, `get_symbols()`, `find_symbol()`, and
//! `get_public_symbols()`: the repository report and the indexed symbol
//! queries, evaluated in the composing document's own checkout.
//!
//! `blast_radius()` compares the working tree with Git, so it runs only
//! during an effectful composition: a dry run defers it
//! ([`DeferralReason::RepositoryComparison`](crate::markdown::compose::passive::DeferralReason::RepositoryComparison))
//! and a schema slot may not call it. The symbol calls make no Git
//! comparison; they list and read the document's package or area through
//! the request's read gate, and their answers are memoized per request by
//! checkout, scope, and read authority ([`SymbolMemo`]), each use admitting
//! its files again and recording them as that use's observations. In a
//! schema slot the document is the validated one, not the schema file
//! ([`DocumentScope`]).
//!
//! `get_symbols()` and `find_symbol()` promise the declarations as they are
//! now, so a command refreshes their scope, once per request. The names
//! `get_public_symbols()` offers are advisory: a command takes them from the
//! scope's last publication while that is recent enough.
//!
//! An editor evaluation (an editor observation, or a slot whose
//! [`SymbolReading`] is stored-only) never lists or reads a scope: it answers
//! from the last publication, and queues one [`SymbolRefresh`] per scope on
//! the memo for the host to run off the request path ([`DataRuntime::take_symbol_refreshes`]). The reading's
//! generation is part of the memo key, so a host that published a refresh
//! is never served the answer from before it.
//! User contract: `darkmatter/docs/topics/blast-radius-report.md`.

use std::collections::HashMap;
use std::ffi::OsString;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use serde_json::Value;
use sniff::filesystem::git::ChangedBase;
use tree_hugger::blast_radius::{LocalProbe, LocalReadObserver, LocalReadOutcome};
use tree_hugger::cache::SymbolCache;

use super::{BoundCall, FunctionBinding, ReadKind, ResolutionContext, SlotClass};
use crate::blast_radius::symbols::{
    AnalysisPolicy, FileSelection, IndexUnavailableReason, IndexedDeclaration, InvalidQueryReason, NameQuery,
    ScopeIndex, SymbolIndex, SymbolQueryError, SymbolReading, SymbolRefresh, SymbolRefreshKey, matching_records,
    public_names,
};
use crate::blast_radius::{BlastRadiusError, BlastRadiusOptions, BlastRadiusRequest, InProcessProvider, blast_radius_with};
use crate::markdown::compose::expression::ExpressionError;
use crate::markdown::compose::expression::call_binding::CallBindingError;
use crate::markdown::compose::expression::data::{DataRuntime, DataSourceIdentity, Observation, ObservationKind};
use crate::markdown::compose::expression::fault::{FunctionFault, FunctionRule};
use crate::markdown::compose::expression::read_gate::{ReadGate, ReadLocation, ReadTarget};

/// The repository comparison's canonical name.
pub(crate) const BLAST_RADIUS: &str = "blast_radius";

pub(super) const BINDINGS: &[FunctionBinding] = &[
    FunctionBinding::context(BLAST_RADIUS, &[], blast_radius_fn).slot(SlotClass::Rejected),
    FunctionBinding::context("get_symbols", &[], get_symbols_fn)
        .reads(ReadKind::Listing)
        .refining_binding_errors(refine_query_binding),
    FunctionBinding::context("find_symbol", &[], find_symbol_fn)
        .reads(ReadKind::Listing)
        .refining_binding_errors(refine_query_binding),
    FunctionBinding::context("get_public_symbols", &[], get_public_symbols_fn).reads(ReadKind::Listing),
];

/// The variable that selects Tree Hugger's database, read from the request's
/// captured environment.
const DATABASE_VARIABLE: &str = "TREE_HUGGER_DB";

// ── blast_radius() ───────────────────────────────────────────────────

fn blast_radius_fn(call: &BoundCall<'_>, context: &ResolutionContext) -> Result<Value, ExpressionError> {
    let options = report_options(call.args().get(0))?;
    let Some(checkout) = checkout(context) else {
        return Err(report_error(&BlastRadiusError::NoCheckout { path: context.cwd.clone() }));
    };
    let request = BlastRadiusRequest { checkout, relative_roots_from: context.cwd.clone(), options };
    let observer: Arc<dyn LocalReadObserver + Send> = Arc::new(ContextReads::new(BLAST_RADIUS, context, true));
    // A cache that cannot be located leaves the report uncached, which
    // searches exactly as much.
    let provider = match symbol_cache(context) {
        Ok(cache) => InProcessProvider::default().with_cache(cache),
        Err(_) => InProcessProvider::uncached(),
    }
    .with_observer(observer);
    let report = blast_radius_with(&provider, &request).map_err(|error| report_error(&error))?;
    serde_json::to_value(&report).map_err(|error| {
        ExpressionError::failed(
            BLAST_RADIUS,
            format!("the report did not serialize: {error}"),
            FunctionFault::new(FunctionRule::InternalDefect).with("defect", "argument_unbound"),
        )
    })
}

/// The report options an optional `{ base, depth, document_roots }` object
/// names. The catalog type has already refused an unknown key, a wrong
/// type, an empty base, and a depth that is not a whole number of at least
/// 1; an explicit `null` (which an optional property admits) is refused
/// here.
fn report_options(argument: Option<&Value>) -> Result<BlastRadiusOptions, ExpressionError> {
    let mut options = BlastRadiusOptions::default();
    let Some(Value::Object(object)) = argument else {
        return Ok(options);
    };
    let wrong = |key: &str, expected: &'static str| {
        ExpressionError::violated(
            BLAST_RADIUS,
            format!("option `{key}` must be {expected}, not null"),
            FunctionFault::new(FunctionRule::WrongType)
                .with("parameter", format!("options.{key}"))
                .with("expected_type", expected),
        )
    };
    for (key, value) in object {
        match (key.as_str(), value) {
            ("base", Value::String(base)) => options.base = ChangedBase::from_token(base),
            ("base", _) => return Err(wrong("base", "string")),
            ("depth", Value::Number(number)) => {
                let depth = number.as_u64().or_else(|| number.as_f64().map(|float| float as u64));
                options.depth = depth
                    .and_then(|depth| usize::try_from(depth).ok())
                    .and_then(NonZeroUsize::new)
                    .ok_or_else(|| wrong("depth", "number(integer; min(1))"))?;
            }
            ("depth", _) => return Err(wrong("depth", "number(integer; min(1))")),
            ("document_roots", Value::Array(roots)) => {
                let roots = roots.iter().map(|root| root.as_str().map(str::to_owned)).collect::<Option<Vec<_>>>();
                options.document_roots = Some(roots.ok_or_else(|| wrong("document_roots", "string[]"))?);
            }
            ("document_roots", _) => return Err(wrong("document_roots", "string[]")),
            (other, _) => {
                return Err(ExpressionError::violated(
                    BLAST_RADIUS,
                    format!("unknown option `{other}`"),
                    FunctionFault::new(FunctionRule::UnknownOption).with("parameter", format!("options.{other}")),
                ));
            }
        }
    }
    Ok(options)
}

/// A fatal report error as its registered `blast-radius/*` failure.
fn report_error(error: &BlastRadiusError) -> ExpressionError {
    ExpressionError::BlastRadius {
        function: BLAST_RADIUS,
        code: error.code(),
        detail: Box::new(crate::blast_radius::error_detail(error)),
        message: error.to_string(),
    }
}

// ── Symbol calls ─────────────────────────────────────────────────────

fn get_symbols_fn(call: &BoundCall<'_>, context: &ResolutionContext) -> Result<Value, ExpressionError> {
    let records = symbol_records("get_symbols", call, context)?;
    Ok(serde_json::to_value(records).unwrap_or_default())
}

fn find_symbol_fn(call: &BoundCall<'_>, context: &ResolutionContext) -> Result<Value, ExpressionError> {
    let records = symbol_records("find_symbol", call, context)?;
    Ok(records.into_iter().next().map_or(Value::Null, |record| serde_json::to_value(record).unwrap_or_default()))
}

fn get_public_symbols_fn(_: &BoundCall<'_>, context: &ResolutionContext) -> Result<Value, ExpressionError> {
    const FUNCTION: &str = "get_public_symbols";
    let scope = DocumentScope::for_call(context);
    let Some(checkout) = &scope.checkout else { return Ok(Value::Array(Vec::new())) };
    // A package's names must also be unique in its area, where an authored
    // `blast-radius` entry resolves them; the area's index serves both.
    let (indexed, package) = match (&scope.area, &scope.package) {
        (Some(area), package) => (area.clone(), package.clone()),
        (None, Some(package)) => (package.clone(), None),
        (None, None) => return Ok(Value::Array(Vec::new())),
    };
    let served = serve(FUNCTION, context, checkout, &FileSelection::Directory(indexed), Need::Advisory)?;
    let all: Vec<&IndexedDeclaration> = served.declarations().collect();
    let names = match package {
        Some(package) => {
            let in_package: Vec<&IndexedDeclaration> =
                all.iter().copied().filter(|declaration| within(&package, declaration.path())).collect();
            public_names(&in_package, Some(&all))
        }
        None => public_names(&all, None),
    };
    Ok(Value::Array(names.into_iter().map(Value::String).collect()))
}

/// The records a `get_symbols`-style call's query selects, in report order.
fn symbol_records(
    function: &'static str,
    call: &BoundCall<'_>,
    context: &ResolutionContext,
) -> Result<Vec<crate::blast_radius::SymbolRecord>, ExpressionError> {
    let text = query_text(call.args().get(0))
        .map_err(|(query, reason)| symbol_error(function, &SymbolQueryError::InvalidQuery { query, reason }))?;
    let query = NameQuery::parse(&text).map_err(|error| symbol_error(function, &error))?;
    let (checkout, selection) = match &query.paths {
        // A path glob is relative to the file that wrote it, so it searches
        // that file's checkout, also in a schema slot.
        Some(pattern) => {
            let Some(checkout) = checkout(context) else { return Ok(Vec::new()) };
            (checkout, FileSelection::Glob { pattern: pattern.clone(), document: context.cwd.clone() })
        }
        None => {
            let scope = DocumentScope::for_call(context);
            match (scope.checkout, scope.package.or(scope.area)) {
                (Some(checkout), Some(directory)) => (checkout, FileSelection::Directory(directory)),
                // Outside a package and an area a name alone matches nothing.
                _ => return Ok(Vec::new()),
            }
        }
    };
    let served = serve(function, context, &checkout, &selection, Need::Current)?;
    Ok(matching_records(served.declarations(), &query))
}

/// The query text of a bound `query` argument: the text itself, or the
/// `name` of a `{ name }` object.
fn query_text(argument: Option<&Value>) -> Result<String, (String, InvalidQueryReason)> {
    match argument {
        Some(Value::String(text)) => Ok(text.clone()),
        Some(Value::Object(object)) => {
            let written = || Value::Object(object.clone()).to_string();
            if object.keys().any(|key| key != "name") {
                return Err((written(), InvalidQueryReason::UnknownKey));
            }
            match object.get("name") {
                Some(Value::String(name)) => Ok(name.clone()),
                None | Some(Value::Null) => Err((written(), InvalidQueryReason::MissingName)),
                Some(_) => Err((written(), InvalidQueryReason::NotAQuery)),
            }
        }
        Some(other) => Err((other.to_string(), InvalidQueryReason::NotAQuery)),
        None => Err((String::new(), InvalidQueryReason::Empty)),
    }
}

/// A query argument the catalog type refused, as the invalid query it is;
/// an arity failure keeps the binder's own error.
fn refine_query_binding(error: &CallBindingError, args: &[Value]) -> Option<ExpressionError> {
    let [argument] = args else { return None };
    let function = match error.function() {
        "find_symbol" => "find_symbol",
        _ => "get_symbols",
    };
    let (query, reason) = match query_text(Some(argument)) {
        Err(refused) => refused,
        Ok(text) => {
            let reason = if text.trim().is_empty() { InvalidQueryReason::Empty } else { InvalidQueryReason::NotAQuery };
            let written = if argument.is_string() { text } else { argument.to_string() };
            (written, reason)
        }
    };
    Some(symbol_error(function, &SymbolQueryError::InvalidQuery { query, reason }))
}

fn symbol_error(function: &'static str, error: &SymbolQueryError) -> ExpressionError {
    ExpressionError::BlastRadius {
        function,
        code: error.code(),
        detail: Box::new(crate::blast_radius::symbol_error_detail(error)),
        message: error.to_string(),
    }
}

/// The scope a name-only symbol query searches: the admitted checkout of the
/// composing or validated document, and its nearest package and package
/// area as directories relative to that checkout (`None` outside one).
///
/// A schema slot evaluates in its defining schema file's context, so the
/// slot session decides the scope from the validated document and hands it
/// to the evaluation ([`ResolutionContext::document_scope`]); everywhere else
/// it is the evaluating document's own. It is part of a slot resolution's
/// key, so documents in different scopes never share a resolved template.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub(crate) struct DocumentScope {
    pub(crate) checkout: Option<PathBuf>,
    pub(crate) package: Option<String>,
    pub(crate) area: Option<String>,
}

impl DocumentScope {
    /// The scope of the document `document` is the context of: its own
    /// repository root (another checkout's, for a document admitted from
    /// one), else `repository`; never the process directory.
    pub(crate) fn of_document(document: &biscuit_file::FileResolutionContext, repository: Option<&Path>) -> Self {
        let Some(checkout) = document.repository_root().or(repository).map(Path::to_path_buf) else {
            return Self::default();
        };
        let relative = |root: Option<&Path>| {
            let root = root?;
            let components = biscuit_file::PathIdentity::new(root).strip_prefix(&biscuit_file::PathIdentity::new(&checkout))?.to_vec();
            let names = components.iter().map(|name| name.to_str()).collect::<Option<Vec<_>>>()?;
            Some(names.join("/"))
        };
        let (package, area) = (relative(document.package_root()), relative(document.package_area()));
        Self { checkout: Some(checkout), package, area }
    }

    /// The scope a call in `context` searches: the one a slot session bound,
    /// else the evaluating document's.
    fn for_call(context: &ResolutionContext) -> Self {
        match &context.document_scope {
            Some(scope) => scope.as_ref().clone(),
            None => Self::of_document(&context.file_context(), context.repository_root.as_deref()),
        }
    }
}

fn within(scope: &str, path: &str) -> bool {
    scope.is_empty() || path.starts_with(&format!("{scope}/"))
}

/// The admitted checkout the composing document belongs to: its own
/// context's repository root (another checkout's, for a document admitted
/// from one), never the process directory.
fn checkout(context: &ResolutionContext) -> Option<PathBuf> {
    context.file_context().repository_root().map(Path::to_path_buf).or_else(|| context.repository_root.clone())
}

/// The request's Tree Hugger database: `TREE_HUGGER_DB` from the captured
/// environment (relative to the launch directory), else `.tree-hugger.db`
/// in the captured home.
fn symbol_database(context: &ResolutionContext) -> Result<PathBuf, SymbolQueryError> {
    let captured = &context.file_resolution_context;
    let variable = captured.env().get(DATABASE_VARIABLE).map(OsString::from);
    tree_hugger::cache::database::configured_db_path_from(variable, Some(captured.request_cwd()), captured.home_dir())
        .map_err(|_| SymbolQueryError::IndexUnavailable { reason: IndexUnavailableReason::NoDatabasePath })
}

/// The request's Tree Hugger cache ([`symbol_database`]), opened once per
/// request.
fn symbol_cache(context: &ResolutionContext) -> Result<Arc<SymbolCache>, SymbolQueryError> {
    Ok(context.data.symbol_memo().cache_at(symbol_database(context)?))
}

/// How a symbol call in `context` reads the index: as its evaluation was
/// told, and from the last publication alone in an editor observation, which
/// never waits on a capture.
fn reading(context: &ResolutionContext) -> SymbolReading {
    match context.editor {
        Some(_) => SymbolReading { policy: AnalysisPolicy::StoredOnly, ..context.symbol_reading },
        None => context.symbol_reading,
    }
}

/// The declarations one use of a memoized index may see.
struct Served {
    index: Arc<ScopeIndex>,
    admitted: Vec<usize>,
}

impl Served {
    fn declarations(&self) -> impl Iterator<Item = &IndexedDeclaration> {
        self.admitted.iter().flat_map(|&file| self.index.files[file].declarations.iter())
    }
}

/// What a call needs from a scope's declarations when it may refresh them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Need {
    /// The declarations as the files hold them now.
    Current,
    /// A recent publication will do.
    Advisory,
}

/// The index of `selection`, computed once per request for this read
/// authority, admitted again for this use, with every listing, probe, and
/// file the use may see recorded as its observations.
fn serve(
    function: &'static str,
    context: &ResolutionContext,
    checkout: &Path,
    selection: &FileSelection,
    need: Need,
) -> Result<Served, ExpressionError> {
    let database = symbol_database(context).map_err(|error| symbol_error(function, &error))?;
    let memo = context.data.symbol_memo();
    let reading = reading(context);
    let slot = memo.scope(ScopeKey {
        checkout: checkout.to_path_buf(),
        selection: selection.clone(),
        authority: authority(context),
        reading,
        generation: context.data.memo_generation(),
    });
    let reads = ContextReads::new(function, context, false);
    let gated = context.slot_gate.is_some();
    let symbols = SymbolIndex::new(checkout, Some(memo.cache_at(database.clone())), gated);
    let index = match reading.policy {
        AnalysisPolicy::StoredOnly => slot.published(|| {
            let published = symbols.published(selection, &reads)?;
            // Every answer asks for the scope to be verified, since nothing
            // here can tell whether its files changed. A scope none of whose
            // roots may be listed has nothing to verify.
            if published.index.listings.iter().any(|(root, _)| reads.admit(root, LocalProbe::Listing)) {
                let key = SymbolRefreshKey { checkout: checkout.to_path_buf(), selection: selection.clone(), database };
                memo.request_refresh(SymbolRefresh::new(key, Arc::new(reads.gate.clone()), gated));
            }
            Ok(Some(published.index))
        }),
        AnalysisPolicy::AnalyzeMissing => {
            let recent = match need {
                // What this request captured already is newer than any
                // publication it could read.
                Need::Advisory if !slot.is_current() => slot.published(|| {
                    let published = symbols.published(selection, &reads)?;
                    Ok(published.fresh.then_some(published.index))
                }),
                _ => Ok(None),
            };
            match recent {
                Ok(None) => slot
                    .current(|| Ok(symbols.refresh(selection, &reads, &AtomicBool::new(false))?.index))
                    .map(Some),
                recent => recent,
            }
        }
    }
    .map_err(|error| symbol_error(function, &error))?
    .unwrap_or_default();
    // A memoized answer is served only as far as this use may read it now.
    let data = &context.data;
    for (directory, names) in &index.listings {
        if reads.admit(directory, LocalProbe::Listing) {
            data.observe(match names {
                Some(names) => Observation::listing(ObservationKind::Listing, entry(directory), names.clone()),
                None => Observation { entry: entry(directory), kind: ObservationKind::Listing, hash: None },
            });
        }
    }
    for (path, exists) in &index.probes {
        if reads.admit(path, LocalProbe::Path) {
            data.observe_existence(path, *exists);
        }
    }
    let mut admitted = Vec::new();
    for (position, file) in index.files.iter().enumerate() {
        if reads.admit(&file.path, LocalProbe::Path) {
            let kind = if file.hash.is_some() { ObservationKind::File } else { ObservationKind::Indexed };
            data.observe(Observation { entry: entry(&file.path), kind, hash: file.hash });
            admitted.push(position);
        }
    }
    Ok(Served { index, admitted })
}

fn entry(path: &Path) -> String {
    DataSourceIdentity::local(path).read_set_entry()
}

/// Which read authority an evaluation reads under: what its slot gate says
/// decides its answers (so every slot one command resolves under the same
/// grants, judged from the same file, shares one index), else the gate
/// itself, or `0` for a composition, which has none.
fn authority(context: &ResolutionContext) -> u64 {
    context
        .slot_gate
        .as_ref()
        .map_or(0, |gate| gate.authority().unwrap_or_else(|| Arc::as_ptr(gate).cast::<()>() as usize as u64))
}

// ── Reads ────────────────────────────────────────────────────────────

/// The request's read policy as a Tree Hugger read observer: every probe and
/// listing is put to the slot gate first (when the evaluation has one; a
/// composition admits every read), and with `record` each outcome is an
/// observation on the request's runtime.
struct ContextReads {
    gate: GateReads,
    data: DataRuntime,
    record: bool,
}

impl ContextReads {
    fn new(function: &'static str, context: &ResolutionContext, record: bool) -> Self {
        Self { gate: GateReads { function, gate: context.slot_gate.clone() }, data: context.data.clone(), record }
    }
}

/// The admission half of [`ContextReads`], which a [`SymbolRefresh`] keeps
/// so the background analysis reads exactly what the query could.
#[derive(Clone)]
struct GateReads {
    function: &'static str,
    gate: Option<Arc<dyn ReadGate>>,
}

impl GateReads {
    fn target(&self, kind: ReadKind, path: &Path) -> ReadTarget {
        ReadTarget {
            function: self.function.to_owned(),
            kind,
            location: ReadLocation::Local(path.to_path_buf()),
            observed_hash: None,
        }
    }
}

impl LocalReadObserver for GateReads {
    fn admit(&self, path: &Path, probe: LocalProbe) -> bool {
        let Some(gate) = &self.gate else { return true };
        match probe {
            // A listing needs no approval of its own; each file it returns
            // is admitted only when the gate allows it without asking.
            LocalProbe::Listing => gate.check(&self.target(ReadKind::Listing, path)).is_ok(),
            LocalProbe::Path => gate.admits_listed(&self.target(ReadKind::Content, path)),
            _ => false,
        }
    }
}

impl LocalReadObserver for ContextReads {
    fn admit(&self, path: &Path, probe: LocalProbe) -> bool {
        self.gate.admit(path, probe)
    }

    fn observe(&self, path: &Path, outcome: LocalReadOutcome<'_>) {
        if !self.record {
            return;
        }
        let entry = entry(path);
        match outcome {
            LocalReadOutcome::Read { .. } => self.data.observe(Observation { entry, kind: ObservationKind::File, hash: None }),
            LocalReadOutcome::Missing => self.data.observe_existence(path, false),
            LocalReadOutcome::Listed { .. } => {
                self.data.observe(Observation { entry, kind: ObservationKind::Listing, hash: None });
            }
            LocalReadOutcome::Failed { .. } => self.data.observe(Observation { entry, kind: ObservationKind::File, hash: None }),
            _ => {}
        }
    }
}

// ── Request-local memo ───────────────────────────────────────────────

/// What a memoized scope index is keyed by: the admitted checkout, the
/// files selected (the document's scope), the read authority, the reading
/// (policy and published index generation), and the runtime's memo
/// generation, which a command that ran advances.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct ScopeKey {
    checkout: PathBuf,
    selection: FileSelection,
    authority: u64,
    reading: SymbolReading,
    generation: u64,
}

type ScopeAnswer<T> = OnceLock<Result<T, SymbolQueryError>>;

/// One scope's answers within a request, each computed by its first caller
/// while every concurrent caller waits.
#[derive(Default)]
struct ScopeSlot {
    /// What this request's refresh captured.
    current: ScopeAnswer<Arc<ScopeIndex>>,
    /// The last publication's answer; `None` when it may not stand in for a
    /// refresh.
    published: ScopeAnswer<Option<Arc<ScopeIndex>>>,
}

impl ScopeSlot {
    fn is_current(&self) -> bool {
        self.current.get().is_some()
    }

    fn current(
        &self,
        refresh: impl FnOnce() -> Result<ScopeIndex, SymbolQueryError>,
    ) -> Result<Arc<ScopeIndex>, SymbolQueryError> {
        self.current.get_or_init(|| refresh().map(Arc::new)).clone()
    }

    fn published(
        &self,
        read: impl FnOnce() -> Result<Option<ScopeIndex>, SymbolQueryError>,
    ) -> Result<Option<Arc<ScopeIndex>>, SymbolQueryError> {
        self.published.get_or_init(|| read().map(|index| index.map(Arc::new))).clone()
    }
}

/// The symbol calls' request-local state, held by the request's
/// [`DataRuntime`]: one opened cache per database path, one [`ScopeSlot`] per
/// [`ScopeKey`], and the refreshes stored-only answers asked for.
#[derive(Default)]
pub(crate) struct SymbolMemo {
    caches: Mutex<HashMap<PathBuf, Arc<SymbolCache>>>,
    scopes: Mutex<HashMap<ScopeKey, Arc<ScopeSlot>>>,
    refreshes: Mutex<Vec<SymbolRefresh>>,
}

impl SymbolMemo {
    fn request_refresh(&self, refresh: SymbolRefresh) {
        let mut refreshes = self.refreshes.lock().unwrap_or_else(PoisonError::into_inner);
        if !refreshes.iter().any(|known| known.key() == refresh.key()) {
            refreshes.push(refresh);
        }
    }

    /// The refreshes requested since the last call, each key once.
    pub(crate) fn take_refreshes(&self) -> Vec<SymbolRefresh> {
        std::mem::take(&mut *self.refreshes.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn cache_at(&self, path: PathBuf) -> Arc<SymbolCache> {
        let mut caches = self.caches.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(caches.entry(path.clone()).or_insert_with(|| Arc::new(SymbolCache::open(path))))
    }

    fn scope(&self, key: ScopeKey) -> Arc<ScopeSlot> {
        let mut scopes = self.scopes.lock().unwrap_or_else(PoisonError::into_inner);
        Arc::clone(scopes.entry(key).or_default())
    }

    /// How many scopes were answered (each key once).
    #[cfg(test)]
    pub(crate) fn computed(&self) -> usize {
        let scopes = self.scopes.lock().unwrap_or_else(PoisonError::into_inner);
        scopes.values().filter(|slot| slot.current.get().is_some() || slot.published.get().is_some()).count()
    }
}

#[cfg(test)]
#[path = "blast_radius_tests.rs"]
mod tests;
