-- The type of space a profile follows (v1.40, ADR 0212).
--
-- A space made of a type held a copy of its words and nothing of where they
-- came from, so a type renewed later reached none of the spaces made of it.
-- The row says which type the profile follows and holds what the type said
-- when the profile last took it: the base its owner's words are told from, at
-- hand though the type is let go or the space is opened on another machine.
--
-- A space made before this follows nothing.
CREATE TABLE profile_type (
    profile_id TEXT PRIMARY KEY REFERENCES profile (id) ON DELETE CASCADE,
    type_id    TEXT NOT NULL,
    name       TEXT NOT NULL,
    -- The shipped profile the type stands on, and what the type says of its
    -- own over it, as last taken.
    extends    TEXT NOT NULL,
    own        TEXT NOT NULL,
    -- The fingerprint of the type as last taken, styles and all; `kept` is
    -- the one the owner turned down by undoing it.
    digest     TEXT NOT NULL,
    kept       TEXT,
    -- Told not to follow: newer words of the type leave the profile alone.
    pinned     INTEGER NOT NULL DEFAULT 0,
    -- The fingerprint of every style last taken of the type, by its key.
    styles     TEXT NOT NULL DEFAULT '{}',
    taken_at   TEXT NOT NULL
) STRICT;
