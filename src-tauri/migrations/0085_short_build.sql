-- Which variant a build of a short was made in (v0.267, ADR 0161).
--
-- A short's look is asked of the style each time it is drawn, so once its
-- variant changes nothing says the file in its folder still wears the one
-- before. This keeps what each build was made in, for the Build tab to say
-- the two have parted.
--
-- It belongs to a file, as what was heard in one does (0046): the file is
-- known by its size and the moment it was last written, which a rename and a
-- move of the media folder both leave as they were. Every build keeps its
-- row, so an earlier one chosen again is still known for what it is.
--
-- A record of a file: no field clocks, no tombstone, never logged, merged or
-- exported. A build with no row is one nothing is claimed about.

CREATE TABLE short_build (
    work_id TEXT NOT NULL REFERENCES work (id) ON DELETE CASCADE,
    file_size INTEGER NOT NULL,
    file_modified TEXT NOT NULL,
    -- The key of the variant in the style of the space's shorts.
    variant TEXT NOT NULL,
    built_at TEXT NOT NULL,
    PRIMARY KEY (work_id, file_size, file_modified)
);
