# 0200 - A comparison stands beside both versions, and can be followed

Date: 2026-12-25
Status: Accepted

Extends 0194.

## Context

A comparison is asked about two versions (0194), but the critique it was kept as
knew only the open one. It stood beside that version alone, could not say what
it was compared with, and its advice - these lines from v5, the chorus from v4 -
had to be read in one place and carried out in another, line by line.

## Decision

- The chat of a comparison remembers both versions, also where the second was
  not named and was found by the lineage. What is kept from it says so
  (`meta.about`, `meta.against`), and stands beside either.
- It also says which chat it was said in (`meta.chat`), as does every review an
  action writes. The link is offered while the chat is there.
- The two can be put together by the review. Lines are read out of the prose by
  the numbers of the versions: a passage quoted under a heading that names one of
  them, and a row of the table that takes a part from one. A quoted line decides
  over the table.
- What the review leaves open stays open. The window opens with those lines
  waiting, and nothing is saved until each is picked.

## Consequences

- The answer stays prose. No block of data is asked of the model, so a review
  written by an agent or by hand is followed the same way if it names the
  versions.
- A review that quotes loosely picks fewer lines, never wrong ones: a line has to
  be the version's own but for case, punctuation and stress marks.
