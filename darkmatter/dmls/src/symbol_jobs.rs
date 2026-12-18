//! Symbol-index refreshes off the request path: the queue that coalesces
//! them, the worker that runs them, and what a finished one publishes.
//!
//! The editor never analyzes a source file to answer a request. A slot or a
//! property observation that calls `get_symbols`, `find_symbol`, or
//! `get_public_symbols` reads the stored symbol index alone
//! ([`SymbolReading::stored_only`](darkmatter::blast_radius::SymbolReading::stored_only)),
//! and a scope with files nothing analyzed yet answers what is stored (`[]`
//! when cold) and asks for a [`SymbolRefresh`]. The slot job hands those to
//! the dispatch thread, which queues one refresh per checkout, selection,
//! and database here; a refresh already queued or running absorbs the next
//! request for the same key.
//!
//! ```text
//! slot job (stored only) ──refreshes──▶ dispatch: one per key ──▶ symbol worker
//!                                                                  analyzes, stores
//! slot entries that listed the scope ◀──publish (generation + 1)── finished, analyzed > 0
//!   marked stale, documents refreshed
//! ```
//!
//! A refresh is published only once it finished every admitted file: then
//! the slot store's symbol generation advances (it is part of every editor
//! resolution key, so no answer computed before is served after) and every
//! entry whose resolution listed one of the refreshed directories goes
//! stale, so its document resolves again from the newly stored rows. A
//! refresh that analyzed nothing new publishes nothing, which ends the cycle
//! for a file that cannot be analyzed. Until then requests keep serving the
//! last installed snapshot.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use crossbeam_channel::{Receiver, Sender};
use darkmatter::blast_radius::{RefreshOutcome, SymbolQueryError, SymbolRefresh, SymbolRefreshKey};

/// One queued refresh.
pub(crate) struct SymbolJob {
    pub refresh: SymbolRefresh,
    pub cancel: Arc<AtomicBool>,
}

/// A finished refresh, handed to the dispatch thread.
pub(crate) struct SymbolJobResult {
    pub key: SymbolRefreshKey,
    pub outcome: Result<RefreshOutcome, SymbolQueryError>,
}

#[derive(Default)]
struct Inner {
    /// Each key queued or running, with its cancel flag.
    in_flight: HashMap<SymbolRefreshKey, Arc<AtomicBool>>,
    demands: Vec<SymbolJob>,
}

/// The refreshes queued or running, by key.
#[derive(Default)]
pub(crate) struct SymbolRefreshes {
    inner: Mutex<Inner>,
}

impl SymbolRefreshes {
    fn inner(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Queues `refresh` unless one for its key is queued or running.
    ///
    /// ## Returns
    ///
    /// Whether it was queued.
    pub(crate) fn request(&self, refresh: SymbolRefresh) -> bool {
        let mut inner = self.inner();
        if inner.in_flight.contains_key(refresh.key()) {
            return false;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        inner.in_flight.insert(refresh.key().clone(), Arc::clone(&cancel));
        inner.demands.push(SymbolJob { refresh, cancel });
        true
    }

    /// The refreshes queued since the last call, in order.
    pub(crate) fn take_demands(&self) -> Vec<SymbolJob> {
        std::mem::take(&mut self.inner().demands)
    }

    /// Retires a finished refresh.
    ///
    /// ## Returns
    ///
    /// The directories it listed when it is published: it finished, was not
    /// canceled, and stored at least one analysis. `None` otherwise.
    pub(crate) fn finish(&self, result: SymbolJobResult) -> Option<Vec<PathBuf>> {
        self.inner().in_flight.remove(&result.key);
        match result.outcome {
            Ok(outcome) if !outcome.canceled && outcome.analyzed > 0 => Some(outcome.listed),
            Ok(_) => None,
            Err(error) => {
                tracing::debug!(%error, checkout = %result.key.checkout.display(), "symbol refresh failed");
                None
            }
        }
    }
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
        canceled = outcome.as_ref().is_ok_and(|outcome| outcome.canceled),
        elapsed_ms = started.elapsed().as_millis(),
        "symbol index refreshed"
    );
    SymbolJobResult { key, outcome }
}
