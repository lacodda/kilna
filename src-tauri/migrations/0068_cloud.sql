-- What this machine knows of a space's files in its cloud (v0.193, ADR
-- 0113), and the transfers waiting to carry them there and back.
--
-- Like the file index beside it, a record of the machine, not of the space:
-- never logged, merged or exported. All of it can be read again from the
-- cloud, and a second machine reads its own.

-- A file the cloud holds: its steps below the media folder, as the disk
-- writes them, and where it is in the cloud.
CREATE TABLE cloud_file (
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    -- The steps, `/` between them, in one case on Windows: what a file on
    -- the disk is matched by.
    path TEXT NOT NULL,
    -- The steps as the disk writes them, for a file brought back.
    written TEXT NOT NULL,
    -- Its whole path in the cloud.
    remote TEXT NOT NULL,
    size INTEGER NOT NULL,
    -- When the file on this disk was last written as it went up, in
    -- nanoseconds since 1970; none for a file found only in the cloud.
    modified INTEGER,
    -- Whether this disk has it too.
    here INTEGER NOT NULL,
    -- The picture kept of it when its place was freed: a file name in the
    -- space's own files.
    preview TEXT,
    up_at TEXT NOT NULL,
    PRIMARY KEY (profile_id, path)
);

-- A file on its way up or down, one at a time, in the order asked.
CREATE TABLE transfer (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    -- The file's steps below the media folder, as the disk writes them.
    written TEXT NOT NULL,
    direction TEXT NOT NULL CHECK (direction IN ('up', 'down')),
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
    updated_at TEXT NOT NULL
);

CREATE INDEX transfer_in_order ON transfer (profile_id, state, created_at);
