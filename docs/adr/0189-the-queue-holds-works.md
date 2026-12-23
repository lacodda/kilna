# 0189 - The queue holds works, and what is kept of it is a mixtape

Date: 2026-12-23
Status: Accepted

## Context

With one player for the window (ADR 0188), several works can be heard in a row.
A queue may hold files or works; it may live in the window or in the space. The
word "playlist" is taken by the playlists of a channel, "collection" by albums.

## Decision

1. An item is a work, with the name of a sound when one was chosen. Which file
   plays is found when its turn comes: the chosen one, else the one the work is
   finished as, the newest sound, the newest clip (v1.35). A moved folder or a
   new take does not break a queue.
2. The queue is a habit of this desk: it is kept in the window's storage, one
   per space, and is no part of the space's history.
3. What is kept under a name is a **mixtape**, a row of the space: journalled,
   taken back, synchronised. Its list is one JSON column, as it is made and
   changed whole.
4. Shuffling moves the rows that are still ahead. There is no hidden order:
   the list says what plays next.
5. Only a sound the queue put on leads to the next. One started by itself ends
   in silence.
6. A work with nothing to play is refused when it is put in, and passed by when
   it lost its sound since. A queue with no sound at all stops.

## Consequences

- With "repeat the queue", the second round goes in the order of the first.
- A work in the trash keeps its place in a mixtape.
