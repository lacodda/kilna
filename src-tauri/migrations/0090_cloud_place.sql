-- Which cloud what is known belongs to (v1.26, ADR 0184)
--
-- What this machine knows of a space's files in the cloud was known of "the
-- cloud". A space moved to another storage, or to another folder, kept that
-- knowledge: every file stood as up there, and none was sent.
--
-- Like the tables of 0068, a record of the machine: never logged, merged or
-- exported.

-- The storage and the folder `cloud_file` speaks of now; empty of a space
-- with no cloud.
CREATE TABLE cloud_place (
    profile_id TEXT PRIMARY KEY REFERENCES profile (id) ON DELETE CASCADE,
    place TEXT NOT NULL
);

-- What was known of the places the space was in before, put back when it
-- returns to one: the same as `cloud_file`, by place.
CREATE TABLE cloud_file_elsewhere (
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    place TEXT NOT NULL,
    path TEXT NOT NULL,
    written TEXT NOT NULL,
    remote TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified INTEGER,
    here INTEGER NOT NULL,
    preview TEXT,
    up_at TEXT NOT NULL,
    pictured_at TEXT,
    PRIMARY KEY (profile_id, place, path)
);
