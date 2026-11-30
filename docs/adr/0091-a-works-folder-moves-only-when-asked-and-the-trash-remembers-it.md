# 0091 — A work's folder moves only when asked, and the trash remembers it

Date: 2026-11-30
Status: Accepted

## Context

A work's folder on disk is found by its kind's template (ADR 0057) and is the
person's: kilna lists it, makes it when it is first needed, and removes it
only when nothing is in it. Two gaps were left.

A template that reads `{title}` - or `{origin.title}`, for the works made from
a song - names the folder after the work. Renaming the work pointed it at a
new name and left the files under the old one; the work then found no folder
at all. The shipped profiles avoid this by naming folders by the id since
v0.120, but a custom template is the person's right.

A work's folder that held files when the work went to the trash was kept, as
it must be. Emptied by hand afterwards, it stayed empty for good: a purge
reads the snapshot of the rows, and a folder is not a row - it is found from
the work, which is gone.

And a file attached before the space had a media folder stayed in the
workspace's own `media/`, with no way to the work's folder short of the
`--settle-media` command for a whole space.

## Decision

**The folders a rename leaves behind are offered to move, never moved by
themselves.** `folder::moves_after_rename` reads, for the renamed work and
every work made from it, the folder the old title named and the one the new
title names, and keeps a move where the old one is there, the new one differs
and is not taken. The card asks with the list; `folder::move_after_rename`
recomputes and carries it out, parents before what is nested in them. It is
not a logged action, like setting the media folder and renaming a file of the
folder: a place on this machine is not part of what a replay rebuilds, and
an undo of the rename does not move the folders back.

**The trash remembers a work's folder.** `deletion.folder` holds the folder a
discarded work had on this machine, when it held files and so stayed. A purge
or an emptied trash takes each such folder away once the commit has landed,
if nothing is in it - the same `remove_if_empty` the discard uses, which
never touches a folder with one file anywhere under it. On another machine
the path names nothing and nothing happens.

**An attached file moves into its work's folder by name.** "Move into the
work's folder" takes a file kilna keeps in `media/` to the place a file
attached today would land (`raw/`, `candidates/`, `images/`, or named after
the work in a shared folder), and keeps it attached. From then on it is the
person's file: a purge never deletes it. The gesture is recorded
(`asset.moveToFolder`) so an undo moves the bytes back; like every asset
gesture it is left out of a replay, which has the log and not the files.

## Consequences

- A rename of a work in a space with a `{title}` template asks one question
  more, and only when there is a folder to move.
- An entry discarded before v0.172 has no folder recorded: an empty folder of
  such a work stays until it is removed by hand.
- The window decides only what to offer (a file not under the media folder,
  a work whose folder can be named); the backend refuses the rest with its
  own reasons.
