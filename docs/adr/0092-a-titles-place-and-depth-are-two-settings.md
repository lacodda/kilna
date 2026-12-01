# 0092 — A title's place and its depth are two settings

Date: 2026-12-01
Status: Accepted

## Context

A built frame (ADR 0049) said where the title goes with one of nine places.
Two of them were not places: *behind the head* was the top band with the
hero in front of it, and *over the hero* was the middle band with the title
in front. A title could not stand at the bottom behind the hero, or at the
top in front of it, and *the corner* was always the lower left one, so the
title and the channel's mark met only there.

The owner's list after v0.135 (FR-07 7.3) asked for the rest of the grid, a
diagonal and a scattered title, a named corner, a depth of its own - front,
middle, back, the back blocked without a subject - a colour for the title,
a ground typed as a colour, and frames of their own beside the eight
layouts.

Frames are stored in many places a migration of one table does not reach:
a cover, a frame under a track, a scene, an idea on the board, the log a
replay and an undo read (ADR 0082), a proposal waiting in a chat, a parcel
on disk (ADR 0081).

## Decision

**The place is geometry and the depth is apart.** `Place` holds the nine
cells of a three by three grid - a corner a small label, an edge a block, the
middle a line across - and four ways a title takes the whole frame:
vertical, diagonal, scattered, a poster band. `Depth` is `front`, `middle`
or `back`, on the frame beside the place, set by a layout as the rest is: the
masthead is the top band at the back, the poster's top line is behind the
head. Each place and depth writes its sentence and draws its blocks from the
same numbers, and the agreement test holds every place to every depth. A
band behind the subject is set huge - two fifths of the height - so what the
subject leaves of it still reads.

**Behind needs a subject.** `Framing::depth_for` reads a back depth on a
picture of nobody as the middle one; the window shuts that stop, and a cover
that has it anyway says so (`BehindDepthWithoutSubject`) with the fix. The
depth is a contract tag, `depth:front|middle|back`, where a title is
lettered.

**Old frames are read, never rewritten.** A frame is deserialised through
`Stored`: `behind`, `overlap` and `corner` read as the place and the depth
they meant, and a frame with no depth takes the one its old word implied.
What is written is always today's shape. One reading at the boundary
reaches every place a frame is kept, the log included, without a migration
of each.

**A ground is a brick or a colour, in one slot.** `bricks.background` reads a
plain string as a brick's id, as every ground was, and an object as a colour
of the cover's own (`Background`, untagged). One slot cannot hold both; a
frame's own bricks carry it as they carry a brick.

**The title's colour is said once.** `TitleColour` is contrast (as before:
off-white or black against the ground, nothing without one), harmonious, or
a colour of its own. It fills a lettering's `{ink}` where the lettering has
one, else the title's sentence says it.

**A saved frame is a brick.** The `framing` form keeps a frame on a brick of
a type made of frames - Studio's *Frame composition*, retired since v0.88 and
brought back in that form. The constructor offers such bricks after the
eight layouts; picking one copies its frame, as a layout's defaults are
copied, and the cover keeps no reference to it. Naming, starring, the trash
and packs come with the brick. The eight layouts stay code geometry: they
are what the scheme and the prompt are proved against.

## Consequences

- Prompts of covers with *behind the head* read nearly as before; *over the
  hero* is now the middle band in front of the subject, 35-65% of the height
  rather than 50-80%.
- A stored profile whose *Frame composition* is still retired in the shipped
  words comes back on the next start; one retired in the owner's words stays
  retired.
- Parcels still carry brick ids as they are (left for v0.174); a ground of
  the cover's own colour travels whole.
