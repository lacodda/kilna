# 0310 - The data is shaped on the stable line alone

Date: 2026-12-28
Status: Accepted

## Context

A database says how far its shape has come by one number, and the steps after it
are applied in order. Two lines that each write steps of their own break this in
silence: a step of the stable line that reaches the alpha later, under a number
the database has passed, is never applied. Ranges of numbers apart do not help,
for the same reason.

The other way round is no better. Whoever goes over to the alpha from a stable
kilna that is a step ahead of it finds that the alpha refuses the data.

## Decision

1. A step of the shape of a space or of the application's database is written on
   `main`, and comes to `next` when `main` is merged there. What the alpha alone
   needs yet is added there first: a table or a column the stable kilna leaves
   empty.
2. A step that takes something away waits until the major version itself is put
   out, when `next` becomes `main` and there is one line again.
3. An early build goes out only when its steps are those of `main`, file by file:
   `tools/release-due.mjs` stops the release otherwise.
4. The format of a space's manifest is not raised by an alpha. What a part of
   kilna keeps in a file of its own, as the bot does
   ([0301](0301-the-bot-keeps-a-file-of-its-own.md)), is its own to shape.

## Considered

- *A list of the steps a database has been through, in place of the number*:
  steps could then come in any order, and each would have to be right in every
  order. It is worth that only when a step cannot be written on `main`.

## Consequences

- The newest stable kilna reads what an alpha has opened, as soon as the step the
  alpha was built with is out in a stable release. The copies made before the
  alpha stay the way back until then, and from a stable release older than that.
- The copies and what is said of them in the window do not change.
