# 0170 — The background is the backend's, and knows every space

Date: 2026-12-22
Status: Accepted

## Context

What came due by itself was watched by timers of the page: the day's turn, the
releases whose moment had passed, the rules for the cloud. The page knows one
space, so a release booked in another was marked out when somebody opened it.
And with nothing going, closing the window ended kilna, and all of it with it.
Comments that arrive by themselves, and messages with buttons, need something
that is there.

## Decision

- **Closing the window leaves kilna in the tray**, on by default, and off by
  one switch. The first time it is said by a notification. Not on Linux, where
  a desktop without a tray would lose the window; and wherever there turns out
  to be no tray, a window with nothing going closes.
- **Starting with the system is off by default** and starts behind the tray
  (`--background`). A copy on a folder of its own starts under a name of its
  own, on that folder.
- **One thread looks round every half minute** (`background::Rounds`), by the
  clock on the wall, so a machine that slept wakes to a look.
- **Every space is looked after.** One not open is read first and opened only
  when there is something to do in it, and once a day; one a round at most.
- **A space is opened as the window opens it** (`state::visit`): with a copy
  kept, migrated, and held (`kilna.lock`) for as long as it takes. One another
  machine holds is that machine's.
- **The words stay the page's.** What happened is laid in an outbox and taken
  by the page, at its mount and on an event, so nothing said while it loads is
  lost. It decides between a toast and a notification as before.
- **Freeing files stays the window's work, on the background's clock**, for
  the open space: a file freed is kept by its picture, which the page draws.

## Considered

- *A service of the system*: an installer with rights, a second process on the
  same databases, and nothing it could do that a hidden window cannot.
- *The timers left in the page, looping over spaces*: each command answers
  from the open space, and a hidden page's timers are the engine's to slow.
- *Asking at the close whether to stay*: a question on the way out, answered
  once and wondered about later.

## Consequences

- Leaving needs a door besides the close button: the tray's menu and a command
  in the search box.
- A space not opened since an update is migrated by the background, on a copy
  kept first, rather than on the day it is opened.
