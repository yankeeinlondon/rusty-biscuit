//! Symbol-index refreshes off the request path: which scopes the open
//! documents ask about, whether each scope's publication is known to match
//! its files, and the worker that verifies one.
//!
//! The editor never lists a folder or reads a source file to answer a
//! request. A slot or a property observation that calls `get_symbols`,
//! `find_symbol`, or `get_public_symbols` answers from the scope's last
//! publication ([`SymbolReading::stored_only`](darkmatter::blast_radius::SymbolReading::stored_only);
//! `[]` when there is none) and asks for a [`SymbolRefresh`], since the answer
//! itself cannot tell whether the files changed. [`SymbolRefreshes`] can: a
//! scope is captured when a document first asks about it, and again only when
//! one of its files changed.
//!
//! ```text
//!                 first request               finished
//! (unknown) ───────────────────▶ Running ───────────────▶ Verified
//!                                 ▲  │ ▲                     │ │
//!              request, change    │  │ └─────────────────────┘ │ request: nothing to do
//!                                 │  │    a file below its     │
//!                                 │  ▼    roots changed, or a  ▼
//!                              Unverified reader of refused files asked
//!                               (failed or canceled)
//! ```
//!
//! - A change while a scope is running is remembered and runs it once more
//!   when it finishes, so a burst of changes costs at most one running and
//!   one further refresh.
//! - A failed or canceled refresh is not repeated by itself: the next request
//!   or change tries again.
//! - Each document's latest refresh is kept with the scope (its *claim*), so
//!   a change is verified without resolving any document again. Documents can
//!   have different read permissions: files refused to one claim's refresh are
//!   captured by the refresh of another claim that admits them.
//! - A claim goes when its document closes or stops asking, and a scope with
//!   no claim is dropped. A permission change drops every scope
//!   ([`SymbolRefreshes::clear`]): the refreshes kept would read under
//!   permissions that no longer hold.
//!
//! A refresh announces its result only when it changed what an answer may
//! hold ([`RefreshOutcome::published`]): then the slot store's symbol
//! generation advances (it is part of every editor resolution key, so no
//! answer computed before is served after) and every entry whose resolution
//! listed one of the scope's roots goes stale, so its document resolves again
//! from the new publication. Until then requests keep serving the last
//! installed snapshot.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crossbeam_channel::{Receiver, Sender};
use darkmatter::blast_radius::{RefreshOutcome, SymbolQueryError, SymbolRefresh, SymbolRefreshKey, is_symbol_input};
use simplified_schema::resolve::buffers::SourceBuffers;

/// What the scheduling needs to know of a [`SymbolRefresh`].
pub(crate) trait Refresh: Clone {
    fn key(&self) -> &SymbolRefreshKey;
    fn roots(&self) -> Vec<PathBuf>;
    fn admits_any(&self, refused: &[PathBuf]) -> bool;
}

impl Refresh for SymbolRefresh {
    fn key(&self) -> &SymbolRefreshKey {
        SymbolRefresh::key(self)
    }

    fn roots(&self) -> Vec<PathBuf> {
        SymbolRefresh::roots(self)
    }

    fn admits_any(&self, refused: &[PathBuf]) -> bool {
        SymbolRefresh::admits_any(self, refused)
    }
}

/// One queued refresh.
pub(crate) struct SymbolJob<R = SymbolRefresh> {
    pub refresh: R,
    pub id: u64,
    pub cancel: Arc<AtomicBool>,
}

/// A finished refresh, handed to the dispatch thread.
pub(crate) struct SymbolJobResult {
    pub key: SymbolRefreshKey,
    pub id: u64,
    pub outcome: Result<RefreshOutcome, SymbolQueryError>,
}

/// Which part of a document's resolution asked. The two are resolved by
/// different jobs, so each replaces only its own requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Part {
    Slots,
    Properties,
}

type Claim = (PathBuf, Part);

