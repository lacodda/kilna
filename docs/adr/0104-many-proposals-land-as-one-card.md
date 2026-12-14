# 0104 - Many proposals land as one card

Date: 2026-12-14
Status: Accepted

## Context

An agent proposes one thing per call (ADR 0016). Each proposal goes into the
chat named after the agent, on the work it is about. That suits one work at
a time. It does not suit the work agents are now asked to do most: a pass
over a month's twenty songs with a note on each, or scores for every work a
quota names.

Such a pass left twenty cards in twenty chats. The person opened each chat,
read its card and pressed its button, twenty times. Undo took back the last
card only. The bell counted twenty things to answer for what had been one
request. The agent also had no way to learn what became of what it proposed.
It proposed again into a space where the person had already turned the same
thing down, or proposed twice what was still waiting.

## Decision

**A pass over many works is one proposal.** `propose_batch` takes items, each
the name of a `propose_*` tool and the arguments that tool takes.

- **Each item is run through its own tool.** The item is read, looked up and
  refused exactly as the call would be alone. The only difference is that the
  session gathers what the tool proposes instead of putting it in a chat.
  There is no second reading of a note or a version that could drift from
  the first.
- **The batch lands whole or not at all.** When any item is refused, nothing
  is proposed. The answer names every refused item by its place, so the
  agent fixes them all in one go.
- **It lands as one card,** in the chat named after the agent, on no work,
  with one line in the history. A batch carries no batch, and no read or
  record. Its items all come from the space the batch was called in, and an
  item that names another space is refused rather than read quietly in this
  one. At most 500 items.
- **It is kept whole or item by item** (`item:N`). The card lists the items
  by work, each work once, and counts them by kind. Each item is checked as
  its own proposal would be in a chat on its work, and every problem is said
  with the item it is in. Each item is then kept by the same code that keeps
  that kind of proposal, on its own work. The items left unticked are turned
  down with the batch.
- **What is kept is one gesture.** The whole application runs in one unit,
  so every operation carries one gesture id. One undo, from the toast or
  `Ctrl+Z`, takes back every item kept on every work. A test keeps 200 notes
  over 50 works and checks that one undo takes all of them back. Applying the
  items as separate units fails that test.
- **The mark says what was kept.** `meta.applied` records the item keys the
  person chose (`chosen`, for any kind kept in part), which items of the batch
  were kept and which works were written.

**An agent can read what became of its proposals.** `proposals` lists the
agent's own proposals in the space, newest first. For each one it says:

- the kind
- the work
- the state: waiting, kept, kept in part, or turned down
- what was kept, item by item for a batch

Only proposals the same client made are listed.

## Consequences

- An agent's month-sized pass is one card to read, one click to keep and one
  undo to take back.
- `deliver`, the one place a proposal reaches a chat, now either lands the
  proposal or gathers it. No tool knows whether it runs inside a batch.
- A tool that one day writes something besides its proposal would write it
  inside a batch even when the batch is refused. The rule that no tool
  writes still holds and keeps this safe. A tool that broke the rule would
  have to be made batch-aware.
- A proposal kept in part before v0.184 carries no `chosen`, so `proposals`
  reads it as kept whole.

Amends ADR 0016 (an agent outside the window proposes) and ADR 0018 (a
proposal is applied by the application and marked).
