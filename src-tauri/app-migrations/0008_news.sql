-- What was found by looking (v1.12, ADR 0169): a pack newer than the space's,
-- a release of kilna, a copy that did not reach the cloud. Kept because
-- looking is slow, or asks a site, and because none of it says when it came:
-- `at` is when it was first found.
CREATE TABLE news (
    source TEXT NOT NULL,
    -- The space it is of; empty for the whole machine's.
    space_id TEXT NOT NULL,
    kind TEXT NOT NULL,
    -- What it is about, by key: a pack, a plugin, a work.
    thing TEXT NOT NULL,
    name TEXT,
    -- Where more of it is: the page of a release.
    url TEXT,
    at TEXT NOT NULL,
    PRIMARY KEY (source, space_id, kind, thing)
) STRICT;

-- The packs met so far, by the registry they are in: one not here is new.
CREATE TABLE pack_known (
    registry TEXT NOT NULL,
    pack TEXT NOT NULL,
    PRIMARY KEY (registry, pack)
) STRICT;
