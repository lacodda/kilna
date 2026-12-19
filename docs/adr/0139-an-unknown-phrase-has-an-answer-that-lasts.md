# 0139 — An unknown phrase has an answer that lasts

Date: 2026-12-19
Status: Accepted

## Context

A style prompt is read against the dictionary of sound (v0.94), and a tag the
dictionary lacks is said to be unknown, to be kept or explained. Read over a
few years of one person's prompts and trials, that came to more than 4,700 tags.
Among the commonest was "female vocals", in 38 songs, beside the dictionary's
own "female vocal". Some 4,000 of them were said in one work only. There were
two answers - add it, have it explained - and no way to say that a tag is
neither, so every reading listed all of them again, and the few that mattered
stood among the rest.

## Decision

**A phrase is one phrase in either number.** A tag is looked up as written,
then with its words in the singular, in a tag line and inside a sentence
alike. It joins case, hyphens and spaces as a difference of spelling.

**A tag close to a phrase says which.** Close is: one has all of the other's
words, at least two are shared, and they are at least half of the longer. The
phrase is offered to be written instead, never taken silently - a word more
may be the point of it. Of two as close, the one that adds nothing the person
did not write wins.

**Set aside is an answer that is kept.** `phrase_aside` holds the tags the
owner said are not for the dictionary, per composition, as the dictionary
compares phrases. One is neither known nor unknown in any text. It is not a
dropped style: that would put a phrase nobody wants into the dictionary, under
a type somebody has to choose. Setting aside is a gesture however many were
ticked, taken back by one undo, and what is set aside is a list with a way
back.

**A long list opens on what repeats.** Over forty tags, the list starts at
those in two works or more, and nothing is ticked in it: an act on several is
on the ones chosen.

## Consequences

- Texts written before say fewer unknown tags at once, with nothing rewritten
  in them: what a song was generated from stays as it was sent.
- The plural is English and simple. The generator is written to in English;
  an irregular plural is still another word.
