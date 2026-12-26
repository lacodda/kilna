# 0206 - Five old works a month tell how the marks moved

Date: 2026-12-25
Status: Accepted

## Context

A total of 82 given in March and one given in December stand in one list. The
person who gave them has heard and written a good deal in between, or another
assistant scores for them now, and nothing says whether an eight is still an
eight.

On a copy of a real space 353 of 360 scores were given by assistants. Over the 37
texts two of them had both scored, the later one stood 14 points under the other
on average: who scored told more than the text did.

## Decision

**Each month kilna asks for five old works to be scored again, by the text they
were scored by, with the old marks out of sight until the new ones are in.** What
lies between the two is the drift, axis by axis and month by month.

- **Nothing is stored for it.** The five are drawn by lot from the month and the
  work's id, so the same five stand all month on every reading. What was done,
  and how far the marks moved, is read off the scores. There is no flag on a
  score that was given for a calibration: it is a score like any other, and the
  newest word on the text.
- **Old is ninety days**, long enough to have forgotten the marks.
- **Only the same text counts.** A score remembers the text it read (v0.170). A
  work whose version was rewritten since is not asked for, and two scores of two
  texts say how the text changed and not how the measure did.
- **Any text scored twice that far apart counts in the drift**, asked for or not
  and whoever scored it, over the last year: the old mark and the new one stand
  in the same list.
- **Raters are told apart beside it** (`hands`): how the totals of one stand to
  another's over the same texts, whatever the time between. The first draft read
  the author's scores alone and had nothing to say about the space above.
- The drift is told and nothing is corrected by it. Shifting old totals by an
  average would make up scores nobody gave.

## Consequences

- The old total is not sent to the window before the new one is given.
- In a space younger than three months there is nothing to ask for, and two
  raters can still be held against each other.
- The screen takes a score on every axis or none: half of them make a total that
  says nothing beside a whole one.
- The same screen scores again the works whose place among the pairs (ADR 0204)
  is far from their score. They are named in the address, and what they stood at
  is read when it opens.
- The month's five are a finding of the dashboard, one a month for each kind:
  how many are left is said in it and is no part of what it is remembered by.
