# 0217 - A plugin reads, and kilna brings in

Date: 2026-12-26
Status: Accepted. Extends ADR 0075 (what a plugin declares).

## Context

Works and numbers come from places kilna knows nothing of: a generator's library,
a platform's table, a folder another program wrote. kilna reads one of them itself -
YouTube Studio's export - and every other would be one more format in the core, with
its columns and its changes.

A plugin can read them. The question is what it may do with what it read. A plugin
that wrote into the space would need the space: its works, to know which row is whose;
its rules, to make a work that stands; its history, so that an undo takes back a table
of two hundred rows. That is most of kilna, handed to a stranger's program.

## Decision

Two targets, `import` and `export`, offered in Settings, under Data. A command may
name the `place` it is about: a file, with the endings the dialog offers, or a folder.
The person chooses it before the run. A command that names none reads its service.

**An importing plugin says what it found and nothing else.** Each row of `found` has
the words of its own world: a title, a link, a day, numbers by the keys a release
keeps, a text, fields. It is not shown the space, and does not say whose the row is.

**kilna says whose each row is**, before anything is written:

- by the link of a work's release - by the video's id, when it has one;
- else by the whole title of one work, or the title it went out under;
- a row with numbers whose title only looks like some is asked about, with the
  works it looks like offered. It is never guessed: numbers on the wrong release are
  a mistake nobody notices;
- anything else is a new work, of the kind its row names. Where it names none, the
  person says it, starting from the kind whose places take the most of the rows.

**Nothing merges.** A row of a work that is here gives its release the numbers and
leaves the rest of the work alone, as bringing works in does everywhere else.

**kilna writes the ticked rows as one gesture**, with a line in the history naming the
plugin. One undo takes all of them back.

A work that goes out nowhere is given the release a row tells of, when its link names
a place of its kind or its kind has only one. Where a link names two alike - a video and
a premiere are one watch page - it is the first of the profile's. A pasted link says
nothing there (v0.183), for it would change the place a person chose; here there is no
place yet, and to pass the row over would lose every video of a channel. The day it went
out is the row's or none: a day made up would stand in the calendar as a fact.

An exporting plugin is handed the works with their newest texts and their releases,
and writes them where the person said.

**A command of a target this kilna does not have is left out alone.** Until now an
unknown target made the whole manifest unreadable, so a plugin that learnt a new
place stopped working on every older kilna.

## Consequences

- The reading of YouTube Studio's export stays in the core: it is what an agent's
  `record_analytics` and the numbers' reminder stand on.
- A plugin with an `import` command cannot be read by a kilna before v1.40. From here
  on a new target costs an older kilna that command and nothing more.
- The rows travel to the window and back. They are held against the space again when
  they are brought in: a work made in between is found there, not made twice.
