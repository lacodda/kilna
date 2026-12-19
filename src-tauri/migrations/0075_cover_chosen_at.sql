-- When a picture was made the work's cover (v0.235).
--
-- A cover was known by its file and the day the file came in. Choosing an
-- older candidate changed the cover and left nothing that said when: "which
-- covers have I changed this week" had no answer but the log. The moment is
-- kept on the picture; one brought in as the cover has none, and its day is
-- the day it came.
--
-- What was chosen before this column is read out of the log once. A choice
-- of a file nothing recorded names the record it made as `attached`.
ALTER TABLE asset ADD COLUMN chosen_at TEXT;

WITH chosen (id, at) AS (
    SELECT coalesce(json_extract(params, '$.attached'), json_extract(params, '$.id')),
           max(recorded_at)
      FROM operation
     WHERE kind = 'asset.chooseCover'
     GROUP BY 1
)
UPDATE asset
   SET chosen_at = (SELECT at FROM chosen WHERE chosen.id = asset.id)
 WHERE kind = 'cover';
