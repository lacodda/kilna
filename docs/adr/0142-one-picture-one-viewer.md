# 0142 — one picture, one viewer

Date: 2026-12-20
Status: Accepted

## Context

A stored picture is drawn in some twenty places, and what could be done with
it depended on the place. Three viewers had grown apart - the files', the
cover's results, the board's frames - and a card of the canon, a reference of
a style and a picture to hand to the generator opened in none of them. Copying
one into a generator's page meant finding it in the folder first.

## Decision

**A picture the window is showing is `Picture`, and behaves alike everywhere.**
A press opens it large, the right button holds what else can be done, `Ctrl+C`
puts it on the clipboard, and pressed and pulled it goes out as a file. A
place says what is its own - a caption, a tick, a choice - around it, not in
place of it.

**There is one viewer.** What differed between the three is its options. It
pages through the block the picture was pressed in, in the order the block
shows it: a scene's strip walks the takes of the scene, the board's column
walks the scenes, a card's side walks the card. The walk goes round, and a
block of one has no arrows.

**A test holds it.** A file drawn by a bare `<img>` fails the source gate
unless it is named there with the reason it is not a picture to be looked at:
a face in a list, a chip of the calendar, the ground of a header.

**The clipboard gets pixels, by the window's own API.** A generator's page
takes a pasted picture, not a path. The window writes a PNG from what it drew;
no crate and no new permission of the system for it.

**A reference leaves at once, a file of the work at the window's edge.** A
picture of a card has nowhere to go inside kilna, so the system's drag starts
as soon as the press moves. A file of a work can be dropped on the calendar,
a slot or a collection first, and becomes the system's only when it leaves.

## Consequences

- A drag is begun only while the button is down. Drawing its small picture
  takes a moment, and one begun after the button is up would hold the window
  until the mouse moved, and drop the file wherever it was then.
- A clip, or a picture only the cloud holds, has no line to copy it: there
  are no pixels here to put on the clipboard.
- A place that chooses by the click - the covers of a slot, the bricks of a
  style - keeps its click and is in the list of the gate.
