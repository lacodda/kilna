-- When the cloud was asked for the picture its service keeps of a file
-- (v0.221): a picture or a video only the cloud holds is drawn by that
-- thumbnail, and a file the service keeps none of is not asked again. None
-- while it was never asked; cleared, with the picture, when the file in the
-- cloud changes.
ALTER TABLE cloud_file ADD COLUMN pictured_at TEXT;
