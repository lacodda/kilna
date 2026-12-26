-- Which model answered a run (v1.39, ADR 0201).
--
-- The one the CLI said it started with, in its own full name: an action may
-- ask for a model of its own, and what each costs is told apart by this. A run
-- from before is of no known model.

ALTER TABLE chat_run ADD COLUMN model TEXT;
