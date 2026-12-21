-- The cloud's queue held still on this machine (v0.261, ADR 0156). While a
-- space has a row here, its runner carries nothing; what waits keeps
-- waiting, across restarts, until the person goes on. A record of the
-- machine's, as the queue is: never logged, never merged.
CREATE TABLE cloud_pause (
    profile_id TEXT PRIMARY KEY REFERENCES profile (id) ON DELETE CASCADE,
    paused_at TEXT NOT NULL
);
