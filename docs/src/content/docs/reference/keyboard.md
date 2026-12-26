---
title: Keyboard
description: Every shortcut the application answers to, what happens while you are typing, and where the arrows belong to something else.
---

Press `?` anywhere to see this list inside the application. It is written
from the one list of commands the keyboard and the search box read too, so it
cannot fall behind them, and a key a screen adds of its own is listed while
that screen is open.

## Screens

Press `G`, then a letter. The letters are the initials of the English screen
names, and they stay the same in every language — a shortcut that moved with
the translation would have to be relearned per language. They are read by the
place of the key, not by what it types: on a Russian layout the key that types
`п` is still `G`. A screen the rail does not show for the space's craft has
no letter either.

| Keys | Screen |
| --- | --- |
| `G` `D` | Dashboard |
| `G` `C` | Catalogue |
| `G` `K` | Calendar |
| `G` `Q` | Proposals |
| `G` `J` | History |
| `G` `N` | Notes |
| `G` `P` | Playlists |
| `G` `R` | Register |
| `G` `T` | Trash |
| `G` `S` | Settings |

A screen opens as you left it, the way its entry in the left menu goes back
to it; the keys of the screen you are on start it afresh.

The sequence waits about a second and a half for its second key. If none arrives,
or the key goes nowhere, the sequence is dropped and nothing happens — a forgotten
`G` never turns a later keystroke into a jump.

## Moving around

