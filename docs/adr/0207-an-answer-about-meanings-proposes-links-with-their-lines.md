# 0207 - An answer about meanings proposes links, each with its line

Date: 2026-12-25
Status: Accepted

## Context

Two actions of the Studio profile look for a meaning told twice in other words.
**Meanings** reads a song against the songs that went out and proposes words for
the register with the works they are in (ADR 0052). **Neighbours in meaning**
reads it against the works standing closest and answered with a text, kept as a
version in a role of its own: to have the register know what it found, the
person named each work by hand.

A proposal about an entry the register already has could also change more than
was meant. The instruction showed a strictness and a note for every word, so an
answer that followed it offered to write its evidence over the author's note.

## Decision

**Neighbours in meaning produces `words`, as Meanings does.** Its reasoning is
the answer in the chat, its links are the package under it.

- **A link carries the line that says it there** (`works: [{title, line}]`). It
  is what the person judges the link by. kilna shows a line only when the work's
  current text says it, whatever the case, the stresses and the stops: a quote
  that is not in the text is no evidence, and the link is then shown bare.
- **The line is not kept.** The text may be rewritten, and the register would
  quote a line that is gone.
- **For an entry the register has the instruction asks for the works alone.**
  Another field still changes the entry when an answer gives it, and the change
  is shown before it is kept.
- **A work already named for the entry is left out** of the proposal, and an
  item that would change nothing is not offered under an answer.
- The `neighbours` role no longer ships. A space that has it keeps it, with what
  was filed there.

## Consequences

- A second run on the same song offers only what is new.
- Works that join an entry are shown with a plus and no "was": they take the
  place of nothing.
