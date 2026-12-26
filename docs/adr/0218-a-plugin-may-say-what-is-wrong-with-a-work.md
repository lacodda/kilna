# 0218 - A plugin may say what is wrong with a work, and only the profile holds a release back

Date: 2026-12-26
Status: Accepted. Extends ADR 0063 (a requirement lives on what it requires) and
ADR 0075 (what a plugin declares).

## Context

The checklist of a release knows what is there: a cover is chosen, a description
written, a score kept. It does not know what is in it. That the sound is four decibels
too quiet, that the video ends on four seconds of silence, that the title cannot be read
at the size of a stamp - each needs a program that opens the file, and which of them
matter differs from craft to craft. That is a plugin's work.

Two questions follow. A check costs: measuring the sound of a video takes a minute, and
the card it stands on is opened ten times a day. And a check judges: if what a stranger's
program says could stop a release, a mistake of its would stop the person.

## Decision

A target, `check`. A checking command is handed a work as any command on a work is, with
the `release` it goes out as, and answers with `checks`: lines, each with a title, a
verdict - `ok`, `warn`, `bad` - and, if it likes, a detail and a link. The lines stand on
the checklist of the release, among kilna's own, each with the name of who says it.

**A command says what it looks at**: `reads`, any of `file`, `cover`, `text` and
`release`; the finished file when it says nothing. The answer is kept with a stamp of
that: the file by its path, its size and when it was written, the plugin's version, what
is set for it, the language of the window. While the stamp holds, the answer is read and nothing is run. When it does
not, the card runs the command again by itself, and shows the old line dimmed until the
new one comes. Where there is nothing to look at yet, nothing is run.

**A failure is kept too**, when it is about the work: a plugin that falls over this file
will fall over it at the next glance. One that was stopped, or whose service did not
answer, is not kept.

**The answer is no gesture.** It can be worked out again from the same file, so it is in
no operation, no undo and no trash, as what is known of a folder's files is not.

**What a plugin says holds nothing back.** A red line is read by a person. Only the
profile holds a release back: a door's `checked_by` names the plugins whose word it asks
for, beside the versions, the cover and the fields, and one that has looked at the work
and found nothing bad is one item met. A warning is no refusal.

## Alternatives

- **Checks as fields of the work** (`meta.loudness`). They were possible before this, and
  a field does not go stale: the number stays when the file is another.
- **Run when a render ends.** kilna does not see most renders end: files are written by
  other programs. What it does see is the card being opened.
- **A verdict that blocks by itself.** The first false alarm would teach the person to
  turn the plugin off.

## Consequences

- The calendar judges every release at once and cannot look at every file, so it goes by
  the last answer kept. One that is out of date is asked for again when the card is
  opened.
- A place that asks for a plugin which is not installed is never ready, and says so by
  the plugin's name, as it does for a role the profile has lost.
