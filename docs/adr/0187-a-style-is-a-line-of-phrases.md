# 0187 - A style is a line of phrases, and a version stays its text

Date: 2026-12-23
Status: Accepted

## Context

A style prompt was written in a modal picker that knew only bricks: it could
start a text and not open one again. What a channel sounds like was kept
nowhere, though its songs say it. And a generator refuses a style that names an
artist, which was found out by paying for it.

## Decision

1. The editor opens a version as a line of phrases and saves the line as the
   next version. A version is still its text: the line is read out of it, and
   nothing keeps a second copy that could disagree.
2. The one thing the words do not say - the block a phrase of the person's own
   was put in - is kept in the version's `meta.blocks`. A phrase of the
   dictionary stands in its brick's block.
3. The backend reads and writes the line (`read_style_line`,
   `write_style_line`), the same way for the window and for an agent.
4. What the channel sounds like is read from the main style of each work, every
   time, and not stored. Only what a person took out of it is.
5. The dice roll from that sound alone. A block it has no phrase for stays
   empty: a phrase from outside would be somebody else's sound.
6. Artists' names are a short list of names that mean nothing else, and three
   words a generator was seen to take for one. A sure name is said in red in
   the window, and refuses an agent's proposal. A likely one is only said.
7. The editor saves when it is asked to. An unsaved line is kept beside the
   version it was changed from, in the window's own memory of the space.
8. An agent reads the channel's sound and does not change it.

## Consequences

- A phrase of one's own is recognised in another song by its words alone, so
  its block is known only where some version filed it.
- The list of names is never complete. A name it lacks goes through as an
  unknown phrase, which is said too.
- The bench itself does not know what the line is a text of. A version of a
  song and a trial of an experiment (v1.32) open it and keep the line their own
  way; the modal picker is gone. A trial has nowhere to file the block of a
  phrase of one's own, so there it stands in no block.
