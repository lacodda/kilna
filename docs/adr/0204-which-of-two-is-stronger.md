# 0204 - Which of two is stronger

Date: 2026-12-25
Status: Accepted

## Context

A work is scored alone, axis by axis (ADR 0002). Two hundred songs scored over a
year are scored by a year of different days, and near the top the numbers stop
telling them apart. Asked which of two songs is stronger, a person answers at
once and mostly the same way twice.

## Decision

**kilna shows two works of a kind by their texts, and the person says which is
stronger** - or that they cannot tell, which is an answer: the two are close.

- **An answer is a row, the order is a reading.** `pairing` keeps the two works,
  the versions that were shown and the answer. Strengths and places are worked
  out when they are read, so an answer taken back leaves nothing behind.
- **The strengths are Bradley and Terry's**, not a running rating such as Elo:
  the order the answers came in has no say, and neither does a replay of the
  log. Every work starts with half a win and half a loss against an average one,
  so a single answer makes nothing infinitely strong.
- **A work has a place from its third answer.** Equal works share one.
- **The score is not changed.** The place stands beside it. Where the two are
  further apart than a fifth of the works that have both, and than five places,
  the work is marked: one of the two is worth another look.
- **The works come into it one after another, the best scored first**, and each
  is asked about until it has a place, against one it has not met and stands
  closest to. An answer that could be foretold says nothing. Which of the two
  stands first goes by turns. Asking evenly was tried first, on a copy of a space
  with 217 songs: 150 answers put none of them in a place.
- **Only texts of one role are held against each other**: the lyrics of one song
  are not stronger than the style of another.
- An answer is about the works. It still counts when the text is rewritten; the
  versions are kept so that a later rule can weigh it.

An answer is a gesture, logged, replayed and undone. It is not a line of the
journal: twenty of them are one sitting. It goes to the trash with either of the
works and comes back when both are there. A parcel leaves it behind, as it leaves
everything that is about another work of the space.

## Consequences

- A work takes about three answers: a sitting of twenty puts eight in order, a
  hundred and fifty put fifty. The order is built from the top down, so it is of
  use long before the last work has a place.
- Rules that hold two new works against each other place half as many again in a
  sitting, and on a model with noisy answers put 6 pairs of 10 the right way round
  where this one puts 8 to 9: they ask what says little.
- The screen shows neither name nor score until the answer is in, and says
  after it what moved. A sitting is counted by the answers there are, so one
  taken back from anywhere in the window is one not given.
- The place is three columns of the catalogue, off until asked for. A list put in
  the order of its places draws them while it stands so: an order that does not
  show what it is by reads as none, and turning a column on writes the profile.
