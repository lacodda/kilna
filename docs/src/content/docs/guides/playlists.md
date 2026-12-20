---
title: Playlists
description: The playlists a channel gathers its releases into - what each is for, what stands in it and in what order, and how a release is put in one.
---

A playlist gathers **releases** for the platform: the videos of a mood, of a
place, of a winter. kilna keeps a playlist as a thing of its own - its name,
what goes in it, the text it stands under, the releases in it in their
order - so a name is spelt in one place, and what a playlist holds can be
read and put right ([ADR
0146](https://github.com/lacodda/kilna/blob/main/docs/adr/0146-a-playlist-is-a-row-and-a-release-stands-in-it.md),
v0.251).

A playlist holds releases, not works. A clip and the audio release of one song
are two videos on the channel, and each goes into playlists of its own.

## The screen

**Playlists** stands under *Library* in the menu (or `G` `P`). It is there for
a space whose releases go into playlists: the ones made from the *Studio* and
*Music channel* profiles do, and any whose profile has
[a field of playlists](/kilna/reference/profile-document/#what-a-release-goes-out-as)
at one of its doors.

On the left the playlists stand under their topics, each with the picture of
its first release and how many it holds. The box at the top finds one by its
name, its topic, its hashtags or the rule of what goes in it. Put them in the
order you want by the grip at a row's edge, or with `Alt` and an arrow on the
row; a playlist is moved within its topic.

**New playlist** takes a name and what it is for:

- **By theme** - gathers by a subject, a mood or a sound.
- **Seasonal** - gathers for a part of the year, and has the days it is
  brought forward in.
- **Everything** - holds every release. Open it, and **Add the 12 it lacks**
  puts in the ones that are not there yet.
- **Where to start** - the few a newcomer is sent to first.

A second playlist of a name the space already has is refused, and a name is
read the way a person reads it: *🌌 Night Roads* and *night roads* are one
playlist, and so are *Rain & Snow* and *rain and snow*.

## An open playlist

At the top, its name - change it in place. Under it, what kilna keeps of the
playlist, each field saved as you leave it:

- **Topic** - your own way to group playlists: *By mood*, *By place*. The
  topics you have already are offered as you type.
- **In season** - for a seasonal one, its first and last day, without a year.
  Both days are in it, and an end before the start goes over the new year:
  December 1 to February 28 is one winter.
- **Page on the platform** - its address, with a button that opens it.
- **What goes in it** - the rule you choose by, in your own words. It is for
  you and the assistant, and is never sent out.
- **Description on the platform** and **Hashtags** - the text it stands under
  there.

Below them are its releases. **Order** says how they stand:

- **Oldest first** and **Newest first** go by the day each release went out or
  is planned for. One with no day yet stands last either way.
- **By hand** is yours: drag a release by its grip, or press `Alt` and an
  arrow on its row. The order by hand is kept while another is chosen.

A release planned and not out yet says the day it is planned for, and one
already out says the day it went. One that went out and cannot be seen by
everyone says who can see it. A press on a release opens its work.

**Add releases** opens the list of those not in the playlist, the latest
first, to tick as many as you like: all of them, only the ones out, or only
the ones still to go out, found by name. With the order by hand they are added
at the end, the oldest first.

## On a release's card

A release whose place has playlists shows the ones it is in among its
[fields](/kilna/guides/planning-a-release/#what-a-release-goes-out-as). The
**Playlist** button opens the list of the space's, each with a tick and how
many it holds; a press puts the release in or takes it out, and is kept at
once. A name on the card opens the playlist. **New playlist…** makes one and
puts the release in it.

In a space with no playlists the field asks nothing: it does not count among
the fields still to be written.

## A playlist no longer kept

**Set aside**, in a playlist's menu, is for one you stopped filling. What is in
it stays, it is offered to no release, the [quotas](/kilna/guides/the-canon/#quotas-and-banks)
do not count it, and the assistant is not told of it. The ones set aside stand
folded at the foot of the list; **Keep it again** brings one back.

**Delete playlist** moves it to the [trash](/kilna/guides/the-trash/) with
what stood in it. Its releases stay releases, and bringing the playlist back
puts them in it again in the order they had.

Nothing on this screen reaches the platform. A release put out
[through a plugin](/kilna/guides/planning-a-release/#putting-out-through-a-plugin)
takes the names of its playlists along, and the plugin puts the video in them.

## What the assistant and an agent see

The channel's card in the [canon](/kilna/guides/the-canon/) has a section of
playlists. It shows the space's own, and its lines are the rules for all of
them: *two or three for a release*. An agent reads the same there, through
[MCP](/kilna/reference/mcp/). A text written for a release is told the
playlists, what goes in each, and those rules, and proposes the ones that fit.
A name that is no playlist of the space is left out and said on the proposal's
card - a playlist is only ever made by you.

## Spaces from before v0.251

Until then a playlist was a name typed on a release and a line on the channel's
card. Both were brought together the first time the space was opened: the names
the card listed became playlists under its headings, with the rules it gave
them; every release was put in the ones it named; two spellings that differ by
an emoji became one. A name that only releases said, in a space whose card
listed others, came in set aside.
