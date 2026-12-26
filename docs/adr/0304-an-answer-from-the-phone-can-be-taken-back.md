# 0304 - An answer from the phone can be taken back

Date: 2026-12-26
Status: Accepted

## Context

A proposal reaches the phone as a message
([0303](0303-what-goes-to-the-phone-and-what-stays-at-the-desk.md)). It is
answered there with one press, often without having read all of it, and a phone
is pressed by accident. In the window the same answer stands beside the whole
text, the parts to choose from and an undo.

## Decision

1. The phone answers through the window's own actions: the same acceptance, the
   same turning down, the same undo of one change from the middle (ADR 0176).
2. An acceptance is made in one unit with the question whether it can be taken
   back. Where the answer is no, the unit is rolled back: nothing was accepted,
   and the message says it is accepted only in kilna. No list of kinds decides
   this, the log does.
3. The message keeps the operation it is taken back by. Undo is refused, in
   words, once something stands on the change; the button stays.
4. A proposal that is a choice between several texts, or that cannot be kept as
   it stands, has no "Accept" on the phone. It can be turned down there.
5. The message shows at most three parts, each from the line where the old and
   the new part, 160 characters of a side. The whole text of a work is not sent.
6. A press that comes late or twice finds the proposal answered, changes nothing
   and rewrites the message to say so.
7. More than ten new proposals of a space at once are told as a number.

## Considered

- *Asking a second time before every acceptance*: two presses for the answer
  that is right nine times of ten, to guard against one that can be undone.
- *Undoing the last change of the space*: by the time the button is pressed the
  last change may be another one.
- *Choosing parts on the phone*: a list of checkboxes made of messages. What
  needs choosing is read at the desk.

## Consequences

- After an undo the proposal stays answered, as it does in the window: the way
  to the same text is to ask for it again.
- The window learns of the answer as it learns of what an agent wrote: by the
  look at the space's file every two seconds.
- An answer to a comment, which goes out where everybody sees it, is not part of
  this: it needs a second press by design, and a way to it of its own.
