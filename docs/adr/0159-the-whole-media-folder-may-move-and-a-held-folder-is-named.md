# 0159 — The whole media folder may move, and a held folder is named

Date: 2026-12-21
Status: Accepted

## Context

Moving a space's media folder (ADR 0112) took only the works' folders.
What lay under the old folder in no work's folder - a shared library of
seven gigabytes, a folder of 3D scenes, a recycle folder of another tool -
stayed, and when the old folder belonged to the space whole, the person had
to carry the rest across by hand, with every record naming a file there
left pointing at the old place.

The same move twice went back because a folder could not be renamed:
"access is denied", and nothing more. What held it was File Explorer,
watching a folder inside a work's folder that no window of it showed any
more. Restart Manager, the system's way to ask what holds a file, does not
see a program that holds a folder.

## Decision

- **The rest goes when asked.** The move dialog offers *Take what lies in
  no work's folder too*. Asked, each file or folder that holds no work's
  folder goes to the same place under the new folder - a folder that holds
  works' folders is gone into, and what it holds beside them goes. The plan
  lists each of them with its count; one that would land on something there,
  where a work's folder goes, or where one moves out of, is held, and the
  move with it. They move after the works' folders, in the same all-or-none
  step, the rows naming files in them follow, and the old folder, left empty,
  goes. One undo puts all of it back and makes the old folder again.
- **What the person saw is what moves, the rest included**: the plan is
  read again and refused if its moves or its rest read otherwise.
- **A refusal the system gives as a lock is told with its holder.** A move
  that fails with access denied, a sharing or a lock violation is marked; the
  command, with the space let go, asks what holds the folder and tells the
  refusal again: File Explorer alone with a sentence of its own (close its
  windows or restart it), any other program by its file name. Found nothing,
  the refusal stays as it was.
- **The holders are read in a process of their own.** Every handle on the
  system is read (`filelocksmith`, the way PowerToys' File Locksmith does
  it), and a thread that hangs on one is stopped - which may leave a lock of
  its process taken for good. So `kilna --holders <path>` reads them and
  answers in JSON, and the window waits for it at most twenty seconds. The
  crate keeps `unsafe` out of kilna's own code, which forbids it.

## Consequences

- The owner's move of a studio's folder carries `_shared`, `3d` and the like
  in one step, and their attachments keep working.
- A held folder costs a few seconds more to be refused, and says what to
  close instead of an error code.
- A program running elevated is not found from a window that is not; the
  refusal then reads as before.
- An undo leaves the new folder in place, empty, as it did: it may have been
  made by the person before the move.
