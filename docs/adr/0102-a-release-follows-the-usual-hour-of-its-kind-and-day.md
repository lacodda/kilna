# 0102 — A release follows the usual hour of its kind and day

Date: 2026-12-14
Status: Accepted

## Context

The rhythm held one `default_time`: the hour every release usually went out at.
A channel does not keep one hour. A song premiere and a short are watched at
different times, and Saturday's audience is up earlier than Tuesday's. One
hour for the whole space left the owner setting hours by hand, release by
release, or not at all.

Where the one hour was used, it was used two ways. The batch put out by hand
read it as a fallback for a release with no hour of its own. Filling a planned
slot copied it into the new release. A release given a copy looked exactly like
one the person had timed, so a changed rhythm moved some releases and left
others behind, and nothing showed which were which.

## Decision

**The usual hour is a list of rules in the rhythm (`hours`): a kind of work or
any, days of the week or every day, and the hour.** A release goes out at the
`time` of the rule that fits it best: its kind on its day, else its kind on any
day, else its day for any kind, else the rule for everything. A kind outranks a
day because an hour is first a habit of what goes out, and the day only bends
it. Two rules that could both fit one release best - the same kind (or both
none), both naming days or neither, and a day in common - are refused, so the
answer never depends on the order of the list.

**The usual hour is read, never copied.** A planned release that names no hour
of its own goes out at its rule's hour, worked out wherever an hour is needed -
the calendar, the week, the work's history, the batch put out by hand, the
sweep that marks a booked release out, the calendar files, the MCP calendar -
through one function, `release::hour_of`. Filling a slot no longer writes an
hour. Changing a rule moves every release that follows it; an hour typed on a
release is its own and stays. A release that went out keeps only an hour it
named: `released_at` says when it really went.

**The window and the backend answer the same way by one table.** The form
works out the usual hour for the day being picked, before anything is saved,
so the resolver exists twice: `Rhythm::usual_time` in Rust and `usualTime` in
TypeScript. Both are held to the same cases, `src/lib/usualHour.cases.json`.

The profile document goes to format 4. A format 3 `default_time` is read as the
rule for every kind and every day, and the stored copy is written back.

## Consequences

- A row of the calendar carries `hour` (time, zone, and whether it is the
  usual one) beside the release's own `scheduled_time`. Screens show `hour`;
  the form edits `scheduled_time`. A usual hour reads fainter.
- Tools outside the app that read the database must resolve the hour the same
  way. Reading `rhythm.default_time` now finds nothing.
- Releases booked from slots before v0.182 hold a copied hour as their own.
  They keep it until the person clears it.
