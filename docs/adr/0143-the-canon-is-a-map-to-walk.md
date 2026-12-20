# 0143 — the canon is a map to walk

Date: 2026-12-20
Status: Accepted

## Context

The graph of v0.143 was a drawing with one way out: a press on a card left it
for the card. It stood beside the list of cards in two thirds of a window, laid
out in a box of a fixed size by forces written here, with every name and every
relation's words drawn. A canon of two hundred cards, one of them related to
eighty, came out as a heap: names over names, and the small drawing beside that
card was a ring of eighty nodes one on another.

## Decision

**The card opens beside the map, and the map stays.** A press opens the card
itself, not a summary of it; two go into it. The open card and how far round it
the map goes are in the address (`?graph=<card>&steps=1`), so back walks from
card to card as it does between the cards, and a card can lead to its place on
the map. Where the map stood and how near belongs to the entry of the history
(ADR 0114), one for each map: the whole, and each card's surroundings.

**The second press is told by its place, not by what it lands on.** The first
one opens the card, which takes room from the map; by the second, something else
may stand under the pointer.

**A map has no size of its own.** The cards stand as far apart as their names
need, and the window looks at that nearer or farther. Names keep their size
whatever the distance, and only those with room are drawn: the open card's, its
neighbours', then by how much a card is related to. This is what makes two
hundred cards readable on one screen.

**`d3-force` lays it out.** Ours pushed every pair of cards apart at each step
and knew nothing of the room a name takes. A card related to eighty others
needs its pull shared between them, and that is the part of such a layout that
took others years. A few kilobytes, no network, the same result for the same
cards.

**What is hidden leaves its place empty.** A filter does not lay the map out
again: where someone stands is learned by looking, and a chip pressed should not
undo it. Going round one card does, since that is another map.

**Cards related to nothing are counted, not strewn.** Eighty of two hundred had
no relation. Drawn by the same forces they stood round the edge as if they were
far from something. They are a number in the corner, and rows when asked for.

**It is drawn in SVG.** The version was to move to a canvas if SVG did not hold
the canon of a real workspace. Measured there, 206 cards and 190 relations: 11 ms
a frame both dragged and zoomed, which is the display's own pace. A node stays
an element, with a name for a screen reader, a place for the focus and the
colours of the theme.

## Consequences

- The layout takes a fifth of a second for two hundred cards, once for each
  change of the canon, and a second for a thousand with two thousand
  relations. A canon much larger would want it done off the window's thread.
- Faces on the nodes wait for small copies of the pictures: the files are
  photographs of several megabytes, and twenty of them drawn in a moving map
  are decoded at their full size.
