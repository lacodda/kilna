-- What the person was told of, and as of when: a thing is told once, and again
-- only when something came to it since. Kept whether or not the message went
-- out yet - that is the outbox's business.
CREATE TABLE told (
    thing TEXT PRIMARY KEY,
    -- A moment, or anything else that grows, compared as text.
    mark  TEXT NOT NULL,
    at    INTEGER NOT NULL
) STRICT;
