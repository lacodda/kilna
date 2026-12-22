# 0177 - The dashboard shows the work in hand

Date: 2026-12-22
Status: Accepted

## Context

The lead column of the dashboard listed what was wrong: releases not ready,
scores gone stale, works nobody had scored. The bell gathers those since v1.11,
and the list of unscored works was as long as the catalogue was young. What a
person opens the program for - the song and the clip they are making - was
nowhere on the first screen except among the works opened lately.

## Decision

1. The lead column holds the week, the plans whose day has passed, and a panel
   for each kind of work with something in hand. "Needs a decision" and
   "Nothing has judged these yet" are gone.
2. A work is in hand when nothing of it went out and its author's stage stands
   between the first stop and the last. At the first stop it counts when it is
   starred or has a day.
3. A status only a hand sets, in a kind whose other statuses follow facts, puts
   the work aside. The status's word is the profile's and is not read.
4. What the removed lists said is said elsewhere once: a release that is not
   ready by its marks in the week and by the bell, a stale score and a work
   judged but not booked among the findings, the unscored by the catalogue's
   figure and funnel.

## Consequences

- The stage is worth keeping true: a finished work left at 75 stays in hand.
- The panels are read from the catalogue and the calendar the screen already
  asks for; no new command.
