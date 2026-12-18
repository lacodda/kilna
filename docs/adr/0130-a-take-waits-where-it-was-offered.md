# 0130 - A take waits where it was offered, and is fetched when kept

Date: 2026-12-18
Status: Accepted. Amends ADR 0068 (what a plugin is handed) and the plugin
protocol's `candidates` (v0.155) and `quota` (v0.158).

## Context

A generator answers a run with several takes, and the person keeps one.
Since v0.155 the takes lived only in the dialog that showed them. Closing it,
or a batch over a month, lost them. That was harmless while a take was a file
the plugin had made on this machine. It is not harmless for a service that
charges for each take. Suno makes two songs per call and charges song
credits for them. Bringing a song's file down costs a separate download
credit. A take lost to a closed dialog was paid for and cannot be found from
kilna again.

Suno also does not hand over a take's sound until it is downloaded. Its MCP
bridge answers a made song with the page it is heard at and its length. It
gives no address of the file. A file saved from the song's stream would get
around the download allowance the account is sold with.

A plugin also spends in more than one unit: credits for songs, downloads for
files. The month's count kept one unit per plugin, so a run in the second
unit started the first unit's month over.

## Decision

1. **A take is a row.** `take` (migration 0074) holds what a run offered on a
   work, or on a trial of an experiment's board. It keeps the plugin and
   command that made the take, its place in the run, its label, the `url` it
   is heard at, its length, its note, its files, and the fields it would
   write. A take waits until it is kept or let go. A run offers its takes as
   one operation, `take.offer`, with one line in the history. A batch over
   many works offers takes on each work instead of dropping them.

2. **A take may only be at its service.** A candidate may carry `fetch`, the
   value the plugin wants handed back to bring the take here. It may also
   carry `cost`, what that spends: `{"used": 1, "unit": "downloads"}`. Keeping
   such a take runs the same command again with `fetch` in the invocation.
   The run is followed and stopped like any run, and what it spends is
   counted. Then the take is kept with the files the run returned. A fetch
   that brings no file keeps nothing. The button says the cost before it is
   pressed: _Fetch and keep · 1 downloads_.

3. **Kept on a work, a take is a run's answer.** Its fields are merged into
   the work's fields, with what the fetch said written over them. Its first
   file in the work's folder becomes the finished file. **Kept on a trial,**
   its files become the trial's takes. Either way the row stays with
   `kept_at` set, so a trial still shows the link it was judged by.

4. **What cost money at the service is not undone.** Ctrl+Z is not offered
   after `take.offer` or `take.keep`. Neither can be taken back where the
   money was spent, and an undo would only lose kilna's record of it. Letting
   a take go (`take.dismiss`) is undone, and the row comes back as it was.
   The takes of a work, and of a trial, go to the trash with it and come
   back with it.

5. **A trial is a target.** A command on `"trial"` is offered on a trial's
   card. It is handed the experiment as a work's command is, plus the
   `trial` (its text, what it moves, who to listen to) and the `source` it
   reworks: that work's fields and bodies, and the version.

6. **Every command is handed `folders`.** A publishing plugin has been handed
   `folders` since v0.224. Every command gets them now: a sign-in kept for
   every space belongs in `folders.machine`.

7. **A month is counted per unit.** `plugin-quota.json` keeps one count per
   plugin per unit. A month written before, as one object, is read as its one
   unit. The dashboard, a collection and Settings say a line per unit.

## Consequences

- `PluginReply` names the run's `takes`, not `candidates`. The length the
  takes are held against comes with the work's takes (`work_takes`). The
  window reads takes from the work rather than from the reply, so they are
  there after a restart too.
- A plugin from before v0.231 that offered candidates with files still
  works. Its takes now wait on the work, and nothing of them is copied
  until one is kept.
- A run on files that goes into a file, or into nothing, offers no takes:
  there is no row for them to wait on.
- The Suno plugin (v0.232) is the first to use `fetch`, `cost` and `url`.
