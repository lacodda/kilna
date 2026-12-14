-- What this machine's disk holds of a space's files (v0.190, ADR 0110): each
-- file's place, its size and the moment it was last written, which file of
-- the disk it is, and - once it has been asked for - the digest of its bytes.
--
-- Two files are one content when their digests agree, whatever they are
-- called and wherever they lie. Reading a file whole to know that is the
-- cost, so a digest is read only for a file whose size another file shares,
-- and kept: while the file stands at the size and the moment it was read at,
-- the digest is still its own; written again, it is read again.
--
-- Like the media folder it hangs from, this is a record of a machine, not of
-- the space: no field clocks, no tombstone, never logged, merged or
-- exported. A file under the media folder is kept by its steps below it, so
-- the record holds when the folder moves to another disk; any other file by
-- its whole path.

CREATE TABLE file_index (
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    -- The file's steps, `/` between them, in one case on Windows: below the
    -- media folder when `rooted`, from the top of the disk when not.
    path TEXT NOT NULL,
    rooted INTEGER NOT NULL,
    size INTEGER NOT NULL,
    -- When it was last written, in nanoseconds since 1970.
    modified INTEGER NOT NULL,
    -- Which file of the disk it is, the same for every hard link of it:
    -- the volume and the index the system gives it, as decimal text.
    volume TEXT,
    file_index TEXT,
    -- The SHA-256 of its bytes, in lowercase hex, once it has been read.
    sha256 TEXT,
    seen_at TEXT NOT NULL,
    PRIMARY KEY (profile_id, path)
);

CREATE INDEX file_index_by_digest ON file_index (profile_id, sha256);
