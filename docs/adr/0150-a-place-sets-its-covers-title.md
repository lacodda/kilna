# 0150 — a place sets its cover's title

Date: 2026-12-20
Status: Accepted

## Context

A cover's frame says where its title goes (ADR 0084, v0.173): one of thirteen
places and a depth against the subject, picked per cover. Where the cover is
shown decides more than the frame does. A feed shows a short's vertical cover
cropped at the top and the bottom and covered by its buttons, so a title there
is lost; on a phone a small title does not read, and a long one set on one
line has to shrink to fit. These were said in words: in a note, and again in
every idea the assistant wrote ("the title in the middle, in two lines"), and
a cover whose frame put the title at the bottom was a short with no title.

The place is the door a release goes out through (ADR 0047): it already says
the shape of the cover, and a work that goes out in two places of one shape
has one cover for both.

## Decision

**The door says how its cover's title is set, once, and every cover prompt of
that shape keeps it.** A door's `cover_title` has five parts, each optional:
the band the title stands in (`top`, `middle`, `bottom`, or `frame` - where
the frame puts it), what the place cuts off or covers (percent of each side),
the most lines a long title breaks into, the smallest letters (percent of the
height) and how the lines run (`left`, `centre`, `right`).

**The band moves the title; it does not forbid a place.** A place already in
the band stays - a corner label in the top band keeps its corner - and any
other becomes the band's line across the frame. The cover keeps the place it
was given: the band is the door's, and the same cover drawn for another shape
is drawn with that shape's rules. A title moved onto the rows the hero stands
in stands in front of them, since there is no beside left; a huge band behind
the hero stays behind.

**What is cut off is kept out, not drawn over.** The title's part of the frame
and the mark's corner are fitted inside what the place shows, and the
sentences that keep them are written from those numbers - "a band between 36%
and 56% of the frame's height" where the part touches no edge. The prompt says
in one paragraph what is cut off and that the title, the hero's face and
anything to be read stay out of it; the scheme draws it dimmed.

**One picture keeps the strictest rules of its places.** Doors of one shape
share a cover, so its rules are the most cut off of each side, the fewest
lines and the largest smallest letters of them all. Two doors of one shape
that set the band or the run two ways are refused at save: a picture cannot
stand its title in two bands.

**A tall cover's title stands in the middle unless a door says otherwise.**
The middle is the one band a feed's crop leaves on a vertical cover; a wide
or square cover keeps the frame's place. The shipped short door says the
middle band, three lines and centred lines; nothing shipped says what a feed
cuts off - kilna does not know a platform's numbers, and a number made up for
one would read as the truth about it (as with ADR 0149's generator limit).
An update brings the shipped rules to a door that has none; rules taken off
stay off as an empty set.

**An idea does not repeat them.** `cover` gives an agent each shape's rules
(`title_rules`), and the choices sheet says kilna writes them into every
prompt: an idea's words leave them out, and a `place` outside the band moves
into it.

## Consequences

- A frame or a scene carries no title and keeps none of the rules.
- Prompts of wide and square covers, whose doors say nothing, read word for
  word as before; the golden prompts hold it, and a fifteenth keeps a short's.
- The layouts the constructor offers are drawn with the rules, so a picked
  layout looks as it will be prompted.
