# 0209 - A profile stands on a base and holds what is its own

Date: 2026-12-26
Status: Accepted

## Context

A space's profile begins as a copy of one kilna ships, and an entry its owner
never touched follows kilna's (ADR 0087). Nothing on the screen said which entry
was whose. A profile written to a file, or kept as a type (ADR 0079), was the
whole document: two hundred kilobytes in which three changed weights could not
be found, frozen as kilna was on the day it was saved.

And the base was chosen once. A blog that became a newsletter stood on the
blog's words for good, or was made again and filled by hand.

## Decision

**A document that says `extends` holds what is its own.** `extends` names a
profile kilna ships; `config` is what is laid over it.

- The rule is a JSON merge patch (RFC 7386): a field is the document's when it
  says one, the base's when it does not, and gone when it says `null`.
- A list whose entries have keys is merged by the key. `"removed": true` takes
  an entry out, and an entry of its key alone says only where it stands. Any
  other list is replaced whole.
- A document is written this way only when it reads back as the same profile.
  Otherwise it is written whole, as before. A document without `extends` is read
  as it always was.

**The space keeps the whole profile.** The database holds the document as it
reads, and the ledger of ADR 0087 holds what came from the base. The difference
is worked out for a file, a type and the screen, so nothing that reads a profile
had to learn about bases.

**The profile is moved to another base in one gesture** (`profile.rebase`),
from three documents: the base it leaves, the one it goes to, and itself.

- An entry that reads as the old base had it was nobody's word, and follows the
  new one. What the owner changed, added or took out stays so.
- An entry the space's rows name - a status works stand at, an axis they were
  judged on, a place they went out to - stays whichever base it came with.
- **A base without a kind the space has works of is refused**, and the kinds are
  named. A kind is not a word alone: its actions, its board and its cards belong
  to the craft, and carried into another they point at nothing.
- The gesture logs the document, the name and the ledger as they were, so an
  undo leaves no trace and a replay lands in the same place.

**The editor reads the draft against the base.** Each row says that it is from
the base, yours, added or taken out, what the base has instead, and goes back to
it with one press. A filter leaves only what is yours.

## Consequences

- A file with `extends` is not read by a kilna older than this one, which names
  the entries it finds incomplete. A file from an older kilna is read here.
- A type is renewed with kilna: what its owner did not say is the base's of the
  day it is used, not of the day it was saved.
- An own entry is judged by what it says. One written by hand to read exactly as
  the base has it is the base's.
- A base is one kilna ships. A profile from the registry (theme 351) names its
  base the same way.
- The parts of a profile the editor does not show as rows - actions, readiness,
  the fields of a place - do not say whose they are here. Actions do in the
  assistant's own settings.
