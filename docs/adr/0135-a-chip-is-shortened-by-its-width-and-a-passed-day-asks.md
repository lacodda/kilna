# 0135 - A chip is shortened by its width, and a day that has passed asks

Date: 2026-12-19
Status: Accepted. Amends ADR 0038 (a line each on a day of the month).

## Context

A title on the month was shortened before it was drawn, by counting letters: a
start shared with another title became its first word and an ellipsis. Chips
wide enough for the whole title read "Coffee... 2)", and the cut fell inside
the bracket that told two shorts apart.

The week drew the same line of twenty-four pixels at the top of a column five
hundred tall, with ten letters of the title, no hour and no cover.

A planned slot looked like a release and could not be moved like one. And
anything let go over a day behind today was written there without a word, and
was overdue that moment.

## Decision

1. **The window shortens, the code only says where.** A title is parted into
   what it shares with another on the screen and what tells it apart. Both are
   drawn; the layout takes what it has not got from the first.

2. **A day of the month gives a chip two lines when it has them.** Asked of each
   day by its measured height. dowel's grid still counts lines of one, and a day
   that has the room for the taller chips has nothing to fold.

3. **The week draws cards.** A month is read for which weeks are empty, a week
   for what goes out in it. The grid takes a day's cards as one item, and they
   scroll in their column.

4. **A slot is carried as a release is**, with an id of its own kind through the
   one drag the calendar has, and comes off the calendar over the queue.

5. **A day that has passed asks.** Both answers are real: it went out and is
   being written down, or the plan is kept as it was. The first writes the date
   and opens the mark on that day, so nothing is recorded as out by a drop.

## Consequences

- Every way onto a day goes through one function, so a new one asks as well.
- The question costs a press to someone entering a long archive by hand; a
  passed plan in bulk is marked from the Dashboard, and an archive comes in by
  `record_release`.
