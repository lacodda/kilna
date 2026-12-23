-- A queue of the player kept under a name (v1.34, ADR 0189).
--
-- Not a playlist: that word is taken by the playlists of a channel, which
-- people see. A mixtape is for the person at this desk.
--
-- `items` is a JSON list of `{ "work_id", "file"? }` in the order they play.
-- A list and not rows of its own: it is made, reordered and taken back whole,
-- and a work in the trash keeps its place for when it comes back.

CREATE TABLE mixtape (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    name TEXT NOT NULL,
    items TEXT NOT NULL CHECK (json_type(items) = 'array'),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK (length(trim(name)) > 0)
);

CREATE INDEX mixtape_profile ON mixtape (profile_id);

-- Tombstones, the shape 0011 gives every table a person's work lives in.
CREATE TRIGGER mixtape_tombstone_on_delete AFTER DELETE ON mixtape
BEGIN
    INSERT INTO tombstone (entity, entity_id, profile_id, label, deleted_at, deleted_by)
    VALUES ('mixtape', OLD.id, OLD.profile_id,
        OLD.name,
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device))
    ON CONFLICT (entity, entity_id) DO UPDATE SET
        profile_id = excluded.profile_id, label = excluded.label,
        deleted_at = excluded.deleted_at, deleted_by = excluded.deleted_by,
        restored_at = NULL, restored_by = NULL;
    DELETE FROM field_clock WHERE entity = 'mixtape' AND entity_id = OLD.id;
END;

CREATE TRIGGER mixtape_tombstone_on_insert AFTER INSERT ON mixtape
BEGIN
    UPDATE tombstone SET restored_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), restored_by = (SELECT id FROM device)
    WHERE entity = 'mixtape' AND entity_id = NEW.id AND restored_at IS NULL;
END;

-- One statement per column: a column left out here is invisible to
-- synchronisation (the lesson of 0023).
CREATE TRIGGER mixtape_clock_on_update AFTER UPDATE ON mixtape
BEGIN
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'mixtape', NEW.id, 'name', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.name IS NOT NEW.name
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'mixtape', NEW.id, 'items', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.items IS NOT NEW.items
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
END;
