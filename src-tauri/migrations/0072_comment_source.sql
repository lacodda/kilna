-- Where a comment came from, when a publishing plugin read it off its
-- platform (v0.228, ADR 0127): the plugin that read it, the platform's own
-- id of its thread, and a link to it there. None for a comment typed or
-- pasted in: those are what the person says they are.
ALTER TABLE comment ADD COLUMN source TEXT;
ALTER TABLE comment ADD COLUMN remote_id TEXT;
ALTER TABLE comment ADD COLUMN url TEXT;

-- One row a thread: a second read finds the comment the first one kept,
-- whatever became of it since.
CREATE UNIQUE INDEX comment_remote ON comment (profile_id, source, remote_id)
    WHERE remote_id IS NOT NULL;
