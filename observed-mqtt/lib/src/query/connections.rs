//! Paging the connections. They come from memory, but follow the same limits
//! as everything read from the archive.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::{Answer, PageBuilder, Snapshot, cursor};
use crate::error::Error;
use crate::model::{Connection, ConnectionPage};
use crate::time::Timestamp;
use crate::wire::{ConnectionsQuery, Operation};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Position {
    next: usize,
}

/// One page of `connections`, which must always be in the same order. Later
/// pages show the state at their own time.
pub(crate) fn page_connections(
    connections: Vec<Connection>,
    query: &ConnectionsQuery,
    now: Timestamp,
) -> Result<Answer<ConnectionPage>, Error> {
    let profiles: Vec<_> = connections.iter().map(|connection| connection.profile.clone()).collect();
    let binding = cursor::binding(&profiles)?;
    let start = match &query.cursor {
        Some(cursor) => cursor::decode::<Position>(cursor, Operation::Connections, &binding)?.1.next,
        None => 0,
    };
    let Some(first) = profiles.get(start) else {
        // A position past the end is no page, unless there is nothing to list.
        return match query.cursor {
            None => Ok(Answer { data: ConnectionPage { items: Vec::new(), next_cursor: None }, warnings: Vec::new() }),
            Some(_) => Err(cursor::invalid()),
        };
    };
    let deadline = Instant::now() + Duration::from_secs(3600);
    let mut page = PageBuilder::new(first, query.limit, deadline);
    let mut next = start;
    for connection in connections.into_iter().skip(start) {
        page.profile = connection.profile.clone();
        if page.is_full() || !page.offer(connection, 0, None)? {
            break;
        }
        next += 1;
    }
    let snapshot = Snapshot { observed: now, window: None, high_water: 0, epoch: 0 };
    let next_cursor = (next < profiles.len())
        .then(|| cursor::encode(Operation::Connections, &binding, &snapshot, Position { next }))
        .transpose()?;
    let data = ConnectionPage { items: page.items, next_cursor };
    Ok(Answer { data, warnings: Vec::new() })
}
