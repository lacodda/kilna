-- The name of a gesture, when the person asked for one thing that is
-- recorded as several operations (v0.230).
--
-- Since v0.114 every operation recorded inside one outermost unit carries
-- the same gesture id, and undo takes them back together. But the undo was
-- worded by the newest of them - keeping an assistant's package read
-- "adding a scene, and 3 more". A gesture that knows what it is says so
-- here, once: `name` is the key of its sentence under `undo.gesture`, and
-- `params` what the sentence interpolates.
--
-- Beside the log rather than in it: a replay rebuilds from the operations
-- alone, and the name is only how an undo is said.
CREATE TABLE gesture (
    id TEXT PRIMARY KEY NOT NULL,
    name TEXT NOT NULL,
    params TEXT NOT NULL DEFAULT '{}'
);
