# 0168 — A notice is read off what stands

Date: 2026-12-22
Status: Accepted

## Context

The bell counted two things that worked differently: warnings of the history,
which are rows marked read, and proposals, which are messages neither applied
nor turned down. Comments, draft facts and failed transfers were on neither
list. A line of the first kind led nowhere, one of the second could not be
marked seen, the menu said nothing, other spaces were silent, and the window
asked for all of it every thirty or sixty seconds.

## Decision

- **One shape** (`notices::Notice`): its source, its group (*waiting for you*
  or *went wrong*), the screen it is dealt with on, its space, what it is
  about and when the newest of it came.
- **A notice is not stored.** Each source is read off the rows it is about.
  What was answered is gone without anybody clearing it, and no notice can
  outlive its cause.
- **What is stored is how far the person has seen** (`notice_seen`): the id
  and the moment of the newest thing it said. What came later is new again
  and is counted, so *5 comments, 2 new* needs no mark on a comment.
- **Seen is not done.** A seen line stays, quieter, while the thing stands.
- **Things dealt with together are one line** - comments, draft facts, failed
  files; things answered one by one are one line each - proposals, questions,
  warnings.
- **A source is what is silenced** (`notice_quiet`), in every space.
- **Both tables are the application's**, not a space's. The bell reads every
  space of the machine, and a space that is not open is opened for reading
  only: no notice is worth a write into it. One of an older schema says what
  it can.
- **The backend watches the files.** Every two seconds it looks at the stamps
  of each space's database, reads again the ones that moved, and sends
  `app:notices` when what they have to say changed. It hears an agent in
  another process, which no hook of this one could.
- **The bell counts lines, the menu counts things.** Nine proposals are nine
  lines; five comments are one line and a five beside *Comments*.

## Considered

- *A table of notices, written by whatever happens*: every gesture that
  answers a thing would have to clear its notice, and each it forgot would
  light the bell for nothing.
- *A seen mark on each row*: a column in every table that can be noticed, and
  a write into spaces that are not open.
- *A watch of the file system*: a database is written through its log, whose
  events differ between the three systems; two stamps a space cost nothing.

## Consequences

- What is new - packs, updates, numbers that came in - is a third group with
  sources of its own, in v1.12; the menu's dot is there already.
- `unread_journal` is gone. A warning of the open space marked seen in the
  bell is marked read in its history as well, and the other way round.
- The chats and the boards no longer ask every half minute for what an agent
  proposed: they are refreshed by the same event.
