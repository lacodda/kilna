# 0156 — new files go up by themselves, and the queue is on the title bar

Date: 2026-12-21
Status: Accepted

## Context

A space's cloud (ADR 0113) took a file only when someone asked:
**Send everything** in Settings → Files, a file's menu, or a rule freeing
the disk. A file added to a work after the last press stayed on the disk
alone until the next one. Once a space has been sent up whole, though, the
point is that it stays up whole.

The queue could not be held still either. A first **Send everything** of a
real channel asked for 3,621 transfers. Stopping them meant calling each
one off, and going on meant asking again. The queue showed only in
Settings → Files, so a failed transfer went unseen until someone opened it.

## Decision

**A space can send its new files by itself. Its queue can be held still or
called off whole, and the title bar says how it stands on every screen.**

- **Send new files by themselves** is a switch in Settings → Files →
  Cloud. It is the space's setting, saved with the profile, and off until
  asked. While the window is open, kilna asks up every file under the
  media folder that the cloud does not hold as it stands. It looks
  ninety seconds after the space opens, every three hours after that, and
  twenty seconds after the last of a batch of files kilna brings in. It
  frees nothing: freeing is the rules' job.
- **A file still being written waits.** A walk of the folder skips a
  file written in the last two minutes and looks again soon after. It
  also skips names that downloads and editors give unfinished files,
  such as `.part`, `.crdownload`, `.tmp` and `~$`. A file kilna brought in
  itself is whole when it is named, so the waiting does not apply to it.
- **The queue is asked once per file.** A file with any transfer in the
  queue, failed ones included, is not asked again by a look. A failure
  waits for **Try again**, not for the next look to repeat it every three
  hours.
- **A failure no file could pass stalls the queue** instead of failing
  each file. The plugin missing, turned off or unusable, its account
  signed out, the cloud full, or no place named would meet every file
  in turn: the transfer goes back to wait, nothing is marked failed, and
  the queue rests. It tries again by itself every five minutes, at once
  when the plugin is turned on, or on **Try now**. The title bar and
  the queue say why, once. The stall is kept in memory, by space, and a
  restart simply tries again.
- **Pause** holds the queue still on this machine. The pause is a row in
  the space's database, kept across restarts. It is a record of the
  machine's, like the queue: never logged, never merged. The file in hand
  stops and waits again from the start, unless it is a move, which is a
  moment's work and is let finish. Files are still asked for while
  paused: the queue fills, it does not move.
- **Call off all** drops every transfer after a question. A waiting move
  leaves the record where the copy is, as calling it off alone does. With
  new files sent by themselves, the question says the next look asks
  again for what the cloud lacks, and that pause is the way to keep the
  queue still.
- **The title bar** gets a cloud beside the bell, only for a space placed
  in a cloud. It shows that the queue is held still, that nothing can
  carry a file, what failed, how
  many files are on their way, or, at rest, that everything is there or
  that nothing waits. It says everything is there only when new files go
  up by themselves, the last look at the whole folder left nothing
  behind, and nothing was called off since. A queue that is merely
  empty says that nothing waits. It reads the queue counted, not
  listed. Pressed, it opens the queue with pause,
  go on, try again and call off all, and leads to Settings → Files.

## Consequences

- A space that sends its new files keeps its cloud whole without a press.
  The first look after the switch is turned on asks for everything at
  once, as **Send everything** does.
- A walk of a large media folder takes a moment every three hours. It runs
  on the transfer runner's thread, off the space's connection, between
  transfers.
- Files that reach the folder by other means, such as a render or a
  download, go up within three hours, or at the next opening of the
  space.
- Sending only covers the open space. A space not open sends its new
  files when it is opened next.
- A missing plugin is said as one: "The plugin is not installed", a
  refusal with its name, not "this is gone" on a hundred files. Before,
  a plugin not found was a missing thing, and the queue said that each
  file had been deleted elsewhere.
