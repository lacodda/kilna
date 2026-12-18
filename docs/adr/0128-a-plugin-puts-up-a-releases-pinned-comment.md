# 0128 - A plugin puts up a release's pinned comment

Date: 2026-12-18
Status: Accepted. Amends ADR 0127: a comment read off a platform is filed
under the channel it was written on, not under the platform's name.

## Context

A release's words include the comment the channel pins under its video. It
is written in kilna with the title and the description, in the channel's
voice. Until now a daily script outside kilna posted it once the video was
public, and the owner pinned it in YouTube Studio by hand.

A platform's API may post a comment as the channel and change one in place,
yet not pin it. YouTube's cannot pin, and cannot say which of a channel's
comments under a video is the pinned one. A comment also cannot go under a
video that is not public yet.

Reading the comments (ADR 0127) on a copy of the owner's space showed two
more things. The owner files comments under the channel's name, not under
the platform's, and that word also chooses the voice a reply is drafted in.
And a comment read from a video's page carries the page's reckoning of its
day ("3 weeks ago"), which is no better than the day the person gave a
comment pasted in from a screenshot.

## Decision

1. **A publishing plugin may offer `pins`, asked twice.** First it is handed
   the releases of the open space that are out through it, and it looks,
   writing nothing. Each release whose pinned comment is not up there as the
   release's words now say it comes back as one to `post` (the channel has
   no comment there), one to `change` (it has one that says something else,
   named by `comment`, its words under `was`), or one `found` (it says the
   words already). The words are the plugin's own field setting, so kilna
   names neither the field nor the platform. Then kilna hands back the ones
   the person left ticked, under `act`, and each comes back `posted` or
   `changed`.

2. **What the plugin keeps of a release travels with each pin.** A found,
   posted or changed pin carries `meta`: everything the plugin keeps of its
   release, whole, as `publish` returns it. kilna keeps it under the
   plugin's name. The plugin then knows the comment it put up and the words
   it said. A later look passes over a release whose words did not change,
   at no cost, and changes the right comment when they did. What a look
   found is kept at once, and what was put up is kept as one gesture.

3. **Nothing goes up until the person chooses.** The look is cheap and
   writes nothing outward. Putting a comment up is public, and the dialog
   shows each one's words, and for a change the words there now, before
   anything is sent. A new comment is opened where it stands, so the person
   can pin it there.

4. **A comment read off a platform is filed under the channel it was written
   on.** A thread may name its `channel`. kilna files it under the word the
   person already uses for that channel, whatever its case, or under the
   name itself, or under the platform's name when none is given. A comment
   tied to its thread keeps the person's word.

5. **A day that is a reckoning does not replace the person's.** A thread may
   say its day is `rough`. A comment typed or pasted in before, once tied to
   such a thread, keeps the day it had. A new comment takes the reckoning,
   since it has no other day.

## Consequences

- The daily script retires once the owner's first real read and run are
  done. That is the owner's question, as in ADR 0127.
- A channel with several comments of its own under one video is left to the
  person, who knows which of them is pinned.
- A space signed in to one channel cannot put a pin under another channel's
  video. The plugin says so for each such release.
