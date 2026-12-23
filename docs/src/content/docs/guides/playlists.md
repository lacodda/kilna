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

Some topics are a question each release answers once: a song is from one
region, and has one sound. **One playlist per release**, in the menu by the
topic's name, says so (v1.24, [ADR
0182](https://github.com/lacodda/kilna/blob/main/docs/adr/0182-a-topic-may-ask-one-playlist-of-each-release.md)).
A release put in another playlist of that topic then leaves the one it was in,
and one in none of them is [left to sort](#releases-in-no-playlist). *One each*
by the name shows which topics ask it.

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
first, to tick as many as you like: all of them, only the ones out, only
the ones still to go out, or only the [unsorted](#releases-in-no-playlist),
found by name. With the order by hand they are added at the end, the oldest
first.

## Releases in no playlist

A release is *sorted* when a playlist **by theme** holds it. Standing in the
one that holds everything, or in a seasonal one, says nothing of what it is.

While some are not sorted, **Unsorted** stands over the playlists with how many
are left (v0.252). It lists the releases that are out, then the ones with a day
still ahead. The button at a row's end opens the space's playlists to tick; tick
several rows, or all of them, and **Put in playlists** at the foot does it for
all at once. A tick by a playlist there means every ticked release is in it.

A release you have put somewhere stays where it stood, with the playlist's
name under it, until you leave the list: it usually goes in two or three. The
number counts what is left.

Where a topic asks [one playlist of each release](#the-screen), a release in
none of its playlists is not sorted either, whatever else holds it, and its
row says which topic is missing: *none in Region*. One that stood in two before
the topic asked for one is here too - take it out of either.

A space with no playlist by theme has nothing to sort by, and no such list.

## What kilna checks

A playlist goes wrong quietly, so kilna looks (v0.252, [ADR
0147](https://github.com/lacodda/kilna/blob/main/docs/adr/0147-a-playlist-is-checked-by-what-is-in-it.md)).
What it finds is a mark on the playlist's row, a line over its releases, and a
[finding on the dashboard](/kilna/guides/the-dashboard/#worth-doing):

- **Releases nobody can open** - made private, or gone from the platform - and
  how many are left to watch. One open to those who have the link still plays,
  and is not counted.
- **Shorts** - works of a kind that is
  [cut from another](/kilna/guides/cutting-a-short/): they are watched in a
  feed of their own.
- **The season** of a seasonal playlist: a week before it, that it is time to
  bring the playlist forward on the channel's page; while it runs, that it
  belongs there; for two weeks after it, that it is time to take it off. Once
  the [channel is read](#against-the-channel) by a plugin that looks at its
  front page - the YouTube one does since its 0.9 - kilna knows whether the
  playlist is there and says nothing when all is as it should be (v1.24).
- **Nothing in it** - on the dashboard, once a playlist has stood empty for
  two weeks, or as soon as its season has come.

**Take out**, on the line, takes the closed ones or the shorts out of the
playlist together; they stay releases, and **Undo** puts them back. A playlist
set aside is not checked.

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

Both are kilna's alone: the playlist on the platform stays as it is.

## Against the channel

A space whose releases go out
[through a plugin](/kilna/guides/planning-a-release/#putting-out-through-a-plugin)
can hold its playlists against the ones on its channel (v0.253, [ADR
0148](https://github.com/lacodda/kilna/blob/main/docs/adr/0148-a-channel-is-read-and-held-against-the-space.md)).
**On YouTube** stands over the playlists. Open it and press **Read the
channel**: the plugin reads the channel's playlists and what is in them, and
changes nothing. A playlist of yours found there by its name takes its address
when it had none, or had one the channel no longer has.

The list is then every playlist that is not the same on both sides, and what
you change here is seen against that reading at once. For one playlist it can
say up to four things:

- **The name and the text** - both sides, one beside the other. The hashtags
  stand under the text there.
- **Releases only here** and **releases only on YouTube** - which ones.
- **The order** - how many stand in another place.

Two buttons settle it, each with what it does beside it:

- **To YouTube** brings the channel's playlist to what stands here. A playlist
  the channel does not have is made, public. What it takes of the day's quota is
  said first, and viewers see it at once. Since v1.9 **Put it back** brings
  the ones just changed to how they stood there before. It costs quota as any
  change does, and is offered until kilna is closed or another space is opened.
  A playlist made there is asked about first: it is deleted only on YouTube.
- **From YouTube** writes what stands there here. A playlist only the channel
  has is added to yours. One **Undo** takes it back.

Untick a part to leave it as it is on both sides. At the foot the same is done
for every playlist in the list; bringing all of them to the channel is asked
about first, with the count of what will change.

Three things are never touched: a video there that is no release of this space
keeps its place; a release that is not uploaded yet goes in with its upload;
and no playlist is deleted on the channel.

When the day's quota runs out halfway, what was done stays done and the rest
stays in the list: press the same button tomorrow. An open playlist says when
it stands otherwise on the channel, with **Compare** to get there, and so does
the [dashboard](/kilna/guides/the-dashboard/#worth-doing) in one line. kilna
reads the channel only when you press.

A release put out through the plugin goes into the playlists it stands in by
itself. One its channel does not have yet is made there when the plugin's
setting allows it, and takes its page here.

## What the assistant and an agent see

The channel's card in the [canon](/kilna/guides/the-canon/) has a section of
playlists. It shows the space's own, and its lines are the rules for all of
them: *two or three for a release*. An agent reads the same there, through
[MCP](/kilna/reference/mcp/). A text written for a release is told the
playlists, what goes in each, and those rules, and proposes the ones that fit.
A name that is no playlist of the space is left out and said on the proposal's
card.

Since v0.252 an agent reads the playlists themselves - what is in each, what
in it is closed, which releases are unsorted - and proposes changes to them:
*sort the last two months into playlists*, *make one for the songs about the
sea*. It all comes on **one card**. A playlist there says whether it is new,
what changes in what is kept of it - was and becomes - and which releases go
in and come out. Everything is ticked; clear a song that is in the wrong
place, or the box by a playlist's name for all of it, and press **Keep the
ticked**. A new playlist is made if anything of it is kept. One **Undo** takes
all of it back.

Since v0.253 it can also read how the playlists stand on the channel, as of
the last reading: what differs, and where. It has no way to read the channel
itself or to change it.

A playlist is made, changed and filled only by you: here, or by keeping what
was proposed.

## Spaces from before v0.251

Until then a playlist was a name typed on a release and a line on the channel's
card. Both were brought together the first time the space was opened: the names
the card listed became playlists under its headings, with the rules it gave
them; every release was put in the ones it named; two spellings that differ by
an emoji became one. A name that only releases said, in a space whose card
listed others, came in set aside.
