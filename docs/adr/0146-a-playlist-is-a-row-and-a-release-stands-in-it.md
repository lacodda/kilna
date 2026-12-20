# 0146 — a playlist is a row and a release stands in it

Date: 2026-12-20
Status: Accepted

## Context

A channel of a few hundred videos lives by its playlists, and kilna knew of
them only as words. The channel's card listed their names as statements. A
release named the ones it went into in a box of text, with commas between.
Nothing tied the two. A name typed with a letter missing was a playlist nobody
had, and was found out on the platform. A name with a comma in it fell apart
into two. A playlist renamed on the channel stayed under its old name on every
release. And the questions an owner asks of playlists - what stands in this
one, in what order, which releases stand in none, how many of a month went
into one - had no answer, since what a release said of itself was never
gathered from the other side.

## Decision

**A playlist is a row of the space, and a release in one is a row of the
pair.** `playlist` keeps what a playlist is: its name, what it is for, what
goes in it, the text and hashtags it stands under, its page. `playlist_item`
keeps a release in it and its place.

**A release's field of playlists is a view of those rows, not text.** The
field keeps its place in the profile, because a door decides whether it has
playlists at all, and it takes a type of its own, `playlists`. Whoever reads a
release's fields gets the names; whoever writes them writes rows. So the
checklist, the quotas, a script that uploads, an agent's proposal all go on
asking for the field they knew. It is one a door, since a release has one
answer to which playlists it is in.

**A name is read as a person reads it.** Emoji, case and the spelling of `&`
do not make another playlist, and where a line of names is cut at commas, the
longest run of pieces that is a name is the name. What names nothing is said
and left out: a playlist is never made by a slip of the hand, only by asking
for one.

**The release stands in it, not the work.** A clip and the audio release of
the same song are two videos, and they go into different playlists.

**The order is a choice of the playlist.** By the day each goes out, either
way, or by hand. The order by hand is kept under the other two, so trying one
of them loses nothing. A release with no day stands last whichever way the
days run: it is not the first of anything yet.

**Four kinds, and no more.** `theme`, `season`, `everything`, `start`. They
are words the code reads - a season has days, everything is measured against
all releases - so they are kilna's and not the profile's. How the owner groups
playlists is a free line of text, the topic.

**What is no longer kept is set aside, not deleted.** The channel's old
playlists still hold its old videos, and saying so is right. They are offered
for nothing new and counted by no rule.

**The canon shows them and does not keep them.** The section of playlists on
the channel's card reads the rows, and its own lines are what it was always
short of: the rules for all of them.

**The migration moves what was written.** The names come from the card and
from the releases. Spellings that differ by a sign are one, under the card's
spelling. A name only releases say, in a space whose card lists some, comes in
set aside: it is of a playlist no longer kept. The text goes, for two records
of one thing disagree within a week.

## Consequences

- The rows have no id of the platform's yet, only the page's address. What the
  channel really holds is read and compared in a version of its own.
- A parcel carries the names. The space it comes to puts the release in the
  ones it has by those names and says how many it has not.
- A profile written before this one keeps its field as text until it is
  loaded: the field of a door named `playlists` becomes the new type once, and
  one the owner turned off stays off.
- A playlist longer than a window can show at once is drawn as it is scrolled,
  but for one ordered by hand, where every row has to be there to be put
  beside.
