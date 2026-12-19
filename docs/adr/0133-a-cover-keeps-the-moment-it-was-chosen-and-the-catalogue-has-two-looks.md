# 0133 - A cover keeps the moment it was chosen, and the catalogue has two looks

Date: 2026-12-19
Status: Accepted.

## Context

Going over the covers of forty publications meant opening forty cards. In the
table a cover is a chip of twenty pixels; which covers were already changed,
and when, was written nowhere. `asset.created_at` is the day a file arrived: a
picture attached in spring and chosen in autumn says spring. The day a work
was edited moves for any reason.

The operations log does know when a cover was chosen, but reading it on every
load of the catalogue means parsing payloads of every kind, and the log is not
where a screen reads facts from.

## Decision

1. **The moment is a column of the picture, `asset.chosen_at`.** It is set when
   a picture becomes the cover, whichever way it does - attached as one, chosen
   among the candidates, recorded from the work's folder - and cleared when it
   stops being one. An undo gives the cover before it back with its own moment.
   Covers chosen before the column take theirs from the log; one the log does
   not know falls back to the day it was attached.

2. **The catalogue is one list with two looks.** Rows and covers share the
   query, the funnels, the order, the groups, the ticks, the carrying and the
   menu, in one hook. A look draws; it decides nothing about what is shown.
   The look is a preference of the machine, and a saved view may carry one.

3. **Periods are asked in one notation.** `released:` and `cover:` in the box,
   and the funnels of both columns, take a year, a month or a day, written
   `2024`, `2024-03`, `2024-03-15`. A work that went out several times answers
   for every one of its days.

4. **A tick says how many works it would leave.** Marks count out of the list
   as everything but that funnel leaves it, so the mark on covers to redraw
   says how much of the job is left.

5. **State chosen for a walk goes with it.** Stepping to the next work of a
   list draws a new card. What was chosen for going through the list is named
   with `walk.` in front and is carried to the next entry; everything else
   starts fresh.

## Consequences

- A screen that changes a cover has to refresh the catalogue, not only the
  covers.
- Asked about releases, the list waits for the calendar: drawn without it, it
  would say that nothing went out.
- A third look costs a component, not a third copy of the list's behaviour.
