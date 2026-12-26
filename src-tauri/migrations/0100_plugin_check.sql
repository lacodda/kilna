-- What a plugin said of a work before it goes out (v1.40, ADR 0218).
--
-- An answer and not a gesture: it is worked out again from the same file by
-- the same plugin, so it is kept out of the operations and the trash. What is
-- kept is what saves the working out - a measure of a video's sound takes a
-- minute, and the card is opened ten times a day.
--
-- `stamp` is what was read, the plugin's version and what was set for it: an
-- answer whose stamp is not today's is of another file, and is asked for
-- again. `lines` are what it found, in its own words, each with a verdict.
-- `failed` is why it could not say, as a reason the window words: kept too, or
-- a plugin that fails would be run at every glance.
CREATE TABLE plugin_check (
    work_id    TEXT NOT NULL REFERENCES work (id) ON DELETE CASCADE,
    plugin     TEXT NOT NULL,
    command    TEXT NOT NULL,
    stamp      TEXT NOT NULL,
    lines      TEXT NOT NULL DEFAULT '[]',
    failed     TEXT,
    checked_at TEXT NOT NULL,
    PRIMARY KEY (work_id, plugin, command),
    CHECK (json_valid(lines) AND json_type(lines) = 'array'),
    CHECK (failed IS NULL OR json_valid(failed))
) STRICT, WITHOUT ROWID;
