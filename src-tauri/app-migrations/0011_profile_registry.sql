-- Profiles other people made, from a registry (v1.40, ADR 0213).
--
-- One address is read, kilna's own unless the person named another. A type
-- taken from a registry keeps what the registry said then, as JSON: a newer
-- version is laid under what the person changed in the type since.
CREATE TABLE profile_registry (
    one     INTEGER PRIMARY KEY CHECK (one = 1),
    address TEXT NOT NULL
) STRICT;

ALTER TABLE space_type ADD COLUMN taken TEXT;
