# 0155 — a picture of a work out a while is kept as WebP

Date: 2026-12-21
Status: Accepted

## Context

A space's pictures are what its works were made of: stills a generator
gave, renders, frames of scenes, references. On a real channel's folder
they are 14.3 GiB of 86.7 GiB, a sixth of it, most of them JPEGs and PNGs
written by generators at the largest quality they offer.

Written again as WebP, 75 of them, picked across the folder, came to 19%
of their size: a photograph lossy at quality 90 measured 42.5-44.4 dB
PSNR against its original, and nothing told them apart at full size.
Fourteen of the 75 were PNGs carrying a generator's words, which a WebP
cannot keep. Across the folder that is about 11 GiB.

A picture renamed is a picture gone for whatever reads it by its name.
While a work is made, its pictures are read by other programs: a video
editor's timeline holds the stills of an audio release, a montage script
walks its `raw` folder, a 3D scene loads its references.

## Decision

**A space that asks for it keeps the pictures of a work out a while as
WebP. Each one is written beside its original, everything that named the
original names it, and the original waits in kilna's trash.**

- **Off until asked.** **Settings → Files → Pictures** has the switch.
  Turning it on first shows what it would write and free now: every
  picture that would be written is counted, and nine of them, spread
  over their sizes, are written to read what the rest come to.
- **Only a work out a while.** A work's pictures are written once it, or
  anything made from it, has been out fourteen days and nothing made from
  it waits to go out (the same reading as the cloud's rules, ADR 0118).
  A work being made keeps its pictures exactly as they are.
- **Only the pictures a work's Files tab lists in its folder**, and of
  those, not what the work wears, was tried for its cover or is finished
  as, nor what its kind's rule for the finished file could take; not a
  picture of the channel's mark, nor one written into a note's text; not
  a file with a second name on the disk. kilna's own `media/` is not
  touched: it is a hundredth of the space.
- **What a WebP cannot carry is kept as it is** (ADR 0154's converter):
  sixteen bits a channel, an animation, a generator's words, a colour
  space other than RGB, or a picture a WebP would not make a tenth
  smaller. Such a picture is remembered, with how it stood, and looked at
  again only when it is written again.
- **A photograph is written lossy at quality 90**, graphics and
  transparency without loss, with its colour profile, EXIF and XMP; the
  WebP keeps the original's date.
- **The original is held, not deleted.** It moves to the space's own
  `originals/`, and the trash lists it beside what was deleted: restore
  puts it back, points the records at it again, removes the WebP if it
  stands as written, and keeps the picture as it is from then on; delete
  for good, or emptying the trash, frees the place. The holding is a
  record of the machine, as a file's path is: never logged or merged.
  So an original has commands of its own beside the trash's, which
  record each gesture for undo and replay, and undo does not reach it.
- **The cloud follows.** A picture the cloud holds gets a transfer that
  replaces its copy: the WebP goes up first, and only once it is there is
  the original's copy taken away.
- **A platform gets a JPEG or a PNG.** A cover that is not one - brought
  in as WebP, say - is handed to a publishing plugin as a copy written for
  it.
- **The sweep runs while the window is open**: two minutes after it
  opens, every six hours after, and at once when the switch is turned on;
  at most three pictures at a time, half the machine's threads at most.

## Consequences

- The disk gets its place back only when the trash is emptied. The
  dialog says so, and **Settings → Files → Pictures** says how many
  originals wait there and what they take.
- A work's pictures change their endings a fortnight after it goes out.
  Anything outside kilna that names them - an old project file - finds the
  WebP beside the place, or the original in the trash.
- A picture brought back is never written as WebP again, unless it is
  written again itself.
