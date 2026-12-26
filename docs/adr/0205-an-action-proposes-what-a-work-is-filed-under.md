# 0205 - An action proposes what a work is filed under

Date: 2026-12-25
Status: Accepted

## Context

An agent has been able to propose a work's title, tags, marks, tier and
collection since v0.185 (ADR 0105): each is shown as it is and as it would
become, and kept one by one. An action of kilna's own could not. It could score
a song and rewrite it, and the shelf the song goes on was still set by hand,
field after field.

## Decision

**`"produces": "properties"`** asks for what a work is filed under. The answer
ends in a block kilna reads with the reader an agent's package goes through, and
becomes the same proposal: nothing about showing, keeping or undoing it is new.

- **Only what can be told from the text is asked for and read:** title, tags,
  marks, tier, vibe, collection. How finished the work is, its status, its star
  and its day in the plan are the author's to say, and an answer that names them
  is not listened to.
- **The words to choose from go with the question:** the tags in use, the
  marks, the tiers of the kind, the vibe's lines and the collections, sixty of a
  kind at most. A tag the space already has is asked for before a new word.
- **A tier is proposed with its reason**, as every tier held by hand has one
  (v0.185), and the score is left as it is.
- **No block means that everything should stay.** A block that names only words
  the space does not have says so under the answer.

## Consequences

- An agent is told to answer such a skill with `propose_work`.
- No shipped profile has the action yet: it is added with its place in the
  menu, which waits for the mockup of v1.39.
