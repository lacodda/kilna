---
title: The interface
description: How kilna's window is laid out — the title bar, the sidebar, themes, URLs you can navigate by, and how the app tells you what it did.
---

kilna's window is a frame around one working surface. The frame does not
change as you move: the title bar across the top, a sidebar on the left, and
the current screen filling the rest.

**The window itself never scrolls.** Each screen is handed the height that is
left and stops at the bottom edge; what is longer than that scrolls inside its
own box — the catalogue's table, the calendar's queue, the text of a version —
and the frame around it stays put. A desktop window has a bottom edge, and a
page that runs past it the way a web page does hides the fact that there is
more.

**A widget scrolls itself.** Where a screen is a set of widgets — the
dashboard's side column, a work's Overview, the cover's prompt beside its
preview — no widget stands taller than what the screen shows: a long list or a
long prompt scrolls inside its own panel, under a caption that stays, and the
widgets beside it stay put. The column as a whole scrolls only when its widgets
together do not fit. The mouse wheel moves whatever box it is over.

The window opens on a splash — the mark, the name, the version — for the
moment it takes to open the workspace, and it comes back the size and place
it was closed at: maximised if it was maximised, 1200×1200 if it was that.

**It opens on the screen it was closed on** (v0.245), as it was left: the work
you were in, on its tab; the catalogue under its filter, scrolled to the row;
the calendar on its month. Each [space](/kilna/guides/spaces/) remembers its
own. If what was open is gone - the work deleted, the screen no longer in the
craft - it opens on the Dashboard, as it does the first time.

## The sidebar

The sidebar lists the screens: **Dashboard** (what needs deciding today),
**[Catalogue](/kilna/guides/the-catalogue/)** (every work there is — add,
search, filter, and open one), **Calendar** (the queue and the taken slots),
and under *Library* the things kept beside the works —
**[Collections](/kilna/guides/collections/)** (albums, books, seasons: works in
an order, against a goal), **[Notes](/kilna/guides/notes/)** (phrases, notes,
references),
**[Canon](/kilna/guides/the-canon/)** (the world the works share),
**[Register](/kilna/guides/the-register/)** (what the works have spent),
**[Comments](/kilna/guides/comments/)**, **[Styles](/kilna/guides/styles/)**,
**[Style editor](/kilna/guides/the-sound/#the-style-editor)** (a song's style,
phrase by phrase), **[Laboratory](/kilna/guides/the-lab/)** (the experiments,
where the profile has a kind for them),
**History** (what has happened, newest first) and **Trash** (everything you
deleted, and the way back). **Settings** (data in and out, the profile
editor) stands at the foot.

There is one list of works, not two. Until v0.21 a Works screen carried a
second list beside the open card; it said the same things as the catalogue
and made you choose which to look in.

An entry may be a door that is not built yet. It sits in the sidebar
dimmed, with a small version chip naming the release that delivers it, so
the map of what is coming lives in the app itself rather than in a
changelog. None is waiting since Collections arrived in v0.92.

The footer holds the theme switch, the language switch, the profile picker,
and Settings.

