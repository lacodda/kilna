# 0210 - A kind of work arranges the tabs of its card

Date: 2026-12-26
Status: Accepted

## Context

The card has fifteen tabs, and a work draws those its kind names something for
and those it holds something on. The order was kilna's alone. A
channel that never scores its shorts still had Score between Cut and Files, and a
clip worked on its board had Scenes in the fourth place.

Kinds were told apart by a word. In the family of a song - a clip, an audio
release, five shorts - every work without a cover was the same grey square.

## Decision

**A kind may list its tabs** (`tabs`): in an order of its own, and with `hidden`
on the ones its works do without.

- **The list says only what is arranged.** A tab it does not name stands after the
  one it follows by default. A tab a later kilna adds is therefore seen, in a place
  that makes sense, by a profile written before it.
- **A list that reads as kilna ships it is not kept**, so a kind put back follows
  the default again.
- **Hiding takes away an empty place, not what was made.** A hidden tab comes back
  on a work that holds rows only it shows. The history, the conversations and the
  builds are read elsewhere too, and stay hidden.
- **The Overview is first and always there.** A card with nothing in it opens on it.
- Tab ids are not checked against a list in Rust, for the reason `open_on` is not:
  the window draws them and passes over a word it does not know.

**A kind may have a colour** (`colour`, `#RRGGBB`), the ground its glyph stands on.
The editor offers the colours a space is offered; a profile written by hand may say
any, and the glyph is drawn dark on a pale one.

## Consequences

- Arranging works kind by kind. There is no order for one work: a card that had its
  own would have to be learned on its own.
- What the kind may hide follows what it names. A kind without axes has no Score tab
  to hide, and gains one, in its place, on the day it gets an axis.
- The colour is the kind's, not a theme's. It does not follow light and dark, as a
  space's does not.
