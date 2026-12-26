---
title: The register of repeats
description: What a body of work has already spent — words counted by the works that say them, images tied to the works that carry them — marked in every text as you write, and handed to the assistant.
---

Two hundred songs in, the same shadows and the same dust come back until a
listener hears one voice saying one thing. The **register** is where you
write down what is spent, so every text you write is checked against it
while you write it.

**Register** in the menu (or `G` `R`) opens it.

## A term

Each entry is a **term**:

- **The word** — as you read it: *окно*, *on the edge*, *a lighthouse nobody
  keeps*.
- **Forms** — other words that count as the same term: *окошко* beside *окно*,
  *горячий* beside *тёплый*. Cases and tenses need no form: *окно* already
  finds *окне* and *окон*, *идти* finds *шёл* (since v1.38), and *ladder*
  finds *ladders*.
- **Kind** — a noun, an adjective, a verb or a phrase is **wording**; an image,
  a scene or a pattern is a **meaning**. The difference matters, below.
- **Strictness** — **banned** (spent: one more use says nothing new),
  **limited** (each use has to earn its place), or **rare** (a word used so
  seldom that even two or three uses stand out). It decides how the term is
  marked in a text.
- **Topic** — your own grouping: *the kitchen*, *physics and space*.
- **Note** — why it is spent, or what to reach for instead.

## One word, one record

