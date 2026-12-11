---
title: Files and covers
description: Attaching files to a work — a cover that shows everywhere, references kept beside it, where a file goes - into the work's folder, or copied into the workspace, the work's folder on disk, and the player on the card.
---

A work can carry files: a cover, a reference, a mix, a subtitle track, the
lyrics as a text. They live on the card's **Files** tab - beside the files
kilna finds in the work's [folder on disk](#the-works-folder-on-disk), which
it looks at and never takes over.

## Attaching a file

Two ways in. **Attach a file** opens the picker; **drop files onto the tab**
does the same. Either way it is any files, and as many as you pick or drag at
once: a picture, a sound, a clip, a text, subtitles, a PDF, an archive (only
pictures until v0.121). A tab with nothing attached draws the place to drop
the first ones. The one thing that has to be a picture is a cover.

Files dropped on a work's row in the [catalogue](/kilna/guides/the-catalogue/)
are attached to that work (v0.172): the row under the pointer is lit while
they are held over it. A drop anywhere else on the window lands nowhere, so a
file never arrives on a work you were not looking at.

## Looking through the files

The bar under the buttons arranges the tab - the attached files and the
folder on disk together - and is remembered on this machine:

- **Images / Audio / Video / Other** - press one or several to show only
  those; each says how many there are. A file is filed by its ending:
  everything that is not a picture, a sound or a clip is *Other*.
- **By type / By folder** - gathered by what the files are, or by where they
  lie: what an attached file is for (the cover, its candidates, a scene's
  stills and clips), and for the folder on disk the folder each file is in,
  the work's own first. Every folder below is read, however deep.
- **Sort by** name, date changed, size or type, and the arrow beside it
  turns the order round.
- **Large icons, tiles, list, table** - the table has the type, the role, the
  size and when the file last changed beside each name. It is one table, the
  groups as rows across it (v0.172), and a heading sorts every group by its
  column - pressed again, the other way round; the bar's sort follows it.

A file says what it is to the work with a tag: **Cover**, **Candidate**, or
**Finished file**.

## Looking at a file

Click a file and it opens inside kilna (since v0.122; a click used to hand it
to another program):

- **a picture** - fitted to the window, with its size in pixels; **+** and
  **−**, or `Ctrl` and the wheel, enlarge it up to four times its own size,
  and an enlarged picture is dragged about with the mouse (v0.172); **Fit**
  and **100%** go back;
- **a clip** - played with its sound and its own controls, the whole screen
  among them, at the speed you pick;
- **a text** - a lyric, subtitles, notes, a table (`txt`, `md`, `srt`, `vtt`,
  `lrc`, `json`, `csv`, `log`, `yaml`) - to read, with **Copy the text**. The
  first 512 kB of a longer one, and the viewer says so;
- **a PDF** - in the window's own reader;
- **anything else** - what is known of it: its name, kind, size, when it
  changed and where it lies.

A sound is not looked at: it plays in the [player on the card](#the-player),
and the file that is playing is marked among the rest.

The viewer opens with the keyboard on its close button, so `Enter` or
`Escape` leaves it. The arrows at the foot - and `←` `→` on the keyboard - go
to the file before and after, in the order the tab shows them. **Show where it lies** opens the
file manager on it, and **Open in its program** hands it to the program your
system opens it with - offered for a picture, a clip, a sound and a plain
document, never for a program.

## What can be done with a file

A right click on a file opens its menu. For any file: **Look at it**, **Open
in its program**, **Show where it lies**, **Save a copy…** and **Copy the
path**; a picture can be made the cover. An attached file is removed from
here - it goes to kilna's trash.

An attached file has two more (v0.172):

- **Rename…** - what it is called on the card, in the catalogue's player and
  everywhere else kilna names it. The file keeps its own name on disk; an
  empty name, or the one it arrived under, makes it go by that again. A
  rename is recorded, so **Undo** takes it back.
- **Move into the work's folder** - for a file the workspace keeps a copy of
  (attached before the space had a media folder, or in a space that has one
  now): the copy moves into the work's folder, to the place a file attached
  today would land, and stays attached. From then on it is yours - emptying
  the trash never deletes it. The other way from **Copy into the
  workspace**, and offered only when the work has a folder to move it to.
  **Undo** moves it back.

A file of the folder on disk has four more: **Rename…** - a name, in the
folder it lies in, never onto a file that is already there; when it is the
file the work is finished as, the choice follows the new name - **Make it
the finished file**, **Copy into the workspace**, and **Move to the recycle
bin**, which asks first. The file goes to your system's recycle bin and is
brought back from there: kilna's own undo does not reach a file on disk.

**Set a cover** attaches a file and marks it as the work's cover in one
step. Setting a second one changes the cover: the newest is the one that
shows, and the one it replaced stays attached rather than disappearing
behind your back. Remove it and the older one is the cover again.

Where the cover is drawn rather than photographed, it is built on the card's
**Cover** tab - see [The cover](/kilna/guides/the-cover/). The pictures a
generator gives back land there as **candidates**, and one is made the cover;
here they are a group of files of their own.

## The cover's shape

The place a release goes out decides the shape of its picture: YouTube wants a
16:9 preview, Shorts a 9:16 frame, a streaming service a square. The shape is
the kind of release's (`cover_format` in the
[profile](/kilna/reference/profile-document/)), so a work that goes out in two
places needs two covers. The **Cover** tab of a clip, an audio release or a
short offers the shapes of the doors its kind has, and says of a shape it
does not go out through yet that it does not.

