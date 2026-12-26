---
title: Spaces
description: A space is a folder with a database of its own - a channel, a blog, a book. Making one, switching between them, moving one to another machine, opening one by double-click or by a link, and what happens when a space is open somewhere else.
---

A **space** is one body of work kept apart from every other: a channel of
songs, a blog, a novel, a podcast. Each is a folder of its own, with its own
works and versions, its calendar, its canon, its register of repeats, its
history and its trash. Two spaces never see each other's works - two channels
of songs are two registers of repeats and two calendars that never mix.

```text
<a space's folder>/
  space.kilna   what the space is: its name, its kind, its colour and mark
  kilna.db      everything in it
  media/        the files attached to its works
  assistant/    the empty folder the assistant's runs start in
```

## Kinds

A space is made of one of the profiles kilna ships - **Studio** (songs, clips,
shorts), **Music channel** (tracks made with a generator and published on a
rhythm, since v0.150), **Blog**, **Novel**, **Podcast**, **Poetry** (poems,
translations and reading sets, since v0.129), **Newsletter** (issues, special
editions and sequence emails, since v0.129) or **Empty** - and speaks that
craft's words from then on. The kind is a starting point, not a cage: the
profile inside the space is its own copy, and editing it in **Settings →
Profile** changes that space alone. Two spaces of the same kind are as normal
as two of different kinds.

**Empty** is for a craft kilna does not ship: one kind of work with a text,
and the rest - kinds, axes, statuses, fields, actions - named by you in the
profile editor.

## Types

A **type** is a profile kept as what a new space is made of. When a space's
vocabulary has grown into your own - axes reworded, statuses added, actions
rewritten - **Settings → Profile → Save as a type…** keeps it under a name,
and **New space…** offers it beside the shipped kinds. A second channel then
starts with the first one's words instead of the shipped ones.

A type lives on this machine, in kilna's own data, and is listed in
**Settings → Spaces → Types**, where it can be renewed, renamed, written out to
a file or deleted - and where **Import a type…** reads one from a file, so a
vocabulary travels between machines as one document.

A type keeps what is your own and the name of the shipped profile under it
(since v1.40), so a space made of it a year later starts with that year's kilna
and your words. It stays a space of the kind the type grew from, so what a later
version of kilna adds to that kind - a new action, a new field - reaches it as
it reaches any space of that kind. Works are not part of a type: a space made of
one is empty.

The [styles](/kilna/guides/styles/) go along (since v1.40): the ones you wrote
or reworded in the space, and the ones that came with packs, with their sample
pictures. A type written to a file holds the words of the styles and not the
pictures.

### Renewing a type

The space a type came from goes on growing. **Renew from this space…** in the
type's menu, or **Renew the type…** in **Settings → Profile** of a space made of
it, lists everything the open space has otherwise: what was added, reworded,
taken out or moved, and the styles. Untick what is this space's alone, and
**Renew the type** writes the rest. **Undo** puts the type back as it was.

Beside the list stand the spaces made of the type, and what the renewal is to
each. A space takes it when you next open it:

- what you have not touched there is renewed by itself;
- what you changed there stays yours, and where the type says the same thing
  otherwise, its version waits in **Skills** and **Profile** to be taken or
  turned down;
- a space told not to follow stays as it is.

The history of the space says how much it took, and one undo takes it back. It
is not taken again by itself after that: **Take it** in **Settings → Profile**
does.

**Take what is new in the type** in the same place is the switch that stops a
space following. A type can be renewed only from a space of its own kind. A
space made before v1.40 follows nothing: **Change the base…** there offers your
types beside the shipped profiles. Deleting a type changes nothing in the spaces
made of it.

### Profiles other people made

