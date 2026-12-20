-- # What a plugin read of the channel's playlists (v0.253, ADR 0148)
--
-- A plugin reads the channel's playlists when it is asked to, and what it
-- read is kept here whole until the next reading: the playlists of the space
-- are held against it without asking the channel each time a screen opens.
--
-- `playlists` is the channel's list as the plugin gave it: each with its id
-- and page there, its name, its text, who can see it and what is in it in
-- order, with the release of the space each video is. `prices` is what each
-- change costs there, in the unit the plugin counts its allowance in.
--
-- A record of the platform, not the person's work: no clock, no tombstone,
-- and no undo, as with `cloud_file`. The ids inside are text: a playlist
-- thrown away here is simply met no more.
CREATE TABLE channel_playlists (
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    plugin TEXT NOT NULL,
    read_at TEXT NOT NULL,
    playlists TEXT NOT NULL,
    prices TEXT NOT NULL DEFAULT '{}',
    PRIMARY KEY (profile_id, plugin),
    CHECK (json_valid(playlists) AND json_type(playlists) = 'array'),
    CHECK (json_valid(prices) AND json_type(prices) = 'object')
) STRICT;
