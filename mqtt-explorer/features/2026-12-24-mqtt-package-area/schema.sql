-- Candidate SQLx initial migration for a new database.
-- Configure foreign_keys, WAL, busy_timeout and synchronous on the connection.
CREATE TABLE profiles (
    id TEXT PRIMARY KEY NOT NULL,
    origin TEXT NOT NULL,
    prune_epoch INTEGER NOT NULL DEFAULT 0 CHECK (prune_epoch >= 0),
    max_pruned_seq INTEGER NOT NULL DEFAULT 0 CHECK (max_pruned_seq >= 0),
    max_pruned_us INTEGER,
    payload_bytes INTEGER NOT NULL DEFAULT 0 CHECK (payload_bytes >= 0)
) STRICT;

CREATE TABLE messages (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id TEXT NOT NULL REFERENCES profiles(id),
    topic TEXT NOT NULL CHECK (length(topic) > 0),
    received_us INTEGER NOT NULL,
    qos INTEGER NOT NULL CHECK (qos IN (0, 1)),
    retained INTEGER NOT NULL CHECK (retained IN (0, 1)),
    dup INTEGER NOT NULL CHECK (dup IN (0, 1)),
    payload BLOB NOT NULL,
    props_json TEXT NOT NULL DEFAULT '{}'
) STRICT;
CREATE UNIQUE INDEX messages_history ON messages(profile_id, topic, seq DESC);
CREATE INDEX messages_timeline ON messages(profile_id, seq);
CREATE INDEX messages_expiry ON messages(received_us, seq);

-- Update with inserts and recompute affected topics during pruning in the same transaction.
CREATE TABLE topics (
    profile_id TEXT NOT NULL REFERENCES profiles(id),
    topic TEXT NOT NULL,
    latest_seq INTEGER NOT NULL,
    last_live_us INTEGER,
    n INTEGER NOT NULL CHECK (n > 0),
    PRIMARY KEY (profile_id, topic),
    FOREIGN KEY (profile_id, topic, latest_seq) REFERENCES messages(profile_id, topic, seq)
        DEFERRABLE INITIALLY DEFERRED
) STRICT;
CREATE INDEX topics_silent ON topics(profile_id, last_live_us, topic);

CREATE TABLE runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    started_us INTEGER NOT NULL,
    heartbeat_us INTEGER NOT NULL,
    stopped_us INTEGER,
    clean INTEGER NOT NULL DEFAULT 0 CHECK (clean IN (0, 1))
) STRICT;

-- An accepted SUBACK opens an interval, including on a quiet topic.
CREATE TABLE filter_coverage (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id TEXT NOT NULL REFERENCES profiles(id),
    filter TEXT NOT NULL CHECK (length(filter) > 0),
    granted_qos INTEGER NOT NULL CHECK (granted_qos IN (0, 1)),
    start_us INTEGER NOT NULL,
    end_us INTEGER
) STRICT;
CREATE UNIQUE INDEX coverage_open ON filter_coverage(profile_id, filter) WHERE end_us IS NULL;
CREATE INDEX coverage_range ON filter_coverage(profile_id, start_us, end_us);

-- An empty filter denotes a profile-wide event. Times are UTC microseconds.
CREATE TABLE gaps (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id TEXT NOT NULL REFERENCES profiles(id),
    filter TEXT NOT NULL DEFAULT '',
    reason TEXT NOT NULL,
    start_us INTEGER NOT NULL,
    end_us INTEGER,
    uncertain INTEGER NOT NULL DEFAULT 0 CHECK (uncertain IN (0, 1)),
    lost_count INTEGER CHECK (lost_count >= 0)
) STRICT;
CREATE INDEX gaps_range ON gaps(profile_id, start_us, end_us);
CREATE UNIQUE INDEX gaps_open ON gaps(profile_id, filter, reason) WHERE end_us IS NULL;

-- Audit records contain metadata only. A pending outcome at restart becomes unknown.
CREATE TABLE control_log (
    request_id TEXT PRIMARY KEY NOT NULL,
    profile_id TEXT REFERENCES profiles(id),
    principal TEXT NOT NULL,
    action TEXT NOT NULL,
    topic TEXT,
    started_us INTEGER NOT NULL,
    finished_us INTEGER,
    qos INTEGER CHECK (qos IN (0, 1)),
    retained INTEGER CHECK (retained IN (0, 1)),
    outcome TEXT NOT NULL,
    elapsed_ms INTEGER CHECK (elapsed_ms >= 0),
    CHECK (profile_id IS NOT NULL OR outcome = 'denied')
) STRICT;
CREATE INDEX control_expiry ON control_log(started_us);

