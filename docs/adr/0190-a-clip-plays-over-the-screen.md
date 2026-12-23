# 0190 - A clip plays in a window over the screen

Date: 2026-12-23
Status: Accepted

## Context

The queue (ADR 0189) holds works, and a video or a short has a clip and no
sound. A clip has to be seen, and the screen under it has to stay in use.

## Decision

1. The player's one element is a `<video>` for sounds and clips alike. It is
   mounted once, inside a window the shell draws over the screens.
2. The window is shown while a clip is loaded and not folded. Folded, the
   element stays where it is and is only not drawn, so nothing is loaded again
   and the sound does not break.
3. A clip asked for by itself always opens the window. The queue leaves it
   folded if that is how the person left it.
4. The window lies above the screen and the dock and below dialogs, menus and
   messages. Its place and its longer side are kept on the machine; it is never
   drawn under the player bar or outside the window.
5. The system's picture-in-picture is not used: its window is not kilna's and
   has none of the queue.

## Consequences

- The viewer of the Files tab stays as it is: it is for looking at a file, with
  its facts and its frame. Starting a clip there pauses the player.
