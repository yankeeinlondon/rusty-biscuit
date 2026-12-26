-- 0009: indexes for the daily tombstone expiry.
--
-- The expiry (`readExpiredTombstones` in `src/db/retention.ts`) reads the
-- oldest `pruned` change events of each stream in sequence order. Without an
-- index it scans the whole event table on every run, and D1 counts each row
-- read against the daily free allowance. These partial indexes hold only
-- `pruned` events, so a run reads just the tombstones it inspects.
--
-- Applied migrations are frozen: once a deployment has applied this file it is
-- never edited. Every later schema change is a new, higher-numbered migration.

CREATE INDEX observation_events_tombstones ON observation_events(seq) WHERE kind = 'pruned';
CREATE INDEX location_events_tombstones ON location_events(seq) WHERE kind = 'pruned';
