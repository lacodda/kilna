---
title: Finding things
description: One box that searches works, drafts, notes, the register, the canon, comments and assistant replies — what it looks in, how it ranks, and why it works in Russian too.
---

![The search palette open over the catalogue: one box finding three works by title and two drafts by a line inside them](/kilna/screens/search.png)

`Ctrl+K` from anywhere opens the search box. So does the field in the top bar,
if your hands are on the mouse.

## Before you type anything

The empty box is not empty: it lists the last few works you opened, newest
first. Whatever is being worked on is nearly always one of them, and
recognising a name is faster than typing it — so `Ctrl+K` `↵` reopens what you
had a minute ago.

The list is six long here - the last ten are on the Dashboard and under the
clock in the title bar (`Ctrl+Tab`) - and a work leaves it when it is deleted.
Each space has its own, kept on this machine. Typing replaces it with real
results.

## What it searches

It looks everywhere at once, and groups what it finds:

| Group | What is searched |
| --- | --- |
| Works | Titles, the craft fields, and the tags |
| Drafts | The full text of every version, in every role |
| Notes | The title and the text of every note, phrase and entry of the library |
| Register | The register's words: the word, its other forms, how it is sung, its topic (v0.244) |
| Canon | The facts of the canon's cards |
| Comments | What the audience wrote, who wrote it, and the replies |
| Assistant | What was said in chats about a work |

Each hit opens where it lives — a line found in a draft opens its work's
Versions, a note opens Notes, a word of the register opens the register on it,
with how many works carry it. A work found by a craft
field, a tag or its cover's words rather than its title carries the words
around what matched under its title, so it is clear why it is in the list.
The palette takes as much of the window's height as it needs.

The work called exactly what you typed comes first (v0.239), whatever its case
and punctuation, then works whose title begins with it, then those that hold
it, so `↵` opens the song rather than its third short.

A screen or an action whose name begins with what you typed stands above all of
that (since v1.37): `cal` is the Calendar before it is a line with a calendar in
it. The other commands that hold the letters are under the results.

## It is for recognising, not for browsing

The box shows a few hits per group rather than everything that matched. Past
half a dozen the list stops being scannable, and the useful answer is a
narrower query rather than a longer list.

That is also why hits are shown as text rather than as counts: a draft hit is
the line it was found in, with a little of what surrounds it, so you can tell
*this* verse from *that* one without opening either.

## The keyboard is the point

- `Ctrl+K` opens it, from anywhere — including from inside a text field.
- `↑` and `↓` walk the hits, across group boundaries.
- `↵` opens the highlighted one.
- `Esc` closes without going anywhere.

## Case does not matter, in any language

Searching for `гавань` finds **Гавань огней**, and `HARBOUR` finds
*Harbour lights*.

That is worth saying because it is not free. SQLite's *plain* case-insensitive
matching covers ASCII and nothing else — to it, `Г` and `г` are unrelated
bytes. The search index folds in full Unicode, which is why a Russian workspace
is as searchable as an English one.

## A word finds the forms of a word

Typing `холодильник` finds a line that says *в холодильнике*, and `кофе` finds
*кофейня*. Every word you type is matched as a beginning rather than as a whole
word, because there is no stemmer for Russian here and the word as typed is
rarely the word as written.

The same rule is why `light` finds *lights* — and why `lights` does **not** find
*light*. Type the shorter form when you are not sure.

Two words narrow rather than widen: `холодильник кофе` finds the works that say
both, which is the question "where did I write about both of those" and the
reason the box is useful at all.

Punctuation is never syntax. A stray quote, a dash, a colon — they are searched
for as text, or ignored, and never turn into an error you have to decode.

## What it does not do yet

- **No operators.** No `kind:song`, no quoted phrases. One box, one query,
  everything at once. This box is for *going somewhere* — it answers "where is
  that line", across drafts, notes and chats, and every hit opens its place.
  Narrowing a list down to a set of works is a different question, and the
  [catalogue's own box](/kilna/guides/the-catalogue/#narrowing-from-the-box)
  answers it with `status:`, `kind:`, `tier:`, `tag:` and `stage:` — and with
  the same full-text search behind it.
- **A word is matched from its beginning, not from its middle.** `холод` finds
  *холодильник*; `дильник` finds nothing.
- **Nothing outside the open space.** Opening another space switches what is
  searchable, like everywhere else in kilna.

The text is kept in an index that is written as you write, rather than read
back on every keystroke, so the answer does not slow down as the workspace
grows. Nothing has to be rebuilt or maintained by hand: editing a lyric updates
what it finds, and deleting a work takes it out.
