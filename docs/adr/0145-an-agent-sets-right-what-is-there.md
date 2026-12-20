# 0145 — an agent sets right what is there

Date: 2026-12-20
Status: Accepted

## Context

Comparing a channel with kilna is an agent's errand: it reads both and finds
where they disagree. What it found it could mostly only tell. A release
recorded on the wrong day kept that day for good, in the window too. A work
entered for a video that never existed could not be proposed for deletion. A
field could be proposed with other words but not without any. A picture lying
in the work's folder could not be named as its cover. A short's stretches
could be added to and not corrected, so a cut three seconds too long meant the
person did it by hand from the agent's message.

## Decision

**The day something went out is a fact, and a fact can be corrected.** It is
recorded the way the mark is (ADR 0103): at once, with no card, because the
platform says it and there is nothing to judge. The day on the calendar, the
tails of a premiere and the bank items used on that day go with it. The
window's own form now holds this day, instead of the slot the release once had.
A day alone is accepted only where kilna has a link or the mark already:
otherwise there is nothing the day could be held to.

**When something will go out is a plan, and a plan is proposed.** The day, hour
and zone are one thing on the card, because an hour without its zone, or kept
without its day, is another moment. What is written is the difference the
proposal makes, not the slot it saw: a day moved by hand meanwhile stays.

**Empty means clear, when an agent says it.** The window's own action fills a
form, and what it leaves empty it had no words for. An agent names only the
fields it means, so an empty one is an answer. The card says it in words: an
empty line beside a full one reads as a fault.

**What already stands is not proposed.** A field said word for word, the cover
that is the cover, a stretch at its own seconds. A comparison run every week
would otherwise bury the two things that changed.

**Stretches are corrected, not remade.** One by one, by id or by number, only
in what is said; or the whole splice anew, in which the stretches standing at
the same places are moved and keep their ids. The check is the card's own: no
stretch runs past its source.

**Deletion is proposed with its reason, and weighed on the card.** Moving to
the trash can be undone, so it needs no second question, but the card says
what a person would check: that kilna has the work out, its link, what was
made from it. The proposal waits in the agent's own chat rather than on the
work, since a chat on a work goes to the trash with it and would take the
answer along.

## Consequences

- A list for `cuts` still means "add". Changing that would have quietly turned
  an addition into a replacement for agents that already use it; correcting
  and replacing are an object with their names in it.
- An agent has to see what it names: `work` gives the stretches their ids and
  numbers and lists the pictures the work has.
- A name that fits two pictures is left out rather than guessed at.
- An agent cannot delete for good, and there is no tool for it.
