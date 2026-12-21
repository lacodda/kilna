# 0153 — a thing keeps its files in a folder of its own

Date: 2026-12-20
Status: Accepted

## Context

A file attached to something that is not a work's - a card's portrait, a
style's reference, a trial's picture, a file of a work in a space with no
media folder - is copied into the space's own `media/` and named by the
asset's id (ADR 0002). Nothing outside can rename it into a collision, and
nothing inside has to ask what to do when two people attach `cover.png`.

That was the right name for a store and the wrong one for a person. A space
with a few hundred cards holds a few hundred pictures in one folder, each a
UUID: a person who opens the folder to find a character's portraits - to
drop one on a generator's page, to keep a copy, to see what a card has -
finds nothing to recognise. A work's files have had a folder of their own,
named after the work, since v0.164; nothing else has.

## Decision

**Every thing that keeps files in `media/` keeps them in a folder of its
own, named after it, and each file there keeps the name it arrived under.**

```text
media/
  cards/<kind>/<Card title>/portrait.png
  notes/<Note title>/sketch.jpg
  styles/<type>/<Style name>/reference.webp
  works/<kind>/<Work title>/take.wav
  works/<kind>/<Work title>/trials/still.png
  <asset id>.png            a picture written into a note's text
```

- **The folder is found, not kept.** A thing's folder is where its files
  are: the folder of a file of its own already under one of the areas. A
  thing with none gets a new one, named after it, made free with ` (2)` and
  on when another thing holds that name. No table says where a thing's
  folder is, so nothing can say it wrongly; the rows of its files are the
  record, as they always were. A file several rows name - a cloned work's
  rows name the bytes of the work it was cloned from - is the file of the
  thing that named it first: a clone is not given its original's folder, and
  never renames it.
- **A file keeps the name it arrived under**, made free in its folder the
  same way: what a person dropped on a card is what they find in its
  folder. A label given later stays a label, as it was.
- **A picture written into a text stays at the top, named by its id.** A
  note's body links it as `media/<name>`, an export carries it beside the
  pages under that name, and a body that named a folder would have to be
  rewritten each time its note is renamed. It belongs to the text, not to a
  gallery.
- **A rename takes the folder along.** When a card, a note, a style or a
  work is called something else, or made of another kind, its folder is
  renamed to match - into another area when a card becomes a plain note -
  and the rows of its files, the trash's too, are pointed at where they are
  now. A rename in the window and an undo are followed at once, and the
  window is told to read its lists of files again; a rename an assistant
  made, or another machine, is followed the next time the space is opened.
  A folder named ` (2)` after its title stays as it is while the plain name
  is taken. A folder the name cannot be given to - the disk refuses - stays
  where it is: a folder with an old name is a smaller wrong than a file lost
  in the middle of a rename.
- **The files kilna kept before move once, when the space is opened.**
  Every file of a thing that lies at the top of `media/` is moved into its
  folder and every row naming it pointed at it. The moves go in batches of
  256, the tables read once a batch rather than once a file - a space of
  thousands of files would otherwise open for minutes. Each move is written
  in a journal beside `media/` (`media-settling.jsonl`) before it is made: a
  space closed in the middle of a batch has the rows of the moves already
  made pointed at them the next time it opens, and the rest moved then.
- **What is kilna's stays kilna's.** A file under `media/` is kilna's own
  copy, at any depth: it goes when the last row naming it goes, and an
  emptied folder goes with it. A file in a work's folder under the media
  folder is still the person's.
- **Everything that read `media/` one level deep reads it whole**: what the
  space takes, the files nothing names and setting them aside, a backup's
  copy of the files, and a space moved to another machine pointing its rows
  at its own `media/`. The cache of pictures the cloud keeps (`cloud/`) is
  not the space's files and stays out of all of them.

## Consequences

- A person who opens a space's `media/` finds a folder per card, note,
  style and work, and the files in each under the names they were given.
- The cloud is not asked anything: `media/` is the space's own, and it does
  not go to the cloud. What goes - the media folder - already moved its
  copies along since ADR 0152.
- A cover's references - the hero's portraits, the style's pictures, the
  mark - are the files of their cards and styles, in their folders. They are
  not copied into the work's folder: a copy would drift from the card it was
  taken from the first time the card's portrait changed.
- A file attached before and kept in the trash stays where it lay; a thing
  put back from the trash finds its files there, and they move into its
  folder the next time the space is opened.
- An id no longer keeps two files apart; a free name does. Two rows naming
  one file - a cloned video's - still name one file.
