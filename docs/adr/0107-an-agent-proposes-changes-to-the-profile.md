# 0107 - An agent proposes changes to the profile

Date: 2026-12-14
Status: Accepted

## Context

The profile is the owner's document: the kinds and their statuses, the marks
and stages, the fields, the vibe's words, the skills with their methods, the
hours of the rhythm. Since ADR 0016 an agent outside the window proposes
works, notes, scores and the rest, and the person keeps them in one click.
The profile was the exception. An agent that was asked to tighten a skill's
method, or move the rhythm's Saturday hour, could only say what to change
and leave the person to find the place in the editor - or write the
database directly, which nothing showed beforehand and nothing took back.

The whole document is too much to propose. A profile with its methods runs
to hundreds of lines, and a proposal of all of it would hide the one line
that changes. Worse, keeping it would carry back whatever the person
changed elsewhere in the meantime.

## Decision

**`propose_profile` proposes changes to pieces of the profile, each named
by a path. `profile` reads them.**

- **A piece is named by a path.** The path is its steps joined by `/`. A
  step into an object is a field's name. A step into a list is the `key` of
  an entry - every list the profile keeps entries of is keyed, so an entry
  is the same wherever it stands - or, in a list without keys, a place
  counted from 0. `prompts/critique/method`, `marks/for-shorts`,
  `rhythm/hours`.
- **`profile` reads the outline or a piece.** Without a path it gives an
  outline: each part with the keys of its entries. With a path it gives
  the piece as `propose_profile` takes it. A path that names nothing is
  refused with what is there instead.
- **A change says what the piece becomes.** It gives the whole piece, or
  `null` to take it out. An entry new to a list goes at its end with the
  key its path names. A key that disagrees with its path is refused. A
  path is a place in the document as it is, not a shape to build: every
  step above the piece must be there.
- **Checked as the editor checks.** The document the changes make is read
  back as a profile and held to the profile's rules. If it is not a profile,
  breaks a rule, or loses part of what was said (a field the profile has no
  place for), the call is refused and the problem is named. What each piece
  becomes is stored as the profile reads it back, so the card shows what
  will be kept.
- **Shown as it is and as it would become.** The card lists each change by
  its path and compares the piece line by line: a method is markdown, and a
  list is laid out a field to a line. The person keeps it whole or change by
  change (`change:N`).
- **One edit of the profile.** What is kept is the same `profile.update` the
  editor makes, so one undo takes it all back.
- **A piece that moved refuses the card.** Each change carries the piece as
  it stood when it was proposed. If that piece has changed by the time the
  card is kept, the card is refused and names the path. Keeping it would
  quietly undo whoever moved it. The agent reads the piece again and
  proposes anew.
- **A proposal is for its space's profile.** A card for another space's
  profile is refused in this one.

## Consequences

- A skill's method, the rhythm's hours, a mark, a stage or a field can be
  changed by an agent and reviewed before it lands, the same way a work's
  properties are (ADR 0105).
- Only the pieces that change travel, so a long method does not hide a
  one-line change, and changes made elsewhere in the profile survive.
- The paths follow the document's own shape. If the document gains a list,
  its entries are addressed by their keys at once; a list without keys is
  addressed by place, which moves when an entry before it goes.
- `proposals` lists a profile card's `changes` by path, each with whether it
  was kept.

Amends ADR 0016 (an agent outside the window proposes).
