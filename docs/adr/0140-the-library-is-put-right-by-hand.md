# 0140 — The library is put right by hand

Date: 2026-12-20
Status: Accepted

## Context

An entry of the library is found by its names when a card is proposed (ADR
0066), and the rule errs in two ways. Two works of one name are taken for
one when the answer leaves the author out: a card about the film "Solaris"
lands on the entry of the novel. And one work named in two scripts is kept
twice when the years are not said: "Kelly Reichardt" and "Келли Райхардт"
are two authors to it. The first could not be put right at all - a card's
link was set when it landed and nothing changed it - and neither could the
second, short of rewriting every card by hand, since an entry a board links
to is not deleted.

Beside it, a card's chips went to the work's phrases with a press and its
quote did not, though the quote is the part most worth keeping, and the one
whose source has to come along.

## Decision

**A card is put on another entry, never on none.** The link is a part of the
card an edit names (`CardPatch.note_id`), logged and undone as its other
parts are. What the card says stays: it was written about the right work.

**A new entry is written as typed, not looked for.** Writing one from a card
that stands on the wrong entry is the one place where the name must not be
trusted: it is what led there. Only an entry that reads exactly the same -
title, author and year - is taken instead of a twin.

**Two entries become one the way two words of the register do** (v0.171):
the open one goes into the one picked. What the picked one says of itself
stands; its blanks, its other titles, its tags and its text are added to from
the one that goes, every card is moved by the gesture a hand would make, and
links to the entry in other notes are led to the one that stays. It is one
named gesture, so one undo takes back all of it.

**A quote becomes a phrase only as checked.** A phrase is handed to a writer
word for word, with whose words it is; a quote from memory is left out of the
order for exactly that reason. Letting it into the phrases would be the way
round the rule, so it is refused there too, and the button says what is
missing. A phrase written before in the same words is signed if nobody signed
it, and never signed over.

Rejected: looking for likely twins and merging them unasked (that two authors
in two scripts are one person is a guess, and a wrong merge is two works of
culture lost in one); a tag on a phrase saying its quote was not checked (the
writer reads the words, not the tag).

## Consequences

- No migration: the column and its clock were there (0043).
- A card left naming nothing - restored from the trash after its entry went -
  can be given an entry again.
- The matching rule itself is as it was: it is right far more often than not,
  and what it gets wrong now has an answer.
