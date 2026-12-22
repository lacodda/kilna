# 0131 - Undo walks back one gesture at a time, and stops by name

Date: 2026-12-19
Status: Accepted. Amends ADR 0014 (what an operation carries) and ADR 0129
(what a gesture is said by).

## Context

Undo looked at the newest line of the log and at nothing else. After one undo
the newest line was the undo, which is not undoable, so the second press said
"Nothing to undo" of a workspace with a day's work in it.

Eleven kinds of gesture recorded no state from before them and could not be
taken back at all. Among them were the ones a slip of the hand makes most
often: a release dragged to the wrong day, a status set on a batch. The
keystroke said there was nothing to undo, and the person had to remember the
day the release had held.

Taking back a new version left its work with no current version. So did
deleting the current one. The pointer is a column of the work, and neither the
log nor the trash carried it.

## Decision

1. **The walk reads the log.** An undo names the operation it took back, and a
   restore names the trash entry it spent. Both are stepped over together with
   what they answer. The newest gesture still standing is the one offered.
   There is no stack in memory, so a second window or an assistant cannot make
   the offer stale.

2. **The walk stops at what cannot be taken back, and says its name.** Stepping
   over it would reverse a change that later work stands on. The offer is
   therefore one of three: a gesture, a named stop, or nothing left.

3. **A gesture that moves rows records where they stood.** Scheduling, taking
   off the calendar, settling a date, taking a mark off and a batch status
   carry `before`. An entry logged before v0.232 has none and is a stop. A
   score taken back goes to the trash: ADR 0002 says a score is never
   rewritten, and it is not.

4. **The current version has an heir.** Deleting it stands the work on the
   newest version left in the same role, and the trash entry remembers both.
   A restore gives the place back unless the person has chosen another version
   since. A new version records the one it displaced, and its undo returns to
   that one, which need not be the newest.

5. **Statuses follow an undo.** They are derived from the facts, and an undo
   moves facts as a gesture does. The replay already settled them after every
   line.

## Consequences

- Every recorded kind needs a sentence, the irreversible ones too. A test
  holds both lists to the locale.
- The walk reads the last 400 operations. Further back, undo finds nothing.
- There is no redo. Pressing undo past the point meant is answered by doing
  the thing again. (Amended by ADR 0176, which adds one.)
