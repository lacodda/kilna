# 0161 — A build remembers the variant it was made in

Date: 2026-12-22
Status: Accepted

## Context

A short wears a variant of the space's style: the one given by hand, or the
one the round gives the day it goes out (ADR 0090). The look is asked of the
style every time it is drawn, so the sample on the Build tab is always
today's. The file in the short's folder is not: pick another variant, or move
the release a day, and the built file still wears the one before. Nothing
said so, and the two were shown on one tab as if they were one short.

To say it, kilna has to know what a file was built in.

## Decision

- **A table of builds, `short_build`, written when a build is done**: the
  short, the file and the variant's key. The variant is the one the builder
  was handed, not the one worn when it finished.
- **A file is known by its size and the moment it was last written**, not by
  its path. A rename and a move of the media folder leave both as they were;
  a render by something else changes them, and then nothing is claimed.
- **Every build keeps its row**, so an earlier one chosen as the finished
  file again is still known for what it is.
- **It is a record of a file, as what was heard in one is (ADR 0071)**: past
  the log, never merged or exported. An undo after a build takes back what
  the person did last, not a note kilna made.
- **Only the variant is compared.** An edit of the style itself is not told
  apart: the tab says the build and the *choice* have parted.

## Considered

- *A field of the work* (`short_built`): it would travel for free, but every
  build would be an edit in the log, and `Ctrl+Z` after one would undo the
  note.
- *A file beside the build*: the folder is the person's, and a sidecar is
  one more thing in it to be moved apart from its video.

## Consequences

- A build made before v0.267, or outside kilna, has no row. The tab shows it
  without a variant and warns of nothing.
- A copy of the video that does not keep the time of its writing is a file
  nothing is known of.
