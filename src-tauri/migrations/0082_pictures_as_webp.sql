-- # Pictures kept as WebP (v0.260, ADR 0155)
--
-- A transfer may now replace a copy in the cloud: the file at `written`
-- goes up - a picture written again as WebP - and, once it is there, the
-- copy at `moved_from` - the picture it was - is taken away. Only a move
-- and a replacement name a second place.
--
-- SQLite changes a CHECK by writing the table anew, as 0081 did. No row of
-- another table points at a transfer. A record of the machine, as before:
-- never logged, merged or exported.
CREATE TABLE transfer_rebuilt (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    -- The file's steps below the media folder, as the disk writes them.
    written TEXT NOT NULL,
    direction TEXT NOT NULL CHECK (direction IN ('up', 'down', 'move', 'replace')),
    -- A move: the steps the copy in the cloud is at. A replacement: the
    -- steps of the copy it takes away.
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
    CHECK ((direction IN ('move', 'replace')) = (moved_from IS NOT NULL))
);

INSERT INTO transfer_rebuilt (id, profile_id, written, direction, moved_from, free, size, state,
                              share, error, language, created_at, updated_at)
SELECT id, profile_id, written, direction, moved_from, free, size, state, share, error, language,
       created_at, updated_at
  FROM transfer;

DROP TABLE transfer;
ALTER TABLE transfer_rebuilt RENAME TO transfer;

CREATE INDEX transfer_in_order ON transfer (profile_id, state, created_at);

-- A picture the space keeps as it is, and why - looked at once: a PNG with
-- a generator's words in it, an animation, one a WebP would not make
-- smaller. Known by its path as the disk writes it, its size and when it
-- was written: the same file changed is looked at again. A record of the
-- machine: never logged, merged or exported.
CREATE TABLE picture_kept (
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    -- When the file was last written, in nanoseconds since 1970.
    modified INTEGER NOT NULL,
    why TEXT NOT NULL,
    PRIMARY KEY (profile_id, path)
);

-- A picture written as WebP, and the original it was, held in kilna's trash
-- until a person lets it go or brings it back. The original lies in the
-- space's own `originals/` meanwhile, outside every folder a person keeps.
-- A record of the machine: never logged, merged or exported.
CREATE TABLE picture_original (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    -- Where the original lay, whole.
    path TEXT NOT NULL,
    -- Where it is held now, whole.
    held TEXT NOT NULL,
    size INTEGER NOT NULL,
    -- The picture written in its place, whole, and how it stood once
    -- written: brought back, the original takes its place only while it
    -- stands so.
    webp TEXT NOT NULL,
    webp_size INTEGER NOT NULL,
    webp_modified INTEGER NOT NULL,
    -- The work whose folder it lay in, and its title then, for the trash to
    -- say. A plain value: a work purged leaves its pictures held.
    work_id TEXT,
    title TEXT,
    -- The rows pointed at the WebP, for a restore to point back (JSON).
    repointed TEXT NOT NULL,
    converted_at TEXT NOT NULL
);

CREATE INDEX picture_original_by_profile ON picture_original (profile_id, converted_at);
