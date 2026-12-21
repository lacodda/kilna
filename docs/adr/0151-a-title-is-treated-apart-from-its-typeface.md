# 0151 — a title is treated apart from its typeface

Date: 2026-12-20
Status: Accepted

## Context

A cover's title is lettered by the generator from words: a typography brick
says the face - "huge dry-brush capitals", "a tall condensed serif" - and the
window draws a sample of it with a typeface of its own (ADR 0048). How the
letters are worked was said in the same words or nowhere: black brush letters
traced by pink and red outlines set off from them, paint running down, blots
behind the words; letters cut from worn metal with real thickness and a
bevel. To have both a face and a working of it, a lettering had to be written
for every pair, and eighty faces times a handful of workings is a dictionary
nobody keeps.

Two ways were open: more typefaces in the window, so a sample looks like
the effect; or a working of the letters as a brick of its own. A typeface in
the window only draws a sample - the generator never sees it - so more fonts
change what the dictionary shows, not what a cover gets.

## Decision

**How a title's letters are worked is a form of the dictionary of its own,
`treatment`, and a place of its own on a cover, beside the lettering.** The
place asks for the form, not a type (ADR 0048): the application knows a title
is lettered by a lettering and worked by a treatment, never which of the
craft's words those are.

- A treatment is words a generator reads, beginning `TITLE TREATMENT:`, and a
  sample the window draws as a lettering's: CSS on a ground of its own - an
  offset shadow, a glow, a stack of shadows for depth. The words say the
  working, not the face and not the letters' colour: the colour is the
  title's, said once, by the lettering's or the treatment's `{ink}` or else
  in the title's sentence, and an outline can take the cover's `{accent}`.
- The prompt says the face, then its treatment, then the dressing - in the
  picture, or in the title's own prompt when it goes apart. With no title
  there are no letters to work, and the treatment is left out as a lettering
  is.
- An idea names a treatment by its form; a lettering named as one is not one,
  and is left out and said. `propose_style` proposes treatments as it does
  any style, with the `sample` they are drawn by.
- The starter set ships the type with four treatments - brush with drips,
  metal and stone, neon tubes, cut paper - and a workspace made before gets
  them at its next start. A lettering's hint stops asking for "effects".

No typefaces are added: the window's samples already cover the faces, and a
face drawn in the window is never what a cover is drawn from.

## Consequences

- A cover stored before keeps no treatment and reads as before; one with
  none writes no `treatment` field.
- Every golden prompt but a new sixteenth reads word for word as before.
