# 0095 — Files from disk travel as a work, and a plugin hears the window's language

Date: 2026-12-06
Status: Accepted

## Context

Until v0.176 a plugin command ran on a row: a work, its cuts, its cover, its
score (ADR 0004 for the protocol). The simple-video renderer (v0.148) read
its picture, its track and its timeline from the work it was handed, and put
the video in the work's folder. Two things in wish 8184 did not fit that.

- **A video from files that belong to no work.** A picture and a track lying
  on the disk - a loop for a stream, a one-off for a friend - had to be made
  into a work first, with a folder and a finished file, only to be rendered.
  The video sometimes belongs in a work and sometimes in any file at all.
- **A plugin spoke English to a Russian window.** A manifest has words by
  language (`labels`, `descriptions`), so the buttons were translated, but
  what a plugin said while running - its progress, its message, its error -
  was written by the plugin, which did not know the window's language.

## Decision

**A run on files hands the plugin a subject shaped as a work.** A new
command, `run_plugin_on_files`, takes a `FileSubject`: the picture, the
track, the fields the screen set (`meta`, with the timeline under
`simple_video`) and where the result goes, a `Destination` - a work by id, or
a file by path. `actions::plugin::files_subject` builds the subject a `work`
command expects: `cover` the picture, `file.path` the track, `meta` the
fields, `title` the track's stem, no files and no donors.

- Into a work, the subject carries the work's id, title, kind and folder, so
  the video lands where a render on the work itself would. What the plugin
  says it made is kept as a run on the work keeps it: its first file inside
  the folder becomes the finished file when the kind's rule would not find it.
- Into a file, the subject carries the file as `save_as`, and its folder and
  stem as `folder` and `title`. A plugin that knows `save_as` writes exactly
  there; one that predates it still writes to `folder/title.mp4`, which is the
  same file once `.mp4` is the ending.
- Nothing the run returns under `meta` is kept: there is no row. The reply now
  hands `meta` back for every run (`PluginReply.meta`), so the window reads a
  measure from the answer rather than from the row it was merged into.

The command reuses the run's whole path - the plugin found and usable, its
settings and secrets, its allowance of time, its progress events and its
stop - through the same `ready` and `followed` steps `run_plugin` runs.

**Every invocation names the window's language.** `Invocation.language` is
the base of the window's tag (`en` from `en-US`), sent by `run_plugin`,
`run_plugin_on_files` and `run_plugin_batch`, and left out when the window
names none. A plugin answers in it when it can and in its own default when
it cannot. The field is optional on both sides, so an older plugin ignores it
and an older kilna simply does not send it: protocol 1 stands.

## Consequences

- The Tools screen (`/tools/simple-video`) renders any picture and track. It
  shares the Build tab's editor (`VideoEditor`), so the two cannot drift.
- A plugin author learns one more subject shape, documented in the plugin
  guide; it is a work's shape with two fields more (`save_as`) and several
  fewer, so a plugin that reads a work reads it unchanged.
- The language reaches only what a plugin says at run time. A manifest is
  still read once, in English and in the words by language it carries; asking
  for a manifest in a language would mean reading it again on every switch,
  and is left to a later stage.
- A plugin's command still names one target. A run on files borrows `work`,
  because what it makes is a work's kind of result; a command that cannot run
  without a real row - one that reads `bodies` - fails on files with its own
  error rather than kilna guessing which commands are safe.
