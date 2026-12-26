-- A type stands on a shipped profile (v1.40, ADR 0209).
--
-- Until now a type held a whole profile, a copy of everything kilna shipped
-- the day it was saved: an action its owner had taken out could not be told
-- from one shipped since, so a space made of the type was given it back.
--
-- With `extends` a type holds what is its own - the entries changed, added
-- and taken out - and the rest is read from the profile it names, as this
-- build ships it. NULL is a type kept before this, whose `config` is whole.
ALTER TABLE space_type ADD COLUMN extends TEXT;
