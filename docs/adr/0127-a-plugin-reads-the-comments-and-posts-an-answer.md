# 0127 - A plugin reads the comments and posts an answer

Date: 2026-12-18
Status: Accepted. Amends ADR 0032: kilna still never speaks on a channel by
itself, but it posts an answer when the person presses for it.

## Context

The audience's comments came in one way: a screenshot pasted and read
(ADR 0032), or a comment typed in. Answers went out by hand - copied, pasted
where the comment was, and marked. A daily script outside kilna listed the
comments each channel had not answered, so the owner knew where to look.

A space whose doors go out through a publishing plugin (ADR 0124) already
has the plugin signed in to the platform, and the platform's API lists a
channel's comment threads, with the channel's own answers under them, and
takes an answer.

## Decision

1. **A comment remembers where it came from.** Three columns, none for a
   comment typed or pasted in: `source` - the plugin that read it -
   `remote_id` - the platform's id of its thread - and `url`. One row a
   thread: a second read finds the comment the first one kept, whatever
   became of it since.

2. **A publishing plugin may offer `comments`.** It is handed the releases
   out through it with their links, `since` - the latest day a comment it
   read was written - and `open`, the threads it read that still wait. It
   answers with the threads written since that day and the open ones it
   found again, each with its release when it is under one, and the
   channel's own answer when the channel gave one there.

3. **What was read is kept at once, as one gesture.** A thread is tied to
   its comment by the platform's id: nothing is guessed. A thread not met
   before becomes a comment - posted when the channel answered it there. A
   waiting comment takes the answer the channel gave it there, over a draft
   written here: what was said there is what stands. A comment the person
   archived is left alone. The channel is the plugin's platform, in the word
   the person already files its comments under, whatever its case.

4. **A comment already here is tied to its thread, not kept twice.** The
   inbox holds comments pasted from screenshots before any plugin read
   them. A thread met for the first time takes the one comment typed or
   pasted in whose words are its own - letters and digits alike, or a
   screenshot's cut of them at least 24 long - under the same work or
   none, and that comment takes the platform's words and day. Two that
   could be it are a guess: neither is taken.

5. **A plugin may offer `reply`.** A comment it read, waiting, with an
   answer written, gets a button that posts the answer there and marks the
   comment answered. Once the platform has it, it stays there: undo takes
   back the mark, not the post. A comment typed or pasted in is still
   answered by hand.

6. **The pinned comment is a stage of its own (v0.229).** Posting a release's
   pin once it is public, and editing it in place, needs a write during a
   read and a place per release to remember it.

## Consequences

- The first read goes through the channel's whole history: old answered
  threads become the posted replies a draft learns the channel's voice
  from (ADR 0032), and old unanswered ones arrive waiting, to answer or
  archive.
- A comment deleted here comes back on a read only when it is from the
  latest day read; one archived never does.
- The daily script is retired after the first real read on the owner's
  channel, not before.

## Amended by ADR 0128 (v0.229)

A read comment is filed under the channel it was written on, as the plugin
names it, in the word the person already uses for it - not under the
platform's name, which was the word only when no channel is named. A comment
tied to its thread keeps its own day when the platform's is only a page's
reckoning.
