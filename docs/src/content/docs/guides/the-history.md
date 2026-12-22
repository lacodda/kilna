---
title: History
description: The record kilna keeps of what you did — the feed, the bell, a work's history on one axis, and what gets swept away.
---

kilna writes down what happens to your work. Adding a work, renaming one,
saving a version, scoring, planning a release, marking one as released,
deleting anything and undoing it — each leaves one line in **History**. A
work's status that follows from it is part of that line: a release going out
is one line, not a second one saying the work is now released. A work it
was made from, whose status follows too, gets a line of its own.

The point is not bookkeeping. It is being able to answer *what happened to
this, and when* three weeks later, when the toast that said so has long
faded.

## The feed

**History** in the sidebar shows everything that happened in the active
profile, newest first. It is read-only. Nothing here can be edited or taken
back from the feed — a record you can rewrite is not a record.

Each line starts with a small tinted mark that says what kind of thing
happened: green for something that landed (a score, a release that went out),
the accent for something made or proposed, amber for something that moved or
wants a look, grey for something deleted, undone or tidied. Under the sentence
a quieter line names what it was about — a release, a version, the assistant —
and the day and time sit at the end. A dot on the left marks the lines that
still need a look.

Two filters sit at the top:

- **Everything** — the full list.
- **Needs a look** — only the entries that are asking for attention, and only
  while they are still unread. The filter counts them, so the head says there
  is something waiting before you switch to it.

**Mark all as seen** clears the second list without deleting anything from the
first.

## Taking back one change

`Ctrl+Z` starts from the newest change. **Undo one change**, on a work's
**History** tab, lists every change of that work that still stands and takes
back the one you pick; what came after it stays (v1.9). A title goes back
while the tempo you set later is kept.

When a later change stands on the one you want - the same field edited again, a
scene added and then reworded - the line names it, and that one goes back
first. kilna never overwrites the later edit to reach the earlier one.

## The bell

The bell in the top bar gathers what asks to be looked at, whatever said it
and in whichever of your spaces (v1.11). Adding a work or saving a version is
recorded but never lights it: a bell lit by everything is a bell nobody reads.

A line says what stands, what it is about and when it came, and a press leads
to where it is dealt with - opening another space first when it is of
another. In the list:

| Line | Leads to |
| --- | --- |
| Comments with no answer, one line however many | The comments |
| A question the assistant stopped to ask | The chat |
| Each thing an assistant proposed, for a work, a style, the canon | [Proposals](/kilna/guides/proposals/), open on it, without leaving your space |
| Facts of the canon that are still drafts | The canon, or the card |
| Files the cloud did not take | Settings, Files |
| A warning of the history | The release, the setting, or the history |
| A copy of the space the cloud did not take (v1.12) | Settings, Data |
| A pack of styles that is new, or has a newer version (v1.12) | The packs |
| A newer kilna, or a newer version of a plugin (v1.12) | Settings, About or Plugins |
| A newer version of a skill or a profile entry you changed (v1.12) | Settings, where it is taken or let go |
| What a plugin finished, or could not, while the window was out of sight (v1.12) | The work |
| Playlists to put right, releases in none, a playlist that differs from its channel (v1.12) | The playlists |
| Numbers an agent brought (v1.12) | The dashboard |

**Seen is not done.** Pressing a line, or **Mark all as seen**, puts the bell
out; the line stays while the thing does, and goes by itself when the comment
is answered or the proposal applied or turned down. A comment that arrives
afterwards lights the line again, and it says how many are new. *Mark all*
marks what is listed: narrow to **Waiting for you**, **Went wrong** or **This
space** first to leave the rest lit. The cross on a proposal turns it down.

**What is new** is a group of its own, **New**. Most of it stands until it is
dealt with, like the rest; what asks for nothing - a new pack in a registry, a
build that is done, numbers that came in - goes once it was seen. Press a dot
or a number in the menu's row to go there; under the pointer the dot says what
it is about.

**Where it is looked for.** Packs and newer versions are asked for over the
network, shortly after kilna starts and once a day: the registries you have
added, and the public releases of kilna and of each plugin that names its
repository. The request carries nothing about you or your work. Untick **New
and updated packs of styles** or **New versions of kilna and its plugins** and
kilna does not ask. The rest is read off your own files.

