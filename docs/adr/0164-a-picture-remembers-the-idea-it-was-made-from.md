# 0164 — A picture remembers the idea it was made from

Date: 2026-12-22
Status: Accepted

## Context

A cover is built from one idea at a time. Taking the next idea in changes the
cover, and the pictures a generator already gave stay among the candidates of
the work with nothing saying which idea each was of. The shortlist shows ideas
as small squares (v1.0), and an idea is recognised by the picture it became,
not by its number.

## Decision

- **A table, `idea_picture`: the file and the idea.** It is written when a
  cover or a candidate is attached to a work, and names the idea the cover is
  built from at that moment - the one whose words and scene the constructor
  holds, the same rule the window rings the current idea by.
- **Nothing is claimed when no idea matches**: a cover written by hand, or an
  idea edited after it was taken in.
- **It is a record of a file** (ADR 0161): past the log, never merged or
  exported, gone with either of the two.
- **An idea is shown by the work's cover when that was made from it**, by the
  newest of its pictures otherwise, and by its own colours when there is none.
- **The migration names what is plain already**: the cover of a work still
  built from an idea of its own board, when the picture came after the idea.

## Considered

- *A column of `asset`*: it would travel with a parcel, while the ideas of a
  board travel by ids of their own, and the column would name an idea that is
  not there.
- *The work's cover for the current idea only*: the picture would jump to the
  next idea with a press, which is the wrong picture under a right name.

## Consequences

- A picture restored from the trash has lost its idea and is a candidate like
  any other.
- A picture made for one idea and brought in while another is in the
  constructor is counted for the other. There is nothing in the file to tell.
