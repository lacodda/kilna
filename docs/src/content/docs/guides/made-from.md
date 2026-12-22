---
title: Made from
description: A video from a song, a video from an article — how one work is linked to what it was made from, and what kilna says when the source moves on.
---

A video is made from a song. An article becomes a video, a novel an
audiobook. kilna keeps the link: in the song you see its clips, in the clip
you see the song, and either can start the other. The link is also how a
song goes out at all. A song is the thing - its text, its style, its score -
and it has no release of its own: its clip, its audio release and its shorts
are works made from it, each going out through its own doors (since v0.86;
see [Planning a release](/kilna/guides/planning-a-release/)). They are the
song's **publications**.

## A song's publications

A song's **Overview** leads with its publications: each with its kind, the
place it goes out (*YouTube · 16:9*), where it stands - *Out 22.07*, *Booked
for 03.10 · 18:00*, a draft - its comments, and, for a short cut from the
clip, which clip. Under the list, what the song's status stands on (*Out as
"Harbour lights (audio)" on 22.07*) and how many comments
its publications gathered. The song's own status is read from them: it is out
when any of them went out, booked when any holds a day. See
[Statuses](/kilna/guides/statuses/).

**The song and its publications stand beside the tabs** (v0.246), at the end
of the row, on whichever tab you are - and since v1.2 on the card of each of
them, in one order: from a clip its short is one press away, not two. The work
that is open keeps its place in the row, dimmed. A work with a cover shows it,
as tall as the row and as wide as the picture is, so a clip lies and a short
stands; one without - a song always, a short made a minute ago - shows the
glyph of its [kind](/kilna/reference/profile-document/#work_kinds-release_kinds-collection_kinds).
Hover one for its title, where it stands and the cover large; press it to open
the work.

**Make…** above the list makes one - a clip, an audio release, a short - in
one step:

- the new work is named the way its kind names what is made from a song,
  one name in every language: *Harbour lights (video)*, *Harbour lights
  (audio)*, *Harbour lights (short)* - and from the second of a kind made
  from the same song, numbered inside the bracket: *Harbour lights (short
  5)*, counted across the shorts cut from the clip and from the audio alike;
- it takes the song's overview fields its kind has - not the ones that are a
  fact of its own media, like the duration - and the ones its kind starts
  with (an audio release starts as the *original* variant);
- it is linked to the song at the version the song is on;
- it is planned its one release - where it goes out is the choice in the
  menu: a kind with several places lists them under its name (*Make an audio
  → YouTube · 16:9, Streaming · 1:1*) - with no day yet: making it means you
  are going to put it out;
- when the profile has a **Release meta** action, it starts in the background
  on that release and writes what it goes out under - the title, the
  description, the tags, the pinned comment - in the channel's voice (see
  [Planning a release](/kilna/guides/planning-a-release/#what-it-goes-out-under));
- the new work opens on its **Cover** tab.

What the assistant will write once the work is made - the release meta, the
ideas for its cover - is said under each entry of the menu, before you pick
one. From the click on, a note in the corner says what is being made; when it
is, the same note says what was made, that you are on its cover, and offers
**Back to** the song in one press.

## Making a work from another

On any card, the **Links** tab ends with one button per other kind of work
your profile has — *Make a Video from this*, *Make a Short from this*. The
header menu offers the same. The new work opens at once, with:

- a **title** from its kind's `made_title` - or the source's title, when the
  kind names none - to rename if you like;
- the source's **overview fields** that the new work's kind has — mood,
  language, premise — copied **once**, now, and never again; a field that is
  a fact of the work's own media (the profile marks it `own`: a duration) is
  not copied;
- a link to the source in the **donor** role, remembering which version of
  the source it was taken at;
- for a kind that goes out somewhere, one release with no day yet.

Its text is not copied. A video's roles are its own — a plot is not a
lyric — and the source is one click away on the same tab.

The other direction works too: narrow the [catalogue](/kilna/guides/the-catalogue/#narrowing-the-list)
to *Video* and **Add** makes a video; its Links tab then names a source by
typing a title — or names none. A work can have several sources, and a
source can have several works made from it.

## When the source moves on

The link remembers the source's version at the moment it was made. When the
song gains a new version, or the very version it was taken at is edited,
the clip's Links tab marks the source **changed since r2 → r4** with a way
to the diff of the source's own versions, both selected.

Nothing else happens. Scenes are not rewritten, fields are not refreshed,
the status does not move: the fact is stated, the decision is yours — the
same rule a [stale score](/kilna/guides/scoring-a-work/) follows. Remove the
link and add it again to take the source at its current version.

## What else the link touches

- The **history** says *"Harbour lights" is made from "Harbour lights"* when
  a link is made, and when it is removed.
- The **trash** keeps links with the work it takes down, from either side:
  restore the song and its clips are linked again, restore the clip and it
  knows its song. A link whose other work is still in the trash waits for
  it.
- The **export** writes a *Made from* section on the work's page.
- An agent reading the card over [MCP](/kilna/reference/mcp/) sees
  `sources` — with whether each has moved on — and `derived`.

The link is one table for every role a link will ever have: *donor* today,
a remix or a sequel later without a change of shape. See
[ADR 0019](https://github.com/lacodda/kilna/blob/main/docs/adr/0019-a-link-between-works-carries-a-role-and-the-version-it-was-taken-at.md).
