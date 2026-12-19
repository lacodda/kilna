# 0137 - Several at once is several gestures under one name

Date: 2026-12-19
Status: Accepted

## Context

Only the catalogue could act on several rows. Three works thrown away with one
press came back from the trash one at a time; of three thousand phrases nearly
all stood on no shelf, because a shelf took them one by one, two presses each.

Each batch the catalogue has was written as an operation of its own:
`work.setStatusBatch`, `work.markBatch`, `work.discardBatch`, each with its own
replay and its own undo beside those of the single act. Five more batches would
have been five more of those.

## Decision

1. **A batch is the single gesture done many times in one named unit.** The log
   holds the operations it always held, replay plays them, and undo takes the
   unit back whole, because a unit is one gesture since ADR 0040. The name is
   what the undo says: "putting phrases on The sea".

2. **The batch operations already in the log stay.** They are read for as long
   as there are logs that hold them. A new one is written only when the whole is
   more than its parts - a batch that must decide something over all its rows.

3. **One way of ticking, one bar.** `useTicks` holds what is ticked, what Shift
   reaches and what "all" means; `SelectionBar` stands at the foot of the list,
   so nothing moves under the pointer when the first box is ticked. What a
   filter hides is never acted on.

4. **The act nothing takes back stands apart.** Deleting for good left the row
   for the row's menu, and in the bar it is behind a rule from Restore.

5. **A restore is a step of its own, when what it answers is out of sight.**
   Undoing one was left out as "a redo" (ADR 0131), so a thing brought back a
   month after it went stopped the walk: nothing done before it could be taken
   back. The operation now carries what came back, and its undo throws that
   away again under a new entry. A restore that answers a deletion still in
   reach keeps cancelling out with it.

## Consequences

- A batch of a thousand is a thousand lines of the log. They are small, and the
  log is already the length of everything ever done.
- A batch returned from the trash is tried until nothing more comes back, so a
  version ticked before its work does not need the person to know the order.