enum Phase {
    /// Never captured, or the last attempt failed or was canceled.
    Unverified,
    /// Queued or running. `again` when a file changed meanwhile.
    Running { id: u64, cancel: Arc<AtomicBool>, again: bool },
    /// No reported change since the last capture.
    Verified,
}

struct Scope<R> {
    /// In [`SourceBuffers::key`] form.
    roots: Vec<PathBuf>,
    phase: Phase,
    /// What every capture since the last change was refused; `None` before
    /// the first one finished.
    refused: Option<Vec<PathBuf>>,
    /// Who asks about the scope, with the refresh each asked for last; `None`
    /// once something the document's resolution read changed, its read
    /// permissions possibly among it, until it asks again.
    claims: BTreeMap<Claim, Option<R>>,
}

struct Inner<R> {
    scopes: HashMap<SymbolRefreshKey, Scope<R>>,
    demands: Vec<SymbolJob<R>>,
    last_id: u64,
}

impl<R: Refresh> Inner<R> {
    fn start(&mut self, key: &SymbolRefreshKey, refresh: R) {
        let Some(scope) = self.scopes.get_mut(key) else { return };
        self.last_id += 1;
        let cancel = Arc::new(AtomicBool::new(false));
        scope.phase = Phase::Running { id: self.last_id, cancel: Arc::clone(&cancel), again: false };
        self.demands.push(SymbolJob { refresh, id: self.last_id, cancel });
    }

    /// Captures a changed scope again, or leaves that to the next request
    /// when no claim holds a refresh that may still run.
    fn restart(&mut self, key: &SymbolRefreshKey) {
        let Some(scope) = self.scopes.get_mut(key) else { return };
        scope.refused = None;
        scope.phase = Phase::Unverified;
        if let Some(refresh) = scope.claims.values().flatten().next().cloned() {
            self.start(key, refresh);
        }
    }

    /// Withdraws the claims `released` names, and drops each scope that
    /// leaves without one.
    fn release(&mut self, released: impl Fn(&SymbolRefreshKey, &Claim) -> bool) {
        self.scopes.retain(|key, scope| {
            scope.claims.retain(|claim, _| !released(key, claim));
            let claimed = !scope.claims.is_empty();
            if !claimed {
                scope.phase.cancel();
            }
            claimed
        });
        self.demands.retain(|job| !job.cancel.load(Ordering::Acquire));
    }

    fn changed(&mut self, concerns: impl Fn(&SymbolRefreshKey, &Scope<R>) -> bool) {
        let mut restarted = Vec::new();
        for (key, scope) in &mut self.scopes {
            if !concerns(key, scope) {
                continue;
            }
            match &mut scope.phase {
                // One still waiting to be dispatched will see the change.
                Phase::Running { id, again, .. } => *again = !self.demands.iter().any(|job| job.id == *id),
                Phase::Unverified | Phase::Verified => restarted.push(key.clone()),
            }
        }
        for key in restarted {
            self.restart(&key);
        }
    }
}

impl Phase {
    fn cancel(&self) {
        if let Self::Running { cancel, .. } = self {
            cancel.store(true, Ordering::Release);
        }
    }
}

/// The scopes the open documents ask about, by refresh key.
pub(crate) struct SymbolRefreshes<R: Refresh = SymbolRefresh> {
    inner: Mutex<Inner<R>>,
}

impl<R: Refresh> Default for SymbolRefreshes<R> {
    fn default() -> Self {
        Self { inner: Mutex::new(Inner { scopes: HashMap::new(), demands: Vec::new(), last_id: 0 }) }
    }
}

/// The server stopped: a refresh still running stops too.
impl<R: Refresh> Drop for SymbolRefreshes<R> {
    fn drop(&mut self) {
        self.clear();
    }
}

