-- What was read from a site of style packs, kept so a site that cannot be
-- reached is still read as it last was (v0.175). Being offline is found when
-- a site does not answer, so the switch that said it by hand goes.
CREATE TABLE registry_cache (
    source TEXT NOT NULL,
    path TEXT NOT NULL,
    body BLOB NOT NULL,
    fetched_at TEXT NOT NULL,
    PRIMARY KEY (source, path)
);

DROP TABLE style_registry;
