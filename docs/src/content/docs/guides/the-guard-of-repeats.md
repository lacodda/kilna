---
title: The guard of repeats
description: A song held against the songs that already went out before it goes out itself - orange for a spent word, red for a rare word the audience heard lately - wherever the song is seen.
---

The [register](/kilna/guides/the-register/) says what your body of work has
spent while you write. The **guard** says it once more at the step that
counts: before a song goes out. A song that has not gone out - nothing made
from it has - is held against every song that went out and every song that
holds a day in the calendar, and what they share is a **repeat**:

- **Orange - said before.** A term of the register both songs say (*кофе*,
  *шторы*, *холодильник*): spent, and one more use says nothing new, however
  long ago the other song went out. Or a rare word the other song said long
  ago.
- **Red - said lately.** A rare word the other song said within the last 90
  days - or will say, when it is booked within them: a listener who heard
  *пульсар* last month hears it again.
- **Orange - a source again.** A work of culture both songs drew on: an entry
  of the [library](/kilna/guides/the-conception/#the-library) on both their
  boards of research, turned down on neither - *«Old Joy» already worked in
  “Letters”*. Not a word a listener hears, so never louder than orange; and a
  song still being researched, with no line written yet, is held against the
  others by its sources alone.

A word is **rare** when you keep it as a
[phrase](/kilna/guides/notes/#phrases) of its own (a phrase that is one word,
not dropped, with the forms the record counts for it; a phrase of several
words makes none of its words rare), or when it is a Russian
word both far down the language's frequency list (past the 20 000th stem) and
in no more than two of your own works - a word you say in twenty songs is
yours, and spent only if the register says so. No model is asked; the
frequency list ships with kilna. A word in another script is rare only when
you keep it as a phrase.

Nothing is stored. The repeats are read off the texts and the calendar each
time you look: rewrite the line and the repeat goes; move the other song's
release out of the window and red turns orange.

## Where you see it

The mark - a dot in the hue of the loudest repeat, with how many when there
are several - stands wherever the song or what is made from it stands: the
catalogue, the calendar's chips and its queue, the dashboard's week, the
header of the song and of its clip, its audio and its shorts. Hover it:
*пульсар — in “Tide”, out Sep 20*.

On the card's overview, **Repeats** lists them all, loudest first - one row a
word, however many terms of the register catch it and however many songs say
it: the word, whether it is a spent term or a rare word, the song that makes
it loudest (one click away) with its day, and how many more songs say it.

## I know, keep it

A repeat can be on purpose - a callback, a refrain across an album. **I
know, keep it** leaves the word marked in the list and stops it counting
toward the song's mark; **Count it again** takes that back. The decision is
about this song and this word only, it is in the history, and undo takes it
back. When every repeat of a song is kept, the song wears no mark.

## On the calendar

Dragging a publication onto a day, or picking its date, says when that day
would put it within the window of a song it shares a rare word with: *Too
close: пульсар — in “Tide”, out Sep 20*. It is a warning, not a refusal - the
release lands where you put it.

Since v0.111 every way onto a day says it before the day is taken: a release
carried from the month or the queue, a date typed in the pane's foot or in
the release's dialog, a work carried from **Works** - which has no release
yet, and used to land without a word - and the work under the highlight in
the list the day's **+** opens. A day is asked about once the pointer, or the
highlight, has rested on it.

The catalogue has a slice for them: the **With repeats** and **Red** chips
beside the gaps (see [The catalogue](/kilna/guides/the-catalogue/)).

## Meanings

The guard catches words. An image told in other words - *a lighthouse nobody
keeps* - is the assistant's to catch: Studio's **Meanings** action reads a
song against the songs that went out and proposes the images and scenes they
share as links in the register. Once kept, a meaning named for both songs is
an orange repeat like any spent term. See
[The register](/kilna/guides/the-register/#meaning-and-the-assistant).

## Titles, pictures and sound

A term of the register scoped to titles, pictures or sound (v0.151) is
caught where it is scoped - a track with no words at all is held against the
others by its title, its cover and its sound - and the finding says where:
*in titles*, *in pictures*, *in the sound*. A term's own limits make it red:
more works of the song's month than **at most a month** allows, or a
neighbour nearer than its **days apart**.

A song with no day yet counts too (v0.179). Its month is the one of the
[collection](/kilna/guides/collections/#an-open-collection) it waits in, so a
month planned as a list of ideas is told it has one *Night drive* too many
before any of them is booked: *night — in “Night bus”, meant for November
2026*. A song with no day in no month's collection is read as if it went out
on the day you ask, and is not counted against the others. See
[The register](/kilna/guides/the-register/#titles-pictures-and-sound).

## Your numbers

**Settings → Profile → Guard of repeats** sets the window (90 days), the rank
a word is rare from (20 000) and how many of your works a rare word may stand
in (2). See `guard` in [the profile document](/kilna/reference/profile-document/#guard).
Why it is built this way:
[ADR 0054](https://github.com/lacodda/kilna/blob/main/docs/adr/0054-the-guard-of-repeats-is-derived-and-a-kept-word-is-stored.md).