impl<R: Refresh> SymbolRefreshes<R> {
    fn inner(&self) -> MutexGuard<'_, Inner<R>> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Records what `part` of `document`'s resolution asked for, queuing a
    /// refresh of each scope that is not verified for it. With `complete`,
    /// the document no longer asks about any other scope.
    pub(crate) fn request(&self, document: &Path, part: Part, refreshes: Vec<R>, complete: bool) {
        let mut inner = self.inner();
        let claim = (document.to_path_buf(), part);
        if complete {
            inner.release(|key, held| *held == claim && !refreshes.iter().any(|refresh| refresh.key() == key));
        }
        for refresh in refreshes {
            let key = refresh.key().clone();
            let scope = inner.scopes.entry(key.clone()).or_insert_with(|| Scope {
                roots: refresh.roots().iter().map(|root| SourceBuffers::key(root)).collect(),
                phase: Phase::Unverified,
                refused: None,
                claims: BTreeMap::new(),
            });
            let held = scope.claims.insert(claim.clone(), Some(refresh.clone())).flatten().is_some();
            let wanted = match &scope.phase {
                Phase::Unverified => true,
                // What a running capture is refused is judged when it finishes.
                Phase::Running { .. } => false,
                // A claim held since has been judged already; judging it at
                // every keystroke could probe thousands of refused files.
                Phase::Verified => !held && refresh.admits_any(scope.refused.as_deref().unwrap_or_default()),
            };
            if wanted {
                inner.start(&key, refresh);
            }
        }
    }

    /// Verifies every scope a change at one of `paths` can affect: a source
    /// file, a `Cargo.toml`, a `.gitignore`, or a directory below its roots
    /// (or holding them). A path that is gone and is none of those may have
    /// been a directory.
    pub(crate) fn source_changed(&self, paths: &[PathBuf]) {
        let mut inner = self.inner();
        if inner.scopes.is_empty() {
            return;
        }
        let paths: Vec<PathBuf> = paths
            .iter()
            .filter(|path| !crate::workspace::watch::is_git_metadata(path))
            .filter(|path| is_symbol_input(path) || path.is_dir() || !path.exists())
            .map(|path| SourceBuffers::key(path))
            .collect();
        inner.changed(|_, scope| {
            paths.iter().any(|path| scope.roots.iter().any(|root| path.starts_with(root) || root.starts_with(path)))
        });
    }

    /// A file was saved in a client that reports no file changes: a save is
    /// then the only moment to look for changes other programs made, so every
    /// scope of the checkout holding `path` is verified.
    pub(crate) fn saved_unwatched(&self, path: &Path) {
        let path = SourceBuffers::key(path);
        self.inner().changed(|key, _| path.starts_with(SourceBuffers::key(&key.checkout)));
    }

    /// Something the resolutions of `documents` read changed, which may have
    /// been their read permissions: the refreshes they asked for are not run
    /// again. Each document asks anew when it resolves again.
    pub(crate) fn documents_stale(&self, documents: &[PathBuf]) {
        if documents.is_empty() {
            return;
        }
        for scope in self.inner().scopes.values_mut() {
            for ((document, _), refresh) in &mut scope.claims {
                if documents.contains(document) {
                    *refresh = None;
                }
            }
        }
    }

    /// Withdraws a closed document's requests.
    pub(crate) fn forget(&self, document: &Path) {
        self.inner().release(|_, (claimed, _)| claimed == document);
    }

    /// Drops every scope, canceling what is queued or running.
    pub(crate) fn clear(&self) {
        self.inner().release(|_, _| true);
    }

    /// The folders whose source files decide the scopes asked about.
    pub(crate) fn roots(&self) -> BTreeSet<PathBuf> {
        self.inner().scopes.values().flat_map(|scope| scope.roots.iter().cloned()).collect()
    }

    /// The refreshes queued since the last call, in order.
    pub(crate) fn take_demands(&self) -> Vec<SymbolJob<R>> {
        std::mem::take(&mut self.inner().demands)
    }

