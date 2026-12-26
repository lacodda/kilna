-- Which of two is stronger (v1.39, ADR 0204).
--
-- One row is one answer: two works held side by side by their texts, and which
-- the person said is stronger. Where a work stands is read off the answers and
-- never stored, so taking one back puts every place back with it.
--
-- The versions are no foreign keys: an answer was given about a text, and is
-- still an answer when the text has gone.

CREATE TABLE pairing (
    id               TEXT PRIMARY KEY,
    profile_id       TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    one_id           TEXT NOT NULL REFERENCES work (id) ON DELETE CASCADE,
    other_id         TEXT NOT NULL REFERENCES work (id) ON DELETE CASCADE,
    one_version_id   TEXT NOT NULL,
    other_version_id TEXT NOT NULL,
    stronger         TEXT NOT NULL CHECK (stronger IN ('one', 'other', 'neither')),
    created_at       TEXT NOT NULL,
    CHECK (one_id <> other_id)
) STRICT;

CREATE INDEX pairing_profile ON pairing (profile_id);
CREATE INDEX pairing_one ON pairing (one_id);
CREATE INDEX pairing_other ON pairing (other_id);

-- Tombstones, the shape 0011 gives every table a person's work lives in. No
-- clock: an answer is given once and never written again.
CREATE TRIGGER pairing_tombstone_on_delete AFTER DELETE ON pairing
BEGIN
    INSERT INTO tombstone (entity, entity_id, profile_id, label, deleted_at, deleted_by)
    VALUES ('pairing', OLD.id, OLD.profile_id, OLD.stronger,
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device))
    ON CONFLICT (entity, entity_id) DO UPDATE SET
        profile_id = excluded.profile_id, label = excluded.label,
        deleted_at = excluded.deleted_at, deleted_by = excluded.deleted_by,
        restored_at = NULL, restored_by = NULL;
END;

CREATE TRIGGER pairing_tombstone_on_insert AFTER INSERT ON pairing
BEGIN
    UPDATE tombstone SET restored_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), restored_by = (SELECT id FROM device)
    WHERE entity = 'pairing' AND entity_id = NEW.id AND restored_at IS NULL;
END;
