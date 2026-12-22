# 0175 - Undo has no dead ends

Date: 2026-12-22
Status: Accepted. Amends ADR 0131 (what stops the walk).

## Context

ADR 0131 let undo stop at a change that cannot be taken back and name it. That
was right for a chain of edits, and wrong for the kinds that stopped it. A file
dropped on a work, a plugin's run, statuses recomputed or the trash emptied
each closed the undo of everything done before, though nothing before stood on
them. A day's work holds a dozen of those.

## Decision

1. **What can come back does.** A file that arrived goes to the trash with its
   bytes. A recount keeps the statuses it replaced and is not followed by
   another recount when undone. A kept take waits again, with the files it
   brought. A line of the dashboard is a thing of the trash like a note.

2. **What cannot come back, and nothing stands on, is stepped over**:
   `take.offer`, `trash.purge`, `trash.empty` (`undo::stepped_over`). A plugin's
   offer is nobody's gesture. What a purge took was in the trash already.

3. **A deletion that was purged stops the walk.** It is a change a person made,
   and its undo is gone. Naming it is honest; passing it in silence is not.

4. **What the log does not hold offers itself back where it happens**: a
   proposal turned down, a question cleared, a source of packs, a type of
   space. They belong to a chat or to the machine, and Ctrl+Z stays the
   workspace's.

5. **What leaves the machine is remembered or asked about.** A change to the
   channel's playlists or to who can see a video keeps how it stood, and is put
   back by the same plugin. An answer posted, or a playlist made there, asks
   first and says that kilna cannot take it back.

## Consequences

- Entries written before v1.9.2 carry no `assetId`, `before` or `files`, and
  stop the walk as they did.
- A replay makes no files, so it plays an arrival and its undo as nothing.
- How a channel stood is kept by the window, not in the space: after a restart
  the reading is newer than the memory, and putting back would guess.