A term is also how the record keeps a word that is **not** spent: a word kept
only for [how it is sung](/kilna/guides/singing-a-text/#ways-of-singing).
Its strictness is then **Not spent**, and it is never marked in a text. The
chips along the top read the same list by facet: **All**, **Banned**,
**Limited**, **Rare**, **Sung their way** - and **Gathered**, which is
[not of the terms](#words-it-gathers-by-itself). A term keeps only what is the
record's own: how strictly it is spent and how it is sung. A word you keep
for a song to come is a [phrase](/kilna/guides/notes/#phrases), not a term.
See [ADR 0052](https://github.com/lacodda/kilna/blob/main/docs/adr/0052-one-word-one-record.md).

## How many works

Beside every term the register says how many works carry it **now**. The
number is not stored anywhere: it is read off the works each time you look.

- **Wording** is found in each work's **current version** — the text the
  work is today, not its old drafts. Rewrite a verse without the word and the
  work leaves the count; add a form to the term and the works that say it
  join. Whole words only: *чай* is not in *чайка*. What stands in square
  brackets — `[Chorus]` — is a section's name and never counts.
- **A meaning** cannot be found by its words — *a lighthouse nobody keeps* is
  told a hundred ways — so kilna never looks for it. You **name** the
  works that carry it: open the term and **Name a work**. A work can be named
  for wording too, when a text says it in a form the term does not list.

Open a term to see the works: how many times each one says it, and which
ones you named. **×** lets a named work go.

## Titles, pictures and sound

A channel of instrumentals repeats itself long before it repeats a word
nobody sings: the third *Night drive* of a month, the fourth cover with a
lighthouse, the fifth kora over a sub bass. Since v0.151 a term says **where
it is looked for**:

- **In the lyric** - the sung text, as the register always read;
- **In titles** - the work's title;
- **In pictures** - the cover's idea and scene, the prompt it was drawn
  from, the frame's still, and the overview fields the profile marks so (the
  music channel's *cover idea* and *angle*);
- **In the sound** - the text a composition writes (a style prompt, a Suno
  prompt) and the fields the profile marks so (a track's *sound design*, a
  song's *instruments*);
- **Everywhere**.

Which fields are read is set in **Settings → Profile → Fields** (v0.179): a
field of words - one line, paragraphs or a list - has **Read by the register
as**: *a title*, *what a picture shows* or *what a sound is made of*.

A title, a picture and a sound are read of a work made from nothing - the
song or the track; what is made from it carries them on and is not counted
again. Two limits make such a repeat loud in the
[guard](/kilna/guides/the-guard-of-repeats/): **at most a month** - more
works of the song's month carrying it than that turn it red, the ones with no
day yet counted in the month of their collection - and **days
apart** - a work carrying it nearer than that turns it red. A text checked as
it is written is checked for the lyric's terms alone.

## Words it gathers by itself

A term gets here when you write it down, and what nobody noticed was never
spent. Since v1.38 the register also walks over the works by itself: it reads
the current version of each and gathers the words **more of your texts say than
speech would put there**. *Know* and *time* are in most songs because they are in
most sentences; *ferry* in nineteen of them is yours.

The chip **Gathered** along the top opens them, the word in most works first:
how many works say it, how many times more often than in speech, and **new** on
the ones found this week. Open a word to see every form it is said in and the
works it stands in, and say what it is:

- **Banned**, **Limited** or **Rare** makes it a term, as strict as that;
- **Not a repeat** leaves it alone: it is not gathered again. The ones you said
  it of stand folded at the end of the list, and a click gathers a word again.

Either way the word leaves the list and the next one opens. Until you choose, it
bans nothing and the assistant is not told of it: it is only dotted under in a
text and counted by the text's **Register** check, which names the six said most
there after the terms, and the rest when asked.

The texts are counted in the background - a minute after kilna starts, and then
when something in the space has changed, no more often than every five minutes.
The line above the list says when, and what came and went within the week; the
arrow beside it counts now. A word is gathered when it is in at least four texts
and in 8% of them, and in three times as many as speech would put it in. How
often speech says a word kilna knows for Russian; a word of another language is
gathered from a fifth of the texts on, with the commonest left out. Where a space
has texts for a singer, only those are read.

**Gather words by itself**, at the end of the same line, turns it off for the
space. The register then holds only what you enter.

## In every text

In a version's bar, **Register** counts the terms of the
register this text takes; open it to list them — *тень ×3* — banned first. Each
term is marked in the text where it stands, open or not:
a banned term with a wavy line, a limited one underlined, a rare one dotted in
blue. A word the register gathered and you have not spoken of is dotted in grey.
The number after a term is how many works carry it across the workspace.
Click a term to open it in the register.

The count is there whether you are reading or writing. While you write, the
[repeated words](/kilna/guides/writing-a-version/#repeated-words) are tinted
as well, and both marks can sit on one word.

## Adding a term

- **From a text**: select a word or a line in a version and press **To the
  register** in the bar that appears under it. The word is filled in, the kind is guessed — one
  word a noun, several a phrase — and the form says how many works already
  say it before you save.
- **By hand**: **+ Term** on the register.

A word is kept once, whatever its case: a second *Окно* is refused and the
first one named.

## Found in your texts

**Find in my texts**, the lined icon in the head of the Register, reads the texts
you have written for a singer and proposes what they already say about
singing: the stresses you marked with a capital vowel where the dictionary
reads the word otherwise or does not know it, and the respellings you use -
*МарсЭль* for *Марсель*. Each one says which songs it was found in. Untick
what is not right and **Keep** the rest: every text after them is checked
against your way of singing, and every public text gets the written form
back. A homograph's mark is never proposed - which reading a song means is
that song's choice, not the word's.

## Meaning, and the assistant

The register catches words, not meanings — which is exactly why it keeps
images and scenes. The Studio profile's **Neighbours in meaning** action
reads a lyric beside the register and beside the few works whose words stand
closest to it (shared words weighed by how rare each one is), and answers
with the lines that say a spent image in other words and the works this one
says the same thing as. Under the answer are the links it proposes: an entry
of the register, or a meaning it does not name yet, with the works that carry
it and the line that says it in each. Since v1.39 each link is answered by
itself: **Link** takes it at once, the cross says it is not the same thing, and
**Link all** under them takes the ones you have said nothing of. Turning the rest
down keeps the ones already linked. A line the text does not have is not shown,
and a work already named for an entry is not proposed again.

**Meanings**, Studio's other action on a song, reads it against the songs
that already went out (`{released}`) and proposes links the same way. Novel,
Blog and Podcast have it since v1.40, for a scene that turns the way another did,
a case brought as proof twice, a story told before. The links you keep feed the
[guard of repeats](/kilna/guides/the-guard-of-repeats/).

Any action can read the register: `{register}` in a template is the whole
register grouped by strictness, meanings last, with what the text already
takes; `{neighbours}` is the nearest works with their texts. See the
[profile document](/kilna/reference/profile-document/#template-placeholders).

## Splitting and merging

One word of the record is one thing a text can say. A word written with a
comma or a slash - *spacesuit, isotope* - reads as several, and is counted as
neither: the term's editor says so under the word, while you type it and for a
word kept that way before, as the new-term dialog does.

**Split into several words**, beside the bin, makes each part a word of its
own with what the whole held - its kind, how strictly it is spent, its topic
and note, the works named for it - and sends the whole to the trash. The parts
are offered from its commas and slashes, and you may type them as you like;
a part the record already keeps is taken as it is.

**Merge into another word** is the other way round: this word becomes a form
of the one you pick, with its own forms, its ways of singing and the works
named for it. What the picked word says of itself - its kind, its strictness,
its topic and note - stands; the word that went is in the trash. Each step is
a line of the history, and Ctrl+Z walks them back one by one.

## Deleting

**Delete** sends a term to the [trash](/kilna/guides/the-trash/) with the
works you named for it, and **Undo** brings it back. A work you throw away
takes its named terms with it, and brings them back when it is restored.
