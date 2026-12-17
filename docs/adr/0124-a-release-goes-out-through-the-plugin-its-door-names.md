# 0124 - A release goes out through the plugin its door names

Date: 2026-12-17
Status: Accepted

## Context

A release is put out by hand: kilna shows what to put out, the person
uploads it on the platform's own site, pastes the link back, and kilna marks
the release out (v0.97, v0.188). An agent does the same through MCP: the
`outgoing` tool hands it the step - the file, the cover, the fields, the
moment as an instant in UTC - and `record_release` takes back where each
went (ADR 0103). A script beside kilna has put five channels' releases out
that way since 13.12.2026.

The owner asked for the upload to be kilna's own (FR-22): a plugin per
platform, `kilna-plugin-youtube` first. Two things it needs kilna does not
have. A plugin command on a release is handed the release row alone, and
merges what it returns into the release's fields; publishing needs the
whole step, and what comes back is a link and a day, which only
`record_release` knows how to check and keep. And a plugin's settings are
the machine's, one set for every space; a channel's sign-in is one space's
alone - two spaces are two channels, and a token shared between them puts
one channel's videos on another.

## Decision

1. **A plugin that puts releases out says so in its manifest**:
   `"publish": { "service": "YouTube", "offers": ["sign_in", "check"] }`.
   It answers `publish`, and what `offers` names besides, through the
   ordinary `run` call with `"target": "publish"` - the shape of a storage
   plugin (ADR 0113): no buttons of its own, a place kilna calls it from.

2. **A door of the profile names the plugin it goes out through**:
   `publisher` on a release kind, chosen in Settings - Profile. kilna names
   no platform (ADR 0001); the door names the plugin, and the plugin names
   the platform. A door that names none is put out by hand, as before.

3. **The plugin is handed the outgoing step**, the one the MCP tool hands an
   agent, with the release's `meta` in it, and answers with `released`: the
   link, and the day it is out - none for one booked for later, which the
   window marks out when its moment comes (ADR 0099). kilna records it as
   `record_release` records a fact, with the plugin as the one who says so,
   and keeps what the plugin returns under `meta` beneath the plugin's own
   name - one edit, one undo, which takes back the record and not the
   upload.

4. **Nothing goes that cannot be recorded, and what went is never lost.**
   A release that is out, or whose file is not made, is refused before the
   plugin runs, as is any run in a space another machine holds. Once the
   plugin has answered, a link the release cannot take - another space was
   opened meanwhile, the link names another place - comes back in the reply
   with why, for the person to keep by hand; the plugin's `meta` is kept all
   the same, so it knows on the next run what it already put out.

5. **Every call is handed two folders of the plugin's own**, made by kilna
   on this machine under `plugin-data/<plugin>/`: `machine`, for what holds
   for every space - an allowance a platform counts over all of them - and
   `spaces/<space id>`, for one space's sign-in. Not in the space's folder,
   which is copied and moved (ADR 0077): a sign-in is a secret, and stays on
   the machine that signed in. A space is kept apart by the plugin keeping
   its sign-in where it is told.

6. **A sign-in is asked for, never assumed.** Settings - Plugins shows a
   publishing plugin's platform and, when it offers them, Sign in and Check
   for the open space. Neither runs by itself: a check may spend of an
   allowance the platform counts.

## Consequences

- `kilna-plugin-youtube` (v0.225) is a plugin like any other: a repository
  of its own, the manifest above, OAuth and the platform's quota in its own
  folders, and nothing in kilna that knows YouTube.
- The outgoing step gains `publisher`, so an agent working by hand can tell
  a release a plugin puts out from one it must.
- A plugin's `meta` under its own name is where a platform's write-only
  facts live: whether a video was marked as made with AI, which the platform
  does not say when asked.
- Putting a month out in one go, the channel's links read back, and the
  wizard for putting out by hand when the platform's quota is spent are
  v0.226; they stand on these commands.
