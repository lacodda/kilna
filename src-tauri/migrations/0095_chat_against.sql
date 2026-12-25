-- A chat about two versions remembers the second one.
--
-- An action of the `compare` scope (0194 of the decisions) reads the version
-- that is open and the one it is held against. The chat carried the first
-- (0017), so the critique it ends in stood beside that one alone and could
-- not say what it was compared with. Set to nothing when the version goes,
-- as the first is.

ALTER TABLE chat ADD COLUMN against_id TEXT REFERENCES work_version (id) ON DELETE SET NULL;
