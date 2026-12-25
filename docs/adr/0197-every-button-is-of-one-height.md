# 0197 - Every button is of one height

Date: 2026-12-25
Status: Accepted

Replaces the heights of 0034.

## Context

dowel gives a control two rows, `md` and `sm`, and an icon button a size of its
own: 36, 32 and 28 pixels at the regular density. The window is made of bars, and
a bar holds all three: a named action, a small one, a row of icons. The owner
asked on 2026-12-25 for every large button of the application to be of one height,
naming "+ Comment" and "+ New collection", and "Compare with" beside the icons of
a version's bar.

Picking one size at each call site would hold until the next call site.

## Decision

**The two rows are one, set where the tokens are**: `--row-control` and
`--row-control-sm` are both 28px in `src/styles.css`, and 32px at the comfortable
density. 28 is the height the icon buttons already had, and there are more of them
than of either row. Fields stand on the same rows and follow, so a search stays
level with the button beside it.

`xs` stays 24px. It is not a smaller button of a bar but a button inside
something: a card, a chip, a cell.

A `data-density` on a region changes its table rows and no longer its controls,
or the one height would end at the region's edge.

Two parts of dowel's copies say their height as a number - an icon button
(`size-7`, `size-8`) and a field of tags (`min-h-9`) - and are overruled by class,
since a copy is not edited (ADR 0034). The override goes when dowel sizes them by
the rows.

## Consequences

- `size="md"` and `size="sm"` now differ in type and padding, not in height.
- A density is one number to change.