**The sidebar folds to icons.** The handle at the left end of the title bar
switches it between the full menu (216px) and a column of icons (52px): the
words, the version chips and the profile picker go, the *Library* caption
becomes a thin rule, and each icon names its screen on hover. The choice is
kept on this machine rather than in the profile — how much room the menu takes
is a habit of the person at this screen, not a fact of the craft. Settings is sections under their own addresses — General, The
work card, Profile, Assistant, Plugins, Data, Agents — and *The work card* is where you choose
which tab a work opens on, for each kind of work:
a song on its Versions, an audio release on its Overview, a short on its
Scenes. Overview by default. Leave one on another tab, and the next of its
kind opens there until you choose again - see
[The next work](#the-next-work). The choice is kept in the
profile, by kind
([`open_on`](/kilna/reference/profile-document/#work_kinds-release_kinds-collection_kinds)).

**Which tabs a card has, and in what order**, is the kind's too (since v1.40): in
**Settings › Profile**, on the kind's own part, a tab is dragged to its place or
switched off. A hidden tab comes back on a work that already holds something there,
so nothing made is out of reach. The kind's icon and colour are chosen above it;
they stand before the name of every work of the kind.

## The title bar

There is one bar rather than a system one over an application one, as in
scheda. From left to right: the menu handle, the mark and the version, the
arrows **Back** and **Forward**, the works opened lately, where
you are (the screen, or *Catalogue › the work*), the **search box** in the
middle, the count of works, the **New** button, the **assistant**, the
**bell**, and the window's own buttons. The screens do not repeat their own
name under it: the trail already says where you are. On a narrow window the
name and version beside the mark and the count of works step aside and the
trail shortens; the window's buttons never leave. Everything that is not a control drags the window; a double-click
maximises it.

**The works opened lately** (v0.245) are under the clock beside the arrows, or
`Ctrl+Tab` from anywhere: the last ten, newest first, less the one that is
open - so `Ctrl+Tab`, `Enter` goes to and fro between two. The Dashboard opens
with the same list, and each space has its own. The arrows take the steps
`Alt+←` and `Alt+→` take, and go quiet when there is none to take.

**New** adds a work: with one kind of work in the profile it asks for a title
straight away, with several it lists the kinds first. The catalogue used to
carry a title box for this at its top; the button reaches from any screen.

**Search** takes `Ctrl+K` from anywhere and looks through titles, drafts,
notes and assistant replies at once — see
[Finding things](/kilna/guides/finding-things/). The bell is lit only by what needs a look — never by the
ordinary record of you adding a work or saving a version, because a bell lit
by everything is a bell nobody reads. Pressing it lists what waits for you,
what went wrong and what is new, in this space and in the others; a line leads to where
the thing is dealt with. See [The bell](/kilna/guides/the-history/#the-bell).

The menu on the left says the same per screen (v1.11): a number beside
**Comments**, **Canon** or **Catalogue** is how much is new there since you
last looked, a dot beside **Styles** or **Settings** that something is - what
exactly, it says under the pointer (v1.12). Beside **Proposals** is every one
that waits, in any space, seen or not (v1.16). At the
foot, the space's button says how many notices the other spaces have.

The whole shell answers to the keyboard: `G` then a letter jumps between
screens, `Alt+←` or the mouse's back button walks back the way a browser does,
and `?` shows the list from
wherever you are — see [Keyboard](/kilna/reference/keyboard/).

## Commands at hand

Any command of the search box (`Ctrl+K`) can stand in the title bar as a
button (v1.30): point at its row and press the pin, or press `Ctrl+P` on it. A
right click on the button moves it left or right or unpins it. There is room
for six; they are remembered on this computer, for every space. A command that
needs an open work - *Score*, *Release* - stands there while one is open.

## The dock

A column at the right of every screen holds the tools that belong to none of
them (v1.29). `Ctrl+J` opens it and puts it away, from a text field too; the
screen beside it gets narrower and otherwise stays as it was. The first tool
there is [the assistant](/kilna/guides/the-assistant/#from-anywhere), which
its own button in the title bar opens as well, with a badge while runs are in
flight.

Drag the dock's left edge to make it wider, or press the arrows on it; a
double click brings the usual width back. The width, the tool and whether the
dock is open are remembered on this computer. What you typed in a tool and did
not send waits there until kilna is closed. In a window with no room for both,
the dock lies over the screen's edge, and `Escape` puts it away.

The second tool is [the style editor](/kilna/guides/the-sound/#the-style-editor)
(v1.31), in a space whose craft writes a text out of the dictionary; **Style
editor** in the command palette opens it. The arrows beside its cross spread it
over the whole screen; `Escape`, the arrows again, or going to another screen
puts it back beside.

## The player bar

Whatever you play - a work's sound, a take, a trial's take - plays in one
player for the whole window (v1.33). Its bar stands under every screen and says
whose sound it is and which file; the name leads back to it. See
[The player](/kilna/guides/files-and-covers/#the-player). Its
[queue](/kilna/guides/files-and-covers/#the-queue) stands in the dock.

## Themes

kilna is a studio tool, so it is dark by default — more precisely, it
follows your system's theme until you say otherwise. The theme button cycles
through *system*, *light* and *dark*; the choice is remembered across
launches and applies before the first paint, so the window never flashes the
wrong color.

## Contrast

A reader who asks their system for more contrast gets it: the quiet inks are
drawn darker and the hairlines become boundaries, in both themes. **Settings ›
General › Contrast** pins it on or off for this window whatever the system
says, and *System* hands the answer back. What is set aside - a trial dropped,
a fact outside the lens - is drawn in a quieter ink, never faded, so it stays
readable either way.

Windows' own contrast themes paint the window in the system's few colours, and
kilna says what is chosen with them since v0.180: the pressed button, the open
tab, today in the calendar and the day a release is carried over are filled
with the system's selection. What a colour itself says - a cover, a palette's
swatch, the dot of a status - keeps it.

## Language

kilna speaks English and Russian. The footer button cycles through
*system*, *English* and *Русский*; like the theme, the choice is remembered
and applied before the first paint.

*System* follows your OS: kilna takes the first of your preferred languages
it has a translation for, matching on the language rather than the region —
`ru-RU` and `ru-BY` both get Russian.

**What is translated is the interface, not your vocabulary.** Statuses,
kinds, roles, scoring axes and meta fields come from your
[profile](/kilna/concepts/profiles/), which is data you own and can edit —
so switching the interface to Russian does not rename `Draft` to
`Черновик`. Rename it yourself in Settings and it stays renamed, in every
language. The alternative — translating your profile on the fly — would
overwrite whatever wording you had chosen.

There is no fallback between languages. A message missing from one locale
fails the build rather than appearing in the other one, because a screen
half in English is the kind of bug nobody reports and everybody notices.

## Screens are URLs

Every screen has an address, and the open work is part of it: `/works/abc123`
is that work, opened, and `/works/abc123/score` is its Score tab. Anything
that can hold a link, a note, a chat message, a journal entry, can point at a
tab directly. Changing tabs changes the address in place rather than adding to
the history, so back leaves the work however many tabs you looked at.

## Back is where you came from

Back leads to the place you opened a work from, and says which: *Calendar*
over a work opened from the calendar, *Dashboard*, another work's title, a
note's screen. The link on the card, the first part of the trail in the title
bar and the lit entry of the left menu all name the same place. A work found
with the search, or opened from outside the window, leads back to the
catalogue.

Going back finds the place as you left it. Each list stands where it was
scrolled to - the catalogue, the dashboard's findings, notes, the canon, the
register, styles, collections, comments, history and the trash - and the row
you left by is marked, so the next one down is one look away. The calendar is
on the month you left, with its pane and filters; the catalogue keeps its
groups and the ones you folded; every screen keeps the filters you set, and
the card or the note it had open, read as far down as you had read it.

**The left menu goes back to a screen as you left it** too, after a restart as
well: Settings on the section you were in, Notes on the same kind,
shelf, tag, search and open note, the canon on its card under the same lens,
each list scrolled as it was and the row you left by marked. The palette and
the screen keys (`G` then a letter) go the same way. What a restart lets go
is what was only opened for a moment - a fold, a lens, a search in the notes. **Pressing the lit entry
of the screen you are on starts it afresh** - at its top, nothing chosen,
nothing open.

## The next work

**A card walks the list it was opened from.** Beside the card's actions stand
two arrows and where the work is - *3 of 48* - in the list it came from: the
calendar's releases in the order of their days, the catalogue's rows as they
are sorted and filtered, a collection's works in its order. The arrows, or
<kbd>Alt+PageUp</kbd> and <kbd>Alt+PageDown</kbd>, open the work before or
after it, on the tab you are on. The walk is made in place: **Back** goes to
the list once, at the row of the work you stopped on. A work found with the
search, or opened from another work, has no arrows - there is no list to walk.

**A work opens as the last one of its kind was left**, a restart later too.
Leave a song on **Files**, and the next song opens on Files, from
wherever you open it - the catalogue, the search, a collection, the
arrows. Inside the tab the same holds: the lane of **Versions** (lyrics, the
style prompt, a review), the commentary beside it or not, reading or editing,
how **Files** are arranged. A short keeps its own. A link that names a tab or
a version - a finding, the assistant's proposal, **Score** from the
catalogue, a chip on the calendar - opens what it names.

## A work's card

Opening a work gives you a card with a cover, a header and its tabs —
Overview, Versions, Scenes, Cover, Frame, Cut, Score, Files, Links, Notes,
Comments, Assistant, History; each only where the work has what it is for. A
publication's release - where, when, under what words - is in the lead of its
Overview: a publication goes out once.

**The cover** is a gradient derived from the work's id. It is not decoration
you chose; it is there so one card is distinguishable from another before you
have read a word, and it stays the same for as long as the work exists. Real
covers replace it later. The way back sits on it — the one part of the card
carrying nothing else — named by the place it leads to.

**The header stands still.** The cover, the work's name, its status, its tier
and score, the profile's own fields and the tabs stay where they are, and the
open tab takes the rest of the window and scrolls inside itself — a long
version otherwise leaves you reading with no idea whose words they are.
Reading down a tab folds the cover, the chips and the fields away, leaving
the name, the actions, the player and the tabs; back at the top of the tab
they open again. **Versions** opens with them folded, so a text starts in the
upper third of the window; the arrow beside the name brings them back.
The name comes first and the craft's numbers under it: BPM and key are
reference you consult, not what you identify the card by. The fields there are
read-only, and long ones are cut short with the whole value a hover away — you
edit them on **Overview**, because a header you can type into is a header that
shifts under the cursor while it saves. **A work with a sound** - attached, or in its
folder on disk - has a player under its name, which keeps playing when you
leave the card (see [The player](/kilna/guides/files-and-covers/#the-player)). **The
row of tabs ends with the song and what is made from it** (v0.246), the same
on the card of each: hover one to see it large, press it to open it (see
[A song's publications](/kilna/guides/made-from/#a-songs-publications)). **The row of craft fields is off unless
you ask for it** — Settings has the switch, under *The work card* — because a
row of eight truncated values is a poor way to read fields Overview lays out in
full. Turning it off hides the row and nothing else: the values stay, Overview
still edits them, exports still carry them.

**The name has its own row of things done to it.** The pencil turns the
heading into a box of the same height — Enter saves, Escape cancels,
leaving the box saves — so the header does not move while you rename. Next
to it: copy the title, the id (click it to copy), the **star** — *come back to
this one* — and the **dial**: how finished the work is, as you judge it. The
star is not a status and not a mark; the catalogue has a chip that shows only
the starred.

**The dial** opens a row of stops — *Idea*, *Rough take*, … *Finished* — and
clicking one sets it. The same dial appears in the catalogue's own column, on
a calendar chip and on the dashboard, so how far along something is reads the
same everywhere. There are five stops, a quarter apart, and a work always
stands at one: an empty ring is the first, where every work starts. The
words at the stops are your profile's
([`stages`](/kilna/reference/profile-document/#stages)); a work that shipped
was set to finished when the workspace gained the dial.

**Under the name: marks and tags.** Marks are the flags your profile
offers — *Working on it*, *Not sure*, *The good one* — drawn as small round
tiles, each its glyph in its colour, its name a hover away. Pressing them opens
the profile's marks, each ticked or not: a press raises or lowers one. While
none is raised, *+ Mark* stands in for them. Tags are your own words for
what the work is; the box completes from what the workspace already says, so
a vocabulary converges instead of scattering into near-misses. Neither moves
the work: the status above is worked out from what happened, and these are
what only you know.

**The menu at the end of the row** copies a link to the card, makes a work
of another kind from this one — a video from a song — and deletes the work,
which goes to the [trash](/kilna/guides/the-trash/) with an undo.

**A review sits beside what it reviews.** If your profile has a role that
comments on another — Music ships two, a read against the axes and a critique
of the lines — the Versions tab opens the text on the left and what was written
about *that revision* on the right, one tab per kind. Reading criticism away
from the lines it discusses is reading half of it. On the Score tab, the
revision beside a score is a link to exactly that: the draft that was judged,
with its review already open.

**The trail at the top** names where you are: *Catalogue › Harbour lights*,
with the first part a link back.

**The tabs:**

| Tab | What is there |
| --- | --- |
| Overview | The title, status, kind, the fields your profile defines, and its AI actions |
| Versions | Every draft, by role, with the tree of which was written from which, the editor, and comparison |
| Score | The axes, and what this work has scored before |
| Notes | Notes attached to this work |
| Assistant | The AI panel for this work — see [The assistant](/kilna/guides/the-assistant/) |
| History | Its versions, scores, publications and their days, and the journal's lines, on one axis |

Only the open tab is loaded. Opening a card no longer fetches every version,
score, release, note and chat a work has ever had.

**Drafts belong to their role, and survive a closed window.** Text typed under
one role stays under it, switching back returns what you were writing, and
closing kilna does not lose it. See
[Writing a version](/kilna/guides/writing-a-version/).

## When something happens

kilna tells you what it did, and stays out of the way when there is nothing
to say.

**Saving.** Most fields save when you leave them — there is no Save button
to hunt for. A small *Saving… / Saved* marker appears next to the field
while that is happening, then fades. If a save fails, the field goes back to
what it held before, and a message explains why: nothing is left looking
saved when it is not.

**Messages.** Completed actions announce themselves briefly in the bottom
right — a work added, a slot claimed, something deleted. They disappear on
their own. A message never asks you a question; anything that needs an
answer is a dialog you can cancel.

**Dialogs.** A dialog opens with the cursor in its first field, so you can
start typing without reaching for the mouse. However much it holds, its
buttons stay at the bottom edge and only the part in between scrolls. Once
you have typed into it, a click beside it no longer closes it and throws the
text away; *Esc* and **Cancel** still do, because those you mean. An action
that is not an answer to the dialog — deleting the thing it edits — stands
apart at the left of the buttons, away from **Save**.

The same event is also written to [History](/kilna/guides/the-history/), from
the same wording: the message is what you are told now, the entry is what you
can find later.

**Deleting never asks.** A deletion says what went and offers *Undo* in the
same message. kilna does not put a confirmation in front of it, because a
confirmation costs a click every single time to guard against the rare
mistake, while an undo costs a click only when the mistake actually
happened — and what you deleted is in the [Trash](/kilna/guides/the-trash/)
either way, long after the message is gone.

**So does every other change.** An edit, a move, a choice, a new part of a work:
each says what it was with *Undo* beside it, whichever screen it was made on.
Several quick edits share one line. See
[the keyboard](/kilna/reference/keyboard/) for walking further back.

**When something goes wrong.** Failures are written as sentences about your
work, not as the database's own words. "That is not here any more — it was
probably deleted in another view" is the whole message; the technical detail
stays out of your way unless a screen crashes outright, and then it is
folded behind *Technical detail* for a bug report.

**When a screen breaks.** A screen that stops working is replaced by a small
panel with a *Try again* button. The rest of the window keeps running, and
moving to another screen clears it — one broken screen never takes the app
with it.

**While loading.** Lists and cards show a grey outline of what is arriving
rather than an empty box or a spinner. A screen with nothing in it yet says
what it is for and offers the one thing worth doing there.

## The loop underneath

The frame serves the same five steps everywhere: a work gains versions, a
version earns a score, a score wins a calendar slot, and the slot ends in a
release you mark by hand. See [The loop](/kilna/concepts/the-loop/) for why
each step exists.

## With the window closed

Closing the window leaves kilna in the tray (v1.13), where it goes on looking
after your spaces: it marks out what went out, looks over the week ahead once
a day and keeps the bell - in every space of this machine, not only the one
that was open. What it finds is told by a notification whose click opens the
space at the thing.

- **Click the icon** to bring the window back; **Quit kilna** in its menu, or
  in the search box (`Ctrl+K`), leaves altogether.
- **Settings → General → With the window closed** switches it off: the close
  button then closes kilna, unless something is
  [still going](/kilna/guides/the-assistant/#closing-the-window-while-it-works).
  On Linux it starts switched off, since many desktops show no tray.
- **Start with the system, in the tray** in the same place is off until you
  turn it on. kilna then starts at sign-in without showing its window.
- **Read comments** and **Quiet hours**, below them, say how often the
  audience's [comments](/kilna/guides/comments/) are read, and when not to
  (v1.14).

The same news can come to your phone:
[a bot of your own](/kilna/guides/telegram/) lives in the tray with the rest
(v2.0).

What it says through the system has buttons (v1.15). A comment that came in is
shown in the viewer's words with the work's cover: **Reply** opens it,
**Open the page** shows it on the platform without bringing kilna forward, and
**In an hour** puts it off. In the quiet hours nothing is said, and **System
messages an hour**, in the same settings, says how many there may be - ten,
unless you choose otherwise. What is held comes later as one message; an answer
of the assistant you are waiting for always comes.

A space open on another machine is left to that machine. One looked after
here is opened for the moment it takes, with the same copy kept first as when
you open it yourself.
