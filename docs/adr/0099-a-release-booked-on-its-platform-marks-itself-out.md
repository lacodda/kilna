# 0099 — A release booked on its platform marks itself out

Date: 2026-12-11
Status: Accepted

## Context

A batch is put out by hand (v0.159): the person schedules each video on its
platform, pastes back the link, and kilna keeps it on the release. On the day
the platform publishes the video by itself - and the release here went on
standing as planned until somebody marked it, then turned into "its day has
passed" on the dashboard. The person was asked to confirm something kilna had
every means to know.

The walk itself knew one platform: its door was the word `youtube` in the
window's code, its links a pattern in two languages, its file always a video.
A channel that also puts its tracks out on a streaming service could not use
it there, against ADR 0001.

## Decision

**A link of its place, kept on a planned release whose moment is past, is
taken as the release having gone out.** The moment is the release's day and
time in its zone, or the rhythm's where the release names none; with no time
or no zone it is the day, as the person's own calendar shows it. The link has
to fit the place's patterns: a link to a draft or a folder says nothing about
publication. The mark is the one a person makes - on the booked day, with its
own line in the history, using the bank's items - and one sweep is one unit,
so one undo takes it back.

**The window asks, at start and every minute; nothing runs on its own in the
backend.** The backend knows only UTC, and the person's day is the window's.
An agent's server and a space held by another window never write: the sweep is
a command of the window, not something opening a workspace does.

**A release marked out once is never marked by the sweep again.** The log
already says whether it was (`release.markReleased`), so a mark taken back
stays taken back, with no flag of its own to keep.

**The door says what it is handed and what its links are.** `takes` on a door
is `video` or `audio`, and absent it is what the kind's `file` rule names.
A link is held against the patterns of every door at the same host: one
platform has several doors, and gives back whichever form of link it likes.

## Consequences

- A release published late, or not at all, by the platform is marked out on
  the day it was booked for. One undo puts it back, and it stays back.
- A release with no link is never marked by itself: the dashboard's list of
  passed days is still the place for it.
- A door with no patterns takes any web address as its link.
- A release put back and then booked again has to be marked by hand.
