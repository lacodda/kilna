---
title: Collections
description: Albums, books, seasons - works in an order, with a goal to fill and a day to aim at, and the verdict of what they already hold.
---

A collection is an album, a book, a season: works kept together **in an
order**, with a goal - how many it is meant to hold, and by when - and a
verdict worked out from the works inside. What a collection can be is your
profile's word for it
([`collection_kinds`](/kilna/reference/profile-document/#work_kinds-release_kinds-collection_kinds)):
the Studio profile makes albums, singles and cycles, a novel books and parts.

A collection is **one level deep**. It holds works, never other collections,
and a work is in one collection at most - putting it in another takes it out
of the first.

## The screen

**Collections** is the first entry under *Library* in the sidebar. Each
collection is a card:

- **its kind and how full it is** - *7 of 12*, green once the target is met,
  amber until then, just a count when it has no target;
- **its name**, and under it the bar to the target;
- **the goal in words** - *Due Dec 1 · 5 to go*. A day gone by with works
  still to come is said in red; a collection that met its target is simply
  *full*;
- **the verdict** - the average of the scores of what it holds, and **the
  weakest link**: the lowest-scored work, the track that makes someone skip.
  A work nobody has scored counts towards nothing - it is a question, not a
  zero - and the card says how many there are.

The dashed card at the end, and **New collection** at the top, make one: a
name and a kind. The goal and the order are set on the collection itself.

## An open collection

Click a card to open it beside the grid; the grid narrows to a column so the
others stay a click away. The open collection is part of the address, so
**Back** walks between collections.

At the top, the name - click it to rename - and the kind. Under it:

- **Goal** - *Meant to hold* (a count) and *Done by* (a day), each changed in
  place; the bar and the sentence under them follow. A collection with a day
  to be done by goes first when the queue is
  [laid out](/kilna/guides/planning-a-release/#the-rhythm-and-the-auto-layout),
  the nearest deadline first - its works and what is made from them.
- **By the scores** - the average, of how many scored works, and the weakest
  and the strongest work by name, a click from their cards.
- **Description** - a line on what holds it together.
- **About the collection** (v0.179) - the fields its kind keeps, when it
  keeps any. The music channel's *Month pack* has the **month** it is, whether
  it was **held against the neighbours**, and the **arc of the month** - how it
  opens, where it peaks, how it closes. A work of the pack with no day of its
  own yet stands in that month: the
  [guard](/kilna/guides/the-guard-of-repeats/#titles-pictures-and-sound) and
  the [quotas](/kilna/guides/the-canon/#quotas-and-banks) count it there. The
  fields are yours to add under **Settings → Profile → The craft → Kinds of
  collection**.
- **Works, in order** - the running order. Drag a row by its grip to move
  it, or focus a row and press **Alt + ↑** / **Alt + ↓**. The **×** at the end
  of a row takes the work out; the work itself stays in the catalogue.
  **Table** (v0.152) shows the same works as a table to fill in: a row a
  work with the day it is planned on, its title and every one-line field its
  kind has - a genre, a tradition, a tempo, a mood, what its cover shows -
  each written in place and kept when you leave the cell, an undo a cell. A
  field that names an item of the bank offers the
  [bank's items](/kilna/guides/the-canon/#quotas-and-banks) in the cell
  (v0.179).
  A month's drafts from [Plan a period](/kilna/guides/planning-a-release/#planning-a-period)
  are filled in here. Each row copies the prompt its sound is written from
  and its cover's prompt in one press (v0.153), and **Copy the month** puts
  every work's title, prompt and cover on the clipboard at once.

Every change to the order, an addition or a removal is **one step back**:
the toast offers to undo it, and **Ctrl+Z** does the same. Undoing puts every
work back exactly where it stood - a work taken from another album goes back
to that album, at its old place.

The foot is one row: **Add a work** finds one by name, **Write with the
assistant** drafts the month, a plugin's batch command runs over the works, and
**More** holds **Check quotas**, **Sort files…** and **Put out by hand…**. The
menu at the top holds **Show in the catalogue**, which opens the catalogue
narrowed to this collection, and **Delete collection**, which sends it to the
[trash](/kilna/guides/the-trash/); its works
stay where they are, in no collection, and come back into it if you restore
it.

## Filling a collection

The works of an album are found in the catalogue, so that is where most of
them go in from:

- **Tick and send.** Tick the works, then **To collection** in the bar at
  the foot, and pick the collection - or **New collection…**, which makes one
  with them already inside. They go in **after its last work**, in the order
  the table shows them. A work that is already there is passed over rather
  than moved to the end.
- **Carry rows onto it.** Press on a row and move it: while it is in the air
  a shelf of your collections stands at the foot of the catalogue, and the
  row goes into the one you let go over. Picking up a ticked row carries
  every ticked row with it. While the catalogue is grouped by collection, a
  collection's heading takes the rows as well. **Escape** puts them back.
- **From the work.** The chip after the verdict in a work's header names its
  collection - dashed *No collection* when it is in none. Click it to put
  the work in another, make a new one for it, open the one it is in, or take
  it out.

## Finding a collection's works

- `collection:` in the catalogue's box narrows to one -
  `collection:"Deep time"`. The name is what you type and what the box shows;
  see [narrowing from the box](/kilna/guides/the-catalogue/#narrowing-from-the-box).
- **Group by collection** folds the catalogue into a block per collection,
  with the works in none at the bottom.
