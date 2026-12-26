# 0307 - Nothing is published on one press

Date: 2026-12-26
Status: Accepted

## Context

A comment told of on the phone wants an answer, and the desk can already draft
one in three ways and put it up through a plugin. A publication cannot be taken
back from kilna, and [0304](0304-an-answer-from-the-phone-can-be-taken-back.md)
allows one press only what can be. The window and the bot run side by side, so
the same comment has two doors to it.

## Decision

1. A draft comes whole, one way at a time, under the comment it answers. "Reply
   on …" publishes nothing: it sends a second message, which says again what
   goes out, that everyone will see it and that kilna cannot take it back. Only
   "Publish" in that message publishes.
2. The question carries the words that were read in it. If the draft above it
   turned to another way meanwhile, or the answer was written over at the desk,
   other words never go out in their place.
3. The publication is the window's own: one function runs the plugin, checks what
   the window checks and marks the comment, for both doors. While one of them
   puts an answer up, the other is refused.
4. The bot answers the press at once and works beside it. A publication that
   failed says why and may be asked for again; one cut off by the end of kilna is
   told at the next start: published, if the comment is marked, and else "look at
   the page before trying again".
5. A draft is made by the assistant in the space that is open, where its runs
   live. It comes in the quiet hours too: somebody asked for it a minute ago.
6. An answer over 2,000 characters is not published from the phone: a message of
   Telegram's cannot be sure to hold it, and nobody publishes what they did not
   read.

## Considered

- *One button, and "Undo" for a minute*: the platform has no way back, and a
  promise of one would be kilna's word against it.
- *Editing the draft by a message to the bot*: free text is a note
  ([0305](0305-what-is-sent-from-the-phone-is-a-note.md)), and there would be two
  meanings of one line.
- *Trying again by itself after a cut-off*: the answer may be up, and a second one
  under the same comment is seen by everyone.

## Consequences

- Without a plugin that posts answers a draft can be accepted from the phone: it is
  kept with the comment, and can be undone.
- An answer that was put up while the window went to another space is marked in
  the space it belongs to. Before, the comment was left waiting.
