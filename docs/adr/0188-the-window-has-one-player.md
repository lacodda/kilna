# 0188 - The window has one player

Date: 2026-12-23
Status: Accepted

## Context

The player lived inside a work's card (v0.93): it survived a change of tab and
fell silent when the card was left. Takes and trials had players of their own,
so two things could sound at once. A song is listened to while the calendar is
planned or another text is read.

## Decision

1. One `<audio>` element, drawn by the shell, sounds for the whole window. What
   it plays is held in `lib/player`, outside React, and follows the element's
   own events: a pause by a headset's button is a pause like any other.
2. A card, a take and a trial keep their bar, which draws the window's player
   while it is their file that is loaded and starts it otherwise.
3. The bar at the foot of the window appears with the first sound. It names the
   work and the file, and the name leads back.
4. `Space` plays and pauses wherever it neither types nor presses. It is
   listed with the commands and heard apart from them, as their list leaves a
   plain space to whatever has the focus, a link among them.
5. A clip with its sound on pauses the player. A silent one does not.
6. A sound only the cloud holds is brought back first, and plays when its place
   on the disk is filled. One that would not come puts the player away.
7. Another space opened stops the player. What was playing is not remembered
   between runs; the volume is.

## Consequences

- Choosing another sound in a card's list plays it.
- A queue (v1.34) and a clip in a floating window (v1.35) have one place to
  build on.
