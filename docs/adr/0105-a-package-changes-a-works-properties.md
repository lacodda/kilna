# 0105 - A package changes a work's properties

Date: 2026-12-14
Status: Accepted

## Context

An agent could read every property of a work and change none of them. It
could add a version, a score or a note to a work, but not raise a mark, move
the stage, rename the work, set its vibe or put it into an album. Asking for
"mark these twelve songs for shorts" ended in one of two ways:

- a script that drove the window, or
- twelve edits made by hand after the agent had listed them.

`propose_work` on a work that is there also ignored the `title` it was
given. It filled a vibe only when the work had none.

## Decision

**`propose_work` with `work` proposes changes to the work's properties.** A
change says what the property is now and what it would become.

| Property | Said as | Kept with |
|---|---|---|
| `title` | the new title | the title edit |
| `marks` | a list to raise, or `{add, remove}` | the marks edit |
| `tags` | a list to add, or `{add, remove}` | the tags edit |
| `stage` | a stage key, or 0, 25, 50, 75, 100 | the stage dial |
| `vibe` | the lines to set; unsaid lines keep the work's | the vibe edit |
| `star` | `true` or `false` | the catalogue star |
| `status` | a status the kind sets by hand, or `null` | the status pin, or its release |
| `tier` | `{tier, reason}`, or `null` | the tier pin, or its release |
| `collection` | a collection's id or exact title, or `null` | adding to a collection, or taking out |
| `current` | `[{role, version}]`, by id or revision | the current version for a draft role, the main one otherwise |

- **Each change is written through the action a hand uses.** The same checks
  apply and the same operations are logged. The whole package is kept in one
  unit, so one undo takes back every change with the rest of the package.
- **What already stands is no change.** A mark already raised, the stage the
  work is at, or the title it has is dropped without a word. When nothing is
  left to propose, the call is refused as `mcp.nothingToChange`. A batch
  passes over such a work and names it in its answer.
- **A word the space does not have is left out and named, not guessed.** An
  unknown mark, stage, status, tier, collection, role or version is left out
  of the card, and the answer says why. So is a status kilna derives itself,
  or a tier with no reason. The rest of the call is proposed. A shape kilna
  cannot read at all, such as `star: "yes"`, refuses the call.
- **Marks and tags are a change, not a list.** They are applied against the
  work as it stands when the person keeps the card. A mark the person raised
  after the card arrived is not taken back with it.
- **Each change is kept one by one** (`property:N`). The card lists every
  change with what it was and what it becomes, each with a box. The rest of
  the package is kept whole. When the card is kept, each change is checked
  again against the space as it stands then, because a mark or a status may
  have gone since. `meta.applied.properties` says which changes were kept.
- **A new work has nothing to change yet.** It is made with its vibe as
  before. Any other property on a new work is refused with
  `mcp.propertyNeedsWork`: the agent proposes the work, and changes it once
  it is kept.

## Consequences

- "Mark these twelve songs for shorts" is one `propose_batch` call, one
  card, one click to keep and one undo.
- `propose_work` on a work now sets the vibe line by line over the work's,
  where before v0.185 it filled only an empty one. A wrong vibe word is left
  out and named instead of refusing the whole package.
- Since v0.185 a package is offered back as one gesture, whatever it held.
  Before, a package that wrote more than one thing offered no undo.

Amends ADR 0016 (an agent outside the window proposes).

## Amended by ADR 0106 (v0.186)

A new work is made with its properties too: they are read against the work
as it will stand when made, and only `current` still needs a work that is
there. A day in the plan, `plan`, is a property of its own. See
[ADR 0106](0106-a-package-makes-a-work-from-another.md).
