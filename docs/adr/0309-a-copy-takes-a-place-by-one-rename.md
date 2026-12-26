# 0309 - The way back from an alpha is a press, and a database is never missing

Date: 2026-12-26
Status: Accepted

## Context

A stable kilna put back over the data of an alpha cannot read it. The copies made
before the alpha are the way back (ADR 0192), and so far a person put them in
place by hand, several files at a time: each space's database, the log beside it,
and the application's own list of the spaces. A log left beside another database
is read into it, and a kilna that finds no list of the spaces makes a new one.

## Decision

1. Over data of a newer kilna the window opens with one screen, and nothing else
   of the application is started. It says which kilna opened the data, and
   offers to put it back, to open the copies, or to close. Any other start that
   fails is still told by a message of the system's own.
2. The last kilna that started leaves its version beside its words
   (`refusal.json`). A database says its shape and not who gave it.
3. Only what this kilna cannot read is replaced. A space the alpha never opened
   keeps the rows it has today.
4. Everything that can fail by itself is done first: the copies are written out
   beside the databases and checked, and each database is closed into one file,
   which SQLite does only when nobody else is at it.
5. A database gets a second name, `kilna.replaced-<moment>.db`, and then the copy
   is renamed over the first. At every moment there is a database in its place,
   the old one or the copy, and the old one is never deleted by kilna.
6. An error at any of them puts back the ones already replaced. An end of the
   program puts back nothing: the space opened last and the list of the spaces
   are replaced last, so kilna still does not start, and the same press does the
   rest.
7. Without a copy of the list, when that is a newer one's, or of the space that
   opens first, no copies are offered. Another space without a copy stays as it
   is, and is refused when it is opened.
8. The way back sets the update channel to stable; putting the alpha back sets
   it to alpha.

## Considered

- *Restoring by SQLite into the open file*, as a backup is put back in Settings:
  the database has a shape this kilna knows nothing of, and a power cut leaves
  half of one written over the other.
- *Moving the old file away and the new one in*: between the two there is no
  database, and a kilna started then begins a new list of spaces.
- *Keeping the old ones among the copies*: the oldest there are let go of, and
  these are to stay until a person decides.

## Consequences

- The screen is of use only in the stable line, and has to be in it before the
  first alpha is out.
- The manifest of a space and its files are not in the copies. An alpha must not
  raise the format of the manifest, and may add files but not rename those the
  stable kilna knows.
- On a disk without hard links the old database is copied, which takes its size
  and its time.
