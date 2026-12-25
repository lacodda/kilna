-- The words the register gathers by itself (v1.38, ADR 0196).
--
-- kilna reads the texts as they stand and finds the words more of them say
-- than speech would put there. What it finds is a reading, not a record: the
-- first two tables can be emptied and are filled again by the next count, and
-- neither is in the operation log. What a person says of a word is the third,
-- and is.

-- A word the texts leaned on when they were last counted.
CREATE TABLE gathered_word (
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    -- What its forms are grouped by; never shown.
    stem TEXT NOT NULL,
    -- The form the texts say most.
    word TEXT NOT NULL,
    -- How many of the texts say it.
    works INTEGER NOT NULL,
    -- How many times more texts than speech would put it in. Null where kilna
    -- does not know how common the words of the language are.
    times REAL,
    -- When it was first found. Null for what the first count of all found: a
    -- habit of years is not this week's news.
    since TEXT,
    -- When the texts stopped leaning on it. Kept for as long as it is news.
    gone_at TEXT,
    PRIMARY KEY (profile_id, stem)
) STRICT;

-- The last count: of how many texts, when, and what they were, so that texts
-- that have not changed are not counted again.
CREATE TABLE gathering (
    profile_id TEXT PRIMARY KEY REFERENCES profile (id) ON DELETE CASCADE,
    works INTEGER NOT NULL,
    mark TEXT NOT NULL,
    counted_at TEXT NOT NULL
) STRICT;

-- "Not a repeat": a word the person said is theirs to say as often as they
-- like. Kept as the word, not as what its forms are grouped by, which is
-- kilna's and changes with the language's dictionary.
CREATE TABLE gathered_dismissal (
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    word TEXT NOT NULL,
    dismissed_at TEXT NOT NULL,
    PRIMARY KEY (profile_id, word),
    CHECK (trim(word) <> '')
) STRICT;
