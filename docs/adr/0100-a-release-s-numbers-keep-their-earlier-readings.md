# 0100 — A release's numbers keep their earlier readings

Date: 2026-12-11
Status: Accepted

## Context

An export of a platform's numbers is read onto the releases (v0.160) as
`meta.analytics`, and reading the next export replaced them. Whether a release
was still growing, and how fast, was lost with every reading.

A table of readings would be the plain shape for a series. But a release's
row travels: it goes to the trash with its work and comes back, its edits are
undone and replayed from the log, it is copied into another space and
exported. Each of those carries `meta` already, and would need a second,
parallel path for rows beside it.

## Decision

**The earlier readings stay beside the latest**, oldest first, as
`meta.analytics.history`. The latest stays where every reader looks for it.

**The series is bounded.** A second reading of one day corrects the first. The
readings of the last sixty days are all kept, and an older month keeps its
last one. Every edit of a release writes its fields into the log before and
after, so a row that grew with each export would make every later edit heavier
for a curve nobody reads by the day. Bounded, two years of weekly exports are
some thirty points.

**Releases are compared by how many times the usual of their own door they
were watched**, the usual being the median. Raw views compare places, not
works. What they are grouped by is the profile's: fields marked `compared`,
and the register's meanings tied to works. The comparison is worked out when
it is asked for and stored nowhere.

## Consequences

- Readings older than two months lose their day-by-day detail for good.
- A value shared by one work only is never named, however well it did.
- A door with fewer than three measured releases is left out, so a new
  channel sees nothing until it has something to compare.
