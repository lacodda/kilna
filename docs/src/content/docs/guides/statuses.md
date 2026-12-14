---
title: Statuses
description: A work's status follows what has happened to it — and stays where you put it the moment you set one by hand.
---

A work has a status: draft, scored, scheduled, released. You should almost
never have to set it.

kilna works it out from what has actually happened. Score a work and it
becomes scored. Give a release a slot in the calendar and it becomes
scheduled. Mark that release as out and it becomes released. Delete the score
again and it goes back to being a draft.

A work that never goes out itself - a song, whose clip, audio release and
shorts go out for it - is read through what was made from it: it is released
when any of them went out, scheduled when any of them holds a day, including a
short cut from its clip. Its score is still its own. The card's status chip
says which one it stands on - *Released · as audio 22.07*. A clip, which goes
out through doors of its own, is not released because a short cut from it
went out.

The alternative — a field you update by hand every time something moves — is
where the predecessor of this app went wrong. Four different screens wrote to
it, none of them consistently, and after a few months the word on a song had
nothing to do with the song.

## When you set it yourself

Press the status chip in the header of a work's card, pick a status from its
list, and it stays there.
The automation stops touching that work entirely — not for that status, for
any of them.

That is the point. A work you shelved is shelved even though it has a score
and two planned releases; nothing in the data says "abandoned", so nothing
can derive it. The same goes for any judgement the facts cannot see.

The head of that list says which of the two is in charge: *Follows what has
happened* while the automation owns it, *Set by hand — the automation leaves it
alone* once you do. **Follow the facts**, the last row of the list then, hands
it back and works the status out immediately. Both are taken back by
**Undo** (since v0.185): undoing **Follow the facts** puts back the status you
had chosen, held by hand from the moment it was; undoing a status you picked
gives the work back to the facts, as it was before you picked. The chip beside
it, the work's kind, is picked the same way.

## Which word means what

The statuses are yours, from the profile — a novel goes `draft`, `revised`,
`scored`, `ready`, `published`, and a podcast has `recorded` where music has
nothing. So each status carries a `derive` role naming what it means to the
automation, and the automation reads the role rather than the word.

A status whose role is `manual` — `shelved` in every built-in profile — is
never set automatically, and never taken away automatically either, even on a
work that arrived with it from an import rather than by your hand: nothing in
the data can say something truer. Rename `Published` to *Out in the world* and it keeps
meaning "it went out". See the [profile document](/kilna/reference/profile-document/)
for the field itself.

## Catching up all at once

Statuses set before the automation existed, or left behind while you worked
elsewhere, can fall out of step. **Data → Statuses** shows exactly which works
disagree with the facts, and what each would become:

```
Harbour lights    scored → scheduled
Paper boats       draft  → scheduled
```

Checking changes nothing. **Restate** applies what the list showed, and writes
one line to [History](/kilna/guides/the-history/). Works whose status you set
by hand are left out of both.

The dry run is not politeness. Restating in bulk is the one thing here with no
undo behind it — the trash holds deleted things, not overwritten fields — so
you see the list first.
