# 0093 — A frame says "none", a scene stages itself, a parcel names its bricks

Date: 2026-12-02
Status: Accepted

## Context

Three things the owner asked for after v0.173 (FR-07 7.2, wishes 8131, 8043
and 8124) all depended on data that could not yet say what was asked.

**A frame had no "no frame".** A frame under an audio release is built from
the cover (ADR 0046, v0.88). Its `framing` was `Option<Framing>`: absent or
`null` meant the cover's layout, an object meant its own. A still that wanted
no built frame where the cover had one could not ask for that. The hero and
the accent already had three states, written as absent, `null` and a value
(`Option<Option<T>>`, with `null` meaning "none"). The layout did not:
since v0.88 every frame was written with `"framing": null` meaning the
cover's. That `null` is stored in the work's row, in the log an undo replays
(ADR 0082), in proposals waiting in a chat, and in parcels on disk (ADR
0081).

**A scene could not say what its shot is of.** Its subject came from its
cast: a person if it named a character, a thing if it did not. Its disc came
from the clip's cover. A ground of its own bricks was never drawn, because
a scene's picture took no background at all. So a scene that names its
characters but shows an empty quay still drew them.

**A parcel landed scene bricks under ids the new space did not have.** The
dictionary does not travel with a parcel, and a brick's id belongs to its
space. The owner's own bricks have random ids. A set's brick has an id made
from its profile's key. A scene's `bricks` and `motion_bricks` came through
pointing at nothing, and its framing was dropped on the way.

## Decision

**"None" is a word, not `null`.** `Frame.framing` is
`Option<Option<Framing>>`, written through `own_framing`:

- absent or `null`: the cover's layout, as before;
- the string `"none"`: no built frame;
- an object: the frame's own layout.

Any other string is refused. Every stored `null` keeps its meaning, so no
migration is needed and no undo replays into a different frame. The window
reads the field as `FrameLayout | null`, where `FrameLayout` is
`Framing | "none"`. `coverFix.frameFraming` is the one place that resolves
it.

**A scene has staging of its own.** `scene.staging` is a nullable JSON column
(migration 0066). It reads as `SceneStaging { subject, disc, ground }`, and
each part that is absent behaves as before:

- subject: from the cast;
- disc: the clip's cover's;
- ground: a palette.

A scene of a thing or of nobody draws none of its characters and none of
their bans. They stay what the scene is about. A scene's picture now takes
its own ground, and only its own: the scene's `Cover` is built from the
scene's own bricks over the clip's style, so the clip's ground cannot reach
it. A patch replaces the whole staging. Chat proposals and MCP read
`subject`, `disc` and `ground` from the top of each scene.

**A parcel carries an index of the bricks its scenes name.** Each brick is
listed with its id, type, name and set key (`PackedBrick`). Landing looks
for each id in this order:

1. the same id;
2. a brick of the same set key and type;
3. a brick of the same type and name, ignoring case.

What has no match is left out of the scene and counted in
`LandedWork.bricks_left`. The window reports that count with the files that
did not arrive. A scene's framing and staging now travel too. The parcel's
format stays 1: older parcels lack the fields, and the fields default.

## Consequences

- A frame's three states and a scene's staging are set in the window as well
  as by an agent. The frame's labels and the scene's follow the subject: "the
  hero" only for a person.
- A parcel still does not carry its work's cover or frame. Bringing them is
  a wish of its own.
- A brick the owner renamed in one space and not in the other is not found by
  name. It is reported as left out, never guessed.
