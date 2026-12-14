# 0110 - No file twice

Date: 2026-12-14
Status: Accepted

## Context

Since v0.189 a work's files are one list (ADR 0109), and the list showed
what it had hidden before: the same bytes kept under two names. Three paths
led there.

- **Bringing a file in again.** A picture saved from a generator's page,
  dropped on the tab a second time, was copied in as `still (2).png`. A
  plugin that made the same picture twice kept it twice. Nothing compared
  what arrived with what was there.
- **Copies made before the folder.** A work attached files to the space's
  own `media/` before the space had a media folder. Later the same take was
  saved into the work's folder by hand, and both stayed.
- **Copies across works.** The same character sheet or backdrop was copied
  into each work that used it.

A duplicate costs disk, and it costs a decision every time the person looks
at the list: which of the two is the real one, and is it safe to delete the
other. A record naming one of them makes the second question a real risk.
Deleting the file a cover points at breaks the cover.

## Decision

**kilna keeps a record of the files on this machine's disk, compares files
by their bytes, refuses to bring in a file a work already has, and finds and
cleans up the duplicates already there.**

- **A registry of files.** The `file_index` table keeps, for each file it has
  read, its place, its size, the moment it was last written, which file of the
  disk it is (volume and index, the same for every hard link) and, once
  asked for, the SHA-256 of its bytes. A file under the media folder is kept
  by its steps below the folder, so the registry holds when the folder moves
  to another disk. Like the media folder, this is a record of a machine, not
  of the space: no clocks, never logged, merged or exported.
- **A digest is read only when it can matter.** Two files can be one content
  only if their sizes agree. A file whose size no other file shares is never
  read. Where sizes agree, the first and last MiB are compared first. Only
  files whose edges agree are read whole. A digest is kept while the file
  stands at the size and moment it was read at, and is read again once the
  file is written again.
- **A file the work already has is not brought in again.** `asset::bring`
  serves "Attach a file", a drop on the tab or on a catalogue row, a paste,
  and a plugin's picture. Before copying, it compares the arrival with the
  work's files of the same size.
  - Brought as the cover, the file the work has is worn.
  - Brought for another role - a candidate, a still, a clip - a file of the
    work's folder that does not play that role yet is given it where it lies.
  - Anything else is refused as `asset.alreadyThere`, naming the file and
    where it lies. The window says so, with **Show** for one file, and
    "Added N, skipped M" for a batch.
  - A still or a clip brought for a scene is hung where the folder holds it.
    One the scene already shows is refused the same way.
  - A file chosen from under the media folder is recorded where it lies, as
    it always was. It copies nothing, and it is the file the person chose,
    not a twin of it the work also holds.
- **Duplicates are found, and cleaned up.** `duplicates::find` reads one work
  or the whole space: the media folder and every file the space records
  elsewhere. It groups files by size, takes hard links as one file, compares
  the edges and then the digests, and gives each content once, with every
  name it is held under. The disk is read with the space's connection let
  go, and the window is told how far the reading has got.
  - The name kept by default is the cover, else the one most records name,
    else the oldest, else the one nearest the top.
  - `file.merge` sends the other names to the system's recycle bin and
    points every record and trash entry that named them at the one kept. It
    is one gesture for every group cleaned at once. Each file is read again
    first: a file written since the reading stops the whole merge.
  - Its undo takes the files out of the recycle bin and points the rows
    back. On macOS the system gives no way to take a file out of its bin, so
    the undo refuses there and says which file to bring back.

## Consequences

- A work's list stops growing copies of what it holds. A person who drops a
  file twice learns where the first one lies.
- The recycle bin, not kilna's trash, holds a merged file. The undo reaches
  into the bin on Windows and Linux. A bin emptied since then makes the undo
  refuse, naming the file.
- A reading of a large media folder reads only the files that share a size
  with another, and only their edges at first. The registry makes the next
  reading cheaper.
- A hard link is never offered as a duplicate. It frees nothing, and
  removing a name of it would only break the link.
- A plugin's picture that the work already has is dropped silently, as an
  unchanged result. A plugin run therefore no longer adds a file per run.
