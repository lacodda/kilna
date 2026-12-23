---
title: The dictionary of sound
description: The phrases a song's style prompt is written from - each with what it means - picked block by block, built into a line in the style editor, read back in every style, and grown out of your own texts.
---

A style prompt for a music generator is a line of phrases in the
generator's own English: `female vocal, chopped amen break, everything
clipping, 92 bpm`. Each phrase does something to the track, and the line is
only as good as your sense of what. kilna keeps those phrases as the second
half of the [style dictionary](/kilna/guides/styles/): **Styles → Sound**.

## A phrase and what it means

A brick of sound is one **phrase**, written exactly as the generator reads
it - it goes into the text word for word - and **what it means**: what it is,
and what it gives the track, in the language of the window. *noise guitar
bursts* - short bursts of guitar noise between the phrases: grit and nerve
that break up a smooth mix. The phrase never changes language; the meaning
is the part that is translated.

Every brick has a **type**, and Studio's types of sound are the blocks a
style is built from, in the order it is built:

| Type | What it holds |
| --- | --- |
| Genre core | The genre the sound stands on, filed under rock, dream and gaze, electronic, folk and chamber, pop, scenes and regions, hybrids |
| Vocal delivery | How the voice comes: close, whispered, doubled, belted, bare |
| Groove | What the drums play - breaks with their tempo, a live kit, machines, next to nothing |
| Instrument | One instrument and how it is played |
| Bass | The low end |
| Mood | The feeling, in a word or two |
| Texture | The surface of the recording: grain, noise, space |
| Tempo | How fast it feels |
| Dynamics | How the arrangement moves from start to end |
| Knob | One line added to any core to push one thing - one at a time |
| Era | The years the recording sounds like (v1.31) |
| Form | How the song opens, turns and ends (v1.31) |

Studio ships two hundred and thirty-two phrases with their meanings in English
and Russian. They are yours from the start, as every brick of a
[starter set](/kilna/guides/styles/#the-starter-set) is. A phrase you edit
keeps your words; **What it means** is edited in the window's language, and
the other languages a phrase carries stay as they are.

## House sound

The phrases that are *yours* - the sound the channel is known by - are
facts of the **House sound** section of the Channel card in the
[canon](/kilna/guides/the-canon/), each naming a brick. A house phrase wears
**House** on its card and is offered first wherever phrases are picked.

## The style editor

Since v1.31 a style is built in the **style editor**, a tool of
[the dock](/kilna/concepts/the-interface/#the-dock) beside whatever screen is
open. It opens from a style's own toolbar on the **Versions** tab, from **Style
editor** under a song that has no style yet, and from the command palette, and
it follows the song: open the next one, and its style is there.

It opens a **version** and saves the next. The version it read is never
written over, so every style a song was made with stays in the history.

**The line** is the style as its phrases. The order is the weight: a generator
weighs a line from the left. Press a phrase to move it earlier or later, take
it out, and read what it means. The song's own **BPM** and **Key** close the
line by themselves. Above it is how long it is, against the generator's
thousand characters, and three buttons: the dice, a review by the assistant -
it reads the saved version - and copy.

Under the line is **what to look at**:

- an **artist's name**, in red. A generator fails a style that names one, and
  a few common words it takes for one; describe the voice instead.
- a line **too long**, in red.
- a **block outside its bounds** - no groove, two vocal modes. Said, never
  refused: a style without a bass is a choice.
- a phrase that **is a field of the song** - `84 bpm`, `D minor` - while the
  field says otherwise or nothing. **To the field** moves it there, and the
  field closes the line from then on.
- a phrase **the dictionary does not have**, with **Add to the dictionary…**.

**Build** is the blocks, all at once: what each holds and how many it takes.
Press one for its rule and its phrases, the channel's own first, with the
number of songs that say each, then the rest by the families of the block - the
genres by rock, dream, electronic. Search finds a phrase by its words, its name or
its meaning, in either language; two buttons beside it leave only the channel's
own phrases, or only the starred. A phrase of your own goes into the block that
is open, and the version remembers which block that was.

**Save as v2** keeps the line, and makes it the main version unless the tick
beside it is taken off. A line not saved waits for its song, also after kilna
is closed; **Back to the saved** lets it go, one press from back. The button by
the version compares the line with the version as saved.

The arrows at the top of the dock spread the editor over the screen, with the
blocks and the channel's sound beside each other.

The pencil above the line hands its phrases to the assistant, which writes them
up as a few sentences - keeping each phrase as written - and proposes the result
as a version. It writes from what the dictionary says each phrase means, so a
phrase of your own is left out, and the button says how many. **Write the style
as prose** among the song's AI actions opens the editor for it.

**Style editor** in the menu (v1.32) is the same editor as a section: every song
beside it, with the style it has, and **No style** to leave only the songs that
have none yet.

On the board of an [experiment](/kilna/guides/the-lab/) the editor opens a
trial's text, from its toolbar or as **New trial → From the dictionary**. There
it saves **to the trial** or **as a variation** of it; once a trial has takes, a
verdict or a word on what came out, the variation is offered first, since all of
that was said of the words it has.

## The channel's sound

**The channel's sound** in the editor is what the songs already say: the
phrases of the **main** style of every song, by block, with how many songs say
each. It gathers by itself, and changes as the main versions do.

A phrase that is not the channel any more - a passing try, a word the channel
grew out of - is taken out with its cross and waits in the **basket**, to be
brought back. The songs that say it keep it.

The **dice** roll a line from the channel's sound and nothing else: every block
within its bounds, in the order a style is built. A block the channel has no
phrase for stays empty, and is said under the line.

## Reading a style by the dictionary

Every style prompt is read against the dictionary, while it is read and
while it is written. A phrase the dictionary knows is washed in the accent,
and hovering it says its type, what it means and when to take it; the strip
under the toolbar lists them all. A tag it does not know is underlined with
a dotted line and listed as **Not in the dictionary**. Press one for what can
be done about it:

- **Write "female vocal" instead** - since v0.241, on a tag close to a phrase
  of the dictionary, marked with ≈: one with a word more, or with a word left
  out. Every place the text says it is written over.

- **Add to the dictionary…** - keep it by hand: its type, what it means,
  when to take it.
- **Explain** - the assistant proposes a brick for it: its type and what it
  means in English and Russian, kept with one click. **Explain all** sends
  every unknown tag of the text at once.
- **Not for the dictionary** - the tag is no phrase to keep. From then on no
  text calls it unknown, however it is spelt.

A phrase is the same phrase in either number: `female vocals` is the
dictionary's `female vocal`.

The sliders in the toolbar open the text in [the style
editor](#the-style-editor).

The song's BPM and key in a line are the song speaking, not a phrase: they
are neither marked nor called unknown. Nor is prose - a sentence between two
commas is searched for phrases, and the rest of it is left alone.

## Your own dictionary, out of your own texts

**From your texts**, on the Sound half of the dictionary, reads every style
prompt you ever wrote - every version, not only the current one - and lists
the tags the dictionary does not know, the most widely written first, with
how many works and versions say each, and the dictionary's phrase it is close
to. Tick the ones to act on - with Shift, everything between two presses;
**The first 20** ticks the commonest. **Explain** sends the ticked ones to
the assistant, and the answer comes back as bricks to keep one by one. A
single one can be kept by hand from the list.

Years of texts say thousands of tags once. Since v0.241 a long list opens on
the phrases in two works or more, and **In how many works** widens or narrows
it. **Not for the dictionary** takes the ticked ones out of the list and out
of every text; they wait under **Set aside**, where **Bring back** returns
them.

## Over MCP

An agent reads the dictionary with `styles` - by type, by composition, or by
a word in any language - and proposes a style made of it with
`propose_version` and `bricks` instead of a body: kilna writes the text as
its own constructor does. `channel_dna` tells it what the channel already
sounds like; what was taken out of that sound is yours to change, not its. A
style that names an artist for certain is refused before it reaches you. See
[MCP](/kilna/reference/mcp/).
