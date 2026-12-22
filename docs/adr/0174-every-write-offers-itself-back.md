# 0174 - Every write offers itself back

Date: 2026-12-22
Status: Accepted. Amends ADR 0131 (what undo walks through).

## Context

The core could take back almost every gesture, and the window said so for a
few dozen of them. Each screen had to remember to offer the undo, and most did
not: dragging the edge of a stretch, dropping a cover idea, settling a verdict
all looked final. Ctrl+Z would have taken each back, but not inside the field
the change had just been made in, where the key belongs to the browser and the
browser has nothing to do.

## Decision

1. **The offer belongs to the write, not to the screen.** `useAppMutation`
   asks the log what can be taken back once a write lands. If that change was
   made after the write began, it is offered. A write that recorded nothing
   says nothing.

2. **Better words win.** A screen that says what it did keeps its sentence,
   and the button is put on it. One that offers the undo itself is left alone.
   For the rest the log names the change.

3. **One line.** Quick edits replace each other's line instead of stacking.
   Ctrl+Z reaches the ones before.

4. **A field with nothing unsaved gives the key up.** While it holds words
   nobody saved, Ctrl+Z is the field's. Just stepped into, or just saved, it is
   the workspace's. Dialogs and editors keep the key.

5. **A write made past `useAppMutation` is named in a test, with why.**

## Consequences

- Every write costs one more read of the log.
- Text that saves itself writes straight to the backend and raises no line: a
  line every few seconds of writing would be noise.
- A kind of operation that cannot be reversed still offers nothing.