## The frame

An audio release on a video platform is a track with a picture on it: one
still that stays on screen for the whole song, and a short loop of what moves
in it - a leaf drifting across, dust turning in a beam. A kind whose works
play under one (`"frame": true`; Studio's **Audio**) has a **Frame** tab:

- **the still** - what the picture shows, as you would describe it to a
  generator;
- **what moves** - the one thing alive in a picture that otherwise holds
  still;
- **the loop's length** - 4, 6, 8 or 10 seconds;
- **the camera does not move** and **seamless: the last frame matches the
  first** - two switches, on by default;
- **the negative** - what must not appear.

Since v0.88 the still is **built from the cover** by default - the same idea,
hero, style, ground and mark, without the title - and what you write is added
to it as your own words; **own scene** keeps the still as you write it,
whole. See [The cover](/kilna/guides/the-cover/#the-frame-of-an-audio-release).

Beside them, three blocks to copy into the generator - the still, the loop and
the negative. The loop's block is written for you from the settings - *LOOP
(6 s): the beam turns. The camera does not move at all. Seamless loop: …* -
because a still camera and a seamless join are instructions a model reads,
not a mood it guesses from the picture. Each setting says its sentence and
nothing else does. See
[ADR 0046](https://github.com/lacodda/kilna/blob/main/docs/adr/0046-a-frame-is-a-still-and-a-loop-written-from-its-settings.md).

## Where the file goes

**A work's file goes to the work's folder** when the space has a media folder
on this machine (v0.164): a file dropped on the Files tab or attached goes to
`raw/`, a cover's candidate to `candidates/`, the cover to `images/` - the
folder's own level is for what the work is finished as; in a folder the work
shares with others, it is named after the work. A file that already lies
under the media folder is attached where it lies, never copied. Taking a file
off a work, or emptying the trash, never deletes a file in a work's folder:
it is yours.

**Otherwise a file is copied into the workspace**, not pointed at where it
lay - a style's picture, a card's, a work's in a space with no media folder.
The copy sits in a `media` directory beside the workspace database, named by
an id of its own.

`kilna --settle-media [--space <name>] [--apply]` settles what a space copied
before v0.164: each copy of a work's file is pointed at the same bytes when
they already lie under the media folder - and the copy goes - or else moved
into the work's folder. A plan and a report first, a copy of the database
kept before `--apply` writes.

This is the difference between a cover that keeps working and one that
breaks the day you tidy your downloads folder. It also means the pictures
travel: **a backup takes the files with the database**, into a directory
named after the backup, and restoring brings both back. A workspace is one
folder, and moving it is moving a folder.

The name the file arrived under is kept and shown — it is what you
recognise it by, and often what a generator wrote in it. Inside the
workspace the file is named by its id, so two files called `cover.png`
cannot collide.

Removing a file sends it to the [trash](/kilna/guides/the-trash/), copy and
all: **Undo** brings it back, and so does **Restore** on its row there, until
the trash is emptied. The same goes for a reference taken off a style and a
picture taken off a card of the canon. The original, wherever it came from,
is never touched.

## Where a cover shows

Everywhere a work is drawn small:

- the banner at the top of its card,
- beside its title in the catalogue,
- on its chip in the calendar,
- on the dashboard and in the search palette.

A work with no cover keeps the colour it has always had — a gradient derived
from its id, so a row of works reads as one family. The picture is laid
*over* that colour rather than replacing it, so a cover still loading, or
one whose file went missing, shows the work's own colour instead of a white
hole.

## Files in groups

The tab shows a work's files grouped by what they are for: the cover first,
then the candidates for it, then the stills its scenes are drawn from, then the clips animated from
those, then everything else. A group with nothing in it is not drawn at all.

The grouping earns its place on a storyboard. Scene stills and clips are
files on the work like any other, so a board of fifty scenes with four
candidates each puts two hundred pictures in this tab — in one flat list the
cover would be somewhere in the middle of them. Scene material is normally
handled on the board itself (see [Scenes](/kilna/guides/scenes/)); this tab
is where you see all of it at once, and what it costs.

A file may belong to more than one work: copying a board points the copy at
the same pictures rather than duplicating them. Removing it from one work
leaves the other looking at it, and the bytes go only when the last work
using them lets go.

## The work's folder on disk

Most of what you make for a work never needs to be inside kilna: the renders,
the takes, the stills a generator gave back, the mix you exported last night.
They live in a folder of your own, written by other programs. Since v0.93 the
**Files** tab shows that folder under **On disk** - found by its name, with
nothing to attach by hand.

Two things say where it is:

- **The media folder** - where this workspace keeps its media on this
  machine. Choose it in **Settings → Data**. It is a fact about the machine,
  like which profile is open: it stays out of exports and the profile,
  because on the next computer the same media lives somewhere else. The files
  in it stay yours - a backup or an export does not copy them.
- **The kind's folder** - how a work of the kind names its folder under the
  media folder, set per kind in the profile editor (**Folder on disk**), or as
  `folder` in the [profile document](/kilna/reference/profile-document/#a-works-folder-on-disk).
  `{id}` reads the work's id and `{kind}` its kind; `{title}` reads the
  work's title, `{key}` one of its fields, and `{origin.title}` or
  `{origin.key}` the same of what it is made from - the song, for its clip
  and its shorts. `{n}` is the work's number among the works of its kind made
  from the same song - the 2 of *Tide (short 2)* - so each short can keep a
  folder of its own.

Every profile kilna ships names a folder by the work's id, one per work, flat:
`{kind}s/{id}` in Studio - `songs/<id>`, `videos/<id>`, `audios/<id>`,
`shorts/<id>`, `experiments/<id>`. A folder named by the id stays where it is
when the work is renamed, which a folder named by the title did not (the
shipped templates until v0.120: `songs/{origin.title}`, `.../video`,
`.../shorts/{n}`). The id is not a name to read - you get to the folder with
**Open the folder** on the Files tab or in a catalogue row's menu, not by
looking for it.

Inside a work's folder, the top is for what is finished - the render, the
master, the cover - and what it was made out of lies below: `raw/`,
`scenes/`, `images/`, `drafts/`, `candidates/`. The names are a habit, not a
rule kilna enforces; what holds is that the [finished file](#the-finished-file)
is looked for at the top and never in a folder below, so a take in `scenes/`
is never taken for the finished clip.

A layout of your own is one template away:

| Kind | Folder | A song with the field `code` = `h042` |
| --- | --- | --- |
| Song | `songs/{code}` | `songs/h042` |
| Video | `songs/{origin.code}/clip` | `songs/h042/clip` |
| Audio | `songs/{origin.code}/audio` | `songs/h042/audio` |
| Short | `songs/{origin.code}/shorts/v{n}` | `songs/h042/shorts/v2` |

A work's number is given when it is made from another, past the greatest one
given in its family - a short deleted leaves a gap, never a number given
twice, so a folder named after it is never another short's. The works made
before v0.101 took the number their title carried. When the folders on disk
say otherwise - the second short's files lie in `v3` - type the number over
beside the folder's path on the Files tab.

The code can be one kilna gives by itself. A
[numbered field](/kilna/reference/profile-document/#numbered-fields) -
`"numbered_from": "h001"` - gives each new song the next code as it is made,
so its folder has a name before the first file is rendered; the songs made
before the field was numbered get theirs from **Next code** on the overview,
or all at once from **Fill "Code"** on the catalogue's bar.

A field that a template reads and a work leaves empty is said by name rather
than guessed around. A title is made safe for a folder's name - the
characters no folder may hold are left out - so `AC/DC: Live?` looks in
`ACDC Live`.

**Looked at, never owned.** kilna does nothing to a file in the folder by
itself. It lists what is there, arranged as
[the bar](#looking-through-the-files) says, and a file is
[looked at](#looking-at-a-file) where it lies. **Copy into the workspace** is
how a file of the folder becomes the work's own - a cover, a reference - with
everything [above](#where-the-file-goes) that a copy brings. Two things
change the folder, and each only when you ask for it by name: a file is
renamed, and a file is moved to the recycle bin
([above](#what-can-be-done-with-a-file)).

The one thing kilna makes there is the folder itself, and only when it is
needed. A work is made without one - a year of planned works does not leave a
few hundred empty folders on the disk - and **Open the folder** makes it and
opens it in the file manager, there to drop the first file in. (Until v0.120
a work whose folder was not there offered **Make the folder** first.)

And the one thing kilna removes is a folder with nothing in it: when a work
goes to the trash - deleted, or its making undone - a folder that holds no
file goes with it, and comes back the next time it is opened if the work is
restored. A folder with one file anywhere under it is never removed: not by
deleting the work, not by emptying the trash, not by an undo.

A folder emptied by hand while its work waits in the trash goes when the
trash is emptied, or the work is deleted for good (v0.172); until then it
stood empty for good.

The list is read again whenever you come back to the window, so a render
finished in another program is there when you return.

### Renaming a work whose folder is named by its title

A template that reads `{title}` - or `{origin.title}`, for the works made
from it - names the folder after the work. Renaming the work on its card asks
since v0.172 whether to move the folders the old title named: the work's own,
and those of the works made from it that are named by it, each listed with
where it is and where the new title puts it. **Move** moves them with their
files; a folder nested in another moves with it. Leaving them leaves them
where they are, under the old name - the work then finds no folder until one
is made again. The move is your disk's, not the workspace's: an undo of the
rename does not move the folders back. The shipped profiles name folders by
the id, which a rename never moves.

See [ADR 0091](https://github.com/lacodda/kilna/blob/main/docs/adr/0091-a-works-folder-moves-only-when-asked-and-the-trash-remembers-it.md).

### Moving the folders to a new layout

A folder is found by its template, so a template changed in the profile
points every work at a new place at once - and the files stay where the old
one put them. A space made before v0.120 keeps its templates for that reason.
`kilna --import-ideas <file>` (v0.145) brings a bank of phrases kept as one
markdown file into a space: each section whose heading names a work in
quotes - `## From «Orbit» (draft)` - gives its list lines as fresh phrases
that arose at that work, when the space has a work of that name (a second
quoted name in the heading, a working title, is tried too). A phrase the
space already holds, or the file says twice, is passed over; sections with
no quoted name are left alone. `--documents-tagged <tag,tag>` also marks the
notes carrying those tags as documents. Like the move below it writes a plan
and a report (`import-ideas/<time>/import_plan.md`) and changes nothing
unless `--apply` is said; applied, it keeps a copy of the space beside the
report first, and everything lands as one change an undo takes back.

`kilna --import-songs <dir>` (v0.146) brings the folders of songs a previous
system kept - `<id>/info.md` beside `reviews/`, `shorts/`, `audio-release/`
and `clip/` - into their works: each folder is matched by `source_id` in a
work's fields, else by the title its `info.md` opens with; each section of
`info.md` becomes a note on the work named after its heading, the section
named by `--images-heading <name>` becomes fresh phrases that arose at the
work instead - one for each item of its list, or for the first cell of each
row of its table; a section written as a table is kept as its note too, since
its other columns say what an image stands for - and every page of the four
folders a note named after its folder and file. What the work or the space holds already is passed over. A
plan and a report first, `--apply` to write, a copy of the space kept first.

`kilna --import-channel <dir> --space <name>` (v0.154) brings a channel's
folder from a previous system into a space made from the *Music channel*
profile. The README's `##` sections go to the passport by the words of their
headings - playlists, the literary register as the voice, artists, what
covers must not show as bans, the rest as identity slots named after their
headings - and a section that states a rule is listed in the report to be
written as a [quota](/kilna/guides/the-canon/#quotas-and-banks): a rule in
prose is not one a machine can measure. The register of repeats' stop-list
table becomes terms looked for in pictures, with their rule as the note. The
bank's reference tables become items of the passport's bank - a region's
instruments and devices as attributes, its character as the note - resting
the months the bank's own page says, last used in the month its *taken*
lists name. Each month of the plan becomes a *Month pack* with its arc, and
each row a track with its tradition, genre, tempo, key, mood, sound design,
cover idea and artist, planned on its day - an editor's note a cell carries
in italics, `*(was: ...)*`, is left out of all of them; a month pack's track of the same
title gives it its Suno prompt, its cover's scene, its duration and the
YouTube release it goes out as, booked on its day. `--media <root>` adds
the files of `<root>/<YYYY-MM>/<channel> - <YYYY-MM>/` named as a pack is -
`<channel> – <title> (<formula>).<ext>` - to the track of that title. A work
of the same title is never made twice, and what the passport holds is not written again. A
packed track whose day has passed went out on it, and its release is marked
so (v0.164). `--root <dir>` (v0.164) makes `<dir>` the space's media folder,
so the files are attached where they lie rather than copied, and - while the
track's folder is still the shipped one - files a track into its month's
folder under it, `Music/{month}/<channel> - {month}`, each file named
`<Channel> – <title>`. `--archive <list>` brings in what went out before the
plan: a list of `N. [x] Title (Formula) (DD.MM.YYYY)` lines, each a work
that went out on its day, its picture, sound and video found by number in
the folder the list names (`Files: \`<dir>\``) - `Images/`, `WAV/`, `mp3/`,
`mp4/`, as `NNN - Title (Formula).<ext>` - and named where they lie; an
archive outside the media folder is refused rather than copied. A
plan and a report first (`import-channel/<time>/import_plan.md`, with the
conflicts it found), `--apply` to write, a copy of the space kept first.

Every one of these commands writes to the space `--space` names; with more
than one space on the machine, `--apply` without it is refused (v0.164). A plan
made without it reads the space last opened, and every report names its space in
the first line (v0.180).

`kilna --convert-notes <rules.json>` (v0.147) turns notes brought in from a
vault into what kilna keeps them as. Which notes and headings go where is a
file of rules in your own words - a vault's titles are its owner's - and
kilna is the engine:

```json
{
  "cards": [{
    "title_prefix": "Place · ",
    "kind": "location",
    "headings": {
      "Look": "looks",
      "Palette": "passport:palette",
      "Prompt": "prompt:description",
      "Negative": "picture_bans",
      "Ref-Wide": "angles:wide"
    },
    "fallback": "identity",
    "variants": true
  }],
  "kits": {
    "title_prefix": "Banners · ",
    "archive_marker": "Archive",
    "kinds": { "Avatar": "avatar", "Watermark": "watermark" },
    "prompt": ["Prompt"],
    "negative": ["Negative"],
    "about": ["Idea"],
    "skip": ["README"]
  },
  "documents": [{ "title_prefix": "Analytics · Video review · ", "kind": "review", "title": "Review" }],
  "splits": [{ "title": "Analytics · Edits", "kind": "review", "note_title": "Edits", "work_kind": "video" }],
  "marks": [{ "title": "Analytics · Covers to redraw", "mark": "redraw-cover", "kind": "review", "note_title": "Cover to redraw" }]
}
```

- **cards** - every note whose title starts with the prefix becomes a card
  of the kind, heading by heading: a heading that starts with a key sends
  its text to that section (`section:slot` for named values), the rest to
  the fallback with the heading kept beside the words. A card the canon
  holds by that name already - its title or one of its other names - is
  added to, and what it says already is not said twice. With `variants`,
  "Cape-1960s" beside "Cape" is drawn as its variant. `name_from_heading:
  false` names the card by its title rather than by the heading it opens
  with.
- **kits** - each note becomes a kit of the channel's dressing; its kind by
  a word of the title, the old look by the archive word, its prompt, what
  it keeps out and its idea from the headings or bold labels named.
- **documents** - notes made notes of another kind where they stand: the
  reviews of the videos, attached to their works, made reviews - retitled,
  when `title` is given, since on its work a review needs no prefix.
- **splits** - one note, a `## N. Title` section a work: each section
  becomes a note on the work it names. A work titled with a word in
  brackets - "Harbour lights (video)" - answers to its title without it.
- **marks** - one note naming works a section each: the works are marked,
  and each section can be kept as a note on its work.

A plan and a report first; `--apply` writes it as one gesture, a copy of
the space kept beside the report; `--remove-notes` with it puts the notes
that were converted in the trash, from where they come back.

`kilna --rehome-media` moves the files and switches the templates together,
to the layout the shipped profile names:

```sh
kilna --rehome-media                      # a plan: nothing is moved
kilna --rehome-media --also ~/Downloads   # ...looking into another folder too
kilna --rehome-media --apply              # carry it out
```

It prints the folder of its report - `migration_plan.md` to read,
`migration_plan.json` whole - under `rehome/` in kilna's data folder. Read the
plan before applying it; `--space <name>` plans for a space other than the
last one open, and kilna's window should be closed when it is applied.

- Every file in a folder the stored template finds for a work moves to the
  work's new folder and keeps its place inside. Where one work's folder lies
  inside another's - a clip's inside its song's - a file belongs to the
  deepest work that holds it.
- What lies where the old templates wrote (`songs/` of `songs/{title}`) and
  belongs to no work goes to `_unsorted_migration/` by the path it had.
  Nothing is deleted.
- A folder under `--also` is taken in only when it is called exactly what one
  work is called: what is finished at its top (a clip, a sound, a picture
  named `cover…`) goes to the top of the work's folder, the rest under
  `raw/`. Everything else in that folder is left alone.
- A file that would land on one already there is not written over: it goes
  to `_unsorted_migration/_conflicts/`.
- `_shared/`, anything beside the old templates' folders, and a folder two
  works both resolve to are left exactly as they are, and the report says so.

Applying takes a copy of the database into the report's folder first, moves
the files, removes the folders the moves emptied, and only when every move
landed switches the templates. Run again after a failure, it plans from the
disk as it now is and finishes.

See [ADR 0057](https://github.com/lacodda/kilna/blob/main/docs/adr/0057-a-works-folder-on-disk-is-found-and-looked-at.md).

## The finished file

Of everything in a work's folder, one file is the work itself: the rendered
clip a short is cut from, the short a cutter made, the mixed track. Since
v0.101 kilna knows which.

- **The kind's rule** finds it: **Finished file** in the profile editor, or
  `file` in the [profile document](/kilna/reference/profile-document/#a-works-finished-file) -
  a path inside the work's folder where `*` stands for any name and `?` for
  one character. The newest file it matches is taken. Studio ships `*.mp4`
  for a clip, an audio release and a short; a clip kept as
  `clip/v1/video/v2.mp4` is `v*/video/*.mp4`.
- **Your choice** stands over the rule: **Make this the finished file** on a
  clip's or a sound's tile. A chosen file that is gone is said, not replaced
  by a guess; **Back to the rule** gives the choice back.

The Files tab says above the files which one it is and how it was found, and
marks its tile. A short's [cut list](/kilna/guides/shorts/#the-cut-list)
hands the donor's finished file to a cutter, and a file a cutter made becomes
the short's own when the rule would not have found it.

See [ADR 0070](https://github.com/lacodda/kilna/blob/main/docs/adr/0070-a-work-is-finished-as-a-file-in-its-folder.md).

## Waiting for a file

A generator in the browser saves what it makes into Downloads under a name
of its own - `suno-7f3a.mp3`, `202604112318.png`. Since v0.156 kilna can
wait for that file and put it where it belongs, with no renaming by hand.

- **Arm the receiver.** In a month's table, the copy buttons of a row copy
  the prompt or the cover *and* arm it: the next tracks, or pictures, that
  land in Downloads are that work's. A row with nothing written yet arms it
  all the same, for a prompt typed in the generator itself. On a work's
  card, the **⋯** menu has **Wait for its track in Downloads** and **Wait
  for its cover in Downloads**.
- **A bar above every screen** says what waits for which work, counts down
  what is left of the wait - `12:40 left of 15 min` - and puts it down on
  **Cancel**. One work waits at a time; arming another puts the first one
  down. It stops by itself when its time runs out.
- **Every file that arrives** - only a file that arrived after the press, of
  the kind waited for, once the browser has finished writing it - gets a
  line of its own, and **Move it in** moves it into the work's folder. A
  music generator saves two takes of one prompt: the first moved in is the
  work's track, named after the work, and the ones after it are takes to
  choose from, under `candidates/`. A cover goes the same way: the first is
  kept as `cover` and as the work's cover, the next ones beside it to choose
  from. A track becomes the [finished file](#the-finished-file) where the
  kind's rule takes such a file; a clip's track lies beside its video and
  does not replace it.
- **Not this one** leaves a file in Downloads and the wait goes on. Once
  something is moved in, **Cancel** reads **Done**.
- **A track in a video's box** - an `.mp4` of sound alone - is a track: kilna
  reads which tracks a container holds rather than trusting its name.

**Settings → General → Waiting for a file** sets the folder (Downloads unless
another is chosen), how long a receiver waits - 5, 15, 30 or 60 minutes, or
any number of minutes up to four hours typed beside them - and **Move in
without asking**, which takes what arrives at once, the first file as what
was waited for and the rest as ones to choose from. These belong to this
machine, not to the space.

An assistant working beside kilna - with a music or an image generator of its
own - hands its files over the same way through the
[MCP tool](/kilna/reference/mcp/) `propose_media`: each file with its work and
its role waits as one proposal in its chat, and moves in only when you apply
it.

## Sorting a heap of files

Several takes and covers downloaded in a row land in Downloads under names
of the generators' own. Since v0.157 **Sort files…** - in the catalogue's
toolbar, and under a collection for its works alone - sorts them into their
works in one go.

Drop the files on the window, or choose them (a folder brings its files).
Since v0.177 the catalogue opens it by itself: one file dropped on a row is
attached to that work, as before, but **several files dropped at once** - or
one dropped beside the rows - open the sorting window with them. The row
they landed on is the work for whatever nothing else places.

kilna matches each without guessing:

- **by the work's id** in its name - the whole id, or its first eight
  characters;
- **by the track's tags** - the title a generator wrote into an `.mp3`;
- **by the title** - the work's title as the name, or the longest title
  inside it;
- **by the cover's prompt** - a picture named after the first words of what
  it was drawn from, the way image generators name their files;
- **by the length** - a track that runs within 45 seconds of the length one
  work is meant to run (its **Duration**) and no other's. A length also
  settles which of two works a name answers, and a match by name whose
  length is further off than that is shown in the warning colour and as less
  sure. The table shows a track's length beside its work's: `3:20 of 3:05`.

A table shows every file with what it matched and how sure, and lets you
choose its work and what it becomes: the track, a take to choose from, the
cover, a cover to choose from, the video, a file - or **Leave where it is**,
or **To the recycle bin**. The first file of a kind for a work is taken as
what finishes it, the next ones as ones to choose from; a second download -
`take (1).mp3` - waits where it is unless you let it go. Nothing moves until
**Sort into folders**; what goes to the recycle bin is asked once more.

A picture named by a moment alone - `202604112318.png` - matches nothing.
**Ask the assistant about the pictures** sends those to the assistant, which
looks at each and answers with a proposal: each picture with its work, a
sentence on why, and how sure. Since v0.177 the answer comes back into the
table - each picture's row takes the work and role the assistant gave it,
with its reason under the name - and you change what you disagree with
before **Sort into folders**, as with any other row. A row you placed by
hand while the assistant looked keeps your choice. Once sorted, the proposal
in the chat is marked *Sorted in the matcher* and offers nothing more.

## The player

A work with a sound - attached, or in its folder - gets a player at the top of
its card, under the title: play and pause, the file's name, a bar to move
along, and the time. It stays while you switch tabs, so a song plays while
you read its text or give it a score.

The newest sound comes first: the take finished last is usually the one you
opened the card to hear. When there are several, the name opens a list of all
of them, each with the folder it lies in. A sound's tile on the **Files** tab
plays in the same player.

kilna plays MP3, WAV, FLAC, M4A/AAC, Ogg and Opus.
