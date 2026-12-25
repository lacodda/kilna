# 0199 - A profile says which texts are read together

Date: 2026-12-25
Status: Accepted

Extends 0001, 0198.

## Context

The Versions tab showed one role at a time, and beside it only what was written
about it: a review, a critique. A lyric and the style prompt it is sung to are
two texts of one song, and going from one to the other meant leaving the first.
So are a chapter and its outline, a script and its notes.

Any role could be offered beside any other. For a song that is five, of which
one is worth seeing with the lyric.

## Decision

- A role may name the roles it is read `beside`. The pair works from either
  side, so naming it once is enough.
- What comments on a role is offered beside it as before, and is not named.
- One thing stands beside the text at a time. Which, is remembered for a kind of
  work; until something is chosen it is the commentary.
- The other text is shown by its main version, then the current, then the
  newest. It has its own sitting, and is edited where it stands.
- A profile written before the field takes the shipped pairs. A list its owner
  emptied stays empty.

## Consequences

- The mark that hid and showed the commentary is now the one that chooses what
  stands there.
- A lyric's section is not tied to a line of the style prompt. Prompts name the
  parts of a song inside a sentence, if at all, so there is nothing to tie it to.
