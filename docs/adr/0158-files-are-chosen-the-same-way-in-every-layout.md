# 0158 — files are chosen the same way in every layout, and renamed together

Date: 2026-12-21
Status: Accepted

## Context

Since v0.201 a work's files could be chosen by their boxes, by a click with
Ctrl or Shift, and all at once by Ctrl+A, and a bar offered what could be
done to the files chosen. Two ways a file manager chooses were missing: the
keyboard could reach a file only by Tab, one control at a time, and could
not choose one; and nothing chose the files a band drawn over them touches.
The bar could send files to the cloud and free their places, but not bring
them back or stop them on their way, and could not name several files at
once - only the space's template could, and only for every file.

## Decision

- **The keyboard walks the files by where they stand.** The arrows, Home and
  End move between the files' own controls; the step is worked out from
  the boxes the files are drawn in (`choosing.ts`), so the grid is walked
  by its rows and columns and the list and the table up and down, and a
  group's heading between two rows is no stop. Walking chooses nothing.
  Space chooses the file stood on - Enter opens it, as before - and Shift
  with the arrows chooses the run walked. The run is drawn again from the
  files chosen before it began at every step, so walking back shortens it,
  as a file manager's does.
- **A band from an empty spot.** A press that does not land on a control or
  a tile, drawn out past a few pixels, draws a band; every file it touches
  is chosen, with Ctrl or Shift besides those chosen already. A tile's
  press stays what it was - it carries the file (ADR 0119) - so a band
  begins between tiles, past a list row's end, or under the files. The
  region scrolls while the pointer stands at its edge. The band is drawn
  above everything and catches no press.
- **Bring back and Stop on the bar**, each for the files of the choice it
  fits, as their own menus offer it.
- **The bar is one row**, and keeps the height of the arranging it stands
  in for. With eight gestures it wrapped to three rows in a narrow card,
  and the files jumped down as the first one was chosen - under a band
  being drawn, too. The gestures that do not fit go under More, in their
  order: measured off copies drawn out of sight, as the card's width
  changes.
- **Rename together** by a name and a number, in the order the tab shows
  the files, padded so they sort as they count; a single file takes the
  name alone, and each keeps its ending and its folder. It is the
  template's rename with another plan: one check of every file before one
  is touched, one gesture, one undo - but a gesture of its own,
  `file.renameChosen`, so the history says what was done. A name that only
  changes a file's case is the same file, not a name taken, in both.

## Consequences

- Every layout chooses the same way, by mouse and by keyboard.
- The band scrolls the region only with the pointer at its edge or past
  it: a band drawn to the top row near the edge does not set it moving.
- What the cloud does to one file, the bar does to many.
- A rename whose new name another file of the plan has now is refused, as
  the template's is: renumbering files in place over each other's names
  waits for a rename that passes through free names first.
