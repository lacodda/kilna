# 0182 - A topic may ask one playlist of each release

Date: 2026-12-22
Status: Accepted

## Context

A topic groups the playlists on the screen. For some topics it is only a
heading; for others it is a question every release answers once - a song is
from one region, has one sound. A release was *sorted* once any playlist by
theme held it, so one with its sound said and its region forgotten was never
shown.

A seasonal playlist was asked to be brought forward on the channel's page all
through its season, whether it stood there already or not, until a person said
they had heard it.

## Decision

1. That a release stands in one playlist of a topic is said of the topic, and
   kept on each of its playlists (`one_of_topic`): there is no record of a
   topic, only the word its playlists share. The gestures write all of them
   together; one made under the topic, or moved to it, goes by the others.
2. Put in another playlist of such a topic, a release leaves the first, in the
   same gesture. A release's field that names two keeps the one it was not in.
   An agent's card says what leaves where.
3. *Unsorted* asks each such topic by itself, and names the ones not answered
   or answered twice. The playlists a release stood in before the topic asked
   for one are not touched.
4. A plugin that reads the channel says which playlists its front page shows
   (`featured`). A season brought forward there, or taken off after, is no
   finding. A plugin that says nothing leaves the finding as it was.

## Consequences

- No topic asks for one until a person says so: what was a heading stays one.
- The front page is known as of the last reading, like everything of the
  channel.
