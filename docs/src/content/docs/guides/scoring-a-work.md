---
title: Scoring a work
description: A walkthrough of scoring a work, seeing the total and tier, and watching a revision move the score.
---

![The Score tab of a work: a value on every axis of the profile, the total they add up to and the tier it earns](/kilna/screens/score.png)

This walks through scoring a single work on the **Music** profile. The same
steps apply on any profile — only the axis names change.

## Score the current draft

Say you have a song called "Harbour lights" with a lyrics draft as its current
version. Open it and go to the **Score** tab. Each axis is a row: what it is
called, what it weighs, the question it asks, and a scale you click.

```jsonc
{ "hook": 6, "lyrics": 7, "emotion": 7 }
```

Click a mark to set it; click the same mark again to take the axis back to
unjudged. The scale is also a keyboard control: Tab moves between axes, the
arrow keys move a mark at a time, Home and End jump to either end, and
Backspace clears the axis. Judging six axes never needs the mouse.

The tab has the same shape as Versions: the scores given so far on the left,
newest first, each with the draft it judged, its date and tier, and what it
did to the one before (`+5`); the open one on the right, its axes scrolling
above a footer that holds the total, the tier, the trail of the last few
totals (`78 → 86 → 91`) and **Record score**. Clicking a score in the list
opens its marks; **New score** at the foot of the list starts from empty
scales.

A work that has been scored before opens on the verdict that stands, read
rather than editable: its marks are meters, not scales to move. **Record
score** stays off until a mark is set on the new scales. After a record the
tab opens the score you just gave.

A score half given is kept until you record it or press **Discard**: go to
Overview, to the calendar, or close kilna, and the tab opens again on the
scales as you left them - the marks, the reason and the draft picked to
judge. "Draft kept" beside the buttons says so.

