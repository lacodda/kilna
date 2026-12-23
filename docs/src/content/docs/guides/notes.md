---
title: Notes
description: Two shelves of things worth keeping - phrases kept as rows on shelves you name, and notes written as pages - with tags, checklists, and a way to grow a note into a work.
---

![The notes of a demo space on the shelf of phrases: lines worth keeping, each a row of its own](/kilna/screens/notes.png)

A note is anything worth keeping that is not a work: a line you may sing one
day, a reference, a list of things to check. kilna keeps them as one kind of
thing with a **kind** rather than a separate place for each. The kinds are
words of the craft and live in the
[profile document](/kilna/reference/profile-document/), so a craft that works
differently names its own.

A kind the profile gives sections is a kind of **card**: the characters,
places and lore of the Studio profile are cards of the
[canon](/kilna/guides/the-canon/), kept on the Canon screen as facts, with
the note as each card's free text. The Notes screen keeps the rest.

Since 0.98 the rest is **two shelves**: phrases and notes. See
[ADR 0064](https://github.com/lacodda/kilna/blob/main/docs/adr/0064-two-shelves.md).

## The Notes screen

**Notes** in the menu (or `G` `N`) opens the screen. Along the top is one chip
for each kind of note the profile names, and one chip is always on. In every
shipped profile the chips are **Phrase**, **Note**, **Library** and, since
v0.145, **Document**. There is no *All* chip: you are always on one shelf.

**Documents** are the long pages - an analysis, an instruction, a strategy -
kept apart from the short working notes so a list of thoughts is not buried
under them. An open document is read rather than edited: its headings stand
as an outline beside the text, each a press to its place, and the text is
set at a reading size and measure; **Edit** (or a double-click) opens the
editor as for any note.

The **Library** holds the works of culture the boards of research link to,
each once for the whole workspace (v0.100): its row reads who made it, when
and in what; the open entry has its author, year, medium and other titles to
write in place, and the works whose boards it worked on. An entry is attached
to no work and grows into none - the boards link to it. An entry written twice
is made one with **Merge into another entry** (v0.244). See
[The research](/kilna/guides/the-conception/#the-research).

The kind on show is part of the address: `/notes?kind=phrase` and
`/notes?kind=note`. `/notes` opens on the first kind, Phrase. A note opened by
address, `/notes/<id>`, opens on its own kind.

The **Note** chip shows a list on the left and the open note on the right.

- **The search box** finds notes by any word of the title, the text or whose
  words it is.
- **The tag picker** narrows the list to one tag. Clicking a tag on an open
  note does the same.
- **+ Note** opens an empty page ready to type. The note is made by the first
  words on it (v0.233): an empty page closed leaves nothing behind.

The open note is part of the address, so `Alt+←` walks back through the
notes you opened, and a search hit from `Ctrl+K` lands on the note itself.

### Tags

With a tag picked in the head, a menu beside the picker offers **Rename the
tag**, on every note that carries it, and **Take it off every note**. Each is
one gesture and one undo (`Ctrl+Z`).

**Pin as a selection** keeps the tag and the kind on show as a **selection**
at the top of the list (v0.145) - *strategy · Document* - one press away
afterwards; its cross unpins it. Selections are kept on this machine.

### Links between notes

A note can link to another note, a work or a card of the canon:
`[the drive](kilna://note/<id>)`, `kilna://work/<id>`, `kilna://canon/<id>`.
The window follows such a link to the note, the work's card or the card of
the canon. Notes brought in from a vault say `[[Night drive]]`,
`[[Studio/Night drive]]` or `[[Night drive|the drive]]`; the link button in
the head - **Turn [[links]] into kilna links** - finds each among the notes,
the works and the cards of the canon (by the name as written, then by its
last part without `.md`, then without its quotes), says how many it found in
how many notes and lists the ones it did not, and one press turns them all -
one change an undo takes back. A link not found stays as it was written.

## Writing a note

The note opens as it reads — markdown drawn, links resolved. **Edit** (or a
double-click on the text) turns it into its text; **Done** or `Escape` turns it
back. The text saves itself a moment after you stop typing; nothing asks you
to press save.

- **The title** is optional. A note without one is listed by its first line.
- **The kind** is picked beside the title.
- **Tags** sit along the bottom. **+ tag** offers the tags already used on
  other notes, so the second note about winter is tagged `winter` rather than
  `Winter`; `Enter` takes whatever you typed as a new one. A note's tags are
  its own vocabulary — the tags on works are a separate list.
- **Links** to a work or a version — `[[work:…]]`, `[[version:…]]` — open
  that work when clicked.

### Pictures in a note

Paste a picture while writing - a screenshot, a picture copied from a page -
or drop a picture file onto the window, and it goes into the text where the
caret stood, on a line of its own:

```markdown
![board](media/5f1c….png)
```

The picture is copied into the workspace like any [attached file](/kilna/guides/files-and-covers/#where-the-file-goes)
and belongs to the note: a backup takes it along, and it goes to the trash with
the note. The text names it by the file it was stored as, relative to the
workspace, so it reads the same in an [export](/kilna/reference/data/), which
carries the pictures in a `media` folder beside the pages. A card of the canon
takes pictures in its note the same way; they stay out of the card's gallery,
which shows what the card *is*.

See [ADR 0058](https://github.com/lacodda/kilna/blob/main/docs/adr/0058-a-picture-in-a-note-is-named-by-the-file-it-was-stored-as.md).

### Checklists

A line written as `- [ ] check the thickness of the layer` is drawn as a
checkbox. Click it and the line becomes `- [x] …` — the text is what is
kept, and the box only edits it. The list shows how far along each note's
checklist is, `2/5`, so a to-do list can be read without opening it.

Checkboxes tick the same way on a work's **Conception** tab.

## A note and a work

Any note or phrase can be **about a work**, or kept *for* it. The line under
the title says which; click it to open the work, or **×** to let go.
**Attach to a work** picks one from the catalogue. Attaching does not spend
the note: a note is never spent by works, and a phrase stays fresh. A work's
own **Conception** tab lists the notes and phrases kept for it under
**Attached** - the Notes tab until v0.99; a work of a kind that is not
prepared on a conception has the tab only while it holds one - and each has
a button that opens it here; the order a writer works from carries them (see
[The conception](/kilna/guides/the-conception/)). A phrase there shows its kind chip, its state when
it is not fresh, and whose words it is, as *— Old Joy*. **Open in Notes** on
a phrase opens the phrases screen.

### Making a work of a note

**Make it a work** is on a note, and in the menu of a phrase. You choose the
kind and the name - the note's title, or its first line, is offered - and a
work is made.

**The note stays, attached to the work.** It is what the work grows from.
**Nothing is copied**: the work starts with no version, and you write the
first one yourself. A phrase made a work is also marked used. **Undo** (or
`Ctrl+Z`) takes it all back.

### Ideas

There is no kind of note called *idea* any more. Every idea became a plain
note tagged `idea` when 0.98 first opened your workspace. The tag is the
English key `idea`; rename it from the tag menu if you want another word.

## Phrases

The **Phrase** chip opens the phrases screen: shelves on the left, phrases on
the right, one row each. A phrase is one line - a word, a quote, a title - and
a thousand of them are read as lines, not as pages.

### Shelves

The left side lists **All phrases** and **On no shelf**, each with a count,
then your shelves in your order.

- Name a new shelf in the field at the foot and press `Enter`.
- Double-click a shelf to rename it.
- Drag its grip, or use **Move up** and **Move down** in its menu, to change
  the order.
- **Delete the shelf** sends it to the [trash](/kilna/guides/the-trash/). Its
  phrases stay.

A phrase may stand on several shelves.

### Keeping phrases

The field at the top keeps phrases. Type a word, a line or a quote and press
`Enter`. Paste a list and each line becomes a phrase; `Shift+Enter` starts a
new line by hand. Nothing is split by commas: *coffee, a pulsar and the sea*
is one phrase.

A line that is already kept - the same words, whatever the case - is not kept
twice. It stays as it stood and joins the open shelf. With a shelf open, new
phrases go onto it.

### A row

Each row shows:

- **The words.** Double-click to edit them.
- **Whose words** they are: a quote's author, a film, a song. Set it from the
  row menu, **Whose words...**; it shows as *- Old Joy*.
- **How its word is sung**, where the record keeps a way of singing it, for
  example *МарсЭль*. See [Singing a text](/kilna/guides/singing-a-text/).
- The other shelves it stands on, and its tags.
- Its state, when it is not fresh: **used**, **set aside** or **dropped**.
- **Sung in N works.** This is read off the works' current texts every time
  you look, the way the [register](/kilna/guides/the-register/) counts. It is
  never stored. Press it for the works by name, and one of them to open it.
- The work it is kept for, as a link.
- The work it arose at, as *from "Orbit"* (v0.145): a phrase that came while
  a song was written remembers the song and stays fresh for the next one -
  arising is not spending. The picker beside the box narrows the phrases to
  the ones that came from one work.

### Gestures

- Drag the grip onto a shelf on the left, or use the folder button, **Put on a
  shelf**. The **×** on a row takes it off the open shelf only.
- Tick phrases - with `Shift` held, everything from the last one ticked - and
  the bar at the foot puts them all on a shelf, takes them off the open one,
  says where they stand or deletes them, each as one step for **Undo**
  (v0.239). **Choose all** takes everything the shelf and the filters leave.
- The link button, **Attach to a work**, keeps the phrase *for* that work. The
  work does not spend it: the phrase stays fresh.
- The menu edits the line, sets whose words it is, attaches it or lets the
  work go, makes a work of it, marks it **used**, **set aside**, **dropped** or
  back to **fresh**, or deletes it.

### The head

The state picker (fresh by default), the search box and the tag picker narrow
the phrases. Search finds by the words and by whose words. The screen shows
the first two hundred rows; **Show more** adds the next.

### Phrases and the guard of repeats

A word is **rare** for the [guard of repeats](/kilna/guides/the-guard-of-repeats/)
when you keep it as a phrase of its own: a phrase that is one word and not
dropped. A phrase of several words makes none of its words rare.

### Found in your texts

Proposals of stresses and respellings your sung texts already write are on the
[Register](/kilna/guides/the-register/#found-in-your-texts) screen.

## For the assistant

An action reads the phrases kept for a work through `{lines}`, or one shelf
through `{lines:<shelf>}`. An agent reads notes with the MCP tool `notes` and
proposes them with `propose_note` and `propose_words`. A change it proposes to
a note that is there is read before it is kept: the text word by word as one
text - what goes struck through, what comes beside it - and a title, tags, a
kind or the work it stands on from what to what. Once kept, the mark on the
proposal goes on saying what was not written, when something was not. See
[the profile document](/kilna/reference/profile-document/#template-placeholders)
and [MCP](/kilna/reference/mcp/).
