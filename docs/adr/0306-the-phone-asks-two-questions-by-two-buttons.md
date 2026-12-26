# 0306 - The phone asks two questions by two buttons

Date: 2026-12-26
Status: Accepted

## Context

Whoever is away from the desk wants to know what goes out in the days to come and
what is being made. The dashboard answers both, in the window, from the catalogue
and the calendar (ADR 0177). Everything written to the bot is a note
([0305](0305-what-is-sent-from-the-phone-is-a-note.md)).

## Decision

1. There are two questions, each a button that stands under the chat and a
   command, `/week` and `/work`. A text is a question only when it is exactly the
   words of a button, in any language kilna speaks.
2. The answers are the dashboard's own readings, written again in Rust with the
   same cases in the tests: the window that computes them may not be there.
3. Both are answered over every space of the machine, each under its name when
   there are several, twenty lines of each.
4. An answer holds titles, days, kinds and how far a work is. No text of a work
   is in it.

## Considered

- *Guessing whether a text is a question*: a wrong guess loses a line somebody
  wanted kept. A note that ends with a question mark is kept, and its answer
  says where questions are asked.
- *Moving the readings of the dashboard into the backend*: right, and a change of
  the stable line's screens. The two branches would part over it.

## Consequences

- A rule of the dashboard changed in `src/lib/dashboard.ts` has to be changed in
  `src/telegram/ask.rs`, until the reading moves into the backend.
