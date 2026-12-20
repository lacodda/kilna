# 0144 — out is a fact, who can see it is another

Date: 2026-12-20
Status: Accepted

## Context

A release was planned or released, and nothing else. A video put out and
closed a week later - the song was mixed anew, the cover was wrong - stayed
"released" with a link that opened nothing, or was marked "it did not go out",
which is not true and loses its day. Which songs of a channel are still open
could only be learned on the channel. The plugin that puts videos out already
knew: it reads each video's state for the numbers and threw it away.

## Decision

**Going out is not taken back by closing.** A release keeps `released`, its
day, link and numbers. Beside them stands one fact: who can still see it, when
that is not everyone. No fact means open to everyone, which is how all but a
few stand, so nothing had to be filled in for what was already out.

**Three ways of not being open.** `unlisted`, `private` and `deleted` - seen by
link, seen by its owner, not there. A platform may have more; these are what
changes what a person does next. They come with the day since when and, when
there is one, the reason in plain words. All three sit in one column: a day
without its state, or a reason left from the time before, cannot be.

**Only what is out has it.** A video booked on the platform is private there
until its moment, and that is a plan, not a closing. A mark taken back takes
the fact with it, and undo restores both.

**kilna changes it on the platform, and never deletes.** The same form notes
what is so and, through the release's plugin, makes it so. Opening and closing
can be taken back by doing the other; a deletion cannot, and takes the views
and comments with it. So the plugin is never asked for one: the command does
not exist, rather than being warned about. A person deletes on the platform
and says so here, or a check finds it gone.

**The platform's answer is kept, not the request.** A video asked to be open
may stay private - a claim, an age limit. What the plugin says it stands as
after is written down.

**A check writes at once.** What was found closed or deleted is a fact, as the
numbers are: one step, one undo, no list to tick. The same state seen again
keeps its first day and reason.

**What cannot be seen is not "deleted".** YouTube answers the same for a video
that is gone and for another channel's private one. A plugin says `deleted`
only when it knows the video was its channel's, and otherwise leaves the
release out with why.

## Consequences

- A release taken down is not handed to the plugin for numbers, comments or
  pins; it is still handed to the check, which may find it back.
- One undo takes back the record and not what was done on the platform. The
  form says what it is about to do there on the button itself.
- An agent has the same fact through `record_release`, with nothing but the
  record behind it: closing a video is the agent's own errand.
- A parcel carries the fact with the release.