    /// Retires a finished refresh, and queues another of its scope when a
    /// file changed meanwhile or a claim admits files it was refused.
    ///
    /// ## Returns
    ///
    /// The scope's roots when an answer from its publication may now differ,
    /// even if the scope was dropped meanwhile: the publication is stored
    /// either way. `None` otherwise.
    pub(crate) fn finish(&self, result: SymbolJobResult) -> Option<Vec<PathBuf>> {
        let SymbolJobResult { key, id, outcome } = result;
        let outcome = match outcome {
            Ok(outcome) => Some(outcome),
            Err(error) => {
                tracing::debug!(%error, checkout = %key.checkout.display(), "symbol refresh failed");
                None
            }
        };
        let mut inner = self.inner();
        if let Some(scope) = inner.scopes.get_mut(&key)
            && let Phase::Running { id: running, again, .. } = scope.phase
            && running == id
        {
            match &outcome {
                _ if again => inner.restart(&key),
                Some(outcome) if !outcome.canceled && !outcome.unstored => {
                    let refused = match scope.refused.take() {
                        Some(earlier) => refused_by_both(&earlier, &outcome.refused),
                        None => outcome.refused.clone(),
                    };
                    let next = scope.claims.values().flatten().find(|refresh| refresh.admits_any(&refused)).cloned();
                    scope.refused = Some(refused);
                    scope.phase = Phase::Verified;
                    if let Some(refresh) = next {
                        inner.start(&key, refresh);
                    }
                }
                _ => {
                    scope.refused = None;
                    scope.phase = Phase::Unverified;
                }
            }
        }
        outcome.filter(|outcome| !outcome.canceled && outcome.published).map(|outcome| outcome.roots)
    }
}

/// The paths of `left` and `right` that the other refuses too, itself or in a
/// refused directory above it.
fn refused_by_both(left: &[PathBuf], right: &[PathBuf]) -> Vec<PathBuf> {
    fn within<'p>(paths: &'p [PathBuf], refused: &'p [PathBuf]) -> impl Iterator<Item = &'p PathBuf> {
        let refused: BTreeSet<&Path> = refused.iter().map(PathBuf::as_path).collect();
        paths.iter().filter(move |path| path.ancestors().any(|ancestor| refused.contains(ancestor)))
    }
    within(left, right).chain(within(right, left)).cloned().collect::<BTreeSet<_>>().into_iter().collect()
}

/// Starts the symbol worker. Each finished refresh is sent to `done`; the
/// worker exits when the returned sender (and every clone) is dropped. With
/// `gate`, the worker waits before running each refresh (after `before_job`)
/// until it receives a message or disconnects, so a test controls when a
/// refresh completes.
pub(crate) fn spawn_symbol_worker(
    done: impl Fn(SymbolJobResult) + Send + 'static,
    before_job: impl Fn() + Send + 'static,
    gate: Option<Receiver<()>>,
    dispatch: tracing::Dispatch,
) -> Sender<SymbolJob> {
    let (jobs_tx, jobs_rx) = crossbeam_channel::unbounded::<SymbolJob>();
    std::thread::Builder::new()
        .name("dmls-symbols".to_string())
        .spawn(move || {
            tracing::dispatcher::with_default(&dispatch, || {
                for job in jobs_rx {
                    before_job();
                    if let Some(gate) = &gate {
                        let _ = gate.recv();
                    }
                    done(run(job));
                }
            });
        })
        .expect("spawn the symbol worker");
    jobs_tx
}

fn run(job: SymbolJob) -> SymbolJobResult {
    let started = std::time::Instant::now();
    let key = job.refresh.key().clone();
    let outcome = if job.cancel.load(Ordering::Acquire) {
        Ok(RefreshOutcome { canceled: true, ..RefreshOutcome::default() })
    } else {
        job.refresh.run(&job.cancel)
    };
    tracing::debug!(
        checkout = %key.checkout.display(),
        analyzed = outcome.as_ref().map_or(0, |outcome| outcome.analyzed),
        published = outcome.as_ref().is_ok_and(|outcome| outcome.published),
        canceled = outcome.as_ref().is_ok_and(|outcome| outcome.canceled),
        elapsed_ms = started.elapsed().as_millis(),
        "symbol index refreshed"
    );
    SymbolJobResult { key, id: job.id, outcome }
}

#[cfg(test)]
#[path = "symbol_jobs_tests.rs"]
mod tests;
