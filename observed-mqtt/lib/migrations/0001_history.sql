-- Initial archive. The connection sets foreign_keys, WAL, busy_timeout,
-- synchronous, and auto_vacuum. All times are UTC microseconds.
--
-- Never edit this file once it has shipped: an archive records its checksum
-- and refuses to open when it differs. Add a new migration instead.
CREATE TABLE profiles (
    -- The name in the configuration. A broker that is moved, or removed and
    -- added again, continues the history under its name.
    id TEXT PRIMARY KEY NOT NULL,
    -- The last connection generation handed out.
    generation INTEGER NOT NULL DEFAULT 0 CHECK (generation >= 0),
    prune_epoch INTEGER NOT NULL DEFAULT 0 CHECK (prune_epoch >= 0),
    max_pruned_seq INTEGER NOT NULL DEFAULT 0 CHECK (max_pruned_seq >= 0),
    max_pruned_us INTEGER,
    -- The latest end of any gap or coverage interval removed by retention.
    max_expired_us INTEGER,
    payload_bytes INTEGER NOT NULL DEFAULT 0 CHECK (payload_bytes >= 0)
) STRICT;

CREATE TABLE messages (
    seq INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id TEXT NOT NULL REFERENCES profiles(id),
    generation INTEGER NOT NULL CHECK (generation > 0),
    topic TEXT NOT NULL CHECK (length(topic) > 0),
    received_us INTEGER NOT NULL,
    qos INTEGER NOT NULL CHECK (qos IN (0, 1)),
    retained INTEGER NOT NULL CHECK (retained IN (0, 1)),
    dup INTEGER NOT NULL CHECK (dup IN (0, 1)),
    -- Whether the whole payload is valid UTF-8, so that a preview can be
    -- encoded correctly from its first bytes alone.
    utf8 INTEGER NOT NULL CHECK (utf8 IN (0, 1)),
    props_json TEXT NOT NULL DEFAULT '{}',
    -- Last, so that reading the other columns never walks a large payload.
    payload BLOB NOT NULL
) STRICT;
-- Newest-first history of one topic, and the target of topics.latest_seq.
CREATE UNIQUE INDEX messages_history ON messages(profile_id, topic, seq DESC);
-- Newest-first history of a whole profile.
CREATE INDEX messages_timeline ON messages(profile_id, seq);
-- Arrivals of one topic by time: silence, statistics, and window bounds.
CREATE INDEX messages_arrivals ON messages(profile_id, topic, received_us, seq, retained);
-- Arrivals of a profile by time: expiry and window bounds.
CREATE INDEX messages_expiry ON messages(profile_id, received_us, seq);

-- One row per topic that still has messages. Written in the same transaction
-- as the messages it summarizes.
CREATE TABLE topics (
    profile_id TEXT NOT NULL REFERENCES profiles(id),
    topic TEXT NOT NULL,
    latest_seq INTEGER NOT NULL,
    -- The latest delivery with RETAIN clear.
    last_live_seq INTEGER,
    last_live_us INTEGER,
    n INTEGER NOT NULL CHECK (n > 0),
    PRIMARY KEY (profile_id, topic),
    CHECK ((last_live_seq IS NULL) = (last_live_us IS NULL)),
    FOREIGN KEY (profile_id, topic, latest_seq) REFERENCES messages(profile_id, topic, seq)
        DEFERRABLE INITIALLY DEFERRED
) STRICT;

-- One row per daemon run. Only a clean stop sets stopped_us and clean.
CREATE TABLE runs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    started_us INTEGER NOT NULL,
    heartbeat_us INTEGER NOT NULL,
    stopped_us INTEGER,
    clean INTEGER NOT NULL DEFAULT 0 CHECK (clean IN (0, 1))
) STRICT;

-- An accepted subscription opens an interval, even on a quiet topic.
CREATE TABLE filter_coverage (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id TEXT NOT NULL REFERENCES profiles(id),
    filter TEXT NOT NULL CHECK (length(filter) > 0),
    granted_qos INTEGER NOT NULL CHECK (granted_qos IN (0, 1)),
    start_us INTEGER NOT NULL,
    end_us INTEGER CHECK (end_us >= start_us)
) STRICT;
CREATE UNIQUE INDEX coverage_open ON filter_coverage(profile_id, filter) WHERE end_us IS NULL;
CREATE INDEX coverage_range ON filter_coverage(profile_id, start_us);

-- An empty filter denotes a profile-wide interruption.
CREATE TABLE gaps (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id TEXT NOT NULL REFERENCES profiles(id),
    filter TEXT NOT NULL DEFAULT '',
    reason TEXT NOT NULL,
    start_us INTEGER NOT NULL,
    end_us INTEGER CHECK (end_us >= start_us),
    uncertain INTEGER NOT NULL DEFAULT 0 CHECK (uncertain IN (0, 1)),
    lost_count INTEGER CHECK (lost_count >= 0)
) STRICT;
CREATE INDEX gaps_range ON gaps(profile_id, start_us);
CREATE UNIQUE INDEX gaps_open ON gaps(profile_id, filter, reason) WHERE end_us IS NULL;

-- Audit records contain metadata only. A pending outcome at restart becomes unknown.
CREATE TABLE control_log (
    request_id TEXT PRIMARY KEY NOT NULL,
    -- NULL for a reload, which belongs to no profile.
    profile_id TEXT REFERENCES profiles(id),
    -- Which program the caller said it is.
    origin TEXT NOT NULL,
    action TEXT NOT NULL,
    topic TEXT,
    started_us INTEGER NOT NULL,
    finished_us INTEGER,
    qos INTEGER CHECK (qos IN (0, 1)),
    retained INTEGER CHECK (retained IN (0, 1)),
    outcome TEXT NOT NULL,
    elapsed_ms INTEGER CHECK (elapsed_ms >= 0),
    -- What a reload changed, or why it failed, as JSON.
    details TEXT,
    CHECK ((profile_id IS NULL) = (action = 'reload')),
    CHECK (details IS NULL OR action = 'reload')
) STRICT;
CREATE INDEX control_expiry ON control_log(started_us);
