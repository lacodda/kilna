---
title: Files and covers
description: A work's files as one list - its folder on disk and what kilna records of it together, a cover chosen among the work's own pictures, a file found again when it moved, where an attached file goes, and the player on the card.
---

A work can carry files: a cover, a reference, a mix, a subtitle track, the
lyrics as a text. They live on the card's **Files** tab, as one list (v0.189):
the files of the work's [folder on disk](#the-works-folder-on-disk) and what
kilna records against the work, together. A file is drawn once, however many
things kilna records of it, and says on itself what it is to the work.

Until v0.189 the tab drew two lists - the attached files, grouped by what each
was for, and under them the folder on disk - and a file attached where it lay
stood in the first list only, though it lay in the second.

## Attaching a file

Two ways in. **Attach a file** opens the picker; **drop files onto the tab**
does the same. Either way it is any files, and as many as you pick or drag at
once: a picture, a sound, a clip, a text, subtitles, a PDF, an archive (only
pictures until v0.121). A tab with nothing attached draws the place to drop
the first ones. The one thing that has to be a picture is a cover.

A picture on the clipboard comes in with **Ctrl+V** while the tab is open
(v0.202): a frame copied from a generator's page, a screenshot. It comes in
as a dropped file does, asked about when the space already has it. A paste
into the search box stays the box's.

Files dropped on a work's row in the [catalogue](/kilna/guides/the-catalogue/)
are attached to that work (v0.172): the row under the pointer is lit while
they are held over it. A drop anywhere else on the window lands nowhere, so a
file never arrives on a work you were not looking at.

A file the work already has does not come in a second time (v0.190), under
whatever name it arrives. kilna compares the bytes, not the names. A file
brought in again is not copied. The window says where the one the work has
lies, with **Show** to look at it. In a batch it says how many came in and
how many were skipped, naming the skipped ones. A picture brought in as the
cover is the cover where it already lies. A picture brought in as a
candidate, a still or a clip is given that role where it lies, if it lies in
the work's folder.

Where the space looks for a file it has, and what it does with one, is the
space's to say in **Settings → Files** (v0.191). It can look across the whole
space - every work's files and the whole media folder - not only the work.
And it can ask instead of leaving the file out: the window then asks once
for the batch, **Leave out**, **Bring a copy** or **Link in**. Linking in
gives this work a name of its own for a file another work holds: a hard
link, the same bytes under two names, with nothing more on the disk. Change
the file in one work and it changes in the other - that is what a shared
backdrop is for. **Bring a copy** is there when you want two files.

## Looking through the files

