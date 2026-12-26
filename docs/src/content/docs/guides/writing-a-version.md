---
title: Writing a version
description: The editor — click into the text and it is the next revision, one version per sitting, the tree of which version was written from which, what each row of the list says, a skeleton to start from, and comparing two drafts side by side.
---

![The Versions tab of a work: the lyrics in two revisions, the current one open beside the list](/kilna/screens/versions.png)

Every draft of a work is kept whole. Nothing is stored as a diff — so going
back to what you wrote three weeks ago is opening it, not reconstructing it.

This is the **Versions** tab of a work's card.

## Revising is clicking into the text

The open version is there to be read. Click into it and it is there to be
written: the text becomes a box, the card steps aside so the text has the
whole content area, and you type.

The first change starts the next revision. kilna mints it from the version
you clicked into, makes it the current one, and every change after that goes
into it — written a moment after you pause, with a quiet *saved* beside the
title. There is no save step. `Ctrl+S` writes right now instead of a moment
later, for the hand that presses it anyway.

The revision you started from stays exactly as it was. That is the promise
the history makes, and it is why the first keystroke makes a new version
rather than changing the one you opened.

### One version per sitting

What makes this one revision rather than fifty is the sitting. All the
changes you make to the open text are one version, until you leave it — you
open another version or another role, or you go to a different tab — or
until you pause for twenty minutes. The next change after that starts the
next revision.

So an evening of work on a lyric is one version, and the next morning's
changes are the next one. Neither "a version every time the editor opens" nor
"a version every ten minutes" says anything true about the writing; the
sitting does.

### A judged version does not change

A score is a snapshot of the text it read. Once a version has been scored,
its text is frozen: the next change you type into it starts a new revision
instead, silently, because that is what you meant anyway. The version the
score judged stays as the score saw it.

## Reading

Each pane has two ways of showing the text, as icons in its corner:

- **Read** shows the body the way its role reads (below). This is the
  default, and clicking into it is how you start writing.
- **Edit** is the same text in a box, in place, for the small fix that does
  not need the room.

### The bar over the text

Everything a text can be asked is one row of icons (since v1.38): what changed,
the comparison, the assistant's actions; reading and writing; then the checks,
each with how many it found; then what is done with the whole text - copying it,
giving it the whole window. In a narrow pane the end of the row folds into **…**.

A check is opened by a press and stays open for the next text you read:

