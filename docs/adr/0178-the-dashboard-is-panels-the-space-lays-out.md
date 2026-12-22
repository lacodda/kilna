# 0178 - The dashboard is panels the space lays out

Date: 2026-12-22
Status: Accepted

## Context

The first screen was one arrangement for everyone. A space that keeps videos
wants its covers large and first; one that plans by the month wants its rhythm
in sight; and each new thing worth a glance pushed the others down.

## Decision

1. Both columns are lists of panels, kept in the profile as
   `dashboard: { lead, side }`, a placement each: `id`, `view`, `size`. It is
   the model of a work's overview (`config.overview`): a column never laid out
   follows the one kilna ships, a panel this build does not know is kept and
   not drawn, and a word nobody draws is refused on save and read anyway.
2. An absent column and an empty one are different: the second was emptied by
   hand. That is why a column is optional rather than a list with a default.
3. The order of the list is the order of the panels. The overview's
   `position` is not repeated: two sayings of one order can disagree.
4. Panels of the left column have a width, whole or half. Those of the right
   have none: the column is one panel wide, and its height is shared out by
   what each has to say.
5. The right column ships with five panels. The catalogue in figures, the
   plugins' spending and "What worked" are off until they are added.
6. "The week in numbers" is the difference of two readings a week apart, never
   an estimate between readings that are not.

## Consequences

- A change is an edit of the profile, so it is undone as one and travels with
  the space.
- A kind of work added to the profile after the left column was laid out waits
  among the panels to add.
