# 0149 — a cover has heroes, the first placed by the frame

Date: 2026-12-20
Status: Accepted

## Context

Since ADR 0049 a cover names one hero, a card of the canon, and since ADR 0084
the frame places a subject - "the hero", "the main subject" or nothing. A song
is often about two people, or one person and the one they wait for, and the
cover could say only one of them: the second was written into the scene by
hand, with no description from the canon, no bans of their own and no
pictures handed over. An idea of the assistant could name one hero too.

Two things about the frame are fixed and much rests on them. Every sentence it
writes says "the hero" of one figure: its third, its size, how much of it
shows, a title behind its head, a disc behind it. And the agreement tests hold
the scheme and the sentence to each other for that one figure.

A generator takes a few pictures with a prompt, and the number differs from
one to the next. kilna does not send them - the person drags them onto the
generator's page - and does not know which generator it is.

## Decision

**A cover has a list of heroes, up to four, and the first is the one the frame
places.** Everything the frame says of "the hero" is said of the first, as
before; one hero reads and is prompted exactly as it was, word for word. Past
four a picture is a crowd, and no generator keeps that many faces apart.

**Each hero after the first has a place of its own:** a third, a height, and a
size against the first - the same, a step behind, or far behind. Not said, it
is given a third the frame leaves open: not the first's, and not the side a
title beside the subject keeps free of it; with none left, far behind the first
in its own third, then far behind whoever stands in an open third - never on
the title's side. The window says which places kilna chose, and gives a place
back to kilna on asking. A place said by hand where the title goes is kept,
and said as a problem of the cover; so is a first who fills the frame - a
face up close, a detail - with others beside them, who have nowhere to stand.

**The prompt says the others by their place.** One hero is still *HERO:*. With
more, each after the first is *SECOND FIGURE, in the centre of the frame,
vertically centred, a little smaller than the hero, a step behind: …*, and one
sentence says the pictures handed over are of the hero and the figures, in the
order they are named; the window lists the pictures in that order and says
whose each is. Each hero's bans go into the negative.

**The old shape is read, not migrated.** A cover kept `hero` - one, or `null`.
It is read as a list of it and written back as `heroes`. There is no SQL
migration: a cover's JSON is also in the undo log, in the chat's proposals and
in parcels, where SQL does not reach, and serde reads every one of them the
same way. A frame's own heroes are read the same: absent is the cover's,
`null` before or an empty list now is none.

**The generator's limit is the profile's to say, and unsaid is unsaid.**
`cover_references` says how many pictures the owner's generator takes. Said,
the cover counts what it hands over against it and says when they do not fit.
Not said, nothing is counted: a number kilna made up would read as the truth
about a generator it does not know.

**A frame's own heroes are checked as a cover's are.** Before, a frame's own
hero was not looked at: a card from another space, or a note that is no card,
went through.

## Consequences

- An idea names `heroes` - card names or ids, or a card with its place - and
  `propose_cover` describes that; an answer naming one `hero` is still read.
- A card named twice, or a fifth hero, is refused on the cover and on a frame;
  an idea leaves the fifth out and says so.
- The scheme draws the heroes after the first behind the first, the farthest
  first; one far off is drawn whole.
- A frame said of a picture of a thing or of nobody has no heroes: a fix that
  makes a picture of a thing takes them all off.
