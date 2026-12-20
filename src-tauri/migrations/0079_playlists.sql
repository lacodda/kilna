-- # The playlists of the space (v0.251, ADR 0146)
--
-- Until now a playlist was a name typed on a release, comma by comma, and a
-- line on the channel's card: two texts nothing held together. A name spelt
-- twice was two playlists, nobody could say what stood in one, or in what
-- order, and a name with a comma in it broke into two.
--
-- `playlist` is the playlist itself: what it is called, what goes in it, the
-- text it stands under on the platform. `playlist_item` is a release in one,
-- with its place. A release's field of playlists reads and writes these rows.
--
-- `kind` is what the playlist is for, and the code reads it: `theme` gathers
-- by subject, `season` by a part of the year, `everything` holds all that
-- goes out, `start` is the few a newcomer is sent to first.
--
-- `topic` is the owner's own grouping of the playlists ("by place", "by
-- sound"), free text, one per playlist.
--
-- `season` - `{"from": "10-01", "to": "11-02"}`, month and day, the window a
-- seasonal playlist is brought forward in; `to` before `from` goes over the
-- new year. One column rather than two: half a window is none.
--
-- `ordering` - `oldest` and `newest` by the day each release goes out,
-- `hand` by `playlist_item.position`, which is kept whichever is chosen, so
-- going back to the order by hand finds it as it was left.
--
-- `aside` - a playlist no longer kept: what was in it stays said, and it is
-- offered for nothing new.
CREATE TABLE playlist (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    kind TEXT NOT NULL DEFAULT 'theme',
    topic TEXT,
    rule TEXT,
    description TEXT,
    hashtags TEXT NOT NULL DEFAULT '[]',
    season TEXT,
    ordering TEXT NOT NULL DEFAULT 'oldest',
    url TEXT,
    aside INTEGER NOT NULL DEFAULT 0,
    position INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK (trim(title) <> ''),
    CHECK (kind IN ('theme', 'season', 'everything', 'start')),
    CHECK (json_valid(hashtags) AND json_type(hashtags) = 'array'),
    CHECK (season IS NULL OR (json_valid(season)
        AND json_extract(season, '$.from') GLOB '[01][0-9]-[0-3][0-9]'
        AND json_extract(season, '$.to') GLOB '[01][0-9]-[0-3][0-9]')),
    CHECK (ordering IN ('oldest', 'newest', 'hand')),
    CHECK (aside IN (0, 1))
) STRICT;

CREATE INDEX playlist_profile ON playlist (profile_id, position);

CREATE TABLE playlist_item (
    id TEXT PRIMARY KEY,
    profile_id TEXT NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    playlist_id TEXT NOT NULL REFERENCES playlist (id) ON DELETE CASCADE,
    release_id TEXT NOT NULL REFERENCES release (id) ON DELETE CASCADE,
    position INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    UNIQUE (playlist_id, release_id)
) STRICT;

CREATE INDEX playlist_item_release ON playlist_item (release_id);

-- Tombstones and clocks, the shape 0011 gives every table a person's work
-- lives in.
CREATE TRIGGER playlist_tombstone_on_delete AFTER DELETE ON playlist
BEGIN
    INSERT INTO tombstone (entity, entity_id, profile_id, label, deleted_at, deleted_by)
    VALUES ('playlist', OLD.id, OLD.profile_id, OLD.title, strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device))
    ON CONFLICT (entity, entity_id) DO UPDATE SET
        profile_id = excluded.profile_id, label = excluded.label,
        deleted_at = excluded.deleted_at, deleted_by = excluded.deleted_by,
        restored_at = NULL, restored_by = NULL;
    DELETE FROM field_clock WHERE entity = 'playlist' AND entity_id = OLD.id;
END;

CREATE TRIGGER playlist_tombstone_on_insert AFTER INSERT ON playlist
BEGIN
    UPDATE tombstone SET restored_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), restored_by = (SELECT id FROM device)
    WHERE entity = 'playlist' AND entity_id = NEW.id AND restored_at IS NULL;
