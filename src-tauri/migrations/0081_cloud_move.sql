-- # A file moved on the disk, followed in the cloud (v0.257, ADR 0152)
--
-- A transfer may now move a file in the cloud rather than carry it: the
-- copy there goes to the steps the file has on the disk now, through a
-- plugin that offers `move`, and its bytes never come down. `written` is
-- where it goes, as for every transfer; `moved_from` the steps the copy is
-- at, as the disk wrote them. Only a move has one.
--
-- SQLite changes a CHECK by writing the table anew. No row of another
-- table points at a transfer, so the keys stay checked while it is: each
-- row copied still names its profile. A record of the machine, as before:
-- never logged, merged or exported.
CREATE TABLE transfer_rebuilt (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    -- The file's steps below the media folder, as the disk writes them.
    written TEXT NOT NULL,
    direction TEXT NOT NULL CHECK (direction IN ('up', 'down', 'move')),
    -- A move: the steps the copy in the cloud is at.
    moved_from TEXT,
    -- Up, and its place freed once it is there.
    free INTEGER NOT NULL DEFAULT 0,
    size INTEGER NOT NULL,
    state TEXT NOT NULL CHECK (state IN ('waiting', 'running', 'failed')),
    -- How far along, from 0 to 1, as the plugin last said.
    share REAL,
    -- Why it failed: a refusal, as JSON.
    error TEXT,
    -- The language the window spoke when it was asked for.
    language TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK ((direction = 'move') = (moved_from IS NOT NULL))
);

INSERT INTO transfer_rebuilt (id, profile_id, written, direction, moved_from, free, size, state,
                              share, error, language, created_at, updated_at)
SELECT id, profile_id, written, direction, NULL, free, size, state, share, error, language,
       created_at, updated_at
  FROM transfer;

DROP TABLE transfer;
ALTER TABLE transfer_rebuilt RENAME TO transfer;

CREATE INDEX transfer_in_order ON transfer (profile_id, state, created_at);
