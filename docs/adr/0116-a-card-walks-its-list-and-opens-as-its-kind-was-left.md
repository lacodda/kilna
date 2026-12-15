# 0116 - A card walks its list, and opens as its kind was left

Date: 2026-12-14
Status: Accepted

## Context

A usability walk on 0.193 went through the card the way a maker uses it: a
dozen songs in a row, each to fix one thing. Four things got in the way:

- **No way to the next work.** Going through twenty songs to fix their covers
  was twenty trips back to the catalogue and twenty clicks on the next row,
  and the catalogue had to be found again at the right place each time.
- **Every work opened somewhere else.** A song left on *Style prompt* in
  Versions: the next song opened on *Lyrics*. The same song opened from the
  catalogue landed on Versions (its kind's tab) and from the search on
  Overview, because the search named that tab.
- **The header ate the screen.** At 1200 by 800 the cover, the name, the
  chips and the tabs took about 270 pixels, and every tab was read in what
  was left.
- **A hint stood over the card for good.** The first-visit hint stayed until
  **Got it** was pressed, and nobody presses it.

## Decision

- **A card walks the list it was opened from.** A list publishes the order it
  shows its works in for its history entry (`useListOrder`) and names its
  container with `data-list`. The trail notes which list the click or key
  that opened a work landed in, and keeps it on the work's entry. Those lists
  are the calendar's chips (day by day, by the hour), the catalogue's rows
  (sorted and filtered, folded groups left out) and a collection's works.
  The card shows *3 of 48* and two arrows; `Alt+PageUp` and `Alt+PageDown`
  step too. A step replaces the entry, which keeps its origin, and moves the
  origin's `left` to the new work. **Back** then goes to the list once,
  marking the row the walk stopped on and bringing it into view. A work
  opened by a jump, from another work, or from a list it is not in shows no
  arrows: a wrong neighbour is worse than none. The calendar's queue pane
  opens no works, so it has no order to walk.
- **A work opens as the last of its kind was left, for the session.** An
  address without a tab opens on the tab the last work of its kind was shown
  on, else on the kind's `open_on`. A tab this work does not have falls back
  to `open_on`, then to Overview. A work found by its title opens the same
  way. Inside the tab, the same per-kind session memory (`useKindChoice`) holds:
  - the Versions lane, under what the address names;
  - reading or editing, under `&edit=1`;
  - the commentary beside the text, and which commentary;
  - the Files look, over the machine's look, which is still saved as before.
- **The header folds while the tab is read down.** A scroll inside the tab
  body is read in the capture phase. The cover, the chips and the fields fold
  once a box has scrolled past 48 pixels and has more room to scroll than
  folding gives back. They open again when that box is back at its top, or
  when another tab opens. The name, the actions, the player and the tabs
  stay. The fold is eased, and instant under reduced motion.
- **A tab of text opens folded (v0.199).** On Versions the header starts
  folded and is not opened by the text being at its top, which it is every
  time it opens; a button beside the name opens it. At 1200 by 800 the first
  line of a song stood at 452 pixels before this.
- **A first-visit hint is said once.** Shown, it is counted as seen: it stays
  for this visit and is gone on the next.

## Consequences

- A new list that opens works joins the walk with `useListOrder(name, ids)`
  and `data-list={name}` on its container.
- What lasts across works lasts per kind and per session. A new start of
  kilna opens each kind on its `open_on`, as the setting now says.
- The machine-wide Files look still records the last look of all kinds; the
  per-kind one sits over it for the session.
