-- Which bot this file is of, and how far what happened to it was heard. A
-- token of another bot starts the file anew: its chats, its numbers and its
-- messages are its own.
CREATE TABLE bot (
    one         INTEGER PRIMARY KEY CHECK (one = 1),
    id          INTEGER NOT NULL,
    username    TEXT,
    -- The number the next update is asked for from, and when it was known.
    next_update INTEGER,
    heard_at    INTEGER
) STRICT;

-- The one account the bot answers, and the chat it is answered in.
CREATE TABLE binding (
    one      INTEGER PRIMARY KEY CHECK (one = 1),
    account  INTEGER NOT NULL,
    chat     INTEGER NOT NULL,
    name     TEXT NOT NULL,
    bound_at INTEGER NOT NULL
) STRICT;

-- What was heard, by its number: begun before it is acted on, done after, so
-- that one given twice is acted on once.
CREATE TABLE heard (
    id      INTEGER PRIMARY KEY,
    at      INTEGER NOT NULL,
    tries   INTEGER NOT NULL,
    done    INTEGER NOT NULL DEFAULT 0
) STRICT;