You don't need every axis filled. Leaving `production`, `originality` and
`visual` blank doesn't count against the work — they're excluded from the
total entirely rather than treated as zero. See
[Scoring](/kilna/concepts/scoring/#unfilled-axes-are-skipped-not-zeroed).

The total updates as you go, with the tier it currently reaches. Record it, and
kilna stores the total computed from the axes you gave and their weights, and
reports which tier that total falls into — `hold`, `audio`,
`picture` or `clip` on the Music profile's default thresholds.

## What the marks mean, and what the next tier costs

If your profile gives an axis a
[rubric](/kilna/reference/profile-document/#rubrics), the sentence for the mark
you are on appears under the scale as you move along it — so "is this a seven"
is answered by the craft rather than by mood. A mark with no sentence of its
own shows the nearest one below it.

Under the total, a ruler lays the tiers out to scale with the card standing
somewhere along it, and a line says how far the next tier is and where it is
cheapest to get there:

> **9.3 to Release it** · cheapest on Hook (weight 2): 4 more marks

Cheapest means *in marks*, not in weight. A heavy axis usually moves the total
furthest per mark, but not when it is already near its ceiling, and not when
the axes run on different scales — so kilna works out what each axis would
actually cost and names the one that costs least. If no single axis can close
the gap, it says the distance and offers no axis rather than pointing at one
that would not deliver.

The same arithmetic marks the scales themselves: on any axis that can carry the
card over on its own, the mark where it would cross is ringed. An axis with no
ring cannot get there alone.

## What each release makes of it

A premiere lives or dies on its dynamics; the same video as an ordinary
upload is carried by its fit to the track. If your profile gives a release
kind [weights of its own](/kilna/reference/profile-document/#release_kinds), the
panel reads one set of answers down every channel you ship to and shows what
each makes of it — one score, several honest verdicts. Kinds that weigh the
axes the way the profile does are shown greyed rather than left out, so the
row means "weighs them your way" and not "does not apply".

Nothing appears here until some kind actually reweighs something: otherwise
every row would repeat the total.

## Judging blind

The panel normally shows you where a work stood last time — the history, the
trend beside the total, a line per axis. That is useful when you are reading,
and a thumb on the scale when you are judging: it is hard to give a six to
something you called an eight in July.

**Score blind** puts the past out of sight. The history, the per-axis trends
and the assistant's opinion are held back until this card has a verdict of its
own, and the scales start empty rather than on the recorded marks; recording
a verdict brings everything straight back, which is the point — the
comparison is the payoff, not the temptation.

What stays visible is your own arithmetic: the total these marks add up to,
the tier it reaches, the ruler, the distance to the next tier. Those are a
mirror of the verdict you are giving, not a hint about the one you gave
before.

## Holding a tier by hand

Sometimes the number is right and the verdict is wrong: a song is the only one
of its kind, or it repeats a theme you have already published, and the axes
cannot see either. **Hold at a tier** fixes the verdict where you want it and
asks why — the reason is required, because a tier nobody can argue with later
is a tier with a sentence attached.

A held tier travels: the catalogue shows it instead of the scored one, marks
it with a pin, and stops offering a distance to the next tier, which would be
advice about a number nobody is chasing. Scores keep being recorded
underneath; the tier simply stops following them.

**Follow the facts** lets go, and the score decides again. **Undo** holds the
work at its tier again, with the reason it was held for (since v0.185).

## Who judged

A score can carry a name. Leave **Who judged** empty and the score is yours —
that is what the field has meant since the model was laid down. Type a name
and the history labels that row, so a second opinion stands next to your own
rather than replacing it.

The name stays put after recording, because judging a batch as one person
means typing it once rather than once per work.

**Your own score is the one that speaks.** The catalogue, the calendar and the
tier read the score of the text that stands - and among the scores of that
text, the one with no name on it, yours, however much later anybody else's
came. A score kept from a chat, a plugin's, a friend's, a text
[scored by itself](/kilna/guides/the-assistant/#scoring-a-text-by-itself) are
opinions beside it, in the history. Where you have not scored the text
yourself, the newest opinion speaks. (Until v0.123 the newest score spoke,
whoever it was by.)

## The score is pinned to this draft

The score you just took is tied to the version of the lyrics that existed at
the moment you scored it — not to the work in general. If you look at the
work's score history, this snapshot stays exactly as it was even after you
keep editing.

**Judging** names which version is being scored. Left alone it means the
current one, which is what you usually want. Pick another and the score is
pinned to that draft instead — for going back and judging a version you had
skipped, without disturbing what the work currently points at.

**Why this score** is a line for yourself. A total tells you *what* you
decided; a note is the only place that keeps *why*, and three weeks later that
is the part you will want. It shows up beside the score in the history.

## Revise, then score again

Rewrite the second verse. Save it as a new version. Score the work again with
updated values:

```jsonc
{ "hook": 8, "lyrics": 8, "emotion": 8 }
```

Both scores now exist in the work's history — the first pinned to the
original draft, the second to the revision. The total moving from, say, 62 to
78 is the visible record that the rewrite helped. Neither score is
overwritten; a work's score history only grows.

From the second score onwards a small line appears beside the total, drawn
against the full scale rather than against its own range: a work that moved
61 → 63 looks like the small change it was. Green climbs, red falls. The exact
numbers, with what each score changed by, are in the list underneath.

Each axis gets its own line too, beside its scale. The line under the total
says the card moved; these say which axis moved it — a rewrite that lifted the
lyrics and left the hook alone reads that way at a glance. Every score records
what all the axes were worth at the time, so these lines come out of history
you already have.

## Which of two is stronger

Near the top the numbers stop telling works apart: thirty songs stand between 78
and 84. Two of them side by side are easier to answer about. **Which is
stronger?** over the [catalogue](/kilna/guides/the-catalogue/) (since v1.39)
shows two works of a kind by their texts alone - no names, no scores - and you
say which one is stronger: `←`, `→`, or `↓` when you cannot tell, which is an
answer too. `Backspace` takes the last one back. Twenty pairs are a sitting; you
can stop at any of them.

After each answer the names are told, and what it moved. A work has a **place**
from its third answer. kilna asks about the best scored first and holds each one
against its closest neighbour in the order, so a sitting puts about eight works in
their places, from the top down.

**The score is not changed.** The place stands beside it, in columns of the
catalogue: **Place**, **Compared** - how many answers there were - and **In a
month**, how far it went up or down. Where the place and the score are far apart,
the place says so: *19 by score*. One of the two is worth another look.
**See the order** at the end of a sitting opens the works by their place; the
columns come with that order and go with it, unless you turn them on yourself.

## Whether an old mark still means the same

A total of 82 given in March and one given in December stand in one list. In
between you have heard and written a good deal, or another assistant scores for
you now. **Old marks, again** (since v1.39) says how far the measure has moved.

Each month kilna picks up to five works of a kind whose score is at least three
months old and whose text is still the one that was scored. The
[dashboard](/kilna/guides/the-dashboard/) says when there are any left, and the
palette (`Ctrl+K`) opens the screen at any time. You score each one again, on
every axis, by that same text: **Show the text** opens it beside the scales.
The old marks stay out of sight until yours are in - a mark that is seen is a
mark that is repeated. **Later** puts a work behind the others. What you mark is
kept if you leave half way.

The new score is a score like any other: it becomes the work's standing one, and
the old one stays in its history. Beside the scales stands what the two of them
come to, over the last year:

- **each axis**, and by how much it is judged stricter or softer now. From half a
  mark it is said in words: *old marks there stand about 0.8 too high*;
- **month by month**, once there are two months to compare;
- **who scored, over the same texts**: how the totals of one rater stand to
  another's. Two assistants can differ by more than a year does.

Every text scored twice counts here, asked for or not. Nothing is corrected by it:
the old scores stay as they were given.

From the catalogue in the order of its [places](#which-of-two-is-stronger),
**Score these again** opens the same screen on the works whose place and score
are far apart.

## Reading staleness

If the text moves on after scoring — a new version, or a draft that wasn't
scored rewritten in place — the catalogue marks the work **stale**: its most
recent score now describes an older draft than what's currently in front of
you. Staleness is a signal to re-score, not an error.

Only the text counts. Keeping the score itself, moving the work to another
status, tagging it or renaming it leaves the score as fresh as it was: a score
reads "out of date" only when there is something new to judge.

## Where scoring feeds into

A work's most recent score decides two things downstream:

- **Tier**, shown wherever the work appears in a catalogue or list.
- **Order in the queue**, strongest first — which is also the order the
  auto-layout places them in. See
  [Planning a release](/kilna/guides/planning-a-release/).

An unscored work is not treated as bad — it's treated as unjudged, and sorts
last in the catalogue rather than at the bottom.

## A proposed score

A score can be proposed rather than given: by an action in a chat, by an agent
outside the window, or by a [plugin](/kilna/guides/writing-a-plugin/) whose
command stands on this tab. Whichever brought it, it waits above the list until
you answer it, with its marks, its reason and who proposed it. **Apply as a
score** makes it an ordinary score in the list, naming them as its judge; **Turn
it down** stops it waiting. Either way the chat it came through keeps what was
said. While you judge blind it is held back with the rest: a proposal is
somebody's verdict.
