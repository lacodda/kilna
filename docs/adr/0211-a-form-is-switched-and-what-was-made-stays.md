# 0211 - A form of a kind is switched, and what was made stays

Date: 2026-12-26
Status: Accepted

## Context

A kind of work may have a storyboard, a cover, a frame, a conception, a board of
trials, and may be a piece of a longer work. Each was given to a kind in the
profile's document alone. Putting switches for them in the window brought out three
rules that made switching one off impossible in practice:

- An upgrade fills in what a stored profile lacks, and read a cover taken off as a
  cover never given. It was back at the next start. The upgrade said so of itself,
  as the price of carrying new parts to old copies.
- A profile was refused when an action read what a kind it names had not got.
  Studio's clip without a storyboard could not be saved until two actions were
  edited by hand - and edited back on the day the storyboard returned.
- Nothing said what became of the works that already had scenes.

## Decision

**What a space has had is written down, part by part.** Beside the entries of the
lists (ADR 0087), the ledger keeps the parts an upgrade's steps fill in: a kind's
forms, its folder and the rule for its file, its versions, the boards of its
conception, the fields of its releases, the boards, the kinds themselves. A part
written down and missing was taken out, and the steps are shown a shipped profile
without it. A part shipped later is not written down, and arrives.

**An action is offered where the kind has what it works with.** Whether a kind lacks
a storyboard, a cover, a conception or a board of trials is not a problem of the
profile. The action is not offered there, and is again when the form is back. The
backend's `offers` and the window's `offeredOn` are one rule. A role, a board or a
kind that is *gone* and still named stays a problem: that is a word pointing at
nothing.

**Switching a form off takes nothing from a work.** Scenes, covers, frames, notes and
trials stay, with the tab that shows them (ADR 0210), and the editor says how many
works that is.

**Switched on, a form starts with what it cannot do without**: a storyboard with the
words another kind of the craft has, a conception with a version to write its brief
in. What the saved profile had comes back first, so a switch pressed twice changes
nothing.

A kind may also say how long its scenes last (`scene_seconds`): the assistant is told,
and the board's check names the scenes that do not fit. It refuses none.

## Consequences

- A space from before v1.40 has nothing written down. A part its owner took out by
  hand arrives once more, as it did at every start until now, and then stays out.
- An action may be offered nowhere, and the profile says so beside the action rather
  than refusing it.
- A profile file that leaves a form out keeps it out in a space made of it.
