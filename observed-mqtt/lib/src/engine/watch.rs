//! Waiting for messages to be committed.
//!
//! A watch reads the archive and subscribes to nothing. The writer announces
//! only the newest committed ID of a profile, so an announcement that comes
//! while a watch is reading replaces the one before it, and nothing is lost by
//! falling behind: the messages themselves are always read from the archive.

use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tokio::time::Instant;

use super::{Phase, ProfileState, Shared, unavailable};
use crate::error::{Error, ErrorCode, ErrorDetail};
use crate::model::{Grant, StopReason, WatchBatch};
use crate::query::{Advance, Answer, Reader, Tail};
use crate::wire::WatchQuery;

pub(super) const WATCHES: usize = 16;
pub(super) const PROFILE_WATCHES: usize = 8;

/// Dropping the future cancels the watch and frees its place.
pub(super) async fn watch(
    shared: &Shared,
    profile: &ProfileState,
    reader: &Reader,
    query: &WatchQuery,
) -> Result<Answer<WatchBatch>, Error> {
    let _places = (admit(&shared.watches, query)?, admit(&profile.watches, query)?);
    if !is_covered(profile, query) {
        return Err(uncovered(query));
    }
    let deadline = Instant::now() + query.wait();

    // Registered first, so a commit from here on is either part of the value
    // read next or announced later.
    let mut feed = profile.feed.subscribe();
    let mut phase = profile.phase.subscribe();
    let newest = *feed.borrow_and_update();
    let mut tail = Tail::start(reader, query, newest, (shared.clock)()).await?;
    let stop = loop {
        match tail.advance(reader).await? {
            Advance::Stop(reason) => break reason,
            Advance::More if Instant::now() < deadline => continue,
            Advance::More => break StopReason::Deadline,
            Advance::CaughtUp => {}
        }
        tokio::select! {
            biased;
            () = shared.stopped() => return Err(unavailable()),
            // A session that comes after this one says nothing here.
            _ = phase.wait_for(|phase| *phase != Phase::Active) => return Err(uncovered(query)),
            changed = feed.changed() => changed.map_err(|_| unavailable())?,
            () = tokio::time::sleep_until(deadline) => break StopReason::Deadline,
        }
    };
    tail.finish(reader, stop, (shared.clock)()).await
}

fn uncovered(query: &WatchQuery) -> Error {
    let message = "no accepted subscription covers the whole filter";
    let (profile, filter) = (query.profile.clone(), query.filter.clone());
    Error::new(ErrorCode::WatchUncovered, message).with_detail(ErrorDetail::Filter { profile, filter })
}

fn admit(places: &std::sync::Arc<Semaphore>, query: &WatchQuery) -> Result<OwnedSemaphorePermit, Error> {
    std::sync::Arc::clone(places).try_acquire_owned().map_err(|_| {
        Error::new(ErrorCode::LimitExceeded, "too many watches are running")
            .with_detail(ErrorDetail::Profile { profile: query.profile.clone() })
    })
}

fn is_covered(profile: &ProfileState, query: &WatchQuery) -> bool {
    profile.connection().filters.iter().any(|status| {
        matches!(status.grant, Grant::Granted { .. }) && status.filter.covers(&query.filter)
    })
}