END;

CREATE TRIGGER playlist_clock_on_update AFTER UPDATE ON playlist
BEGIN
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'title', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.title IS NOT NEW.title
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'kind', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.kind IS NOT NEW.kind
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'topic', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.topic IS NOT NEW.topic
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'rule', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.rule IS NOT NEW.rule
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'description', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.description IS NOT NEW.description
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'hashtags', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.hashtags IS NOT NEW.hashtags
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'season', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.season IS NOT NEW.season
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'ordering', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.ordering IS NOT NEW.ordering
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'url', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.url IS NOT NEW.url
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'aside', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.aside IS NOT NEW.aside
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist', NEW.id, 'position', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.position IS NOT NEW.position
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
END;

CREATE TRIGGER playlist_item_tombstone_on_delete AFTER DELETE ON playlist_item
BEGIN
    INSERT INTO tombstone (entity, entity_id, profile_id, label, deleted_at, deleted_by)
    VALUES ('playlist_item', OLD.id, OLD.profile_id, (SELECT title FROM playlist WHERE id = OLD.playlist_id), strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device))
    ON CONFLICT (entity, entity_id) DO UPDATE SET
        profile_id = excluded.profile_id, label = excluded.label,
        deleted_at = excluded.deleted_at, deleted_by = excluded.deleted_by,
        restored_at = NULL, restored_by = NULL;
    DELETE FROM field_clock WHERE entity = 'playlist_item' AND entity_id = OLD.id;
END;

CREATE TRIGGER playlist_item_tombstone_on_insert AFTER INSERT ON playlist_item
BEGIN
    UPDATE tombstone SET restored_at = strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), restored_by = (SELECT id FROM device)
    WHERE entity = 'playlist_item' AND entity_id = NEW.id AND restored_at IS NULL;
END;

CREATE TRIGGER playlist_item_clock_on_update AFTER UPDATE ON playlist_item
BEGIN
    INSERT INTO field_clock (entity, entity_id, field, changed_at, device_id)
    SELECT 'playlist_item', NEW.id, 'position', strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), (SELECT id FROM device) WHERE OLD.position IS NOT NEW.position
    ON CONFLICT (entity, entity_id, field) DO UPDATE SET
        changed_at = excluded.changed_at, device_id = excluded.device_id;
END;

-- ## The names come across
--
-- First the names the channel's card lists in its section of playlists. Two
-- shapes of it are met. A section with lists - one line naming several
-- playlists with a middle dot between, under a heading - gives each name, and
-- its other lines are rules for all of them and stay where they are. A
-- section without one was written as the section asked: a name, and what goes
-- in it - so each line is a playlist with its rule. A line taken back is
-- history and gives nothing.
CREATE TEMP TABLE playlist_fact AS
SELECT f.id, f.profile_id, f.body, f.created_at,
       nullif(trim(coalesce(json_extract(f.data, '$.slot'), '')), '') AS slot,
       instr(f.body, ' · ') > 0 AS lists,
       row_number() OVER (PARTITION BY f.profile_id ORDER BY f.position, f.created_at, f.rowid) AS seq
  FROM canon_fact f
 WHERE f.section = 'playlists' AND f.status <> 'retired';

CREATE TEMP TABLE playlist_name AS
WITH RECURSIVE cut (fact, profile_id, slot, seq, n, name, rest) AS (
    SELECT id, profile_id, slot, seq, 0, '', replace(body, char(10), ' · ') || ' · '
      FROM playlist_fact WHERE lists
    UNION ALL
    SELECT fact, profile_id, slot, seq, n + 1,
           trim(substr(rest, 1, instr(rest, ' · ') - 1)),
           substr(rest, instr(rest, ' · ') + 3)
      FROM cut WHERE rest <> ''
)
SELECT profile_id, name, slot AS heading, NULL AS rule, seq, n
  FROM cut WHERE n > 0 AND name <> ''
