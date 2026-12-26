# 0212 - A space follows the type it was made of

Date: 2026-12-26
Status: Accepted

## Context

A type (ADR 0079) is a profile kept under a name for making spaces of. The space
got a copy of it and the two never met again. A status added in the first
channel had to be added by hand in the second and the third, and the type itself
could only be saved anew under another name, with nothing made of it knowing.

A profile already stands on a base and follows it (ADR 0087, ADR 0209): what its
owner never touched is renewed, what they said is theirs, and where both spoke
the base's word waits as an offer. A type is exactly such a base, one the person
wrote.

The styles were left out as well. They are rows of the space and not a part of
its profile, so a new space began with an empty dictionary.

## Decision

**A type is one more layer of the base.** A space made of a type holds in
`profile_type` the type as it was last taken: its id, its name, what it stands
on and what is laid over that. What the profile is compared with is the type
over the profile kilna ships today, so a space follows both, by the one ledger.

**The space takes the type's new words when it is opened.** Not when the type is
renewed: another space may be on a drive that is not here, or open on another
machine, and one database must not write into the rest.

- An entry nobody touched in the space is renewed. One its owner changed stays,
  and the type's version waits among the offers in Skills and Profile.
- The renewal is one gesture, `profile.renew`, in the history and the undo. One
  taken back is not made again by itself; it can be asked for.
- A space can be told to stop following (`pinned`). It keeps its place on the
  type, so it can be told to go on.

**A type is renewed from an open space, thing by thing.** What the space has
otherwise is listed as entries added, reworded, taken out or moved, each with a
tick. `profile::changes` names the differences and writes the ones picked. The
type keeps what it said before, once, so a renewal is taken back in one press.

**The styles go along with the type.** Its document lists the bricks the space's
owner wrote or reworded and the ones packs gave. Their sample pictures are kept
once each by content beside the types, not in the document: a file of a type
holds words. A brick given by a type knows it (`source` `type:<id>`), is
restored to it, and is renewed while it reads as it was given. A style the type
lets go of stays in the spaces that have it.

**A deleted type is marked and swept at the next start**, so the undo puts back
all of it with its pictures.

**"Change the base" offers the person's own types** beside the shipped profiles.
That is how a space made before this, or one the type was saved from, starts
following it.

## Consequences

- One renewed type reaches any number of spaces, each on its own day. The dialog
  says what will happen to each before anything is written.
- The offers of a space made of a type are the type's as much as kilna's. What
  the type took out of the shipped profile can still be brought back from there.
- A type and a space of different kinds do not renew one another: nearly nothing
  of one is in the other, and what is would be lost.
- A type saved before v1.40 is a whole document and is followed by nobody until
  it is renewed once.
- The space a type was saved from is not made to follow it. Its owner may be
  going to change that space alone.
- A type is of this machine. A space moved to another one stands on the type as
  it last took it, and says that the type is not there.
