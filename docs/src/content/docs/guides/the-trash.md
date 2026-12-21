---
title: The trash
description: How deleting works in kilna — the undo in the message, the Trash screen, what comes back with what, and the only two actions that are final.
---

Nothing in kilna is lost by pressing a button. Deleting a work, a version, a
score, a release, a note, a scene, a stretch of a short, a comment, a style, a
collection or a playlist moves it to the **Trash**, where it waits until you
decide otherwise.

That is why kilna never asks _are you sure_. A confirmation dialog charges a
click every time to protect against the rare mistake; an undo charges a click
only when the mistake actually happened.

## One gesture, one undo

One thing you asked for is one step for **Undo**, however many things it
made. Keeping an assistant's package - a work, its versions, its board -
making a clip from a song, which makes the clip, its link to the song and its
release, or settling a section of the canon: one press of `Ctrl+Z` takes all
of it back, and the message says it by what you asked for - _Taken back:
keeping the assistant's proposal_ (v0.230). A gesture that holds
something undo cannot take back - a file carried into the workspace - is not
offered at all, rather than taken back by half. Press it again and the gesture
before that goes back (v0.232); a thing you have just put back from the
trash by hand is not counted as a step, and one put back long after it went is:
undoing that throws it away again (v0.239).

A work is never left without its text by any of this. Throw its current
version away and the newest one left in the same role takes its place; bring
it back, and it is the current one again.

## Two ways back

**The message.** Every deletion announces itself in the bottom right with an
_Undo_ button. Clicking it puts the thing back immediately — and reopens what
was closed, so undoing a deleted work returns you to its card.

**The Trash screen.** Once the message has faded, the entry is still in
**Trash** in the sidebar. Each row shows what it was, what kind of thing it
was, where it came from — a version's row names the work it belonged to, and
carries that work's cover — and the day and time it went. **Restore** on the
row is the same action as _Undo_, available for as long as you want it.

A trash a few months old holds a hundred entries or more. The box at the top
finds one by its name or by the work it came from, and the chips narrow the
list to one kind - works, notes, files, versions - with how many of each
there are.

**Several at once** (v0.239). Tick the rows - with `Shift` held, everything
from the last one ticked - or the box over the list for all that is shown, and
**Restore** at the foot brings them back together. The order does not matter: a
version ticked with its work waits for the work and follows it. One that still
cannot come back is named, with why.

## What comes back with what

Deleting a work takes everything hanging off it: its versions, scores,
releases, notes, scenes and assets. Restoring it brings all of them back, under the
same identifiers they had — including the pointer to whichever version was
current — so links and references still resolve. A round trip through the
trash is not an edit: timestamps are what they were, not what they would be
if the rows had been recreated.

A **style** comes back with its reference pictures. A **file** taken off
what it was attached to - a cover, an attachment, a style's reference, a
card's picture - waits in the trash by itself, with its bytes, and comes back
where it was.

Deleting a **collection** does not delete the works in it. They lose their
membership and stay where they are; restoring the collection puts them back
into it. Works you moved to another collection in the meantime keep the
collection you moved them to — restoring returns the collection, it does not
overrule decisions you made afterwards.

### Originals of pictures written as WebP

With **Keep pictures as WebP** on (v0.260), each picture kilna writes again
leaves its original here, as an **Original picture**: its name, the work it
lay in, its size and its WebP's. **Restore** puts it back where it lay, points
everything at it again and removes the WebP, unless you changed the WebP
since; the picture is then kept as it is for good. Its place must be free -
a file you put there since is never written over. The originals take their
room on the disk until you delete them for good or empty the trash.

### Restoring a child needs its parent

If you delete a version and then delete the work it belonged to, that version
has nowhere to go back to. Its row in the trash is greyed out and its
**Restore** cannot be pressed — but it still says why, on hover and when you
reach it with Tab. Restore the work first and the version can follow.

## The two final actions

Everything else in kilna is reversible. These two are not, and are the only
places still guarded by a question:

- **Delete for good**, in the menu of a row or at the foot for the ticked ones,
  removes entries from the trash permanently. Doing this
  to a work also clears the entries that only made sense underneath it — a
  version whose work will never return could never be restored either. The
  question names the entry, or says how many there are.
- **Empty the trash** clears every entry of the open space at once. The
  dialog says how many entries that is before you commit.

Both questions are answered with a button, not by clicking beside them: a
stray click leaves the question open rather than deciding it either way.

Neither is done for you: kilna has no retention policy that quietly discards
old entries. The trash grows until you empty it, and that is the intended
behaviour — a tool that deletes your deletions on a timer is a tool you cannot
trust with the ones you have not looked at yet.

### What stays after the final action

Emptying the trash removes the thing itself, and the files it held — a
purged work's covers and frames, a purged style's pictures — leave the
workspace's `media/` folder with it, unless something still in the
workspace uses the same file. A purged work's folder on disk goes too when
there is nothing in it - one you emptied by hand while the work waited here
(v0.172); a folder with a file anywhere in it stays. What remains is a bare
trace —
which row it was, when it went, and whether it came back since — with none of
its contents. kilna keeps that trace so that _deleted here_ can be told apart
from _never here_: an [import](/kilna/reference/data/#import-from-a-predecessor)
that meets a title you threw away leaves it where it is instead of bringing
it back, and the same record is what a future merge between two copies of a
workspace will rely on. The trace is not shown anywhere and cannot be
restored from; it is a fact about the past, not a second trash.

## The trash belongs to a space

Like works and notes, trash entries belong to the
[space](/kilna/guides/spaces/) they were deleted in. Opening another space
shows that space's trash, and emptying the trash empties only the open one.
