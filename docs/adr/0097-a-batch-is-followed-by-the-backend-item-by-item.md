# 0097 — A batch is followed by the backend, item by item

Date: 2026-12-08
Status: Accepted

## Context

Until v0.178 a batch was a count said once, when it was asked for: "three
started, seven queued". What happened after that was a list of separate
runs, and nothing knew which of them belonged together.

- The dashboard's **Running now** listed task keys one under another, each
  with a bar that cannot fill, so ten scores asked for at once read as ten
  unrelated runs, with no "2 of 5" and no idea how long the rest would take
  (wish 3643/7482).
- A plugin's batch command had its own event, `plugin-batch`, carrying
  `done/total/failed`. The progress lines its runs wrote about themselves were
  dropped, so a render over twenty works said nothing of the one it was on
  (8223 p.1).
- Screenshots pasted together were started one call per picture. A heap of
  them larger than the free slots failed on the first one past the limit
  with "busy", instead of waiting its turn (8246 p.3).

The window could have grouped runs itself: remember the keys a gesture asked
for, and match the runs that come and go. But the window is not always open on the
screen that asked. The queue that holds a batch's waiting tasks lives in the
backend. And a second screen counting the same batch its own way is a second
answer to "how far is it".

## Decision

**The backend keeps every batch going, item by item, in one registry
(`crate::batch::Batches`).** It sends the whole list to the window as one
event, `app:batches`, whenever a batch begins, moves or ends. The window
answers `batches` once on mount and keeps the cache current from the event.

- A batch has an id, what it runs (`BatchOf::Action { action }` for a
  profile action, `BatchOf::Plugin { executable, command }` for a plugin's
  batch command), when it was asked for, and its items. Each item has a key,
  the work, a title, a state (`waiting`, `running`, `done`, `failed`,
  `stopped`), the last line its run said, how far it is (`share`, 0 to 1)
  and why it failed.
- Assistant tasks are followed by key. `launch` tells the registry a task
  started, and the thread that pumps its run tells it how the run ended.
  Clearing the queue stops what was waiting. The registry looks a key up only
  in batches that still hold it unfinished, so a key asked for again in a
  later batch is not mistaken for the earlier one.
- Plugin batches are followed by the work. Each worker says when it starts.
  Every progress line its plugin writes goes to the item, throttled to four a
  second, though a change of state is always said at once. When the worker
  ends, the item ends: done, failed with the reason, or stopped while Stop
  was pressed. The old `plugin-batch` event and its payload are removed: one
  source of truth.
- **A batch of one is a task.** An assistant gesture opens a batch only when
  it asks for more than one item. A plugin batch always opens one, since its
  dialog reads its lines from it.
- A batch leaves the registry when its last item has ended. It lives in
  memory only, like the queue whose tasks it follows: a batch is a gesture of
  this process, and none outlives it.
- **The window reckons the time left**, not the backend. Elapsed time since
  the batch was asked for, divided by the items ended, gives the pace, which
  is multiplied by what is left. It is said rounded (`formatAbout`), and only
  once an item has ended, because a pace of nothing would be invented.
- Screenshots pasted together go in one call, `start_screenshot_tasks`.
  What the slots allow starts, and the rest waits in the queue as
  `Subject::Screenshot`, under the key its run will have.

## Consequences

- **Running now** says a batch as one line: *Score · 2 of 5 · ≈1m left*,
  with a bar that fills because it is counted, not guessed. Its tasks are
  not listed again one by one. The comments screen says a screenshot batch
  the same way, and the plugin batch's dialog draws one line per work with
  the plugin's own words.
- Every place that asks many runs at once has to open its batch: the catalogue's
  bulk actions, the catch-up of scores, the phrases split into tasks, the
  screenshots, the plugin batch. A new gesture that forgets still works; its
  runs are only said one by one, as before v0.178.
- The event carries every batch whole. Batches are a few, of a few dozen
  items, and the lines are throttled, so sending them whole costs less than
  keeping a diff protocol right.
- A heap of screenshots larger than the free slots now queues. Before, it
  failed partway through.
