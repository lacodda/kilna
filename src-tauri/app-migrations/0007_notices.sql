-- What the person has seen of the notices, and what they asked not to be
-- told of (v1.11, ADR 0168). Here rather than in a space: the bell gathers
-- every space of the machine, and a space not open is only read.
CREATE TABLE notice_seen (
    -- The notice: its space, its source and, where one source says several
    -- things, the thing itself.
    id TEXT PRIMARY KEY,
    -- The moment of the newest thing it said when it was seen: what came
    -- after it is news again.
    at TEXT NOT NULL
) STRICT;

CREATE TABLE notice_quiet (
    source TEXT PRIMARY KEY
) STRICT;
