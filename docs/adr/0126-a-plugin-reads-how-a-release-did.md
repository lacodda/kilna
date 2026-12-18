# 0126 - A plugin reads how a release did

Date: 2026-12-18
Status: Accepted

## Context

A release's numbers came from one place: the table YouTube Studio exports
(v0.160), read by hand once in a while and kept beside the readings before it
(ADR 0100). A space whose doors go out through a publishing plugin (ADR 0124)
already has the plugin signed in to the platform, and the platform counts
views, likes and comments in its API, and watch time and subscribers in its
analytics.

The owner chose a hybrid on 16.12.2026: the platform's analytics for what
only they have, its public counts for the rest, and reading the video's own
page - yt-dlp - when the API refuses.

## Decision

1. **A publishing plugin may offer `numbers`.** It is handed the releases of
   the open space that are out through it with their links, and answers with
   `numbers: [{release, values}]` under the keys the export is kept by, with
   what it could not read under `left`. kilna keeps only the keys it knows,
   so the window and "what worked" read a plugin's reading and the export's
   alike.

2. **What was read is kept at once.** Links found in v0.226 were guessed by
   title, so the person ticked them. A number belongs to its release by the
   release's own link: nothing is guessed, and a tick would only be a second
   button. It is kept as one gesture, which one undo takes back.

3. **A reading is what one source said at one moment.** `from` names the
   source: the export, or the plugin by its executable. A number a reading
   does not have is not carried over from the reading before - that would say
   it was read when it was not; it stays in the history under its own day.

4. **Nothing is read until the person says so**, on the release or for the
   whole space: a reading spends of the platform's allowance.

## Consequences

- After a plugin reading, click-through - which only the export has - shows
  under the earlier readings, not beside the latest views.
- A plugin falling back to a video's page reads only what everyone sees, a few
  seconds a video; `numbers` is allowed thirty minutes.
- Numbers are not read on their own schedule yet: a person, or an agent,
  asks for them.
