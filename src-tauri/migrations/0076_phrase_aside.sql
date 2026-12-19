-- A phrase set aside: a tag the owner's texts say that is not one for the
-- dictionary (v0.241).
--
-- A text of a composed role is read against the dictionary, and a tag the
-- dictionary lacks is said to be unknown - so it can be explained and kept.
-- Not every one should be: "radio friendly production" said once is no
-- phrase to keep, and until now it was said to be unknown on every reading,
-- in every list, for good. A row is the owner's answer: this one is heard,
-- and is neither known nor unknown from then on.
--
-- `phrase` is the tag as the dictionary compares phrases - lower case, a
-- hyphen read as a space - so one answer covers every spelling. `said` is
-- how the text wrote it, to show in the list it can be brought back from.
CREATE TABLE phrase_aside (
    profile_id  TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    -- The composition whose texts it was read in: a tag that is nothing to
    -- the sound may be a word of another composition's.
    composition TEXT NOT NULL,
    phrase      TEXT NOT NULL,
    said        TEXT NOT NULL,
    aside_at    TEXT NOT NULL,
    PRIMARY KEY (profile_id, composition, phrase)
) STRICT;
