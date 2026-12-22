-- Which idea of a cover's board a picture was made from (v1.0, ADR 0164).
--
-- A picture comes back from a generator while the cover in the constructor
-- is built from one idea, and the next idea taken in changes the cover: from
-- then on nothing says whose picture it was. This keeps that, for the
-- shortlist to show an idea by the picture it became.
--
-- A record of a file, as the variant of a build is (0085): no field clocks,
-- no tombstone, never logged, merged or exported. A picture with no row is
-- one nothing is claimed about.

CREATE TABLE idea_picture (
    asset_id TEXT NOT NULL PRIMARY KEY REFERENCES asset (id) ON DELETE CASCADE,
    idea_id TEXT NOT NULL REFERENCES cover_idea (id) ON DELETE CASCADE
);

CREATE INDEX idx_idea_picture_idea ON idea_picture (idea_id);

-- The covers there already: one that is still built from an idea of its own
-- board, in the idea's own words, and whose picture came after the idea did.
INSERT INTO idea_picture (asset_id, idea_id)
SELECT a.id, (
    SELECT i.id FROM cover_idea i
     WHERE i.work_id = w.id
       AND i.created_at <= a.created_at
       AND trim(coalesce(i.concept ->> '$.scene', '')) <> ''
       AND trim(coalesce(i.concept ->> '$.scene', '')) = trim(coalesce(w.cover ->> '$.scene', ''))
       AND trim(coalesce(i.concept ->> '$.idea', '')) = trim(coalesce(w.cover ->> '$.idea', ''))
     ORDER BY i.created_at DESC, i.id DESC
     LIMIT 1
) AS idea
  FROM asset a JOIN work w ON w.id = a.work_id
 WHERE a.kind = 'cover' AND idea IS NOT NULL;
