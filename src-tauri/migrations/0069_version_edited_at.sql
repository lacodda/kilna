-- When a version's body was last rewritten in place (v0.198), or NULL when
-- it still reads as it was made. A score goes stale when the text it judged
-- has moved on - a newer version, or a draft rewritten after the score - and
-- not when the work's status, tags or name change: the work's `updated_at`
-- moved with every one of those, and a score read "out of date" the moment it
-- was kept, because keeping it restated the work.
ALTER TABLE work_version ADD COLUMN edited_at TEXT;
