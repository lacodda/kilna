-- The proposal an idea came on the board with: the id of the chat message
-- that carried it (v0.200). The ideas one acceptance put on a board share
-- it, so the board can show the newest of them apart from the five to twenty
-- already there. No reference: a chat deleted leaves the grouping standing,
-- and an idea the person made, or one older than this column, has none.
ALTER TABLE cover_idea ADD COLUMN proposal_message_id TEXT;