UNION ALL
SELECT profile_id, slot, NULL, body, seq, 0
  FROM playlist_fact one
 WHERE slot IS NOT NULL
   AND NOT EXISTS (SELECT 1 FROM playlist_fact other
                    WHERE other.profile_id = one.profile_id AND other.lists);

-- Then the names the releases say. A list kept as a list gives its members; a
-- line is cut at its commas - unless the card's list has a name with a comma
-- in it, and the line says that name whole.
CREATE TEMP TABLE playlist_line AS
SELECT r.id AS release_id, w.profile_id,
       substr(coalesce(r.released_at, r.scheduled_at, '9999'), 1, 10) AS day,
       r.created_at,
       json_type(r.meta, '$.playlists') AS shape,
       CASE json_type(r.meta, '$.playlists')
           WHEN 'array' THEN (SELECT group_concat(trim(one.value), char(10))
                                FROM json_each(r.meta, '$.playlists') one
                               WHERE one.type = 'text')
           ELSE json_extract(r.meta, '$.playlists')
       END AS line
  FROM release r JOIN work w ON w.id = r.work_id
 WHERE json_type(r.meta, '$.playlists') IN ('text', 'array');

CREATE TEMP TABLE playlist_said AS
WITH RECURSIVE
whole (release_id, name) AS (
    SELECT l.release_id, n.name
      FROM playlist_line l JOIN playlist_name n ON n.profile_id = l.profile_id
     WHERE l.shape = 'text' AND instr(n.name, ',') > 0
       AND instr(', ' || l.line || ',', ', ' || n.name || ',') > 0
),
cut (release_id, name, rest) AS (
    SELECT release_id, '',
           CASE shape WHEN 'text' THEN replace(line, ',', char(10)) ELSE line END || char(10)
      FROM playlist_line WHERE trim(coalesce(line, '')) <> ''
    UNION ALL
    SELECT release_id, trim(substr(rest, 1, instr(rest, char(10)) - 1)),
           substr(rest, instr(rest, char(10)) + 1)
      FROM cut WHERE rest <> ''
)
SELECT release_id, name FROM whole
UNION
SELECT c.release_id, c.name FROM cut c
 WHERE c.name <> ''
   AND NOT EXISTS (SELECT 1 FROM whole w
                    WHERE w.release_id = c.release_id
                      AND instr(', ' || w.name || ',', ', ' || c.name || ',') > 0);

-- One playlist is often said with its sign and without it - "🌌 Night Roads"
-- on the channel, "Night Roads" in the plan. They are one, by the name
-- without the sign, and it keeps the spelling the card lists, else the one
-- with the sign, else the one said most.
CREATE TEMP TABLE playlist_spelt AS
WITH every (profile_id, name, listed, seq, n, said) AS (
    SELECT profile_id, name, 1, seq, n, 0 FROM playlist_name
    UNION ALL
    SELECT l.profile_id, s.name, 0, 0, 0, count(*)
      FROM playlist_said s JOIN playlist_line l ON l.release_id = s.release_id
     GROUP BY l.profile_id, s.name
)
SELECT profile_id, name, listed, seq, n, said,
       (unicode(name) BETWEEN 8192 AND 11903 OR unicode(name) >= 126976) AND instr(name, ' ') > 0 AS signed,
       lower(CASE
           WHEN (unicode(name) BETWEEN 8192 AND 11903 OR unicode(name) >= 126976) AND instr(name, ' ') > 0
               THEN trim(substr(name, instr(name, ' ') + 1))
           ELSE name
       END) AS key
  FROM every;

