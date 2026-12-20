# 0148 — a channel is read, and held against the space

Date: 2026-12-20
Status: Accepted

## Context

Since ADR 0146 the space keeps its playlists, and since ADR 0147 it says what
is wrong in them. Both know only what kilna knows. The playlists a viewer sees
are the channel's, and the two drift apart on their own: a video is put in a
playlist on the platform's page, a text is rewritten here, a release sorted in
December went up in November and was never put in. The only bridge was the
upload, which took the names of the playlists along as text: a playlist renamed
here was made again there, and one the channel did not have was left out.

The plugin can read the channel and can change it. Two sides that can both be
edited have no right one, and the platform's allowance is small: a change of
one video's place costs a two-hundredth of the day.

## Decision

**The channel's playlists are read when a person asks, and the reading is
kept.** One row for a plugin in a space: what it found, when, and what each
change costs there. What differs is worked out from the reading and the space
each time it is shown, so an edit made here is seen against it at once, and a
screen that opens spends nothing. The reading is not the owner's data: it is
neither in the history nor undone, and a new one takes its place.

**Nothing is settled by itself, and there is no merge.** Each playlist that
differs is shown in four parts - its name and text, the releases only here, the
releases only there, the order - and a person says of each playlist which side
is right, with the parts left ticked. A part not ticked stays different on both
sides. What a way does is said beside its button before it is pressed, and what
it costs when it costs.

**Taking from the channel is an edit, bringing to it is an errand.** Taken
playlists are one gesture and one undo. What went to the channel is seen by
viewers at once and has no undo, so all of them together are asked about first,
and one, whose effects stand beside the button, is not.

**The plugin is told how a playlist is to stand, not what to do.** It is handed
the name, the text, the releases in order, and works out the fewest changes
from what is there now. So a run cut short by the allowance is asked again and
goes on from where it stopped, and a change made on the platform's page in
between is not undone by a list of steps drawn up before it.

**What kilna does not know stays.** A video that is no release of the space
keeps its place, is counted and is never taken out. A release still to be
uploaded is no difference: it goes in with its upload. No playlist is ever
deleted on the platform, and one only the channel has can only be taken.

**A playlist is tied by its page.** A playlist that keeps its address is the
one at that address; one that keeps none, or keeps one the channel no longer
has, is found by its name, read as ADR 0146 reads names, and then takes the
address. A playlist deleted there and made again is the same playlist at a new
address, and is never made a second time. After that each side may be renamed
freely. An upload is handed its release's playlists with their pages in place
of names, and answers with the ones it made.

**The order is compared, not the way it is chosen.** The platform knows no
"oldest first", only places. When what is taken stands as oldest or newest
first would put it, the playlist is kept so; otherwise it is by hand.

**Any plugin may offer it.** `playlists` reads and `set_playlists` brings, each
named in the manifest like the rest, and the channel's entry on the screen is
there for a plugin that offers the first.

## Consequences

- A reading grows old. Its day stands at the head of the screen, and reading
  again is one press: for a channel of forty playlists some tens of units.
- The first run over a channel with years of hand-made playlists is long. The
  plugin keeps what it did, so it can take several days.
- The dashboard says in one line that playlists stand otherwise on the channel.
  It never reads the channel itself.
- An agent reads the same comparison through `playlists` with `channel`, and
  has no way to change the channel: that stays with a person.
