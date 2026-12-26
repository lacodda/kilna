-- A type carries styles and is renewed from a space (v1.40, ADR 0212).
--
-- `styles` is the dictionary's bricks a type gives the spaces made of it, as
-- JSON; their pictures stand beside it, by name. `before` is the type as it
-- was before it was last renewed, so a renewal is taken back. A type let go
-- is marked and gone at the next start: taking that back is then no copying.
ALTER TABLE space_type ADD COLUMN updated_at TEXT;
ALTER TABLE space_type ADD COLUMN styles TEXT;
ALTER TABLE space_type ADD COLUMN before TEXT;
ALTER TABLE space_type ADD COLUMN deleted_at TEXT;

CREATE TABLE space_type_picture (
    type_id TEXT NOT NULL REFERENCES space_type (id) ON DELETE CASCADE,
    -- The digest of the bytes with the file's ending: one picture of two
    -- styles is kept once.
    name    TEXT NOT NULL,
    body    BLOB NOT NULL,
    PRIMARY KEY (type_id, name)
) STRICT;
