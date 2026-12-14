# 0114 - Back is where you came from

Date: 2026-12-14
Status: Accepted

## Context

kilna is routed like a browser (ADR 0006): every screen, every open work and
every tab has an address, and `Alt+←` walks the history. Three things a
browser gives for free were missing, and a usability walk on 0.192 measured
each of them:

- **The way back led to one place.** The link on a work's cover was wired to
  the catalogue, and so were the first crumb of the title bar's trail and the
  lit entry of the rail. A work opened from the calendar said *Catalogue*,
  led to the catalogue, and lit the catalogue in the rail.
- **Tabs piled up in the history.** Every tab was an entry: walking
  Versions, Files, Versions, Files took four presses of back to leave the
  work.
- **Every screen came back new.** The window draws one screen at a time, and
  the one that is left is taken down with every `useState` it held. Back
  from a work, the catalogue stood at its top rather than 3000 px down where
  it was left, the dashboard's 151 findings at the first, the calendar on
  this month, the catalogue's groups unfolded, every filter cleared.

A browser keeps all three on the entry of its history: where it was come
from, how far the page was scrolled, and the state the page put there.

## Decision

- **One record, per entry of the history.** `lib/trail` keeps, for each
  entry by the router's key for it: the address, the entry it was opened
  from, whether it was opened by a jump, how many steps were taken inside
  one work since, which address it was left for, and how far each of its
  scrolling boxes was scrolled. The app writes the entry down while it
  renders the move, idempotently, so every screen reads the right way back on
  its first frame. The record lasts the session; a reload keeps it.
- **Back leads where the work was opened from**, named by that place - a
  screen's name, or another work's title - and reached as a step back
  through the history rather than a new entry, so the place is found as it
  was left and the history grows no loop. The card's link, the trail's first
  crumb and the rail all read the same record; the rail lights the screen at
  the start of a run of works opened from works.
- **A jump leads to the catalogue.** What the search opens, a notice's
  button, a link from outside the window and a space opened anew are jumps:
  there is no place they were opened from that "back" could honestly name.
  A work opened with no story the trail knows - the first entry - leads to
  the catalogue too.
- **A tab is changed in place.** The tab strip, the palette's commands for
  the open work, and every link inside a card to another of its own tabs
  replace the entry rather than adding one. A link that still adds one is
  counted, and the way back walks past it in the same step.
- **A list keeps its place.** A scrolling box that hands `useKeptScroll` its
  viewport has its position written on the entry as it is scrolled, and put
  back when the entry is come back to - again each frame while its rows are
  still arriving, until it gets there, the reader takes the scroll, or two
  seconds pass. A list drawn a step at a time keeps how far it grew, so the
  rows are there to scroll back to.
- **The row left by is marked.** A row that leads somewhere says where with
  `data-goes`; coming back, the row whose address the entry was left for is
  marked `data-left` - a tint over its own ground and a bar at its edge, the
  system's ring in a contrast theme - and brought into view when the list
  had no place of its own to go back to.
- **A screen's own state belongs to the entry.** `useEntryState` is
  `useState` whose value is kept on the entry: the calendar's day, pane and
  filters, the catalogue's grouping and folds, and the filters of notes, the
  canon, the register, styles, comments, history and the calendar's queue.
  Values are kept in memory as they are - a `Set` stays a `Set` - and a
  reload starts them fresh. A screen that stays drawn while the history
  moves carries its value on to the new entry.
- **A mouse's side buttons are back and forward**, as `Alt+←` and `Alt+→`.
  The engine's own answer to them is cancelled and the router walks instead,
  so a press is one step whatever the engine would do.

## Consequences

- Going to a screen from the rail is a new entry, and a fresh visit: the
  calendar on this month, the catalogue unfolded and at its top. What lasts
  past a visit on purpose - the catalogue's filter for the session, its sort
  and the calendar's view for good - lasts as before. (The calendar's place
  lasts the session since ADR 0115.)
  Since v0.197 the rail goes back to the screen as it was left, and only its
  lit entry pressed on its own screen starts it afresh ([ADR 0117](0117-the-rail-goes-back-to-a-screen-as-it-was-left.md)).
- A deleted work's card is left the way it was come to: back to where it was
  opened from, or to the catalogue in its place.
- A new screen with a list gets all of this by naming its box and its state:
  a `viewportRef={useKeptScroll('name')}` and `useEntryState('name', ...)`
  where it would have written `useState`. A screen that does not is the
  screen that comes back new.
- The way back is the history's, so it is only as good as the history: an
  entry pushed between a work and its place - a redirect that pushes rather
  than replaces - would be the place "back" names. Redirects replace.
