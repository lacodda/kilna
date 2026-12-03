-- How a scene's picture is staged (v0.174, FR-07 7.2): what it is of, whether
-- its accent is a disc behind the subject, and what its ground is to it - as
-- JSON, each part absent where the scene takes it as before: the subject from
-- its cast, the disc from the clip's cover, the ground as a palette.
ALTER TABLE scene ADD COLUMN staging TEXT;