**Not hearing of something.** The crossed-out bell on a line silences its
source in every space; **Settings → Reminders → What the bell tells of** lists
the sources, ticked while they are heard. On a release that is not ready it
silences one gap for one kind of work instead, see
[Not being reminded](/kilna/guides/planning-a-release/#not-being-reminded).

A proposal an agent sends while kilna is open shows within a couple of
seconds.

The history's own warnings are:

- **A release losing its calendar slot** to a stronger work. That is the case
  where something happened *to* you rather than because of you, and the
  message announcing it was on screen for a few seconds while you were busy
  doing something else.
- **What a release that is not ready lacks** rides with both lines below
  (v0.111) and is said after them in the words its chip uses - *Missing:
  lyrics, a cover* - in the language the window is showing.
- **A release due inside the coming week that is not ready** — missing a
  required version role, or a score. kilna checks at startup and after every
  calendar change, and writes one warning per release and date.
- **The same release, the day before its slot**, still not ready: a second
  line, said outside the window too (see
  [Planning a release](/kilna/guides/planning-a-release/)).
- **A week of assistant runs gone over its budget**, once a week and budget
  (see [The assistant](/kilna/guides/the-assistant/#what-the-runs-cost)).

A warning that happens again after you marked it seen comes back unread — a
repeat is news even when the first one was dismissed. The not-ready warning
deliberately behaves the other way: the same standing gap
noticed again at the next startup stays exactly as you left it, because a
bell relit every morning by the same unfinished work is a bell you stop
reading. Moving the release to a new date is a new situation and warns
afresh.

## Repeats are collapsed

When the same situation is recorded more than once, kilna updates the existing
line instead of adding another. The line moves to the top with a count under
it — `3 times` — so a recurring problem reads as one recurring problem rather
than filling the feed with copies of itself.

## A work's history on one axis

Every work's card has a **History** tab: the whole story of that work on one
axis, latest first. When it was begun; every version, and the one it was
written from (`Lyrics v4 · from v2`); every score and the version it read;
every publication made from it — the clip, the audio, a short — and the day
each went out, or is booked to. What is booked for a day after today stands
above today, under **Ahead**. The days are headed where you are: an evening
in another time zone falls on the day you lived it.

The axis is read off the work itself — its versions, its scores, its
releases — not off this feed. That matters twice. A work brought into kilna
from elsewhere arrives with its versions and scores and not one line about
them, and its axis is whole anyway. And a line of the feed you have read is
swept a week later (below), while a version is kept as long as the work is.

The feed adds what the work itself does not remember: a rename, a status that
moved, scenes put on the board, a proposal that arrived, a score or a version
deleted — what was taken out of a work is part of its story too. A line the
work already says — *version saved*, *scored*, *went out* — is shown once,
from the work.

Every moment leads to where it can be read whole: a version opens on the
Versions tab, a score on the Score tab, a publication on its own card. The
chips at the top take versions, scores, releases or the feed's lines off the
axis and back; the beginning stays. The overview's **Recent** widget shows
the latest of the same moments.

Entries survive what they describe. A line about a work you later deleted still
names it — the title is copied into the entry when it is written, not looked up
when it is read.

## Language

An entry stores *what happened*, not a finished sentence: an action and its
values. The wording is built when you read it, in whatever language the
interface is set to. Switch kilna to Russian and history written in English
reads in Russian, including entries from months ago.

The one thing that does not change is your own vocabulary. Statuses, kinds and
axis names come from your profile, and kilna does not translate the words you
chose — the same rule as everywhere else in the interface.

## A week as Markdown

**Save the week as Markdown** writes this week so far, Monday on, as a short
report: the works made, the versions written, the scores given and the
releases out - each work by its title, with how many times when more than
once - and how many notes and trials were made. For a weekly note, or to
hand to an assistant - and an action of your profile can read the same week
itself, as [`{week}`](/kilna/reference/profile-document/#prompts).

It is read from the workspace's log of everything you asked for, not from
this feed: the feed forgets what you read a week ago, and a report of a week
should not depend on what you happened to read.

## What gets swept

History is the one place in kilna where something is removed for you:

- **Entries you have seen** leave the feed seven days after they were
  written - or after as long as **Settings → Data → History** says: a week, a
  month, three months, a year, or never.
- **Entries you have not** are never dropped, however old.

What leaves the feed is not lost: each line is written first to a page of its
month in the space's `history` folder - `2026-11.md` - with its minute and
the sentence the feed said, in English, as every exported page is. A line
that could not be written to its page stays in the feed.

That is the opposite of the [trash](/kilna/guides/the-trash/), which never
discards anything on its own — and deliberately so. The trash holds things you
might still want; history holds notices, and a notice you have already read and
acted on has done its job. A notice you have *not* read has not, so it stays
until you look at it.

The sweep runs when kilna starts; there is no scheduler.

## History belongs to a space

Like works, notes and the trash, entries belong to the
[space](/kilna/guides/spaces/) they were written in. Opening another space
shows that space's history.
