# 0176 - A change is taken back where it lies

Date: 2026-12-22
Status: Accepted. Amends ADR 0131 (no redo, only the newest).

## Context

Undo walked back from the newest change and nowhere else. Two needs were left
out. A rename made on Tuesday and regretted on Friday could be reached only
through everything done between. And an evening of trying cuts for a short ended
in a splice worse than the one it began with, with no way to say "as it was at
nine". Pressing undo once too often had no answer either.

## Decision

1. **Redo is the log read forward.** `redo.<kind>` names the operation and the
   undo it answers. What a creation's undo threw away comes back out of its
   trash entry; the rest is the operation played as a replay plays it. A new
   change ends what can be done again, as everywhere. Kinds whose effect lies
   with files on disk are not repeated.

2. **One change goes back from the middle when nothing stands on it.** A later
   change stands on it when it touched the same field of the same row, or the
   thing this one made. The log answers that from what each operation recorded
   as `before`. Where it cannot tell fields apart, the later change is taken to
   stand on it. The screen names that change; nothing is overwritten.

3. **Earlier states of a splice are read off the log, not stored.** The changes
   of the stretches are walked back inside a savepoint that is rolled back, and
   the composition is noted after each. Bringing one back is one named gesture
   made of ordinary edits, so undo takes it back.

## Consequences

- The undo of a change from the middle is an ordinary `undo.<kind>` line: the
  walk, the replay and redo understand it without a new kind.
- A change older than the last four thousand operations is not offered.
- The rule is stricter than it could be: an edit of a field no kind records by
  name keeps a change from being taken back though the two do not touch.
- Other parts of a work can get the same look back by the same means; only the
  stretches have it now, since they are what is tried over and over.
