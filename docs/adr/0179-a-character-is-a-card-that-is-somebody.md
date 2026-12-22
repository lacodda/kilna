# 0179 - A character is a card that is somebody

Date: 2026-12-22
Status: Accepted

## Context

The characters of a canon stood in the one list of its cards, between places
and events, told apart by a letter in a square. A person with forty of them
looks for a face, for a family, for whoever has no description yet.

## Decision

1. A character is a card of the canon whose kind says `character: true`. No
   second record of a person: facts, pictures, relations and the description
   stay where they were, and the screen is another way to see them.
2. What tells characters apart in a list is on the card itself: `role`, the
   line under the name; `part`; `being`; `starred`. They are columns rather
   than facts, because a filter asks them of everybody at once, and a fact has
   a layer, a state and a source that a filter would have to weigh.
3. There are three parts - main, supporting, episodic - and saying none is
   allowed. A card nobody sorted is offered as such, not as supporting.
4. A line nobody wrote is read from the first fact of the card, and says that
   it was, so the dialog does not offer a fact as the person's own words.
5. A group is a shelf that holds characters (`shelf.holds`). A shelf already
   has a name, an order, members, a place in the trash and an undo; a second
   table with the same four would have to grow them again.
6. Where a character appears is one word, the furthest reached: clips, then
   pictures, then texts, then nowhere. It is computed and never stored.
7. One drawing of the characters serves the screen, the choice of a cover's
   heroes and the styles. A map draws nobody twice: a character in two groups
   stands in the first.

## Consequences

- The shelves' commands rename, move and delete groups; the journal and the
  undo name them as groups.
- Existing spaces get the `character` mark with the vocabulary of their canon
  when they are opened.
- An assistant reads and proposes all four, and the groups by name.
