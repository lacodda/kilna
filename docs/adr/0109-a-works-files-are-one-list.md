# 0109 - A work's files are one list

Date: 2026-12-14
Status: Accepted

## Context

The Files tab drew two lists. The first held what kilna records against a
work - its assets - grouped by what each was for: the cover, its candidates,
a scene's stills and clips, the rest. Under it, *On disk*, the work's folder
as the file system has it (ADR 0057). Since v0.164 a file attached to a work
in a space with a media folder goes into that folder, so the second list
held most of the first again. The tab did not merge them. A cover attached
in place stood in the first list and was missing from the second. A picture
copied in from the second list stood in both. Nothing said that the two
entries were one file.

Five more faults came from the same split:

- **A missing file vanished.** An asset whose file was renamed or moved in
  another program drew a broken picture or nothing. Its role went with it,
  and there was no way to point it at the file it now was.
- **Renames did not meet.** Renaming an asset gave it a label and kept its
  name on disk. Renaming a folder's file renamed it on disk, and could not
  be undone. Any asset that named the file kept pointing at the old path.
- **Making a cover meant copying.** A cover could be chosen only among the
  cover-kind records. A picture lying in the folder was copied into the
  workspace before it could be worn, so the same bytes were stored twice.
- **Hard links were drawn twice.** A hard link of a render, under `images/`
  and at the top, was one file drawn as two tiles.
- **The backup was described wrongly.** The tab said every attached file was
  copied into the workspace and carried by a backup. A backup carries only
  the space's own `media/`.

## Decision

**The backend lists a work's files once, and the tab draws that list.**

- `work_files::of_work` reads three sources and gives one `WorkFile` per file:
  - the work's folder, as `folder::list` reads it;
  - the work's assets;
  - each asset's scene, by its frames.
- Entries for the same file are merged into one: a record and a folder file,
  or two hard links. Two paths are the same file when they share a volume and
  an index. Windows reports these on a handle opened without access rights;
  unix uses dev and inode. Only files whose size matches another file's are
  asked, so a folder of distinct sizes costs nothing. The other names of one
  file are listed in `also`.
- Each entry says:
  - **where it lies:** `folder`, `media` (the space's own copies) or
    `elsewhere`;
  - **what it is to the work:** cover, candidate, finished, frame (with its
    scene) or clip;
  - **whether its record names a file that is not there.**
- A missing file stays in the list. `found_again` offers the folder's files
  with the same name, allowing for a copy's ` (2)`: the same name first,
  then the same folder. A record keeps no size - kilna reads it off the
  disk - so the person tells them apart by the size and date shown.
  `asset.relink` points the record at the chosen file, as one gesture that
  can be undone.
- **A rename follows the file.** A copy kept in the space gets a label,
  because its disk name belongs to the workspace. Any other file is renamed
  on disk as one gesture, `file.rename`, which also:
  - repoints the records and trash snapshots that name the file;
  - gives those records the new name;
  - moves the work's finished-file choice to the new name, when the file was
    the chosen one.

  One undo takes all of this back. The disk is renamed last, so a refusal
  before that point leaves nothing half done.
- **Any picture of the work can be the cover.** `choose_cover` accepts any
  record whose file is a picture. `choose_cover_file` records a picture from
  the folder where it lies and wears it, as one gesture. Undoing it deletes
  that record again, but only if no scene took the picture meanwhile.
  Attaching a new cover makes the previous one a candidate, so a work has
  one cover.
- **The card's counts and its player read the same list.** The Files tab's
  number is the number of entries. The player plays the sounds that are
  present.

On screen, the folder's path, its number, its finished file and its state
head the tab. A tile shows a file's roles as marks. The table and the list
have a column for where each file lies. The cover can be chosen in three
places: a picker that shows the work's own pictures first, the viewer, or by
carrying a picture onto the header's cover with the pointer. The pointer is
used because the desktop shell keeps HTML5 drag events from the page.

## Consequences

- One place answers "what are this work's files". The card's counts and its
  player agree with what the tab draws.
- `rename_folder_file` and the frontend's two entry builders are gone.
  `work_folder` stays for the cutter, which wants the folder alone.
- A file renamed on disk through kilna can now be undone. The undo refuses,
  and says so, when the old name has been taken or the file has moved again.
- Copies the space kept from before it had a media folder show as a group of
  their own and can be moved all at once. Their number tells the owner how
  much of the space a backup is actually carrying.
- `folder::same_place` compared only the parent and the file name, so
  `a/x/f` and `a/f` counted as the same place. It now compares whole paths.
  The bug went unnoticed because no caller had asked it about two names in
  one folder tree.
