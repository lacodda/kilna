-- # One playlist of a topic for each release (v1.24, ADR 0182)
--
-- A topic was a heading: "by region" and "by sound" over the playlists of
-- each. For some it is a question every release answers once - a song is from
-- one region - and a release with no answer to one of them was not seen as
-- left to sort while any playlist held it.
--
-- `one_of_topic` says so of the playlist's topic. It is the same on every
-- playlist of one, set aside or not: the code writes them together.
ALTER TABLE playlist ADD COLUMN one_of_topic INTEGER NOT NULL DEFAULT 0
    CHECK (one_of_topic IN (0, 1));
