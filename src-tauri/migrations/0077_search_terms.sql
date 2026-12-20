-- # The register's words in the search
--
-- The palette found works, drafts, notes, chats, comments and facts, and not
-- the one list whose whole point is a word: a term of the register was found
-- only on the register's own screen, by someone who already knew it was
-- there. Its row in the index is what a person could type for it: the word,
-- its other forms, how it is sung, and the topic it is filed under. The note
-- is left out: it names what to write instead, and a search for that word
-- would bring every term that advises it.
--
-- Each row is written under its key, as every other is (0041). A term
-- belongs to no work, so it never counts for one (`works_matching`).

CREATE TRIGGER search_term_on_insert AFTER INSERT ON term
BEGIN
    INSERT INTO search_key (entity, entity_id) VALUES ('term', NEW.id)
        ON CONFLICT (entity, entity_id) DO NOTHING;
    DELETE FROM search_index WHERE rowid = (SELECT id FROM search_key WHERE entity = 'term' AND entity_id = NEW.id);
    INSERT INTO search_index (rowid, entity, entity_id, profile_id, work_id, body)
    VALUES ((SELECT id FROM search_key WHERE entity = 'term' AND entity_id = NEW.id), 'term', NEW.id, NEW.profile_id, NULL,
        NEW.word || ' ' ||
        coalesce((SELECT group_concat(value, ' ') FROM json_each(NEW.forms)), '') || ' ' ||
        coalesce((SELECT group_concat(json_extract(value, '$.written') || ' ' || json_extract(value, '$.sung'), ' ')
                    FROM json_each(NEW.sung)), '') || ' ' ||
        coalesce(NEW.topic, ''));
END;

CREATE TRIGGER search_term_on_update AFTER UPDATE ON term
WHEN OLD.word IS NOT NEW.word OR OLD.forms IS NOT NEW.forms OR OLD.sung IS NOT NEW.sung
     OR OLD.topic IS NOT NEW.topic
BEGIN
    DELETE FROM search_index WHERE rowid = (SELECT id FROM search_key WHERE entity = 'term' AND entity_id = NEW.id);
    INSERT INTO search_key (entity, entity_id) VALUES ('term', NEW.id)
        ON CONFLICT (entity, entity_id) DO NOTHING;
    INSERT INTO search_index (rowid, entity, entity_id, profile_id, work_id, body)
    VALUES ((SELECT id FROM search_key WHERE entity = 'term' AND entity_id = NEW.id), 'term', NEW.id, NEW.profile_id, NULL,
        NEW.word || ' ' ||
        coalesce((SELECT group_concat(value, ' ') FROM json_each(NEW.forms)), '') || ' ' ||
        coalesce((SELECT group_concat(json_extract(value, '$.written') || ' ' || json_extract(value, '$.sung'), ' ')
                    FROM json_each(NEW.sung)), '') || ' ' ||
        coalesce(NEW.topic, ''));
END;

CREATE TRIGGER search_term_on_delete AFTER DELETE ON term
BEGIN
    DELETE FROM search_index WHERE rowid = (SELECT id FROM search_key WHERE entity = 'term' AND entity_id = OLD.id);
    DELETE FROM search_key WHERE entity = 'term' AND entity_id = OLD.id;
END;

-- The terms already there.
INSERT INTO search_key (entity, entity_id)
SELECT 'term', id FROM term WHERE true
ON CONFLICT (entity, entity_id) DO NOTHING;

INSERT INTO search_index (rowid, entity, entity_id, profile_id, work_id, body)
SELECT k.id, 'term', t.id, t.profile_id, NULL,
       t.word || ' ' ||
       coalesce((SELECT group_concat(value, ' ') FROM json_each(t.forms)), '') || ' ' ||
       coalesce((SELECT group_concat(json_extract(value, '$.written') || ' ' || json_extract(value, '$.sung'), ' ')
                   FROM json_each(t.sung)), '') || ' ' ||
       coalesce(t.topic, '')
  FROM term t JOIN search_key k ON k.entity = 'term' AND k.entity_id = t.id;
