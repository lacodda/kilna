# 0121 - A parcel carries the cover and the frame, and finds their canon by id

Date: 2026-12-15
Status: Accepted

## Context

A `.kilna.zip` carries a work to another space (ADR 0093 for its scenes).
Until v0.203 it left the cover and the frame behind, so a clip moved between
spaces arrived without its cover concept or its loop (finding 9068). Both
are JSON on the work's row, and both name things of the space:

- **bricks** of the style dictionary: the style, the lettering, the
  dressing, the ground, the layers, the movements of the loop;
- **the canon**: the hero (a card), the channel's mark variant (a fact) and
  the channel's details turned on or off (facts, by id).

Since v0.174 a parcel finds a scene's bricks again: by the same id, then by
the same brick of a set, then by type and name.

## Decision

- **The cover and the frame travel** in `work.json` as `cover` and `frame`:
  the cover when it holds anything, the frame when it is not the one every
  work starts with. The parcel's format stays 1: both fields are optional,
  and a kilna before v0.203 reads the parcel without them.
- **Their bricks are named in `bricks`** beside the scenes' and found the
  same way. A brick found under a type this space draws in another form than
  the place asks for - a lettering where the style goes - is left out: the
  save of a cover would refuse it.
- **The canon is found by id alone.** A card or a fact is the space's own: a
  hero of another space with the same name is not the same hero. So the
  hero, the mark and the details stay when the space is a copy of the one
  the work came from, and are left out elsewhere.
- **What is left out keeps the picture's meaning.** A cover whose hero is not
  here stays a picture of a person (its subject is set to a person when it
  said nothing). A frame whose own hero is not here has no hero rather than
  the cover's: the frame had said it was not the cover's.
- **The toast after Bring in counts both**: bricks with nothing like them,
  and canon this space does not hold.
- A kind here with no cover, or that plays under no picture, takes the work
  without that part, as a vibe of words the space lacks is dropped.

## Consequences

- A page of the export carries the cover and the frame in its parcel too, so
  a page read back keeps them.
- Matching a card by title or kind would bring a stranger's hero into a
  cover. If spaces are ever merged, the canon travels with ids it keeps,
  and this rule finds it.
