# 0167 — A description is held to the standard of its type

Date: 2026-12-22
Status: Accepted

## Context

The letterings kilna shipped were described in 290 to 470 characters, each in
its own order and each silent about something: one never said how a stroke
ends, another how close the letters stand. What a description leaves out a
generator decides anew, so the same style came out differently on every
picture of a series.

## Decision

- **A type can have a standard**: the parts a description says, each under a
  label of its own, in one order, and the least length that can hold them.
  It is code (`style_standard.rs`), one list read by the test, by the
  assistant's prompt and by MCP - not a paragraph copied into three places.
- **Lettering has eight parts**: proportions, stroke, terminals, spacing,
  baseline, texture, colour, and what the style never has. Labels stay in the
  description: they reach the generator with the words, as the prompt's own
  sections do, and they are what makes a missing part findable.
- **What kilna ships is held to it by the gate that stands since v0.208**
  (`tests/style_standard.rs`), beside its points, the starter sets and every
  pack alike: a new lettering that is short or silent fails the build.
- **A person's words are not refused.** The assistant is told the standard
  when it describes a style; an agent's proposal below it is delivered, and
  the agent is told what it lacks.
- **An image style has nine** (v1.8): medium, line, shading, palette, light,
  texture, figures, space, never. *Figures* says how the style draws people
  and things, not who they are: without it the same hero changed proportions
  between two covers of one style. A built prompt closes such a style with
  one sentence: the framing and the scene decide who and what is in the
  picture, how large and where.
- **A layer has three to five parts** (v1.9): look, environment, pose, angle,
  lighting, optics, grading, background, accent. Up to eight of them stand in
  one prompt, so each is short.
- **A movement and a dressing have no labels.** A movement is a clause of the
  loop's single sentence, a dressing a line whose captions drop out with
  their brackets; labels would break both. They stay under the points they
  have been held to since v0.208, and their texts were left as they are.

## Consequences

- All 117 letterings were rewritten - 80 of the set and 37 of seven packs -
  and then all 192 image styles, 135 and 57, and
  all 290 layers, grounds and accents; the packs' versions rose. A style nobody touched takes the new words; a reworded
  one keeps its owner's.
- A cover's prompt is a few hundred characters longer.
- Adding a part to a standard is a rewrite of everything shipped of its type.
