# 0305 - What is sent from the phone is a note

Date: 2026-12-26
Status: Accepted

## Context

A line, a picture or a voice message comes to the bot while the person is away
from the desk. Telegram may give the same message twice, gives the pictures of
one album as messages apart, and hands a bot no file over 20 MB. kilna has notes
with files written into their body (ADR 0058), a trash, and no engine that turns
speech into text.

## Decision

1. Whatever is sent becomes a note of one space, never a question and never an
   order: text as it is, a picture in the body, a recording as a link in it.
2. The space is chosen in the settings; until it is, what is sent goes to the
   one that is open. The answer names the space every time.
3. The id of the note is made of the bot, the chat and the number of the
   message, or of its album. The same message given again is the same note, and
   the pictures of an album share one.
4. "Undo" puts the note into the trash. It works after more pictures joined the
   note and after it was edited at the desk, and nothing is lost by a press.
5. A voice message is kept with its recording, and the note says that nobody
   wrote it down.
6. What cannot be kept is answered: a kind of file the bot does not take, one
   that is too large, a space held by another machine, a file that did not come
   after several tries.

## Considered

- *Asking after each message where to put it*: the thought is lost in the
  second question. Naming the place is enough, and the desk moves notes.
- *The undo of the change*: refused as soon as the second picture of an album
  stands on the first.
- *Turning speech into text now*: it needs either a model on the machine - from
  150 MB, and minutes of processor time - or a service somebody pays for and the
  recording is sent to. It is a choice of the person's, not of this version.

## Consequences

- A message edited in Telegram afterwards does not change its note.
- The window opens no recording from a note yet: the link has to become a
  player on its side.
