# 0171 — The audience is listened to by the clock

Date: 2026-12-22
Status: Accepted

## Context

Comments were read when somebody pressed a button, one space at a time, and
pinned comments were put up the same way, so both were done by a script of the
system's scheduler instead. Since v1.13 there is a background that knows every
space.

## Decision

- **Comments are read by themselves, every hour by default**, through every
  publishing plugin of every space, one after another, on a thread of their
  own: a read takes minutes, and what is due must not wait for it.
- **How often, and the quiet hours, are the machine's**, beside the tray.
- **Pinned comments go up by themselves only where asked**, by space and
  plugin, from the day it was asked. It writes under a channel's name; reading
  does not. It is kept on the machine: two that both did it could put one up
  twice.
- **Only what is not there is put up.** One there with other words is the
  person's to settle, and so is what went out over a week ago.
- **A command that runs a plugin names its space** (`commands/desk.rs`): it
  reads from the space, lets it go while the plugin runs, and comes back to
  the same one to write. What was read is no longer thrown away because the
  window went elsewhere.
- **The last tenth of a month's allowance is the person's**, where the plugin
  says what a month has. The day's is the plugin's to refuse.
- **A failure doubles the wait, up to a day, and is said once**: the first
  after a turn that worked. A plugin never signed in is no news.
- **The last turns are kept beside the application**, so a restart does not
  read everything again.

## Considered

- *A schedule of the system's*: a second thing to install, that knows neither
  the spaces nor who holds them.
- *Settings for each space*: the allowance and the night are shared by all of
  them, and seven places to set one hour are six too many.
- *Changing a pinned comment by itself*: the words there may have been put
  right in the platform's own editor.

## Consequences

- A space another machine holds is listened to there, not here.
- What stops a run is where every run is stopped: it is shown among what is
  going.