| Keys | What it does |
| --- | --- |
| `Ctrl+K` / `⌘K` | Find anything: works, drafts, notes, comments, assistant replies. A note opens on the Notes screen, a comment on the Comments screen |
| `Alt+←` | Back |
| `Alt+→` | Forward |
| `Ctrl+P` / `⌘P` | In the box of `Ctrl+K`: pin the command under the arrows to the title bar, or unpin it |
| `Ctrl+J` / `⌘J` | [The dock](/kilna/concepts/the-interface/#the-dock) of tools: open it or put it away. Works while you type |
| `Space` | [The player](/kilna/guides/files-and-covers/#the-player): play or pause, while something is in it |
| `Ctrl+Tab` | The works opened lately: the arrows choose, `Enter` opens |
| `Alt+PageUp` | On a work's card: the work before it in the list it was opened from |
| `Alt+PageDown` | On a work's card: the work after it in that list |
| `PageUp` | On the calendar: the month before, or the week before in the week view |
| `PageDown` | On the calendar: the month after, or the week after |
| `Home` | On the calendar: today |
| `E` | On a work's Versions: write in the open text; `Esc` puts the pen down |
| `F7`, `Shift+F7` | With two versions side by side: the next place they part, the one before. Works while you type |
| `A` | On Proposals: accept what is ticked |
| `D` | On Proposals: turn it down |
| `J`, `K` | On Proposals: the next one, the one before |
| `Space` | On Proposals: tick or untick the row in hand; `Tab` goes to the next |

Back and forward are the browser's own keys, and they work here for the same
reason the address bar would: every screen and every open work is an address
([ADR 0006](https://github.com/lacodda/kilna/blob/main/docs/adr/0006-browser-routing-inside-tauri.md)).
A mouse's side buttons do the same, and so do the two arrows in the title bar,
which go quiet when there is no step to take. Back stops where the space you
are in was entered (v0.245). A tab is changed in place, so opening a
work, walking through any of its tabs and pressing `Alt+←` once puts you back
where you started, scrolled as you left it
([ADR 0114](https://github.com/lacodda/kilna/blob/main/docs/adr/0114-back-is-where-you-came-from.md)).
Walking to the next work with `Alt+PageDown` is made in place too: `Alt+←`
then goes back to the list at the work you stopped on
([ADR 0116](https://github.com/lacodda/kilna/blob/main/docs/adr/0116-a-card-walks-its-list-and-opens-as-its-kind-was-left.md)).

## Actions

| Keys | What it does |
| --- | --- |
| `Ctrl+Z` / `⌘Z` | Take back the last thing you changed |
| `Ctrl+Shift+Z` / `⌘⇧Z`, `Ctrl+Y` | Do again what you just took back |
| `?` | Keyboard shortcuts — this list |
| `Esc` | Close what is open — a dialog, the search box; a text on the whole screen steps back one level |

Each press takes back one thing, newest first (v0.232): the second press takes
back the change before, and so on down the line. The message names what went
and the work it was about - _Taken back: an edit to a work - “Harbour
lights”_. A batch is one step, however many works it moved: a status set on
thirty of them, a plan booked, a week's dates kept, a stack of works thrown
away. Moving a release on the calendar is a step like any other: it goes back
to the day it held.

A file carried into the space goes to the trash with its bytes, statuses
recomputed across the catalogue go back to what they were, and a line on the
dashboard is taken back like a note (v1.9). What nobody can take back is
stepped over: takes a plugin offered, the trash emptied. Only a deletion that
was then purged stops the walk, and undo names it. Deleting is safe regardless
of any of this: it goes to the [trash](/kilna/guides/the-trash/), which is a
drawer, not a shredder.

`Ctrl+Shift+Z` walks the other way (v1.9): what you took back is done again,
one press at a time, until you change something new. A file renamed or moved on
the disk is not done again this way.

To take back one older change and keep what came after it, open the work's
[History](/kilna/guides/the-history/#taking-back-one-change) tab.

A proposal turned down, a chat's question cleared, a source of style packs
removed and a type of space let go are not on this line - they belong to a chat
or to this machine. Each offers **Undo** on its own line when it happens.

What cannot come back at all asks first and says so: deleting for good,
emptying the trash, deleting a chat, posting an answer on a platform.

You will usually not need the key. Whatever you change puts a line at the
corner of the screen naming it, with **Undo** beside it — the same bargain
deleting has made since the beginning: nothing asks you to confirm beforehand,
and one click takes it back afterwards. Since v1.9 that holds for every
change that can be taken back: the edge of a stretch dragged, a scene retimed,
an idea dropped, a verdict settled. Several quick edits share one line, which
offers the last of them; `Ctrl+Z` walks through the rest. Text that saves
itself as you write - a version, a note, a style - raises no line. The
keystroke is for when the line has gone and you have moved on.

## Which of two is stronger

| Key | What it does |
| --- | --- |
| `←` | The left one is stronger |
| `→` | The right one is stronger |
| `↓` | Cannot tell |
| `Backspace` | Take the last pair back |

## In a work's Files tab

| Keys | What it does |
| --- | --- |
| `Ctrl`+click / `⌘`+click | Choose one more file, or let one go |
| `Shift`+click | Choose every file from the last one chosen to this one |
| `Ctrl+A` / `⌘A` | Choose every file the tab shows, on any keyboard layout |
| `Esc` | Let the chosen files go; stop a file being carried; clear the search box |
| `Ctrl+V` / `⌘V` | Bring in the picture on the clipboard as a file of the work |

A plain click still opens the file. What can be done to the files chosen
stands in a bar over the list - see
[Several files at once](/kilna/guides/files-and-covers/#several-files-at-once).

## While you are typing

A shortcut must never cost you a sentence:

- **Letter shortcuts stand aside.** `G` and `?` do nothing while the focus is
  in a text field, a select, or anything made editable. They are letters, and
  in a field a letter is a letter.
- **Shortcuts with a modifier keep working.** `Ctrl+K` opens search from inside
  a field on purpose — it is the way *out* of where you are. `Alt+←` walks back
  from inside the version editor for the same reason: `Alt` types nothing, so
  it interrupts nothing.
- **`Ctrl+S` writes the open text now.** The text in a version saves itself
  a moment after you pause; the key is for the hand that presses it anyway,
  and it writes immediately instead of a moment later.
- **`Ctrl+Z` belongs to the field while you are writing in it.** It is the one
  shortcut with a modifier that stands aside, because inside a text field it
  already means something — take back the word you just typed. Taking back a
  saved edit while someone meant to take back a typo would be the worst kind of
  helpful. A field you have only stepped into, or one just saved, has no typing
  to take back, and there `Ctrl+Z` is kilna's again. A dialog keeps the key to
  itself.

## The arrows belong to what is under them

Bare arrow keys are never taken by the shell. They belong to whatever has
focus, and several things want them:

- the **version list** walks through revisions with `↑` and `↓`, and up and
  down the tree of versions with `←` (to the version the open one was written
  from) and `→` (to the newest written from it), keeping one tab stop for the
  whole history;
- the **search box** and every menu move their highlight with the arrows, with
  `Home` and `End` jumping to the ends and type-ahead finding an item by its
  first letters;
- the **score scale** takes `←` and `→` to move a mark, with `Tab` between axes;
- a **calendar chip** being carried by keyboard is placed with the arrows, and
  `Esc` puts it back where it was;
- a **frame opened full screen** walks scene to scene with `←` and `→`,
  skipping scenes that have no picture yet, and `Esc` closes it;
- an open **scene row** takes `Ctrl+V` to paste a picture from the clipboard
  straight onto that scene;
- a **sung text** being written takes `Alt` + click on a vowel to mark its
  stress, and `Alt+'` to mark the vowel at the caret - again takes the mark
  off, and on *е* it goes *е* → *Е* → *ё* → *е*. The key is found by its
  place, so it is the same key on a Cyrillic layout. See
  [Singing a text](/kilna/guides/singing-a-text/#marking-a-stress).

## A menu on every row

Wherever a row stands for something — a work in the catalogue, a release on the
card, a chat in the assistant — there are two ways to its actions, and both
reach the same list:

- the **three dots** at the end of the row;
- a **right click** anywhere on the row, or a long press on a touch screen.

The row lights up while its menu is open, so it is clear which of twenty rows
the actions belong to.

Either way the menu is keyboard-operable in full: arrows that wrap, `Home` and
`End`, type-ahead that finds an item by its first letters, and `Esc` to leave
without choosing.

## Picking out a run of rows

In the [catalogue](/kilna/guides/the-catalogue/), `Shift` and a click on a
second checkbox take every row between it and the last one you ticked, in the
order the table is showing them. The run follows the first row's state: shift-
clicking out of a ticked row fills the span, out of an unticked one clears it.
