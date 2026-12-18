# 0125 - A plugin says why it stopped, and finds what went out elsewhere

Date: 2026-12-18
Status: Accepted

## Context

A publishing plugin puts one release out at a time (ADR 0124). Three things
are left that a channel's month needs.

A platform's allowance runs out. YouTube grants 10 000 units a day across
every space of a machine, and an upload costs about 1 700: five or six
releases a day. When the allowance is spent, or the sign-in was withdrawn,
the plugin can only say an error, and the window shows it like any other.
But the release can still go out: by hand, on the platform's own site, with
the walk kilna has had since v0.159 (FR-22 22.2 p.3).

A month is thirty releases. Pressing one dialog's button thirty times is the
work the plugin was meant to take away.

And what went out from elsewhere - by hand, from a script, before kilna -
has no link in kilna. A script beside kilna has matched a channel's videos
to releases since 13.12.2026: by title without the channel's name or
punctuation, the day only to tell two of one title apart, and a private
video with no moment to go out left alone, since its link says nothing about
going out (ADR 0099).

## Decision

1. **A plugin that stops says why, with `stop` beside its `error`**: `quota`
   - the platform's allowance is spent for now - or `signed_out`. kilna says
   them as refusals of its own, `plugin.quotaSpent` and `plugin.signedOut`,
   carrying the plugin's words; wherever one comes back, the window offers
   the release, or the releases left, to put out by hand. A word kilna does
   not know is the error alone, so a newer plugin works with an older kilna.

2. **The period on screen goes out one release after another**, from the
   calendar's menu: what is still planned from today on, has no link yet,
   and whose door goes out through the plugin. The account is checked once
   before anything goes. Each release is put out by its own `publish`, as
   its own dialog would - recorded the moment it comes back, so closing the
   window partway loses nothing that went. One release that cannot go is
   said in its row and the queue goes on; a stop stops it. Stop waits for
   the release going to arrive: an upload cut off is an upload begun again.

3. **A plugin may offer `links`**: it is handed every release whose door goes
   out through it - the ones out already too, so it knows which of what the
   platform holds is linked - and answers with `links`, each a release, its
   link and the day it is out, and `left`, what it did not link and why, in
   its own words. The window shows what was found ticked; what the person
   leaves ticked is kept as one gesture, one undo, as `record_release` keeps
   a fact. Nothing is kept before: reading a channel spends of its
   allowance, and a second read to write would spend it twice.

## Consequences

- The queue is a loop in the window, not one call with thirty releases. A
  call would be recorded only when it ended, its allowance would be summed
  over files kilna has not measured, and thirty releases take several days
  of a platform's allowance however they are sent.
- Each `publish` still checks the channel for its unit: one process does not
  know what the one before it saw.
- `kilna-plugin-youtube` 0.2 says `stop` and offers `links`; the calendar's
  menu and Settings - Plugins offer "Find links on YouTube…".
