# 0141 — kilna opens where it was closed

Date: 2026-12-20
Status: Accepted

Supersedes the lifetime ADR 0115, 0116 and 0117 gave a screen's state - the
session - and, with it, the rule that closing the window puts the catalogue's
filter down.

## Context

A screen gone back to inside one sitting was found as it was left (ADR 0114
to 0117), and every start was the dashboard, the calendar on today, songs on
the tab their kind names. kilna is closed every evening, and again with every
update, several times a week. So the morning began with the way back to the
work of the evening before: the list, the filter, the row, the tab.

The filter had been left out on purpose. The predecessor kept it across
restarts, and a catalogue still hiding most of the library a day later read as
lost data. It said nothing of being filtered. Here the box spells the filter
out, the count says how many of how many are shown, and a button puts it all
down.

## Decision

**The window keeps its place by the space.** Where it stood, the last entry
of each screen with how far it was scrolled, the state of the screens that
lasted the session, the filters and the works opened lately are kept under
the space's id (`lib/spaceStore`). What is kept names rows and words of one
space - a note's address, a status of its craft - and one list for all of
them offered the works of one channel in another.

**On the machine, not in the space.** It is how this window was left, and
must not travel with the folder to another computer, nor be written to the
history.

**It opens there, if it is there.** The way in (`/`) reads the place before
the shell is drawn, asks for the work if it was one, and goes to it as the
rail goes back to a screen. No place yet, a work deleted since or a screen the
craft has no longer is the dashboard.

**The way back is kept by its address.** The entry a work was opened from is
no step of the new window's history, so Back from a work come to this way is a
step forward to the same list, as it was left.

**Going into another space finds that one as it was left.** The screen the
window is on and the calendar's month still go along (ADR 0134); what the
screen stands on - its note, its filter - is the space's own.

**A day grows old, a month ahead does not.** The calendar opens on the month
it was left on while that month is this one or ahead, or was looked at this
month. December left open in December is no answer in January. Each value is
kept with its day, for a rule like this to be asked.

**Back and forward are seen.** The title bar has both, with the works opened
lately beside them, and they know whether there is a step to take. Back stops
where the space was entered: a step before that opened a row of another space.

Rejected: the database (it would put every scroll on the history's clock and
send it to the other machines); rebuilding the old window's history step by
step (an entry is drawn to be real, and a start would draw every screen of the
evening); keeping each screen's whole state (what is held only for an entry -
a fold, a lens - is a moment's, and a start is a good place to let it go).

## Consequences

- No migration. What the last version kept for the session is not read.
- The tab chosen in Settings for a kind of work is where it opens until one is
  left elsewhere; choosing it again puts it back.
- The list of works opened lately is ten long, and starts empty once.
