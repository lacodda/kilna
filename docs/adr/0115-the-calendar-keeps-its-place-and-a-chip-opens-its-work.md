# 0115 - The calendar keeps its place, and a chip opens its work

Date: 2026-12-14
Status: Accepted

## Context

ADR 0114 made a screen's state belong to the history entry: back finds the
calendar on the month it was left on, while the rail opens a fresh one on
this month. A usability walk on 0.193 measured the calendar against that and
found it was not enough:

- **The rail is how the calendar is come back to.** A planner works a month
  ahead: turns to January, opens a work, fixes its cover, and goes back to the
  calendar by the rail or the search as often as by **Back**. Each of those
  came to December, and the filters, the pane's tab and its search were gone
  with it. Only the view (month, week, agenda) and the width were remembered.
- **A click on a release opened a dialog, whose last button opened the
  work.** The release's form is on the work's Overview as well; the dialog
  was a stop on the way to where the work is done, two clicks and a dialog
  for one place.
- **A chip's marks took its title.** On a 1200-pixel window a month's chip
  is 88 pixels, and the readiness glyph and the kind glyph left six letters
  of the title - four chips read *Кофе с…* on one screen.

## Decision

- **The calendar's place lasts the session.** The day it stands on, the kind
  chosen above the grid, the **Planned slots** chip, the pane's tab and the
  pane's search and filters are kept for as long as kilna is open, in
  `sessionStorage`, and read back whichever way the calendar is come to. They
  are still the entry's as well (`useLastingState` is `useEntryState` that a
  new entry starts from the session's value), so back and forward keep their
  own. A day named by whoever opens the calendar - a finding on the
  Dashboard, the bell - wins once, as it did. **Today** is the way to now; a
  new start of kilna is on today.
- **A chip opens its work, on the Overview.** A booked release and a planned
  slot both. The release's dialog over the month is the second gesture: the
  chip's context menu offers **Edit the release…** or **Edit the planned
  slot…** first, the day's own actions after. Carrying a chip and picking a
  day for the queue are unchanged.
- **The title has the chip.** What stands beside it comes in by the line's
  own width, as container queries on the line: under 8rem nothing but a dot
  for a readiness gap or a repeat; from 8rem the glyphs; from 10rem the cover
  and the stage; from 12rem the hour; from 14rem the vibe. Ready and released
  say nothing on a narrow chip - the done fill says the one, and a calm day
  needs no mark for the other. The whole of it stays in the tooltip and the
  hover card.

## Consequences

- ADR 0114's "the rail is a fresh visit" no longer holds for the calendar;
  it still holds for every other screen. A screen whose place a worker comes
  back to again and again, whatever the way, is the case for
  `useLastingState`; one read top to bottom is not.
- Opening a release's dialog takes a right click. The dialog is still where
  a date and a kind are changed without leaving the month.
- A chip says less on a small window, and only that: a gap's glyph, the pin
  and the kind are a hover away there.
