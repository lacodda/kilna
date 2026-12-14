# 0117 - The rail goes back to a screen as it was left

Date: 2026-12-14
Status: Accepted

## Context

ADR 0114 gave each entry of the history what its screen was left with, so
**Back** finds a list scrolled and filtered as it was. The left menu was left
out on purpose: a screen reached from the rail was a fresh visit. Two usability
walks on 0.192 and 0.193 found that this is not how the menu is used.
Settings was left on Profile and came back on General. Notes came back on
another kind, with the search, the tag and the open note gone, and its
"Show more" back at 200. The canon came back with its filter, its list
scrolled to 1500 and its card scrolled to 212 all reset to *All*, 0 and 0.
Styles reset from *Sound* at 3000 to *Picture* at 0, over a page of
18 000 to 28 000 pixels. People go between screens by the menu far more often
than by **Back**.

The walk also found three more things:

- **Lost list place on Back.** A list that stays drawn beside the item it
  opened - the canon's cards, the register's terms - lost its place on the
  way back to that item. Its new entry never wrote the place down.
- **Findings as one wall.** The dashboard drew 151 findings in one column,
  14 400 pixels long.
- **Star too close to the title.** In the catalogue the star sat between the
  tick and the title, and a press meant for the title took a work's star
  away.

## Decision

**The rail goes back to a screen as it was left.**
- The trail remembers, for the session, the last entry the window stood on
  for each screen.
- The rail's link to a screen is that entry's address, carrying
  `{ resume: key }`.
- The new entry copies that entry's scroll, its `left` row and its own state
  (`useEntryState`). The screen draws as it was: the card or section open,
  the filters set, the lists scrolled, the row left by marked.
- The palette's screen commands and the `G` keys take the same way
  (`doorTo`).

**The lit entry, pressed on its own screen, starts the screen afresh.**
- The rail links to the screen's root with `{ fresh: true }`.
- The screen's generation goes up, and the app keys the screen's box by it,
  so the screen is drawn anew.
- `useLastingState` reads nothing back into a fresh entry.

**A box that stays drawn writes its place onto the new entry.**
- `useKeptScroll` does this for an entry that has no place kept.
- `useEntryState` does the same for the value a screen carries onto a new
  entry.
- So the way back to an item finds the list beside it as it was.

**More state is the entry's:**
- the phrase bank's shelf, origin, draft and how much it showed;
- a canon card's filter, search, opened sections and folded summary;
- the canon graph's kinds, zoom and pan;
- a collection's table view;
- the scroll of every detail pane: note, card, term, comment, style,
  collection, settings section, tool.

Each settings section and each tool is its own box, so one opened starts at
its top.

**Findings stand in groups by reason** (`byReason`), each with its count.
- The order puts reasons with a day to them first: planned days, days
  passed, lines due, missing links, rhythm, goals. Then the lingering ones.
- A dated reason stands open, and the rest are folded.
- What is opened or folded is kept on the machine with the other folds.
- Openness by position was tried and dropped. The first group changed as the
  queue's findings arrived, and the list jumped under the reader.

**The catalogue's star stands at the row's end, beside its menu.** The tick
at the start picks, the end acts, and the middle opens the work.

## Consequences

- A screen that wants something to last across rail visits keeps it in
  `useEntryState`, or `useLastingState` when it should also survive a reload.
  Plain `useState` is for what may be lost: dialogs and drafts of a field.
- The trail keeps the last entry of each screen past its 300-entry window.
- A reload keeps where each screen was and how far it was scrolled. It
  forgets screen state held in memory only, as before.
