# 0134 - The window keeps its screen when the space under it changes

Date: 2026-12-19
Status: Accepted. Amends ADR 0077 (what opening a space does to the window).

## Context

Opening another space started the window over on its dashboard. Asking one
question of several channels - what goes out in December - was therefore the
dashboard, the calendar and the arrows back to December, once per channel.

The dashboard was chosen because an open work has an id the next space does not
have. That is true of a work and of a note, and not of the screens that list
them. Meanwhile other things did leak across: the rail led back to the last
note opened, by an id of the space behind, and the catalogue kept a filter
naming its collections.

## Decision

1. **The screen stays, the open row does not.** The window goes to the list of
   the screen it is on; a work goes to the list it was opened from. Settings
   leads to the dashboard, since a space is opened there to be worked in.

2. **What is true of the window is carried.** The day the calendar is on, the
   pane beside it and whether planned slots are drawn.

3. **What names the space behind is forgotten.** The rail's memory of where
   each screen was left, the state kept for the way back, the filters of the
   catalogue, of the calendar and of its pane. They are words of that space's
   craft or ids of its rows, and a filter that matches nothing in the next one
   reads as an empty space.

## Consequences

- State that lasts the session is forgotten on a change of space unless it is
  named as carried. A new one is safe by default.
- **Back** still walks the history of the window, across spaces: an address of
  the space behind says it is not found, as it did.