The top of the tab says where the work's folder is - its path, **Open the
folder**, the work's [number](#the-works-folder-on-disk) and the
[finished file](#the-finished-file) - and **↻** reads it again. Under it, a
bar arranges the list, remembered on this machine:

- **Images / Audio / Video / Other** - press one or several to show only
  those; each says how many there are. A file is filed by its ending:
  everything that is not a picture, a sound or a clip is *Other*.
- **By type / By folder** - gathered by what the files are, or by where they
  lie: the top of the work's folder first, then each folder inside it, every
  one read however deep. After them, **Kept in the space (media/)** - copies
  the space keeps of its own, from before it had a media folder - and
  **Elsewhere on the disk**, for a file recorded where it lay outside both.
- **Sort by** name, date changed, size or type, and the arrow beside it
  turns the order round.
- **Find by name** - the box at the end of the bar shows only the files
  whose name, or the folder they lie in, has what is typed, in any case
  (v0.202): `take`, `clip/v1`. **Esc** in the box clears it.
- **Large icons, tiles, list, table** - the table has the type, where the
  file lies, its role, the size and when it last changed beside each name. It
  is one table, the groups as rows across it (v0.172), and a heading sorts
  every group by its column - pressed again, the other way round; the bar's
  sort follows it.

A file says what it is to the work with a mark on its tile, and in words in
a list and a table: the **Cover**, a **Candidate** for it, the **Finished
file**, a **Still** or a **Clip** of a scene - with the scene's number. A
storyboard of fifty scenes is two hundred pictures; the marks say which is
which without sorting them into lists of their own, and the scenes
themselves are handled on the board (see [Scenes](/kilna/guides/scenes/)).

**One file, several names.** A hard link is one file under two names - the
same bytes in `images/cover.png` and at the top of the folder. It is drawn
once, with **2 places** on it; the pointer over it lists the places.

See [ADR 0109](https://github.com/lacodda/kilna/blob/main/docs/adr/0109-a-works-files-are-one-list.md).

## Looking at a file

Click a file and it opens inside kilna (since v0.122; a click used to hand it
to another program):

- **a picture** - fitted to the window, with its size in pixels; **+** and
  **−**, or `Ctrl` and the wheel, enlarge it up to four times its own size,
  and an enlarged picture is dragged about with the mouse (v0.172); **Fit**
  and **100%** go back;
- **a clip** - played with its sound and its own controls, the whole screen
  among them, at the speed you pick. Under it, the size of its picture, how
  long it runs and how it is encoded: `1920×1080 · 2:05 · H.264 · AAC`
  (v0.202). **Make this frame the cover** beside them stops the clip and
  makes the frame it shows the work's cover - see [The cover](#the-cover);
- **a text** - a lyric, subtitles, notes, a table (`txt`, `md`, `srt`, `vtt`,
  `lrc`, `json`, `csv`, `log`, `yaml`) - to read, with **Copy the text**. The
  first 512 kB of a longer one, and the viewer says so;
- **a PDF** - in the window's own reader;
- **anything else** - what is known of it: its name, kind, size, when it
  changed and where it lies, and for a clip the window cannot play, or a
  sound, how long it runs, its picture, how it is encoded and its sound -
  `48 kHz · stereo · 24-bit`.

kilna reads a clip's and a sound's facts from the file's own header - MP4
and QuickTime, WAV, FLAC and MP3 - and runs no other program for them. For a
clip in another container, the viewer says what the window learnt by opening
it: its picture's size and its length.

A sound is not looked at: it plays in [the player](#the-player),
and the file that is playing is marked among the rest.

The viewer opens with the keyboard on its close button, so `Enter` or
`Escape` leaves it. The arrows at the foot - and `←` `→` on the keyboard - go
to the file before and after, in the order the tab shows them, round at
either end; the count at the top says which of them this is. **Copy the
picture** - or `Ctrl+C` - puts a picture on the clipboard. **Show where it
lies** opens the file manager on it, and **Open in its program** hands it to
the program your system opens it with - offered for a picture, a clip, a
sound and a plain document, never for a program.

## Any picture, anywhere

A picture behaves the same wherever kilna draws one that is yours (v0.247):
a file of the work, the cover on the Overview, a picture of a
[card of the canon](/kilna/guides/the-canon/) or of one of its facts, a
[style's](/kilna/guides/styles/) reference, what a cover
[hands the generator](/kilna/guides/the-cover/#files-to-hand-over), what came
back from one, a [scene's](/kilna/guides/scenes/#frames) stills and clips.

- **Press it** and it opens large, in the viewer above. The arrows walk the
  pictures it stands with: the card's, the style's, the scene's.
- **The right button** copies it, shows it where it lies and opens it in its
  program, beside what its own place offers.
- **`Ctrl+C`** on a picture the keyboard is on copies it too, on any
  keyboard layout. It goes to the clipboard as a PNG, which a generator's
  page, a chat and an editor all paste.
- **Press and drag** and its file goes out of the window with the mouse: onto
  a generator's page, into a folder, into a chat. kilna's own file stays
  where it is. A file on the Files tab can also be moved inside kilna, so it
  goes out at the window's edge - see [Carrying a file](#carrying-a-file).

A picture that stands for something else is pressed to go there: a cover in
the catalogue opens the work, a style's card opens the style.

## What can be done with a file

A right click on a file opens its menu: **Look at it**, **Copy the picture**
for a picture, **Open in its program**, **Show where it lies**, **Rename…**,
**Save a copy…** and **Copy the path** for any file, and as it fits the file:

- **Rename…** - a file of the work's folder is renamed on disk, in the folder
  it lies in, never onto a name that is taken; what kilna records of it - the
  cover it is, the scene it is a still of - follows the new name, and so does
  the choice of the [finished file](#the-finished-file). A copy kept in the
  space is named by a label instead: its name on disk is the space's own, and
  an empty label, or the name it arrived under, makes it go by that again.
  Either way **Undo** takes it back (v0.189: a rename on disk used to be one
  **Undo** could not reach).
- **Make it the cover** - for any picture of the work (v0.189), a candidate,
  a still, a picture lying in the folder that nothing records yet. A picture
  of the folder is recorded where it lies, never copied.
- **Make it the finished file** - for a clip or a sound of the folder.
- **Move into the work's folder** - for a copy kept in the space, when the
  work has a folder to name (a space that has a media folder now): it moves
  to where a file attached today would land, and stays attached; from then
  on it is yours, and emptying the trash never deletes it. **Move them all
  into the work's folder**, beside the group's heading, moves every copy at
  once. **Undo** moves them back.
- **Remove the record, keep the file** - what kilna records of a file - its
  role as the cover or a candidate, its place in the scenes - goes to
  kilna's trash; the file stays where it lies. For a copy kept in the space
  it is **Remove this file**: the copy is the space's, and goes to the trash
  with its record.
- **Move to the recycle bin** - for a file of the folder, after asking. The
  file goes to your system's recycle bin and comes back from there - kilna's
  own undo does not reach a file on disk; what kilna recorded of it goes to
  kilna's trash.

### Carrying a file

Any file of the tab is carried by pressing it and moving with the button
held (v0.202; only a picture, and only onto the cover, before):

- **onto the cover** at the top of the card - a picture the work can wear is
  worn, as **Make it the cover** does;
- **onto a folder** - while the tab is gathered **By folder**, each folder's
  group takes a file let go on it, and says so while one is held over it. The
  file moves into that folder as **Into a folder…** does, and **Undo** moves
  it back. The top of the work's folder takes one too. A file the cloud holds
  takes its copy there along, as below;
- **out of the window** - past kilna's edge the carry becomes your system's
  own drag. Let go over a folder of the file manager, an editor's timeline
  or a chat, and that program takes a copy; kilna's file stays where it
  lies. A program lying over kilna's window is reached by going past kilna's
  edge first.

Chosen files are carried together: press one of them and they all go, their
number on the picture under the pointer. **Esc** stops a carry, and a press
that does not move is a click.

See [ADR 0119](https://github.com/lacodda/kilna/blob/main/docs/adr/0119-a-file-is-carried-in-the-window-and-dragged-out-past-its-edge.md).

### Several files at once

Files are chosen to do something to all of them together (v0.201): by the box
that stands on a file when the pointer is over it, by a click with **Ctrl**
held - one more, or one less - and with **Shift** held - every file from the
last one chosen to this one. **Ctrl+A** chooses every file the tab shows, on
any keyboard layout; **Esc** lets them go. A file a filter hides is not acted
on, chosen or not.

The same choosing works in every layout - large icons, tiles, the list and
the table (v0.263):

- **The keyboard.** The arrows walk the files: up and down in the list and
  the table, by rows and columns in a grid, past a group's heading as if it
  were not there; **Home** and **End** reach the ends. **Space** chooses the
  file the keyboard stands on, or lets it go; **Enter** opens it. **Shift**
  with the arrows chooses the run walked, and walking back shortens it.
- **A band.** A press on an empty spot of the files - between the tiles, past
  the end of a row of the list, under the last file - drawn out is a band:
  every file it touches is chosen, and with **Ctrl** or **Shift** held,
  besides those chosen already. The region scrolls while the pointer stands
  at its edge, and the band grows with it. A press on a tile carries the
  file, as before.

While files are chosen, a bar stands where the arranging was: how many and
what they take, and what can be done to them. A gesture that fits only some
of them says how many it takes. The bar is one row and keeps the room the
arranging took, so the files do not move when the first is chosen; in a
narrow card the gestures that do not fit are under **More**, in their order.

- **To the cloud** and **Free the disk** - as a file's menu does it, for each
  file it fits.
- **Bring back** - the files only the cloud holds come back to their places
  (v0.263). **Stop** - the files on their way to the cloud or back stay where
  they are; a move in the cloud that has begun is a moment's work and is not
  stopped.
- **Cover candidates** - the pictures of the folder nothing records yet are
  recorded as candidates for the cover, where they lie. **Undo** lets the
  records go and leaves the files.
- **Into a folder…** - the files move into a folder inside the work's,
  `old/takes` two steps down, made when it is not there. What kilna records
  of them follows, and so does the choice of the finished file. **Undo**
  moves them all back. A file the cloud holds takes its copy there along
  (v0.257): see [a file moved, followed in the cloud](#a-file-moved-followed-in-the-cloud).
- **Rename…** - the files take a name and a number, in the order the tab
  shows them, padded so they sort as they count: `Harbour 01.png`,
  `Harbour 02.mov`. A single file takes the name alone. Each keeps its ending
  and its folder; the name offered first is the work's title. The dialog
  shows each file as it is called and as it would be, and a name another
  file of the folder has holds the rename back until it is changed. One
  **Undo** gives every name back. Naming by the space's template is the
  other way, from the tab's own button. See
  [ADR 0158](https://github.com/lacodda/kilna/blob/main/docs/adr/0158-files-are-chosen-the-same-way-in-every-layout.md).
- **To the recycle bin** - after asking, as for one file.

## Duplicates

**Find duplicates** on the Files tab looks for files of the work that hold
the same bytes under different names (v0.190). **Settings → Files → Find
duplicates…** looks across the whole media folder, and at every file the
space records anywhere else. A hard link is one file under two names, not a
duplicate, and is never offered.

Each content stands once, with every name it is held under, where each lies,
when it was last written, and what kilna records of it. The name to keep is
chosen for you: the cover, else the one most records name, else the oldest.
Pick another if you like. **Keep the chosen one** sends the others to your
system's recycle bin. Every record that named them names the one kept, so a
cover stays a cover and a scene keeps its still. **Clean up all** does every
group at once, after asking. **Undo** takes the files out of the recycle bin
and points the records back. On macOS, bring the files back from the bin
yourself first: the system gives kilna no way to take them out.

The first reading of a large folder takes a while: it reads only the files
whose size another file shares, and only their first and last megabyte
before reading one whole. What it learns is kept on this machine, so the
next reading is quicker. See [ADR 0110](https://github.com/lacodda/kilna/blob/main/docs/adr/0110-no-file-twice.md).

## The cover

**Set a cover** - **Change the cover** once there is one - opens the work's
own pictures first (v0.189): the candidates, the stills, the pictures lying
in the folder, the cover among them. A click wears one. **From the disk…**
under them picks a picture from anywhere, attached as the cover in one
step. A picture is also **carried onto the cover**: pressed on the Files tab
and let go on the cover at the top of the card. A picture open in the viewer
has **Make it the cover** beside **Show where it lies**.

**A frame of a clip** is a cover too (v0.202): stop the clip in the viewer
on the moment and press **Make this frame the cover**. The frame comes in at
the clip's own size as a new picture of the work - `take-2-frame-1-23.jpg`,
the clip's name and the moment - and the work wears it.

Choosing a second cover changes the cover, and the one it replaced stays as
a candidate rather than disappearing behind your back (v0.189; until then a
cover attached over another left two covers, the newest shown). **Undo**
puts the last one back.

Where the cover is drawn rather than photographed, it is built on the card's
**Cover** tab - see [The cover](/kilna/guides/the-cover/). The pictures a
generator gives back land there as **candidates**, and one is made the cover;
here they are marked as candidates among the rest.

## A file that is not there

A record names a file, and a file can move: renamed in another program, put
in another folder, downloaded a second time as `cover (2).png`. Since v0.189
the tab says so rather than drawing nothing: the file stands where it was,
greyed, as **No file**, with what kilna recorded of it still on it.

A click looks for it: the files of the work's folder called what it was
called - with a copy's ` (2)` given or taken away - the same name first,
then the same folder, each with its own size and date. **This is it** points the record at the one it
is now, and everything recorded of it - the cover, the scene - is back.
**Pick a file…** points it at any file instead, from the work's folder or
the space's own; **Remove the record** lets it go. **Undo** takes a file
found again back to where it was missing.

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
nothing else does. A loop whose camera moves - a movement that says
`camera:moving` - is not told *no zoom* since v0.215: a dolly zoom is made of
one. See
[ADR 0046](https://github.com/lacodda/kilna/blob/main/docs/adr/0046-a-frame-is-a-still-and-a-loop-written-from-its-settings.md).

## Where the file goes

**A work's file goes to the work's folder** when the space has a media folder
on this machine (v0.164): a file dropped on the Files tab or attached goes to
`raw/`, a cover's candidate to `candidates/`, the cover to `images/` - the
folder's own level is for what the work is finished as. A file that already
lies under the media folder is attached where it lies, never copied. Taking a
file off a work, or emptying the trash, never deletes a file in a work's
folder: it is yours.

**Settings → Files** says the rest (v0.191):

- **Copy or move.** A file is copied by default. A space set to move takes
  it from where it was - unless the space records it there, in which case it
  is copied all the same, so nothing loses its file.
- **The subfolder for each role**: covers, candidates, video, audio, and
  everything else. Empty is the work's folder itself.
- **The name.** By default a file is named by the template
  `{title} - {role} {n}`: `Harbour lights - audio 01.wav`. The variables are
  `{title}`, `{kind}`, `{role}`, `{n}` (the first free number, two digits),
  `{date}` and `{original}` (the name it arrived under); in Russian they are
  `{название}`, `{вид}`, `{роль}`, `{номер}`, `{дата}` and `{исходное}`, and
  either works. The settings show what the template makes of an example as
  you type, and say which names in braces are not variables. The role is
  said in the window's language, or in the one the space pins. Turn the
  template off and a file keeps the name it arrived under.
- **Generators' tails.** Ids, hashes and marks like `4x` or `[0m00s-5m05s]`
  come off the name a file arrived under.
- **What the Files tab never lists**: `*.alignment.json`, `*.part`,
  `*.crdownload` and `*.tmp` by default. `desktop.ini`, `Thumbs.db` and names
  starting with a dot are never listed.
- **The view the Files tab opens in**, until you choose one on this machine.

In a folder the work shares with others, a file is named after the work, not
by the template.

**Name by template** on the Files tab names the work's files again: it shows
each as it is called and as the template calls it, and renames exactly that.
Files already named by the template stay. The file the work is finished as
is not renamed. A folder shared by several works is not renamed either - each
file there is named after the work that has it - and the dialog says so. One
**Undo** puts every name back.

**Otherwise a file is copied into the workspace**, not pointed at where it
lay - a style's picture, a card's, a work's in a space with no media folder.
The copy sits in a `media` directory beside the workspace database, in a
folder of the thing it belongs to, under the name it came with:

```text
media/
  cards/<kind>/<Card title>/portrait.png
  notes/<Note title>/sketch.jpg
  styles/<type>/<Style name>/reference.webp
  works/<kind>/<Work title>/take.wav
  works/<kind>/<Work title>/trials/still.png
```

A second file of the same name in one folder becomes `portrait (2).png`, and
a second thing of the same name gets a folder `Mara (2)`. A picture pasted
into a note's text stays at the top of `media`, named by an id: the text
links it there.

**Renaming a card, a note, a style or a work renames its folder** - and
changing its kind moves the folder under the new kind, a card made a plain
note into `notes`. **Undo** takes the folder's name back with the thing's. A
rename made by an assistant, or on another computer, is followed the next
time the space opens. A folder the name cannot be given to - a file in it
open in another program - keeps its old name, and is renamed the next time
the space opens. A folder empties when its last file goes, and is removed.

Files copied in before v0.258 lay at the top of `media`, named by an id;
opening the space moves each into its folder once, under the name it came
with. A space closed in the middle finishes the move the next time it
opens. See [ADR 0153](https://github.com/lacodda/kilna/blob/main/docs/adr/0153-a-thing-keeps-its-files-in-a-folder-of-its-own.md).

`kilna --settle-media [--space <name>] [--apply]` settles what a space copied
before v0.164: each copy of a work's file is pointed at the same bytes when
they already lie under the media folder - and the copy goes - or else moved
into the work's folder. A plan and a report first, a copy of the database
kept before `--apply` writes.

This is the difference between a cover that keeps working and one that
breaks the day you tidy your downloads folder. It also means those copies
travel: **a backup takes the space's own copies with the database**, folders
and all, into a directory named after the backup, and restoring brings both
back. A file in
a work's folder is not in a backup: it is yours, kept where you keep your
media, and backed up as you back up the rest of that folder (until v0.189
the Files tab said every attached file was carried).

The name the file arrived under is kept and shown — it is what you
recognise it by, and often what a generator wrote in it. Inside the
workspace the file keeps that name in its folder, and a second `cover.png`
there becomes `cover (2).png`: two files never collide.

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

### Drawn from a small copy

A cover four thousand pixels across is not drawn at four thousand pixels to
fill a chip of sixty. Wherever a picture is drawn small - a chip, a tile in
the gallery, an avatar, a card's pictures, the Files tab - kilna draws it
from a small copy: the picture scaled down to the size of the box and saved
as WebP. On a space of five hundred works the calendar's month went from
about two gigabytes of the window's memory to under one, and its covers
arrive in a third of a second.

- A picture attached gets its copies at once, in the background. A picture
  attached before is copied the first time a screen shows it, the once: that
  first showing is a moment slower.
- The viewer still opens the picture itself, and so does everything where
  the picture is judged rather than glanced at: a generator's result, the
  cover's stage, the frame of a short.
- A picture changed on the disk is copied again; an animated GIF, an AVIF
  or an SVG is drawn as it is.
- The copies are the machine's, not the space's: they lie in the system's
  cache folder (`%LOCALAPPDATA%\com.lacodda.kilna\thumbs` on Windows), not
  in the space, so nothing backs them up or sends them to a cloud. Deleting
  the folder costs only the time to make them again; a copy no screen has
  asked for in sixty days is deleted by itself.

See [ADR 0154](https://github.com/lacodda/kilna/blob/main/docs/adr/0154-a-picture-drawn-small-is-drawn-from-a-small-copy.md).

## A file on more than one work

A file may belong to more than one work: copying a board points the copy at
the same pictures rather than duplicating them. Removing it from one work
leaves the other looking at it, and the bytes go only when the last work
using them lets go.

## The work's folder on disk

Most of what you make for a work never needs to be inside kilna: the renders,
the takes, the stills a generator gave back, the mix you exported last night.
They live in a folder of your own, written by other programs. Since v0.93 the
**Files** tab shows that folder - found by its name, with nothing to attach
by hand - and since v0.189 its files are the tab's one list, with what kilna
records of each marked on it.

Two things say where it is:

- **The media folder** - where this workspace keeps its media on this
  machine. Choose it in **Settings → Files**. It is a fact about the machine,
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
[looked at](#looking-at-a-file) where it lies. A picture of the folder made
the cover is recorded where it lies, never copied (v0.189; until then it was
copied into the workspace first, and stood twice on the tab). Two things
change the folder, and each only when you ask for it by name: a file is
renamed, and a file is moved to the recycle bin
([above](#what-can-be-done-with-a-file)).

The one thing kilna makes there is the folder itself, and only when it is
needed. A work is made without one - a year of planned works does not leave a
few hundred empty folders on the disk - and **Open the folder** makes it and
opens it in the file manager, there to drop the first file in. A short an
agent proposed with the stretches it is cut from has its folder made when you
accept it, with the folder its finished file is looked for in - `video` of
`video/*.mp4` - since a script renders into it next (v1.23). (Until v0.120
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
rename does not move the folders back by itself. Since v0.218 it asks again
instead - the title came back, so the card offers the folders back under it,
and the same question follows any change of the title while the card is open,
a plugin's included. The shipped profiles name folders by the id, which a
rename never moves.

A folder several works share - a month's folder, say - names each work's
files after it instead (a kind's `files_named`). Since v0.191 the same
question lists those files: **Rename** gives each the new title and keeps
what followed the old one, so `Low Tide (2).wav` becomes `High Tide (2).wav`.
Other works' files stay as they are, and a file whose new name is taken
keeps the old one.

Since v0.192 these moves are all or nothing: if one folder or file cannot
move - a file open in a player, say - the ones before it go back, and
nothing is left half in the old place and half in the new.

See [ADR 0091](https://github.com/lacodda/kilna/blob/main/docs/adr/0091-a-works-folder-moves-only-when-asked-and-the-trash-remembers-it.md).

### Moving the media folder

**Settings → Files → Move…** (v0.192) moves the media folder somewhere else
and takes the works' folders with it. Say where it goes, and - in the same
step - change any kind's template to name its folders differently there:
`Music/{month}/DC - {month}` under a shared folder can become `{month}`
under a folder of the channel's own. The dialog shows each work's folder
from where it is to where it goes and how many files it holds, says whether
the move is a rename on one disk or a copy to another, and lists what lies
under the old folder in no work's folder: it stays where it is, unless you
tick **Take what lies in no work's folder too** (v0.264). Then a shared
library, a folder of another tool or a loose file each go to the same place
under the new folder, the records naming files in them follow, and the old
folder, left empty, goes - one undo makes it again. Each of them is listed
before it moves, and one that would land on something already there is held
like a work's folder.

A folder several works share moves once. A folder whose place is taken, or
that cannot go where its works say, is held with the reason, and nothing
moves until each is settled. The move is all or nothing: if one folder
cannot move - a file open in a player, say - the ones before it go back.
When the system refuses with no more than "access is denied", kilna asks
what holds the folder and names it: a program with a file of it open, or
File Explorer, which keeps watching a folder one of its windows showed even
after the window moved on - close its windows, or restart Explorer from the
Task Manager, and move again (v0.264).
One undo puts every folder back, the records with them, and gives the space
its old place and templates. **Change…** only points the space at another
folder, for files you moved yourself.

See [ADR 0112](https://github.com/lacodda/kilna/blob/main/docs/adr/0112-a-media-folder-moves-whole-or-not-at-all.md)
and [ADR 0159](https://github.com/lacodda/kilna/blob/main/docs/adr/0159-the-whole-media-folder-may-move-and-a-held-folder-is-named.md).

### Keeping files in a cloud

A space can keep its files in a cloud too (v0.193), and free the disk of the
works you no longer touch. It needs a storage plugin, put beside kilna like
any [plugin](/kilna/guides/writing-a-plugin/#keeping-files-in-a-cloud):

- [`kilna-plugin-mega`](https://github.com/lacodda/kilna-plugin-mega) keeps
  them in MEGA;
- [`kilna-plugin-s3`](https://github.com/lacodda/kilna-plugin-s3) keeps them
  in any S3-compatible storage: Backblaze B2, Cloudflare R2, Amazon S3, Yandex
  Object Storage, or a server of your own (v1.25);
- [`kilna-plugin-webdav`](https://github.com/lacodda/kilna-plugin-webdav)
  keeps them on any WebDAV server: Nextcloud, ownCloud, Yandex Disk, a NAS
  (v1.26);
- [`kilna-plugin-rclone`](https://github.com/lacodda/kilna-plugin-rclone)
  hands them to [rclone](https://rclone.org) on this computer: Google Drive,
  Dropbox, OneDrive and the rest of what it knows (v1.27).

**Settings → Files → Cloud** names the plugin, the folder in the cloud and
what a freed file becomes: it goes to the recycle bin by default, so the
space comes back once the bin is emptied, or it is deleted at once. A file
goes to the same place under the cloud folder as it has under the media
folder: `C:\Channels\Dusk\2026-12\take.wav` with the folder `/Channels/Dusk`
lands at `/Channels/Dusk/2026-12/take.wav`, and the cloud reads like the disk
without kilna. The storages kilna knows of that this machine lacks are listed
there too, each with the page it is installed from (v1.26). **Check** asks
the chosen one for the folder before anything is saved: a wrong key or a
service that does not answer says so there. Once the profile is saved:

- **Take what is there** reads the cloud folder and marks every file the disk
  has at the same size as already in the cloud. Nothing is sent: a cloud
  filled by hand or by another program counts as it is. Folders there that
  hold nothing and that the disk does not have are taken away, and counted
  (v1.25), when the plugin can.
- **Send everything** sends every file the cloud does not hold as it stands,
  one at a time, in the background. The queue is listed below it, with the
  file in hand and how far along, and goes on after a restart. A transfer
  that failed says why and is tried again on asking.
- **Send new files by themselves** keeps the cloud whole without a press
  (v0.261). While the window is open, every file the cloud lacks goes up:
  shortly after kilna brings one in, and every three hours for files that
  came by other means, such as a render or a download. Nothing leaves the
  disk this way. A file written in the last two minutes, or one named the
  way downloads name unfinished files (`.part`, `.crdownload`), waits for
  the next look. A transfer that failed waits for **Try again**.

A space can be set to another storage, or another folder, at any time (v1.26).
Its files are then not in the cloud until they are sent there: **Send
everything** sends them, and what waited to go up goes to the new place.
kilna carries nothing from one cloud to another, so before you save it says
how many files only the present one holds - bring them back to the disk
first, or copy the cloud's folder yourself and **Take what is there**. Set
back, the space knows the first cloud's files again. An account or a bucket
changed in a plugin's own settings is not noticed: press **Take what is
there** after it.

The queue can be held still with **Pause**, even across restarts. The file
in hand stops and goes first again on **Go on**; a move under way finishes.
**Call off all** asks first, then drops everything that waits.

When nothing could carry any file - the plugin is not installed or is
turned off, its account is signed out, the cloud is full - the queue stops
instead of failing every file in turn. It says why once, above the list,
and tries again by itself every five minutes, at once when the plugin is
turned on, or on **Try now**.

The cloud beside the bell in the title bar shows how the queue stands, on
every screen. It shows how many files are on their way, what failed, that
the queue is paused or cannot carry files, or that everything is there. Pressed, it opens the
queue, with the same buttons.

In a work's Files tab each file says how it stands with the cloud - in it,
changed since it went, on its way and how far, failed and why. A file's menu
sends it, sends it again once it changed, or **frees its space**: the file
goes up if it is not there yet, kilna asks the cloud for it again on its own
and checks the size, and only then does the file leave the disk - and only
if it is still the file that went. **Free space** in the tab's head does that
for the whole work, all but the cover it wears.

A freed file keeps its place in the tab, by a picture kilna takes of it
before it leaves - a still is drawn small, a video by a frame a second in -
in grey, with a cloud on it. A file the cloud holds that nothing on the disk
has is drawn the same way, by the picture its cloud keeps of it (v0.221),
when its plugin offers one - MEGA keeps one of every picture and video sent
by its own apps. kilna asks for those pictures in the background, the tiles
on the screen first, and brings no file down to draw them; a sound or a text
stays drawn by its kind.

A click on a file only in the cloud opens it in the viewer, as any file: the
large picture its cloud keeps, with **Download** beside it, which brings the
file back to where it was. The arrows page on through the folder, the files
on the disk and in the cloud alike. The download button on the tile, and the
file's menu, bring it back without opening it.

What the cloud holds outside every work's folder - pictures many works
share, fonts, the covers and shorts a tool keeps - has a screen of its own
(v0.262): **Cloud outside works** in the rail's Library, shown once the
space is placed in a cloud - and under the title bar's cloud, and beside
**Send everything** in Settings. The files stand as the tree of their
folders, and each folder counts what lies under it and how much of it is
only in the cloud. Opened, it lists its files with the same marks as a
work's tiles. **Download** brings back one file, or, after saying how much
room it takes, everything under a folder that only the cloud holds.

See [ADR 0113](https://github.com/lacodda/kilna/blob/main/docs/adr/0113-a-cloud-is-a-plugin-and-a-file-leaves-the-disk-only-once-it-is-there.md)
[ADR 0122](https://github.com/lacodda/kilna/blob/main/docs/adr/0122-a-file-only-the-cloud-holds-is-drawn-by-the-picture-its-cloud-keeps.md)
[ADR 0156](https://github.com/lacodda/kilna/blob/main/docs/adr/0156-new-files-go-up-by-themselves-and-the-queue-is-on-the-title-bar.md)
and [ADR 0157](https://github.com/lacodda/kilna/blob/main/docs/adr/0157-what-the-cloud-holds-outside-the-works-has-a-screen-of-its-own.md).

### A file moved, followed in the cloud

A file the cloud holds moves on the disk as any file does (v0.257): renamed,
named by the template, carried **Into a folder…** or onto a folder, or with
its work's folder when the work is renamed or the media folder moves to
another layout. Its copy in the cloud follows it to the same steps - moved
there by the plugin, its bytes never coming down - so the cloud keeps
reading like the disk.

The file stands as **in the cloud** at its new place at once. The move in
the cloud waits in the queue with the transfers and goes before them: each
is a moment's work. Until it is done the tile says the copy is on its way;
once done, nothing more. **Undo** takes the file back, and its copy with
it; when the move had not gone yet, it asks for none.

- A file on its way right now - to the cloud, from it, or to new steps in
  it - stays where it is until it has arrived, and so does a file whose new
  place the cloud holds another file at.
- A move needs a storage plugin that offers it. One that does not leaves the
  move failed, saying so, until a newer one is there and **Try again** is
  pressed.
- **Leave its copy where it is**, in the file's menu while the move waits or
  after it failed, calls the move off: the copy stays at the old steps, and
  shows there as only in the cloud; the file at its new place is one the
  cloud does not hold.
- The cloud is asked about both places before anything moves. A copy at the
  new place already, of the same size, is taken as the file's, and the one
  left at the old place goes into the service's bin; another file at the new
  place stops the move rather than being moved over.

<!-- historical versions -->

kilna-plugin-mega offers the move from v0.4.0.

<!-- /historical versions -->

See [ADR 0152](https://github.com/lacodda/kilna/blob/main/docs/adr/0152-a-file-moved-on-the-disk-moves-its-copy-in-the-cloud.md).

### Rules for what leaves the disk

**Settings → Files → Cloud** also keeps the space's rules (v0.201). A rule
names works by their status - none ticked is any - and by how long ago they
went out, and the folders inside them whose files go: `raw` frees the raw
takes, `v*` every folder whose name starts with a `v`, and no folder at all
frees every file. A work goes out when it, or anything made from it, is
released; a work never out counts from when it last changed. A new rule
frees the space's raw folder thirty days after going out.

Two things no rule frees: the files of a work with a release still to go, and
the cover a work wears.

**Settings → Files → Storage** says what the space's files take - on this
disk, in the cloud as well, only in the cloud - and how much the disk has
free; the works that take the most, each a way to its Files tab; and what the
rules would free now, and how much of it goes up first. **Show which files**
lists them, and **Free … now** sends them and frees their places, one at a
time in the background, each kept by its picture. The figures are read when
the section first opens and on **Read again**: reading them opens every
work's folder.

With **Free what the rules name by themselves** ticked, kilna does that on
its own while the window is open: a minute after it opens, and every six
hours after. The window is needed for the pictures a freed file is kept by.

A file freed comes back by itself before it is needed: three days before a
release is booked, kilna brings back the work's cover and its finished file
if only the cloud holds them, and the newer copy is the one it keeps.

See [ADR 0118](https://github.com/lacodda/kilna/blob/main/docs/adr/0118-rules-free-the-disk-and-a-booked-release-brings-its-files-back.md).

### Pictures kept as WebP

**Settings → Files → Pictures → Keep pictures as WebP** writes the
pictures of a work again as WebP once the work has been out two weeks
(v0.260): a photograph or a render at a quality the eye does not tell
apart, about a fifth of its size; transparency and graphics without loss.
Its colour profile and camera notes go with it, and the WebP keeps the
original's date.

Before it starts, a dialog says how many pictures it would write now, about
how much it would free, and how many wait for their works. A work still
being made keeps its pictures exactly as they are, since a video editor or
a script may read them by name; so does a work with a release still to go.

Never written again: what a work wears, its cover candidates, its finished
file or anything its kind's rule could take for one, the channel's mark,
pictures inside notes, and a picture with a second name on the disk. A PNG
that carries a generator's words, an animation, a 16-bit picture, or one a
WebP would not make smaller is left as it is, and looked at again only if it
changes.

The originals go to **Trash**, not away. Restore one there and it takes its
place again, everything points at it, and it is kept as it is from then on.
**Empty trash** frees the disk. In the cloud, the WebP replaces the
original's copy once it is up. A platform is always handed a JPG or a PNG.

kilna looks two minutes after it opens, every six hours after, and at once
when the switch is turned on. Turning it off stops after the pictures in
hand; what was written stays WebP.

See [ADR 0155](https://github.com/lacodda/kilna/blob/main/docs/adr/0155-a-picture-of-a-work-out-a-while-is-kept-as-webp.md).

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
headings - the literary register as the voice, artists, what covers must not
show as bans, the rest as identity slots named after their headings - the
playlists it lists become the space's [playlists](/kilna/guides/playlists/)
under their headings, with each track put in the ones its pack names (v0.251),
and a section that states a rule is listed in the report to be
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

## Takes a generator offered

A generator plugin can answer a run with several takes - two songs for one
prompt, say - and you keep the one you want. Since v0.231 the takes wait on
the work until you keep one or let it go. They are still there after you close
the dialog, after a restart, and after a collection's batch. The plugin bar
says _2 takes waiting_ and opens them again.

Each take shows how long it plays against the work's own length, with a green
mark inside ±45 s and a warning outside it. It has a player when its sound is
here, and a way to the generator's site when it is heard there. **Keep** moves
it into the work's folder under the work's name and makes it the finished file;
a picture among its files joins the covers to choose from (v0.240). Where the
work can have no folder, the take is kept all the same and kilna says where its
file was left. A take that is only at
the service says what bringing it here spends - **Fetch and keep · 1
downloads** - and fetches it first. The fetch can be stopped while it runs.
**Let go** drops a take, and Ctrl+Z brings it back. It takes back keeping one
too (v1.9): the take waits again with the files it brought, so keeping it
once more spends nothing. Offering is not undone: what the service spent cannot
be taken back, and Ctrl+Z steps over it.

The takes go to the [trash](/kilna/guides/the-trash/) with their work and come
back with it. On an [experiment's](/kilna/guides/the-lab/) board a generator
offers its takes on a trial instead.

For Suno there is
[`kilna-plugin-suno`](https://github.com/lacodda/kilna-plugin-suno) (v0.240):
sign in to your account under **Settings → Plugins**, and **Make takes in
Suno** on a song's Overview sends its style and lyrics, offers the two songs
Suno makes, and downloads the one you keep.

See [ADR 0130](https://github.com/lacodda/kilna/blob/main/docs/adr/0130-a-take-waits-where-it-was-offered.md).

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

A picture that is in the work's folder already needs no moving: since v0.250
an assistant proposes it as the cover by name (`propose_work` with `cover`),
and the card shows it beside the cover it would replace.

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
along, and the time. What you start goes on when you leave the card (v1.33):
a bar at the foot of the window names the work and the file on every screen,
and a press on the name takes you back to the card. The bar has the volume,
which kilna remembers, and a cross that stops the sound and puts the bar away.

`Space` plays and pauses from any screen, except where it types a space or
presses the button that has the focus. The media keys of a keyboard, a
headset's button and your system's own media panel work too.

One thing sounds at a time: another sound, or a clip with its sound on, takes
the place of what was playing. Opening another space stops the player.

The newest sound comes first: the take finished last is usually the one you
opened the card to hear. When there are several, the name opens a list of all
of them, each with the folder it lies in. A sound's tile on the **Files** tab
plays in the same player.

A sound [only the cloud holds](#keeping-files-in-a-cloud) stands last in the list.
Press it and kilna brings the file back to its place first; the bar says so,
and the sound starts once the file is here.

kilna plays MP3, WAV, FLAC, M4A/AAC, Ogg and Opus.

### The queue

Works can be heard one after another (v1.34). **Play next** and **Add to the
player's queue** stand in the menu of a work's row in the catalogue, of a chip
in the calendar, of the card itself and of a sound on its **Files** tab; the
bar of the catalogue puts all the ticked works in at once. A work with nothing
to play is not put there, and kilna says so.

The queue is a tool of [the dock](/kilna/concepts/the-interface/#the-dock); the
player bar has a button for it, and the ways to the next work and the one
before. There you can:

- press a work to hear it, drag it by its handle (or `Alt` with an arrow) to
  another place, or take it out;
- repeat the whole queue, or one work;
- shuffle what is still ahead. The rows themselves move, so the list always
  says what plays next.

The queue holds works, not files: when a work's turn comes, kilna plays the file
the work is finished as, or else its newest sound, or else its newest clip. A
file you queued from the **Files** tab is remembered by its name and plays while
it is there. Each space has a queue of
its own, and it is there after a restart.

A sound you start by itself does not go on into the queue; the queue waits
where you left it.

### A clip in a window

A clip in the queue plays in a small window over whatever screen is open
(v1.35), and so does one you start with **Watch in a window** from its menu on
the **Files** tab. Drag the window by its head and size it by its corner; with
the keyboard, use the arrows on the _Move_ button and on the corner. kilna
remembers where you left it. A press on the picture pauses, a double press fills
the screen.

The minus folds the window into the player bar: the clip goes on, heard and not
seen, until you press _Show the clip_ there. The cross stops it.

### Mixtapes

**Keep the queue as a mixtape** saves it under a name. A mixtape plays in place
of the queue or goes after it, and can be renamed, deleted, or replaced with
the queue of the moment. It is not a [playlist](/kilna/guides/playlists/): a
playlist is on your channel, and a mixtape is for you alone. A work in the trash
keeps its place in a mixtape and is passed by until you restore it.
