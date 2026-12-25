# 0198 - What a text is asked stands in one row

Date: 2026-12-25
Status: Accepted

Extends 0053, 0195.

## Context

A version's bar had grown by addition. It held named buttons and icons of two
heights; under it a second row held the checks by name, *Register 5*,
*Stresses 13*, *Repeats 4*; and two of its buttons, "to the canon" and "to the
register", did nothing until lines were selected and said so when pressed.
v1.38 adds three more things to ask a text: its notes, its syllables, and a walk
through its repeats. The owner asked for the checks to stand in the same row as
reading and writing, as icons of the same size.

## Decision

One row over the text, and every control in it 28 pixels high (ADR 0197):

- what changed since the version before, the comparison, the actions;
- reading and writing;
- the checks, each an icon with how many it found;
- what is done with the whole text, folded into a menu in a narrow pane.

A check is a toggle. What it found is a strip under the row, or is drawn in the
text or beside it. Which checks are open is one choice kept for every text. The
notes start open, since a note is written to be seen.

Drawing the stresses and listing the questions about them is one check. They
were two switches about the same letters, and with one on and the other off the
list named words the text did not show.

What is done with selected lines appears at the selection: a note, the canon,
the register. It is not in the row, so nothing there waits for a selection.

## Consequences

- A label is read by hovering. The five checks have to be told apart by their
  icons, and the count beside each is what makes them worth pressing.
- The row fits a pane of 630 pixels. Beside a review it is narrower than that,
  and wraps.
- While a text is written the selection bar offers the register alone: a note
  and a fact are about the lines of a kept version, and those being typed are
  not one yet.
