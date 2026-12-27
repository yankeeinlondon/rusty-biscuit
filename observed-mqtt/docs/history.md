# The History Archive

The collector keeps every message it receives in one SQLite database. This page
explains what is stored, how to read it from Rust, how to tell a quiet device
from a collector that was not listening, and how old data is removed.

[The service](./daemon.md) fills it from your brokers and answers questions about
it. The Rust examples here use the `engine` feature of the `observed-mqtt` crate, which
opens the archive directly; a running service gives the same answers through its
[client](./daemon.md#query-it-from-rust). To read it without writing code, use
[the `mqtt` command](./cli.md).

## Files

Everything lives in the configured `data_dir`:

| File | Purpose |
| --- | --- |
| `history.sqlite` | The database |
| `history.sqlite-wal`, `history.sqlite-shm` | SQLite's journal. Part of the database while it is open |
| `history.lock` | Held by the owning process. The file always exists; only a held lock matters |
| `backups/` | A full copy made before each schema upgrade |

One process owns the directory at a time. A second one fails with
`mqtt.storage.busy`. On macOS and Linux the archive creates the directory and its
files readable by your user only, because they hold broker data. On Windows they
inherit the access list of the parent directory.

Do not copy `history.sqlite` alone while a collector is running: recent messages
are still in the journal. Stop the collector and copy the whole directory.

## Store and read messages

A running collector already owns the archive. Read through its handle, which has
the same methods as `Reader` and supplies the time itself. Use `Store` directly
only to fill an archive in some other way.

`Store` is the owner and the only writer. `Reader` answers questions, can be
cloned, and never blocks the writer. Every call takes the current time, so a
test can use any clock.

```rust
let config = Config::load(Path::new("./config.toml"))?;
let options = Options::new(config.storage);
let mut store = Store::open(&config.data_dir, options, &config.profiles, Timestamp::now()).await?;

let ids = store.append(&deliveries).await?;      // all of the batch, or none

let answer = store.reader().history(&query, Timestamp::now()).await?;
for message in &answer.data.items {
    println!("{} {}", message.received_at, message.payload.payload);
}

store.close(Timestamp::now()).await?;             // records a clean stop
```

`append` returns the message IDs only after the batch is safely on disk. IDs
increase in the order messages were stored, across all profiles, and are never
reused. Equal payloads, retained replays, and redeliveries are separate
messages.

| `Reader` method | Answers | Order |
| --- | --- | --- |
| `history`, `export` | Messages of one topic in a time window | newest first |
| `latest` | The latest message of each matching topic | by topic |
| `topics` | Topics with counts, and totals per branch | by topic |
| `search` | Messages containing some text | by topic, or newest first with scope `history` |
| `stats` | Totals for a filter and a window | |
| `silent` | Known topics with no live message in a window | by topic |
| `gaps` | Times when messages may have been missed | latest start first |
| `message` | One message by ID, or a byte range of its payload | |

A window includes its start and excludes its end. Topics sort by their bytes, so
`Z` comes before `a`.

`topics` counts `depth` levels below the prefix, and 1 unless given. With the
prefix `home/` and depth 1, `home/kitchen/light` counts toward the branch
`home/kitchen/`. Branch totals cover the current page only.

## Follow pages

A result ends early at the requested limit, at 2,000 examined rows or topics, at
512 KiB of encoded output, or after two seconds. While `next_cursor` is present
there may be more, **even if the page is empty**. Repeat the same request with
that cursor:

```rust
let mut query = query;
loop {
    let page = reader.history(&query, Timestamp::now()).await?.data;
    handle(page.items);
    let Some(cursor) = page.next_cursor else { break };
    query.cursor = Some(cursor);
}
```

- All pages describe the moment of the first one. Messages stored in between do
  not appear, and `since: 15m` keeps meaning 15 minutes before the first page.
- Only `limit` may change between pages. Any other change gives
  `mqtt.cursor.invalid`.
- When old data that the query needs is removed in between, the next page gives
  `mqtt.cursor.expired`. Start the query again.
- `stats` adds up as it goes: the totals are partial until the page without a
  cursor.

## Was anything listening?

An empty result has two possible meanings: nothing was sent, or nobody was
listening. Every result with a time window therefore has a `coverage`:

| `coverage` | Meaning |
| --- | --- |
| `complete` | A subscription covered the whole filter for the whole window, and nothing is known to be lost |
| `partial` | Collection was interrupted, or covered only part of the filter |
| `unknown` | Nothing was collecting for the filter |

A warning says why a result is not complete: `mqtt.coverage.gap` for an
interruption, and `mqtt.coverage.pruned` when retention has removed data from the
window.

The archive knows this because it records two kinds of interval. *Coverage*
starts when a broker accepts a subscription, even if no message ever arrives. A
*gap* is a time when messages may be missing:

```mermaid
stateDiagram-v2
    [*] --> startup: the collector starts
    startup --> subscribing: connected
    subscribing --> covered: broker accepts the filter
    subscribing --> subscription_refused: broker refuses it
    subscription_refused --> covered: a retry is accepted
    covered --> transport_outage: connection lost
    transport_outage --> subscribing: reconnected
    covered --> collector_down: the collector stops
    collector_down --> startup: the next start
```

| Gap `reason` | Cause |
| --- | --- |
| `collector_down` | The collector was not running, or its host slept |
| `startup`, `subscribing` | Not connected yet, or no answer to the subscription yet |
| `transport_outage` | The broker connection was lost |
| `subscription_refused` | The broker refused the filter, or granted a lower QoS |
| `disabled` | The profile was disconnected on request or removed from the configuration |
| `overload`, `storage_failure`, `oversize`, `malformed` | A message could not be stored |
| `clock_changed` | The host's clock moved backwards, so times are ambiguous |

A gap marked `uncertain` is an estimate. After a crash, for example, the
collector only knows when it last recorded that it was alive.

Four rules are worth knowing:

- **A refusal does not affect other filters.** If a broker refuses `#` but
  accepts `home/#`, topics under `home` can still be `complete`.
- **Several narrow subscriptions do not add up to a wide one.** With `home/a` and
  `home/b` subscribed, `home/#` is `partial`.
- **`#` leaves out topics that start with `$`**, such as `$SYS/broker/uptime`. So
  does the coverage of `latest '#'`. `search`, and `topics` without a prefix, can
  find those topics too. They are `partial` when something is missing from any
  `$` topic that the profile subscribes to. If it subscribes to none, they can
  still be `complete`. To ask about one group, use `topics --prefix '$SYS/'`; for
  `'$SYS'` without the `/`, the answer is never `complete`, because it also stands
  for names such as `$SYSTEM`.
- **For `latest` and `topics`**, coverage runs from the oldest message on the page
  until now. `partial` means a newer value may have been missed.

### Quiet devices

`silent` lists topics that were heard from before but not live in the window:

| `status` | Meaning |
| --- | --- |
| `silent` | Collection was complete and the device sent nothing |
| `retained_only` | Every message so far was a retained copy from the broker, which proves nothing about the device |
| `uncertain` | A gap or removed history means a message could have been missed |

Suppose the kitchen sensor reports at 02:13, the connection drops from 02:14 to
02:15, and the sensor reports again at 02:15:03. Asked about 02:14 to 02:15:02,
the answer is `uncertain`, not `silent`.

## Retention

`Store::prune` removes data in steps of at most 500 messages, so that storing new
messages never waits long. It first removes messages older than
`retention_days`, then the oldest messages of any profile until payloads fit
`max_payload_bytes`. Finished gaps, coverage records, and the records of
[changes to a broker](./control.md#look-it-up-later) expire by age too.

The payload budget does not count indexes, properties, or the journal, so the
files are larger. Removing messages makes room inside the database file;
`Store::reclaim` gives that room back to the file system.

Storing messages stops with `mqtt.storage.low_space` when free disk space falls
below `min_free_bytes`. Reading, pruning, and recording gaps continue. From the
moment storing stops until it works again, no result is `complete`, even if the
disk is so full that the gap itself cannot be saved yet.

## Errors

| Code | What to do |
| --- | --- |
| `mqtt.storage.busy` | Another process owns the archive, or it is locked. Nothing was stored; try again |
| `mqtt.storage.low_space` | Free some disk space, or prune and reclaim |
| `mqtt.storage.failed` | Look at `problem` in the detail, below |
| `mqtt.profile.origin_changed` | The profile ID has history from another broker. Give the new broker a new ID |
| `mqtt.message.unavailable` | The message expired, never existed, or belongs to another profile |
| `mqtt.query.timeout` | The query found nothing within two seconds. Ask for a narrower window or filter |

| `problem` | Meaning |
| --- | --- |
| `schema_newer` | A newer version of the program wrote this archive. Use that version |
| `schema_unrecognized` | The file was altered, or is not an archive |
| `migration_failed` | An upgrade failed. The archive is unchanged and a copy is in `backups/` |
| `corrupt` | The database is damaged. Restore a backup into a new directory |
| `outcome_unknown` | The save may or may not have happened. Do not repeat it |
| `unusable` | Any other failure to read or write, such as missing permissions or a file system that cannot hold the journal |

An error never contains a topic, a payload, or a path from the archive.
