# 0196 - The register gathers words by itself

Date: 2026-12-25
Status: Accepted

## Context

A term gets into the register (ADR 0044) when a person enters it or takes it
from a proposal. What nobody noticed was never spent: a word in a third of the
songs stood in no list, and the owner asked for the register to walk over the
works by itself and collect such words.

Counting words is easy; telling a habit from the language is not. On a copy of
the owner's space (217 current lyrics) the words said by most texts are "знать",
"время", "один" - Russian, not a writer.

## Decision

**kilna reads the current version of every work and gathers the words more of
them say than speech would put there** (`words::gathered`, `register::gathered`).

- A word counts by the texts it is in, across its forms, not by how many times:
  thirty times in one song is that song's matter, and the check of its text says
  so (`words::repeats`).
- It is gathered when it is in at least 8% of the texts and at least four, and
  in three times as many as chance would put it in. Chance is read off the
  language pack's ranks (ADR 0053): a word at rank *r* is `0.08 / r` of all
  words said (Zipf), so a text of *n* words holds it with the probability
  `1 - (1 - 0.08 / r)^n`. Pronouns and particles are left out by a list.
- There are no ranks for a language other than Russian. A word of one is
  gathered by its share alone, from 20%, with the commonest words left out.
- Where a space has sung roles only they are read: the plots of clips repeat
  "camera", and no song does.

On that copy the rule gives some 80 words, two fifths of them already entered
by hand, and takes a tenth of a second.

**What is gathered is not a term.** It bans nothing and is told to no assistant
as spent. The person says what it is: a term, as strict as they like, or "not a
repeat". A word entered as a term, or dismissed, is not shown again; that is
decided when the list is read, so it answers at once and an undo does too.

**The count is a reading and is kept as one.** `gathered_word` and `gathering`
are not in the operation log and can be emptied: they are filled by the next
count. They are kept, not read each time, because a text is checked against
them at every pause in the typing, and because "new this week" needs to know
what was there before. A dismissal is a decision: `gathered.dismiss` and
`gathered.restore` are gestures, logged, replayed and undone. It is kept as the
word and not as its stem, which changes with the dictionary (it did in v1.38).

**The background counts** (ADR 0170): a minute after the start, then no more
often than every five minutes and only when something in the space has changed.
The same texts, by a digest of them, are not counted again. The database is
free while the words are counted. Only the open space is read: another is read
when it is opened. A profile can switch it off (`gather_words`).

**A text is checked for the gathered words** (`TextCheck.gathered`), apart from
its terms: kilna found them and nobody has called them spent. A run that is a
term's is never a gathered word's. Only a text the count reads is checked, and
a space that does not gather has nothing gathered, whatever was counted before
it was switched off.

**The screen is a facet of the register**, not a screen of its own: the words
are gone through one after another, and the next one opens when a word is spoken
of. The open word is in the address by itself (`?gathered=`), since it has no id
to be named by. The background tells the window nothing: the register asks again
once a minute while it is open, and a text is checked against the last count at
every pause.

## Consequences

- What the first count finds is no news, and neither is what the first count by
  a changed rule finds: `RULE` in `register::gathered` is raised with the rule.
- The word is shown in the form the texts say most, which may be an oblique
  case: the pack keys forms by stems and knows no dictionary form.
- A frequency list for English would let the same rule read English texts; the
  open ones found so far carry a share-alike licence.
