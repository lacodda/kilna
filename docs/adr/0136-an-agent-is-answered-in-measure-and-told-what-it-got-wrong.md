# 0136 - An agent is answered in measure, and told what it got wrong

Date: 2026-12-19
Status: Accepted

## Context

The tools were walked over as an agent uses them, on a full base. `calendar`
answered with a year of releases, each with the texts it goes out under, and
took no last day. `workspace`, which every session reads first, was a hundred
thousand characters. `cover` was nearly as long, nine tenths of it the lists of
the style dictionary. A third of every answer was indents.

What was asked wrong was worse than what was answered at length. An argument a
tool does not take was read past, so `calendar` with a `to` gave the whole
calendar back as if it were the days asked for. A kind that does not exist gave
no works. A title in another case was "no such work".

## Decision

1. **A reading whose whole is long is short unless told otherwise.** One
   argument everywhere, `summary`, with `false` for the whole. The short form is
   the whole one with parts left out, under the same names, so a reader of one
   reads the other.

2. **A long piece is asked for by its name.** `workspace` by `part` or `kind`,
   `cover` by the lists in `choices`. The short answer names them.

3. **An answer is one line.** The reader is a program or a model. The site lays
   its transcripts out for people as it takes them.

4. **What a tool does not understand is refused with what it does.** An
   argument, a value of the craft, a field of a release, a key of a batch item.
   The arguments are checked against the tool's own schema, so a new tool is
   checked without a word more.

5. **The catalogue reads the window's line.** The fields of the search box, by
   the key or by the word on the screen.

6. **A work is found by its title as a hand types it**, and a title no work has
   is answered with the nearest. An exact title still comes first.

## Consequences

- A client that read a whole `workspace`, `calendar`, `cover` or `register` has
  to ask for it. A skill that sends an agent to `workspace` for the rubrics
  still works as written: the outline ends with how a kind is read whole.
- A client that sent an argument nothing read is refused now. It was not getting
  what it asked for.
