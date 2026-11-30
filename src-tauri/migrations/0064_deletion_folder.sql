-- The work's folder on this machine at the moment it was discarded, when it
-- held a file and so stayed where it was (FR-04). Kept so a purge - of the
-- entry, or of the whole trash - can take the folder away once it is
-- empty: a folder emptied by hand while its work waited in the trash used
-- to stay on the disk for good. A path on this machine, never read on
-- another; NULL for every entry that is not a work, and for a work whose
-- folder went with it or that had none.
ALTER TABLE deletion ADD COLUMN folder TEXT;