- **Notes** - [what you noted at the lines](#notes-in-the-margin). Open from the
  start.
- **Register** - the terms of the [register of repeats](/kilna/guides/the-register/)
  the text takes.
- **Phrases** - of a text written out of the [dictionary](/kilna/guides/styles/),
  the phrases it says and the ones the dictionary does not know.
- **Stresses** and **Syllables** - of a [sung text](/kilna/guides/singing-a-text/).
- **Repeats** - [the words the text leans on](#repeated-words).

### What changed, without a press

Every version shows what it changed since the version it was written from —
or, where kilna does not know that, since the revision before it. Each line
that is new carries a thin green bar in the left margin, read or edited, and
the bar follows your keystrokes while you write. Beside the version's name
the bar's count says it in figures, `+4 −1 since v2`; press it and v2 stands
beside the text as a [comparison](#comparing-two-versions). The first
revision of a role has nothing before it, and nothing is marked.

### How a role reads

The profile says how each role's text is drawn, because kilna cannot tell a
lyric sheet from an essay by looking at it:

- A **plain** role — lyrics, a style prompt — is a monospace column, exactly
  as typed. A verse is a shape on the page, and the shape is part of it.
- A **markdown** role — a review, a chapter — draws its headings, quotes,
  lists and tables.

Music ships lyrics and style as plain, review and critique as markdown; the
[profile document](/kilna/reference/profile-document/#version_roles) is where
that is set. Either way kilna stores the text exactly as you typed it.
Markdown is a way of *looking* at it, never a conversion.

## The whole screen

Clicking into the text gives it the whole content area, with the sidebar in
place. The **expand** icon does the same without starting to write, for
reading a long text. The **focus** icon goes one further: the text alone,
over the whole window, nothing else.

`Esc` steps back one level at a time — from focus to the content area, from
the content area to the card. Nothing about the text changes on the way in
or out.

## Beside the text

A role written *about* another — a review or a critique of the lyrics — sits
beside the text it discusses, matched revision for revision: a review of
revision 2 is shown beside revision 2 and not beside revision 5. It reads,
edits and expands the same way the text does, in its own sitting.

Another text of the work can stand there instead: a lyric beside the style
prompt it is sung to, a chapter beside its outline. The **columns** icon over
the text lists what there is to put beside it, and takes it away again; with
one thing to put there, a press does it. The text of the other role is its main
version, or the newest, and what you change in it is saved the same way.

Which roles are read together is the profile's to say, in
[`beside`](/kilna/reference/profile-document/#version_roles). What you left
beside the last work of a kind is what the next one opens with.

The bar over a text always stands in one row. Where there is no room for all of
it, what is done with the whole text goes into the **…** menu, and then the
checks stand behind one mark with how many they found. In a narrow pane the
notes are listed under the text rather than in its margin.

While two versions are compared on a small window, the text beside them steps
aside; the columns icon brings it back.

## Writing a version from nothing, or from a copy

Two moments need a decision before the text, and they open the form:

- **There is no version in this role yet.** The form is there because there
  is nothing to click into.
- **You want a copy to work on.** **New version from v3** in the menu of any
  row copies that version's text into the form — for a rewrite that keeps the
  original open beside it, or for a version that wants a name. The version
  you save remembers v3 as the one it was written from.
  **New version** at the foot of the list opens the same form from nothing.

A version from nothing starts from the role's **skeleton**, when the profile
gives it one: a lyric opens on its parts — `[Intro]`, `[Verse 1]`,
`[Chorus]` … — and a chapter on its plan and its draft, so the structure is
there to write into. The skeleton is not a draft until you change it, and
clearing it leaves the form empty rather than bringing it back. The
[profile document](/kilna/reference/profile-document/#version_roles) is where
a role's skeleton is set; a role without one starts empty.

A finished text pasted over an untouched skeleton takes its place (v0.233):
one that brings its own parts - `[Verse 1]`, a heading - wherever the caret
is, one without them unless you put the caret inside the skeleton first. A
verse pasted under `[Verse 1]` goes there, and so does a single line.
`Ctrl+Z` in the box brings the skeleton back.

The form is the only place a version is **named**. `tightened chorus` says
more in the list a month later than `Revision 4`; unnamed versions are listed
by number, so there is no penalty for skipping it. **Make this the current
version** is ticked by default; untick it to record an experiment without
promoting it — scores and exports keep reading the version the work pointed
at before, and *Make this the current version* in any row's menu promotes it
later.

Only a draft is the work's text, so a style prompt is never current. A role
like that has a **main** version instead: *Make this the main version* in a
row's menu, or **Make main** above the open text, marks the style prompt the
song is made with, and the list labels it *main*. The assistant and the
publications made from the song read the main one; with none marked they
read the newest, so a seventh style prompt written to try something does not
replace the one you sing until you say so.

Text in the form is kept as you type, and is still there after you close
kilna and open it again — a small *Draft kept* note says so. The draft
disappears by becoming a version, and in no other way except your own
deletion. If you copy a version into a form that already holds a draft, the
draft is set aside rather than guarded by a question: the toast offers
**bring the draft back**.

Once saved, the new version opens and the list scrolls to it. A version made
anywhere else — from the assistant's *insert as version*, say — does the
same: the tab opens on it, so a version is never only a toast.

## Notes in the margin

Select lines of a text you are reading and a small bar appears under them.
**Note** - or the `N` key - writes a note at those lines: it stands beside them,
level with the first, and a yellow bar in the margin marks what it is about. A
note is a word to yourself, *this image is borrowed*, *too many syllables*; it
is not part of the text and no copy takes it.

A note follows its lines. Rewrite the text around them and it stays where they
went; open the next version and it is there too, with the revision it was
written on. When a line it is about has changed since, the note says *lines
changed*, and hovering it shows what they said. When the lines are gone it
waits under the text, with the words it was about.

**Done** takes a note off the margin. **Hand to AI** starts a chat about the
work with those lines and the note in it, and asks for two or three ways to
settle it. Every one of these is taken back with `Ctrl+Z`.

The same bar hands the selected lines to the [canon](/kilna/guides/the-canon/)
and enters a word into the [register of repeats](/kilna/guides/the-register/);
that last one is there while you write too.

## Reading a text aloud

The loudspeaker in the bar has the computer read the text to you (since v1.38):
a line the eye went past ten times is one the ear stumbles on. The line being
said is lit, and a small player at the foot goes a line back or on, pauses, and
sets the voice and the speed. To begin somewhere else, select a line and press
the loudspeaker in the bar that appears under it. Names of parts are not read,
and a [sung text](/kilna/guides/singing-a-text/) is read without its stress marks.

The voices are the ones installed in Windows, picked by the language of the
text. Those that work through a service are not offered: reading a draft aloud
does not send it anywhere. If there is none for the language, Windows adds them
in Settings, Time & language, Speech.

## Comparing two versions

The green and red count in the version's bar, `+4 −1`, puts the version the open
one was written from on the right of the text, or, where that is not known, the
revision immediately before it: *what moved since last time* is the question
asked most often of a history. The **±** beside it lists every other version of
the role by name, that one first, marked *written from* or *previous*. The **±**
on any row of the list does the same for that row.

The comparison is a second column, not a third way of reading. On the left
the open text stays as it was — read as its role reads, or edited — with the
lines that are new marked green; on the right the other version stands whole,
with the lines that are gone marked red. A line above the right column says
how much moved. Because the left side is the live text, you can rewrite with
the original in view, and the marks follow every keystroke.

A comparison opens at the first place the two part, in a frame around the lines
of both (since v1.39). The arrows over the left column go to the next place and
the one before, *2 of 3*, and so do <kbd>F7</kbd> and <kbd>Shift+F7</kbd>, while
you write as well: the caret goes along. Lines next to each other are one place.

The two columns appear at any width, on the card and on the whole screen, each
under the number of its version.
The comparison is by line rather than by word, because a version here is
prose — a verse, a scene, a script — and prose is revised by the line; a
word-level diff of a rewritten verse is confetti.

A selection stays in the column it was begun in: a drag that strays over the
edge takes nothing of the text beside it, nor of the line above the right
column. What a copy puts on the clipboard is the version's own characters —
the lines as they were written, a blank line as a blank line — so a block
taken from the right column can be pasted into the text on the left as it
stands. Typing into a version that is not the newest starts the next revision
from it, and the text and the caret stay where they were while it is saved.

The cross on the right column stops comparing. Opening the version you were
comparing with clears it too.

### Putting a version together from two

Two versions often have a good half each. **Put together**, over the right
column, opens both side by side, every line level with the one it replaced
(since v1.38). The lines they share are taken by themselves. Where they part,
press the one you want; `Shift` takes the whole changed run it belongs to, and
**Take all from here** the rest of a version. A line both should keep has a
**Both** button once one side is picked, and a line only one version has can be
taken or left out.

The arrows walk it from the keyboard: up and down between the lines, left and
right between the sides. **Next** goes to the next line you have not decided,
and **Result** shows the text as it comes out. It is saved as the next version,
written from the one that was open, so neither of the two is touched.

### Asking the assistant about the two

With two versions side by side, **AI actions** opens on what is asked of both:
**Compare the versions** reads them whole and says which lines are stronger
where, what the change lost and what to take from each (since v1.38). What is
asked of the open one alone is under it, as before.

The answer is kept as a critique, and stands [beside](#beside-the-text) either
of the two, under both their numbers. Two things can be done from there:

- **Put together by this review** opens the window above with the lines the
  review prefers picked already: those it quotes under the version they are
  better in, and the parts its table takes from one of the two. What it does not
  settle is left for you, and any pick can be changed.
- **Discuss in the chat** opens the chat it was said in, to go on asking.

## Repeated words

While you edit, words the text uses more than once are tinted — the same tint
for the same word wherever it appears — and **Repeats** in the bar counts them.
Open it and they are tinted while you read, too, each with its count: *лестница
×3*. Press one to go to the first place it stands, and walk the rest with the
arrows beside it. Forms of a word count together: *лестница*, *лестницы*
and *лестницей* are one word leaned on three times, *ladder* and *ladders*
likewise. Most words are matched by their endings. The forms an ending does not
give away - *шёл* and *иду*, *сна* and *сон*, *went* and *go* - are matched by a
list that comes with kilna (since v1.38): some 150 thousand forms of 20 thousand
Russian words, and the irregular words of English. Other languages are counted
word for word, each form on its own.

Only forms of one word meet: *любовь* and *любить* are counted apart. A form
that belongs to two words is given to the likelier one, whatever the line
means, and a word the list does not hold may be grouped with a neighbour it
does not belong to. It is a prompt to look, not a verdict.

Function words — *и*, *the*, *не* — are left out, as is anything inside
square brackets: `[Verse 2]` names a section and repeats by design. So does a
refrain (since v1.38): a word only the chorus says is not counted, however often
the chorus is sung, and a word a verse says too counts the whole chorus as one
place. The chorus is known by its name - `[Chorus]`, `[Pre-Chorus]`, `[Hook]`,
`[Припев]` - and a direction inside it, `[Guitar stab]`, does not end it. In a
text that names no chorus it is the lines sung again word for word. Nor is a line
in round brackets that says how a part is played: any under an instrumental or a
solo, `(Harpsichord and cello)`, and one right under a part's name in other
letters than the text is sung in, `(Cello swells)` over a Russian bridge. Nothing
is drawn when nothing repeats.

The same reading of the text checks it against the
[register of repeats](/kilna/guides/the-register/): **Register** in the bar lists
the terms of the register the text takes — reading or writing — and each is
underlined where it stands, by how strictly it is spent. Both come from one
analyser, so a word counted here is the word the register counts. Select a word
and **To the register** enters it as a term.

## The tree of versions

A version remembers the one it was written from: the version you clicked into
to start it, the one you copied into the form, the one the assistant rewrote.
So a role's history is a tree, not a line — v5 may have been written from v2,
beside v3 and v4 — and the list draws it in a narrow gutter on its left, the
way a git client draws its graph: a dot per row, a line from each version down
to the one it came from, a second column where two versions came from the same
one. The current version's dot is in the accent, and so is the main one's in a
role like the style prompt. Hover a dot to read where it came from.

kilna never guesses a parent. A version made before kilna kept track of this,
or written from nothing, has none, and a role where no version names one has
no gutter at all: dots that only say *unknown* twenty times are not a tree.

## What a row says

Each row of the list says how long its text is, in the units a writer counts
in — words and lines, a part's header like `[Chorus]` and blank lines aside —
and how many lines came in and went out since the version it is compared with
by default: `142 words · 24 lines · +12 −4`. The figures are the comparison's
own, so the row and the column beside the text never disagree. A review is
not compared with the review before it, so its row says only how long it is.

## Walking the history

With the version list focused, the arrow keys step through it: **↓** to the
next revision back, **↑** toward the newest, **Home** and **End** to either
end. **←** goes up the tree, to the version the open one was written from, and
**→** back down it, to the newest version written from the open one. Reading
through six revisions is six presses rather than six aimed clicks. A
comparison with the default follows the step — each version against the one
it came from in turn — while a comparison with a version you picked by hand
stays pointed at it, so an original can be kept beside a history being
walked.

The tab is two columns, each scrolling on its own: the list of revisions on
the left, the open one on the right. Scrolling back through twenty revisions
does not move the text you are reading, and reading to the end of a long text
does not take the list away. **New version** sits at the foot of the list,
where the next row will appear.

## Roles

A work's versions are grouped by **role**, and the roles come from your
[profile](/kilna/concepts/profiles/): a song has `lyrics` and `style`, a chapter
has `text`, `outline` and `notes`. Roles advance independently — lyrics v4 has
nothing to do with style v2 — so the tab shows one role at a time rather than
interleaving them. The roles are chips at the top of the list, each with how
many versions it holds; a role written *about* another — a review, a critique —
is not among them, because it opens beside the revision it discusses.
