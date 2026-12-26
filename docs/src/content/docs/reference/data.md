---
title: Data
description: Export, backup and import, one work as a page or a parcel, bringing works in from files or through a plugin, where the workspace file and the application log live, the steps of a restore and why they are taken by hand, and what the workspace records about itself.
---

kilna is local-first: each [space](/kilna/guides/spaces/) is a folder, with one
SQLite file that holds its works, and media kept as plain files beside it with
only a path recorded in the database. See
[ADR 0002](https://github.com/lacodda/kilna/blob/main/docs/adr/0002-local-first-storage.md)
for the reasoning behind that split, and
[ADR 0077](https://github.com/lacodda/kilna/blob/main/docs/adr/0077-a-space-is-a-folder-with-a-database-of-its-own.md)
for spaces.

## Where your spaces live

The first space is created under the platform's application data directory,
in `spaces/`, the first time kilna runs; a new one goes there too. Beside them
is `app.db`, the application's own database: the list of your spaces and the
assistant's settings, which are the same whatever space is open. **Settings →
Data → Workspace file** shows where the open space's database is, and **Show in
its folder** opens its folder in a file manager, so you can point a backup tool
at it directly.

## The application log

What goes wrong where nobody is looking - a file the trash could not remove,
a queued assistant task that would not start, a screen that stopped working -
is written to a log in the application's directory: `logs/kilna.log` beside
`app.db`, whatever space is open. **Settings → Data → Application log** shows
the exact path. It is one plain line per event, with the time, the level and
the part of kilna it came from, and it is moved aside to `kilna.log.1` when it
grows past a megabyte. Nothing in it leaves your machine; attach it to a bug
report when something odd happened.

`kilna --mcp`, the server an agent talks to, is a separate process and writes
its own `logs/kilna-mcp.log`.

## Backup

Backing up copies the whole workspace to a destination you choose. This uses
SQLite's own backup interface rather than a plain file copy — with
write-ahead logging enabled, the file on disk at any instant is not the whole
story, and a naive copy taken mid-write can produce a database that opens but
is missing the most recent changes. kilna's backup is taken through a live
connection instead, so it's complete even if writes are happening at the same
moment.

A suggested file name is generated for you from the current timestamp, in the
form `kilna-YYYY-MM-DDTHH-MM-SS.db` — colons are replaced because they aren't
valid in a Windows file name.

The files attached to your works go with it, into a folder beside the backup
named like it with `.media` at the end. A workspace with nothing attached has no
such folder.

A backup holds everything in the open space, what was set for each plugin
among it. It does not hold the assistant's settings, which are the
application's since spaces (v0.109); your
[media folder](/kilna/guides/files-and-covers/#the-works-folder-on-disk) of
renders and takes, which only ever had its path recorded; the plugins themselves;
or the window's theme and language, which live with the window.

## Copies kilna keeps

kilna keeps a copy of a space's database by itself, in the `backups` folder
of the space:

- **once a day**, the first time the space is opened on that day - the last
  seven are kept;
- **before an upgrade**, when a newer kilna is about to change the
  database's shape - the last three, each named with the shape it had. An
  update started from kilna copies every space first, not the open one alone
  (since v1.37), and is not installed when one of them cannot be copied;
- **before the alpha** (since v1.38), when an early build of the next big
  version is about to take a stable kilna's place - the last three. The copies
  of later updates do not push them out, and the newest never leaves the disk
  for the cloud: it is
  [the way back](/kilna/guides/when-something-breaks/#back-from-an-alpha);
- **before a restore**, of what stood before a backup was put back - the
  last three.

They are taken before anything else touches the database, through SQLite's
backup like the one you take by hand, so what a write-ahead log still holds
is in the copy. They hold the database alone: the files of the space are not
changed by an upgrade and stay where they are. When a daily copy cannot be
taken, because the disk is full, say, that is written to the log and the space
opens all the same. **Settings → Data → Copies kilna keeps** lists the copies,
newest first, with their size.

Any other database in `backups` - a `.db` by a name of its own, or a folder
holding a `kilna.db`, as a tool copies a space before it changes it - is
listed as **taken outside kilna**, dated by its file, and the newest three of
those are kept. A copy goes with the `-wal` and `-shm` files beside it, and a
folder goes whole. The oldest copies are let go of when the space opens.

### Copies in the cloud

A space with a cloud (**Settings → Files → Cloud**) sends each copy there, in
the background, as soon as it is taken: squeezed with zstd - about a fifth of
its size - into `.kilna/backups/` of the cloud folder, a corner of the space's
own that taking stock of the cloud passes over. The disk keeps only the
newest copies, one to three as **Kept on this disk** says; an older one
leaves it once the cloud, asked again just before, shows it whole. A copy the
cloud does not hold, or a cloud kilna cannot reach, keeps it on the disk.
**Kept in the cloud** says how long the cloud keeps the rest; the newest three
stay whatever their age.

The list in **Settings → Data** holds both, each copy saying whether it is
here and in the cloud, only in the cloud, or on its way. What went up is
written in `backups/cloud.json`, beside the copies.

To use a copy from the cloud without kilna, download it and unsqueeze it:
`zstd -d daily-….db.zst` gives the database.

## Restore

**Put back…** beside a kept copy, or **Put back a backup from a file…**,
restores it from inside, without a restart. A copy only the cloud holds is
brought down first, into `backups`. The file is checked first - that
it is a kilna workspace, that this build can open it, that SQLite finds it
whole - and refused untouched otherwise. Then what is here now is kept as a
copy of its own, the backup's rows take the place of the open database's
through SQLite's own restore, and the result is brought up to date as a space
is when it opens: a backup from an older kilna is of an older shape. A backup
taken by hand carries the space's files beside it; the ones here are moved
aside whole, to `media.replaced-…` in the space's folder, and the backup's
take their place. A copy kilna kept has no files, and yours stay as they are.

Nothing may be going while it happens - a run, a queued task, a plugin - as
when another space is opened. Putting back the wrong backup is taken back the
same way: the copy kept before the restore is in the list.

If kilna does not start at all, a backup goes back in **by hand, with kilna
closed**. In the folder of the space:

1. **Quit kilna**, on its icon in the tray or from the search box: closing the
   window leaves it running.
2. **Move `kilna.db` and the `media` folder somewhere safe,** and delete
   `kilna.db-wal` and `kilna.db-shm` if they are there. Those two belong to the
   file you moved: SQLite keeps them beside an open database, and one left beside
   the restored file would belong to another database.
3. **Copy the backup's file here and name it `kilna.db`.** If a folder ending in
   `.media` lies beside the backup, copy it here too and name it `media`.
4. **Open kilna.** A backup from an older version is brought up to date as it
   opens; one from a newer version asks you to update kilna first.

What you moved aside in step 2 is whole, so if the backup turns out to be the
wrong one, the same steps put it back. kilna's own tests follow these steps, so
the page and the application cannot part. **Settings → Data** says them too, by
the names they have on your machine.

## Size, and compacting

**Settings → Data → Size** says what the space takes on disk: the database,
its files and how many, the copies kilna keeps, and the files set aside by an
examination. A deleted row leaves its
room to be used again rather than giving it back, so a space that lost a
board's worth of rows keeps their size; **Compact the database** rewrites the
file without that room and changes nothing else. The line above the button
says how much it would give back.

## Examination

**Examine this space** looks the space over and says what it finds, by name:

- what SQLite says is wrong with the database file itself;
- rows that name a row that is not there;
- files a row names that are not on disk - the broken pictures;
- files attached to nothing;
- files in the space's `media` folder that nothing names - not even the
  trash, whose files wait with their entries;
- plugins that cannot run, each with why, and whether the assistant's CLI
  can be reached.

It only looks until you press. What it finds comes with what to do about it
(v0.220), and nothing it offers deletes a file:

- **Set them aside** moves the files nothing names out of `media` into a
  folder of their own beside it, `set-aside`, a folder each time - each file
  under the folders it lay in, a card's or a work's (v0.258). They are
  not deleted and not in the recycle bin: **Size** counts them and **Show the
  folder** opens it, and what to do with them after is yours. A file written
  in the last minute stays where it is - it may be a picture on its way in.
- **Put back** returns every file set aside that a record names again.
- **Find…** beside a lost copy kilna kept - a scene's still, a cover, a
  style's picture - asks where you have the file and copies it back in, under
  the name the record keeps. Only a file of the same kind: a picture is not
  handed back a clip.
- **Open the work's files** beside a lost file of a work's folder goes to the
  work, where a file renamed or moved is found again.

A backup holds the database, not the files. Put back, it can name files
deleted for good since it was made, and leave files attached since named by
nothing. kilna says so the moment the copy is back, and opens the
examination on them. Putting back a later copy afterwards names the files
set aside once more, and **Put back** returns them.

## Export to markdown

Export writes the active profile's entire contents out as one markdown file
per work, plus the profile's own configuration as `profile.json`, into a
directory you choose. This is the concrete form of "you are not locked in" —
a plain directory of files, readable without kilna, with each work's
structural facts in a YAML front matter block and its full bodies underneath.

Each work's page includes:

- Front matter: the page's `format` number, title, kind, status,
  created/updated timestamps, a pinned tier and its reason when there is one,
  the bookmark when set, the stage as the percentage of its stop (0, 25, 50,
  75 or 100), its `number` among the works made from the same origin and the
  `finished_file` chosen for it when there are any, and every craft-specific
  `meta` field.
- Every version, grouped by role, newest revision first, with the current one
  marked, the revision it was written from named - and the experiment, for a
  version taken from a trial - and the **body in full** — not a summary.
- A table of score history: date, total, tier, who gave it, and the axis
  values behind each snapshot.
- The storyboard, for a work that has one: the scenes as a table — number,
  section, seconds, kind of shot, layer (for a kind that names layers),
  description — then each scene's prompt
  blocks in full.
- The cover, for a publication that has one: the idea, the scene and what it
  keeps out in words, what it is built from by name - the layout, the hero,
  the style, the lettering, the dressing, the ground, the accent, the mark,
  the title - the prompt as it was last copied, and the ideas on its board
  with their verdicts.
- The trials, for an [experiment](/kilna/guides/the-lab/): series by series,
  each numbered with what it moves, its verdict, whether a run starts there
  and the trial it varies, its text in full, who to listen to, what came out,
  and where a kept one went.
- The work's release - a publication goes out once: its place, date
  (scheduled or released), time of day and zone when set, and the link if one
  was recorded.
- Notes attached to the work, with their tags - and for a phrase, its kind
  and where it stands: _phrase used_. A note's whose-words line is written
  after it (_- Old Joy_), and a phrase lists the shelves it stands on
  (_· on Space, Kitchen_).
- Comments on the work, archived ones included: who wrote them, where and
  when, where each stands, the words quoted, and the reply under them.

The front matter is YAML as a parser reads it: a number, a yes or no and a
list are themselves (`bpm: 96`); a text is written bare, or in double quotes
with every escape when it could be read as something else - a title that
begins with a digit, or holds `: `; and a text of several lines is a block
under its key.

The `format` line is for a reader written against these pages: it says which
shape the page takes, and moves when a field changes meaning or a section
changes shape — not when a field is added. Pages written by v0.230 and later
say `format: 9`: the front matter is written as above, where before every
value was quoted and a field of several lines broke the block. v0.113 to
v0.229 wrote `format: 8`: a work's page can be [read back](#bringing-works-in). Each
version's body stands between two comment lines, `<!-- kilna:body ... -->`
and `<!-- kilna:end -->`, and the page ends with the work's parcel in a
comment - a renderer shows neither. v0.106 to v0.112 wrote `format: 7`: the
conversations go out too, in a `chats` folder, a page each (see below).
v0.100 to v0.105 wrote `format: 6`: a card of a board is
called by the entry of the library it links to, and an entry in `notes.md`
says its medium and year. v0.99 wrote `format: 5`: a work's page carries the boards of its
[conception](/kilna/guides/the-conception/), board by board and topic by
topic, each card with its fields, where it came from and the verdict. v0.95
to v0.98 wrote `format: 4`: a publication's page carries its cover and its
board of ideas, an experiment's its trials, and a version taken from a trial
says so.
v0.93 and v0.94 wrote `format: 3`: a note's text may show pictures, and the
export carries them in a `media` folder beside the pages - `![](media/<name>)`
in `notes.md`, `![](../media/<name>)` on a page one folder down. v0.50 to
v0.92 wrote `format: 2`; earlier exports carried no line, which reads as
format 1.

Notes not attached to any work are written to a separate `notes.md`, a
phrase with its state under it and a line _on: ..._ naming its shelves, and comments about no work to
`comments.md`, rather than lost. The calendar's [time off](/kilna/guides/planning-a-release/#time-off)
goes to `time-off.md`, one line per span, earliest first: its days and its
name. The [register of repeats](/kilna/guides/the-register/)
goes to `register.md`: every term by strictness, with its forms, kind, topic
and note, how many works carry it at the moment of the export, and for an
image or a scene the works named for it; then every way of singing you keep,
written → sung. A term that is not spent stays in the record for how it is
sung and is listed under _sung_; the page has no _words_ section.

Every [chat](/kilna/guides/the-assistant/) goes to `chats/`, a page each: the
chat's name, the work it is about, when it began and was last used and what
its runs cost in the front matter, then each question and answer under its
heading with the minute it was said - an answer you
[starred](/kilna/guides/the-assistant/#starred-answers) marked _starred_, one
an agent sent from outside the window marked with its client - and under an
answer what it proposed and whether that was applied, dismissed or left. The
same page is what **Save as Markdown…** in a chat's menu writes for one chat.

File names are derived from each work's title with unsafe
characters replaced and a short id suffix appended, so two works sharing a
title never overwrite one another — and non-ASCII titles are kept as-is,
since a title in Cyrillic or any other script should stay readable in the
exported file name.

## One work, out

A work's menu on its card - the three dots beside its title - takes it out by
itself, three ways:

- **Save as Markdown…** writes its page to a file you choose: the page the
  export writes for it, under the name it has there.
- **Copy as Markdown** puts the same page on the clipboard.
- **Pack to carry…** writes a `.kilna.zip`: the work's _parcel_ as
  `work.json`, the same page as `work.md`, and its files under `media/`.

A parcel holds what is the work's own: its fields, tags and marks, every
version with its number and the version it was written from, its scores, its
release and what that goes out under, its notes with the pictures in them,
its cover and its frame as their constructors hold them, its storyboard with
the stills and clips drawn for each scene, and its files.
It keeps the ids and the dates everything was made under, so the work that
arrives elsewhere is the same work, scored on the same days.

What a parcel leaves behind is what points at the space it came from: the
collection it stands in, the works it was made from, the cards of the canon
and the bricks of the dictionary, an experiment's trials, the boards of its conception,
comments and chats. The page says them in words; the parcel does not carry
them. Your [media folder](/kilna/guides/files-and-covers/#the-works-folder-on-disk)
of renders and takes is not carried either - it only ever had its path
recorded.

A scene's bricks are ids of the space they were picked in, and the
dictionary stays behind. Since v0.174 a parcel lists each brick its scenes
name: its id, type, name and the set it came from. The space it lands in
finds each brick by the same id, then by the same set brick, then by a brick
of the same type and name. A brick it has nothing like is left out of the
scene, and the toast after **Bring in** counts it. A scene's built frame and
its staging (what its shot is of, its disc, its ground) travel with it. See
[ADR 0093](https://github.com/lacodda/kilna/blob/main/docs/adr/0093-a-frame-says-none-a-scene-stages-itself-a-parcel-names-its-bricks.md).

Since v0.251 a parcel names the [playlists](/kilna/guides/playlists/) its
release is in. The space it lands in puts the release in the ones it has by
those names, and the toast counts those it has not: none is made for it.

Since v0.203 the cover and the frame travel too, and their bricks - the
style, the lettering, the layers, the movements of the loop - are found the
same way. A brick found under a type this craft draws in another form than
its place asks for is left out with the rest. What they name of the canon -
the hero, the channel's mark, the details turned on or off - is found only
by its id, so it stays when the space is a copy of the one the work came
from and is left out elsewhere: a cover whose hero is not here is still a
picture of a person, and a frame whose own hero is not here has none rather
than the cover's. The toast counts both. A kind here with no cover, or one
that plays under no picture, takes the work without it.

## Bringing works in

**New → From files or a text…**, **Settings → Data → Bring works in…** and
_Bring works in from files_ in the palette open one dialog. Hand it files, a
folder, or a text pasted into its box; it lists what it found, what each is
called and where it stands, and writes nothing until you press the button.

- **A page kilna wrote** - from an export or **Save as Markdown…** - comes
  back as the work it was: its kind, its versions with their numbers, its
  scores, its release, its notes and its board. The bodies are read from the
  page itself, so a text you changed in the file is what arrives; everything
  else is read from the parcel at the page's foot, and editing a table of the
  page changes nothing. A page carries no files.
- **A `.kilna.zip`** comes back the same way, with its files.
- **Any other `.md` or `.txt`, or a pasted text,** becomes a new work of the
  kind you name, with the text as its first version. Its title is the
  `title` of its front matter, else a `# heading` that opens it, else the
  file's name; a pasted text is called by its first line unless you say
  otherwise. `tags` in the front matter become the work's tags; the rest of
  a front matter is dropped. A value may be quoted, with its escapes, or a
  block under its key, literal or folded.

A folder is read by its own files - `.md`, `.markdown`, `.txt`, `.zip` - and
not by the folders inside it: point it at an export's `works` folder, not at
the export, which holds pages that are no works beside it.

Bringing in only adds. A work already here is passed over - the same work by
its id, or for a text from outside one of the same title - and so is one you
deleted here, even after the trash was emptied. Nothing is merged and nothing
is rewritten, so the same folder can be brought in again after more files
were added to it. Each work arrives whole or not at all, and one that cannot

- a kind, a role or a place this space's profile does not have - says why in
  the list while the rest arrive. A carried score is weighed by the profile of
  the space it lands in, and a status this space does not name becomes the one
  a new work starts in.

A page written before v0.113 has no parcel and is refused: export again to
get one that reads back. Bringing a work in is one step for **Undo**, which
puts it in the [trash](/kilna/guides/the-trash/). The reasoning is in
[ADR 0081](https://github.com/lacodda/kilna/blob/main/docs/adr/0081-a-work-leaves-and-arrives-as-a-parcel.md).

## Through a plugin

A [plugin](/kilna/guides/writing-a-plugin/#bringing-in) can read what kilna does not
(v1.40): the table of a platform, the library of a service, a folder another program
wrote. **Settings → Data → Bring in through a plugin** has a tile for each thing the
installed plugins read. Press one, choose the file or the folder when it asks for one,
and the rows it found are listed before anything is written:

- **release numbers** - the row is of a work that is here, known by the link of its
  release or by its whole title. **new release** - the work is here and goes out
  nowhere yet: it is given the release the row tells of;
- **choose the work** - the row has numbers and its title only looks like some. kilna
  does not guess: say which work it is, look for another, or make it a new one. Each
  work offered says its kind and the day it went out, which tells two of one name apart.
  **Need an answer** leaves only these rows in the list;
- **new work** - nothing here has that title. **A new work becomes** says its kind when
  the row does not. It starts as the kind whose places take the links of the rows: a
  table of a video channel makes videos;
- **already here** - the same numbers stand, or a work of that title does. Nothing is
  merged into a work that is here;
- **no release** and **deleted here** are passed over too, and the row says why.

**Bring in** writes the ticked rows as one step, with a line in the
[history](/kilna/guides/the-history/) naming the plugin; one **Undo** takes all of them
back. The plugin itself writes nothing and is not shown the space.

The other way, **Take out through a plugin** hands a plugin every work of the space,
with its texts and its release, to write where you say. Each heading is there only
while an installed plugin offers something under it. The reasoning is in
[ADR 0217](https://github.com/lacodda/kilna/blob/main/docs/adr/0217-a-plugin-reads-and-kilna-brings-in.md).

## Import from a predecessor

kilna can bring in a slice of a predecessor workspace — the command exists for
migrating out of an earlier personal tool, not as a general-purpose importer
for arbitrary data. Existing titles are skipped rather than duplicated.

Besides the works, the import brings the predecessor's register of repeats and
its bank of ideas when the source has them. Each term arrives with its
strictness, topic and note; a term written with alternatives — _свеча / свечи_,
_мыть(ся)_ — arrives as a word and its forms, and one with a placeholder —
_всего лишь X_ — as a pattern. The works an image or a scene was listed in are
named for it where a work of that title is here; for wording they are not
brought, because the register reads them off the texts. The predecessor's bank of
ideas arrives as phrases, in the state they were left in, and notes; every
other idea arrives as a note tagged `idea`. A term already in the register, or a note with the same words, is
skipped.

A title you deleted here is skipped too, even after you emptied the trash:
the workspace remembers what it deleted (see below), and an import that
resurrected it would be undoing a decision you made. The report says how
many were left that way. To have one back, restore it from the
[trash](/kilna/guides/the-trash/) while it is still there.

## What the workspace records about itself

Three kinds of record are kept alongside your data. The first two are
written by the database itself rather than by any screen, so nothing can
skip them:

- **A trace of every deletion.** Which row went, from which table, when, and
  whether it was restored since — without its contents. It survives emptying
  the trash and is what lets the import above tell _deleted_ from _never
  here_. A [link between works](/kilna/guides/made-from/) is traced the same
  way, and so is a cut — one stretch of a short's splice, taken from a donor
  video.
- **A clock per field.** For everything you edit in place — a work, a
  release, a note, a scene, a collection, a profile, a chat, a board note —
  the moment each field last changed, not just the row. Saving a form with the same
  values leaves no mark.

The third is written by the application, because only it knows what you
meant:

- **A log of what you asked for.** Every change you make — creating a work,
  editing it, scoring it, scheduling a release, moving a batch of works to
  another status — is recorded as the thing you asked for, together with
  everything carrying it out produced: the identifiers, the moment. One
  gesture is one entry, however many rows it moved, so a change of status
  across a dozen works reads as the one action it was. A gesture made of
  several entries - a package kept, a work made from another - marks them as
  one, and undo takes them back together; an undo is an entry too, and the
  log replays it. Nothing is folded
  together and nothing is trimmed by age: the log is complete or it is not
  the log.

  It is not the [history](/kilna/guides/the-history/) you can read on screen.
  That one is written for you, in your language, and forgets old news on
  purpose. This one is written for the machine, and its use is that the
  workspace can be rebuilt from it: play the entries back into an empty
  database, and you have the same one.

Beside them, two records belong to the machine rather than the workspace,
and are kept out of the log, the export and any merge: the **media folder**
each workspace keeps its files in on this computer, and **what was heard**
in a video's finished file - where its parts begin and the parts worth a
short (v0.103) - kept with the file's path, size and moment of last writing
and offered only while the file stands as it was heard.

All three name the **device** that made the change: an identity the workspace
mints for itself the first time it is opened by this version, and keeps for
life. A restored backup keeps it too — it is the same workspace, continued.

None of this is shown in the interface today. It exists so that the day two
copies of a workspace meet — a second computer, a phone — the facts needed to
merge them honestly are already there for everything written since this
version, rather than only from the day the merge was built. The reasoning is
in [ADR 0012](https://github.com/lacodda/kilna/blob/main/docs/adr/0012-deletions-leave-a-tombstone-and-fields-carry-clocks.md)
and, for the log, [ADR 0014](https://github.com/lacodda/kilna/blob/main/docs/adr/0014-an-operation-records-the-intent-and-what-it-generated.md).
