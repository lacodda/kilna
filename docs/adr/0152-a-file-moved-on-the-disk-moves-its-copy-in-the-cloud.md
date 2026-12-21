# 0152 — a file moved on the disk moves its copy in the cloud

Date: 2026-12-20
Status: Accepted

## Context

A space's cloud reads like its disk: a file goes to the same steps under the
cloud folder as it has under the media folder (ADR 0113). What this machine
knows to be up there is a record keyed by those steps. A file that moved on
the disk - renamed, named by the template, carried into a folder, or with its
work's folder - left its record at the old steps: it stood as only in the
cloud where it was and as never sent where it is. Since v0.201 a batch move
refused such a file outright (`cloud.movedUp`); a rename did not even look.

Three ways were open. Send the file again from its new place and remove the
old copy - every byte up again, for a file that did not change. Bring the
copy down and up - worse. Or ask the cloud to move its copy, as every cloud
can, with no bytes carried.

## Decision

**A file moved on the disk takes its copy in the cloud along, through a
storage command of its own, `move`, which a plugin offers in its manifest.**
Every gesture that moves a file under the media folder follows it in one
place (`cloud::follow`): a rename, a template rename, a move into a folder,
their undos, a work's folders moved after its rename, and the media folder
moved to another layout.

- **The record follows at once, in the gesture.** It is keyed by the file's
  new steps, so the file stands as up where it is, and keeps the place in the
  cloud the copy is really at (`remote`). The gesture's unit holds the
  record, the queue and the rows together: a rename the disk refuses takes
  all of them back.
- **The copy follows through the queue.** A move waits with the transfers,
  named by where the copy goes and where it is (`moved_from`), and goes
  before them: it is a moment's work, and a file sent or fetched at its new
  steps needs its copy there first. A move still waiting goes on from where
  the copy is when the file moves again, and is let go when the file comes
  back. What was asked of the file - to go up, to be freed - follows it.
  Asking for a move wakes the transfer runner and tells the window at once:
  a rename asks no command of the cloud's that would, the runner otherwise
  looks again only once a minute, and a move waiting behind a transfer under
  way would show on its file only once that transfer is over.
- **Nothing is taken on the plugin's word.** The cloud is asked about both
  places first: the copy at the old one and nothing at the new is moved; a
  copy of the same size at the new one already is the file's, and one left
  at the old place goes to the service's bin; another file at the new place
  stops the move. A move is taken as done when the cloud lists the file at
  the new place with its size. The record learns its new place by the place
  it had, whatever steps its file has by then.
- **What would make the move wrong refuses it before it is made:** a file
  carried to or from the cloud right now, and another file the cloud holds
  at the new steps.
- **A plugin that cannot move leaves the move failed, saying so,** until a
  newer one is there. Called off from the file's menu, a move puts the record
  back where the copy is: the file is then as it was before v0.257.
- **While a move waits, a stock take reads the copy as its file's,** and an
  upload to the steps the copy still holds waits for it (`cloud.placeHeld`):
  a new file at the old steps never replaces a copy that has not moved yet.

## Consequences

- `cloud.movedUp` is gone. A file the cloud holds is moved, renamed and
  carried like any other.
- The transfer table takes a third direction, `move`, and the steps it moves
  from (migration 0081). A move is never stopped while it runs.
- Storage plugins gain `move` beside `picture` in `offers`; kilna-plugin-mega
  answers it from v0.4.0. Without it, nothing else changes.
- A folder a move leaves empty in the cloud may stay there.
