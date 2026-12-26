-- What goes with the questions of a chat (v1.39, ADR 0203).
--
-- A list of what the person chose, as JSON: "text", "methods", "role:style",
-- "collection", "canon". Null is a chat nobody chose for: its text and the
-- methods.

ALTER TABLE chat ADD COLUMN told TEXT;