**New space… → From the registry** (since v1.40) lists profiles written by other
people: kilna's own registry is
[github.com/lacodda/kilna-profiles](https://github.com/lacodda/kilna-profiles),
and anyone can add to it. The list is read when you open it; nothing is asked of
the network before that. A copy is kept, so a profile you have looked at is there
without a network too.

A profile says who made it, what it stands on, what it adds, what it takes out
and which kilna it needs. **Read** opens the skills its author wrote or reworded,
with their whole text: that text goes to your assistant when you press the
button, so look through it first. The ones that may go to the web are marked.

Taken, the profile is a type like your own, and the space follows it. When the
registry has a newer version, the list says **newer version**: **Renew now**, or
making a space of it, brings your type up to date. What you changed in the type
stays, and **Undo** puts the type back as it was.

**Another address…** at the foot of the list reads another registry in place of
kilna's: a repository on GitHub, a site that serves an `index.json` over https,
or a folder on this machine. An empty address is kilna's own again.

## The first start

On a new machine kilna makes a space so the window has somewhere to stand,
and welcomes you into it (v0.129): whether Claude Code is on the machine -
the assistant waits without it, nothing else does - then what the space is
made of, its name, colour and mark, and **Start with a demo**; then your
first work, by its title and its kind - the space's first unless you pick
another - opened on its card, or **Look around first**. A
Studio stays the space kilna made; any other kind is a new space, and the
untouched first one goes. **Later** puts the welcome off to the next start.

**A demo** is a handful of made-up works at every stage - versions to
compare, a score, notes, a card of the canon, the boards of the piece still
at its idea (two scenarios, one starred, and a concept), words of the
register its texts use, a collection gathering the works and a slot on the
plan for the one half done. Studio's adds releases booked for the coming
days, a place and a theme in the canon, an experiment in the lab with its
trials judged, three styles of the dictionary, the clip's board of cover
ideas drawn in them, its storyboard and the first comments on its teaser -
so each screen has something on it.
It is written through the ordinary gestures, so it is in the history and is
deleted like anything else, and it goes only into a space with no works:
**New space…** offers it too.

**First-visit hints.** The first time a screen opens on a machine it says,
in two sentences, what it is for - once: the next visit is quiet whether or
not **Got it** was pressed. **No more hints** puts all of them away, and
**Settings → General** brings them back.

## Making one and switching

The button at the foot of the menu shows the space that is open. Press it to
see the others, newest first, and open one: the window swaps to it without a
restart and stays on the screen you are on (v0.236): from the calendar of
one channel to the same month of the next. A work that was open gives way to
its list. The rest is the next space's own, as you left it there (v0.245): its
filters, its open note, the works opened lately. And kilna started again opens
each space where you closed it. **New space…** asks what the space is
made of - a shipped kind, one of your types or a profile from the registry - a
name, a folder if you want it elsewhere than beside the others, a colour and a
mark, makes it and opens it. **Manage spaces** opens
**Settings → Spaces**, where each can be renamed, given another look, shown in
its folder, or put in the trash.

The command palette (**Ctrl+K**) offers every other space too: type its name.

While something is going - an assistant run, a task waiting for a slot, a
plugin - the window stays where it is, and says so: each of them would finish
into the space it began in.

## The trash, and forgetting

A space in the trash is off the menu, and its folder is untouched. From
**Settings → Spaces** it can be taken back, or **forgotten**: taken off the list
for good. kilna never deletes a space's folder - a forgotten one is still on
disk, and double-clicking its `space.kilna` brings it back.

## Settings: the application's and the space's

**Settings** lists two groups. The application's are the same whatever space
is open: how the window looks and speaks, the work card, the assistant (the
model, how many runs at once, what a run may read, the week's budget), agents,
and the spaces themselves. The space's open with it: its profile - the words,
the rhythm, the calendar, the window of repeats - what its plugins are told,
and its data.

The week's budget is one for all your spaces: what the runs of every space
cost this week counts against it together.

## Backing up and moving

A space is its folder. Backing it up, or carrying it to another machine, is
copying the folder whole. On the other machine, double-click its `space.kilna`
to open it: kilna adds it to its list, and finds its files where the folder
is now. A copy opened beside its original becomes a space of its own.

**Settings → Data → Backup** still makes a backup of the open space's database
while it is in use, with its files beside it; see [Data](/kilna/reference/data/).

## Open on another machine

A space kept in a synced folder can be open on two machines at once, and two
windows writing one database through a sync would lose one's work to the
other's. So the window that opens a space leaves a `kilna.lock` in its folder
and renews it every minute. Another machine that finds it fresh opens the space
**for reading only** - a banner says who holds it, and a save is refused in
one sentence - until it is closed there. A hold left behind by a window that
crashed goes stale after five minutes and is taken over.

## Links into a space

`kilna://<space>/work/<id>` opens a work from anywhere a link can be followed -
a note in another app, a calendar entry, a message to yourself. The space is
its name, with spaces and letters beyond ASCII percent-encoded as a link needs
them: `kilna://Night%20Shift/work/3f2c…`. Following one opens the space if it
is not open, and the work in it. The installer registers the scheme.

**Copy link** in a work's menu gives exactly such a link, its space named.
Pasted into a note in kilna it leads to the work as well.

## Portable kilna

A file named `kilna.portable` beside `kilna.exe` makes that copy portable: its
data, its log and the spaces it makes live in a `data` folder beside it, and a
space under it is remembered by its place there, so the copy keeps its spaces
when the drive it is on changes its letter.

**One instance per folder of data** (since v0.130). Starting kilna again on
the same data brings the open window forward; a portable copy, or a copy
started with `--workspace <dir>`, is an instance of its own and runs beside
the installed kilna - with its own window state and its own webview storage.

**Its own links** (since v0.203, Windows). A portable copy has no installer
to register `kilna://`, and the installed kilna does not hold its spaces: as
it starts, the copy registers a scheme of its own for the current user -
`kilna-copy` and ten letters of its folder, the same at every start - and
**Copy link** writes its links in it, so a link it gave opens the copy. The
installed kilna's `kilna://` is never touched. Moved to another folder - or
its drive given another letter - the copy registers a new scheme, and the
links it gave before lead nowhere. On macOS and Linux a portable copy still
writes `kilna://` links, which open the installed kilna. See [ADR 0120](https://github.com/lacodda/kilna/blob/main/docs/adr/0120-a-portable-copy-writes-its-links-in-a-scheme-of-its-own.md).

**A demo stand.** `kilna --demo-all` (with `--workspace <dir>` for a folder
other than the copy's own) makes a stand: one space of every shipped craft,
each filled with its demo; run again, it wipes the stand - its log and any
kept copy with it - and makes it anew.
It refuses a folder that holds spaces and was not made a stand by it - a
file `demo-stand` marks one. `kilna --seed-demo` fills one space with its
demo while it holds no works - `--space <name>` says which, and has to when there
is more than one (v0.180); in the
window, **Settings → Spaces** offers **Fill with a demo** on the open space.
The demo speaks the window's language: Russian when the window is in Russian,
English otherwise.

What it says as it makes one - taken, like the pictures on this site, from the
build the site documents:

<!-- transcript: demo -->
```console
$ kilna --demo-all --workspace demo
Demo - Studio: 8 works, 6 notes, 2 releases
Demo - Novel: 3 works, 3 notes, 1 releases
Demo - Podcast: 3 works, 3 notes, 1 releases
Demo - Blog: 3 works, 2 notes, 1 releases
Demo - Poetry: 3 works, 2 notes, 1 releases
Demo - Newsletter: 3 works, 2 notes, 1 releases
Demo - Music Channel: 5 works, 4 notes, 1 releases
```

`--workspace=<dir>` says the same in one word.

## From one database to spaces

Until v0.109 one database held every profile, and the picker at the foot of
the menu switched between them. The first start of v0.109 moves that database
into spaces, once:

- a copy of it is kept beside it first, as `kilna.before-spaces.<moment>.db`;
- the profile with works - the one that was open when it has any - becomes the
  first space, and the database itself moves into its folder with its files;
- every other profile with anything in it becomes a space of its own;
- the shipped profiles nobody used are taken out;
- the window asks what each new space is called the first time it opens it.

[ADR 0077](https://github.com/lacodda/kilna/blob/main/docs/adr/0077-a-space-is-a-folder-with-a-database-of-its-own.md)
records why a space is a database and not a profile in a shared one.
