# 0098 — A month is read off its collection, and the bank is offered, not booked

Date: 2026-12-09
Status: Accepted

## Context

A channel that puts out thirteen tracks a month keeps quotas, a bank of
traditions and a register of spent words (v0.151), and plans its months ahead
(v0.152). Four things were still done by eye or outside the window.

- The limits of a month counted only works with a day. A month's drafts are
  written before they are given days, so the fourth *Night drive* of November
  read as the first one until it was booked (8196 p.4).
- A collection of a month said which month it was in a key of its `meta`
  nobody could see or change, and the month's arc was kept in the description
  or nowhere (TZ FR-20 20.1).
- A track's tradition was typed from memory with the bank open on another
  screen, and an agent could mark an item used only as part of a whole month
  (8196 p.3, p.6).
- The quotas were read on demand, over a section, a month or a collection. A
  work's own card said nothing, and a package for one work was applied unread
  (8196 p.2).

## Decision

**A kind of collection keeps fields of its own**, `collection_kinds[].fields`,
in the shape of `work_meta_fields`. The music channel's month pack ships with
`month`, `cross_checked` and `arc`. The fields are carried to a profile already
in use by the rule of shipped entries (ADR 0087), not by an upgrade step, so a
kind the owner renamed keeps its word and one they removed stays removed. A
collection's `meta` is written by key, as a work's has been since v0.82.

**The month is found by type.** A new field type, `month`, holds `YYYY-MM`. The
field of that type is the collection's month, whatever its key is, and a kind
may have only one. A kind with no such field is read by the key `month`, which
a period laid out has written since v0.152.

**One rule says which month a work stands in**, for the register's limits and
for the quotas: the month of its day, and with no day the month of its
collection. The guard is also asked "as of" a day, and reads a work with
neither in the month of that day. An undated neighbour is named only when the
month is over its limit, and its finding carries `YYYY-MM` where a day would
be, so the window says *meant for November* rather than inventing a date.

**The bank is offered where the field is written, and choosing books
nothing.** The picker writes the work's field. The item is marked used when a
release goes out, as before. That another unreleased work names an item is
worked out each time it is asked (`canon::pool`) and is stored nowhere: a
claim that had to be released when a draft changed its mind would be wrong the
first time something forgot to. An item's rest is read on the day the work
goes out, on both sides of that day, and a work's own use never stands in its
way.

**A proposal is read before it is applied through one command,
`check_proposal`**, for a month and for a work's package. A package is measured
by the rules of each work alone, as the work would stand with the package on
it. The rules of a month ask about works the package does not hold.

**The neighbours' queue is a list of its own**, `cross_spaces_queue`, beside
`cross_spaces` in the answer of `calendar`. The days keep their shape. A work
without a day has no date to put in it, and an agent that reads dates should
not meet an empty one. It holds at most fifty works a space, strongest first.

## Consequences

- A month over its limit is loud while it is still a list of ideas. Two
  undated tracks of one pack can turn each other red.
- Moving a work between two months' collections changes its mark. A write to a
  collection refreshes the guard and the quotas.
- The picker advises. A resting, locked or claimed item can still be chosen,
  and any words can be typed; the checklist and the quotas say so afterwards.
- A profile that gives a collection kind two fields of type `month` is refused
  with the reason.
- A prompt still receives the items free today, not on the work's day, and a
  package is not measured against the rules of its month. Both are left for
  later - and done in v0.180 (ADR 0101).
