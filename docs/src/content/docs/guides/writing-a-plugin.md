---
title: Writing a plugin
description: The plugin protocol — --manifest, run with JSON on stdin, what a work is handed, files from disk handed as a work, the outcome shape, settings kilna draws, a judge's score, words by language, the window's language, progress on stderr, and how returned metadata and files are kept.
---

Integrations in kilna are ordinary executables, not a plugin API kilna's
process loads into itself. A plugin is any program named `kilna-plugin-*`
found on your `PATH` or in the workspace's `plugins` directory — written in
whatever language you like, run for the duration of a single call, and never
started as a background service.

To start your own, press **Use this template** on
[kilna-plugin-template](https://github.com/lacodda/kilna-plugin-template): a
plugin in Rust that works as it stands, with a command, a check and an import
to replace, tests that run it as kilna does, and a workflow that builds its
releases.
[kilna-plugin-wordcount](https://github.com/lacodda/kilna-plugin-wordcount)
is the smallest whole one: read it alongside this page if you want a working
example rather than just the shape of the protocol.
[kilna-plugin-cut](https://github.com/lacodda/kilna-plugin-cut) is the one
for everything a long command does: a `cuts` target, its own time allowance,
progress on stderr and the files it made in the reply - see
[Cutting a short](/kilna/guides/cutting-a-short/).

## Naming and discovery

kilna looks for executables prefixed `kilna-plugin-` in the workspace's
`plugins` directory first, then along the system `PATH`. The first copy found
under a given name wins, the same way any other command resolution works. A
plugin that fails to describe itself is still listed — with the reason it
failed — rather than silently absent, because "not appearing" is otherwise
indistinguishable from "not installed."

**Settings → Plugins** is where they stand: each with its version and what it
offers, why it cannot run if it cannot, a switch that turns it off without
uninstalling it, and [its settings](#settings). **Look again** reads the list
after a plugin was dropped in the folder. In the rest of the window, a plugin
that cannot run says only that it cannot, and links here. A plugin has five
seconds to say what it is, so that one that never answers cannot hold the rest.

## Describing yourself: `--manifest`

Run with a single `--manifest` argument, a plugin must print one JSON object
to stdout and exit successfully:

```jsonc
{
  "protocol_version": 1,
  "name": "wordcount",
  "version": "0.1.0",
  "description": "Counts words in a work's bodies.",
  "commands": [
    {
      "key": "count",
      "label": "Count words",
      "description": "Adds a word count to the work's metadata.",
      "target": "work",
    },
    {
      "key": "cut",
      "label": "Cut the short",
      "target": "cuts",
      "timeout": 900,
    },
  ],
}
```

`protocol_version` must match the version kilna speaks — currently `1`. A
mismatch doesn't crash anything; the plugin is listed but marked unusable,
with the mismatch shown rather than hidden. Each entry in `commands` becomes a
button wherever its `target` is drawn: `"work"` in the head of a work's
Overview, `"release"` under a release's row in the
[Releases tab](/kilna/guides/planning-a-release/), `"cuts"` on a work's
[Cuts tab](/kilna/guides/shorts/#the-cut-list) - where a cutter belongs - and
`"score"` on a work's [Score tab](/kilna/guides/scoring-a-work/), where a judge
does, and since v0.158 `"cover"` on a work's [Cover tab](/kilna/guides/the-cover/),
where a picture generator does - see
[Generating pictures](#generating-pictures). Since v0.231 `"trial"` is offered
on a trial of an [experiment's board](/kilna/guides/the-lab/), where a
generator makes what the trial is heard by - see
[Takes to choose from](#takes-to-choose-from). Since v1.40 `"import"` and
`"export"` are offered in **Settings → Data** - see [Bringing in](#bringing-in) and
[Taking out](#taking-out) - and `"check"` speaks on the checklist of a release - see
[Checking a work](#checking-a-work).

A command whose target kilna does not know is left out, and the rest of the plugin
works. A kilna before v1.40 cannot read a manifest that names a target it does not
know, so a plugin with an `import`, an `export` or a `check` command needs v1.40 or later.

`timeout` is how many seconds the command may run - see
[How long a plugin may take](#how-long-a-plugin-may-take). `"batch": true`
(v0.148) says a command is meant for many works at once - a render by a
preset, with no editor - and Settings says so beside it. Since v0.155 such a
command on `"work"` is offered under **Plugins…** in the catalogue's bar of
ticked works and on a collection: see
[Running over many works](#running-over-many-works). Every field added
since the first protocol is optional on both sides, which is why the version
is still `1`.

`repository` (v1.12) is where the plugin is developed: the address of a public
GitHub repository, such as `"https://github.com/someone/kilna-plugin-wordcount"`.
Once a day kilna reads its latest release and, when its tag is a higher version
than `version`, says so in [the bell](/kilna/guides/the-history/#the-bell) and
beside the plugin in **Settings → Plugins**, with a button to the release's
page. Installing it stays the person's. A plugin that names none is not asked
about.

## Words by language

Every word a manifest shows has a one-language field and, optionally, the same
word by language beside it: `labels` for a `label`, `descriptions` for a
`description`, on the manifest, a command, a setting and a choice's option.

```jsonc
{ "key": "cut", "label": "Cut the short", "labels": { "ru": "Нарезать шортс" }, "target": "cuts" }
```

The window takes its own language's, and falls back to the plain field: a
plugin that says nothing about Russian still has a button in a Russian window.

A plugin with words of its own to look up - more languages than fit beside
each label, a setting whose description it computes - can answer in one instead:
since v1.40 the language is in its environment as `KILNA_LANGUAGE`, the same
`en` or `ru`, both when it is asked for its manifest and when it runs. kilna asks
every plugin again when the window's language changes. The variable is not set
where the window has named no language, and by an older kilna.

What a plugin says while it runs - its progress, its `message`, its `error` -
is its own to word. Since v0.176 every invocation names the window's language
as `language`, the base of its tag (`"en"`, `"ru"`), so a plugin can answer in
it; one that does not know the language, or finds no `language` at all - an
older kilna - speaks its own default.

## Settings

A manifest may declare what can be set for it. kilna draws the form in
**Settings → Plugins**, keeps what is set, and hands every run the values, so a
plugin needs no configuration file and no screen of its own:

```jsonc
{
  "settings": [
    { "key": "channel", "type": "text", "label": "Channel", "default": "" },
    {
      "key": "crf",
      "type": "number",
      "label": "Quality",
      "min": 0,
      "max": 51,
      "step": 1,
      "default": 20,
    },
    { "key": "hand", "type": "boolean", "label": "The pointing hand", "default": true },
    {
      "key": "preset",
      "type": "choice",
      "label": "Preset",
      "default": "fast",
      "options": [
        { "value": "fast", "label": "Fast" },
        { "value": "slow", "label": "Slow" },
      ],
    },
    { "key": "client", "type": "file", "label": "OAuth client", "extensions": ["json"] },
    { "key": "tools", "type": "folder", "label": "Tools folder", "default": "" },
  ],
}
```

- `type` is `text`, `number` (with optional `min`, `max` and `step`), `boolean`,
  `choice` (with its `options`), `file` or `folder` (v0.257). An unknown type is
  a manifest that cannot be read, and the plugin is listed with the reason.
- A `file` or a `folder` is a path on the person's machine, handed over as a
  string: a box to write it in, and **Choose…** beside it, which opens the
  system's dialog. A file's `extensions` are the endings the dialog offers,
  without the dot - `["json"]`, `["tar.gz"]`; none offers every file. They are
  the dialog's offer, not a rule: a path written by hand is handed over as it
  is, and whether it is there, and of the right kind, is for the plugin to
  say. A kilna before v0.257 cannot read either type, so a plugin that
  declares one needs v0.257 or later.
- `default` is what the plugin does when nothing is set. The form shows it, so
  what is on the screen is what a run does; a plugin may compute it - from a
  file of its own, say - each time it is asked for its manifest.
- Only what was changed is kept. A setting left alone keeps following `default`,
  so a default changed in your next release reaches everyone who left it alone.
  **Back to the plugin's own** takes a changed value back.
- A value is held to what the setting declares before it is kept. One kept
  earlier that no longer fits - an option you removed - is not handed over, and
  the default stands instead.

**A secret is marked so.** Settings are kept in the workspace, so they go into
every backup and export. A key, a token or a password is declared with
`"secret": true` (v0.155):

```jsonc
{ "key": "token", "type": "text", "label": "API token", "secret": true }
```

kilna keeps a secret on this machine only, in a file of its own beside the
plugins (`plugin-secrets/<executable>.json` in kilna's own folder), never in
the workspace's database or its exports. The form shows only that it is set;
every run is handed its value with the other settings. A plugin that would
rather ask the system's keychain still may.

A manifest at odds with itself - a command or a setting named twice, a choice
with nothing to choose, an ending no file's name can have (empty, with a leading
dot, a step or a wildcard), a default its setting does not take - leaves the plugin
listed with what is wrong, and unable to run.

## Running a command: `run`

When the user triggers a command, kilna runs the plugin again with a single
`run` argument and writes one JSON **invocation** to its stdin:

```jsonc
{
  "command": "count",
  "target": "work",
  "subject": {
    "id": "…",
    "title": "…",
    "kind": "song",
    "meta": {},
    "bodies": { "lyrics": "…", "style": "…" },
  },
  "settings": { "channel": "Harbour Radio", "crf": 20 },
  "language": "en",
}
```

`settings` holds [its settings](#settings) as they stand: what was set in the
window, and the defaults of the rest. It is empty for a plugin that declares
none.

`folders` (v0.231) names the plugin's own folders on this machine: `machine`,
for what it keeps for every space - a sign-in, a token - and `space`, for
what it keeps for the open space alone. Both exist by the time the plugin
runs. A publishing plugin has been handed them since v0.224.

`subject` is the row the command was invoked on, as the frontend sees it. A
work - for a `work`, a `cuts` or a `score` command - travels with everything a
plugin would otherwise have to ask for back:

| Field     | What it holds                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| --------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `bodies`  | The latest version of each role, keyed by role.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `ordinal` | The work's number among the works of its kind made from the same origin - the 2 of _Tide (short 2)_. `null` for a work made from nothing.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    |
| `folder`  | The work's [folder on disk](/kilna/guides/files-and-covers/#the-works-folder-on-disk), whole, when its kind names one - whether or not it is there yet.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `file`    | Its [finished file](/kilna/guides/files-and-covers/#the-finished-file): `state` (`found`, `chosen`, `chosenMissing`, `notYet`, `noRule`, `noFolder`), the kind's `rule`, the `relative` path inside the folder and the whole `path`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| `shots`   | The stretches it is spliced from, in order: `starts_at`, `ends_at`, `source_id`, `source_title`, and `path` - the donor's finished file, `null` when it has none, with `file_state` saying why.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `donors`  | What it was made from, each with `id`, `title`, `kind`, `folder` and `file`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `chain`   | The titles up the chain "made from", nearest first: a short's clip, then the song.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| `origin`  | What it is all made from - the song, for a short - as `id`, `title`, `kind`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| `cover`   | The picture it goes out under, a whole path, or `null`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |
| `short`   | For a `cuts` command on a work cut from another (v0.168): what it looks like and what its words are. `variant` - the key of the variant it wears; `look` - the space's [short style](/kilna/guides/the-short-style/) as that variant wears it, block by block, without its pictures; `layers` - the still layers the window drew, as PNG files in `dir`: `ground`, `header`, `blots` (each `file` with its corner `x`, `y` and how it drifts: `ax`, `ay`, `px`, `py`, `phase`, `kick`), `stamp` (`file`, `ghost`, `x`, `y`) and `sign` (`open`, `blink`); `karaoke` - `lines`, each a list of `{word, at, end}` in seconds of the recording the words were timed on, `audio` - that recording, and `offset` when the timings say it - or `null` when the short has no words. |
| `files`   | The files attached to it, oldest first (v0.148): each `kind`, its whole `path` and the `name` it arrived under - a track kept on its Files tab rather than in a folder. Before them, since v0.180, the files that only lie in its folder, of `kind` `folder`, the newest last and without what is in `candidates`: take the last one that suits.                                                                                                                                                                                                                                                                                                                                                                                                                             |
| `axes`    | For a `score` command only: the axes to judge along, as the work's kind names them - each with `key`, `label`, `weight`, `scale` and `kind`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |

A cutter has what it needs in one call: the stretches and the file each comes
out of, where to put what it makes, what the frame looks like with its layers
already drawn, the words to light, and the cover to end on.

### Files from disk

A `work` command may also be run on files that belong to no work (v0.176):
the [Tools screen](/kilna/guides/rendering-a-video/#from-files-on-disk-the-tools-screen)
runs the simple-video plugin's `render` and `analyze_audio` this way. The
subject is shaped as a work's, so a plugin reads it as it reads any work:

| Field                  | What it holds                                                                                                                                                                     |
| ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `cover`                | The picture chosen, whole.                                                                                                                                                        |
| `file`                 | The track chosen, as `{ "path": "…" }`.                                                                                                                                           |
| `meta`                 | What the screen set - the simple video's timeline under `simple_video`.                                                                                                           |
| `title`                | The track's name without its ending.                                                                                                                                              |
| `files`, `donors`      | Empty.                                                                                                                                                                            |
| `id`, `kind`, `folder` | The work the result goes into, when it goes into one: its folder, as a run on the work itself would have.                                                                         |
| `save_as`              | The file the result goes into, whole, when it goes into a file rather than a work - with `folder` and `title` its folder and its name, for a plugin that does not know `save_as`. |

Nothing a run on files returns under `meta` is kept: there is no row to keep
it in. It is handed back to the window, which reads a measure from it.

The plugin does its work and prints one JSON **outcome** to stdout before
exiting:

```jsonc
{
  "meta": { "word_count": 214 },
  "message": "214 words",
}
```

- `meta` — fields to merge into the subject's `meta`. Optional; omit or leave
  empty if the plugin has nothing to add. Since v0.176 the window is handed
  them back as well, and a run on files keeps them nowhere else.
- `message` — a line shown to the user. Optional.
- `files` — the files the command made, whole paths. Optional. In a folder many
  works share, kilna renames them after the work (v0.180). The first one
  inside the work's folder becomes its finished file when the kind's rule
  would not find it by itself; a file the rule finds anyway - a new `v2.mp4`
  beside `v1.mp4` - changes nothing, so the next render made outside kilna is
  found too.
- `suggestions` — what a command on the Cuts tab heard in the videos the
  short is made from (v0.103). Optional. One object per video:
  `source_id` (its id from `donors`), `file` (the file heard, whole, as kilna
  handed it over), `boundaries` (seconds where its parts begin) and
  `stretches` (`starts_at`, `ends_at`, `reason`, `score`, best first). kilna
  keeps each only while that file is still the video's finished file, draws
  the beginnings on its track for edges to land on, and offers the
  stretches beside it - see
  [Where to cut from](/kilna/guides/shorts/#where-to-cut-from). The reasons
  kilna words are `chorus`, `loudest`, `repeats`, `lift` and `part`; any other
  is shown as it is.
- `score` — what a `score` command judged. Optional, and read only from one.
  `axes` is axis key to mark and `note` says why:
  `{ "axes": { "hook": 8, "craft": 6 }, "note": "The chorus carries it." }`.
  It is not written: it becomes a proposal on the
  [Score tab](/kilna/guides/scoring-a-work/), under the plugin's name, held to the
  kind's axes as any other proposal is - marks brought within their scales, an
  axis the kind does not have named, one left out named too. Kept, it is an
  ordinary score naming the plugin as its judge. Marks along none of the kind's
  axes are refused, and the refusal says which axes there are.
- `candidates` — several results to choose from (v0.155): the takes a
  generator made, say. Optional, and read on a work and on a trial. One
  object per result: `label`, `files` (whole paths), `meta` (fields as
  above), `seconds` (how long it plays), `note` (how it strays from what was
  asked), and since v0.231 `url`, `fetch` and `cost`; all but `label`
  optional. They wait on the work or the trial as takes until the person
  keeps one or lets it go - see [Takes to choose from](#takes-to-choose-from).
- `quota` — what the run spent of its service's allowance (v0.155). Optional.
  `used` and `unit` (`{ "used": 10, "left": 490, "limit": 500, "unit":
"credits" }`), `left` when the service says, `limit` (v0.178) when the
  plugin knows what the plan allows in a month - from the service, or from a
  setting of its own. The window says it, and since v0.158 kilna sums `used`
  over the month on this machine and keeps the last `left`: **Settings →
  Plugins** shows _This month: 15 credits spent, 485 left_ under the plugin.
  A new month, or another unit, starts the count again. A `limit` is the
  plan's, not the month's: it is kept into the next month, and the count is
  said against it - _This month: 12 / 60 downloads_, with a bar - on the
  dashboard and on every collection too, beside the works a batch would
  spend it on. Since v0.231 each unit is counted apart: a plugin that spends
  credits on its songs and downloads on their files has a line for each, and
  a run in one does not begin the other's month again.
- `error` — set this instead of the above to report failure without needing a
  non-zero exit code; kilna surfaces it as the command's error.

Printing nothing at all on stdout is treated as success with nothing to say,
not as a failure.

## Running over many works

A command marked `"batch": true` on `"work"` can be run over many works at
once (v0.155): the works ticked in the catalogue, or every work of a
collection, under **Plugins…**. kilna asks how many runs go at a time - one to
four - and runs the command once per work, exactly as a single run would: the
same request on stdin, the same settings, the same allowance of time. What
each run returns is kept as it comes back, so a batch stopped halfway keeps
what was done. **Stop** stops the runs going on and starts no more; the report
at the end says work by work how it went, in the plugin's own words or its
error.

While it runs (v0.178), the batch's dialog gives every work its line:
waiting, running with the last `progress` line the plugin wrote about it, done,
or failed with why. The dashboard's **Running now** says the same batch as one
line - _Render the videos · 2 of 5 · ≈1m left_ - reckoning the time left from
how long the works that ended took.

The catalogue's **Media** chips - _Ready for a video_, _No audio_, _No cover_,
_Ready to go out_ - pick the works a batch is for: what holds a track and a
cover and no video yet is what a render makes, and what holds its video is
ready to go out. They read what is attached to
each work, its chosen cover and the files of its folder, and count only what
has not gone out. A file is what it holds, not what it is named: since
v0.177 an `.mp4`, `.mov`, `.mkv` or `.webm` with sound and no picture track
counts as a track, read from the container's own list of tracks.

A plugin need not change anything to be run in a batch: the progress lines it
writes for a single run are what the batch shows beside its work. Since
v0.231 the takes a run offers wait on its work, to be kept there one by one;
a batch used to drop them.

## Checking a work

A `check` command (v1.40) looks at a work before it goes out and says what it finds. Its
lines stand on the [checklist](/kilna/guides/planning-a-release/#ready-marks) of the
work's release, each with the plugin's name.

```jsonc
{
  "key": "loudness",
  "label": "Sound",
  "description": "loudness, silence",
  "target": "check",
  "reads": ["file"],
}
```

It is handed what a [`work` command](#running-a-command-run) is, and `release` - the
place, the link and the words the work goes out under, or `null`. It answers with
`checks`, in the order they are to be read:

```jsonc
{
  "checks": [
    { "title": "Loudness −14.2 LUFS", "verdict": "ok", "detail": "within −15…−13" },
    { "title": "4.1 s of silence at the end", "verdict": "bad" },
    {
      "title": "The music is known to the platform",
      "verdict": "warn",
      "detail": "1:12-1:31",
      "url": "https://…",
    },
  ],
}
```

- `verdict` is `ok`, `warn` or `bad`. `title` says what was found, not what was looked
  for; `detail` how much, or why. Both are yours to word in the window's language.
- `url` puts **More** on the line. Without one, a `warn` or a `bad` line of a command
  that reads the file has **Open the file**.
- No lines at all is a fine answer: there was nothing to say.

**`reads` is when it runs**: any of `file` - the finished file, and what is meant when it
is left out - `cover`, `text` and `release`. The answer is kept, and the command is run
again only when something of that changes, when the plugin has another version or another
setting, when the window speaks another language, or when the person presses
**Check again**. Where there is nothing of it yet, it
is not run. A failure is kept as an answer is; one whose outcome says
`"stop": "signed_out"`, `"quota"` or `"unreachable"` is not, and is tried again when the
card is next opened.

What a check says holds nothing back. A profile may ask for it - see
[what a place needs](/kilna/reference/profile-document/#what-a-place-needs-before-it-goes-out) -
and then a `bad` line, or no answer yet, keeps the release from reading as ready.

## Bringing in

An `import` command (v1.40) reads a table, a service's library or a folder, and says
what it found. It writes nothing into the space, and is not shown it: kilna finds
whose each row is, shows the rows, and brings in the ones the person leaves ticked, as
one gesture that one undo takes back.

```jsonc
{
  "key": "table",
  "label": "Channel table",
  "description": "a .csv of numbers",
  "target": "import",
  "place": { "type": "file", "extensions": ["csv"] },
}
```

`place` is what the person chooses before the run: a `file`, with the endings the
dialog offers, or a `folder`. Leave it out for a command that reads its service. The
subject of the run is `{ "place": "C:/…/numbers.csv" }`, or `null` in it for none.

The answer lists the rows under `found`, in the order they stand there:

```jsonc
{
  "found": [
    {
      "title": "The night ferry",
      "url": "https://youtu.be/…",
      "date": "2026-11-02",
      "numbers": { "views": 1204, "avg_view_pct": 41 },
    },
    {
      "title": "Sand and salt",
      "kind": "song",
      "text": "Salt on the stairs…",
      "tags": ["sea"],
      "meta": { "bpm": 96 },
    },
  ],
  "left": [{ "title": "Line 14", "why": "no title and no link" }],
}
```

| Field     | What it says                                                                                                                                                                                 |
| --------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `title`   | What it is called there. A row of no title is called by its link; one of neither is passed over.                                                                                             |
| `url`     | Where it is out. A work is known by it before its title.                                                                                                                                     |
| `date`    | The day it went out, `YYYY-MM-DD`. Say it when you know it: without it a new release waits to be marked out, since kilna makes no day up.                                                    |
| `numbers` | What its platform counted: `views`, `impressions`, `watch_hours`, `avg_view_seconds`, `avg_view_pct`, `likes`, `subscribers`, `comments`, `ctr`. Another key is left out.                     |
| `kind`    | The kind of work it would become, by its key in the profile. Without one, or with one the space does not have, the person chooses.                                                            |
| `text`    | The text the new work begins with.                                                                                                                                                           |
| `tags`    | Its tags.                                                                                                                                                                                    |
| `meta`    | Fields of the new work, by their keys. One its kind does not have is left out.                                                                                                               |
| `note`    | A line about the row, shown under its title.                                                                                                                                                 |

Everything but `title` is optional. What could not be read goes in `left`, each with
`title` and `why`, in your own words.

A row is of a work when its link is the link of the work's release, or its title is
the whole title of one work. A row with numbers whose title only looks like some is
asked about. The rest become new works. Nothing merges: a row of a work that is here
gives its release the numbers and leaves the rest of the work alone. A work that went
out nowhere is given the release the row tells of, at the place its `url` names - the
first in the profile where it names two, as it does a video and a premiere.

## Taking out

An `export` command (v1.40) is handed the works of the space and writes them where the
person said, or at its service. Its `place` is as an importing command's. The subject
is `{ "place": "…", "works": […] }`, each work as a `work` command's is handed its
own, with `bodies` - the newest text of each role - and `release`, or `null` for a work
that goes out nowhere. Answer with the `files` you made and a `message`.

## Signing in to a service

A generator works on the person's own account. A plugin that needs one to be
signed in to says whose, in its manifest (v0.240):

```jsonc
"account": { "service": "Suno" }
```

**Settings → Plugins** then has **Sign in to Suno…** and **Check** under the
plugin. Each is a `run` with `"target": "account"`, an empty `subject`, and the
[folders](#running-a-command-run) to keep the sign-in in:

| `command` | What the plugin does                                                   |
| --------- | ---------------------------------------------------------------------- |
| `sign_in` | Opens the service's own page in a browser, and waits for the person    |
| `check`   | Says which account it is signed in as, and that the service answers    |

Both answer with `account` - the name the window says - and, if you like, a
`message` and a [`quota`](#running-a-command-run). An answer with no `account`
reads as signed out. A sign-in may take ten minutes, a check two; a command run
while signed out should say so in its `error`, and where to sign in.

[`kilna-plugin-suno`](https://github.com/lacodda/kilna-plugin-suno) is the one
to read for this and for the takes below.

A plugin that puts releases out says the two under `publish` instead - see
[Putting releases out](#putting-releases-out).

## Takes to choose from

A generator that makes several takes and lets the person keep one returns
them as `candidates` (v0.155). Since v0.231 they are not left to a dialog that
may be closed: each is kept as a take on the work it was made for, or on the
trial, and waits there until the person keeps it or lets it go. A take that
cost money at its service is not lost when the window closes.

```jsonc
"candidates": [
  {
    "label": "Take 1",
    "seconds": 214.6,
    "url": "https://suno.com/song/…",
    "fetch": { "clip": "…" },
    "cost": { "used": 1, "unit": "downloads" },
    "meta": { "suno_clip": "…" }
  }
]
```

- `url` is where the take is heard at the service. The window opens it, and a
  trial keeps it as the link the trial was judged by.
- `files` are the files already made, for a take that has them. The window
  plays their sound where the plugin left them, one take at a time, and kilna
  moves the kept take's files into the work's folder (v0.240), or copies them
  onto the trial. Leave them where they are until then.
- `fetch` says the take is only at the service. It is handed back as it was
  given when the take is kept: kilna runs the same command again with
  `"fetch": …` in the invocation, and the run returns the take's `files`
  and, if it likes, `meta` and `quota`. A run with `fetch` fetches and makes
  nothing new. One that returns no file keeps nothing. kilna does not read
  what `fetch` holds.
- `cost` is what fetching spends, in the shape of `quota`. The button says it
  before it is pressed: _Fetch and keep · 1 downloads_.

Each take's `seconds` is held against the work's own `duration` field with the
±45 s corridor the matcher uses: inside it, a green mark; outside, a warning.

Kept on a work, a take is kept as a run's answer is: its `meta` merged, with
what the fetch returned over it, its files are moved into the work's folder
under the work's name, and the first of them becomes the finished one. They may
lie anywhere: your `data` folder is the place for them. Kept on a trial, its files become the trial's
takes. Either way the take stays listed as kept. Keeping and letting go are undone
with Ctrl+Z; offering is not, for what the service spent cannot be taken back.
A take whose keeping was undone keeps the files `fetch` brought, and is not
fetched again.

A command on `"trial"` is handed the experiment as a work's command is, and
beside it:

| Field    | What it holds                                                                                                                                    |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------------ |
| `trial`  | The trial: `id`, `series`, `angle` (what it moves), `body` (its text), `reference` (who to listen to), `outcome` and `verdict`.                     |
| `source` | What it reworks, when it reworks a version of another work: that work's `id`, `title`, `kind`, `meta` and `bodies`, and the `version` reworked. |

## Generating pictures

A picture generator - by convention named `kilna-plugin-image-<provider>` -
offers its command on `"cover"` (v0.158). Beside everything a work's command is
handed, it gets `picture`: what the Cover tab would copy, for the shape the
cover is written for.

```jsonc
"picture": {
  "prompt": "Paper lanterns over a river at night, warm light, …",
  "negative": "text, watermark, extra fingers",
  "typography": null,
  "aspect_ratio": "16:9"
}
```

How many pictures to make, which model and the provider's key are the
plugin's own [settings](#settings) - the key marked `"secret": true`. Every
picture it returns, as `files` or in `candidates`, is copied into the space
and set beside the work's cover to choose from on the Cover tab; nothing
becomes the cover until the person picks it. A file that is not a picture is
left out.

## Keeping files in a cloud

A storage plugin - by convention `kilna-plugin-<service>`, such as
`kilna-plugin-mega` - keeps a space's files in a cloud (v0.193). It says so in
its manifest, beside or instead of its commands:

```jsonc
"storage": { "service": "MEGA" }
```

Settings - Files - Cloud then offers it, by the service's name. The person
chooses the plugin, a folder in the cloud and what a freed file becomes; a
file goes to the same steps under that folder as it has under the media
folder, so the cloud reads like the disk without kilna.

kilna asks for six commands through the ordinary [`run`](#running-a-command-run),
each with `"target": "storage"` and a `subject` of its own. Paths in the cloud
start with `/`, use `/` between steps and are in Unicode NFC:

| `command` | `subject`                 | What the plugin does                                       |
| --------- | ------------------------- | ---------------------------------------------------------- |
| `put`     | `local`, `remote`, `size` | Sends the file at `local` to `remote`, replacing nothing   |
| `get`     | `remote`, `local`, `size` | Writes the file at `remote` to `local`, exactly that name  |
| `list`    | `remote`                  | Lists everything under the folder `remote`, at every depth |
| `stat`    | `remote`                  | Says whether `remote` is there, and its size               |
| `remove`  | `remote`                  | Deletes `remote` - into the service's bin, if it has one   |
| `cancel`  | `command`, `subject`      | Calls off a `put` or `get` kilna stopped, named by both    |

Each answers on stdout as any command does, with what it found under
`entries`:

```jsonc
{
  "entries": [
    { "path": "/Channels/Dusk/2026-12/take.wav", "size": 48211022 },
    { "path": "/Channels/Dusk/2026-12", "folder": true },
  ],
}
```

`put` answers with the entry it made, `stat` with the one it found or none,
`list` with every file and folder below. A folder the cloud does not have
holds nothing: `list` answers `[]`, not a failure.

**Nothing a storage plugin says is taken on its word.** After a `put`, kilna
asks `stat` again on its own, and writes the file down as in the cloud only
when that answer has the size the file has on the disk. Only then may its
place be freed, and only while the file on the disk is still as it was when
it went. After a `get`, kilna reads the size of the file on the disk itself.
`get` is handed a `.part` name beside the real one; kilna renames it once
the size agrees, so a download cut short never stands as the file.

A transfer may take a long time: kilna allows ten minutes plus a quarter of a
megabyte a second, so a stop by the clock means something is wrong, not that
the uplink is slow. Say how far along you are on stderr as any command does

- the bar on the file's tile fills from it. Transfers go one at a time, in the
  order asked, and the queue survives a restart: a plugin may be asked to send
  a file again that it already has, and should replace it only when asked to
  `remove` first.

**Say when no other file would go either** (v1.27). Beside `error`, name the
`stop`: `signed_out` - the settings do not open the storage, whatever is wrong
with them; `quota` - there is no room left; `unreachable` - nothing answers.
kilna then says so in the title bar and rests the queue, trying again by
itself every five minutes. Without it the file is marked failed, and the next
one is sent to the same failure.

**A stopped transfer is called off with you.** When kilna stops a `put` or a
`get` - the person pressed Stop, or the clock ran out - it ends your process
and then runs you once more with `cancel`, handing over the command it
stopped and that command's subject:

```jsonc
{
  "command": "cancel",
  "target": "storage",
  "subject": {
    "command": "get",
    "subject": {
      "remote": "/Channels/Dusk/take.wav",
      "local": "C:\\Channels\\Dusk\\take.wav.part",
      "size": 48211022,
    },
  },
}
```

A plugin whose transfers end with its process answers `{}`. One whose
service moves files in a server of its own - a daemon that goes on once the
client that asked has gone - tells that server to stop, and takes away what
it wrote of the file. kilna asks once and does not wait on the answer. A
transfer may also be cut short by kilna itself stopping, with no `cancel`
after it: the next `put` or `get` of the same file is the time to clear what
the last one left.

**A plugin may offer more than the six, and says what in its manifest**
(v0.221):

```jsonc
"storage": { "service": "MEGA", "offers": ["picture", "move", "prune"] }
```

kilna asks only what `offers` names; a plugin that names nothing is asked the
six and no more.

`picture` brings the picture the service keeps of a file, without the file:
a small one for the file's tile, a large one when the file is opened.

```jsonc
{
  "command": "picture",
  "target": "storage",
  "subject": {
    "remote": "/Channels/Dusk/v1/scenes/raven.png",
    "size": "thumb",
    "local": "C:\\…\\media\\cloud\\3f2a….jpg.part",
  },
}
```

`size` is `thumb` - MEGA's is a square of 200 px - or `preview`, up to
1000 px on the longer side. Write the picture to `local` and name it in
`files`:

```jsonc
{ "files": ["C:\\…\\media\\cloud\\3f2a….jpg.part"] }
```

A file the service keeps no picture of - a sound, a text, a file sent without
one - is answered with no file, `{}`, and that is no failure: kilna writes it
down and does not ask again. A failure is for what may go right next time: no
session, no connection. kilna takes the picture only once it reads it at
`local` as a JPEG, PNG or WebP. It asks for one picture at a time, about the
pictures and videos only the cloud holds, the ones on the screen first.

`move` (v0.257) takes a file to other steps in the cloud, without its bytes
coming down: kilna asks it when a file the cloud holds moves on the disk -
renamed, carried into a folder, or with its work's folder.

```jsonc
{
  "command": "move",
  "target": "storage",
  "subject": {
    "from": "/Channels/Dusk/v1/take.wav",
    "to": "/Channels/Dusk/v1/old/take.wav",
  },
}
```

Make the folders `to` needs, move the file, and answer with the entry at
`to`, as `stat` would. Never move onto a file already at `to`: kilna asks
`stat` of both places first, and asks for a move only when `from` is there
and `to` is not. The file is taken as moved when the answer lists it at `to`
with the size it had. A folder `from` leaves empty is the business of `prune`,
below. A move is
asked with the time of a `stat`, is never called off, and one asked again
after a lost answer finds the file at `to` already and is not asked of you
at all.

`prune` (v1.25) takes away folders that hold nothing: kilna asks it once a move
is done, about the folder the file was in, and when the person has the cloud
folder read whole, about the empty ones the disk does not have.

```jsonc
{
  "command": "prune",
  "target": "storage",
  "subject": {
    "remote": "/Channels/Dusk/v1/takes",
    "above": "/Channels/Dusk",
  },
}
```

Take `remote` away only when it holds nothing at any depth, then each folder
over it that this leaves empty, and stop at `above`, which stays. Look at what
the folder holds now, not at what a listing said before, and use the service's
bin, if it has one. Answer with the folders that went, as `entries` with
`"folder": true`; none is no failure. When it fails, the move stands all the
same: kilna writes the reason in its log and does not ask again.

## Putting releases out

A publishing plugin - by convention `kilna-plugin-<platform>`, such as
[`kilna-plugin-youtube`](https://github.com/lacodda/kilna-plugin-youtube) -
puts a release out on its platform (v0.224). It says so in its manifest,
beside or instead of its commands:

```jsonc
"publish": { "service": "YouTube", "offers": ["sign_in", "check", "links", "numbers", "comments", "reply", "pins", "availability", "set_availability", "playlists", "set_playlists"] }
```

kilna never names a platform. A door of the profile - a kind of release, such
as a clip's video or a short - names the plugin it goes out through, in
Settings - Profile, under "Goes out through". A release of that door then
has a "Put out on YouTube…" button, which shows what goes before it goes.

kilna asks through the ordinary [`run`](#running-a-command-run), with
`"target": "publish"`:

| `command`          | `subject`    | What the plugin does                                                 |
| ------------------ | ------------ | -------------------------------------------------------------------- |
| `publish`          | the step     | Puts the release out, and says where it went                         |
| `sign_in`          | `{}`         | Signs a person in to the platform for the open space, in a browser   |
| `check`            | `{}`         | Says which account the open space is signed in as, and that it works |
| `links`            | the releases | Finds the releases on the platform that have no link yet (v0.226)    |
| `numbers`          | the releases | Reads how the releases that are out did there (v0.227)               |
| `comments`         | the releases | Reads what the audience wrote under them (v0.228)                    |
| `reply`            | one comment  | Posts the answer written in kilna under it (v0.228)                  |
| `pins`             | the releases | Looks for their pinned comments, and puts up the chosen (v0.229)     |
| `availability`     | the releases | Reads who can still see them there (v0.249)                          |
| `set_availability` | the step     | Opens or closes one release there (v0.249)                           |
| `playlists`        | the releases | Reads the channel's playlists and what is in them (v0.253)           |
| `set_playlists`    | the releases | Brings playlists there to what stands in kilna (v0.253)              |

Every one but `publish` is asked only when `offers` names it. The step is the
release as the outgoing tool shows it to an agent: the `release` with its
`meta`, `work_title`, the `file` the door takes, the chosen `cover`, the
`fields` with what each holds, the `door_links` a link of it looks like, and
the moment it goes out - `date`, `time` and `time_zone` as the person set
them, and `at`, the same moment as an instant in UTC, with summer time
already counted. A release with no day has no `at`: put it out now.

```jsonc
{
  "command": "publish",
  "target": "publish",
  "subject": {
    "release": { "id": "…", "meta": {} },
    "work_title": "Dusk",
    "file": "C:\\…\\dusk.mp4",
    "at": "2027-02-02T21:00:00Z",
    "fields": [{ "key": "title", "value": "Dusk" }],
  },
  "folders": {
    "machine": "C:\\…\\plugin-data\\kilna-plugin-youtube",
    "space": "C:\\…\\plugin-data\\kilna-plugin-youtube\\spaces\\studio",
  },
}
```

**Keep a space's sign-in in its own folder.** Every call is handed two folders
of yours on this machine: `machine`, for what you keep for every space - an
allowance the platform counts over all of them - and `space`, for what you
keep for the open space alone - its sign-in. Two spaces are two channels: a
token kept anywhere else puts one space's releases on another's channel.
Neither folder is in the space's folder, which is copied and moved; both stay
on this machine.

`publish` answers with where the release went, under `released`:

```jsonc
{
  "released": { "url": "https://youtu.be/abc123", "out_on": "2027-02-02" },
  "meta": { "video": "abc123" },
}
```

`out_on` is the day it is out; leave it out for a release booked to go out
later - kilna keeps the link, and marks the release out when its moment
comes. What you return under `meta` is kept under your plugin's name in the
release's `meta`, and handed back on the next run: the place to remember what
the platform does not say when asked. The link, the mark and your `meta` are
one edit, which one undo takes back - the record, not the upload.

The step names the [playlists](/kilna/guides/playlists/) the release stands in
under `playlists` (v0.253), in the owner's order: each with its `id` in kilna,
its `title`, its page under `url` when kilna knows one, the `description` a
playlist made now is to have, and `first` when a new release is to stand at its
head. Find a playlist by its page, and by its name only when it has none. You
may answer with the ones you put the release in, under `playlists` in the shape
`playlists` answers with below and without `items`: one you made takes its page
here.

**A release that went out stays out.** A link the release cannot take - it is
not one of `door_links`, or the person opened another space while it went -
is not lost: kilna keeps your `meta`, shows the link and why, and the person
keeps it by hand. Say a failure with `error` only when nothing went out.

**Say why you stopped, when the release can go round it** (v0.226). When
the platform's allowance is spent, or the space is not signed in, put `stop`
beside `error` - `quota` or `signed_out`. kilna then offers to put the release
out by hand, with its file, cover and fields to carry over; a period put out
one release after another stops there and offers the rest. Any other failure
is the release's own, and the period goes on to the next.

```jsonc
{ "error": "Today's allowance is spent until 04:00.", "stop": "quota" }
```

`sign_in` and `check` answer with the account, in your own words, under
`account` - none for a space not signed in:

```jsonc
{ "account": "Dusk (@dusk)" }
```

`links` is handed `{ "releases": [...] }`: every release whose door goes out
through you, each as a step - the ones out already too, with the `url` kept,
so you know which of what the platform holds is linked. Answer with the
releases you found there under `links`, and what you could not link, and why,
under `left`, in your own words. kilna keeps nothing until the person ticks
what is right; give `out_on` only for what is out.

```jsonc
{
  "links": [
    {
      "release": "…",
      "url": "https://youtu.be/abc123",
      "out_on": "2026-12-03",
      "title": "Dusk (Live)",
      "note": "out a day after its plan",
    },
  ],
  "left": [{ "title": "Dawn", "why": "two videos of that title, neither on its day" }],
}
```

`numbers` is handed `{ "releases": [...] }` too: the releases that are out
through you with their `url`. Answer with what the platform counts of each,
under `numbers`, by the keys a release keeps its numbers under: `views`,
`likes`, `comments`, `watch_hours`, `avg_view_seconds`, `avg_view_pct`,
`subscribers`, `impressions`, `ctr`. Leave out a number the platform does not
say - likes a video hides are not nought. kilna keeps what you read at once,
beside the earlier readings, and names your plugin as where it came from; a
key it does not know is dropped. Say what you could not read under `left`.

```jsonc
{
  "numbers": [{ "release": "…", "values": { "views": 1520, "likes": 31, "watch_hours": 12.4 } }],
  "left": [{ "title": "Dawn", "why": "no longer on the channel", "release": "…" }],
}
```

When the same answer of the platform says who can see a release, give it
beside the numbers under `availability`, as below: kilna then learns that a
video was closed there without being asked to look.

`comments` is handed `{ "releases": [...], "since": "2027-01-12", "open": ["…"] }`:
the releases that are out through you with their `url`, the latest day a
comment you read before was written - none on your first read - and the ids
of the threads you read that still wait for an answer. Answer under
`comments` with the threads written on or after `since` and the open ones
you found again: each with its `id` on the platform, its `release` when it
is under one you were handed, its `author`, `body` as plain text, `at` as an
instant, its `url`, and the channel's own latest answer under it as `reply`.
Name the `channel` it was written on, as the platform calls it: kilna files
it under the word the person uses for that channel (v0.229). Say `rough`
when its day is a reckoning - a page that says "3 weeks ago": a comment the
person pasted in before keeps its own day over it. Leave out the channel's
own comments. kilna keeps what you read at once: a thread it has not met
becomes a comment - answered when it has a `reply` - and one still waiting
takes the answer the channel gave it there.

```jsonc
{
  "comments": [
    {
      "id": "Ugx…",
      "release": "…",
      "author": "@ann",
      "body": "Love it",
      "at": "2027-01-12T09:30:00Z",
      "url": "https://www.youtube.com/watch?v=abc123&lc=Ugx…",
      "reply": "Thank you!",
      "channel": "Dusk Radio",
    },
  ],
}
```

`reply` is handed `{ "comment": { "id": "Ugx…", "url": "…", "body": "…" }, "text": "…" }`:
the thread to answer, by the id you gave it, and the answer written in kilna.
Post it as the channel and answer with `posted`; kilna then marks the comment
answered. Say a failure with `error` only when nothing went up.

```jsonc
{ "posted": { "id": "Ugx….Ugz…", "url": "https://www.youtube.com/watch?v=abc123&lc=Ugx…" } }
```

`pins` is asked twice (v0.229). First it is handed `{ "releases": [...] }`,
the releases that are out through you, and looks: write nothing. Answer
under `pins` with each release whose pinned comment is not up as its words
now say it - `post` when the channel has no comment there, `change` when it
has one that says something else, with that one's `comment` id and its
words as `was` - and the ones `found` saying the words already. Read the
words from a field your settings name. A found one carries `meta`: what you
keep of its release, whole, as `publish` returns it, which kilna keeps
under your name - so a later look knows the comment you put up and passes
over a release whose words did not change. Say what you could not look at
under `left`: a video not public yet, one on another channel.

```jsonc
{
  "pins": [
    { "release": "…", "how": "post", "text": "Listen loud." },
    {
      "release": "…",
      "how": "change",
      "text": "New words.",
      "comment": "Ugy…",
      "was": "Old words.",
    },
    {
      "release": "…",
      "how": "found",
      "text": "Thank you.",
      "comment": "Ugz…",
      "meta": { "video": "abc123", "pin": { "id": "Ugz…", "text": "Thank you." } },
    },
  ],
  "left": [{ "title": "Dawn", "why": "not public yet", "release": "…" }],
}
```

Both `comments` and `pins` may be asked with nobody at the window (v1.14):
every hour or so for each space, and `act` then names only what you said to
`post`. Say what a run spent under `quota`, with the month's `limit` when you
know it, and kilna leaves the last of it to the person; fail with `error`
when signed out, and it asks less often.

Then it is handed the same releases and `act`: the ones the person chose,
each `{ "release", "how", "comment" }` as you said them. Put each up or change
it, and answer with it `posted` or `changed`, its `comment`, `url` and
`meta`. kilna keeps every `meta` as one gesture. A failure that stops the
rest - the allowance spent - goes under `left` for each one not put up, so
what did go up is kept.

`availability` is handed `{ "releases": [...] }` (v0.249): the releases that
are out through you with their `url`, the ones kilna holds as deleted among
them. Change nothing, and answer under `availability` with how each stands:
`open` to everyone, `unlisted` for those who have the link, `private` for its
owner alone, or `deleted` when it is not there any more. kilna keeps what
changed since it last knew, from the day it is told; `reason`, in your own
words, is kept beside a closing it did not know of. **Say `deleted` only when
you are sure.** A video the signed-in account cannot see may be another
channel's: say that under `left`, and kilna keeps what it knew.

```jsonc
{
  "availability": [
    { "release": "…", "state": "open" },
    { "release": "…", "state": "private", "reason": "goes public there on 12 Jan" },
  ],
  "left": [{ "title": "Dawn", "why": "on another channel", "release": "…" }],
}
```

`set_availability` is handed `{ "release": <the step>, "state": "private" }`:
one release that is out, and how it should stand - `open`, `unlisted` or
`private`. Make it so, touching nothing else of it, and answer under
`availability` with how it stands after, in the same shape. kilna keeps your
answer, not its own request. It never asks for `deleted`: a deletion is not
taken back, and is left to a person on the platform itself.

`playlists` is handed `{ "releases": [...], "playlists": [...] }` (v0.253): the
releases that go out through you and have a `url`, out already or booked, and
the playlists of the space, each `{ "id", "title", "url" }`. Change nothing, and
answer with the channel's playlists in its order. Say which of the space's it is
under `playlist` when its page is the one kilna keeps; kilna matches the rest by
name. Leave `items` out of a playlist you could not read, and name it under
`left`: an empty list says that nothing is in it.

```jsonc
{
  "playlists": [
    {
      "id": "PL123",
      "url": "https://www.youtube.com/playlist?list=PL123",
      "title": "Night Roads",
      "description": "Songs for a road after dark.",
      "state": "open",
      "playlist": "…",
      "featured": true,
      "items": [
        { "url": "https://youtu.be/abc123", "title": "Dusk", "release": "…" },
        { "url": "https://youtu.be/def456", "title": "A video from before" },
      ],
    },
  ],
  "prices": { "make": 50, "change": 50, "add": 50, "remove": 50, "move": 50 },
}
```

`state` is `open`, `unlisted` or `private`. `featured` says whether the
playlist stands on the channel's front page (v1.24): kilna then stops asking to
bring a seasonal one forward there. Leave it out when you did not look.
`prices` says what each change costs
of the platform's allowance, in the `unit` of your `quota`; kilna adds them up
and says the sum before a person presses. Leave it out where changes are free.

`set_playlists` is handed the same `releases` and, under `playlists`, how each
one a person settled is to stand: `{ "playlist", "title", "url", "description",
"items", "order" }`. With no `url` the channel has none: make it. With no
`description` its words are to stay, its name with them. `items` are the ids of
the releases it is to hold, in order; without them leave what is in it alone, and
with `order: false` leave the places of those already in. **Work out the fewest
changes from how it stands now**, and keep every video that no release names
where it is: you are told of a playlist what it is to be, not what to do. Delete
none. Answer with each as it stands after, as `playlists` does.

When the allowance runs out partway, answer with what you did and
`"stop": "quota"` with no `error`, and name under `left` the ones not done: kilna
keeps what went, and the person asks for the rest later.

A `publish` is allowed ten minutes, a quarter of a megabyte a second of its
file, and ten minutes more for the platform to take the file in. A `sign_in`
is allowed ten minutes, a `check` two, `links` five, `numbers` and
`comments` thirty - time to read each release's page when the platform's
API refuses - a `reply` two, `pins` fifteen, `availability` five,
`set_availability` two, and `playlists` and `set_playlists` thirty. Say how far along you are on stderr,
as any command does; the bar in the release's dialog fills from it.

## How metadata is merged

Whatever a plugin returns under `meta` is merged into the subject's existing
`meta`: the plugin's keys are added or overwritten, but nothing else is ever
cleared. A plugin can only ever affect the keys it names — losing unrelated
metadata to a third-party integration is not a recoverable mistake, so kilna
doesn't allow it structurally.

The merge is made into the fields as they are when the plugin answers, not as
they were when it was called, so a field edited while it ran is kept. And it
is recorded like any other edit: `Ctrl+Z` takes back what the plugin wrote.

## How long a plugin may take

A command has **two minutes** to answer unless its manifest says otherwise:
`"timeout": 900` gives it fifteen, and an hour is the most a manifest can
claim. One that runs past its allowance is stopped, and kilna says so; its
output is discarded. kilna keeps working while a plugin runs.

## Saying how far along you are

While it runs, a plugin may write lines of JSON to **stderr**:

```jsonc
{ "progress": 0.4, "message": "cutting 2 of 3" }
```

Both fields are optional. `progress` runs from 0 to 1 and is drawn as a bar
under the command; `message` is shown beside it. A bar with no `progress` yet
moves without filling, which is the honest picture of "working, nobody knows
how long". Any other line of stderr - what ffmpeg says, say - is kept, and
shown only if the plugin fails.

**Stop**, beside the bar, kills the plugin's process at once; kilna says the
run was stopped and keeps nothing it might have half-written to the
workspace. Files it already wrote to disk are yours to tidy - a cutter should
write to a new name and only then report it.

## What a plugin should not assume

- **No persistent process.** A plugin is spawned per call and expected to
  exit. There's no lifecycle hook, no daemon, nothing kept warm between
  invocations.
- **No dynamic loading.** Plugins are never loaded into kilna's own process —
  Rust has no stable ABI for that, and the integrations plugins exist for
  (talking to other services, running external tools) are exactly the kind a
  sandboxed runtime would forbid anyway.
- **A helper you start is yours to detach.** A plugin may start a process
  that outlives it - a storage plugin a service's own server, say. kilna ends
  the run when the plugin exits, not when everything it started does (since
  v0.193), and reads what is left in the pipes for a second more. On Windows
  start the helper without inheriting the plugin's handles, or it holds the
  pipes open for as long as it runs.
- **Windows needs a runnable extension.** On Windows, only `.exe`, `.cmd` and
  `.bat` files under the `kilna-plugin-` prefix are treated as plugins; a
  stray `kilna-plugin-notes.txt` is correctly ignored.

## Checking your protocol version

If you're building against a specific kilna release, run your own executable
with `--manifest` and confirm `protocol_version` matches what that release of
kilna expects before shipping — a version bump on either side is meant to be
visible, not silently absorbed.
