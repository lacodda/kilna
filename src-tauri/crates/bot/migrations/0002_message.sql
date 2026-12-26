-- Everything the bot has said or is to say, kept before it is sent. A row says
-- how a message should read; `unsaid` is set while the chat does not read that
-- way yet - not sent at all, or sent with other words.
CREATE TABLE message (
    -- Stands in the buttons, which are pressed long after a restart: never
    -- given twice.
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    chat        INTEGER NOT NULL,
    -- 'answer': to what the person did, at any hour. 'notice': unasked, and
    -- not in the quiet hours. 'reminder': a notice put off to an hour the
    -- person was told of. 'digest': several notices in one.
    kind        TEXT NOT NULL
                CHECK (kind IN ('answer', 'notice', 'reminder', 'digest')),
    -- What a notice is of: a newer word of the same thing takes the place of
    -- one not sent yet.
    thing       TEXT,
    card        TEXT NOT NULL,
    -- Raised with every change of the card, so that one made while the older
    -- was on its way is not taken for said.
    version     INTEGER NOT NULL DEFAULT 1,
    unsaid      INTEGER NOT NULL DEFAULT 1,
    -- Not before, in seconds since 1970.
    due_at      INTEGER NOT NULL,
    -- It was due in the quiet hours.
    held        INTEGER NOT NULL DEFAULT 0,
    -- The digest it is told in, until it is asked for by itself.
    folded_into INTEGER REFERENCES message (id) ON DELETE CASCADE,
    -- Its number in the chat, once it is there.
    telegram_id INTEGER,
    -- Why it will never be there.
    refused     TEXT,
    created_at  INTEGER NOT NULL
) STRICT;

CREATE INDEX message_unsaid ON message (id) WHERE unsaid = 1;
CREATE INDEX message_folded ON message (folded_into) WHERE folded_into IS NOT NULL;
