-- A picture's style is an image style (v0.266). The place asked for a form,
-- and a light, a look, a place, an angle, a pose, a lens and a grade are
-- drawn as pictures too: the picker offered them as the style, and so did
-- the list an assistant chooses from. The door refuses one there now
-- (`cover::fills`), so what is already stored is put right here rather than
-- left for the next save to stumble on.
--
-- Such a brick goes to the layer of its own name, which is where its words
-- belong; where that layer is taken already the one chosen for it stays.
-- Either way the style is left empty: nothing was an image style there.
-- `composition` is not in the list - a frame was never drawn as pictures and
-- was refused from the start.

UPDATE work
SET cover = (
    SELECT json_set(
        work.cover,
        '$.bricks.' || brick.type_key,
        coalesce(json_extract(work.cover, '$.bricks.' || brick.type_key), brick.id),
        '$.bricks.style',
        NULL
    )
    FROM style_brick AS brick
    WHERE brick.id = json_extract(work.cover, '$.bricks.style')
)
WHERE json_valid(cover)
  AND EXISTS (
    SELECT 1 FROM style_brick AS brick
    WHERE brick.id = json_extract(work.cover, '$.bricks.style')
      AND brick.type_key IN
          ('environment', 'look', 'pose', 'angle', 'layering', 'lighting', 'optics', 'grading')
  );

UPDATE work
SET frame = (
    SELECT json_set(
        work.frame,
        '$.bricks.' || brick.type_key,
        coalesce(json_extract(work.frame, '$.bricks.' || brick.type_key), brick.id),
        '$.bricks.style',
        NULL
    )
    FROM style_brick AS brick
    WHERE brick.id = json_extract(work.frame, '$.bricks.style')
)
WHERE json_valid(frame)
  AND EXISTS (
    SELECT 1 FROM style_brick AS brick
    WHERE brick.id = json_extract(work.frame, '$.bricks.style')
      AND brick.type_key IN
          ('environment', 'look', 'pose', 'angle', 'layering', 'lighting', 'optics', 'grading')
  );

UPDATE cover_idea
SET concept = (
    SELECT json_set(
        cover_idea.concept,
        '$.bricks.' || brick.type_key,
        coalesce(json_extract(cover_idea.concept, '$.bricks.' || brick.type_key), brick.id),
        '$.bricks.style',
        NULL
    )
    FROM style_brick AS brick
    WHERE brick.id = json_extract(cover_idea.concept, '$.bricks.style')
)
WHERE json_valid(concept)
  AND EXISTS (
    SELECT 1 FROM style_brick AS brick
    WHERE brick.id = json_extract(cover_idea.concept, '$.bricks.style')
      AND brick.type_key IN
          ('environment', 'look', 'pose', 'angle', 'layering', 'lighting', 'optics', 'grading')
  );

-- A scene keeps its bricks alone, not inside a cover.
UPDATE scene
SET bricks = (
    SELECT json_set(
        scene.bricks,
        '$.' || brick.type_key,
        coalesce(json_extract(scene.bricks, '$.' || brick.type_key), brick.id),
        '$.style',
        NULL
    )
    FROM style_brick AS brick
    WHERE brick.id = json_extract(scene.bricks, '$.style')
)
WHERE bricks IS NOT NULL
  AND json_valid(bricks)
  AND EXISTS (
    SELECT 1 FROM style_brick AS brick
    WHERE brick.id = json_extract(scene.bricks, '$.style')
      AND brick.type_key IN
          ('environment', 'look', 'pose', 'angle', 'layering', 'lighting', 'optics', 'grading')
  );
