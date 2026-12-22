# 0162 — A reminder is silenced apart from the requirement

Date: 2026-12-22
Status: Accepted

## Context

The owner's calendar said "Missing: concept" on every video, and kept saying
it after the box was unticked in the settings. Two things were wrong.

The first was a bug. A door's `requires` was a plain list, so "the profile
says nothing of it" and "the owner took the last one off" were both the empty
list, and the upgrade that carries the shipped profile forward filled it again
at every start. ADR 0063 had already given the cover and the fields a third
value for this very reason and left the roles out.

The second was a missing answer. The only way to stop a warning was to say
that the place does not ask for the thing at all. Often it does: the video
should have its concept, and the person knows it is not written and does not
want to hear so in four places every day.

## Decision

**`requires` is three-valued too.** Absent is a profile that says nothing, and
only that is filled from the shipped door; an empty list is the owner's word.

**A kind of work names what it is not to be reminded of**: `WorkKind.quiet`, a
list of the checklist's own `Need`s. It is on the kind, not on the door: "do
not tell me about the concept of a video" is said of videos, and asking it
again for each place would be the nagging it is meant to stop. A need that
names a field silences the field of that key at every door of the kind.

**A silenced need holds nothing back.** Its check stays on the list, marked
`quiet`, and `ready` counts it as met; `missing()` leaves it out in the
backend and in the window. Every reminder - the chip, the queue, the
dashboard, the sweep that writes the history and sends the notification, the
question before publishing - already reads one of those two, so none of them
had to learn of it. A silenced score also stops the dashboard listing works
to score and scores to renew for that kind.

**One gesture sets it, wherever it is pressed.** `set_quiet` edits the profile
as it is stored now, one operation with an undo, and marks seen the unread
warnings that speak of nothing but silenced needs. The settings write through
the same gesture at once rather than into the profile's draft.

## Alternatives

- **Silence one release.** A dismissal of a line already does that, and the
  complaint was about every video.
- **Unticking as the only way.** It loses the checklist: the person would no
  longer see, on the release itself, that the concept is not there.
- **A list on the profile, beside the kinds.** It would name kinds by key and
  outlive them; on the kind it goes with it.

## Consequences

- One tick on the calendar now means "nothing left that you want to hear of",
  which a person made true by saying so. The checklist lists the silenced
  gap in grey whenever it is shown.
- Asking to be reminded again does not repeat a line the history already
  holds for that release and day: warnings are written once.