-- A heading over every list says nothing a playlist needs; several headings
-- are how the owner groups them.
--
-- A name the card does not list, in a space whose card lists some, is of a
-- playlist no longer kept: it comes in set aside.
INSERT INTO playlist (id, profile_id, title, topic, rule, aside, position, created_at, updated_at)
SELECT lower(hex(randomblob(4)) || '-' || hex(randomblob(2)) || '-4' || substr(hex(randomblob(2)), 2)
             || '-' || substr('89ab', 1 + (abs(random()) % 4), 1) || substr(hex(randomblob(2)), 2)
             || '-' || hex(randomblob(6))),
       one.profile_id, one.name,
       (SELECT n.heading FROM playlist_name n
         WHERE n.profile_id = one.profile_id AND n.name = one.name
           AND (SELECT count(DISTINCT heading) FROM playlist_name many
                 WHERE many.profile_id = one.profile_id) > 1
         ORDER BY n.seq, n.n LIMIT 1),
       (SELECT n.rule FROM playlist_name n
         WHERE n.profile_id = one.profile_id AND n.name = one.name ORDER BY n.seq LIMIT 1),
       one.listed = 0 AND EXISTS (SELECT 1 FROM playlist_name n WHERE n.profile_id = one.profile_id),
       row_number() OVER (PARTITION BY one.profile_id
                          ORDER BY one.listed DESC, one.seq, one.n, one.all_said DESC, one.name) - 1,
       strftime('%Y-%m-%dT%H:%M:%fZ', 'now'), strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
  FROM (SELECT *,
               row_number() OVER (PARTITION BY profile_id, key
                                  ORDER BY listed DESC, signed DESC, said DESC, seq, n, name) AS nth,
               sum(said) OVER (PARTITION BY profile_id, key) AS all_said
          FROM playlist_spelt) one
 WHERE one.nth = 1;

INSERT INTO playlist_item (id, profile_id, playlist_id, release_id, position, created_at)
SELECT lower(hex(randomblob(4)) || '-' || hex(randomblob(2)) || '-4' || substr(hex(randomblob(2)), 2)
             || '-' || substr('89ab', 1 + (abs(random()) % 4), 1) || substr(hex(randomblob(2)), 2)
             || '-' || hex(randomblob(6))),
       p.profile_id, p.id, placed.release_id,
       row_number() OVER (PARTITION BY p.id ORDER BY placed.day, placed.created_at, placed.release_id) - 1,
       strftime('%Y-%m-%dT%H:%M:%fZ', 'now')
  FROM (SELECT DISTINCT l.release_id, l.profile_id, l.day, l.created_at, s.key
          FROM playlist_said d
          JOIN playlist_line l ON l.release_id = d.release_id
          JOIN playlist_spelt s ON s.profile_id = l.profile_id AND s.name = d.name) placed
  JOIN playlist p ON p.profile_id = placed.profile_id
  JOIN playlist_spelt mine ON mine.profile_id = p.profile_id AND mine.name = p.title AND mine.key = placed.key
 GROUP BY p.id, placed.release_id;

-- The names are rows now, and the text goes.
UPDATE release SET meta = json_remove(meta, '$.playlists')
 WHERE json_type(meta, '$.playlists') IS NOT NULL;

-- A heading that says more than a heading - "Approved (one or two a track)" -
-- holds a rule: the line keeps it. The lines whose names and rules came
-- across go; what is left are rules for all of them, and a rule needs no
-- heading.
UPDATE canon_fact SET body = json_extract(data, '$.slot')
 WHERE id IN (SELECT id FROM playlist_fact WHERE lists AND instr(slot, '(') > 0);

DELETE FROM canon_fact
 WHERE id IN (
       SELECT one.id FROM playlist_fact one
        WHERE (one.lists AND instr(coalesce(one.slot, ''), '(') = 0)
           OR (one.slot IS NOT NULL
               AND NOT EXISTS (SELECT 1 FROM playlist_fact other
                                WHERE other.profile_id = one.profile_id AND other.lists)));

UPDATE canon_fact SET data = json_remove(data, '$.slot')
 WHERE section = 'playlists' AND json_type(data, '$.slot') IS NOT NULL;

DROP TABLE playlist_fact;
DROP TABLE playlist_name;
DROP TABLE playlist_line;
DROP TABLE playlist_said;
DROP TABLE playlist_spelt;
