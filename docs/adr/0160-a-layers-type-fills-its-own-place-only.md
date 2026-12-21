# 0160 — A layer's type fills its own place only

Date: 2026-12-21
Status: Accepted

## Context

A place of a cover asks for a form, not a type (ADR 0048): the picture's
style is "a brick drawn as pictures", the typography "a lettering". When the
layers came (v0.134) - environment, look, pose, angle, layering, lighting,
optics, grading - their types were drawn as pictures too, because a light is
recognised by reference pictures as an image style is.

So the form `picture` meant eight types, and three places read it as one:

- the picker of the picture's style listed every light, look, angle, pose,
  lens and grade beside the image styles (the owner's report: "the image
  style list is full of things that are not image styles");
- the list an assistant builds an idea from offered them under `style`, and
  an idea naming *Window light* as its style was read and kept;
- the door every cover goes through (`cover::check`) compared forms, so a
  light written as the style by any caller was taken. A frame's and a
  scene's own style was not checked at all.

The same release found the packs' registry saying one thing twice: eight
packs of movements were listed under the picture half, and the category
`genres` named the genres of music and the schools of a picture alike.

## Decision

- **A type whose key is a layer's place is a layer, and fills that place
  only.** `cover::fills(type, form)` is the one rule: the form matches, and
  the type is no layer's. The picker (`fillsPlace` in `src/lib/layers.ts`),
  the list an idea is built from, the reading of an idea, the door of a
  cover, of a frame and of a scene, and a parcel landing in another space
  all ask it.
- **No new form.** A form `layer` would have said the same fact a second
  time: the place a layer's brick goes to is already the key of its type,
  and a type of the form `layer` under a key that is no layer's would be a
  layer with nowhere to go. The application already knows the nine keys
  (`cover::LAYERS`); it now knows what they exclude.
- **What is stored is put right, not left to be refused.** Migration 0084
  moves a layer's brick chosen as a style to the layer of its own name - in
  a cover, a frame, an idea and a scene - and leaves the style empty; where
  that layer is taken, the one chosen for it stays. It is not an edit of
  the work.
- **A pack stands in the half its styles fill, and a category in one
  half.** The eight packs are `motion`; the picture's `genres` is
  `visual-genres`. A test reads every manifest of the snapshot against the
  shipped profile's types and refuses a category under two halves.
- **The window draws a category as a subcategory of its half**: shown under
  the chosen half, let go when the half changes, with a glyph and a line of
  what it holds. The filters and an opened pack's row are the dialog's
  `panel`, a part of `AppDialog` that stays while the body scrolls.

## Consequences

- An idea of an assistant or an agent that names a light as its style has
  that part left out and said (`dropped`), as any name the space does not
  hold; under `layers` it lands.
- An undo that would put back a cover from before 0084 with a layer's brick
  as its style is refused with the words the window already has for a brick
  of another kind.
- A profile of the owner's own with a type keyed as a layer follows the
  same rule without being rewritten: the rule reads the key, not a field.
- A registry of somebody else's may still file one category under two
  halves; the window then shows it under each, narrowed to that half.
