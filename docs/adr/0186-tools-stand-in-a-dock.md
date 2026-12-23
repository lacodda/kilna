# 0186 - Tools stand in a dock beside the screen

Date: 2026-12-23
Status: Accepted

## Context

The assistant from anywhere was a modal drawer: it covered the work it was
asked about, and going back to the text closed the conversation. The style
editor (v1.31) needs the same place, with the song's text in sight.

## Decision

1. One dock at the right of the shell holds the tools that belong to no
   screen. The assistant is the first; a tool is a name, an icon and a body,
   and with two of them the dock shows tabs.
2. The dock takes its width from the screen and is not modal. The screen is
   not drawn anew when it opens or closes.
3. Where the screen would get less than it still reads well at (680 px), the
   dock lies over its edge instead. Then `Escape`, and
   going to a screen from inside it, put it away.
4. A tool once opened stays drawn while it is hidden, so what is half typed in
   it is kept until kilna is closed.
5. Open or not, the tool and the width are remembered on the machine, as the
   menu's width is.
6. A screen decides its columns by the room it has, not by the window: a media
   query does not know of the dock.

## Consequences

- Dialogs still cover the dock. An action started from one closes it before
  the chat opens.
- A tool must read well at 360 px. The list of chats and the chat take turns
  below 672 px, as every list and its detail do.
- Tools docked at the other edges, or torn off, are a later stage; nothing
  here assumes the right side except the shell's own layout.
