# 0308 - A note is set down there before it is let go here

Date: 2026-12-26
Status: Accepted

## Context

What is sent to the bot lands in one space, and the person says afterwards that
it belongs in another. A space is a database and a folder of its own, open one at
a time under a lock, so no transaction covers two of them. The window has no
action that moves a note between spaces.

## Decision

1. The note is read whole with the files its body names, written into the other
   space under the id it has, and only then put into the trash of the first. Cut
   off in between, it is in both, and it is in none at no moment.
2. Writing it there twice is writing it once: the id is found, and the note is as
   it was brought.
3. It leaves a trace in both histories, a gesture of its own in each. "Undo" under
   the message moves the note back as it is by then, words added since included.
4. A note about a work of its space stays there: the work does not go with it.
5. Pictures of an album that come after the note was moved join it where it is.

## Considered

- *One gesture in two spaces, undone at the desk in one step*: the journal of a
  space knows nothing of another, and one of them may be closed on this machine
  and open on the next.
- *Asking the space before keeping anything*: refused in
  [0305](0305-what-is-sent-from-the-phone-is-a-note.md). A picture is asked about,
  after it is kept.

## Consequences

- A note moved away stands in the trash of the space it left, for as long as the
  trash keeps things.
- The window can use the same two steps when it learns to move notes.
