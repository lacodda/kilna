-- A phrase the owner took out of the channel's sound (v1.31).
--
-- What the channel sounds like is gathered from its own texts: the phrases of
-- the main version of every song's style, with how many songs say each. Not
-- everything said once is the channel: a sound tried and left behind would
-- go on being offered, and rolled by the dice, for as long as the song that
-- tried it stands. A row is the owner's answer: this one is no longer it. The
-- songs that say it keep it.
--
-- `phrase` is the phrase as the dictionary compares them - lower case, a
-- hyphen read as a space. `said` is how it was written, to show in the basket
-- it can be brought back from.
CREATE TABLE phrase_dna_out (
    profile_id  TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    composition TEXT NOT NULL,
    phrase      TEXT NOT NULL,
    said        TEXT NOT NULL,
    out_at      TEXT NOT NULL,
    PRIMARY KEY (profile_id, composition, phrase)
) STRICT;
