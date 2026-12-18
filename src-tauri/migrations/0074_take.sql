-- A take a plugin offered to choose from (v0.231, ADR 0130).
--
-- Until now a generator's takes lived in the window: the dialog that showed
-- them was the only place they were, and closing it lost them. A take that
-- cost money at the service - a song on Suno is credits - cannot be lost to
-- a closed dialog, so it is a row: offered on a work, or on a trial of an
-- experiment's board, and waiting there until the person keeps it or lets it
-- go.
--
-- `fetch` is what the plugin wants back to bring the take's files here, for
-- a take whose files are not here yet: keeping it runs the plugin again with
-- it. `cost` is what that spends, as the plugin said it - `{"used": 1,
-- "unit": "downloads"}` - so the button can say so before it is pressed.
-- `files` are the files already made, for a take that has them.
--
-- `position` is its place among the takes of its run: two takes offered at
-- one moment keep the order the plugin gave them.
--
-- `kept_at` is set when the take is kept; a take let go is deleted.
CREATE TABLE take (
    id         TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    work_id    TEXT NOT NULL REFERENCES work (id) ON DELETE CASCADE,
    trial_id   TEXT REFERENCES trial (id) ON DELETE CASCADE,
    plugin     TEXT NOT NULL,
    command    TEXT NOT NULL,
    position   INTEGER NOT NULL DEFAULT 0,
    label      TEXT NOT NULL,
    url        TEXT,
    seconds    REAL,
    note       TEXT,
    files      TEXT NOT NULL DEFAULT '[]',
    meta       TEXT NOT NULL DEFAULT '{}',
    fetch      TEXT,
    cost       TEXT,
    created_at TEXT NOT NULL,
    kept_at    TEXT,
    CHECK (json_valid(files) AND json_type(files) = 'array'),
    CHECK (json_valid(meta) AND json_type(meta) = 'object'),
    CHECK (fetch IS NULL OR json_valid(fetch)),
    CHECK (cost IS NULL OR json_valid(cost))
) STRICT;

CREATE INDEX take_work ON take (work_id, created_at, position);
CREATE INDEX take_trial ON take (trial_id, created_at, position);
