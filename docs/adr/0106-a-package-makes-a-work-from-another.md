# 0106 - A package makes a work from another

Date: 2026-12-14
Status: Accepted

## Context

A short is made of more than a work. Made by hand it is:

1. *Make a Short from this* on the clip's card - the work, the link to its donor and the
   release its kind goes out through, in one unit;
2. the release written: what it goes out as, and its day;
3. the stretches of the clip it is cut from;
4. an idea for its cover.

An agent could propose none of this except the bare work. A month of shorts
for one song went into the space by writing the database directly, six
operations per short. The plan's slots, the day a work without a release is
meant to go out, went the same way. Neither was a gesture: nothing showed
it before it landed, nothing took it back.

ADR 0105 let a package change a work's properties, but only a work that is
there. A new work was made with its vibe and nothing else.

## Decision

**`propose_work` makes a new work from another, cut from it, with the ideas
for its cover and its day in the plan.**

| Argument | Said as | Kept with |
|---|---|---|
| `from` | the work, by id or exact title, or `{work, role}` | making it from another, as the card does: the shared fields, the numbered title, the link, the release |
| `cuts` | `[{starts_at, ends_at, label?, source?}]`, seconds on the source | a stretch added to the splice |
| `idea`, `ideas` | an idea as `propose_cover` takes it, or a list | an idea put on the cover's board |
| `plan` | `YYYY-MM-DD`, or `null` | the plan's slot: made, moved, or taken off |

- **Made as a hand makes it.** `from` keeps through the same function as
  the card's *Make … from this*. The kind's numbered title is taken when the package names
  no title, and the number is given when the package is kept, so a card of
  three shorts numbers them one after another.
- **The door is filled, not doubled.** A work has one release (ADR 0051). A
  `releases` entry of the kind the work goes out through fills the release
  that making plans - its day, what it goes out as - instead of planning a
  second beside it.
- **The role is `donor`.** That is the link of a work made from another: a
  short from its clip, a clip from its song. The lab's link is not offered:
  an experiment is made in the lab, with the core it reworks, and a lab link
  without it is an experiment of nothing.
- **A stretch is of a source.** Of the work the new one is made from, or, on
  a work that is there, of the one work it was made from. A work made from
  several names the `source` of each stretch. A stretch past the end of a
  source whose length is known is refused, as by hand.
- **The plan is a property.** It is read against the work as it stands -
  planning again moves the slot, `null` takes it off - and kept one by one
  like the others. A work with a day of its own has no use for a slot: a
  release with a day, the package's or the work's, leaves `plan` out and
  says why.
- **A new work is made with its properties.** Marks, tags, stage, star,
  status, tier, collection and plan are read against the work as it will
  stand the moment it is made (`work::unmade`). The work starts at its kind's
  starting status, as `create` gives it; a property already so is no change.
  Only `current` still needs a work that is there: a new work has no version
  to stand for a role.
- **Checked again when kept.** The source must still be in the space, each
  stretch must still be of a source of the work and within it, and the kind
  must have a cover for the ideas.

The package proposal is boxed: `Proposal::Work(Box<WorkPackage>)`. It had
outgrown the other proposals in v0.185, and a struct of its own lets the
code that reads it name it once.

## Consequences

- "Twenty shorts of this clip for January" is one `propose_batch` call: one
  card, one click, one undo, each short numbered.
- A month's plan of works without releases is proposed, seen and taken back
  like any other change.
- The six-operation script for shorts, and the direct writes of plan slots,
  have no reason left to exist.

Amends ADR 0105 (a package changes a work's properties) and ADR 0016 (an
agent outside the window proposes).
