-- A note in the margin of a version: about these lines (v1.38, ADR 0195).
--
-- `role`, `revision` and `line` say where it was written, `quote` what the
-- lines said there. Where it stands in another version is found from the
-- quote when it is read, and never stored: the note is one row however many
-- versions follow, and there is nothing to carry over when one is written.
--
-- `version_id` is no foreign key: the version it was written on may go, and a
-- note whose lines went on into the next one goes on with them.

CREATE TABLE margin_note (
    id         TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    work_id    TEXT NOT NULL REFERENCES work (id) ON DELETE CASCADE,
    version_id TEXT NOT NULL,
    role       TEXT NOT NULL,
    revision   INTEGER NOT NULL,
    -- The first of its lines, from 0.
    line       INTEGER NOT NULL CHECK (line >= 0),
    quote      TEXT NOT NULL CHECK (length(trim(quote)) > 0),
    body       TEXT NOT NULL CHECK (length(trim(body)) > 0),
    -- When it was dealt with; open until then.
    done_at    TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
) STRICT;

CREATE INDEX margin_note_work ON margin_note (work_id, role, revision);
CREATE INDEX margin_note_profile ON margin_note (profile_id);

-- Tombstones, the shape 0011 gives every table a person's work lives in.
CREATE TRIGGER margin_note_tombstone_on_delete AFTER DELETE ON margin_note
BEGIN
    INSERT INTO tombstone (entity, entity_id, profile_id, label, deleted_at, deleted_by)
    VALUES ('margin_note', OLD.id, OLD.profile_id,
        substr(OLD.body, 1, 80),
        strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device))
    ON CONFLICT (entity, entity_id) DO UPDATE SET
        profile_id = excluded.profile_id, label = excluded.label,
        deleted_at = excluded.deleted_at, deleted_by = excluded.deleted_by,
        restored_at = NULL, restored_by = NULL;
    DELETE FROM field_clock WHERE entity = 'margin_note' AND entity_id = OLD.id;
END;

CREATE TRIGGER margin_note_tombstone_on_insert AFTER INSERT ON margin_note
BEGIN
    UPDATE tombstone SET restored_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), restored_by = (SELECT id FROM device)
    WHERE entity = 'margin_note' AND entity_id = NEW.id AND restored_at IS NULL;
END;

-- One statement per column that is ever written again.
CREATE TRIGGER margin_note_clock_on_update AFTER UPDATE ON margin_note
BEGIN
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'margin_note', NEW.id, 'body', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.body IS NOT NEW.body
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'margin_note', NEW.id, 'done_at', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.done_at IS NOT NEW.done_at
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
END;
