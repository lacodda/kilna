# 0147 — a playlist is checked by what is in it

Date: 2026-12-20
Status: Accepted

## Context

Since ADR 0146 a playlist is a row and a release stands in it, so the
questions an owner asks of playlists can be answered. Nobody asked them yet. A
video made private left a hole in three playlists and was found by a viewer. A
winter playlist was pinned to the channel's page in January. Ninety songs of
two hundred stood in no playlist by theme, and the way to learn it was to open
every playlist and compare by eye. And sorting those ninety was ninety cards
of releases to open one by one, for a person, and for an agent nothing at all:
it could write the field of one release, and could neither read what a
playlist holds nor propose one.

## Decision

**A check is read off the playlist each time, and nothing of it is stored.**
One place in the window works out what is wrong - releases nobody can open,
excerpts among whole videos, nothing in it, its season - and the three places
that say it read that one: the mark on the playlist's row, the line over its
releases, the finding on the first screen. A complaint leaves when its cause
does.

**Only what can be put right is said.** A release left to those who have the
link plays from a playlist and is no fault. A playlist made this week is empty
because it was made this week, and is given two weeks; one whose season has
come is not. A season is said a week before it, through it, and two weeks
after it, with the side of it the day is on; one that ended before the
playlist was made never stood on the channel's page. A playlist set aside is
out of use, and is asked nothing.

**A release is sorted when a playlist by theme holds it.** The ones that hold
everything or a season's do not say what it is. In a space with no playlist by
theme nothing is unsorted: there is nothing to sort by. Those still to go out
with a day are in the list as well, but only the ones out are a complaint.

**Sorting is done from the list of what is left.** It is one entry over the
playlists, with a tick for several at once, and a release put somewhere keeps
its place until the list is left. The first screen says all of them in one
line: they are answered in one place.

**An agent proposes playlists as one package, and a person keeps any part of
it.** What is said of a playlist, every release put in or taken out, and an
order by hand each have a key, as the changes of a work have (ADR 0145). Ninety
cards would have been pressed through unread; one card kept only whole would
have been refused for the one song in the wrong place. A new playlist is made
when anything of it is kept, and a name the space already has is never made
twice.

**What an agent says twice is dropped, and what it says wrong is said.** A
release already in, a text already so leave the package when it is written; a
package with nothing left is refused. A name that is no release of the space
is left out and named in the answer and on the card. What changed between the
proposal and the press is checked again at the press.

**One release's playlists stay a field of it.** `propose_release` goes on
taking their names. A text written for one release says where it goes; the
sorting of a channel is a package of its own.

## Consequences

- All of it is one gesture in the history, so one undo takes back eight
  playlists and the ninety releases in them.
- The checks know what kilna knows. That a playlist on the platform holds what
  it holds here, and that it is pinned there, is for the version that reads
  the channel.
- The number of releases in no playlist is asked of the database on the first
  screen, for spaces that have playlists only.
