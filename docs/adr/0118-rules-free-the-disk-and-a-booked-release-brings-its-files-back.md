# 0118 - Rules free the disk, and a booked release brings its files back

Date: 2026-12-15
Status: Accepted

## Context

ADR 0113 gave a space a cloud and a way to free the disk one file, or one
work, at a time. A person with four channels and a month folder each month
does not free files one work at a time: they want "the raw takes of what went
out a month ago" gone, without walking every card, and they want to know what
the space takes before they decide. And a file freed must not be missing on
the day it is needed: a release booked for Friday whose cover and finished
file are only in the cloud is a release that fails at its slot.

## Decision

**Rules are the profile's.** `files.cloud.rules` lists rules, each naming
works by status (none is any), by `after_days` since the work last went out,
and the folders inside a work's folder whose files go (masks as for hidden
names; none is every file). A file is freed when any rule names it. Rules
travel with the profile, so a second machine frees by the same ones.

**Age is "went out", else "changed".** A work went out when it, or a
publication made from it, was released: the latest `released_at` of both
counts. A work never out counts from its `updated_at`. Days are calendar days.

**Two things no rule frees.** The files of a work with any release still to
go, its own or a publication's, and the cover the work wears. Rules free
nothing while the space has no cloud place.

**What the rules would free is read, not kept.** `storage_summary` walks the
media folder once on a connection of its own (`alongside`), so the shared
lock is not held for the seconds a large space takes. It answers what the
files take here, in the cloud too and only there, the heaviest works, the
disk's free space (`fs4`, because `unsafe` is forbidden in the crate), and
the files the rules name with what of them must go up first. The window
reads it when **Settings → Files → Storage** opens and on **Read again**,
never on a transfer event: a heavy read on every finished upload would cost
more than the figure is worth.

**Freeing by the rules runs in the window.** A freed file is kept by its
picture, and only the window draws one (a clip's frame is a video
element's). With `files.cloud.automatic`, the shell looks a minute after the
window opens and every six hours after, and frees what the summary names;
pictures are drawn four at a time. With the window closed nothing is freed,
and nothing is lost: the rules name the same files the next time.

**A booked release brings its files back.** The cloud runner asks, every ten
minutes, for the releases of the space that are not out and whose slot is
within three days. For each, the cover the work wears and its finished file,
when only the cloud holds them, are queued back. The finished file is the
chosen one, or, chosen by the kind's rule, the newest the cloud holds by its
recorded time, and only when it is newer than the one on the disk: a stale
copy never pushes out a newer render.

**Several files at once is the Files tab's.** Files are chosen by a box, by
Ctrl and Shift with a click, and Ctrl+A by the key's place (`event.code`),
so a Russian layout works. A move into a folder is one gesture,
`file.moveAll`, undone by the same path as naming by the template; marking
pictures as cover candidates is `asset.markCandidates`, whose undo lets the
records go and leaves the files. A file the cloud holds is refused a move:
its copy there keeps the steps it went up at.

## Consequences

- The summary is a snapshot; it says so by its button, and a person who
  changed the rules saves the profile and reads again.
- A space with automatic freeing and a window that stays closed for weeks
  frees nothing in that time. That is the cost of keeping pictures.
- Moving a file the cloud holds is not offered until storage can move a
  file there as well; until then the gesture says why it stays.
