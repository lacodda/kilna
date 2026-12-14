# 0112 - A media folder moves whole, or not at all

Date: 2026-12-14
Status: Accepted

## Context

A space's media folder is a place on one machine (ADR 0057), and each
work's folder under it is named by its kind's template. Until v0.192 the
media folder could only be pointed elsewhere: **Change…** set a new place
and left every file where it was, so every work then found no folder until
the person moved the files by hand, folder by folder. Two needs met there:

- **A new place.** A disk fills up, or a person gathers all their
  channels under one folder. Moving fifty works' folders by hand is an
  afternoon, and one forgotten folder is a work that lost its files.
- **A new layout with it.** A space that grew up as `Music/{month}/CN -
  {month}` under a shared folder is better kept as `{month}` under a folder
  of its own. The template and the place change together, or the works
  look in a place that has nothing yet.

Moving folders was already done in one place: after a rename, a folder
named by the title moves with it (ADR 0091). When one of several moves
failed there - a file open in a player, a folder in use - the moves before
it stayed done and the answer said only that the last one failed (wish
9723): a layout half in the old place and half in the new, with no undo.

## Decision

- **Settings → Files → Move…** moves the media folder. The dialog asks
  where to, and shows each kind's template beside it, to keep or change in
  the same step. It plans as the person types and shows each work's folder
  from where it is to where it goes, how many files each holds, whether the
  move is a rename on one disk or a copy to another, and what stays
  behind.
- **Only the works' folders move.** What lies under the old folder in no
  work's folder - a shared library, a script, another tool's folder -
  stays, and the plan says how many files that is and what holds them. The
  media folder is the person's before it is kilna's.
- **A folder several works share moves once**, with all its works. A
  folder inside another that moves rides along, and moves again only when
  its own template puts it elsewhere.
- **Held, not guessed.** A folder whose place is taken, whose works would
  go to different places, which another folder would land on, which would
  go inside itself or be carried on by a later move, or for whose work the
  new template names no folder, is held, with the reason. A move with
  anything held is refused whole: a work left behind would find no folder.
- **What was seen is what moves.** The move plans again and is refused
  when the plan reads otherwise than the one shown.
- **All or nothing.** Every folder moves by a rename where the disk
  allows one and by a copy - checked, each file dated as it was - then the
  original taken away, where it does not. When one fails, the ones before
  it go back, last first, and the rows that followed them are taken back
  with the gesture. The same engine now carries the move after a rename,
  which closes wish 9723.
- **One gesture, one undo.** The rows that name files under a folder
  follow it, the root and the templates change, and the folders move. An
  undo puts the folders back, the rows with them, and gives the space its
  old place and templates.
- **The log keeps the templates.** The place and the rows are this
  machine's; a replay rebuilds only the templates, and an undone move as
  the templates it left.

## Consequences

- A media folder moves in one step, and a layout with it.
- A failed move leaves the disk as it was. When putting a move back fails
  too, the refusal lists what stands where it went.
- Replaying a log that holds an undone file gesture no longer stops the
  rebuild: the undo of a gesture whose effect lies with the files is played
  as nothing, as the gesture is. A profile's edit is replayed in the
  profile the workspace knows by its key, not by an id minted elsewhere.
- **Change…** still points the space elsewhere and moves nothing, for files
  that were moved by other means.
