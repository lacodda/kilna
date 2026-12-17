# 0123 - A space's copies go to its cloud and leave the disk once it holds them

Date: 2026-12-17
Status: Accepted

## Context

kilna takes a copy of a space's database the first time the space opens on
a day, before an upgrade and before a restore (ADR 0083), into the space's
`backups` folder, and keeps the last seven, three and three. A large space's
database is about 350 MB: thirteen copies are 4.5 GB on the disk that holds
the work, and a copy on the same disk as the space is no copy when the disk
dies. Copies taken by tools outside kilna - `claude-before-…` folders with
the database and its log, `shorts-…` files - were not listed and never let
go: on 16.12.2026 most of a 17.5 GB `backups` folder.

A space may have a cloud (ADR 0113): a storage plugin and a folder its files
go to. The owner asked (16.12.2026) that the disk keep one to three copies
and the rest live only in the cloud.

## Decision

1. **Every database in `backups` is a copy.** A file by a name kilna gives
   is read by its name; any other `.db`, and any folder holding a
   `kilna.db`, is a copy *taken outside kilna*, dated by its file. A copy
   lets go of the `-wal` and `-shm` SQLite keeps beside it, and a folder
   goes whole. Without a cloud, the newest three outside copies are kept,
   as the other kinds are, when the space opens - not when a copy is taken.

2. **A copy goes to the space's cloud, squeezed.** A runner of its own,
   beside the transfers of files, sends each copy the cloud is not known to
   hold, the newest first, through the storage plugin's `stat`, `put` and
   `stat` again with the size compared, into `<cloud folder>/.kilna/backups/`
   as `<name>.zst`. zstd at level 3 was measured on a real space: 343 MB to
   43 MB in under a second, where gzip gave 66 MB in four seconds and the
   next zstd levels a fifth less for four times the wait. A copy with a log
   beside it is read through SQLite first, which alone reads it whole.
   `.kilna` is the space's own corner: taking stock of the cloud passes over
   it, so a copy is never taken for a work's file.

3. **What went up is written beside the copies**, in `backups/cloud.json`,
   not in the database: putting a copy back puts back the database's past,
   and what the cloud holds is not part of it. Settings - Data reads the
   cloud's folder again now and then, so a copy sent from another machine,
   or lost from the file, is known again.

4. **The disk keeps the newest few - one to three, two by default - of all
   kinds together.** A copy beyond them leaves the disk only once the cloud,
   asked again just before, shows it at the size it went up. A copy not yet
   sent, sent at another size, or a cloud that does not answer keeps it.

5. **The cloud keeps a copy for as long as the space says** - 30 days by
   default, 7, 90, 365 or always - and the newest three whatever their age.
   It is let go of once a day at most, and only copies whose moment is
   known.

6. **One list, and a copy only the cloud holds comes back.** Settings - Data
   lists the copies on the disk and in the cloud as one, each saying where
   it is and how it goes. Putting back one only the cloud holds brings it
   down first, unsqueezes it into `backups`, checks it as any backup is
   checked, and goes the usual way.

## Consequences

- A space with a cloud holds two copies of its database on the disk instead
  of thirteen, and every copy is off the machine within minutes of being
  taken.
- A space without a cloud keeps what it kept, plus three copies taken
  outside kilna; those beyond go when it opens.
- Restoring an old copy needs the cloud reachable; the newest few are always
  on the disk for the day the cloud is not.
- A copy squeezed is not a file SQLite opens: bringing one back by hand
  means `zstd -d` first. The docs say so.
